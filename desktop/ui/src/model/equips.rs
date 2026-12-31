//! 実績の設備（今の画面の lotlist.js の「作業実績: 設備を選ぶ」）: どの設備を開くか・札の印と説明・選べないときの訳・並べ替え。
//! 設備は登録（マスタ管理の「データ元」の「実績」）で「表示する」にした物。ファイルが見つからない設備は押せない。

use super::list::hm;
use serde_json::Value;

/// 最後に見た設備（キー）
pub const LAST: &str = "tpa.worklog.equip.v1";
/// 設備ごとの、最後に見た表
pub const TABLES: &str = "tpa.worklog.table.v1";

fn s(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or("").to_string()
}

/// 設備 1 台。
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Equip {
    pub key: String,
    pub name: String,
    /// ファイルが見つからない（押せない）
    pub missing: bool,
    /// 更新が止まっている
    pub stale: bool,
    pub tip: String,
}

impl Equip {
    fn of(d: &Value, limit: f64) -> Self {
        let (name, file, now, state) = (s(d, "name"), s(d, "file"), s(d, "now"), s(d, "state"));
        let (missing, stale) = (state == "missing", d["stale"] == true);
        let tip = if missing {
            format!(
                "{name}: ファイル「{file}」が見つかりません（名前が変わったか、消されました）。\nマスタ管理の「データ元」の「実績」で結ぶファイルを選び直せます"
            )
        } else {
            let mut t = format!("{name}（{}）", if now.is_empty() { &file } else { &now });
            let at = hm(d["mtime"].as_f64().unwrap_or(0.));
            if !at.is_empty() {
                t += &format!("\n最後の更新 {at}");
            }
            if stale {
                let age = d["ageHours"].as_f64().unwrap_or(0.);
                t += &format!("\n{}時間、更新されていません（{limit}時間を過ぎると印）", (age + 0.5).floor());
            }
            match state.as_str() {
                "renamed" => t += &format!("\nファイルの名前が「{file}」から変わっています（同じファイルをたどって読みます）"),
                "reformed" => {
                    t += &format!("\nファイルの形式が「{file}」から変わっています（拡張子だけ違うファイルを同じ設備として読みます）")
                }
                _ => {}
            }
            t
        };
        Self { key: s(d, "key"), name, missing, stale, tip }
    }
}

/// 設備の並び（/api/worklog/files の答え）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Equips {
    pub list: Vec<Equip>,
    pub error: String,
    /// 設備を管理できる人（並べ替え・登録）
    pub edit: bool,
    /// まだ登録していない実績ファイルの設備名
    pub loose: Vec<String>,
}

/// 選べないときの案内。
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Empty {
    pub why: String,
    /// 登録して開けるファイルの数（登録できる人だけ）
    pub adopt: usize,
    /// 管理できない人に言う、だれが決めるか
    pub who: &'static str,
}

impl Equips {
    pub fn take(got: &Result<Value, String>) -> Self {
        let d = match got {
            Ok(d) => d,
            Err(e) => return Self { error: e.clone(), ..Self::default() },
        };
        let arr = |k: &str| d[k].as_array().cloned().unwrap_or_default();
        let limit = d["staleHours"].as_f64().filter(|h| *h != 0.).unwrap_or(36.);
        Self {
            list: arr("items").iter().map(|x| Equip::of(x, limit)).collect(),
            error: s(d, "error"),
            edit: d["canEdit"] == true,
            loose: arr("new").iter().map(|x| s(x, "equipment")).collect(),
        }
    }

    pub fn get(&self, key: &str) -> Option<&Equip> {
        self.list.iter().find(|e| e.key == key)
    }

    /// 読み直した後に開く設備のキー。cur・name は、いま見ている（覚えている）設備。first は初めて読んだとき。
    /// 2 回目からは、見ている設備のファイルが一瞬見えないだけなら、ほかの設備へ移らない（見つかりしだい開く）。
    /// キーが無くなった（登録を作り直した）ときは、同じ名前の設備を開く。
    pub fn next(&self, cur: &str, name: &str, first: bool) -> String {
        let here = self.get(cur);
        if here.is_some_and(|e| !e.missing) || here.is_some() && !first {
            return cur.into();
        }
        let usable = || self.list.iter().filter(|e| !e.missing);
        let same = usable().find(|e| !name.is_empty() && e.name == name);
        same.or_else(|| usable().next()).map(|e| e.key.clone()).unwrap_or_default()
    }

    /// 札をつかんで引いた・Ctrl+Shift+← → の後の並び（動かなければ None）。at は動かした後の番号。
    pub fn moved(&self, key: &str, at: usize) -> Option<Vec<Equip>> {
        let from = self.list.iter().position(|e| e.key == key)?;
        let at = at.min(self.list.len() - 1);
        (at != from).then(|| {
            let mut out = self.list.clone();
            let e = out.remove(from);
            out.insert(at, e);
            out
        })
    }

    /// 設備を選べないときの訳。
    pub fn empty(&self) -> Empty {
        let n = self.loose.len();
        let why = if !self.error.is_empty() {
            self.error.clone()
        } else if !self.list.is_empty() {
            "表示できる設備のファイルが、作業実績のフォルダに見つかりません。".into()
        } else if n > 0 {
            let names = self.loose.iter().take(8).cloned().collect::<Vec<_>>().join("・");
            let more = if n > 8 { " ほか" } else { "" };
            format!("作業実績のフォルダに、まだ登録していない実績ファイルが {n} 個あります（{names}{more}）。")
        } else {
            "作業実績の設備がまだ登録されていません（フォルダを探すと、実績_＊＊＊.sqlite3 の ＊＊＊ を設備として並べます）。".into()
        };
        Empty {
            why,
            adopt: if self.edit && self.error.is_empty() { n } else { 0 },
            who: if self.edit {
                ""
            } else {
                "設備の登録・表示する設備は、マスタ管理の「データ元」の「実績」で管理する人（データ元を書き換えられる人）が決めます。"
            },
        }
    }

    /// 間を空けて探し直すか（読めないまま残らないように）: 設備を読めなかった・見ている設備のファイルが見つからない・開ける設備が無い。
    pub fn heals(&self, key: &str, kind: &str) -> bool {
        !self.error.is_empty()
            || matches!(kind, "missing" | "unreachable" | "unknown")
            || key.is_empty() && self.list.iter().any(|e| e.missing)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn got(list: &[(&str, &str, &str)]) -> Equips {
        let items: Vec<Value> =
            list.iter().map(|(k, n, st)| json!({"key": k, "name": n, "state": st, "file": format!("実績_{n}.sqlite3")})).collect();
        Equips::take(&Ok(json!({"items": items, "canEdit": true})))
    }

    /// 開く設備: 覚えた物 → 同じ名前 → 最初の開ける物。読み直しで一瞬見えないだけなら、ほかへ移らない
    #[test]
    fn next_keeps_the_place() {
        let e = got(&[("a", "ANF", "missing"), ("b", "CR1", "ok"), ("c", "CR2", "renamed")]);
        assert_eq!((e.next("c", "", true).as_str(), e.next("", "", true).as_str()), ("c", "b"));
        assert_eq!((e.next("a", "ANF", true).as_str(), e.next("a", "ANF", false).as_str()), ("b", "a"));
        assert_eq!((e.next("old", "CR2", false).as_str(), e.next("old", "無い", false).as_str()), ("c", "b"));
        assert_eq!(got(&[("a", "ANF", "missing")]).next("a", "ANF", true), "");
    }

    /// 札の説明は、見つからない・更新が止まった・名前や形式が変わった事を言い分ける
    #[test]
    fn tips_say_the_state() {
        let one = |more: Value| {
            let mut d = json!({"key": "a", "name": "ANF", "file": "実績_ANF.sqlite3", "now": "実績_ANF2.sqlite3", "state": "ok"});
            more.as_object().into_iter().flatten().for_each(|(k, v)| d[k] = v.clone());
            Equips::take(&Ok(json!({"items": [d], "staleHours": 48}))).list.remove(0)
        };
        assert_eq!(one(json!({})).tip, "ANF（実績_ANF2.sqlite3）");
        let old = one(json!({"stale": true, "ageHours": 50.4}));
        assert!(old.stale && old.tip.ends_with("\n50時間、更新されていません（48時間を過ぎると印）"));
        assert!(one(json!({"state": "reformed"})).tip.contains("形式が「実績_ANF.sqlite3」から"));
        assert!(one(json!({"state": "renamed"})).tip.contains("名前が「実績_ANF.sqlite3」から"));
        let gone = one(json!({"state": "missing"}));
        assert!(gone.missing && gone.tip.starts_with("ANF: ファイル「実績_ANF.sqlite3」が見つかりません"));
    }

    /// 選べない訳と、次にできる事（登録は、書ける人に、読めているときだけ勧める）
    #[test]
    fn empty_says_what_to_do() {
        let loose = |edit: bool, error: &str| {
            let new: Vec<Value> = (1..=9).map(|i| json!({"equipment": format!("E{i}")})).collect();
            Equips::take(&Ok(json!({"items": [], "new": new, "canEdit": edit, "error": error}))).empty()
        };
        let a = loose(true, "");
        assert_eq!((a.adopt, a.who), (9, ""));
        assert!(a.why.contains("9 個あります（E1・E2・E3・E4・E5・E6・E7・E8 ほか）"));
        assert_eq!((loose(false, "").adopt, loose(true, "届きません").adopt), (0, 0));
        assert!(!loose(false, "").who.is_empty() && loose(true, "届きません").why == "届きません");
        assert!(got(&[("a", "ANF", "missing")]).empty().why.starts_with("表示できる設備の"));
        assert!(got(&[]).empty().why.contains("まだ登録されていません"));
    }

    /// 並べ替えは、動いたときだけ新しい並びを返す（端を越えたら端）
    #[test]
    fn moved_stops_at_the_ends() {
        let e = got(&[("a", "A", "ok"), ("b", "B", "ok"), ("c", "C", "ok")]);
        let keys = |at| e.moved("a", at).map(|l| l.iter().map(|x| x.key.as_str()).collect::<String>());
        assert_eq!((keys(1), keys(9), keys(0)), (Some("bac".into()), Some("bca".into()), None));
        assert!(e.moved("x", 0).is_none());
    }

    /// 見つからない・届かないあいだだけ探し直す
    #[test]
    fn heals_only_while_unreadable() {
        let e = got(&[("a", "A", "ok"), ("b", "B", "missing")]);
        assert_eq!(["", "copying", "missing", "unreachable", "unknown"].map(|k| e.heals("a", k)), [false, false, true, true, true]);
        assert!(e.heals("", "") && !got(&[]).heals("", "") && Equips::take(&Err("×".into())).heals("a", ""));
    }
}

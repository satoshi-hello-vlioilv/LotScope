//! 集計表の「組み方」のプリセット（段 G4-3。今の画面の lotlist-pivot.js のプリセットの節）。
//! 組み方 … 行・列・値・図の形・小計・総計・月で区切る・数値ラベルの組。置き場は 自分だけ・全員（共有）・全員の既定 の 3 つ。
//! 組み込みの物は、列を役（$weight など）で書いてあり、いま見ている表の列に当てはめてから使う（表が替わると当てはまる列も替わる）。
//! 「すぐに見る」は、組み方から自分の ID ごとに選んだ並び（選んでいなければ全員の既定）。

use super::boards::{id_text, ORDER};
use super::compose::meas_label;
use super::dash::scope_name;
use super::pivot::Roles;
use super::ptable::dim_name;
use super::slice::truthy;
use super::visual;
use serde::Serialize;
use serde_json::{json, Value};

/// 組み方の名前の長さ（字）。
pub const NAME_MAX: usize = 40;
/// 当てたあとに変えた組み方の印
pub const MOVED: &str = "変えた";

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

fn arr(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or(&[])
}

/// 役の名前（当てはまらなかったときに言う）。
const ROLES: [(&str, &str); 6] = [
    ("$date", "日付の列"),
    ("$weight", "量の数の列（重量など）"),
    ("$num2", "2 つ目の数の列"),
    ("$few1", "種類の少ない列"),
    ("$few2", "2 つ目の種類の少ない列"),
    ("$lot", "ロット番号の列"),
];

/// 役 → この表の列。
fn role<'a>(r: &'a Roles, k: &str) -> Option<&'a str> {
    match k {
        "$date" => &r.date,
        "$weight" => &r.weight,
        "$num2" => &r.num2,
        "$few1" => &r.few1,
        "$few2" => &r.few2,
        "$lot" => &r.lot,
        _ => &None,
    }
    .as_deref()
}

fn role_name(k: &str) -> &str {
    ROLES.iter().find(|x| x.0 == k).map_or(k, |x| x.1)
}

/// 組み方の中身（bodyOf）: 比べる所・保存する所だけを、決まった形にそろえる（値の計算・小数の桁は持たない）。
pub fn body_of(b: &Value) -> Value {
    let dim = |d: &Value| {
        let mut x = json!({"column": s(d, "column"), "part": s(d, "part")});
        for k in ["width", "origin"] {
            if let Some(n) = d[k].as_f64() {
                x[k] = json!(n);
            }
        }
        x
    };
    let dims = |k: &str| arr(&b[k]).iter().map(dim).collect::<Vec<_>>();
    let meas = |m: &Value| match s(m, "agg") {
        a @ ("count" | "lots") => json!({"agg": a}),
        a => json!({"agg": a, "column": s(m, "column")}),
    };
    let chart = match s(b, "chart") {
        "" => "time",
        k => k,
    };
    json!({"rows": dims("rows"), "cols": dims("cols"), "measures": arr(&b["measures"]).iter().map(meas).collect::<Vec<_>>(), "chart": chart,
        "sub": truthy(&b["sub"]), "grand": truthy(&b["grand"]), "chartAt": b["chartAt"].as_u64().unwrap_or(0),
        "split": truthy(&b["split"]), "labels": truthy(&b["labels"])})
}

/// 組み方 1 つ（役を、この表の列に当てはめた物）。
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: String,
    /// 覚えに書く形（組み込みは字・ほかは数）
    pub key: Value,
    pub name: String,
    pub scope: String,
    pub body: Value,
    /// この表に当てはまらなかった役の名前（あれば使えない）
    pub missing: Vec<String>,
    pub star: bool,
    pub builtin: bool,
    pub edit: bool,
    pub rev: u64,
}

impl Item {
    fn new(p: &Value, r: &Roles, label: &dyn Fn(&str) -> String) -> Self {
        let mut missing: Vec<String> = Vec::new();
        let mut col = |c: &str| -> Value {
            if !c.starts_with('$') {
                return json!(c);
            }
            let got = role(r, c);
            let why = role_name(c).to_string();
            if got.is_none() && !missing.contains(&why) {
                missing.push(why);
            }
            json!(got)
        };
        let mut body = p["body"].clone();
        for k in ["rows", "cols", "measures"] {
            for d in body[k].as_array_mut().into_iter().flatten().filter(|d| !s(d, "column").is_empty()) {
                d["column"] = col(s(d, "column"));
            }
        }
        let name =
            ROLES.iter().fold(s(p, "name").to_string(), |t, (k, or)| t.replace(k, &role(r, k).map_or_else(|| or.to_string(), label)));
        Self {
            id: id_text(&p["id"]),
            key: p["id"].clone(),
            name,
            scope: s(p, "scope").into(),
            body,
            missing,
            star: truthy(&p["standard"]),
            builtin: truthy(&p["builtin"]),
            edit: truthy(&p["canEdit"]),
            rev: p["rev"].as_u64().unwrap_or(0),
        }
    }

    pub fn chart(&self) -> &str {
        s(&self.body, "chart")
    }

    /// この表で使えない訳（使えれば空）。
    fn why(&self) -> String {
        if self.missing.is_empty() {
            String::new()
        } else {
            format!("この表には {} が無いので使えません", self.missing.join("・"))
        }
    }

    /// 中身を 1 行で（日付（年月）・縦棒 …）。
    fn inside(&self, look: &Value, label: &dyn Fn(&str) -> String) -> String {
        let named = |d: &Value| {
            let mut d = d.clone();
            d["column"] = json!(label(s(&d, "column")));
            d
        };
        let dims = |k: &str| {
            let all: Vec<String> = arr(&self.body[k])
                .iter()
                .map(|d| if d["column"].is_null() { "—".to_string() } else { dim_name(&named(d), look) })
                .collect();
            all.join(" ＞ ")
        };
        let vals: Vec<String> = arr(&self.body["measures"]).iter().map(|m| meas_label(&named(m))).collect();
        let on = |k: &str, t: &str| if truthy(&self.body[k]) { t.to_string() } else { String::new() };
        let all = [
            dims("rows"),
            Some(dims("cols")).filter(|c| !c.is_empty()).map_or(String::new(), |c| format!("列 {c}")),
            vals.join("・"),
            visual::name(self.chart()).to_string(),
            on("split", "月で区切る"),
            on("labels", "数値ラベル"),
        ];
        all.into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ・ ")
    }
}

/// 組み方を当てた結果。
#[derive(Clone, Debug, PartialEq)]
pub struct Applied {
    /// 組み方に入れる形（行・列・値と、図の形・印）
    pub body: Value,
    pub said: String,
    /// この表に無くて外した物があるか
    pub lost: bool,
}

/// 組み方の一覧。
#[derive(Clone, Debug, Default)]
pub struct Presets {
    pub loaded: bool,
    pub items: Vec<Item>,
    /// 自分の ID（分からなければ空。すぐに見るを選べない）
    pub login: String,
    pub edit_all: bool,
    pub edit_default: bool,
    /// 組み方が空のまま開いたときに当てる物
    pub standard: Option<String>,
    /// すぐに見るの並び（id）・自分で選んだ並びか
    pub quick: Vec<String>,
    pub custom: bool,
    /// 読めない行があったときの知らせ
    pub skip: usize,
    /// 着いた答え（表の列が替わったら、役を当て直す）
    raw: Value,
    /// どの元の組み方か（lot・work）
    pub source: &'static str,
    /// 作業日の名に添える日付の数え方（{"basis": …}）
    pub look: Value,
}

impl Presets {
    pub fn new(d: Value, r: &Roles, label: &dyn Fn(&str) -> String) -> Self {
        let mut p = Self {
            loaded: true,
            login: s(&d, "login").into(),
            edit_all: truthy(&d["canEditCommon"]),
            edit_default: truthy(&d["canEditDefault"]),
            standard: Some(id_text(&d["standardId"])).filter(|x| !x.is_empty()),
            quick: arr(&d["quick"]).iter().map(id_text).collect(),
            custom: truthy(&d["quickCustom"]),
            skip: ["skipped", "quickSkipped"].iter().map(|k| arr(&d[*k]).len()).sum(),
            raw: d,
            ..Default::default()
        };
        p.fit(r, label);
        p
    }

    /// 役を、いまの表の列に当てはめ直す。
    pub fn fit(&mut self, r: &Roles, label: &dyn Fn(&str) -> String) {
        self.items = arr(&self.raw["items"]).iter().map(|p| Item::new(p, r, label)).collect();
    }

    pub fn item(&self, id: &str) -> Option<&Item> {
        self.items.iter().find(|p| p.id == id)
    }

    fn picks(&self) -> Vec<&Item> {
        self.quick.iter().filter_map(|k| self.item(k)).collect()
    }

    /// いまの組み方に当たる物と、当てたあとに変えたか。同じ中身の物が先・無ければ最後に当てた物。
    pub fn now(&self, st: &Value) -> Option<(&Item, bool)> {
        let b = body_of(st);
        // 最後に当てた物も同じ中身なら、それを先に見る（同じ中身の物が 2 つあっても、押した方に印が付く）
        let last = self.item(&id_text(&st["preset"]));
        let same = |p: &&Item| p.missing.is_empty() && body_of(&p.body) == b;
        match last.filter(same).or_else(|| self.items.iter().find(same)) {
            Some(p) => Some((p, false)),
            None => last.map(|p| (p, true)),
        }
    }

    /// 当てる: この表に無いカラムの段・値は外して知らせる。行の段が 1 つも残らなければ当てない（Err は訳）。
    pub fn apply(&self, id: &str, has: &dyn Fn(&str) -> bool, label: &dyn Fn(&str) -> String) -> Result<Applied, String> {
        let p = self.item(id).ok_or("その組み方が見つかりません")?;
        let mut lost: Vec<String> = p.missing.clone();
        let mut body = body_of(&p.body);
        for k in ["rows", "cols", "measures"] {
            if let Some(list) = body[k].as_array_mut() {
                list.retain(|d| {
                    let c = s(d, "column");
                    let ok = k == "measures" && matches!(s(d, "agg"), "count" | "lots") || has(c);
                    // 行と値の両方に置いてあっても、名は 1 回
                    let name = label(c);
                    if !ok && !c.is_empty() && !lost.contains(&name) {
                        lost.push(name);
                    }
                    ok
                });
            }
        }
        let gone = if lost.is_empty() { "—".to_string() } else { lost.join("・") };
        if arr(&body["rows"]).is_empty() {
            return Err(format!("組み方「{}」の行の段（{gone}）がこの表に無いので、当てられません", p.name));
        }
        let said = match lost.is_empty() {
            true => format!("組み方「{}」を当てました", p.name),
            false => format!("組み方「{}」を当てました。この表に無い {gone} は外しました", p.name),
        };
        Ok(Applied { body, said, lost: !lost.is_empty() })
    }

    /// すぐに見るに出す・外す（出すと並びの終わりに付く）。
    pub fn pinned(&self, id: &str) -> Vec<String> {
        let mut keys: Vec<String> = self.quick.iter().filter(|k| *k != id).cloned().collect();
        if keys.len() == self.quick.len() {
            keys.push(id.into());
        }
        keys
    }

    /// すぐに見るの札を、見えている並びで d だけ動かす。端からは動かない（番号でなく id で指す: 待つ間に並びが替わっても、押した物が動く）。
    pub fn moved(&self, id: &str, d: isize) -> Option<Vec<String>> {
        let mut keys: Vec<String> = self.picks().iter().map(|p| p.id.clone()).collect();
        let i = keys.iter().position(|k| k == id)?;
        let j = i.checked_add_signed(d).filter(|j| *j < keys.len())?;
        keys.swap(i, j);
        Some(keys)
    }
}

/// すぐに見るの札。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Chip {
    pub id: String,
    pub name: String,
    pub chart: String,
    /// "on"（当てたまま）・"moved"（当てたあとに変えた）・""
    pub mark: &'static str,
    pub star: bool,
    pub off: bool,
    #[serde(skip)]
    pub tip: String,
}

/// 組み方の面の 1 行。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Line {
    pub id: String,
    pub name: String,
    pub chart: String,
    pub inside: String,
    pub now: bool,
    /// いまの組み方だが、当てたあとに変えた
    pub moved: bool,
    pub pin: bool,
    /// 使えない訳（使えれば空）
    pub off: String,
    /// "★"（最初に当てる物）・"☆"（同じ置き場の★だが、ほかの★が勝つ）・""
    pub star: &'static str,
    pub edit: bool,
}

/// 組み方の面の置き場ごとの節。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Sec {
    pub scope: &'static str,
    pub lines: Vec<Line>,
    pub empty: &'static str,
}

/// 見せる値（すぐに見る・組み方のボタンと、開いた面）。
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Vm {
    pub chips: Vec<Chip>,
    /// いまの組み方の名前（すぐに見るの札に無いときだけボタンに出す）と、当てたままか
    pub name: String,
    pub on: bool,
    pub secs: Vec<Sec>,
    pub custom: bool,
}

impl Presets {
    fn is_std(&self, p: &Item) -> bool {
        self.standard.as_deref() == Some(p.id.as_str())
    }

    pub fn vm(&self, st: &Value, open: bool, label: &dyn Fn(&str) -> String) -> Vm {
        let now = self.now(st);
        let picks = self.picks();
        let chip = |p: &&Item| {
            let mark = match now {
                Some((n, false)) if n.id == p.id => "on",
                Some((n, true)) if n.id == p.id => "moved",
                _ => "",
            };
            let why = p.why();
            let mut tip = if why.is_empty() {
                format!("{}\n{}（{}）を当てます", p.name, p.inside(&self.look, label), scope_name(&p.scope))
            } else {
                why.clone()
            };
            if self.is_std(p) {
                tip += "\n★ … 組み方が空のまま集計表を開くと、これを当てます";
            }
            if mark == "moved" {
                tip += "\nいまは、当てたあとに変えています（押すと当て直します）";
            }
            Chip { id: p.id.clone(), name: p.name.clone(), chart: p.chart().into(), mark, star: self.is_std(p), off: !why.is_empty(), tip }
        };
        let line = |p: &Item| Line {
            id: p.id.clone(),
            name: p.name.clone(),
            chart: p.chart().into(),
            inside: p.inside(&self.look, label),
            now: now.is_some_and(|(n, _)| n.id == p.id),
            moved: now.is_some_and(|(n, moved)| moved && n.id == p.id),
            pin: self.quick.contains(&p.id),
            off: p.why(),
            star: match (p.star, self.is_std(p)) {
                (_, true) => "★",
                (true, false) => "☆",
                _ => "",
            },
            edit: p.edit,
        };
        let sec = |k: &&'static str| Sec {
            scope: k,
            lines: self.items.iter().filter(|p| p.scope == **k).map(line).collect(),
            empty: match *k {
                "me" if self.login.is_empty() => "ログイン ID が分からないので置けません",
                "me" => "まだありません。右でいまの形を保存できます",
                _ => "まだありません",
            },
        };
        let name = now.filter(|(p, _)| !picks.iter().any(|x| x.id == p.id));
        Vm {
            chips: picks.iter().map(chip).collect(),
            name: name.map_or(String::new(), |(p, _)| p.name.clone()),
            on: now.is_some_and(|x| !x.1),
            secs: if open { ORDER.iter().map(sec).collect() } else { Vec::new() },
            custom: self.custom,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn label(c: &str) -> String {
        c.trim_start_matches("Q_").to_string()
    }

    fn roles() -> Roles {
        Roles { date: Some("Q_発生日".into()), weight: Some("重量".into()), few1: Some("設備".into()), ..Default::default() }
    }

    fn made() -> Presets {
        let body = |rows: Value, cols: Value| json!({"rows": rows, "cols": cols, "measures": [{"agg": "count"}], "chart": "time", "sub": true, "grand": true});
        let d = json!({"login": "u1", "standardId": 7, "quick": ["b:ym", 7, "b:pair"], "items": [
            {"id": "b:ym", "name": "$date（年月）ごとの件数", "scope": "default", "builtin": true, "body": body(json!([{"column": "$date", "part": "ym"}]), json!([]))},
            {"id": "b:pair", "name": "$few1×$few2", "scope": "default", "builtin": true,
             "body": body(json!([{"column": "$few1", "part": ""}]), json!([{"column": "$few2", "part": ""}]))},
            {"id": 7, "name": "設備と工程", "scope": "me", "standard": true, "canEdit": true, "rev": 3,
             "body": body(json!([{"column": "設備", "part": ""}, {"column": "工程", "part": ""}]), json!([]))}]});
        Presets::new(d, &roles(), &label)
    }

    /// 組み込みの組み方の役は、いま見ている表の列に当てはまる。当てはまる列が無い役は、訳を言って使えなくする。
    #[test]
    fn roles_take_the_columns_of_the_table() {
        let p = made();
        let ym = p.item("b:ym").unwrap();
        assert_eq!((ym.name.as_str(), &ym.body["rows"][0]["column"]), ("発生日（年月）ごとの件数", &json!("Q_発生日")));
        let v = p.vm(&Value::Null, true, &label);
        assert_eq!(
            v.chips.iter().map(|c| (c.name.as_str(), c.off)).collect::<Vec<_>>(),
            [("発生日（年月）ごとの件数", false), ("設備と工程", false), ("設備×2 つ目の種類の少ない列", true)]
        );
        assert_eq!(v.secs[2].lines[1].off, "この表には 2 つ目の種類の少ない列 が無いので使えません");
    }

    /// この表に無いカラムの段は外して知らせ、行の段が 1 つも残らなければ当てない。
    #[test]
    fn what_the_table_lacks_is_dropped_and_said() {
        let p = made();
        let got = p.apply("7", &|c| c == "設備", &label).unwrap();
        assert_eq!(got.body["rows"], json!([{"column": "設備", "part": ""}]));
        assert_eq!(got.said, "組み方「設備と工程」を当てました。この表に無い 工程 は外しました");
        // 行と値の両方に置いた列が無くても、名は 1 回だけ言う
        let mut twice = p.clone();
        let i = twice.items.iter().position(|x| x.id == "7").unwrap();
        twice.items[i].body["measures"] = json!([{"agg": "sum", "column": "工程"}]);
        assert!(twice.apply("7", &|c| c == "設備", &label).unwrap().said.ends_with("この表に無い 工程 は外しました"));
        let none = p.apply("7", &|_| false, &label).unwrap_err();
        assert_eq!(none, "組み方「設備と工程」の行の段（設備・工程）がこの表に無いので、当てられません");
    }

    /// 当てたままなら印・変えたら「変えた」。値の計算を足しただけでは変えたと言わない（組み方は値の計算を持たない）。
    #[test]
    fn the_mark_follows_what_was_changed() {
        let p = made();
        let mut st = p.apply("7", &|_| true, &label).unwrap().body;
        st["preset"] = json!(7);
        assert!(matches!(p.now(&st), Some((x, false)) if x.id == "7"));
        st["measures"][0]["expr"] = json!("÷1000");
        assert!(matches!(p.now(&st), Some((x, false)) if x.id == "7"));
        st["chart"] = json!("bar");
        assert!(matches!(p.now(&st), Some((x, true)) if x.id == "7"));
        assert_eq!(p.vm(&st, false, &label).chips[1].mark, "moved");
        // すぐに見るの札に無い組み方は、ボタンに名前を出す
        let mut q = p.clone();
        q.quick.retain(|k| k != "7");
        assert_eq!(q.vm(&st, false, &label).name, "設備と工程");
        assert_eq!(p.vm(&st, false, &label).name, "");
    }

    /// すぐに見るの並び: 押すと終わりに足す・もう一度で外す。端からは動かさない。
    #[test]
    fn the_quick_row_can_be_arranged() {
        let p = made();
        assert_eq!(p.pinned("7"), ["b:ym", "b:pair"]);
        assert_eq!(Presets { quick: p.pinned("7"), ..p.clone() }.pinned("7"), ["b:ym", "b:pair", "7"]);
        assert_eq!(p.moved("b:ym", 1).unwrap(), ["7", "b:ym", "b:pair"]);
        assert_eq!((p.moved("b:ym", -1), p.moved("b:pair", 1), p.moved("無い", 1)), (None, None, None));
    }
}

//! 稼働を見る形の組み方の見せる値（段 G2c-4f。いまはガントだけ。ABC 分析・ロットの流れは次の段で同じ所に足す）。
//!
//! 稼働を見る形は行・列・値で組まない。② の文の代わりに、作業の区間（作業開始・作業終了の列）と棒の色分け・棒の字を選ぶ。カラムの欄の札は
//! 1 つ（［色］）。決まりは今の画面の dashboard-editor.js の opsHtml・stampRows・fieldsBody の稼働の枝と同じ。

use super::compose::{Compose, FRow, Fields, FxHead, FxLine, Opt};
use super::panel::{arr, s};
use super::slice::truthy;
use serde::Serialize;
use serde_json::{json, Value};

/// 行の中の物。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum Ctl {
    /// 選ぶ欄（名前・いまの字）
    Sel(&'static str, String),
    Word(&'static str),
    /// 次の段に置く小さな字
    Hint(String),
}

/// ② の稼働の組み方。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Ops {
    pub rows: Vec<(&'static str, Vec<Ctl>)>,
    pub hint: &'static str,
}

/// 選ぶ欄の名前（組みの ops の鍵は「de-o」の後ろ）
pub const SELECTS: [&str; 4] = ["de-ostart", "de-oend", "de-ocolor", "de-olabel"];

const HINT: &str = "稼働率 ＝ 作業していた時間 ÷ 勤務時間（マスタ管理の「勤務体系」の直の時間。勤務の外の稼働は分母にも入れず、行の説明に出します）。分割したロット（作業開始が同じ行）は 1 作業です。";
const PICK_HINT: &str = "［色］を押すと、その列の値ごとに棒の色を分けます（計算列も使えます）";

/// この段で組める稼働の形か。
pub fn ported(p: &Value) -> bool {
    s(p, "visual") == "gantt"
}

/// 値の種類が少ない列（色分けの札に出す）。日付・時刻の列と、値の種類の多い数の列は外す
fn pickable(f: &Value) -> bool {
    let (c, kinds) = (s(f, "column"), f["kinds"].as_i64().unwrap_or(0));
    !truthy(&f["date"])
        && !["年月日", "日時", "時分秒", "時刻"].iter().any(|w| c.contains(w))
        && (!truthy(&f["numeric"]) || (1..=60).contains(&kinds))
}

fn few(f: &Value) -> bool {
    pickable(f) && (1..=60).contains(&f["kinds"].as_i64().unwrap_or(0))
}

/// 形の合う答え（前の形の答えは使わない）
fn mine<'a>(p: &Value, ans: Option<&'a Value>) -> Option<&'a Value> {
    ans.filter(|a| s(a, "kind") == s(p, "visual"))
}

/// 選ぶ欄の選びと、いまの鍵。ans は組んでいるパネルの答え（自動で選んだ列の名前）。
pub fn opts(c: &Compose, name: &str, ans: Option<&Value>) -> Option<(Vec<Opt>, String)> {
    let key = SELECTS.iter().find(|x| **x == name)?.strip_prefix("de-o")?;
    let cur = s(&c.p["ops"], key).to_string();
    let fs: Vec<&Value> = c.all_fields().iter().filter(|f| !truthy(&f["error"])).collect();
    let one = |k: &str, n: String, g: Option<&str>| (k.to_string(), n, false, g.map(str::to_string));
    let name_of = |f: &Value| s(f, "column").to_string();
    let list = match key {
        "color" => {
            let mut v = vec![one("", "なし（作業は 1 色）".into(), None)];
            v.extend(fs.iter().filter(|f| few(f)).map(|f| one(s(f, "column"), name_of(f), None)));
            v
        }
        "label" => {
            let mut v = vec![one("", "ロット番号".into(), None)];
            v.extend(fs.iter().filter(|f| !truthy(&f["numeric"])).map(|f| one(s(f, "column"), name_of(f), None)));
            v
        }
        _ => {
            let (word, found, words) = if key == "start" {
                ("作業開始", "startColumn", ["開始", "着手"])
            } else {
                ("作業終了", "endColumn", ["終了", "完了"])
            };
            let marked = fs.iter().any(|f| truthy(&f["stamp"]));
            let xs: Vec<&&Value> = fs
                .iter()
                .filter(
                    |f| if marked { truthy(&f["stamp"]) } else { truthy(&f["date"]) || words.iter().any(|w| s(f, "column").contains(w)) },
                )
                .collect();
            let auto = mine(&c.p, ans).map(|a| s(a, found)).filter(|x| !x.is_empty());
            let auto = auto.map(str::to_string).unwrap_or_else(|| format!("{word}の列を探す"));
            let mut v = vec![one("", format!("自動（{auto}）"), None)];
            // 選んだ列が日時と読めなくなった（式を替えた）ときは、黙って外さずに残す
            if !cur.is_empty() && !xs.iter().any(|f| s(f, "column") == cur) {
                v.push(one(&cur, format!("{cur}（日時と読めません）"), None));
            }
            for (calc, g) in [(false, "元の列（日付と時刻）"), (true, "計算列（日付と時刻）")] {
                v.extend(xs.iter().filter(|f| truthy(&f["calc"]) == calc).map(|f| {
                    let tag = if truthy(&f["numeric"]) { "（数の日時）" } else { "" };
                    one(s(f, "column"), format!("{}{}{tag}", if calc { "ƒx " } else { "" }, s(f, "column")), Some(g))
                }));
            }
            v
        }
    };
    Some((list, cur))
}

/// 10/02 07:10
fn md(t: &str) -> String {
    match (t.get(5..7), t.get(8..10), t.get(11..16)) {
        (Some(m), Some(d), Some(h)) => format!("{m}/{d} {h}"),
        _ => t.to_string(),
    }
}

/// ② の行。
pub fn vm(c: &Compose, ans: Option<&Value>) -> Option<Ops> {
    if !ported(&c.p) {
        return None;
    }
    let sel = |name: &'static str| {
        let (list, cur) = opts(c, name, ans).unwrap_or_default();
        // 列の札を読んでいる間も、選んだ列の名前を出す
        Ctl::Sel(name, list.into_iter().find(|o| o.0 == cur).map(|o| o.1).unwrap_or(cur))
    };
    let mut end = vec![sel("de-oend")];
    // いまの答えの最初の作業: 選んだ 2 つの列が日時と読めたかを確かめられる
    let first = mine(&c.p, ans).and_then(|a| arr(&a["equips"]).iter().find_map(|e| arr(&e["ops"]).first()));
    if let Some(o) = first {
        let to = o[1].as_str().filter(|t| !t.is_empty()).map(md).unwrap_or_else(|| "（終了なし）".into());
        end.push(Ctl::Hint(format!("読めた例: {} → {to}", md(o[0].as_str().unwrap_or("")))));
    }
    Some(Ops {
        rows: vec![
            ("作業開始", vec![sel("de-ostart")]),
            ("作業終了", end),
            ("色分け", vec![sel("de-ocolor"), Ctl::Word("棒の字"), sel("de-olabel")]),
        ],
        hint: HINT,
    })
}

/// 選ぶ欄で選んだ（空は消す）。
pub fn set(p: &mut Value, name: &str, v: &str) {
    let Some(key) = name.strip_prefix("de-o") else { return };
    if !p["ops"].is_object() {
        p["ops"] = json!({});
    }
    if v.is_empty() {
        p["ops"].as_object_mut().map(|o| o.remove(key));
    } else {
        p["ops"][key] = json!(v);
    }
}

/// カラムの欄の札［色］を押した（もう一度押すと外す）。
pub fn pick(p: &mut Value, col: &str) {
    let v = if s(&p["ops"], "color") == col { "" } else { col };
    set(p, "de-ocolor", v);
}

/// カラムの欄: 色分けに使える列に［色］。このパネルで作った列は、色に使えない物（日付など）も直せるように後ろへ並べる。
pub fn fields(c: &Compose) -> Fields {
    let ql = c.q.trim().to_lowercase();
    let hit = |f: &&Value| !truthy(&f["error"]) && (ql.is_empty() || s(f, "column").to_lowercase().contains(&ql));
    let calc = &c.p["calc"];
    let own = |f: &Value| arr(&calc["own"]).iter().any(|n| *n == f["column"]);
    let row = |f: &Value, sub: String, btn: Option<bool>| FRow {
        key: s(f, "column").into(),
        name: s(f, "column").into(),
        fx: truthy(&f["calc"]).then(|| FxLine {
            formula: s(&calc["formulas"], s(f, "column")).into(),
            kind: sub.clone(),
            bad: false,
            mine: own(f),
        }),
        sub,
        special: false,
        used: btn == Some(true),
        off: false,
        btns: [None, None, btn],
        word: Some("色"),
    };
    let color = s(&c.p["ops"], "color");
    let kinds = |f: &Value| {
        if truthy(&f["many"]) {
            "1,000 種類以上".to_string()
        } else if truthy(&f["blankOnly"]) {
            "空欄だけ".into()
        } else {
            format!("{}{} 種類", if truthy(&f["numeric"]) { "数 · " } else { "" }, f["kinds"].as_i64().unwrap_or(0))
        }
    };
    let all: Vec<&Value> = c.all_fields().iter().filter(hit).collect();
    let mut rows: Vec<FRow> = all.iter().filter(|f| pickable(f)).map(|f| row(f, kinds(f), Some(s(f, "column") == color))).collect();
    rows.extend(all.iter().filter(|f| !pickable(f) && truthy(&f["calc"]) && own(f)).map(|f| {
        let sub = format!("{}作業開始・作業終了などに使えます", if truthy(&f["date"]) { "日付 · " } else { "" });
        row(f, sub, None)
    }));
    Fields::Rows { rows, fx: Some(FxHead { n: 0, bad: 0, folded: false }), fx_at: 0, raw_at: None, hint: PICK_HINT.into() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gantt() -> Compose {
        let f = |c: &str, extra: Value| {
            let mut o = json!({"column": c, "kinds": 3});
            o.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
            o
        };
        Compose {
            p: json!({"visual": "gantt", "source": "work", "ops": {"start": "前の式"}, "calc": {"own": ["始め"], "formulas": {"始め": "[開始]"}}}),
            fields: Some(json!({"fields": [
                f("開始", json!({"many": true, "kinds": 1000, "stamp": true})),
                f("作業開始日時", json!({"stamp": true})),
                f("板厚", json!({"numeric": true, "kinds": 5})),
                f("重量", json!({"numeric": true, "kinds": 900})),
                f("区分", json!({})),
                f("始め", json!({"date": true, "calc": true, "stamp": true})),
                f("壊れ", json!({"error": "読めません"}))]})),
            ..Default::default()
        }
    }

    #[test]
    fn columns_for_color_and_times() {
        let mut c = gantt();
        let names = |v: (Vec<Opt>, String)| v.0.into_iter().map(|o| o.1).collect::<Vec<_>>();
        assert_eq!(
            names(opts(&c, "de-ocolor", None).unwrap()),
            ["なし（作業は 1 色）", "板厚", "区分"],
            "種類の多い列・日時は色に出さない"
        );
        assert_eq!(names(opts(&c, "de-olabel", None).unwrap()), ["ロット番号", "開始", "作業開始日時", "区分", "始め"]);
        let ans = json!({"kind": "gantt", "startColumn": "開始", "equips": [{"ops": []}, {"ops": [["2026-10-02 07:10:00", null]]}]});
        assert_eq!(
            names(opts(&c, "de-ostart", Some(&ans)).unwrap()),
            ["自動（開始）", "前の式（日時と読めません）", "開始", "作業開始日時", "ƒx 始め"],
            "読めなくなった列も黙って外さない"
        );
        let old = json!({"kind": "time", "startColumn": "開始"});
        assert_eq!(names(opts(&c, "de-oend", Some(&old)).unwrap())[0], "自動（作業終了の列を探す）", "前の形の答えは使わない");
        assert_eq!(vm(&c, Some(&ans)).unwrap().rows[1].1[1], Ctl::Hint("読めた例: 10/02 07:10 → （終了なし）".into()));
        let Fields::Rows { rows, .. } = fields(&c) else { panic!() };
        assert_eq!(
            rows.iter().map(|r| (r.key.as_str(), r.btns[2])).collect::<Vec<_>>(),
            [("開始", Some(false)), ("板厚", Some(false)), ("区分", Some(false)), ("始め", None)],
            "自分で作った日付の列は、直せるように後ろへ"
        );
        pick(&mut c.p, "区分");
        assert_eq!(c.p["ops"]["color"], "区分");
        pick(&mut c.p, "区分");
        set(&mut c.p, "de-ostart", "");
        assert_eq!(c.p["ops"], json!({}), "もう一度押す・自動に戻すと消える");
        c.p["visual"] = json!("abc");
        assert!(vm(&c, None).is_none());
    }
}

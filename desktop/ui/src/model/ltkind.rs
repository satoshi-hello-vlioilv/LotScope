//! 長期推移の「見るもの」（段 G2c-4e。今の画面の dashboard-editor.js の LT_KINDS・setLtKind・ltCtlHtml・ltOptsHtml）:
//! 量（月平均）か、実力（出来高 ÷ あたりの基準）を 1 か所で選ぶ。選ぶと値・割る数・形・行の段・期間がそろう。

use super::compose::{is_month_dim, Compose};
use super::long::{Opts, CAP};
use super::panel::{arr, s};
use super::series::ADDITIVE;
use super::slice::truthy;
use serde::Serialize;
use serde_json::{json, Value};

/// 鍵・名前・式・説明（札の一言）。
pub const KINDS: [(&str, &str, &str, &str); 5] = [
    ("sum", "量", "月平均", "出来高をそのまま。過去の年は月平均"),
    ("day", "日量", "÷ 換算稼働日", "稼働直 ÷ 1日の直数。止まった直を除いた 1 日あたり"),
    ("shift", "直あたり", "÷ 稼働直", "作った直 1 つあたり"),
    ("wday", "稼働日あたり", "÷ 稼働日", "作った日 1 日あたり（直の数は見ない）"),
    ("cal", "暦日あたり", "÷ 期間の日数", "止まった日も含めた暦の 1 日あたり"),
];

/// 区切り・平均線の選び（鍵・名前）。
const SPANS: [(&str, &str); 2] = [("year", "年（1〜12月）"), ("fy", "年度")];
const AVGS: [(&str, &str); 4] = [("both", "両方"), ("cur", "今年だけ"), ("past", "過去だけ"), ("none", "なし")];

/// 札 1 枚（鍵・名前・添え・選んでいるか）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Card {
    pub key: String,
    pub name: String,
    pub small: String,
    pub on: bool,
}

/// 「何の推移を見るか」（② 数え方の頭）: 5 枚の札・選んだ物の一言（2 つ目は括弧の中の 1 つの塊）・区切り・年度の始まりの月・平均線。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LtCtl {
    pub cards: Vec<Card>,
    pub hint: (String, String),
    pub span: Vec<Card>,
    pub fy: Option<i64>,
    pub avg: Vec<Card>,
}

/// 見るものの鍵の基準の名前（CAP_BASE）。
fn base_of(k: &str) -> &'static str {
    CAP.iter().find(|x| x.0 == k).map_or("", |x| x.1)
}

/// いまの見るもの（長期推移・設備の実力でなければ None）。
pub fn kind(p: &Value) -> Option<&'static str> {
    match s(p, "visual") {
        "longterm" => Some("sum"),
        "capacity" => Some(CAP[Opts::of(&p["fmt"]).per].0),
        _ => None,
    }
}

/// 区切り・平均線を変える（既定は書かない: 年・両方）。k は span・fy・avg。
pub fn set_opt(p: &mut Value, k: &str, v: &str) {
    let mut o = p["fmt"]["lt"].as_object().cloned().unwrap_or_default();
    match (k, v) {
        ("span", "fy") => {
            o.insert("span".into(), json!("fy"));
            if !o.get("fy").is_some_and(truthy) {
                o.insert("fy".into(), json!(4));
            }
        }
        ("span", _) => {
            o.remove("span");
            o.remove("fy");
        }
        ("fy", _) => {
            o.insert("fy".into(), json!(v.parse::<u32>().unwrap_or(4)));
        }
        (_, "both") => {
            o.remove("avg");
        }
        _ => {
            o.insert("avg".into(), json!(v));
        }
    }
    super::look::set_fmt(p, "lt", if o.is_empty() { Value::Null } else { Value::Object(o) });
}

impl Compose {
    pub fn lt_vm(&self) -> Option<LtCtl> {
        let k = kind(&self.p)?;
        let cur = KINDS.iter().find(|x| x.0 == k)?;
        let o = Opts::of(&self.p["fmt"]);
        let segs = |list: &[(&str, &str)], on: &str| {
            list.iter().map(|x| Card { key: x.0.into(), name: x.1.into(), small: String::new(), on: x.0 == on }).collect::<Vec<_>>()
        };
        Some(LtCtl {
            cards: KINDS.iter().map(|x| Card { key: x.0.into(), name: x.1.into(), small: x.2.into(), on: x.0 == k }).collect(),
            hint: if k == "sum" {
                ("量＝出来高をそのまま描きます".into(), "（過去の年は月平均）".into())
            } else {
                (format!("{}＝出来高 {}。{}", cur.1, cur.2, cur.3), format!("（年の棒・平均線は Σ出来高 ÷ Σ{}）", base_of(k)))
            },
            span: segs(&SPANS, if o.fy { "fy" } else { "year" }),
            fy: o.fy.then_some(o.from),
            avg: segs(&AVGS, &o.avg),
        })
    }

    /// 見るものを選ぶ（setLtKind）: 形・値（出来高 1 つ＋基準）・行の段（作業日の年月）・期間をそろえる。→（カラムを読み直すか, 知らせ）
    pub fn set_lt_kind(&mut self, k: &str) -> (bool, Option<String>) {
        let Some(kd) = KINDS.iter().find(|x| x.0 == k) else { return (false, None) };
        let was = self.is_link();
        if was {
            self.unlink();
            self.fields = None;
        }
        let mut said: Vec<String> = Vec::new();
        let move_src = k != "sum" && s(&self.p, "source") != "work";
        let ms = arr(&self.body()["measures"]);
        let m0 = ms.iter().find(|m| s(m, "agg") != "base" && ADDITIVE.contains(&s(m, "agg")) && !truthy(&m["show"]));
        let mut num = m0.cloned().unwrap_or_else(|| json!({"agg": "lots"}));
        if move_src {
            said.push("データを作業実績に".into());
            // 値の列は前のデータの物なので、作業実績には無いことがある（列の無い値で数えると描けない）
            if !s(&num, "column").is_empty() || truthy(&num["expr"]) {
                num = json!({"agg": "lots"});
                said.push("値をロット数に".into());
            }
            self.fields = None;
            self.err.clear();
            self.eq.reset();
        }
        let old_expr = truthy(&num["expr"]);
        if let Some(o) = num.as_object_mut() {
            o.remove("per");
            if let Some(Value::String(u)) = o.get_mut("utext") {
                u.truncate(u.find('/').unwrap_or(u.len()));
            }
            if !old_expr {
                o.remove("hideExpr");
            }
        }
        // 行の段: 作業日（作業実績）か、いまの日付の段の列・最初の日付の列
        let p = &mut self.p;
        if move_src {
            p["source"] = json!("work");
            p["filters"] = json!([]);
            p["search"] = json!("");
            if let Some(o) = p.as_object_mut() {
                o.remove("equip");
                o.remove("calc");
            }
        }
        let mut lt = p["fmt"]["lt"].as_object().cloned().unwrap_or_default();
        lt.remove("per");
        if k == "sum" {
            p["visual"] = json!("longterm");
            p["body"]["measures"] = json!([num]);
        } else {
            p["visual"] = json!("capacity");
            p["body"]["measures"] = json!([num, {"agg": "base", "base": base_of(k)}]);
            if k != "day" {
                lt.insert("per".into(), json!(k));
            }
            let cols: Vec<Value> =
                arr(&p["body"]["cols"]).iter().filter(|x| matches!(s(x, "column"), "@equip" | "@egroup")).take(1).cloned().collect();
            p["body"]["cols"] = json!(cols);
        }
        super::look::set_fmt(p, "lt", if lt.is_empty() { Value::Null } else { Value::Object(lt) });
        let r0 = self.p["body"]["rows"].get(0).cloned();
        let dcol = if s(&self.p, "source") == "work" {
            Some("@workday".to_string())
        } else if let Some(r) = r0.as_ref().filter(|r| super::panel::is_time_dim(r)) {
            Some(s(r, "column").to_string())
        } else {
            self.first_date()
        };
        if let Some(c) = dcol {
            if !r0.as_ref().is_some_and(|r| s(r, "column") == c && is_month_dim(r)) {
                let d = json!({"column": c, "part": "ym"});
                said.push(format!("行を{}に", super::compose::dim_label(&d)));
                self.p["body"]["rows"] = json!([d]);
            }
            let pr = &mut self.p["period"];
            if !truthy(&pr["kind"]) {
                *pr = json!({"column": c, "kind": "years", "n": 3});
                said.push("期間を直近 3 年に".into());
            } else if s(pr, "column") != c {
                pr["column"] = json!(c);
            }
        }
        self.p["body"]["grand"] = json!(false);
        let msg = (!said.is_empty()).then(|| format!("{}にしました（{}しました）", kd.1, said.join("・")));
        (move_src || was, msg)
    }

    /// 前の版の「長期推移＋割る数（実力の基準）」を、実力の見るものにする（liftLtPer。組む所を開いたとき）。→ 知らせ
    pub fn lift_lt(&mut self) -> Option<String> {
        if self.visual() != "longterm" {
            return None;
        }
        let per = arr(&self.body()["measures"]).iter().map(|m| s(m, "per")).find(|x| !x.is_empty() && CAP.iter().any(|c| c.1 == *x))?;
        let k = CAP.iter().find(|c| c.1 == per)?.0;
        let name = KINDS.iter().find(|x| x.0 == k)?.1;
        self.set_lt_kind(k);
        Some(format!("割る数のある長期推移を「実力・{name}」の形にしました（年の棒と平均線は Σ出来高 ÷ Σ{}）", base_of(k)))
    }
}

#[cfg(test)]
mod tests {
    use super::super::compose::sync_bases;
    use super::*;

    fn c(p: Value) -> Compose {
        Compose::open(&p, &[], false)
    }

    /// 量 → 直あたり → 日量 → 量: 値・基準・列の段・期間がそろい、既定（日量）は書かない
    #[test]
    fn 見るものを選ぶ() {
        let mut x = c(json!({"id": "p", "visual": "longterm", "source": "work", "fmt": {"lt": {"avg": "cur"}},
            "body": {"rows": [{"column": "@workday", "part": "ym"}], "cols": [{"column": "@shift", "part": ""}, {"column": "@equip", "part": ""}],
                "measures": [{"agg": "avg", "column": "厚"}, {"agg": "sum", "column": "重量", "per": "稼働日", "utext": "t/日", "hideExpr": true}]}}));
        assert_eq!(kind(&x.p), Some("sum"));
        let (re, msg) = x.set_lt_kind("shift");
        assert!(!re);
        assert_eq!(msg.as_deref(), Some("直あたりにしました（期間を直近 3 年にしました）"));
        assert_eq!(x.p["visual"], "capacity");
        assert_eq!(x.p["body"]["measures"], json!([{"agg": "sum", "column": "重量", "utext": "t"}, {"agg": "base", "base": "稼働直"}]));
        assert_eq!(x.p["body"]["cols"], json!([{"column": "@equip", "part": ""}]));
        assert_eq!(x.p["fmt"]["lt"], json!({"avg": "cur", "per": "shift"}));
        assert_eq!(x.p["period"], json!({"column": "@workday", "kind": "years", "n": 3}));
        assert_eq!(x.set_lt_kind("day").1, None);
        assert_eq!(x.p["fmt"]["lt"], json!({"avg": "cur"}));
        assert_eq!(kind(&x.p), Some("day"));
        x.set_lt_kind("sum");
        assert_eq!((s(&x.p, "visual"), arr(&x.p["body"]["measures"]).len()), ("longterm", 1));
    }

    /// 作業実績でないデータから実力を選ぶ: データを替え、前のデータの列の値はロット数に
    #[test]
    fn 実力は作業実績から数える() {
        let mut x = c(json!({"id": "p", "visual": "longterm", "source": "lot", "filters": [{"column": "鋼種"}],
            "body": {"rows": [{"column": "発生日", "part": "ym"}], "measures": [{"agg": "sum", "column": "重さ"}]},
            "period": {"column": "発生日", "kind": "years", "n": 2}}));
        let (re, msg) = x.set_lt_kind("cal");
        assert!(re);
        assert_eq!(msg.as_deref(), Some("暦日あたりにしました（データを作業実績に・値をロット数に・行を作業日にしました）"));
        assert_eq!(x.p["body"]["measures"][0], json!({"agg": "lots"}));
        assert_eq!(x.p["period"], json!({"column": "@workday", "kind": "years", "n": 2}));
        assert_eq!(x.p["filters"], json!([]));
    }

    /// 前の版の「長期推移＋割る数」は開いたときに実力へ・区切りと平均線は既定を書かない
    #[test]
    fn 前の版の割る数と区切り() {
        let mut x = c(json!({"id": "p", "visual": "longterm", "source": "work", "body": {"rows": [{"column": "@workday", "part": "ym"}],
            "measures": [{"agg": "lots", "per": "換算稼働日"}]}}));
        assert!(x.lift_lt().is_some_and(|m| m.contains("「実力・日量」")));
        assert_eq!(kind(&x.p), Some("day"));
        assert_eq!(x.lift_lt(), None);
        set_opt(&mut x.p, "span", "fy");
        assert_eq!(x.p["fmt"]["lt"], json!({"span": "fy", "fy": 4}));
        assert_eq!(x.lt_vm().and_then(|v| v.fy), Some(4));
        set_opt(&mut x.p, "fy", "10");
        set_opt(&mut x.p, "avg", "none");
        assert_eq!(x.p["fmt"]["lt"], json!({"span": "fy", "fy": 10, "avg": "none"}));
        set_opt(&mut x.p, "span", "year");
        set_opt(&mut x.p, "avg", "both");
        assert!(x.p["fmt"]["lt"].is_null());
    }

    /// 日量の割る数「換算稼働日」は、作った基準の数の並びから消してあっても、パネルが定義を持つ（無いと数えられない）
    #[test]
    fn 換算稼働日の定義を持つ() {
        let mut x = c(json!({"id": "p", "visual": "longterm", "source": "work",
            "body": {"rows": [{"column": "@workday", "part": "ym"}], "measures": [{"agg": "lots"}]}}));
        x.set_lt_kind("day");
        sync_bases(&mut x.p, &json!([]));
        assert_eq!(x.p["body"]["bases"][0]["expr"], "[稼働直]÷[1日の直数]");
        x.set_lt_kind("shift");
        sync_bases(&mut x.p, &json!([]));
        assert!(x.p["body"]["bases"].is_null());
    }
}

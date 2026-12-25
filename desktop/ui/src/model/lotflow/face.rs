//! 下の段から開く面（段 G2c-4h-3。今の画面の lgRest・lgHid・lcPopHtml）: 描いていないロットの一覧・畳んだ札の一覧・色分けの面。
//! 色分けはこの PC の見え方（覚えの lcolor）で、組みの色が替えた時（base）と同じ間だけ効く。

use super::steps::name;
use super::{lt_text, Scene, ALT2, LT_COLORS};
use crate::model::gantt::CATS;
use serde::Serialize;
use serde_json::{json, Value};

/// 開く面の種類
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Which {
    /// 描いていないロット（「n／全部 ロット ▾」）
    Rest,
    /// 下の段で畳んだ、選んだロットの札（「＋n ▾」）
    Hid,
    /// 色分け（「色 ▾」）
    Color,
}

impl Which {
    /// 開く口の名（突き合わせの名と、面の置き場）
    pub fn probe(self) -> &'static str {
        match self {
            Which::Rest => "lg-shown",
            Which::Hid => "lg-hid",
            Which::Color => "lc-open",
        }
    }
    fn word(self) -> &'static str {
        match self {
            Which::Rest => "rest",
            Which::Hid => "hid",
            Which::Color => "color",
        }
    }
}

/// 開いている面を組みに重ねる（図が面の中身を作る）。cols は色分けできる列（読んでいる間は None）
pub fn put(p: &mut Value, which: Which, cols: Option<&[String]>) {
    p["_lg"]["face"] = which.word().into();
    p["_lg"]["cols"] = json!(cols);
}

/// ロットの一覧（押すとそのロットを選ぶ）
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct List {
    pub head: String,
    pub rows: Vec<LotRow>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LotRow {
    pub key: String,
    pub color: u32,
    pub name: String,
    pub lt: String,
}

/// 色分けの選び 1 つ（値・名・名の下の添え字・見本の色）
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Way {
    pub v: String,
    pub name: String,
    pub sub: &'static str,
    pub colors: Vec<u32>,
    pub on: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Colors {
    /// 組んだ色に戻す（値・字）
    pub back: Option<(String, String)>,
    pub keys: Vec<Way>,
    pub state: Vec<Way>,
    /// 列の値（読んでいる間は None）
    pub cols: Option<Vec<Way>>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum Face {
    List(List),
    Color(Colors),
}

/// 下の段の「色 ▾」
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Button {
    pub name: String,
    /// この PC で替えているか
    pub over: bool,
}

/// 色分けの名（first は最初のキー。札・面・組む所で同じ言葉）
pub fn color_name(v: &str, first: &str) -> String {
    match v {
        "@step" => "工程ごと".into(),
        "@lot" => "ロットごと".into(),
        "@lt" => "LT の長さ".into(),
        "" => format!("{first}ごと"),
        v => v.into(),
    }
}

fn color(p: &Value) -> &str {
    p["ops"]["color"].as_str().unwrap_or("")
}

fn first<'a>(sc: &'a Scene) -> &'a str {
    sc.keys.first().map_or("ロット", String::as_str)
}

pub(super) fn button(sc: &Scene, p: &Value) -> Button {
    Button { name: color_name(color(p), first(sc)), over: p["_lcBase"].is_string() }
}

/// 開いている面の中身（drawn は描いたロット・hid は下の段で畳んだ札のキー）
pub(super) fn face(sc: &Scene, p: &Value, drawn: &[usize], hid: &[String]) -> Option<Face> {
    let row = |l: &super::L, li: usize| LotRow {
        key: l.key.clone(),
        color: sc.lot_color(li),
        name: name(l),
        lt: if l.state == "open" { "LT –".into() } else { format!("LT {}", lt_text(l.lead)) },
    };
    let rows =
        |f: &dyn Fn(usize) -> bool| -> Vec<LotRow> { sc.all.iter().enumerate().filter(|(i, _)| f(*i)).map(|(i, l)| row(l, i)).collect() };
    let list = |rows: Vec<LotRow>, head: String| (!rows.is_empty()).then_some(Face::List(List { head, rows }));
    match p["_lg"]["face"].as_str()? {
        "rest" => {
            let drawn: std::collections::HashSet<usize> = drawn.iter().copied().collect();
            let rows = rows(&|i| !drawn.contains(&i));
            let head = format!("描いていないロット {}（押すと選んで描く）", rows.len());
            list(rows, head)
        }
        "hid" => {
            let rows: Vec<LotRow> =
                hid.iter().filter_map(|k| sc.all.iter().position(|l| l.key == *k)).map(|i| row(&sc.all[i], i)).collect();
            let head = format!("ほかの {} ロット（押すとこの 1 本に絞る）", rows.len());
            list(rows, head)
        }
        _ => Some(Face::Color(colors(p, first(sc)))),
    }
}

fn colors(p: &Value, first: &str) -> Colors {
    let cur = color(p);
    let way =
        |v: &str, name: String, sub: &'static str, colors: &[u32]| Way { v: v.into(), name, sub, colors: colors.to_vec(), on: cur == v };
    let cols = p["_lg"]["cols"].as_array();
    Colors {
        back: p["_lcBase"].as_str().map(|b| (b.to_string(), format!("⟲ 組んだ色（{}）に戻す", color_name(b, first)))),
        keys: vec![
            way("", color_name("", first), "", &ALT2),
            way("@lot", color_name("@lot", first), "", &CATS[..4]),
            way("@step", color_name("@step", first), "", &[7, 0, 1, 2].map(|i| CATS[i])),
        ],
        state: vec![way("@lt", color_name("@lt", first), "短い・ふつう・長い・途中", &LT_COLORS[..4])],
        cols: cols.map(|x| x.iter().filter_map(Value::as_str).map(|c| way(c, c.into(), "", &[])).collect()),
    }
}

/// 効いている、この PC の色分け（色・組みの色）
pub fn chosen<'a>(p: &Value, memo: &'a Value) -> Option<(&'a str, &'a str)> {
    let v = &memo[p["id"].as_str().unwrap_or("")];
    let (c, base) = (v["color"].as_str()?, v["base"].as_str()?);
    (p["visual"] == "lotgantt" && base == color(p)).then_some((c, base))
}

/// この PC の色分けを重ねた組み。描くとき（mark）は元の色を _lcBase に持たせる。
/// 数えるときは、窓が列を読まない色分け（@ で始まる）を重ねない（引き直さずに描き直すだけで済む）
pub fn with_color(p: &Value, memo: &Value, mark: bool) -> Value {
    let mut p = p.clone();
    let Some((c, base)) = chosen(&p, memo).filter(|(c, _)| mark || !c.starts_with('@')) else { return p };
    if mark {
        p["_lcBase"] = base.into();
    }
    if !p["ops"].is_object() {
        p["ops"] = json!({});
    }
    p["ops"]["color"] = c.into();
    p
}

/// 覚える物（組みの色と同じなら覚えを消す）
pub fn memo(p: &Value, to: &str) -> Option<Value> {
    (color(p) != to).then(|| json!({"color": to, "base": color(p)}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_view() {
        let p = json!({"id": "a", "visual": "lotgantt", "ops": {"color": "合金"}});
        let memo_of = |v: Value| json!({"a": v});
        let to = memo(&p, "@lt").unwrap();
        // 描くときは重ねて元の色を持つ。数えるときは、窓が読む物の替わらない色分けは重ねない
        let drawn = with_color(&p, &memo_of(to.clone()), true);
        assert_eq!((&drawn["ops"]["color"], &drawn["_lcBase"]), (&json!("@lt"), &json!("合金")));
        assert_eq!(with_color(&p, &memo_of(to.clone()), false), p);
        let col = memo(&p, "区分").unwrap();
        assert_eq!(with_color(&p, &memo_of(col), false)["ops"]["color"], "区分");
        // 組む所で色を決め直したら、組みの色に戻る
        let again = json!({"id": "a", "visual": "lotgantt", "ops": {"color": "班"}});
        assert_eq!(with_color(&again, &memo_of(to), true), again);
        // 組みの色と同じ物は覚えない
        assert_eq!(memo(&p, "合金"), None);
    }
}

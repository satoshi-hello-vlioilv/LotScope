//! 組む所の書式のタブ（段 G2c-3b。今の画面の dashboard-editor.js の fmtHtml・numFmtHtml・calcRows・alignHtml・setNum・setFmt）:
//! 表示形式（見本の表 → 分類の札 → 分類ごとの欄: 単位と小数／千・万で割る・小数・桁区切り・負の数・前後の字／ユーザー定義のコードと例）と、
//! 数字・表の配置と字（横・縦〈数字だけ〉・字の大きさ・太字・色）と、グラフの数値と軸・凡例と基準線・系列（段 G2c-3c。今の画面の fmtHtml の
//! グラフの節と setFmt・refs・series・colors・serx）。
//! 決まり（何を出すか・押すと p.fmt がどう変わるか）をここが持ち、描く所（view::dash::fmttab）は描いて押した物をつなぐだけ。

use super::look::Chip;
use super::numfmt;
use super::panel::arr;
use super::series;
use serde::Serialize;
use serde_json::{json, Map, Value};

/// 単位（分類が標準のとき。今の画面の UNITS）と、千・万で割る（分類を決めたとき。DIVS）。
pub const UNITS: [(&str, &str); 6] =
    [("", "自動（万・億）"), ("none", "そのまま"), ("k", "千"), ("man", "万"), ("m", "百万"), ("oku", "億")];
pub const DIVS: [(&str, &str); 5] = [("", "割らない"), ("k", "千"), ("man", "万"), ("m", "百万"), ("oku", "億")];
/// 小数の桁（標準のとき）と、分類を決めたときの小数（0〜6 桁）。
pub const DIGITS: [(&str, &str); 5] = [("", "自動"), ("0", "整数"), ("1", "0.1"), ("2", "0.01"), ("3", "0.001")];
pub const DEC_MAX: u32 = 6;
/// 配置（横・縦）と字の大きさ。
pub const ALIGNS: [(&str, &str); 4] = [("", "自動"), ("left", "左"), ("center", "中央"), ("right", "右")];
pub const VALIGNS: [(&str, &str); 4] = [("", "自動"), ("top", "上"), ("middle", "中央"), ("bottom", "下")];
pub const NSIZES: [(&str, &str); 4] = [("s", "小"), ("", "中"), ("l", "大"), ("xl", "特大")];
/// ユーザー定義の例（押すとそのコードにする）。
pub const CODE_EXAMPLES: [&str; 8] =
    ["#,##0\"本\"", "#,##0.0", "0.0%", "#,##0;[赤]\"▲\"#,##0", "[>=1000]#,##0,\"千\";0", "#,##0\" kg\"", "0.00E+00", "G/標準\"件\""];
/// 選ぶ欄の名前（組む所の選ぶ欄の部品で開く。model::compose::opts が選びを返す）。
pub const SELECTS: [&str; 5] = ["de-funit", "de-fdigits", "de-fdiv", "de-fndec", "de-fxdate"];
/// グラフの数値ラベル（LABELS。線・面は LINE_LABELS）・横軸の日付の形（XDATES）と字の向き（XROTS）・凡例（LEGENDS）・字の大きさ（SIZES）。
pub const LABELS: [(&str, &str); 5] = [("", "自動"), ("none", "なし"), ("top", "上"), ("inside", "棒の中"), ("both", "両方")];
pub const LINE_LABELS: [(&str, &str); 3] = [("", "自動"), ("none", "なし"), ("top", "付ける")];
pub const XDATES: [(&str, &str); 7] = [
    ("", "自動（10/2）"),
    ("md", "10/2"),
    ("mdw", "10/2(金)"),
    ("d", "2（日だけ）"),
    ("dw", "2(金)"),
    ("ymd", "2026/10/2"),
    ("w", "金（曜日）"),
];
pub const XROTS: [(&str, &str); 4] = [("", "自動"), ("0", "横"), ("45", "45°"), ("90", "縦")];
pub const LEGENDS: [(&str, &str); 4] = [("", "自動"), ("none", "出さない"), ("top", "上"), ("bottom", "下")];
pub const SIZES: [(&str, &str); 3] = [("s", "小"), ("", "中"), ("l", "大")];
/// 基準線の色（REF_COLORS。初めは 1 つ目）と、引ける数（4 本まで）・足したときの値と名前。
pub const REF_COLORS: [u32; 5] = [0xc9564a, 0xb5822a, 0x2f7d78, 0x3f6591, 0x5a6f77];
pub const REF_MAX: usize = 4;
pub const REF_LABEL_MAX: usize = 20;
const REF_NEW_LABEL: &str = "目標";
/// 系列ごとの数値ラベル（SER_LABELS）・線（SER_DASH）・形（SER_KINDS）・目盛り（SER_AXES）。
pub const SER_LABELS: [(&str, &str); 4] = [("", "パネルに従う"), ("top", "上"), ("below", "下"), ("off", "出さない")];
pub const SER_DASH: [(&str, &str); 2] = [("", "実線"), ("1", "破線")];
pub const SER_KINDS: [(&str, &str); 4] = [("", "自動"), ("bar", "棒"), ("line", "線"), ("area", "面")];
pub const SER_AXES: [(&str, &str); 3] = [("", "自動"), ("left", "左"), ("right", "右")];
/// 系列の行の数の上限（列の葉は 12 まで。行の葉は 16 まで並ぶが、色を選ぶ面は 16 まで持つ）。
pub const SER_MAX: usize = 16;
/// 系列が無いとき（数える前）の知らせ。
pub const SER_WAIT: &str = "数え終えると、系列の名前が並びます";

/// 見本の表の 1 つの升（見出し・字・書式コードの色・数字の単位）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Sample {
    pub head: String,
    pub text: String,
    pub color: Option<u32>,
    pub unit: String,
}

/// 負の数の札（その形で書いた -1234・赤の形か）。赤の形は「赤」の字も添える（色だけで区別しない）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Neg {
    pub key: String,
    pub text: String,
    pub red: bool,
    pub on: bool,
}

/// 数字の単位の欄（いまの字・空のときの案内・自動の字・手で決めたか〈「自動に戻す」を出す〉）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct UnitField {
    pub value: String,
    pub placeholder: String,
    pub auto: String,
    pub set: bool,
}

/// 表示形式の節。分類ごとに出す欄だけが Some か、空でない並び。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct NumSec {
    pub sample: Vec<Sample>,
    /// 書式コードの読めない所（・でつないだ字）
    pub warn: String,
    pub unit: Option<UnitField>,
    pub cats: Vec<Chip>,
    pub cat: String,
    /// 標準: 単位と小数の選ぶ欄の字（選びは opts）
    pub units: Option<String>,
    pub digits: Option<String>,
    /// 分類を決めた: 千・万で割る・小数の字
    pub div: Option<String>,
    pub dec: Option<String>,
    /// 数値・通貨: 桁区切り・負の数
    pub sep: Option<bool>,
    pub negs: Vec<Neg>,
    /// 前に・後ろに（数字は後ろを単位の欄で決めるので None）の字と空のときの案内
    pub pre: Option<(String, String)>,
    pub suf: Option<String>,
    /// ユーザー定義のコード
    pub code: Option<String>,
}

/// 配置と字の節（数字と表だけ。縦は数字だけ）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct AlignSec {
    pub aligns: Vec<Chip>,
    pub valigns: Option<Vec<Chip>>,
    pub nsizes: Vec<Chip>,
    pub bold: bool,
    pub ncolor: Option<u32>,
}

/// 基準線の 1 行（値と名前の字・色の札〈5 色と選んでいるか〉）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RefRow {
    pub value: String,
    pub label: String,
    pub colors: Vec<(u32, bool)>,
}

/// 系列の 1 行（名前・描いた色・決めた物があるか〈× を出す〉・数値ラベル・線〈線・面で描く系列だけ〉・形と目盛り〈組み合わせの形だけ〉・
/// いま描いている形と目盛りの印〈「棒・左の目盛り」〉）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SerRow {
    pub name: String,
    pub color: u32,
    pub set: bool,
    pub labels: Vec<Chip>,
    pub dash: Option<Vec<Chip>>,
    pub kinds: Option<Vec<Chip>>,
    pub axes: Option<Vec<Chip>>,
    pub now: Option<(String, String)>,
}

/// グラフの節（数値と軸・凡例と基準線・系列）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ChartSec {
    pub labels: Vec<Chip>,
    /// 項目の軸と値の軸の行の名前（横棒・積み上げ横棒は値が横なので「縦軸」「横軸」。ほかは「横軸」「縦軸」）
    pub axes: [&'static str; 2],
    pub xdate: String,
    /// 字の向きの札（横向きの形は名前を傾けないので無い）
    pub xrots: Vec<Chip>,
    /// 縦軸の最小・最大の欄の字（決めていなければ空）・補助線
    pub ymin: String,
    pub ymax: String,
    pub grid: bool,
    pub legends: Vec<Chip>,
    pub sizes: Vec<Chip>,
    pub refs: Vec<RefRow>,
    /// 基準線を足せるか（4 本まで）
    pub add_ok: bool,
    pub series: Vec<SerRow>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FmtTab {
    pub num: NumSec,
    pub align: Option<AlignSec>,
    /// グラフの節（数字・表は None）
    pub chart: Option<ChartSec>,
}

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

fn chips(list: &[(&str, &str)], cur: &str) -> Vec<Chip> {
    list.iter().map(|(k, n)| Chip { key: k.to_string(), name: n.to_string(), tip: String::new(), on: *k == cur }).collect()
}

fn name_of(list: &[(&str, &str)], k: &str) -> String {
    list.iter().find(|x| x.0 == k).map(|x| x.1).unwrap_or(list[0].1).to_string()
}

/// 選び（numUi）。無ければ、コードがあればユーザー定義・無ければ標準（今の画面の was）。
fn ui_of(fm: &Value) -> Value {
    match &fm["numUi"] {
        Value::Object(_) => fm["numUi"].clone(),
        _ if !s(fm, "num").is_empty() => json!({"cat": "custom", "code": s(fm, "num")}),
        _ => json!({"cat": ""}),
    }
}

/// 数字か（数字の単位の欄・縦の配置）と、表の形か（配置と字）。
fn is_kpi(p: &Value) -> bool {
    s(p, "visual") == "kpi"
}

fn tableish(p: &Value) -> bool {
    matches!(s(p, "visual"), "board" | "none")
}

/// 数字の 1 つ目の値（無ければ件数の数え方: 今の画面の (measures)[0] || { agg: "lots" }）。
fn m0(p: &Value) -> Value {
    p["body"]["measures"].get(0).cloned().unwrap_or_else(|| json!({"agg": "lots"}))
}

/// 自動の単位（手で決めた字を外して: 今の画面の autoUnit({ ...p, fmt: { ...fm, utext: undefined } }, m0)）。
fn auto_unit(p: &Value) -> String {
    let mut q = p.clone();
    if let Some(o) = q["fmt"].as_object_mut() {
        o.remove("utext");
    }
    super::panel::unit(&q, &m0(p))
}

/// 書式のタブ（ans … このパネルの答え。見本の「いまの数」）。
pub fn tab(p: &Value, ans: Option<&Value>) -> FmtTab {
    let fm = &p["fmt"];
    let kpi = is_kpi(p);
    FmtTab {
        num: num_sec(p, ans),
        align: (kpi || tableish(p)).then(|| AlignSec {
            aligns: chips(&ALIGNS, s(fm, "align")),
            valigns: kpi.then(|| chips(&VALIGNS, s(fm, "valign"))),
            nsizes: chips(&NSIZES, s(fm, "nsize")),
            bold: s(fm, "bold") != "off",
            ncolor: super::look::hex_of(&fm["ncolor"]),
        }),
        chart: (!kpi && !tableish(p)).then(|| chart_sec(p, ans)),
    }
}

/// 数の欄の字（今の画面の value: 数は JS の String(n)・無ければ空）。
pub fn num_text(v: &Value) -> String {
    match v.as_f64() {
        Some(f) if f.fract() == 0. && f.abs() < 1e15 => format!("{}", f as i64),
        Some(_) => v.to_string(),
        None => String::new(),
    }
}

/// 値が横に伸びる形（今の画面の HORIZ_VIS: 横棒・積み上げ横棒・100%積み上げ横棒）。
const HORIZ_VIS: [&str; 3] = ["bar", "hstack", "hstack100"];

fn chart_sec(p: &Value, ans: Option<&Value>) -> ChartSec {
    let fm = &p["fmt"];
    let visual = s(p, "visual");
    let horiz = HORIZ_VIS.contains(&visual);
    let refs = fm["refs"].as_array().cloned().unwrap_or_default();
    ChartSec {
        labels: chips(if series::line_vis(visual) { &LINE_LABELS } else { &LABELS }, s(fm, "labels")),
        axes: if horiz { ["縦軸", "横軸"] } else { ["横軸", "縦軸"] },
        xdate: name_of(&XDATES, s(fm, "xdate")),
        xrots: if horiz { Vec::new() } else { chips(&XROTS, s(fm, "xrot")) },
        ymin: num_text(&fm["ymin"]),
        ymax: num_text(&fm["ymax"]),
        grid: fm["grid"] != Value::Bool(false),
        legends: chips(&LEGENDS, s(fm, "legend")),
        sizes: chips(&SIZES, s(fm, "size")),
        refs: refs
            .iter()
            .map(|r| {
                let c = super::look::hex_of(&r["color"]).unwrap_or(REF_COLORS[0]);
                RefRow {
                    value: num_text(&r["value"]),
                    label: s(r, "label").into(),
                    colors: REF_COLORS.iter().map(|x| (*x, *x == c)).collect(),
                }
            })
            .collect(),
        add_ok: refs.len() < REF_MAX,
        series: ans.map(|d| ser_rows(p, d)).unwrap_or_default(),
    }
}

/// 系列の行（今の画面の named）: 色は書式の色か描いた色、札の「自動」は描いた形・目盛りを添える（決めていないときだけ）。
fn ser_rows(p: &Value, d: &Value) -> Vec<SerRow> {
    let visual = series::shape_of(s(p, "visual"), d);
    let ms = d["measures"].as_array().cloned().unwrap_or_default();
    let fm = series::ser_fmt(&p["fmt"], &ms);
    let (line, combo) = (series::line_vis(visual), series::combo_vis(visual));
    let auto_name = |k: &str| match k {
        "bar" => "棒",
        "line" => "線",
        "area" => "面",
        "left" => "左",
        "right" => "右",
        _ => "",
    };
    let auto_of = |list: &[(&str, &str)], drawn: Option<&str>, chosen: &str| -> Vec<Chip> {
        list.iter()
            .map(|(k, n)| {
                let a = drawn.map(auto_name).unwrap_or("");
                let name = if k.is_empty() && chosen.is_empty() && !a.is_empty() { format!("自動（{a}）") } else { n.to_string() };
                Chip { key: k.to_string(), name, tip: String::new(), on: *k == chosen }
            })
            .collect()
    };
    series::drawn(p, d)
        .into_iter()
        .map(|x| {
            let f = &fm["series"][x.name.as_str()];
            let mine = series::color_of(&fm, &x.name);
            let set = mine.is_some() || ["label", "dash", "kind", "axis"].iter().any(|k| super::compose::truthy(&f[*k]));
            let kind = match s(f, "kind") {
                "" => x.kind.unwrap_or(""),
                k => k,
            };
            let axis = match s(f, "axis") {
                "" => x.axis.unwrap_or(""),
                a => a,
            };
            let dashed = (line && !combo) || (combo && !kind.is_empty() && kind != "bar");
            SerRow {
                color: mine.unwrap_or(x.color),
                set,
                labels: chips(&SER_LABELS, s(f, "label")),
                dash: dashed.then(|| chips(&SER_DASH, if super::compose::truthy(&f["dash"]) { "1" } else { "" })),
                kinds: combo.then(|| auto_of(&SER_KINDS, x.kind, s(f, "kind"))),
                axes: combo.then(|| auto_of(&SER_AXES, x.axis, s(f, "axis"))),
                now: (combo && !auto_name(kind).is_empty())
                    .then(|| (kind.to_string(), format!("{}・{}の目盛り", auto_name(kind), if axis == "right" { "右" } else { "左" }))),
                name: x.name,
            }
        })
        .collect()
}

fn num_sec(p: &Value, ans: Option<&Value>) -> NumSec {
    let fm = &p["fmt"];
    let kpi = is_kpi(p);
    let ui = ui_of(fm);
    let cat = s(&ui, "cat").to_string();
    let f = super::panel::panel_fmt(fm);
    // 見本: いまの答えの数（無ければ 1234.5）と、負の数・0。数字は単位も添える（パネルに出る形）
    let v = ans.and_then(|d| super::panel::cell(d, &[], &[])).and_then(|v| v.first()).and_then(Value::as_f64).unwrap_or(1234.5);
    let neg = if v != 0. && !v.is_nan() { -v.abs() } else { -1234.5 };
    let unit = if kpi { super::panel::unit(p, &m0(p)) } else { String::new() };
    let sample = ["いまの数", "負の数", "0"]
        .iter()
        .zip([v, neg, 0.])
        .map(|(h, x)| Sample { head: h.to_string(), text: f.text(x), color: f.color(x), unit: unit.clone() })
        .collect();
    let num = s(fm, "num");
    let warn = if num.is_empty() { String::new() } else { numfmt::check(num).join("・") };
    // 数字の単位: 手で決めた字 → 前の版で「後ろに」に入れた字 → 自動の字。表示形式に字があれば、そちらを使っていると案内する
    let auto = auto_unit(p);
    let unit = kpi.then(|| UnitField {
        value: match fm["utext"].as_str() {
            Some(u) => u.into(),
            None if !s(&ui, "suf").is_empty() => s(&ui, "suf").into(),
            None => auto.clone(),
        },
        placeholder: if numfmt::has_literal(num) { "（表示形式の字を使っています）" } else { "（出さない）" }.into(),
        auto,
        set: fm["utext"].is_string(),
    });
    let mut sec = NumSec {
        sample,
        warn,
        unit,
        cats: numfmt::CATS
            .iter()
            .map(|(k, n)| Chip { key: k.to_string(), name: n.to_string(), tip: String::new(), on: *k == cat })
            .collect(),
        cat: cat.clone(),
        units: None,
        digits: None,
        div: None,
        dec: None,
        sep: None,
        negs: Vec::new(),
        pre: None,
        suf: None,
        code: None,
    };
    let unit_k = s(fm, "unit");
    if cat.is_empty() {
        sec.units = Some(name_of(&UNITS, unit_k));
        sec.digits = Some(name_of(&DIGITS, &digits_key(fm)));
        return sec;
    }
    sec.div = Some(name_of(&DIVS, if unit_k == "none" { "" } else { unit_k }));
    if cat == "custom" {
        sec.code = Some(num.to_string());
        return sec;
    }
    sec.dec = Some(dec_name(dec_of(&ui)));
    if cat == "num" || cat == "cur" {
        sec.sep = Some(ui["sep"] != Value::Bool(false));
        let now = match s(&ui, "neg") {
            "" => "minus",
            k => k,
        };
        sec.negs = numfmt::NEGS
            .iter()
            .map(|(k, _)| {
                let o = numfmt::format(-1234., &numfmt::build(&json!({"cat": "num", "dec": 0, "sep": true, "neg": k})));
                Neg { key: k.to_string(), text: o.text, red: k.contains("red"), on: *k == now }
            })
            .collect();
    }
    let pre = match &ui["pre"] {
        Value::String(x) => x.clone(),
        _ if cat == "cur" => "¥".into(),
        _ => String::new(),
    };
    sec.pre = Some((pre, if cat == "cur" { "¥" } else { "例: 約" }.into()));
    if !kpi {
        sec.suf = Some(s(&ui, "suf").into());
    }
    sec
}

/// 小数の桁（標準のときの選ぶ欄の鍵: 決めていなければ ""）。
fn digits_key(fm: &Value) -> String {
    fm["digits"].as_u64().map(|d| d.to_string()).unwrap_or_default()
}

fn dec_of(ui: &Value) -> u32 {
    let d = match &ui["dec"] {
        Value::Number(n) => n.as_f64().unwrap_or(0.),
        Value::String(t) => t.trim().parse().unwrap_or(0.),
        _ => 0.,
    };
    if d.is_finite() {
        d.clamp(0., DEC_MAX as f64) as u32
    } else {
        0
    }
}

fn dec_name(d: u32) -> String {
    if d == 0 {
        "整数".into()
    } else {
        format!("{d} 桁")
    }
}

/// 選ぶ欄の選び（鍵・字）といまの鍵（model::compose::opts から）。
pub fn opts(p: &Value, name: &str) -> Option<(Vec<(String, String)>, String)> {
    let fm = &p["fmt"];
    let pairs = |l: &[(&str, &str)]| l.iter().map(|(k, n)| (k.to_string(), n.to_string())).collect();
    let unit = s(fm, "unit");
    Some(match name {
        "de-funit" => (pairs(&UNITS), unit.into()),
        "de-fdigits" => (pairs(&DIGITS), digits_key(fm)),
        "de-fdiv" => (pairs(&DIVS), if unit == "none" { String::new() } else { unit.into() }),
        "de-fndec" => ((0..=DEC_MAX).map(|d| (d.to_string(), dec_name(d))).collect(), dec_of(&ui_of(fm)).to_string()),
        "de-fxdate" => (pairs(&XDATES), s(fm, "xdate").into()),
        _ => return None,
    })
}

/// 表示形式の選びを 1 つ変える（今の画面の setNum の change）。
#[derive(Clone, Debug, PartialEq)]
pub enum NumChange {
    Cat(String),
    Dec(u32),
    Sep(bool),
    Neg(String),
    Pre(String),
    Suf(String),
    Code(String),
}

/// 表示形式の選び（numUi）を変えて、コード（num）を組み直す（今の画面の setNum）。変わったら true。
pub fn set_num(p: &mut Value, ch: NumChange) -> bool {
    let fm = p["fmt"].as_object().cloned().unwrap_or_default();
    let was = ui_of(&p["fmt"]);
    let mut ui = was.as_object().cloned().unwrap_or_default();
    let (k, v) = match &ch {
        NumChange::Cat(c) => ("cat", json!(c)),
        NumChange::Dec(d) => ("dec", json!(d)),
        NumChange::Sep(b) => ("sep", json!(b)),
        NumChange::Neg(n) => ("neg", json!(n)),
        NumChange::Pre(t) => ("pre", json!(t.trim())),
        NumChange::Suf(t) => ("suf", json!(t.trim())),
        NumChange::Code(t) => ("code", json!(t.trim())),
    };
    ui.insert(k.into(), v);
    // ユーザー定義のコードを打つのは、分類もユーザー定義にする（今の画面の { cat: "custom", code }）
    if matches!(ch, NumChange::Code(_)) {
        ui.insert("cat".into(), json!("custom"));
    }
    let new_cat = s(&Value::Object(ui.clone()), "cat").to_string();
    let was_cat = s(&was, "cat");
    // 分類を替えたときの初め（Excel の分類を替えたときと同じ見当）
    if new_cat != was_cat && matches!(ch, NumChange::Cat(_)) {
        let code = s(&p["fmt"], "num");
        ui = if new_cat == "custom" {
            json!({"cat": "custom", "code": if code.is_empty() { "#,##0" } else { code }})
        } else {
            let dec = match new_cat.as_str() {
                "pct" => 1,
                "sci" => 2,
                _ => dec_of(&was),
            };
            json!({"cat": new_cat, "dec": dec, "sep": true, "neg": "minus", "pre": if new_cat == "cur" { "¥" } else { "" }, "suf": s(&was, "suf")})
        }
        .as_object()
        .cloned()
        .unwrap_or_default();
    }
    let ui = Value::Object(ui);
    let mut next = fm.clone();
    let cat = s(&ui, "cat");
    if cat.is_empty() {
        next.remove("num");
        next.remove("numUi");
    } else {
        let code = numfmt::build(&ui);
        if code.is_empty() {
            next.remove("num");
        } else {
            next.insert("num".into(), json!(code));
        }
        let mut nu = Map::new();
        nu.insert("cat".into(), json!(cat));
        if cat == "custom" {
            nu.insert("code".into(), ui["code"].clone());
        } else {
            nu.insert("dec".into(), json!(dec_of(&ui)));
            nu.insert("sep".into(), json!(ui["sep"] != Value::Bool(false)));
            nu.insert(
                "neg".into(),
                json!(match s(&ui, "neg") {
                    "" => "minus",
                    n => n,
                }),
            );
            nu.insert("pre".into(), json!(s(&ui, "pre")));
            nu.insert("suf".into(), json!(s(&ui, "suf")));
        }
        next.insert("numUi".into(), Value::Object(nu));
        if matches!(next.get("unit").and_then(Value::as_str), Some("" | "auto")) {
            next.remove("unit");
        }
    }
    if next == fm {
        return false;
    }
    put(p, next);
    true
}

/// 数字の単位を打った（今の画面の data-de-futext の input）: 自動の字と同じなら自動のまま（覚えない）・空なら単位を出さない。
/// 前の版で表示形式の「後ろに」に入れた字は、単位へ移す。変わったら true。
pub fn set_utext(p: &mut Value, v: &str) -> bool {
    let mut fm = p["fmt"].as_object().cloned().unwrap_or_default();
    let before = fm.clone();
    let auto = auto_unit(p);
    if let Some(ui) = fm.get("numUi").filter(|u| !s(u, "suf").is_empty()).cloned() {
        let mut ui = ui;
        ui["suf"] = json!("");
        let code = numfmt::build(&ui);
        fm.insert("numUi".into(), ui);
        if code.is_empty() {
            fm.remove("num");
        } else {
            fm.insert("num".into(), json!(code));
        }
    }
    let v = v.trim();
    if v == auto {
        fm.remove("utext");
    } else {
        fm.insert("utext".into(), json!(v));
    }
    if fm == before {
        return false;
    }
    put(p, fm);
    true
}

/// 縦軸の最小・最大を打った（今の画面の data-de-fymin・fymax: 空は消す・数でない字は当てない）。変わったら true。
pub fn set_axis(p: &mut Value, k: &'static str, v: &str) -> bool {
    let before = p["fmt"][k].clone();
    let want = match v.trim() {
        "" => Value::Null,
        t => match t.parse::<f64>() {
            Ok(x) if x.is_finite() => super::pcalc::jnum(x),
            _ => return false,
        },
    };
    if want == before {
        return false;
    }
    super::look::set_fmt(p, k, want);
    true
}

/// 基準線を 1 つ変える（今の画面の data-de-refadd・refdel・refc・refv・refl）。
#[derive(Clone, Debug, PartialEq)]
pub enum RefChange {
    Add,
    Del(usize),
    Color(usize, u32),
    Value(usize, String),
    Label(usize, String),
}

/// 足す基準線の値（refPick）: 描いた値（葉のセルの chartAt の値）の平均・最大・最小を有効 2 桁に丸め、引いてある線と同じでない最初の物。
/// 値が無ければ 0（前は いつも 0 で、目盛りの底〈0〉に重なって見えなかった。2 本目も同じ所に重なった）。
pub fn ref_pick(p: &Value, d: Option<&Value>) -> f64 {
    let Some(d) = d else { return 0. };
    let (nr, nc) = (arr(&d["dims"]["rows"]).len(), arr(&d["dims"]["cols"]).len());
    let j = p["body"]["chartAt"].as_u64().unwrap_or(0) as usize;
    let vs: Vec<f64> = arr(&d["cells"])
        .iter()
        .filter(|x| arr(&x["r"]).len() == nr && arr(&x["c"]).len() == nc)
        .filter_map(|x| arr(&x["v"]).get(j).and_then(Value::as_f64))
        .filter(|v| v.is_finite())
        .collect();
    if vs.is_empty() {
        return 0.;
    }
    let used: Vec<f64> = arr(&p["fmt"]["refs"]).iter().filter_map(|r| r["value"].as_f64()).collect();
    let mean = vs.iter().sum::<f64>() / vs.len() as f64;
    let (lo, hi) = vs.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), &v| (a.min(v), b.max(v)));
    [mean, hi, lo].into_iter().map(sig2).find(|v| !used.contains(v)).unwrap_or(0.)
}

/// 有効 2 桁に丸める（refPick の sig2: 絶対値を半分は上へ丸め、10 の累乗で掛ける・割る。JavaScript と同じ数になる形）。
fn sig2(x: f64) -> f64 {
    if x == 0. || !x.is_finite() {
        return 0.;
    }
    let e = x.abs().log10().floor() as i32 - 1;
    let k = 10f64.powi(e.abs());
    let n = if e >= 0 { (x.abs() / k + 0.5).floor() * k } else { (x.abs() * k + 0.5).floor() / k };
    n.copysign(x)
}

/// 基準線を変える（足すのは 4 本まで・足す値は ref_pick〈d はいまの答え〉・値は読めなければ 0・名前は前後を詰めて 20 字まで）。変わったら true。
pub fn set_ref(p: &mut Value, ch: RefChange, d: Option<&Value>) -> bool {
    let pick = ref_pick(p, d);
    let mut r = p["fmt"]["refs"].as_array().cloned().unwrap_or_default();
    let before = r.clone();
    match ch {
        RefChange::Add if r.len() < REF_MAX => {
            r.push(json!({"value": super::pcalc::jnum(pick), "label": REF_NEW_LABEL, "color": super::look::hex_text(REF_COLORS[0])}))
        }
        RefChange::Add => return false,
        RefChange::Del(i) if i < r.len() => {
            r.remove(i);
        }
        RefChange::Color(i, c) if i < r.len() => r[i]["color"] = json!(super::look::hex_text(c)),
        RefChange::Value(i, v) if i < r.len() => {
            r[i]["value"] = match v.trim().parse::<f64>() {
                Ok(x) if x.is_finite() && x != 0. => super::pcalc::jnum(x),
                _ => json!(0),
            }
        }
        RefChange::Label(i, v) if i < r.len() => r[i]["label"] = json!(v.trim().chars().take(REF_LABEL_MAX).collect::<String>()),
        _ => return false,
    }
    if r == before {
        return false;
    }
    super::look::set_fmt(p, "refs", if r.is_empty() { Value::Null } else { Value::Array(r) });
    true
}

/// 系列の書式を 1 つ変える（今の画面の data-de-scol・slab・sdash・skind・saxis・serx）。名前は系列の名。
#[derive(Clone, Debug, PartialEq)]
pub enum SerChange {
    Color(String, u32),
    Label(String, String),
    Dash(String, bool),
    Kind(String, String),
    Axis(String, String),
    /// 色・ラベル・線・形・目盛りを既定に戻す（前の名で決めた物も消す）
    Reset(String),
}

/// 系列の書式を変える（ms … いまの答えの値の並び。戻すときに前の名を引く）。変わったら true。
pub fn set_ser(p: &mut Value, ms: &[Value], ch: SerChange) -> bool {
    let before = p["fmt"].clone();
    let mut fm = p["fmt"].as_object().cloned().unwrap_or_default();
    let mut cs = fm.get("colors").and_then(Value::as_object).cloned().unwrap_or_default();
    let mut ss = fm.get("series").and_then(Value::as_object).cloned().unwrap_or_default();
    fn one(ss: &mut Map<String, Value>, n: &str, k: &str, v: Option<Value>) {
        let mut o = ss.get(n).and_then(Value::as_object).cloned().unwrap_or_default();
        match v {
            Some(v) => o.insert(k.into(), v),
            None => o.remove(k),
        };
        if o.is_empty() {
            ss.remove(n);
        } else {
            ss.insert(n.into(), Value::Object(o));
        }
    }
    let opt = |v: &str| (!v.is_empty()).then(|| json!(v));
    match &ch {
        SerChange::Color(n, c) => {
            cs.insert(n.clone(), json!(super::look::hex_text(*c)));
        }
        SerChange::Label(n, v) => one(&mut ss, n, "label", opt(v)),
        SerChange::Kind(n, v) => one(&mut ss, n, "kind", opt(v)),
        SerChange::Axis(n, v) => one(&mut ss, n, "axis", opt(v)),
        SerChange::Dash(n, on) => one(&mut ss, n, "dash", on.then_some(Value::Bool(true))),
        SerChange::Reset(n) => {
            let keys = ms.iter().find(|m| series::name(ms, m) == *n).map(|m| series::aliases(ms, m)).unwrap_or_else(|| vec![n.clone()]);
            for k in keys {
                cs.remove(&k);
                ss.remove(&k);
            }
        }
    }
    for (k, v) in [("colors", cs), ("series", ss)] {
        if v.is_empty() {
            fm.remove(k);
        } else {
            fm.insert(k.into(), Value::Object(v));
        }
    }
    if Value::Object(fm.clone()) == before || (fm.is_empty() && before.is_null()) {
        return false;
    }
    put(p, fm);
    true
}

fn put(p: &mut Value, fm: Map<String, Value>) {
    if let Some(o) = p.as_object_mut() {
        if fm.is_empty() {
            o.remove("fmt");
        } else {
            o.insert("fmt".into(), Value::Object(fm));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kpi(fm: Value) -> Value {
        json!({"visual": "kpi", "source": "work", "body": {"measures": [{"agg": "lots"}]}, "fmt": fm})
    }

    /// 分類を替えたときの初め（数値は整数・桁区切り・負は -・通貨は ¥・% は小数 1 桁・指数は 2 桁・ユーザー定義はいまのコードか #,##0）と、
    /// 細かい所を変えるとコードを組み直し、標準に戻すとコードと選びを消す（今の画面の setNum）。
    #[test]
    fn set_num_builds_the_code() {
        let mut p = kpi(json!({"unit": "auto"}));
        assert!(set_num(&mut p, NumChange::Cat("num".into())));
        assert_eq!(p["fmt"], json!({"num": "#,##0", "numUi": {"cat": "num", "dec": 0, "sep": true, "neg": "minus", "pre": "", "suf": ""}}));
        set_num(&mut p, NumChange::Dec(2));
        set_num(&mut p, NumChange::Neg("redtri".into()));
        assert_eq!(p["fmt"]["num"], "#,##0.00;[赤]\"▲\"#,##0.00");
        set_num(&mut p, NumChange::Sep(false));
        assert_eq!(p["fmt"]["num"], "0.00;[赤]\"▲\"0.00");
        // 同じ選びは変えない（描き直さない）
        assert!(!set_num(&mut p, NumChange::Sep(false)));
        set_num(&mut p, NumChange::Cat("cur".into()));
        assert_eq!(p["fmt"]["num"], "\"¥\"#,##0.00");
        set_num(&mut p, NumChange::Cat("pct".into()));
        assert_eq!(p["fmt"]["num"], "0.0%");
        set_num(&mut p, NumChange::Cat("sci".into()));
        assert_eq!(p["fmt"]["num"], "0.00E+00");
        set_num(&mut p, NumChange::Cat("custom".into()));
        assert_eq!(p["fmt"], json!({"num": "0.00E+00", "numUi": {"cat": "custom", "code": "0.00E+00"}}));
        set_num(&mut p, NumChange::Code("  #,##0\"本\" ".into()));
        assert_eq!(p["fmt"]["num"], "#,##0\"本\"");
        set_num(&mut p, NumChange::Cat(String::new()));
        assert!(p.get("fmt").is_none(), "{p}");
        // 選びの無い古い形（コードだけ）はユーザー定義として読む
        let mut q = kpi(json!({"num": "0.0"}));
        set_num(&mut q, NumChange::Cat("custom".into()));
        assert_eq!(q["fmt"], json!({"num": "0.0", "numUi": {"cat": "custom", "code": "0.0"}}));
        set_num(&mut q, NumChange::Cat("num".into()));
        assert_eq!(q["fmt"]["num"], "#,##0");
    }

    /// 数字の単位: 自動と同じ字は覚えない・空は出さない・前の版で「後ろに」に入れた字は単位へ移す（今の画面の data-de-futext）。
    #[test]
    fn set_utext_keeps_auto_unset() {
        let mut p = kpi(json!({}));
        assert!(!set_utext(&mut p, "本"));
        assert!(set_utext(&mut p, " 台 "));
        assert_eq!(p["fmt"]["utext"], "台");
        assert!(set_utext(&mut p, ""));
        assert_eq!(p["fmt"]["utext"], "");
        assert!(set_utext(&mut p, "本"));
        assert!(p.get("fmt").is_none());
        let mut q =
            kpi(json!({"num": "#,##0\"個\"", "numUi": {"cat": "num", "dec": 0, "sep": true, "neg": "minus", "pre": "", "suf": "個"}}));
        let t = tab(&q, None);
        assert_eq!(t.num.unit.as_ref().unwrap().value, "個");
        set_utext(&mut q, "個");
        assert_eq!(q["fmt"]["num"], "#,##0");
        assert_eq!(q["fmt"]["utext"], "個");
    }

    /// 見せる値: 分類ごとに出す欄（標準は単位と小数・ユーザー定義はコード・数値は桁区切りと負の数・数字は後ろの字を単位の欄で）・
    /// 見本（いまの数・負の数・0 と書式コードの色・数字の単位）・配置と字（数字は縦も・グラフは無く後の段の知らせ）。
    #[test]
    fn tab_shows_fields_by_category() {
        let ans = json!({"cells": [{"r": [], "c": [], "v": [1200]}], "measures": [{"agg": "lots"}]});
        let t = tab(&kpi(json!({})), Some(&ans));
        assert_eq!(t.num.sample.iter().map(|x| x.text.as_str()).collect::<Vec<_>>(), ["1,200", "-1,200", "0"]);
        assert_eq!(t.num.sample[0].unit, "本");
        assert_eq!((t.num.units.as_deref(), t.num.digits.as_deref(), t.num.div.as_ref()), (Some("自動（万・億）"), Some("自動"), None));
        assert!(t.align.as_ref().unwrap().valigns.is_some());
        assert!(t.chart.is_none());
        let fm = json!({"num": "#,##0;[赤]-#,##0", "unit": "k", "numUi": {"cat": "num", "dec": 0, "sep": true, "neg": "red", "pre": "", "suf": ""}});
        let t = tab(&kpi(fm), Some(&ans));
        assert_eq!(t.num.sample[1].color, Some(0xc62828));
        assert_eq!(t.num.sample[0].text, "1");
        assert_eq!(t.num.div.as_deref(), Some("千"));
        assert_eq!(t.num.negs.iter().map(|n| (n.text.as_str(), n.red, n.on)).filter(|x| x.2).collect::<Vec<_>>(), [("-1,234", true, true)]);
        assert!(t.num.suf.is_none(), "数字は後ろの字を単位の欄で決める");
        let chart = json!({"visual": "column", "fmt": {"num": "0.0\"%\"x", "numUi": {"cat": "custom", "code": "0.0\"%\"x"}}});
        let t = tab(&chart, None);
        assert_eq!(t.num.code.as_deref(), Some("0.0\"%\"x"));
        assert!(t.num.dec.is_none() && t.num.negs.is_empty() && t.num.pre.is_none());
        assert!(t.align.is_none());
        assert!(t.chart.as_ref().is_some_and(|c| c.series.is_empty()), "答えが無ければ系列は並ばない");
        let tbl = tab(&json!({"visual": "none", "fmt": {"bold": "off", "ncolor": "#1f5fbf", "numUi": {"cat": "pct"}}}), None);
        let a = tbl.align.unwrap();
        assert!(!a.bold && a.valigns.is_none());
        assert_eq!(a.ncolor, Some(0x1f5fbf));
        assert_eq!(tbl.num.suf.as_deref(), Some(""));
    }

    /// グラフの節: 数値ラベルの札（線・面は「付ける」）・日付の形・縦軸の欄の字・補助線・凡例と字・基準線の行（色の札）・足せるか。
    #[test]
    fn chart_sec_shows_axis_legend_refs() {
        let p = json!({"visual": "bar", "fmt": {"labels": "inside", "xdate": "mdw", "ymin": 10, "ymax": 2.5, "grid": false, "size": "l",
            "refs": [{"value": 30, "label": "目標", "color": "#2f7d78"}, {"value": 1.5}]}});
        let c = tab(&p, None).chart.unwrap();
        assert_eq!(c.labels.iter().filter(|x| x.on).map(|x| x.name.as_str()).collect::<Vec<_>>(), ["棒の中"]);
        assert_eq!((c.xdate.as_str(), c.ymin.as_str(), c.ymax.as_str(), c.grid), ("10/2(金)", "10", "2.5", false));
        assert_eq!(c.sizes.iter().find(|x| x.on).unwrap().name, "大");
        assert_eq!(c.legends.iter().find(|x| x.on).unwrap().name, "自動");
        assert_eq!((c.refs[0].value.as_str(), c.refs[0].label.as_str()), ("30", "目標"));
        assert_eq!(c.refs[0].colors.iter().filter(|x| x.1).map(|x| x.0).collect::<Vec<_>>(), [0x2f7d78]);
        assert_eq!(c.refs[1].colors.iter().filter(|x| x.1).map(|x| x.0).collect::<Vec<_>>(), [REF_COLORS[0]], "色が無ければ 1 つ目");
        assert!(c.add_ok);
        let line = tab(&json!({"visual": "line"}), None).chart.unwrap();
        assert_eq!(line.labels.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), ["自動", "なし", "付ける"]);
        assert_eq!(opts(&p, "de-fxdate").unwrap().1, "mdw");
        // 軸の行の名前はグラフの向き（段 G2c-3c-2）: 横棒は値が横なので「縦軸」（項目）・「横軸」（値の範囲）。名前を傾けないので字の向きの札は無い
        assert_eq!((c.axes, c.xrots.len()), (["縦軸", "横軸"], 0));
        assert_eq!((line.axes, line.xrots.len()), (["横軸", "縦軸"], 4));
        assert_eq!(tab(&json!({"visual": "hstack100"}), None).chart.unwrap().axes, ["縦軸", "横軸"]);
    }

    /// 縦軸の欄: 空は消す・数でない字は当てない。基準線: 足すのは 4 本まで（目標・0・1 つ目の色）・値は読めなければ 0・名前は 20 字まで・外すと消す。
    #[test]
    fn set_axis_and_refs() {
        let mut p = json!({"visual": "bar"});
        assert!(set_axis(&mut p, "ymin", " 5 "));
        assert_eq!(p["fmt"]["ymin"], json!(5));
        assert!(!set_axis(&mut p, "ymin", "5"));
        assert!(!set_axis(&mut p, "ymin", "-"));
        assert!(set_axis(&mut p, "ymin", ""));
        assert!(p.get("fmt").is_none());
        for _ in 0..REF_MAX {
            assert!(set_ref(&mut p, RefChange::Add, None));
        }
        assert!(!set_ref(&mut p, RefChange::Add, None), "4 本まで");
        assert_eq!(p["fmt"]["refs"][0], json!({"value": 0, "label": "目標", "color": "#c9564a"}));
        set_ref(&mut p, RefChange::Value(1, "12.5".into()), None);
        set_ref(&mut p, RefChange::Value(2, "x".into()), None);
        set_ref(&mut p, RefChange::Label(1, "  上限上限上限上限上限上限上限上限上限上限上限  ".into()), None);
        set_ref(&mut p, RefChange::Color(1, 0x3f6591), None);
        assert_eq!(p["fmt"]["refs"][1], json!({"value": 12.5, "label": "上限上限上限上限上限上限上限上限上限上限", "color": "#3f6591"}));
        assert_eq!(p["fmt"]["refs"][2]["value"], json!(0));
        for _ in 0..REF_MAX {
            assert!(set_ref(&mut p, RefChange::Del(0), None));
        }
        assert!(p.get("fmt").is_none(), "{p}");
        assert!(!set_ref(&mut p, RefChange::Del(0), None));
    }

    /// 足す基準線の値: 葉のセル（行・列の段がそろった物。全体は外す）の chartAt の値の平均 → 最大 → 最小を有効 2 桁に丸め、
    /// 引いてある線と同じ値は飛ばす。尽きたら・答えが無ければ 0。丸めは半分を上へ（負は絶対値で）。
    #[test]
    fn ref_pick_follows_the_drawn_values() {
        let d = json!({"dims": {"rows": ["x"], "cols": []}, "cells": [
            {"r": ["a"], "c": [], "v": [12.34, 1]}, {"r": ["b"], "c": [], "v": [30, 2]}, {"r": [], "c": [], "v": [42.34, 3]}]});
        let mut p = json!({"visual": "bar"});
        let got: Vec<Value> = (0..REF_MAX)
            .map(|_| {
                set_ref(&mut p, RefChange::Add, Some(&d));
                p["fmt"]["refs"].as_array().unwrap().last().unwrap()["value"].clone()
            })
            .collect();
        assert_eq!(got, vec![json!(21), json!(30), json!(12), json!(0)]);
        let p2 = json!({"visual": "bar", "body": {"chartAt": 1}});
        assert_eq!(ref_pick(&p2, Some(&d)), 1.5);
        assert_eq!(ref_pick(&p2, None), 0.);
        for (x, want) in [(0.04567, 0.046), (125., 130.), (-125., -130.), (99.6, 100.), (1234.5, 1200.), (7., 7.), (0., 0.)] {
            assert_eq!(sig2(x), want, "{x}");
        }
    }

    /// 系列: 横棒は行の葉の名前と描いた色（書式の色が勝つ）・数値ラベルの札。決めると × が出て、戻すと前の名で決めた物も消す。
    /// 時系列は形・目盛りの札（「自動（棒）」）と印「棒・左の目盛り」、線にした系列は線の札が出る。
    #[test]
    fn ser_rows_and_set_ser() {
        let ans = json!({"cells": [{"c": [], "r": ["$生産"], "v": [654]}, {"c": [], "r": ["$保留"], "v": [216]}],
            "dims": {"cols": [], "rows": [{"column": "仕掛区分", "part": ""}]}, "labels": [{"$保留": "保留", "$生産": "生産"}],
            "measures": [{"agg": "lots"}], "orders": [["$保留", "$生産"]]});
        let mut p = json!({"visual": "bar", "source": "lot"});
        let rows = tab(&p, Some(&ans)).chart.unwrap().series;
        assert_eq!(rows.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), ["保留", "生産"]);
        assert!(rows.iter().all(|x| !x.set && x.dash.is_none() && x.kinds.is_none()));
        let ms = ans["measures"].as_array().unwrap().clone();
        assert!(set_ser(&mut p, &ms, SerChange::Color("生産".into(), 0x123456)));
        assert!(set_ser(&mut p, &ms, SerChange::Label("生産".into(), "off".into())));
        let r = tab(&p, Some(&ans)).chart.unwrap().series;
        assert_eq!((r[1].color, r[1].set), (0x123456, true));
        assert_eq!(r[1].labels.iter().find(|x| x.on).unwrap().name, "出さない");
        assert!(set_ser(&mut p, &ms, SerChange::Reset("生産".into())));
        assert!(p.get("fmt").is_none(), "{p}");
        assert!(!set_ser(&mut p, &ms, SerChange::Reset("生産".into())));
        let d = json!({"cells": [{"c": [], "r": ["2026-10-01"], "v": [3]}], "dims": {"cols": [], "rows": [{"column": "@workday", "part": ""}]},
            "measures": [{"agg": "lots"}], "orders": [["2026-10-01"]]});
        let mut t = json!({"visual": "time", "source": "work"});
        let s0 = &tab(&t, Some(&d)).chart.unwrap().series[0];
        assert_eq!(s0.kinds.as_ref().unwrap()[0].name, "自動（棒）");
        assert_eq!(s0.axes.as_ref().unwrap()[0].name, "自動（左）");
        assert_eq!(s0.now.as_ref().unwrap().1, "棒・左の目盛り");
        assert!(s0.dash.is_none(), "棒の系列に線の札は出さない");
        let n = s0.name.clone();
        set_ser(&mut t, &[], SerChange::Kind(n.clone(), "line".into()));
        set_ser(&mut t, &[], SerChange::Dash(n.clone(), true));
        let s1 = &tab(&t, Some(&d)).chart.unwrap().series[0];
        assert_eq!(s1.kinds.as_ref().unwrap()[0].name, "自動", "手で決めた系列は「自動」とだけ");
        assert_eq!(s1.dash.as_ref().unwrap().iter().find(|x| x.on).unwrap().name, "破線");
        assert_eq!(s1.now.as_ref().unwrap().1, "線・左の目盛り");
    }
}

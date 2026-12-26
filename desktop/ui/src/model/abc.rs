//! ABC 分析の見せる値（段 G2c-4g）。今の画面の dashboard-ops.js の abc・pareto と同じ決まり。
//!
//! 設備の札・パレート図（棒＝量・線＝累積構成比・段の線）・品種の表・下の段（段の数・占有時間の計・基準・換算本数の計・省いた物）の置き場と字を決める。
//! 入らない列は要らない順に隠し、隠した物の名を下の段に出す（黙って切らない）。描く側（view::abc）は、ここで決めた置き場のとおりに描くだけ。

use super::fmt::{fixed, num, upto};
use super::look::mix;
use super::numfmt::to_fixed;
use super::panel::{arr, s};
use super::screen::Measure;
use super::slice::truthy;
use super::tip::{Area, Zone};
use super::trend::fit_w;
use serde::Serialize;
use serde_json::Value;

/// 段の色（藍の濃淡。A 濃い → C 淡い）と、段を出さないときの 1 色
pub const RANK: [u32; 3] = [0x24446a, 0x4d6e96, 0xc3ccd5];
pub const PLAIN: u32 = RANK[1];
/// 淡い段の上の字
const ON_LIGHT: u32 = 0x1b2733;
/// その明るさ（on_fill の式で）
const ON_LIGHT_LUM: f64 = 0.019231;
/// 札の段・表の見出し・下の段の高さ（札と下の段は、間の 4 を含む）
pub const TAB_H: f32 = 26.;
const GAP: f32 = 4.;
pub const HEAD_H: f32 = 17.5;
pub const FOOT_H: f32 = 20.;
pub const NOTE_H: f32 = 18.;
/// 図と表の間・セルの左右の余白・下の段の物の間
const MAIN_GAP: f32 = 10.;
pub const PAD: f32 = 6.;
const FOOT_GAP: f32 = 16.;
/// 表の字・見出しの字・ほかの字
pub const FS: f32 = 12.5;
pub const HEAD_FS: f32 = 11.5;
pub const FOOT_FS: f32 = 12.;
const AX: f32 = 11.;
/// 累積の帯（幅・右の空き）と、累積の字の幅の下限（棒の右の端を 99.6% と 100.0% でそろえる）
pub const CUM_BAR: (f32, f32) = (38., 5.);
pub const CUM_N: f32 = 3.7 * FS;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Tab {
    /// 押したときの名前（全設備は空）
    pub key: String,
    pub label: String,
    pub on: bool,
}

/// 段の札（字・地の色・字の色）
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Badge(pub String, pub u32, pub u32);

#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum Cell {
    Key(String),
    Num(String),
    /// 負荷比が本数比より 2 以上高い・係数が 1 から 0.15 以上離れた
    Up(String),
    Far(String),
    /// 地点 A に無い品種
    Missing(String),
    /// 累積（字・帯の長さ 0〜1・色。帯を隠したら None）
    Cum(String, Option<(f32, u32)>),
    Rank(Badge),
}

impl Cell {
    pub fn text(&self) -> &str {
        match self {
            Cell::Key(t) | Cell::Num(t) | Cell::Up(t) | Cell::Far(t) | Cell::Missing(t) | Cell::Cum(t, _) => t,
            Cell::Rank(b) => &b.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Col {
    pub head: String,
    pub x: f32,
    pub w: f32,
    pub left: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum FootKind {
    Ranks,
    Lead,
    Occ,
    /// 地点 A の係数で換算した計
    Ref,
    Base,
    Conv,
    Omitted,
    NoEnd,
    Rest,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum Part {
    Text(String),
    Bold(String),
    Badge(Badge),
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Foot {
    pub kind: FootKind,
    pub parts: Vec<Part>,
}

impl Foot {
    pub fn text(&self) -> String {
        self.parts
            .iter()
            .map(|p| match p {
                Part::Text(t) | Part::Bold(t) => t.as_str(),
                Part::Badge(b) => b.0.as_str(),
            })
            .collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Anchor {
    Start,
    Middle,
    End,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Label {
    pub x: f32,
    pub y: f32,
    pub text: String,
    pub anchor: Anchor,
    /// 棒の名前（墨）か、軸の字（淡い）か
    pub name: bool,
}

/// パレート図
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Pareto {
    pub w: f32,
    pub h: f32,
    /// 軸の線（左・右・高さ）
    pub axis: (f32, f32, f32),
    pub lims: Vec<f32>,
    pub bars: Vec<(f32, f32, f32, f32, u32)>,
    pub line: Vec<(f32, f32)>,
    pub texts: Vec<Label>,
    /// 指を置いたときの説明（段の線・棒。今の画面の並び）
    pub tips: Vec<Zone>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Abc {
    pub empty: String,
    pub tabs: Vec<Tab>,
    /// 札が入らないので選ぶ欄にする
    pub select: bool,
    /// その欄を開いている
    pub open: bool,
    /// 下の段が無いときの知らせ（表の上）
    pub note: String,
    pub chart: Option<Pareto>,
    /// 図と表の上の端
    pub top: f32,
    /// 表の左の端（列の x の元）
    pub left: f32,
    pub cols: Vec<Col>,
    pub rows: Vec<Vec<Cell>>,
    pub row_h: f32,
    /// 当たる作業が無い
    pub none: bool,
    pub foot: Vec<Foot>,
}

/// 塗った面の上の字: 白との差が 4.5 以上なら白、でなければ墨（段が多いときの中間の藍は墨でも 4.5 に届かないので、黒）
pub fn on_fill(c: u32) -> u32 {
    let ch = |sh: u32| {
        let v = f64::from((c >> sh) & 255) / 255.;
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let lum = 0.2126 * ch(16) + 0.7152 * ch(8) + 0.0722 * ch(0);
    if 1.05 / (lum + 0.05) >= 4.5 {
        0xffffff
    } else if (lum + 0.05) / (ON_LIGHT_LUM + 0.05) >= 4.5 {
        ON_LIGHT
    } else {
        0x000000
    }
}

/// 段の色（段が 3 つまでは今の 3 色・4 つ以上は A → B → C の間を等分）
pub fn rank_color(ri: usize, count: usize) -> u32 {
    if count <= 3 {
        return RANK[ri.min(2)];
    }
    let t = (ri as f64 / (count - 1) as f64).min(1.);
    if t <= 0.5 {
        mix(RANK[1], RANK[0], t * 2.)
    } else {
        mix(RANK[2], RANK[1], (t - 0.5) * 2.)
    }
}

pub fn badge(name: &str, ri: usize, count: usize) -> Badge {
    let c = rank_color(ri, count);
    Badge(name.to_string(), c, on_fill(c))
}

/// 段の名前（A・B … Z・AA）
pub fn rank_name(i: usize) -> String {
    let (mut i, mut out) = (i + 1, vec![]);
    while i > 0 {
        out.push((b'A' + ((i - 1) % 26) as u8) as char);
        i = (i - 1) / 26;
    }
    out.iter().rev().collect()
}

/// 段の決まり（品種ごとか・線・段の数）
struct Ranks {
    each: bool,
    lims: Vec<f64>,
    count: usize,
}

fn ranks_of(cur: &Value, o: &Value) -> Ranks {
    let r = &cur["ranks"];
    let lims = |v: &Value| arr(v).iter().filter_map(Value::as_f64).collect::<Vec<_>>();
    if r.is_object() {
        return Ranks { each: truthy(&r["each"]), lims: lims(&r["lims"]), count: r["count"].as_u64().unwrap_or(3) as usize };
    }
    let each = s(o, "rankBy") == "each";
    let own = if o["lims"].is_array() { lims(&o["lims"]) } else { super::opstab::lims(o) };
    let count = if each { arr(&cur["items"]).len() } else { own.len() + 1 };
    Ranks { each, lims: own, count }
}

fn f(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(0.)
}

/// 整数の % はそのまま・小数は 1 桁（+v の字）
fn pct_text(v: f64) -> String {
    upto(v, 3).replace(',', "")
}

fn one(v: f64) -> String {
    fixed(v, 1)
}

/// 量の字（作業時間は時間・ほかは小数 1 桁まで）
fn qty_text(q: &str, v: Option<f64>) -> String {
    match v {
        None => "–".into(),
        Some(v) if q == "time" => format!("{}h", to_fixed(v / 60., 1)),
        Some(v) => upto((v * 10. + 0.5).floor() / 10., 1),
    }
}

fn hrs(m: Option<f64>) -> String {
    m.map_or("–".into(), |m| format!("{}h", upto(m / 60., usize::from(m < 6000.))))
}

fn blank(v: &str) -> String {
    if v.is_empty() {
        "（空欄）".into()
    } else {
        v.into()
    }
}

fn parts(x: &Value) -> Vec<String> {
    match x["parts"].as_array() {
        Some(p) => p.iter().map(|v| v.as_str().unwrap_or("").to_string()).collect(),
        None => vec![s(x, "key").to_string()],
    }
}

fn range_text(r: &Value) -> String {
    let md = |v: &Value| {
        let t = v.as_str().unwrap_or("");
        match (t.get(5..7).and_then(|x| x.parse::<u32>().ok()), t.get(8..10).and_then(|x| x.parse::<u32>().ok())) {
            (Some(m), Some(d)) => format!("{m}/{d}"),
            _ => String::new(),
        }
    };
    if r[0].as_str().unwrap_or("").is_empty() {
        String::new()
    } else if r[0] == r[1] {
        md(&r[0])
    } else {
        format!("{}〜{}", md(&r[0]), md(&r[1]))
    }
}

/// 列（鍵・見出し・狭いときに隠す順〈0 は隠さない〉・セル）
struct Raw {
    key: &'static str,
    head: String,
    drop: u8,
    cells: Vec<Cell>,
}

/// w・h … 中身の幅と高さ。見ている設備は p の "_eq"（"" は全設備。無ければ始めの決まり）・選ぶ欄を開いているかは "_open"
pub fn abc(p: &Value, d: &Value, w: f32, h: f32, measure: Measure) -> Abc {
    let eqs = arr(&d["equips"]);
    let empty = |t: &str| Abc { empty: t.into(), ..Abc::default() };
    if eqs.is_empty() {
        return empty("当たる設備がありません");
    }
    if s(d, "cls").is_empty() {
        return empty("品種の列を選んでください（組む所の「品種」）");
    }
    let o = &p["ops"];
    let q = [s(d, "qty"), s(o, "qty"), "lots"].into_iter().find(|x| !x.is_empty()).unwrap_or("lots");
    let want = p["_eq"].as_str().unwrap_or(if eqs.len() > 1 { "" } else { s(&eqs[0], "name") });
    let cur = if want.is_empty() { &d["all"] } else { eqs.iter().find(|e| s(e, "name") == want).unwrap_or(&eqs[0]) };
    let now = if want.is_empty() { "" } else { s(cur, "name") };
    let mut tabs = vec![];
    if eqs.len() > 1 {
        let tab = |key: &str, label: &str| Tab { key: key.into(), label: label.into(), on: key == now };
        tabs.push(tab("", "全設備"));
        tabs.extend(eqs.iter().map(|e| tab(s(e, "name"), s(e, "name"))));
    }
    let tabs_w: f32 = tabs.iter().map(|t| measure(&t.label, 12., t.on) + 22. + GAP).sum::<f32>() - GAP;
    let select = tabs_w > w + 1.;

    let items = arr(&cur["items"]);
    let hide: Vec<&str> = arr(&o["hide"]).iter().filter_map(Value::as_str).collect();
    let show = |k: &str| !hide.contains(&k);
    let chart_w = if w >= 680. && show("chart") { (w * 0.42).min(420.).round() } else { 0. };
    let tab_h = if tabs.is_empty() { 0. } else { TAB_H + GAP };
    let foot_h = if show("foot") { FOOT_H + GAP } else { 0. };
    let rk = ranks_of(cur, o);
    let badge_of = |x: &Value| {
        let name = s(x, "rank");
        let ri = x["ri"].as_u64().map(|v| v as usize).unwrap_or_else(|| "ABC".find(name).unwrap_or(0));
        badge(name, ri, rk.count)
    };
    let lead = want.is_empty() && s(d, "span") == "lead";
    let unit = if lead { "ロット" } else { "本" };
    let refer = Some(&cur["ref"]).filter(|r| r.is_object());

    // 図: 左上の題（上位 n）まで入る高さがあるときだけ
    let room = h - tab_h - foot_h;
    let name_w = items
        .iter()
        .take(30)
        .flat_map(|x| if parts(x).len() > 1 { parts(x) } else { vec![s(x, "key").to_string()] })
        .map(|v| measure(if v.is_empty() { "空" } else { &v }, AX, false))
        .fold(18., f32::max);
    let chart = (chart_w > 0. && room >= 96. && !items.is_empty()).then(|| {
        let n = (((chart_w - 86.) / (name_w + 8.).max(22.)).floor() as usize).min(items.len()).max(3).min(items.len());
        let fill = |x: &Value| if show("rank") { badge_of(x).1 } else { PLAIN };
        pareto(&items[..n], (chart_w, room), show("rank").then_some(&rk), items.len(), q, &fill, measure)
    });
    let mut lost: Vec<String> = vec![];
    if show("chart") && chart.is_none() && !items.is_empty() {
        lost.push("パレート図".into());
    }
    let left = if chart.is_some() { chart_w + MAIN_GAP } else { 0. };
    let tw = w - left;

    // 列
    let cls: Vec<String> = match arr(&d["clsList"]) {
        [] => vec![s(d, "cls").to_string()],
        l => l.iter().map(|v| v.as_str().unwrap_or("").to_string()).collect(),
    };
    let split = cls.len() > 1 && w - chart_w >= 420. + cls.len() as f32 * 70.;
    let first = (((room - 24.) / 17.).floor().max(1.) as usize).min(items.len());
    let rows = &items[..first];
    let mut cols: Vec<Raw> = vec![];
    if split {
        for (i, c) in cls.iter().enumerate() {
            let cells = rows.iter().map(|x| Cell::Key(blank(parts(x).get(i).map_or("", String::as_str)))).collect();
            cols.push(Raw { key: "key", head: c.clone(), drop: 0, cells });
        }
    } else {
        let key = |x: &Value| Cell::Key(parts(x).iter().map(|v| blank(v)).collect::<Vec<_>>().join("／"));
        cols.push(Raw { key: "key", head: cls.join(" × "), drop: 0, cells: rows.iter().map(key).collect() });
    }
    // 1 本あたりの時間: 列の中で 10 時間を超える物があれば列ごと時間で、無ければ分
    let in_h = items.iter().any(|x| x["avg"].as_f64().is_some_and(|a| a >= 600.));
    let q_word = match q {
        "lots" => "本数",
        "time" => "負荷",
        q => q,
    };
    let mut add = |key: &'static str, head: String, drop: u8, cell: &dyn Fn(&Value) -> Cell| {
        if key == "qty" || key == "lots" || show(key) {
            cols.push(Raw { key, head, drop, cells: rows.iter().map(cell).collect() });
        }
    };
    if q != "lots" && q != "time" {
        add("qty", format!("{q}の計"), 0, &|x| Cell::Num(qty_text(q, x["qty"].as_f64())));
    }
    add("lots", if lead { "ロット数" } else { "本数" }.into(), 0, &|x| Cell::Num(num(f(x, "lots"))));
    add("avg", if lead { "平均 LT" } else { "平均作業" }.into(), 4, &|x| {
        Cell::Num(x["avg"].as_f64().map_or("–".into(), |m| {
            if in_h {
                format!("{}h", to_fixed(m / 60., 1))
            } else {
                format!("{} 分", to_fixed(m, 1))
            }
        }))
    });
    add("occ", "占有時間".into(), 5, &|x| Cell::Num(hrs(x["occ"].as_f64())));
    add("share", "本数比".into(), 1, &|x| {
        Cell::Num(format!("{}%", to_fixed(x["lotShare"].as_f64().unwrap_or_else(|| f(x, "share")), 1)))
    });
    add("lshare", "負荷比".into(), 3, &|x| {
        let t = format!("{}%", to_fixed(f(x, "occShare"), 1));
        if x["occShare"].as_f64().is_some_and(|v| v - f(x, "lotShare") >= 2.) {
            Cell::Up(t)
        } else {
            Cell::Num(t)
        }
    });
    add("cum", format!("累積（{q_word}）"), 0, &|x| {
        let c = if show("rank") { badge_of(x).1 } else { PLAIN };
        Cell::Cum(format!("{}%", to_fixed(f(x, "cum"), 1)), Some(((f(x, "cum") as f32 / 100.).min(1.), c)))
    });
    add("rank", "ABC".into(), 0, &|x| Cell::Rank(badge_of(x)));
    let a = if refer.is_some() { "（A）" } else { "" };
    add("factor", if refer.is_some() { "係数（A）" } else { "換算係数" }.into(), 7, &|x| match (
        x[if refer.is_some() { "refFactor" } else { "factor" }].as_f64(),
        refer.is_some(),
    ) {
        (None, true) => Cell::Missing("1.00*".into()),
        (None, false) => Cell::Num("–".into()),
        (Some(v), _) if (v - 1.).abs() >= 0.15 => Cell::Far(to_fixed(v, 2)),
        (Some(v), _) => Cell::Num(to_fixed(v, 2)),
    });
    add("conv", format!("換算本数{a}"), 6, &|x| {
        Cell::Num(x[if refer.is_some() { "refConv" } else { "conv" }].as_f64().map_or("–".into(), one))
    });

    // 幅: 中身の幅を足して入らなければ、要らない順に隠す（本数比 → 累積の帯 → 負荷比 → 平均作業 → 占有時間 → 換算本数 → 換算係数）
    let natural = |c: &Raw, n: usize, i: usize| {
        let head = measure(&c.head, HEAD_FS, true);
        let cells = c.cells.iter().take(n).map(|x| match x {
            Cell::Key(t) => measure(t, FS, i == 0),
            Cell::Up(t) | Cell::Far(t) => measure(t, FS, true),
            Cell::Cum(t, bar) => measure(t, FS, false).max(CUM_N) + bar.map_or(0., |_| CUM_BAR.0 + CUM_BAR.1),
            Cell::Rank(b) => (measure(&b.0, HEAD_FS, true) + 6.).max(20.),
            x => measure(x.text(), FS, false),
        });
        let wide = cells.fold(head, f32::max) + PAD * 2.;
        match (c.key, i) {
            ("key", 0) => wide.min(12. * FS),
            ("key", _) => wide.min(9. * FS),
            _ => wide,
        }
    };
    let total = |cols: &[Raw], n: usize| cols.iter().enumerate().map(|(i, c)| natural(c, n, i)).sum::<f32>();
    for k in 1..=7 {
        if total(&cols, first) <= tw + 1. {
            break;
        }
        if k == 2 {
            for x in cols.iter_mut().flat_map(|c| &mut c.cells) {
                if let Cell::Cum(_, bar) = x {
                    *bar = None;
                }
            }
        } else {
            cols.retain(|c| c.drop != k);
        }
    }
    // 隠した列の名（図の後に、列の並びの順）
    let shown: Vec<&str> = cols.iter().map(|c| c.key).collect();
    let names = [
        ("avg", if lead { "平均 LT" } else { "平均作業" }.to_string()),
        ("occ", "占有時間".into()),
        ("share", "本数比".into()),
        ("lshare", "負荷比".into()),
        ("factor", if refer.is_some() { "係数（A）" } else { "換算係数" }.into()),
        ("conv", format!("換算本数{a}")),
    ];
    lost.extend(names.into_iter().filter(|(k, _)| show(k) && !shown.contains(k)).map(|x| x.1));
    let omitted = if lost.is_empty() { String::new() } else { format!("狭いので省略: {}", lost.join("・")) };
    let short = format!("狭いので {} 項目を省略", lost.len());
    let info = |t: &str| measure("ⓘ ", FOOT_FS, false) + measure(t, FOOT_FS, true);

    // 入る行だけ。入らない品種は下の段に「ほか n 品種」。下の段を出さない組みでは、省いた物と一緒に表の上で言う（黙って落とさない）。
    // 少なくて下が空くときは、行を高くして埋める（18〜28）
    let line: f32 = 18.;
    let rows_in = |noted: bool| {
        let table_h = room - if noted { NOTE_H + GAP } else { 0. };
        let mut n = first;
        while n > 1 && HEAD_H + line * n as f32 > table_h + 1. {
            n -= 1;
        }
        (n, table_h)
    };
    let silent = !show("foot");
    let mut noted = silent && !omitted.is_empty();
    let (mut n, mut table_h) = rows_in(noted);
    if silent && !noted && n < items.len() {
        noted = true;
        (n, table_h) = rows_in(true);
    }
    let rest = |long: bool| {
        let more = if long { "（パネルを高くすると出ます）" } else { "" };
        if items.len() > n {
            format!("ほか {} 品種{more}", items.len() - n)
        } else {
            String::new()
        }
    };
    // 入る中でいちばん詳しい言い方（省いた物の名 → 数、残りの品種の説明 → 数だけ）
    let told = |om: &str, long: bool| [om, &rest(long)].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ／ ");
    let brief = if lost.len() > 1 { &short } else { &omitted };
    let mut ways = vec![told(&omitted, true), told(&omitted, false), told(brief, true)];
    let last = told(brief, false);
    ways.retain(|t| info(t) <= w + 1.);
    let note = if noted { ways.into_iter().next().unwrap_or(last) } else { String::new() };
    let row_h = if n == items.len() && n > 0 {
        let free = table_h - HEAD_H.round();
        ((free / n as f32).floor() - 1.).clamp(line, 28.)
    } else {
        line
    };
    let ws: Vec<f32> = cols.iter().enumerate().map(|(i, c)| natural(c, n, i)).collect();
    let k = if n == 0 { 1. } else { (tw / ws.iter().sum::<f32>()).max(1.) };
    let mut x = left;
    let out: Vec<Col> = cols
        .iter()
        .zip(&ws)
        .map(|(c, cw)| {
            let cw = cw * k;
            // 名前の列の入らない字は、描く側が「…」で切る
            let col = Col { head: c.head.clone(), x, w: cw, left: c.key == "key" };
            x += cw;
            col
        })
        .collect();
    let grid = (0..n).map(|r| cols.iter().map(|c| c.cells[r].clone()).collect()).collect();

    let mut foot = vec![];
    if show("foot") {
        foot = foot_items(cur, items, refer, lead, unit, &show, &rk, &badge_of);
        let at = foot.iter().position(|x| x.kind == FootKind::NoEnd).unwrap_or(foot.len());
        if !omitted.is_empty() {
            foot.insert(at, Foot { kind: FootKind::Omitted, parts: vec![Part::Text(omitted.clone())] });
        }
        if items.len() > n {
            foot.push(Foot { kind: FootKind::Rest, parts: vec![Part::Text(rest(true))] });
        }
        fit_foot(&mut foot, w, (lost.len() > 1).then_some(short.as_str()), measure);
    }
    Abc {
        empty: String::new(),
        tabs,
        select,
        open: select && truthy(&p["_open"]),
        note,
        chart,
        top: tab_h + if noted { NOTE_H + GAP } else { 0. },
        left,
        cols: out,
        rows: grid,
        row_h,
        none: items.is_empty(),
        foot,
    }
}

/// 下の段の物（省いた物・ほか n 品種 は呼ぶ側が足す）
#[allow(clippy::too_many_arguments)]
fn foot_items(
    cur: &Value,
    items: &[Value],
    refer: Option<&Value>,
    lead: bool,
    unit: &str,
    show: &dyn Fn(&str) -> bool,
    rk: &Ranks,
    badge_of: &dyn Fn(&Value) -> Badge,
) -> Vec<Foot> {
    let text = |t: String| Part::Text(t);
    let mut out = vec![];
    let mut add = |kind, parts| out.push(Foot { kind, parts });
    if show("rank") {
        // 段ごとの品種の数（段の札は、その段の最後の品種から）
        let mut counts: Vec<(Badge, usize)> = vec![];
        for x in items {
            let b = badge_of(x);
            match counts.iter_mut().find(|c| c.0 .0 == b.0) {
                Some(c) => *c = (b, c.1 + 1),
                None => counts.push((b, 1)),
            }
        }
        let mut ps = vec![];
        if rk.each && counts.len() > 1 {
            ps.push(text("品種ごと ".into()));
            ps.push(Part::Badge(counts[0].0.clone()));
            ps.push(text("〜".into()));
            ps.push(Part::Badge(counts[counts.len() - 1].0.clone()));
            ps.push(text(format!(" {} 段", counts.len())));
        } else {
            for (i, (b, n)) in counts.into_iter().enumerate() {
                if i > 0 {
                    ps.push(text("　".into()));
                }
                ps.push(Part::Badge(b));
                ps.push(text(format!("{n} 品種")));
            }
        }
        add(FootKind::Ranks, ps);
    }
    if lead {
        add(FootKind::Lead, vec![text("リードタイム".into())]);
    }
    if show("occ") {
        add(FootKind::Occ, vec![text("占有時間の計 ".into()), Part::Bold(hrs(cur["occ"].as_f64()))]);
    }
    if let Some(r) = refer {
        let miss = r["missing"].as_i64().filter(|n| *n != 0).map(|n| format!("・A に無い {n}")).unwrap_or_default();
        add(
            FootKind::Ref,
            vec![
                text(format!("A（{}）の係数", range_text(&r["range"]))),
                text("で換算 ".into()),
                Part::Bold(one(f(r, "conv"))),
                text(format!("（実{unit}数 {}{miss}）", num(f(r, "lots")))),
            ],
        );
    }
    if show("factor") || show("conv") {
        let base = &refer.unwrap_or(cur)["base"];
        let min = base["minutes"].as_f64().filter(|m| *m != 0.).map(|m| format!(" {} 分 ＝ 1.00", to_fixed(m, 1))).unwrap_or_default();
        let name = if s(base, "name").is_empty() { "–" } else { s(base, "name") };
        add(FootKind::Base, vec![text(format!("基準{}: {name}{min}", if refer.is_some() { "（A）" } else { "" }))]);
    }
    if show("conv") && refer.is_none() {
        let tail = text(format!("（実{unit}数 {}）", num(f(cur, "lots"))));
        add(FootKind::Conv, vec![text("換算本数の計 ".into()), Part::Bold(one(f(cur, "conv"))), tail]);
    }
    if let Some(n) = cur["noEnd"].as_i64().filter(|n| *n != 0) {
        add(FootKind::NoEnd, vec![text(format!("区間なし {n} {unit}"))]);
    }
    out
}

/// 物 1 つの幅（段の札は 16 以上・右に 3 空ける）
fn foot_w(x: &Foot, measure: Measure) -> f32 {
    let bold = matches!(x.kind, FootKind::Lead | FootKind::NoEnd | FootKind::Omitted);
    let base: f32 = x
        .parts
        .iter()
        .map(|p| match p {
            Part::Text(t) => measure(t, FOOT_FS, bold),
            Part::Bold(t) => measure(t, FOOT_FS, true),
            Part::Badge(b) => (measure(&b.0, AX, true) + 6.).max(16.) + 3.,
        })
        .sum();
    base + match x.kind {
        FootKind::Lead => 18.,
        FootKind::Omitted => measure("ⓘ ", FOOT_FS, false),
        _ => 0.,
    }
}

/// 入らなければ、省いた物の字を短くし、基準 → 占有時間の計 → 換算本数の計 の順に隠し、「ほか n 品種」の説明を落とし、段の数を隠す
fn fit_foot(foot: &mut Vec<Foot>, w: f32, short: Option<&str>, measure: Measure) {
    let over = |xs: &[Foot]| xs.iter().map(|x| foot_w(x, measure)).sum::<f32>() + FOOT_GAP * xs.len().saturating_sub(1) as f32 > w + 1.;
    if let Some(t) = short.filter(|_| over(foot)) {
        for x in foot.iter_mut().filter(|x| x.kind == FootKind::Omitted) {
            x.parts = vec![Part::Text(t.into())];
        }
    }
    use FootKind::*;
    for ks in [&[Base][..], &[Occ], &[Conv]] {
        if !over(foot) {
            break;
        }
        foot.retain(|x| !ks.contains(&x.kind));
    }
    // 地点 A の換算の計が入らなければ、いつの係数かだけを残す（見出しの「（A）」がどの期間か分からなくなる）
    if over(foot) {
        for x in foot.iter_mut().filter(|x| x.kind == Ref) {
            x.parts.truncate(1);
        }
    }
    // まだ入らなければ、残りの品種の数だけを言う（中身の段の数より先に、出し方の説明を落とす）
    if over(foot) {
        for x in foot.iter_mut().filter(|x| x.kind == Rest) {
            let t = x.text();
            x.parts = vec![Part::Text(t.split('（').next().unwrap_or_default().into())];
        }
    }
    for k in [Ranks, Ref] {
        if over(foot) {
            foot.retain(|x| x.kind != k);
        }
    }
}

/// 線の字どうしの間（11 の字が重ならない）
const LIM_GAP: f32 = 12.;

/// 下から上へ並ぶ字の縦の位置 ys を、LIM_GAP ずつ離して lo〜hi に収める（上へ逃がし、上の端に当たれば下へ戻す）。入らない数なら None
fn spread(ys: &[f32], lo: f32, hi: f32) -> Option<Vec<f32>> {
    if ys.len() as f32 * LIM_GAP > hi - lo {
        return None;
    }
    let mut out = ys.to_vec();
    for i in 1..out.len() {
        out[i] = out[i].min(out[i - 1] - LIM_GAP);
    }
    let mut floor = lo;
    for y in out.iter_mut().rev() {
        *y = y.max(floor);
        floor = *y + LIM_GAP;
    }
    Some(out)
}

/// パレート図（棒＝量の大きい順・線＝累積構成比・段の線）。ranks … 段を出すとき。all … 全部の品種の数
fn pareto(
    items: &[Value],
    (w, h): (f32, f32),
    ranks: Option<&Ranks>,
    all: usize,
    q: &str,
    fill: &dyn Fn(&Value) -> u32,
    measure: Measure,
) -> Pareto {
    let n = items.len();
    let cut = all > n;
    // 組み合わせの品種は、棒の下の名前を列ごとの段に（3 段まで）
    let lines = items.iter().map(|x| parts(x).len()).max().unwrap_or(1).clamp(1, 3);
    let lims: Vec<f64> = ranks.filter(|r| !r.each).map(|r| r.lims.iter().copied().filter(|v| *v < 100.).collect()).unwrap_or_default();
    let lim_text = |i: usize| format!("{} {}%", rank_name(i), pct_text(lims[i]));
    let mw = |t: &str| measure(t, AX, false).ceil();
    let max = items.iter().map(|x| f(x, "qty")).fold(f64::MIN, f64::max);
    let max = if max == 0. { 1. } else { max };
    let top = qty_text(q, Some(max));
    let l = (mw(&top) + 6.).max(34.);
    let r = (0..lims.len()).map(|i| mw(&lim_text(i)) + 8.).fold(48., f32::max);
    let t = if cut { 26. } else { 12. };
    let (iw, ih) = (w - l - r, h - t - 10. - 12. * lines as f32);
    let bw = iw / n as f32;
    let yc = |c: f64| t + ih - (c / 100.) as f32 * ih;
    let mut texts = vec![];
    let mut put = |x: f32, y: f32, text: String, anchor: Anchor, name: bool| texts.push(Label { x, y, text, anchor, name });
    // 線の字は、近い線どうしを上下へ逃がして全部書く。それでも入らない数なら、前の字と 14 以上離れる物だけ
    let near = lims.len() == 2 && yc(lims[0]) - yc(lims[1]) < 12.;
    let ys: Vec<f32> = lims.iter().map(|v| yc(*v) + 4.).collect();
    let ys = if near { vec![ys[0] + 7., ys[1] - 7.] } else { spread(&ys, 10., t + ih + 4.).unwrap_or(ys) };
    let mut last = f32::INFINITY;
    for (i, ty) in ys.into_iter().enumerate() {
        if last - ty >= LIM_GAP {
            put(l + iw + 4., ty, lim_text(i), Anchor::Start, false);
            last = ty;
        }
    }
    let line_tip =
        |(i, v): (usize, &f64)| Zone::new(Area::Line(l, yc(*v), l + iw, yc(*v)), format!("{} の線 {}%", rank_name(i), pct_text(*v)));
    let mut tips: Vec<Zone> = lims.iter().enumerate().map(line_tip).collect();
    let mut bars = vec![];
    for (i, x) in items.iter().enumerate() {
        let bh = ((f(x, "qty") / max) as f32 * ih).max(0.);
        let x0 = l + i as f32 * bw;
        bars.push((x0 + bw * 0.14, t + ih - bh, bw * 0.72, bh, fill(x)));
        let key = Some(s(x, "key")).filter(|k| !k.is_empty()).unwrap_or("（空欄）");
        let rank = if ranks.is_some() { format!("{}・", s(x, "rank")) } else { String::new() };
        let tip = format!("{key}: {rank}構成比 {}%・累積 {}%", to_fixed(f(x, "share"), 1), to_fixed(f(x, "cum"), 1));
        tips.push(Zone::new(Area::Rect(x0 + bw * 0.14, t + ih - bh, bw * 0.72, bh), tip));
        if bw >= 24. {
            let ps = if lines > 1 { parts(x) } else { vec![s(x, "key").to_string()] };
            for (k, v) in ps.iter().take(lines).enumerate() {
                let name = fit_w(if v.is_empty() { "空" } else { v }, bw - 4., AX, false, measure);
                put(x0 + bw / 2., t + ih + 13. + 12. * k as f32, name, Anchor::Middle, true);
            }
        }
    }
    put(l - 4., t + 4., top, Anchor::End, false);
    put(l - 4., t + ih + 4., "0".into(), Anchor::End, false);
    if last - t > 16. {
        put(l + iw + 4., t + 4., "100%".into(), Anchor::Start, false);
    }
    if cut {
        put(l, 11., format!("上位 {n} / 全 {all} 品種"), Anchor::Start, false);
    }
    Pareto {
        w,
        h,
        axis: (l, l + iw, t + ih),
        lims: lims.iter().map(|v| yc(*v)).collect(),
        bars,
        line: items.iter().enumerate().map(|(i, x)| (l + (i as f32 + 0.5) * bw, yc(f(x, "cum")))).collect(),
        texts,
        tips,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn est(t: &str, z: f32, _: bool) -> f32 {
        t.chars().map(|c| if c.is_ascii() { 0.6 } else { 1. }).sum::<f32>() * z
    }

    fn item(key: &str, rank: &str, cum: f64) -> Value {
        json!({"key": key, "parts": key.split('／').collect::<Vec<_>>(), "rank": rank, "ri": "ABC".find(rank), "lots": 1200, "qty": 1200,
            "avg": 65.5, "occ": 6000, "share": 50.0, "lotShare": 50.0, "occShare": 53.0, "cum": cum, "factor": 1.2, "conv": 1440.0})
    }

    fn eq(name: &str, items: Vec<Value>) -> Value {
        json!({"name": name, "items": items, "ranks": [], "lims": [70, 90], "total": 2400, "lots": 2400, "conv": 2880.0})
    }

    fn data(cls: &[&str], items: Vec<Value>) -> Value {
        json!({"kind": "abc", "cls": cls.join(" × "), "clsList": cls, "qty": "lots",
            "all": eq("", items.clone()), "equips": [eq("CR1", items), eq("CR2", vec![item("乙", "A", 100.0)])]})
    }

    fn two() -> Vec<Value> {
        vec![item("甲", "A", 50.0), item("乙", "B", 100.0)]
    }

    fn heads(a: &Abc) -> String {
        a.cols.iter().map(|c| c.head.as_str()).collect::<Vec<_>>().join("|")
    }

    #[test]
    fn what_does_not_fit_is_told() {
        let (p, d) = (json!({"visual": "abc"}), data(&["合金"], two()));
        let wide = abc(&p, &d, 1000., 260., &est);
        assert_eq!(heads(&wide), "合金|本数|平均作業|占有時間|本数比|負荷比|累積（本数）|ABC|換算係数|換算本数");
        assert!(wide.chart.is_some() && wide.foot.iter().all(|x| x.kind != FootKind::Omitted));
        // 狭い: 要らない順に隠し、図と隠した列の名を言う。名が入らなければ数で言う（どちらも黙らない）
        let mid = abc(&p, &d, 420., 260., &est);
        assert_eq!(heads(&mid), "合金|本数|占有時間|累積（本数）|ABC|換算係数|換算本数");
        let told = |a: &Abc| a.foot.iter().find(|x| x.kind == FootKind::Omitted).map(Foot::text);
        assert_eq!(told(&mid).as_deref(), Some("狭いので 4 項目を省略"));
        // 下の段を出さない組みでも、表の上で言う
        let mut q = p.clone();
        q["ops"] = json!({"hide": ["foot", "chart"]});
        let a = abc(&q, &d, 420., 260., &est);
        assert!(a.foot.is_empty());
        assert_eq!(a.note, "狭いので省略: 平均作業・本数比・負荷比");
        // 出さないと決めた物は、省いたと言わない
        q["ops"] = json!({"hide": ["chart", "avg", "share", "lshare"]});
        assert_eq!(told(&abc(&q, &d, 420., 260., &est)), None);
    }

    #[test]
    fn rows_that_do_not_fit_are_counted() {
        let items = (0..20).map(|i| item(&format!("品{i}"), "A", 5.0 * (i + 1) as f64)).collect();
        let a = abc(&json!({"visual": "abc"}), &data(&["合金"], items), 1000., 160., &est);
        assert!(a.rows.len() < 20 && !a.rows.is_empty());
        let rest = a.foot.iter().find(|x| x.kind == FootKind::Rest).unwrap().text();
        assert!(rest.starts_with(&format!("ほか {} 品種", 20 - a.rows.len())), "{rest}");
        // 表は下の段に掛からない
        assert!(a.top + HEAD_H + a.rows.len() as f32 * a.row_h <= 160. - FOOT_H, "{}", a.rows.len());
        // 狭くて字が入らなければ、数だけを言う（右の端で切れない）
        assert!(rest.ends_with("（パネルを高くすると出ます）"), "{rest}");
        let mut d = data(&["合金"], (0..20).map(|i| item(&format!("品{i}"), "A", 5.0 * (i + 1) as f64)).collect());
        d["all"]["noEnd"] = json!(2);
        let a = abc(&json!({"visual": "abc"}), &d, 420., 160., &est);
        assert_eq!(a.foot.last().unwrap().text(), format!("ほか {} 品種", 20 - a.rows.len()));
        let gaps = FOOT_GAP * (a.foot.len() - 1) as f32;
        assert!(a.foot.iter().map(|x| foot_w(x, &est)).sum::<f32>() + gaps <= 420. + 1., "{:?}", a.foot);
        // 下の段を出さない組みでも、表の上で言う
        let p = json!({"visual": "abc", "ops": {"hide": ["foot", "chart"]}});
        let a = abc(&p, &d, 1000., 160., &est);
        assert_eq!(a.note, format!("ほか {} 品種（パネルを高くすると出ます）", 20 - a.rows.len()));
        assert!(a.top + HEAD_H + a.rows.len() as f32 * a.row_h <= 160. + 1.);
        let a = abc(&p, &d, 420., 160., &est);
        assert!(a.note.starts_with("狭いので") && a.note.ends_with("品種"), "{}", a.note);
    }

    #[test]
    fn the_picked_equipment_is_shown() {
        let d = data(&["合金"], two());
        let on = |a: &Abc| a.tabs.iter().find(|t| t.on).unwrap().label.clone();
        let a = abc(&json!({"visual": "abc"}), &d, 900., 260., &est);
        assert_eq!((on(&a).as_str(), a.rows.len()), ("全設備", 2));
        let a = abc(&json!({"visual": "abc", "_eq": "CR2"}), &d, 900., 260., &est);
        assert_eq!((on(&a).as_str(), a.rows.len()), ("CR2", 1));
        // 選んだ設備が次の答えに無ければ、始めの決まりに戻る
        let a = abc(&json!({"visual": "abc", "_eq": "無い"}), &d, 900., 260., &est);
        assert_eq!(a.tabs.iter().filter(|t| t.on).count(), 1);
        // 札が並び切らなければ選ぶ欄。開くのは欄のときだけ
        let mut many = d.clone();
        many["equips"] = json!((0..30).map(|i| eq(&format!("設備{i}"), two())).collect::<Vec<_>>());
        let a = abc(&json!({"visual": "abc", "_open": true}), &many, 900., 260., &est);
        assert!(a.select && a.open);
        assert!(!abc(&json!({"visual": "abc", "_open": true}), &d, 900., 260., &est).open);
    }

    #[test]
    fn two_columns_split_when_there_is_room() {
        let d = data(&["合金", "調質"], vec![item("甲／O", "A", 60.0), item("乙／", "B", 100.0)]);
        let wide = abc(&json!({"visual": "abc"}), &d, 1300., 260., &est);
        assert!(heads(&wide).starts_with("合金|調質|"), "{}", heads(&wide));
        assert_eq!(wide.rows[1][1], Cell::Key("（空欄）".into()));
        let low = abc(&json!({"visual": "abc"}), &d, 460., 260., &est);
        assert!(heads(&low).starts_with("合金 × 調質|"), "{}", heads(&low));
        assert_eq!(low.rows[1][0], Cell::Key("乙／（空欄）".into()));
    }

    #[test]
    fn pareto_stays_inside_its_box() {
        let a = abc(&json!({"visual": "abc"}), &data(&["合金"], two()), 1000., 260., &est);
        let c = a.chart.unwrap();
        assert!(c.bars.iter().all(|b| b.0 >= 0. && b.0 + b.2 <= c.w && b.1 >= 0. && b.1 + b.3 <= c.h), "{:?}", c.bars);
        assert_eq!((c.line.len(), c.lims.len()), (2, 2));
        // 指を置いた説明: 段の線 → 棒の順に、描いた物の数だけ
        let tips: Vec<&str> = c.tips.iter().map(|z| z.text.as_str()).collect();
        assert_eq!(tips.len(), 4);
        assert!(tips[0].starts_with("A の線 ") && tips[2].contains("構成比 ") && tips[2].contains("%・累積 "), "{tips:?}");
        // 目盛りの字は左の端から出ない（幅は字から決める）
        for t in c.texts.iter().filter(|t| t.anchor == Anchor::End) {
            assert!(t.x - est(&t.text, AX, false) >= -0.5, "{t:?}");
        }
        // 低い所では図を出さない
        assert!(abc(&json!({"visual": "abc"}), &data(&["合金"], two()), 1000., 120., &est).chart.is_none());
    }

    #[test]
    fn every_line_has_its_name() {
        let d = data(&["合金"], two());
        let p = json!({"visual": "abc", "ops": {"lims": [70, 90, 95]}});
        let c = abc(&p, &d, 1000., 190., &est).chart.unwrap();
        let ys: Vec<(f32, &str)> = c.texts.iter().filter(|t| t.text.ends_with('%')).map(|t| (t.y, t.text.as_str())).collect();
        assert_eq!(c.lims.len(), 3);
        for n in ["A 70%", "B 90%", "C 95%"] {
            assert!(ys.iter().any(|t| t.1 == n), "{n}: {ys:?}");
        }
        assert!(ys.iter().all(|a| ys.iter().all(|b| a.1 == b.1 || (a.0 - b.0).abs() >= LIM_GAP)), "{ys:?}");
        // 上の端に当たれば下へ戻し、入らない数なら動かさない
        assert_eq!(spread(&[20., 14., 11.], 10., 100.), Some(vec![34., 22., 10.]));
        assert_eq!(spread(&[20., 14., 11.], 10., 30.), None);
    }

    #[test]
    fn the_reference_period_stays() {
        let mut d = data(&["合金"], two());
        let r = json!({"range": ["2026-09-20", "2026-09-26"], "conv": 100.0, "lots": 90, "missing": 0, "base": {"name": "全作業の平均", "minutes": 60.0}});
        d["all"]["ref"] = r;
        d["all"]["noEnd"] = json!(2);
        let at = |w: f32| abc(&json!({"visual": "abc"}), &d, w, 260., &est).foot.iter().find(|x| x.kind == FootKind::Ref).map(Foot::text);
        let wide = at(1300.).unwrap();
        assert!(wide.contains("換算 ") && wide.contains("（実本数 90）"), "{wide}");
        let slim = at(500.).unwrap();
        assert!(slim.ends_with("）の係数") && wide.starts_with(&slim), "{slim}");
    }

    #[test]
    fn badges_are_readable_at_every_step() {
        let lum = |c: u32| {
            let ch = |sh: u32| {
                let v = f64::from((c >> sh) & 255) / 255.;
                if v <= 0.03928 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * ch(16) + 0.7152 * ch(8) + 0.0722 * ch(0)
        };
        for n in 1..=51 {
            for i in 0..n {
                let Badge(_, bg, ink) = badge("A", i, n);
                let (a, b) = (lum(bg), lum(ink));
                let ratio = (a.max(b) + 0.05) / (a.min(b) + 0.05);
                assert!(ratio >= 4.5, "{n} 段の {i}: 地 {bg:06x} 字 {ink:06x} の差 {ratio:.2}");
            }
        }
    }

    #[test]
    fn counts_outlive_the_how_to() {
        // 幅を狭めていくと、「ほか n 品種」の説明が先に、段ごとの品種の数は後に消える
        let items: Vec<Value> = (0..20).map(|i| item(&format!("A{i}"), "A", 5. * f64::from(i + 1))).collect();
        let d = data(&["合金"], items);
        let (mut slim, mut lost) = (false, false);
        for w in (150..1400).rev().step_by(10) {
            let foot = abc(&json!({"visual": "abc"}), &d, w as f32, 160., &est).foot;
            let ranks = foot.iter().any(|x| x.kind == FootKind::Ranks);
            let how = foot.iter().any(|x| x.kind == FootKind::Rest && x.text().contains('（'));
            assert!(ranks || !how, "幅 {w}: 段の数が消えたのに説明が残る");
            slim |= ranks && !how;
            lost |= !ranks;
        }
        assert!(slim && lost);
    }
}

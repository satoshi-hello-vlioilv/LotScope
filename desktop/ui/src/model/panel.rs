//! パネルの中身（数字 kpi・横棒 bar・時の縦棒 time）。今の画面の dashboard-panels.js・lotlist-pivot-charts.js と同じ決まりで、
//! 答え（POST /api/dashboard/query）とパネルの組み・中身の大きさ（W・H）から、描く物（字・値・色・置き場）を決める。
//! 字の幅だけは描く側が測る（measure。体の字体で 11px の幅。撮影の道具の見せる値の書き出しは見積もりの幅を渡す）。

use super::{dash, fmt, kpilay, look};
use crate::theme::dash as col;
use serde_json::Value;

pub(super) fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

pub(super) fn arr(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or(&[])
}

/// セル（r・c の鍵の並びが同じ物）の値の並び。
pub fn cell<'a>(d: &'a Value, r: &[&str], c: &[&str]) -> Option<&'a [Value]> {
    let same = |x: &Value, want: &[&str]| {
        let a = arr(x);
        a.len() == want.len() && a.iter().zip(want).all(|(k, w)| k.as_str() == Some(*w))
    };
    arr(&d["cells"]).iter().find(|x| same(&x["r"], r) && same(&x["c"], c)).map(|x| arr(&x["v"]))
}

pub(super) fn num_of(v: Option<&Value>) -> Option<f64> {
    v.and_then(Value::as_f64)
}

/// 段の札（labels[i][k]。無ければ鍵のまま）。
pub(super) fn label(d: &Value, i: usize, k: &str) -> String {
    d["labels"][i][k].as_str().map(str::to_string).unwrap_or_else(|| k.to_string())
}

/// 時の段か（作業日・年月日・年月・年・時）。
pub(super) fn is_time_dim(x: &Value) -> bool {
    s(x, "column") == "@workday" || matches!(s(x, "part"), "date" | "ym" | "year" | "hour")
}

/// 自動の単位（autoUnit）: 値の単位・書式の単位 → ロット数は 実績なら「本」・ほかは「ロット」・件数は「件」。
pub fn unit(panel: &Value, m: &Value) -> String {
    if let Some(u) = m["utext"].as_str() {
        return u.into();
    }
    if let Some(u) = panel["fmt"]["utext"].as_str() {
        return u.into();
    }
    if super::numfmt::has_literal(s(&panel["fmt"], "num")) {
        return String::new(); // 書式コードに字（"本" など）があれば、そちらに任せて出さない（今の画面の autoUnit）
    }
    match s(m, "agg") {
        "lots" if s(panel, "source") == "work" => "本".into(),
        "lots" => "ロット".into(),
        "count" => "件".into(),
        _ => String::new(),
    }
}

/// 形の名前（今の画面の lotlist-pivot-charts.js の DEFS の n。登録は model::visual）。知らない形は鍵のまま。
pub fn visual_name(k: &str) -> &str {
    super::visual::name(k)
}

/// パネルの書式（fmt の digits・unit・num）→ 数の書式。
pub(super) fn panel_fmt(fm: &Value) -> fmt::Fm {
    fmt::Fm {
        digits: fm["digits"].as_u64().map(|d| d as usize),
        unit: s(fm, "unit").to_string(),
        num: s(fm, "num").to_string(),
        suffix: None,
    }
}

/// 値の書式（measFmt）: 値ごとの桁（m.dec）を、パネルの書式が桁・書式コードを決めていなければ重ねる（自動の単位は割らない）。
/// 値ごとの単位の字（m.utext）を決めた値は、パネルの書式コードを引き継がず、値ごとの桁で書き、字を後ろに付ける。
pub fn meas_fmt(fm: &Value, m: &Value) -> fmt::Fm {
    let f0 = panel_fmt(fm);
    let dec = m["dec"].as_u64().map(|d| d as usize);
    let unit = if f0.unit.is_empty() || f0.unit == "auto" { "none".to_string() } else { f0.unit.clone() };
    if let Some(u) = m["utext"].as_str() {
        return fmt::Fm { digits: dec.or(f0.digits), unit, num: String::new(), suffix: Some(u.into()) };
    }
    match dec {
        Some(d) if f0.digits.is_none() && f0.num.is_empty() => fmt::Fm { digits: Some(d), unit, ..f0 },
        _ => f0,
    }
}

/// 値の札の書式（lf）: 値ごとの桁があればその桁（パネルの書式が桁・書式コードを決めていれば、そちら）。単位の字は率の % だけ付ける（tag で書く）。
pub fn label_fmt(fm: &Value, m: &Value) -> fmt::Fm {
    let f = match m["dec"].as_u64() {
        Some(_) => meas_fmt(fm, &serde_json::json!({"dec": m["dec"]})),
        None => panel_fmt(fm),
    };
    fmt::Fm { suffix: is_pct(m).then(|| "%".into()), ..f }
}

/// 別のデータを合わせた答えの率（達成率・計算の %）か。値の札と、率だけの目盛りに % を付ける（3,700.0 が件数に見えた）。
pub(super) fn is_pct(m: &Value) -> bool {
    s(m, "role") == "rate" || (s(m, "role") == "calc" && s(m, "utext") == "%")
}

/// 種類の色（catColors）: 名前の並び（字の順に並べた物）→ 名前ごとの色。名前の字から決まる色で、同じ図に同じ色は出さない。
/// 色の並びは種類の色（CAT）か、パネルの色の組（書式の palette）。
pub fn cat_colors(names: &[String]) -> Vec<(String, u32)> {
    cat_colors_in(names, &col::CAT)
}

/// 種類の色を、色の並び list から選ぶ（catColors の list）。
pub fn cat_colors_in(names: &[String], list: &[u32]) -> Vec<(String, u32)> {
    cat_colors_base(names, list, list.len())
}

/// base … 名前の色を選ぶ頭の色の数。頭の色が尽きた名前だけ、残りの色へ（見分けやすい順に並べた組の頭 8 色を使う: 長期推移）。
pub fn cat_colors_base(names: &[String], list: &[u32], base: usize) -> Vec<(String, u32)> {
    let b = base.min(list.len()) as u32;
    let hash = |t: &str| t.chars().fold(0u32, |h, ch| h.wrapping_mul(31).wrapping_add(ch as u32));
    let mut used = vec![false; list.len()];
    names
        .iter()
        .map(|n| {
            let mut i = (hash(n) % b) as usize;
            let mut k = 0;
            while k < b && used[i] {
                i = (i + 1) % b as usize;
                k += 1;
            }
            if used[i] {
                i = used.iter().position(|u| !u).unwrap_or(hash(n) as usize % list.len());
            }
            used[i] = true;
            (n.clone(), list[i])
        })
        .collect()
}

/// JS の字の並べ方（UTF-16 の符号単位の順。Array.prototype.sort の既定）。
pub(super) fn js_sort(v: &mut [String]) {
    v.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
}

/// UTF-16 の字数（JS の length）。
pub fn js_len(t: &str) -> usize {
    t.encode_utf16().count()
}

/// 0 から始まる目盛りの最大（niceMax）: 1・2・4・6・8・10 × 10^k で v 以上の最初の物。
pub fn nice_max(v: f64) -> f64 {
    if v <= 0. || !v.is_finite() {
        return 1.;
    }
    let e = 10f64.powf(v.log10().floor());
    [1., 2., 4., 6., 8., 10.].iter().map(|k| k * e).find(|x| *x >= v).unwrap_or(10. * e)
}

// ---- 数字（kpi） ----

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Kpi {
    pub text: String,
    pub unit: String,
    /// 添え書き（数の横）
    pub meta: String,
    pub emph: bool,
    /// 添え書きを数の横に並べる形（kmeta row）
    pub row: bool,
    /// 字の大きさの見積もり（描く側が、入るまで 1px ずつ縮める）
    pub size: f32,
    /// 明細を開ける（数がある。今の画面の DR(0)）
    pub dr: bool,
    /// 見せる順の値の番号（明細の鍵の m。データどうしの計算が先）
    pub at: Vec<usize>,
    /// 目標に対する進み（書式の数字の形が棒かメーターで、目標と数があるとき）
    pub target: Option<Target>,
    /// 数の字の色（書式コードの [赤] など〈今の画面の numHtml〉→ 書式の字の色〈ncolor〉。無ければ枠の字の色）
    pub color: Option<u32>,
    /// 書式の配置（横: left・center・right・"" は自動〈左〉。縦: top・middle・bottom・"" は自動〈中央〉）と太字（bold が off でなければ太字）
    pub align: String,
    pub valign: String,
    pub bold: bool,
    /// 添え書きを数の上に置く形（kmeta top）
    pub top: bool,
    /// 添えの値（2〜4 つ目。高さに空きがあるときだけ。今の画面の .dp-ksub）
    pub subs: Vec<kpilay::KSub>,
    /// 2 つ以上の値を同じ大きさで並べる形（kpair side・stack）
    pub pair: Option<kpilay::KPair>,
    /// 描く大きさ（数の字・添え書きの字・添え書きを出すか）ときつい印。`kpilay::fit` が決める
    pub fit: kpilay::Fit,
}

/// 数字の形（版 3.39.0。書式の kpi）: 目標までの横の棒（低いパネルは 1 行）か、半円のメーター（kpiTarget）。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Target {
    /// bar・row（中身が 90px 未満の 1 行）・gauge
    pub look: String,
    /// 数・単位・目標の字（書式の桁・単位で）
    pub num: String,
    pub unit: String,
    pub goal: String,
    /// 達成率の字（Math.round(率×1000)/10 と %）と、目標に届いたか・棒とメーターの塗り（0〜1）
    pub rate: String,
    pub ok: bool,
    pub fill: f64,
    /// 塗りの色（系列の色の頭）と数の字の大きさ
    pub color: u32,
    pub size: f32,
    /// 数の字の色（書式コードの [赤] など → 書式の字の色〈ncolor〉。無ければ枠の字の色）
    pub ncolor: Option<u32>,
}

/// メーターの数の大きさの下限（これより小さくしか入らないときは 1 行の形）と、単位の字の大きさの下限。
pub const GAUGE_NUM_MIN: f32 = 16.;
pub const GAUGE_UNIT_MIN: f32 = 11.;

/// 目標に対する進み（v … 数・w・h … 中身の大きさ）。
fn target(panel: &Value, m0: &Value, v: f64, w: f32, h: f32) -> Option<Target> {
    let fm = &panel["fmt"];
    let look = s(fm, "kpi");
    let t = fm["target"].as_f64().filter(|t| *t != 0. && !t.is_nan())?;
    if !matches!(look, "bar" | "gauge") {
        return None;
    }
    let f = panel_fmt(fm);
    let num = f.text(v);
    let rate = v / t;
    // メーターの数の大きさ（数〈太字 0.6em/字〉と単位〈0.4em の全角・11px より小さくしない〉が弧の内側〈半径 r − 太さ/2〉の、字の中ほどの高さの
    // 幅の 9 割に入る大きさまで縮める。今の画面は R×0.5 のままで、横に広い数は弧の脚に重なる。GPUI_PLAN 段 G2c-3a）
    let gauge = (look == "gauge").then(|| {
        let r = (h - 34.).min(w / 2. - 12.).max(24.);
        let inner = r - (r * 0.22).max(8.) / 2.;
        let (digits, uc) = (0.6 * js_len(&num) as f32, unit(panel, m0).chars().count() as f32);
        let mut z = (r * 0.5).clamp(14., 54.);
        for _ in 0..3 {
            let dy = r * 0.18 + z * 0.35;
            let room = 2. * (inner * inner - dy * dy).max(0.).sqrt() * 0.9 - uc * (z * 0.4).max(GAUGE_UNIT_MIN);
            z = z.min(room.max(0.) / digits.max(0.6));
        }
        z
    });
    // 低いパネルは 1 行（数・棒・達成率）。棒は中身が 90px 未満。メーターは弧の内に数が 16px で入らないとき
    // （今の画面はメーターの絵を縮めて上にはみ出させるか、数を小さくして読めない。GPUI は 1 行の形にして数を見せる。GPUI_PLAN 段 G2c-3a）
    let row = match gauge {
        Some(z) => z < GAUGE_NUM_MIN,
        None => h < 90.,
    };
    let size = match gauge {
        _ if row => (h * 0.62).clamp(14., 40.).round(),
        Some(z) => z.round(),
        None => (64f32).min((h - 40.) * 0.62).min((w - 8.) / (js_len(&num) as f32 * 0.62 + 1.).max(2.)).max(14.).round(),
    };
    Some(Target {
        look: if row { "row".into() } else { look.into() },
        goal: f.text(t),
        num,
        unit: unit(panel, m0),
        rate: format!("{}%", ((rate * 1000. + 0.5).floor()) / 10.),
        ok: rate >= 1.,
        fill: rate.clamp(0., 1.),
        color: look::series_colors(panel)[0],
        size,
        ncolor: f.color(v).or_else(|| look::hex_of(&fm["ncolor"])),
    })
}

/// 数字の形で見せる順（今の画面の kpiOrder）: データどうしの計算（不良率など）があれば計算を先（大きい数）、元の数は後
/// → (値の番号, 値, 計算に使った期間)。計算がそろう期間だけの計なら、並べる元の数もその計に使った数にする。
fn kpi_order(d: &Value) -> (Vec<usize>, Vec<Value>, String) {
    let all = arr(&d["measures"]);
    let v = cell(d, &[], &[]).map(|v| v.to_vec());
    let is_calc = |i: &usize| s(&all[*i], "role") == "calc";
    let ord: Vec<usize> = (0..all.len()).filter(is_calc).chain((0..all.len()).filter(|i| !is_calc(i))).collect();
    let used = all
        .iter()
        .filter(|m| s(m, "role") == "calc")
        .filter_map(|m| m["calc"].as_u64())
        .map(|i| &d["link"]["calcs"][i as usize])
        .find(|u| !s(u, "span").is_empty());
    let vals = v.map(|v| {
        ord.iter()
            .map(|&i| {
                let own = v.get(i).cloned().unwrap_or(Value::Null);
                let term =
                    all[i]["side"].as_u64().filter(|_| !is_calc(&i)).and_then(|k| lotscope_core::layout_clean::SIDE_MARKS.get(k as usize));
                used.zip(term).map(|(u, k)| &u["terms"][*k]).filter(|t| !t.is_null()).cloned().unwrap_or(own)
            })
            .collect()
    });
    (ord, vals.unwrap_or_default(), used.map(|u| super::link::span_text(u).span).unwrap_or_default())
}

pub fn kpi(panel: &Value, d: &Value, meta: String, w: f32, h: f32, measure: super::screen::Measure) -> Kpi {
    let (at, vals, span) = kpi_order(d);
    let ms: Vec<Value> = at.iter().map(|&i| d["measures"][i].clone()).collect();
    let meta = [span, meta].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join("　");
    let main = num_of(vals.first());
    let m0 = ms.first().unwrap_or(&Value::Null);
    let fm0 = fmt::Fm { suffix: None, ..meas_fmt(&panel["fmt"], m0) }; // 単位の字は下の小さな字で 1 回だけ
    let text = main.map(|v| fm0.text(v)).unwrap_or_else(|| "–".into());
    let unit = unit(panel, m0);
    let fm = &panel["fmt"];
    let row = s(fm, "kmeta") == "row";
    let room = if row { h } else { h - if meta.is_empty() { 0. } else { 22. } };
    let wide = if row { w * 0.55 } else { w - 8. };
    let z = kpilay::size_rate(fm);
    let rate = if row {
        0.92
    } else if room < 100. {
        0.9
    } else if vals.len() > 1 {
        0.42
    } else {
        0.56
    };
    let by_len = wide / (js_len(&text) as f32 * 0.62 + js_len(&unit) as f32 * 0.36 + 0.2).max(2.);
    let size = (88f32 * z).min(room * rate * z).min(by_len).max(14.).round();
    let target = main.and_then(|v| target(panel, m0, v, w, h));
    // 目標に対する進みの数は明細を開けない（今の画面の kpiTarget の数は data-dr を持たない）
    // 字の色は書式コードの色が先・次に書式の字の色（今の画面は強調の枠で書式の字の色が効かない〈.is-emph .dp-num の方が強い〉。
    // GPUI は選んだ色を効かせる。GPUI_PLAN 段 G2c-3b）
    let color = main.and_then(|v| fm0.color(v)).or_else(|| look::hex_of(&fm["ncolor"]));
    let ncolor = look::hex_of(&fm["ncolor"]);
    // 2 つ以上の値を並べる形（3 つまで。値ごとの単位〈suffix〉は外し、単位は数の後ろの小さな字で）
    let pair = (matches!(s(fm, "kpair"), "side" | "stack") && vals.len() > 1).then(|| kpilay::KPair {
        side: s(fm, "kpair") == "side",
        items: vals
            .iter()
            .take(3)
            .enumerate()
            .map(|(i, v)| {
                let m = ms.get(i).unwrap_or(&Value::Null);
                let f = fmt::Fm { suffix: None, ..meas_fmt(fm, m) };
                let n = num_of(Some(v));
                kpilay::KItem {
                    name: super::compose::meas_head(m),
                    text: n.map(|v| f.text(v)).unwrap_or_else(|| "–".into()),
                    unit: self::unit(panel, m),
                    color: n.and_then(|v| f.color(v)).or(ncolor),
                    dr: n.is_some(),
                }
            })
            .collect(),
    });
    // 添えの値（主と添え: 2〜4 つ目を主の数の下に。高さに数と 40px の空きがあるときだけ）
    let subs = if pair.is_none() && room > size + 40. {
        vals.iter()
            .enumerate()
            .skip(1)
            .take(3)
            .map(|(i, v)| {
                let m = ms.get(i).unwrap_or(&Value::Null);
                let f = meas_fmt(fm, m);
                let n = num_of(Some(v));
                kpilay::KSub {
                    name: super::compose::meas_head(m),
                    text: n.map(|v| f.text(v)).unwrap_or_else(|| "–".into()),
                    color: n.and_then(|v| f.color(v)),
                }
            })
            .collect()
    } else {
        Vec::new()
    };
    let size = pair.as_ref().map_or(size, |p| kpilay::pair_size(p, fm, !meta.is_empty(), row, w, h));
    let mut k = Kpi {
        text,
        unit,
        meta,
        emph: dash::is_emph(panel),
        row,
        size,
        dr: main.is_some() && target.is_none(),
        at,
        target,
        color,
        align: s(fm, "align").into(),
        valign: s(fm, "valign").into(),
        bold: s(fm, "bold") != "off",
        top: s(fm, "kmeta") == "top",
        subs,
        pair,
        fit: kpilay::Fit::at(size),
    };
    k.fit = kpilay::fit(&k, fm, w, h, measure);
    k
}

/// 系列の色の並び（データの種類の色から。今の画面の C.COLORS）。
pub const COLORS: [u32; 12] =
    [0xb5822a, 0x2f7d78, 0x4a62b0, 0xc9564a, 0x7658ae, 0x5c8a2a, 0x1f6aa8, 0x8a5f18, 0x5a6f77, 0xd35d8e, 0x0d8191, 0xa5372c];

// ---- 横棒（bar） ----

/// 横棒 1 本（行 × 系列。系列は列の葉ごと。列の段が無ければ 1 つ）。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct BarCell {
    pub v: f64,
    pub text: String,
    /// 棒の右の札で、値の前に付ける系列の名（「L-1 」。付けない図は空）
    pub tag: String,
    pub color: u32,
    /// 列の葉の鍵（明細の印 {r: 行の鍵, c, m: 値の番号}）と、棒の題（「保留: 216」「CR1 / 厚: 12」。右クリックの明細の名前）
    pub c: Vec<String>,
    pub title: String,
    /// 値の札を出してよいか（書式・系列の数値・答えの無い計算）
    pub label: bool,
    /// 置き場（place_bars が入れる）: 棒の左・上・幅・高さと、値の札（端の x・字の下の線の y・棒の中か）
    pub rect: (f32, f32, f32, f32),
    pub at: Option<(f32, f32, bool)>,
}

impl BarCell {
    /// 棒の右の札の字と、その幅の見積もり
    pub fn side(&self) -> (String, f32) {
        (format!("{}{}", self.tag, self.text), name_w(&self.tag) + js_len(&self.text) as f32 * 6.4)
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct BarRow {
    pub name: String,
    pub key: Vec<String>,
    pub cells: Vec<BarCell>,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
pub struct Bars {
    pub rows: Vec<BarRow>,
    /// 目盛りの最大と最小（棒の長さの元。書式の縦軸の範囲）・0 の割合（負の値があれば 0 の線を引く）
    pub max: f64,
    pub lo: f64,
    pub zero: f32,
    pub signed: bool,
    /// 値の番号（明細の印の m）
    pub m: usize,
    /// 値の札を太字の札（pv-vl）にするか（数値ラベルが上）・入れば棒の中に書くか（棒の中）
    pub strong: bool,
    pub inside: bool,
    /// 基準線（縦の破線。at は棒の欄の横の割合）・軸と値の札の字の大きさ
    pub refs: Vec<RefLine>,
    pub fs: f32,
    /// 凡例（列の段か値が 2 つ以上のとき）と、図の下に置くか
    pub legend: Vec<super::trend::Leg>,
    pub legend_below: bool,
    /// 下の知らせ（入りきらないとき「大きい順に 24 / 30 を描いています」）
    pub note: String,
    /// 当たる行が無い
    pub empty: bool,
}

/// 入る行の数（fitCount の横の形: 1 行 17px。k … 1 行に並べる系列の数。2 つからは棒が 6px〈棒ごとに名を書く NAMED からは、数字の高さが入る 9px〉より細くならない数にする）。
pub fn bar_fit(h: f32, k: usize) -> usize {
    rows_in(h, k, None)
}

fn rows_in(h: f32, k: usize, own: Option<f32>) -> usize {
    (((h - 28.) / bar_row(k, own)).floor() as i64).max(if k > 1 { 1 } else { 2 }) as usize
}

/// 一覧の集計表の図の、棒 1 本の高さ（図は縦に送れるので、入る数に合わせて細くしない）: 字を書かなければ細く、数値ラベルを付ければ、
/// どの棒にも数が入る高さ（細いと、半分の棒にしか数が出なかった）。ダッシュボードは None。
fn bar_high(panel: &Value) -> Option<f32> {
    super::slice::truthy(&panel["list"]).then(|| if label_mode(panel).0 { 12. } else { 5. })
}

/// 横棒 1 行の、少なくとも要る高さ。
fn bar_row(k: usize, own: Option<f32>) -> f32 {
    if k > 1 {
        (k as f32 * own.unwrap_or(if k < NAMED { 6. } else { 9. }) / group_fill(2, k)).max(17.)
    } else {
        17.
    }
}

/// 横棒の全部の行（MAX_ROWS まで）を描くのに要る高さ（凡例の段も入れて。縦に送れる図の中身の高さ）。
pub fn bars_need(panel: &Value, d: &Value) -> f32 {
    use super::{column, series, trend};
    let k = series::col_leaves(d).len().max(1);
    let n = series::row_leaves(d).len().min(column::MAX_ROWS);
    // 端数で 1 行落ちないように 1 足す
    29. + bar_row(k, bar_high(panel)) * n as f32 + if k > 1 { trend::LEGEND_H } else { 0. }
}

/// 数値ラベルを付けるか（書式の labels が無ければ組みの body.labels。既定は付ける）。
pub(super) fn labels_on(panel: &Value) -> bool {
    match panel["fmt"]["labels"].as_str() {
        Some(l) => l != "none",
        None => panel["body"]["labels"].as_bool() != Some(false),
    }
}

/// 数値ラベルの置き方（今の画面の LBL: 書式の labels〈none・top・inside・both〉、空なら組みの「数値ラベル」で top か none）→ (上・棒の中)。
pub fn label_mode(panel: &Value) -> (bool, bool) {
    let lb = match s(&panel["fmt"], "labels") {
        "" if panel["body"]["labels"].as_bool() != Some(false) => "top",
        "" => "none",
        l => l,
    };
    (matches!(lb, "top" | "both"), matches!(lb, "inside" | "both"))
}

/// 基準線（書式の refs）の 1 本: 値・置き場（横棒は描く所の横の割合 0〜1、時の縦棒は縦の位置）・色・右の端の字（「名前 値」）。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct RefLine {
    pub v: f64,
    pub at: f32,
    pub color: u32,
    pub text: String,
    /// 指を置いたときの説明（「目標 20」。名前が無ければ「基準 20」）
    pub tip: String,
    /// 字の幅（太字。描く所が測って入れる。白い縁の代わりの板の幅）
    pub tw: f32,
    /// 線を引く所（時の縦棒は横の区間・横棒は縦の区間。値の札の所で切る: ref_gaps。空なら端から端まで）
    pub segs: Vec<(f32, f32)>,
    /// 名前の字の左の端と下の線（時の縦棒: 描く所の右の外。近い線どうしは 13px 離す: ref_names）
    pub tx: f32,
    pub ty: f32,
}

/// 基準線の字の幅の見積もり（refW: 漢字・かなは字の大きさ、ほかは 0.62 倍の太字・前後 4px。名前の欄の幅を決めるだけに使う。描く幅は測る）。
pub fn ref_w(text: &str, fs: f32) -> f32 {
    text.chars().map(|c| if c as u32 >= 0x2e80 { fs } else { fs * 0.62 }).sum::<f32>() + 4.
}

/// 時の縦棒の右の空き（refPad: 基準線の名前は描く所の右の外に置く。右の目盛りがあれば目盛りの字の外）。
/// 戻りは (右の空き, 名前の字の左の端の描く所の右の端からの離れ)。名前が入らなければ空きを足す（前は名前を描く所の中に置き、
/// 右の端の棒の値の札や棒に重なった: G2c-3c-2 の採点）。
pub fn ref_pad(fm: &Value, base: f32, right: bool, fs: f32) -> (f32, f32) {
    let nf = panel_fmt(fm);
    let off = if right { 58. } else { 4. };
    let wmax = arr(&fm["refs"]).iter().map(|r| ref_w(&ref_text(fm, r, &nf), fs)).fold(0., f32::max);
    let pr = if wmax > 0. { base.max(off + wmax + 2.) } else { base };
    (pr, off)
}

/// 区間 lo〜hi から、cuts（値の札の所: 前後 2px 広げる）を抜いた区間（refGaps）。
pub fn ref_gaps(lo: f32, hi: f32, cuts: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let mut cs: Vec<(f32, f32)> = cuts.iter().map(|c| (c.0 - 2., c.1 + 2.)).filter(|c| c.1 > lo && c.0 < hi).collect();
    cs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out = Vec::new();
    let mut at = lo;
    for (a, b) in cs {
        if a > at {
            out.push((at, a));
        }
        at = at.max(b);
    }
    if at < hi {
        out.push((at, hi));
    }
    out
}

/// 時の縦棒の基準線の名前の下の線（refNames）: 線の高さ + 4 を、上の線から順に、前の名前より 13px 以上下に（近い線の名前が重ならない）。
pub fn ref_names(refs: &mut [RefLine], tx: f32) {
    let mut ord: Vec<usize> = (0..refs.len()).collect();
    ord.sort_by(|a, b| refs[*a].at.total_cmp(&refs[*b].at));
    let mut prev = f32::NEG_INFINITY;
    for i in ord {
        let ty = (refs[i].at + 4.).max(prev + 13.);
        refs[i].tx = tx;
        refs[i].ty = ty;
        prev = ty;
    }
}

/// 時の縦棒の基準線の線を、値の札（枠: 左・右・上・下）を横切る所で切る（refGaps。札の上下 1px の中を通る線だけ）。
pub(super) fn ref_cut(refs: &mut [RefLine], boxes: &[(f32, f32, f32, f32)], x0: f32, x1: f32) {
    for r in refs.iter_mut() {
        let cuts: Vec<(f32, f32)> = boxes.iter().filter(|b| b.2 - 1. <= r.at && r.at <= b.3 + 1.).map(|b| (b.0, b.1)).collect();
        r.segs = ref_gaps(x0, x1, &cuts);
    }
}

/// 警告の赤（基準線の既定の色。lotlist-pivot-charts.js の ALERT）
pub(super) const REF_ALERT: u32 = 0xc9564a;
/// 軸と値の札の字の大きさ（.pv-ax・.pv-vl 11px。書式の字の大きさ「大」は 13px: AXPX と .dp-chart.fs-l）
pub const AX_FS: f32 = 11.;
const AX_FS_L: f32 = 13.;

/// 書式の字の大きさ（size）→ 軸と値の札の字の大きさ。
pub fn axis_fs(panel: &Value) -> f32 {
    if s(&panel["fmt"], "size") == "l" {
        AX_FS_L
    } else {
        AX_FS
    }
}

/// 値の最大に基準線も入れる（refTop: 目標の線が上の端に貼り付き、目標が目盛りの上の数に見えた）。
pub(super) fn ref_top(fm: &Value, v: f64) -> f64 {
    arr(&fm["refs"]).iter().filter_map(|r| r["value"].as_f64()).fold(v, f64::max)
}

/// 縦軸（横棒は横の目盛り）の上の端（topOf: 書式の ymax か、基準線も入るきりの良い最大）と下の端（lowOf: ymin が上の端より小さければ ymin、ほかは 0）。
pub fn value_range(fm: &Value, v: f64) -> (f64, f64) {
    // 0 以下の最大は、0 より大きい値を描けないので見ない（0 で割って、図が消えた）
    let top = fm["ymax"].as_f64().filter(|t| *t > 0. || v <= 0.).unwrap_or_else(|| nice_max(ref_top(fm, v)));
    let lo = fm["ymin"].as_f64().filter(|m| *m < top).unwrap_or(0.);
    (lo, top)
}

/// きりの良い上の端の間に足す上の端（10 の何乗かを掛ける）と、目盛りを等分する数（刻みは 0.5・0.5・1）。
pub(super) const TIGHT: [(f64, f64); 3] = [(1.5, 3.), (2.5, 5.), (3., 3.)];

/// value_range の、上が大きく空かない形: きりの良い上の端（1・2・4・6・8・10 の刻み）の間の 1.5・2.5・3 も使う（最大 206 で 400 → 250）。
/// 書式や並べた図で決めた範囲はそのまま。whole … 値がどれも整数。
pub(super) fn tight_range(fm: &Value, v: f64, whole: bool) -> (f64, f64) {
    let (lo, top) = value_range(fm, v);
    let v = ref_top(fm, v);
    if !fm["ymax"].is_null() || v <= 0. {
        return (lo, top);
    }
    let e = 10f64.powf(v.log10().floor());
    let even = |(m, n): (f64, f64)| m * e >= 3. && (m * e / n).fract() == 0. && (whole || m * e >= 25.);
    let near = TIGHT.into_iter().filter(|x| even(*x)).map(|x| x.0 * e).find(|t| *t >= v && *t < top);
    (lo, near.unwrap_or(top))
}

/// 値の並びの（下の端・上の端）。どちらも 0 を含む。
pub(super) fn extent(v: impl Iterator<Item = f64>) -> (f64, f64) {
    v.fold((0., 0.), |(a, b): (f64, f64), x| (a.min(x), b.max(x)))
}

/// 書式で縦軸の範囲（最小か最大）を決めているか。
pub(super) fn fixed_range(fm: &Value) -> bool {
    !fm["ymin"].is_null() || !fm["ymax"].is_null()
}

/// 負の値がある図の目盛り（今の画面の signedScale）: 刻み 4 つのうち下に k 個を割り当て、どの軸も 0 を同じ高さにそろえる。
/// 余りがいちばん少ない k を選ぶ。負の値が無ければ None。ranges・戻り … 軸ごとの（下の端・上の端）。
pub(super) fn signed_scale(ranges: &[(f64, f64)]) -> Option<Vec<(f64, f64)>> {
    if !ranges.iter().any(|r| r.0 < 0.) {
        return None;
    }
    let nice = |v: f64| {
        if v <= 0. {
            return 1.;
        }
        let e = 10f64.powf(v.log10().floor());
        [1., 2., 2.5, 5., 10.].iter().map(|q| q * e).find(|x| *x >= v * (1. - 1e-9)).unwrap_or(10. * e)
    };
    let mut best: Option<(f64, Vec<(f64, f64)>)> = None;
    for k in 1..=4 {
        if k == 4 && ranges.iter().any(|r| r.1 > 0.) {
            break;
        }
        let (dn, up) = (f64::from(k), f64::from(4 - k));
        let steps: Vec<f64> = ranges.iter().map(|(lo, hi)| nice(f64::max(if k < 4 { hi / up } else { 0. }, -lo / dn))).collect();
        let waste = ranges.iter().zip(&steps).fold(1., |a, ((lo, hi), st)| a * if hi - lo > 0. { st * 4. / (hi - lo) } else { 1. });
        if best.as_ref().is_none_or(|b| waste < b.0 - 1e-9) {
            best = Some((waste, steps.iter().map(|st| (-st * dn, st * up)).collect()));
        }
    }
    best.map(|b| b.1)
}

/// 棒の図の目盛り（barChart）→（下の端・上の端・0 の高さの割合）。負の値があれば 0 の線から下（左）へ描けるように延ばす
/// （書式で範囲を決めていれば、そのまま）。
pub(super) fn bar_scale(fm: &Value, v: impl Iterator<Item = f64>) -> (f64, f64, f32) {
    let ex = extent(v);
    match signed_scale(&[ex]).filter(|_| !fixed_range(fm)) {
        Some(r) => (r[0].0, r[0].1, frac_of(0., r[0].0, r[0].1)),
        None => {
            let (lo, max) = value_range(fm, ex.1);
            (lo, max, 0.)
        }
    }
}

/// 値 → 描く所の割合（0〜1 に留める）。
pub fn frac_of(v: f64, lo: f64, top: f64) -> f32 {
    ((v - lo) / (top - lo)).clamp(0., 1.) as f32
}

/// 軸の範囲の外にある基準線の名の終わり
pub const OUT_OF: &str = "（枠の外）";

/// 基準線（refLines・refLinesX: 名前があれば「名前 値」、色が無ければ警告の赤）。at は値 → 置き場。
/// 基準線の字（名前があれば「名前 値」。書式で決めた範囲の外の線は端に描くので、そう言う）。
fn ref_text(fm: &Value, r: &Value, nf: &fmt::Fm) -> String {
    let (l, v) = (s(r, "label"), r["value"].as_f64().unwrap_or(0.));
    let out = fm["ymax"].as_f64().is_some_and(|m| v > m) || fm["ymin"].as_f64().is_some_and(|m| v < m);
    format!("{l}{}{}{}", if l.is_empty() { "" } else { " " }, nf.nf(v), if out { OUT_OF } else { "" })
}

/// 基準線の説明（今の画面の線の title）。
pub(super) fn ref_tip(r: &Value) -> String {
    let l = s(r, "label");
    format!("{} {}", if l.is_empty() { "基準" } else { l }, fmt::num(r["value"].as_f64().unwrap_or(0.)))
}

pub(super) fn ref_lines(fm: &Value, at: impl Fn(f64) -> f32) -> Vec<RefLine> {
    let nf = panel_fmt(fm);
    arr(&fm["refs"])
        .iter()
        .map(|r| {
            let v = r["value"].as_f64().unwrap_or(0.);
            RefLine {
                v,
                at: at(v),
                color: look::hex_of(&r["color"]).unwrap_or(REF_ALERT),
                text: ref_text(fm, r, &nf),
                tip: ref_tip(r),
                tw: 0.,
                segs: Vec::new(),
                tx: 0.,
                ty: 0.,
            }
        })
        .collect()
}

/// 横棒（今の画面の barChart の横の形）。h … 図の欄の高さ（凡例の段も含む）。
pub fn bars(panel: &Value, d: &Value, h: f32) -> Bars {
    use super::{column, series, trend};
    let (fm, ms) = (&panel["fmt"], arr(&d["measures"]));
    let nr = arr(&d["dims"]["rows"]).len();
    // 描く行（並べ替え・上位・入る数。日付の並びで切るときは新しい方）は縦棒と同じ決まり（trimRows）
    let split = !arr(&d["dims"]["cols"]).is_empty();
    let j = (panel["body"]["chartAt"].as_u64().unwrap_or(0) as usize).min(ms.len().max(1) - 1);
    let list = if ms.is_empty() { Vec::new() } else { column::bars_of(panel, d, j) };
    let (rows, note) = if nr > 0 { series::fit_rows(panel, d, rows_in(h, list.len(), bar_high(panel))) } else { Default::default() };
    if rows.is_empty() || ms.is_empty() {
        return Bars { max: 1., fs: AX_FS, empty: true, ..Bars::default() };
    }
    let rows = &rows[..rows.len().min(column::MAX_ROWS)];
    let vals = column::values_of(d, rows, &list, j);
    let (lo, max, zero) = bar_scale(fm, column::values_of(d, &column::span_rows(panel, d, rows), &list, j).into_iter().flatten().flatten());
    // 色: 書式で名前に決めた色 → 名前ごとの色（rowColor。系列が 1 つのとき）→ 系列の色
    let sfm = series::ser_fmt(fm, ms);
    let one = list.len() == 1;
    let row_c = if one { series::row_colors(panel, d).unwrap_or_default() } else { Vec::new() };
    let (strong, inside) = label_mode(panel);
    let lf = label_fmt(fm, &ms[j]);
    let calc = s(&ms[j], "role") == "calc";
    // 1 つの系列は目盛りの代わりに、数値ラベルを付けない形でも値を書く（書式の「なし」・系列の「出さない」は書かない）
    let on = |q: &column::Bar| s(&sfm["series"][q.name.as_str()], "label") != "off" && (strong || (one && s(fm, "labels") != "none"));
    // 一覧の集計表は凡例を出すので、棒の札は数だけ（名を付けると、隣の棒の数と重なった）
    let named = !super::slice::truthy(&panel["list"]) && strong && list.len() >= NAMED && list.iter().all(|q| name_w(&q.name) <= 90.);
    let xd = s(fm, "xdate");
    let out = rows
        .iter()
        .zip(&vals)
        .map(|(p, vs)| {
            let name = series::leaf_name(d, p, 0);
            let own = series::color_of(&sfm, &name).or_else(|| row_c.iter().find(|(n, _)| *n == name).map(|c| c.1));
            let cells = list
                .iter()
                .zip(vs)
                .map(|(q, v)| {
                    let who = if one { name.clone() } else { format!("{name} / {}", q.name) };
                    let n = v.unwrap_or(0.);
                    BarCell {
                        v: n,
                        text: lf.tag(n),
                        tag: if named { format!("{} ", q.name) } else { String::new() },
                        color: own.unwrap_or(q.color),
                        c: q.c.clone(),
                        title: format!("{who}: {}", fmt::num(n)),
                        // 答えの無い計算（どちらかのデータが無い月 など）は 0 と書かない
                        label: on(q) && !(calc && v.is_none()),
                        rect: Default::default(),
                        at: None,
                    }
                })
                .collect();
            BarRow { name: series::cat_name(d, p, xd), key: p.clone(), cells }
        })
        .collect();
    // どの棒の札にも名を書けるなら、凡例は同じことの繰り返しなので省き、その高さを棒に回す（今の画面の barsNamed）。棒が、隣の棒に
    // 掛からず札を置ける太さ（数字と英字は 9px・仮名と漢字は 14.5px: side_labels）のとき
    let wide = |t: &str| t.chars().any(|c| c > '\u{ff}');
    let all_named = named && !inside && list.iter().all(&on) && {
        let band = if arr(&fm["refs"]).is_empty() { 0. } else { REF_BAND };
        let (n, k) = (rows.len(), list.len());
        (h - 8. - band) / n as f32 * group_fill(n, k) / k as f32 >= if list.iter().any(|q| wide(&q.name)) { 14.5 } else { 9. }
    };
    let want_legend = s(fm, "legend") != "none" && !all_named && (split || ms.len() > 1) && h >= if split { 120. } else { 150. };
    let leg = |q: column::Bar| trend::Leg { name: q.name, color: q.color, mark: trend::LegMark::Bar, form: trend::DotForm::Round };
    Bars {
        rows: out,
        max,
        lo,
        zero,
        signed: lo < 0. && !fixed_range(fm),
        m: j,
        strong,
        inside,
        refs: ref_lines(fm, |v| frac_of(v, lo, max)),
        fs: axis_fs(panel),
        legend: if want_legend { list.into_iter().map(leg).collect() } else { Vec::new() },
        legend_below: s(fm, "legend") == "bottom",
        note,
        empty: false,
    }
}

/// 横棒の置き場（詰めた形）。longest は名前の字の幅の最大（11px）。
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct BarLayout {
    /// 名前の欄の幅（棒の左の端）・右の空き・上の空き
    pub pl: f32,
    pub pr: f32,
    pub pt: f32,
    /// 基準線の上の端（基準線があれば、その下に名前の帯 REF_BAND を空けて pt を下げる。無ければ pt と同じ）
    pub rt: f32,
    /// 1 行の高さ・棒の太さ・棒の欄の幅
    pub rh: f32,
    pub bh: f32,
    pub iw: f32,
}

/// 棒と値の札の置き場を決め、基準線の縦の線を札の所で切る（refLinesX の refGaps）。
/// 札は、数値ラベルが棒の中で字が入れば棒の右の端の内・ほかは棒の右（負の棒は 0 の線の右）。
/// 札の枠は 字数 × 6.4 + 4 の幅・下の線の 11px 上〜2px 下（今の画面と同じ見積もり）。
pub fn place_bars(b: &mut Bars, l: &BarLayout) {
    let z = l.pl + l.iw * b.zero;
    for (i, r) in b.rows.iter_mut().enumerate() {
        let top = l.pt + l.rh * i as f32 + (l.rh - l.bh * r.cells.len() as f32) / 2.;
        for (k, c) in r.cells.iter_mut().enumerate() {
            let end = l.pl + l.iw * frac_of(c.v, b.lo, b.max);
            let (x, w, y) = (end.min(z), (end - z).abs(), top + l.bh * k as f32);
            c.rect = (x, y, w, l.bh);
            let n = js_len(&c.text) as f32;
            c.at = if b.inside && c.v != 0. && w >= n * 6.2 + 8. && l.bh >= 11. {
                Some((x + w - 4., y + l.bh / 2. + 4., true))
            } else if c.label {
                Some((x + w + 6., y + l.bh / 2. + 4., false))
            } else {
                None
            };
        }
    }
    side_labels(b);
    let boxes: Vec<(f32, f32, f32, f32)> = b
        .rows
        .iter()
        .flat_map(|r| &r.cells)
        .filter_map(|c| c.at.filter(|a| !a.2).map(|(x, y, _)| (x, x + c.side().1 + 4., y - 11., y + 2.)))
        .collect();
    let bottom = l.pt + l.rh * b.rows.len() as f32;
    for r in &mut b.refs {
        let x = l.pl + l.iw * r.at;
        let cuts: Vec<(f32, f32)> = boxes.iter().filter(|o| o.0 - 1. <= x && x <= o.1 + 1.).map(|o| (o.2, o.3)).collect();
        r.segs = ref_gaps(l.rt, bottom, &cuts);
    }
}

/// 横棒の右の値の札を選ぶ（今の画面の sideLabels）: 1 つの系列は全部。列で分けた棒は大きい値から順に、先に置いた札・隣の棒に
/// 掛からない札だけを残す（数字の高さは 8px）。
fn side_labels(b: &mut Bars) {
    let ns = b.rows.first().map_or(0, |r| r.cells.len());
    if ns < 2 {
        return;
    }
    let mut cells: Vec<&mut BarCell> = b.rows.iter_mut().flat_map(|r| &mut r.cells).collect();
    let bodies: Vec<_> = cells.iter().map(|c| c.rect).collect();
    let mut order: Vec<usize> = (0..cells.len()).filter(|&i| cells[i].at.is_some_and(|a| !a.2)).collect();
    order.sort_by(|&p, &q| cells[q].v.abs().total_cmp(&cells[p].v.abs()).then(p.cmp(&q)));
    let mut placed: Vec<(f32, f32, f32, f32)> = Vec::new();
    for i in order {
        let Some((x, y, _)) = cells[i].at else { continue };
        let end = x + cells[i].side().1;
        // 字の高さ（数字と英字は 8・仮名と漢字は 11 と、下へ 2）
        let up = if cells[i].tag.chars().any(|c| c > '\u{ff}') { 11. } else { 8. };
        let low = y + (up - 8.) / 1.5;
        let hit = |b: (f32, f32, f32, f32), pad: f32| b.0 < end + pad && b.1 > x - pad && b.2 < low && b.3 > y - up;
        let on_bar = bodies.iter().enumerate().any(|(k, r)| k != i && r.2 > 0. && hit((r.0, r.0 + r.2, r.1, r.1 + r.3), 1.));
        if on_bar || placed.iter().any(|o| hit(*o, 2.)) {
            cells[i].at = None;
        } else {
            placed.push((x, end, y - up, low));
        }
    }
}

/// n … 行の数・k … 1 行に並べる系列の数。refs … 基準線があるか（あれば上に名前の帯を空け、名前が 1 行目の棒に掛からないようにする。
/// Web の barChart と同じ）。side … 名つきの札の幅の最大（0 なら付けない）。
pub fn bar_layout(w: f32, h: f32, n: usize, k: usize, longest: f32, refs: bool, side: f32) -> BarLayout {
    let pl = (longest + 16.).min(w * 0.4).max(44.).round();
    let (pr, rt) = (if side > 0. { 52f32.max(side + 12.) } else { 52. }, 4.);
    let band = if refs { REF_BAND } else { 0. };
    let rh = (h - 8. - band) / n.max(1) as f32;
    let fill = group_fill(n, k);
    let bh = (rh * 0.32).clamp(18., 30.).min(rh * fill / k.max(1) as f32).max(3.);
    BarLayout { pl, pr, pt: rt + band, rt, rh, bh, iw: w - pl - pr }
}

/// 値の札に系列の名を付ける系列の数（「L-1 4」）。これより多いと、どの棒がどの設備かを色だけで見分けることになる
pub(super) const NAMED: usize = 5;

/// 名の幅の見積もり（今の画面の nameW と同じ）
pub(super) fn name_w(t: &str) -> f32 {
    t.chars().map(|c| if c < '\u{100}' { 6.6 } else { 11.5 }).sum()
}

/// 横棒の、行の高さのうち棒の組が占める割合（残りが行の間）: 名の札を付ける 5 つからは詰めて棒を太くし、行が 1 つなら空けない。
fn group_fill(n: usize, k: usize) -> f32 {
    match (n, k) {
        (_, 0..2) => 0.75,
        (0..2, _) => 0.96,
        (_, NAMED..) => 0.94,
        _ => 0.86,
    }
}

/// 横棒で基準線の名前のために上に空ける帯の高さ（Web の REF_BAND と同じ）
pub const REF_BAND: f32 = 14.;

/// 図の下の知らせを、幅 w に入る段に分ける。「・」の後ろで折る（字の途中で折ると、「す」だけが次の段に落ちた）。分けると段が増える
/// なら、分けずに折り返す。→ 段と、段の数。
pub fn note_lines(t: &str, w: f32, width: &dyn Fn(&str) -> f32) -> (Vec<String>, usize) {
    let mut out: Vec<String> = Vec::new();
    for part in t.split_inclusive('・') {
        match out.last_mut() {
            Some(l) if width(&format!("{l}{part}")) <= w => l.push_str(part),
            _ => out.push(part.to_string()),
        }
    }
    out.retain(|l| !l.is_empty());
    let plain = (width(t) / w).ceil() as usize;
    if out.len() > plain || out.iter().any(|l| width(l) > w) {
        out = vec![t.to_string()];
    }
    (out, plain)
}

#[cfg(test)]
mod tests {
    /// 字の幅の見積もり（数字・英字は 0.6em・ほかは 1em）。
    fn tm(t: &str, z: f32, _: bool) -> f32 {
        t.chars().map(|c| if c.is_ascii() { 0.6 } else { 1. }).sum::<f32>() * z
    }

    use super::*;
    use serde_json::json;

    /// 場面の仕掛区分の答え（q-wipClass）と同じ形。
    fn wip_class() -> Value {
        json!({"cells": [{"c": [], "r": [], "v": [1200]}, {"c": [], "r": ["$生産"], "v": [654]}, {"c": [], "r": ["$保留"], "v": [216]},
            {"c": [], "r": ["$出荷待ち"], "v": [108]}, {"c": [], "r": ["$再処理"], "v": [111]}, {"c": [], "r": ["$検査待ち"], "v": [111]}],
            "dims": {"cols": [], "rows": [{"column": "仕掛区分", "part": ""}]},
            "labels": [{"$保留": "保留", "$再処理": "再処理", "$出荷待ち": "出荷待ち", "$検査待ち": "検査待ち", "$生産": "生産"}],
            "measures": [{"agg": "lots"}], "orders": [["$保留", "$再処理", "$出荷待ち", "$検査待ち", "$生産"]]})
    }

    /// 並び（大きい順・同じ値は答えの並び）と名前ごとの色は、今の画面（node で確かめた catColors）と同じ。
    #[test]
    fn bars_match_the_web() {
        let p = json!({"sort": "desc", "source": "src:wip", "body": {"labels": true}});
        let b = bars(&p, &wip_class(), 436.);
        let got: Vec<(&str, &str, u32)> = b.rows.iter().map(|r| (r.name.as_str(), r.cells[0].text.as_str(), r.cells[0].color)).collect();
        assert_eq!(
            got,
            [
                ("生産", "654", 0x7658ae),
                ("保留", "216", 0x8a5f18),
                ("再処理", "111", 0x5c8a2a),
                ("検査待ち", "111", 0x8e4f76),
                ("出荷待ち", "108", 0x5a6f77)
            ]
        );
        assert_eq!((b.max, b.strong, b.note.as_str()), (800., true, ""));
        // 入りきらない（H 80 → 3 行）: 大きい順の頭から・下の知らせ
        let b = bars(&p, &wip_class(), 80.);
        assert_eq!((b.rows.len(), b.note.as_str()), (3, "大きい順に 3 / 5 行を描いています（広げると出ます）"));
        let l = bar_layout(678., 436., 5, 1, 44., false, 0.);
        assert_eq!((l.pl, l.iw, l.pt, l.rt), (60., 566., 4., 4.));
        assert!((l.rh - 85.6).abs() < 1e-3 && (l.bh - 27.392).abs() < 1e-3);
        // 基準線があれば上に名前の帯（14）: 行は帯の下から、線は帯の上から。行の下の端（pt + rh·n）は変わらない
        let r = bar_layout(678., 436., 5, 1, 44., true, 0.);
        assert_eq!((r.pt, r.rt), (18., 4.));
        assert!((r.rh - 82.8).abs() < 1e-3 && (r.pt + r.rh * 5. - (l.pt + l.rh * 5.)).abs() < 1e-3);
    }

    /// 行が 2 段: 段ごとの答えの並びの木の順（buildModel）に並べてから大きい順。同じ値は木の順のまま
    /// （セルの順に頼らない。答えのセルをわざと逆に並べても同じ）。
    #[test]
    fn bars_two_levels_keep_the_tree_order() {
        let cell = |a: &str, b: &str, v: i64| json!({"c": [], "r": [a, b], "v": [v]});
        let mut cells = vec![
            cell("$A", "$y", 5),
            cell("$A", "$x", 5),
            cell("$B", "$x", 9),
            cell("$B", "$y", 2),
            json!({"c": [], "r": ["$A"], "v": [10]}),
        ];
        let d = |cells: &Vec<Value>| {
            json!({"cells": cells, "dims": {"cols": [], "rows": [{"column": "a", "part": ""}, {"column": "b", "part": ""}]},
                "labels": [{"$A": "A", "$B": "B"}, {"$x": "x", "$y": "y"}], "measures": [{"agg": "lots"}],
                "orders": [["$A", "$B"], ["$x", "$y"]]})
        };
        let names = |p: &Value, cells: &Vec<Value>| bars(p, &d(cells), 436.).rows.iter().map(|r| r.name.clone()).collect::<Vec<_>>();
        let desc = json!({"sort": "desc"});
        for _ in 0..2 {
            assert_eq!(names(&desc, &cells), ["B / x", "A / x", "A / y", "B / y"]);
            assert_eq!(names(&json!({}), &cells), ["A / x", "A / y", "B / x", "B / y"]);
            cells.reverse();
        }
    }

    #[test]
    fn colors_and_scales() {
        assert_eq!(nice_max(654.), 800.);
        assert_eq!(nice_max(32.), 40.);
        assert_eq!(nice_max(0.), 1.);
        assert_eq!(nice_max(100.), 100.);
        // 同じ番号に当たる名前は次の色へ（同じ図に同じ色は出さない）
        let c = cat_colors(&["a".into(), "g".into()]);
        assert_ne!(c[0].1, c[1].1);
        assert_eq!(bar_fit(436., 1), 24);
        // 全部の行を描くのに要る高さは、入る行の数と同じ物差し
        for (n, k) in [(8, 7), (30, 1), (3, 2)] {
            let keys = |c: &str, n: usize| (0..n).map(|i| format!("{c}{i}")).collect::<Vec<_>>();
            let cells: Vec<Value> = keys("r", n)
                .iter()
                .flat_map(|r| keys("c", k).into_iter().map(move |c| json!({"r": [r], "c": if k > 1 { vec![c] } else { vec![] }, "v": [1]})))
                .collect();
            let cols = if k > 1 { json!([{"column": "y"}]) } else { json!([]) };
            let d = json!({"cells": cells, "dims": {"rows": [{"column": "x"}], "cols": cols}, "orders": [keys("r", n), keys("c", k)], "measures": [{"agg": "count"}]});
            let h = bars_need(&json!({"list": true}), &d);
            let slim = bars_need(&json!({"list": true, "body": {"labels": false}}), &d);
            assert!(slim <= h && (k < NAMED || slim < h * 0.8), "字の無い棒は細くてよい");
            let fit = |h: f32| rows_in(h, k, bar_high(&json!({"list": true})));
            assert!(fit(h) >= n && fit(h - super::super::trend::LEGEND_H - 20.) < n, "{n}×{k}: {h}");
        }
        assert_eq!(bar_fit(20., 1), 2);
        // 列で分けた棒は 6px（名を書く 5 つからは 9px）より細くしない（4 なら 1 行 28px・11 なら 105px）
        assert_eq!((bar_fit(340., 11), bar_fit(160., 11), bar_fit(340., 4), bar_fit(340., 2)), (2, 1, 11, 18));
    }

    /// 値の書式（measFmt・lf）: 字は今の画面の numText・lf を node で流した物。
    #[test]
    fn meas_fmt_matches_the_web() {
        let none = json!({});
        let dec1 = json!({"dec": 1});
        assert_eq!(meas_fmt(&none, &dec1).text(21.475), "21.5");
        assert_eq!(label_fmt(&none, &dec1).nf(21.475), "21.5");
        // 桁を決めていなければ short。パネルの書式の桁が先
        assert_eq!(label_fmt(&none, &json!({})).nf(21.475), "21.48");
        assert_eq!(meas_fmt(&json!({"digits": 2}), &dec1).text(21.475), "21.48");
        assert_eq!(label_fmt(&json!({"digits": 0}), &dec1).nf(21.475), "21");
        // 値ごとの単位の字: 後ろに付ける（値の札には付けない）
        let per = json!({"dec": 2, "utext": "本/直"});
        assert_eq!(meas_fmt(&none, &per).text(3.), "3.00本/直");
        assert_eq!(label_fmt(&none, &per).nf(3.), "3.00");
        assert_eq!(meas_fmt(&json!({"unit": "man"}), &json!({"utext": "t"})).text(123456.), "12.35万t");
        assert_eq!((visual_name("none"), visual_name("column"), visual_name("lotflow")), ("表だけ", "縦棒", "lotflow"));
    }

    #[test]
    fn kpi_text_unit_and_size() {
        let d = json!({"cells": [{"c": [], "r": [], "v": [1200]}], "measures": [{"agg": "lots"}]});
        let p = json!({"source": "src:wip", "fmt": {"kmeta": "row"}, "frame": "emph"});
        let k = kpi(&p, &d, "仕掛".into(), 535., 73., &tm);
        assert_eq!((k.text.as_str(), k.unit.as_str(), k.emph, k.row, k.size), ("1,200", "ロット", true, true, 67.));
        let p = json!({"source": "work", "fmt": {"kmeta": "row"}});
        let k = kpi(&p, &json!({"cells": [], "measures": [{"agg": "lots"}]}), String::new(), 535., 73., &tm);
        assert_eq!((k.text.as_str(), k.unit.as_str()), ("–", "本"));
        assert_eq!(unit(&json!({"fmt": {"utext": "台"}}), &json!({"agg": "lots"})), "台");
        assert_eq!(unit(&json!({}), &json!({"agg": "count"})), "件");
    }

    /// 書式コード（表示形式）を決めた数字: 字はコードで書き（千・万で割ってから）、字の色はコードの [青] など、
    /// コードに字（"本"）があれば自動の単位を出さない（今の画面の numText・numHtml・autoUnit）。目標の数も同じ色。
    #[test]
    fn kpi_uses_the_format_code() {
        let d = json!({"cells": [{"c": [], "r": [], "v": [1200]}], "measures": [{"agg": "lots"}]});
        let k = kpi(&json!({"source": "src:wip", "fmt": {"num": "[青]#,##0\"本\""}}), &d, String::new(), 535., 200., &tm);
        assert_eq!((k.text.as_str(), k.unit.as_str(), k.color), ("1,200本", "", Some(0x1f5fbf)));
        let k = kpi(&json!({"source": "src:wip", "fmt": {"num": "0.0", "unit": "k"}}), &d, String::new(), 535., 200., &tm);
        assert_eq!((k.text.as_str(), k.unit.as_str(), k.color), ("1.2", "ロット", None));
        let p = json!({"source": "src:wip", "fmt": {"num": "[赤]0", "kpi": "bar", "target": 1500}});
        let t = kpi(&p, &d, String::new(), 535., 200., &tm).target.unwrap();
        assert_eq!((t.num.as_str(), t.goal.as_str(), t.ncolor), ("1200", "1500", Some(0xc62828)));
    }

    /// 数字の形が棒・メーターで目標があるとき（今の画面の kpiTarget）: 中身が 90px 未満の棒と、弧の内に数が 16px で入らないメーターは 1 行・達成率の字と塗り・届いたか・
    /// 進みの数は明細を開けない。数の形や目標 0 は目標の形にしない。
    #[test]
    fn kpi_target_bar_row_and_gauge() {
        let d = json!({"cells": [{"c": [], "r": [], "v": [1200]}], "measures": [{"agg": "lots"}]});
        let p = |kpi: &str, t: f64| json!({"source": "src:wip", "fmt": {"kpi": kpi, "target": t}});
        let k = kpi(&p("bar", 1500.), &d, String::new(), 535., 200., &tm);
        let t = k.target.clone().unwrap();
        assert_eq!(
            (t.look.as_str(), t.num.as_str(), t.unit.as_str(), t.goal.as_str(), t.rate.as_str()),
            ("bar", "1,200", "ロット", "1,500", "80%")
        );
        assert_eq!((t.ok, t.fill, t.size, k.dr), (false, 0.8, 64., false));
        let t = kpi(&p("bar", 1500.), &d, String::new(), 535., 73., &tm).target.unwrap();
        assert_eq!((t.look.as_str(), t.size), ("row", 40.));
        let t = kpi(&p("gauge", 800.), &d, String::new(), 535., 200., &tm).target.unwrap();
        assert_eq!((t.look.as_str(), t.rate.as_str(), t.ok, t.fill, t.size), ("gauge", "150%", true, 1., 54.));
        // 横に広い数は弧の内側に入る大きさまで縮める（535×100: 半径 66・内側 58.7・単位は 11px より小さくしない → 33 でなく 19）
        assert_eq!(kpi(&p("gauge", 800.), &d, String::new(), 535., 100., &tm).target.unwrap().size, 19.);
        // 弧の内に数が 16px で入らない低いパネルは 1 行の形（「1,200ロット」は 535 幅で 90px が境）
        let t = kpi(&p("gauge", 800.), &d, String::new(), 535., 89., &tm).target.unwrap();
        assert_eq!((t.look.as_str(), t.size), ("row", 40.));
        assert_eq!(kpi(&p("gauge", 800.), &d, String::new(), 535., 57., &tm).target.unwrap().size, 35.);
        let t = kpi(&p("gauge", 800.), &d, String::new(), 535., 90., &tm).target.unwrap();
        assert_eq!((t.look.as_str(), t.size), ("gauge", 16.));
        for (look, goal) in [("", 1500.), ("bar", 0.)] {
            let k = kpi(&p(look, goal), &d, String::new(), 535., 200., &tm);
            assert!(k.target.is_none() && k.dr, "{look} {goal}");
        }
    }

    /// 横棒への書式（段 G2c-3c-1。今の画面の barChart の横棒）: 数値ラベルを棒の中・目盛りの最大・基準線（値・名前・色。
    /// 範囲の外の線は端に留める）・字の大きさ「大」・名前に決めた色。
    #[test]
    fn bars_follow_the_chart_format() {
        let fm = json!({"labels": "inside", "ymax": 1000, "size": "l", "colors": {"保留": "#123456"},
            "refs": [{"value": 300, "label": "上限", "color": "#2f7d78"}, {"value": 2000}]});
        let b = bars(&json!({"sort": "desc", "source": "src:wip", "body": {"labels": true}, "fmt": fm}), &wip_class(), 436.);
        assert_eq!((b.strong, b.inside, b.max, b.lo, b.fs), (false, true, 1000., 0., 13.));
        let refs: Vec<(f32, u32, &str)> = b.refs.iter().map(|r| (r.at, r.color, r.text.as_str())).collect();
        assert_eq!(refs, [(0.3, 0x2f7d78, "上限 300"), (1., 0xc9564a, "2,000（枠の外）")]);
        assert_eq!(b.rows[1].cells[0].color, 0x123456, "名前に決めた色が名前ごとの色より先");
        // 数値ラベルが両方: 上（太字）と棒の中。なし: どちらも付けない（横棒の値は 1 つの系列なので棒の右に出す）
        let lm = |l: &str| label_mode(&json!({"fmt": {"labels": l}, "body": {"labels": true}}));
        assert_eq!([lm("both"), lm("none"), lm("top"), lm("")], [(true, true), (false, false), (true, false), (true, false)]);
        assert_eq!(label_mode(&json!({"body": {"labels": false}})), (false, false));
        // 棒の右の値（段 G2c-3c-2）: 1 つの系列は目盛りの代わりに、数値ラベルを付けない形でも灰色で書く。
        // ただし書式で「なし」・系列の数値「出さない」なら書かない（前は書いていた）
        let d = wip_class();
        let ms = arr(&d["measures"]);
        let name = super::super::series::name(ms, &ms[0]);
        let vb = |fm: Value, labels: bool| {
            bars(&json!({"source": "src:wip", "body": {"labels": labels}, "fmt": fm}), &d, 436.).rows[0].cells[0].label
        };
        assert!(vb(json!({}), false), "自動で付けない形でも 1 系列は書く");
        assert!(!vb(json!({"labels": "none"}), true), "なし");
        assert!(!vb(json!({"series": {name.clone(): {"label": "off"}}}), true), "系列の数値を出さない");
        assert!(vb(json!({"series": {name: {"label": "top"}}}), false));
    }

    /// 基準線（段 G2c-3c-2。今の画面の refPad・refGaps・refNames）: 名前は描く所の右の外（入らなければ右を空ける。右の目盛りがあれば目盛りの字の外）・
    /// 近い線の名前は 13px 離す・線は値の札を横切る所で切る（前は名前を描く所の中に置き、右の端の棒の値の札や棒に重なり、線が値の字を横切った）。
    #[test]
    fn ref_names_sit_outside_and_lines_break_at_labels() {
        // 「目安 29」の見積もりの幅: 漢字 2 つ × 11 + 「 29」3 字 × 6.82 + 4 = 46.46
        assert!((ref_w("目安 29", 11.) - 46.46).abs() < 1e-3);
        let fm = json!({"refs": [{"value": 29, "label": "目安"}]});
        let (pr, off) = ref_pad(&fm, 40., false, 11.);
        assert!((pr - 52.46).abs() < 1e-3 && off == 4.);
        let (pr, off) = ref_pad(&fm, 56., true, 11.);
        assert!((pr - 106.46).abs() < 1e-3 && off == 58.);
        assert_eq!(ref_pad(&json!({}), 40., false, 11.), (40., 4.), "基準線が無ければ空きを足さない");
        assert_eq!(ref_gaps(0., 100., &[(10., 20.), (15., 30.), (50., 60.)]), [(0., 8.), (32., 48.), (62., 100.)]);
        assert_eq!(ref_gaps(0., 100., &[(-10., 120.)]), []);
        assert_eq!(ref_gaps(0., 100., &[(10., 40.), (15., 20.)]), [(0., 8.), (42., 100.)], "中に入る札で戻らない");
        let line =
            |at: f32| RefLine { v: 0., at, color: 0, text: String::new(), tip: String::new(), tw: 0., segs: Vec::new(), tx: 0., ty: 0. };
        let mut refs = vec![line(105.), line(100.), line(300.)];
        ref_names(&mut refs, 600.);
        assert_eq!(refs.iter().map(|r| (r.tx, r.ty)).collect::<Vec<_>>(), [(600., 117.), (600., 104.), (600., 304.)]);
        // 横棒（refLinesX）: 縦の線は棒の右の値の札（保留 216）の所で切る。札の無い所・値を書かない形では切らない
        let fm = json!({"ymax": 1000, "refs": [{"value": 500}]});
        let mut b = bars(&json!({"sort": "desc", "source": "src:wip", "body": {"labels": true}, "fmt": fm}), &wip_class(), 436.);
        let l = bar_layout(678., 436., b.rows.len(), 1, 44., true, 0.);
        let i = b.rows.iter().position(|r| r.cells[0].text == "216").unwrap();
        let mid = l.iw * 0.216 + 6. + (3. * 6.4 + 4.) / 2.;
        b.refs[0].at = mid / l.iw;
        let y = l.pt + l.rh * i as f32 + (l.rh - l.bh) / 2. + l.bh / 2. + 4.;
        let bottom = l.pt + l.rh * b.rows.len() as f32;
        place_bars(&mut b, &l);
        assert_eq!(b.refs[0].segs, [(l.rt, y - 13.), (y + 4., bottom)]);
        b.rows.iter_mut().for_each(|r| r.cells[0].label = false);
        place_bars(&mut b, &l);
        assert_eq!(b.refs[0].segs, [(l.rt, bottom)]);
    }

    /// 負の値がある図の目盛り（signedScale。答えは今の画面の関数を node で流した値）。
    #[test]
    fn signed_scale_matches_the_web() {
        assert_eq!(signed_scale(&[(-3., 10.)]), Some(vec![(-5., 15.)]));
        assert_eq!(signed_scale(&[(-7., 0.)]), Some(vec![(-8., 0.)]));
        assert_eq!(signed_scale(&[(0., 5.)]), None);
        assert_eq!(signed_scale(&[(-40., 120.), (-1.5, 2.)]), Some(vec![(-50., 150.), (-2., 6.)]), "左右とも 0 が同じ高さ");
        assert_eq!(signed_scale(&[(-9., 3.)]), Some(vec![(-10., 10.)]));
        assert_eq!(signed_scale(&[(-12., 2.)]), Some(vec![(-15., 5.)]));
    }

    /// 横棒の列ごとの内訳: 行ごとに列の葉の棒を並べ、値の札は棒の外（1 つの系列でないので、数値ラベルが上のときだけ）。凡例は高さ 150 から。
    #[test]
    fn bars_split_by_columns() {
        let c = |r: &str, c: &str, v: i64| json!({"r": [r], "c": [c], "v": [v]});
        let d = json!({"cells": [c("a", "x", 4), c("a", "y", 2), c("b", "y", 3), {"r": ["a"], "c": [], "v": [6]}, {"r": ["b"], "c": [], "v": [3]}],
            "dims": {"rows": [{"column": "p", "part": ""}], "cols": [{"column": "q", "part": ""}]}, "labels": [{}, {}],
            "measures": [{"agg": "lots"}], "orders": [["a", "b"], ["x", "y"]]});
        let mut b = bars(&json!({"visual": "bar", "source": "work"}), &d, 300.);
        assert_eq!(b.rows.iter().map(|r| r.cells.iter().map(|c| c.v).collect::<Vec<_>>()).collect::<Vec<_>>(), [[4., 2.], [0., 3.]]);
        assert_eq!(b.rows[0].cells[1].title, "a / y: 2");
        assert_eq!(b.legend.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["x", "y"]);
        let l = bar_layout(600., 280., 2, 2, 40., false, 0.);
        place_bars(&mut b, &l);
        let (p, q) = (b.rows[0].cells[0].rect, b.rows[0].cells[1].rect);
        assert!((p.1 + p.3 - q.1).abs() < 1e-3 && p.2 > q.2, "同じ行の棒は隙間なく上下に並ぶ: {p:?} {q:?}");
        assert!((p.1 + p.3 - (l.pt + l.rh / 2.)).abs() < 1e-3, "行の真ん中にそろう");
        assert_eq!(
            (bars(&json!({"visual": "bar"}), &d, 120.).legend.len(), bars(&json!({"visual": "bar"}), &d, 119.).legend.len()),
            (2, 0)
        );
        let off = bars(&json!({"visual": "bar", "body": {"labels": false}}), &d, 300.);
        assert!(off.rows.iter().flat_map(|r| &r.cells).all(|c| !c.label));
    }

    /// 横棒の負の値は 0 の線から左へ描き、札は線の右に置く。書式で範囲を決めていれば 0 の線は引かない。
    #[test]
    fn bars_go_left_below_zero() {
        let c = |r: &str, v: f64| json!({"r": [r], "c": [], "v": [v]});
        let d = json!({"cells": [c("a", 10.), c("b", -3.)], "dims": {"rows": [{"column": "p", "part": ""}], "cols": []}, "labels": [{}],
            "measures": [{"agg": "avg"}], "orders": [["a", "b"]]});
        let mut b = bars(&json!({"visual": "bar"}), &d, 300.);
        assert_eq!((b.lo, b.max, b.zero, b.signed), (-5., 15., 0.25, true));
        let l = bar_layout(600., 300., 2, 1, 40., false, 0.);
        place_bars(&mut b, &l);
        let (z, n) = (l.pl + l.iw * 0.25, &b.rows[1].cells[0]);
        assert!((n.rect.0 + n.rect.2 - z).abs() < 1e-3 && (b.rows[0].cells[0].rect.0 - z).abs() < 1e-3);
        assert!((n.at.unwrap().0 - (z + 6.)).abs() < 1e-3);
        assert!(!bars(&json!({"visual": "bar", "fmt": {"ymin": -4}}), &d, 300.).signed);
    }

    /// 列で分けた細い棒の札は、大きい棒から置き、隣の棒と先に置いた札に掛かる物は書かない（11 の設備の札が重なって読めなかった）。
    #[test]
    fn side_labels_do_not_overlap() {
        let c = |c: &str, v: i64| json!({"r": ["a"], "c": [c], "v": [v]});
        let d = json!({"cells": [c("1", 5), c("2", 2), c("3", 5), c("4", 5), c("5", 1)], "dims": {"rows": [{"column": "p", "part": ""}],
            "cols": [{"column": "q", "part": ""}]}, "labels": [{}, {}], "measures": [{"agg": "lots"}], "orders": [["a"], ["1", "2", "3", "4", "5"]]});
        let texts = |h: f32| {
            let mut b = bars(&json!({"visual": "bar"}), &d, 300.);
            place_bars(&mut b, &bar_layout(600., h, 1, 5, 40., false, 0.));
            b.rows[0].cells.iter().map(|c| if c.at.is_some() { c.text.clone() } else { String::new() }).collect::<Vec<_>>()
        };
        // 棒が 6.9px: 2 は長い棒に挟まれて書けない・隣り合う 5 と 5 は 1 つだけ・端の 1 は上の長い棒に掛かる
        assert_eq!(texts(48.), ["5", "", "5", "", ""]);
        assert_eq!(texts(108.), ["5", "2", "5", "5", "1"], "太ければ全部書く");
    }

    /// 列で 5 つ以上に分けた横棒の札には系列の名を付け（「A 5」）、右の空きを名の分だけ広げる。4 つまでは値だけ。
    #[test]
    fn many_bars_carry_their_names() {
        let make = |names: &[&str]| {
            let cells: Vec<Value> = names.iter().enumerate().map(|(i, c)| json!({"r": ["a"], "c": [c], "v": [i + 1]})).collect();
            json!({"cells": cells, "dims": {"rows": [{"column": "p", "part": ""}], "cols": [{"column": "q", "part": ""}]},
                "labels": [{}, {}], "measures": [{"agg": "lots"}], "orders": [["a"], names]})
        };
        let sides = |names: &[&str], fmt: &str| {
            let b = bars(&json!({"visual": "bar", "fmt": {"labels": fmt}}), &make(names), 300.);
            b.rows[0].cells.iter().map(|c| c.side().0).collect::<Vec<_>>()
        };
        assert_eq!(sides(&["A", "B", "C", "D", "E"], "top"), ["A 1", "B 2", "C 3", "D 4", "E 5"]);
        assert_eq!(sides(&["A", "B", "C", "D"], "top"), ["1", "2", "3", "4"]);
        assert_eq!(sides(&["A", "B", "C", "D", "とても長い名前の設備"], "top")[0], "1", "長い名は付けない");
        assert_eq!(bar_layout(600., 300., 1, 5, 40., false, 90.).pr, 102.);
        assert_eq!(bar_layout(600., 300., 1, 5, 40., false, 30.).pr, 52.);
        // 行が 1 つなら棒の組を行いっぱいに（11 本でも数字の高さ 8px が入る）
        assert!(bar_layout(600., 100., 1, 11, 40., false, 0.).bh > 8. && bar_layout(600., 190., 2, 11, 40., false, 0.).bh < 8.);
        // 仮名と漢字は字が高いので、数字なら入る間でも、隣の棒に掛かれば書かない
        let shown = |names: &[&str]| {
            let mut b = bars(&json!({"visual": "bar"}), &make(names), 300.);
            place_bars(&mut b, &bar_layout(600., 55., 1, 5, 40., false, 60.));
            b.rows[0].cells.iter().filter(|c| c.at.is_some()).count()
        };
        assert_eq!((shown(&["A", "B", "C", "D", "E"]), shown(&["厚", "薄", "中", "並", "上"])), (5, 1));
        // 仮名と漢字は字の下も 2px 下がる: 棒が 11.5px では、下の棒が長ければ書かない（字の下の端が棒に触れた）
        let mut b = bars(&json!({"visual": "bar"}), &make(&["厚", "薄", "中", "並", "上"]), 300.);
        place_bars(&mut b, &bar_layout(600., 67.9, 1, 5, 40., false, 60.));
        assert_eq!(b.rows[0].cells.iter().map(|c| c.at.is_some()).collect::<Vec<_>>(), [false, false, false, false, true]);
    }

    /// 一覧の集計表で数値ラベルを付けた横棒は、全部の行を描く高さなら、どの棒にも数が出る（半分の棒にしか出なかった）。
    #[test]
    fn list_bars_with_labels_show_every_number() {
        let keys = |c: &str, n: usize| (0..n).map(|i| format!("{c}{i}")).collect::<Vec<_>>();
        for k in [2, 4, 7, 11] {
            let cells: Vec<Value> = (0..8 * k)
                .map(|i| json!({"r": [format!("r{}", i / k)], "c": [format!("異物{}", i % k)], "v": [(i * 7) % 40 + 1]}))
                .collect();
            let d = json!({"cells": cells, "dims": {"rows": [{"column": "x"}], "cols": [{"column": "y"}]}, "measures": [{"agg": "count"}],
                "labels": [{}, {}], "orders": [keys("r", 8), keys("異物", k)]});
            let p = json!({"visual": "bar", "list": true, "body": {"labels": true}});
            let h = bars_need(&p, &d) - super::super::trend::LEGEND_H;
            let mut b = bars(&p, &d, h);
            let l = bar_layout(500., h, b.rows.len(), k, 40., false, 0.);
            place_bars(&mut b, &l);
            let all: Vec<&BarCell> = b.rows.iter().flat_map(|r| &r.cells).collect();
            assert!(all.len() == 8 * k && all.iter().all(|c| c.at.is_some() && c.tag.is_empty()) && !b.legend.is_empty(), "{k}");
        }
    }

    /// どの棒の札にも名を書ける横棒は凡例を省く。棒が細い・名の字が高い・札を出さない系列がある・棒の中に値を書く図では省かない。
    #[test]
    fn named_bars_need_no_legend() {
        let legend = |names: &[&str], h: f32, fmt: Value| {
            let cells: Vec<Value> = names.iter().map(|c| json!({"r": ["a"], "c": [c], "v": [1]})).collect();
            let d = json!({"cells": cells, "dims": {"rows": [{"column": "p", "part": ""}], "cols": [{"column": "q", "part": ""}]},
                "labels": [{}, {}], "measures": [{"agg": "lots"}], "orders": [["a"], names]});
            bars(&json!({"visual": "bar", "fmt": fmt}), &d, h).legend.len()
        };
        let abc = ["A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M"];
        assert_eq!((legend(&abc, 131., json!({})), legend(&abc, 129., json!({}))), (0, 13));
        assert_eq!(legend(&abc, 140., json!({"refs": [{"value": 1}]})), 13, "基準線の名前の帯の分だけ棒が細い");
        let kana = ["厚", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M"];
        assert_eq!((legend(&kana, 200., json!({})), legend(&kana, 206., json!({}))), (13, 0));
        assert_eq!(legend(&abc[..4], 300., json!({})), 4);
        // 凡例を省いた図では、どの棒にも札が置ける（名の無い棒が残らない）
        for names in [&abc[..5], &kana[..5]] {
            for rows in [1usize, 3] {
                let keys: Vec<String> = (0..rows).map(|r| format!("r{r}")).collect();
                let cells: Vec<Value> =
                    (0..rows * 5).map(|i| json!({"r": [keys[i / 5]], "c": [names[i % 5]], "v": [(i * 7) % 5 + 1]})).collect();
                let d = json!({"cells": cells, "dims": {"rows": [{"column": "p", "part": ""}], "cols": [{"column": "q", "part": ""}]},
                    "labels": [{}, {}], "measures": [{"agg": "lots"}], "orders": [keys, names]});
                for h in (125..330).step_by(3) {
                    let mut b = bars(&json!({"visual": "bar"}), &d, h as f32);
                    let l = bar_layout(500., h as f32, b.rows.len(), 5, 40., false, 60.);
                    place_bars(&mut b, &l);
                    let all = b.rows.iter().flat_map(|r| &r.cells).all(|c| c.at.is_some());
                    assert!(all || !b.legend.is_empty(), "{names:?} {rows} {h}");
                }
            }
        }
        assert_eq!(legend(&abc, 300., json!({"labels": "both"})), 13);
        assert_eq!(legend(&abc, 300., json!({"series": {"A": {"label": "off"}}})), 13);
    }

    /// 並びのまま切った横棒の長さは、描かなかった行も入れた最大に合わせる。並べ替えたときは描いた行で決める。
    #[test]
    fn cut_bars_keep_the_scale_of_all_rows() {
        let names: Vec<String> = (0..30).map(|i| format!("n{i:02}")).collect();
        let cells: Vec<Value> =
            names.iter().enumerate().map(|(i, n)| json!({"r": [n], "c": [], "v": [if i == 29 { 8 } else { 1 }]})).collect();
        let d = json!({"cells": cells, "dims": {"rows": [{"column": "p", "part": ""}], "cols": []}, "labels": [{}],
            "measures": [{"agg": "lots"}], "orders": [names]});
        let max = |sort: &str| bars(&json!({"visual": "bar", "sort": sort}), &d, 100.).max;
        assert_eq!((max(""), max("asc")), (8., 1.));
    }

    /// 図の下の知らせは「・」の後ろで折る（1 字だけ次の段に落ちない）。
    #[test]
    fn a_note_breaks_between_its_parts() {
        let w = |t: &str| t.chars().count() as f32;
        let own = |ls: &[&str], n: usize| (ls.iter().map(|x| x.to_string()).collect::<Vec<_>>(), n);
        assert_eq!(note_lines("あいうえお・かきくけこ・さしす", 12., &w), own(&["あいうえお・かきくけこ・", "さしす"], 2));
        assert_eq!(note_lines("あいうえお", 12., &w), own(&["あいうえお"], 1));
        // 分けると 3 段になるなら、2 段のまま折り返す
        assert_eq!(note_lines("あいうえお・かきくけこ・さしすせそ", 10., &w), own(&["あいうえお・かきくけこ・さしすせそ"], 2));
    }
}

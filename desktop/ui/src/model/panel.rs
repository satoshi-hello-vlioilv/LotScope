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

fn num_of(v: Option<&Value>) -> Option<f64> {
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

/// 値の札の書式（lf）: 値ごとの桁があればその桁（パネルの書式が桁・書式コードを決めていれば、そちら）。単位の字は付けない。
pub fn label_fmt(fm: &Value, m: &Value) -> fmt::Fm {
    match m["dec"].as_u64() {
        Some(_) => fmt::Fm { suffix: None, ..meas_fmt(fm, &serde_json::json!({"dec": m["dec"]})) },
        None => panel_fmt(fm),
    }
}

/// 種類の色（catColors）: 名前の並び（字の順に並べた物）→ 名前ごとの色。名前の字から決まる色で、同じ図に同じ色は出さない。
/// 色の並びは種類の色（CAT）か、パネルの色の組（書式の palette）。
pub fn cat_colors(names: &[String]) -> Vec<(String, u32)> {
    cat_colors_in(names, &col::CAT)
}

/// 種類の色を、色の並び list から選ぶ（catColors の list）。
pub fn cat_colors_in(names: &[String], list: &[u32]) -> Vec<(String, u32)> {
    let b = list.len() as u32;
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
                i = used.iter().position(|u| !u).unwrap_or((hash(n) % b) as usize);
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

pub fn kpi(panel: &Value, d: &Value, meta: String, w: f32, h: f32, measure: super::screen::Measure) -> Kpi {
    let vals = cell(d, &[], &[]).map(|v| v.to_vec()).unwrap_or_default();
    let main = num_of(vals.first());
    let m0 = &d["measures"][0];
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
    } else if arr(&d["measures"]).len() > 1 {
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
    let ms = arr(&d["measures"]);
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

// ---- 設備ごとに並べる（esplit の facets。今の画面の dashboard-panels.js の facets） ----

/// 系列の色の並び（データの種類の色から。今の画面の C.COLORS）。
pub const COLORS: [u32; 12] =
    [0xb5822a, 0x2f7d78, 0x4a62b0, 0xc9564a, 0x7658ae, 0x5c8a2a, 0x1f6aa8, 0x8a5f18, 0x5a6f77, 0xd35d8e, 0x0d8191, 0xa5372c];

/// 並べた小さな数字 1 つ（設備の名前・色の印・中身）。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Facet {
    pub name: String,
    pub color: u32,
    pub kpi: Kpi,
}

/// 並べる格子（列の数・1 つの幅と高さ・その中身の幅と高さ）と、入らない設備の知らせ。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Facets {
    pub cols: usize,
    pub cw: f32,
    pub ch: f32,
    pub iw: f32,
    pub ih: f32,
    pub items: Vec<Facet>,
    pub more: String,
}

/// 格子の形（今の画面の facets: 列の数は、小さな図がパネルの縦横の比に合う数〈数字は横長 2.2・ほかは 1.4〉。最小の大きさ
/// 〈数字 120×64・ほか 200×120〉に入らなければ、入るだけ並べる）→ (列の数・並べる数・1 つの幅・高さ)。
pub fn facet_grid(n: usize, w: f32, h: f32, kpi_like: bool) -> (usize, usize, f32, f32) {
    let (min_w, min_h) = if kpi_like { (120., 64.) } else { (200., 120.) };
    let ratio: f32 = if kpi_like { 2.2 } else { 1.4 };
    let fit = n.min(((w / (min_w + 8.)).floor().max(1.) * (h / (min_h + 8.)).floor().max(1.)) as usize);
    let mut best: Option<(usize, f32, f32, f32)> = None;
    for cols in 1..=n {
        let rows = n.div_ceil(cols);
        let cw = (w - (cols - 1) as f32 * 8.) / cols as f32;
        let ch = (h - (rows - 1) as f32 * 8.) / rows as f32;
        let score = if cw >= min_w && ch >= min_h { 1e6 } else { 0. } - ((cw / ch) / ratio).ln().abs();
        if best.is_none_or(|b| score > b.3) {
            best = Some((cols, cw, ch, score));
        }
    }
    let Some((bc, bw, bh, _)) = best else { return (1, 0, w, h) };
    let all = bw >= min_w && bh >= min_h;
    let shown = if all { n } else { fit };
    let cols = if all { bc } else { ((w / (min_w + 8.)).floor() as usize).max(1) };
    let rows = shown.div_ceil(cols).max(1);
    (cols, shown, (w - (cols - 1) as f32 * 8.) / cols as f32, (h - (rows - 1) as f32 * 8.) / rows as f32)
}

/// 設備ごとの答え（d.facets: [{name, answer}]）を並べる（数字の形。色は名前ごとの書式の色か、系列の色の 2 つ目から順に）。
pub fn facets(panel: &Value, d: &Value, w: f32, h: f32, measure: super::screen::Measure) -> Facets {
    let fs = arr(&d["facets"]);
    let (w, h) = (w.floor().max(60.), h.floor().max(40.));
    let (cols, shown, cw, ch) = facet_grid(fs.len(), w, h, true);
    let pal = look::series_colors(panel);
    // 1 つの中身は枠の内（幅 −2）・題の段の下（高さ −22）。今の画面の render と同じく px に切り捨て・最小 60×40
    let (iw, ih) = ((cw - 2.).floor().max(60.), (ch - 22.).floor().max(40.));
    let own = |name: &str| panel["fmt"]["colors"][name].as_str().and_then(|c| u32::from_str_radix(c.trim_start_matches('#'), 16).ok());
    let items = fs
        .iter()
        .take(shown)
        .enumerate()
        .map(|(i, f)| {
            let name = s(f, "name").to_string();
            let color = own(&name).unwrap_or(pal[(i + 1) % pal.len()]);
            // 大きさの見積もりは中身（iw・ih）で、収めるのは描いた箱（枠 1・余白 6 と 2・4・題 18 を除く。kpi は幅から 8 を引いて見るので足す）で
            let mut k = kpi(panel, &f["answer"], String::new(), iw, ih, measure);
            k.fit = kpilay::fit(&k, &panel["fmt"], cw - 2. - 12. + 8., ch - 2. - 6. - 18., measure);
            Facet { kpi: k, name, color }
        })
        .collect();
    let more = if fs.len() > shown {
        format!("ほか {} 設備（パネルを大きくすると出ます）", fs.len() - shown)
    } else {
        String::new()
    };
    Facets { cols, cw, ch, iw, ih, items, more }
}

// ---- 横棒（bar） ----

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct BarRow {
    pub name: String,
    pub v: f64,
    pub text: String,
    pub color: u32,
    /// 行の鍵の並び（明細の印 {r: key, c: [], m: 0}）と、棒の題（「保留: 216」。右クリックの明細の名前）
    pub key: Vec<String>,
    pub title: String,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Bars {
    pub rows: Vec<BarRow>,
    /// 目盛りの最大と最小（棒の長さの元。書式の縦軸の範囲）
    pub max: f64,
    pub lo: f64,
    /// 値の札を太字の札（pv-vl）にするか（数値ラベルが上）・入れば棒の中に書くか（棒の中）
    pub strong: bool,
    pub inside: bool,
    /// 基準線（縦の破線。at は棒の欄の横の割合）・軸と値の札の字の大きさ
    pub refs: Vec<RefLine>,
    pub fs: f32,
    /// 下の知らせ（入りきらないとき「大きい順に 24 / 30 を描いています」）
    pub note: String,
    /// 当たる行が無い
    pub empty: bool,
}

/// 入る行の数（fitCount の横の形: 1 行 17px）。
pub fn bar_fit(h: f32) -> usize {
    (((h - 28.) / 17.).floor() as i64).max(2) as usize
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
    /// 字の幅（太字。描く所が測って入れる。白い縁の代わりの板の幅）
    pub tw: f32,
}

/// 警告の赤（基準線の既定の色。lotlist-pivot-charts.js の ALERT）
const REF_ALERT: u32 = 0xc9564a;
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

/// 縦軸（横棒は横の目盛り）の上の端（topOf: 書式の ymax か、きりの良い最大）と下の端（lowOf: ymin が上の端より小さければ ymin、ほかは 0）。
pub fn value_range(fm: &Value, v: f64) -> (f64, f64) {
    let top = fm["ymax"].as_f64().unwrap_or_else(|| nice_max(v));
    let lo = fm["ymin"].as_f64().filter(|m| *m < top).unwrap_or(0.);
    (lo, top)
}

/// 値 → 描く所の割合（0〜1 に留める）。
pub fn frac_of(v: f64, lo: f64, top: f64) -> f32 {
    ((v - lo) / (top - lo)).clamp(0., 1.) as f32
}

/// 基準線（refLines・refLinesX: 名前があれば「名前 値」、色が無ければ警告の赤）。at は値 → 置き場。
fn ref_lines(fm: &Value, at: impl Fn(f64) -> f32) -> Vec<RefLine> {
    let nf = panel_fmt(fm);
    arr(&fm["refs"])
        .iter()
        .map(|r| {
            let v = r["value"].as_f64().unwrap_or(0.);
            let l = s(r, "label");
            RefLine {
                v,
                at: at(v),
                color: look::hex_of(&r["color"]).unwrap_or(REF_ALERT),
                text: format!("{l}{}{}", if l.is_empty() { "" } else { " " }, nf.nf(v)),
                tw: 0.,
            }
        })
        .collect()
}

pub fn bars(panel: &Value, d: &Value, h: f32) -> Bars {
    let rows_dim = arr(&d["dims"]["rows"]);
    let nr = rows_dim.len();
    let nc = arr(&d["dims"]["cols"]).len();
    // 葉（行の段の数がそろったセル。列は全体）を、段ごとの答えの並び（orders[i]）の順に（buildModel の木の順。
    // 前は段をつないだ鍵を orders[0] から探し、行が 2 段だと見つからずセルの順のままだった。大きい順の同点の並びが Web と違った）
    let mut leaves: Vec<(String, f64)> = arr(&d["cells"])
        .iter()
        .filter(|x| nr > 0 && arr(&x["r"]).len() == nr && arr(&x["c"]).is_empty())
        .map(|x| {
            let k = arr(&x["r"]).iter().filter_map(Value::as_str).collect::<Vec<_>>();
            (k.join("\u{1f}"), num_of(arr(&x["v"]).first()).unwrap_or(0.))
        })
        .collect();
    let rank = |k: &str| {
        k.split('\u{1f}')
            .enumerate()
            .map(|(i, p)| arr(&d["orders"][i]).iter().position(|o| o.as_str() == Some(p)).unwrap_or(usize::MAX))
            .collect::<Vec<_>>()
    };
    leaves.sort_by_cached_key(|(k, _)| rank(k));
    if leaves.is_empty() {
        return Bars {
            rows: Vec::new(),
            max: 1.,
            lo: 0.,
            strong: false,
            inside: false,
            refs: Vec::new(),
            fs: AX_FS,
            note: String::new(),
            empty: true,
        };
    }
    let name_of = |k: &str| k.split('\u{1f}').enumerate().map(|(i, p)| label(d, i, p)).collect::<Vec<_>>().join(" / ");
    let total = leaves.len();
    match s(panel, "sort") {
        "desc" => leaves.sort_by(|a, b| b.1.total_cmp(&a.1)),
        "asc" => leaves.sort_by(|a, b| a.1.total_cmp(&b.1)),
        _ => {}
    }
    let top = panel["top"].as_u64().filter(|t| *t > 0).map(|t| t as usize).unwrap_or(usize::MAX);
    let limit = top.min(bar_fit(h)).max(1);
    let rest = total.saturating_sub(limit);
    let newest = rest > 0 && s(panel, "sort").is_empty() && top == usize::MAX && rows_dim.first().is_some_and(is_time_dim);
    let shown: Vec<(String, f64)> = if newest { leaves[total - limit..].to_vec() } else { leaves.iter().take(limit).cloned().collect() };
    // 色: 書式で名前に決めた色 → 名前ごとの色（rowColor）→ 値の系列の色（cof(値の名, 系列の色の 1 つ目)）
    let ms = arr(&d["measures"]);
    let sfm = super::series::ser_fmt(&panel["fmt"], ms);
    let colors = super::series::row_colors(panel, d).unwrap_or_default();
    let base = ms.first().and_then(|m| super::series::color_of(&sfm, &super::series::name(ms, m))).unwrap_or(look::series_colors(panel)[0]);
    let lf = label_fmt(&panel["fmt"], &d["measures"][0]);
    let rows: Vec<BarRow> = shown
        .iter()
        .map(|(k, v)| {
            let name = name_of(k);
            let color =
                super::series::color_of(&sfm, &name).or_else(|| colors.iter().find(|(n, _)| *n == name).map(|c| c.1)).unwrap_or(base);
            let title = format!("{name}: {}", fmt::num(*v));
            BarRow { name, v: *v, text: lf.nf(*v), color, key: k.split('\u{1f}').map(str::to_string).collect(), title }
        })
        .collect();
    let (lo, max) = value_range(&panel["fmt"], rows.iter().map(|r| r.v).fold(0., f64::max));
    let note = if rest > 0 {
        let how = match s(panel, "sort") {
            "desc" => "大きい順に",
            "asc" => "小さい順に",
            _ if newest => "新しい方の ",
            _ => "",
        };
        format!("{how}{} / {total} を描いています", total - rest)
    } else {
        String::new()
    };
    // 列の段で分けた横棒（今の画面は列ごとの内訳を積み上げて描く）は、形を移す段 G2c-3 で描く。それまでは行の計を描き、そう言う（黙って違う形にしない）
    let note = if nc > 0 {
        let split = "列ごとの内訳は後の段（G2c-3）で描きます。いまは行の計".to_string();
        if note.is_empty() {
            split
        } else {
            format!("{note}・{split}")
        }
    } else {
        note
    };
    let (strong, inside) = label_mode(panel);
    let refs = ref_lines(&panel["fmt"], |v| frac_of(v, lo, max));
    Bars { rows, max, lo, strong, inside, refs, fs: axis_fs(panel), note, empty: false }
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

/// refs … 基準線があるか（あれば上に名前の帯を空け、名前が 1 行目の棒に掛からないようにする。Web の barChart と同じ）。
pub fn bar_layout(w: f32, h: f32, n: usize, longest: f32, refs: bool) -> BarLayout {
    let pl = (longest + 16.).min(w * 0.4).max(44.).round();
    let (pr, rt) = (52., 4.);
    let band = if refs { REF_BAND } else { 0. };
    let rh = (h - 8. - band) / n.max(1) as f32;
    let bh = (rh * 0.32).clamp(18., 30.).min(rh * 0.75).max(3.);
    BarLayout { pl, pr, pt: rt + band, rt, rh, bh, iw: w - pl - pr }
}

/// 横棒で基準線の名前のために上に空ける帯の高さ（Web の REF_BAND と同じ）
pub const REF_BAND: f32 = 14.;

// ---- 時の縦棒（time） ----

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Day {
    /// 横の札（M/D。間引いた日は空）
    pub tick: String,
    pub v: f64,
    /// 棒の上の値の札（間引いた・0 の日は空）・棒の中の値の札（数値ラベルが棒の中で、入る日だけ）
    pub label: String,
    pub inside: String,
    /// 日の鍵（明細の印 {r: [key], c: [], m: 0}）と、棒の題（「2026/09/21(月): ロット数 25」）
    pub key: String,
    pub title: String,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Trend {
    pub days: Vec<Day>,
    /// 縦軸の上の端と下の端（書式の縦軸の範囲）
    pub max: f64,
    pub lo: f64,
    /// 縦の目盛り（割合 0〜1 と字）・補助線を引くか（書式の補助線）
    pub ticks: Vec<(f32, String)>,
    pub grid: bool,
    pub color: u32,
    /// 基準線（横の破線。at は縦の位置。描く所の外の線は持たない）・軸と値の札の字の大きさ
    pub refs: Vec<RefLine>,
    pub fs: f32,
    pub layout: TrendLayout,
    /// 下の知らせ（線・面の形は後の段で描く）
    pub note: String,
    pub empty: bool,
}

impl Trend {
    /// 値 → 棒の頭の縦の位置（下の端〜上の端に留める）。
    pub fn y(&self, v: f64) -> f32 {
        let l = &self.layout;
        l.pt + l.ih * (1. - frac_of(v, self.lo, self.max))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct TrendLayout {
    pub pl: f32,
    pub pr: f32,
    pub pt: f32,
    pub pb: f32,
    pub iw: f32,
    pub ih: f32,
    /// 棒の幅
    pub bw: f32,
}

impl TrendLayout {
    /// i 本目の棒の真ん中
    pub fn x(&self, i: usize, n: usize) -> f32 {
        self.pl + self.iw * (i as f32 + 0.5) / n.max(1) as f32
    }
}

/// 年月の目盛りの字（今の画面の tickText: 年月の段の「2026-09」は「26/09」）。年月でなければ None。
fn ym_tick(x: &Value, k: &str) -> Option<String> {
    let b = k.as_bytes();
    (s(x, "part") == "ym" && b.len() == 7 && b[4] == b'-' && k[..4].bytes().all(|c| c.is_ascii_digit()))
        .then(|| format!("{}/{}", &k[2..4], &k[5..7]))
}

/// 日の札（今の画面の lab: 段の札があればそれ・日付は「2026/09/21(月)」）。
fn day_label(d: &Value, k: &str, date: bool) -> String {
    use chrono::{Datelike, NaiveDate};
    if let Some(l) = d["labels"][0][k].as_str() {
        return l.to_string();
    }
    match NaiveDate::parse_from_str(k, "%Y-%m-%d") {
        Ok(t) if date => {
            let w = ["日", "月", "火", "水", "木", "金", "土"][t.weekday().num_days_from_sunday() as usize];
            format!("{}({w})", t.format("%Y/%m/%d"))
        }
        _ => k.to_string(),
    }
}

/// 日の並び: データのある最初の日から最後の日まで 1 日ずつ（2000 日まで）。
fn day_axis(keys: &[String]) -> Vec<String> {
    use chrono::NaiveDate;
    let (Some(a), Some(b)) = (keys.first(), keys.last()) else { return Vec::new() };
    let p = |t: &str| NaiveDate::parse_from_str(t, "%Y-%m-%d").ok();
    match (p(a), p(b)) {
        (Some(mut t), Some(end)) => {
            let mut out = Vec::new();
            while t <= end && out.len() < 2000 {
                out.push(t.format("%Y-%m-%d").to_string());
                match t.succ_opt() {
                    Some(next) => t = next,
                    None => break,
                }
            }
            out
        }
        _ => keys.to_vec(),
    }
}

pub fn trend(panel: &Value, d: &Value, w: f32, h: f32) -> Trend {
    let x0 = &d["dims"]["rows"][0];
    let mut keys: Vec<String> = arr(&d["cells"])
        .iter()
        .filter(|c| arr(&c["r"]).len() == 1 && arr(&c["c"]).is_empty())
        .filter_map(|c| c["r"][0].as_str().filter(|k| !k.is_empty()).map(str::to_string))
        .collect();
    keys.sort();
    keys.dedup();
    let (top_lbl, inside) = label_mode(panel);
    let pt = if top_lbl { 22. } else { 12. };
    let (pl, pr, pb) = (44., 40., 26.);
    let iw = w - pl - pr;
    let ih = h - pt - pb;
    // 1 つ目の値の系列（色は書式で名前に決めた色か系列の色の 1 つ目・形・数値ラベル〈系列の書式: 上・下は付ける・なしは付けない・ほかはパネルの数値〉）
    let lead = super::series::drawn(panel, d).into_iter().next();
    let color = lead.as_ref().map(|q| q.color).unwrap_or(look::series_colors(panel)[0]);
    let strong = {
        let ms = arr(&d["measures"]);
        let sfm = super::series::ser_fmt(&panel["fmt"], ms);
        let name = ms.first().map(|m| super::series::name(ms, m)).unwrap_or_default();
        match s(&sfm["series"][name.as_str()], "label") {
            "off" => false,
            "top" | "below" => true,
            _ => top_lbl,
        }
    };
    let note = match lead.as_ref().and_then(|q| q.kind) {
        Some("line" | "area") => "線・面の形は後の段（G2c-3c-2）で描きます。いまは棒".to_string(),
        _ => String::new(),
    };
    let (fs, grid) = (axis_fs(panel), panel["fmt"]["grid"].as_bool() != Some(false));
    let date_axis = is_time_dim(x0) && keys.first().is_some_and(|k| k.len() == 10 && k.as_bytes()[4] == b'-');
    let axis = if date_axis { day_axis(&keys) } else { keys.clone() };
    let n = axis.len();
    let bw = (iw / n.max(1) as f32 * 0.7).clamp(2., 40.);
    let layout = TrendLayout { pl, pr, pt, pb, iw, ih, bw };
    if n == 0 {
        return Trend {
            days: Vec::new(),
            max: 1.,
            lo: 0.,
            ticks: Vec::new(),
            grid,
            color,
            refs: Vec::new(),
            fs,
            layout,
            note,
            empty: true,
        };
    }
    let vals: Vec<f64> = axis.iter().map(|k| num_of(cell(d, &[k.as_str()], &[]).and_then(|v| v.first())).unwrap_or(0.)).collect();
    let (lo, max) = value_range(&panel["fmt"], vals.iter().cloned().fold(0., f64::max));
    let y_of = |v: f64| pt + ih * (1. - frac_of(v, lo, max));
    let fr: &[f32] = if ih >= 110. {
        &[0., 0.25, 0.5, 0.75, 1.]
    } else if ih >= 54. {
        &[0., 0.5, 1.]
    } else {
        &[0., 1.]
    };
    let (nf, lf) = (panel_fmt(&panel["fmt"]), label_fmt(&panel["fmt"], &d["measures"][0]));
    let ticks = fr.iter().map(|f| (*f, nf.nf(lo + (max - lo) * *f as f64))).collect();
    let every = n.div_ceil(((iw / 70.).floor() as usize).max(4)).max(1);
    let slot = iw / n as f32;
    let widest = vals.iter().filter(|v| **v != 0.).map(|v| js_len(&nf.nf(*v)) as f32 * 6.2 + 4.).fold(0., f32::max);
    let thin = ((widest / slot).ceil() as usize).max(1);
    // 値の札: 間引いた日・0 の日は出さず、描く所を出る・置いた札と重なる札も出さない（labelAt）
    let mut placed: Vec<(f32, f32, f32, f32)> = Vec::new();
    let days = axis
        .iter()
        .zip(&vals)
        .enumerate()
        .map(|(i, (k, v))| {
            let tick = if i % every == 0 {
                if date_axis {
                    fmt::md(k)
                } else {
                    ym_tick(x0, k).unwrap_or_else(|| label(d, 0, k))
                }
            } else {
                String::new()
            };
            let mut lab = String::new();
            if strong && *v != 0. && i % thin == 0 {
                let t = lf.nf(*v);
                let cx = layout.x(i, n);
                let by = y_of(*v) - 5.;
                let lw = js_len(&t) as f32 * 6.4 + 4.;
                let b = (cx - lw / 2., cx + lw / 2., by - 11., by + 2.);
                let hit = placed.iter().any(|o| b.0 < o.1 && o.0 < b.1 && b.2 < o.3 && o.2 < b.3);
                if b.0 >= 0. && b.1 <= w && !hit {
                    placed.push(b);
                    lab = t;
                }
            }
            // 棒の中の値の札（数値ラベルが棒の中: 棒が 16px 以上あり、字が棒の幅に入る日）
            let t = lf.nf(*v);
            let inside =
                if inside && *v != 0. && pt + ih - y_of(*v) >= 16. && bw >= js_len(&t) as f32 * 6.2 + 2. { t } else { String::new() };
            let title = format!("{}: {} {}", day_label(d, k, date_axis), s(&d["measures"][0], "name"), fmt::num(*v));
            Day { tick, v: *v, label: lab, inside, key: k.clone(), title }
        })
        .collect();
    // 基準線: 描く所（上の空き〜底）の外の線は描かない（refLines）
    let refs = ref_lines(&panel["fmt"], y_of).into_iter().filter(|r| r.at >= pt - 0.5 && r.at <= pt + ih + 0.5).collect();
    Trend { days, max, lo, ticks, grid, color, refs, fs, layout, note, empty: false }
}

#[cfg(test)]
mod tests {
    /// 字の幅の見積もり（数字・英字は 0.6em・ほかは 1em）。
    fn tm(t: &str, z: f32, _: bool) -> f32 {
        t.chars().map(|c| if c.is_ascii() { 0.6 } else { 1. }).sum::<f32>() * z
    }

    /// 設備ごとに並べる格子（答えは今の画面の facets を node で流した値）。
    #[test]
    fn facet_grid_matches_web() {
        // (設備の数・幅・高さ・数字か) → (列の数・並べる数・1 つの幅・高さ)
        type Case = ((usize, f32, f32, bool), (usize, usize, f32, f32));
        let cases: [Case; 5] = [
            ((2, 535., 72., true), (2, 2, 263.5, 72.)),
            ((5, 535., 72., true), (4, 4, 127.75, 72.)),
            ((12, 400., 300., true), (3, 12, 128., 69.)),
            ((3, 900., 400., false), (2, 3, 446., 196.)),
            ((7, 300., 60., true), (2, 2, 146., 60.)),
        ];
        for ((n, w, h, k), want) in cases {
            assert_eq!(facet_grid(n, w, h, k), want, "{n} {w}x{h}");
        }
    }

    /// 並べる数字: 色は書式の名前ごとの色か、系列の色の 2 つ目から。入らない設備は「ほか n 設備」。
    #[test]
    fn facets_colors_and_more() {
        let one = |v: i64| serde_json::json!({"cells": [{"r": [], "c": [], "v": [v]}], "measures": [{"agg": "count"}]});
        let d = serde_json::json!({"facets": [{"name": "CR1", "answer": one(5)}, {"name": "L-1", "answer": one(9)}, {"name": "X", "answer": one(1)}]});
        let p = serde_json::json!({"visual": "kpi", "source": "work", "fmt": {"colors": {"L-1": "#123456"}}});
        let f = facets(&p, &d, 535., 72., &tm);
        let got: Vec<(&str, &str, u32)> = f.items.iter().map(|x| (x.name.as_str(), x.kpi.text.as_str(), x.color)).collect();
        assert_eq!(got, vec![("CR1", "5", 0xb5822a), ("L-1", "9", 0x123456), ("X", "1", 0xc9564a)]);
        assert!(f.more.is_empty());
        let small = facets(&p, &d, 130., 60., &tm);
        assert_eq!((small.items.len(), small.more.as_str()), (1, "ほか 2 設備（パネルを大きくすると出ます）"));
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
        let got: Vec<(&str, &str, u32)> = b.rows.iter().map(|r| (r.name.as_str(), r.text.as_str(), r.color)).collect();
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
        assert_eq!((b.rows.len(), b.note.as_str()), (3, "大きい順に3 / 5 を描いています"));
        let l = bar_layout(678., 436., 5, 44., false);
        assert_eq!((l.pl, l.iw, l.pt, l.rt), (60., 566., 4., 4.));
        assert!((l.rh - 85.6).abs() < 1e-3 && (l.bh - 27.392).abs() < 1e-3);
        // 基準線があれば上に名前の帯（14）: 行は帯の下から、線は帯の上から。行の下の端（pt + rh·n）は変わらない
        let r = bar_layout(678., 436., 5, 44., true);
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
        assert_eq!(bar_fit(436.), 24);
        assert_eq!(bar_fit(20.), 2);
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

    #[test]
    fn trend_days_ticks_and_labels() {
        let cells: Vec<Value> = (20..=30)
            .map(|d| json!({"c": [], "r": [format!("2026-09-{d}")], "v": [if d == 25 { 0 } else { d }]}))
            .chain([json!({"c": [], "r": ["2026-10-02"], "v": [32]}), json!({"c": [], "r": [], "v": [300]})])
            .collect();
        let d = json!({"cells": cells, "dims": {"rows": [{"column": "@workday", "part": ""}], "cols": []}, "measures": [{"agg": "lots"}]});
        let t = trend(&json!({"source": "work"}), &d, 678., 309.);
        assert_eq!(t.days.len(), 13, "9/20〜10/2 を 1 日ずつ（欠けた 10/1 も軸に残す）");
        assert_eq!(t.days[11].v, 0.);
        assert_eq!(t.max, 40.);
        assert_eq!(t.ticks.iter().map(|t| t.1.as_str()).collect::<Vec<_>>(), ["0", "10", "20", "30", "40"]);
        let ticks: Vec<&str> = t.days.iter().map(|d| d.tick.as_str()).filter(|t| !t.is_empty()).collect();
        assert_eq!(ticks, ["9/20", "9/22", "9/24", "9/26", "9/28", "9/30", "10/2"]);
        assert_eq!(t.days[5].label, "", "0 の日は札を出さない");
        assert_eq!(t.days[0].label, "20");
        assert_eq!((t.layout.pt, t.layout.ih), (22., 261.));
        assert!((t.layout.bw - 31.98).abs() < 0.01);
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
        assert_eq!(refs, [(0.3, 0x2f7d78, "上限 300"), (1., 0xc9564a, "2,000")]);
        assert_eq!(b.rows[1].color, 0x123456, "名前に決めた色が名前ごとの色より先");
        // 数値ラベルが両方: 上（太字）と棒の中。なし: どちらも付けない（横棒の値は 1 つの系列なので棒の右に出す）
        let lm = |l: &str| label_mode(&json!({"fmt": {"labels": l}, "body": {"labels": true}}));
        assert_eq!([lm("both"), lm("none"), lm("top"), lm("")], [(true, true), (false, false), (true, false), (true, false)]);
        assert_eq!(label_mode(&json!({"body": {"labels": false}})), (false, false));
    }

    /// 時の縦棒への書式: 目盛りの最小・最大・補助線を外す・数値ラベルを両方（棒の中は入る日だけ）・基準線（範囲の外は端に留める）・
    /// 系列の数値「出さない」・形を線（後の段で描く知らせ）。
    #[test]
    fn trend_follows_the_chart_format() {
        let cells: Vec<Value> = (20..=30).map(|d| json!({"c": [], "r": [format!("2026-09-{d}")], "v": [d]})).collect();
        let d = json!({"cells": cells, "dims": {"rows": [{"column": "@workday", "part": ""}], "cols": []}, "measures": [{"agg": "lots"}]});
        let fm = json!({"ymin": 10, "ymax": 50, "grid": false, "labels": "both", "refs": [{"value": 30, "label": "目安"}, {"value": 100}]});
        let t = trend(&json!({"source": "work", "fmt": fm}), &d, 678., 309.);
        assert_eq!((t.lo, t.max, t.grid), (10., 50., false));
        assert_eq!(t.ticks.iter().map(|t| t.1.as_str()).collect::<Vec<_>>(), ["10", "20", "30", "40", "50"]);
        // 縦の位置は範囲に留める（今の画面の y も clamp）ので、範囲の外（100）の基準線は上の端に描く
        let refs: Vec<(&str, f32)> = t.refs.iter().map(|r| (r.text.as_str(), r.at)).collect();
        assert_eq!(refs, [("目安 30", 22. + 261. * 0.5), ("100", 22.)]);
        assert_eq!((t.days[0].inside.as_str(), t.days[0].label.as_str()), ("20", "20"));
        assert_eq!(t.y(5.), t.layout.pt + t.layout.ih, "下の端より小さい値は底に留める");
        let ms = arr(&d["measures"]);
        let name = super::super::series::name(ms, &ms[0]);
        let off = json!({"visual": "time", "source": "work", "fmt": {"series": {name.clone(): {"label": "off", "kind": "line"}}}});
        let t = trend(&off, &d, 678., 309.);
        assert!(t.days.iter().all(|x| x.label.is_empty()), "系列の数値を出さない");
        assert_eq!(t.note, "線・面の形は後の段（G2c-3c-2）で描きます。いまは棒");
    }
}

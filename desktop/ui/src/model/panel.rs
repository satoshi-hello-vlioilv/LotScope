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
    /// 値の札を太字の札（pv-vl）にするか（数値ラベルが上）・入れば棒の中に書くか（棒の中）・棒の右に書くか
    /// （1 つの系列は目盛りの代わりに書く。書式の数値ラベル「なし」・系列の数値「出さない」なら書かない）
    pub strong: bool,
    pub inside: bool,
    pub values: bool,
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
    let wmax = arr(&fm["refs"]).iter().map(|r| ref_w(&ref_text(r, &nf), fs)).fold(0., f32::max);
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
fn ref_cut(refs: &mut [RefLine], boxes: &[(f32, f32, f32, f32)], x0: f32, x1: f32) {
    for r in refs.iter_mut() {
        let cuts: Vec<(f32, f32)> = boxes.iter().filter(|b| b.2 - 1. <= r.at && r.at <= b.3 + 1.).map(|b| (b.0, b.1)).collect();
        r.segs = ref_gaps(x0, x1, &cuts);
    }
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
/// 基準線の字（名前があれば「名前 値」）。
fn ref_text(r: &Value, nf: &fmt::Fm) -> String {
    let l = s(r, "label");
    format!("{l}{}{}", if l.is_empty() { "" } else { " " }, nf.nf(r["value"].as_f64().unwrap_or(0.)))
}

fn ref_lines(fm: &Value, at: impl Fn(f64) -> f32) -> Vec<RefLine> {
    let nf = panel_fmt(fm);
    arr(&fm["refs"])
        .iter()
        .map(|r| {
            let v = r["value"].as_f64().unwrap_or(0.);
            RefLine {
                v,
                at: at(v),
                color: look::hex_of(&r["color"]).unwrap_or(REF_ALERT),
                text: ref_text(r, &nf),
                tw: 0.,
                segs: Vec::new(),
                tx: 0.,
                ty: 0.,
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
            values: false,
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
    // 列の段で分けた横棒（今の画面は列ごとの内訳を積み上げて描く）は、列の段の系列を描く段 G2c-4b で描く。それまでは行の計を描き、そう言う（黙って違う形にしない）
    let note = if nc > 0 {
        let split = SPLIT_LATER_BARS.to_string();
        if note.is_empty() {
            split
        } else {
            format!("{note}・{split}")
        }
    } else {
        note
    };
    let (strong, inside) = label_mode(panel);
    let off = ms.first().is_some_and(|m| s(&sfm["series"][super::series::name(ms, m).as_str()], "label") == "off");
    let values = !off && (strong || s(&panel["fmt"], "labels") != "none");
    let refs = ref_lines(&panel["fmt"], |v| frac_of(v, lo, max));
    Bars { rows, max, lo, strong, inside, values, refs, fs: axis_fs(panel), note, empty: false }
}

/// 列の段の系列をまだ描かない形の下の知らせ（横棒は行の計・時の縦棒は日ごとの計を描く。段 G2c-4b で描く）。
pub const SPLIT_LATER_BARS: &str = "列ごとの内訳は後の段（G2c-4b）で描きます。いまは行の計";
pub const SPLIT_LATER_TIME: &str = "列ごとの系列は後の段（G2c-4b）で描きます。いまは日ごとの計";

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

/// 横棒の基準線の縦の線を引く区間（refLinesX の refGaps）: 棒の右の値の札（棒の中に入らず、出す物）を横切る所で切る。
/// 札の枠は 字数 × 6.4 + 4 の幅・下の線の 11px 上〜2px 下（今の画面と同じ見積もり）。
pub fn bar_ref_segs(b: &Bars, l: &BarLayout) -> Vec<Vec<(f32, f32)>> {
    let boxes: Vec<(f32, f32, f32, f32)> = b
        .rows
        .iter()
        .enumerate()
        .filter_map(|(i, r)| {
            let bw = l.iw * frac_of(r.v, b.lo, b.max);
            let by = l.pt + l.rh * i as f32 + (l.rh - l.bh) / 2.;
            let inner = b.inside && r.v != 0. && bw >= js_len(&r.text) as f32 * 6.2 + 8. && l.bh >= 11.;
            (!inner && b.values).then(|| {
                let (x, y) = (l.pl + bw + 6., by + l.bh - 2.);
                (x, x + js_len(&r.text) as f32 * 6.4 + 4., y - 11., y + 2.)
            })
        })
        .collect();
    let bottom = l.pt + l.rh * b.rows.len() as f32;
    b.refs
        .iter()
        .map(|r| {
            let x = l.pl + l.iw * r.at;
            let cuts: Vec<(f32, f32)> = boxes.iter().filter(|o| o.0 - 1. <= x && x <= o.1 + 1.).map(|o| (o.2, o.3)).collect();
            ref_gaps(l.rt, bottom, &cuts)
        })
        .collect()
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
    /// 値が無い日（足し上げない数え方〈平均など〉の欠けた日。線はここで切る・点も棒も描かない）
    pub gap: bool,
    /// 棒・点の上の値の札（間引いた・置けない日は空）と置き場（字の真ん中の x・字の下の線の y）・棒の中の値の札（数値ラベルが棒の中で、入る日だけ）
    pub label: String,
    pub at: (f32, f32),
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
    /// 横軸の字の向き（0・45・90。傾けた字は札の右上を目盛りの所に置き、右下がりに読む: 今の画面の xText）
    pub rot: u16,
    pub layout: TrendLayout,
    /// 系列の形（棒・線・面）・線を破線にするか・右の目盛りか（系列の書式。今の画面の trendSeries）
    pub mark: Mark,
    pub dash: bool,
    pub right: bool,
    pub empty: bool,
}

/// 時の縦棒の系列の形（今の画面の trendSeries の kind: bar・line・area）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mark {
    Bar,
    Line,
    Area,
}

impl Trend {
    /// 値 → 縦の位置（今の画面の trendScale の y）。
    pub fn y(&self, v: f64) -> f32 {
        trend_y(&self.layout, self.lo, self.max, self.right, v)
    }
}

/// 値 → 縦の位置: 左の目盛りは下の端〜上の端に留める・右の目盛りは 0 からで留めない（今の画面の trendScale の y）。
fn trend_y(l: &TrendLayout, lo: f64, max: f64, right: bool, v: f64) -> f32 {
    let f = if right { (v / max) as f32 } else { frac_of(v, lo, max) };
    l.pt + l.ih * (1. - f)
}

/// 点の並びを破線の切れ（on 引いて off 空ける。今の画面の stroke-dasharray="6 4"）に分ける。模様は点の並びの頭から続けて数える。
pub fn dash_runs(pts: &[(f32, f32)], on: f32, off: f32) -> Vec<Vec<(f32, f32)>> {
    let period = on + off;
    let mut out: Vec<Vec<(f32, f32)>> = Vec::new();
    let mut cur: Vec<(f32, f32)> = Vec::new();
    let mut s = 0f32; // 模様の中の位置（0〜period）
    if let Some(&p) = pts.first() {
        cur.push(p);
    }
    for w in pts.windows(2) {
        let ((ax, ay), (bx, by)) = (w[0], w[1]);
        let len = (bx - ax).hypot(by - ay);
        let mut d = 0f32;
        while d < len {
            let at = |d: f32| (ax + (bx - ax) * d / len, ay + (by - ay) * d / len);
            let drawing = s < on;
            let step = (if drawing { on - s } else { period - s }).min(len - d);
            d += step;
            s += step;
            if drawing {
                cur.push(at(d));
                if s >= on {
                    out.push(std::mem::take(&mut cur));
                }
            } else if s >= period {
                s = 0.;
                cur = vec![at(d)];
            }
        }
    }
    if cur.len() > 1 {
        out.push(cur);
    }
    out
}

/// 線・面の数値ラベルの置き場（今の画面の trendLabels の線の系列）。点（pts。値の無い日は None）と線の脚を障りにし、
/// 上・下（系列の書式で下なら下・上）→ 右上・左上・右下・左下の順に、線の脚に掛からない所を探す。無ければ上・下に札を敷いて置く
/// （書式で上・下を決めたときは横へ逃がさない）。描く所（top〜bottom＋14・左右 0〜w）を出る所・置いた札と重なる所には置かない。
/// → 日ごとの（字の真ん中の x・字の下の線の y）。置かない日は None
pub fn line_labels(
    pts: &[Option<(f32, f32)>],
    texts: &[String],
    thin: usize,
    pos: &str,
    w: f32,
    top: f32,
    bottom: f32,
) -> Vec<Option<(f32, f32)>> {
    type B = (f32, f32, f32, f32);
    let mut placed: Vec<B> = pts.iter().flatten().map(|&(x, y)| (x - 3.5, x + 3.5, y - 3.5, y + 3.5)).collect();
    let segs: Vec<B> = pts
        .windows(2)
        .filter_map(|p| match (p[0], p[1]) {
            (Some(a), Some(b)) => Some((a.0, a.1, b.0, b.1)),
            _ => None,
        })
        .collect();
    // 線の脚は 2px おきに調べる（長い脚が字の枠をすり抜けない）
    let crosses = |b: B| {
        segs.iter().any(|&(ax, ay, bx, by)| {
            let k = ((bx - ax).hypot(by - ay) / 2.).ceil().max(2.) as usize;
            (0..=k).any(|s| {
                let t = s as f32 / k as f32;
                let (px, py) = (ax + (bx - ax) * t, ay + (by - ay) * t);
                px > b.0 - 1. && px < b.1 + 1. && py > b.2 - 1. && py < b.3 + 1.
            })
        })
    };
    let fixed = pos == "top" || pos == "below";
    pts.iter()
        .enumerate()
        .map(|(i, p)| {
            let (x, cy) = (*p)?;
            if i % thin.max(1) != 0 {
                return None;
            }
            let lw = js_len(&texts[i]) as f32 * 6.4 + 4.;
            let side = lw / 2. + 6.;
            let at = |(cx, by): (f32, f32)| (cx - lw / 2., cx + lw / 2., by - 11., by + 2.);
            let ud = if pos == "below" { [(x, cy + 15.), (x, cy - 7.)] } else { [(x, cy - 7.), (x, cy + 15.)] };
            let aside = [(x + side, cy - 5.), (x - side, cy - 5.), (x + side, cy + 13.), (x - side, cy + 13.)];
            // 上・下を決めていれば、その側で線の脚を避けられる所（真上か真下 → 横へずらした所）→ 反対の側で避けられる所 → その側に札を敷いて
            // （前は脚の上に札を敷くだけで、下にした山の値が下りの 2 本の線の間に入った: G2c-3c-2 の採点。鋭い山は下の側の横も脚に掛かる）
            let (same, other) = if pos == "below" {
                ([ud[0], aside[2], aside[3]], [ud[1], aside[0], aside[1]])
            } else {
                ([ud[0], aside[0], aside[1]], [ud[1], aside[2], aside[3]])
            };
            let order: Vec<(f32, f32)> = if fixed {
                same.iter().chain(&other).copied().filter(|p| !crosses(at(*p))).chain(ud).collect()
            } else {
                ud.iter().chain(&aside).copied().filter(|p| !crosses(at(*p))).chain(ud).collect()
            };
            let spot = order.into_iter().find(|p| {
                let b = at(*p);
                b.0 >= 0.
                    && b.1 <= w
                    && b.2 >= top
                    && b.3 <= bottom + 14.
                    && !placed.iter().any(|o| b.0 < o.1 && o.0 < b.1 && b.2 < o.3 && o.2 < b.3)
            })?;
            placed.push(at(spot));
            Some(spot)
        })
        .collect()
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
    /// 基準線の名前のために右に足した空き（右の目盛りの字と補助線の右の端はこの分だけ左へ: ref_pad）
    pub cut: f32,
}

impl TrendLayout {
    /// i 本目の棒の真ん中
    pub fn x(&self, i: usize, n: usize) -> f32 {
        self.pl + self.iw * (i as f32 + 0.5) / n.max(1) as f32
    }
}

/// 年月の目盛りの字（今の画面の tickText: 年月の段の「2026-09」は「26/09」）。年月でなければ None。
fn ym_tick(x: &Value, k: &str, xd: &str) -> Option<String> {
    let b = k.as_bytes();
    (s(x, "part") == "ym" && b.len() == 7 && b[4] == b'-' && k[..4].bytes().all(|c| c.is_ascii_digit())).then(|| tick_text(k, "ym", xd))
}

/// 横軸の日付の札（今の画面の tickText）。part … date（年月日）・ym（年月）。xd … 書式の横軸の日付の形
/// （md 10/2・mdw 10/2(金)・d 2・dw 2(金)・ymd 2026/10/2・ym 26/10・w 金。空は md）。形に合わない字はそのまま。
pub fn tick_text(k: &str, part: &str, xd: &str) -> String {
    use chrono::{Datelike, NaiveDate};
    let b = k.as_bytes();
    let digits = |r: std::ops::Range<usize>| b[r].iter().all(u8::is_ascii_digit);
    if part == "date" && b.len() == 10 && b[4] == b'-' && b[7] == b'-' && digits(0..4) && digits(5..7) && digits(8..10) {
        let (m, dd) = (k[5..7].parse::<u32>().unwrap_or(0), k[8..10].parse::<u32>().unwrap_or(0));
        let w = NaiveDate::parse_from_str(k, "%Y-%m-%d")
            .map(|t| ["日", "月", "火", "水", "木", "金", "土"][t.weekday().num_days_from_sunday() as usize])
            .unwrap_or("");
        return match xd {
            "mdw" => format!("{m}/{dd}({w})"),
            "d" => format!("{dd}"),
            "dw" => format!("{dd}({w})"),
            "ymd" => format!("{}/{m}/{dd}", &k[..4]),
            "w" => w.to_string(),
            "ym" => format!("{}/{}", &k[2..4], &k[5..7]),
            _ => format!("{m}/{dd}"),
        };
    }
    if part == "ym" && b.len() == 7 && b[4] == b'-' && digits(0..4) && digits(5..7) {
        return match xd {
            "ymd" => format!("{}/{}", &k[..4], &k[5..7]),
            "md" | "mdw" | "d" | "dw" | "w" => format!("{}月", k[5..7].parse::<u32>().unwrap_or(0)),
            _ => format!("{}/{}", &k[2..4], &k[5..7]),
        };
    }
    k.to_string()
}

/// 横軸の字の向き（書式の xrot: 0・45・90。ほかは 0）。
pub fn x_rot(fm: &Value) -> u16 {
    match fm["xrot"].as_str().map(str::to_string).or_else(|| fm["xrot"].as_u64().map(|v| v.to_string())).as_deref() {
        Some("45") => 45,
        Some("90") => 90,
        _ => 0,
    }
}

/// 傾けた横軸の字の分だけ下を空ける高さ（今の画面の tiltPad: 字数は 2〜14 に留める。90° は 1 字 8px・45° は 5.5px）。
pub fn tilt_pad(names: &[String], rot: u16) -> f32 {
    let len = names.iter().map(|t| t.chars().count()).max().unwrap_or(0).clamp(2, 14) as f32;
    match rot {
        90 => len * 8.,
        45 => len * 5.5,
        _ => 0.,
    }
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

/// grow … 組んでいる間に縮めた分の高さ（確定後の高さ − h。縮めていなければ 0）。今の画面は図を確定後の大きさで描いてから縮めて見せるので、
/// 縦の目盛りの数は確定後の描く所の高さで決める（横棒の行の数と同じ）。置き場は h のまま。
pub fn trend(panel: &Value, d: &Value, w: f32, h: f32, grow: f32) -> Trend {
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
    let (xd, rot) = (s(&panel["fmt"], "xdate"), x_rot(&panel["fmt"]));
    // 1 つ目の値の系列（色は書式で名前に決めた色か系列の色の 1 つ目・形〈棒・線・面〉・目盛り〈左・右〉・系列の書式〈数値ラベル・破線〉）
    let lead = super::series::drawn(panel, d).into_iter().next();
    let color = lead.as_ref().map(|q| q.color).unwrap_or(look::series_colors(panel)[0]);
    let mark = match lead.as_ref().and_then(|q| q.kind) {
        Some("line") => Mark::Line,
        Some("area") => Mark::Area,
        _ => Mark::Bar,
    };
    let right = lead.as_ref().and_then(|q| q.axis) == Some("right");
    let ms = arr(&d["measures"]);
    let sf = {
        let sfm = super::series::ser_fmt(&panel["fmt"], ms);
        let name = ms.first().map(|m| super::series::name(ms, m)).unwrap_or_default();
        sfm["series"][name.as_str()].clone()
    };
    // 数値ラベル（系列の書式: 上・下は付ける・なしは付けない・ほかはパネルの数値〈labelWant〉）
    let (pos, dash) = (s(&sf, "label"), super::slice::truthy(&sf["dash"]));
    let strong = match pos {
        "off" => false,
        "top" | "below" => true,
        _ => top_lbl,
    };
    // 右の目盛りは字の分だけ右を空ける（今の画面の trendLayout の pr: 56）。基準線の名前は描く所の右の外に置くので、入らなければ足す（ref_pad）
    let (fs, grid) = (axis_fs(panel), panel["fmt"]["grid"].as_bool() != Some(false));
    let (pl, (pr, name_off)) = (44., ref_pad(&panel["fmt"], if right { 56. } else { 40. }, right, fs));
    let iw = w - pl - pr;
    let date_axis = is_time_dim(x0) && keys.first().is_some_and(|k| k.len() == 10 && k.as_bytes()[4] == b'-');
    let axis = if date_axis { day_axis(&keys) } else { keys.clone() };
    let n = axis.len();
    // 横の札（間引く前の全部。傾けた字の下の空きは、全部の札の字数で決める: tiltPad）
    let tick_of = |k: &String| if date_axis { tick_text(k, "date", xd) } else { ym_tick(x0, k, xd).unwrap_or_else(|| label(d, 0, k)) };
    let names: Vec<String> = axis.iter().map(tick_of).collect();
    let pb = 26. + tilt_pad(&names, rot);
    let ih = h - pt - pb;
    let bw = (iw / n.max(1) as f32 * 0.7).clamp(2., 40.);
    let layout = TrendLayout { pl, pr, pt, pb, iw, ih, bw, cut: pr - if right { 56. } else { 40. } };
    let base = Trend {
        days: Vec::new(),
        max: 1.,
        lo: 0.,
        ticks: Vec::new(),
        grid,
        color,
        refs: Vec::new(),
        fs,
        rot,
        layout,
        mark,
        dash,
        right,
        empty: true,
    };
    if n == 0 {
        return base;
    }
    // 日ごとの値: 足し上げる数え方（件数・ロット数・合計）は無い日を 0 に（線が途切れない）。平均などは無いまま
    let m0 = ms.first().cloned().unwrap_or(Value::Null);
    let additive = super::series::ADDITIVE.contains(&s(&m0, "agg")) && !super::slice::truthy(&m0["show"]);
    let vals: Vec<Option<f64>> =
        axis.iter().map(|k| num_of(cell(d, &[k.as_str()], &[]).and_then(|v| v.first())).or(additive.then_some(0.))).collect();
    let vmax = vals.iter().flatten().cloned().fold(0., f64::max);
    // 縦の目盛り: 左は書式の縦軸の範囲（topOf・lowOf）・右は 0 からのきりの良い最大（niceMax）
    let (lo, max) = if right { (0., nice_max(vmax)) } else { value_range(&panel["fmt"], vmax) };
    let y_of = |v: f64| trend_y(&layout, lo, max, right, v);
    let fr: &[f32] = if ih + grow >= 110. {
        &[0., 0.25, 0.5, 0.75, 1.]
    } else if ih + grow >= 54. {
        &[0., 0.5, 1.]
    } else {
        &[0., 1.]
    };
    let (nf, lf) = (panel_fmt(&panel["fmt"]), label_fmt(&panel["fmt"], &m0));
    let ticks = fr.iter().map(|f| (*f, nf.nf(lo + (max - lo) * *f as f64))).collect();
    let every = n.div_ceil(((iw / if rot > 0 { 18. } else { 70. }).floor() as usize).max(4)).max(1);
    let slot = iw / n as f32;
    let widest = vals.iter().flatten().filter(|v| **v != 0.).map(|v| js_len(&nf.nf(*v)) as f32 * 6.2 + 4.).fold(0., f32::max);
    let thin = ((widest / slot).ceil() as usize).max(1);
    let texts: Vec<String> = vals.iter().map(|v| v.map(|v| lf.nf(v)).unwrap_or_default()).collect();
    // 棒の中の値の札（数値ラベルが棒の中か両方: 棒の形で、棒が 16px 以上あり、字が棒の幅に入る日）
    let insides: Vec<String> = vals
        .iter()
        .zip(&texts)
        .map(|(v, t)| {
            let x = v.unwrap_or(0.);
            let fits = mark == Mark::Bar && inside && x != 0. && pt + ih - y_of(x) >= 16. && bw >= js_len(t) as f32 * 6.2 + 2.;
            if fits {
                t.clone()
            } else {
                String::new()
            }
        })
        .collect();
    // 値の札の置き場: 棒は頭の上（間引いた日・0 の日・棒の中に書けた日〈両方でも同じ数を 2 つ書かない〉は出さず、
    // 描く所を出る・置いた札と重なる札も出さない: labelAt）・線と面は点と線の脚を避けて置く（line_labels）
    let spots: Vec<Option<(f32, f32)>> = if !strong {
        vec![None; n]
    } else if mark == Mark::Bar {
        let mut placed: Vec<(f32, f32, f32, f32)> = Vec::new();
        vals.iter()
            .enumerate()
            .map(|(i, v)| {
                let v = v.filter(|v| *v != 0. && i % thin == 0 && insides[i].is_empty())?;
                let (cx, by) = (layout.x(i, n), y_of(v) - 5.);
                let lw = js_len(&texts[i]) as f32 * 6.4 + 4.;
                let b = (cx - lw / 2., cx + lw / 2., by - 11., by + 2.);
                let hit = placed.iter().any(|o| b.0 < o.1 && o.0 < b.1 && b.2 < o.3 && o.2 < b.3);
                (b.0 >= 0. && b.1 <= w && !hit).then(|| {
                    placed.push(b);
                    (cx, by)
                })
            })
            .collect()
    } else {
        let pts: Vec<Option<(f32, f32)>> = vals.iter().enumerate().map(|(i, v)| v.map(|v| (layout.x(i, n), y_of(v)))).collect();
        line_labels(&pts, &texts, thin, pos, w, (pt - 14.).max(1.), pt + ih)
    };
    let days: Vec<Day> = axis
        .iter()
        .zip(&vals)
        .enumerate()
        .map(|(i, (k, v))| {
            let tick = if i % every == 0 { names[i].clone() } else { String::new() };
            let (label, at) = spots[i].map(|p| (texts[i].clone(), p)).unwrap_or_default();
            let (x, inside) = (v.unwrap_or(0.), insides[i].clone());
            let title = format!("{}: {} {}", day_label(d, k, date_axis), s(&m0, "name"), fmt::num(x));
            Day { tick, v: x, gap: v.is_none(), label, at, inside, key: k.clone(), title }
        })
        .collect();
    // 基準線: 描く所（上の空き〜底）の外の線は描かない（refLines）。線は値の札の所で切り（refGaps）、名前は右の外（refNames）
    let mut refs: Vec<RefLine> = ref_lines(&panel["fmt"], y_of).into_iter().filter(|r| r.at >= pt - 0.5 && r.at <= pt + ih + 0.5).collect();
    let boxes: Vec<(f32, f32, f32, f32)> = days
        .iter()
        .filter(|d| !d.label.is_empty())
        .map(|d| {
            let lw = js_len(&d.label) as f32 * 6.4 + 4.;
            (d.at.0 - lw / 2., d.at.0 + lw / 2., d.at.1 - 11., d.at.1 + 2.)
        })
        .collect();
    ref_cut(&mut refs, &boxes, pl, w - pr);
    ref_names(&mut refs, w - pr + name_off);
    Trend { days, max, lo, ticks, refs, empty: false, ..base }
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
        let t = trend(&json!({"source": "work"}), &d, 678., 309., 0.);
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

    /// 横軸の日付の形と字の向き（段 G2c-3c-2。今の画面の tickText・tiltPad・trendTicks）: 札の字は書式の日付の形・
    /// 傾けると下を札の字数の分だけ空け（45° は 1 字 5.5px・90° は 8px）、間引きを詰める（1 札 18px）。
    /// 組んでいる間の目盛りの数は確定後の高さ（grow を足す）で決める（今の画面は確定後の大きさで描いて縮める）。
    #[test]
    fn trend_dates_tilt_like_the_web() {
        assert_eq!(tick_text("2026-10-02", "date", "mdw"), "10/2(金)");
        assert_eq!(tick_text("2026-09-20", "date", "dw"), "20(日)");
        assert_eq!(tick_text("2026-09-20", "date", "ymd"), "2026/9/20");
        assert_eq!(tick_text("2026-09-20", "date", "w"), "日");
        assert_eq!(tick_text("2026-09-20", "date", "ym"), "26/09");
        assert_eq!(tick_text("2026-09-20", "date", ""), "9/20");
        assert_eq!(tick_text("2026-09", "ym", "ymd"), "2026/09");
        assert_eq!(tick_text("2026-09", "ym", "md"), "9月");
        assert_eq!(tick_text("2026-09", "ym", ""), "26/09");
        assert_eq!(tick_text("2026/9", "date", "mdw"), "2026/9", "形に合わない字はそのまま");
        let rots: Vec<u16> = [json!("45"), json!(90), json!("30"), json!(null)].iter().map(|v| x_rot(&json!({"xrot": v}))).collect();
        assert_eq!(rots, [45, 90, 0, 0]);
        assert_eq!(tilt_pad(&["9/20".into(), "10/2(金)".into()], 45), 7. * 5.5);
        assert_eq!(tilt_pad(&["日".into()], 90), 2. * 8., "字数は 2 から");
        assert_eq!(tilt_pad(&["日".into()], 0), 0.);

        let cells: Vec<Value> = (20..=30).map(|d| json!({"c": [], "r": [format!("2026-09-{d}")], "v": [d]})).collect();
        let d = json!({"cells": cells, "dims": {"rows": [{"column": "@workday", "part": ""}], "cols": []}, "measures": [{"agg": "lots"}]});
        let t = trend(&json!({"source": "work", "fmt": {"xdate": "mdw", "xrot": "45"}}), &d, 678., 309., 0.);
        assert_eq!((t.rot, t.layout.pb), (45, 26. + 38.5));
        assert!(t.days.iter().all(|x| !x.tick.is_empty()), "傾けると 1 札 18px なので 11 日すべてに札");
        assert_eq!(t.days[0].tick, "9/20(日)");
        let t = trend(&json!({"source": "work", "fmt": {"xdate": "ymd", "xrot": 90}}), &d, 678., 309., 0.);
        assert_eq!((t.rot, t.layout.pb, t.days[10].tick.as_str()), (90, 26. + 72., "2026/9/30"));
        // 目盛りの数: 描く高さ 102px は 3 本・確定後に 10px 伸びる（112px）なら 5 本
        let p = json!({"source": "work"});
        assert_eq!(trend(&p, &d, 678., 150., 0.).ticks.len(), 3);
        assert_eq!(trend(&p, &d, 678., 150., 10.).ticks.len(), 5);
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
        // 棒の右の値（段 G2c-3c-2）: 1 つの系列は目盛りの代わりに、数値ラベルを付けない形でも灰色で書く。
        // ただし書式で「なし」・系列の数値「出さない」なら書かない（前は書いていた）
        let d = wip_class();
        let ms = arr(&d["measures"]);
        let name = super::super::series::name(ms, &ms[0]);
        let vb = |fm: Value, labels: bool| bars(&json!({"source": "src:wip", "body": {"labels": labels}, "fmt": fm}), &d, 436.).values;
        assert!(vb(json!({}), false), "自動で付けない形でも 1 系列は書く");
        assert!(!vb(json!({"labels": "none"}), true), "なし");
        assert!(!vb(json!({"series": {name.clone(): {"label": "off"}}}), true), "系列の数値を出さない");
        assert!(vb(json!({"series": {name: {"label": "top"}}}), false));
    }

    /// 時の縦棒への書式: 目盛りの最小・最大・補助線を外す・数値ラベルを両方（棒の中は入る日だけ）・基準線（範囲の外は端に留める）・
    /// 系列の数値「出さない」・形を線。
    #[test]
    fn trend_follows_the_chart_format() {
        let cells: Vec<Value> = (20..=30).map(|d| json!({"c": [], "r": [format!("2026-09-{d}")], "v": [d]})).collect();
        let d = json!({"cells": cells, "dims": {"rows": [{"column": "@workday", "part": ""}], "cols": []}, "measures": [{"agg": "lots"}]});
        let fm = json!({"ymin": 10, "ymax": 50, "grid": false, "labels": "both", "refs": [{"value": 30, "label": "目安"}, {"value": 100}]});
        let t = trend(&json!({"source": "work", "fmt": fm}), &d, 678., 309., 0.);
        assert_eq!((t.lo, t.max, t.grid), (10., 50., false));
        assert_eq!(t.ticks.iter().map(|t| t.1.as_str()).collect::<Vec<_>>(), ["10", "20", "30", "40", "50"]);
        // 縦の位置は範囲に留める（今の画面の y も clamp）ので、範囲の外（100）の基準線は上の端に描く
        let refs: Vec<(&str, f32)> = t.refs.iter().map(|r| (r.text.as_str(), r.at)).collect();
        assert_eq!(refs, [("目安 30", 22. + 261. * 0.5), ("100", 22.)]);
        // 数値ラベルが両方: 棒の中に入る日は中だけ（同じ数を上に重ねない。段 G2c-3c-2）・入らない低い棒は上
        assert_eq!((t.days[0].inside.as_str(), t.days[0].label.as_str()), ("20", ""));
        let low = trend(&json!({"source": "work", "fmt": fm}), &d, 678., 100., 0.);
        assert_eq!((low.days[0].inside.as_str(), low.days[0].label.as_str()), ("", "20"));
        assert_eq!(t.y(5.), t.layout.pt + t.layout.ih, "下の端より小さい値は底に留める");
        let ms = arr(&d["measures"]);
        let name = super::super::series::name(ms, &ms[0]);
        let off = json!({"visual": "time", "source": "work", "fmt": {"series": {name.clone(): {"label": "off", "kind": "line"}}}});
        let t = trend(&off, &d, 678., 309., 0.);
        assert!(t.days.iter().all(|x| x.label.is_empty()), "系列の数値を出さない");
        assert_eq!(t.mark, Mark::Line);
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
        let line = |at: f32| RefLine { v: 0., at, color: 0, text: String::new(), tw: 0., segs: Vec::new(), tx: 0., ty: 0. };
        let mut refs = vec![line(105.), line(100.), line(300.)];
        ref_names(&mut refs, 600.);
        assert_eq!(refs.iter().map(|r| (r.tx, r.ty)).collect::<Vec<_>>(), [(600., 117.), (600., 104.), (600., 304.)]);
        let cells: Vec<Value> = (20..=30).map(|d| json!({"c": [], "r": [format!("2026-09-{d}")], "v": [d]})).collect();
        let d = json!({"cells": cells, "dims": {"rows": [{"column": "@workday", "part": ""}], "cols": []}, "measures": [{"agg": "lots"}]});
        let p = |labels: &str| json!({"source": "work", "fmt": {"ymax": 40, "labels": labels, "refs": [{"value": 29, "label": "目安"}]}});
        let t = trend(&p("top"), &d, 678., 309., 0.);
        let (x0, x1) = (t.layout.pl, 678. - t.layout.pr);
        assert!((t.layout.pr - 52.46).abs() < 1e-3 && (t.layout.cut - 12.46).abs() < 1e-3);
        let r = &t.refs[0];
        assert_eq!((r.tx, r.ty), (x1 + 4., r.at + 4.), "名前は描く所の右の外");
        // 線は 27・28 の値の札の所で切れ、どの区間も札の枠を通らない
        assert_eq!(r.segs.len(), 3, "{:?}", r.segs);
        assert_eq!((r.segs[0].0, r.segs[2].1), (x0, x1));
        for d in t.days.iter().filter(|d| !d.label.is_empty() && (d.at.1 - 11. - 1. ..=d.at.1 + 2. + 1.).contains(&r.at)) {
            let lw = js_len(&d.label) as f32 * 6.4 + 4.;
            assert!(r.segs.iter().all(|s| s.1 <= d.at.0 - lw / 2. || s.0 >= d.at.0 + lw / 2.), "{} を横切る", d.label);
        }
        let none = trend(&p("none"), &d, 678., 309., 0.);
        assert_eq!(none.refs[0].segs, [(none.layout.pl, 678. - none.layout.pr)], "値の札が無ければ切らない");
        // 横棒（refLinesX）: 縦の線は棒の右の値の札（保留 216）の所で切る。札の無い所・値を書かない形では切らない
        let fm = json!({"ymax": 1000, "refs": [{"value": 500}]});
        let mut b = bars(&json!({"sort": "desc", "source": "src:wip", "body": {"labels": true}, "fmt": fm}), &wip_class(), 436.);
        let l = bar_layout(678., 436., b.rows.len(), 44., true);
        let i = b.rows.iter().position(|r| r.text == "216").unwrap();
        let mid = l.iw * 0.216 + 6. + (3. * 6.4 + 4.) / 2.;
        b.refs[0].at = mid / l.iw;
        let y = l.pt + l.rh * i as f32 + (l.rh - l.bh) / 2. + l.bh - 2.;
        let bottom = l.pt + l.rh * b.rows.len() as f32;
        assert_eq!(bar_ref_segs(&b, &l), [vec![(l.rt, y - 13.), (y + 4., bottom)]]);
        b.values = false;
        assert_eq!(bar_ref_segs(&b, &l), [vec![(l.rt, bottom)]]);
    }

    /// 系列の形（段 G2c-3c-2。今の画面の trendSeries・trendScale・trendMarks・trendLabels）: 線・面・破線・右の目盛り
    /// （0 からのきりの良い最大・右を 56px 空ける・範囲の外へも留めない）・足し上げない数え方の欠けた日（線を切る）・
    /// 線のラベルは点と線の脚を避けて置く。
    #[test]
    fn trend_draws_lines_like_the_web() {
        let cells: Vec<Value> = (20..=30).map(|d| json!({"c": [], "r": [format!("2026-09-{d}")], "v": [d]})).collect();
        let d = json!({"cells": cells, "dims": {"rows": [{"column": "@workday", "part": ""}], "cols": []}, "measures": [{"agg": "lots"}]});
        let ms = arr(&d["measures"]);
        let name = super::super::series::name(ms, &ms[0]);
        let ser = |f: Value| json!({"visual": "time", "source": "work", "fmt": {"ymax": 100, "series": {name.clone(): f}}});
        let t = trend(&json!({"visual": "time", "source": "work"}), &d, 678., 309., 0.);
        assert_eq!((t.mark, t.dash, t.right, t.layout.pr), (Mark::Bar, false, false, 40.));
        let t = trend(&ser(json!({"kind": "line", "dash": true, "axis": "right"})), &d, 678., 309., 0.);
        assert_eq!((t.mark, t.dash, t.right, t.layout.pr, t.layout.iw), (Mark::Line, true, true, 56., 678. - 44. - 56.));
        assert_eq!((t.lo, t.max), (0., 40.), "右の目盛りは書式の縦軸の範囲（ymax 100）でなく 0 からのきりの良い最大");
        assert_eq!(t.y(30.), t.layout.pt + t.layout.ih * 0.25);
        assert_eq!(t.y(60.), t.layout.pt - t.layout.ih * 0.5, "右の目盛りは範囲の外へも留めない");
        assert!(t.days.iter().all(|x| x.inside.is_empty() && !x.gap));
        assert_eq!(trend(&ser(json!({"kind": "area"})), &d, 678., 309., 0.).mark, Mark::Area);
        // 線のラベル: どの日にも置き、点の真上（-7）か真下（+15）・ほかは横。字の枠は線の脚に掛からない
        let t = trend(&ser(json!({"kind": "line"})), &d, 678., 309., 0.);
        assert!(t.days.iter().all(|x| !x.label.is_empty()));
        assert_eq!(t.days[0].at, (t.layout.x(0, 11), t.y(20.) - 7.));
        let t = trend(&ser(json!({"kind": "line", "label": "below"})), &d, 678., 309., 0.);
        assert_eq!(t.days[0].at, (t.layout.x(0, 11), t.y(20.) + 15.), "書式で下");
        // 足し上げない数え方（平均）の欠けた日は値が無い（0 にしない）。棒でなく線（今の画面の trendSeries）
        let cells: Vec<Value> = (20..=30).filter(|d| *d != 25).map(|d| json!({"c": [], "r": [format!("2026-09-{d}")], "v": [d]})).collect();
        let avg = json!({"cells": cells, "dims": {"rows": [{"column": "@workday", "part": ""}], "cols": []}, "measures": [{"agg": "avg", "column": "重量"}]});
        let t = trend(&json!({"visual": "time", "source": "work"}), &avg, 678., 309., 0.);
        assert_eq!(t.mark, Mark::Line);
        assert_eq!(t.days.iter().map(|x| x.gap).collect::<Vec<_>>(), (20..=30).map(|d| d == 25).collect::<Vec<_>>());
        assert!(t.days[5].label.is_empty());
    }

    /// 線のラベルの置き場（line_labels）と破線の切れ（dash_runs）。
    #[test]
    fn line_labels_and_dashes() {
        let flat = [Some((50., 100.)), Some((100., 100.)), None, Some((150., 100.))];
        let tx: Vec<String> = ["1", "2", "", "3"].iter().map(|s| s.to_string()).collect();
        assert_eq!(line_labels(&flat, &tx, 1, "", 300., 1., 200.), [Some((50., 93.)), Some((100., 93.)), None, Some((150., 93.))]);
        assert_eq!(line_labels(&flat, &tx, 2, "below", 300., 1., 200.), [Some((50., 115.)), None, None, None], "2 本おき・下");
        assert_eq!(line_labels(&flat, &tx, 1, "", 300., 95., 200.)[0], Some((50., 115.)), "上が描く所を出るなら下");
        // 真上を線の脚が通るなら、脚に掛からない所（ここでは真下）
        let steep = [Some((50., 100.)), Some((52., 60.))];
        let tx: Vec<String> = ["1", "2"].iter().map(|s| s.to_string()).collect();
        assert_eq!(line_labels(&steep, &tx, 1, "", 300., 1., 200.)[0], Some((50., 115.)));
        // 縦の線の途中の点は、上も下も脚が通るので点の右上（字の幅の半分 + 6px 右・5px 上）
        let tx3: Vec<String> = ["1", "2", "3"].iter().map(|s| s.to_string()).collect();
        let mid = line_labels(&[Some((50., 40.)), Some((50., 100.)), Some((50., 160.))], &tx3, 1, "", 300., 1., 300.)[1].unwrap();
        assert!((mid.0 - (50. + 10.4 / 2. + 6.)).abs() < 1e-4 && mid.1 == 95., "{mid:?}");
        // 下に決めていれば、真下が脚に掛かるとき下の側の横（右下: 13px 下）。上へ回さない
        let mid = line_labels(&[Some((50., 40.)), Some((50., 100.)), Some((50., 160.))], &tx3, 1, "below", 300., 1., 300.)[1].unwrap();
        assert!((mid.0 - (50. + 10.4 / 2. + 6.)).abs() < 1e-4 && mid.1 == 113., "{mid:?}");
        // 鋭い山は下の側（真下・右下・左下）がどれも脚に掛かるので、反対の側（真上）へ。札を敷いて線の間に入れない
        let peak = [Some((0., 100.)), Some((50., 40.)), Some((100., 100.))];
        assert_eq!(line_labels(&peak, &tx3, 1, "below", 300., 1., 300.)[1], Some((50., 33.)));
        assert_eq!(dash_runs(&[(0., 0.), (20., 0.)], 6., 4.), [vec![(0., 0.), (6., 0.)], vec![(10., 0.), (16., 0.)]]);
        assert_eq!(dash_runs(&[(0., 0.), (4., 0.), (4., 4.)], 6., 4.), [vec![(0., 0.), (4., 0.), (4., 2.)]], "模様は角をまたいで続く");
    }
}

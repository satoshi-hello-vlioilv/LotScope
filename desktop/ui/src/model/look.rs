//! パネルの見せ方（枠）・グラフのスタイル・色の組・テーマ（組む所のデザインのタブ。段 G2c-3a）。今の画面の dashboard-style.js と、
//! dashboard-editor.js の themesHtml・lookHtml・styleHtml・paletteHtml・setTheme・setPcolors、dashboard-panels.js の seriesColors と同じ決まり。
//!
//! - 色の組: カラフル 10 組・単色の濃淡 10 組（濃淡の多くは色相と鮮やかさから作る 6 段）・自分で作る（fmt.palette = custom と fmt.pcolors。10 色まで）
//! - 系列の色: 色の組の色を頭に、残りはデータの種類の系列の色（無ければデータの種類の色を頭に）
//! - 枠（p.frame。前の版の emph も読む）: 9 つ。帯・線・地・影・夜。編集のときは枠の線を編集の枠が上書きする（今の画面の CSS の強さと同じ）
//! - スタイル（fmt.style）: 系列・項目の色で塗った棒と点だけを変える（角丸・グラデーション・枠だけ・淡い塗り・影・太い線）

use super::panel::{s, COLORS};
use super::slice::truthy;
use serde::Serialize;
use serde_json::{json, Value};

/// 字の色（#rrggbb。前後の空白と # の無い形も読む）→ 色（今の画面の DashStyle.hex）。
pub fn hex_of(c: &Value) -> Option<u32> {
    let t = c.as_str()?.trim();
    let t = t.strip_prefix('#').unwrap_or(t);
    (t.len() == 6 && t.chars().all(|ch| ch.is_ascii_hexdigit())).then(|| u32::from_str_radix(t, 16).ok()).flatten()
}

/// 色 → 字（#rrggbb の小文字）。
pub fn hex_text(c: u32) -> String {
    format!("#{c:06x}")
}

fn rgb(c: u32) -> [f64; 3] {
    [(c >> 16 & 0xff) as f64, (c >> 8 & 0xff) as f64, (c & 0xff) as f64]
}

/// 0〜255 の 3 つ → 色（Math.round で丸め、0〜255 に留める）。
fn to_hex(v: [f64; 3]) -> u32 {
    v.iter().fold(0, |a, x| a << 8 | (x.round().clamp(0., 255.) as u32))
}

/// 白の上の小さい字に使う色（今の画面の textInk）: 色相はそのまま、コントラスト（WCAG）が 4.5 以上になるまで濃くする。
pub fn text_ink(c: u32) -> u32 {
    let at = |k: f64| [16, 8, 0].map(|s| (((c >> s) & 0xff) as f64 * k).round());
    let lum = |rgb: [f64; 3]| -> f64 {
        let f = rgb.map(|v| if v / 255. <= 0.04045 { v / 255. / 12.92 } else { ((v / 255. + 0.055) / 1.055).powf(2.4) });
        f[0] * 0.2126 + f[1] * 0.7152 + f[2] * 0.0722
    };
    let mut k = 1.;
    while 1.05 / (lum(at(k)) + 0.05) < 4.5 {
        k -= 0.02;
    }
    at(k).iter().fold(0, |a, v| (a << 8) | *v as u32)
}

/// c を白へ t（0〜1）だけ寄せる（lighten）。
pub fn lighten(c: u32, t: f64) -> u32 {
    let [r, g, b] = rgb(c);
    to_hex([r + (255. - r) * t, g + (255. - g) * t, b + (255. - b) * t])
}

/// 白い字との明るさの比（WCAG のコントラスト）。
pub fn white_contrast(c: u32) -> f64 {
    let lin = |x: f64| if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) };
    let [r, g, b] = rgb(c).map(|x| lin(x / 255.));
    1.05 / (0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05)
}

/// a を t（0〜1）・b を 1−t で混ぜる（CSS の color-mix(in srgb, a t, b)。枠の淡い地・色の地に使う）。
pub fn mix(a: u32, b: u32, t: f64) -> u32 {
    let (x, y) = (rgb(a), rgb(b));
    to_hex([0, 1, 2].map(|i| x[i] * t + y[i] * (1. - t)))
}

/// 2 つの色の見分けやすさ（OKLab の距離。積み上げの隣の段は色合いで見分けるので、明るさの差は 0.3 倍に数える: distinctColors の dist）。
pub fn color_dist(a: u32, b: u32) -> f64 {
    let lab = |c: u32| {
        let v = rgb(c).map(|x| x / 255.).map(|c| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) });
        let l = (0.4122214708 * v[0] + 0.5363325363 * v[1] + 0.0514459929 * v[2]).cbrt();
        let m = (0.2119034982 * v[0] + 0.6806995451 * v[1] + 0.1073969566 * v[2]).cbrt();
        let s = (0.0883024619 * v[0] + 0.2817188376 * v[1] + 0.6299787005 * v[2]).cbrt();
        [
            0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
            1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
            0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
        ]
    };
    let (x, y) = (lab(a), lab(b));
    ((0.3 * (x[0] - y[0])).powi(2) + (x[1] - y[1]).powi(2) + (x[2] - y[2]).powi(2)).sqrt()
}

/// HSL → 色（h 0〜360・s・l 0〜1。今の画面の hsl と同じ式・同じ順の計算）。
pub fn hsl(h: f64, s: f64, l: f64) -> u32 {
    let k = |n: f64| (n + h / 30.) % 12.;
    let a = s * l.min(1. - l);
    let f = |n: f64| l - a * (-1f64).max((k(n) - 3.).min(9. - k(n)).min(1.));
    to_hex([f(0.) * 255., f(8.) * 255., f(4.) * 255.])
}

/// 1 つの色相の濃淡（濃い → 淡い 6 段）。
pub fn ramp(h: f64, s: f64) -> Vec<u32> {
    [0.24, 0.34, 0.45, 0.58, 0.72, 0.85].iter().map(|l| hsl(h, s, *l)).collect()
}

/// 色の組 1 つ（鍵・名前・色・単色の濃淡か）。
pub struct Pal {
    pub key: &'static str,
    pub name: &'static str,
    pub colors: Vec<u32>,
    pub mono: bool,
}

/// 色の組の全部（カラフル → 単色の濃淡の順）。前の版からの組（落ち着いた・はっきり・色覚に配慮・藍・暖色・寒色）は鍵も色もそのまま。
pub fn palettes() -> &'static [Pal] {
    static ALL: std::sync::LazyLock<Vec<Pal>> = std::sync::LazyLock::new(|| {
        let pal = |key, name, colors: Vec<u32>, mono| Pal { key, name, colors, mono };
        vec![
            pal("calm", "落ち着いた", vec![0x3a6db0, 0xc27a1e, 0x159483, 0x7458c4, 0x5d8f1f, 0xb2507f], false),
            pal("vivid", "はっきり", vec![0x2a78d6, 0xeb6834, 0x1baf7a, 0xeda100, 0xe87ba4, 0x008300, 0x6250d6, 0xe34948], false),
            pal("cud", "色覚に配慮", vec![0x0072b2, 0xe69f00, 0x009e73, 0xd55e00, 0xcc79a7, 0x56b4e9], false),
            pal("biz", "ビジネス", vec![0x4472c4, 0xed7d31, 0xa5a5a5, 0xffc000, 0x5b9bd5, 0x70ad47, 0x264478, 0x9e480e], false),
            pal("pastel", "パステル", vec![0x7fa7d6, 0xf2a678, 0x93c47d, 0xf6c85f, 0xb79bd8, 0x76c2c0, 0xe99ab3, 0xb4b48a], false),
            pal("wa", "和の色", vec![0x165e83, 0xeb6101, 0x88a93a, 0xe5a000, 0x745399, 0x00a3af, 0x928c36, 0xb94047], false),
            pal("ocean", "海", vec![0x03396c, 0x0f6fa8, 0x3f9bc9, 0x00a6a6, 0x2ec4b6, 0x8fc8e0], false),
            pal("sunset", "夕焼け", vec![0x3d1c56, 0x7b2d6b, 0xc0392b, 0xe67e22, 0xe9b10f, 0xb9842c], false),
            pal("earth", "大地", vec![0x7a5230, 0xb0844f, 0x5e7c4b, 0x8f8f5a, 0xc98f2e, 0x6b4f3f], false),
            pal("neon", "鮮やか", vec![0xe5006a, 0xf15a07, 0xe8a800, 0x2f74f0, 0x7a2fe0, 0x04b58c], false),
            pal("mono", "藍", vec![0x1f3a5f, 0x2f5583, 0x4a73a6, 0x7395c2, 0xa3bbd9, 0xcbd8ea], true),
            pal("blue", "青", ramp(212., 0.62), true),
            pal("cool", "青緑", vec![0x0f4a46, 0x16706a, 0x23968c, 0x55b8ad, 0x92d3ca, 0xc7e9e3], true),
            pal("green", "緑", ramp(132., 0.42), true),
            pal("olive", "黄緑", ramp(78., 0.45), true),
            pal("gold", "黄", ramp(44., 0.7), true),
            pal("warm", "橙", vec![0x7a2e0e, 0xa8461a, 0xcf6a2c, 0xe3934d, 0xefbb80, 0xf6dcb5], true),
            pal("red", "赤", ramp(358., 0.55), true),
            pal("purple", "紫", ramp(272., 0.38), true),
            pal("gray", "灰", ramp(210., 0.1), true),
        ]
    });
    &ALL
}

/// 自分で作る組の色の数の上限（CUSTOM_MAX）。
pub const CUSTOM_MAX: usize = 10;

/// 書式 → 色の組の色（自分で作った組は fmt.pcolors の読める色。無ければ None＝データの種類の色）。
pub fn palette_of(fm: &Value) -> Option<Vec<u32>> {
    match s(fm, "palette") {
        "custom" => Some(own_colors(fm)).filter(|c| !c.is_empty()),
        k => palettes().iter().find(|p| p.key == k).map(|p| p.colors.clone()),
    }
}

pub fn own_colors(fm: &Value) -> Vec<u32> {
    fm["pcolors"].as_array().map(|a| a.iter().filter_map(hex_of).collect()).unwrap_or_default()
}

/// パネルの系列の色（seriesColors）: 色の組があればその色を頭に、残りはデータの種類の系列の色。無ければデータの種類の色を頭に。
/// 設備ごとに並べた図は、その設備の色を頭に（_facetColor: model::facet が入れる）。
pub fn series_colors(panel: &Value) -> Vec<u32> {
    colors_from(hex_of(&panel["_facetColor"]).map(|c| vec![c]), panel)
}

/// パネルの色の組（並べた図の設備の色を頭に入れない）。
pub fn base_colors(panel: &Value) -> Vec<u32> {
    colors_from(None, panel)
}

fn colors_from(own: Option<Vec<u32>>, panel: &Value) -> Vec<u32> {
    let head = own.or_else(|| palette_of(&panel["fmt"])).unwrap_or_else(|| vec![super::dash::source_color(s(panel, "source"))]);
    let rest: Vec<u32> = COLORS.iter().copied().filter(|c| !head.contains(c)).collect();
    head.into_iter().chain(rest).collect()
}

/// グラフのスタイル（鍵・名前・説明）。
pub const STYLES: [(&str, &str, &str); 7] = [
    ("", "標準", "そのまま塗る"),
    ("round", "角丸", "棒の角を丸める"),
    ("grad", "グラデーション", "上から下へ淡く → 濃く"),
    ("outline", "枠だけ", "淡い塗りと濃い枠"),
    ("soft", "淡い塗り", "色を少し淡くして重なりを見せる"),
    ("shadow", "影", "印の下に影を落とす"),
    ("bold", "太い線", "線を太く・点を大きく"),
];

/// パネルの枠（見せ方。鍵・名前・説明）。
pub const FRAMES: [(&str, &str, &str); 9] = [
    ("card", "標準", "白い面"),
    ("emph", "目立たせる", "淡い藍の地と藍の枠（最初に見る数に）"),
    ("accent", "色の帯", "左に系列の色の帯"),
    ("plain", "枠なし", "地に溶け込む（補う数に）"),
    ("tint", "淡い地", "系列の色をごく淡く敷く"),
    ("top", "上の線", "上に系列の色の太い線"),
    ("float", "浮き", "影で面を浮かせる"),
    ("wash", "色の地", "系列の色のグラデーションを敷く"),
    ("night", "夜", "暗い地に明るい字（目を引く数・大きな画面に）"),
];

/// テーマ（名前・色の組・スタイル・枠）。名前は色の組・枠の名前と重ねない。
pub const THEMES: [(&str, &str, &str, &str); 8] = [
    ("標準", "", "", "card"),
    ("端正", "biz", "round", "top"),
    ("和", "wa", "soft", "tint"),
    ("ナイト", "neon", "grad", "night"),
    ("やさしい", "pastel", "round", "float"),
    ("マリン", "ocean", "grad", "wash"),
    ("アース", "earth", "outline", "accent"),
    ("見分けやすい", "cud", "shadow", "card"),
];

/// 数字の形（鍵・名前・説明）。
pub const KPI_LOOKS: [(&str, &str, &str); 3] = [
    ("num", "数", "大きな数だけ"),
    ("bar", "目標までの棒", "目標に対する達成率を棒で"),
    ("gauge", "メーター", "目標に対する達成率を半円で"),
];

/// パネルの枠（frame。無ければ emph なら目立たせる・ほかは標準）。
pub fn frame_of(panel: &Value) -> &str {
    match s(panel, "frame") {
        "" if truthy(&panel["emph"]) => "emph",
        "" => "card",
        f => f,
    }
}

/// 枠が変える中身の大きさ（幅・高さの差。標準の枠 1・余白 左右 12・上下 8 と比べる）。色の帯は左の余白 10（見ているときは左の枠 5）、
/// 上の線は上の余白 6（見ているときは上の枠 5）。編集のときは枠の線を編集の枠が上書きするので、余白の差だけ。
pub fn body_delta(frame: &str, edit: bool) -> (f32, f32) {
    let bar = if edit { 0. } else { 4. };
    match frame {
        "accent" => (2. - bar, 0.),
        "top" => (0., 2. - bar),
        _ => (0., 0.),
    }
}

/// パネルの見せ方（描く側の枠と、突き合わせの印）: 枠・系列の色の頭（--pc）・スタイル。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Look {
    pub frame: String,
    pub pc: u32,
    pub style: String,
}

/// パネルの見せ方（合わせた表は 1 つ目のまとまりのデータの種類の色）。
pub fn look(panel: &Value) -> Look {
    let pc = if s(panel, "visual") == "board" {
        let mut q = panel.clone();
        q["source"] = panel["groups"][0]["source"].clone();
        series_colors(&q)[0]
    } else {
        series_colors(panel)[0]
    };
    Look { frame: frame_of(panel).to_string(), pc, style: s(&panel["fmt"], "style").to_string() }
}

/* ---- 組む所のデザインのタブ ---- */

/// 札 1 つ（鍵・名前・説明・選んでいるか）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Chip {
    pub key: String,
    pub name: String,
    pub tip: String,
    pub on: bool,
}

/// テーマの札（見本の小さな図: 色・スタイル・枠）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Theme {
    pub name: String,
    pub tip: String,
    pub on: bool,
    pub colors: Vec<u32>,
    pub style: String,
    pub frame: String,
}

/// 色の組の札（見本の色は頭の 6 つ）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PalChip {
    pub key: String,
    pub name: String,
    pub colors: Vec<u32>,
    pub on: bool,
}

/// 色の組のまとまり（カラフル・単色の濃淡）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PalGroup {
    pub name: String,
    pub mono: bool,
    pub chips: Vec<PalChip>,
}

/// 数字の形と目標（目標は棒かメーターのとき。打つ欄の字は描く側の欄）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct KpiLook {
    pub segs: Vec<Chip>,
    /// 目標の欄を出すか・目標が入っているか
    pub target: Option<bool>,
}

/// デザインのタブの見せる値。テーマ・スタイル・色の組はグラフの形のときだけ（数字・表・稼働の形は枠だけ）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Design {
    pub themes: Vec<Theme>,
    pub frames: Vec<Chip>,
    pub kpi: Option<KpiLook>,
    /// スタイルの見本の色（系列の色の頭）
    pub style_color: u32,
    pub styles: Vec<Chip>,
    pub pals: Vec<PalGroup>,
    /// 自分の色の並び（自分で作る組を選んでいるとき）
    pub own: Option<Vec<u32>>,
}

fn chips(list: &[(&str, &str, &str)], cur: &str) -> Vec<Chip> {
    list.iter().map(|(k, n, t)| Chip { key: k.to_string(), name: n.to_string(), tip: t.to_string(), on: *k == cur }).collect()
}

/// デザインのタブ（chartish … グラフのスタイルと色の組を選べる形）。
pub fn design(p: &Value, chartish: bool) -> Design {
    let fm = &p["fmt"];
    let frame = frame_of(p);
    let src = super::dash::source_color(s(p, "source"));
    let by_source: Vec<u32> = std::iter::once(src).chain(COLORS.iter().copied().filter(|c| *c != src)).collect();
    let name_of = |list: &[(&str, &str, &str)], k: &str| list.iter().find(|x| x.0 == k).map(|x| x.1).unwrap_or("").to_string();
    let themes = if chartish {
        THEMES
            .iter()
            .map(|(n, pal, sty, fr)| Theme {
                name: n.to_string(),
                tip: format!(
                    "見せ方「{}」・スタイル「{}」・色の組「{}」",
                    name_of(&FRAMES, fr),
                    name_of(&STYLES, sty),
                    palettes().iter().find(|x| x.key == *pal).map(|x| x.name).unwrap_or("データの種類")
                ),
                on: s(fm, "palette") == *pal && s(fm, "style") == *sty && frame == *fr,
                colors: palettes().iter().find(|x| x.key == *pal).map(|x| x.colors.clone()).unwrap_or_else(|| by_source.clone()),
                style: sty.to_string(),
                frame: fr.to_string(),
            })
            .collect()
    } else {
        Vec::new()
    };
    let kpi = (s(p, "visual") == "kpi").then(|| {
        let cur = match s(fm, "kpi") {
            "" => "num",
            k => k,
        };
        KpiLook { segs: chips(&KPI_LOOKS, cur), target: matches!(cur, "bar" | "gauge").then(|| truthy(&fm["target"])) }
    });
    let cur = s(fm, "palette");
    let chip = |k: &str, n: &str, cs: &[u32]| PalChip {
        key: k.into(),
        name: n.into(),
        colors: cs.iter().take(6).copied().collect(),
        on: cur == k,
    };
    let group = |mono: bool| palettes().iter().filter(move |x| x.mono == mono).map(|x| chip(x.key, x.name, &x.colors)).collect::<Vec<_>>();
    let own = own_colors(fm);
    let mut colorful: Vec<PalChip> = vec![chip("", "データの種類", &by_source)];
    colorful.extend(group(false));
    colorful.push(chip("custom", "自分の色", if own.is_empty() { &[0xc9d4de] } else { &own }));
    Design {
        themes,
        frames: chips(&FRAMES, frame),
        kpi,
        style_color: series_colors(p)[0],
        styles: if chartish { chips(&STYLES, s(fm, "style")) } else { Vec::new() },
        pals: if chartish {
            vec![
                PalGroup { name: "カラフル".into(), mono: false, chips: colorful },
                PalGroup { name: "単色の濃淡".into(), mono: true, chips: group(true) },
            ]
        } else {
            Vec::new()
        },
        own: (chartish && cur == "custom").then_some(own),
    }
}

/// 書式の鍵を 1 つ決める（setFmt: 空・null と、補助線の true は消す。書式が空になれば fmt ごと消す）。
pub fn set_fmt(p: &mut Value, k: &str, v: Value) {
    let mut fm = p["fmt"].as_object().cloned().unwrap_or_default();
    if v.is_null() || v.as_str() == Some("") || (k == "grid" && v == json!(true)) {
        fm.remove(k);
    } else {
        fm.insert(k.into(), v);
    }
    put_fmt(p, fm);
}

fn put_fmt(p: &mut Value, fm: serde_json::Map<String, Value>) {
    if let Some(o) = p.as_object_mut() {
        if fm.is_empty() {
            o.remove("fmt");
        } else {
            o.insert("fmt".into(), Value::Object(fm));
        }
    }
}

/// 枠を決める（標準は frame を消す。emph は枠が目立たせるのときだけ true）。
pub fn set_frame(p: &mut Value, k: &str) {
    if let Some(o) = p.as_object_mut() {
        if k == "card" {
            o.remove("frame");
        } else {
            o.insert("frame".into(), json!(k));
        }
        o.insert("emph".into(), json!(k == "emph"));
    }
}

/// テーマを当てる（色の組・スタイル・枠を一度に。自分の色は消す）。
pub fn set_theme(p: &mut Value, i: usize) {
    let Some((_, pal, sty, fr)) = THEMES.get(i) else { return };
    let mut fm = p["fmt"].as_object().cloned().unwrap_or_default();
    fm.remove("pcolors");
    for (k, v) in [("palette", pal), ("style", sty)] {
        if v.is_empty() {
            fm.remove(k);
        } else {
            fm.insert(k.into(), json!(v));
        }
    }
    put_fmt(p, fm);
    set_frame(p, fr);
}

/// 色の組を選ぶ（自分の色は、いまの色から始める）。
pub fn set_palette(p: &mut Value, k: &str) {
    if k == "custom" {
        set_own(p, |cs| cs);
        return;
    }
    if let Some(fm) = p["fmt"].as_object_mut() {
        fm.remove("pcolors");
    }
    set_fmt(p, "palette", json!(k));
}

/// 自分の色の並びを変える（無ければ、いま描いている系列の色の頭 6 つから始める。読めない色は外し、10 色まで。空になれば元のまま）。
pub fn set_own(p: &mut Value, f: impl FnOnce(Vec<u32>) -> Vec<u32>) {
    let fm = &p["fmt"];
    let own = own_colors(fm);
    let base = if s(fm, "palette") == "custom" && !own.is_empty() { own } else { series_colors(p).into_iter().take(6).collect() };
    let mut next = f(base.clone());
    next.truncate(CUSTOM_MAX);
    let next = if next.is_empty() { base } else { next };
    let mut fm = p["fmt"].as_object().cloned().unwrap_or_default();
    fm.insert("palette".into(), json!("custom"));
    fm.insert("pcolors".into(), json!(next.iter().map(|c| hex_text(*c)).collect::<Vec<_>>()));
    put_fmt(p, fm);
}

/// 自分の色を 1 つ足す（色相を 47° ずつ回した中ほどの明るさ）。
pub fn own_add(p: &mut Value) {
    set_own(p, |mut cs| {
        cs.push(ramp((cs.len() * 47 % 360) as f64, 0.55)[2]);
        cs
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 線の値の札の字の色: 淡い色は濃く（色相は同じ）・足りている色はそのまま。
    #[test]
    fn text_ink_reads_on_white() {
        assert_eq!(text_ink(0xb5822a), 0x986d23);
        assert_eq!((text_ink(0x33404d), text_ink(0)), (0x33404d, 0));
        assert_ne!(text_ink(0xc9564a), 0xc9564a);
    }

    /// 色の組の色が今の画面（dashboard-style.js の PALETTES。濃淡は hsl から作る）と同じ（node で書き出した字）。
    #[test]
    fn palettes_match_the_web() {
        let want = [
            ("blue", "#173b63 #21538c #2c6eba #518fd6 #8bb5e4 #c1d7f0"),
            ("green", "#23572e #327b41 #43a356 #67c179 #9ad6a6 #c9e9cf"),
            ("olive", "#485922 #667e30 #87a63f #a7c464 #c4d897 #e0eac8"),
            ("gold", "#685112 #93731a #c39822 #dfb749 #eacf86 #f4e5be"),
            ("red", "#5f1c1e #86272a #b23438 #cf595d #df9093 #eec4c5"),
            ("purple", "#3f2654 #593678 #76479e #976bbd #b99cd3 #dacae7"),
            ("gray", "#373d43 #4e575f #67737e #89949f #b0b8bf #d5d9dd"),
        ];
        for (k, cs) in want {
            let p = palettes().iter().find(|x| x.key == k).unwrap();
            assert_eq!(p.colors.iter().map(|c| hex_text(*c)).collect::<Vec<_>>().join(" "), cs, "{k}");
        }
        assert_eq!(palettes().len(), 20);
        assert_eq!(hex_text(lighten(0x3a6db0, 0.42)), "#8daad1");
        // color-mix(in srgb, a t, b)（枠の淡い地・色の地）
        assert_eq!(
            (mix(0xff0000, 0x0000ff, 0.25), mix(0x2c6eba, 0xffffff, 1.), mix(0x2c6eba, 0xffffff, 0.)),
            (0x4000bf, 0x2c6eba, 0xffffff)
        );
    }

    /// 系列の色・枠・テーマ・自分の色の決まり。
    #[test]
    fn colors_frames_and_themes() {
        let p = json!({"source": "lot", "fmt": {"palette": "cud"}});
        let cs = series_colors(&p);
        assert_eq!(&cs[..6], &[0x0072b2, 0xe69f00, 0x009e73, 0xd55e00, 0xcc79a7, 0x56b4e9]);
        assert_eq!(cs.len(), 6 + COLORS.len());
        let src = series_colors(&json!({"source": "work"}));
        assert_eq!(src[0], super::super::dash::source_color("work"));
        assert_eq!(src.len(), COLORS.len() + usize::from(!COLORS.contains(&src[0])));
        assert_eq!(palette_of(&json!({"palette": "custom", "pcolors": ["#zz0000", " 123ABC "]})), Some(vec![0x123abc]));
        assert_eq!(palette_of(&json!({"palette": "custom", "pcolors": []})), None);
        assert_eq!(
            (frame_of(&json!({"emph": true})), frame_of(&json!({"frame": "night", "emph": true})), frame_of(&json!({}))),
            ("emph", "night", "card")
        );
        let mut q = json!({"fmt": {"pcolors": ["#111111"], "digits": 1}});
        set_theme(&mut q, 3);
        assert_eq!(q, json!({"fmt": {"digits": 1, "palette": "neon", "style": "grad"}, "frame": "night", "emph": false}));
        set_theme(&mut q, 0);
        assert_eq!(q, json!({"fmt": {"digits": 1}, "emph": false}));
        set_frame(&mut q, "emph");
        assert_eq!((frame_of(&q), q["frame"].as_str()), ("emph", Some("emph")));
        let mut o = json!({"source": "lot"});
        set_palette(&mut o, "custom");
        assert_eq!(o["fmt"]["pcolors"].as_array().unwrap().len(), 6);
        assert_eq!(o["fmt"]["pcolors"][0], json!(hex_text(super::super::dash::source_color("lot"))));
        for _ in 0..6 {
            own_add(&mut o);
        }
        assert_eq!(o["fmt"]["pcolors"].as_array().unwrap().len(), CUSTOM_MAX);
        assert_eq!(o["fmt"]["pcolors"][6], json!(hex_text(ramp(282., 0.55)[2]))); // 7 色目の色相は 6×47 mod 360
        set_own(&mut o, |_| Vec::new());
        assert_eq!(o["fmt"]["pcolors"].as_array().unwrap().len(), CUSTOM_MAX);
        set_palette(&mut o, "");
        assert_eq!(o.get("fmt"), None);
        set_fmt(&mut o, "grid", json!(true));
        assert_eq!(o.get("fmt"), None);
        assert_eq!((body_delta("accent", false), body_delta("top", true), body_delta("night", false)), ((-2., 0.), (0., 2.), (0., 0.)));
    }

    /// デザインのタブ: グラフの形でなければ枠だけ・数字は形の札と目標・自分の色の札は組の終わり。
    #[test]
    fn design_tab() {
        let d = design(&json!({"visual": "kpi", "source": "lot", "fmt": {"kpi": "bar"}}), false);
        assert!(d.themes.is_empty() && d.styles.is_empty() && d.pals.is_empty() && d.own.is_none());
        assert_eq!(d.frames.iter().filter(|c| c.on).map(|c| c.key.as_str()).collect::<Vec<_>>(), ["card"]);
        let k = d.kpi.unwrap();
        assert_eq!((k.segs.iter().position(|c| c.on), k.target), (Some(1), Some(false)));
        let d = design(&json!({"visual": "bar", "source": "lot", "frame": "top", "fmt": {"palette": "biz", "style": "round"}}), true);
        assert_eq!(d.themes.iter().map(|t| t.on).collect::<Vec<_>>(), [false, true, false, false, false, false, false, false]);
        assert_eq!(d.pals[0].chips.last().map(|c| (c.key.as_str(), c.colors.clone())), Some(("custom", vec![0xc9d4de])));
        assert_eq!((d.pals[0].chips.len(), d.pals[1].chips.len()), (12, 10));
        assert_eq!(d.style_color, 0x4472c4);
    }
}

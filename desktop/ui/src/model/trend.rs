//! 時の縦棒（time）の見せる値（段 G2c-4b-1。前は panel.rs の中で 1 つ目の値の 1 系列だけを描いた）。今の画面の lotlist-pivot-charts.js の
//! trendChart（trendSeries・trendLayout・trendScale・trendAxes・trendMarks・trendLabels・trendTicks・trendLegend）と同じ決まりで、
//! 系列の並び（列の段があれば列の葉ごとの系列〈1 つ目の値が足し上げる数え方なら積み上げ・ほかは線〉と、2 つ目からの値の全体の線〈右の目盛り〉。
//! 列の段が無ければ値ごとの系列）から、描く物の並び（印・字・凡例）を今の画面の SVG の並びで決める。描く側（view::panel の trend）は
//! 並びのとおりに描くだけ（見せる値の書き出し〈vm_dump〉も同じ並びを今の画面の DOM と突き合わせる）。

use super::panel::{
    arr, axis_fs, cat_colors_in, cell, extent, fixed_range, frac_of, is_pct, is_time_dim, js_len, js_sort, label, label_fmt, label_mode,
    nice_max, num_of, panel_fmt, ref_cut, ref_lines, ref_names, ref_pad, s, signed_scale, value_range, RefLine,
};
use super::screen::Measure;
use super::{fmt, look, series};
use serde_json::Value;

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

/// 日の札（今の画面の lab: at 段目の札があればそれ・日付は「2026/09/21(月)」）。
fn day_label(d: &Value, at: usize, k: &str, date: bool) -> String {
    use chrono::{Datelike, NaiveDate};
    if let Some(l) = d["labels"][at][k].as_str() {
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

/// 日の並び: データのある最初の日から最後の日まで 1 日ずつ。長ければ新しい方の 2000 日（1900/1/1 のような打ち間違いが 1 つあっても、
/// いまの日付は残る。前は古い方から数えて、いちばん新しい日が消えた）。
pub(super) fn day_axis(keys: &[String]) -> Vec<String> {
    use chrono::NaiveDate;
    let (Some(a), Some(b)) = (keys.first(), keys.last()) else { return Vec::new() };
    let p = |t: &str| NaiveDate::parse_from_str(t, "%Y-%m-%d").ok();
    match (p(a), p(b)) {
        (Some(a), Some(end)) => {
            let mut out = Vec::new();
            let mut t = a.max(end - chrono::Duration::days(1999));
            while t <= end {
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

/// 項目の軸の字の置き方（今の画面の catAxis）: 棒の幅に入れば 1 段・2 段（高い図は 3 段）まで折って入るなら折る・入らなければ斜め 35°
/// （書式で向きを決めたときはその向き）で、下の余白と左の端に入る長さまで「…」で切り、平らに並ぶ字の間が狭ければ間引く。
pub(super) struct CatAxis {
    /// 下の余白に足す高さ
    pub extra: f32,
    pub rot: u16,
    /// 何本おきに書くか（1 なら全部）
    pub every: usize,
    /// 刻みごとの字（間引いた刻みは空・折った字は改行でつなぐ）
    pub ticks: Vec<String>,
}

/// 幅 w に入る名前（今の画面の fitW）: 入ればそのまま・入らなければ入る所までで「…」。
pub(super) fn fit_w(t: &str, w: f32, px: f32, bold: bool, measure: Measure) -> String {
    if measure(t, px, bold) <= w {
        return t.to_string();
    }
    let cs: Vec<char> = t.chars().collect();
    let cut = |k: usize| cs[..k].iter().collect::<String>() + "…";
    let (mut lo, mut hi) = (1, cs.len().saturating_sub(1).max(1));
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if measure(&cut(mid), px, bold) <= w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    cut(lo.min(cs.len()))
}

/// 幅 w で折る（今の画面の wrapN。lines 段まで・最後の段は残り全部）。切れ目の字（空白・中黒・線・かっこ）があればそこで折る。
pub(super) fn wrap_n(t: &str, w: f32, lines: usize, px: f32, measure: Measure) -> Vec<String> {
    let mut cs: Vec<char> = t.chars().collect();
    let mut out: Vec<String> = Vec::new();
    while out.len() + 1 < lines && !cs.is_empty() {
        let mut k = cs.len();
        while k > 1 && measure(&cs[..k].iter().collect::<String>(), px, false) > w {
            k -= 1;
        }
        if k >= cs.len() {
            break;
        }
        let open = |c: char| matches!(c, '（' | '(');
        let brk =
            (0..k).rev().find(|&i| i as f32 >= k as f32 * 0.4 && (cs[i].is_whitespace() || open(cs[i]) || "・･-_/〜".contains(cs[i])));
        if let Some(b) = brk.filter(|b| *b > 0) {
            k = if open(cs[b]) { b } else { b + 1 };
        }
        out.push(cs[..k].iter().collect::<String>().trim_end().to_string());
        cs = cs[k..].iter().collect::<String>().trim_start().chars().collect();
    }
    if !cs.is_empty() {
        out.push(cs.into_iter().collect());
    }
    out
}

/// starts … 上の段の帯の始め（縦棒の設備 → 日付。間引きは帯ごとに数え始める: 今の画面の bandTicks）。無ければ空。
#[allow(clippy::too_many_arguments)]
pub(super) fn cat_axis(names: &[String], pl: f32, iw: f32, h: f32, px: f32, rot: u16, starts: &[usize], measure: Measure) -> CatAxis {
    let gw = iw / names.len().max(1) as f32;
    let slot = gw - 6.;
    let need = names.iter().map(|t| measure(t, px, false)).fold(0., f32::max);
    if rot == 0 && need <= slot {
        return CatAxis { extra: 0., rot: 0, every: 1, ticks: names.to_vec() };
    }
    if rot == 0 && slot >= 40. {
        for k in 2..=if h >= 200. { 3 } else { 2 } {
            let ls: Vec<Vec<String>> = names.iter().map(|t| wrap_n(t, slot, k, px, measure)).collect();
            if ls.iter().all(|l| l.len() <= k && l.last().is_none_or(|t| measure(t, px, false) <= slot)) {
                let rows = ls.iter().map(Vec::len).max().unwrap_or(1).max(1);
                return CatAxis {
                    extra: (px + 2.) * (rows - 1) as f32,
                    rot: 0,
                    every: 1,
                    ticks: ls.iter().map(|l| l.join("\n")).collect(),
                };
            }
        }
    }
    let deg = if rot > 0 { rot } else { 35 };
    let (sn, cs) = (deg as f32).to_radians().sin_cos();
    let room = (h * 0.42).clamp(40., 170.);
    let l = ((room - 12. - px * cs) / sn).min(need).max(px * 2.);
    let every = ((px + 2.) / (gw * sn).max(0.01)).ceil().max(1.) as usize;
    // 左の端: 字の上の端は傾きの分だけ左へ出る（px × sin）。図の左の端を越えない長さまで
    let room_at = |i: usize| {
        let x = pl + gw * (i as f32 + 0.5);
        if cs > 0.01 {
            l.min((x + 3. - px * sn - 1.) / cs - 1.)
        } else {
            l
        }
    };
    let shown = band_ticks(names.len(), every, starts);
    let ticks = names.iter().enumerate().map(|(i, t)| if shown[i] { fit_w(t, room_at(i), px, false, measure) } else { String::new() });
    CatAxis { extra: ((8. + l * sn + px * cs + 2.).ceil() - 24.).max(0.), rot: deg, every, ticks: ticks.collect() }
}

/// 切れない置き方を探す cat_axis（(x0, x1) … 図の左と右の端）。切れる間は、図の左を空ける → 段の区切りを詰める → 字の場所を高くする。
/// 返すのは、新しい左の端と置き方。
pub(super) fn roomy_axis(
    names: &[String],
    (x0, x1): (f32, f32),
    (h, px): (f32, f32),
    rot: u16,
    starts: &[usize],
    measure: Measure,
) -> (f32, CatAxis) {
    let cut = |a: &CatAxis| a.ticks.iter().filter(|t| t.ends_with('…')).count();
    let mut best = (x0, cat_axis(names, x0, x1 - x0, h, px, rot, starts, measure));
    let tight: Vec<String> = names.iter().map(|t| t.replace(" / ", "/")).collect();
    for (names, h) in [(names, h), (&tight[..], h), (&tight[..], h * 1.35)] {
        for more in [0., 12., 24., 36., 48.] {
            if cut(&best.1) == 0 {
                return best;
            }
            let next = cat_axis(names, x0 + more, x1 - x0 - more, h, px, rot, starts, measure);
            if cut(&next) < cut(&best.1) {
                best = (x0 + more, next);
            }
        }
    }
    best
}

/// 書く刻み: 帯ごとに数え始めて every おき（次の帯の頭に近すぎる所と、前の帯が短くて近すぎる頭は書かない）。
fn band_ticks(n: usize, every: usize, starts: &[usize]) -> Vec<bool> {
    let mut out = vec![false; n];
    let mut last: Option<usize> = None;
    let starts = if starts.is_empty() { &[0] } else { starts };
    for (q, &from) in starts.iter().enumerate() {
        let next = starts.get(q + 1).copied();
        for i in (from..next.unwrap_or(n)).step_by(every) {
            if last.is_none_or(|l| i - l >= every) && (i == from || next.is_none_or(|e| e - i >= every)) {
                out[i] = true;
                last = Some(i);
            }
        }
    }
    out
}

/// 縦の目盛りの割合（axisFr）: 描く所の高さで 5・3・2 本。
/// whole … 値がどれも整数の図の上の端（whole_top）。4 等分では 1.5 本・4.5 本になる上の端は、整数になる刻みで。
/// 等分の割合（1〜5 等分）。
pub(super) const EVEN: [&[f32]; 5] =
    [&[0., 1.], &[0., 0.5, 1.], &[0., 1. / 3., 2. / 3., 1.], &[0., 0.25, 0.5, 0.75, 1.], &[0., 0.2, 0.4, 0.6, 0.8, 1.]];
pub(super) fn fr_of(ih: f32, whole: f64) -> &'static [f32] {
    // 整数だけの図は、上の端を割り切れる数で分ける（4 等分では 1.5 本・2.5 本になった）
    let parts: &[usize] = match ih {
        h if h >= 110. => &[4, 5, 3, 2, 1],
        h if h >= 54. => &[2, 1],
        _ => &[1],
    };
    if let Some(k) = parts.iter().find(|k| whole > 0. && whole % **k as f64 == 0.) {
        return EVEN[k - 1];
    }
    match ih {
        h if h >= 110. => &[0., 0.25, 0.5, 0.75, 1.],
        h if h >= 54. => &[0., 0.5, 1.],
        _ => &[0., 1.],
    }
}

/// 値がどれも整数で 0 から始まる目盛りなら、その上の端。ほかは 0（今の画面の wholeTop）。
pub(super) fn whole_top(vals: impl IntoIterator<Item = f64>, max: f64, lo: f64) -> f64 {
    if lo == 0. && vals.into_iter().all(|v| v.fract() == 0.) {
        max
    } else {
        0.
    }
}

/// 縦の目盛りの字（割合 f の所の値）。
pub(super) fn head_fmt(nf: &fmt::Fm, lo: f64, max: f64, f: f32) -> String {
    nf.tag(lo + (max - lo) * f as f64)
}

/// 棒の中に入る字か（字数 × 6.2 + 2 が棒の幅まで）。
pub(super) fn in_fit(t: &str, bw: f32) -> bool {
    bw >= js_len(t) as f32 * 6.2 + 2.
}

/// 月の境目の線の x と、月の名前（今の画面の trendTicks の後半）。名前は描く所（左右の目盛りの内側）に収める。
fn month_bands(axis: &[String], l: &TrendLayout, w: f32) -> (Vec<f32>, Vec<(f32, String)>) {
    let n = axis.len();
    let ym = |i: usize| axis[i].get(..7).unwrap_or(&axis[i]);
    let (mut seps, mut names, mut from) = (Vec::new(), Vec::new(), 0);
    for i in 0..n {
        if i + 1 < n && ym(i + 1) == ym(i) {
            continue;
        }
        if i + 1 < n {
            seps.push((l.x(i, n) + l.x(i + 1, n)) / 2.);
        }
        let k = ym(i);
        let name = format!("{}年{}月", k.get(..4).unwrap_or(k), k.get(5..).and_then(|m| m.parse::<u32>().ok()).unwrap_or(0));
        names.push(((l.x(from, n) + l.x(i, n)) / 2., name));
        from = i + 1;
    }
    (seps, spread(names, (l.pl, w - l.pr)))
}

/// 月の名前を、重ならないように置く: 描く所に収め、隣と重なるなら短い字（24/4）にし、それでも重なる名は出さない
/// （月が 30 も並ぶと、名前が全部重なって読めなかった）。
fn spread(names: Vec<(f32, String)>, (left, right): (f32, f32)) -> Vec<(f32, String)> {
    let half = |t: &str| js_len(t) as f32 * 6.;
    let put = |(x, t): &(f32, String)| (x.max(left + half(t)).min(right - half(t)), t.clone());
    let near = |a: &(f32, String), b: &(f32, String), px: f32| b.0 - a.0 < (half(&a.1) + half(&b.1)) * px / 6. + 2.;
    let full: Vec<_> = names.iter().map(put).collect();
    if !full.windows(2).any(|p| near(&p[0], &p[1], 5.)) {
        return full;
    }
    let brief = |t: &str| t.get(2..).unwrap_or(t).replace('年', "/").replace('月', "");
    let mut out: Vec<(f32, String)> = Vec::new();
    for (x, t) in names {
        let one = put(&(x, brief(&t)));
        // 数字は全角の半分の幅
        if out.last().is_none_or(|a| !near(a, &one, 3.6)) {
            out.push(one);
        }
    }
    out
}

/// 系列の形（今の画面の trendSeries の kind: bar・stack・line・area・sarea）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mark {
    Bar,
    Stack,
    Line,
    Area,
    Sarea,
}

/// 系列（今の画面の trendSeries の 1 つ）。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Ser {
    pub name: String,
    pub color: u32,
    pub mark: Mark,
    /// 右の目盛りか
    pub right: bool,
    /// 積む系列か（列の段の系列で、1 つ目の値が足し上げる数え方: stackd）・2 つ目からの値の全体の線か（extra）
    pub stacked: bool,
    pub extra: bool,
    /// 線を破線にするか（系列の書式）
    pub dash: bool,
    /// 列の段の葉の鍵（全体の系列は空）と値の番号
    pub c: Vec<String>,
    pub j: usize,
    /// 日ごとの値（値の無い日は None。足し上げる数え方の無い日は 0）
    pub v: Vec<Option<f64>>,
}

/// 明細の鍵（今の画面の data-dr の {r, c, m}）。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Key {
    pub r: Vec<String>,
    pub c: Vec<String>,
    pub m: usize,
}

/// 描く印（今の画面の SVG の並び）。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub enum Shape {
    /// 棒（積み上げの 1 段も）: 左上・幅・高さ・色・不透明度・明細の鍵・題・スタイルを当てるか（色が系列の色のときだけ: 今の画面の ST.apply は
    /// 系列の色〈ctx.colors〉で塗った印だけに当てる。列の種類の色・全体の線の墨には当てない）
    Rect { x: f32, y: f32, w: f32, h: f32, color: u32, op: f32, key: Option<Key>, title: String, styled: bool },
    /// 面（点の並びで囲む。title … 積み上げ面の層の名。ほかの面は空）
    Fill { pts: Vec<(f32, f32)>, color: u32, op: f32, title: String },
    /// 線（値の無い日で切った 1 本。破線・白い縁〈積み上げに重ねる全体の線〉・スタイルを当てるか〈太い線は 3.6〉）
    Line { pts: Vec<(f32, f32)>, color: u32, width: f32, dash: bool, halo: bool, styled: bool },
    /// 点（形は DotForm）
    Dot { x: f32, y: f32, r: f32, color: u32, form: DotForm, key: Option<Key>, title: String },
}

/// 線の点の形（丸は白の地に系列の色の縁・四角と三角は系列の色で塗る）。線が 5 本以上なら 4 本ごとに替える
/// （11 台の線が、近い色だけで分かれていた。今の画面の dotOf・dotMark）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum DotForm {
    Round,
    Square,
    Tri,
    /// 系列の色で塗った丸（ロリポップの点）
    Full,
}

impl DotForm {
    fn of(k: usize) -> Self {
        [DotForm::Round, DotForm::Square, DotForm::Tri][k / 4 % 3]
    }
}

/// 値の札: 字の真ん中の x・字の下の線の y・字の色（None は値の字の色）・棒の中の字か（白い字）。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Text {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub color: Option<u32>,
    pub inside: bool,
    /// 線を避けられないときに字の下に敷く白い札（今の画面の labelAt の plate）
    pub plate: bool,
}

/// 合わせたデータの値の短い名（今の画面の shortNames）: 目標・実績・差・達成率・データの名（「実績の実績本数」→「実績」）。
/// 同じ名になる物は元の名のまま → (元の名, 短い名)。
pub fn short_names(p: &Value, ms: &[Value]) -> Vec<(String, String)> {
    let one = |m: &Value| {
        let name = series::name(ms, m);
        let own = |i: u64| !s(&p["link"]["sides"][i as usize], "title").is_empty();
        match m["role"].as_str() {
            Some("target") => "目標".into(),
            Some("actual") => "実績".into(),
            Some("diff") => "差".into(),
            Some("rate") => "達成率".into(),
            Some("") if !m["side"].as_u64().is_some_and(own) => name.split('の').next().unwrap_or_default().to_string(),
            _ => name,
        }
    };
    let xs: Vec<String> = ms.iter().map(one).collect();
    let alone = |x: &String| xs.iter().filter(|y| *y == x).count() == 1;
    ms.iter().zip(&xs).map(|(m, x)| (series::name(ms, m), x)).map(|(n, x)| (n.clone(), if alone(x) { x.clone() } else { n })).collect()
}

/// 目標と実績が同じ物を数えているか（sameTail。「目標：実績の実績本数」と「実績：実績の実績本数」は、役割だけが違う）。
pub fn same_tail(ms: &[Value]) -> bool {
    let xs: Vec<String> = ms.iter().filter(|m| matches!(s(m, "role"), "target" | "actual")).map(|m| series::name(ms, m)).collect();
    let tail = |x: &String| x.split_once('：').map_or(x.as_str(), |t| t.1).trim_end_matches("（積み上げ）").to_string();
    xs.len() > 1 && xs.iter().all(|x| tail(x) == tail(&xs[0]))
}

/// 1 段に入りきらない凡例（合わせたデータの図。今の画面の fitLegend）: まず短い名に替え、それでも入らなければ
/// 名前の途中で切らず、入る所まで出して「ほか N」。
/// brief … 入っても短い名にする（same_tail）。
/// 1 段に入らない凡例を、most 段までに分ける（最後の段に入りきらない分は fit_legend で「ほか N」に）。
pub(super) fn wrap_legend(legend: Vec<Leg>, w: f32, most: usize, measure: Measure) -> Vec<Vec<Leg>> {
    let mut rows: Vec<Vec<Leg>> = Vec::new();
    let mut x = 0.;
    for l in legend {
        let own = (measure)(&l.name, 12., false).ceil() + 17.;
        let full = rows.len() >= most;
        match rows.last_mut() {
            Some(row) if x + own <= w || full => row.push(l),
            _ => {
                x = 0.;
                rows.push(vec![l]);
            }
        }
        x += own + 12.;
    }
    // 最後の 1 つだけが次の段に落ちるときは、間を詰めて 1 段に収める。それでも入らなければ、前の段から 1 つ送る（1 つだけの段は見落とす）
    if rows.last().is_some_and(|r| rows.len() > 1 && r.len() == 1) {
        let all: Vec<Leg> = rows.iter().flatten().cloned().collect();
        if rows.len() == 2 && tight_w(&all, 6., measure) <= w {
            return vec![all];
        }
        let k = rows.len() - 2;
        let n = rows[k].len();
        if n > 2 {
            let moved = rows[k].split_off(n - 1);
            rows[k + 1].splice(0..0, moved);
        }
    }
    if let Some(row) = rows.last_mut() {
        fit_legend(row, w, measure, &[], false);
    }
    rows
}

/// 詰めた形（印と字の間 3・線の印 11・項目の間 gap）の凡例 1 段の幅。
fn tight_w(xs: &[Leg], gap: f32, measure: Measure) -> f32 {
    let one = |x: &Leg| {
        (measure)(&x.name, 12., x.mark == LegMark::Cap).ceil() + if matches!(x.mark, LegMark::Cap | LegMark::More) { 0. } else { 14. }
    };
    xs.iter().map(one).sum::<f32>() + gap * xs.len().saturating_sub(1) as f32
}

pub fn fit_legend(legend: &mut Vec<Leg>, w: f32, measure: Measure, names: &[(String, String)], brief: bool) {
    let wide = |xs: &[Leg]| tight_w(xs, 4., measure);
    if legend.is_empty() || (!brief && wide(legend) <= w) {
        return;
    }
    for x in legend.iter_mut() {
        let side = ["（左）", "（右）"].into_iter().find(|t| x.name.ends_with(t)).unwrap_or("");
        let own = x.name[..x.name.len() - side.len()].to_string();
        if let Some((_, short)) = names.iter().find(|n| n.0 == own) {
            x.name = format!("{short}{side}");
        }
    }
    if wide(legend) <= w {
        return;
    }
    let more = |n: usize| Leg { name: format!("ほか {n}"), color: 0, mark: LegMark::More, form: DotForm::Round };
    let all = legend.len();
    while legend.len() > 1 {
        legend.pop();
        legend.push(more(all - legend.len()));
        if wide(legend) <= w || legend.len() == 2 {
            return;
        }
        legend.pop();
    }
}

/// 凡例の印（今の画面の legendItem: 棒の四角・線・見出し〈cap〉）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LegMark {
    Bar,
    Line,
    /// 破線の平均線（長期推移の今年・過去。凡例も図の線と同じ切れ方に）
    Dash,
    Short,
    Cap,
    /// 入りきらない分の数（「ほか 2」。印は無い）
    More,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Leg {
    pub name: String,
    pub color: u32,
    pub mark: LegMark,
    /// 線の点の形（丸は凡例に出さない）
    pub form: DotForm,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Trend {
    pub empty: bool,
    /// 横に並べる日（段）の数
    pub n: usize,
    pub layout: TrendLayout,
    /// 軸と値の札の字の大きさ・横軸の字の向き（0・45・90。傾けた字は札の右上を目盛りの所に置き、右下がりに読む: 今の画面の xText）・補助線を引くか
    pub fs: f32,
    pub rot: u16,
    pub grid: bool,
    /// 縦の目盛り（割合 0〜1 と字）: 左（左の目盛りの系列が無ければ空）・右（右の目盛りの系列があれば）。補助線は左に引き、左が無ければ右に引く
    pub ticks: Vec<(f32, String)>,
    pub rticks: Vec<(f32, String)>,
    /// 左の目盛りの下の端と上の端（書式の縦軸の範囲）・右の目盛りの上の端（0 からのきりの良い最大）
    pub lo: f64,
    pub max: f64,
    pub rmax: f64,
    /// 右の目盛りの下の端（負の値が無ければ 0）・底の線の高さ（負の値があれば 0 の線）
    pub rlo: f64,
    pub zero: f32,
    /// 横の札（日ごと。間引いた日は空）
    pub xticks: Vec<String>,
    /// 月で区切った日の図の月・縦棒の上の段（設備など）: 境目の縦の線の x と、名前（真ん中の x・字）
    pub seps: Vec<f32>,
    pub months: Vec<(f32, String)>,
    /// その名前の字の下の線の y（線はその 10px 上から）。値の札が図の上に出るときは、その分だけ上
    pub name_y: f32,
    pub series: Vec<Ser>,
    /// 印（積み上げ → 積み上げ面 → 棒 → 面 → 線と点）・棒の中の値の札（印の並び）・基準線・値の札（棒の上 → 線の点）
    pub shapes: Vec<Shape>,
    pub insides: Vec<Text>,
    pub refs: Vec<RefLine>,
    pub labels: Vec<Text>,
    /// 積み上げ面の、層の中に入らない名（図の右の端。上から積む順）
    pub outs: Vec<OutName>,
    /// 凡例（列の段か値が 2 つ以上で、高さ 150 以上・書式でなしにしていない）と、図の下に置くか（書式の凡例「下」）
    pub legend: Vec<Leg>,
    /// 1 段に入らない凡例の 2 段目から（一覧の集計表の縦棒だけ）
    pub legend_more: Vec<Vec<Leg>>,
    pub legend_below: bool,
    /// 縦棒（column）の図か（基準線の名前を線の右の端の上に、右寄せで置く）
    pub column: bool,
    /// 図の高さ（凡例の段を除いた高さ: 今の画面の gh）
    pub h: f32,
}

impl Trend {
    /// 値 → 縦の位置（今の画面の trendScale の y）: 左の目盛りは下の端〜上の端に留める・右の目盛りは 0 からで留めない。
    /// まだ何も描かない図（描く行が無いときの形でもある）。
    pub(super) fn blank(n: usize, layout: TrendLayout, fs: f32, fm: &Value, h: f32) -> Self {
        Self {
            empty: true,
            n,
            name_y: layout.pt - 8.,
            zero: layout.pt + layout.ih,
            layout,
            fs,
            rot: 0,
            grid: fm["grid"].as_bool() != Some(false),
            ticks: Vec::new(),
            rticks: Vec::new(),
            lo: 0.,
            max: 1.,
            rmax: 1.,
            rlo: 0.,
            xticks: Vec::new(),
            months: Vec::new(),
            seps: Vec::new(),
            series: Vec::new(),
            shapes: Vec::new(),
            insides: Vec::new(),
            refs: Vec::new(),
            labels: Vec::new(),
            outs: Vec::new(),
            legend: Vec::new(),
            legend_more: Vec::new(),
            legend_below: false,
            column: false,
            h,
        }
    }

    pub fn y(&self, v: f64, right: bool) -> f32 {
        let (lo, max) = if right { (self.rlo, self.rmax) } else { (self.lo, self.max) };
        trend_y(&self.layout, lo, max, right, v)
    }
}

fn trend_y(l: &TrendLayout, lo: f64, max: f64, right: bool, v: f64) -> f32 {
    let f = if right { ((v - lo) / (max - lo)) as f32 } else { frac_of(v, lo, max) };
    l.pt + l.ih * (1. - f)
}

/// 凡例の段の高さ（今の画面の .dp-legend の 20px）
pub const LEGEND_H: f32 = 20.;
/// 積み上げ棒に重ねる全体の線の色（棒の色と混ざらない濃い色。2 つ目からの値の順: 今の画面の LINE_INK の INK・ALERT・MUTED）
const LINE_INK: [u32; 3] = [0x33404d, 0xc9564a, 0x6b7680];
/// データどうしの計算があるときの、元の数の色（側ごと）と計算の色（dashboard.css の --lc-side-*・--lc-ink-*）
pub const LC_SIDE: [u32; 4] = [0x5a6f77, 0x4f7296, 0x7a6a9c, 0x4f7d62];
const LC_INK: [u32; 4] = [0xa8640f, 0xa83a52, 0x1f6f8b, 0x6a3fa0];
/// 別のデータを合わせた答えの役割の色（今の画面の ROLE_COLOR: 目標＝紫・実績＝青緑・差＝灰・達成率＝黄土）
pub fn role_color(role: &str) -> u32 {
    match role {
        "target" => 0x7658ae,
        "actual" => 0x2f7d78,
        "rate" => 0xb5822a,
        _ => 0x5a6f77,
    }
}

/// 列の段の種類の色（今の画面の fewColors: 列の段が 1 つ・@ でも時の段でもなく・種類が 6〈色の数〉まで → 名前ごとの色）。
pub(super) fn few_colors(d: &Value, names: &[String]) -> Option<Vec<(String, u32)>> {
    let dims = arr(&d["dims"]["cols"]);
    let d0 = dims.first()?;
    let list = &crate::theme::dash::CAT;
    if dims.len() != 1 || s(d0, "column").starts_with('@') || is_time_dim(d0) || names.is_empty() || names.len() > list.len().min(8) {
        return None;
    }
    let mut sorted = names.to_vec();
    js_sort(&mut sorted);
    Some(cat_colors_in(&sorted, list))
}

/// 設備を手で並べたパネル（eorder）の系列の色の番号（今の画面の handRank）: 決まった順（_eqs。作業実績の設備の並び。無い元は名前の順）の
/// ときの番号のまま（並べ替えても、同じ設備は同じ色）。設備のほかの名前（グループ）はいまの並びのまま先頭に。手で並べていなければ None。
pub(super) fn hand_rank(panel: &Value, names: &[String]) -> Option<Vec<usize>> {
    if arr(&panel["eorder"]).is_empty() {
        return None;
    }
    let eqs: Vec<String> = match panel["_eqs"].as_array() {
        Some(a) => a.iter().filter_map(Value::as_str).map(str::to_string).collect(),
        None => {
            let mut v = names.to_vec();
            js_sort(&mut v);
            v
        }
    };
    let mut by: Vec<usize> = (0..names.len()).collect();
    by.sort_by_key(|&i| eqs.iter().position(|e| *e == names[i]).map_or(0, |k| k + 1));
    let mut rank = vec![0; names.len()];
    by.iter().enumerate().for_each(|(at, &i)| rank[i] = at);
    Some(rank)
}

/// 時の並びで描ける答えか（今の画面の isTime）。
pub fn is_time(d: &Value) -> bool {
    is_time_dim(&d["dims"]["rows"][day_at(d)])
}

/// 下の段（設備など）は図に出ないので、置いた効き目が分かるように言う（今の画面の trendChart の note）。段が 1 つなら空。
pub fn below_note(d: &Value) -> String {
    let below: Vec<String> = arr(&d["dims"]["rows"]).iter().skip(day_at(d) + 1).map(super::compose::dim_label).collect();
    if below.is_empty() {
        String::new()
    } else {
        format!("{}は合わせて描いています", below.join("・"))
    }
}

/// 横に並べる行の段（今の画面の dayAt）: 月で区切った日（年月の段の下に同じ列の日の段）なら 1、ほかは 0。
pub(super) fn day_at(d: &Value) -> usize {
    let r = arr(&d["dims"]["rows"]);
    let day = |x: &Value| match s(x, "column") {
        "@workday" => s(x, "part").is_empty(),
        c => !c.starts_with('@') && s(x, "part") == "date",
    };
    (r.len() > 1 && s(&r[0], "part") == "ym" && s(&r[1], "column") == s(&r[0], "column") && day(&r[1])) as usize
}

/// 時の段の形（作業日は日・年月・年、ほかの列は part のまま）。
pub(super) fn time_part(x: &Value) -> &str {
    match (s(x, "column"), s(x, "part")) {
        ("@workday", p) if p != "ym" && p != "year" => "date",
        (_, p) => p,
    }
}

/// 横に並べる段（at 段目）の鍵（今の画面の axisOf）と、時の段の形（part）か None（項目の軸: 行の並びのまま）。
/// 時の段（日付・年月）は、最初から最後まで間も空けて並べる（無い日は値なし）。
fn axis_of(d: &Value, at: usize) -> (Vec<String>, Option<String>) {
    let x0 = &d["dims"]["rows"][at];
    let leaves = series::row_leaves(d);
    let mut keys: Vec<String> = Vec::new();
    for p in &leaves {
        if let Some(k) = p.get(at) {
            if !keys.contains(k) {
                keys.push(k.clone());
            }
        }
    }
    if !is_time_dim(x0) {
        return (keys, None);
    }
    let part = time_part(x0);
    keys.retain(|k| !k.is_empty());
    keys.sort();
    (filled(keys, part), Some(part.to_string()))
}

/// 時の段の鍵（順に並んだ物）の間を、日・月の無い所も空けて埋める。ほかの形はそのまま。
pub(super) fn filled(keys: Vec<String>, part: &str) -> Vec<String> {
    let shaped = |k: &str, n: usize| k.len() == n && k.as_bytes()[4] == b'-' && k[..4].bytes().all(|c| c.is_ascii_digit());
    match keys.first() {
        Some(k) if part == "date" && shaped(k, 10) => day_axis(&keys),
        Some(k) if part == "ym" && shaped(k, 7) => month_axis(&keys),
        _ => keys,
    }
}

/// 年月の並び: 最初の月から最後の月まで 1 か月ずつ（600 か月まで）。
fn month_axis(keys: &[String]) -> Vec<String> {
    let ym = |t: &str| Some((t[..4].parse::<i32>().ok()?, t[5..7].parse::<i32>().ok()?));
    let (Some((mut y, mut m)), Some((y2, m2))) = (keys.first().and_then(|k| ym(k)), keys.last().and_then(|k| ym(k))) else {
        return keys.to_vec();
    };
    let mut out = Vec::new();
    while (y < y2 || (y == y2 && m <= m2)) && out.len() < 600 {
        out.push(format!("{y:04}-{m:02}"));
        m += 1;
        if m > 12 {
            m = 1;
            y += 1;
        }
    }
    out
}

/// 系列の色（ctx.colors）: 別のデータを合わせた答えで色の組を選んでいなければ役割の色。
pub(super) fn ser_colors(panel: &Value, d: &Value) -> Vec<u32> {
    let base = look::series_colors(panel);
    if !super::slice::truthy(&d["link"]) || look::palette_of(&panel["fmt"]).is_some() {
        return base;
    }
    // データどうしの計算（版 3.183.0）があるときは、元の数を落ち着いた色・計算を強い色で 1 つずつ分ける
    let ms = arr(&d["measures"]);
    let calc = ms.iter().any(|m| s(m, "role") == "calc");
    let nth = |m: &Value, k: &str| m[k].as_u64().unwrap_or(0) as usize % 4;
    let of = |(j, m): (usize, &Value)| match m["role"].as_str() {
        Some("calc") => LC_INK[nth(m, "calc")],
        Some("") if calc => LC_SIDE[nth(m, "side")],
        Some(r) => role_color(r),
        None => base[j % base.len()],
    };
    ms.iter().enumerate().map(of).collect()
}

/// j 番目の値を 1 つ目と同じ（左の）目盛りで描くか。別のデータを合わせた答え: 目標と実績は同じ目盛り・達成率は右。
/// データどうしの計算（版 3.183.0）は、1 つ目も同じ単位の計算のときだけ同じ目盛り。
pub(super) fn one_axis(d: &Value, j: usize) -> bool {
    let ms = arr(&d["measures"]);
    let same_calc = |m: &Value| s(&ms[0], "role") == "calc" && s(&ms[0], "utext") == s(m, "utext");
    super::slice::truthy(&d["link"]) && s(&ms[j], "role") != "rate" && (s(&ms[j], "role") != "calc" || same_calc(&ms[j]))
}

/// 列の葉の系列の色: 種類（8 つまで）の系列は名前で決まる色（色の組を選んだ・別のデータと合わせたときは系列の色: catColor）、
/// ほかは系列の色を off 番目から（手で並べた設備は決まった並びの番号で）。
pub(super) fn col_colors(panel: &Value, d: &Value, names: &[String], off: usize) -> Vec<u32> {
    let colors = ser_colors(panel, d);
    let truthy = super::slice::truthy;
    let own = truthy(&d["link"]) || look::palette_of(&panel["fmt"]).is_some() || truthy(&panel["_facetColor"]);
    let catf = if own { None } else { few_colors(d, names) };
    let cols = arr(&d["dims"]["cols"]);
    let eq_col = cols.len() == 1 && matches!(s(&cols[0], "column"), "@equip" | "@egroup");
    // 設備の系列は 2 つ目から（折れ線・設備ごとの小さな図・横棒の内訳で、同じ設備が同じ色）
    let off = if eq_col { 1 } else { off };
    let rank = hand_rank(panel, names).filter(|_| eq_col).unwrap_or_else(|| (0..names.len()).collect());
    let by_name = |nm: &String| catf.as_ref().and_then(|x| x.iter().find(|(n, _)| n == nm)).map(|x| x.1);
    names.iter().enumerate().map(|(k, nm)| by_name(nm).unwrap_or(colors[(rank[k] + off) % colors.len()])).collect()
}

/// 系列の並び（今の画面の trendSeries）。mode … 形（time・line・area・combo・stackarea）。paths … 横の刻みごとの行の段の頭
/// （下にも段があれば、答えの中のその段の小計。葉を足し上げない: 平均や重なりを除く数は足すと違う数になる）。
/// 戻りは系列の並びと、系列の色（ctx.colors: スタイルを当てる色）。
fn series_of(panel: &Value, d: &Value, mode: &str, paths: &[Vec<&str>], cat: bool) -> (Vec<Ser>, Vec<u32>) {
    let fm = &panel["fmt"];
    let ms = arr(&d["measures"]);
    let Some(m0) = ms.first() else { return (Vec::new(), Vec::new()) };
    let nr = arr(&d["dims"]["rows"]).len();
    let sfm = series::ser_fmt(fm, ms);
    let cof = |nm: &str, fb: u32| series::color_of(&sfm, nm).unwrap_or(fb);
    let link = super::slice::truthy(&d["link"]);
    let colors = ser_colors(panel, d);
    let at = |i: usize| colors[i % colors.len()];
    let additive = |m: &Value| series::ADDITIVE.contains(&s(m, "agg")) && !super::slice::truthy(&m["show"]);
    let one_axis = |j: usize| one_axis(d, j);
    let cols = series::col_leaves(d);
    let nc = arr(&d["dims"]["cols"]).len();
    // 積み上げ棒＋折れ線（版 3.148.0）: 列の段があり値が 2 つ以上なら、1 つ目の値を列ごとに積み、2 つ目からの値は全体の折れ線を右の目盛りに重ねる
    let extra = nc > 0 && ms.len() > 1;
    let stack = nc > 0 && additive(m0) && (mode == "time" || mode == "stackarea" || (mode == "combo" && extra));
    let kind0 = match mode {
        "time" if stack => Mark::Stack,
        "time" => Mark::Bar,
        "stackarea" if stack => Mark::Sarea,
        "area" | "stackarea" => Mark::Area,
        _ => Mark::Line,
    };
    let ser = |name: String, color: u32, mark: Mark, right: bool, c: Vec<String>, j: usize| Ser {
        name,
        color,
        mark,
        right,
        stacked: false,
        extra: false,
        dash: false,
        c,
        j,
        v: Vec::new(),
    };
    let mut out: Vec<Ser> = Vec::new();
    if nc > 0 {
        let col_kind = match (stack, kind0) {
            (true, _) if mode == "stackarea" => Mark::Sarea,
            (true, _) => Mark::Stack,
            (false, Mark::Bar) => Mark::Line,
            (false, k) => k,
        };
        let names: Vec<String> = cols.iter().map(|p| series::leaf_name(d, p, nr)).collect();
        let fbs = col_colors(panel, d, &names, 1);
        for ((p, nm), fb) in cols.iter().zip(names).zip(fbs) {
            out.push(Ser { stacked: stack, ..ser(nm.clone(), cof(&nm, fb), col_kind, false, p.clone(), 0) });
        }
        for (j, m) in ms.iter().enumerate().skip(1).filter(|_| extra) {
            let nm = series::name(ms, m);
            out.push(Ser {
                extra: true,
                ..ser(nm.clone(), cof(&nm, LINE_INK[(j - 1) % LINE_INK.len()]), Mark::Line, !one_axis(j), Vec::new(), j)
            });
        }
    } else {
        for (j, m) in ms.iter().enumerate() {
            let nm = series::name(ms, m);
            let mark = match kind0 {
                _ if j > 0 => Mark::Line,
                Mark::Bar if !series::ADDITIVE.contains(&s(m, "agg")) => Mark::Line,
                Mark::Sarea => Mark::Area,
                k => k,
            };
            out.push(ser(nm.clone(), cof(&nm, at(j)), mark, !(j == 0 || one_axis(j)), Vec::new(), j));
        }
    }
    // 組み合わせ: 1 つ目の系列は棒・ほかは線（既定）。どの形でも、書式の「系列」で系列ごとに形（棒・線・面）と目盛り（左・右）を決められる
    let combo = mode == "combo";
    let mut auto_axis = vec![false; out.len()];
    for (i, q) in out.iter_mut().enumerate() {
        let f = &sfm["series"][q.name.as_str()];
        let auto = combo && !q.stacked && !q.extra;
        match s(f, "kind") {
            "bar" => q.mark = Mark::Bar,
            "line" => q.mark = Mark::Line,
            "area" => q.mark = Mark::Area,
            _ if auto => q.mark = if i == 0 { Mark::Bar } else { Mark::Line },
            _ => {}
        }
        match s(f, "axis") {
            "left" => q.right = false,
            "right" => q.right = true,
            _ if auto && !one_axis(q.j) => auto_axis[i] = true,
            _ => {}
        }
        q.dash = super::slice::truthy(&f["dash"]);
    }
    // 日ごとの値。時の段の足し上げる値（件数・ロット数・合計）は、無い日を 0 に（線が途切れない）。平均などは無いまま
    for q in out.iter_mut() {
        let c: Vec<&str> = q.c.iter().map(String::as_str).collect();
        let add = !cat && additive(&ms[q.j]);
        q.v = paths.iter().map(|p| num_of(cell(d, p, &c).and_then(|v| v.get(q.j)))).collect();
        // 別のデータと合わせたときは、そのデータの始まる前・終わった後を 0 にしない（無かったのか、まだ無いのか分からない）
        let ends =
            if link { q.v.iter().position(Option::is_some).zip(q.v.iter().rposition(Option::is_some)) } else { Some((0, q.v.len())) };
        if let Some((a, b)) = ends.filter(|_| add) {
            q.v.iter_mut().take(b + 1).skip(a).for_each(|v| *v = v.or(Some(0.)));
        }
    }
    // 組み合わせの目盛りの既定: 1 つ目の系列と桁が 3 倍より違う系列は右の目盛り
    let peak = |q: &Ser| q.v.iter().flatten().fold(0., |a: f64, v| a.max(v.abs()));
    let a = out.first().map(peak).unwrap_or(0.);
    for (i, q) in out.iter_mut().enumerate().filter(|(i, _)| auto_axis[*i]) {
        let b = peak(q);
        q.right = !(i == 0 || a == 0. || b == 0. || (b / a <= 3. && a / b <= 3.));
    }
    (out, colors)
}

/// 数値ラベルの字（今の画面の lf）: 系列の名前の値に桁があればその桁、無ければグラフにする値（chartAt）の桁。
pub(super) fn lf_of(panel: &Value, d: &Value) -> impl Fn(f64, &str) -> String {
    let fm = panel["fmt"].clone();
    let ms: Vec<Value> = arr(&d["measures"]).to_vec();
    let at = (panel["body"]["chartAt"].as_u64().unwrap_or(0) as usize).min(ms.len().saturating_sub(1));
    move |v: f64, name: &str| {
        let (own, base) = (ms.iter().find(|m| series::name(&ms, m) == name), ms.get(at).unwrap_or(&Value::Null));
        let f = label_fmt(&fm, own.filter(|m| !m["dec"].is_null()).unwrap_or(base));
        fmt::Fm { suffix: label_fmt(&fm, own.unwrap_or(base)).suffix, ..f }.tag(v)
    }
}

/// 札の枠（字の真ん中の x・字の下の線の y → 左・右・上・下）。字の幅は 1 字 6.4px＋4（今の画面の labelAt）。
fn label_box(text: &str, cx: f32, by: f32) -> (f32, f32, f32, f32) {
    let w = js_len(text) as f32 * 6.4 + 4.;
    (cx - w / 2., cx + w / 2., by - 11., by + 2.)
}

type B = (f32, f32, f32, f32);
fn hits(b: B, o: &B) -> bool {
    b.0 < o.1 && o.0 < b.1 && b.2 < o.3 && o.2 < b.3
}

/// 線の脚（点の組の並び）が札の枠（前後 1px 広げる）を通るか（今の画面の crosses: 脚は 2px おきに調べる。長い脚が字の枠をすり抜けない）。
fn crosses(segs: &[B], b: B) -> bool {
    segs.iter().any(|&(ax, ay, bx, by)| {
        let k = ((bx - ax).hypot(by - ay) / 2.).ceil().max(2.) as usize;
        (0..=k).any(|s| {
            let t = s as f32 / k as f32;
            let (px, py) = (ax + (bx - ax) * t, ay + (by - ay) * t);
            px > b.0 - 1. && px < b.1 + 1. && py > b.2 - 1. && py < b.3 + 1.
        })
    })
}

/// 線の点（cx, cy）の数値ラベルの置き場の候補（今の画面の trendLabels の order）→ 順に（字の真ん中の x・字の下の線の y, 白い札を敷くか）。
/// low … 下に置く（書式で下・自動でその日の値がいちばん小さい系列）。pos … 系列の書式（top・below は横へ逃がす側を決める）。
/// free … 線の脚に掛からないか・bar … 棒に掛からなければ None・掛かれば Some(両脇に棒の色が残る形で中に収まるか)（自動のときだけ見る）。
fn spots(
    cx: f32,
    cy: f32,
    text: &str,
    low: bool,
    pos: &str,
    free: impl Fn(B) -> bool,
    bar: impl Fn(B) -> Option<bool>,
) -> Vec<((f32, f32), bool)> {
    let side = (js_len(text) as f32 * 6.4 + 4.) / 2. + 6.;
    let at = |p: &(f32, f32)| label_box(text, p.0, p.1);
    let ud = if low { [(cx, cy + 15.), (cx, cy - 7.)] } else { [(cx, cy - 7.), (cx, cy + 15.)] };
    let sides = |dy: f32| [(cx + side, cy + dy), (cx - side, cy + dy)];
    if pos == "top" || pos == "below" {
        // 決めた側で線の脚を避けられる所（真上か真下 → その側の右・左）→ 反対の側で避けられる所 → その側に札を敷いて
        // （前は脚の上に札を敷くだけで、下にした山の値が下りの 2 本の線の間に入った: G2c-3c-2 の採点）
        let (a, b) = (sides(if low { 13. } else { -5. }), sides(if low { -5. } else { 13. }));
        let (near, far) = ([ud[0], a[0], a[1]], [ud[1], b[0], b[1]]);
        return near.iter().chain(&far).filter(|p| free(at(p))).map(|p| (*p, false)).chain(ud.iter().map(|p| (*p, !free(at(p))))).collect();
    }
    // 自動: 線の脚も棒も避けられる所 → 自分の棒の中で線を避けられる上・下。無ければ出さない（値は点に指を置けば見える。
    // 前は札を線の上に敷き、線が点の手前で切れて見えた・横の候補が隣の日の棒に乗り、隣の日の値に見えた）
    // 横へ逃がすのは、札が自分の点の上（下）に掛かったままの所まで（前は点の間へ出て、どの点の値か迷った）
    let near = (js_len(text) as f32 * 6.4 + 4.) / 2. - 4.;
    let tries: Vec<(f32, f32)> = ud
        .iter()
        .copied()
        .chain([(cx, cy - 10.)])
        .chain(ud.iter().flat_map(|p| [near / 2., -near / 2., near, -near].map(|dx| (cx + dx, p.1))))
        .collect();
    let ok = |p: &&(f32, f32)| free(at(p));
    // 棒の中の札は、色の縁の分だけ点から離す
    let inner = if low { [(cx, cy + 18.), (cx, cy - 10.)] } else { [(cx, cy - 10.), (cx, cy + 18.)] };
    tries
        .iter()
        .filter(|p| ok(p) && bar(at(p)).is_none())
        .chain(inner.iter().filter(|p| ok(p) && bar(at(p)) == Some(true)))
        .map(|p| (*p, false))
        .collect()
}

/// 率だけの目盛りの左の余白（字に % が付く: 「4,000%」の頭が切れた）。
pub(super) const PCT_PL: f32 = 54.;

/// その側の目盛りが率だけか。
fn side_pct(series: &[Ser], ms: &[Value], right: bool) -> bool {
    let mut on = series.iter().filter(|q| q.right == right).peekable();
    on.peek().is_some() && on.all(|q| is_pct(&ms[q.j]))
}

/// 線の札を置く番: いちばん高い点・ほかの点・1 つも置けなかった系列の、線にも棒の端にも掛からない所・最後の手（下に敷いてでも）。
#[derive(Clone, Copy, PartialEq)]
enum Turn {
    Peak,
    Rest,
    Clean,
    Last,
}

/// 数値ラベルを 1 つ置く（今の画面の labelAt）: ほかのラベル（placed）と重なる・描く所（top〜bottom＋14・左右 0〜w）を出るなら置かない。
fn label_at(placed: &mut Vec<B>, cx: f32, by: f32, text: &str, w: f32, top: f32, bottom: f32) -> bool {
    let b = label_box(text, cx, by);
    if b.0 < 0. || b.1 > w || b.2 < top || b.3 > bottom + 2. || placed.iter().any(|o| hits(b, o)) {
        return false;
    }
    placed.push(b);
    true
}

/// 積み上げ面の層の中に入らない名（図の右の端）: 引き出し線は 最後の日の層の真ん中（x0, mid）→ 横へ 11px → 字の手前（x − 4, y − 4）。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct OutName {
    pub text: String,
    pub color: u32,
    pub x0: f32,
    pub mid: f32,
    /// 字の左の端と、字の下の線
    pub x: f32,
    pub y: f32,
}

/// 積み上げ面のどの層にも名を付けられるか（今の画面の areaNamed）: 層の中に入らない名は右の端に積む順で並べ、引き出し線でつなぐ
/// （薄い層を凡例の色だけで見分けていた）。付けられれば凡例は同じことの繰り返しなので省く。h … 凡例を省いた図の高さ。
fn area_named(series: &[Ser], fm: &Value, h: f32) -> bool {
    let k = series.len();
    let set = |q: &Ser, key: &str| !s(&fm["series"][&q.name], key).is_empty();
    k >= super::panel::NAMED
        && s(fm, "legend") != "none"
        && arr(&fm["refs"]).is_empty()
        && series.iter().all(|q| q.mark == Mark::Sarea && !set(q, "axis") && super::panel::name_w(&q.name) <= 90.)
        && (h - 12.) / (k - 1) as f32 >= if series.iter().any(|q| q.name.chars().any(|c| c > '\u{ff}')) { 11.5 } else { 9.5 }
}

/// 右の端の名の高さ: 層の真ん中（mids。上から）に、重なる分は上下へ逃がして並べる（今の画面の outNames）。
pub(super) fn out_ys(mids: &[f32], h: f32) -> Vec<f32> {
    let step = ((h - 12.) / mids.len().saturating_sub(1).max(1) as f32).min(13.);
    let mut at: Vec<f32> = Vec::new();
    for (i, v) in mids.iter().enumerate() {
        at.push((v + 4.).max(9.).max(if i > 0 { at[i - 1] + step } else { 0. }));
    }
    let mut cap = h - 3.;
    for y in at.iter_mut().rev() {
        *y = y.min(cap);
        cap -= step;
    }
    at
}

/// 積み上げ面の層の名の置き場（今の画面の bandName）: 名前の幅の中で層がいちばん厚い所（日と、日の間の真ん中を試す）。
/// 字の高さ（11px）が入らない層は書かない。top・bot … i 日目の層の上と下の高さ。
fn band_name(name: &str, n: usize, x: impl Fn(usize) -> f32, top: impl Fn(usize) -> f32, bot: impl Fn(usize) -> f32) -> Option<(f32, f32)> {
    if n < 2 {
        return None;
    }
    let hw = super::panel::name_w(name) / 2. + 2.;
    let (x0, x1, dx) = (x(0), x(n - 1), x(1) - x(0));
    let on = |f: &dyn Fn(usize) -> f32, px: f32| {
        let p = ((px - x0) / dx).clamp(0., (n - 1) as f32);
        let i = (p as usize).min(n - 2);
        f(i) + (f(i + 1) - f(i)) * (p - i as f32)
    };
    let mut best: Option<(f32, f32, f32)> = None;
    for k in 0..=2 * (n - 1) {
        let cx = x0 + k as f32 * dx / 2.;
        let (a, b) = (cx - hw, cx + hw);
        if a < x0 || b > x1 {
            continue;
        }
        let ps: Vec<f32> = [a, b].into_iter().chain((0..n).map(&x).filter(|p| *p > a && *p < b)).collect();
        let t = ps.iter().map(|p| on(&top, *p)).fold(f32::MIN, f32::max);
        let u = ps.iter().map(|p| on(&bot, *p)).fold(f32::MAX, f32::min);
        if u - t >= 11. && best.is_none_or(|o| u - t > o.0 + 0.01) {
            best = Some((u - t, cx, (t + u) / 2. + 4.));
        }
    }
    best.map(|o| (o.1, o.2))
}

/// 棒の中へ入れる値の札の縦の位置（字の下の線）。頭から 15px 下から、線の点と脚に掛からない所まで 2px ずつ下げる（40px まで）。
/// 底に入らなければ出さない。clear … その位置で線に掛からないか。
fn in_bar_y(top: f32, base: f32, clear: impl Fn(f32) -> bool) -> Option<f32> {
    (0..=20).map(|k| top + k as f32 * 2.).take_while(|b| *b <= base - 3.).find(|b| clear(*b))
}

/// 何本おきに数値ラベルを出すか（今の画面の thinOf: いちばん長い字の幅 ÷ 1 日の幅。% は 2 字分）。
fn thin_of(v: &[Option<f64>], slot: f32, text: impl Fn(f64) -> String) -> usize {
    let widest =
        v.iter().flatten().filter(|x| **x != 0.).map(|x| js_len(&text(*x).replace('%', "00")) as f32 * 6.2 + 4.).fold(0., f32::max);
    ((widest / slot.max(1.)).ceil() as usize).max(1)
}

pub fn trend(panel: &Value, d: &Value, w: f32, h: f32, measure: Measure) -> Trend {
    let fm = &panel["fmt"];
    let ms = arr(&d["measures"]);
    let mode = match s(panel, "visual") {
        v @ ("line" | "area" | "combo" | "stackarea") => v,
        _ => "time",
    };
    let nc = arr(&d["dims"]["cols"]).len();
    let (top_lbl, inside) = label_mode(panel);
    let (xd, rot) = (s(fm, "xdate"), x_rot(fm));
    let lv = day_at(d);
    let (axis, part) = axis_of(d, lv);
    // 月で区切った日の行は「年月・日」の 2 段の鍵
    let paths: Vec<Vec<&str>> =
        axis.iter().map(|k| if lv == 1 { vec![k.get(..7).unwrap_or(k), k.as_str()] } else { vec![k.as_str()] }).collect();
    let months = lv == 1 && part.as_deref() == Some("date");
    let cat = part.is_none();
    let n = axis.len();
    let (series, colors) = series_of(panel, d, mode, &paths, cat);
    // 凡例（今の画面の chart の wantLegend・gh）: 書式でなしにしていない・列の段か値が 2 つ以上・確定後の高さ 120 以上。図の高さは凡例の段の分だけ低い（60 まで）
    let named = !cat && area_named(&series, fm, h);
    let want_legend = !named && s(fm, "legend") != "none" && (nc > 0 || ms.len() > 1) && h >= 120.;
    let h = (h - if want_legend { LEGEND_H } else { 0. }).max(60.);
    let styled = |c: u32| colors.contains(&c);
    let has_right = series.iter().any(|q| q.right);
    // 置き場（trendLayout）: 右の目盛りは字の分だけ右を空ける（56px）。基準線の名前は描く所の右の外に置くので、入らなければ足す（ref_pad）
    let fs = axis_fs(panel);
    let base_pr = if has_right { 56. } else { 16. };
    let (pl, (pr, name_off), pt) = (
        if side_pct(&series, ms, false) { PCT_PL } else { 44. },
        ref_pad(fm, base_pr, has_right, fs),
        if months {
            30.
        } else if top_lbl {
            22.
        } else {
            12.
        },
    );
    let iw = w - pl - pr;
    let tick_of = |k: &String| match &part {
        Some(p) => tick_text(k, p, xd),
        None => label(d, lv, k),
    };
    let names: Vec<String> = axis.iter().map(tick_of).collect();
    // 項目の軸は字の幅で置き方を決める（1 段・折る・斜め）
    let ca = cat.then(|| cat_axis(&names, pl, iw, h, fs, rot, &[], measure));
    let pb = 26. + ca.as_ref().map(|c| c.extra).unwrap_or_else(|| tilt_pad(&names, rot));
    let rot = ca.as_ref().map(|c| c.rot).unwrap_or(rot);
    let ih = h - pt - pb;
    let bw = (iw / n.max(1) as f32 * 0.7).clamp(2., 40.);
    let mut layout = TrendLayout { pl, pr, pt, pb, iw, ih, bw, cut: pr - base_pr };
    let mut t = Trend { rot, legend_below: s(fm, "legend") == "bottom", ..Trend::blank(n, layout, fs, fm, h) };
    if n == 0 || series.is_empty() {
        return t;
    }
    // 縦の目盛り（trendScale）: 積む系列の日ごとの高さ・左は書式の縦軸の範囲（topOf・lowOf）・右は 0 からのきりの良い最大（niceMax）
    let stacked: Vec<usize> = (0..series.len()).filter(|&i| matches!(series[i].mark, Mark::Stack | Mark::Sarea)).collect();
    let tops: Vec<f64> = (0..n).map(|i| stacked.iter().map(|&q| series[q].v[i].unwrap_or(0.)).sum()).collect();
    let vals = |right: bool| -> Vec<f64> {
        let st = &stacked;
        series
            .iter()
            .enumerate()
            .filter(|(i, q)| q.right == right && !st.contains(i))
            .flat_map(|(_, q)| q.v.iter().flatten().copied())
            .collect()
    };
    let lmax = tops.iter().copied().chain(vals(false)).fold(0., f64::max);
    let (mut lo, mut max) = value_range(fm, lmax);
    let (mut rlo, mut rmax) = (0., nice_max(vals(true).into_iter().fold(0., f64::max)));
    // 負の値（差 など）があれば、左右とも 0 を同じ高さにそろえて下へ延ばす（書式で縦軸の範囲を決めた左は、そのまま）
    let sides: Vec<(bool, Vec<f64>)> = [(false, tops.iter().copied().chain(vals(false)).collect::<Vec<_>>()), (true, vals(true))]
        .into_iter()
        .filter(|(right, v)| !v.is_empty() && (*right || !fixed_range(fm)))
        .collect();
    let signed = signed_scale(&sides.iter().map(|(_, v)| extent(v.iter().copied())).collect::<Vec<_>>());
    for ((right, _), (a, b)) in sides.iter().zip(signed.iter().flatten()) {
        if *right {
            (rlo, rmax) = (*a, *b);
        } else {
            (lo, max) = (*a, *b);
        }
    }
    // 積み上げ面の層（下から）: 積んだ下と上・層の中の名の置き場（入らない・中に値を書く図では None）
    let layers_of = |l: &TrendLayout| {
        let mut acc = vec![0f64; n];
        let areas = stacked.iter().map(|&qi| &series[qi]).filter(|q| q.mark == Mark::Sarea);
        areas
            .map(|q| {
                let hi: Vec<f64> = (0..n).map(|i| acc[i] + q.v[i].unwrap_or(0.)).collect();
                let from = std::mem::replace(&mut acc, hi.clone());
                let on = |v: f64| if q.right { trend_y(l, rlo, rmax, true, v) } else { trend_y(l, lo, max, false, v) };
                let at = band_name(&q.name, n, |i| l.x(i, n), |i| on(hi[i]), |i| on(from[i])).filter(|_| !inside);
                (q, from, hi, at)
            })
            .collect::<Vec<_>>()
    };
    let mut layers = layers_of(&layout);
    let wide = series.iter().map(|q| super::panel::name_w(&q.name)).fold(0., f32::max);
    let outside = named && layers.iter().any(|a| a.3.is_none());
    if outside {
        // 層の中に入らない名は右の端へ。その分だけ右を空ける
        layout.pr += wide + 4.;
        layout.iw -= wide + 4.;
        layout.bw = (layout.iw / n as f32 * 0.7).clamp(2., 40.);
        layers = layers_of(&layout);
        t.layout = layout;
    }
    let layout = layout;
    let (pr, iw, bw) = (layout.pr, layout.iw, layout.bw);
    let y = |v: f64, right: bool| if right { trend_y(&layout, rlo, rmax, true, v) } else { trend_y(&layout, lo, max, false, v) };
    // 棒と面の根元（0 の高さ。目盛りが 0 より上から始まるなら底）
    let zero = |right: bool| if signed.is_some() { y(0., right) } else { pt + ih };
    let whole = |right: bool, max: f64, lo: f64| {
        whole_top(series.iter().filter(|q| q.right == right).flat_map(|q| q.v.iter().flatten().copied()), max, lo)
    };
    let (fr, rfr) = (fr_of(ih, whole(false, max, lo)), fr_of(ih, whole(true, rmax, rlo)));
    // 縦の目盛り（trendAxes）: 左の目盛りの系列があれば左・右の目盛りの系列があれば右
    // 率（%）の系列だけの側は、目盛りにも % を付ける
    let nf_of = |right: bool| {
        let pct = side_pct(&series, ms, right);
        fmt::Fm { suffix: pct.then(|| "%".into()), ..panel_fmt(fm) }
    };
    // 負にならない値（ロット数 など）の側には、0 をそろえるために延ばした負の目盛りの字を出さない（「-20 本」と出た）
    let tick = |right: bool, lo: f64, max: f64, f: f32| {
        let neg = series.iter().filter(|q| q.right == right).any(|q| q.v.iter().flatten().any(|v| *v < 0.));
        if !neg && lo + (max - lo) * (f as f64) < 0. {
            String::new()
        } else {
            head_fmt(&nf_of(right), lo, max, f)
        }
    };
    let left = !has_right || series.iter().any(|q| !q.right);
    if left {
        t.ticks = fr.iter().map(|f| (*f, tick(false, lo, max, *f))).collect();
    }
    if has_right {
        t.rticks = rfr.iter().map(|f| (*f, tick(true, rlo, rmax, *f))).collect();
    }
    let lf = lf_of(panel, d);
    let x = |i: usize| layout.x(i, n);
    let base0 = pt + ih;
    // 明細の鍵（今の画面の data-dr。月で区切った日の図には付けない）
    let key = |i: usize, q: &Ser| (lv == 0).then(|| Key { r: vec![axis[i].clone()], c: q.c.clone(), m: q.j });
    let date = part.as_deref() == Some("date");
    let lab = |i: usize| day_label(d, lv, &axis[i], date);
    let mut shapes: Vec<Shape> = Vec::new();
    let mut insides: Vec<Text> = Vec::new();
    // 印（trendMarks）: 積み上げの棒 → 積み上げ面 → 棒（2 つ以上は横に並べる）→ 面 → 線と点
    let first_stack = stacked.first().map(|&q| series[q].mark);
    if first_stack == Some(Mark::Stack) {
        for i in 0..n {
            // 正は 0 から上へ、負は 0 から下へ積む
            let (mut up, mut down) = (0., 0.);
            for &qi in &stacked {
                let q = &series[qi];
                let v = q.v[i].unwrap_or(0.);
                if v == 0. {
                    continue;
                }
                let from = if v < 0. { down + v } else { up };
                let (y1, y0) = (y(from + v.abs(), q.right), y(from, q.right));
                // 上に段が続けば 1px 空ける（似た色が続いても境が見える）
                let gap = if y0 - y1 >= 3. && from + v < tops[i] { 1. } else { 0. };
                let title = format!("{}: {} {}（計 {}）", lab(i), q.name, fmt::num(v), fmt::num(tops[i]));
                shapes.push(Shape::Rect {
                    x: x(i) - bw / 2.,
                    y: y1 + gap,
                    w: bw,
                    h: (y0 - y1 - gap).max(0.),
                    color: q.color,
                    op: 0.88,
                    key: key(i, q),
                    title,
                    styled: styled(q.color),
                });
                let txt = lf(v, &q.name);
                if inside && y0 - y1 >= 13. && bw >= js_len(&txt) as f32 * 6.2 + 2. {
                    insides.push(Text { text: txt, x: x(i), y: (y0 + y1) / 2. + 4., color: Some(q.color), inside: true, plate: false });
                }
                if v < 0. {
                    down += v;
                } else {
                    up += v;
                }
            }
        }
    }
    if first_stack == Some(Mark::Sarea) {
        // 積み上げ面: 下の系列から順に、前の高さの上に重ねる
        for (q, acc, hi, at) in &layers {
            let mut pts: Vec<(f32, f32)> = (0..n).map(|i| (x(i), y(hi[i], q.right))).collect();
            pts.extend((0..n).rev().map(|i| (x(i), y(acc[i], q.right))));
            shapes.push(Shape::Fill { pts, color: q.color, op: 0.78, title: q.name.clone() });
            for i in 0..n {
                let (v, txt) = (q.v[i].unwrap_or(0.), lf(q.v[i].unwrap_or(0.), &q.name));
                let hgt = y(acc[i], q.right) - y(hi[i], q.right);
                if inside && v != 0. && hgt >= 13. && iw / n as f32 >= js_len(&txt) as f32 * 6.2 {
                    insides.push(Text {
                        text: txt,
                        x: x(i),
                        y: (y(hi[i], q.right) + y(acc[i], q.right)) / 2. + 4.,
                        color: Some(q.color),
                        inside: true,
                        plate: false,
                    });
                }
            }
            if let Some((cx, cy)) = *at {
                insides.push(Text { text: q.name.clone(), x: cx, y: cy, color: Some(q.color), inside: true, plate: false });
            }
        }
    }
    if outside {
        let out: Vec<_> = layers.iter().rev().filter(|a| a.3.is_none()).collect();
        let mids: Vec<f32> = out.iter().map(|(q, lo, hi, _)| (y(lo[n - 1], q.right) + y(hi[n - 1], q.right)) / 2.).collect();
        let ys = out_ys(&mids, h);
        t.outs = (out.iter().zip(&mids).zip(ys))
            .map(|(((q, ..), mid), y)| OutName { text: q.name.clone(), color: q.color, x0: x(n - 1) + 1., mid: *mid, x: w - 4. - wide, y })
            .collect();
    }
    // 棒の系列が 2 つ以上（組み合わせで棒にした系列）は、横に並べる（重ねて隠さない）
    let bars: Vec<usize> = (0..series.len()).filter(|&i| series[i].mark == Mark::Bar).collect();
    let nb = bars.len();
    let sw = if nb > 1 { bw / nb as f32 } else { bw };
    let mut in_done = vec![false; n]; // 1 つ目の系列の棒の中に値を書いた日（上に同じ数を重ねない）
    for (k, &qi) in bars.iter().enumerate() {
        let q = &series[qi];
        let off = -bw / 2. + k as f32 * sw;
        for i in 0..n {
            let v = q.v[i].unwrap_or(0.);
            if v == 0. {
                continue;
            }
            // 負の棒は 0 の線から下へ
            let (end, z) = (y(v, q.right), zero(q.right));
            let len = (z - end).abs();
            let title = format!("{}: {} {}", lab(i), q.name, fmt::num(v));
            let bwid = if nb > 1 { (sw - 1.).max(1.) } else { bw };
            shapes.push(Shape::Rect {
                x: x(i) + off,
                y: end.min(z),
                w: bwid,
                h: len,
                color: q.color,
                op: 0.82,
                key: key(i, q),
                title,
                styled: styled(q.color),
            });
            let txt = lf(v, &q.name);
            if inside && len >= 16. && sw >= js_len(&txt) as f32 * 6.2 + 2. {
                let ty = end + if v < 0. { -5. } else { 13. };
                insides.push(Text { text: txt, x: x(i) + off + sw / 2., y: ty, color: Some(q.color), inside: true, plate: false });
                if qi == 0 {
                    in_done[i] = true;
                }
            }
        }
    }
    let lines: Vec<usize> = (0..series.len()).filter(|&i| matches!(series[i].mark, Mark::Line | Mark::Area)).collect();
    let pts_of = |q: &Ser| -> Vec<Option<(f32, f32)>> { q.v.iter().enumerate().map(|(i, v)| v.map(|v| (x(i), y(v, q.right)))).collect() };
    for &qi in lines.iter().filter(|&&qi| series[qi].mark == Mark::Area) {
        let on: Vec<(f32, f32)> = pts_of(&series[qi]).into_iter().flatten().collect();
        if on.len() > 1 {
            let mut pts = vec![(on[0].0, zero(series[qi].right))];
            pts.extend(&on);
            pts.push((on[on.len() - 1].0, zero(series[qi].right)));
            shapes.push(Shape::Fill { pts, color: series[qi].color, op: if series.len() > 1 { 0.22 } else { 0.3 }, title: String::new() });
        }
    }
    for (k, &qi) in lines.iter().enumerate() {
        let q = &series[qi];
        let pts = pts_of(q);
        // 積み上げ棒に重ねる全体の線（extra）は、白い縁を敷いて棒の色から離し、少し細くする（主〈棒〉と従〈線〉の差）
        let over = q.extra && !stacked.is_empty();
        for run in pts.split(Option::is_none).map(|r| r.iter().flatten().copied().collect::<Vec<_>>()).filter(|r| r.len() > 1) {
            let width = if over { 1.8 } else { 2.2 };
            shapes.push(Shape::Line { pts: run, color: q.color, width, dash: q.dash, halo: over, styled: styled(q.color) });
        }
        if n <= 120 {
            let r = if q.mark == Mark::Area {
                2.2
            } else if over {
                3.4
            } else {
                2.8
            };
            for (i, p) in pts.iter().enumerate() {
                if let (Some((px, py)), Some(v)) = (p, q.v[i]) {
                    let title = format!("{}: {} {}", lab(i), q.name, fmt::num(v));
                    shapes.push(Shape::Dot { x: *px, y: *py, r, color: q.color, form: DotForm::of(k), key: key(i, q), title });
                }
            }
        }
    }
    // 数値ラベル（trendLabels）: 1 つ目の系列（積み上げなら積んだ高さ）の上と、線・面のどの系列にも
    let sfm = series::ser_fmt(fm, ms);
    let label_pos = |name: &str| s(&sfm["series"][name], "label").to_string();
    let want = |name: &str| match label_pos(name).as_str() {
        "off" => false,
        "top" | "below" => true,
        _ => top_lbl,
    };
    let slot = iw / n as f32;
    // 縦の目盛りの字は障りにする（版 3.182.0。右の端の日の札が右の目盛りの字に重なった。今の画面の trendAxes の tickBoxes と同じ）
    let tick_box = |f: f32, text: &str, right: bool| -> B {
        let (tw, ty) = (js_len(text) as f32 * 6.4, pt + ih * (1. - f));
        let x0 = if right { w - layout.cut - 50. } else { pl - 6. - tw };
        (x0, x0 + tw, ty - 5., ty + 5.)
    };
    let mut placed: Vec<B> =
        t.ticks.iter().map(|k| tick_box(k.0, &k.1, false)).chain(t.rticks.iter().map(|k| tick_box(k.0, &k.1, true))).collect();
    // 底と違う高さの 0 の線（負の値がある図）も障りにする
    let z0 = zero(series[stacked.first().copied().unwrap_or(0)].right);
    if signed.is_some() {
        placed.push((x(0) - bw, x(n - 1) + bw, z0 - 1., z0 + 1.));
    }
    let ticks_n = placed.len();
    let mut labels: Vec<Text> = Vec::new();
    // 線の脚（棒の札も線の札も避ける）
    let segs: Vec<B> = lines
        .iter()
        .flat_map(|&qi| {
            let p = pts_of(&series[qi]);
            p.windows(2)
                .filter_map(|w| match (w[0], w[1]) {
                    (Some(a), Some(b)) => Some((a.0, a.1, b.0, b.1)),
                    _ => None,
                })
                .collect::<Vec<_>>()
        })
        .collect();
    let lead: Option<(Vec<Option<f64>>, bool, String)> = if !stacked.is_empty() {
        Some((tops.iter().map(|v| Some(*v)).collect(), series[stacked[0]].right, String::new()))
    } else if series[0].mark == Mark::Bar {
        Some((series[0].v.clone(), series[0].right, series[0].name.clone()))
    } else {
        None
    };
    if let Some((lv, lr, lname)) = lead.filter(|l| want(&l.2)) {
        let thin = thin_of(&lv, slot, |v| lf(v, &lname));
        // 札の幅の中で、積んだ高さがいちばん高い所（積み上げ面の谷に置くと、札の白い縁が両脇の斜面を欠いた）。棒はその日の高さ
        let roof = |i: usize, hw: f32| {
            let at = |k: usize| y(lv[k].unwrap_or(0.), lr);
            if first_stack != Some(Mark::Sarea) {
                return at(i);
            }
            let edge = |k: usize| at(i) + (at(k) - at(i)) * ((hw + 2.) / (x(k) - x(i)).abs()).min(1.);
            let near = [i.checked_sub(1), Some(i + 1).filter(|k| *k < n)];
            near.into_iter().flatten().map(edge).fold(at(i), f32::min)
        };
        // 一覧の集計表は、高い棒から順に、隣の棒に掛からない数だけを書く（隣の月の棒に乗り、どの棒の数か読み違えた）
        let in_list = super::slice::truthy(&panel["list"]) && first_stack != Some(Mark::Sarea);
        let mut order: Vec<usize> = (0..lv.len()).collect();
        if in_list {
            order.sort_by(|a, b| lv[*b].unwrap_or(0.).abs().total_cmp(&lv[*a].unwrap_or(0.).abs()).then(a.cmp(b)));
        }
        let covers = |i: usize, b: B| {
            (0..n).any(|k| {
                k != i && lv[k].is_some_and(|v| v != 0. && hits(b, &(x(k) - bw / 2., x(k) + bw / 2., y(v, lr).min(z0), y(v, lr).max(z0))))
            })
        };
        let thin = if in_list { 1 } else { thin };
        for (i, v) in order.into_iter().map(|i| (i, &lv[i])) {
            let v = v.unwrap_or(0.);
            if v == 0. || i % thin != 0 || (stacked.is_empty() && in_done[i]) {
                continue;
            }
            // 負の棒は、棒の先（下）に
            let txt = lf(v, &lname);
            let ly = if v < 0. { y(v, lr) + 13. } else { roof(i, js_len(&txt) as f32 * 3.2 + 2.) - 5. };
            if in_list && covers(i, label_box(&txt, x(i), ly)) {
                continue;
            }
            // 線（2 つ目の値）の点がラベルの所を通るなら、ラベルは棒の中へ（入らなければ出さない）
            let hit = v > 0.
                && (lines.iter().any(|&qi| series[qi].v[i].is_some_and(|lvv| (y(lvv, series[qi].right) - (ly - 4.)).abs() < 13.))
                    || crosses(&segs, label_box(&txt, x(i), ly)));
            if !hit {
                if label_at(&mut placed, x(i), ly, &txt, w, f32::NEG_INFINITY, f32::INFINITY) {
                    labels.push(Text { text: txt, x: x(i), y: ly, color: None, inside: false, plate: false });
                }
            } else if stacked.is_empty() && z0 - y(v, lr) >= 18. && bw >= js_len(&txt) as f32 * 6.2 + 2. {
                // 線の点と脚も避ける: 頭のすぐ下に線が通れば、線の下へずらす。置いた枠は線の札の障りにする
                let dots: Vec<f32> = lines.iter().filter_map(|&qi| series[qi].v[i].map(|lvv| y(lvv, series[qi].right))).collect();
                let hw = (js_len(&txt) as f32 * 3.2 + 2.).min(bw / 2.);
                let at = |b: f32| (x(i) - hw, x(i) + hw, b - 11., b + 2.);
                let clear = |b: f32| dots.iter().all(|dy| dy + 4. <= b - 12. || dy - 4. >= b + 3.) && !crosses(&segs, at(b));
                if let Some(by) = in_bar_y(y(v, lr) + 15., z0, clear) {
                    placed.push(at(by));
                    labels.push(Text { text: txt, x: x(i), y: by, color: Some(series[0].color), inside: true, plate: false });
                }
            }
        }
    }
    // 線・面の系列: どの系列にも付ける。置き場は系列ごとの書式（上・下）か自動（その点で値がいちばん小さい系列は下・ほかは上）。
    // 点は障り・線の脚は避けられれば避ける・棒も障り。系列が 2 つ以上なら字を系列の色に。同じ日に同じ値の系列は 1 つにまとめる（字は墨）
    let line_q: Vec<usize> = lines.iter().copied().filter(|&qi| want(&series[qi].name)).collect();
    let lead_n = placed.len();
    for &qi in &lines {
        for p in pts_of(&series[qi]).into_iter().flatten() {
            placed.push((p.0 - 3.5, p.0 + 3.5, p.1 - 3.5, p.1 + 3.5));
        }
    }
    let pts_end = placed.len();
    let bar_boxes: Vec<B> = bars
        .iter()
        .flat_map(|&qi| {
            let q = &series[qi];
            (0..n).filter_map(move |i| {
                let (v, z) = (q.v[i].filter(|v| *v != 0.)?, zero(q.right));
                Some((x(i) - bw / 2., x(i) + bw / 2., y(v, q.right).min(z), y(v, q.right).max(z)))
            })
        })
        .collect();
    // 札には 2px の白い縁がある: 棒の頭のすぐ上に置けば頭を欠き、棒の幅いっぱいに置けば棒が上下 2 つに見えた
    let on_bar = |b: B| bar_boxes.iter().any(|o| hits((b.0, b.1, b.2, b.3 + 2.), o));
    let in_bar = |b: B| bar_boxes.iter().any(|o| o.0 <= b.0 - 4. && b.1 + 4. <= o.1 && o.2 <= b.2 - 3. && b.3 <= o.3);
    let mut shown: Vec<(usize, u64)> = Vec::new();
    // 1 点の札を置く → 置けたか（同じ値の系列の札が済んでいれば置けたのと同じ）。
    let mut place = |qi: usize, v: f64, i: usize, turn: Turn| -> bool {
        let q = &series[qi];
        let pos = label_pos(&q.name);
        let tint = (series.len() > 1).then_some(q.color);
        let same = line_q.iter().any(|&r| r != qi && series[r].v[i] == Some(v));
        if same && shown.contains(&(i, v.to_bits())) {
            return true;
        }
        let cy = y(v, q.right);
        let others: Vec<f64> = line_q.iter().filter(|&&r| r != qi).filter_map(|&r| series[r].v[i].filter(|o| *o != v)).collect();
        let low = pos == "below" || (pos != "top" && !others.is_empty() && others.iter().all(|o| v < *o));
        let txt = lf(v, &q.name);
        // 自動は最初の日より左・最後の日より右へ逃がさない（左の端の日の札が左へ逃げ、目盛りの数に見えた）
        let auto = !matches!(turn, Turn::Clean | Turn::Last) && !matches!(&*pos, "top" | "below");
        // 線が 5 本以上なら、すぐ下（40px まで）に別の線の点がある札を点の下に置かない（下の点の値に見えた）
        let under = line_q.len() >= 5
            && lines.iter().any(|&r| series[r].v[i].is_some_and(|o| (cy + 0.5..cy + 40.).contains(&y(o, series[r].right))));
        let clean = turn == Turn::Clean;
        // 右の目盛りがあれば、字の右の端を描く所の中に収める（「3.2万%」が右の「4万%」に触れた。全角と % は 2 つ分）
        let wide = (js_len(&txt) + txt.chars().filter(|c| !matches!(c, ' '..='~') || *c == '%').count()) as f32 * 3.2 + 2.;
        let lim = if has_right { pl + iw - wide } else { f32::INFINITY };
        let x0 = x(i).min(lim);
        let out = |b: B| {
            (b.0 + b.1) / 2. > lim + 0.5
                || clean && on_bar(b) && !in_bar(b)
                || auto && ((b.0 + b.1) / 2. < x(0) - 0.5 || (b.0 + b.1) / 2. > x(n - 1) + 0.5 || under && b.3 - 2. > cy)
        };
        let side = if auto {
            ""
        } else if low {
            "below"
        } else {
            "top"
        };
        let mut order = spots(x0, cy, &txt, low, side, |b| !(crosses(&segs, b) || out(b)), |b| on_bar(b).then(|| in_bar(b)));
        order.retain(|o| !(clean && o.1));
        // いちばん高い点が棒の中にあって置けないときは、その棒の値の札の上へ（低い点だけに値が付き、最大が読めなかった）
        let in_col = |o: &&B| o.0 < x(i) && x(i) < o.1 && o.2 <= cy && cy <= o.3;
        // ほかの線の点がその上にある日は飛ばさない（合計の 114 が積の点の上に乗り、積の値に見えた）
        let above = || lines.iter().any(|&r| r != qi && series[r].v[i].is_some_and(|o| y(o, series[r].right) < cy));
        if turn == Turn::Peak && auto && !above() && bar_boxes.iter().any(|o| in_col(&o)) {
            let b = label_box(&txt, x(i), 0.);
            let over = placed.iter().chain(&bar_boxes).filter(|o| o.0 < b.1 && o.1 > b.0).map(|o| o.2).fold(f32::MAX, f32::min);
            if !crosses(&segs, label_box(&txt, x0, over - 5.)) {
                order.push(((x0, over - 5.), false));
            }
        }
        let top = (pt - 18.01).max(0.); // 上の端の値の札も入る
        let at = order.into_iter().find(|(p, _)| label_at(&mut placed, p.0, p.1, &txt, w, top, base0 - 3.)); // 底の線に掛けない
        if let Some((p, plate)) = at {
            // 棒の中の札は、棒の数と同じ形（系列の色の地に白い字）。白い縁の字は棒・線・点と重なって読みにくかった
            let inside = !plate && in_bar(label_box(&txt, p.0, p.1));
            let color = if inside {
                Some(super::look::text_ink(q.color))
            } else if same {
                None
            } else {
                tint
            };
            labels.push(Text { text: txt, x: p.0, y: p.1, color, inside, plate });
            if same {
                shown.push((i, v.to_bits()));
            }
        }
        at.is_some()
    };
    // どの系列も、いちばん高い点の札を先に置く（間引きと早い者勝ちで、低い点に札が付き山に付かなかった）
    let mut peaks: Vec<(usize, f64, usize)> = line_q
        .iter()
        .filter_map(|&qi| {
            let on = series[qi].v.iter().enumerate().filter_map(|(i, v)| v.map(|v| (v, i)));
            on.reduce(|a, b| if b.0 > a.0 { b } else { a }).map(|(v, i)| (qi, v, i))
        })
        .collect();
    peaks.sort_by(|a, b| b.1.total_cmp(&a.1));
    let peaks: Vec<(usize, usize, bool)> = peaks.into_iter().map(|(qi, v, i)| (qi, i, place(qi, v, i, Turn::Peak))).collect();
    for &qi in &line_q {
        let q = &series[qi];
        let th = thin_of(&q.v, slot, |v| lf(v, &q.name));
        let (at, done) = peaks.iter().find(|x| x.0 == qi).map_or((n, false), |x| (x.1, x.2));
        let on = |i: usize| q.v[i].map(|v| (v, i));
        let more = (0..n).step_by(th).filter(|i| *i != at).filter_map(on).filter(|(v, i)| place(qi, *v, *i, Turn::Rest)).count();
        // 自動で 1 つも置けない系列（棒が細かく並ぶ図）は、大きい値から順に、札を敷いてでも 1 つは出す（数値を付けたのに何も出ないと、消えたと見える）
        // 線が 5 本以上なら出さない（点が混んだ所の横に出た数が、隣の点の値に見えた）
        if more == 0 && !done && line_q.len() < 5 {
            let mut pts: Vec<(f64, usize)> = (0..n).filter_map(on).collect();
            pts.sort_by(|a, b| b.0.total_cmp(&a.0));
            let _ = [Turn::Clean, Turn::Last].iter().any(|t| pts.iter().any(|(v, i)| place(qi, *v, *i, *t)));
        }
    }
    // 横の札（trendTicks）: 間引く（1 札 70px・傾けた字は 18px）
    let every = n.div_ceil(((iw / if rot > 0 { 18. } else { 70. }).floor() as usize).max(4)).max(1);
    t.xticks = match ca {
        Some(c) => c.ticks,
        None => names.into_iter().enumerate().map(|(i, nm)| if i % every == 0 { nm } else { String::new() }).collect(),
    };
    if months {
        (t.seps, t.months) = month_bands(&axis, &layout, w);
    }
    // 基準線: 左の目盛りの系列（無ければ 1 つ目）の目盛りで引く。描く所の外の線は描かない・線は値の札の所で切り・名前は右の外
    let ref_right = series.iter().find(|q| !q.right).unwrap_or(&series[0]).right;
    let mut refs: Vec<RefLine> =
        ref_lines(fm, |v| y(v, ref_right)).into_iter().filter(|r| r.at >= pt - 0.5 && r.at <= base0 + 0.5).collect();
    // 値の札の枠（目盛りの字と点の枠は除く: 今の画面の placed.filter(!pt)）
    let boxes: Vec<B> = placed[ticks_n..lead_n].iter().chain(&placed[pts_end..]).copied().collect();
    ref_cut(&mut refs, &boxes, pl, w - pr);
    ref_names(&mut refs, w - pr + name_off);
    // 凡例（trendLegend）: 積み上げ棒＋全体の線は「1 つ目の値の名（左）」の見出しの後ろに積む系列を並べ、全体の線は「名前（右）」
    let side = |q: &Ser| if q.right { "（右）" } else { "（左）" };
    let mk = |q: &Ser| if q.mark == Mark::Line { LegMark::Line } else { LegMark::Bar };
    let form = |q: &Ser| match lines.iter().position(|&i| std::ptr::eq(&series[i], q)) {
        Some(k) if q.mark == Mark::Line => DotForm::of(k),
        _ => DotForm::Round,
    };
    if want_legend {
        t.legend = if series.iter().any(|q| q.extra) && series.iter().any(|q| q.stacked) {
            let head = Leg { name: format!("{}（左）", series::name(ms, &ms[0])), color: 0, mark: LegMark::Cap, form: DotForm::Round };
            std::iter::once(head)
                .chain(series.iter().filter(|q| q.stacked).map(|q| Leg {
                    name: q.name.clone(),
                    color: q.color,
                    mark: LegMark::Bar,
                    form: DotForm::Round,
                }))
                .chain(series.iter().filter(|q| !q.stacked).map(|q| Leg {
                    name: format!("{}{}", q.name, side(q)),
                    color: q.color,
                    mark: mk(q),
                    form: form(q),
                }))
                .collect()
        } else {
            // データどうしの計算（不良率など）を先に（系列が多くて後ろが入りきらないときも、見たい数の名が残る）
            let calc = |q: &&Ser| s(&ms[q.j], "role") == "calc";
            series
                .iter()
                .filter(calc)
                .chain(series.iter().filter(|q| !calc(q)))
                .map(|q| Leg {
                    name: format!("{}{}", q.name, if has_right { side(q) } else { "" }),
                    color: q.color,
                    mark: mk(q),
                    form: form(q),
                })
                .collect()
        };
    }
    let zero = zero(ref_right);
    Trend { empty: false, lo, max, rmax, rlo, zero, series, shapes, insides, refs, labels, ..t }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::screen::estimate;
    use serde_json::json;

    /// 字の幅は見積もりで組む（窓の字体に頼らない）。
    fn trend(p: &Value, d: &Value, w: f32, h: f32) -> Trend {
        super::trend(p, d, w, h, &estimate)
    }

    /// 日付 9/20〜9/30 の行と、値の並び（1 つ目の値だけ）。
    fn days(v: impl Fn(u32) -> Option<f64>, agg: &str) -> Value {
        let cells: Vec<Value> = (20..=30).filter_map(|d| v(d).map(|x| json!({"c": [], "r": [format!("2026-09-{d}")], "v": [x]}))).collect();
        json!({"cells": cells, "dims": {"rows": [{"column": "@workday", "part": ""}], "cols": []}, "measures": [{"agg": agg, "column": "重量"}]})
    }

    /// 値の札（字と置き場）。
    fn labs(t: &Trend) -> Vec<(&str, (f32, f32))> {
        t.labels.iter().map(|x| (x.text.as_str(), (x.x, x.y))).collect()
    }

    fn rects(t: &Trend) -> Vec<(&Option<Key>, u32, f32)> {
        t.shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Rect { key, color, h, .. } => Some((key, *color, *h)),
                _ => None,
            })
            .collect()
    }

    /// 行の段が 2 つ: 上の段の小計で描き（葉を足し上げない）、明細の鍵は上の段だけ。
    #[test]
    fn trend_two_row_levels_use_the_subtotal() {
        let d = json!({
            "cells": [
                {"r": ["2026-09-20", "ANF"], "c": [], "v": [10.]}, {"r": ["2026-09-20", "CR2"], "c": [], "v": [30.]},
                {"r": ["2026-09-21", "ANF"], "c": [], "v": [12.]}, {"r": ["2026-09-20"], "c": [], "v": [25.]},
                {"r": ["2026-09-21"], "c": [], "v": [12.]}, {"r": [], "c": [], "v": [21.]}
            ],
            "dims": {"rows": [{"column": "@workday", "part": ""}, {"column": "@equip"}], "cols": []},
            "measures": [{"agg": "avg", "column": "重量"}]
        });
        let t = trend(&json!({"source": "work"}), &d, 678., 309.);
        assert_eq!(t.series[0].v, [Some(25.), Some(12.)], "平均の小計は 25（葉の和 40 ではない）");
        let keys: Vec<&Key> = t.shapes.iter().filter_map(|s| if let Shape::Dot { key, .. } = s { key.as_ref() } else { None }).collect();
        assert_eq!(keys[0].r, ["2026-09-20"]);
        assert!(t.months.is_empty() && t.seps.is_empty());
        assert_eq!(below_note(&d), "設備は合わせて描いています");
        assert_eq!(below_note(&json!({"dims": {"rows": [{"column": "@workday", "part": ""}]}})), "");
    }

    /// 月が何十も並ぶ図の月の名前は、短い字にして、重なる物は出さない（全部重なって読めなかった）。
    #[test]
    fn many_month_names_never_overlap() {
        let of = |n: usize| {
            spread(
                (0..n).map(|i| (44. + 1000. * (i as f32 + 0.5) / n as f32, format!("20{}年{}月", 24 + i / 12, i % 12 + 1))).collect(),
                (44., 1044.),
            )
        };
        assert_eq!(of(3).iter().map(|x| x.1.as_str()).collect::<Vec<_>>(), ["2024年1月", "2024年2月", "2024年3月"]);
        for n in [16, 29, 60] {
            let got = of(n);
            assert!(got[0].1 == "24/1" && got.len() >= 14, "{n}: {got:?}");
            let w = |t: &str| estimate(t, 11.5, true) / 2.;
            assert!(got.windows(2).all(|p| p[0].0 + w(&p[0].1) < p[1].0 - w(&p[1].1)), "{n}: {got:?}");
        }
    }

    /// 月で区切った日: 日を横に並べ、月の境目の線と名前を出す。明細の鍵は付けない。
    #[test]
    fn trend_split_by_month_has_bands() {
        let cell = |k: &str, v: f64| json!({"r": [&k[..7], k], "c": [], "v": [v]});
        let d = json!({
            "cells": [cell("2026-09-29", 3.), cell("2026-10-02", 5.), {"r": ["2026-09"], "c": [], "v": [3.]}],
            "dims": {"rows": [{"column": "作業日", "part": "ym"}, {"column": "作業日", "part": "date"}], "cols": []},
            "measures": [{"agg": "count", "column": ""}]
        });
        let t = trend(&json!({"source": "work"}), &d, 678., 309.);
        assert_eq!((t.n, t.layout.pt), (4, 30.), "無い日（9/30・10/1）も並べる");
        assert_eq!(t.series[0].v, [Some(3.), Some(0.), Some(0.), Some(5.)]);
        assert_eq!(t.months.iter().map(|m| m.1.as_str()).collect::<Vec<_>>(), ["2026年9月", "2026年10月"]);
        assert_eq!(t.seps, [t.layout.pl + t.layout.iw / 2.]);
        assert!(rects(&t).iter().all(|r| r.0.is_none()), "2 段の鍵の日には明細を付けない");
        // 1 日だけの月の名前も、描く所の内側に収める
        let one = json!({"cells": [cell("2026-09-30", 3.), cell("2026-10-20", 3.)], "dims": d["dims"], "measures": d["measures"]});
        let t = trend(&json!({"source": "work"}), &one, 678., 309.);
        assert_eq!(t.months[0].0, t.layout.pl + 42.);
        // 作業日の年月は「月で区切った日」にしない（日の段は part の無い作業日だけ）
        let dim = |a: &str, b: &str| json!({"dims": {"rows": [{"column": "@workday", "part": a}, {"column": "@workday", "part": b}]}});
        assert_eq!((day_at(&dim("ym", "")), day_at(&dim("ym", "year")), day_at(&dim("", ""))), (1, 0, 0));
    }

    /// 項目の軸の字: 入れば 1 段・折って入れば折る・入らなければ斜めで「…」・狭ければ間引く。
    #[test]
    fn trend_category_axis_names() {
        let names = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let c = cat_axis(&names(&["ANF", "CR2"]), 44., 200., 200., 11., 0, &[], &estimate);
        assert_eq!((c.extra, c.rot, c.ticks), (0., 0, names(&["ANF", "CR2"])));
        let c = cat_axis(&names(&["第一工場・焼鈍炉", "CR2"]), 44., 150., 200., 11., 0, &[], &estimate);
        assert_eq!((c.extra, c.rot), (13., 0));
        assert_eq!(c.ticks, names(&["第一工場・\n焼鈍炉", "CR2"]), "中黒の後ろで折る");
        assert_eq!(wrap_n("1000〜1500", 60., 2, 11., &super::super::screen::estimate), ["1000〜", "1500"], "区間は「〜」の後ろで折る");
        let long = "とても長い名前の設備のグループの名前";
        let c = cat_axis(&names(&[long, long, long, long]), 44., 200., 200., 11., 0, &[], &estimate);
        assert_eq!(c.rot, 35);
        assert!(c.ticks[3].ends_with('…') && c.extra > 30. && c.extra < 200. * 0.42);
        assert!(c.ticks[0].chars().count() < c.ticks[3].chars().count(), "左の端は図の外へ出ない長さまで");
        let c = cat_axis(&vec!["ANF".to_string(); 60], 44., 300., 200., 11., 0, &[], &estimate);
        assert_eq!(c.ticks.iter().position(|t| t.is_empty()), Some(1), "狭ければ間引く");
        let c = cat_axis(&names(&["ANF", "CR2"]), 44., 200., 200., 11., 90, &[], &estimate);
        assert_eq!(c.rot, 90, "書式の向き");
        let at =
            |n, every, starts: &[usize]| band_ticks(n, every, starts).iter().enumerate().filter(|x| *x.1).map(|x| x.0).collect::<Vec<_>>();
        assert_eq!(at(9, 2, &[0, 4]), [0, 2, 4, 6, 8], "帯の頭から数える");
        assert_eq!(at(9, 3, &[0, 4]), [0, 4, 7], "次の帯の頭に近すぎる 3 は書かない");
        assert_eq!(at(6, 3, &[0, 1, 2, 3]), [0, 3], "短い帯が続けば頭も間引く");
    }

    #[test]
    fn trend_days_ticks_and_labels() {
        let cells: Vec<Value> = (20..=30)
            .map(|d| json!({"c": [], "r": [format!("2026-09-{d}")], "v": [if d == 25 { 0 } else { d }]}))
            .chain([json!({"c": [], "r": ["2026-10-02"], "v": [32]}), json!({"c": [], "r": [], "v": [300]})])
            .collect();
        let d = json!({"cells": cells, "dims": {"rows": [{"column": "@workday", "part": ""}], "cols": []}, "measures": [{"agg": "lots"}]});
        let t = trend(&json!({"source": "work"}), &d, 678., 309.);
        assert_eq!(t.n, 13, "9/20〜10/2 を 1 日ずつ（欠けた 10/1 も軸に残す）");
        assert_eq!((t.series.len(), t.series[0].mark), (1, Mark::Bar));
        assert_eq!(t.series[0].v[11], Some(0.), "足し上げる数え方の無い日は 0");
        assert_eq!(t.max, 40.);
        assert_eq!(t.ticks.iter().map(|t| t.1.as_str()).collect::<Vec<_>>(), ["0", "10", "20", "30", "40"]);
        assert!(t.rticks.is_empty() && t.legend.is_empty(), "右の目盛りも凡例も無い（値 1 つ・列の段なし）");
        let ticks: Vec<&str> = t.xticks.iter().map(String::as_str).filter(|t| !t.is_empty()).collect();
        assert_eq!(ticks, ["9/20", "9/22", "9/24", "9/26", "9/28", "9/30", "10/2"]);
        assert_eq!(rects(&t).len(), 11, "0 の日は棒を描かない");
        assert!(labs(&t).iter().all(|l| l.1 .0 != t.layout.x(5, 13)), "0 の日は札を出さない");
        assert_eq!(labs(&t)[0], ("20", (t.layout.x(0, 13), t.y(20., false) - 5.)));
        assert_eq!((t.layout.pt, t.layout.ih), (22., 261.));
        assert!((t.layout.bw - 33.27).abs() < 0.01);
        let (k, c, _) = rects(&t)[0];
        assert_eq!(
            (k, c),
            (&Some(Key { r: vec!["2026-09-20".into()], c: vec![], m: 0 }), look::series_colors(&json!({"source": "work"}))[0])
        );
    }

    /// 横軸の日付の形と字の向き（段 G2c-3c-2。今の画面の tickText・tiltPad・trendTicks）: 札の字は書式の日付の形・
    /// 傾けると下を札の字数の分だけ空け（45° は 1 字 5.5px・90° は 8px）、間引きを詰める（1 札 18px）。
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

        let d = days(|d| Some(d as f64), "lots");
        let t = trend(&json!({"source": "work", "fmt": {"xdate": "mdw", "xrot": "45"}}), &d, 678., 309.);
        assert_eq!((t.rot, t.layout.pb), (45, 26. + 38.5));
        assert!(t.xticks.iter().all(|x| !x.is_empty()), "傾けると 1 札 18px なので 11 日すべてに札");
        assert_eq!(t.xticks[0], "9/20(日)");
        let t = trend(&json!({"source": "work", "fmt": {"xdate": "ymd", "xrot": 90}}), &d, 678., 309.);
        assert_eq!((t.rot, t.layout.pb, t.xticks[10].as_str()), (90, 26. + 72., "2026/9/30"));
        // 目盛りの数: 描く高さ 102px は 3 本・112px なら 5 本
        let p = json!({"source": "work"});
        assert_eq!(trend(&p, &d, 678., 150.).ticks.len(), 3);
        assert_eq!(trend(&p, &d, 678., 160.).ticks.len(), 5);
        // 年月の段は、最初の月から最後の月まで間も空けて並べる（今の画面の axisOf）
        let cells = [json!({"c": [], "r": ["2026-07"], "v": [3]}), json!({"c": [], "r": ["2026-10"], "v": [5]})];
        let ym = json!({"cells": cells, "dims": {"rows": [{"column": "日付", "part": "ym"}], "cols": []}, "measures": [{"agg": "lots"}]});
        let t = trend(&p, &ym, 678., 309.);
        assert_eq!(t.xticks, ["26/07", "26/08", "26/09", "26/10"]);
        assert_eq!(t.series[0].v, [Some(3.), Some(0.), Some(0.), Some(5.)]);
    }

    /// 時の縦棒への書式: 目盛りの最小・最大・補助線を外す・数値ラベルを両方（棒の中は入る日だけ）・基準線（範囲の外は端に留める）・
    /// 系列の数値「出さない」・形を線。
    #[test]
    fn trend_follows_the_chart_format() {
        let d = days(|d| Some(d as f64), "lots");
        let fm = json!({"ymin": 10, "ymax": 50, "grid": false, "labels": "both", "refs": [{"value": 30, "label": "目安"}, {"value": 100}]});
        let t = trend(&json!({"source": "work", "fmt": fm}), &d, 678., 309.);
        assert_eq!((t.lo, t.max, t.grid), (10., 50., false));
        assert_eq!(t.ticks.iter().map(|t| t.1.as_str()).collect::<Vec<_>>(), ["10", "20", "30", "40", "50"]);
        // 縦の位置は範囲に留める（今の画面の y も clamp）ので、範囲の外（100）の基準線は上の端に描く
        let refs: Vec<(&str, f32)> = t.refs.iter().map(|r| (r.text.as_str(), r.at)).collect();
        assert_eq!(refs, [("目安 30", 22. + 261. * 0.5), ("100（枠の外）", 22.)]);
        // 数値ラベルが両方: 棒の中に入る日は中だけ（同じ数を上に重ねない。段 G2c-3c-2）・入らない低い棒は上
        let x0 = t.layout.x(0, 11);
        assert!(t.insides.iter().any(|x| x.text == "20" && x.x == x0) && !labs(&t).iter().any(|l| l.1 .0 == x0));
        let low = trend(&json!({"source": "work", "fmt": fm}), &d, 678., 100.);
        assert!(!low.insides.iter().any(|x| x.x == x0) && labs(&low).iter().any(|l| l == &("20", (x0, low.y(20., false) - 5.))));
        assert_eq!(t.y(5., false), t.layout.pt + t.layout.ih, "下の端より小さい値は底に留める");
        let ms = arr(&d["measures"]);
        let name = series::name(ms, &ms[0]);
        let off = json!({"visual": "time", "source": "work", "fmt": {"series": {name.clone(): {"label": "off", "kind": "line"}}}});
        let t = trend(&off, &d, 678., 309.);
        assert!(t.labels.is_empty(), "系列の数値を出さない");
        assert_eq!(t.series[0].mark, Mark::Line);
    }

    /// 系列の形（段 G2c-3c-2。今の画面の trendSeries・trendScale・trendMarks・trendLabels）: 線・面・破線・右の目盛り
    /// （0 からのきりの良い最大・右を 56px 空ける・範囲の外へも留めない・左の目盛りは描かず補助線は右）・足し上げない数え方の欠けた日（線を切る）・
    /// 線のラベルは点と線の脚を避けて置く。
    #[test]
    fn trend_draws_lines_like_the_web() {
        let d = days(|d| Some(d as f64), "lots");
        let ms = arr(&d["measures"]);
        let name = series::name(ms, &ms[0]);
        let ser = |f: Value| json!({"visual": "time", "source": "work", "fmt": {"ymax": 100, "series": {name.clone(): f}}});
        let t = trend(&json!({"visual": "time", "source": "work"}), &d, 678., 309.);
        let q = &t.series[0];
        assert_eq!((q.mark, q.dash, q.right, t.layout.pr), (Mark::Bar, false, false, 16.));
        let t = trend(&ser(json!({"kind": "line", "dash": true, "axis": "right"})), &d, 678., 309.);
        let q = &t.series[0];
        assert_eq!((q.mark, q.dash, q.right, t.layout.pr, t.layout.iw), (Mark::Line, true, true, 56., 678. - 44. - 56.));
        assert_eq!(t.rmax, 40., "右の目盛りは書式の縦軸の範囲（ymax 100）でなく 0 からのきりの良い最大");
        assert!(t.ticks.is_empty() && t.rticks.len() == 5, "左の目盛りの系列が無ければ左を描かない");
        assert_eq!(t.y(30., true), t.layout.pt + t.layout.ih * 0.25);
        assert_eq!(t.y(60., true), t.layout.pt - t.layout.ih * 0.5, "右の目盛りは範囲の外へも留めない");
        assert!(t.insides.is_empty());
        let lines: Vec<&Shape> = t.shapes.iter().filter(|s| matches!(s, Shape::Line { .. })).collect();
        assert!(matches!(lines[..], [Shape::Line { dash: true, halo: false, width: 2.2, .. }]));
        assert_eq!(t.shapes.iter().filter(|s| matches!(s, Shape::Dot { r: 2.8, .. })).count(), 11);
        let t = trend(&ser(json!({"kind": "area"})), &d, 678., 309.);
        assert_eq!(t.series[0].mark, Mark::Area);
        assert!(matches!(t.shapes[0], Shape::Fill { op: 0.3, .. }), "面は線の前・1 系列は .3");
        // 線のラベル: どの日にも置き、点の真上（-7）か真下（+15）・ほかは横。字の枠は線の脚に掛からない
        let t = trend(&ser(json!({"kind": "line"})), &d, 678., 309.);
        assert_eq!(t.labels.len(), 11);
        assert!(labs(&t).contains(&("20", (t.layout.x(0, 11), t.y(20., false) - 7.))));
        assert!(t.labels.iter().all(|x| x.color.is_none()), "系列が 1 つなら字は値の色");
        let t = trend(&ser(json!({"kind": "line", "label": "below"})), &d, 678., 309.);
        assert!(labs(&t).contains(&("20", (t.layout.x(0, 11), t.y(20., false) + 15.))), "書式で下");
        // 足し上げない数え方（平均）の欠けた日は値が無い（0 にしない）。棒でなく線（今の画面の trendSeries）・線はそこで切る
        let avg = days(|d| (d != 25).then_some(d as f64), "avg");
        let t = trend(&json!({"visual": "time", "source": "work"}), &avg, 678., 309.);
        assert_eq!(t.series[0].mark, Mark::Line);
        assert_eq!(t.series[0].v.iter().map(Option::is_none).collect::<Vec<_>>(), (20..=30).map(|d| d == 25).collect::<Vec<_>>());
        assert_eq!(t.shapes.iter().filter(|s| matches!(s, Shape::Line { .. })).count(), 2, "欠けた日で 2 本に切る");
        assert_eq!(t.labels.len(), 10);
    }

    /// 基準線（段 G2c-3c-2。今の画面の refPad・refGaps・refNames）: 名前は描く所の右の外・線は値の札を横切る所で切る
    /// （点の枠では切らない: 今の画面の placed.filter(!pt)）。
    #[test]
    fn ref_lines_break_at_labels() {
        let d = days(|d| Some(d as f64), "lots");
        let name = series::name(arr(&d["measures"]), &d["measures"][0]);
        let p = |labels: &str, kind: &str| {
            let sf = json!({name.clone(): {"kind": kind}});
            json!({"source": "work", "fmt": {"ymax": 40, "labels": labels, "refs": [{"value": 29, "label": "目安"}], "series": sf}})
        };
        let t = trend(&p("top", ""), &d, 678., 309.);
        let (x0, x1) = (t.layout.pl, 678. - t.layout.pr);
        assert!((t.layout.pr - 52.46).abs() < 1e-3 && (t.layout.cut - 36.46).abs() < 1e-3);
        let r = &t.refs[0];
        assert_eq!((r.tx, r.ty), (x1 + 4., r.at + 4.), "名前は描く所の右の外");
        // 線は 27・28 の値の札の所で切れ、どの区間も札の枠を通らない
        assert_eq!(r.segs.len(), 3, "{:?}", r.segs);
        assert_eq!((r.segs[0].0, r.segs[2].1), (x0, x1));
        for (text, (x, y)) in labs(&t).into_iter().filter(|(_, (_, y))| (y - 12. ..=y + 3.).contains(&r.at)) {
            let lw = js_len(text) as f32 * 6.4 + 4.;
            assert!(r.segs.iter().all(|s| s.1 <= x - lw / 2. || s.0 >= x + lw / 2.), "{text} を横切る ({x}, {y})");
        }
        let none = trend(&p("none", ""), &d, 678., 309.);
        assert_eq!(none.refs[0].segs, [(none.layout.pl, 678. - none.layout.pr)], "値の札が無ければ切らない");
        // 線の系列で札を出さなければ、点の枠があっても切らない
        let t = trend(&p("none", "line"), &d, 678., 309.);
        assert!(t.shapes.iter().any(|s| matches!(s, Shape::Dot { .. })) && t.refs[0].segs.len() == 1);
    }

    /// 線のラベルの置き場の候補（spots）・札を置く（label_at）・破線の切れ（dash_runs）。
    #[test]
    fn line_label_spots_and_dashes() {
        // 今の画面の trendLabels の線の系列 1 本ぶん（点を障りにし、候補を順に試す）
        fn place(
            pts: &[Option<(f32, f32)>],
            texts: &[&str],
            thin: usize,
            pos: &str,
            w: f32,
            top: f32,
            bottom: f32,
        ) -> Vec<Option<(f32, f32)>> {
            let mut placed: Vec<B> = pts.iter().flatten().map(|&(x, y)| (x - 3.5, x + 3.5, y - 3.5, y + 3.5)).collect();
            let segs: Vec<B> = pts
                .windows(2)
                .filter_map(|p| match (p[0], p[1]) {
                    (Some(a), Some(b)) => Some((a.0, a.1, b.0, b.1)),
                    _ => None,
                })
                .collect();
            let mut out = Vec::new();
            for (i, p) in pts.iter().enumerate() {
                let Some((x, y)) = *p else {
                    out.push(None);
                    continue;
                };
                if i % thin != 0 {
                    out.push(None);
                    continue;
                }
                let order = spots(x, y, texts[i], pos == "below", pos, |b| !crosses(&segs, b), |_| None);
                out.push(order.into_iter().map(|o| o.0).find(|q| label_at(&mut placed, q.0, q.1, texts[i], w, top, bottom)));
            }
            out
        }
        // 図の中でも: 谷の日は真上を線の脚が通るので下に置く（山の日は上）
        let d = days(|d| Some(if d % 2 == 0 { 30. } else { 5. }), "lots");
        let name = series::name(arr(&d["measures"]), &d["measures"][0]);
        let t = trend(&json!({"source": "work", "fmt": {"labels": "top", "series": {name: {"kind": "line"}}}}), &d, 678., 309.);
        for (i, v) in t.series[0].v.iter().enumerate() {
            let (x, y) = (t.layout.x(i, t.n), t.y(v.unwrap(), false));
            let l = t.labels.iter().find(|l| (l.x - x).abs() < 1.).expect("どの日にも札");
            assert_eq!(l.y > y, *v == Some(5.), "{i} 日目");
        }
        let flat = [Some((50., 100.)), Some((100., 100.)), None, Some((150., 100.))];
        let tx = ["1", "2", "", "3"];
        assert_eq!(place(&flat, &tx, 1, "", 300., 1., 200.), [Some((50., 93.)), Some((100., 93.)), None, Some((150., 93.))]);
        assert_eq!(place(&flat, &tx, 2, "below", 300., 1., 200.), [Some((50., 115.)), None, None, None], "2 本おき・下");
        assert_eq!(place(&flat, &tx, 1, "", 300., 95., 200.)[0], Some((50., 115.)), "上が描く所を出るなら下");
        // 真上を線の脚が通るなら、脚に掛からない所（ここでは真下）
        assert_eq!(place(&[Some((50., 100.)), Some((52., 60.))], &["1", "2"], 1, "", 300., 1., 200.)[0], Some((50., 115.)));
        // 縦の線の途中の点は、上も下も脚が通る。自分の点から外れる所へは逃がさず、出さない（値は点に指を置けば見える）
        let col = [Some((50., 40.)), Some((50., 100.)), Some((50., 160.))];
        assert_eq!(place(&col, &["1", "2", "3"], 1, "", 300., 1., 300.)[1], None);
        // 横へずらす候補は、どれも自分の点の上か下に掛かったまま
        for (p, _) in spots(50., 100., "145.44", false, "", |_| true, |_| None) {
            let b = label_box("145.44", p.0, p.1);
            assert!(b.0 < 50. && b.1 > 50., "{p:?}");
        }
        // 下に決めていれば、真下が脚に掛かるとき下の側の横（右下: 13px 下）。上へ回さない
        let mid = place(&col, &["1", "2", "3"], 1, "below", 300., 1., 300.)[1].unwrap();
        assert!((mid.0 - (50. + 10.4 / 2. + 6.)).abs() < 1e-4 && mid.1 == 113., "{mid:?}");
        // 鋭い山は下の側（真下・右下・左下）がどれも脚に掛かるので、反対の側（真上）へ。札を敷いて線の間に入れない
        let peak = [Some((0., 100.)), Some((50., 40.)), Some((100., 100.))];
        assert_eq!(place(&peak, &["1", "2", "3"], 1, "below", 300., 1., 300.)[1], Some((50., 33.)));
        // 自動: 線を避けられる所が無ければ候補なし（札を線の上に敷かない）。横の候補は棒に乗らない（隣の日の値に見える）
        assert!(spots(50., 100., "12", false, "", |_| false, |_| None).is_empty());
        let o = spots(50., 100., "12", false, "", |_| true, |_| Some(true));
        assert_eq!(o, [((50., 90.), false), ((50., 118.), false)], "棒の中なら自分の日の上・下だけ");
        assert!(spots(50., 100., "12", false, "", |_| true, |_| Some(false)).is_empty(), "棒に掛かるのに収まらないなら出さない");
        let up = spots(50., 100., "12", false, "", |_| true, |b| (b.3 + 2. > 94.5).then_some(false));
        assert_eq!(up[0], ((50., 90.), false), "棒の頭に縁が掛かるなら 3px 上げる");
        assert_eq!([1., 2., 6., 10., 8.].map(|m| fr_of(200., m).len()), [2, 3, 4, 6, 5], "本数の目盛りは整数の刻み");
        assert_eq!((fr_of(200., 0.).len(), fr_of(60., 6.).len()), (5, 3));
        assert_eq!((whole_top([1., 5.], 6., 0.), whole_top([1.5], 6., 0.), whole_top([1.], 6., -2.)), (6., 0., 0.));
        assert_eq!(dash_runs(&[(0., 0.), (20., 0.)], 6., 4.), [vec![(0., 0.), (6., 0.)], vec![(10., 0.), (16., 0.)]]);
        assert_eq!(dash_runs(&[(0., 0.), (4., 0.), (4., 4.)], 6., 4.), [vec![(0., 0.), (4., 0.), (4., 2.)]], "模様は角をまたいで続く");
    }

    /// 列の段のある答え: 日 × 品種（A・B）。値は ロット数・平均重量（2 つ目は全体〈列の計〉だけ使う）。
    fn split(ms: Value) -> Value {
        let mut cells = Vec::new();
        for d in 20..=23 {
            let r = format!("2026-09-{d}");
            cells.push(json!({"r": [r], "c": ["A"], "v": [d - 18, 10.5]}));
            if d != 22 {
                cells.push(json!({"r": [r], "c": ["B"], "v": [3, 12.0]}));
            }
            cells.push(json!({"r": [r], "c": [], "v": [d - 18 + if d != 22 { 3 } else { 0 }, 11.0 + d as f64]}));
        }
        json!({"cells": cells, "dims": {"rows": [{"column": "@workday", "part": ""}], "cols": [{"column": "品種"}]},
            "orders": [[], ["B", "A"]], "measures": ms})
    }

    /// 列の段の系列（段 G2c-4b-1。今の画面の trendSeries・trendScale・trendMarks・trendLegend）: 1 つ目の値が足し上げる数え方なら
    /// 列ごとに積み上げ（色は列の種類の名前で決まる色・並びは列の段の並び・無い日は 0）、2 つ目からの値は全体の線（右の目盛り・墨の色・白い縁・点 3.4）。
    /// 凡例は「1 つ目の値の名（左）」の見出しの後ろに積む系列、全体の線は「名前（右）」。縦軸の上の端は積んだ高さで決める。
    #[test]
    fn column_series_stack_with_a_total_line() {
        let d = split(json!([{"agg": "lots"}, {"agg": "avg", "column": "重量"}]));
        let p = json!({"visual": "time", "source": "work"});
        let t = trend(&p, &d, 678., 309.);
        let ser: Vec<(&str, Mark, bool, bool, bool)> =
            t.series.iter().map(|q| (q.name.as_str(), q.mark, q.right, q.stacked, q.extra)).collect();
        let avg = series::name(arr(&d["measures"]), &d["measures"][1]);
        assert_eq!(
            ser,
            [("B", Mark::Stack, false, true, false), ("A", Mark::Stack, false, true, false), (avg.as_str(), Mark::Line, true, false, true)]
        );
        let cat = cat_colors_in(&["A".into(), "B".into()], &crate::theme::dash::CAT);
        assert_eq!((t.series[0].color, t.series[1].color), (cat[1].1, cat[0].1), "列の種類の色は名前の順で決まる（並びによらない）");
        // 色がぶつかる名前（A と G は同じ番号）も、葉の並びによらず名前の順で先に取る
        let of = |ns: [&str; 2]| {
            let mut c = few_colors(&d, &ns.map(String::from)).unwrap();
            c.sort();
            c
        };
        assert_eq!(of(["G", "A"]), of(["A", "G"]));
        assert_eq!(t.series[2].color, LINE_INK[0]);
        assert_eq!(t.series[0].v, [Some(3.), Some(3.), Some(0.), Some(3.)], "無い日は 0");
        assert_eq!(t.series[2].v, [Some(31.), Some(32.), Some(33.), Some(34.)], "全体の線は列の計の値");
        assert_eq!((t.max, t.rmax), (8., 40.), "左は積んだ高さ（最大 5+3）・右は線の値");
        // 印の並び: 日ごとに下の系列から積む → 白い縁の線 → 線 → 点
        let r = rects(&t);
        assert_eq!(r.len(), 7, "B の無い日（0）は積まない");
        assert_eq!(
            (r[0].0, r[1].0),
            (
                &Some(Key { r: vec!["2026-09-20".into()], c: vec!["B".into()], m: 0 }),
                &Some(Key { r: vec!["2026-09-20".into()], c: vec!["A".into()], m: 0 })
            )
        );
        let (y1, y0) = (t.y(5., false), t.y(3., false));
        assert!(matches!(&t.shapes[1], Shape::Rect { y, h, op, title, .. } if *y == y1 && (*h - (y0 - y1)).abs() < 1e-4 && *op == 0.88
            && title == "2026/09/20(日): A 2（計 5）"));
        let tail: Vec<&Shape> = t.shapes.iter().skip(7).collect();
        assert!(matches!(tail[0], Shape::Line { halo: true, width: 1.8, .. }), "{:?}", tail[0]);
        assert!(matches!(tail[1], Shape::Dot { r: 3.4, key: Some(Key { c, m: 1, .. }), .. } if c.is_empty()));
        assert_eq!(t.ticks.len(), 5);
        assert_eq!(t.rticks.iter().map(|x| x.1.as_str()).collect::<Vec<_>>(), ["0", "10", "20", "30", "40"]);
        let leg: Vec<(&str, LegMark)> = t.legend.iter().map(|l| (l.name.as_str(), l.mark)).collect();
        let head = format!("{}（左）", series::name(arr(&d["measures"]), &d["measures"][0]));
        let line = format!("{avg}（右）");
        assert_eq!(leg, [(head.as_str(), LegMark::Cap), ("B", LegMark::Bar), ("A", LegMark::Bar), (line.as_str(), LegMark::Line)]);
        assert_eq!(t.h, 309. - LEGEND_H, "凡例の段の分だけ図が低い");
        // 数値ラベル: 積んだ高さ（合計）の上・線の系列の札は系列の色
        assert!(t.labels.iter().any(|x| x.text == "5" && x.color.is_none()));
        assert!(t.labels.iter().any(|x| x.color == Some(LINE_INK[0])));
    }

    /// 棒の中へ入れる札は線の点を避ける（前は棒の頭の点の輪が札の下に隠れた）。
    #[test]
    fn labels_in_bars_avoid_the_dots() {
        let dots = |ds: &'static [f32]| move |b: f32| ds.iter().all(|dy| dy + 4. <= b - 12. || dy - 4. >= b + 3.);
        assert_eq!(in_bar_y(115., 200., dots(&[80.])), Some(115.), "点が離れていれば頭のすぐ下");
        assert_eq!(in_bar_y(115., 200., dots(&[104.])), Some(121.), "点に掛かるなら点の下");
        assert_eq!(in_bar_y(115., 200., dots(&[104., 118.])), Some(135.), "2 本の線の点のどちらにも掛からない");
        assert_eq!(in_bar_y(115., 122., dots(&[104.])), None, "底に入らなければ出さない");
        assert_eq!(in_bar_y(115., 300., |b| b > 156.), None, "頭から離れすぎる所には置かない");
        // 図の中でも: どの札も線の点と脚に掛からず、線の札は隣の日の棒に乗らない
        let ms = json!([{"agg": "lots"}, {"agg": "sum", "column": "重量"}]);
        let cells: Vec<Value> = [(18, 106.), (25, 93.), (23, 144.), (20, 105.), (32, 129.), (21, 121.), (26, 108.), (32, 153.), (21, 100.)]
            .iter()
            .enumerate()
            .map(|(i, (a, b))| json!({"c": [], "r": [format!("2026-09-{}", 20 + i)], "v": [a, b * 1000. + 0.25]}))
            .collect();
        let d = json!({"cells": cells, "dims": {"rows": [{"column": "@workday", "part": ""}], "cols": []}, "measures": ms});
        for (w, h) in (0..60).map(|k| (400. + (k % 10) as f32 * 32., 140. + (k / 10) as f32 * 36.)) {
            let t = trend(&json!({"visual": "time", "source": "work"}), &d, w, h);
            let pts: Vec<(f32, f32)> = t.series[1].v.iter().enumerate().map(|(i, v)| (t.layout.x(i, t.n), t.y(v.unwrap(), true))).collect();
            let bars: Vec<B> = (0..t.n)
                .map(|i| {
                    (
                        t.layout.x(i, t.n) - t.layout.bw / 2.,
                        t.layout.x(i, t.n) + t.layout.bw / 2.,
                        t.y(t.series[0].v[i].unwrap(), false),
                        t.y(0., false),
                    )
                })
                .collect();
            let segs: Vec<B> = pts.windows(2).map(|p| (p[0].0, p[0].1, p[1].0, p[1].1)).collect();
            assert!(t.labels.iter().any(|l| l.inside) && t.labels.iter().any(|l| !l.inside && l.color.is_some()), "{w}: 両方の札が出る");
            for l in &t.labels {
                let mut b = label_box(&l.text, l.x, l.y);
                if !l.inside && l.color.is_some() {
                    assert!(l.x >= pts[0].0 - 0.5 && l.x <= pts[t.n - 1].0 + 0.5, "{w}: {} が目盛りの列へ逃げる", l.text);
                }
                if !l.inside && js_len(&l.text) as f32 * 6.4 > t.layout.bw {
                    assert!(!bars.iter().any(|o| hits(b, o)), "{w}: {} が棒より広いのに棒に掛かる", l.text);
                }
                if l.inside {
                    let i =
                        (0..t.n).min_by(|a, b| (t.layout.x(*a, t.n) - l.x).abs().total_cmp(&(t.layout.x(*b, t.n) - l.x).abs())).unwrap();
                    assert!(pts[i].1 + 4. <= l.y - 12. || pts[i].1 - 4. >= l.y + 3., "{w}: {} が線の点に掛かる", l.text);
                    (b.0, b.1) = (b.0.max(l.x - t.layout.bw / 2.), b.1.min(l.x + t.layout.bw / 2.));
                }
                assert!(!crosses(&segs, b), "{w}: {} が線の脚に掛かる", l.text);
            }
        }
    }

    /// 設備を手で並べ替えても、同じ設備は決まった順のときと同じ色（版 3.182.0。前は CR1 と CR2 の色が入れ替わった）。
    /// 作業実績のほかの元（_eqs が無い）は名前の順。グループの名前はいまの並びのまま先頭に。
    #[test]
    fn hand_order_keeps_the_colors() {
        let names = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let p = |eqs: Value| json!({"eorder": ["CR2", "CR1"], "_eqs": eqs});
        assert_eq!(hand_rank(&p(json!(["CR1", "SL1", "CR2"])), &names(&["CR2", "CR1"])), Some(vec![1, 0]));
        assert_eq!(hand_rank(&p(json!(["CR2", "CR1"])), &names(&["CR2", "CR1"])), Some(vec![0, 1]));
        assert_eq!(hand_rank(&p(json!(["ANF", "CR1"])), &names(&["グループ 1", "CR1", "ANF"])), Some(vec![0, 2, 1]));
        assert_eq!(hand_rank(&json!({"eorder": ["B", "A"]}), &names(&["B", "A"])), Some(vec![1, 0]));
        assert_eq!(hand_rank(&json!({"eorder": []}), &names(&["B", "A"])), None);
        // 図でも: 並べ替えた B・A の答え（split）の色が、決まった順（A・B）のときの色のまま
        let mut d = split(json!([{"agg": "lots"}]));
        d["dims"]["cols"] = json!([{"column": "@equip", "part": ""}]);
        let t = trend(&json!({"visual": "time", "source": "work", "eorder": ["B", "A"], "_eqs": ["A", "B"]}), &d, 678., 309.);
        let pal = look::series_colors(&json!({"source": "work"}));
        assert_eq!(t.series.iter().map(|q| (q.name.as_str(), q.color)).collect::<Vec<_>>(), [("B", pal[2]), ("A", pal[1])]);
    }

    /// 積み上げの段は、上に段が続けば 1px 空けて境を見せる（いちばん上の段は空けない: 計の高さは変わらない）。
    #[test]
    fn stacked_segments_have_a_seam() {
        let t = trend(&json!({"visual": "time", "source": "work"}), &split(json!([{"agg": "lots"}])), 678., 309.);
        let boxes: Vec<(&Key, f32, f32)> = t
            .shapes
            .iter()
            .filter_map(|x| if let Shape::Rect { y, h, key: Some(key), .. } = x { Some((key, *y, *h)) } else { None })
            .collect();
        let day: Vec<(f32, f32)> = boxes.iter().filter(|b| b.0.r == boxes[0].0.r).map(|b| (b.1, b.2)).collect();
        assert_eq!(day.len(), 2);
        assert!((day[0].0 - (day[1].0 + day[1].1) - 1.).abs() < 1e-3, "{day:?}");
    }

    /// 棒が細かく並び、線の値の札を隠さずに置ける所が無い図でも、線の系列に 1 つは値が出る（いちばん大きい値から試す）。
    #[test]
    fn a_line_always_shows_one_label() {
        let ms = json!([{"agg": "lots"}, {"agg": "sum", "column": "重量"}]);
        let cells: Vec<Value> = (0..60)
            .map(|i| json!({"c": [], "r": [format!("2026-{:02}-{:02}", 8 + i / 30, 1 + i % 30)], "v": [100, 20000 + (i * 7 % 11) * 1000]}))
            .collect();
        let d = json!({"cells": cells, "dims": {"rows": [{"column": "@workday", "part": ""}], "cols": []}, "measures": ms});
        let t = trend(&json!({"visual": "time", "source": "work"}), &d, 520., 200.);
        let line: Vec<&str> = t.labels.iter().filter(|l| l.color == Some(t.series[1].color)).map(|l| l.text.as_str()).collect();
        assert_eq!(line, ["3万"], "{:?}", t.labels);
    }

    /// 値の札は縦の目盛りの字に重ならない（版 3.182.0。前は両方の画面で、右の端の日の札が右の目盛りの字に重なった）。
    #[test]
    fn labels_avoid_the_axis_ticks() {
        let ms = json!([{"agg": "lots"}, {"agg": "sum", "column": "重量"}]);
        let at = |v0: f64| {
            let cells: Vec<Value> = (20..=30).map(|d| json!({"c": [], "r": [format!("2026-09-{d}")], "v": [d, v0]})).collect();
            let d = json!({"cells": cells, "dims": {"rows": [{"column": "@workday", "part": ""}], "cols": []}, "measures": ms.clone()});
            trend(&json!({"visual": "time", "source": "work"}), &d, 330., 309.)
        };
        // 右の端の日の札が、右の目盛りの字（1 段 100,000 の並び）の高さのすぐ下・すぐ上に来る値
        for v0 in [387_654., 295_123., 262_345., 305_432.] {
            let t = at(v0);
            assert!(t.labels.iter().any(|x| x.color.is_some()), "{v0}: 線の札は出る");
            for x in &t.labels {
                let b = label_box(&x.text, x.x, x.y);
                for (f, k) in &t.rticks {
                    let (x0, y) = (330. - t.layout.cut - 50., t.layout.pt + t.layout.ih * (1. - f));
                    let tick = (x0, x0 + js_len(k) as f32 * 6.4, y - 5., y + 5.);
                    assert!(!hits(b, &tick), "{v0}: {} が目盛り {k} に重なる", x.text);
                }
            }
        }
    }

    /// 列の段で 1 つ目の値だけ: 積み上げの凡例は名前だけ（目盛りは 1 つなので左右を書かない）。足し上げない数え方は列ごとの線（積まない）。
    /// 凡例は書式で「なし」・図が低い（150 未満）なら出さず、「下」なら図の下。
    #[test]
    fn column_series_legend_and_lines() {
        let d = split(json!([{"agg": "lots"}]));
        let p = |fm: Value| json!({"visual": "time", "source": "work", "fmt": fm});
        let t = trend(&p(json!({})), &d, 678., 309.);
        assert_eq!(t.legend.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["B", "A"]);
        assert!(!t.legend_below && t.rticks.is_empty());
        assert!(trend(&p(json!({"legend": "none"})), &d, 678., 309.).legend.is_empty());
        assert!(trend(&p(json!({})), &d, 678., 119.).legend.is_empty());
        assert!(!trend(&p(json!({})), &d, 678., 120.).legend.is_empty());
        assert!(trend(&p(json!({"legend": "bottom"})), &d, 678., 309.).legend_below);
        // 名前に決めた色が列の種類の色より先・色の組を選べば系列の色（列の葉の順に 2 つ目から）
        let t = trend(&p(json!({"colors": {"A": "#123456"}})), &d, 678., 309.);
        assert_eq!(t.series[1].color, 0x123456);
        let pal = p(json!({"palette": "blue"}));
        let t = trend(&pal, &d, 678., 309.);
        let colors = look::series_colors(&pal);
        assert_eq!((t.series[0].color, t.series[1].color), (colors[1], colors[2]));
        let avg = split(json!([{"agg": "avg", "column": "重量"}]));
        let t = trend(&p(json!({})), &avg, 678., 309.);
        assert!(t.series.iter().all(|q| q.mark == Mark::Line && !q.stacked));
        assert_eq!(t.series[0].v[2], None, "足し上げない数え方の無い日は値なし");
        assert!(rects(&t).is_empty());
    }

    /// 組み合わせ（今の画面の combo）: 1 つ目の系列は棒・ほかは線。目盛りの既定は 1 つ目の系列と桁が 3 倍より違えば右。
    /// 棒の系列が 2 つ以上なら横に並べる。
    #[test]
    fn combo_axes_follow_the_peak_ratio() {
        let ms = json!([{"agg": "lots"}, {"agg": "sum", "column": "重量"}, {"agg": "count"}]);
        let cells: Vec<Value> = (20..=22).map(|d| json!({"c": [], "r": [format!("2026-09-{d}")], "v": [d, d * 100, d * 2]})).collect();
        let d = json!({"cells": cells, "dims": {"rows": [{"column": "@workday", "part": ""}], "cols": []}, "measures": ms});
        let t = trend(&json!({"visual": "combo", "source": "work"}), &d, 678., 309.);
        let sides: Vec<(Mark, bool)> = t.series.iter().map(|q| (q.mark, q.right)).collect();
        assert_eq!(sides, [(Mark::Bar, false), (Mark::Line, true), (Mark::Line, false)]);
        let names: Vec<String> = t.series.iter().map(|q| q.name.clone()).collect();
        let fm = json!({"series": {names[2].clone(): {"kind": "bar"}}});
        let t = trend(&json!({"visual": "combo", "source": "work", "fmt": fm}), &d, 678., 309.);
        let bars: Vec<(f32, f32)> = t
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Rect { x, w, .. } => Some((*x, *w)),
                _ => None,
            })
            .take(1)
            .chain(
                t.shapes
                    .iter()
                    .filter_map(|s| match s {
                        Shape::Rect { x, w, key: Some(Key { m: 2, .. }), .. } => Some((*x, *w)),
                        _ => None,
                    })
                    .take(1),
            )
            .collect();
        let (bw, x0) = (t.layout.bw, t.layout.x(0, 3));
        assert_eq!(bars, [(x0 - bw / 2., bw / 2. - 1.), (x0, bw / 2. - 1.)], "2 つの棒は横に並べる");
        assert_eq!(t.legend.iter().filter(|l| l.mark == LegMark::Line).count(), 1);
        assert!(t.legend.iter().all(|l| l.name.ends_with("（左）") || l.name.ends_with("（右）")), "右の目盛りがあれば左右を書く");
    }

    /// 別のデータどうしの計算（版 3.183.0）: 率は右の目盛り・凡例の先頭。そのデータの始まる前と終わった後は 0 にしない・間の無い日は 0。
    #[test]
    fn linked_calcs_take_the_right_axis_and_lead_the_legend() {
        let c = |m: &str, v: Value| json!({"r": [m], "c": [], "v": v});
        let d = json!({"link": {"ok": true}, "dims": {"rows": [{"column": "日", "part": "ym"}], "cols": []},
            "cells": [c("2026-05", json!([1, null, null])), c("2026-07", json!([3, 100, 3.])), c("2026-09", json!([null, 50, null]))],
            "measures": [{"agg": "lots", "role": "", "name": "不良", "side": 0}, {"agg": "lots", "role": "", "name": "作業", "side": 1},
                {"agg": "avg", "role": "calc", "name": "不良率", "utext": "%"}]});
        let t = trend(&json!({"visual": "time", "source": "src:q"}), &d, 678., 309.);
        assert_eq!(t.series.iter().map(|q| q.right).collect::<Vec<_>>(), [false, false, true]);
        assert_eq!(t.series.iter().map(|q| q.color).collect::<Vec<_>>(), [0x5a6f77, 0x4f7296, 0xa8640f]);
        assert_eq!(t.series[0].v, [Some(1.), Some(0.), Some(3.), None, None]);
        assert_eq!(t.series[1].v, [None, None, Some(100.), Some(0.), Some(50.)]);
        assert_eq!(t.legend.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["不良率（右）", "不良（左）", "作業（左）"]);
        // 1 つ目も同じ単位の計算なら同じ目盛り・違う単位の計算なら右
        let mut two = d.clone();
        let calc = |n: &str, u: &str| json!({"agg": "avg", "role": "calc", "name": n, "utext": u});
        two["measures"] = json!([calc("a", "%"), calc("b", "%"), calc("c", "本")]);
        let t = trend(&json!({"visual": "line"}), &two, 678., 309.);
        assert_eq!(t.series.iter().map(|q| q.right).collect::<Vec<_>>(), [false, false, true]);
    }

    /// 負の値がある図は、左右の目盛りとも 0 を同じ高さにそろえ、負の棒を 0 の線から下へ描く。
    #[test]
    fn negative_values_share_the_zero_line() {
        let c = |m: &str, a: f64, b: f64| json!({"r": [m], "c": [], "v": [a, b]});
        let d = json!({"dims": {"rows": [{"column": "日", "part": "ym"}], "cols": []},
            "cells": [c("2026-05", 120., -1.5), c("2026-06", -40., 2.)], "measures": [{"agg": "sum", "column": "x"}, {"agg": "avg", "column": "y"}]});
        let t = trend(&json!({"visual": "time", "source": "work"}), &d, 678., 309.);
        assert_eq!((t.lo, t.max, t.rlo, t.rmax), (-50., 150., -2., 6.));
        assert!((t.y(0., true) - t.zero).abs() < 1e-3 && (t.y(0., false) - t.zero).abs() < 1e-3);
        let Shape::Rect { y, h, .. } = &t.shapes[1] else { panic!() };
        assert!((y - t.zero).abs() < 1e-3 && (h - t.layout.ih * 0.2).abs() < 1e-2);
    }

    /// 設備 names を系列にした線（日ごとの値は v(系列, 日)）。
    fn by_equip(names: &[&str], days: usize, v: impl Fn(usize, usize) -> f64) -> Value {
        let day = |i: usize| format!("2026-09-{:02}", i + 1);
        let cells: Vec<Value> = names
            .iter()
            .enumerate()
            .flat_map(|(k, nm)| (0..days).map(move |i| (k, *nm, i)))
            .map(|(k, nm, i)| json!({"r": [day(i)], "c": [nm], "v": [v(k, i)]}))
            .collect();
        json!({"cells": cells, "dims": {"rows": [{"column": "@workday", "part": ""}], "cols": [{"column": "@equip"}]},
            "measures": [{"agg": "count"}], "orders": [(0..days).map(day).collect::<Vec<_>>(), names]})
    }

    /// 線が 5 本以上なら、4 本ごとに点の形を替える（色だけで分けない）。凡例にも同じ形を出す。
    #[test]
    fn many_lines_differ_by_dot_form() {
        let names = ["A", "B", "C", "D", "E", "F", "G", "H", "I"];
        let t = trend(&json!({"visual": "line", "source": "work"}), &by_equip(&names, 3, |k, i| (k + i) as f64), 900., 309.);
        let want: Vec<DotForm> = (0..9).map(|k| [DotForm::Round, DotForm::Square, DotForm::Tri][k / 4]).collect();
        assert_eq!(t.legend.iter().map(|l| l.form).collect::<Vec<_>>(), want);
        let dots: Vec<DotForm> = t.shapes.iter().filter_map(|s| if let Shape::Dot { form, .. } = s { Some(*form) } else { None }).collect();
        assert_eq!(dots.iter().step_by(3).copied().collect::<Vec<_>>(), want);
    }

    /// どの系列も、いちばん高い点の札を先に置く（間引きに当たらない日でも山に札が付く）。
    #[test]
    fn peak_label_comes_first() {
        let d = by_equip(&["A"], 24, |_, i| if i == 7 { 3210. } else { 1000. + i as f64 });
        let t = trend(&json!({"visual": "line", "source": "work"}), &d, 420., 200.);
        assert!(t.labels.len() < 24, "札は間引かれている");
        assert_eq!((t.labels[0].text.as_str(), t.labels[0].x), ("3,210", t.layout.x(7, 24)));
    }

    /// 設備の系列の色は、どの形でも系列の色の 2 つ目から（同じ設備が同じ色）。ほかの列は形の決めのまま。
    #[test]
    fn equipment_keeps_its_color_across_shapes() {
        let names: Vec<String> = (0..9).map(|i| format!("N{i}")).collect(); // 種類が 9 つ以上なら名前で決まる色を使わない
        let p = json!({"source": "work"});
        let col = |c: &str| json!({"dims": {"rows": [], "cols": [{"column": c}]}});
        assert_eq!(col_colors(&p, &col("@equip"), &names, 0), col_colors(&p, &col("@equip"), &names, 1));
        assert_ne!(col_colors(&p, &col("材質"), &names, 0), col_colors(&p, &col("材質"), &names, 1));
    }

    /// 本数の目盛りは、上の端を割り切れる数で分ける（5 本を 2 等分して 2.5 本と出さない）。割り切れない上の端は端だけ。
    #[test]
    fn whole_ticks_split_evenly() {
        let at = |ih: f32, w: f64| fr_of(ih, w).iter().map(|f| *f as f64 * w).map(|v| (v * 100.).round() / 100.).collect::<Vec<_>>();
        assert_eq!(at(200., 5.), [0., 1., 2., 3., 4., 5.]);
        assert_eq!(at(200., 9.), [0., 3., 6., 9.]);
        assert_eq!((at(80., 5.), at(80., 6.)), (vec![0., 5.], vec![0., 3., 6.]));
        assert_eq!(at(200., 7.), [0., 7.]);
    }

    /// 積み上げ面の札は、札の幅の中で面がいちばん高い所の上に置く（谷の真上に置くと、白い縁が両脇の斜面を欠いた）。
    #[test]
    fn area_labels_clear_the_slopes() {
        let d = by_equip(&["A", "B"], 5, |_, i| if i == 2 { 1. } else { 40. });
        let t = trend(&json!({"visual": "stackarea", "source": "work"}), &d, 300., 309.);
        let low = t.labels.iter().find(|l| l.x == t.layout.x(2, 5)).unwrap();
        assert!(low.y < t.y(2., false) - 20., "{} {}", low.y, t.y(2., false));
        let top = t.labels.iter().find(|l| l.x == t.layout.x(0, 5)).unwrap();
        assert_eq!(top.y, t.y(80., false) - 5.);
    }

    /// 目盛りの上の端に当たる山にも札が付き、どの札も底の線に掛からない（書式の ymax ちょうどの山に付かなかった）。
    #[test]
    fn peak_at_the_top_edge_keeps_its_label() {
        let d = by_equip(&["A"], 6, |_, i| [2., 1., 5., 1., 1., 2.][i]);
        let t = trend(&json!({"visual": "line", "source": "work", "fmt": {"ymax": 5}}), &d, 300., 140.);
        assert!(t.labels.iter().any(|l| l.text == "5"));
        // 書式で下に付けた低い線（札が底の線のすぐ上に来る高さをひととおり）
        let name = series::name(arr(&d["measures"]), &d["measures"][0]);
        for v in 8..24 {
            let d = by_equip(&["A"], 6, |_, _| v as f64);
            let p = json!({"visual": "line", "source": "work", "fmt": {"ymax": 100, "series": {"A": {"label": "below"}, name.clone(): {"label": "below"}}}});
            let t = trend(&p, &d, 300., 160.);
            assert!(!t.labels.is_empty() && t.labels.iter().all(|l| l.y + 2. < t.layout.pt + t.layout.ih), "{v}: {:?}", t.labels);
        }
    }

    /// 0 をそろえるために延ばした負の目盛りの字は、負の値がある側だけに出す（ロット数に -20 と出た）。
    #[test]
    fn negative_ticks_only_where_values_are_negative() {
        let c = |m: &str, a: f64, b: f64| json!({"r": [m], "c": [], "v": [a, b]});
        let d = json!({"dims": {"rows": [{"column": "日", "part": "ym"}], "cols": []},
            "cells": [c("2026-05", 32., -0.6), c("2026-06", 20., -0.5)], "measures": [{"agg": "lots"}, {"agg": "avg", "column": "y"}]});
        let t = trend(&json!({"visual": "time", "source": "work"}), &d, 678., 309.);
        let minus = |x: &[(f32, String)]| x.iter().filter(|k| k.1.starts_with('-')).count();
        assert!(t.lo < 0. && minus(&t.ticks) == 0 && minus(&t.rticks) > 0, "{:?} {:?}", t.ticks, t.rticks);
    }

    /// 札を置く所の無い線に敷いてでも 1 つ出すのは、線が 4 本まで。5 本以上では、ずらした札が隣の点の値に見える。
    #[test]
    fn crowded_lines_do_not_force_a_label() {
        // 札は点の幅の中（真上・真下と、字の半分より内側のずれ）にだけ置く。無理に出す札は点の横（10px 以上の離れ）か、白い札を敷く
        let names = ["A", "B", "C", "D", "E", "F", "G", "H", "I"];
        for (a, b) in [(7, 5), (5, 4), (4, 7), (2, 5), (8, 3), (1, 2)] {
            let d = by_equip(&names, 6, |k, i| ((i * a + k * b) % 9) as f64);
            let t = trend(&json!({"visual": "line", "source": "work"}), &d, 330., 120.);
            let off = |x: f32| (0..6).map(|i| (x - t.layout.x(i, 6)).abs()).fold(f32::MAX, f32::min);
            assert!(t.labels.iter().all(|l| !l.plate && off(l.x) < 9.), "{a} {b}: {:?}", t.labels);
        }
    }

    /// 積み上げ面の層の名: 層がいちばん厚い所の真ん中に、字の高さ（11px）が入る層だけ。層の中に値を書く形には書かない。
    #[test]
    fn area_layers_carry_their_names() {
        let v = |k: usize, i: usize| if k == 0 { 1. } else { [2., 2., 9., 2., 2.][i] };
        let d = by_equip(&["A", "B"], 5, v);
        let t = trend(&json!({"visual": "stackarea", "source": "work"}), &d, 400., 110.);
        assert_eq!(t.insides.iter().map(|x| (&*x.text, x.x)).collect::<Vec<_>>(), [("B", t.layout.x(2, 5))]);
        let both = json!({"visual": "stackarea", "source": "work", "fmt": {"labels": "both"}});
        assert!(trend(&both, &d, 400., 110.).insides.iter().all(|x| x.text != "B"));
        // 日の間の真ん中がいちばん広く空く形と、名前の幅の中で薄くなる所を避ける形
        let x = |i: usize| i as f32 * 40.;
        assert_eq!(band_name("A", 3, x, |i| [40., 10., 10.][i], |_| 50.), Some((60., 34.)));
        assert_eq!(band_name("長い名前の層", 3, x, |i| [10., 40., 10.][i], |_| 50.), None);
        assert_eq!(band_name("A", 1, x, |_| 0., |_| 50.), None);
    }

    /// 5 つ以上の層は、中に入らない名を右の端へ積む順（上から）に並べて引き出し線でつなぎ、凡例は省く。どの名も 1 回ずつ・重ならない・図の中。
    #[test]
    fn thin_layers_are_named_at_the_right() {
        let names = ["A", "B", "C", "D", "E", "F"];
        let d = by_equip(&names, 5, |k, i| if k == 1 { [2., 2., 30., 2., 2.][i] } else { 1. });
        let area = |fmt: Value, h: f32| trend(&json!({"visual": "stackarea", "source": "work", "fmt": fmt}), &d, 400., h);
        let t = area(json!({}), 130.);
        assert!(t.legend.is_empty());
        assert_eq!(t.insides.iter().map(|x| &*x.text).collect::<Vec<_>>(), ["B"]);
        assert_eq!(t.outs.iter().map(|x| &*x.text).collect::<Vec<_>>(), ["F", "E", "D", "C", "A"]);
        assert!(t.outs.windows(2).all(|w| w[1].y - w[0].y >= 12.9 && w[1].mid > w[0].mid), "{:?}", t.outs);
        assert!(t.outs.iter().all(|o| o.y >= 9. && o.y <= 127. && o.x > t.layout.x(4, 5) + 20. && o.x < 400.), "{:?}", t.outs);
        assert!((t.layout.pl + t.layout.iw + t.layout.pr - 400.).abs() < 0.01, "描く所を名の幅だけ狭める");
        // 高さが足りない・凡例を消した・線に替えた系列がある・基準線がある図は、右の端に並べない
        assert!(area(json!({}), 59.).outs.is_empty());
        for fmt in [json!({"legend": "none"}), json!({"series": {"A": {"kind": "line"}}}), json!({"refs": [{"value": 3}]})] {
            assert!(area(fmt.clone(), 130.).outs.is_empty(), "{fmt}");
        }
        // 下の端へ寄った名は、間を保って上へ逃がす
        assert_eq!(out_ys(&[10., 90., 92.], 100.), [14., 84., 97.]);
        assert_eq!(out_ys(&[0., 0.], 100.), [9., 22.]);
    }

    /// 線が 5 本以上の図では、すぐ下に別の線の点がある値を点の下に書かない（下の点の値に見えた）。4 本までは今までどおり。
    #[test]
    fn crowded_lines_do_not_label_towards_a_lower_point() {
        let below = |names: &[&str]| {
            let d = by_equip(names, 3, |k, i| {
                if k == 0 {
                    0.
                } else if k == 1 && i == 1 {
                    5.
                } else {
                    9. + k as f64 * 2.
                }
            });
            let fmt = json!({"series": {"A": {"label": "off"}}});
            let t = trend(&json!({"visual": "line", "source": "work", "fmt": fmt}), &d, 330., 150.);
            let low = |l: &Text| l.text == "5" && l.y > trend_y(&t.layout, t.lo, t.max, false, 5.);
            t.labels.iter().any(low)
        };
        assert!(below(&["A", "B", "C", "D", "E"]));
        assert!(!below(&["A", "B", "C", "D", "E", "F"]));
    }

    /// 組み合わせの線のいちばん高い点が棒の中にあるときは、値を棒の値の札の上へ出す（低い点だけに値が付いた）。
    #[test]
    fn peak_inside_a_bar_goes_above_the_bar_label() {
        let cells: Vec<Value> = [(20, 100), (32, 300), (20, 90)]
            .iter()
            .enumerate()
            .map(|(i, (a, b))| json!({"r": [format!("2026-09-{:02}", i + 1)], "c": [], "v": [a, b]}))
            .collect();
        let d = json!({"cells": cells, "dims": {"rows": [{"column": "@workday", "part": ""}], "cols": []},
            "measures": [{"agg": "lots"}, {"agg": "sum", "column": "重量"}]});
        let t = trend(&json!({"visual": "combo", "source": "work"}), &d, 160., 240.);
        let at = |s: &str| t.labels.iter().find(|l| l.text == s).map(|l| (l.x, l.y)).unwrap_or_else(|| panic!("{s}: {:?}", t.labels));
        let (bar, peak) = (at("32"), at("300"));
        assert!(bar.0 == peak.0 && peak.1 < bar.1 - 11., "{bar:?} {peak:?}");
    }

    /// 合わせたデータの図: 目標と実績は左・達成率は右。計算は単位が同じときだけ同じ目盛り。色は役割と計算で分ける。
    #[test]
    fn linked_series_share_an_axis_only_when_comparable() {
        let d = |ms: Value| json!({"link": {}, "measures": ms});
        let t = d(json!([{"role": "target"}, {"role": "actual"}, {"role": "rate"}]));
        assert_eq!([one_axis(&t, 1), one_axis(&t, 2)], [true, false]);
        let c = d(json!([{"role": "", "side": 0}, {"role": "", "side": 1}, {"role": "calc", "calc": 0, "utext": "%"}]));
        assert_eq!([one_axis(&c, 1), one_axis(&c, 2)], [true, false]);
        let c2 = d(json!([{"role": "calc", "utext": "%"}, {"role": "calc", "utext": "%"}, {"role": "calc", "utext": "本"}]));
        assert_eq!([one_axis(&c2, 1), one_axis(&c2, 2)], [true, false]);
        assert!(!one_axis(&json!({"measures": [{}, {}]}), 1), "ふつうのパネルの 2 つ目は右");
        assert_eq!(ser_colors(&json!({}), &c), [LC_SIDE[0], LC_SIDE[1], LC_INK[0]]);
    }

    /// 入りきらない凡例は、名前の途中で切らずに「ほか N」にまとめる。1 つ目は必ず残す。
    #[test]
    fn a_long_legend_says_how_many_are_left() {
        let all = || -> Vec<Leg> {
            let leg = |n: &str| Leg { name: n.into(), color: 1, mark: LegMark::Line, form: DotForm::Round };
            ["目標：実績の本数", "実績：実績の本数", "差", "達成率"].map(leg).into()
        };
        let names = |w: f32| {
            let mut l = all();
            fit_legend(&mut l, w, &estimate, &[], false);
            l.iter().map(|x| x.name.clone()).collect::<Vec<_>>()
        };
        assert_eq!(names(900.).len(), 4);
        assert_eq!(names(270.), ["目標：実績の本数", "実績：実績の本数", "ほか 2"]);
        assert_eq!(names(20.), ["目標：実績の本数", "ほか 3"]);
    }

    /// 入りきらない凡例は、まず短い名（役割・データの名）に替えて全部を残す。同じ名になる物は元の名のまま。
    #[test]
    fn a_long_legend_first_uses_short_names() {
        let ms = json!([{"name": "目標：実績の実績本数", "role": "target", "side": 0}, {"name": "実績：実績の実績本数", "role": "actual", "side": 1},
            {"name": "達成率（実績÷目標 %）", "role": "rate"}]);
        let names = short_names(&json!({"link": {"sides": [{}, {}]}}), arr(&ms));
        assert_eq!(names.iter().map(|x| x.1.as_str()).collect::<Vec<_>>(), ["目標", "実績", "達成率"]);
        let leg = |n: &str| Leg { name: n.into(), color: 1, mark: LegMark::Line, form: DotForm::Round };
        let mut l: Vec<Leg> = ["目標：実績の実績本数（左）", "実績：実績の実績本数（左）", "達成率（実績÷目標 %）（右）"].map(leg).into();
        fit_legend(&mut l, 300., &estimate, &names, false);
        assert_eq!(l.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), ["目標（左）", "実績（左）", "達成率（右）"]);
        let same = json!([{"name": "実績の本数", "role": "", "side": 0}, {"name": "実績の重量", "role": "", "side": 1}]);
        assert_eq!(short_names(&json!({"link": {"sides": [{}, {}]}}), arr(&same))[0].1, "実績の本数");
    }

    /// 2 つのデータと計算の、作業日ごとの答え。
    fn linked<const N: usize>(rows: &[[f64; N]], ms: Value) -> Value {
        let cells: Vec<Value> =
            rows.iter().enumerate().map(|(i, v)| json!({"r": [format!("2026-09-{}", 20 + i)], "c": [], "v": v.to_vec()})).collect();
        json!({"cells": cells, "dims": {"rows": [{"column": "@workday", "part": ""}], "cols": []}, "link": {}, "measures": ms})
    }

    /// 率の札と、率だけの側の目盛りに % を付ける（3,700.0 が件数に見えた）。本数の側には付けない。
    #[test]
    fn rates_carry_a_percent_sign() {
        let mut d = linked(
            &[[111., 3., 3700., 0.], [90., 3., 3000., 0.]],
            json!([{"name": "a", "role": "", "side": 0, "agg": "lots"}, {"name": "b", "role": "", "side": 1, "agg": "lots"},
                {"name": "率", "role": "calc", "calc": 0, "utext": "%", "dec": 1}]),
        );
        let p = json!({"source": "work", "visual": "time", "fmt": {"labels": "top"}});
        let t = trend(&p, &d, 678., 309.);
        assert!(t.rticks.iter().all(|x| x.1.ends_with('%')) && t.ticks.iter().all(|x| !x.1.ends_with('%')));
        assert!(t.labels.iter().any(|x| x.text == "3,700.0%") && t.labels.iter().any(|x| x.text == "111"));
        assert_eq!(t.layout.pl, 44.);
        // 率だけの図: 左の目盛りにも付き、余白を広げる
        d["measures"] = json!([{"name": "率", "role": "calc", "calc": 0, "utext": "%", "dec": 1}]);
        let t = trend(&p, &d, 678., 309.);
        assert!(t.ticks.iter().all(|x| x.1.ends_with('%')) && t.layout.pl == PCT_PL);
    }

    /// 山の札は、同じ日のほかの線の点より上へ飛ばさない（合計の 114 が積の点の上に乗り、積の値に見えた）。
    #[test]
    fn a_peak_label_never_sits_above_another_line() {
        let d = linked(
            &[[60., 10., 70., 90.], [100., 14., 85., 160.], [70., 9., 60., 100.]],
            json!([{"name": "a", "role": "", "side": 0, "agg": "lots"}, {"name": "b", "role": "", "side": 1, "agg": "lots"},
                {"name": "c", "role": "", "side": 2, "agg": "lots"}, {"name": "e", "role": "", "side": 3, "agg": "lots"}]),
        );
        let t = trend(&json!({"source": "work", "visual": "time", "fmt": {"labels": "top"}}), &d, 330., 309.);
        let y = |v: f64| t.layout.pt + t.layout.ih * (1. - (v / t.max) as f32);
        for l in t.labels.iter().filter(|l| l.text == "85") {
            assert!(l.y > y(160.), "85 の札 {} が 160 の点 {} より上", l.y, y(160.));
        }
    }

    /// 目標と実績が同じ物を数えているときは、入っても短い名（「目標：実績の実績本数」と「実績：実績の実績本数」は読み迷う）。
    #[test]
    fn roles_that_count_the_same_thing_get_short_names() {
        let ms = |a: &str, b: &str| json!([{"name": a, "role": "target", "side": 0}, {"name": b, "role": "actual", "side": 1}]);
        let same = ms("目標：実績の実績本数", "実績：実績の実績本数（積み上げ）");
        assert!(same_tail(arr(&same)) && !same_tail(arr(&ms("目標：実績の実績本数", "実績：仕掛のロット数"))));
        let names = short_names(&json!({"link": {"sides": [{}, {}]}}), arr(&same));
        let leg = || vec![Leg { name: "目標：実績の実績本数".into(), color: 1, mark: LegMark::Line, form: DotForm::Round }];
        let (mut a, mut b) = (leg(), leg());
        fit_legend(&mut a, 900., &estimate, &names, true);
        fit_legend(&mut b, 900., &estimate, &names, false);
        assert_eq!((a[0].name.as_str(), b[0].name.as_str()), ("目標", "目標：実績の実績本数"));
    }

    /// 線の札は、棒の中では系列の色の地に白い字・右の目盛りの字に触れない（「3.2万%」が「4万%」に触れた）。
    #[test]
    fn line_labels_in_bars_and_near_the_right_axis() {
        let d = linked(
            &[[100., 3., 10.], [90., 2., 10.], [95., 3., 10.], [80., 2., 32000.]],
            json!([{"name": "a", "role": "", "side": 0, "agg": "lots"}, {"name": "b", "role": "", "side": 1, "agg": "lots"},
                {"name": "率", "role": "calc", "calc": 0, "utext": "%", "dec": 1}]),
        );
        let p = json!({"source": "work", "visual": "time", "fmt": {"labels": "top", "scale": "man"}});
        let t = trend(&p, &d, 330., 309.);
        assert!(t.labels.iter().any(|l| l.inside && matches!(l.text.as_str(), "3" | "2")), "{:?}", t.labels);
        let edge = t.layout.pl + t.layout.iw;
        let wide = |s: &str| s.chars().map(|c| if c.is_ascii() && c != '%' { 6.4 } else { 12.8 }).sum::<f32>() / 2.;
        let over = |l: &&Text| l.text.ends_with('%') && l.x + wide(&l.text) > edge + 0.5;
        assert!(t.labels.iter().any(|l| l.text.ends_with('%')) && !t.labels.iter().any(|l| over(&l)), "{edge} {:?}", t.labels);
    }

    /// 一覧の集計表の数値ラベルは、隣の棒に掛からない（隣の月の棒に乗り、どの棒の数か読み違えた）。いちばん高い棒には必ず付く。
    #[test]
    fn list_labels_never_sit_on_the_next_bar() {
        let v = |i: usize| ((i * 37) % 23 * 10_000 + 5_000) as f64;
        let days: Vec<String> = (0..32).map(|i| format!("{}-{:02}", 2024 + i / 12, i % 12 + 1)).collect();
        let cells: Vec<Value> = days.iter().enumerate().map(|(i, d)| json!({"r": [d], "c": [], "v": [v(i)]})).collect();
        let d = json!({"cells": cells, "dims": {"rows": [{"column": "発生日", "part": "ym"}], "cols": []},
            "measures": [{"agg": "sum", "column": "重量"}], "orders": [days], "labels": [{}]});
        let t = trend(&json!({"visual": "time", "source": "lot", "list": true, "body": {"labels": true}}), &d, 380., 300.);
        let (lo, n) = (&t.layout, 32);
        let top = |i: usize| lo.pt + lo.ih * (1. - (v(i) / t.max) as f32);
        assert!(t.labels.len() >= 2, "{:?}", t.labels);
        for l in &t.labels {
            let half = js_len(&l.text) as f32 * 3.2;
            let bad = (0..n).filter(|i| (lo.x(*i, n) - l.x).abs() > 1. && (lo.x(*i, n) - l.x).abs() < half && top(*i) < l.y - 1.).count();
            assert_eq!(bad, 0, "{l:?}");
        }
        let high = (0..n).max_by(|a, b| v(*a).total_cmp(&v(*b))).unwrap();
        assert!(t.labels.iter().any(|l| (l.x - lo.x(high, n)).abs() < 1.));
    }
}

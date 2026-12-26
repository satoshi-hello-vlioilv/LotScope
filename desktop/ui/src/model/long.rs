//! 長期推移・設備の実力の見せる値（段 G2c-4e）。今の画面の lotlist-pivot-charts.js の longModel・ltOpts・capPick と longChart
//! （ltSeries・ltLayout・ltBars・ltGroups・ltAvgLines・ltValueLabels）と同じ決まり。
//!
//! 長期推移: 過去の年（年度）は 1 本ずつの月平均・今年（今年度）は 12 か月の棒。列の段（か足し上げる値が 2 つ以上）で積み上げ、平均線を引く。
//! 設備の実力: 同じ区切りで、出来高 ÷ 割る数（換算稼働日・稼働直 など）の率。年の棒と平均線は Σ出来高 ÷ Σ割る数（月の率の平均でない）。
//! 描く側（view::long）は、ここで決めた置き場のとおりに描くだけ。

use super::look::color_dist;
use super::panel::{arr, axis_fs, cat_colors_base, cell, js_sort, label_mode, num_of, panel_fmt, ref_lines, s, RefLine};
use super::screen::Measure;
use super::tip::{Area, Zone};
use super::trend::{few_colors, fit_w, fr_of, lf_of, ser_colors, DotForm, Leg, LegMark, LEGEND_H};
use super::{fmt, look, series};
use serde_json::{json, Value};

/// 設備の実力の割る数（書式 lt.per の鍵・値の基準の数の名前・実力の名前）。
pub const CAP: [(&str, &str, &str); 4] = [
    ("day", "換算稼働日", "日量"),
    ("shift", "稼働直", "直あたり"),
    ("wday", "稼働日", "稼働日あたり"),
    ("cal", "期間の日数", "暦日あたり"),
];

/// 長期推移・設備の実力の書式（既定を埋めた形。ltOpts）。
#[derive(Clone, Debug, PartialEq)]
pub struct Opts {
    /// 年度で区切るか（始まりが 1 月なら年と同じ）
    pub fy: bool,
    /// 区切りの始まりの月（年なら 1）
    pub from: i64,
    pub avg: String,
    /// 実力の割る数（CAP の番号）
    pub per: usize,
}

impl Opts {
    pub fn of(fm: &Value) -> Self {
        let o = &fm["lt"];
        // 数でも数の字でも読む（+o.fy）。読めなければ 4 月
        let n = o["fy"].as_f64().or_else(|| s(o, "fy").trim().parse().ok()).unwrap_or(0.).trunc() as i64;
        let from = if n == 0 { 4 } else { n.clamp(1, 12) };
        let fy = s(o, "span") == "fy" && from != 1;
        let avg = Some(s(o, "avg")).filter(|a| ["cur", "past", "none"].contains(a)).unwrap_or("both").to_string();
        let per = CAP.iter().position(|c| c.0 == s(o, "per")).unwrap_or(0);
        Self { fy, from: if fy { from } else { 1 }, avg, per }
    }

    /// 区切りの名（年・年度）
    pub fn word(&self) -> &'static str {
        if self.fy {
            "年度"
        } else {
            "年"
        }
    }
}

/// 系列 1 つの月ごとの数（行の並びのとおり。den は率の形の割る数）。
#[derive(Clone, Debug, Default)]
pub struct Ser {
    pub name: String,
    pub color: u32,
    /// 明細の鍵の列と値の番号（まとめた「その他」には無い）
    pub c: Option<Vec<String>>,
    pub m: usize,
    pub get: Vec<Option<f64>>,
    pub den: Option<Vec<Option<f64>>>,
    /// スタイルを当てるか（系列の色で塗った印だけ）
    pub styled: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Past,
    Month,
}

/// 棒 1 本の数。
#[derive(Clone, Debug, PartialEq)]
pub struct Bar {
    pub kind: Kind,
    pub label: String,
    /// 期間の中の月の数（月平均で割る数）
    pub months: usize,
    /// 行の番号（明細の鍵）
    pub rows: Vec<usize>,
    pub nums: Vec<f64>,
    pub dens: Vec<f64>,
    pub vals: Vec<Option<f64>>,
    pub total: Option<f64>,
    /// 期間の中なのにデータの無い年・まだ来ていない月・途中の月
    pub none: bool,
    pub future: bool,
    pub partial: bool,
    /// 月の番号（年 × 12 ＋ 月 − 1）
    ym: i64,
}

/// 平均線の数。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Avg {
    pub cur: Option<f64>,
    pub cur_n: usize,
    pub past: Option<f64>,
    pub past_n: usize,
    pub years: usize,
    pub past_label: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Model {
    pub ratio: bool,
    pub bars: Vec<Bar>,
    pub cur_label: String,
    pub avg: Avg,
}

/// 月の番号（YYYY-MM で始まる字だけ）。
fn ym_num(k: &str) -> Option<i64> {
    let b = k.as_bytes();
    let digits = |r: std::ops::Range<usize>| b.get(r).is_some_and(|x| x.iter().all(u8::is_ascii_digit));
    if !(digits(0..4) && b.get(4) == Some(&b'-') && digits(5..7)) {
        return None;
    }
    Some(k[..4].parse::<i64>().ok()? * 12 + k[5..7].parse::<i64>().ok()? - 1)
}

fn last_day(n: i64) -> i64 {
    let (y, m) = (n.div_euclid(12), n.rem_euclid(12) + 1);
    match m {
        2 if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// 答え → 棒と平均線の数（longModel）。keys … 行の 1 段目の鍵（葉の並び）・range … 期間の始めと終わり。月の鍵が 1 つも無ければ None。
pub fn model(keys: &[String], range: Option<(&str, &str)>, o: &Opts, ser: &[Ser]) -> Option<Model> {
    let rows: Vec<(usize, i64)> = keys.iter().enumerate().filter_map(|(i, k)| Some((i, ym_num(k)?))).collect();
    let (min, max) = (rows.iter().map(|r| r.1).min()?, rows.iter().map(|r| r.1).max()?);
    let ratio = ser.iter().any(|q| q.den.is_some());
    // その月の年（年度は始まりの月から）・その年の最初の月
    let year = |n: i64| (n - (o.from - 1)).div_euclid(12);
    let start = |y: i64| y * 12 + (o.from - 1);
    let (from, to) = range.map_or((None, None), |(a, b)| (ym_num(a), ym_num(b)));
    let ref_n = to.unwrap_or(max);
    // 途中の月（期間の終わりが月の末日でない）: 足し上げる値の月平均には入れない。率は同じ重みで比べられるので入れる
    let day = range.and_then(|r| r.1.get(8..10)).and_then(|x| x.parse::<i64>().ok());
    let part = to.filter(|n| day.is_some_and(|x| x < last_day(*n)));
    // 数える月の始め: 期間の始めと、答えの最初の月の遅い方（データの無い前の月で年の月平均を薄めない）
    let from_n = from.map_or(min, |f| f.max(min));
    let cy = year(ref_n);
    let label = |y: i64| format!("{y}{}", o.word());
    let in_span = |n: i64| n >= from_n && n <= ref_n;
    let bar = |kind: Kind, label: String, ym: i64, rs: Vec<usize>, months: usize| {
        let sums = |f: &dyn Fn(&Ser, usize) -> Option<f64>| -> Vec<f64> {
            ser.iter().map(|q| rs.iter().map(|&r| f(q, r).unwrap_or(0.).max(0.)).sum()).collect()
        };
        let nums = sums(&|q, r| q.get[r]);
        let dens = if ratio { sums(&|q, r| q.den.as_ref().and_then(|d| d[r])) } else { Vec::new() };
        let (vals, total): (Vec<Option<f64>>, _) = if ratio {
            let (n, d) = (nums.iter().sum::<f64>(), dens.iter().sum::<f64>());
            (nums.iter().zip(&dens).map(|(v, d)| (*d > 0.).then(|| v / d)).collect(), (d > 0.).then(|| n / d))
        } else {
            let v: Vec<f64> = nums.iter().map(|v| v / months.max(1) as f64).collect();
            (v.iter().copied().map(Some).collect(), (!rs.is_empty()).then(|| v.iter().sum()))
        };
        Bar { kind, label, months, rows: rs, nums, dens, vals, total, none: false, future: false, partial: false, ym }
    };
    // 過去の年: 期間の始めの年から去年まで全部（データの無い年も場所を取る。期間が無ければ答えの最初の年から）
    let mut bars: Vec<Bar> = (year(from.unwrap_or(min))..cy)
        .map(|y| {
            let rs: Vec<usize> = rows.iter().filter(|r| year(r.1) == y).map(|r| r.0).collect();
            if rs.is_empty() {
                let b = bar(Kind::Past, label(y), start(y), rs, 0);
                return Bar { none: true, vals: vec![None; ser.len()], total: None, ..b };
            }
            let months = (0..12).filter(|i| in_span(start(y) + i)).count().max(1);
            bar(Kind::Past, label(y), start(y), rs, months)
        })
        .collect();
    for i in 0..12 {
        let n = start(cy) + i;
        let rs = rows.iter().filter(|r| r.1 == n).map(|r| r.0).collect();
        let b = bar(Kind::Month, format!("{}月", n.rem_euclid(12) + 1), n, rs, 1);
        bars.push(Bar { future: n > ref_n, partial: Some(n) == part, ..b });
    }
    let cur: Vec<&Bar> = bars.iter().filter(|b| b.kind == Kind::Month && in_span(b.ym) && (ratio || !b.partial)).collect();
    let past: Vec<&Bar> = bars.iter().filter(|b| b.kind == Kind::Past && !b.none).collect();
    let past_n = past.iter().map(|b| b.months).sum::<usize>();
    let avg_of = |bs: &[&Bar], n: usize| -> Option<f64> {
        if ratio {
            let (a, d) = (bs.iter().flat_map(|b| &b.nums).sum::<f64>(), bs.iter().flat_map(|b| &b.dens).sum::<f64>());
            (d > 0.).then(|| a / d)
        } else {
            (n > 0).then(|| bs.iter().map(|b| b.total.unwrap_or(0.) * b.months as f64).sum::<f64>() / n as f64)
        }
    };
    let past_label = match past.as_slice() {
        [] => String::new(),
        [a] => a.label.clone(),
        [a, .., b] => format!("{}〜{}", a.label, b.label),
    };
    let avg = Avg { cur: avg_of(&cur, cur.len()), cur_n: cur.len(), past: avg_of(&past, past_n), past_n, years: past.len(), past_label };
    Some(Model { ratio, cur_label: label(cy), avg, bars })
}

/// 設備の実力の値の並び（capPick）→（出来高の値の番号, 割る数の値の番号）か、描けない理由。
pub fn cap_pick(ms: &[Value], per: usize) -> Result<(usize, usize), String> {
    let truthy = super::slice::truthy;
    let num = ms.iter().position(|x| series::ADDITIVE.contains(&s(x, "agg")) && !truthy(&x["show"]) && !truthy(&x["per"]));
    let (_, base, unit) = CAP[per];
    let Some(num) = num else {
        return Err("設備の実力は、出来高の値（ロット数・重量の合計など）で描けます。".into());
    };
    match ms.iter().position(|x| s(x, "agg") == "base" && s(x, "base") == base) {
        Some(den) => Ok((num, den)),
        None => Err(format!("設備の実力の{unit}には、値に「{base}」が要ります（組む所で形を選び直すと入ります）。")),
    }
}

/// 字の役（字の大きさ・色・寄せを決める）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    /// 横の目盛り・まだ来ていない月（薄い）・データの無い年の「なし」
    Tick,
    Future,
    Nothing,
    /// 棒の中の値（白い字）
    Inside,
    /// 区切りの見出し（過去の年・今年）
    Group,
    /// 平均線の札（右の端の x に右寄せ）
    Tag,
    /// 棒の上の値
    Value,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Text {
    pub text: String,
    pub x: f32,
    /// 字の下の線
    pub y: f32,
    pub role: Role,
    pub color: Option<u32>,
}

/// 棒（積み上げの 1 段・並べた 1 本）。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub color: u32,
    pub op: f32,
    /// 白い縁を引くか（積んだ段の境）
    pub edge: bool,
    pub styled: bool,
    /// 明細の鍵（今の画面の data-dr と同じ字）
    pub key: Option<String>,
    pub title: String,
}

/// 平均線（区画の中だけに引く）と、その札の枠。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Line {
    pub y: f32,
    pub x0: f32,
    pub x1: f32,
    pub color: u32,
    /// 破線（引く・空ける）: 今年は長い破線・過去は細かい点線（色だけで分けない）
    pub dash: (f32, f32),
    pub tag: Option<(f32, f32, f32, f32)>,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Long {
    /// 描けない理由（空でなければ図を描かない）
    pub empty: String,
    pub fs: f32,
    pub grid: bool,
    /// 描く所の左・右の余白と、上・高さ
    pub pl: f32,
    pub pr: f32,
    pub pt: f32,
    pub ih: f32,
    /// 図の高さ（凡例の段を除いた高さ）
    pub h: f32,
    /// 縦軸の上の値（設備ごとに並べるとき、いちばん高い図にそろえる）
    pub top: f64,
    pub ticks: Vec<(f32, String)>,
    /// 過去の年と今年の区切りの線の x
    pub sep: Option<f32>,
    pub rects: Vec<Rect>,
    pub lines: Vec<Line>,
    pub refs: Vec<RefLine>,
    /// 目盛りの後の字（今の画面の SVG の並び: 棒ごとの字 → 区切りの見出し → 平均線の札 → 棒の上の値。基準線の名前は refs）
    pub texts: Vec<Text>,
    /// 棒と基準線のほかの、指を置いたときの説明（データの無い年の「なし」・平均線）
    pub tips: Vec<Zone>,
    pub legend: Vec<Leg>,
    pub legend_below: bool,
    /// 凡例の段に並べる知らせ（低い図だけ。ほかは下の知らせの段）
    pub note: String,
}

/// 平均線の札の高さと字の大きさ
pub const TAG_H: f32 = 17.;
pub const TAG_FS: f32 = 11.5;
/// 区切りの見出しの字の大きさ
pub const GROUP_FS: f32 = 12.;
/// 平均線の色（今年＝緑・過去＝紫）
const CUR: u32 = 0x1b7a4e;
const PAST: u32 = 0x7658ae;
/// 並べる系列の数（積み上げ 12・実力 8）と、「その他」の色
const MAX_STACK: usize = 12;
const MAX_CAP: usize = 8;
const OTHER: u32 = 0xa9b4be;

/// 四捨五入で小数 2 桁（Math.round(v × 100) ÷ 100）
fn r2(v: f64) -> f64 {
    (v * 100. + 0.5).floor() / 100.
}

/// 縦軸の上の端: 4 等分した目盛りもきりの良い数になる所を細かく（201 が 400 にならない）。
fn fine(v: f64) -> f64 {
    if v <= 0. {
        return 1.;
    }
    let e = 10f64.powf(v.log10().floor());
    [1., 1.2, 1.6, 2., 2.4, 3., 4., 6., 8., 10.].iter().map(|k| k * e).find(|x| *x >= v * 1.04).unwrap_or(10. * e)
}

/// 色の組から、見分けやすい順に並べる（distinctColors: OKLab で、選んだ色からいちばん遠い色を次に）。
fn distinct(list: &[u32]) -> Vec<u32> {
    let mut out: Vec<u32> = list.first().copied().into_iter().collect();
    while out.len() < list.len() {
        let mut best: Option<(u32, f64)> = None;
        for c in list.iter().enumerate().filter(|(i, c)| !out.contains(c) && !list[..*i].contains(c)).map(|(_, c)| *c) {
            let d = out.iter().map(|k| color_dist(c, *k)).fold(f64::INFINITY, f64::min);
            if best.is_none_or(|b| d > b.1) {
                best = Some((c, d));
            }
        }
        let Some((c, _)) = best else { break };
        out.push(c);
    }
    out
}

/// 値の字の読みそろえ（NFKC・大文字）: どのパネルでも同じ設備は同じ色。
fn norm(t: &str) -> String {
    lotscope_core::access::py_nfkc_upper(t)
}

/// 系列（ltSeries）→（系列・並べなかった列の数）。
fn series_of(panel: &Value, d: &Value, rows: &[Vec<String>], j: usize, den: Option<usize>, o: &Opts) -> (Vec<Ser>, usize) {
    let ms = arr(&d["measures"]);
    let sfm = series::ser_fmt(&panel["fmt"], ms);
    let cof = |nm: &str, fb: u32| series::color_of(&sfm, nm).unwrap_or(fb);
    let colors = ser_colors(panel, d);
    let col = |c: &[String], j: usize| -> Vec<Option<f64>> {
        let c: Vec<&str> = c.iter().map(String::as_str).collect();
        let one = |p: &Vec<String>| num_of(cell(d, &p.iter().map(String::as_str).collect::<Vec<_>>(), &c).and_then(|v| v.get(j)));
        rows.iter().map(one).collect()
    };
    if !arr(&d["dims"]["cols"]).is_empty() {
        let nr = arr(&d["dims"]["rows"]).len();
        let cols = series::col_leaves(d);
        let names: Vec<String> = cols.iter().map(|p| series::leaf_name(d, p, nr)).collect();
        let truthy = super::slice::truthy;
        let own = truthy(&d["link"]) || look::palette_of(&panel["fmt"]).is_some() || truthy(&panel["_facetColor"]);
        let few = if own { None } else { few_colors(d, &names) };
        // 名前で決まる色（見分けやすい順に並べた頭の 8 色から）。組の並びはデータの種類で頭が替わるので、並べ直してから選ぶ
        let mut sorted = colors.clone();
        sorted.sort_unstable();
        let mut keys: Vec<String> = names.iter().map(|n| norm(n)).collect();
        js_sort(&mut keys);
        let by_name = cat_colors_base(&keys, &distinct(&sorted), 8);
        let color = |n: &String| match &few {
            Some(f) => f.iter().find(|x| x.0 == *n).map(|x| x.1),
            None => by_name.iter().find(|x| x.0 == norm(n)).map(|x| x.1),
        };
        let lim = if den.is_some() { MAX_CAP } else { MAX_STACK };
        let mut out: Vec<Ser> = cols
            .iter()
            .zip(&names)
            .take(lim)
            .map(|(p, n)| Ser {
                name: n.clone(),
                color: cof(n, color(n).unwrap_or(colors[0])),
                c: Some(p.clone()),
                m: j,
                get: col(p, j),
                den: den.map(|k| col(p, k)),
                styled: true,
            })
            .collect();
        let rest = cols.len().saturating_sub(lim);
        if den.is_none() && rest > 0 {
            let more: Vec<Vec<Option<f64>>> = cols[lim..].iter().map(|p| col(p, j)).collect();
            let get = (0..rows.len()).map(|r| Some(more.iter().map(|c| c[r].unwrap_or(0.)).sum())).collect();
            out.push(Ser { name: format!("その他（{rest}）"), color: OTHER, get, m: j, ..Ser::default() });
        }
        return (out, if den.is_some() { rest } else { 0 });
    }
    if let Some(k) = den {
        let (_, base, unit) = CAP[o.per];
        let name = format!("{unit}（{} ÷ {base}）", series::name(ms, &ms[j]));
        let (get, den) = (col(&[], j), Some(col(&[], k)));
        return (vec![Ser { name, color: cof(unit, colors[0]), c: Some(Vec::new()), m: j, get, den, styled: true }], 0);
    }
    let adds: Vec<usize> = (0..ms.len()).filter(|&k| additive(&ms[k])).collect();
    let adds = if adds.len() > 1 { adds } else { vec![j] };
    let one = |(i, k): (usize, usize)| {
        let name = series::name(ms, &ms[k]);
        let color = cof(&name, colors[i % colors.len()]);
        Ser { name, color, c: Some(Vec::new()), m: k, get: col(&[], k), den: None, styled: true }
    };
    (adds.into_iter().enumerate().map(one).collect(), 0)
}

fn additive(m: &Value) -> bool {
    series::ADDITIVE.contains(&s(m, "agg")) && !super::slice::truthy(&m["show"])
}

/// 数の字（JS の JSON.stringify と同じ: 整数は小数点なし）
fn js_num(v: f64) -> Value {
    if v.fract() == 0. && v.abs() < 9e15 {
        json!(v as i64)
    } else {
        json!(v)
    }
}

/// 長期推移（cap でない）・設備の実力（cap）の図。戻りは図と、下の知らせの段の字。
pub fn long(panel: &Value, d: &Value, w: f32, full: f32, measure: Measure) -> (Long, String) {
    let fm = &panel["fmt"];
    let ms = arr(&d["measures"]);
    let cap = s(panel, "visual") == "capacity";
    let fs = axis_fs(panel);
    let want_legend = s(fm, "legend") != "none" && full >= 90.;
    let h = (full - if want_legend { LEGEND_H } else { 0. }).max(60.);
    let mut t = Long {
        empty: String::new(),
        fs,
        grid: fm["grid"].as_bool() != Some(false),
        pl: 44.,
        pr: 12.,
        pt: 0.,
        ih: 0.,
        h,
        top: 0.,
        ticks: Vec::new(),
        sep: None,
        rects: Vec::new(),
        lines: Vec::new(),
        refs: Vec::new(),
        texts: Vec::new(),
        tips: Vec::new(),
        legend: Vec::new(),
        // 凡例は下（既定）。上は書式で決めたときだけ
        legend_below: matches!(s(fm, "legend"), "" | "auto" | "bottom"),
        note: String::new(),
    };
    let rows = series::row_leaves(d);
    let fail = |mut t: Long, m: &str| {
        t.empty = m.to_string();
        (t, String::new())
    };
    if rows.is_empty() || ms.is_empty() {
        return fail(t, "当たる行がありません（条件・期間を見直してください）");
    }
    let o = Opts::of(fm);
    let at = (panel["body"]["chartAt"].as_u64().unwrap_or(0) as usize).min(ms.len() - 1);
    let (j, den) = if cap {
        match cap_pick(ms, o.per) {
            Ok((j, den)) => (j, Some(den)),
            Err(m) => return fail(t, &m),
        }
    } else if s(&ms[at], "role") == "calc" {
        let n = s(&ms[at], "name");
        return fail(t, &format!("長期推移は、計算（率・差など）の「{n}」を描けません。時系列・折れ線・縦棒などを選んでください。"));
    } else if !additive(&ms[at]) {
        return fail(t, "長期推移は、足し上げる値（件数・ロット数・合計）で描けます（年の棒は月平均にするため）。");
    } else {
        (at, None)
    };
    let (ser, more) = series_of(panel, d, &rows, j, den, &o);
    let keys: Vec<String> = rows.iter().map(|p| p[0].clone()).collect();
    let r0 = &d["period"]["ranges"][0];
    let range = r0.is_object().then(|| (s(r0, "from"), s(r0, "to")));
    let Some(lm) = model(&keys, range, &o, &ser) else {
        let n = if cap { "設備の実力" } else { "長期推移" };
        return fail(t, &format!("{n}は、行の 1 段目が日付・作業日（年月か年月日）のときに描けます。"));
    };
    let lf = lf_of(panel, d);
    let vt = |v: f64| lf(if cap { r2(v) } else { v }, "");
    let (top_lbl, inside) = label_mode(panel);
    // 置き場（ltLayout）
    let n_past = lm.bars.iter().filter(|b| b.kind == Kind::Past).count();
    let group = cap && ser.len() > 1;
    let show_cur = lm.avg.cur.filter(|_| !group && matches!(o.avg.as_str(), "both" | "cur"));
    let show_past = lm.avg.past.filter(|_| !group && matches!(o.avg.as_str(), "both" | "past"));
    let high = |b: &Bar| if group { b.vals.iter().flatten().fold(0., |a: f64, v| a.max(*v)) } else { b.total.unwrap_or(0.) };
    let hi = lm.bars.iter().map(high).chain(show_cur).chain(show_past).fold(0., f64::max);
    let top = fm["ymax"].as_f64().unwrap_or_else(|| fine(super::panel::ref_top(fm, hi)));
    let lo = fm["ymin"].as_f64().filter(|m| *m < top).unwrap_or(0.);
    let (pl, pr, pt, pb) = (t.pl, t.pr, if top_lbl || cap { 24. } else { 14. }, 42.);
    // 低い図は区切りの見出しの段（2026年 など）を省く: 棒の高さを残し、見出しの字の下半分が切れないように（年は凡例の平均線の名にある）
    let heads = h - pt - pb >= 22.;
    let pb = if heads { pb } else { 26. };
    t.top = top;
    let (iw, ih) = ((w - pl - pr).max(40.), (h - pt - pb).max(22.));
    (t.pt, t.ih) = (pt, ih);
    // 過去の棒と月の棒の間に、1 本の半分の隙間
    let gap = if n_past > 0 { 0.5 } else { 0. };
    let gw = iw / (lm.bars.len() as f32 + gap);
    let x_of = |i: usize| pl + gw * (i as f32 + 0.5 + if i >= n_past { gap } else { 0. });
    let bw = (gw * 0.68).clamp(4., 64.);
    let y_of = |v: f64| pt + ih * (1. - (((v - lo) / Some(top - lo).filter(|x| *x != 0.).unwrap_or(1.)) as f32).clamp(0., 1.));
    let (base, right) = (pt + ih, w - pr);
    let sep = if n_past > 0 { pl + gw * (n_past as f32 + gap / 2.) } else { 0. };
    t.sep = (n_past > 0).then_some(sep);
    let nf = panel_fmt(fm);
    t.ticks = fr_of(ih, 0.).iter().map(|f| (*f, nf.nf(lo + (top - lo) * *f as f64))).collect();
    // 棒と目盛りの名（ltBars）
    let mut tops: Vec<Text> = Vec::new();
    let mut foot: Vec<String> = Vec::new();
    let what_n = series::name(ms, &ms[j]);
    for (i, b) in lm.bars.iter().enumerate() {
        let (cx, past) = (x_of(i), b.kind == Kind::Past);
        let op = if past { 0.6 } else { 0.92 };
        let what = match (past, cap) {
            (false, _) => b.label.clone(),
            (_, true) => format!("{}（{} か月の合計から）", b.label, b.months),
            _ => format!("{}の月平均（{} か月）", b.label, b.months),
        };
        // 明細の鍵: 長期推移の月の棒はその月のセル。年の棒・実力は行の鍵の集まり（rs）と、棒の数・月の数・名前
        let key = |q: &Ser, v: f64| -> Option<String> {
            let c = q.c.as_ref().filter(|_| !b.rows.is_empty())?;
            let k = if !cap && b.rows.len() == 1 && !past {
                json!({"r": rows[b.rows[0]], "c": c, "m": q.m})
            } else {
                let rs: Vec<&Vec<String>> = b.rows.iter().map(|&r| &rows[r]).collect();
                json!({"r": [], "rs": rs, "c": c, "m": q.m, "avg": if cap { 1 } else { b.months }, "span": b.label, "v": js_num(v)})
            };
            Some(k.to_string())
        };
        let tip = |k: usize, v: f64| {
            if !cap {
                return fmt::num(v);
            }
            format!("{}（{what_n} {} ÷ {} {}）", fmt::num(r2(v)), fmt::num(b.nums[k]), CAP[o.per].1, fmt::num(r2(b.dens[k])))
        };
        let mut rect = |q: &Ser, k: usize, v: f64, x: f32, wid: f32, (y1, y0): (f32, f32)| {
            t.rects.push(Rect {
                x,
                y: y1,
                w: wid,
                h: (y0 - y1).max(0.),
                color: q.color,
                op,
                edge: !group && y0 - y1 >= 6.,
                styled: q.styled,
                key: key(q, v),
                title: format!("{what} / {}: {}", q.name, tip(k, v)),
            });
        };
        if b.none {
            let text = fit_w("なし", (gw - 2.).max(16.), fs, false, measure);
            let (w, y) = (measure(&text, 11., false), y_of(0.) - 5.);
            t.tips.push(Zone::new(Area::Rect(cx - w / 2., y - 11., w, 15.), format!("{}: 期間の中ですが、データがありません", b.label)));
            t.texts.push(Text { text, x: cx, y, role: Role::Nothing, color: None });
        } else if group {
            // 実力で系列が 2 つ以上: 並べる（率は足せない）
            let sw = bw / ser.len() as f32;
            for (k, q) in ser.iter().enumerate() {
                if let Some(v) = b.vals[k] {
                    rect(q, k, v, cx - bw / 2. + sw * k as f32, (sw - 1.).max(1.), (y_of(v), y_of(0.)));
                }
            }
        } else {
            let mut acc = 0.;
            for (k, q) in ser.iter().enumerate() {
                let Some(v) = b.vals[k].filter(|v| *v != 0.) else { continue };
                let (y1, y0) = (y_of(acc + v), y_of(acc));
                rect(q, k, v, cx - bw / 2., bw, (y1, y0));
                let text = lf(v, "");
                if !cap && inside && y0 - y1 >= 14. && bw >= measure(&text, fs, false) + 4. {
                    t.texts.push(Text { text, x: cx, y: (y0 + y1) / 2. + 4., role: Role::Inside, color: Some(q.color) });
                }
                acc += v;
            }
            if let Some(v) = b.total.filter(|v| *v != 0. && (cap || top_lbl || !inside)) {
                tops.push(Text { text: vt(v), x: cx, y: y_of(v) - 5., role: Role::Value, color: None });
            }
        }
        // 目盛りの名前: 月の数の足りない年は「（9か月）」・途中の月は「（途中）」。入らなければ「※」にして、下の知らせで言う
        let extra = if past && !b.none && b.months < 12 {
            format!("（{}か月）", b.months)
        } else if b.partial {
            "（途中）".to_string()
        } else {
            String::new()
        };
        let wide = |x: &str| measure(x, fs, false) > gw - 2.;
        let mut tick = format!("{}{extra}", b.label);
        if !extra.is_empty() && wide(&tick) {
            tick = format!("{}※", b.label);
            foot.push(match past {
                true => format!("※ {}は {} か月の{}", b.label, b.months, if cap { "合計から" } else { "月平均" }),
                false => format!("※ {}は途中", b.label),
            });
        }
        // 年の名が入らなければ下 2 桁（2024年 → 24年）
        if past && wide(&tick) {
            tick = tick.get(2..).unwrap_or(&tick).to_string();
        }
        // まだ入らなければ「度」→「年・月」の順に外す（25年度※ → 25年※ → 25※・10月※ → 10※。「25年…」「10…」と切ると印も月も読めない）
        for cut in [&['度'][..], &['年', '月'][..]] {
            if wide(&tick) {
                tick = tick.replacen(cut, "", 1);
            }
        }
        // 月の名は 12 本でそろえる: 「12月」が入らなければどの月も数だけ・数も詰まるなら 3 か月おき（「101112」とつながって読めない）
        if !past && wide("12月") {
            tick = tick.replacen('月', "", 1);
        }
        if !past && measure("12", fs, false) + measure("12※", fs, false) > (gw - 2.) * 2. && (i - n_past) % 3 != 0 {
            continue;
        }
        let role = if b.future { Role::Future } else { Role::Tick };
        t.texts.push(Text { text: fit_w(&tick, (gw - 2.).max(28.), fs, false, measure), x: cx, y: base + 15., role, color: None });
    }
    // 区切りの見出し（ltGroups）。過去の組の名は、入らなければ括弧を外す
    let mut head = |text: String, x: f32| {
        if heads {
            t.texts.push(Text { text, x, y: base + 33., role: Role::Group, color: None });
        }
    };
    if n_past > 0 {
        let short = format!("過去の{}", o.word());
        let long = format!("{short}（{}）", if cap { format!("{}の合計から", o.word()) } else { "月平均".into() });
        // それも入らなければ「過去」だけに（「過去の…」と切らない）
        let one = [long, short].into_iter().find(|x| measure(x, GROUP_FS, true) <= sep - pl - 4.).unwrap_or_else(|| "過去".into());
        head(one, (pl + sep) / 2.);
    }
    let cur_x0 = if n_past > 0 { sep } else { pl };
    head(lm.cur_label.clone(), (cur_x0 + right) / 2.);
    t.refs = ref_lines(fm, y_of).into_iter().filter(|r| r.at >= pt - 0.5 && r.at <= base + 0.5).collect();
    for r in &mut t.refs {
        r.segs = vec![(pl, right)];
    }
    // 平均線と札（ltAvgLines）
    let word = if cap { CAP[o.per].2 } else { "月平均" };
    struct L {
        v: f64,
        text: String,
        short: String,
        line: Line,
        in_legend: bool,
    }
    let mut avgs: Vec<L> = Vec::new();
    if let Some(v) = show_cur {
        let short = format!("{}の{word}", lm.cur_label);
        let line = Line { y: y_of(v), x0: cur_x0, x1: right, color: CUR, dash: (8., 4.), tag: None };
        avgs.push(L { v, text: format!("{short}（{} か月）", lm.avg.cur_n), short, line, in_legend: false });
    }
    if let Some(v) = show_past {
        let short = format!("過去の{word}");
        let line = Line { y: y_of(v), x0: pl, x1: if n_past > 0 { sep } else { right }, color: PAST, dash: (3., 3.), tag: None };
        let text = format!("{short}（{}・{} {}）", lm.avg.past_label, lm.avg.years, o.word());
        avgs.push(L { v, text, short, line, in_legend: false });
    }
    avgs.sort_by(|a, b| a.line.y.total_cmp(&b.line.y));
    // 札が避ける所: 棒と棒の上の数（広い方の幅）
    let bar_box: Vec<(f32, f32, f32)> = lm
        .bars
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let lab = tops.iter().find(|v| (v.x - x_of(i)).abs() < 0.5).map_or(0., |v| measure(&v.text, fs, true) / 2. + 2.);
            let half = lab.max(bw / 2.);
            (x_of(i) - half, x_of(i) + half, y_of(high(b)) - 16.)
        })
        .collect();
    let mut boxes: Vec<(f32, f32, f32, f32)> = Vec::new();
    // 基準線と名前にも乗せない（1280 で「2026年の日量 4.44」の札が「目標 20」の線を隠し、目標の線の札に見えた）
    let ref_at: Vec<(f32, f32)> = t.refs.iter().map(|r| (r.at, right - 2. - super::panel::ref_w(&r.text, fs))).collect();
    let on_ref = |x1: f32, y0: f32, y1: f32| {
        ref_at.iter().any(|&(ry, rx)| (y0 < ry + 2. && ry - 2. < y1) || (x1 > rx && y0 < ry && ry - 4. - fs < y1))
    };
    for l in &mut avgs {
        let (y, x0, x1) = (l.line.y, l.line.x0, l.line.x1);
        let wide = |x: &str| measure(x, TAG_FS, true) + 14.;
        // 線の区画に入らなければ短い名。それでも入らなければ札は描かず、数を凡例の線の名に
        let room = x1 - x0 - 14.;
        let mut lab = format!("{} {}", l.text, vt(l.v));
        if wide(&lab) > room {
            lab = format!("{} {}", l.short, vt(l.v));
        }
        if wide(&lab) > room {
            l.in_legend = true;
            continue;
        }
        let tw = wide(&lab).min(right - pl - 4.);
        let ys = [y - TAG_H - 3., y + 3., y - TAG_H - 22., y + 22.].map(|v| v.min(base - TAG_H - 1.).max(pt - 12.));
        // 線のすぐ上・下で、右の端 → 左の端 → 区画の中。どこも重なるときだけ、もう一段上・下（線から離すと、どの線の札か分からない）
        let edge = (w - tw - 2.).max(pl + 2.);
        let mut xs: Vec<f32> = [x1 - tw - 6., x0 + 4.].iter().map(|x| x.min(w - tw - 2.).max(pl + 2.)).collect();
        let mut x = (pl + 2.).max(x0 + 4.);
        while x <= edge.min(x1 - tw - 6.) {
            xs.push(x);
            x += 16.;
        }
        let hits = |x: f32, v: f32| {
            on_ref(x + tw, v, v + TAG_H)
                || bar_box.iter().any(|b| b.0 < x + tw && x < b.1 && b.2 < v + TAG_H && v < y_of(0.))
                || boxes.iter().any(|b| b.0 < x + tw && x < b.1 && b.2 < v + TAG_H && v < b.3)
        };
        let spot = ys.chunks(2).flat_map(|q| xs.iter().flat_map(move |x| q.iter().map(move |v| (*x, *v)))).find(|(x, v)| !hits(*x, *v));
        let Some((bx, by)) = spot else {
            l.in_legend = true;
            continue;
        };
        boxes.push((bx, bx + tw, by, by + TAG_H));
        l.line.tag = Some((bx, by, tw, TAG_H));
        let text = fit_w(&lab, tw - 14., TAG_FS, true, measure);
        t.texts.push(Text { text, x: bx + tw - 7., y: by + 12.5, role: Role::Tag, color: Some(l.line.color) });
    }
    // 棒の上の数（ltValueLabels）: どれかが 1 本の幅に入らなければ、どの棒にも描かない。平均線に掛かるなら線の上へ・札に掛かるなら札の上へ
    if !tops.iter().any(|v| measure(&v.text, fs, true) > gw - 2.) {
        for mut v in tops {
            let hw = measure(&v.text, fs, true) / 2. + 2.;
            for l in avgs.iter().map(|l| &l.line) {
                if v.x + hw > l.x0 && v.x - hw < l.x1 && v.y - 11. < l.y + 2. && v.y + 3. > l.y - 2. {
                    v.y = l.y - 5.;
                }
            }
            for b in &boxes {
                if v.x + hw > b.0 && v.x - hw < b.1 && v.y - 11. < b.3 && v.y + 3. > b.2 {
                    v.y = b.2 - 4.;
                }
            }
            t.texts.push(v);
        }
    }
    // 凡例と知らせ
    let part = lm.bars.iter().find(|b| b.partial);
    // 途中の月のわけは 1 回だけ言う（「※ 10月は途中・10月は途中なので、…」と並べない）
    let why = part.filter(|_| !cap && show_cur.is_some()).map(|p| {
        let mark = format!("※ {}は途中", p.label);
        let had = foot.contains(&mark);
        foot.retain(|x| *x != mark);
        format!("{}{}は途中なので、{}の月平均に入れていません", if had { "※ " } else { "" }, p.label, lm.cur_label)
    });
    // 設備を並べた図の凡例は設備の名なので、何を何で割った数かは知らせの頭で言う（題にも凡例にも出ず、分からなかった）
    let mut notes = Vec::new();
    if let Some((_, base, word)) = CAP.get(o.per).filter(|_| group) {
        notes.push(format!("{word}（{} ÷ {base}）", series::name(ms, &ms[j])));
    }
    notes.extend(foot);
    if more > 0 {
        notes.push(format!("{} / {} 台（設備で絞れます）", ser.len(), ser.len() + more));
    }
    if group && more == 0 {
        notes.push("平均線は全体のときだけ".into());
    }
    notes.extend(why);
    let mut note = notes.join("・");
    if want_legend {
        let name = |l: &L, short: bool| {
            let n = if short { &l.short } else { &l.text };
            if l.in_legend {
                format!("{n} {}", vt(l.v))
            } else {
                n.clone()
            }
        };
        let tw = |x: &str| measure(x, 12., false);
        let bars_w: f32 = ser.iter().map(|q| tw(&q.name) + 28.).sum();
        // 図の幅に入らなければ、線の名を短い名に
        let short = bars_w + avgs.iter().map(|l| tw(&name(l, false)) + 28.).sum::<f32>() > w;
        // 詰めても（印と字 14・間 4）入らなければ、線の札に名のある線は凡例から外す（最後の名が途中で切れた）
        let tight = ser.iter().map(|q| tw(&q.name) + 18.).sum::<f32>() + avgs.iter().map(|l| tw(&name(l, short)) + 18.).sum::<f32>();
        let named = tight > w;
        let leg = |name: String, color: u32, mark: LegMark| Leg { name, color, mark, form: DotForm::Round };
        t.legend = ser.iter().map(|q| leg(q.name.clone(), q.color, LegMark::Bar)).collect();
        t.legend.extend(
            avgs.iter()
                .filter(|l| l.in_legend || !named)
                .map(|l| leg(name(l, short), l.line.color, if l.line.dash.0 > 4. { LegMark::Dash } else { LegMark::Short })),
        );
        // 低い図は、知らせを凡例と同じ段に（入りきるときだけ。図の高さを 1 段分空ける）
        let all: String = t.legend.iter().map(|l| l.name.as_str()).collect();
        let leg_w = tw(&all) + t.legend.len() as f32 * 28.;
        if t.legend_below && full < 260. && !note.is_empty() && leg_w + tw(&note) + 16. <= w {
            t.note = std::mem::take(&mut note);
        }
    }
    // 指を置いたときの線の印は、札の後ろを通す（低い図では札が線に掛かる）
    let tags = |y: f32| boxes.iter().filter(move |b| b.2 < y + 3. && y - 1. < b.3).map(|b| (b.0, b.1)).collect();
    t.tips.extend(avgs.iter().map(|l| Zone {
        under: tags(l.line.y),
        ..Zone::new(Area::Line(l.line.x0, l.line.y, l.line.x1, l.line.y), format!("{}: {}", l.text, fmt::num(l.v)))
    }));
    t.lines = avgs.into_iter().map(|l| l.line).collect();
    (t, note)
}

/// 今の画面の数の決まりの評価関数（program/tools/longterm-check.mjs の 1〜5・7）と同じ事例。
#[cfg(test)]
mod tests {
    use super::*;

    /// 2024-04〜2026-10 の毎月。A は 10（2025-03 だけ 40）・B は 20（割る数は A 2・B 4）。10 月は 3 日分（途中）
    fn keys() -> Vec<String> {
        (2024 * 12 + 3..=2026 * 12 + 9).map(|n| format!("{}-{:02}", n / 12, n % 12 + 1)).collect()
    }

    fn ser(den: bool, a_mar_den: f64) -> Vec<Ser> {
        let one = |get: &dyn Fn(&str) -> f64, d: &dyn Fn(&str) -> f64| Ser {
            get: keys().iter().map(|k| Some(get(k))).collect(),
            den: den.then(|| keys().iter().map(|k| Some(d(k))).collect()),
            ..Ser::default()
        };
        let pick = |k: &str, mar: f64, oct: f64, v: f64| match k {
            "2025-03" => mar,
            "2026-10" => oct,
            _ => v,
        };
        vec![one(&|k| pick(k, 40., 3., 10.), &|k| pick(k, a_mar_den, 1., 2.)), one(&|k| pick(k, 20., 6., 20.), &|k| pick(k, 4., 2., 4.))]
    }

    fn near(a: Option<f64>, b: f64) -> bool {
        a.is_some_and(|a| (a - b).abs() < 1e-9 * b.abs().max(1.))
    }

    fn labels(m: &Model) -> Vec<&str> {
        m.bars.iter().filter(|b| b.kind == Kind::Past).map(|b| b.label.as_str()).collect()
    }

    #[test]
    fn 過去の年は月平均で今年は十二本() {
        let o = Opts::of(&Value::Null);
        let m = model(&keys(), Some(("2024-01-01", "2026-10-03")), &o, &ser(false, 2.)).unwrap();
        assert_eq!(labels(&m), ["2024年", "2025年"]);
        assert_eq!((m.bars[0].months, m.bars[0].rows.len()), (9, 9));
        assert!(near(m.bars[0].vals[0], 10.) && near(m.bars[0].vals[1], 20.));
        assert!(m.bars[1].months == 12 && near(m.bars[1].vals[0], 12.5) && near(m.bars[1].total, 32.5));
        let mon = &m.bars[2..];
        assert_eq!((mon.len(), mon[0].label.as_str(), mon[11].label.as_str()), (12, "1月", "12月"));
        assert!(mon[10].future && mon[11].future && mon[10].total.is_none() && !mon[9].future);
        assert!(mon[9].partial && !mon[8].partial);
        // 平均線: 途中の 10 月は入れない・過去は 21 か月
        assert!(m.avg.cur_n == 9 && near(m.avg.cur, 30.));
        assert!(m.avg.past_n == 21 && near(m.avg.past, (9. * 30. + 12. * 30. + 30.) / 21.) && m.avg.past_label == "2024年〜2025年");
        // 期間の終わりが月末なら途中ではない
        let e = model(&keys(), Some(("2024-01-01", "2026-10-31")), &o, &ser(false, 2.)).unwrap();
        assert!(e.avg.cur_n == 10 && e.bars.iter().all(|b| !b.partial));
    }

    #[test]
    fn 年度と期間の年をすべて() {
        let fy = Opts::of(&json!({"lt": {"span": "fy", "fy": 4}}));
        let m = model(&keys(), Some(("2024-01-01", "2026-10-03")), &fy, &ser(false, 2.)).unwrap();
        assert_eq!(m.cur_label, "2026年度");
        assert_eq!(labels(&m), ["2023年度", "2024年度", "2025年度"]);
        assert!(m.bars[0].none && m.bars[0].total.is_none());
        assert!(m.bars[1].months == 12 && near(m.bars[1].vals[0], 12.5));
        assert_eq!(m.bars[3..].iter().map(|b| b.label.as_str()).collect::<Vec<_>>()[..2], ["4月", "5月"]);
        // 直近 5 年: データの無い年も場所を取り、平均には入れない・直近 2 年は期間の前の年を数えない・期間が無ければ答えの最初の年から
        let o = Opts::of(&Value::Null);
        let m = model(&keys(), Some(("2022-01-01", "2026-10-03")), &o, &ser(false, 2.)).unwrap();
        assert_eq!(labels(&m), ["2022年", "2023年", "2024年", "2025年"]);
        assert!(m.bars[..2].iter().all(|b| b.none && b.total.is_none() && b.months == 0 && b.rows.is_empty()));
        assert!(m.avg.past_n == 21 && m.avg.years == 2 && m.avg.past_label == "2024年〜2025年");
        assert_eq!(labels(&model(&keys(), Some(("2025-01-01", "2026-10-03")), &o, &ser(false, 2.)).unwrap()), ["2025年"]);
        assert_eq!(labels(&model(&keys(), None, &o, &ser(false, 2.)).unwrap()), ["2024年", "2025年"]);
        assert!(model(&["A".into()], None, &o, &[]).is_none());
    }

    #[test]
    fn 実力は合計どうしの割り算() {
        let o = Opts::of(&Value::Null);
        let m = model(&keys(), Some(("2024-01-01", "2026-10-03")), &o, &ser(true, 1.)).unwrap();
        let y = &m.bars[1];
        assert!(m.ratio && near(y.vals[0], 150. / 23.) && near(y.total, 390. / 71.));
        // 途中の 10 月も入れる（9 か月 × 30 ＋ 9）÷（9 × 6 ＋ 3）
        assert!(m.avg.cur_n == 10 && near(m.avg.cur, 279. / 57.));
        let mut z = ser(true, 1.);
        let feb = keys().iter().position(|k| k == "2026-02").unwrap();
        for q in &mut z {
            q.get[feb] = Some(0.);
            q.den.as_mut().unwrap()[feb] = Some(0.);
        }
        assert_eq!(model(&keys(), None, &o, &z).unwrap().bars[3].total, None);
    }

    #[test]
    fn 書式の既定と値の選び() {
        let o = |v: Value| Opts::of(&json!({ "lt": v }));
        let d = Opts::of(&Value::Null);
        assert_eq!((d.fy, d.from, d.avg.as_str(), d.per), (false, 1, "both", 0));
        assert!(!o(json!({"span": "fy", "fy": 1})).fy);
        assert_eq!((o(json!({"avg": "x", "per": "y"})).avg.as_str(), o(json!({"per": "y"})).per), ("both", 0));
        let ms = json!([{"agg": "lots"}, {"agg": "base", "base": "稼働直"}, {"agg": "base", "base": "換算稼働日"}]);
        assert_eq!((cap_pick(arr(&ms), 0), cap_pick(arr(&ms), 1)), (Ok((0, 2)), Ok((0, 1))));
        assert!(cap_pick(&arr(&ms)[..1], 0).is_err());
    }

    /// 2025-12〜2026-10 の毎月（10 月は 3 日まで）の答え。値は 100（12 月だけ 60）。
    fn answer() -> Value {
        let keys =
            ["2025-12", "2026-01", "2026-02", "2026-03", "2026-04", "2026-05", "2026-06", "2026-07", "2026-08", "2026-09", "2026-10"];
        let cells: Vec<Value> = keys.iter().map(|k| json!({"r": [k], "c": [], "v": [if *k == "2025-12" { 60 } else { 100 }]})).collect();
        json!({"dims": {"rows": [{"column": "@workday", "part": "ym"}], "cols": []}, "measures": [{"agg": "lots"}], "cells": cells,
            "period": {"ranges": [{"from": "2025-01-01", "to": "2026-10-03"}]}})
    }

    fn texts(w: f32, h: f32, roles: &[Role]) -> Vec<String> {
        let m = |t: &str, z: f32, _: bool| t.chars().map(|c| if c.is_ascii() { 0.6 } else { 1. }).sum::<f32>() * z;
        let (t, _) = long(&json!({"visual": "longterm", "source": "work"}), &answer(), w, h, &m);
        t.texts.into_iter().filter(|x| roles.contains(&x.role)).map(|x| x.text).collect()
    }

    #[test]
    fn 狭い図の目盛りは印を残し月をそろえる() {
        let tick = |w: f32| texts(w, 300., &[Role::Tick, Role::Future]);
        // 広い: 途中の月は「10月※」・狭い: どの月も数だけで印は残る・もっと狭い: 3 か月おき（「101112」とつながらない）
        assert_eq!(tick(620.)[9..], ["9月", "10月※", "11月", "12月"]);
        assert_eq!(tick(420.)[9..], ["9月", "10※", "11月", "12月"]);
        assert_eq!(tick(360.)[9..], ["9", "10※", "11", "12"]);
        assert_eq!(tick(230.)[1..], ["1", "4", "7", "10※"]);
        assert!([620., 420., 360., 230.].iter().all(|w| tick(*w).iter().all(|t| !t.contains('…'))));
    }

    #[test]
    fn 狭い過去の組の名は途中で切らず低い図では省く() {
        assert_eq!(texts(900., 300., &[Role::Group]), ["過去の年", "2026年"]);
        assert_eq!(texts(420., 300., &[Role::Group]), ["過去", "2026年"]);
        assert!(texts(420., 90., &[Role::Group]).is_empty());
    }

    /// 平均線の札は、基準線にも名前にも乗らない（1280 で札が「目標 20」の線を隠し、目標の線の札に見えた）。線のすぐ上か下に置く
    #[test]
    fn 平均線の札は基準線に乗らない() {
        let est = |t: &str, z: f32, _: bool| t.chars().map(|c| if c.is_ascii() { 0.6 } else { 1. }).sum::<f32>() * z;
        // 棒は 9・10 月だけ（左が空いて札が置ける。撮った場面の形）
        let mut d = answer();
        d["cells"] = json!([{"r": ["2026-09"], "c": [], "v": [100]}, {"r": ["2026-10"], "c": [], "v": [110]}]);
        let mut seen = 0;
        // 低い図から高い図まで、平均線の上下の近くに目標を振る
        for (h, goal) in [150., 170., 190., 220., 260.].into_iter().flat_map(|h| (60..=480).step_by(20).map(move |g| (h, g))) {
            let p = json!({"visual": "longterm", "source": "work", "fmt": {"refs": [{"value": goal, "label": "目標"}]}});
            let (t, _) = long(&p, &d, 620., h, &est);
            let (r, tags) = (&t.refs[0], t.lines.iter().filter_map(|l| l.tag.map(|b| (l.y, b))).collect::<Vec<_>>());
            seen += tags.len();
            for (y, (x, top, w, th)) in tags {
                assert!(top >= r.at + 2. || top + th <= r.at - 2., "{h}: 札 {top}〜{} が線 {} に乗る", top + th, r.at);
                assert!(
                    x + w <= 606. - super::super::panel::ref_w(&r.text, t.fs) || top >= r.at || top + th <= r.at - 4. - t.fs,
                    "{h}: 名前に乗る"
                );
                assert!((y - top - th).max(top - y) < 23., "{h}: 線から離れすぎ");
            }
        }
        assert!(seen > 60, "札が出た図 {seen}");
    }

    /// 指を置いた説明: 棒のほかに、データの無い年・平均線・基準線にも字がある（段 G2c-5b）
    #[test]
    fn lines_and_empty_years_have_tips() {
        let est = |t: &str, z: f32, _: bool| t.chars().count() as f32 * z;
        let mut d = answer();
        d["period"]["ranges"][0]["from"] = json!("2024-01-01");
        let p = json!({"visual": "longterm", "source": "work", "fmt": {"refs": [{"value": 1200, "label": "目標"}, {"value": 90}]}});
        let (t, _) = long(&p, &d, 900., 300., &est);
        let zs = super::super::tip::long(&t);
        for want in ["2024年: 期間の中ですが、データがありません", "2026年の月平均（9 か月）: 100", "目標 1,200", "基準 90"]
        {
            assert!(zs.iter().any(|z| z.text == want), "{want}: {:?}", zs.iter().map(|z| &z.text).collect::<Vec<_>>());
        }
        assert_eq!(zs.iter().filter(|z| z.text.contains("か月）")).count(), t.lines.len(), "線ごとに 1 つ");
    }

    #[test]
    fn 途中の月のわけは一回だけ言う() {
        let m = |t: &str, z: f32, _: bool| t.chars().count() as f32 * z;
        let (_, note) = long(&json!({"visual": "longterm", "source": "work"}), &answer(), 420., 300., &m);
        assert_eq!(note, "※ 2025年は 1 か月の月平均・※ 10月は途中なので、2026年の月平均に入れていません");
    }

    /// 詰めても入らない凡例は、線の札に名のある平均線を外して系列の名を全部残す（前は最後の「2026年の月平均」が途中で切れた）。
    #[test]
    fn a_full_legend_drops_lines_named_on_the_chart() {
        let names = ["ANF", "CAL", "CR1", "CR2", "DL2", "HOT"];
        let cells: Vec<Value> = names.iter().map(|n| json!({"r": ["2026-09-20"], "c": [n], "v": [5]})).collect();
        let d = json!({"dims": {"rows": [{"column": "@workday", "part": ""}], "cols": [{"column": "@equip"}]},
            "measures": [{"agg": "lots"}], "cells": cells});
        let est = |t: &str, z: f32, _: bool| t.chars().map(|c| if c.is_ascii() { 0.55 } else { 1. }).sum::<f32>() * z;
        let p = json!({"visual": "longterm", "source": "work"});
        let legend = |w: f32| long(&p, &d, w, 300., &est).0.legend.into_iter().map(|l| l.name).collect::<Vec<_>>();
        assert_eq!(legend(900.).len(), 7, "広ければ平均線も");
        assert_eq!(legend(300.), names);
    }
}

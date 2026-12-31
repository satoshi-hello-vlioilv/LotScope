//! 関係を見る形: ヒートマップ（行 × 列の値を色の濃さで）・散布図（2 つの値の点と直線）。今の画面の heatChart・scatterChart と同じ数。

use super::super::bubble::{self, free_names};
use super::super::panel::{self, arr, s};
use super::super::slice::truthy;
use super::super::tip::{Area, Zone};
use super::super::trend::{self, dash_runs, Key};
use super::super::{fmt, look, series};
use super::{notes, At, Draw, Frame, Mark, Plot, Tone, ALERT};
use serde_json::Value;

/// ヒートマップの列と、一覧の集計表で描く行の上限・列のいちばん狭い幅
const COLS: usize = 40;
const ROWS: usize = 80;
const CELL_W: f32 = 14.;
/// 一覧の集計表の図の、1 行の高さ（入らなければ縦に送る）
const ROW_H: f32 = 22.;
/// 濃さの物差しの段・列の名の段の高さ
const RAMP_H: f32 = 20.;
const HEAD_H: f32 = 22.;
/// パネルのヒートマップの、1 行の高さの下限
const ROW_MIN: f32 = 15.;
/// 値の無い升の色
const BLANK: u32 = 0xf3f5f7;

/// 濃さ t（0〜1）の色。
fn shade(t: f64) -> u32 {
    look::hsl(174., (30. + 32. * t).round() / 100., (96. - 66. * t).round() / 100.)
}

/// 列の名を 2 段に互い違いに書くときの、足す高さ
const STAGGER: f32 = 14.;
/// 列の名を縦に積むときの、1 字の高さと字の数の上限
const STACK: (f32, usize) = (11.5, 5);

/// 描く列の範囲を、上の段（束）の途中で切らない所まで狭める（1 つも残らなければ、そのまま）。
fn whole_bands(cols: &[Vec<String>], (from, to): (usize, usize)) -> (usize, usize) {
    let same = |i: usize| i > 0 && i < cols.len() && cols[i].len() > 1 && cols[i - 1][..cols[i].len() - 1] == cols[i][..cols[i].len() - 1];
    let a = (from..to).find(|i| !same(*i));
    let b = (from + 1..=to).rev().find(|i| !same(*i));
    match (a, b) {
        (Some(a), Some(b)) if a < b => (a, b),
        _ => (from, to),
    }
}

/// 列の名の書き方。
#[derive(Clone, Copy, PartialEq)]
enum Heads {
    /// 1 段。何列おきに書くか
    Every(usize),
    /// 2 段に互い違い
    Stagger,
    /// 1 字ずつ縦に。字の数・終わりの字を残すか（始まりの字がどれも同じとき）
    Stack(usize, bool),
}

/// 縦に積む字の数 n で、名がどれも別の名に読める残し方（始まりの字か、終わりの字か）。どちらでも同じ名が出るなら None。
fn told_apart(names: &[String], n: usize) -> Option<bool> {
    let apart = |tail: &bool| {
        let xs: std::collections::BTreeSet<Vec<String>> = names.iter().map(|t| stacked(t, n, *tail)).collect();
        xs.len() == names.iter().collect::<std::collections::BTreeSet<_>>().len()
    };
    // 1 字だけ残しても、何の名か読めない
    let cut = names.iter().any(|t| t.chars().count() > n);
    if cut && n < 3 {
        return None;
    }
    [false, true].into_iter().find(apart)
}

/// 名の字を n 字までに（入らない分は「︙」。tail … 終わりの字を残す）。
fn stacked(t: &str, n: usize, tail: bool) -> Vec<String> {
    let tall = |c: char| match c {
        'ー' | 'ｰ' | '-' => '︱',
        '（' | '(' => '︵',
        '）' | ')' => '︶',
        _ => c,
    };
    let mut xs: Vec<String> = t.chars().map(|c| tall(c).to_string()).collect();
    if xs.len() > n && tail {
        xs.drain(..xs.len() + 1 - n);
        xs.insert(0, "︙".into());
    } else if xs.len() > n {
        xs.truncate(n - 1);
        xs.push("︙".into());
    }
    xs
}

/// 図の上の高さ（濃さの物差しと列の名）。
fn heat_head(h: f32, fm: &Value) -> f32 {
    HEAD_H + if h >= 120. && s(fm, "legend") != "none" { RAMP_H } else { 0. }
}

/// パネルに描く行の数（1 行に数が入る高さ。日付の字が上下で触れ合い、数も消えた）。more … 2 段・縦書きの列の名に要る分。今の画面も同じ式（more は 0）。
fn heat_fit(p: &Value, d: &Value, h: f32, more: f32) -> usize {
    let bands = if arr(&d["dims"]["cols"]).len() > 1 { STAGGER } else { 0. };
    ((h - 4. - heat_head(h, &p["fmt"]) - bands - more) / ROW_MIN).floor().max(2.) as usize
}

/// 一覧の集計表で、行を全部描くのに要る高さ。
pub fn heat_need(p: &Value, d: &Value) -> f32 {
    // 列の名は 2 段になることがある（日付の列は間引けるので 1 段）。段が 2 つ以上なら、上の段の名を 1 段上に
    let dims = arr(&d["dims"]["cols"]);
    let two = dims.last().is_some_and(|x| !panel::is_time_dim(x));
    let more = if dims.len() > 1 { STAGGER } else { 0. } + if two { STAGGER } else { 0. };
    heat_head(f32::MAX, &p["fmt"]) + more + ROW_H * series::row_leaves(d).len().min(ROWS) as f32 + 4.
}

/// 濃さの端に入れる升か（空欄のまとまりは入れない: 1 行だけ桁違いに大きいと、ほかの升がどれも同じ淡い色になる）。
fn filled(r: &[String], k: &[String]) -> bool {
    !r.iter().chain(k).any(String::is_empty)
}

/// ヒートマップ: 行の葉 × 列の葉の値を色の濃さで。字が入る升には数も。
pub(super) fn heat(mut c: Draw) -> (Plot, String) {
    let d = c.d;
    let fit = if c.list { ROWS } else { heat_fit(c.p, d, c.h, 0.) };
    let (mut rows, mut cut) = series::fit_rows(c.p, d, fit);
    let mut names: Vec<String> = rows.iter().map(|r| super::rank::short_name(&c, r)).collect();
    let longest = names.iter().map(|t| c.wide(t, c.fs, false)).fold(0., f32::max);
    let x0 = (longest + 16.).min(c.w * 0.35).max(40.).round();
    let crossed = !arr(&d["dims"]["cols"]).is_empty();
    let mut cols = if crossed { series::col_leaves(d) } else { vec![Vec::new()] };
    let all = cols.len();
    // 一覧の図は、数がどの升にも入る幅にする（少し狭いだけの升では、濃い升ほど数が抜けた）
    let widest = |v: f64| c.wide(&c.lf.tag(v), c.fs, true) + 3.;
    // 描く行の分だけを測る（行が 2000 あると、描かない升の字の幅の方がずっと多い）
    let shown = || rows.iter().flat_map(|r| cols.iter().filter_map(|k| c.value(r, k, c.j)));
    let cell = if c.list { shown().map(widest).fold(CELL_W, f32::max).min(CELL_W * 1.5) } else { CELL_W };
    let most = COLS.min((((c.w - x0 - 10.) / cell).floor() as usize).max(1));
    // 日付の列が入らないときは、新しい方を残す
    // （答えに先頭の列しか来ていないときは、先頭から並べる。新しい方と読めないように）
    let newest = all > most && !truthy(&d["truncated"]["cols"]) && panel::is_time_dim(&d["dims"]["cols"][0]);
    let (from, to) = whole_bands(&cols, if newest { (all - most, all) } else { (0, all.min(most)) });
    cols.truncate(to);
    cols.drain(..from);
    let less = match all > cols.len() {
        true => format!("列は{} {} / {all}", if newest { "新しい方の" } else { "先頭の" }, cols.len()),
        false => String::new(),
    };
    let head = heat_head(c.h, &c.p["fmt"]);
    let cw = ((c.w - 10. - x0) / cols.len() as f32).min(if crossed { 240. } else { 320. });
    let xd = s(&c.p["fmt"], "xdate");
    let heads: Vec<String> = if crossed { cols.iter().map(|k| short_col(d, k, xd, k.len() - 1)).collect() } else { Vec::new() };
    // 段が 2 つ以上の列は、上の段の名を束ねて 1 段上に 1 回だけ書く
    let bands = if crossed && cols[0].len() > 1 { STAGGER } else { 0. };
    // 種類の名は間引くと何の列か分からないので、1 段に入らなければ 2 段に互い違いに書く
    let need = heads.iter().map(|t| c.wide(t, c.fs, false)).fold(0., f32::max) + 6.;
    let kind = crossed && arr(&d["dims"]["cols"]).last().is_some_and(|x| !panel::is_time_dim(x)) && need > cw;
    let letters = heads.iter().map(|t| t.chars().count()).max().unwrap_or(0).min(STACK.1).min((c.h * 0.25 / STACK.0) as usize);
    let tail = if kind && letters > 1 { told_apart(&heads, letters) } else { None };
    let how = match (kind, tail) {
        (true, _) if need.min(60.) <= cw * 2. => Heads::Stagger,
        (_, Some(tail)) => Heads::Stack(letters, tail),
        _ => Heads::Every((need.min(60.) / cw).ceil().max(1.) as usize),
    };
    let more = match how {
        Heads::Stagger => STAGGER,
        Heads::Stack(n, _) => STACK.0 * (n - 1) as f32,
        Heads::Every(_) => 0.,
    };
    // 並べた図は、列の名の高さをいちばん高い図に合わせる（そろえた日付の行が、図ごとに上下にずれた）
    let more = c.p["_head"].as_f64().map_or(more, |h| more.max(h as f32 - head - bands));
    if !c.list && more > 0. {
        (rows, cut) = series::fit_rows(c.p, d, heat_fit(c.p, d, c.h, more));
        names = rows.iter().map(|r| super::rank::short_name(&c, r)).collect();
    }
    let fr = Frame { x0, x1: c.w - 10., y0: head + bands + more, y1: c.h - 4. };
    c.out.head = fr.y0;
    let ch = (fr.ih() / rows.len().max(1) as f32).min(if c.p["_many"] == true { 64. } else { (cw * 4.).max(64.) });
    let vals: Vec<Vec<Option<f64>>> = rows.iter().map(|r| cols.iter().map(|k| c.value(r, k, c.j)).collect()).collect();
    let cells = || rows.iter().zip(&vals).flat_map(|(r, xs)| cols.iter().zip(xs).filter_map(move |(k, v)| Some((filled(r, k), (*v)?))));
    let named = cells().any(|x| x.0);
    let flat = || cells().filter(|x| x.0 || !named).map(|x| x.1);
    let ext: Vec<f64> = arr(&c.p["_extent"]).iter().filter_map(Value::as_f64).collect();
    // 足し上げない値（平均など）は、いちばん小さい値から塗る（0 から塗ると、どの升も同じ濃さに見えた）
    let zero = if super::sums_up(&c.measures()[c.j], false) { 0. } else { f64::INFINITY };
    let lo = ext.first().copied().unwrap_or_else(|| flat().fold(f64::INFINITY, f64::min)).min(zero);
    let lo = if lo.is_finite() { lo } else { 0. };
    let hi = flat().chain(ext.get(1).copied()).fold(lo, f64::max);
    // 値がどれも同じなら、中くらいの濃さ
    let deep = |v: f64| if hi > lo { ((v - lo) / (hi - lo)).clamp(0., 1.) } else { 0.5 };
    if head > HEAD_H {
        c.ramp((lo, hi), fr.x0);
    }
    if crossed {
        c.col_names(&fr, &heads, cw, how);
        if bands > 0. {
            c.col_bands(&fr, &cols, cw, more);
        }
    }
    let mut missed = 0;
    for (i, r) in rows.iter().enumerate() {
        let y0 = fr.y0 + ch * i as f32;
        let name = c.fit(&names[i], fr.x0 - 12., c.fs, false);
        c.word(name, (fr.x0 - 8., y0 + ch / 2. + 4.), fr.x0 - 10., At::End, Tone::Axis);
        let who = series::leaf_name(d, r, 0);
        for (k, col) in cols.iter().enumerate() {
            let (v, x) = (vals[i][k], fr.x0 + cw * k as f32);
            let color = v.map_or(BLANK, |v| shade(deep(v)));
            let at = if crossed { format!("{who} / {}", series::leaf_name(d, col, arr(&d["dims"]["rows"]).len())) } else { who.clone() };
            let title = format!("{at}: {}", v.map_or("なし".into(), fmt::num));
            let area = (x + 0.5, y0 + 0.5, cw - 1., ch - 1.);
            c.out.zones.push(Zone::new(Area::Rect(area.0, area.1, area.2, area.3), title.clone()));
            let key = v.map(|_| Key { r: r.clone(), c: col.clone(), m: c.j });
            let (x, y, w, h) = area;
            c.out.marks.push(Mark::Box { x, y, w, h, r: 2., tone: Tone::Raw(color), op: 1., key, title, styled: false });
            let t = v.map_or(String::new(), |v| c.lf.tag(v));
            if ch >= 14. && !t.is_empty() && c.holds(&t, cw - 1.) {
                // 淡い升は地との差が大きいので縁を付けない（升は数千になり、縁の分だけ描く物が 9 倍になる）
                let tone = if look::white_contrast(color) < 3. { Tone::Ink } else { super::on(color) };
                c.word(t, (x + w / 2., y + h / 2. + 4.), w, At::Middle, tone);
            } else if v.is_some() {
                missed += 1;
            }
        }
    }
    c.out.reach = flat()
        .fold(None, |a: Option<(f64, f64)>, v| Some(a.map_or((v, v), |a| (a.0.min(v), a.1.max(v)))))
        .map_or(Vec::new(), |a| vec![a.0, a.1]);
    let few = match missed {
        0 => "",
        n if n * 2 > cells().count() => super::FEW_CELLS,
        _ => super::NARROW_CELL,
    };
    let thin = if kind && how != Heads::Stagger && matches!(how, Heads::Every(n) if n > 1) { THIN_HEADS } else { "" };
    let blank = if cells().any(|x| x.1 > hi || x.1 < lo) { BLANK_OUT } else { "" };
    (c.out, notes(&[&cut, &less, blank, few, thin]))
}

/// 種類の列の名を間引いたとき
const THIN_HEADS: &str = "書けない列の名は、升を指すと出ます";
/// 空欄のまとまりが、濃さの端より大きいとき
pub(super) const BLANK_OUT: &str = "（空欄）は濃さの物差しの外";

/// 列の葉の短い名（from 段目から下。日付は 9/21 の形）。
fn short_col(d: &Value, p: &[String], xd: &str, from: usize) -> String {
    let nr = arr(&d["dims"]["rows"]).len();
    let one = |(i, k): (usize, &String)| {
        let x = &d["dims"]["cols"][i];
        let day = panel::is_time_dim(x).then(|| trend::tick_text(k, trend::time_part(x), xd)).filter(|t| !t.is_empty());
        day.unwrap_or_else(|| panel::label(d, nr + i, k))
    };
    p.iter().enumerate().skip(from).map(one).collect::<Vec<_>>().join(" / ")
}

/// 散布図の端: 縦の下・上、横の下・上。
fn dot_ends(pts: &[(Vec<String>, f64, f64)]) -> Option<[f64; 4]> {
    pts.iter().fold(None, |a: Option<[f64; 4]>, (_, x, y)| {
        let a = a.unwrap_or([*y, *y, *x, *x]);
        Some([a[0].min(*y), a[1].max(*y), a[2].min(*x), a[3].max(*x)])
    })
}

/// 最小二乗の直線と相関（r … 点が 2 つだけか、どちらかの値が全部同じなら、相関は言えない）。
struct Line {
    slope: f64,
    icpt: f64,
    r: Option<f64>,
}

fn line_of(pts: &[(Vec<String>, f64, f64)]) -> Option<Line> {
    let n = pts.len() as f64;
    let mean = |g: fn(&(Vec<String>, f64, f64)) -> f64| pts.iter().map(g).sum::<f64>() / n;
    let (mx, my) = (mean(|p| p.1), mean(|p| p.2));
    let sum = |g: &dyn Fn(f64, f64) -> f64| pts.iter().map(|p| g(p.1 - mx, p.2 - my)).sum::<f64>();
    // 値が全部同じなら 0（平均の丸めの分だけ残り、意味の無い直線が出た）
    let flat = |g: fn(&(Vec<String>, f64, f64)) -> f64, v: f64| {
        let big = pts.iter().map(|p| g(p).abs()).fold(0., f64::max) * 1e-12;
        if v <= n * big * big {
            0.
        } else {
            v
        }
    };
    let sxy = sum(&|x, y| x * y);
    let (sxx, syy) = (flat(|p| p.1, sum(&|x, _| x * x)), flat(|p| p.2, sum(&|_, y| y * y)));
    let slope = if sxx > 0. && syy > 0. { sxy / sxx } else { 0. };
    let r = (pts.len() > 2 && sxx > 0. && syy > 0.).then(|| sxy / (sxx * syy).sqrt());
    (sxx > 0.).then_some(Line { slope, icpt: my - slope * mx, r })
}

/// 相関係数の言い方。
fn strength(r: f64) -> String {
    let name = match r.abs() {
        a if a >= 0.7 => "強い",
        a if a >= 0.4 => "中くらいの",
        a if a >= 0.2 => "弱い",
        _ => return "ほとんど無い相関".into(),
    };
    format!("{name}{}相関", if r > 0. { "正の" } else { "負の" })
}

/// 小数 3 桁まで（今の画面の Math.round(r * 1000) / 1000）。
fn mill(v: f64) -> String {
    fmt::num((v * 1000. + 0.5).floor() / 1000.)
}

/// 散布図: 行の葉ごとに、1 つ目の値を横・2 つ目の値を縦にした点。3 点以上なら最小二乗の直線も。
pub(super) fn scatter(mut c: Draw) -> (Plot, String) {
    let d = c.d;
    if c.measures().len() < 2 {
        return c.none("散布図は、値を 2 つ入れると描けます（1 つ目＝横・2 つ目＝縦。行の葉ごとに 1 点）。");
    }
    let one = |r: Vec<String>| Some((c.value(&r, &[], 0)?, c.value(&r, &[], 1)?)).map(|(x, y)| (r, x, y));
    let pts: Vec<(Vec<String>, f64, f64)> = series::row_leaves(d).into_iter().filter_map(one).collect();
    let (n, Some(e)) = (pts.len(), dot_ends(&pts).filter(|_| pts.len() >= 2)) else {
        return c.none("両方の値がある点が 2 つ未満です。");
    };
    c.out.reach = e.to_vec();
    let fit = line_of(&pts);
    let r = fit.as_ref().and_then(|l| l.r);
    let mills = |v: Option<f64>| v.map_or("—".into(), mill);
    let mut strip = 0.;
    if c.list {
        let of = |g: fn(&Line) -> f64| fit.as_ref().map_or("—".into(), |l| fmt::num(g(l)));
        let rows = [
            ("点の数", fmt::num(n as f64)),
            ("相関係数 r", mills(r)),
            ("R²", mills(r.map(|r| r * r))),
            ("傾き", of(|l| l.slope)),
            ("切片", of(|l| l.icpt)),
        ];
        strip = c.side("関係の強さ", &rows, 2);
    }
    let (ry, rx) = (c.span((e[0], e[1]), 0), c.span((e[2], e[3]), 1));
    let fr = Frame { x0: c.gutter(&ry), x1: c.w - 18., y0: 26. + strip, y1: c.h - 36. };
    c.span_axis(&fr, &ry);
    let x = |v: f64| fr.x0 + fr.iw() * panel::frac_of(v, rx.0, rx.1);
    let y = |v: f64| fr.y1 - fr.ih() * panel::frac_of(v, ry.0, ry.1);
    c.num_axis(&fr, &rx);
    let color = trend::ser_colors(c.p, d)[0];
    let inside = |v: f64| v >= ry.0 && v <= ry.1;
    let (mut dots, mut out) = (Vec::new(), 0);
    for (r, vx, vy) in &pts {
        if !inside(*vy) {
            out += 1;
            continue;
        }
        let (px, py, name) = (x(*vx), y(*vy), series::leaf_name(d, r, 0));
        let tip = format!("{name}: {}, {}", fmt::num(*vx), fmt::num(*vy));
        let key = Some(Key { r: r.clone(), c: Vec::new(), m: 0 });
        let (tone, o) = (Tone::Raw(color), DOT_R);
        c.out.marks.push(Mark::Box {
            x: px - o,
            y: py - o,
            w: o * 2.,
            h: o * 2.,
            r: o,
            tone,
            op: 0.6,
            key: None,
            title: String::new(),
            styled: false,
        });
        c.out.zones.push(Zone { key, ..Zone::new(Area::Dot(px, py, o), tip) });
        dots.push(((px, py, o), super::rank::short_name(&c, r)));
    }
    let ends = fit.as_ref().filter(|_| n >= 3).and_then(|l| c.trend_line(l, (&rx, &ry), (&x, &y)));
    let dot = |p: &(f32, f32, f32)| [p.0 - p.2, p.0 + p.2, p.1 - p.2, p.1 + p.2];
    c.refs(&fr, y, &dots.iter().map(|x| dot(&x.0)).collect::<Vec<_>>());
    // 直線の上に名前を載せない（線が字の下に隠れた）
    let unnamed = c.dot_names(&fr, dots, ends.map_or(Vec::new(), |(a, b)| along(a, b)), 0);
    let ms = c.measures();
    let (xn, yn) = (series::name(ms, &ms[0]), series::name(ms, &ms[1]));
    let xn = c.fit(&format!("{xn} →"), fr.iw(), c.fs, true);
    c.word(xn, ((fr.x0 + fr.x1) / 2., c.h - 6.), fr.iw(), At::Middle, Tone::Ink);
    // 並べた図は、相関係数を図ごとの右の上に（下の知らせは、どの図にも言えることだけ）
    let own = r.filter(|_| truthy(&c.p["_many"])).map_or(String::new(), |r| format!("r = {}", mill(r)));
    let taken = if own.is_empty() { 0. } else { c.wide(&own, c.fs, true) + 8. };
    c.word(own, (fr.x1, 12. + strip), taken, At::End, Tone::Value);
    let yn = c.fit(&format!("↑ {yn}"), fr.x1 - 6. - taken, c.fs, true);
    c.word(yn, (6., 12. + strip), fr.x1 - 6. - taken, At::Start, Tone::Ink);
    let line = if fit.is_some() && n >= 3 { "破線は最小二乗の直線" } else { "" };
    let word = r.map_or(String::new(), strength);
    let say = r.filter(|_| !c.told(1)).map_or(word.clone(), |r| format!("相関係数 {}（{word}）", mill(r)));
    let count = if c.told(0) { String::new() } else { format!("{} 点", fmt::num(n as f64)) };
    let left = series::row_leaves(d).len() - n;
    let left = if c.list && left > 0 { format!("値の無い {left} 点は除く") } else { String::new() };
    let past = if out > 0 { super::OUTSIDE } else { "" };
    let all = c.few_rows();
    (c.out, notes(&[past, &say, &count, &all, line, &left, unnamed]))
}

/// 点の名前を書くのは、この数まで（これより多いと、ほとんどが重なる）
const NAMES: usize = 60;

/// 点の半径
const DOT_R: f32 = 3.6;

type Range = (f64, f64, Vec<f64>);
type At2 = (f32, f32);

/// 線 a〜b の上の、名前がよける所。
pub(super) fn along(a: At2, b: At2) -> Vec<(f32, f32, f32)> {
    let n = ((b.0 - a.0).hypot(b.1 - a.1) / 5.).ceil().max(1.);
    (0..=n as usize).map(|i| i as f32 / n).map(|t| (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t, 2.)).collect()
}

/// 2 つの線分が交わるか（端が同じ点から出る物は、交わると見ない）。
fn cross((a, b): (At2, At2), (c, d): (At2, At2)) -> bool {
    let side = |p: At2, q: At2, r: At2| (q.0 - p.0) * (r.1 - p.1) - (q.1 - p.1) * (r.0 - p.0);
    side(a, b, c) * side(a, b, d) < 0. && side(c, d, a) * side(c, d, b) < 0.
}

/// 線分が箱の中を通るか。
fn through((a, b): (At2, At2), q: &[f32; 4]) -> bool {
    (0..=20).map(|j| j as f32 / 20.).any(|t| {
        let p = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
        p.0 > q[0] - 1. && p.0 < q[1] + 1. && p.1 > q[2] && p.1 < q[3]
    })
}

/// i 番目の点の名を、離れた空きへ引き出す所: (字の箱, 引き出し線の端)。at … 点（初めの n 個）と、ほかによける物。線は、ほかの点と名（枠の右の端 right より外にある線の名も）を通さない。
fn led_spot(
    at: &[(f32, f32, f32)],
    n: usize,
    i: usize,
    (boxes, ties): (&[[f32; 4]], &[(At2, At2)]),
    (area, right): ([f32; 4], f32),
    (tw, bias): (f32, f32),
) -> Option<([f32; 4], At2)> {
    let (x, y, _) = at[i];
    // 点 p から線分（点 i 〜 e）までの隔たり
    let off = |p: &(f32, f32, f32), e: At2| {
        let (dx, dy) = (e.0 - x, e.1 - y);
        let t = (((p.0 - x) * dx + (p.1 - y) * dy) / (dx * dx + dy * dy)).clamp(0., 1.);
        (p.0 - x - dx * t).hypot(p.1 - y - dy * t)
    };
    let spot = |r: f32, k: usize| {
        let (s, c) = (k as f32 * std::f32::consts::TAU / 24.).sin_cos();
        let e = (x + r * c, y - r * s);
        let x0 = if c.abs() < 0.4 {
            e.0 - tw / 2.
        } else if c > 0. {
            e.0 + 2.
        } else {
            e.0 - 2. - tw
        };
        let y0 = if c.abs() < 0.4 { e.1 - if s > 0. { 14. } else { 0. } } else { e.1 - 7. };
        ([x0, x0 + tw, y0, y0 + 14.], e)
    };
    let free = |(b, e): &([f32; 4], At2)| {
        let hit = |q: &[f32; 4]| b[0] < q[1] + 2. && q[0] < b[1] + 2. && b[2] < q[3] && q[2] < b[3];
        let cuts = |q: &[f32; 4]| through(((x, y), *e), q);
        b[0] >= area[0] && b[1] <= area[1] && b[2] >= area[2] && b[3] <= area[3]
            && !boxes.iter().any(|q| hit(q) || cuts(q))
            && !ties.iter().any(|t| cross(*t, ((x, y), *e)) || through(*t, b))
            && !at.iter().any(|(x, y, r)| hit(&[x - r - 1., x + r + 1., y - r, y + r]))
            // 重なった点どうしは、どちらの線かを点の真ん中から出して分ける
            && !at[..n].iter().enumerate().any(|(j, p)| j != i && off(p, *e) < p.2.min((p.0 - x).hypot(p.1 - y)) * 0.9)
            && !at[n..].iter().any(|p| p.0 > right + 3. && off(p, *e) < p.2 + 1.)
    };
    // 近くの点の集まりから、外へ向かう方へ先に（引き出し線が集まりを横切らず、交わらない）
    let near = || at[..n].iter().map(|p| (p.0 - x, p.1 - y)).filter(|p| p.0.hypot(p.1) < 60.);
    let (ox, oy) = near().fold((0., 0.), |a, p| (a.0 - p.0, a.1 - p.1));
    let out = ox.hypot(oy).max(1e-3);
    let mut all: Vec<(f32, ([f32; 4], At2))> = [18f32, 26., 36., 48., 62., 80., 100., 125.]
        .into_iter()
        .flat_map(|r| (0..24).map(move |k| (r, k)))
        .map(|(r, k)| {
            let s = spot(r, k);
            let turn = ((s.1 .0 - x) * ox + (s.1 .1 - y) * oy) / (r * out);
            (r * (1. + bias * (1. - turn)), s)
        })
        .collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    all.into_iter().map(|x| x.1).find(free)
}

impl Draw<'_> {
    /// 点の名前を、点・clear（線の上など）・基準線・ほかの名前に掛からない所へ書く（数値ラベルを付けた図だけ）。led … 点のそばに置けない名前のうち、初めの
    /// いくつまでを、離れた空きへ引き出し線で書くか。戻りは、書けない名前があるときの知らせ。
    pub fn dot_names(&mut self, fr: &Frame, dots: Vec<((f32, f32, f32), String)>, clear: Vec<(f32, f32, f32)>, led: usize) -> &'static str {
        if !self.top && !self.inside {
            return "";
        }
        if dots.len() > NAMES {
            return super::NARROW_NAME;
        }
        // 名前の数より後ろの点は、よけるだけの物
        let (mut at, names): (Vec<_>, Vec<_>) = dots.into_iter().unzip();
        at.extend(clear);
        for r in &self.out.refs {
            at.extend((0..=(fr.iw() / 4.) as usize).map(|i| (fr.x0 + 4. * i as f32, r.at, 2.)));
            at.extend((0..=(r.tw / 8.) as usize).map(|i| (r.tx - 8. * i as f32, r.ty - 5., 6.)));
        }
        // 軸の数字・線に掛からないように、図の枠の内に置く（右と上の余白は使ってよい）
        let area = [fr.x0 + 2., self.w, fr.y0 - 14., fr.y1 - 1.];
        let put = free_names(&at, &names, 10, area, &|t| self.wide(t, self.fs, true) + 2., true);
        let wide = |t: &str| self.wide(t, self.fs, true) + 2.;
        let boxes: Vec<[f32; 4]> = put.iter().map(|x| [x.x, x.x + wide(&x.text), x.y - 12., x.y + 2.]).collect();
        let near = |i: usize| {
            let text = bubble::clip(&names[i], 10);
            put.iter().any(|x| x.text == text && (x.x - at[i].0).hypot(x.y - at[i].1) < 40. + wide(&text))
        };
        // 外へ向かう方をどれだけ先にするかを替えて、名前を多く書ける方にする
        let lead = |bias: f32| {
            let (mut boxes, mut far, mut ties) = (boxes.clone(), Vec::new(), Vec::new());
            for i in (0..names.len().min(led)).filter(|i| !near(*i)) {
                let text = bubble::clip(&names[i], 10);
                if let Some((b, end)) = led_spot(&at, names.len(), i, (&boxes, &ties), (area, fr.x1), (wide(&text), bias)) {
                    boxes.push(b);
                    ties.push(((at[i].0, at[i].1), end));
                    far.push((text, b, (at[i].0, at[i].1), end));
                }
            }
            far
        };
        let far = [0.5, 0.2, 0.].map(lead).into_iter().reduce(|a, b| if b.len() > a.len() { b } else { a }).unwrap_or_default();
        let missed = put.len() + far.len() < names.len();
        for (text, b, from, end) in far {
            self.line(vec![from, end], Tone::Axis, 1.);
            self.word(text, (b[0], b[3] - 2.), 200., At::Start, Tone::Value);
        }
        for x in put {
            self.word(x.text, (x.x, x.y), 200., At::Start, Tone::Value);
        }
        if missed {
            super::NARROW_NAME
        } else {
            ""
        }
    }

    /// 横の目盛りのうち、字が重ならない分（縦横とも数の図）。
    pub fn num_axis(&mut self, fr: &Frame, r: &Range) {
        let ticks: Vec<(f32, String)> = r.2.iter().map(|t| (panel::frac_of(*t, r.0, r.1), self.nf.nf(*t))).collect();
        let need = ticks.iter().map(|t| self.wide(&t.1, self.fs, false)).fold(0., f32::max) + 8.;
        let every = (need * (ticks.len().max(2) - 1) as f32 / fr.iw()).ceil().max(1.) as usize;
        // 端の数も、余白に入るなら線の真下に（内へ寄せると、目盛りの間がふぞろいに見える）
        self.x_ticks(fr, &ticks.into_iter().step_by(every).collect::<Vec<_>>(), true);
        self.line(vec![(fr.x0, fr.y1), (fr.x1, fr.y1)], Tone::Base, 1.);
    }

    /// 直線（描く範囲の中だけ）と、その式。
    fn trend_line(
        &mut self,
        l: &Line,
        (rx, ry): (&Range, &Range),
        (x, y): (&dyn Fn(f64) -> f32, &dyn Fn(f64) -> f32),
    ) -> Option<(At2, At2)> {
        // 線が縦の範囲を通らないときは描かない（傾き 0 の線が、範囲の端に出た）
        let (a, b) = (l.icpt + l.slope * rx.0, l.icpt + l.slope * rx.1);
        if a.max(b) < ry.0 || a.min(b) > ry.1 {
            return None;
        }
        let cut = |vx: f64| (l.icpt + l.slope * vx).clamp(ry.0, ry.1);
        let end = |vx: f64| {
            let vy = cut(vx);
            if l.slope == 0. {
                (x(vx), y(vy))
            } else {
                (x((vy - l.icpt) / l.slope), y(vy))
            }
        };
        let (a, b) = (end(rx.0), end(rx.1));
        dash_runs(&[a, b], 6., 4.).into_iter().for_each(|p| self.line(p, Tone::Raw(ALERT), 1.8));
        let sign = if l.icpt < 0. { "−" } else { "＋" };
        let tip = format!("y = {} x {sign} {}", fmt::num(l.slope), fmt::num(l.icpt.abs()));
        let band = vec![(a.0, a.1 - 3.), (b.0, b.1 - 3.), (b.0, b.1 + 3.), (a.0, a.1 + 3.)];
        self.out.zones.insert(0, Zone::new(Area::Poly(band), tip));
        Some((a, b))
    }

    /// 濃さの物差し: 値の名前・いちばん小さい数・淡い色から濃い色の帯・いちばん大きい数。
    fn ramp(&mut self, (lo, hi): (f64, f64), x0: f32) {
        let (a, b) = (self.nf.nf(lo), self.nf.nf(hi));
        // 狭い図は、帯を縮め、値の名を短くして、いちばん大きい数まで図の中に入れる
        let nums = self.wide(&a, self.fs, false) + self.wide(&b, self.fs, false) + 14.;
        let room = self.w - x0 - 10. - nums;
        let name = self.fit(&self.meas_name(), (self.w * 0.45).min(room - 48. - 14.).max(0.), self.fs, true);
        let named = if name.is_empty() { 0. } else { self.wide(&name, self.fs, true) + 14. };
        let step = ((room - named) / 24.).clamp(1.5, 5.);
        let mut x = x0;
        for (t, tone) in [(name, Tone::Ink), (a, Tone::Axis)].into_iter().filter(|t| !t.0.is_empty()) {
            let w = self.wide(&t, self.fs, tone == Tone::Ink) + 2.;
            self.word(t, (x, 13.), w, At::Start, tone);
            x += w + if tone == Tone::Ink { 12. } else { 5. };
        }
        for i in 0..24 {
            self.fill((x + i as f32 * step, 5., step, 9.), Tone::Raw(shade(f64::from(i) / 23.)), 1.);
        }
        let w = self.wide(&b, self.fs, false) + 2.;
        self.word(b, (x + step * 24. + 5., 13.), w, At::Start, Tone::Axis);
    }

    /// 上の段の列の名: 同じ名の続く列を束ねて、真ん中に 1 回。束の境目には線を引く。low … 下の段の名に要る高さ。
    fn col_bands(&mut self, fr: &Frame, cols: &[Vec<String>], cw: f32, low: f32) {
        let xd = s(&self.p["fmt"], "xdate").to_string();
        let y = fr.y0 - 7. - low - STAGGER;
        let mut at = 0;
        for same in cols.chunk_by(|a, b| a[..a.len() - 1] == b[..b.len() - 1]) {
            let (a, w) = (fr.x0 + cw * at as f32, cw * same.len() as f32);
            let up = &same[0][..same[0].len() - 1];
            let name = self.fit(&short_col(self.d, up, &xd, 0), w - 6., self.fs, true);
            self.word(name, (a + w / 2., y), w, At::Middle, Tone::Ink);
            self.line(vec![(a + 2., y + 4.), (a + w - 2., y + 4.)], Tone::Base, 1.);
            at += same.len();
        }
    }

    /// 列の名（図の上。入る所までで切る）。
    fn col_names(&mut self, fr: &Frame, names: &[String], cw: f32, how: Heads) {
        if let Heads::Stack(n, tail) = how {
            for (k, t) in names.iter().enumerate() {
                let xs = stacked(t, n, tail);
                let top = fr.y0 - 6. - STACK.0 * (xs.len() - 1) as f32;
                for (i, x) in xs.into_iter().enumerate() {
                    self.word(x, (fr.x0 + cw * (k as f32 + 0.5), top + STACK.0 * i as f32), cw + 4., At::Middle, Tone::Axis);
                }
            }
            return;
        }
        let Heads::Every(every) = how else {
            // 上の段の名は、升まで線を引く
            for (k, t) in names.iter().enumerate() {
                let (at, up) = (fr.x0 + cw * (k as f32 + 0.5), k % 2 == 0);
                if up {
                    self.line(vec![(at, fr.y0 - 17.), (at, fr.y0 - 2.)], Tone::Grid, 1.);
                }
                // 端の列の名は、図の外へ出ない所までずらす
                let t = self.fit(t, cw * 2. - 4., self.fs, false);
                let w = self.wide(&t, self.fs, false);
                self.word(t, (at.min(self.w - w / 2. - 2.), fr.y0 - if up { 21. } else { 7. }), cw * 2., At::Middle, Tone::Axis);
            }
            return;
        };
        if every == 1 {
            for (k, t) in names.iter().enumerate() {
                let t = self.fit(t, cw - 4., self.fs, false);
                self.word(t, (fr.x0 + cw * (k as f32 + 0.5), fr.y0 - 7.), cw, At::Middle, Tone::Axis);
            }
            return;
        }
        // 右の端の名は切らずに左へずらし、掛かる前の名を省く（「（空欄）」が「(…」になった）
        let mut end = self.w - 2.;
        for (k, t) in names.iter().enumerate().step_by(every).collect::<Vec<_>>().into_iter().rev() {
            let t = self.fit(t, cw * every as f32 - 4., self.fs, false);
            let (w, at) = (self.wide(&t, self.fs, false), fr.x0 + cw * k as f32);
            let last = k + every >= names.len();
            if at + w <= end || last {
                let at = at.min(end - w);
                self.word(t, (at, fr.y0 - 7.), w + 2., At::Start, Tone::Axis);
                end = at - 4.;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{drawn, words};
    use super::*;
    use serde_json::json;

    fn crossed(days: usize, agg: &str, cut: bool) -> Value {
        let day = |i: usize| format!("2026-{:02}-{:02}", 1 + i / 28, 1 + i % 28);
        let ds: Vec<String> = (0..days).map(day).collect();
        let cells: Vec<Value> = ds.iter().enumerate().map(|(i, k)| json!({"r": ["A"], "c": [k], "v": [100 + i]})).collect();
        json!({"dims": {"rows": [{"column": "客先", "part": ""}], "cols": [{"column": "発生日", "part": "date"}]},
            "measures": [{"agg": agg, "column": "重量"}], "orders": [["A"], ds], "cells": cells,
            "truncated": if cut { json!({"cols": 715}) } else { json!({"cols": false}) }})
    }

    /// 入らない日付の列は新しい方を残し、そう言う。答えに先頭の列しか来ていないときは、先頭から（新しい方と読めないように）。
    #[test]
    fn heat_keeps_the_newest_days() {
        let p = json!({"visual": "heat", "fmt": {}});
        let (new, note) = drawn(&p, &crossed(60, "sum", false), (400., 200.));
        assert_eq!(note, "列は新しい方の 25 / 60・升の数は、指すと出ます");
        assert!(new.zones.last().unwrap().text.starts_with("A / 2026-03-04"), "{}", new.zones.last().unwrap().text);
        let (old, note) = drawn(&p, &crossed(60, "sum", true), (400., 200.));
        assert_eq!(note, "列は先頭の 25 / 60・升の数は、指すと出ます");
        assert!(old.zones[0].text.starts_with("A / 2026-01-01"), "{}", old.zones[0].text);
    }

    /// 種類の列の名は、1 段に入らなければ間引かずに 2 段に互い違いに書く（日付の列は間引く）。
    #[test]
    fn heat_says_every_kind() {
        let ks = ["キズ", "ロール跡", "打痕", "汚れ", "異物", "ヘコミ", "（空欄）"];
        let cells: Vec<Value> = ks.iter().map(|k| json!({"r": ["A"], "c": [k], "v": [3]})).collect();
        let d = json!({"dims": {"rows": [{"column": "設備", "part": ""}], "cols": [{"column": "不良名", "part": ""}]},
            "measures": [{"agg": "count"}], "orders": [["A"], ks], "cells": cells});
        for (w, rows) in [(330., 2), (700., 1)] {
            let (p, _) = drawn(&json!({"visual": "heat", "fmt": {}}), &d, (w, 240.));
            let ws = words(&p);
            let mut ys: Vec<f32> = ks.iter().map(|k| ws.iter().find(|x| x.0 == *k).unwrap_or_else(|| panic!("{k} {w}")).2).collect();
            ys.sort_by(f32::total_cmp);
            ys.dedup();
            assert_eq!(ys.len(), rows, "{w}");
            let top = p.marks.iter().filter_map(|m| if let Mark::Box { y, key: Some(_), .. } = m { Some(*y) } else { None });
            assert!(top.fold(f32::MAX, f32::min) >= p.head, "{w}");
        }
    }

    /// 段が 2 つの列は、上の段の名を束ねて 1 回だけ書き、狭い升の下の段の名は 1 字ずつ縦に積む（どの列の名も出る）。
    #[test]
    fn heat_names_both_levels() {
        let (ks, eq) = (["キズ", "ロール跡", "打痕"], ["CR1", "CR2", "L-1"]);
        let cells: Vec<Value> = eq.iter().flat_map(|e| ks.iter().map(move |k| json!({"r": ["A"], "c": [e, k], "v": [3]}))).collect();
        let d = json!({"dims": {"rows": [{"column": "客先", "part": ""}], "cols": [{"column": "設備", "part": ""}, {"column": "不良名", "part": ""}]},
            "measures": [{"agg": "count"}], "orders": [["A"], eq, ks], "cells": cells});
        let (p, _) = drawn(&json!({"visual": "heat", "fmt": {}}), &d, (200., 260.));
        let ws = words(&p);
        let n = |t: &str| ws.iter().filter(|x| x.0 == t).count();
        assert_eq!((n("CR1"), n("CR2"), n("L-1"), n("打"), n("跡")), (1, 1, 1, 3, 3), "{ws:?}");
        assert!(ws.iter().filter(|x| x.0 == "跡").all(|x| x.2 < p.head));
        // 一覧の図では、2 桁の数が入る幅の升にして、列を減らす
        let wide = |v: i64| {
            let mut cells: Vec<Value> = (0..40).map(|i| json!({"r": ["A"], "c": [format!("{i:02}")], "v": [v]})).collect();
            cells.push(json!({"r": [], "c": [], "v": [88_888]}));
            let cols: Vec<String> = (0..40).map(|i| format!("{i:02}")).collect();
            let d = json!({"dims": {"rows": [{"column": "設備"}], "cols": [{"column": "番"}]}, "measures": [{"agg": "count"}], "orders": [["A"], cols], "cells": cells});
            words(&drawn(&json!({"visual": "heat", "list": true, "fmt": {}}), &d, (300., 200.)).0)
                .iter()
                .filter(|x| x.0 == v.to_string())
                .count()
        };
        assert!(wide(8) >= 18 && wide(88) > 10 && wide(88) < wide(8), "{} {}", wide(88), wide(8));
        assert_eq!(stacked("ロール跡の深さ", 5, false), ["ロ", "︱", "ル", "跡", "︙"]);
        // 入らない列を切るときは、上の段の途中で切らない
        let cols: Vec<Vec<String>> = eq.iter().flat_map(|e| ks.iter().map(move |k| vec![e.to_string(), k.to_string()])).collect();
        assert_eq!([(0, 7), (4, 9), (0, 2), (0, 9)].map(|x| whole_bands(&cols, x)), [(0, 6), (6, 9), (0, 2), (0, 9)]);
    }

    /// 足し上げない値（平均）は、いちばん小さい値から塗る。足し上げる値は 0 から。
    #[test]
    fn heat_of_averages_starts_at_the_smallest() {
        for (agg, low) in [("sum", "0"), ("avg", "100")] {
            let (p, _) = drawn(&json!({"visual": "heat", "fmt": {}}), &crossed(3, agg, false), (400., 200.));
            assert!(words(&p).iter().any(|x| x.0 == low && x.2 < 24.), "{agg} {:?}", words(&p));
        }
    }

    /// 空欄のまとまりは濃さの端に入れない（1 行だけ桁違いに大きいと、ほかの升の差が見えない）。空欄だけなら入れる。
    #[test]
    fn blanks_do_not_set_the_shade() {
        let ans = |rows: &[(&str, i64)]| {
            let cells: Vec<Value> = rows.iter().map(|x| json!({"r": [x.0], "c": [], "v": [x.1]})).collect();
            json!({"dims": {"rows": [{"column": "客先", "part": ""}], "cols": []}, "measures": [{"agg": "count"}],
                "orders": [rows.iter().map(|x| x.0).collect::<Vec<_>>()], "cells": cells})
        };
        let show = |d: &Value| drawn(&json!({"visual": "heat", "fmt": {}}), d, (400., 200.));
        let d = ans(&[("A", 1), ("B", 2), ("", 20)]);
        let (p, note) = show(&d);
        assert!(words(&p).iter().any(|x| x.0 == "2" && x.2 < 24.) && note == BLANK_OUT, "{note} {:?}", words(&p));
        assert_eq!((show(&d).0.reach, show(&ans(&[("", 20)])).0.reach), (vec![1., 2.], vec![20., 20.]));
        assert_eq!(show(&ans(&[("", 20)])).1, "");
    }

    /// 数の入る升と入らない升が混じるときは、入らない分のありかを言う。
    #[test]
    fn heat_says_when_a_number_is_missing() {
        let mut d = crossed(20, "count", false);
        // 半分より多い升の数が入るとき
        for i in 0..12 {
            d["cells"][i]["v"] = json!([7]);
        }
        let show = |w: f32| drawn(&json!({"visual": "heat", "fmt": {}}), &d, (w, 200.)).1;
        assert_eq!((show(400.).as_str(), show(900.).as_str()), (super::super::NARROW_CELL, ""));
    }

    fn pairs(xs: &[(f64, f64)]) -> Value {
        let name = |i: usize| format!("設備{i}");
        let cells: Vec<Value> = xs.iter().enumerate().map(|(i, v)| json!({"r": [name(i)], "c": [], "v": [v.0, v.1]})).collect();
        json!({"dims": {"rows": [{"column": "設備", "part": ""}], "cols": []}, "orders": [(0..xs.len()).map(name).collect::<Vec<_>>()],
            "measures": [{"agg": "avg", "column": "重量"}, {"agg": "avg", "column": "板幅"}], "cells": cells})
    }

    /// 散布図の相関と直線。相関の言い方は絶対値 0.7・0.4・0.2 で替わる。
    #[test]
    fn scatter_says_how_strong() {
        let l = line_of(&[(vec![], 0., 1.), (vec![], 1., 3.), (vec![], 2., 5.)]).unwrap();
        assert_eq!((l.slope, l.icpt, l.r), (2., 1., Some(1.)));
        let said = [0.7, -0.69, 0.4, -0.2, 0.19].map(strength);
        assert_eq!(said, ["強い正の相関", "中くらいの負の相関", "中くらいの正の相関", "弱い負の相関", "ほとんど無い相関"]);
        let (_, note) =
            drawn(&json!({"visual": "scatter", "fmt": {"labels": "none"}}), &pairs(&[(0., 1.), (1., 3.), (2., 5.)]), (400., 200.));
        assert_eq!(note, "相関係数 1（強い正の相関）・3 点・破線は最小二乗の直線");
        // 2 点だけ・縦がどれも同じなら、相関は言わない
        for (xs, said) in [(vec![(0., 1.), (1., 3.)], "2 点"), (vec![(0., 1.), (1., 1.), (2., 1.)], "3 点・破線は最小二乗の直線")]
        {
            assert_eq!(drawn(&json!({"visual": "scatter", "fmt": {"labels": "none"}}), &pairs(&xs), (400., 200.)).1, said);
        }
        // 並べた図は、相関係数を図の中に書く
        let one = json!({"visual": "scatter", "fmt": {}, "_many": true});
        let (p, _) = drawn(&one, &pairs(&[(0., 1.), (1., 3.), (2., 5.)]), (400., 200.));
        assert!(words(&p).iter().any(|x| x.0 == "r = 1"));
        let (p, _) = drawn(&json!({"visual": "scatter", "fmt": {}}), &pairs(&[(0., 1.)]), (400., 200.));
        assert_eq!(p.empty, "両方の値がある点が 2 つ未満です。");
    }

    /// 点の名前は基準線とその名前にも重ねず、書けない名前があればそう言う。
    #[test]
    fn names_stay_off_the_target_line() {
        let d = pairs(&[(0., 1.), (1., 2.1), (2., 1.9), (3., 3.)]);
        let show = |fm: Value| drawn(&json!({"visual": "scatter", "fmt": fm}), &d, (300., 200.));
        let (p, note) = show(json!({"labels": "top", "refs": [{"value": 2.2, "label": "目標"}]}));
        let line = p.refs[0].at;
        let names: Vec<_> = words(&p).into_iter().filter(|x| x.0.starts_with("設備")).collect();
        assert!(!names.is_empty() && names.iter().all(|x| line < x.2 - 11. || line > x.2), "{line} {names:?}");
        assert_eq!(note.contains(super::super::NARROW_NAME), names.len() < 4, "{note}");
    }

    /// 基準線の名前は、点の無い端に置く。
    #[test]
    fn the_target_name_steps_aside_for_a_dot() {
        let at = |ys: [f64; 3]| {
            let d = pairs(&[(0., ys[0]), (1., ys[1]), (2., ys[2])]);
            let (p, _) = drawn(&json!({"visual": "scatter", "fmt": {"refs": [{"value": 2, "label": "上限"}]}}), &d, (400., 300.));
            let r = &p.refs[0];
            (r.tx > 200., r.ty < r.at)
        };
        assert_eq!((at([1., 3., 1.]), at([1., 3., 2.05])), ((true, true), (true, false)));
    }

    /// 縦の範囲を通らない直線は描かない（傾き 0 の線が、範囲の端に出た）。
    #[test]
    fn a_line_outside_the_range_is_left_out() {
        let line = |fm: Value, ys: [f64; 3]| {
            let d = pairs(&[(0., ys[0]), (1., ys[1]), (2., ys[2])]);
            drawn(&json!({"visual": "scatter", "fmt": fm}), &d, (400., 300.)).0.zones.iter().any(|z| z.text.starts_with("y ="))
        };
        assert!(line(json!({}), [5., 5., 5.]) && !line(json!({"ymin": 10, "ymax": 20}), [5., 5., 5.]));
        assert!(line(json!({}), [1., 2., 3.]) && !line(json!({"ymin": 10, "ymax": 20}), [1., 2., 3.]));
    }

    /// 点の名前は、自分の点がいちばん近い所にだけ置く（別の点の真上に来た名前が、その点の名前に読めた）。
    #[test]
    fn a_name_stays_by_its_own_dot() {
        // 右上は空いているが、隣の点の方が近く読めるので、左上に置く
        let named = |round: bool| {
            free_names(&[(50., 50., 2.), (60., 30., 2.)], &["A1".into(), "B1".into()], 8, [0., 200., 0., 200.], &|_| 14., round)
        };
        assert!(named(false)[0].x > 50. && named(true)[0].x < 50.);
        let d = pairs(&[(0., 1.), (1., 1.4), (1.2, 1.5), (1.4, 1.9), (3., 3.)]);
        let p = drawn(&json!({"visual": "scatter", "fmt": {"labels": "top"}}), &d, (300., 200.)).0;
        let dots: Vec<(String, f32, f32)> = p
            .zones
            .iter()
            .filter_map(|z| if let Area::Dot(x, y, _) = z.area { Some((z.text.split(':').next()?.to_string(), x, y)) } else { None })
            .collect();
        let names: Vec<_> = words(&p).into_iter().filter(|x| x.0.starts_with("設備")).collect();
        assert!(!names.is_empty() && dots.len() == 5);
        for (t, x, y) in names {
            let w = 11. * 3.;
            let far = |q: &&(String, f32, f32)| ((x - q.1).max(q.1 - x - w).max(0.)).hypot((y - 11. - q.2).max(q.2 - y).max(0.));
            let near = dots.iter().min_by(|a, b| far(a).total_cmp(&far(b))).unwrap();
            assert_eq!(near.0, t);
        }
    }

    /// 縦の値がどれも同じなら（平均の丸めで少しだけ残っても）、直線は左の端から右の端まで水平に引く。
    #[test]
    fn a_flat_line_reaches_both_ends() {
        let d = pairs(&[(0., 0.1), (1., 0.1), (3., 0.1)]);
        let p = drawn(&json!({"visual": "scatter", "fmt": {}}), &d, (400., 300.)).0;
        let line = p.zones.iter().find(|z| z.text.starts_with("y =")).expect("直線");
        let Area::Poly(q) = &line.area else { panic!("直線の帯") };
        assert!(q[1].0 - q[0].0 > 200. && (q[0].1 - q[1].1).abs() < 0.01, "{q:?}");
    }

    /// 横の値がどれも同じなら（平均の丸めで少しだけ残っても）、直線も相関も出さない。
    #[test]
    fn no_line_through_one_place() {
        let d = pairs(&[(0.1, 1.), (0.1, 2.), (0.1, 4.)]);
        let (p, note) = drawn(&json!({"visual": "scatter", "list": true, "fmt": {}}), &d, (1000., 400.));
        assert_eq!(words(&p).iter().filter(|x| x.0 == "—").count(), 4);
        assert!(!note.contains("直線") && !note.contains("相関"), "{note}");
    }

    /// 縦に積む列の名は、どれも別の名に読める方の端を残す。どちらでも同じ名になるなら、間引いて全部の字を書く。
    #[test]
    fn stacked_names_can_be_told_apart() {
        let v = |xs: &[&str]| xs.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert_eq!(told_apart(&v(&["ロール跡深さ", "異物の付着"]), 4), Some(false));
        assert_eq!(told_apart(&v(&["W0001-A", "W0001-B"]), 4), Some(true));
        assert_eq!(stacked("W0001-B", 4, true), ["︙", "1", "︱", "B"]);
        assert_eq!(told_apart(&v(&["W0001-A-9", "W0002-A-9"]), 4), None);
        assert_eq!((told_apart(&v(&["B12", "B13"]), 2), told_apart(&v(&["B1", "B2"]), 2)), (None, Some(false)));
    }

    /// 狭い図でも、濃さの物差しは、いちばん大きい数まで図の中に入れる。
    #[test]
    fn the_ramp_stays_inside() {
        let cells = [json!({"r": ["9/1"], "c": ["1直"], "v": [12]}), json!({"r": ["9/2"], "c": ["1直"], "v": [123456]})];
        let d = json!({"dims": {"rows": [{"column": "日", "part": ""}], "cols": [{"column": "直"}]},
            "measures": [{"agg": "sum", "column": "とても長い名前の値"}], "orders": [["9/1", "9/2"], ["1直"]], "cells": cells});
        for w in [190., 226., 400.] {
            let p = drawn(&json!({"visual": "heat", "fmt": {}}), &d, (w, 160.)).0;
            let hi = words(&p)
                .into_iter()
                .find(|x| x.0 == "12.3万" && x.2 < 20.)
                .unwrap_or_else(|| panic!("{w} に上の端の数が無い {:?}", words(&p)));
            assert!(hi.1 + 40. <= w, "{w} {hi:?}");
        }
    }

    /// 半分より多い升に数が入らないときは、落とさない方の断りを言う。
    #[test]
    fn mostly_missing_numbers_are_said() {
        let show = |v: i64| {
            let ks: Vec<String> = (0..12).map(|i| format!("K{i}")).collect();
            let cells: Vec<Value> =
                ks.iter().enumerate().map(|(i, k)| json!({"r": ["9/1"], "c": [k], "v": [if i < 9 { v } else { 1 }]})).collect();
            let d = json!({"dims": {"rows": [{"column": "日", "part": ""}], "cols": [{"column": "区分"}]}, "measures": [{"agg": "count"}],
                "orders": [["9/1"], ks], "cells": cells});
            drawn(&json!({"visual": "heat", "fmt": {}}), &d, (330., 160.)).1
        };
        assert!(show(1234567).contains(super::super::FEW_CELLS) && super::super::warns(super::super::FEW_CELLS));
        assert!(!show(1).contains("指すと"), "{}", show(1));
        let wide = |t: &str, fs: f32, _: bool| t.chars().count() as f32 * fs * 0.6;
        let long = format!("新しい方の 80 / 715 日を描いています（広げると出ます）・{BLANK_OUT}・{}", super::super::FEW_CELLS);
        assert_eq!(super::super::fit_note(long, 190., &wide), "新しい方の 80 / 715 日・数は指すと出ます");
    }

    /// パネルのヒートマップの行は、数の入る高さより低くしない。入らない数があれば、どの升にも無いときも言う。
    #[test]
    fn heat_rows_keep_their_numbers() {
        let days: Vec<String> = (1..=14).map(|i| format!("2026-01-{i:02}")).collect();
        let cells: Vec<Value> = days.iter().map(|r| json!({"r": [r], "c": ["1直"], "v": [3]})).collect();
        let d = json!({"dims": {"rows": [{"column": "作業日", "part": "date"}], "cols": [{"column": "直"}]},
            "measures": [{"agg": "count"}], "orders": [days, ["1直"]], "cells": cells});
        for h in [80., 110., 130., 200.] {
            let (p, _) = drawn(&json!({"visual": "heat", "fmt": {}}), &d, (300., h));
            let ws = words(&p);
            let days = ws.iter().filter(|x| x.0.starts_with("1/")).count();
            assert!(days >= 2 && ws.iter().filter(|x| x.0 == "3" && x.2 > 20.).count() == days, "{h} {ws:?}");
        }
        let mut few = crossed(20, "count", false);
        few["cells"].as_array_mut().unwrap().iter_mut().for_each(|x| x["v"] = json!([123_456]));
        assert!(drawn(&json!({"visual": "heat", "fmt": {}}), &few, (400., 200.)).1.contains(super::super::FEW_CELLS));
    }

    /// 点の名前は軸の数字と横軸の線に掛からない所だけに置く（端の点は、左上にも置く）。
    #[test]
    fn names_stay_off_the_axes() {
        let d = pairs(&[(0., 0.), (0.1, 0.05), (0.2, 0.3), (3., 3.), (2.9, 0.)]);
        let (p, _) = drawn(&json!({"visual": "scatter", "fmt": {"labels": "top"}}), &d, (260., 180.));
        let names: Vec<_> = words(&p).into_iter().filter(|x| x.0.starts_with("設備")).collect();
        let left = words(&p).iter().filter(|x| x.0 == "0").map(|x| x.1).fold(0., f32::max);
        assert!(names.len() >= 2, "{names:?}");
        // 直線の上に名前を載せない
        let runs = p.marks.iter().filter_map(|m| if let Mark::Line { pts, tone: Tone::Raw(ALERT), .. } = m { Some(pts) } else { None });
        for q in runs.flatten() {
            assert!(!names.iter().any(|x| (x.1..x.1 + 20.).contains(&q.0) && (x.2 - 9.0..x.2).contains(&q.1)), "{q:?} {names:?}");
        }
        assert!(names.iter().all(|x| x.1 > left && x.2 <= 144. && x.1 + 34. <= 260.), "{left} {names:?}");
    }
}

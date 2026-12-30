//! 縦棒（column）の見せる値（段 G2c-4b-2）。今の画面の lotlist-pivot-charts.js の barChart（dir が column の形）と同じ決まりで、
//! 行の葉ごとに、列の葉（無ければ 1 つの値）の棒を横に並べる。時系列を選んでも行の 1 段目が時の段でないときの形でもある
//! （今の画面と同じ）。描く物の形は時の縦棒（trend::Trend）と同じで、描く側（view::panel の trend）も同じ。

use super::panel::{
    arr, axis_fs, bar_scale, cell, frac_of, is_pct, js_len, label, label_fmt, label_mode, num_of, panel_fmt, ref_lines, s, tight_range,
};
use super::screen::Measure;
use super::trend::{self, cat_axis, fr_of, head_fmt, in_fit, DotForm, Key, Leg, LegMark, Shape, Text, Trend, TrendLayout, LEGEND_H};
use super::{fmt, series};
use serde_json::Value;

/// 描く行の上限（上位を決めていない時系列の代わりの縦棒。今の画面の slice(0, 80)）。
pub(super) const MAX_ROWS: usize = 80;

/// 時系列を選んだのに縦棒で描くわけ。
const NOT_TIME: &str = "行の 1 段目が日付でないので縦棒";

/// 上の段の名前の帯の高さ。
const BAND_H: f32 = 18.;

/// 1 系列（列の葉か値）: 名前・色・明細の鍵の列。
pub(super) struct Bar {
    pub name: String,
    pub color: u32,
    pub c: Vec<String>,
}

/// 棒の図の系列（今の画面の barChart の series。横棒と共通）: 列の段があれば列の葉ごと・無ければグラフにする値（j 番目）1 つ。
pub(super) fn bars_of(panel: &Value, d: &Value, j: usize) -> Vec<Bar> {
    let ms = arr(&d["measures"]);
    let sfm = series::ser_fmt(&panel["fmt"], ms);
    let cols = series::col_leaves(d);
    if cols.is_empty() {
        let name = series::name(ms, ms.get(j).unwrap_or(&Value::Null));
        let base = trend::ser_colors(panel, d);
        return vec![Bar { color: series::color_of(&sfm, &name).unwrap_or(base[j % base.len()]), name, c: Vec::new() }];
    }
    let nr = arr(&d["dims"]["rows"]).len();
    let names: Vec<String> = cols.iter().map(|p| series::leaf_name(d, p, nr)).collect();
    let colors = trend::col_colors(panel, d, &names, 0);
    cols.iter()
        .zip(names)
        .zip(colors)
        .map(|((p, name), c)| Bar { color: series::color_of(&sfm, &name).unwrap_or(c), name, c: p.clone() })
        .collect()
}

/// 行ごと・系列ごとの値（答えに無ければ None）。
pub(super) fn values_of(d: &Value, rows: &[Vec<String>], list: &[Bar], j: usize) -> Vec<Vec<Option<f64>>> {
    fn strs(p: &[String]) -> Vec<&str> {
        p.iter().map(String::as_str).collect()
    }
    let cs: Vec<_> = list.iter().map(|b| strs(&b.c)).collect();
    rows.iter()
        .map(|p| {
            let r = strs(p);
            cs.iter().map(|c| cell(d, &r, c).and_then(|v| num_of(v.get(j)))).collect()
        })
        .collect()
}

/// 1 つの項目に入りきらない数の系列は、多い順に FEW_BARS 個だけ描く（並びはそのまま・色は描く分だけで付け直す。棒が軸の外へはみ出し、色も見分けられなかった）。
/// 多い順は、描く行でなく全部の行で決める（窓の幅で描く行が変わっても、同じ列が同じ色で出る）。most … 一覧の集計表で描く上限。
/// → 描く系列と、減らした知らせ。
fn fit_bars(panel: &Value, d: &Value, (list, j, most): (Vec<Bar>, usize, usize), gw: f32) -> (Vec<Bar>, String) {
    let room = ((gw * BAR_PART / 2.).floor() as usize).max(1);
    // 一覧の集計表は、入っても色の見分けられる数まで（同じ色が繰り返した）
    let room = if super::slice::truthy(&panel["list"]) { room.min(most) } else { room };
    let all = list.len();
    if all <= room {
        return (list, String::new());
    }
    let keep = room.min(FEW_BARS);
    let mut sums = vec![0f64; all];
    values_of(d, &series::row_leaves(d), &list, j)
        .iter()
        .for_each(|r| r.iter().zip(&mut sums).for_each(|(v, s)| *s += v.unwrap_or(0.).abs()));
    let mut order: Vec<usize> = (0..all).collect();
    order.sort_by(|a, b| sums[*b].total_cmp(&sums[*a]));
    order.truncate(keep);
    let mut out: Vec<Bar> = list.into_iter().enumerate().filter(|(i, _)| order.contains(i)).map(|x| x.1).collect();
    let names: Vec<String> = out.iter().map(|b| b.name.clone()).collect();
    let (sfm, colors) = (series::ser_fmt(&panel["fmt"], arr(&d["measures"])), trend::col_colors(panel, d, &names, 0));
    out.iter_mut().zip(colors).for_each(|(b, c)| b.color = series::color_of(&sfm, &b.name).unwrap_or(c));
    (out, format!("列は多い順に {keep} / {all} を描いています"))
}
const FEW_BARS: usize = 8;
/// 項目の幅のうち、棒に使える割合
const BAR_PART: f32 = 0.9;

/// 目盛りの範囲を決める行: 並びのまま切った図は、描かなかった行も入れる（ANF の 1 だけが並ぶと、どれも端まで伸びて多く見えた）。
pub(super) fn span_rows(panel: &Value, d: &Value, rows: &[Vec<String>]) -> Vec<Vec<String>> {
    let plain = s(panel, "sort").is_empty() && panel["top"].as_u64().unwrap_or(0) == 0;
    // 一覧の集計表は種類が何百にもなり、図は 1 つだけなので、描いた行に合わせる（描かない行の大きい値で、棒が低くなった）
    if plain && !super::slice::truthy(&panel["list"]) {
        series::row_leaves(d)
    } else {
        rows.to_vec()
    }
}

/// 戻りの 2 つ目は下の知らせ。
pub fn column(panel: &Value, d: &Value, w: f32, h: f32, measure: Measure) -> (Trend, String) {
    let fm = &panel["fmt"];
    let ms = arr(&d["measures"]);
    // ロリポップは、棒の代わりに線と点で描く縦棒（軸・札・凡例の決まりは同じ）
    let lolli = s(panel, "visual") == "lollipop";
    let own = lolli || s(panel, "visual") == "column";
    let cols = series::col_leaves(d);
    // 入る数だけ描く（1 本 26px まで）。時系列の代わりのときは 80 本までで、縦棒で描くわけも言う
    let fit = if own { (((w - 54.) / 26.).floor() as usize).max(2) } else { MAX_ROWS };
    // 列の段があるときは、行を減らしてでも 1 つの項目に FEW_BARS 本まで並べる（行を全部描くと、列が 1 種類しか描けない）
    let fit = fit.min((((w - 54.) * BAR_PART / 2. / cols.len().clamp(1, FEW_BARS) as f32).floor() as usize).max(2));
    let (mut rows, mut cut) = series::fit_rows(panel, d, fit);
    if super::slice::truthy(&panel["list"]) {
        // 一覧の集計表は、上の段（設備など）の切れ目で切る（端の組が 1 本だけになり、名も出なかった）。減りすぎるときは切らない
        let k = whole_groups(&rows, &series::row_leaves(d));
        if k < rows.len() {
            (rows, cut) = series::fit_rows(panel, d, k);
        }
    }
    let note = [if own { "" } else { NOT_TIME }, &cut].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join("・");
    let rows = &rows[..rows.len().min(MAX_ROWS)];
    let j = (panel["body"]["chartAt"].as_u64().unwrap_or(0) as usize).min(ms.len().saturating_sub(1));
    let in_list = super::slice::truthy(&panel["list"]);
    let many = s(fm, "legend") != "none" && (!cols.is_empty() || ms.len() > 1);
    let want_legend = many
        && h >= match () {
            _ if own && cols.is_empty() => 150.,
            // 一覧の集計表は、低い図でも 1 段は残す（何の色か分からなくなる）
            _ if in_list => 96.,
            _ => 120.,
        };
    let (top_lbl, inside) = label_mode(panel);
    let (fs, n) = (axis_fs(panel), rows.len());
    let days = series::up_bands(d, rows);
    let tops = if in_list && days.is_empty() { series::top_bands(d, rows) } else { Vec::new() };
    let split = !tops.is_empty();
    let bands = if split { tops } else { days };
    let pl = if ms.get(j).is_some_and(is_pct) { trend::PCT_PL } else { 44. };
    let (pl, pr, pt) = (pl, 10., if top_lbl { 22. } else { 12. } + if bands.is_empty() { 0. } else { BAND_H });
    let iw = w - pl - pr;
    let xd = s(fm, "xdate");
    let bare = |p: &Vec<String>| series::day_name(d, p, xd).filter(|_| !bands.is_empty());
    let below = |p: &Vec<String>| p[1..].iter().enumerate().map(|(i, k)| label(d, 1 + i, k)).collect::<Vec<_>>().join(" / ");
    let name_of = |p: &Vec<String>| if split { below(p) } else { bare(p).unwrap_or_else(|| series::cat_name(d, p, xd)) };
    let names: Vec<String> = rows.iter().map(name_of).collect();
    let gw = iw / n.max(1) as f32;
    // 一覧の集計表は、1 段に入らない凡例を 2 段（高い図は 3 段）まで折る（色の名を隠さない）
    let most = match h {
        h if h >= 260. => 3,
        h if h >= 150. => 2,
        _ => 1,
    };
    let mut keep = FEW_BARS;
    let (list, few, legend) = loop {
        let (list, few) = fit_bars(panel, d, (bars_of(panel, d, j), j, keep), gw);
        let legend: Vec<Leg> = if want_legend {
            list.iter().map(|b| Leg { name: b.name.clone(), color: b.color, mark: LegMark::Bar, form: DotForm::Round }).collect()
        } else {
            Vec::new()
        };
        if !in_list {
            break (list, few, vec![legend]);
        }
        // 名が凡例に入りきらないなら、入る数まで系列を減らす（「ほか 4」の棒の色が何か、分からなかった）
        let legend = trend::wrap_legend(legend, w, most, measure);
        if keep <= 2 || cols.is_empty() || !legend.iter().flatten().any(|l| l.mark == LegMark::More) {
            break (list, few, legend);
        }
        keep = keep.min(list.len()) - 1;
    };
    let mut rows_of = legend.into_iter();
    let (legend, legend_more) = (rows_of.next().unwrap_or_default(), rows_of.collect::<Vec<_>>());
    let legs = usize::from(!legend.is_empty()) + legend_more.len();
    let h = (h - LEGEND_H * legs as f32).max(60.);
    // 上の段の帯があれば日付は帯ごとに数え始め、もう少し立てれば全部入るなら 60° に
    let starts: Vec<usize> = bands.iter().map(|b| b.0).collect();
    let axis = |rot: u16| cat_axis(&names, pl, iw, h, fs, rot, &starts, measure);
    // ロリポップは、縦の棒の図（積み上げ・滝）と同じく、横の字が切れない左の端を探す
    let (pl, mut ca) = if lolli && bands.is_empty() {
        trend::roomy_axis(&names, (pl, w - pr), (h, fs), trend::x_rot(fm), &starts, measure)
    } else {
        (pl, axis(trend::x_rot(fm)))
    };
    let iw = w - pl - pr;
    let gw = iw / n.max(1) as f32;
    if !bands.is_empty() && ca.every > 1 && trend::x_rot(fm) == 0 {
        ca = Some(axis(60)).filter(|c| c.every == 1).unwrap_or(ca);
    }
    // 目盛りの字が切れるなら、いちばん下の段は書かず、まとまりの名前を真ん中に 1 回ずつ（同じ字が切れて並ぶと、どれか分からない）
    let mids = if split && ca.ticks.iter().any(|t| t.ends_with('…')) { series::mid_bands(d, rows) } else { Vec::new() };
    let coarse = !mids.is_empty();
    if coarse {
        let mut ticks = vec![String::new(); n];
        for (a, b, name) in &mids {
            let t = trend::fit_w(name, gw * (b - a + 1) as f32 - 6., fs, false, measure);
            ticks[(a + b) / 2] = if t == *name || t.chars().count() > 2 { t } else { String::new() };
        }
        ca = trend::CatAxis { extra: 0., rot: 0, every: 1, ticks };
    }
    let low = arr(&d["dims"]["rows"]).last().filter(|_| coarse).map(super::compose::dim_label);
    // 凡例も置けない低い図は、色の名も
    let hints: Vec<String> = low.into_iter().chain((in_list && many && !want_legend).then(|| "色の名".to_string())).collect();
    let low = if hints.is_empty() { String::new() } else { format!("{}は棒を指すと出ます", hints.join("と")) };
    let pb = 30. + ca.extra;
    let ih = h - pt - pb;
    let sfm = series::ser_fmt(fm, ms);
    let note = [note.as_str(), &few, &low].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join("・");
    let k = list.len();
    let bw = (gw * 0.8 / k as f32).clamp(2., 36.);
    let layout = TrendLayout { pl, pr, pt, pb, iw, ih, bw, cut: 0. };
    let t = Trend { rot: ca.rot, legend_below: s(fm, "legend") == "bottom", column: true, ..Trend::blank(n, layout, fs, fm, h) };
    if n == 0 || ms.is_empty() {
        return (t, note);
    }
    let vals: Vec<Vec<f64>> = values_of(d, rows, &list, j).into_iter().map(|r| r.into_iter().map(|v| v.unwrap_or(0.)).collect()).collect();
    let span: Vec<f64> = values_of(d, &span_rows(panel, d, rows), &list, j).into_iter().flatten().flatten().collect();
    let (lo, mut max, zero) = bar_scale(fm, span.iter().copied());
    if lolli && lo >= 0. {
        // ロリポップの上の端は、積み上げ・滝グラフと同じ決まり（形を替えても目盛りが変わらない）
        max = tight_range(fm, span.iter().copied().fold(0., f64::max), span.iter().all(|v| v.fract() == 0.)).1;
    }
    let row_c = if k == 1 { series::row_colors(panel, d) } else { None };
    let lf = label_fmt(fm, &ms[j]);
    let nf = fmt::Fm { suffix: lf.suffix.clone(), ..panel_fmt(fm) };
    let base = pt + ih;
    let z0 = base - ih * zero;
    let (mut shapes, mut insides, mut cands) = (Vec::new(), Vec::new(), Vec::new());
    // 点に掛からないように、札をその分だけ離す
    let off = if lolli { (bw / 3.).clamp(3., 7.) + 1. } else { 0. };
    for (i, p) in rows.iter().enumerate() {
        let name = series::leaf_name(d, p, 0);
        for (q, b) in list.iter().enumerate() {
            let v = vals[i][q];
            // 小さい値の棒も見えるように、少なくとも 2px（軸の線に隠れて、札だけが浮いて見えた）
            // 負の値は 0 の線から下へ
            let (at, neg) = (frac_of(v, lo, max), v < 0.);
            let len = Some(ih * (at - zero).abs()).filter(|x| *x > 0.).map_or(0., |x| x.max(2.));
            let end = if neg { z0 + len } else { z0 - len };
            let x = pl + gw * i as f32 + (gw - bw * k as f32) / 2. + bw * q as f32;
            let color = series::color_of(&sfm, &name)
                .or_else(|| row_c.as_ref().and_then(|c| c.iter().find(|(m, _)| *m == name)).map(|c| c.1))
                .unwrap_or(b.color);
            let who = if k > 1 { format!("{name} / {}", b.name) } else { name.clone() };
            let key = Some(Key { r: p.clone(), c: b.c.clone(), m: j });
            let title = format!("{who}: {}", fmt::num(v));
            let mid = x + bw / 2.;
            if lolli {
                let r = (bw / 3.).clamp(3., 7.);
                shapes.push(Shape::Line { pts: vec![(mid, z0), (mid, end)], color, width: 2., dash: false, halo: false, styled: false });
                shapes.push(Shape::Dot { x: mid, y: end, r, color, form: DotForm::Full, key, title });
            } else {
                shapes.push(Shape::Rect { x, y: end.min(z0), w: bw, h: len, color, op: 1., key, title, styled: true });
            }
            let txt = lf.tag(v);
            // 棒の中に入る棒は中だけ・入らない棒は上（同じ数を 2 つ書かない）
            if inside && !lolli && v != 0. && len >= 16. && in_fit(&txt, bw) {
                insides.push(Text {
                    text: txt,
                    x: mid,
                    y: end + if neg { -5. } else { 13. },
                    color: Some(color),
                    inside: true,
                    plate: false,
                });
                continue;
            }
            let want = match s(&sfm["series"][b.name.as_str()], "label") {
                "off" | "below" => false,
                "top" => true,
                _ => top_lbl,
            };
            if want && v != 0. {
                cands.push((
                    shapes.len() - 1,
                    v,
                    Text { text: txt, x: mid, y: end + if neg { 13. + off } else { -4. - off }, color: None, inside: false, plate: false },
                ));
            }
        }
    }
    // 基準線: 描く所の外の線は描かない・名前は線の右の端の上（今の画面の refLines）
    let mut refs: Vec<_> = ref_lines(fm, |v| base - ih * frac_of(v, lo, max));
    refs.iter_mut().for_each(|r| (r.segs, r.tx, r.ty) = (vec![(pl, w - pr)], w - pr - 2., r.at - 4.));
    // 上の段（設備など）の境の点線と名前（月で区切った日の図と同じ見た目。帯に 1 字も入らなければ名前は出さない）
    let seps: Vec<f32> = bands.iter().skip(1).map(|b| pl + gw * b.0 as f32).collect();
    let asked = cands.len();
    let labels = pick_labels(cands, &shapes, &seps);
    // ロリポップで隣の点と重なって書けない数があれば、そう言う（点は棒より細く、抜けた所が数の無い点に見える）
    let note = match note.as_str() {
        _ if !lolli || labels.len() == asked => note,
        "" => super::plot::NARROW_DOT.to_string(),
        x => format!("{x}・{}", super::plot::NARROW_DOT),
    };
    let months = bands
        .iter()
        .filter_map(|(a, b, name)| {
            let (x0, x1) = (pl + gw * *a as f32, pl + gw * (b + 1) as f32);
            let t = trend::fit_w(name, x1 - x0 - 4., 11.5, true, measure);
            (t == *name || t.chars().count() > 2).then_some(((x0 + x1) / 2., t))
        })
        .collect();
    let whole = trend::whole_top(span.iter().copied(), max, lo);
    let ticks = if lolli { super::plot::Draw::steps(ih, (lo, max), whole) } else { fr_of(ih, whole) }
        .iter()
        .map(|f| (*f, head_fmt(&nf, lo, max, *f)))
        .collect();
    (
        Trend {
            empty: false,
            zero: z0,
            ticks,
            lo,
            max,
            xticks: ca.ticks,
            shapes,
            insides,
            labels,
            refs,
            legend,
            legend_more,
            seps,
            months,
            name_y: pt - if top_lbl { 20. } else { 8. },
            ..t
        },
        note,
    )
}

/// 描く行のうち、端の組（1 段目が同じ行）が途中で切れていれば、その組を除いた行の数（描く行の 3 分の 2 を下回るなら、そのまま）。
fn whole_groups(rows: &[Vec<String>], all: &[Vec<String>]) -> usize {
    let n = rows.len();
    let Some(last) = rows.last().filter(|r| r.len() > 1) else { return n };
    let count = |v: &[Vec<String>]| v.iter().filter(|r| r[0] == last[0]).count();
    let part = count(rows);
    if part < count(all) && (n - part) * 3 >= n * 2 {
        n - part
    } else {
        n
    }
}

/// 棒の上の値の札を選ぶ（今の画面の barLabels）。大きい値から順に置き、先に置いた札・隣の棒・設備の境の線に掛かる札は書かない。境の線に近い札は 3px まで離し、
/// 札の間は 4px 空ける（2 と 2 が 22 に読めない）
/// （何本おきかで間引くと、いちばん高い棒に値が無いことがある・札が隣の高い棒を欠く）。1 つも置けなければ最大の棒に書く。
/// cands … 棒の番号・値・札。戻りは棒の並び。
fn pick_labels(mut cands: Vec<(usize, f64, Text)>, bars: &[Shape], seps: &[f32]) -> Vec<Text> {
    let mut order: Vec<usize> = (0..cands.len()).collect();
    order.sort_by(|&a, &b| cands[b].1.abs().total_cmp(&cands[a].1.abs()).then(a.cmp(&b)));
    let mut placed: Vec<(f32, f32, f32, f32)> = Vec::new();
    let mut keep = vec![false; cands.len()];
    for &i in &order {
        let (id, _, t) = &mut cands[i];
        let (half, mid) = (js_len(&t.text) as f32 * 3.2, t.x);
        if let Some(sep) = seps.iter().find(|x| (**x - mid).abs() < half + 2.) {
            t.x = if mid < *sep { sep - half - 2. } else { sep + half + 2. };
        }
        let (y0, y1) = (t.y - 9., t.y + 1.);
        let hit = |b: (f32, f32, f32, f32), pad: f32| b.0 < t.x + half + pad && b.1 > t.x - half - pad && b.2 < y1 && b.3 > y0;
        // 自分の棒の幅に入る字は、隣の高い棒に接していても書く
        let own = matches!(bars.get(*id), Some(Shape::Rect { w, .. }) if half * 2. <= *w);
        let gap = if own { 0. } else { 2. };
        let on_bar = bars.iter().enumerate().any(|(j, b)| match b {
            Shape::Rect { x, y, w, h, .. } => j != *id && *h > 0. && hit((*x, x + w, *y, y + h), gap),
            // ロリポップ: 隣の点・棒に掛かる数は書かない（点が隠れ、どの点の数か分からない）
            Shape::Dot { x, y, r, .. } => j != *id && hit((x - r, x + r, y - r, y + r), 0.),
            Shape::Line { pts, .. } => {
                pts.iter().all(|p| p.0 == pts[0].0) && j + 1 != *id && {
                    let (a, b) = pts.iter().fold((f32::MAX, f32::MIN), |q, p| (q.0.min(p.1), q.1.max(p.1)));
                    hit((pts[0].0 - 1., pts[0].0 + 1., a, b), 0.)
                }
            }
            _ => false,
        });
        if on_bar || placed.iter().any(|b| hit(*b, 4.)) || (t.x - mid).abs() > 3. {
            t.x = mid;
            continue;
        }
        // 数字の高さは 8px。段違いの札は横に接しても読める
        placed.push((t.x - half, t.x + half, y0 + 2., y1 - 2.));
        keep[i] = true;
    }
    if let Some(&i) = order.first().filter(|_| placed.is_empty()) {
        keep[i] = true;
    }
    cands.into_iter().zip(keep).filter(|(_, k)| *k).map(|(c, _)| c.2).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::screen::estimate;
    use serde_json::json;

    fn data(cols: bool) -> Value {
        let cell = |r: &str, c: &[&str], v: f64| json!({"r": [r], "c": c, "v": [v]});
        let mut cells = vec![cell("ANF", &[], 40.), cell("CR2", &[], 10.), json!({"r": [], "c": [], "v": [50.]})];
        if cols {
            cells.extend([cell("ANF", &["厚"], 30.), cell("ANF", &["薄"], 10.), cell("CR2", &["薄"], 10.)]);
        }
        let dims = json!({"rows": [{"column": "@equip"}], "cols": if cols { json!([{"column": "区分"}]) } else { json!([]) }});
        json!({"cells": cells, "dims": dims, "measures": [{"agg": "count", "column": ""}], "orders": [["ANF", "CR2"], ["厚", "薄"]]})
    }

    fn rects(t: &Trend) -> Vec<(f32, f32, Key)> {
        t.shapes
            .iter()
            .filter_map(|x| match x {
                Shape::Rect { x, h, key: Some(k), .. } => Some((*x, *h, k.clone())),
                _ => None,
            })
            .collect()
    }

    /// ロリポップの数は、隣の系列の点と棒に掛けない（点が隠れ、どの点の数か分からない）。抜けた分は、そう言う。
    #[test]
    fn dots_are_not_covered_by_numbers() {
        let kinds: Vec<String> = (0..7).map(|i| format!("種{i}")).collect();
        let mut cells = Vec::new();
        for r in 0..8 {
            cells.extend(kinds.iter().enumerate().map(|(i, k)| json!({"r": [format!("設{r}")], "c": [k], "v": [20 + (i * 2 + r) % 5]})));
        }
        let rows: Vec<String> = (0..8).map(|r| format!("設{r}")).collect();
        let d = json!({"cells": cells, "dims": {"rows": [{"column": "@equip"}], "cols": [{"column": "区分"}]}, "measures": [{"agg": "count"}], "orders": [rows, kinds]});
        let (t, note) = column(&json!({"visual": "lollipop", "source": "work", "fmt": {"labels": "top"}}), &d, 700., 300., &estimate);
        assert!(note.contains(super::super::plot::NARROW_DOT) && t.labels.len() > 4, "{note} {}", t.labels.len());
        for l in &t.labels {
            let half = l.text.len() as f32 * 3.2;
            let over = t
                .shapes
                .iter()
                .any(|s| matches!(s, Shape::Dot { x, y, r, .. } if (x - l.x).abs() < half + r && y + r > l.y - 9. && y - r < l.y + 1.));
            assert!(!over, "{}", l.text);
        }
    }

    #[test]
    fn columns_one_series_and_split() {
        let (t, note) = column(&json!({"visual": "column", "source": "work"}), &data(false), 354., 200., &estimate);
        let r = rects(&t);
        assert_eq!((r.len(), t.xticks.clone(), note.as_str()), (2, vec!["ANF".to_string(), "CR2".into()], ""));
        assert_eq!((r[0].0, t.layout.bw), (44. + 75. - 18., 36.), "棒は 36px まで・組の真ん中");
        assert!((r[0].1 / r[1].1 - 4.).abs() < 0.01, "高さは値の比");
        assert_eq!(t.labels.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["40", "10"]);
        assert!(t.legend.is_empty());
        // 列の段: 組の中に並べ、明細の鍵に列も入る。無い組は高さ 0
        let (t, _) = column(&json!({"visual": "column", "source": "work"}), &data(true), 354., 200., &estimate);
        let r = rects(&t);
        assert_eq!((r.len(), r[1].2.c.clone(), r[2].1), (4, vec!["薄".to_string()], 0.));
        assert_eq!(r[1].0 - r[0].0, t.layout.bw);
        assert_eq!(t.legend.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["厚", "薄"]);
    }

    /// 列の種類が多すぎる縦棒は、多い順に 8 つだけ描く（軸の外へはみ出さない・色が重ならない・減らしたことを言う）。
    #[test]
    fn too_many_column_series_keep_the_largest() {
        let names: Vec<String> = (0..120).map(|i| format!("C{i:03}")).collect();
        let cells: Vec<Value> = ["A", "B"]
            .iter()
            .flat_map(|r| names.iter().enumerate().map(move |(i, c)| json!({"r": [r], "c": [c], "v": [i as f64]})))
            .collect();
        let d = json!({
            "cells": cells, "measures": [{"agg": "count", "column": ""}], "orders": [["A", "B"], names],
            "dims": {"rows": [{"column": "設備名"}], "cols": [{"column": "区分"}]}
        });
        let (t, note) = column(&json!({"visual": "column", "source": "work"}), &d, 354., 240., &estimate);
        assert_eq!(t.legend.iter().map(|l| l.name.as_str()).collect::<Vec<_>>()[..2], ["C112", "C113"], "多い 8 つ・並びはそのまま");
        let mut colors: Vec<u32> = t.legend.iter().map(|l| l.color).collect();
        colors.sort_unstable();
        colors.dedup();
        assert_eq!((t.legend.len(), colors.len(), note.as_str()), (8, 8, "列は多い順に 8 / 120 を描いています"));
        assert!(rects(&t).iter().all(|r| r.0 >= t.layout.pl && r.0 + t.layout.bw <= 354. - t.layout.pr), "棒は軸の内側");
    }

    /// 一覧の集計表は、入っても 8 つまで（同じ色が繰り返した）。ダッシュボードは入る分を全部。
    #[test]
    fn list_columns_draw_at_most_eight() {
        let names: Vec<String> = (0..12).map(|i| format!("C{i:02}")).collect();
        let cells: Vec<Value> = names.iter().enumerate().map(|(i, c)| json!({"r": ["A"], "c": [c], "v": [i as f64 + 1.]})).collect();
        let d = json!({"cells": cells, "measures": [{"agg": "count", "column": ""}], "orders": [["A"], names],
            "dims": {"rows": [{"column": "設備名"}], "cols": [{"column": "区分"}]}});
        let of = |list: bool| column(&json!({"visual": "column", "source": "lot", "list": list}), &d, 900., 240., &estimate).0.legend.len();
        assert_eq!((of(true), of(false)), (8, 12));
    }

    /// 一覧の集計表の低い図は、凡例に名の入る数まで系列を減らす（「ほか 4」の棒の色が何か、画面に出ていなかった）。
    #[test]
    fn list_columns_never_draw_an_unnamed_series() {
        let names: Vec<String> = (0..12).map(|i| format!("とても長い名前{i:02}")).collect();
        let cells: Vec<Value> = names.iter().enumerate().map(|(i, c)| json!({"r": ["A"], "c": [c], "v": [i as f64 + 1.]})).collect();
        let d = json!({"cells": cells, "measures": [{"agg": "count", "column": ""}], "orders": [["A"], names],
            "dims": {"rows": [{"column": "設備名"}], "cols": [{"column": "区分"}]}});
        let (t, note) = column(&json!({"visual": "column", "source": "lot", "list": true}), &d, 400., 120., &estimate);
        let named = t.legend.iter().chain(t.legend_more.iter().flatten()).filter(|l| l.mark == LegMark::Bar).count();
        assert!((2..8).contains(&named) && t.legend.iter().all(|l| l.mark != LegMark::More), "{named}");
        assert_eq!(note, format!("列は多い順に {named} / 12 を描いています"));
    }

    /// 列の「多い順」は、描く行でなく全部の行の合計で決める（窓の幅で、出る列と色が替わった）。
    #[test]
    fn the_largest_columns_come_from_all_rows() {
        let (rows, names) =
            ((0..60).map(|i| format!("R{i:02}")).collect::<Vec<_>>(), (0..12).map(|i| format!("C{i:02}")).collect::<Vec<_>>());
        let cells: Vec<Value> = rows
            .iter()
            .enumerate()
            .flat_map(|(r, a)| {
                names.iter().enumerate().map(move |(c, b)| json!({"r": [a], "c": [b], "v": [if r < 5 { c + 1 } else { 20 - c }]}))
            })
            .collect();
        let d = json!({"cells": cells, "measures": [{"agg": "count", "column": ""}], "orders": [rows, names],
            "dims": {"rows": [{"column": "設備名"}], "cols": [{"column": "区分"}]}});
        let of = |w: f32| {
            let t = column(&json!({"visual": "column", "source": "lot", "list": true}), &d, w, 300., &estimate).0;
            t.legend.iter().chain(t.legend_more.iter().flatten()).map(|l| (l.name.clone(), l.color)).collect::<Vec<_>>()
        };
        assert_eq!((of(400.), of(400.)[0].0.as_str()), (of(1400.), "C00"));
    }

    /// 一覧の集計表の図は、描いた行だけで目盛りを決め、無い口（広げる）を言わない。ダッシュボードは描かない行も入れる。
    #[test]
    fn list_columns_scale_to_the_drawn_rows() {
        let names: Vec<String> = (0..90).map(|i| format!("E{i:02}")).collect();
        let cells: Vec<Value> =
            names.iter().enumerate().map(|(i, n)| json!({"r": [n], "c": [], "v": [if i == 89 { 19. } else { 5. }]})).collect();
        let dims = json!({"rows": [{"column": "x"}], "cols": []});
        let d = json!({"cells": cells, "dims": dims, "measures": [{"agg": "count", "column": ""}], "orders": [names]});
        let of = |list: bool| column(&json!({"visual": "column", "list": list}), &d, 300., 240., &estimate);
        let ((a, near), (b, far)) = (of(true), of(false));
        assert!(a.max < 10. && b.max >= 19., "{} {}", a.max, b.max);
        assert!(!near.contains("広げる") && far.contains("広げる"), "{near} / {far}");
    }

    /// 一覧の集計表の縦棒は、段が 2 つ以上なら 1 段目を帯の名前にし（横の目盛りは下の段だけ）、入らない凡例は 2 段目へ。
    #[test]
    fn list_columns_name_the_top_level_once() {
        let rows: Vec<Vec<String>> =
            ["CR1", "DL2"].iter().flat_map(|a| ["A1100", "A3004"].map(|b| vec![a.to_string(), b.to_string()])).collect();
        let cs: Vec<String> = (0..8).map(|i| format!("不良の名{i}")).collect();
        let cells: Vec<Value> = rows.iter().flat_map(|r| cs.iter().map(move |c| json!({"r": r, "c": [c], "v": [3.]}))).collect();
        let d = json!({
            "cells": cells, "measures": [{"agg": "count", "column": ""}], "orders": [["CR1", "DL2"], ["A1100", "A3004"], cs],
            "dims": {"rows": [{"column": "設備"}, {"column": "合金"}], "cols": [{"column": "不良名"}]}
        });
        let of = |list: bool, w: f32| column(&json!({"visual": "column", "list": list}), &d, w, 300., &estimate).0;
        let (near, far) = (of(true, 500.), of(false, 600.));
        assert_eq!(near.months.iter().map(|m| m.1.as_str()).collect::<Vec<_>>(), ["CR1", "DL2"]);
        assert!(near.xticks.iter().all(|t| !t.contains("CR1")) && near.xticks[0].starts_with("A1100"), "{:?}", near.xticks);
        assert_eq!((near.legend.len() + near.legend_more.concat().len(), near.h), (8, 300. - 2. * LEGEND_H));
        assert!(!near.legend.is_empty() && near.legend_more.len() == 1);
        assert_eq!((far.legend.len(), far.legend_more.len(), far.months.len()), (8, 0, 0), "ダッシュボードは今までどおり");
        let one = of(true, 600.);
        assert_eq!((one.legend.len(), one.legend_more.len()), (8, 0), "最後の 1 つだけなら、詰めて 1 段に");
    }

    /// 目盛りの字が切れる細かさでは、いちばん下の段を書かず、まとまりの名前を 1 回ずつ書く（わけも言う）。
    #[test]
    fn crowded_ticks_fall_back_to_the_group_names() {
        let rows: Vec<Vec<String>> =
            (0..16).map(|i| vec![["CR1", "DL2"][i / 8].into(), ["A1100", "A3004"][i / 4 % 2].into(), format!("客{}", i % 4)]).collect();
        let cells: Vec<Value> = rows.iter().map(|r| json!({"r": r, "c": [], "v": [3.]})).collect();
        let order = |k: usize| {
            rows.iter().map(|r| r[k].clone()).fold(Vec::new(), |mut o: Vec<String>, x| {
                if !o.contains(&x) {
                    o.push(x);
                }
                o
            })
        };
        let d = json!({
            "cells": cells, "measures": [{"agg": "count", "column": ""}], "orders": [order(0), order(1), order(2)],
            "dims": {"rows": [{"column": "設備"}, {"column": "合金"}, {"column": "客先"}], "cols": []}
        });
        let (t, note) = column(&json!({"visual": "column", "list": true}), &d, 480., 150., &estimate);
        let shown: Vec<(usize, &str)> = t.xticks.iter().enumerate().filter(|x| !x.1.is_empty()).map(|x| (x.0, x.1.as_str())).collect();
        assert_eq!(shown, [(1, "A1100"), (5, "A3004"), (9, "A1100"), (13, "A3004")]);
        assert_eq!((t.rot, note.contains("客先は棒を指すと出ます")), (0, true));
        let (t, note) = column(&json!({"visual": "column", "list": true}), &d, 900., 600., &estimate);
        assert!(
            !note.contains("棒を指すと") && t.xticks[0].contains("客0"),
            "全部入る大きさなら、下の段も書く {:?} {} {note}",
            t.xticks,
            t.rot
        );
    }

    /// 時系列の代わりの縦棒は 80 本まで。切った数を言う。
    #[test]
    fn columns_instead_of_a_trend_say_why() {
        let names: Vec<String> = (0..90).map(|i| format!("E{i:02}")).collect();
        let cells: Vec<Value> = names.iter().map(|n| json!({"r": [n], "c": [], "v": [1]})).collect();
        let d = json!({"cells": cells, "dims": {"rows": [{"column": "@equip"}], "cols": []}, "measures": [{"agg": "count"}], "orders": [names]});
        let (t, note) = column(&json!({"visual": "time", "source": "work"}), &d, 700., 300., &estimate);
        assert_eq!((t.n, note.as_str()), (80, "行の 1 段目が日付でないので縦棒・80 / 90 設備を描いています"));
        // 小さい値の棒も 2px は描く
        let d = json!({"cells": [{"r": ["A"], "c": [], "v": [1000]}, {"r": ["B"], "c": [], "v": [1]}, {"r": ["C"], "c": [], "v": [0]}],
            "dims": {"rows": [{"column": "@equip"}], "cols": []}, "measures": [{"agg": "count"}], "orders": [["A", "B", "C"]]});
        let (t, _) = column(&json!({"visual": "time", "source": "work"}), &d, 700., 300., &estimate);
        assert_eq!(rects(&t).iter().map(|r| r.1).collect::<Vec<_>>()[1..], [2., 0.], "小さい棒と 0");
    }

    /// 設備 → 日 の縦棒: 設備の境に線・上に名前を出し、棒の名前は日だけ。並べ替えで設備がばらけたら、棒の名前に設備も入れる。
    #[test]
    fn columns_under_an_equip_say_which() {
        let cell = |e: &str, k: &str, v: f64| json!({"r": [e, k], "c": [], "v": [v]});
        let d = json!({
            "cells": [cell("ANF", "2026-09-20", 1.), cell("ANF", "2026-09-21", 5.), cell("CR2", "2026-09-20", 3.)],
            "dims": {"rows": [{"column": "@equip"}, {"column": "@workday", "part": ""}], "cols": []},
            "measures": [{"agg": "count"}], "orders": [["ANF", "CR2"], ["2026-09-20", "2026-09-21"]]
        });
        let go = |p: Value, w: f32| column(&p, &d, w, 200., &estimate).0;
        let t = go(json!({"visual": "column", "source": "work"}), 354.);
        assert_eq!((t.xticks.clone(), t.layout.pt), (vec!["9/20".to_string(), "9/21".into(), "9/20".into()], 40.));
        assert_eq!((t.seps, t.months), (vec![244.], vec![(144., "ANF".to_string()), (294., "CR2".into())]));
        let t = go(json!({"visual": "column", "source": "work", "sort": "desc"}), 354.);
        assert_eq!((t.xticks, t.layout.pt), (vec!["ANF 9/21".to_string(), "CR2 9/20".into(), "ANF 9/20".into()], 22.));
        assert!(t.seps.is_empty() && t.months.is_empty());
        assert!(go(json!({"visual": "time", "source": "work"}), 90.).months.is_empty(), "1 字も入らない帯は名前を出さない");
    }

    /// 値の札は大きい棒から。隣の高い棒に掛かる札は書かない。1 つも置けなければ最大の棒に。
    #[test]
    fn labels_go_to_the_tall_bars_first() {
        let bar =
            |x: f32, h: f32| Shape::Rect { x, y: 100. - h, w: 6., h, color: 0, op: 1., key: None, title: String::new(), styled: true };
        let go = |hs: &[f32], seps: &[f32]| {
            let bars: Vec<Shape> = hs.iter().enumerate().map(|(i, h)| bar(i as f32 * 8., *h)).collect();
            let text = |i: usize, h: f32| Text {
                text: format!("{h}"),
                x: i as f32 * 8. + 3.,
                y: 96. - h,
                color: None,
                inside: false,
                plate: false,
            };
            let cands = hs.iter().enumerate().map(|(i, h)| (i, *h as f64, text(i, *h))).collect();
            pick_labels(cands, &bars, seps).into_iter().map(|t| t.text).collect::<Vec<_>>()
        };
        assert_eq!(go(&[5., 5., 90., 5., 5.], &[]), ["5", "90", "5"], "90 の隣の 5 は棒に掛かる");
        assert_eq!(go(&[50., 52., 50.], &[]), ["52"], "札どうしが重ならない");
        assert_eq!(go(&[2., 2., 2.], &[]), ["2", "2"], "隣の 2 とつながって 22 に読めない");
        assert_eq!(go(&[50., 0., 20.], &[]), ["50", "20"]);
        assert_eq!((go(&[41., 0., 50.], &[]).len(), go(&[43., 0., 50.], &[]).len()), (2, 1), "9px 違いは書き、7px 違いは書かない");
        // 自分の棒の幅（6px）に入る字は、隣の高い棒に接していても書く（下の「5」は 6.4px なので入らない）
        let near = |x: f32| {
            let bars = vec![
                bar(0., 90.),
                Shape::Rect { x: 6., y: 60., w: 8., h: 40., color: 0, op: 1., key: None, title: String::new(), styled: true },
            ];
            let t = |v: &str, x: f32, y: f32| Text { text: v.into(), x, y, color: None, inside: false, plate: false };
            pick_labels(vec![(0, 90., t("9", 3., 6.)), (1, 40., t("4", x, 56.))], &bars, &[]).len()
        };
        assert_eq!((near(10.), near(8.)), (2, 1), "接しているだけなら書き、掛かるなら書かない");
        assert_eq!(go(&[50., 0., 20.], &[19.]), ["50"], "設備の境の線に掛かる札は書かない");
        assert_eq!(go(&[50., 0., 20.], &[25.5]), ["50", "20"], "線に近いだけなら離して書く");
        assert_eq!(go(&[50., 20.], &[3.]), ["50"], "どれも置けなければ最大の棒に");
    }

    /// 設備 → 日 を幅で切るとき: 端の設備が 3 本以下しか入らなければ設備の切れ目で止め、出した設備と残りの数を言う。
    #[test]
    fn columns_stop_at_an_equip() {
        let days: Vec<String> = (1..=9).map(|i| format!("2026-09-0{i}")).collect();
        let eqs = ["ANF", "CR1", "CR2"];
        let cells: Vec<Value> = eqs.iter().flat_map(|e| days.iter().map(move |k| json!({"r": [e, k], "c": [], "v": [1]}))).collect();
        let d = json!({"cells": cells, "dims": {"rows": [{"column": "@equip"}, {"column": "@workday", "part": ""}], "cols": []},
            "measures": [{"agg": "count"}], "orders": [eqs, days]});
        let go = |bars: f32| column(&json!({"visual": "column", "source": "work"}), &d, 54. + 26. * bars, 300., &estimate);
        let (t, note) = go(12.);
        assert_eq!((t.n, note.as_str()), (9, "9 / 27 行を描いています（ANF・ほか 2 設備。広げると出ます）"));
        let (t, note) = go(13.);
        assert_eq!((t.n, note.as_str()), (13, "13 / 27 行を描いています（ANF〜CR1 の途中・ほか 1 設備。広げると出ます）"));
    }

    #[test]
    fn columns_are_cut_to_the_width_and_say_so() {
        let p = |v: &str, sort: &str| json!({"visual": v, "source": "work", "sort": sort});
        let names: Vec<String> = (0..20).map(|i| format!("E{i:02}")).collect();
        let cells: Vec<Value> = names.iter().enumerate().map(|(i, n)| json!({"r": [n], "c": [], "v": [i + 1]})).collect();
        let d = json!({"cells": cells, "dims": {"rows": [{"column": "@equip"}], "cols": []}, "measures": [{"agg": "count"}], "orders": [names]});
        let (t, note) = column(&p("column", "desc"), &d, 314., 200., &estimate);
        assert_eq!((t.n, note.as_str()), (10, "大きい順に 10 / 20 設備を描いています（広げると出ます）"));
        // 上位 n で切ったときは、大きくしても増えないので言わない
        let mut top = p("column", "desc");
        top["top"] = json!(5);
        assert_eq!(column(&top, &d, 54. + 26. * 10., 300., &estimate).1, "大きい順に 5 / 20 設備を描いています");
        assert_eq!(rects(&t)[0].2.r, ["E19"]);
        // 時系列の代わりのときも並べ方は効き、幅では切らない
        let (t, note) = column(&p("time", "desc"), &d, 314., 200., &estimate);
        assert_eq!((t.n, note.as_str(), rects(&t)[0].2.r[0].as_str()), (20, NOT_TIME, "E19"));
    }

    /// 負の値は 0 の線から下へ描き、札は棒の下に置く（底の線も 0 の高さ）。
    #[test]
    fn columns_go_below_zero() {
        let c = |r: &str, v: f64| json!({"r": [r], "c": [], "v": [v]});
        let d = json!({"cells": [c("a", 10.), c("b", -3.)], "dims": {"rows": [{"column": "p", "part": ""}], "cols": []}, "labels": [{}],
            "measures": [{"agg": "avg"}], "orders": [["a", "b"]]});
        let (t, _) = column(&json!({"visual": "column", "source": "work"}), &d, 400., 300., &estimate);
        let l = t.layout;
        assert_eq!((t.lo, t.max), (-5., 15.));
        assert!((t.zero - (l.pt + l.ih * 0.75)).abs() < 1e-3);
        let r = rects(&t);
        assert!((r[1].1 - l.ih * 0.15).abs() < 1e-2, "{r:?}");
        let y = t.labels.iter().find(|x| x.text == "-3").unwrap().y;
        assert!((y - (t.zero + l.ih * 0.15 + 13.)).abs() < 1e-2);
    }

    /// 行を幅で切るときは、設備の切れ目で切る（端の設備が 1 本だけになり、名も出なかった）。
    #[test]
    fn a_cut_ends_at_a_whole_group() {
        let of = |n: usize| (0..n).map(|i| vec![format!("設備{}", i / 3), format!("{}", i % 3)]).collect::<Vec<_>>();
        let all = of(24);
        assert_eq!(whole_groups(&of(19), &all), 18);
        assert_eq!(whole_groups(&of(18), &all), 18);
        assert_eq!(whole_groups(&of(24), &all), 24);
        assert_eq!(whole_groups(&of(5), &all), 5, "減りすぎるなら切らない");
        let one: Vec<_> = (0..9).map(|i| vec![i.to_string()]).collect();
        assert_eq!(whole_groups(&one[..4], &one), 4);
    }
}

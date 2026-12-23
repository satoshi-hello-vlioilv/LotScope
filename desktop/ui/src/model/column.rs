//! 縦棒（column）の見せる値（段 G2c-4b-2）。今の画面の lotlist-pivot-charts.js の barChart（dir が column の形）と同じ決まりで、
//! 行の葉ごとに、列の葉（無ければ 1 つの値）の棒を横に並べる。時系列を選んでも行の 1 段目が時の段でないときの形でもある
//! （今の画面と同じ）。描く物の形は時の縦棒（trend::Trend）と同じで、描く側（view::panel の trend）も同じ。

use super::panel::{arr, axis_fs, bar_scale, cell, frac_of, js_len, label_fmt, label_mode, num_of, panel_fmt, ref_lines, s};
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

/// 目盛りの範囲を決める行: 並びのまま切った図は、描かなかった行も入れる（ANF の 1 だけが並ぶと、どれも端まで伸びて多く見えた）。
pub(super) fn span_rows(panel: &Value, d: &Value, rows: &[Vec<String>]) -> Vec<Vec<String>> {
    let plain = s(panel, "sort").is_empty() && panel["top"].as_u64().unwrap_or(0) == 0;
    if plain {
        series::row_leaves(d)
    } else {
        rows.to_vec()
    }
}

/// grow … 組んでいる間に縮めた分の高さ（trend::trend と同じ。目盛りの数と凡例を出すかは確定後の高さで決める）。戻りの 2 つ目は下の知らせ。
pub fn column(panel: &Value, d: &Value, w: f32, h: f32, grow: f32, measure: Measure) -> (Trend, String) {
    let fm = &panel["fmt"];
    let ms = arr(&d["measures"]);
    let own = s(panel, "visual") == "column";
    let cols = series::col_leaves(d);
    // 入る数だけ描く（1 本 26px まで）。時系列の代わりのときは 80 本までで、縦棒で描くわけも言う
    let fit = if own { (((w - 54.) / 26.).floor() as usize).max(2) } else { MAX_ROWS };
    let (rows, cut) = series::fit_rows(panel, d, fit);
    let note = [if own { "" } else { NOT_TIME }, &cut].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join("・");
    let rows = &rows[..rows.len().min(MAX_ROWS)];
    let j = (panel["body"]["chartAt"].as_u64().unwrap_or(0) as usize).min(ms.len().saturating_sub(1));
    let want_legend =
        s(fm, "legend") != "none" && (!cols.is_empty() || ms.len() > 1) && h + grow >= if own && cols.is_empty() { 150. } else { 120. };
    let h = (h - if want_legend { LEGEND_H } else { 0. }).max(60.);
    let (top_lbl, inside) = label_mode(panel);
    let (fs, n) = (axis_fs(panel), rows.len());
    let bands = series::up_bands(d, rows);
    let (pl, pr, pt) = (44., 10., if top_lbl { 22. } else { 12. } + if bands.is_empty() { 0. } else { BAND_H });
    let iw = w - pl - pr;
    let xd = s(fm, "xdate");
    let bare = |p: &Vec<String>| series::day_name(d, p, xd).filter(|_| !bands.is_empty());
    let names: Vec<String> = rows.iter().map(|p| bare(p).unwrap_or_else(|| series::cat_name(d, p, xd))).collect();
    // 上の段の帯があれば日付は帯ごとに数え始め、もう少し立てれば全部入るなら 60° に
    let starts: Vec<usize> = bands.iter().map(|b| b.0).collect();
    let axis = |rot: u16| cat_axis(&names, pl, iw, h, fs, rot, &starts, measure);
    let mut ca = axis(trend::x_rot(fm));
    if !bands.is_empty() && ca.every > 1 && trend::x_rot(fm) == 0 {
        ca = Some(axis(60)).filter(|c| c.every == 1).unwrap_or(ca);
    }
    let pb = 30. + ca.extra;
    let ih = h - pt - pb;
    let sfm = series::ser_fmt(fm, ms);
    let list = bars_of(panel, d, j);
    let k = list.len();
    let gw = iw / n.max(1) as f32;
    let bw = (gw * 0.8 / k as f32).clamp(2., 36.);
    let layout = TrendLayout { pl, pr, pt, pb, iw, ih, bw, cut: 0. };
    let t = Trend { rot: ca.rot, legend_below: s(fm, "legend") == "bottom", column: true, ..Trend::blank(n, layout, fs, fm, h) };
    if n == 0 || ms.is_empty() {
        return (t, note);
    }
    let vals: Vec<Vec<f64>> = values_of(d, rows, &list, j).into_iter().map(|r| r.into_iter().map(|v| v.unwrap_or(0.)).collect()).collect();
    let span: Vec<f64> = values_of(d, &span_rows(panel, d, rows), &list, j).into_iter().flatten().flatten().collect();
    let (lo, max, zero) = bar_scale(fm, span.iter().copied());
    let row_c = if k == 1 { series::row_colors(panel, d) } else { None };
    let lf = label_fmt(fm, &ms[j]);
    let nf = panel_fmt(fm);
    let base = pt + ih;
    let z0 = base - ih * zero;
    let (mut shapes, mut insides, mut cands) = (Vec::new(), Vec::new(), Vec::new());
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
            shapes.push(Shape::Rect {
                x,
                y: end.min(z0),
                w: bw,
                h: len,
                color,
                op: 1.,
                key: Some(Key { r: p.clone(), c: b.c.clone(), m: j }),
                title: format!("{who}: {}", fmt::num(v)),
                styled: true,
            });
            let txt = lf.nf(v);
            let mid = x + bw / 2.;
            // 棒の中に入る棒は中だけ・入らない棒は上（同じ数を 2 つ書かない）
            if inside && v != 0. && len >= 16. && in_fit(&txt, bw) {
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
                    Text { text: txt, x: mid, y: end + if neg { 13. } else { -4. }, color: None, inside: false, plate: false },
                ));
            }
        }
    }
    // 基準線: 描く所の外の線は描かない・名前は線の右の端の上（今の画面の refLines）
    let mut refs: Vec<_> = ref_lines(fm, |v| base - ih * frac_of(v, lo, max));
    refs.iter_mut().for_each(|r| (r.segs, r.tx, r.ty) = (vec![(pl, w - pr)], w - pr - 2., r.at - 4.));
    let legend = if want_legend {
        list.iter().map(|b| Leg { name: b.name.clone(), color: b.color, mark: LegMark::Bar, form: DotForm::Round }).collect()
    } else {
        Vec::new()
    };
    // 上の段（設備など）の境の点線と名前（月で区切った日の図と同じ見た目。帯に 1 字も入らなければ名前は出さない）
    let seps: Vec<f32> = bands.iter().skip(1).map(|b| pl + gw * b.0 as f32).collect();
    let labels = pick_labels(cands, &shapes, &seps);
    let months = bands
        .iter()
        .filter_map(|(a, b, name)| {
            let (x0, x1) = (pl + gw * *a as f32, pl + gw * (b + 1) as f32);
            let t = trend::fit_w(name, x1 - x0 - 4., 11.5, true, measure);
            (t == *name || t.chars().count() > 2).then_some(((x0 + x1) / 2., t))
        })
        .collect();
    let whole = trend::whole_top(span.iter().copied(), max, lo);
    let ticks = fr_of(ih + grow, whole).iter().map(|f| (*f, head_fmt(&nf, lo, max, *f))).collect();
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
            seps,
            months,
            name_y: pt - if top_lbl { 20. } else { 8. },
            ..t
        },
        note,
    )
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

    #[test]
    fn columns_one_series_and_split() {
        let (t, note) = column(&json!({"visual": "column", "source": "work"}), &data(false), 354., 200., 0., &estimate);
        let r = rects(&t);
        assert_eq!((r.len(), t.xticks.clone(), note.as_str()), (2, vec!["ANF".to_string(), "CR2".into()], ""));
        assert_eq!((r[0].0, t.layout.bw), (44. + 75. - 18., 36.), "棒は 36px まで・組の真ん中");
        assert!((r[0].1 / r[1].1 - 4.).abs() < 0.01, "高さは値の比");
        assert_eq!(t.labels.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["40", "10"]);
        assert!(t.legend.is_empty());
        // 列の段: 組の中に並べ、明細の鍵に列も入る。無い組は高さ 0
        let (t, _) = column(&json!({"visual": "column", "source": "work"}), &data(true), 354., 200., 0., &estimate);
        let r = rects(&t);
        assert_eq!((r.len(), r[1].2.c.clone(), r[2].1), (4, vec!["薄".to_string()], 0.));
        assert_eq!(r[1].0 - r[0].0, t.layout.bw);
        assert_eq!(t.legend.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["厚", "薄"]);
    }

    /// 時系列の代わりの縦棒は 80 本まで。切った数を言う。
    #[test]
    fn columns_instead_of_a_trend_say_why() {
        let names: Vec<String> = (0..90).map(|i| format!("E{i:02}")).collect();
        let cells: Vec<Value> = names.iter().map(|n| json!({"r": [n], "c": [], "v": [1]})).collect();
        let d = json!({"cells": cells, "dims": {"rows": [{"column": "@equip"}], "cols": []}, "measures": [{"agg": "count"}], "orders": [names]});
        let (t, note) = column(&json!({"visual": "time", "source": "work"}), &d, 700., 300., 0., &estimate);
        assert_eq!((t.n, note.as_str()), (80, "行の 1 段目が日付でないので縦棒・80 / 90 設備を描いています"));
        // 小さい値の棒も 2px は描く
        let d = json!({"cells": [{"r": ["A"], "c": [], "v": [1000]}, {"r": ["B"], "c": [], "v": [1]}, {"r": ["C"], "c": [], "v": [0]}],
            "dims": {"rows": [{"column": "@equip"}], "cols": []}, "measures": [{"agg": "count"}], "orders": [["A", "B", "C"]]});
        let (t, _) = column(&json!({"visual": "time", "source": "work"}), &d, 700., 300., 0., &estimate);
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
        let go = |p: Value, w: f32| column(&p, &d, w, 200., 0., &estimate).0;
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
        let go = |bars: f32| column(&json!({"visual": "column", "source": "work"}), &d, 54. + 26. * bars, 300., 0., &estimate);
        let (t, note) = go(12.);
        assert_eq!((t.n, note.as_str()), (9, "9 / 27 行を描いています（ANF・ほか 2 設備。大きくすると増えます）"));
        let (t, note) = go(13.);
        assert_eq!((t.n, note.as_str()), (13, "13 / 27 行を描いています（ANF〜CR1 の途中・ほか 1 設備。大きくすると増えます）"));
    }

    #[test]
    fn columns_are_cut_to_the_width_and_say_so() {
        let p = |v: &str, sort: &str| json!({"visual": v, "source": "work", "sort": sort});
        let names: Vec<String> = (0..20).map(|i| format!("E{i:02}")).collect();
        let cells: Vec<Value> = names.iter().enumerate().map(|(i, n)| json!({"r": [n], "c": [], "v": [i + 1]})).collect();
        let d = json!({"cells": cells, "dims": {"rows": [{"column": "@equip"}], "cols": []}, "measures": [{"agg": "count"}], "orders": [names]});
        let (t, note) = column(&p("column", "desc"), &d, 314., 200., 0., &estimate);
        assert_eq!((t.n, note.as_str()), (10, "大きい順に 10 / 20 設備を描いています（大きくすると増えます）"));
        // 上位 n で切ったときは、大きくしても増えないので言わない
        let mut top = p("column", "desc");
        top["top"] = json!(5);
        assert_eq!(column(&top, &d, 54. + 26. * 10., 300., 0., &estimate).1, "大きい順に 5 / 20 設備を描いています");
        assert_eq!(rects(&t)[0].2.r, ["E19"]);
        // 時系列の代わりのときも並べ方は効き、幅では切らない
        let (t, note) = column(&p("time", "desc"), &d, 314., 200., 0., &estimate);
        assert_eq!((t.n, note.as_str(), rects(&t)[0].2.r[0].as_str()), (20, NOT_TIME, "E19"));
    }

    /// 負の値は 0 の線から下へ描き、札は棒の下に置く（底の線も 0 の高さ）。
    #[test]
    fn columns_go_below_zero() {
        let c = |r: &str, v: f64| json!({"r": [r], "c": [], "v": [v]});
        let d = json!({"cells": [c("a", 10.), c("b", -3.)], "dims": {"rows": [{"column": "p", "part": ""}], "cols": []}, "labels": [{}],
            "measures": [{"agg": "avg"}], "orders": [["a", "b"]]});
        let (t, _) = column(&json!({"visual": "column", "source": "work"}), &d, 400., 300., 0., &estimate);
        let l = t.layout;
        assert_eq!((t.lo, t.max), (-5., 15.));
        assert!((t.zero - (l.pt + l.ih * 0.75)).abs() < 1e-3);
        let r = rects(&t);
        assert!((r[1].1 - l.ih * 0.15).abs() < 1e-2, "{r:?}");
        let y = t.labels.iter().find(|x| x.text == "-3").unwrap().y;
        assert!((y - (t.zero + l.ih * 0.15 + 13.)).abs() < 1e-2);
    }
}

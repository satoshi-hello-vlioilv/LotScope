//! ばらつきを見る形: ヒストグラム（区間ごとの数）・箱ひげ図（四分位・ひげ・外れ値）・バイオリン図（分布の形）。今の画面の histChart・boxChart・violinChart と同じ数。

use super::super::panel::{self, arr, num_of, s};
use super::super::tip::{Area, Zone};
use super::super::trend::{self, dash_runs, head_fmt, Key};
use super::super::{fmt, series};
use super::{notes, At, Draw, Frame, Mark, Plot, Tone, ALERT};
use serde_json::{json, Value};
use std::collections::HashMap;

/// 箱ひげ・バイオリンに並べる数の上限と、1 つに要る幅
const BOXES: usize = 40;
const BOX_W: f32 = 34.;
/// 数を書くために細くする箱の、いちばん細い幅の半分
const SLIM: f32 = 6.;
const HOW_BOX: &str = "箱＝25〜75%・太線＝中央値・◆＝平均・○＝外れ値";
/// ひげの端の決まり（幅があるときだけ）
pub(super) const WHISK: &str = "ひげ＝箱の幅の 1.5 倍の内側の端";
/// 箱ひげ図の読み方のうち、幅が足りなければ省く分
pub(super) const MID: &str = "太線＝中央値";
pub(super) const MID_TIP: &str = "太線＝中央値（指すと数）";
/// バイオリンの幅の読み方
pub(super) const WIDE_IS: &str = "幅＝その値のあたりの多さ";
pub(super) const WIDE: &str = "幅＝多さ";
pub(super) const DIA_IS: &str = "◆＝平均";
pub(super) const DIA: &str = "◆平均";
pub(super) const DOTS_ARE: &str = "○＝外れ値";
pub(super) const DOTS: &str = "○外れ値";
/// 標準偏差の読み方（幅が足りなければ「（淡い帯）」）
pub(super) const BAND: &str = "（淡い帯は平均±標準偏差）";
/// 四分位・ひげ・濃さは元の数から数えるので、値の計算（÷1000 など）も表し方（総計に対する % など）も当たらない
pub(super) const RAW: &str = "値の計算・表し方は図に当てません";
/// ヒストグラムで、数に読めない行があるとき
pub(super) const NO_BLANK: &str = "（空欄）は棒に入れていません";
const HOW_VIOLIN: &str = "幅＝その値のあたりの多さ・黒い棒＝25〜75%・白い点＝中央値";
const TOO_FINE: &str = "区間が細かすぎて描けません。区間の幅を広げてください。";
const NO_BIN: &str = "ヒストグラムは、行の 1 段目を数のカラムの「区間」にすると描けます（グラフの形でヒストグラムを選ぶか、数のカラムの［行］を押して、まとめ方を「区間」に）。";

fn f(x: &Value, k: &str) -> f64 {
    num_of(Some(&x[k])).unwrap_or(0.)
}

/// ヒストグラム: 行の 1 段目が数の区間のとき、区間ごとの 1 つ目の値を棒に。平均（点線）と ±標準偏差（帯）を重ねる。
pub(super) fn hist(mut c: Draw) -> (Plot, String) {
    let d = c.d;
    let bin = &d["bins"][0];
    if s(&d["dims"]["rows"][0], "part") != "bin" || !bin.is_object() {
        return c.none(NO_BIN);
    }
    let (origin, width) = (f(bin, "origin"), f(bin, "width"));
    let n = (((f(bin, "max") - origin) / width + 1e-9).floor().max(0.) + 1.) as usize;
    let st = &d["stats"][s(bin, "column")];
    let mut strip = 0.;
    if c.list && st.is_object() {
        let rows = [
            ("件数", "n"),
            ("平均", "mean"),
            ("標準偏差", "sd"),
            ("最小", "min"),
            ("25%", "q1"),
            ("中央値", "median"),
            ("75%", "q3"),
            ("最大", "max"),
        ];
        strip = c.side(&format!("{} の傾向", s(bin, "column")), &rows.map(|(t, k)| (t, fmt::num(f(st, k)))), 3);
    }
    let fr = Frame { x0: 44., x1: c.w - 16., y0: strip + if c.top { 22. } else { 12. } + c.ref_band(), y1: c.h - 28. };
    if n as f32 > fr.iw() {
        return c.none(TOO_FINE);
    }
    // 行の段が 2 つ以上でも、区間ごとの計を 1 回だけ数える（段の頭のセル）
    c.j = 0;
    let mut bars: Vec<(f64, Option<Key>)> = vec![(0., None); n];
    // 数に読めない行（空欄）は、どの区間にも入らない（下の表の総計とは、その分だけ違う）
    let blank = c.value(&[String::new()], &[], 0).is_some_and(|v| v != 0.);
    for k in arr(&d["orders"][0]).iter().filter_map(Value::as_str) {
        let at = k.parse::<f64>().ok().filter(|_| !k.is_empty()).map(|v| ((v - origin) / width).round());
        let r = [k.to_string()];
        if let (Some(i), Some(v)) = (at.filter(|i| *i >= 0. && *i < n as f64), c.value(&r, &[], 0)) {
            bars[i as usize] = (v, Some(Key { r: r.to_vec(), c: Vec::new(), m: 0 }));
        }
    }
    let whole = bars.iter().all(|b| b.0.fract() == 0.);
    // 基準線は横の値の物なので、縦の範囲に入れない
    let mut fm = c.p["fmt"].clone();
    if fm.is_object() {
        fm["refs"] = json!([]);
    }
    let most = bars.iter().map(|b| b.0).fold(if whole { 1. } else { 0. }, f64::max);
    let top = panel::tight_range(&fm, if most > 0. { most } else { 1. }, whole).1;
    let ticks: Vec<_> =
        Draw::steps(fr.ih(), (0., top), if whole { top } else { 0. }).iter().map(|k| (*k, head_fmt(&c.nf, 0., top, *k))).collect();
    c.y_axis(&fr, &ticks);
    let bw = fr.iw() / n as f32;
    let x = |v: f64| fr.x0 + bw * ((v - origin) / width) as f32;
    // 並べた図には出さない（答えの平均は全部の設備の物。版 3.220.0 の前は、どの設備にも同じ線を引いた）
    let mean = num_of(Some(&st["mean"])).filter(|_| f(st, "n") > 0. && c.p["_many"] != true);
    if let Some(m) = mean {
        let (a, b) = (x(m - f(st, "sd")).max(fr.x0), x(m + f(st, "sd")).min(fr.x1));
        c.fill((a, fr.y0, (b - a).max(0.), fr.ih()), Tone::Raw(MEAN), 0.1);
    }
    let color = c.color(s(bin, "column"), trend::ser_colors(c.p, d)[0]);
    let mut tops = Vec::new();
    let (mut past, mut minus) = ("", "");
    let floor = if num_of(Some(&fm["ymin"])).is_some_and(|v| v != 0.) { super::FROM_ZERO } else { "" };
    for (i, (v, key)) in bars.into_iter().enumerate() {
        let h = fr.ih() * panel::frac_of(v, 0., top);
        let (lo, x0) = (origin + width * i as f64, fr.x0 + bw * i as f32);
        let title = format!("{}〜{}: {}", fmt::num(lo), fmt::num(lo + width), fmt::num(v));
        c.bar((x0 + 0.5, fr.y1 - h, (bw - 1.).max(1.), h), color, 1., key.filter(|_| v != 0.), title);
        if super::beyond(v, top) {
            past = super::PAST;
            c.tear((x0 + bw / 2., fr.y0 + 10.), bw / 2., false);
        }
        if v < 0. {
            minus = super::MINUS;
        }
        if c.top && v > 0. {
            tops.push((c.lf.tag(v), x0 + bw / 2., fr.y1 - h - 4., v));
        }
    }
    // 区間の境目の数（重ならない数だけ）
    let edges: Vec<String> = (0..=n).map(|i| c.nf.nf(origin + width * i as f64)).collect();
    let need = edges.iter().map(|t| c.wide(t, c.fs, false)).fold(0., f32::max) + 10.;
    let every = (need / bw).ceil().max(1.) as usize;
    for (i, t) in edges.into_iter().enumerate().step_by(every) {
        c.word(t, (fr.x0 + bw * i as f32, fr.y1 + 16.), 90., At::Middle, Tone::Axis);
    }
    if let Some(m) = mean {
        let at = x(m);
        // 線の上に載る数の字の所は、線を切る（字の真ん中を線が貫くと、数が読めない）
        let hit = tops.iter().find(|t| c.top && (t.1 - at).abs() < c.wide(&t.0, c.fs, true) / 2. + 3.).map_or(fr.y0 - 3., |t| t.2);
        for (a, b) in [(fr.y0, hit - c.fs - 1.), (hit + 3., fr.y1)].into_iter().filter(|(a, b)| b > a) {
            dash_runs(&[(at, a), (at, b)], 4., 3.).into_iter().for_each(|l| c.line(l, Tone::Raw(MEAN), 2.));
        }
        c.out.zones.push(Zone::new(Area::Line(at, fr.y0, at, fr.y1), format!("平均 {}", fmt::num(m))));
    }
    c.line(vec![(fr.x0, fr.y1), (fr.x1, fr.y1)], Tone::Base, 1.);
    let off = c.vrefs(&fr, x);
    // 細い棒の数は、隣の高い棒に掛かるなら書かない（棒の上に数が重なって、どの棒の数か読めない）
    let all = tops.len();
    let highs: Vec<(f32, f32)> =
        c.out.zones.iter().filter_map(|z| if let Area::Rect(x, y, w, _) = z.area { Some((x + w / 2., y)) } else { None }).collect();
    tops.retain(|t| {
        let half = c.wide(&t.0, c.fs, true) / 2. - 2.;
        !highs.iter().any(|(x, y)| (x - t.1).abs() > 1. && (x - t.1).abs() - bw / 2. < half && *y < t.2 - 2.)
    });
    let hid = tops.len() < all && (c.inside || c.p["_many"] != true);
    let missed = match super::rank::write_tops(&mut c, tops) {
        "" if hid => super::NARROW,
        x => x,
    };
    let say = mean.map_or(String::new(), |m| {
        // 数を図の横か上に書いたら、下では線と帯の読み方だけを言う
        let say = |i: usize, short: &str, long: String| if c.told(i) { short.to_string() } else { long };
        let line = say(1, "点線＝平均", format!("平均 {}（点線）", fmt::num(m)));
        let band = say(2, "淡い帯＝平均±標準偏差", format!("標準偏差 {}{BAND}", fmt::num(f(st, "sd"))));
        notes(&[&line, &band, &say(0, "", format!("{} 件", fmt::num(f(st, "n"))))])
    });
    (c.out, notes(&[past, minus, floor, off, if blank { NO_BLANK } else { "" }, &say, missed]))
}

/// 平均の線と帯の色（今の画面と同じ青緑）
const MEAN: u32 = 0x2f7d78;

/// 箱 1 つ: 行の鍵・色を決める名前・数。
struct Item<'a> {
    /// 何番目の場所か
    i: usize,
    r: Vec<String>,
    name: String,
    b: &'a Value,
}

impl Item<'_> {
    /// 箱とひげの端。行が少ないと、間を埋めた 75% が、外れ値を除いた最大より大きいことがある（25% と最小も）: 箱の方の端を使う。
    fn reach(b: &Value) -> (f64, f64) {
        (f(b, "lo").min(f(b, "q1")), f(b, "hi").max(f(b, "q3")))
    }
    /// 描く値の端（箱ひげは外れ値まで・バイオリンは最小と最大）。
    fn ends(b: &Value, violin: bool) -> (f64, f64) {
        if violin {
            return (f(b, "min"), f(b, "max"));
        }
        let out = || arr(&b["out"]).iter().filter_map(Value::as_f64);
        let (lo, hi) = Item::reach(b);
        (out().fold(lo, f64::min), out().fold(hi, f64::max))
    }
    fn tip(&self) -> String {
        let n = |k: &str| fmt::num(f(self.b, k));
        let mut t = format!(
            "{}（{} 件）\n最大 {}\n75% {}\n中央値 {}\n25% {}\n最小 {}\n平均 {}",
            self.name,
            n("n"),
            n("max"),
            n("q3"),
            n("median"),
            n("q1"),
            n("min"),
            n("mean")
        );
        if f(self.b, "outN") > 0. {
            t += &format!("\n外れ値 {} 件", n("outN"));
        }
        t
    }
}

/// 並べた図の日付をそろえ、入る日だけを描いたら、この設備には 1 件も無かったとき
const NO_DAYS: &str = "描いた日に値がありません";
/// 答えに来る外れ値は 1 つの箱で 30 個まで（窓の箱ひげの数の決まり）
const FEW_OUT: &str = "外れ値が多い箱は、遠い方から一部を描く";

/// 数える列 col の値に、値の計算か表し方が付いているときの断り。
pub(super) fn raw_note(d: &Value, col: &str) -> &'static str {
    let changed = |m: &Value| s(m, "column") == col && (!s(m, "expr").is_empty() || !s(m, "show").is_empty());
    if arr(&d["measures"]).iter().any(changed) {
        RAW
    } else {
        ""
    }
}

/// 箱ひげ図とバイオリン図: 行の葉ごとの、数の列の分かれ方（窓が数えた四分位・ひげ・外れ値・濃さ）。
pub(super) fn boxes(mut c: Draw, violin: bool) -> (Plot, String) {
    let d = c.d;
    let col = s(d, "box");
    if col.is_empty() {
        return c.none(if violin {
            "バイオリン図は、値に数のカラム（平均など）を入れると、行の段ごとのその数の分布の形を描けます。"
        } else {
            "箱ひげ図は、値に数のカラム（平均など）を入れると、行の段ごとのその数の分かれ方を描けます。"
        });
    }
    let fit = (((c.w - 54.) / BOX_W).floor().max(2.) as usize).min(BOXES);
    // 数の無い行を先に除いてから切る（切った後に除くと、何件のうちの何件かが描いた箱と合わなかった）
    let have = c.boxes();
    // 設備ごとに並べて日付をそろえた答え（even）は、この設備に無い日も場所を空けて残す
    let even = d["even"] == true;
    let leaves = series::row_leaves(d).into_iter().filter(|r| even || have.contains_key(r)).collect();
    let (rows, cut) = series::fit_leaves(c.p, d, fit, leaves);
    let names: Vec<String> = rows.iter().map(|r| super::rank::short_name(&c, r)).collect();
    let find = |(i, r): (usize, Vec<String>)| {
        let b = *have.get(&r)?;
        Some(Item { i, name: series::leaf_name(d, &r, 0), r, b })
    };
    let xs: Vec<Item> = rows.into_iter().enumerate().filter_map(find).collect();
    let Some((lo, hi)) = xs.iter().map(|x| Item::ends(x.b, violin)).reduce(|a, b| (a.0.min(b.0), a.1.max(b.1))) else {
        let none = if have.is_empty() { format!("「{col}」に数に読める値がありません。") } else { NO_DAYS.to_string() };
        return c.none(&none);
    };
    c.out.reach = vec![lo, hi];
    let r = c.span((lo, hi), 0);
    // いちばん右の箱の、横に書く数の分を空ける
    let widest = xs.iter().map(|x| c.wide(&c.lf.tag(f(x.b, "median")), c.fs, true)).fold(0., f32::max);
    let right = c.w - 10. - if c.top || c.inside { widest / 2. } else { 0. };
    let (x0, ca) = c.roomy_axis(&names, c.gutter(&r), right);
    let fr = Frame { x0, x1: right, y0: if c.top { 20. } else { 12. }, y1: c.h - c.below(&ca) };
    c.span_axis(&fr, &r);
    let y = |v: f64| fr.y1 - fr.ih() * panel::frac_of(v, r.0, r.1);
    let inside = |v: f64| v >= r.0 && v <= r.1;
    let gw = fr.iw() / names.len() as f32;
    let base = trend::ser_colors(c.p, d)[0];
    // 中央値の数が箱の横に入るように、箱を細くする（まだ入らなければ小数を省く。細くしすぎない）
    let tag = |v: f64, whole: bool| c.lf.tag(if whole { v.round() } else { v });
    let mids: Vec<f64> = xs.iter().map(|x| f(x.b, "median")).collect();
    let room = |whole: bool| (gw - 6.5 - mids.iter().map(|v| c.wide(&tag(*v, whole), c.fs, true)).fold(0., f32::max)) / 2.;
    let whole = !violin && room(false) < SLIM && room(true) >= SLIM && mids.iter().all(|v| v.abs() >= 100.);
    let slim = if !violin && (c.top || c.inside) && room(whole) >= SLIM { room(whole) } else { f32::MAX };
    let mid_text: Vec<String> = mids.iter().map(|v| tag(*v, whole)).collect();
    let half = if violin { (gw * 0.42).clamp(5., 44.) } else { (gw * 0.55).clamp(8., 46.) / 2. }.min(slim);
    let mut words = Vec::new();
    let mut dots = Vec::new();
    for (x, mid) in xs.iter().zip(mid_text) {
        let (b, cx, color) = (x.b, fr.x0 + gw * (x.i as f32 + 0.5), c.color(&x.name, base));
        let q = |k: &str| y(f(b, k));
        let (to, from) = if violin { (f(b, "min"), f(b, "max")) } else { Item::reach(b) };
        let key = Some(Key { r: x.r.clone(), c: Vec::new(), m: c.j });
        // 書式で決めた範囲の外は描かない（端に寄せて描くと、箱が端にあるように読めた）: 見える上と下
        let seen = |hi: f64, lo: f64| (hi >= r.0 && lo <= r.1).then(|| (y(hi.min(r.1)), y(lo.max(r.0))));
        let part = |hi: &str, lo: &str| seen(f(b, hi), f(b, lo));
        if let Some((a, z)) = seen(from, to) {
            c.out.zones.push(Zone { key, ..Zone::new(Area::Rect(cx - half, a, half * 2., (z - a).max(2.)), x.tip()) });
        } else {
            // 全部が範囲の外: 端に向きの印だけを置く（何も無いと、データの無い日に見えた）
            let (at, k) = if to > r.1 { (fr.y0 + 1., 6.) } else { (fr.y1 - 1., -6.) };
            c.out.marks.push(Mark::Area { pts: vec![(cx, at), (cx + 5., at + k), (cx - 5., at + k)], tone: Tone::Axis, op: 1. });
            c.out.zones.push(Zone { key, ..Zone::new(Area::Rect(cx - 7., at.min(at + k) - 2., 14., 10.), x.tip()) });
        }
        if violin {
            c.violin(b, (cx, half, color), y, (r.0, r.1));
        } else {
            // 箱の外へ出るひげだけを引く
            let out = [("hi", "q3", "hi"), ("q1", "lo", "lo")].into_iter().filter(|(a, z, _)| f(b, a) >= f(b, z));
            for (a, z, end) in out {
                if let Some((a, z)) = part(a, z) {
                    c.line(vec![(cx, a), (cx, z)], Tone::Axis, 1.2);
                }
                if inside(f(b, end)) {
                    c.line(vec![(cx - half / 2., q(end)), (cx + half / 2., q(end))], Tone::Axis, 1.2);
                }
            }
            let (l, e) = (cx - half, cx + half);
            if let Some((a, z)) = part("q3", "q1").map(|(a, z)| (a, z.max(a + 1.))) {
                c.fill((l, a, half * 2., z - a), Tone::Raw(color), 0.2);
                // 枠は 1 本でつなぐ（辺ごとに引くと、画素に合わせる向きが辺で違い、角がずれた）。範囲の外の辺は引かない
                let sides = match (inside(f(b, "q3")), inside(f(b, "q1"))) {
                    (true, true) => vec![vec![(l, a), (e, a), (e, z), (l, z), (l, a)]],
                    (true, false) => vec![vec![(l, z), (l, a), (e, a), (e, z)]],
                    (false, true) => vec![vec![(l, a), (l, z), (e, z), (e, a)]],
                    _ => vec![vec![(l, a), (l, z)], vec![(e, a), (e, z)]],
                };
                sides.into_iter().for_each(|x| c.line(x, Tone::Raw(color), 1.5));
            }
            if inside(f(b, "median")) {
                c.line(vec![(l, q("median")), (e, q("median"))], Tone::Raw(color), 3.);
            }
            if inside(f(b, "mean")) {
                let (m, k) = (q("mean"), 4.5);
                c.out.marks.push(Mark::Area { pts: vec![(cx, m - k), (cx + k, m), (cx, m + k), (cx - k, m)], tone: Tone::Ink, op: 1. });
            }
            for v in arr(&b["out"]).iter().filter_map(Value::as_f64).filter(|v| inside(*v)) {
                dots.push((cx, y(v), format!("{}: 外れ値 {}", x.name, fmt::num(v))));
            }
        }
        // 中央値の数は、隣の箱に掛からないときだけ書く
        if c.top || c.inside {
            let w = c.wide(&mid, c.fs, true) + 3.;
            // 範囲の外の中央値は、範囲の断りの方で言う
            if inside(f(b, "median")) {
                words.push((w <= gw - half * 2. - 3.).then(|| (mid, cx + half + 3., q("median") + 4., w)));
            }
        }
    }
    let spots: Vec<[f32; 4]> = dots.iter().map(|x| [x.0 - 4., x.0 + 4., x.1 - 4., x.1 + 4.]).collect();
    for (cx, y, tip) in dots {
        c.dot((cx, y), 3.2, Tone::Raw(ALERT));
        c.dot((cx, y), 1.9, Tone::Surface);
        c.out.zones.push(Zone::new(Area::Dot(cx, y, 3.2), tip));
    }
    c.cats(&fr, &ca);
    // 基準線の名前は、外れ値・箱・中央値の数に掛からない端に置く
    let of = |x: &Item| {
        let (cx, b) = (fr.x0 + gw * (x.i as f32 + 0.5), x.b);
        [cx - half, cx + half, y(f(b, "q3")), y(f(b, "q1"))]
    };
    let mut near: Vec<[f32; 4]> = xs.iter().map(of).collect();
    near.extend(xs.iter().map(|x| {
        let (cx, (lo, hi)) = (fr.x0 + gw * (x.i as f32 + 0.5), Item::reach(x.b));
        [cx - half / 2., cx + half / 2., y(hi) - 1., y(lo) + 1.]
    }));
    near.extend(spots);
    near.extend(words.iter().flatten().map(|w| [w.1, w.1 + w.3, w.2 - 11., w.2 + 3.]));
    c.refs(&fr, y, &near);
    let missed = words.iter().any(Option::is_none);
    for (t, x, y, w) in words.into_iter().flatten() {
        c.word(t, (x, y), w, At::Start, Tone::Value);
    }
    let past = if xs.iter().map(|x| Item::ends(x.b, violin)).any(|(a, b)| !inside(a) || !inside(b)) { super::OUTSIDE } else { "" };
    let part = |x: &Item| f(x.b, "outN") > arr(&x.b["out"]).len() as f64;
    let few = if !violin && xs.iter().any(part) { FEW_OUT } else { "" };
    let how = if violin { HOW_VIOLIN } else { HOW_BOX };
    let raw = raw_note(d, col);
    (c.out, notes(&[past, raw, &cut, how, if missed { super::NARROW_MID } else { "" }, few, if violin { "" } else { WHISK }]))
}

impl<'a> Draw<'a> {
    /// 行の葉ごとの分かれ方（行の鍵 → 数）。
    pub fn boxes(&self) -> HashMap<Vec<String>, &'a Value> {
        arr(&self.d["boxes"]).iter().map(|b| (arr(&b["r"]).iter().filter_map(Value::as_str).map(String::from).collect(), b)).collect()
    }

    /// バイオリン 1 つ（r … 縦軸の範囲）: 濃さの面（濃さが無ければ縦の線）・25〜75% の棒・中央値の点。
    fn violin(&mut self, b: &Value, (cx, half, color): (f32, f32, u32), y: impl Fn(f64) -> f32, r: (f64, f64)) {
        let seen = |hi: f64, lo: f64| (hi >= r.0 && lo <= r.1).then(|| (y(hi.min(r.1)), y(lo.max(r.0))));
        let dens: Vec<f32> = arr(&b["dens"]["d"]).iter().filter_map(|v| v.as_f64().map(|v| v as f32)).collect();
        let (lo, hi) = (f(&b["dens"], "lo"), f(&b["dens"], "hi"));
        if dens.len() > 1 {
            // 範囲の端の濃さは、両隣の点の間を埋めて足す（範囲が点の間より狭いと、丸ごと消えた）
            let (last, (a, z)) = (dens.len() - 1, (lo.max(r.0), hi.min(r.1)));
            let val = |i: usize| lo + (hi - lo) * i as f64 / last as f64;
            let deep = |v: f64| {
                let t = if hi > lo { (v - lo) / (hi - lo) * last as f64 } else { 0. };
                let i = (t.floor().max(0.) as usize).min(last - 1);
                dens[i] + (dens[i + 1] - dens[i]) * (t - i as f64) as f32
            };
            let within = (0..=last).map(val).filter(|v| *v > a && *v < z);
            let at: Vec<f64> = if a <= z { std::iter::once(a).chain(within).chain([z]).collect() } else { Vec::new() };
            let shown: Vec<(f32, f32)> = at.into_iter().map(|v| (deep(v) * half, y(v))).collect();
            if !shown.is_empty() {
                let mut pts: Vec<_> = shown.iter().map(|p| (cx + p.0, p.1)).chain(shown.iter().rev().map(|p| (cx - p.0, p.1))).collect();
                self.out.marks.push(Mark::Area { pts: pts.clone(), tone: Tone::Raw(color), op: 0.28 });
                pts.push(pts[0]);
                self.line(pts, Tone::Raw(color), 1.4);
            }
        } else if let Some((a, z)) = seen(f(b, "max"), f(b, "min")) {
            self.line(vec![(cx, a), (cx, z)], Tone::Raw(color), 2.);
        }
        if let Some((a, z)) = seen(f(b, "q3"), f(b, "q1")) {
            self.fill((cx - 3., a, 6., (z - a).max(1.)), Tone::Ink, 1.);
        }
        if let Some((m, _)) = seen(f(b, "median"), f(b, "median")) {
            self.dot((cx, m), 3.9, Tone::Ink);
            self.dot((cx, m), 2.5, Tone::Surface);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{drawn, words, Mark};
    use super::*;

    /// 重量を 10 ごとの区間に分けた答え。行の 2 段目に設備（区間の計は段の頭のセル）。
    fn binned(width: f64) -> Value {
        json!({"dims": {"rows": [{"column": "重量", "part": "bin"}, {"column": "設備", "part": ""}], "cols": []},
            "measures": [{"agg": "count"}], "orders": [["0", "10", "30", ""], ["L-1", "L-2"]],
            "bins": [{"column": "重量", "origin": 0.0, "width": width, "max": 30.0, "auto": true}],
            "stats": {"重量": {"n": 9, "mean": 15.0, "sd": 5.0}},
            "cells": [{"r": [""], "c": [], "v": [99]}, {"r": ["0"], "c": [], "v": [5]}, {"r": ["10"], "c": [], "v": [3]},
                {"r": ["30"], "c": [], "v": [1]}, {"r": ["0", "L-1"], "c": [], "v": [2]}, {"r": ["0", "L-2"], "c": [], "v": [3]}]})
    }

    /// 区間の棒は段の頭の計を 1 回だけ数え、空の区間は 0 で空け、いちばん大きい値の区間も描く。空欄は区間に入れない。
    #[test]
    fn bins_count_each_row_once() {
        let (p, note) = drawn(&json!({"visual": "hist", "fmt": {}}), &binned(10.), (400., 260.));
        let bars: Vec<&str> = p
            .marks
            .iter()
            .filter_map(|m| if let Mark::Box { title, .. } = m { Some(title.as_str()) } else { None })
            .filter(|t| !t.is_empty())
            .collect();
        assert_eq!(bars, ["0〜10: 5", "10〜20: 3", "20〜30: 0", "30〜40: 1"]);
        assert_eq!(note, "（空欄）は棒に入れていません・平均 15（点線）・標準偏差 5（淡い帯は平均±標準偏差）・9 件");
        let (p, _) = drawn(&json!({"visual": "hist", "fmt": {}}), &binned(0.01), (400., 260.));
        assert_eq!(p.empty, TOO_FINE);
    }

    /// 平均の線は、棒の上の数の字の所で切る（字の真ん中を線が貫くと読めない）。
    #[test]
    fn the_mean_line_steps_aside_for_a_number() {
        let (p, _) = drawn(&json!({"visual": "hist", "fmt": {"labels": "top"}}), &binned(10.), (400., 260.));
        let ws = words(&p);
        let (_, _, y) = ws.iter().find(|x| x.0 == "3").expect("平均の区間の数");
        let mean = |m: &&Mark| matches!(m, Mark::Line { tone: Tone::Raw(MEAN), .. });
        let hit = p.marks.iter().filter(mean).any(|m| {
            let Mark::Line { pts, .. } = m else { return false };
            pts[0].1.min(pts[1].1) < *y - 1. && pts[0].1.max(pts[1].1) > *y - 9.
        });
        assert!(p.marks.iter().any(|m| mean(&m)) && !hit, "{y}");
    }

    fn spread_of(days: usize) -> Value {
        let day = |i: usize| format!("2026-09-{:02}", i + 1);
        let b = |i: usize| {
            json!({"r": [day(i)], "n": 9, "min": 0.0, "lo": 1.0, "q1": 2.0, "median": 3.125, "mean": 3.5, "q3": 4.0, "hi": 5.0,
            "max": 40.0, "out": [40.0], "outN": 1, "dens": {"lo": 0.0, "hi": 40.0, "d": [0.2, 1.0, 0.1]}})
        };
        let ds: Vec<String> = (0..days).map(day).collect();
        json!({"dims": {"rows": [{"column": "@workday", "part": "date"}], "cols": []}, "measures": [{"agg": "avg", "column": "板厚"}],
            "orders": [ds], "labels": [{"2026-09-01": "2026/09/01(火)"}], "box": "板厚", "boxes": (0..days).map(b).collect::<Vec<_>>(),
            "cells": ds.iter().map(|k| json!({"r": [k], "c": [], "v": [3.5]})).collect::<Vec<_>>()})
    }

    /// 決めた縦軸の範囲を超えた分: 箱は端に寄せて描かず、棒は切れ目を付け、どちらも知らせの頭で言う。
    #[test]
    fn beyond_the_range_is_not_drawn_at_the_edge() {
        let d = spread_of(3);
        for v in ["box", "violin"] {
            let show = |fm: Value| drawn(&json!({"visual": v, "fmt": fm}), &d, (400., 220.));
            let count = |p: &Plot| {
                p.marks
                    .iter()
                    .filter(|m| matches!(m, Mark::Line { tone: Tone::Raw(_), .. } | Mark::Area { tone: Tone::Raw(_), .. }))
                    .count()
            };
            let away = |p: &Plot| p.marks.iter().filter(|m| matches!(m, Mark::Area { tone: Tone::Axis, .. })).count();
            let (far, note) = show(json!({"ymin": 100000, "ymax": 200000}));
            assert!(note.starts_with(super::super::OUTSIDE) && count(&far) == 0 && away(&far) == 3, "{v} {note}");
            let whole = show(json!({})).0;
            assert!(count(&whole) > 0 && away(&whole) == 0 && whole.zones.len() >= far.zones.len());
        }
        let hist = |top: Value| drawn(&json!({"visual": "hist", "fmt": {"ymax": top}}), &binned(10.), (400., 260.)).1;
        assert!(hist(json!(4)).starts_with(super::super::PAST) && !hist(json!(5)).contains(super::super::PAST));
    }

    /// 一覧の狭い図でも、四分位と最小・最大を図の上に 1 段で書く（広い図では右の表に書く）。
    #[test]
    fn a_narrow_histogram_still_shows_the_quartiles() {
        let mut d = binned(10.);
        for (k, v) in [("min", 1.), ("p25", 2.), ("median", 3.), ("p75", 4.), ("max", 5.)] {
            d["stats"][k] = json!(v);
        }
        let show = |w: f32| drawn(&json!({"visual": "hist", "list": true, "fmt": {}}), &d, (w, 300.)).0;
        let (slim, wide) = (show(560.), show(1000.));
        for k in ["最小", "25%", "中央値", "75%", "最大"] {
            assert!(words(&slim).iter().any(|x| x.0 == k && x.2 < 20.) && words(&wide).iter().any(|x| x.0 == k && x.2 > 20.), "{k}");
        }
        // 全部が入らない幅でも、最小から順に入るだけ書く
        assert!(words(&show(200.)).iter().any(|x| x.0 == "最小" && x.2 < 20.));
    }

    /// 細い棒の数は、隣の高い棒に掛かるなら書かない。数に読めない行があれば、棒に入れていないことを言う。
    #[test]
    fn thin_bars_keep_numbers_off_their_neighbors() {
        let show = |blank: bool| {
            let mut d = binned(10.);
            let n = 24;
            d["bins"][0]["max"] = json!(d["bins"][0]["origin"].as_f64().unwrap() + 10. * f64::from(n) - 1.);
            let lo = d["bins"][0]["origin"].as_f64().unwrap() as i64;
            let ks: Vec<String> = (0..n).map(|i| (lo + 10 * i64::from(i)).to_string()).collect();
            let mut cells: Vec<Value> =
                ks.iter().enumerate().map(|(i, k)| json!({"r": [k], "c": [], "v": [if i % 2 == 0 { 1500 } else { 1000 }]})).collect();
            let mut order = ks.clone();
            if blank {
                cells.push(json!({"r": [""], "c": [], "v": [7]}));
                order.push(String::new());
            }
            d["cells"] = json!(cells);
            d["orders"] = json!([order]);
            d["dims"]["rows"] = json!([d["dims"]["rows"][0]]);
            drawn(&json!({"visual": "hist", "fmt": {"labels": "top"}}), &d, (400., 300.))
        };
        let (p, note) = show(false);
        let has = |t: &str| words(&p).iter().filter(|x| x.0 == t).count();
        assert!(has("1,500") > 0 && has("1,000") <= 1, "{:?}", words(&p));
        assert!(note.contains(super::super::NARROW) && !note.contains(NO_BLANK), "{note}");
        assert!(show(true).1.contains(NO_BLANK));
    }

    /// 傾向の数は、図の上に入るなら上にだけ書き、下では線と帯の読み方だけを言う。横の範囲の外の基準線は、描かないことを言う。
    #[test]
    fn the_numbers_are_said_in_one_place() {
        let show = |p: Value, w: f32| drawn(&p, &binned(10.), (w, 300.));
        let list = json!({"visual": "hist", "list": true, "fmt": {}});
        for w in [700., 1000.] {
            let (p, note) = show(list.clone(), w);
            assert_eq!(note, "（空欄）は棒に入れていません・点線＝平均・淡い帯＝平均±標準偏差");
            assert!(["件数", "平均", "標準偏差"].iter().all(|k| words(&p).iter().any(|x| x.0 == *k)), "{w}");
        }
        let (p, note) = show(list, 320.);
        assert!(note.contains("平均 15（点線）") && !words(&p).iter().any(|x| x.0 == "平均"), "{note}");
        let line = |v: i64| show(json!({"visual": "hist", "fmt": {"refs": [{"value": v, "label": "上限"}]}}), 400.);
        let ((a, near), (b, far)) = (line(20), line(500));
        assert!(a.vrefs.len() == 1 && b.vrefs.is_empty() && !near.contains(super::super::OFF_REF) && far.contains(super::super::OFF_REF));
    }

    /// 基準線の名前は、ひげにも掛けない。
    #[test]
    fn the_target_name_steps_aside_for_a_whisker() {
        let mut d = spread_of(4);
        for (i, b) in d["boxes"].as_array_mut().unwrap().iter_mut().enumerate() {
            b["out"] = json!([]);
            b["outN"] = json!(0);
            b["hi"] = json!(if i == 3 { 9. } else { 4.5 });
        }
        let p = drawn(&json!({"visual": "box", "fmt": {"refs": [{"value": 6, "label": "上限"}]}}), &d, (400., 260.)).0;
        assert!(p.refs[0].tx < 200., "{}", p.refs[0].tx);
    }

    /// 数の無い行は、入る数に切る前に除く。外れ値が一部しか来ていないときは、そう言う。
    #[test]
    fn rows_without_numbers_take_no_place() {
        let mut d = spread_of(40);
        let whole = drawn(&json!({"visual": "box", "fmt": {}}), &d, (300., 200.)).1;
        d["boxes"].as_array_mut().unwrap().remove(0);
        let less = drawn(&json!({"visual": "box", "fmt": {}}), &d, (300., 200.)).1;
        assert!(whole.contains(" / 40 ") && less.contains(" / 39 "), "{whole} {less}");
        d["boxes"][38]["outN"] = json!(99);
        assert!(drawn(&json!({"visual": "box", "fmt": {}}), &d, (900., 200.)).1.contains(FEW_OUT));
    }

    /// 箱の数は元の数: 表し方（%）の字を付けず、値の計算や表し方が付いていれば、当てないことを言う。
    #[test]
    fn boxes_keep_the_raw_numbers() {
        let mut d = spread_of(3);
        let show = |d: &Value, v: &str| drawn(&json!({"visual": v, "fmt": {"labels": "top"}}), d, (900., 220.));
        assert!(!show(&d, "box").1.contains(RAW));
        for (k, x) in [("expr", "÷1000"), ("show", "pct_total")] {
            d["measures"] = json!([{"agg": "avg", "column": "板厚", k: x}]);
            for v in ["box", "violin"] {
                let (p, note) = show(&d, v);
                assert!(note.contains(RAW) && words(&p).iter().all(|w| !w.0.contains('%')), "{v} {k} {note}");
            }
        }
    }

    /// 75% が、外れ値を除いた最大より大きい箱でも、箱の全部を指せ、ひげを箱の中に引かない。
    #[test]
    fn the_whole_box_can_be_pointed_at() {
        let mut d = spread_of(1);
        let ticks = |d: &Value| {
            let p = drawn(&json!({"visual": "box", "fmt": {}}), d, (400., 220.)).0;
            let Area::Rect(_, y, _, h) = p.zones[0].area else { panic!("箱の指す所") };
            let whisker = |m: &&Mark| matches!(m, Mark::Line { tone: Tone::Axis, .. });
            let fill = p.marks.iter().find_map(|m| if let Mark::Box { y, h, .. } = m { Some((*y, y + h)) } else { None });
            (p.marks.iter().filter(whisker).count(), (y, y + h), fill.expect("箱"))
        };
        assert_eq!(ticks(&d).0, 4);
        d["boxes"][0]["hi"] = json!(3.5);
        let (n, zone, fill) = ticks(&d);
        assert!(n == 2 && zone.0 <= fill.0 + 0.1 && zone.1 >= fill.1 - 0.1, "{n} {zone:?} {fill:?}");
    }

    /// 縦軸の範囲が濃さの点の間より狭くても、バイオリンの形と 25〜75% の棒は残る。
    #[test]
    fn a_violin_stays_in_a_narrow_range() {
        let p = drawn(&json!({"visual": "violin", "fmt": {"ymin": 2.5, "ymax": 3.5}}), &spread_of(1), (400., 220.)).0;
        let area = p.marks.iter().any(|m| matches!(m, Mark::Area { tone: Tone::Raw(_), pts, .. } if pts.len() >= 4));
        assert!(area && p.marks.iter().any(|m| matches!(m, Mark::Box { tone: Tone::Ink, .. })));
    }

    /// 日付をそろえた答え（even）では、この設備に無い日も場所を空けて残す。
    #[test]
    fn an_even_day_keeps_its_place() {
        let mut d = spread_of(3);
        d["boxes"].as_array_mut().unwrap().remove(1);
        let mids = |d: &Value| -> Vec<f32> {
            let p = drawn(&json!({"visual": "box", "fmt": {}}), d, (400., 220.)).0;
            p.zones.iter().filter_map(|z| if let Area::Rect(x, _, w, _) = z.area { Some(x + w / 2.) } else { None }).collect()
        };
        let own = mids(&d);
        d["even"] = json!(true);
        let even = mids(&d);
        assert!(own.len() == 2 && even.len() == 2 && even[0] < own[0] && even[1] > own[1], "{own:?} {even:?}");
        let few = drawn(
            &json!({"visual": "box", "fmt": {}}),
            &{
                d["boxes"] = json!([{"r": ["2026-08-01"]}]);
                d
            },
            (400., 220.),
        )
        .0;
        assert_eq!(few.empty, NO_DAYS);
    }

    /// 並べたヒストグラムには、全部の設備の平均の線と帯を引かない。
    #[test]
    fn a_small_histogram_has_no_shared_mean() {
        let show = |many: bool| drawn(&json!({"visual": "hist", "fmt": {}, "_many": many}), &binned(10.), (400., 260.));
        let line = |p: &Plot| p.zones.iter().any(|z| z.text.starts_with("平均"));
        let ((one, a), (many, b)) = (show(false), show(true));
        assert!(line(&one) && a.contains("平均") && !line(&many) && !b.contains("平均"), "{a} / {b}");
    }

    /// 数値ラベルを付けた箱は、中央値の数が横に入る所まで細くする。それでも入らない大きい数は小数を省き、右の端も出ない。
    #[test]
    fn boxes_slim_down_for_their_numbers() {
        let mut d = spread_of(7);
        for b in d["boxes"].as_array_mut().unwrap() {
            for (k, v) in [("median", 3273.8), ("min", 100.), ("lo", 100.), ("hi", 6000.), ("max", 6000.)] {
                b[k] = json!(v);
            }
            b["out"] = json!([]);
        }
        let said = |w: f32| {
            let (p, note) = drawn(&json!({"visual": "box", "fmt": {"labels": "top"}}), &d, (w, 260.));
            let ws = words(&p);
            assert!(ws.iter().filter(|x| x.0.starts_with("3,27")).all(|x| x.1 + 28. < w), "{w} {ws:?}");
            let n = |t: &str| ws.iter().filter(|x| x.0 == t).count();
            (n("3,273.8"), n("3,274"), note.contains(super::super::NARROW_MID))
        };
        assert_eq!((said(700.), said(480.), said(320.)), ((7, 0, false), (0, 7, false), (0, 0, true)));
    }

    /// 箱ひげ図の縦軸は外れ値まで入れ、横は日付を短く、指した説明は曜日まで。中央値の数が隣の箱に掛かるときは書かず、そう言う。
    #[test]
    fn boxes_reach_their_outliers() {
        for visual in ["box", "violin"] {
            let p = json!({"visual": visual, "fmt": {"labels": "top"}});
            let (few, note) = drawn(&p, &spread_of(3), (500., 260.));
            let ws = words(&few);
            assert!(ws.iter().any(|x| x.0 == "9/1") && ws.iter().any(|x| x.0 == "40"), "{visual} {ws:?}");
            assert!(few.zones.iter().any(|z| z.text.starts_with("2026/09/01(火)（9 件）")), "{visual}");
            assert!(!note.contains(super::super::NARROW_MID), "{note}");
            let (_, note) = drawn(&p, &spread_of(13), (500., 260.));
            assert!(note.contains(super::super::NARROW_MID), "{visual} {note}");
        }
        let reach = |v: &str| drawn(&json!({"visual": v, "fmt": {}}), &spread_of(2), (500., 260.)).0.reach;
        assert_eq!((reach("box"), reach("violin")), (vec![1., 40.], vec![0., 40.]));
    }
}

//! 内訳を見る形: 積み上げ（縦・横・100%）・ドーナツ・ツリーマップ。今の画面の stackChart・donutChart・treemapChart と同じ数。

use super::super::panel::{self, arr, bar_fit, frac_of, s};
use super::super::slice::truthy;
use super::super::tip::{Area, Zone};
use super::super::trend::{self, fr_of, head_fmt, Key};
use super::super::{column, compose, fmt, series};
use super::{leg, notes, pct, At, Draw, Frame, Mark, Plot, Tone, REST};
use serde_json::Value;

/// ダッシュボードで分ける系列の数・一覧の集計表で分ける系列の数（色の見分けられる数）
const MOST: usize = 12;
const MOST_LIST: usize = 8;
/// 内訳が 1 つしか無いとき（積む物が無い）の知らせ
const ONE: &str = "［列］に段を入れると積めます";

/// 積む 1 つ分: 名前・色・列の段の鍵（「その他」は、まとめた列の全部）・値の番号。
/// left … 答えに来なかった列もある「その他」（列の種類が多くて切れた答え）。行の計から cols を引いた残りで数える。
struct Part {
    left: bool,
    name: String,
    color: u32,
    cols: Vec<Vec<String>>,
    j: usize,
}

impl Part {
    fn rest(&self) -> bool {
        self.left || self.cols.len() > 1
    }
    /// 積む高さ（負の値は描けないので 0。まとめた列は、描ける列だけを足す: 正と負を差し引くと、無い数になる）
    fn value(&self, c: &Draw, r: &[String]) -> f64 {
        let own = |k: &Vec<String>| c.value(r, k, self.j).unwrap_or(0.);
        if self.left {
            self.unseen(c, r).max(0.)
        } else {
            self.cols.iter().map(|k| own(k).max(0.)).sum()
        }
    }
    /// 答えに来なかった列の計（行の計から、来た列を引いた残り）
    fn unseen(&self, c: &Draw, r: &[String]) -> f64 {
        c.value(r, &[], self.j).unwrap_or(0.) - self.cols.iter().map(|k| c.value(r, k, self.j).unwrap_or(0.)).sum::<f64>()
    }
}

/// 積む並び。列の段があれば列ごと（most を超える分は「その他」）・無ければ足し上げる値ごと。
/// 一覧の集計表は種類が何百にもなるので、多い順に選ぶ（並びは変えない）。ダッシュボードは並びの頭から（今の画面と同じ）。
/// 列ごとの計（一覧の図だけ。ダッシュボードの図は来た順に選ぶので空）。
fn col_sums(c: &Draw) -> Vec<f64> {
    if !c.list || arr(&c.d["dims"]["cols"]).is_empty() {
        return Vec::new();
    }
    let rows = series::row_leaves(c.d);
    let sum = |b: &column::Bar| rows.iter().map(|r| c.value(r, &b.c, c.j).unwrap_or(0.)).sum();
    column::bars_of(c.p, c.d, c.j).iter().map(sum).collect()
}

/// sums … 一覧の図で大きい列を選ぶための、列ごとの計（無ければ来た順）。
fn parts(c: &Draw, most: usize, sums: &[f64]) -> Vec<Part> {
    let bars = column::bars_of(c.p, c.d, c.j);
    if arr(&c.d["dims"]["cols"]).is_empty() {
        let ms = c.measures();
        let base = trend::ser_colors(c.p, c.d);
        let add: Vec<usize> = (0..ms.len()).filter(|k| super::sums_up(&ms[*k], false)).collect();
        // 選んだ値が足せない物なら、それを描く（黙って別の値を積まない）
        let used = if add.len() > 1 && add.contains(&c.j) { add } else { vec![c.j] };
        let one = |(i, k): (usize, &usize)| {
            let name = series::name(ms, &ms[*k]);
            Part { left: false, color: c.color(&name, base[i % base.len()]), name, cols: vec![Vec::new()], j: *k }
        };
        return used.iter().enumerate().map(one).collect();
    }
    let n = bars.len();
    let mut keep: Vec<usize> = (0..n).collect();
    if n > most {
        if sums.len() == n {
            keep.sort_by(|a, b| sums[*b].total_cmp(&sums[*a]));
        }
        keep.truncate(most);
    }
    let (own, rest): (Vec<_>, Vec<_>) = bars.into_iter().enumerate().partition(|(i, _)| keep.contains(i));
    // 選んだ分だけで色を付け直す（全部の種類で配ると、色が足りずに同じ色が並ぶ）
    let names: Vec<String> = own.iter().map(|b| b.1.name.clone()).collect();
    let colors = trend::col_colors(c.p, c.d, &names, 0);
    let again = c.list && !rest.is_empty();
    let mut out: Vec<Part> = own
        .into_iter()
        .zip(colors)
        .map(|((_, b), k)| Part {
            left: false,
            color: if again || c.many() { c.color(&b.name, k) } else { b.color },
            name: b.name,
            cols: vec![b.c],
            j: c.j,
        })
        .collect();
    let kinds = c.d["truncated"]["cols"].as_u64().unwrap_or(0) as usize;
    if kinds > n && c.adds() {
        // 答えの列は先頭の種類だけ。来た列だけを足すと、棒の計が隣の表の総計と合わない
        let cols = out.iter().map(|q| q.cols[0].clone()).collect();
        out.push(Part { left: true, name: format!("その他（{}）", kinds - out.len()), color: REST, cols, j: c.j });
    } else if rest.len() == 1 {
        out.extend(rest.into_iter().map(|(_, b)| Part { left: false, name: b.name, color: REST, cols: vec![b.c], j: c.j }));
    } else if !rest.is_empty() {
        out.push(Part {
            left: false,
            name: format!("その他（{}）", rest.len()),
            color: REST,
            cols: rest.into_iter().map(|b| b.1.c).collect(),
            j: c.j,
        });
    }
    out
}

/// 積む並びと凡例を決める。一覧の集計表は、名が凡例に入りきらないなら「その他」へ寄せる（「ほか 4」の色が何か分からない）。
fn stacked(c: &mut Draw) -> (Vec<Part>, &'static str) {
    let mut most = if c.list { MOST_LIST } else { MOST };
    // 列ごとの計は 1 回だけ数える（凡例に入るまで、色の数を減らして組み直すので）
    let sums = col_sums(c);
    loop {
        let ps = parts(c, most, &sums);
        // 低い図でも 1 段は出す（どの色が何か分からない。色だけでは見分けられない）
        let all = c.legend_from(if ps.len() > 1 { ps.iter().map(|q| leg(&q.name, q.color)).collect() } else { Vec::new() }, 90.);
        if all || !c.list || most <= 2 {
            let told = ps.len() < 2 || s(&c.p["fmt"], "legend") == "none" || (all && !c.out.legend.is_empty());
            return (ps, if told { "" } else { super::HINT });
        }
        most = (most.min(ps.len() - 1) - 1).max(2); // 2 つは残す（全部が「その他」の 1 色になった）
    }
}

/// 列の種類が多くて切れた答えから選んだ「多い順」の範囲（来なかった種類に、もっと多い物があるかもしれない）。
fn chosen_from(c: &Draw, ps: &[Part]) -> String {
    let n = series::col_leaves(c.d).len();
    if c.list && ps.iter().any(|q| q.left) && ps.len() <= n {
        format!("色分けは、並びの先頭 {n} 種類から多い順")
    } else {
        String::new()
    }
}

/// 1 本の積み上げ: 名前・行の鍵・積む値・計。
struct Pile {
    who: String,
    key: Vec<String>,
    vals: Vec<f64>,
    sum: f64,
}

fn piles(c: &Draw, rows: &[Vec<String>], ps: &[Part]) -> Vec<Pile> {
    let one = |r: &Vec<String>| {
        let vals: Vec<f64> = ps.iter().map(|q| q.value(c, r)).collect();
        Pile { who: series::leaf_name(c.d, r, 0), key: r.clone(), sum: vals.iter().sum(), vals }
    };
    rows.iter().map(one).collect()
}

/// 積んだ数が表と違うわけ（重なりを含むロット数・描けない負の値）。
fn untold(c: &Draw, rows: &[Vec<String>], ks: &[Pile], ps: &[Part]) -> String {
    let m = &c.measures()[c.j];
    let over = |k: &Pile| c.value(&k.key, &[], c.j).is_some_and(|w| k.sum > w + 0.5);
    let laps = s(m, "agg") == "lots" && c.adds() && ps.iter().all(|q| q.j == c.j) && ks.iter().any(over);
    let lots = s(m, "agg") == "lots"; // ロット数の負の残りは、重なりの分
    let below = |q: &Part| {
        rows.iter().any(|r| {
            (q.left && !lots && q.unseen(c, r) < -1e-6) || (!q.left && q.cols.iter().any(|k| c.value(r, k, q.j).is_some_and(|v| v < 0.)))
        })
    };
    let left = s(m, "agg") == "lots" && ps.iter().any(|q| q.left);
    notes(&[
        if ps.iter().any(|q| q.j != ps[0].j) { super::MIXED } else { "" },
        if laps { super::LAPS } else { "" },
        if left { super::LEFT_LOTS } else { "" },
        if ps.iter().any(below) { super::MINUS } else { "" },
    ])
}

impl Pile {
    fn title(&self, q: &Part, v: f64) -> String {
        format!("{} / {}: {}（{}・計 {}）", self.who, q.name, fmt::num(v), pct(v / self.sum), fmt::num(self.sum))
    }
    /// 押すと開く明細（「その他」は 1 つの列でないので開かない）
    fn key(&self, q: &Part) -> Option<Key> {
        (!q.rest()).then(|| Key { r: self.key.clone(), c: q.cols[0].clone(), m: q.j })
    }
}

/// 割合の書き方: 描く字がどれも入れば小数 1 桁、1 つでも入らなければ全部を整数に（1 枚の図に 15.3% と 12% が混ざると、細かさを比べられない）。
/// room … その割合の分の、字に使える幅（低くて書けなければ None）。
fn share_text(c: &Draw, ks: &[Pile], room: impl Fn(f64) -> Option<f32>) -> fn(f64) -> String {
    let short = |v: f64| format!("{}%", (v * 100.).round());
    let mut all = ks.iter().flat_map(|k| k.vals.iter().filter(|v| **v > 0.).map(move |v| v / k.sum));
    // 整数でも入らない細い分は書かないので、決めるのに使わない
    let spoils = |p: f64| room(p).is_some_and(|w| !c.holds(&pct(p), w) && c.holds(&short(p), w));
    if all.any(spoils) {
        |v| format!("{}%", (v * 100.).round())
    } else {
        pct
    }
}

/// 積んだ 1 つの数の札（違う値を積むときは、その値の書式と単位で）。
fn tag_of(c: &Draw, q: &Part, v: f64) -> String {
    if q.j == c.j {
        c.lf.tag(v)
    } else {
        panel::label_fmt(&c.p["fmt"], &c.measures()[q.j]).tag(v)
    }
}

/// 頼んだ数値ラベルに書けない物があるときに言う（黙って抜けると、数の無い棒が 0 に見える）。
fn unwritten(c: &Draw, asked: usize, wrote: usize) -> &'static str {
    // 並べた小さな図は、頼んだとき（棒の中にも書く）だけ言う
    if wrote < asked && (c.inside || c.p["_many"] != true) {
        super::NARROW
    } else {
        ""
    }
}

/// 重ならない分だけ選ぶ（大きい値から。置く区間は真ん中と幅）。
fn apart(cands: &[(f32, f32, f64)]) -> Vec<bool> {
    let mut ord: Vec<usize> = (0..cands.len()).collect();
    ord.sort_by(|a, b| cands[*b].2.total_cmp(&cands[*a].2));
    let mut on = vec![false; cands.len()];
    for i in ord {
        let hit = |k: usize| (cands[k].0 - cands[i].0).abs() < (cands[k].1 + cands[i].1) / 2. + 3.;
        on[i] = !(0..cands.len()).any(|k| on[k] && hit(k));
    }
    on
}

fn percent_ticks(fr: &[f32]) -> Vec<(f32, String)> {
    fr.iter().map(|f| (*f, format!("{}%", (f * 100.).round()))).collect()
}

/// 積んだ高さのいちばん大きい所（設備ごとに並べる図の目盛りをそろえるのに使う。1 つの値だけの最大で切ると、どの棒も同じ高さになる）。
pub fn pile_top(p: &Value, d: &Value) -> f64 {
    let c = Draw::new(p, d, (0., 0.), &|_, _, _| 0.);
    if c.measures().is_empty() || no_pile(&c).is_some() {
        return 0.;
    }
    let ps = parts(&c, MOST, &col_sums(&c));
    piles(&c, &series::row_leaves(d), &ps).iter().map(|k| k.sum).fold(0., f64::max)
}

/// 色で分ける種類の名前（積む形は列の種類か値・割合の形は行。段が 2 つ以上のツリーマップは 1 段目）。
pub fn kinds(p: &Value, d: &Value) -> Vec<String> {
    let c = Draw::new(p, d, (0., 0.), &|_, _, _| 0.);
    if c.measures().is_empty() {
        return Vec::new();
    }
    let rows = |n: usize| -> Vec<String> { series::row_leaves(d).iter().map(|r| series::leaf_name(d, &r[..n.min(r.len())], 0)).collect() };
    match s(p, "visual") {
        "donut" => rows(usize::MAX),
        "treemap" => rows(if c.d["dims"]["rows"].as_array().is_some_and(|x| x.len() > 1) { 1 } else { usize::MAX }),
        "stack" | "stack100" | "hstack" | "hstack100" => {
            parts(&c, MOST, &col_sums(&c)).into_iter().filter(|q| q.color != REST).map(|q| q.name).collect()
        }
        "sankey" => super::flow::sources(&c),
        _ => Vec::new(),
    }
}

/// 列の段で積めないわけ（平均などを積むと、棒の高さが何の数でもなくなる）。
fn no_pile(c: &Draw) -> Option<String> {
    (!arr(&c.d["dims"]["cols"]).is_empty() && !c.adds()).then(|| no_share(c, "積み上げ"))
}

/// 積み上げ（縦）。share … 100% にそろえる。
pub(super) fn stack(mut c: Draw, share: bool) -> (Plot, String) {
    if let Some(why) = no_pile(&c) {
        return c.none(&why);
    }
    let fit = (((c.w - 54.) / 26.).floor() as usize).max(2);
    let (rows, cut) = series::fit_rows(c.p, c.d, fit);
    let (ps, hint) = stacked(&mut c);
    let ks = piles(&c, &rows, &ps);
    let tops: Vec<f64> = ks.iter().map(|k| k.sum).collect();
    let (lo, max) = if share { (0., 1.) } else { c.range(tops.iter().copied().fold(0., f64::max), tops.iter().all(|v| v.fract() == 0.)) };
    let names: Vec<String> = rows.iter().map(|r| series::cat_name(c.d, r, s(&c.p["fmt"], "xdate"))).collect();
    let (x0, x1, y0) = (44., c.w - 10., if c.top { 22. } else { 12. });
    let (x0, ca) = c.roomy_axis(&names, x0, x1);
    let f = Frame { x0, x1, y0, y1: c.h - c.below(&ca) };
    let ticks = if share {
        percent_ticks(fr_of(f.ih(), 0.))
    } else {
        Draw::steps(f.ih(), (lo, max), trend::whole_top(tops.iter().copied(), max, lo))
            .iter()
            .map(|k| (*k, head_fmt(&c.nf, lo, max, *k)))
            .collect()
    };
    c.y_axis(&f, &ticks);
    let gw = f.iw() / rows.len().max(1) as f32;
    let bw = (gw * 0.72).clamp(4., 56.);
    let y = |v: f64| f.y1 - f.ih() * frac_of(v, lo, max);
    let (mut words, mut sums) = (Vec::new(), Vec::new());
    let (mut asked, mut wrote, mut past) = (0usize, 0usize, "");
    let say = share_text(&c, &ks, |p| (f.ih() * p as f32 >= 13.).then_some(bw));
    let inside = c.inside || (share && c.top);
    for (i, k) in ks.iter().enumerate() {
        let (cx, mut base) = (f.x0 + gw * (i as f32 + 0.5), 0.);
        for (q, v) in ps.iter().zip(&k.vals).filter(|x| *x.1 > 0.) {
            let part = if share { v / k.sum } else { *v };
            let (a, b) = (y(base + part), y(base));
            c.bar((cx - bw / 2., a, bw, b - a), q.color, 0.9, k.key(q), k.title(q, *v));
            let t = if share { say(part) } else { tag_of(&c, q, *v) };
            asked += usize::from(inside);
            // 切れ目の掛かる一番下の段は、数が読めないので書かない
            let torn = lo > 0. && b >= f.y1 - 1. && b - a < 40.;
            if inside && !torn && b - a >= 13. && c.holds(&t, bw) {
                wrote += 1;
                words.push((t, (cx, (a + b) / 2. + 4.), bw, super::on(q.color)));
            }
            base += part;
        }
        if c.top && !share && k.sum > 0. {
            let t = c.lf.tag(k.sum);
            sums.push((c.wide(&t, c.fs, true) + 2., t, cx, y(k.sum) - 4., k.sum));
        }
        if lo > 0. && f.y1 - y(k.sum) > 24. {
            c.tear((cx, f.y1 - 10.), bw / 2., false);
        }
        if !share && super::beyond(k.sum, max) {
            past = super::PAST;
            c.tear((cx, f.y0 + 10.), bw / 2., false);
        }
    }
    let clear = apart(&sums.iter().map(|x| (x.2, x.0, x.4)).collect::<Vec<_>>());
    // 隣と重なって書けない計も、棒を指すと出る（説明の字に計を入れてある）
    asked += clear.len();
    wrote += clear.iter().filter(|x| **x).count();
    words.extend(sums.into_iter().zip(clear).filter(|x| x.1).map(|((w, t, x, y, _), _)| (t, (x, y), w, Tone::Value)));
    c.cats(&f, &ca);
    if !share {
        c.refs(&f, y, &[]);
    }
    words.into_iter().for_each(|(t, at, w, tone)| {
        c.word(t, at, w, At::Middle, tone);
    });
    let low = if lo > 0. { super::LOW } else { "" };
    let from = chosen_from(&c, &ps);
    let (untold, unwritten) = (untold(&c, &rows, &ks, &ps), unwritten(&c, asked, wrote));
    (c.out, notes(&[&cut, if ps.len() < 2 { ONE } else { "" }, &from, &untold, past, low, hint, unwritten]))
}

/// 横の積み上げ（名前が長い・項目が多いとき）。
pub(super) fn hstack(mut c: Draw, share: bool) -> (Plot, String) {
    if let Some(why) = no_pile(&c) {
        return c.none(&why);
    }
    let (rows, cut) = series::fit_rows(c.p, c.d, bar_fit(c.h, 1).min(column::MAX_ROWS));
    let (ps, hint) = stacked(&mut c);
    let ks = piles(&c, &rows, &ps);
    let most = ks.iter().map(|k| k.sum).fold(0., f64::max);
    let (lo, max) = if share { (0., 1.) } else { c.range(most, ks.iter().all(|k| k.sum.fract() == 0.)) };
    let names: Vec<String> = rows.iter().map(|r| series::cat_name(c.d, r, s(&c.p["fmt"], "xdate"))).collect();
    let longest = names.iter().map(|t| c.wide(t, c.fs, false)).fold(0., f32::max);
    let sums: Vec<String> = ks.iter().map(|k| if share || k.sum <= 0. { String::new() } else { c.lf.tag(k.sum) }).collect();
    let room = sums.iter().map(|t| c.wide(t, c.fs, true)).fold(0., f32::max);
    let band = if !share && !arr(&c.p["fmt"]["refs"]).is_empty() { panel::REF_BAND } else { 0. };
    let x0 = (longest + 16.).min(c.w * 0.4).max(44.).round();
    let f = Frame { x0, x1: c.w - if share { 14. } else { (room + 10.).max(14.) }, y0: 4. + band, y1: c.h - 20. };
    let steps = match f.iw() {
        w if w >= 220. => 110.,
        w if w >= 110. => 54.,
        _ => 0.,
    };
    let ticks: Vec<(f32, String)> = if share {
        percent_ticks(fr_of(steps, 0.))
    } else {
        Draw::steps(steps, (lo, max), trend::whole_top(ks.iter().map(|k| k.sum), max, lo))
            .iter()
            .map(|k| (*k, head_fmt(&c.nf, lo, max, *k)))
            .collect()
    };
    c.x_axis(&f, &ticks);
    let rh = f.ih() / rows.len().max(1) as f32;
    // 割合を頼まれて、あと少しで字が入るなら、棒を太くする
    let least = if rh >= 14.5 && (c.inside || (share && c.top)) { 12. } else { 3. };
    let bh = (rh * 0.7).clamp(least, 44.);
    let x = |v: f64| f.x0 + f.iw() * frac_of(v, lo, max);
    let mut words = Vec::new();
    let (mut asked, mut wrote, mut past) = (0usize, 0usize, "");
    let say = share_text(&c, &ks, |p| (bh >= 12.).then_some(f.iw() * p as f32 - 4.));
    let inside = c.inside || (share && c.top);
    for (i, k) in ks.iter().enumerate() {
        let (cy, mut base) = (f.y0 + rh * (i as f32 + 0.5), 0.);
        let name = c.fit(&names[i], f.x0 - 10., c.fs, false);
        c.word(name, (f.x0 - 8., cy + 4.), f.x0 - 10., At::End, Tone::Axis);
        for (q, v) in ps.iter().zip(&k.vals).filter(|x| *x.1 > 0.) {
            let part = if share { v / k.sum } else { *v };
            let (a, b) = (x(base), x(base + part));
            c.bar((a, cy - bh / 2., b - a, bh), q.color, 0.9, k.key(q), k.title(q, *v));
            let t = if share { say(part) } else { tag_of(&c, q, *v) };
            asked += usize::from(inside);
            let torn = if lo > 0. && a <= f.x0 + 1. { 34. } else { 4. };
            if inside && bh >= 12. && c.holds(&t, b - a - torn) {
                wrote += 1;
                words.push((t, ((a + b) / 2., cy + 4.), b - a, At::Middle, super::on(q.color)));
            }
            base += part;
        }
        if !sums[i].is_empty() && (c.top || ps.len() > 1) {
            words.push((sums[i].clone(), (x(k.sum) + 5., cy + 4.), room + 2., At::Start, if c.top { Tone::Value } else { Tone::Axis }));
        }
        if lo > 0. && x(k.sum) - f.x0 > 24. {
            c.tear((f.x0 + 10., cy), bh / 2., true);
        }
        if !share && super::beyond(k.sum, max) {
            past = super::PAST;
            c.tear((f.x1 - 10., cy), bh / 2., true);
        }
    }
    c.line(vec![(f.x0, f.y0), (f.x0, f.y1)], Tone::Base, 1.);
    if !share {
        c.vrefs(&f, x);
    }
    words.into_iter().for_each(|(t, at, w, al, tone)| {
        c.word(t, at, w, al, tone);
    });
    let low = if lo > 0. { super::LOW } else { "" };
    let from = chosen_from(&c, &ps);
    let (untold, unwritten) = (untold(&c, &rows, &ks, &ps), unwritten(&c, asked, wrote));
    (c.out, notes(&[&cut, if ps.len() < 2 { ONE } else { "" }, &from, &untold, past, low, hint, unwritten]))
}

/// 割合の 1 つ: 名前・値・色・明細の鍵（「その他」は無し）。
struct Slice {
    name: String,
    /// 図の中の名前（日付は 9/20 の短い形）
    tag: String,
    v: f64,
    /// 中の項目の数（1 つの項目は 1）
    n: usize,
    color: u32,
    key: Option<Key>,
}

/// 分けた項目・計・行を外した知らせ・計が表と違うわけ。
struct Shares {
    xs: Vec<Slice>,
    total: f64,
    cut: String,
    untold: String,
}

/// 足して全体にならない値を、内訳の形で描かないわけ。
pub(super) fn no_share(c: &Draw, shape: &str) -> String {
    let m = &c.measures()[c.j];
    if let Some(per) = super::per_name(m) {
        format!("{shape}（内訳）は、「{per}」で割った値では描けません（足しても全体になりません）。")
    } else if series::ADDITIVE.contains(&s(m, "agg")) {
        format!("{shape}（内訳）は、表し方「{}」の値では描けません（足しても全体になりません）。", compose::show_name(s(m, "show")))
    } else if s(m, "role") == "calc" {
        format!("{shape}は、計算（率・差など）の「{}」を描けません。時系列・折れ線・縦棒などを選んでください。", s(m, "name"))
    } else {
        format!("{shape}（内訳）は、足し上げる値（件数・ロット数・合計）で描けます。平均・最小・最大は割合にできません。")
    }
}

/// 全体を割合で分ける形（ドーナツ・ツリーマップ）の項目: 全部の行を大きい順に、most を超える分は「その他」へ（割合の計は、いつも全体の 100%）。
/// need … 1 つ分の要る広さ（名前が入らない小さい四角が並ばないように、これより狭い分も「その他」へ。0 なら数だけで決める）。
/// 上位 n を決めた図は、その n 行で分ける。depth … 行の何段目までで分けるか。Err は描けないわけ。
fn slices(c: &Draw, most: usize, need: f64, shape: &str, depth: usize) -> Result<Shares, String> {
    if !c.adds() {
        return Err(no_share(c, shape));
    }
    let (leaves, cut) = series::fit_rows(c.p, c.d, usize::MAX);
    let came = leaves.len();
    let rows = merged(leaves, depth);
    // 色は、一覧の集計表では行の並びの順に配る（積み上げの列と同じ順。形を替えても、同じ種類は同じ色）。ダッシュボードは大きい順（今の画面と同じ）
    let seat: Vec<Vec<String>> = if c.list { rows.iter().map(|x| x.0.clone()).collect() } else { Vec::new() };
    // 段を上げた分は、答えの中のその段の小計（ロット数は、葉を足すと重なりが入る）。上位 n の図は、その n 行の計
    let top = c.p["top"].as_u64().unwrap_or(0) > 0;
    let leaf = |r: &Vec<String>| c.value(r, &[], c.j);
    let sum_of = |ls: &[Vec<String>]| ls.iter().filter_map(leaf).sum::<f64>();
    let mut xs: Vec<(String, f64, Vec<String>)> = rows
        .into_iter()
        .map(|(r, ls)| (series::leaf_name(c.d, &r, 0), leaf(&r).filter(|_| !top).unwrap_or_else(|| sum_of(&ls)), r))
        .collect();
    let minus = xs.iter().any(|x| x.1 < 0.);
    xs.retain(|x| x.1 > 0.);
    if xs.is_empty() {
        return Err("割合にできる値（0 より大きい値）がありません。".into());
    }
    xs.sort_by(|a, b| b.1.total_cmp(&a.1));
    let sum: f64 = xs.iter().map(|x| x.1).sum();
    let unseen = c.unseen(came, sum, false);
    let total = sum + unseen.map_or(0., |x| x.0);
    let room = f64::from(c.out.w * c.out.h) / total;
    let fit = xs.iter().take_while(|x| x.1 * room >= need).count();
    if fit == 0 {
        return Err(too_small(shape));
    }
    let most = most.min(fit + 1);
    let rest = if xs.len() > most || unseen.is_some() { xs.split_off((most - 1).min(xs.len())) } else { Vec::new() };
    let named = series::row_colors(c.p, c.d);
    let base = trend::ser_colors(c.p, c.d);
    let own = |i: usize, name: &str| {
        let by = named.as_ref().and_then(|l| l.iter().find(|x| x.0 == name)).map(|x| x.1);
        c.color(name, by.unwrap_or(base[i % base.len()]))
    };
    let xd = s(&c.p["fmt"], "xdate");
    // 色の数より行が多いときは、大きい順に配る（大きい物どうしが同じ色にならない）
    let turn = |i: usize, r: &[String]| if seat.len() > base.len() { i } else { seat.iter().position(|x| x == r).unwrap_or(i) };
    let mut out: Vec<Slice> = xs
        .into_iter()
        .enumerate()
        .map(|(i, (name, v, r))| Slice {
            color: own(turn(i, &r), &name),
            tag: if need > 0. { series::short_leaf(c.d, &r, 0, xd) } else { super::rank::short_name(c, &r) },
            name,
            v,
            n: 1,
            key: Some(Key { r, c: Vec::new(), m: c.j }),
        })
        .collect();
    let (more, kinds) = unseen.unwrap_or((0., 0));
    if rest.len() + kinds > 0 {
        let mut left = Slice::rest(rest.iter().map(|x| x.1).sum::<f64>() + more, rest.len() + kinds, c.h < 150.);
        // 段を上げた図では、来なかった分がまとめた段で何種類かは分からない（葉の数を足すと多く出る）
        if kinds > 0 && depth < arr(&c.d["dims"]["rows"]).len() {
            (left.name, left.tag) = ("その他".into(), "その他".into());
        }
        out.push(left);
    }
    let untold = notes(&[&c.untold(total, minus, came), &c.picked()]);
    Ok(Shares { xs: out, total, cut, untold })
}

fn too_small(shape: &str) -> String {
    format!("{shape}は、1 つずつが小さすぎて描けません。上位だけに絞るか、段を粗くしてください。")
}

/// 行の葉を、頭の depth 段でまとめる（並びは初めて出た順）。
fn merged(leaves: Vec<Vec<String>>, depth: usize) -> Vec<(Vec<String>, Vec<Vec<String>>)> {
    let mut seats: std::collections::HashMap<Vec<String>, usize> = Default::default();
    let mut out: Vec<(Vec<String>, Vec<Vec<String>>)> = Vec::new();
    for r in leaves {
        let head = r[..depth.min(r.len())].to_vec();
        let i = *seats.entry(head.clone()).or_insert(out.len());
        if i == out.len() {
            out.push((head, Vec::new()));
        }
        out[i].1.push(r);
    }
    out
}

/// まとめた「その他」が全体に占める割合。
fn rest_share(xs: &[Slice], total: f64) -> f64 {
    xs.last().filter(|x| x.key.is_none()).map_or(0., |x| x.v / total)
}

impl Slice {
    /// まとめた「その他」（n … 中の項目の数。short … 図の字は件数を省く）
    fn rest(v: f64, n: usize, short: bool) -> Slice {
        let name = format!("その他（{n} 件）");
        Slice { tag: if short { "その他".into() } else { name.clone() }, name, v, n, color: REST, key: None }
    }
    /// 件数の分かる短い書き方
    fn counted(&self) -> String {
        format!("その他（{}）", self.n)
    }
    fn title(&self, total: f64) -> String {
        format!("{}: {}（{}）", self.name, fmt::num(self.v), pct(self.v / total))
    }
}

/// ドーナツの右の一覧の、いちばん狭い幅と 1 行の高さ
const LIST_W: f32 = 150.;
const ROW_H: f32 = 17.;

/// ドーナツ: 大きい順に 9 つと「その他」。真ん中に合計・右に名前と数の一覧。
pub(super) fn donut(mut c: Draw) -> (Plot, String) {
    // 右の一覧に名前の入る数まで分け、残りは「その他」1 つに（色だけで名前の無い分が輪に並ばないように）
    let fit = ((c.h / ROW_H).floor() as usize).clamp(2, 10);
    let Shares { xs, total, cut, untold } = match slices(&c, fit, 0., "ドーナツ", usize::MAX) {
        Ok(x) => x,
        Err(e) => return c.none(&e),
    };
    // 輪は、右の一覧の分を先に空けて決める（狭いパネルで一覧が消えると、どの色が何か分からない）
    let fs = 12.;
    let wide = |c: &Draw, f: &dyn Fn(&Slice) -> String, b: bool| xs.iter().map(|x| c.wide(&f(x), fs, b)).fold(0., f32::max).ceil();
    let (vw, pw) = (wide(&c, &|x| fmt::num(x.v), true) + 2., wide(&c, &|x| pct(x.v / total), false) + 2.);
    let nw = wide(&c, &|x| if x.key.is_some() { x.tag.clone() } else { x.counted() }, false) + 2.;
    // 狭い図（設備ごとに並べたときなど）は、数を省いて名前と割合だけにする（数は指すと出る）
    let slim = c.w < LIST_W + 90.; // 並べた図のどれも同じ形・同じ大きさの輪になるよう、項目の長さでなく幅だけで決める
    let full = if slim || truthy(&c.p["_many"]) { c.w * 0.62 - 24. } else { 18. + nw + 14. + vw + 10. + pw };
    let list = !slim || (c.w >= 180. && c.h >= ROW_H * 3.);
    let need = if list { full.min((c.w * 0.62).max(LIST_W)) + 24. } else { 0. };
    let r = (c.h / 2. - 6.).min((c.w - need) / 2. - 8.).clamp(20., if c.list { 230. } else { 160. });
    let lw = full.min(c.w - r * 2. - 40.);
    let left = if list { ((c.w - r * 2. - 24. - lw) / 2.).max(4.) } else { c.w / 2. - r };
    let (cx, cy, r0) = (left + r, c.h / 2., r * 0.58);
    let mut a = -std::f32::consts::FRAC_PI_2;
    let mut tags = Vec::new();
    for x in &xs {
        let da = (x.v / total) as f32 * std::f32::consts::TAU;
        let n = (da / 0.05).ceil().max(1.) as usize;
        let at = |rad: f32, k: usize| {
            let t = a + da * k as f32 / n as f32;
            (cx + rad * t.cos(), cy + rad * t.sin())
        };
        let pts: Vec<_> = (0..=n).map(|k| at(r, k)).chain((0..=n).rev().map(|k| at(r0, k))).collect();
        let mut z = Zone::new(Area::Poly(pts.clone()), x.title(total));
        z.key.clone_from(&x.key);
        c.out.zones.push(z);
        c.out.marks.push(Mark::Area { pts, tone: Tone::Raw(x.color), op: 1. });
        // 隣の色との境（1 つだけなら引かない）
        if xs.len() > 1 {
            c.line(vec![at(r0, 0), at(r, 0)], Tone::Surface, 1.5);
        }
        let t = pct(x.v / total);
        let (mid, rr) = (a + da / 2., (r + r0) / 2.);
        if da * rr >= c.wide(&t, c.fs, true) + 4. && r - r0 >= c.wide(&t, c.fs, true) {
            tags.push((t, (cx + rr * mid.cos(), cy + rr * mid.sin() + 4.), super::on(x.color)));
        }
        a += da;
    }
    for (t, at, tone) in tags {
        c.word(t, at, r - r0 + 8., At::Middle, tone);
    }
    // 真ん中: 合計の数と、何の計か
    let hole = r0 * 2. - 10.;
    let sum = c.nf.tag(total);
    let big = [20., 17., 14., 12.].into_iter().find(|z| c.wide(&sum, *z, true) <= hole).unwrap_or(11.);
    let under = r0 >= 24.;
    c.word(sum, (cx, if under { cy - 1. } else { cy + 4. }), hole, At::Middle, Tone::Ink).fs = big;
    if under {
        let w = hole - 8.;
        // 小さい輪で名前が「ロ…」になるときは「計」だけ（何の計かは、パネルの題と説明に出る）
        let whole = c.meas_name();
        let name = c.fit(&whole, w - c.wide("の計", c.fs, false), c.fs, false);
        let say = if name != whole && name.chars().count() < 5 { "計".into() } else { format!("{name}の計") };
        c.word(say, (cx, cy + 15.), w, At::Middle, Tone::Axis);
    }
    let mut hint = "";
    if list {
        let rh = (c.h / xs.len() as f32).clamp(ROW_H, 24.);
        let top = (c.h - rh * xs.len() as f32) / 2.;
        let (x0, x1) = (left + r * 2. + 24., left + r * 2. + 24. + lw);
        for (i, x) in xs.iter().enumerate() {
            let y = top + rh * i as f32;
            c.out.marks.push(Mark::Box {
                x: x0 - 4.,
                y,
                w: x1 - x0 + 8.,
                h: rh,
                r: 4.,
                tone: Tone::Surface,
                op: 0.,
                key: x.key.clone(),
                title: x.title(total),
                styled: false,
            });
            c.out.zones.push(Zone::new(Area::Rect(x0 - 4., y, x1 - x0 + 8., rh), x.title(total)));
            c.swatch((x0, y + rh / 2. - 5.), x.color);
            let base = y + rh / 2. + 4.5;
            let w = lw - 18. - 10. - pw - if slim { 0. } else { 4. + vw + 10. };
            let w = if slim { w } else { w + 10. };
            // まとめた「その他」は、中の件数も分かる書き方で
            let more = [x.name.clone(), x.counted()];
            let more = more.into_iter().find(|t| x.key.is_none() && c.wide(t, fs, false) <= w);
            let name = more.unwrap_or_else(|| c.fit(&x.tag, w, fs, false));
            c.word(name, (x0 + 18., base), w + 2., At::Start, Tone::Ink).plain(fs);
            if !slim {
                c.word(fmt::num(x.v), (x1 - pw - 10., base), vw, At::End, Tone::Value).fs = fs;
            }
            c.word(pct(x.v / total), (x1, base), pw, At::End, Tone::Axis).fs = fs;
        }
    } else {
        hint = "名前と数は、輪を指すと出ます";
    }
    (c.out, notes(&[&cut, hint, &untold]))
}

/// ツリーマップの四角の数の上限（超える分は「その他」）
const TILES: usize = 60;

/// 四角のねらう横長の比（字は横に長いので、少し横長から試す。縦に細い四角には名前が入らない）。
const TILE_WIDE: [f32; 4] = [1.3, 1., 1.7, 2.2];

/// 横長の比をねらって並べる（横を縮めた所に並べ、広げて戻す）。
fn tiles(areas: &[f32], w: f32, h: f32, wide: f32) -> Vec<(f32, f32, f32, f32)> {
    let small: Vec<f32> = areas.iter().map(|a| a / wide).collect();
    squares(&small, w / wide, h).into_iter().map(|(x, y, w, h)| (x * wide, y, w * wide, h)).collect()
}

/// 縦横の比がいちばん正方形に近くなる並べ方（短い辺に沿って、比が悪くならない間は同じ列に積む）。面積 → 四角。
fn squares(areas: &[f32], w: f32, h: f32) -> Vec<(f32, f32, f32, f32)> {
    let worst = |row: &[f32], side: f32| {
        let s2 = row.iter().sum::<f32>().powi(2);
        row.iter().map(|a| (side * side * a / s2).max(s2 / (side * side * a))).fold(0., f32::max)
    };
    let (mut x, mut y, mut w, mut h) = (0., 0., w, h);
    let (mut out, mut i) = (Vec::new(), 0);
    while i < areas.len() {
        let side = w.min(h);
        let mut k = i + 1;
        while k < areas.len() && worst(&areas[i..=k], side) <= worst(&areas[i..k], side) {
            k += 1;
        }
        let row = &areas[i..k];
        let thick = row.iter().sum::<f32>() / side;
        let mut off = 0.;
        for a in row {
            let len = a / thick;
            out.push(if w >= h { (x, y + off, thick, len) } else { (x + off, y, len, thick) });
            off += len;
        }
        if w >= h {
            (x, w) = (x + thick, w - thick);
        } else {
            (y, h) = (y + thick, h - thick);
        }
        i = k;
    }
    out
}

/// 段の札をつないだ名前（「生産 / A3004 / 箔地」）を、幅に入るように段の切れ目で折る。1 つの段だけで幅を超える仮名・漢字の名前は、
/// 字の間でも折る（英数の番号は、途中で折ると別の番号に読めるので折らない）。
fn by_level(c: &Draw, name: &str, room: f32, fs: f32, split: bool) -> Vec<String> {
    let wide = |t: &str| c.wide(t, fs, true) > room;
    let mut out: Vec<String> = Vec::new();
    for part in name.split(" / ") {
        match out.last_mut() {
            Some(t) if !wide(&format!("{t} / {part}")) => *t = format!("{t} / {part}"),
            _ if split && wide(part) && !part.chars().any(|k| k.is_ascii()) => {
                // どの行も同じくらいの長さに。3 字より短くなる折り方はしない（「一般用／材」「その／他」と 1 字だけ落ちて読みにくい）
                let ks: Vec<char> = part.chars().collect();
                let lines = (2..=ks.len() / 3).find(|n| ks.chunks(ks.len().div_ceil(*n)).all(|t| !wide(&String::from_iter(t))));
                match lines {
                    Some(n) => out.extend(ks.chunks(ks.len().div_ceil(n)).map(String::from_iter)),
                    None => out.push(part.into()),
                }
            }
            _ => out.push(part.into()),
        }
    }
    out
}

/// ツリーマップの四角 1 つに要る広さ（名前と数が入る。段が 1 つなら字が短い）
const TILE_NEED: f64 = 900.;
const TILE_NEED_LEVELS: f64 = 2000.;

/// 1 段目の名前の、色を配る順（一覧の集計表は行の並び・ダッシュボードは大きい順。1 段だけの図と同じ）。描いた四角でなく答えの全部で決めるので、
/// 図の大きさで色が替わらない。
fn seats(c: &Draw) -> Vec<String> {
    let mut all: Vec<Vec<String>> = merged(series::fit_rows(c.p, c.d, usize::MAX).0, 1).into_iter().map(|x| x.0).collect();
    // 色の数より多いときは、どちらも大きい順（大きい物どうしが同じ色にならない）
    if !c.list || all.len() > trend::ser_colors(c.p, c.d).len() {
        let v = |r: &Vec<String>| c.value(r, &[], c.j).unwrap_or(0.);
        all.sort_by(|a, b| v(b).total_cmp(&v(a)));
    }
    all.into_iter().filter_map(|mut r| r.pop()).collect()
}

/// 段が 2 つ以上のとき、1 段目が同じ物をまとめた並び（色と、中の項目の番号）と凡例。名前が凡例に全部入るときだけ（入らなければ None）。
fn families(c: &mut Draw, xs: &[Slice], seats: &[String]) -> Option<Vec<(u32, Vec<usize>)>> {
    let first = |x: &Slice| x.key.as_ref().map(|k| k.r[0].clone());
    if !xs[0].key.as_ref().is_some_and(|k| k.r.len() > 1) {
        return None;
    }
    let mut fams: Vec<(Option<String>, f64, Vec<usize>)> = Vec::new();
    for (i, x) in xs.iter().enumerate() {
        let who = first(x);
        match fams.iter_mut().find(|f| f.0 == who) {
            Some(f) => (f.1, f.2) = (f.1 + x.v, [f.2.as_slice(), &[i]].concat()),
            None => fams.push((who, x.v, vec![i])),
        }
    }
    let base = trend::ser_colors(c.p, c.d);
    let own = fams.iter().filter(|f| f.0.is_some()).count();
    if fams.len() < 2 || own > base.len() {
        return None;
    }
    // 大きい順。まとめた「その他」は最後
    fams.sort_by(|a, b| b.0.is_some().cmp(&a.0.is_some()).then(b.1.total_cmp(&a.1)));
    let name = |k: &String| series::leaf_name(c.d, std::slice::from_ref(k), 0);
    let short = |k: &String| series::short_leaf(c.d, std::slice::from_ref(k), 0, s(&c.p["fmt"], "xdate"));
    let mut at: Vec<usize> =
        fams.iter().filter_map(|f| f.0.as_ref()).filter_map(|k| seats.iter().position(|x| x == k)).map(|i| i % base.len()).collect();
    let mut seen = at.clone();
    seen.sort_unstable();
    seen.dedup();
    if seen.len() < own {
        at = (0..fams.len()).collect(); // 小さい種類どうしが同じ色になるときだけ、描いた順に配る
    }
    let colors: Vec<u32> = fams.iter().enumerate().map(|(i, f)| f.0.as_ref().map_or(REST, |k| c.color(&name(k), base[at[i]]))).collect();
    let items = fams.iter().zip(&colors).filter_map(|(f, k)| f.0.as_ref().map(|n| leg(&short(n), *k))).collect();
    if !c.legend(items) || c.out.legend.is_empty() {
        c.legend(Vec::new());
        return None;
    }
    Some(colors.into_iter().zip(fams).map(|(k, f)| (k, f.2)).collect())
}

/// まとめた「その他」がこれより大きければ、段が細かすぎる（図の半分より多くが灰の 1 枚になる）
const COARSE: f64 = 0.5;
/// 段を上げて分けたわけ（狭い図では省く。fit_note）
pub(super) const FINE: &str = "細かすぎるので";
/// 段を上げてもこれより大きければ、描かずにわけを言う
const NOTHING: f64 = 0.95;

/// 名前の入らない四角が無くなるまで、小さい方から「その他」へ寄せて置く（色だけの四角は、何か分からない）。group … 1 段目が同じ物をまとめる。
fn fold(c: &mut Draw, mut xs: Vec<Slice>, total: f64, group: bool) -> (Vec<Slice>, Vec<Placed>) {
    let tags: Vec<(String, u32)> = xs.iter().map(|x| (x.tag.clone(), x.color)).collect();
    let seats = group.then(|| seats(c));
    loop {
        for (x, (t, k)) in xs.iter_mut().zip(&tags).filter(|x| x.0.key.is_some()) {
            x.tag.clone_from(t);
            x.color = *k;
        }
        let (put, blank) = arrange(c, &mut xs, total, seats.as_deref());
        let own = xs.iter().filter(|x| x.key.is_some()).count();
        if blank == 0 || own < 2 {
            return (xs, put);
        }
        // 半分ずつ寄せる（寄せると並びが替わって入る物もある。全部を一度に寄せると、寄せすぎる）
        let gone = xs.split_off(own - blank.div_ceil(2).min(own - 1));
        let mut rest = Slice::rest(gone.iter().map(|x| x.v).sum(), gone.iter().map(|x| x.n).sum(), c.out.h < 150.);
        if gone.iter().any(|x| x.key.is_none() && x.name == "その他") {
            (rest.name, rest.tag) = ("その他".into(), "その他".into()); // 何種類か分からない分（slices）を含むので、件数は言わない
        }
        xs.push(rest);
    }
}

/// ツリーマップ: 面積が割合。入る四角に名前と数。段が 2 つ以上なら、1 段目が同じ物を隣どうし・同じ色にまとめ、1 段目の名前は凡例に出す。
/// 1 つずつが細かすぎて、ほとんどが「その他」になるときは、段を 1 つずつ上げて分ける。
pub(super) fn treemap(mut c: Draw) -> (Plot, String) {
    let dims = arr(&c.d["dims"]["rows"]);
    let mut why = String::new();
    for depth in (1..=dims.len().max(1)).rev() {
        let need = if depth > 1 { TILE_NEED_LEVELS } else { TILE_NEED };
        c.legend(Vec::new());
        let got = slices(&c, TILES, need, "ツリーマップ", depth);
        let limit = if depth > 1 { COARSE } else { NOTHING };
        let Shares { xs, total, cut, untold } = match got {
            Ok(x) if rest_share(&x.xs, x.total) <= limit => x,
            Ok(_) => {
                why = too_small("ツリーマップ");
                continue;
            }
            Err(e) => {
                why = e;
                continue;
            }
        };
        let (mut xs, mut placed) = fold(&mut c, xs, total, true);
        if rest_share(&xs, total) > limit {
            // まとめると帯が細くなって名前が入らないときは、まとめずに並べる
            c.legend(Vec::new());
            match slices(&c, TILES, need, "ツリーマップ", depth) {
                Ok(x) => (xs, placed) = fold(&mut c, x.xs, total, false),
                Err(_) => continue,
            }
            if depth > 1 && rest_share(&xs, total) > limit {
                continue;
            }
        }
        let mut told = true;
        for (i, at) in placed {
            told &= tile(&mut c, &xs[i], at, total);
            // 上位 n の図で段を上げた四角の数は、n 行の中の計。鍵は頭の段だけなので、押すと数の合わない明細が開く → 押せなくする
            if depth < dims.len() && c.p["top"].as_u64().unwrap_or(0) > 0 {
                if let Some(Mark::Box { key, .. }) = c.out.marks.iter_mut().rev().find(|m| matches!(m, Mark::Box { .. })) {
                    *key = None;
                }
            }
        }
        let small = if rest_share(&xs, total) > 0. { super::SMALL } else { "" };
        let note = format!("面積＝{}・合計 {}", c.meas_name(), fmt::num(total));
        let names = || dims[..depth].iter().map(|x| super::super::ptable::dim_name(x, c.p)).collect::<Vec<_>>().join(" / ");
        let up = if depth < dims.len() { format!("{FINE}「{}」までで分けています", names()) } else { String::new() };
        return (c.out, notes(&[&cut, &note, &up, small, if told { "" } else { super::NARROW_TILE }, &untold]));
    }
    c.none(&why)
}

/// 四角を置き、名前の入らない四角（まとめた「その他」を除く）の数と一緒に返す。段が 2 つ以上なら、色と名前をまとまりに合わせる。
fn arrange(c: &mut Draw, xs: &mut [Slice], total: f64, seats: Option<&[String]>) -> (Vec<Placed>, usize) {
    let fams = seats.and_then(|s| families(c, xs, s));
    if let Some(fams) = &fams {
        for (color, i) in fams.iter().flat_map(|f| f.1.iter().map(|i| (f.0, *i))) {
            xs[i].color = color;
            if let Some(k) = &xs[i].key {
                xs[i].tag = series::short_leaf(c.d, &k.r, 1, s(&c.p["fmt"], "xdate"));
            }
        }
    }
    let groups = fams.map_or_else(|| vec![(0..xs.len()).collect()], |f| f.into_iter().map(|x| x.1).collect::<Vec<Vec<usize>>>());
    let unit = c.w * c.h / total as f32;
    let sums: Vec<f32> = groups.iter().map(|g| g.iter().map(|i| xs[*i].v as f32).sum::<f32>() * unit).collect();
    // まとまりの置き方 × 中の四角の置き方のうち、名前の入る四角がいちばん多い物（同じなら先の比）
    let mut best: (usize, Vec<Placed>) = (0, Vec::new());
    for wide in TILE_WIDE {
        let mut all: (usize, Vec<Placed>) = (0, Vec::new());
        for ((g, sum), (gx, gy, gw, gh)) in groups.iter().zip(&sums).zip(tiles(&sums, c.w, c.h, wide)) {
            // まとまりの間は、四角どうしの間より広く空ける
            let gap = if groups.len() > 1 { 1.5f32.min(gw / 4.).min(gh / 4.) } else { 0. };
            let (gw, gh) = (gw - gap * 2., gh - gap * 2.);
            let areas: Vec<f32> = g.iter().map(|i| xs[*i].v as f32 * unit * gw * gh / sum).collect();
            let inner = |wide: f32| {
                let put: Vec<Placed> =
                    g.iter().zip(tiles(&areas, gw, gh, wide)).map(|(i, (x, y, w, h))| (*i, (gx + gap + x, gy + gap + y, w, h))).collect();
                (put.iter().filter(|(i, b)| whole_name(c, &xs[*i].tag, b.2 - 2., b.3 - 2.).is_some()).count(), put)
            };
            let mut top = inner(TILE_WIDE[0]);
            for wide in &TILE_WIDE[1..] {
                let next = if top.0 < g.len() { inner(*wide) } else { break };
                top = if next.0 > top.0 { next } else { top };
            }
            all.0 += top.0;
            all.1.extend(top.1);
        }
        if best.1.is_empty() || all.0 > best.0 {
            best = all;
        }
        if best.0 == xs.len() {
            break;
        }
    }
    let named = |i: usize, w: f32, h: f32| tile_name(c, &xs[i].tag, w - 2., h - 2.).is_some();
    let blank = best.1.iter().filter(|(i, b)| xs[*i].key.is_some() && !named(*i, b.2, b.3)).count();
    (best.1, blank)
}

/// 途中で切った名前を出すか: 頭の字だけでは別の物と見分けられないので、半分より短くなるなら出さない。段の多い名前は切らない
/// （「…通常」「9/28 /…」が並ぶと、どれがどれか分からない。その四角は「その他」へ寄せるか、段を上げて分ける）。
fn cut_name(c: &Draw, name: &str, room: f32) -> Option<String> {
    let cut = c.fit(name, room, 12., true);
    let known = !name.contains(" / ") && cut.chars().count() * 2 > name.chars().count() + 4;
    (cut == name || known).then_some(cut)
}

/// 置いた四角（項目の番号と、左・上・幅・高さ）。
type Placed = (usize, (f32, f32, f32, f32));

/// 名前の全部が入る折り方（行・字の大きさ・行の高さ）。段の多い名前は段の切れ目で折る（「生産 / A…」が並ぶと、どれか分からない）。
/// 狭い四角は字を 1 つ小さくしてもよい。
fn whole_name(c: &Draw, name: &str, w: f32, h: f32) -> Option<(Vec<String>, f32, f32)> {
    // 字の間で折るのは、字を小さくしても入らないときだけ
    [(12., false), (11., false), (12., true), (11., true)].into_iter().find_map(|(fs, split)| {
        let (room, line) = (w - 9., fs + 3.);
        let ls = by_level(c, name, room, fs, split);
        let fits = ls.iter().all(|t| c.wide(t, fs, true) <= room) && h >= line * ls.len() as f32 + 2.;
        fits.then_some((ls, fs, line))
    })
}

/// 四角に書く名前（全部・入らなければ見分けられる所まで）。書けないほど小さければ None。
fn tile_name(c: &Draw, name: &str, w: f32, h: f32) -> Option<(Vec<String>, f32, f32)> {
    if w < 26. || h < 17. {
        return None;
    }
    whole_name(c, name, w, h).or_else(|| cut_name(c, name, w - 10.).map(|t| (vec![t], 12., 15.)))
}

/// 四角 1 つ（名前と数）。数を書けなければ false。
fn tile(c: &mut Draw, x: &Slice, (px, py, w, h): (f32, f32, f32, f32), total: f64) -> bool {
    let (px, py, w, h) = (px + 1., py + 1., (w - 2.).max(0.5), (h - 2.).max(0.5));
    c.bar((px, py, w, h), x.color, 1., x.key.clone(), x.title(total));
    if let Some(Mark::Box { r, .. }) = c.out.marks.last_mut() {
        *r = 3f32.min(w / 4.).min(h / 4.);
    }
    let tone = super::on(x.color);
    let Some((lines, fs, line)) = tile_name(c, &x.tag, w, h) else { return false };
    let (n, own) = (lines.len() as f32, lines.last().map_or(0., |t| c.wide(t, fs, true)));
    for (i, t) in lines.into_iter().enumerate() {
        c.word(t, (px + 5., py + fs + 2. + line * i as f32), w - 7., At::Start, tone).fs = fs;
    }
    // 数は、低い四角では名前の右・高い四角では下（入る長い方の書き方で）
    let (v, share) = (c.nf.tag(x.v), pct(x.v / total));
    let texts = [if v == share { share } else { format!("{v}・{share}") }, v];
    let below = h >= line * (n + 1.) + 4.;
    let y = py + fs + 2. + line * if below { n } else { n - 1. };
    let (left, room) = if below { (px + 5., w - 9.) } else { (px + 13. + own, w - own - 19.) };
    let text = texts.into_iter().find(|t| c.wide(t, fs, false) <= room);
    let told = text.is_some();
    if let Some(t) = text {
        c.word(t, (left, y), room + 2., At::Start, tone).plain(fs);
    }
    told
}

#[cfg(test)]
mod tests {
    use super::super::{plot, Word};
    use super::*;
    use serde_json::json;

    /// 行 n（値は 1, 2, 3, …）の答え。cols … 列の段の種類（値は 行の番号 × 列の番号）
    fn ans(n: usize, cols: usize) -> Value {
        let row = |i: usize| format!("行{i:03}");
        let mut cells = Vec::new();
        for i in 1..=n {
            let all: usize = if cols == 0 { i } else { (1..=cols).map(|k| i * k).sum() };
            cells.push(json!({"r": [row(i)], "c": [], "v": [all]}));
            cells.extend((1..=cols).map(|k| json!({"r": [row(i)], "c": [format!("列{k:02}")], "v": [i * k]})));
        }
        let dims: Vec<Value> = if cols == 0 { Vec::new() } else { vec![json!({"column": "種類", "part": ""})] };
        let mut orders = vec![json!((1..=n).map(row).collect::<Vec<_>>())];
        if cols > 0 {
            orders.push(json!((1..=cols).map(|k| format!("列{k:02}")).collect::<Vec<_>>()));
        }
        json!({"cells": cells, "dims": {"rows": [{"column": "設備", "part": ""}], "cols": dims}, "measures": [{"agg": "count"}], "orders": orders})
    }

    fn draw(visual: &str, d: &Value, list: bool, (w, h): (f32, f32)) -> (Plot, String) {
        let wide = |t: &str, fs: f32, _: bool| t.chars().map(|c| if c.is_ascii() { 0.58 } else { 1. }).sum::<f32>() * fs;
        plot(&json!({"visual": visual, "source": "lot", "list": list, "fmt": {}}), d, w, h, &wide)
    }

    /// 説明の字（ドーナツは輪と右の一覧で同じ説明を 2 回出すので、1 つに）
    fn tips(p: &Plot) -> std::collections::BTreeSet<&str> {
        p.zones.iter().map(|z| z.text.as_str()).collect()
    }

    /// 説明の字の割合（「名前: 数（12.3%）」）の計
    fn shares(p: &Plot) -> f64 {
        tips(p).iter().filter_map(|t| t.rsplit_once('（')?.1.split_once('%')?.0.parse::<f64>().ok()).sum()
    }

    fn color(p: &Plot, name: &str) -> u32 {
        let i = p.zones.iter().position(|z| z.text.starts_with(name)).expect("説明にある名前");
        let tones = p.marks.iter().filter_map(|m| match m {
            Mark::Area { tone: Tone::Raw(c), .. } | Mark::Box { tone: Tone::Raw(c), styled: true, .. } => Some(*c),
            _ => None,
        });
        tones.collect::<Vec<_>>()[i]
    }

    /// 割合は、いつも全部の行で割る（今の画面は、行が多いと先頭の 10・40 行だけで割合を出し、残りが分母に無かった）。
    #[test]
    fn shares_cover_every_row() {
        let d = ans(100, 0);
        for (visual, most) in [("donut", 10), ("treemap", TILES)] {
            let (p, _) = draw(visual, &d, false, (500., 300.));
            let last = p.zones.iter().find(|z| z.text.starts_with("その他")).expect("その他がある");
            assert!(last.text.starts_with(&format!("その他（{} 件）", 101 - most)), "{}", last.text);
            assert!(last.key.is_none(), "まとめた分は明細を開かない");
            assert!((shares(&p) - 100.).abs() < 1.5, "{visual}: {}", shares(&p));
            assert!(p.zones[0].text.starts_with("行100: 100（2.0%）"), "{}", p.zones[0].text);
        }
    }

    /// 上位 n を決めた図は、その n 行で分ける（残りは入れず、いくつ外したかを添える）。
    #[test]
    fn top_n_shares_only_the_chosen_rows() {
        let wide = |_: &str, _: f32, _: bool| 20.;
        let p = json!({"visual": "donut", "source": "lot", "fmt": {}, "sort": "desc", "top": 3});
        let (p, _) = plot(&p, &ans(20, 0), 500., 300., &wide);
        assert_eq!(tips(&p).iter().filter(|t| t.contains('%')).count(), 3);
        assert!((shares(&p) - 100.).abs() < 0.3);
    }

    /// 一覧の集計表では、行の並びの順に色を配る（形を替えても、同じ種類は同じ色）。ダッシュボードは大きい順。
    #[test]
    fn a_kind_keeps_its_color_across_shapes() {
        let base = |list: bool, d: &Value| trend::ser_colors(&json!({"visual": "donut", "source": "lot", "list": list, "fmt": {}}), d);
        // 8 種類は名前ごとの色にしない数（一覧は 6 つまで）なので、並びの順の色になる
        for n in [5, 8] {
            let d = ans(n, 0);
            let (ring, _) = draw("donut", &d, true, (600., 300.));
            let (tiles, _) = draw("treemap", &d, true, (600., 300.));
            for i in 0..n {
                let name = format!("行{:03}", i + 1);
                assert_eq!(color(&ring, &name), color(&tiles, &name), "{name}");
                assert!(n < 8 || color(&ring, &name) == base(true, &d)[i], "{name}");
            }
        }
        let d = ans(12, 0);
        assert_eq!(color(&draw("donut", &d, false, (600., 300.)).0, "行012"), base(false, &d)[0]);
    }

    /// ツリーマップの四角は、箱を隙間なく埋め、面積が値の割合と同じ。
    #[test]
    fn tiles_fill_the_box() {
        // 2 つ目は、1 列に 2 つずつ並ぶ
        for (a, w0) in [(vec![600., 300., 60., 25., 15.], 50.), (vec![100.; 4], 20.)] {
            let r = squares(&a, w0, 20.);
            for ((x, y, w, h), want) in r.iter().zip(a) {
                assert!((w * h - want).abs() < 0.01 && *x >= -0.01 && *y >= -0.01 && x + w <= w0 + 0.01 && y + h <= 20.01, "{r:?}");
            }
            let over = |a: &(f32, f32, f32, f32), b: &(f32, f32, f32, f32)| {
                a.0 + a.2 > b.0 + 0.01 && b.0 + b.2 > a.0 + 0.01 && a.1 + a.3 > b.1 + 0.01 && b.1 + b.3 > a.1 + 0.01
            };
            let gap = r.iter().map(|b| b.1 + b.3).fold(0., f32::max);
            assert!((gap - 20.).abs() < 0.01, "下まで埋まる: {r:?}");
            assert!(r.iter().enumerate().all(|(i, a)| r[..i].iter().all(|b| !over(a, b))), "{r:?}");
        }
    }

    /// 積み上げ: 100% は各行の割合の計が 100%。列が多いときは残りを「その他」に寄せ、行の計は変えない。
    #[test]
    fn stacks_keep_the_whole() {
        for visual in ["stack100", "hstack100"] {
            let (p, _) = draw(visual, &ans(4, 3), false, (600., 300.));
            assert!((shares(&p) - 400.).abs() < 1.5, "{visual}: {}", shares(&p));
        }
        let (p, _) = draw("stack", &ans(2, 20), true, (900., 400.));
        let sum = |r: &str| {
            p.zones
                .iter()
                .filter(|z| z.text.starts_with(r))
                .filter_map(|z| z.text.split(": ").nth(1)?.split('（').next()?.replace(',', "").parse::<f64>().ok())
                .sum::<f64>()
        };
        assert_eq!((sum("行001"), sum("行002")), (210., 420.));
        assert!(p.zones.iter().any(|z| z.text.contains("その他")) && !p.legend.iter().flatten().any(|l| l.mark == trend::LegMark::More));
    }

    /// 足し上げない値（平均など）では描かず、わけを言う。
    #[test]
    fn averages_are_not_shared() {
        let mut d = ans(3, 0);
        d["measures"] = json!([{"agg": "avg", "column": "重量"}]);
        for v in ["donut", "treemap"] {
            let (p, _) = draw(v, &d, false, (400., 300.));
            assert!(p.empty.contains("足し上げる値") && p.marks.is_empty(), "{v}: {}", p.empty);
        }
    }

    /// 段の多い名前は、段の切れ目で折る（字は 1 つも落とさない）。
    #[test]
    fn long_names_break_between_levels() {
        let d = ans(3, 0);
        let p = json!({"visual": "treemap", "fmt": {}});
        let wide = |t: &str, fs: f32, _: bool| t.chars().count() as f32 * fs;
        let c = Draw::new(&p, &d, (300., 200.), &wide);
        assert_eq!(by_level(&c, "生産 / A3004 / 箔地", 100., 12., true), ["生産", "A3004", "箔地"]);
        assert_eq!(by_level(&c, "生産 / A3004 / 箔地", 130., 12., true), ["生産 / A3004", "箔地"]);
        assert_eq!(by_level(&c, "生産 / A3004 / 箔地", 300., 12., true), ["生産 / A3004 / 箔地"]);
        // 漢字だけの長い名前は、3 字以上ずつの同じくらいの長さで折る（1 字だけ落ちると読みにくい）。英数の番号は折らない（途中で折ると別の番号に読める）
        assert_eq!(by_level(&c, "高強度構造用材", 50., 12., true), ["高強度構", "造用材"]);
        assert_eq!(by_level(&c, "一般用材", 36., 12., true), ["一般用材"]);
        assert_eq!(by_level(&c, "その他", 24., 12., true), ["その他"]);
        // 字の間で折る前に、字を 1 つ小さくする
        assert_eq!(whole_name(&c, "高強度構造用材", 88., 60.), Some((vec!["高強度構造用材".into()], 11., 14.)));
        for w in [24., 48.] {
            assert_eq!(by_level(&c, "L0128C8", w, 12., true), ["L0128C8"]);
        }
    }

    /// 一覧の低い図で名前が凡例に入らなくても、2 つは色を分ける。選んだ値が平均なら、黙ってほかの値を積まない。
    #[test]
    fn two_kinds_are_kept_and_the_chosen_value_is_drawn() {
        let mut d = ans(3, 2);
        d["labels"] = json!([{}, {"列01": "とても長い名前の不良の種類その一です".repeat(3), "列02": "とても長い名前の不良の種類その二です".repeat(3)}]);
        let (p, note) = draw("stack", &d, true, (300., 120.));
        assert!(!note.contains("［列］に段を") && tips(&p).iter().all(|t| !t.contains("その他")), "{note}");
        let cell = json!({"r": ["x"], "c": [], "v": [5, 7, 3]});
        let d = json!({"cells": [cell], "dims": {"rows": [{"column": "設備", "part": ""}], "cols": []},
            "measures": [{"agg": "count"}, {"agg": "sum", "column": "数"}, {"agg": "avg", "column": "数"}], "orders": [["x"]]});
        let wide = |t: &str, fs: f32, _: bool| t.chars().count() as f32 * fs;
        let of = |at: usize| plot(&json!({"visual": "stack", "fmt": {}, "body": {"chartAt": at}}), &d, 300., 200., &wide).0.zones.len();
        assert_eq!((of(0), of(1), of(2)), (2, 2, 1));
    }

    /// 列の種類が多くて切れた答えから選んだ内訳は、どこから選んだかを言う。
    #[test]
    fn kinds_chosen_from_a_cut_answer_say_so() {
        let mut d = ans(3, 20);
        assert!(!draw("stack", &d, true, (600., 300.)).1.contains("先頭 20 種類"));
        d["truncated"] = json!({"cols": 500});
        assert!(draw("stack", &d, true, (600., 300.)).1.contains("並びの先頭 20 種類から多い順"));
    }

    /// 目盛りの上が大きく空かない（206 で 400 → 250）。整数の刻みになる所だけ・書式で決めた範囲はそのまま。
    #[test]
    fn the_axis_is_not_half_empty() {
        let d = json!({});
        let top = |v: f64, whole: bool, fm: Value| Draw::new(&json!({"fmt": fm}), &d, (0., 0.), &|_, _, _| 0.).range(v, whole).1;
        assert_eq!([206., 130., 30., 12., 100., 2.5, 1.2].map(|v| top(v, true, json!({}))), [250., 150., 30., 15., 100., 3., 2.]);
        assert_eq!([26000.5, 25.5, 0.25].map(|v| top(v, false, json!({}))), [30000., 30., 0.4]);
        assert_eq!(top(206., true, json!({"ymax": 500})), 500.);
        assert_eq!([1500., 300., 250., 100., 25.].map(|v| Draw::steps(200., (0., v), v).len()), [4, 4, 6, 5, 6], "375・62.5 刻みにしない");
    }

    /// 書式で決めた範囲を超える棒は、切れ目を入れてそう言う（天井で終わる棒が、その値に見えた）。割合の積み上げは超えない。
    #[test]
    fn piles_past_the_range_say_so() {
        let wide = |t: &str, fs: f32, _: bool| t.chars().count() as f32 * fs * 0.6;
        let show = |v: &str, top: i64| plot(&json!({"visual": v, "fmt": {"ymax": top}}), &ans(3, 3), 500., 300., &wide);
        let tears = |p: &Plot| p.marks.iter().filter(|m| matches!(m, Mark::Line { tone: Tone::Surface, .. })).count();
        for v in ["stack", "hstack"] {
            let ((cut, said), (full, quiet)) = (show(v, 15), show(v, 18));
            assert!(said.contains(super::super::PAST) && tears(&cut) == 1, "{v}: {said} {}", tears(&cut));
            assert!(!quiet.contains(super::super::PAST) && tears(&full) == 0, "{v}: {quiet}");
        }
        assert!(!show("stack100", 1).1.contains(super::super::PAST));
    }

    /// 軸の最小が 0 より大きいと、下の種類が隠れる。黙って消さずに、そう言い、棒に切れ目を入れる。
    #[test]
    fn piles_that_start_above_zero_say_so() {
        let wide = |t: &str, fs: f32, _: bool| t.chars().count() as f32 * fs * 0.6;
        for v in ["stack", "hstack"] {
            let show = |low: i64| plot(&json!({"visual": v, "fmt": {"ymin": low}}), &ans(3, 3), 500., 300., &wide);
            let tears = |p: &Plot| p.marks.iter().filter(|m| matches!(m, Mark::Line { tone: Tone::Surface, .. })).count();
            let ((cut, said), (full, quiet)) = (show(5), show(0));
            assert!(said.contains(super::super::LOW) && tears(&cut) > 0, "{v}: {said}");
            assert!(!quiet.contains(super::super::LOW) && tears(&full) == 0, "{v}: {quiet}");
        }
        let note = plot(&json!({"visual": "pareto", "fmt": {"ymin": 5}}), &ans(3, 0), 500., 300., &wide).1;
        assert!(note.contains(super::super::FROM_ZERO), "{note}");
    }

    /// 段の多い横の字は、途中で切らない（「生産 / A3004 / 一…」では、どれか分からない）。
    #[test]
    fn deep_names_are_written_whole() {
        let wide = |t: &str, fs: f32, _: bool| t.chars().map(|c| if c.is_ascii() { 0.55 } else { 1. }).sum::<f32>() * fs;
        let use_of = ["一般用材", "箔地", "缶材"];
        let mut cells = Vec::new();
        for (i, k) in ["生産", "保留", "検査待ち"].iter().enumerate() {
            for (q, u) in use_of.iter().enumerate() {
                for (z, t) in ["H14", "H24"].iter().enumerate() {
                    cells.push(json!({"r": [k, "A3004", u], "c": [t], "v": [40 - 9 * i - 3 * q - z]}));
                }
            }
        }
        let dim = |n: &str| json!({"column": n, "part": ""});
        let d = json!({"cells": cells, "dims": {"rows": [dim("区分"), dim("合金"), dim("用途")], "cols": [dim("調質")]},
            "measures": [{"agg": "count"}], "orders": [["生産", "保留", "検査待ち"], ["A3004"], use_of, ["H14", "H24"]]});
        for shape in ["stack", "stack100", "waterfall"] {
            let (g, _) = plot(&json!({"visual": shape, "fmt": {}}), &d, 500., 190., &wide);
            let cut: Vec<&str> = g
                .marks
                .iter()
                .filter_map(|m| if let Mark::Word(w) = m { Some(w.text.as_str()) } else { None })
                .filter(|t| t.contains('…'))
                .collect();
            assert!(cut.is_empty(), "{shape}: {cut:?}");
        }
    }

    /// 淡い色の上の字は濃く、ふつうの色の上は白く。
    #[test]
    fn words_on_pale_colors_are_dark() {
        use super::super::{look, on};
        for c in [0x2f7d78, 0xb8842a, 0x3a6db0, 0xc9564a] {
            assert_eq!((on(c), on(look::lighten(c, 0.5))), (Tone::Over(c), Tone::Value), "{c:06x}");
        }
        assert_eq!(on(REST), Tone::Value);
    }

    /// 来なかった行の計が負なら、0 より小さい値を描いていないと言う。
    #[test]
    fn unseen_minus_is_said() {
        let mut d = ans(2000, 0);
        let sum: i64 = (1..=2000).sum();
        let show = |d: &Value| draw("donut", d, false, (500., 300.)).1;
        d["truncated"] = json!({"rows": 2100});
        for (whole, said) in [(sum - 5000, true), (sum + 5000, false)] {
            d["cells"].as_array_mut().unwrap().retain(|c| !c["r"].as_array().unwrap().is_empty());
            d["cells"].as_array_mut().unwrap().push(json!({"r": [], "c": [], "v": [whole]}));
            assert_eq!(show(&d).contains(super::super::MINUS), said, "{whole}");
        }
    }

    /// 幅に入らない知らせは、指し方の案内から省く（「広げると出ます」を残す）。
    #[test]
    fn hints_give_way_to_the_rest() {
        let wide = |t: &str, fs: f32, _: bool| t.chars().count() as f32 * fs;
        let note = format!("ほか 9 設備（広げると出ます）・面積＝ロット数・{}", super::super::NARROW_TILE);
        assert_eq!(super::super::fit_note(note.clone(), 900., &wide), note);
        assert_eq!(super::super::fit_note(note.clone(), 420., &wide), "ほか 9 設備（広げると出ます）・面積＝ロット数・数は指すと出ます");
        assert_eq!(super::super::fit_note(note.clone(), 300., &wide), "ほか 9 設備・面積＝ロット数・数は指すと出ます");
        assert_eq!(super::super::fit_note(note, 200., &wide), "ほか 9 設備・面積＝ロット数");
        // 省ける物が無ければ、断りを途中で切らずに、続きのありかを言う
        let note = "大きい順・上位 4 件で 40%・ロット数は重なりを含みます・重複なしは 1.5".to_string();
        assert_eq!(super::super::fit_note(note, 400., &wide), "大きい順・上位 4 件で 40%・続きは広げると出ます");
    }

    /// 案内を省いても入らなければ、「広げると出ます」の言い方を縮めて、図の読み方を残す。
    #[test]
    fn how_to_read_comes_before_how_to_widen() {
        let wide = |t: &str, fs: f32, _: bool| t.chars().count() as f32 * fs;
        let note = "新しい方の 12 / 13 日を描いています（広げると出ます）・箱＝25〜75%・太線＝中央値";
        assert_eq!(super::super::fit_note(note.into(), 420., &wide), "新しい方の 12 / 13 日・箱＝25〜75%・太線＝中央値");
        assert_eq!(super::super::fit_note(note.into(), 600., &wide), note);
        // 数の無い箱があることは、見れば分かる読み方より残す
        let note = format!("図ごとに新しい方の 5 行まで・◆＝平均・○＝外れ値・{}", super::super::NARROW_MID);
        assert_eq!(super::super::fit_note(note, 270., &wide), "新しい方の 5 行まで・◆平均・○外れ値");
        let note = format!("図ごとに新しい方の 5 行まで・太線＝中央値・○＝外れ値・{}", super::super::NARROW_MID);
        assert_eq!(super::super::fit_note(note.clone(), 360., &wide), "新しい方の 5 行まで・太線＝中央値（指すと数）・○＝外れ値");
        assert_eq!(super::super::fit_note(note, 300., &wide), "新しい 5 行・太線＝中央値（指すと数）・○外れ値");
        let note = "図ごとに新しい方の 5 行まで・幅＝その値のあたりの多さ・黒い棒＝25〜75%・白い点＝中央値";
        assert_eq!(super::super::fit_note(note.into(), 380., &wide), "新しい 5 行・幅＝多さ・黒い棒＝25〜75%・白い点＝中央値");
        // 丸の読み方は、◆ の読み方より後まで残す
        let note = format!("太線＝中央値・◆＝平均・○＝外れ値・{}", super::super::NARROW_MID);
        assert_eq!(super::super::fit_note(note, 225., &wide), "太線＝中央値（指すと数）・○外れ値");
    }

    /// 隣と重なって書けない計は、そう言い、棒を指すと計も出る。
    #[test]
    fn missing_sums_are_said() {
        let mut d = ans(12, 2);
        for c in d["cells"].as_array_mut().unwrap() {
            c["v"][0] = json!(c["v"][0].as_f64().unwrap() + 1234567.);
        }
        let wide = |t: &str, fs: f32, _: bool| t.chars().count() as f32 * fs * 0.6;
        let show = |w: f32| plot(&json!({"visual": "stack", "fmt": {"labels": "top"}}), &d, w, 300., &wide);
        assert!(show(400.).1.contains(super::super::NARROW) && !show(1600.).1.contains(super::super::NARROW));
        assert!(tips(&show(400.).0).iter().all(|t| t.contains("・計 ")));
    }

    /// 段が細かすぎて、ほとんどが「その他」になるときは、段を上げて分け、そう言う。色は図の大きさで替わらず、1 段だけの図と同じ。
    #[test]
    fn tiles_too_fine_go_up_a_level() {
        let deep = |n: usize| {
            let mut cells = Vec::new();
            for a in 1..=4 {
                cells.push(json!({"r": [format!("客{a}")], "c": [], "v": [n * (n + 1) / 2 * (5 - a)]}));
                cells.extend((1..=n).map(|b| json!({"r": [format!("客{a}"), format!("物{b:03}")], "c": [], "v": [b * (5 - a)]})));
            }
            let orders = [(1..=4).map(|a| format!("客{a}")).collect::<Vec<_>>(), (1..=n).map(|b| format!("物{b:03}")).collect()];
            let dim = |c: &str| json!({"column": c, "part": ""});
            json!({"cells": cells, "dims": {"rows": [dim("客先"), dim("品名")], "cols": []}, "measures": [{"agg": "count"}], "orders": orders})
        };
        let (p, note) = draw("treemap", &deep(100), true, (600., 300.));
        assert!(note.contains("細かすぎるので「客先」までで分けています"), "{note}");
        let keys = p.marks.iter().filter(|m| matches!(m, Mark::Box { key: Some(k), .. } if k.r.len() == 1)).count();
        assert_eq!((p.zones.len(), keys), (4, 4), "押すと、その段の明細が開く");
        assert!((shares(&p) - 100.).abs() < 0.3);
        // 上位 n を決めた図は、四角の数が n 行の中の計になる。鍵の開く明細と数が合わないので、押せない
        let wide = |t: &str, fs: f32, _: bool| t.chars().count() as f32 * fs * 0.6;
        let top = plot(&json!({"visual": "treemap", "fmt": {}, "list": true, "sort": "desc", "top": 300}), &deep(100), 600., 300., &wide).0;
        assert!(!top.zones.is_empty() && top.marks.iter().all(|m| !matches!(m, Mark::Box { key: Some(_), .. })));
        // 段を上げないなら、「その他」は半分まで
        for n in [8, 12, 16, 20, 24, 30, 40, 60] {
            let (g, note) = draw("treemap", &deep(n), false, (600., 300.));
            let rest = tips(&g)
                .iter()
                .filter(|t| t.starts_with("その他"))
                .filter_map(|t| t.rsplit_once('（')?.1.strip_suffix("%）")?.parse::<f64>().ok())
                .sum::<f64>();
            assert!(rest <= 50. || note.contains("細かすぎる"), "{n}: {rest} {note}");
        }
        let (few, note) = draw("treemap", &deep(3), true, (600., 300.));
        assert!(!note.contains("細かすぎる"), "{note}");
        for a in 1..=4 {
            let name = format!("客{a}");
            assert_eq!(color(&p, &name), color(&few, &name), "{name}");
            assert_eq!(color(&draw("treemap", &deep(3), true, (300., 160.)).0, &name), color(&few, &name), "{name}");
        }
    }

    /// 列の種類が多くて切れた答え: 来なかった列の分も「その他」に入れ、棒の計は行の計（隣の表の総計）と同じ。
    #[test]
    fn cut_columns_still_add_up() {
        let mut d = ans(1, 20);
        d["cells"][0]["v"] = json!([1000]); // 行の計は 1000。来た 20 列の計は 210
        d["truncated"] = json!({"rows": false, "cols": 700});
        for list in [false, true] {
            let (p, _) = draw("stack", &d, list, (900., 400.));
            let sum: f64 = p
                .zones
                .iter()
                .map(|z| z.text.rsplit_once(": ").unwrap().1.split('（').next().unwrap().replace(',', "").parse::<f64>().unwrap())
                .sum();
            assert_eq!(sum, 1000., "list={list}");
            let own = p.zones.iter().filter(|z| z.key.is_some() || !z.text.contains("その他")).count();
            assert!(p.zones.iter().any(|z| z.text.contains(&format!("その他（{}）", 700 - own))), "{own}");
        }
    }

    /// まとめた「その他」は、正の値と負の値を差し引かない（無い数になる）。来なかった分の計が負のときも、描いていないと言う。
    #[test]
    fn the_rest_never_nets_out() {
        let said = |d: &Value| draw("stack", d, false, (900., 400.));
        let mut d = ans(1, 20);
        assert!(!said(&d).1.contains("0 より小さい値"));
        d["cells"][20]["v"] = json!([-80]); // 20 列目。まとめた中の負の値
        let (g, note) = said(&d);
        let rest = g.zones.iter().find(|z| z.text.contains("その他（")).unwrap().text.clone();
        let n: usize = rest.split("その他（").nth(1).unwrap().split('）').next().unwrap().parse().unwrap();
        let want: usize = (20 - n + 1..20).sum();
        assert!(rest.contains(&format!(": {want}（")) && note.contains("0 より小さい値は描いていません"), "{rest} / {note}");
        let mut d = ans(1, 5);
        d["cells"][0]["v"] = json!([10]); // 来た列の計は 15 なので、来なかった分は -5
        d["truncated"] = json!({"rows": false, "cols": 700});
        assert!(said(&d).1.contains("0 より小さい値は描いていません"));
        d["measures"][0]["agg"] = json!("lots"); // ロット数は重なりの分なので、負ではない
        assert!(!said(&d).1.contains("0 より小さい値"));
    }

    /// 段の多いツリーマップの日付は短い形で書き、頭や終わりを省いた名前（「…通常」「9/28 /…」）を並べない。
    #[test]
    fn dated_tiles_say_the_whole_name() {
        let days: Vec<String> = (10..24).map(|i| format!("2026-09-{i}")).collect();
        let cells: Vec<Value> = days
            .iter()
            .enumerate()
            .flat_map(|(i, d)| {
                ["通常", "再処理"].iter().enumerate().map(move |(k, w)| json!({"r": [d, w], "c": [], "v": [(20 - i) * (2 - k) + 1]}))
            })
            .collect();
        let d = json!({"cells": cells, "measures": [{"agg": "count"}], "orders": [days, ["通常", "再処理"]],
            "dims": {"rows": [{"column": "@workday", "part": "date"}, {"column": "作業区分", "part": ""}], "cols": []}});
        for (w, h) in [(650., 160.), (400., 200.), (900., 420.)] {
            let (g, _) = draw("treemap", &d, false, (w, h));
            let words: Vec<&str> =
                g.marks.iter().filter_map(|m| if let Mark::Word(w) = m { Some(w.text.as_str()) } else { None }).collect();
            assert!(words.iter().any(|t| t.contains("9/1")), "{words:?}");
            assert!(!words.iter().any(|t| t.contains('…') || t.contains("2026")), "{w}: {words:?}");
        }
        let (p, wide) = (json!({"visual": "treemap", "fmt": {}}), |t: &str, fs: f32, _: bool| t.chars().count() as f32 * fs);
        let c = Draw::new(&p, &d, (300., 200.), &wide);
        // 途中で切って書くのは、段が 1 つの長い名前だけ（「9/28 / 通…」では、どれか分からない）
        assert_eq!(cut_name(&c, "9/28 / 通常の作業", 132.), None);
        assert!(cut_name(&c, "高強度構造用材の厚板", 108.).is_some_and(|t| t.ends_with('…')));
    }

    /// 行の種類が多くて切れた答えから大きい順に選んだ図は、どこから選んだかを言う。小数の足し残り（1e-10）は「その他」にしない。
    #[test]
    fn rows_chosen_from_a_cut_answer_say_so() {
        let mut d = ans(2000, 0);
        d["cells"].as_array_mut().unwrap().push(json!({"r": [], "c": [], "v": [2_001_000.0000001]}));
        for v in ["donut", "pareto"] {
            assert!(!draw(v, &d, true, (900., 400.)).1.contains("先頭"), "{v}");
        }
        d["truncated"] = json!({"rows": 2500, "cols": false});
        for v in ["donut", "pareto"] {
            let note = draw(v, &d, true, (900., 400.)).1;
            assert!(note.contains("大きい順は、並びの先頭 2,000 種類の中から"), "{v}: {note}");
        }
        let p = json!({"fmt": {}});
        let wide = |_: &str, _: f32, _: bool| 0.;
        let c = Draw::new(&p, &d, (300., 200.), &wide);
        assert_eq!((c.unseen(2000, 2_001_000., false), c.unseen(2000, 2_000_990., false).map(|x| x.1)), (None, Some(500)));
    }

    /// 1 段目の種類が色の数の前後でも描ける（色の数より 1 つ多いと落ちた）。
    #[test]
    fn families_around_the_palette_size_are_drawn() {
        for n in 9..=16 {
            let names: Vec<String> = (0..n).map(|i| format!("区{i:02}")).collect();
            let cells: Vec<Value> = names.iter().flat_map(|a| ["A", "B"].map(|b| json!({"r": [a, b], "c": [], "v": [5]}))).collect();
            let dim = |c: &str| json!({"column": c, "part": ""});
            let d = json!({"cells": cells, "dims": {"rows": [dim("区分"), dim("合金")], "cols": []}, "measures": [{"agg": "count"}],
                "orders": [names, ["A", "B"]]});
            for list in [false, true] {
                assert_eq!(draw("treemap", &d, list, (1400., 700.)).0.empty, "", "{n}");
            }
        }
    }

    /// 1 段目の種類が色の数より多くても、大きい種類どうしは違う色で、図の大きさが違っても同じ種類は同じ色。
    #[test]
    fn big_families_never_share_a_color() {
        let names: Vec<String> = (0..30).map(|i| format!("区{i:02}")).collect();
        let big = |i: usize| if i % 10 == 3 { 400 + i } else { 2 };
        let cells: Vec<Value> = (0..30).flat_map(|i| ["A", "B"].map(|b| json!({"r": [names[i], b], "c": [], "v": [big(i)]}))).collect();
        let dim = |c: &str| json!({"column": c, "part": ""});
        let d = json!({"cells": cells, "dims": {"rows": [dim("区分"), dim("合金")], "cols": []}, "measures": [{"agg": "count"}],
            "orders": [names, ["A", "B"]]});
        let of = |w: f32, h: f32| {
            let (g, _) = draw("treemap", &d, true, (w, h));
            let xs: Vec<(String, u32)> = g.legend.iter().flatten().map(|l| (l.name.clone(), l.color)).collect();
            assert_eq!(xs.len(), 3, "{xs:?}");
            assert!(xs[0].1 != xs[1].1 && xs[1].1 != xs[2].1 && xs[0].1 != xs[2].1, "{xs:?}");
            xs
        };
        assert_eq!(of(900., 500.), of(420., 260.));
        // 広い図でだけ名前の出る種類が、狭い図の種類（区03）と同じ番目の色でも、色は替わらない（答えには段の小計もある）
        let mut d = d.clone();
        let far = 3 + trend::ser_colors(&json!({"source": "lot", "fmt": {}}), &d).len();
        assert!(far < 30);
        let of = |i: usize| [(3, 400), (4, 390), (5, 380), (far, 24)].iter().find(|k| k.0 == i).map_or(1, |k| k.1);
        d["cells"] = (0..30)
            .flat_map(|i| {
                let n = format!("区{i:02}");
                [json!({"r": [n], "v": [of(i) * 2]}), json!({"r": [n, "A"], "v": [of(i)]}), json!({"r": [n, "B"], "v": [of(i)]})]
            })
            .collect();
        let of = |w: f32, h: f32| -> Vec<(String, u32)> {
            draw("treemap", &d, true, (w, h)).0.legend.iter().flatten().map(|l| (l.name.clone(), l.color)).collect()
        };
        let (wide, thin) = (of(1400., 800.), of(200., 130.));
        assert_eq!((wide.len(), thin.len()), (4, 3), "{wide:?} {thin:?}");
        assert_eq!(wide[..3], thin[..]);
    }

    /// ロット数（重複の無い数）を足した計が表より大きいときと、描けない負の値があるときは、そう言う。
    #[test]
    fn says_why_the_sum_differs() {
        let mut d = ans(3, 0); // 1 + 2 + 3 = 6
        d["measures"][0]["agg"] = json!("lots");
        for (whole, said) in [(4, true), (6, false)] {
            let mut d = d.clone();
            d["cells"].as_array_mut().unwrap().push(json!({"r": [], "c": [], "v": [whole]}));
            for v in ["donut", "treemap", "pareto", "waterfall"] {
                let note = draw(v, &d, false, (600., 300.)).1;
                assert_eq!(note.contains("重なりを含みます・重複なしは 4"), said, "{v}: {note}");
            }
        }
        let mut d = ans(3, 2);
        assert_eq!(draw("stack", &d, false, (600., 300.)).1, "");
        d["cells"][1]["v"] = json!([-5]);
        assert!(draw("stack", &d, false, (600., 300.)).1.contains("0 より小さい値は描いていません"));
        let mut d = ans(3, 0);
        d["cells"][0]["v"] = json!([-5]);
        for v in ["donut", "treemap", "pareto"] {
            assert!(draw(v, &d, false, (600., 300.)).1.contains("0 より小さい値は描いていません"), "{v}");
        }
    }

    /// 表し方（累計など）を当てた値は、足しても全体にならないので割合にしない。総計に対する % はできる。
    #[test]
    fn shown_values_are_not_shares() {
        let mut d = ans(3, 0);
        d["measures"][0]["show"] = json!("cum");
        for v in ["donut", "treemap"] {
            assert!(draw(v, &d, false, (600., 300.)).0.empty.contains("表し方「累計」"), "{v}");
        }
        d["measures"][0]["show"] = json!("pct_total");
        assert_eq!(draw("donut", &d, false, (600., 300.)).0.empty, "");
    }

    /// 割った値（÷ 稼働直・÷［稼働直］）は、割る数が行ごとに違うので足さない。列の段を積むときの % は、1 本の中で分母のそろう物だけ。
    #[test]
    fn divided_values_are_never_added() {
        for (k, v) in [("per", "稼働直"), ("expr", "値÷［稼働直］")] {
            let mut d = ans(3, 0);
            d["measures"][0][k] = json!(v);
            for shape in ["donut", "treemap"] {
                assert!(draw(shape, &d, false, (600., 300.)).0.empty.contains("「稼働直」で割った値"), "{shape} {k}");
            }
            d["measures"][0]["agg"] = json!("lots");
            d["cells"].as_array_mut().unwrap().push(json!({"r": [], "c": [], "v": [2]}));
            let note = draw("pareto", &d, false, (600., 300.)).1;
            assert!(note.contains("割った値は足せないので") && !note.contains("重なり"), "{note}");
            assert!(!tips(&draw("waterfall", &d, false, (600., 300.)).0).iter().any(|t| t.starts_with("計:")));
        }
        // 合わせた計算（率・差など）の式の ［ ］ は元の数の名前なので、「割った値」とは言わない
        let mut d = ans(3, 0);
        d["measures"][0] = json!({"agg": "calc", "role": "calc", "name": "差", "expr": "［出来高］−［計画］"});
        assert!(draw("donut", &d, false, (600., 300.)).0.empty.contains("計算（率・差など）の「差」を描けません"));
        let note = draw("pareto", &d, false, (600., 300.)).1;
        assert!(note.contains("計算（率・差など）の値は足せないので"), "{note}");
        for (show, ok) in [("pct_total", true), ("pct_row", true), ("pct_col", false)] {
            let mut d = ans(3, 2);
            d["measures"][0]["show"] = json!(show);
            for shape in ["stack", "hstack"] {
                assert_eq!(draw(shape, &d, false, (600., 300.)).0.empty.is_empty(), ok, "{shape} {show}");
            }
        }
    }

    /// 丸めた割合を足して 100% をわずかに超えても、軸は 100% まで・「途中まで」と言わない。
    #[test]
    fn rounded_shares_stop_at_one_hundred() {
        let mut d = ans(3, 2);
        d["measures"][0]["show"] = json!("pct_row");
        for x in d["cells"].as_array_mut().unwrap() {
            x["v"] = json!([if arr(&x["c"]).is_empty() { 100. } else { 50.01 }]);
        }
        for shape in ["stack", "hstack"] {
            let (g, note) = draw(shape, &d, false, (600., 300.));
            let words: Vec<&str> =
                g.marks.iter().filter_map(|m| if let Mark::Word(w) = m { Some(w.text.as_str()) } else { None }).collect();
            assert!(words.contains(&"100%") && !words.iter().any(|t| ["150%", "120%", "200%"].contains(t)), "{shape}: {words:?}");
            assert!(!note.contains("途中まで"), "{note}");
        }
    }

    /// 割合にした値は、札にも目盛りにも % を付ける（「54.5」がロット数に読めた）。
    #[test]
    fn shares_wear_the_percent_sign() {
        let mut d = ans(3, 0);
        d["measures"][0]["show"] = json!("pct_total");
        for shape in ["pareto", "waterfall", "treemap"] {
            let (g, _) = draw(shape, &d, true, (600., 300.));
            let bare = |t: &str| t.parse::<f64>().is_ok();
            let words: Vec<&str> =
                g.marks.iter().filter_map(|m| if let Mark::Word(w) = m { Some(w.text.as_str()) } else { None }).collect();
            assert!(words.iter().any(|t| t.contains('%')) && !words.iter().any(|t| bare(t)), "{shape}: {words:?}");
        }
    }

    fn two_levels() -> Value {
        let mut cells = Vec::new();
        for (i, a) in ["生産", "保留"].iter().enumerate() {
            for (k, b) in ["A1100", "A3004", "A5052"].iter().enumerate() {
                cells.push(json!({"r": [a, b], "c": [], "v": [(20 - i * 12) + k]}));
            }
        }
        json!({"cells": cells, "dims": {"rows": [{"column": "区分", "part": ""}, {"column": "合金", "part": ""}], "cols": []},
            "measures": [{"agg": "count"}], "orders": [["生産", "保留"], ["A1100", "A3004", "A5052"]]})
    }

    /// 段が 2 つ以上のツリーマップ: 1 段目が同じ物は同じ色で隣どうし・四角の字は 2 段目から・1 段目の名前は凡例に。
    #[test]
    fn tiles_gather_by_the_first_level() {
        let (p, _) = draw("treemap", &two_levels(), false, (500., 300.));
        let names: Vec<&str> = p.legend.iter().flatten().map(|l| l.name.as_str()).collect();
        assert_eq!(names, ["生産", "保留"]);
        assert!(p.zones[..3].iter().all(|z| z.text.starts_with("生産")) && p.zones[3..].iter().all(|z| z.text.starts_with("保留")));
        let colors: std::collections::BTreeSet<u32> = ["生産 / A1100", "生産 / A5052"].iter().map(|n| color(&p, n)).collect();
        assert_eq!(colors.len(), 1);
        assert_ne!(color(&p, "生産"), color(&p, "保留"));
        let words: Vec<&str> = p.marks.iter().filter_map(|m| if let Mark::Word(w) = m { Some(w.text.as_str()) } else { None }).collect();
        assert!(words.contains(&"A3004") && !words.iter().any(|w| w.contains("生産")), "{words:?}");
        // 凡例の入らない低い図は、四角に名前の全部
        let (p, _) = draw("treemap", &two_levels(), false, (500., 120.));
        assert!(p.legend.is_empty());
        assert!(p.marks.iter().any(|m| matches!(m, Mark::Word(w) if w.text.starts_with("生産"))));
    }

    /// 名前の書けない四角を残さない: 入らない分は小さい方から「その他」へ。計は変わらない。1 つも入らなければ、わけを言う。
    #[test]
    fn every_tile_that_can_says_its_name() {
        let mut cells = Vec::new();
        for (i, a) in ["生産", "保留", "再処理", "検査待ち", "出荷待ち"].iter().enumerate() {
            for (k, b) in ["A1100", "A3004", "A5052"].iter().enumerate() {
                for (q, c) in ["一般用材", "箔地", "缶材"].iter().enumerate() {
                    cells.push(json!({"r": [a, b, c], "c": [], "v": [80 / (i * i + 1) + k * 2 + q]}));
                }
            }
        }
        let dim = |c: &str| json!({"column": c, "part": ""});
        let d = json!({"cells": cells, "dims": {"rows": [dim("区分"), dim("合金"), dim("用途")], "cols": []}, "measures": [{"agg": "count"}],
            "orders": [["生産", "保留", "再処理", "検査待ち", "出荷待ち"], ["A1100", "A3004", "A5052"], ["一般用材", "箔地", "缶材"]]});
        for (w, h) in [(410., 150.), (440., 200.), (560., 260.), (300., 170.)] {
            let (p, _) = draw("treemap", &d, false, (w, h));
            let words: Vec<&Word> = p.marks.iter().filter_map(|m| if let Mark::Word(w) = m { Some(w) } else { None }).collect();
            for m in &p.marks {
                let Mark::Box { x, y, w, h, title, .. } = m else { continue };
                let inside = |t: &&&Word| t.x >= *x && t.x < x + w && t.y > *y && t.y <= y + h;
                assert!(title.is_empty() || words.iter().filter(|t| inside(t)).count() > 0, "{w}x{h} {title}");
            }
            assert!((shares(&p) - 100.).abs() < 1.5, "{}", shares(&p));
        }
        let (p, _) = draw("treemap", &ans(700, 0), false, (300., 150.));
        assert!(p.empty.contains("小さすぎて描けません"), "{}", p.empty);
    }

    /// 平均などは列の段で積まない（棒の高さが何の数でもない）。違う値を積んだときは、そう言う。
    #[test]
    fn averages_are_not_piled() {
        let mut d = ans(3, 2);
        d["measures"] = json!([{"agg": "avg", "column": "重量"}]);
        for v in ["stack", "stack100", "hstack", "hstack100"] {
            assert!(draw(v, &d, true, (600., 300.)).0.empty.contains("足し上げる値"), "{v}");
        }
        let mut d = ans(3, 0);
        d["measures"] = json!([{"agg": "sum", "column": "重量"}, {"agg": "sum", "column": "数量"}]);
        d["cells"].as_array_mut().unwrap().iter_mut().for_each(|c| c["v"] = json!([5, 7]));
        assert!(draw("stack", &d, true, (600., 300.)).1.contains("違う値を足して積んでいます"));
    }

    /// 行の種類が多すぎて答えに来なかった分も「その他」に入れ、計は総計と同じ。
    #[test]
    fn cut_rows_still_add_up() {
        let mut d = ans(2000, 0);
        d["cells"].as_array_mut().unwrap().push(json!({"r": [], "c": [], "v": [2_500_000]}));
        d["truncated"] = json!({"rows": 2345, "cols": false});
        for v in ["donut", "pareto", "waterfall"] {
            let (p, _) = draw(v, &d, false, (600., 300.));
            let all = tips(&p).into_iter().find(|t| t.starts_with("その他")).unwrap().to_string();
            let own = tips(&p).iter().filter(|t| t.starts_with('行')).count();
            assert!(all.starts_with(&format!("その他（{} 件）", 2345 - own)), "{v} {all} {own}");
        }
        assert!(tips(&draw("waterfall", &d, false, (600., 300.)).0).iter().any(|t| t.starts_with("計: 2,500,000")));
    }

    /// 低い図でも、どの色が何かが分かる（凡例を出す。入らなければ、探し方を言う）。
    #[test]
    fn colors_are_always_named() {
        for (cols, h) in [(3, 110.), (12, 110.), (3, 70.)] {
            let (p, note) = draw("hstack100", &ans(3, cols), false, (380., h));
            let named = p.legend.iter().flatten().filter(|l| l.mark != trend::LegMark::More).count();
            assert_eq!(note.contains("色の名前は、棒を指すと出ます"), named < cols, "{cols} {h} {named}");
        }
    }

    /// 並べたドーナツの輪は、名前の長さが違っても同じ大きさ。
    #[test]
    fn rings_are_the_same_size() {
        let many = |d: &Value, w: f32| {
            let wide = |t: &str, fs: f32, _: bool| t.chars().count() as f32 * fs * 0.8;
            plot(&json!({"visual": "donut", "source": "lot", "fmt": {}, "_many": true}), d, w, 160., &wide)
        };
        let ring = |name: &str, w: f32| {
            let mut d = ans(4, 0);
            d["orders"][0][3] = json!(name);
            d["cells"][3]["r"] = json!([name]);
            let (p, _) = many(&d, w);
            let xs = p.marks.iter().filter_map(|m| {
                if let Mark::Area { pts, .. } = m {
                    Some(pts.iter().map(|q| q.0).fold(0., f32::max))
                } else {
                    None
                }
            });
            xs.fold(0., f32::max)
        };
        for w in [216., 300.] {
            assert_eq!(ring("短", w), ring("とても長い名前の設備", w));
        }
    }

    /// ドーナツは、右の一覧に名前の入る数まで分け、残りは件数の分かる 1 つに（色だけで名前の無い分が輪に無い）。
    #[test]
    fn the_ring_counts_what_is_left() {
        let (p, _) = draw("donut", &ans(30, 0), false, (300., 100.)); // 9 つと「その他（21 件）」
        let words: Vec<&str> = p.marks.iter().filter_map(|m| if let Mark::Word(w) = m { Some(w.text.as_str()) } else { None }).collect();
        let own = words.iter().filter(|t| t.starts_with('行')).count();
        assert!(words.iter().any(|t| t.contains(&format!("その他（{}）", 30 - own))), "{own} {words:?}");
        assert_eq!(p.marks.iter().filter(|m| matches!(m, Mark::Area { .. })).count(), own + 1, "輪の分と一覧の行が同じ数");
        assert!(p.marks.iter().all(|m| !matches!(m, Mark::Word(w) if w.y > 100.)), "一覧の行が図の下へ出ない");
        assert_eq!(own + 1, 5, "高さに入る行の数");
    }

    /// 100% 積み上げの割合は、棒に入らなければ小数を省いて書く。書けない物があれば、そう言う。
    #[test]
    fn shares_drop_the_decimals_before_the_word() {
        let show = |w: f32| {
            let wide = |t: &str, fs: f32, _: bool| t.chars().count() as f32 * fs * 0.6;
            let (p, note) = plot(&json!({"visual": "stack100", "fmt": {"labels": "top"}}), &ans(10, 2), w, 300., &wide);
            let words: Vec<String> =
                p.marks.iter().filter_map(|m| if let Mark::Word(w) = m { Some(w.text.clone()) } else { None }).collect();
            (words, note)
        };
        assert!(show(900.).0.contains(&"33.3%".to_string()));
        let (words, note) = show(420.);
        assert!(!words.contains(&"33.3%".to_string()), "1 枚の中に小数と整数が混ざる");
        assert!(words.contains(&"33%".to_string()) && !note.contains("入らない数"), "{words:?} {note}");
        assert!(show(200.).1.contains("入らない数は、棒を指すと出ます"));
    }

    /// 名前の入らない小さい四角は並べず「その他」へ。日付は短い形で書く。
    #[test]
    fn small_tiles_go_to_the_rest() {
        let (p, note) = draw("treemap", &ans(60, 0), false, (300., 120.));
        let small = p.marks.iter().filter(|m| matches!(m, Mark::Box { w, h, key: Some(_), .. } if w * h < 700.)).count();
        assert_eq!(small, 0);
        assert!(note.contains("小さい分は「その他」に") && (shares(&p) - 100.).abs() < 1.5, "{note} {}", shares(&p));
        let mut d = ans(3, 0);
        d["dims"]["rows"][0] = json!({"column": "@workday", "part": ""});
        for (i, k) in ["2026-09-20", "2026-09-21", "2026-09-22"].iter().enumerate() {
            d["cells"][i]["r"] = json!([k]);
            d["orders"][0][i] = json!(k);
        }
        for v in ["treemap", "donut"] {
            let (p, _) = draw(v, &d, false, (300., 90.));
            assert!(p.marks.iter().any(|m| matches!(m, Mark::Word(w) if w.text == "9/21")), "{v}");
        }
    }
}

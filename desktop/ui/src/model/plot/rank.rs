//! 積み重ねて読む形: パレート図（大きい順の棒と累積の割合）・滝グラフ（前の棒の終わりから積み増す）。今の画面の paretoChart・waterfallChart と同じ数。

use super::super::bubble::{nice_range, range_fix};
use super::super::panel::{self, fixed_range, frac_of, s};
use super::super::tip::{Area, Zone};
use super::super::trend::{self, dash_runs, fr_of, head_fmt, in_fit, Key, Leg, LegMark};
use super::super::{fmt, series};
use super::{leg, notes, pct, At, Draw, Frame, Plot, Tone, REST};
use serde_json::Value;

/// 項目 1 つ（key が無いのは、まとめた「その他」と「計」）。
struct Item {
    name: String,
    v: f64,
    key: Option<Key>,
    /// 低い図の横の字（件数を省く。件数は説明の字に出る）
    short: Option<String>,
}

impl Item {
    /// 並びの後ろを 1 つにまとめる（足し上げる値だけ）。
    /// more … 答えに来なかった行の分（値と種類の数）。
    fn rest(xs: &[Item], more: Option<(f64, usize)>) -> Item {
        let (left, kinds) = more.unwrap_or((0., 0));
        let sum = xs.iter().map(|x| x.v).sum::<f64>() + left;
        Item { name: format!("その他（{} 件）", xs.len() + kinds), v: sum, key: None, short: Some("その他".into()) }
    }
    /// 日付の並びの古い方を 1 つにまとめる（いつまでの分かを名前に出す）。
    fn until(xs: &[Item]) -> Item {
        let last = xs.last().map_or("", |x| &x.name);
        Item { name: format!("{last} まで（{} 件）", xs.len()), short: Some(format!("〜{last}")), ..Item::rest(xs, None) }
    }
}

/// 横の字: まとめた分は、低い図（設備ごとに並べた図など）では短く書く（「その…」と切れない）。
fn tick(c: &Draw, x: &Item) -> String {
    x.short.clone().filter(|t| c.h < 150. || t.starts_with('〜')).unwrap_or_else(|| x.name.clone())
}

/// どの項目（まとめた分を除く）にも共通の、名前の 1 段目。段が 1 つ・項目が 1 つ・違うものが混じるなら空。
fn common_head(xs: &[Item]) -> String {
    let mut own = xs.iter().filter(|x| x.key.is_some()).map(|x| x.name.split_once(" / ").map(|p| p.0));
    let Some(Some(first)) = own.next() else { return String::new() };
    let rest: Vec<_> = own.collect();
    if !rest.is_empty() && rest.iter().all(|x| *x == Some(first)) {
        first.to_string()
    } else {
        String::new()
    }
}

/// 棒の上の値の置き場（字・真ん中・下の線・大事さ）。数は途中で切らない（「+1…」は別の数に読める）: 隣と重なるときは大事な方だけ書く。
type Top = (String, f32, f32, f64);

/// 書けない値があれば、そう言う字を返す。
pub(super) fn write_tops(c: &mut Draw, tops: Vec<Top>) -> &'static str {
    let wide: Vec<f32> = tops.iter().map(|t| c.wide(&t.0, c.fs, true) + 4.).collect();
    let mut ord: Vec<usize> = (0..tops.len()).collect();
    ord.sort_by(|a, b| tops[*b].3.total_cmp(&tops[*a].3));
    let mut on: Vec<usize> = Vec::new();
    for i in ord {
        let hit = |k: &usize| (tops[*k].1 - tops[i].1).abs() < (wide[*k] + wide[i]) / 2. && (tops[*k].2 - tops[i].2).abs() < c.fs + 1.;
        if !on.iter().any(hit) {
            on.push(i);
        }
    }
    let all = on.len() < tops.len();
    on.sort_unstable();
    for i in on {
        let (t, x, y, _) = &tops[i];
        c.word(t.clone(), (*x, *y), wide[i] + 2., At::Middle, Tone::Value);
    }
    // 並べた小さな図は、頼んだとき（棒の中にも書く）だけ言う（積み上げと同じ）
    if all && (c.inside || c.p["_many"] != true) {
        super::NARROW
    } else {
        ""
    }
}

/// 80% の破線を引く。値の字に掛かる所は切る（字の真ん中を線が貫くと、数が読めない）。under … 線を入れる重なりの順。
fn line_around(c: &mut Draw, (x0, x1, y): (f32, f32, f32), color: u32, under: usize) {
    let mut gaps: Vec<(f32, f32)> = c.out.marks[under..]
        .iter()
        .filter_map(|m| match m {
            super::Mark::Word(w) if matches!(w.at, At::Middle) && w.rot == 0 && y > w.y - w.fs - 1. && y < w.y + 4. => {
                let half = c.wide(&w.text, w.fs, w.bold) / 2. + 3.;
                Some((w.x - half, w.x + half))
            }
            _ => None,
        })
        .collect();
    gaps.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (end, mut from) = (c.out.marks.len(), x0);
    for (a, b) in gaps.into_iter().chain([(x1, x1)]) {
        if a - from > 2. {
            dash_runs(&[(from, y), (a.min(x1), y)], 5., 4.).into_iter().for_each(|l| c.line(l, Tone::Raw(color), 1.));
        }
        from = from.max(b);
    }
    let own = c.out.marks.split_off(end);
    c.out.marks.splice(under..under, own);
}

/// まとめた分の値は、棒の下の方に書く（棒の上は「計」の字や累積の線と重なり、いちばん大きい値だけが読めなかった）。
/// bar … 棒の真ん中・下の線・高さ。gap … 隣の棒の手前まで使える幅。書けなければ false。
fn rest_word(c: &mut Draw, t: &str, (cx, base, h): (f32, f32, f32), gap: f32) -> bool {
    let w = c.wide(t, c.fs, true) + 2.;
    let fits = h >= c.fs + 10. && w <= gap;
    if fits {
        c.word(t, (cx, base - 8.), w + 2., At::Middle, Tone::Value);
    }
    fits
}

/// 値の字の横と、累積の線の間に空ける幅
const SIDE: f32 = 4.;

/// 累積の線（と点）が、真ん中 x・下の線 y の字に掛かるか。
pub(super) fn touches(pts: &[(f32, f32)], (x, y): (f32, f32), half: f32, fs: f32) -> bool {
    let (l, r) = (x - half - SIDE, x + half + SIDE);
    pts.windows(2).any(|p| {
        let (a, b) = (p[0], p[1]);
        let (from, to) = (a.0.max(l), b.0.min(r));
        let at = |x: f32| a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0);
        from <= to && at(from).min(at(to)) <= y + 7. && at(from).max(at(to)) >= y - fs - 5.
    })
}

/// パレート図の棒の値の字の置き場（真ん中・下の線・棒の中か）。棒の上（すぐ上に線があれば線の上）→ 少し横 → 離れた線の上 → 棒の中の順に、線の掛からない所を探す。
/// (bw, h, base) … 棒の太さ・高さ・底。
fn spot(pts: &[(f32, f32)], i: usize, half: f32, (bw, h, base): (f32, f32, f32), fs: f32) -> (f32, f32, bool) {
    let (cx, top) = (pts[i].0, base - h - 5.);
    // 線の上へよけるのは、すぐ上のときだけ先に（離れると、線の値に見える）
    let over = above_line(pts, i, half, top, fs);
    if let Some(y) = over.filter(|y| top - y < 9.) {
        return (cx, y, false);
    }
    // 急に上がる線は字の右だけに掛かるので、左へ少しずらせばよけられる
    let near = Some(pts[i].1 - 11.).filter(|y| *y > top - 25. && *y < top);
    let beside = [3., 5., 7.].iter().flat_map(|k| [Some(top), near].into_iter().flatten().map(move |y| (cx - k, y)));
    let fits = h >= 16. && half * 2. <= bw - 2.;
    let slack = (bw / 2. - half - 1.).max(0.);
    let inside = [0., slack / 2., slack].map(|k| (cx - k, base - h + 13.));
    let free = |at: &(f32, f32)| !touches(pts, *at, half, fs);
    let out = beside.into_iter().find(free).map(|(x, y)| (x, y, false)).or(over.map(|y| (cx, y, false)));
    out.or_else(|| inside.into_iter().filter(|_| fits).find(free).map(|(x, y)| (x, y, true))).unwrap_or((
        cx,
        if fits { base - h + 13. } else { top },
        fits,
    ))
}

/// 累積の線が値の字に掛かるとき、線の上へよける高さ（掛からなければそのまま。よけると棒から離れすぎるときは None）。
fn above_line(pts: &[(f32, f32)], i: usize, half: f32, y: f32, fs: f32) -> Option<f32> {
    let (cx, half) = (pts[i].0, half + SIDE);
    let on = |a: (f32, f32), b: (f32, f32), x: f32| a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0);
    let mut ys = vec![pts[i].1];
    ys.extend(i.checked_sub(1).map(|p| on(pts[p], pts[i], (cx - half).max(pts[p].0))));
    ys.extend(pts.get(i + 1).map(|n| on(pts[i], *n, (cx + half).min(n.0))));
    let (hi, lo) = ys.iter().fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
    // 線の太さと字の縁の分も空ける
    if lo < y - fs - 5. || hi > y + 7. {
        return Some(y);
    }
    (y - hi < 24.).then_some(hi - 7.)
}

/// 横の字: 上の段の日付も短い形で書く（「2026-09-28 / 作業者A」は傾けても「2026…」で切れ、どれか分からない）。
pub(super) fn short_name(c: &Draw, r: &[String]) -> String {
    let xd = s(&c.p["fmt"], "xdate");
    let day = |i: usize| series::day_name(c.d, &r[..=i], xd);
    if (0..r.len().saturating_sub(1)).all(|i| day(i).is_none()) {
        return series::cat_name(c.d, r, xd);
    }
    series::short_leaf(c.d, r, 0, xd)
}

/// 描く行・切った知らせ・来た行の数（値の無い行も数える。答えの上限に届いたかを、これで見る）。
fn items(c: &Draw) -> (Vec<Item>, String, usize) {
    let (rows, cut) = series::fit_rows(c.p, c.d, usize::MAX);
    let one = |r: Vec<String>| {
        let v = c.value(&r, &[], c.j)?;
        Some(Item { name: short_name(c, &r), v, key: Some(Key { r, c: Vec::new(), m: c.j }), short: None })
    };
    let came = rows.len();
    (rows.into_iter().filter_map(one).collect(), cut, came)
}

/// 80% の線（ここまでに入る棒を濃くする）
const LINE80: f64 = 0.8;

/// パレート図: 値の大きい順の棒と、累積の割合の折れ線（右の目盛り）・80% の線。
/// 描き切れない分は「その他」にまとめる（平均などは足せないので、先頭だけを描く）。割合は、いつも全部の行で割る。
pub(super) fn pareto(mut c: Draw) -> (Plot, String) {
    let (mut xs, cut, came) = items(&c);
    let minus = xs.iter().any(|x| x.v < 0.);
    xs.retain(|x| x.v > 0.);
    if xs.is_empty() {
        return c.none("パレート図にできる値（0 より大きい値）がありません。");
    }
    xs.sort_by(|a, b| b.v.total_cmp(&a.v));
    let base = trend::ser_colors(c.p, c.d);
    // 並べた図の線は、どの設備でも同じ色（棒は設備の色）
    let many = c.p["_many"] == true;
    let (bar, line, add) = (base[0], if many { TOTAL } else { base[1 % base.len()] }, c.adds());
    let (x0, x1, y0) = (44., c.w - if add { 44. } else { 10. }, if c.top { 24. } else { 14. });
    let most = xs.len().min((((x1 - x0) / 38.).floor() as usize).clamp(5, 30));
    let (kinds, sum) = (c.kinds_drawn(came, xs.len()), xs.iter().map(|x| x.v).sum::<f64>());
    let unseen = c.unseen(came, sum, false);
    let total = sum + unseen.map_or(0., |x| x.0);
    if xs.len() > most || unseen.is_some() {
        let tail = xs.split_off(if add { (most - 1).min(xs.len()) } else { most });
        if add {
            xs.push(Item::rest(&tail, unseen));
        }
    }
    // 描いた項目の 1 段目が全部同じなら、横の字から省いて凡例に 1 回だけ書く（長い名前が切れて、どれか分からなかった）
    let head = common_head(&xs);
    let who = if head.is_empty() { c.meas_name() } else { format!("{}（{head}）", c.meas_name()) };
    let mut keys = vec![leg(&who, bar)];
    if add {
        keys.push(Leg { mark: LegMark::Line, ..leg("累積の割合（右）", line) });
    }
    c.legend(keys);
    let shown = !c.out.legend.is_empty();
    let mut run = 0.;
    let cum: Vec<f64> = xs.iter().map(|x| (run += x.v, run / total).1).collect();
    let k80 = cum.iter().position(|v| *v >= LINE80 - 1e-9).unwrap_or(cum.len() - 1);
    let short = |t: String| t.strip_prefix(&format!("{head} / ")).filter(|_| shown && !head.is_empty()).map(String::from).unwrap_or(t);
    let names: Vec<String> = xs.iter().map(|x| short(tick(&c, x))).collect();
    let (x0, ca) = c.roomy_axis(&names, x0, x1);
    let f = Frame { x0, x1, y0, y1: c.h - c.below(&ca) };
    // 目盛りは項目の大きさで決める（まとめた「その他」は大きくなりやすく、合わせると項目の棒が潰れて比べられない）
    let own = || xs.iter().filter(|x| x.key.is_some()).map(|x| x.v);
    let top = c.range(own().fold(0., f64::max), own().all(|v| v.fract() == 0.)).1;
    let whole = trend::whole_top(own(), top, 0.);
    let ticks: Vec<_> = Draw::steps(f.ih(), (0., top), whole).iter().map(|k| (*k, head_fmt(&c.nf, 0., top, *k))).collect();
    c.y_axis(&f, &ticks);
    let yp = |p: f64| f.y1 - f.ih() * p as f32;
    // 右の目盛りに 80% を足し、字が重なる目盛り（75%）は書かない（図の中に書くと、累積の線に掛かって読めない）
    let near = |k: f32| (k - LINE80 as f32).abs() * f.ih() < c.fs + 2.;
    let right: Vec<f32> = fr_of(f.ih(), 0.).iter().copied().filter(|k| !near(*k)).collect();
    if add {
        c.word("80%", (f.x1 + 6., yp(LINE80) + 4.), 36., At::Start, Tone::Raw(line));
        for k in &right {
            c.word(format!("{}%", k * 100.), (f.x1 + 6., yp(f64::from(*k)) + 4.), 36., At::Start, Tone::Axis);
        }
    }
    let gw = f.iw() / xs.len() as f32;
    let bw = (gw * 0.78).clamp(4., 48.);
    let mid = |i: usize| f.x0 + gw * (i as f32 + 0.5);
    let pts: Vec<_> = cum.iter().enumerate().map(|(i, v)| (mid(i), yp(*v))).collect();
    let (mut words, mut tops, mut rests, mut cut_off) = (Vec::new(), Vec::new(), Vec::new(), false);
    let mut past = false; // 書式で決めた縦軸の範囲を、項目の棒が超えた
    for (i, x) in xs.iter().enumerate() {
        let (h, cx) = (f.ih() * frac_of(x.v.min(top), 0., top), mid(i));
        // 色と説明は、短くしない名前で（横の字は 9/21・説明は 2026/09/21(月)。書式の色の名前も短くしない名前）
        let who = x.key.as_ref().map_or_else(|| x.name.clone(), |k| series::leaf_name(c.d, &k.r, 0));
        let color = if x.key.is_none() { REST } else { c.color(&who, bar) };
        let op = if !add || i <= k80 || x.key.is_none() { 1. } else { 0.55 };
        let share = if add { format!("（{}・累積 {}）", pct(x.v / total), pct(cum[i])) } else { String::new() };
        let title = format!("{who}: {}{share}", fmt::num(x.v));
        c.bar((cx - bw / 2., f.y1 - h, bw, h), color, op, x.key.clone(), title);
        let t = c.lf.tag(x.v);
        if x.key.is_none() && c.top {
            rests.push((t.clone(), (cx, f.y1, h)));
        }
        if x.v > top {
            // 目盛りを超える棒（まとめた「その他」・書式で決めた範囲の外）: 上まで描いて切れ目を入れる
            cut_off |= x.key.is_none();
            past |= x.key.is_some();
            c.tear((cx, f.y0 + 14.), bw / 2., false);
        }
        if x.key.is_none() {
            continue;
        }
        let fits = h >= 16. && in_fit(&t, bw);
        let (x, y, inner) = if add { spot(&pts, i, c.wide(&t, c.fs, true) / 2., (bw, h, f.y1), c.fs) } else { (cx, f.y1 - h - 5., false) };
        if fits && c.inside {
            words.push((t, (cx, f.y1 - h + 13.), bw, super::on(color)));
        } else if inner && c.top {
            words.push((t, (x, y), bw, super::on(color)));
        } else if c.top {
            tops.push((t, x, y, xs[i].v));
        }
    }
    let under = c.out.marks.len(); // 80% の線は、値の字を置いてから、この下に引く
    if add {
        c.line(pts.clone(), Tone::Raw(line), 2.2);
    }
    for (at, v) in pts.into_iter().zip(&cum).filter(|_| add) {
        c.dot(at, 3.9, Tone::Raw(line));
        c.dot(at, 2.1, Tone::Surface);
        c.out.zones.push(Zone::new(Area::Rect(at.0 - 5., at.1 - 5., 10., 10.), format!("累積 {}", pct(*v))));
    }
    c.cats(&f, &ca);
    words.into_iter().for_each(|(t, at, w, tone)| {
        c.word(t, at, w, At::Middle, tone);
    });
    for (t, (cx, base, h)) in rests {
        if !rest_word(&mut c, &t, (cx, base, h), gw - 2.) {
            // 幅が足りなければ、累積の点の上（棒の上は線が通る）
            tops.push((t, cx, (base - h).min(yp(1.)) - 9., f64::MAX));
        }
    }
    let missed = write_tops(&mut c, tops);
    if add {
        line_around(&mut c, (f.x0, f.x1, yp(LINE80)), line, under);
    }
    // 「その他」まで足さないと 80% に届かないときは、描いた棒の分だけを言う（まとめた分を 1 件と数えない）
    let note = if !add {
        let few = if kinds > xs.len() { format!("上位 {} / {kinds} 件・", xs.len()) } else { String::new() };
        format!("大きい順・{few}{}は足せないので、累積の割合は出しません", super::no_sum_name(&c.measures()[c.j]))
    } else if k80 + 1 == xs.len() && xs[k80].key.is_some() {
        "大きい順".to_string() // 全部の棒が濃いときは、上位を選ぶ役に立たない
    } else if xs[k80].key.is_some() {
        format!("大きい順・上位 {} 件で {}（濃い棒）", k80 + 1, pct(cum[k80]))
    } else {
        let part = if k80 > 0 { cum[k80 - 1] } else { 0. };
        format!("大きい順・上位 {k80} 件で {}（80% には届きません）", pct(part))
    };
    // 上位 n を決めた図は、その n 件で割る（ドーナツと同じ）。全部の中の割合と読まれないように言う
    let some = if add && !cut.is_empty() { "割合は、描いた分の中で" } else { "" };
    let note =
        note.strip_prefix("大きい順").filter(|_| cut.starts_with("大きい順")).map_or(note.clone(), |x| x.trim_start_matches('・').into());
    let broken = if past {
        super::PAST
    } else if cut_off {
        super::BROKEN
    } else {
        ""
    };
    let zero = if c.p["fmt"]["ymin"].as_f64().is_some_and(|v| v > 0.) { super::FROM_ZERO } else { "" };
    let which = if many && add && !shown { super::CUM } else { "" };
    let untold = c.untold(total, minus, came);
    let picked = c.picked();
    (c.out, notes(&[&cut, &note, some, broken, zero, which, missed, &untold, &picked]))
}

/// 増加・減少・計の色（意味の色。系列の色の組に左右されない）
const UP: u32 = 0x2f7d78;
const DOWN: u32 = 0xc9564a;
const TOTAL: u32 = 0x4f5d69;

/// 滝グラフの積んだ所の端（下・上。どちらも 0 を含む）。設備ごとに並べる図の目盛りをそろえるのに使う。
pub fn reach(p: &Value, d: &Value) -> (f64, f64) {
    let c = Draw::new(p, d, (0., 0.), &|_, _, _| 0.);
    if c.measures().is_empty() {
        return (0., 0.);
    }
    let mut run = 0.;
    panel::extent(items(&c).0.iter().map(|x| (run += x.v, run).1))
}

/// 行が日付などの順に並んでいるか（入らない分は、新しい方を残して古い方をまとめる）。
fn by_time(c: &Draw, xs: &[Item]) -> bool {
    let rows = panel::arr(&c.d["dims"]["rows"]); // 空欄は並びの端に来るので、日付の鍵だけで見る
    let days: Vec<&str> =
        xs.iter().filter_map(|x| x.key.as_ref().map(|k| k.r[0].as_str())).filter(|k| k.starts_with(|c: char| c.is_ascii_digit())).collect();
    rows.len() == 1 && panel::is_time_dim(&rows[0]) && !days.is_empty() && days.windows(2).all(|w| w[0] <= w[1])
}

/// 滝グラフ（ウォーターフォール）: 行の並びのまま、前の棒の終わりから積み増す。足し上げる値なら、終わりに「計」の棒を立てる。
pub(super) fn waterfall(mut c: Draw) -> (Plot, String) {
    let (mut xs, cut, came) = items(&c);
    if xs.is_empty() {
        return c.none("ウォーターフォール図にできる値がありません。");
    }
    let add = c.adds();
    let (up, down, all) = (c.color("増加", UP), c.color("減少", DOWN), c.color("計", TOTAL));
    let mut keys = vec![leg("▲ 増加", up), leg("▼ 減少", down)];
    keys.extend(add.then(|| leg("計", all)));
    c.legend(keys);
    let (x0, x1, y0) = (44., c.w - 10., if c.top { 26. } else { 14. });
    let most = (((x1 - x0) / 30.).floor() as usize).clamp(3, 40) - usize::from(add);
    let n = xs.len();
    let mut few = String::new();
    let unseen = if add { c.unseen(came, xs.iter().map(|x| x.v).sum(), true) } else { None };
    if n > most || unseen.is_some() {
        if add && unseen.is_none() && by_time(&c, &xs) {
            let new = xs.split_off(n - (most - 1));
            xs = std::iter::once(Item::until(&xs)).chain(new).collect();
        } else if add {
            let tail = xs.split_off((most - 1).min(n));
            xs.push(Item::rest(&tail, unseen));
        } else {
            xs.truncate(most);
            few = format!("{} / {} 件を描いています", xs.len(), c.kinds_drawn(came, n));
        }
    }
    // 棒: 始まり・終わり・項目（計は None）
    let mut run = 0.;
    let mut bars: Vec<(f64, f64, Option<&Item>)> = xs
        .iter()
        .map(|x| {
            let from = run;
            run += x.v;
            (from, run, Some(x))
        })
        .collect();
    if add {
        bars.push((0., run, None));
    }
    let same = panel::arr(&c.p["_extent"]).iter().filter_map(Value::as_f64);
    let (lo0, hi0) = panel::extent(bars.iter().flat_map(|b| [b.0, b.1]).chain(same));
    let names: Vec<String> = bars.iter().map(|b| b.2.map_or("計".into(), |x| tick(&c, x))).collect();
    let (x0, ca) = c.roomy_axis(&names, x0, x1);
    // 「計」が目盛りの上の端に近いとき、隣の「その他」の数を 1 段上に書く所を空ける（いちばん大きい棒の数だけが消えた）
    let two = c.top && add && xs.last().is_some_and(|x| x.key.is_none()) && hi0 >= c.range(hi0, false).1 * 0.9;
    let y0 = if two { y0 + c.fs } else { y0 };
    let f = Frame { x0, x1, y0, y1: c.h - c.below(&ca) };
    let fm: &Value = &c.p["fmt"];
    let (lo, top, ticks) = if lo0 < 0. && !fixed_range(fm) {
        let (lo, hi, ts) = range_fix(fm, nice_range(lo0, hi0));
        (lo, hi, ts.iter().map(|t| (frac_of(*t, lo, hi), c.nf.tag(*t))).collect::<Vec<_>>())
    } else {
        let (lo, top) = c.range(hi0, bars.iter().all(|b| b.1.fract() == 0.));
        let whole = trend::whole_top(bars.iter().map(|b| b.1), top, lo);
        (lo, top, Draw::steps(f.ih(), (lo, top), whole).iter().map(|k| (*k, head_fmt(&c.nf, lo, top, *k))).collect())
    };
    c.y_axis(&f, &ticks);
    let y = |v: f64| f.y1 - f.ih() * frac_of(v, lo, top);
    let gw = f.iw() / bars.len() as f32;
    let bw = (gw * 0.7).clamp(4., 56.);
    let sign = |v: f64, t: String| {
        format!(
            "{}{t}",
            if v > 0. {
                "+"
            } else if v < 0. {
                "−"
            } else {
                ""
            }
        )
    };
    let (mut words, mut tops, mut past) = (Vec::new(), Vec::new(), "");
    for (i, (from, to, item)) in bars.iter().enumerate() {
        let cx = f.x0 + gw * (i as f32 + 0.5);
        let (a, b) = (y(from.max(*to)), y(from.min(*to)));
        let v = to - from;
        let (color, word) = match item {
            None => (all, "計"),
            Some(x) if x.key.is_none() => (REST, if v >= 0. { "増加" } else { "減少" }),
            _ if v == 0. => (up, "増減なし"),
            _ if v > 0. => (up, "増加"),
            _ => (down, "減少"),
        };
        let amount = format!("{}{}", if item.is_some() && v > 0. { "+" } else { "" }, fmt::num(v));
        // 説明の日付は、ほかの形と同じ長い形（横の字は短い）
        let who = item.map_or("計".into(), |x| x.key.as_ref().map_or(x.name.clone(), |k| series::leaf_name(c.d, &k.r, 0)));
        let title = format!("{who}: {amount}（{word}・{} → {}）", fmt::num(*from), fmt::num(*to));
        // 前の棒の終わりとつなぐ点線
        if i > 0 {
            let at = y(if item.is_some() { *from } else { *to });
            dash_runs(&[(cx - gw + bw / 2., at), (cx - bw / 2., at)], 2., 2.).into_iter().for_each(|l| c.line(l, Tone::Base, 1.));
        }
        let h = (b - a).max(1.);
        c.bar((cx - bw / 2., a, bw, h), color, 1., item.and_then(|x| x.key.clone()), title);
        let (over, under) = (super::beyond(from.max(*to), top), super::beyond(-from.min(*to), -lo));
        if over || under {
            past = super::PAST;
            if h > 24. {
                c.tear((cx, if over { f.y0 + 10. } else { f.y1 - 10. }), bw / 2., false);
            }
        }
        let t = if item.is_some() { sign(v, c.lf.tag(v.abs())) } else { c.lf.tag(v) };
        if c.inside && h >= 16. && in_fit(&t, bw) {
            words.push((t, (cx, a + 13.), bw, super::on(color)));
        } else if c.top && item.is_some_and(|x| x.key.is_none()) && rest_word(&mut c, &t, (cx, b, h), gw * 1.3 - 4.) {
            // まとめた分は棒の中に書けた
        } else if c.top && i + 2 == bars.len() && item.is_some_and(|x| x.key.is_none()) {
            // 幅が足りないときは、隣の「計」の字の 1 段上に
            tops.push((t, cx, a - 7. - c.fs, f64::MAX));
        } else if c.top {
            tops.push((t, cx, a - 5., if item.is_some() { v.abs() } else { f64::MAX }));
        }
    }
    c.cats(&f, &ca);
    if lo < 0. {
        c.line(vec![(f.x0, y(0.)), (f.x1, y(0.))], Tone::Base, 1.);
    }
    c.refs(&f, y, &[]);
    words.into_iter().for_each(|(t, at, w, tone)| {
        c.word(t, at, w, At::Middle, tone);
    });
    let missed = write_tops(&mut c, tops);
    let no = if add { String::new() } else { format!("{}は足し上げられないので、計の棒は出しません", c.meas_name()) };
    let untold = if add { c.untold(run, false, came) } else { String::new() };
    (c.out, notes(&[&cut, &few, &no, missed, &untold, past]))
}

#[cfg(test)]
mod tests {
    use super::super::{plot, Mark};
    use super::*;
    use serde_json::json;

    fn ans(vals: &[f64], agg: &str) -> Value {
        let name = |i: usize| format!("行{i:02}");
        let cells: Vec<Value> = vals.iter().enumerate().map(|(i, v)| json!({"r": [name(i)], "c": [], "v": [v]})).collect();
        let orders: Vec<String> = (0..vals.len()).map(name).collect();
        json!({"cells": cells, "dims": {"rows": [{"column": "設備", "part": ""}], "cols": []},
            "measures": [{"agg": agg, "column": "重量"}], "orders": [orders]})
    }

    fn draw(visual: &str, d: &Value, w: f32) -> (Plot, String) {
        let wide = |t: &str, fs: f32, _: bool| t.chars().map(|c| if c.is_ascii() { 0.58 } else { 1. }).sum::<f32>() * fs;
        plot(&json!({"visual": visual, "source": "lot", "fmt": {}}), d, w, 300., &wide)
    }

    fn tips(p: &Plot) -> Vec<&str> {
        p.zones.iter().map(|z| z.text.as_str()).collect()
    }

    /// パレート図: 割合と累積は全部の行で割り、入らない分は「その他」に。濃い棒は累積 80% まで。
    #[test]
    fn pareto_shares_the_whole() {
        let vals: Vec<f64> = (1..=40).map(f64::from).collect();
        let (p, note) = draw("pareto", &ans(&vals, "count"), 400.);
        let t = tips(&p);
        assert!(t[0].starts_with("行39: 40（4.9%・累積 4.9%）"), "{}", t[0]);
        let rest = t.iter().find(|x| x.starts_with("その他")).expect("その他がある");
        assert!(rest.ends_with("・累積 100.0%）"), "{rest}");
        assert!(note.contains("上位 7 件で 31.6%（80% には届きません）"), "{note}");
        let (p, note2) = draw("pareto", &ans(&[50., 35., 10., 5.], "count"), 600.);
        let ops: Vec<f32> =
            p.marks.iter().filter_map(|m| if let Mark::Box { op, styled: true, .. } = m { Some(*op) } else { None }).collect();
        assert_eq!(ops, [1., 1., 0.55, 0.55]);
        assert!(note.contains("大きい順") && note2.contains("上位 2 件で 85.0%"), "{note} {note2}");
    }

    /// 1 段目が全部同じ長い名前は、横の字から省いて凡例に 1 回だけ書く（説明の字は全部の名前）。違うものが混じれば省かない。
    #[test]
    fn a_shared_first_level_is_said_once() {
        for (last, said) in [("生産", true), ("保留", false)] {
            let names = [["生産", "A3004"], ["生産", "A1100"], [last, "A5052"]];
            let cells: Vec<Value> = names.iter().enumerate().map(|(i, r)| json!({"r": r, "c": [], "v": [9 - i]})).collect();
            let d = json!({"cells": cells, "dims": {"rows": [{"column": "区分", "part": ""}, {"column": "合金", "part": ""}], "cols": []},
                "measures": [{"agg": "count"}], "orders": [["生産", "保留"], ["A1100", "A3004", "A5052"]]});
            let (p, _) = draw("pareto", &d, 600.);
            let words: Vec<&str> =
                p.marks.iter().filter_map(|m| if let Mark::Word(w) = m { Some(w.text.as_str()) } else { None }).collect();
            assert_eq!(p.legend[0][0].name.contains("（生産）"), said, "{:?}", p.legend[0][0].name);
            assert_eq!(words.contains(&"A3004"), said, "{words:?}");
            assert!(tips(&p)[0].starts_with("生産 / A3004: 9"));
        }
    }

    /// 足せない・足せるのわけは、値のとおりに言う: 累計は「表し方」・総計に対する % は足して計になる。書式の縦軸の範囲は、パレート図でも効く。
    #[test]
    fn the_reason_fits_the_value() {
        let mut d = ans(&[50., 30., 20.], "count");
        d["measures"][0]["show"] = json!("cum");
        assert!(draw("pareto", &d, 500.).1.contains("表し方「累計」の値は足せないので"));
        d["measures"][0]["show"] = json!("pct_total");
        let (p, note) = draw("waterfall", &d, 500.);
        assert!(tips(&p).last().is_some_and(|t| t.starts_with("計: 100")) && note.is_empty(), "{note}");
        let high = |ymax: Value| {
            let wide = |t: &str, fs: f32, _: bool| t.chars().count() as f32 * fs * 0.6;
            let p = json!({"visual": "pareto", "source": "lot", "fmt": {"ymax": ymax}});
            let (g, _) = plot(&p, &ans(&[50., 30.], "count"), 500., 300., &wide);
            g.marks.iter().find_map(|m| if let Mark::Box { h, styled: true, .. } = m { Some(*h) } else { None }).unwrap()
        };
        assert!((high(json!(null)) / high(json!(100)) - 100. / 60.).abs() < 0.05);
        assert_eq!(high(json!(0)), high(json!(null)), "0 以下の最大は見ない");
    }

    /// 答えに来る行の上限を超えたロット数: 「その他」が実際より少ないことを言い、平均の「上位 n / m 件」の m は種類の本当の数。
    #[test]
    fn missing_rows_are_said() {
        let n = super::super::ROWS_MAX;
        let mut d = ans(&vec![2.; n], "lots");
        d["truncated"] = json!({"rows": n + 500});
        d["cells"].as_array_mut().unwrap().iter_mut().filter(|c| c["r"] == json!([])).for_each(|c| c["v"] = json!([n]));
        assert!(draw("pareto", &d, 500.).1.contains("下位の分は実際より少なめ"));
        d["measures"][0]["agg"] = json!("avg");
        let note = draw("pareto", &d, 500.).1;
        assert!(note.contains(&format!("/ {} 件", n + 500)), "{note}");
    }

    /// 並べたパレート図の線は、どの設備でも同じ色で、何の線かを下に言う。
    #[test]
    fn the_line_is_the_same_in_every_box() {
        let line = |own: &str| {
            let wide = |t: &str, fs: f32, _: bool| t.chars().count() as f32 * fs * 0.6;
            let p = json!({"visual": "pareto", "source": "lot", "fmt": {}, "_many": true, "_facetColor": own});
            let (g, note) = plot(&p, &ans(&[50., 30.], "count"), 220., 110., &wide);
            assert!(note.contains("線は累積の割合"), "{note}");
            g.marks.iter().find_map(|m| if let Mark::Word(w) = m { (w.text == "80%").then_some(w.tone) } else { None }).unwrap()
        };
        assert_eq!((line("#bb8b2b"), line("#4a62b5")), (Tone::Raw(TOTAL), Tone::Raw(TOTAL)));
    }

    /// 80% の破線は、値の字を貫かない。
    #[test]
    fn the_line_goes_around_the_numbers() {
        // 2 本目の高さを少しずつ替えて、値の字が 80% の線の高さに来る形を必ず通る
        let mut met = 0;
        for v in 50..100 {
            let (p, _) = draw("pareto", &ans(&[&[100., f64::from(v)], [40.; 8].as_slice()].concat(), "count"), 520.);
            let words: Vec<_> = p.marks.iter().filter_map(|m| if let super::super::Mark::Word(w) = m { Some(w) } else { None }).collect();
            let y = words.iter().find(|w| w.text == "80%").unwrap().y - 4.;
            for w in words.iter().filter(|w| matches!(w.at, At::Middle) && y > w.y - w.fs && y < w.y + 3.) {
                met += 1;
                let half = w.text.chars().count() as f32 * w.fs * 0.6 / 2.;
                let cuts = |m: &super::super::Mark| {
                    matches!(m, super::super::Mark::Line { pts, .. }
                        if pts.iter().all(|q| (q.1 - y).abs() < 0.5) && pts[0].0 < w.x + half && pts[1].0 > w.x - half)
                };
                assert!(!p.marks.iter().any(cuts), "{v}: {}", w.text);
            }
        }
        assert!(met > 0, "線の高さに字が来ない");
    }

    /// 上位 n を決めた図は、割合が描いた分の中の物だと言う。
    #[test]
    fn top_n_says_what_the_share_is_of() {
        let wide = |t: &str, fs: f32, _: bool| t.chars().count() as f32 * fs * 0.6;
        let p = json!({"visual": "pareto", "source": "lot", "fmt": {}, "sort": "desc", "top": 2});
        let note = plot(&p, &ans(&[50., 30., 20.], "count"), 500., 300., &wide).1;
        assert!(note.contains("割合は、描いた分の中で") && note.matches("大きい順").count() == 1, "{note}");
    }

    /// 「計」が目盛りの上の端と同じ高さでも、隣の「その他」の数を書く。切れた答えの種類の数は、値の無い行があっても本当の数。
    #[test]
    fn the_biggest_bar_keeps_its_number() {
        let wide = |t: &str, fs: f32, _: bool| t.chars().count() as f32 * fs * 0.6;
        let vals: Vec<f64> = std::iter::repeat_n(1., 2000).collect();
        let (p, _) = plot(&json!({"visual": "waterfall", "fmt": {"labels": true}}), &ans(&vals, "count"), 560., 300., &wide);
        let words: Vec<(&str, f32)> =
            p.marks.iter().filter_map(|m| if let Mark::Word(w) = m { Some((w.text.as_str(), w.y)) } else { None }).collect();
        let rest = words.iter().find(|w| w.0.starts_with("+1,9")).expect("その他の数がある");
        assert!(words.iter().any(|w| w.0 == "2,000" && w.1 > rest.1) && rest.1 > 8., "{words:?}");
        let mut d = ans(&vals, "avg");
        d["cells"][0]["v"] = json!([null]);
        d["truncated"] = json!({"rows": 5000});
        for v in ["waterfall", "pareto"] {
            let note = plot(&json!({"visual": v, "fmt": {}}), &d, 560., 300., &wide).1;
            assert!(note.contains("5,000 件") || note.contains("5000 件"), "{v}: {note}");
        }
    }

    /// 縦軸の範囲を超える棒・隣と重なって書けない値は、黙って切らず・抜かずに、そう言う。滝グラフの説明の日付は、ほかの形と同じ書き方。
    #[test]
    fn what_is_cut_or_missing_is_said() {
        let wide = |t: &str, fs: f32, _: bool| t.chars().count() as f32 * fs * 0.6;
        let show = |v: &str, fmt: Value, d: &Value, w: f32| plot(&json!({"visual": v, "source": "lot", "fmt": fmt}), d, w, 300., &wide);
        assert!(show("pareto", json!({"ymax": 30}), &ans(&[50., 20.], "count"), 500.).1.contains(super::super::PAST));
        let mut d = ans(&[12345.; 12], "count");
        for v in ["pareto", "waterfall"] {
            // 滝グラフは、段の差の小さい並びで数が隣と重なる
            let flat: Vec<f64> = (0..12).map(|i| if i == 0 { 900_000. } else { 12_345. }).collect();
            let d = if v == "pareto" { d.clone() } else { ans(&flat, "count") };
            assert!(show(v, json!({"labels": "top"}), &d, 220.).1.contains(super::super::NARROW), "{v}");
            assert!(!show(v, json!({"labels": "top"}), &ans(&[12., 34.], "count"), 500.).1.contains(super::super::NARROW), "{v}");
        }
        d["labels"] = json!([{"行00": "2026/09/21(月)"}]);
        assert!(tips(&show("waterfall", json!({}), &d, 700.).0)[0].starts_with("2026/09/21(月): +"));
    }

    /// 答えの上限に届いたかは、値の無い行も数えて見る（1 行でも空だと、来なかった分が黙って落ちた）。滝グラフの計は、残りが負でも表と同じ。
    #[test]
    fn unseen_rows_are_never_lost() {
        let mut d = ans(&[2.; 2000], "count");
        d["cells"][7]["v"][0] = json!(null);
        d["truncated"] = json!({"rows": 2500});
        d["cells"].as_array_mut().unwrap().push(json!({"r": [], "c": [], "v": [5000]}));
        let last = |d: &Value, v: &str| tips(&draw(v, d, 500.).0).iter().rfind(|t| !t.starts_with("累積")).unwrap().to_string();
        assert!(last(&d, "waterfall").starts_with("計: 5,000（"), "{}", last(&d, "waterfall"));
        let rest = last(&d, "pareto");
        assert!(rest.contains("累積 100.0%") && rest.starts_with("その他（24"), "{rest}");
        d["cells"][2000]["v"][0] = json!(3000);
        assert!(last(&d, "waterfall").starts_with("計: 3,000（"), "{}", last(&d, "waterfall"));
    }

    /// 書式で決めた範囲を超える滝グラフは、そう言う。
    #[test]
    fn falls_past_the_range_say_so() {
        let wide = |t: &str, fs: f32, _: bool| t.chars().count() as f32 * fs * 0.6;
        let note =
            |top: i64| plot(&json!({"visual": "waterfall", "fmt": {"ymax": top}}), &ans(&[9., 9., 9.], "count"), 500., 300., &wide).1;
        assert!(note(20).contains(super::super::PAST) && !note(27).contains(super::super::PAST));
    }

    /// 急に上がる累積の線（最後の棒と大きい「その他」の間）が、値の字に触れない。
    #[test]
    fn a_steep_line_never_touches_a_number() {
        let wide = |t: &str, fs: f32, _: bool| t.chars().count() as f32 * fs * 0.6;
        for (w, rest) in [420, 500, 640, 760, 900, 1100].into_iter().flat_map(|w| [40, 120, 280, 700].map(|n| (w, n))) {
            let vals: Vec<f64> = [19., 9., 8., 6., 6.].into_iter().chain((0..rest).map(|i| if i < 12 { 5. } else { 4. })).collect();
            let p = json!({"visual": "pareto", "source": "lot", "fmt": {"labels": "top"}});
            let (g, _) = plot(&p, &ans(&vals, "count"), w as f32, 360., &wide);
            let line = g
                .marks
                .iter()
                .filter_map(|m| if let Mark::Line { pts, .. } = m { (pts.len() > 4).then_some(pts) } else { None })
                .next()
                .unwrap();
            for t in g.marks.iter().filter_map(|m| {
                if let Mark::Word(t) = m {
                    matches!(t.tone, Tone::Value | Tone::Over(_)).then_some(t)
                } else {
                    None
                }
            }) {
                let (l, r) = (t.x - wide(&t.text, t.fs, true) / 2. - 2., t.x + wide(&t.text, t.fs, true) / 2. + 2.);
                let hit = line.windows(2).any(|p| {
                    let at = |x: f32| p[0].1 + (p[1].1 - p[0].1) * (x - p[0].0) / (p[1].0 - p[0].0);
                    let (a, b) = (p[0].0.max(l), p[1].0.min(r));
                    a <= b && at(a).min(at(b)) < t.y + 1. && at(a).max(at(b)) > t.y - t.fs
                });
                assert!(!hit || t.text == rest_text(&g), "{w} {rest}: {} ({}, {})", t.text, t.x, t.y);
            }
        }
    }

    /// まとめた「その他」の値の字（棒の下の方に書くので、線と重なりうる所が違う）
    fn rest_text(g: &Plot) -> String {
        tips(g)
            .iter()
            .find(|t| t.starts_with("その他"))
            .and_then(|t| Some(t.split(": ").nth(1)?.split('（').next()?.to_string()))
            .unwrap_or_default()
    }

    /// 上の段が日付なら、横の字は短い日付で書く。
    #[test]
    fn upper_dates_are_short() {
        let mut d = ans(&[50., 30.], "count");
        d["dims"]["rows"] = json!([{"column": "日", "part": "date"}, {"column": "者", "part": ""}]);
        for (c, day) in d["cells"].as_array_mut().unwrap().iter_mut().filter(|c| c["r"] != json!([])).zip(["2026-09-28", "2026-09-29"]) {
            c["r"] = json!([day, "A"]);
        }
        d["orders"] = json!([["2026-09-28", "2026-09-29"], ["A"]]);
        d["labels"] = json!([]);
        let (p, _) = draw("pareto", &d, 500.);
        let has = |t: &str| p.marks.iter().any(|m| matches!(m, Mark::Word(w) if w.text == t));
        assert!(has("9/28 / A") && has("9/29 / A"), "{:?}", p.marks);
    }

    /// 平均などは足せないので「その他」にまとめず、そう言う。
    #[test]
    fn averages_are_not_summed_up() {
        let vals: Vec<f64> = (1..=40).map(f64::from).collect();
        let (p, note) = draw("pareto", &ans(&vals, "avg"), 400.);
        assert!(tips(&p).iter().all(|t| !t.starts_with("その他")) && note.contains("累積の割合は出しません"), "{note}");
        assert!(tips(&p).iter().all(|t| !t.contains('%')) && note.contains("上位 9 / 40 件"), "{note} {:?}", tips(&p)[0]);
        let (p, note) = draw("waterfall", &ans(&vals, "avg"), 400.);
        assert!(tips(&p).iter().all(|t| !t.starts_with("計") && !t.starts_with("その他")) && note.contains("計の棒は出しません"), "{note}");
        assert!(note.contains("/ 40 件を描いています"), "{note}");
    }

    /// 滝グラフ: 棒は前の終わりから始まり、計は 0 から。負の値は下へ・途中を「その他」に寄せても計は同じ。
    #[test]
    fn waterfall_chains_to_the_total() {
        let (p, _) = draw("waterfall", &ans(&[30., -12., 5.], "sum"), 600.);
        assert_eq!(
            tips(&p),
            ["行00: +30（増加・0 → 30）", "行01: -12（減少・30 → 18）", "行02: +5（増加・18 → 23）", "計: 23（計・0 → 23）"]
        );
        let bars: Vec<(f32, f32)> =
            p.marks.iter().filter_map(|m| if let Mark::Box { y, h, styled: true, .. } = m { Some((*y, y + h)) } else { None }).collect();
        assert!(
            (bars[0].0 - bars[1].0).abs() < 0.01 && (bars[1].1 - bars[2].1).abs() < 0.01 && (bars[2].0 - bars[3].0).abs() < 0.01,
            "{bars:?}"
        );
        let vals: Vec<f64> = (1..=40).map(f64::from).collect();
        let (p, _) = draw("waterfall", &ans(&vals, "sum"), 400.);
        assert!(tips(&p).last().is_some_and(|t| t.starts_with("計: 820（")), "{:?}", tips(&p).last());
    }

    /// 棒の上の値は、数の途中で切らない（「+1…」は別の数に読める）。隣と重なるときは「計」を残す。
    #[test]
    fn numbers_are_never_cut() {
        let wide = |t: &str| t.chars().map(|c| if c.is_ascii() { 0.58 } else { 1. }).sum::<f32>();
        // 滝グラフの数は、隣の棒と重なる幅
        for (visual, one, last) in [("waterfall", 1_100., "6.6万"), ("pareto", 130., "")] {
            let vals = [one; 60];
            let (p, _) = plot(
                &json!({"visual": visual, "source": "lot", "list": true, "fmt": {"labels": "top"}}),
                &ans(&vals, "count"),
                520.,
                320.,
                &|t: &str, fs: f32, _: bool| wide(t) * fs,
            );
            let words: Vec<_> = p.marks.iter().filter_map(|m| if let Mark::Word(w) = m { Some(w) } else { None }).collect();
            let nums: Vec<_> = words.iter().filter(|w| w.tone == Tone::Value).collect();
            assert!(!nums.is_empty() && words.iter().all(|w| !w.text.contains('…') || w.rot != 0), "{visual}");
            assert!(nums.iter().all(|w| w.w >= wide(&w.text) * w.fs), "{visual}");
            let hit = |a: &super::super::Word, b: &super::super::Word| {
                (a.x - b.x).abs() < (wide(&a.text) + wide(&b.text)) / 2. * a.fs && (a.y - b.y).abs() < a.fs - 2.
            };
            assert!(nums.iter().enumerate().all(|(i, a)| nums[..i].iter().all(|b| !hit(a, b))), "{visual}: 数どうしが重なる");
            assert!(last.is_empty() || nums.iter().any(|w| w.text == last), "{visual}");
        }
    }

    /// まとめた「その他」が大きくても、項目の棒は潰れない（目盛りは項目に合わせ、その他の棒は途中まで・知らせる）。
    #[test]
    fn the_rest_never_flattens_the_bars() {
        let vals: Vec<f64> = (0..200).map(|i| if i == 0 { 9. } else { 5. }).collect();
        let (p, note) = draw("pareto", &ans(&vals, "count"), 520.);
        let hs: Vec<(f32, bool)> = p
            .marks
            .iter()
            .filter_map(|m| if let Mark::Box { h, key, title, .. } = m { (!title.is_empty()).then_some((*h, key.is_some())) } else { None })
            .collect();
        let most = hs.iter().map(|x| x.0).fold(0., f32::max);
        assert!(hs.iter().filter(|x| x.1).all(|x| x.0 > most * 0.4), "{hs:?}");
        assert!(note.contains("その他の棒は途中まで"), "{note}");
    }

    /// 累積の線が値の字に掛かるときは線の上へよける。よけると棒から離れすぎるときは None（棒の中に書く）。
    #[test]
    fn values_step_over_the_line() {
        let flat = [(0., 100.), (40., 98.), (80., 96.)];
        assert_eq!(above_line(&flat, 1, 10., 60., 12.), Some(60.), "掛からない");
        let y = above_line(&flat, 1, 10., 102., 12.).unwrap();
        assert!(y < 96., "{y}");
        assert_eq!(above_line(&[(0., 100.), (40., 10.)], 1, 10., 40., 12.), None);
    }

    /// 日付の並びで入らない分は、新しい方を残して古い方を「それ以前」にまとめる。計は変わらない。
    #[test]
    fn the_newest_days_stay() {
        let mut d = ans(&[3.; 28], "count");
        d["dims"]["rows"][0] = json!({"column": "@workday", "part": ""});
        for i in 0..28 {
            let day = format!("2026-09-{:02}", i + 1);
            d["cells"][i]["r"] = json!([day]);
            d["orders"][0][i] = json!(day);
        }
        let (p, _) = draw("waterfall", &d, 300.);
        let t = tips(&p);
        assert!(t[0].starts_with("9/") && t[0].contains(" まで（"), "{t:?}");
        assert!(t[t.len() - 2].starts_with("2026-09-28") && t[t.len() - 1].starts_with("計: 84（"), "{t:?}");
    }

    /// まとめた「その他」の値は、いちばん大きいのに「計」の字や累積の線と重なって消えることがあった。棒の下の方に必ず書く。
    #[test]
    fn the_rest_says_its_value() {
        let vals = vec![5.; 200];
        for v in ["waterfall", "pareto"] {
            let mut p = json!({"visual": v, "source": "lot", "fmt": {"labels": "top"}});
            for list in [false, true] {
                p["list"] = json!(list);
                let wide = |t: &str, fs: f32, _: bool| t.chars().map(|c| if c.is_ascii() { 0.58 } else { 1. }).sum::<f32>() * fs;
                let (g, _) = plot(&p, &ans(&vals, "count"), 420., 300., &wide);
                let rest = tips(&g).into_iter().find(|t| t.starts_with("その他")).unwrap().to_string();
                let n = rest.split(": ").nth(1).unwrap().split('（').next().unwrap();
                let word = g.marks.iter().find_map(|m| if let Mark::Word(w) = m { (w.text == n).then_some(w.y) } else { None });
                assert!(word.is_some_and(|y| y > 150.), "{v} {n} {word:?}");
            }
        }
    }

    /// 全部の棒が濃いときは「上位 4 件で 100%」と言わない。
    #[test]
    fn no_empty_praise_when_all_are_needed() {
        let (_, note) = draw("pareto", &ans(&[5., 5., 5., 5.], "count"), 500.);
        assert_eq!(note, "大きい順");
    }
}

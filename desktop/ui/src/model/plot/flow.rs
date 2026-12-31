//! 流れを見る形: サンキー図（段から段へ、何がどれだけ流れたか）・スイムレーン図（レーンごとに、いつ・どれだけ）。
//! 今の画面の sankeyChart・swimlaneChart と同じ数。

use super::super::panel::{self, arr, s};
use super::super::tip::{Area, Zone};
use super::super::trend::{self, Key};
use super::super::{fmt, look, series};
use super::{notes, on, part, rank, At, Draw, Frame, Mark, Plot, Tone, REST};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// 段ごとの鍵の並びと値。
type Flow = (Vec<String>, f64);

/// 段の名前と、段から段への流れ（行の段が 2 つ以上なら行の 3 段目まで・1 つなら行 → 列）。
struct Levels {
    names: Vec<String>,
    flows: Vec<Flow>,
    /// 2 段目が列の段か
    cross: bool,
}

fn levels(c: &Draw) -> Option<Levels> {
    let d = c.d;
    let (rows, cols) = (arr(&d["dims"]["rows"]), arr(&d["dims"]["cols"]));
    let name = super::super::compose::dim_label;
    if rows.len() >= 2 {
        let n = rows.len().min(3);
        // 3 段より深い行は、3 段目までの小計で（葉の値を足すと、重なりのあるロット数が増える）
        let mut seen = HashSet::new();
        let leaves = series::row_leaves(d).into_iter().map(|r| r[..n].to_vec()).filter(|r| seen.insert(r.clone()));
        let flows = leaves.map(|r| (r.clone(), c.value(&r, &[], c.j).unwrap_or(0.))).collect();
        return Some(Levels { names: rows[..n].iter().map(name).collect(), flows, cross: false });
    }
    if rows.is_empty() || cols.is_empty() {
        return None;
    }
    let ks = series::col_leaves(d);
    let one = |r: Vec<String>| ks.iter().map(move |k| ([r[..1].to_vec(), k.clone()].concat(), r.clone(), k)).collect::<Vec<_>>();
    let flows = series::row_leaves(d).into_iter().flat_map(one).map(|(p, r, k)| (p, c.value(&r, k, c.j).unwrap_or(0.))).collect();
    Some(Levels { names: vec![name(&rows[0]), cols.iter().map(name).collect::<Vec<_>>().join(" / ")], flows, cross: true })
}

impl Levels {
    /// i 段目の鍵（列の段が 2 つ以上なら、列の葉のまとまりで 1 つの段）。
    fn key<'a>(&self, p: &'a [String], i: usize) -> &'a [String] {
        if self.cross && i == 1 {
            &p[1..]
        } else {
            &p[i..=i]
        }
    }
    /// i 段目の節の短い名: 日付は「9/20」に（年がまたがれば年も。「2025…」で切れて、どの日か分からなかった）。
    fn days<'a>(&self, c: &'a Draw, i: usize, nodes: &[Node]) -> impl Fn(&[String], &str) -> String + 'a {
        let dims = if self.cross && i == 1 { &c.d["dims"]["cols"] } else { &c.d["dims"]["rows"] };
        let dim = &dims[if self.cross { 0 } else { i }];
        let one = !(self.cross && i == 1) || arr(dims).len() == 1;
        let years: HashSet<String> = nodes.iter().filter_map(|n| n.key?[0].get(..4).map(str::to_string)).collect();
        let xd = if years.len() > 1 { "ymd" } else { s(&c.p["fmt"], "xdate") };
        let time = one && panel::is_time_dim(dim);
        move |k, name| if time && !k[0].is_empty() { trend::tick_text(&k[0], trend::time_part(dim), xd) } else { name.to_string() }
    }
    fn label(&self, d: &Value, i: usize, k: &[String]) -> String {
        match self.cross && i == 1 {
            true => series::leaf_name(d, k, arr(&d["dims"]["rows"]).len()),
            false => panel::label(d, i, &k[0]),
        }
    }
    /// 段 0 から i 段目までの鍵の、明細を開く印（段の途中の節は、行の頭からの鍵が決まらないので None）。
    fn open(&self, ks: &[&[String]], m: usize) -> Option<Key> {
        match (self.cross, ks) {
            (_, [a]) => Some(Key { r: a.to_vec(), c: Vec::new(), m }),
            (true, [a, b]) => Some(Key { r: a.to_vec(), c: b.to_vec(), m }),
            (false, _) => Some(Key { r: ks.concat(), c: Vec::new(), m }),
            _ => None,
        }
    }
}

/// 節 1 つ（段ごとに大きい順。key … None は「その他」）。
struct Node<'a> {
    key: Option<&'a [String]>,
    name: String,
    v: f64,
    y: f32,
    h: f32,
}

/// 節の幅・1 つの節に要る高さ・節の間・段の名の高さ
const NODE_W: f32 = 12.;
/// 節の横からずれた名と、節をつなぐ線の幅
const LEAD: f32 = 14.;
const NODE_NEED: f32 = 22.;
const NODES: usize = 12;
const GAP: f32 = 6.;
const HEAD: f32 = 22.;

/// 帯の輪郭（左の端 → 右の端。縦の太さは、どこでも同じ）。
fn ribbon((x0, a): (f32, f32), (x1, b): (f32, f32), w: f32) -> Vec<(f32, f32)> {
    const N: usize = 20;
    let at = |i: usize| {
        let t = i as f32 / N as f32;
        // 3 次の曲線（両端は水平・真ん中で折り返す）
        let u = 1. - t;
        let x = x0 + (x1 - x0) * (1.5 * t * u + t * t * t);
        let y = a * (u * u * u + 3. * u * u * t) + b * (3. * u * t * t + t * t * t);
        (x, y)
    };
    let top: Vec<_> = (0..=N).map(at).collect();
    top.iter().copied().chain(top.iter().rev().map(|p| (p.0, p.1 + w))).collect()
}

/// 色の付く節（最後の段より左）の名（大きい順）。並べた図で、同じ名を同じ色にする。
pub(super) fn sources(c: &Draw) -> Vec<String> {
    let Some(lv) = levels(c) else { return Vec::new() };
    let flows: Vec<&Flow> = lv.flows.iter().filter(|f| f.1 > 0.).collect();
    let of = |i: usize| tally(&lv, c.d, &flows, i, NODES).into_iter().filter(|n| n.key.is_some()).map(|n| n.name);
    (0..lv.names.len() - 1).flat_map(of).collect()
}

/// 節の端から名まで: 節から少し横へ出て、名の高さへ斜めに。
fn tie(c: &mut Draw, from: (f32, f32), to: (f32, f32)) {
    let k = (to.0 - from.0) * 0.25;
    c.line(vec![from, (from.0 + k, from.1), (to.0 - k, to.1), to], Tone::Axis, 1.);
}

/// サンキー図: 帯の太さ＝値・帯の色＝左の節の色。最後の段は、どの色からも来るので灰。
pub(super) fn sankey(mut c: Draw) -> (Plot, String) {
    let d = c.d;
    if !super::sums_up(&c.measures()[c.j], false) {
        let why = part::no_share(&c, "サンキー図");
        return c.none(&why);
    }
    let Some(lv) = levels(&c) else {
        return c.none("サンキー図は、行に段を 2 つ（から → へ。3 つまで）入れるか、行と列に段を入れると描けます（例: 仕掛区分 → 設備）。");
    };
    let minus = lv.flows.iter().any(|f| f.1 < 0.);
    let flows: Vec<&Flow> = lv.flows.iter().filter(|f| f.1 > 0.).collect();
    if flows.is_empty() {
        return c.none("流れにできる値（0 より大きい値）がありません。");
    }
    let (levels, total) = (lv.names.len(), flows.iter().map(|f| f.1).sum::<f64>());
    let most = (((c.h - HEAD) / NODE_NEED).floor() as usize).clamp(3, NODES);
    let mut nodes: Vec<Vec<Node>> = (0..levels).map(|i| tally(&lv, d, &flows, i, most)).collect();
    let deep = nodes.iter().map(Vec::len).max().unwrap_or(1);
    let scale = ((c.h - HEAD - 6. - GAP * (deep - 1) as f32) / total as f32).max(0.);
    for col in &mut nodes {
        // 節の少ない段は、間を広げずに真ん中へ寄せる（帯の傾きが小さくなる）
        let high: f32 = col.iter().map(|n| (n.v as f32 * scale).max(1.5) + GAP).sum::<f32>() - GAP;
        let mut y = HEAD + ((c.h - HEAD - 6. - high) / 2.).max(0.);
        for n in col {
            (n.y, n.h) = (y, (n.v as f32 * scale).max(1.5));
            y += n.h + GAP;
        }
    }
    let texts: Vec<Vec<(String, String)>> = nodes
        .iter()
        .enumerate()
        .map(|(i, col)| {
            let short = lv.days(&c, i, col);
            col.iter().map(|n| (n.key.map_or(n.name.clone(), |k| short(k, &n.name)), c.nf.nf(n.v))).collect()
        })
        .collect();
    // 細い節が続くと名が節の横からずれるので、名との間につなぐ線の幅を空ける
    let moved = |col: &Vec<Node>| {
        let mids: Vec<f32> = col.iter().map(|n| n.y + n.h / 2.).collect();
        trend::out_ys(&mids, c.h).iter().zip(&mids).any(|(y, m)| (y - 4. - m).abs() > 4.)
    };
    let lead = if [0, levels - 1].iter().any(|i| moved(&nodes[*i])) { LEAD } else { 0. };
    let wide = |i: usize| texts[i].iter().map(|(a, b)| c.wide(a, c.fs, false) + c.wide(b, c.fs, true) + 9.).fold(0., f32::max) + 9. + lead;
    // 並べた小さい図では、帯より名を先に（「検査…」では、どの区分か分からなかった）
    let most_w = (c.w * if super::truthy(&c.p["_many"]) { 0.36 } else { 0.28 }).clamp(56., 220.);
    let (left, right) = (wide(0).min(most_w), wide(levels - 1).min(most_w));
    let xs: Vec<f32> = (0..levels).map(|i| left + (c.w - left - right - NODE_W) * i as f32 / (levels - 1) as f32).collect();
    let pal = trend::ser_colors(c.p, d);
    let paint = |last: bool, k: usize, n: &Node| match n.key {
        None => REST,
        Some(_) => c.color(&n.name, if last { NODE_GRAY } else { pal[k % pal.len()] }),
    };
    let colors: Vec<Vec<u32>> =
        nodes.iter().enumerate().map(|(i, col)| col.iter().enumerate().map(|(k, n)| paint(i + 1 == levels, k, n)).collect()).collect();
    c.bands(&lv, &flows, &nodes, (&xs, scale, total, &colors));
    for (i, (col, texts)) in nodes.iter().zip(texts).enumerate() {
        let (first, last) = (i == 0, i + 1 == levels);
        let mids: Vec<f32> = col.iter().map(|n| n.y + n.h / 2.).collect();
        let ys = trend::out_ys(&mids, c.h);
        let away = |k: usize| (first || last) && (ys[k] - 4. - mids[k]).abs() > 4.;
        for (k, (n, (name, v))) in col.iter().zip(texts).enumerate() {
            let color = colors[i][k];
            let key = n.key.filter(|_| first || lv.cross).and_then(|k| match first {
                true => lv.open(&[k], c.j),
                false => Some(Key { r: Vec::new(), c: k.to_vec(), m: c.j }),
            });
            let title = format!("{}: {}", n.name, fmt::num(n.v));
            c.out.zones.push(Zone::new(Area::Rect(xs[i], n.y, NODE_W, n.h), title.clone()));
            let (x, y, w, h) = (xs[i], n.y, NODE_W, n.h);
            c.out.marks.push(Mark::Box { x, y, w, h, r: 2., tone: Tone::Raw(color), op: 1., key, title, styled: false });
            // 名と数: 1 段目は節の左・ほかは右（途中の段は、次の段の手前まで。帯の上に載る）
            let room = if first {
                left - 8. - lead
            } else if last {
                right - 8. - lead
            } else {
                (xs[i + 1] - xs[i] - NODE_W - 14.).min(most_w)
            };
            let vw = c.wide(&v, c.fs, true) + 2.;
            let room = (room - vw - 5.).max(12.);
            // 「その他（12）」が入らなければ「他 12」（「その…」では何種類まとめたかが消えた）
            let name = match n.key.is_none() && c.wide(&name, c.fs, false) > room {
                true => name.replace("その他（", "他 ").replace('）', ""),
                false => name,
            };
            let name = c.fit_tail(&name, room);
            let nw = c.wide(&name, c.fs, false) + 1.;
            // 節の横からずれた名は、短い線でつなぐ
            let (edge, side) = if first { (xs[0], -1.) } else { (xs[i] + NODE_W, 1.) };
            if away(k) {
                tie(&mut c, (edge, mids[k]), (edge + side * (LEAD + 2.), ys[k] - 4.));
            }
            let gap = 6. + if first || last { lead } else { 0. };
            let x = if first { xs[0] - gap - vw - 5. - nw } else { xs[i] + NODE_W + gap };
            c.word(name, (x, ys[k]), nw + 2., At::Start, Tone::Ink).bold = false;
            c.word(v, (x + nw + 5., ys[k]), vw, At::Start, Tone::Value);
        }
        let (x, at, room) = match (first, last) {
            (true, _) => (xs[0] + NODE_W, At::End, left + NODE_W),
            (_, true) => (xs[i], At::Start, right + NODE_W),
            _ => (xs[i] + NODE_W / 2., At::Middle, (xs[i] - xs[i - 1]) * 0.8),
        };
        let t = c.fit(&lv.names[i], room, c.fs, true);
        c.word(t, (x, 12.), room, at, Tone::Ink);
    }
    let lots = if s(&c.measures()[c.j], "agg") == "lots" { c.untold(total, minus, series::row_leaves(d).len()) } else { String::new() };
    let below = if minus && lots.is_empty() { super::MINUS } else { "" };
    let part = lv.cross && !c.few_cols().is_empty();
    let sum = format!("{}計 {}", if part { "この分の" } else { "" }, fmt::num(total));
    let how = format!("帯の太さ＝{}", c.meas_name());
    let more = arr(&d["dims"]["rows"]).len();
    let deeper = if more > 3 { DEEPER } else { "" };
    let few = c.few_rows();
    let few_cols = if lv.cross { c.few_cols() } else { String::new() };
    (c.out, notes(&[&few_cols, &few, &how, &sum, &lots, below, deeper]))
}

/// 最後の段の節の色
const NODE_GRAY: u32 = 0x7b8894;

/// i 段目の節を大きい順に。most を超える分は「その他」へ。
fn tally<'a>(lv: &Levels, d: &Value, flows: &[&'a Flow], i: usize, most: usize) -> Vec<Node<'a>> {
    let mut sums: Vec<(&'a [String], f64)> = Vec::new();
    let mut at: HashMap<&'a [String], usize> = HashMap::new();
    for f in flows {
        let k = lv.key(&f.0, i);
        let n = *at.entry(k).or_insert_with(|| {
            sums.push((k, 0.));
            sums.len() - 1
        });
        sums[n].1 += f.1;
    }
    sums.sort_by(|a, b| b.1.total_cmp(&a.1));
    let keep = if sums.len() > most { most - 1 } else { sums.len() };
    let rest = &sums[keep..];
    let node = |key: Option<&'a [String]>, name: String, v: f64| Node { key, name, v, y: 0., h: 0. };
    let mut out: Vec<Node> = sums[..keep].iter().map(|(k, v)| node(Some(k), lv.label(d, i, k), *v)).collect();
    if !rest.is_empty() {
        out.push(node(None, format!("その他（{}）", rest.len()), rest.iter().map(|x| x.1).sum()));
    }
    out
}

impl Draw<'_> {
    /// 段と段の間の帯（(段の横の位置・1 あたりの高さ・全体の計・節の色)）。
    fn bands(&mut self, lv: &Levels, flows: &[&Flow], nodes: &[Vec<Node>], (xs, scale, total, colors): (&[f32], f32, f64, &[Vec<u32>])) {
        let find = |i: usize, p: &[String]| {
            let k = lv.key(p, i);
            nodes[i].iter().position(|n| n.key == Some(k)).unwrap_or(nodes[i].len() - 1)
        };
        for i in 0..nodes.len() - 1 {
            // (左の節, 右の節) → 値。節の中の並びは、相手の節の上から順（帯の交わりが少ない）
            let mut links: BTreeMap<(usize, usize), f64> = BTreeMap::new();
            for f in flows {
                *links.entry((find(i, &f.0), find(i + 1, &f.0))).or_default() += f.1;
            }
            let mut into: Vec<f32> = nodes[i + 1].iter().map(|n| n.y).collect();
            let mut from: Vec<f32> = nodes[i].iter().map(|n| n.y).collect();
            let mut put = Vec::new();
            for (k, v) in links {
                put.push((k, v, from[k.0], into[k.1]));
                from[k.0] += v as f32 * scale;
                into[k.1] += v as f32 * scale;
            }
            // 太い帯を先に描く（細い帯が上に見える・上の説明が先に出る）
            put.sort_by(|a, b| b.1.total_cmp(&a.1));
            for ((a, b), v, y0, y1) in put {
                let (x0, x1) = (xs[i] + NODE_W, xs[i + 1]);
                let (l, r) = (&nodes[i][a], &nodes[i + 1][b]);
                let title = format!("{} → {}: {}（{}）", l.name, r.name, fmt::num(v), super::pct(v / total));
                let keys = [l.key, r.key].into_iter().flatten().collect::<Vec<_>>();
                let key = if i == 0 && keys.len() == 2 { lv.open(&keys, self.j) } else { None };
                let pts = ribbon((x0, y0), (x1, y1), (v as f32 * scale).max(1.));
                self.out.zones.push(Zone { key, ..Zone::new(Area::Poly(pts.clone()), title) });
                self.out.marks.push(Mark::Area { pts, tone: Tone::Raw(colors[i][a]), op: 0.4 });
            }
        }
    }
}

/// レーンの 1 本に要る高さ・時の 1 目盛りの、いちばん狭い幅
const LANE_H: f32 = 18.;
/// レーンの高さの上限（少ないレーンで、図の下が大きく空かない）
const LANE_MAX: f32 = 420.;
const SLOT_W: f32 = 5.;

/// 新しい方だけを描いた知らせ（unit … 日・か月・年・時。並べた図の下では facet が 1 つにまとめる）。
fn newest(n: usize, all: usize, dim: &Value) -> String {
    let unit = match trend::time_part(dim) {
        "ym" => UNITS[1],
        "year" => UNITS[2],
        "hour" => UNITS[3],
        _ => UNITS[0],
    };
    format!("{NEWEST}{n} / {} {unit}{DRAWS}", fmt::num(all as f64))
}

const UNITS: [&str; 4] = ["日", "か月", "年", "時"];
const NEWEST: &str = "新しい方の ";
/// 切れた答えの古い日のうち、入る分だけを描いたとき
const TAIL: &str = "描いたのは、その終わりの分";
/// サンキー図の 4 段目からの段
pub(super) const DEEPER: &str = "4 段目からは合わせて描いています";
const DRAWS: &str = "を描いています";

/// 「新しい方の n / N 日を描いています」の形か。
pub fn is_newest(x: &str) -> bool {
    let unit = x.strip_prefix(NEWEST).and_then(|x| x.strip_suffix(DRAWS)).and_then(|x| x.rsplit(' ').next());
    unit.is_some_and(|u| UNITS.contains(&u))
}

/// 最初の日と最後の日の間の日数（日付でなければ n）。
fn days_between(keys: &BTreeSet<String>, n: usize) -> usize {
    let at = |k: Option<&String>| k.and_then(|k| chrono::NaiveDate::parse_from_str(k, "%Y-%m-%d").ok());
    match (at(keys.first()), at(keys.last())) {
        (Some(a), Some(b)) => (b - a).num_days() as usize + 1,
        _ => n,
    }
}

/// スイムレーン図: 1 段目がレーン・2 段目（か列）が横の並び。濃さが値。
pub(super) fn swimlane(mut c: Draw) -> (Plot, String) {
    let d = c.d;
    let Some(lv) = levels(&c) else {
        return c
            .none("スイムレーン図は、行の 1 段目にレーン（設備など）、行の 2 段目か列に時の段（日付・作業日など）を入れると描けます。");
    };
    let dim = if lv.cross { &d["dims"]["cols"][0] } else { &d["dims"]["rows"][1] };
    let one = !lv.cross || arr(&d["dims"]["cols"]).len() == 1;
    let time = one && panel::is_time_dim(dim);
    let tail = |p: &[String]| if lv.cross { p[1..].to_vec() } else { p[1..2].to_vec() };
    let mut lanes: Vec<String> = Vec::new();
    let mut cells: HashMap<(String, Vec<String>), f64> = HashMap::new();
    let (mut ticks, mut seen): (Vec<Vec<String>>, HashSet<Vec<String>>) = Default::default();
    for (p, _) in &lv.flows {
        let k = tail(p);
        // 行の段が 3 つのときは、2 段目までの小計（葉の値で上書きしない）
        let v = if lv.cross { c.value(&p[..1], &k, c.j) } else { c.value(&p[..2], &[], c.j) };
        if lanes.last() != Some(&p[0]) && !lanes.contains(&p[0]) {
            lanes.push(p[0].clone());
        }
        if seen.insert(k.clone()) {
            ticks.push(k.clone());
        }
        if let Some(v) = v {
            cells.insert((p[0].clone(), k), v);
        }
    }
    // 日付の無い（空欄）は、時の並びに場所が無い（レーンが日のときも。いちばん濃い升になって、日の濃さが薄くなった）
    let lane_dim = &d["dims"]["rows"][0];
    let by_day = panel::is_time_dim(lane_dim);
    let none = time && ticks.iter().any(|k| k[0].is_empty()) || by_day && lanes.iter().any(String::is_empty);
    let blank = if none { super::control::NO_PLACE } else { "" };
    lanes.retain(|k| !by_day || !k.is_empty());
    let span = days_between(&lanes.iter().cloned().collect(), lanes.len());
    if by_day {
        // 抜けた日・月のレーンも空けて置く（詰めると、続いた日に見える）
        lanes.sort();
        lanes = trend::filled(lanes, trend::time_part(lane_dim));
    }
    let mut all = ticks.len();
    let nr = arr(&d["dims"]["rows"]).len();
    let off = if lv.cross { nr } else { 1 };
    if time {
        let keys: BTreeSet<String> = ticks.iter().map(|k| k[0].clone()).filter(|k| !k.is_empty()).collect();
        all = days_between(&keys, keys.len());
        ticks = trend::filled(keys.into_iter().collect(), trend::time_part(dim)).into_iter().map(|k| vec![k]).collect();
        all = all.max(ticks.len());
    } else if one {
        // 直は勤務体系の順（合わせた表と同じ）・ほかは表の並び
        let shifts = if s(dim, "column") == "@shift" { arr(&d["shifts"]) } else { &[] };
        let mut rank: HashMap<&str, usize> = HashMap::new();
        for x in shifts.iter().chain(arr(&d["orders"][off])).filter_map(Value::as_str) {
            let n = rank.len();
            rank.entry(x).or_insert(n);
        }
        ticks.sort_by_key(|k| rank.get(k[0].as_str()).copied().unwrap_or(usize::MAX));
    }
    let name = |k: &[String]| match time {
        true => trend::tick_text(&k[0], trend::time_part(dim), s(&c.p["fmt"], "xdate")),
        false => series::leaf_name(d, k, off),
    };
    let who = |k: &String| panel::label(d, 0, k);
    // レーンが日のときは、名を短い日付に（「2026/0…」で切れて、どの日か分からなかった）。入らない分は古い日を外す
    let tag = |k: &String| rank::short_name(&c, std::slice::from_ref(k));
    let longest = lanes.iter().map(|k| c.wide(&tag(k), c.fs, false)).fold(0., f32::max);
    let x0 = (longest + 16.).min(c.w * 0.3).max(48.).round();
    let x1 = c.w - 8.;
    // 入らない古い日は描かない（細い線の並びになって、いつの分か読めない）
    let most = (((x1 - x0) / SLOT_W).floor() as usize).max(1);
    let years = |ticks: &[Vec<String>]| ticks.first().zip(ticks.last()).is_some_and(|(a, b)| a[0].get(..4) != b[0].get(..4));
    // 何年にもわたるときは、年も書く（前の年と読み違えた）
    let long = time && years(&ticks) && trend::time_part(dim) == "date" && !matches!(s(&c.p["fmt"], "xdate"), "ymd" | "ym");
    let few_cols = c.few_cols();
    let cut = match all > most {
        // 列が多くて切れた答えには、古い日しか無い（「新しい方の」と言うと、いまの分に見えた）
        true if time && !few_cols.is_empty() => TAIL.to_string(),
        true if time => newest(most, all, dim),
        _ if !few_cols.is_empty() => String::new(),
        true => format!("列は先頭の {most} / {all}"),
        false => String::new(),
    };
    if time {
        ticks.drain(..ticks.len().saturating_sub(most));
    }
    ticks.truncate(most);
    let names: Vec<String> = ticks.iter().map(|k| name(k)).collect();
    let (_, mut ca) = if time { c.seq_axis(&names, x0, x1) } else { c.roomy_axis(&names, x0, x1) };
    if long && ca.rot == 0 {
        // 初めの日と、年が替わった最初の日の下に年
        let mut was = "";
        for (t, k) in ca.ticks.iter_mut().zip(&ticks).filter(|x| !x.0.is_empty()) {
            if let Some(y) = k[0].get(..4).filter(|y| *y != was) {
                *t = format!("{t}\n{y}");
                was = y;
            }
        }
        ca.extra += c.fs + 2.;
    }
    let fr = Frame { x0, x1, y0: 6., y1: c.h - c.below(&ca) };
    let lanes_all = if by_day { lanes.len().max(span) } else { lanes.len() };
    let fit = ((fr.ih() / LANE_H).floor() as usize).max(2);
    if by_day {
        lanes.drain(..lanes.len().saturating_sub(fit));
    } else if lanes.len() > fit {
        // 入らないときは、描く日（列）に値のあるレーンを先に（先頭のレーンと新しい日を別々に選び、升の無い図になった）
        let has = |l: &String| ticks.iter().any(|t| cells.contains_key(&(l.clone(), t.clone())));
        let (some, none): (Vec<_>, Vec<_>) = lanes.into_iter().partition(has);
        lanes = some.into_iter().chain(none).collect();
    }
    lanes.truncate(fit);
    let tags: Vec<String> = lanes.iter().map(tag).collect();
    let (lh, cw) = ((fr.ih() / lanes.len().max(1) as f32).min(LANE_MAX), fr.iw() / ticks.len().max(1) as f32);
    let fr = Frame { y1: fr.y0 + lh * lanes.len() as f32, ..fr };
    let shown = || lanes.iter().flat_map(|l| ticks.iter().filter_map(|t| cells.get(&(l.clone(), t.clone())))).copied();
    let top = shown().fold(0., f64::max);
    c.out.reach = vec![0., top];
    let top = arr(&c.p["_extent"]).get(1).and_then(Value::as_f64).unwrap_or(top).max(1e-9);
    let minus = shown().any(|v| v < 0.);
    let base = trend::ser_colors(c.p, d)[0];
    let (mut missed, mut drawn) = (0, 0);
    for (i, lane) in lanes.iter().enumerate() {
        let (y, nm) = (fr.y0 + lh * i as f32, who(lane));
        if i % 2 == 1 {
            c.fill((fr.x0, y, fr.iw(), lh), Tone::Grid, 0.35);
        }
        let t = c.fit(&tags[i], x0 - 12., c.fs, false);
        c.word(t, (x0 - 8., y + lh / 2. + 4.), x0 - 10., At::End, Tone::Axis);
        // どのレーンも同じ色の濃さで比べる（色を決めた名前は、その色）
        let own = c.color(&nm, base);
        for (k, tick) in ticks.iter().enumerate() {
            let Some(v) = cells.get(&(lane.clone(), tick.clone())).copied().filter(|v| *v >= 0.) else { continue };
            // 0 も、記録の無い所と分けて、いちばん淡い升で描く
            let color = look::lighten(own, if v == 0. { 0.88 } else { 0.75 * (1. - (v / top).min(1.)) });
            let h = (lh * 0.7).max(3.);
            // 細い升は左右を画素にそろえ、隣との間を必ず 1 つ空ける（丸めで間が消えると、続いた日が 1 本の太い帯に見えた）
            let left = fr.x0 + cw * k as f32;
            let (bx, w) = match cw < 12. {
                true => (left.round(), ((left + cw).round() - left.round() - 1.).max(2.)),
                false => (left + cw * 0.07, cw * 0.86),
            };
            let by = y + (lh - h) / 2.;
            let title = format!("{nm} / {}: {}", names[k], fmt::num(v));
            let key = match lv.cross {
                true => Key { r: vec![lane.clone()], c: tick.clone(), m: c.j },
                false => Key { r: vec![lane.clone(), tick[0].clone()], c: Vec::new(), m: c.j },
            };
            c.out.zones.push(Zone::new(Area::Rect(bx, by, w, h), title.clone()));
            let (tone, r) = (Tone::Raw(color), (h / 3.).min(4.).min(w / 3.));
            c.out.marks.push(Mark::Box { x: bx, y: by, w, h, r, tone, op: 1., key: Some(key), title, styled: false });
            drawn += 1;
            let t = c.lf.tag(v);
            if h >= 12. && c.holds(&t, w) {
                let tone = if look::white_contrast(color) < 3.7 { Tone::Ink } else { on(color) };
                c.word(t, (bx + w / 2., by + h / 2. + 4.), w, At::Middle, tone);
            } else {
                missed += 1;
            }
        }
    }
    c.line(vec![(fr.x0, fr.y0), (fr.x0, fr.y1)], Tone::Base, 1.);
    c.cats(&fr, &ca);
    let left = match lanes_all > lanes.len() {
        true if by_day => newest(lanes.len(), lanes_all, lane_dim),
        true => format!("ほか {} レーン（広げると出ます）", lanes_all - lanes.len()),
        false => String::new(),
    };
    let few = if missed * 2 > drawn {
        super::FEW_CELLS
    } else if missed > 0 {
        super::NARROW_CELL
    } else {
        ""
    };
    let how = format!("濃さ＝{}", c.meas_name());
    let short = c.few_rows();
    (c.out, notes(&[&few_cols, &left, &cut, &short, blank, &how, if minus { super::MINUS } else { "" }, few]))
}

#[cfg(test)]
mod tests {
    use super::super::{drawn, words};
    use super::*;
    use serde_json::json;

    /// 工程 → 設備 の流れ（値は件数）。
    fn answer(cells: &[(&str, &str, i64)]) -> Value {
        let set = |f: fn(&(&str, &str, i64)) -> String| cells.iter().map(f).collect::<BTreeSet<_>>();
        let (a, b) = (set(|x| x.0.into()), set(|x| x.1.into()));
        let sub = |k: &String| cells.iter().filter(|x| x.0 == k).map(|x| x.2).sum::<i64>();
        let mut out: Vec<Value> = cells.iter().map(|x| json!({"r": [x.0, x.1], "c": [], "v": [x.2]})).collect();
        out.extend(a.iter().map(|k| json!({"r": [k], "c": [], "v": [sub(k)]})));
        json!({"dims": {"rows": [{"column": "工程", "part": ""}, {"column": "設備", "part": ""}], "cols": []},
            "measures": [{"agg": "count"}], "orders": [a, b], "cells": out})
    }

    fn tips(p: &Plot) -> Vec<&str> {
        p.zones.iter().map(|z| z.text.as_str()).collect()
    }

    /// 続いた日の細い升は、どこでも 1 画素より狭くない間を空け、画素にそろえる（間が消えると、1 本の太い帯に見えた）。
    #[test]
    fn thin_days_keep_a_gap() {
        let days: Vec<String> = (1..=30).map(|i| format!("2026-09-{i:02}")).collect();
        let cells: Vec<(&str, &str, i64)> = days.iter().map(|k| ("圧延", k.as_str(), 1)).collect();
        let mut d = answer(&cells);
        d["dims"]["rows"][1] = json!({"column": "日付", "part": "date"});
        for w in [230., 247., 263., 281.] {
            let (p, _) = drawn(&json!({"visual": "swimlane", "fmt": {}}), &d, (w, 200.));
            let of = |m: &Mark| if let Mark::Box { x, w, key: Some(_), .. } = m { Some((*x, *w)) } else { None };
            let xs: Vec<(f32, f32)> = p.marks.iter().filter_map(of).collect();
            assert!(xs.len() == 30 && xs.iter().all(|x| x.0.fract() == 0. && x.1 >= 2.), "{w}: {xs:?}");
            assert!(xs.windows(2).all(|p| p[1].0 - p[0].0 - p[0].1 >= 1.), "{w}: {xs:?}");
        }
    }

    /// 入らないときは、描く日に値のあるレーンを選ぶ（先頭のレーンと新しい日を別々に選ぶと、升の無い図になった）。値 0 の升も描く。
    #[test]
    fn lanes_with_values_come_first() {
        let days: Vec<String> = (0..60).map(|i| format!("2026-{:02}-{:02}", 1 + i / 28, 1 + i % 28)).collect();
        let lots: Vec<String> = (0..60).map(|i| format!("L{i:03}")).collect();
        let cells: Vec<(&str, &str, i64)> =
            lots.iter().zip(&days).enumerate().map(|(i, (l, d))| (l.as_str(), d.as_str(), (i % 2) as i64)).collect();
        let mut d = answer(&cells);
        d["dims"]["rows"][1] = json!({"column": "日付", "part": "date"});
        let (p, note) = drawn(&json!({"visual": "swimlane", "fmt": {}}), &d, (200., 160.));
        let t = tips(&p);
        assert!(t.len() >= 5 && note.contains("レーン（広げると出ます）"), "{t:?} {note}");
        assert!(t.iter().any(|x| x.ends_with(": 0")) && t.iter().any(|x| x.ends_with(": 1")), "{t:?}");
    }

    /// 列の種類が多くて切れた答えには古い日しか無いので、「新しい方の」と言わない。サンキーの計は、この分の計だと言う。
    #[test]
    fn cut_columns_are_told() {
        let days: Vec<String> = (0..120).map(|i| format!("2024-{:02}-{:02}", 1 + i / 28, 1 + i % 28)).collect();
        let cells: Vec<Value> = days.iter().map(|k| json!({"r": ["圧延"], "c": [k], "v": [3]})).collect();
        let d = json!({"dims": {"rows": [{"column": "工程", "part": ""}], "cols": [{"column": "日付", "part": "date"}]},
            "measures": [{"agg": "count"}], "orders": [["圧延"], days], "cells": cells, "truncated": {"rows": false, "cols": 714}});
        let note = |v: &str, many: bool| drawn(&json!({"visual": v, "_many": many, "fmt": {}}), &d, (300., 200.)).1;
        let swim = note("swimlane", false);
        assert!(swim.starts_with("列は古い方の 120 / 714 種類だけ・描いたのは、その終わりの分") && !swim.contains("新しい方"), "{swim}");
        let sankey = note("sankey", false);
        assert!(sankey.starts_with("列は古い方の 120 / 714 種類だけ") && sankey.contains("この分の計 360"), "{sankey}");
        assert!(note("swimlane", true).split('・').any(|x| x == "列は古い方の分だけ" && crate::model::plot::warns(x)));
    }

    /// 並べた図では、同じ区分の節をどの設備でも同じ色にする（大きい順の色の番号のままだと、設備で入れ替わった）。
    #[test]
    fn a_source_has_one_color_in_every_chart() {
        let (a, b) = (answer(&[("生産", "A", 30), ("検査", "A", 10)]), answer(&[("生産", "A", 10), ("検査", "A", 30)]));
        let p = json!({"visual": "sankey", "fmt": {}});
        let kinds = super::super::kinds(&p, &a);
        assert_eq!(kinds, ["生産", "検査"], "最後の段は灰なので配らない");
        let many = json!({"visual": "sankey", "fmt": {}, "_many": true, "_kinds": kinds});
        let color = |d: &Value| {
            let of = |m: &Mark| match m {
                Mark::Box { title, tone, .. } if title.starts_with("生産: ") => Some(*tone),
                _ => None,
            };
            drawn(&many, d, (300., 200.)).0.marks.iter().find_map(of).unwrap()
        };
        assert_eq!(color(&a), color(&b));
    }

    /// 日のレーンがとても多くても、全部の日数を言う（空けて並べる日は 2,000 日までなので、その数で頭打ちになった）。
    #[test]
    fn all_day_lanes_are_counted() {
        let days = ["2018-01-01", "2026-01-01"];
        let cells: Vec<Value> = days.iter().map(|k| json!({"r": [k], "c": ["1直"], "v": [3]})).collect();
        let d = json!({"dims": {"rows": [{"column": "作業日", "part": "date"}], "cols": [{"column": "直"}]}, "measures": [{"agg": "count"}],
            "orders": [days, ["1直"]], "cells": cells});
        let (_, note) = drawn(&json!({"visual": "swimlane", "fmt": {}}), &d, (600., 300.));
        assert!(note.contains(" / 2,923 日"), "{note}");
    }

    /// 帯は値の分だけ太く、節の高さは入る帯の計と同じ。
    #[test]
    fn ribbons_add_up_to_the_nodes() {
        let d = answer(&[("圧延", "A", 30), ("圧延", "B", 10), ("焼鈍", "A", 20)]);
        let (p, note) = drawn(&json!({"visual": "sankey", "fmt": {}}), &d, (600., 300.));
        let t = tips(&p);
        for x in ["圧延: 40", "焼鈍: 20", "A: 50", "B: 10", "圧延 → A: 30（50.0%）"] {
            assert!(t.contains(&x), "{x} が無い: {t:?}");
        }
        assert_eq!(note, "帯の太さ＝件数・計 60");
        let high = |name: &str| {
            let of = |m: &Mark| if let Mark::Box { h, title, .. } = m { title.starts_with(name).then_some(*h) } else { None };
            p.marks.iter().find_map(of).unwrap()
        };
        assert!((high("圧延: ") / high("焼鈍: ") - 2.).abs() < 0.01);
    }

    /// 節が多い段は、大きい順に入る数までと「その他」。名の字は重ならない。
    #[test]
    fn many_nodes_are_gathered() {
        let names: Vec<String> = (0..30).map(|i| format!("設備{i:02}")).collect();
        let cells: Vec<(&str, &str, i64)> =
            names.iter().enumerate().map(|(i, k)| ("圧延", k.as_str(), if i == 0 { 1000 } else { 1 })).collect();
        let (p, _) = drawn(&json!({"visual": "sankey", "fmt": {}}), &answer(&cells), (600., 200.));
        assert!(tips(&p).iter().any(|t| t.starts_with("その他（23）")), "{:?}", tips(&p));
        let ws = words(&p);
        let mut ys: Vec<f32> = ws.iter().filter(|w| w.0.starts_with("設備") || w.0.starts_with("その他")).map(|w| w.2).collect();
        ys.sort_by(f32::total_cmp);
        assert!(ys.windows(2).filter(|w| w[0] > 13.).all(|w| w[1] - w[0] >= 12.), "{ys:?}");
    }

    /// 足して全体にならない値は、流れにしない。
    #[test]
    fn averages_do_not_flow() {
        let mut d = answer(&[("圧延", "A", 30)]);
        d["measures"] = json!([{"agg": "avg", "column": "厚さ"}]);
        let (p, _) = drawn(&json!({"visual": "sankey", "fmt": {}}), &d, (600., 300.));
        assert!(p.empty.starts_with("サンキー図"), "{}", p.empty);
    }

    /// 時の段は間の日も空けて並べ、入らない古い日は描かない。
    #[test]
    fn lanes_keep_the_gaps_between_days() {
        let mut d = answer(&[("圧延", "2026-09-01", 4), ("圧延", "2026-09-04", 2), ("焼鈍", "2026-09-03", 1)]);
        d["dims"]["rows"][1] = json!({"column": "日付", "part": "date"});
        let (p, note) = drawn(&json!({"visual": "swimlane", "fmt": {}}), &d, (600., 200.));
        assert_eq!(tips(&p), ["圧延 / 9/1: 4", "圧延 / 9/4: 2", "焼鈍 / 9/3: 1"]);
        assert_eq!(note, "濃さ＝件数");
        let x = |t: &str| words(&p).iter().find(|w| w.0 == t).map(|w| w.1).unwrap();
        assert!((x("9/2") - x("9/1") - (x("9/4") - x("9/3"))).abs() < 0.1);
        let (p, note) = drawn(&json!({"visual": "swimlane", "fmt": {}}), &d, (74., 200.));
        assert!(note.starts_with("新しい方の 3 / 4 日"), "{note}");
        assert_eq!(tips(&p).len(), 2);
        // 打ち間違いの古い日付が 1 つあっても、いまの日付は残り、年も出る
        let mut d = answer(&[("圧延", "1900-01-01", 1), ("圧延", "2026-09-01", 4), ("焼鈍", "2026-09-04", 1)]);
        d["dims"]["rows"][1] = json!({"column": "日付", "part": "date"});
        let (p, note) = drawn(&json!({"visual": "swimlane", "fmt": {}}), &d, (600., 200.));
        assert_eq!(tips(&p), ["圧延 / 9/1: 4", "焼鈍 / 9/4: 1"]);
        assert!(note.contains(" / 46,268 日を描いています"), "{note}");
        assert_eq!(words(&p).iter().filter(|w| w.0 == "2026").count(), 1);
    }

    /// サンキー図の日付は短い名で書く（「2025…」で切れて、どの日か分からなかった）。年がまたがれば年も書く。
    #[test]
    fn days_in_a_sankey_are_short() {
        let of = |days: [&str; 2]| {
            let mut d = answer(&[("圧延", days[0], 4), ("圧延", days[1], 2)]);
            d["dims"]["rows"][1] = json!({"column": "日付", "part": "date"});
            d["truncated"] = json!({"rows": 2100});
            let (p, note) = drawn(&json!({"visual": "sankey", "fmt": {}}), &d, (600., 200.));
            assert!(note.starts_with("2,100 種類のうち先頭の分"), "{note}");
            words(&p).iter().map(|w| w.0.to_string()).collect::<Vec<_>>()
        };
        assert!(of(["2026-09-01", "2026-09-04"]).contains(&"9/4".to_string()));
        assert!(of(["2025-12-31", "2026-01-04"]).contains(&"2026/1/4".to_string()));
    }

    /// 横の並びの月も、日のレーンも、値の無い所を空けて置く（詰めると、続いた月・日に見える）。
    #[test]
    fn months_and_day_lanes_keep_their_gaps() {
        // 値の無い 8 月も空けて並べる
        let mut d = answer(&[("CR1", "2026-07", 2), ("CR1", "2026-09", 3)]);
        d["dims"]["rows"][1] = json!({"column": "日付", "part": "ym"});
        let (p, _) = drawn(&json!({"visual": "swimlane", "fmt": {}}), &d, (600., 200.));
        let xs: Vec<f32> = p.zones.iter().filter_map(|z| if let Area::Rect(x, _, w, _) = z.area { Some(x / w) } else { None }).collect();
        assert!(xs.len() == 2 && xs[1] - xs[0] > 2., "{xs:?}");
        // 日のレーンも、抜けた日を詰めない
        let mut d = answer(&[("2026-09-08", "1直", 2), ("2026-09-11", "1直", 3)]);
        d["dims"]["rows"][0] = json!({"column": "日付", "part": "date"});
        let (p, _) = drawn(&json!({"visual": "swimlane", "fmt": {}}), &d, (600., 300.));
        let days: Vec<&str> = words(&p).iter().map(|w| w.0).filter(|t| t.contains('/')).collect();
        assert_eq!(days, ["9/8", "9/9", "9/10", "9/11"]);
    }

    /// 段の重なった節の名が入らないときは、後ろの段の名を残す（「（空欄）/ …」が続いて、どれか分からなかった）。
    #[test]
    fn a_long_node_name_keeps_its_tail() {
        let mut d = answer(&[]);
        d["cells"] = json!([]);
        let p = json!({"visual": "sankey", "fmt": {}});
        let wide = |t: &str, fs: f32, _: bool| t.chars().map(|c| if c.is_ascii() { 0.58 } else { 1. }).sum::<f32>() * fs;
        let c = Draw::new(&p, &d, (600., 300.), &wide);
        let t = c.fit_tail("とても長い客先の名前 / T6", 80.);
        assert!(t.ends_with(" / T6") && t.contains('…'), "{t}");
        assert_eq!(c.fit_tail("客先 / T6", 200.), "客先 / T6");
    }

    /// レーンが日のときは、名は短い日付にし、入らない分は古い日から外す。
    #[test]
    fn lanes_of_days_keep_the_newest() {
        let days: Vec<String> = (1..=20).map(|i| format!("2026-09-{i:02}")).collect();
        let cells: Vec<(&str, &str, i64)> = days.iter().map(|k| (k.as_str(), "1直", 2)).collect();
        let mut d = answer(&cells);
        d["dims"]["rows"][0] = json!({"column": "日付", "part": "date"});
        let (p, note) = drawn(&json!({"visual": "swimlane", "fmt": {}}), &d, (600., 200.));
        let ws = words(&p);
        let names: Vec<&str> = ws.iter().map(|w| w.0).filter(|t| t.contains('/')).collect();
        assert!(names.contains(&"9/20") && !names.contains(&"9/1"), "{names:?}");
        assert!(note.starts_with(&format!("新しい方の {} / 20 日", names.len())), "{note}");
        // 日付の無い（空欄）はレーンにしない・年月の段は「か月」で数える
        let cells: Vec<(&str, &str, i64)> = [("", "1直", 99)].into_iter().chain(days.iter().map(|k| (k.as_str(), "1直", 2))).collect();
        let mut d = answer(&cells);
        d["dims"]["rows"][0] = json!({"column": "日付", "part": "ym"});
        let (p, note) = drawn(&json!({"visual": "swimlane", "fmt": {}}), &d, (600., 200.));
        assert!(note.contains(" / 20 か月を描いています") && note.contains(super::super::control::NO_PLACE), "{note}");
        assert!(!tips(&p).iter().any(|t| t.ends_with(": 99")));
        assert!(is_newest(note.split('・').next().unwrap()));
    }
}

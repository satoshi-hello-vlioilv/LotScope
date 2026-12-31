//! ロットの流れのパネルを描く物の組み立て（dashboard-ops.js の lgScene・lgLayout・lgFit・lgLanes・lgAxis・lgHeads・lgLot・lgFoot を写した物）。
//!
//! 描く道具（GPUI など）に依らない「描く物の一覧」（Prim）と下の段（Foot）を作る。字の幅だけは描く道具に測らせる（Measure）。
//! 数・寸法・決まりは画面（JS）と同じにする。違うのは、触れた（hover）ロットも組み直しで浮かせること（JS は CSS の :hover）。

use crate::answer::{Answer, Lot, civil};
use std::collections::{HashMap, HashSet};

/// 色（0〜1 の rgba）
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

pub const fn hex(v: u32) -> Rgba {
    Rgba {
        r: ((v >> 16) & 255) as f32 / 255.0,
        g: ((v >> 8) & 255) as f32 / 255.0,
        b: (v & 255) as f32 / 255.0,
        a: 1.0,
    }
}

impl Rgba {
    pub fn alpha(self, a: f32) -> Rgba {
        Rgba {
            a: self.a * a,
            ..self
        }
    }
}

// 画面の色（app.css の --surface など・dashboard.css の .lg-wrap の値・dashboard-ops.js の CATS）
pub const SURFACE: Rgba = hex(0xffffff);
pub const INK: Rgba = hex(0x1b2733);
pub const MUTED: Rgba = hex(0x5d6b77);
pub const LINE: Rgba = hex(0xdbe3e9);
pub const LG_ALT: Rgba = hex(0xf4f6f7);
pub const LG_GRID: Rgba = hex(0xe3e7e9);
pub const LG_GRAY: Rgba = hex(0x5a6f77);
pub const WORK: Rgba = hex(0x2f7d78);
pub const DAY: Rgba = hex(0x5f6f76);
pub const NOW: Rgba = hex(0xc9564a);
pub const NOW_INK: Rgba = hex(0xa3322a);
pub const CATS: [Rgba; 8] = [
    hex(0x9a5f12),
    hex(0x0f6f63),
    hex(0x5e46a8),
    hex(0x4a7318),
    hex(0x953f68),
    hex(0x5a6f77),
    hex(0x7a5410),
    hex(0x2f5f7a),
];

const LG_TH: [f64; 2] = [5.0, 18.0];
const LG_LP: [f64; 2] = [2.0, 10.0];
const LG_LANE: f64 = 12.0;
const WD: [&str; 7] = ["日", "月", "火", "水", "木", "金", "土"];

/// 字の幅を測る（描く道具の字体で）
pub trait Measure {
    fn width(&self, text: &str, px: f32, weight: u16) -> f32;
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Anchor {
    Start,
    Middle,
    End,
}

/// 1 つの字の切れ（tspan）。dx は前の切れの後ろからの空き
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub text: String,
    pub px: f32,
    pub weight: u16,
    pub color: Rgba,
    pub dx: f32,
}

/// 描く物。y の字は基準線（SVG の text と同じ）
#[derive(Debug, Clone, PartialEq)]
pub enum Prim {
    Rect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        fill: Rgba,
        stroke: Option<(Rgba, f32)>,
        stripes: bool,
    },
    Line {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        color: Rgba,
        width: f32,
        dash: Option<(f32, f32)>,
    },
    Diamond {
        cx: f32,
        cy: f32,
        r: f32,
        fill: Rgba,
        stroke: Rgba,
        width: f32,
    },
    Text {
        x: f32,
        y: f32,
        runs: Vec<Run>,
        anchor: Anchor,
        halo: Option<(Rgba, f32)>,
    },
}

/// 選んだロット（keys: 浮かせるロット・focus: 下の段に出す 1 本）
#[derive(Debug, Clone, Default)]
pub struct Pick {
    pub keys: Vec<String>,
    pub focus: String,
    pub batch: bool,
}

impl Pick {
    pub fn has(&self, k: &str) -> bool {
        self.keys.iter().any(|x| x == k)
    }
}

/// 下の段（og-foot）の中身
#[derive(Debug, Clone, Default)]
pub struct Foot {
    /// 選んだ 1 本の札: (色, 名前, LT の一言)。None なら使い方の一言
    pub pill: Option<(Rgba, String, String)>,
    /// 何本も選んだとき: (数の言葉, 札の名前…)
    pub set: Option<(String, Vec<(String, bool)>)>,
    pub any_run: bool,
    pub any_open: bool,
    pub dense: bool,
    pub shown: Option<String>,
}

/// 押したときに当てる形（ロットの番号と、その棒の箱）
#[derive(Debug, Clone)]
pub struct Hit {
    pub lot: usize,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// まとめた棒（1 回の作業に何ロットも）の印。押すとその作業の全ロット
    pub batch: Option<String>,
}

/// 組み立てた 1 枚
#[derive(Debug, Clone, Default)]
pub struct Frame {
    pub prims: Vec<Prim>,
    pub svg_h: f32,
    pub foot: Foot,
    pub hits: Vec<Hit>,
    /// 描いたロットの鍵（hits の lot の番号の先）
    pub drawn: Vec<String>,
}

pub fn lt_text(m: Option<f64>) -> String {
    match m {
        None => "–".into(),
        Some(m) if m >= 6000.0 => format!("{}h", (m / 60.0).round()),
        Some(m) => format!("{:.1}h", m / 60.0),
    }
}

pub fn day_text(t: f64) -> String {
    let (_, m, d, _, _, wd) = civil(t);
    format!("{m}/{d}({})", WD[wd])
}

pub fn hm(t: f64) -> String {
    let (_, _, _, h, mi, _) = civil(t);
    format!("{h}:{mi:02}")
}

/// 幅 w に入る字（入らなければ入る所までで「…」）
pub fn fit_w(m: &dyn Measure, s: &str, w: f32, px: f32, weight: u16) -> String {
    if m.width(s, px, weight) <= w {
        return s.to_string();
    }
    let cs: Vec<char> = s.chars().collect();
    let (mut lo, mut hi) = (1usize, cs.len().saturating_sub(1).max(1));
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let t: String = cs[..mid].iter().collect::<String>() + "…";
        if m.width(&t, px, weight) <= w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    cs[..lo.min(cs.len())].iter().collect::<String>() + "…"
}

/// 数の所は数として比べる（localeCompare の numeric の代わり）
pub fn natural(a: &str, b: &str) -> std::cmp::Ordering {
    fn chunks(s: &str) -> Vec<(bool, String)> {
        let mut out: Vec<(bool, String)> = Vec::new();
        for c in s.chars() {
            let d = c.is_ascii_digit();
            match out.last_mut() {
                Some((k, t)) if *k == d => t.push(c),
                _ => out.push((d, c.to_string())),
            }
        }
        out
    }
    let (x, y) = (chunks(a), chunks(b));
    for (p, q) in x.iter().zip(y.iter()) {
        let o = if p.0 && q.0 {
            p.1.parse::<u128>()
                .unwrap_or(0)
                .cmp(&q.1.parse::<u128>().unwrap_or(0))
        } else {
            p.1.cmp(&q.1)
        };
        if o.is_ne() {
            return o;
        }
    }
    x.len().cmp(&y.len())
}

fn batch_key(l: &Lot, k: usize) -> String {
    let s = &l.steps[k];
    format!(
        "{}|{}|{}|{}",
        s.eq,
        s.start_text,
        s.end_text,
        if s.run { "r" } else { "" }
    )
}

/// 描く物の元（lgScene）
pub struct Scene<'a> {
    pub d: &'a Answer,
    pub w: f64,
    pub lots: Vec<usize>,
    pub lanes: Vec<usize>,
    pub group_color: HashMap<String, Rgba>,
    pub by_key: bool,
    pub x0: f64,
    pub x1: f64,
    pub heads: bool,
    pub ax: f64,
    pub ty: f64,
    pub foot_h: f64,
    pub lw: f64,
    pub rw: f64,
    pub tw: f64,
    pub xr: f64,
}

impl<'a> Scene<'a> {
    pub fn new(d: &'a Answer, w: f64, pick: &Pick, m: &dyn Measure) -> Scene<'a> {
        let all = &d.lots;
        let cap = 8usize.max(120usize.min((w / 14.0).floor() as usize));
        let extra: Vec<usize> = (cap.min(all.len())..all.len())
            .filter(|&i| pick.has(&all[i].key))
            .collect();
        let mut lots: Vec<usize> = (0..all.len().min(cap.saturating_sub(extra.len()))).collect();
        lots.extend(extra);
        let used: HashSet<usize> = lots
            .iter()
            .flat_map(|&i| all[i].steps.iter().map(|s| s.eq))
            .collect();
        let mut order: Vec<usize> = d.route.clone();
        order.extend((0..d.equips.len()).filter(|i| !d.route.contains(i)));
        let lanes: Vec<usize> = order.into_iter().filter(|i| used.contains(i)).collect();
        let by_key = d.keys.len() > 1;
        let group_of = |l: &Lot| {
            if by_key {
                l.parts.first().cloned().unwrap_or_default()
            } else {
                l.key.clone()
            }
        };
        let mut groups: Vec<String> = Vec::new();
        let mut seen = HashSet::new();
        for l in all {
            let g = group_of(l);
            if seen.insert(g.clone()) {
                groups.push(g);
            }
        }
        groups.sort_by(|a, b| natural(a, b));
        let group_color = groups
            .iter()
            .enumerate()
            .map(|(i, g)| (g.clone(), CATS[i % CATS.len()]))
            .collect();
        let (mut x0, mut x1) = (f64::INFINITY, f64::NEG_INFINITY);
        for &i in &lots {
            for s in &all[i].steps {
                x0 = x0.min(s.start);
                x1 = x1.max(end_of(d, s).unwrap_or(s.start));
            }
        }
        let span0 = (x1 - x0).max(3_600_000.0);
        x1 += span0 * 0.02;
        x0 -= span0 * 0.02;
        let heads = by_key;
        let ax = 32.0 + if heads { 26.0 } else { 0.0 };
        let name_w = lanes
            .iter()
            .map(|&i| m.width(&d.equips[i].name, 12.5, 700) as f64)
            .fold(f64::NEG_INFINITY, f64::max);
        let lw = 56f64.max((w * 0.16).min(name_w + 24.0));
        let rw = if w >= 620.0 { 128.0 } else { 0.0 };
        let tw = 80f64.max(w - lw - rw - 10.0);
        Scene {
            d,
            w,
            lots,
            lanes,
            group_color,
            by_key,
            x0,
            x1,
            heads,
            ax,
            ty: 26.0,
            foot_h: 26.0,
            lw,
            rw,
            tw,
            xr: lw + tw,
        }
    }

    pub fn x(&self, t: f64) -> f64 {
        self.lw + (t - self.x0) / (self.x1 - self.x0) * self.tw
    }

    fn group_of(&self, l: &Lot) -> String {
        if self.by_key {
            l.parts.first().cloned().unwrap_or_default()
        } else {
            l.key.clone()
        }
    }

    pub fn lot_color(&self, l: &Lot) -> Rgba {
        self.group_color
            .get(&self.group_of(l))
            .copied()
            .unwrap_or(WORK)
    }

    fn label_of(&self, l: &Lot) -> String {
        l.parts.last().cloned().unwrap_or_else(|| l.key.clone())
    }
}

fn end_of(d: &Answer, s: &crate::answer::Step) -> Option<f64> {
    match s.end {
        Some(e) => Some(e),
        None if s.run => Some(d.now),
        None => None,
    }
}

#[derive(Debug, Clone)]
pub struct Unit {
    pub eq: usize,
    pub a: f64,
    pub b: f64,
    pub n: usize,
    pub track: usize,
    pub room: f64,
    pub next: f64,
    pub batch: String,
}

/// 棒の単位・段・高さ（lgLayout）
pub struct Layout {
    pub lots: Vec<usize>,
    pub units: Vec<Unit>,
    pub unit_of: HashMap<(usize, usize), usize>,
    pub dense: bool,
    pub th: f64,
    pub bh: f64,
    pub lane_y: HashMap<usize, (f64, f64)>,
    pub n_of: HashMap<usize, usize>,
    pub bottom: f64,
    pub tight: bool,
}

impl Layout {
    pub fn y_of(&self, u: &Unit) -> f64 {
        let (ly, lh) = self.lane_y[&u.eq];
        ly + (lh - self.n_of[&u.eq] as f64 * self.th) / 2.0
            + u.track as f64 * self.th
            + self.th / 2.0
    }
}

fn total(ns: &[usize], t: f64, lp: f64) -> f64 {
    ns.iter().map(|&n| LG_LANE.max(n as f64 * t + lp)).sum()
}

pub fn layout(s: &Scene, lots: &[usize], avail: f64) -> Layout {
    let d = s.d;
    let mut units: Vec<Unit> = Vec::new();
    let mut by_key: HashMap<String, usize> = HashMap::new();
    let mut unit_of = HashMap::new();
    for (li, &i) in lots.iter().enumerate() {
        let l = &d.lots[i];
        for (k, st) in l.steps.iter().enumerate() {
            let a = s.x(st.start);
            let b = match end_of(d, st) {
                None => a + 7.0,
                Some(e) => s.x(e),
            };
            let uk = batch_key(l, k);
            let idx = *by_key.entry(uk.clone()).or_insert_with(|| {
                units.push(Unit {
                    eq: st.eq,
                    a,
                    b: b.max(a + 3.0),
                    n: 0,
                    track: 0,
                    room: f64::INFINITY,
                    next: s.xr,
                    batch: uk,
                });
                units.len() - 1
            });
            units[idx].n += 1;
            unit_of.insert((li, k), idx);
        }
    }
    let mut tracks: HashMap<usize, Vec<f64>> = s.lanes.iter().map(|&i| (i, Vec::new())).collect();
    let mut last: HashMap<(usize, usize), usize> = HashMap::new();
    let mut sorted: Vec<usize> = (0..units.len()).collect();
    sorted.sort_by(|&p, &q| {
        units[p]
            .a
            .partial_cmp(&units[q].a)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    for ui in sorted {
        let (eq, a, b) = (units[ui].eq, units[ui].a, units[ui].b);
        let ts = tracks.entry(eq).or_default();
        let t = match ts.iter().position(|&end| a >= end + 3.0) {
            Some(t) => t,
            None => {
                ts.push(f64::NEG_INFINITY);
                ts.len() - 1
            }
        };
        if let Some(&prev) = last.get(&(eq, t)) {
            units[prev].next = a;
        }
        units[ui].room = a - ts[t];
        ts[t] = ts[t].max(b);
        units[ui].track = t;
        last.insert((eq, t), ui);
    }
    let need: Vec<usize> = s.lanes.iter().map(|i| tracks[i].len().max(1)).collect();
    let max_need = need.iter().copied().max().unwrap_or(1);
    let mut cap = max_need;
    while cap > 1
        && total(
            &need.iter().map(|&n| n.min(cap)).collect::<Vec<_>>(),
            LG_TH[0],
            LG_LP[0],
        ) > avail
    {
        cap -= 1;
    }
    let ns: Vec<usize> = need.iter().map(|&n| n.min(cap)).collect();
    let n_of: HashMap<usize, usize> = s.lanes.iter().copied().zip(ns.iter().copied()).collect();
    let dense = cap < max_need;
    if dense {
        for u in units.iter_mut() {
            let n = n_of[&u.eq];
            if u.track >= n {
                u.track %= n;
                u.room = 0.0;
                u.next = u.b;
            }
        }
    }
    let (mut th, mut lp_) = (LG_TH[0], LG_LP[0]);
    let sum_ns: usize = ns.iter().sum();
    let mut lp = LG_LP[1];
    while lp >= LG_LP[0] && th == LG_TH[0] && lp_ == LG_LP[0] {
        let t = LG_TH[1].min(((avail - ns.len() as f64 * lp) / sum_ns.max(1) as f64).floor());
        if t >= (if lp > LG_LP[0] { 8.0 } else { LG_TH[0] }) && total(&ns, t, lp) <= avail {
            th = t;
            lp_ = lp;
        }
        lp -= 2.0;
    }
    while th < LG_TH[1] && total(&ns, th + 1.0, lp_) <= avail {
        th += 1.0;
    }
    let mut lane_y = HashMap::new();
    let mut y = s.ax;
    let mut min_h = f64::INFINITY;
    for &i in &s.lanes {
        let h = LG_LANE.max(n_of[&i] as f64 * th + lp_);
        lane_y.insert(i, (y, h));
        min_h = min_h.min(h);
        y += h;
    }
    Layout {
        lots: lots.to_vec(),
        units,
        unit_of,
        dense,
        th,
        bh: (th - 3.0).max(4.0),
        lane_y,
        n_of,
        bottom: y,
        tight: min_h < 16.0,
    }
}

/// 入り切らないときは、出す順の前から入る数だけ（lgFit）
pub fn fit(s: &Scene, avail: f64, pick: &Pick) -> Layout {
    let l = layout(s, &s.lots, avail);
    if !l.dense {
        return l;
    }
    let picks = s
        .lots
        .iter()
        .filter(|&&i| pick.has(&s.d.lots[i].key))
        .count();
    let take = |m: usize| -> Vec<usize> {
        let mut room = m.saturating_sub(picks) as i64;
        s.lots
            .iter()
            .copied()
            .filter(|&i| {
                if pick.has(&s.d.lots[i].key) {
                    return true;
                }
                room -= 1;
                room >= 0
            })
            .collect()
    };
    let (mut lo, mut hi) = (0usize, s.lots.len().saturating_sub(1));
    while lo < hi {
        let m = (lo + hi).div_ceil(2);
        if layout(s, &take(m), avail).dense {
            hi = m - 1;
        } else {
            lo = m;
        }
    }
    if lo > 0 {
        layout(s, &take(lo), avail)
    } else {
        l
    }
}

fn text1(
    x: f64,
    y: f64,
    t: impl Into<String>,
    px: f32,
    weight: u16,
    color: Rgba,
    anchor: Anchor,
) -> Prim {
    Prim::Text {
        x: x as f32,
        y: y as f32,
        runs: vec![Run {
            text: t.into(),
            px,
            weight,
            color,
            dx: 0.0,
        }],
        anchor,
        halo: None,
    }
}

/// レーンの地・工程名・右の平均（lgLanes）
fn lanes(s: &Scene, l: &Layout, m: &dyn Measure, g: &mut Vec<Prim>) {
    for (n, &i) in s.lanes.iter().enumerate() {
        let (ly, lh) = l.lane_y[&i];
        let e = &s.d.equips[i];
        let cy = ly + lh / 2.0;
        g.push(Prim::Rect {
            x: 0.0,
            y: ly as f32,
            w: s.w as f32,
            h: lh as f32,
            r: 0.0,
            fill: if n % 2 == 1 { LG_ALT } else { SURFACE },
            stroke: None,
            stripes: false,
        });
        g.push(Prim::Rect {
            x: 6.0,
            y: (cy - 6.0) as f32,
            w: 5.0,
            h: 12.0,
            r: 1.5,
            fill: LG_GRAY,
            stroke: None,
            stripes: false,
        });
        let px = if l.tight { 11.0 } else { 12.5 };
        g.push(text1(
            16.0,
            cy + 4.0,
            fit_w(m, &e.name, (s.lw - 22.0) as f32, px, 700),
            px,
            700,
            INK,
            Anchor::Start,
        ));
        if s.rw > 0.0 {
            let mut runs = vec![Run {
                text: lt_text(e.avg),
                px: 12.0,
                weight: 700,
                color: INK,
                dx: 0.0,
            }];
            runs.push(Run {
                text: if n > 0 {
                    format!("待ち {}", lt_text(e.wait))
                } else {
                    String::new()
                },
                px: 12.0,
                weight: 400,
                color: MUTED,
                dx: 8.0,
            });
            g.push(Prim::Text {
                x: (s.xr + 12.0) as f32,
                y: (cy + 4.0) as f32,
                runs,
                anchor: Anchor::Start,
                halo: None,
            });
        }
    }
    if s.rw > 0.0 {
        let runs = vec![
            Run {
                text: "平均の作業".into(),
                px: 11.0,
                weight: 700,
                color: MUTED,
                dx: 0.0,
            },
            Run {
                text: "待ち".into(),
                px: 11.0,
                weight: 400,
                color: MUTED,
                dx: 6.0,
            },
        ];
        g.push(Prim::Text {
            x: (s.xr + 12.0) as f32,
            y: s.ty as f32,
            runs,
            anchor: Anchor::Start,
            halo: None,
        });
    }
}

/// 目盛り・日の線・いまの線（lgAxis。時刻の軸）
fn axis(s: &Scene, l: &Layout, m: &dyn Measure, g: &mut Vec<Prim>) {
    let px_h = s.tw / ((s.x1 - s.x0) / 3_600_000.0);
    let inside = |x: f64, w: f64| x - w / 2.0 >= s.lw - 8.0 && x + w / 2.0 <= s.xr;
    let step_h = [1.0, 2.0, 3.0, 4.0, 6.0, 12.0, 24.0]
        .into_iter()
        .find(|h| px_h * h >= 30.0)
        .unwrap_or(24.0) as i64;
    let f = (s.x0 / 3_600_000.0).floor() * 3_600_000.0;
    let mut t = f + 3_600_000.0;
    while t <= s.x1 {
        let (_, _, _, h, _, _) = civil(t);
        let x = s.x(t);
        if h == 0 {
            g.push(Prim::Line {
                x1: x as f32,
                y1: s.ax as f32,
                x2: x as f32,
                y2: l.bottom as f32,
                color: DAY,
                width: 1.0,
                dash: Some((3.0, 2.0)),
            });
            let lb = day_text(t);
            if s.x(s.x1.min(t + 86_400_000.0)) - x > m.width(&lb, 12.0, 700) as f64 + 6.0 {
                g.push(text1(x + 3.0, 11.0, lb, 11.5, 700, INK, Anchor::Start));
            }
        }
        if h % step_h == 0
            && (h != 0 || step_h < 24)
            && inside(x, m.width(&h.to_string(), 12.0, 400) as f64)
        {
            g.push(text1(
                x,
                s.ty,
                h.to_string(),
                11.0,
                400,
                MUTED,
                Anchor::Middle,
            ));
        }
        t += 3_600_000.0;
    }
    let next = s.x((s.x0 / 86_400_000.0).floor() * 86_400_000.0 + 86_400_000.0);
    let d0 = day_text(s.x0);
    if next - s.lw > m.width(&d0, 12.0, 700) as f64 + 10.0 {
        g.push(text1(s.lw + 2.0, 11.0, d0, 11.5, 700, INK, Anchor::Start));
    }
    if s.d.now > s.x0 && s.d.now < s.x1 {
        let x = s.x(s.d.now) as f32;
        g.push(Prim::Line {
            x1: x,
            y1: (s.ty + 4.0) as f32,
            x2: x,
            y2: l.bottom as f32,
            color: NOW,
            width: 1.4,
            dash: Some((4.0, 3.0)),
        });
        g.push(text1(
            x as f64 - 3.0,
            s.ty - 10.0,
            "いま",
            11.0,
            700,
            NOW_INK,
            Anchor::End,
        ));
    }
}

/// 最初のキー（鋳造番号）の帯（lgHeads）
fn heads(s: &Scene, l: &Layout, m: &dyn Measure, g: &mut Vec<Prim>) {
    if !s.heads {
        return;
    }
    let mut right = [s.lw - 4.0, s.lw - 4.0];
    let short = |k: &str| -> String {
        match k.rfind(['-', '_', '/', ' ', '.']) {
            Some(p) => k[p..].to_string(),
            None => k.to_string(),
        }
    };
    let mut first: Vec<(String, f64)> = Vec::new();
    for &i in &l.lots {
        let lot = &s.d.lots[i];
        let k = lot.parts.first().cloned().unwrap_or_default();
        let x = s.x(lot.start);
        match first.iter_mut().find(|(kk, _)| *kk == k) {
            Some(e) => e.1 = e.1.min(x),
            None => first.push((k, x)),
        }
    }
    first.sort_by(|u, v| u.1.partial_cmp(&v.1).unwrap_or(std::cmp::Ordering::Equal));
    for (k, x) in first {
        for word in [k.clone(), short(&k)] {
            let w = m.width(&word, 11.0, 700) as f64;
            let Some(row) = [0usize, 1]
                .into_iter()
                .find(|&r| x >= right[r] + 6.0 && x + w <= s.xr)
            else {
                continue;
            };
            let fill = if s.by_key {
                s.group_color.get(&k).copied().unwrap_or(INK)
            } else {
                INK
            };
            g.push(text1(
                x,
                s.ax - 16.0 + row as f64 * 12.0,
                word,
                11.0,
                800,
                fill,
                Anchor::Start,
            ));
            right[row] = x + w;
            break;
        }
    }
}

/// 1 本のロット（糸 → 棒 → まとめた数 → 字）。hot … 触れた・選んだロット（浮かせる）、dim … ほかが浮いているので薄くする
#[allow(clippy::too_many_arguments)]
fn lot(
    s: &Scene,
    l: &Layout,
    m: &dyn Measure,
    li: usize,
    hot: bool,
    dim: bool,
    g: &mut Vec<Prim>,
    hits: &mut Vec<Hit>,
) {
    let lot = &s.d.lots[l.lots[li]];
    let c = s.lot_color(lot);
    let op = if dim { 0.18 } else { 1.0 };
    let us: Vec<&Unit> = (0..lot.steps.len())
        .map(|k| &l.units[l.unit_of[&(li, k)]])
        .collect();
    let pos: Vec<(f64, f64, f64)> = us.iter().map(|u| (u.a, u.b, l.y_of(u))).collect();
    let (str_c, str_w) = if hot {
        (c, 2.4)
    } else {
        (LG_GRAY.alpha(0.3), 1.4)
    };
    let mut prev: Option<usize> = None;
    for (k, st) in lot.steps.iter().enumerate() {
        if let Some(p) = prev
            && end_of(s.d, &lot.steps[p]).is_some()
        {
            let (_, pb, py) = pos[p];
            let (a, _, cy) = pos[k];
            let ax = pb.max(a);
            g.push(Prim::Line {
                x1: pb as f32,
                y1: py as f32,
                x2: ax as f32,
                y2: cy as f32,
                color: str_c.alpha(op),
                width: str_w,
                dash: None,
            });
        }
        if end_of(s.d, st).is_some() || prev.is_none() {
            prev = Some(k);
        }
    }
    let bh = l.bh;
    let fade = if l.dense && !hot { 0.6 } else { 1.0 };
    for (k, st) in lot.steps.iter().enumerate() {
        let (a, b, cy) = pos[k];
        let u = us[k];
        if end_of(s.d, st).is_none() {
            let r = bh / 2.0 + 1.0;
            g.push(Prim::Diamond {
                cx: a as f32,
                cy: cy as f32,
                r: r as f32,
                fill: SURFACE.alpha(op),
                stroke: c.alpha(op),
                width: 2.0,
            });
            hits.push(Hit {
                lot: li,
                x: (a - r) as f32,
                y: (cy - r) as f32,
                w: (2.0 * r) as f32,
                h: (2.0 * r) as f32,
                batch: None,
            });
            continue;
        }
        g.push(Prim::Rect {
            x: a as f32,
            y: (cy - bh / 2.0) as f32,
            w: (b - a) as f32,
            h: bh as f32,
            r: 3f64.min(bh / 2.0) as f32,
            fill: c.alpha(op * fade),
            stroke: Some((SURFACE.alpha(op), 0.6)),
            stripes: st.run,
        });
        hits.push(Hit {
            lot: li,
            x: a as f32,
            y: (cy - bh / 2.0) as f32,
            w: (b - a) as f32,
            h: bh as f32,
            batch: (u.n > 1).then(|| u.batch.clone()),
        });
        let nt = format!("×{}", u.n);
        let nw = m.width(&nt, 11.0, 700) as f64;
        if u.n > 1 && bh >= 9.0 && b - a > nw + 8.0 {
            g.push(text1(
                b - 4.0,
                cy + 3.8,
                nt,
                11.0,
                800,
                SURFACE.alpha(op),
                Anchor::End,
            ));
        } else if u.n > 1 && l.th >= 7.0 && u.next - b > nw + 6.0 {
            g.push(text1(
                b + 3.0,
                cy + 3.8,
                nt,
                11.0,
                700,
                INK.alpha(op),
                Anchor::Start,
            ));
        } else if u.n > 1 && b - a > nw + 4.0 {
            let mut t = text1(b - 2.0, cy + 3.8, nt, 11.0, 700, INK.alpha(op), Anchor::End);
            if let Prim::Text { halo, .. } = &mut t {
                *halo = Some((SURFACE.alpha(op), 3.0));
            }
            g.push(t);
        }
    }
    let word = s.label_of(lot);
    let (fa, _, fy) = pos[0];
    let ww = m.width(&word, 11.0, 700) as f64 + 6.0;
    if !word.is_empty() && l.th >= 9.0 && fa - s.lw > ww && us[0].room > ww + 4.0 {
        let mut t = text1(
            fa - 3.0,
            fy + 3.8,
            word,
            11.0,
            700,
            c.alpha(op),
            Anchor::End,
        );
        if let Prim::Text { halo, .. } = &mut t {
            *halo = Some((SURFACE.alpha(op), 3.0));
        }
        g.push(t);
    }
}

fn lot_lt(l: &Lot) -> String {
    if l.state == "open" {
        return "LT –（終了なし）".into();
    }
    format!(
        "LT {}{}・工程 {}・待ち {}",
        lt_text(l.lead),
        if l.state == "run" {
            "（作業中）"
        } else {
            ""
        },
        lt_text(Some(l.busy)),
        lt_text(l.wait)
    )
}

/// パネル 1 枚（lotgantt の図と下の段）。w・h はパネルの中の大きさ、hover は触れているロットの鍵
pub fn frame(
    d: &Answer,
    w: f64,
    h: f64,
    pick: &Pick,
    hover: Option<&str>,
    m: &dyn Measure,
) -> Frame {
    let mut f = Frame::default();
    if d.lots.is_empty() {
        return f;
    }
    let s = Scene::new(d, w, pick, m);
    let l = fit(&s, h - s.ax - s.foot_h, pick);
    let mut g = Vec::new();
    lanes(&s, &l, m, &mut g);
    axis(&s, &l, m, &mut g);
    heads(&s, &l, m, &mut g);
    let has = l.lots.iter().any(|&i| pick.has(&d.lots[i].key));
    let mut seq: Vec<usize> = (0..l.lots.len()).collect();
    seq.sort_by_key(|&li| pick.has(&d.lots[l.lots[li]].key));
    for li in seq {
        let key = &d.lots[l.lots[li]].key;
        let picked = pick.has(key);
        let hov = hover == Some(key.as_str());
        let dim = (has || hover.is_some()) && !picked && !hov;
        lot(&s, &l, m, li, picked || hov, dim, &mut g, &mut f.hits);
    }
    f.prims = g;
    f.svg_h = (l.bottom + 2.0) as f32;
    f.drawn = l.lots.iter().map(|&i| d.lots[i].key.clone()).collect();
    // 下の段
    let one = d.lots.iter().find(|x| x.key == pick.focus);
    if pick.keys.len() == 1
        && let Some(o) = one
    {
        f.foot.pill = Some((s.lot_color(o), o.parts.join(" "), lot_lt(o)));
    } else if !pick.keys.is_empty() {
        let mem = pick
            .keys
            .iter()
            .filter_map(|k| d.lots.iter().find(|x| &x.key == k))
            .map(|x| (s.label_of(x), x.key == pick.focus))
            .collect();
        f.foot.set = Some((
            format!(
                "{} {} ロット",
                if pick.batch {
                    "同じ作業の"
                } else {
                    "当たる"
                },
                pick.keys.len()
            ),
            mem,
        ));
    }
    f.foot.any_run = l.lots.iter().any(|&i| d.lots[i].state == "run");
    f.foot.any_open = l
        .lots
        .iter()
        .any(|&i| d.lots[i].steps.iter().any(|st| st.end.is_none() && !st.run));
    f.foot.dense = l.dense;
    let all = if d.count > 0 { d.count } else { d.lots.len() };
    if l.lots.len() < all {
        f.foot.shown = Some(format!("始まった順に {}／{} ロット", l.lots.len(), all));
    }
    f
}

/// 押した所 → 選び方（lgBind の click と同じ決まり）
pub fn click(d: &Answer, f: &Frame, pick: &Pick, x: f32, y: f32) -> Pick {
    let hit = f
        .hits
        .iter()
        .rev()
        .find(|h| x >= h.x && x <= h.x + h.w && y >= h.y - 1.0 && y <= h.y + h.h + 1.0);
    let Some(h) = hit else {
        return Pick::default();
    };
    let key = f.drawn[h.lot].clone();
    if let Some(at) = &h.batch {
        let keys: Vec<String> = d
            .lots
            .iter()
            .filter(|l| (0..l.steps.len()).any(|k| &batch_key(l, k) == at))
            .map(|l| l.key.clone())
            .collect();
        let same = keys.len() == pick.keys.len() && keys.iter().all(|k| pick.has(k));
        return if same {
            Pick::default()
        } else {
            Pick {
                keys,
                focus: key,
                batch: true,
            }
        };
    }
    pick_one(pick, &key)
}

/// 1 本を押す（選んでいた 1 本ならはずす）
pub fn pick_one(pick: &Pick, key: &str) -> Pick {
    if pick.keys.len() == 1 && pick.has(key) {
        Pick::default()
    } else {
        Pick {
            keys: vec![key.to_string()],
            focus: key.to_string(),
            batch: false,
        }
    }
}

/// 触れている所のロット
pub fn hover_at(f: &Frame, x: f32, y: f32) -> Option<String> {
    f.hits
        .iter()
        .rev()
        .find(|h| x >= h.x && x <= h.x + h.w && y >= h.y - 1.0 && y <= h.y + h.h + 1.0)
        .map(|h| f.drawn[h.lot].clone())
}

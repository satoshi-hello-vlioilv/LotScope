//! 計算の考え方の 3D の場面を組む（段 G6-3）。数は `explain` の値だけを使い、ここでは見かけの縮尺と置き場だけを決める。
//!
//! 工程を上流（左）→ 下流（右）へ並べる。1 工程 ＝ 奥にコイル、手前に同じコイルを展開した板（頭が左）。板の長さ・厚さ・幅と径は
//! 全工程で同じ縮尺で、長さ・厚さ・幅は短い・薄い・細い工程が消えないよう累乗で縮める。工程の中の位置は実寸の比。
//! 2 か所の汚れの間隔は発生時を決まった見かけに拡大し、下流はその何倍かを実寸の比で描く。

use super::explain::{edge_of, past_text, pasts, wind, Pasts, Proc, Step, Story, Wind};
use super::fmt::upto;
use super::solid::{arc, v3, Kind, Scene, Side, Skin, Stop, V3};
use std::f32::consts::{FRAC_1_SQRT_2, FRAC_PI_2, PI};

/// 場面の色（凡例の見本も同じ色を使う）。
pub mod tint {
    pub const SPIRAL: u32 = 0x4d6577;
    pub const STRIP: u32 = 0xd6dfe6;
    pub const STRIP_EDGE: u32 = 0x6f8797;
    pub const DEFECT: u32 = 0xd62c1a;
    pub const ARROW: u32 = 0xc0392b;
    pub const FLOW: u32 = 0x2f7d78;
    /// 丈のオフ・両エッジのオフ（面と縁）
    pub const LONG: (u32, u32) = (0xf07f00, 0x9a4d00);
    pub const EDGE: (u32, u32) = (0x1f5fd1, 0x0d3580);
    pub const GLASS_LAYER: u32 = 0x9fb6c8;
    pub const GLASS_OUTER: u32 = 0xa9bfd0;
    pub const GLASS_FACE: u32 = 0xb9cad6;
    pub const CORE: u32 = 0x5d7688;
    pub const RIM_OUTER: u32 = 0xf4f8fb;
    pub const RIM_INNER: u32 = 0x9fb3c2;
    pub const GRID: (u32, u32) = (0xd5dee5, 0xe6ecf0);
}

/// オフの見え方（板の色に混ぜる割合・透け方・点線の濃さ）。その工程のオフと、前工程までのオフ。
pub const NOW: (f32, f32, f32) = (0.6, 0.62, 0.9);
pub const PAST: (f32, f32, f32) = (0.35, 0.28, 0.45);

/// 2 つの色を混ぜる（k: b の割合）。
pub fn mix(a: u32, b: u32, k: f32) -> u32 {
    let one = |s: u32| {
        let (x, y) = ((a >> s & 255) as f32, (b >> s & 255) as f32);
        ((x + (y - x) * k).round() as u32) << s
    };
    one(16) | one(8) | one(0)
}

// 見かけの大きさ
const COIL_R: f32 = 1.1;
const DEPTH: f32 = 1.2;
const WIDTH_MIN: f32 = 0.16;
const STRIP: (f32, f32) = (2.4, 12.);
const THICK: (f32, f32) = (0.018, 0.2);
const ROW_GAP: f32 = 0.55;
const GAP: f32 = 1.6;
const TURNS: usize = 16;
const MIN_MARK: f32 = 0.12;
const MIN_EDGE: f32 = 0.06;
/// 発生設備での 2 本線の間隔
const PAIR: f32 = 0.4;
/// ピッチ: 板のいちばん短い長さ・工程のすき間・発見ピッチの見かけ・描く跡の数
const PITCH: (f32, f32, f32, usize) = (2.5, 1.4, 0.55, 20);

/// 全工程で共通の縮尺。
struct Scale {
    len: f64,
    thick: f64,
    width: f64,
    /// 半径 1 mm の見かけ
    r: f32,
}

impl Scale {
    fn of(flow: &[Proc]) -> Scale {
        let max = |f: &dyn Fn(&Proc) -> f64, low: f64| flow.iter().map(f).fold(low, f64::max);
        let before = |p: &Proc| flow.iter().find(|x| x.no == p.no - 1).map_or(0., |x| x.width);
        Scale {
            len: max(&|p| p.len, 1.),
            thick: max(&|p| p.thick, 0.001),
            width: max(&|p| p.full_width().max(before(p)), 1.),
            r: COIL_R / max(&|p| p.outer() / 2., 1.) as f32,
        }
    }
    fn len(&self, p: &Proc) -> f32 {
        (STRIP.1 * (p.len.max(1.) / self.len).sqrt() as f32).max(STRIP.0)
    }
    fn thick(&self, p: &Proc) -> f32 {
        (THICK.1 * (p.thick.max(0.001) / self.thick).powf(0.6) as f32).max(THICK.0)
    }
    fn width(&self, mm: f64) -> f32 {
        (DEPTH * (mm.max(0.1) / self.width).sqrt() as f32).max(WIDTH_MIN)
    }
}

/// 場面を組む。
pub fn build(s: &Story) -> Scene {
    let k = Scale::of(&s.stations);
    let mut o = Scene::default();
    let end = if s.origin.is_some() { transfer(&mut o, s, &k) } else { pitch(&mut o, s, &k) };
    // 床の格子
    let n = ((end + 4.) / 2.).ceil() as i32;
    let (cx, cz) = (end / 2. - 1., o.back / 2.);
    for i in -n..=n {
        let c = if i == 0 { tint::GRID.0 } else { tint::GRID.1 };
        let (i, n) = (i as f32, n as f32);
        o.wire(vec![v3(cx - n, -0.002, cz + i), v3(cx + n, -0.002, cz + i)], c, 1., None);
        o.wire(vec![v3(cx + i, -0.002, cz - n), v3(cx + i, -0.002, cz + n)], c, 1., None);
    }
    o
}

/// 展開した板（まん中 cx、上下のまん中 y）。
fn strip(o: &mut Scene, (len, th, w): (f32, f32, f32), cx: f32, alpha: f32) {
    let (size, c) = (v3(len, th, w), v3(cx, th / 2., 0.));
    o.cube(size, c, Skin::solid(tint::STRIP, alpha));
    o.frame(size, c, tint::STRIP_EDGE, 1., None);
}

/// 落としたオフ（板と同じ厚さの、透ける面と点線の輪郭）。
fn off(o: &mut Scene, size: V3, c: V3, (color, edge): (u32, u32), look: (f32, f32, f32)) {
    o.cube(size, c, Skin::solid(mix(tint::STRIP, color, look.0), look.1));
    o.frame(size, c, edge, look.2, Some((0.05, 0.035)));
}

/// 板を横切る汚れの線。
fn scar(o: &mut Scene, x: f32, y: f32, w: f32) {
    o.cube(v3(0.03, 0.02, w), v3(x, y, 0.), Skin::solid(tint::DEFECT, 1.));
}

/// 2 本線の間隔を示す寸法線。
fn measure(o: &mut Scene, (a, b): (f32, f32), y: f32, color: u32) {
    if b <= a {
        return;
    }
    o.wire(vec![v3(a, y, 0.), v3(b, y, 0.)], color, 1., None);
    let tip = ((b - a) / 3.).min(0.08);
    for (x, s) in [(a, 1.), (b, -1.)] {
        o.wire(vec![v3(x, 0.03, 0.), v3(x, y + 0.06, 0.)], color, 0.8, None);
        o.cone(v3(x + s * tip, y, 0.), v3(-s, 0., 0.), (0.025, tip), Skin::solid(color, 1.), None);
    }
}

/// 汚れの点（芯とにじみ。透けるコイルの中でも目に入る）。
fn glow(o: &mut Scene, c: V3, r: f32) {
    o.ball(c, r, Skin::glow(tint::DEFECT, 0.5), 0);
    o.ball(c, r * 2.3, Skin::flat(tint::DEFECT, 0.22), 5);
}

// ---- 転写 ----

/// 置いたコイル（次の工程へつなぐ）。
struct Coil {
    c: V3,
    r: f32,
    wind: Option<Wind>,
    /// テールの先・コイルのいちばん上
    tip: V3,
    top: f32,
}

/// 板の置き場（頭側から: 前工程までのオフ → 前オフ → 板 → 後オフ → 前工程までのオフ）。
struct Lay {
    /// 板の頭・長さ・幅・厚さ・1 m の見かけ
    x: f32,
    len: f32,
    w: f32,
    th: f32,
    m: f32,
    half: f32,
    /// いちばん外の端（頭側・尾側・手前）
    head: f32,
    tail: f32,
    near: f32,
    front: f32,
    back: f32,
    edge: f64,
    pasts: Pasts,
}

fn transfer(o: &mut Scene, s: &Story, k: &Scale) -> f32 {
    o.back = -(DEPTH + ROW_GAP);
    let Some(origin) = &s.origin else { return 0. };
    let mut x = 0.;
    let mut placed: Vec<(&Proc, Coil, Option<V3>)> = vec![];
    for p in &s.stations {
        let step = origin.steps.iter().find(|t| t.no == p.no);
        let first = p.no == origin.no;
        let l = lay(o, s, k, (p, step), x);
        let pair = marks(o, p, step, &l, first);
        let coil = coil(o, k, (p, step, first), &l);
        tags(o, (p, step.is_some(), first), &l, &coil);
        o.stops.push(Stop { no: p.no, x0: x, x1: l.tail });
        x = l.tail + GAP;
        placed.push((p, coil, pair));
    }
    for w in placed.windows(2) {
        link(o, &w[0], &w[1]);
    }
    x
}

fn lay(o: &mut Scene, s: &Story, k: &Scale, (p, step): (&Proc, Option<&Step>), x0: f32) -> Lay {
    let pasts = pasts(p, &s.all);
    let len = k.len(p);
    let m = len / p.len.max(1.) as f32;
    let long = |v: f64| if v > 0. { (v as f32 * m).max(MIN_MARK) } else { 0. };
    let past_len = |of: f64| (of as f32 * len).max(MIN_MARK);
    let (front, back) = (long(p.off_front), long(p.off_back));
    let x = x0 + pasts.head.iter().map(|g| past_len(g.of)).sum::<f32>() + front;
    let (w, th) = (k.width(p.width), k.thick(p));
    let (cx, y) = (x + len / 2., th / 2.);
    strip(o, (len, th, w), cx, if step.is_none() { 0.5 } else { 1. });
    let full = if p.slit > 1. { k.width(p.full_width()) } else { w };
    if p.slit > 1. {
        o.cube(v3(len, th * 0.5, full), v3(cx, y - th * 0.3, 0.), Skin::solid(tint::STRIP, 0.35));
    }
    let half = full.max(w) / 2.;
    // この工程のオフ
    if front > 0. {
        off(o, v3(front, th, half * 2.), v3(x - front / 2., y, 0.), tint::LONG, NOW);
    }
    if back > 0. {
        off(o, v3(back, th, half * 2.), v3(x + len + back / 2., y, 0.), tint::LONG, NOW);
    }
    let edge = step.map_or_else(|| edge_of(p, &s.all), |t| t.edge);
    let mut near = half;
    let sides = |o: &mut Scene, near: &mut f32, e: f32, (a, b): (f32, f32), look| {
        for z in [-1., 1.] {
            off(o, v3(b - a, th, e), v3((a + b) / 2., y, z * (*near + e / 2.)), tint::EDGE, look);
        }
        *near += e;
    };
    if edge > 0. {
        let e = ((k.width(p.full_width() + 2. * edge) - full) / 2.).max(MIN_EDGE);
        sides(o, &mut near, e, (x - front, x + len + back), NOW);
    }
    // 前工程までのオフ（さらに外へ・淡く。新しい工程ほど内側）
    let wide = |no: i64| s.proc(no).map_or(w, |q| k.width(q.full_width()));
    let (mut head, mut tail) = (x - front, x + len + back);
    for g in &pasts.head {
        let l = past_len(g.of);
        off(o, v3(l, th, wide(g.no)), v3(head - l / 2., y, 0.), tint::LONG, PAST);
        head -= l;
    }
    for g in &pasts.tail {
        let l = past_len(g.of);
        off(o, v3(l, th, wide(g.no)), v3(tail + l / 2., y, 0.), tint::LONG, PAST);
        tail += l;
    }
    for g in &pasts.edge {
        let e = ((k.width(g.of + 2. * g.size) - k.width(g.of)) / 2.).max(MIN_EDGE);
        sides(o, &mut near, e, (head, tail), PAST);
    }
    Lay { x, len, w, th, m, half, head, tail, near, front, back, edge, pasts }
}

/// 汚れ 2 か所と、その間隔。返すのは 2 か所のまん中（次の工程の間隔へ破線でつなぐ）。
fn marks(o: &mut Scene, p: &Proc, step: Option<&Step>, l: &Lay, first: bool) -> Option<V3> {
    let no = Some(p.no);
    let Some(s) = step else {
        o.tag("発生前".into(), Kind::Muted, v3(l.x + l.len / 2., 0.15, 0.), Side::Mid, no, false);
        return None;
    };
    let [a, b] = s.marks;
    let x1 = l.x + a.head.clamp(0., p.len.max(0.)) as f32 * l.m;
    let way = if b.head < a.head { -1. } else { 1. };
    let gap = (PAIR * s.ratio as f32).min(l.len * 0.45);
    let x2 = x1 + way * gap;
    // 板の外に出るなら反対側へ（見かけだけ）
    let x2 = if (l.x..=l.x + l.len).contains(&x2) { x2 } else { x1 - way * gap };
    for x in [x1, x2] {
        scar(o, x, l.th / 2. + l.th * 0.9, l.half * 2. + 0.12);
    }
    let (mid, y) = ((x1 + x2) / 2., 0.2);
    measure(o, (x1.min(x2), x1.max(x2)), y, if first { tint::ARROW } else { tint::DEFECT });
    let gap = upto(s.gap, 3);
    let text = match () {
        _ if first => format!("発生: 1 周 {gap} m"),
        _ if p.found => format!("ラップ長さ（予測）{gap} m"),
        _ => format!("間隔 {gap} m（×{}）", upto(s.ratio, 2)),
    };
    o.tag(text, Kind::Red, v3(mid, y + 0.28, 0.), Side::Mid, no, false);
    let text = format!("A 側＝{}・頭から {} m", s.a_end, upto(a.head, 1));
    o.tag(text, Kind::Key, v3(x1, 0.02, l.half + 0.55), Side::Mid, no, true);
    Some(v3(mid, y, 0.))
}

/// 奥のコイル（軸が手前を向く）。頭が内側。汚れは肉厚の位置に置く。
fn coil(o: &mut Scene, k: &Scale, (p, step, first): (&Proc, Option<&Step>, bool), l: &Lay) -> Coil {
    let no = Some(p.no);
    let r0 = p.bore as f32 / 2. * k.r;
    let r = (p.outer() as f32 / 2. * k.r).max(r0 + 0.04);
    let c = v3(l.x + l.len / 2., r, o.back);
    let wind = wind(p);
    let (face, tip, top) = roll(o, &Body { c, r0, r, d: l.w, dim: if step.is_none() { 0.55 } else { 1. }, th: l.th }, wind);
    if let Some(s) = step {
        let at = |mm: f64| (r0 + mm.max(0.) as f32 * k.r).min(r);
        let r1 = at(s.marks[0].wall);
        glow(o, c + v3(0., r1, 0.), if first { 0.06 } else { 0.05 });
        let wall = upto(s.marks[0].wall, 1);
        if first {
            // 汚れのある巻きと、1 周して 1 つ外の巻きへ写る矢印・写った先
            let r2 = at(s.marks[1].wall).max(r1 + 0.05);
            o.wire(arc(c, r1, 0., 2. * PI, 96), tint::DEFECT, 0.35, None);
            glow(o, c + v3(0., r2, 0.), 0.045);
            o.arrow(&arc(c, (r1 + r2) / 2., FRAC_PI_2 - 0.1, -(2. * PI - 0.3), 80), tint::ARROW, 0.018, None);
            let text = format!("肉厚 {wall} mm で混入 → 1 周 {} m で写る", upto(s.gap, 3));
            o.tag(text, Kind::Red, v3(c.x - r - 1.25, c.y + r * 0.35, face), Side::Left, no, false);
        } else {
            // 以降の設備は圧延・巻き替えで「1 周」の関係が崩れる。汚れのある肉厚の位置だけ
            let text = format!("汚れの肉厚 {wall} mm");
            o.tag(text, Kind::Muted, v3(c.x - r - 0.8, c.y + r * 0.35, face), Side::Left, no, true);
        }
    }
    let way = [v3(c.x + r * 0.6, 0.04, face), v3(c.x + r * 0.9, 0.12, (face - l.half) / 2.), v3(c.x + r * 1.1, 0.05, -l.half - 0.05)];
    o.arrow(&way, tint::SPIRAL, 0.01, no);
    o.tag("展開".into(), Kind::Muted, v3(c.x + r * 1.25, 0.1, (face - l.half) / 2.), Side::Mid, no, true);
    Coil { c, r, wind, tip, top }
}

fn tags(o: &mut Scene, (p, after, first): (&Proc, bool, bool), l: &Lay, c: &Coil) {
    let no = Some(p.no);
    let (role, kind) = match () {
        _ if first => ("（仮の発生）", Kind::Origin),
        _ if p.found => ("（発見）", Kind::Found),
        _ if !after => ("", Kind::Before),
        _ => ("", Kind::Title),
    };
    o.tag(format!("{} {}{role}", p.no, p.name), kind, v3(c.c.x, c.top + 0.28, c.c.z), Side::Mid, no, false);
    // 内径と外径は、テールと反対の横（下流）へ伸ばす
    let side = c.wind.map_or(1., |w| w.side);
    let text = format!("内径 {}／外径 {} mm・内側が頭", upto(p.bore, 0), upto(p.outer(), 0));
    let way = if side > 0. { Side::Left } else { Side::Right };
    o.tag(text, Kind::Key, v3(c.c.x - side * (c.r + 1.3), c.c.y - c.r * 0.55, c.c.z), way, no, true);
    let mut only = |text: String, kind: Kind, at: V3| o.tag(text, kind, at, Side::Mid, no, true);
    if let Some(w) = c.wind {
        let (from, to) = (if w.top { "上" } else { "下" }, if w.tip > 0. { "上" } else { "下" });
        let text = format!("テール: {from}巻き・{from}から{}（上流）へ・先は{to}向き", if w.side > 0. { "右" } else { "左" });
        only(text, Kind::Muted, v3(c.tip.x + w.side * 1.1, c.c.y - c.r - 0.1, c.c.z));
    } else {
        only("巻取方向の登録なし（テールは描きません）".into(), Kind::Muted, v3(c.c.x, 0.05, c.c.z - l.w / 2. - 0.3));
    }
    let (near, x1) = (l.near + 0.3, l.x + l.len);
    only("頭".into(), Kind::Muted, v3(l.x, 0., near));
    only("尾".into(), Kind::Muted, v3(x1, 0., near));
    let wide = upto(p.width, if p.width < 100. { 2 } else { 1 });
    let slit = if p.slit > 1. { format!(" × {} 条", p.slit) } else { String::new() };
    let text = format!("全長 {} m ・ 板厚 {} mm ・ 幅 {wide} mm{slit}", upto(p.len, 0), upto(p.thick, 3));
    only(text, Kind::Plain, v3(l.x + l.len * 0.33, 0., near + 0.3));
    if l.edge > 0. {
        only(format!("両エッジのオフ 各 {} mm", upto(l.edge, 1)), Kind::Edge, v3(l.x + l.len * 0.78, 0., near + 0.3));
    }
    if p.off_front > 0. {
        only(format!("前オフ {} m", upto(p.off_front, 1)), Kind::Off, v3(l.x - l.front / 2., 0.35, 0.));
    }
    if p.off_back > 0. {
        let auto = if p.off_auto { "（エンドバック・自動）" } else { "" };
        only(format!("後オフ {} m{auto}", upto(p.off_back, 1)), Kind::Off, v3(x1 + l.back / 2., 0.35, 0.));
    }
    if !l.pasts.head.is_empty() {
        only(past_text("頭側", &l.pasts.head), Kind::PastOff, v3((l.head + l.x - l.front) / 2., 0.8, 0.));
    }
    if !l.pasts.tail.is_empty() {
        only(past_text("尾側", &l.pasts.tail), Kind::PastOff, v3((x1 + l.back + l.tail) / 2., 0.8, 0.));
    }
    if !l.pasts.edge.is_empty() {
        only(past_text("両エッジ", &l.pasts.edge), Kind::PastEdge, v3(l.x + l.len * 0.78, 0., near + 0.6));
    }
    if let Some(w) = c.wind {
        let at = v3(c.tip.x + w.side * 0.14, c.tip.y + w.tip * 0.12, c.c.z + l.w / 2.);
        o.tag("尾".into(), Kind::Muted, at, Side::Mid, no, false);
    }
}

/// 工程から次の工程へ（巻き替えの矢印・間隔の広がりの破線）。
fn link(o: &mut Scene, (p, a, from): &(&Proc, Coil, Option<V3>), (q, b, to): &(&Proc, Coil, Option<V3>)) {
    // 中心の高さのテールを避け、斜め上から出入りする
    let (ra, rb) = ((a.r + 0.12) * FRAC_1_SQRT_2, (b.r + 0.12) * FRAC_1_SQRT_2);
    let (x, y) = (v3(a.c.x + ra, a.c.y + ra, a.c.z), v3(b.c.x - rb, b.c.y + rb, b.c.z));
    let mut mid = x.to(y, 0.5);
    mid.y = x.y.max(y.y) + 0.3;
    o.arrow(&[x, mid, y], tint::FLOW, 0.02, None);
    let ratio = if q.thick != 0. { p.thick / q.thick } else { 1. };
    let word = if q.annealing() { "巻き替えなし" } else { "巻き替え: 頭⇄尾" };
    let text = format!("{word}・板厚 {}→{} mm・丈 ×{}", upto(p.thick, 3), upto(q.thick, 3), upto(ratio, 2));
    o.tag(text, Kind::Flow, mid + v3(0., 0.25, 0.), Side::Mid, None, false);
    if let (Some(a), Some(b)) = (from, to) {
        let mut c = a.to(*b, 0.5);
        c.y = 0.9;
        let way = (0..=60).map(|i| i as f32 / 60.).map(|k| a.to(c, k).to(c.to(*b, k), k)).collect();
        o.wire(way, tint::DEFECT, 0.7, Some((0.1, 0.08)));
    }
}

/// コイルの胴（c: まん中、r0・r: 内と外の半径、d: 奥行き、dim: 淡さ、th: 板の見かけの厚さ）。
struct Body {
    c: V3,
    r0: f32,
    r: f32,
    d: f32,
    dim: f32,
    th: f32,
}

// テール（巻き終わり）: 浮く角・浮き・舌の出・角の丸み
const LIFT: f32 = 80. * PI / 180.;
const TONGUE: f32 = 14. * PI / 180.;

/// 透ける巻きを何層か重ね、中の汚れが見えるコイル。返すのは手前の面・テールの先・いちばん上。
fn roll(o: &mut Scene, b: &Body, wind: Option<Wind>) -> (f32, V3, f32) {
    let glass = |alpha: f32, color: u32| Skin::glass(color, alpha * b.dim);
    let t = b.th.max(0.03).min((b.r - b.r0) / 5.);
    // 巻く向きが分かれば、外周の最後の 1 巻きはテールとして描く
    let body = if wind.is_some() { b.r - 2. * t } else { b.r };
    for i in 1..6 {
        o.shell(b.c, b.r0 + (body - b.r0) * i as f32 / 6., b.d, glass(0.06 + 0.02 * i as f32, tint::GLASS_LAYER), 1);
    }
    o.shell(b.c, b.r0, b.d, glass(0.4, tint::CORE), 2);
    let ends = [b.d / 2., -b.d / 2.];
    for z in ends {
        o.wire(arc(b.c + v3(0., 0., z), b.r0, 0., 2. * PI, 96), tint::RIM_INNER, 0.8 * b.dim, None);
    }
    let (tip, top) = match wind {
        Some(w) => tail(o, b, w, t),
        None => {
            o.shell(b.c, b.r, b.d, glass(0.32, tint::GLASS_OUTER), 2);
            for (z, alpha) in ends.into_iter().zip([0.12, 0.08]) {
                o.ring(b.c + v3(0., 0., z), (b.r0, b.r), glass(alpha, tint::GLASS_FACE), 3);
                o.wire(arc(b.c + v3(0., 0., z), b.r, 0., 2. * PI, 120), tint::RIM_OUTER, 0.95 * b.dim, None);
            }
            (b.c, b.c.y + b.r)
        }
    };
    // 巻いた板の渦（手前の面。頭〈内〉→ 尾〈外〉、巻き数は圧縮）
    let face = b.c.z + b.d / 2. + 0.004;
    let (end, dir) = wind.map_or((0., 1.), |w| (w.end, w.dir));
    let n = TURNS * 48;
    let spiral = (0..=n).map(|i| {
        let (a, r) = (end + dir * (i as f32 - n as f32) / 48. * 2. * PI, b.r0 + (body - b.r0) * i as f32 / n as f32);
        v3(b.c.x + a.cos() * r, b.c.y + a.sin() * r, face)
    });
    let spiral = spiral.collect();
    o.wire(spiral, tint::SPIRAL, 0.55 * b.dim, None);
    if let Some(w) = wind {
        // 回る向き（テールと重ならない下流の横に）
        let way = arc(v3(b.c.x, b.c.y, face), b.r + 0.1, w.down + w.dir * 0.45, -w.dir * 0.9, 24);
        o.arrow(&way, tint::FLOW, 0.012, None);
    }
    let (w, d) = (b.r * 1.5, b.d + 0.18);
    o.grid((1, 1), Skin::flat(0x1b2733, 0.1 * b.dim), 0, None, |u, v| v3(b.c.x + (u - 0.5) * w, 0.001, b.c.z + (v - 0.5) * d));
    (face, tip, top)
}

/// 外周の最後の 1 巻き。厚みのある板が最後端の手前で浮き、幅の中央が先に出た舌の形で終わる。
fn tail(o: &mut Scene, b: &Body, w: Wind, t: f32) -> (V3, f32) {
    let all = 2. * PI;
    let rise = (b.r * 0.16).min(0.2);
    let under = |a: f32| b.r - 2. * t + t * a / all;
    let lift = |a: f32| rise * ((a - (all - LIFT)) / LIFT).max(0.).powi(2);
    let (inside, outside) = (|a: f32| under(a) + lift(a), |a: f32| under(a) + lift(a) + t);
    // s: 厚みの中の位置（0 が内の面・1 が外の面）。床より下へは行かせない
    let at = |r: f32, a: f32, x: f32, s: f32| {
        let g = w.end + w.dir * (a - all);
        v3(b.c.x + g.cos() * r, (b.c.y + g.sin() * r).max(0.002 + (1. - s) * t), b.c.z + x)
    };
    let (rref, rc) = (b.r + rise, b.d * 0.14);
    // 幅の向きは、両エッジほど細かく刻む
    let across = |v: f32| 0.5 - 0.5 * (PI * v).cos();
    let wide = |v: f32| (across(v) - 0.5) * b.d;
    let end = |v: f32| {
        let q = across(v);
        let d = q.min(1. - q) * b.d;
        let a = all - TONGUE * (2. * q - 1.).powi(2);
        a - if d < rc { (rc - (rc * rc - (rc - d).powi(2)).max(0.).sqrt()) / rref } else { 0. }
    };
    let glass = |alpha: f32, color: u32| Skin::glass(color, alpha * b.dim);
    let from = all - LIFT;
    o.grid((144, 24), glass(0.32, tint::GLASS_OUTER), 2, None, |u, v| {
        let a = u * end(v);
        at(outside(a), a, wide(v), 1.)
    });
    // 浮いた所の裏と、その下に見える 1 つ内の巻き
    o.grid((32, 24), glass(0.12, tint::GLASS_FACE), 2, None, |u, v| {
        let a = from + u * (end(v) - from).max(0.);
        at(inside(a), a, wide(v), 0.)
    });
    o.grid((32, 1), glass(0.26, tint::GLASS_OUTER), 2, None, |u, v| {
        let a = from + u * LIFT;
        at(under(a), a, (v - 0.5) * b.d, 1.)
    });
    // 最後端の切り口（厚みの向きに丸める）
    o.grid((10, 24), glass(0.2, tint::GLASS_LAYER), 3, None, |u, v| {
        let (a, g) = (end(v), u * PI);
        let (lo, hi) = ((v - 1e-3).max(0.), (v + 1e-3).min(1.));
        let (ds, dx) = ((end(hi) - end(lo)) * rref, wide(hi) - wide(lo));
        let round = dx.abs() / ds.hypot(dx).max(1e-9);
        let mid = inside(a) + t / 2.;
        at(mid - t / 2. * g.cos(), a + t / 2. * g.sin() * round / mid, wide(v), (1. - g.cos()) / 2.)
    });
    // 両側の端面（胴と、最後の巻きの帯）と、外の縁の線
    let edge = end(0.);
    for (x, alpha) in [(b.d / 2., (0.12, 0.2)), (-b.d / 2., (0.08, 0.14))] {
        o.grid((144, 1), glass(alpha.0, tint::GLASS_FACE), 3, None, |u, v| {
            let a = u * all;
            at(b.r0 + v * (under(a) - b.r0), a, x, 1.)
        });
        o.grid((144, 1), glass(alpha.1, tint::GLASS_LAYER), 3, None, |u, v| {
            let a = u * edge;
            at(inside(a) + v * t, a, x, v)
        });
        let rim = (0..=144).map(|i| i as f32 / 144. * edge).map(|a| at(outside(a), a, x, 1.)).collect();
        o.wire(rim, tint::RIM_OUTER, 0.95 * b.dim, None);
    }
    let lip = (0..=48).map(|i| i as f32 / 48.).map(|v| at(outside(end(v)), end(v), wide(v), 1.)).collect();
    o.wire(lip, tint::RIM_OUTER, 0.95 * b.dim, None);
    let top = (0..=24).map(|i| from + LIFT * i as f32 / 24.).map(|a| at(outside(a), a, 0., 1.).y).fold(b.c.y + b.r, f32::max);
    (at(outside(all), all, 0., 1.), top)
}

// ---- ピッチ ----

/// 板だけで描く（コイルは描かない）。板を真ん中で分け、左半分が入側・右半分が出側。
fn pitch(o: &mut Scene, s: &Story, k: &Scale) -> f32 {
    o.flat = true;
    let base = if s.pitch > 0. { s.pitch } else { 1. };
    let mut x = 0.;
    for p in &s.stations {
        let no = Some(p.no);
        let (len, w, th) = (k.len(p).max(PITCH.0), k.width(p.width), k.thick(p));
        let cx = x + len / 2.;
        if p.rolled() {
            strip(o, (len / 2., th, w), x + len / 4., if p.pitch_in > 0. { 1. } else { 0.5 });
            strip(o, (len / 2., th, w), cx + len / 4., 1.);
            o.cube(v3(0.014, th * 2.4, w + 0.14), v3(cx, th / 2., 0.), Skin::solid(tint::FLOW, 0.9));
            for (inside, a, b) in [(true, x, cx), (false, cx, x + len)] {
                half(o, p, inside, (a, b), (th, w), base);
            }
        } else {
            strip(o, (len, th, w), cx, 0.5);
            o.tag("焼鈍（対象外）".into(), Kind::Muted, v3(cx, 0.15, 0.), Side::Mid, no, false);
        }
        let (word, kind) = if p.found { ("（発見）", Kind::Found) } else { ("", Kind::Title) };
        o.tag(format!("{} {}{word}", p.no, p.name), kind, v3(cx, 0.75, 0.), Side::Mid, no, false);
        let wide = upto(p.width, if p.width < 100. { 2 } else { 1 });
        let text = format!("全長 {} m・板厚 {} mm・幅 {wide} mm", upto(p.len, 0), upto(p.thick, 3));
        o.tag(text, Kind::Muted, v3(cx, 0.02, -w / 2. - 0.45), Side::Mid, no, false);
        o.stops.push(Stop { no: p.no, x0: x, x1: x + len });
        x += len + PITCH.1;
    }
    for (i, q) in s.stations.iter().enumerate().skip(1) {
        let (p, a, b) = (&s.stations[i - 1], o.stops[i - 1].x1 + 0.1, o.stops[i].x0 - 0.1);
        let mid = v3((a + b) / 2., 0.45, 0.);
        o.arrow(&[v3(a, 0.1, 0.), mid, v3(b, 0.1, 0.)], tint::FLOW, 0.018, None);
        let ratio = if q.thick != 0. { p.thick / q.thick } else { 1. };
        let text = format!("板厚 {}→{}・ピッチ ×{}", upto(p.thick, 3), upto(q.thick, 3), upto(ratio, 2));
        o.tag(text, Kind::Flow, mid + v3(0., 0.22, 0.), Side::Mid, None, false);
    }
    x
}

/// 板の半分に、そのピッチの間隔でロールの跡を描き、寸法・径・候補ロールを添える。
fn half(o: &mut Scene, p: &Proc, inside: bool, (x0, x1): (f32, f32), (th, w): (f32, f32), base: f64) {
    let no = Some(p.no);
    let (pitch, across, name) = if inside { (p.pitch_in, p.across_in, "入側") } else { (p.pitch_out, p.across_out, "出側") };
    let mid = (x0 + x1) / 2.;
    o.tag(name.into(), Kind::Way, v3(mid, th + 0.05, -w / 2. - 0.12), Side::Mid, no, false);
    if pitch <= 0. {
        o.tag("前の工程のピッチなし".into(), Kind::Muted, v3(mid, 0.15, 0.), Side::Mid, no, false);
        return;
    }
    let gap = PITCH.2 * (pitch / base) as f32;
    let n = (((x1 - x0 - 0.15) / gap.max(0.02)) as usize).min(PITCH.3);
    for i in 0..=n {
        scar(o, x0 + 0.1 + i as f32 * gap, th / 2. + th * 0.9, w + 0.08);
    }
    // 寸法は半分の外側の端に置き、真ん中の工程の名から離す
    let found = p.found && !inside;
    let a = x0 + 0.1 + if inside { 0. } else { n.saturating_sub(1) as f32 * gap };
    let y = 0.22;
    measure(o, (a, a + gap), y, if found { tint::ARROW } else { tint::DEFECT });
    let word = if found { "発見ピッチ".into() } else { format!("{name}ピッチ") };
    let text = format!("{word} {} mm（×{}）", upto(pitch, 0), upto(pitch / base, 2));
    o.tag(text, Kind::Red, v3(a + gap / 2., y + 0.28, 0.), Side::Mid, no, false);
    let text = format!("{name}径 ＝ {} ÷ π ＝ {} mm", upto(pitch, 0), upto(across, 0));
    o.tag(text, Kind::Plain, v3(mid, 0.02, w / 2. + 0.35), Side::Mid, no, true);
    let rolls: Vec<_> = p.rolls.iter().filter(|r| (r.place == "入側") == inside).collect();
    let (text, kind) = if rolls.is_empty() {
        (format!("{name}の候補ロールなし"), Kind::Muted)
    } else {
        let names: Vec<_> = rolls.iter().take(4).map(|r| format!("{}（φ{}）", r.name, upto(r.across, 0))).collect();
        let more = if rolls.len() > 4 { format!(" ほか {} 本", rolls.len() - 4) } else { String::new() };
        (names.join(" ／ ") + &more, Kind::Rolls)
    };
    o.tag(text, kind, v3(mid, 0.02, w / 2. + 0.7), Side::Mid, no, true);
}

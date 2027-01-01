//! 3D の場面の部品（段 G6-3）: 点と向き・見る人（カメラ）・面と線と札の入れ物。描くのは `raster`、計算の考え方の場面は `explainscene`。
//!
//! 場面は絵にする前の形のまま持つ。見る向きだけを変えるときは、場面を組み直さずに投影からやり直す。

use std::f32::consts::PI;
use std::ops::{Add, Mul, Sub};

/// 点・向き（x: 下流へ、y: 上へ、z: 手前へ）。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

/// 点を作る。
pub const fn v3(x: f32, y: f32, z: f32) -> V3 {
    V3 { x, y, z }
}

impl Add for V3 {
    type Output = V3;
    fn add(self, o: V3) -> V3 {
        v3(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}

impl Sub for V3 {
    type Output = V3;
    fn sub(self, o: V3) -> V3 {
        v3(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}

impl Mul<f32> for V3 {
    type Output = V3;
    fn mul(self, k: f32) -> V3 {
        v3(self.x * k, self.y * k, self.z * k)
    }
}

impl V3 {
    pub fn dot(self, o: V3) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }

    pub fn cross(self, o: V3) -> V3 {
        v3(self.y * o.z - self.z * o.y, self.z * o.x - self.x * o.z, self.x * o.y - self.y * o.x)
    }

    pub fn len(self) -> f32 {
        self.dot(self).sqrt()
    }

    pub fn unit(self) -> V3 {
        self * (1. / self.len().max(1e-9))
    }

    /// self から o へ k（0〜1）だけ進んだ所。
    pub fn to(self, o: V3, k: f32) -> V3 {
        self + (o - self) * k
    }
}

// ---- 見る人 ----

/// 縦の画角。
const FOV: f32 = 30. * PI / 180.;
/// いちばん手前（これより近い物は描かない）。
pub const NEAR: f32 = 0.1;
/// 近づける・離れる限り。
const FAR_NEAR: (f32, f32) = (2.5, 60.);
/// 見下ろす角の限り（真上から・床のすぐ上まで）。
const TILT: (f32, f32) = (0.02, PI * 0.48);

/// 見る人の居る所と、見ている所。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eye {
    pub at: V3,
    pub to: V3,
}

impl Eye {
    /// 引いて回す（dx・dy は枠の高さを 1 とした量）。見ている所は動かない。
    pub fn turn(&mut self, dx: f32, dy: f32) {
        let d = self.at - self.to;
        let (r, side) = (d.len(), d.x.atan2(d.z) - 2. * PI * dx);
        let tilt = ((d.y / r).clamp(-1., 1.).acos() - 2. * PI * dy).clamp(TILT.0, TILT.1);
        self.at = self.to + v3(tilt.sin() * side.sin(), tilt.cos(), tilt.sin() * side.cos()) * r;
    }

    /// 引いてずらす（dx・dy は枠の高さを 1 とした量。指の下の物が指に付いてくる）。
    pub fn slide(&mut self, dx: f32, dy: f32) {
        let (right, up, _) = self.axes();
        let k = 2. * (self.at - self.to).len() * (FOV / 2.).tan();
        let d = right * (-dx * k) + up * (dy * k);
        (self.at, self.to) = (self.at + d, self.to + d);
    }

    /// 近づく（k < 1）・離れる（k > 1）。
    pub fn zoom(&mut self, k: f32) {
        let d = self.at - self.to;
        let r = (d.len() * k).clamp(FAR_NEAR.0, FAR_NEAR.1);
        self.at = self.to + d.unit() * r;
    }

    /// center を、look の向きから、横の広さ width が横縦比 aspect の枠に収まる遠さで見る。
    pub fn fit(center: V3, look: V3, width: f32, aspect: f32, k: f32) -> Eye {
        let far = (width / (2. * (FOV / 2.).tan() * aspect.max(0.1)) * 1.05).max(5.5) * k;
        Eye { at: center + look.unit() * far, to: center }
    }

    /// 2 つの見方の間（e: 0〜1）。
    /// 手で決めた向きと遠さのまま、見ている工程が was から now の前へずれた分だけ付いていく。
    pub fn follow(self, was: Eye, now: Eye) -> Eye {
        let by = now.to - was.to;
        Eye { at: self.at + by, to: self.to + by }
    }

    pub fn mix(self, o: Eye, e: f32) -> Eye {
        Eye { at: self.at.to(o.at, e), to: self.to.to(o.to, e) }
    }

    /// 右・上・奥の向き。
    fn axes(&self) -> (V3, V3, V3) {
        let deep = (self.to - self.at).unit();
        let right = deep.cross(v3(0., 1., 0.)).unit();
        (right, right.cross(deep), deep)
    }

    pub fn lens(&self, w: f32, h: f32) -> Lens {
        let (right, up, deep) = self.axes();
        Lens { at: self.at, right, up, deep, k: h / 2. / (FOV / 2.).tan(), mid: (w / 2., h / 2.) }
    }
}

/// 投影（枠の大きさが決まった、見る人）。
pub struct Lens {
    pub at: V3,
    right: V3,
    up: V3,
    deep: V3,
    k: f32,
    mid: (f32, f32),
}

impl Lens {
    /// 見る人から見た位置（右・上・奥）。
    pub fn view(&self, p: V3) -> V3 {
        let d = p - self.at;
        v3(d.dot(self.right), d.dot(self.up), d.dot(self.deep))
    }

    /// 見る人から見た位置 → 枠の中の点（左上が 0）。奥は NEAR より先であること。
    pub fn flat(&self, v: V3) -> (f32, f32) {
        (self.mid.0 + v.x / v.z * self.k, self.mid.1 - v.y / v.z * self.k)
    }

    /// 場面の点 → 枠の中の点（見る人の後ろなら無い）。
    pub fn spot(&self, p: V3) -> Option<(f32, f32)> {
        let v = self.view(p);
        (v.z > NEAR).then(|| self.flat(v))
    }
}

// ---- 入れ物 ----

/// 面の見え方。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Skin {
    pub color: u32,
    pub alpha: f32,
    /// 自分で光る強さ（汚れの印・矢印が、影の中でも同じ赤に見える）
    pub glow: f32,
    /// 光の当たり方を見ない（影・にじみ）
    pub flat: bool,
    /// ガラス（つやのある縁の光）
    pub glass: bool,
}

impl Skin {
    pub fn solid(color: u32, alpha: f32) -> Self {
        Skin { color, alpha, glow: 0., flat: false, glass: false }
    }
    pub fn glow(color: u32, glow: f32) -> Self {
        Skin { glow, ..Self::solid(color, 1.) }
    }
    pub fn flat(color: u32, alpha: f32) -> Self {
        Skin { flat: true, ..Self::solid(color, alpha) }
    }
    pub fn glass(color: u32, alpha: f32) -> Self {
        Skin { glass: true, ..Self::solid(color, alpha) }
    }
}

/// 面の集まり（点と、その向き）。
pub struct Mesh {
    pub pts: Vec<(V3, V3)>,
    pub tris: Vec<[u32; 3]>,
    pub skin: Skin,
    /// 透ける物どうしの描く順（大きいほど後）。同じなら遠い物から
    pub order: u8,
    /// まん中（遠さを比べる所）
    pub mid: V3,
    /// この工程を見ているときだけ描く
    pub only: Option<i64>,
}

/// 折れ線。
pub struct Wire {
    pub pts: Vec<V3>,
    pub color: u32,
    pub alpha: f32,
    /// 点線（線・すき間の長さ）
    pub dash: Option<(f32, f32)>,
}

/// 札の伸ばす向き（置いた点から）。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Side {
    #[default]
    Mid,
    /// 左へ
    Left,
    /// 右へ
    Right,
}

/// 札の種類（色と、重なったときに残す順が決まる）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// 工程の名
    Title,
    /// 仮の発生設備・発見設備・発生前の工程の名
    Origin,
    Found,
    Before,
    /// 赤い札（汚れの間隔・肉厚・ピッチ）
    Red,
    /// 大事な注記（内径／外径・頭から何 m）
    Key,
    /// 注記
    Muted,
    /// 板の寸法
    Plain,
    /// 丈のオフ・両エッジのオフ。前工程までの物
    Off,
    Edge,
    PastOff,
    PastEdge,
    /// 板の入側・出側
    Way,
    /// 次の工程へ
    Flow,
    /// 候補ロール
    Rolls,
}

/// 場面に置く札。
pub struct Tag {
    pub text: String,
    pub kind: Kind,
    pub at: V3,
    pub side: Side,
    /// この札の工程
    pub no: Option<i64>,
    /// その工程を見ているときだけ出す
    pub only: bool,
}

impl Tag {
    /// 重なったときに残す順（小さいほど先）。now は見ている工程。
    pub fn rank(&self, now: i64) -> u8 {
        match self.kind {
            Kind::Title | Kind::Origin | Kind::Found | Kind::Before if self.no == Some(now) => 0,
            Kind::Red | Kind::Origin | Kind::Found => 1,
            Kind::Key => 2,
            Kind::Title | Kind::Before => 3,
            Kind::Off | Kind::Edge | Kind::PastOff | Kind::PastEdge | Kind::Way => 4,
            Kind::Flow => 5,
            Kind::Muted | Kind::Plain | Kind::Rolls => 6,
        }
    }
}

/// 工程の置き場（見る人が寄る先）。
#[derive(Clone, Copy, Debug)]
pub struct Stop {
    pub no: i64,
    pub x0: f32,
    pub x1: f32,
}

/// 場面。
#[derive(Default)]
pub struct Scene {
    pub meshes: Vec<Mesh>,
    pub wires: Vec<Wire>,
    pub tags: Vec<Tag>,
    pub stops: Vec<Stop>,
    /// 板だけの場面か（ピッチ）・コイルの列の奥行き
    pub flat: bool,
    pub back: f32,
}

impl Scene {
    /// その工程を見る位置。
    pub fn eye(&self, no: i64, aspect: f32) -> Option<Eye> {
        let s = self.stops.iter().find(|s| s.no == no)?;
        let center = v3((s.x0 + s.x1) / 2., if self.flat { 0.1 } else { 0.45 }, self.back / 2.);
        // 少し左斜め前から（コイルの厚みが見える）
        let look = if self.flat { v3(-0.1, 0.75, 0.66) } else { v3(-0.2, 0.5, 0.84) };
        Some(Eye::fit(center, look, (s.x1 - s.x0) * 1.15 + 1.2, aspect, if self.flat { 0.9 } else { 1.1 }))
    }

    // ---- 面 ----

    fn put(&mut self, pts: Vec<(V3, V3)>, tris: Vec<[u32; 3]>, skin: Skin, order: u8, only: Option<i64>) {
        let n = pts.len().max(1) as f32;
        let mid = pts.iter().fold(V3::default(), |a, p| a + p.0) * (1. / n);
        self.meshes.push(Mesh { pts, tris, skin, order, mid, only });
    }

    /// 箱（size: 長さ・厚さ・幅、c: まん中）。
    pub fn cube(&mut self, size: V3, c: V3, skin: Skin) {
        let h = size * 0.5;
        let (mut pts, mut tris) = (vec![], vec![]);
        for (n, a, b) in [
            (v3(1., 0., 0.), v3(0., 1., 0.), v3(0., 0., 1.)),
            (v3(0., 1., 0.), v3(0., 0., 1.), v3(1., 0., 0.)),
            (v3(0., 0., 1.), v3(1., 0., 0.), v3(0., 1., 0.)),
        ] {
            for s in [1., -1.] {
                let k = pts.len() as u32;
                for (i, j) in [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)] {
                    let p = n * s + a * i + b * j;
                    pts.push((c + v3(p.x * h.x, p.y * h.y, p.z * h.z), n * s));
                }
                tris.extend([[k, k + 1, k + 2], [k, k + 2, k + 3]]);
            }
        }
        self.put(pts, tris, skin, 0, None);
    }

    /// 格子の面（f(u, v) → 点。u・v は 0〜1）。向きは面から求める。
    pub fn grid(&mut self, (nu, nv): (usize, usize), skin: Skin, order: u8, only: Option<i64>, f: impl Fn(f32, f32) -> V3) {
        let at = |i: usize, j: usize| i * (nv + 1) + j;
        let mut pts: Vec<(V3, V3)> = Vec::with_capacity((nu + 1) * (nv + 1));
        for i in 0..=nu {
            pts.extend((0..=nv).map(|j| (f(i as f32 / nu as f32, j as f32 / nv as f32), V3::default())));
        }
        let mut tris = Vec::with_capacity(nu * nv * 2);
        for i in 0..nu {
            for j in 0..nv {
                let (a, b) = (at(i, j) as u32, at(i + 1, j) as u32);
                tris.extend([[a, b, a + 1], [b, b + 1, a + 1]]);
            }
        }
        for t in &tris {
            let [a, b, c] = t.map(|k| pts[k as usize].0);
            let n = (b - a).cross(c - a);
            t.iter().for_each(|&k| pts[k as usize].1 = pts[k as usize].1 + n);
        }
        pts.iter_mut().for_each(|p| p.1 = p.1.unit());
        self.put(pts, tris, skin, order, only);
    }

    /// 奥行きの向きの筒（c: まん中、r: 半径、d: 長さ）。
    pub fn shell(&mut self, c: V3, r: f32, d: f32, skin: Skin, order: u8) {
        self.grid((96, 1), skin, order, None, |u, v| {
            let a = u * 2. * PI;
            v3(c.x + a.cos() * r, c.y + a.sin() * r, c.z + (v - 0.5) * d)
        });
    }

    /// 手前を向いた輪の面。
    pub fn ring(&mut self, c: V3, (r0, r1): (f32, f32), skin: Skin, order: u8) {
        self.grid((96, 1), skin, order, None, |u, v| {
            let (a, r) = (u * 2. * PI, r0 + (r1 - r0) * v);
            v3(c.x + a.cos() * r, c.y + a.sin() * r, c.z)
        });
    }

    /// 玉。
    pub fn ball(&mut self, c: V3, r: f32, skin: Skin, order: u8) {
        self.grid((20, 14), skin, order, None, |u, v| {
            let (a, b) = (u * 2. * PI, v * PI);
            c + v3(b.sin() * a.cos(), b.cos(), b.sin() * a.sin()) * r
        });
    }

    /// 円すい（c: 底のまん中、d: 先の向き）。
    pub fn cone(&mut self, c: V3, d: V3, (r, h): (f32, f32), skin: Skin, only: Option<i64>) {
        let d = d.unit();
        let (a, b) = across(d);
        self.grid((16, 2), skin, 0, only, |u, v| {
            let t = u * 2. * PI;
            let out = a * t.cos() + b * t.sin();
            if v < 0.25 {
                c
            } else if v < 0.75 {
                c + out * r
            } else {
                c + d * h
            }
        });
    }

    /// 曲がる矢印（pts を通るなめらかな管と、先の円すい）。
    pub fn arrow(&mut self, pts: &[V3], color: u32, r: f32, only: Option<i64>) {
        let n = (pts.len() * 2).max(24);
        let path: Vec<V3> = (0..=n).map(|i| smooth(pts, i as f32 / n as f32)).collect();
        let skin = Skin::glow(color, 0.25);
        let dir = |i: usize| (path[(i + 1).min(n)] - path[i.saturating_sub(1)]).unit();
        self.grid((n, 8), skin, 0, only, |u, v| {
            let (i, t) = ((u * n as f32).round() as usize, v * 2. * PI);
            let (a, b) = across(dir(i));
            path[i] + (a * t.cos() + b * t.sin()) * r
        });
        let d = (path[n] - path[n - 1]).unit();
        self.cone(path[n] + d * (-r * 1.5), d, (r * 3.2, r * 9.), skin, only);
    }

    // ---- 線 ----

    pub fn wire(&mut self, pts: Vec<V3>, color: u32, alpha: f32, dash: Option<(f32, f32)>) {
        self.wires.push(Wire { pts, color, alpha, dash });
    }

    /// 箱の 12 の辺。
    pub fn frame(&mut self, size: V3, c: V3, color: u32, alpha: f32, dash: Option<(f32, f32)>) {
        let h = size * 0.5;
        let p = |x: f32, y: f32, z: f32| c + v3(x * h.x, y * h.y, z * h.z);
        for (a, b) in [(-1., -1.), (-1., 1.), (1., -1.), (1., 1.)] {
            self.wire(vec![p(-1., a, b), p(1., a, b)], color, alpha, dash);
            self.wire(vec![p(a, -1., b), p(a, 1., b)], color, alpha, dash);
            self.wire(vec![p(a, b, -1.), p(a, b, 1.)], color, alpha, dash);
        }
    }

    /// 札を置く。
    pub fn tag(&mut self, text: String, kind: Kind, at: V3, side: Side, no: Option<i64>, only: bool) {
        self.tags.push(Tag { text, kind, at, side, no, only });
    }
}

/// d に直交する 2 つの向き。
fn across(d: V3) -> (V3, V3) {
    let up = if d.y.abs() > 0.9 { v3(1., 0., 0.) } else { v3(0., 1., 0.) };
    let a = d.cross(up).unit();
    (a, d.cross(a))
}

/// 円弧の点（c: まん中、a0 から sweep だけ回る）。
pub fn arc(c: V3, r: f32, a0: f32, sweep: f32, n: usize) -> Vec<V3> {
    (0..=n)
        .map(|i| {
            let a = a0 + sweep * i as f32 / n as f32;
            v3(c.x + a.cos() * r, c.y + a.sin() * r, c.z)
        })
        .collect()
}

/// 点を全部通るなめらかな曲線の、t（0〜1）の所（Catmull-Rom。端は外へ延ばした点を足す）。
fn smooth(p: &[V3], t: f32) -> V3 {
    let last = p.len() - 1;
    let x = t.clamp(0., 1.) * last as f32;
    let i = (x.floor() as usize).min(last.saturating_sub(1));
    let k = x - i as f32;
    let (b, c) = (p[i], p[(i + 1).min(last)]);
    let a = if i > 0 { p[i - 1] } else { b * 2. - c };
    let d = if i + 2 <= last { p[i + 2] } else { c * 2. - b };
    let (m, n) = ((c - a) * 0.5, (d - b) * 0.5);
    let (k2, k3) = (k * k, k * k * k);
    b * (2. * k3 - 3. * k2 + 1.) + m * (k3 - 2. * k2 + k) + c * (3. * k2 - 2. * k3) + n * (k3 - k2)
}

/// 札の四角（左・上・幅・高さ）。
pub type Card = (f32, f32, f32, f32);

/// 大事な順（rank の小さい順。同じなら前の物）に札を置き、置いた札に重なる札と、枠 w × h からはみ出す札を出さない。
/// → 出す札の番号（置いた順）と、重なって隠した数（枠の外の札は数えない。近づけて動かせば入るので、隠したのではない）。
pub fn untangle(cards: &[(u8, Card)], (w, h): (f32, f32)) -> (Vec<usize>, usize) {
    // 札のまわりに空ける幅（角が触れるだけでも読みにくい）
    const AIR: f32 = 2.;
    let mut order: Vec<usize> = (0..cards.len()).collect();
    order.sort_by_key(|i| cards[*i].0);
    let (mut out, mut hidden): (Vec<usize>, usize) = (vec![], 0);
    for i in order {
        let (x, y, cw, ch) = cards[i].1;
        if x < 0. || y < 0. || x + cw > w || y + ch > h {
            continue;
        }
        let hit = |o: &usize| {
            let (ox, oy, ow, oh) = cards[*o].1;
            (x + cw).min(ox + ow) - x.max(ox) > -AIR && (y + ch).min(oy + oh) - y.max(oy) > -AIR
        };
        if out.iter().any(hit) {
            hidden += 1;
        } else {
            out.push(i);
        }
    }
    (out, hidden)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 見ている所は枠のまん中に映り、ずらすと指の下の物が指に付いてくる。
    #[test]
    fn looking_at_a_point_puts_it_in_the_middle() {
        let mut e = Eye { at: v3(3., 4., 9.), to: v3(1., 0.5, -1.) };
        let (w, h) = (900., 400.);
        let (x, y) = e.lens(w, h).spot(e.to).unwrap();
        assert!((x - 450.).abs() < 0.01 && (y - 200.).abs() < 0.01, "{x} {y}");
        let p = e.to;
        e.slide(40. / h, -25. / h);
        let (x, y) = e.lens(w, h).spot(p).unwrap();
        assert!((x - 490.).abs() < 0.5 && (y - 175.).abs() < 0.5, "{x} {y}");
        // 見る人の後ろの物は映らない
        assert_eq!(e.lens(w, h).spot(e.at + (e.at - e.to)), None);
    }

    /// 回しても見ている所からの遠さは変わらず、床の下へは潜らない。近づきすぎも離れすぎもしない。
    #[test]
    fn turning_keeps_the_distance_and_stays_above_the_floor() {
        let mut e = Eye { at: v3(0., 3., 8.), to: V3::default() };
        let r = e.at.len();
        e.turn(0.2, 0.);
        assert!((e.at.len() - r).abs() < 1e-3 && (e.at.y - 3.).abs() < 1e-3);
        let mut e = Eye { at: v3(0., 3., 8.), to: V3::default() };
        e.turn(0., -0.3);
        assert!(e.at.y > 0., "床の下へ潜らない: {:?}", e.at);
        e.turn(0., 0.4);
        assert!(e.at.z > 0. && e.at.y <= r + 1e-3, "真上を越えて裏へ回らない: {:?}", e.at);
        e.zoom(0.001);
        assert!((e.at.len() - 2.5).abs() < 1e-3);
        e.zoom(1000.);
        assert!((e.at.len() - 60.).abs() < 1e-2);
    }

    /// 値を直して工程の置き場がずれたら、手で回した向きと遠さのまま、同じだけ付いていく。
    #[test]
    fn a_turned_view_follows_its_station() {
        let was = Eye { at: v3(0., 3., 8.), to: v3(1., 0.5, 0.) };
        let now = Eye { at: v3(0., 4., 9.), to: v3(4., 0.5, -1.) };
        let mut mine = was;
        mine.turn(0.2, 0.05);
        let got = mine.follow(was, now);
        assert_eq!((got.to.x, got.to.y, got.to.z), (4., 0.5, -1.));
        let (a, b) = (mine.at - mine.to, got.at - got.to);
        assert!((a - b).len() < 1e-5, "{a:?} {b:?}");
    }

    /// なめらかな曲線は、与えた点を必ず通る（矢印の先がずれない）。
    #[test]
    fn a_smooth_path_goes_through_its_points() {
        let p = [v3(0., 0., 0.), v3(1., 2., 0.), v3(3., 1., 1.)];
        for (t, q) in [(0., p[0]), (0.5, p[1]), (1., p[2])] {
            assert!((smooth(&p, t) - q).len() < 1e-5, "{t}");
        }
    }

    /// 大事な札から置き、重なる札だけを数えて隠す。角が触れる近さも重なり。枠の外の札は数えない。
    #[test]
    fn important_cards_win_and_only_overlaps_count() {
        let all = [
            (3, (0., 0., 40., 10.)),
            (0, (30., 5., 40., 10.)),
            (1, (30., 16., 40., 10.)),
            (2, (30., 17., 40., 10.)),
            (0, (90., 0., 20., 10.)),
        ];
        assert_eq!(untangle(&all, (100., 50.)), (vec![1, 3], 2));
        assert_eq!(untangle(&all, (120., 50.)), (vec![1, 4, 3], 2));
    }
}

//! 3D の場面を 1 枚の絵に描く（段 G6-3）。GPU の機能に頼らないので、どの PC でも同じ絵になる。
//!
//! 透けない物を先に遠さを比べながら描き、透ける物は遠い物から重ねる。絵は横の帯に分けて、手の空いた CPU で並べて描く。

use super::solid::{v3, Lens, Mesh, Scene, Skin, NEAR, V3};
use std::f32::consts::PI;

/// 地の色（上・下。.explain-stage の地のぼかし）。
pub const SKY: (u32, u32) = (0xf7fafc, 0xeef3f6);
/// 線の太さ（画面の点）。
const PEN: f32 = 1.15;

/// 描いた絵（BGRA。1 点 4 バイト）。
pub struct Picture {
    pub w: u32,
    pub h: u32,
    pub data: Vec<u8>,
}

/// 枠に映した角（x・y は点、near は近さ〈1 ÷ 奥行き〉、c は色 0〜255）。
#[derive(Clone, Copy, Default)]
struct Dot {
    x: f32,
    y: f32,
    near: f32,
    c: [f32; 3],
}

/// 枠に映した三角。
struct Tri {
    p: [Dot; 3],
    alpha: f32,
}

/// 場面を w × h の点の絵にする。fine は 1 点を何等分して描くか（2 なら縁がなめらか）。now は見ている工程。pen は線の太さの倍率。
pub fn draw(s: &Scene, lens: &dyn Fn(f32, f32) -> Lens, (w, h): (u32, u32), fine: u32, pen: f32, now: i64) -> Picture {
    let (bw, bh) = ((w * fine) as usize, (h * fine) as usize);
    if bw == 0 || bh == 0 {
        return Picture { w, h, data: vec![] };
    }
    let lens = lens(bw as f32, bh as f32);
    let tris = project(s, &lens, (bw as f32, bh as f32), PEN * pen * fine as f32, now);
    let lanes = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, 8);
    // 帯の高さは fine の倍数（縮めるときに帯をまたがない）
    let high = (h as usize).div_ceil(lanes) * fine as usize;
    let mut data = vec![0u8; (w * h * 4) as usize];
    std::thread::scope(|t| {
        for (i, out) in data.chunks_mut(high / fine as usize * w as usize * 4).enumerate() {
            let (tris, top) = (&tris, i * high);
            t.spawn(move || {
                let rows = out.len() / 4 / w as usize * fine as usize;
                let mut b = Band::new(bw, top, rows, bh);
                tris.iter().for_each(|x| b.fill(x));
                b.shrink(out, fine as usize);
            });
        }
    });
    Picture { w, h, data }
}

// ---- 光 ----

fn rgb(c: u32) -> [f32; 3] {
    [(c >> 16) as u8, (c >> 8) as u8, c as u8].map(|v| v as f32 / 255.)
}

fn to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn to_screen(c: f32) -> f32 {
    let c = c.clamp(0., 1.);
    (if c <= 0.0031308 { c * 12.92 } else { 1.055 * c.powf(1. / 2.4) - 0.055 }) * 255.
}

/// 光（空と床の明るさ・前からの日・後ろからの縁の光）と、面の下ごしらえした色。
struct Paint {
    base: [f32; 3],
    skin: Skin,
    lamps: [(V3, [f32; 3]); 2],
    sky: [f32; 3],
    floor: [f32; 3],
}

impl Paint {
    fn new(skin: Skin) -> Self {
        let lin = |c: u32, k: f32| rgb(c).map(|v| to_linear(v) * k);
        Paint {
            base: lin(skin.color, 1.),
            skin,
            lamps: [(v3(-4., 9., 7.).unit(), lin(0xffffff, 1.3)), (v3(3., 4., -8.).unit(), lin(0xdfeefa, 0.9))],
            sky: lin(0xffffff, 1.7),
            floor: lin(0xb8c6d0, 1.7),
        }
    }

    /// 点 p（向き n）が、eye から見える色（0〜255）。裏から見るときは向きを返す。
    fn at(&self, p: V3, n: V3, eye: V3) -> [f32; 3] {
        if self.skin.flat {
            return rgb(self.skin.color).map(|v| v * 255.);
        }
        let look = (eye - p).unit();
        let n = if n.dot(look) < 0. { n * -1. } else { n };
        let up = 0.5 * n.y + 0.5;
        // 金属ぶんだけ、にぶい反射を減らす
        let (dull, rough) = if self.skin.glass { (0.85, 0.3) } else { (0.8, 0.55) };
        let mut out = [0f32; 3];
        for (k, o) in out.iter_mut().enumerate() {
            let around = self.floor[k] + (self.sky[k] - self.floor[k]) * up;
            *o = self.base[k] * dull / PI * around + self.base[k] * self.skin.glow;
        }
        for (dir, lamp) in &self.lamps {
            let hit = n.dot(*dir).max(0.);
            if hit <= 0. {
                continue;
            }
            let half = (*dir + look).unit();
            let a2 = (rough * rough) * (rough * rough);
            let nh = n.dot(half).max(0.);
            let d = nh * nh * (a2 - 1.) + 1.;
            let shine = (a2 / (PI * d * d)).min(6.) * 0.25;
            for (k, o) in out.iter_mut().enumerate() {
                let gloss = 0.04 + (self.base[k] - 0.04) * (1. - dull) + if self.skin.glass { 0.04 } else { 0. };
                *o += lamp[k] * hit * (self.base[k] * dull / PI + gloss * shine);
            }
        }
        out.map(to_screen)
    }
}

// ---- 映す ----

/// 場面の面と線を、描く順に並べた三角にする。
fn project(s: &Scene, lens: &Lens, size: (f32, f32), pen: f32, now: i64) -> Vec<Tri> {
    enum What<'a> {
        Mesh(&'a Mesh),
        Wire(usize),
    }
    let far = |p: V3| lens.view(p).z;
    let mut all: Vec<((bool, u8), f32, What)> = vec![];
    for m in s.meshes.iter().filter(|m| m.only.is_none_or(|n| n == now)) {
        let clear = m.skin.alpha < 1.;
        all.push(((clear, if clear { m.order + 1 } else { 0 }), far(m.mid), What::Mesh(m)));
    }
    for (i, w) in s.wires.iter().enumerate() {
        let clear = w.alpha < 1.;
        all.push(((clear, clear as u8), far(w.pts[w.pts.len() / 2]), What::Wire(i)));
    }
    // 透けない物は近い物から（隠れる所を塗らずに済む）、透ける物は遠い物から
    all.sort_by(|a, b| a.0.cmp(&b.0).then(if a.0 .0 { b.1.total_cmp(&a.1) } else { a.1.total_cmp(&b.1) }));
    let mut out = vec![];
    for (_, _, w) in all {
        match w {
            What::Mesh(m) => mesh(m, lens, size, &mut out),
            What::Wire(i) => {
                let w = &s.wires[i];
                let c = rgb(w.color).map(|v| v * 255.);
                strokes(&w.pts, w.dash, |a, b| stroke(lens, size, (a, b), pen, (c, w.alpha), &mut out));
            }
        }
    }
    out
}

fn mesh(m: &Mesh, lens: &Lens, size: (f32, f32), out: &mut Vec<Tri>) {
    let paint = Paint::new(m.skin);
    let pts: Vec<(V3, [f32; 3])> = m.pts.iter().map(|(p, n)| (lens.view(*p), paint.at(*p, *n, lens.at))).collect();
    for t in &m.tris {
        let q = t.map(|k| pts[k as usize]);
        // いちばん手前の面で切る（見る人の後ろは映せない）
        let mut cut = vec![];
        for i in 0..3 {
            let (a, b) = (q[i], q[(i + 1) % 3]);
            if a.0.z > NEAR {
                cut.push(a);
            }
            if (a.0.z > NEAR) != (b.0.z > NEAR) {
                let k = (NEAR * 1.001 - a.0.z) / (b.0.z - a.0.z);
                cut.push((a.0.to(b.0, k), [0, 1, 2].map(|j| a.1[j] + (b.1[j] - a.1[j]) * k)));
            }
        }
        let d: Vec<Dot> = cut.iter().map(|(v, c)| dot(lens, *v, *c)).collect();
        for i in 2..d.len() {
            push([d[0], d[i - 1], d[i]], m.skin.alpha, size, out);
        }
    }
}

fn dot(lens: &Lens, v: V3, c: [f32; 3]) -> Dot {
    let (x, y) = lens.flat(v);
    Dot { x, y, near: 1. / v.z, c }
}

/// 枠の外だけの三角は捨てる。
fn push(p: [Dot; 3], alpha: f32, (w, h): (f32, f32), out: &mut Vec<Tri>) {
    let off = |f: fn(&Dot) -> f32, max: f32| p.iter().all(|d| f(d) < 0.) || p.iter().all(|d| f(d) > max);
    if !off(|d| d.x, w) && !off(|d| d.y, h) {
        out.push(Tri { p, alpha });
    }
}

/// 折れ線を、点線なら線の所だけに分けて渡す（長さは場面の長さで数え、角をまたいで続ける）。
fn strokes(pts: &[V3], dash: Option<(f32, f32)>, mut f: impl FnMut(V3, V3)) {
    let mut run = 0.;
    for p in pts.windows(2) {
        let Some((on, off)) = dash else {
            f(p[0], p[1]);
            continue;
        };
        let (len, step) = ((p[1] - p[0]).len(), on + off);
        let mut k = (run / step).floor() * step;
        while k < run + len {
            let (a, b) = ((k - run).max(0.), (k + on - run).min(len));
            if b > a {
                f(p[0].to(p[1], a / len), p[0].to(p[1], b / len));
            }
            k += step;
        }
        run += len;
    }
}

/// 線を、枠の中だけに切る。見る人のすぐ横を通る線は端の座標がとても大きくなり、
/// そのまま塗ると奥行きが桁落ちして、手前の物の上に出る。
fn within(p: Dot, q: Dot, (w, h): (f32, f32), pen: f32) -> Option<(Dot, Dot)> {
    let (mut from, mut to) = (0f32, 1f32);
    for (a, b, max) in [(p.x, q.x, w), (p.y, q.y, h)] {
        let (lo, hi) = (-pen, max + pen);
        if a == b {
            if a < lo || a > hi {
                return None;
            }
            continue;
        }
        let (s, t) = ((lo - a) / (b - a), (hi - a) / (b - a));
        (from, to) = (from.max(s.min(t)), to.min(s.max(t)));
    }
    let at = |k: f32| Dot { x: p.x + (q.x - p.x) * k, y: p.y + (q.y - p.y) * k, near: p.near + (q.near - p.near) * k, c: p.c };
    (from < to).then(|| (at(from), at(to)))
}

/// 線の 1 切れ（画面の上で同じ太さの帯）。面に重ねた線が面に負けないよう、わずかに手前へ。
fn stroke(lens: &Lens, size: (f32, f32), (a, b): (V3, V3), pen: f32, (c, alpha): ([f32; 3], f32), out: &mut Vec<Tri>) {
    let (mut a, mut b) = (lens.view(a), lens.view(b));
    if a.z <= NEAR && b.z <= NEAR {
        return;
    }
    let edge = |p: V3, q: V3| p.to(q, (NEAR * 1.001 - p.z) / (q.z - p.z));
    if a.z <= NEAR {
        a = edge(a, b);
    } else if b.z <= NEAR {
        b = edge(b, a);
    }
    let Some((mut p, mut q)) = within(dot(lens, a, c), dot(lens, b, c), size, pen) else { return };
    (p.near, q.near) = (p.near * 1.002, q.near * 1.002);
    let (dx, dy) = (q.x - p.x, q.y - p.y);
    let k = pen / 2. / dx.hypot(dy).max(1e-4);
    let side = |d: Dot, s: f32| Dot { x: d.x - dy * k * s, y: d.y + dx * k * s, ..d };
    let [e, f, g, h] = [side(p, 1.), side(p, -1.), side(q, -1.), side(q, 1.)];
    push([e, f, g], alpha, size, out);
    push([e, g, h], alpha, size, out);
}

// ---- 塗る ----

/// 絵の横の帯（1 つの CPU が塗る分）。
struct Band {
    w: usize,
    top: usize,
    rows: usize,
    c: Vec<[u8; 4]>,
    near: Vec<f32>,
}

impl Band {
    fn new(w: usize, top: usize, rows: usize, all: usize) -> Self {
        let (a, b) = (rgb(SKY.0), rgb(SKY.1));
        let mut c = Vec::with_capacity(w * rows);
        for y in 0..rows {
            let k = (top + y) as f32 / all as f32;
            let [r, g, b] = [0, 1, 2].map(|i| ((a[i] + (b[i] - a[i]) * k) * 255.).round() as u8);
            c.resize(c.len() + w, [b, g, r, 255]);
        }
        Band { w, top, rows, c, near: vec![0.; w * rows] }
    }

    /// 三角を塗る。となり合う三角の境の点は、どちらか片方だけが塗る（透ける面に筋が出ない）。
    fn fill(&mut self, t: &Tri) {
        let [p, q, r] = t.p;
        let det = (q.x - p.x) * (r.y - p.y) - (r.x - p.x) * (q.y - p.y);
        if det.abs() < 1e-6 {
            return;
        }
        let (lo, hi) = (p.y.min(q.y).min(r.y), p.y.max(q.y).max(r.y));
        let row = |y: f32| (y - 0.5).ceil().clamp(self.top as f32, (self.top + self.rows) as f32) as usize;
        let (y0, y1) = (row(lo), row(hi));
        if y0 >= y1 {
            return;
        }
        // 値の、横・縦への増え方
        let slope = |a: f32, b: f32, c: f32| {
            let (u, v) = (b - a, c - a);
            ((u * (r.y - p.y) - v * (q.y - p.y)) / det, (v * (q.x - p.x) - u * (r.x - p.x)) / det)
        };
        let near = slope(p.near, q.near, r.near);
        let col = [0, 1, 2].map(|k| slope(p.c[k], q.c[k], r.c[k]));
        let clear = t.alpha < 1.;
        let a = (t.alpha.clamp(0., 1.) * 256.).round() as i32;
        for y in y0..y1 {
            let yc = y as f32 + 0.5;
            let (mut x0, mut x1) = (f32::MAX, f32::MIN);
            for (a, b) in [(p, q), (q, r), (r, p)] {
                let (a, b) = if a.y <= b.y { (a, b) } else { (b, a) };
                if a.y <= yc && yc < b.y {
                    let x = a.x + (yc - a.y) * (b.x - a.x) / (b.y - a.y);
                    (x0, x1) = (x0.min(x), x1.max(x));
                }
            }
            let cell = |x: f32| (x - 0.5).ceil().clamp(0., self.w as f32) as usize;
            let (x0, x1) = (cell(x0), cell(x1));
            if x0 >= x1 {
                continue;
            }
            let (dx, dy) = (x0 as f32 + 0.5 - p.x, yc - p.y);
            let mut n = p.near + near.0 * dx + near.1 * dy;
            // はみ出した色で塗らない（細い三角の端）
            let mut v = [0, 1, 2].map(|k| p.c[k] + col[k].0 * dx + col[k].1 * dy);
            let at = (y - self.top) * self.w;
            for i in at + x0..at + x1 {
                if n >= self.near[i] {
                    let c = v.map(|v| v as u8 as i32);
                    let d = &mut self.c[i];
                    if clear {
                        for (k, c) in [(2, c[0]), (1, c[1]), (0, c[2])] {
                            d[k] = ((d[k] as i32 * (256 - a) + c * a + 128) >> 8) as u8;
                        }
                    } else {
                        *d = [c[2] as u8, c[1] as u8, c[0] as u8, 255];
                        self.near[i] = n;
                    }
                }
                n += near.0;
                for k in 0..3 {
                    v[k] += col[k].0;
                }
            }
        }
    }

    /// fine × fine の点をならして、画面の 1 点にする。
    fn shrink(&self, out: &mut [u8], fine: usize) {
        let w = self.w / fine;
        for (i, px) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let (x, y) = (i % w * fine, i / w * fine);
            let mut sum = [0u32; 4];
            for dy in 0..fine {
                for c in &self.c[(y + dy) * self.w + x..][..fine] {
                    (0..4).for_each(|k| sum[k] += c[k] as u32);
                }
            }
            let n = (fine * fine) as u32;
            (0..4).for_each(|k| px[k] = ((sum[k] + n / 2) / n) as u8);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::solid::Eye;
    use super::*;

    fn shot(s: &Scene, fine: u32) -> Picture {
        let e = Eye { at: v3(0., 0., 10.), to: V3::default() };
        draw(s, &|w, h| e.lens(w, h), (120, 80), fine, 1., 0)
    }

    fn at(p: &Picture, x: u32, y: u32) -> [u8; 3] {
        let i = ((y * p.w + x) * 4) as usize;
        [p.data[i + 2], p.data[i + 1], p.data[i]]
    }

    /// 近い物が遠い物を隠す（足した順によらない）。透ける物の奥は見える。
    #[test]
    fn near_things_hide_far_things() {
        let far = (v3(3., 3., 0.1), v3(0., 0., -2.), Skin::flat(0x0000ff, 1.));
        let near = (v3(1., 1., 0.1), v3(0., 0., 2.), Skin::flat(0xff0000, 1.));
        for list in [[far, near], [near, far]] {
            let mut s = Scene::default();
            list.into_iter().for_each(|(size, c, k)| s.cube(size, c, k));
            let p = shot(&s, 1);
            assert_eq!(at(&p, 60, 40), [255, 0, 0]);
            assert_eq!(at(&p, 76, 40), [0, 0, 255]);
            assert_eq!(at(&p, 2, 0), [247, 250, 252]);
        }
        let mut s = Scene::default();
        s.cube(far.0, far.1, far.2);
        s.grid((1, 1), Skin::flat(0xff0000, 0.5), 0, None, |u, v| v3(u - 0.5, v - 0.5, 2.));
        assert_eq!(at(&shot(&s, 2), 60, 40), [128, 0, 128]);
    }

    /// 透ける面を三角に分けた境に、筋（二度塗り・塗り残し）が出ない。
    #[test]
    fn clear_faces_have_no_seams() {
        let mut s = Scene::default();
        s.grid((9, 7), Skin::flat(0x000000, 0.5), 0, None, |u, v| v3(u * 3. - 1.5, v * 3. - 1.5 + u * 0.2, u));
        let p = shot(&s, 1);
        for y in 25..55 {
            for x in 45..75 {
                let c = at(&p, x, y);
                assert!((120..=126).contains(&c[0]), "{x},{y}: {c:?}");
            }
        }
    }

    /// 見る人の後ろへ続く床や線でも、絵が裏返らない（手前で切る）。
    #[test]
    fn things_behind_the_eye_are_cut() {
        let mut s = Scene::default();
        s.grid((1, 1), Skin::flat(0x00ff00, 1.), 0, None, |u, v| v3(u * 40. - 20., -1., v * 60. - 20.));
        s.wire(vec![v3(0., 0., 30.), v3(0., 0., 40.)], 0xff0000, 1., None);
        let p = shot(&s, 1);
        assert_eq!(at(&p, 60, 78), [0, 255, 0]);
        assert_eq!(at(&p, 60, 5), [246, 250, 252], "上は空のまま");
    }

    /// 見る人の横を通る長い線（床の格子）は、枠の中だけに切って塗る。切った所の位置と奥行きは、元の線の上にある。
    #[test]
    fn long_lines_are_cut_to_the_picture() {
        let eye = Eye { at: v3(3.1, 2.3, 9.7), to: v3(0.4, 0.6, 0.) };
        let (size, pen) = ((400., 260.), 2.);
        let lens = eye.lens(size.0, size.1);
        let mut seen = 0;
        for i in -40..40 {
            let x = i as f32 * 0.25;
            for (a, b) in [(v3(x, 0., -40.), v3(x, 0., 40.)), (v3(-40., 0., x), v3(40., 0., x))] {
                let mut out = vec![];
                stroke(&lens, size, (a, b), pen, ([0.; 3], 1.), &mut out);
                for d in out.iter().flat_map(|t| t.p) {
                    seen += 1;
                    assert!(d.x.abs() < 410. && d.y.abs() < 270., "枠の外まで塗る: {}, {}", d.x, d.y);
                    // 床（y = 0）の上の点なので、画面の位置から奥行きが決まる
                    let far = 1.002 / d.near;
                    let (p, q) = (lens.view(a), lens.view(b));
                    let k = (far - p.z) / (q.z - p.z);
                    let (fx, fy) = lens.flat(p.to(q, k));
                    assert!((q.z - p.z).abs() < 1. || (fx - d.x).hypot(fy - d.y) < pen, "奥行きが線からずれる: {far}");
                }
            }
        }
        assert!(seen > 300, "{seen}");
    }

    /// 点線は角をまたいで続き、線とすき間の長さを守る。
    #[test]
    fn dashes_keep_their_length_over_corners() {
        let mut got = vec![];
        strokes(&[V3::default(), v3(0.7, 0., 0.), v3(0.7, 1., 0.)], Some((0.3, 0.2)), |a, b| got.push((b - a).len()));
        // 2 本目の線は角で 0.2 と 0.1 に分かれ、次のすき間は角から数え直さない
        let want = [0.3, 0.2, 0.1, 0.3, 0.2];
        assert!(got.len() == 5 && got.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-4), "{got:?}");
    }
}

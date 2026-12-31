//! 図に指を置いたときの説明（段 G2c-5b。今の画面の SVG の title）。どの形の図も、描いた物の置き場と字をここで 1 つの並びにそろえ、
//! 指の下の物を同じ決まりで見つける（形ごとに当たりの判定を持たない）。ロットの流れの図だけは、押して選ぶ物と一緒に lotflow::hit が持つ。

use super::gantt::{self, At, Gantt, Item};
use super::panel::{name_w, BarLayout, Bars, RefLine};
use super::screen::Body;
use super::trend::{Key, Shape, Trend};
use serde::Serialize;

/// 線に触れたとみなす離れ・点の縁の外でも触れたとみなす離れ（いちばん近い点。小さい点に指を合わせる手間を減らす）
const NEAR: f32 = 3.;
const DOT_NEAR: f32 = 6.;
/// これより低い（細い）棒は、この大きさまで広げて当てる（値の小さい棒ほど、数を知りたいのに指が乗らない）
const THIN: f32 = 6.;

/// 説明の出る所の形（図の座標）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum Area {
    Rect(f32, f32, f32, f32),
    Dot(f32, f32, f32),
    /// 横か縦の線（両端）
    Line(f32, f32, f32, f32),
    /// 点の並びで囲んだ面
    Poly(Vec<(f32, f32)>),
}

/// 説明の出る所と、その字（改行で段を分ける。1 段目が見出し）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Zone {
    pub area: Area,
    pub text: String,
    /// 横の線の、名の札が載っている区間（左の端と右の端。線は札の後ろを通る）
    pub under: Vec<(f32, f32)>,
    /// 押すと開く明細（四角でない物。四角い棒は、描いた箱が自分で受ける）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<Key>,
}

impl Zone {
    pub fn new(area: Area, text: impl Into<String>) -> Self {
        Self { area, text: text.into(), under: Vec::new(), key: None }
    }
}

impl Area {
    /// 上へ d ずらした形。
    pub fn up(&self, d: f32) -> Area {
        match self {
            Area::Rect(x, y, w, h) => Area::Rect(*x, y - d, *w, *h),
            Area::Dot(x, y, r) => Area::Dot(*x, y - d, *r),
            Area::Line(x0, y0, x1, y1) => Area::Line(*x0, y0 - d, *x1, y1 - d),
            Area::Poly(ps) => Area::Poly(ps.iter().map(|p| (p.0, p.1 - d)).collect()),
        }
    }

    /// 指を置く所（道具が使う）: 箱と円は真ん中・線は端から 2 入った所（破線の切れ目を避ける）・面は頂点の重心
    pub fn spot(&self) -> (f32, f32) {
        match self {
            Area::Rect(x, y, w, h) => (x + w / 2., y + h / 2.),
            Area::Dot(x, y, _) => (*x, *y),
            Area::Line(x0, y0, x1, y1) => (x0 + (x1 - x0).clamp(-2., 2.), y0 + (y1 - y0).clamp(-2., 2.)),
            Area::Poly(ps) => {
                let n = ps.len().max(1) as f32;
                (ps.iter().map(|p| p.0).sum::<f32>() / n, ps.iter().map(|p| p.1).sum::<f32>() / n)
            }
        }
    }
}

/// いま出している説明（窓の座標と、段ごとの字）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Tip {
    pub panel: String,
    pub win: (f32, f32),
    pub lines: Vec<String>,
    /// 図の箱の名（probe）と、指の下の物の形（縁を付けて、どれの説明かを示す）
    pub chart: String,
    pub area: Area,
    /// 図の上の端と、下の目盛りの字の上の端（窓の座標。札が目盛りを隠さない側を決める）
    pub span: (f32, f32),
}

fn inside(a: &Area, (px, py): (f32, f32)) -> bool {
    match a {
        Area::Rect(x, y, w, h) => px >= *x && px <= x + w && py >= *y && py <= y + h,
        Area::Dot(x, y, r) => (px - x).hypot(py - y) <= *r,
        Area::Line(x0, y0, x1, y1) => {
            px >= x0.min(*x1) - NEAR && px <= x0.max(*x1) + NEAR && py >= y0.min(*y1) - NEAR && py <= y0.max(*y1) + NEAR
        }
        // 辺を右へ横切る数が奇数なら中
        Area::Poly(ps) => {
            let cross = |i: usize| {
                let ((ax, ay), (bx, by)) = (ps[i], ps[(i + 1) % ps.len()]);
                (ay > py) != (by > py) && px < (bx - ax) * (py - ay) / (by - ay) + ax
            };
            (0..ps.len()).filter(|i| cross(*i)).count() % 2 == 1
        }
    }
}

/// 指の下の物の番号。後に描いた物（上にある物）を先に見て、無ければいちばん近い点、それも無ければ細い棒の近く。
pub fn at(zones: &[Zone], p: (f32, f32)) -> Option<usize> {
    if let Some(i) = zones.iter().rposition(|z| inside(&z.area, p)) {
        // 面（積み上げ面）の上では、近くの点を先に（点は面の境の上にあり、面に隠れて指が合わせにくい）
        return if matches!(zones[i].area, Area::Poly(_)) { near_dot(zones, p).or(Some(i)) } else { Some(i) };
    }
    near_dot(zones, p).or_else(|| {
        zones.iter().rposition(|z| {
            let Area::Rect(x, y, w, h) = z.area else { return false };
            let (dx, dy) = (((THIN - w) / 2.).max(0.), ((THIN - h) / 2.).max(0.));
            inside(&Area::Rect(x - dx, y - dy, w + dx * 2., h + dy * 2.), p)
        })
    })
}

/// 縁を付ける形: 指の下の物。線は、数の字をよけて切れていても全部の切れ（同じ字の線）に付け、線に載る名の札の所は空ける
pub fn marked(zones: &[Zone], t: &Tip) -> Vec<Area> {
    let line = |a: &Area| matches!(a, Area::Line(..));
    let text = t.lines.join("\n");
    let on = zones.iter().filter(|z| z.area == t.area || (line(&t.area) && line(&z.area) && z.text == text));
    on.flat_map(|z| match z.area {
        Area::Line(x0, y, x1, y1) if y == y1 => around(x0, x1, &z.under).into_iter().map(|(a, b)| Area::Line(a, y, b, y)).collect(),
        _ => vec![z.area.clone()],
    })
    .collect()
}

/// 横の区間から、札の区間を抜いた残り。
fn around(x0: f32, x1: f32, tags: &[(f32, f32)]) -> Vec<(f32, f32)> {
    tags.iter().fold(vec![(x0, x1)], |rest, &(a, b)| {
        let cut = |(l, r): (f32, f32)| if a >= r || b <= l { vec![(l, r)] } else { vec![(l, a), (b, r)] };
        rest.into_iter().flat_map(cut).filter(|(l, r)| r > l).collect()
    })
}

fn near_dot(zones: &[Zone], (px, py): (f32, f32)) -> Option<usize> {
    let far = |z: &Zone| if let Area::Dot(x, y, r) = z.area { (px - x).hypot(py - y) - r } else { f32::MAX };
    let i = (0..zones.len()).min_by(|a, b| far(&zones[*a]).total_cmp(&far(&zones[*b])))?;
    (far(&zones[i]) <= DOT_NEAR).then_some(i)
}

/// 基準線（横の線。segs は横の区間）。
fn refs(rs: &[RefLine]) -> impl Iterator<Item = Zone> + '_ {
    rs.iter().flat_map(|r| r.segs.iter().map(|s| Zone::new(Area::Line(s.0, r.at, s.1, r.at), r.tip.clone())))
}

pub fn trend(t: &Trend) -> Vec<Zone> {
    if t.empty {
        return Vec::new();
    }
    let shape = |s: &Shape| match s {
        Shape::Rect { x, y, w, h, title, .. } => Some(Zone::new(Area::Rect(*x, *y, *w, *h), title.clone())),
        Shape::Dot { x, y, r, title, .. } => Some(Zone::new(Area::Dot(*x, *y, *r), title.clone())),
        Shape::Fill { pts, title, .. } if !title.is_empty() => Some(Zone::new(Area::Poly(pts.clone()), title.clone())),
        _ => None,
    };
    t.shapes.iter().filter_map(shape).chain(refs(&t.refs)).collect()
}

pub fn bars(b: &Bars, l: &BarLayout) -> Vec<Zone> {
    let cells =
        b.rows.iter().flat_map(|r| &r.cells).map(|c| Zone::new(Area::Rect(c.rect.0, c.rect.1, c.rect.2, c.rect.3), c.title.clone()));
    let refs = b.refs.iter().flat_map(|r| {
        let x = l.pl + l.iw * r.at;
        r.segs.iter().map(move |s| Zone::new(Area::Line(x, s.0, x, s.1), r.tip.clone()))
    });
    cells.chain(refs).collect()
}

pub fn long(t: &super::long::Long) -> Vec<Zone> {
    if !t.empty.is_empty() {
        return Vec::new();
    }
    let rects = t.rects.iter().map(|r| Zone::new(Area::Rect(r.x, r.y, r.w, r.h), r.title.clone()));
    rects.chain(refs(&t.refs)).chain(t.tips.iter().cloned()).collect()
}

pub fn bubble(b: &super::bubble::Bubble) -> Vec<Zone> {
    if !b.empty.is_empty() {
        return Vec::new();
    }
    let refs = b.refs.iter().map(|r| Zone::new(Area::Line(b.pl, r.y, b.w - b.pr, r.y), r.tip.clone()));
    refs.chain(b.dots.iter().map(|d| Zone::new(Area::Dot(d.x, d.y, d.r), d.title.clone()))).collect()
}

pub fn gantt(t: &Gantt) -> Vec<Zone> {
    let zone = |it: &Item| {
        let (area, tip) = match it {
            Item::Rect { x, y, w, h, tip, .. } => (Area::Rect(*x, *y, *w, *h), tip),
            Item::Rule { x, y0, y1, tip, .. } => (Area::Line(*x, *y0, *x, *y1), tip),
            Item::Text { x, y, at, role, text, tip } => {
                let fs = role.font().0;
                let w = name_w(text) * fs / 11.;
                let x = match at {
                    At::Start => *x,
                    At::Middle => x - w / 2.,
                    At::End => x - w,
                };
                (Area::Rect(x, y - fs, w, fs + 4.), tip)
            }
            gantt::Item::Cut { .. } => return None,
        };
        (!tip.is_empty()).then(|| Zone::new(area, tip.clone()))
    };
    t.items.iter().filter_map(zone).collect()
}

/// パネルの中身の、説明の並び（設備ごとに並べた図は (設備の名, 並び) ごと。突き合わせが読む）。
pub fn all(b: &Body) -> Vec<Zone> {
    match b {
        Body::Trend(t) => trend(t),
        Body::Bars(b, l) => bars(b, l),
        Body::Long(t) => long(t),
        Body::Bubble(b) => bubble(b),
        Body::Plot(b) => b.zones.clone(),
        Body::Gantt(t) => gantt(t),
        Body::Abc(t) => t.chart.as_ref().map(|c| c.tips.clone()).unwrap_or_default(),
        Body::Facets(f) => f.items.iter().flat_map(|x| all(&x.body)).collect(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn z(area: Area, t: &str) -> Zone {
        Zone::new(area, t)
    }

    #[test]
    fn the_thing_on_top_answers_first() {
        let zs = [
            z(Area::Rect(0., 0., 100., 100.), "棒"),
            z(Area::Dot(50., 50., 4.), "点"),
            z(Area::Line(0., 80., 100., 80.), "基準"),
            z(Area::Rect(200., 99., 20., 1.), "低い棒"),
        ];
        let say = |x: f32, y: f32| at(&zs, (x, y)).map(|i| zs[i].text.as_str());
        assert_eq!(say(10., 10.), Some("棒"));
        assert_eq!(say(52., 51.), Some("点"), "後に描いた物が上");
        assert_eq!(say(10., 82.5), Some("基準"), "線は 3 まで近ければ");
        assert_eq!(say(10., 84.), Some("棒"));
        assert_eq!(say(210., 97.), Some("低い棒"), "低い棒は 6 の高さに広げて当てる");
        assert_eq!(say(210., 90.), None);
        assert_eq!(say(150., 50.), None);
    }

    #[test]
    fn a_cut_line_is_marked_whole() {
        let zs = [z(Area::Line(0., 9., 5., 9.), "目安"), z(Area::Line(9., 9., 20., 9.), "目安"), z(Area::Rect(0., 0., 5., 5.), "目安")];
        let t = Tip {
            panel: String::new(),
            win: (0., 0.),
            lines: vec!["目安".into()],
            chart: String::new(),
            area: zs[0].area.clone(),
            span: (0., 0.),
        };
        assert_eq!(marked(&zs, &t).len(), 2, "切れた線は 2 つとも・同じ字の棒は別");
        assert_eq!(marked(&zs, &Tip { area: zs[2].area.clone(), ..t }).len(), 1);
    }

    #[test]
    fn a_marked_line_goes_behind_the_name_tag() {
        let mut l = z(Area::Line(0., 9., 100., 9.), "月平均");
        l.under = vec![(4., 40.), (90., 120.)];
        let t = Tip {
            panel: String::new(),
            win: (0., 0.),
            lines: vec!["月平均".into()],
            chart: String::new(),
            area: l.area.clone(),
            span: (0., 0.),
        };
        assert_eq!(marked(&[l], &t), [Area::Line(0., 9., 4., 9.), Area::Line(40., 9., 90., 9.)]);
    }

    #[test]
    fn a_dot_near_the_finger_wins_over_an_area() {
        let zs = [z(Area::Poly(vec![(0., 0.), (100., 0.), (100., 100.), (0., 100.)]), "層"), z(Area::Dot(50., 50., 3.), "点")];
        let say = |x: f32, y: f32| at(&zs, (x, y)).map(|i| zs[i].text.as_str());
        assert_eq!(say(57., 50.), Some("点"), "点の縁から 6 まで");
        assert_eq!(say(70., 50.), Some("層"));
        assert_eq!(say(120., 50.), None, "面の外");
        // 2 つの点が近ければ、近い方
        let two = [z(Area::Dot(0., 0., 3.), "a"), z(Area::Dot(10., 0., 3.), "b")];
        assert_eq!(at(&two, (4., 0.)), Some(0));
        assert_eq!(at(&two, (6., 0.)), Some(1));
    }
}

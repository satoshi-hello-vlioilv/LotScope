//! 見せ方の描き方（段 G2c-3a）: パネルの枠と地（dashboard.css の .db-p.is-frame-*）・夜の字の色・スタイルを当てた棒
//! （dashboard-style.js の apply）・デザインのタブの見本の絵（テーマの小さなグラフ・スタイルの絵・枠の絵）。
//! 決まり（どの枠・どの色か）は model::look が持ち、ここは描くだけ。

use crate::model::look::{lighten, mix, Look};
use crate::theme::{dash as dc, pal, u};
use crate::widgets::{alpha, hex};
use gpui::prelude::*;
use gpui::{canvas, div, linear_color_stop, linear_gradient, point, px, BoxShadow, Div, Hsla, PathBuilder};

/// 夜の枠の地（.db-p.is-frame-night の --surface）。
pub const NIGHT: u32 = 0x1d2733;
/// 編集のときの枠なしの縁（.db-screen.is-edit .db-p.is-frame-plain）。
const PLAIN_EDIT: u32 = 0xc9d4de;
/// 枠の見本の縁（.de-frame i）
const ICON_LINE: u32 = 0xc9d4de;
/// 影の色（rgba(28,42,54,…)）
const SHADE: u32 = 0x1c2a36;

/// パネルの中の字と線の色。夜の枠は暗い地に明るい字（.db-p.is-frame-night の --surface・--ink・--muted・--line・--h-meta・
/// 軸の字 #b9c5d0・値の札 #f4f7fa・線の濃さ .45）。ほかの枠はいつもの色。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ink {
    pub surface: u32,
    pub ink: u32,
    pub muted: u32,
    pub meta: u32,
    pub line: u32,
    pub axis: u32,
    pub value: u32,
    /// 軸の名前（.pv-axn）
    pub axis_name: u32,
    /// 月の名前（.pv-mname。月で区切った日の図の上）
    pub month: u32,
    /// 補助線・底の線の濃さ
    pub rule: f32,
    /// 見出しの小さなボタンの地・縁・字（.db-pbtn。夜は #283544・#3a4756・#dbe3ea）
    pub btn: (u32, u32, u32),
    /// 表のグループの見出しの地（.db-gtr）
    pub head: u32,
    /// 合わせた表の読めない訳・0 の行の名前（.db-ng・.db-warn）、設備が無い訳（.db-na）、棒の地
    pub alert: u32,
    pub note: u32,
    pub track: u32,
}

impl Ink {
    pub fn of(frame: &str) -> Self {
        if frame == "night" {
            Self {
                surface: NIGHT,
                ink: 0xeef3f7,
                muted: 0xa9b6c2,
                meta: 0xc2ccd6,
                line: 0x3a4756,
                axis: 0xb9c5d0,
                value: 0xf4f7fa,
                axis_name: 0xb9c5d0,
                month: 0xb9c5d0,
                rule: 0.45,
                btn: (0x283544, 0x3a4756, 0xdbe3ea),
                head: 0x283544,
                alert: 0xe29d95,
                note: 0xa9b6c2,
                track: 0x3a444e,
            }
        } else {
            Self {
                surface: pal::SURFACE,
                ink: pal::INK,
                muted: pal::MUTED,
                meta: pal::H_META,
                line: pal::LINE,
                axis: dc::AXIS,
                value: dc::VALUE_INK,
                axis_name: dc::AXIS_NAME,
                month: dc::MONTH_NAME,
                rule: 1.,
                btn: (pal::SURFACE, pal::LINE, pal::H_META),
                head: pal::SURFACE_1,
                alert: dc::ZERO_INK,
                note: dc::NOTE_INK,
                track: pal::SURFACE_4,
            }
        }
    }

    pub fn night(&self) -> bool {
        self.surface == NIGHT
    }
}

fn shade(a: f32, y: f32, blur: f32) -> BoxShadow {
    BoxShadow { color: alpha(SHADE, a), offset: point(px(0.), u(y)), blur_radius: u(blur / 2.), spread_radius: px(0.), inset: false }
}

/// パネルの面に枠と地を当てる（.db-p.is-frame-*）。edit … 編集の面（枠の線は編集の枠 1.5 が上書きするので、帯・線・縁の色は見ているときだけ。
/// 余白の差は両方）。line … 編集の枠の色（標準の淡い灰か、選んだ・組んでいる色。枠なしは淡い灰の代わりに #c9d4de）。
pub fn frame(card: Div, look: &Look, edit: Option<u32>, plain_line: bool) -> Div {
    let pc = look.pc;
    let card = match look.frame.as_str() {
        "accent" => card.pl(u(10.)),
        "top" => card.pt(u(6.)),
        "plain" => card.bg(gpui::transparent_black()).shadow(Vec::new()),
        "tint" => card.bg(hex(mix(pc, pal::SURFACE, 0.07))),
        "float" => card.shadow(vec![shade(0.16, 10., 26.), shade(0.10, 2., 6.)]),
        "wash" => card.bg(linear_gradient(
            160.,
            linear_color_stop(hex(mix(pc, pal::SURFACE, 0.16)), 0.),
            linear_color_stop(hex(pal::SURFACE), 0.62),
        )),
        "night" => card.bg(hex(NIGHT)),
        _ => card,
    };
    if let Some(c) = edit {
        let c = if look.frame == "plain" && plain_line { PLAIN_EDIT } else { c };
        // 枠なしの地は、編集のときは頁の地で塗る（組んでいるパネルの浮かせる影が、透けた地を通して中ににじまない。今の画面は影を箱の外にだけ描く）
        let card = if look.frame == "plain" { card.bg(hex(pal::BG)) } else { card };
        return card.border(u(1.5)).border_color(hex(c));
    }
    let card = card.border_1().border_color(hex(pal::LINE_SOFT));
    match look.frame.as_str() {
        "accent" => card.border_l(u(5.)).border_color(hex(pc)),
        "top" => card.border_t(u(5.)).border_color(hex(pc)),
        "plain" | "float" => card.border_color(gpui::transparent_black()),
        "tint" => card.border_color(alpha(pc, 0.22)),
        "wash" => card.border_color(alpha(pc, 0.26)),
        "night" => card.border_color(hex(NIGHT)),
        _ => card,
    }
}

/// 編集のときの色の帯・上の線（パネルの中の左・上の端に 5px）。今の画面は編集の 1.5px の枠が帯と線を上書きして、組んでいる間に
/// 選んだ見せ方が見えない。GPUI は枠の内側に帯と線を重ねて見せる（GPUI_PLAN 段 G2c-3a）。r … パネルの角の丸み。
pub fn edit_strip(look: &Look, r: f32) -> Option<Div> {
    let d = div().absolute().top_0().left_0().bg(hex(look.pc));
    match look.frame.as_str() {
        "accent" => Some(d.bottom_0().w(u(5.)).rounded_tl(u(r)).rounded_bl(u(r))),
        "top" => Some(d.right_0().h(u(5.)).rounded_tl(u(r)).rounded_tr(u(r))),
        _ => None,
    }
}

/// スタイルを当てた印の箱（今の画面の apply: 角丸 rx 4・グラデーション〈上 lighten .42 → 下 c・rx 2〉・枠だけ〈塗り .22 と枠 1.6〉・
/// 淡い塗り .62・影〈下 1.6・ぼかし 1.6〉。太い線は線と点だけで、棒は変えない）。op … 印の不透明度（時の縦棒は .82）・k … 描く倍率。
pub fn styled(d: Div, c: u32, op: f32, style: &str, k: f32) -> Div {
    match style {
        "round" => d.bg(alpha(c, op)).rounded(u(4. * k)),
        "grad" => d
            .bg(linear_gradient(180., linear_color_stop(alpha(lighten(c, 0.42), op), 0.), linear_color_stop(alpha(c, op), 1.)))
            .rounded(u(2. * k)),
        "outline" => d.bg(alpha(c, op * 0.22)).border(u(1.6 * k)).border_color(alpha(c, op)),
        "soft" => d.bg(alpha(c, op * 0.62)),
        "shadow" => d.bg(alpha(c, op)).shadow(vec![shade(0.28, 1.6 * k, 3.2 * k)]),
        _ => d.bg(alpha(c, op)),
    }
}

/// 箱の端を画面の画素に合わせる（scale … 1px の画素の数）。GPUI は置き場と大きさを別々に画素へ丸めるので、端の座標が同じ 2 つの箱（積み上げの
/// 棒）でも 1 画素の筋が空くか重なる。端どうしを先に丸め、大きさはその差にすると、同じ端はいつも同じ画素になる。
pub fn snap((x, y, w, h): (f32, f32, f32, f32), scale: f32) -> (f32, f32, f32, f32) {
    let r = |v: f32| (v * scale).round() / scale;
    let (x0, y0) = (r(x), r(y));
    (x0, y0, r(x + w) - x0, r(y + h) - y0)
}

/// スタイルを当てた四角（グラフの棒）。
pub fn mark(x: f32, y: f32, w: f32, h: f32, c: u32, op: f32, style: &str) -> Div {
    styled(div().absolute().left(u(x)).top(u(y)).w(u(w.max(0.))).h(u(h.max(0.))), c, op, style, 1.)
}

/// 折れ線（親の左上からの点の並び・太さ）。
pub fn polyline(pts: Vec<(f32, f32)>, width: f32, color: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |b, _, window, _| {
            let o = b.origin;
            let mut line = PathBuilder::stroke(u(width));
            for (i, (x, y)) in pts.iter().enumerate() {
                let p = point(o.x + u(*x), o.y + u(*y));
                if i == 0 {
                    line.move_to(p);
                } else {
                    line.line_to(p);
                }
            }
            if let Ok(path) = line.build() {
                window.paint_path(path, color);
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// 塗った多角形（親の左上からの点の並び。面グラフの面）。
pub fn polygon(pts: Vec<(f32, f32)>, color: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |b, _, window, _| {
            let o = b.origin;
            let mut f = PathBuilder::fill();
            for (i, (x, y)) in pts.iter().enumerate() {
                let p = point(o.x + u(*x), o.y + u(*y));
                if i == 0 {
                    f.move_to(p);
                } else {
                    f.line_to(p);
                }
            }
            f.close();
            if let Ok(path) = f.build() {
                window.paint_path(path, color);
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// 半円のメーターの弧（中心・半径・太さ・始めと終わりの角度〈右が 0・上へ回る〉・色）。今の画面の SVG の A（sweep 1・小さい弧・端は切る）。
pub fn arc(c: (f32, f32), r: f32, th: f32, from: f32, to: f32, color: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |b, _, window, _| {
            let o = b.origin;
            let pt = |a: f32| point(o.x + u(c.0 + r * a.cos()), o.y + u(c.1 - r * a.sin()));
            let mut line = PathBuilder::stroke(u(th));
            line.move_to(pt(from));
            line.arc_to(point(u(r), u(r)), px(0.), false, true, pt(to));
            if let Ok(path) = line.build() {
                window.paint_path(path, color);
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// 小さな絵（棒〈x・y・幅・高さ・色〉と線〈点・色〉を k 倍で描く。スタイルを当てる）。
fn picture(w: f32, h: f32, k: f32, bars: &[(f32, f32, f32, f32, u32)], line: (&[(f32, f32)], u32), style: &str) -> Div {
    let mut d = div().relative().flex_none().w(u(w)).h(u(h));
    for &(x, y, bw, bh, c) in bars {
        d = d.child(styled(div().absolute().left(u(x * k)).top(u(y * k)).w(u(bw * k)).h(u(bh * k)), c, 1., style, k));
    }
    let lw = if style == "bold" { 3.6 } else { 1.6 } * k;
    d.child(polyline(line.0.iter().map(|(x, y)| (x * k, y * k)).collect(), lw, hex(line.1)))
}

/// テーマの見本（.dt-mini: 4 本の棒と線〈80×40 を 56×28 に〉・見せ方の地と縁）。
pub fn theme_mini(cs: &[u32], style: &str, frame: &str) -> Div {
    let c = |i: usize| cs[i % cs.len().max(1)];
    let bars = [(7., 18., 12., 18., c(0)), (24., 8., 12., 28., c(1)), (41., 13., 12., 23., c(2)), (58., 23., 12., 13., c(3))];
    let pts = [(13., 14.), (30., 4.), (47., 9.), (64., 19.)];
    let pc = c(0);
    let inset =
        |x: f32, y: f32| BoxShadow { color: hex(pc), offset: point(u(x), u(y)), blur_radius: px(0.), spread_radius: px(0.), inset: true };
    let b = div().flex_none().p(u(2.)).rounded(u(6.)).border_1().border_color(hex(0xdfe5eb)).bg(hex(pal::SURFACE));
    let b = match frame {
        "night" => b.bg(hex(NIGHT)).border_color(hex(NIGHT)),
        "wash" => {
            b.bg(linear_gradient(160., linear_color_stop(hex(mix(pc, pal::SURFACE, 0.18)), 0.), linear_color_stop(hex(pal::SURFACE), 0.65)))
        }
        "tint" => b.bg(hex(mix(pc, pal::SURFACE, 0.08))),
        "top" => b.shadow(vec![inset(0., 3.)]),
        "accent" => b.shadow(vec![inset(4., 0.)]),
        "float" => b.shadow(vec![shade(0.22, 3., 8.)]).border_color(gpui::transparent_black()),
        _ => b,
    };
    b.child(picture(56., 28., 0.7, &bars, (&pts, c(4)), style))
}

/// スタイルの見本（34×20 の 3 本の棒と線）。
pub fn style_icon(c: u32, style: &str) -> Div {
    let bars = [(2., 9., 7., 11., c), (13., 4., 7., 16., c), (24., 12., 7., 8., c)];
    picture(34., 20., 1., &bars, (&[(5., 7.), (16., 2.), (28., 9.)], c), style)
}

/// 枠の見本（.de-frame i: 18×14・角 3・白い地・淡い縁と小さな影。枠ごとに帯・線・地・影・夜）。
pub fn frame_icon(frame: &str) -> Div {
    let i = div()
        .flex_none()
        .w(u(18.))
        .h(u(14.))
        .rounded(u(3.))
        .bg(hex(pal::SURFACE))
        .border_1()
        .border_color(hex(ICON_LINE))
        .shadow(vec![crate::widgets::drop_shadow(0., 1., 2., alpha(0, 0.08))]);
    match frame {
        "emph" => i.bg(hex(0xe6eef7)).border_color(hex(0x9db5d2)),
        "accent" => i.border_l(u(4.)).border_color(hex(pal::H_INPUT)),
        "plain" => i.bg(gpui::transparent_black()).border_dashed().shadow(Vec::new()),
        "tint" => i.bg(hex(mix(pal::H_INPUT, pal::SURFACE, 0.1))),
        "top" => i.border_t(u(4.)).border_color(hex(pal::H_INPUT)),
        "float" => i.shadow(vec![shade(0.28, 3., 7.)]).border_color(gpui::transparent_black()),
        "wash" => i.bg(linear_gradient(
            160.,
            linear_color_stop(hex(mix(pal::H_INPUT, pal::SURFACE, 0.3)), 0.),
            linear_color_stop(hex(pal::SURFACE), 1.),
        )),
        "night" => i.bg(hex(NIGHT)).border_color(hex(NIGHT)),
        _ => i,
    }
}

/// 見本の色の帯（.de-pal span: 8×16 の升を並べる・角 3）。
pub fn swatches(cs: &[u32]) -> Div {
    let mut d = div().flex().flex_none().rounded(u(3.)).overflow_hidden();
    for c in cs {
        d = d.child(div().w(u(8.)).h(u(16.)).bg(hex(*c)));
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 端の座標が同じ箱は、端の画素も同じ（積み上げの棒の間に筋が空かない・重ならない）。端は画素の境に乗る。
    #[test]
    fn snapped_boxes_close() {
        for scale in [1., 1.25, 1.5, 2.] {
            for k in 0..200 {
                let (y0, y1, y2) = (10.3 + k as f32 * 0.37, 20.9 + k as f32 * 0.61, 200.);
                let (a, b) = (snap((5.1, y0, 33.7, y1 - y0), scale), snap((5.1, y1, 33.7, y2 - y1), scale));
                assert!((a.1 + a.3 - b.1).abs() < 1e-3, "{scale} {k}: {a:?} {b:?}");
                // 大きさを画素へ丸めても替わらない（GPUI が別々に丸めた後も端が合う）
                assert!([a.1, a.3, b.3].iter().all(|v| (v * scale - (v * scale).round()).abs() < 1e-2), "{scale} {k}");
            }
        }
    }

    /// 夜の枠だけが暗い地に明るい字（.db-p.is-frame-night）。ほかの枠はいつもの色。
    #[test]
    fn ink_of_frames() {
        let n = Ink::of("night");
        assert!(n.night());
        assert_eq!(
            (n.surface, n.ink, n.muted, n.line, n.axis, n.value, n.rule, n.btn),
            (0x1d2733, 0xeef3f7, 0xa9b6c2, 0x3a4756, 0xb9c5d0, 0xf4f7fa, 0.45, (0x283544, 0x3a4756, 0xdbe3ea))
        );
        for f in ["card", "emph", "accent", "plain", "tint", "top", "float", "wash"] {
            let i = Ink::of(f);
            assert!(!i.night(), "{f}");
            assert_eq!((i.surface, i.ink, i.line, i.rule), (pal::SURFACE, pal::INK, pal::LINE, 1.), "{f}");
        }
    }
}

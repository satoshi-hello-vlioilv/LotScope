//! 画面の共通の部品（色の作り・字の幅・影・小さな絵・札・字を置く所）。見出し帯・ダッシュボード・パネルが同じ物を使う
//! （同じ物は同じ形・同じ色）。

use crate::theme::{pal, u, ui_font};
use gpui::prelude::*;
use gpui::{canvas, div, point, px, rgb, AnyElement, BoxShadow, Div, FontWeight, Hsla, PathBuilder, SharedString, Window};

/// 色（0xRRGGBB）。
pub fn hex(v: u32) -> Hsla {
    rgb(v).into()
}

/// 色に透けを掛ける（a は 0〜1）。
pub fn alpha(v: u32, a: f32) -> Hsla {
    let mut c = hex(v);
    c.a = a;
    c
}

/// 白の透け（紺の帯の上の地・線）。
pub fn white(a: f32) -> Hsla {
    alpha(0xffffff, a)
}

/// 字の幅（体の字体。太字なら太字で測る）。
pub fn text_w(window: &Window, t: &str, size: f32, bold: bool) -> f32 {
    if t.is_empty() {
        return 0.;
    }
    let mut f = gpui::font(ui_font());
    if bold {
        f.weight = FontWeight::BOLD;
    }
    let run = gpui::TextRun { len: t.len(), font: f, color: hex(pal::INK), background_color: None, underline: None, strikethrough: None };
    window.text_system().shape_line(SharedString::from(t.to_string()), px(size), &[run], None).width.as_f32()
}

/// 字の上下の幅（ascent + descent。行の高さ 1 の数字が箱に入るかを見る）。
pub fn text_h(window: &Window, size: f32, bold: bool) -> f32 {
    let mut f = gpui::font(ui_font());
    if bold {
        f.weight = FontWeight::BOLD;
    }
    let ts = window.text_system();
    let id = ts.resolve_font(&f);
    (ts.ascent(id, px(size)) + ts.descent(id, px(size))).as_f32()
}

/// 小さな影（CSS の --shadow-sm: 0 1px 3px rgba(20,40,55,.06)）。
pub fn shadow_sm() -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: alpha(0x142837, 0.06),
        offset: point(px(0.), px(1.)),
        blur_radius: px(3.),
        spread_radius: px(0.),
        inset: false,
    }]
}

/// 絵の種類（16 の升の線の絵。今の画面の SVG と同じ形。タブの印は templates/index.html と app.js の *_ICON）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Icon {
    /// 注意（三角に「!」）
    Warn,
    /// 絞る（漏斗）
    Filter,
    /// ダッシュボード（2×2 の四角）
    Board,
    /// 品質（3 本の横線）
    List,
    /// 計算（3 本の縦棒）
    Calc,
    /// 実績（枠に 3 本の線）
    Work,
    /// データ元（角の折れた書類）
    Src,
    /// 予定（暦）
    Sch,
    /// マスタ（筒）
    Mst,
    /// まとまり（フォルダ）
    Grp,
    /// 引き直す（右回りの矢印。今の画面は字の「↻」で、字体ごとに形が違う〈Noto Sans CJK JP では小さく潰れた〉ので、どの PC でも
    /// 同じ形の線の絵にする）
    Refresh,
}

impl From<crate::model::tabs::Icon> for Icon {
    fn from(i: crate::model::tabs::Icon) -> Self {
        use crate::model::tabs::Icon as T;
        match i {
            T::Dash => Icon::Board,
            T::List => Icon::List,
            T::Calc => Icon::Calc,
            T::Work => Icon::Work,
            T::Src => Icon::Src,
            T::Sch => Icon::Sch,
            T::Mst => Icon::Mst,
            T::Grp => Icon::Grp,
        }
    }
}

/// 絵の線（16 の升の座標。開いた線・閉じた形・横長の円の弧〈a0→a1 の角度。0 が右・π/2 が下〉）。
enum Stroke {
    Open(&'static [(f32, f32)]),
    Shut(&'static [(f32, f32)]),
    Rect(f32, f32, f32, f32),
    Arc(f32, f32, f32, f32, f32, f32),
}

/// 絵ごとの線（SVG の path をそのまま折れ線に。角の丸み rx 1〜1.5 は 15px では見えないので四角に）。
fn strokes(kind: Icon) -> Vec<Stroke> {
    use std::f32::consts::{PI, TAU};
    use Stroke::*;
    match kind {
        Icon::Warn => vec![Shut(&[(8., 1.8), (14.8, 13.6), (1.2, 13.6)]), Open(&[(8., 6.2), (8., 9.8)]), Open(&[(8., 11.2), (8., 12.)])],
        Icon::Filter => vec![Shut(&[(2., 3.), (14., 3.), (9.5, 8.2), (9.5, 13.), (6.5, 14.2), (6.5, 8.2)])],
        Icon::Board => vec![Rect(2., 2., 5., 5.), Rect(9., 2., 5., 5.), Rect(2., 9., 5., 5.), Rect(9., 9., 5., 5.)],
        Icon::List => vec![Open(&[(2., 3.5), (14., 3.5)]), Open(&[(2., 8.), (14., 8.)]), Open(&[(2., 12.5), (10., 12.5)])],
        Icon::Calc => vec![Open(&[(3., 13.), (3., 8.)]), Open(&[(8., 13.), (8., 3.)]), Open(&[(13., 13.), (13., 6.)])],
        Icon::Work => {
            vec![Rect(2.5, 2.5, 11., 11.), Open(&[(5., 6.), (11., 6.)]), Open(&[(5., 8.5), (11., 8.5)]), Open(&[(5., 11.), (8.5, 11.)])]
        }
        Icon::Src => vec![
            Shut(&[(3., 2.5), (10., 2.5), (13., 5.5), (13., 13.5), (3., 13.5)]),
            Open(&[(5.5, 8.), (10.5, 8.)]),
            Open(&[(5.5, 10.5), (10.5, 10.5)]),
        ],
        Icon::Sch => vec![
            Rect(2.5, 3.5, 11., 10.),
            Open(&[(2.5, 6.5), (13.5, 6.5)]),
            Open(&[(5.5, 2.), (5.5, 5.)]),
            Open(&[(10.5, 2.), (10.5, 5.)]),
            Open(&[(5., 9.), (7., 9.)]),
            Open(&[(9., 9.), (11., 9.)]),
            Open(&[(5., 11.5), (7., 11.5)]),
        ],
        Icon::Mst => vec![
            Arc(8., 4., 5., 2., 0., TAU),
            Open(&[(3., 4.), (3., 12.)]),
            Open(&[(13., 4.), (13., 12.)]),
            Arc(8., 12., 5., 2., 0., PI),
            Arc(8., 8., 5., 2., 0., PI),
        ],
        Icon::Grp => vec![Shut(&[(1.5, 4.5), (1.5, 13.), (14.5, 13.), (14.5, 5.5), (7.5, 5.5), (6., 4.)]), Open(&[(1.5, 7.), (14.5, 7.)])],
        // 右から下・左・上を回って右上へ（円の 7/8）、その先に矢じり（右上の角）
        Icon::Refresh => {
            vec![Arc(8., 8.5, 5.5, 5.5, 0., 1.75 * PI), Open(&[(11.9, 4.6), (13.5, 6.)]), Open(&[(13.5, 2.5), (13.5, 6.), (10., 6.)])]
        }
    }
}

/// 線の絵（size px 角・線の色・線の太さ〈16 の升で。注意・絞るは 1.5、タブの印は CSS の stroke-width 1.9〉）。
pub fn icon(kind: Icon, size: f32, color: Hsla) -> impl IntoElement {
    let width = match kind {
        Icon::Warn | Icon::Filter | Icon::Board => 1.5,
        Icon::Refresh => 2.,
        _ => 1.9,
    };
    canvas(
        |_, _, _| {},
        move |b, _, window, _| {
            let k = size / 16.;
            let o = b.origin;
            let p = |x: f32, y: f32| point(o.x + px(x * k), o.y + px(y * k));
            let mut line = PathBuilder::stroke(px(width * k.max(0.8)));
            let poly = |line: &mut PathBuilder, pts: &[(f32, f32)], shut: bool| {
                line.move_to(p(pts[0].0, pts[0].1));
                for &(x, y) in &pts[1..] {
                    line.line_to(p(x, y));
                }
                if shut {
                    line.close();
                }
            };
            for s in strokes(kind) {
                match s {
                    Stroke::Open(pts) => poly(&mut line, pts, false),
                    Stroke::Shut(pts) => poly(&mut line, pts, true),
                    Stroke::Rect(x, y, w, h) => poly(&mut line, &[(x, y), (x + w, y), (x + w, y + h), (x, y + h)], true),
                    Stroke::Arc(cx, cy, rx, ry, a0, a1) => {
                        const N: usize = 24;
                        let at = |i: usize| a0 + (a1 - a0) * i as f32 / N as f32;
                        line.move_to(p(cx + rx * at(0).cos(), cy + ry * at(0).sin()));
                        for i in 1..=N {
                            line.line_to(p(cx + rx * at(i).cos(), cy + ry * at(i).sin()));
                        }
                    }
                }
            }
            if let Ok(path) = line.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size(u(size))
    .flex_none()
}

/// 1 行の字（入らなければ「…」）。
pub fn line(t: impl Into<SharedString>) -> Div {
    div().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(t.into())
}

/// 字を置く所（グラフの軸の字・値の札）。x の意味は align（左の端・真ん中・右の端）、baseline は字の下の線の高さ。
#[derive(Clone, Copy)]
pub enum Align {
    Start,
    Middle,
    End,
}

pub fn text_at(t: impl Into<SharedString>, x: f32, baseline: f32, size: f32, width: f32, align: Align) -> Div {
    let lh = size * 1.25;
    let left = match align {
        Align::Start => x,
        Align::Middle => x - width / 2.,
        Align::End => x - width,
    };
    let d = div()
        .absolute()
        .left(u(left))
        .top(u(baseline - size * 0.98))
        .w(u(width))
        .h(u(lh))
        .line_height(u(lh))
        .text_size(u(size))
        .whitespace_nowrap()
        .overflow_hidden()
        .text_ellipsis()
        .child(t.into());
    match align {
        Align::Start => d,
        Align::Middle => d.text_center(),
        Align::End => d.text_right(),
    }
}

/// 塗った四角（グラフの棒・線）。
pub fn rect(x: f32, y: f32, w: f32, h: f32, color: Hsla) -> Div {
    div().absolute().left(u(x)).top(u(y)).w(u(w.max(0.))).h(u(h.max(0.))).bg(color)
}

/// 丸い札（絞りの段の期間・設備の札。選んだ札は藍の地に白の字）。
pub fn chip(label: impl Into<SharedString>, on: bool) -> Div {
    let d = div()
        .flex()
        .flex_none()
        .items_center()
        .h(u(24.))
        .px(u(9.))
        .rounded(u(999.))
        .border_1()
        .text_size(u(12.5))
        .font_weight(FontWeight::BOLD)
        .whitespace_nowrap();
    let d = if on {
        d.bg(hex(pal::H_INPUT)).border_color(hex(pal::H_INPUT)).text_color(hex(pal::ON_FILL))
    } else {
        d.bg(hex(pal::SURFACE))
            .border_color(hex(pal::LINE))
            .text_color(hex(pal::H_META))
            .hover(|s| s.border_color(hex(pal::H_INPUT)).text_color(hex(pal::H_INPUT)))
    };
    d.child(label.into())
}

/// 白い地のボタン（道具の段の「スライサー」・パネルの「絞る」）。h は高さ、r は角の丸み。
pub fn btn(label: impl Into<SharedString>, h: f32, r: f32, size: f32) -> Div {
    btn_box(h, r, size).child(label.into())
}

/// 絵の付いた白い地のボタン（道具の段の「引き直す」）。絵は字と同じ大きさ・同じ色。
pub fn icon_btn(kind: Icon, color: Hsla, label: impl Into<SharedString>, h: f32, r: f32, size: f32) -> Div {
    btn_box(h, r, size).text_color(color).child(icon(kind, size + 1., color)).child(label.into())
}

fn btn_box(h: f32, r: f32, size: f32) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(u(4.))
        .h(u(h))
        .rounded(u(r))
        .border_1()
        .border_color(hex(pal::LINE))
        .bg(hex(pal::SURFACE))
        .text_size(u(size))
        .font_weight(FontWeight::BOLD)
        .whitespace_nowrap()
        .hover(|s| s.border_color(hex(pal::H_INPUT)).text_color(hex(pal::H_INPUT)))
}

/// 部品を AnyElement に（並べる物の型をそろえる）。
pub fn any(e: impl IntoElement) -> AnyElement {
    e.into_any_element()
}

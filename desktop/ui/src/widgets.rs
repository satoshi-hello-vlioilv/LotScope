//! 画面の共通の部品（色の作り・字の幅・影・小さな絵・札・字を置く所）。見出し帯・ダッシュボード・パネルが同じ物を使う
//! （同じ物は同じ形・同じ色）。

use crate::theme::{fs, pal, u, ui_font};
use gpui::prelude::*;
use gpui::{
    anchored, canvas, deferred, div, point, px, rgb, size, Anchor, AnchoredPositionMode, AnyElement, App, Bounds, BoxShadow, Div, Entity,
    FontWeight, Hsla, PathBuilder, Pixels, SharedString, Window,
};
use gpui_component::input::{Input, InputState};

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

/// 落とす影を CSS の box-shadow（横 縦 ぼかし 色）と同じ数で。GPUI の blur_radius は標準偏差そのもの、CSS のぼかしは標準偏差の 2 倍なので半分にする
/// （CSS の数をそのまま渡すと 2 倍に広がり、面の下の札まで灰色に染めた。版 3.193.0）。
pub fn drop_shadow(x: f32, y: f32, blur: f32, color: Hsla) -> BoxShadow {
    BoxShadow { color, offset: point(px(x), px(y)), blur_radius: px(blur / 2.), spread_radius: px(0.), inset: false }
}

/// 小さな影（CSS の --shadow-sm: 0 1px 3px rgba(20,40,55,.06)）。
pub fn shadow_sm() -> Vec<BoxShadow> {
    vec![drop_shadow(0., 1., 3., alpha(0x142837, 0.06))]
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
    /// チェックの印（✓）と、途中の印（―。グループの一部を選んだ）
    Check,
    Dash,
    /// 置き場の印（shared.js の TPA.scope の icon: 自分だけ〈人〉・全員（共有）〈2 人〉・全員の既定〈鍵〉）
    Me,
    All,
    Lock,
    /// 右クリックのメニューの印のうち、字体で形・色が替わる物（今の画面は字の 🖼 ⤓ 🗑 📋。GPUI は色の絵文字の字体
    /// 〈Noto Color Emoji〉で描き、⤓ は字が無く点になる）を、ほかの印と同じ灰の線の絵にする: 画像（額）・保存（下矢印と台）・消す（ごみ箱）・貼り付け（板）
    Image,
    Save,
    Trash,
    Clip,
    /// 編集の絵（dashboard.js の IC_EDIT・IC_COPY・IC_TRASH・IC_UNDO）: 組む（鉛筆）・複製（重なった 2 枚）・消す（ごみ箱）・元に戻す（戻る矢印）
    Pen,
    Copy,
    Bin,
    Undo,
    /// 並べ方（dashboard.js の flowIcon）: 1 画面に収める（枠に 2 本の線）・縦に並べる（縦長の枠に下矢印）
    Fit,
    Scroll,
}

/// メニューの印の字を線の絵に替える（字体で形が替わる字だけ。ほかの字〈↻ ⧩ ✎ など〉はそのまま字で描く）。
pub fn glyph_icon(glyph: &str) -> Option<Icon> {
    Some(match glyph {
        "🖼" => Icon::Image,
        "⤓" => Icon::Save,
        "🗑" => Icon::Trash,
        "📋" => Icon::Clip,
        _ => return None,
    })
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
        Icon::Check => vec![Open(&[(3.5, 8.5), (6.5, 11.5), (12.5, 4.5)])],
        Icon::Dash => vec![Open(&[(4., 8.), (12., 8.)])],
        Icon::Me => vec![Arc(8., 4., 3., 3., 0., TAU), Arc(8., 15., 6., 5., PI, TAU)],
        Icon::All => vec![
            Arc(5., 4.5, 2.5, 2.5, 0., TAU),
            Arc(11., 4.5, 2.5, 2.5, 0., TAU),
            Arc(5., 14., 4.5, 4., PI, TAU),
            Arc(11., 14., 4.5, 4., PI, TAU),
        ],
        Icon::Lock => vec![Rect(3., 7., 10., 8.), Open(&[(5., 7.), (5., 5.)]), Arc(8., 5., 3., 3., PI, TAU), Open(&[(11., 5.), (11., 7.)])],
        Icon::Image => {
            vec![Rect(2., 3., 12., 10.), Open(&[(2., 12.), (6., 8.), (9., 11.), (11., 9.), (14., 12.)]), Arc(10.5, 6., 1.2, 1.2, 0., TAU)]
        }
        Icon::Save => vec![Open(&[(8., 2.), (8., 10.)]), Open(&[(4.5, 6.5), (8., 10.), (11.5, 6.5)]), Open(&[(3., 13.5), (13., 13.5)])],
        Icon::Trash => vec![
            Open(&[(2.5, 4.), (13.5, 4.)]),
            Open(&[(6., 4.), (6., 2.5), (10., 2.5), (10., 4.)]),
            Shut(&[(4., 4.), (5., 14.), (11., 14.), (12., 4.)]),
            Open(&[(7., 6.5), (7., 11.5)]),
            Open(&[(9., 6.5), (9., 11.5)]),
        ],
        Icon::Clip => vec![Rect(3., 3., 10., 11.), Rect(6., 1.5, 4., 3.), Open(&[(5.5, 8.), (10.5, 8.)]), Open(&[(5.5, 10.5), (9., 10.5)])],
        Icon::Pen => vec![Shut(&[(3., 13.), (3.7, 9.8), (11.2, 2.3), (13.7, 4.8), (6.2, 12.3)]), Open(&[(9.8, 3.7), (12.3, 6.2)])],
        Icon::Copy => vec![Rect(5.5, 5.5, 8., 8.), Open(&[(3., 10.5), (3., 4.5), (3.4, 3.4), (4.5, 3.), (10.5, 3.)])],
        Icon::Bin => vec![
            Open(&[(3., 4.5), (13., 4.5)]),
            Open(&[(6.2, 4.5), (6.2, 3.), (9.8, 3.), (9.8, 4.5)]),
            Open(&[(4.4, 4.5), (5., 13.), (11., 13.), (11.6, 4.5)]),
            Open(&[(7., 7.), (7., 11.)]),
            Open(&[(9., 7.), (9., 11.)]),
        ],
        Icon::Undo => vec![
            Open(&[(5.5, 6.5), (10., 6.5)]),
            Arc(10., 9.5, 3., 3., -PI / 2., PI / 2.),
            Open(&[(10., 12.5), (6.5, 12.5)]),
            Open(&[(7.5, 4.5), (5.5, 6.5), (7.5, 8.5)]),
        ],
        Icon::Fit => vec![Rect(2., 3., 12., 10.), Open(&[(5., 6.), (11., 6.)]), Open(&[(5., 9.), (11., 9.)])],
        Icon::Scroll => vec![Rect(3., 1.5, 10., 13.), Open(&[(8., 5.), (8., 11.)]), Open(&[(6., 9.), (8., 11.), (10., 9.)])],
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
        Icon::Check | Icon::Dash => 2.4,
        Icon::Me | Icon::All | Icon::Lock | Icon::Fit | Icon::Scroll => 1.4,
        Icon::Image | Icon::Save | Icon::Trash | Icon::Clip | Icon::Pen | Icon::Copy | Icon::Bin | Icon::Undo => 1.5,
        _ => 1.9,
    };
    canvas(
        |_, _, _| {},
        move |b, _, window, _| {
            // 置いた大きさから（縮めて見せる所では枠と一緒に縮む）
            let k = f32::from(b.size.width) / 16.;
            let o = b.origin;
            let p = |x: f32, y: f32| point(o.x + px(x * k), o.y + px(y * k));
            let mut line = PathBuilder::stroke(px(width * k.max(0.8 * crate::theme::zoom())));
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

/// SVG の道の 1 区切り（絶対の座標。円弧は半径・傾き・大きい弧か・右回りか・終わり）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Seg {
    Move(f32, f32),
    Line(f32, f32),
    Cubic((f32, f32), (f32, f32), (f32, f32)),
    Arc { r: (f32, f32), rot: f32, large: bool, sweep: bool, to: (f32, f32) },
    Close,
}

/// SVG の道の字（M・L・H・V・C・S・A・Z と小文字の相対。続く数の組は同じ命令の繰り返し〈M の後は L〉）を区切りに読む。
/// 読めない字が来たら、そこまでの区切りを返す（形の絵は登録の字だけなので、壊れた字は試験が止める: svg_path_read）。
pub fn svg_path(d: &str) -> Vec<Seg> {
    svg_path_read(d).0
}

/// 区切りと、読み終えた字の数（全部読めたら d の長さ）。
pub fn svg_path_read(d: &str) -> (Vec<Seg>, usize) {
    let b = d.as_bytes();
    let mut i = 0;
    let skip = |i: &mut usize| {
        while *i < b.len() && (b[*i] == b' ' || b[*i] == b',') {
            *i += 1;
        }
    };
    let num = |i: &mut usize| -> Option<f32> {
        skip(i);
        let st = *i;
        if *i < b.len() && (b[*i] == b'-' || b[*i] == b'+') {
            *i += 1;
        }
        let mut dot = false;
        while *i < b.len() && (b[*i].is_ascii_digit() || (b[*i] == b'.' && !dot)) {
            dot |= b[*i] == b'.';
            *i += 1;
        }
        d.get(st..*i).and_then(|t| t.parse().ok())
    };
    let flag = |i: &mut usize| -> Option<bool> {
        skip(i);
        let f = matches!(b.get(*i), Some(b'0' | b'1')).then(|| b[*i] == b'1');
        *i += usize::from(f.is_some());
        f
    };
    let (mut out, mut cur, mut start, mut ctl) = (Vec::new(), (0., 0.), (0., 0.), None::<(f32, f32)>);
    let (mut cmd, mut done) = (b'M', 0);
    loop {
        skip(&mut i);
        if i >= b.len() {
            break;
        }
        if b[i].is_ascii_alphabetic() {
            cmd = b[i];
            i += 1;
            if cmd.eq_ignore_ascii_case(&b'Z') {
                out.push(Seg::Close);
                cur = start;
                ctl = None;
                done = i;
                continue;
            }
        }
        let rel = cmd.is_ascii_lowercase();
        let at = |x: f32, y: f32, cur: (f32, f32)| if rel { (cur.0 + x, cur.1 + y) } else { (x, y) };
        let pt = |i: &mut usize| Some((num(i)?, num(i)?));
        let seg = match cmd.to_ascii_uppercase() {
            b'M' | b'L' => {
                let Some((x, y)) = pt(&mut i) else { break };
                cur = at(x, y, cur);
                ctl = None;
                if cmd.eq_ignore_ascii_case(&b'M') {
                    start = cur;
                    cmd = if rel { b'l' } else { b'L' };
                    Seg::Move(cur.0, cur.1)
                } else {
                    Seg::Line(cur.0, cur.1)
                }
            }
            b'H' | b'V' => {
                let Some(v) = num(&mut i) else { break };
                let h = cmd.eq_ignore_ascii_case(&b'H');
                cur = match (h, rel) {
                    (true, true) => (cur.0 + v, cur.1),
                    (true, false) => (v, cur.1),
                    (false, true) => (cur.0, cur.1 + v),
                    (false, false) => (cur.0, v),
                };
                ctl = None;
                Seg::Line(cur.0, cur.1)
            }
            b'C' | b'S' => {
                let c1 = if cmd.eq_ignore_ascii_case(&b'S') {
                    ctl.map_or(cur, |c| (2. * cur.0 - c.0, 2. * cur.1 - c.1))
                } else {
                    let Some((x, y)) = pt(&mut i) else { break };
                    at(x, y, cur)
                };
                let (Some(c2), Some(to)) = (pt(&mut i), pt(&mut i)) else { break };
                let (c2, to) = (at(c2.0, c2.1, cur), at(to.0, to.1, cur));
                cur = to;
                ctl = Some(c2);
                Seg::Cubic(c1, c2, to)
            }
            b'A' => {
                let (Some(rx), Some(ry), Some(rot), Some(large), Some(sweep), Some((x, y))) =
                    (num(&mut i), num(&mut i), num(&mut i), flag(&mut i), flag(&mut i), pt(&mut i))
                else {
                    break;
                };
                cur = at(x, y, cur);
                ctl = None;
                Seg::Arc { r: (rx, ry), rot, large, sweep, to: cur }
            }
            _ => break,
        };
        out.push(seg);
        done = i;
    }
    skip(&mut done);
    (out, done)
}

/// 形の絵（今の画面の .pv-ico: 20×20 の SVG の道を、線の太さ 1.7・端と角を丸めて描く）。d は model::visual の icon の字。
pub fn path_icon(d: &'static str, size: f32, color: Hsla) -> impl IntoElement {
    path_art(d, size, color, false)
}

/// 中を塗った絵（道は閉じておく）。
pub fn path_fill(d: &'static str, size: f32, color: Hsla) -> impl IntoElement {
    path_art(d, size, color, true)
}

fn path_art(d: &'static str, size: f32, color: Hsla, fill: bool) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |b, _, window, _| {
            let k = b.size.width.as_f32() / 20.;
            let o = b.origin;
            let p = |(x, y): (f32, f32)| point(o.x + px(x * k), o.y + px(y * k));
            let style = gpui::PathStyle::Stroke(gpui::StrokeOptions {
                line_width: 1.7 * k,
                line_cap: gpui::LineCap::Round,
                line_join: gpui::LineJoin::Round,
                ..Default::default()
            });
            let mut line = if fill { PathBuilder::fill() } else { PathBuilder::stroke(px(1.7 * k)).with_style(style) };
            for s in svg_path(d) {
                match s {
                    Seg::Move(x, y) => line.move_to(p((x, y))),
                    Seg::Line(x, y) => line.line_to(p((x, y))),
                    Seg::Cubic(a, c, to) => line.cubic_bezier_to(p(to), p(a), p(c)),
                    Seg::Arc { r, rot, large, sweep, to } => line.arc_to(p(r) - o, px(rot), large, sweep, p(to)),
                    Seg::Close => line.close(),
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

/// 回した字（今の画面の SVG の rotate(-90): 下から上へ読む軸の名前）の代わりに、1 字ずつ上から積む縦書きの字の並び。
/// GPUI の字は回せないので積む。回すと上を指す横の矢印は縦の矢印に、長音は縦の棒にし、空白は詰める（縦書きの決まり）。
pub fn stack_chars(t: &str) -> Vec<String> {
    t.chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| match c {
            '→' => '↑',
            '←' => '↓',
            'ー' | '－' | '-' => '｜',
            c => c,
        })
        .map(String::from)
        .collect()
}

/// stack_chars を縦に積んだ字の柱（1 字の高さ lh）。
pub fn stacked_text(t: &str, size: f32, lh: f32) -> Div {
    let mut col = div().flex().flex_col().items_center();
    for c in stack_chars(t) {
        col = col.child(div().h(u(lh)).flex().items_center().justify_center().text_size(u(size)).line_height(u(lh)).child(c));
    }
    col
}

#[cfg(test)]
mod stack_tests {
    use super::stack_chars;

    #[test]
    fn 回した字を縦に積む() {
        // 今の画面は「名前 →」を -90 度回すので、矢印は上を指す。空白は詰め、長音は縦の棒
        assert_eq!(stack_chars("出側板厚の平均 →").concat(), "出側板厚の平均↑");
        assert_eq!(stack_chars("ロール ← x").concat(), "ロ｜ル↓x");
        assert_eq!(stack_chars("").len(), 0);
    }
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

/// 平均の印「X̄」を含む字。上の線は、重ねる字（U+0304）の置き場が字体で外れて「X¯」に見えるので、前の字の上に線を引く。
pub fn barred(t: &str, ink: u32) -> Div {
    if !t.contains(crate::model::plot::BAR) {
        return line(t.to_string());
    }
    let mut d = div().flex();
    let mut rest = t;
    while let Some(i) = rest.find(crate::model::plot::BAR) {
        let at = rest[..i].char_indices().last().map_or(0, |x| x.0);
        let bar = div().absolute().top(u(2.5)).left(u(0.5)).right(u(0.5)).h(u(1.2)).bg(hex(ink));
        d = d.child(rest[..at].to_string()).child(div().relative().child(rest[at..i].to_string()).child(bar));
        rest = &rest[i + crate::model::plot::BAR.len_utf8()..];
    }
    d.child(rest.to_string())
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

/// 傾けた字（今の画面の xText: translate(x + 3, baseline - 8) rotate(-deg)・text-anchor end）。札の右の端を目盛りの右上に置き、
/// 左下へ読む。GPUI は字を回せないので、字を SVG の text にして描く（SVG の字の係はシステムの字体を読む。字体は画面と同じ）。
/// 色は SVG の形に塗る 1 色。箱の大きさは字数×字の大きさで多めに取る（はみ出しても描く所は箱の中だけ）。
pub fn rot_text(t: &str, x: f32, baseline: f32, deg: u16, size: f32, color: Hsla) -> gpui::AnyElement {
    let (ax, ay) = (x + 3., baseline - 8.);
    let len = t.chars().count().max(1) as f32 * size + 8.;
    let (left, top) = (ax - len, ay - size - 4.);
    let (bw, bh) = (len + size + 8., len + size + 8.);
    let esc = t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{bw}" height="{bh}" viewBox="0 0 {bw} {bh}"><text transform="translate({tx},{ty}) rotate(-{deg})" text-anchor="end" font-family="{font}" font-size="{size}" fill="#000">{esc}</text></svg>"##,
        tx = ax - left,
        ty = ay - top,
        font = crate::theme::ui_font(),
    );
    let key: SharedString = format!("ls-rot:{svg}").into();
    div()
        .absolute()
        .left(u(left))
        .top(u(top))
        .w(u(bw))
        .h(u(bh))
        .child(
            gpui::canvas(
                |_, _, _| {},
                move |b, _, window, cx| {
                    let _ = window.paint_svg(b, key.clone(), Some(svg.as_bytes()), gpui::TransformationMatrix::unit(), color, cx);
                },
            )
            .size_full(),
        )
        .into_any_element()
}

/// 塗った四角（グラフの棒・線）。
pub fn rect(x: f32, y: f32, w: f32, h: f32, color: Hsla) -> Div {
    div().absolute().left(u(x)).top(u(y)).w(u(w.max(0.))).h(u(h.max(0.))).bg(color)
}

/// 丸い札（絞りの段の期間・設備の札。選んだ札は藍の地に白の字）。
pub fn chip(label: impl Into<SharedString>, on: bool) -> Div {
    chip_box(on).child(label.into())
}

/// 札の箱だけ（字に印を添えるとき）。
pub fn chip_box(on: bool) -> Div {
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
    if on {
        d.bg(hex(pal::H_INPUT)).border_color(hex(pal::H_INPUT)).text_color(hex(pal::ON_FILL))
    } else {
        d.bg(hex(pal::SURFACE))
            .border_color(hex(pal::LINE))
            .text_color(hex(pal::H_META))
            .hover(|s| s.border_color(hex(pal::H_INPUT)).text_color(hex(pal::H_INPUT)))
    }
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
/// 縮めて見せる所（theme::zoomed）: 置く・描く間も同じ縮めにする（canvas の中の u は、組んだ後に呼ばれる）
pub struct Zoomed {
    z: f32,
    el: AnyElement,
}

impl Zoomed {
    pub fn new(z: f32, el: impl IntoElement) -> Self {
        Zoomed { z, el: el.into_any_element() }
    }
}

impl gpui::Element for Zoomed {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<gpui::ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (gpui::LayoutId, ()) {
        (crate::theme::zoomed(self.z, || self.el.request_layout(window, cx)), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        crate::theme::zoomed(self.z, || self.el.prepaint(window, cx));
    }

    fn paint(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        crate::theme::zoomed(self.z, || self.el.paint(window, cx));
    }
}

pub fn any(e: impl IntoElement) -> AnyElement {
    e.into_any_element()
}

/// 浮かぶ面の枠（.db-pop: 白い面・枠 --pop-line・角丸 10・影 0 10px 28px・余白 10 12・中は縦に間 8・字 13）。w は面の幅。
pub fn pop_box(w: f32) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(u(8.))
        .w(u(w))
        .px(u(12.))
        .py(u(10.))
        .bg(hex(pal::SURFACE))
        .border_1()
        .border_color(hex(pal::POP_LINE))
        .rounded(u(10.))
        .shadow(vec![drop_shadow(0., 10., 28., alpha(0x0c2230, 0.22))])
        .text_size(u(13.))
        .text_color(hex(pal::INK))
}

/// 面の見出し（.db-pophead: 太字 14 と、薄い 12 の説明）。
pub fn pop_head(title: impl Into<SharedString>, note: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .flex_col()
        .child(div().text_size(u(14.)).font_weight(FontWeight::BOLD).child(title.into()))
        .child(div().text_size(u(12.)).line_height(u(12. * 1.45)).text_color(hex(pal::MUTED)).child(note.into()))
}

/// 面の下のボタンの段（.db-popacts: 上の細い線・間 6）。
pub fn pop_acts() -> Div {
    div().flex().flex_wrap().items_center().gap(u(6.)).pt(u(8.)).border_t_1().border_color(hex(pal::LINE_SOFT))
}

/// チェック（13 の四角。選ぶと藍の地に白い ✓・途中は白い ―。off は選べない形〈灰色。ブラウザーの disabled と同じ〉）。
pub fn checkbox(on: bool, mixed: bool, off: bool) -> Div {
    checkbox_in(on, mixed, off, pal::H_INPUT, 13.)
}

/// 色と大きさを決めたチェック（今の画面の accent-color と width。値で絞る部品は藍緑の 15）。
pub fn checkbox_in(on: bool, mixed: bool, off: bool, color: u32, size: f32) -> Div {
    let d = div().flex().flex_none().items_center().justify_center().size(u(size)).rounded(u(3.)).border_1();
    let fill = if off { 0xababab } else { color };
    if on || mixed {
        d.bg(hex(fill)).border_color(hex(fill)).child(icon(if mixed { Icon::Dash } else { Icon::Check }, size - 2., hex(pal::ON_FILL)))
    } else {
        d.bg(hex(if off { 0xf5f5f5 } else { pal::SURFACE })).border_color(hex(if off { 0xc4c4c4 } else { 0x767676 }))
    }
}

/// 打つ欄（.db-field input・.ds-calin input: 枠 --edit-line・地 --edit-field・角 7）。中は gpui-component の入力欄
/// （日本語の IME・選び・コピー・貼り付け）で、その見た目は使わず、枠と地はここで描く（打つ欄はどこでも同じ形）。
/// 選ぶ面の中の打つ欄（.vf-embed input・.df-num: 枠 --line・白・角 6。書き換える所の琥珀の欄と分ける）。
/// 面の中の白い打つ欄（値で絞る・明細の検索など）。焦点は藍の枠と外へ 3px の淡い藍の輪（組む所の琥珀の焦点と同じ形で、面の調子に合わせた色。
/// 今の画面は Chromium の既定の黒い太い輪で、面の淡い調子から浮いていた〈採点 2026-12-gpui-g2c-cond〉）。
pub fn plain_field(state: &Entity<InputState>, h: f32, size: f32, focused: bool) -> Div {
    let d = field_box(state, h, size, false).bg(hex(pal::SURFACE)).rounded(u(6.)).border_color(hex(pal::LINE));
    if focused {
        ringed(d, pal::H_INPUT)
    } else {
        d
    }
}

/// 横に並ぶ選びの 1 つ（n 個のうちの i 番目）。
pub fn seg_part((i, n): (usize, usize), on: bool) -> Div {
    let b = div().flex().items_center().h(u(26.)).px(u(9.)).border_1().text_size(u(12.)).cursor_pointer();
    let b = b.when(i > 0, |b| b.ml(px(-1.))).when(i == 0, |b| b.rounded_l(u(7.))).when(i + 1 == n, |b| b.rounded_r(u(7.)));
    if on {
        b.bg(hex(pal::INPUT_SOFT)).border_color(hex(pal::H_INPUT)).text_color(hex(pal::H_INPUT)).font_weight(FontWeight::EXTRA_BOLD)
    } else {
        b.bg(hex(pal::SURFACE)).border_color(hex(pal::LINE)).hover(|s| s.bg(hex(pal::SURFACE_4)))
    }
}

/// 虫眼鏡（検索の欄とロット番号の横）
pub const LENS: &str = "M13.9 8.5A5.4 5.4 0 1 1 3.1 8.5A5.4 5.4 0 1 1 13.9 8.5M12.6 12.6L17.5 17.5";

/// 検索の欄（左に虫眼鏡。字があるときだけ、右の端に消す ×）。white: 表を直す欄と並ばない所の白い地。
pub fn find_field(state: &Entity<InputState>, (h, size): (f32, f32), focused: bool, white: bool) -> Div {
    let d = if white {
        let d = field_box(state, h, size, true).bg(hex(pal::SURFACE)).border_color(hex(pal::LINE));
        if focused {
            ringed(d, pal::H_INPUT)
        } else {
            d
        }
    } else {
        edit_field(state, h, size, focused, true)
    };
    let lens = div().absolute().left(u(9.)).top(u(h / 2. - 9.)).size(u(16.)).child(path_icon(LENS, 16., hex(pal::MUTED)));
    d.relative().pl(u(30.)).child(lens)
}

/// \u{1} で囲んだ所を太くした文。
pub fn rich(t: &str) -> gpui::StyledText {
    let (mut all, mut marks) = (String::new(), vec![]);
    for (i, p) in t.split('\u{1}').enumerate() {
        let from = all.len();
        all.push_str(p);
        if i % 2 == 1 {
            marks.push((from..all.len(), gpui::HighlightStyle { font_weight: Some(FontWeight::EXTRA_BOLD), ..Default::default() }));
        }
    }
    gpui::StyledText::new(all).with_highlights(marks)
}

/// 焦点の輪（枠と、外へ 3px の薄い色）。
pub fn ringed(d: Div, color: u32) -> Div {
    d.border_color(hex(color)).shadow(vec![BoxShadow {
        color: alpha(color, 0.18),
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: u(3.),
        inset: false,
    }])
}

pub fn text_field(state: &Entity<InputState>, h: f32, size: f32, focused: bool) -> Div {
    edit_field(state, h, size, focused, false)
}

/// 組む所の打つ欄（今の画面の .in:focus と同じ琥珀の焦点: 枠 --edit-focus・外へ 3px の --focus-ring）。
/// clean は、字があるときに消す × を出すか（今の画面の type=search の欄）。
pub fn edit_field(state: &Entity<InputState>, h: f32, size: f32, focused: bool, clean: bool) -> Div {
    let d = field_box(state, h, size, clean);
    if !focused {
        return d;
    }
    d.border_color(hex(pal::EDIT_FOCUS)).shadow(vec![BoxShadow {
        color: alpha(pal::EDIT_FOCUS, 0.22),
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: u(3.),
        inset: false,
    }])
}

/// 打つ欄の箱（琥珀の淡い地と枠・字の大きさ。中に Input）。
fn field_box(state: &Entity<InputState>, h: f32, size: f32, clean: bool) -> Div {
    div()
        .flex()
        .items_center()
        .h(u(h))
        .px(u(8.))
        .border_1()
        .border_color(hex(pal::EDIT_LINE))
        .rounded(u(7.))
        .bg(hex(pal::EDIT_FIELD))
        .text_size(u(size))
        .text_color(hex(pal::INK))
        // Input は自分の左右の余白（10px）と字の大きさ（text_sm）を持つので、外の枠の余白と字の大きさだけにする（今の画面の input の padding と font-size）。
        // 行の高さは字の大きさから決める（部品の決まった高さだと、等幅の字の下の端〈q・_〉が切れる）
        .child(Input::new(state).appearance(false).cleanable(clean).w_full().px_0().text_size(u(size)).line_height(u(size * 1.6)))
}

/// 丸の選び（ラジオ。13 の丸・選んでいると藍の丸に白い点。off は押せない灰色）。
pub fn radio(on: bool, off: bool) -> Div {
    radio_in(on, off, pal::H_INPUT)
}

/// 選びの丸（入れたときの色を決める。一覧の面は緑）。
pub fn radio_in(on: bool, off: bool, ink: u32) -> Div {
    let d = div().flex().flex_none().items_center().justify_center().size(u(13.)).rounded(u(999.)).border_1();
    if on {
        let fill = if off { 0xababab } else { ink };
        d.bg(hex(fill)).border_color(hex(fill)).child(div().size(u(5.)).rounded(u(999.)).bg(hex(pal::ON_FILL)))
    } else {
        d.bg(hex(if off { 0xf5f5f5 } else { pal::SURFACE })).border_color(hex(if off { 0xc4c4c4 } else { 0x767676 }))
    }
}

/// 切り替えの札（.ds-switch: 36×20 の丸薬。入れると藍で丸が右）。
pub fn switch(on: bool) -> Div {
    switch_in(on, pal::H_INPUT)
}

/// 切り替えの札（入れたときの色を決める）。
pub fn switch_in(on: bool, ink: u32) -> Div {
    div()
        .relative()
        .flex_none()
        .w(u(36.))
        .h(u(20.))
        .rounded(u(999.))
        .bg(hex(if on { ink } else { 0xa9b4bd }))
        .child(div().absolute().top(u(2.)).left(u(if on { 18. } else { 2. })).size(u(16.)).rounded(u(999.)).bg(hex(0xffffff)))
}

/// 主のボタン（.btn-primary: 橙の地）と、控えめなボタン（.btn-ghost: 白い地・枠）・字だけの押せる言葉（.df-link: 藍の下線）。
pub fn primary_btn(label: impl Into<SharedString>) -> Div {
    primary_shape(label).bg(hex(pal::ACCENT)).text_color(hex(pal::ACCENT_INK)).hover(|s| s.bg(hex(0xd69720)))
}

/// 一覧の行・帯の中の、いま勧める手のボタン（青の塗り。橙の主のボタンは頁に 1 つだけにする）。
pub fn blue_btn(label: impl Into<SharedString>) -> Div {
    primary_shape(label).bg(hex(pal::H_INPUT)).text_color(hex(pal::ON_FILL)).hover(|s| s.bg(hex(0x34557b)))
}

/// 消す・戻せない手のボタン（.btn-danger: 赤の地に白い字）。
pub fn danger_btn(label: impl Into<SharedString>) -> Div {
    primary_shape(label).bg(hex(pal::DANGER)).text_color(hex(pal::ON_FILL)).hover(|s| s.bg(hex(0xa52f21)))
}

/// 押せない主のボタン（.btn-primary:disabled: 形は同じで、地を抜いて静かに。指を置いても変わらない）。
pub fn primary_btn_off(label: impl Into<SharedString>) -> Div {
    primary_shape(label).border_1().border_color(hex(pal::LINE_SOFT)).bg(hex(pal::SURFACE_4)).text_color(hex(pal::MUTED))
}

fn primary_shape(label: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .h(u(30.))
        .px(u(14.))
        .rounded(u(8.))
        .text_size(u(fs::SM))
        .font_weight(FontWeight::BOLD)
        .child(label.into())
}

fn ghost(label: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .h(u(30.))
        .px(u(13.))
        .rounded(u(8.))
        .border_1()
        .border_color(hex(pal::LINE))
        .text_size(u(fs::SM))
        .font_weight(FontWeight::BOLD)
        .child(label.into())
}

/// 押せないときの ghost_btn（淡い灰の地に、読める濃さの字。薄めると字が読めなくなる）。
pub fn ghost_off(label: impl Into<SharedString>) -> Div {
    // 枠と太字は押せるボタンだけに（押せる隣のボタンより目立たせない）
    ghost(label).border_color(hex(pal::PLAIN_SOFT)).bg(hex(pal::PLAIN_SOFT)).font_weight(FontWeight::NORMAL).text_color(hex(pal::DISABLED))
}

/// 地の白い、枠だけのボタン。
pub fn ghost_btn(label: impl Into<SharedString>) -> Div {
    ghost(label).bg(hex(pal::SURFACE)).text_color(hex(pal::H_META)).hover(|s| s.bg(hex(pal::SURFACE_4)).border_color(hex(0xc7d2da)))
}

pub fn link_btn(label: impl Into<SharedString>) -> Div {
    div().flex_none().text_size(u(12.5)).text_color(hex(pal::H_INPUT)).underline().child(label.into())
}

/// 選ぶ欄（.df-sel: 高さ 30・枠・白・角丸 7・字 13・右に ▾）。開いているとき（open）は枠を藍緑にし、選びの並びは呼ぶ側が欄のすぐ下に出す
/// （今の画面の select の一覧の代わり。面の中で伸びる形にして、面の外へはみ出さない）。
pub fn select_box(label: impl Into<SharedString>, open: bool) -> Div {
    div()
        .flex()
        .items_center()
        .gap(u(6.))
        .h(u(30.))
        .px(u(8.))
        .min_w_0()
        .rounded(u(7.))
        .border_1()
        .border_color(hex(if open { pal::H_XFER } else { pal::LINE }))
        .bg(hex(pal::SURFACE))
        .text_size(u(13.))
        .text_color(hex(pal::INK))
        .hover(|s| s.border_color(hex(0xb6c6d2)))
        .child(line(label.into()).flex_1())
        .child(div().flex_none().text_size(u(10.)).text_color(hex(pal::MUTED)).child(if open { "▴" } else { "▾" }))
}

/// 上の端に色の線がある箱（確かめの窓・使用を止められたときの覆い）。線は角の丸みに沿う。
pub fn topped(color: u32) -> Div {
    div().rounded(u(12.)).border_t(u(4.)).border_color(hex(color)).bg(hex(pal::SURFACE)).text_color(hex(pal::INK))
}

/// 選びの並びの箱（枠・角丸 7・影・中を送る）。
pub fn select_list() -> Div {
    div().flex().flex_col().py(u(4.)).rounded(u(7.)).border_1().border_color(hex(pal::LINE)).bg(hex(pal::SURFACE)).shadow(shadow_sm())
}

/// 欄の下の端 under から窓の下までのうち、題や探す欄（used）を除いた残りに、選びの行（select_opt）を切らずに入れる高さ。
pub fn rows_high(window: &Window, under: f32, used: f32) -> f32 {
    let dpi = window.scale_factor() * crate::theme::zoom();
    let row = (26. * dpi).floor() / dpi;
    let room = (window.viewport_size().height.as_f32() - under) / crate::theme::zoom() - used;
    (room / row).floor().max(5.) * row
}

/// 長い並び: high まで伸ばし、入り切らなければ右にいつも送り棒を出す（続きがあるのが、送る前から見える）。
pub fn long_list(list: gpui::Stateful<Div>, scroll: &gpui::ScrollHandle, high: f32) -> Div {
    use gpui_component::scroll::{Scrollbar, ScrollbarMode};
    let bar = Scrollbar::vertical(scroll).id("long-list").mode(ScrollbarMode::Always).styles(|s| {
        s.track(|t| t.width(u(10.)).bg(hex(pal::SURFACE_4)).border_color(hex(pal::SURFACE_4)))
            .thumb(|t| t.width(u(6.)).bg(hex(pal::FAINT)))
            .thumb_hover(|t| t.width(u(6.)).bg(hex(pal::MUTED)))
            .thumb_active(|t| t.width(u(6.)).bg(hex(pal::MUTED)))
    });
    let list = list.max_h(u(high)).pr(u(10.)).overflow_y_scroll().track_scroll(scroll);
    div().relative().flex().flex_col().child(list).child(div().absolute().inset_0().child(bar))
}

/// 選びの並びを、欄（高さ h）のすぐ下に浮かべる。下に入らなければ欄の上へ出す（欄を覆うと、開いた所の指の下に選びが来て、
/// 続けて押すと違う物を選ぶ）。欄の左下・2 下の、大きさの無い箱の子に置く。
pub fn drop_list(h: f32, list: impl IntoElement, priority: usize) -> AnyElement {
    drop_at(h, list, priority, false)
}

/// 右の端を欄の右の端にそろえて浮かべる（欄の右下の、大きさの無い箱の子に置く）。
pub fn drop_right(h: f32, list: impl IntoElement, priority: usize) -> AnyElement {
    drop_at(h, list, priority, true)
}

fn drop_at(h: f32, list: impl IntoElement, priority: usize, right: bool) -> AnyElement {
    let field = Bounds::new(point(px(0.), u(-h - 2.)), size(px(1.), u(h)));
    deferred(
        anchored()
            .position_mode(AnchoredPositionMode::Local)
            .attach(field, if right { Anchor::BottomRight } else { Anchor::BottomLeft })
            .anchor(if right { Anchor::TopRight } else { Anchor::TopLeft })
            .offset(point(px(0.), u(2.)))
            .snap_to_window_with_margin(px(8.))
            .child(list),
    )
    .with_priority(priority)
    .into_any_element()
}

/// 右の端と上の端（窓の中の位置）を決めて浮かべる（開いたボタンの幅が変わっても動かない）。
pub fn drop_from(at: (f32, f32), list: impl IntoElement, priority: usize) -> AnyElement {
    let at = point(u(at.0), u(at.1 + 2.));
    deferred(anchored().position(at).anchor(Anchor::TopRight).snap_to_window_with_margin(px(8.)).child(list))
        .with_priority(priority)
        .into_any_element()
}

/// 選びの 1 行（いま選んでいる物は藍緑の地と ✓）。
pub fn select_opt(label: impl Into<SharedString>, on: bool) -> Div {
    let d = div().flex().items_center().gap(u(6.)).min_h(u(26.)).px(u(10.)).text_size(u(13.)).hover(|s| s.bg(hex(pal::LL_PALE)));
    let d = if on {
        d.bg(hex(pal::LL_PALE)).text_color(hex(pal::LL_TEAL_DARK)).font_weight(FontWeight::BOLD)
    } else {
        d.text_color(hex(pal::INK))
    };
    d.child(div().flex_none().w(u(12.)).child(if on { "✓" } else { "" })).child(line(label.into()).flex_1())
}

/// 項を足す・外す札（.fb-add は破線・.fb-x は実線）。
pub fn dashed(t: &str, add: bool) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .h(u(26.))
        .px(u(if add { 8. } else { 6. }))
        .rounded(u(6.))
        .border_1()
        .when(add, |d| d.border_dashed())
        .border_color(hex(0xb9c9d6))
        .bg(hex(pal::SURFACE))
        .text_size(u(12.))
        .text_color(hex(if add { pal::H_INPUT } else { pal::MUTED }))
        .hover(|s| s.border_color(hex(pal::H_INPUT)))
        .child(t.to_string())
}

/// 選ぶ物が決まっていない並びの 1 つ（印の場所を空けない）。
pub fn pick_opt(label: impl Into<SharedString>) -> Div {
    let d = div().flex().items_center().gap(u(6.)).min_h(u(26.)).px(u(10.)).text_size(u(13.)).text_color(hex(pal::INK));
    d.hover(|s| s.bg(hex(pal::LL_PALE))).child(line(label.into()).flex_1())
}

/// 式の列の札（作った列は紫の fx・元の列を作り替えた列は琥珀の 替。くわしくは説明で言う）。
pub fn fx_tag(over: bool) -> Div {
    let (ink, bg) = if over { (pal::AMBER_INK, pal::AMBER_SOFT) } else { (0x5b3fa3, 0xf0ebfa) };
    let d = div().flex().flex_none().items_center().justify_center().h(u(15.)).w(u(18.)).rounded(u(4.)).bg(hex(bg));
    d.text_size(u(11.)).line_height(u(15.)).font_weight(FontWeight::BOLD).text_color(hex(ink)).child(if over { "替" } else { "fx" })
}

/// 選びの段の見出し（optgroup）。
pub fn select_group(label: impl Into<SharedString>) -> Div {
    div().px(u(10.)).pt(u(6.)).pb(u(2.)).text_size(u(11.5)).font_weight(FontWeight::BOLD).text_color(hex(pal::MUTED)).child(label.into())
}

#[cfg(test)]
mod shadow_tests {
    use super::*;

    /// 影のぼかしは CSS の数で渡す。GPUI は標準偏差で描くので半分（そのまま渡すと 2 倍に広がる）
    #[test]
    fn a_shadow_spreads_as_in_css() {
        let s = drop_shadow(0., 10., 28., hex(0));
        assert_eq!((s.blur_radius, s.offset.y, s.spread_radius), (px(14.), px(10.), px(0.)));
    }
}

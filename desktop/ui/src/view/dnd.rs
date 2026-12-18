//! 札を引いて置く部品（段 G2c-2b-3・版 3.175.0）。組む所（`view::dash::compose`）と明細（`view::drill`）が同じ形で使う
//! （今の画面の static/js/pivot-dnd.js の attach）。動かす決まりは `model::dnd`。
//!
//! - 引ける物: 枠の中の札（印 `{頭}-chip=役:番号`）と、カラムの欄の札（置ける役）。押して 5px 動かすと引き始める（押しただけでは何も起きない）
//! - 置ける所: 枠（印 `{頭}-slot=役`）。置ける枠は淡い青・指の下の枠は藍緑の実線・置けない枠は淡く。札の間に差し込む線（場所を取らない）
//! - カラムの欄（印 `{頭}-trash`）へ札を戻すと外す（赤い点線）。Esc でやめる
//! - 指の位置は描いた置き場の控え（`probe::Probes`）から読む（窓の座標）。指の動きと放すは、窓のどこでも受ける
//!   （組む所の面・明細の窓は下の物への指を遮る〈occlude〉ので、根の要素の on_mouse_move では届かない）

use crate::model::dnd::{self, Role, Src, To};
use crate::probe::{Probes, Row};
use crate::theme::{fs, pal, u};
use crate::widgets::hex;
use gpui::prelude::*;
use gpui::{
    canvas, div, point, px, App, Bounds, DispatchPhase, Div, FontWeight, MouseButton, MouseMoveEvent, MouseUpEvent, Pixels, Window,
};

/// 置ける枠の淡い青（.is-drop-ok）・指の下の藍緑（.is-drop-on。--ll-teal-dark・--ll-pale）・外す所の赤（.is-trash-on）・カラムの札の浮かぶ地（.pv-fghost）。
const OK_LINE: u32 = 0x5f8fb3;
const OK_BG: u32 = 0xeef5fb;
pub const ON_LINE: u32 = 0x1f5f5b;
const ON_BG: u32 = 0xe5f3f1;
const TRASH_LINE: u32 = 0xc9564a;
const TRASH_BG: u32 = 0xfdf1ef;
const FIELD_GHOST: u32 = 0x41525f;
/// 引き始める指の動き（px。押しただけ・少しぶれた押下は引かない）。
const START: f32 = 5.;

/// 引いている物の状態。
#[derive(Clone, Debug, PartialEq)]
pub struct Drag {
    /// 印の頭（組む所は de・明細は dd）
    pub scope: &'static str,
    pub src: Src,
    /// 浮かぶ札の字と地の色
    pub label: String,
    pub color: u32,
    pub start: (f32, f32),
    pub at: (f32, f32),
    /// 5px 動いて引き始めたか
    pub on: bool,
    pub to: Option<To>,
    pub trash: bool,
    /// 描いている枠（役と札の数）
    pub slots: Vec<(Role, usize)>,
}

/// 枠の印（引いていない・置ける・指の下・置けない）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Off,
    Ok,
    On,
    No,
}

pub fn slot_name(scope: &str, r: Role) -> String {
    format!("{scope}-slot={}", r.key())
}
pub fn chip_name(scope: &str, r: Role, i: usize) -> String {
    format!("{scope}-chip={}:{i}", r.key())
}
pub fn trash_name(scope: &str) -> String {
    format!("{scope}-trash")
}

/// 描いた置き場のうち、指の下にあり見えている所（送る箱で切れた所は外す）。
fn under(p: &Probes, name: &str, x: f32, y: f32) -> Option<Bounds<Pixels>> {
    let b = *p.0.get(name)?;
    let at = point(px(x), px(y));
    (b.contains(&at) && p.1.get(name).is_none_or(|c| c.contains(&at))).then_some(b)
}

fn rect(b: &Bounds<Pixels>) -> (f32, f32, f32, f32) {
    (b.origin.x.as_f32(), b.origin.y.as_f32(), b.size.width.as_f32(), b.size.height.as_f32())
}

impl Drag {
    pub fn new(scope: &'static str, src: Src, label: String, color: u32, x: f32, y: f32, slots: Vec<(Role, usize)>) -> Self {
        Self { scope, src, label, color, start: (x, y), at: (x, y), on: false, to: None, trash: false, slots }
    }

    /// 指が動いた。→ 描き直しが要るか（引き始める前の小さな動きは要らない）。
    pub fn moved(&mut self, x: f32, y: f32, p: &Probes) -> bool {
        self.at = (x, y);
        if !self.on {
            if (x - self.start.0).hypot(y - self.start.1) < START {
                return false;
            }
            self.on = true;
        }
        (self.to, self.trash) = self.hit(p);
        true
    }

    /// 指の下の置く所（枠と差し込む番号）か、外す所。
    fn hit(&self, p: &Probes) -> (Option<To>, bool) {
        let (x, y) = self.at;
        for &(role, n) in &self.slots {
            if !self.src.role_ok(role) || under(p, &slot_name(self.scope, role), x, y).is_none() {
                continue;
            }
            let chips: Vec<_> = (0..n).filter_map(|i| p.0.get(&chip_name(self.scope, role, i)).map(rect)).collect();
            let dragging = match self.src {
                Src::Chip { role: r, i } if r == role => Some(i),
                _ => None,
            };
            return (Some(To { role, index: dnd::index_in(&chips, dragging, x, y) }), false);
        }
        let trash = matches!(self.src, Src::Chip { .. }) && under(p, &trash_name(self.scope), x, y).is_some();
        (None, trash)
    }

    /// 枠の印。
    pub fn mark(&self, role: Role) -> Mark {
        if !self.on {
            Mark::Off
        } else if self.to.is_some_and(|t| t.role == role) {
            Mark::On
        } else if self.src.role_ok(role) && self.slots.iter().any(|s| s.0 == role) {
            Mark::Ok
        } else {
            Mark::No
        }
    }

    /// 引いている元の札か（淡くする）。
    pub fn is_chip(&self, role: Role, i: usize) -> bool {
        self.on && self.src == Src::Chip { role, i }
    }

    /// 引いている元のカラムの札か。
    pub fn is_col(&self, key: &str) -> bool {
        self.on && matches!(&self.src, Src::Col { key: k, .. } if k == key)
    }

    pub fn trash_on(&self) -> bool {
        self.on && self.trash
    }

    /// 浮かぶ札と差し込む線（窓の座標。指の邪魔をしない）。引き始める前は無い。
    pub fn overlay(&self, p: &Probes) -> Option<Div> {
        if !self.on {
            return None;
        }
        let mut d = div().absolute().top_0().left_0().size_full();
        if let Some(to) = self.to {
            let slot = p.0.get(&slot_name(self.scope, to.role)).map(rect);
            let chips: Vec<_> = (0..self.slots.iter().find(|s| s.0 == to.role).map_or(0, |s| s.1))
                .filter_map(|i| p.0.get(&chip_name(self.scope, to.role, i)).map(rect))
                .collect();
            // 前の札の左か、後ろの札の右（今の画面の line）
            let at = match (chips.get(to.index), to.index.checked_sub(1).and_then(|k| chips.get(k))) {
                (Some(&(l, t, _, h)), _) => Some((l - 3., t, h)),
                (None, Some(&(l, t, w, h))) => Some((l + w + 1., t, h)),
                _ => slot.map(|(l, t, _, h)| (l + 4., t + 3., (h - 6.).max(20.))),
            };
            if let Some((x, t, h)) = at {
                d = d.child(
                    div()
                        .absolute()
                        .left(u(x.max(1.)))
                        .top(u(t))
                        .w(u(3.))
                        .h(u(h))
                        .rounded(u(2.))
                        .bg(hex(ON_LINE))
                        .border_1()
                        .border_color(hex(pal::SURFACE)),
                );
            }
        }
        let ghost = div()
            .absolute()
            .left(u(self.at.0 + 10.))
            .top(u(self.at.1 + 8.))
            .flex()
            .items_center()
            .h(u(26.))
            .px(u(10.))
            .max_w(u(280.))
            .rounded(u(999.))
            .bg(hex(self.color))
            .opacity(0.96)
            .shadow(crate::widgets::shadow_sm())
            .text_size(u(fs::SM))
            .font_weight(FontWeight::EXTRA_BOLD)
            .text_color(hex(pal::ON_FILL))
            .whitespace_nowrap()
            .child(self.label.clone());
        Some(d.child(ghost))
    }
}

/// 枠に印を付ける（置ける・指の下・置けない）。
pub fn slot_mark(d: Div, m: Mark) -> Div {
    match m {
        Mark::Off => d,
        Mark::Ok => d.border_color(hex(OK_LINE)).bg(hex(OK_BG)),
        Mark::On => {
            let mut d = d.border_color(hex(ON_LINE)).bg(hex(ON_BG));
            d.style().border_style = Some(gpui::BorderStyle::Solid);
            d
        }
        Mark::No => d.opacity(0.45),
    }
}

/// 外す所（カラムの欄）の印。
pub fn trash_mark(d: Div, on: bool) -> Div {
    if on {
        d.border(u(2.)).border_dashed().border_color(hex(TRASH_LINE)).bg(hex(TRASH_BG))
    } else {
        d
    }
}

/// 引いている元の札（淡く）。
pub fn src_mark(d: Div, on: bool) -> Div {
    if on {
        d.opacity(0.32)
    } else {
        d
    }
}

/// 指の動きと放すを窓のどこでも受ける見えない要素（引いている間だけ描く）。
/// moved(x, y, 左ボタンを押したままか)・up() は、受ける側（Dashboard）を更新する手。
pub fn listen(
    moved: impl Fn(f32, f32, bool, &mut Window, &mut App) + 'static,
    up: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let moved = std::rc::Rc::new(moved);
    let up = std::rc::Rc::new(up);
    canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            let (m, u2) = (moved.clone(), up.clone());
            window.on_mouse_event(move |e: &MouseMoveEvent, phase, w, cx| {
                if phase == DispatchPhase::Capture {
                    m(e.position.x.as_f32(), e.position.y.as_f32(), e.pressed_button == Some(MouseButton::Left), w, cx);
                }
            });
            window.on_mouse_event(move |e: &MouseUpEvent, phase, w, cx| {
                if phase == DispatchPhase::Capture && e.button == MouseButton::Left {
                    u2(w, cx);
                }
            });
        },
    )
    .absolute()
    .size_0()
}

/// キーボードで選んでいる札（頭・役・番号。今の画面は札に焦点〈tabindex〉）。
pub type ChipKey = (&'static str, Role, usize);

type Cx<'a> = gpui::Context<'a, crate::view::dash::Dashboard>;

fn drag_in<'a>(drag: Option<&'a Drag>, scope: &str) -> Option<&'a Drag> {
    drag.filter(|d| d.scope == scope)
}

/// 浮かぶ札の字と色（引いている間、指に付いて動く）。
pub type Ghost = (String, u32);

fn pos(e: &gpui::MouseDownEvent) -> (f32, f32) {
    (e.position.x.as_f32(), e.position.y.as_f32())
}

/// 枠の中の札（at: 頭・役・番号）: 左ボタンで引く・押すとキーボードで選ぶ（焦点の枠）・引いている元は淡く。
/// d は子の無い Div。左の点の印を名前の無い最初の子に入れた Row を返す（呼ぶ側は名前・選ぶ欄・× を続けて足す。
/// 印を Div の子にすると、Row の名前が 1 つずつ前の子にずれる〈表し方を押すと名前の字を押していた。gpui-vm-check で見つけた〉）。
pub fn chip(d: Div, drag: Option<&Drag>, key: Option<ChipKey>, at: ChipKey, label: &str, color: u32, cx: &mut Cx) -> Row {
    let (scope, role, i) = at;
    let d = src_mark(d, drag_in(drag, scope).is_some_and(|x| x.is_chip(role, i)));
    let d = if key == Some(at) { chip_ring(d) } else { d };
    let label = label.to_string();
    let d = d.cursor(gpui::CursorStyle::OpenHand).on_mouse_down(
        MouseButton::Left,
        cx.listener(move |me, e: &gpui::MouseDownEvent, w, cx| {
            cx.stop_propagation();
            me.dnd_down(scope, Src::Chip { role, i }, (label.clone(), color), pos(e), w, cx);
        }),
    );
    Row::new(d).child(grip(), None)
}

/// キーボードで選んだ札の輪（.pv-chip[data-dnd-role]:focus-visible: 藍緑の 2px の線を札から 2px 離して回す）。
/// GPUI に outline-offset が無いので、影を 2 枚重ねる（外の藍緑〈広がり 4〉の上に地の白〈広がり 2〉）。札の大きさは変えない。
fn chip_ring(d: Div) -> Div {
    let ring = |color: u32, spread: f32| gpui::BoxShadow {
        color: gpui::Rgba::from(hex(color)).into(),
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: u(spread),
        inset: false,
    };
    d.shadow(vec![ring(ON_LINE, 4.), ring(0xffffff, 2.)])
}

/// 引ける札の左の点の印（.pv-chip[data-dnd-role]::before: 幅 6・高さ 12 に白い点を 2 列×3 段・淡さ .8・左へ 4 寄せる）。
fn grip() -> Div {
    let dot = || div().size(u(2.2)).rounded(u(2.)).bg(hex(0xffffff));
    let col = || div().flex().flex_col().justify_between().h(u(10.)).children((0..3).map(|_| dot()));
    div().flex().flex_none().justify_between().w(u(5.2)).h(u(10.)).ml(u(-4.)).mr(u(2.)).opacity(0.8).child(col()).child(col())
}

/// カラムの欄の札: 左ボタンで引く（置ける役だけ）・引いている元は淡く。
pub fn field(d: Div, drag: Option<&Drag>, scope: &'static str, key: &str, roles: Vec<Role>, label: &str, cx: &mut Cx) -> Div {
    if roles.is_empty() {
        return d;
    }
    let d = src_mark(d, drag_in(drag, scope).is_some_and(|x| x.is_col(key)));
    let (key, label) = (key.to_string(), label.to_string());
    d.on_mouse_down(
        MouseButton::Left,
        cx.listener(move |me, e: &gpui::MouseDownEvent, w, cx| {
            let src = Src::Col { key: key.clone(), roles: roles.clone() };
            me.dnd_down(scope, src, (label.clone(), FIELD_GHOST), pos(e), w, cx);
        }),
    )
}

/// 置く枠の印（置ける・指の下・置けない）。
pub fn slot(d: Div, drag: Option<&Drag>, scope: &str, role: Role) -> Div {
    slot_mark(d, drag_in(drag, scope).map_or(Mark::Off, |x| x.mark(role)))
}

/// 外す所（カラムの欄）の印。
pub fn trash(d: Div, drag: Option<&Drag>, scope: &str) -> Div {
    trash_mark(d, drag_in(drag, scope).is_some_and(Drag::trash_on))
}

/// 札の中のボタン・選ぶ欄・打つ欄の押下は、札を引く・選ぶに渡さない（今の画面も select・input・button の上では引き始めない）。
pub fn keep_down<E: InteractiveElement>(e: E) -> E {
    e.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
}

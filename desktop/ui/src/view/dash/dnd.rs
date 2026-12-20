//! 札を引いて置く・キーボードで動かす（組む所〈頭 de〉と明細〈頭 dd〉。段 G2c-2b-3・版 3.175.0）。
//! 引く部品は `view::dnd`・動かす決まりは `model::dnd`。ここは Dashboard の状態（組む物・明細の状態）につなぐ所。

use super::Dashboard;
use crate::model::dnd::{self, Key, Lists, Max, Role, Src};
use crate::probe::Probes;
use crate::view::dnd::Drag;
use gpui::prelude::*;
use gpui::{deferred, AnyElement, Context, Window};

type Cx<'a> = Context<'a, Dashboard>;

/// キーボードで選んでいる札（頭・役・番号。今の画面は札に焦点〈tabindex〉）。
pub use crate::view::dnd::ChipKey;

/// 頭ごとのいまの枠・置ける数・描いている枠（役と札の数）。
type Now = (Lists, Max, Vec<(Role, usize)>);

impl Dashboard {
    /// 頭ごとのいまの枠・置ける数・描いている枠（役と札の数）。
    fn dnd_now(&self, scope: &str) -> Option<Now> {
        if scope == "dd" {
            let st = self.input.drill.as_ref()?;
            let l = st.dnd_lists();
            let slots = vec![(Role::Rows, l.rows.len()), (Role::Vals, 1)];
            return Some((l, st.dnd_max(), slots));
        }
        let c = self.input.edit.as_ref()?.compose.as_ref()?;
        let l = c.dnd_lists();
        let slots = c.dnd_roles().into_iter().map(|r| (r, l.get(r).len())).collect();
        Some((l, c.dnd_max(), slots))
    }

    /// 札・カラムの札の上で左ボタンを下げた（まだ引かない。5px 動いたら引き始める）。札ならキーボードの選びにもする。
    pub(crate) fn dnd_down(
        &mut self,
        scope: &'static str,
        src: Src,
        ghost: crate::view::dnd::Ghost,
        (x, y): (f32, f32),
        window: &mut Window,
        cx: &mut Cx,
    ) {
        let (label, color) = ghost;
        let Some((_, _, slots)) = self.dnd_now(scope) else { return };
        self.chip_key = match src {
            Src::Chip { role, i } => Some((scope, role, i)),
            Src::Col { .. } => None,
        };
        // キーを受ける所へ焦点を移す（打つ欄に焦点が残っていると、Delete が欄の字を消す）
        window.focus(if scope == "dd" { &self.dd_focus } else { &self.ed_focus }, cx);
        self.dnd = Some(Drag::new(scope, src, label, color, x, y, slots));
        cx.notify();
    }

    /// 指が動いた（窓のどこでも）。ボタンが上がっていれば放したことにする。
    fn dnd_move(&mut self, x: f32, y: f32, pressed: bool, window: &mut Window, cx: &mut Cx) {
        if !pressed {
            self.dnd_up(window, cx);
            return;
        }
        let Some(d) = self.dnd.as_mut() else { return };
        let redraw = cx.try_global::<Probes>().is_some_and(|p| d.moved(x, y, p));
        if redraw {
            cx.notify();
        }
    }

    /// 放した。引いていれば置く（引いた後に同じ所で起きる押下〈click〉は効かせない）。
    fn dnd_up(&mut self, window: &mut Window, cx: &mut Cx) {
        let Some(d) = self.dnd.take() else { return };
        cx.notify();
        if !d.on {
            return;
        }
        self.dnd_eat = true;
        let me = cx.entity().downgrade();
        cx.defer(move |cx| {
            let _ = me.update(cx, |me, _| me.dnd_eat = false);
        });
        self.chip_key = None;
        self.dnd_apply(d.scope, &d.src, d.to, d.trash, window, cx);
    }

    /// 置く・外すを組む物か明細へ当てる。
    fn dnd_apply(&mut self, scope: &str, src: &Src, to: Option<dnd::To>, trash: bool, window: &mut Window, cx: &mut Cx) {
        if scope == "dd" {
            let Some(st) = self.input.drill.as_mut() else { return };
            let (l, msg) = st.dnd_drop(src, to, trash);
            if !msg.is_empty() {
                self.say(&msg, cx);
            }
            self.dd_load(l, cx);
            return;
        }
        let Some(c) = self.de() else { return };
        c.sel = None;
        let (changed, msg) = c.dnd_drop(src, to, trash);
        self.de_after_dnd((!msg.is_empty()).then_some(msg), changed, window, cx);
    }

    /// 押下が引いた後のものか（引いた後の 1 回だけ、押す所の働きを止める）。
    pub(super) fn dnd_ate(&mut self) -> bool {
        std::mem::take(&mut self.dnd_eat)
    }

    /// Esc: 引いていればやめる・選んだ札があれば外す。→ 受けたか。
    pub(super) fn dnd_esc(&mut self, cx: &mut Cx) -> bool {
        if self.eo_drag.take().is_some_and(|d| d.on) {
            cx.notify();
            return true;
        }
        if self.dnd.take().is_some_and(|d| d.on) {
            cx.notify();
            return true;
        }
        self.chip_key.take().is_some_and(|_| {
            cx.notify();
            true
        })
    }

    /// 選んだ札のキー（Alt＋← → … 同じ枠の前・後へ／Alt＋↑ ↓ … 行 ⇔ 列／Delete・Backspace … 外す）。→ 受けたか。
    pub(super) fn dnd_key(&mut self, scope: &str, e: &gpui::KeyDownEvent, window: &mut Window, cx: &mut Cx) -> bool {
        let Some((s, role, i)) = self.chip_key.filter(|k| k.0 == scope) else { return false };
        let Some((lists, max, slots)) = self.dnd_now(s) else { return false };
        let k = &e.keystroke;
        let alt = k.modifiers.alt;
        let (moved, at) = match k.key.as_str() {
            "delete" | "backspace" if !alt => {
                (dnd::remove(&lists, role, i).map(|l| dnd::Moved { lists: Some(l), msg: String::new() }), Some((role, i.saturating_sub(1))))
            }
            "left" | "right" | "up" | "down" if alt => {
                let key = match k.key.as_str() {
                    "left" => Key::Left,
                    "right" => Key::Right,
                    _ => Key::Swap,
                };
                match dnd::key_move(&lists, role, i, key, max) {
                    // 行 ⇔ 列は、相手の枠が描かれているときだけ（数字〈全体の〉・明細には列が無い）
                    Some((_, to, _)) if key == Key::Swap && !slots.iter().any(|x| x.0 == to) => (None, None),
                    Some((m, to, n)) => (Some(m), Some((to, n))),
                    None => (None, None),
                }
            }
            _ => return false,
        };
        let Some(m) = moved else { return true };
        if let Some(l) = m.lists {
            let n = |r: Role| l.get(r).len();
            self.chip_key = at.filter(|(r, _)| n(*r) > 0).map(|(r, k)| (s, r, k.min(n(r) - 1)));
            let src = Src::Chip { role, i };
            self.dnd_set(s, l, &src, m.msg, window, cx);
        } else if !m.msg.is_empty() {
            self.say(&m.msg, cx);
        }
        true
    }

    /// キーで組み替えた枠を当てる（引いて置くのと同じ当て方）。
    fn dnd_set(&mut self, scope: &str, l: Lists, _src: &Src, msg: String, window: &mut Window, cx: &mut Cx) {
        let msg = (!msg.is_empty()).then_some(msg);
        if scope == "dd" {
            let Some(st) = self.input.drill.as_mut() else { return };
            let load = st.set_lists(l);
            if let Some(m) = msg {
                self.say(&m, cx);
            }
            self.dd_load(load, cx);
            return;
        }
        let Some(c) = self.de() else { return };
        c.set_lists(l);
        self.de_after_dnd(msg, true, window, cx);
    }

    /// 引いている間の層（窓のどこでも指を受ける見えない要素と、浮かぶ札・差し込む線。明細の窓より上）。
    pub(super) fn dnd_layer(&self, cx: &mut Cx) -> Option<AnyElement> {
        let d = self.dnd.as_ref()?;
        let me = cx.entity().downgrade();
        let me2 = me.clone();
        let listen = crate::view::dnd::listen(
            move |x, y, pressed, w, cx| {
                let _ = me.update(cx, |me, cx| me.dnd_move(x, y, pressed, w, cx));
            },
            move |w, cx| {
                let _ = me2.update(cx, |me, cx| me.dnd_up(w, cx));
            },
        );
        let over = cx.try_global::<Probes>().and_then(|p| d.overlay(p));
        let layer = gpui::div().absolute().top_0().left_0().size_full().child(listen).children(over);
        Some(deferred(gpui::anchored().position(gpui::point(gpui::px(0.), gpui::px(0.))).child(layer)).with_priority(4).into_any_element())
    }
}

/// 描く所の手（組む所の側。明細は `view::dnd` の同じ関数を Ctx の写しで呼ぶ）。
impl Dashboard {
    pub(super) fn dnd_chip(&self, d: gpui::Div, at: ChipKey, label: &str, color: u32, cx: &mut Cx) -> crate::probe::Row {
        crate::view::dnd::chip(d, self.dnd.as_ref(), self.chip_key, at, label, color, cx)
    }
    pub(super) fn dnd_field(&self, d: gpui::Div, scope: &'static str, key: &str, roles: Vec<Role>, label: &str, cx: &mut Cx) -> gpui::Div {
        crate::view::dnd::field(d, self.dnd.as_ref(), scope, key, roles, label, cx)
    }
    pub(super) fn dnd_slot(&self, d: gpui::Div, scope: &str, role: Role) -> gpui::Div {
        crate::view::dnd::slot(d, self.dnd.as_ref(), scope, role)
    }
    pub(super) fn dnd_trash(&self, d: gpui::Div, scope: &str) -> gpui::Div {
        crate::view::dnd::trash(d, self.dnd.as_ref(), scope)
    }
}

pub(super) use crate::view::dnd::keep_down;

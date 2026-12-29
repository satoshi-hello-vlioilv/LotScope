//! 札を引いて置く・キーボードで動かす（組む所〈頭 de〉と明細〈頭 dd〉。段 G2c-2b-3・版 3.175.0）。
//! 引く部品と動きは `view::dnd`・動かす決まりは `model::dnd`。ここは Dashboard の状態（組む物・明細の状態）につなぐ所。

use super::Dashboard;
use crate::model::dnd::{Lists, Role, Src, To};
use crate::view::dnd::{Host, Now, State};
use gpui::{Context, FocusHandle, Window};

type Cx<'a> = Context<'a, Dashboard>;

impl Host for Dashboard {
    fn dnd(&self) -> &State {
        &self.dnd
    }

    fn dnd_mut(&mut self) -> &mut State {
        &mut self.dnd
    }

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

    fn dnd_focus(&self, scope: &str) -> &FocusHandle {
        if scope == "dd" {
            &self.dd_focus
        } else {
            &self.ed_focus
        }
    }

    fn dnd_apply(&mut self, scope: &'static str, src: &Src, (to, trash): (Option<To>, bool), window: &mut Window, cx: &mut Cx) {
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

    fn dnd_set(&mut self, scope: &'static str, l: Lists, msg: Option<String>, window: &mut Window, cx: &mut Cx) {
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

    fn dnd_say(&mut self, msg: &str, cx: &mut Cx) {
        self.say(msg, cx);
    }
}

impl Dashboard {
    /// Esc: 引いていればやめる（並びの札も）・選んだ札があれば外す。→ 受けたか。
    pub(super) fn dnd_esc(&mut self, cx: &mut Cx) -> bool {
        if self.eo_drag.take().is_some_and(|d| d.on) {
            cx.notify();
            return true;
        }
        self.dnd_cancel(cx)
    }
}

pub(super) use crate::view::dnd::keep_down;

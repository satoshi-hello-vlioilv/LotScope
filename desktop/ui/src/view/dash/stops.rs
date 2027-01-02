//! Tab キーでパネルとその操作をたどる（段 G2c-5b。今の画面の .db-p の tabindex と、ボタンの焦点）。
//! パネル → その見出しの操作・札 → 次のパネル、と読む順に進む。Enter・Space で押す。輪はキーで動かしているときだけ出す。

use super::*;
use crate::stops::{ring, RING};
use gpui::KeyDownEvent;

impl Dashboard {
    /// 焦点の来る所の控え（描き直しても同じ所に留まる）。
    fn stop(&self, panel: &str, name: &str, cx: &mut Context<Self>) -> FocusHandle {
        self.stops.of((panel.into(), name.into()), cx)
    }

    /// 面・メニュー・明細を開いている間と組んでいる間は、後ろのパネルへ進ませない
    fn stops_on(&self) -> bool {
        let i = &self.input;
        i.pop.is_none() && i.menu.is_none() && i.drill.is_none() && i.edit.as_ref().is_none_or(|e| e.compose.is_none())
    }

    /// パネルの中の押せる物を、Tab で来る所にする。
    pub(super) fn stop_btn(
        &self,
        el: gpui::Stateful<gpui::Div>,
        panel: &str,
        name: &str,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        if !self.stops_on() {
            return el;
        }
        let h = self.stop(panel, name, cx);
        // Enter・Space は押すこと（パネルのキー〈Enter で組む〉へ渡さない）
        crate::stops::hold(el, &h, RING).on_key_down(|e: &KeyDownEvent, _, cx| {
            if matches!(e.keystroke.key.as_str(), "enter" | "space") {
                cx.stop_propagation();
            }
        })
    }

    /// パネルを Tab で来る所にする。焦点のあるパネルに、メニューのキー（Shift+F10 も）と、編集のキーが効く。
    pub(super) fn stop_panel(&self, el: gpui::Div, id: &str, r: grid::Rect, cx: &mut Context<Self>) -> gpui::Div {
        if !self.stops_on() {
            return el;
        }
        let h = self.stop(id, "", cx);
        let (pid, me_h) = (id.to_string(), h.clone());
        el.track_focus(&h).focus_visible(|s| s.shadow(ring(RING, 3., 0.85, false))).on_key_down(cx.listener(
            move |me, e: &KeyDownEvent, w, cx| {
                if !me_h.is_focused(w) {
                    return;
                }
                let k = &e.keystroke;
                if k.key == "menu" || (k.modifiers.shift && k.key == "f10") {
                    me.open_menu(&pid, r.x + 24., r.y + 30., None, w, cx);
                } else if !me.edit_key(e, &pid, cx) {
                    return;
                }
                cx.stop_propagation();
            },
        ))
    }

    /// パネルを押したとき、そのパネルに焦点を（続けてキーで動かせる・Tab でその操作へ進める）
    pub(super) fn focus_panel(&self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.stop(id, "", cx), cx);
    }

    /// 面・メニュー・明細を閉じたら、開いた操作へ焦点を戻す（Tab の続きがそこから始まる）。ほかの所を押して閉じたときは、押した所のまま
    pub(super) fn focus_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.opener.is_none() || !self.stops_on() {
            return;
        }
        let Some((p, n)) = self.opener.take() else { return };
        if window.focused(cx).is_none_or(|f| f == self.focus || f == self.dd_focus) {
            window.focus(&self.stop(&p, &n, cx), cx);
        }
    }

    /// 無くなったパネルの控えを忘れる
    pub(super) fn keep_stops(&self, ids: &[&str]) {
        self.stops.retain(|k| ids.contains(&k.0.as_str()));
    }

    /// いま焦点のある所の名前（評価関数が今の画面と比べる）: パネルは db-p=<id>・操作は押せる物の名前
    pub fn focus_name(&self, window: &Window) -> String {
        self.stops.on(window).map(|(p, n)| if n.is_empty() { format!("db-p={p}") } else { n }).unwrap_or_default()
    }
}

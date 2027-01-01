//! Tab キーでパネルとその操作をたどる（段 G2c-5b。今の画面の .db-p の tabindex と、ボタンの焦点）。
//! パネル → その見出しの操作・札 → 次のパネル、と読む順に進む。Enter・Space で押す。輪はキーで動かしているときだけ出す。

use super::*;
use gpui::KeyDownEvent;

/// 焦点の輪の色（操作の藍。琥珀の --focus-ring は白地で薄く、いまどこにいるかを見失う）
const RING: u32 = pal::H_INPUT;

/// inset … 内側に描く（ボタンは見出しの箱が外を切るので、外の輪は上下と右が消える）
fn ring(spread: f32, a: f32, inset: bool) -> Vec<gpui::BoxShadow> {
    let color = crate::widgets::alpha(RING, a);
    vec![gpui::BoxShadow { color, offset: point(px(0.), px(0.)), blur_radius: px(0.), spread_radius: u(spread), inset }]
}

impl Dashboard {
    /// 焦点の来る所の控え（描き直しても同じ所に留まる）。
    fn stop(&self, panel: &str, name: &str, cx: &mut Context<Self>) -> FocusHandle {
        let mut m = self.stops.borrow_mut();
        m.entry((panel.into(), name.into())).or_insert_with(|| cx.focus_handle().tab_index(0).tab_stop(true)).clone()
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
        el.track_focus(&h).focus_visible(|s| s.border_color(hex(RING)).shadow(ring(2., 1., true))).on_key_down(|e: &KeyDownEvent, _, cx| {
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
        el.track_focus(&h).focus_visible(|s| s.shadow(ring(3., 0.85, false))).on_key_down(cx.listener(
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
        self.stops.borrow_mut().retain(|k, _| ids.contains(&k.0.as_str()));
    }

    /// いま焦点のある所の名前（評価関数が今の画面と比べる）: パネルは db-p=<id>・操作は押せる物の名前
    pub fn focus_name(&self, window: &Window) -> String {
        let m = self.stops.borrow();
        let on = m.iter().find(|(_, h)| h.is_focused(window)).map(|(k, _)| k);
        on.map(|(p, n)| if n.is_empty() { format!("db-p={p}") } else { n.clone() }).unwrap_or_default()
    }
}

/// Tab を自分で受ける打つ欄（計算の表のセル）。
pub struct OwnTab(pub gpui::FocusHandle);

impl gpui::Global for OwnTab {}

/// Tab・Shift+Tab で次・前の所へ（窓のどこでも。部品集は決めていない）。
pub fn install(cx: &mut gpui::App) {
    cx.intercept_keystrokes(|e, window, cx| {
        let m = &e.keystroke.modifiers;
        if e.keystroke.key != "tab" || m.control || m.alt || m.platform {
            return;
        }
        // 表の打つセルは、Tab で隣のセルへ移る（自分で受ける）
        if cx.try_global::<OwnTab>().is_some_and(|o| o.0.is_focused(window)) {
            return;
        }
        if m.shift {
            window.focus_prev(cx);
        } else {
            window.focus_next(cx);
        }
        cx.stop_propagation();
    })
    .detach();
}

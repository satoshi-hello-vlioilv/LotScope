//! Tab キーで進む所（今の画面の tabindex と :focus-visible）。置き場の控えと、焦点の輪と、Tab の進み方を 1 か所に。

use crate::theme::{pal, u};
use crate::widgets::{alpha, hex};
use gpui::prelude::*;
use gpui::{point, px, App, BoxShadow, Div, FocusHandle, Stateful, Window};
use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::Hash;

/// 焦点の輪の色（操作の藍。琥珀の --focus-ring は白地で薄く、いまどこにいるかを見失う）
pub const RING: u32 = pal::H_INPUT;

/// inset … 内側に描く（ボタンは見出しの箱が外を切るので、外の輪は上下と右が消える）
pub fn ring(color: u32, spread: f32, a: f32, inset: bool) -> Vec<BoxShadow> {
    vec![BoxShadow { color: alpha(color, a), offset: point(px(0.), px(0.)), blur_radius: px(0.), spread_radius: u(spread), inset }]
}

/// 押せる物を、Tab で来る所にする（輪はキーで動かしているときだけ）。
pub fn hold(el: Stateful<Div>, h: &FocusHandle, color: u32) -> Stateful<Div> {
    el.track_focus(h).focus_visible(move |s| s.border_color(hex(color)).shadow(ring(color, 2., 1., true)))
}

/// 輪と同じ色で塗った釦（藍の釦）は、内側を白い輪にする。
pub fn hold_blue(el: Stateful<Div>, h: &FocusHandle) -> Stateful<Div> {
    el.track_focus(h).focus_visible(|s| s.border_color(hex(RING)).shadow(ring(pal::SURFACE, 3., 1., true)))
}

/// 焦点の来る所の控え（描き直しても同じ所に留まる）。
/// 値は、焦点と、前の `sweep` の後に描いたか。
pub struct Stops<K>(RefCell<HashMap<K, (FocusHandle, bool)>>);

impl<K> Default for Stops<K> {
    fn default() -> Self {
        Self(RefCell::default())
    }
}

impl<K: Eq + Hash + Clone> Stops<K> {
    pub fn of(&self, k: K, cx: &App) -> FocusHandle {
        let mut all = self.0.borrow_mut();
        let at = all.entry(k).or_insert_with(|| (cx.focus_handle().tab_index(0).tab_stop(true), true));
        at.1 = true;
        at.0.clone()
    }

    /// いま焦点のある所
    pub fn on(&self, window: &Window) -> Option<K> {
        self.0.borrow().iter().find(|(_, h)| h.0.is_focused(window)).map(|(k, _)| k.clone())
    }

    /// 無くなった所を忘れる
    pub fn retain(&self, keep: impl Fn(&K) -> bool) {
        self.0.borrow_mut().retain(|k, _| keep(k));
    }
}

impl<K> Stops<K> {
    /// 描き終えた: この回に描かなかった所を忘れる（押して消えたボタンに、焦点を残さない）。
    pub fn sweep(&self) {
        self.0.borrow_mut().retain(|_, h| std::mem::take(&mut h.1));
    }
}

/// Tab を自分で受ける打つ欄（計算の表のセル）。
pub struct OwnTab(pub FocusHandle);

impl gpui::Global for OwnTab {}

/// 画面に重ねた物があるときの Tab（枠が描くたびに決める）。
#[derive(Clone, Default)]
pub enum Layer {
    #[default]
    None,
    /// 重ねた物が自分で受ける（メニュー・確かめの窓）
    Own,
    /// 重ねた窓の中だけをたどる（後ろの画面へ出さない）
    Within(FocusHandle),
}

impl gpui::Global for Layer {}

/// Tab・Shift+Tab で次・前の所へ（窓のどこでも。部品集は決めていない）。
pub fn install(cx: &mut App) {
    cx.set_global(Layer::None);
    cx.intercept_keystrokes(|e, window, cx| {
        let m = &e.keystroke.modifiers;
        if e.keystroke.key != "tab" || m.control || m.alt || m.platform {
            return;
        }
        // 表の打つセルは、Tab で隣のセルへ移る（自分で受ける）
        if cx.try_global::<OwnTab>().is_some_and(|o| o.0.is_focused(window)) {
            return;
        }
        match cx.global::<Layer>().clone() {
            Layer::Own => return,
            Layer::None => step(m.shift, window, cx),
            Layer::Within(h) => within(&h, m.shift, window, cx),
        }
        cx.stop_propagation();
    })
    .detach();
}

fn step(back: bool, window: &mut Window, cx: &mut App) {
    if back {
        window.focus_prev(cx);
    } else {
        window.focus_next(cx);
    }
}

/// h の中の次の所へ。中に 1 つも無ければ動かない。
fn within(h: &FocusHandle, back: bool, window: &mut Window, cx: &mut App) {
    let from = window.focused(cx);
    let mut first = None;
    loop {
        step(back, window, cx);
        let now = window.focused(cx);
        if now.as_ref().is_some_and(|n| h.contains(n, window)) {
            return;
        }
        // ひと回りした
        if now.is_none() || now == from || now == first {
            break;
        }
        first = first.or(now);
    }
    if let Some(f) = from {
        window.focus(&f, cx);
    }
}

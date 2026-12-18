//! 組む所の幅を引く（段 G2c-2b-3。今の画面の dashboard-editor.js の bindSize・fitColumns。版 3.45.0 の利用者の要望 2:
//! カラム名が切れて読めない → 組む所の左の縁〈.de-wgrip〉と、カラムの欄と右の境〈.de-split〉を引いて幅を変える。← →〈Shift で大きく〉でも、
//! ダブルクリックで元の幅。「⇔ 名前に合わせる」はいちばん長いカラム名が 1 行で入る幅まで一度で広げる）。
//! 決まり（窓に収める・引いた幅・覚えの形）は `model::compose::Size`。ここは指とキーと描く所だけ。

use super::Dashboard;
use crate::model::compose::{self as mc, Size};
use crate::theme::{pal, u};
use crate::widgets::hex;
use gpui::{deferred, div, prelude::*, AnyElement, Context, Div, MouseButton, Window};

type Cx<'a> = Context<'a, Dashboard>;

/// 引いている所（押した x・引き始めの描いている幅・左の縁か境か）。
#[derive(Clone, Copy, Debug)]
pub struct Sizing {
    x0: f32,
    start: Size,
    wide: bool,
}

/// 境の点の列の色（今の画面の radial-gradient の #7f97a8）と、触れている・焦点・引いている間の青緑の棒（--ll-teal）。
const DOTS: u32 = 0x7f97a8;

/// 境の印: 4px 幅の点の列（56px）。触れている・焦点・引いている間は青緑の棒（72px）。
fn grip_mark(on: bool) -> Div {
    if on {
        return div().w(u(4.)).h(u(72.)).rounded(u(2.)).bg(hex(pal::H_XFER));
    }
    let dot = || div().size(u(2.6)).rounded(u(2.)).bg(hex(DOTS));
    div().flex().flex_col().items_center().justify_between().w(u(4.)).h(u(56.)).py(u(2.)).children((0..8).map(|_| dot()))
}

impl Dashboard {
    fn win_w(window: &Window) -> f32 {
        window.viewport_size().width.as_f32()
    }

    /// 覚えた幅（覚えの tpa.dash.editor.v1）。
    fn de_saved(&self) -> Size {
        let memo = self.input.ui_state.as_ref().map(|u| crate::model::tabs::memo(u, mc::SIZE_KEY)).unwrap_or_default();
        Size::saved(&memo)
    }

    /// 幅を覚えに書く（既定の幅は書かない）。引いている間の幅は消す。
    fn de_save(&mut self, s: Size, cx: &mut Cx) {
        if let Some(c) = self.de() {
            c.sizing = None;
        }
        let ui = self.input.ui_state.get_or_insert_with(|| serde_json::json!({"keys": {}, "rev": 0}));
        crate::memo::set(cx, ui, mc::SIZE_KEY, &s.memo());
        cx.notify();
    }

    /// いま描いている幅。
    fn de_fitted(&mut self, window: &Window) -> Size {
        let saved = self.de_saved();
        let live = self.de().and_then(|c| c.sizing);
        live.unwrap_or(saved).fit(Self::win_w(window))
    }

    /// 境の印（wide: 左の縁〈組む所の幅〉・でなければカラムの欄と右の境）。押して引く・押すと焦点・← →・ダブルクリック。
    pub(super) fn de_grip(&mut self, wide: bool, cx: &mut Cx) -> Div {
        let focus = self.grip_focus[usize::from(wide)].clone();
        let sizing = self.de_sizing.is_some_and(|g| g.wide == wide);
        let id = if wide { "de-wgrip" } else { "de-split" };
        let group = gpui::SharedString::from(format!("{id}-g"));
        let on = sizing || self.grip_on[usize::from(wide)];
        let mark = grip_mark(on);
        let hover_mark = grip_mark(true);
        div()
            .group(group.clone())
            .track_focus(&focus)
            .flex()
            .items_center()
            .justify_center()
            .cursor_col_resize()
            .child(div().group_hover(group.clone(), |s| s.invisible()).child(mark))
            .child(div().absolute().invisible().group_hover(group, |s| s.visible()).child(hover_mark))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |me, e: &gpui::MouseDownEvent, w, cx| {
                    cx.stop_propagation();
                    let focus = me.grip_focus[usize::from(wide)].clone();
                    w.focus(&focus, cx);
                    if e.click_count >= 2 {
                        let s = Size::reset(me.de_saved(), wide);
                        me.de_sizing = None;
                        me.de_save(s, cx);
                        return;
                    }
                    let start = me.de_fitted(w);
                    me.de_sizing = Some(Sizing { x0: e.position.x.as_f32(), start, wide });
                    cx.notify();
                }),
            )
            .on_key_down(cx.listener(move |me, e: &gpui::KeyDownEvent, w, cx| {
                let k = &e.keystroke;
                let dir = match k.key.as_str() {
                    "left" => -1.,
                    "right" => 1.,
                    _ => return,
                };
                cx.stop_propagation();
                let step = if k.modifiers.shift { 64. } else { 16. } * dir;
                let f = me.de_fitted(w);
                // 左の縁は左へ（←）で広がる: 今の画面も w − step
                let s = f.pull(me.de_saved(), step, wide, false, Self::win_w(w));
                me.de_save(s, cx);
            }))
    }

    /// 指が動いた（窓のどこでも）。ボタンが上がっていれば放したことにする。
    fn de_size_move(&mut self, x: f32, pressed: bool, window: &mut Window, cx: &mut Cx) {
        let Some(g) = self.de_sizing else { return };
        if !pressed {
            self.de_size_up(cx);
            return;
        }
        let now = g.start.pull(self.de_saved(), x - g.x0, g.wide, true, Self::win_w(window));
        if let Some(c) = self.de() {
            if c.sizing != Some(now) {
                c.sizing = Some(now);
                cx.notify();
            }
        }
    }

    /// 放した: 引いた幅を覚える（動かさずに放したら何も書かない）。
    fn de_size_up(&mut self, cx: &mut Cx) {
        if self.de_sizing.take().is_none() {
            return;
        }
        match self.de().and_then(|c| c.sizing) {
            Some(s) => self.de_save(s, cx),
            None => cx.notify(),
        }
    }

    /// 引いている間の層（窓のどこでも指を受ける見えない要素）。
    pub(super) fn de_size_layer(&self, cx: &mut Cx) -> Option<AnyElement> {
        self.de_sizing?;
        let me = cx.entity().downgrade();
        let me2 = me.clone();
        let listen = crate::view::dnd::listen(
            move |x, _, pressed, w, cx| {
                let _ = me.update(cx, |me, cx| me.de_size_move(x, pressed, w, cx));
            },
            move |_, cx| {
                let _ = me2.update(cx, |me, cx| me.de_size_up(cx));
            },
        );
        let layer = div().absolute().top_0().left_0().size_full().cursor_col_resize().child(listen);
        Some(deferred(gpui::anchored().position(gpui::point(gpui::px(0.), gpui::px(0.))).child(layer)).with_priority(4).into_any_element())
    }

    /// 「⇔ 名前に合わせる」: いちばん長いカラム名が 1 行で入る幅まで、カラムの欄を一度で広げる（窓に入る所まで。組む所もその分広がる）。
    /// → 窓の幅で止めたときの知らせ
    pub(super) fn de_fit_names(&mut self, window: &mut Window, cx: &mut Cx) -> Option<String> {
        let f = self.de_fitted(window);
        let c = self.de()?;
        let rows = c.field_names();
        if rows.is_empty() {
            return None;
        }
        // 名前は 12.5px の太字。式の列は右に「式」（11px と間 4）
        let names = rows.iter().map(|(n, calc)| {
            crate::widgets::text_w(window, n, 12.5, true) + if *calc { 4. + crate::widgets::text_w(window, "式", 11., false) } else { 0. }
        });
        let over = mc::names_over(names, f.fw);
        let (s, stopped) = f.fit_names(over, Self::win_w(window));
        self.de_save(s, cx);
        stopped.then(|| "窓に入る幅まで広げました（長い名前は 2 行で出します）".to_string())
    }
}

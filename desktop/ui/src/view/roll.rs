//! 縦横に送る所の、いつも見える送り棒（どの画面も同じ形）。

use crate::theme::{pal, u};
use crate::widgets::hex;
use gpui::prelude::*;
use gpui::{div, Div, ScrollHandle, SharedString};
use gpui_component::scroll::{Scrollbar, ScrollbarMode};

/// 棒の溝の幅
pub(crate) const ROLL: f32 = 10.;

/// いつも見える送り棒（送れる先があるときだけ出る）。bg は溝の色。
pub(crate) fn skin(b: Scrollbar, bg: u32) -> Scrollbar {
    b.mode(ScrollbarMode::Always).styles(move |s| {
        s.track(|t| t.width(u(ROLL)).bg(hex(bg)).border_color(hex(bg)))
            .thumb(|t| t.width(u(6.)).bg(hex(pal::FAINT)))
            .thumb_hover(|t| t.width(u(6.)).bg(hex(pal::MUTED)))
            .thumb_active(|t| t.width(u(6.)).bg(hex(pal::MUTED)))
    })
}

/// 縦に送る面と、いつも見える送り棒（棒の幅は右に空ける）。list の子が、送る先（scroll_to_item）の番号になる。
pub(crate) fn rolled(id: &'static str, s: &ScrollHandle, list: Div, bg: u32) -> Div {
    let bar = skin(Scrollbar::vertical(s).id(SharedString::from(format!("{id}-bar"))), bg);
    let bar = div().absolute().top_0().bottom_0().right_0().w(u(ROLL)).child(bar);
    let list = list.id(id).flex().flex_col().min_h_0().pr(u(ROLL + 2.)).overflow_y_scroll().track_scroll(s);
    div().relative().flex().flex_col().min_h_0().child(list).child(bar)
}

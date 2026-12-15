//! 縦に並べる型（段 G2c-1。今の画面の .db-grid.is-scroll・paintFlow・paintScrollState）: グリッドを見える箱で切り取って縦に送る
//! （ホイール・右の送り棒）・編集のときは最後の段の下に足す帯（「＋ パネル」）・見ているときはグリッドの下の知らせの帯
//! （「↓ 下にあと n 枚」・「n 枚を全部見ています」と「↑ いちばん上へ」）。置き場と字は model::screen の Flow が持つ。

use super::Dashboard;
use crate::model::edit::Add;
use crate::model::grid::{self, Rect};
use crate::model::screen::Flow;
use crate::probe::{self, Row};
use crate::theme::{pal, u, HEADER_H};
use crate::widgets::{alpha, hex, shadow_sm};
use gpui::prelude::*;
use gpui::{div, px, Context, Div, FontWeight, ScrollEvent};

type Cx<'a> = Context<'a, Dashboard>;

/// 送り棒の色（Chromium の古い形の送り棒: 溝 #f1f1f1・つまみ #c1c1c1）。
const TRACK: u32 = 0xf1f1f1;
const THUMB: u32 = 0xc1c1c1;
/// 下の知らせの帯の札（.db-fb: 藍の地・白い字。is-quiet は白い地・藍の字）。
const FB_BG: u32 = 0x3f6591;
const FB_LINE: u32 = 0x2f5079;
const FB_HOVER: u32 = 0x34557c;

impl Dashboard {
    /// 送る（dy は下へ正。0〜送れる分に収める）。
    pub(super) fn scroll_by(&mut self, dy: f32, cx: &mut Cx) {
        let to = (self.input.scroll + dy).clamp(0., self.flow_max);
        if to != self.input.scroll {
            self.input.scroll = to;
            cx.notify();
        }
    }

    /// 引いている間、指がグリッドの上下の端（56px）に近ければ送る（今の画面の edgeScroll: 1 回に 24px まで・下の端では段を 1 つ足して下へ）。
    /// 指が止まっていても送り続けるよう、端にいる間は 16ms ごとに edge_step を呼ぶ。
    pub(super) fn edge_scroll(&mut self, cx: &mut Cx) {
        if self.edge_task.is_some() || self.edge_v() == 0. {
            return;
        }
        self.edge_task = Some(cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(std::time::Duration::from_millis(16)).await;
            if !this.update(cx, |me, cx| me.edge_step(cx)).unwrap_or(false) {
                break;
            }
        }));
    }

    fn edge_v(&self) -> f32 {
        let (Some(v), Some(_)) = (self.flow_view, self.drag_at) else { return 0. };
        let (y, edge) = (self.drag_pt.1, 56.);
        if y > v.y + v.h - edge {
            (y - (v.y + v.h - edge)).min(24.)
        } else if y < v.y + edge {
            -(v.y + edge - y).min(24.)
        } else {
            0.
        }
    }

    fn edge_step(&mut self, cx: &mut Cx) -> bool {
        let v = self.edge_v();
        let Some(mut d) = self.drag_at.filter(|_| v != 0.) else {
            self.edge_task = None;
            return false;
        };
        if v > 0. && self.input.scroll >= self.flow_max - 1. {
            // 下の端: 段を 1 つ足して下へ（足した段は放すと消える。置いた所までは段が残る）
            self.input.grow += 1;
            self.flow_max += d.ch;
        }
        let before = self.input.scroll;
        self.input.scroll = (before + v).clamp(0., self.flow_max);
        // 送った分だけ、引き始めの所を上へずらす（指は止まっていても、升の上では動いたことになる）
        d.y0 -= self.input.scroll - before;
        self.drag_at = Some(d);
        let (x, y) = self.drag_pt;
        self.edit_move(x, y, cx);
        true
    }

    pub(super) fn scroll_to(&mut self, y: f32, cx: &mut Cx) {
        self.input.scroll = y.clamp(0., self.flow_max);
        cx.notify();
    }

    /// パネルの並び（窓の座標で置いた物）を、グリッドの見える箱 g で切り取り、ホイールで送れるようにする。編集のときは足す帯も、右に送り棒も描く。
    pub(super) fn flow_clip(&mut self, prow: Div, f: &Flow, g: Rect, win: (f32, f32), cx: &mut Cx) -> Div {
        self.flow_max = f.max;
        self.flow_view = Some(g);
        self.input.scroll = f.scroll;
        let top = g.y - HEADER_H;
        let mut inner = div().absolute().left(u(-g.x)).top(u(-top)).w(u(win.0)).h(u(win.1)).child(prow);
        if let Some((at, full)) = &f.band {
            inner = inner.child(add_band(at, full, cx));
        }
        let mut clip = div()
            .id("db-flow")
            .absolute()
            .left(u(g.x))
            .top(u(top))
            .w(u(g.w))
            .h(u(g.h))
            .overflow_hidden()
            .on_scroll(cx.listener(|me, e: &ScrollEvent, _, cx| {
                let d = e.delta.pixel_delta(px(40.)).y.as_f32();
                me.scroll_by(-d, cx);
            }))
            .child(inner);
        if f.max > 0. {
            // 右の送り棒（scrollbar-gutter: stable の 15px の溝。つまみの長さは見える高さ ÷ 中身の高さ）
            let content = g.h + f.max;
            let th = (g.h * g.h / content).max(24.);
            let ty = (g.h - th) * f.scroll / f.max;
            clip =
                clip.child(div().absolute().right_0().top_0().w(u(grid::GUTTER)).h_full().bg(hex(TRACK)).child(
                    div().absolute().left(u(3.)).right(u(3.)).top(u(ty + 2.)).h(u((th - 4.).max(8.))).rounded(u(4.)).bg(hex(THUMB)),
                ));
        }
        div().absolute().top_0().left_0().size_full().child(clip)
    }

    /// 見ているときの下の知らせの帯（.db-flowbar: グリッドの下・高さ 30・真ん中に寄せる）。
    pub(super) fn flow_bar(&self, f: &Flow, g: Rect, cx: &mut Cx) -> Option<Div> {
        let b = f.bar.as_ref()?;
        let page = g.h;
        let mut row = Row::new(div().flex().items_center().justify_center().gap(u(10.)).h(u(30.)));
        if b.end {
            row = row.child(div().text_size(u(13.)).text_color(hex(pal::H_META)).child(format!("{} 枚を全部見ています", b.total)), None);
            if !b.top {
                let id = probe::id("db-scrolltop", None);
                let up = fb(true)
                    .id(id.clone())
                    .on_click(cx.listener(|me: &mut Dashboard, _: &gpui::ClickEvent, _, cx| me.scroll_to(0., cx)))
                    .child("↑ いちばん上へ");
                row = row.child(up, Some(id));
            }
        } else {
            let id = probe::id("db-scrolldown", None);
            let down = fb(false)
                .id(id.clone())
                .on_click(cx.listener(move |me: &mut Dashboard, _: &gpui::ClickEvent, _, cx| me.scroll_by(page, cx)))
                .child("↓ 下にあと")
                .child(div().text_size(u(14.)).child(b.below.to_string()))
                .child("枚");
            row = row.child(down, Some(id));
        }
        Some(div().absolute().left(u(g.x)).w(u(g.w)).top(u(g.y + g.h + grid::FLOWBAR_H - 30. - HEADER_H)).child(row.done()))
    }
}

/// 下の知らせの帯の札（.db-fb）。quiet は「↑ いちばん上へ」（白い地）。
fn fb(quiet: bool) -> Div {
    let d = div()
        .flex()
        .items_center()
        .gap(u(6.))
        .h(u(28.))
        .px(u(16.))
        .rounded(u(999.))
        .border_1()
        .text_size(u(13.))
        .font_weight(FontWeight::BOLD)
        .cursor_pointer();
    if quiet {
        d.bg(hex(pal::SURFACE))
            .text_color(hex(pal::H_INPUT))
            .border_color(hex(pal::LINE))
            .hover(|s| s.bg(hex(pal::INPUT_SOFT)).border_color(hex(pal::H_INPUT)))
    } else {
        d.bg(hex(FB_BG)).text_color(hex(pal::ON_FILL)).border_color(hex(FB_LINE)).hover(|s| s.bg(hex(FB_HOVER)))
    }
}

/// 編集のときの、最後の段の下に足す帯（.db-addband: 点線の枠・淡い藍の地。足せなければ字だけ）。
fn add_band(at: &Rect, full: &str, cx: &mut Cx) -> Div {
    let mut band = Row::new(
        div()
            .absolute()
            .left(u(at.x))
            .top(u(at.y - HEADER_H))
            .w(u(at.w))
            .h(u(at.h))
            .flex()
            .items_center()
            .justify_center()
            .gap(u(10.))
            .border(u(1.5))
            .border_dashed()
            .border_color(hex(0xb9c7d6))
            .rounded(u(10.))
            .bg(alpha(0x3f6591, 0.04)),
    );
    if !full.is_empty() {
        band = band.child(div().text_size(u(13.)).text_color(hex(pal::MUTED)).child(full.to_string()), None);
        return band.done();
    }
    let id = probe::id("db-addat", Some("4,2"));
    let add = div()
        .id(id.clone())
        .flex()
        .items_center()
        .gap(u(7.))
        .h(u(38.))
        .px(u(22.))
        .rounded(u(9.))
        .border_1()
        .border_color(hex(pal::LINE))
        .bg(hex(pal::SURFACE))
        .shadow(shadow_sm())
        .text_size(u(14.))
        .font_weight(FontWeight::BOLD)
        .text_color(hex(pal::H_INPUT))
        .cursor_pointer()
        .hover(|s| s.border_color(hex(pal::H_INPUT)).bg(hex(pal::INPUT_SOFT)))
        .on_click(cx.listener(|me: &mut Dashboard, _: &gpui::ClickEvent, _, cx| me.edit_add(Add::Tail(4, 2), cx)))
        .child("＋ パネル");
    band.child(add, Some(id))
        .child(div().text_size(u(12.5)).text_color(hex(pal::MUTED)).child("最後のパネルの右か下に足します"), None)
        .done()
}

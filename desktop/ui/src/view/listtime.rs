//! 一覧のスライサーのタイムラインの札（段 G3-3c）: 件数の山・期間の取っ手・目盛り・日付で決める 2 つの欄。

use super::list::ListView;
use super::listslicer::{Cx, Hold};
use crate::model::listslicer::{self as sl, CardVm, Got};
use crate::probe::{self, Row};
use crate::theme::{pal, u};
use crate::widgets::{hex, line, plain_field};
use gpui::prelude::*;
use gpui::{div, relative, AnyElement, CursorStyle, FontWeight, MouseButton, MouseDownEvent, Window};
use gpui_component::input::{InputEvent, InputState};
use gpui_component::tooltip::Tooltip;

/// 山の高さ（低い形も）と、取っ手の幅・高さ（期間の外側に置く半分の丸。1 本の柱だけの期間でも、2 つが重ならない）
const HILL: [f32; 2] = [56., 28.];
const KNOB: f32 = 10.;
const TALL: f32 = 16.;

impl ListView {
    /// 期間を日付で決める 2 つの欄を開く・閉じる。
    fn time_edit(&mut self, column: &str, window: &mut Window, cx: &mut Cx) {
        if self.slicer.dates.take().is_some_and(|d| d.0 == column) {
            return cx.notify();
        }
        let Some(c) = self.cards().into_iter().find(|c| c["column"] == column) else { return };
        let make = |k: &str, hint: &'static str, window: &mut Window, cx: &mut Cx| {
            let v = c[k].as_str().unwrap_or("").replace('-', "/");
            let st = cx.new(|cx| InputState::new(window, cx).placeholder(hint).default_value(v));
            cx.subscribe_in(&st, window, |me: &mut ListView, _, ev: &InputEvent, _, cx| {
                if matches!(ev, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                    me.time_typed(matches!(ev, InputEvent::PressEnter { .. }), cx);
                }
            })
            .detach();
            st
        };
        let two = [make("from", "始め 2026/1/1", window, cx), make("to", "終わり", window, cx)];
        two[0].update(cx, |s, cx| s.focus(window, cx));
        self.slicer.dates = Some((column.to_string(), two));
        cx.notify();
    }

    /// 打った日付で決める（読めない字は限らないのと同じ）。done なら欄を閉じる。
    fn time_typed(&mut self, done: bool, cx: &mut Cx) {
        let Some((column, two)) = self.slicer.dates.clone() else { return };
        let read = |i: usize| {
            let t = two[i].read(cx).value().trim().replace(['/', '.'], "-");
            // 2026/1/5 のように 0 を省いた字も読む
            sl::date(&t).map(|d| d.to_string()).unwrap_or_default()
        };
        let (a, b) = (read(0), read(1));
        if done {
            self.slicer.dates = None;
        }
        self.fix_card(&column, |c, _| sl::set_dates(c, &a, &b), cx);
    }

    /// low: 高さの限られた所（上に置いたとき）。山を低くして、目盛りまで見せる。
    pub(super) fn time_body(&self, c: &CardVm, low: bool, window: &Window, cx: &mut Cx) -> Vec<AnyElement> {
        let Some(Got::Time(p)) = self.slicer.got.get(&c.column) else { return Vec::new() };
        let Some(card) = self.cards().into_iter().find(|x| x["column"] == c.column.as_str()) else { return Vec::new() };
        let (unit, bins) = sl::bins(p);
        if bins.is_empty() {
            return Vec::new();
        }
        let name = |k: &str| Some(probe::id(k, Some(&c.column)));
        let at = |k: &str| gpui::ElementId::Name(format!("{k}-{}", c.column).into());
        let on = sl::active(&card);
        let mut out = Vec::new();

        // 期間の字（押すと日付で決められる）と、その中の件数
        let col = c.column.clone();
        let range =
            div().id(at("tl-range")).flex().items_center().gap(u(6.)).h(u(26.)).px(u(8.)).rounded(u(6.)).border_1().cursor_pointer();
        let range = range.border_color(hex(pal::LINE)).hover(|s| s.border_color(hex(pal::H_INPUT)));
        let range = range.text_color(hex(if on { pal::LL_TEAL_DARK } else { pal::INK })).font_weight(FontWeight::BOLD);
        let range = range.child(line(c.range.clone()).flex_1()).child(div().text_color(hex(pal::MUTED)).child("✎"));
        let range = range.tooltip(|w, cx| Tooltip::new("押すと、始めと終わりの日付を打って決められます").build(w, cx));
        let range = range.on_click(cx.listener(move |me, _, w, cx| me.time_edit(&col, w, cx)));
        let note = div().text_size(u(12.)).text_color(hex(pal::MUTED)).child(c.note.clone());
        out.push(Row::new(div().flex().flex_col().gap(u(4.))).child(range, name("tl-range")).child(note, None).done().into_any_element());
        if let Some((_, two)) = self.slicer.dates.as_ref().filter(|d| d.0 == c.column) {
            let mut d = Row::new(div().flex().items_center().gap(u(5.)));
            for (i, st) in two.iter().enumerate() {
                if i == 1 {
                    d = d.child(div().flex_none().child("〜"), None);
                }
                let focused = gpui::Focusable::focus_handle(st.read(cx), cx).is_focused(window);
                d = d.child(plain_field(st, 26., 12.5, focused).flex_1().min_w_0(), name(["tl-from", "tl-to"][i]));
            }
            out.push(d.done().into_any_element());
            let how = "Enter で決めます（空なら限りなし）";
            out.push(div().text_size(u(11.5)).text_color(hex(pal::MUTED)).child(how).into_any_element());
        }

        // 件数の山（押すとその柱だけ・Shift で広げる）
        let ((lo, hi), n) = (sl::picked(&card, &bins), bins.len() as f32);
        let hill_h = HILL[usize::from(low)];
        let max = bins.iter().map(|b| b.n).max().unwrap_or(1).max(1) as f32;
        let mut hill = Row::new(div().flex().items_end().h(u(hill_h)).border_b_1().border_color(hex(pal::LINE)));
        for (i, b) in bins.iter().enumerate() {
            let inside = (lo..=hi).contains(&i);
            let col = c.column.clone();
            let h = if b.n == 0 { 0. } else { (b.n as f32 / max * hill_h).max(3.) };
            let ink = if inside { pal::H_XFER } else { pal::POP_LINE };
            let tip = format!("{}: {} 件\n押すとこの{}だけ（Shift で今の期間を広げる）", sl::bin_text(b, unit), b.n, unit.word());
            // 押す所は柱の高さによらず、上まで
            let d = div()
                .id(gpui::ElementId::Name(format!("tl-bin-{}-{i}", c.column).into()))
                .group("tl-bin")
                .flex_1()
                .h_full()
                .flex()
                .items_end();
            let d = d.px(u(if bins.len() > 60 { 0.25 } else { 1. })).cursor_pointer().hover(|s| s.bg(hex(pal::LL_PALE)));
            let d = d.child(div().w_full().h(u(h)).bg(hex(ink))).tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx));
            let d = d.on_click(cx.listener(move |me, e: &gpui::ClickEvent, _, cx| {
                let Some(Got::Time(p)) = me.slicer.got.get(&col) else { return };
                let (bins, wide) = (sl::bins(p).1, e.modifiers().shift);
                me.fix_card(
                    &col,
                    |c, _| {
                        sl::press_bin(c, &bins, i, wide);
                    },
                    cx,
                );
            }));
            hill = hill.child(d, Some(probe::id("tl-bin", Some(&format!("{}|{i}", c.column)))));
        }

        // 期間の取っ手（帯のどこを押しても、近い方が動く）
        let (a, b) = (lo as f32 / n, (hi + 1) as f32 / n);
        let col = c.column.clone();
        let wide = crate::theme::zoom();
        let grab = cx.listener(move |me, e: &MouseDownEvent, _, cx| {
            let key = format!("tl-track={col}");
            let Some(t) = cx.try_global::<probe::Probes>().and_then(|p| p.0.get(&key).copied()) else { return };
            let x = (e.position.x - t.left()).as_f32() / t.size.width.as_f32().max(1.);
            let first = (x - a).abs() <= (x - b).abs();
            // 取っ手をつかんだら、つかんだ所のずれを保つ（帯を押したら、そこへ寄せる）
            let off = x - if first { a } else { b };
            let on_knob = off.abs() * t.size.width.as_f32() <= KNOB * wide + 1.;
            me.slicer.hold = Some(Hold::Time(col.clone(), first, if on_knob { off } else { 0. }));
            cx.notify();
        });
        let knob = |x: f32, first: bool| {
            let k = div().absolute().left(relative(x)).top_0().w(u(KNOB)).h(u(TALL)).border_2();
            let k = if first { k.ml(u(-KNOB)).rounded_l(u(TALL / 2.)) } else { k.rounded_r(u(TALL / 2.)) };
            k.border_color(hex(pal::H_XFER)).bg(hex(pal::SURFACE)).cursor(CursorStyle::ResizeLeftRight)
        };
        let rail = div().absolute().left_0().right_0().top(u(6.)).h(u(4.)).rounded(u(2.)).bg(hex(pal::LINE));
        let fill = div().absolute().left(relative(a)).w(relative(b - a)).top(u(6.)).h(u(4.)).bg(hex(pal::H_XFER));
        let track = Row::new(div().relative().h(u(16.))).child(rail, None).child(fill, None);
        let track = track.child(knob(a, true), name("tl-lo")).child(knob(b, false), name("tl-hi"));
        // つかむ所は、両端の取っ手の外の端まで（帯の幅だけだと、端の取っ手の半分がつかめない）
        let track = Row::new(div()).child(track.done(), name("tl-track")).done();
        let track = div().mx(u(-KNOB)).px(u(KNOB)).child(track).on_mouse_down(MouseButton::Left, grab);
        let marks = sl::axis(&bins, unit).into_iter().map(|(t, k)| {
            // 柱の少ない区切りの名は、隣の名に重なるので出さない
            let show = k as f32 / n >= 0.12;
            let d = div().flex_none().w(relative(k as f32 / n)).overflow_hidden().text_size(u(11.5)).text_color(hex(pal::MUTED));
            d.border_l_1().border_color(hex(pal::LINE)).pl(u(3.)).h(u(16.)).when(show, |d| d.child(line(t)))
        });
        let axis = div().flex().children(marks);
        // 取っ手が端で切れないように、山と帯と目盛りを同じだけ内側へ
        let body = Row::new(div().flex().flex_col().gap(u(4.)).px(u(KNOB))).child(hill.done(), None).child(track, None).child(axis, None);
        out.push(body.done().into_any_element());
        out
    }
}

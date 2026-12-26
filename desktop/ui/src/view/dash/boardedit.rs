//! 組む所の合わせた表（段 G2c-4j。今の画面の dashboard-editor.js の boardHtml・lookHtml・groupActsHtml）:
//! 「表全体」の札（形・行・設備のまとめ・並び・見出し・連動・行の札）と、まとまりの札のデザイン（見せ方・色・しきい値・計の列・見出し）。
//! 決まりは model::boardedit が持ち、ここは描いて押した物を DeAct::Board につなぐ。行の札を引く層は view::dash::esplit（並びの ⋮⋮ と同じ物）。

use super::compose::{check_label, de_row, hint, icon_btn, press, Cx, DeAct, DeFields, LabelLine, DE_GTITLE, DE_LALERT, DE_LWARN, SUB_INK};
use super::Dashboard;
use crate::model::boardedit::{self as be, Act, GroupVm, RowGroup, RowItem, Whole};
use crate::model::compose::Vm;
use crate::model::esplit::{EoDrag, EoWhat};
use crate::probe::{self, Row};
use crate::theme::{pal, u};
use crate::view::look::frame_icon;
use crate::widgets::{edit_field, hex, line, path_icon};
use gpui::prelude::*;
use gpui::{div, Div, FontWeight, SharedString, Window};

/// 行の札の並びの幅の上限と、札の高さ（.de-rows・.de-rowi）
const ROWS_W: f32 = 380.;
const ROW_H: f32 = 30.;
/// 見せ方の絵の色（.lk-*: 濃淡の地・帯の 3 色と残り・点の線・信号の緑）
const LK_REST: u32 = 0xe4e9ee;
const LK_HEAT: u32 = 0xb6d0ce;
const LK_BAND: [(f32, u32); 4] = [(0.35, 0x3a6db0), (0.27, 0xc27a1e), (0.2, 0x159483), (0.18, LK_REST)];
const LK_AXIS: u32 = 0xc9d4de;
const LK_OK: u32 = 0x1d6b46;

fn act(a: Act) -> DeAct {
    DeAct::Board(a)
}

/// 見せ方の絵（枠の絵の箱 18×14 の中に、その見せ方の小さな形）。
fn look_icon(k: &str) -> Div {
    let b = frame_icon("card").w(u(22.)).relative().overflow_hidden().flex().items_center().justify_center();
    let word = |t: &'static str, ink: u32| div().text_size(u(9.)).font_weight(FontWeight::EXTRA_BOLD).text_color(hex(ink)).child(t);
    match k {
        "bar" => b.child(div().w_full().h(u(5.)).bg(hex(LK_REST)).child(div().h_full().w(gpui::relative(0.62)).bg(hex(pal::H_INPUT)))),
        "heat" => b.bg(hex(LK_HEAT)),
        "num" => b.child(word("12", pal::INK)),
        "share" => b.child(word("%", pal::INK)),
        "stack" => {
            b.child(div().flex().w_full().h(u(6.)).children(LK_BAND.iter().map(|(f, c)| div().h_full().w(gpui::relative(*f)).bg(hex(*c)))))
        }
        "dot" => b
            .child(div().w_full().h(u(1.)).bg(hex(LK_AXIS)))
            .child(div().absolute().left(u(9.)).top(u(3.)).size(u(6.)).rounded(u(3.)).bg(hex(pal::H_INPUT))),
        "signal" => b.child(word("●", LK_OK)),
        _ => b.child(path_icon("M2 14l4-6 4 5 4-7 4 5", 16., hex(pal::H_INPUT))),
    }
}

impl Dashboard {
    /// 「表全体」の札（形 → 行と設備のまとめ → 並び・見出し・連動 → 行の札）。
    pub(super) fn de_board(&mut self, v: &Vm, w: &Whole, main_w: f32, cx: &mut Cx) -> Div {
        let mut col = div().flex().flex_col().gap(u(8.));
        if let Some(x) = &v.vis {
            col = col
                .child(de_row("形", div().items_start()).line(LabelLine::First).child(self.de_vis(x, cx).flex_1().min_w_0(), None).done());
        }
        let sel = self.de_select("de-brows", &w.rows, 128., cx);
        col = col.child(
            de_row("行", div().items_center())
                .line(LabelLine::First)
                .child(sel, Some("de-brows".into()))
                .child(hint("どのまとまりも、この段でそろえます"), None)
                .done(),
        );
        if let Some(eq) = self.de_equip(&v.equip, main_w, cx) {
            col = col.child(eq);
        }
        // 並びとその中身（行の順）を隣に置く
        if let Some(on) = v.slice {
            col = col.child(self.de_slice_row(on, cx));
        }
        if let Some(t) = &w.tree {
            let sel = self.de_select("de-btree", t, 128., cx);
            col = col.child(
                de_row("見出し", div().items_center())
                    .line(LabelLine::First)
                    .child(sel, Some("de-btree".into()))
                    .child(hint("設備グループの見出しの下に行をまとめます（表にも見出しが出ます）"), None)
                    .done(),
            );
        }
        let by = self.de_select("de-border", &w.by, 180., cx);
        let mut r = de_row("並び", div().items_center()).line(LabelLine::First).child(by, Some("de-border".into()));
        if let Some(g) = &w.group {
            r = r.child(self.de_select("de-bgroup", g, 160., cx), Some("de-bgroup".into()));
        }
        col = col.child(r.done());
        col.child(
            de_row("行の順", div().items_start()).line(LabelLine::Top).child(self.bd_rows(&w.list, cx), Some("de-rows".into())).done(),
        )
    }

    /// 行の札の並び（設備グループの見出しがあれば、見出しごとの枠に入れる）。
    fn bd_rows(&mut self, list: &[RowGroup], cx: &mut Cx) -> Div {
        let mut out = Row::new(div().w_full().max_w(u(ROWS_W)).flex().flex_col().gap(u(if list.iter().any(|g| !g.name.is_empty()) {
            8.
        } else {
            4.
        })));
        if list.is_empty() {
            return out.child(hint("数え終えると、行がここに並びます"), None).done();
        }
        let names: Vec<String> = list.iter().filter(|g| !g.none).map(|g| g.name.clone()).collect();
        let mut rank = 0;
        for g in list {
            let keys: Vec<String> = g.items.iter().map(|x| x.key.clone()).collect();
            let mut rows = Row::new(div().flex().flex_col().gap(u(4.)));
            for (k, x) in g.items.iter().enumerate() {
                rank += 1;
                let id = probe::id("de-row", Some(&x.key));
                rows = rows.child(self.bd_row(x, k, rank, &keys, cx), Some(id));
            }
            if g.name.is_empty() {
                out = out.child(rows.done(), None);
                continue;
            }
            let src = self.eo_src(&EoWhat::Group(names.clone()), &g.name);
            let mut head = Row::new(div().flex().items_center().gap(u(6.)).h(u(ROW_H)).px(u(8.)).text_size(u(13.)));
            if let Some(i) = names.iter().position(|n| *n == g.name) {
                let id = probe::id("de-ggrip", Some(&g.name));
                head = head.child(self.eo_grip_of(&g.name, i, EoWhat::Group(names.clone()), cx), Some(id));
            }
            let ink = if g.none { pal::MUTED } else { pal::INK };
            head = head
                .child(div().flex_1().min_w_0().font_weight(FontWeight::BOLD).text_color(hex(ink)).child(line(g.name.clone())), None)
                .child(div().flex_none().text_size(u(12.)).text_color(hex(pal::MUTED)).child(g.count()), None);
            let sub = div().ml(u(22.)).mr(u(6.)).pl(u(8.)).border_l_2().border_color(hex(0xc7d5e6)).child(rows.done());
            let bx = div()
                .rounded(u(8.))
                .border_1()
                .border_color(hex(if src { pal::H_INPUT } else { pal::LINE }))
                .bg(hex(if src { pal::INPUT_SOFT } else { pal::SURFACE_1 }))
                .when(src, |d| d.border_dashed())
                .pb(u(6.))
                .child(div().when(src, |d| d.opacity(0.35)).child(head.done()).child(sub));
            out = out.child(bx, Some(probe::id("de-rgrp", Some(&g.name))));
        }
        out.done()
    }

    /// 行の札 1 つ（番号・⋮⋮・名前・↑↓・出す）。
    fn bd_row(&mut self, x: &RowItem, k: usize, rank: usize, keys: &[String], cx: &mut Cx) -> Div {
        let what = EoWhat::Row(keys.to_vec());
        let src = self.eo_src(&what, &x.key);
        let mut r = Row::new(div().flex().items_center().gap(u(6.)).size_full().when(src, |d| d.opacity(0.35)))
            .child(
                div().flex_none().w(u(19.)).flex().justify_end().text_size(u(12.)).text_color(hex(pal::MUTED)).child(rank.to_string()),
                None,
            )
            .child(self.eo_grip_of(&x.key, k, what, cx), Some(probe::id("de-grip", Some(&x.key))))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(u(13.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(hex(if x.hidden { pal::MUTED } else { pal::INK }))
                    .when(x.hidden, |d| d.line_through())
                    .child(line(x.key.clone())),
                None,
            );
        for (name, g, d, ok) in [("de-rup", "↑", -1i64, x.up), ("de-rdown", "↓", 1, x.down)] {
            let id = probe::id(name, Some(&x.key));
            let b = icon_btn(g, 22., 22., 12., ok);
            r = if ok { r.child(press(b, &id, act(Act::Step(x.key.clone(), d)), cx), Some(id)) } else { r.child(b, Some(id)) };
        }
        let id = probe::id("de-rshow", Some(&x.key));
        r = r.child(press(check_label(!x.hidden, "出す").flex_none(), &id, act(Act::Show(x.key.clone())), cx), Some(id));
        div()
            .h(u(ROW_H))
            .px(u(6.))
            .rounded(u(7.))
            .border_1()
            .border_color(hex(if src { pal::H_INPUT } else { pal::LINE }))
            .when(src, |d| d.border_dashed())
            .bg(hex(if src {
                pal::INPUT_SOFT
            } else if x.hidden {
                pal::SURFACE_3
            } else {
                pal::SURFACE
            }))
            .child(r.done())
    }

    /// まとまりのデザイン（見せ方・色・しきい値・計の列・0 の行に印・見出し）。
    pub(super) fn de_board_look(&mut self, g: &GroupVm, cx: &mut Cx) -> Div {
        let mut looks = Row::new(div().flex().flex_wrap().gap(u(6.)));
        for (k, n, on) in &g.looks {
            let id = probe::id("de-look", Some(k));
            let (bg, edge, ink) =
                if *on { (pal::INPUT_SOFT, pal::H_INPUT, pal::H_INPUT) } else { (pal::EDIT_FIELD, pal::EDIT_LINE, pal::H_META) };
            let d = div()
                .flex()
                .flex_none()
                .items_center()
                .gap(u(6.))
                .h(u(30.))
                .px(u(9.))
                .rounded(u(7.))
                .border_1()
                .border_color(hex(edge))
                .bg(hex(bg))
                .text_size(u(12.5))
                .font_weight(FontWeight::BOLD)
                .text_color(hex(ink))
                .whitespace_nowrap()
                .hover(|s| s.border_color(hex(pal::H_INPUT)))
                .child(look_icon(k))
                .child(*n);
            looks = looks.child(press(d, &id, act(Act::Look(k)), cx), Some(id));
        }
        let mut colors = Row::new(div().flex().gap(u(4.)));
        for (c, x, on) in &g.colors {
            let id = probe::id("de-color", Some(c));
            // 選んだ色は濃い縁と白の内の縁（色だけで区別しない）
            let d = div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(u(24.))
                .rounded(u(6.))
                .bg(hex(*x))
                .text_size(u(11.))
                .font_weight(FontWeight::EXTRA_BOLD)
                .text_color(hex(pal::ON_FILL))
                .when(*on, |d| {
                    let ring = div().absolute().top_0().left_0().size_full().rounded(u(4.)).border_2().border_color(hex(pal::SURFACE));
                    d.relative().border_2().border_color(hex(pal::INK)).child(ring)
                })
                .when(c.is_empty(), |d| d.child("自"));
            colors = colors.child(press(d, &id, act(Act::Color(c)), cx), Some(id));
        }
        let mut col = div()
            .flex()
            .flex_col()
            .gap(u(8.))
            .child(de_row("見せ方", div().items_start()).line(LabelLine::First).child(looks.done(), None).done());
        // 積み上げ帯は列ごとの色（色の欄は無い）
        if !g.colors.is_empty() {
            col = col.child(de_row("色", div().items_center()).child(colors.done(), None).done());
        }
        if let Some(dir) = g.limits {
            let mut r = de_row("", div().items_center());
            for (t, st, id) in [("注意", self.fields.de.lwarn.clone(), "de-lwarn"), ("要対応", self.fields.de.lalert.clone(), "de-lalert")]
            {
                let ring = self.fields.ring(&st);
                r = r.child(small_word(t), None).child(div().w(u(84.)).child(edit_field(&st, 30., 13., ring, false)), Some(id.into()));
            }
            col = col.child(r.child(self.de_select("de-ldir", dir, 128., cx), Some("de-ldir".into())).done());
        }
        let mut r = de_row("", div().items_center());
        if let Some(on) = g.total {
            r = r.child(press(check_label(on, "計の列"), "de-total", act(Act::Total(!on)), cx), Some("de-total".into()));
        }
        let st = self.fields.de.gtitle.clone();
        let ring = self.fields.ring(&st);
        r = r
            .child(press(check_label(g.zero, "0 の行に印"), "de-zero", act(Act::Zero(!g.zero)), cx), Some("de-zero".into()))
            .child(small_word("見出し"), None)
            .child(div().w(u(170.)).child(edit_field(&st, 30., 13., ring, false)), Some("de-gtitle".into()));
        col.child(r.done())
    }

    /* ---- 手 ---- */

    /// いま組んでいるパネルの答え（行の札は、描いている表と同じ答えから）。
    pub(super) fn de_answer(&self) -> Option<serde_json::Value> {
        let c = self.input.edit.as_ref()?.compose.as_ref()?;
        self.input.answers.get(&c.id)?.as_ref().ok().cloned()
    }

    pub(super) fn board_act(&mut self, a: Act, window: &mut Window, cx: &mut Cx) {
        let d = self.de_answer();
        let changed = self.de().is_some_and(|c| c.board_act(a, d.as_ref()));
        self.after_de(None, changed, false, window, cx);
    }

    /// 行の札・グループの見出しを引いて置いた。
    pub(super) fn board_drop(&mut self, g: &EoDrag, to: usize, window: &mut Window, cx: &mut Cx) {
        let d = self.de_answer();
        let Some(c) = self.de() else { return };
        let (moved, msg) = match &g.what {
            EoWhat::Row(_) => (c.drop_row(d.as_ref(), &g.name, to), "並べました（手で並べた順）"),
            EoWhat::Group(_) => (c.drop_row_group(d.as_ref(), &g.name, to), "グループを並べました"),
            EoWhat::Equip => (false, ""),
        };
        self.after_de(moved.then(|| msg.to_string()), moved, false, window, cx);
    }

    /// まとまりの打つ欄（見出し・しきい値）に打った（打つ間に当てる）。
    pub(super) fn board_field(&mut self, i: usize, cx: &mut Cx) {
        let v = self.fields.de.all()[i].read(cx).value().to_string();
        let changed = self.de().is_some_and(|c| match i {
            DE_GTITLE => c.type_gtitle(&v),
            DE_LWARN => c.type_limit("warn", &v),
            DE_LALERT => c.type_limit("alert", &v),
            _ => false,
        });
        if changed {
            self.de_changed(cx);
        }
        cx.notify();
    }

    /// まとまりの打つ欄を組みの字にそろえる（同じ数に読める途中の字・前後の空白は書き換えない）。
    pub(super) fn board_sync(&mut self, window: &mut Window, cx: &mut Cx) {
        let Some(c) = self.input.edit.as_ref().and_then(|e| e.compose.as_ref()).filter(|c| c.in_group()) else { return };
        let ph = c.board_vm(None).group.map(|g| g.placeholder).unwrap_or_default();
        let [title, warn, alert] = c.group_texts();
        let DeFields { gtitle, lwarn, lalert, .. } = &self.fields.de;
        let (gt, nums) = (gtitle.clone(), [(lwarn.clone(), warn), (lalert.clone(), alert)]);
        if gt.read(cx).value().trim() != title {
            Self::set_field(&gt, &title, window, cx);
        }
        gt.update(cx, |s, cx| s.set_placeholder(ph, window, cx));
        for (st, want) in nums {
            let now = st.read(cx).value().to_string();
            if now != want && now.trim().parse::<f64>().ok() != want.parse::<f64>().ok() {
                Self::set_field(&st, &want, window, cx);
            }
        }
    }

    /// 引いている札の横に出す写しの字（名前と、入る番目か、置ける所の案内）。
    pub(super) fn board_ghost(&self, g: &EoDrag) -> (String, bool) {
        let d = self.de_answer();
        let c = self.input.edit.as_ref().and_then(|e| e.compose.as_ref());
        match (&g.what, g.to) {
            (EoWhat::Row(_), Some(to)) => {
                let n = c.and_then(|c| c.row_slot(d.as_ref(), &g.name, to)).unwrap_or(to) + 1;
                (format!("◀ ここへ {n} 番目"), true)
            }
            (EoWhat::Group(_), Some(to)) => (format!("◀ ここへ {} 番目のグループ", to + 1), true),
            (EoWhat::Group(_), None) => ("グループの並びの中へ".into(), false),
            _ => ("同じグループの中へ".into(), false),
        }
    }
}

fn small_word(t: &'static str) -> Div {
    div().flex_none().text_size(u(12.5)).text_color(hex(SUB_INK)).child(t)
}

/// 選ぶ欄で選んだ物がこの組みの物か。
pub(super) fn owns(name: &str) -> bool {
    be::SELECTS.contains(&name)
}

/// 札の足の「外す」の字（合わせるデータ・合わせた表のまとまり）。
pub(super) fn del_word(board: bool) -> SharedString {
    if board { "このまとまりを外す" } else { "このデータを外す" }.into()
}

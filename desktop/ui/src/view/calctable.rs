//! 計算の画面の表（段 G6-1）: 表のタブ・「列表示」の面・CSV・打てる表。
//!
//! - No.・設備は左に、見出しは上に留まる（1 つの送る箱の中で、送った量だけずらして描く）
//! - セルは押すと打てる（打つ欄は 1 つを使い回す）。Tab・Shift+Tab で左右、Enter・↑↓ で上下の打てるセルへ、Esc で終わる
//! - 列は見出しか「列表示」の面の行を引いて、同じまとまりの中で並べ替える

use super::calc::{Calc, Cx, Pop, EDIT_BG, LEFT, RO_BG};
use super::dash::OwnTab;
use super::dnd::{listen, ON_LINE};
use crate::model::calc::{face, Face, Fold, Line, Mark, Show};
use crate::model::calccol::{self, group_start, Col, Kind, PanelRow, View};
use crate::probe::{self, Probes, Row};
use crate::save;
use crate::theme::{fs, pal, u, zoom, GAP, RADIUS};
use crate::widgets::{
    alpha, checkbox, drop_list, drop_right, drop_shadow, ghost_btn, ghost_off, hex, line, long_list, ringed, select_list, select_opt,
    text_w,
};
use gpui::prelude::*;
use gpui::{div, px, AnyElement, Div, Focusable, FontWeight, MouseButton, MouseDownEvent, Stateful, TextAlign, Window};
use gpui_component::input::Input;
use gpui_component::scroll::{Scrollbar, ScrollbarMode};
use gpui_component::tooltip::Tooltip;

/// 打つセル（行・列）。
pub(super) type Cell = (usize, &'static str);

/// 引いている列（列・引き始めた x と y・引き始めたか・落とす所〈列と、後ろか〉・縦に引くか〈面の行〉）。
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Drag {
    key: &'static str,
    start: (f32, f32),
    on: bool,
    to: Option<(&'static str, bool)>,
    panel: bool,
}

const HEAD: f32 = 44.;
const ROLL: f32 = 10.;
const TEXT: f32 = 13.5;
/// 自動の値の地
const AUTO_BG: u32 = 0xeef7f6;
/// 一致の行の字（緑を重ねた地の上でも読める濃さ）
const MATCH_INK: u32 = 0x0f5c37;
/// 赤い行の上の「発見」などの札の字
const MARK_INK: u32 = 0x364550;
/// 候補ロールの札（地・枠・字）
const CAND: (u32, u32, u32) = (0xe9f2f5, 0xbcd7de, 0x1c4a5e);
/// 候補ロールを畳むときに残す本数
const CANDS: usize = 4;
const HEAD_BG: u32 = 0xf7f9fb;

fn cell_id(no: usize, key: &str) -> String {
    format!("cx-cell={no}:{key}")
}

/// 1 行の高さ（25 行が窓に入る高さ。24〜34）。
fn row_h(window: &Window) -> f32 {
    let vh = window.viewport_size().height.as_f32() / zoom();
    ((0.95 * vh - 200.) / 25.).clamp(24., 34.)
}

fn tone(t: calccol::Tone) -> u32 {
    match t {
        calccol::Tone::Input => pal::H_INPUT,
        calccol::Tone::Xfer => pal::H_XFER,
        calccol::Tone::Pitch => pal::H_PITCH,
        calccol::Tone::Meta => pal::H_META,
    }
}

impl Calc {
    /// 打つセルのキー（Tab・Enter・矢印・Esc）。打つ欄より先に受ける。
    pub(super) fn cell_keys(window: &mut Window, cx: &mut Cx) {
        let me = cx.entity().downgrade();
        let _ = window;
        cx.intercept_keystrokes(move |e, window, cx| {
            let m = &e.keystroke.modifiers;
            if m.control || m.alt || m.platform {
                return;
            }
            let (row, col) = match (e.keystroke.key.as_str(), m.shift) {
                ("tab", back) => (0, if back { -1 } else { 1 }),
                ("enter" | "down", false) => (1, 0),
                ("enter", true) | ("up", false) => (-1, 0),
                ("escape", _) => (0, 0),
                _ => return,
            };
            let Some(me) = me.upgrade() else { return };
            let took = me.update(cx, |me, cx| {
                let Some(at) = me.cell.filter(|_| me.cell_in.read(cx).focus_handle(cx).is_focused(window)) else { return false };
                match me.beside(at, row, col).filter(|_| (row, col) != (0, 0)) {
                    Some(to) => me.start(to, window, cx),
                    None if (row, col) == (0, 0) => me.stop(window, cx),
                    None => {}
                }
                true
            });
            if took {
                cx.stop_propagation();
            }
        })
        .detach();
    }

    /// 隣の打てるセル（選ぶセルは飛ばす。端では None）。
    fn beside(&self, (row, key): Cell, down: i32, right: i32) -> Option<Cell> {
        let cols: Vec<&str> =
            self.memo.cols(self.s.view).iter().filter(|c| matches!(c.kind, Kind::Text | Kind::Num)).map(|c| c.key).collect();
        let rows = self.s.fold().filter(|f| !f.open).map_or(self.s.rows.len(), |f| f.start) as i32;
        let n = cols.len() as i32;
        let at = (row as i32 + down) * n + cols.iter().position(|k| *k == key)? as i32 + right;
        (at >= 0 && at < rows * n).then(|| ((at / n) as usize, calccol::col(cols[(at % n) as usize]).map_or("", |c| c.key)))
    }

    /// セルを打ち始める（中身を全部選ぶ。そのまま打てば替わる）。
    fn start(&mut self, at: Cell, window: &mut Window, cx: &mut Cx) {
        let t = self.s.rows[at.0].text(at.1);
        (self.cell, self.pop) = (Some(at), None);
        self.cell_in.update(cx, |st, cx| {
            st.set_value(t, window, cx);
            st.focus(window, cx);
            st.select_all(window, cx);
        });
        cx.set_global(OwnTab(self.cell_in.read(cx).focus_handle(cx)));
        self.bring(at, window);
        cx.notify();
    }

    fn stop(&mut self, window: &mut Window, cx: &mut Cx) {
        self.cell = None;
        window.blur(cx);
        cx.notify();
    }

    /// 打つセルが見えるように送る。
    fn bring(&mut self, (row, key): Cell, window: &Window) {
        let cols = self.memo.cols(self.s.view);
        let ws = calccol::widths(&cols, self.room(window));
        let Some(i) = cols.iter().position(|c| c.key == key) else { return };
        let (still, z): (f32, f32) = (ws.iter().zip(&cols).filter(|(_, c)| c.fixed()).map(|(w, _)| w).sum(), zoom());
        let (x, w) = (ws[..i].iter().sum::<f32>(), ws[i]);
        let (y, h) = (HEAD + row as f32 * row_h(window), row_h(window));
        let view = self.roll.bounds().size;
        let (vw, vh) = (view.width.as_f32() / z - ROLL, view.height.as_f32() / z - ROLL);
        let o = self.roll.offset();
        let (mut ox, mut oy) = (-o.x.as_f32() / z, -o.y.as_f32() / z);
        if !cols[i].fixed() {
            ox = ox.min(x - still).max(x + w - vw);
        }
        oy = oy.min(y - HEAD).max(y + h - vh);
        self.roll.set_offset(gpui::point(px(-ox.max(0.) * z), px(-oy.max(0.) * z)));
    }

    /// 表に使える幅。
    fn room(&self, window: &Window) -> f32 {
        window.viewport_size().width.as_f32() / zoom() - LEFT - 3. * GAP - ROLL
    }

    // ---- 右の枠 ----

    pub(super) fn sheet(&mut self, window: &Window, cx: &mut Cx) -> AnyElement {
        let d = div().relative().flex().flex_col().flex_1().min_w_0().h_full().bg(hex(pal::SURFACE)).rounded(u(RADIUS)).overflow_hidden();
        d.shadow(vec![drop_shadow(0., 4., 18., alpha(0x142837, 0.08))])
            .child(self.tools(window, cx))
            .children(self.error.clone().map(|e| {
                let d = div().flex().flex_none().gap(u(6.)).px(u(12.)).py(u(7.)).bg(hex(pal::DANGER_BG)).text_color(hex(0xb23b3b));
                d.border_b_1().border_color(hex(pal::DANGER_LINE)).text_size(u(fs::SM)).child("⚠").child(div().flex_1().child(e))
            }))
            .child(self.table(window, cx))
            .child(self.explain_el(window, cx))
            .into_any_element()
    }

    /// 上の段: 表のタブ・色の見方・列表示・CSV。
    fn tools(&self, window: &Window, cx: &mut Cx) -> Div {
        let mut tabs = Row::new(div().flex().gap(u(2.)).p(u(3.)).rounded(u(9.)).bg(hex(pal::BG)));
        for v in View::ALL {
            let on = v == self.s.view;
            let t =
                div().id(("calc-view", v as usize)).px(u(16.)).py(u(5.)).rounded(u(7.)).text_size(u(fs::SM)).font_weight(FontWeight::BOLD);
            let t = if on {
                t.bg(hex(pal::SURFACE)).text_color(hex(pal::H_INPUT)).shadow(vec![drop_shadow(0., 1., 3., alpha(0x142837, 0.15))])
            } else {
                t.text_color(hex(pal::MUTED)).cursor_pointer().hover(|s| s.text_color(hex(pal::INK)))
            };
            let t = t.child(v.label()).on_click(cx.listener(move |me, _, _, cx| {
                (me.s.view, me.cell, me.pop) = (v, None, None);
                me.retell(cx);
                cx.notify();
            }));
            tabs = tabs.child(t, Some(probe::id("view", Some(v.key()))));
        }
        let key = |bg: u32, edge: u32, t: &'static str| {
            let sw = div().flex_none().size(u(14.)).rounded(u(3.)).border_1().bg(hex(bg)).border_color(hex(edge));
            div().flex().items_center().gap(u(5.)).child(sw).child(t)
        };
        let legend = div().flex().items_center().gap(u(12.)).text_size(u(fs::XS)).text_color(hex(pal::MUTED));
        let legend = legend.child(key(EDIT_BG, pal::EDIT_LINE, "入力可")).child(key(RO_BG, pal::LINE, "自動計算")).child(key(
            0xfdeee9,
            pal::DANGER,
            "発見設備",
        ));
        let open = self.pop == Some(Pop::Cols);
        let cols = ghost_btn(if open { "列表示 ▴" } else { "列表示 ▾" }).id("colBtn").cursor_pointer();
        let cols = cols.on_click(cx.listener(|me, _, _, cx| me.toggle(Pop::Cols, cx)));
        let can = self.s.result.is_some();
        let csv = if can { ghost_btn("CSV出力") } else { ghost_off("CSV出力") }.id("exportCsv");
        let csv = csv.tooltip(move |w, cx| {
            let t = if can {
                "見せている列を、そのまま CSV のファイルに出します"
            } else {
                "ロットを取り込んで計算すると、CSV に出せます"
            };
            Tooltip::new(t).build(w, cx)
        });
        let csv = csv.when(can, |d| d.cursor_pointer().on_click(cx.listener(|me, _, _, cx| me.csv(cx))));
        let menu = Row::new(div().relative().flex_none()).child(cols, Some("colBtn".into())).done();
        let menu =
            menu.children(open.then(|| div().absolute().right_0().bottom_0().size_0().child(drop_right(30., self.panel(window, cx), 3))));
        let d = div().flex().flex_none().items_center().gap(u(10.)).px(u(12.)).py(u(8.)).border_b_1().border_color(hex(pal::LINE_SOFT));
        let csv = Row::new(div().flex_none()).child(csv, Some("exportCsv".into())).done();
        d.child(tabs.done()).child(div().flex_1()).child(legend).child(menu).child(csv)
    }

    fn csv(&mut self, cx: &mut Cx) {
        if let Some((name, text)) = self.s.csv(&self.memo.cols(self.s.view)) {
            save::text(cx, &name, text);
        }
    }

    /// 「列表示」の面。
    fn panel(&self, window: &Window, cx: &mut Cx) -> AnyElement {
        let (v, p) = (self.s.view, self.memo.panel(self.s.view));
        let head = div().px(u(8.)).pb(u(6.)).text_size(u(fs::XS)).text_color(hex(pal::MUTED)).child(p.title);
        let head = head.child(div().text_color(hex(pal::QUIET)).child("ドラッグか ▲▼ で並べ替え（まとまりの中）"));
        let mut list = div().id("calc-cols").flex().flex_col();
        for (name, rows) in p.groups {
            let h = div().px(u(8.)).pt(u(8.)).pb(u(2.)).text_size(u(fs::XS)).font_weight(FontWeight::BOLD).text_color(hex(pal::H_INPUT));
            list = list.child(h.child(name));
            let mut l = Row::new(div().flex().flex_col());
            for r in rows {
                let id = probe::id("cp-row", Some(r.key));
                l = l.child(self.panel_row(r, cx), Some(id));
            }
            list = list.child(l.done());
        }
        let back = div().id("cp-reset").flex().items_center().h(u(26.)).px(u(10.)).rounded(u(6.)).border_1().border_color(hex(pal::LINE));
        let back = back.text_size(u(fs::XS)).text_color(hex(pal::MUTED)).child("並びを元に戻す");
        let back = if p.moved {
            back.cursor_pointer().hover(|s| s.border_color(hex(pal::H_INPUT)).text_color(hex(pal::H_INPUT))).on_click(cx.listener(
                move |me, _, _, cx| {
                    let m = me.memo.plain(v);
                    me.keep(m, cx);
                },
            ))
        } else {
            back.bg(hex(pal::PLAIN_SOFT)).border_color(hex(pal::PLAIN_SOFT))
        };
        let foot = Row::new(div().flex().justify_end().mt(u(6.)).pt(u(6.)).px(u(8.)).border_t_1().border_color(hex(pal::LINE_SOFT)));
        // 窓の下まで使い、入り切らなければ送り棒を出す（題と足元の分を引く）
        let high = window.viewport_size().height.as_f32() / zoom() - 230.;
        let list = long_list(list, &self.pop_roll, high);
        let d = div().flex().flex_col().w(u(302.)).p(u(8.)).rounded(u(10.)).border_1().border_color(hex(pal::LINE));
        let d = d.bg(hex(pal::SURFACE)).shadow(vec![drop_shadow(0., 4., 18., alpha(0x142837, 0.18))]).occlude();
        d.child(head)
            .child(list)
            .child(foot.child(back, Some("cp-reset".into())).done())
            .on_mouse_down_out(self.away("colBtn", cx))
            .into_any_element()
    }

    fn panel_row(&self, r: PanelRow, cx: &mut Cx) -> Div {
        let (v, key, on) = (self.s.view, r.key, r.on);
        let grip = div().id(("cp-grip", key_no(key))).flex_none().w(u(16.)).text_size(u(15.)).text_color(hex(pal::MUTED)).cursor_grab();
        let grip = grip.pt(u(4.)).child("⠿").on_mouse_down(MouseButton::Left, cx.listener(move |me, e, _, cx| me.grab(key, true, e, cx)));
        let check =
            div().id(("cp-on", key_no(key))).flex().flex_1().min_w_0().items_center().gap(u(8.)).py(u(4.)).px(u(4.)).cursor_pointer();
        let check = check.child(checkbox(on, false, false)).child(line(r.label)).on_click(cx.listener(move |me, _, _, cx| {
            let m = me.memo.show(v, key, !on);
            me.keep(m, cx);
        }));
        let step = |down: bool, can: bool| {
            let b = div().id((if down { "cp-down" } else { "cp-up" }, key_no(key))).flex().flex_none().items_center().justify_center();
            let b = b.size(u(22.)).rounded(u(5.)).border_1().border_color(gpui::transparent_black()).text_size(u(11.));
            let b = b.text_color(hex(if can { pal::MUTED } else { 0xc9d2d9 })).child(if down { "▼" } else { "▲" });
            if !can {
                return b;
            }
            let b = b.cursor_pointer().hover(|s| s.border_color(hex(pal::LINE)).bg(hex(pal::SURFACE_3)).text_color(hex(pal::H_INPUT)));
            b.on_click(cx.listener(move |me, _, _, cx| {
                if let Some(m) = me.memo.stepped(v, key, down) {
                    me.keep(m, cx);
                }
            }))
        };
        let (up, down) = (step(false, r.up), step(true, r.down));
        let d = Row::new(div().relative().flex().items_center().gap(u(2.)).px(u(4.)).rounded(u(6.)).text_size(u(fs::SM)));
        let d = d
            .child(grip, Some(probe::id("cp-grip", Some(key))))
            .child(check, Some(probe::id("cp-on", Some(key))))
            .child(up, Some(probe::id("cp-up", Some(key))))
            .child(down, Some(probe::id("cp-down", Some(key))));
        let d = d.done().hover(|s| s.bg(hex(0xeef4f7)));
        self.drop_line(d, key, true)
    }

    // ---- 引いて並べ替える ----

    fn grab(&mut self, key: &'static str, panel: bool, e: &MouseDownEvent, cx: &mut Cx) {
        self.drag = Some(Drag { key, start: (e.position.x.as_f32(), e.position.y.as_f32()), on: false, to: None, panel });
        cx.stop_propagation();
        cx.notify();
    }

    /// 落とす所の線と、引いている物の淡い色。
    fn drop_line(&self, d: Div, key: &str, panel: bool) -> Div {
        let Some(g) = self.drag.as_ref().filter(|g| g.on && g.panel == panel) else { return d };
        let mark = g.to.filter(|t| t.0 == key).map(|(_, after)| {
            let l = div().absolute().bg(hex(ON_LINE));
            match (panel, after) {
                (true, false) => l.left_0().right_0().top(px(-1.)).h(u(2.)),
                (true, true) => l.left_0().right_0().bottom(px(-1.)).h(u(2.)),
                (false, false) => l.top_0().bottom_0().left_0().w(u(3.)),
                (false, true) => l.top_0().bottom_0().right_0().w(u(3.)),
            }
        });
        d.when(g.key == key, |d| d.opacity(0.45)).children(mark)
    }

    /// 引いている間だけ置く、指の動きを受ける物。
    pub(super) fn drag_ear(&self, cx: &mut Cx) -> impl IntoElement {
        let (a, b) = (cx.entity(), cx.entity());
        listen(
            move |x, y, held, _, cx| a.update(cx, |me, cx| if held { me.dragged(x, y, cx) } else { me.dropped(cx) }),
            move |_, cx| b.update(cx, |me, cx| me.dropped(cx)),
        )
    }

    fn dragged(&mut self, x: f32, y: f32, cx: &mut Cx) {
        let v = self.s.view;
        let Some(g) = &mut self.drag else { return };
        if !g.on && (x - g.start.0).hypot(y - g.start.1) < 5. {
            return;
        }
        g.on = true;
        let name = if g.panel { "cp-row" } else { "cx-head" };
        let p = cx.try_global::<Probes>();
        let under = |k: &&'static str| {
            let id = format!("{name}={k}");
            let b = p.and_then(|p| p.0.get(&id))?;
            let at = gpui::point(px(x), px(y));
            let seen = p.and_then(|p| p.1.get(&id)).is_none_or(|c| c.contains(&at));
            let after = if g.panel { y > b.center().y.as_f32() } else { x > b.center().x.as_f32() };
            (b.contains(&at) && seen).then_some((*k, after))
        };
        g.to = self.memo.ordered(v).iter().filter(|k| **k != g.key && v.same_group(g.key, k)).find_map(under);
        cx.notify();
    }

    fn dropped(&mut self, cx: &mut Cx) {
        if let Some((key, (to, after))) = self.drag.take().and_then(|g| Some((g.key, g.to?))) {
            if let Some(m) = self.memo.moved(self.s.view, key, to, after) {
                self.keep(m, cx);
            }
        }
        cx.notify();
    }

    // ---- 表 ----

    fn table(&self, window: &Window, cx: &mut Cx) -> AnyElement {
        let f = face(&self.s, &self.memo);
        let ws = calccol::widths(&f.cols, self.room(window));
        let (h, full, z) = (row_h(window), ws.iter().sum::<f32>(), zoom());
        let o = self.roll.offset();
        let (sx, sy) = (-o.x.as_f32() / z, -o.y.as_f32() / z);
        let fold = self.cands_over(&f, &ws, h, window);
        let at = Place { cols: &f.cols, ws: &ws, h, sx, fold };
        let mut body = div().relative().flex().flex_col().w(u(full)).pt(u(HEAD));
        let bar = |f: &Fold, cx: &mut Cx| {
            Row::new(div().flex()).child(fold_row(f, sx, self.room(window) + ROLL, cx), Some("fold-btn".into())).done()
        };
        for (i, l) in f.lines.iter().enumerate() {
            if let Some(b) = f.fold.as_ref().filter(|b| b.start == i) {
                body = body.child(bar(b, cx));
            }
            body = body.child(self.row(l, &at, cx));
        }
        if let Some(b) = f.fold.as_ref().filter(|b| b.start >= f.lines.len()) {
            body = body.child(bar(b, cx));
        }
        // 横へ送るときだけ、最後の行を送り棒の上に出す
        let wide = full > self.room(window) + ROLL;
        // 見出しは最後に置く（行の上に描く）
        body = body.child(self.head(&at, cx).absolute().left_0().top(u(sy)));
        let list = div()
            .id("calc-table")
            .flex_initial()
            .w_full()
            .min_h_0()
            .overflow_scroll()
            .track_scroll(&self.roll)
            .child(body.when(wide, |d| d.pb(u(ROLL))));
        let down = skin(Scrollbar::vertical(&self.roll).id("calc-roll-y"), pal::SURFACE_4);
        let side = skin(Scrollbar::horizontal(&self.roll).id("calc-roll-x"), pal::SURFACE_4);
        // 表は中身の高さまで。下の 3D が開いている間は、足りなければ表の中で送る
        let d = div().relative().flex().flex_col().min_h(u(h * 4. + 50.));
        let d = if self.explain.open { d.flex_initial() } else { d.flex_1() }.child(list);
        d.child(div().absolute().inset_0().child(down)).child(div().absolute().inset_0().child(side)).into_any_element()
    }

    /// 候補ロールを全部出すと、表が窓の下からはみ出すか（札の折り返しを数えて見積もる）。
    fn cands_over(&self, f: &Face, ws: &[f32], h: f32, window: &Window) -> bool {
        let Some(k) = f.cols.iter().position(|c| c.kind == Kind::Cands) else { return false };
        let tall = |v: &Show| {
            let Show::Cands(all) = v else { return h };
            let (mut lines, mut x) = (1., 0.);
            for (t, _) in all {
                let w = text_w(window, t, fs::XS, false) + 16. + 3.;
                if x > 0. && x + w > ws[k] - 16. {
                    (lines, x) = (lines + 1., 0.);
                }
                x += w;
            }
            h.max(lines * 20. + 2.)
        };
        // 表の上にある物（見出し帯・道具の段）と、畳みの行・送り棒
        let room = window.viewport_size().height.as_f32() / zoom() - 118. - HEAD - 30. - ROLL;
        let room = room - if self.explain.open { super::explain::LOW } else { 40. };
        f.lines.iter().map(|l| tall(&l.cells[k])).sum::<f32>() > room
    }

    fn head(&self, at: &Place, cx: &mut Cx) -> Div {
        let mut d = Row::new(div().relative().flex().h(u(HEAD)).bg(hex(HEAD_BG)).border_b_1().border_color(hex(pal::LINE))).sideways();
        let mut left = div().absolute().top_0().left(u(at.sx)).flex().h_full().bg(hex(HEAD_BG));
        for (i, (c, w)) in at.cols.iter().zip(at.ws).enumerate() {
            let name = div().text_size(u(fs::SM)).line_height(u(16.)).child(c.name);
            let unit =
                div().text_size(u(11.)).line_height(u(13.)).font_weight(FontWeight::SEMIBOLD).text_color(hex(pal::MUTED)).child(c.unit);
            let e = div().relative().flex().flex_col().items_center().justify_center().flex_none().w(u(*w)).h(u(HEAD - 1.)).pt(u(3.));
            // 数の列は、名も数と同じ右の端にそろえる
            let e = e.when(matches!(c.kind, Kind::Num | Kind::Calc(_)), |d| d.items_end().pr(u(8.)));
            let e = e.font_weight(FontWeight::BOLD).whitespace_nowrap().child(name).children((!c.unit.is_empty()).then_some(unit));
            let e = e.child(div().absolute().top_0().left_0().right_0().h(u(3.)).bg(hex(tone(c.tone))));
            let e = e.when(group_start(self.s.view, at.cols, i), |d| d.border_l_1().border_color(hex(pal::LINE)));
            if c.fixed() {
                left = left.child(e);
                d = d.child(div().flex_none().w(u(*w)), None);
                continue;
            }
            let key = c.key;
            let e = self.drop_line(e, key, false).id(("cx-head", key_no(key))).cursor_grab().hover(|s| s.bg(hex(0xeaf0f4)));
            let e = e.when(self.drag.is_none(), |d| {
                d.tooltip(|w, cx| Tooltip::new("引いて並べ替え（同じまとまりの中）。出す列は「列表示」で選びます").build(w, cx))
            });
            let e = e.on_mouse_down(MouseButton::Left, cx.listener(move |me, e, _, cx| me.grab(key, false, e, cx)));
            d = d.child(e, Some(probe::id("cx-head", Some(key))));
        }
        div().child(d.done()).child(left.border_r_1().border_color(hex(pal::LINE)))
    }

    fn row(&self, l: &Line, at: &Place, cx: &mut Cx) -> AnyElement {
        // 一致は緑、発見は赤を、地の上に薄く重ねる。指の下は青緑
        let wash = match (l.matched, l.found) {
            (true, _) => Some(alpha(pal::OK, 0.2)),
            (_, true) => Some(alpha(pal::DANGER, 0.08)),
            _ => None,
        };
        let group = gpui::SharedString::from(format!("calc-row-{}", l.no));
        let veil = || div().absolute().inset_0().when_some(wash, |d, w| d.bg(w));
        let veil = || veil().group_hover(group.clone(), |s| s.bg(alpha(pal::H_XFER, if wash.is_some() { 0.2 } else { 0.07 })));
        let mut d = Row::new(div().relative().flex().min_h(u(at.h)).border_b_1().border_color(hex(pal::LINE_SOFT))).sideways();
        let mut left = Row::new(div().absolute().top_0().bottom(px(1.)).left(u(at.sx)).flex().border_r_1().border_color(hex(pal::LINE)));
        for (i, ((c, w), v)) in at.cols.iter().zip(at.ws).zip(&l.cells).enumerate() {
            let name: Option<gpui::SharedString> = match c.kind {
                Kind::No => Some(probe::id("cx-row", Some(&l.no.to_string()))),
                _ => c.editable().then(|| cell_id(l.no, c.key).into()),
            };
            let e = self.cell_el(c, l, v, at.fold, cx).w(u(*w)).child(veil());
            // 打つ欄のほかを押すと、下の 3D の起点（ピッチは見る工程）が替わる
            let no = l.no as i64;
            let e = if !c.editable() { e.on_click(cx.listener(move |me, _, _, cx| me.row_picked(no, cx))) } else { e };
            if c.fixed() {
                left = left.child(e, name);
                d = d.child(div().flex_none().w(u(*w)), None);
            } else {
                d = d.child(e.when(group_start(self.s.view, at.cols, i), |d| d.border_l_1().border_color(hex(pal::LINE))), name);
            }
        }
        div().relative().group(group.clone()).child(d.done()).child(left.done()).into_any_element()
    }

    fn cell_el(&self, c: &Col, l: &Line, v: &Show, fold: bool, cx: &mut Cx) -> Stateful<Div> {
        let no = l.no;
        let d = div().id(("cx", no * 64 + key_no(c.key))).relative().flex().flex_none().items_center().text_size(u(TEXT));
        let calm = d.bg(hex(RO_BG)).text_color(hex(pal::RO_INK)).px(u(8.)).justify_end();
        let strong = l.matched && matches!(c.key, "transfer_distance_m" | "agreement_percent");
        match v {
            Show::Edit { text, auto, tip } => self.edit_el(c, l, (text, *auto, tip), calm, cx),
            Show::Ro(t) if c.kind == Kind::No => {
                let (ink, edge) = match (l.matched, l.found) {
                    (true, _) => (MATCH_INK, Some(pal::OK)),
                    (_, true) => (pal::DANGER, Some(pal::DANGER)),
                    _ => (pal::QUIET, None),
                };
                let d = calm.bg(hex(pal::SURFACE)).text_color(hex(ink)).font_weight(FontWeight::BOLD).child(t.clone());
                d.children(edge.map(|e| div().absolute().left_0().top_0().bottom_0().w(u(4.)).bg(hex(e))))
            }
            Show::Ro(t) => calm
                .justify_start()
                .child(line(t.clone()))
                .tooltip(|w, cx| Tooltip::new("LotDsp から取り込んだ値（直しません）").build(w, cx)),
            Show::Calc(t) if c.kind == Kind::Word => calm.justify_center().child(t.clone()),
            Show::Calc(t) => calm.when(strong, |d| d.text_color(hex(MATCH_INK)).font_weight(FontWeight::EXTRA_BOLD)).child(line(t.clone())),
            Show::HeadTail(head) => {
                // 一致の行は緑の地なので、字を濃くする
                let (t, ink) = match (*head, l.matched) {
                    (true, false) => ("頭", pal::H_INPUT),
                    (false, false) => ("尾", pal::H_PITCH),
                    (true, true) => ("頭", 0x26415f),
                    (false, true) => ("尾", 0x1d4a30),
                };
                calm.justify_center().font_weight(FontWeight::BOLD).text_color(hex(ink)).child(t)
            }
            Show::Mark(t, m) => {
                let (bg, ink) = match m {
                    Mark::Ok => (pal::OK, pal::ON_FILL),
                    Mark::No => (0xe9edf0, MARK_INK),
                    Mark::Na => (0xe4e9ed, MARK_INK),
                };
                let b = div().px(u(9.)).rounded(u(999.)).bg(hex(bg)).text_color(hex(ink)).text_size(u(fs::XS)).line_height(u(18.));
                calm.px(u(4.)).justify_center().child(b.font_weight(FontWeight::BOLD).whitespace_nowrap().child(*t))
            }
            Show::Cands(all) if all.is_empty() => calm.justify_start().text_color(hex(pal::MUTED)).child("該当なし"),
            Show::Cands(all) => {
                let mut w = Row::new(div().flex().flex_wrap().gap_x(u(3.)).gap_y(u(2.)).py(u(2.)).min_w_0()).sideways();
                // 全部出すと 1 画面に入らないときは、候補が多い工程を畳む
                let many = fold && all.len() > CANDS + 1;
                let n = if many && !self.cands.contains(&no) { CANDS } else { all.len() };
                for (i, (t, tip)) in all.iter().take(n).enumerate() {
                    let tip = tip.clone();
                    let b = div().id(("cand", no * 256 + i)).px(u(7.)).rounded(u(6.)).border_1().border_color(hex(CAND.1)).bg(hex(CAND.0));
                    let b = b.text_color(hex(CAND.2)).text_size(u(fs::XS)).line_height(u(16.)).whitespace_nowrap().child(t.clone());
                    w = w.child(b.tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx)), None);
                }
                let more = many.then(|| {
                    let t = if n < all.len() { format!("ほか {} 本 ▾", all.len() - n) } else { "畳む ▴".into() };
                    let b = div().id(("cand-more", no)).px(u(6.)).rounded(u(6.)).text_size(u(fs::XS)).line_height(u(18.)).cursor_pointer();
                    let b = b.font_weight(FontWeight::BOLD).text_color(hex(pal::H_INPUT)).hover(|s| s.bg(hex(pal::INPUT_SOFT)));
                    b.child(t).on_click(cx.listener(move |me, _, _, cx| {
                        if !me.cands.remove(&no) {
                            me.cands.insert(no);
                        }
                        cx.notify();
                    }))
                });
                let w = match more {
                    Some(m) => w.child(m, Some(probe::id("cand-more", Some(&no.to_string())))),
                    None => w,
                };
                calm.justify_start().child(w.done())
            }
            Show::Dim => calm,
        }
    }

    /// 打てる・選べるセル。
    fn edit_el(&self, c: &Col, l: &Line, (text, auto, tip): (&str, bool, &str), d: Stateful<Div>, cx: &mut Cx) -> Stateful<Div> {
        let (row, key) = (l.no - 1, c.key);
        let pop = Pop::Pick(row, key);
        let on = self.cell == Some((row, key));
        let ink = match (l.matched, l.found) {
            _ if key != "equipment" => pal::INK,
            (true, _) => MATCH_INK,
            (_, true) => pal::DANGER,
            _ => pal::INK,
        };
        let right = c.kind == Kind::Num;
        let d = d.px(u(2.)).bg(hex(EDIT_BG)).text_color(hex(ink)).when(key == "equipment", |d| d.font_weight(FontWeight::BOLD));
        let tip = tip.to_string();
        let d = d.when(!tip.is_empty() && !on && self.pop.is_none(), |d| d.tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx)));
        // 中の箱（枠は指を置くか、打っている間だけ）
        let b = div().relative().flex().items_center().w_full().h(u(24.)).px(u(5.)).rounded(u(5.)).border_1();
        if on {
            let f = Input::new(&self.cell_in).appearance(false).w_full().px_0().text_size(u(TEXT));
            let f = f.text_align(if right { TextAlign::Right } else { TextAlign::Left });
            return d.child(ringed(b.bg(hex(pal::EDIT_FIELD)).child(f), pal::EDIT_FOCUS));
        }
        let b = b.border_color(gpui::transparent_black()).hover(|s| s.border_color(hex(pal::EDIT_LINE)));
        let b = b.when(auto, |b| b.bg(hex(AUTO_BG)).text_color(hex(pal::LL_TEAL_DARK)).font_weight(FontWeight::BOLD).italic());
        let mark = auto.then(|| {
            let t = div().absolute().not_italic().text_size(u(11.)).line_height(u(12.)).font_weight(FontWeight::MEDIUM);
            // 数は右にそろうので印は左に、字は左にそろうので印は右に置く（重ならない）
            if right { t.left(u(0.)) } else { t.right(u(3.)) }.top(u(5.)).child("自動")
        });
        let Kind::Pick(all, none) = c.kind else {
            // 印の横に収まらない長い値は、少し小さく
            let small = auto && text.len() > 4;
            let b = b.when(right, |b| b.justify_end()).when(small, |b| b.text_size(u(12.)));
            let b = b.child(line(text.to_string())).children(mark);
            return d.cursor_text().child(b).on_click(cx.listener(move |me, _, w, cx| me.start((row, key), w, cx)));
        };
        let open = self.pop.as_ref() == Some(&pop);
        let shown = if text.is_empty() { none } else { text };
        let arrow =
            (!auto).then(|| div().flex_none().text_size(u(12.)).text_color(hex(pal::MUTED)).child(if open { "▴" } else { "▾" }));
        let b = b.child(line(shown.to_string()).flex_1()).children(arrow).children(mark);
        let b = b.when(open, |b| b.border_color(hex(pal::EDIT_FOCUS)));
        let d = d.cursor_pointer().child(b).on_click(cx.listener(move |me, _, _, cx| me.toggle(pop.clone(), cx)));
        if !open {
            return d;
        }
        let (id, now) = (cell_id(l.no, key), if auto { "" } else { text });
        let mut list = Row::new(div().flex().flex_col());
        for (k, o) in all.iter().enumerate() {
            let e = select_opt(if o.is_empty() { none } else { o }, *o == now).id(("cx-opt", k)).cursor_pointer();
            let e = e.on_click(cx.listener(move |me, _, _, cx| {
                me.pop = None;
                me.put((row, key), o, cx);
                cx.stop_propagation();
                cx.notify();
            }));
            list = list.child(e, Some(gpui::SharedString::from(format!("opt:{id}|{o}"))));
        }
        let list = select_list().occlude().not_italic().font_weight(FontWeight::NORMAL).w(u(96.)).child(list.done());
        let list = list.on_mouse_down_out(self.away(&id, cx));
        d.child(div().absolute().left_0().bottom_0().size_0().child(drop_list(28., list, 3)))
    }
}

/// いつも見える送り棒（送れる先があるときだけ出る）。bg は溝の色。
pub(super) fn skin(b: Scrollbar, bg: u32) -> Scrollbar {
    b.mode(ScrollbarMode::Always).styles(move |s| {
        s.track(|t| t.width(u(ROLL)).bg(hex(bg)).border_color(hex(bg)))
            .thumb(|t| t.width(u(6.)).bg(hex(pal::FAINT)))
            .thumb_hover(|t| t.width(u(6.)).bg(hex(pal::MUTED)))
            .thumb_active(|t| t.width(u(6.)).bg(hex(pal::MUTED)))
    })
}

/// 表を描く寸法（列・幅・行の高さ・横に送った量）。
struct Place<'a> {
    cols: &'a [&'static Col],
    ws: &'a [f32],
    h: f32,
    sx: f32,
    /// 候補の多い工程を畳むか（全部出すと 1 画面に入らないときだけ）
    fold: bool,
}

/// 列の番号（描く物の名を 1 つに決める）。
fn key_no(key: &str) -> usize {
    calccol::COLS.iter().position(|c| c.key == key).unwrap_or(0)
}

/// 空き行の畳み（横へ送っても左に留まる）。
fn fold_row(f: &Fold, sx: f32, w: f32, cx: &mut Cx) -> Stateful<Div> {
    let d = div().id("fold-btn").w(u(w)).ml(u(sx)).px(u(12.)).py(u(5.)).text_size(u(fs::XS)).font_weight(FontWeight::SEMIBOLD);
    let d = d.border_b_1().border_color(hex(pal::LINE)).text_color(hex(pal::MUTED)).cursor_pointer();
    d.hover(|s| s.bg(hex(pal::SURFACE_4)).text_color(hex(pal::INK))).child(f.text.clone()).on_click(cx.listener(|me, _, _, cx| {
        me.s.open = !me.s.open;
        cx.notify();
    }))
}

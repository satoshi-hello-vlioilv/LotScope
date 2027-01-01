//! 行で直すマスタの頁: 検索と追加の段・一覧・右の詳細（欄・競合の見比べ・保存の段）。

use super::*;
use crate::model::master::{Cell, Col, Field, Tone};
use crate::widgets::{
    drop_list, edit_field, find_field, ghost_btn, ghost_off, primary_btn, primary_btn_off, seg_part, select_list, select_opt,
};
use gpui_component::input::Textarea;
use gpui_component::scroll::Scrollbar;

const ROW: f32 = 42.;
/// 一覧の送り棒の段
const ROLL: f32 = 10.;
/// 余りを受ける列の最小の幅（これより狭くなるなら、列の余白を詰める）
const GROW: f32 = 120.;
pub(super) const MONO: &str = "Consolas";

impl Master {
    /// 一覧の row 番目が見えるように送る。
    pub(super) fn reveal(&mut self, n: usize) {
        let z = crate::theme::zoom();
        let (top, high) = (-self.roll.offset().y.as_f32() / z, self.roll.bounds().size.height.as_f32() / z);
        let at = n as f32 * ROW;
        let to = if at < top { at } else { (at + ROW - high).max(top) };
        self.roll.set_offset(gpui::point(gpui::px(0.), -u(to)));
    }

    pub(super) fn rows_page(&mut self, def: &'static Def, w: f32, window: &mut Window, cx: &mut Cx) -> Div {
        // 狭い窓では、詳細を少し詰めて一覧に場所を回す
        let side = if w < 1100. { 352. } else { 400. };
        let body = div().flex().flex_1().min_h_0();
        // アクセス権限の「見出しのタブ」は、表と欄の代わりに 1 枚の頁
        let body = match self.by_tabs() {
            true => body.child(self.ta_page(w, window, cx)),
            false => body.child(self.table(def, w - side, window, cx)).child(self.detail(def, side, window, cx)),
        };
        div().flex().flex_col().child(self.tools(window, cx)).child(body)
    }

    fn tools(&self, window: &mut Window, cx: &mut Cx) -> Div {
        if self.tab == Tab::Access && self.by_tabs() {
            let d = div().flex().flex_none().items_center().h(u(52.)).px(u(18.)).border_b_1().border_color(hex(pal::LINE));
            let r = Row::new(d.gap(u(12.))).child(self.modes(cx), None);
            let r = r.child(self.find_box(window, cx).w(u(250.)), Some("masterSearch".into()));
            return self.ta_tools(r, cx);
        }
        let d = div().flex().flex_none().items_center().gap(u(10.)).h(u(52.)).px(u(18.)).border_b_1().border_color(hex(pal::LINE));
        let mut r = Row::new(d);
        if self.tab == Tab::Access {
            r = r.child(self.modes(cx), None);
        }
        r = r.child(self.find_box(window, cx), Some("masterSearch".into()));
        r = r.child(div().text_size(u(13.)).text_color(hex(pal::MUTED)).child(self.count()), None);
        if !self.can_write() {
            let t = div().id("masterRO").px(u(9.)).py(u(2.)).rounded(u(999.)).bg(hex(pal::PLAIN_SOFT)).text_color(hex(pal::PLAIN_INK));
            let t = t.text_size(u(fs::SM)).font_weight(FontWeight::BOLD).child("閲覧のみ");
            return r.child(tip(t, m::read_only_why(&self.me)), None).done();
        }
        r = r.child(div().flex_1(), None);
        let b = if self.down() {
            tip(primary_btn_off("＋ 新規追加").id("masterAddBtn"), DOWN)
        } else {
            primary_btn("＋ 新規追加").id("masterAddBtn").cursor_pointer().on_click(cx.listener(|me, _, _, cx| me.leave(Go::New, cx)))
        };
        r.child(b, Some("masterAddBtn".into())).done()
    }

    /// 検索の欄（左に虫めがね。字があるときだけ、右の端に消す ×）。
    fn find_box(&self, window: &Window, cx: &mut Cx) -> Div {
        let on = self.query.read(cx).focus_handle(cx).is_focused(window);
        find_field(&self.query, (32., 14.), on, true).w(u(340.))
    }

    /// アクセス権限の見方の切り替え（人ごと・見出しのタブ）。
    fn modes(&self, cx: &mut Cx) -> Div {
        let mut r = Row::new(div().flex().flex_none().items_center()).sideways();
        for (i, (key, word)) in [("people", "人ごと"), ("tabs", "見出しのタブ")].into_iter().enumerate() {
            let id = probe::id("mta", Some(key));
            let b = seg_part((i, 2), (key == "tabs") == self.tabs).child(line(word)).id(id.clone());
            r = r.child(b.on_click(cx.listener(move |me, _, _, cx| me.set_tabs(key == "tabs", cx))), Some(id));
        }
        r.done()
    }

    fn count(&self) -> String {
        self.rows.get(&self.tab).map(|r| m::count(self.hits().len(), r.len())).unwrap_or_default()
    }

    /// 列の幅と左右の余白。余りを受ける列の字が入り切らないなら、ほかの列の余白と最小の幅を詰める。
    fn cols(&mut self, def: &'static Def, w: f32, window: &Window) -> (Vec<f32>, f32) {
        let (tab, list) = (self.tab, self.rows.get(&self.tab).map_or(&[][..], Vec::as_slice));
        let (loose, tight, want) = self.wide.entry(tab).or_insert_with(|| {
            let wide = |t: &str, s: f32, b: bool| crate::widgets::text_w(window, t, s, b);
            let of = |tight| m::widths(def, list, tab == Tab::Access, tight, wide);
            (of(false), of(true), m::grow(def, list, wide))
        });
        let left = |v: &[f32]| w - v.iter().sum::<f32>();
        let (v, pad) = if left(loose) >= *want + 10. { (&*loose, 14.) } else { (&*tight, 8.) };
        let rest = left(v).max(GROW);
        (v.iter().map(|x| if *x == 0. { rest } else { *x }).collect(), pad)
    }

    fn table(&mut self, def: &'static Def, w: f32, window: &mut Window, cx: &mut Cx) -> Div {
        let (ws, pad) = self.cols(def, w - ROLL, window);
        let hits = self.hits();
        let wide = |d: Div, i: usize, c: &Col| {
            let d = d.flex().flex_none().items_center().gap(u(6.)).w(u(ws[i])).px(u(pad)).overflow_hidden();
            d.when(!c.unit.is_empty(), |d| d.justify_end())
        };
        let heads = def.cols.iter().enumerate().map(|(i, c)| {
            let unit = (!c.unit.is_empty()).then(|| div().font_weight(FontWeight::NORMAL).text_color(hex(pal::MUTED)).child(c.unit));
            wide(div(), i, c).child(line(c.label)).children(unit)
        });
        let head = div().flex().flex_none().h(u(34.)).bg(hex(pal::SURFACE_4)).border_b_1().border_color(hex(pal::LINE));
        let head = head.text_size(u(fs::SM)).font_weight(FontWeight::BOLD).text_color(hex(0x4b5f72)).children(heads);
        let d = div().flex().flex_col().min_w_0().w(u(w)).flex_none().child(head);
        if hits.is_empty() {
            let t = match self.rows.contains_key(&self.tab) {
                true => "該当するデータがありません。検索の字を変えるか、「＋ 新規追加」から登録してください。",
                false => "読み込み中…",
            };
            return d.child(div().flex().justify_center().px(u(20.)).py(u(48.)).text_color(hex(pal::MUTED)).child(t));
        }
        // 見える行だけを描く（上と下は空けるだけ）
        let z = crate::theme::zoom();
        let high = self.roll.bounds().size.height.as_f32().max(window.viewport_size().height.as_f32() * 0.5) / z;
        let from = ((-self.roll.offset().y.as_f32() / z / ROW).floor().max(0.) as usize).min(hits.len());
        let to = (from + (high / ROW).ceil() as usize + 1).min(hits.len());
        let mine = self.access["matchedId"].as_i64().filter(|_| self.tab == Tab::Access);
        let mut r = Row::new(div().flex().flex_col().w(u(w)));
        r = r.child(div().h(u(from as f32 * ROW)), None);
        for &i in &hits[from..to] {
            let row = &self.list()[i];
            let id = row["id"].as_i64().unwrap_or(0);
            let on = self.edit.as_ref().is_some_and(|e| e.id == Some(id));
            let cells = def.cols.iter().enumerate().map(|(n, c)| {
                // 余りを受ける列は、狭い窓で字が切れることがある: 指を置くと全部を言う
                let full = (c.em == 0. && !m::text(row, c.key).is_empty()).then(|| m::text(row, c.key));
                let you = (n == 0 && mine == Some(id)).then(|| chip("あなた", Tone::Info));
                // 狭い窓では、余りを受ける列の長い字を 2 段に折って見せる
                let two = full.as_ref().filter(|t| pad < 10. && crate::widgets::text_w(window, t, fs::MD, false) > ws[n] - 2. * pad);
                let text = match two {
                    Some(t) => div().min_w_0().whitespace_normal().line_clamp(2).text_size(u(fs::SM)).line_height(u(17.)).child(t.clone()),
                    None => cell(&m::cell(c, row)),
                };
                let d = wide(div(), n, c).child(text).children(you).id((c.key, i));
                match full {
                    Some(t) => tip(d, t),
                    None => d,
                }
            });
            let name = probe::id("mr", Some(&id.to_string()));
            let d = div().id(name.clone()).relative().flex().flex_none().h(u(ROW)).border_b_1().border_color(hex(pal::LINE_SOFT));
            let d = d.cursor_pointer().when(!on, |d| d.hover(|s| s.bg(hex(pal::SURFACE_3)))).children(cells);
            let d = d.when(on, |d| {
                let bar = div().absolute().left_0().top_0().bottom_0().w(u(3.)).bg(hex(pal::H_INPUT));
                d.bg(hex(pal::INPUT_SOFT)).child(bar)
            });
            let d = d.on_click(cx.listener(move |me, _, w, cx| {
                me.focus.focus(w, cx);
                me.tap_row(id, cx);
            }));
            r = r.child(d, Some(name));
        }
        r = r.child(div().h(u((hits.len() - to) as f32 * ROW)), None);
        let list = div().id("masterRows").flex_1().min_h_0().overflow_y_scroll().track_scroll(&self.roll).child(r.done());
        let list = list.on_scroll(cx.listener(|_, _, _, cx| cx.notify()));
        let bar = crate::view::calctable::skin(Scrollbar::vertical(&self.roll).id("master-roll"), pal::SURFACE_1);
        let bar = div().absolute().top_0().bottom_0().right_0().w(u(ROLL)).child(bar);
        d.child(div().relative().flex().flex_col().flex_1().min_h_0().child(list).child(bar))
    }

    fn title(&self, def: &Def) -> String {
        let Some(e) = &self.edit else { return String::new() };
        match e.id.and_then(|id| self.row(id)) {
            Some(r) if self.can_write() => format!("「{}」を直す", m::row_name(def, r)),
            Some(r) => format!("「{}」（閲覧のみ）", m::row_name(def, r)),
            None => format!("{}に追加", self.tab.name()),
        }
    }

    fn detail(&mut self, def: &'static Def, w: f32, window: &mut Window, cx: &mut Cx) -> Div {
        let d = div()
            .flex()
            .flex_col()
            .flex_none()
            .w(u(w))
            .border_l_1()
            .border_color(hex(pal::LINE))
            .rounded_br(u(CORNER))
            .bg(hex(pal::SURFACE_1));
        if self.edit.is_none() {
            let t = "左の一覧で行を押すと、ここで中身を見て直せます。新しく足すときは「＋ 新規追加」。";
            return d.child(div().px(u(20.)).py(u(28.)).text_color(hex(pal::MUTED)).line_height(u(23.)).child(t));
        }
        let edge = if w < 400. { 14. } else { 18. };
        let head = div().flex_none().px(u(edge)).py(u(13.)).border_b_1().border_color(hex(pal::LINE)).bg(hex(pal::SURFACE));
        let head = head.child(line(self.title(def)).text_size(u(16.)).font_weight(FontWeight::BOLD));
        let form = self.form(def, w - 2. * edge, window, cx);
        let form = div()
            .id("masterFormBody")
            .flex_1()
            .min_h_0()
            .px(u(edge))
            .py(u(16.))
            .overflow_y_scroll()
            .track_scroll(&self.form_roll)
            .child(form);
        d.child(head).children(self.notice_box(def, edge, cx)).child(form).child(self.foot(edge, cx))
    }

    fn form(&self, def: &'static Def, w: f32, window: &mut Window, cx: &mut Cx) -> Div {
        let gap = if w < 350. { 10. } else { 14. };
        let (Some(e), half) = (&self.edit, (w - gap) / 2.) else { return div() };
        let mut r = Row::new(div().flex().flex_wrap().items_end().gap_x(u(gap)).gap_y(u(10.)));
        for (i, f) in def.fields.iter().enumerate() {
            let full = f.full || !f.hint.is_empty();
            let need = f.need.then(|| div().text_color(hex(pal::DANGER)).child("*必須"));
            let name = div()
                .flex()
                .gap(u(2.))
                .line_height(u(18.))
                .text_size(u(fs::SM))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(hex(pal::MUTED));
            // 欄の名の後ろの言い添え（（空＝だれでも）など）は小さく続ける（狭い窓でも名は 1 段）
            let (main, more) = aside(f.label);
            // 全角の「（」は左の半分が空きなので、その分だけ寄せる
            let more =
                (!more.is_empty()).then(|| div().ml(u(-5.)).min_w_0().text_size(u(fs::XS)).font_weight(FontWeight::NORMAL).child(more));
            let name = name.flex_wrap().child(div().child(main)).children(more).children(need);
            let hint = (!f.hint.is_empty()).then(|| {
                let d = div().text_size(u(fs::XS)).line_height(u(17.)).text_color(hex(pal::MUTED));
                d.child(f.hint)
            });
            let b = div().flex().flex_col().gap(u(4.)).w(u(if full { w } else { half })).child(name);
            r = r.child(b.child(self.put(i, f, &e.vals[i], window, cx)).children(hint), None);
        }
        r.done()
    }

    /// 1 つの欄（書けないときは、値を読むだけの箱）。
    fn put(&self, i: usize, f: &'static Field, v: &str, window: &mut Window, cx: &mut Cx) -> Div {
        let id = probe::id("mf", Some(f.key));
        let high = if f.put == Put::Area { 62. } else { 34. };
        if !self.can_write() {
            let t = if v.is_empty() { "（空欄）" } else { v };
            let d = div().flex().items_center().min_h(u(high)).px(u(8.)).rounded(u(6.)).bg(hex(pal::PLAIN_SOFT)).text_size(u(14.5));
            let d = d.text_color(hex(if v.is_empty() { pal::MUTED } else { pal::RO_INK })).child(t.to_string());
            return Row::new(div()).child(d, Some(id)).done();
        }
        let Some(ins) = self.edit.as_ref().and_then(|e| e.ins.get(i)) else { return div() };
        let el = match ins {
            Ins::Line(st) => {
                let on = st.read(cx).focus_handle(cx).is_focused(window);
                edit_field(st, high, 14.5, on, false)
            }
            Ins::Area(st) => {
                let on = st.read(cx).focus_handle(cx).is_focused(window);
                let area = Textarea::new(st).appearance(false).h(u(high - 4.)).w_full().text_size(u(14.5));
                let d = div().h(u(high)).py(u(1.)).border_1().rounded(u(7.)).bg(hex(pal::EDIT_FIELD)).child(area);
                d.border_color(hex(if on { pal::EDIT_FOCUS } else { pal::EDIT_LINE }))
            }
            Ins::Pick => return self.select(i, f, v, id, cx),
        };
        Row::new(div()).child(el, Some(id)).done()
    }

    fn select(&self, i: usize, f: &'static Field, v: &str, id: gpui::SharedString, cx: &mut Cx) -> Div {
        let say = |t: &str| if t.is_empty() { "（空欄）".to_string() } else { t.to_string() };
        let open = self.pick == Some(i);
        let b = div().id(id.clone()).flex().items_center().gap(u(6.)).h(u(34.)).px(u(8.)).rounded(u(7.)).border_1().cursor_pointer();
        let b = b.border_color(hex(if open { pal::EDIT_FOCUS } else { pal::EDIT_LINE })).bg(hex(pal::EDIT_FIELD)).text_size(u(14.5));
        let b = b.child(line(say(v)).flex_1()).child(div().text_size(u(10.)).text_color(hex(pal::MUTED)).child(if open {
            "▴"
        } else {
            "▾"
        }));
        let b = b.on_click(cx.listener(move |me, _, _, cx| {
            me.pick = (me.shut != Some(i)).then_some(i);
            cx.notify();
        }));
        let d = Row::new(div()).child(b, Some(id.clone())).done();
        if !open {
            return d;
        }
        let mut l = Row::new(select_list().min_w(u(150.)).occlude());
        for o in m::options(f, &self.access) {
            let name = gpui::SharedString::from(format!("opt:{id}|{o}"));
            let d = select_opt(say(&o), o == v).id(name.clone()).cursor_pointer().on_click(cx.listener(move |me, _, _, cx| {
                me.pick = None;
                me.set(i, o.clone(), cx);
                cx.notify();
            }));
            l = l.child(d, Some(name));
        }
        let l = l.done().on_mouse_down_out(cx.listener(|me, _, _, cx| {
            me.shut = me.pick.take();
            cx.notify();
        }));
        div().relative().child(d).child(div().absolute().left_0().bottom_0().child(drop_list(34., l, 2)))
    }

    fn foot(&self, edge: f32, cx: &mut Cx) -> Div {
        let d = div().flex().flex_none().items_center().gap(u(8.)).px(u(edge)).py(u(12.)).border_t_1().border_color(hex(pal::LINE));
        let mut r = Row::new(d.rounded_br(u(CORNER)).bg(hex(pal::SURFACE_1)));
        let Some(e) = self.edit.as_ref().filter(|_| self.can_write()) else {
            return r.child(div().text_size(u(fs::SM)).text_color(hex(pal::MUTED)).child(m::read_only_why(&self.me)), None).done();
        };
        let (down, busy) = (self.down(), self.saving);
        if e.id.is_some() {
            let b = if down {
                tip(ghost_off("削除").id("masterFormDelBtn"), DOWN)
            } else {
                let b = ghost_btn("削除").text_color(hex(pal::DANGER)).border_color(hex(pal::DANGER_LINE)).id("masterFormDelBtn");
                let b = b.cursor_pointer().on_click(cx.listener(|me, _, _, cx| me.ask_delete(cx)));
                tip(b, "この行を削除します（確かめてから消します）")
            };
            r = r.child(b, Some("masterFormDelBtn".into()));
        }
        let why = self.error.clone().unwrap_or_default();
        r = r.child(div().flex_1().min_w_0().text_size(u(13.)).font_weight(FontWeight::BOLD).text_color(hex(pal::DANGER)).child(why), None);
        if self.dirty() || e.id.is_none() {
            let b = ghost_btn(if e.id.is_none() { "やめる" } else { "元に戻す" }).id("masterFormCancelBtn").cursor_pointer();
            let b = tip(b, "直した所を、保存してある内容に戻します").on_click(cx.listener(|me, _, _, cx| me.undo(cx)));
            r = r.child(b, Some("masterFormCancelBtn".into()));
        }
        let b = if down || busy {
            tip(
                primary_btn_off(if busy { "保存しています…" } else { "保存" }).h(u(34.)).id("masterFormSaveBtn"),
                if down { DOWN } else { "保存しています" },
            )
        } else {
            let b = primary_btn("保存").h(u(34.)).px(u(22.)).id("masterFormSaveBtn").cursor_pointer();
            tip(b.on_click(cx.listener(|me, _, _, cx| me.save(None, cx))), "保存します（Ctrl+Enter）")
        };
        r.child(b, Some("masterFormSaveBtn".into())).done()
    }

    fn notice_box(&self, def: &'static Def, edge: f32, cx: &mut Cx) -> Option<Div> {
        let d = div().flex().flex_col().flex_none().gap(u(8.)).mx(u(edge)).mt(u(12.)).px(u(12.)).py(u(10.)).rounded(u(8.)).border_1();
        let d = d.text_size(u(13.)).line_height(u(20.));
        let (words, cur) = match self.notice.as_ref()? {
            Notice::Wait(t) => {
                let d = d.bg(hex(0xeaf1f8)).border_color(hex(0xbcd0e4)).text_color(hex(0x23415f));
                return Some(d.child(t.clone()));
            }
            Notice::Conflict(w, cur) => (w, cur),
        };
        let d = d.bg(hex(0xfff6e2)).border_color(hex(0xefcf85)).text_color(hex(0x4a3700));
        let d = d.child(div().font_weight(FontWeight::BOLD).child(words.clone()));
        let go = |b: Div, id: &'static str, mine: bool, cx: &mut Cx| {
            (b.id(id).cursor_pointer().on_click(cx.listener(move |me, _, _, cx| me.solve(mine, cx))), Some(id.into()))
        };
        let acts = Row::new(div().flex().flex_wrap().gap(u(8.)));
        let Some(row) = cur else {
            let acts = acts.children([
                go(primary_btn("新しい行として追加し直す"), "cfAddNew", true, cx),
                go(ghost_btn("閉じて一覧を読み直す"), "cfClose", false, cx),
            ]);
            return Some(d.child("入力した内容は、新しい行として追加し直せます。").child(acts.done()));
        };
        let diffs = self.edit.as_ref().map(|e| m::diffs(def, &e.vals, row)).unwrap_or_default();
        let d =
            if diffs.is_empty() { d.child("内容は同じです。そのまま保存できます。") } else { d.child(compare(diffs)) };
        let acts = acts.children([
            go(ghost_btn("相手の内容を読み込む（入力は捨てる）"), "cfTheirs", false, cx),
            go(primary_btn("自分の内容で上書きする"), "cfMine", true, cx),
        ]);
        Some(d.child(acts.done()))
    }

    pub(super) fn rows_shown(&self, def: &'static Def) -> Value {
        let hits = self.hits();
        let heads: Vec<_> = def.cols.iter().map(|c| format!("{}{}", c.label, c.unit)).collect();
        let mine = self.access["matchedId"].as_i64().filter(|_| self.tab == Tab::Access);
        let one = |i: &usize| {
            let r = &self.list()[*i];
            let you = if mine.is_some() && r["id"].as_i64() == mine { "あなた" } else { "" };
            def.cols
                .iter()
                .enumerate()
                .map(|(n, c)| format!("{}{}", m::cell(c, r).words(), if n == 0 { you } else { "" }))
                .collect::<Vec<_>>()
        };
        let rows: Vec<_> = hits.iter().map(one).collect();
        let sel = hits.iter().position(|i| self.edit.as_ref().is_some_and(|e| e.id.is_some() && self.list()[*i]["id"].as_i64() == e.id));
        let form = self.edit.as_ref().map(|e| {
            let fields: Vec<_> = def.fields.iter().zip(&e.vals).map(|(f, v)| json!([f.label, v, f.need, f.hint])).collect();
            let notice = match &self.notice {
                None => Value::Null,
                Some(Notice::Wait(t)) => json!(t),
                Some(Notice::Conflict(t, c)) => json!([t, c.as_ref().map(|c| m::diffs(def, &e.vals, c))]),
            };
            let undo = (self.dirty() || e.id.is_none()) && self.can_write();
            json!({"title": self.title(def), "fields": fields, "error": self.error, "notice": notice,
                "undo": undo.then_some(if e.id.is_none() { "やめる" } else { "元に戻す" }),
                "delete": e.id.is_some() && self.can_write(), "save": self.can_write()})
        });
        if self.by_tabs() {
            return Value::Null;
        }
        json!({"modes": (self.tab == Tab::Access).then_some(self.tabs), "find": def.find, "count": self.count(), "readOnly": !self.can_write(), "heads": heads, "rows": rows, "sel": sel, "form": form})
    }
}

pub(super) const DOWN: &str = "共有フォルダに届かないため、いまは保存できません";

/// 欄の名を、名と後ろの言い添え（（空＝だれでも）など）に分ける。
fn aside(t: &str) -> (&str, &str) {
    t.find('（').map_or((t, ""), |i| t.split_at(i))
}

/// 競合の見比べの表（項目・相手・自分）。項目は欄の名だけを言う（言い添えは下の欄にある）。
fn compare(v: Vec<m::Diff>) -> Div {
    let row = |a: String, b: String, c: String| {
        let one = |t: String| div().flex_1().min_w_0().px(u(6.)).py(u(3.)).child(t);
        div().flex().border_b_1().border_color(hex(0xefcf85)).child(one(a).font_weight(FontWeight::BOLD)).child(one(b)).child(one(c))
    };
    let head = row("項目".into(), "相手の内容".into(), "あなたの入力".into()).font_weight(FontWeight::BOLD);
    div().flex().flex_col().text_size(u(fs::SM)).child(head).children(v.into_iter().map(|(a, b, c)| row(aside(&a).0.into(), b, c)))
}

fn tone(t: Tone) -> (u32, u32) {
    match t {
        Tone::Info => (pal::INFO_SOFT, pal::INFO_INK),
        Tone::Teal => (0xe2f2ef, 0x1f6b60),
        Tone::Plain => (0xf1f3f6, 0x44576a),
        Tone::Ok => (pal::OK_BG, 0x17613d),
        Tone::Dev => (0xefe8ff, 0x5b3fb0),
        Tone::Amber => (pal::AMBER_SOFT, pal::WARN_INK),
        Tone::Off => (pal::DANGER_BG, 0xa33a2c),
    }
}

/// 権限区分の札（どの頁でも同じ色）。
pub(super) fn role_chip(t: &str) -> Div {
    match m::role(t) {
        Cell::Chip(t, k) => chip(&t, k),
        _ => div(),
    }
}

pub(super) fn chip(t: &str, k: Tone) -> Div {
    let (bg, ink) = tone(k);
    let d = div().flex().flex_none().items_center().h(u(22.)).px(u(9.)).rounded(u(11.)).bg(hex(bg)).text_color(hex(ink));
    d.text_size(u(fs::SM)).font_weight(FontWeight::BOLD).child(t.to_string())
}

fn cell(c: &Cell) -> Div {
    match c {
        Cell::Text(t) => line(t.clone()),
        Cell::Bold(t) => line(t.clone()).font_weight(FontWeight::BOLD),
        Cell::Ident(t) => line(t.clone()).font_family(MONO),
        Cell::Chip(t, k) => chip(t, *k),
        Cell::Codes(v) => div().flex().gap(u(4.)).children(v.iter().map(|t| {
            let d = div().flex_none().px(u(6.)).rounded(u(4.)).border_1().border_color(hex(0xe3e8ee)).bg(hex(0xf4f6f9));
            d.text_size(u(fs::SM)).text_color(hex(0x34495e)).font_family(MONO).child(t.clone())
        })),
        Cell::None(t) => line(*t).text_color(hex(pal::MUTED)),
        Cell::Unset => {
            let d = div().flex_none().px(u(6.)).rounded(u(4.)).bg(hex(pal::AMBER_SOFT)).text_color(hex(pal::WARN_INK));
            d.text_size(u(12.)).font_weight(FontWeight::BOLD).child("未設定")
        }
    }
}

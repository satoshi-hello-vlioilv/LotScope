//! マスタ管理の上に重ねる確かめの窓（保存していない変更・削除・読めない行を消す）と、読めない行の面。

use super::*;
use crate::widgets::{danger_btn, ghost_btn, ringed};

impl Master {
    pub(super) fn ask_key(&mut self, key: &str, shift: bool, cx: &mut Cx) {
        let (at, yes) = match &mut self.ask {
            None => return,
            Some(Ask::Leave { card, .. }) => {
                let b = card.key(key, shift);
                return b.into_iter().for_each(|b| self.press(b, cx));
            }
            Some(Ask::Delete { at, .. } | Ask::Skip { at, .. } | Ask::Sure { at, .. }) => {
                *at = (*at).min(1);
                (at, ["no", "yes"])
            }
        };
        match key {
            "escape" => self.press("no", cx),
            "tab" | "down" | "right" | "up" | "left" => *at = 1 - *at,
            "enter" | "space" => {
                let b = yes[*at];
                self.press(b, cx);
            }
            _ => {}
        }
    }

    fn press(&mut self, b: &'static str, cx: &mut Cx) {
        let Some(ask) = &mut self.ask else { return };
        match (b, ask) {
            (_, Ask::Delete { busy: true, .. } | Ask::Skip { busy: true, .. }) => return,
            (_, Ask::Leave { card, .. }) if card.busy => return,
            ("save", Ask::Leave { go, card }) => {
                card.start();
                let go = *go;
                self.save(Some(go), cx);
            }
            ("discard", Ask::Leave { go, .. }) => {
                let go = *go;
                self.drop_draft();
                self.go(go, cx);
            }
            ("yes", Ask::Sure { then, .. }) => {
                let then = then.clone();
                self.ask = None;
                match then {
                    Sure::Group(g) => self.src_drop(g, cx),
                    Sure::Other => self.other_save(Some(String::new()), None, cx),
                    Sure::Source => self.card_drop(cx),
                    Sure::Reset => self.card_reset(cx),
                    Sure::Work(id) => self.work_drop(id, cx),
                    Sure::Pair => self.pair_drop(cx),
                    Sure::Forget(key) => self.fl_forget(&key, cx),
                    Sure::Prune => self.fl_prune(cx),
                }
            }
            ("yes", Ask::Delete { id, rev, busy, .. }) => {
                *busy = true;
                let id = *id;
                let query = rev.as_ref().map(|r| format!("rev={r}")).unwrap_or_default();
                let Some(def) = self.tab.def() else { return };
                let to = ("DELETE", format!("{}/{id}", def.api), query, json!({}));
                self.push(to, "削除", |me, got, cx| me.deleted(&got, cx), cx);
            }
            ("yes", Ask::Skip { s, busy, .. }) => {
                *busy = true;
                let s = s.clone();
                let (path, query) = s.del.split_once('?').unwrap_or((&s.del, ""));
                let to = ("DELETE", path.to_string(), query.to_string(), json!({}));
                self.push(to, "削除", move |me, got, cx| me.skip_done(&got, &s, cx), cx);
            }
            // やめた: 読めない行の面は開いたまま
            _ => self.ask = None,
        }
        cx.notify();
    }

    fn deleted(&mut self, got: &Value, cx: &mut Cx) {
        (self.ask, self.notice) = (None, None);
        let bad = got["error"].as_str().map(str::to_string);
        if bad.is_none() || got["kind"] == "conflict" {
            (self.edit, self.sel) = (None, if bad.is_some() { self.sel } else { None });
            self.reload(cx);
        }
        match bad {
            Some(e) if got["kind"] == "conflict" => {
                let words = format!("{e} 削除はしていません。一覧の最新の内容を確かめてから、もう一度削除してください。");
                crate::save::read(cx, false, "削除しませんでした", words, None);
            }
            Some(e) => crate::save::read(cx, false, "削除できませんでした", e, None),
            None => cx.emit(Ev::Changed),
        }
    }

    /// 重ねる窓（出していなければ None）。
    /// 確かめの窓を開いている（Tab で、窓のボタンを選ぶ）。
    pub fn owns_tab(&self) -> bool {
        self.ask.is_some()
    }

    pub(super) fn ask_box(&self, cx: &mut Cx) -> Option<Div> {
        let card = match self.ask.as_ref()? {
            Ask::Leave { card, .. } => {
                let me = cx.entity().downgrade();
                return Some(card.draw(std::rc::Rc::new(move |b, _, cx| {
                    let _ = me.update(cx, |me, cx| me.press(b, cx));
                })));
            }
            Ask::Delete { words, at, busy, .. } => {
                let wait = if let Some(Notice::Wait(t)) = &self.notice { t.clone() } else { words.clone() };
                let body = div().text_color(hex(pal::MUTED)).line_height(u(23.)).child(wait);
                self.plain_card(
                    "削除の確認",
                    body,
                    [("キャンセル", "masterDeleteCancelBtn"), ("削除する", "masterDeleteConfirmBtn")],
                    (*at, *busy),
                    cx,
                )
            }
            Ask::Sure { title, words, yes, at, .. } => {
                let body = div().text_color(hex(pal::MUTED)).line_height(u(23.)).child(words.clone());
                self.plain_card(title, body, [("やめる", "sureNo"), (yes, "sureYes")], (*at, false), cx)
            }
            Ask::Skip { s, at, busy } => {
                let row = |k: &'static str, v: String| {
                    let k = div().flex_none().w(u(64.)).text_color(hex(pal::MUTED)).child(k);
                    div().flex().gap(u(10.)).child(k).child(div().flex_1().min_w_0().child(v))
                };
                let sum = if s.summary.is_empty() { "（要約なし）".to_string() } else { s.summary.clone() };
                let note = format!("消すと元に戻せません。消さずに直すときは、{} を直します。", m::file_where(&self.place, self.tab));
                let body = div().flex().flex_col().gap(u(6.)).line_height(u(21.));
                let body = body.child(row("ファイル", format!("{}.json の {} 行目", self.tab.file(), s.row)));
                let body = body.child(row("中身", sum)).child(row("理由", s.why.clone()));
                let body = body.child(div().mt(u(4.)).text_color(hex(pal::MUTED)).child(note));
                let title = format!("{}の読めない行を消しますか", self.tab.name());
                self.plain_card(&title, body, [("やめる", "skipNo"), ("× 消す", "skipYes")], (*at, *busy), cx)
            }
        };
        Some(div().absolute().inset_0().occlude().flex().items_center().justify_center().bg(alpha(0x121e2c, 0.5)).child(card))
    }

    /// 題・本文・［やめる］［進む］の窓。
    fn plain_card(&self, title: &str, body: Div, names: [(&'static str, &'static str); 2], (at, busy): (usize, bool), cx: &mut Cx) -> Div {
        let head = div().px(u(18.)).py(u(13.)).border_b_1().border_color(hex(pal::LINE));
        let head = head.text_size(u(16.)).font_weight(FontWeight::BOLD).child(title.to_string());
        let no = ghost_btn(names[0].0);
        let no = if at == 0 { ringed(no, pal::H_INPUT) } else { no };
        let no = no.id(names[0].1).cursor_pointer().on_click(cx.listener(|me, _, _, cx| me.press("no", cx)));
        let yes = danger_btn(if busy { "削除しています…" } else { names[1].0 });
        let yes = if at == 1 { ringed(yes.border_1(), pal::DANGER) } else { yes };
        let yes = yes.id(names[1].1).cursor_pointer().on_click(cx.listener(|me, _, _, cx| me.press("yes", cx)));
        let foot =
            div().flex().justify_end().gap(u(8.)).px(u(18.)).py(u(12.)).border_t_1().border_color(hex(pal::LINE)).bg(hex(pal::SURFACE_1));
        let foot = Row::new(foot.rounded_b(u(CORNER))).child(no, Some(names[0].1.into())).child(yes, Some(names[1].1.into())).done();
        let d = div().w(u(440.)).rounded(u(12.)).overflow_hidden().bg(hex(pal::SURFACE)).text_color(hex(pal::INK));
        let d = d.shadow(vec![drop_shadow(0., 18., 48., alpha(0x0a1420, 0.32))]);
        d.child(head).child(div().px(u(18.)).py(u(16.)).text_size(u(fs::MD)).child(body)).child(foot)
    }

    /// 読めない行の面（理由と、消せる行は ×）。
    pub(super) fn skip_list(&self, cx: &mut Cx) -> Div {
        let list = m::skips(&self.place, self.tab);
        let can = self.can_write() && !self.down();
        let head = div().font_weight(FontWeight::BOLD).child(format!("{}の読めない行（一覧には出していません）", self.tab.name()));
        let note = div().text_size(u(fs::SM)).line_height(u(18.)).text_color(hex(pal::MUTED));
        let note = note.child(format!("直す所: {}", m::file_where(&self.place, self.tab)));
        let mut r = Row::new(div().flex().flex_col().gap(u(4.)));
        for (i, s) in list.into_iter().enumerate() {
            let sum = (!s.summary.is_empty()).then(|| div().text_size(u(fs::SM)).text_color(hex(pal::MUTED)).child(s.summary.clone()));
            let words = div().flex_1().min_w_0().child(format!("{} 行目: {}", s.row, s.why)).children(sum);
            let id = probe::id("skipDel", Some(&i.to_string()));
            let x = (can && !s.del.is_empty()).then(|| {
                let x = ghost_btn("× 消す").text_color(hex(pal::DANGER)).id(id.clone()).cursor_pointer();
                x.on_click(cx.listener(move |me, _, _, cx| {
                    (me.ask, me.due) = (Some(Ask::Skip { s: s.clone(), at: 0, busy: false }), true);
                    cx.notify();
                }))
            });
            let d = Row::new(div().flex().items_center().gap(u(10.)).py(u(4.)).border_t_1().border_color(hex(pal::LINE_SOFT)));
            let d = d.child(words, None);
            r = r.child(
                match x {
                    Some(x) => d.child(x, Some(id)),
                    None => d,
                }
                .done(),
                None,
            );
        }
        crate::widgets::pop_box(460.).occlude().child(head).child(note).child(r.done())
    }

    pub(super) fn ask_shown(&self) -> Value {
        match &self.ask {
            None => Value::Null,
            Some(Ask::Leave { card, .. }) => card.shown(),
            Some(Ask::Delete { words, .. }) => json!({"title": "削除の確認", "what": words}),
            Some(Ask::Sure { title, words, .. }) => json!({"title": title, "what": words}),
            Some(Ask::Skip { s, .. }) => {
                json!({"title": format!("{}の読めない行を消しますか", self.tab.name()), "what": [format!("{}.json の {} 行目", self.tab.file(), s.row), s.summary.clone(), s.why.clone()]})
            }
        }
    }
}

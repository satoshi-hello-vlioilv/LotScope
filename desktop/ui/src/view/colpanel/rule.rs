//! 「表示列」の窓の、読み替えルール（段 G3-7c。今の画面の ③ 読み替え・ルールで作る・ルールの窓）。決まりは model::ruled・model::rules。
//!
//! 今の画面はもう 1 枚の窓を重ねていた。ここは同じ窓の中身を切り替え、左に試した結果・右にルールの行・下に保存を出す。

use super::*;
use crate::model::ruled::{path_key, Act, Ask, Editor, Field};
use crate::model::rules;
use serde_json::Value;

/// つなぎの札（もし・かつ・または）の幅。条件の左端をそろえる。
const JOIN: f32 = 66.;

/// 直しているルール。
pub(super) struct RuleUi {
    pub ed: Editor,
    fields: Vec<(String, Entity<InputState>, Subscription)>,
    /// 次に描くときに移る欄
    go: Option<String>,
    scroll: ScrollHandle,
    side: ScrollHandle,
}

/// 件数を何から数えたか: 一覧の条件の番・読んだ行の数・列・ルールの名と中身・下書き。
pub(super) type Of = (usize, usize, String, String, Value, Layout);

impl RuleUi {
    pub fn typing(&self, w: &Window, cx: &Cx) -> bool {
        self.fields.iter().any(|f| gpui::Focusable::focus_handle(f.1.read(cx), cx).is_focused(w))
    }
}

/// 名・（列に付けた）読み方の札の色: 字・地・棒。
fn tint(color: &str) -> (u32, u32, u32) {
    match color {
        "ok" => (0x1d6b3c, 0xe3f4ea, 0x3c9a62),
        "ng" => (0xa2271c, 0xfbe5e3, 0xc0392b),
        "warn" => (0x7a4b00, 0xfdf1dc, 0xd99a2b),
        "muted" => (0x56606c, 0xeef1f5, 0xa7b1bd),
        _ => (pal::INK, pal::SURFACE_4, 0x9db4c8),
    }
}

/// 出す字の札。
fn badge(text: &str, color: &str) -> Div {
    let (ink, bg, _) = tint(color);
    let d = line(text.to_string()).px(u(8.)).py(u(1.)).rounded(u(5.)).bg(hex(bg)).text_color(hex(ink));
    d.font_weight(FontWeight::BOLD)
}

impl ListView {
    pub(super) fn rule_book(&self) -> Value {
        tabs::memo(&self.ui_state, rules::KEY)
    }

    /// 条件に使える列（鍵と見えている名）。
    fn rule_cols(&self, own: &str) -> Vec<(String, String)> {
        let Some(p) = &self.panel else { return Vec::new() };
        let all = p.s.draft.arranged(&self.names, &self.lot).into_iter().filter(|c| c != own);
        all.map(|c| (c.clone(), p.s.draft.label(&c).to_string())).collect()
    }

    /// ルールを直す所を開く（name が空なら新しいルール）。
    pub(super) fn open_rule(&mut self, name: &str, w: &mut Window, cx: &mut Cx) {
        self.flush(cx);
        let Some(c) = self.panel.as_ref().and_then(|p| p.s.focus.clone()) else { return };
        let (book, cols) = (self.rule_book(), self.rule_cols(&c));
        let Some(p) = &mut self.panel else { return };
        let makes = p.s.draft.made(&c, &self.raw) && p.making;
        let ed = Editor::open(&book, name, &c, makes, &cols);
        let go = name.is_empty().then(|| Field::Name.key());
        p.pick = None;
        p.rule = Some(RuleUi { ed, fields: Vec::new(), go, scroll: ScrollHandle::new(), side: ScrollHandle::new() });
        w.focus(&p.focus.clone(), cx);
        cx.notify();
    }

    /// 直す所を出る。保存していない変更があれば聞いて false。
    pub(super) fn leave_rule(&mut self, cx: &mut Cx) -> bool {
        cx.notify();
        let Some(p) = &mut self.panel else { return true };
        let Some(r) = &mut p.rule else { return true };
        if r.ed.dirty() {
            r.ed.ask = Some(Ask::Leave);
            return false;
        }
        p.rule = None;
        true
    }

    /// Esc: 聞いていればやめる・直す所を出る。
    pub(super) fn rule_escape(&mut self, cx: &mut Cx) {
        let asked = self.panel.as_mut().and_then(|p| p.rule.as_mut()).and_then(|r| r.ed.ask.take());
        if asked.is_none() {
            self.leave_rule(cx);
        }
    }

    /// 打つ欄を中身にそろえ、試し直す（描く前に）。
    pub(super) fn sync_rule(&mut self, w: &mut Window, cx: &mut Cx) {
        let (made, book, rows) = (&self.made, self.rule_book(), self.pages.first());
        let Some(p) = &mut self.panel else { return };
        let on = p.s.focus.as_ref().and_then(|c| {
            let l = &p.s.draft;
            let n = if p.making { l.maker(c) } else { l.reader(c) }?;
            Some((self.seq, rows.len(), c.clone(), n.to_string(), book[n].clone(), l.clone()))
        });
        if on.as_ref() != p.ruling.as_ref().map(|r| &r.0) {
            p.ruling = on.filter(|o| !o.4.is_null()).map(|o| {
                let ed = Editor::open(&book, &o.3, &o.2, p.making, &[]).retried(made, &o.5, &self.lot, rows);
                let vm = ed.view(&o.5, &[]);
                (o, vm)
            });
        }
        let Some(r) = &mut p.rule else { return };
        if std::mem::take(&mut r.ed.stale) {
            r.ed.retry(made, &p.s.draft, &self.lot, rows);
        }
        for (f, v) in r.ed.fields() {
            let key = f.key();
            let at = r.fields.iter().position(|x| x.0 == key);
            let st = at.map(|i| r.fields[i].1.clone()).unwrap_or_else(|| {
                let st = cx.new(|cx| InputState::new(w, cx));
                let sub = cx.subscribe_in(&st, w, {
                    let f = f.clone();
                    move |me, st, ev: &InputEvent, w, cx| {
                        let Some(p) = &mut me.panel else { return };
                        match ev {
                            InputEvent::Change => {
                                let v = st.read(cx).value().to_string();
                                if let Some(r) = p.rule.as_mut().filter(|r| r.ed.fields().iter().any(|x| x.0 == f && x.1 != v)) {
                                    r.ed.typed(&f, &v);
                                    me.told.0.clear();
                                }
                            }
                            InputEvent::PressEnter { .. } => w.focus(&p.focus.clone(), cx),
                            _ => {}
                        }
                        cx.notify();
                    }
                });
                r.fields.push((key.clone(), st.clone(), sub));
                st
            });
            let hint = match &f {
                Field::Name => "例: 合否、管理区分",
                Field::Out(_) if r.ed.makes => "空欄（= で始めると式）",
                Field::Out(_) => "元の値のまま（= で始めると式）",
                Field::Side(p, s) if r.ed.side(p, s)["kind"] == "calc" => {
                    if *s == "left" {
                        "例: [重量] > 1000 and [区分] <> 'X'"
                    } else {
                        "例: [板幅] * 2"
                    }
                }
                _ => "値（空欄）",
            };
            st.update(cx, |st, cx| {
                st.set_placeholder(hint, w, cx);
                if st.value() != v.as_str() {
                    st.set_value(v, w, cx);
                }
            });
            if r.go.as_ref() == Some(&key) {
                r.go = None;
                st.update(cx, |st, cx| st.focus(w, cx));
            }
        }
    }

    /// 選びに並ぶ物。
    pub(super) fn rule_opts(&self, id: &str, find: &str) -> Option<Vec<FxOpt>> {
        let p = self.panel.as_ref()?;
        let opt =
            |id: &str, name: &str, on: bool, put: Put| FxOpt { id: id.into(), name: name.into(), note: String::new(), put, on: Some(on) };
        if id == "lcRule" {
            let c = p.s.focus.as_ref()?;
            let now = if p.making { p.s.draft.maker(c) } else { p.s.draft.reader(c) }.unwrap_or("");
            let none = (!p.making).then(|| opt("", "しない", now.is_empty(), Put::UseRule(String::new())));
            let all = ruled::names(&self.rule_book()).into_iter().map(|n| opt(&n, &n, n == now, Put::UseRule(n.clone())));
            let new = opt("__new", "＋ 新しいルールを作る…", false, Put::NewRule);
            return Some(none.into_iter().chain(all).chain([new]).collect());
        }
        let ed = &p.rule.as_ref()?.ed;
        let (kind, at) = id.strip_prefix("lr-")?.split_once('=')?;
        let path: Vec<usize> = at.split('.').filter_map(|x| x.parse().ok()).collect();
        let act = |a: Act| Put::Rule(a);
        Some(match kind {
            "op" => {
                let c = ed.side(&path, "op");
                let calc = ed.side(&path, "left")["kind"] == "calc";
                ruled::ops(calc).map(|(k, t)| opt(k, t, c == k, act(Act::Op(path.clone(), k)))).collect()
            }
            "color" => rules::COLORS
                .iter()
                .map(|(k, t)| {
                    let now = ed.rows[path[0]]["color"].as_str().unwrap_or("");
                    opt(k, &if k.is_empty() { t.to_string() } else { format!("● {t}") }, now == *k, act(Act::Color(path[0], k)))
                })
                .collect(),
            side => {
                let side = ["left", "right", "right2"].into_iter().find(|s| *s == side.trim_end_matches("-of"))?;
                let now = ruled::side_key(&ed.side(&path, side));
                let q = find.trim().to_lowercase();
                let own = p.s.draft.label(&ed.col);
                let all = ruled::sides(side == "left", ed.makes, own, &self.rule_cols(&ed.col));
                let all = all.into_iter().filter(|o| q.is_empty() || o.1.to_lowercase().contains(&q));
                all.map(|(k, t, v)| opt(&k, &t, k == now, act(Act::Side(path.clone(), side, v)))).collect()
            }
        })
    }

    /// 列に付けるルールを選んだ（空は「しない」）。
    pub(super) fn use_rule(&mut self, name: &str, cx: &mut Cx) {
        let (book, raw) = (self.rule_book(), self.raw.clone());
        let makes = self.panel.as_ref().is_some_and(|p| p.making);
        self.draft(cx, |s, _| {
            if let Some(c) = s.focus.clone() {
                s.draft = if makes { s.draft.made_by(&c, name, &book, &raw) } else { s.draft.ruled(&c, name) };
                s.note.clear();
            }
        });
    }

    /// 作った列の、作り方の 2 択（式で・ルールで）。
    fn make_by_rule(&mut self, on: bool, w: &mut Window, cx: &mut Cx) {
        let names = ruled::names(&self.rule_book());
        let Some(p) = &mut self.panel else { return };
        p.making = on;
        let Some(c) = p.s.focus.clone() else { return };
        let had = p.s.draft.reader(&c).filter(|n| names.iter().any(|x| x == n)).map(str::to_string);
        match (on, had.or(names.first().cloned())) {
            (false, _) => self.use_rule_off(cx),
            (true, Some(n)) => self.use_rule(&n, cx),
            // まだルールが無ければ、作る所から
            (true, None) => self.open_rule("", w, cx),
        }
    }

    fn use_rule_off(&mut self, cx: &mut Cx) {
        let raw = self.raw.clone();
        self.draft(cx, |s, _| {
            if let Some(c) = s.focus.clone() {
                s.draft = s.draft.made_by(&c, "", &Value::Null, &raw);
            }
        });
    }

    pub(super) fn rule_act(&mut self, a: Act, w: &mut Window, cx: &mut Cx) {
        let Some(c) = self.panel.as_ref().and_then(|p| p.rule.as_ref()).map(|r| r.ed.col.clone()) else { return };
        let cols = self.rule_cols(&c);
        let Some(p) = &mut self.panel else { return };
        p.pick = None;
        w.focus(&p.focus.clone(), cx);
        let Some(r) = &mut p.rule else { return };
        r.ed.act(&a, &cols);
        self.told.0.clear();
        // 打つ欄に替えたら、そのまま打てる
        r.go = match &a {
            Act::Side(p, s, v) if v["kind"] != "column" && v["kind"] != "self" => Some(Field::Side(p.clone(), s).key()),
            _ => None,
        };
        cx.notify();
    }

    /// 直している途中なら保存する（画面の枠が、閉じる・開き直す前に）。
    pub(super) fn keep_rule(&mut self, cx: &mut Cx) {
        if self.panel.as_ref().and_then(|p| p.rule.as_ref()).is_some_and(|r| r.ed.dirty()) {
            self.save_rule(cx);
        }
    }

    /// 保存して戻り、開いた列に付ける。
    fn save_rule(&mut self, cx: &mut Cx) {
        let mut book = self.rule_book();
        let Some(r) = self.panel.as_mut().and_then(|p| p.rule.as_mut()) else { return };
        r.ed.ask = None;
        if let Some((why, at)) = r.ed.refuse(&book) {
            r.go = at.as_ref().map(Field::key);
            (r.ed.why, r.ed.bad) = (why, at);
            return cx.notify();
        }
        let name = r.ed.name.trim().to_string();
        if !book.is_object() {
            book = serde_json::json!({});
        }
        book[&name] = r.ed.body();
        memo::set(cx, &mut self.ui_state, rules::KEY, &book);
        if let Some(p) = &mut self.panel {
            p.rule = None;
        }
        self.use_rule(&name, cx);
        // 名を付けていない新しい列は、ルールの名を列の名にする
        let was = self.saved_layout();
        self.draft(cx, |s, d| s.named_after(&name, &was, d));
        self.tell(format!("ルール「{name}」を保存しました"), cx);
    }

    /// 読み替えをやめて、同じ意味の式をこの列の作り方にする。
    fn rule_to_formula(&mut self, cx: &mut Cx) {
        let Some(r) = self.panel.as_mut().and_then(|p| p.rule.take()) else { return };
        let (e, lost) = rules::formula(&r.ed.rows, rules::SELF);
        let more = if lost.is_empty() { "" } else { "（色など、式にできない所は外れました）" };
        self.draft(cx, |s, d| s.formulated(&e, format!("ルールと同じ意味の式を「この列の作り方」に入れました{more}"), d));
    }

    fn drop_rule(&mut self, cx: &mut Cx) {
        let mut book = self.rule_book();
        let Some(r) = self.panel.as_mut().and_then(|p| p.rule.take()) else { return };
        if let Some(m) = book.as_object_mut() {
            m.remove(&r.ed.name);
        }
        memo::set(cx, &mut self.ui_state, rules::KEY, &book);
        self.draft(cx, |s, _| s.draft = s.draft.unruled(&r.ed.name));
        self.tell(format!("ルール「{}」を削除しました", r.ed.name), cx);
    }

    /// 聞いていることへの答え（0 する・1 捨てる・2 続ける）。
    fn rule_answer(&mut self, i: usize, cx: &mut Cx) {
        let Some(r) = self.panel.as_mut().and_then(|p| p.rule.as_mut()) else { return };
        match (r.ed.ask.take(), i) {
            (Some(Ask::Delete), 0) => self.drop_rule(cx),
            (Some(Ask::Leave), 0) => self.save_rule(cx),
            (Some(Ask::Leave), 1) => {
                if let Some(p) = &mut self.panel {
                    p.rule = None;
                }
            }
            _ => {}
        }
        cx.notify();
    }

    /// 突き合わせに出す、作り方の段に見せているルールの行（読み方・出す字・色）。
    pub(crate) fn ruling_words(&self) -> Vec<(String, String, String)> {
        let v = self.panel.as_ref().filter(|p| p.making).and_then(|p| p.ruling.as_ref());
        v.into_iter().flat_map(|(_, v)| &v.rows).map(|r| (r.read.clone(), r.text.clone(), r.color.clone())).collect()
    }

    pub(super) fn rule_vm(&self) -> Option<ruled::Vm> {
        let p = self.panel.as_ref()?;
        let r = p.rule.as_ref()?;
        let used = ruled::used(&tabs::memo(&self.ui_state, crate::model::list::LAYOUTS), &self.scope(), &p.s.draft, &r.ed.name);
        Some(r.ed.view(&p.s.draft, &used))
    }

    /* ---- 列の札の中 ---- */

    /// 読み替え（作った列ならルールで作る）の段: ルールの選び・直す・行と件数。
    pub(super) fn rule_fields(&self, d: &Detail, w: &Window, cx: &mut Cx) -> Div {
        let Some(p) = &self.panel else { return div() };
        let now = if p.making { p.s.draft.maker(&d.key) } else { p.s.draft.reader(&d.key) };
        let known = now.is_some_and(|n| !self.rule_book()[n].is_null());
        let words = match now {
            None => "しない".to_string(),
            Some(n) if known => n.to_string(),
            Some(n) => format!("{n}（見つかりません）"),
        };
        let id = SharedString::from("lcRule");
        let mut sel = div().relative().flex_1().min_w_0().child(self.fx_box(id.clone(), words, false, cx));
        if p.pick.as_ref() == Some(&id) {
            let list = self.fx_list(id.clone(), false, 280., 0., w, cx);
            sel = sel.child(div().absolute().left_0().bottom(u(-2.)).child(drop_list(28., list, 3)));
        }
        let name = now.unwrap_or("").to_string();
        let edit = if known {
            let b = ghost_btn("ルールを直す").h(u(28.)).id("lc-rule-edit").cursor_pointer();
            b.on_click(cx.listener(move |me, _, w, cx| me.open_rule(&name, w, cx))).into_any_element()
        } else {
            let b = ghost_btn("＋ 新しいルール").h(u(28.)).id("lc-rule-new").cursor_pointer();
            b.on_click(cx.listener(move |me, _, w, cx| me.open_rule("", w, cx))).into_any_element()
        };
        let edit_id = if known { "lcRuleEdit" } else { "lcRuleNew" };
        let head = Row::new(band()).child(label("ルール"), None).child(sel, Some(id)).child(edit, Some(edit_id.into())).done();
        let mut out = div().flex().flex_col().gap(u(8.)).child(head);
        match p.ruling.as_ref().map(|r| &r.1).filter(|_| known) {
            Some(v) => {
                out = out.child(self.rule_lines(v));
                let note = if v.shown { "条件は、値を整えた後の表示の値で見ています。" } else { "" };
                let t = format!("{note}{}。{}", v.base, v.sum);
                out = out.child(div().text_size(u(12.)).line_height(u(18.)).text_color(hex(pal::MUTED)).child(t));
            }
            None => {
                let t = if p.making {
                    "条件 → 値 を上から順に見て、最初に当てはまった行の値がこの列の値になります。"
                } else {
                    "条件に当てはまった値を、決めた字と色に替えて見せます。同じルールを、ほかの列でも使えます。"
                };
                out = out.child(div().text_size(u(12.5)).line_height(u(18.)).text_color(hex(pal::MUTED)).child(t));
            }
        }
        out
    }

    /// ルールの行（読み方・出す字・件数の棒）。
    fn rule_lines(&self, v: &ruled::Vm) -> Div {
        let count = |t: &str| t.trim_end_matches(" 件").replace(',', "").parse::<f32>().unwrap_or(0.);
        let most = v.rows.iter().map(|r| count(&r.stat)).fold(1., f32::max);
        let out = div().rounded(u(7.)).border_1().border_color(hex(pal::LINE_SOFT)).overflow_hidden();
        out.children(v.rows.iter().enumerate().map(|(i, r)| {
            let row = div().flex().items_center().gap(u(8.)).min_h(u(28.)).px(u(10.)).py(u(3.)).text_size(u(12.5));
            let row = row.when(i > 0, |d| d.border_t_1().border_color(hex(pal::LINE_SOFT)));
            let to = match r.text.as_str() {
                "" if self.panel.as_ref().is_some_and(|p| p.making) => "（空欄）",
                "" => "元の値のまま",
                t => t,
            };
            let plain = r.text.is_empty() && r.color.is_empty();
            let to = if plain { line(to.to_string()).text_size(u(12.)).text_color(hex(pal::MUTED)) } else { badge(to, &r.color) };
            let bar = div().flex_none().w(u(64.)).h(u(8.)).rounded(u(4.)).bg(hex(pal::SURFACE_4));
            let bar = bar.child(div().h_full().rounded(u(4.)).w(u(64. * count(&r.stat) / most)).bg(hex(tint(&r.color).2)));
            row.child(div().flex_1().min_w_0().child(r.read.clone())).child(to.max_w(u(130.))).child(bar).child(
                div().flex_none().w(u(58.)).text_right().text_color(hex(pal::MUTED)).child(if r.dead {
                    "—".into()
                } else {
                    r.stat.clone()
                }),
            )
        }))
    }

    /// 作った列の、作り方の 2 択。
    pub(super) fn maker_pick(&self, mut r: Row, cx: &mut Cx) -> Row {
        let on = self.panel.as_ref().is_some_and(|p| p.making);
        let how = [
            (false, "lcMake=fx", "式で作る", "列や関数の式の答えを、この列の値にします"),
            (true, "lcMake=rule", "ルールで作る", "条件 → 値 を上から順に見て、最初に当てはまった行の値にします。式は書きません"),
        ];
        for (rule, id, words, tip) in how {
            let d = div().flex().flex_none().items_center().gap(u(5.)).h(u(24.)).child(radio(on == rule, false)).child(line(words));
            let d = d.id(id).cursor_pointer().tooltip(move |w, cx| Tooltip::new(tip).build(w, cx));
            let d = d.on_click(cx.listener(move |me, _, w, cx| {
                if on != rule {
                    me.make_by_rule(rule, w, cx)
                }
            }));
            r = r.child(d, Some(id.into()));
        }
        r
    }

    /* ---- 直す所 ---- */

    /// 左（試した結果）と右（ルールの行）。
    pub(super) fn rule_body(&self, v: &ruled::Vm, w: &Window, cx: &mut Cx) -> Div {
        let Some(r) = self.panel.as_ref().and_then(|p| p.rule.as_ref()) else { return div() };
        let left =
            div().flex().flex_col().flex_none().w(u(300.)).h_full().border_r_1().border_color(hex(pal::LINE)).child(self.rule_tries(v, r));
        let mut main = div().flex().flex_col().gap(u(10.));
        main = main.child(self.rule_top(v, r, w, cx));
        for i in 0..v.rows.len() {
            main = main.child(self.rule_row(v, i, w, cx));
        }
        let add = |id: &'static str, t: &str, a: Act, cx: &mut Cx| {
            let b = ghost_btn(t.to_string()).h(u(30.)).text_color(hex(pal::H_INPUT)).id(id).cursor_pointer();
            b.on_click(cx.listener(move |me, _, w, cx| me.rule_act(a.clone(), w, cx)))
        };
        let mut foot = Row::new(div().flex().gap(u(8.))).child(add("lr-add-row", "＋ 行を足す", Act::Row, cx), Some("lr-add-row".into()));
        if !r.ed.has_else() {
            foot = foot.child(add("lr-add-else", "＋ どれにも当てはまらないとき", Act::Else, cx), Some("lr-add-else".into()));
        }
        main = main.child(foot.done());
        let more = r.scroll.max_offset().y > px(0.5);
        let right = div().id("lr-main").size_full().overflow_y_scroll().track_scroll(&r.scroll);
        let right = right.pl(u(16.)).pr(u(if more { 16. + BAR } else { 16. })).py(u(12.)).child(main);
        div().flex().flex_1().min_h_0().child(left).child(Self::rolled(right, &r.scroll, "rule", w, cx).bg(hex(pal::SURFACE_1)))
    }

    /// 名前（新しいルールだけ）・使っている列・何の値で比べるか。
    fn rule_top(&self, v: &ruled::Vm, r: &RuleUi, w: &Window, cx: &mut Cx) -> Div {
        let mut out = div().flex().flex_col().gap(u(8.));
        if !r.ed.saved {
            let f = self.rule_field(&Field::Name, w, cx).map(|f| f.w(u(260.)));
            let row = Row::new(band()).child(label("ルールの名前"), None).child(f.unwrap_or_else(div), Some("lr-name".into()));
            out = out.child(row.child(div().text_size(u(12.)).text_color(hex(pal::MUTED)).child(v.usage.clone()), None).done());
        }
        if r.ed.saved {
            let row = band().child(label("使っている列")).child(line(v.usage.clone()).min_w_0().font_weight(FontWeight::BOLD));
            let note = div().flex_none().text_size(u(12.)).text_color(hex(pal::WARN_INK)).child("直すと、全部の列に効きます");
            out = out.child(row.when(v.used > 1, |d| d.child(note)));
        }
        let mut by = Row::new(band()).child(label("比べる値"), None);
        for (on, id, t) in [(false, "lrMode=raw", "元のデータ"), (true, "lrMode=shown", "表示の値")] {
            let d = div().flex().flex_none().items_center().gap(u(5.)).h(u(24.)).child(radio(v.shown == on, false)).child(line(t));
            let d = d.id(id).cursor_pointer();
            by = by.child(d.on_click(cx.listener(move |me, _, w, cx| me.rule_act(Act::Shown(on), w, cx))), Some(id.into()));
        }
        let what = if v.shown {
            "値の整え方（桁・日付の形）の後の値で比べます"
        } else {
            "ファイルにある値のまま比べます"
        };
        out = out.child(by.child(div().text_size(u(12.)).text_color(hex(pal::MUTED)).child(what), None).done());
        let lead = "上の行から順に見て、最初に当てはまった行を使います。";
        out.child(div().text_size(u(12.)).text_color(hex(pal::MUTED)).child(lead))
    }

    fn rule_field(&self, f: &Field, w: &Window, cx: &Cx) -> Option<Div> {
        let r = self.panel.as_ref()?.rule.as_ref()?;
        let st = &r.fields.iter().find(|x| x.0 == f.key())?.1;
        let d = plain_field(st, 28., 13., gpui::Focusable::focus_handle(st.read(cx), cx).is_focused(w)).flex_none();
        Some(if r.ed.bad.as_ref() == Some(f) { ringed(d, pal::DANGER) } else { d })
    }

    /// 条件に付ける小さなボタン。
    fn rule_btn(&self, id: SharedString, t: &str, tip: &'static str, a: Act, cx: &mut Cx) -> Stateful<Div> {
        let b = dashed(t, true).id(id).cursor_pointer().tooltip(move |w, cx| Tooltip::new(tip).build(w, cx));
        b.on_click(cx.listener(move |me, _, w, cx| me.rule_act(a.clone(), w, cx)))
    }

    fn rule_bin(&self, id: SharedString, tip: &'static str, a: Act, cx: &mut Cx) -> Stateful<Div> {
        let b = bin_btn().hover(|s| s.bg(hex(pal::SURFACE_4))).id(id).cursor_pointer();
        b.tooltip(move |w, cx| Tooltip::new(tip).build(w, cx)).on_click(cx.listener(move |me, _, w, cx| me.rule_act(a.clone(), w, cx)))
    }

    /// 1 行: 順位・条件・出す字と色。
    fn rule_row(&self, v: &ruled::Vm, i: usize, w: &Window, cx: &mut Cx) -> Div {
        let Some(ed) = self.panel.as_ref().and_then(|p| p.rule.as_ref()).map(|r| &r.ed) else { return div() };
        let (row, vm) = (&ed.rows[i], &v.rows[i]);
        let step = |up: bool, off: bool, cx: &mut Cx| {
            let id = SharedString::from(format!("lr-{}={i}", if up { "up" } else { "down" }));
            let d = div().id(id.clone()).flex().items_center().justify_center().size(u(20.)).rounded(u(4.)).text_size(u(10.));
            let d = d.text_color(hex(if off { 0xc3ccd4 } else { pal::MUTED })).child(if up { "▲" } else { "▼" });
            let d = if off {
                d
            } else {
                let tip = if up { "1 つ上へ" } else { "1 つ下へ" };
                d.cursor_pointer()
                    .hover(|s| s.bg(hex(pal::SURFACE_4)))
                    .tooltip(move |w, cx| Tooltip::new(tip).build(w, cx))
                    .on_click(cx.listener(move |me, _, w, cx| me.rule_act(Act::RowMove(i, up), w, cx)))
            };
            (d, Some(id))
        };
        let (up, up_id) = step(true, i == 0, cx);
        let (down, down_id) = step(false, i + 1 == v.rows.len(), cx);
        let no = div().text_size(u(15.)).font_weight(FontWeight::BOLD).text_color(hex(pal::H_INPUT)).child((i + 1).to_string());
        let rank = Row::new(div().flex().flex_col().flex_none().items_center().w(u(28.)).pt(u(4.)));
        let rank = rank.child(no, None).child(up, up_id).child(down, down_id).done();
        let mut body = div().flex().flex_col().flex_1().min_w_0().gap(u(6.));
        if vm.other {
            body = body.child(div().h(u(28.)).flex().items_center().font_weight(FontWeight::BOLD).child(vm.read.clone()));
        } else {
            let items = row["conditions"].as_array().map_or(&[][..], Vec::as_slice);
            body = body.child(self.rule_items(items, &[i], w, cx)).child(self.rule_adds(&[i], cx));
            // かつ・または が並ぶと、先に結ぶ所が見えないので、言葉で添える
            if items.len() > 1 || items.iter().any(|c| c["items"].is_array()) {
                let read = div().pl(u(JOIN + 6.)).text_size(u(12.)).line_height(u(18.)).text_color(hex(pal::MUTED));
                body = body.child(read.child(format!("読み方: {}", vm.read)));
            }
        }
        // 出す字と色
        let text = self.rule_field(&Field::Out(i), w, cx).unwrap_or_else(div).w(u(220.));
        let word = div().flex_none().w(u(JOIN)).text_size(u(12.5)).font_weight(FontWeight::BOLD).text_color(hex(pal::MUTED));
        let to = Row::new(div().flex().flex_wrap().items_center().gap(u(6.)).pt(u(6.)).border_t_1().border_color(hex(pal::LINE_SOFT)));
        let mut to = to.child(word.child(if ed.makes { "→ 値" } else { "→ 表示" }), None);
        to = to.child(text, Some(Field::Out(i).key().into()));
        let color = rules::COLORS.iter().find(|c| c.0 == vm.color).unwrap_or(&rules::COLORS[0]);
        let words = if color.0.is_empty() { color.1.to_string() } else { format!("● {}", color.1) };
        to = self.rule_pick(to, (format!("lr-color={i}"), words, 132., tint(&vm.color).0), w, cx);
        let del = self.rule_bin(format!("lr-row-del={i}").into(), "条件ごと、この行を消します", Act::RowDrop(i), cx);
        let stat = div().flex_1().text_right().text_size(u(12.)).text_color(hex(if vm.dead { pal::WARN_INK } else { pal::MUTED }));
        to = to.child(stat.child(vm.stat.clone()), None).child(del, Some(format!("lr-row-del={i}").into()));
        let body = body.child(to.done());
        let card = div().flex().gap(u(8.)).px(u(10.)).py(u(8.)).rounded(u(9.)).border_1().bg(hex(pal::SURFACE));
        card.border_color(hex(if vm.dead { pal::AMBER_LINE } else { pal::LINE })).child(rank).child(body)
    }

    /// 選ぶ欄を足す（開いていれば並びも）。
    fn rule_pick(&self, row: Row, (id, words, wide, ink): (String, String, f32, u32), w: &Window, cx: &mut Cx) -> Row {
        let id = SharedString::from(id);
        let find = id.starts_with("lr-left") || id.starts_with("lr-right");
        let sel = self.fx_box(id.clone(), words, find, cx).w(u(wide)).text_color(hex(ink));
        let mut d = div().relative().flex_none().child(sel);
        if self.panel.as_ref().is_some_and(|p| p.pick.as_ref() == Some(&id)) {
            let list = self.fx_list(id.clone(), find, if find { 260. } else { 180. }, 0., w, cx);
            d = d.child(div().absolute().left_0().bottom(u(-2.)).child(drop_list(28., list, 3)));
        }
        row.child(d, Some(id))
    }

    /// 条件・かっこの並び。
    fn rule_items(&self, items: &[Value], at: &[usize], w: &Window, cx: &mut Cx) -> Div {
        let mut out = div().flex().flex_col().gap(u(6.));
        for (k, it) in items.iter().enumerate() {
            let p: Vec<usize> = at.iter().copied().chain([k]).collect();
            let or = it["join"] == "or";
            // 前とのつなぎ（押すと替わる）。先頭は「もし」
            let id = SharedString::from(format!("lr-join={}", path_key(&p)));
            let join = div().flex().flex_none().items_center().justify_center().gap(u(3.)).w(u(JOIN)).h(u(26.)).text_size(u(12.5));
            let join = if k == 0 {
                join.justify_start().text_color(hex(pal::MUTED)).font_weight(FontWeight::BOLD).child(if at.len() == 1 {
                    "もし"
                } else {
                    ""
                })
            } else {
                let (ink, bg) = if or { (pal::WARN_INK, pal::AMBER_SOFT) } else { (pal::H_INPUT, pal::INPUT_SOFT) };
                join.rounded(u(6.))
                    .bg(hex(bg))
                    .text_color(hex(ink))
                    .font_weight(FontWeight::BOLD)
                    .border_1()
                    .border_color(hex(ink).opacity(0.35))
                    .child(if or { "または" } else { "かつ" })
                    .child(
                        // 押すと替わる印
                        div().text_size(u(11.)).child("⇄"),
                    )
            };
            let to = p.clone();
            let join = join.id(id.clone()).when(k > 0, |d| {
                d.cursor_pointer()
                    .tooltip(|w, cx| Tooltip::new("押すと かつ ⇄ または が替わります（かつ が先に結びます）").build(w, cx))
                    .on_click(cx.listener(move |me, _, w, cx| me.rule_act(Act::Join(to.clone()), w, cx)))
            });
            let del = format!("lr-del={}", path_key(&p));
            if let Some(x) = it["items"].as_array() {
                let head = Row::new(div().flex().items_center().gap(u(6.)));
                let head = head.child(line("（ ）の中を先に決めます").flex_1().text_size(u(12.)).text_color(hex(pal::MUTED)), None);
                let un = format!("lr-unwrap={}", path_key(&p));
                let off = self.rule_btn(un.clone().into(), "かっこを外す", "中の条件は残します", Act::Unwrap(p.clone()), cx);
                let head = head.child(off, Some(un.into()));
                let x_btn = self.rule_bin(del.clone().into(), "かっこを、中の条件ごと消します", Act::Remove(p.clone()), cx);
                let head = head.child(x_btn, Some(del.into())).done();
                let boxed = div().flex().flex_col().flex_1().min_w_0().gap(u(6.)).px(u(8.)).py(u(6.)).rounded(u(7.));
                let boxed = boxed.bg(hex(pal::SURFACE_2)).border_1().border_l_4().border_color(hex(0xb9c9d6));
                let boxed = boxed.child(head).child(self.rule_items(x, &p, w, cx)).child(self.rule_adds(&p, cx));
                out = out.child(Row::new(div().flex().items_start().gap(u(6.))).child(join, Some(id)).child(boxed, None).done());
                continue;
            }
            let mut row = Row::new(div().flex().flex_wrap().items_center().gap(u(6.))).child(join, Some(id));
            row = self.rule_side(row, it, &p, "left", w, cx);
            let op = it["op"].as_str().unwrap_or("");
            // 部品の文と同じ順: 左辺 が 値 以上
            for (side, lead) in [("right", "が"), ("right2", "〜")] {
                if !it[side].is_null() {
                    row = row.child(div().text_color(hex(pal::MUTED)).child(lead), None);
                    row = self.rule_side(row, it, &p, side, w, cx);
                }
            }
            let words = rules::OPS.iter().find(|o| o.0 == op).map_or(op, |o| o.1).to_string();
            let wide = text_w(w, &words, 13., false) + 38.;
            row = self.rule_pick(row, (format!("lr-op={}", path_key(&p)), words, wide, pal::INK), w, cx);
            // 1 つだけのときは「＋ かっこ」で足りる
            if Editor::deeper(at) && items.len() > 1 {
                let id = format!("lr-wrap={}", path_key(&p));
                let b = self.rule_btn(
                    id.clone().into(),
                    "くくる",
                    "この条件をかっこでくくります（中に条件を足せます）",
                    Act::Wrap(p.clone()),
                    cx,
                );
                row = row.child(b, Some(id.into()));
            }
            if items.len() > 1 || at.len() > 1 {
                let b = self.rule_bin(del.clone().into(), "この条件を消します", Act::Remove(p.clone()), cx);
                row = row.child(b, Some(del.into()));
            }
            out = out.child(row.done());
        }
        out
    }

    /// 条件の辺: 列の選び、または打つ欄（右に「列 ▾」をつなぐ）。
    fn rule_side(&self, row: Row, c: &Value, p: &[usize], side: &'static str, w: &Window, cx: &mut Cx) -> Row {
        let Some(panel) = &self.panel else { return row };
        let (s, id) = (&c[side], format!("lr-{side}-of={}", path_key(p)));
        let l = &panel.s.draft;
        let own = panel.rule.as_ref().map_or("", |r| r.ed.col.as_str());
        let calc = s["kind"] == "calc";
        if calc || s["kind"] == "value" || s.is_null() {
            let f = Field::Side(p.to_vec(), side);
            let wide = if calc { 280. } else { 120. };
            let Some(st) = panel.rule.as_ref().and_then(|r| r.fields.iter().find(|x| x.0 == f.key())) else { return row };
            let on = gpui::Focusable::focus_handle(st.1.read(cx), cx).is_focused(w);
            let b = self.turning((&st.1, f.key(), u(wide)), on, id.into(), w, cx);
            let bad = panel.rule.as_ref().is_some_and(|r| r.ed.bad.as_ref() == Some(&f));
            let b = if bad { ringed(b, pal::DANGER) } else { b };
            return row.child(b, None);
        }
        let words = match s["kind"].as_str() {
            Some("self") => format!("この列（{}）", l.label(own)),
            _ => l.label(s["column"].as_str().unwrap_or("")).to_string(),
        };
        let wide = (text_w(w, &words, 13., false) + 38.).clamp(64., 210.);
        self.rule_pick(row, (id, words, wide, pal::INK), w, cx)
    }

    /// 条件を足すボタン。
    fn rule_adds(&self, p: &[usize], cx: &mut Cx) -> Div {
        let at = path_key(p);
        let mut row = Row::new(div().flex().items_center().gap(u(6.)).pl(u(JOIN + 6.)));
        let and = self.rule_btn(
            format!("lr-and={at}").into(),
            "＋ かつ",
            "前と両方当てはまるときだけ、にします",
            Act::Add(p.to_vec(), false),
            cx,
        );
        row = row.child(and, Some(format!("lr-and={at}").into()));
        let or = self.rule_btn(
            format!("lr-or={at}").into(),
            "＋ または",
            "どれかのまとまりが当てはまればよい、にします",
            Act::Add(p.to_vec(), true),
            cx,
        );
        row = row.child(or, Some(format!("lr-or={at}").into()));
        if Editor::deeper(p) {
            let tip = "かっこの中を先に決めます（例: A かつ（B または C））";
            let b = self.rule_btn(format!("lr-paren={at}").into(), "＋ かっこ", tip, Act::Paren(p.to_vec()), cx);
            row = row.child(b, Some(format!("lr-paren={at}").into()));
        }
        row.done()
    }

    /// 試した結果（読んだ行の先頭）。
    fn rule_tries(&self, v: &ruled::Vm, r: &RuleUi) -> Div {
        let head = div().flex().flex_col().gap(u(2.)).px(u(12.)).py(u(10.)).border_b_1().border_color(hex(pal::LINE));
        let head = head
            .child(div().font_weight(FontWeight::BOLD).child("試した結果"))
            .child(div().text_size(u(12.)).line_height(u(17.)).text_color(hex(pal::MUTED)).child(v.base.clone()));
        let head = head.child(div().text_size(u(12.)).line_height(u(17.)).child(v.sum.clone()));
        let one = |t: &ruled::Try| {
            let row = div().flex().items_center().gap(u(6.)).h(u(30.)).px(u(12.)).border_b_1().border_color(hex(pal::LINE_SOFT));
            let from = if t.from.is_empty() { "（空欄）".to_string() } else { t.from.clone() };
            let to = if t.to.is_empty() { "（空欄）" } else { &t.to };
            let to = if t.row.is_some() && !t.kept { badge(to, t.color) } else { line(to.to_string()).text_color(hex(pal::MUTED)) };
            let at = t.row.map_or("—".to_string(), |n| format!("{n} 行目"));
            row.child(line(from).flex_1().min_w_0())
                .child(div().flex_none().text_color(hex(pal::MUTED)).child("→"))
                .child(div().flex_1().min_w_0().flex().child(to.min_w_0()))
                .child(div().flex_none().w(u(44.)).text_right().text_size(u(12.)).text_color(hex(pal::MUTED)).child(at))
        };
        let list = div().id("lr-tries").flex_1().min_h_0().overflow_y_scroll().track_scroll(&r.side).children(v.tries.iter().map(one));
        div().flex().flex_col().size_full().child(head).child(list)
    }

    /// 足: 削除・同じ意味の式・やめる・保存（聞いている間は、その答え）。
    pub(super) fn rule_foot(&self, v: &ruled::Vm, cx: &mut Cx) -> Div {
        let saved = self.panel.as_ref().and_then(|p| p.rule.as_ref()).is_some_and(|r| r.ed.saved);
        let bar = div().flex().flex_none().items_center().gap(u(8.)).px(u(16.)).h(u(56.)).border_t_1().border_color(hex(pal::LINE));
        let bar = Row::new(bar.bg(hex(pal::SURFACE_2)));
        let button = |b: Div, id: &'static str| b.id(id).cursor_pointer();
        if let Some(a) = v.ask {
            let (t, yes, no) = match a {
                Ask::Leave => ("直した内容を保存していません。".to_string(), "保存して戻る", Some("捨てて戻る")),
                Ask::Delete if v.used == 0 => ("このルールを削除します。使っている列はありません。".to_string(), "削除する", None),
                Ask::Delete => (format!("使っている列「{}」は元の値のまま、ルールで作った列は空欄になります。", v.usage), "削除する", None),
            };
            let words = div().flex_1().min_w_0().font_weight(FontWeight::BOLD).text_color(hex(pal::WARN_INK)).child(t);
            let mut bar = bar.child(words, None);
            let stay = button(ghost_btn("続けて直す"), "lr-stay").on_click(cx.listener(|me, _, _, cx| me.rule_answer(2, cx)));
            bar = bar.child(stay, Some("lr-stay".into()));
            if let Some(no) = no {
                let b =
                    button(ghost_btn(no), "lr-toss").text_color(hex(DISCARD)).on_click(cx.listener(|me, _, _, cx| me.rule_answer(1, cx)));
                bar = bar.child(b, Some("lr-toss".into()));
            }
            let yes = done_btn(yes, a == Ask::Delete);
            return bar
                .child(button(yes, "lr-yes").on_click(cx.listener(|me, _, _, cx| me.rule_answer(0, cx))), Some("lr-yes".into()))
                .done();
        }
        let mut bar = bar;
        if saved {
            let b = button(ghost_btn("このルールを削除"), "lr-delete").text_color(hex(pal::DANGER));
            let b = b.on_click(cx.listener(|me, _, _, cx| {
                if let Some(r) = me.panel.as_mut().and_then(|p| p.rule.as_mut()) {
                    r.ed.ask = Some(Ask::Delete);
                }
                cx.notify();
            }));
            bar = bar.child(b, Some("lr-delete".into()));
        }
        // ルールで作る列は「式で作る」に替えれば同じ式が残るので、押す所は要らない
        if !self.panel.as_ref().is_some_and(|p| p.making) {
            let tip = "同じ意味の式を「この列の作り方」に入れます（色は式にできません）";
            let b = button(ghost_btn("読み替えをやめて式にする"), "lr-formula").tooltip(move |w, cx| Tooltip::new(tip).build(w, cx));
            bar = bar.child(b.on_click(cx.listener(|me, _, _, cx| me.rule_to_formula(cx))), Some("lr-formula".into()));
        }
        let words = match () {
            _ if !v.why.is_empty() => (v.why.as_str(), pal::DANGER),
            _ if !self.told.0.is_empty() => (self.told.0.as_str(), pal::LL_TEAL_DARK),
            _ if v.dirty => ("保存していない変更があります", pal::WARN_INK),
            _ => ("", pal::MUTED),
        };
        let words = div().flex_1().min_w_0().px(u(8.)).text_size(u(12.5)).text_color(hex(words.1)).child(words.0.to_string());
        bar = bar.child(words, Some("lr-why".into()));
        let back = button(ghost_btn("戻る"), "lr-back").on_click(cx.listener(|me, _, _, cx| {
            me.leave_rule(cx);
        }));
        let save = button(done_btn("保存して使う", false), "lr-save").on_click(cx.listener(|me, _, _, cx| me.save_rule(cx)));
        bar.child(back, Some("lr-back".into())).child(save, Some("lr-save".into())).done()
    }
}

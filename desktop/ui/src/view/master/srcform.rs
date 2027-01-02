//! データ元を直す欄（開いた行の所に出る）: 5 つの畳める段・確かめる・保存・既定に戻す・消す。決まりは `model::srcform`。

use super::sources::{checked, said_box, warn_tag, Mood, Open, Said};
use super::srcjoin::Trial;
use super::srcwork::Work;
use super::*;
use crate::model::sources as so;
use crate::model::srcform::{self as sf, Bit, Cols, Field, Form, Head, Look, Pick, Put as P, Sec};
use crate::view::pathpick::{self, PathPick};
use crate::widgets::{
    drop_list, edit_field, ghost_btn, ghost_off, long_list, primary_btn, primary_btn_off, rows_high, select_list, select_opt,
};
use gpui::{MouseDownEvent, SharedString};

/// 段の見出しの高さ。
const SEC: f32 = 36.;
const GAP: f32 = 12.;

/// 読んだ列（読んでいる間・読めないときは言葉）。
#[derive(Clone, Default)]
pub(super) struct Col {
    pub got: Option<Cols>,
    pub err: String,
}

pub(super) struct Card {
    pub f: Form,
    pub ins: HashMap<String, Entity<InputState>>,
    /// 開いている選びの欄と、いまの押下で閉じた欄
    pub pick: Option<String>,
    shut: Option<String>,
    pick_roll: ScrollHandle,
    pub said: Option<Said>,
    pub cols: HashMap<String, Col>,
    pub trial: Trial,
    pub work: Work,
    path: Option<(String, Entity<PathPick>)>,
    /// 焦点を移す欄（次に描くとき）
    jump: Option<String>,
}

/// 長い仕事の続き。
type Then = Box<dyn FnOnce(&mut Master, &mut Cx)>;

impl Master {
    /// 直す欄を組む（src.open から）。
    pub(super) fn card_open(&mut self, sec: Option<Sec>, cx: &mut Cx) {
        let (Some(d), Some(open)) = (&self.src.data, &self.src.open) else { return };
        let mut f = Form::new(
            d,
            &match open {
                Open::Row(k) => match so::by_key(so::items(d), k) {
                    Some(x) => sf::Open::Edit(x),
                    None => return,
                },
                Open::New(g) => sf::Open::Add(g),
                Open::View(b) => sf::Open::View(b),
                Open::Other(_) => return,
            },
        );
        if let Some(s) = sec.filter(|s| f.secs().contains(s)) {
            f.sec = s;
        }
        let (folder, left) = (f.src["kind"] == "folder", f.left_key());
        let card = Card {
            f,
            ins: HashMap::new(),
            pick: None,
            shut: None,
            pick_roll: ScrollHandle::new(),
            said: None,
            cols: HashMap::new(),
            trial: Trial::default(),
            work: Work::default(),
            path: None,
            jump: Some(String::new()),
        };
        self.src.card = Some(Box::new(card));
        if folder {
            self.work_load(cx);
        }
        if !left.is_empty() {
            self.cols_load(left, cx);
        }
        self.join_ready(cx);
        cx.notify();
    }

    pub(super) fn card_say(&mut self, mood: Mood, words: impl Into<String>, cx: &mut Cx) {
        if let Some(c) = &mut self.src.card {
            c.said = Some((mood, words.into()));
        }
        cx.notify();
    }

    /// 列の手がかりを読む（写している間は、写し終えるまで読み直す）。
    pub(super) fn cols_load(&mut self, key: String, cx: &mut Cx) {
        let Some(c) = self.src.card.as_mut().filter(|c| !c.cols.contains_key(&key)) else { return };
        c.cols.insert(key.clone(), Col::default());
        cx.spawn(async move |this, cx| loop {
            let task = cx.update(|cx| api(cx).send_keep(cx, "GET", &format!("/api/sources/{key}/columns"), String::new(), Value::Null));
            let got = task.await.unwrap_or_else(|e| json!({ "error": e }));
            let copying = got["kind"] == "copying";
            let col = match got["error"].as_str() {
                None => Col { got: Some(Cols::read(&got)), err: String::new() },
                Some(_) if copying => Col { got: None, err: "ファイルを手元へ写しています…".into() },
                Some(e) => Col { got: None, err: e.into() },
            };
            let on = this.update(cx, |me, cx| {
                let Some(c) = me.src.card.as_mut().filter(|c| c.cols.contains_key(&key)) else { return false };
                c.cols.insert(key.clone(), col);
                me.join_heal(cx);
                cx.notify();
                true
            });
            if !copying || !on.unwrap_or(false) {
                return;
            }
            cx.background_executor().timer(Duration::from_secs(2)).await;
        })
        .detach();
    }

    /// 選んだ・打った値を入れる（結合・結ぶファイルの欄は、それぞれの係へ）。
    fn card_set(&mut self, id: &str, v: String, cx: &mut Cx) {
        if let Some(rest) = id.strip_prefix("j.") {
            return self.join_set(rest, v, cx);
        }
        if let Some(row) = id.strip_prefix("wl.") {
            return self.work_put(row.parse().unwrap_or(0), json!({"ファイル名": v}), format!("結ぶファイルを「{v}」にしました"), cx);
        }
        let Some(c) = &mut self.src.card else { return };
        let new_base = id == "base" && c.f.val("base") != v;
        c.f.set(id, v.clone());
        if new_base {
            self.join_reset(cx);
            self.cols_load(v, cx);
        }
        cx.notify();
    }

    fn sec_open(&mut self, sec: Sec, cx: &mut Cx) {
        let Some(c) = &mut self.src.card else { return };
        if c.f.sec != sec {
            (c.f.sec, c.pick, c.path, c.jump) = (sec, None, None, Some(String::new()));
            self.src.reveal = true;
        }
        cx.notify();
    }

    /// 接続の段を開き、その欄へ焦点を移す。
    pub(super) fn conn_jump(&mut self, field: &str, cx: &mut Cx) {
        self.sec_open(Sec::Conn, cx);
        if let Some(c) = &mut self.src.card {
            c.jump = Some(format!("c.{field}"));
        }
    }

    fn path_open(&mut self, id: String, what: Pick, cx: &mut Cx) {
        let Some(c) = &mut self.src.card else { return };
        let (from, pat) = (c.f.pick_from(&id), c.f.val("c.pattern").to_string());
        let v = cx.new(|cx| PathPick::new(what, from, pat, cx));
        let to = id.clone();
        cx.subscribe(&v, move |me: &mut Self, _, ev: &pathpick::Ev, cx| {
            let Some(c) = &mut me.src.card else { return };
            c.path = None;
            if let pathpick::Ev::Picked(p) = ev {
                // 打つ欄は、入れた値で作り直す
                c.ins.remove(&to);
                c.f.set(&to, p.clone());
            }
            c.jump = Some(to.clone());
            cx.notify();
        })
        .detach();
        c.path = Some((id, v));
        cx.notify();
    }

    // ---- 送る ----

    fn card_check(&mut self, cx: &mut Cx) {
        let Some((path, body)) = self.src.card.as_ref().and_then(|c| c.f.check()) else { return };
        self.card_say(Mood::Wait, "確かめています…", cx);
        let task = api(cx).send_keep(cx, "POST", &path, String::new(), body);
        cx.spawn(async move |this, cx| {
            let got = task.await.unwrap_or_else(|e| json!({ "error": e }));
            let _ = this.update(cx, |me, cx| {
                let (mood, words) = checked(&got);
                me.card_say(mood, words, cx);
            });
        })
        .detach();
    }

    /// 断られた: 欄に理由を出す（聞いている途中なら、そこにも）。
    fn card_bad(&mut self, got: &Value, what: &str, cx: &mut Cx) -> bool {
        let Some(e) = got["error"].as_str() else { return false };
        let words = if got["kind"] == "conflict" {
            format!("開いたあとに、ほかの PC が{what}を変えました。読み直してから直してください。")
        } else {
            format!("✕ {e}")
        };
        self.card_say(Mood::Bad, words, cx);
        self.unsaved(cx);
        true
    }

    /// 参照先の接続の設定を、1 つずつ送る。
    fn conn_send(&mut self, mut list: Vec<Value>, what: &'static str, then: Then, cx: &mut Cx) {
        let Some(key) = self.src.card.as_ref().map(|c| c.f.key().to_string()) else { return };
        if list.is_empty() {
            return then(self, cx);
        }
        let one = list.remove(0);
        let send = ("PUT", format!("/api/sources/{key}/conn"), String::new(), one.clone());
        let next = move |me: &mut Self, got: Value, cx: &mut Cx| {
            if me.card_bad(&got, "この設定", cx) {
                return;
            }
            // 後の設定で止まっても、送れた分は送り直さない
            if let Some(c) = &mut me.src.card {
                c.f.settled(&one, &got);
            }
            me.conn_send(list, what, then, cx);
        };
        self.push(send, what, next, cx);
    }

    pub(super) fn card_save(&mut self, go: Option<Go>, cx: &mut Cx) {
        if self.saving || !self.src_can() {
            return;
        }
        let Some(c) = &self.src.card else { return };
        let (list, rescan) = (c.f.settings(), c.f.rescans());
        let (words, body, key, new) = (c.f.done(), c.f.body(), c.f.key().to_string(), c.f.is_new());
        self.card_say(Mood::Wait, "保存しています…", cx);
        let row = move |me: &mut Self, cx: &mut Cx| {
            let (how, path) = if new { ("POST", "/api/sources".into()) } else { ("PUT", format!("/api/sources/{key}")) };
            let then = move |me: &mut Self, got: Value, cx: &mut Cx| {
                if me.card_bad(&got, "このデータ元", cx) {
                    return;
                }
                let g = body_group(&got);
                me.src.fresh.retain(|x| *x != g);
                me.src.again = rescan.then_some(Sec::Equip);
                if !rescan {
                    me.src.close();
                    me.due = true;
                }
                me.src_done(words, cx);
                if let Some(go) = go {
                    me.go(go, cx);
                }
            };
            me.push((how, path, String::new(), body), "保存", then, cx);
        };
        self.conn_send(list, "保存", Box::new(row), cx);
    }

    /// 消す・既定に戻す前に聞く。
    fn card_ask(&mut self, reset: bool, cx: &mut Cx) {
        let Some(c) = &self.src.card else { return };
        let name = c.f.title().to_string();
        let (title, words, yes) = match (reset, c.f.view) {
            (true, _) => {
                ("既定に戻しますか", format!("{name}の場所を、配った設定（既定）に戻します。全員の PC に効きます。"), "既定に戻す")
            }
            (_, true) => ("結合した表を消しますか", c.f.drop_words(), "この表を消す"),
            _ => ("データ元を消しますか", c.f.drop_words(), "データ元を消す"),
        };
        self.sure(title, words, yes, if reset { Sure::Reset } else { Sure::Source }, cx);
    }

    pub(super) fn card_reset(&mut self, cx: &mut Cx) {
        let Some(c) = &self.src.card else { return };
        if c.f.key() != "lot" {
            return self.card_drop(cx);
        }
        let (list, name) = (c.f.resets(), c.f.title().to_string());
        self.card_say(Mood::Wait, "戻しています…", cx);
        let then = move |me: &mut Self, cx: &mut Cx| {
            me.src.close();
            me.src_done(format!("✓ {name}の場所を既定に戻しました。"), cx);
        };
        self.conn_send(list, "保存", Box::new(then), cx);
    }

    pub(super) fn card_drop(&mut self, cx: &mut Cx) {
        let Some(c) = &self.src.card else { return };
        let words = if c.f.src["builtin"] == true {
            "✓ 既定に戻しました。".to_string()
        } else {
            format!("✓ データ元「{}」を消しました。", c.f.title())
        };
        let rev = so::text(&c.f.src["rev"]);
        let send = ("DELETE", format!("/api/sources/{}", c.f.key()), format!("rev={rev}"), json!({}));
        self.card_say(Mood::Wait, "消しています…", cx);
        let then = move |me: &mut Self, got: Value, cx: &mut Cx| {
            if !me.card_bad(&got, "このデータ元", cx) {
                me.src.close();
                me.src_done(words, cx);
            }
        };
        self.push(send, "削除", then, cx);
    }

    // ---- 支度 ----

    /// 打つ欄を作る（窓が要る）・焦点を移す。
    pub(super) fn card_dress(&mut self, window: &mut Window, cx: &mut Cx) {
        let can = self.src_can();
        let (Some(c), Some(d)) = (self.src.card.as_mut(), &self.src.data) else { return };
        let fields = c.f.fields(c.f.sec, d, &self.src.fresh, None);
        let mut ids: Vec<(String, String)> = Vec::new();
        for f in &fields {
            match f.put {
                P::Line => ids.push((f.id.clone(), f.hint.clone())),
                P::Groups(_) if c.f.naming => ids.push((NEW_GROUP.into(), "グループの名前（例: 台帳）".into())),
                _ => {}
            }
        }
        for (id, hint) in ids.iter().filter(|_| can) {
            if c.ins.contains_key(id) {
                continue;
            }
            let key = if id == NEW_GROUP { "group" } else { id };
            let (v, to) = (c.f.val(key).to_string(), key.to_string());
            let st = cx.new(|cx| InputState::new(window, cx).placeholder(hint.clone()).default_value(v));
            cx.subscribe(&st, move |me: &mut Self, st, ev: &InputEvent, cx| match ev {
                InputEvent::Change => {
                    let v = st.read(cx).value().to_string();
                    me.card_set(&to, v, cx);
                }
                InputEvent::PressEnter { .. } => me.card_save(None, cx),
                _ => {}
            })
            .detach();
            c.ins.insert(id.clone(), st);
        }
        if let Some(id) = c.jump.take() {
            let first = fields.iter().find(|f| f.put == P::Line).map(|f| f.id.clone());
            let id = if id.is_empty() { first } else { Some(id) };
            match id.and_then(|i| c.ins.get(&i)) {
                Some(st) => st.read(cx).focus_handle(cx).focus(window, cx),
                None => self.focus.focus(window, cx),
            }
        }
    }

    // ---- 描く ----

    /// 欄の中で使える幅。
    fn card_room(w: f32) -> f32 {
        w - 92.
    }

    pub(super) fn card_view(&mut self, w: f32, window: &mut Window, cx: &mut Cx) -> Div {
        self.card_dress(window, cx);
        self.work_dress(window, cx);
        let (Some(c), Some(d)) = (&self.src.card, &self.src.data) else { return div() };
        let box_ = div().flex().flex_col().flex_none().gap(u(10.)).mx(u(12.)).my(u(8.)).w(u(w - 34.)).p(u(14.)).rounded(u(10.));
        let box_ =
            box_.border_1().border_color(hex(0xa9c2d8)).bg(hex(pal::SURFACE)).shadow(vec![drop_shadow(0., 4., 14., alpha(0x0c2230, 0.1))]);
        let role = (!c.f.is_new()).then(|| so::role(&c.f.src)).flatten();
        let st = (!c.f.is_new()).then(|| so::state(&c.f.src));
        let head =
            div().flex().items_center().gap(u(10.)).child(line(c.f.title().to_string()).text_size(u(16.)).font_weight(FontWeight::BOLD));
        let head = head.children(role.as_ref().map(super::sources::role_tag)).children(st.as_ref().map(super::sources::state_dot));
        let auto = c.cols.get(&c.f.left_key()).and_then(|x| x.got.as_ref()).map(|x| x.auto.clone());
        let heads = c.f.heads(d, c.work.data.as_ref(), auto.as_deref());
        let n = heads.len();
        let mut acc = Row::new(div().flex().flex_col().border_1().border_color(hex(pal::LINE)).rounded(u(8.)));
        for (i, h) in heads.iter().enumerate() {
            let on = h.sec == c.f.sec;
            let id = probe::id("srSec", Some(h.sec.id()));
            acc = acc.child(self.sec_head(h, on, (i == 0, i + 1 == n && !on), cx), Some(id));
            if on {
                let b = div()
                    .flex()
                    .flex_col()
                    .gap(u(10.))
                    .px(u(13.))
                    .py(u(12.))
                    .when(i + 1 < n, |d| d.border_b_1().border_color(hex(pal::LINE_SOFT)));
                acc = acc.child(b.child(self.sec_body(h.sec, Self::card_room(w), window, cx)), None);
            }
        }
        box_.child(head).child(acc.done())
    }

    fn sec_head(&self, h: &Head, on: bool, (top, end): (bool, bool), cx: &mut Cx) -> Stateful<Div> {
        let sec = h.sec;
        let d = div()
            .id(probe::id("srSec", Some(sec.id())))
            .flex()
            .flex_none()
            .items_center()
            .gap(u(10.))
            .h(u(SEC))
            .px(u(12.))
            .cursor_pointer();
        let d = d
            .when(top, |d| d.rounded_t(u(7.)))
            .when(end, |d| d.rounded_b(u(7.)))
            .when(!end, |d| d.border_b_1().border_color(hex(pal::LINE_SOFT)));
        let d = if on { d.bg(hex(pal::INPUT_SOFT)) } else { d.hover(|s| s.bg(hex(pal::SURFACE_2))) };
        let mark = div().flex_none().w(u(12.)).text_size(u(11.)).text_color(hex(pal::H_INPUT)).child(if on { "▼" } else { "▶" });
        let title = div().flex_none().w(u(118.)).text_size(u(13.5)).font_weight(FontWeight::BOLD).child(sec.title());
        let sum = div().flex().flex_1().min_w_0().items_center().gap(u(8.)).overflow_hidden().text_size(u(13.)).text_color(hex(pal::MUTED));
        // 札と、数（太い字）の次には点を入れない
        let mut plain = false;
        let sum = sum.children(h.sum.iter().enumerate().flat_map(|(i, b)| {
            let tag = matches!(b.look, Look::Warn | Look::Miss);
            let dot = (i > 0 && plain && !tag).then(|| div().flex_none().text_color(hex(0xb5c0cc)).child("・").into_any_element());
            plain = !tag && b.look != Look::Bold;
            dot.into_iter().chain([sum_bit(b, &format!("{}-{i}", sec.id())).into_any_element()])
        }));
        d.child(mark).child(title).child(sum).on_click(cx.listener(move |me, _, _, cx| me.sec_open(sec, cx)))
    }

    fn sec_body(&self, sec: Sec, room: f32, window: &mut Window, cx: &mut Cx) -> Div {
        let (Some(c), Some(d)) = (&self.src.card, &self.src.data) else { return div() };
        let note = c.f.note(sec);
        let note = (!note.is_empty()).then(|| div().text_size(u(fs::SM)).line_height(u(19.)).text_color(hex(pal::MUTED)).child(note));
        let out = div().flex().flex_col().gap(u(10.));
        if sec == Sec::Equip && c.f.src["kind"] == "folder" {
            return out.child(self.work_view(room, window, cx));
        }
        if sec == Sec::Join && !(c.f.is_new() && !c.f.view) {
            return out.child(self.join_view(room, window, cx));
        }
        let lot = c.cols.get(&c.f.left_key()).and_then(|x| x.got.as_ref());
        let one = (room - GAP * 3.) / 4.;
        let mut r = Row::new(div().flex().flex_wrap().gap_x(u(GAP)).gap_y(u(10.)));
        for f in c.f.fields(sec, d, &self.src.fresh, lot) {
            let w = one * f.span as f32 + GAP * (f.span as f32 - 1.);
            r = r.child(self.field(&f, w, window, cx).w(u(w)), None);
        }
        out.child(r.done()).children(note)
    }

    fn field(&self, f: &Field, w: f32, window: &mut Window, cx: &mut Cx) -> Div {
        let Some(c) = &self.src.card else { return div() };
        let id = probe::id("srf", Some(&f.id));
        let label = div()
            .id(SharedString::from(format!("{id}-label")))
            .text_size(u(13.))
            .font_weight(FontWeight::BOLD)
            .text_color(hex(pal::RO_INK));
        let label = label.child(line(f.label.clone()));
        let label = if f.tip.is_empty() { label } else { tip(label, f.tip.clone()) };
        let v = c.f.val(&f.id).to_string();
        let body = match &f.put {
            P::Choose(opts) => self.choose(&f.id, opts, &v, (w, f.fixed || !self.src_can()), window, cx),
            P::Groups(opts) => self.group_chips(opts, window, cx),
            P::Line => {
                let mut r = Row::new(div().flex().items_center().gap(u(6.)));
                let mono = f.pick.is_some() || f.id == "c.url" || f.id == "c.pattern";
                let el = match c.ins.get(&f.id) {
                    Some(st) => edit_field(st, 32., 13.5, st.read(cx).focus_handle(cx).is_focused(window), false),
                    None => {
                        let d = div().flex().items_center().h(u(32.)).px(u(8.)).rounded(u(7.)).bg(hex(pal::PLAIN_SOFT)).text_size(u(13.5));
                        d.text_color(hex(if v.is_empty() { pal::MUTED } else { pal::RO_INK })).child(line(if v.is_empty() {
                            f.hint.clone()
                        } else {
                            v
                        }))
                    }
                };
                r = r.child(el.flex_1().min_w_0().when(mono, |d| d.font_family(crate::theme::mono_font())), Some(id));
                if let Some(p) = f.pick.filter(|_| self.src_can()) {
                    r = r.child(self.path_btn(&f.id, p, cx), Some(probe::id("srPick", Some(&f.id))));
                }
                r.done()
            }
        };
        let small = |t: &str, ink: u32| div().text_size(u(fs::XS)).line_height(u(16.)).text_color(hex(ink)).child(t.to_string());
        let d = div().flex().flex_col().gap(u(4.)).child(label).child(body);
        let d = d.when(!f.note.is_empty(), |d| d.child(small(&f.note, pal::MUTED)));
        d.when(!f.warn.is_empty(), |d| d.child(small(&f.warn, 0x7a4a00).font_weight(FontWeight::BOLD)))
    }

    /// 「参照…」と、開いている窓。
    fn path_btn(&self, id: &str, p: Pick, cx: &mut Cx) -> Div {
        let open = self.src.card.as_ref().and_then(|c| c.path.as_ref()).filter(|x| x.0 == id).map(|x| x.1.clone());
        let (key, off) = (id.to_string(), open.is_some());
        let b = pick_btn(probe::id("srPick", Some(id)), p.purpose, off).on_click(cx.listener(move |me, _, _, cx| {
            if !off {
                me.path_open(key.clone(), p, cx);
            }
        }));
        let d = div().relative().flex_none().child(b);
        d.children(open.map(|v| div().absolute().right_0().bottom_0().child(crate::widgets::drop_right(32., v, 3))))
    }

    /// 選ぶ欄（id は欄の鍵）。
    pub(super) fn choose(
        &self,
        id: &str,
        opts: &[(String, String)],
        cur: &str,
        (w, off): (f32, bool),
        window: &mut Window,
        cx: &mut Cx,
    ) -> Div {
        let Some(c) = &self.src.card else { return div() };
        let name = probe::id("srf", Some(id));
        let word = opts.iter().find(|o| o.0 == cur).map_or(String::new(), |o| o.1.clone());
        let open = c.pick.as_deref() == Some(id) && !off;
        let d = div().flex().items_center().gap(u(6.)).h(u(32.)).w(u(w)).px(u(8.)).rounded(u(7.)).border_1().text_size(u(13.5));
        if off {
            let d = d.border_color(hex(pal::LINE)).bg(hex(pal::PLAIN_SOFT)).text_color(hex(pal::RO_INK)).child(line(word).flex_1());
            return Row::new(div()).child(d, Some(name)).done();
        }
        let d =
            d.border_color(hex(if open { pal::EDIT_FOCUS } else { pal::EDIT_LINE })).bg(hex(pal::EDIT_FIELD)).child(line(word).flex_1());
        let d = d.child(div().text_size(u(10.)).text_color(hex(pal::MUTED)).child(if open { "▴" } else { "▾" }));
        let key = id.to_string();
        let d = d.id(name.clone()).cursor_pointer().on_click(cx.listener(move |me, _, _, cx| {
            if let Some(c) = &mut me.src.card {
                c.pick = (c.shut.take().as_ref() != Some(&key)).then(|| key.clone());
                c.pick_roll.set_offset(gpui::point(gpui::px(0.), gpui::px(0.)));
            }
            cx.notify();
        }));
        let d = Row::new(div()).child(d, Some(name.clone())).done();
        if !open {
            return d;
        }
        let mut l = Row::new(div().flex().flex_col().flex_none());
        for (v, t) in opts {
            let oid = SharedString::from(format!("opt:{name}|{v}"));
            let (key, v2) = (id.to_string(), v.clone());
            let o = select_opt(t.clone(), v == cur).id(oid.clone()).cursor_pointer().on_click(cx.listener(move |me, _, _, cx| {
                if let Some(c) = &mut me.src.card {
                    c.pick = None;
                }
                me.card_set(&key, v2.clone(), cx);
            }));
            l = l.child(o, Some(oid));
        }
        let long = long_list(div().id("srf-list").flex().flex_col().child(l.done()), &c.pick_roll, rows_high(window, 0., 0.).min(312.));
        let l = select_list().min_w(u(w.max(150.))).max_w(u(420.)).occlude().child(long).on_mouse_down_out(cx.listener(
            |me, _: &MouseDownEvent, _, cx| {
                if let Some(c) = &mut me.src.card {
                    c.shut = c.pick.take();
                }
                cx.notify();
            },
        ));
        div().relative().child(d).child(div().absolute().left_0().bottom_0().child(drop_list(32., l, 2)))
    }

    fn group_chips(&self, opts: &[(String, String)], window: &Window, cx: &mut Cx) -> Div {
        let Some(c) = &self.src.card else { return div() };
        let can = self.src_can();
        let now = c.f.val("group");
        // いま入っているグループ（置いた字が無くても、役割の既定のグループに入っている）
        let cur = match (now, c.f.changed_group()) {
            ("", false) => c.f.src["group"].as_str().unwrap_or(""),
            ("-", _) => "",
            (g, _) => g,
        };
        let chip = |on: bool| {
            let d = div().flex().flex_none().items_center().h(u(28.)).px(u(12.)).rounded(u(14.)).border_1().text_size(u(fs::SM));
            if on {
                d.bg(hex(pal::INPUT_SOFT)).border_color(hex(pal::H_INPUT)).text_color(hex(pal::HEAD_FROM)).font_weight(FontWeight::BOLD)
            } else {
                d.bg(hex(pal::SURFACE)).border_color(hex(0xc9d3dc)).text_color(hex(0x3d4b57))
            }
        };
        let mut r = Row::new(div().flex().flex_wrap().items_center().gap(u(6.)));
        for (i, (v, t)) in opts.iter().enumerate() {
            let on = !c.f.naming && if i == 0 { cur.is_empty() } else { cur == v };
            let id = probe::id("srGroupTo", Some(t));
            let b = chip(on).child(t.clone());
            if !can {
                r = r.child(b, Some(id));
                continue;
            }
            let v = v.clone();
            let b = b.id(id.clone()).cursor_pointer().on_click(cx.listener(move |me, _, _, cx| {
                if let Some(c) = &mut me.src.card {
                    c.f.naming = false;
                    c.ins.remove(NEW_GROUP);
                }
                me.card_set("group", v.clone(), cx);
            }));
            r = r.child(b, Some(id));
        }
        if !can {
            return r.done();
        }
        let b = chip(c.f.naming).when(!c.f.naming, |b| b.border_dashed()).child("＋ 新しいグループ…").id("srGroupNew").cursor_pointer();
        let b = b.on_click(cx.listener(|me, _, _, cx| {
            if let Some(c) = &mut me.src.card {
                (c.f.naming, c.jump) = (true, Some(NEW_GROUP.into()));
                c.ins.remove(NEW_GROUP);
                c.f.set("group", "");
            }
            cx.notify();
        }));
        r = r.child(b, Some("srGroupNew".into()));
        if let Some(st) = c.ins.get(NEW_GROUP) {
            let on = st.read(cx).focus_handle(cx).is_focused(window);
            r = r.child(edit_field(st, 28., 13., on, false).w(u(220.)), Some("srGroupName".into()));
        }
        r.done()
    }

    /// 保存の段（頁のいちばん下にいつも見える）。
    pub(super) fn card_foot(&self, cx: &mut Cx) -> Option<Div> {
        let c = self.src.card.as_ref()?;
        let can = self.src_can();
        let d = div().flex().flex_col().flex_none().gap(u(8.)).px(u(18.)).py(u(10.)).border_t_1().border_color(hex(pal::LINE));
        let d = d.bg(hex(pal::SURFACE_1)).rounded_br(u(CORNER)).children(c.said.as_ref().map(|s| div().flex().child(said_box(s))));
        let mut r = Row::new(div().flex().items_center().gap(u(8.)));
        if !c.f.view {
            let b = ghost_btn("確かめる").h(u(32.)).id("srCheck").cursor_pointer().on_click(cx.listener(|me, _, _, cx| me.card_check(cx)));
            r = r.child(tip(b, "保存する前に、その場所で本当に読めるかを確かめます"), Some("srCheck".into()));
        }
        let word = match (c.f.is_new(), c.f.view) {
            (false, _) => "保存",
            (_, true) => "作る",
            _ => "足す",
        };
        let b = match can && !self.saving {
            true => {
                let b = primary_btn(word).h(u(32.)).px(u(20.)).id("srSave").cursor_pointer();
                b.on_click(cx.listener(|me, _, _, cx| me.card_save(None, cx)))
            }
            false => primary_btn_off(word).h(u(32.)).px(u(20.)).id("srSave"),
        };
        r = r.child(b, Some("srSave".into()));
        if can && c.f.can_reset() {
            let b = ghost_btn("既定に戻す").h(u(32.)).id("srReset").cursor_pointer();
            let b = b.on_click(cx.listener(|me, _, _, cx| me.card_ask(true, cx)));
            r = r.child(tip(b, "配った設定（既定）に戻します"), Some("srReset".into()));
        }
        if can && !c.f.is_new() {
            let t = if c.f.view { "この結合した表を消す" } else { "このデータ元を消す" };
            r = if c.f.src["builtin"] == true {
                let why = format!("{}はアプリの決まったデータ元なので、消せません", c.f.title());
                let note = div().text_size(u(fs::SM)).text_color(hex(pal::MUTED)).child("決まったデータ元なので消せません");
                r.child(tip(ghost_off(t).h(u(32.)).id("srDel"), why), Some("srDel".into())).child(note, None)
            } else {
                let b =
                    ghost_btn(t).h(u(32.)).text_color(hex(pal::DANGER)).border_color(hex(pal::DANGER_LINE)).id("srDel").cursor_pointer();
                r.child(b.on_click(cx.listener(|me, _, _, cx| me.card_ask(false, cx))), Some("srDel".into()))
            };
        }
        let x = ghost_btn("閉じる").h(u(32.)).id("srClose").cursor_pointer().on_click(cx.listener(|me, _, _, cx| me.src_go(None, cx)));
        Some(d.child(r.child(div().flex_1(), None).child(x, Some("srClose".into())).done()))
    }

    pub(super) fn card_shown(&self, cx: &gpui::App) -> Value {
        let (Some(c), Some(d)) = (&self.src.card, &self.src.data) else { return Value::Null };
        let col = c.cols.get(&c.f.left_key()).and_then(|x| x.got.as_ref());
        let heads = c.f.heads(d, c.work.data.as_ref(), col.map(|c| c.auto.as_str()));
        let heads: Vec<_> = heads.iter().map(|h| json!([h.sec.title(), h.sum.iter().map(|b| &b.text).collect::<Vec<_>>()])).collect();
        let fields = c.f.fields(c.f.sec, d, &self.src.fresh, col);
        let fields: Vec<_> = fields
            .iter()
            .map(|f| {
                let opts = match &f.put {
                    P::Line => Value::Null,
                    P::Choose(o) | P::Groups(o) => o.iter().map(|o| &o.1).cloned().collect(),
                };
                json!({"id": f.id, "label": f.label, "value": c.f.val(&f.id), "hint": f.hint, "note": f.note, "opts": opts})
            })
            .collect();
        json!({"title": c.f.title(), "heads": heads, "open": c.f.sec.title(), "fields": fields, "note": c.f.note(c.f.sec), "dirty": c.f.dirty(),
            "said": c.said.as_ref().map(|s| &s.1), "join": (c.f.sec == Sec::Join).then(|| self.join_shown()),
            "work": (c.f.sec == Sec::Equip).then(|| self.work_shown()), "path": c.path.as_ref().map(|p| p.1.read(cx).shown())})
    }
}

/// 新しいグループの名前を打つ欄。
const NEW_GROUP: &str = "group.new";

fn body_group(got: &Value) -> String {
    got["row"]["グループ"].as_str().unwrap_or("").to_string()
}

fn sum_bit(b: &Bit, id: &str) -> Stateful<Div> {
    let d = div().id(SharedString::from(format!("srsum-{id}"))).flex_none();
    let d = match b.look {
        Look::Plain => d.child(line(b.text.clone())),
        Look::Bold => d.font_weight(FontWeight::BOLD).text_color(hex(pal::INK)).child(b.text.clone()),
        Look::Path => d.font_family(crate::theme::mono_font()).text_color(hex(pal::INK)).child(line(b.text.clone())),
        Look::Bad => d.text_color(hex(0x9b1c1c)).child(b.text.clone()),
        Look::Warn => d.child(warn_tag(b.text.clone())),
        Look::Miss => d.child(warn_tag(b.text.clone()).bg(hex(pal::DANGER_BG)).text_color(hex(0xa33a2c))),
    };
    if b.tip.is_empty() {
        d
    } else {
        tip(d, b.tip.clone())
    }
}

/// 「参照…」のボタン（open: 窓を開いている）。
pub(super) fn pick_btn(id: gpui::SharedString, purpose: &str, open: bool) -> Stateful<Div> {
    let word = crate::model::pathpick::file_word(purpose).unwrap_or("フォルダ");
    let b = ghost_btn(if purpose == "sqlite" { "📄 参照…" } else { "📁 参照…" }).h(u(32.)).text_color(hex(pal::H_INPUT));
    let b = b.when(open, |b| b.bg(hex(pal::INPUT_SOFT)).border_color(hex(pal::H_INPUT)));
    tip(b.id(id).cursor_pointer(), format!("{word}を選ぶ窓を開きます（中身を見ながら選べます）"))
}

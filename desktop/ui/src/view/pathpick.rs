//! 場所（フォルダ・ファイル）を選ぶ窓（欄の下に浮かぶ。今の画面の pathpick.js）。よく使う場所・中身の印・アドレス。
//! 中身は窓の答え（/api/fs/places・/api/fs/browse）で、この PC のエクスプローラーと同じ所が見える。決まりは `model::pathpick`。

use crate::api::{api, Hold};
use crate::model::pathpick as pp;
use crate::model::srcform::Pick;
use crate::probe::{self, Row};
use crate::theme::{fs, pal, u};
use crate::widgets::{drop_shadow, edit_field, ghost_btn, hex, icon, line, Icon};
use gpui::prelude::*;
use gpui::{
    div, px, App, ClickEvent, Context, Div, Entity, EventEmitter, FocusHandle, Focusable, FontWeight, KeyDownEvent, MouseDownEvent,
    ScrollHandle, Window,
};
use gpui_component::input::{InputEvent, InputState};
use gpui_component::scroll::Scrollbar;
use gpui_component::tooltip::Tooltip;
use serde_json::{json, Value};

const W: f32 = 820.;
const H: f32 = 470.;
const SIDE: f32 = 230.;
const ROW: f32 = 30.;

pub enum Ev {
    Picked(String),
    Closed,
}

impl EventEmitter<Ev> for PathPick {}

pub struct PathPick {
    what: Pick,
    /// 開く所（欄の値）・ファイル名の決まり
    value: String,
    pattern: String,
    places: Vec<Value>,
    /// いまのフォルダの答え（読む前は None）
    now: Option<Value>,
    wait: bool,
    sel: Option<usize>,
    seq: usize,
    addr: Option<Entity<InputState>>,
    /// 描くときに、アドレスの欄の字を選ぶ物にそろえる・一覧へ焦点を移す
    fit: bool,
    grab: bool,
    focus: FocusHandle,
    roll: ScrollHandle,
    hold: Option<Hold>,
}

impl Focusable for PathPick {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl PathPick {
    pub fn new(what: Pick, value: String, pattern: String, cx: &mut Context<Self>) -> Self {
        let hold = Some(api(cx).hold());
        let task = api(cx).get(cx, "/api/fs/places", String::new());
        cx.spawn(async move |this, cx| {
            let got = task.await.unwrap_or_default();
            let _ = this.update(cx, |me: &mut Self, cx| {
                me.places = got["items"].as_array().cloned().unwrap_or_default();
                match pp::start(&me.value, &me.places, me.what.purpose) {
                    Some(p) => me.go(p, cx),
                    None => me.show(json!({"entries": []}), cx),
                }
            });
        })
        .detach();
        PathPick {
            what,
            value,
            pattern,
            places: Vec::new(),
            now: None,
            wait: true,
            sel: None,
            seq: 0,
            addr: None,
            fit: true,
            grab: true,
            focus: cx.focus_handle(),
            roll: ScrollHandle::new(),
            hold,
        }
    }

    fn go(&mut self, path: String, cx: &mut Context<Self>) {
        self.seq += 1;
        let my = self.seq;
        self.wait = true;
        let body = json!({"path": path, "purpose": self.what.purpose, "pattern": self.pattern});
        let task = api(cx).send_keep(cx, "POST", "/api/fs/browse", String::new(), body);
        cx.spawn(async move |this, cx| {
            let got = task.await;
            let _ = this.update(cx, |me, cx| {
                if me.seq == my {
                    me.show(got.unwrap_or_else(|e| json!({"problem": format!("アプリに届きません: {e}"), "entries": []})), cx);
                }
            });
        })
        .detach();
        cx.notify();
    }

    fn show(&mut self, d: Value, cx: &mut Context<Self>) {
        self.sel = pp::preset(&d);
        (self.now, self.wait, self.fit, self.hold) = (Some(d), false, true, None);
        self.roll.set_offset(gpui::point(px(0.), px(0.)));
        cx.notify();
    }

    fn entries(&self) -> &[Value] {
        self.now.as_ref().and_then(|d| d["entries"].as_array()).map_or(&[], Vec::as_slice)
    }

    fn chosen(&self) -> Option<String> {
        pp::chosen(self.now.as_ref()?, self.sel, self.what.purpose)
    }

    /// 選ぶ物に「使える場所」の印が付いているか（前からマスタのある置き場など）。
    pub fn marked(&self) -> bool {
        self.now.as_ref().is_some_and(|d| pp::marked(d, self.sel))
    }

    fn choose(&mut self, cx: &mut Context<Self>) {
        if let Some(p) = self.chosen() {
            cx.emit(Ev::Picked(p));
        }
    }

    fn select(&mut self, i: usize, cx: &mut Context<Self>) {
        (self.sel, self.fit) = (Some(i), true);
        let (top, high) = (-self.roll.offset().y, self.roll.bounds().size.height);
        let at = u(i as f32 * ROW);
        if at < top {
            self.roll.set_offset(gpui::point(px(0.), -at));
        } else if at + u(ROW) > top + high {
            self.roll.set_offset(gpui::point(px(0.), high - at - u(ROW)));
        }
        cx.notify();
    }

    /// 行を開く（フォルダは中へ・ファイルは選ぶ）。
    fn enter(&mut self, i: usize, cx: &mut Context<Self>) {
        let Some(e) = self.entries().get(i) else { return };
        let (dir, path) = (e["dir"] == true, e["path"].as_str().unwrap_or("").to_string());
        self.sel = Some(i);
        if dir {
            self.go(path, cx);
        } else {
            self.choose(cx);
        }
    }

    fn parent(&self) -> Option<String> {
        self.now.as_ref()?["parent"].as_str().filter(|p| !p.is_empty()).map(str::to_string)
    }

    fn up(&mut self, cx: &mut Context<Self>) {
        if let Some(p) = self.parent() {
            self.go(p, cx);
        }
    }

    fn key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = e.keystroke.key.as_str();
        let n = self.entries().len();
        match k {
            "escape" => cx.emit(Ev::Closed),
            _ if !self.focus.is_focused(window) => return,
            "down" if n > 0 => self.select(self.sel.map_or(0, |i| (i + 1).min(n - 1)), cx),
            "up" if n > 0 => self.select(self.sel.map_or(0, |i| i.saturating_sub(1)), cx),
            "enter" => match self.sel.filter(|_| !e.keystroke.modifiers.control) {
                Some(i) => self.enter(i, cx),
                None => self.choose(cx),
            },
            "backspace" => self.up(cx),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    fn dress(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.addr.is_none() {
            let st = cx.new(|cx| InputState::new(window, cx).placeholder("アドレスを打つ・貼る（Enter でそこへ）"));
            cx.subscribe(&st, |me: &mut Self, st, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::PressEnter { .. }) {
                    let p = pp::tidy(&st.read(cx).value());
                    me.go(p, cx);
                }
            })
            .detach();
            self.addr = Some(st);
        }
        if std::mem::take(&mut self.grab) {
            self.focus.focus(window, cx);
        }
        if std::mem::take(&mut self.fit) {
            let here = self.now.as_ref().and_then(|d| d["path"].as_str()).unwrap_or("").to_string();
            let t = self.chosen().unwrap_or(here);
            if let Some(st) = &self.addr {
                st.update(cx, |st, cx| st.set_value(t, window, cx));
            }
        }
    }

    fn head(&self, cx: &mut Context<Self>) -> Div {
        let d =
            div().flex().flex_none().items_center().gap(u(10.)).h(u(46.)).pl(u(16.)).pr(u(10.)).border_b_1().border_color(hex(pal::LINE));
        let title = line(self.what.title).flex_none().text_size(u(15.)).font_weight(FontWeight::BOLD);
        let note = line(self.what.note).flex_1().min_w_0().text_size(u(fs::SM)).text_color(hex(pal::MUTED));
        let x = div().id("ppClose").flex().items_center().justify_center().size(u(28.)).rounded(u(7.)).text_size(u(18.)).child("×");
        let x = x.text_color(hex(pal::MUTED)).cursor_pointer().hover(|s| s.bg(hex(pal::SURFACE_4)));
        let x = x.on_click(cx.listener(|_, _, _, cx| cx.emit(Ev::Closed)));
        Row::new(d).child(title, None).child(note, None).child(x, Some("ppClose".into())).done()
    }

    fn crumbs(&self, cx: &mut Context<Self>) -> Div {
        let d = div().flex().flex_none().items_center().gap(u(8.)).min_h(u(42.)).px(u(12.)).py(u(6.)).bg(hex(pal::SURFACE_3));
        let on = self.parent().is_some();
        let b = div().id("ppUp").flex().flex_none().items_center().justify_center().w(u(30.)).h(u(28.)).rounded(u(7.)).border_1();
        let b = b.border_color(hex(pal::LINE)).bg(hex(pal::SURFACE)).font_weight(FontWeight::BOLD).child("↑");
        let b = b.text_color(hex(if on { pal::H_INPUT } else { pal::FAINT }));
        let b = if on { b.cursor_pointer().on_click(cx.listener(|me, _, _, cx| me.up(cx))) } else { b };
        let b = b.tooltip(|w, cx| Tooltip::new("上のフォルダへ（Backspace）").build(w, cx));
        let list = self.now.as_ref().and_then(|d| d["crumbs"].as_array()).cloned().unwrap_or_default();
        let r = Row::new(d.border_b_1().border_color(hex(pal::LINE))).child(b, Some("ppUp".into()));
        if list.is_empty() {
            let t = if self.wait { "" } else { "左の場所から選ぶか、下にアドレスを打ってください" };
            return r.child(div().text_size(u(fs::SM)).text_color(hex(pal::MUTED)).child(t), None).done();
        }
        let n = list.len();
        let mut c = Row::new(
            div().flex().flex_wrap().items_center().gap(u(3.)).min_w_0().font_family(crate::theme::mono_font()).text_size(u(fs::SM)),
        );
        for (i, x) in list.iter().enumerate() {
            let (name, path) = (x["name"].as_str().unwrap_or("").to_string(), x["path"].as_str().unwrap_or("").to_string());
            let here = i + 1 == n;
            let id = probe::id("ppTo", Some(&path));
            let b = div().id(id.clone()).px(u(8.)).py(u(3.)).max_w(u(260.)).rounded(u(6.)).border_1().bg(hex(pal::SURFACE));
            let b = b.border_color(hex(if here { pal::H_INPUT } else { pal::LINE })).text_color(hex(if here {
                pal::H_INPUT
            } else {
                pal::INK
            }));
            let b = b.when(here, |b| b.font_weight(FontWeight::BOLD)).cursor_pointer().hover(|s| s.border_color(hex(pal::H_INPUT)));
            let b = b.child(line(name)).on_click(cx.listener(move |me, _, _, cx| me.go(path.clone(), cx)));
            c = c.child(b, Some(id));
            if !here {
                c = c.child(div().text_color(hex(pal::FAINT)).child("›"), None);
            }
        }
        r.child(c.done(), None).done()
    }

    fn side(&self, cx: &mut Context<Self>) -> Div {
        let here = self.now.as_ref().and_then(|d| d["path"].as_str()).unwrap_or("");
        let d = div().flex().flex_col().flex_none().gap(u(2.)).w(u(SIDE)).p(u(8.)).overflow_hidden().border_r_1();
        let mut r = Row::new(d.border_color(hex(pal::LINE)).bg(hex(pal::SURFACE_1)));
        for (title, list) in pp::side(&self.places, here) {
            let h = div().px(u(8.)).pt(u(4.)).pb(u(2.)).text_size(u(fs::XS)).font_weight(FontWeight::BOLD).text_color(hex(pal::MUTED));
            r = r.child(h.child(title), None);
            for p in list {
                let id = probe::id("ppPlace", Some(&p.path));
                let b = div().id(id.clone()).flex().flex_col().px(u(8.)).py(u(5.)).rounded(u(7.)).cursor_pointer();
                let b = b.when(p.on, |b| b.bg(hex(pal::INPUT_SOFT))).when(p.off, |b| b.opacity(0.55));
                let b = b.hover(|s| s.bg(hex(if p.on { pal::INPUT_SOFT } else { pal::SURFACE_4 })));
                let mark = icon(Icon::Grp, 14., hex(pal::MUTED));
                let b = b.child(div().flex().items_center().gap(u(6.)).child(mark).child(line(p.label.clone()).text_size(u(fs::SM))));
                // 長い道は先頭を省く（どこかは末尾のフォルダ名で分かる）
                let small = line(p.path.clone())
                    .text_ellipsis_start()
                    .font_family(crate::theme::mono_font())
                    .text_size(u(fs::XS))
                    .text_color(hex(pal::MUTED));
                let (to, tip) = (p.path.clone(), format!("{}{}", p.path, if p.off { "（届きません）" } else { "" }));
                let b = b.child(small).on_click(cx.listener(move |me, _, _, cx| me.go(to.clone(), cx)));
                r = r.child(b.tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx)), Some(id));
            }
        }
        r.done()
    }

    fn list(&self, cx: &mut Context<Self>) -> Div {
        let d = div().flex().flex_col().flex_1().min_w_0().min_h_0().gap(u(4.)).p(u(8.));
        let bar = |bg: u32, ink: u32, t: String| {
            let d = div().flex_none().px(u(10.)).py(u(6.)).rounded(u(7.)).bg(hex(bg)).text_color(hex(ink)).text_size(u(fs::SM));
            d.font_weight(FontWeight::BOLD).child(t)
        };
        let now = self.now.as_ref();
        let d = match (self.wait, now.and_then(pp::state)) {
            (true, _) => d.child(bar(pal::INPUT_SOFT, pal::H_INPUT, "読んでいます…".into())),
            (_, Some((true, t))) => d.child(bar(pal::DANGER_BG, 0xa33a2c, t)),
            (_, Some((_, t))) => d.child(bar(pal::OK_BG, 0x17613d, t)),
            _ => d,
        };
        let mut r = Row::new(div().flex().flex_col().flex_none());
        for (i, e) in self.entries().iter().enumerate() {
            let t = |k: &str| e[k].as_str().unwrap_or("").to_string();
            let (dir, on) = (e["dir"] == true, self.sel == Some(i));
            let id = probe::id("ppRow", Some(&t("name")));
            let b = div().id(id.clone()).flex().flex_none().items_center().gap(u(8.)).h(u(ROW)).px(u(8.)).rounded(u(6.)).cursor_pointer();
            let b = b.when(on, |b| b.bg(hex(pal::INPUT_SOFT))).hover(|s| s.bg(hex(if on { pal::INPUT_SOFT } else { pal::SURFACE_4 })));
            let mark = div().flex_none().w(u(20.)).text_size(u(14.)).child(if dir { "📁" } else { "📄" });
            let b = b.child(mark).child(line(t("name")).flex_1().min_w_0().when(on, |d| d.font_weight(FontWeight::BOLD)));
            let m = &e["mark"];
            let b = b.children(m["text"].as_str().map(|w| {
                let (bg, ink) = match m["tone"].as_str() {
                    Some("ok") => (pal::OK_BG, 0x17613d),
                    Some("warn") => (pal::AMBER_SOFT, pal::AMBER_INK),
                    _ => (pal::PLAIN_SOFT, pal::PLAIN_INK),
                };
                let d = div().flex_none().px(u(8.)).rounded(u(999.)).bg(hex(bg)).text_color(hex(ink)).text_size(u(fs::XS));
                d.font_weight(FontWeight::BOLD).child(w.to_string())
            }));
            let at =
                div().flex_none().w(u(116.)).text_right().text_size(u(fs::XS)).text_color(hex(pal::MUTED)).child(pp::when(&t("mtime")));
            let b = b.child(at).on_click(cx.listener(move |me, e: &ClickEvent, w, cx| {
                me.focus.focus(w, cx);
                // フォルダは 2 回押すと中へ、ファイルは 2 回押すと選ぶ
                if e.click_count() > 1 {
                    me.enter(i, cx);
                } else {
                    me.select(i, cx);
                }
            }));
            r = r.child(b, Some(id));
        }
        let foot = now.filter(|_| !self.wait).and_then(|d| pp::foot(d, self.what.purpose));
        let foot = foot.map(|t| div().px(u(8.)).py(u(8.)).text_size(u(13.)).text_color(hex(pal::MUTED)).child(t));
        let body = div().id("ppRows").flex().flex_col().flex_1().min_h_0().pr(u(10.)).overflow_y_scroll().track_scroll(&self.roll);
        let bar = crate::view::calctable::skin(Scrollbar::vertical(&self.roll).id("pp-roll"), pal::SURFACE);
        let bar = div().absolute().top_0().bottom_0().right_0().w(u(10.)).child(bar);
        d.child(div().relative().flex().flex_col().flex_1().min_h_0().child(body.child(r.done()).children(foot)).child(bar))
    }

    fn foot(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let d = div().flex().flex_none().items_center().gap(u(8.)).h(u(52.)).px(u(12.)).border_t_1().border_color(hex(pal::LINE));
        let mut r = Row::new(d.bg(hex(pal::SURFACE_1)).rounded_b(u(12.)));
        if let Some(st) = &self.addr {
            let on = st.read(cx).focus_handle(cx).is_focused(window);
            r = r.child(
                edit_field(st, 32., 13., on, false).flex_1().min_w_0().font_family(crate::theme::mono_font()),
                Some("ppAddr".into()),
            );
        }
        let no = ghost_btn("やめる").h(u(32.)).id("ppNo").cursor_pointer().on_click(cx.listener(|_, _, _, cx| cx.emit(Ev::Closed)));
        let word = format!("この{}を選ぶ", pp::file_word(self.what.purpose).unwrap_or("フォルダ"));
        let on = self.chosen().is_some() && !self.wait;
        let go = div().id("ppGo").flex().flex_none().items_center().h(u(32.)).px(u(14.)).rounded(u(7.)).font_weight(FontWeight::BOLD);
        let go = go.text_size(u(13.)).child(word);
        let go = if on {
            let go = go.bg(hex(pal::H_INPUT)).text_color(hex(pal::ON_FILL)).cursor_pointer().hover(|s| s.bg(hex(0x345680)));
            go.on_click(cx.listener(|me, _, _, cx| me.choose(cx)))
        } else {
            go.bg(hex(pal::PLAIN_SOFT)).text_color(hex(pal::MUTED))
        };
        let why = if pp::file_word(self.what.purpose).is_some() {
            "選ぶファイルを押してください"
        } else {
            "左の場所から選んでください"
        };
        let go = if on { go } else { go.tooltip(move |w, cx| Tooltip::new(why).build(w, cx)) };
        r.child(no, Some("ppNo".into())).child(go, Some("ppGo".into())).done()
    }

    /// 突き合わせの値（窓の言葉・フォルダ・行）。
    pub fn shown(&self) -> Value {
        let Some(d) = &self.now else { return json!({"title": self.what.title}) };
        let rows: Vec<Value> = self.entries().iter().map(|e| json!([e["name"], e["dir"], e["mark"]["text"]])).collect();
        let crumbs: Vec<&Value> = d["crumbs"].as_array().map(|a| a.iter().map(|c| &c["name"]).collect()).unwrap_or_default();
        let here = d["path"].as_str().unwrap_or("");
        json!({"title": self.what.title, "note": self.what.note, "crumbs": crumbs, "rows": rows, "state": pp::state(d).map(|s| s.1),
            "foot": pp::foot(d, self.what.purpose), "side": pp::side(&self.places, here), "pick": self.chosen()})
    }
}

impl Render for PathPick {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.dress(window, cx);
        let z = crate::theme::zoom();
        let size = window.viewport_size();
        let (w, h) = (W.min(size.width.as_f32() / z - 24.), H.min(size.height.as_f32() / z - 24.));
        let d = div().id("pathpick").track_focus(&self.focus).on_key_down(cx.listener(Self::key)).occlude();
        let d = d.flex().flex_col().w(u(w)).h(u(h)).rounded(u(12.)).border_1().border_color(hex(pal::POP_LINE)).bg(hex(pal::SURFACE));
        let d =
            d.text_color(hex(pal::INK)).text_size(u(fs::MD)).shadow(vec![drop_shadow(0., 22., 50., crate::widgets::alpha(0x0c2230, 0.3))]);
        let d = d.on_mouse_down_out(cx.listener(|_, _: &MouseDownEvent, _, cx| cx.emit(Ev::Closed)));
        let body = div().flex().flex_1().min_h_0().child(self.side(cx)).child(self.list(cx));
        d.child(self.head(cx)).child(self.crumbs(cx)).child(body).child(self.foot(window, cx))
    }
}

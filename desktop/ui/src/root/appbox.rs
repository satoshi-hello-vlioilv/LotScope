//! 見出しの右の面と窓: 「アプリ」のメニュー・ショートカットの窓・更新履歴・自分の権限
//! （今の画面の app.js の openAppMenu・openShortcut・openChangelog・#meChip）。字と決まりは model::appbox。
//!
//! 開いている物は 1 つだけ。キー: Esc で閉じる・↑ ↓ か Tab で選ぶ・Enter か Space で押す。閉じたら、焦点は開く前の所へ戻る

use super::notice::{about_lines, tone_color};
use super::Frame;
use crate::api::api;
use crate::model::appbox::{self as ab, Act, Entry, Made};
use crate::model::menu::step;
use crate::model::notice as nt;
use crate::model::sources::text;
use crate::probe::{Probes, Row};
use crate::shot::{Ask, To};
use crate::theme::{fs, mono_font, pal, u, HEADER_H};
use crate::view::roll::{rolled, skin, ROLL};
use crate::widgets::{alpha, drop_shadow, ghost_btn, hex, primary_btn, primary_btn_off, rich, ringed};
use gpui::prelude::*;
use gpui::{
    div, px, App, Context, Div, FocusHandle, FontWeight, KeyDownEvent, ListAlignment, ListState, MouseDownEvent, ScrollHandle, Window,
};
use gpui_component::scroll::Scrollbar;
use gpui_component::tooltip::Tooltip;
use serde_json::{json, Value};

type Cx<'a> = Context<'a, Frame>;

pub(super) const APP_BTN: &str = "appBtn";
pub(super) const ME_CHIP: &str = "meChip";

/// ショートカットの窓の状態。
struct Short {
    /// 起動のときに尋ねた形
    asked: bool,
    busy: bool,
    made: Option<Made>,
    roll: ScrollHandle,
}

/// 更新履歴の窓の状態。
struct Log {
    version: String,
    all: std::rc::Rc<Vec<Entry>>,
    list: ListState,
}

enum Over {
    Menu,
    Me,
    Short(Short),
    Log(Log),
}

pub(super) struct AppBox {
    focus: FocusHandle,
    /// 開く前に焦点のあった所
    back: Option<FocusHandle>,
    over: Option<Over>,
    /// キーで選んでいる所（押せる物だけを数えた番号）
    hot: Option<usize>,
}

impl AppBox {
    pub(super) fn new(cx: &mut Cx) -> Self {
        Self { focus: cx.focus_handle(), back: None, over: None, hot: None }
    }

    /// 窓（後ろの画面に触らせない面）が開いているか。
    pub(super) fn open(&self) -> bool {
        self.over.is_some()
    }

    pub(super) fn modal(&self) -> bool {
        matches!(self.over, Some(Over::Short(_) | Over::Log(_)))
    }
}

/// 窓のボタン（名前・字・主のボタンか）。
type Btn = (&'static str, &'static str, bool);

impl Short {
    fn btns(&self, go: &'static str) -> Vec<Btn> {
        // 作れたら、ボタンは「閉じる」だけ（断る・後での 2 つは、もう用が無い）
        if self.made.as_ref().is_some_and(|m| !m.made.is_empty() || m.ok) {
            return vec![("scLater", "閉じる", true)];
        }
        let go = ("scGo", if self.busy { "作っています…" } else { go }, true);
        if self.asked {
            vec![("scNever", "今後たずねない", false), ("scLater", "今回は作らない", false), go]
        } else {
            vec![("scLater", "閉じる", false), go]
        }
    }
}

impl Frame {
    fn rows(&self) -> Vec<ab::Row> {
        ab::menu(self.input.install.as_ref(), &self.head().version)
    }

    fn open_over(&mut self, over: Over, hot: Option<usize>, window: &mut Window, cx: &mut Cx) {
        if self.appbox.over.is_none() {
            self.appbox.back = window.focused(cx);
        }
        (self.appbox.over, self.appbox.hot) = (Some(over), hot);
        window.focus(&self.appbox.focus, cx);
        cx.notify();
    }

    fn shut_over(&mut self, window: &mut Window, cx: &mut Cx) {
        self.appbox.over = None;
        if let Some(f) = self.appbox.back.take() {
            window.focus(&f, cx);
        }
        cx.notify();
    }

    /// 「アプリ」を押した（開いていれば閉じる）。
    pub(super) fn app_press(&mut self, window: &mut Window, cx: &mut Cx) {
        if matches!(self.appbox.over, Some(Over::Menu)) {
            return self.shut_over(window, cx);
        }
        self.open_over(Over::Menu, None, window, cx);
        // 開いている間に消された・作られた物を映す
        self.reread_install(cx);
    }

    /// 権限の札を押した。
    pub(super) fn me_press(&mut self, window: &mut Window, cx: &mut Cx) {
        if matches!(self.appbox.over, Some(Over::Me)) {
            self.shut_over(window, cx);
        } else if self.input.me.is_some() {
            self.open_over(Over::Me, None, window, cx);
        }
    }

    /// 窓に、この PC のアプリとショートカットの様子を尋ね直す（ショートカットはアプリの外で消されることがある）。
    fn reread_install(&mut self, cx: &mut Cx) {
        let task = api(cx).get(cx, "/__desktop/install", String::new());
        cx.spawn(async move |this, cx| {
            let Ok(got) = task.await else { return };
            let _ = this.update(cx, |me, cx| {
                me.input.install = Some(got);
                cx.notify();
            });
        })
        .detach();
    }

    fn app_act(&mut self, a: Act, window: &mut Window, cx: &mut Cx) {
        self.shut_over(window, cx);
        match a {
            Act::Shortcut => self.open_short(false, window, cx),
            Act::Changelog => self.open_log(window, cx),
            Act::Print => self.shoot(Ask { to: To::Print, panel: None, still: false }, window, cx),
            Act::Shot => self.shoot(Ask { to: To::File, panel: None, still: false }, window, cx),
            Act::Copy => self.shoot(Ask { to: To::Clip, panel: None, still: false }, window, cx),
        }
    }

    /// ショートカットの窓を開く（asked: 起動のときに尋ねる形）。
    pub(super) fn open_short(&mut self, asked: bool, window: &mut Window, cx: &mut Cx) {
        if self.input.install.is_none() {
            return;
        }
        let s = Short { asked, busy: false, made: None, roll: ScrollHandle::new() };
        let go = if asked { 2 } else { 1 };
        self.open_over(Over::Short(s), Some(go), window, cx);
    }

    pub(super) fn open_log(&mut self, window: &mut Window, cx: &mut Cx) {
        let task = api(cx).send_keep(cx, "GET", "/api/changelog", String::new(), Value::Null);
        cx.spawn_in(window, async move |this, cx| {
            let got = task.await.ok().as_ref().and_then(ab::entries);
            let _ = this.update_in(cx, |me, window, cx| {
                let Some((version, all)) = got else {
                    return crate::save::read(cx, false, "更新履歴を開けません", ab::NO_LOG.into(), None);
                };
                let list = ListState::new(all.len(), ListAlignment::Top, px(200.)).measure_all();
                me.open_over(Over::Log(Log { version, all: all.into(), list }), None, window, cx);
            });
        })
        .detach();
    }

    fn make_short(&mut self, cx: &mut Cx) {
        let why = self.input.install.as_ref().is_none_or(|i| !ab::short(i, false).why.is_empty());
        let Some(Over::Short(s)) = self.appbox.over.as_mut().filter(|_| !why) else { return };
        if std::mem::replace(&mut s.busy, true) {
            return;
        }
        s.made = None;
        let task = api(cx).send_keep(cx, "POST", "/__desktop/shortcut", String::new(), json!({}));
        cx.spawn(async move |this, cx| {
            let got = task.await;
            let _ = this.update(cx, |me, cx| {
                let why = got.as_ref().map_or_else(|e| e.clone(), |d| text(&d["error"]));
                let made = ab::made(got.as_ref().ok().filter(|_| why.is_empty()).ok_or(&why));
                if let Some(Over::Short(s)) = &mut me.appbox.over {
                    (s.busy, s.made) = (false, Some(made));
                    if why.is_empty() {
                        me.appbox.hot = Some(0);
                    }
                }
                me.reread_install(cx);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// 起動のときに、もう尋ねない（窓が覚える）。
    fn never_short(&mut self, window: &mut Window, cx: &mut Cx) {
        let task = api(cx).send(cx, "POST", "/__desktop/shortcut/decline", String::new(), json!({}));
        cx.spawn(async move |this, cx| {
            let got = task.await;
            let _ = this.update(cx, |me, cx| match got {
                Ok(_) => me.reread_install(cx),
                Err(why) => crate::save::read(cx, false, "「今後たずねない」を覚えられません", why, None),
            });
        })
        .detach();
        self.shut_over(window, cx);
    }

    /// 権限の札と「アプリ」のボタンの説明（面を開いている間は、面に重ねない）。
    pub(super) fn head_tips(&self, h: &crate::model::screen::Head) -> Option<[String; 2]> {
        self.appbox.over.is_none().then(|| [ab::me_tip(self.input.me.as_ref()), ab::tip(h.app_dot).into()])
    }

    /// 開いている物の、キーで押せる所（上から）。
    fn stops(&self) -> Vec<&'static str> {
        match &self.appbox.over {
            Some(Over::Menu) => self.rows().iter().filter(|r| !r.off).map(|r| r.act.id()).collect(),
            Some(Over::Short(s)) => s.btns("").iter().map(|b| b.0).collect(),
            Some(Over::Log(_)) => {
                let go = self.about().is_some_and(|a| a.go.is_some()).then_some("clApply");
                go.into_iter().chain(self.no_link().map(|_| "clShortcut")).chain(["clClose"]).collect()
            }
            _ => vec![],
        }
    }

    fn no_link(&self) -> Option<(String, String)> {
        ab::no_link(self.input.install.as_ref())
    }

    fn over_press(&mut self, id: &str, window: &mut Window, cx: &mut Cx) {
        match id {
            "scGo" => self.make_short(cx),
            "scNever" => self.never_short(window, cx),
            "scLater" | "scClose" | "clClose" => self.shut_over(window, cx),
            "clShortcut" => self.open_short(false, window, cx),
            "clApply" => self.leave_for(super::leave::To::Update, window, cx),
            _ => {
                if let Some(r) = self.rows().into_iter().find(|r| r.act.id() == id && !r.off) {
                    self.app_act(r.act, window, cx);
                }
            }
        }
    }

    fn over_key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Cx) {
        let (k, stops) = (e.keystroke.key.as_str(), self.stops());
        let k = match k {
            "tab" if e.keystroke.modifiers.shift => "up",
            "tab" => "down",
            k => k,
        };
        match (k, &self.appbox.over) {
            ("escape", _) => self.shut_over(window, cx),
            ("enter" | "space", _) => {
                if let Some(id) = self.appbox.hot.and_then(|i| stops.get(i).copied()) {
                    self.over_press(id, window, cx);
                }
            }
            ("up" | "down" | "pageup" | "pagedown" | "home" | "end", Some(Over::Log(l))) if e.keystroke.key != "tab" => {
                let page = l.list.viewport_bounds().size.height * 0.9;
                match k {
                    "home" => l.list.scroll_to(Default::default()),
                    "end" => l.list.scroll_to_end(),
                    _ => l.list.scroll_by(match k {
                        "up" => u(-40.),
                        "down" => u(40.),
                        "pageup" => -page,
                        _ => page,
                    }),
                }
                cx.notify();
            }
            _ => {
                if let Some(to) = step(stops.len(), self.appbox.hot, k) {
                    self.appbox.hot = Some(to);
                    cx.notify();
                }
            }
        }
        cx.stop_propagation();
    }

    /// 押せる物 1 つ（選んでいれば焦点の輪）。
    fn stop(&self, d: Div, id: &'static str, cx: &mut Cx) -> gpui::Stateful<Div> {
        let hot = self.appbox.hot.and_then(|i| self.stops().get(i).copied()) == Some(id);
        let d = if hot { ringed(d.border_1(), pal::H_INPUT) } else { d };
        d.id(id).cursor_pointer().on_click(cx.listener(move |me, _, w, cx| me.over_press(id, w, cx)))
    }

    /// 見出しの右の面か窓。
    pub(super) fn app_over(&mut self, window: &Window, cx: &mut Cx) -> Option<gpui::AnyElement> {
        let (size, z) = (window.viewport_size(), crate::theme::zoom());
        let (w, h) = (size.width.as_f32() / z, size.height.as_f32() / z);
        let d = match self.appbox.over.as_ref()? {
            Over::Menu => self.menu_face(cx),
            Over::Me => self.me_face(cx),
            Over::Short(s) => self.short_face(s, (w, h), cx),
            Over::Log(l) => self.log_face(l, (w, h), cx),
        };
        let d = d.track_focus(&self.appbox.focus).on_key_down(cx.listener(|me, e, w, cx| me.over_key(e, w, cx)));
        Some(gpui::deferred(d).with_priority(5).into_any_element())
    }

    /// 見出しのすぐ下に浮かべる面。外を押すと閉じる（開いたボタンの上の押下は、ボタンの側に任せる）。
    fn hung(right: f32, w: f32, from: &'static str, cx: &mut Cx) -> Div {
        let d = div().absolute().top(u(HEADER_H - 4.)).right(u(right)).w(u(w)).occlude().rounded(u(10.)).bg(hex(pal::SURFACE));
        let d = d.border_1().border_color(hex(pal::POP_LINE)).shadow(vec![drop_shadow(0., 18., 44., alpha(0x0c2230, 0.22))]);
        let d = d.text_size(u(fs::SM)).line_height(u(18.)).text_color(hex(pal::INK));
        d.on_mouse_down_out(cx.listener(move |me, e: &MouseDownEvent, w, cx| {
            let own = cx.try_global::<Probes>().and_then(|p| p.0.get(from)).is_some_and(|b| b.contains(&e.position));
            if !own {
                me.shut_over(w, cx);
            }
        }))
    }

    fn menu_face(&self, cx: &mut Cx) -> Div {
        let stops = self.stops();
        let hot = self.appbox.hot.and_then(|i| stops.get(i).copied());
        let mut d = Row::new(Self::hung(72., 330., APP_BTN, cx).p(u(6.)).flex().flex_col().gap(u(2.)));
        for r in self.rows() {
            if r.act == Act::Print {
                d = d.child(div().h(px(1.)).mx(u(6.)).my(u(4.)).bg(hex(pal::LINE)), None);
            }
            let id = r.act.id();
            let ink = if r.off {
                pal::DISABLED
            } else if r.warn {
                pal::WARN_INK
            } else {
                pal::MUTED
            };
            let b = div().flex().flex_col().gap(u(2.)).px(u(10.)).py(u(8.)).rounded(u(7.));
            let b = b.child(div().font_weight(FontWeight::EXTRA_BOLD).when(r.off, |d| d.text_color(hex(pal::DISABLED))).child(r.name));
            let b = b.child(div().text_size(u(fs::XS)).line_height(u(17.)).text_color(hex(ink)).child(r.sub));
            d = if r.off {
                d.child(b, None)
            } else {
                let b = b.when(hot == Some(id), |b| b.bg(hex(pal::SURFACE_4))).hover(|s| s.bg(hex(pal::SURFACE_4)));
                let go = cx.listener(move |me: &mut Self, _: &gpui::ClickEvent, w, cx| me.over_press(id, w, cx));
                d.child(b.id(id).cursor_pointer().on_click(go), Some(id.into()))
            };
        }
        d.done()
    }

    fn me_face(&self, cx: &mut Cx) -> Div {
        let d = Self::hung(120., 320., ME_CHIP, cx).px(u(14.)).py(u(12.)).flex().flex_col().gap(u(5.));
        let rows = ab::me(self.input.me.as_ref()).unwrap_or_default();
        let d = d.children(rows.into_iter().map(|(name, val, aside)| {
            let val = div().min_w_0().font_weight(FontWeight::BOLD).child(val);
            let val = div().flex().flex_wrap().flex_1().min_w_0().items_baseline().child(val);
            let val = val.when(!aside.is_empty(), |d| d.child(div().text_size(u(fs::XS)).text_color(hex(pal::MUTED)).child(aside)));
            div().flex().gap(u(10.)).child(div().flex_none().w(u(91.)).text_color(hex(pal::MUTED)).child(name)).child(val)
        }));
        d.child(div().mt(u(5.)).text_color(hex(pal::MUTED)).text_size(u(fs::XS)).line_height(u(18.)).child(ab::ME_NOTE))
    }

    /// 窓の台紙（暗い幕と白い面・題と ×）。幕を押すと閉じる。
    fn sheet(&self, title: &'static str, x: &'static str, w: f32, cx: &mut Cx) -> Div {
        let hot = self.appbox.hot.and_then(|i| self.stops().get(i).copied()) == Some(x);
        let close = div().flex().flex_none().items_center().justify_center().size(u(28.)).rounded(u(14.)).border_1();
        let close = close.border_color(hex(0xc9d3dd)).bg(hex(pal::SURFACE)).text_size(u(15.)).text_color(hex(0x4b5f72)).child("×");
        let close = if hot { ringed(close, pal::H_INPUT) } else { close };
        let close = close.hover(|s| s.border_color(hex(pal::H_INPUT)).text_color(hex(pal::H_INPUT)).bg(hex(0xf2f6fa)));
        let close = close.id(x).cursor_pointer().on_click(cx.listener(move |me, _, w, cx| me.over_press(x, w, cx)));
        let close = close.tooltip(|w, cx| Tooltip::new("閉じる（Esc）").build(w, cx));
        let head = div().flex().flex_none().items_center().px(u(18.)).py(u(14.)).border_b_1().border_color(hex(pal::LINE));
        let name = div().flex_1().min_w_0().text_size(u(16.)).line_height(u(22.)).font_weight(FontWeight::BOLD).child(title);
        let head = Row::new(head).child(name, None).child(close, Some(x.into())).done();
        let d = div().relative().flex().flex_col().w(u(w)).rounded(u(12.)).bg(hex(pal::SURFACE)).text_color(hex(pal::INK));
        let d = d.shadow(vec![drop_shadow(0., 18., 50., alpha(0x0a1e32, 0.28))]).text_size(u(fs::SM)).line_height(u(22.));
        d.on_mouse_down_out(cx.listener(|me, _, w, cx| me.shut_over(w, cx))).child(head)
    }

    fn veil(card: Div) -> Div {
        div().absolute().inset_0().occlude().flex().items_center().justify_center().bg(alpha(0x0f1e2d, 0.6)).child(card)
    }

    fn short_face(&self, s: &Short, (w, h): (f32, f32), cx: &mut Cx) -> Div {
        let Some(i) = &self.input.install else { return div() };
        let t = ab::short(i, s.asked);
        let places = t.places.iter().map(|p| {
            let (words, (bg, ink)) = (if p.ok { "✓ あります" } else { "✕ ありません" }, tone(p.ok));
            let now = div().text_color(hex(ink)).font_weight(FontWeight::EXTRA_BOLD).child(words);
            let d = div().flex().flex_none().gap(u(8.)).px(u(12.)).py(u(4.)).rounded(u(8.)).bg(hex(bg));
            d.child(p.name.clone()).child(now)
        });
        let none = t.places.is_empty();
        let places = div().flex().flex_wrap().gap(u(8.)).my(u(10.)).children(places);
        let notes = t.notes.iter().map(|n| {
            let dot = div().flex_none().w(u(20.)).pl(u(6.)).child("•");
            div().flex().child(dot).child(div().flex_1().min_w_0().child(rich(n)))
        });
        let at = div().mt(u(6.)).px(u(10.)).py(u(8.)).rounded(u(8.)).bg(hex(pal::INPUT_SOFT)).text_color(hex(pal::MUTED));
        let at = at
            .text_size(u(fs::XS))
            .line_height(u(20.))
            .child("ショートカットが開く物（作業フォルダも同じ）")
            .child(code(&t.dir).ml(u(12.)));
        let at = at.child(div().mt(u(4.)).child(if none { "作る場所が分かりません" } else { "作る場所" }));
        let at = at.children(t.places.iter().map(|p| code(&p.path).ml(u(12.))));
        let body = div().pr(u(6.)).child(div().child(t.lead.clone())).child(places).children(s.made.as_ref().map(|m| told(m, &t.places)));
        let body = body.child(div().flex().flex_col().my(u(8.)).children(notes)).child(at);
        let mut acts = Row::new(div().flex().flex_none().items_center().gap(u(8.)).px(u(18.)).pt(u(12.)).pb(u(16.)));
        for (n, (id, name, main)) in s.btns(t.go).into_iter().enumerate() {
            // 断るボタンだけ左に離す
            if n == usize::from(s.made.is_none() && s.asked) {
                acts = acts.child(div().flex_1(), None);
            }
            let off = id == "scGo" && (s.busy || !t.why.is_empty());
            let b = match (main, id) {
                _ if off => primary_btn_off(name),
                (true, _) => primary_btn(name),
                (_, "scNever") => ghost_btn(name).border_color(gpui::transparent_black()).text_color(hex(pal::MUTED)),
                _ => ghost_btn(name),
            };
            let why = t.why;
            let b = if off { b.id(id) } else { self.stop(b, id, cx) };
            acts = acts.child(b.when(off && !why.is_empty(), |b| b.tooltip(move |w, cx| Tooltip::new(why).build(w, cx))), Some(id.into()));
        }
        let card = self.sheet(t.title, "scClose", 640f32.min(w * 0.94), cx).max_h(u(h * 0.88));
        Self::veil(
            card.child(rolled("scRoll", &s.roll, div().pl(u(18.)).pt(u(14.)).pb(u(4.)).child(body), pal::SURFACE).flex_shrink(1.))
                .child(acts.done()),
        )
    }

    fn log_face(&self, l: &Log, (w, h): (f32, f32), cx: &mut Cx) -> Div {
        let card = self.sheet("更新履歴", "clClose", 640f32.min(w * 0.94), cx).h(u(h * 0.88));
        let sub = div().flex().flex_none().gap(u(6.)).px(u(18.)).pt(u(10.)).text_color(hex(pal::MUTED)).child("いまの版:");
        let card = card.child(sub.child(div().font_weight(FontWeight::BOLD).text_color(hex(pal::INK)).child(l.version.clone())));
        // 上の箱: 版のこと → この PC へ写した版の知らせ → ショートカットが無いこと
        let boxed = |(bg, line): (gpui::Hsla, gpui::Hsla)| {
            let d = div().flex().flex_none().items_center().gap(u(12.)).mx(u(18.)).mt(u(10.)).px(u(12.)).py(u(10.)).rounded(u(8.));
            d.border_1().border_color(line).bg(bg)
        };
        let card = card.children(self.about().map(|a| {
            let d = Row::new(boxed(tone_color(a.tone))).child(about_lines(&a), None);
            match &a.go {
                Some(go) => d.child(self.stop(self.go_btn(go), "clApply", cx), Some("clApply".into())).done(),
                None => d.done(),
            }
        }));
        let notes = nt::notes(&self.notice.known);
        let card = card.when(!notes.is_empty(), |c| {
            let d = boxed(tone_color(nt::Tone::Info));
            c.child(d.child(div().flex_1().min_w_0().children(notes.into_iter().map(|n| div().child(n)))))
        });
        let card = card.children(self.no_link().map(|(words, dir)| {
            let b = self.stop(ghost_btn("ショートカットを作る"), "clShortcut", cx);
            let dir = div().font_family(mono_font()).text_size(u(fs::XS)).child(dir);
            let d = boxed(tone_color(nt::Tone::Info));
            Row::new(d).child(div().flex_1().min_w_0().child(words).child(dir), None).child(b, Some("clShortcut".into())).done()
        }));
        let all = l.all.clone();
        let list = gpui::list(l.list.clone(), move |i, _, _| entry(&all[i], i + 1 == all.len()).into_any_element()).size_full();
        let bar = skin(Scrollbar::vertical(&l.list).id("clRoll-bar"), pal::SURFACE);
        let bar = div().absolute().top_0().bottom_0().right_0().w(u(ROLL)).child(bar);
        let body = div().relative().flex_1().min_h_0().mt(u(8.)).mb(u(10.)).pl(u(18.)).pr(u(4.)).child(list).child(bar);
        Self::veil(card.child(body))
    }

    /// 見出しの右の見せる値（突き合わせの道具）。
    pub fn appbox_shown(&self, _: &App) -> Value {
        let place = |p: &ab::Place| json!([p.name, p.ok, p.path]);
        let over = match &self.appbox.over {
            None => Value::Null,
            Some(Over::Menu) => json!({"menu": self.rows().iter().map(|r| json!([r.name, r.sub, r.off, r.warn])).collect::<Vec<_>>()}),
            Some(Over::Me) => json!({"me": ab::me(self.input.me.as_ref()).unwrap_or_default(), "note": ab::ME_NOTE}),
            Some(Over::Short(s)) => {
                let t = ab::short(self.input.install.as_ref().unwrap_or(&Value::Null), s.asked);
                json!({"title": t.title, "lead": t.lead, "notes": t.notes.map(|n| n.replace('\u{1}', "")), "dir": t.dir, "why": t.why,
                    "places": t.places.iter().map(place).collect::<Vec<_>>(),
                    "btns": s.btns(t.go).iter().map(|b| b.1).collect::<Vec<_>>(),
                    "msg": s.made.as_ref().map(|m| json!([m.ok, m.words, m.made, m.bad]))})
            }
            Some(Over::Log(l)) => json!({"version": l.version, "box": self.no_link().map(|(a, b)| [a, b]), "about": self.about_shown(),
                "entries": l.all.iter().map(|e| json!([e.version, e.date, e.now, e.notes])).collect::<Vec<_>>()}),
        };
        let h = self.head();
        json!({"over": over, "tips": [ab::me_tip(self.input.me.as_ref()), ab::tip(h.app_dot)], "role": h.role_name, "dot": h.app_dot, "notice": self.notice_shown(), "leave": self.leave_shown()})
    }
}

/// 良い・悪いの地と字の色。
fn tone(ok: bool) -> (u32, u32) {
    if ok {
        (pal::OK_BG, pal::OK)
    } else {
        (pal::DANGER_BG, 0x8f2a1d)
    }
}

/// 場所の道（等幅）。折れるときは「\\」の後で折る。
fn code(path: &str) -> Div {
    let parts = path.split_inclusive('\\').map(|p| div().flex_none().child(p.to_string()));
    div().flex().flex_wrap().min_w_0().font_family(mono_font()).text_size(u(fs::XS)).children(parts)
}

/// 作った後の知らせ: 作れた物と作れなかった物を分け、1 つずつ印を付ける。
fn told(m: &ab::Made, places: &[ab::Place]) -> Div {
    let band = |ok: bool, head: String| {
        let (bg, ink) = tone(ok);
        div().mt(u(6.)).px(u(12.)).py(u(8.)).rounded(u(8.)).bg(hex(bg)).text_color(hex(ink)).child(head)
    };
    let item = |mark: &'static str, d: Div| div().flex().child(div().flex_none().w(u(20.)).child(mark)).child(d.flex_1().min_w_0());
    let made = (m.ok || !m.made.is_empty())
        .then(|| band(true, m.words.clone()).children(m.made.iter().map(|p| item("✓", div().child(ab::made_at(p, places))))));
    let head = if m.bad.is_empty() { m.words.clone() } else { ab::NOT_MADE.into() };
    let bad = (!m.ok).then(|| band(false, head).children(m.bad.iter().map(|b| item("✕", div().child(b.clone())))));
    div().mb(u(10.)).children(made).children(bad)
}

/// 更新履歴の 1 版。
fn entry(e: &Entry, last: bool) -> Div {
    let name = div()
        .flex()
        .items_center()
        .gap(u(8.))
        .mb(u(6.))
        .child(div().text_size(u(fs::MD)).font_weight(FontWeight::BOLD).child(e.version.clone()));
    let name = name.child(div().text_size(u(fs::SM)).text_color(hex(pal::MUTED)).child(e.date.clone()));
    let now = div().px(u(7.)).rounded(u(9.)).bg(hex(pal::INPUT_SOFT)).text_color(hex(pal::H_INPUT)).text_size(u(11.)).line_height(u(18.));
    let name = name.when(e.now, |d| d.child(now.font_weight(FontWeight::BOLD).child("いまの版")));
    let notes = e.notes.iter().map(|n| {
        let dot = div().flex_none().w(u(18.)).pl(u(4.)).child("•");
        div().flex().child(dot).child(div().flex_1().min_w_0().child(n.clone()))
    });
    let d = div().py(u(10.)).child(name).children(notes);
    div().pr(u(14.)).child(d.when(!last, |d| d.border_b_1().border_color(hex(pal::LINE_SOFT))))
}

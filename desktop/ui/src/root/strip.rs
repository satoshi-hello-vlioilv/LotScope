//! 見出しのタブ（今の画面の app.js の applyTabs・renameTab・tabMenu・moveTab）。名前と並びは、この PC に覚える。
//!
//! - つかんで並べ替え・2 回押しか F2 で名前を直す・右クリックのメニュー・帯に入りきらないタブは「ほか N ▾」
//! - 選んだタブに焦点があるとき: ← → で隣の画面・Ctrl+Shift+← → で並べ替え。Alt+数字は、どこからでもその画面へ
//! - 決まりは model::tabs、札の形と詰め方は view::header

use super::Frame;
use crate::model::menu::Menu;
use crate::model::screen::Head;
use crate::model::tabs::{self, Act, Prefs, Tab};
use crate::probe::{self, Probes, Row};
use crate::stops::hold;
use crate::theme::{fs, pal, u};
use crate::view::dnd;
use crate::view::header::{self, Room};
use crate::view::lift::{self, Lift};
use crate::view::menu::{self, Pressed};
use crate::widgets::{edit_field, text_w};
use gpui::prelude::*;
use gpui::{div, AnyElement, App, Context, Div, Entity, FocusHandle, KeyDownEvent, MouseButton, MouseDownEvent, Subscription, Window};
use gpui_component::input::{InputEvent, InputState};
use gpui_component::tooltip::Tooltip;
use serde_json::{json, Value};

type Cx<'a> = Context<'a, Frame>;

const MORE: &str = "tab-more";
const HOW: &str = "つかんで並べ替え・右クリックで名前を変えられます（この PC に覚えます）";

/// 名前を直している欄。
struct Edit {
    screen: String,
    st: Entity<InputState>,
    w: f32,
    _sub: Subscription,
}

/// 見出しのタブの状態。
pub(super) struct Strip {
    /// 選んだタブの焦点
    focus: FocusHandle,
    /// 「ほか N ▾」の焦点
    more: FocusHandle,
    lift: Option<Lift>,
    /// 引いた後の、放した所の札の押下は、選んだことにしない
    dragged: bool,
    /// 開いているメニュー（タブの画面の鍵。空なら「ほか N ▾」）と置き場
    menu: Option<(String, (f32, f32))>,
    hot: Option<usize>,
    edit: Option<Edit>,
    /// 帯に入りきらないタブ（画面の鍵）
    away: Vec<String>,
}

impl Strip {
    pub(super) fn new(cx: &mut Cx) -> Self {
        Self {
            focus: cx.focus_handle().tab_index(0).tab_stop(true),
            more: cx.focus_handle().tab_index(0).tab_stop(true),
            lift: None,
            dragged: false,
            menu: None,
            hot: None,
            edit: None,
            away: Vec::new(),
        }
    }
}

impl Strip {
    /// メニューを開いているか。
    pub(super) fn open(&self) -> bool {
        self.menu.is_some()
    }
}

/// 描いたタブの置き場。
fn spot(name: &str, cx: &App) -> Option<gpui::Bounds<gpui::Pixels>> {
    cx.try_global::<Probes>()?.0.get(name).copied()
}

fn tab_id(screen: &str) -> gpui::SharedString {
    probe::id("tab", Some(screen))
}

impl Frame {
    fn prefs(&self) -> Prefs {
        self.input.ui_state.as_ref().map(|ui| Prefs::read(&tabs::memo(ui, tabs::KEY))).unwrap_or_default()
    }

    /// 名前と並びを替えて覚える。
    fn alter(&mut self, by: impl FnOnce(&mut Prefs, &[Tab]), cx: &mut Cx) {
        let (mut p, tabs) = (self.prefs(), self.head().tabs);
        by(&mut p, &tabs);
        self.keep([(tabs::KEY, p.value())], cx);
        cx.notify();
    }

    /// 並びの 1 つ隣へ。
    fn shift(&mut self, screen: &str, right: bool, cx: &mut Cx) {
        self.alter(
            |p, tabs| {
                if let Some(i) = tabs.iter().position(|t| t.screen == screen) {
                    p.put(tabs, i, if right { i + 1 } else { i.wrapping_sub(1) });
                }
            },
            cx,
        );
    }

    /// タブを押した・← → で移った。打つ欄のある画面（一覧・計算）ではその欄へ、ほかではタブへ焦点を置く。
    fn go_tab(&mut self, screen: &str, window: &mut Window, cx: &mut Cx) {
        if self.selected != screen {
            self.show(screen, window, cx);
            if matches!(self.selected.as_str(), "dash" | "mst") {
                window.focus(&self.strip.focus, cx);
            }
        }
    }

    /// つかんでいる札（見出しのタブ・実績の設備）を、並べ替えずに戻す。つかんでいれば true。
    pub(super) fn let_go(&mut self, cx: &mut Cx) -> bool {
        let tab = self.strip.lift.take().is_some();
        let on = tab || self.list().cloned().is_some_and(|l| l.update(cx, |l, cx| l.equip_let_go(cx)));
        if on {
            cx.notify();
        }
        on
    }

    /// Alt+数字。開く画面があれば true。
    pub(super) fn tab_digit(&mut self, digit: &str, window: &mut Window, cx: &mut Cx) -> bool {
        let to = self.head().tabs.into_iter().find(|t| t.alt == digit).map(|t| t.screen);
        // 窓の全体に重ねる面（マスタ管理）を開いている間は、後ろの画面を替えない
        let Some(to) = to.filter(|_| !self.master.read(cx).on && !self.appbox.modal()) else { return false };
        self.go_tab(&to, window, cx);
        true
    }

    fn tab_act(&mut self, a: Act, window: &mut Window, cx: &mut Cx) {
        self.strip.menu = None;
        match a {
            Act::Rename(s) => self.rename(&s, window, cx),
            Act::Back(s) => self.named(&s, "", cx),
            Act::Left(s) => self.shift(&s, false, cx),
            Act::Right(s) => self.shift(&s, true, cx),
            Act::Reset => self.alter(|p, _| *p = Prefs::default(), cx),
            Act::Go(s) => self.go_tab(&s, window, cx),
        }
        cx.notify();
    }

    fn named(&mut self, screen: &str, name: &str, cx: &mut Cx) {
        self.alter(
            |p, tabs| {
                if let Some(t) = tabs.iter().find(|t| t.screen == screen) {
                    p.name(t, name);
                }
            },
            cx,
        );
    }

    /// 名前をその場で直す（Enter か欄を出ると決める・Esc でやめる・空にすると元の名前）。
    fn rename(&mut self, screen: &str, window: &mut Window, cx: &mut Cx) {
        let Some(t) = self.head().tabs.into_iter().find(|t| t.screen == screen) else { return };
        let w = (text_w(window, &t.name, fs::MD, true) + 28.).max(96.);
        let st = cx.new(|cx| {
            let st = InputState::new(window, cx).default_value(t.name.clone());
            st.validate(|s, _| s.chars().count() <= tabs::NAME_MAX)
        });
        let sub = cx.subscribe_in(&st, window, |me: &mut Frame, _, ev: &InputEvent, window, cx| match ev {
            InputEvent::PressEnter { .. } => me.rename_end(true, window, cx),
            InputEvent::Blur => me.rename_end(false, window, cx),
            _ => {}
        });
        st.update(cx, |s, cx| {
            s.focus(window, cx);
            s.select_all(window, cx);
        });
        self.strip.edit = Some(Edit { screen: screen.into(), st, w, _sub: sub });
        cx.notify();
    }

    /// 直した名前を決める。back: 焦点をタブへ戻す（欄の外を押したときは、押した所に任せる）。
    fn rename_end(&mut self, back: bool, window: &mut Window, cx: &mut Cx) {
        let Some(e) = self.strip.edit.take() else { return };
        let name = e.st.read(cx).value();
        self.named(&e.screen, &name, cx);
        if back {
            window.focus(&self.strip.focus, cx);
        }
    }

    fn tab_menu(&self) -> Option<Menu<Act>> {
        let (screen, at) = self.strip.menu.as_ref()?;
        let tabs = self.head().tabs;
        if screen.is_empty() {
            Some(tabs::rest(&tabs, &self.strip.away, *at))
        } else {
            tabs::menu(&tabs, screen, &self.prefs(), *at)
        }
    }

    /// メニューを、その札の真下に開く（押した位置に出すと、札の名前を覆う）。x: 押した横の位置（キーで開いたら無し）。
    fn open_tab_menu(&mut self, screen: &str, x: Option<f32>, window: &mut Window, cx: &mut Cx) {
        let name = if screen.is_empty() { MORE.into() } else { tab_id(screen) };
        let Some(b) = spot(&name, cx) else { return };
        let left = b.left().as_f32();
        self.strip.menu = Some((screen.into(), (x.map_or(left, |x| left.max(x - 40.)), b.bottom().as_f32() + 2.)));
        self.strip.hot = x.is_none().then_some(0);
        window.focus(if screen.is_empty() { &self.strip.more } else { &self.strip.focus }, cx);
        cx.notify();
    }

    fn tab_key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Cx) {
        let (k, m) = (e.keystroke.key.as_str(), e.keystroke.modifiers);
        if let Some(open) = self.tab_menu() {
            cx.stop_propagation();
            match menu::key(&open, self.strip.hot, k) {
                Pressed::Shut => self.strip.menu = None,
                Pressed::Move(i) => self.strip.hot = Some(i),
                Pressed::Do(a) => self.tab_act(a, window, cx),
                Pressed::None => return,
            }
            return cx.notify();
        }
        if self.strip.edit.is_some() {
            if k == "escape" {
                self.strip.edit = None;
                window.focus(&self.strip.focus, cx);
                cx.stop_propagation();
                cx.notify();
            }
            return;
        }
        // タブのキーは、選んだタブに居るときだけ（「ほか N ▾」では、Enter で開くだけ）
        if !self.strip.focus.is_focused(window) {
            return;
        }
        let at = self.selected.clone();
        match k {
            "f2" => self.rename(&at, window, cx),
            "menu" | "contextmenu" => self.open_tab_menu(&at, None, window, cx),
            "f10" if m.shift => self.open_tab_menu(&at, None, window, cx),
            "left" | "right" if m.control && m.shift => self.shift(&at, k == "right", cx),
            "left" | "right" if !m.modified() => {
                let tabs = self.head().tabs;
                if let Some(to) = tabs::beside(&tabs, &at, k == "right") {
                    self.go_tab(to, window, cx);
                    // 打つ欄のある画面でも、続けて ← → で送れるようにタブに残る
                    window.focus(&self.strip.focus, cx);
                }
            }
            _ => return,
        }
        cx.stop_propagation();
    }

    fn tab_drag(&mut self, x: f32, cx: &mut Cx) {
        let Some(mut l) = self.strip.lift.take() else { return };
        let tabs = self.head().tabs;
        let seen = tabs.iter().enumerate().filter(|(_, t)| !self.strip.away.contains(&t.screen));
        let mids: Vec<_> = seen.filter_map(|(i, t)| Some((i, spot(&tab_id(&t.screen), cx)?.center().x.as_f32()))).collect();
        if l.drag(x, &mids, tabs.iter().position(|t| t.screen == l.key)) {
            cx.notify();
        }
        self.strip.lift = Some(l);
    }

    fn tab_drop(&mut self, cx: &mut Cx) {
        let Some(l) = self.strip.lift.take() else { return };
        self.strip.dragged = l.on();
        cx.notify();
        if l.to().is_some() {
            self.alter(
                |p, tabs| {
                    if let Some(i) = tabs.iter().position(|t| t.screen == l.key) {
                        p.put(tabs, i, l.land(i).unwrap_or(i));
                    }
                },
                cx,
            );
        }
    }

    /// タブの並び（帯に入る分）。joined: 2 段目のある画面を選んでいる。
    pub(super) fn strip(&mut self, h: &Head, joined: bool, win_w: f32, window: &Window, cx: &mut Cx) -> Div {
        let edit = self.strip.edit.as_ref();
        let room = header::room(h, &self.selected, win_w, window, edit.map(|e| (e.screen.as_str(), e.w)));
        self.strip.away = room.away.iter().map(|i| h.tabs[*i].screen.clone()).collect();
        let Room { m, away, .. } = &room;
        let quiet = self.strip.lift.is_some() || self.strip.menu.is_some();
        let last = (0..h.tabs.len()).rev().find(|i| !away.contains(i));
        let mut nav = Row::new(header::nav(*m));
        for (i, t) in h.tabs.iter().enumerate().filter(|(i, _)| !away.contains(i)) {
            let on = t.screen == self.selected;
            let field = self.strip.edit.as_ref().filter(|e| e.screen == t.screen);
            let input = field.map(|e| {
                let out = cx.listener(|me, _: &MouseDownEvent, w, cx| me.rename_end(false, w, cx));
                let st = edit_field(&e.st, 26., fs::MD, true, false).w(u(e.w)).on_mouse_down_out(out);
                Row::new(div()).child(st, Some("tab-edit".into())).done().into_any_element()
            });
            let d = header::tab(h, t, (on, joined), &room, input).id(tab_id(&t.screen));
            let d = d.when(on, |d| hold(d, &self.strip.focus, pal::ACCENT));
            let d = d.when(self.strip.lift.as_ref().is_some_and(|l| l.lifts(&t.screen)), |d| d.opacity(0.55));
            let d = if field.is_some() { d } else { self.tab_hands(d, h, t, quiet, cx) };
            let at = Row::new(div().relative().flex_none()).child(d, Some(tab_id(&t.screen))).done();
            nav = nav.child(at.children(lift::edge(self.strip.lift.as_ref(), i, last == Some(i))), None);
        }
        if !away.is_empty() {
            let t = header::more(away.len());
            let names = away.iter().map(|i| h.tabs[*i].name.as_str()).collect::<Vec<_>>().join("・");
            let b = hold(header::tab(h, &t, (false, false), &room, None).id(MORE), &self.strip.more, pal::ACCENT).cursor_pointer();
            let b = b.when(!quiet, |d| d.tooltip(move |w, cx| Tooltip::new(format!("入りきらないタブ: {names}")).build(w, cx)));
            let b = b.on_click(cx.listener(|me, e: &gpui::ClickEvent, w, cx| match me.strip.menu.take() {
                Some((s, _)) if s.is_empty() => cx.notify(),
                _ => {
                    me.open_tab_menu("", (!e.is_keyboard()).then_some(0.), w, cx);
                }
            }));
            nav = nav.child(b, Some(MORE.into()));
        }
        nav.done().on_key_down(cx.listener(|me, e, w, cx| me.tab_key(e, w, cx)))
    }

    /// タブの手（押す・2 回押し・つかむ・右クリック・説明）。
    fn tab_hands(&self, d: gpui::Stateful<Div>, h: &Head, t: &Tab, quiet: bool, cx: &mut Cx) -> gpui::Stateful<Div> {
        let (go, grab, menu) = (t.screen.clone(), t.screen.clone(), t.screen.clone());
        let d = d.when(self.can(&t.screen), |d| d.cursor_pointer()).on_click(cx.listener(move |me, e: &gpui::ClickEvent, w, cx| {
            if std::mem::take(&mut me.strip.dragged) {
                return;
            }
            if e.click_count() == 2 {
                me.rename(&go, w, cx);
            } else {
                me.go_tab(&go, w, cx);
            }
        }));
        let d = d.on_mouse_down(
            MouseButton::Left,
            cx.listener(move |me, e: &MouseDownEvent, _, _| {
                (me.strip.dragged, me.strip.lift) = (false, Some(Lift::new(&grab, e.position.x.as_f32())));
            }),
        );
        let d = d.on_mouse_down(
            MouseButton::Right,
            cx.listener(move |me, e: &MouseDownEvent, w, cx| {
                // 焦点を画面の根に取られると、メニューのキーが効かない
                w.prevent_default();
                me.open_tab_menu(&menu, Some(e.position.x.as_f32()), w, cx);
            }),
        );
        if quiet {
            return d;
        }
        let mut words = Vec::new();
        if t.renamed {
            words.push(format!("{}（元の名前: {}）", t.name, t.def));
        }
        if t.screen == "calc" && !h.lot.is_empty() {
            words.push(format!("いま取り込んでいるロット: {}", h.lot));
        }
        words.extend([t.tip.clone(), HOW.into()]);
        d.tooltip(move |w, cx| {
            let words = words.clone();
            Tooltip::element(move |_, _| div().flex().flex_col().children(words.iter().map(|t| div().child(t.clone())))).build(w, cx)
        })
    }

    /// タブの上に重ねる物（メニューと、引いている間の指の受け）。
    pub(super) fn strip_over(&self, cx: &mut Cx) -> Vec<AnyElement> {
        let mut out = Vec::new();
        if let Some(m) = self.tab_menu() {
            let close = cx.listener(|me, e: &MouseDownEvent, _, cx| {
                // 「ほか N ▾」の上の押下は、ボタンの側（開く／閉じる）に任せる
                if !spot(MORE, cx).is_some_and(|b| !me.strip.away.is_empty() && b.contains(&e.position)) {
                    me.strip.menu = None;
                    cx.notify();
                }
            });
            let body = menu::rows(&m, self.strip.hot, |me: &mut Self, a, w, cx| me.tab_act(a, w, cx), cx);
            out.push(menu::float(&m, body.id("tab-menu").on_mouse_down_out(close)));
        }
        if self.strip.lift.is_some() {
            let (a, b) = (cx.entity(), cx.entity());
            let moved = move |x: f32, _: f32, held: bool, _: &mut Window, cx: &mut App| {
                a.update(cx, |me, cx| if held { me.tab_drag(x, cx) } else { me.tab_drop(cx) })
            };
            out.push(dnd::listen(moved, move |_, cx| b.update(cx, |me, cx| me.tab_drop(cx))).into_any_element());
        }
        out
    }

    /// いま焦点のある、見出しと知らせの帯の所の名前（無ければ空）。
    pub fn focus_name(&self, window: &Window) -> String {
        if self.strip.focus.is_focused(window) {
            return tab_id(&self.selected).to_string();
        }
        let more = self.strip.more.is_focused(window).then_some(MORE);
        more.or_else(|| self.stops.on(window)).unwrap_or_default().to_string()
    }

    /// 見出しのタブの見せる値（突き合わせの道具）。
    pub fn strip_shown(&self, cx: &App) -> Value {
        let tabs = self.head().tabs;
        let shown = tabs.iter().filter(|t| !self.strip.away.contains(&t.screen));
        let menu = self.tab_menu().map(|m| json!({"head": m.head, "rows": m.rows.iter().filter_map(menu::words).collect::<Vec<_>>()}));
        json!({
            "tabs": shown.map(|t| format!("{}{}", t.name, if t.screen == self.selected { "*" } else { "" })).collect::<Vec<_>>(),
            "tips": tabs.iter().map(|t| t.tip.as_str()).collect::<Vec<_>>(),
            "more": self.strip.away.len(),
            "menu": menu,
            "line": self.strip.lift.as_ref().and_then(Lift::to),
            "edit": self.strip.edit.as_ref().map(|e| e.st.read(cx).value().to_string()),
            "memo": self.prefs().value(),
        })
    }
}

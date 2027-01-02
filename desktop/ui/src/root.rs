//! 画面の根: 見出し帯（名前・版・タブ・状態の札）と、選んだ画面（ダッシュボードか、元ごとの一覧）。
//!
//! 見出し帯は /api/build・/api/config・/api/sources・/api/access/me・/api/ui-state（と窓の /__desktop/install）を読んでから組む（権限〈me〉を読む前にデータ元だけで
//! 組むと、ひとときマスタのタブだけが出る形になる。今の画面の読み込みの途中の形と同じ物を出さない）。

mod appbox;
mod leave;
mod notice;
mod strip;

use crate::api::{api, Res};
use crate::memo;
use crate::model::screen::{self, HeadIn};
use crate::model::source::{Sources, Src};
use crate::shot::{self, Ask, To};
use crate::stops::{Layer, Stops};
use crate::theme::{fs, pal, u};
use crate::view::dash::{Dashboard, OpenList};
use crate::view::{
    header,
    list::{Ev, ListView},
    saved::Side,
};
use crate::view::{Calc, Master, MasterEv};
use crate::widgets::hex;
use gpui::prelude::*;
use gpui::{div, Context, Entity, Window};
use serde_json::Value;
use std::collections::HashMap;

pub struct Frame {
    pub input: HeadIn,
    /// 選んだタブの画面の鍵（dash・list・src:…・grp:…・mst）
    pub selected: String,
    /// 見せている一覧の元（ダッシュボード・マスタの案内のときは空）
    at: String,
    pub dash: Entity<Dashboard>,
    pub calc: Entity<Calc>,
    /// マスタ管理（窓の全体に重ねる面）
    pub master: Entity<Master>,
    /// 一覧（元ごと。初めて開くときに作る。タブを行き来しても、検索・並べ替え・送った所はそのまま）
    lists: HashMap<String, Entity<ListView>>,
    /// 見出しのタブ（名前・並び・メニュー）
    strip: strip::Strip,
    /// 見出しの右の面と窓（アプリのメニュー・更新履歴など）
    appbox: appbox::AppBox,
    /// 接続と版の知らせ
    notice: notice::Notice,
    /// 離れる前の確かめ・管理する人からの指示
    leave: leave::Leave,
    /// Tab で来る所（見出しのボタンと、知らせの帯のボタン）
    stops: Stops<&'static str>,
    /// どこでも効くキー
    _keys: gpui::Subscription,
    /// どこにも焦点が無いときの置き場（キーを離した知らせを受ける）
    base: gpui::FocusHandle,
}

/// いま開いている画面の枠（場面の道具が、取り込みのように押す所の無い手を渡すのに使う）。
pub struct Front(pub gpui::WeakEntity<Frame>);

impl gpui::Global for Front {}

/// 使い終わった（窓を持つ側が、受けて閉じる）。
pub struct Closed;

impl gpui::EventEmitter<Closed> for Frame {}

impl Frame {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.set_global(Front(cx.weak_entity()));
        let a = api(cx);
        let tasks = [
            a.get(cx, "/api/build", String::new()),
            a.get(cx, "/api/config", String::new()),
            a.get(cx, "/api/sources", String::new()),
            a.get(cx, "/api/access/me", String::new()),
            a.get(cx, "/api/ui-state", String::new()),
            a.get(cx, "/__desktop/install", String::new()),
        ];
        cx.spawn_in(window, async move |this, cx| {
            let mut got: Vec<Res<Value>> = Vec::new();
            for t in tasks {
                got.push(t.await);
            }
            let _ = this.update_in(cx, |me, window, cx| {
                let mut it = got.into_iter().map(Result::ok);
                me.input = HeadIn {
                    build: it.next().flatten(),
                    config: it.next().flatten(),
                    sources: it.next().flatten(),
                    me: it.next().flatten(),
                    ui_state: it.next().flatten(),
                    install: it.next().flatten(),
                };
                me.tell_lists(cx);
                me.listen(window, cx);
                if let (Some(c), Some(ui)) = (&me.input.config, &me.input.ui_state) {
                    me.calc.update(cx, |k, cx| k.boot(c, ui, window, cx));
                }
                if crate::model::appbox::asks(me.input.install.as_ref()) {
                    me.open_short(true, window, cx);
                }
                cx.notify();
            });
        })
        .detach();
        let calc = cx.new(|cx| Calc::new(window, cx));
        cx.observe(&calc, |_, _, cx| cx.notify()).detach();
        let master = cx.new(|cx| Master::new(window, cx));
        cx.observe(&master, |_, _, cx| cx.notify()).detach();
        cx.subscribe(&master, |me, _, ev: &MasterEv, cx| match ev {
            MasterEv::Changed => {
                me.calc.update(cx, |k, cx| k.masters_changed(cx));
                if me.selected == "dash" {
                    me.dash.update(cx, |d, cx| d.refresh(true, cx));
                }
            }
            // 権限・検査計・データ元を直したかもしれない
            MasterEv::Closed => {
                me.reread(cx);
                me.reread_me(cx);
                me.calc.update(cx, |k, cx| k.masters_closed(cx));
            }
        })
        .detach();
        let dash = cx.new(|cx| Dashboard::new(window, cx));
        cx.subscribe_in(&dash, window, |me, _, ev: &OpenList, window, cx| {
            let all = me.sources();
            let Some(src) = all.src(&ev.0.source).or_else(|| (ev.0.source == "lot").then(Src::default)) else {
                return crate::save::read(cx, false, "この明細は一覧で開けません", "データ元が見つかりません".into(), None);
            };
            me.open(src, window, cx).update(cx, |l, cx| l.open_drill(ev.0.clone(), cx));
        })
        .detach();
        cx.subscribe_in(&dash, window, |me, _, ev: &Ask, window, cx| {
            me.shoot(Ask { to: ev.to, panel: ev.panel.clone(), still: ev.still }, window, cx)
        })
        .detach();
        // どこに焦点があっても効くキー: Ctrl+P ＝ 見えている画面を印刷・Ctrl+Shift+S ＝ 見えている画面を画像で保存（打つ欄や、Ctrl+S で保存する所には渡さない）・Alt+数字 ＝ その画面へ・
        // つかんでいる間の Esc ＝ 並べ替えずに戻す
        let base = cx.focus_handle();
        let (me, handle) = (cx.weak_entity(), base.clone());
        let (shut, keys) = (me.clone(), me.clone());
        // 窓の ×: 保存していない変更があれば聞く（終わる途中にもう一度押したら、そのまま閉じる）
        window.on_window_should_close(cx, move |window, cx| shut.update(cx, |me, cx| me.close_asked(window, cx)).unwrap_or(true));
        let _keys = cx.intercept_keystrokes(move |e, window, cx| {
            if keys.update(cx, |me, cx| me.leave_key(&e.keystroke, window, cx)).unwrap_or(false) {
                return cx.stop_propagation();
            }
            let m = &e.keystroke.modifiers;
            if m.control && !m.shift && !m.alt && e.keystroke.key == "p" {
                cx.stop_propagation();
                let _ = me.update(cx, |me, cx| me.shoot(Ask { to: To::Print, panel: None, still: true }, window, cx));
            } else if m.control && m.shift && !m.alt && e.keystroke.key == "s" {
                cx.stop_propagation();
                if window.focused(cx).is_none() {
                    window.focus(&base, cx);
                }
                if shot::pressed(cx) {
                    let _ = me.update(cx, |me, cx| me.shoot(Ask { to: To::File, panel: None, still: true }, window, cx));
                }
            } else {
                let (digit, k) = (m.alt && !m.control && !m.shift && !m.platform, e.keystroke.key.as_str());
                let done = me.update(cx, |me, cx| (digit && me.tab_digit(k, window, cx)) || (k == "escape" && me.let_go(cx)));
                if done.is_ok_and(|on| on) {
                    cx.stop_propagation();
                }
            }
        });
        Self {
            input: HeadIn::default(),
            selected: "dash".into(),
            at: String::new(),
            dash,
            calc,
            master,
            lists: HashMap::new(),
            strip: strip::Strip::new(cx),
            appbox: appbox::AppBox::new(cx),
            notice: Default::default(),
            leave: Default::default(),
            stops: Default::default(),
            _keys,
            base: handle,
        }
    }

    /// 画面かパネル 1 枚を画像に写す。
    fn shoot(&mut self, ask: Ask, window: &mut Window, cx: &mut Context<Self>) {
        let head = self.head();
        let screen = head.tabs.iter().find(|t| t.screen == self.selected).map_or("画面", |t| t.name.as_str());
        shot::take(ask, &head.name, screen, window.window_handle(), cx);
    }

    fn sources(&self) -> Sources<'_> {
        Sources { got: self.input.sources.as_ref(), me: self.input.me.as_ref() }
    }

    /// 開いた一覧（名の順）。
    fn lists_in_order(&self) -> Vec<Entity<ListView>> {
        let mut all: Vec<_> = self.lists.iter().collect();
        all.sort_by_key(|x| x.0);
        all.into_iter().map(|x| x.1.clone()).collect()
    }

    /// 見せている一覧。
    pub fn list(&self) -> Option<&Entity<ListView>> {
        self.lists.get(&self.at)
    }

    /// タブを押した先の一覧の元（一覧の画面でなければ None）。
    fn target(&self, screen: &str) -> Option<Src> {
        self.sources().open(screen, self.input.ui_state.as_ref().unwrap_or(&Value::Null))
    }

    /// 開ける画面か。マスタが 1 つも無ければ案内を出す。
    fn can(&self, screen: &str) -> bool {
        matches!(screen, "dash" | "calc" | "mst") || self.target(screen).is_some()
    }

    /// 画面を替える（まだ移していない画面は替えない）。
    pub fn show(&mut self, screen: &str, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can(screen) {
            return;
        }
        if let Some(src) = self.target(screen) {
            self.open(src, window, cx);
            return;
        }
        self.turn(String::new(), screen.into(), cx);
        if screen == "calc" {
            self.calc.update(cx, |k, cx| k.wake(window, cx));
        }
        if screen == "dash" {
            self.dash.update(cx, |d, cx| {
                if d.input.ui_state.as_mut().is_some_and(|ui| memo::catch_up(cx, ui)) {
                    cx.notify();
                }
            });
        }
    }

    /// 見せる一覧とタブを替える。
    fn turn(&mut self, at: String, selected: String, cx: &mut Context<Self>) {
        (self.at, self.selected) = (at, selected);
        for (id, l) in &self.lists {
            l.update(cx, |l, cx| l.wake(*id == self.at, cx));
        }
        cx.notify();
    }

    /// 元の一覧を開く。
    fn open(&mut self, src: Src, window: &mut Window, cx: &mut Context<Self>) -> Entity<ListView> {
        let id = src.id.clone();
        if !self.lists.contains_key(&id) {
            let list = cx.new(|cx| ListView::new(src, window, cx));
            cx.subscribe_in(&list, window, |me, _, ev, window, cx| match ev {
                Ev::Dash => me.show("dash", window, cx),
                Ev::Go(screen) => me.pick(screen, window, cx),
                Ev::Lot(lot) => {
                    me.show("calc", window, cx);
                    me.calc.update(cx, |k, cx| k.search_for(lot, window, cx));
                }
                Ev::Manage(at) => me.manage(Some(at.clone()), cx),
                Ev::Master(tab) => {
                    let who = me.input.me.clone().unwrap_or(Value::Null);
                    me.master.update(cx, |k, cx| k.open(Some(*tab), who, cx));
                }
                Ev::Sources => me.reread(cx),
                // 部品はどれも開いたときに覚えを読むので、開き直すのがいちばん確か（今の画面と同じ）
                Ev::Reopen(words, back) => {
                    let Some(src) = me.list().map(|l| l.read(cx).src.clone()) else { return };
                    me.lists.clear();
                    let l = me.open(src, window, cx).downgrade();
                    let undo = back.clone().map(|back| {
                        Box::new(move |cx: &mut gpui::App| {
                            let _ = l.update(cx, |l, cx| l.set_back(&back, cx));
                        }) as crate::save::Undo
                    });
                    crate::save::read(cx, true, words, String::new(), undo);
                }
            })
            .detach();
            self.lists.insert(id.clone(), list);
        }
        let tab = self.sources().tab(&id);
        self.tell_lists(cx);
        self.turn(id.clone(), tab, cx);
        let list = self.lists[&id].clone();
        list.update(cx, |l, cx| l.focus(window, cx));
        list
    }

    /// 2 段目の札を押した: その元を、グループの「最後に開いた元」に覚えて開く。
    fn pick(&mut self, screen: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(src) = self.sources().src(if screen == "list" { "lot" } else { screen }) else { return };
        if let Some(ui) = &mut self.input.ui_state {
            memo::catch_up(cx, ui);
        }
        let words = self.sources().keep_open(&src, self.input.ui_state.as_ref().unwrap_or(&Value::Null));
        self.keep(words, cx);
        self.open(src, window, cx);
    }

    /// この PC に覚える（ほかの画面が書き替えた名前を先に写す）。
    fn keep(&mut self, words: impl IntoIterator<Item = (&'static str, Value)>, cx: &mut Context<Self>) {
        let ui = self.input.ui_state.get_or_insert(Value::Null);
        memo::catch_up(cx, ui);
        for (k, v) in words {
            memo::set(cx, ui, k, &v);
        }
    }

    /// 一覧に、データ元の決まりを渡す。
    fn tell_lists(&self, cx: &mut Context<Self>) {
        let all = self.sources();
        let can = all.got.is_some_and(|d| d["canEdit"] == true);
        for (id, l) in &self.lists {
            if let Some(src) = all.src(id) {
                let bar = all.bar(&src);
                l.update(cx, |l, cx| l.set_src(src, bar, can, cx));
            }
        }
    }

    /// データ元を読み直す（グループに入れたなど）。見せている元のタブが替わったら、選んだタブも移す。
    fn reread(&mut self, cx: &mut Context<Self>) {
        let task = api(cx).get(cx, "/api/sources", String::new());
        cx.spawn(async move |this, cx| {
            let Ok(got) = task.await else { return };
            let _ = this.update(cx, |me, cx| {
                me.input.sources = Some(got);
                me.tell_lists(cx);
                if !me.at.is_empty() {
                    me.selected = me.sources().tab(&me.at);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// この PC・このログインの権限を読み直す。
    fn reread_me(&mut self, cx: &mut Context<Self>) {
        let task = api(cx).get(cx, "/api/access/me", String::new());
        cx.spawn(async move |this, cx| {
            let Ok(got) = task.await else { return };
            let _ = this.update(cx, |me, cx| {
                me.input.me = Some(got);
                me.tell_lists(cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// 見出し帯の見せる値。
    pub fn head(&self) -> screen::Head {
        screen::head(&self.input)
    }

    /// 見出し帯（計算の動きと、取り込んだロットも）。
    fn head_now(&self, cx: &gpui::App) -> screen::Head {
        let k = self.calc.read(cx);
        let h = self.head();
        let (route, paste) = k.route().unwrap_or((h.route.clone(), h.paste));
        let (linked, tag) = (self.notice.known.linked(), self.tag());
        screen::Head { status: k.status, lot: k.s.lot_no(), route, paste, linked, tag, ..h }
    }
}

impl Frame {
    /// マスタ管理の「データ元」を開く（at: 開いて見せる元か、足す欄）。
    fn manage(&mut self, at: Option<crate::view::SourceAt>, cx: &mut Context<Self>) {
        let who = self.input.me.clone().unwrap_or(Value::Null);
        self.master.update(cx, |k, cx| k.open_source(at, who, cx));
    }
}

impl Frame {
    /// 重ねた物があるときの、Tab の進み方（後ろの画面へ出さない）。
    fn layer(&self, cx: &gpui::App) -> Layer {
        let k = self.master.read(cx);
        if self.appbox.open() || self.strip.open() || k.owns_tab() || self.list().is_some_and(|l| l.read(cx).owns_tab()) {
            Layer::Own
        } else if k.on {
            Layer::Within(k.focus.clone())
        } else {
            Layer::None
        }
    }

    /// 帯のボタンを、Tab で来る所にする。
    fn held(&self, b: gpui::Stateful<gpui::Div>, id: &'static str, cx: &gpui::App) -> gpui::Stateful<gpui::Div> {
        crate::stops::hold(b, &self.stops.of(id, cx), crate::stops::RING)
    }
}

impl Render for Frame {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let w = window.viewport_size().width.as_f32();
        let h = self.head_now(cx);
        let me = cx.entity().downgrade();
        let press = std::rc::Rc::new(move |b: header::Btn, window: &mut Window, cx: &mut gpui::App| {
            let _ = me.update(cx, |me, cx| match b {
                header::Btn::Master => {
                    let who = me.input.me.clone().unwrap_or(Value::Null);
                    me.master.update(cx, |k, cx| k.open(None, who, cx));
                }
                header::Btn::App => me.app_press(window, cx),
                header::Btn::Me => me.me_press(window, cx),
                header::Btn::Ver => me.open_log(window, cx),
                header::Btn::Quit => me.quit("アプリを終了する", window, cx),
                header::Btn::New => me.tag_press(window, cx),
            });
        });
        let joined = self.list().is_some();
        let nav = self.strip(&h, joined, w, window, cx);
        let tops = self.strip_over(cx);
        let appbox = self.app_over(window, cx);
        let (bands, high) = self.bands(window, cx);
        crate::theme::set_bars(high);
        let side = match (self.selected.as_str(), self.list()) {
            ("dash", _) if self.dash.read(cx).drilling() => Side::Drill,
            (_, Some(l)) => {
                let s = window.viewport_size();
                l.read(cx).note_side((s.width.as_f32(), s.height.as_f32()))
            }
            _ => Side::Corner,
        };
        cx.set_global(self.layer(cx));
        let top = self.band_on_top(cx);
        let (band, under) = if top { (self.order_band(cx), leave::BAND) } else { (None, 0.) };
        let over = self.calc.update(cx, |k, cx| k.over(window, cx));
        let master = self.master.update(cx, |k, cx| {
            k.under = under;
            k.over(window, cx)
        });
        let body = match (self.selected.as_str(), self.list()) {
            (_, Some(l)) => l.clone().into_any_element(),
            ("calc", _) => self.calc.clone().into_any_element(),
            ("mst", _) => crate::view::no_master(cx.listener(|me, _, _, cx| me.manage(None, cx))).into_any_element(),
            _ => self.dash.clone().into_any_element(),
        };
        let d = div()
            .relative()
            .size_full()
            .track_focus(&self.base)
            .capture_key_up(|e, _, cx| {
                if e.keystroke.key == "s" {
                    shot::released(cx);
                }
            })
            .flex()
            .flex_col()
            .bg(hex(pal::BG))
            .font_family(crate::theme::ui_font())
            .text_size(u(fs::MD))
            .text_color(hex(pal::INK))
            .children(top.then(|| div().flex_none().h(u(leave::BAND))))
            .child(header::render(&h, w, nav, self.head_tips(&h), press, &|id| self.stops.of(id, cx)))
            .children(bands)
            .child(div().flex_1().min_h_0().child(body))
            .children(over)
            .children(tops)
            .children(appbox)
            .children(master)
            .children(band.map(|d| d.absolute().top_0().left_0().right_0()))
            .children(crate::view::saved::over(side, cx))
            .children(self.leave_over(cx));
        self.stops.sweep();
        d
    }
}

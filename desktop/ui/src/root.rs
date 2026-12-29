//! 画面の根（段 G1）: 見出し帯（名前・版・タブ・状態の札）と、選んだ画面（段 G1 はダッシュボード）。
//!
//! 見出し帯は /api/build・/api/config・/api/sources・/api/access/me・/api/ui-state（と窓の /__desktop/install）を読んでから組む（権限〈me〉を読む前にデータ元だけで
//! 組むと、ひとときマスタのタブだけが出る形になる。今の画面の読み込みの途中の形と同じ物を出さない）。

use crate::api::{api, Res};
use crate::model::screen::{self, HeadIn};
use crate::shot::{self, Ask, To};
use crate::theme::{fs, pal, u};
use crate::view::dash::{Dashboard, OpenList};
use crate::view::{
    header,
    list::{Ev, ListView},
    saved::Side,
};
use crate::widgets::hex;
use gpui::prelude::*;
use gpui::{div, Context, Entity, Window};
use serde_json::Value;

pub struct Frame {
    pub input: HeadIn,
    /// 選んだ画面（段 G1 はダッシュボードだけを移した）
    pub selected: String,
    pub dash: Entity<Dashboard>,
    /// 品質の一覧（初めて開くときに作る。タブを行き来しても、検索・並べ替え・送った所はそのまま）
    pub list: Option<Entity<ListView>>,
    /// どこにも焦点が無いときの置き場（キーを離した知らせを受ける）
    base: gpui::FocusHandle,
}

impl Frame {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let a = api(cx);
        let tasks = [
            a.get(cx, "/api/build", String::new()),
            a.get(cx, "/api/config", String::new()),
            a.get(cx, "/api/sources", String::new()),
            a.get(cx, "/api/access/me", String::new()),
            a.get(cx, "/api/ui-state", String::new()),
            a.get(cx, "/__desktop/install", String::new()),
        ];
        cx.spawn(async move |this, cx| {
            let mut got: Vec<Res<Value>> = Vec::new();
            for t in tasks {
                got.push(t.await);
            }
            let _ = this.update(cx, |me, cx| {
                let mut it = got.into_iter().map(Result::ok);
                me.input = HeadIn {
                    build: it.next().flatten(),
                    config: it.next().flatten(),
                    sources: it.next().flatten(),
                    me: it.next().flatten(),
                    ui_state: it.next().flatten(),
                    install: it.next().flatten(),
                };
                cx.notify();
            });
        })
        .detach();
        let dash = cx.new(|cx| Dashboard::new(window, cx));
        cx.subscribe_in(&dash, window, |me, _, ev: &OpenList, window, cx| {
            me.show("list", window, cx);
            if let Some(l) = &me.list {
                l.update(cx, |l, cx| l.open_drill(ev.0.clone(), cx));
            }
        })
        .detach();
        cx.subscribe_in(&dash, window, |me, _, ev: &Ask, window, cx| {
            me.shoot(Ask { to: ev.to, panel: ev.panel.clone(), still: ev.still }, window, cx)
        })
        .detach();
        // どこに焦点があっても効くキー: Ctrl+Shift+S ＝ 見えている画面を画像で保存（打つ欄や、Ctrl+S で保存する所には渡さない）
        let base = cx.focus_handle();
        let (me, handle) = (cx.weak_entity(), base.clone());
        cx.intercept_keystrokes(move |e, window, cx| {
            let m = &e.keystroke.modifiers;
            if m.control && m.shift && !m.alt && e.keystroke.key == "s" {
                cx.stop_propagation();
                if window.focused(cx).is_none() {
                    window.focus(&base, cx);
                }
                if shot::pressed(cx) {
                    let _ = me.update(cx, |me, cx| me.shoot(Ask { to: To::File, panel: None, still: true }, window, cx));
                }
            }
        })
        .detach();
        Self { input: HeadIn::default(), selected: "dash".into(), dash, list: None, base: handle }
    }

    /// 画面かパネル 1 枚を画像に写す。
    fn shoot(&mut self, ask: Ask, window: &mut Window, cx: &mut Context<Self>) {
        let head = self.head();
        let screen = head.tabs.iter().find(|t| t.screen == self.selected).map_or("画面", |t| t.name.as_str());
        shot::take(ask, &head.name, screen, window.window_handle(), cx);
    }

    /// 画面を替える（まだ移していない画面は替えない）。
    pub fn show(&mut self, screen: &str, window: &mut Window, cx: &mut Context<Self>) {
        if screen == "list" && self.list.is_none() {
            let list = cx.new(|cx| ListView::new(window, cx));
            cx.subscribe_in(&list, window, |me, _, ev, window, cx| match ev {
                Ev::Dash => me.show("dash", window, cx),
                // 部品はどれも開いたときに覚えを読むので、開き直すのがいちばん確か（今の画面と同じ）
                Ev::Reopen(words, back) => {
                    me.list = None;
                    me.show("list", window, cx);
                    let undo = me.list.as_ref().zip(back.clone()).map(|(l, back)| {
                        let l = l.downgrade();
                        Box::new(move |cx: &mut gpui::App| {
                            let _ = l.update(cx, |l, cx| l.set_back(&back, cx));
                        }) as crate::save::Undo
                    });
                    crate::save::read(cx, true, words, String::new(), undo);
                }
            })
            .detach();
            self.list = Some(list);
        }
        self.selected = screen.to_string();
        if let Some(l) = self.list.as_ref().filter(|_| screen == "list") {
            l.update(cx, |l, cx| l.focus(window, cx));
        }
        cx.notify();
    }

    /// 見出し帯の見せる値。
    pub fn head(&self) -> screen::Head {
        screen::head(&self.input)
    }
}

impl Render for Frame {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let w = window.viewport_size().width.as_f32();
        let h = self.head();
        let me = cx.entity().downgrade();
        let on_tab: header::OnTab = std::rc::Rc::new(move |s, window, cx| {
            let _ = me.update(cx, |me, cx| me.show(s, window, cx));
        });
        let side = match (self.selected.as_str(), &self.list) {
            ("dash", _) if self.dash.read(cx).drilling() => Side::Drill,
            ("list", Some(l)) => {
                let s = window.viewport_size();
                l.read(cx).note_side((s.width.as_f32(), s.height.as_f32()))
            }
            _ => Side::Corner,
        };
        let body = match (self.selected.as_str(), &self.list) {
            ("list", Some(l)) => l.clone().into_any_element(),
            _ => self.dash.clone().into_any_element(),
        };
        div()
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
            .child(header::render(&h, &self.selected, w, window, on_tab))
            .child(div().flex_1().min_h_0().child(body))
            .children(crate::view::saved::over(side, cx))
    }
}

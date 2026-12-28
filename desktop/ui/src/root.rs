//! 画面の根（段 G1）: 見出し帯（名前・版・タブ・状態の札）と、選んだ画面（段 G1 はダッシュボード）。
//!
//! 見出し帯は /api/build・/api/config・/api/sources・/api/access/me・/api/ui-state（と窓の /__desktop/install）を読んでから組む（権限〈me〉を読む前にデータ元だけで
//! 組むと、ひとときマスタのタブだけが出る形になる。今の画面の読み込みの途中の形と同じ物を出さない）。

use crate::api::{api, Res};
use crate::model::screen::{self, HeadIn};
use crate::theme::{fs, pal, u};
use crate::view::{dash::Dashboard, header, list::ListView};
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
        Self { input: HeadIn::default(), selected: "dash".into(), dash, list: None }
    }

    /// 画面を替える（まだ移していない画面は替えない）。
    pub fn show(&mut self, screen: &str, window: &mut Window, cx: &mut Context<Self>) {
        if screen == "list" && self.list.is_none() {
            self.list = Some(cx.new(|cx| ListView::new(window, cx)));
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
        let drill = self.selected == "dash" && self.dash.read(cx).drilling();
        let body = match (self.selected.as_str(), &self.list) {
            ("list", Some(l)) => l.clone().into_any_element(),
            _ => self.dash.clone().into_any_element(),
        };
        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(hex(pal::BG))
            .font_family(crate::theme::ui_font())
            .text_size(u(fs::MD))
            .text_color(hex(pal::INK))
            .child(header::render(&h, &self.selected, w, window, on_tab))
            .child(div().flex_1().min_h_0().child(body))
            .children(crate::view::saved::over(drill, cx))
    }
}

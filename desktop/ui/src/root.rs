//! 画面の根（段 G1）: 見出し帯（名前・版・タブ・状態の札）と、選んだ画面（段 G1 はダッシュボード）。
//!
//! 見出し帯は /api/build・/api/config・/api/sources・/api/access/me・/api/ui-state（と窓の /__desktop/install）を読んでから組む（権限〈me〉を読む前にデータ元だけで
//! 組むと、ひとときマスタのタブだけが出る形になる。今の画面の読み込みの途中の形と同じ物を出さない）。

use crate::api::{api, Res};
use crate::model::screen::{self, HeadIn};
use crate::theme::{fs, pal, u};
use crate::view::{dash::Dashboard, header};
use crate::widgets::hex;
use gpui::prelude::*;
use gpui::{div, Context, Entity, Window};
use serde_json::Value;

pub struct Frame {
    pub input: HeadIn,
    /// 選んだ画面（段 G1 はダッシュボードだけを移した）
    pub selected: String,
    pub dash: Entity<Dashboard>,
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
        Self { input: HeadIn::default(), selected: "dash".into(), dash }
    }

    /// 見出し帯の見せる値。
    pub fn head(&self) -> screen::Head {
        screen::head(&self.input)
    }
}

impl Render for Frame {
    fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let w = window.viewport_size().width.as_f32();
        let h = self.head();
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(hex(pal::BG))
            .font_family(crate::theme::ui_font())
            .text_size(u(fs::MD))
            .text_color(hex(pal::INK))
            .child(header::render(&h, &self.selected, w, window))
            .child(div().flex_1().min_h_0().child(self.dash.clone()))
    }
}

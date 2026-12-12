//! 画面の根（段 G0）。土台（問い合わせ・色と字・撮影）が通しで動くかを確かめる最小の画面:
//! 見出し帯（名前・版）と、データ元の並び（/api/sources）を描く。段 G1 で、今の画面の見出し帯・タブ・ダッシュボードに置き換える。

use crate::api::{api, Res};
use crate::theme::{fs, pal, u, HEADER_H};
use gpui::prelude::*;
use gpui::{div, linear_color_stop, linear_gradient, rgb, Context, SharedString, Window};
use serde_json::Value;

/// 読み込みの様子（撮影の道具は、問い合わせが全部答えるまで待ち〈api の settled〉、失敗の答えがあれば落とす）。
#[derive(Clone, Debug, PartialEq)]
pub enum Load {
    Waiting,
    Ready,
    Failed(String),
}

pub struct Frame {
    pub version: SharedString,
    /// データ元（名前・画面）
    pub sources: Vec<(SharedString, SharedString)>,
    pub load: Load,
}

impl Frame {
    pub fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        let a = api(cx);
        let (build, sources) = (a.get(cx, "/api/build", String::new()), a.get(cx, "/api/sources", String::new()));
        cx.spawn(async move |this, cx| {
            let (b, s): (Res<Value>, Res<Value>) = (build.await, sources.await);
            this.update(cx, |me, cx| {
                match (b, s) {
                    (Ok(b), Ok(s)) => {
                        me.version = b["version"].as_str().unwrap_or("").to_string().into();
                        me.sources = s["items"]
                            .as_array()
                            .map(|a| {
                                a.iter()
                                    .map(|i| {
                                        (
                                            i["name"].as_str().unwrap_or("").to_string().into(),
                                            i["screen"].as_str().unwrap_or("").to_string().into(),
                                        )
                                    })
                                    .collect()
                            })
                            .unwrap_or_default();
                        me.load = Load::Ready;
                    }
                    (Err(e), _) | (_, Err(e)) => me.load = Load::Failed(e),
                }
                cx.notify();
            })
        })
        .detach();
        Self { version: "".into(), sources: Vec::new(), load: Load::Waiting }
    }
}

impl Render for Frame {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let head = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(u(8.))
            .h(u(HEADER_H))
            .px(u(18.))
            .bg(linear_gradient(110., linear_color_stop(rgb(pal::HEAD_FROM), 0.), linear_color_stop(rgb(pal::HEAD_TO), 1.)))
            .text_color(rgb(pal::ON_FILL))
            .child(div().text_size(u(fs::XL)).font_weight(gpui::FontWeight::BOLD).child("LotScope"))
            .child(div().text_size(u(fs::XS)).opacity(0.7).child(format!("VER{}", self.version)));
        let body = match &self.load {
            Load::Waiting => div().text_color(rgb(pal::MUTED)).child("読み込んでいます…"),
            Load::Failed(e) => div().text_color(rgb(pal::DANGER)).child(format!("読めません: {e}")),
            Load::Ready => div().flex().flex_col().gap(u(6.)).children(self.sources.iter().map(|(name, screen)| {
                div()
                    .flex()
                    .gap(u(8.))
                    .child(div().text_color(rgb(pal::INK)).child(name.clone()))
                    .child(div().text_color(rgb(pal::MUTED)).text_size(u(fs::SM)).child(screen.clone()))
            })),
        };
        div().size_full().flex().flex_col().bg(rgb(pal::BG)).font_family(crate::theme::ui_font()).text_size(u(fs::MD)).child(head).child(
            div()
                .p(u(18.))
                .child(div().mb(u(8.)).text_color(rgb(pal::MUTED)).child("画面を GPUI へ移す段 G0（土台の確かめ）: データ元"))
                .child(body),
        )
    }
}

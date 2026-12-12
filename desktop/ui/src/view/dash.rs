//! ダッシュボード（今の画面の dashboard.js の見る形）: 道具の段（ボードを選ぶ札・時刻・引き直す・編集）・絞りの段・パネルの升。
//!
//! 読むもの: /api/dashboards・/api/dashboard/equip-tree・/api/dashboard/sources・/api/ui-state（覚え tpa.dash.v1）と、パネルごとの
//! POST /api/dashboard/query。写している間は 1.5 秒ごと（8 回目から 6 秒）に引き直し、出ているあいだは 1 分ごとに引き直す。
//! 段 G1 は見る形だけ（組む所・明細・絞りの段の操作は後の段）。押せる物を押すと、道具の段の知らせにそう言う（何も起きない形にしない）。

use super::panel;
use crate::api::{api, q, Res};
use crate::model::screen::{self, DashIn};
use crate::theme::{fs, pal, u, HEADER_H};
use crate::widgets::{btn, chip, hex, icon, line, shadow_sm, text_w, Icon};
use gpui::prelude::*;
use gpui::{div, AnyElement, Context, FontWeight, SharedString, Task, Window};
use serde_json::{json, Value};
use std::time::Duration;

/// 写している間の引き直しの間（dashboard.js の RETRY_MS）と、出ているあいだの引き直しの間（POLL_MS）。
const RETRY: Duration = Duration::from_millis(1500);
const POLL: Duration = Duration::from_secs(60);

pub struct Dashboard {
    input: DashIn,
    /// パネルの id → 引き直した回数（写している間）
    tries: std::collections::HashMap<String, u32>,
    /// 道具の段の知らせ（6 秒で消える）
    msg: Option<SharedString>,
    msg_task: Option<Task<()>>,
    seq: u64,
    _poll: Option<Task<()>>,
}

fn copying(d: &Value) -> bool {
    let still = |x: &Value| {
        x["kind"].as_str() == Some("copying")
            || x["failed"].as_array().is_some_and(|f| f.iter().any(|f| f["kind"].as_str() == Some("copying")))
    };
    let refreshing = |x: &Value| x["mirrors"].as_array().is_some_and(|m| m.iter().any(|m| m["refreshing"].as_bool() == Some(true)));
    still(d) || refreshing(d) || d["groups"].as_array().is_some_and(|g| g.iter().any(|g| still(g) || refreshing(g)))
}

impl Dashboard {
    pub fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        let a = api(cx);
        let tasks = [
            a.get(cx, "/api/dashboards", String::new()),
            a.get(cx, "/api/dashboard/equip-tree", String::new()),
            a.get(cx, "/api/dashboard/sources", String::new()),
            a.get(cx, "/api/ui-state", String::new()),
        ];
        cx.spawn(async move |this, cx| {
            let mut got: Vec<Res<Value>> = Vec::new();
            for t in tasks {
                got.push(t.await);
            }
            let _ = this.update(cx, |me, cx| {
                let mut it = got.into_iter();
                me.input.list = it.next().and_then(Result::ok);
                me.input.tree = it.next().and_then(Result::ok);
                me.input.sources = it.next().and_then(Result::ok);
                me.input.ui_state = it.next().and_then(Result::ok);
                me.refresh(cx);
            });
        })
        .detach();
        let poll = cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(POLL).await;
            if this.update(cx, |me, cx| me.refresh(cx)).is_err() {
                break;
            }
        });
        Self { input: DashIn::default(), tries: Default::default(), msg: None, msg_task: None, seq: 0, _poll: Some(poll) }
    }

    /// いま開いているダッシュボードのパネルの組み。
    fn panels(&self) -> Vec<Value> {
        screen::current(&self.input).0.and_then(|it| it["body"]["panels"].as_array().cloned()).unwrap_or_default()
    }

    /// 全部を引き直す。
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        use chrono::Timelike;
        let now = chrono::Local::now();
        self.input.at = Some((now.hour(), now.minute()));
        for p in self.panels() {
            self.query(p, cx);
        }
        cx.notify();
    }

    fn query(&mut self, p: Value, cx: &mut Context<Self>) {
        let id = p["id"].as_str().unwrap_or("").to_string();
        self.seq += 1;
        let tag: String = id.chars().map(|c| if c.is_ascii_alphanumeric() || "._-".contains(c) { c } else { '_' }).take(60).collect();
        let tag = format!("{}-{}", if tag.is_empty() { "p".into() } else { tag }, self.seq);
        let task = api(cx).send(cx, "POST", "/api/dashboard/query", q(&[("ask", &tag)]), json!({ "panel": p }));
        cx.spawn(async move |this, cx| {
            let r = task.await;
            let _ = this.update(cx, |me, cx| {
                let again = matches!(&r, Ok(d) if copying(d));
                me.input.answers.insert(id.clone(), r);
                cx.notify();
                if again {
                    let n = me.tries.entry(id.clone()).or_insert(0);
                    *n += 1;
                    let wait = if *n >= 8 { RETRY * 4 } else { RETRY };
                    let hold = api(cx).hold();
                    cx.spawn(async move |this, cx| {
                        cx.background_executor().timer(wait).await;
                        let _ = this.update(cx, |me, cx| {
                            if let Some(p) = me.panels().into_iter().find(|x| x["id"].as_str() == Some(id.as_str())) {
                                me.query(p, cx);
                            }
                        });
                        drop(hold);
                    })
                    .detach();
                } else {
                    me.tries.remove(&id);
                }
            });
        })
        .detach();
    }

    /// 道具の段の知らせを出す（6 秒で消える）。
    fn say(&mut self, t: &str, cx: &mut Context<Self>) {
        self.msg = Some(t.to_string().into());
        self.msg_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(6)).await;
            let _ = this.update(cx, |me, cx| {
                me.msg = None;
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// 見せる値（撮影の道具の見せる値の書き出しも同じ物を読む）。
    pub fn view_model(&self, win_w: f32, win_h: f32, measure: screen::Measure) -> screen::Dash {
        screen::dash(&self.input, win_w, win_h, HEADER_H, measure)
    }
}

impl Render for Dashboard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let size = window.viewport_size();
        let (ww, wh) = (size.width.as_f32(), size.height.as_f32());
        let measure = |t: &str, z: f32, b: bool| text_w(window, t, z, b);
        let vm = self.view_model(ww, wh, &measure);
        let later =
            |what: &'static str| move |me: &mut Self, _: &gpui::ClickEvent, _: &mut Window, cx: &mut Context<Self>| me.say(what, cx);

        // 道具の段
        let pk = &vm.picker;
        let mut pick = div()
            .id("db-pick")
            .flex()
            .flex_shrink(1.)
            .min_w_0()
            .max_w(u(420.))
            .items_center()
            .gap(u(7.))
            .h(u(34.))
            .pl(u(9.))
            .pr(u(10.))
            .rounded(u(9.))
            .border_1()
            .border_color(hex(pal::LINE))
            .bg(hex(pal::SURFACE))
            .shadow(shadow_sm())
            .hover(|s| s.border_color(hex(pal::H_INPUT)))
            .on_click(cx.listener(later("ダッシュボードを選ぶ所は、後の段（G3）で移します")))
            .child(icon(Icon::Board, 16., hex(pal::H_INPUT)))
            .child(line(pk.name.clone()).text_size(u(fs::LG)).font_weight(FontWeight::BOLD).text_color(hex(pal::INK)));
        if !pk.scope.is_empty() {
            pick = pick.child(
                div().flex_none().text_size(u(12.)).font_weight(FontWeight::BOLD).text_color(hex(pal::MUTED)).child(pk.scope.clone()),
            );
        }
        if pk.star {
            pick = pick.child(div().flex_none().text_size(u(13.)).text_color(hex(pal::WARN_INK)).child("★"));
        }
        pick = pick.child(div().flex_none().text_size(u(11.)).text_color(hex(pal::MUTED)).child("▾"));
        let mut tools = div().flex().items_center().gap(u(8.)).h(u(34.)).flex_none().child(pick);
        if let Some(m) = &self.msg {
            tools = tools.child(line(m.clone()).text_size(u(fs::SM)).text_color(hex(pal::H_META)));
        }
        tools = tools.child(div().flex_1());
        if vm.slicer.is_none() && vm.loaded {
            tools = tools.child(btn("スライサー OFF ▾", 26., 8., fs::SM).px(u(10.)).border_dashed().text_color(hex(pal::H_META)));
        }
        if !vm.when.is_empty() {
            tools = tools.child(div().flex_none().text_size(u(fs::SM)).text_color(hex(pal::MUTED)).child(vm.when.clone()));
        }
        tools = tools
            .child(
                btn("↻ 引き直す", 28., 7., fs::SM)
                    .id("db-refresh")
                    .px(u(10.))
                    .text_color(hex(0x000000))
                    .on_click(cx.listener(|me, _, _, cx| me.refresh(cx))),
            )
            .child(
                div()
                    .id("db-edit")
                    .flex()
                    .flex_none()
                    .items_center()
                    .h(u(30.))
                    .px(u(14.))
                    .rounded(u(7.))
                    .bg(hex(pal::ACCENT))
                    .text_color(hex(pal::ACCENT_INK))
                    .text_size(u(fs::MD))
                    .font_weight(FontWeight::BOLD)
                    .hover(|s| s.bg(hex(0xd69720)))
                    .on_click(cx.listener(later("組む所（編集）は、後の段（G3）で移します")))
                    .child("編集"),
            );

        let mut root = div().size_full().relative().bg(hex(pal::BG));
        root = root.child(div().absolute().left(u(12.)).right(u(12.)).top(u(vm.areas.tools_y - HEADER_H)).child(tools));
        if let (Some(sl), Some(y)) = (&vm.slicer, vm.areas.slicer_y) {
            let mut bar = div()
                .id("ds-bar")
                .flex()
                .items_center()
                .gap(u(6.))
                .h(u(32.))
                .px(u(2.))
                .pb(u(2.))
                .border_b_1()
                .border_color(hex(pal::LINE_SOFT))
                .on_click(cx.listener(later("絞りの段の操作は、後の段（G2）で移します")));
            let label = |t: &'static str| {
                div().flex_none().text_size(u(12.)).font_weight(FontWeight::EXTRA_BOLD).text_color(hex(pal::H_META)).child(t)
            };
            bar = bar.child(label("期間"));
            let mut periods = div().flex().gap(u(3.));
            for c in &sl.periods {
                periods = periods.child(chip(c.label.clone(), c.on));
            }
            bar = bar.child(periods);
            let step = |t: &'static str, ok: bool| {
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(u(24.))
                    .text_size(u(11.))
                    .text_color(hex(if ok { pal::H_META } else { pal::MUTED }))
                    .child(t)
            };
            let mline = if sl.month_on { pal::H_INPUT } else { pal::LINE };
            bar = bar.child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .h(u(24.))
                    .rounded(u(999.))
                    .border_1()
                    .border_color(hex(mline))
                    .bg(hex(pal::SURFACE))
                    .child(step("◀", true))
                    .child(
                        div()
                            .min_w(u(12.5 * 3.2))
                            .text_center()
                            .text_size(u(fs::SM))
                            .text_color(hex(if sl.month_on { pal::H_INPUT } else { pal::H_META }))
                            .child(sl.month.clone()),
                    )
                    .child(step("▶", sl.month_next)),
            );
            bar = bar.child(chip(sl.date.label.clone(), sl.date.on));
            bar = bar.child(div().flex_none().w(u(1.)).h(u(18.)).mx(u(4.)).bg(hex(pal::LINE)));
            bar = bar.child(label("設備"));
            let mut eq = div().flex().gap(u(3.));
            for c in &sl.equips {
                eq = eq.child(chip(c.label.clone(), c.on));
            }
            eq = eq.child(chip(sl.equip_pick.label.clone(), sl.equip_pick.on).child(div().ml(u(4.)).text_size(u(11.)).child("▾")));
            bar = bar.child(eq);
            if let Some(h) = &sl.hits {
                bar = bar.child(
                    div()
                        .ml(u(4.))
                        .flex_none()
                        .text_size(u(12.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(hex(pal::H_INPUT))
                        .child(h.clone()),
                );
                bar =
                    bar.child(chip("× 外す", false).px(u(8.)).border_color(hex(0xc7d5e6)).text_color(hex(pal::H_INPUT)).text_size(u(12.)));
            }
            bar = bar.child(div().flex_1()).child(
                btn("スライサー", 26., 8., fs::SM)
                    .px(u(10.))
                    .text_color(hex(pal::H_INPUT))
                    .child(div().ml(u(4.)).text_size(u(11.)).child("▾")),
            );
            root = root.child(div().absolute().left(u(12.)).right(u(12.)).top(u(y - HEADER_H)).child(bar));
        }
        let radius = crate::variant::num(cx, "panel.radius", crate::theme::RADIUS);
        let panels: Vec<AnyElement> = vm
            .panels
            .iter()
            .map(|p| {
                let mut p = p.clone();
                p.rect.y -= HEADER_H;
                panel::render(&p, radius, window)
            })
            .collect();
        root.children(panels)
    }
}

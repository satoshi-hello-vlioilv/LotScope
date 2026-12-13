//! ダッシュボード（今の画面の dashboard.js の見る形）: 道具の段（ボードを選ぶ札・時刻・引き直す・編集）・絞りの段・パネルの升。
//!
//! 読むもの: /api/dashboards・/api/dashboard/equip-tree・/api/dashboard/sources・/api/ui-state（覚え tpa.dash.v1）と、パネルごとの
//! POST /api/dashboard/query。写している間は 1.5 秒ごと（8 回目から 6 秒）に引き直し、出ているあいだは 1 分ごとに引き直す。
//! 問い合わせに渡すパネルは、組んだパネルに帯のスライサー・この PC の絞り込み・パネルのスライサーの選びを重ねた物（model::slice::Ask）。
//! 段 G2 で絞りの段の札（期間・月送り・設備グループ・すべて・× 外す）を移した（覚えは tpa.dash.v1。memo が控えへ送る）。
//! まだ移していない物（組む所・明細・面）を押すと、道具の段の知らせにそう言う（何も起きない形にしない）。

use super::{panel, pop as vpop};
use crate::api::{api, q, Res};
use crate::model::dash::equip_groups;
use crate::model::pop::{self as mpop, Kind};
use crate::model::screen::{self, DashIn};
use crate::model::slice::{self, Act};
use crate::probe::{self, Row};
use crate::theme::{fs, pal, u, HEADER_H};
use crate::widgets::{btn, chip, hex, icon, icon_btn, line, shadow_sm, text_w, Icon};
use gpui::prelude::*;
use gpui::{
    anchored, deferred, div, point, px, Anchor, AnyElement, Bounds, Context, FocusHandle, FontWeight, Pixels, SharedString, Task, Window,
};
use serde_json::{json, Value};
use std::time::Duration;

/// 写している間の引き直しの間（dashboard.js の RETRY_MS）と、出ているあいだの引き直しの間（POLL_MS）。
const RETRY: Duration = Duration::from_millis(1500);
const POLL: Duration = Duration::from_secs(60);

pub struct Dashboard {
    input: DashIn,
    /// パネルの id → 引き直した回数（写している間）
    tries: std::collections::HashMap<String, u32>,
    /// パネルの id → いちばん新しく問い合わせた組み（数えるときのパネルの字。組みが変わったパネルだけ引き直す・古い答えを捨てる）
    keys: std::collections::HashMap<String, String>,
    /// 道具の段の知らせ（6 秒で消える）
    msg: Option<SharedString>,
    msg_task: Option<Task<()>>,
    seq: u64,
    _poll: Option<Task<()>>,
    /// 開いている面の札の置き場（開いたときの所に出す〈今の画面の placeBelow〉・その札を押しても外の押下で閉じない）
    pop_at: Option<Bounds<Pixels>>,
    /// 面の Esc を受ける所
    focus: FocusHandle,
}

/// 面の中で押した物（今の画面の onPopClick・onPopChange の data-ds-*）。
#[derive(Clone, Debug, PartialEq)]
pub enum PopAct {
    /// 閉じる（data-ds-done・外の押下・Esc）
    Close,
    /// 設備のチェック（1 台 data-ds-eq か、設備グループの見出し data-ds-gck の設備をまとめて）を入れる／外す
    Eq(Vec<String>, bool),
    /// すべての設備に戻す（data-ds-all）
    All,
    /// まとめ方を替える（data-ds-set）
    Set(String),
    /// 暦の日（data-ds-day）・月送り（data-ds-calm）・日付を外す（data-ds-dateclear）
    Day(String),
    Month(i64),
    DateClear,
    /// 帯を出す（data-ds-on）・出す物（data-ds-part）
    On(bool),
    Part(String, bool),
    /// 列の値で絞るパネルを足す（data-ds-addpanel。組む所は段 G2c）
    AddPanel,
    /// 暦の打つ欄（data-ds-from・data-ds-to。打つ所は段 G2a-4）
    Typed,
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
                me.refresh(true, cx);
            });
        })
        .detach();
        let poll = cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(POLL).await;
            if this.update(cx, |me, cx| me.refresh(true, cx)).is_err() {
                break;
            }
        });
        Self {
            input: DashIn::default(),
            tries: Default::default(),
            keys: Default::default(),
            msg: None,
            msg_task: None,
            seq: 0,
            _poll: Some(poll),
            pop_at: None,
            focus: cx.focus_handle(),
        }
    }

    /// いま開いているダッシュボードのパネルの組み。
    fn panels(&self) -> Vec<Value> {
        screen::current(&self.input).0.and_then(|it| it["body"]["panels"].as_array().cloned()).unwrap_or_default()
    }

    /// 数えるときのパネル（組んだパネル＋スライサー＋この PC の絞り込み＋パネルのスライサーの選び）。
    fn asked(&self, p: &Value) -> Value {
        screen::ask(&self.input, |a| a.asked(p))
    }

    /// 全部を引き直す（force でなければ、組みが変わったパネルだけ）。
    pub fn refresh(&mut self, force: bool, cx: &mut Context<Self>) {
        use chrono::Timelike;
        let now = chrono::Local::now();
        self.input.at = Some((now.hour(), now.minute()));
        for p in self.panels() {
            let key = self.asked(&p).to_string();
            let id = p["id"].as_str().unwrap_or("");
            if force || self.keys.get(id) != Some(&key) || !self.input.answers.contains_key(id) {
                self.query(p, cx);
            }
        }
        cx.notify();
    }

    /// 開いているダッシュボードの id・覚え（tpa.dash.v1）・組み（body）・帯のスライサーの選び。
    fn here(&self) -> (String, Value, Value, Value) {
        let (cur, memo) = screen::current(&self.input);
        let id = cur.map(crate::model::dash::id_of).unwrap_or_default();
        let body = cur.map(|c| c["body"].clone()).unwrap_or(Value::Null);
        let sl = slice::of(&memo, "slice", &id).clone();
        (id, memo, body, sl)
    }

    /// 覚えを書き替えて、組みが変わったパネルだけ引き直す（今の画面の remember と refresh(false)）。
    fn remember(&mut self, memo: Value, cx: &mut Context<Self>) {
        let ui = self.input.ui_state.get_or_insert_with(|| json!({"keys": {}, "rev": 0}));
        crate::memo::set(cx, ui, "tpa.dash.v1", &memo);
        self.refresh(false, cx);
    }

    /// 帯のスライサーの選びを替える（今の画面の setSlice。開いている「設備…」の面は、見せる値から描き直る）。
    fn put_slice(&mut self, v: Value, cx: &mut Context<Self>) {
        let (id, memo, _, _) = self.here();
        self.remember(slice::set_slice(&memo, &id, &v), cx);
    }

    /// 絞りの段の札を押した。
    fn slice_act(&mut self, a: Act, cx: &mut Context<Self>) {
        let (_, _, _, sl) = self.here();
        let groups = equip_groups(self.input.tree.as_ref().unwrap_or(&Value::Null), sl["set"].as_str().unwrap_or(""));
        self.put_slice(slice::act(&sl, &a, &groups), cx);
        if a == Act::Clear {
            self.say("スライサーを外しました", cx);
        }
    }

    /// 札で面を開く・閉じる（同じ面が開いていれば閉じる。anchor は札の名前〈probe〉。面はその札の下に出す）。
    fn toggle_pop(&mut self, k: Kind, anchor: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.input.pop == Some(k) {
            self.pop_act(PopAct::Close, window, cx);
            return;
        }
        self.pop_at = cx.try_global::<crate::probe::Probes>().and_then(|p| p.0.get(anchor).copied());
        self.input.pop = Some(k);
        if k == Kind::Date {
            let (_, _, _, sl) = self.here();
            let today = screen::today(&self.input);
            self.input.cal = mpop::cal_open(&sl["period"], &today);
        }
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// 面の中で押した物。
    pub fn pop_act(&mut self, a: PopAct, _window: &mut Window, cx: &mut Context<Self>) {
        let (id, memo, body, sl) = self.here();
        let tree = self.input.tree.clone().unwrap_or(Value::Null);
        let with = |k: &str, v: Value| {
            let mut x = if sl.is_object() { sl.clone() } else { json!({}) };
            x[k] = v;
            x
        };
        let bar = |patch: Value| mpop::set_bar_cfg(&memo, &id, &body, &patch);
        match a {
            PopAct::Close => self.close_pop(cx),
            PopAct::Eq(names, on) => self.put_slice(mpop::toggle_equips(&sl, &tree, &names, on), cx),
            PopAct::All => self.put_slice(with("equips", json!([])), cx),
            PopAct::Set(name) => self.put_slice(with("set", json!(name)), cx),
            PopAct::Day(d) => {
                let (cal, per) = mpop::cal_day(&self.input.cal, &d);
                self.input.cal = cal;
                if let Some(per) = per {
                    self.close_pop(cx);
                    self.put_slice(with("period", per.clone()), cx);
                    self.say(&mpop::range_say(&per), cx);
                }
                cx.notify();
            }
            PopAct::Month(n) => {
                self.input.cal = mpop::cal_move(&self.input.cal, n);
                cx.notify();
            }
            PopAct::DateClear => {
                self.close_pop(cx);
                self.put_slice(with("period", Value::Null), cx);
                self.say("日付を外しました", cx);
            }
            PopAct::On(on) => self.remember(bar(json!({ "off": !on })), cx),
            PopAct::Part(k, on) => {
                let cur = mpop::bar_parts(&mpop::bar_cfg(&memo, &id, &body, false));
                self.remember(bar(json!({ "parts": mpop::toggle_part(&cur, &k, on) })), cx);
            }
            PopAct::Typed => self.say("日付を打つ所は、次の段（G2a-4）で移します（暦の日を押して選べます）", cx),
            PopAct::AddPanel => {
                self.close_pop(cx);
                self.say("列の値で絞るパネルを足す所（組む所）は、後の段（G2c）で移します", cx);
            }
        }
    }

    fn close_pop(&mut self, cx: &mut Context<Self>) {
        self.input.pop = None;
        self.pop_at = None;
        cx.notify();
    }

    fn query(&mut self, p: Value, cx: &mut Context<Self>) {
        let id = p["id"].as_str().unwrap_or("").to_string();
        self.seq += 1;
        let tag: String = id.chars().map(|c| if c.is_ascii_alphanumeric() || "._-".contains(c) { c } else { '_' }).take(60).collect();
        let tag = format!("{}-{}", if tag.is_empty() { "p".into() } else { tag }, self.seq);
        let panel = self.asked(&p);
        let key = panel.to_string();
        self.keys.insert(id.clone(), key.clone());
        let task = api(cx).send(cx, "POST", "/api/dashboard/query", q(&[("ask", &tag)]), json!({ "panel": panel }));
        cx.spawn(async move |this, cx| {
            let r = task.await;
            let _ = this.update(cx, |me, cx| {
                // 引いている間に組みが変わった（新しい方が引き直す）
                if me.keys.get(&id) != Some(&key) {
                    return;
                }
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
                                if me.keys.get(&id) == Some(&me.asked(&p).to_string()) {
                                    me.query(p, cx);
                                }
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

/// 「スライサー ▾」の札: 面を開いている間は、藍の枠と薄い藍の地（今の画面の aria-expanded）。
fn cfg_open(b: gpui::Div, open: bool) -> gpui::Div {
    if open {
        b.border_color(hex(pal::H_INPUT)).bg(hex(pal::INPUT_SOFT))
    } else {
        b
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
        if vm.slicer_off {
            let off = cfg_open(btn("スライサー OFF", 26., 8., fs::SM), self.input.pop == Some(Kind::Cfg))
                .id("ds-cfg")
                .px(u(10.))
                .mr(u(8.))
                .border_dashed()
                .text_color(hex(pal::H_META))
                .on_click(cx.listener(|me, _, w, cx| me.toggle_pop(Kind::Cfg, "ds-cfg", w, cx)))
                .child(div().ml(u(4.)).text_size(u(11.)).child("▾"));
            tools = tools.child(Row::new(div().flex_none()).child(off, Some(probe::id("ds-cfg", None))).done());
        }
        if !vm.when.is_empty() {
            tools = tools.child(div().flex_none().text_size(u(fs::SM)).text_color(hex(pal::MUTED)).child(vm.when.clone()));
        }
        tools = tools
            .child(
                icon_btn(Icon::Refresh, hex(0x000000), "引き直す", 28., 7., fs::SM)
                    .id("db-refresh")
                    .px(u(10.))
                    .on_click(cx.listener(|me, _, _, cx| me.refresh(true, cx))),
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
            let press = |a: Act| {
                cx.listener(move |me: &mut Self, _: &gpui::ClickEvent, _: &mut Window, cx: &mut Context<Self>| me.slice_act(a.clone(), cx))
            };
            let label = |t: &'static str| {
                div().flex_none().text_size(u(12.)).font_weight(FontWeight::EXTRA_BOLD).text_color(hex(pal::H_META)).child(t)
            };
            let mut periods = Row::new(div().flex().gap(u(3.)));
            for (c, (key, _)) in sl.periods.iter().zip(crate::model::dash::PERIODS) {
                let pid = probe::id("ds-period", Some(key));
                periods = periods.child(chip(c.label.clone(), c.on).id(pid.clone()).on_click(press(Act::Period(key.into()))), Some(pid));
            }
            let step = |t: &'static str, ok: bool, d: i64| {
                let s = div()
                    .id(probe::id("ds-back", Some(&d.to_string())))
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(u(24.))
                    .text_size(u(11.))
                    .text_color(hex(if ok { pal::H_META } else { pal::MUTED }));
                // 押せない ▶（今月・月で見ていない）は何もしない（今の画面の disabled）
                if ok {
                    s.on_click(press(Act::Back(d))).child(t)
                } else {
                    s.child(t)
                }
            };
            let mline = if sl.month_on { pal::H_INPUT } else { pal::LINE };
            let month = Row::new(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .h(u(24.))
                    .rounded(u(999.))
                    .border_1()
                    .border_color(hex(mline))
                    .bg(hex(pal::SURFACE)),
            )
            .child(step("◀", true, 1), Some(probe::id("ds-back", Some("1"))))
            .child(
                div()
                    .min_w(u(12.5 * 3.2))
                    .text_center()
                    .text_size(u(fs::SM))
                    .text_color(hex(if sl.month_on { pal::H_INPUT } else { pal::H_META }))
                    .child(sl.month.clone()),
                None,
            )
            .child(step("▶", sl.month_next, -1), sl.month_next.then(|| probe::id("ds-back", Some("-1"))));
            let tree = self.input.tree.clone().unwrap_or(Value::Null);
            let set = screen::current(&self.input).1["slice"][vm.id.as_str()]["set"].as_str().unwrap_or("").to_string();
            let groups = equip_groups(&tree, &set);
            let mut eq = Row::new(div().flex().gap(u(3.)));
            for (i, c) in sl.equips.iter().enumerate() {
                // 1 つ目は「すべて」、ほかは設備グループ（model::dash::slicer と同じ並び）
                let (pid, a) = match i.checked_sub(1).and_then(|g| groups.get(g)) {
                    None => (probe::id("ds-all", None), Act::All),
                    Some((name, _)) => (probe::id("ds-group", Some(name)), Act::Group(name.clone())),
                };
                eq = eq.child(chip(c.label.clone(), c.on).id(pid.clone()).on_click(press(a)), Some(pid));
            }
            eq = eq.child(
                chip(sl.equip_pick.label.clone(), sl.equip_pick.on)
                    .id("ds-pick")
                    .on_click(cx.listener(|me, _, w, cx| me.toggle_pop(Kind::Pick, "ds-pick", w, cx)))
                    .child(div().ml(u(4.)).text_size(u(11.)).child("▾")),
                Some(probe::id("ds-pick", None)),
            );
            // 出す物（スライサー ▾ で選ぶ）だけを並べる: 期間（期間の札と月送り・日付）と設備の 2 つの塊。間に細い仕切り
            let mut bar = Row::new(
                div().flex().items_center().gap(u(6.)).h(u(32.)).px(u(2.)).pb(u(2.)).border_b_1().border_color(hex(pal::LINE_SOFT)),
            );
            let time = sl.has("period") || sl.has("date");
            if time {
                bar = bar.child(label("期間"), None);
            }
            if sl.has("period") {
                bar = bar.child(periods.done(), None).child(month.done(), None);
            }
            if sl.has("date") {
                bar = bar.child(
                    chip(sl.date.label.clone(), sl.date.on)
                        .id("ds-date")
                        .on_click(cx.listener(|me, _, w, cx| me.toggle_pop(Kind::Date, "ds-date", w, cx))),
                    Some(probe::id("ds-date", None)),
                );
            }
            if time && sl.has("equip") {
                bar = bar.child(div().flex_none().w(u(1.)).h(u(18.)).mx(u(4.)).bg(hex(pal::LINE)), None);
            }
            if sl.has("equip") {
                bar = bar.child(label("設備"), None).child(eq.done(), None);
            }
            if !sl.none.is_empty() {
                bar = bar.child(
                    div()
                        .flex_none()
                        .text_size(u(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(hex(pal::MUTED))
                        .child(sl.none.clone()),
                    None,
                );
            }
            if let Some(h) = &sl.hits {
                bar = bar
                    .child(
                        div()
                            .ml(u(4.))
                            .flex_none()
                            .text_size(u(12.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(hex(pal::H_INPUT))
                            .child(h.clone()),
                        None,
                    )
                    .child(
                        chip("× 外す", false)
                            .id("ds-clear")
                            .px(u(8.))
                            .border_color(hex(0xc7d5e6))
                            .text_color(hex(pal::H_INPUT))
                            .text_size(u(12.))
                            .on_click(press(Act::Clear)),
                        Some(probe::id("ds-clear", None)),
                    );
            }
            let bar = bar
                .child(div().flex_1(), None)
                .child(
                    cfg_open(btn("スライサー", 26., 8., fs::SM), self.input.pop == Some(Kind::Cfg))
                        .id("ds-cfg")
                        .px(u(10.))
                        .text_color(hex(pal::H_INPUT))
                        .on_click(cx.listener(|me, _, w, cx| me.toggle_pop(Kind::Cfg, "ds-cfg", w, cx)))
                        .child(div().ml(u(4.)).text_size(u(11.)).child("▾")),
                    Some(probe::id("ds-cfg", None)),
                )
                .done();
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
        let mut root = root.children(panels);
        if let Some(p) = &vm.pop {
            let at = self.pop_at.unwrap_or(Bounds { origin: point(px(ww / 2. - 150.), px(HEADER_H + 60.)), size: Default::default() });
            // 面の札の上の押下は、札の側（開く／閉じる）に任せる（今の画面の dismissable の keep）
            let body = vpop::render(p, cx)
                .id("db-pop")
                .occlude()
                .track_focus(&self.focus)
                .on_key_down(cx.listener(|me, e: &gpui::KeyDownEvent, w, cx| {
                    if e.keystroke.key == "escape" {
                        me.pop_act(PopAct::Close, w, cx);
                    }
                }))
                .on_mouse_down_out(cx.listener(move |me, e: &gpui::MouseDownEvent, w, cx| {
                    if !at.contains(&e.position) {
                        me.pop_act(PopAct::Close, w, cx);
                    }
                }));
            // 面は札の下 6px（入らなければ上）・窓の端から 8px は空ける（今の画面の placeBelow）
            root = root.child(
                deferred(
                    anchored().attach(at, Anchor::BottomLeft).offset(point(px(0.), px(6.))).snap_to_window_with_margin(px(8.)).child(body),
                )
                .with_priority(1),
            );
        }
        root
    }
}

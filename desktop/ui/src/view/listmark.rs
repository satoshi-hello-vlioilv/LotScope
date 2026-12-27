//! 品質の一覧の色付け（段 G3-4c）: 「色付け ▾」の面（組の並びと、作る・直す所）・表の上の凡例の帯・行とセルの色。決まりは model::listmark。
//!
//! 色・当てる所・順・使う／使わないは、面の中で押すとすぐ表に出る。条件は、当たる行の数を見せてから「色を付ける」で決める。

use super::list::ListView;
use super::listcond::pressed;
use super::listgroup::BAND;
use crate::api::api;
use crate::memo;
use crate::model::fmt::num;
use crate::model::list;
use crate::model::listcond as lc;
use crate::model::listmark::{self as lm, Hits, Paint, Rule, Seen, Tone, TONES};
use crate::model::tabs;
use crate::model::vfilter::{no_value_op, op_group, op_label, rel_unit, OPS};
use crate::probe::{self, Row};
use crate::theme::{fs, pal, u};
use crate::widgets::{
    checkbox_in, drop_list, ghost_btn, hex, line, link_btn, long_list, plain_field, pop_box, primary_btn, primary_btn_off, rows_high,
    select_box, select_group, select_list, select_opt, text_w,
};
use gpui::prelude::*;
use gpui::{anchored, deferred, div, px, AnyElement, Context, Div, Entity, FontWeight, MouseDownEvent, Stateful, Task, Window};
use gpui_component::input::{InputEvent, InputState};
use gpui_component::tooltip::Tooltip;
use serde_json::{json, Value};
use std::time::Duration;

type Cx<'a> = Context<'a, ListView>;

/// 面の幅・凡例の札の幅の上限と間
const POP: f32 = 720.;
const CHIP: f32 = 400.;
const GAP: f32 = 6.;
/// 条件の段の、列と比べ方の欄の幅
const COL_W: f32 = 210.;
const OP_W: f32 = 190.;
/// 打ち終えてから、当たる行を数えるまで
const WAIT: Duration = Duration::from_millis(280);
/// 使っていない組の札の地・字
const OFF: (u32, u32) = (0xf1f3f5, 0x55616d);
/// 上の組の色に隠れて、表のどこにも出ていない組の添え書き
const UNDER: &str = "上の色に隠れています";

/// 作りかけの組。
#[derive(Default)]
struct Draft {
    conds: Vec<Value>,
    /// 選んだ色（選ぶまでは、まだ使っていない色）
    tone: Option<usize>,
    row: bool,
    /// 直している組の名（新しく作るなら無い）
    edit: Option<String>,
    /// 数えた条件と、当たる行の数
    count: Option<(Vec<Value>, i64)>,
}

fn blank(column: &str) -> Value {
    json!({"column": column, "op": "eq", "value": ""})
}

/// 色付けの状態。
pub(super) struct Marks {
    open: bool,
    pub(super) hits: Hits,
    draft: Draft,
    /// 開いている選びの欄（条件の番号・比べ方の欄か）
    sel: Option<(usize, bool)>,
    /// 選びの並びの送り
    pick: gpui::ScrollHandle,
    /// 列を名で探す欄と、開いた欄の下の端
    find: Entity<InputState>,
    under: f32,
    vals: Vec<Entity<InputState>>,
    timer: Option<Task<()>>,
}

impl Marks {
    pub fn new(window: &mut Window, cx: &mut Cx) -> Self {
        let mut make = |i: usize| {
            let st = cx.new(|cx| InputState::new(window, cx).placeholder("値"));
            cx.subscribe_in(&st, window, move |me: &mut ListView, st, ev: &InputEvent, w, cx| match ev {
                InputEvent::Change => {
                    let text = st.read(cx).value().to_string();
                    if let Some(f) = me.mark.draft.conds.get_mut(i).filter(|f| f["value"] != text.as_str()) {
                        f["value"] = json!(text);
                        me.mark_count(cx);
                    }
                }
                InputEvent::PressEnter { .. } => me.mark_make(w, cx),
                _ => {}
            })
            .detach();
            st
        };
        let vals = (0..lm::CONDS).map(&mut make).collect();
        let find = cx.new(|cx| InputState::new(window, cx).placeholder("列を探す"));
        cx.subscribe_in(&find, window, |me: &mut ListView, st, ev: &InputEvent, w, cx| match ev {
            InputEvent::Change => cx.notify(),
            // 当たった列のいちばん上を選ぶ
            InputEvent::PressEnter { .. } => {
                let first = me.columns_named(&st.read(cx).value()).into_iter().next();
                if let (Some((i, false)), Some(c)) = (me.mark.sel, first) {
                    me.mark_choose(i, false, &c, w, cx);
                }
            }
            _ => {}
        })
        .detach();
        Self {
            open: false,
            hits: Hits::default(),
            draft: Draft::default(),
            sel: None,
            pick: Default::default(),
            find,
            under: 0.,
            vals,
            timer: None,
        }
    }
}

/// 見せる値（面を開いている間だけ）。
#[derive(serde::Serialize)]
pub struct Vm {
    /// 作りかけの条件（列の見出し・比べ方・値）
    pub conds: Vec<(String, String, String)>,
    pub tone: &'static str,
    pub row: bool,
    pub ok: bool,
    pub editing: bool,
    /// 当たる行の数（条件が揃うまで・数えている間は無い）
    pub hits: Option<i64>,
}

/// 印の四角。
fn dot(c: u32, size: f32) -> Div {
    div().flex_none().size(u(size)).rounded(u(3.)).bg(hex(c))
}

impl ListView {
    pub(super) fn marks(&self) -> Vec<Rule> {
        lm::of(&tabs::memo(&self.ui_state, lm::KEY), &self.table)
    }

    /// 組を替える。新しい条件があるときだけ、いまの所のまま読み直す。
    fn set_marks(&mut self, rules: &[Rule], cx: &mut Cx) {
        let all = lm::keep(&tabs::memo(&self.ui_state, lm::KEY), &self.table, rules);
        memo::set(cx, &mut self.ui_state, lm::KEY, &all);
        if self.mark.hits.lacks(rules) {
            self.stay = true;
            self.reload(cx);
        }
        cx.notify();
    }

    fn mark_with(&mut self, id: &str, f: impl Fn(&mut Rule), cx: &mut Cx) {
        let mut all = self.marks();
        all.iter_mut().filter(|r| r.id == id).for_each(f);
        self.set_marks(&all, cx);
    }

    pub(super) fn mark_seen(&self) -> Vec<Seen> {
        lm::seen(&self.marks(), &self.mark.hits, &self.names)
    }

    pub(super) fn mark_vm(&self) -> Option<Vm> {
        let (d, l) = (&self.mark.draft, self.layout());
        let text = |f: &Value, k: &str| f[k].as_str().unwrap_or("").to_string();
        let cond = |f: &Value| (l.label(&text(f, "column")).to_string(), text(f, "op"), text(f, "value"));
        self.mark.open.then(|| Vm {
            conds: d.conds.iter().map(cond).collect(),
            tone: TONES[self.draft_tone()].key,
            row: d.row,
            ok: self.mark_ok(),
            editing: d.edit.is_some(),
            hits: self.draft_hits(),
        })
    }

    /// 見せる値: 行の色（「行 red・重量 amber」。無ければ空）。
    pub(super) fn paint_words(&self, row: usize, rules: &[Rule]) -> String {
        let p = self.mark.hits.paint(row, rules);
        let cells = self.cols.iter().filter_map(|c| p.cell(&c.key).map(|t| format!("{} {}", c.label, t.key)));
        p.row.map(|t| format!("行 {}", t.key)).into_iter().chain(cells).collect::<Vec<_>>().join("・")
    }

    fn draft_tone(&self) -> usize {
        self.mark.draft.tone.unwrap_or_else(|| lm::free(&self.marks()))
    }

    fn draft_hits(&self) -> Option<i64> {
        let d = &self.mark.draft;
        d.count.as_ref().filter(|c| c.0 == lm::ready(&d.conds)).map(|c| c.1)
    }

    fn mark_ok(&self) -> bool {
        let d = &self.mark.draft;
        !lm::ready(&d.conds).is_empty() && (d.edit.is_some() || self.marks().len() < lm::MAX)
    }

    /// 作りかけを入れ替えて、打つ欄の字も合わせる。
    fn set_draft(&mut self, d: Draft, window: &mut Window, cx: &mut Cx) {
        self.mark.draft = d;
        if self.mark.draft.conds.is_empty() {
            self.mark.draft.conds.push(blank(""));
        }
        self.mark.sel = None;
        for (i, st) in self.mark.vals.clone().iter().enumerate() {
            let want = self.mark.draft.conds.get(i).and_then(|f| f["value"].as_str()).unwrap_or("").to_string();
            if st.read(cx).value() != want.as_str() {
                st.update(cx, |s, cx| s.set_value(want, window, cx));
            }
        }
        self.mark_count(cx);
    }

    /// 作りかけの条件に当たる行を数える（絞った行のうち）。
    fn mark_count(&mut self, cx: &mut Cx) {
        cx.notify();
        let conds = lm::ready(&self.mark.draft.conds);
        if conds.is_empty() || self.draft_hits().is_some() {
            self.mark.timer = None;
            return;
        }
        let given = [("marks", json!([conds]).to_string())];
        let q = list::query(&self.table, &self.search, &self.sent_all("", ""), &given, 1, 1);
        let hold = api(cx).hold();
        self.mark.timer = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(WAIT).await;
            let Ok(task) = this.update(cx, |_, cx| api(cx).send_keep(cx, "GET", "/api/lotlist", q, Value::Null)) else { return };
            let got = task.await;
            let _ = this.update(cx, |me, cx| {
                if let Some(n) = got.ok().and_then(|d| d["markCounts"][0].as_i64()) {
                    me.mark.draft.count = Some((conds, n));
                }
                cx.notify();
            });
            drop(hold);
        }));
    }

    /// 作りかけを組にする（直しているなら、その組へ当てる）。
    fn mark_make(&mut self, window: &mut Window, cx: &mut Cx) {
        if !self.mark_ok() {
            return;
        }
        let (mut all, tone) = (self.marks(), self.draft_tone());
        let d = std::mem::take(&mut self.mark.draft);
        let conds = lm::ready(&d.conds);
        match d.edit.and_then(|id| all.iter_mut().find(|r| r.id == id)) {
            Some(r) => (r.conds, r.tone, r.row, r.on) = (conds, tone, d.row, true),
            None => {
                let id = lm::fresh_id(&all);
                all.push(Rule { id, conds, tone, row: d.row, on: true });
            }
        }
        self.set_marks(&all, cx);
        self.set_draft(Draft::default(), window, cx);
        window.focus(&self.focus, cx);
    }

    /// 面を開く（column があれば、その列の条件から作る）。
    pub(super) fn mark_open(&mut self, column: &str, window: &mut Window, cx: &mut Cx) {
        (self.head.menu, self.look_pop) = (None, None);
        self.mark.open = true;
        self.set_draft(Draft { conds: vec![blank(column)], ..Draft::default() }, window, cx);
        if !column.is_empty() {
            self.mark.vals[0].update(cx, |s, cx| s.focus(window, cx));
        }
    }

    pub(super) fn mark_esc(&mut self, window: &mut Window, cx: &mut Cx) -> bool {
        if self.mark.sel.take().is_none() {
            if !self.mark.open {
                return false;
            }
            self.mark.open = false;
            window.focus(&self.focus, cx);
        }
        cx.notify();
        true
    }

    /// 表が替わった: 作りかけを捨てて閉じる。
    pub(super) fn mark_reset(&mut self) {
        (self.mark.open, self.mark.sel, self.mark.draft) = (false, None, Draft::default());
    }

    /// 件数の行の「色付け ▾」（使っている色と数が、閉じていても見える）。
    pub(super) fn mark_btn(&self, chip: Stateful<Div>, window: &Window, cx: &mut Cx) -> Div {
        let rules = self.marks();
        let used: Vec<u32> = rules.iter().filter(|r| r.on).map(|r| TONES[r.tone].bar).collect();
        let on = self.mark.open || !used.is_empty();
        let ink = if on { pal::LL_TEAL_DARK } else { pal::H_META };
        // 何も無いときは、色を付ける所だと分かる 4 つの色
        let quad = || {
            let at = |i: usize| dot(TONES[i].bar, 5.).rounded(u(1.));
            let pair = |a, b| div().flex().gap(u(1.)).child(at(a)).child(at(b));
            div().flex().flex_none().flex_col().gap(u(1.)).child(pair(0, 1)).child(pair(3, 2))
        };
        let dots = div().flex().flex_none().gap(u(2.)).children(used.iter().take(4).map(|c| dot(*c, 9.)));
        let word = if used.is_empty() { "色付け".to_string() } else { format!("色付け {}", used.len()) };
        let b = chip
            .rounded(u(7.))
            .bg(hex(if on { pal::LL_PALE } else { pal::SURFACE }))
            .border_color(hex(if on { pal::H_XFER } else { pal::LINE }))
            .text_color(hex(ink))
            .text_size(u(fs::SM))
            .font_weight(FontWeight::BOLD)
            .gap(u(7.))
            .hover(|s| s.border_color(hex(pal::H_XFER)))
            .child(if used.is_empty() { quad() } else { dots })
            .child(line(word))
            .child(line(if self.mark.open { "▲" } else { "▼" }).text_size(u(8.)).text_color(hex(pal::MUTED)))
            .tooltip(|w, cx| Tooltip::new("行は絞らず、条件に当たった所に色を付けます").build(w, cx))
            .on_click(cx.listener(|me, _, w, cx| {
                if me.mark.open {
                    (me.mark.open, me.mark.sel) = (false, None);
                    cx.notify();
                } else {
                    me.mark_open("", w, cx);
                }
            }));
        Row::new(div().relative().flex_none()).child(b, Some("llMarkBtn".into())).done().children(self.mark_box(&rules, window, cx))
    }

    /// 6 つの色（いまの色は枠で囲む）。
    fn tones(&self, name: &str, now: usize, set: impl Fn(&mut Self, usize, &mut Cx) + Clone + 'static, cx: &mut Cx) -> Div {
        let mut d = Row::new(div().flex().flex_none().gap(u(1.)));
        for (i, t) in TONES.iter().enumerate() {
            let id = probe::id(name, Some(t.key));
            let set = set.clone();
            let ring = div().flex().items_center().justify_center().size(u(22.)).rounded(u(7.)).border_2().cursor_pointer();
            let ring = ring.border_color(hex(if i == now { pal::H_INPUT } else { pal::SURFACE })).child(dot(t.bar, 14.));
            // 選んでいる色の枠は、指を乗せても消さない
            let ring = ring.when(i != now, |d| d.hover(|s| s.border_color(hex(pal::LINE)))).id(id.clone());
            let ring = ring.tooltip(move |w, cx| Tooltip::new(format!("{}（{}）", t.name, t.means)).build(w, cx));
            d = d.child(ring.on_click(cx.listener(move |me, _, _, cx| set(me, i, cx))), Some(id));
        }
        d.done()
    }

    /// 当てる所（セル・行全体）。
    fn target(&self, name: &str, row: bool, set: impl Fn(&mut Self, bool, &mut Cx) + Clone + 'static, cx: &mut Cx) -> Div {
        let mut d = Row::new(div().flex().flex_none()).sideways();
        for (word, key, on) in [("セル", "cells", false), ("行全体", "row", true)] {
            let id = probe::id(name, Some(key));
            let set = set.clone();
            let b = div().flex().items_center().h(u(24.)).px(u(8.)).border_1().text_size(u(12.)).cursor_pointer();
            let b = if on { b.ml(px(-1.)).rounded_r(u(6.)) } else { b.rounded_l(u(6.)) };
            let b = if on == row {
                b.bg(hex(pal::INPUT_SOFT)).border_color(hex(pal::H_INPUT)).text_color(hex(pal::H_INPUT)).font_weight(FontWeight::BOLD)
            } else {
                b.bg(hex(pal::SURFACE)).border_color(hex(pal::LINE)).hover(|s| s.bg(hex(pal::SURFACE_4)))
            };
            let tip = if on {
                "当たった行の全部の列に色を付けます"
            } else {
                "条件に使った列のセルだけに色を付けます"
            };
            let b = b.child(word).id(id.clone()).tooltip(move |w, cx| Tooltip::new(tip).build(w, cx));
            d = d.child(b.on_click(cx.listener(move |me, _, _, cx| set(me, on, cx))), Some(id));
        }
        d.done()
    }

    /// 組の 1 行。
    fn mark_line(&self, i: usize, r: &Rule, cx: &mut Cx) -> Div {
        let (t, n) = (&TONES[r.tone], i.to_string());
        let id = |k: &str| probe::id(k, Some(&n));
        let own = || r.id.clone();
        let (a, b, c, e, x, up) = (own(), own(), own(), r.clone(), own(), own());
        let on = r.on;
        let check = div().flex().flex_none().items_center().justify_center().size(u(22.)).cursor_pointer().id(id("mk-on"));
        let check = check.child(checkbox_in(on, false, false, pal::H_INPUT, 15.));
        let check =
            check.tooltip(move |w, cx| Tooltip::new(if on { "色を消します（組は残します）" } else { "色を付けます" }).build(w, cx));
        let check = check.on_click(cx.listener(move |me, _, _, cx| me.mark_with(&a, |r| r.on = !r.on, cx)));
        let editing = self.mark.draft.edit.as_deref() == Some(&r.id);
        let words = r.words();
        let tip = format!("{words}\n押すと条件を直せます");
        let look = if on { (t.bg, t.ink) } else { OFF };
        let text = line(r.brief()).min_w_0().px(u(9.)).py(u(2.)).rounded(u(5.)).bg(hex(look.0)).text_color(hex(look.1));
        let text = text.font_weight(FontWeight::BOLD).border_1().border_color(hex(if editing { pal::H_INPUT } else { look.0 }));
        let text = div().id(id("mk-edit")).flex().flex_1().items_center().gap(u(8.)).min_w_0().cursor_pointer().child(text);
        let text = text.when(!editing, |d| d.child(link_btn("直す").text_size(u(12.))));
        let text = text.tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx)).on_click(cx.listener(move |me, _, w, cx| {
            let (conds, tone) = (e.conds.clone(), Some(e.tone));
            me.set_draft(Draft { conds, tone, row: e.row, edit: Some(e.id.clone()), count: None }, w, cx);
        }));
        let count = match (r.missing(&self.names), self.mark.hits.count(r).filter(|_| on)) {
            (true, _) => line("この表に無い列").text_color(hex(pal::WARN_INK)),
            (_, Some(n)) if self.mark.hits.under(r, &self.marks()) => {
                line(format!("{}件・隠れています", num(n as f64))).text_color(hex(pal::WARN_INK))
            }
            (_, Some(n)) => line(format!("{}件", num(n as f64))).text_color(hex(pal::INK)),
            _ => line(if on { "" } else { "消しています" }).text_color(hex(pal::MUTED)),
        };
        let small = |k: &str, t: &'static str, off: bool| {
            let d = div().id(id(k)).flex().flex_none().items_center().justify_center().size(u(24.)).rounded(u(6.));
            let d = d.text_size(u(13.)).text_color(hex(if off { pal::FAINT } else { pal::H_META })).child(t);
            d.when(!off, |d| d.cursor_pointer().hover(|s| s.bg(hex(pal::SURFACE_4))))
        };
        let up = small("mk-up", "↑", i == 0).when(i > 0, |d| {
            d.tooltip(|w, cx| Tooltip::new("上へ（重なった所では、上の組の色になります）").build(w, cx)).on_click(cx.listener(
                move |me, _, _, cx| {
                    let mut all = me.marks();
                    if let Some(k) = all.iter().position(|r| r.id == up).filter(|k| *k > 0) {
                        all.swap(k, k - 1);
                        me.set_marks(&all, cx);
                    }
                },
            ))
        });
        let off = small("mk-x", "×", false).tooltip(|w, cx| Tooltip::new("この色付けを消します").build(w, cx));
        let off = off.on_click(cx.listener(move |me, _, w, cx| {
            let mut all = me.marks();
            all.retain(|r| r.id != x);
            if me.mark.draft.edit.as_ref() == Some(&x) {
                me.set_draft(Draft::default(), w, cx);
            }
            me.set_marks(&all, cx);
        }));
        let tones = self.tones(&format!("mk-tone{i}"), r.tone, move |me, k, cx| me.mark_with(&b, |r| r.tone = k, cx), cx);
        let to = self.target(&format!("mk-to{i}"), r.row, move |me, row, cx| me.mark_with(&c, |r| r.row = row, cx), cx);
        Row::new(div().flex().items_center().gap(u(8.)).h(u(34.)).px(u(4.)).rounded(u(7.)))
            .child(check, Some(id("mk-on")))
            .child(text, Some(id("mk-edit")))
            .child(count.flex_none().text_size(u(12.)), None)
            .child(tones, None)
            .child(to, None)
            .child(up, Some(id("mk-up")))
            .child(off, Some(id("mk-x")))
            .done()
            .hover(|s| s.bg(hex(pal::SURFACE_3)))
    }

    /// 選びの欄（列・比べ方）と、開いているときの並び。
    fn mark_pick(&self, i: usize, op: bool, window: &Window, cx: &mut Cx) -> Div {
        let (f, l) = (&self.mark.draft.conds[i], self.layout());
        let now = f[if op { "op" } else { "column" }].as_str().unwrap_or("");
        let word = match (op, now) {
            (true, _) => op_label(now),
            (_, "") => "列を選ぶ".to_string(),
            _ => l.label(now).to_string(),
        };
        let name = probe::id(if op { "mk-op" } else { "mk-col" }, Some(&i.to_string()));
        let open = self.mark.sel == Some((i, op));
        let b = select_box(word, open).h(u(28.)).w_full().id(name.clone()).cursor_pointer();
        let b = b.when(now.is_empty(), |d| d.text_color(hex(pal::MUTED))).on_click(cx.listener({
            let name = name.clone();
            move |me, _, w, cx| {
                me.mark.sel = (me.mark.sel != Some((i, op))).then_some((i, op));
                me.mark.pick.set_offset(Default::default());
                me.mark.under = cx.try_global::<probe::Probes>().and_then(|p| p.0.get(name.as_ref())).map_or(0., |b| b.bottom().as_f32());
                // 列の並びを開いたら、すぐ打って探せる
                if me.mark.sel == Some((i, false)) {
                    me.mark.find.clone().update(cx, |s, cx| {
                        s.set_value("", w, cx);
                        s.focus(w, cx);
                    });
                }
                cx.notify();
            }
        }));
        let d = Row::new(div().relative().flex_none().w(u(if op { OP_W } else { COL_W }))).child(b, Some(name.clone())).done();
        if !open {
            return d;
        }
        let date = self.cond.dates.iter().any(|c| f["column"] == c.as_str());
        let opts: Vec<(&str, String, String)> = if op {
            let fit = OPS.iter().filter(|o| rel_unit(o.0).is_none() || date);
            fit.map(|o| (op_group(o.2), o.0.to_string(), o.1.to_string())).collect()
        } else {
            self.columns_named(&self.mark.find.read(cx).value()).into_iter().map(|c| ("", c.clone(), l.label(&c).to_string())).collect()
        };
        let mut list = Row::new(div().flex().flex_col());
        let mut last = "";
        for (g, key, word) in opts {
            if g != last {
                list = list.child(select_group(g), None);
                last = g;
            }
            let id: gpui::SharedString = format!("opt:{name}|{key}").into();
            let opt = select_opt(word, key == now).id(id.clone()).cursor_pointer();
            let pick = cx.listener(move |me, _, w, cx| me.mark_choose(i, op, &key, w, cx));
            list = list.child(opt.on_click(pick), Some(id));
        }
        let shut = cx.listener({
            let name = name.to_string();
            move |me, e: &MouseDownEvent, _, cx| {
                if !pressed(&name, e, cx) {
                    me.mark.sel = None;
                    cx.notify();
                }
            }
        });
        let find = (!op && self.names.len() > 12).then(|| {
            let st = &self.mark.find;
            let on = gpui::Focusable::focus_handle(st.read(cx), cx).is_focused(window);
            Row::new(div().px(u(8.)).pt(u(5.)).pb(u(6.))).child(plain_field(st, 28., 13., on), Some("mk-find".into())).done()
        });
        let most = rows_high(window, self.mark.under, if op { 24. } else { 66. });
        let list = long_list(div().id("mk-picks").child(list.done()), &self.mark.pick, most);
        let list = select_list().id("mk-list").occlude().min_w(u(COL_W)).children(find).child(list);
        d.child(div().absolute().left_0().top(u(30.)).child(drop_list(28., list.on_mouse_down_out(shut), 3)))
    }

    /// 選びの並びで選んだ物（列・比べ方）を、作りかけの条件へ入れ、値の欄へ進む。
    fn mark_choose(&mut self, i: usize, op: bool, key: &str, window: &mut Window, cx: &mut Cx) {
        self.mark.sel = None;
        if let Some(f) = self.mark.draft.conds.get_mut(i) {
            f[if op { "op" } else { "column" }] = json!(key);
            // 値の要らない比べ方では、値を空にする
            let none = op && no_value_op(key);
            if none {
                f["value"] = json!("");
            }
            self.mark.vals[i].update(cx, |s, cx| if none { s.set_value("", window, cx) } else { s.focus(window, cx) });
        }
        self.mark_count(cx);
    }

    /// 作る・直す所。
    fn mark_form(&self, full: bool, window: &Window, cx: &mut Cx) -> Div {
        let (d, n) = (&self.mark.draft, self.mark.draft.conds.len());
        let edit = d.edit.is_some();
        let title = line(if edit { "条件を直す" } else { "新しい色付け" }).font_weight(FontWeight::EXTRA_BOLD);
        let mut head = Row::new(div().flex().items_center().gap(u(10.))).child(title, None);
        if edit {
            let back = link_btn("やめて、新しく作る").id("mk-new");
            let back = back.on_click(cx.listener(|me, _, w, cx| me.set_draft(Draft::default(), w, cx)));
            head = head.child(back, Some("mk-new".into()));
        }
        let mut b = Row::new(div().flex().flex_col().gap(u(7.)).pt(u(9.)).border_t_1().border_color(hex(pal::LINE_SOFT)));
        b = b.child(head.done(), None);
        for i in 0..n {
            let and = line(if i > 0 { "かつ" } else { "" }).flex_none().w(u(28.)).text_size(u(12.)).font_weight(FontWeight::BOLD);
            let st = &self.mark.vals[i];
            let op = d.conds[i]["op"].as_str().unwrap_or("");
            let name = probe::id("mk-val", Some(&i.to_string()));
            let field = if no_value_op(op) {
                let t = div().flex().items_center().h(u(28.)).px(u(8.)).rounded(u(6.)).bg(hex(pal::SURFACE_4)).text_size(u(12.5));
                t.text_color(hex(pal::MUTED)).child("値は要りません")
            } else {
                let on = gpui::Focusable::focus_handle(st.read(cx), cx).is_focused(window);
                plain_field(st, 28., 13., on)
            };
            let unit = rel_unit(op).map(|t| line(format!("{t}以内")).flex_none().text_color(hex(pal::MUTED)));
            let mut row = Row::new(div().flex().items_center().gap(u(6.)))
                .child(and.text_color(hex(pal::MUTED)).when(n < 2, |d| d.hidden()), None)
                .child(self.mark_pick(i, false, window, cx), None)
                .child(self.mark_pick(i, true, window, cx), None)
                .child(field.flex_1().min_w_0(), Some(name));
            if let Some(t) = unit {
                row = row.child(t, None);
            }
            if n > 1 {
                let id = probe::id("mk-cx", Some(&i.to_string()));
                let x =
                    div().id(id.clone()).flex().flex_none().items_center().justify_center().size(u(24.)).rounded(u(6.)).cursor_pointer();
                let x = x.hover(|s| s.bg(hex(pal::SURFACE_4))).text_color(hex(pal::H_META)).child("×");
                let x = x.tooltip(|w, cx| Tooltip::new("この条件を外します").build(w, cx)).on_click(cx.listener(move |me, _, w, cx| {
                    let mut d = std::mem::take(&mut me.mark.draft);
                    d.conds.remove(i);
                    me.set_draft(d, w, cx);
                }));
                row = row.child(x, Some(id));
            }
            b = b.child(row.done(), None);
        }
        if n < lm::CONDS {
            let add = link_btn("＋ 条件を足す（かつ）").id("mk-add").on_click(cx.listener(|me, _, _, cx| {
                // 続けて同じ列の範囲（以上・以下）を作ることが多いので、列は前の条件と同じにする
                let last = me.mark.draft.conds.last().and_then(|f| f["column"].as_str()).unwrap_or("").to_string();
                me.mark.draft.conds.push(blank(&last));
                me.mark_count(cx);
            }));
            b = b.child(Row::new(div().flex().pl(u(if n > 1 { 34. } else { 0. }))).child(add, Some("mk-add".into())).done(), None);
        }
        let word = |t: &'static str| line(t).flex_none().text_size(u(12.)).font_weight(FontWeight::BOLD).text_color(hex(pal::H_META));
        let tone = self.draft_tone();
        let look = &TONES[tone];
        let tones = self.tones(
            "mk-dtone",
            tone,
            |me, k, cx| {
                me.mark.draft.tone = Some(k);
                cx.notify();
            },
            cx,
        );
        let to = self.target(
            "mk-dto",
            d.row,
            |me, row, cx| {
                me.mark.draft.row = row;
                cx.notify();
            },
            cx,
        );
        // 決める前に、当たる行の数を、その色の見た目で
        let hits = match self.draft_hits() {
            Some(0) => Some(line("当たる行がありません").text_color(hex(pal::WARN_INK))),
            Some(n) => {
                let t = line(format!("{}件に付きます", num(n as f64))).px(u(8.)).py(u(2.)).rounded(u(5.));
                Some(t.bg(hex(look.bg)).text_color(hex(look.ink)).font_weight(FontWeight::BOLD))
            }
            None if lm::ready(&d.conds).is_empty() => Some(line("列と値を決めると、当たる行を数えます").text_color(hex(pal::MUTED))),
            None => Some(line("数えています").text_color(hex(pal::MUTED))),
        };
        let go = if edit { "この条件に直す" } else { "色を付ける" };
        let go = if self.mark_ok() {
            primary_btn(go).id("mk-go").cursor_pointer().on_click(cx.listener(|me, _, w, cx| me.mark_make(w, cx)))
        } else {
            let tip = if full {
                "1 つの表で 8 組までです。使わない組を × で消すと作れます"
            } else {
                "列と値を決めると付けられます"
            };
            primary_btn_off(go).id("mk-go").tooltip(move |w, cx| Tooltip::new(tip).build(w, cx))
        };
        let foot = Row::new(div().flex().items_center().gap(u(8.)).pt(u(2.)))
            .child(word("色"), None)
            .child(tones, None)
            .child(word("当てる所").ml(u(6.)), None)
            .child(to, None)
            .child(div().flex_1(), None)
            .child(div().text_size(u(12.)).children(hits), None)
            .child(go, Some("mk-go".into()));
        b.child(foot.done(), None).done()
    }

    /// 「色付け」の面（ボタンの下に、右の端を表の右の端にそろえて。色を付けた列をなるべく覆わない）。
    fn mark_box(&self, rules: &[Rule], window: &Window, cx: &mut Cx) -> Option<Div> {
        if !self.mark.open {
            return None;
        }
        let close = cx.listener(|me, e: &MouseDownEvent, _, cx| {
            // 選びの並びは面の外まで伸びる。並びが開いている間に押した所は、並びの方が受ける
            if me.mark.sel.is_none() && !pressed("llMarkBtn", e, cx) {
                (me.mark.open, me.mark.sel) = (false, None);
                cx.notify();
            }
        });
        let note = if rules.len() > 1 {
            "重なった所は、上の組の色になります"
        } else {
            "行は絞らず、条件に当たった所に色を付けます"
        };
        let head = div().flex().items_baseline().gap(u(10.)).child(line("色付け").text_size(u(14.)).font_weight(FontWeight::EXTRA_BOLD));
        let head = head.child(line(note).text_size(u(12.)).text_color(hex(pal::MUTED)));
        let list = div().flex().flex_col().children(rules.iter().enumerate().map(|(i, r)| self.mark_line(i, r, cx)));
        let body = pop_box(POP).child(head).when(!rules.is_empty(), |d| d.child(list));
        let body = body.child(self.mark_form(rules.len() >= lm::MAX, window, cx)).id("ll-marks").occlude().on_mouse_down_out(close);
        let at = anchored().position_mode(gpui::AnchoredPositionMode::Local).anchor(gpui::Anchor::TopRight);
        // 窓の外まで右へ送ると、窓の端から間を空けた所で止まる
        let at = deferred(at.snap_to_window_with_margin(u(28.)).child(body)).with_priority(2);
        Some(div().absolute().right(u(-2000.)).bottom(u(-4.)).size_0().child(at))
    }

    /// 凡例の帯（色付けの組がある間だけ、表のすぐ上に。押すと、その色を消す／付ける）。
    pub(super) fn mark_band(&self, room: f32, window: &Window, cx: &mut Cx) -> Option<Div> {
        let (rules, seen) = (self.marks(), self.mark_seen());
        if rules.is_empty() {
            return None;
        }
        let count = |s: &Seen| match (s.missing, s.count) {
            (true, _) => "この表に無い列".to_string(),
            _ if !s.on => "消しています".to_string(),
            (_, Some(n)) if s.under => format!("{}件・{UNDER}", num(n as f64)),
            (_, Some(n)) => format!("{}件", num(n as f64)),
            _ => String::new(),
        };
        let wide = |(r, s): (&Rule, &Seen)| {
            (text_w(window, &r.brief(), 12.5, true) + text_w(window, &count(s), 12., false) + 50.).ceil().min(CHIP)
        };
        let widths: Vec<f32> = rules.iter().zip(&seen).map(wide).collect();
        let n = lc::fit(&widths, GAP, room - 160.);
        let word = line("色付け").flex_none().w(u(46.)).text_size(u(12.5)).font_weight(FontWeight::EXTRA_BOLD).text_color(hex(pal::H_META));
        let mut d = Row::new(div().flex().flex_none().items_center().gap(u(GAP)).h(u(BAND - 6.)).mb(u(6.)).px(u(10.)).rounded(u(8.)));
        d = d.child(word, None);
        for (i, ((r, s), w)) in rules.iter().zip(&seen).zip(&widths).take(n).enumerate() {
            let t = &TONES[r.tone];
            let (bg, ink, bar) = if r.on { (t.bg, t.ink, t.bar) } else { (OFF.0, OFF.1, 0xc3ccd5) };
            let id = probe::id("mk-chip", Some(&i.to_string()));
            let own = r.id.clone();
            let tip = format!(
                "{}（{}・{}）\n{}",
                s.words,
                if r.row { "行全体" } else { "条件の列のセル" },
                t.means,
                match (r.on, s.under) {
                    (false, _) => "消しています。押すと色を付けます",
                    (_, true) => "上の組の色に隠れています。「色付け ▾」の ↑ で上へ動かすと出ます\n押すと色を消します（組は残ります）",
                    _ => "押すと色を消します（組は残ります）",
                }
            );
            // 消す／付けるで要素の名を替え、出ている説明を古いまま残さない
            let own_id = probe::id(if r.on { "mk-chip" } else { "mk-chip-off" }, Some(&i.to_string()));
            let c = div().id(own_id).flex().flex_none().items_center().gap(u(6.)).h(u(24.)).w(u(*w)).px(u(9.)).rounded(u(999.));
            let c = c.bg(hex(bg)).text_color(hex(ink)).text_size(u(12.5)).border_1().border_color(hex(bg)).cursor_pointer();
            let c = c.hover(move |s| s.border_color(hex(bar))).child(dot(bar, 10.));
            let text = line(r.brief()).flex_1().min_w_0().font_weight(FontWeight::BOLD);
            let c = c.child(text).child(line(count(s)).flex_none().text_size(u(12.)));
            let c = c.tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx));
            d = d.child(c.on_click(cx.listener(move |me, _, _, cx| me.mark_with(&own, |r| r.on = !r.on, cx))), Some(id));
        }
        if n < rules.len() {
            let more = link_btn(format!("ほか {}", rules.len() - n)).id("mk-more");
            d = d.child(more.on_click(cx.listener(|me, _, w, cx| me.mark_open("", w, cx))), Some("mk-more".into()));
        }
        let add = ghost_btn("＋ 色を足す").id("mk-plus").h(u(24.)).px(u(9.)).border_dashed().text_size(u(12.));
        let add = add.on_click(cx.listener(|me, _, w, cx| me.mark_open("", w, cx)));
        Some(d.child(add, Some("mk-plus".into())).done().bg(hex(pal::SURFACE_3)).border_1().border_color(hex(pal::LINE_SOFT)))
    }

    /// 凡例の帯が表から取る高さ。
    pub(super) fn mark_takes(&self) -> f32 {
        if self.marks().is_empty() {
            0.
        } else {
            BAND
        }
    }

    /// 色を付けた行の左の印。
    pub(super) fn mark_bar(p: &Paint) -> Option<AnyElement> {
        p.row.map(|t: &Tone| div().absolute().top_0().bottom_0().left_0().w(u(4.)).bg(hex(t.bar)).into_any_element())
    }
}

//! 作業実績の「作業でまとめる」（段 G5-2）: 検索の段の右の端の切り替え（まとめない｜日ごと｜日＋直ごと）と、一覧の右の日・直ごとの
//! ロット数の表と、分割したロットの「＋n」。決まりは `model::work`・行の並びは `model::arrange` の Shape::works。

use super::list::{Ev, ListView};
use super::pvparts::{seg_box, seg_btn};
use crate::api::api;
use crate::memo;
use crate::model::arrange::Entry;
use crate::model::listcond::Chip;
use crate::model::tabs;
use crate::model::work::{self, Cell, Conf, Head, Kind, Line, Pick, Work, BASIS, MODES, TEMPLATE};
use crate::probe::{self, Row};
use crate::theme::{pal, u, zoom, zoomed};
use crate::widgets::{
    alpha, checkbox, drop_right, ghost_btn, hex, line, link_btn, long_list, primary_btn, rows_high, select_box, select_list, select_opt,
    text_w,
};
use gpui::prelude::*;
use gpui::{div, AnyElement, Context, Div, FontWeight, MouseDownEvent, ScrollHandle, UniformListScrollHandle, Window};
use gpui_component::scroll::{Scrollbar, ScrollbarMode};
use gpui_component::tooltip::Tooltip;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::rc::Rc;

type Cx<'a> = Context<'a, ListView>;

/// 条件の並びで、押した日・直の札を見分ける名（列の名と重ならない）
pub(super) const PICK: &str = "@workpick";
/// 欄の幅の下限と上限・一覧との間・欄の中の余白
const WIDTH: (f32, f32) = (300., 450.);
const GAP: f32 = 10.;
const PAD: f32 = 10.;
/// 表の行の高さ（合計する列があるときは 2 段）と、送りの棒の幅
const ROW: (f32, f32) = (26., 36.);
const ROLL: f32 = 10.;
/// 「＋n」の札の分だけ、ロット番号の列を広げる
const PLUS: f32 = 38.;
/// 直の色（上の帯・字）。昼から夜へ: 空色・琥珀・藍
const TONES: [(u32, u32); 6] =
    [(0x8cc3ec, 0x1f5f99), (0xf0bf6a, 0x8a5400), (0x9a90dc, 0x4a3fa0), (0x8fd0a8, 0x22704a), (0xeda3b5, 0x9a2f4c), (0xb6c2cc, 0x4a5a68)];
/// 直の外・時刻なしの帯・合計の字・押した所の地・0 件の日の地と字・合計の行の地・開いた分割の線
const NO_TONE: u32 = 0xc4ccd3;
const SUM_INK: u32 = 0x6f4a0f;
const PICKED: u32 = 0xd9efec;
const EMPTY: (u32, u32) = (0xf7f9fb, 0x66737f);
const SUMS: u32 = 0xeef6f5;
const SPLIT: u32 = 0x7fa8d1;

/// 開いている選びの並び。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Pop {
    Total,
    Start,
}

impl Pop {
    fn id(self) -> &'static str {
        match self {
            Pop::Total => "wk-total",
            Pop::Start => "wk-start",
        }
    }
}

#[derive(Default)]
pub(super) struct Works {
    /// 届いた答え（1 ページ目の work）
    pub(super) d: Value,
    /// 押した日・直（範囲ごと。閉じるまで）
    pick: HashMap<String, Pick>,
    /// 開いた作業の鍵
    pub(super) open: HashSet<String>,
    /// 右の欄に見せる値と、列の幅
    pane: Option<Rc<(work::Vm, Vec<f32>)>>,
    pop: Option<Pop>,
    roll: UniformListScrollHandle,
    pop_roll: ScrollHandle,
}

/// 評価関数に見せる値。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Vm {
    pub mode: String,
    /// 見えている行の、一覧の行の番号（まとめているときだけ）
    pub at: Vec<usize>,
    /// 見えている行の「＋n」（一覧の行・ほかの行の数・開いているか）
    pub plus: Vec<(usize, usize, bool)>,
    pub pane: Option<work::Vm>,
}

fn small(t: impl Into<gpui::SharedString>) -> Div {
    div().text_size(u(11.5)).line_height(u(17.)).text_color(hex(pal::MUTED)).child(t.into())
}

impl ListView {
    pub(super) fn work_conf(&self) -> Conf {
        Conf::load(&tabs::memo(&self.ui_state, work::KEY), &self.scope())
    }

    fn work_keep(&mut self, c: &Conf, cx: &mut Cx) {
        let all = c.keep(&tabs::memo(&self.ui_state, work::KEY), &self.scope());
        memo::set(cx, &mut self.ui_state, work::KEY, &all);
    }

    /// 作業でまとめているか（覚えの上。作業開始の列が見つからなければ、行はまとまらない）。
    pub(super) fn works_on(&self) -> bool {
        self.src.is_work() && self.work_conf().on()
    }

    /// まとめている作業開始の列と、新しい順か（答えが着くまで・列が見つからないときは None）。
    pub(super) fn work_order(&self) -> Option<(String, bool)> {
        let c = self.work.d["column"].as_str().filter(|c| !c.is_empty())?;
        self.works_on().then(|| (c.to_string(), self.work_conf().desc()))
    }

    pub(super) fn work_pick(&self) -> Option<&Pick> {
        self.work.pick.get(&self.scope()).filter(|_| self.works_on())
    }

    pub(super) fn work_view(&self) -> Option<WorkOwned<'_>> {
        self.work.d.is_object().then(|| WorkOwned { c: self.work_conf(), d: &self.work.d, pick: self.work_pick() })
    }

    /// 一覧の問い合わせに足す物。
    pub(super) fn work_sent(&self) -> Vec<(&'static str, String)> {
        if !self.src.is_work() {
            return Vec::new();
        }
        self.work_conf().sent(self.work_pick(), &chrono::Local::now().format("%Y-%m-%d").to_string())
    }

    /// 集計表・スライサーの問い合わせに足す物。
    pub(super) fn work_beside(&self) -> Vec<(&'static str, String)> {
        if self.src.is_work() {
            self.work_conf().beside()
        } else {
            Vec::new()
        }
    }

    /// 答えが着いた・押した所が替わった: 右の欄に見せる値を作り直す。
    pub(super) fn work_fresh(&mut self) {
        let pane = self.work_view().filter(|_| self.works_on()).map(|w| {
            let v = w.view().vm(&self.label_of());
            let ws = widths(&v);
            Rc::new((v, ws))
        });
        self.work.pane = pane;
    }

    /// 一覧の右で、欄が使う幅（間も）。
    pub(super) fn work_takes(&self) -> f32 {
        if !self.works_on() || self.pivoting() {
            return 0.;
        }
        self.work.pane.as_ref().map_or(WIDTH.0, |p| wide(&p.1)) + GAP
    }

    /// 件数の字（まとめている間は、ロット数〈行の数〉）。
    pub(super) fn work_count(&self) -> Option<String> {
        let num = |n: usize| crate::model::fmt::num(n as f64);
        self.work_order().map(|_| format!("全 {}ロット（{}行）", num(self.group.shape.bands()), num(self.pages.count)))
    }

    pub(super) fn work_chip(&self) -> Option<Chip> {
        let words = self.work_view()?.view().pick_text(self.work_pick()?);
        let label = if self.work_conf().by_shift() { "日・直" } else { "日" };
        Some(Chip { column: PICK.into(), label: label.into(), words, locked: false })
    }

    /// 押した日・直を外す（読み直しは、呼ぶ側）。
    pub(super) fn work_drop(&mut self) {
        let scope = self.scope();
        self.work.pick.remove(&scope);
    }

    pub(super) fn work_unpick(&mut self, cx: &mut Cx) {
        self.work_drop();
        self.reload(cx);
    }

    /// 保存した見方を当てる。
    pub(super) fn work_wear(&mut self, v: &Value, cx: &mut Cx) {
        let c = self.work_conf().wear(v);
        self.work_keep(&c, cx);
        self.work_drop();
    }

    /// 形を替えて読み直す（まとめ方・数え方・作業開始の列を替えたら、押した日・直は外す）。
    fn work_choose(&mut self, k: &str, v: Value, cx: &mut Cx) {
        self.work.pop = None;
        let mut c = self.work_conf();
        c.set(k, v);
        self.work_keep(&c, cx);
        if matches!(k, "mode" | "basis" | "start") {
            self.work_drop();
        }
        self.reload(cx);
        cx.notify();
    }

    fn work_press(&mut self, p: Pick, cx: &mut Cx) {
        let scope = self.scope();
        if self.work.pick.get(&scope) == Some(&p) {
            self.work.pick.remove(&scope);
        } else {
            self.work.pick.insert(scope, p);
        }
        self.work_fresh();
        self.reload(cx);
        cx.notify();
    }

    /// 見出しの作業開始の列を押した: 新しい順と古い順を入れ替える。
    pub(super) fn turn_work(&mut self, column: &str, cx: &mut Cx) -> bool {
        let Some((_, desc)) = self.work_order().filter(|o| o.0 == column) else { return false };
        self.work_choose("order", json!(if desc { "asc" } else { "desc" }), cx);
        true
    }

    /// 開いている選びの並びを閉じる。
    pub(super) fn work_esc(&mut self, cx: &mut Cx) -> bool {
        let open = self.work.pop.take().is_some();
        if open {
            cx.notify();
        }
        open
    }

    // ---- 分割したロット ----

    pub(super) fn work_width(&self, c: &str) -> f32 {
        if c == self.lot && self.group.shape.has_split() {
            PLUS
        } else if self.work.d["column"] == c && self.works_on() {
            // 見出しの並びの印（▼）の分
            14.
        } else {
            0.
        }
    }

    /// 分割したロットの先頭の行の「＋n」（ロット番号の列。隠していれば 1 列目）。
    pub(super) fn work_plus(&self, c: &str, e: &Entry, cx: &mut Cx) -> Option<Div> {
        let (n, open) = self.group.shape.split(e)?;
        let host = self.cols.iter().find(|x| x.key == self.lot).or(self.cols.first())?;
        if host.key != c {
            return None;
        }
        let row = e.row;
        let tip = if open {
            "分割したロットの行を畳みます".to_string()
        } else {
            format!("作業開始が同じ行（分割したロット）がほかに {n} 行あります。押すと下に開きます")
        };
        let (ink, bg) = if open { (pal::ON_FILL, pal::INFO_INK) } else { (pal::INFO_INK, pal::INFO_SOFT) };
        let b = div().id(("ll-plus", row)).flex().items_center().h(u(18.)).px(u(6.)).rounded(u(6.)).border_1().cursor_pointer();
        let b = b.border_color(hex(if open { pal::INFO_INK } else { 0xc5d7ea })).bg(hex(bg)).text_color(hex(ink));
        let b = b.text_size(u(11.5)).font_weight(FontWeight::EXTRA_BOLD).hover(|s| s.border_color(hex(pal::INFO_INK)));
        let b = b.child(format!("{}{n}", if open { "－" } else { "＋" })).tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx));
        let b = b.on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation());
        let b = b.on_click(cx.listener(move |me, _, _, cx| {
            cx.stop_propagation();
            me.work_open(row, cx);
        }));
        let d = Row::new(div().flex().flex_none().ml(u(6.)));
        Some(d.child(b, Some(probe::id("ll-plus", Some(&row.to_string())))).done())
    }

    /// 開いた作業の行の左の線（どこまでが 1 ロットか）。
    pub(super) fn work_line(&self, e: &Entry) -> Option<Div> {
        let s = &self.group.shape;
        let on = s.sub(e) || s.split(e).is_some_and(|x| x.1);
        on.then(|| div().absolute().top_0().bottom_0().left_0().w(u(3.)).bg(hex(SPLIT)))
    }

    fn work_open(&mut self, row: usize, cx: &mut Cx) {
        let Some(k) = self.group.shape.work_key(row).map(str::to_string) else { return };
        if !self.work.open.remove(&k) {
            self.work.open.insert(k);
        }
        self.group_shape();
        cx.notify();
    }

    pub(super) fn work_vm(&self, seen: &Range<usize>) -> Option<Vm> {
        if !self.src.is_work() {
            return None;
        }
        let s = &self.group.shape;
        let plus = |i: usize| {
            let e = s.entry(i);
            s.split(&e).map(|(n, open)| (e.row, n, open))
        };
        let on = self.work_order().is_some();
        Some(Vm {
            mode: self.work_conf().get("mode").into(),
            at: seen.clone().filter(|_| on).map(|i| s.entry(i).row).collect(),
            plus: seen.clone().filter(|_| on).filter_map(plus).collect(),
            pane: self.work.pane.as_ref().map(|p| p.0.clone()),
        })
    }

    // ---- 切り替え ----

    pub(super) fn work_switch_w(&self, window: &Window) -> f32 {
        if !self.src.is_work() || self.pivoting() {
            return 0.;
        }
        MODES.iter().map(|m| text_w(window, m.1, 12.5, true) + 23.).sum::<f32>() + 12.
    }

    pub(super) fn work_switch(&self, cx: &mut Cx) -> Option<Div> {
        if !self.src.is_work() || self.pivoting() {
            return None;
        }
        let c = self.work_conf();
        let mut d = Row::new(div().flex().flex_none().rounded(u(7.)).border_1().border_color(hex(pal::LINE)));
        for (k, m) in MODES.iter().enumerate() {
            let on = c.get("mode") == m.0;
            let b = div().id(("wk-mode", k)).flex().items_center().h(u(26.)).px(u(11.)).text_size(u(12.5)).cursor_pointer();
            let b = b.when(k > 0, |d| d.border_l_1().border_color(hex(pal::LINE)));
            let b = b.when(k == 0, |d| d.rounded_l(u(6.))).when(k + 1 == MODES.len(), |d| d.rounded_r(u(6.)));
            let b = if on {
                b.bg(hex(pal::H_XFER)).text_color(hex(pal::ON_FILL)).font_weight(FontWeight::BOLD)
            } else {
                b.bg(hex(pal::SURFACE)).text_color(hex(pal::MUTED)).hover(|s| s.bg(hex(pal::SURFACE_4)).text_color(hex(pal::INK)))
            };
            let b = b.child(m.1).tooltip(move |w, cx| Tooltip::new(m.2).build(w, cx));
            let b = b.on_click(cx.listener(move |me, _, _, cx| {
                if me.work_conf().get("mode") != m.0 {
                    me.work_choose("mode", json!(m.0), cx);
                }
            }));
            d = d.child(b, Some(probe::id("wk-mode", Some(m.0))));
        }
        Some(d.done())
    }

    // ---- 右の欄 ----

    /// 一覧（スライサーを含む）の右に、日・直ごとのロット数を置く。
    pub(super) fn with_work(&self, table: AnyElement, high: f32, window: &Window, cx: &mut Cx) -> AnyElement {
        if self.work_takes() == 0. {
            return table;
        }
        let win = window.viewport_size();
        let (w, h) = self.slicer_room((win.width.as_f32(), win.height.as_f32()));
        let high = high + self.slicer_takes(w, h).1;
        div().flex().gap(u(GAP)).child(table).child(self.work_pane(high, window, cx)).into_any_element()
    }

    fn work_pane(&self, high: f32, window: &Window, cx: &mut Cx) -> AnyElement {
        let d = div().flex().flex_col().flex_none().gap(u(8.)).p(u(PAD)).h(u(high)).rounded(u(8.)).border_1().border_color(hex(pal::LINE));
        let d = d.bg(hex(pal::SURFACE_2)).text_size(u(13.)).text_color(hex(pal::INK));
        let Some(p) = self.work.pane.clone() else {
            return d.w(u(WIDTH.0)).child(small("数えています…")).into_any_element();
        };
        let v = &p.0;
        let d = d.w(u(wide(&p.1)));
        let title = line(v.title.clone()).text_size(u(13.5)).font_weight(FontWeight::EXTRA_BOLD);
        if v.lost {
            let b = |t: &'static str| div().font_weight(FontWeight::BOLD).child(t);
            let say = ask_box().child(b("作業開始の列が見つかりません。"));
            let say = say.child("同じ作業と見る日時の列（例: BOX実績_作業開始_日付）を選んでください。");
            return d.child(title).child(say).child(self.work_pick_col(v, Pop::Start, window, cx)).into_any_element();
        }
        let named = |b: AnyElement, id: &'static str| Row::new(div().flex().flex_none()).child(b, Some(id.into())).done();
        let word = if v.desc { "新しい順 ▼" } else { "古い順 ▲" };
        // 押した直後も読める字（いまの並びはボタンの字が言う）
        let tip = "作業開始の新しい順と古い順を入れ替えます（一覧と表の両方）";
        let order = ghost_btn(word).id("wk-order").h(u(24.)).px(u(8.)).text_size(u(12.)).cursor_pointer();
        let order = order.tooltip(move |w, cx| Tooltip::new(tip).build(w, cx));
        let turn = json!(if v.desc { "asc" } else { "desc" });
        let order = order.on_click(cx.listener(move |me, _, _, cx| me.work_choose("order", turn.clone(), cx)));
        let name = (!v.sum.is_empty())
            .then(|| line(format!("・{}の合計", v.sum)).text_size(u(12.)).font_weight(FontWeight::SEMIBOLD).text_color(hex(SUM_INK)));
        let head = div().flex().items_center().gap(u(4.)).child(title.flex_none()).children(name).child(div().flex_1());
        let d = d.child(head.child(named(order.into_any_element(), "wk-order"))).child(small(v.sub.clone()));
        d.children(self.work_meta(v, cx))
            .child(self.work_pick_col(v, Pop::Total, window, cx))
            .children(v.ask.map(|can| self.work_ask(can, cx)))
            .children(v.notes.iter().map(|t| note_box().child(t.clone())))
            .child(self.work_zero(v, cx))
            .child(self.work_table(&p, window, cx))
            .child(self.work_pick_col(v, Pop::Start, window, cx))
            .into_any_element()
    }

    /// 勤務体系の名と、日付の数え方。
    fn work_meta(&self, v: &work::Vm, cx: &mut Cx) -> Option<Div> {
        if v.pattern.is_empty() && v.cal.is_none() {
            return None;
        }
        let name = (!v.pattern.is_empty()).then(|| {
            let name = div().text_color(hex(pal::INK)).font_weight(FontWeight::BOLD).min_w_0().child(line(v.pattern.clone()));
            let d = div().id("wk-pattern").flex().min_w_0().child("直: ").child(name);
            d.tooltip(|w, cx| Tooltip::new("この設備で使う勤務体系（マスタ管理の「勤務体系」）").build(w, cx))
        });
        let seg = v.cal.map(|cal| {
            let mut d = Row::new(seg_box());
            for (k, b) in BASIS.iter().enumerate() {
                let on = cal == (b.0 == "cal");
                // 選んだ色は、まとめ方の切り替えと同じ緑
                let c = seg_btn(b.1, on, k, BASIS.len()).when(on, |d| d.bg(hex(pal::H_XFER)).font_weight(FontWeight::BOLD));
                let c = c.id(("wk-basis", k)).cursor_pointer();
                let c = c.tooltip(move |w, cx| Tooltip::new(b.2).build(w, cx));
                let c = c.on_click(cx.listener(move |me, _, _, cx| me.work_choose("basis", json!(b.0), cx)));
                d = d.child(c, Some(probe::id("wk-basis", Some(b.0))));
            }
            d.done()
        });
        let d = div().flex().items_center().justify_between().gap(u(8.)).text_size(u(12.)).text_color(hex(pal::MUTED));
        Some(d.children(name).children(seg))
    }

    /// 直の時間帯が決まっていない。
    fn work_ask(&self, can: bool, cx: &mut Cx) -> Div {
        let b = div().font_weight(FontWeight::BOLD).child("直の時間帯（勤務体系）がまだ決まっていません。");
        let d = ask_box().child(b).child("日ごとの数だけを出しています。");
        if !can {
            return d.child(small("マスタ管理の「勤務体系」で、マスタを書ける人が決めます。"));
        }
        let put = primary_btn(format!("{TEMPLATE}を全設備に当てる")).id("wk-template").h(u(28.)).cursor_pointer();
        let put = put.on_click(cx.listener(|me, _, _, cx| me.work_template(cx)));
        let more = link_btn("ほかの勤務体系を決める…").id("wk-shifts").cursor_pointer();
        let more = more.on_click(cx.listener(|_, _, _, cx| cx.emit(Ev::Master(crate::model::master::Tab::Shifts))));
        let acts = Row::new(div().flex().items_center().gap(u(12.)).mt(u(6.)));
        d.child(acts.child(put, Some("wk-template".into())).child(more, Some("wk-shifts".into())).done())
    }

    fn work_template(&mut self, cx: &mut Cx) {
        const PATH: &str = "/api/masters/shifts";
        let (api, hold) = (api(cx), api(cx).hold());
        let read = api.send_keep(cx, "GET", PATH, String::new(), Value::Null);
        cx.spawn(async move |this, cx| {
            let _hold = hold;
            let one = |d: Value| d["templates"].as_array().into_iter().flatten().find(|x| x["label"] == TEMPLATE).cloned();
            let said = match read.await.ok().and_then(one) {
                None => Err("テンプレートを読めませんでした".to_string()),
                Some(t) => {
                    let body = json!({"name": t["label"], "segments": t["segments"]});
                    let sent = cx.update(|cx| api.send(cx, "POST", PATH, String::new(), body));
                    sent.await.map_err(|e| format!("勤務体系を置けませんでした: {e}"))
                }
            };
            let _ = this.update(cx, |me, cx| {
                me.tell(
                    match &said {
                        Ok(_) => format!("{TEMPLATE}を全設備に当てました（マスタ管理の「勤務体系」で直せます）"),
                        Err(e) => e.clone(),
                    },
                    cx,
                );
                if said.is_ok() {
                    me.reload(cx);
                }
            });
        })
        .detach();
    }

    fn work_zero(&self, v: &work::Vm, cx: &mut Cx) -> Div {
        let (on, n) = (v.zero, v.filled);
        let tip = "作業の無い日（0 件の日）も、最初の日から今日まで行を出します。外すと、作業のあった日だけにします";
        let b = div().id("wk-zero").flex().items_center().gap(u(6.)).text_size(u(12.)).cursor_pointer().child(checkbox(on, false, false));
        let b = b.child("0 件の日も出す").children((on && n > 0).then(|| small(format!("{} 日", crate::model::fmt::num(n as f64)))));
        let b = b.tooltip(move |w, cx| Tooltip::new(tip).build(w, cx));
        let b = b.on_click(cx.listener(move |me, _, _, cx| me.work_choose("zero", json!(!on), cx)));
        Row::new(div().flex().flex_none()).child(b, Some("wk-zero".into())).done()
    }

    /// 列を選ぶ段（合計する列・作業開始の列）。
    fn work_pick_col(&self, v: &work::Vm, which: Pop, window: &Window, cx: &mut Cx) -> Div {
        let (word, now, all) = match which {
            Pop::Total => {
                let none = std::iter::once((String::new(), "（ロット数だけ）".to_string()));
                ("合計する列", v.total.0.clone(), none.chain(v.total.1.iter().cloned()).collect::<Vec<_>>())
            }
            Pop::Start => ("作業開始の列", v.start.0.clone(), v.start.1.iter().map(|c| (c.clone(), c.clone())).collect()),
        };
        let shown = all.iter().find(|x| x.0 == now).map_or("選んでください…", |x| &x.1).to_string();
        let tip = match which {
            Pop::Total => "選んだ数の列を足して、ロット数と並べて出します（分割したロットも 1 行ずつ足します）".to_string(),
            Pop::Start => {
                let time = if v.time.is_empty() { String::new() } else { format!("\n時刻は「{}」から読みます", v.time) };
                format!("この列の値が同じ行を 1 作業（1 ロット）と数えます。日・直もこの列の日時で決めます{time}")
            }
        };
        let (open, id) = (self.work.pop == Some(which), which.id());
        let b = select_box(shown, open).id(id).w_full().h(u(26.)).text_size(u(12.)).cursor_pointer();
        let b = b.when(!open, |d| d.tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx)));
        let b = b.on_click(cx.listener(move |me, _, _, cx| {
            me.work.pop = if me.work.pop == Some(which) { None } else { Some(which) };
            cx.notify();
        }));
        let mut field = Row::new(div().relative().flex().flex_1().min_w_0()).child(b, Some(id.into())).done();
        if open {
            let high = rows_high(window, crate::theme::head_h(), 40.).min(26. * 12.);
            let mut l = Row::new(div().flex().flex_col());
            // いちばん長い列の名が入る幅（選んだ行の太い字・✓・余白・送りの棒の分も）
            let wide = all.iter().map(|x| text_w(window, &x.1, 13., true)).fold(150., f32::max) + 62.;
            for (k, (c, t)) in all.into_iter().enumerate() {
                let o = select_opt(t, c == now).id(("wk-opt", k)).cursor_pointer();
                let name = probe::id("wk-opt", Some(&c));
                let o = o.on_click(cx.listener(move |me, _, _, cx| {
                    let k = if which == Pop::Total { "total" } else { "start" };
                    me.work_choose(k, json!(c), cx)
                }));
                l = l.child(o, Some(name));
            }
            let me = cx.entity();
            let out = move |e: &MouseDownEvent, _: &mut Window, cx: &mut gpui::App| {
                me.update(cx, |me, cx| {
                    if !super::listcond::pressed(id, e, cx) {
                        me.work_esc(cx);
                    }
                })
            };
            let l = long_list(div().id("wk-opts").child(l.done()), &self.work.pop_roll, high);
            let list = select_list().occlude().w(u(wide.min(460.))).child(l).on_mouse_down_out(out);
            field = field.child(div().absolute().right_0().bottom_0().size_0().child(drop_right(26., list, 3)));
        }
        let d = div().flex().flex_none().items_center().gap(u(6.)).text_size(u(12.)).text_color(hex(pal::MUTED));
        d.child(div().flex_none().w(u(76.)).child(word)).child(field)
    }

    // ---- 表 ----

    fn work_table(&self, p: &Rc<(work::Vm, Vec<f32>)>, window: &Window, cx: &mut Cx) -> Div {
        let (v, ws) = (&p.0, &p.1);
        let full = wide(ws) - 2. * PAD - 2.;
        let high = row_h(v);
        let mut head =
            div().flex().flex_none().bg(hex(pal::SURFACE_4)).h(u(if v.heads.iter().any(|h| h.kind == Kind::Sum) { 36. } else { 28. }));
        for (k, (h, w)) in v.heads.iter().zip(ws).enumerate() {
            head = head.child(head_cell(k, h).w(u(*w)));
        }
        let mut sums = div().flex().flex_none().h(u(high)).bg(hex(SUMS)).border_b_1().border_color(hex(pal::LINE));
        for (k, ((c, h), w)) in v.sums.iter().zip(&v.heads).zip(ws).enumerate() {
            let (tip, two) = (c.tip.clone(), c.small.clone());
            let day = h.kind == Kind::Day;
            let ink = if h.kind == Kind::Sum { SUM_INK } else { pal::LL_TEAL_DARK };
            let d = div().id(("wk-sum", k)).flex().items_center().w(u(*w)).h_full().px(u(6.)).text_color(hex(ink));
            let d = d
                .font_weight(FontWeight::EXTRA_BOLD)
                .when(!tip.is_empty(), |d| d.tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx)));
            sums = sums.child(if day {
                let days = div().text_size(u(11.5)).font_weight(FontWeight::MEDIUM).text_color(hex(pal::MUTED)).child(two);
                d.gap(u(4.)).child(c.text.clone()).child(days)
            } else {
                d.justify_end().child(stack(&c.text, &two))
            });
        }
        let z = zoom();
        let all = p.clone();
        let rows = cx.processor(move |me: &mut ListView, r: Range<usize>, _: &mut Window, cx: &mut Cx| {
            zoomed(z, || r.map(|i| me.work_row(&all.0, &all.1, i, cx)).collect::<Vec<_>>())
        });
        let list = gpui::uniform_list("wk-days", v.lines.len(), rows).size_full().track_scroll(&self.work.roll);
        let base = self.work.roll.0.borrow().base_handle.clone();
        let bar = Scrollbar::vertical(&base).id("wk-roll").mode(ScrollbarMode::Always).styles(|s| {
            s.track(|t| t.width(u(ROLL)).bg(hex(pal::SURFACE_4)).border_color(hex(pal::SURFACE_4)))
                .thumb(|t| t.width(u(6.)).bg(hex(pal::FAINT)))
                .thumb_hover(|t| t.width(u(6.)).bg(hex(pal::MUTED)))
                .thumb_active(|t| t.width(u(6.)).bg(hex(pal::MUTED)))
        });
        let _ = window;
        let body = div().relative().flex_1().min_h_0().child(list).child(div().absolute().inset_0().child(bar));
        let d = div().flex().flex_col().flex_1().min_h(u(4. * high)).w(u(full + 2.)).overflow_hidden().rounded(u(7.)).border_1();
        let d = d.border_color(hex(pal::LINE)).bg(hex(pal::SURFACE)).child(head).child(sums);
        if v.lines.is_empty() {
            return d.child(div().p(u(12.)).text_color(hex(pal::MUTED)).child("この条件に当たる作業がありません"));
        }
        d.child(body)
    }

    fn work_row(&self, v: &work::Vm, ws: &[f32], i: usize, cx: &mut Cx) -> AnyElement {
        let l: &Line = &v.lines[i];
        let mut d =
            Row::new(div().flex().h(u(row_h(v))).border_b_1().border_color(hex(pal::LINE_SOFT)).when(l.empty, |d| d.bg(hex(EMPTY.0))));
        for (k, ((c, h), w)) in l.cells.iter().zip(&v.heads).zip(ws).enumerate() {
            let day = if l.day.is_empty() { "-" } else { &l.day };
            let name = c.shift.map_or(day.to_string(), |s| format!("{day}|{s}"));
            let e = day_cell(i, k, c, h.kind, l).w(u(*w));
            let p = Pick { day: l.day.clone(), shift: c.shift };
            let e = e.when(c.go, |e| e.cursor_pointer().on_click(cx.listener(move |me, _, _, cx| me.work_press(p.clone(), cx))));
            d = d.child(e, c.go.then(|| probe::id("wk-day", Some(&name))));
        }
        d.done().into_any_element()
    }
}

/// 答えと、その時の覚え（借りる形と持つ形をつなぐ）。
pub(super) struct WorkOwned<'a> {
    c: Conf,
    d: &'a Value,
    pick: Option<&'a Pick>,
}

impl WorkOwned<'_> {
    pub(super) fn view(&self) -> Work<'_> {
        Work { c: &self.c, d: self.d, pick: self.pick }
    }
}

fn note_box() -> Div {
    let d = div().flex().flex_col().flex_none().px(u(9.)).py(u(6.)).rounded(u(7.)).border_1().border_color(hex(pal::LINE));
    d.bg(hex(pal::SURFACE)).text_size(u(12.)).line_height(u(18.))
}

fn ask_box() -> Div {
    note_box().bg(hex(pal::AMBER_PALE)).border_color(hex(pal::AMBER_LINE)).text_color(hex(pal::AMBER_INK))
}

fn row_h(v: &work::Vm) -> f32 {
    if v.sum.is_empty() {
        ROW.0
    } else {
        ROW.1
    }
}

/// 数と、その下に小さく合計。
fn stack(text: &str, small: &str) -> Div {
    let two = div().text_size(u(11.)).line_height(u(13.)).font_weight(FontWeight::SEMIBOLD).text_color(hex(SUM_INK));
    let d = div().flex().flex_col().items_end().child(div().line_height(u(17.)).child(text.to_string()));
    d.children((!small.is_empty()).then(|| two.child(small.to_string())))
}

fn head_cell(k: usize, h: &Head) -> gpui::Stateful<Div> {
    let tone = match h.kind {
        Kind::Shift(Some(i)) => Some(TONES[i]),
        Kind::Shift(None) => Some((NO_TONE, pal::MUTED)),
        _ => None,
    };
    let ink = match h.kind {
        Kind::Total => pal::LL_TEAL_DARK,
        Kind::Sum => SUM_INK,
        _ => tone.map_or(pal::MUTED, |t| t.1),
    };
    let day = h.kind == Kind::Day;
    let small = div().text_size(u(11.)).font_weight(FontWeight::MEDIUM).child(h.small.clone());
    let word = line(h.text.clone()).max_w_full();
    let words = match h.kind {
        Kind::Day => div().flex().items_center().child(word).child(small.whitespace_nowrap()),
        _ => div().flex().flex_col().items_end().max_w_full().child(word).children((!h.small.is_empty()).then_some(small)),
    };
    let tip = h.tip.clone();
    let d = div().id(("wk-head", k)).relative().flex().items_center().h_full().px(u(6.)).bg(hex(pal::SURFACE_4)).text_size(u(12.));
    let d = d.font_weight(FontWeight::BOLD).text_color(hex(ink)).line_height(u(15.)).when(!day, |d| d.justify_end()).child(words);
    d.children(tone.map(|t| div().absolute().top_0().left_0().right_0().h(u(3.)).bg(hex(t.0))))
        .when(!tip.is_empty(), |d| d.tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx)))
}

fn day_cell(i: usize, k: usize, c: &Cell, kind: Kind, l: &Line) -> gpui::Stateful<Div> {
    let day = kind == Kind::Day;
    let on = c.on || l.on;
    let ink = match kind {
        _ if l.empty => EMPTY.1,
        _ if c.text == "–" => pal::FAINT,
        Kind::Total => pal::LL_TEAL_DARK,
        Kind::Sum => SUM_INK,
        Kind::Rows => pal::MUTED,
        _ if day && on => pal::LL_TEAL_DARK,
        _ => pal::INK,
    };
    let bold = match kind {
        _ if l.empty => FontWeight::MEDIUM,
        Kind::Total => FontWeight::EXTRA_BOLD,
        Kind::Day | Kind::Sum => FontWeight::BOLD,
        _ => FontWeight::NORMAL,
    };
    let deep = alpha(pal::H_XFER, 0.26 * c.deep);
    let tip = c.tip.clone();
    let d = div().id(("wk-cell", i * 32 + k)).relative().flex().items_center().h_full().px(u(6.)).text_color(hex(ink)).font_weight(bold);
    let d = d.when(!day, |d| d.justify_end()).when(kind == Kind::Total, |d| d.border_l_1().border_color(hex(pal::LINE_SOFT)));
    let d = if on { d.bg(hex(PICKED)) } else { d.bg(deep) };
    let ring = |on: bool| {
        // 指を置いただけの升は、選んだ升と見違えないように細く淡い枠
        let r = div().absolute().inset_0();
        if on {
            r.border_2().border_color(hex(pal::H_XFER))
        } else {
            r.border_1().border_color(gpui::transparent_black()).hover(|s| s.border_color(alpha(pal::H_XFER, 0.55)))
        }
    };
    let d = d.child(stack(&c.text, &c.small)).children((c.go || on).then(|| ring(on)));
    d.when(!tip.is_empty(), |d| d.tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx)))
}

/// 字の幅の見積もり（窓が無くても分かる。半角は 0.6・全角は 1）。
fn guess(t: &str, size: f32) -> f32 {
    t.chars().map(|c| if c.is_ascii() || c == '–' { 0.6 } else { 1. }).sum::<f32>() * size
}

/// 列の幅。中身に合わせ、欄の下限に満たなければ等しく足し、上限を超えたら日の列を残して縮める。
fn widths(v: &work::Vm) -> Vec<f32> {
    let of = |k: usize, h: &Head| {
        let head = match h.kind {
            Kind::Day => guess(&h.text, 12.) + guess(&h.small, 11.),
            _ => guess(&h.text, 12.).min(90.),
        };
        let cell = |c: &Cell| guess(&c.text, 13.).max(guess(&c.small, 11.));
        let sums = &v.sums[k];
        let sum = if h.kind == Kind::Day { guess(&sums.text, 13.) + guess(&sums.small, 11.5) + 4. } else { cell(sums) };
        (v.lines.iter().map(|l| cell(&l.cells[k])).fold(head.max(sum), f32::max) + 13.).ceil()
    };
    let mut ws: Vec<f32> = v.heads.iter().enumerate().map(|(k, h)| of(k, h)).collect();
    if ws.is_empty() {
        return ws;
    }
    let edge = 2. * PAD + 4. + ROLL;
    let (all, least, most) = (ws.iter().sum::<f32>(), WIDTH.0 - edge, WIDTH.1 - edge);
    if all < least {
        let more = ((least - all) / ws.len() as f32).floor();
        ws.iter_mut().for_each(|w| *w += more);
    } else if all > most {
        let (first, rest) = (ws[0], all - ws[0]);
        ws[1..].iter_mut().for_each(|w| *w = (*w * (most - first) / rest).floor());
    }
    ws
}

/// 欄の幅（表の幅と、余白・枠・送りの棒）。
fn wide(ws: &[f32]) -> f32 {
    (ws.iter().sum::<f32>() + 2. * PAD + 4. + ROLL).max(WIDTH.0)
}

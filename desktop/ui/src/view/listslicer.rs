//! 一覧のスライサー（段 G3-3c）: 表の横（左・右・上）に、足した列の値と件数を並べて押して絞る札と、期間で絞るタイムラインを置く。
//! 決まりは model::listslicer。タイムラインの札を描く所は view::listtime。

use super::dnd::listen;
use super::list::ListView;
use super::listcond::pressed;
use crate::memo;
use crate::model::colpanel::Roll;
use crate::model::listcond as lc;
use crate::model::listslicer::{self as sl, CardVm, Got, Val, Vm, ROW, SEE, STEP};
use crate::model::made::Combos;
use crate::model::tabs;
use crate::probe::{self, Probes, Row};
use crate::theme::{pal, u, zoomed};
use crate::widgets::{
    alpha, checkbox_in, drop_list, ghost_btn, hex, line, link_btn, path_icon, plain_field, pop_box, radio_in, select_group, select_list,
    select_opt,
};
use gpui::prelude::*;
use gpui::{div, relative, AnyElement, Context, CursorStyle, Div, Entity, FontWeight, MouseButton, MouseDownEvent, Pixels, Point, Window};
use gpui_component::input::{InputEvent, InputState};
use gpui_component::tooltip::Tooltip;
use serde_json::Value;
use std::collections::HashMap;

pub(super) type Cx<'a> = Context<'a, ListView>;

pub(super) const ICON: &str = "M3 3H8V17H3ZM11 5H17M11 8.5H17M11 12H17M11 15.5H17";
/// 面と表の間（引く所）
const EDGE: f32 = 10.;
/// 表に残す幅・高さ（面を広げても、表が見えなくならない）
const LEAVE: (f32, f32) = (420., 160.);
/// 上に置いた面の、札の中身のほかの高さ（面の見出しと余白・札の見出しと余白）
const FRAME: f32 = 108.;
/// 札の中身の段の高さ（探す欄・並びの札・（すべて）・下の一言。間も入れて）
const PART: [f32; 4] = [30., 24., 30., 22.];
/// 上に置いたタイムラインの札の中身の高さ
const TIME_H: f32 = 148.;

const ROLL_PANE: &str = "";
const ROLL_ADD: &str = "\u{1}add";

/// ⋯ の面の 1 行を押した時の手（列の名を受ける）
type Act = Box<dyn Fn(&mut ListView, &str, &mut Cx)>;

/// 引いている物。
#[derive(Clone)]
pub(super) enum Hold {
    /// 面の大きさ（押した所と、その時の大きさ）
    Edge(Point<Pixels>, f32),
    /// 札（列・置く所）
    Card(String, usize),
    /// 値の行（列・元の番号・押した y・置く所）
    Value(String, usize, f32, usize),
    /// 期間の取っ手（列・始めの側か・つかんだ所と端のずれ〈帯の幅に対する割合〉）
    Time(String, bool, f32),
    /// 送り棒（面は ROLL_PANE・「列を足す」の並びは ROLL_ADD・値の並びは列の名と、つまみの中のつかんだ所）
    Roll(String, f32),
}

#[derive(Clone, PartialEq)]
enum Pop {
    /// 列を足す・字の大きさ・札の ⋯
    Add,
    Zoom,
    Card(String),
}

/// スライサーでしている事。
#[derive(Default)]
pub struct Slicer {
    pub(super) got: HashMap<String, Got>,
    /// 計算列の札の値の組（選びを、元の列の値の組の条件にして送る）
    made: HashMap<String, Combos>,
    seq: usize,
    /// 値を探す欄（列ごと。描く前に作る）
    find: HashMap<String, Entity<InputState>>,
    pop: Option<Pop>,
    pub(super) hold: Option<Hold>,
    /// 面と、「列を足す」の並びの送り
    scroll: gpui::ScrollHandle,
    add: gpui::ScrollHandle,
    /// 値の並びの送り（列ごと。描く前に作る）
    vals: HashMap<String, gpui::UniformListScrollHandle>,
    /// 引いている間の覚え（放したときに残す）
    draft: Option<Value>,
    /// 日付で決めている札と、その 2 つの欄
    pub(super) dates: Option<(String, [Entity<InputState>; 2])>,
}

impl ListView {
    pub(super) fn slicer_memo(&self) -> Value {
        self.slicer.draft.clone().unwrap_or_else(|| tabs::memo(&self.ui_state, sl::KEY))
    }

    pub(super) fn cards(&self) -> Vec<Value> {
        sl::cards(&self.slicer_memo(), &self.scope())
    }

    pub(super) fn known(&self, column: &str) -> bool {
        self.names.is_empty() || self.names.iter().any(|n| n == column)
    }

    /// 出している札（表に無い列〈計算列〉の札は、覚えには残して出さない）。
    pub(super) fn shown_cards(&self) -> Vec<Value> {
        self.cards().into_iter().filter(|c| c["column"].as_str().is_some_and(|c| self.known(c))).collect()
    }

    /// 一覧へ渡す条件の字: 条件（but の列は除く）とスライサー（own の列の札は除く）。
    pub(super) fn sent_all(&self, but: &str, own: &str) -> String {
        let mut fs: Vec<Value> = self.cond.fs.iter().filter(|f| but.is_empty() || f["column"] != but).cloned().collect();
        fs.extend(self.slices(own));
        // 値を数えるとき（ある列を除くとき）は、今の画面と同じく、スケジュールの札の選びと明細の絞りを入れない
        fs.extend(self.sched_conds().into_iter().filter(|_| but.is_empty() && own.is_empty()));
        fs.extend(self.drill.as_ref().filter(|_| but.is_empty() && own.is_empty()).map(|d| d.filter()));
        lc::sent(&fs, "")
    }

    pub(super) fn slicing(&self) -> bool {
        !sl::filters(&self.cards(), "", |c| self.known(c)).is_empty()
    }

    fn is_made(&self, column: &str) -> bool {
        self.layout().made(column, &self.raw)
    }

    /// 札の選びの条件。計算列の選びは、値の組を読めてから入れる（読めたら一覧を読み直す）。
    fn slices(&self, own: &str) -> Vec<Value> {
        let all = sl::filters(&self.cards(), own, |c| self.known(c));
        let one = |f: Value| match f["column"].as_str().filter(|c| self.is_made(c)) {
            Some(c) => self.slicer.made.get(c).map(|m| m.filter(c, &crate::model::vfilter::in_values(&f))),
            None => Some(f),
        };
        all.into_iter().filter_map(one).collect()
    }

    /// 引いている途中の形を捨てる（覚えを別の所で書き換えたとき）。
    pub(super) fn slicer_undraft(&mut self) {
        self.slicer.draft = None;
    }

    fn keep_slicer(&mut self, m: &Value, cx: &mut Cx) {
        self.slicer.draft = None;
        memo::set(cx, &mut self.ui_state, sl::KEY, m);
        cx.notify();
    }

    fn keep_cards(&mut self, cs: Vec<Value>, cx: &mut Cx) {
        let m = sl::keep_cards(&self.slicer_memo(), &self.scope(), cs);
        self.keep_slicer(&m, cx);
    }

    /// 札を 1 枚直す。絞り込みが変わったら一覧を引き直す。
    pub(super) fn fix_card(&mut self, column: &str, change: impl FnOnce(&mut Value, &[Val]), cx: &mut Cx) {
        let was = self.sent_all("", "");
        let vals = match self.slicer.got.get(column) {
            Some(Got::Values(v, _)) => v.clone(),
            _ => Vec::new(),
        };
        let mut cs = self.cards();
        if let Some(c) = cs.iter_mut().find(|c| c["column"] == column) {
            change(c, &vals);
        }
        self.keep_cards(cs, cx);
        if self.sent_all("", "") != was {
            self.reload(cx);
        }
    }

    /// 札の選びを全部外す（札は残す。引き直しは呼ぶ側が行う）。
    pub(super) fn slicer_clear(&mut self, cx: &mut Cx) {
        let mut cs = self.cards();
        cs.iter_mut().for_each(sl::cleared);
        self.keep_cards(cs, cx);
    }

    /// 札ごとの値と件数を読む（自分の選びは除いた絞り込みで）。
    pub(super) fn slicer_refresh(&mut self, cx: &mut Cx) {
        if !sl::open(&self.slicer_memo(), &self.scope()) || self.names.is_empty() {
            return;
        }
        self.slicer.seq += 1;
        // 書式が変わって値のまとめ方が変わった列は、前の選びが当たらないので選び直してもらう
        let (layout, mut cs, mut lost) = (self.layout(), self.cards(), false);
        for c in cs.iter_mut().filter(|c| !sl::is_time(c)) {
            let column = c["column"].as_str().unwrap_or("").to_string();
            let key = lc::round_key(&layout.value()["formats"][&column]);
            if self.known(&column) && c["key"].as_str().unwrap_or("") != key {
                c["key"] = Value::from(key);
                lost |= sl::active(c);
                sl::cleared(c);
            }
        }
        if cs != self.cards() {
            self.keep_cards(cs, cx);
        }
        if lost {
            return self.reload(cx);
        }
        for c in self.shown_cards() {
            let column = c["column"].as_str().unwrap_or("").to_string();
            let key = if sl::is_time(&c) { "date" } else { c["key"].as_str().unwrap_or("") };
            self.slicer_ask(column, key.to_string(), sl::is_time(&c), cx);
        }
    }

    fn slicer_ask(&mut self, column: String, key: String, time: bool, cx: &mut Cx) {
        let made = self.is_made(&column);
        let uses = match if made { self.made.ask(&column) } else { Ok(String::new()) } {
            Ok(u) => u,
            Err(why) => {
                self.slicer.made.remove(&column);
                self.slicer.got.insert(column, Got::Bad(why));
                return;
            }
        };
        let (seq, fs) = (self.slicer.seq, self.sent_all("", &column));
        let which = if made { ("columns", uses.as_str()) } else { ("column", column.as_str()) };
        let sent = if made { "" } else { key.as_str() };
        let given = [("table", self.table.as_str()), which, ("key", sent), ("search", &self.search), ("filters", &fs)];
        let q = crate::api::q(&given.into_iter().filter(|x| !x.1.is_empty()).collect::<Vec<_>>());
        let task = self.call(cx, "GET", "/slicer", q);
        cx.spawn(async move |this, cx| {
            let got = task.await;
            let _ = this.update(cx, |me, cx| {
                if me.slicer.seq != seq {
                    return;
                }
                let got = match got {
                    Ok(d) if !d["error"].is_null() => Got::Bad(d["error"].as_str().unwrap_or("値を読めませんでした").into()),
                    // 日付が多すぎるときは、月ごとに数え直す
                    Ok(d) if time && key == "date" && d["truncated"] == true => return me.slicer_ask(column, "month".into(), true, cx),
                    Ok(d) if time => Got::Time(sl::points(&d, key == "date")),
                    Ok(d) if made => {
                        let was = me.slices("");
                        let c = me.made.combos(&me.layout(), &column, &d);
                        let got = sl::made_values(&c);
                        me.slicer.made.insert(column.clone(), c);
                        if was != me.slices("") {
                            // 選びの条件が、いま決まった・式が替わった
                            me.slicer.got.insert(column, got);
                            return me.reload(cx);
                        }
                        got
                    }
                    Ok(d) => sl::values(&d),
                    Err(e) => Got::Bad(e),
                };
                me.slicer.got.insert(column, got);
                cx.notify();
            });
        })
        .detach();
    }

    /// 描く前に: 値を探す欄をそろえる。
    pub(super) fn slicer_sync(&mut self, window: &mut Window, cx: &mut Cx) {
        if !sl::open(&self.slicer_memo(), &self.scope()) {
            return;
        }
        for c in self.shown_cards().iter().filter(|c| !sl::is_time(c)) {
            let column = c["column"].as_str().unwrap_or("").to_string();
            if self.slicer.find.contains_key(&column) {
                continue;
            }
            let st = cx.new(|cx| InputState::new(window, cx).placeholder("値を探す"));
            cx.subscribe(&st, |_, _, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Change) {
                    cx.notify();
                }
            })
            .detach();
            self.slicer.vals.insert(column.clone(), Default::default());
            self.slicer.find.insert(column, st);
        }
    }

    fn find_text(&self, column: &str, cx: &gpui::App) -> String {
        self.slicer.find.get(column).map(|s| s.read(cx).value().to_string()).unwrap_or_default()
    }

    /// 表を替えた: 前の表の値と、探した字を捨てる。
    pub(super) fn slicer_reset(&mut self) {
        self.slicer = Slicer { seq: self.slicer.seq + 1, ..Default::default() };
    }

    pub(super) fn slicer_vm(&self, cx: &gpui::App) -> Option<Vm> {
        let m = self.slicer_memo();
        if !sl::open(&m, &self.scope()) {
            return None;
        }
        let layout = self.layout();
        let one = |c: &Value| {
            let column = c["column"].as_str().unwrap_or("");
            sl::card_vm(c, layout.label(column), self.slicer.got.get(column), &self.find_text(column, cx))
        };
        Some(Vm { place: sl::place(&m), size: sl::size(&m), zoom: sl::zoom(&m), cards: self.shown_cards().iter().map(one).collect() })
    }

    /// 絞っている札の要約: 列・見出し・字。
    pub(super) fn slicer_words(&self) -> Vec<(String, String, String)> {
        let layout = self.layout();
        let on = self.shown_cards().into_iter().filter(sl::active);
        on.map(|c| {
            let column = c["column"].as_str().unwrap_or("").to_string();
            (column.clone(), layout.label(&column).to_string(), sl::words(&c))
        })
        .collect()
    }

    /// この列をスライサーで絞っていれば、中身の字と短い字。
    pub(super) fn sliced(&self, column: &str) -> Option<[String; 3]> {
        let c = self.shown_cards().into_iter().find(|c| c["column"] == column && sl::active(c))?;
        let n = sl::strs(&c["sel"]).len();
        let [few, least] =
            if c["kind"] == "time" { ["期間".into(), "期間".into()] } else { [format!("{n} 種類"), format!("{n}種")] };
        Some([sl::words(&c), few, least])
    }

    /// 値の札の中身のうち、値の行のほかの高さ。
    /// 上に置いたとき（low）は、探す欄と（すべて）を 1 段に並べて、値の行を多く見せる。
    fn parts_high(&self, card: &Value, vals: &[Val], seen: usize, low: bool) -> f32 {
        let zero = card["hide0"] == true && seen < vals.len();
        let has = [vals.len() >= sl::SEARCH_FROM && !(low && seen > 1), card["order"].as_str().is_some_and(|o| !o.is_empty()), seen > 1];
        let has = has.into_iter().chain([zero]);
        has.zip(PART).filter(|(on, _)| *on).map(|(_, h)| h).sum::<f32>() + if seen > SEE { PART[3] } else { 0. }
    }

    /// 上に置いたとき、いちばん高い札の中身が見える高さ（cap: 高さの上限。その中で、行の切りのよい高さ）。
    fn top_fit(&self, m: &Value, cap: Option<f32>) -> f32 {
        let z = sl::zoom(m) as f32 / 100.;
        let one = |c: &Value| match self.slicer.got.get(c["column"].as_str().unwrap_or("")) {
            Some(Got::Values(v, _)) => {
                let n = sl::seen(c, v, "").len();
                let parts = self.parts_high(c, v, n, true);
                parts + sl::rows_high(n, cap.map(|h| (h - FRAME) / z - parts))
            }
            Some(Got::Time(_)) => TIME_H,
            _ => 0.,
        };
        self.shown_cards().iter().map(one).fold(0., f32::max) * z + FRAME
    }

    /// 開いている面が表から取る幅・高さ（表の箱の大きさは (w, h)）。
    pub(super) fn slicer_takes(&self, w: f32, h: f32) -> (f32, f32) {
        let m = self.slicer_memo();
        if !sl::open(&m, &self.scope()) {
            return (0., 0.);
        }
        if sl::place(&m) == "top" {
            (0., sl::top_high(&m, |cap| self.top_fit(&m, cap), h).min(h - LEAVE.1).max(sl::HEIGHT.1) + EDGE)
        } else {
            (sl::size(&m).min(w - LEAVE.0).max(sl::WIDTH.1) + EDGE, 0.)
        }
    }

    pub(super) fn slicer_toggle(&mut self, cx: &mut Cx) {
        let m = self.slicer_memo();
        self.slicer.pop = None;
        self.keep_slicer(&sl::keep_open(&m, &self.scope(), !sl::open(&m, &self.scope())), cx);
        self.slicer_refresh(cx);
    }

    /// 開いている小さな面を閉じる（Esc）。閉じたら true。
    pub(super) fn slicer_esc(&mut self, cx: &mut Cx) -> bool {
        let had = self.slicer.pop.take().is_some() | self.slicer.dates.take().is_some() | self.slicer.hold.take().is_some();
        if had {
            self.slicer.draft = None;
            cx.notify();
        }
        had
    }

    // ---- 引く ----

    fn slicer_drag(&mut self, x: f32, y: f32, cx: &mut Cx) {
        let Some(h) = self.slicer.hold.clone() else { return };
        let find = |k: &str| cx.try_global::<Probes>().and_then(|p| p.0.get(k).copied());
        match h {
            Hold::Edge(at, size) => {
                let m = self.slicer_memo();
                let to = match sl::place(&m) {
                    "top" => size + y - at.y.as_f32(),
                    "right" => size - (x - at.x.as_f32()),
                    _ => size + x - at.x.as_f32(),
                };
                self.slicer.draft = Some(sl::keep_size(&m, to));
                self.cols.clear();
            }
            Hold::Card(column, _) => {
                let top = sl::place(&self.slicer_memo()) == "top";
                let keys = self.card_keys();
                let mid = |k: &String| find(&format!("sx-card={k}")).map(|b| if top { b.center().x } else { b.center().y }.as_f32());
                let me = if top { x } else { y };
                let to = keys.iter().filter(|k| **k != column).filter(|k| mid(k).is_some_and(|m| m < me)).count();
                self.slicer.hold = Some(Hold::Card(column, to));
            }
            Hold::Value(column, from, at, _) => {
                let step = STEP * sl::zoom(&self.slicer_memo()) as f32 / 100.;
                let to = (from as f32 + (y - at) / step).round().max(0.) as usize;
                self.slicer.hold = Some(Hold::Value(column, from, at, to));
            }
            Hold::Roll(key, from) => {
                let s = match key.as_str() {
                    ROLL_PANE => self.slicer.scroll.clone(),
                    ROLL_ADD => self.slicer.add.clone(),
                    c => match self.slicer.vals.get(c) {
                        Some(h) => h.0.borrow().base_handle.clone(),
                        None => return,
                    },
                };
                let more = s.max_offset().y.as_f32();
                if let Some(r) = Roll::of(s.bounds().size.height.as_f32(), more, 0.) {
                    let to = r.offset(y - s.bounds().top().as_f32() - from);
                    s.set_offset(gpui::point(s.offset().x, gpui::px(-to)));
                }
            }
            Hold::Time(column, first, off) => {
                let Some(b) = find(&format!("tl-track={column}")) else { return };
                self.time_drag(&column, first, (x - b.left().as_f32()) / b.size.width.as_f32().max(1.) - off);
            }
        }
        cx.notify();
    }

    /// 期間の取っ手を、帯の at（0〜1）の所へ（柱の境目に吸い付く。覚えと引き直しは放したとき）。
    fn time_drag(&mut self, column: &str, first: bool, at: f32) {
        let Some(Got::Time(p)) = self.slicer.got.get(column) else { return };
        let (_, bins) = sl::bins(p);
        let i = (at.clamp(0., 1.) * bins.len() as f32).round() as usize;
        let mut cs = self.cards();
        let Some(c) = cs.iter_mut().find(|c| c["column"] == column) else { return };
        let (lo, hi) = sl::picked(c, &bins);
        let (lo, hi) = if first { (i.min(hi), hi) } else { (lo, i.saturating_sub(1).max(lo)) };
        sl::set_time(c, &bins, lo, hi);
        self.slicer.draft = Some(sl::keep_cards(&self.slicer_memo(), &self.scope(), cs));
    }

    fn slicer_drop(&mut self, cx: &mut Cx) {
        let Some(h) = self.slicer.hold.take() else { return };
        match h {
            Hold::Edge(..) => {
                let m = self.slicer_memo();
                self.keep_slicer(&m, cx);
            }
            Hold::Time(..) => {
                let m = self.slicer_memo();
                self.keep_slicer(&m, cx);
                self.reload(cx);
            }
            Hold::Roll(..) => {}
            Hold::Card(column, to) => self.card_to(&column, to, cx),
            Hold::Value(column, from, _, to) => {
                let q = self.find_text(&column, cx);
                self.fix_card(
                    &column,
                    |c, vals| {
                        let seen = sl::seen(c, vals, &q);
                        sl::move_value(c, vals, &seen, from, to);
                    },
                    cx,
                );
            }
        }
        cx.notify();
    }

    fn card_keys(&self) -> Vec<String> {
        self.shown_cards().iter().filter_map(|c| c["column"].as_str().map(str::to_string)).collect()
    }

    fn card_to(&mut self, column: &str, to: usize, cx: &mut Cx) {
        let keys = self.card_keys();
        if let Some(from) = keys.iter().position(|k| k == column) {
            let cs = sl::move_card(&self.cards(), &keys, from, to);
            self.keep_cards(cs, cx);
        }
    }

    /// 札を外す（選びも外れる）。
    fn card_off(&mut self, column: &str, cx: &mut Cx) {
        let was = self.sent_all("", "");
        let cs = self.cards().into_iter().filter(|c| c["column"] != column).collect();
        self.keep_cards(cs, cx);
        self.slicer.got.remove(column);
        if self.sent_all("", "") != was {
            self.reload(cx);
        }
    }

    // ---- 描く ----

    /// 件数の段の右の「スライサー 2」。
    pub(super) fn slicer_btn(&self, chip: gpui::Stateful<Div>, cx: &mut Cx) -> gpui::Stateful<Div> {
        let (open, n) = (sl::open(&self.slicer_memo(), &self.scope()), self.slicer_words().len());
        let ink = if open { pal::LL_TEAL_DARK } else { pal::H_META };
        let count =
            div().px(u(6.)).rounded(u(999.)).bg(hex(pal::H_XFER)).text_color(hex(pal::SURFACE)).text_size(u(11.5)).child(n.to_string());
        chip.rounded(u(7.))
            .bg(hex(if open { pal::LL_PALE } else { pal::SURFACE }))
            .border_color(hex(if open { pal::H_XFER } else { pal::LINE }))
            .text_color(hex(ink))
            .text_size(u(crate::theme::fs::SM))
            .font_weight(FontWeight::BOLD)
            .gap(u(7.))
            .hover(|s| s.border_color(hex(pal::H_XFER)))
            .child(path_icon(ICON, 14., hex(ink)))
            .child(line("スライサー"))
            .when(n > 0, |d| d.child(count))
            .tooltip(|w, cx| Tooltip::new("列の値と件数を並べ、押して絞ります（日付は期間でも）").build(w, cx))
            .on_click(cx.listener(|me, _, _, cx| me.slicer_toggle(cx)))
    }

    /// 表の横（上）に置く面と、表との間の引く所。(面, 引く所) の順（右に置くときは呼ぶ側が逆に並べる）。
    pub(super) fn slicer_pane(&self, takes: (f32, f32), high: f32, window: &Window, cx: &mut Cx) -> Option<(AnyElement, AnyElement)> {
        let vm = self.slicer_vm(cx)?;
        let top = vm.place == "top";
        let (w, h) = if top { (None, takes.1 - EDGE) } else { (Some(takes.0 - EDGE), high) };
        let z = vm.zoom as f32 / 100.;
        let mut list = Row::new(div().flex().gap(u(10.)).when(top, |d| d.items_start()).when(!top, |d| d.flex_col()));
        let keys = self.card_keys();
        let to = match &self.slicer.hold {
            Some(Hold::Card(k, to)) => keys.iter().position(|x| x == k).map(|from| (k.clone(), if *to > from { to + 1 } else { *to })),
            _ => None,
        };
        let mark = || {
            let m = div().flex_none().rounded(u(2.)).bg(hex(pal::ACCENT));
            if top {
                m.w(u(3.)).h(u(120.))
            } else {
                m.h(u(3.)).w_full()
            }
        };
        for (i, c) in vm.cards.iter().enumerate() {
            if to.as_ref().is_some_and(|t| t.1 == i) {
                list = list.child(mark(), None);
            }
            let lifted = to.as_ref().is_some_and(|t| t.0 == c.column);
            let body = zoomed(z, || self.slice_card((i, top.then_some((h - FRAME) / z)), c, window, cx)).when(lifted, |d| d.opacity(0.45));
            let body = if top { body.w(u(280. * z)).flex_none() } else { body.w_full() };
            list = list.child(body, Some(probe::id("sx-card", Some(&c.column))));
        }
        if to.as_ref().is_some_and(|t| t.1 >= vm.cards.len()) {
            list = list.child(mark(), None);
        }
        let mut inner = div().flex().flex_col().gap(u(10.));
        if vm.cards.is_empty() {
            let t = "列を足すと、その列の値と件数がここに並びます。値を押すと、その行だけが一覧に出ます。日付の列は、期間でも選べます。";
            inner = inner.child(div().text_size(u(12.5)).line_height(u(20.)).text_color(hex(pal::MUTED)).child(t));
        }
        let inner = inner.child(list.done());
        // 狭い面では、置き場と字の大きさのボタンを残して名を出さない
        let title = if w.is_some_and(|w| w < 250.) { "" } else { "スライサー" };
        let mut head = Row::new(div().flex().flex_none().items_center().gap(u(6.)))
            .child(line(title).flex_1().text_size(u(14.)).font_weight(FontWeight::BOLD), None);
        if top {
            head = head.child(self.add_btn(window, cx), None);
        }
        let small = |t: String| ghost_btn(t).h(u(24.)).px(u(7.)).text_size(u(12.)).cursor_pointer();
        let zoom = small(format!("{}%", vm.zoom)).id("sx-zoombtn").tooltip(|w, cx| Tooltip::new("札の字の大きさ").build(w, cx));
        let zoom = zoom.on_click(cx.listener(|me, _, _, cx| me.slicer_pop(Pop::Zoom, cx)));
        let zoom = Row::new(div().relative().flex_none()).child(zoom, Some("sx-zoombtn".into())).done().children(self.zoom_menu(top, cx));
        let close = small("×".into()).id("sx-close").tooltip(|w, cx| Tooltip::new("閉じます（選んだ値はそのまま効きます）").build(w, cx));
        let close = close.on_click(cx.listener(|me, _, _, cx| me.slicer_toggle(cx)));
        let head = head.child(self.places(vm.place, cx), None).child(zoom, None).child(close, Some("sx-close".into())).done();
        let pane = div().flex().flex_col().flex_none().gap(u(10.)).p(u(10.)).h(u(h)).rounded(u(8.)).border_1().border_color(hex(pal::LINE));
        let pane = pane.bg(hex(pal::SURFACE_1)).map(|d| match w {
            Some(w) => d.w(u(w)),
            None => d.w_full(),
        });
        let body = div().id("sx-cards").track_scroll(&self.slicer.scroll);
        let body = if top {
            div().flex_1().min_h_0().child(body.size_full().overflow_x_scroll().child(inner))
        } else {
            let bar = self.roll(&self.slicer.scroll, ROLL_PANE, window, cx);
            let body = body.size_full().overflow_y_scroll().child(inner.when(bar.is_some(), |d| d.pr(u(12.))));
            div().relative().flex_1().min_h_0().child(body).children(bar)
        };
        // 横に置いたときは、題のすぐ下に留める（札が増えても、送りの外へ消えない）
        let add = (!top).then(|| self.add_btn(window, cx).flex_none());
        let pane = pane.child(head).children(add).child(body);
        let size = if top { h } else { takes.0 - EDGE };
        Some((pane.into_any_element(), self.slicer_edge((!top).then_some(high), size, cx)))
    }

    /// 置き場の 3 つのボタン（面が付く側を塗った絵）。
    fn places(&self, now: &'static str, cx: &mut Cx) -> Div {
        let mut d = Row::new(div().flex().flex_none().rounded(u(6.)).border_1().border_color(hex(pal::LINE)).overflow_hidden());
        for (i, (k, t)) in sl::PLACES.into_iter().enumerate() {
            let on = k == now;
            let ink = hex(if on { pal::LL_TEAL_DARK } else { pal::MUTED });
            let fill = div().absolute().bg(ink);
            let fill = match k {
                "left" => fill.left_0().top_0().bottom_0().w(u(5.)),
                "right" => fill.right_0().top_0().bottom_0().w(u(5.)),
                _ => fill.left_0().right_0().top_0().h(u(4.)),
            };
            let icon = div().relative().w(u(15.)).h(u(12.)).rounded(u(2.)).border_1().border_color(ink).child(fill);
            let b = div().id(k).flex().items_center().justify_center().w(u(25.)).h(u(22.)).cursor_pointer().child(icon);
            let b = b.bg(hex(if on { pal::LL_PALE } else { pal::SURFACE })).when(i > 0, |d| d.border_l_1().border_color(hex(pal::LINE)));
            let b = b.hover(|s| s.bg(hex(pal::LL_PALE))).tooltip(move |w, cx| Tooltip::new(format!("表の{t}に置く")).build(w, cx));
            let b = b.on_click(cx.listener(move |me, _, _, cx| {
                me.slicer.pop = None;
                me.cols.clear();
                let m = sl::keep_place(&me.slicer_memo(), k);
                me.keep_slicer(&m, cx);
            }));
            d = d.child(b, Some(probe::id("sx-to", Some(k))));
        }
        d.done()
    }

    /// 送り棒（入り切るなら出さない）。
    fn roll(&self, s: &gpui::ScrollHandle, key: &str, window: &Window, cx: &mut Cx) -> Option<Div> {
        let see = s.bounds().size.height.as_f32();
        if see <= 0. {
            // 長さは描いてから分かる。次のこまで出す
            window.request_animation_frame();
        }
        let r = Roll::of(see, s.max_offset().y.as_f32(), -s.offset().y.as_f32())?;
        let top = s.bounds().top().as_f32();
        let thumb = div().absolute().top(gpui::px(r.at)).left(u(1.)).w(u(6.)).h(gpui::px(r.thumb)).rounded(u(999.));
        let thumb = thumb.bg(hex(pal::FAINT)).hover(|s| s.bg(hex(pal::MUTED)));
        let key = key.to_string();
        let track = div().absolute().top_0().right_0().bottom_0().w(u(8.)).rounded(u(999.)).bg(hex(pal::SURFACE_4)).occlude();
        Some(Row::new(track).child(thumb, Some(probe::id("sx-roll", Some(&key)))).done().on_mouse_down(
            MouseButton::Left,
            cx.listener(move |me, e: &MouseDownEvent, _, cx| {
                let y = e.position.y.as_f32() - top;
                // 溝を押したら、つまみの真ん中をそこへ
                let from = if (r.at..=r.at + r.thumb).contains(&y) { y - r.at } else { r.thumb / 2. };
                me.slicer.hold = Some(Hold::Roll(key.clone(), from));
                me.slicer_drag(e.position.x.as_f32(), e.position.y.as_f32(), cx);
            }),
        ))
    }

    /// 表の箱（大きさ size）に、開いているスライサーを添える。
    pub(super) fn with_slicer(&self, grid: AnyElement, size: (f32, f32), window: &Window, cx: &mut Cx) -> AnyElement {
        let win = window.viewport_size();
        let (w, h) = self.slicer_room((win.width.as_f32(), win.height.as_f32()));
        let Some((pane, edge)) = self.slicer_pane(self.slicer_takes(w, h), size.1, window, cx) else { return grid };
        let place = sl::place(&self.slicer_memo());
        let d = div().flex().when(place == "top", |d| d.flex_col());
        let all = if place == "right" { [grid, edge, pane] } else { [pane, edge, grid] };
        d.children(all).into_any_element()
    }

    /// 引く所。long: 縦に長い棒ならその長さ（上に置いたときは None）。
    fn slicer_edge(&self, long: Option<f32>, size: f32, cx: &mut Cx) -> AnyElement {
        let top = long.is_none();
        let on = matches!(self.slicer.hold, Some(Hold::Edge(..)));
        let bar =
            div().rounded(u(2.)).bg(hex(if on { pal::ACCENT } else { pal::POP_LINE })).group_hover("sx-edge", |s| s.bg(hex(pal::H_INPUT)));
        let bar = if top { bar.w(u(44.)).h(u(4.)) } else { bar.w(u(4.)).h(u(44.)) };
        let d = div().id("sx-edge").group("sx-edge").flex().flex_none().items_center().justify_center().child(bar);
        let d = if top {
            d.h(u(EDGE)).w_full().cursor(CursorStyle::ResizeUpDown)
        } else {
            d.w(u(EDGE)).h_full().cursor(CursorStyle::ResizeLeftRight)
        };
        let d = d.tooltip(|w, cx| Tooltip::new("引くとスライサーの大きさが変わります（ダブルクリックで元の大きさ）").build(w, cx));
        let press = cx.listener(move |me, e: &MouseDownEvent, _, cx| {
            if e.click_count == 2 {
                let m = me.slicer_memo();
                me.slicer.hold = None;
                me.cols.clear();
                me.keep_slicer(&sl::free_size(&m), cx);
            } else {
                me.slicer.hold = Some(Hold::Edge(e.position, size));
            }
            cx.notify();
        });
        let hold = div().map(|d| match long {
            Some(h) => d.h(u(h)),
            None => d.w_full(),
        });
        Row::new(hold.flex_none()).child(d.on_mouse_down(MouseButton::Left, press), Some("sx-edge".into())).done().into_any_element()
    }

    /// 引いている間の指の受け（画面のどこでも）。
    pub(super) fn slicer_over(&self, cx: &mut Cx) -> Option<AnyElement> {
        self.slicer.hold.as_ref()?;
        let (a, b) = (cx.entity(), cx.entity());
        let moved = move |x: f32, y: f32, held: bool, _: &mut Window, cx: &mut gpui::App| {
            a.update(cx, |me, cx| if held { me.slicer_drag(x, y, cx) } else { me.slicer_drop(cx) })
        };
        Some(listen(moved, move |_, cx| b.update(cx, |me, cx| me.slicer_drop(cx))).into_any_element())
    }

    fn slicer_pop(&mut self, p: Pop, cx: &mut Cx) {
        self.slicer.pop = if self.slicer.pop.as_ref() == Some(&p) { None } else { Some(p) };
        cx.notify();
    }

    /// 開いた面を、外を押して閉じる（開いたボタンの上なら、ボタンに任せる）。
    fn pop_out(&self, name: String, cx: &mut Cx) -> impl Fn(&MouseDownEvent, &mut Window, &mut gpui::App) + 'static {
        let me = cx.entity();
        move |e: &MouseDownEvent, _: &mut Window, cx: &mut gpui::App| {
            me.update(cx, |me, cx| {
                if !pressed(&name, e, cx) {
                    me.slicer.pop = None;
                    cx.notify();
                }
            })
        }
    }

    fn add_btn(&self, window: &Window, cx: &mut Cx) -> Div {
        let open = self.slicer.pop == Some(Pop::Add);
        let b =
            ghost_btn("＋ 列を足す").id("sx-add").h(u(28.)).justify_center().border_dashed().text_color(hex(pal::H_INPUT)).cursor_pointer();
        let b = b.on_click(cx.listener(|me, _, _, cx| me.slicer_pop(Pop::Add, cx)));
        let d = Row::new(div().relative().flex().flex_col()).child(b, Some("sx-add".into())).done();
        if !open {
            return d;
        }
        let (used, layout) = (self.cards(), self.layout());
        let free = |c: &&String| !used.iter().any(|x| x["column"] == c.as_str());
        // 値で選ぶ列と、期間で選ぶ日付の列を横に並べる（縦に続けると、期間の組が下に隠れて気づけない）
        let part = |time: bool, title: &'static str, cx: &mut Cx| {
            let can = |c: &&String| !time || self.cond.dates.contains(c);
            let names: Vec<&String> = self.names.iter().filter(free).filter(can).collect();
            let mut list = Row::new(div().flex().flex_col());
            for c in &names {
                let id = probe::id(if time { "sx-addt" } else { "sx-addv" }, Some(c));
                let (column, key) = (c.to_string(), lc::round_key(&layout.value()["formats"][c.as_str()]));
                let words = format!("{}{}", layout.label(c), if layout.made(c, &self.raw) { "（式）" } else { "" });
                let opt = select_opt(words, false).id(id.clone()).cursor_pointer();
                let opt = opt.on_click(cx.listener(move |me, _, _, cx| {
                    let mut cs = me.cards();
                    cs.push(sl::new_card(&column, &key, time));
                    me.slicer.pop = None;
                    me.keep_cards(cs, cx);
                    me.slicer_refresh(cx);
                }));
                list = list.child(opt, Some(id));
            }
            (names.len(), div().flex_none().child(select_group(title)), list.done())
        };
        let (n, head, all) = part(false, "値で選ぶ", cx);
        let (days, day_head, day) = part(true, "期間で選ぶ", cx);
        // ボタンの下に入る高さまで。足りなければ送りの棒を出す
        let high = (n.max(days) as f32 * 26. + 32.).min(window.viewport_size().height.as_f32() / crate::theme::zoom() * 0.62);
        let bar = self.roll(&self.slicer.add, ROLL_ADD, window, cx);
        let all = div().id("sx-adds").size_full().overflow_y_scroll().track_scroll(&self.slicer.add).child(all);
        let all = div().relative().flex_1().min_h_0().child(all).children(bar);
        let col = |head: Div, w: f32| div().flex().flex_col().w(u(w)).h_full().child(head);
        let left = col(head, 200.).pr(u(4.)).child(all);
        let right = (days > 0).then(|| {
            let day = div().id("sx-days").flex_1().min_h_0().overflow_y_scroll().child(day);
            col(day_head, 160.).border_l_1().border_color(hex(pal::LINE)).child(day)
        });
        let close = self.pop_out("sx-add".into(), cx);
        let list = select_list().id("sx-addlist").occlude().flex_row().h(u(high)).child(left).children(right).on_mouse_down_out(close);
        d.child(div().absolute().left_0().top(u(30.)).child(drop_list(28., list, 2)))
    }

    fn zoom_menu(&self, top: bool, cx: &mut Cx) -> Option<Div> {
        if self.slicer.pop != Some(Pop::Zoom) {
            return None;
        }
        let list = Row::new(div().flex().flex_col()).child(select_group("字の大きさ"), None);
        let now = sl::zoom(&self.slicer_memo());
        let mut row = Row::new(div().flex().items_center().gap(u(6.)).px(u(10.)).pb(u(4.)));
        for (k, t, to) in [("down", "−", now - sl::ZOOM.2), ("reset", "", 100), ("up", "＋", now + sl::ZOOM.2)] {
            let word = if k == "reset" { format!("{now}%") } else { t.to_string() };
            let b = ghost_btn(word).id(k).h(u(24.)).px(u(8.)).justify_center().cursor_pointer().when(k == "reset", |d| d.flex_1());
            let b = b.on_click(cx.listener(move |me, _, _, cx| {
                let m = sl::keep_zoom(&me.slicer_memo(), to);
                me.keep_slicer(&m, cx);
            }));
            let tip = if k == "reset" { "押すと 100% に戻ります" } else { "札の字の大きさを 10% ずつ変えます" };
            row = row.child(b.tooltip(move |w, cx| Tooltip::new(tip).build(w, cx)), Some(probe::id("sx-zoom", Some(k))));
        }
        let list = list.child(row.done(), None);
        let close = self.pop_out("sx-zoombtn".into(), cx);
        let list = select_list().id("sx-zooms").occlude().w(u(170.)).child(list.done()).on_mouse_down_out(close);
        let at = div().absolute().top(u(26.)).map(|d| if top { d.right_0() } else { d.left_0() });
        Some(at.child(drop_list(24., list, 2)))
    }

    /// 札 1 枚の枠と見出し（つかむ所・列の名・選びを外す・⋯）。high: 中身の高さの上限（上に置いたとき、見出しを残して中だけ送る）。
    fn slice_card(&self, (i, high): (usize, Option<f32>), c: &CardVm, window: &Window, cx: &mut Cx) -> Div {
        let name = |k: &str| Some(probe::id(k, Some(&c.column)));
        let at = |k: &str| gpui::ElementId::Name(format!("{k}-{}", c.column).into());
        let col = c.column.clone();
        let grip =
            div().id(at("sx-grip")).flex_none().text_size(u(12.)).text_color(hex(pal::FAINT)).cursor(CursorStyle::OpenHand).child("⋮⋮");
        let grip = grip.on_mouse_down(
            MouseButton::Left,
            cx.listener(move |me, _: &MouseDownEvent, _, cx| {
                me.slicer.hold = Some(Hold::Card(col.clone(), i));
                cx.notify();
            }),
        );
        let tip = c.label.clone();
        let label = line(c.label.clone())
            .font_weight(FontWeight::BOLD)
            .id(at("sx-name"))
            .tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx));
        let mut head = Row::new(div().flex().items_center().gap(u(6.)).min_h(u(24.)))
            .child(grip, name("sx-grip"))
            .child(div().flex_1().min_w_0().child(label), None);
        if !c.on.is_empty() {
            let col = c.column.clone();
            let b = div().id(at("sx-clr")).flex().flex_none().items_center().gap(u(5.)).h(u(22.)).px(u(8.)).rounded(u(999.)).border_1();
            let b = b.border_color(hex(pal::H_XFER)).bg(hex(pal::LL_PALE)).text_color(hex(pal::LL_TEAL_DARK)).text_size(u(12.));
            let b = b.font_weight(FontWeight::BOLD).cursor_pointer().hover(|s| s.bg(hex(pal::DANGER_BG)).text_color(hex(pal::DANGER)));
            let b =
                b.child(c.on.clone()).child("×").on_click(cx.listener(move |me, _, _, cx| me.fix_card(&col, |c, _| sl::cleared(c), cx)));
            head = head.child(b, name("sx-clr"));
        }
        let col = c.column.clone();
        let open = self.slicer.pop == Some(Pop::Card(c.column.clone()));
        let more = ghost_btn("⋯").id(at("sx-menu")).h(u(22.)).px(u(7.)).cursor_pointer();
        let more = more.when(open, |d| d.bg(hex(pal::LL_PALE)).border_color(hex(pal::H_XFER)).text_color(hex(pal::LL_TEAL_DARK)));
        let more = more.on_click(cx.listener(move |me, _, _, cx| me.slicer_pop(Pop::Card(col.clone()), cx)));
        let more =
            Row::new(div().relative().flex_none()).child(more, name("sx-menu")).done().children(self.card_menu(i, c, high.is_some(), cx));
        let col = c.column.clone();
        let rm = div().id(at("sx-rm")).flex_none().text_size(u(12.)).text_color(hex(pal::MUTED)).underline().cursor_pointer().child("外す");
        let rm = rm.hover(|s| s.text_color(hex(pal::DANGER))).on_click(cx.listener(move |me, _, _, cx| me.card_off(&col, cx)));
        let head = head.child(more, None).child(rm, name("sx-rm")).done();
        let d = div().flex().flex_col().gap(u(6.)).p(u(8.)).rounded(u(8.)).border_1().bg(hex(pal::SURFACE)).text_size(u(13.));
        let d = d.border_color(hex(if c.on.is_empty() { pal::LINE } else { pal::H_XFER })).child(head);
        let body = if c.time { self.time_body(c, high.is_some(), window, cx) } else { self.value_body(c, high, window, cx) };
        let body = div().id(at("sx-body")).flex().flex_col().gap(u(if high.is_some() { 4. } else { 6. })).children(body);
        let body = body.when_some(high, |d, h| d.max_h(u(h.max(60.))).overflow_y_scroll());
        d.child(body.when(!c.say.is_empty(), |d| {
            d.child(div().text_size(u(12.)).line_height(u(18.)).text_color(hex(pal::MUTED)).child(c.say.clone()))
        }))
    }

    /// 値で選ぶ札の中: 探す・並びの札・（すべて）・値の行・隠している 0 件。
    fn value_body(&self, c: &CardVm, high: Option<f32>, window: &Window, cx: &mut Cx) -> Vec<AnyElement> {
        let Some(Got::Values(vals, _)) = self.slicer.got.get(&c.column) else { return Vec::new() };
        let Some(card) = self.cards().into_iter().find(|x| x["column"] == c.column.as_str()) else { return Vec::new() };
        let mut out = Vec::new();
        let named =
            |d: gpui::Stateful<Div>, k: &str| Row::new(div().flex().flex_col()).child(d, Some(probe::id(k, Some(&c.column)))).done();
        let at = |k: &str| gpui::ElementId::Name(format!("{k}-{}", c.column).into());
        let mut field = None;
        let find = self.slicer.find.get(&c.column).filter(|_| vals.len() >= sl::SEARCH_FROM);
        if let Some(st) = find {
            let focused = gpui::Focusable::focus_handle(st.read(cx), cx).is_focused(window);
            let f = plain_field(st, 26., 12.5, focused);
            field = Some(Row::new(div()).child(f, Some(probe::id("sx-q", Some(&c.column)))).done());
            if high.is_none() {
                out.extend(field.take().map(|f| f.into_any_element()));
            }
        }
        if !c.order.is_empty() {
            let col = c.column.clone();
            let b =
                div().id(at("sx-ord")).flex().items_center().gap(u(5.)).text_size(u(12.)).text_color(hex(pal::H_INPUT)).cursor_pointer();
            let b = b
                .child(c.order.clone())
                .child("×")
                .on_click(cx.listener(move |me, _, _, cx| me.fix_card(&col, |c, v| sl::set_order(c, "", v), cx)));
            let hint =
                (card["order"] == "manual").then(|| div().text_size(u(12.)).text_color(hex(pal::MUTED)).child("⋮⋮ を引いて並べ替え"));
            let d = div().flex().items_center().justify_between().child(named(b, "sx-ord")).children(hint);
            out.push(d.into_any_element());
        }
        let q = self.find_text(&c.column, cx);
        let here = sl::seen(&card, vals, &q);
        let one = card["one"] == true;
        if here.len() > 1 {
            let a = sl::all_of(&card, &here);
            let col = c.column.clone();
            let mark = if one {
                radio_in(!sl::active(&card), false, pal::H_XFER)
            } else {
                checkbox_in(a.on > 0 && a.on == a.of, a.on > 0 && a.on < a.of, false, pal::H_XFER, 14.)
            };
            let word = if q.trim().is_empty() { "（すべて）" } else { "（合う値をすべて）" };
            let r = div()
                .id(at("sx-all"))
                .flex()
                .items_center()
                .gap(u(7.))
                .h(u(ROW))
                .px(u(8.))
                .rounded(u(6.))
                .bg(hex(pal::SURFACE_4))
                .cursor_pointer();
            let r = r.hover(|s| s.bg(hex(pal::LL_PALE))).font_weight(FontWeight::BOLD).child(mark).child(line(word).flex_1());
            let r = r.when(!one, |d| d.child(div().text_size(u(12.)).text_color(hex(pal::MUTED)).child(c.all.clone())));
            let r = r.on_click(cx.listener(move |me, _, _, cx| {
                let q = me.find_text(&col, cx);
                me.fix_card(
                    &col,
                    |c, v| {
                        let s = sl::seen(c, v, &q);
                        sl::toggle_all(c, &s)
                    },
                    cx,
                );
            }));
            let r = named(r, "sx-all").map(|d| if field.is_some() { d.flex_none().w(u(150.)) } else { d.flex_1().min_w_0() });
            let half = field.take().map(|f| f.flex_1().min_w_0());
            out.push(div().flex().gap(u(6.)).child(r).children(half).into_any_element());
        }
        out.extend(field.take().map(|f| f.into_any_element()));
        let n = here.len();
        if n > 0 {
            let max = here.iter().map(|v| v.count).max().unwrap_or(1).max(1);
            let (sel, manual, col) = (sl::strs(&card["sel"]), card["order"] == "manual", c.column.clone());
            let z = crate::theme::zoom();
            let rows = cx.processor(move |me: &mut ListView, r: std::ops::Range<usize>, _: &mut Window, cx: &mut Cx| {
                zoomed(z, || {
                    r.map(|i| me.value_row(&col, i, &here[i], (sel.contains(&here[i].value), one, manual), max, cx)).collect::<Vec<_>>()
                })
            });
            // 見えている行だけを描く（値が 1,000 通りあっても重くならない）
            let see = sl::rows_high(n, high.map(|h| h - self.parts_high(&card, vals, n, true)));
            let list = gpui::uniform_list(at("sx-vals"), n, rows).size_full();
            // 下に続きがあるときは、送りの棒で見せる
            let handle = self.slicer.vals.get(&c.column).filter(|_| see + 0.5 < n as f32 * STEP);
            let bar = handle.and_then(|h| self.roll(&h.0.borrow().base_handle, &c.column, window, cx));
            let list = match handle {
                Some(h) => list.track_scroll(h),
                None => list,
            };
            let list = div().flex_1().min_w_0().h_full().when(bar.is_some(), |d| d.pr(u(12.))).child(list);
            out.push(div().relative().flex().h(u(see)).child(list).children(bar).into_any_element());
            if n > SEE {
                out.push(div().text_size(u(12.)).text_color(hex(pal::MUTED)).child(format!("{n} 通り（中を送れます）")).into_any_element());
            }
        }
        if c.zero > 0 {
            let col = c.column.clone();
            let b = link_btn("出す").id(at("sx-show0")).cursor_pointer();
            let b = b.on_click(cx.listener(move |me, _, _, cx| me.fix_card(&col, |c, _| sl::set_hide0(c, false), cx)));
            let d = Row::new(div().flex().items_center().gap(u(6.)).text_size(u(12.)).text_color(hex(pal::MUTED)));
            let d = d
                .child(div().child(format!("0 件 {} 個を隠しています", c.zero)), None)
                .child(b, Some(probe::id("sx-show0", Some(&c.column))));
            out.push(d.done().into_any_element());
        }
        out
    }

    fn value_row(&self, column: &str, i: usize, v: &Val, (on, one, manual): (bool, bool, bool), max: i64, cx: &mut Cx) -> Div {
        let id = format!("{column}|{}", v.value);
        let mark = if one { radio_in(on, false, pal::H_XFER) } else { checkbox_in(on, false, false, pal::H_XFER, 14.) };
        let ink = if on {
            pal::LL_TEAL_DARK
        } else if v.count == 0 {
            pal::MUTED
        } else {
            pal::INK
        };
        let bar = div()
            .absolute()
            .left_0()
            .top_0()
            .bottom_0()
            .w(relative(v.count as f32 / max as f32))
            .bg(alpha(pal::H_XFER, if on { 0.2 } else { 0.1 }));
        let moving = matches!(&self.slicer.hold, Some(Hold::Value(c, from, _, _)) if c == column && *from == i);
        let target = matches!(&self.slicer.hold, Some(Hold::Value(c, from, _, to)) if c == column && *to == i && to != from);
        let r =
            div().id(gpui::ElementId::Name(format!("sx-v-{id}").into())).relative().flex().items_center().gap(u(7.)).h(u(ROW)).px(u(8.));
        let r = r.rounded(u(6.)).border_1().overflow_hidden().cursor_pointer().text_color(hex(ink)).when(moving, |d| d.opacity(0.45));
        let r = r
            .border_color(hex(if target {
                pal::ACCENT
            } else if on {
                pal::H_XFER
            } else {
                pal::LINE_SOFT
            }))
            // 選んだ行の枠と見分けられる薄さで
            .when(!on, |d| d.hover(|s| s.border_color(alpha(pal::H_XFER, 0.35))));
        let mut r = r.child(bar);
        if manual {
            let col = column.to_string();
            let g = div().text_color(hex(pal::FAINT)).cursor(CursorStyle::OpenHand).child("⋮⋮");
            let g = g.on_mouse_down(
                MouseButton::Left,
                cx.listener(move |me, e: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    me.slicer.hold = Some(Hold::Value(col.clone(), i, e.position.y.as_f32(), i));
                    cx.notify();
                }),
            );
            r = r.child(Row::new(div().flex_none()).child(g, Some(probe::id("sx-vgrip", Some(&id)))).done());
        }
        let tip = format!("{}: {} 件（絞り込みを外すと {} 件）", sl::shown(&v.value), v.count, v.all);
        let (col, value) = (column.to_string(), v.value.clone());
        let r = r.child(mark).child(line(sl::shown(&v.value).to_string()).flex_1().when(on, |d| d.font_weight(FontWeight::BOLD)));
        let r = r.child(div().flex_none().text_size(u(12.)).child(crate::model::fmt::num(v.count as f64)));
        let r = r.tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx));
        let r = r.on_click(cx.listener(move |me, _, _, cx| me.fix_card(&col, |c, _| sl::toggle(c, &value), cx)));
        Row::new(div().w_full().pb(u(STEP - ROW))).child(r, Some(probe::id("sx-v", Some(&id)))).done()
    }

    /// 札の ⋯: 選び方・0 件・値の並び・札の並び・外す。
    fn card_menu(&self, i: usize, c: &CardVm, top: bool, cx: &mut Cx) -> Option<Div> {
        if self.slicer.pop != Some(Pop::Card(c.column.clone())) {
            return None;
        }
        let card = self.cards().into_iter().find(|x| x["column"] == c.column.as_str())?;
        let last = self.card_keys().len().saturating_sub(1);
        // どの札の面か（面は、別の札の上に開くこともある）
        let whose = line(c.label.clone()).font_weight(FontWeight::BOLD).text_color(hex(pal::LL_TEAL_DARK));
        let whose = div().px(u(10.)).pt(u(2.)).pb(u(5.)).border_b_1().border_color(hex(pal::LINE_SOFT)).child(whose);
        let mut list = Row::new(div().flex().flex_col()).child(whose, None);
        fn part(list: &mut Row, t: &'static str) {
            let d = std::mem::replace(list, Row::new(div()));
            *list = d.child(select_group(t), None);
        }
        let add = |list: &mut Row, name: String, on: bool, act: Act, cx: &mut Cx| {
            // 名前は、札がどちらへ動くか（横に並ぶ・縦に並ぶ）で言い替える
            let id = probe::id("sx-m", Some(&name));
            let col = c.column.clone();
            let name = match name.as_str() {
                "前へ動かす" => if top { "左へ動かす" } else { "上へ動かす" }.into(),
                "後ろへ動かす" => if top { "右へ動かす" } else { "下へ動かす" }.into(),
                "先頭へ" => if top { "左の端へ" } else { "いちばん上へ" }.into(),
                "末尾へ" => if top { "右の端へ" } else { "いちばん下へ" }.into(),
                _ => name,
            };
            let opt = select_opt(name, on).id(id.clone()).cursor_pointer().on_click(cx.listener(move |me, _, _, cx| {
                me.slicer.pop = None;
                act(me, &col, cx);
            }));
            let d = std::mem::replace(list, Row::new(div()));
            *list = d.child(opt, Some(id));
        };
        if !c.time {
            let (one, hide) = (card["one"] == true, card["hide0"] == true);
            part(&mut list, "選び方");
            add(&mut list, "いくつでも選ぶ".into(), !one, Box::new(|me, k, cx| me.fix_card(k, |c, v| sl::set_one(c, false, v), cx)), cx);
            add(&mut list, "1 つだけ選ぶ".into(), one, Box::new(|me, k, cx| me.fix_card(k, |c, v| sl::set_one(c, true, v), cx)), cx);
            part(&mut list, "件数が 0 の値");
            add(
                &mut list,
                "0 件の値を隠す".into(),
                hide,
                Box::new(move |me, k, cx| me.fix_card(k, |c, _| sl::set_hide0(c, !hide), cx)),
                cx,
            );
            let now = card["order"].as_str().unwrap_or("").to_string();
            part(&mut list, "値の並び");
            for (o, t) in sl::ORDERS {
                add(&mut list, t.into(), o == now, Box::new(move |me, k, cx| me.fix_card(k, |c, v| sl::set_order(c, o, v), cx)), cx);
            }
        }
        if last > 0 {
            part(&mut list, "札の並び");
        }
        if i > 0 {
            add(&mut list, "前へ動かす".into(), false, Box::new(move |me, k, cx| me.card_to(k, i - 1, cx)), cx);
        }
        if i < last {
            add(&mut list, "後ろへ動かす".into(), false, Box::new(move |me, k, cx| me.card_to(k, i + 1, cx)), cx);
        }
        if i > 1 {
            add(&mut list, "先頭へ".into(), false, Box::new(|me, k, cx| me.card_to(k, 0, cx)), cx);
        }
        if i + 1 < last {
            add(&mut list, "末尾へ".into(), false, Box::new(move |me, k, cx| me.card_to(k, last, cx)), cx);
        }
        let close = self.pop_out(format!("sx-menu={}", c.column), cx);
        let body = pop_box(190.).px(u(0.)).py(u(5.)).child(list.done()).id("sx-cardmenu").occlude().on_mouse_down_out(close);
        Some(div().absolute().left_0().top(u(24.)).child(drop_list(22., body, 2)))
    }
}

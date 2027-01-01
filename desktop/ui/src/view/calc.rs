//! 転写・ピッチ計算の画面（段 G6-1）: 左に検索・基本情報・解析条件・結果サマリ、右に作業実績と計算の表（`calctable`）。
//! 見せる値と決まりは `model::calc`・`model::calccol`・`model::lotreport`。
//!
//! 打つたびに 0.18 秒待ってから計算し直し、答えは頼んだ順のいちばん新しい物だけを使う（速く打つと古い答えが後から届く）。

use super::calctable::{Cell, Drag};
use crate::api::{api, Hold};
use crate::memo;
use crate::model::calc::{face, Cond, Info, Sheet};
use crate::model::calccol::{widths, Memo};
use crate::model::lotreport::{self, Mark, Note, Tone};
use crate::model::screen::Status;
use crate::probe::Row;
use crate::theme::{fs, pal, u, GAP, RADIUS};
use crate::widgets::{drop_list, hex, line, long_list, ringed, rows_high, select_list, select_opt, shadow_sm};
use gpui::prelude::*;
use gpui::{div, AnyElement, Context, Div, Entity, Focusable, FontWeight, MouseDownEvent, ScrollHandle, Task, TextAlign, Window};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::scroll::Scrollbar;
use gpui_component::tooltip::Tooltip;
use serde_json::{json, Value};
use std::time::Duration;

pub(super) type Cx<'a> = Context<'a, Calc>;

/// 打ち終わりを待つ間。
const WAIT: Duration = Duration::from_millis(180);
/// 左の欄の幅。
pub(super) const LEFT: f32 = 312.;
/// 検索欄で覚えるロット番号の名前。
const LS_LOT: &str = "tpa.lastLot.v1";
/// 未入力の欄（琥珀の破線）の地と字。
const ASK: (u32, u32) = (0xfff3d9, 0x8a5a00);
/// 打てる欄の地。
pub(super) const EDIT_BG: u32 = 0xfff8ea;
/// 計算した・取り込んだ欄の地。
pub(super) const RO_BG: u32 = 0xf5f8fa;

/// 開いている面。
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Pop {
    Found,
    Cols,
    /// 見る工程（3D）
    Views,
    /// 表の選ぶセル（行・列）
    Pick(usize, &'static str),
}

pub struct Calc {
    pub(super) ui_state: Value,
    pub s: Sheet,
    pub(super) memo: Memo,
    /// 設定を読んだか（読むまでは空の表）
    ready: bool,
    pub(super) query: Entity<InputState>,
    conds: [Entity<InputState>; 4],
    /// 打っているセルと、その打つ欄（1 つを使い回す）
    pub(super) cell: Option<Cell>,
    pub(super) cell_in: Entity<InputState>,
    pub(super) pop: Option<Pop>,
    pub(super) pop_roll: ScrollHandle,
    pub(super) roll: ScrollHandle,
    left_roll: ScrollHandle,
    pub(super) drag: Option<Drag>,
    /// 候補ロールを全部見せている工程
    pub(super) cands: std::collections::HashSet<usize>,
    /// 取込の結果の 1 行と、開いているか
    pub note: Option<Note>,
    pub note_open: bool,
    pub error: Option<String>,
    pub status: Status,
    seq: u64,
    /// 次の計算が済んだら「取込完了」と言う
    took: bool,
    timer: Option<(Task<()>, Hold)>,
    /// 打つ欄に入れる字（窓が要るので、描くときに入れる）
    fill: Option<String>,
    pub(super) ask: super::lotdsp::Ask,
    pub(super) explain: super::explain::Explain,
}

impl Calc {
    pub fn new(window: &mut Window, cx: &mut Cx) -> Self {
        let query = cx.new(|cx| InputState::new(window, cx).placeholder("ロット番号（例: L7150C0）"));
        cx.subscribe_in(&query, window, |me: &mut Calc, _, ev: &InputEvent, window, cx| {
            if matches!(ev, InputEvent::PressEnter { .. }) {
                me.search(window, cx);
            }
        })
        .detach();
        let conds = Cond::ALL.map(|c| {
            let hint = if matches!(c, Cond::SoilA | Cond::SoilB) { "未入力" } else { "" };
            let st = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
            cx.subscribe(&st, move |me: &mut Calc, st, ev: &InputEvent, cx| {
                let t = st.read(cx).value().to_string();
                if matches!(ev, InputEvent::Change) && me.s.cond(c) != t.trim() {
                    me.s.set_cond(c, &t);
                    me.schedule(cx);
                }
            })
            .detach();
            st
        });
        let cell_in = cx.new(|cx| InputState::new(window, cx));
        cx.subscribe(&cell_in, |me: &mut Calc, st, ev: &InputEvent, cx| match ev {
            InputEvent::Change => {
                let (Some(at), t) = (me.cell, st.read(cx).value().to_string()) else { return };
                me.put(at, &t, cx);
            }
            InputEvent::Blur => {
                me.cell = None;
                cx.notify();
            }
            _ => {}
        })
        .detach();
        Self::cell_keys(window, cx);
        Self {
            ui_state: Value::Null,
            s: Sheet::new(&Value::Null),
            memo: Memo::default(),
            ready: false,
            query,
            conds,
            cell: None,
            cell_in,
            pop: None,
            pop_roll: ScrollHandle::new(),
            roll: ScrollHandle::new(),
            left_roll: ScrollHandle::new(),
            drag: None,
            cands: Default::default(),
            note: None,
            note_open: false,
            error: None,
            status: Status::Idle,
            seq: 0,
            took: false,
            timer: None,
            fill: None,
            ask: super::lotdsp::Ask::new(cx),
            explain: super::explain::Explain::new(),
        }
    }

    /// 設定と覚えが届いた（1 回だけ。届く前に触った物は無い）。
    pub fn boot(&mut self, config: &Value, ui_state: &Value, window: &mut Window, cx: &mut Cx) {
        if self.ready {
            return;
        }
        self.ready = true;
        self.ui_state = ui_state.clone();
        self.ask.config = config.clone();
        self.memo = Memo::of(ui_state);
        self.explain.recall(ui_state);
        self.s = Sheet::new(config);
        // 覚えたロット番号は、字のまま覚えている（JSON ではない）
        let last = ui_state["keys"][LS_LOT].as_str().unwrap_or("").to_string();
        let words = [(self.query.clone(), Sheet::query(config, &last))];
        let conds = Cond::ALL.map(|c| (self.conds[c as usize].clone(), self.s.cond(c).to_string()));
        for (st, t) in words.into_iter().chain(conds) {
            st.update(cx, |st, cx| st.set_value(t, window, cx));
        }
        cx.notify();
    }

    /// 画面を見せるとき: ほかの画面が書いた覚えを写し、すぐロット番号を打てるようにする。
    pub fn wake(&mut self, window: &mut Window, cx: &mut Cx) {
        self.query.update(cx, |st, cx| {
            st.focus(window, cx);
            st.select_all(window, cx);
        });
        if memo::catch_up(cx, &mut self.ui_state) {
            self.memo = Memo::of(&self.ui_state);
            cx.notify();
        }
    }

    pub(super) fn keep(&mut self, m: Memo, cx: &mut Cx) {
        use crate::model::calccol::{LS_ORDER, LS_SEEN};
        memo::set(cx, &mut self.ui_state, LS_SEEN, &m.seen);
        memo::set(cx, &mut self.ui_state, LS_ORDER, &m.order);
        self.memo = m;
        cx.notify();
    }

    // ---- 計算 ----

    /// セルの字を表に入れる。
    pub(super) fn put(&mut self, at: Cell, t: &str, cx: &mut Cx) {
        if self.s.edit(at.0, at.1, t) {
            self.schedule(cx);
        }
    }

    /// 打ち終わりを待って計算し直す。
    pub(super) fn schedule(&mut self, cx: &mut Cx) {
        let hold = api(cx).hold();
        let go = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(WAIT).await;
            let _ = this.update(cx, |me, cx| {
                me.timer = None;
                me.recalc(cx);
            });
        });
        self.timer = Some((go, hold));
        cx.notify();
    }

    /// マスタが変わった（検査計・ロール・巻取方向）: 工程があれば計算し直す。
    pub fn masters_changed(&mut self, cx: &mut Cx) {
        if self.s.body().is_some() {
            self.recalc(cx);
        }
    }

    /// マスタ管理を閉じた: 検査計の有無を引き直す（直したかもしれない）。
    pub fn masters_closed(&mut self, cx: &mut Cx) {
        self.s.meter.clear();
        self.ask_meter(cx);
    }

    fn recalc(&mut self, cx: &mut Cx) {
        self.seq += 1;
        let seq = self.seq;
        self.ask_meter(cx);
        self.error = None;
        cx.notify();
        let Some(body) = self.s.body() else {
            (self.s.result, self.status) = (None, if self.took { Status::Took } else { Status::Idle });
            self.took = false;
            self.retell(cx);
            return;
        };
        self.status = Status::Busy;
        let task = api(cx).send_keep(cx, "POST", "/api/calculate", String::new(), body);
        cx.spawn(async move |this, cx| {
            let got = task.await;
            let _ = this.update(cx, |me, cx| {
                if me.seq != seq {
                    return;
                }
                let took = std::mem::take(&mut me.took);
                match got.and_then(|d| d["error"].as_str().map_or(Ok(d.clone()), |e| Err(e.to_string()))) {
                    Ok(d) => (me.s.result, me.status) = (Some(d), if took { Status::Took } else { Status::Done }),
                    Err(e) => me.fail(e, cx),
                }
                me.retell(cx);
            });
        })
        .detach();
    }

    pub fn fail(&mut self, words: String, cx: &mut Cx) {
        (self.error, self.status) = (Some(words), Status::Error);
        cx.notify();
    }

    /// 表の設備のうち、検査計の有無をまだ知らない物を尋ねる（発見設備が替わったら計算し直す）。
    fn ask_meter(&mut self, cx: &mut Cx) {
        let names = self.s.unknown(None);
        if names.is_empty() {
            return;
        }
        let task = api(cx).send_keep(cx, "POST", "/api/equipment/inspection", String::new(), json!({"names": names}));
        cx.spawn(async move |this, cx| {
            let got = task.await.unwrap_or(Value::Null);
            let _ = this.update(cx, |me, cx| {
                if me.s.metered(&names, &got) {
                    me.schedule(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    // ---- 取込 ----

    /// LotDsp の画面の写し（HTML）から取り込む。via は読んだ道の言葉。
    pub fn import(&mut self, html: &str, lot: &str, via: &str, cx: &mut Cx) {
        (self.error, self.status) = (None, Status::Busy);
        let hold = api(cx).hold();
        let task = api(cx).send_keep(cx, "POST", "/api/lots/import-lotdsp", String::new(), json!({"html": html, "lot_no": lot}));
        let (lot, via) = (lot.to_string(), via.to_string());
        cx.spawn(async move |this, cx| {
            let _hold = hold;
            let got = task.await;
            let _ = this.update(cx, |me, cx| match got {
                Ok(d) if d["error"].is_null() => me.take(d, lot, via, cx),
                Ok(d) => {
                    me.note = None;
                    me.fail(d["error"].as_str().unwrap_or("取込に失敗しました").into(), cx)
                }
                Err(e) => me.fail(e, cx),
            });
        })
        .detach();
        cx.notify();
    }

    /// 読めたロット（{lot, report}）を表と計算へ（どの道で読んでも同じ）。検査計の有無を先に尋ねてから、発見設備を選ぶ。
    pub fn take(&mut self, d: Value, asked: String, via: String, cx: &mut Cx) {
        let names = self.s.unknown(Some(&d["lot"]));
        let hold = api(cx).hold();
        let ask =
            (!names.is_empty()).then(|| api(cx).send_keep(cx, "POST", "/api/equipment/inspection", String::new(), json!({"names": names})));
        cx.spawn(async move |this, cx| {
            let _hold = hold;
            let got = match ask {
                Some(t) => t.await.unwrap_or(Value::Null),
                None => Value::Null,
            };
            let _ = this.update(cx, |me, cx| {
                me.s.apply(&d["lot"]);
                me.s.metered(&names, &got);
                let no = Some(me.s.lot_no()).filter(|n| !n.is_empty()).unwrap_or(asked);
                let hm = chrono::Local::now().format("%H:%M").to_string();
                me.note = Some(lotreport::note(&d["report"], &via, &hm));
                (me.cell, me.pop, me.note_open, me.took) = (None, None, false, true);
                me.ask.done();
                me.ask_api_later(cx);
                me.cands.clear();
                memo::set_text(cx, &mut me.ui_state, LS_LOT, &no);
                me.fill = Some(no);
                me.recalc(cx);
            });
        })
        .detach();
    }

    /// 見せる値（評価関数 gpui-calc-check が、今の画面の字と突き合わせる）。
    pub fn shown(&self, window: &Window, cx: &gpui::App) -> Value {
        let f = face(&self.s, &self.memo);
        let win_w = window.viewport_size().width.as_f32() / crate::theme::zoom();
        let ws = widths(&f.cols, win_w - LEFT - 3. * GAP - 10.);
        let heads: Vec<_> = f.cols.iter().zip(ws).map(|(c, w)| json!([c.name, c.unit, w.round()])).collect();
        let rows: Vec<_> = f.lines.iter().map(|l| l.words(&f.cols)).collect();
        let s = &self.s;
        let info: Vec<_> = s.infos().iter().map(|i| json!([i.name, i.value, i.unit, i.tip])).collect();
        let founds: Vec<_> = s.founds().iter().map(|f| format!("{}{}", f.label, if f.off { "x" } else { "" })).collect();
        let conds: Vec<_> = Cond::ALL.into_iter().filter(|c| c.of(s.view)).map(|c| json!([c.name(), s.cond(c), c.unit()])).collect();
        let now = s.founds().into_iter().find(|f| f.key == s.found).map(|f| f.label);
        let note = self.note.as_ref().map(|n| {
            let chips: Vec<_> = n.chips.iter().map(|c| json!([format!("{}{}", c.icon, c.n), c.tip])).collect();
            let more: Vec<_> = n.details.iter().map(|d| d.1.clone()).collect();
            json!({"lot": n.lot, "text": n.text, "chips": chips, "details": more, "tip": n.tip, "open": self.note_open})
        });
        let panel = (self.pop == Some(Pop::Cols)).then(|| {
            let p = self.memo.panel(s.view);
            let way = |on: bool, c: &'static str| if on { c } else { "" };
            let row = |r: &crate::model::calccol::PanelRow| format!("{}{}{}{}", r.label, way(r.on, "*"), way(r.up, "▲"), way(r.down, "▼"));
            let groups: Vec<_> = p.groups.iter().map(|(n, rs)| json!([n, rs.iter().map(row).collect::<Vec<_>>()])).collect();
            json!({"title": p.title, "groups": groups, "moved": p.moved})
        });
        json!({
            "view": s.view.label(), "heads": heads, "rows": rows, "fold": f.fold.map(|b| json!([b.start, b.text])),
            "info": info, "founds": founds, "found": now, "foundTip": s.found_tip(), "thick": s.found_thickness(), "conds": conds,
            "kpis": s.kpis(), "note": note, "panel": panel, "error": self.error, "status": self.status.word(),
            "query": self.query.read(cx).value().to_string(), "lot": s.lot_no(), "cell": self.cell, "over": self.over_shown(cx), "explain": self.explain_shown(window),
        })
    }

    // ---- 左の欄 ----

    fn left(&self, window: &Window, cx: &mut Cx) -> AnyElement {
        // 送る範囲を右の表との間まで広げ、そこに送り棒を置く（中身は狭めず、カードにも重ねない）
        let d = div()
            .id("calc-left")
            .flex()
            .flex_col()
            .gap(u(if tight(window) { 7. } else { 9. }))
            .h_full()
            .w(u(LEFT + GAP))
            .pr(u(GAP))
            .overflow_y_scroll();
        let d = d.track_scroll(&self.left_roll);
        let d = d.child(self.search_card(window, cx)).child(info_card(&self.s.infos(), tight(window)));
        let d = d.child(self.cond_card(window, cx)).child(self.kpi_card(if tight(window) { 6. } else { 10. }));
        let bar = super::calctable::skin(Scrollbar::vertical(&self.left_roll).id("calc-left-roll"), pal::BG);
        let bar = div().absolute().top_0().bottom_0().left(u(LEFT)).w(u(GAP)).child(bar);
        div().relative().flex_none().w(u(LEFT)).h_full().child(d).child(bar).into_any_element()
    }

    fn search_card(&self, window: &Window, cx: &mut Cx) -> Div {
        let on = self.query.read(cx).focus_handle(cx).is_focused(window);
        let f = input_box(&self.query, (34., fs::LG, TextAlign::Left), on).flex_1().min_w_0().px(u(10.)).rounded(u(8.));
        let b = div().id("searchBtn").flex().flex_none().items_center().h(u(34.)).px(u(18.)).rounded(u(8.)).cursor_pointer();
        let b = b.bg(hex(pal::H_INPUT)).text_color(hex(pal::ON_FILL)).text_size(u(fs::MD)).font_weight(FontWeight::BOLD);
        let b = b.hover(|s| s.bg(hex(0x35577f))).child("検索").on_click(cx.listener(|me, _, w, cx| me.search(w, cx)));
        // 面が重なっている間は出さない（押した後の説明の字が、面の上に残る）
        let b = b.when(!self.ask.up(), |b| {
            b.tooltip(|w, cx| Tooltip::new("LotDsp（ロット問い合わせ）の進度情報を読み、工程を取り込みます（Enter でも検索）").build(w, cx))
        });
        let row = Row::new(div().flex().gap(u(8.)).px(u(14.)).pt(u(10.)).pb(u(if self.note.is_some() { 7. } else { 10. })));
        let row = row.child(f, Some("query".into())).child(b, Some("searchBtn".into())).done();
        card().child(row).children(self.note.as_ref().map(|n| self.note_row(n, cx)))
    }

    /// 取込の結果の 1 行（中身があれば、押すと開く）。
    fn note_row(&self, n: &Note, cx: &mut Cx) -> Div {
        let (mark, ink, bg) = match n.tone {
            Tone::Busy => ("…", pal::H_INPUT, pal::INPUT_SOFT),
            Tone::Ok => ("✓", 0x1c7c4a, 0xe3f3ea),
            Tone::Warn => ("⚠", pal::WARN_INK, 0xfff1d6),
        };
        let dot = div().flex().flex_none().items_center().justify_center().size(u(18.)).rounded(u(9.)).bg(hex(bg)).text_color(hex(ink));
        let more = !n.details.is_empty();
        let mut d = div().id("calc-note").flex().items_center().gap(u(6.)).min_h(u(24.)).px(u(4.)).mx(u(-4.)).rounded(u(6.));
        d = d.child(dot.text_size(u(11.)).font_weight(FontWeight::EXTRA_BOLD).child(mark));
        d = d.child(div().font_weight(FontWeight::BOLD).child(n.lot.clone()));
        d = d.child(div().text_color(hex(pal::MUTED)).child(line(n.text.clone())));
        for (i, c) in n.chips.iter().enumerate() {
            let (bg, ink) = match c.kind {
                Mark::Warn => (0xfff1d6, pal::WARN_INK),
                Mark::Plan => (pal::PLAIN_SOFT, pal::PLAIN_INK),
                Mark::Alias => (pal::INFO_SOFT, pal::INFO_INK),
            };
            let chip = div().id(("calc-chip", i)).flex().flex_none().items_center().gap(u(2.)).h(u(20.)).px(u(7.)).rounded(u(10.));
            let chip = chip.bg(hex(bg)).text_color(hex(ink)).text_size(u(fs::XS)).font_weight(FontWeight::BOLD);
            let tip = c.tip;
            d = d.child(chip.child(format!("{}{}", c.icon, c.n)).tooltip(move |w, cx| Tooltip::new(tip).build(w, cx)));
        }
        let tip = n.tip.clone();
        d = d.tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx));
        if more {
            let way = if self.note_open { "▴" } else { "▾" };
            d = d.cursor_pointer().hover(|s| s.bg(hex(RO_BG))).child(div().flex_1());
            d = d.child(div().text_size(u(10.)).text_color(hex(pal::MUTED)).child(way));
            d = d.on_click(cx.listener(|me, _, _, cx| {
                me.note_open = !me.note_open;
                cx.notify();
            }));
        }
        let body = (more && self.note_open).then(|| {
            let d = div().flex().flex_col().gap(u(3.)).mt(u(4.)).px(u(11.)).py(u(6.)).rounded(u(6.)).bg(hex(RO_BG));
            let one = |(warn, t): &(bool, String)| div().text_color(hex(if *warn { pal::WARN_INK } else { pal::RO_INK })).child(t.clone());
            d.text_size(u(fs::XS)).line_height(u(18.)).children(n.details.iter().map(one))
        });
        let d = Row::new(div().flex().flex_col()).child(d, Some("calc-note".into())).done();
        div().px(u(14.)).pb(u(9.)).text_size(u(fs::SM)).child(d).children(body)
    }

    fn cond_card(&self, window: &Window, cx: &mut Cx) -> Div {
        let (v, word) = (self.s.view, if self.s.view == crate::model::calccol::View::Pitch { "ピッチ" } else { "転写" });
        let note = div().ml_auto().text_size(u(fs::XS)).font_weight(FontWeight::SEMIBOLD).text_color(hex(pal::QUIET));
        let head = card_head("解析条件", pal::H_INPUT).child(note.child(format!("{word}の条件・入力で即時再計算")));
        let plain = div().flex_1().flex().justify_end().text_size(u(fs::MD)).font_weight(FontWeight::BOLD);
        let high = if tight(window) { 29. } else { 31. };
        let mut d = card().pb(u(6.)).child(head).child(field_row("発見設備No.", self.found_field(window, cx), "").min_h(u(high)));
        d = d.child(field_row("発見板厚", plain.child(self.s.found_thickness()), "mm").min_h(u(high)));
        for c in Cond::ALL.into_iter().filter(|c| c.of(v)) {
            let st = &self.conds[c as usize];
            let on = st.read(cx).focus_handle(cx).is_focused(window);
            let ask = self.s.cond(c).is_empty() && matches!(c, Cond::SoilA | Cond::SoilB);
            let f = input_box(st, (27., fs::MD, TextAlign::Right), on).w_full();
            let f = if ask && !on { f.border_dashed().border_color(hex(pal::EDIT_FOCUS)).bg(hex(ASK.0)).text_color(hex(ASK.1)) } else { f };
            let f = Row::new(div().flex_1().min_w_0()).child(f, Some(c.key().into())).done();
            d = d.child(field_row(c.name(), f, c.unit()).min_h(u(high)));
        }
        d
    }

    /// 発見設備の選び。
    fn found_field(&self, window: &Window, cx: &mut Cx) -> Div {
        let all = self.s.founds();
        let now = all.iter().find(|f| f.key == self.s.found).map_or(String::new(), |f| f.label.clone());
        let (open, tip) = (self.pop == Some(Pop::Found), self.s.found_tip());
        let b = div().id("foundEquipment").flex().items_center().w_full().h(u(27.)).px(u(8.)).rounded(u(7.)).border_1().cursor_pointer();
        let b = b.bg(hex(EDIT_BG)).border_color(hex(if open { pal::EDIT_FOCUS } else { pal::EDIT_LINE })).text_size(u(fs::MD));
        let b = b.hover(|s| s.border_color(hex(pal::EDIT_FOCUS))).font_weight(FontWeight::SEMIBOLD).child(line(now).flex_1());
        let b = b.child(div().flex_none().text_size(u(12.)).text_color(hex(pal::MUTED)).child(if open { "▴" } else { "▾" }));
        let b = b.when(!open && !tip.is_empty(), |d| d.tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx)));
        let b = b.on_click(cx.listener(|me, _, _, cx| me.toggle(Pop::Found, cx)));
        let field = Row::new(div().relative().flex_1().min_w_0()).child(b, Some("foundEquipment".into())).done();
        if !open {
            return field;
        }
        let need = 26. * all.len() as f32;
        let mut l = Row::new(div().flex().flex_col());
        for (k, f) in all.into_iter().enumerate() {
            let on = f.key == self.s.found;
            let o = select_opt(f.label, on).id(("found-opt", k));
            let o = if f.off {
                o.text_color(hex(pal::MUTED)).bg(hex(pal::SURFACE_3))
            } else {
                let key = f.key.clone();
                o.cursor_pointer().on_click(cx.listener(move |me, _, _, cx| {
                    me.pop = None;
                    me.s.pick(&key);
                    me.schedule(cx);
                }))
            };
            l = l.child(o, Some(gpui::SharedString::from(format!("opt:foundEquipment|{}", f.key))));
        }
        let high = rows_high(window, crate::theme::HEADER_H, 40.).min(26. * 12.);
        // 全部入るときは送り棒の溝を空けず、選んだ行の色を右の端まで伸ばす
        let l = div().id("found-opts").child(l.done());
        let l = if need > high { long_list(l, &self.pop_roll, high) } else { div().child(l) };
        let list = select_list().occlude().w(u(210.)).child(l).on_mouse_down_out(self.away("foundEquipment", cx));
        field.child(div().absolute().left_0().bottom_0().size_0().child(drop_list(27., list, 3)))
    }

    /// 面の外を押したら閉じる（開いたボタンを押したときは、ボタンが閉じる）。
    pub(super) fn away(&self, button: &str, cx: &mut Cx) -> impl Fn(&MouseDownEvent, &mut Window, &mut gpui::App) + 'static {
        let (me, button) = (cx.entity(), button.to_string());
        move |e, _, cx| {
            if !super::listcond::pressed(&button, e, cx) {
                me.update(cx, |me, cx| {
                    me.pop = None;
                    cx.notify();
                })
            }
        }
    }

    pub(super) fn toggle(&mut self, p: Pop, cx: &mut Cx) {
        self.pop = if self.pop.as_ref() == Some(&p) { None } else { Some(p) };
        self.cell = None;
        cx.notify();
    }

    fn kpi_card(&self, pb: f32) -> Div {
        let mut d = div().flex().gap(u(6.)).px(u(12.)).pt(u(2.)).pb(u(pb));
        for (name, v, unit) in self.s.kpis() {
            let n = div().text_size(u(20.)).line_height(u(26.)).font_weight(FontWeight::BOLD).child(v);
            let unit = div().text_size(u(fs::XS)).text_color(hex(pal::QUIET)).child(unit);
            let one = div().flex_1().px(u(10.)).py(u(6.)).rounded(u(8.)).bg(hex(RO_BG));
            let one = one.child(div().text_size(u(fs::XS)).text_color(hex(pal::MUTED)).child(name));
            d = d.child(one.child(div().flex().items_baseline().gap(u(3.)).child(n).child(unit)));
        }
        card().child(card_head("結果サマリ", pal::H_META)).child(d)
    }
}

/// 左の欄のまとまり。
fn card() -> Div {
    div().flex_none().bg(hex(pal::SURFACE)).rounded(u(RADIUS)).shadow(shadow_sm())
}

fn card_head(name: &'static str, tone: u32) -> Div {
    let d = div().flex().items_center().gap(u(6.)).px(u(14.)).pt(u(8.)).pb(u(4.)).text_size(u(fs::MD)).text_color(hex(tone));
    d.font_weight(FontWeight::BOLD).child(div().flex_none().w(u(4.)).h(u(14.)).rounded(u(2.)).bg(hex(tone))).child(name)
}

/// 名・欄・単位の 1 段。
fn field_row(name: &'static str, field: impl IntoElement, unit: &'static str) -> Div {
    let d = div().flex().items_center().gap(u(8.)).px(u(14.));
    d.child(div().flex_none().w(u(92.)).text_size(u(fs::SM)).text_color(hex(pal::MUTED)).child(name))
        .child(field)
        .child(div().flex_none().w(u(26.)).text_size(u(fs::XS)).text_color(hex(pal::QUIET)).child(unit))
}

/// 琥珀の打つ欄（.in）。字は太く。
fn input_box(st: &Entity<InputState>, (h, size, side): (f32, f32, TextAlign), on: bool) -> Div {
    let f = Input::new(st).appearance(false).w_full().px_0().text_size(u(size)).text_align(side);
    let d = div().flex().items_center().h(u(h)).px(u(8.)).rounded(u(7.)).border_1().border_color(hex(pal::EDIT_LINE));
    let d = d.bg(hex(if on { pal::EDIT_FIELD } else { EDIT_BG })).text_size(u(size)).font_weight(FontWeight::BOLD).child(f);
    if on {
        ringed(d, pal::EDIT_FOCUS)
    } else {
        d
    }
}

/// 窓が低いか（表示の下限のフル HD・150%）。左の欄を詰めて、結果の数まで 1 画面に収める。
fn tight(window: &Window) -> bool {
    window.viewport_size().height.as_f32() / crate::theme::zoom() < 800.
}

fn info_card(all: &[Info], tight: bool) -> Div {
    // 詰めるときも、名と値は寄せ、次の組との間は空ける
    let (pad, name_h, h) = if tight { ((0., 4.), 13., 16.) } else { ((3., 3.), 16., 19.) };
    let mut grid = div().flex().flex_wrap().px(u(14.)).pb(u(6.));
    for (i, v) in all.iter().enumerate() {
        let t = div().min_w_0().text_size(u(fs::LG)).line_height(u(h)).font_weight(FontWeight::BOLD).child(line(v.value.clone()));
        let unit = div().flex_none().text_size(u(fs::XS)).text_color(hex(pal::QUIET)).child(v.unit);
        let one = div().id(("calc-info", i)).w(gpui::relative(0.5)).pt(u(pad.0)).pb(u(pad.1)).pr(u(8.));
        let one = one.child(div().text_size(u(fs::XS)).line_height(u(name_h)).text_color(hex(pal::MUTED)).child(v.name));
        let one = one.child(div().flex().items_baseline().gap(u(4.)).child(t).child(unit));
        let tip = v.tip.clone();
        grid = grid.child(one.when(!tip.is_empty(), |d| d.tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx))));
    }
    card().child(card_head("基本情報", pal::H_META)).child(grid)
}

impl Render for Calc {
    fn render(&mut self, window: &mut Window, cx: &mut Cx) -> impl IntoElement {
        if let Some(t) = self.fill.take() {
            self.query.update(cx, |st, cx| st.set_value(t, window, cx));
        }
        let d = div().flex().size_full().min_h_0().gap(u(GAP)).p(u(GAP)).child(self.left(window, cx));
        d.child(self.sheet(window, cx)).when(self.drag.is_some(), |d| d.child(self.drag_ear(cx))).children(self.pull_ear(cx))
    }
}

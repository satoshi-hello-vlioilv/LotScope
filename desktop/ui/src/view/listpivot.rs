//! 一覧の集計表・グラフ（段 G4-1。今の画面の lotlist-pivot.js・lotlist-pivot.css）。
//! 件数の行の「一覧｜集計表・グラフ」で替え、いまの絞り込みに当たる全件を行・列・値で集計する。決まりは `model::pivot`、
//! 札と欄は組む所と同じ部品（`view::pvparts`・`view::dnd`）、図は `model::screen::fig`、表は送れる表（`model::ptable::Sheet`）。
//! 図の高さは、残りの高さから表の見える分を先に取って決める（今の画面は図が幅だけで高さを決め、表が画面の下へ押し出された）。

use super::dash::pcalc::BAD_WAIT;
use super::dnd::{self, Host as _, Now};
use super::list::{ListView, BAR};
use super::look::Ink;
use super::panel::{chart, with_legend, Hit, Nums};
use super::pvparts::{self as pv, Act, Host as _};
use super::{ptable, tips};
use crate::api::api;
use crate::memo;
use crate::model::compose::{fx_fold, fx_folded, FX_KEY};
use crate::model::dnd::{Lists, Role, Src, To};
use crate::model::panel::{bars_need, note_lines};
use crate::model::pivot::{Pick, Pivot, Vm, FOLD, KEY};
use crate::model::plot::heat_need;
use crate::model::ptable::{beside, cell_at, sheet, Kind, Sheet};
use crate::model::screen::{fig, Body};
use crate::model::trend::LEGEND_H;
use crate::model::{list, made, pivot, tabs, tip, visual};
use crate::probe::{Probes, Row};
use crate::theme::{fs, pal, u, zoom};
use crate::widgets::{barred, checkbox, drop_list, ghost_btn, hex, line, long_list, path_icon, select_box, shadow_sm, text_w};
use gpui::prelude::*;
use gpui::{div, AnyElement, Context, Div, Entity, FontWeight, MouseMoveEvent, ScrollHandle, Stateful, Task, Window};
use gpui_component::input::{InputEvent, InputState};
use gpui_component::tooltip::Tooltip;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

type Cx<'a> = Context<'a, ListView>;

/// 札を続けて押したとき、集計を頼むまで待つ間
const WAIT: Duration = Duration::from_millis(120);
/// カラムの欄の幅・段の間・図の枠の余白（左右の合計・上下の合計）
const FIELDS_W: f32 = 236.;
const SPACE: f32 = 8.;
const CARD: (f32, f32) = (22., 18.);
/// 図の高さ（少なくとも）と、図のあるとき表に先に渡す高さの割合
const CHART_MIN: f32 = 200.;
const TABLE_PART: f32 = 0.42;
/// 高さが足りなくて表を右に並べるときに、図に残す幅
const CHART_W_LOW: f32 = 380.;
/// 図をここまで狭めれば表が横に送らずに入るなら、狭める（行の総計が隠れない）
const CHART_W_LEAST: f32 = 300.;
/// 組み立ての文の、札のほかの幅（「ごとに、」「別の」「を出す」・入れ替え・枠の余白・右の小計と総計）
const SENT_FIXED: f32 = 470.;
/// 積んだ表に、見出しと総計のほかに少なくとも見せる行の数
const ROWS_MIN: usize = 5;
/// 縦に送る図の、送り棒の溝の幅
const SCROLL_W: f32 = 10.;
/// 図の下の知らせの段の高さ
const FOOT_H: f32 = 18.;
/// 図の箱の名（説明の札の口）
const TIPS: &str = "pv";

/// 作った表（印と、幅ごとの表。縦の送り棒が出る表と図の右に置く表は、幅を替えて組み直す）。
type Made = (String, Vec<(f32, Rc<Sheet>)>);

/// 作った図（印と、大きさごとの図）。
type Figs = (String, Vec<((f32, f32), Rc<(Body, String)>)>);

/// 集計表の画面の状態。
pub(super) struct Pane {
    pub(super) p: Pivot,
    /// 組み方のプリセット（すぐに見る・組み方 ▾）
    pub(super) kit: super::pvpreset::Kit,
    dnd: dnd::State,
    focus: gpui::FocusHandle,
    search: Entity<InputState>,
    /// ヒストグラムの区間の幅の欄と、いま入れてある字
    bin: Entity<InputState>,
    bin_now: String,
    /// 値の計算の式の欄（値ごと）
    exprs: Vec<Entity<InputState>>,
    /// 式の欄ごとの、いま指している値（集計と列）
    named: Vec<String>,
    pub(super) scroll: ScrollHandle,
    fields: ScrollHandle,
    /// 縦に送る図（行の多い横棒）
    chart_at: ScrollHandle,
    /// 作った表（答え・組み方・幅が替わるまで作り直さない）
    made: RefCell<Made>,
    /// 作った図（答え・組み方が替わるまで、大きさごとに。指を動かすたびに作り直さない）
    figs: RefCell<Figs>,
    /// 図と表を置く所の大きさ（描いて測る）
    room: (f32, f32),
    /// 答えの番号（追い越された古い答えを捨てる・表の作り直しの印）と、いまの一覧の読みで頼んだか
    seq: usize,
    turn: usize,
    pub(super) asked: bool,
    /// 表を替えて、その表の列をまだ読んでいない
    pub(super) unknown: bool,
    /// カラムが着く前に選んだ図の形
    form: Option<String>,
    /// カラムが着いたら値（字なら行）に置く列（計算列の窓の「集計表で値に置く」）
    put: Option<String>,
    /// 形を選んで足した物の知らせ（次に組み替えるまで出す）と、低い窓で値の計算の段を開いているか
    said: String,
    band: bool,
    /// いちばん後に頼んだ集計の印（表・写し・計算列など）と、表の行を決める物（絞り込み・月・段）
    sent: (String, String),
    wait: Option<Task<()>>,
    bad: Option<Task<()>>,
    tip: Option<tip::Tip>,
}

impl Pane {
    pub(super) fn new(window: &mut Window, cx: &mut Cx) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx));
        cx.subscribe(&search, |me: &mut ListView, st, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change) {
                me.pivot.p.comp.q = st.read(cx).value().to_string();
                cx.notify();
            }
        })
        .detach();
        let bin = cx.new(|cx| InputState::new(window, cx));
        cx.subscribe(&bin, |me: &mut ListView, st, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                let t = st.read(cx).value().replace(',', "");
                me.pivot_bin(t.trim().parse().ok(), cx);
            }
        })
        .detach();
        let mut expr = |i: usize| {
            let st = cx.new(|cx| InputState::new(window, cx).placeholder("例: ÷1000"));
            cx.subscribe(&st, move |me: &mut ListView, st, ev: &InputEvent, cx| {
                let now = matches!(ev, InputEvent::PressEnter { .. } | InputEvent::Blur);
                if now || matches!(ev, InputEvent::Change) {
                    let v = st.read(cx).value().to_string();
                    me.pivot_expr(i, &v, now, cx);
                }
            })
            .detach();
            st
        };
        let exprs = (0..crate::model::compose::LIST_MEASURES).map(&mut expr).collect();
        let kit = super::pvpreset::Kit::new(window, cx);
        Self {
            p: Pivot::default(),
            kit,
            dnd: dnd::State::default(),
            focus: cx.focus_handle(),
            search,
            bin,
            bin_now: String::new(),
            exprs,
            named: vec![String::new(); crate::model::compose::LIST_MEASURES],
            scroll: ScrollHandle::new(),
            fields: ScrollHandle::new(),
            chart_at: ScrollHandle::new(),
            made: RefCell::default(),
            figs: RefCell::default(),
            room: (0., 0.),
            seq: 0,
            turn: 0,
            asked: false,
            unknown: false,
            form: None,
            put: None,
            said: String::new(),
            band: false,
            sent: Default::default(),
            wait: None,
            bad: None,
            tip: None,
        }
    }
}

/// 押した物（組む部品の外の物）。
#[derive(Clone, Debug)]
enum Do {
    See(bool),
    Toggle(&'static str),
    Clear,
    Pick,
    Form(String),
    /// 値の計算の段を開く・畳む
    Band(bool),
    Month(String),
    /// 区間の幅を自動に戻す
    BinAuto,
}

fn press(d: Div, id: &str, a: Do, cx: &mut Cx) -> Stateful<Div> {
    d.id(gpui::SharedString::from(id.to_string())).cursor_pointer().on_click(cx.listener(move |me, _, _, cx| me.pivot_do(a.clone(), cx)))
}

impl dnd::Host for ListView {
    fn dnd(&self) -> &dnd::State {
        &self.pivot.dnd
    }

    fn dnd_mut(&mut self) -> &mut dnd::State {
        &mut self.pivot.dnd
    }

    fn dnd_now(&self, _: &str) -> Option<Now> {
        let c = &self.pivot.p.comp;
        let l = c.dnd_lists();
        let slots = Role::ALL.into_iter().map(|r| (r, l.get(r).len())).collect();
        self.pivot.p.on.then(|| (l, c.dnd_max(), slots))
    }

    fn dnd_focus(&self, _: &str) -> &gpui::FocusHandle {
        &self.pivot.focus
    }

    fn dnd_apply(&mut self, _: &'static str, src: &Src, (to, trash): (Option<To>, bool), _: &mut Window, cx: &mut Cx) {
        self.pivot.p.comp.sel = None;
        let (changed, msg) = self.pivot.p.comp.dnd_drop(src, to, trash);
        self.pivot_say(&msg, cx);
        if changed {
            self.pivot_changed(cx);
        }
    }

    fn dnd_set(&mut self, _: &'static str, l: Lists, msg: Option<String>, _: &mut Window, cx: &mut Cx) {
        self.pivot.p.comp.set_lists(l);
        self.pivot_say(&msg.unwrap_or_default(), cx);
        self.pivot_changed(cx);
    }

    fn dnd_say(&mut self, msg: &str, cx: &mut Cx) {
        self.pivot_say(msg, cx);
    }
}

impl pv::Host for ListView {
    const SCOPE: &'static str = "pv";
    const BOXED: bool = true;
    const FX_NEW: &'static str = "＋ 一覧の列を作る";
    const FX_SUB: &'static str = "一覧の表示列で作った列";

    fn pv_act(&mut self, a: Act, window: &mut Window, cx: &mut Cx) {
        if self.dnd_ate() {
            return;
        }
        let c = &mut self.pivot.p.comp;
        let open = c.sel.take();
        let r = match a {
            Act::Add(role, col) if role == "vals" => c.add_value(&col),
            Act::Add(role, col) => c.add_dim(&role, &col),
            Act::X(role, i) => {
                c.remove_dim(&role, i);
                Ok(())
            }
            Act::Mx(i) => {
                c.remove_value(i);
                Ok(())
            }
            Act::Swap => {
                c.swap();
                Ok(())
            }
            Act::Pick(name, k) => return self.pivot_pick(&name, &k, cx),
            Act::Quick(i, q) => {
                c.quick(i, q, &Value::Null);
                Ok(())
            }
            Act::Dec(i, d) => {
                c.set_dec(i, d);
                Ok(())
            }
            Act::Sel(n) => {
                c.sel = (open.as_ref() != Some(&n)).then_some(n);
                return cx.notify();
            }
            Act::ClearSearch => {
                c.q.clear();
                self.pivot.search.update(cx, |f, cx| f.set_value("", window, cx));
                return cx.notify();
            }
            Act::FxFold => {
                let m = fx_fold(&self.ui_state, FOLD);
                memo::set(cx, &mut self.ui_state, FX_KEY, &m);
                return cx.notify();
            }
            Act::FxNew => {
                if self.panel.is_none() {
                    self.open_panel(window, cx);
                }
                return self.add_made(cx);
            }
            Act::FxOpen(col) | Act::FxFix(col) => {
                self.last_col = Some(col);
                return self.open_panel(window, cx);
            }
            Act::Word(_) => return,
        };
        match r {
            Ok(()) => self.pivot_changed(cx),
            Err(m) => self.pivot_say(&m, cx),
        }
    }

    fn pv_sel(&self) -> Option<&str> {
        self.pivot.p.comp.sel.as_deref()
    }

    fn pv_opts(&self, name: &str) -> (Vec<crate::model::compose::Opt>, String) {
        self.pivot.p.opts(name)
    }
}

impl ListView {
    /// 集計表を見ているか。
    pub(super) fn pivoting(&self) -> bool {
        self.pivot.p.on
    }

    /// 覚えた組み方を読む（表が決まった・替わった・見方を呼び出した）。
    pub(super) fn pivot_load(&mut self) {
        let mut p = Pivot::load(&tabs::memo(&self.ui_state, KEY), &self.scope());
        p.set_beside(&self.work_beside());
        let q = std::mem::take(&mut self.pivot.p.comp.q);
        self.pivot.p = p;
        self.pivot.p.comp.q = q;
        // 待っている集計も捨てる（新しい表の名と前の表の計算列で頼む筋道があった）
        self.pivot.wait = None;
        (self.pivot.asked, self.pivot.tip) = (false, None);
        self.pivot.seq += 1;
        self.pivot.turn += 1;
        self.pivot.scroll.set_offset(Default::default());
        self.pivot.bad = None;
        self.pivot.form = None;
        self.pivot.said.clear();
        self.pivot.band = false;
    }

    /// 組み方をまるごと入れ替える（保存した見方を呼び出した。集計は、続く一覧の読み直しが頼む）。
    pub(super) fn pivot_put(&mut self, st: &Value, cx: &mut Cx) {
        if self.pivot.p.state() != *st {
            let mut all = tabs::memo(&self.ui_state, KEY);
            if !all.is_object() {
                all = json!({});
            }
            all[self.scope()] = st.clone();
            memo::set(cx, &mut self.ui_state, KEY, &all);
        }
        self.pivot_load();
    }

    pub(super) fn pivot_keep(&mut self, cx: &mut Cx) {
        let all = self.pivot.p.keep(&tabs::memo(&self.ui_state, KEY));
        memo::set(cx, &mut self.ui_state, KEY, &all);
    }

    /// 知らせ（件数の行に出す）。
    pub(super) fn pivot_say(&mut self, m: &str, cx: &mut Cx) {
        if !m.is_empty() {
            self.tell(m, cx);
        }
        cx.notify();
    }

    /// 形を選んで足した物の知らせ（集計表を見ている間だけ。件数の段では途中で切れた）。
    pub(super) fn pivot_said(&self) -> Option<&str> {
        (self.pivot.p.on && !self.pivot.said.is_empty()).then_some(self.pivot.said.as_str())
    }

    /// 集計表の上に出す知らせ（次に組み替えるまで残る）。
    pub(super) fn pivot_note(&mut self, t: &str) {
        self.pivot.said = t.into();
    }

    /// 組み方が替わった: 覚えて、少し待ってから集計し直す（続けて押すと 1 回にまとまる）。
    pub(super) fn pivot_changed(&mut self, cx: &mut Cx) {
        // 打ちかけの式を責めるまでの待ちは、その値の物（値を外すと、隣の値の誤りになった）
        self.pivot.bad = None;
        self.pivot.said.clear();
        self.pivot_keep(cx);
        self.pivot_ask(WAIT, cx);
    }

    /// 見せ方だけが替わった: 覚えて描き直す。
    fn pivot_repaint(&mut self, cx: &mut Cx) {
        self.pivot_keep(cx);
        self.pivot.p.hold_look();
        self.pivot.turn += 1;
        cx.notify();
    }

    /// 集計の式に使う計算列（一覧の表示列で作った列の全部）。
    fn pivot_calc(&self) -> Option<Value> {
        let l = self.layout();
        let all: Vec<&str> = self.names.iter().filter(|c| !self.raw.contains(c)).map(String::as_str).collect();
        made::asked(&l, &self.raw, &all)
    }

    /// 表示名（一覧の見出しと同じ）。
    pub(super) fn label_of(&self) -> impl Fn(&str) -> String {
        let l = self.layout();
        move |c: &str| l.label(c).to_string()
    }

    /// 一覧が読み直された・組み方が替わった。集計表を見ていて、列が分かっているときだけ頼む。
    pub(super) fn pivot_ask(&mut self, wait: Duration, cx: &mut Cx) {
        if !self.pivot.p.on || self.raw.is_empty() {
            return;
        }
        let beside = self.work_beside();
        self.pivot.p.set_beside(&beside);
        if self.pivot.unknown {
            // 一覧の答えが着いたら頼む（前の表の列で計算列を決めて頼み、「集計できませんでした」が一瞬出る筋道があった）
            self.pivot.p.busy = self.pivot.p.has_rows();
            return;
        }
        self.kit_read(false, cx);
        self.pivot.asked = true;
        self.pivot.seq += 1;
        self.pivot.p.busy = self.pivot.p.has_rows();
        // 待っている間も「まだ済んでいない」に数える（撮影と突き合わせの道具が、集計の前の画面を読まない）
        let hold = api(cx).hold();
        self.pivot.wait = Some(cx.spawn(async move |this, cx| {
            if !wait.is_zero() {
                cx.background_executor().timer(wait).await;
            }
            let _ = this.update(cx, |me, cx| me.pivot_send(cx));
            drop(hold);
        }));
        cx.notify();
    }

    /// 一覧の読みで新しい写し（取り込み直し）が分かった: 前の写しの印で頼んでいたら、頼み直す（前の写しの「計算の前」の総計と、
    /// カラムの種類の数が残った）。
    pub(super) fn pivot_fresh(&mut self, cx: &mut Cx) {
        if self.pivot.sent.0 != self.pivot_sig() {
            self.pivot_ask(Duration::ZERO, cx);
        }
    }

    /// 計算列の窓の「集計表で値に置く」: 集計表へ移り、カラムが着いたら置く。
    pub(super) fn pivot_use(&mut self, col: String, cx: &mut Cx) {
        self.pivot.put = Some(col);
        self.pivot_do(Do::See(true), cx);
    }

    fn pivot_placed(&mut self, cx: &mut Cx) {
        let Some(col) = self.pivot.put.take() else { return };
        let (lot, label) = (self.lot.clone(), self.label_of());
        match self.pivot.p.place(&col, &lot, &label) {
            Ok(said) => {
                self.pivot_changed(cx);
                self.pivot_say(&said, cx);
            }
            Err(why) => {
                self.pivot_say(&why, cx);
                self.pivot_note(&why);
            }
        }
    }

    /// カラムの手がかりを読み直す印（表・写し・計算列・日付の列）。
    fn pivot_sig(&self) -> String {
        format!("{}\u{1}{}\u{1}{:?}\u{1}{:?}", self.table, self.source["copiedAt"], self.pivot_calc(), self.cond.dates)
    }

    fn pivot_send(&mut self, cx: &mut Cx) {
        let sent = self.sent_all("", "");
        let base = crate::api::q(&list::narrow(&self.table, &self.search, &sent));
        let calc = self.pivot_calc();
        let sig = self.pivot_sig();
        let seq = self.pivot.seq;
        // カラムの手がかり（表・写し・計算列が替わったときだけ）
        if sig != self.pivot.p.sig {
            let text = calc.as_ref().map(Value::to_string);
            let mut q = vec![("fields", "1"), ("table", self.table.as_str())];
            q.extend(text.as_deref().map(|t| ("calc", t)));
            let task = self.call(cx, "GET", "/pivot", crate::api::q(&q));
            cx.spawn(async move |this, cx| {
                let got = task.await;
                let _ = this.update(cx, |me, cx| {
                    // 読んでいる間に表・写し・計算列が替わっていたら捨てる（もう一度頼まれている。遅れて着いた古い答えで上書きしない）
                    if sig != me.pivot_sig() {
                        return;
                    }
                    match got {
                        Ok(d) if d["error"].is_null() => {
                            let label = me.label_of();
                            me.pivot.p.set_fields(&d, &me.cond.dates, &label, me.pivot_calc().as_ref());
                            me.pivot.p.sig = sig;
                            me.kit_fit(cx);
                            me.pivot_placed(cx);
                        }
                        other => me.pivot.p.comp.err = words(other, "カラムを読めませんでした"),
                    }
                    if let Some(k) = me.pivot.form.take().filter(|_| me.pivot.p.comp.fields.is_some()) {
                        me.pivot_do(Do::Form(k), cx);
                    }
                    cx.notify();
                });
            })
            .detach();
        } else {
            self.pivot_placed(cx);
        }
        if !self.pivot.p.has_rows() {
            (self.pivot.p.answer, self.pivot.p.shown) = (None, None);
            (self.pivot.p.busy, self.pivot.p.err) = (false, String::new());
            // 次に行を入れたときは、表も図も先頭から（前に送った所が残り、途中の行から出た）
            self.pivot.sent = Default::default();
            return cx.notify();
        }
        self.pivot.p.comp.p["calc"] = calc.unwrap_or(Value::Null);
        let sig = self.pivot_sig();
        self.pivot.p.narrowed(&sig, &base);
        // 並ぶ行が替わったら、表は先頭から（送ったままだと、終わりの方の行から出た）
        let rows = self.pivot.p.rows_sig();
        if self.pivot.sent.1 != rows {
            self.pivot.scroll.set_offset(Default::default());
            self.pivot.chart_at.set_offset(Default::default());
        }
        self.pivot.sent = (sig, rows);
        let task = self.call(cx, "GET", "/pivot", self.pivot.p.query(&base));
        cx.spawn(async move |this, cx| {
            let got = task.await;
            let _ = this.update(cx, |me, cx| {
                if me.pivot.seq != seq {
                    return;
                }
                me.pivot.turn += 1;
                // 前の答えの説明の札（古い数）を残さない
                me.pivot.tip = None;
                match got {
                    Ok(d) if d["error"].is_null() => {
                        let label = me.label_of();
                        me.pivot.p.set_answer(d, &label);
                    }
                    other => me.pivot_fail(words(other, "集計できませんでした")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// 読めなかった（前の答えは消す: いまの組み方の答えに見えないように）。
    pub(super) fn pivot_fail(&mut self, why: String) {
        // 飛んでいる集計の答えで、この知らせを消さない
        self.pivot.seq += 1;
        let p = &mut self.pivot.p;
        (p.answer, p.shown, p.busy, p.err) = (None, None, false, why);
    }

    /// 表示名が替わった（集計は頼み直さない）。
    pub(super) fn pivot_rename(&mut self, cx: &mut Cx) {
        let label = self.label_of();
        self.pivot.p.rename(&label);
        if let Some(d) = self.pivot.p.comp.fields.take() {
            let calc = self.pivot_calc();
            self.pivot.p.set_fields(&d, &self.cond.dates.clone(), &label, calc.as_ref());
            self.kit_fit(cx);
        }
        self.pivot.turn += 1;
        // 計算列が増えた・式が替わったときだけ、カラムから読み直す（打っている間は待つ）
        if self.pivot.asked && self.pivot_sig() != self.pivot.p.sig {
            self.pivot_ask(BAD_WAIT, cx);
        }
    }

    /// 値の計算の式の欄（i は値の番号。now は Enter・欄を出た）。
    fn pivot_expr(&mut self, i: usize, v: &str, now: bool, cx: &mut Cx) {
        self.pivot.bad = None;
        match self.pivot.p.comp.typed(i, v, now, &Value::Null) {
            Some(true) => self.pivot_changed(cx),
            Some(false) => {}
            None => {
                let v = v.to_string();
                self.pivot.bad = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(BAD_WAIT).await;
                    let _ = this.update(cx, |me, cx| {
                        let _ = me.pivot.p.comp.typed(i, &v, true, &Value::Null);
                        cx.notify();
                    });
                }));
            }
        }
        cx.notify();
    }

    /// 区間の幅を決めた（None は自動）。読めない字・替わらない幅は、いまの幅の字に戻す。
    fn pivot_bin(&mut self, w: Option<f64>, cx: &mut Cx) {
        self.pivot.bin_now.clear();
        if self.pivot.p.set_bin(w) {
            self.pivot_changed(cx);
        } else {
            cx.notify();
        }
    }

    /// 選ぶ欄で選んだ（まとめ方・集計のしかた・グラフにする値・月）。
    fn pivot_pick(&mut self, name: &str, k: &str, cx: &mut Cx) {
        let p = &mut self.pivot.p;
        if name == "pv-month" {
            p.set_month(k);
        } else if name == "pv-at" {
            p.set_at(k.parse().unwrap_or(0));
            return self.pivot_repaint(cx);
        } else if let Some((role, i)) = name.strip_prefix("pv-part=").and_then(|x| x.split_once(':')) {
            p.comp.set_part(role, i.parse().unwrap_or(usize::MAX), k);
        } else if let Some(i) = name.strip_prefix("pv-agg=").and_then(|i| i.parse().ok()) {
            p.comp.set_agg(i, k);
        }
        self.pivot_changed(cx);
    }

    fn pivot_do(&mut self, a: Do, cx: &mut Cx) {
        let p = &mut self.pivot.p;
        p.comp.sel = None;
        match a {
            Do::See(on) => {
                p.on = on;
                (p.pick, self.pivot.tip) = (false, None);
                self.pivot_keep(cx);
                // 一覧の道具の開いている面は、集計表の上に残さない
                self.shut_tools(cx);
                self.pivot_ask(Duration::ZERO, cx);
                cx.notify();
            }
            Do::Toggle(k) => {
                if p.toggle(k) {
                    self.pivot_changed(cx);
                } else {
                    self.pivot_repaint(cx);
                }
            }
            Do::Clear => {
                p.clear();
                self.pivot_changed(cx);
            }
            Do::Month(k) => {
                p.set_month(&k);
                self.pivot_changed(cx);
            }
            Do::BinAuto => self.pivot_bin(None, cx),
            Do::Pick => {
                p.pick = !p.pick;
                self.kit_esc();
                cx.notify();
            }
            Do::Band(on) => {
                self.pivot.band = on;
                cx.notify();
            }
            Do::Form(k) => {
                p.pick = false;
                if p.comp.fields.is_none() {
                    // カラムがまだ着いていない: 着いてから替える（足す段を選べず、「数のカラムがありません」と違う訳を言った）
                    self.pivot.form = Some(k);
                    return cx.notify();
                }
                let lot = self.lot.clone();
                let label = self.label_of();
                match self.pivot.p.set_chart(&k, &lot, &label) {
                    Ok((ask, said)) => {
                        self.pivot_say(&said, cx);
                        if ask {
                            self.pivot_changed(cx);
                        } else {
                            self.pivot_repaint(cx);
                        }
                        self.pivot.said = said;
                    }
                    Err(m) => self.pivot_say(&m, cx),
                }
            }
        }
    }

    /// Esc: 引いている札・開いている面を閉じる。→ 受けたか。
    pub(super) fn pivot_esc(&mut self, cx: &mut Cx) -> bool {
        if !self.pivot.p.on {
            return false;
        }
        let p = &mut self.pivot.p;
        let shut = std::mem::take(&mut p.pick) || p.comp.sel.take().is_some();
        let shut = shut || self.kit_esc();
        if shut {
            cx.notify();
        }
        self.dnd_cancel(cx) || shut
    }

    /// 式の欄を、いまの組み方の式にそろえる（打っている欄・読めない字の欄はそのまま）。
    pub(super) fn pivot_sync(&mut self, window: &mut Window, cx: &mut Cx) {
        // 一覧へ移っても、待たせた書き込みは進める
        self.kit_sync(window, cx);
        if !self.pivot.p.on {
            return;
        }
        let width = self.pivot.p.bin().map_or(String::new(), |b| crate::model::fmt::num(b.0));
        if self.pivot.bin_now != width {
            self.pivot.bin.update(cx, |f, cx| f.set_value(width.clone(), window, cx));
            self.pivot.bin_now = width;
        }
        let ms = self.pivot.p.body()["measures"].as_array().cloned().unwrap_or_default();
        for (i, st) in self.pivot.exprs.clone().iter().enumerate() {
            let want = ms.get(i).and_then(|m| m["expr"].as_str()).unwrap_or("").to_string();
            // 欄の値が入れ替わった（外した・並べ替えた・集計を替えた）: 打ちかけの字と誤りは前の値の物なので、焦点があっても捨てる
            let who = ms.get(i).map(|m| format!("{}|{}", m["agg"], m["column"])).unwrap_or_default();
            if self.pivot.named[i] != who {
                self.pivot.named[i] = who;
                self.pivot.p.comp.pc_bad.remove(&i);
                if st.read(cx).value() != want.as_str() {
                    st.update(cx, |f, cx| f.set_value(want, window, cx));
                }
                continue;
            }
            let on = gpui::Focusable::focus_handle(st.read(cx), cx).is_focused(window);
            if !on && !self.pivot.p.comp.pc_bad.contains_key(&i) && st.read(cx).value() != want.as_str() {
                st.update(cx, |f, cx| f.set_value(want, window, cx));
            }
        }
    }

    /// 作った表（無ければ作る）。
    fn pivot_sheet(&self, w: f32, window: &Window) -> Option<Rc<Sheet>> {
        let d = self.pivot.p.shown.as_ref()?;
        let p = self.pivot.p.panel();
        let key = format!("{}|{}|{}", self.pivot.turn, zoom(), p["visual"]);
        let mut kept = self.pivot.made.borrow_mut();
        if kept.0 != key {
            *kept = (key, Vec::new());
        }
        if let Some(i) = kept.1.iter().position(|x| x.0 == w) {
            // 突き合わせに出すのは、いちばん後に使った表
            let x = kept.1.remove(i);
            kept.1.push(x);
        } else {
            let made = sheet(&p, d, w, &|t, z, b| text_w(window, t, z, b))?;
            if kept.1.len() > 3 {
                kept.1.remove(0);
            }
            kept.1.push((w, Rc::new(made)));
        }
        kept.1.last().map(|x| x.1.clone())
    }

    fn pivot_vm(&self, size: (usize, usize)) -> Vm {
        self.pivot.p.vm(fx_folded(&self.ui_state, FOLD), size, &self.label_of())
    }

    /// 突き合わせに出す値（見せる値と、表の見出し・見えている行）。集計表を見ていないときは無い。
    pub(super) fn pivot_out(&self) -> Option<Value> {
        if !self.pivot.p.on {
            return None;
        }
        let kept = self.pivot.made.borrow();
        let s = kept.1.last().map(|x| &x.1).filter(|_| self.pivot.p.shown.is_some());
        let mut v = json!(self.pivot_vm(s.map_or((0, 0), |s| s.size)));
        v["kit"] = json!(self.kit_vm());
        if let Some(s) = s {
            let heads: Vec<_> = s.t.heads.iter().map(|h| [h.text.clone(), h.small.clone()]).collect();
            let row = |(r, cells): (&crate::model::ptable::Row, &Vec<(usize, crate::model::ptable::Cell)>)| {
                let names = r.names.iter().map(|n| n.text.clone()).filter(|t| !t.is_empty());
                names.chain((0..s.t.cols.len()).map(|k| cell_at(cells, k).text.clone())).collect::<Vec<_>>()
            };
            v["table"] = json!({"heads": heads, "count": s.t.rows.len(), "rows": s.t.rows.iter().zip(&s.cells).take(30).map(row).collect::<Vec<_>>()});
        }
        Some(v)
    }

    /// 「一覧｜集計表・グラフ」の切り替え（件数の行）。
    pub(super) fn pivot_switch(&self, cx: &mut Cx) -> Div {
        let mut d = Row::new(div().flex().flex_none().rounded(u(7.)).border_1().border_color(hex(pal::LINE)).overflow_hidden());
        for (on, name, id, why) in [
            (false, "一覧", "list", "行を 1 つずつ並べます"),
            (true, "集計表・グラフ", "pivot", "いまの絞り込みに当たる全件を、行・列・値で集計し、表とグラフにします"),
        ] {
            let now = self.pivot.p.on == on;
            let b = div().flex().items_center().h(u(26.)).px(u(11.)).text_size(u(12.5)).font_weight(FontWeight::BOLD).child(line(name));
            // 端の札は、枠の丸みに合わせて自分も丸める（枠で切っても、四角い地の角が外へ出る）
            let b = if on { b.rounded_r(u(6.)) } else { b.rounded_l(u(6.)) };
            let b = if now {
                b.bg(hex(pal::H_INPUT)).text_color(hex(pal::ON_FILL))
            } else {
                b.bg(hex(pal::SURFACE)).text_color(hex(pal::H_META)).hover(|s| s.bg(hex(pal::SURFACE_4)))
            };
            let id = format!("pv-view={id}");
            let b = press(b, &id, Do::See(on), cx).tooltip(move |w, cx| Tooltip::new(why).build(w, cx));
            d = d.child(b, Some(id.into()));
        }
        d.done()
    }

    /// 集計表の全体（左にカラムの欄・右に文と図と表）。大きさは一覧の表の箱と同じ。
    pub(super) fn pivot_box(&mut self, (w, h): (f32, f32), window: &mut Window, cx: &mut Cx) -> AnyElement {
        let main_w = w - FIELDS_W - 10.;
        // 縦の送り棒が出る表は、その幅を先に引いて組む（後から足すと、要らない横の送り棒が出る）
        let sheet = self.pivot_sheet(main_w - 2., window).and_then(|s| {
            let tall = s.whole().1 > self.pivot.room.1 * TABLE_PART;
            if tall && s.whole().0 > main_w - 2. - BAR {
                self.pivot_sheet(main_w - 2. - BAR, window)
            } else {
                Some(s)
            }
        });
        let v = self.pivot_vm(sheet.as_ref().map_or((0, 0), |s| s.size));
        let on = |f: &Entity<InputState>, cx: &Cx| gpui::Focusable::focus_handle(f.read(cx), cx).is_focused(window);
        let search = pv::search_box(&self.pivot.search, on(&self.pivot.search, cx), cx);
        let list = pv::field_list(&*self, Some(&v.fields), cx);
        // 送る箱は札の並びの外に置く（同じ箱だと、札の置き場が控えられない）
        let list = div().id("pv-fields").size_full().child(list);
        let cap = div()
            .child(div().text_size(u(13.)).font_weight(FontWeight::BOLD).child("カラム"))
            .child(note_text("［行］［列］［値］を押すか、右の文へ引くと入ります。ここへ戻すと外れます"));
        let aside = Row::new(div().flex().flex_col().flex_none().w(u(FIELDS_W)).h(u(h)).gap(u(6.)).p(u(8.)))
            .child(cap, None)
            .child(search, Some("pv-search".into()))
            .child(div().flex_1().min_h_0().child(long_list(list, &self.pivot.fields, h).size_full()), None)
            .done()
            .rounded(u(10.))
            .border_1()
            .border_color(hex(pal::LINE))
            .bg(hex(pal::SURFACE_1));
        let aside = dnd::trash(aside, &self.pivot.dnd, Self::SCOPE);
        let band = v.band.as_ref().map(|b| {
            // 低い窓で値が 3 つ以上、どれも素の数なら 1 段に畳む（段が縦に積み重なり、図と表が数行しか残らなかった）
            let foldable = b.items.len() >= 3 && h < 600. && b.items.iter().all(|it| it.plain());
            let title = || pv::band_title().line_height(u(26.));
            if foldable && !self.pivot.band {
                let names = b.items.iter().map(|it| it.name.as_str()).collect::<Vec<_>>().join("・");
                let names = line(names).flex_1().min_w_0().truncate().text_size(u(12.5)).text_color(hex(pal::H_META));
                let open = press(ghost_btn("計算・小数の桁を決める ▾").h(u(26.)), "pv-band", Do::Band(true), cx);
                let d = Row::new(pv::band_box().flex_row().items_center().gap(u(12.)));
                return d.child(title(), None).child(names, None).child(open, Some("pv-band".into())).done();
            }
            // 見出しは左に置き（表に渡せる高さが 1 段分増える）、値の段は名前の幅をそろえて、欄と札を縦にそろえる
            let name_w = b.items.iter().map(|it| text_w(window, &it.name, 13., true)).fold(0., f32::max).ceil() + 1.;
            let mut d = Row::new(div().flex().flex_col().flex_1().min_w_0().gap(u(3.)));
            for it in &b.items {
                let Some(st) = self.pivot.exprs.get(it.i).cloned() else { continue };
                let ring = on(&st, cx);
                d = d.child(pv::band_item(it, &st, (ring, Some(name_w)), cx).done(), None);
            }
            let d = Row::new(pv::band_box().flex_row().items_start().gap(u(12.))).child(title(), None).child(d.done(), None);
            let shut = foldable.then(|| press(ghost_btn("畳む ▴").h(u(26.)), "pv-band", Do::Band(false), cx));
            d.children(shut.map(|x| (x, Some("pv-band".into())))).done()
        });
        let out = if v.empty {
            empty_box().children(self.kit_big(cx)).into_any_element()
        } else {
            self.pivot_figures(sheet.as_deref(), &v, window, cx)
        };
        let main = Row::new(div().flex().flex_col().flex_1().min_w_0().h(u(h)).gap(u(SPACE)))
            .child(self.pivot_sentence(&v, main_w, window, cx), None)
            .children(band.map(|b| (b, None)))
            .child(self.pivot_forms(&v, main_w, on(&self.pivot.bin, cx), window, cx), None)
            .children(self.pivot_said().map(|t| {
                let brief = pivot::brief_said(t, &|x| text_w(window, x, 12.5, false) + 26. <= main_w);
                let full = t.to_string();
                let d = notice(&brief).bg(hex(FIT.0)).border_color(hex(FIT.0)).text_color(hex(FIT.1)).id("pv-said");
                (d.tooltip(move |w, cx| Tooltip::new(full.clone()).build(w, cx)), Some("pv-said".into()))
            }))
            .children(v.notes.iter().map(|t| {
                // 1 段に入らない知らせは、かっこの中（どうするか）と前置きを省いて 1 段に（全部の字は、指を置くと出る）
                let room = |x: &str| text_w(window, x, 12.5, false) + 24. <= main_w;
                let brief = pivot::brief_note(t, &room);
                let d = notice(&brief);
                if brief == *t {
                    return (d.into_any_element(), None);
                }
                let t = t.clone();
                (d.id("pv-note").tooltip(move |w, cx| Tooltip::new(t.clone()).build(w, cx)).into_any_element(), None)
            }))
            .child(div().flex_1().min_h_0().relative().child(self.pivot_measure(cx)).child(out).when(v.busy, |d| d.opacity(0.45)), None)
            .children((!v.hint.is_empty()).then(|| {
                let t = line(v.hint.clone()).flex_none().text_size(u(12.)).line_height(u(18.)).text_color(hex(pal::MUTED));
                (t, Some("pv-hint".into()))
            }))
            .done();
        let me = Row::new(div().flex().gap(u(10.)).w(u(w)).h(u(h)))
            .child(aside, Some(dnd::trash_name(Self::SCOPE).into()))
            .child(main, None)
            .done();
        me.track_focus(&self.pivot.focus)
            .on_key_down(cx.listener(|me, e: &gpui::KeyDownEvent, w, cx| {
                if e.keystroke.key != "escape" && me.dnd_key(Self::SCOPE, e, w, cx) {
                    cx.stop_propagation();
                }
            }))
            .into_any_element()
    }

    /// 図と表を置く所の大きさを、描いた後に測る（替わったら描き直す）。
    fn pivot_measure(&self, cx: &mut Cx) -> AnyElement {
        let me = cx.entity().downgrade();
        let was = self.pivot.room;
        gpui::canvas(
            move |b, window, cx| {
                let now = (b.size.width.as_f32() / zoom(), b.size.height.as_f32() / zoom());
                if (now.0 - was.0).abs() > 0.5 || (now.1 - was.1).abs() > 0.5 {
                    window.defer(cx, move |_, cx| {
                        let _ = me.update(cx, |me, cx| {
                            me.pivot.room = now;
                            cx.notify();
                        });
                    });
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full()
        .into_any_element()
    }

    /// 組み立ての文（［行］ごとに、［列］別の［値］を出す）と、右に小計・総計・すべて外す。
    fn pivot_sentence(&self, v: &Vm, main_w: f32, window: &Window, cx: &mut Cx) -> Div {
        let s = &v.sent;
        let name = |r: Role| Some(dnd::slot_name(Self::SCOPE, r).into());
        let mut vals = Row::new(dnd::slot(pv::slot(), &self.pivot.dnd, Self::SCOPE, Role::Vals));
        if s.vals.is_empty() {
            vals = vals.child(pv::ph("件数"), None);
        }
        for m in &s.vals {
            let id = dnd::chip_name(Self::SCOPE, Role::Vals, m.i);
            vals = vals.child(pv::val_chip(self, m, Vec::new(), true, cx), Some(id.into()));
        }
        let (sw, id) = pv::swap(s.swap, cx);
        let text = Row::new(div().flex().flex_1().min_w_0().flex_wrap().items_center().gap(u(6.)))
            .child(pv::dim_slot(self, Role::Rows, &s.rows, "左の札の［行］を押す", cx), name(Role::Rows))
            .child(pv::words("ごとに、"), None)
            .child(sw, id)
            .child(pv::dim_slot(self, Role::Cols, &s.cols, "＋ 列", cx), name(Role::Cols))
            .child(pv::words("別の"), None);
        // 「を出す」は値の枠と離さない（1 語だけ次の段に落とさない）
        let tail = Row::new(div().flex().min_w_0().items_center().gap(u(6.)))
            .child(vals.done().min_w_0(), name(Role::Vals))
            .child(pv::words("を出す"), None)
            .done();
        // 1 段に入らない文は、値を次の段に、右の小計・総計の下まで使って並べる（値の札が 2 段に折れた）
        let chip =
            |t: &str, sel: Option<&str>| text_w(window, t, 12.5, true) + 50. + sel.map_or(0., |s| text_w(window, s, 11.5, false) + 26.);
        let dims = |cs: &[crate::model::compose::Chip]| cs.iter().map(|c| chip(&c.name, c.part.as_deref())).sum::<f32>();
        let need = dims(&s.rows) + dims(&s.cols) + s.vals.iter().map(|m| chip(&m.name, m.agg.as_deref())).sum::<f32>();
        let (text, below) = if need + SENT_FIXED > main_w { (text, Some(tail)) } else { (text.child(tail, None), None) };
        let text = text.done();
        let clear = if v.clear {
            press(ghost_btn("すべて外す").h(u(28.)), "pv-clear", Do::Clear, cx).into_any_element()
        } else {
            ghost_btn("すべて外す").h(u(28.)).opacity(0.45).into_any_element()
        };
        let side = Row::new(div().flex().flex_none().items_center().gap(u(12.)).h(u(32.)))
            .child(check(v.sub, "小計", "sub", cx), Some("pv-opt=sub".into()))
            .child(check(v.grand, "総計", "grand", cx), Some("pv-opt=grand".into()))
            .child(clear, Some("pv-clear".into()));
        div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(u(6.))
            .py(u(6.))
            .px(u(8.))
            .rounded(u(10.))
            .border_1()
            .border_color(hex(SENT.0))
            .bg(hex(SENT.1))
            .shadow(shadow_sm())
            .text_size(u(13.5))
            .child(div().flex().items_start().gap(u(12.)).child(text).child(side.done()))
            .children(below)
    }

    /// グラフの段（形・グラフにする値・右に数値ラベルと月）。表だけのときも同じ所に出す。
    fn pivot_forms(&self, v: &Vm, main_w: f32, ring: bool, window: &Window, cx: &mut Cx) -> Div {
        let btn = div()
            .flex()
            .items_center()
            .gap(u(6.))
            .h(u(30.))
            .px(u(11.))
            .rounded(u(8.))
            .border_1()
            .border_color(hex(pal::H_INPUT))
            .bg(hex(pal::INPUT_SOFT))
            .text_size(u(13.))
            .font_weight(FontWeight::EXTRA_BOLD)
            .text_color(hex(pal::H_INPUT))
            .child(path_icon(visual::icon(if v.bars { "column" } else { &v.chart.k }), 17., hex(pal::H_INPUT)))
            .child(if v.bars { line(format!("{}（縦棒）", v.chart.n)) } else { barred(&v.chart.n, pal::H_INPUT) })
            .child(line(if self.pivot.p.pick { "▴" } else { "▾" }).text_size(u(11.)));
        let btn = press(btn, "pv-pick", Do::Pick, cx);
        let btn = Row::new(div().relative().flex_none()).child(btn, Some("pv-pick".into())).done();
        let pop = self.pivot.p.pick.then(|| {
            let at = div().absolute().left_0().bottom(u(-2.));
            at.child(drop_list(30., self.pivot_picks(&v.picks, main_w.min(860.), cx), 2))
        });
        // 狭い窓では頭の字を省き、すぐに見るの札に幅を渡す（図の絵と形の名で分かる）
        let head = main_w >= 1000.;
        let mut d = Row::new(div().flex().flex_none().items_center().gap(u(12.)).h(u(32.)))
            .children(head.then(|| {
                (div().flex_none().text_size(u(12.5)).font_weight(FontWeight::BOLD).text_color(hex(pal::H_META)).child("グラフ"), None)
            }))
            .child(btn.children(pop), None);
        if let Some((i, names)) = &v.at {
            let label = div().flex_none().text_size(u(12.5)).text_color(hex(pal::H_META)).child("グラフにする値");
            d = d.child(label, None).child(self.pivot_select("pv-at", &names[*i], cx), Some("pv-at".into()));
        }
        if let Some((_, auto)) = v.bin {
            let label = div().flex_none().text_size(u(12.5)).text_color(hex(pal::H_META)).child("区間の幅");
            let field = crate::widgets::edit_field(&self.pivot.bin, 28., 12.5, ring, false).flex_none().w(u(84.));
            d = d.child(label, None).child(field, Some("pv-binw".into()));
            if auto {
                d = d.child(div().flex_none().text_size(u(12.)).text_color(hex(pal::MUTED)).child("自動"), None);
            } else {
                d = d.child(press(ghost_btn("自動に戻す").h(u(28.)), "pv-binauto", Do::BinAuto, cx), Some("pv-binauto".into()));
            }
        }
        // すぐに見るの札は、この段のほかの物の残りに入るだけ
        let w = |t: &str| text_w(window, t, 12.5, true);
        let form = w(&v.chart.n) * 1.05 + if v.bars { w("（縦棒）") } else { 0. } + 17. + 11. + 12. + 24.;
        let at = v.at.as_ref().map_or(0., |(i, ns)| w("グラフにする値") + w(&ns[*i]).min(190.) + 34. + 24.);
        let bin = v.bin.map_or(0., |(_, auto)| w("区間の幅") + 84. + 36. + if auto { w("自動") } else { w("自動に戻す") + 28. });
        let opts = v.labels.map_or(0., |_| w("数値ラベル") + 32.) + v.split.map_or(0., |_| w("月で区切る") + 32.);
        let months = v.months.as_ref().map_or(0., |m| {
            let now = m.list.iter().find(|x| x.0 == m.cur).map_or("", |x| x.1.as_str());
            w(now) + 34. + 64. + 12.
        });
        let room = main_w - if head { w("グラフ") + 12. } else { 0. } - 12. - form - at - bin - opts - months - 12.;
        d = d.children(self.kit_bar(room, !head, window, cx).map(|b| (b, None)));
        d = d.child(div().flex_1(), None);
        if let Some(on) = v.labels {
            d = d.child(check(on, "数値ラベル", "labels", cx), Some("pv-opt=labels".into()));
        }
        if let Some(on) = v.split {
            d = d.child(check(on, "月で区切る", "split", cx), Some("pv-opt=split".into()));
        }
        if let Some(m) = &v.months {
            let now = m.list.iter().find(|x| x.0 == m.cur).map_or("", |x| x.1.as_str());
            let step = |t: &'static str, to: &Option<String>, id: &str, cx: &mut Cx| {
                let b = div().flex().items_center().justify_center().size(u(28.)).rounded(u(7.)).border_1().text_size(u(11.));
                let b = b.border_color(hex(pal::LINE)).bg(hex(pal::SURFACE)).child(t);
                match to {
                    Some(k) => press(b.text_color(hex(pal::H_INPUT)).hover(|s| s.bg(hex(pal::SURFACE_3))), id, Do::Month(k.clone()), cx)
                        .into_any_element(),
                    None => b.text_color(hex(pal::FAINT)).into_any_element(),
                }
            };
            let nav = Row::new(div().flex().flex_none().items_center().gap(u(4.)))
                .child(step("◀", &m.prev, "pv-mprev", cx), Some("pv-mprev".into()))
                .child(self.pivot_select("pv-month", now, cx), Some("pv-month".into()))
                .child(step("▶", &m.next, "pv-mnext", cx), Some("pv-mnext".into()));
            d = d.child(nav.done(), None);
        }
        d.done()
    }

    fn pivot_select(&self, name: &'static str, now: &str, cx: &mut Cx) -> Div {
        let open = self.pivot.p.comp.sel.as_deref() == Some(name);
        let b = pv::press(select_box(now.to_string(), open).h(u(28.)).max_w(u(240.)), name, Act::Sel(name.into()), cx);
        let list = if open { pv::pick_list(self, name, 28., cx) } else { None };
        div().relative().flex_none().child(b).children(list.map(|l| div().absolute().left_0().bottom(u(-2.)).child(l)))
    }

    /// 「グラフの形」の面（目的ごとの札。いまの組み方に向く形には「向く」）。
    fn pivot_picks(&self, picks: &[(String, Vec<Pick>)], w: f32, cx: &mut Cx) -> Stateful<Div> {
        let fit = || {
            let d = div().flex_none().px(u(6.)).rounded(u(999.)).bg(hex(FIT.0)).text_color(hex(FIT.1));
            d.text_size(u(11.)).line_height(u(16.)).font_weight(FontWeight::EXTRA_BOLD).child("向く")
        };
        let lead = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(u(4.))
            .text_size(u(12.))
            .text_color(hex(pal::MUTED))
            .child("目的から選びます。")
            .child(fit())
            .child("＝いまの行・列・値で描ける形。ほかの形を選ぶと、足りない段や値を足して知らせます");
        let mut all = div().flex().flex_col().gap(u(4.));
        for (name, forms) in picks {
            let mut row = Row::new(div().flex().flex_wrap().flex_1().min_w_0().gap(u(6.)));
            for p in forms {
                let f = &p.form;
                let (edge, bg, ink) = if f.on { (pal::H_INPUT, pal::H_INPUT, pal::ON_FILL) } else { (pal::LINE, pal::SURFACE, pal::INK) };
                let b = div()
                    .flex()
                    .items_center()
                    .gap(u(5.))
                    .h(u(30.))
                    .px(u(10.))
                    .rounded(u(8.))
                    .border_1()
                    .border_color(hex(edge))
                    .bg(hex(bg))
                    .text_size(u(12.5))
                    .text_color(hex(ink))
                    .when(!f.on, |d| d.hover(|s| s.border_color(hex(pal::H_INPUT))))
                    .child(path_icon(visual::icon(&f.k), 17., hex(if f.on { pal::ON_FILL } else { pal::H_INPUT })))
                    .child(barred(&f.n, ink))
                    .children(p.fit.then(fit));
                let id = format!("pv-form={}", f.k);
                row = row.child(press(b, &id, Do::Form(f.k.clone()), cx), Some(id.into()));
            }
            let head = div().flex_none().w(u(104.)).pt(u(6.)).text_size(u(12.)).font_weight(FontWeight::EXTRA_BOLD);
            let head = head.text_color(hex(pal::H_META)).child(name.clone());
            let d = div().flex().gap(u(8.)).pt(u(5.)).border_t_1().border_color(hex(pal::LINE_SOFT));
            all = all.child(d.child(head).child(row.done()));
        }
        div()
            .id("pv-picks")
            .occlude()
            .w(u(w))
            .flex()
            .flex_col()
            .gap(u(6.))
            .p(u(12.))
            .rounded(u(10.))
            .border_1()
            .border_color(hex(pal::POP_LINE))
            .bg(hex(pal::SURFACE))
            .shadow(shadow_sm())
            .child(div().text_size(u(14.)).font_weight(FontWeight::BOLD).child("グラフの形"))
            .child(lead)
            .child(all)
            .on_mouse_down_out(cx.listener(|me, e: &gpui::MouseDownEvent, _, cx| {
                // 開くボタンの上の押下は、ボタンの側（開く／閉じる）に任せる
                let on = cx.try_global::<Probes>().and_then(|p| p.0.get("pv-pick")).is_some_and(|b| b.contains(&e.position));
                if !on {
                    me.pivot.p.pick = false;
                    cx.notify();
                }
            }))
    }

    /// 図と表（図の高さは、表の見える分を先に取った残り）。
    fn pivot_figures(&self, s: Option<&Sheet>, v: &Vm, window: &Window, cx: &mut Cx) -> AnyElement {
        let (w, h) = self.pivot.room;
        let Some(d) = self.pivot.p.shown.as_ref().filter(|_| h > 0.) else { return div().into_any_element() };
        let Some(s) = s else {
            if self.pages.count == 0 && self.narrowed() {
                // 一覧でも 0 件: 月を戻しても出ないので、効いている方の戻し方を出す
                let back = ghost_btn("条件を外して全件を見る").h(u(28.)).id("ll-clear").cursor_pointer();
                let back = back.on_click(cx.listener(|me, _, window, cx| me.clear(window, cx)));
                return Row::new(div().flex().items_center().gap(u(8.)))
                    .child(notice("いまの検索と条件に当たる行がありません").flex_1(), None)
                    .child(back, Some("ll-clear".into()))
                    .done()
                    .into_any_element();
            }
            let t = "当たる行がありません。条件か、行の段を見直してください";
            let month = v.months.as_ref().and_then(|m| m.list.iter().find(|x| x.0 == m.cur && !x.0.is_empty()));
            let Some((_, m)) = month else { return notice(t).into_any_element() };
            let back = press(ghost_btn("すべての月に戻す").h(u(28.)), "pv-mall", Do::Month(String::new()), cx);
            return Row::new(div().flex().items_center().gap(u(8.)))
                .child(notice(&format!("{m}だけを見ていて、当たる行がありません")).flex_1(), None)
                .child(back, Some("pv-mall".into()))
                .done()
                .into_any_element();
        };
        let (all_w, all_h) = s.whole();
        let wide = all_w > w - 2.;
        let full = all_h + 2. + if wide { BAR } else { 0. };
        let p = self.pivot.p.panel();
        let measure = |t: &str, z: f32, b: bool| text_w(window, t, z, b);
        let turn = format!("{}|{}|{p}", self.pivot.turn, zoom());
        let draw = |(w, h): (f32, f32)| -> Rc<(Body, String)> {
            let mut kept = self.pivot.figs.borrow_mut();
            if kept.0 != turn {
                *kept = (turn.clone(), Vec::new());
            }
            let size = (w - CARD.0, h - CARD.1);
            if let Some(x) = kept.1.iter().find(|x| x.0 == size) {
                return x.1.clone();
            }
            let made = Rc::new(fig(&p, d, size, "", &[], &measure));
            // 大きさを引いている間に増えすぎないように（1 回の描きで使うのは 3 つまで）
            if kept.1.len() > 5 {
                kept.1.clear();
            }
            kept.1.push((size, made.clone()));
            made
        };
        let later = match &draw((w, CHART_MIN)).0 {
            Body::Later(n) if p["visual"] != "none" => Some(n.clone()),
            _ => None,
        };
        let flat = p["visual"] == "none" || later.is_some();
        let h = if later.is_some() { h - 34. - SPACE } else { h };
        let room = if flat { h } else { (h - SPACE - CHART_MIN).min((h * TABLE_PART).round()).max(80.) };
        // 表があと少しで全部入るなら、図を下限まで縮めて全部見せる
        let room = if !flat && full <= h - SPACE - CHART_MIN { full } else { room };
        // 細い表は図の右に並べる（下に積むと、表の右が空いたまま数行しか見えない）。積むと表が数行も出ない低い所では、広い表も
        // 右に置いて横へ送る（図も表も、見える高さを分け合わない）
        let need = all_w + 2. + if full > h { BAR } else { 0. };
        let total = s.t.rows.last().filter(|r| r.kind == Kind::Grand).map_or(0., |r| r.h);
        let few = s.t.head_h + s.ys[ROWS_MIN.min(s.ys.len() - 1)] + total + 2. + if wide { BAR } else { 0. };
        let (roomy, low) = (beside(need, w), room < few.min(full));
        let most = (!flat && !roomy && low).then(|| self.pivot_sheet(0., window)).flatten().map_or(w - SPACE - CHART_W_LOW, |x| {
            let (a, b) = x.whole();
            let own = a + 2. + if b + 2. > h { BAR } else { 0. };
            if own <= w - SPACE - CHART_W_LEAST {
                own.max(w - SPACE - CHART_W_LOW)
            } else {
                w - SPACE - CHART_W_LOW
            }
        });
        // 低いので右に置く表は、その幅に合わせて組み直す（幅いっぱいに広げた表のままだと、入る表まで横に送ることになる）
        let slim = (!flat && !roomy && low).then(|| self.pivot_sheet(most - 2. - BAR, window)).flatten();
        let s = slim.as_deref().unwrap_or(s);
        let (all_w, all_h) = s.whole();
        let side = (all_w + 2. + if all_h + 2. > h { BAR } else { 0. }).min(if roomy { w } else { most });
        if !flat && (roomy || (low && side >= s.left + 80.)) {
            let size = (w - side - SPACE, h);
            let tall = all_h + 2. + if all_w > side - 2. { BAR } else { 0. };
            let table = self.pivot_table(s, (side, tall.min(h)), (all_w, all_h), window, cx);
            return div().flex().gap(u(SPACE)).size_full().child(self.pivot_chart(&draw, size, window, cx)).child(table).into_any_element();
        }
        let table_h = full.min(room);
        // 縦の送り棒が要らなかった表は、その幅も使って、図の枠と右の端をそろえる
        let whole = (!flat && full <= room && all_w < w - 2.5).then(|| self.pivot_sheet(w - 2., window)).flatten();
        let s = whole.as_deref().unwrap_or(s);
        let (all_w, all_h) = s.whole();
        let mut out = div().flex().flex_col().gap(u(SPACE)).size_full();
        if let Some(n) = later {
            out = out.child(notice(&format!("「{n}」の図は、まだこの画面では描けません。下の表で同じ数を見られます")).h(u(34.)));
        } else if !flat {
            out = out.child(self.pivot_chart(&draw, (w, h - SPACE - table_h), window, cx));
        }
        out.child(self.pivot_table(s, (w, table_h), (all_w, all_h), window, cx)).into_any_element()
    }

    /// 図の枠（draw … 枠の大きさ → 図と下の知らせ）。
    fn pivot_chart(&self, draw: &dyn Fn((f32, f32)) -> Rc<(Body, String)>, (w, h): (f32, f32), window: &Window, cx: &mut Cx) -> Div {
        // 下の知らせは、図をその分だけ低く描いて下に置く
        // 横棒が枠の高さに入らないときは、入る分だけに切らず、枠の中を縦に送る（凡例は送っても残す）
        let p = self.pivot.p.panel();
        let tall = self.pivot.p.shown.as_ref().and_then(|d| tall_need(&p, d)).map(|n| n + CARD.1).filter(|n| *n > h);
        if let Some(n) = tall {
            let made = draw((w - SCROLL_W, n));
            let mut body = made.0.clone();
            // 横棒は凡例・ヒートマップは濃さの物差しと列の名を、送っても残す
            let (mut legend, mut head, mut top) = (Vec::new(), None, 0.);
            match &mut body {
                Body::Bars(b, _) => {
                    legend = std::mem::take(&mut b.legend);
                    top = if legend.is_empty() { 0. } else { LEGEND_H };
                }
                Body::Plot(t) => {
                    top = t.head;
                    let (a, b) = t.clone().split(top);
                    (head, body) = (Some(Body::Plot(a)), Body::Plot(b));
                }
                _ => {}
            }
            let low = if made.1.is_empty() { 0. } else { FOOT_H };
            let mut hook = |d: Div, hit: Hit, name: &str| match hit {
                Hit::Tips(z) => self.pivot_tips(d, name, z, cx),
                _ => d.into_any_element(),
            };
            let mut hook: super::panel::Hook = &mut hook;
            let mut nums = Nums { panel: TIPS, facet: None, hook: &mut hook };
            let c = chart(&body, w - CARD.0 - SCROLL_W, window, Ink::of(""), "", &mut nums);
            let head = head.map(|t| chart(&t, w - CARD.0 - SCROLL_W, window, Ink::of(""), "", &mut nums));
            let list = div().id("pv-chart").child(div().h(u(n - CARD.1 - top)).child(c));
            let list = long_list(list, &self.pivot.chart_at, h - CARD.1 - top - low);
            let c = match head {
                Some(head) => div().child(head).child(list),
                None => with_legend(list, &legend, false, "", w - CARD.0, window, Ink::of("")),
            };
            return chart_card(w, h).child(div().h(u(h - CARD.1 - low)).child(c)).children((low > 0.).then(|| note_text(&made.1)));
        }
        let mut made = draw((w, h));
        let foot = made.1.clone();
        // 長い知らせは折り返すので、その段の数だけ空ける
        let split = |t: &str| note_lines(t, w - CARD.0 - 12., &|x| text_w(window, x, 11.5, false));
        let lines = split(&foot).1.clamp(1, 3) as f32;
        let low = if foot.is_empty() { 0. } else { FOOT_H * lines };
        if low > 0. {
            made = draw((w, h - low));
        }
        // 知らせは、描いた図の物を出す（低くした分だけ行が減ると、数が食い違った）
        let foot = made.1.clone();
        let mut hook = |d: Div, hit: Hit, name: &str| match hit {
            Hit::Tips(z) => self.pivot_tips(d, name, z, cx),
            _ => d.into_any_element(),
        };
        let mut hook: super::panel::Hook = &mut hook;
        let mut nums = Nums { panel: TIPS, facet: None, hook: &mut hook };
        let c = chart(&made.0, w - CARD.0, window, Ink::of(""), "", &mut nums);
        chart_card(w, h).child(div().h(u(h - CARD.1 - low)).child(c)).children(split(&foot).0.iter().map(|t| note_text(t)))
    }

    /// 図の箱に、指を置いたときの説明を付ける。
    fn pivot_tips(&self, d: Div, name: &str, zones: Rc<Vec<tip::Zone>>, cx: &mut Cx) -> AnyElement {
        if cx.has_global::<Probes>() {
            cx.global_mut::<Probes>().3.insert(name.to_string(), zones.clone());
        }
        let on = self.pivot.tip.as_ref().filter(|t| t.chart == name).map(|t| tip::marked(&zones, t));
        let key = name.to_string();
        d.children(on.into_iter().flatten().map(|a| tips::mark(&a)))
            .id(gpui::SharedString::from(name.to_string()))
            .on_mouse_move(cx.listener(move |me, e: &MouseMoveEvent, _, cx| {
                if e.dragging() {
                    return;
                }
                let win = (e.position.x.as_f32(), e.position.y.as_f32());
                let b = cx.try_global::<Probes>().and_then(|p| p.0.get(&key).copied());
                let at = b.map(|b| ((e.position.x - b.origin.x).as_f32(), (e.position.y - b.origin.y).as_f32()));
                if let Some(t) = tips::moved(&me.pivot.tip, (TIPS, &key), &zones, (win, at), cx) {
                    me.pivot.tip = t;
                    cx.notify();
                }
            }))
            .hover_listener_mode(gpui::HoverListenerMode::InputModalityIndependent)
            .on_hover(cx.listener(|me, on: &bool, _, cx| {
                if !on && me.pivot.tip.take().is_some() {
                    cx.notify();
                }
            }))
            .into_any_element()
    }

    /// 送れる表（見出しの段と行の見出しは留める）。
    fn pivot_table(&self, s: &Sheet, (w, h): (f32, f32), (all_w, all_h): (f32, f32), window: &Window, cx: &mut Cx) -> AnyElement {
        let (bw, bh) = ((w - 2.).min(all_w + if all_h > h - 2. { BAR } else { 0. }), h - 2.);
        let o = self.pivot.scroll.offset();
        let at = (-o.x.as_f32(), -o.y.as_f32());
        // 送り棒の溝は中身の上に重なるので、そのぶん送れるようにする
        let (tall, wide) = (all_h > bh + 0.5, all_w > bw + 0.5);
        let (iw, ih) = (all_w + if tall { BAR } else { 0. }, all_h + if wide { BAR } else { 0. });
        let content = div().w(u(iw)).h(u(ih)).child(ptable::sheet(
            s,
            at,
            (bw - if tall { BAR } else { 0. }, bh - if wide { BAR } else { 0. }),
            Ink::of(""),
            window,
        ));
        let scroller = div().id("pv-grid").w(u(bw)).h(u(bh)).overflow_scroll().track_scroll(&self.pivot.scroll).child(content);
        let bars = [self.bar(true, (bh, ih), cx), self.bar(false, (bw, iw), cx)];
        // 2 本の送り棒の角は、面の色で隠す（表の字の切れ端が出ない）
        let corner = (tall && wide).then(|| div().absolute().right_0().bottom_0().size(u(BAR)).bg(hex(pal::SURFACE_4)));
        let inner = Row::new(div().relative().w(u(bw)).h(u(bh))).child(scroller, Some("pv-grid".into()));
        let inner = inner.children(bars.into_iter().flatten().chain(corner).map(|b| (b, None)));
        // 四角の見出しと合計の行が、枠の丸い角の外へ出ないように、角の外を面の色の輪で隠し、その上に枠の線を引く
        let over = |out: f32| div().absolute().top(u(-out)).left(u(-out)).right(u(-out)).bottom(u(-out)).rounded(u(10. + out));
        div()
            .relative()
            .flex_none()
            .w(u(bw + 2.))
            .h(u(h))
            .p(u(1.))
            .child(inner.done())
            .child(over(4.).border(u(4.)).border_color(hex(pal::SURFACE)))
            .child(over(0.).border_1().border_color(hex(pal::LINE)))
            .into_any_element()
    }

    /// 浮かぶ物（図の説明の札・引いている札）。
    pub(super) fn pivot_over(&self, window: &Window, cx: &mut Cx) -> Vec<AnyElement> {
        if !self.pivot.p.on {
            return Vec::new();
        }
        let s = window.viewport_size();
        let tip = self
            .pivot
            .tip
            .as_ref()
            .map(|t| tips::card(&t.lines, t.win, (s.width.as_f32(), s.height.as_f32()), t.span, window).into_any_element());
        tip.into_iter().chain(self.dnd_layer(cx)).collect()
    }
}

/// 読めなかった訳。
pub(super) fn words(got: crate::api::Res<Value>, or: &str) -> String {
    let t = match &got {
        Ok(d) => d["error"].as_str().unwrap_or("").to_string(),
        Err(e) => e.to_string(),
    };
    if t.is_empty() {
        or.into()
    } else {
        t
    }
}

/// 文の枠の縁と地（組む所の ② の文と同じ。最初に読む所）・「向く」の札の地と字。
const SENT: (u32, u32) = (0xb9c9dc, 0xf4f7fc);
const FIT: (u32, u32) = (0xe0f1ee, 0x1f5a56);

fn check(on: bool, t: &'static str, k: &'static str, cx: &mut Cx) -> Stateful<Div> {
    let d = div().flex().flex_none().items_center().gap(u(5.)).h(u(28.)).text_size(u(12.5)).text_color(hex(pal::H_META));
    press(d.child(checkbox(on, false, false)).child(line(t)), &format!("pv-opt={k}"), Do::Toggle(k), cx)
}

/// 枠の高さに入らなければ縦に送る図の、中身の高さ（ほかの形は None）。
fn tall_need(p: &Value, d: &Value) -> Option<f32> {
    match p["visual"].as_str()? {
        "bar" => Some(bars_need(p, d)),
        "heat" => Some(heat_need(p, d)),
        _ => None,
    }
}

/// 図の枠。
fn chart_card(w: f32, h: f32) -> Div {
    let card = div().flex_none().w(u(w)).h(u(h)).px(u(10.)).py(u(8.)).rounded(u(10.)).border_1().border_color(hex(pal::LINE));
    card.bg(hex(pal::SURFACE)).overflow_hidden()
}

fn note_text(t: &str) -> Div {
    div().text_size(u(11.5)).line_height(u(16.5)).text_color(hex(pal::MUTED)).child(t.to_string())
}

/// 知らせの箱（.pv-msg）。
fn notice(t: &str) -> Div {
    let d = div().flex_none().px(u(10.)).py(u(6.)).rounded(u(8.)).border_1().border_color(hex(pal::AMBER_LINE)).bg(hex(pal::AMBER_SOFT));
    let d = d.text_size(u(12.5)).text_color(hex(pal::AMBER_INK));
    // 上の線を引く名の付いた知らせは、1 段の字の並びにする
    if t.contains(crate::model::plot::BAR) {
        d.child(barred(t, pal::AMBER_INK))
    } else {
        d.child(t.to_string())
    }
}

/// まだ行が無いとき（.pv-empty）: 次にする事を言う。
fn empty_box() -> Div {
    div()
        .flex()
        .flex_col()
        .gap(u(8.))
        .px(u(24.))
        .py(u(28.))
        .rounded(u(12.))
        .border_1()
        .border_dashed()
        .border_color(hex(pv::SLOT_LINE))
        .bg(hex(pal::SURFACE_1))
        .child(div().text_size(u(15.)).font_weight(FontWeight::BOLD).child("左のカラムの［行］を押すと、値ごとの件数が出ます"))
        .child(div().text_size(u(fs::MD)).line_height(u(22.)).text_color(hex(pal::H_META)).child(
            "種類の少ないカラムが行・列に向いています。日付のカラムは年月日・年月などで、数のカラムは区間（ヒストグラム）でまとめられます。",
        ))
}

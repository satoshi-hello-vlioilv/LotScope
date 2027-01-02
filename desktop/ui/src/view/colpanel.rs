//! 「表示列」の窓（段 G3-2b。今の画面の #llColumnPanel）。決まりは model::colpanel、ここは描くことと、押した・打った・引いたことを渡すだけ。
//!
//! 一覧の上に浮かぶ窓: 頭を引いて動かし、縁を引いて大きさを変える（置き場はこの PC に覚える）。左は列の一覧（引いて並べ替え・まとめて選ぶ・
//! 表示名をその場で）、右は選んだ列の見せ方と値の整え方、足は 保存した設定・既定に戻す・保存。

use super::dnd::listen;
use super::leave::Draft;
use super::list::ListView;
use super::listset::At;
use crate::memo;
use crate::model::colfmt::{DECIMALS, KINDS};
use crate::model::colpanel::{self as cp, Chip, Data, Detail, Line, Mood, Rect, RowAct, Spot, State, Step, Then, Vm, Wide};
use crate::model::fcalc::{self, Part, Slot, Spec, TERMS};
use crate::model::fxfuncs;
use crate::model::list::Layout;
use crate::model::menu::Menu;
use crate::model::ruled;
use crate::model::tabs;
use crate::probe::{self, Probes, Row};
use crate::theme::{head_h, pal, u};
use crate::widgets::{
    alpha, checkbox, chip_box, dashed, drop_list, drop_right, drop_shadow, fx_tag, ghost_btn, ghost_off, hex, icon, line, link_btn,
    long_list, path_icon, pick_opt, plain_field, primary_btn, radio, ringed, select_box, select_group, select_list, select_opt, text_w,
    topped, Icon,
};
use gpui::prelude::*;
use gpui::{
    anchored, deferred, div, linear_color_stop, linear_gradient, point, px, AnyElement, Context, CursorStyle, Div, Entity, FocusHandle,
    FontWeight, MouseButton, MouseDownEvent, Pixels, Point, ScrollHandle, SharedString, Stateful, Subscription, Window,
};
use gpui_component::input::{InputEvent, InputState, Textarea, TextareaState};
use gpui_component::tooltip::Tooltip;
use std::time::Duration;

mod conv;
mod rule;

type Cx<'a> = Context<'a, ListView>;

/// 覚えの名（置き場・保存した設定）。
const RECT: &str = "tpa.lotlist.colPanelRect.v1";
const PRESETS: &str = "tpa.lotlist.colPresets.v1";
/// 左の一覧の行の高さ・行を引き始める指の動き・端で引いている間に送る間隔。
const LINE_H: f32 = 34.;
/// 送り棒の溝の幅（後ろの表と同じ）
const BAR: f32 = 12.;
const START: f32 = 4.;
const EDGE: Duration = Duration::from_millis(16);
/// 保存の知らせを出しておく間
const TOLD: Duration = Duration::from_secs(4);
/// 地と点の色（今の画面の .lc-listhead・.lc-row:hover・.lc-dot.is-calc・.lc-row.is-hidden・.us-card）
const HEAD_BG: u32 = 0xf3f6f8;
const HOVER: u32 = 0xf6fafb;
const DISCARD: u32 = 0xa33a2c;
/// 引く印（点 2 列×3 段の代わりに、横線 3 本では並びの印と紛れるので点で描く）の色
const GRIP: u32 = 0x66737e;

/// 条件の文の、段の頭の字。
const BRANCH: [&str; 3] = ["もし", "なら", "そうでなければ"];

/// 文の中に出す選びの字（添え書きは、開いた並びにだけ出す）。
fn brief(t: &str) -> &str {
    t.split('（').next().unwrap_or(t)
}

/// 打つ欄。
struct Fields {
    q: Entity<InputState>,
    /// 表示名（一覧の行・右の札）と幅。of の列の値を入れてある
    row: Entity<InputState>,
    card: Entity<InputState>,
    width: Entity<InputState>,
    /// この列の式
    fx: Entity<TextareaState>,
    /// 部品の文の打つ欄（値は項ごとに 1 つ・区切り・文字数・何文字目から）
    fb: Vec<(Slot, Entity<InputState>)>,
    /// 差し込む列・関数を探す字
    find: Entity<InputState>,
    /// 日付の形・単位（前・後）
    fmt: [Entity<InputState>; 3],
    preset: Entity<InputState>,
    of: Option<String>,
    /// 下書きか列が替わった: 次に描くときに入れ直す（入れ直すまでの字は、打った字とみなさない）
    stale: bool,
    /// 次に描くときに、行の表示名の欄を選ぶ
    rename: bool,
    _subs: Vec<Subscription>,
}

/// 引いている行。
struct Lift {
    key: String,
    from: Point<Pixels>,
    at: Point<Pixels>,
    on: bool,
    to: Option<(String, bool)>,
}

pub struct ColPanel {
    pub s: State,
    f: Fields,
    rect: Rect,
    /// 前に描いたときの画面の大きさ
    screen: (f32, f32),
    /// つかんだ所（窓の頭なら move・縁なら n/s/e/w の組）・指の始まり・始まりの置き場
    grab: Option<(&'static str, Point<Pixels>, Rect)>,
    lift: Option<Lift>,
    focus: FocusHandle,
    /// 列の一覧と、右の札の送り
    scroll: ScrollHandle,
    side: ScrollHandle,
    /// 聞く箱で、キーで選んでいるボタン（保存して進む・保存せずに進む・戻る）
    at: usize,
    /// 右クリックした行と、指の所
    menu: Option<(String, Point<Pixels>)>,
    /// その面で、キーで選んでいる項目
    hot: Option<usize>,
    /// 次に描くとき、右に出している列の行が見えるまで送る
    show: bool,
    /// 開いている選び
    pick: Option<SharedString>,
    /// 列を選ぶ並びの送り
    picks: ScrollHandle,
    /// 次に描くとき、式の欄に移る
    write: bool,
    /// 直している読み替えルール（開いている間は、窓の中身が替わる）
    rule: Option<rule::RuleUi>,
    /// 右の列の値を、式ではなくルールで作る
    making: bool,
    /// 変換表の選びを開いている・当てないと決めた表
    conv_open: bool,
    conv_off: Vec<String>,
    /// 右の列に付いたルールの、行ごとの件数（何から数えたかと一緒に覚える）
    ruling: Option<(rule::Of, ruled::Vm)>,
}

fn screen(w: &Window) -> (f32, f32) {
    let s = w.viewport_size();
    (s.width.as_f32(), s.height.as_f32())
}

impl ColPanel {
    /// 画面の左の端・下の端から、窓までの空き。
    pub fn room(&self) -> (f32, f32) {
        let ((x, y, _, h), (_, sh)) = (self.rect, self.screen);
        (x.max(0.), (sh - y - h).max(0.))
    }
}

/// 式に差し込む物: 名前・説明・差し込む字と、差し込んだ後に戻る字数。
struct FxOpt {
    id: String,
    name: String,
    note: String,
    put: Put,
    /// いま選んでいる物か（どれかを選んでいる並びだけ）
    on: Option<bool>,
}

/// 選んだ物の入れ方。
#[derive(Clone)]
enum Put {
    /// 字を打つ所へ差し込み、終わりから何字戻る
    Text(String, usize),
    /// 部品から組み立て始める
    Parts(Spec),
    /// 部品の欄に入れる
    Slot(Slot, String),
    /// 列に付けるルール（空は「しない」）
    UseRule(String),
    NewRule,
    /// 直しているルールへの操作
    Rule(ruled::Act),
}

fn owned(v: &[String]) -> Vec<&str> {
    v.iter().map(String::as_str).collect()
}

impl ListView {
    /// 覚えてある見せ方（下書きは入れない）。
    pub(super) fn saved_layout(&self) -> Layout {
        let mut l = Layout::of(&self.ui_state, &self.scope());
        if self.src.sched && l.value().is_null() {
            l = Layout::from_value(crate::model::sched::columns(&self.table));
        }
        // ルールで作る列は、いまのルールの式で（ルールを直したら、列も替わる）
        if l.value()["ruleCols"].as_object().is_some_and(|m| !m.is_empty()) {
            return l.synced(&self.rule_book(), &self.raw);
        }
        l
    }

    fn data(&self) -> Data<'_> {
        Data { cols: &self.raw, lot: &self.lot, rows: self.pages.first(), count: self.pages.count }
    }

    /// 帯の「表示列」。もう一度押すと閉じる（違いがあれば聞く）。
    pub(super) fn toggle_panel(&mut self, w: &mut Window, cx: &mut Cx) {
        if self.panel.is_some() {
            return self.leave_panel(Then::Close, w, cx);
        }
        self.open_panel(w, cx);
    }

    /// 窓を開く（もう開いていれば、右に出す列だけを替える）。
    pub(super) fn open_panel(&mut self, w: &mut Window, cx: &mut Cx) {
        if self.panel.is_some() {
            let c = self.last_col.take();
            self.draft(cx, |s, _| {
                if let Some(c) = &c {
                    s.only(c);
                }
            });
            if let Some(p) = &mut self.panel {
                p.show = true;
            }
            return;
        }
        let new = |ph: &'static str, w: &mut Window, cx: &mut Cx| cx.new(|cx| InputState::new(w, cx).placeholder(ph));
        let (q, row, card) = (new("列名で絞り込み", w, cx), new("", w, cx), new("", w, cx));
        let (width, preset) = (new("自動", w, cx), new("例: 出荷前の確かめ", w, cx));
        let mut subs = vec![cx.subscribe(&q, |me: &mut Self, st, ev: &InputEvent, cx| {
            if let (InputEvent::Change, Some(p)) = (ev, me.panel.as_mut()) {
                p.s.q = st.read(cx).value().to_string();
            }
            cx.notify();
        })];
        let fmt = [cp::FORMAT_KEYS[0].1, cp::FORMAT_KEYS[1].1, cp::FORMAT_KEYS[2].1].map(|ph| new(ph, w, cx));
        for f in [&row, &card, &width].into_iter().chain(&fmt) {
            subs.push(cx.subscribe_in(f, w, |me, _, ev: &InputEvent, w, cx| match ev {
                InputEvent::Blur => me.flush(cx),
                InputEvent::PressEnter { .. } => {
                    me.flush(cx);
                    if let Some(p) = &me.panel {
                        w.focus(&p.focus.clone(), cx);
                    }
                }
                _ => cx.notify(),
            }));
        }
        let fx = cx.new(|cx| TextareaState::new(w, cx).placeholder("例: [重量] / 1000"));
        // 打つそばから下書きに入れ、下の答えと一覧に出す
        subs.push(cx.subscribe(&fx, |me: &mut Self, st, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change) {
                me.typed_fx(st.read(cx).value().to_string(), cx);
            }
        }));
        subs.push(cx.subscribe(&preset, |me: &mut Self, _, ev: &InputEvent, cx| match ev {
            InputEvent::PressEnter { .. } => me.save_preset(cx),
            _ => cx.notify(),
        }));
        let find = new("", w, cx);
        subs.push(cx.subscribe_in(&find, w, |me, _, ev: &InputEvent, w, cx| match ev {
            // 並びの先頭を入れる
            InputEvent::PressEnter { .. } => {
                if let Some(put) = me.fx_opts(cx).into_iter().flat_map(|g| g.1).next().map(|o| o.put) {
                    me.put_opt(put, w, cx);
                }
            }
            _ => cx.notify(),
        }));
        let slots = (0..TERMS).map(Slot::Val).chain([Slot::Sep, Slot::Count, Slot::Start]);
        let fb: Vec<_> = slots.map(|s| (s, new("", w, cx))).collect();
        for (s, f) in &fb {
            let s = s.clone();
            subs.push(cx.subscribe_in(f, w, move |me, st, ev: &InputEvent, w, cx| match ev {
                InputEvent::Change => {
                    let v = st.read(cx).value().to_string();
                    me.compose(|x| fcalc::set(x, &s, &v), w, cx);
                }
                InputEvent::PressEnter { .. } => {
                    if let Some(p) = &me.panel {
                        w.focus(&p.focus.clone(), cx);
                    }
                }
                _ => cx.notify(),
            }));
        }
        let s = State::open(self.saved_layout(), self.data(), self.last_col.as_deref());
        q.update(cx, |f, cx| f.focus(w, cx));
        self.head_esc(cx);
        self.panel = Some(ColPanel {
            s,
            f: Fields { q, row, card, width, fx, fb, find, fmt, preset, of: None, stale: true, rename: false, _subs: subs },
            rect: cp::place(&tabs::memo(&self.ui_state, RECT), screen(w), head_h()),
            screen: screen(w),
            grab: None,
            lift: None,
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            side: ScrollHandle::new(),
            at: 2,
            menu: None,
            hot: None,
            show: true,
            pick: None,
            picks: ScrollHandle::new(),
            write: false,
            rule: None,
            making: false,
            conv_open: false,
            conv_off: Vec::new(),
            ruling: None,
        });
        cx.notify();
    }

    /// 閉じる・表を替える。覚えと違っていれば聞く。
    pub(super) fn leave_panel(&mut self, then: Then, w: &mut Window, cx: &mut Cx) {
        self.flush(cx);
        if !self.leave_rule(cx) {
            return;
        }
        let saved = self.saved_layout();
        let Some(p) = &mut self.panel else { return self.go(then, cx) };
        if p.s.dirty(&saved) {
            p.s.ask = Some(then);
            p.at = 2;
            w.focus(&p.focus.clone(), cx);
            return cx.notify();
        }
        self.go(then, cx);
    }

    fn go(&mut self, then: Then, cx: &mut Cx) {
        if let Some(p) = self.panel.take() {
            self.last_col = p.s.focus;
            self.cols.clear();
        }
        match then {
            Then::Table(t) => self.choose(t, cx),
            Then::Equip(k, _) => self.pick_equip(&k, cx),
            Then::Close => {}
        }
        cx.notify();
    }

    /// 聞く箱の答え（0 保存して進む・1 保存せずに進む・2 戻る）。
    fn answer(&mut self, i: usize, then: Then, cx: &mut Cx) {
        if i == 0 && !self.save_panel(cx) {
            return;
        }
        if i < 2 {
            return self.go(then, cx);
        }
        if let Some(p) = &mut self.panel {
            p.s.ask = None;
        }
        cx.notify();
    }

    /// 保存していない下書き: 直しているルール・表示列の窓・カードのデザイン（画面の枠が、閉じる・開き直す前に聞く）。
    pub fn drafts(&mut self, cx: &mut Cx) -> Vec<Draft> {
        self.flush(cx);
        let own = |name: String| Draft { name, can: true, busy: false };
        let saved = self.saved_layout();
        let p = self.panel.as_ref();
        let rule = p.and_then(|p| p.rule.as_ref()).filter(|r| r.ed.dirty());
        let rule = rule.map(|r| {
            own(if r.ed.name.trim().is_empty() { "新しいルール".into() } else { format!("ルール「{}」", r.ed.name.trim()) })
        });
        let cols = p.filter(|p| p.s.dirty(&saved)).map(|_| own(cp::title(&self.table)));
        rule.into_iter().chain(cols).chain(self.ce_draft()).collect()
    }

    /// 下書きを保存する（ルール → それを使う列 → カードのデザイン）。
    pub fn keep_drafts(&mut self, cx: &mut Cx) {
        self.keep_rule(cx);
        let saved = self.saved_layout();
        if self.panel.as_ref().is_some_and(|p| p.rule.is_none() && p.s.dirty(&saved)) {
            self.save_panel(cx);
        }
        self.ce_keep(cx);
    }

    /// 出している確かめを下げる（画面の枠が、代わりに全部をまとめて聞く）。
    pub fn hush(&mut self, cx: &mut Cx) {
        if let Some(p) = &mut self.panel {
            p.s.ask = None;
            if let Some(r) = &mut p.rule {
                r.ed.ask = None;
            }
        }
        self.ce_hush();
        cx.notify();
    }

    /// 下書きを捨てる。
    pub fn drop_drafts(&mut self, cx: &mut Cx) {
        if self.panel.is_some() {
            self.go(Then::Close, cx);
        }
        self.ce_undo(cx);
    }

    /// 下書きを覚えに書く。
    /// 下書きを覚える。式に誤りがあれば、その式の欄を開いて false（黙って空欄の列を残さない）。
    fn save_panel(&mut self, cx: &mut Cx) -> bool {
        self.flush(cx);
        let saved = self.saved_layout();
        let Some(p) = &mut self.panel else { return false };
        if p.s.halted(&saved) {
            (p.write, p.show, p.f.stale) = (true, true, true);
            cx.notify();
            return false;
        }
        // 名前を付けた新しい列は、その名の列として残す（並べ替えや条件がもう使っていたら、表示名のまま）
        let (memo, sorts) = (self.ui_state.to_string(), &self.sorts);
        let held = |c: &str| sorts.iter().any(|s| s.column == c) || memo.contains(&serde_json::Value::from(c).to_string());
        let (l, moved) = p.s.draft.settled(&saved, &self.raw, held);
        if let Some((_, to)) = moved.iter().find(|m| Some(&m.0) == p.s.focus.as_ref()) {
            p.s.focus = Some(to.clone());
        }
        self.write_layout(&l, cx);
        // 読み込みの知らせ（「保存」を押すと確定します）は済んだので下げる
        crate::save::settled(cx);
        self.tell("列の設定を保存しました", cx);
        true
    }

    /// 計算列を集計表の値に置く: 直した分を保存して窓を閉じ、集計表へ移る（式に誤りがあれば、窓に残る）。
    fn use_in_pivot(&mut self, cx: &mut Cx) {
        self.flush(cx);
        let saved = self.saved_layout();
        if self.panel.as_ref().is_some_and(|p| p.s.dirty(&saved)) && !self.save_panel(cx) {
            return;
        }
        let Some(col) = self.panel.as_ref().and_then(|p| p.s.focus.clone()) else { return };
        self.go(Then::Close, cx);
        self.pivot_use(col, cx);
    }

    /// 件数の段に、しばらく出す知らせ。
    pub fn tell(&mut self, words: impl Into<String>, cx: &mut Cx) {
        self.told = (words.into(), self.told.1 + 1);
        let n = self.told.1;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(TOLD).await;
            let _ = this.update(cx, |me, cx| {
                if me.told.1 == n {
                    me.told.0.clear();
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// 窓の状態を直す（一覧にもすぐ映す）。
    pub(super) fn draft(&mut self, cx: &mut Cx, f: impl FnOnce(&mut State, Data)) {
        self.flush(cx);
        let d = Data { cols: &self.raw, lot: &self.lot, rows: self.pages.first(), count: self.pages.count };
        if let Some(p) = &mut self.panel {
            let was = p.s.draft.clone();
            let (at, step) = (p.s.focus.clone(), p.s.step);
            f(&mut p.s, d);
            // 操作が段を選んでいなければ、列に合う段を開く
            if at != p.s.focus && step == p.s.step {
                p.s.turned(at.as_deref(), d);
            }
            p.f.stale = true;
            p.pick = None;
            p.menu = None;
            if was != p.s.draft {
                self.cols.clear();
            }
        }
        cx.notify();
    }

    /// 打った表示名・幅を下書きに入れる（欄を出た・Enter・ほかの操作の前）。
    fn flush(&mut self, cx: &mut Cx) {
        let Some(p) = &mut self.panel else { return };
        let Some(c) = p.f.of.clone().filter(|_| !p.f.stale) else { return };
        let read = |f: &Entity<InputState>, cx: &Cx| f.read(cx).value().to_string();
        let l = &p.s.draft;
        let now = Some(l.label(&c)).filter(|n| *n != c).unwrap_or("").to_string();
        let mut next = None;
        for t in [read(&p.f.row, cx), read(&p.f.card, cx)] {
            let t = if t == c { String::new() } else { t };
            if t != now {
                next = Some(l.renamed(&c, &t));
            }
        }
        if let Some(w) = cp::typed_width(&read(&p.f.width, cx)).filter(|w| l.wide(&c) != Wide::Auto && l.hand(&c) != Some(*w)) {
            next = Some(next.unwrap_or_else(|| l.clone()).sized(&c, Some(w)));
        }
        for (f, (k, _)) in p.f.fmt.iter().zip(cp::FORMAT_KEYS) {
            let (t, l) = (read(f, cx), next.as_ref().unwrap_or(l));
            if l.format(&c)["kind"].is_string() && l.format(&c)[k].as_str().unwrap_or("") != t {
                next = Some(l.formatted(&c, k, t.into()));
            }
        }
        // 使えない字・丸めると同じ幅は、欄を今の値へ戻す
        let kept = l.hand(&c).map(|v| format!("{v:.0}")).unwrap_or_default();
        p.f.stale |= read(&p.f.width, cx) != kept;
        if let Some(l) = next {
            p.s.draft = l;
            p.s.note.clear();
            p.f.stale = true;
            self.cols.clear();
        }
        cx.notify();
    }

    /// 式の欄で打った字を下書きに入れる。
    fn typed_fx(&mut self, t: String, cx: &mut Cx) {
        let Some(p) = &mut self.panel else { return };
        if let Some(c) = p.s.focus.clone().filter(|c| !p.f.stale && p.f.of.as_ref() == Some(c)) {
            let next = p.s.draft.written(&c, &t, &self.raw);
            if next != p.s.draft {
                p.s.draft = next;
                p.s.note.clear();
                self.cols.clear();
            }
        }
        cx.notify();
    }

    /// 選びで選んだ物を入れる。
    fn put_opt(&mut self, o: Put, w: &mut Window, cx: &mut Cx) {
        match o {
            Put::Text(t, back) => self.put_fx(t, back, w, cx),
            Put::Parts(s) => self.start_parts(s, w, cx),
            Put::UseRule(n) => self.use_rule(&n, cx),
            Put::NewRule => self.open_rule("", w, cx),
            Put::Rule(a) => self.rule_act(a, w, cx),
            Put::Slot(s, v) => {
                if let Some(p) = &mut self.panel {
                    p.pick = None;
                    w.focus(&p.focus.clone(), cx);
                }
                self.compose(|x| fcalc::set(x, &s, &v), w, cx);
                // 「値を打つ…」を選んだら、出てきた欄にそのまま打てる
                if let (Slot::Col(i), "", Some(p)) = (&s, v.as_str(), &self.panel) {
                    p.f.fb[*i].1.clone().update(cx, |f, cx| f.focus(w, cx));
                }
                cx.notify();
            }
        }
    }

    /// 式の、いま字を打つ所に差し込む（空の式に形を入れるときも）。
    fn put_fx(&mut self, t: String, back: usize, w: &mut Window, cx: &mut Cx) {
        let Some(p) = &mut self.panel else { return };
        p.pick = None;
        p.f.fx.update(cx, |f, cx| {
            f.insert(t, w, cx);
            let at = f.cursor() - back;
            f.set_selected_range(at..at, cx);
            f.focus(w, cx);
        });
        let t = p.f.fx.read(cx).value().to_string();
        self.typed_fx(t, cx);
    }

    /// 式の形を選んだ: 部品の文を出し、組み立てた式を欄に入れる（字を打つ所に差し込む）。
    fn start_parts(&mut self, spec: Spec, w: &mut Window, cx: &mut Cx) {
        let Some(p) = &mut self.panel else { return };
        p.pick = None;
        let f = p.f.fx.read(cx);
        let (t, at) = (f.value().to_string(), f.cursor());
        let around = (t.get(..at).unwrap_or(&t).to_string(), t.get(at..).unwrap_or("").to_string());
        let now = p.s.compose(spec, around);
        self.put_parts(now, w, cx);
        // 初めの打つ欄に移る（無ければ、式の欄に字が残っても誤って打たないよう窓へ）
        let Some(p) = &self.panel else { return };
        let empty = |i: &usize| p.s.parts().is_some_and(|x| x.spec.terms.get(*i).is_some_and(fcalc::Term::empty));
        match (0..TERMS).find(empty) {
            Some(i) => p.f.fb[i].1.clone().update(cx, |f, cx| f.focus(w, cx)),
            None => w.focus(&p.focus.clone(), cx),
        }
    }

    /// 部品を直し、式の欄に出す。
    fn compose(&mut self, f: impl FnOnce(&mut Spec), w: &mut Window, cx: &mut Cx) {
        let now = self.panel.as_mut().and_then(|p| p.s.recompose(f));
        if now.is_some() {
            self.put_parts(now, w, cx);
        }
    }

    /// 組み立てた式を式の欄と下書きに入れ、文の打つ欄を部品の値にそろえる。
    fn put_parts(&mut self, now: Option<String>, w: &mut Window, cx: &mut Cx) {
        let Some(t) = now else { return };
        let Some(p) = &mut self.panel else { return };
        p.f.fx.update(cx, |f, cx| f.set_value(t.clone(), w, cx));
        self.typed_fx(t, cx);
        let Some(p) = &self.panel else { return };
        let Some(x) = p.s.parts() else { return };
        for (s, f) in &p.f.fb {
            let v = fcalc::get(&x.spec, s).to_string();
            let hint = match s {
                Slot::Val(2 | 3) if x.spec.kind == "if" => "空のまま＝空欄",
                Slot::Val(_) => "数か文字",
                Slot::Sep => "なし",
                _ => "",
            };
            f.update(cx, |f, cx| {
                f.set_placeholder(hint, w, cx);
                if f.value() != v.as_str() {
                    f.set_value(v, w, cx);
                }
            });
        }
    }

    /// 欄の字を、右に出している列の今の値に合わせる（描く前に）。
    pub(super) fn sync_panel(&mut self, w: &mut Window, cx: &mut Cx) {
        let saved = self.saved_layout();
        let Some(p) = &mut self.panel else { return };
        // 画面が小さくなったら中に収める（自分で画面の端へ寄せた置き場は、画面が変わるまで動かさない）
        if std::mem::replace(&mut p.screen, screen(w)) != p.screen {
            p.rect = cp::inside(p.rect, p.screen, head_h());
        }
        // 右に出している列の行が見えるまで送る（面の高さは、1 回描いてから分かる）
        let see = p.scroll.bounds().size.height.as_f32();
        if p.show && see > 0. {
            p.show = false;
            let d = Data { cols: &self.raw, lot: &self.lot, rows: &[], count: 0 };
            if let Some(i) = p.s.listed(d).iter().position(|c| Some(c) == p.s.focus.as_ref()) {
                let (top, now) = (i as f32 * LINE_H, -p.scroll.offset().y.as_f32());
                let to = now.min(top).max(top + LINE_H - see).min(p.scroll.max_offset().y.as_f32().max(top + LINE_H - see));
                p.scroll.set_offset(point(px(0.), px(-to)));
            }
        }
        let by_rule = p.s.focus.as_ref().is_some_and(|c| p.s.draft.maker(c).is_some());
        p.making = by_rule || (p.making && p.f.of == p.s.focus);
        if p.f.stale || p.f.of != p.s.focus {
            p.f.stale = false;
            p.f.of = p.s.focus.clone();
            let c = p.s.focus.clone().unwrap_or_default();
            let l = &p.s.draft;
            // 作って保存した列は、付いている名をそのまま見せる（元の列とこれから名付ける列は、薄い字で元の名を）
            let made = l.made(&c, &self.raw);
            let named = made && !l.fresh(&c, &saved, &self.raw);
            let name = Some(l.label(&c)).filter(|n| named || *n != c).unwrap_or("").to_string();
            let ask = if made { "例: [重量] / 1000" } else { "例: [この列] / 1000" };
            p.f.fx.update(cx, |f, cx| f.set_placeholder(ask, w, cx));
            let wide = l.hand(&c).map(|v| format!("{v:.0}")).unwrap_or_default();
            for (f, v) in [(&p.f.row, &name), (&p.f.card, &name)] {
                f.update(cx, |f, cx| {
                    f.set_placeholder(c.clone(), w, cx);
                    f.set_value(v.clone(), w, cx);
                });
            }
            p.f.width.update(cx, |f, cx| f.set_value(wide, w, cx));
            let expr = l.value()["formulas"][&c].as_str().unwrap_or("").to_string();
            if p.f.fx.read(cx).value() != expr.as_str() {
                p.f.fx.update(cx, |f, cx| {
                    // 続きを打てるように、差し込む所は式の終わり
                    let end = expr.len();
                    f.set_value(expr, w, cx);
                    f.set_selected_range(end..end, cx);
                });
            }
            for (f, (k, _)) in p.f.fmt.iter().zip(cp::FORMAT_KEYS) {
                let v = l.format(&c)[k].as_str().unwrap_or("").to_string();
                f.update(cx, |f, cx| f.set_value(v, w, cx));
            }
        }
        if p.f.q.read(cx).value() != p.s.q.as_str() {
            let q = p.s.q.clone();
            p.f.q.update(cx, |f, cx| f.set_value(q, w, cx));
        }
        if std::mem::take(&mut p.write) {
            p.f.fx.update(cx, |f, cx| f.focus(w, cx));
        }
        p.s.writing = gpui::Focusable::focus_handle(p.f.fx.read(cx), cx).is_focused(w);
        if std::mem::take(&mut p.f.rename) {
            p.f.row.update(cx, |f, cx| {
                f.focus(w, cx);
                f.select_all(w, cx);
            });
        }
        self.sync_rule(w, cx);
    }

    fn row_act(&mut self, a: RowAct, w: &mut Window, cx: &mut Cx) {
        if let Some(p) = &self.panel {
            w.focus(&p.focus.clone(), cx);
        }
        let rename = matches!(a, RowAct::Rename(_));
        let write = matches!(a, RowAct::Fx(_) | RowAct::New(_) | RowAct::Copy(_));
        self.draft(cx, |s, d| {
            s.note.clear();
            let named = |c: &str| s.draft.label(c).to_string();
            let l = match &a {
                RowAct::Hide(cs, hide) => Some(s.draft.veiled(&owned(cs), d.lot, *hide)),
                RowAct::Move(cs, to) => s.draft.placed(d.cols, d.lot, &owned(cs), to),
                RowAct::Reset(c) => Some(s.draft.plain_col(c)),
                RowAct::Clear(c) => Some(s.draft.written(c, "", d.cols)),
                RowAct::New(c) => {
                    s.add(&format!("{}2", named(c)), &format!("[{c}]"), Some(c), None, d);
                    None
                }
                RowAct::Copy(c) => {
                    let f = s.draft.value()["formulas"][c].as_str().unwrap_or("").to_string();
                    s.add(&format!("{}のコピー", named(c)), &f, Some(c), Some(c), d);
                    None
                }
                RowAct::Drop(cs) => {
                    s.drop_made(cs, d);
                    None
                }
                RowAct::Rename(c) | RowAct::Fx(c) => {
                    s.only(c);
                    None
                }
            };
            if let Some(l) = l {
                s.draft = l;
            }
        });
        if let Some(p) = &mut self.panel {
            p.f.rename = rename;
            p.write = write;
            if write {
                p.s.step = Some(Step::Made);
            }
            p.show |= write;
        }
    }

    fn save_preset(&mut self, cx: &mut Cx) {
        self.flush(cx);
        let (all, here) = (tabs::memo(&self.ui_state, PRESETS), self.scope());
        let Some(p) = &mut self.panel else { return };
        let typed = cp::preset_name(&p.f.preset.read(cx).value());
        if typed.is_empty() {
            return;
        }
        let next = cp::kept_presets(&all, &here, &typed, Some(&p.s.draft));
        p.s.note = format!("「{typed}」として登録しました");
        p.s.preset = typed;
        p.s.armed = false;
        memo::set(cx, &mut self.ui_state, PRESETS, &next);
        cx.notify();
    }

    fn drop_preset(&mut self, cx: &mut Cx) {
        let (all, here) = (tabs::memo(&self.ui_state, PRESETS), self.scope());
        let Some(p) = &mut self.panel else { return };
        if !std::mem::replace(&mut p.s.armed, true) {
            return cx.notify();
        }
        let next = cp::kept_presets(&all, &here, &p.s.preset, None);
        p.s.note = format!("「{}」を消しました", p.s.preset);
        p.s.preset.clear();
        p.s.armed = false;
        memo::set(cx, &mut self.ui_state, PRESETS, &next);
        cx.notify();
    }

    fn panel_key(&mut self, e: &gpui::KeyDownEvent, w: &mut Window, cx: &mut Cx) -> bool {
        let (key, m) = (e.keystroke.key.as_str(), e.keystroke.modifiers);
        let Some(p) = &mut self.panel else { return false };
        let typing = |f: &Entity<InputState>, cx: &Cx| gpui::Focusable::focus_handle(f.read(cx), cx).is_focused(w);
        let in_name = typing(&p.f.row, cx) || typing(&p.f.card, cx) || typing(&p.f.width, cx);
        let in_name = in_name || p.f.fb.iter().any(|f| typing(&f.1, cx)) || p.rule.as_ref().is_some_and(|r| r.typing(w, cx));
        let in_fx = gpui::Focusable::focus_handle(p.f.fx.read(cx), cx).is_focused(w);
        if key == "escape" {
            // 内側から 1 段ずつ: 引いている物・右クリックの面・打っている名前・聞いている箱・保存した設定の面・窓
            if let Some((edge, _, r)) = p.grab.take() {
                // 引く前の置き場へ戻す（送り棒は、送ったまま放す）
                if !matches!(edge, "bar" | "side") {
                    p.rect = r;
                }
            } else if p.lift.take().is_some_and(|l| l.on) || p.menu.take().is_some() || p.pick.take().is_some() {
                // 探す欄は面と一緒に消えるので、打つ所を式の欄へ戻す
                if typing(&p.f.find, cx) {
                    p.write = true;
                }
            } else if in_name || in_fx {
                p.f.stale = true;
                w.focus(&p.focus.clone(), cx);
            } else if p.s.ask.take().is_some() || std::mem::take(&mut p.s.more) {
                w.focus(&p.focus.clone(), cx);
            } else if p.rule.is_some() {
                self.rule_escape(cx);
            } else {
                self.leave_panel(Then::Close, w, cx);
            }
            cx.notify();
            return true;
        }
        if let Some(then) = p.s.ask.clone() {
            match key {
                "tab" | "down" | "up" => p.at = (p.at + if m.shift || key == "up" { 2 } else { 1 }) % 3,
                "enter" | "space" => self.answer(self.panel.as_ref().map_or(2, |p| p.at), then, cx),
                _ => return false,
            }
            cx.notify();
            return true;
        }
        if let Some((c, _)) = p.menu.clone() {
            let d = Data { cols: &self.raw, lot: &self.lot, rows: &[], count: 0 };
            let acts = cp::menu(&p.s, &c, 0., 0., d).acts();
            if matches!(key, "enter" | "space") {
                if let Some(a) = p.hot.and_then(|i| acts.get(i)).cloned() {
                    self.row_act(a, w, cx);
                }
                return true;
            }
            let Some(i) = crate::model::menu::step(acts.len(), p.hot, key) else { return false };
            p.hot = Some(i);
            cx.notify();
            return true;
        }
        if p.rule.is_some() || in_name || in_fx || typing(&p.f.find, cx) || typing(&p.f.q, cx) || typing(&p.f.preset, cx) {
            return false;
        }
        let Some(c) = p.s.focus.clone() else { return false };
        let act = match key {
            "f2" => RowAct::Rename(c),
            "delete" if p.s.draft.made(&c, &self.raw) => {
                RowAct::Drop(p.s.targets(Data { cols: &self.raw, lot: &self.lot, rows: &[], count: 0 }))
            }
            "up" | "down" if m.alt => {
                let d = Data { cols: &self.raw, lot: &self.lot, rows: &[], count: 0 };
                RowAct::Move(p.s.targets(d), if key == "up" { Spot::Up } else { Spot::Down })
            }
            "menu" | "f10" if m.shift || key == "menu" => {
                let at = cx.try_global::<Probes>().and_then(|q| q.0.get(&format!("lc={c}")).copied());
                p.hot = Some(0);
                p.menu = at.map(|b| (c, point(b.left() + px(40.), b.bottom() - px(4.))));
                cx.notify();
                return true;
            }
            _ => return false,
        };
        self.row_act(act, w, cx);
        if let Some(p) = &mut self.panel {
            p.show = true;
        }
        true
    }

    /// 指が動いた・放した（窓を動かす・大きさ・行を引く）。
    fn panel_move(&mut self, at: Point<Pixels>, w: &mut Window, cx: &mut Cx) {
        let Some(p) = &mut self.panel else { return };
        if let Some((edge @ ("bar" | "side"), from, _)) = p.grab {
            let s = if edge == "bar" { &p.scroll } else { &p.side };
            let (see, more) = (s.bounds().size.height.as_f32(), s.max_offset().y.as_f32());
            if let Some(r) = cp::Roll::of(see, more, 0.) {
                s.set_offset(point(px(0.), px(-r.offset((at.y - from.y).as_f32()))));
            }
            return cx.notify();
        }
        if let Some((edge, from, r)) = p.grab {
            p.rect =
                cp::dragged(r, edge, ((at.x - from.x).as_f32(), (at.y - from.y).as_f32()), &cp::Frame::new(screen(w), head_h(), cp::LEAST));
            return cx.notify();
        }
        let Some(l) = &mut p.lift else { return };
        l.at = at;
        if !l.on {
            if (at.y - l.from.y).as_f32().abs() < START {
                return;
            }
            l.on = true;
            self.panel_creep(cx);
        }
        self.panel_aim(cx);
        cx.notify();
    }

    /// 引いている行の置き場を決め直す（送った後も）。
    fn panel_aim(&mut self, cx: &mut Cx) {
        let d = Data { cols: &self.raw, lot: &self.lot, rows: &[], count: 0 };
        let Some(p) = &mut self.panel else { return };
        let cols = p.s.listed(d);
        let top = (p.scroll.bounds().top() + p.scroll.offset().y).as_f32();
        let Some(l) = &mut p.lift else { return };
        let lines = cols.iter().enumerate().map(|(i, c)| (c.as_str(), top + i as f32 * LINE_H, LINE_H));
        l.to = cp::drop_line(lines, l.at.y.as_f32()).map(|(c, after)| (c.to_string(), after));
        cx.notify();
    }

    /// 引いている指が一覧の上下の端に近い間、少しずつ送る。
    fn panel_creep(&mut self, cx: &mut Cx) {
        cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(EDGE).await;
            let go = this.update(cx, |me, cx| {
                let Some(p) = &me.panel else { return false };
                let Some(l) = p.lift.as_ref().filter(|l| l.on) else { return false };
                let b = p.scroll.bounds();
                let by = crate::model::listcols::edge_scroll((l.at.y - b.top()).as_f32(), b.size.height.as_f32());
                let mut o = p.scroll.offset();
                let to = (o.y - px(by)).clamp(-p.scroll.max_offset().y, px(0.));
                if to != o.y {
                    o.y = to;
                    p.scroll.set_offset(o);
                    me.panel_aim(cx);
                }
                true
            });
            if !go.unwrap_or(false) {
                return;
            }
        })
        .detach();
    }

    fn panel_up(&mut self, cx: &mut Cx) {
        let Some(p) = &mut self.panel else { return };
        if let Some((edge, ..)) = p.grab.take() {
            if matches!(edge, "bar" | "side") {
                return cx.notify();
            }
            let (x, y, w, h) = p.rect;
            let r = serde_json::json!({"x": x.round() as i64, "y": y.round() as i64, "w": w.round() as i64, "h": h.round() as i64});
            memo::set(cx, &mut self.ui_state, RECT, &r);
        } else if let Some((to, after)) = p.lift.take().filter(|l| l.on).and_then(|l| l.to) {
            self.draft(cx, |s, d| {
                let cs = s.targets(d);
                if let Some(l) = s.draft.placed(d.cols, d.lot, &owned(&cs), &Spot::By(to, after)) {
                    s.draft = l;
                }
            });
        }
        cx.notify();
    }

    /// 窓と右クリックの面の見せる値。
    pub fn panel_vm(&self) -> Option<(Vm, Option<Menu<RowAct>>)> {
        let p = self.panel.as_ref()?;
        let all = tabs::memo(&self.ui_state, PRESETS);
        let names = cp::presets(&all, &self.scope()).iter().filter_map(|p| p["name"].as_str().map(str::to_string)).collect();
        let vm = cp::view(&p.s, &self.saved_layout(), &self.table, names, self.data());
        let menu = p.menu.as_ref().map(|(c, at)| cp::menu(&p.s, c, at.x.as_f32(), at.y.as_f32(), self.data()));
        Some((vm, menu))
    }

    /// 窓（一覧の画面は見出しの帯の下から始まるので、その分を引いて置く）。
    pub(super) fn panel_box(&self, w: &Window, cx: &mut Cx) -> Option<AnyElement> {
        let (p, (vm, menu)) = (self.panel.as_ref()?, self.panel_vm()?);
        let (x, y, pw, ph) = p.rect;
        let left = div().flex().flex_col().min_h_0().h_full().border_r_1().border_color(hex(pal::LINE));
        // 左 1.25・右 1 の割り（右は 360 より狭くしない）
        let lw = ((pw - 2.) * 1.25 / 2.25).max(420.);
        let left = left
            .w(u(lw))
            .flex_none()
            .child(self.tools(&vm, w, cx))
            .children(self.conv_strip(cx))
            .child(self.line_head(&vm, cx))
            .child(self.lines(&vm, w, cx));
        let right = div()
            .id("lc-right")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&p.side)
            .pl(u(16.))
            .pr(u(if p.side.max_offset().y > px(0.5) { 16. + BAR } else { 16. }))
            .pt(u(10.));
        let right = right.child(match &vm.detail {
            Some(d) => self.card(d, w, cx),
            None => div().p(u(12.)).text_color(hex(pal::MUTED)).child("左で列を選ぶと、ここで見え方を整えられます。"),
        });
        let boxed = div()
            .absolute()
            .left(u(x))
            .top(u(y - head_h()))
            .w(u(pw))
            .h(u(ph))
            .flex()
            .flex_col()
            .occlude()
            .track_focus(&p.focus)
            .on_key_down(cx.listener(|me, e: &gpui::KeyDownEvent, w, cx| {
                if me.panel_key(e, w, cx) {
                    cx.stop_propagation();
                }
            }))
            .bg(hex(pal::SURFACE))
            .border_1()
            .border_color(hex(0x9fb4c2))
            .rounded(u(12.))
            .overflow_hidden()
            .shadow(vec![drop_shadow(0., 22., 60., alpha(0x0c2230, 0.32))])
            .text_size(u(13.))
            .text_color(hex(pal::INK))
            .child(self.panel_head(&vm, cx));
        let boxed = match self.rule_vm() {
            Some(r) => boxed.child(self.rule_body(&r, w, cx)).child(self.rule_foot(&r, cx)),
            None => boxed
                .child(
                    div().flex().flex_1().min_h_0().child(left).child(Self::rolled(right, &p.side, "side", w, cx).bg(hex(pal::SURFACE_1))),
                )
                .child(self.foot(&vm, w, cx)),
        };
        let boxed = boxed
            .child(div().absolute().right(u(3.)).bottom(u(3.)).child(path_icon("M18 4L4 18M18 11L11 18", 11., hex(pal::MUTED))))
            .children(edges(|d, e| d.on_mouse_down(MouseButton::Left, self.grab(e, cx))));
        let mut out = div().absolute().inset_0().child(boxed);
        if p.grab.is_some() || p.lift.is_some() {
            let (a, b) = (cx.entity(), cx.entity());
            let moved = move |x: f32, y: f32, held: bool, w: &mut Window, cx: &mut gpui::App| {
                a.update(cx, |me, cx| if held { me.panel_move(point(px(x), px(y)), w, cx) } else { me.panel_up(cx) })
            };
            out = out.child(listen(moved, move |_, cx| b.update(cx, |me, cx| me.panel_up(cx))));
        }
        if let Some(g) = self.ghost(&vm) {
            out = out.child(g);
        }
        if let Some(m) = &menu {
            let close = cx.listener(|me, _: &MouseDownEvent, _, cx| {
                if let Some(p) = &mut me.panel {
                    p.menu = None;
                }
                cx.notify();
            });
            let body = super::menu::rows(m, p.hot, |me: &mut Self, a, w, cx| me.row_act(a, w, cx), cx)
                .id("lc-menu")
                .occlude()
                .on_mouse_down_out(close);
            let at = anchored().position(point(px(m.x), px(m.y))).snap_to_window_with_margin(px(8.)).child(body);
            out = out.child(deferred(at).with_priority(2));
        }
        if vm.ask {
            out = out.child(self.ask_box(&vm, w, cx));
        }
        Some(out.into_any_element())
    }

    /// 窓の頭（引いて動かす）。
    fn panel_head(&self, vm: &Vm, cx: &mut Cx) -> Div {
        let x = round_btn("lc-close", "×", false)
            .tooltip(|w, cx| Tooltip::new("閉じる（保存していない変更があれば、どうするかを聞きます）").build(w, cx))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|me, _, w, cx| me.leave_panel(Then::Close, w, cx)));
        let p_making = self.panel.as_ref().is_some_and(|p| p.making);
        let (over, title) = match self.rule_vm() {
            Some(r) => (
                format!(
                    "{} ／ 列「{}」の{}",
                    vm.title,
                    vm.detail.as_ref().map_or("", |d| &d.label),
                    ["読み替え", "作り方"][usize::from(p_making)]
                ),
                r.title,
            ),
            None => ("一覧の見せ方".to_string(), vm.title.clone()),
        };
        let words = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .child(div().text_size(u(11.5)).text_color(alpha(pal::ON_FILL, 0.8)).child(over))
            .child(line(title).text_size(u(17.)).font_weight(FontWeight::BOLD));
        let d = float_head().gap(u(12.)).px(u(16.)).py(u(10.)).on_mouse_down(MouseButton::Left, self.grab("move", cx));
        Row::new(d).child(words, Some("lc-head".into())).child(x, Some("lcClose".into())).done()
    }

    /// 窓をつかむ（頭なら動かす・縁なら大きさ）。
    fn grab(&self, edge: &'static str, cx: &mut Cx) -> impl Fn(&MouseDownEvent, &mut Window, &mut gpui::App) + 'static {
        let me = cx.weak_entity();
        move |e, _, cx| {
            cx.stop_propagation();
            let _ = me.update(cx, |me, cx| {
                if let Some(p) = &mut me.panel {
                    p.grab = Some((edge, e.position, p.rect));
                }
                cx.notify();
            });
        }
    }

    /// 式で作る列を足し、式の段を出す。
    pub(super) fn add_made(&mut self, cx: &mut Cx) {
        self.draft(cx, |s, d| s.add("計算列", "", None, None, d));
        if let Some(p) = &mut self.panel {
            (p.write, p.show) = (true, true);
            // 絞りの欄の字も外す（作った列が見えるように）
            p.f.stale = true;
        }
    }

    /// 絞る欄・幅を合わせる・状態の札。
    fn tools(&self, vm: &Vm, w: &Window, cx: &mut Cx) -> Div {
        let Some(p) = &self.panel else { return div() };
        let on = |f: &Entity<InputState>, cx: &Cx| gpui::Focusable::focus_handle(f.read(cx), cx).is_focused(w);
        let q = plain_field(&p.f.q, 28., 13., on(&p.f.q, cx)).flex_1().min_w_0();
        let fit = ghost_btn("幅を内容に合わせる")
            .h(u(28.))
            .id("lc-fit")
            .cursor_pointer()
            .tooltip(|w, cx| Tooltip::new("いま並んでいる列の手で決めた幅を外して、内容に合わせます").build(w, cx))
            .on_click(cx.listener(|me, _, _, cx| me.draft(cx, |s, d| s.fit(d))));
        let add = ghost_btn("＋ 計算列を作る")
            .h(u(28.))
            .text_color(hex(pal::H_INPUT))
            .border_color(hex(pal::H_INPUT))
            .id("lc-add")
            .cursor_pointer();
        let add = add.tooltip(|w, cx| Tooltip::new("式で作る列を、右に出している列のすぐ右に足します").build(w, cx));
        let add = add.on_click(cx.listener(|me, _, _, cx| me.add_made(cx)));
        let top = Row::new(div().flex().items_center().gap(u(6.)).px(u(12.)).pt(u(10.)).pb(u(6.)));
        let top = top.child(add, Some("lcAddCol".into())).child(q, Some("lcFilter".into())).child(fit, Some("lcFitAll".into())).done();
        let mut chips = Row::new(div().flex().flex_wrap().items_center().gap(u(5.)).px(u(12.)).pb(u(8.)));
        for (c, words, on) in &vm.chips {
            let c = *c;
            let b = chip_box(*on).h(u(24.)).px(u(10.)).text_size(u(12.)).child(words.clone()).id(("lc-chip", c as usize)).cursor_pointer();
            let b = b.on_click(cx.listener(move |me, _, _, cx| {
                me.draft(cx, |s, _| {
                    s.chip = if s.chip == c { Chip::All } else { c };
                    s.note.clear();
                })
            }));
            chips = chips.child(b, Some(probe::id("lc-chip", Some(c.key()))));
        }
        if let Some(t) = &vm.q {
            let off = ghost_btn("× 外す").h(u(24.)).px(u(8.)).id("lc-clearq").cursor_pointer().on_click(cx.listener(|me, _, w, cx| {
                if let Some(p) = &mut me.panel {
                    p.s.q.clear();
                    p.f.q.update(cx, |f, cx| f.set_value("", w, cx));
                }
                cx.notify();
            }));
            chips = chips
                .child(div().ml(u(4.)).text_size(u(12.)).text_color(hex(pal::MUTED)).child(t.clone()), None)
                .child(off, Some("lcClearq".into()));
        }
        div().flex_none().child(top).child(chips.done())
    }

    /// 左の一覧の升（出す印・引く印・列・表示名・見え方）。見出しと行で同じ割り。
    fn cells(d: Div, [vis, grip, name, inl, smp]: [AnyElement; 5]) -> Div {
        let part = |f: f32| div().min_w_0().flex_basis(px(0.)).flex_grow(f);
        d.flex()
            .items_center()
            .gap(u(6.))
            .px(u(12.))
            .child(div().flex_none().w(u(22.)).child(vis))
            .child(div().flex_none().w(u(18.)).child(grip))
            .child(part(1.).child(name))
            .child(part(0.75).child(inl))
            .child(part(0.9).child(smp))
    }

    fn line_head(&self, vm: &Vm, cx: &mut Cx) -> Div {
        let all = div()
            .id("lc-all")
            .cursor_pointer()
            .child(checkbox(vm.all.0, vm.all.1, false))
            .tooltip(|w, cx| Tooltip::new("いま並んでいる列をまとめて出す／隠す").build(w, cx))
            .on_click(cx.listener(|me, _, _, cx| me.draft(cx, |s, d| s.all(d))));
        let all = Row::new(div()).child(all, Some("lcAll".into())).done();
        let d = div().flex_none().h(u(28.)).bg(hex(HEAD_BG)).border_t_1().border_b_1().border_color(hex(pal::LINE));
        let d = d.text_size(u(11.5)).font_weight(FontWeight::BOLD).text_color(hex(pal::MUTED));
        let w = |t: &'static str| line(t).into_any_element();
        let cells = [all.into_any_element(), w(""), w("列（ドラッグで並べ替え）"), w("表示名"), w("見え方（実データ 1 件）")];
        Self::cells(d, cells).pr(u(12. + BAR))
    }

    fn lines(&self, vm: &Vm, w: &Window, cx: &mut Cx) -> AnyElement {
        let Some(p) = &self.panel else { return div().into_any_element() };
        let mut col = Row::new(div().relative().flex().flex_col());
        for l in &vm.lines {
            col = col.child(self.line(l, w, cx), Some(probe::id("lc", Some(&l.key))));
        }
        if vm.lines.is_empty() {
            col = col.child(div().p(u(12.)).text_color(hex(pal::MUTED)).child("当たる列がありません"), None);
        }
        let lift = p.lift.as_ref().filter(|l| l.on).and_then(|l| l.to.as_ref());
        if let Some((k, after)) = lift.filter(|(k, _)| vm.lines.iter().any(|l| l.key == *k && !l.sel)) {
            let i = vm.lines.iter().position(|l| l.key == *k).unwrap_or(0);
            let y = (i + usize::from(*after)) as f32 * LINE_H - 1.5;
            let mark = div().absolute().left(u(8.)).right(u(8.)).top(u(y.max(0.))).h(u(3.)).rounded(u(2.)).bg(hex(pal::ACCENT));
            col = col.child(mark, None);
        }
        let list = div().id("lc-list").size_full().pr(u(BAR)).overflow_y_scroll().track_scroll(&p.scroll).child(col.done());
        Self::rolled(list, &p.scroll, "bar", w, cx).into_any_element()
    }

    /// 縦に送る面に、いつも見える送り棒を付ける（つまみを引く・溝を押すとそこへ）。
    fn rolled(body: Stateful<Div>, scroll: &ScrollHandle, edge: &'static str, w: &Window, cx: &mut Cx) -> Div {
        let see = scroll.bounds().size.height.as_f32();
        if see <= 0. {
            // 長さは描いてから分かる。次のこまで棒を出す
            w.request_animation_frame();
        }
        let roll = cp::Roll::of(see, scroll.max_offset().y.as_f32(), -scroll.offset().y.as_f32());
        let bar = roll.map(|r| {
            let thumb = div().absolute().top(u(r.at)).left(u(2.)).w(u(BAR - 4.)).h(u(r.thumb)).rounded(u(999.));
            let thumb = thumb.bg(hex(pal::FAINT)).hover(|s| s.bg(hex(pal::MUTED)));
            let track = Row::new(div().absolute().top_0().right_0().bottom_0().w(u(BAR)).bg(hex(pal::SURFACE_4)).occlude());
            let top = scroll.bounds().top();
            track.child(thumb, Some(probe::id("lc-roll", Some(edge)))).done().on_mouse_down(
                MouseButton::Left,
                cx.listener(move |me, e: &MouseDownEvent, w, cx| {
                    let y = (e.position.y - top).as_f32();
                    // 溝を押したら、つまみの真ん中をそこへ
                    let from = if (r.at..=r.at + r.thumb).contains(&y) { y - r.at } else { r.thumb / 2. };
                    if let Some(p) = &mut me.panel {
                        p.grab = Some((edge, point(px(0.), top + px(from)), p.rect));
                    }
                    me.panel_move(e.position, w, cx);
                }),
            )
        });
        div().relative().flex_1().min_h_0().min_w_0().child(body).children(bar)
    }

    fn line(&self, l: &Line, w: &Window, cx: &mut Cx) -> Stateful<Div> {
        let (press, right, vis) = (l.key.clone(), l.key.clone(), l.key.clone());
        let shown = l.shown;
        let lot = l.lot;
        let tip = if lot {
            "ロット番号の列は押して検索するので、隠せません（並びはどこへでも動かせます）"
        } else {
            "一覧に出す／隠す"
        };
        let check = div()
            .id(SharedString::from(format!("lcv-{vis}")))
            .child(checkbox(shown, false, lot))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .tooltip(move |w, cx| Tooltip::new(tip).build(w, cx))
            .when(!lot, |d| {
                d.cursor_pointer().on_click(cx.listener(move |me, _, _, cx| {
                    let c = vis.clone();
                    me.draft(cx, move |s, d| {
                        s.draft = s.draft.veiled(&[&c], d.lot, shown);
                        s.note.clear();
                    })
                }))
            });
        let check = Row::new(div()).child(check, Some(probe::id("lcv", Some(&l.key)))).done();
        let dot = || div().size(u(2.5)).rounded(u(2.)).bg(hex(GRIP));
        let dots = || div().flex().flex_col().justify_between().h(u(11.)).children((0..3).map(|_| dot()));
        let grip = div().flex().gap(u(3.)).justify_center().child(dots()).child(dots());
        let ball = |c: u32| div().flex_none().size(u(8.)).rounded(u(999.)).bg(hex(c));
        let mut name = div().flex().items_center().gap(u(6.)).child({
            let words = match (&l.conv, l.made, l.over) {
                (Some(t), true, _) => format!("変換表「{t}」で足した列"),
                (Some(t), ..) => format!("元データの列の値を、変換表「{t}」で作り替えています"),
                (_, true, _) => "計算・操作（この画面で作った列）".into(),
                (_, _, true) => "元データの列の値を、式で作り替えています".into(),
                _ => "元データ".to_string(),
            };
            // 式の列は fx の札（色だけで分けない）。元の列の丸も同じ幅に置き、名前の頭をそろえる
            let d = div().flex().flex_none().w(u(18.)).justify_center().id(SharedString::from(format!("lck-{}", l.key)));
            let d = d.child(if l.made || l.over { fx_tag(l.over) } else { ball(pal::H_INPUT) });
            d.tooltip(move |w, cx| Tooltip::new(words.clone()).build(w, cx))
        });
        name = name.child(
            div()
                .min_w_0()
                .overflow_hidden()
                .text_ellipsis()
                .whitespace_nowrap()
                .font_weight(FontWeight::BOLD)
                .text_color(hex(if shown { pal::INK } else { pal::MUTED }))
                .child(l.title.clone()),
        );
        if let Some(t) = &l.conv {
            let tag = div().flex_none().px(u(5.)).rounded(u(4.)).bg(hex(pal::SURFACE_4)).text_size(u(11.)).text_color(hex(pal::H_META));
            // 表と列が違う名なら、表の名も言う
            let words = if *t == l.key { "変換表".into() } else { format!("変換表 {t}") };
            name = name.child(tag.child(words));
        }
        if l.changes.iter().any(|t| !t.starts_with("作り方")) {
            let tip = format!("変えたこと: {}", l.changes.join("・"));
            let mark = ball(pal::ACCENT).border_1().border_color(hex(pal::AMBER_LINE));
            let mark = mark.id(SharedString::from(format!("lcg-{}", l.key)));
            name = name.child(mark.tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx)));
        }
        let name = Row::new(div()).child(name, Some(probe::id("lcn", Some(&l.key)))).done();
        let inl = match self.panel.as_ref().filter(|_| l.focus) {
            Some(p) => {
                let on = gpui::Focusable::focus_handle(p.f.row.read(cx), cx).is_focused(w);
                let f = plain_field(&p.f.row, 26., 13., on)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation());
                Row::new(div()).child(f, Some("lcInl".into())).done().into_any_element()
            }
            None => line(l.name.clone()).into_any_element(),
        };
        let smp = match (&l.sample, &l.was) {
            // 書式で替わった値は、元の値を消した線で前に添える
            (Some(t), was) => {
                let was = was.as_ref().map(|t| line(t.clone()).min_w_0().line_through().text_color(hex(pal::MUTED)));
                let now = line(t.clone()).flex_shrink_0().max_w(gpui::relative(0.7)).text_color(hex(pal::H_META));
                div().flex().items_center().gap(u(6.)).min_w_0().text_size(u(12.5)).children(was).child(now)
            }
            _ if l.bad => line("式に誤りがあります").text_size(u(12.)).font_weight(FontWeight::BOLD).text_color(hex(pal::DANGER)),
            _ if l.made => line("（どの行も空欄です）").text_size(u(12.)).text_color(hex(pal::MUTED)),
            _ => line("（値のある行がありません）").text_size(u(12.)).text_color(hex(pal::MUTED)),
        };
        let bg = if l.sel { pal::LL_PALE } else { pal::SURFACE };
        let d = div().relative().flex_none().h(u(LINE_H)).border_b_1().border_color(hex(pal::LINE_SOFT)).bg(hex(bg));
        let d = if l.sel { d } else { d.hover(|s| s.bg(hex(HOVER))) };
        let cells = [check.into_any_element(), grip.into_any_element(), name.into_any_element(), inl, smp.into_any_element()];
        let d = Self::cells(d, cells)
            .when(l.focus, |d| d.child(div().absolute().left_0().top_0().bottom_0().w(u(3.)).bg(hex(pal::H_XFER))))
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |me, e: &MouseDownEvent, _, cx| {
                    let (c, m) = (press.clone(), e.modifiers);
                    me.draft(cx, |s, d| s.press(&c, m.control || m.platform, m.shift, d));
                    if let Some(p) = &mut me.panel {
                        p.lift = Some(Lift { key: c, from: e.position, at: e.position, on: false, to: None });
                    }
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |me, e: &MouseDownEvent, w, cx| {
                    let c = right.clone();
                    me.draft(cx, |s, _| {
                        if !s.sel.contains(&c) {
                            s.only(&c);
                        }
                    });
                    if let Some(p) = &mut me.panel {
                        p.menu = Some((c, e.position));
                        p.hot = None;
                        w.focus(&p.focus.clone(), cx);
                    }
                }),
            );
        d.id(SharedString::from(format!("lc-{}", l.key)))
    }

    /// 引いている札。
    fn ghost(&self, vm: &Vm) -> Option<Div> {
        let l = self.panel.as_ref()?.lift.as_ref().filter(|l| l.on)?;
        let n = vm.lines.iter().filter(|x| x.sel).count();
        let one = || vm.lines.iter().find(|x| x.key == l.key).map(|x| if x.name.is_empty() { x.key.clone() } else { x.name.clone() });
        let words = if n > 1 { format!("{n}列") } else { one().unwrap_or_default() };
        let d = div().absolute().left(u(l.at.x.as_f32() + 12.)).top(u(l.at.y.as_f32() - head_h() + 8.)).px(u(10.)).py(u(4.));
        let d = d.rounded(u(6.)).bg(hex(pal::HEAD_FROM)).text_color(hex(pal::ON_FILL)).text_size(u(12.)).font_weight(FontWeight::BOLD);
        Some(d.shadow(vec![drop_shadow(0., 6., 16., alpha(0x0c2230, 0.28))]).child(line(words)))
    }

    /// 右の札: 列の素性と、① 見せ方。
    fn card(&self, d: &Detail, w: &Window, cx: &mut Cx) -> Div {
        let Some(p) = &self.panel else { return div() };
        let term = |k: &'static str, v: String| {
            div()
                .flex()
                .gap(u(10.))
                .child(div().flex_none().w(u(84.)).text_color(hex(pal::MUTED)).child(k))
                .child(div().flex_1().min_w_0().child(v))
        };
        let frame = || div().bg(hex(pal::SURFACE)).border_1().border_color(hex(pal::LINE)).rounded(u(9.)).mb(u(8.));
        let how = if p.s.draft.maker(&d.key).is_some() { "ルールで作る列" } else { "式で作る列" };
        let key = match (d.fresh, d.made) {
            (true, _) => format!("{how}（まだ保存していません）"),
            (_, true) => format!("{}（{how}）", d.key),
            _ => d.key.clone(),
        };
        let mut info = div().flex().flex_col().gap(u(3.)).mt(u(6.)).text_size(u(12.5));
        // まだ名前の無い作った列は、題に添える（同じことを 2 行で言わない）
        if !d.fresh {
            info = info.child(term(if d.made { "作った列" } else { "元の項目名" }, key.clone()));
        }
        // 式がまだ無い・読めない列は、式の段がそう言う（「0 件」はデータが空のように読める）
        if !d.made || !matches!(d.calc.mood, Mood::None | Mood::Bad) {
            info = info.child(term("値のある行", format!("{}・{}", d.have, d.kind)));
        }
        if d.lot {
            info = info.child(term("この列", "押すとそのロットを検索します。隠せません（並びはどこへでも動かせます）。".into()));
        }
        let top = frame().px(u(12.)).py(u(8.));
        let mut name = Row::new(div().flex().items_center().gap(u(8.)));
        let title = div().flex().flex_1().min_w_0().items_baseline().gap(u(8.));
        let title = title.child(line(d.label.clone()).text_size(u(15.)).font_weight(FontWeight::BOLD));
        let title = title.when(d.fresh, |t| t.child(line(key).flex_1().min_w_0().text_size(u(12.)).text_color(hex(pal::MUTED))));
        name = name.child(title, None);
        if d.made {
            let c = d.key.clone();
            let del = link_btn("この列を削除").id("lc-del").text_color(hex(pal::DANGER));
            let del = del.tooltip(|w, cx| Tooltip::new("消した後に、下の「元に戻す」で戻せます（Delete）").build(w, cx));
            name = name.child(
                del.on_click(cx.listener(move |me, _, w, cx| me.row_act(RowAct::Drop(vec![c.clone()]), w, cx))),
                Some("lcDel".into()),
            );
        }
        let top = top.child(name.done()).child(info);

        let mut out = div().child(top);
        // ルールで作る列は、ルールを作り方の段で選ぶ
        let steps = [(Step::Look, &d.look), (Step::Made, &d.fx), (Step::Rule, &d.read), (Step::Fmt, &d.fmt)];
        for (step, now) in steps.into_iter().filter(|s| s.0 != Step::Rule || !p.making) {
            let bad = step == Step::Made && d.calc.mood == Mood::Bad;
            let mut part = Row::new(frame()).child(self.step_head(step, now, bad, cx), Some(probe::id("lc-step", Some(step.key()))));
            if p.s.step == Some(step) {
                let body = match step {
                    Step::Look => self.look_fields(d, w, cx),
                    Step::Made if p.making => self.made_head(d, w, cx).child(self.rule_fields(d, w, cx)),
                    Step::Made => self.fx_fields(d, w, cx),
                    Step::Rule => self.rule_fields(d, w, cx),
                    Step::Fmt => self.fmt_fields(d, w, cx),
                };
                part = part.child(body.flex().flex_col().gap(u(8.)).px(u(12.)).pb(u(10.)), None);
            }
            out = out.child(part.done());
        }
        out
    }

    /// 段の見出し（右に今の値。押すと開き、開いている段を押すと畳む）。
    fn step_head(&self, step: Step, (words, set): &(String, bool), bad: bool, cx: &mut Cx) -> Stateful<Div> {
        let open = self.panel.as_ref().is_some_and(|p| p.s.step == Some(step));
        let now = line(words.clone()).ml_auto().max_w(u(300.)).px(u(8.)).py(u(2.)).rounded(u(999.)).text_size(u(12.));
        let now = if bad {
            now.bg(hex(pal::DANGER_BG)).text_color(hex(pal::DANGER)).font_weight(FontWeight::BOLD)
        } else if *set {
            now.bg(hex(pal::INPUT_SOFT)).text_color(hex(pal::H_INPUT)).font_weight(FontWeight::BOLD)
        } else {
            now.text_color(hex(pal::MUTED)).font_weight(FontWeight::NORMAL)
        };
        div()
            .id(step.word())
            .flex()
            .items_center()
            .gap(u(6.))
            .px(u(12.))
            .h(u(38.))
            .rounded(u(9.))
            .cursor_pointer()
            .text_size(u(13.5))
            .font_weight(FontWeight::BOLD)
            .hover(|s| s.bg(hex(pal::SURFACE_2)))
            .child(div().flex_none().child(step.word()))
            .child(now)
            .child(div().flex_none().w(u(12.)).text_size(u(10.)).text_color(hex(pal::MUTED)).child(if open { "▴" } else { "▾" }))
            .on_click(cx.listener(move |me, _, _, cx| me.draft(cx, |s, _| s.step = (!open).then_some(step))))
    }

    fn look_fields(&self, d: &Detail, w: &Window, cx: &mut Cx) -> Div {
        let Some(p) = &self.panel else { return div() };
        let on = |f: &Entity<InputState>, cx: &Cx| gpui::Focusable::focus_handle(f.read(cx), cx).is_focused(w);
        let name = plain_field(&p.f.card, 28., 13., on(&p.f.card, cx)).flex_1().min_w_0();
        let name = Row::new(band()).child(label("表示名"), None).child(name, Some("lcName".into())).done();
        let mut wide = Row::new(band()).child(label("幅"), None);
        // 手で決める始まりの幅は、いま一覧に出ている幅（隠している列は 120）
        let now = self.cols.iter().find(|c| c.key == d.key).map_or(120., |c| c.width);
        for (k, words, _) in Wide::ALL {
            let c = d.key.clone();
            let id = probe::id("lcW", Some(["auto", "manual", "locked"][k as usize]));
            let f = Box::new(move |s: &mut State| s.draft = s.draft.widened(&c, k, now));
            wide = wide.child(choice(&id, words, d.wide == k, f, cx), Some(id));
        }
        if d.wide == Wide::Auto {
            let auto = div().flex().items_center().h(u(28.)).w(u(64.)).px(u(8.)).rounded(u(6.)).bg(hex(pal::SURFACE_4));
            wide = wide.child(auto.text_color(hex(pal::MUTED)).child(format!("{now:.0}")), None);
        } else {
            wide = wide.child(plain_field(&p.f.width, 28., 13., on(&p.f.width, cx)).w(u(64.)), Some("lcWidth".into()));
        }
        let wide = wide.child(div().ml(u(-6.)).text_color(hex(pal::MUTED)).child("px"), None).done();
        let note = div().pl(u(102.)).text_size(u(12.)).line_height(u(18.)).text_color(hex(pal::MUTED)).child(d.wide_note);
        let sides = |head: &'static str, part: &'static str, tag: &str, opts: &[(&'static str, &'static str)], now: &str, cx: &mut Cx| {
            let mut r = Row::new(band()).child(label(head), None);
            for (k, words) in opts {
                let (c, k) = (d.key.clone(), *k);
                let id = probe::id(tag, Some(k));
                let f = Box::new(move |s: &mut State| s.draft = s.draft.aligned(&c, part, k));
                r = r.child(choice(&id, words, now == k, f, cx), Some(id));
            }
            r.done()
        };
        div()
            .child(name)
            .child(div().flex().flex_col().gap(u(3.)).child(wide).child(note))
            .child(sides("データの揃え", "data", "lcAD", &cp::DATA_SIDES, &d.data, cx))
            .child(sides("見出しの揃え", "head", "lcAH", &cp::HEAD_SIDES, &d.head, cx))
    }

    /// この列の作り方: 式の欄・列を入れる・形から始める・式の読みの答え・先頭の行の答え。
    /// 作った列の表示名と、作り方の 2 択（低い画面でも答えの表が見えるように 1 段で）。
    fn made_head(&self, d: &Detail, w: &Window, cx: &mut Cx) -> Div {
        let Some(p) = self.panel.as_ref().filter(|_| d.made) else { return div() };
        let on = gpui::Focusable::focus_handle(p.f.card.read(cx), cx).is_focused(w);
        let name = plain_field(&p.f.card, 28., 13., on).flex_1().min_w_0();
        let row = Row::new(band()).child(label("表示名"), None).child(name, Some("lcName".into()));
        div().child(self.maker_pick(row, cx).done())
    }

    fn fx_fields(&self, d: &Detail, w: &Window, cx: &mut Cx) -> Div {
        let Some(p) = &self.panel else { return div() };
        let k = &d.calc;
        let on = gpui::Focusable::focus_handle(p.f.fx.read(cx), cx).is_focused(w);
        let edge = match k.mood {
            Mood::Bad => pal::DANGER,
            _ if on => pal::H_INPUT,
            _ => pal::LINE,
        };
        // 高さは式に合わせて 2〜6 行（折り返しは、いちばん狭い段の幅で見積もる）
        let rows = p.f.fx.read(cx).value().split('\n').map(|t| (text_w(w, t, 13.5, false) / 440.).ceil().max(1.)).sum::<f32>();
        // 部品から組み立てている間は、式は読むだけなので 1 行から（答えの表が、低い画面でも見えるように）
        let rows = rows.clamp(if p.s.composed() { 1. } else { 2. }, 6.);
        // 部品の行の高さ（20）と上下の余白（8 ずつ）。足りないと、全部見えている式にも送りの棒が出る
        let high = 20. * rows + 16.;
        let area = Textarea::new(&p.f.fx).appearance(false).h(u(high)).w_full().text_size(u(13.5));
        let area =
            div().h(u(high + 6.)).px(u(2.)).py(u(2.)).border_1().border_color(hex(edge)).rounded(u(6.)).bg(hex(pal::SURFACE)).child(area);
        let bad = k.mood == Mood::Bad;
        let area = area.when(on, |d| if bad { ringed(d, pal::DANGER) } else { d.shadow(vec![focus_ring()]) });
        let area = Row::new(div()).child(area, Some("lcFx".into())).done();
        let mut tools = div().flex().gap(u(8.));
        for id in ["fxcol", "fxfun", "fxform"] {
            tools = tools.child(self.fx_pick(id, w, cx));
        }
        // 書いている関数の、引数の並びと意味
        let help = on.then_some(p.f.fx.read(cx)).and_then(|f| fxfuncs::writing(&f.value(), f.cursor()));
        let ink = match k.mood {
            Mood::Bad => pal::DANGER,
            Mood::Warn => pal::WARN_INK,
            Mood::Good => pal::LL_TEAL_DARK,
            Mood::None => pal::MUTED,
        };
        let say = |t: String, ink: u32| div().text_size(u(12.5)).line_height(u(18.)).text_color(hex(ink)).child(t);
        let mut out = div();
        if d.made {
            out = self.made_head(d, w, cx);
        }
        out = out.child(area).child(tools);
        if let Some((_, s)) = &d.parts {
            out = out.child(self.sentence(s, &d.parts_note, w, cx));
        } else {
            out = out.children(d.parts_note.iter().map(|t| say(t.clone(), pal::MUTED)));
        }
        if let Some(f) = help {
            let form = div().font_weight(FontWeight::BOLD).text_color(hex(pal::INK)).child(fxfuncs::form(f));
            let help = div().flex().flex_col().px(u(10.)).py(u(5.)).rounded(u(6.)).bg(hex(pal::SURFACE_4));
            let help = help.text_size(u(12.5)).line_height(u(18.)).child(form).child(div().text_color(hex(pal::MUTED)).child(f.2));
            out = out.child(Row::new(div()).child(help, Some("lcFxHelp".into())).done());
        }
        // 書き方の例は、空の欄の中に出ている
        let words = k.words.replace("。例: [重量] / 1000", "");
        // 部品から組み立てた式は、使う列が文に出ているので、使えることを言い直さない
        let plain = d.parts.is_some() && k.mood == Mood::Good;
        let mut state = Row::new(div().flex().items_start().gap(u(10.)));
        state = state.child(say(words, ink).flex_1().min_w_0(), Some("lcFxState".into()));
        if !d.made && !k.expr.trim().is_empty() {
            let c = d.key.clone();
            let clear = link_btn("式を外す（元の値に戻す）").id("lc-fx-clear");
            let clear = clear.on_click(cx.listener(move |me, _, w, cx| me.row_act(RowAct::Clear(c.clone()), w, cx)));
            state = state.child(clear, Some("lcFxClear".into()));
        }
        // 時間の差の単位の替え方（式の最後の字）
        let turn = match k.unit {
            "日" => "'d' を 'h' にすると時間",
            "時間" => "'h' を 'm' にすると分",
            "分" => "'m' を 'h' にすると時間",
            "秒" => "'s' を 'm' にすると分",
            _ => "",
        };
        if d.made && !turn.is_empty() && d.parts.is_none() {
            state = state.child(say(turn.into(), pal::MUTED).flex_none(), None);
        }
        out = out.when(!plain || (!d.made && !k.expr.trim().is_empty()), |out| out.child(state.done()));
        if d.made && k.mood == Mood::Good && !k.expr.trim().is_empty() {
            let tip = "保存して窓を閉じ、集計表・グラフで、この列を値（数なら合計）か行（字・日付）に置きます";
            let go = ghost_btn("集計表で値に置く")
                .h(u(26.))
                .flex_none()
                .id("lc-fx-pivot")
                .on_click(cx.listener(|me, _, _, cx| me.use_in_pivot(cx)));
            let go = go.tooltip(move |w, cx| Tooltip::new(tip).build(w, cx));
            let row = Row::new(div().flex().items_center().gap(u(10.)));
            let row = row.child(say("集計表・グラフと、ダッシュボードのカラムにも並びます".into(), pal::MUTED).flex_1().min_w_0(), None);
            out = out.child(row.child(go, Some("lcFxPivot".into())).done());
        }
        if let Some(t) = bad.then_some(&k.expr).and_then(|t| cp::hint(t)) {
            out = out.child(say(t, pal::INK));
        }
        if !k.from.is_empty() {
            out = out.child(say(k.from.clone(), pal::WARN_INK));
        }
        if !k.tries.is_empty() {
            out = out.child(answers(&k.from_head, k.unit, &k.tries));
        }
        if !k.users.is_empty() {
            out = out.child(say(format!("この列を使っている式: {}", k.users.join("・")), pal::MUTED));
        }
        out
    }

    /// 開いている選びに並ぶ物（探す字で絞る）。
    fn fx_opts(&self, cx: &gpui::App) -> Vec<(&'static str, Vec<FxOpt>)> {
        let Some(p) = &self.panel else { return Vec::new() };
        let Some(own) = &p.s.focus else { return Vec::new() };
        let q = p.f.find.read(cx).value().trim().to_lowercase();
        let cols = cp::fx_cols(&p.s.draft, &self.raw, &self.lot, own);
        let groups: Vec<(&'static str, Vec<FxOpt>)> = match p.pick.as_deref() {
            Some("fxcol") => {
                let on = |c: &(String, String)| c.0.to_lowercase().contains(&q) || c.1.to_lowercase().contains(&q);
                let opt = |(name, note): (String, String)| FxOpt {
                    put: Put::Text(format!("[{name}]"), 0),
                    id: name.clone(),
                    name,
                    note,
                    on: None,
                };
                vec![("", cols.into_iter().filter(on).map(opt).collect())]
            }
            Some("fxfun") => {
                let opt = |f: &&fxfuncs::Func| FxOpt {
                    id: f.0.into(),
                    name: fxfuncs::form(f),
                    note: fxfuncs::brief(f),
                    put: {
                        let (t, back) = fxfuncs::put(f);
                        Put::Text(t, back)
                    },
                    on: None,
                };
                fxfuncs::find(&q).into_iter().map(|(g, fs)| (g, fs.iter().map(opt).collect())).collect()
            }
            Some("fxform") => {
                let now = p.s.parts().map(|x| x.spec.kind.as_str());
                let read = |(name, note): &(String, String)| {
                    let key = if name == "この列" { own } else { [note, name][usize::from(note.is_empty())] };
                    (name.clone(), key.clone())
                };
                let opt = |k: &(&str, &str, &str)| {
                    let spec = cp::begun(k.0, cols.iter().map(read).collect(), self.pages.first());
                    let put = fcalc::build(&spec);
                    // 例の字は、入る式の境目と答え（○・×）に合わせる
                    let edge = put.split(">= ").nth(1).and_then(|t| t.split(',').next()).unwrap_or("1000").to_string();
                    let mut note = k.2.replace("「重」", "「○」").replace("1000", &edge);
                    // つなぐ例も、入る列の名で
                    if let ("join", [a, b, ..]) = (k.0, &spec.terms[..]) {
                        note = note.replace("合金-調質", &format!("{}-{}", a.col, b.col));
                    }
                    FxOpt { id: k.1.into(), name: k.1.into(), note, put: Put::Parts(spec), on: now.map(|n| n == k.0) }
                };
                vec![("", fcalc::KINDS.iter().map(opt).collect())]
            }
            Some(id) if id.starts_with("lr-") || id == "lcRule" => vec![("", self.rule_opts(id, &q).unwrap_or_default())],
            Some(id) => {
                let (Some(slot), Some(x)) = (fcalc::slot(id), p.s.parts()) else { return Vec::new() };
                let names: Vec<String> = cols.iter().map(|c| c.0.clone()).collect();
                let now = fcalc::get(&x.spec, &slot);
                let opt = |(v, name): (String, String)| {
                    let note = cols.iter().find(|c| c.0 == name).map_or(String::new(), |c| c.1.clone());
                    FxOpt { on: Some(v == now), id: v.clone(), name, note, put: Put::Slot(slot.clone(), v) }
                };
                let on = |o: &FxOpt| q.is_empty() || o.name.to_lowercase().contains(&q) || o.note.to_lowercase().contains(&q);
                vec![("", fcalc::options(&x.spec, &slot, &names).into_iter().map(opt).filter(on).collect())]
            }
            None => Vec::new(),
        };
        groups.into_iter().filter(|g| !g.1.is_empty()).collect()
    }

    /// 式に差し込む物の選び（fxcol … 列・fxfun … 関数・fxform … 式の形）。
    fn fx_pick(&self, id: &'static str, w: &Window, cx: &mut Cx) -> Div {
        let Some(p) = &self.panel else { return div() };
        let open = p.pick.as_deref() == Some(id);
        // 探す欄・面の幅・説明の幅（説明の頭をそろえて読み比べられるように）
        let (words, find, wide, note_w) = match id {
            "fxcol" => ("＋ 列", true, 260., 0.),
            "fxfun" => ("＋ 関数", true, 570., 226.),
            _ => ("＋ 式の形を入れる", false, 632., 476.),
        };
        let shape = (id == "fxform").then_some(p).and_then(|p| p.s.parts());
        let shape = shape.and_then(|x| fcalc::KINDS.iter().find(|k| k.0 == x.spec.kind));
        let words = shape.map_or(words.to_string(), |k| format!("式の形: {}", k.1));
        let sel = self.fx_box(id.into(), words, find, cx);
        let out = Row::new(div().relative().min_w_0().when(id == "fxform", |d| d.flex_1())).child(sel, Some(id.into())).done();
        if !open {
            return out;
        }
        let body = self.fx_list(id.into(), find, wide, note_w, w, cx);
        // 説明の分だけ広い面は、右の端をそろえて窓からはみ出さないように
        let at = div().absolute().bottom(u(-2.));
        out.child(if id == "fxcol" { at.left_0().child(drop_list(28., body, 3)) } else { at.right_0().child(drop_right(28., body, 3)) })
    }

    /// 部品の文（選ぶ欄・打つ欄・地の字）。離さない組ごとに折り返す。
    fn sentence(&self, s: &[Part], notes: &[String], w: &Window, cx: &mut Cx) -> Div {
        let Some(p) = &self.panel else { return div() };
        let mut out = div().flex().flex_wrap().items_center().gap(u(6.)).px(u(8.)).py(u(8.)).rounded(u(6.)).bg(hex(pal::SURFACE_4));
        let full = s.iter().any(|x| matches!(x, Part::Drop { i } if *i == TERMS - 1));
        let mut later = false;
        for group in fcalc::pairs(s) {
            // 文の後の付け足し（小数・区切り）は、境の線で文と分ける
            let extra = matches!(&group[0], Part::Word { text } if text == "小数" || text == "区切り");
            if extra && full {
                let stop = dashed(&format!("項は {TERMS} つまで"), true).id("fb-full").text_color(hex(pal::MUTED)).bg(hex(pal::SURFACE_4));
                out = out.child(Row::new(div().flex_none()).child(stop, Some("fb-full".into())).done());
            }
            let g = div().flex().flex_none().items_center().gap(u(6.));
            // 条件の文は、もし・なら・そうでなければ を 1 段ずつにし、欄の左端をそろえる
            let lead = matches!(&group[0], Part::Word { text } if BRANCH.contains(&text.as_str()));
            let g = g.when(lead && later, |g| g.w_full());
            later = true;
            let mut g = Row::new(g.when(extra, |g| g.ml(u(4.)).pl(u(10.)).border_l_1().border_color(hex(pal::LINE))));
            // 値を打つ項は、打つ欄の右の ▾ で列に替える
            let typed = |x: &[Part]| matches!(x, [Part::Pick { slot: Slot::Col(_), .. }, Part::Type { slot: Slot::Val(_), .. }]);
            let turn = (1..group.len()).find(|i| typed(&[group[i - 1].clone(), group[*i].clone()]));
            for (i, part) in group.iter().enumerate() {
                if turn == Some(i + 1) {
                    continue;
                }
                let wide = match part {
                    // 列の選びは名前の幅に（文が 1 段に収まるように。長い名は切り、指を置くと全部）
                    Part::Pick { slot: Slot::Col(_), text } => (text_w(w, text, 13., false) + 38.).clamp(64., 210.),
                    Part::Pick { text, .. } => text_w(w, brief(text), 13., false) + 38.,
                    part => fcalc::part_w(part),
                };
                let wide = u(wide);
                g = match part {
                    Part::Word { text } => {
                        let t = div().flex_none().text_size(u(12.5)).text_color(hex(pal::MUTED)).child(text.clone());
                        g.child(t.when(lead && i == 0, |t| t.w(u(text_w(w, BRANCH[2], 12.5, false) + 1.))), None)
                    }
                    Part::Pick { slot, text } => {
                        let id = SharedString::from(fcalc::pick_name(slot));
                        let (col, open) = (matches!(slot, Slot::Col(_)), p.pick.as_ref() == Some(&id));
                        let sel = self.fx_box(id.clone(), brief(text).to_string(), col, cx).w(wide);
                        let mut d = div().relative().flex_none().child(sel);
                        if open {
                            let list = self.fx_list(id.clone(), col, if col { 260. } else { 180. }, 0., w, cx);
                            d = d.child(div().absolute().left_0().bottom(u(-2.)).child(drop_list(28., list, 3)));
                        }
                        g.child(d, Some(id))
                    }
                    Part::Type { slot, .. } => {
                        let Some((_, f)) = p.f.fb.iter().find(|f| f.0 == *slot) else { continue };
                        let on = gpui::Focusable::focus_handle(f.read(cx), cx).is_focused(w);
                        let id = match slot {
                            Slot::Val(i) => format!("fb-val={i}"),
                            Slot::Sep => "fb-sep".into(),
                            Slot::Start => "fb-start".into(),
                            _ => "fb-count".into(),
                        };
                        let (Slot::Val(k), true) = (slot, turn == Some(i)) else {
                            g = g.child(plain_field(f, 28., 13., on).flex_none().w(wide), Some(id.into()));
                            continue;
                        };
                        g.child(self.turning((f, format!("fb-val={k}"), wide), on, fcalc::pick_name(&Slot::Col(*k)).into(), w, cx), None)
                    }
                    Part::Drop { i } => {
                        let (id, i) = (probe::id("fb-drop", Some(&i.to_string())), *i);
                        // 「掛ける」の × と紛れないよう、ごみ箱の絵で
                        let x = bin_btn().hover(|s| s.bg(hex(pal::SURFACE))).id(id.clone()).cursor_pointer();
                        let x = x.tooltip(|w, cx| Tooltip::new("この項を外します").build(w, cx));
                        g.child(x.on_click(cx.listener(move |me, _, w, cx| me.compose(|s| fcalc::drop_term(s, i), w, cx))), Some(id))
                    }
                    Part::Add { text } => {
                        let x = dashed(text, true).id("fb-add").cursor_pointer();
                        g.child(x.on_click(cx.listener(|me, _, w, cx| me.compose(fcalc::add_term, w, cx))), Some("fb-add".into()))
                    }
                };
            }
            out = out.child(g.done());
        }
        for t in notes {
            out = out.child(div().w_full().text_size(u(12.)).line_height(u(17.)).text_color(hex(pal::MUTED)).child(t.clone()));
        }
        out
    }

    /// 値を打つ欄と、列に替える ▾ を 1 つの枠にした物。
    fn turning(&self, (f, name, wide): (&Entity<InputState>, String, Pixels), on: bool, id: SharedString, w: &Window, cx: &mut Cx) -> Div {
        let open = self.panel.as_ref().is_some_and(|p| p.pick.as_ref() == Some(&id));
        let field = plain_field(f, 26., 13., false).border_0().w(wide);
        let turn = self.fx_box(id.clone(), String::new(), true, cx).w(u(28.)).h(u(26.)).px(u(7.)).gap_0().border_0().border_l_1();
        // 打つ所と、押す所の境
        let turn = turn.rounded_l(px(0.)).bg(hex(pal::SURFACE_2));
        let turn = turn.tooltip(|w, cx| Tooltip::new("値の代わりに、列から選ぶ").build(w, cx));
        let mut d = div().relative().flex_none().child(turn);
        if open {
            let list = self.fx_list(id.clone(), true, 260., 0., w, cx);
            d = d.child(div().absolute().left_0().bottom(u(-2.)).child(drop_list(28., list, 3)));
        }
        let b =
            div().flex().flex_none().items_center().h(u(28.)).rounded(u(6.)).border_1().border_color(hex(pal::LINE)).bg(hex(pal::SURFACE));
        let b = if on { ringed(b, pal::H_INPUT) } else { b };
        Row::new(b).child(field, Some(name.into())).child(d, Some(id)).done()
    }

    /// 選びの欄（押すと開く・もう一度で閉じる）。
    fn fx_box(&self, id: SharedString, words: String, find: bool, cx: &mut Cx) -> Stateful<Div> {
        let open = self.panel.as_ref().is_some_and(|p| p.pick.as_ref() == Some(&id));
        let sel = select_box(words, open).id(id.clone()).h(u(28.)).cursor_pointer();
        sel.on_click(cx.listener(move |me, _, w, cx| {
            let Some(p) = &mut me.panel else { return };
            p.pick = if p.pick.as_ref() == Some(&id) { None } else { Some(id.clone()) };
            p.picks.set_offset(point(px(0.), px(0.)));
            if p.pick.is_some() && find {
                p.f.find.update(cx, |f, cx| {
                    f.set_placeholder(if id != "fxfun" { "列名で探す" } else { "名前・使いみちで探す" }, w, cx);
                    f.set_value("", w, cx);
                    f.focus(w, cx);
                });
            }
            cx.notify();
        }))
    }

    /// 開いた選びの面（探す欄と並び）。note_w は説明の幅（0 は字の幅）。
    fn fx_list(&self, id: SharedString, find: bool, wide: f32, note_w: f32, w: &Window, cx: &mut Cx) -> Stateful<Div> {
        let Some(p) = &self.panel else { return div().id("fx-none") };
        let groups = self.fx_opts(cx);
        let none = groups.is_empty();
        let mut list = Row::new(div().flex().flex_col());
        for (head, opts) in groups {
            if !head.is_empty() {
                list = list.child(select_group(head), None);
            }
            for o in opts {
                let (key, put) = (SharedString::from(format!("opt:{id}|{}", o.id)), o.put);
                let name =
                    o.on.map_or_else(|| pick_opt(o.name.clone()), |on| select_opt(o.name.clone(), on)).id(key.clone()).cursor_pointer();
                let d = name.when(!o.note.is_empty(), |d| {
                    let note = div().flex_none().text_size(u(12.)).text_color(hex(pal::MUTED)).child(o.note);
                    d.child(if note_w > 0. { note.w(u(note_w)) } else { note })
                });
                // 「値を打つ…」は、列の名の並びと線で分ける
                let d = d.when(o.name == fcalc::TYPED, |d| d.border_b_1().border_color(hex(pal::LINE)));
                let d = d.when(o.id == "__new", |d| d.border_t_1().border_color(hex(pal::LINE)));
                let d = d.on_click(cx.listener(move |me, _, w, cx| me.put_opt(put.clone(), w, cx)));
                list = list.child(d, Some(key));
            }
        }
        // 式の欄を覆わないように、下に開く高さに収める（探す欄の分は並びを低く）
        let part = match () {
            _ if find || note_w > 0. => 0.32,
            // 比べ方は決まった数なので、どの大きさでも全部見せる
            _ if id.starts_with("lr-op") => 0.53,
            _ => 0.42,
        };
        let high = (w.viewport_size().height.as_f32() / crate::theme::zoom() * part / 26.).floor() * 26. - if find { 39. } else { 0. };
        let body = long_list(div().id("fx-opts").child(list.done()), &p.picks, high);
        let empty = div().px(u(12.)).py(u(8.)).text_size(u(12.5)).text_color(hex(pal::MUTED)).child("当てはまる物がありません");
        let mut wide = select_list().occlude().min_w(u(wide));
        if find {
            let on = gpui::Focusable::focus_handle(p.f.find.read(cx), cx).is_focused(w);
            let f = Row::new(div().px(u(8.)).py(u(4.))).child(plain_field(&p.f.find, 28., 13., on), Some("fxfind".into())).done();
            wide = wide.child(f);
        }
        let body = if none { wide.child(empty) } else { wide.child(body) };
        body.id("fx-list").on_mouse_down_out(cx.listener(move |me, e: &MouseDownEvent, _, cx| {
            if let Some(p) = me.panel.as_mut().filter(|_| !super::listcond::pressed(&id, e, cx)) {
                p.pick = None;
                cx.notify();
            }
        }))
    }

    /// 値の整え方: 種類・（数なら）小数桁と 3 桁区切り・（日付なら）形・単位と、元の値 → 一覧に出る値。
    fn fmt_fields(&self, d: &Detail, w: &Window, cx: &mut Cx) -> Div {
        let Some(p) = &self.panel else { return div() };
        let f = &d.format;
        let on = |f: &Entity<InputState>, cx: &Cx| gpui::Focusable::focus_handle(f.read(cx), cx).is_focused(w);
        let set = |k: &'static str, v: serde_json::Value| -> Change {
            let c = d.key.clone();
            Box::new(move |s: &mut State| s.draft = s.draft.formatted(&c, k, v.clone()))
        };
        let mut kinds = Row::new(band()).child(label("種類"), None);
        for (k, words) in KINDS {
            let id = probe::id("lcK", Some(k));
            kinds = kinds.child(choice(&id, words, f.kind == k, set("kind", k.into()), cx), Some(id));
        }
        let mut out = div().child(kinds.done());
        let typed = |i: usize, wide: f32, cx: &Cx| plain_field(&p.f.fmt[i], 28., 13., on(&p.f.fmt[i], cx)).w(u(wide));
        if f.kind == "number" {
            let mut dec = Row::new(div().flex().flex_none().gap(u(3.)));
            for (v, words) in
                std::iter::once((String::new(), "元の桁".to_string())).chain((0..=DECIMALS).map(|n| (n.to_string(), n.to_string())))
            {
                let id = probe::id("lcDec", Some(&v));
                let sel = f.decimals == v;
                let b = div().flex().items_center().justify_center().h(u(26.)).min_w(u(26.)).px(u(7.)).rounded(u(6.)).border_1();
                let b = if sel {
                    b.bg(hex(pal::INPUT_SOFT)).border_color(hex(pal::H_INPUT)).text_color(hex(pal::H_INPUT)).font_weight(FontWeight::BOLD)
                } else {
                    b.border_color(hex(pal::LINE)).hover(|s| s.bg(hex(pal::SURFACE_4)))
                };
                let to = set("decimals", v.into());
                let b = b.id(id.clone()).cursor_pointer().child(line(words));
                dec = dec.child(b.on_click(cx.listener(move |me, _, _, cx| change(me, &to, cx))), Some(id));
            }
            let dec = band().child(label("小数の桁")).child(dec.done());
            let to = set("thousands", (!f.thousands).into());
            let b = div().id("lcThou").flex().flex_none().items_center().gap(u(6.)).h(u(24.)).cursor_pointer();
            let b = b.child(checkbox(f.thousands, false, false)).child(line("3 桁ごとに区切る（1,234）"));
            let thou = Row::new(band())
                .child(label("桁の区切り"), None)
                .child(b.on_click(cx.listener(move |me, _, _, cx| change(me, &to, cx))), Some("lcThou".into()));
            out = out.child(dec).child(thou.done());
        }
        if f.kind == "datetime" {
            let note = "y=年 M=月 d=日 H=時 m=分 s=秒 ddd=曜日（2 つ重ねると 0 埋め）";
            let row = Row::new(band())
                .child(label("形"), None)
                .child(self.pattern_pick(d, cx), None)
                .child(typed(0, 190., cx), Some("lcPattern".into()));
            let note = div().pl(u(102.)).text_size(u(12.)).line_height(u(18.)).text_color(hex(pal::MUTED)).child(note);
            out = out.child(div().flex().flex_col().gap(u(3.)).child(row.done()).child(note));
        } else if !f.kind.is_empty() {
            let row = Row::new(band())
                .child(label(if f.kind == "text" { "前後の字" } else { "単位" }), None)
                .child(typed(1, 110., cx), Some("lcPre".into()))
                .child(div().text_color(hex(pal::MUTED)).child("値"), None)
                .child(typed(2, 110., cx), Some("lcSuf".into()));
            out = out.child(row.done());
        }
        let why = div().text_size(u(12.)).line_height(u(18.)).text_color(hex(pal::WARN_INK)).child(f.unread.clone());
        out.when(!f.unread.is_empty(), |d| d.child(why)).child(tries(&f.tries))
    }

    /// 日付の形の選び（並びには、この列の値をその形にした字を添える）。
    fn pattern_pick(&self, d: &Detail, cx: &mut Cx) -> Div {
        let (f, open) = (&d.format, self.panel.as_ref().is_some_and(|p| p.pick.as_deref() == Some("pattern")));
        let now = f.patterns.iter().find(|p| p.0 == f.pattern);
        let words = now.map_or("自分で決めた形", |p| if p.1.is_empty() { p.0 } else { &p.1 });
        let sel = select_box(words.to_string(), open).id("lcPreset").h(u(28.)).w(u(170.)).cursor_pointer();
        let sel = sel.on_click(cx.listener(|me, _, _, cx| {
            me.flush(cx);
            if let Some(p) = &mut me.panel {
                p.pick = if p.pick.is_some() { None } else { Some("pattern".into()) };
            }
            cx.notify();
        }));
        let out = Row::new(div().relative().flex_none()).child(sel, Some("lcPreset".into()));
        if !open {
            return out.done();
        }
        let mut list = Row::new(div().flex().flex_col());
        for (k, eg) in &f.patterns {
            let id = SharedString::from(format!("opt:lcPreset|{k}"));
            let (c, k) = (d.key.clone(), *k);
            let words = if eg.is_empty() { k } else { eg };
            let opt = select_opt(words.to_string(), k == f.pattern).id(id.clone()).cursor_pointer();
            let opt = opt.child(div().flex_none().text_size(u(12.)).font_weight(FontWeight::NORMAL).text_color(hex(pal::MUTED)).child(k));
            let opt =
                opt.on_click(cx.listener(move |me, _, _, cx| me.draft(cx, |s, _| s.draft = s.draft.formatted(&c, "pattern", k.into()))));
            list = list.child(opt, Some(id));
        }
        // 並びに無い形は、右の欄に打つ
        let own = select_opt("自分で決める…", now.is_none()).id("own").cursor_pointer().on_click(cx.listener(|me, _, w, cx| {
            if let Some(p) = &mut me.panel {
                p.pick = None;
                p.f.fmt[0].update(cx, |f, cx| {
                    f.focus(w, cx);
                    f.select_all(w, cx);
                });
            }
            cx.notify();
        }));
        let own = own.border_t_1().border_color(hex(pal::LINE_SOFT));
        let list = list.child(own, Some("opt:lcPreset|".into()));
        let list =
            select_list().occlude().min_w(u(330.)).child(list.done()).on_mouse_down_out(cx.listener(|me, e: &MouseDownEvent, _, cx| {
                // 欄の上の押下は、欄の側（開く／閉じる）に任せる
                let on = cx.try_global::<Probes>().and_then(|p| p.0.get("lcPreset").copied()).is_some_and(|b| b.contains(&e.position));
                if let Some(p) = me.panel.as_mut().filter(|_| !on) {
                    p.pick = None;
                    cx.notify();
                }
            }));
        out.done().child(div().absolute().left_0().bottom(u(-2.)).child(drop_list(28., list, 3)))
    }

    /// 足: 保存した設定・数・知らせ・既定に戻す・保存。
    fn foot(&self, vm: &Vm, w: &Window, cx: &mut Cx) -> Div {
        let more = self.panel.as_ref().is_some_and(|p| p.s.more);
        let open = ghost_btn(if more { "保存した設定・書き出し ▴" } else { "保存した設定・書き出し ▾" })
            .id("lc-more")
            .cursor_pointer()
            .on_click(cx.listener(|me, _, _, cx| {
                me.asking = None;
                me.unread = None;
                me.draft(cx, |s, _| {
                    s.more = !s.more;
                    s.armed = false;
                })
            }));
        let mut left = Row::new(div().relative().flex_none()).child(open, Some("lcMore".into()));
        if more {
            left = left.child(self.preset_box(vm, w, cx), None);
        }
        let reset = ghost_btn("既定に戻す")
            .id("lc-reset")
            .cursor_pointer()
            .tooltip(|w, cx| Tooltip::new("並び・表示・幅・表示名・揃えなどを既定に戻します（下の「元に戻す」で戻せます）").build(w, cx))
            .on_click(cx.listener(|me, _, _, cx| me.draft(cx, |s, _| s.reset())));
        let save = done_btn("保存", false).id("lc-save").cursor_pointer().on_click(cx.listener(|me, _, _, cx| {
            if me.save_panel(cx) {
                me.go(Then::Close, cx);
            }
        }));
        let d = div().flex().flex_none().items_center().gap(u(10.)).px(u(16.)).py(u(10.)).border_t_1().border_color(hex(pal::LINE));
        let (note, ink) = match (vm.wrong.is_empty(), vm.half) {
            (false, _) => (vm.wrong.clone(), pal::DANGER),
            (_, true) => (vm.note.clone(), pal::AMBER_INK),
            _ => (vm.note.clone(), pal::LL_TEAL_DARK),
        };
        let back = vm.undo.then(|| {
            let b = link_btn("元に戻す").id("lcUndo").on_click(cx.listener(|me, _, _, cx| me.draft(cx, |s, _| s.undo())));
            Row::new(div()).child(b, Some("lcUndo".into())).done()
        });
        // 知らせのすぐ右に戻すボタンを置く（残りの幅は、どちらかの右に空ける）
        let note = line(note).min_w_0().text_size(u(12.5)).text_color(hex(ink));
        let (note, back) = match back {
            Some(b) => (note, Some(div().flex().flex_1().child(b))),
            None => (note.flex_1(), None),
        };
        let row = Row::new(d.bg(hex(pal::SURFACE_2)).rounded_b(u(11.)))
            .child(left.done(), None)
            .child(div().flex_none().child(vm.count.clone()), Some("lcCount".into()))
            .child(note, Some("lcNote".into()));
        let row = if let Some(b) = back { row.child(b, None) } else { row };
        row.child(reset, Some("lcReset".into())).child(save, Some("lcSave".into())).done()
    }

    /// 保存した設定の面（足のボタンの上に出す）。
    fn preset_box(&self, vm: &Vm, w: &Window, cx: &mut Cx) -> AnyElement {
        let Some(p) = &self.panel else { return div().into_any_element() };
        let label = |t: &'static str| div().text_size(u(12.)).font_weight(FontWeight::BOLD).text_color(hex(pal::MUTED)).child(t);
        let none = vm.presets.is_empty();
        let now = match (vm.preset.as_str(), none) {
            (_, true) => "まだありません".to_string(),
            ("", _) => "選ぶと読み込みます".to_string(),
            (n, _) => n.to_string(),
        };
        let sel = select_box(now, p.pick.as_deref() == Some("preset")).id("lc-psel").when(!none, |d| {
            d.cursor_pointer().on_click(cx.listener(|me, _, _, cx| {
                if let Some(p) = &mut me.panel {
                    p.pick = if p.pick.is_some() { None } else { Some("preset".into()) };
                }
                cx.notify();
            }))
        });
        let mut pick = Row::new(div().relative().flex_1().min_w_0()).child(sel, Some("lcPresetSel".into()));
        if p.pick.as_deref() == Some("preset") {
            let mut list = Row::new(div().flex().flex_col());
            for n in &vm.presets {
                let id = SharedString::from(format!("opt:lcPresetSel|{n}"));
                let to = n.clone();
                let opt = select_opt(n.clone(), *n == vm.preset).id(id.clone()).cursor_pointer();
                let opt = opt.on_click(cx.listener(move |me, _, w, cx| {
                    let all = tabs::memo(&me.ui_state, PRESETS);
                    let table = me.table.clone();
                    let found = cp::presets(&all, &table).into_iter().find(|p| p["name"].as_str() == Some(to.as_str())).cloned();
                    if let Some(v) = found {
                        me.draft(cx, |s, d| s.load(&v, d));
                        if let Some(p) = &me.panel {
                            p.f.preset.update(cx, |f, cx| f.set_value(to.clone(), w, cx));
                        }
                    }
                }));
                list = list.child(opt, Some(id));
            }
            let list = select_list()
                .id("lc-popts")
                .occlude()
                .min_w(u(200.))
                .max_h(u(240.))
                .overflow_y_scroll()
                .child(list.done())
                .on_mouse_down_out(cx.listener(|me, e: &MouseDownEvent, _, cx| {
                    // 欄の上の押下は、欄の側（開く／閉じる）に任せる
                    let on =
                        cx.try_global::<Probes>().and_then(|p| p.0.get("lcPresetSel").copied()).is_some_and(|b| b.contains(&e.position));
                    if let Some(p) = me.panel.as_mut().filter(|_| !on) {
                        p.pick = None;
                        cx.notify();
                    }
                }));
            pick = pick.child(div().absolute().left_0().bottom(u(32.)).child(deferred(list).with_priority(3)), None);
        }
        let del = match (vm.preset.is_empty(), p.s.armed) {
            (true, _) => ghost_off("消す").into_any_element(),
            (_, armed) => ghost_btn(if armed { "もう一度押すと消えます" } else { "消す" })
                .text_color(hex(pal::DANGER))
                .id("lc-pdel")
                .cursor_pointer()
                .on_click(cx.listener(|me, _, _, cx| me.drop_preset(cx)))
                .into_any_element(),
        };
        let on = gpui::Focusable::focus_handle(p.f.preset.read(cx), cx).is_focused(w);
        let ready = !cp::preset_name(&p.f.preset.read(cx).value()).is_empty();
        let save = if ready {
            ghost_btn("登録").id("lc-psave").cursor_pointer().on_click(cx.listener(|me, _, _, cx| me.save_preset(cx))).into_any_element()
        } else {
            ghost_off("登録").into_any_element()
        };
        let row = || Row::new(div().flex().items_center().gap(u(6.)));
        let close = cx.listener(|me, e: &MouseDownEvent, _, cx| {
            let on = cx.try_global::<Probes>().and_then(|p| p.0.get("lcMore").copied()).is_some_and(|b| b.contains(&e.position));
            if let Some(p) = me.panel.as_mut().filter(|p| !on && p.pick.is_none()) {
                p.s.more = false;
                p.s.armed = false;
                cx.notify();
            }
        });
        let body = div()
            .id("lc-presets")
            .occlude()
            .flex()
            .flex_col()
            .gap(u(8.))
            .w(u(360.))
            .p(u(12.))
            .bg(hex(pal::SURFACE))
            .border_1()
            .border_color(hex(pal::POP_LINE))
            .rounded(u(10.))
            .shadow(vec![drop_shadow(0., 18., 44., alpha(0x0c2230, 0.24))])
            .child(label("保存した設定を読み込む"))
            .child(row().child(pick.done(), None).child(del, Some("lcPresetDel".into())).done())
            .child(label("いまの形に名前を付けて登録（同じ名前は上書き）"))
            .child(
                row()
                    .child(plain_field(&p.f.preset, 30., 13., on).flex_1().min_w_0(), Some("lcPresetName".into()))
                    .child(save, Some("lcPresetSave".into()))
                    .done(),
            )
            .child(self.io_foot(At::Columns, "表示列の設定ファイル", cx))
            .on_mouse_down_out(close);
        div().absolute().left_0().bottom(u(36.)).child(deferred(body).with_priority(1)).into_any_element()
    }

    /// 保存していない違いがあるときに聞く箱（見出しの帯も覆い、箱のほかは押せない）。
    /// 閉じる前の確かめを開いている（Tab で、窓のボタンを選ぶ）。
    pub fn owns_tab(&self) -> bool {
        self.panel.as_ref().is_some_and(|p| p.s.ask.is_some())
    }

    fn ask_box(&self, vm: &Vm, w: &Window, cx: &mut Cx) -> AnyElement {
        let at = self.panel.as_ref().map_or(2, |p| p.at);
        let then = self.panel.as_ref().and_then(|p| p.s.ask.clone()).unwrap_or(Then::Close);
        let (what, go) = match &then {
            Then::Close => ("表示列の窓を閉じる".to_string(), "保存してから閉じます"),
            Then::Table(t) => (format!("表を「{t}」に替える"), "保存してから替えます"),
            Then::Equip(_, name) => (format!("設備を「{name}」に替える"), "保存してから替えます"),
        };
        let row = |i: usize, b: Div, id: &'static str, small: &'static str| {
            let then = then.clone();
            let b = b.h(u(34.)).justify_center().cursor_pointer().when(at == i, |b| b.shadow(vec![focus_ring()]));
            let b = b.id(id).on_click(cx.listener(move |me, _, _, cx| me.answer(i, then.clone(), cx)));
            let b = Row::new(div().flex_none().w(u(150.)).flex().flex_col()).child(b, Some(probe::id("us", Some(id)))).done();
            div().flex().items_center().gap(u(12.)).child(b).child(div().text_size(u(12.5)).text_color(hex(0x4b5a68)).child(small))
        };
        let throw = ghost_btn("保存せずに進む").text_color(hex(DISCARD));
        let rows = div()
            .flex()
            .flex_col()
            .gap(u(10.))
            .mt(u(16.))
            .child(row(0, primary_btn("保存して進む"), "save", go))
            .child(row(1, throw, "discard", "直した所は消えます"))
            .child(row(2, ghost_btn("戻る"), "back", "この画面に残ります"));
        let sign = div().flex().flex_none().items_center().justify_center().size(u(24.)).rounded(u(999.)).bg(hex(pal::AMBER_SOFT));
        let sign = sign.font_weight(FontWeight::EXTRA_BOLD).text_color(hex(pal::WARN_INK)).child("!");
        let head = div().text_size(u(16.)).font_weight(FontWeight::BOLD).child("保存していない変更があります");
        let body = div()
            .pl(u(34.))
            .mt(u(10.))
            .text_size(u(13.5))
            .child(format!("{what}前に、次の変更をどうしますか。"))
            .child(div().mt(u(6.)).font_weight(FontWeight::BOLD).child(format!("・{}", vm.title)))
            .child(rows);
        let card = topped(pal::ASK_TOP).w(u(480.)).shadow(vec![drop_shadow(0., 18., 48., alpha(0x0a1420, 0.32))]);
        let card = card.px(u(20.)).pt(u(14.)).pb(u(18.));
        let card = card.child(div().flex().items_center().gap(u(10.)).child(sign).child(head)).child(body);
        let size = w.viewport_size();
        let veil =
            div().w(size.width).h(size.height).occlude().flex().items_center().justify_center().bg(alpha(0x121e2c, 0.42)).child(card);
        deferred(anchored().position(point(px(0.), px(0.))).child(veil)).with_priority(4).into_any_element()
    }
}

/// 焦点の枠。
/// 段の中の 1 行と、その頭の名。
/// 浮く窓の頭（掴んで動かす所）。
pub(super) fn float_head() -> Div {
    let bar = linear_gradient(110., linear_color_stop(hex(pal::HEAD_FROM), 0.), linear_color_stop(hex(pal::HEAD_TO), 1.));
    div().flex().flex_none().items_center().rounded_t(u(11.)).text_color(hex(pal::ON_FILL)).bg(bar).cursor(CursorStyle::OpenHand)
}

/// 浮く窓の頭の、丸いボタン（on: 入っている。白い地に藍の字）。
pub(super) fn round_btn(id: impl Into<gpui::ElementId>, label: &'static str, on: bool) -> Stateful<Div> {
    let (bg, over) = if on { (hex(pal::SURFACE), hex(pal::INPUT_SOFT)) } else { (alpha(pal::ON_FILL, 0.12), alpha(pal::ON_FILL, 0.24)) };
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(u(30.))
        .rounded(u(999.))
        .border_1()
        .border_color(alpha(pal::ON_FILL, 0.5))
        .bg(bg)
        .text_size(u(18.))
        .cursor_pointer()
        .hover(move |s| s.bg(over))
        .child(label)
}

/// 浮く窓の縁と隅の、大きさを変える所（hold が押したときの手を付ける）。
pub(super) fn edges(mut hold: impl FnMut(Div, &'static str) -> Div) -> Vec<Div> {
    let mut at = |edge: &'static str, c: CursorStyle| {
        let d = hold(div().absolute().cursor(c), edge);
        let d = if edge.contains('n') { d.top_0() } else { d.bottom_0() };
        let d = match edge {
            "e" | "w" => d.top_0().w(u(5.)),
            "n" | "s" => d.left_0().right_0().h(u(5.)),
            _ => d.size(u(12.)),
        };
        if edge.contains('e') {
            d.right_0()
        } else if edge.contains('w') {
            d.left_0()
        } else {
            d
        }
    };
    use CursorStyle::{ResizeLeftRight as H, ResizeUpDown as V, ResizeUpLeftDownRight as A, ResizeUpRightDownLeft as B};
    [("n", V), ("s", V), ("e", H), ("w", H), ("nw", A), ("se", A), ("ne", B), ("sw", B)].map(|(e, c)| at(e, c)).into()
}

/// 1 つ外す印（ごみ箱の絵）。
fn bin_btn() -> Div {
    let x = div().flex().flex_none().items_center().justify_center().size(u(26.)).rounded(u(6.));
    x.child(icon(Icon::Bin, 14., hex(pal::MUTED)))
}

/// 足の、終える押す所（消すときは赤）。
fn done_btn(t: &'static str, bad: bool) -> Div {
    let (bg, over) = if bad { (pal::DANGER, DISCARD) } else { (pal::H_INPUT, 0x35587f) };
    let d = div().flex().flex_none().items_center().h(u(36.)).px(u(30.)).rounded(u(7.)).bg(hex(bg)).hover(move |s| s.bg(hex(over)));
    d.text_size(u(14.)).font_weight(FontWeight::BOLD).text_color(hex(pal::ON_FILL)).child(t)
}

fn band() -> Div {
    div().flex().flex_wrap().items_center().gap_x(u(12.)).gap_y(u(4.))
}

fn label(t: &'static str) -> Div {
    div().flex_none().w(u(90.)).text_color(hex(pal::MUTED)).font_weight(FontWeight::BOLD).child(t)
}

/// 下書きの替え方（段の中の選び・チェックが渡す）。
type Change = Box<dyn Fn(&mut State)>;

fn change(me: &mut ListView, f: &Change, cx: &mut Cx) {
    me.draft(cx, |s, _| {
        f(s);
        s.note.clear();
    });
}

/// 1 つだけ選ぶ選び（丸と言葉）。
fn choice(id: &SharedString, words: &str, sel: bool, f: Change, cx: &mut Cx) -> Stateful<Div> {
    let d = div().flex().flex_none().items_center().gap(u(5.)).h(u(24.)).child(radio(sel, false)).child(line(words.to_string()));
    d.id(id.clone()).cursor_pointer().on_click(cx.listener(move |me, _, _, cx| change(me, &f, cx)))
}

/// 式に入れられる列（見えている名前・元の名前が違えば添える）。いま直している列は先頭（元の列なら [この列]）。
/// 式が使う列の値 → 式の答え（読んだ行の先頭から）。
fn answers(from: &[String], unit: &str, all: &[(Vec<String>, String)]) -> Div {
    let cell = |t: &str| if t.is_empty() { line("（空欄）").text_color(hex(pal::MUTED)) } else { line(t.to_string()) };
    let row = || div().flex().items_center().gap(u(8.)).min_h(u(26.)).px(u(10.));
    let head = row().bg(hex(HEAD_BG)).text_size(u(12.)).font_weight(FontWeight::BOLD).text_color(hex(pal::MUTED));
    let used = !from.is_empty();
    // 使った値は折り返してでも最後まで見せる
    let head = head.children(from.iter().map(|t| line(t.clone()).flex_1().min_w_0())).when(used, |d| d.child(div().w(u(14.))));
    let full = |t: &String| if t.is_empty() { cell(t) } else { div().child(t.clone()) };
    let out = div().rounded(u(7.)).border_1().border_color(hex(pal::LINE_SOFT)).overflow_hidden();
    let out = out.child(
        head.child(
            line(if unit.is_empty() {
                format!("答え（先頭 {} 件）", all.len())
            } else {
                format!("答え（{unit}・先頭 {} 件）", all.len())
            })
            .flex_1()
            .min_w_0(),
        ),
    );
    out.children(all.iter().map(|(gave, now)| {
        let to = cell(now).flex_1().min_w_0().font_weight(FontWeight::BOLD);
        let to = if now.is_empty() { to } else { to.text_color(hex(pal::H_INPUT)) };
        let arrow = div().w(u(14.)).text_color(hex(pal::MUTED)).child("→");
        let row = row().border_t_1().border_color(hex(pal::LINE_SOFT));
        row.children(gave.iter().map(|t| full(t).flex_1().min_w_0())).when(used, |d| d.child(arrow)).child(to)
    }))
}

/// 元の値 → 一覧に出る値。替わる値は濃く、替わらない値はそう言う。
fn tries(all: &[(String, String)]) -> Div {
    let cell = |t: &str| line(t.to_string()).flex_1().min_w_0();
    let row = || div().flex().items_center().gap(u(8.)).min_h(u(26.)).px(u(10.));
    let head = row().bg(hex(HEAD_BG)).text_size(u(12.)).font_weight(FontWeight::BOLD).text_color(hex(pal::MUTED));
    let out = div().rounded(u(7.)).border_1().border_color(hex(pal::LINE_SOFT)).overflow_hidden();
    let out = out.child(head.child(cell("元の値")).child(div().w(u(14.))).child(cell("一覧に出る値")));
    if all.is_empty() {
        return out.child(row().text_color(hex(pal::MUTED)).child("この列には、まだ値がありません"));
    }
    out.children(all.iter().map(|(from, to)| {
        let same = from == to;
        let to = if same {
            cell("変わりません").text_color(hex(pal::MUTED))
        } else {
            cell(to).font_weight(FontWeight::BOLD).text_color(hex(pal::H_INPUT))
        };
        row()
            .border_t_1()
            .border_color(hex(pal::LINE_SOFT))
            .child(cell(from))
            .child(div().w(u(14.)).text_color(hex(pal::MUTED)).child("→"))
            .child(to)
    }))
}

fn focus_ring() -> gpui::BoxShadow {
    gpui::BoxShadow { spread_radius: px(3.), ..drop_shadow(0., 0., 0., alpha(pal::H_INPUT, 0.55)) }
}

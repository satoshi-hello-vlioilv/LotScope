//! マスタ管理（窓の全体に重ねる面。段 G7-1）: 見出しの帯（置き場の様子）・左のナビ・行で直すマスタ（一覧と右の詳細）・
//! 保存していない変更と削除の確かめ・読めない行の面。何を見せるかは `model::master` が決める。

use super::leave::{Card, Draft};
use crate::api::api;
use crate::model::master::{self as m, Def, Place, Put, Tab, Vals};
use crate::probe::{self, Row};
use crate::theme::{fs, pal, u};
use crate::widgets::{alpha, drop_shadow, hex, line, white};
use gpui::prelude::*;
use gpui::{
    div, linear_color_stop, linear_gradient, AnyElement, Context, Div, Entity, EventEmitter, FocusHandle, Focusable, FontWeight,
    KeyDownEvent, ScrollHandle, Stateful, Subscription, Task, Window,
};
use gpui_component::input::{InputEvent, InputState, TextareaState};
use gpui_component::tooltip::Tooltip;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::time::{Duration, Instant};

mod ask;
mod bed;
mod fleet;
mod pair;
mod place;
mod release;
mod rows;
mod sources;
mod srcform;
mod srcjoin;
mod srcwork;
mod tabs;

pub use sources::Open as SourceAt;

type Cx<'a> = Context<'a, Master>;

/// 置き場の様子を尋ねる間（ほかの PC の変更は数秒で届く）。
const POLL: Duration = Duration::from_secs(5);
/// 窓の角の丸み（中の地が角からはみ出さないよう、四隅の物もこの丸みにする）。
const CORNER: f32 = 12.;
/// 保存中の PC を待つ長さ（錠は 20 秒で切れる）。
const LOCK_LIMIT: Duration = Duration::from_secs(30);

/// 親（画面の枠）への知らせ。
pub enum Ev {
    /// マスタが変わった（保存・削除・ほかの PC の変更）: 計算し直す
    Changed,
    /// 閉じた: 権限と設備を読み直す
    Closed,
}

impl EventEmitter<Ev> for Master {}

/// 打つ欄（1 行・何行か）。選ぶ欄は持たない。
enum Ins {
    Line(Entity<InputState>),
    Area(Entity<TextareaState>),
    Pick,
}

/// 右の詳細に出している行。
struct Edit {
    /// 追加なら None
    id: Option<i64>,
    /// 開いたときの行の版
    rev: Option<Value>,
    /// 出したときの値（直したかどうかの物差し）
    orig: Vals,
    vals: Vals,
    /// 打つ欄（窓が要るので、描くときに作る）
    ins: Vec<Ins>,
    subs: Vec<Subscription>,
    /// 最初の欄へ焦点を移す
    jump: bool,
}

/// 詳細の上の知らせ。
enum Notice {
    Wait(String),
    /// 同じ行がほかの PC で変わった／消えた（言葉・いまの行）
    Conflict(String, Option<Value>),
}

/// 確かめてから進む先。
#[derive(Clone, Copy, PartialEq)]
enum Go {
    Close,
    Tab(Tab),
    Row(i64),
    New,
    /// データ元の行（src.next）を直す欄にする・閉じる
    Open,
    /// 勤務体系・設備グループの次の物（pair.next）を出す
    Pair,
    /// アクセス権限の見方を替える（true: 見出しのタブ）
    Modes(bool),
}

/// 確かめてから進むこと（データ元）。
#[derive(Clone)]
enum Sure {
    /// グループを消す
    Group(String),
    /// そのほかの接続を既定に戻す
    Other,
    /// 開いているデータ元を消す・既定に戻す
    Source,
    Reset,
    /// 実績の設備の登録を消す
    Work(i64),
    /// 出している勤務体系・設備グループを消す
    Pair,
    /// 使わなくなった PC の記録を消す・古い履歴を整理する
    Forget(String),
    Prune,
}

/// 上に重ねる確かめの窓。
enum Ask {
    /// 保存していない変更（移る先・確かめの窓）
    Leave { go: Go, card: Card },
    /// 行を消す
    Delete { id: i64, rev: Option<Value>, words: String, at: usize, busy: bool },
    /// 題・言葉・進むボタンの字
    Sure { title: &'static str, words: String, yes: &'static str, then: Sure, at: usize },
    /// 読めない行を消す
    Skip { s: m::Skip, at: usize, busy: bool },
}

pub struct Master {
    pub on: bool,
    /// 上に空ける高さ（更新の指示の帯）
    pub under: f32,
    tab: Tab,
    me: Value,
    place: Value,
    rows: HashMap<Tab, Vec<Value>>,
    /// 読んだときのマスタの版
    revs: HashMap<Tab, Value>,
    /// アクセス権限の付き物（選べる区分・自分の行）
    access: Value,
    query: Entity<InputState>,
    /// 探す字（一覧はこれで絞る。欄の字は、描くときにこれへそろえる）
    find: String,
    /// アクセス権限で「見出しのタブ」を見ている
    tabs: bool,
    /// いま出している行（マスタを読み直しても同じ行を出す）と、追加の前に出していた行
    sel: Option<i64>,
    prev: Option<i64>,
    edit: Option<Edit>,
    /// 開いている選びの欄と、いまの押下で閉じた欄（同じ欄を押して閉じたときに、開き直さない）
    pick: Option<usize>,
    shut: Option<usize>,
    notice: Option<Notice>,
    error: Option<String>,
    saving: bool,
    ask: Option<Ask>,
    skips: bool,
    news: Vec<String>,
    /// 列の幅（ふつう・詰めた形・余りを受ける列に要る幅。読み直すまで覚える）
    wide: HashMap<Tab, (Vec<f32>, Vec<f32>, f32)>,
    pub(crate) focus: FocusHandle,
    due: bool,
    roll: ScrollHandle,
    form_roll: ScrollHandle,
    poll: Option<Task<()>>,
    src: sources::Src,
    pair: pair::Pair,
    ta: tabs::Tabs,
    fleet: fleet::Fleet,
    spot: place::Spot,
    rel: release::Rel,
}

impl Master {
    pub fn new(window: &mut Window, cx: &mut Cx) -> Self {
        let query = cx.new(|cx| InputState::new(window, cx));
        cx.subscribe(&query, |me: &mut Self, st, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change) {
                me.find = st.read(cx).value().to_string();
                me.roll.set_offset(gpui::point(gpui::px(0.), gpui::px(0.)));
                me.settle(cx);
            }
        })
        .detach();
        Self {
            on: false,
            under: 0.,
            tab: Tab::Equipment,
            me: Value::Null,
            place: Value::Null,
            rows: HashMap::new(),
            revs: HashMap::new(),
            access: Value::Null,
            query,
            sel: None,
            prev: None,
            edit: None,
            pick: None,
            shut: None,
            notice: None,
            error: None,
            saving: false,
            ask: None,
            skips: false,
            news: Vec::new(),
            wide: HashMap::new(),
            focus: cx.focus_handle(),
            due: false,
            find: String::new(),
            tabs: false,
            roll: ScrollHandle::new(),
            form_roll: ScrollHandle::new(),
            poll: None,
            src: sources::Src::default(),
            pair: pair::Pair::default(),
            ta: tabs::Tabs::default(),
            fleet: fleet::Fleet::default(),
            spot: place::Spot::default(),
            rel: release::Rel::default(),
        }
    }

    // ---- 開く・閉じる ----

    /// 開く。me: 画面が読んである権限（読み直すまでの間に使う）。
    pub fn open(&mut self, tab: Option<Tab>, me: Value, cx: &mut Cx) {
        (self.on, self.due, self.edit, self.me) = (true, true, None, me);
        self.tab = tab.unwrap_or(self.tab);
        if !self.tab.seen(&self.me) {
            self.tab = Tab::Equipment;
        }
        if self.by_tabs() {
            self.ta_load(cx);
        }
        if self.tab == Tab::Presence {
            self.fl_load(cx);
        }
        if self.tab == Tab::Place {
            self.sp_load(cx);
        }
        if self.tab == Tab::Release {
            self.rl_load(false, cx);
        }
        let task = api(cx).get(cx, "/api/access/me", String::new());
        cx.spawn(async move |this, cx| {
            let Ok(got) = task.await else { return };
            let _ = this.update(cx, |me, cx| {
                me.me = got;
                cx.notify();
            });
        })
        .detach();
        // 置き場の版を先に読む（どの版を読んだかを、一覧と一緒に覚える）
        let first = self.status(cx);
        self.poll = Some(cx.spawn(async move |this, cx| {
            first.await;
            let _ = this.update(cx, |me, cx| {
                for t in Tab::ALL.into_iter().filter(|t| t.def().is_some()) {
                    if !me.rows.contains_key(&t) {
                        me.load(t, cx);
                    }
                }
                me.settle(cx);
            });
            loop {
                cx.background_executor().timer(POLL).await;
                let Ok(t) = this.update(cx, |me, cx| me.status(cx)) else { return };
                t.await;
            }
        }));
        cx.notify();
    }

    fn close(&mut self, cx: &mut Cx) {
        self.src.close();
        self.pair.close();
        self.ta.close();
        self.fleet.close();
        self.spot.close();
        self.rel.close();
        (self.on, self.poll, self.edit, self.ask, self.pick, self.skips) = (false, None, None, None, None, false);
        self.news.clear();
        cx.emit(Ev::Closed);
        cx.notify();
    }

    /// ほかの画面の「データ元を開く」から: データ元の頁を開き、その元（か足す欄）を見せる。
    pub fn open_source(&mut self, at: Option<sources::Open>, me: Value, cx: &mut Cx) {
        self.open(Some(Tab::Sources), me, cx);
        self.src.aim = at;
        self.load(Tab::Sources, cx);
    }

    /// 置き場の様子を読み、ほかの PC が変えたマスタを読み直す。
    fn status(&mut self, cx: &mut Cx) -> Task<()> {
        let task = api(cx).get(cx, "/api/masters/status", String::new());
        cx.spawn(async move |this, cx| {
            let Ok(got) = task.await else { return };
            let _ = this.update(cx, |me, cx| me.placed(got, cx));
        })
    }

    fn placed(&mut self, got: Value, cx: &mut Cx) {
        self.place = got;
        let mut news = Vec::new();
        for t in Tab::ALL.into_iter().filter(|t| t.def().is_some() || t.own()) {
            let now = &self.place["masters"][t.file()];
            let same = self.revs.get(&t).is_none_or(|r| *r == now["revision"]);
            if same || !self.have(t) {
                continue;
            }
            let (who, at) = (m::who(&now["updated_by"]), m::hhmm(&now["updated_at"]));
            if t == self.tab && self.dirty() && !self.by_tabs() {
                // 直している途中は読み直さない（下書きを消さない。保存するときに版を確かめる）
                if !matches!(self.notice, Some(Notice::Conflict(..))) {
                    let words = format!(
                        "この間に {who} が{}を更新しました（{at}）。保存するときに、開いている行が変わっていないかを確かめます。",
                        t.name()
                    );
                    self.notice = Some(Notice::Wait(words));
                }
                continue;
            }
            news.push(format!("{}: {who} の変更を読み込みました（{at}）", t.name()));
            if t == self.tab {
                self.edit = None;
            }
            self.load(t, cx);
            cx.emit(Ev::Changed);
        }
        if !news.is_empty() {
            self.news = news;
        }
        self.ta_placed(cx);
        cx.notify();
    }

    /// 行で直すマスタを読む（答えが届くまで、前の一覧を出したまま）。
    fn load(&mut self, t: Tab, cx: &mut Cx) {
        self.revs.insert(t, self.place["masters"][t.file()]["revision"].clone());
        if t == Tab::Sources {
            return self.src_load(cx);
        }
        if t.pair() {
            return self.pair_load(t, cx);
        }
        let Some(def) = t.def() else { return };
        let task = api(cx).get(cx, def.api, String::new());
        cx.spawn(async move |this, cx| {
            let got = task.await;
            let _ = this.update(cx, |me, cx| {
                match got {
                    Ok(d) => {
                        let list = d["items"].as_array().or(d.as_array()).cloned().unwrap_or_default();
                        if t == Tab::Access {
                            me.access = d;
                        }
                        me.rows.insert(t, list);
                        me.wide.clear();
                    }
                    Err(e) => crate::save::read(cx, false, &format!("{}を読めませんでした", t.name()), e, None),
                }
                me.settle(cx);
            });
        })
        .detach();
    }

    /// 読み終えたマスタか。
    fn have(&self, t: Tab) -> bool {
        self.rows.contains_key(&t) || self.pair.has(t) || (t == Tab::Sources && self.src.data.is_some())
    }

    /// 読み直す（保存・削除の後。自分の変更なので「読み込みました」とは言わない）。
    fn reload(&mut self, cx: &mut Cx) {
        let t = self.tab;
        self.revs.remove(&t);
        let first = self.status(cx);
        cx.spawn(async move |this, cx| {
            first.await;
            let _ = this.update(cx, |me, cx| me.load(t, cx));
        })
        .detach();
    }

    // ---- 行 ----

    fn list(&self) -> &[Value] {
        self.rows.get(&self.tab).map_or(&[], Vec::as_slice)
    }

    fn row(&self, id: i64) -> Option<&Value> {
        self.list().iter().find(|r| r["id"] == id)
    }

    /// 検索の字に当たる行（元の並びの番号）。
    fn hits(&self) -> Vec<usize> {
        self.tab.def().map(|d| m::found(d, self.list(), &self.find)).unwrap_or_default()
    }

    /// 右の詳細を決める: 出している行が残っていればそのまま。無ければ、選んでいた行か先頭。
    fn settle(&mut self, cx: &mut Cx) {
        let keep = self.edit.as_ref().is_some_and(|e| e.id.is_none_or(|id| self.row(id).is_some()));
        if !keep {
            let hits = self.hits();
            let id = |i: &usize| self.list()[*i]["id"].as_i64();
            let to = hits.iter().filter_map(id).find(|x| Some(*x) == self.sel).or_else(|| hits.first().and_then(id));
            self.edit = None;
            if let Some(x) = to {
                self.show(Some(x), false);
            }
        }
        cx.notify();
    }

    /// 詳細に行を出す（None は追加の空の欄）。jump: 最初の欄へ焦点を移すか。
    fn show(&mut self, id: Option<i64>, jump: bool) {
        let Some(def) = self.tab.def() else { return };
        let row = id.and_then(|x| self.row(x)).cloned();
        let vals = m::start(def, row.as_ref(), &self.access);
        let rev = row.as_ref().map(|r| r["rev"].clone());
        (self.sel, self.notice, self.error, self.pick) = (id, None, None, None);
        self.edit = Some(Edit { id, rev, orig: vals.clone(), vals, ins: Vec::new(), subs: Vec::new(), jump });
        self.form_roll.set_offset(gpui::point(gpui::px(0.), gpui::px(0.)));
    }

    fn dirty(&self) -> bool {
        self.edit.as_ref().is_some_and(|e| e.vals != e.orig)
            || (self.tab == Tab::Sources && self.src.dirty())
            || self.pair.dirty()
            || self.ta.dirty()
    }

    /// 保存していない下書き（画面の枠が、閉じる・開き直す前に聞く）。
    pub fn drafts(&self) -> Vec<Draft> {
        let it = Draft { name: self.dirty_name(), can: !self.down() && self.can_write(), busy: self.saving };
        self.dirty().then_some(it).into_iter().collect()
    }

    /// 下書きを保存する（答えは drafts の busy が消えてから）。
    pub fn keep_drafts(&mut self, cx: &mut Cx) {
        if self.dirty() {
            self.save(None, cx);
        }
    }

    /// 下書きを捨てる。
    pub fn drop_drafts(&mut self, cx: &mut Cx) {
        self.drop_draft();
        cx.notify();
    }

    fn drop_draft(&mut self) {
        self.edit = None;
        self.src.close();
        self.pair.close();
        self.ta.reset();
    }

    /// 出している確かめの窓を下げる（画面の枠が、代わりに全部をまとめて聞く）。
    pub fn hush(&mut self, cx: &mut Cx) {
        self.ask = None;
        cx.notify();
    }

    fn can_write(&self) -> bool {
        self.tab.can_write(&self.me)
    }

    fn down(&self) -> bool {
        Place::of(&self.place) == Place::Down
    }

    // ---- 移る ----

    fn what(&self, go: Go) -> String {
        match go {
            Go::Close => "マスタ管理を閉じる".into(),
            Go::Tab(t) => format!("{}のタブへ移る", t.name()),
            Go::Row(_) => "ほかの行へ移る".into(),
            Go::New => "新しい行を足す".into(),
            Go::Open => self.src_what(),
            Go::Pair => self.pair_what(),
            Go::Modes(true) => "見出しのタブの決まりへ移る".into(),
            Go::Modes(false) => "人ごとの表へ移る".into(),
        }
    }

    /// 直している途中なら、どうするかを聞いてから進む。
    fn leave(&mut self, go: Go, cx: &mut Cx) {
        (self.pick, self.skips) = (None, false);
        if self.saving {
            return;
        }
        if self.dirty() {
            let card = Card::new(self.what(go), vec![self.dirty_name()], !self.down() && self.can_write());
            self.ask = Some(Ask::Leave { go, card });
            self.due = true;
            cx.notify();
        } else {
            self.go(go, cx);
        }
    }

    fn go(&mut self, go: Go, cx: &mut Cx) {
        self.ask = None;
        match go {
            Go::Close => return self.close(cx),
            Go::Tab(t) => {
                self.src.close();
                self.pair.close();
                self.ta.close();
                self.fleet.close();
                self.spot.close();
                self.rel.close();
                (self.src.said, self.tab, self.edit, self.sel, self.notice, self.error) = (None, t, None, None, None, None);
                self.news.clear();
                self.roll.set_offset(gpui::point(gpui::px(0.), gpui::px(0.)));
                // 探す字は、移ったマスタへ持ち越さない
                self.find.clear();
                self.due = true;
                if t.own() || (t.def().is_some() && !self.have(t)) {
                    self.load(t, cx);
                }
                if self.by_tabs() {
                    self.ta_load(cx);
                }
                if t == Tab::Presence {
                    self.fl_load(cx);
                }
                if t == Tab::Place {
                    self.sp_load(cx);
                }
                if t == Tab::Release {
                    self.rl_load(false, cx);
                }
                self.settle(cx);
            }
            Go::Modes(on) => {
                (self.tabs, self.edit, self.notice, self.error) = (on, None, None, None);
                self.ta.close();
                self.find.clear();
                self.due = true;
                if on {
                    self.ta_load(cx);
                }
                self.settle(cx);
            }
            Go::Open => self.src_opened(cx),
            Go::Pair => self.pair_opened(),
            Go::Row(id) => self.show(Some(id), false),
            Go::New => {
                self.prev = self.sel;
                self.show(None, true);
            }
        }
        cx.notify();
    }

    fn tap_row(&mut self, id: i64, cx: &mut Cx) {
        if self.edit.as_ref().is_none_or(|e| e.id != Some(id)) {
            self.leave(Go::Row(id), cx);
        }
    }

    /// 上下の行へ（見えるように送る）。
    fn step(&mut self, by: i64, cx: &mut Cx) {
        let hits = self.hits();
        let id = |i: usize| self.list()[i]["id"].as_i64();
        let now = hits.iter().position(|i| id(*i) == self.sel).map_or(-1, |x| x as i64);
        let to = (now + by).clamp(0, hits.len() as i64 - 1);
        if to != now && !hits.is_empty() {
            let Some(x) = id(hits[to as usize]) else { return };
            self.reveal(to as usize);
            self.tap_row(x, cx);
        }
    }

    // ---- 直す ----

    fn set(&mut self, i: usize, v: String, cx: &mut Cx) {
        if let Some(e) = &mut self.edit {
            if e.vals[i] != v {
                e.vals[i] = v;
                cx.notify();
            }
        }
    }

    /// 元に戻す（追加の途中なら、やめて前の行へ）。
    fn undo(&mut self, cx: &mut Cx) {
        let Some(e) = self.edit.take() else { return };
        if e.id.is_none() {
            self.sel = self.prev;
        }
        (self.notice, self.error) = (None, None);
        self.settle(cx);
    }

    /// 待ってから送り直す: 保存中の PC がいる間（409 locked）は、終わるまで待つ。
    fn push(
        &mut self,
        (method, path, query, body): (&'static str, String, String, Value),
        what: &'static str,
        then: impl FnOnce(&mut Self, Value, &mut Cx) + 'static,
        cx: &mut Cx,
    ) {
        self.saving = true;
        cx.spawn(async move |this, cx| {
            let t0 = Instant::now();
            loop {
                let task = cx.update(|cx| api(cx).send_keep(cx, method, &path, query.clone(), body.clone()));
                let got = task.await.unwrap_or_else(|e| json!({"kind": "network", "error": format!("アプリに届きません: {e}")}));
                if got["kind"] == "locked" && t0.elapsed() < LOCK_LIMIT {
                    let words = m::lock_wait(&got, what);
                    let on = this.update(cx, |me, cx| {
                        if me.tab == Tab::Sources {
                            me.src_wait(words);
                        } else if me.by_tabs() {
                            me.ta.say(sources::Mood::Wait, words);
                        } else if me.tab.pair() {
                            me.pair.say(sources::Mood::Wait, words);
                        } else if matches!(me.tab, Tab::Place | Tab::Release) {
                            me.sp_say(sources::Mood::Wait, words);
                        } else {
                            me.notice = Some(Notice::Wait(words));
                        }
                        cx.notify();
                    });
                    if on.is_err() {
                        return;
                    }
                    let left = got["remaining"].as_f64().unwrap_or(1.).clamp(0.5, 2.);
                    cx.background_executor().timer(Duration::from_secs_f64(left)).await;
                    continue;
                }
                let _ = this.update(cx, |me, cx| {
                    me.saving = false;
                    then(me, got, cx);
                    cx.notify();
                });
                return;
            }
        })
        .detach();
        cx.notify();
    }

    /// 保存する。go: 保存できたら進む先。
    fn save(&mut self, go: Option<Go>, cx: &mut Cx) {
        if self.tab == Tab::Sources {
            return if self.src.card.is_some() { self.card_save(go, cx) } else { self.other_save(None, go, cx) };
        }
        if self.tab.pair() {
            return self.pair_save(go, cx);
        }
        if self.by_tabs() {
            return self.ta_save(go, cx);
        }
        let (Some(def), Some(e)) = (self.tab.def(), &self.edit) else { return };
        if self.saving || self.down() || !self.can_write() {
            return;
        }
        self.error = m::missing(def, &e.vals);
        if self.error.is_some() {
            return self.unsaved(cx);
        }
        let (id, vals) = (e.id, e.vals.clone());
        let to = match id {
            Some(x) => ("PUT", format!("{}/{x}", def.api), String::new(), m::body(def, &vals, e.rev.as_ref())),
            None => ("POST", def.api.to_string(), String::new(), m::body(def, &vals, None)),
        };
        self.push(to, "保存", move |me, got, cx| me.saved(got, go, cx), cx);
    }

    fn saved(&mut self, got: Value, go: Option<Go>, cx: &mut Cx) {
        let words = got["error"].as_str().map(str::to_string);
        self.notice = None;
        if let Some(w) = words {
            if got["kind"] == "conflict" {
                self.notice = Some(Notice::Conflict(w, got["current"].is_object().then(|| got["current"].clone())));
            } else {
                self.error = Some(w);
            }
            return self.unsaved(cx);
        }
        if let (Some(e), Some(x)) = (&self.edit, got["id"].as_i64()) {
            self.sel = e.id.or(Some(x));
        }
        self.edit = None;
        self.reload(cx);
        cx.emit(Ev::Changed);
        if let Some(go) = go {
            self.go(go, cx);
        }
    }

    /// 保存して進むつもりが保存できなかった: 詳細の知らせへ戻す。
    fn unsaved(&mut self, cx: &mut Cx) {
        let name = self.dirty_name();
        if let Some(Ask::Leave { card, .. }) = &mut self.ask {
            card.failed(&name);
        }
        cx.notify();
    }

    /// 競合の次の手。
    fn solve(&mut self, mine: bool, cx: &mut Cx) {
        let (Some(def), Some(Notice::Conflict(_, cur))) = (self.tab.def(), self.notice.take()) else { return };
        let Some(e) = &mut self.edit else { return };
        match (cur, mine) {
            (Some(row), true) => {
                e.rev = Some(row["rev"].clone());
                return self.save(None, cx);
            }
            (Some(row), false) => {
                e.vals = m::start(def, Some(&row), &self.access);
                (e.rev, e.orig) = (Some(row["rev"].clone()), e.vals.clone());
                e.ins.clear();
            }
            // 相手が消した行: 入力した物を、新しい行として足し直す
            (None, true) => {
                (e.id, e.rev) = (None, None);
                e.orig = m::start(def, None, &self.access);
            }
            (None, false) => {
                (self.edit, self.sel) = (None, None);
                self.reload(cx);
            }
        }
        cx.notify();
    }

    /// 保存していない所の名前。
    fn dirty_name(&self) -> String {
        if self.tab == Tab::Sources {
            self.src.dirty_name()
        } else if self.tab.pair() {
            self.pair.dirty_name(self.tab)
        } else if self.by_tabs() {
            "見出しのタブの決まり".into()
        } else {
            format!("{}の右の詳細", self.tab.name())
        }
    }

    fn sure(&mut self, title: &'static str, words: String, yes: &'static str, then: Sure, cx: &mut Cx) {
        (self.ask, self.due) = (Some(Ask::Sure { title, words, yes, then, at: 0 }), true);
        cx.notify();
    }

    fn ask_delete(&mut self, cx: &mut Cx) {
        let (Some(def), Some(id)) = (self.tab.def(), self.edit.as_ref().and_then(|e| e.id)) else { return };
        if self.down() || !self.can_write() || self.saving {
            return;
        }
        let Some(row) = self.row(id) else { return };
        let words = format!("{}「{}」を削除します。この操作は取り消せません。よろしいですか？", self.tab.name(), m::row_name(def, row));
        self.ask = Some(Ask::Delete { id, rev: Some(row["rev"].clone()).filter(|r| !r.is_null()), words, at: 0, busy: false });
        self.due = true;
        cx.notify();
    }

    fn skip_done(&mut self, got: &Value, s: &m::Skip, cx: &mut Cx) {
        self.ask = None;
        if let Some(e) = got["error"].as_str() {
            return crate::save::read(cx, false, "消せませんでした", e.into(), None);
        }
        let left = m::skips(&self.place, self.tab).len().saturating_sub(1);
        let rest = if left > 0 { format!("読めない行は残り {left}") } else { "読めない行はもうありません".into() };
        crate::save::read(cx, true, &format!("{}の {} 行目を消しました", self.tab.name(), s.row), rest, None);
        self.skips = left > 0;
        self.reload(cx);
    }

    // ---- キー ----

    fn key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Cx) {
        let k = &e.keystroke;
        let free = self.focus.is_focused(window);
        if self.ask.is_some() {
            self.ask_key(k.key.as_str(), k.modifiers.shift, cx);
        } else if (self.tab == Tab::Sources && self.src_key(e, free, window, cx))
            || self.pair_key(k.key.as_str())
            || self.fl_key(k.key.as_str())
            || (self.by_tabs() && self.ta_key(k.key.as_str(), free, window, cx))
        {
        } else {
            match k.key.as_str() {
                "escape" if self.pick.take().is_some() => {}
                "escape" if std::mem::take(&mut self.skips) => {}
                "escape" => self.leave(Go::Close, cx),
                "enter" if k.modifiers.control => self.save(None, cx),
                "down" if free => self.step(1, cx),
                "up" if free => self.step(-1, cx),
                "delete" if free => self.ask_delete(cx),
                "enter" if free => {
                    if let Some(x) = &mut self.edit {
                        x.jump = true;
                    }
                }
                // 打つ欄の字（止めると、字が欄に入らない）
                _ if !free => return,
                _ => {}
            }
        }
        cx.notify();
        // 面の下の画面へは、どのキーも渡さない
        cx.stop_propagation();
    }

    // ---- 描く ----

    /// アクセス権限の「見出しのタブ」を見ているか。
    fn by_tabs(&self) -> bool {
        self.tab == Tab::Access && self.tabs
    }

    /// アクセス権限の見方を替える（保存していない変更があれば、どうするかを聞いてから）。
    fn set_tabs(&mut self, on: bool, cx: &mut Cx) {
        if self.tabs != on {
            self.leave(Go::Modes(on), cx);
        }
    }

    /// 打つ欄を作り、焦点をそろえる（窓が要る支度）。
    fn dress(&mut self, window: &mut Window, cx: &mut Cx) {
        if std::mem::take(&mut self.due) {
            self.focus.focus(window, cx);
            let hint = if self.tab == Tab::Sources {
                "名前・ファイルで探す（* ? も）"
            } else if self.by_tabs() {
                "タブの名前で探す（* ? も）"
            } else {
                self.tab.def().map_or("", |d| d.find)
            };
            let find = self.find.clone();
            self.query.update(cx, |st, cx| {
                st.set_placeholder(hint, window, cx);
                if st.value() != find {
                    st.set_value(find, window, cx);
                }
            });
        }
        let Some(def) = self.tab.def() else { return };
        let Some(e) = &mut self.edit else { return };
        if e.ins.is_empty() {
            e.subs.clear();
            for (i, f) in def.fields.iter().enumerate() {
                let v = e.vals[i].clone();
                let one = match f.put {
                    Put::Text => {
                        let st = cx.new(|cx| InputState::new(window, cx).placeholder(f.eg).default_value(v));
                        e.subs.push(cx.subscribe(&st, move |me: &mut Self, st, ev: &InputEvent, cx| match ev {
                            InputEvent::Change => me.set(i, st.read(cx).value().to_string(), cx),
                            InputEvent::PressEnter { secondary: true, .. } => me.save(None, cx),
                            _ => {}
                        }));
                        Ins::Line(st)
                    }
                    Put::Area => {
                        let st = cx.new(|cx| TextareaState::new(window, cx).placeholder(f.eg).default_value(v));
                        e.subs.push(cx.subscribe(&st, move |me: &mut Self, st, ev: &InputEvent, cx| match ev {
                            InputEvent::Change => me.set(i, st.read(cx).value().to_string(), cx),
                            InputEvent::PressEnter { secondary: true, .. } => me.save(None, cx),
                            _ => {}
                        }));
                        Ins::Area(st)
                    }
                    _ => Ins::Pick,
                };
                e.ins.push(one);
            }
        }
        if std::mem::take(&mut e.jump) {
            if let Some(Ins::Line(st)) = e.ins.iter().find(|x| matches!(x, Ins::Line(_))) {
                st.read(cx).focus_handle(cx).focus(window, cx);
            }
        }
    }

    /// 窓の全体に重ねる面（開いていなければ None）。
    pub fn over(&mut self, window: &mut Window, cx: &mut Cx) -> Option<AnyElement> {
        if !self.on {
            if self.focus.contains_focused(window, cx) {
                window.blur(cx);
            }
            return None;
        }
        if !self.focus.contains_focused(window, cx) {
            self.focus.focus(window, cx);
        }
        self.dress(window, cx);
        let size = window.viewport_size();
        let z = crate::theme::zoom();
        let (w, h) = (size.width.as_f32() / z, size.height.as_f32() / z);
        // 更新の指示の帯（いちばん上）の下に置く
        let (w, h) = ((w * 0.96).min(1480.), (h * 0.92).min(h - self.under - 16.).min(920.));
        // 狭い窓では、左のマスタの並びを少し細くして一覧に場所を回す
        let side = if w < 1300. { 198. } else { 204. };
        let right = match self.tab.def() {
            Some(def) => self.rows_page(def, w - side, window, cx),
            None if self.tab == Tab::Sources => self.src_page(w - side, window, cx),
            None if self.tab.pair() => self.pair_page(w - side, window, cx),
            None if self.tab == Tab::Presence => self.fl_page(w - side, window, cx),
            None if self.tab == Tab::Place => self.sp_page(window, cx),
            None if self.tab == Tab::Release => self.rl_page(window, cx),
            None => later(self.tab.name()),
        };
        let body = div().flex().flex_1().min_h_0().child(self.nav(side, cx)).child(right.flex_1().min_w_0());
        let card = div().relative().flex().flex_col().w(u(w)).h(u(h)).rounded(u(CORNER)).bg(hex(pal::SURFACE));
        let card = card.text_color(hex(pal::INK)).text_size(u(fs::MD)).shadow(vec![drop_shadow(0., 18., 50., alpha(0x0a1e32, 0.28))]);
        let card = card.child(self.head(cx)).child(body);
        let d = div().absolute().inset_0().occlude().flex().items_center().justify_center().bg(alpha(0x0f1e2d, 0.55)).pt(u(self.under));
        let d = d.track_focus(&self.focus).on_key_down(cx.listener(|me, e: &KeyDownEvent, w, cx| me.key(e, w, cx)));
        let d = d.capture_any_mouse_down(cx.listener(|me, _, _, _| me.shut = None));
        let size = (size.width.as_f32() / z, size.height.as_f32() / z);
        Some(d.child(card).children(self.hist_box(size, cx)).children(self.ask_box(cx)).into_any_element())
    }

    /// 見出しの帯: 題と、置き場の様子（どこに保存されるか）。
    fn head(&self, cx: &mut Cx) -> Div {
        let bar = linear_gradient(110., linear_color_stop(hex(pal::HEAD_FROM), 0.), linear_color_stop(hex(pal::HEAD_TO), 1.));
        let x = div().id("masterCloseBtn").flex().items_center().justify_center().size(u(28.)).rounded(u(14.)).border_1();
        let x = x.border_color(white(0.5)).bg(white(0.12)).text_size(u(17.)).cursor_pointer().hover(|s| s.bg(white(0.22))).child("×");
        let x = tip(x.on_click(cx.listener(|me, _, _, cx| me.leave(Go::Close, cx))), "閉じる（Esc）");
        let title = div().flex_none().text_size(u(17.)).font_weight(FontWeight::BOLD).child("マスタ管理");
        let d = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(u(12.))
            .h(u(50.))
            .pl(u(20.))
            .pr(u(14.))
            .rounded_t(u(CORNER))
            .bg(bar)
            .text_color(hex(pal::ON_FILL));
        Row::new(d).child(title, None).child(self.strip(cx).flex_1().min_w_0(), None).child(x, Some("masterCloseBtn".into())).done()
    }

    fn strip(&self, cx: &mut Cx) -> Div {
        let d = div().flex().items_center().gap(u(10.)).text_size(u(fs::SM)).overflow_hidden();
        if self.place.is_null() {
            return d.child(line("置き場を確かめています…").text_color(white(0.85)));
        }
        let (at, s) = (Place::of(&self.place), m::strip(&self.place, self.tab));
        let (bg, ink) = match at {
            Place::Local => (white(0.16), hex(pal::ON_FILL)),
            Place::Shared | Place::Checking => (hex(pal::OK_BG), hex(pal::OK)),
            Place::Down => (hex(pal::DANGER_BG), hex(pal::DANGER)),
        };
        let tag = div().id("placeTag").flex_none().px(u(9.)).py(u(2.)).rounded(u(999.)).bg(bg).text_color(ink);
        let tag = tag.font_weight(FontWeight::BOLD).child(at.tag());
        let full = self.place["dir"].as_str().unwrap_or("").to_string();
        let tag = if at == Place::Down {
            tip(tag, format!("{full} に届きません。前に取り込んだ写しを表示中で、届くまで保存できません"))
        } else {
            tag
        };
        let mut r = Row::new(d).child(tag, None);
        if !s.dir.is_empty() {
            let dir = tip(div().id("placeDir").min_w_0().child(line(s.dir)), full);
            r = r.child(dir, None);
        }
        if !s.note.is_empty() {
            r = r.child(line(s.note).text_color(white(0.85)), None);
        }
        let warn = |id: &'static str, t: String| {
            let d = div().id(id).flex_none().px(u(8.)).py(u(1.)).rounded(u(999.)).bg(hex(pal::AMBER_SOFT)).text_color(hex(pal::AMBER_INK));
            d.font_weight(FontWeight::BOLD).child(t)
        };
        if s.caution {
            let why = self.place["caution"].as_str().unwrap_or("").to_string();
            r = r.child(tip(warn("placeCaution", "⚠ 同期フォルダ".into()), why), None);
        }
        let btn = |id: &'static str, t: &'static str| {
            let d = div().id(id).flex_none().px(u(10.)).py(u(3.)).rounded(u(7.)).border_1().border_color(white(0.45)).cursor_pointer();
            d.font_weight(FontWeight::BOLD).hover(|s| s.bg(white(0.2))).child(t)
        };
        if at == Place::Down {
            let b = btn("masterPlaceRetry", "もう一度つなぐ").on_click(cx.listener(|me, _, _, cx| me.status(cx).detach()));
            r = r.child(b, Some("masterPlaceRetry".into()));
        }
        let now = &self.place["masters"][self.tab.file()];
        let n = m::skips(&self.place, self.tab).len();
        if let Some(e) = now["error"].as_str().filter(|e| !e.is_empty()) {
            r = r.child(tip(warn("placeError", format!("⚠ {}を読めません", self.tab.name())), e.to_string()), None);
        } else if n > 0 {
            let b = warn("skipNote", format!("⚠ {}の読めない行 {n}", self.tab.name())).cursor_pointer();
            let b = b.on_click(cx.listener(|me, _, _, cx| {
                me.skips = !me.skips;
                cx.notify();
            }));
            let b = div().relative().child(b).when(self.skips && self.ask.is_none(), |d| {
                d.child(div().absolute().left_0().bottom_0().child(crate::widgets::drop_list(
                    22.,
                    div().pt(u(8.)).child(self.skip_list(cx)),
                    3,
                )))
            });
            r = r.child(b, Some("skipNote".into()));
        }
        if self.tab != Tab::Place {
            let b = btn("masterPlaceGo", "マスタの置き場 ›").on_click(cx.listener(|me, _, _, cx| me.leave(Go::Tab(Tab::Place), cx)));
            r = r.child(
                tip(b, "マスタの置き場（共有フォルダ）を見る・変える。全員の PC がそろっているかも出ます"),
                Some("masterPlaceGo".into()),
            );
        }
        if !self.news.is_empty() {
            r = r.child(line(self.news.join(" ／ ")).text_color(hex(pal::AMBER_PALE)), None);
        }
        r.done()
    }

    fn nav(&self, w: f32, cx: &mut Cx) -> Div {
        let d = div().flex().flex_col().flex_none().gap(u(2.)).w(u(w)).px(u(8.)).py(u(12.)).rounded_bl(u(CORNER)).bg(hex(pal::SURFACE_2));
        let mut r = Row::new(d.border_r_1().border_color(hex(pal::LINE)));
        let mut group = "";
        for t in Tab::ALL.into_iter().filter(|t| t.seen(&self.me)) {
            if t.group() != group {
                group = t.group();
                let g = div().px(u(10.)).pt(u(if r_first(t) { 2. } else { 12. })).pb(u(4.)).text_size(u(fs::XS));
                r = r.child(g.font_weight(FontWeight::BOLD).text_color(hex(pal::MUTED)).child(group), None);
            }
            let on = t == self.tab;
            let id = probe::id("mt", Some(t.key()));
            let b = div().id(id.clone()).flex().items_center().justify_between().gap(u(7.)).min_h(u(36.)).pl(u(12.)).pr(u(10.));
            let b = b.border_l_3().rounded_r(u(7.)).font_weight(FontWeight::BOLD).cursor_pointer();
            let b = if on {
                b.border_color(hex(pal::H_INPUT)).bg(hex(pal::INPUT_SOFT)).text_color(hex(pal::H_INPUT))
            } else {
                b.border_color(gpui::transparent_black()).text_color(hex(pal::RO_INK)).hover(|s| s.bg(hex(pal::SURFACE_4)))
            };
            // 札が長い「届かない」のときは余白を詰めて、名前と同じ段に収める
            let b = b.when(t == Tab::Place && self.down(), |b| b.pr(u(3.)).gap(u(3.)));
            let b = b.child(line(t.name())).children(self.nav_mark(t, on));
            let b = b.on_click(cx.listener(move |me, _, _, cx| {
                if me.tab != t {
                    me.leave(Go::Tab(t), cx);
                }
            }));
            r = r.child(b, Some(id));
        }
        r.done()
    }

    /// ナビの右の印（行の数・置き場の様子）の字。
    fn nav_word(&self, t: Tab) -> Option<String> {
        if t == Tab::Place {
            return (!self.place.is_null()).then(|| Place::of(&self.place).nav().to_string());
        }
        self.rows.get(&t).map(|r| r.len().to_string())
    }

    fn nav_mark(&self, t: Tab, on: bool) -> Option<Div> {
        let pad = if t == Tab::Place && self.down() { 4. } else { 6. };
        let d = div().flex_none().px(u(pad)).rounded(u(9.)).text_size(u(fs::XS)).line_height(u(18.));
        let (bg, ink) = match (t, Place::of(&self.place)) {
            (Tab::Place, Place::Down) => (pal::DANGER_BG, pal::DANGER),
            (Tab::Place, Place::Shared | Place::Checking) => (pal::OK_BG, pal::OK),
            _ if on => (pal::SURFACE, pal::H_INPUT),
            _ => (pal::PLAIN_SOFT, pal::PLAIN_INK),
        };
        self.nav_word(t).map(|w| d.bg(hex(bg)).text_color(hex(ink)).child(w))
    }

    /// 見せる値（評価関数が今の画面の字と突き合わせる）。
    pub fn shown(&self, cx: &gpui::App) -> Value {
        if !self.on {
            return Value::Null;
        }
        let s = m::strip(&self.place, self.tab);
        let nav: Vec<_> = Tab::ALL
            .into_iter()
            .filter(|t| t.seen(&self.me))
            .map(|t| json!([t.name(), self.nav_word(t).unwrap_or_default(), t == self.tab]))
            .collect();
        let skips: Vec<_> = m::skips(&self.place, self.tab).into_iter().map(|s| json!([s.row, s.why, s.summary])).collect();
        let skips = (!skips.is_empty()).then(|| json!({"count": skips.len(), "list": (self.skips && self.ask.is_none()).then_some(skips)}));
        json!({
            "place": [Place::of(&self.place).tag(), s.dir, s.note],
            "nav": nav,
            "skips": skips,
            "page": self.tab.def().map(|d| self.rows_shown(d)),
            "sources": (self.tab == Tab::Sources).then(|| self.src_shown(cx)),
            "pair": self.tab.pair().then(|| self.pair_shown()),
            "hist": self.hist_shown(),
            "tabs": self.ta_shown(),
            "fleet": (self.tab == Tab::Presence).then(|| self.fl_shown(cx)),
            "spot": (self.tab == Tab::Place).then(|| self.sp_shown(cx)),
            "release": (self.tab == Tab::Release).then(|| self.rl_shown(cx)),
            "ask": self.ask_shown(),
        })
    }
}

fn r_first(t: Tab) -> bool {
    t == Tab::ALL[0]
}

/// まだ移していない頁の案内。
fn later(name: &str) -> Div {
    let words = format!("「{name}」は、今の画面の「マスタ管理」で直せます。直した物は、この画面にも出ます。");
    div().flex().items_center().justify_center().p(u(24.)).text_color(hex(pal::MUTED)).child(words)
}

fn tip(d: Stateful<Div>, words: impl Into<String>) -> Stateful<Div> {
    let words = words.into();
    d.tooltip(move |w, cx| Tooltip::new(words.clone()).build(w, cx))
}

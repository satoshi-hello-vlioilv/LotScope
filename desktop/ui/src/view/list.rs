//! 一覧（品質・仕掛・マスタ・足した元。元ごとの口と覚えの範囲は model::source）。決まりは model::list、ここは描くことと問い合わせ。
//!
//! 表は見えている行だけを描く。送る箱（GPUI の overflow_scroll）の中に全部の行の高さの箱を置き、見えている行だけをその位置に置く。
//! 見出しと左に固定した列は、横に送った分だけ戻して同じ所に留める。まだ読んでいない行は、そのページを尋ねて、届くまで空けておく。

use super::colpanel::ColPanel;
use super::listcond::{Cond, FROW};
use super::listdrill::Drill;
use super::listhead::Head;
use super::listlook::Pop;
use crate::api::{api, Res};
use crate::memo;
use crate::model::arrange::Deco;
use crate::model::colpanel::{RowAct, Then};
use crate::model::lens;
use crate::model::list::{self, Col, Mood, Pages, Side, Sort, LENS_W};
use crate::model::listcols::{self, HeadMenu, TINTS};
use crate::model::listcond::{self as lc, Chip};
use crate::model::listlook::{self, Look, Over, Rows};
use crate::model::listmark::{self, Paint, Rule};
use crate::model::made::{self, Made};
use crate::model::menu::Menu;
use crate::model::rules;
use crate::model::source::Src;
use crate::model::tabs;
use crate::model::vfilter::PopView;
use crate::probe::{self, Row};
use crate::theme::{fs, pal, u, zoomed, GAP, HEADER_H, RADIUS};
use crate::widgets::{
    alpha, drop_list, edit_field, ghost_btn, hex, line, path_icon, primary_btn, select_box, select_list, select_opt, shadow_sm, text_w,
};
use gpui::prelude::*;
use gpui::EventEmitter;
use gpui::{div, px, Context, Div, Entity, FontWeight, MouseButton, Pixels, Point, ScrollHandle, Task, Window};
use gpui_component::input::{InputEvent, InputState};
use serde_json::Value;
use std::ops::Range;
use std::time::Duration;

/// 一度に読む行の数（1 ページ）
pub(super) const PAGE: usize = 500;
/// 式の列の見出しの地（下の段の fx の札と一緒に、元のデータの列と見分ける）。
const MADE_HEAD: u32 = 0x5b6b86;
/// 式を打ち終わったとみて、計算列の並べ替え・絞り込みを読み直すまでの間
const MADE_WAIT: Duration = Duration::from_millis(500);
/// 狭い窓で、検索の段の右の端に出す知らせの、いちばん広い幅（条件の札は、その左に納める）。
const NEWS_W: f32 = 440.;
/// 検索を打ち終えてから引くまで
const DEBOUNCE: Duration = Duration::from_millis(280);
/// 共有から手元へ写している間、引き直すまで
const RETRY: Duration = Duration::from_secs(4);
/// 元データの新しい版を確かめる間
const POLL: Duration = Duration::from_secs(20);
/// 送り棒の溝
pub(super) const BAR: f32 = 12.;
/// ロット番号の横の虫眼鏡の、ふだんの淡い色と、指を置いた所の地
const LENS_OFF: u32 = 0xc4d1df;
const LENS_ON: u32 = 0xe6edf6;
/// 虫眼鏡（検索の欄とロット番号の横）
const LENS: &str = "M13.9 8.5A5.4 5.4 0 1 1 3.1 8.5A5.4 5.4 0 1 1 13.9 8.5M12.6 12.6L17.5 17.5";
/// 列（「表示列」のボタン。20×20 の絵）
const COLS: &str = "M3 4H17V16H3ZM8 4V16M12.5 4V16";
/// 当たる行が無い・読めないときの知らせの地（今の画面の .ll-note）
const NOTE: u32 = 0xfff6e6;
/// 縞・乗せた行（今の画面の一覧と同じ色）
const ODD: u32 = 0xfafcfd;
const HOVER: u32 = 0xeef6f8;

/// 引いている送り棒（縦か・つかんだ所の、つまみの頭からの距離）
#[derive(Clone, Copy)]
struct Grip {
    vertical: bool,
    from: f32,
}

/// 揃えの寄せ。
pub(super) fn side(d: Div, s: Side) -> Div {
    match s {
        Side::Left => d,
        Side::Center => d.justify_center(),
        Side::Right => d.justify_end(),
    }
}

pub(super) type RowsOf = (usize, usize, Option<f64>, Vec<f32>);

/// 画面の根に頼むこと。
pub enum Ev {
    /// 表示の設定が入れ替わった: 一覧を開き直し、この言葉を出す（あれば、元に戻す物も）
    Reopen(String, Option<Box<super::listset::Back>>),
    /// ダッシュボードへ戻る
    Dash,
    /// 同じグループの別の元の一覧へ（画面の鍵）
    Go(String),
    /// データ元の決まりを変えた: 読み直す
    Sources,
    /// このロットを計算へ取り込む
    Lot(String),
}

impl EventEmitter<Ev> for ListView {}

/// セルの字を、押せる形に包む。
type Press = Box<dyn FnOnce(Div) -> Div>;

pub struct ListView {
    pub(super) ui_state: Value,
    /// 一覧の元と、見出しの 2 段目（データ元の答えが届くまで無い）
    pub src: Src,
    pub(super) bar: super::srcbar::Bar,
    /// スケジュールの設備と、表の上の段
    pub(super) sched: super::listsched::Sched,
    /// 実績の設備
    pub(super) equip: super::equipbar::Equipment,
    /// 見せている間だけ、新しい版を確かめに行く
    awake: bool,
    pub table: String,
    pub(super) names: Vec<String>,
    pub(super) lot: String,
    pub(super) source: Value,
    pub(super) loaded: Option<f64>,
    pub sorts: Vec<Sort>,
    pub search: String,
    /// 読めない訳と、いま写している途中か（待てば出る）
    pub(super) error: String,
    copying: bool,
    tables: Vec<String>,
    pick_table: bool,
    pub(super) pages: Pages,
    /// 元のデータの列（`names` は、これに式で作った列を足した物）と、式の列の計算
    pub(super) raw: Vec<String>,
    pub(super) made: Made,
    /// マスタの変換表
    pub(super) convs: Vec<Value>,
    remade: usize,
    /// 列の並びと幅（先頭のページの字を測って決める。読み直すまで替わらないので、描くたびに測らない）
    pub(super) cols: Vec<Col>,
    /// 問い合わせの番号（追い越された古い答えを捨てる）
    pub(super) seq: usize,
    pub(super) busy: bool,
    /// 次に読み直したとき、いちばん上へ戻さず、いまの所に留まる
    pub(super) stay: bool,
    pub(super) field: Entity<InputState>,
    timer: Option<Task<()>>,
    pub(super) scroll: ScrollHandle,
    grip: Option<Grip>,
    /// 見出しでしている事（幅・並べ替え・右クリックの面・目印の色）
    pub(super) head: Head,
    /// 開いている「表示列」の窓と、前に開いたときに右に出していた列
    pub(crate) panel: Option<ColPanel>,
    pub(super) last_col: Option<String>,
    /// 行の高さと位置と、それを決めた時の 行間・行の数・元データの時刻・列の幅（折り返すときだけ）
    pub(super) rows: Rows,
    pub(super) rows_of: Option<RowsOf>,
    /// 開いている「表の見せ方」の面
    pub(super) look_pop: Option<Pop>,
    /// 絞り込み（条件・開いている面）
    pub(super) cond: Cond,
    pub(super) preset: super::listpreset::Preset,
    pub(super) mark: super::listmark::Marks,
    pub(super) slicer: super::listslicer::Slicer,
    /// まとめる段（描く行の並び・見出しの中身）
    pub(super) group: super::listgroup::Group,
    pub(super) card: super::listcard::Cards,
    /// 作業実績の「作業でまとめる」
    pub(super) work: super::listwork::Works,
    /// 集計表・グラフ
    pub(super) pivot: super::listpivot::Pane,
    /// 明細の一時の絞り（ダッシュボードの数の元の行）
    pub(super) drill: Option<Drill>,
    /// どこまで書き出すかを聞いている所
    pub(super) asking: Option<super::listset::At>,
    /// 設定のファイルを読めなかった訳（押した面の足元に出す。面は開いたまま）
    pub(super) unread: Option<(super::listset::At, String)>,
    /// 件数の段にしばらく出す知らせと、その番号
    pub(super) told: (String, u32),
    pub(super) focus: gpui::FocusHandle,
    /// 言うことがあるとき、件数の行に出す（並べ替えのキーの上限 など）
    pub(super) say: String,
}

/// 見せる値（Web の画面の DOM の字と突き合わせる）。
#[derive(serde::Serialize)]
pub struct Vm {
    /// 元の id と、見出しの 2 段目
    pub src: String,
    /// 一覧の拡大（%）
    pub size: i64,
    pub bar: Option<crate::model::source::Bar>,
    pub count: String,
    pub table: String,
    pub fresh: (String, Mood),
    pub sorts: String,
    /// 段と合わせて 4 つを超えるので、効いていない並べ替え
    pub idle: String,
    pub cols: Vec<Col>,
    /// 見えている行の番号と、列ごとの字（読んでいない行は None）
    pub rows: Vec<(usize, Option<Vec<String>>)>,
    pub note: String,
    /// 隠している列の見出し（今の画面には札が無い）
    pub hidden: Vec<String>,
    /// 開いている見出しの面
    pub menu: Option<HeadMenu>,
    /// 開いている「表示列」の窓と、その右クリックの面
    pub panel: Option<(crate::model::colpanel::Vm, Option<Menu<RowAct>>)>,
    /// ルールで作る列の段に見せている、ルールの行（読み方・出す字・色）
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ruling: Vec<(String, String, String)>,
    /// 一覧に効いている見せ方と、開いている「表の見せ方」の面
    pub look: Look,
    pub view: Option<listlook::Vm>,
    /// 効いている条件・見出しの下の段の字・開いている「値で絞る」の面
    pub conds: Vec<Chip>,
    pub short: Vec<String>,
    pub filter: Option<PopView>,
    /// プリセットのボタンと、開いている面
    pub preset: crate::model::listpreset::Vm,
    /// 開いているスライサーと、効いている札の字
    pub slicer: Option<crate::model::listslicer::Vm>,
    /// 明細から開いているときの、どの数の元の行か
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drill: Option<String>,
    pub sliced: Vec<String>,
    /// まとめる段（まとめている間だけ）
    pub group: Option<super::listgroup::Vm>,
    /// 色付けの組・見えている行の色・開いている面
    pub marks: Vec<listmark::Seen>,
    pub paint: Vec<String>,
    pub mark: Option<super::listmark::Vm>,
    /// 開いているカード（開いた順）
    pub cards: Vec<super::listcard::Vm>,
    /// 作業でまとめる: まとめ方・見えている行の「＋n」・右の欄（作業実績だけ）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub work: Option<super::listwork::Vm>,
    /// スケジュールの上の段と、見えている行の区分の色・日付の境（スケジュールだけ）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sched: Option<super::listsched::Vm>,
    /// 集計表・グラフ（見ているときだけ）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pivot: Option<Value>,
}

impl ListView {
    pub fn new(src: Src, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let field = cx.new(|cx| InputState::new(window, cx).placeholder("一覧を検索"));
        cx.subscribe_in(&field, window, |me, st, ev: &InputEvent, _, cx| {
            let wait = match ev {
                InputEvent::Change => DEBOUNCE,
                InputEvent::PressEnter { .. } => Duration::ZERO,
                _ => return,
            };
            let text = st.read(cx).value().trim().to_string();
            if text != me.search {
                me.search_later(text, wait, cx);
            }
        })
        .detach();
        cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(POLL).await;
            let Ok(task) = this.update(cx, |me, cx| {
                let q = crate::api::q(&[("table", &me.table)]);
                (me.awake && !me.no_equip()).then(|| me.call(cx, "GET", "/source", q))
            }) else {
                return;
            };
            let Some(task) = task else { continue };
            if let Ok(d) = task.await {
                let _ = this.update(cx, |me, cx| {
                    let s = if d["source"].is_object() { &d["source"] } else { &d };
                    if d["error"].is_null() && *s != me.source {
                        me.source = s.clone();
                        me.sched_fresh(cx);
                        cx.notify();
                    }
                });
            }
        })
        .detach();
        // 変換表（式の conv が引く）。届いたら、読んである行を計算し直す
        let tables = api(cx).get(cx, "/api/masters/conversions", String::new());
        cx.spawn(async move |this, cx| {
            if let Ok(d) = tables.await {
                let _ = this.update(cx, |me, cx| {
                    me.made.use_tables(made::tables(&d));
                    me.convs = d["items"].as_array().cloned().unwrap_or_default();
                    me.refill();
                    cx.notify();
                });
            }
        })
        .detach();
        let (cond, preset) = (Cond::new(window, cx), super::listpreset::Preset::new(window, cx));
        let mark = super::listmark::Marks::new(window, cx);
        let first = api(cx).get(cx, "/api/ui-state", String::new());
        cx.spawn(async move |this, cx| {
            let got = first.await;
            let _ = this.update(cx, |me, cx| {
                me.ui_state = got.unwrap_or(Value::Null);
                memo::catch_up(cx, &mut me.ui_state);
                if me.drill.is_none() || me.table.is_empty() {
                    me.table = me.src.table(&me.ui_state);
                }
                if me.src.by_equip() {
                    // 設備が決まってから、その設備の覚えで読む
                    return me.equips_load(false, cx);
                }
                me.sorts = me.kept();
                me.cond.fs = me.kept_conds();
                me.pivot_load();
                me.reload(cx);
            });
        })
        .detach();
        Self {
            ui_state: Value::Null,
            src,
            bar: Default::default(),
            sched: Default::default(),
            equip: super::equipbar::Equipment::new(cx),
            awake: true,
            table: String::new(),
            names: Vec::new(),
            lot: String::new(),
            source: Value::Null,
            loaded: None,
            sorts: Vec::new(),
            search: String::new(),
            error: String::new(),
            copying: false,
            tables: Vec::new(),
            pick_table: false,
            pages: Pages::new(PAGE),
            raw: Vec::new(),
            made: Made::default(),
            convs: Vec::new(),
            remade: 0,
            cols: Vec::new(),
            seq: 0,
            busy: true,
            stay: false,
            field,
            timer: None,
            scroll: ScrollHandle::new(),
            grip: None,
            head: Head::default(),
            panel: None,
            last_col: None,
            rows: Rows::default(),
            rows_of: None,
            look_pop: None,
            cond,
            preset,
            mark,
            slicer: Default::default(),
            group: Default::default(),
            card: Default::default(),
            work: Default::default(),
            drill: None,
            pivot: super::listpivot::Pane::new(window, cx),
            asking: None,
            unread: None,
            told: Default::default(),
            focus: cx.focus_handle(),
            say: String::new(),
        }
    }

    /// すぐ打てるように、検索の欄へ焦点を移す（タブで開いたとき）。
    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.field.update(cx, |f, cx| f.focus(window, cx));
    }

    /// この元の口に頼む（実績は、どの設備かを添える）。失敗の答えも本文で受ける。
    pub(super) fn call(&self, cx: &gpui::App, method: &str, rest: &str, q: String) -> Task<Res<Value>> {
        api(cx).send_keep(cx, method, &self.src.path(rest), self.src.asked(q), Value::Null)
    }

    /// この表の覚えの範囲。
    pub(super) fn scope(&self) -> String {
        self.src.scope(&self.table)
    }

    pub(super) fn awake(&self) -> bool {
        self.awake
    }

    /// 見せる・隠す。見せるときは、ほかの画面が書き替えた覚えに追いつく（読む前は、読み終えたときに追いつく）。
    pub fn wake(&mut self, on: bool, cx: &mut Context<Self>) {
        self.awake = on;
        if on {
            self.heal_later(cx);
        }
        if on && !self.ui_state.is_null() && memo::catch_up(cx, &mut self.ui_state) {
            self.cols.clear();
            self.rows_of = None;
            cx.notify();
        }
    }

    /// この表の覚えた並べ替え。
    fn kept(&self) -> Vec<Sort> {
        let mut s = list::sorts_of(&tabs::memo(&self.ui_state, list::SORTS)[self.scope()]);
        s.truncate(list::MAX_SORTS);
        s
    }

    fn search_later(&mut self, text: String, wait: Duration, cx: &mut Context<Self>) {
        let hold = api(cx).hold();
        self.timer = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            let _ = this.update(cx, |me, cx| {
                me.search = text;
                me.reload(cx);
            });
            drop(hold);
        }));
    }

    /// 打ちかけの検索をやめる（検索を別の所で入れ替えるとき）。
    pub(super) fn stop_search(&mut self) {
        self.timer = None;
    }

    /// 条件が変わった: いちばん上から読み直す（届くまでは前の表を出したまま、淡くする）。
    pub(super) fn reload(&mut self, cx: &mut Context<Self>) {
        self.seq += 1;
        if self.no_equip() {
            // 設備を選ぶまでは読まない（表の所の案内が、次にする事を言う）
            self.busy = false;
            return cx.notify();
        }
        self.busy = true;
        self.say.clear();
        self.mark.hits.begin(&self.marks());
        self.ask(0, cx);
        // 集計表は、列が分かっていれば一覧と並べて頼む（初めて開いた表は、列の届いた後〈take〉）
        self.pivot.asked = false;
        self.pivot_ask(Duration::ZERO, cx);
        self.slicer_refresh(cx);
        cx.notify();
    }

    /// 1 ページの問い合わせ（並べ替え・まとめる段・more も入れる）。
    pub(super) fn page_query(&self, page: usize, size: usize, more: Vec<(&'static str, String)>) -> String {
        let layout = self.layout();
        let mut all = self.arrange().sent(&self.sorts, &layout);
        // 計算列で並べ替えるときは、その式を添える（窓の答えの係が同じ式で計算して並べる）
        let order = self.order();
        let keys: Vec<&str> = order.iter().map(|s| s.column.as_str()).collect();
        all.extend(made::asked(&layout, &self.raw, &keys).map(|c| ("calc", c.to_string())));
        all.extend(self.work_sent());
        all.extend(more);
        list::query(&self.table, &self.search, &self.sent_all("", ""), &all, page + 1, size)
    }

    fn ask(&mut self, page: usize, cx: &mut Context<Self>) {
        let seq = self.seq;
        let marks = self.mark.hits.param();
        let more = if marks.is_empty() { Vec::new() } else { vec![("marks", marks)] };
        let q = self.page_query(page, PAGE, more);
        let task = self.call(cx, "GET", "", q);
        cx.spawn(async move |this, cx| {
            let got = task.await;
            let _ = this.update(cx, |me, cx| {
                if seq == me.seq {
                    me.take(page, got, cx);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn take(&mut self, page: usize, got: Res<Value>, cx: &mut Context<Self>) {
        let first = self.busy;
        let mut d = match got {
            Ok(d) if d["error"].is_null() => d,
            other => {
                let d = other.unwrap_or_else(|e| serde_json::json!({"error": e}));
                let words = d["error"].as_str().unwrap_or("").to_string();
                if first {
                    self.copying = d["kind"] == "copying";
                    if self.copying {
                        self.retry(cx);
                    }
                    self.equip_fail(d["kind"].as_str().unwrap_or(""), cx);
                    self.pivot_fail(words.clone());
                    self.error = words;
                    self.busy = false;
                    self.pages = Pages::new(PAGE);
                } else {
                    self.fail_later(page, cx);
                    self.say = format!("続きを読めませんでした: {words}");
                }
                return;
            }
        };
        let mut rows = match d["rows"].take() {
            Value::Array(a) => a,
            _ => Vec::new(),
        };
        if !first {
            if d["source"]["copiedAt"].as_f64() != self.loaded {
                // 送っている間に新しい版を取り込んだ: 前の版の行と混ぜず、いまの所のまま読み直す
                self.stay = true;
                return self.reload(cx);
            }
            self.say.clear();
            rows.iter_mut().for_each(|r| self.made.fill(r));
            self.pages.put(page, rows);
            self.mark.hits.take(&d, page * PAGE, false);
            self.cards_seek(false);
            return;
        }
        if self.drill_stale(d["source"]["copiedAt"].as_f64(), cx) {
            return;
        }
        self.busy = false;
        self.error.clear();
        self.copying = false;
        self.equip_read();
        let words = |k: &str| d[k].as_array().into_iter().flatten().filter_map(|c| c.as_str().map(str::to_string)).collect::<Vec<_>>();
        self.tables = words("tables");
        self.raw = words("columns");
        self.pivot.unknown = false;
        self.cond.dates = words("dateColumns");
        let text = |k: &str| d[k].as_str().unwrap_or("").to_string();
        let guessed = self.table.is_empty();
        self.table = text("table");
        self.lot = text("lotColumn");
        let layout = self.layout();
        self.names = Made::columns(&layout, &self.raw);
        self.renew(&layout);
        rows.iter_mut().for_each(|r| self.made.fill(r));
        if self.arrange().on() || self.works_on() {
            // 答えの並べ替えには段も入っている。見出しで決めた分は、この表に無い列だけを落とす
            let names = &self.names;
            self.sorts.retain(|s| names.contains(&s.column));
        } else {
            self.sorts = list::sorts_of(&d["sorts"]);
        }
        self.source = d["source"].take();
        self.loaded = self.source["copiedAt"].as_f64();
        self.pages = Pages::new(PAGE);
        self.pages.count = d["count"].as_u64().unwrap_or(0) as usize;
        self.pages.put(0, rows);
        self.mark.hits.take(&d, 0, true);
        self.sched_take(d["schedule"].take(), cx);
        self.work.d = d["work"].take();
        self.work_fresh();
        self.take_runs(d["runs"].take());
        self.cards_seek(true);
        // 中身が入れ替わった（並べ替え・検索）: 件数や列の幅が同じでも、行の高さは測り直す
        self.rows_of = None;
        self.cols.clear();
        listcols::prune(&mut self.head.tints, &self.names);
        if !std::mem::take(&mut self.stay) {
            self.scroll.set_offset(Point { x: self.scroll.offset().x, y: px(0.) });
        }
        if !self.pivot.asked {
            if guessed {
                self.pivot_load();
            }
            self.pivot_ask(Duration::ZERO, cx);
        } else {
            self.pivot_fresh(cx);
        }
        // 表が初めて決まったら、その表の覚えた並べ替えと条件で引き直す
        if guessed {
            let (sorts, fs) = (self.kept(), self.kept_conds());
            if !sorts.is_empty() || !fs.is_empty() || self.slicing() || self.arrange().on() || !self.marks().is_empty() {
                (self.sorts, self.cond.fs) = (sorts, fs);
                self.reload(cx);
            } else {
                self.slicer_refresh(cx);
            }
        }
    }

    /// 式や表示名が替わっていたら、列を並べ直し、読んである行の計算列の値を書き直す。
    pub(super) fn remake(&mut self, cx: &mut Context<Self>) {
        let layout = self.layout();
        self.names = Made::columns(&layout, &self.raw);
        let made = self.renew(&layout);
        // 集計表を見ていない間も（戻ったとき、左のカラムだけ前の名前のままになった）
        self.pivot_rename(cx);
        if made {
            self.refill();
            // 計算列で並べている・絞っているときは、打ち終わるのを待って読み直す
            let by = |c: &str| layout.made(c, &self.raw);
            if self.order().iter().any(|s| by(&s.column)) || self.cards().iter().any(|c| c["column"].as_str().is_some_and(by)) {
                self.remade += 1;
                let n = self.remade;
                cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(MADE_WAIT).await;
                    let _ = this.update(cx, |me, cx| {
                        if me.remade == n {
                            me.reload(cx)
                        }
                    });
                })
                .detach();
            }
        }
    }

    /// いまの式・読み替えルールで計算し直す支度。替わっていたら true。
    fn renew(&mut self, layout: &list::Layout) -> bool {
        self.made.use_rules(tabs::memo(&self.ui_state, rules::KEY));
        self.made.renew(layout, &self.raw)
    }

    fn refill(&mut self) {
        let made = &self.made;
        self.pages.each(|r| made.fill(r));
        self.cols.clear();
        self.rows_of = None;
    }

    /// 読めなかった続きのページは、間を空けてから尋ね直す（すぐ尋ねると、共有が切れている間ずっと問い合わせ続ける）。
    fn fail_later(&mut self, page: usize, cx: &mut Context<Self>) {
        let seq = self.seq;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(RETRY).await;
            let _ = this.update(cx, |me, cx| {
                if seq == me.seq {
                    me.pages.fail(page);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// 写し終えるのを待って引き直す（待つ間に条件が変わったら、そちらの問い合わせに任せる）。
    fn retry(&mut self, cx: &mut Context<Self>) {
        let seq = self.seq;
        self.timer = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(RETRY).await;
            let _ = this.update(cx, |me, cx| {
                if seq == me.seq {
                    me.reload(cx);
                }
            });
        }));
    }

    /// 表を替える（並べ替えは、その表の覚えに入れ替わる。検索はそのまま）。
    pub(super) fn choose(&mut self, table: String, cx: &mut Context<Self>) {
        self.pick_table = false;
        if table != self.table && !self.ce_holds("表を替えて", cx) {
            let (k, v) = self.src.keep_table(&self.ui_state, &table);
            memo::set(cx, &mut self.ui_state, k, &v);
            // 明細の元の行の番号は、前の表の物
            self.drill = None;
            self.turn_table(table);
            self.reload(cx);
        }
        cx.notify();
    }

    /// 出す表を替える（並べ替えと条件は、その表の覚えに入れ替わる）。
    pub(super) fn turn_table(&mut self, table: String) {
        self.table = table;
        self.sorts = self.kept();
        self.cond.fs = self.kept_conds();
        self.slicer_reset();
        self.mark_reset();
        self.card.clear();
        self.pivot_load();
        self.pivot.unknown = true;
    }

    /// 検索・条件・スライサーのどれかで行を絞っている。
    pub(super) fn narrowed(&self) -> bool {
        !self.search.is_empty() || !self.cond.fs.is_empty() || self.slicing() || self.work_pick().is_some() || self.sched.picked()
    }

    /// 検索と条件を外して全件を見る。
    pub(super) fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search.clear();
        self.field.update(cx, |f, cx| f.set_value("", window, cx));
        self.sched_unpick();
        self.drop_conds(cx);
    }

    pub fn press_head(&mut self, column: &str, shift: bool, cx: &mut Context<Self>) {
        if self.turn_level(column, cx) || self.turn_work(column, cx) {
            return;
        }
        match list::click_sort(&self.sorts, column, shift) {
            Ok(s) => self.set_sorts(s, cx),
            Err(e) => {
                self.say = e;
                cx.notify();
            }
        }
    }

    pub(super) fn set_sorts(&mut self, sorts: Vec<Sort>, cx: &mut Context<Self>) {
        self.sorts = sorts;
        let all = list::keep_sorts(&tabs::memo(&self.ui_state, list::SORTS), &self.scope(), &self.sorts);
        memo::set(cx, &mut self.ui_state, list::SORTS, &all);
        self.reload(cx);
    }

    /// 共有に新しい版があるか確かめて読み直す（新しい版を取り込んであれば、表示を更新するだけ）。
    fn refresh(&mut self, cx: &mut Context<Self>) {
        if list::fresh(&self.source, self.loaded).1 == Mood::New {
            return self.reload(cx);
        }
        if self.src.is_work() || self.no_equip() {
            // 設備のファイルも探し直す（見つからない・届かないと覚えたままにしない）
            return self.equips_load(true, cx);
        }
        self.share(cx);
    }

    /// 共有から手元へ写し直して、一覧を引き直す。
    pub(super) fn share(&mut self, cx: &mut Context<Self>) {
        let task = self.call(cx, "POST", "/refresh", String::new());
        cx.spawn(async move |this, cx| {
            let got = task.await;
            let _ = this.update(cx, |me, cx| {
                if let Some(e) = got.as_ref().map_or_else(|e| Some(e.clone()), |d| d["error"].as_str().map(str::to_string)) {
                    me.say = e;
                    cx.notify();
                } else {
                    me.reload(cx);
                }
            });
        })
        .detach();
    }

    /// 見えている行の番号（上下の端は、欠けて見える行も入れる）。
    fn seen(&self, h: f32) -> Range<usize> {
        self.rows.seen(-self.scroll.offset().y.as_f32() / self.big(), h)
    }

    /// 左に留めている列の数。
    pub(super) fn still(&self) -> usize {
        self.look().still(&self.cols, self.scroll.bounds().size.width.as_f32() / self.big())
    }

    /// いま窓に見えている物の見せる値（突き合わせの道具が読む）。
    pub fn shown(&self, win: (f32, f32), cx: &gpui::App, measure: crate::model::screen::Measure) -> Vm {
        let cols = self.columns(measure);
        let all = 0..cols.len();
        Vm {
            panel: self.panel_vm(),
            ruling: self.ruling_words(),
            filter: self.cond.pop_view(),
            slicer: self.slicer_vm(cx),
            mark: self.mark_vm(),
            cards: self.card_vms(),
            pivot: self.pivot_out(),
            ..self.view_model(self.seen(self.body(win).1), cols, all)
        }
    }

    fn columns(&self, measure: crate::model::screen::Measure) -> Vec<Col> {
        let pad = f32::from(self.look().pad);
        let mut cols = self.layout().cols(&self.names, &self.lot, self.pages.first(), &self.order(), pad, measure);
        if let Some(c) = cols.first_mut().filter(|c| self.layout().hand(&c.key).is_none()) {
            c.width = self.group_width(c.width, pad, measure);
        }
        let lens = lens::on(&self.ui_state);
        for c in &mut cols {
            if self.layout().hand(&c.key).is_none() {
                c.width -= if c.lot && !lens { LENS_W } else { 0. };
                c.width = self.level_width(&c.key, c.width, pad, measure) + self.work_width(&c.key);
            }
            c.tint = self.head.tints.get(&c.key).map(|i| TINTS[*i].1);
        }
        cols
    }

    /// seen の行・part の列の字まで（描く所は、窓に見えている列だけ）。
    fn view_model(&self, seen: Range<usize>, cols: Vec<Col>, part: Range<usize>) -> Vm {
        let layout = self.layout();
        let texts = |r: &Value| cols[part.clone()].iter().map(|c| layout.shown(r, &c.key)).collect::<Vec<_>>();
        let shape = &self.group.shape;
        let group = self.group_vm(seen.clone(), &cols[part.clone()]);
        let row = |i: usize| {
            let e = shape.entry(i);
            let t = match e.head {
                Some(h) => Some(self.head_words(h, &cols)[part.clone()].to_vec()),
                None => self.pages.row(e.row).map(texts),
            };
            (i, t)
        };
        let rules = self.marks();
        let color = |i: usize| {
            let e = shape.entry(i);
            if e.head.is_some() {
                return String::new();
            }
            let read = self.pages.row(e.row).into_iter().flat_map(|r| self.cols.iter().map(move |c| (c, made::color(r, &c.key))));
            let read = read.filter(|x| !x.1.is_empty()).map(|(c, t)| format!("{} 字 {t}", c.label));
            Some(self.paint_words(e.row, &rules)).filter(|t| !t.is_empty()).into_iter().chain(read).collect::<Vec<_>>().join("・")
        };
        let paint = seen.clone().map(color).collect();
        let seen_rows = seen.clone();
        let rows = seen.map(row).collect();
        let short = cols.iter().map(|c| lc::short(&self.cond.fs, &c.key)).collect();
        let arrange = self.arrange();
        let (own, room) = arrange.inner(&self.sorts);
        let inner =
            |r: Range<usize>| list::sort_words(&own.iter().skip(r.start).take(r.len()).map(|s| (*s).clone()).collect::<Vec<_>>(), &layout);
        let note = if let Some(t) = self.equip_note() {
            t
        } else if !self.error.is_empty() {
            let head = if self.copying {
                "共有から手元へ写しています。写し終えると一覧が出ます。".to_string()
            } else {
                format!("{}を読めませんでした。", self.src.name)
            };
            format!("{head}{}", self.error)
        } else if self.names.is_empty() {
            format!("{}を読んでいます…", self.src.noun())
        } else if self.pages.count > 0 {
            String::new()
        } else if !self.narrowed() {
            "この表に行がありません。".into()
        } else {
            let search = (!self.search.is_empty()).then(|| format!("一覧を検索「{}」", self.search));
            let sliced = self.slicer_words().into_iter().map(|(_, l, t)| format!("{l}: {t}"));
            let sliced = sliced.chain(self.work_chip().map(|c| format!("{}: {}", c.label, c.words)));
            let on: Vec<String> =
                search.into_iter().chain(self.cond.fs.iter().map(crate::model::vfilter::cond_label)).chain(sliced).collect();
            format!("検索・絞り込みに当たる行がありません。いま効いているもの: {}", on.join(" ／ "))
        };
        Vm {
            src: self.src.id.clone(),
            size: crate::model::listlook::size(&self.ui_state, &self.src.id),
            bar: self.equip_bar().or_else(|| self.bar.vm.clone()),
            count: self
                .work_count()
                .unwrap_or_else(|| format!("全 {}件{}", crate::model::fmt::num(self.pages.count as f64), self.lots_words())),
            table: self.table.clone(),
            fresh: list::fresh(&self.source, self.loaded),
            sorts: inner(0..room),
            idle: inner(room..usize::MAX),
            group,
            work: self.work_vm(&seen_rows),
            sched: self.sched_vm(&seen_rows),
            marks: self.mark_seen(),
            paint,
            mark: None,
            cards: Vec::new(),
            pivot: None,
            cols,
            rows,
            note,
            hidden: layout.hidden(&self.names, &self.lot).iter().map(|c| layout.label(c).to_string()).collect(),
            menu: self.head_menu(),
            panel: None,
            ruling: Vec::new(),
            look: self.look(),
            view: self.look_vm(),
            conds: self.cond_chips(),
            short,
            filter: None,
            preset: self.preset_vm(),
            slicer: None,
            drill: self.drill.as_ref().map(Drill::words),
            sliced: self.slicer_words().into_iter().map(|(_, l, t)| format!("{l}: {t}")).collect(),
        }
    }

    /// スライサーが無いときの表の中身の大きさ。
    pub(super) fn slicer_room(&self, win: (f32, f32)) -> (f32, f32) {
        let top = HEADER_H + super::srcbar::BAR_H + GAP + 12. + 46. + 40. + self.sched.high;
        if self.pivoting() {
            return (win.0 - 2. * GAP - 34., win.1 - top - GAP - 16. - self.drill_takes());
        }
        (
            win.0 - 2. * GAP - 34. - self.work_takes(),
            win.1
                - top
                - GAP
                - 16.
                - (self.look().head_h() + FROW) * self.big()
                - self.band_takes()
                - self.drill_takes()
                - self.mark_takes()
                - self.card_takes(),
        )
    }

    /// 表の箱の大きさ（窓の大きさから。上の段と件数の行の分を引く。一覧は、拡大する前の px）。
    fn body(&self, win: (f32, f32)) -> (f32, f32) {
        let l = self.look();
        let (w, h) = self.slicer_room(win);
        let (dw, dh) = self.slicer_takes(w, h);
        let z = if self.pivoting() { 1. } else { self.big() };
        ((w - dw) / z, ((h - dh) / z).max(l.row_h()))
    }

    fn head_row(&self, vm: &Vm, part: Range<usize>, sx: f32, window: &Window, cx: &mut Context<Self>) -> Div {
        // 左に固定した列は、横に送った後だけ別に描く。ほかの列はその右から（左上の丸い角に、下へ潜った列を出さない）
        let still = if sx > 0. { &vm.cols[..self.still()] } else { &[] };
        let from = still.iter().map(|c| c.width).sum::<f32>();
        let (high, pad, cut) = (vm.look.head_h(), f32::from(vm.look.pad), vm.look.over);
        let order = self.order().len();
        let mut row = Row::new(div().absolute().top_0().left(u(-sx - from)).h(u(high + FROW)).flex()).sideways();
        let cell = |c: &Col, cx: &mut Context<Self>| {
            let key = c.key.clone();
            let on = self.cond.fs.iter().any(|f| f["column"] == c.key.as_str()) || self.sliced(&c.key).is_some();
            let made = self.made.over(&c.key);
            let bg = c.tint.unwrap_or(match (on, c.lot) {
                (true, _) => pal::H_XFER,
                (_, true) => pal::H_INPUT,
                _ if made.is_some() => MADE_HEAD,
                _ => pal::H_META,
            });
            let group: gpui::SharedString = format!("lhg-{key}").into();
            let ink = listcols::ink_on(bg);
            // 乗せたときは地だけを替える（字まで薄めると読みにくい）: 白い字の地は濃く、濃い字の地は明るく
            let over = hex(bg).blend(if ink == pal::ON_FILL { alpha(0, 0.2) } else { alpha(pal::ON_FILL, 0.22) });
            let from = if c.label == c.key { String::new() } else { format!("（元: {}）", c.key) };
            let act = if self.levelled(&c.key) {
                "まとめる段の列です。押すと、まとまりの向きを替えます"
            } else {
                "押すと並べ替え（Shift で条件を足す）"
            };
            let how = match made {
                Some(true) => "\n元の列の値を、式で作り替えています",
                Some(false) => "\n式で作った列（元のデータにはありません）",
                None => "",
            };
            let tip = format!("{}{from}{how}\n{act}・引くと列を移動・右クリックで隠す・幅・色", c.label);
            // 並びの印: 向き（2 つ以上なら順番も）・≡（並べ替えの順に集めている段）
            let turn = |(n, desc): (usize, bool)| {
                format!("{}{}", if desc { "▼" } else { "▲" }, if order > 1 { (n + 1).to_string() } else { String::new() })
            };
            let mark = c.sort.map(turn).or_else(|| self.gathers(&c.key).then(|| "≡".to_string()));
            let d = side(div().relative().flex().flex_none().items_center(), c.head)
                .w(u(c.width))
                .h(u(high))
                // 並べ替えの印は、左右の余白を使って置く（列名を「…」に縮めない。固定した列は、右の端の錠の分だけ空ける）
                .pl(u(if mark.is_some() { 3. } else { pad }))
                .pr(u(match mark {
                    _ if c.locked => super::listhead::LOCKED,
                    Some(_) => 3.,
                    None => pad,
                }))
                .group(group.clone())
                .when(vm.cols.first() == Some(c), |d| d.rounded_tl(u(7.)))
                .border_r_1()
                .border_color(alpha(pal::ON_FILL, 0.18))
                .bg(hex(bg))
                .text_color(hex(ink))
                .text_size(u(13.))
                .font_weight(FontWeight::BOLD)
                .cursor_pointer()
                .hover(move |s| s.bg(over));
            let mut d = Row::new(self.head_hands(d, &key, cx)).child(
                div().min_w_0().overflow_hidden().when(cut != Over::Clip, |d| d.text_ellipsis()).whitespace_nowrap().child(c.label.clone()),
                None,
            );
            if let Some(mark) = mark {
                let line = if self.levelled(&c.key) { super::listgroup::LEVEL_LINE } else { pal::ACCENT };
                // 並べ替えている列: 琥珀の下線と印
                d = d
                    .child(div().absolute().left_0().right_0().bottom_0().h(u(3.)).bg(hex(line)), None)
                    .child(div().flex_none().ml(u(2.)).text_size(u(11.)).child(mark), None);
            }
            if self.menu_on(&c.key) {
                d = d
                    .child(div().absolute().inset_0().border_2().border_color(hex(if c.tint.is_some() { ink } else { pal::ACCENT })), None);
            }
            d = d.child(super::listhead::drag_dots(ink, group), None);
            // 右の端は幅を引く所（見出しの字の上にも重なるが、字は押しても並べ替えが効く広さが残る）
            let grip = div().absolute().top_0().right_0().h_full().child(self.width_grip(c, cx));
            d.child(grip, Some(probe::id("lw", Some(&key))))
                .sideways()
                .done()
                .id(gpui::ElementId::Name(format!("lh-{key}").into()))
                .tooltip(move |w, cx| gpui_component::tooltip::Tooltip::new(tip.clone()).build(w, cx))
                .on_click(cx.listener(move |me, ev: &gpui::ClickEvent, _, cx| {
                    if !me.head.moved {
                        me.press_head(&key, ev.modifiers().shift, cx);
                    }
                }))
        };
        // 見えている列だけを、中身の行と同じ置き方で（左の列の分は 1 つの空き。列ごとに置くと画素の丸めが積もり、中身とずれる）
        let before = vm.cols[..part.start].iter().map(|c| c.width).sum::<f32>();
        row = row.child(div().flex_none().w(u(before)), None);
        for c in &vm.cols[part] {
            let two = Row::new(div().flex().flex_none().flex_col()).sideways();
            let two = two
                .child(cell(c, cx), Some(probe::id("lh", Some(&c.key))))
                .child(self.cond_cell(c, window, cx), Some(probe::id("lf", Some(&c.key))));
            row = row.child(two.done(), None);
        }
        // 列は右の溝（縦の送り棒の上）の手前で切る。右上の丸い角に、切れない四角の列を重ねない
        let out = div().absolute().top_0().left(u(from)).right(u(self.rail())).h(u(high + FROW)).overflow_hidden().child(row.done());
        let stay = still.iter().map(|c| div().child(cell(c, cx)).child(self.cond_cell(c, window, cx))).collect::<Vec<_>>();
        let still = (!stay.is_empty()).then(|| div().absolute().top_0().left_0().flex().children(stay));
        // 縦の送り棒の上: 中身と同じ所で切れているのが分かるように、境の線を引く
        let end = div().absolute().top_0().right(u(self.rail())).w(px(1.)).h(u(high)).bg(alpha(pal::ON_FILL, 0.35));
        let under = div().absolute().left_0().right_0().top(u(high)).h(u(FROW)).bg(hex(pal::SURFACE_4));
        let band = div().relative().flex_none().h(u(high + FROW)).w_full().rounded_t(u(7.)).bg(hex(pal::H_META)).child(under);
        // 留める列の右の端の線（送る前も）と、留める列が無いときの左上の丸い角（送って来た四角の列を、角の外だけ隠す）
        let held = vm.cols[..self.still()].iter().map(|c| c.width).sum::<f32>();
        let edge = (held > 0.).then(|| div().absolute().top_0().left(u(held - 1.)).w(px(1.)).h(u(high)).bg(alpha(pal::ON_FILL, 0.7)));
        let ring = || div().absolute().left(u(-7.)).top(u(-7.)).size(u(40.)).rounded(u(14.)).border(u(7.)).border_color(hex(pal::SURFACE));
        let corner = (held <= 0.).then(|| div().absolute().top_0().left_0().size(u(7.)).overflow_hidden().child(ring()));
        // 列が右の端まで届かないときは、切れていないので線も要らない
        let cut_off =
            vm.cols.iter().map(|c| c.width).sum::<f32>() - sx > self.scroll.bounds().size.width.as_f32() / self.big() - self.rail() + 0.5;
        band.child(out).children(cut_off.then_some(end)).children(still).children(edge).children(corner)
    }

    /// セル 1 つ。mark: まとめによる見え方・字下げ・行の束の名（1 列目だけ字下げする）。paint: 行の色付け。
    fn cell(
        c: &Col,
        (text, press): (&str, Option<Press>),
        l: Look,
        mark: (Deco, f32, &gpui::SharedString),
        (paint, color): (&Paint, &str),
    ) -> Div {
        let pad = f32::from(l.pad);
        let d =
            div().flex_none().w(u(c.width)).h_full().pl(u(pad + mark.1)).pr(u(pad)).flex().border_b_1().border_color(hex(pal::LINE_SOFT));
        let d = side(d, c.align);
        let d = d.when_some(c.tint, |d, t| d.bg(hex(pal::SURFACE).blend(alpha(t, 0.14))));
        let blank = matches!(mark.0, Deco::Top(..)) && text.trim().is_empty();
        let t = div().child(if blank { "（空欄）".to_string() } else { text.to_string() });
        let (d, t) = match l.over {
            Over::Ellipsis => (d.items_center(), t.min_w_0().overflow_hidden().text_ellipsis().whitespace_nowrap()),
            // 右の余白まで字を出してから切る（右・中央にそろえる列は、左の頭が欠けないように余白の中で切る）
            Over::Clip if c.align == Side::Left => (d.items_center().overflow_hidden(), t.flex_none().whitespace_nowrap()),
            Over::Clip => (d.items_center(), t.min_w_0().overflow_hidden().whitespace_nowrap()),
            Over::Wrap => {
                let t = match c.align {
                    Side::Left => t,
                    Side::Center => t.text_center(),
                    Side::Right => t.text_right(),
                };
                (d.items_start().pt(u(l.row_pad())), t.min_w_0().line_height(u(listlook::WRAP_LH)))
            }
        };
        let t = if c.lot { t.text_size(u(14.)).font_weight(FontWeight::EXTRA_BOLD).text_color(hex(pal::H_INPUT)) } else { t };
        // 色付け: セルの色は字も替えて太く、行の色は地だけ（セルの組と重なったら、セルの色を見せる）
        let tone = paint.cell(&c.key);
        // 読み替えルールの色は、色付けに当たっていないセルだけ
        let read = rules::tone(color).filter(|_| tone.is_none() && !matches!(mark.0, Deco::Rep(_)));
        let t = t.when_some(read, |t, (ink, bold, _)| t.text_color(hex(ink)).when(bold, |t| t.font_weight(FontWeight::BOLD)));
        let t = t.when_some(tone, |t, x| t.text_color(hex(x.ink)).font_weight(FontWeight::BOLD));
        let t = match press {
            Some(p) => p(t),
            None => t,
        };
        let d = Self::deco_cell(d, t, &mark.0, mark.2.clone());
        d.when_some(tone.map(|t| t.bg).or(read.and_then(|r| r.2)).or(paint.row.map(|t| t.bg)), |d, bg| d.bg(hex(bg)))
    }

    /// ロット番号を、押すと計算へ取り込む字にする（繰り返しで省いた字・空の字には付けない）。
    fn lot_press(i: usize, lot: &str, cx: &mut Context<Self>) -> Option<Press> {
        let lot = Some(lot.trim()).filter(|t| !t.is_empty())?.to_string();
        let tip = format!("押すと「{lot}」を転写計算へ取り込みます（転写計算の「検索」と同じ）");
        let go = cx.listener(move |_, _: &gpui::ClickEvent, _, cx| {
            cx.stop_propagation();
            cx.emit(Ev::Lot(lot.clone()));
        });
        Some(Box::new(move |t: Div| {
            let t = t.underline().text_decoration_color(alpha(pal::H_INPUT, 0.35)).cursor_pointer().hover(|s| s.text_color(hex(0x1f3f66)));
            let t = t.id(("ll-lot", i)).tooltip(move |w, cx| gpui_component::tooltip::Tooltip::new(tip.clone()).build(w, cx));
            let t = t.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()).on_click(go);
            Row::new(div().min_w_0()).child(t, Some(probe::id("ll-lot", Some(&i.to_string())))).done()
        }))
    }

    /// ロット番号の横の虫眼鏡（LotDsp でそのロットを開くだけ）。ふだんは淡く、行に指を置くと濃くする。
    fn lens_btn(&self, (i, row): (usize, &Value), key: &str, group: &gpui::SharedString, cx: &mut Context<Self>) -> Option<Div> {
        let lot = row[key].as_str().map(str::to_string).or_else(|| row[key].as_number().map(|n| n.to_string()))?;
        if lot.is_empty() || !lens::on(&self.ui_state) {
            return None;
        }
        let (cast, tip) = (lens::cast(&self.names, row), lens::tip(&lot));
        // 絵の色は行の群の指でしか替えられないので、淡い絵の上に濃い絵を重ねて出す
        let pic = |c: u32| path_icon(LENS, 14., hex(c));
        let deep = div().absolute().inset_0().flex().items_center().justify_center().invisible();
        let deep = deep.group_hover(group.clone(), |s| s.visible()).child(pic(pal::H_INPUT));
        let b = div().id(("ll-lens", i)).relative().flex().items_center().justify_center().size(u(18.)).rounded(u(5.)).cursor_pointer();
        let b = b.hover(|s| s.bg(hex(LENS_ON))).child(pic(LENS_OFF)).child(deep);
        let b = b.tooltip(move |w, cx| gpui_component::tooltip::Tooltip::new(tip.clone()).build(w, cx));
        let b = b.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
        let b = b.on_click(cx.listener(move |me, _, _, cx| {
            cx.stop_propagation();
            me.open_lens(lot.clone(), cast.clone(), cx);
        }));
        Some(Row::new(div().flex_none().ml(u(3.))).child(b, Some(probe::id("ll-lens", Some(&i.to_string())))).done())
    }

    /// LotDsp を既定のブラウザで開き、ロット番号を写す（LotDsp が番号を読めなくても、検索の欄へ貼れる）。
    fn open_lens(&mut self, lot: String, cast: String, cx: &mut Context<Self>) {
        let task = api(cx).get(cx, "/api/config", String::new());
        cx.spawn(async move |me, cx| {
            let got = task.await.and_then(|c| lens::open(&c, &lot, &cast));
            let _ = me.update(cx, |me, cx| {
                let words = match got {
                    Ok((url, words)) => {
                        cx.open_url(&url);
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(lot));
                        words
                    }
                    Err(e) => e,
                };
                me.tell(words, cx);
            });
        })
        .detach();
    }

    /// 見えている行を、その行の所に置く。描く列は part だけ（左の列の分は空き）。左に固定した列は、横に送った後だけ上に重ねる。
    /// 行の端は画面の画素（dpi = 1 あたりの画素の数）に合わせる（端数のままだと、次の行の地が境の線を覆う）。
    fn rows(&self, vm: &Vm, part: Range<usize>, sx: f32, dpi: f32, cx: &mut Context<Self>) -> Vec<gpui::AnyElement> {
        let width = |cs: &[Col]| cs.iter().map(|c| c.width).sum::<f32>();
        let (before, all) = (width(&vm.cols[..part.start]), width(&vm.cols));
        let held = &vm.cols[..self.still()];
        let still = if sx > 0. { held } else { &[] };
        let snap = |y: f32| (y * dpi).round() / dpi;
        let layout = self.layout();
        let shape = &self.group.shape;
        // 繰り返しを省いた列は、送った先でも、いちばん上に見えている行に値を出す（どのまとまりの中かが分かる）
        let y = -self.scroll.offset().y.as_f32() / self.big();
        let first = vm.rows.iter().map(|(i, _)| *i).find(|i| self.rows.top(*i) > y - 0.3 * self.look().row_h());
        let rules: Vec<Rule> = self.marks();
        let one = |(i, texts): &(usize, Option<Vec<String>>)| {
            let e = shape.entry(*i);
            let odd = shape.alt(*i, &e);
            let line = self.pages.row(e.row);
            let kind = line.and_then(|r| self.sched_row(r));
            let ink = kind.map(|k| k.0);
            let bg = hex(kind.and_then(|k| k.1).unwrap_or(if odd { ODD } else { pal::SURFACE }));
            let (top, end) = (snap(self.rows.top(*i)), snap(self.rows.top(i + 1)));
            if let Some(h) = e.head {
                return self.head_line(h, (top, end - top, all), part.clone(), sx, cx);
            }
            let group: gpui::SharedString = format!("llr-{i}").into();
            let deco = |c: &Col| match shape.deco(&e, &c.key) {
                Deco::Rep(k) if first == Some(*i) && e.ind == 0 => Deco::Top(k, shape.block(&e, k)),
                d => d,
            };
            let mark = |k: usize, c: &Col| (deco(c), if k == 0 { self.indent(&e) } else { 0. }, &group);
            let row = div().absolute().left_0().top(u(top)).w(u(all)).h(u(end - top)).flex().group(group.clone());
            let at = e.row;
            let open = move |me: &mut Self, ev: &gpui::MouseDownEvent, w: &mut Window, cx: &mut Context<Self>| {
                if ev.click_count == 2 {
                    me.card_open(at, ev.modifiers.control, w, cx);
                }
            };
            let row = row
                .bg(bg)
                .when_some(ink, |d, c| d.text_color(hex(c)))
                .hover(|s| s.bg(hex(HOVER)))
                .on_mouse_down(MouseButton::Left, cx.listener(open));
            let paint = self.mark.hits.paint(e.row, &rules);
            let Some(texts) = texts else {
                return row.border_b_1().border_color(hex(pal::LINE_SOFT)).into_any_element();
            };
            let seen = |c: &Col| line.map_or("", |r| made::color(r, &c.key));
            let hide = |c: &Col| matches!(deco(c), Deco::Rep(_));
            let tail = |c: &Col, cx: &mut Context<Self>| {
                let lens = line.filter(|_| c.lot && !hide(c)).and_then(|r| self.lens_btn((*i, r), &c.key, &group, cx));
                [lens, self.work_plus(&c.key, &e, cx)].into_iter().flatten()
            };
            let cells: Vec<Div> = part
                .clone()
                .zip(texts)
                .map(|(k, t)| {
                    let c = &vm.cols[k];
                    let press = if c.lot && !hide(c) { Self::lot_press(*i, t, cx) } else { None };
                    let d = Self::cell(c, (t, press), vm.look, mark(k, c), (&paint, seen(c)));
                    d.children(tail(&vm.cols[k], cx))
                })
                .collect();
            let row = row.child(div().flex_none().w(u(before))).children(cells);
            let lines = || [self.cut_line(&e), Self::child_line(&e), self.work_line(&e)].into_iter().flatten();
            // 時刻の順に並んでいるとき、日付の替わる行の上に線
            let turns = line.is_some_and(|r| e.row > 0 && self.sched_turns(e.row, r));
            let turns = || turns.then(|| div().absolute().left_0().top_0().w_full().h(px(2.)).bg(hex(super::listsched::DAY)));
            let bar = || kind.and_then(|k| k.2).map(|c| div().absolute().left_0().top_0().w(u(4.)).h_full().bg(hex(c)));
            let edge = || div().absolute().top_0().h_full().border_r_1().border_color(hex(pal::LINE));
            if still.is_empty() {
                // 送る前も、どこまで留まるかを境の線で見せる
                let row = row.children((!held.is_empty()).then(|| edge().left_0().w(u(width(held)))));
                return row
                    .children(lines())
                    .children(bar())
                    .children(turns())
                    .children(Self::mark_bar(&paint))
                    .children(self.card_line(e.row, sx))
                    .into_any_element();
            }
            let over = self.pages.row(e.row).map(|r| {
                let cells: Vec<Div> = still
                    .iter()
                    .enumerate()
                    .map(|(k, c)| {
                        let t = layout.shown(r, &c.key);
                        let press = if c.lot && !hide(c) { Self::lot_press(*i, &t, cx) } else { None };
                        let d = Self::cell(c, (&t, press), vm.look, mark(k, c), (&paint, made::color(r, &c.key)));
                        d.children(tail(c, cx))
                    })
                    .collect();
                let over = edge().left(u(sx)).flex().bg(bg).group_hover(group.clone(), |s| s.bg(hex(HOVER))).children(cells);
                let over = over.when_some(ink, |d, c| d.text_color(hex(c))).children(bar()).children(turns());
                over.children(Self::child_line(&e)).children(self.work_line(&e)).children(Self::mark_bar(&paint))
            });
            row.children(turns()).children(over).children(self.cut_line(&e)).children(self.card_line(e.row, sx)).into_any_element()
        };
        vm.rows.iter().map(one).collect()
    }

    /// 溝の長さ。縦と横の溝が角で重ならないよう、縦は横の棒があるときその分、横はいつも縦の溝の分だけ短い。
    fn track(&self, vertical: bool, see: f32, bar: f32) -> f32 {
        if vertical && self.grid().max_offset().x.as_f32() < 0.5 {
            see
        } else {
            see - bar
        }
    }

    /// 送り棒の溝の太さ（表の中の px。一覧を拡大しても、窓では同じ太さ）。
    fn rail(&self) -> f32 {
        BAR / self.big()
    }

    /// いま送っている表（一覧か、集計表）。
    fn grid(&self) -> &ScrollHandle {
        if self.pivoting() {
            &self.pivot.scroll
        } else {
            &self.scroll
        }
    }

    /// 一覧の道具の、開いている面を閉じる（一覧と集計表を替えるとき）。
    pub(super) fn shut_tools(&mut self, cx: &mut Context<Self>) {
        self.look_pop = None;
        self.head_esc(cx);
        self.group_esc(cx);
        self.slicer_esc(cx);
    }

    /// 送り棒 1 本。(see, all) は見える長さと全部の長さ。
    pub(super) fn bar(&self, vertical: bool, (see, all): (f32, f32), cx: &mut Context<Self>) -> Option<Div> {
        let id = if vertical { "ll-vbar" } else { "ll-hbar" };
        if all <= see + 0.5 {
            return None;
        }
        // 一覧は拡大して描くので、窓の px と行き来する
        let z = if self.pivoting() { 1. } else { self.big() };
        let bar = BAR / z;
        let len = self.track(vertical, see, bar);
        let o = self.grid().offset();
        let at = -(if vertical { o.y } else { o.x }).as_f32() / z;
        let thumb = (len * see / all).max(32. / z);
        let pos = (at / (all - see)).clamp(0., 1.) * (len - thumb);
        let t = div().absolute().rounded(u(999.)).bg(hex(pal::FAINT)).hover(|s| s.bg(hex(pal::MUTED)));
        let track = div().absolute().bg(hex(pal::SURFACE_4)).occlude();
        let (track, t) = if vertical {
            (
                track.top(u(if self.pivoting() { 0. } else { self.look().head_h() + FROW })).right_0().w(u(bar)).h(u(len)),
                t.top(u(pos)).left(u(2. / z)).w(u(bar - 4. / z)).h(u(thumb)),
            )
        } else {
            (track.left_0().bottom_0().h(u(bar)).w(u(len)), t.left(u(pos)).top(u(2. / z)).h(u(bar - 4. / z)).w(u(thumb)))
        };
        let start = if vertical { self.grid().bounds().top() } else { self.grid().bounds().left() }.as_f32();
        Some(Row::new(track).child(t, Some(id.into())).done().on_mouse_down(
            MouseButton::Left,
            cx.listener(move |me, ev: &gpui::MouseDownEvent, _, cx| {
                let p = if vertical { ev.position.y } else { ev.position.x }.as_f32() - start;
                let p = p / z;
                // つまみの上ならつかんだ所のまま、溝ならつまみの真ん中をそこへ
                let from = if (pos..=pos + thumb).contains(&p) { p - pos } else { thumb / 2. };
                me.grip = Some(Grip { vertical, from: from * z });
                me.pull(ev.position, cx);
            }),
        ))
    }

    /// 表を選ぶ欄（表が 2 つ以上あるときだけ出す）。
    /// いまの知らせ（続きを読んでいる・読めなかった・済んだ事）と字の幅。1 つだけ、困った事を先に。
    fn news(&self, window: &Window) -> Option<(Div, f32)> {
        // カードを直している間の知らせは、直しているカードの足元に出す（目のある所）
        let told = !self.told.0.is_empty() && self.card.edit.is_none() && self.pivot_said().is_none();
        let (t, ink, bold) = if !self.say.is_empty() {
            (self.say.clone(), pal::DANGER, false)
        } else if told {
            (self.told.0.clone(), pal::LL_TEAL_DARK, true)
        } else if self.pages.loading() {
            ("続きを読んでいます".to_string(), pal::MUTED, false)
        } else if self.lot.is_empty() && self.pages.count > 0 && !self.src.master {
            ("ロット番号の列が見つかりません（ロット番号・ﾛｯﾄ番号・ロット№・LTNO のどれか）".to_string(), pal::DANGER, false)
        } else {
            return None;
        };
        let w = text_w(window, &t, fs::SM, bold);
        let d = line(t).text_ellipsis().text_color(hex(ink)).text_size(u(fs::SM));
        Some((if bold { d.font_weight(FontWeight::BOLD) } else { d }, w))
    }

    fn table_pick(&self, narrow: bool, cx: &mut Context<Self>) -> Div {
        let sel = select_box(self.table.clone(), self.pick_table).id("ll-table").h(u(26.)).cursor_pointer().on_click(cx.listener(
            |me, _, _, cx| {
                me.pick_table = !me.pick_table;
                cx.notify();
            },
        ));
        let word = line("表").flex_none().text_size(u(12.5)).font_weight(FontWeight::BOLD).text_color(hex(pal::MUTED));
        let mut d = Row::new(div().relative().flex_none().min_w(u(110.))).child(sel, Some("llTable".into()));
        if self.pick_table {
            let mut list = Row::new(div().flex().flex_col());
            for t in &self.tables {
                let id: gpui::SharedString = format!("opt:llTable|{t}").into();
                let to = t.clone();
                let opt = select_opt(t.clone(), *t == self.table)
                    .id(id.clone())
                    .cursor_pointer()
                    .on_click(cx.listener(move |me, _, w, cx| me.leave_panel(Then::Table(to.clone()), w, cx)));
                list = list.child(opt, Some(id));
            }
            let close = cx.listener(|me, _: &gpui::MouseDownEvent, _, cx| {
                me.pick_table = false;
                cx.notify();
            });
            let list = select_list().id("ll-tables").occlude().min_w(u(160.)).max_h(u(320.)).overflow_y_scroll().child(list.done());
            let at = div().absolute().left_0().top(u(28.)).child(drop_list(26., list.on_mouse_down_out(close), 1));
            d = d.child(at, None);
        }
        div().flex().flex_none().items_center().gap(u(6.)).children((!narrow).then_some(word)).child(d.done())
    }

    /// 表の代わりの知らせと、次にする事のボタン。
    fn note(&self, words: &str, cx: &mut Context<Self>) -> Div {
        // 1 文目（何が起きたか）を太く、続き（訳・いま効いているもの）をその下に
        let (head, rest) = words.split_once('。').map_or((words.to_string(), ""), |(a, b)| (format!("{a}。"), b));
        let text = div()
            .flex()
            .flex_col()
            .gap(u(4.))
            .child(div().font_weight(FontWeight::BOLD).child(head))
            .when(!rest.is_empty(), |d| d.child(rest.to_string()));
        let mut d = Row::new(
            div()
                .flex()
                .flex_col()
                .items_start()
                .gap(u(12.))
                .m(u(18.))
                .px(u(18.))
                .py(u(16.))
                .max_w(u(880.))
                .rounded(u(9.))
                .bg(hex(NOTE))
                .text_size(u(13.5))
                .text_color(hex(pal::WARN_INK)),
        )
        .child(text, None);
        if self.no_equip() || self.src.is_work() && !self.error.is_empty() && self.source.is_null() {
            if if self.src.sched { self.sched_waits() } else { self.equip.waits() } {
                return d.done();
            }
            let n = self.adoptable();
            let open = if self.src.sched { "データ元を開く" } else { "データ元の実績を開く" };
            let (open, mut row) = if n > 0 {
                let b = primary_btn(format!("{n} 台を設備として登録して開く"))
                    .id("wl-adopt")
                    .on_click(cx.listener(|me, _, _, cx| me.adopt(cx)));
                (ghost_btn(open), Row::new(div().flex().gap(u(8.))).child(b, Some("wl-adopt".into())))
            } else {
                (primary_btn(open), Row::new(div().flex().gap(u(8.))))
            };
            row = row
                .child(open.id("ll-settings").cursor_pointer().on_click(|_, _, cx| super::srcbar::later(cx)), Some("ll-settings".into()));
            d = d.child(row.done(), None);
        } else if !self.error.is_empty() && !self.copying {
            let b = primary_btn("共有から読み直す").id("ll-again").on_click(cx.listener(|me, _, _, cx| me.refresh(cx)));
            d = d.child(b, Some("ll-refresh".into()));
        } else if self.error.is_empty()
            && !(self.search.is_empty() && self.cond.fs.is_empty() && !self.sched.picked())
            && !self.names.is_empty()
        {
            let b = primary_btn("条件を外して全件を見る").id("ll-clear").on_click(cx.listener(|me, _, window, cx| me.clear(window, cx)));
            d = d.child(b, Some("ll-clear-all".into()));
        }
        d.done()
    }

    /// 送り棒を引いている間、窓のどこへ動いても付いて行き、放したら終わる（棒の外・見出しの帯の上でも）。
    fn holding(cx: &mut Context<Self>) -> impl IntoElement {
        let me = cx.entity();
        let paint = move |_, _: (), window: &mut Window, _: &mut gpui::App| {
            window.on_mouse_event({
                let me = me.clone();
                move |ev: &gpui::MouseMoveEvent, phase, _, cx| {
                    if phase == gpui::DispatchPhase::Capture {
                        me.update(cx, |me, cx| match ev.pressed_button {
                            Some(MouseButton::Left) => me.pull(ev.position, cx),
                            _ => me.grip = None,
                        });
                    }
                }
            });
            window.on_mouse_event(move |_: &gpui::MouseUpEvent, _, _, cx| {
                me.update(cx, |me, cx| {
                    me.grip = None;
                    cx.notify();
                })
            });
        };
        gpui::canvas(|_, _, _| (), paint).absolute().size_0()
    }

    /// つまみを引いた所へ送る。
    fn pull(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(g) = self.grip else { return };
        let at_grid = self.grid().clone();
        let (b, max, mut o) = (at_grid.bounds(), at_grid.max_offset(), at_grid.offset());
        let (p, see, most) = if g.vertical {
            ((at.y - b.top()).as_f32(), b.size.height.as_f32(), max.y.as_f32())
        } else {
            ((at.x - b.left()).as_f32(), b.size.width.as_f32(), max.x.as_f32())
        };
        let len = self.track(g.vertical, see, BAR);
        let thumb = (len * see / (see + most)).max(32.);
        let to = px(-((p - g.from) / (len - thumb).max(1.)).clamp(0., 1.) * most);
        if g.vertical {
            o.y = to;
        } else {
            o.x = to;
        }
        at_grid.set_offset(o);
        cx.notify();
    }
}

impl Render for ListView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.cols.is_empty() {
            self.remake(cx);
        }
        self.sync_panel(window, cx);
        self.slicer_sync(window, cx);
        self.pivot_sync(window, cx);
        let size = window.viewport_size();
        self.sched_measure((size.width.as_f32(), size.height.as_f32()), window);
        let (bw, bh) = self.body((size.width.as_f32(), size.height.as_f32()));
        if self.cols.is_empty() && !self.names.is_empty() {
            self.cols = self.columns(&|t, z, b| text_w(window, t, z, b));
        }
        self.fit_rows(bh, window);
        let seen = self.seen(bh);
        if !self.busy {
            let shape = &self.group.shape;
            let rows = seen.clone().map(|i| shape.entry(i)).filter(|e| e.head.is_none()).map(|e| e.row);
            let rows: Vec<usize> = rows.chain(self.card.waits()).collect();
            for p in self.pages.want(rows) {
                self.ask(p, cx);
            }
            self.ask_heads(seen.clone(), cx);
        }
        // 見出しを押した直後（答えを待つ間）も、新しい並びの印を出す
        let order = self.order();
        for c in &mut self.cols {
            c.sort = order.iter().position(|s| s.column == c.key).map(|i| (i, order[i].desc));
        }
        let z = self.big();
        let rail = self.rail();
        let sx = -self.scroll.offset().x.as_f32() / z;
        let part = list::seen_cols(&self.cols, sx, bw);
        let vm = self.view_model(seen, self.cols.clone(), part.clone());
        let high = vm.look.head_h() + FROW;
        // 送り棒の溝は中身の上に重なるので、そのぶん送れるようにする（いちばん下の行・右の列が隠れない）
        let (row_w, row_h) = (vm.cols.iter().map(|c| c.width).sum::<f32>(), self.rows.all());
        let (all_w, all_h) = (row_w + rail, if row_w + rail > bw { row_h + rail } else { row_h });
        let focused = gpui::Focusable::focus_handle(self.field.read(cx), cx).is_focused(window);

        let lens = div().absolute().left(u(9.)).top(u(6.)).size(u(16.)).child(path_icon(LENS, 16., hex(pal::MUTED)));
        let narrow = size.width.as_f32() < 1400.;
        // 知らせは、いつも検索の段の右の端に出す（狭い窓では件数の段が道具で埋まる）
        let beside = self.news(window);
        let taken = beside.as_ref().map_or(0., |n| (n.1 + 14.).min(NEWS_W));
        let search = Row::new(div().flex().items_center().h(u(44.)).px(u(10.)).rounded(u(8.)).bg(hex(0xedf6f5)))
            .child(edit_field(&self.field, 30., 13.5, focused, true).relative().w(u(300.)).pl(u(30.)).child(lens), Some("llSearch".into()))
            .child(self.cond_bar(size.width.as_f32() - 2. * GAP - 34. - 332. - taken - self.work_switch_w(window), window, cx), None)
            .children(beside.map(|n| (n.0.w(u(taken - 12.)).mr(u(10.)).text_right(), Some("llTold".into()))))
            .children(self.work_switch(cx).map(|d| (d, None)))
            .done();
        let (fresh, mood) = vm.fresh.clone();
        let (bg, edge, ink) = match mood {
            Mood::Plain => (pal::SURFACE_3, pal::LINE, pal::INK),
            Mood::New => (pal::ACCENT, pal::ACCENT, pal::ACCENT_INK),
            Mood::Warn => (pal::DANGER_BG, pal::DANGER_LINE, pal::DANGER),
        };
        // 並べ替え・隠した列・まとめ・色付け・行の見せ方は一覧の行の物なので、集計表では出さない
        let flat = !self.pivoting();
        let hidden = if flat { self.layout().hidden(&self.names, &self.lot).len() } else { 0 };
        // 狭い窓では余白を詰めて、並べ替えの列の名と右の道具の字を残す
        let tight = narrow && hidden > 0;
        let (gap, pad) = if tight {
            (6., 8.)
        } else if narrow {
            (6., 9.)
        } else {
            (12., 14.)
        };
        let chip = |id: &'static str| {
            div().id(id).flex().flex_none().items_center().h(u(26.)).px(u(pad)).rounded(u(999.)).border_1().cursor_pointer()
        };
        let mut status = Row::new(div().flex().items_center().gap(u(gap)).h(u(40.)).px(u(2.)).text_size(u(fs::MD)))
            .child(line(vm.count.clone()).flex_none().font_weight(FontWeight::EXTRA_BOLD), Some("llCount".into()))
            .child(self.pivot_switch(cx), None);
        if self.tables.len() > 1 {
            status = status.child(self.table_pick(narrow, cx), None);
        }
        status = status.child(
            chip("ll-fresh")
                .bg(hex(bg))
                .border_color(hex(edge))
                .text_color(hex(ink))
                .text_size(u(fs::SM))
                .font_weight(FontWeight::BOLD)
                .child(line(fresh))
                .on_click(cx.listener(|me, _, _, cx| me.refresh(cx))),
            Some("llFresh".into()),
        );
        if flat && (!vm.sorts.is_empty() || !vm.idle.is_empty()) {
            // 狭い窓で「非表示」の札と並ぶときは「並び ×」だけ（どの列かは見出しの ▲▼ と、指を置いた説明で分かる）
            let head = match (vm.group.is_some() || self.work_order().is_some(), narrow) {
                (true, true) => "中は",
                (true, false) => "その中の並べ替え",
                _ => "並べ替え",
            };
            // 入らない分は「…」（全文と、効かない訳は指を置くと出る）
            let (on, idle) = if tight {
                // 効かない並べ替えがあるときは、色だけでなく「!」でも知らせる
                let (word, ink) = if vm.idle.is_empty() { ("並び", pal::INK) } else { ("並び !", pal::WARN_INK) };
                (Some(line(word).flex_none().text_color(hex(ink))), None)
            } else {
                let on = (!vm.sorts.is_empty()).then(|| line(format!("{head} {}", vm.sorts)).min_w_0().text_ellipsis());
                let idle = (!vm.idle.is_empty())
                    .then(|| line(format!("無効: {}", vm.idle)).min_w_0().text_ellipsis().text_color(hex(pal::WARN_INK)));
                (on, idle)
            };
            let mut full = if vm.sorts.is_empty() { String::new() } else { format!("{head} {}", vm.sorts) };
            if !vm.idle.is_empty() {
                full += "　並べ替えは、まとめる段と合わせて 4 つまでです。段を外すと効きます";
            }
            status = status.child(
                chip("ll-soff")
                    .flex_initial()
                    .min_w_0()
                    .gap(u(8.))
                    .bg(hex(pal::INPUT_SOFT))
                    .border_color(hex(pal::LINE))
                    .text_size(u(fs::SM))
                    .tooltip(move |w, cx| gpui_component::tooltip::Tooltip::new(full.clone()).build(w, cx))
                    .children(on)
                    .children(idle)
                    .child(
                        line(if tight || (narrow && !vm.idle.is_empty()) { "×" } else { "× 外す" })
                            .flex_none()
                            .text_color(hex(pal::H_INPUT))
                            .font_weight(FontWeight::BOLD),
                    )
                    .on_click(cx.listener(|me, _, _, cx| me.set_sorts(Vec::new(), cx))),
                Some("llSortOff".into()),
            );
        }
        if hidden > 0 {
            let c = self.hidden_chip(chip("ll-hidden"), hidden, narrow, cx);
            status = status.child(c, Some("llHidden".into()));
        }

        // 右の端: 列の出し方・並び・幅・名前をまとめて直す窓
        let open = self.panel.is_some();
        let cols = chip("ll-cols")
            .rounded(u(7.))
            .bg(hex(if open { pal::LL_PALE } else { pal::SURFACE }))
            .border_color(hex(if open { pal::H_XFER } else { pal::LINE }))
            .text_color(hex(if open { pal::LL_TEAL_DARK } else { pal::H_META }))
            .text_size(u(fs::SM))
            .font_weight(FontWeight::BOLD)
            .gap(u(7.))
            .hover(|s| s.border_color(hex(pal::H_XFER)))
            .child(path_icon(COLS, 14., hex(if open { pal::LL_TEAL_DARK } else { pal::H_META })))
            .child(line("表示列"))
            .tooltip(|w, cx| gpui_component::tooltip::Tooltip::new("出す列・並び・幅・表示名をまとめて決めます").build(w, cx))
            .on_click(cx.listener(|me, _, w, cx| me.toggle_panel(w, cx)));
        let on = self.look_pop.is_some();
        let looks = chip("ll-view")
            .rounded(u(7.))
            .bg(hex(if on { pal::LL_PALE } else { pal::SURFACE }))
            .border_color(hex(if on { pal::H_XFER } else { pal::LINE }))
            .text_color(hex(if on { pal::LL_TEAL_DARK } else { pal::H_META }))
            .text_size(u(fs::SM))
            .font_weight(FontWeight::BOLD)
            .gap(u(7.))
            .hover(|s| s.border_color(hex(pal::H_XFER)))
            .child(line("表の見せ方"))
            .when(z != 1., |d| d.child(super::listlook::size_badge(z)))
            .child(line(if on { "▲" } else { "▼" }).text_size(u(8.)).text_color(hex(pal::MUTED)))
            .tooltip(|w, cx| {
                gpui_component::tooltip::Tooltip::new(
                    "余白・行間・入り切らない字・左に固定する列・大きさ（表の上で Ctrl とホイールでも）を決めます",
                )
                .build(w, cx)
            })
            .on_click(cx.listener(|me, _, w, cx| me.toggle_look(w, cx)));
        let looks = Row::new(div().relative().flex_none()).child(looks, Some("llViewBtn".into())).done().children(self.look_box(cx));
        let slice = self.slicer_btn(chip("ll-slicer"), cx);
        status = status.child(div().flex_1(), None).child(slice, Some("llSlicerBtn".into()));
        if flat {
            // 作業でまとめている間は、段を使わない
            if !self.works_on() {
                status = status.child(self.group_btn(chip("ll-group"), window, cx), None);
            }
            status = status.child(self.mark_btn(chip("ll-mark"), window, cx), None);
        }
        status = status.child(cols, Some("llColBtn".into()));
        if flat {
            status = status.child(looks, None);
        }
        let excel = chip("ll-excel");
        let excel = if flat { self.excel_btn(excel, narrow, cx) } else { self.pivot_excel_btn(excel, narrow, cx) };
        status = status.child(excel, Some("llExcelBtn".into()));

        let pivot = if flat { None } else { Some(self.pivot_box((bw + 2., bh + 2.), window, cx)) };
        let grid = zoomed(z, || {
            // 縦の送り棒の溝はいつも空けておく（件数で列の見える幅が替わらない）
            let gutter = div().absolute().top(u(high)).right_0().bottom_0().w(u(rail + 1.)).rounded_br(u(7.));
            let gutter = gutter.bg(hex(if vm.note.is_empty() && all_h <= bh + 0.5 { pal::SURFACE } else { pal::SURFACE_4 }));
            let mut body = Row::new(div().relative().flex().flex_col());
            // 丸めた角から、下の行の字がのぞかないように白を敷く
            let under = div().absolute().right_0().bottom_0().size(u(rail)).bg(hex(pal::SURFACE));
            if vm.note.is_empty() {
                let content =
                    div().relative().w(u(all_w)).h(u(all_h)).children(self.rows(&vm, part.clone(), sx, window.scale_factor() * z, cx));
                // 道具が行を押せるように、行の左の端（字の手前の、押しても何も起きない所）の置き場を控える
                let marks = probe::deep().then(|| {
                    let mut d = Row::new(div().absolute().top_0().left(u(sx)).w(u(16.)));
                    for (i, _) in &vm.rows {
                        let e = self.group.shape.entry(*i);
                        let (top, end) = (self.rows.top(*i), self.rows.top(i + 1));
                        let at = div().absolute().top(u(top)).w_full().h(u(end - top));
                        d = d.child(at, e.head.is_none().then(|| probe::id("lr", Some(&e.row.to_string()))));
                    }
                    d.done()
                });
                let content = content.children(marks);
                let size = cx.listener(|me, e: &gpui::ScrollEvent, _, cx| {
                    // Ctrl とホイール: 一覧の大きさ（送りはしない）
                    if let (true, gpui::ScrollDelta::Lines(d)) = (e.modifiers.control, e.delta) {
                        cx.stop_propagation();
                        me.step_size(if d.y > 0. { 1 } else { -1 }, cx);
                    }
                });
                let scroller =
                    div().id("ll-grid").w(u(bw)).h(u(bh)).overflow_scroll().track_scroll(&self.scroll).child(content.on_scroll(size));
                body = body
                    .child(self.head_row(&vm, part, sx, window, cx), None)
                    .child(div().relative().child(scroller).children(self.stuck_path(bw - rail, cx)), Some("ll-grid".into()))
                    .child(under, None)
                    .child(gutter, None);
                for b in [self.bar(true, (bh, all_h), cx), self.bar(false, (bw, all_w), cx)].into_iter().flatten() {
                    body = body.child(b, None);
                }
            } else {
                // 当たる行が無くても見出しは残す（何の表を見ているか・並べ替えが分かる）
                if !vm.cols.is_empty() {
                    body = body.child(self.head_row(&vm, part, sx, window, cx), None);
                }
                body = body.child(zoomed(1., || self.note(&vm.note, cx)), None);
            }
            div()
                .w(u(bw + 2. / z))
                .h(u(bh + high + 2. / z))
                .border_1()
                .border_color(hex(pal::LINE))
                .rounded(u(8.))
                .overflow_hidden()
                .text_size(u(13.5))
                .when(self.busy && !self.names.is_empty(), |d| d.opacity(0.55))
                .child(body.done())
        });
        let panel = div()
            .flex_1()
            .min_h_0()
            .w_full()
            .bg(hex(pal::SURFACE))
            .rounded(u(RADIUS))
            .shadow(shadow_sm())
            .px(u(16.))
            .pt(u(12.))
            .children(self.sched_strip(window, cx))
            .children(self.drill_band(cx))
            .child(search)
            .child(status.done())
            .map(|d| match pivot {
                Some(p) => d.child(self.with_slicer(p, (bw + 2., bh + 2.), window, cx)),
                None => d
                    .children(self.mark_band(Self::band_room(size.width.as_f32()), window, cx))
                    .children(self.group_band(Self::band_room(size.width.as_f32()), window, cx))
                    .children(self.card_band(cx))
                    .child({
                        let table = self.with_slicer(grid.into_any_element(), (bw * z + 2., (bh + high) * z + 2.), window, cx);
                        self.with_work(table, (bh + high) * z + 2., window, cx)
                    }),
            });
        div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|me, e: &gpui::KeyDownEvent, w, cx| {
                let key = e.keystroke.key.as_str();
                if key == "escape"
                    && (me.bar_esc(cx)
                        || me.pivot_esc(cx)
                        || me.cond_esc(w, cx)
                        || me.mark_esc(w, cx)
                        || me.slicer_esc(cx)
                        || me.group_esc(cx)
                        || me.card_esc(cx))
                    || me.look_key(key, cx)
                    || key == "escape" && (me.work_esc(cx) || me.head_esc(cx))
                {
                    cx.stop_propagation();
                }
            }))
            .child(self.src_bar(size.width.as_f32(), window, cx))
            .child(div().flex().flex_1().min_h_0().w_full().p(u(GAP)).child(panel))
            .children(self.grip.map(|_| Self::holding(cx)))
            .children(self.head_over(bh * z, cx))
            .children(self.card_boxes(window, cx))
            .children(self.panel_box(window, cx))
            .children(self.head_menu_box(cx))
            .children(self.cond_pop(window, cx))
            .children(self.slicer_over(cx))
            .children(self.group_over(cx))
            .children(self.equip_over(cx))
            .children(self.pivot_over(window, cx))
    }
}

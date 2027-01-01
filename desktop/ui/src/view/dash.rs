//! ダッシュボード（今の画面の dashboard.js の見る形）: 道具の段（ボードを選ぶ札・時刻・引き直す・編集）・絞りの段・パネルの升。
//!
//! 読むもの: /api/dashboards・/api/dashboard/equip-tree・/api/dashboard/sources・/api/ui-state（覚え tpa.dash.v1）と、パネルごとの
//! POST /api/dashboard/query。写している間は 1.5 秒ごと（8 回目から 6 秒）に引き直し、出ているあいだは 1 分ごとに引き直す。
//! 問い合わせに渡すパネルは、組んだパネルに帯のスライサー・この PC の絞り込み・パネルのスライサーの選びを重ねた物（model::slice::Ask）。
//! 段 G2 で絞りの段の札（期間・月送り・設備グループ・すべて・× 外す）を移した（覚えは tpa.dash.v1。memo が控えへ送る）。
//! まだ移していない物（画像に写す・一覧で開く）を押すと、道具の段の知らせにそう言う（何も起きない形にしない）。

use super::listdrill::Drill;
use super::{dfilter as vdf, panel, pop as vpop};

mod boardedit;
mod compose;
mod de_size;
mod design;
mod dnd;
mod drill;
mod edit;
mod esplit;
mod fcalc;
mod filter;
mod flow;
mod fmttab;
mod klay;
mod linkedit;
mod lots;
pub(in crate::view) mod pcalc;
mod pmenu;
mod stops;
pub use stops::{install, OwnTab};
mod tips;
mod vfpop;
mod win;
use crate::api::{api, q, Res};
use crate::model::dash::equip_groups;
use crate::model::pop::{self as mpop, Kind};
use crate::model::screen::{self, DashIn};
use crate::model::slice::{self, Act};
use crate::model::{boards, grid, menu};
use crate::probe::{self, Row};
use crate::shot::{self, Ask, To};
use crate::theme::{fs, pal, u, HEADER_H};
use crate::view::dnd::Host as _;
use crate::widgets::{btn, chip, hex, icon, icon_btn, line, shadow_sm, text_w, Icon, Zoomed};
pub use drill::DdAct;
use gpui::prelude::*;
use gpui::{
    anchored, deferred, div, point, px, Anchor, AnyElement, Bounds, Context, Entity, FocusHandle, FontWeight, MouseButton, Pixels,
    SharedString, Subscription, Task, Window,
};
use gpui_component::input::{InputEvent, InputState};
pub use lots::Area;
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

/// 写している間の引き直しの間（dashboard.js の RETRY_MS）と、出ているあいだの引き直しの間（POLL_MS）。
const RETRY: Duration = Duration::from_millis(1500);
const POLL: Duration = Duration::from_secs(60);

/// 明細の元の行を、品質の一覧で開く（画面の根が受ける）。
pub struct OpenList(pub Drill);

impl gpui::EventEmitter<OpenList> for Dashboard {}
impl gpui::EventEmitter<Ask> for Dashboard {}

pub struct Dashboard {
    pub(crate) input: DashIn,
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
    /// いま描いているグリッドの箱と段の数（右クリックした升を出す）
    grid: Option<(grid::Rect, u32)>,
    /// 面の中の打つ欄（暦の「から・まで」・セットの名前）
    fields: Fields,
    /// パネルを絞る面の変更を効かせるのを待つ仕事（続けて変えたら最後の 1 回だけ効かせる。dash/filter.rs の df_emit）
    df_wait: Option<Task<()>>,
    /// 明細の窓（dash/drill.rs）: 開いている選ぶ欄の名前・行の表の高さ（前の描画で測った）・Esc を受ける所・横の送り棒を引いている
    /// ・行の表の置き場（描いた時の物。端の札の送り先・ホイール・送り棒）・初めての知らせを待っている・
    /// 右クリックで押した数（メニューの「この数の明細を見る」）
    dd_pick: Option<String>,
    dd_area: Rc<Cell<f32>>,
    dd_focus: FocusHandle,
    /// 組んでいるパネルの縮め（組んでいなければ 1。指の所を図の座標に戻す）
    comp_zoom: f32,
    dd_drag: bool,
    /// 明細の窓で 1 回目に押した物の名前（ダブルクリックは 2 回とも同じ物を押したときだけ。窓を開いた押下の続きを拾わない）
    dd_click1: Option<SharedString>,
    dd_geo: Rc<RefCell<super::drill::Geo>>,
    hint_queued: bool,
    menu_dr: Option<(String, panel::Dr)>,
    /// 右クリックしたパネル（編集に入ると、このパネルを選んだ形で始まる）
    touched: String,
    /// 右クリックした所（窓の座標。グリッドのメニューの「ここにパネルを足す」）
    menu_x_y: (f32, f32),
    /// 編集（dash/edit.rs）: 段の数の選ぶ欄が開いている・保存している・引き始めた所・キーを受ける所
    rows_open: bool,
    saving: bool,
    drag_at: Option<edit::DragAt>,
    ed_focus: FocusHandle,
    /// Tab で来る所の焦点（パネル・押せる物の名前。名前が空ならパネル）
    stops: RefCell<std::collections::HashMap<(String, String), FocusHandle>>,
    /// 面を開いた操作（閉じたら焦点をここへ戻す）
    opener: Option<(String, String)>,
    /// 組む所の境の焦点（0: カラムの欄と右の境・1: 左の縁）と、引いている所
    grip_focus: [FocusHandle; 2],
    de_sizing: Option<de_size::Sizing>,
    /// 描く時に焦点がある境（grip_focus と同じ並び）
    grip_on: [bool; 2],
    /// 札を引いて置く（dash/dnd.rs）: 引いている物・引いた後の押下を 1 回止める・キーボードで選んでいる札
    dnd: crate::view::dnd::State,
    /// 設備の並びの ⋮⋮ を引いている物（dash/esplit.rs）
    eo_drag: Option<crate::model::esplit::EoDrag>,
    /// 縦に並べる型のグリッドを送れる分と、見える箱（描くたびに見せる値から写す。ホイールで送る分を収める・引いている間に端で送る）
    flow_max: f32,
    flow_view: Option<grid::Rect>,
    /// 引いている間の指の所（窓の座標）と、端で送り続ける係（今の画面の edgeScroll の requestAnimationFrame）
    drag_pt: (f32, f32),
    edge_task: Option<Task<()>>,
    /// 組む所（dash/compose.rs）: 打つ欄を次に描くときに組みの字にそろえる（開いた所には窓が無い）
    /// 次に並べるときに、③ 形の節が見える所へ送る（段の並びが替わる操作の後）
    de_to_form: bool,
    de_resync: bool,
    /// 割る数・基準の数の面（Esc で閉じる）と、値の計算の欄の読めない式を知らせるまでの待ち（打っている途中は責めない）
    pc_focus: FocusHandle,
    pc_wait: Option<Task<()>>,
    /// 合わせるデータの欄に打った字を当てるまでの待ち（欄の番号と待つ仕事）
    lc_wait: Option<(usize, gpui::Task<()>)>,
    /// 割る数・基準の数の面の並びの送り（作った数を作ったら、その行まで送る）
    pc_scroll: gpui::ScrollHandle,
    /// ロットの流れ（dash/lots.rs）のパネルごとの物: 図と工程表の送った所・探す欄（最後に入れた字）・キーを受ける所・描いた物の置き場
    lot_scroll: std::collections::HashMap<String, (gpui::ScrollHandle, gpui::ScrollHandle)>,
    lot_find: std::collections::HashMap<String, (Entity<InputState>, String, Subscription)>,
    lot_focus: std::collections::HashMap<String, FocusHandle>,
    lot_drawn: std::collections::HashMap<String, Rc<crate::model::lotflow::hit::Hits>>,
    /// ロットを押した所（窓の座標）。指が動くまで説明を出さない
    lot_still: Option<(f32, f32)>,
    /// 目盛りをなぞっている所と、なぞった直後か（離しを選びにしない）
    lot_sweep: Option<lots::Sweep>,
    lot_dragged: bool,
    /// Esc で閉じた面を開いた札（割る数の札は Some(値の番号)・足す札は None）。次に何かを押すまで焦点の輪を描く（今の画面の焦点の戻り）
    pc_back: Option<Option<usize>>,
    /// 組む所の選ぶ欄の幅（見せる値の sel_w を描くたびに写す）
    de_sel_w: std::collections::BTreeMap<String, f32>,
    /// 組む所の右の欄の送り（節ごとの塊の位置から、いまいる節の見出しを上に貼る〈今の画面の .de-step の sticky〉。すべての形を開いたら ③ まで送る）
    de_scroll: gpui::ScrollHandle,
    /// 右の欄の塊ごとの節の番号（v.steps の添え字。前に描いた並び。見出しの無い塊は None）
    de_secs: Vec<Option<usize>>,
}

/// 面の中の打つ欄（共通の部品 widgets::text_field で描く。値は InputState が持ち、打つたびに on_field が受ける）。
pub struct Fields {
    pub from: Entity<InputState>,
    pub to: Entity<InputState>,
    pub name: Entity<InputState>,
    /// パネルを絞る面: 値を検索・条件の値（2 つまで）・期間の数
    pub search: Entity<InputState>,
    pub cv: [Entity<InputState>; 2],
    pub pn: Entity<InputState>,
    /// 明細の窓: 列を探す
    pub fq: Entity<InputState>,
    /// パネルの題（右クリックの「題を変える…」）
    pub title: Entity<InputState>,
    /// 組む所: 題・カラムの検索・期間の数・上位・日付で決めるのから／まで
    pub de: compose::DeFields,
    /// 自分の色を選ぶ面（デザインのタブの色の組。10 色まで: model::look::CUSTOM_MAX）
    pub own: Vec<Entity<gpui_component::color_picker::ColorPickerState>>,
    /// 数の字の色を選ぶ面（書式のタブの配置と字）
    pub ncolor: Entity<gpui_component::color_picker::ColorPickerState>,
    /// 系列の色を選ぶ面（書式のタブの「系列」。model::fmttab::SER_MAX まで）
    pub scol: Vec<Entity<gpui_component::color_picker::ColorPickerState>>,
    /// いま入っている欄（描く前に dash の render が決める。欄の印〈widgets::focus_ring〉に使う）
    pub focused: Option<gpui::EntityId>,
    _subs: Vec<Subscription>,
}

impl Fields {
    fn all(&self) -> [&Entity<InputState>; 8] {
        [&self.from, &self.to, &self.name, &self.search, &self.cv[0], &self.cv[1], &self.pn, &self.fq]
    }

    /// この欄に入っているか（打つ欄の印を描くか）。
    pub fn ring(&self, st: &Entity<InputState>) -> bool {
        self.focused == Some(st.entity_id())
    }
}

/// どの打つ欄か（on_field へ渡す）。
#[derive(Clone, Copy, Debug, PartialEq)]
enum Field {
    From,
    To,
    Name,
    Search,
    Cv(usize),
    Pn,
    Fq,
    Title,
    /// 組む所の打つ欄（DeFields の並び）
    De(usize),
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
    /// パネルを絞る面の中で押した物
    Df(vdf::DfAct),
    /// 稼働のガントの横の範囲を決める面の中で押した物（名前）
    Win(String),
    /// セットとして保存の面: 置き場（data-db-setscope）・★（#dbSetStd）・保存（data-db-dosetsave）
    SaveScope(String),
    SaveStd(bool),
    SaveSet,
    /// 名前を付けて保存（段 G2c）: 保存（data-db-dosave）・負ける★を外す印（#dbUnstar。true は外さない）
    SaveAsGo,
    KeepStar(bool),
    /// 題を変える面の「題を変える」
    TitleGo,
    /// ダッシュボードを選ぶ面の押せる物（名前は今の画面の data-* の印: db-open=<id>・db-set=<id>・db-std・db-remove など）
    Key(String),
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
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let a = api(cx);
        let tasks = [
            a.get(cx, "/api/dashboards", String::new()),
            a.get(cx, "/api/dashboard/equip-tree", String::new()),
            a.get(cx, "/api/dashboard/sources", String::new()),
            a.get(cx, "/api/ui-state", String::new()),
            a.get(cx, "/api/dashboard-sets", String::new()),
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
                me.input.sets = it.next().and_then(Result::ok);
                me.refresh(true, cx);
                me.hint_later(cx);
            });
        })
        .detach();
        let poll = cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(POLL).await;
            if this.update(cx, |me, cx| me.refresh(true, cx)).is_err() {
                break;
            }
        });
        let fields = Self::fields(window, cx);
        Self {
            fields,
            input: DashIn::default(),
            tries: Default::default(),
            keys: Default::default(),
            msg: None,
            msg_task: None,
            seq: 0,
            _poll: Some(poll),
            pop_at: None,
            focus: cx.focus_handle(),
            grid: None,
            df_wait: None,
            dd_pick: None,
            dd_area: Rc::new(Cell::new(0.)),
            dd_focus: cx.focus_handle(),
            comp_zoom: 1.,
            dd_drag: false,
            dd_click1: None,
            dd_geo: Default::default(),
            hint_queued: false,
            menu_dr: None,
            touched: String::new(),
            menu_x_y: (0., 0.),
            rows_open: false,
            saving: false,
            drag_at: None,
            ed_focus: cx.focus_handle(),
            stops: RefCell::default(),
            opener: None,
            grip_focus: [cx.focus_handle(), cx.focus_handle()],
            de_sizing: None,
            grip_on: [false; 2],
            dnd: Default::default(),
            eo_drag: None,
            flow_max: 0.,
            flow_view: None,
            drag_pt: (0., 0.),
            edge_task: None,
            de_to_form: false,
            de_resync: false,
            pc_focus: cx.focus_handle(),
            pc_wait: None,
            lc_wait: None,
            pc_scroll: gpui::ScrollHandle::new(),
            lot_scroll: Default::default(),
            lot_find: Default::default(),
            lot_focus: Default::default(),
            lot_drawn: Default::default(),
            lot_still: None,
            lot_sweep: None,
            lot_dragged: false,
            pc_back: None,
            de_sel_w: Default::default(),
            de_scroll: gpui::ScrollHandle::new(),
            de_secs: Vec::new(),
        }
    }

    /// 打つ欄を作り、打つたび（Change）と Enter（PressEnter）を on_field へつなぐ。
    fn fields(window: &mut Window, cx: &mut Context<Self>) -> Fields {
        let mut subs = Vec::new();
        let mut make = |f: Field, window: &mut Window, cx: &mut Context<Self>| {
            // セットの名前は 40 字まで（今の画面の maxlength="40"）
            let st = cx.new(|cx| match f {
                Field::Name => InputState::new(window, cx).validate(|t, _| t.chars().count() <= 40),
                // 空のときの案内（今の画面の type=date の「年/月/日」・値を検索の placeholder）
                Field::From | Field::To => InputState::new(window, cx).placeholder("年/月/日"),
                Field::Search => InputState::new(window, cx).placeholder("値を検索（* ? も）"),
                // 期間の数は数字だけ（今の画面の type=number）
                Field::Pn => InputState::new(window, cx).validate(|t, _| t.chars().all(|c| c.is_ascii_digit())),
                Field::Cv(_) => InputState::new(window, cx),
                Field::Fq => InputState::new(window, cx).placeholder("列を探す"),
                // 組む所: 題は 60 字まで（今の画面の maxlength="60"）・期間の数と上位は数字だけ・日付は年/月/日
                Field::Title | Field::De(0) => InputState::new(window, cx).validate(|t, _| t.chars().count() <= 60),
                Field::De(1) => InputState::new(window, cx).placeholder("カラムを検索"),
                Field::De(2) | Field::De(3) => InputState::new(window, cx).validate(|t, _| t.chars().all(|c| c.is_ascii_digit())),
                Field::De(4 | 5) => InputState::new(window, cx).placeholder("年/月/日"),
                // 値の計算（.pc-in: 60 字まで）・単位（.pc-uin: 12 字まで。空の案内は段がいまの単位を描く）・p%点の p（1〜99 の数字）・
                // Cpk の規格（数の字: 符号・小数点・指数）・作った数の名前（16 字）・式（60 字）・単位（6 字）
                Field::De(i) if i < compose::DE_UNIT => {
                    InputState::new(window, cx).placeholder("例: ÷1000").validate(|t, _| t.chars().count() <= 60)
                }
                Field::De(i) if i < compose::DE_P => InputState::new(window, cx).validate(|t, _| t.chars().count() <= 12),
                Field::De(i) if i < compose::DE_LSL => {
                    InputState::new(window, cx).validate(|t, _| t.len() <= 2 && t.chars().all(|c| c.is_ascii_digit()))
                }
                Field::De(i) if i < compose::DE_OWN => InputState::new(window, cx)
                    .validate(|t, _| t.len() <= 24 && t.chars().all(|c| c.is_ascii_digit() || ".-+eE".contains(c))),
                Field::De(36) => InputState::new(window, cx).placeholder("例: 換算稼働日").validate(|t, _| t.chars().count() <= 16),
                Field::De(37) => {
                    InputState::new(window, cx).placeholder("例: [稼働直]÷[1日の直数]").validate(|t, _| t.chars().count() <= 60)
                }
                // 数字の目標（今の画面の type=number・placeholder「例 30」）
                Field::De(compose::DE_TARGET) => InputState::new(window, cx)
                    .placeholder("例 30")
                    .validate(|t, _| t.len() <= 24 && t.chars().all(|c| c.is_ascii_digit() || ".-+eE".contains(c))),
                // 書式のタブ: 前・後ろの字（12 字）・書式コード（160 字）・数字の単位（12 字。空は出さない）
                Field::De(compose::DE_NPRE) => InputState::new(window, cx).validate(|t, _| t.chars().count() <= 12),
                Field::De(compose::DE_NSUF) => {
                    InputState::new(window, cx).placeholder("例: 本・kg・件").validate(|t, _| t.chars().count() <= 12)
                }
                Field::De(compose::DE_NCODE) => {
                    InputState::new(window, cx).placeholder("例: #,##0\"本\";[赤]\"▲\"#,##0").validate(|t, _| t.chars().count() <= 160)
                }
                Field::De(compose::DE_UTEXT) => {
                    InputState::new(window, cx).placeholder("（出さない）").validate(|t, _| t.chars().count() <= 12)
                }
                // グラフの縦軸（今の画面の type=number・placeholder「自動」）と基準線の値（type=number）・名前（maxlength 20）
                Field::De(i) if (compose::DE_YMIN..compose::DE_REFL).contains(&i) => {
                    let st = InputState::new(window, cx)
                        .validate(|t, _| t.len() <= 24 && t.chars().all(|c| c.is_ascii_digit() || ".-+eE".contains(c)));
                    if i < compose::DE_REFV {
                        st.placeholder("自動")
                    } else {
                        st
                    }
                }
                Field::De(i) if (compose::DE_REFL..compose::DE_EGNAME).contains(&i) => InputState::new(window, cx)
                    .placeholder("名前（目標・上限など）")
                    .validate(|t, _| t.chars().count() <= crate::model::fmttab::REF_LABEL_MAX),
                // 設備の欄: 合算した設備の名前・このパネルで作るグループの名前（40 字）
                Field::De(compose::DE_EGNAME) => InputState::new(window, cx)
                    .placeholder("選んだ設備の計")
                    .validate(|t, _| t.chars().count() <= crate::model::esplit::NAME_MAX),
                // ABC の係数の期間（数・から・まで）と段の線（累積構成比 %）
                Field::De(compose::DE_RN) => {
                    InputState::new(window, cx).validate(|t, _| t.len() <= 4 && t.chars().all(|c| c.is_ascii_digit()))
                }
                Field::De(compose::DE_RFROM | compose::DE_RTO) => InputState::new(window, cx).placeholder("年-月-日"),
                Field::De(i) if (compose::DE_LIM..compose::DE_CNAME).contains(&i) => InputState::new(window, cx)
                    .validate(|t, _| t.len() <= 8 && t.chars().all(|c| c.is_ascii_digit() || ".-+eE".contains(c))),
                Field::De(i) if (compose::DE_EGG..compose::DE_RN).contains(&i) => InputState::new(window, cx)
                    .placeholder(format!("グループ {}", i - compose::DE_EGG + 1))
                    .validate(|t, _| t.chars().count() <= crate::model::esplit::NAME_MAX),
                // このパネルだけの列: 名前（60 字）・式・部品の値・区切り・数（空のときの案内は描く側が重ねる）
                Field::De(compose::DE_CNAME) => InputState::new(window, cx)
                    .placeholder(crate::model::fcalc::EG.0)
                    .validate(|t, _| t.chars().count() <= crate::model::fcalc::NAME_MAX),
                Field::De(compose::DE_CEXPR) => InputState::new(window, cx).placeholder(crate::model::fcalc::EG.1),
                Field::De(compose::DE_FBCOUNT | compose::DE_FBSTART) => {
                    InputState::new(window, cx).validate(|t, _| t.len() <= 4 && t.chars().all(|c| c.is_ascii_digit()))
                }
                // 合わせるデータの名前・計算の名前（40 字）・式（120 字）・単位（8 字）
                Field::De(compose::DE_STITLE) => {
                    InputState::new(window, cx).validate(|t, _| t.chars().count() <= crate::model::linkedit::NAME_MAX)
                }
                // 合わせた表のまとまり: 見出し（40 字。空の案内は自動の名前）と、信号のしきい値（数の字）
                Field::De(compose::DE_GTITLE) => {
                    InputState::new(window, cx).validate(|t, _| t.chars().count() <= crate::model::boardedit::TITLE_MAX)
                }
                Field::De(i) if i > compose::DE_GTITLE => InputState::new(window, cx)
                    .validate(|t, _| t.len() <= 24 && t.chars().all(|c| c.is_ascii_digit() || ".-+eE".contains(c))),
                Field::De(i) if i >= compose::DE_LCUNIT => {
                    InputState::new(window, cx).placeholder("なし").validate(|t, _| t.chars().count() <= crate::model::linkedit::UNIT_MAX)
                }
                Field::De(i) if i >= compose::DE_LCTEXT => {
                    InputState::new(window, cx).placeholder("① ÷ ②").validate(|t, _| t.chars().count() <= crate::model::linkedit::TEXT_MAX)
                }
                Field::De(i) if i >= compose::DE_LCNAME => InputState::new(window, cx)
                    .placeholder("計算の名前")
                    .validate(|t, _| t.chars().count() <= crate::model::linkedit::NAME_MAX),
                Field::De(i) if i >= compose::DE_FBV => InputState::new(window, cx),
                Field::De(_) => InputState::new(window, cx).placeholder("例: 日・%").validate(|t, _| t.chars().count() <= 6),
            });
            subs.push(cx.subscribe_in(&st, window, move |me, _, ev: &InputEvent, window, cx| match ev {
                InputEvent::Change => me.on_field(f, false, window, cx),
                InputEvent::PressEnter { .. } => {
                    me.on_field(f, true, window, cx);
                    me.tidy_count(f, window, cx);
                }
                // 出た: 値の計算の単位・p・規格は出たときに当てる（今の画面の change）
                InputEvent::Blur => {
                    me.tidy_count(f, window, cx);
                    if let Field::De(i) = f {
                        if i >= compose::DE_GTITLE {
                            me.board_sync(window, cx);
                        } else if i >= compose::DE_STITLE {
                            me.lc_flush(window, cx);
                            me.link_sync(window, cx);
                        } else if (compose::DE_LIM..compose::DE_CNAME).contains(&i) {
                            me.lim_field(i - compose::DE_LIM, window, cx);
                        } else {
                            me.pc_blur(i, window, cx);
                        }
                    }
                    cx.notify()
                }
                // 入った・出たで欄の印を描き直す
                InputEvent::Focus => cx.notify(),
            }));
            st
        };
        let from = make(Field::From, window, cx);
        let to = make(Field::To, window, cx);
        let name = make(Field::Name, window, cx);
        let search = make(Field::Search, window, cx);
        let cv = [make(Field::Cv(0), window, cx), make(Field::Cv(1), window, cx)];
        let pn = make(Field::Pn, window, cx);
        let fq = make(Field::Fq, window, cx);
        let title = make(Field::Title, window, cx);
        let de = compose::DeFields::from_vec((0..compose::DE_N).map(|i| make(Field::De(i), window, cx)).collect());
        // 自分の色を選ぶ面: 選んで決めた色を、その番号の色に当てる（今の画面の input type=color の change）
        let own = (0..crate::model::look::CUSTOM_MAX)
            .map(|i| {
                let st = cx.new(|cx| gpui_component::color_picker::ColorPickerState::new(window, cx));
                subs.push(cx.subscribe_in(&st, window, move |me, _, ev: &gpui_component::color_picker::ColorPickerEvent, window, cx| {
                    if let gpui_component::color_picker::ColorPickerEvent::Change(Some(c)) = ev {
                        me.de_act(compose::DeAct::PalC(i, picked(c)), window, cx);
                    }
                }));
                st
            })
            .collect();
        let ncolor = cx.new(|cx| gpui_component::color_picker::ColorPickerState::new(window, cx));
        subs.push(cx.subscribe_in(&ncolor, window, move |me, _, ev: &gpui_component::color_picker::ColorPickerEvent, window, cx| {
            if let gpui_component::color_picker::ColorPickerEvent::Change(Some(c)) = ev {
                me.de_act(compose::DeAct::Fmt("ncolor", crate::model::look::hex_text(picked(c))), window, cx);
            }
        }));
        // 系列の色を選ぶ面（書式のタブの「系列」。12 系列まで）: 選んだ色を、いまの答えの i 番目の系列の名の色に当てる（今の画面の data-de-scol）
        let scol = (0..crate::model::fmttab::SER_MAX)
            .map(|i| {
                let st = cx.new(|cx| gpui_component::color_picker::ColorPickerState::new(window, cx));
                subs.push(cx.subscribe_in(&st, window, move |me, _, ev: &gpui_component::color_picker::ColorPickerEvent, window, cx| {
                    if let gpui_component::color_picker::ColorPickerEvent::Change(Some(c)) = ev {
                        me.de_act(compose::DeAct::SerC(i, picked(c)), window, cx);
                    }
                }));
                st
            })
            .collect();
        Fields { from, to, name, search, cv, pn, fq, title, de, own, ncolor, scol, focused: None, _subs: subs }
    }

    /// 打つ欄が変わった（enter は Enter を押した）。暦は 2026-10-01 か 2026/10/01 の形で、打っている間は月と日が 2 桁そろった時に、
    /// Enter では 1 桁でも効かせる（今の画面の type=date の onchange: から は覚えるだけ・まで は から とそろえば期間にする）。
    fn on_field(&mut self, f: Field, enter: bool, window: &mut Window, cx: &mut Context<Self>) {
        match f {
            Field::Search | Field::Cv(_) | Field::Pn => self.df_field(f, window, cx),
            Field::Fq => self.dd_fq(cx),
            Field::Title if enter => self.pop_act(PopAct::TitleGo, window, cx),
            Field::De(i) if (compose::DE_EXPR..compose::DE_TARGET).contains(&i) => self.pc_field(i, enter, window, cx),
            Field::De(i) if i >= compose::DE_GTITLE => self.board_field(i, cx),
            Field::De(i) if i >= compose::DE_STITLE => self.link_field(i, enter, window, cx),
            Field::De(i) if i >= compose::DE_CNAME => self.calc_field(i, enter, window, cx),
            Field::De(i) if (compose::DE_LIM..compose::DE_CNAME).contains(&i) => {
                if enter {
                    self.lim_field(i - compose::DE_LIM, window, cx);
                }
            }
            Field::De(i) => self.de_field(i, window, cx),
            Field::Name => {
                self.input.save.name = self.fields.name.read(cx).value().to_string();
                if enter {
                    let go = if self.input.pop == Some(Kind::SaveAs) { PopAct::SaveAsGo } else { PopAct::SaveSet };
                    self.pop_act(go, window, cx);
                }
            }
            Field::From | Field::To if self.input.pop == Some(Kind::Win) => self.win_typed((None, None), window, cx),
            Field::From | Field::To if self.input.pop == Some(Kind::Date) => {
                let (a, b) = (self.fields.from.read(cx).value().to_string(), self.fields.to.read(cx).value().to_string());
                let (cal, per) = mpop::cal_typed(&self.input.cal, &a, &b, f == Field::To, !enter);
                self.input.cal = cal;
                if let Some(per) = per {
                    let (_, _, _, sl) = self.here();
                    let mut x = if sl.is_object() { sl } else { json!({}) };
                    x["period"] = per.clone();
                    self.close_pop(cx);
                    self.put_slice(x, cx);
                    self.say(&mpop::range_say(&per), cx);
                }
                cx.notify();
            }
            _ => {}
        }
    }

    /// 暦の打つ欄を暦の値にそろえる（今の画面は暦を描き直すたびに type=date の value を書き直す: 開いた時・日を押した時・月送り）。
    fn sync_cal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (_, _, _, sl) = self.here();
        let c = mpop::cal_pop(&self.input.cal, &sl["period"], &screen::today(&self.input));
        let (from, to) = (self.fields.from.clone(), self.fields.to.clone());
        Self::set_field(&from, &c.from.replace('-', "/"), window, cx);
        Self::set_field(&to, &c.to.replace('-', "/"), window, cx);
    }

    /// 打つ欄の今の字（から・まで・セットの名前・値を検索・条件の値 2 つ・期間の数・列を探す、続けて組む所の題・カラムの検索・期間の数・
    /// 上位・から・まで、いちばん後ろにパネルの題。突き合わせが読む）。
    pub fn typed(&self, cx: &gpui::App) -> Vec<String> {
        let f = &self.fields;
        f.all().into_iter().chain(f.de.all()).chain([&f.title]).map(|f| f.read(cx).value().to_string()).collect()
    }

    /// 数の欄（期間の n・上位）を出た・Enter を押したとき、欄の字を当てた数にそろえる（上限を超えた 99 が欄に残り、使う数の 10 と食い違った）。
    fn tidy_count(&mut self, f: Field, window: &mut Window, cx: &mut Context<Self>) {
        let n = |pr: &Value| pr.is_object().then(|| crate::model::dfilter::period_n(pr));
        let c = self.input.edit.as_ref().and_then(|e| e.compose.as_ref());
        let (st, v) = match f {
            Field::Pn => (&self.fields.pn, self.input.filter.as_ref().and_then(|x| n(&x.q["period"]))),
            Field::De(2) => (&self.fields.de.pn, c.and_then(|c| n(&c.t()["period"]))),
            Field::De(3) => (&self.fields.de.top, c.map(|c| c.p["top"].as_i64().unwrap_or(0))),
            Field::De(compose::DE_RN) => (&self.fields.de.rn, c.and_then(|c| n(&c.p["ops"]["refPeriod"]))),
            _ => return,
        };
        let (st, Some(v)) = (st.clone(), v.map(|v| v.to_string())) else { return };
        if st.read(cx).value() != v.as_str() {
            Self::set_field(&st, &v, window, cx);
        }
    }

    /// 打つ欄に値を入れる（打った知らせは出さない）。
    fn set_field(st: &Entity<InputState>, v: &str, window: &mut Window, cx: &mut Context<Self>) {
        let v = v.to_string();
        st.update(cx, |s, cx| s.set_value(v, window, cx));
    }

    /// いま開いているダッシュボードのパネルの組み。
    fn panels(&self) -> Vec<Value> {
        let cur = screen::current(&self.input).0;
        screen::body(&self.input, cur)["panels"].as_array().cloned().unwrap_or_default()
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
        let body = screen::body(&self.input, cur).clone();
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
        self.input.menu = None;
        self.input.confirm.clear();
        if k == Kind::Date {
            // 打つ欄は今の画面の type=date の見え方（2026/10/01）にする
            let (_, _, _, sl) = self.here();
            let today = screen::today(&self.input);
            self.input.cal = mpop::cal_open(&sl["period"], &today);
            self.sync_cal(window, cx);
        }
        if k == Kind::SetSave || k == Kind::SaveAs {
            let (list, sets) = (self.list(), self.sets());
            let (cur, memo) = screen::current(&self.input);
            self.input.save = if k == Kind::SaveAs {
                boards::save_as_open(&list, cur)
            } else {
                boards::save_open(&list, &sets, boards::set_id(&memo, &sets).as_deref())
            };
            Self::set_field(&self.fields.name.clone(), &self.input.save.name.clone(), window, cx);
            // 今の画面と同じく、開いたら名前の欄に入り、字を全部選んだ形にする（そのまま打てば名前が替わる）
            self.fields.name.update(cx, |s, cx| {
                s.focus(window, cx);
                s.select_all(window, cx);
            });
        } else {
            window.focus(&self.focus, cx);
        }
        cx.notify();
    }

    /// 面の中で押した物。
    pub fn pop_act(&mut self, a: PopAct, window: &mut Window, cx: &mut Context<Self>) {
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
                } else {
                    self.sync_cal(window, cx);
                }
                cx.notify();
            }
            PopAct::Month(n) => {
                self.input.cal = mpop::cal_move(&self.input.cal, n);
                self.sync_cal(window, cx);
                cx.notify();
            }
            PopAct::DateClear => {
                self.close_pop(cx);
                self.put_slice(with("period", Value::Null), cx);
                self.say("日付を外しました", cx);
            }
            // 編集のときは組みに書く（保存すると全員）。見ているときはこの PC の覚えに
            PopAct::On(on) if self.input.edit.is_some() => self.edit_bar(json!({ "off": !on }), cx),
            PopAct::Part(k, on) if self.input.edit.is_some() => {
                let cur = mpop::bar_parts(&mpop::bar_cfg(&memo, &id, &body, true));
                self.edit_bar(json!({ "parts": mpop::toggle_part(&cur, &k, on) }), cx);
            }
            PopAct::On(on) => self.remember(bar(json!({ "off": !on })), cx),
            PopAct::Part(k, on) => {
                let cur = mpop::bar_parts(&mpop::bar_cfg(&memo, &id, &body, false));
                self.remember(bar(json!({ "parts": mpop::toggle_part(&cur, &k, on) })), cx);
            }
            PopAct::SaveAsGo | PopAct::KeepStar(_) => self.save_as_act(&a, cx),
            PopAct::Key(k) => self.board_key(&k, window, cx),
            PopAct::SaveScope(k) => {
                self.input.save.scope = k;
                cx.notify();
            }
            PopAct::SaveStd(on) => {
                self.input.save.std = on;
                cx.notify();
            }
            PopAct::SaveSet => self.save_set(cx),
            PopAct::Df(a) => self.df_act(a, window, cx),
            PopAct::Win(k) => self.win_pop(&k, window, cx),
            PopAct::AddPanel => {
                self.close_pop(cx);
                self.add_slicer_panel(cx);
            }
            PopAct::TitleGo => self.title_go(cx),
        }
    }

    /// 編集中に変えた所があれば、知らせて true（ほかの物を開かない）。
    fn edit_dirty(&mut self, msg: &str, cx: &mut Context<Self>) -> bool {
        let dirty = self.input.edit.as_ref().is_some_and(crate::model::edit::Edit::dirty);
        if dirty {
            self.say(msg, cx);
        }
        dirty
    }

    /// 帯の設定を組みに書く（編集のとき。今の画面の setBarCfg の編集の枝）。
    fn edit_bar(&mut self, patch: Value, cx: &mut Context<Self>) {
        if let Some(e) = self.input.edit.as_mut() {
            e.commit(|l| mpop::put_layout_bar(l, &patch));
        }
        self.refresh(false, cx);
    }

    fn close_pop(&mut self, cx: &mut Context<Self>) {
        // 閉じる前の最後の変更も効かせる（今の画面の close: 待っている emit をすぐ流す）
        self.df_flush_now(cx);
        self.input.pop = None;
        self.input.vfp = None;
        self.input.win = None;
        self.input.lot_face = None;
        self.pop_at = None;
        self.input.confirm.clear();
        cx.notify();
    }

    fn list(&self) -> Value {
        self.input.list.clone().unwrap_or(Value::Null)
    }

    fn sets(&self) -> Value {
        self.input.sets.clone().unwrap_or(Value::Null)
    }

    /// 覚えの 1 つの鍵を替える（今の画面の remember({k: v})）。
    fn memo_put(&mut self, k: &str, v: Value, cx: &mut Context<Self>) {
        let (_, memo, _, _) = self.here();
        let mut m = if memo.is_object() { memo } else { json!({}) };
        m[k] = v;
        let ui = self.input.ui_state.get_or_insert_with(|| json!({"keys": {}, "rev": 0}));
        crate::memo::set(cx, ui, "tpa.dash.v1", &m);
    }

    /// ダッシュボードを開く（今の画面の open: 見つからなければ★の物・一覧の最後。覚え〈id〉に書き、全部を引き直す）。
    fn open(&mut self, id: &str, cx: &mut Context<Self>) {
        self.input.drill = None;
        self.input.edit = None;
        self.drag_at = None;
        self.input.flat.clear();
        self.input.scroll = 0.;
        let list = self.list();
        let std = boards::id_text(&list["standardId"]);
        let it =
            boards::by_id(&list, id).or_else(|| boards::by_id(&list, &std)).or_else(|| list["items"].as_array().and_then(|a| a.last()));
        if let Some(it) = it {
            self.memo_put("id", it["id"].clone(), cx);
        }
        self.tries.clear();
        self.refresh(true, cx);
    }

    /// セットを替える（今の画面の useSet: "" はセットを使わない。いまの物がセットの外なら、セットの 1 枚目を開く）。
    fn use_set(&mut self, id: &str, cx: &mut Context<Self>) {
        self.memo_put("set", json!(id), cx);
        let (list, sets) = (self.list(), self.sets());
        let (cur, memo) = screen::current(&self.input);
        let set = boards::set_id(&memo, &sets);
        let ds = boards::set_dash(&list, boards::cur_set(&sets, set.as_deref()));
        let cid = cur.map(crate::model::dash::id_of).unwrap_or_default();
        match ds.first() {
            Some(first) if !ds.iter().any(|x| crate::model::dash::id_of(x) == cid) => {
                let first = crate::model::dash::id_of(first);
                self.open(&first, cx);
            }
            _ => cx.notify(),
        }
    }

    /// 書き込み（答えが来たら then）。
    fn write(
        &mut self,
        method: &str,
        path: String,
        query: String,
        body: Value,
        then: impl FnOnce(&mut Self, Res<Value>, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        let t = api(cx).send(cx, method, &path, query, body);
        cx.spawn(async move |this, cx| {
            let r = t.await;
            let _ = this.update(cx, |me, cx| then(me, r, cx));
        })
        .detach();
    }

    /// 一覧とセットを読み直す（今の画面の loadList・loadSets）。
    fn reload(&mut self, then: impl FnOnce(&mut Self, &mut Context<Self>) + 'static, cx: &mut Context<Self>) {
        let a = api(cx);
        let (l, s) = (a.get(cx, "/api/dashboards", String::new()), a.get(cx, "/api/dashboard-sets", String::new()));
        cx.spawn(async move |this, cx| {
            let (l, s) = (l.await, s.await);
            let _ = this.update(cx, |me, cx| {
                if let Ok(l) = l {
                    me.input.list = Some(l);
                }
                if let Ok(s) = s {
                    me.input.sets = Some(s);
                }
                then(me, cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// 「セットとして保存…」の保存（今の画面の data-db-dosetsave: 名前が空なら知らせて止める・保存したらそのセットに替えて閉じる）。
    fn save_set(&mut self, cx: &mut Context<Self>) {
        let name = self.input.save.name.trim().to_string();
        if name.is_empty() {
            self.input.save.err = "名前を入れてください".into();
            cx.notify();
            return;
        }
        let (list, sets) = (self.list(), self.sets());
        let (cur, memo) = screen::current(&self.input);
        let v = boards::set_save(&list, &sets, boards::set_id(&memo, &sets).as_deref(), cur, &self.input.save);
        let scope = if self.input.save.scope.is_empty() { "me".to_string() } else { self.input.save.scope.clone() };
        self.input.save.err = "保存しています…".into();
        cx.notify();
        let body = json!({"name": name, "scope": scope, "standard": self.input.save.std, "body": {"items": v.items}});
        self.write(
            "POST",
            "/api/dashboard-sets".into(),
            String::new(),
            body,
            move |me, r, cx| match r {
                Ok(d) => {
                    let id = crate::model::dash::id_of(&d);
                    me.reload(
                        move |me, cx| {
                            me.use_set(&id, cx);
                            me.say(&format!("セット「{name}」を保存しました"), cx);
                            if me.input.pop == Some(Kind::SetSave) {
                                me.close_pop(cx);
                            }
                        },
                        cx,
                    );
                }
                Err(e) => {
                    me.input.save.err = "✕ 保存できませんでした（道具の行の知らせ）".into();
                    me.fail("✕ ", e, cx);
                }
            },
            cx,
        );
    }

    /// 失敗の知らせ（✕ と言葉。セット・ダッシュボードの書き込み）。
    fn fail(&mut self, head: &str, e: String, cx: &mut Context<Self>) {
        self.say(&format!("{head}{e}"), cx);
    }

    /// ダッシュボードを選ぶ面の押せる物（今の画面の onPopClick の data-db-*）。
    fn board_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let (name, val) = key.split_once('=').unwrap_or((key, ""));
        let (list, sets) = (self.list(), self.sets());
        let (cur, memo) = screen::current(&self.input);
        let it = cur.cloned().unwrap_or(Value::Null);
        let st = boards::cur_set(&sets, boards::set_id(&memo, &sets).as_deref()).cloned();
        let s = |v: &Value, k: &str| v[k].as_str().unwrap_or("").to_string();
        let iid = crate::model::dash::id_of(&it);
        let can_default = list["canEditDefault"].as_bool() == Some(true);
        match name {
            "db-open" => {
                if self.edit_dirty("編集中の変えた所を保存するか、やめてから開いてください", cx) {
                    return;
                }
                self.close_pop(cx);
                self.open(val, cx);
            }
            "db-set" => {
                if self.edit_dirty("編集中の変えた所を保存するか、やめてから替えてください", cx) {
                    return;
                }
                self.close_pop(cx);
                self.use_set(val, cx);
            }
            "db-std" => self.write(
                "PUT",
                format!("/api/dashboards/{iid}"),
                String::new(),
                json!({"standard": true}),
                |me, r, cx| match r {
                    Ok(_) => me.reload(
                        |me, cx| {
                            me.close_pop(cx);
                            me.say("標準にしました", cx);
                        },
                        cx,
                    ),
                    Err(e) => me.fail("✕ ", e, cx),
                },
                cx,
            ),
            "db-new" => {
                self.close_pop(cx);
                self.edit_blank(cx);
            }
            "db-setsave" => {
                self.input.pop = None;
                self.toggle_pop(Kind::SetSave, "db-pick", window, cx);
            }
            "db-remove" if self.input.confirm != "remove" => {
                self.input.confirm = "remove".into();
                cx.notify();
            }
            "db-remove" => {
                self.close_pop(cx);
                let builtin = it["builtin"].as_bool() == Some(true);
                // 組み込み・組み込みを入れ替えた物は、組み込みも一覧から外す（コードの物は消せないので外す。戻せる）
                let key =
                    if builtin { boards::builtin_key(&iid).to_string() } else { boards::builtin_key(&s(&it, "replaces")).to_string() };
                let name = s(&it, "name");
                let hide = move |me: &mut Self, cx: &mut Context<Self>| {
                    let done = move |me: &mut Self, cx: &mut Context<Self>, word: String| {
                        me.reload(
                            move |me, cx| {
                                let std = boards::id_text(&me.list()["standardId"]);
                                me.open(&std, cx);
                                me.say(&word, cx);
                            },
                            cx,
                        )
                    };
                    if key.is_empty() {
                        done(me, cx, format!("「{name}」を消しました"));
                        return;
                    }
                    let scope = if can_default { "default" } else { "me" };
                    let mut keys = boards::hidden_keys(&me.list(), scope);
                    if !keys.contains(&key) {
                        keys.push(key);
                    }
                    me.write(
                        "PUT",
                        "/api/dashboards-hidden".into(),
                        String::new(),
                        json!({"scope": scope, "keys": keys}),
                        move |me, r, cx| match r {
                            Ok(_) => done(me, cx, format!("「{name}」を一覧から外しました（▾ の「外した組み込み」から戻せます）")),
                            Err(e) => me.fail("✕ ", e, cx),
                        },
                        cx,
                    );
                };
                if builtin {
                    hide(self, cx);
                } else {
                    let rev = it["rev"].to_string();
                    self.write(
                        "DELETE",
                        format!("/api/dashboards/{iid}"),
                        q(&[("rev", &rev)]),
                        Value::Null,
                        move |me, r, cx| match r {
                            Ok(_) => hide(me, cx),
                            Err(e) => me.fail("消せませんでした: ", e, cx),
                        },
                        cx,
                    );
                }
            }
            "db-unswap" => {
                self.close_pop(cx);
                let (back, name, rev) = (s(&it, "replaces"), s(&it, "name"), it["rev"].to_string());
                self.write(
                    "DELETE",
                    format!("/api/dashboards/{iid}"),
                    q(&[("rev", &rev)]),
                    Value::Null,
                    move |me, r, cx| match r {
                        Ok(_) => me.reload(
                            move |me, cx| {
                                me.open(&back, cx);
                                me.say(&format!("組み込みの「{name}」に戻しました"), cx);
                            },
                            cx,
                        ),
                        Err(e) => me.fail("戻せませんでした: ", e, cx),
                    },
                    cx,
                );
            }
            "db-unhide" => {
                let id = val.to_string();
                let scope = list["hidden"]
                    .as_array()
                    .and_then(|h| h.iter().find(|x| x["id"].as_str() == Some(val)))
                    .map(|x| s(x, "scope"))
                    .unwrap_or_else(|| "me".into());
                let keys: Vec<String> = boards::hidden_keys(&list, &scope).into_iter().filter(|k| k != boards::builtin_key(val)).collect();
                self.write(
                    "PUT",
                    "/api/dashboards-hidden".into(),
                    String::new(),
                    json!({"scope": scope, "keys": keys}),
                    move |me, r, cx| match r {
                        Ok(_) => me.reload(
                            move |me, cx| {
                                me.close_pop(cx);
                                me.open(&id, cx);
                                me.say("組み込みを一覧に戻しました", cx);
                            },
                            cx,
                        ),
                        Err(e) => me.fail("✕ ", e, cx),
                    },
                    cx,
                );
            }
            _ => {
                if let Some(st) = st {
                    self.set_key(name, val, &st, &it, cx);
                }
            }
        }
    }

    /// いまのセットの操作（入れる・外す・左右へ・★・消す。今の画面の editSet・writeSet）。
    fn set_key(&mut self, name: &str, val: &str, st: &Value, it: &Value, cx: &mut Context<Self>) {
        let s = |v: &Value, k: &str| v[k].as_str().unwrap_or("").to_string();
        let (sid, sname, rev) = (crate::model::dash::id_of(st), s(st, "name"), st["rev"].clone());
        let items: Vec<String> = st["body"]["items"].as_array().map(|a| a.iter().map(boards::id_text).collect()).unwrap_or_default();
        let ikey = boards::item_key(st, it);
        let iname = s(it, "name");
        let (next, done) = match name {
            "db-setin" => {
                let mut x = items.clone();
                x.push(crate::model::dash::id_of(it));
                (x, format!("「{iname}」をセット「{sname}」に入れました"))
            }
            "db-setout" => {
                (items.iter().filter(|k| **k != ikey).cloned().collect(), format!("「{iname}」をセット「{sname}」から外しました"))
            }
            "db-setmove" => {
                let mut x = items.clone();
                let d: i64 = val.parse().unwrap_or(0);
                let Some(i) = x.iter().position(|k| *k == ikey) else { return };
                let j = i as i64 + d;
                if j < 0 || j >= x.len() as i64 {
                    return;
                }
                let k = x.remove(i);
                x.insert(j as usize, k);
                (x, String::new())
            }
            "db-setstd" => {
                self.write(
                    "PUT",
                    format!("/api/dashboard-sets/{sid}"),
                    String::new(),
                    json!({"standard": true, "base_rev": rev}),
                    move |me, r, cx| match r {
                        Ok(_) => me.reload(move |me, cx| me.say(&format!("セット「{sname}」を標準にしました"), cx), cx),
                        Err(e) => me.fail("✕ ", e, cx),
                    },
                    cx,
                );
                return;
            }
            "db-setdel" if self.input.confirm != "setdel" => {
                self.input.confirm = "setdel".into();
                cx.notify();
                return;
            }
            "db-setdel" => {
                self.close_pop(cx);
                self.write(
                    "DELETE",
                    format!("/api/dashboard-sets/{sid}"),
                    q(&[("rev", &rev.to_string())]),
                    Value::Null,
                    move |me, r, cx| match r {
                        Ok(_) => me.reload(
                            move |me, cx| {
                                let (_, memo) = screen::current(&me.input);
                                let now = boards::set_id(&memo, &me.sets()).unwrap_or_default();
                                me.use_set(&now, cx);
                                me.say(&format!("セット「{sname}」を消しました"), cx);
                            },
                            cx,
                        ),
                        Err(e) => me.fail("消せませんでした: ", e, cx),
                    },
                    cx,
                );
                return;
            }
            _ => return,
        };
        if st["canEdit"].as_bool() != Some(true) {
            self.say(
                &format!(
                    "「{sname}」は書き換えられません（{}）。「セットとして保存…」で自分のセットにしてください",
                    crate::model::dash::scope_name(&s(st, "scope"))
                ),
                cx,
            );
            return;
        }
        if next.is_empty() {
            self.say("セットには 1 つ以上のダッシュボードが要ります（セットを消すときは「このセットを消す」）", cx);
            return;
        }
        self.write(
            "PUT",
            format!("/api/dashboard-sets/{sid}"),
            String::new(),
            json!({"body": {"items": next}, "base_rev": rev}),
            move |me, r, cx| match r {
                Ok(_) => me.reload(
                    move |me, cx| {
                        if !done.is_empty() {
                            me.say(&done, cx);
                        }
                    },
                    cx,
                ),
                Err(e) => me.fail("✕ ", e, cx),
            },
            cx,
        );
    }

    /// 右クリックのメニューを開く（panel: パネルの id。空ならパネルの外の升）。x・y は窓の座標。
    /// dr: 数の上で押した（メニューの頭に「この数の明細を見る」を出す）。
    fn open_menu(&mut self, panel: &str, x: f32, y: f32, dr: Option<panel::Dr>, window: &mut Window, cx: &mut Context<Self>) {
        let (cur, memo) = screen::current(&self.input);
        let Some(cur) = cur else { return };
        let list = self.list();
        let body = screen::body(&self.input, Some(cur));
        let did = crate::model::dash::id_of(cur);
        let edit = self.input.edit.is_some();
        let dr = dr.filter(|_| !edit);
        let clip = self.clip()["name"].as_str().unwrap_or("").to_string();
        let panels: Vec<Value> = body["panels"].as_array().cloned().unwrap_or_default();
        let room = menu::Room {
            panels: &panels,
            rows: body["rows"].as_i64().unwrap_or(8),
            scroll: body["flow"].as_str() == Some("scroll"),
            scroll_rows: list["scrollRows"].as_i64().unwrap_or(1200),
            max_h: list["rowsRange"][1].as_i64().unwrap_or(16),
        };
        let (head, rows) = if let Some(p) = panels.iter().find(|p| p["id"].as_str() == Some(panel)) {
            let ans = self.input.answers.get(panel).and_then(|a| a.as_ref().ok()).cloned().unwrap_or(Value::Null);
            let quick = menu::quick_count(&memo["quick"][did.as_str()][panel]);
            let table = matches!(p["visual"].as_str(), Some("board" | "none")) && !ans.is_null();
            let fits = room.free_spot(p["w"].as_i64().unwrap_or(4), p["h"].as_i64().unwrap_or(2)).is_some();
            let name = dr.as_ref().map(|d| crate::model::drill::menu_name(&d.row, &d.text));
            let flat = (!edit).then(|| self.input.flat.contains(panel));
            (self.name_of(p), menu::panel_menu(p, &ans, name.as_deref(), quick, flat, table, menu::Paste { room: fits, clip: &clip }))
        } else {
            let free = self.grid.and_then(|g| grid::cell_at(&g.0, g.1, x, y)).is_some_and(|(c, r)| {
                !panels.iter().any(|p| {
                    let n = |k: &str| p[k].as_i64().unwrap_or(0);
                    (c as i64) >= n("x") && (c as i64) < n("x") + n("w") && (r as i64) >= n("y") && (r as i64) < n("y") + n("h")
                })
            });
            (
                cur["name"].as_str().unwrap_or("ダッシュボード").to_string(),
                menu::grid_menu(
                    free,
                    room.free_spot(1, 1).is_some(),
                    edit,
                    self.input.edit.as_ref().is_some_and(|e| !e.history.is_empty()),
                    &clip,
                ),
            )
        };
        self.input.pop = None;
        self.pop_at = None;
        if let Some(e) = self.input.edit.as_mut().filter(|_| !panel.is_empty()) {
            e.sel = panel.to_string();
        }
        self.touched = panel.to_string();
        self.menu_x_y = (x, y);
        self.menu_dr = dr.map(|d| (panel.to_string(), d));
        self.input.menu = Some(menu::Menu { head, panel: panel.to_string(), rows, x, y, more: false });
        // Esc で閉じる（メニューが受ける）
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// 狭いパネルの「⋯」（今の画面の db-morepop: 組む・複製・消す）。メニューの形で、ボタンの下に出す。
    fn open_more(&mut self, panel: &str, x: f32, y: f32, window: &mut Window, cx: &mut Context<Self>) {
        if !self.panels().iter().any(|p| p["id"].as_str() == Some(panel)) {
            return;
        }
        self.input.pop = None;
        self.pop_at = None;
        let armed = self.input.edit.as_mut().is_some_and(|e| {
            e.sel = panel.to_string();
            e.confirm == format!("del:{panel}")
        });
        let rows = menu::more_menu(panel, armed);
        self.input.menu = Some(menu::Menu { head: String::new(), panel: panel.to_string(), rows, x, y, more: true });
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// メニューの項目を押した（今の画面の panelMenu・gridMenu の run）。
    pub fn menu_act(&mut self, a: menu::Act, _window: &mut Window, cx: &mut Context<Self>) {
        use menu::Act as M;
        // 「⋯」の面の「消す」は 2 回押す（1 回目は確かめの字に替えて面を開いたまま。今の画面の moreHtml）
        if let (Some(m), M::Remove(id)) = (self.input.menu.as_mut(), &a) {
            let key = format!("del:{id}");
            if m.more && self.input.edit.as_ref().is_some_and(|e| e.confirm != key) {
                if let Some(e) = self.input.edit.as_mut() {
                    e.confirm = key;
                }
                m.rows = menu::more_menu(id, true);
                cx.notify();
                return;
            }
        }
        self.input.menu = None;
        match a {
            M::Drill(_) => {
                if let Some((p, dr)) = self.menu_dr.take() {
                    self.open_drill(&p, &dr, _window, cx);
                }
            }
            M::Refresh(id) => {
                if let Some(p) = self.panels().into_iter().find(|p| p["id"].as_str() == Some(id.as_str())) {
                    self.query(p, cx);
                }
            }
            M::RefreshAll => self.refresh(true, cx),
            M::QuickClear(id) => {
                let (did, memo, _, _) = self.here();
                let mut mine = memo["quick"][did.as_str()].as_object().cloned().unwrap_or_default();
                mine.remove(&id);
                self.remember(slice::put(&memo, "quick", &did, Some(Value::Object(mine))), cx);
            }
            M::Filter(id) => self.open_filter(&id, _window, cx),
            M::CopyTable(id) => self.copy_table(&id, cx),
            M::Flat(id) => {
                let on = !self.input.flat.contains(&id);
                self.set_flat(&id, on, cx)
            }
            M::CopyImage(id) => self.shot(To::Clip, Some(&id), cx),
            M::SaveImage(id) => self.shot(To::File, Some(&id), cx),
            M::ShotScreen => self.shot(To::Clip, None, cx),
            M::Edit(id) => self.edit_panel(&id, cx),
            M::Dup(id) => self.edit_dup(&id, cx),
            M::Remove(id) => self.edit_del(&id, true, cx),
            M::AddPanel => {
                // 押した升が空いていればそこへ、ほかは空いた所へ（今の画面の gridMenu の addPanel(free ? at : null)）
                let at = self.menu_cell();
                self.edit_on(cx);
                let free = at.filter(|(c, r)| {
                    self.input.edit.as_ref().is_some_and(|e| e.fits(&crate::model::edit::R { x: *c, y: *r, w: 1, h: 1 }, ""))
                });
                self.edit_add(free.map(|(c, r)| crate::model::edit::Add::At(c, r)).unwrap_or(crate::model::edit::Add::Free), cx);
            }
            M::Undo => self.edit_undo(cx),
            M::EnterEdit => self.edit_enter(cx),
            M::Title(id) => self.title_open(&id, _window, cx),
            M::CopyPanel(id) => self.copy_panel(&id, cx),
            M::Paste(here) => self.paste_panel(here, cx),
        }
        cx.notify();
    }

    /// 画面かパネル 1 枚を画像に写す（受けるのは画面の根）。
    fn shot(&mut self, to: To, id: Option<&str>, cx: &mut Context<Self>) {
        let panel = id.and_then(|id| self.panel_of(id)).map(|p| (p["id"].as_str().unwrap_or("").to_string(), self.name_of(&p)));
        cx.emit(Ask { to, panel, still: false });
    }

    /// 表の値をタブ区切りでクリップボードへ（今の画面の tableTsv: 見出しの段・列の札・行ごとの名前とセルの字）。
    fn copy_table(&mut self, id: &str, cx: &mut Context<Self>) {
        let panel = self.panels().iter().find(|p| p["id"].as_str() == Some(id)).cloned().unwrap_or(Value::Null);
        let Some(Ok(d)) = self.input.answers.get(id) else { return };
        let tsv = match panel["visual"].as_str() {
            Some("board") => crate::model::board::tsv(&crate::model::board::board(&panel, d)),
            Some("none") => crate::model::ptable::copy(&panel, d),
            _ => return,
        };
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(tsv));
        self.say("表の値をコピーしました（Excel に貼り付けられます）", cx);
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
                // 組んでいるパネルの答えは、値の計算の段が計算の無い総計を覚える（今の画面は組む所を描くたびに remember）
                if let (Ok(d), Some(c)) = (&r, me.input.edit.as_ref().and_then(|e| e.compose.as_ref())) {
                    if c.id == id {
                        crate::model::pcalc::remember(&mut me.input.raws, d);
                    }
                }
                if let (Ok(d), Some(p)) = (&r, me.panels().iter().find(|p| p["id"] == id.as_str())) {
                    crate::model::gantt::remember(&mut me.input.cats, p, d);
                }
                me.input.answers.insert(id.clone(), r);
                // 図が替わったので、前の図の物の説明は片付ける（指を動かせば今の図の説明が出る）
                me.input.tip = me.input.tip.take().filter(|t| t.panel != id);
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

    /// いま出す知らせ（画面を写す間は出さない）。
    fn msg_now(&self, cx: &gpui::App) -> Option<&SharedString> {
        self.msg.as_ref().filter(|_| !crate::shot::hiding(cx))
    }

    /// 道具の段の知らせを出す（6 秒で消える）。
    fn say(&mut self, t: &str, cx: &mut Context<Self>) {
        self.msg = Some(t.to_string().into());
        self.msg_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(6)).await;
            let _ = this.update(cx, |me, cx| {
                me.msg = None;
                // 後に回した「数を押すと明細を見られる」の知らせ
                me.hint_now(cx);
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
        if std::mem::take(&mut self.de_resync) {
            self.de_sync(window, cx);
        }
        if self.de().is_some_and(|c| c.fields.is_some() && std::mem::take(&mut c.pending_calc)) {
            self.calc_act(fcalc::CalcAct::Split, window, cx);
        }
        let focused = (self.fields.all().into_iter().chain(self.fields.de.all()).chain([&self.fields.title]))
            .find(|s| gpui::Focusable::focus_handle(s.read(cx), cx).is_focused(window))
            .map(|s| s.entity_id());
        self.fields.focused = focused;
        let size = window.viewport_size();
        let (ww, wh) = (size.width.as_f32(), size.height.as_f32());
        // GPUI は字の箱を 1px に切り上げて置く。端数のまま足すと、札の多い段で数え方が数 px 足りなくなる
        let measure = |t: &str, z: f32, b: bool| text_w(window, t, z, b).ceil();
        let vm = self.view_model(ww, wh, &measure);
        self.scol_sync(&vm, window, cx);

        // 道具の段: ダッシュボードを選ぶ札（セットを使っているときは、セットの札とタブを 1 つの枠に）
        let open_board = self.input.pop == Some(Kind::Board);
        let pick_btn = |name: &str, scope: &str, star: bool, set: bool| {
            let mut b = div()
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
                .border_color(hex(if open_board {
                    pal::H_INPUT
                } else if set {
                    0xf6f8fb
                } else {
                    pal::LINE
                }))
                .bg(hex(if set { 0xf6f8fb } else { pal::SURFACE }))
                .hover(|s| s.border_color(hex(pal::H_INPUT)))
                .child(icon(Icon::Board, 16., hex(pal::H_INPUT)))
                .child(line(name.to_string()).text_size(u(fs::LG)).font_weight(FontWeight::BOLD).text_color(hex(pal::INK)));
            if !set {
                b = b.shadow(shadow_sm());
            }
            if !scope.is_empty() {
                b = b.child(
                    div().flex_none().text_size(u(12.)).font_weight(FontWeight::BOLD).text_color(hex(pal::MUTED)).child(scope.to_string()),
                );
            }
            if star {
                b = b.child(div().flex_none().text_size(u(13.)).text_color(hex(pal::WARN_INK)).child("★"));
            }
            b.child(div().flex_none().text_size(u(11.)).text_color(hex(pal::MUTED)).child("▾"))
        };
        let toggle_board = cx.listener(|me: &mut Self, _: &gpui::ClickEvent, w: &mut Window, cx: &mut Context<Self>| {
            me.toggle_pop(Kind::Board, "db-pick", w, cx)
        });
        let pick: AnyElement = match &vm.set_bar {
            None => {
                let pk = &vm.picker;
                Row::new(div().flex().flex_shrink(1.).min_w_0())
                    .child(pick_btn(&pk.name, &pk.scope, pk.star, false).on_click(toggle_board), Some(probe::id("db-pick", None)))
                    .done()
                    .into_any_element()
            }
            Some(sb) => {
                let mut tabs =
                    Row::new(div().flex().items_end().gap(u(2.)).min_w_0().flex_shrink(1.).overflow_hidden().h(u(36.)).ml(u(2.)));
                for t in &sb.tabs {
                    let mut tab = div()
                        .id(SharedString::from(format!("db-tab-{}", t.id)))
                        .relative()
                        .flex()
                        .flex_none()
                        .items_center()
                        .h(u(30.))
                        .max_w(u(200.))
                        .px(u(14.))
                        .rounded_t(u(8.))
                        .border_1()
                        .border_b_0()
                        .border_color(gpui::transparent_black())
                        .text_size(u(13.5))
                        .font_weight(FontWeight::BOLD)
                        .text_color(hex(pal::MUTED))
                        .overflow_hidden()
                        .child(line(t.name.clone()));
                    if t.on {
                        tab = tab
                            .text_color(hex(if t.out { pal::MUTED } else { pal::INK }))
                            .bg(hex(pal::SURFACE))
                            .border_color(hex(pal::LINE))
                            // 選んでいるタブの上の藍の線（inset 0 3px 0 var(--h-input)）
                            .child(div().absolute().top_0().left_0().right_0().h(u(3.)).rounded_t(u(8.)).bg(hex(pal::H_INPUT)));
                    }
                    if t.out {
                        tab = tab.border_dashed().border_color(hex(pal::LINE));
                    }
                    let pid = (!t.out).then(|| probe::id("db-tab", Some(&t.id)));
                    if !t.out {
                        let id = t.id.clone();
                        tab = tab.hover(|s| s.text_color(hex(pal::INK)).bg(hex(pal::SURFACE_3))).on_click(cx.listener(
                            move |me, _, _, cx| {
                                if me.edit_dirty("編集中の変えた所を保存するか、やめてから開いてください", cx) {
                                    return;
                                }
                                me.close_pop(cx);
                                me.open(&id, cx)
                            },
                        ));
                    }
                    tabs = tabs.child(tab, pid);
                }
                Row::new(
                    div()
                        .flex()
                        .items_end()
                        .gap(u(4.))
                        .min_w_0()
                        .flex_shrink(1.)
                        .pr(u(8.))
                        .rounded(u(9.))
                        .border_1()
                        .border_color(hex(0xc9d3de))
                        .bg(hex(0xf6f8fb)),
                )
                .child(
                    div().self_center().child(pick_btn(&sb.name, &sb.scope, sb.star, true).on_click(toggle_board)),
                    Some(probe::id("db-pick", None)),
                )
                .child(tabs.done(), None)
                .done()
                .into_any_element()
            }
        };
        let tools = match &vm.edit {
            Some(ev) => self.edit_tools(&ev.bar, pick, cx),
            None => {
                let mut tools = div().flex().items_center().gap(u(8.)).h(u(34.)).flex_none().child(pick);
                if let Some(m) = self.msg_now(cx) {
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
                    .when(vm.none.is_none(), |t| {
                        t.child(
                            Row::new(div().flex_none())
                                .child(
                                    div()
                                        .id("db-editmode")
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
                                        .on_click(cx.listener(|me, _, _, cx| me.edit_enter(cx)))
                                        .child("編集"),
                                    Some(probe::id("db-editmode", None)),
                                )
                                .done(),
                        )
                    });
                tools
            }
        };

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
        // 右クリックのメニューだけ（今の画面の .db-p.is-menu。⋯ の面〈.db-morepop〉は選んだ形のまま）
        let menu_on = vm.menu.as_ref().filter(|m| !m.more).map(|m| m.panel.as_str()).unwrap_or("");
        let mut prow = div().absolute().top_0().left_0().size_full();
        let ed = vm.edit.as_ref();
        // 組んでいるパネル（幕の上に描く・動かさない。今の画面の focusFrame）
        let composing = self.input.edit.as_ref().and_then(|e| e.compose.as_ref()).map(|c| c.id.clone());
        let mut focus_el: Option<AnyElement> = None;
        if let Some(ev) = ed {
            // 編集: 空いたマス（パネルの下）と、グリッドの置き場の名前（db-grid=<段の数>。押す操作の筋書きの drag が升の大きさを出す）
            let (cells, _) = self.edit_grid(ev, cx);
            let g = vm.areas.grid;
            let rows = self.input.edit.as_ref().map(|e| e.grid_rows()).unwrap_or(8);
            let mark = div().absolute().left(u(g.x)).top(u(g.y - HEADER_H)).w(u(g.w)).h(u(g.h));
            prow = prow
                .child(
                    Row::new(div().absolute().top_0().left_0().size_full())
                        .child(mark, Some(probe::id("db-grid", Some(&rows.to_string()))))
                        .done(),
                )
                .child(cells);
        }
        let lots: Vec<(String, _)> = vm
            .panels
            .iter()
            .filter_map(|p| if let screen::Body::Lots(f) = &p.body { Some((p.id.clone(), f.hits.clone())) } else { None })
            .collect();
        self.lot_fields(&lots.iter().map(|l| l.0.clone()).collect::<Vec<_>>(), window, cx);
        self.lot_drawn = lots.into_iter().collect();
        self.focus_back(window, cx);
        self.keep_stops(&vm.panels.iter().map(|p| p.id.as_str()).collect::<Vec<_>>());
        let mut comp_zoom = 1.;
        // 置き場の名前（db-p=<id>。画像に写す所が、切り出す範囲に使う）
        let mut cards = Row::new(div().absolute().top_0().left_0().size_full());
        for p in &vm.panels {
            let rect = p.rect;
            let mut p = p.clone();
            // 置き場は縮めた後の座標なので、縮めて描く分を戻しておく
            let z = p.zoom;
            (p.rect.x, p.rect.y) = (p.rect.x / z, (p.rect.y - HEADER_H) / z);
            let id = p.id.clone();
            let scroll = matches!(&p.body, screen::Body::Lots(_) | screen::Body::Steps(_))
                .then(|| self.lot_scroll.entry(id.clone()).or_default().clone());
            let this = &*self;
            let win: &Window = window;
            let mut hook = |d: gpui::Div, hit: panel::Hit, name: &str| -> AnyElement {
                let pid = p.id.clone();
                let hit = match hit {
                    panel::Hit::LotArea(a) => {
                        return this.lot_area(d.id(SharedString::from(name.to_string())), &pid, a, cx).into_any_element()
                    }
                    panel::Hit::Tips(zones) => return this.tip_area(d, &pid, name, zones, cx),
                    panel::Hit::LotFind(w, miss) => return this.lot_find_box(&pid, w, miss, win, cx).into_any_element(),
                    hit => hit,
                };
                // 編集のときは数を押しても明細を開かない（明細は見ているときだけ）
                if ed.is_some() && matches!(hit, panel::Hit::Dr(_)) {
                    return d.into_any_element();
                }
                let mut el = d.id(SharedString::from(name.to_string())).cursor_pointer();
                // 数（表のセル・棒）は多いので Tab では来ない（今の画面と同じ。明細は押すか右クリックから）
                if !matches!(hit, panel::Hit::Dr(_) | panel::Hit::EqList) {
                    el = this.stop_btn(el, &pid, name, cx);
                }
                if let Some(t) = hit.hint(ed.is_some()) {
                    el = el.tooltip(move |w, cx| gpui_component::tooltip::Tooltip::new(t).build(w, cx));
                }
                if ed.is_some() || matches!(hit, panel::Hit::Lot(crate::model::lotflow::Act::Zoom(_))) {
                    // 見出しのボタンの押下は、見出しで引く（動かす）に渡さない
                    el = el.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
                }
                if matches!(hit, panel::Hit::EqList) {
                    // 欄の上の押下は欄の側（開く／閉じる）に任せる
                    el = el.occlude().on_mouse_down_out(cx.listener(|me, e: &gpui::MouseDownEvent, _, cx| {
                        let on = cx
                            .try_global::<probe::Probes>()
                            .and_then(|p| p.0.get("oa-sel").copied())
                            .is_some_and(|b| b.contains(&e.position));
                        if !on && me.input.abc_open.take().is_some() {
                            cx.notify();
                        }
                    }));
                }
                if let panel::Hit::Dr(dr) = &hit {
                    // 数の上の右クリックは、メニューの頭に「この数の明細を見る」（今の画面の panelMenu の dr）
                    let (pid, dr) = (pid.clone(), dr.clone());
                    el = el.on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |me, e: &gpui::MouseDownEvent, w, cx| {
                            cx.stop_propagation();
                            me.open_menu(&pid, e.position.x.as_f32(), e.position.y.as_f32(), Some(dr.clone()), w, cx);
                        }),
                    );
                }
                let opener = (pid.clone(), name.to_string());
                el.on_click(cx.listener(move |me, _: &gpui::ClickEvent, w, cx| {
                    me.opener = Some(opener.clone());
                    match &hit {
                        panel::Hit::Filter => me.open_filter(&pid, w, cx),
                        panel::Hit::QDrop(k) => me.qdrop(&pid, k, cx),
                        panel::Hit::Win(k) => me.win_chip(&pid, k, w, cx),
                        panel::Hit::Eq(name) => {
                            me.input.abc_eq.insert(pid.clone(), name.clone());
                            me.input.abc_open = None;
                            cx.notify();
                        }
                        panel::Hit::EqOpen => {
                            me.input.abc_open = (me.input.abc_open.as_ref() != Some(&pid)).then(|| pid.clone());
                            cx.notify();
                        }
                        panel::Hit::EqList => {}
                        panel::Hit::Lot(a) => me.lot_act(&pid, *a, cx),
                        panel::Hit::LotFace(k) => me.lot_face(&pid, *k, w, cx),
                        panel::Hit::Pick(at) => {
                            // 入り所を図へ（探す欄に残さない。続けて ↑↓ で隣のロットへ動ける）
                            if let Some(f) = me.lot_focus.get(&pid) {
                                w.focus(f, cx);
                            }
                            me.lot_press(&pid, at.clone(), cx)
                        }
                        panel::Hit::StepsEnd => me.lot_steps_end(&pid, cx),
                        panel::Hit::LotArea(_) | panel::Hit::LotFind(..) | panel::Hit::Tips(_) => {}
                        // 押す・ダブルクリック（2 回目は同じ数なので何もしない）で明細を開く
                        panel::Hit::Dr(dr) => me.open_drill(&pid, dr, w, cx),
                        panel::Hit::Spv(v) => me.slicer_press(&pid, v.as_deref(), cx),
                        panel::Hit::Flat(on) => me.set_flat(&pid, *on, cx),
                        panel::Hit::Edit => me.edit_panel(&pid, cx),
                        panel::Hit::Dup => me.edit_dup(&pid, cx),
                        panel::Hit::Del => me.edit_del(&pid, false, cx),
                        panel::Hit::More => {
                            let b = cx.try_global::<probe::Probes>().and_then(|p| p.0.get(&format!("db-more={pid}")).copied());
                            let (x, y) = b.map(|b| (b.origin.x.as_f32(), (b.origin.y + b.size.height).as_f32() + 4.)).unwrap_or((0., 0.));
                            me.open_more(&pid, x, y, w, cx);
                        }
                    }
                }))
                .into_any_element()
            };
            let mid = id.clone();
            let mut el = crate::theme::zoomed(z, || panel::render(&p, radius, window, ed, scroll.as_ref(), &mut hook)).on_mouse_down(
                MouseButton::Right,
                cx.listener(move |me, e: &gpui::MouseDownEvent, w, cx| {
                    cx.stop_propagation();
                    if me.drag_at.is_none() {
                        me.open_menu(&mid, e.position.x.as_f32(), e.position.y.as_f32(), None, w, cx);
                    }
                }),
            );
            el = self.stop_panel(el, &p.id, rect, cx);
            let focused = composing.as_deref() == Some(p.id.as_str());
            if ed.is_some() && !focused {
                // 見出しで動かす・四隅で大きさ（今の画面の onDown）
                el = el.on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |me, e: &gpui::MouseDownEvent, w, cx| {
                        me.focus_panel(&id, w, cx);
                        me.edit_down(&id, rect, e.position.x.as_f32(), e.position.y.as_f32(), cx);
                    }),
                );
            }
            if p.id == menu_on {
                // メニューを開いているパネル（今の画面の .db-p.is-menu: 枠を藍緑の 2px に）
                el = el.shadow(vec![gpui::BoxShadow {
                    color: hex(pal::H_XFER),
                    offset: point(px(0.), px(0.)),
                    blur_radius: px(0.),
                    spread_radius: px(2.),
                    inset: false,
                }]);
            }
            if focused {
                comp_zoom = z;
                let card = Row::new(div().absolute().top_0().left_0().size_full());
                focus_el = Some(card.child(Zoomed::new(z, el), Some(shot::area(&p.id))).done().into_any_element());
                continue;
            }
            cards = cards.child(el, Some(shot::area(&p.id)));
        }
        prow = prow.child(cards.done());
        self.comp_zoom = comp_zoom;
        if let Some((_, Some(g))) = ed.map(|ev| self.edit_grid(ev, cx)) {
            prow = prow.child(g);
        }
        let rows = match &self.input.edit {
            Some(e) => e.grid_rows().clamp(1, 1200) as u32,
            None => screen::current(&self.input).0.and_then(|c| c["body"]["rows"].as_u64()).unwrap_or(8).clamp(1, 1200) as u32,
        };
        // 押した所（e.position）は窓の座標なので、グリッドの箱も窓の座標のまま（見出し帯を含む）。縦に並べる型は送った分だけ上にずらした置き場の箱
        self.grid = Some((vm.areas.layout, rows));
        // 縦に並べる型: 見える箱で切り取って送る（足す帯・送り棒も）。見ているときはグリッドの下に知らせの帯
        let mut flow_bar = None;
        self.flow_view = None;
        if let Some(f) = &vm.flow {
            prow = self.flow_clip(prow, f, vm.areas.grid, (ww, wh), cx);
            flow_bar = self.flow_bar(f, vm.areas.grid, cx);
        }
        let mut root = root
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|me, e: &gpui::MouseDownEvent, w, cx| {
                    me.open_menu("", e.position.x.as_f32(), e.position.y.as_f32(), None, w, cx)
                }),
            )
            .child(prow)
            .children(flow_bar);
        if let Some(cv) = &vm.compose {
            // 組む所: 淡い幕（ほかのパネルと道具の 2 段目を覆う）→ 組んでいるパネル → 焦点の札（パネルの影がかぶらない）→ 右の面
            self.grip_on = [self.grip_focus[0].is_focused(window), self.grip_focus[1].is_focused(window)];
            let (over, tag, pane) = self.de_render(cv, vm.focus_tag.as_ref(), ww, cx);
            root = root
                .child(over)
                .children(focus_el.map(|e| div().absolute().top_0().left_0().size_full().child(e)))
                .children(tag)
                .child(pane);
        }
        if self.input.edit.is_some() {
            // 編集: 引いている間の指の動きと放す（窓のどこでも）・キー（Ctrl+Z・矢印・Enter・Delete）
            root = root
                .track_focus(&self.ed_focus)
                .on_key_down(cx.listener(|me, e: &gpui::KeyDownEvent, w, cx| {
                    // 札を引いている・選んでいるときの Esc とキー（組む所）が先
                    if (e.keystroke.key == "escape" && me.dnd_esc(cx)) || me.dnd_key("de", e, w, cx) || me.edit_key(e, "", cx) {
                        cx.stop_propagation();
                    }
                }))
                .on_mouse_move(cx.listener(|me, e: &gpui::MouseMoveEvent, _, cx| {
                    if me.drag_at.is_some() {
                        if e.pressed_button == Some(MouseButton::Left) {
                            me.edit_move(e.position.x.as_f32(), e.position.y.as_f32(), cx);
                        } else {
                            me.edit_up(cx);
                        }
                    }
                }))
                .on_mouse_up(MouseButton::Left, cx.listener(|me, _: &gpui::MouseUpEvent, _, cx| me.edit_up(cx)));
        }
        if let Some((head, next)) = &vm.none {
            // ダッシュボードが 1 つも無い: 何をすればよいかをグリッドの真ん中に（今の画面の .db-none）
            let g = vm.areas.grid;
            let pick = div()
                .id("db-none-pick")
                .flex()
                .items_center()
                .h(u(32.))
                .px(u(14.))
                .rounded(u(7.))
                .bg(hex(pal::ACCENT))
                .text_color(hex(pal::ACCENT_INK))
                .text_size(u(fs::MD))
                .font_weight(FontWeight::BOLD)
                .hover(|s| s.bg(hex(0xd69720)))
                .on_click(cx.listener(|me, _, w, cx| me.toggle_pop(Kind::Board, "db-none-pick", w, cx)))
                .child("ダッシュボードを選ぶ ▾");
            let notice = Row::new(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(u(8.))
                    .py(u(24.))
                    .px(u(32.))
                    .bg(hex(pal::SURFACE))
                    .border_1()
                    .border_dashed()
                    .border_color(hex(0xb8c3cc))
                    .rounded(u(12.))
                    .text_color(hex(pal::MUTED)),
            )
            .child(div().text_size(u(16.)).font_weight(FontWeight::BOLD).text_color(hex(pal::INK)).child(head.clone()), None)
            .child(div().child(next.clone()), None)
            .child(pick, Some(probe::id("db-none-pick", None)))
            .done();
            root = root.child(
                div()
                    .absolute()
                    .left(u(g.x))
                    .top(u(g.y - HEADER_H))
                    .w(u(g.w))
                    .h(u(g.h))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(notice),
            );
        }
        if let Some(m) = &vm.menu {
            let body = super::menu::render(m, cx)
                .id("db-menu")
                .occlude()
                .track_focus(&self.focus)
                .on_key_down(cx.listener(|me, e: &gpui::KeyDownEvent, _, cx| {
                    if e.keystroke.key == "escape" {
                        me.input.menu = None;
                        cx.notify();
                    }
                }))
                .on_mouse_down_out(cx.listener(|me, _: &gpui::MouseDownEvent, _, cx| {
                    me.input.menu = None;
                    cx.notify();
                }));
            root = root.child(
                deferred(anchored().position(point(px(m.x), px(m.y))).snap_to_window_with_margin(px(8.)).child(body)).with_priority(2),
            );
        }
        if self.input.pop == Some(Kind::Win) {
            self.win_sync(false, window, cx);
            // 描いた後に札が動いていたら（添え書きの長さが変わる）、面を札の下へ置き直す
            cx.on_next_frame(window, |me, _, cx| {
                let at = me.win_anchor(cx);
                if at.is_some() && at != me.pop_at {
                    me.pop_at = at;
                    cx.notify();
                }
            });
        }
        if let Some(p) = &vm.pop {
            let at = self.pop_at.unwrap_or(Bounds { origin: point(px(ww / 2. - 150.), px(HEADER_H + 60.)), size: Default::default() });
            // 面の札の上の押下は、札の側（開く／閉じる）に任せる（今の画面の dismissable の keep）
            let body = vpop::render(p, ww, wh, &self.fields, cx)
                .id("db-pop")
                .occlude()
                .track_focus(&self.focus)
                .on_key_down(cx.listener(|me, e: &gpui::KeyDownEvent, w, cx| {
                    if e.keystroke.key == "escape" {
                        me.pop_act(PopAct::Close, w, cx);
                    }
                }))
                .on_mouse_down_out(cx.listener(move |me, e: &gpui::MouseDownEvent, w, cx| {
                    // 比べ方の並びを浮かべている間は、並びだけが閉じる（並びは面の外へはみ出すことがある）
                    if me.op_open() {
                        return;
                    }
                    // パネルを絞る面は、ほかのパネルの「絞る」の押下でも閉じない（その札が閉じる。今の画面の keep の [data-db-filter]）
                    let on_filter = me.input.pop == Some(Kind::Filter)
                        && cx
                            .try_global::<crate::probe::Probes>()
                            .is_some_and(|p| p.0.iter().any(|(k, b)| k.starts_with("db-filter=") && b.contains(&e.position)));
                    if !at.contains(&e.position) && !on_filter {
                        me.pop_act(PopAct::Close, w, cx);
                    }
                }));
            // 面は札の下 6px（入らなければ上）・窓の端から 8px は空ける（今の画面の placeBelow）
            // 下の段から開く面は、札の上に（図の下の端から下のパネルに被さらない。入らなければ下）
            let up = self.input.pop == Some(Kind::Lots);
            // 窓の右の半分にある札（描いた数・＋n）からは、右の端をそろえて左へ広げる（パネルの外へ出さない。今の画面の一覧と同じ）
            let right = up && at.right() > px(ww / 2.);
            let (corner, side, gap) = match (up, right) {
                (true, true) => (Anchor::TopRight, Anchor::BottomRight, -6.),
                (true, false) => (Anchor::TopLeft, Anchor::BottomLeft, -6.),
                _ => (Anchor::BottomLeft, Anchor::TopLeft, 6.),
            };
            root = root.child(
                deferred(
                    anchored()
                        .anchor(side)
                        .attach(at, corner)
                        .offset(point(px(0.), px(gap)))
                        .snap_to_window_with_margin(px(8.))
                        .child(body),
                )
                .with_priority(1),
            );
        }
        if let (Some(dv), Some(st)) = (&vm.drill, &self.input.drill) {
            // 明細の窓（窓の全体に重ねる。Esc は 1 つ前の段へ・送り棒を引いている間は窓のどこでも動きを受ける）
            let c = super::drill::Ctx {
                st,
                pick: self.dd_pick.as_deref(),
                // 「数を押すと明細を見られる」の案内は、明細を開いた後の窓では言い直さない（今の画面も道具の段だけに出す）
                msg: self.msg_now(cx).cloned().filter(|m| m.as_ref() != crate::model::drill::HINT),
                fields: &self.fields,
                area: self.dd_area.clone(),
                geo: self.dd_geo.clone(),
                ww,
                wh,
                dnd: &self.dnd,
            };
            let body = super::drill::render(dv, &c, window, cx)
                .track_focus(&self.dd_focus)
                .on_key_down(cx.listener(|me, e: &gpui::KeyDownEvent, w, cx| {
                    // 札を引いている・選んでいるときの Esc は、引くのをやめる・選びを外すだけ（1 つ前の段へ戻らない）
                    if e.keystroke.key == "escape" {
                        if !me.dnd_esc(cx) {
                            me.dd_esc(cx);
                        }
                    } else if me.dnd_key("dd", e, w, cx) {
                        cx.stop_propagation();
                    }
                }))
                .on_mouse_move(cx.listener(|me, e: &gpui::MouseMoveEvent, _, cx| {
                    if me.dd_drag {
                        if e.pressed_button == Some(MouseButton::Left) {
                            me.dd_drag_at(e.position.x.as_f32(), false, cx);
                        } else {
                            me.dd_drag_end();
                        }
                    }
                }))
                .on_mouse_up(MouseButton::Left, cx.listener(|me, _: &gpui::MouseUpEvent, _, _| me.dd_drag_end()));
            root = root.child(deferred(anchored().position(point(px(0.), px(0.))).child(body)).with_priority(3));
        }
        // 触れたロットの説明（面・明細の窓を開いている間は出さない）
        let tip = self.lot_tip(&vm, (ww, wh), window).filter(|_| vm.pop.is_none() && vm.menu.is_none() && vm.drill.is_none());
        let tip = tip.or_else(|| vm.tip.as_ref().map(|t| crate::view::tips::card(&t.lines, t.win, (ww, wh), t.span, window)));
        root = root.children(tip.map(|t| deferred(t).with_priority(1)));
        // 札を引いている間の層（浮かぶ札・差し込む線と、窓のどこでも指を受ける所。明細の窓より上）
        root.children(self.dnd_layer(cx)).children(self.de_size_layer(cx)).children(self.eo_layer(cx))
    }
}

/// 色を選ぶ面で選んだ色 → 0xrrggbb。
impl Dashboard {
    /// 系列の色を選ぶ面を、書式のタブの系列の色にそろえる（答えが届いてから系列が並ぶので、描くたびに違う面だけ直す）。
    fn scol_sync(&mut self, vm: &crate::model::screen::Dash, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ch) = vm.compose.as_ref().and_then(|c| c.fmt.as_ref()).and_then(|f| f.chart.as_ref()) else { return };
        for (st, r) in self.fields.scol.clone().iter().zip(&ch.series) {
            let want = gpui::Hsla::from(gpui::rgb(r.color));
            if st.read(cx).value().map(|v| v.to_rgb()) != Some(want.to_rgb()) {
                st.update(cx, |s, cx| s.set_value(want, window, cx));
            }
        }
    }
}

fn picked(c: &gpui::Hsla) -> u32 {
    let r = c.to_rgb();
    [r.r, r.g, r.b].iter().fold(0u32, |a, x| a << 8 | (x * 255.).round().clamp(0., 255.) as u32)
}

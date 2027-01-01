//! 一覧のカード（段 G3-5a。今の画面の lotlist-card.js）: 行をダブルクリックして、その 1 行を浮く窓で読む。
//!
//! 決まり（置き場・並べ方・項目の見せる値）は model::cards、設計の形は model::cardform。ここは描くことと、押した・引いたことを渡すだけ。
//! 後ろの一覧は触れたまま。「残す」にしたカードは残り、次のダブルクリックは新しいカードに開く（Ctrl＋ダブルクリックはいつも新しく）。

use super::cardedit::{Edit, Leave, MORE};
use super::colpanel::{edges, float_head, round_btn};
use super::dnd::listen;
use super::list::ListView;
use super::listgroup::BAND;
use crate::api::{api, q};
use crate::memo;
use crate::model::cardedit as ce;
use crate::model::cardform::{builtins, Body, Design, Kind, Style};
use crate::model::cards::{self, Cell, Seen};
use crate::model::colpanel::{dragged, inside, Frame, Rect};
use crate::model::dash::scope_name;
use crate::model::fmt::num;
use crate::model::list::text as raw;
use crate::model::tabs;
use crate::probe::{self, Row};
use crate::theme::{fs, mix, pal, u, GAP, HEADER_H};
use crate::widgets::{
    alpha, checkbox, drop_list, drop_shadow, ghost_btn, hex, line, long_list, path_fill, path_icon, pop_box, rows_high, select_box,
    select_group, select_list, select_opt, text_w,
};
use gpui::prelude::*;
use gpui::{
    div, px, AnyElement, Context, Div, FocusHandle, FontWeight, Hsla, KeyDownEvent, MouseButton, MouseDownEvent, Pixels, Point,
    ScrollHandle, SharedString, Stateful, Window,
};
use gpui_component::tooltip::Tooltip;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

type Cx<'a> = Context<'a, ListView>;
type Hand = Box<dyn Fn(&MouseDownEvent, &mut Window, &mut gpui::App)>;

/// 覚えの名（空欄を隠す・置き場・違いを強調・選んだデザイン・畳んだ見出し）
const LAYOUTS: &str = "tpa.lotlist.card.v1";
const RECT: &str = "tpa.lotlist.cardRect.v2";
const DIFF: &str = "tpa.lotlist.cardDiff.v1";
const PICK: &str = "tpa.lotlist.cardForm.v1";
const FOLD: &str = "tpa.lotlist.cardFold.v1";
/// 頭・タブ・足の段の高さと、本文の余白（横・縦）
pub(super) const HEAD: f32 = 42.;
const TABS: f32 = 36.;
pub(super) const FOOT: f32 = 42.;
const PAD: (f32, f32) = (14., 10.);
/// 同じロットの行の札を並べる数
const SIBS: usize = 9;
/// 前のカードの行の印
const FRONT: u32 = 0xd08a0c;
/// 留め針（「残す」。20×20 の絵）: 残していない = 傾いた線の針・残した = まっすぐ刺さった塗りの針
const PIN: &str = "M7 3H13M8 3V8.5L5.5 12H14.5L12 8.5V3M10 12V17.5";
const PIN_FILL: &str = "M8 3L12 3L12 8.5L14.5 12L5.5 12L8 8.5Z";
const PIN_TILT: &str = "M12.8 2.9L17.1 7.2M13.5 3.6L9.6 7.5L5.4 8.2L11.8 14.6L12.5 10.4L16.4 6.5M8.6 11.4L4.7 15.3";

/// 色の鍵 → 色（字・地・見出しの線）
pub(super) fn ink_of(key: &str) -> u32 {
    match key {
        "muted" => pal::MUTED,
        "blue" => 0x2b5a8a,
        "teal" => 0x1f5f5b,
        "green" => 0x1c6b41,
        "amber" => 0x8a5a00,
        "red" => 0xa3281b,
        "purple" => 0x5b3f8c,
        _ => pal::INK,
    }
}
pub(super) fn bg_of(key: &str) -> u32 {
    match key {
        "pale" => 0xf6f9fb,
        "blue" => 0xeaf1fa,
        "teal" => 0xe5f3f1,
        "green" => 0xe3f3ea,
        "amber" => 0xfff4dd,
        "red" => 0xfdeee9,
        "gray" => 0xe6ebef,
        _ => pal::SURFACE,
    }
}
pub(super) fn accent_of(key: &str) -> u32 {
    match key {
        "teal" => 0x2f7d78,
        "green" => 0x3f7d55,
        "amber" => 0xa8700f,
        "red" => 0xb23a2c,
        "purple" => 0x6a4f9c,
        _ => 0x3f6591,
    }
}

pub(super) struct Card {
    pub no: u32,
    /// 出している行（一覧から消えても、開いたときの値のまま）と、一覧での番号
    pub row: Value,
    idx: Option<usize>,
    /// 読んでいない行へ進んだ: 届いたら出す
    wait: Option<usize>,
    sibs: Vec<usize>,
    pinned: bool,
    z: u32,
    pub rect: Rect,
    pub tab: String,
    pub focus: FocusHandle,
    pub scroll: ScrollHandle,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Pop {
    Design(u32),
    Lays,
    /// 直しているカード: 項目を足す・全体の見栄え・保存
    Add(u32),
    Look(u32),
    Save(u32),
}

/// 項目を置く所の寸法。
pub(super) struct Plan {
    /// 左の余白・横の間・縦の間・上の余白・1 升の幅（間を含む）
    pub side: f32,
    pub gx: f32,
    pub gap: f32,
    pub top: f32,
    pub unit: f32,
    tops: Vec<f32>,
    row: f32,
    /// 中身の高さ
    all: f32,
}

impl Plan {
    /// 段の上の位置（無い段は、ふつうの高さで続くとして）。
    pub fn at(&self, y: usize) -> f32 {
        let last = self.tops.len() - 1;
        self.tops[y.min(last)] + y.saturating_sub(last) as f32 * self.row
    }

    /// 高さ px にいちばん近い段の境。
    pub fn row_at(&self, px: f32) -> usize {
        (0..).find(|y| px < (self.at(*y) + self.at(*y + 1)) / 2.).unwrap_or(0)
    }
}

/// 置いた設計（表ごと）
#[derive(Default)]
struct Forms {
    list: Vec<Design>,
    standard: String,
    /// 置ける所を決める物（ログイン ID・共有へ書けるか）
    head: Value,
}

/// 開いているカードの全体。
#[derive(Default)]
pub(super) struct Cards {
    pub open: Vec<Card>,
    serial: u32,
    z: u32,
    forms: BTreeMap<String, Forms>,
    grab: Option<(u32, &'static str, Point<Pixels>, Rect)>,
    pub pop: Option<Pop>,
    pick: ScrollHandle,
    screen: (f32, f32),
    /// 設計を直している所・前のカードへ焦点を戻す印・次に直し始めるカード
    pub edit: Option<Edit>,
    pub refocus: bool,
    pub start: Option<u32>,
}

impl Cards {
    pub fn clear(&mut self) {
        self.open.clear();
        (self.pop, self.edit) = (None, None);
    }

    /// まだ読んでいない、カードが待っている行。
    pub fn waits(&self) -> impl Iterator<Item = usize> + '_ {
        self.open.iter().filter_map(|c| c.wait)
    }

    fn front(&self) -> Option<&Card> {
        self.open.iter().max_by_key(|c| c.z)
    }

    pub fn at(&mut self, no: u32) -> Option<&mut Card> {
        self.open.iter_mut().find(|c| c.no == no)
    }

    pub fn raise(&mut self, no: u32) {
        self.z += 1;
        let z = self.z;
        if let Some(c) = self.at(no) {
            c.z = z;
        }
    }
}

/// カード 1 枚の見せる値。
#[derive(serde::Serialize)]
pub struct Vm {
    pub lot: String,
    pub sub: String,
    /// 狭い頭に出す短い形（「5 行目」）
    #[serde(skip)]
    row: String,
    pub pinned: bool,
    pub front: bool,
    /// 同じロットの行（一覧の番号）
    pub sibs: Vec<usize>,
    pub tabs: Vec<(String, usize, bool)>,
    pub design: String,
    pub hide: bool,
    pub cells: Vec<Cell>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edit: Option<ce::Vm>,
    #[serde(skip)]
    rows: usize,
    #[serde(skip)]
    body: Body,
    #[serde(skip)]
    tab_ids: Vec<String>,
}

pub(super) fn screen(w: &Window) -> (f32, f32) {
    let s = w.viewport_size();
    (s.width.as_f32(), s.height.as_f32())
}

impl ListView {
    /// この表のカードの設計の鍵（覚えと、置いた設計の両方で使う）。
    pub(super) fn card_key(&self) -> String {
        crate::model::source::target(&self.scope())
    }

    fn lot_key(&self, r: &Value) -> String {
        raw(r, &self.lot).trim().to_uppercase()
    }

    /* ---------- 開く・送る・閉じる ---------- */

    /// i 行目をカードで出す（another: いつも新しいカードに）。
    pub(super) fn card_open(&mut self, i: usize, another: bool, w: &mut Window, cx: &mut Cx) {
        // 押した一覧へ焦点が戻らないように（キーはカードへ）
        w.prevent_default();
        if self.pages.row(i).is_none() {
            return;
        }
        let free = |me: &Self| me.card.open.iter().rev().find(|c| !c.pinned).map(|c| c.no);
        let full = self.card.open.len() >= cards::MAX;
        let no = match free(self).filter(|_| !another || full) {
            Some(no) => no,
            None if full => {
                return self.tell(format!("カードは {} 枚までです。どれかを閉じるか「残す」を外してください", cards::MAX), cx);
            }
            None => self.card_new(w, cx),
        };
        self.card.raise(no);
        self.card_set(no, i, cx);
        self.card_forms(cx);
        if let Some(c) = self.card.at(no) {
            w.focus(&c.focus.clone(), cx);
        }
    }

    fn card_new(&mut self, w: &mut Window, cx: &mut Cx) -> u32 {
        let see = screen(w);
        let rect = match self.card.open.len() {
            0 => cards::first(&tabs::memo(&self.ui_state, RECT), self.card_area(see), see, HEADER_H),
            n => {
                // 棚の分だけ一覧が下がる
                let top = self.card_top() + BAND - self.card_takes();
                self.card.open.iter_mut().for_each(|c| c.rect = cards::below(c.rect, top));
                cards::beside(self.card.open[n - 1].rect, see, top)
            }
        };
        self.card.serial += 1;
        let no = self.card.serial;
        self.card.screen = see;
        self.card.open.push(Card {
            no,
            row: Value::Null,
            idx: None,
            wait: None,
            sibs: Vec::new(),
            pinned: false,
            z: 0,
            rect,
            tab: String::new(),
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
        });
        no
    }

    /// 初めの置き場: 一覧のロット番号の列だけ残して、右と下はいっぱい。上の段（件数・カードの棚）は隠さない。
    fn card_area(&self, see: (f32, f32)) -> Rect {
        let sx = if self.still() > 0 { 0. } else { -self.scroll.offset().x.as_f32() };
        let lot = self.cols.iter().position(|c| c.lot).map(|k| self.cols[..=k].iter().map(|c| c.width).sum::<f32>() * self.big());
        let b = self.scroll.bounds();
        let left = (b.left().as_f32() + lot.unwrap_or(170.) - sx + 6.).max(16.).min(see.0 * 0.35).round();
        let top = self.card_top();
        (left, top, see.0 - left - 16., see.1 - top - 12.)
    }

    /// カードを並べる所の上の端（一覧の 1 行目。件数の段・カードの棚・見出しは隠さない）。
    fn card_top(&self) -> f32 {
        self.scroll.bounds().top().as_f32().round()
    }

    fn card_set(&mut self, no: u32, i: usize, cx: &mut Cx) {
        let Some(row) = self.pages.row(i).cloned() else {
            if let Some(c) = self.card.at(no) {
                c.wait = Some(i);
            }
            return cx.notify();
        };
        let key = self.lot_key(&row);
        let sibs = if key.is_empty() { Vec::new() } else { self.pages.alike(|r| self.lot_key(r) == key) };
        if let Some(c) = self.card.at(no) {
            (c.row, c.idx, c.wait, c.sibs) = (row, Some(i), None, sibs);
        }
        self.card_follow(i);
        cx.notify();
    }

    /// 前のカードの行が一覧に見えるところまで送る。
    fn card_follow(&mut self, i: usize) {
        let k = self.group.shape.place(i);
        let z = self.big();
        let (top, end) = (self.rows.top(k) * z, self.rows.top(k + 1) * z);
        let (see, mut o) = (self.scroll.bounds().size.height.as_f32(), self.scroll.offset());
        let y = -o.y.as_f32();
        if top < y || end > y + see {
            o.y = px(-(top - see / 3.).clamp(0., self.scroll.max_offset().y.as_f32().max(0.)));
            self.scroll.set_offset(o);
        }
    }

    fn card_step(&mut self, no: u32, by: isize, cx: &mut Cx) {
        let Some(at) = self.card.at(no).and_then(|c| c.wait.or(c.idx)) else { return };
        let to = at.saturating_add_signed(by).min(self.pages.count.saturating_sub(1));
        if to != at {
            self.card_set(no, to, cx);
        }
    }

    /// 行が届いた: 待っていた行を出し、並びが変わった（new）ときは同じ中身の行を探し直す。
    pub(super) fn cards_seek(&mut self, new: bool) {
        for k in 0..self.card.open.len() {
            let c = &self.card.open[k];
            let row = c.wait.filter(|_| !new).and_then(|i| Some((i, self.pages.row(i)?.clone())));
            let kept = c.idx.filter(|i| self.pages.row(*i).map_or(!new, |r| *r == c.row));
            let idx = row.as_ref().map(|r| r.0).or(kept).or_else(|| self.pages.alike(|r| *r == c.row).first().copied());
            let key = self.lot_key(row.as_ref().map_or(&c.row, |r| &r.1));
            let sibs = if key.is_empty() { Vec::new() } else { self.pages.alike(|r| self.lot_key(r) == key) };
            let c = &mut self.card.open[k];
            (c.idx, c.sibs) = (idx, sibs);
            if new || row.is_some() {
                c.wait = None;
            }
            if let Some((_, r)) = row {
                c.row = r;
            }
        }
    }

    /// 閉じる（直している途中で変更があれば、先に聞く）。
    fn card_close(&mut self, no: u32, cx: &mut Cx) {
        if self.ce_of(no).is_some() {
            self.ce_leave(Leave::Close(no), cx);
        } else {
            self.card_shut(no, cx);
        }
    }

    pub(super) fn card_shut(&mut self, no: u32, cx: &mut Cx) {
        if let [last] = &self.card.open[..] {
            let r = last.rect;
            self.card_keep(r, cx);
        }
        let had = self.card_takes();
        self.card.open.retain(|c| c.no != no);
        self.card.pop = None;
        // 棚が消えて一覧が上がった分、棚の下に付いていたカードも上げる
        let (by, top) = (had - self.card_takes(), self.card_top());
        if by > 0. {
            for c in self.card.open.iter_mut().filter(|c| (c.rect.1 - top).abs() < 2.) {
                (c.rect.1, c.rect.3) = (c.rect.1 - by, c.rect.3 + by);
            }
        }
        self.card.refocus = true;
        cx.notify();
    }

    /// Esc: 開いている面 → 直している所 → 前のカードの順に閉じる。
    pub(super) fn card_esc(&mut self, cx: &mut Cx) -> bool {
        if self.card.pop.take().is_some() {
            self.card.refocus = true;
            cx.notify();
            return true;
        }
        let Some(no) = self.card.front().map(|c| c.no) else { return false };
        if self.ce_of(no).is_some() {
            return self.ce_esc(cx);
        }
        self.card_close(no, cx);
        true
    }

    fn card_keep(&mut self, (x, y, w, h): Rect, cx: &mut Cx) {
        let r = json!({"x": x.round() as i64, "y": y.round() as i64, "w": w.round() as i64, "h": h.round() as i64});
        memo::set(cx, &mut self.ui_state, RECT, &r);
    }

    fn card_tile(&mut self, kind: &str, w: &Window, cx: &mut Cx) {
        let (see, top) = (screen(w), self.card_top());
        let all = cards::tile(kind, self.card.open.len(), (GAP, top, see.0 - 2. * GAP, see.1 - top - GAP));
        for (c, r) in self.card.open.iter_mut().zip(all) {
            c.rect = r;
        }
        if kind == "stack" {
            // 後ろから順に重ねる（どの見出しも見える）
            let nos: Vec<u32> = self.card.open.iter().map(|c| c.no).collect();
            nos.into_iter().for_each(|no| self.card.raise(no));
        }
        self.card.pop = None;
        cx.notify();
    }

    fn card_key_down(&mut self, no: u32, e: &KeyDownEvent, w: &mut Window, cx: &mut Cx) -> bool {
        let (k, m) = (e.keystroke.key.as_str(), e.keystroke.modifiers);
        if k == "escape" {
            return self.card_esc(cx);
        }
        if self.ce_of(no).is_some() {
            if let Some(done) = self.ce_key(e, w, cx) {
                return done;
            }
        }
        if m.control && matches!(k, "pageup" | "pagedown") {
            self.card_tab(no, if k == "pageup" { -1 } else { 1 }, cx);
            return true;
        }
        let dir = match k {
            "left" => (-1., 0.),
            "right" => (1., 0.),
            "up" => (0., -1.),
            "down" => (0., 1.),
            _ => return false,
        };
        if m.alt {
            let see = screen(w);
            let Some(c) = self.card.at(no) else { return false };
            let by = if m.control { 1. } else { 10. };
            let (x, y, cw, ch) = c.rect;
            let r = if m.shift {
                (x, y, (cw + dir.0 * by).max(cards::LEAST.0), (ch + dir.1 * by).max(cards::LEAST.1))
            } else {
                (x + dir.0 * by, (y + dir.1 * by).max(HEADER_H), cw, ch)
            };
            c.rect = inside(r, see, HEADER_H);
            let r = c.rect;
            self.card_keep(r, cx);
            cx.notify();
            return true;
        }
        if dir.0 != 0. {
            self.card_step(no, dir.0 as isize, cx);
        }
        dir.0 != 0.
    }

    /* ---------- 設計 ---------- */

    /// 置いた設計を読む（表ごとに 1 回）。
    fn card_forms(&mut self, cx: &mut Cx) {
        let key = self.card_key();
        let mut first = false;
        self.card.forms.entry(key).or_insert_with(|| {
            first = true;
            Forms::default()
        });
        if first {
            self.card_load(|_, _| {}, cx);
        }
    }

    /// 置いた設計を読み直して、届いたら after。
    pub(super) fn card_load(&mut self, after: impl FnOnce(&mut Self, &mut Cx) + 'static, cx: &mut Cx) {
        let key = self.card_key();
        let task = api(cx).send_keep(cx, "GET", "/api/card-forms", q(&[("source", &format!("card:{key}"))]), Value::Null);
        cx.spawn(async move |this, cx| {
            let Ok(d) = task.await else { return };
            let _ = this.update(cx, |me, cx| {
                let id = |v: &Value| v.as_str().map_or_else(|| if v.is_null() { String::new() } else { v.to_string() }, String::from);
                let one = |x: &Value| Design {
                    id: id(&x["id"]),
                    name: id(&x["name"]),
                    note: String::new(),
                    scope: scope_name(x["scope"].as_str().unwrap_or("")).into(),
                    standard: x["standard"].as_bool().unwrap_or(false),
                    body: Body::read(&x["body"]),
                    home: x["scope"].as_str().unwrap_or("").into(),
                    edit: x["canEdit"].as_bool().unwrap_or(false),
                    rev: x["rev"].as_i64().unwrap_or(0),
                };
                let list = d["items"].as_array().into_iter().flatten().map(one).collect();
                let standard = id(&d["standardId"]);
                me.card.forms.insert(key, Forms { list, standard, head: d });
                after(me, cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// カードに出す列（ロット番号は頭に出す）。隠す列は、覚えに無ければ一覧で隠した列。
    fn card_cols(&self) -> Vec<String> {
        let own = &tabs::memo(&self.ui_state, LAYOUTS)[self.card_key()];
        let list = |k: &str| own[k].as_array().map(|a| a.iter().filter_map(|c| Some(c.as_str()?.to_string())).collect::<Vec<_>>());
        let (order, l) = (list("order").unwrap_or_default(), self.layout());
        let all = l.arranged(&self.names, &self.lot);
        let hidden = list("hidden").unwrap_or_else(|| l.hidden(&self.names, &self.lot));
        let first = order.iter().filter(|c| all.contains(c)).cloned();
        let rest = all.iter().filter(|c| !order.contains(c)).cloned();
        first.chain(rest).filter(|c| *c != self.lot && !hidden.contains(c)).collect()
    }

    /// 選べる設計（置いた物 → 組み込み）。
    pub(super) fn designs(&self) -> Vec<Design> {
        let own = self.card.forms.get(&self.card_key()).map(|f| f.list.clone()).unwrap_or_default();
        own.into_iter().chain(builtins(&self.card_cols(), &self.cond.dates)).collect()
    }

    pub(super) fn ce_head(&self) -> &Value {
        self.card.forms.get(&self.card_key()).map_or(&Value::Null, |f| &f.head)
    }

    pub(super) fn design_now<'a>(&self, all: &'a [Design]) -> Option<&'a Design> {
        let key = self.card_key();
        let mine = tabs::memo(&self.ui_state, PICK)[&key].as_str().unwrap_or("").to_string();
        let std = self.card.forms.get(&key).map_or("", |f| f.standard.as_str());
        let by = |id: &str| all.iter().find(|d| !id.is_empty() && d.id == id);
        by(&mine).or(by(std)).or(by("b:standard"))
    }

    pub(super) fn design_pick(&mut self, id: &str, cx: &mut Cx) {
        let mut all = tabs::memo(&self.ui_state, PICK);
        if !all.is_object() {
            all = json!({});
        }
        all[self.card_key()] = json!(id);
        memo::set(cx, &mut self.ui_state, PICK, &all);
        self.card.pop = None;
        cx.notify();
    }

    fn fold_key(&self, id: &str) -> String {
        format!("{}|{id}", self.card_key())
    }

    fn card_fold(&mut self, id: &str, cx: &mut Cx) {
        let all = self.designs();
        let Some(d) = self.design_now(&all) else { return };
        let next = cards::fold(&tabs::memo(&self.ui_state, FOLD), &self.fold_key(&d.id), &d.body, id);
        memo::set(cx, &mut self.ui_state, FOLD, &next);
        cx.notify();
    }

    fn card_hides(&self) -> bool {
        tabs::memo(&self.ui_state, LAYOUTS)[self.card_key()]["hideEmpty"].as_bool().unwrap_or(false)
    }

    fn card_hide(&mut self, cx: &mut Cx) {
        let (key, on) = (self.card_key(), !self.card_hides());
        let mut all = tabs::memo(&self.ui_state, LAYOUTS);
        if !all.is_object() {
            all = json!({});
        }
        if !all[&key].is_object() {
            all[&key] = json!({});
        }
        all[&key]["hideEmpty"] = json!(on);
        memo::set(cx, &mut self.ui_state, LAYOUTS, &all);
        cx.notify();
    }

    fn card_diffs(&self) -> bool {
        tabs::memo(&self.ui_state, DIFF).as_bool().unwrap_or(false)
    }

    fn card_tab(&mut self, no: u32, by: isize, cx: &mut Cx) {
        let all = self.designs();
        let Some(d) = self.design_now(&all) else { return };
        let body = self.ce_of(no).map_or(&d.body, |e| &e.d.body).clone();
        let ts = body.tabs();
        let Some(c) = self.card.at(no).filter(|_| !ts.is_empty()) else { return };
        let now = body.tab_of(&c.tab);
        let k = ts.iter().position(|t| t.id == now).unwrap_or(0) as isize;
        c.tab = ts[(k + by).rem_euclid(ts.len() as isize) as usize].id.clone();
        cx.notify();
    }

    /* ---------- 見せる値 ---------- */

    pub(super) fn card_vms(&self) -> Vec<Vm> {
        if self.card.open.is_empty() {
            return Vec::new();
        }
        let (all, l) = (self.designs(), self.layout());
        let Some(d) = self.design_now(&all) else { return Vec::new() };
        let rows: Vec<&Value> = self.card.open.iter().map(|c| &c.row).collect();
        let mut diff = BTreeSet::new();
        if rows.len() > 1 && self.card_diffs() {
            let apart = |c: &String| rows.iter().map(|r| l.shown(r, c)).collect::<BTreeSet<_>>().len() > 1;
            diff = self.card_cols().into_iter().filter(apart).collect();
        }
        let shut = d.body.shut(&tabs::memo(&self.ui_state, FOLD)[self.fold_key(&d.id)]);
        let (hide, front) = (self.card_hides(), self.card.front().map(|c| c.no));
        let one = |c: &Card| {
            // 直しているカードは下書きを、畳まず・空欄も隠さずに出し、下に空いた段を足す
            let edit = self.ce_of(c.no).map(|e| &e.d.body);
            let (body, none) = (edit.unwrap_or(&d.body), BTreeSet::new());
            let (hide, shut) = if edit.is_some() { (false, &none) } else { (hide, &shut) };
            let calc = |x: &str| self.ce_calc(x, &c.row);
            let see = Seen { text: &|k| l.shown(&c.row, k), label: &|k| l.label(k).to_string(), calc: &calc, diff: &diff, hide };
            let (cells, rows) = cards::cells(body, &c.tab, shut, &see);
            let rows = if edit.is_some() { rows + MORE } else { rows };
            let now = body.tab_of(&c.tab);
            let held = |id: &str| body.in_tab(id).iter().filter(|it| it.kind != Kind::Section).count();
            let lot = raw(&c.row, &self.lot);
            let sub = match c.idx {
                Some(i) => format!("{} / {} 行目", num((i + 1) as f64), num(self.pages.count as f64)),
                None if self.narrowed() => "検索・絞り込みで一覧から外れた行です（開いたときの値）".into(),
                None => "いまの一覧にない行です（開いたときの値）".into(),
            };
            Vm {
                lot: if lot.trim().is_empty() { "（ロット番号なし）".into() } else { lot },
                sub,
                row: c.idx.map_or(String::new(), |i| format!("{} 行目", num((i + 1) as f64))),
                pinned: c.pinned,
                front: front == Some(c.no),
                sibs: if c.sibs.len() > 1 { c.sibs.clone() } else { Vec::new() },
                tabs: body.tabs().iter().map(|t| (t.name.clone(), held(&t.id), t.id == now)).collect(),
                edit: self.ce_vm(c.no),
                tab_ids: body.tabs().iter().map(|t| t.id.clone()).collect(),
                design: self.ce_of(c.no).map_or(&d.name, |e| &e.d.from.name).clone(),
                hide,
                cells,
                rows,
                body: Body { items: Vec::new(), tabs: Vec::new(), ..body.clone() },
            }
        };
        self.card.open.iter().map(one).collect()
    }

    /* ---------- 引く ---------- */

    fn card_grab(&self, no: u32, edge: &'static str, cx: &mut Cx) -> Hand {
        Box::new(cx.listener(move |me, e: &MouseDownEvent, _, cx| {
            cx.stop_propagation();
            me.card.grab = me.card.at(no).map(|c| (no, edge, e.position, c.rect));
            cx.notify();
        }))
    }

    fn card_drag(&mut self, (x, y): (f32, f32), w: &Window, cx: &mut Cx) {
        let Some((no, edge, from, r)) = self.card.grab else { return };
        let others = self.card.open.iter().filter(|c| c.no != no).map(|c| c.rect);
        let f = Frame::new(screen(w), HEADER_H, cards::LEAST).beside(others);
        if let Some(c) = self.card.at(no) {
            c.rect = dragged(r, edge, (x - from.x.as_f32(), y - from.y.as_f32()), &f);
        }
        cx.notify();
    }

    fn card_drop(&mut self, cx: &mut Cx) {
        let Some((no, ..)) = self.card.grab.take() else { return };
        if let Some(r) = self.card.at(no).map(|c| c.rect) {
            self.card_keep(r, cx);
        }
        cx.notify();
    }

    /* ---------- 一覧の側 ---------- */

    /// カードに出している行の印（前のカードの行は琥珀）。
    pub(super) fn card_line(&self, i: usize, sx: f32) -> Option<Div> {
        self.card.open.iter().find(|c| c.idx == Some(i))?;
        let front = self.card.front().is_some_and(|c| c.idx == Some(i));
        let c = hex(if front { FRONT } else { pal::H_INPUT });
        let bar = div().absolute().top_0().bottom_0().left(u(sx)).w(u(4.)).bg(c);
        Some(div().absolute().inset_0().border_t_2().border_b_2().border_color(c).child(bar))
    }

    /// カードの棚が取る高さ（2 枚以上のとき。1 枚のときの手は、カードの頭に全部ある）。
    pub(super) fn card_takes(&self) -> f32 {
        if self.card.open.len() > 1 {
            BAND
        } else {
            0.
        }
    }

    /// 棚: 開いているカードの札（押すと前へ・残す・閉じる）と、並べる・違いを強調・全部閉じる。
    pub(super) fn card_band(&self, cx: &mut Cx) -> Option<Div> {
        let n = self.card.open.len();
        if n < 2 {
            return None;
        }
        let front = self.card.front().map(|c| c.no);
        let word = line(format!("カード {n} 枚")).flex_none().text_size(u(12.5)).font_weight(FontWeight::EXTRA_BOLD);
        let mut d = Row::new(div().flex().flex_none().items_center().gap(u(6.)).h(u(BAND - 6.)).mb(u(6.)).px(u(10.)).rounded(u(8.)))
            .child(word.text_color(hex(pal::H_META)), None);
        for (k, c) in self.card.open.iter().enumerate() {
            let (no, on, pinned) = (c.no, front == Some(c.no), c.pinned);
            let lot = raw(&c.row, &self.lot);
            let lot = if lot.trim().is_empty() { "（ロット番号なし）".to_string() } else { lot };
            let lot = c.idx.map_or(lot.clone(), |i| format!("{lot}・{} 行目", num((i + 1) as f64)));
            let id = |a: &str| SharedString::from(format!("{a}{no}"));
            let pin = div().id(id("sh-pin")).flex().items_center().pl(u(8.)).pr(u(4.)).h_full().cursor_pointer();
            let pin = pin
                .child(pin_icon(13., hex(if pinned { pal::H_INPUT } else { pal::MUTED }), pinned))
                .tooltip(tip(pin_tip(pinned)))
                .on_click(cx.listener(move |me, _, _, cx| me.card_pin(no, cx)));
            let name = div().id(id("sh-front")).flex().items_center().px(u(4.)).h_full().cursor_pointer().child(line(lot));
            let name = name.tooltip(tip("このカードを前に出します")).on_click(cx.listener(move |me, _, w, cx| me.card_front(no, w, cx)));
            let x = div().id(id("sh-x")).flex().items_center().pl(u(4.)).pr(u(9.)).h_full().cursor_pointer().child("×");
            let x = x.text_color(hex(pal::MUTED)).tooltip(tip("このカードを閉じます"));
            let x = x.on_click(cx.listener(move |me, _, _, cx| me.card_close(no, cx)));
            let chip = div().flex().flex_none().items_center().h(u(26.)).rounded(u(999.)).border(px(if on { 2. } else { 1. }));
            let chip = chip.border_color(hex(if on { pal::H_INPUT } else { 0xc9d8e8 })).bg(hex(pal::SURFACE)).text_size(u(fs::SM));
            let chip = chip.font_weight(FontWeight::BOLD).text_color(hex(pal::H_INPUT));
            let key = k.to_string();
            let chip = Row::new(chip)
                .child(pin, Some(probe::id("sh-pin", Some(&key))))
                .child(name, Some(probe::id("sh-front", Some(&key))))
                .child(x, Some(probe::id("sh-x", Some(&key))));
            d = d.child(chip.sideways().done(), None);
        }
        let btn = |id: &'static str, on: bool| {
            let d =
                div().id(id).flex().flex_none().items_center().gap(u(5.)).h(u(26.)).px(u(10.)).rounded(u(7.)).border_1().cursor_pointer();
            let d =
                d.border_color(hex(if on { pal::AMBER_LINE } else { pal::LINE })).bg(hex(if on { pal::AMBER_SOFT } else { pal::SURFACE }));
            d.text_size(u(fs::SM))
                .when(on, |d| d.text_color(hex(pal::AMBER_INK)).font_weight(FontWeight::BOLD))
                .hover(|s| s.border_color(hex(pal::H_INPUT)))
        };
        let open = self.card.pop == Some(Pop::Lays);
        let lays = btn("sh-lay", false)
            .child(lay_pic("row", 22., 14.))
            .child(line("並べる"))
            .child(line(if open { "▲" } else { "▼" }).text_size(u(8.)).text_color(hex(pal::MUTED)))
            .on_click(cx.listener(|me, _, _, cx| me.card_pop(Pop::Lays, cx)));
        let lays = Row::new(div().relative().flex_none()).child(lays, Some("sh-lay".into())).done();
        let lays = lays.children(open.then(|| self.lays_box(cx)));
        let diff = btn("sh-diff", self.card_diffs()).child(line("違いを強調")).tooltip(tip("カードどうしで値が違う項目に印を付けます"));
        let diff = diff.on_click(cx.listener(|me, _, _, cx| {
            let on = !me.card_diffs();
            memo::set(cx, &mut me.ui_state, DIFF, &json!(on));
            cx.notify();
        }));
        let all = btn("sh-all", false).child(line("全部閉じる")).on_click(cx.listener(|me, _, _, cx| {
            me.ce_leave(Leave::All, cx);
        }));
        let d = d.child(div().flex_1(), None).child(lays, None).child(diff, Some("sh-diff".into())).child(all, Some("sh-all".into()));
        Some(d.sideways().done().bg(hex(0xf4f8fc)))
    }

    pub(super) fn card_pop(&mut self, p: Pop, cx: &mut Cx) {
        self.card.pop = if self.card.pop == Some(p) { None } else { Some(p) };
        cx.notify();
    }

    fn card_pin(&mut self, no: u32, cx: &mut Cx) {
        if let Some(c) = self.card.at(no) {
            c.pinned = !c.pinned;
        }
        cx.notify();
    }

    fn card_front(&mut self, no: u32, w: &mut Window, cx: &mut Cx) {
        self.card.raise(no);
        if let Some(c) = self.card.at(no) {
            let (f, i) = (c.focus.clone(), c.idx);
            w.focus(&f, cx);
            if let Some(i) = i {
                self.card_follow(i);
            }
        }
        cx.notify();
    }

    /// 並べ方を絵で選ぶ面。
    fn lays_box(&self, cx: &mut Cx) -> AnyElement {
        let mut row = Row::new(div().flex().gap(u(6.)));
        for (k, name, note) in cards::LAYS {
            let d = div().id(k).flex().flex_col().items_center().gap(u(6.)).w(u(88.)).py(u(8.)).rounded(u(8.)).border_1();
            let d = d.border_color(hex(pal::LINE)).cursor_pointer().hover(|s| s.border_color(hex(pal::H_INPUT)).bg(hex(pal::INPUT_SOFT)));
            let d = d.child(lay_pic(k, 46., 30.)).child(line(name).text_size(u(12.))).tooltip(tip(note));
            row = row.child(d.on_click(cx.listener(move |me, _, w, cx| me.card_tile(k, w, cx))), Some(probe::id("lay", Some(k))));
        }
        let head = div().pb(u(8.)).text_size(u(13.)).font_weight(FontWeight::EXTRA_BOLD).child("並べ方");
        let body = pop_box(500.).id("lay-pop").occlude().p(u(10.)).child(head).child(row.sideways().done());
        let body = body.on_mouse_down_out(self.pop_off("sh-lay", cx));
        div().absolute().right_0().top(u(28.)).child(drop_list(26., body, 3)).into_any_element()
    }

    /// 面の外を押したら閉じる（開いたボタンの上は、ボタンに任せる）。
    pub(super) fn pop_off(&self, btn: impl Into<SharedString>, cx: &mut Cx) -> Hand {
        let btn = btn.into();
        Box::new(cx.listener(move |me, e: &MouseDownEvent, _, cx| {
            let b = cx.try_global::<probe::Probes>().and_then(|p| p.0.get(btn.as_ref()).copied());
            if !b.is_some_and(|b| b.contains(&e.position)) {
                me.card.pop = None;
                cx.notify();
            }
        }))
    }

    /* ---------- カードの窓 ---------- */

    pub(super) fn card_boxes(&mut self, w: &mut Window, cx: &mut Cx) -> Option<AnyElement> {
        if let Some(no) = self.card.start.take() {
            self.ce_start(no, w, cx);
        }
        if std::mem::take(&mut self.card.refocus) {
            let next = self.card.front().map_or(&self.focus, |c| &c.focus).clone();
            w.focus(&next, cx);
        }
        if self.card.open.is_empty() {
            return None;
        }
        let see = screen(w);
        if std::mem::replace(&mut self.card.screen, see) != see {
            self.card.open.iter_mut().for_each(|c| c.rect = inside(c.rect, see, HEADER_H));
        }
        let vms = self.card_vms();
        let mut order: Vec<usize> = (0..self.card.open.len()).collect();
        order.sort_by_key(|k| self.card.open[*k].z);
        let mut out = div().absolute().inset_0();
        for k in order {
            out = out.child(self.card_box(k, &vms[k], w, cx));
        }
        out = out.children(self.ce_side(&vms, w, cx));
        if self.ce_dragging() {
            out = out.child(self.ce_listen(cx));
        }
        if self.card.grab.is_some() {
            let (a, b) = (cx.entity(), cx.entity());
            let moved = move |x: f32, y: f32, held: bool, w: &mut Window, cx: &mut gpui::App| {
                a.update(cx, |me, cx| if held { me.card_drag((x, y), w, cx) } else { me.card_drop(cx) })
            };
            out = out.child(listen(moved, move |_, cx| b.update(cx, |me, cx| me.card_drop(cx))));
        }
        Some(out.into_any_element())
    }

    fn card_box(&self, k: usize, vm: &Vm, w: &Window, cx: &mut Cx) -> Div {
        let c = &self.card.open[k];
        let (no, (x, y, cw, ch)) = (c.no, c.rect);
        let edge = if vm.pinned || vm.front && self.card.open.len() > 1 { pal::H_INPUT } else { 0x9fb4c2 };
        let tabs = !vm.tabs.is_empty();
        let edit = self.ce_of(no);
        let foot = if edit.is_some() { Self::ce_bar_high(cw) } else { FOOT };
        let high = ch - 2. - HEAD - foot - if tabs { TABS } else { 0. };
        div()
            .absolute()
            .left(u(x))
            .top(u(y - HEADER_H))
            .w(u(cw))
            .h(u(ch))
            .flex()
            .flex_col()
            .occlude()
            .track_focus(&c.focus)
            .capture_any_mouse_down(cx.listener(move |me, _, w, cx| {
                me.card.raise(no);
                if let Some(c) = me.card.at(no) {
                    w.focus(&c.focus.clone(), cx);
                }
                cx.notify();
            }))
            // 描き直す前に放しても、掴んだままにしない
            .on_mouse_up(MouseButton::Left, cx.listener(|me, _, _, cx| me.ce_drop(cx)))
            .on_key_down(cx.listener(move |me, e: &KeyDownEvent, w, cx| {
                if me.card_key_down(no, e, w, cx) {
                    cx.stop_propagation();
                }
            }))
            .bg(hex(pal::SURFACE))
            .border_1()
            .border_color(hex(edge))
            .rounded(u(12.))
            .overflow_hidden()
            .shadow(vec![drop_shadow(0., 22., 60., alpha(0x0a1e2d, 0.32))])
            .text_size(u(13.))
            .text_color(hex(pal::INK))
            .child(self.card_head(k, vm, w, cx))
            .children(tabs.then(|| self.card_tabs(k, vm, w, cx)))
            .child(self.card_body(k, vm, (cw - 2., high), w, cx))
            .child(match edit {
                Some(e) => self.ce_bar(e, cw, w, cx),
                None => self.card_foot(k, vm, w, cx),
            })
            .child(corner())
            .children(edges(|d, e| d.on_mouse_down(MouseButton::Left, self.card_grab(no, e, cx))))
    }

    /// 頭: ロット番号・何行目・同じロットの行・残す・前後・閉じる。
    fn card_head(&self, k: usize, vm: &Vm, w: &Window, cx: &mut Cx) -> Div {
        let c = &self.card.open[k];
        let show = Head::fit(vm, self.card.open.len(), c.rect.2, w);
        let (no, n, key) = (c.no, self.card.open.len(), k.to_string());
        let stop = |d: Stateful<Div>| d.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
        let eid = |a: &str| SharedString::from(format!("{a}{no}"));
        let named = |a: &str| Some(probe::id(a, Some(&key)));
        let faint = alpha(pal::ON_FILL, 0.86);
        let sub = line(vm.sub.clone()).min_w_0().text_size(u(12.5)).text_color(faint);
        let mut d = Row::new(float_head().h(u(HEAD)).gap(u(10.)).pl(u(14.)).pr(u(8.)))
            .child(line(vm.lot.clone()).flex_none().text_size(u(18.)).font_weight(FontWeight::BOLD), named("cd-lot"));
        if show.of {
            d = d.child(line(format!("{} / {n} 枚", k + 1)).flex_none().text_size(u(12.)).text_color(faint), None);
        }
        if show.sub {
            d = d.child(sub, None);
        } else if show.row && !vm.row.is_empty() {
            d = d.child(line(vm.row.clone()).flex_none().text_size(u(12.5)).text_color(faint), None);
        }
        if show.sibs > 0 {
            // 多いときは、いま見ている行のまわりだけ
            let at = vm.sibs.iter().position(|i| c.idx == Some(*i)).unwrap_or(0);
            let from = at.saturating_sub(show.sibs / 2).min(vm.sibs.len().saturating_sub(show.sibs));
            let mut s = Row::new(div().flex().flex_none().items_center().gap(u(4.)));
            if show.word {
                s = s.child(line(format!("同じロット {} 行", vm.sibs.len())).text_size(u(12.)).text_color(faint), None);
            }
            for (j, i) in vm.sibs.iter().copied().enumerate().skip(from).take(show.sibs) {
                let on = c.idx == Some(i);
                let b = stop(div().id((eid("cd-sib"), j))).flex().items_center().justify_center().h(u(24.)).min_w(u(26.)).px(u(6.));
                let b =
                    b.rounded(u(999.)).border_1().border_color(alpha(pal::ON_FILL, 0.5)).text_size(u(12.5)).font_weight(FontWeight::BOLD);
                let b = if on { b.bg(hex(pal::SURFACE)).text_color(hex(pal::H_INPUT)) } else { b.bg(alpha(pal::ON_FILL, 0.12)) };
                let b = b.cursor_pointer().child(format!("{}", j + 1)).tooltip(tip(format!("一覧の {} 行目", num((i + 1) as f64))));
                let b = b.on_click(cx.listener(move |me, _, _, cx| me.card_set(no, i, cx)));
                s = s.child(b, Some(probe::id("cd-sib", Some(&format!("{k}|{}", j + 1)))));
            }
            d = d.child(s.sideways().done(), None);
        }
        let pin = stop(round_btn(eid("cd-pin"), "", vm.pinned))
            .when(show.pin, |d| d.w_auto().px(u(11.)))
            .text_size(u(12.5))
            .font_weight(FontWeight::BOLD);
        let ink = if vm.pinned { pal::H_INPUT } else { pal::ON_FILL };
        let pin = pin
            .child(pin_icon(14., hex(ink), vm.pinned))
            .children(show.pin.then(|| line(if vm.pinned { "残しています" } else { "残す" }).ml(u(5.))));
        let pin = pin.text_color(hex(ink));
        let pin = pin.tooltip(tip(pin_tip(vm.pinned))).on_click(cx.listener(move |me, _, _, cx| me.card_pin(no, cx)));
        // 一覧でロット番号を押したときと同じ（計算へ取り込む）
        let lot = vm.lot.clone();
        let go = stop(round_btn(eid("cd-pick"), if show.calc { "計算画面で開く" } else { "計算" }, false));
        let go = go.w_auto().px(u(11.)).text_size(u(12.5)).font_weight(FontWeight::BOLD).whitespace_nowrap();
        let go = go.tooltip(tip("一覧でロット番号を押したときと同じく、計算画面でこのロットを取り込みます"));
        let go = go.on_click(cx.listener(move |_, _, _, cx| cx.emit(super::list::Ev::Lot(lot.clone()))));
        let go = (!vm.lot.starts_with("（ロット番号なし")).then_some(go);
        let at = c.wait.or(c.idx);
        let step = |a: &str, label: &'static str, words: &'static str, by: isize, ok: bool, cx: &mut Cx| {
            let b = stop(round_btn(eid(a), label, false)).text_size(u(11.)).tooltip(tip(words));
            if ok {
                b.on_click(cx.listener(move |me, _, _, cx| me.card_step(no, by, cx)))
            } else {
                b.opacity(0.4).cursor(gpui::CursorStyle::Arrow)
            }
        };
        let back = step("cd-prev", "◀", "一覧の前の行（←）", -1, at.is_some_and(|i| i > 0), cx);
        let next = step("cd-next", "▶", "一覧の次の行（→）", 1, at.is_some_and(|i| i + 1 < self.pages.count), cx);
        let x = stop(round_btn(eid("cd-x"), "×", false)).tooltip(tip("このカードを閉じる（Esc）"));
        let x = x.on_click(cx.listener(move |me, _, _, cx| me.card_close(no, cx)));
        let d = d.child(div().flex_1(), None).child(pin, named("cd-pin"));
        let d = match go {
            Some(g) => d.child(g, named("cd-pick")),
            None => d,
        };
        let d = d.child(back, named("cd-prev")).child(next, named("cd-next"));
        d.child(x, named("cd-x")).sideways().done().on_mouse_down(MouseButton::Left, self.card_grab(no, "move", cx))
    }

    fn card_tabs(&self, k: usize, vm: &Vm, w: &Window, cx: &mut Cx) -> Div {
        let no = self.card.open[k].no;
        let edit = vm.edit.is_some();
        let row = div().flex().flex_none().h(u(TABS)).px(u(10.)).border_b_1().border_color(hex(pal::LINE)).overflow_hidden();
        let mut row = Row::new(row);
        for (i, ((name, n, on), id)) in vm.tabs.iter().zip(&vm.tab_ids).enumerate() {
            let (ink, line_c) = if *on { (pal::H_INPUT, hex(pal::H_INPUT)) } else { (pal::RO_INK, alpha(pal::SURFACE, 0.)) };
            let count = div().px(u(7.)).rounded(u(999.)).text_size(u(11.5)).font_weight(FontWeight::EXTRA_BOLD).child(num(*n as f64));
            let count = if *on {
                count.bg(hex(pal::H_INPUT)).text_color(hex(pal::ON_FILL))
            } else {
                count.bg(hex(pal::INPUT_SOFT)).text_color(hex(pal::H_INPUT))
            };
            if let Some(f) = self.ce_tab_field(id, w, cx).filter(|_| edit) {
                row = row.child(div().px(u(6.)).child(f), Some("ce-tabname".into()));
                continue;
            }
            let id = id.clone();
            let t = div().id((SharedString::from(format!("cd-tab{no}")), i)).flex().items_center().gap(u(6.)).h_full().px(u(12.));
            let t = t.border_b_3().border_color(line_c).text_size(u(13.5)).text_color(hex(ink)).cursor_pointer();
            let t = t.when(*on, |t| t.font_weight(FontWeight::EXTRA_BOLD)).hover(|s| s.bg(hex(pal::INPUT_SOFT)));
            let t = t.child(line(name.clone())).child(count).tooltip(tip("Ctrl＋PageUp／PageDown で隣のタブ"));
            let t = t.on_click(cx.listener(move |me, _, _, cx| {
                if let Some(c) = me.card.at(no) {
                    c.tab = id.clone();
                    c.scroll.set_offset(Point::default());
                }
                cx.notify();
            }));
            row = row.child(t, Some(probe::id("cd-tab", Some(&format!("{k}|{name}")))));
            if edit && *on {
                // いまのタブだけに、名前を変える・外すを付ける
                let small = |id: &'static str, t: &'static str| {
                    let d = div().id(id).flex().items_center().h_full().px(u(6.)).text_size(u(12.)).cursor_pointer();
                    let d = d.border_b_3().border_color(alpha(pal::SURFACE, 0.));
                    d.text_color(hex(pal::MUTED)).hover(|s| s.bg(hex(pal::INPUT_SOFT)).text_color(hex(pal::INK))).child(line(t))
                };
                let (a, b) = (vm.tab_ids[i].clone(), vm.tab_ids[i].clone());
                let name = small("ce-tabre", "名前を変える").tooltip(tip("このタブの名前を変えます"));
                let name = name.on_click(cx.listener(move |me, _, w, cx| me.ce_rename(&a, w, cx)));
                let x = small("ce-tabx", "×").tooltip(tip("このタブを外します（中の項目は隣のタブへ移ります）"));
                let x = x.on_click(cx.listener(move |me, _, _, cx| me.ce_drop_tab(&b, cx)));
                row = row.child(name, Some("ce-tabre".into())).child(x, Some("ce-tabx".into()));
            }
        }
        if edit && vm.tabs.len() < ce::TABS {
            let add =
                div().id("ce-tab").flex().items_center().h_full().px(u(12.)).text_size(u(13.)).cursor_pointer().child(line("＋ タブ"));
            let add = add.border_b_3().border_color(alpha(pal::SURFACE, 0.));
            let add = add.font_weight(FontWeight::BOLD).text_color(hex(pal::H_INPUT)).hover(|s| s.bg(hex(pal::INPUT_SOFT)));
            row = row.child(add.on_click(cx.listener(|me, _, w, cx| me.ce_add_tab(w, cx))), Some("ce-tab".into()));
        }
        row.sideways().done()
    }

    fn card_foot(&self, k: usize, vm: &Vm, w: &Window, cx: &mut Cx) -> Div {
        let (no, key, wide) = (self.card.open[k].no, k.to_string(), self.card.open[k].rect.2);
        // 狭いカードでは「デザイン」の字を省き、選ぶ欄を縮める（「デザインを直す」がカードの外へ出ない）
        let (named, pick_w) = (wide >= 560., (wide - 284.).clamp(110., 200.));
        let open = self.card.pop == Some(Pop::Design(no));
        let all = if open { self.designs() } else { Vec::new() };
        let sel = select_box(vm.design.clone(), open).id(SharedString::from(format!("cd-design{no}"))).w(u(pick_w)).cursor_pointer();
        let sel = sel.on_click(cx.listener(move |me, _, _, cx| me.card_pop(Pop::Design(no), cx)));
        let field = probe::id("cd-design", Some(&key));
        let mut d = Row::new(div().relative().flex_none()).child(sel, Some(field.clone())).done();
        if open {
            let mut list = Row::new(div().flex().flex_col());
            let mut group = false;
            for x in &all {
                let own = !x.id.starts_with("b:");
                if own != group || list_starts(&all, x) {
                    list = list.child(select_group(if own { "置いたデザイン" } else { "組み込み" }), None);
                }
                group = own;
                let id = x.id.clone();
                let note = if own { format!("{}{}", x.scope, if x.standard { "・★標準" } else { "" }) } else { x.note.clone() };
                let on = x.name == vm.design && self.design_now(&all).is_some_and(|n| n.id == x.id);
                let opt = select_opt(x.name.clone(), on).id(SharedString::from(format!("cdd-{}", x.id))).cursor_pointer();
                let opt = opt.child(line(note).flex_none().text_size(u(11.5)).font_weight(FontWeight::NORMAL).text_color(hex(pal::MUTED)));
                let opt = opt.on_click(cx.listener(move |me, _, _, cx| me.design_pick(&id, cx)));
                list = list.child(opt, Some(format!("opt:{field}|{}", x.name).into()));
            }
            let high = rows_high(w, 60., 0.).min(520.);
            let list = long_list(div().id("cd-designs").child(list.done()), &self.card.pick, high);
            let list = select_list().id("cd-design-pop").occlude().w(u(430.)).child(list).on_mouse_down_out(self.pop_off(field, cx));
            d = d.child(div().absolute().left_0().top(u(32.)).child(drop_list(30., list, 3)));
        }
        let word = |t: &'static str| line(t).flex_none().text_size(u(fs::SM)).font_weight(FontWeight::BOLD).text_color(hex(pal::MUTED));
        let hide = div().id(SharedString::from(format!("cd-hide{no}"))).flex().items_center().gap(u(6.)).cursor_pointer();
        let hide = hide.child(checkbox(vm.hide, false, false)).child(line("空欄を隠す"));
        let hide = hide.tooltip(tip("値の無い項目を出さず、空いた段を詰めます")).on_click(cx.listener(|me, _, _, cx| me.card_hide(cx)));
        let row = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(u(8.))
            .h(u(FOOT))
            .pl(u(PAD.0))
            // 右下の角は、大きさを変えるつまみの分を空ける
            .pr(u(18.))
            .border_t_1()
            .border_color(hex(pal::LINE))
            .rounded_b(u(11.));
        let mut row = Row::new(row.bg(hex(pal::SURFACE_2)));
        if named {
            row = row.child(word("デザイン"), None);
        }
        let row = row.child(d, None);
        let edit = ghost_btn("デザインを直す").h(u(28.)).px(u(11.)).id(SharedString::from(format!("cd-edit{no}"))).cursor_pointer();
        let edit = edit.tooltip(tip("項目の場所・大きさ・見た目を、このカードの上で直します"));
        let edit = edit.on_click(cx.listener(move |me, _, w, cx| me.ce_start(no, w, cx)));
        let row = row.child(hide, Some(probe::id("cd-hide", Some(&key)))).child(div().flex_1(), None);
        row.child(edit, Some(probe::id("cd-edit", Some(&key)))).sideways().done()
    }

    /* ---------- 項目 ---------- */

    /// 項目を置く寸法（中の幅と高さは、カードの大きさから）。
    pub(super) fn card_plan(&self, k: usize, vm: &Vm) -> Plan {
        let (c, b) = (&self.card.open[k], &vm.body);
        let (cw, ch) = (c.rect.2 - 2., c.rect.3);
        let foot = if vm.edit.is_some() { Self::ce_bar_high(c.rect.2) } else { FOOT };
        let high = ch - 2. - HEAD - foot - if vm.tabs.is_empty() { 0. } else { TABS };
        let gap: f32 = match b.theme.density.as_str() {
            "compact" => 4.,
            "roomy" => 12.,
            _ => 8.,
        };
        // 狭いカードでは、余白を詰めて値の幅を取る
        let (side, gx) = if cw < 480. { (8., gap.min(4.)) } else { (PAD.0, gap) };
        // 枠の線に名前を乗せる形は、1 段目の名前の分を上に空ける
        let top = PAD.1 + if vm.cells.iter().any(|x| x.y == 0 && x.it.st.lab == "legend") { 6. } else { 0. };
        let tops = cards::tops(&vm.cells, vm.rows, b.row as f32, gap);
        let all = (tops[vm.rows] - gap).max(0.) + PAD.1 + top;
        // 送り棒の溝は、はみ出すときだけ空ける
        let wide = cw - 2. * side - if all > high { 10. } else { 0. };
        let unit = (wide + gx) / b.cols.max(1) as f32;
        Plan { side, gx, gap, top, unit, tops, row: b.row as f32 + gap, all }
    }

    fn card_body(&self, k: usize, vm: &Vm, (cw, high): (f32, f32), w: &Window, cx: &mut Cx) -> Div {
        let (c, b, p) = (&self.card.open[k], &vm.body, self.card_plan(k, vm));
        let Plan { side, gx, gap, top, unit, all, .. } = p;
        let edit = vm.edit.is_some();
        let mut inner = Row::new(div().relative().w(u(cw - 10.)).h(u(if edit { all.max(high) } else { all })));
        inner = inner.child(div().absolute().inset_0().children(edit.then(|| self.ce_grid(&p, b.cols, vm.cells.is_empty()))), None);
        for x in &vm.cells {
            let it = &x.it;
            let (from, to) = (p.at(x.y), p.at((x.y + it.h.max(1)).min(vm.rows)));
            let size = (unit * it.w.max(1) as f32 - gx, to - from - gap);
            let d = self.card_cell(k, x, b, size, w, cx);
            let d = div().absolute().left(u(side + unit * it.x as f32)).top(u(top + from)).w(u(size.0)).h(u(size.1)).child(d);
            let d = d.children(edit.then(|| self.ce_grip(k, it, cx)));
            let name = if it.kind == Kind::Section { &x.text } else { &x.label };
            inner = inner.child(d, Some(probe::id("cv", Some(&format!("{k}|{name}")))));
        }
        let inner = inner.child(div().children(self.ce_ghost(&p).filter(|_| edit)), None);
        let none = (vm.cells.is_empty() && !edit).then(|| div().p(u(18.)).text_color(hex(pal::MUTED)).child("値のある項目がありません。"));
        let list = div().id(SharedString::from(format!("cd-body{}", c.no))).h(u(high)).child(inner.done()).children(none);
        div().flex_none().h(u(high)).bg(hex(pal::SURFACE_2)).child(long_list(list, &c.scroll, high))
    }

    fn card_cell(&self, k: usize, x: &Cell, b: &Body, size: (f32, f32), w: &Window, cx: &mut Cx) -> AnyElement {
        let (it, st) = (&x.it, &x.it.st);
        let acc = accent_of(&b.theme.accent);
        let r = b.theme.radius as f32;
        let ink = if st.color.is_empty() { None } else { Some(ink_of(&st.color)) };
        if it.kind == Kind::Section {
            let size = match st.fs.as_str() {
                "s" => 11.5,
                "l" => 15.,
                "xl" => 17.,
                _ => 12.5,
            };
            let d = div().size_full().flex().items_end().line_height(u(size * 1.25));
            let h = aligned(div().flex().w_full(), &st.align)
                .items_center()
                .gap(u(6.))
                .pb(u(3.))
                .px(u(2.))
                .border_b_2()
                .border_color(hex(mix(pal::SURFACE_2, acc, 0.35)));
            let h = h.text_size(u(size)).font_weight(FontWeight::EXTRA_BOLD).text_color(hex(ink.unwrap_or(acc)));
            let Some(open) = x.open else { return d.child(h.child(line(x.text.clone()))).into_any_element() };
            let id = it.id.clone();
            let held = x.held.filter(|_| !open).map(|n| {
                line(format!("{n} 項目を畳んでいます")).text_size(u(11.5)).font_weight(FontWeight::NORMAL).text_color(hex(pal::MUTED))
            });
            let h = h.id(SharedString::from(format!("cd-fold{k}-{id}"))).cursor_pointer().hover(|s| s.bg(hex(pal::INPUT_SOFT)));
            // 直している間は開いて見せるので、はじめは畳む印を字で添える
            let shut = (it.shut && self.ce_of(self.card.open[k].no).is_some())
                .then(|| line("はじめは畳む").text_size(u(11.5)).font_weight(FontWeight::NORMAL).text_color(hex(pal::MUTED)));
            let h = h.child(line(if open { "▼" } else { "▶" }).text_size(u(9.))).child(line(x.text.clone())).children(held).children(shut);
            let h = h.tooltip(tip("押すたびに畳む・開く（この PC に覚えます）"));
            return d.child(h.on_click(cx.listener(move |me, _, _, cx| me.card_fold(&id, cx)))).into_any_element();
        }
        let (px_, thick): (f32, f32) = (
            match b.theme.density.as_str() {
                "compact" => 6.,
                "roomy" => 14.,
                _ => 12.,
            },
            if st.border == "strong" { 2. } else { 1. },
        );
        // 細い項目は、左右の余白より値を 1 行で見せることを取る
        let px_ = if size.0 < 145. {
            4.
        } else if size.0 < 190. {
            px_.min(6.)
        } else {
            px_
        };
        let boxed = div().relative().size_full().flex().px(u(px_)).rounded(u(r));
        let boxed = match st.border.as_str() {
            // 両端に置いて枠の無い項目は、下の線で名前と値をつなぐ
            "none" if st.lab == "spread" => boxed.border_b_1().border_color(hex(pal::LINE)).rounded(u(0.)),
            "none" => boxed,
            "strong" => boxed.bg(hex(bg_of(&st.bg))).border_2().border_color(hex(acc)),
            _ => boxed.bg(hex(bg_of(&st.bg))).border_1().border_color(hex(pal::LINE)),
        };
        // 枠の線に名前を乗せる形は、線を先に描く（GPUI は枠を中身の後に描くので、名前の字を線が横切る）
        let boxed = if st.lab == "legend" && st.border != "none" {
            let (c, w) = if st.border == "strong" { (acc, 2.) } else { (pal::LINE, 1.) };
            let ring = div().absolute().inset_0().rounded(u(r)).border(px(w)).border_color(hex(c));
            boxed.border(px(0.)).child(ring)
        } else {
            boxed
        };
        // いちばん先に見る赤い項目と、ほかのカードと違う項目は左に線
        let bar = if x.diff { Some(pal::ACCENT) } else { (st.color == "red" && it.kind == Kind::Field).then_some(pal::DANGER) };
        // 線が字に触れない余白
        let left = if bar.is_some() { px_.max(9.) } else { px_ };
        let boxed = boxed
            .pl(u(left))
            .children(bar.map(|c| div().absolute().left(u(-1.)).top(u(r.min(6.))).bottom(u(r.min(6.))).w(u(4.)).rounded(u(2.)).bg(hex(c))));
        if it.kind == Kind::Text {
            return aligned(boxed, &st.align)
                .items_center()
                .child(part_of(div().min_w_0(), st).when(st.bold, |d| d.font_weight(FontWeight::BOLD)).child(x.text.clone()))
                .into_any_element();
        }
        let label = |size: f32| {
            let l = div().flex().flex_none().min_w_0().items_center().gap(u(6.)).text_size(u(size)).font_weight(FontWeight::BOLD);
            let word = if st.lab == "inline" { format!("{}：", x.label) } else { x.label.clone() };
            l.text_color(hex(pal::MUTED)).child(line(word).min_w_0().text_ellipsis()).children(x.diff.then(diff_chip))
        };
        if it.kind == Kind::Dates {
            return boxed.flex_col().justify_center().gap(u(4.)).child(label(12.)).child(date_row(x, acc, st)).into_any_element();
        }
        let (body, cut) = value_box(x, st, acc, (size.0 - left - px_ - 2. * thick, size.1 - 2. * thick - 3.), &label, w, boxed);
        // 縮めた・折り返した値は、指を置くと元の字で読める
        let words = format!("{}: {}", x.label, x.text);
        body.id(SharedString::from(format!("cv{k}-{}", it.id))).when(cut, |d| d.tooltip(tip(words))).into_any_element()
    }
}

/// 頭に出す物。狭いカードでは、ほかでも分かる物から省く（枚数 → 何行目 → 「残す」の字 → 「同じロット」の字 → 行の札）。
/// 右のボタン（残す・前・次・閉じる）は必ず残す。
struct Head {
    of: bool,
    sub: bool,
    /// sub を省いても残す、短い「5 行目」
    row: bool,
    pin: bool,
    /// 「計算画面で開く」を省かずに書くか（省けば「計算」）
    calc: bool,
    word: bool,
    sibs: usize,
}

impl Head {
    fn fit(vm: &Vm, n: usize, wide: f32, w: &Window) -> Self {
        let mut h = Self { of: n > 1, sub: true, row: false, pin: true, calc: true, word: true, sibs: vm.sibs.len().min(SIBS) };
        let word = |on: bool, t: &str, size: f32| if on { text_w(w, t, size, true) + 10. } else { 0. };
        let used = |h: &Self| {
            let sibs = if h.sibs > 0 { word(h.word, "同じロット 88 行", 12.) + h.sibs as f32 * 31. + 6. } else { 0. };
            let pin = 46. + word(h.pin, if vm.pinned { "残しています" } else { "残す" }, 12.5);
            22. + word(true, &vm.lot, 18.)
                + word(h.of, "8 / 8 枚", 12.)
                + word(h.sub, &vm.sub, 12.5)
                + word(h.row, &vm.row, 12.5)
                + sibs
                + pin
                + 42.
                + text_w(w, if h.calc { "計算画面で開く" } else { "計算" }, 12.5, true)
                + 3. * 40.
                + 10.
        };
        let cuts: [fn(&mut Self); 8] = [
            |h| h.of = false,
            |h| h.calc = false,
            |h| (h.sub, h.row) = (false, true),
            |h| h.pin = false,
            |h| h.word = false,
            |h| h.sibs = h.sibs.min(3),
            |h| h.sibs = 0,
            |h| h.row = false,
        ];
        for cut in cuts {
            if used(&h) <= wide {
                break;
            }
            cut(&mut h);
        }
        h
    }
}

/// この設計が並びの先頭か（組み込みだけのときも見出しを出す）。
fn list_starts(all: &[Design], x: &Design) -> bool {
    all.first().is_some_and(|f| f.id == x.id)
}

/// 右下の角のつまみ（大きさを変えられる印）。
fn corner() -> Div {
    div().absolute().right(u(3.)).bottom(u(3.)).child(path_icon("M17 6L6 17M17 12L12 17", 14., hex(pal::MUTED)))
}

fn pin_icon(size: f32, color: Hsla, on: bool) -> Div {
    let d = div().relative().flex_none().size(u(size));
    if !on {
        return d.child(path_icon(PIN_TILT, size, color));
    }
    let fill = div().absolute().inset_0().child(path_fill(PIN_FILL, size, color));
    d.child(fill).child(path_icon(PIN, size, color))
}

fn pin_tip(on: bool) -> &'static str {
    if on {
        "残すのをやめます（次のダブルクリックで、このカードの中身が替わります）"
    } else {
        "このカードを残します。次のダブルクリックは新しいカードに開きます（並べて見比べられます）"
    }
}

pub(super) fn tip(words: impl Into<SharedString>) -> impl Fn(&mut Window, &mut gpui::App) -> gpui::AnyView + 'static {
    let words = words.into();
    move |w, cx| Tooltip::new(words.clone()).build(w, cx)
}

fn diff_chip() -> Div {
    let d = div().flex_none().px(u(6.)).rounded(u(999.)).bg(hex(pal::AMBER_PALE)).text_color(hex(pal::WARN_INK));
    d.text_size(u(11.)).font_weight(FontWeight::BOLD).child("違い")
}

/// 日付のまとまり: 日付の順の札と、間の日数。
fn date_row(x: &Cell, acc: u32, st: &Style) -> Div {
    let mut d = aligned(div(), &st.align).flex().flex_wrap().items_center().gap(u(4.));
    for p in &x.dates {
        if !p.gap.is_empty() {
            let gap = div().flex().flex_none().gap(u(3.)).px(u(2.)).text_size(u(11.5)).text_color(hex(pal::MUTED));
            d = d.child(gap.child(div().text_color(hex(acc)).child("→")).child(line(p.gap.clone())));
        }
        let none = p.text.trim().is_empty();
        let c = div()
            .flex()
            .flex_col()
            .flex_none()
            .px(u(9.))
            .py(u(3.))
            .border_1()
            .border_color(hex(pal::LINE))
            .rounded(u(7.))
            .bg(hex(pal::SURFACE_2));
        let c = c.child(line(p.label.clone()).text_size(u(11.)).font_weight(FontWeight::BOLD).text_color(hex(pal::MUTED)));
        let t = part_of(line(if none { "—".to_string() } else { p.text.clone() }), st).font_weight(FontWeight::BOLD);
        d = d.child(c.child(t.when(none, |t| t.text_color(hex(pal::FAINT)))));
    }
    d
}

/// 揃え（左・中・右）を、横に並べる箱に。
fn aligned(d: Div, align: &str) -> Div {
    match align {
        "center" => d.justify_center(),
        "right" => d.justify_end(),
        _ => d,
    }
}

/// 決まった文と、日付のまとまりの日付の字（大きさ・色）。
fn part_of(d: Div, st: &Style) -> Div {
    let size = match st.fs.as_str() {
        "s" => 12.,
        "l" => 16.,
        "xl" => 20.,
        _ => 13.5,
    };
    d.text_size(u(size)).text_color(hex(if st.color.is_empty() { pal::INK } else { ink_of(&st.color) }))
}

/// 名前と値を、置き方（上・下・枠の上・左・両端・札・続ける・出さない）で組む。返す bool は、値を縮めた・折り返したか。
fn value_box(x: &Cell, st: &Style, acc: u32, (wide, high): (f32, f32), label: &dyn Fn(f32) -> Div, w: &Window, d: Div) -> (Div, bool) {
    let empty = x.text.trim().is_empty();
    let base = match st.fs.as_str() {
        "s" => 13.5,
        "l" => 20.,
        "xl" => 26.,
        _ => 16.,
    };
    let side = matches!(st.lab.as_str(), "left" | "spread" | "tag" | "inline");
    let name = |size: f32| text_w(w, &x.label, size, true) + if x.diff { 40. } else { 0. };
    // 横に並べるときの、名前の幅と間
    let (lw, gap) = match st.lab.as_str() {
        "left" => (wide * 0.32, 10.),
        "spread" => (name(12.).min(wide * 0.55), 8.),
        "tag" => ((name(12.) + 16.).min(wide * 0.5), 8.),
        "inline" => ((name(12.) + 12.).min(wide * 0.5), 2.),
        _ => (0., 0.),
    };
    let room = wide - lw - gap;
    let tall = x.it.h > 1;
    let high = high - if side || st.lab == "none" { 0. } else { 17. };
    let fit = |t: &str| cards::fit(base, room, high, tall, &|s| text_w(w, t, s, true));
    let one = |t: &str, (s, wrap): (f32, bool)| !wrap && text_w(w, t, s, true) <= room;
    let (mut text, mut to) = (x.text.clone(), fit(&x.text));
    // 1 行に入らない日時は、T と 00 秒を省いた字で入るなら、そちらで見せる（元の字は指を置くと出る）
    if let Some((t, f)) =
        cards::brief(&text).map(|t| (fit(&t), t)).filter(|(f, t)| !tall && !one(&text, to) && one(t, *f)).map(|(f, t)| (t, f))
    {
        (text, to) = (t, f);
    }
    let (size, wrap) = to;
    let v = div().min_w_0().max_w_full().text_size(u(size)).line_height(u(if wrap { size * cards::LINE } else { base * 1.25 }));
    let v = v.font_weight(if st.bold { FontWeight::EXTRA_BOLD } else { FontWeight::SEMIBOLD });
    let v = if wrap { v.max_h(u(high)).overflow_hidden() } else { v.whitespace_nowrap().overflow_hidden().text_ellipsis() };
    let ink = if x.it.kind == Kind::Combo && x.text == cards::UNREAD {
        pal::DANGER
    } else if st.color.is_empty() {
        pal::INK
    } else {
        ink_of(&st.color)
    };
    let v =
        if empty { v.font_weight(FontWeight::NORMAL).text_color(hex(pal::FAINT)).child("—") } else { v.text_color(hex(ink)).child(text) };
    let cut = !empty && (wrap || size < base);
    let (center, right) = (st.align == "center", st.align == "right");
    let v = if center { v.text_center() } else { v.when(right || st.lab == "spread", |v| v.text_right()) };
    if side {
        let l = label(12.).w(u(lw)).overflow_hidden();
        let l = if st.lab == "tag" {
            l.justify_center().rounded(u(999.)).bg(hex(mix(pal::SURFACE, acc, 0.13))).text_color(hex(acc))
        } else {
            l
        };
        return (d.items_center().gap(u(gap)).child(l).child(v.when(center || right || st.lab == "spread", |v| v.flex_1())), cut);
    }
    let d = d.flex_col().gap(u(2.));
    let d = if tall { d.pt(u(6.)) } else { d.justify_center() };
    let d = if center { d.items_center() } else { d.when(right, |d| d.items_end()) };
    let d = match st.lab.as_str() {
        "none" => d.child(v),
        "bottom" => d.child(v).child(label(12.)),
        "legend" => {
            // 名前は枠の線の上に乗せる（線は、名前の幅だけ外の地で切る）
            let cut = div().absolute().left_0().right_0().top(u(6.)).h(u(4.)).bg(hex(pal::SURFACE_2));
            let l = label(11.5).relative().text_color(hex(acc));
            let l = div().absolute().top(u(-8.)).left(u(9.)).px(u(4.)).line_height(u(16.)).child(cut).child(l);
            d.pt(u(if tall { 13. } else { 6. })).child(l).child(v)
        }
        _ => d.child(label(12.)).child(v),
    };
    (d, cut)
}

/// 並べ方の絵（カードを四角で）。
fn lay_pic(kind: &str, w: f32, h: f32) -> Div {
    let at: &[(f32, f32, f32, f32)] = match kind {
        "row" => &[(0., 0., 0.3, 1.), (0.35, 0., 0.3, 1.), (0.7, 0., 0.3, 1.)],
        "col" => &[(0., 0., 1., 0.27), (0., 0.365, 1., 0.27), (0., 0.73, 1., 0.27)],
        "grid" => &[(0., 0., 0.47, 0.45), (0.53, 0., 0.47, 0.45), (0., 0.55, 0.47, 0.45), (0.53, 0.55, 0.47, 0.45)],
        "right" => &[(0.53, 0., 0.47, 0.27), (0.53, 0.365, 0.47, 0.27), (0.53, 0.73, 0.47, 0.27)],
        _ => &[(0., 0., 0.62, 0.62), (0.19, 0.19, 0.62, 0.62), (0.38, 0.38, 0.62, 0.62)],
    };
    let d = div().relative().flex_none().w(u(w)).h(u(h));
    let list = (kind == "right").then(|| div().absolute().left_0().top_0().bottom_0().w(u(w * 0.47)).rounded(u(2.)).bg(hex(0xe3e9ee)));
    d.children(list).children(at.iter().enumerate().map(|(i, r)| {
        let b = div().absolute().left(u(r.0 * w)).top(u(r.1 * h)).w(u(r.2 * w)).h(u(r.3 * h)).rounded(u(2.));
        let c = if kind == "stack" { [0xb9c9da, 0x7f9fbf, pal::H_INPUT][i.min(2)] } else { 0x7f9fbf };
        b.bg(hex(c)).when(kind == "stack", |b| b.border_1().border_color(hex(pal::SURFACE)))
    }))
}

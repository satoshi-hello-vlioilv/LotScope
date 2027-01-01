//! 品質の一覧の「まとめる段」（段 G3-4b）: まとめの帯（段・向き・見せ方・開く／畳む）・見出し行・畳む。決まりは model::arrange。
//!
//! 今の画面は「表の見せ方」の面を開いて段と見せ方を選ぶ。ここでは、まとめている間だけ表の上に帯を 1 本出し、段の向き・順・見せ方を
//! 表を見ながら 1 押しで替える。見出しの件数と「n通り」は、中身が絞った行の全部から数えて返す。

use super::list::{ListView, BAR, PAGE};
use super::listset::At;
use crate::memo;
use crate::model::arrange::{self, Arrange, Deco, Dir, Entry, Shape, LOOKS};
use crate::model::fmt::num;
use crate::model::list::{Sort, MAX_SORTS};
use crate::model::listlook::Rows;
use crate::model::tabs;
use crate::probe::{self, Probes, Row};
use crate::theme::{fs, pal, u, GAP};
use crate::view::dnd::listen;
use crate::widgets::{
    alpha, drop_list, ghost_btn, hex, line, link_btn, plain_field, select_box, select_group, select_list, select_opt, text_w,
};
use gpui::prelude::*;
use gpui::{div, px, AnyElement, Context, CursorStyle, Div, Entity, FontWeight, MouseButton, MouseDownEvent, SharedString, Window};
use gpui_component::input::{InputEvent, InputState};
use gpui_component::tooltip::Tooltip;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::ops::Range;

type Cx<'a> = Context<'a, ListView>;

/// まとめの帯の高さ
pub(super) const BAND: f32 = 38.;
/// 見出しの字下げ 1 段
const STEP: f32 = 16.;
/// 見出し行の 1 列目に取る幅の上限
const HEAD_W: f32 = 340.;
/// 1 回に中身を尋ねる見出しの数
const ASK: usize = 200;
/// 段の深さごとの、見出し行の地・繰り返しを省いた面の地・まとまりの切れ目の線
const HEAD_BG: [u32; 4] = [0xe3ecf5, 0xeef3f9, 0xf5f8fb, 0xfbfcfe];
/// 段の列の見出しの下線（並べ替えの琥珀と見分ける）
pub(super) const LEVEL_LINE: u32 = 0x7fd8cc;
/// 見せ方の絵 1 つに要る幅・行の線・省いた面の色
const PIC: f32 = 20.;
const PIC_ROW: u32 = 0x9aa8b6;
const PIC_BLOCK: u32 = 0xa9c4e0;
const HEAD_HOVER: u32 = 0xd9e5f1;
const BLOCK: [u32; 4] = [0xe8eff7, 0xf0f5fa, 0xf6f9fc, 0xfbfcfe];
const CUT: [u32; 4] = [0x9fb4c8, 0xc3d3e2, 0xd3dfe9, 0xe1e9f0];
/// 見出し行の上の線・中の行の左の線
const HEAD_LINE: u32 = 0xc9d8e8;
const CHILD_LINE: u32 = 0xa9bfd6;
/// 段の札（藍緑の淡い地・線）
const CHIP: u32 = 0xf1faf8;
const CHIP_LINE: u32 = 0xbfe3de;

/// 開いている小さな面。
#[derive(Clone, Copy, PartialEq)]
enum Pop {
    /// 段に足す列を選ぶ（「まとめる」のボタンの下・帯の「＋ 段を足す」の下）
    Pick,
    More,
    /// 見せ方（帯が狭いとき）
    Look,
}

/// まとめの状態。
#[derive(Default)]
pub(super) struct Group {
    pop: Option<Pop>,
    /// 足す列の並びの送り
    pick: gpui::ScrollHandle,
    /// 足す列を名で探す欄（面を初めて開いたときに作る）
    find: Option<Entity<InputState>>,
    /// 面を開いたボタンの下の端（面を窓の下まで伸ばすときの始まり）
    under: f32,
    /// 中身が返した切れ目と、それから作った描く行の並び
    pub(super) runs: Value,
    pub(super) shape: Shape,
    /// 見出しの中身（始まりの行・行の数 → 列ごとの字か「何通り」）と、尋ねている最中の物
    held: HashMap<(usize, usize), Value>,
    asked: HashSet<(usize, usize)>,
    /// 引いている段（列の名・置く所）
    lift: Option<(String, Option<usize>)>,
}

/// 見せる値。
#[derive(serde::Serialize)]
pub struct Vm {
    /// 段（見出しの字・向きの印）
    pub levels: Vec<(String, &'static str)>,
    pub look: Option<&'static str>,
    /// 見えている行ごとの形（見出しの深さ・畳んだか、省いた面・切れ目）
    pub rows: Vec<String>,
    /// 見えている行の名（見出しは g 番号・行は r 番号）と、描く行の始まり・数
    pub at: Vec<String>,
    pub from: usize,
    pub total: usize,
    /// 上に留めている見出しの道
    pub path: Vec<String>,
}

impl ListView {
    pub(super) fn arrange(&self) -> Arrange {
        // 作業でまとめている間は、段を使わない（段の覚えは残り、「まとめない」で戻る）
        if self.works_on() {
            return Arrange::default();
        }
        Arrange::of(&self.ui_state, &self.scope(), &self.raw, &self.lot)
    }

    /// 効いている並べ替え（段が先。見出しの印に使う）。
    pub(super) fn order(&self) -> Vec<Sort> {
        let a = self.arrange();
        if let Some((c, desc)) = self.work_order() {
            let rest = self.sorts.iter().filter(|s| s.column != c).cloned();
            return std::iter::once(Sort { column: c.clone(), desc }).chain(rest).collect();
        }
        let own = a.levels.iter().filter(|l| l.dir != Dir::First).map(|l| Sort { column: l.column.clone(), desc: l.dir == Dir::Desc });
        let (inner, room) = a.inner(&self.sorts);
        own.chain(inner.into_iter().take(room).cloned()).collect()
    }

    /// まとめる段の列か。
    pub(super) fn levelled(&self, c: &str) -> bool {
        self.arrange().has(c)
    }

    /// 並べ替えの順に集めている段の列か（向きの代わりに ≡ を出す）。
    pub(super) fn gathers(&self, c: &str) -> bool {
        self.arrange().levels.first().is_some_and(|l| l.column == c && l.dir == Dir::First)
    }

    /// いちばん上の段がロット番号のときの、ロットの数（件数の後に添える）。
    pub(super) fn lots_words(&self) -> String {
        match self.arrange().levels.first() {
            Some(l) if l.column == self.lot => format!("・{}ロット", num(self.group.shape.bands() as f64)),
            _ => String::new(),
        }
    }

    /// 段と見せ方を替える。段が替わったら読み直し、見せ方だけなら描く行を作り直す。
    pub(super) fn set_arrange(&mut self, a: &Arrange, cx: &mut Cx) {
        let old = self.arrange();
        let all = a.keep(&tabs::memo(&self.ui_state, arrange::ARRANGE), &self.scope(), &self.lot);
        memo::set(cx, &mut self.ui_state, arrange::ARRANGE, &all);
        if old.levels != a.levels {
            self.reload(cx);
        } else {
            let row = self.top_row();
            self.group_shape();
            self.go_row(row);
        }
        cx.notify();
    }

    /// 中身が返した切れ目を受け取る（1 ページ目）。
    pub(super) fn take_runs(&mut self, runs: Value) {
        self.group.runs = runs;
        self.group.held.clear();
        self.group.asked.clear();
        self.group_shape();
    }

    /// 描く行の並びを作り直す（列の幅も: 見出しが 1 列目に入る幅が替わる）。
    pub(super) fn group_shape(&mut self) {
        let shut = arrange::shut(&self.ui_state, &self.scope());
        self.group.shape = if self.work_order().is_some() {
            Shape::works(&self.group.runs, &self.work.open)
        } else {
            Shape::new(&self.arrange(), &self.group.runs, &self.lot, &shut)
        };
        self.rows_of = None;
        self.cols.clear();
    }

    /// いちばん上に見えている一覧の行。
    fn top_row(&self) -> usize {
        self.group.shape.entry(self.rows.at(-self.scroll.offset().y.as_f32() / self.big())).row
    }

    /// 一覧の行 row（畳んでいれば、その見出し）をいちばん上へ。
    fn go_row(&mut self, row: usize) {
        self.go_entry(self.group.shape.place(row));
    }

    fn go_entry(&mut self, i: usize) {
        self.rows = Rows::new(self.group.shape.count(self.pages.count), self.look().row_h(), 1);
        self.rows_of = None;
        let mut o = self.scroll.offset();
        // 上に留める道が隠す 1 行の分だけ、手前から見せる
        let under = usize::from(!self.group.shape.over(i).is_empty());
        o.y = px(-self.rows.top(i.saturating_sub(under)) * self.big());
        self.scroll.set_offset(o);
    }

    fn keep_shut(&mut self, shut: &HashSet<String>, cx: &mut Cx) {
        let all = arrange::keep_shut(&tabs::memo(&self.ui_state, arrange::SHUT), &self.scope(), shut);
        memo::set(cx, &mut self.ui_state, arrange::SHUT, &all);
        self.rows_of = None;
        cx.notify();
    }

    /// 見出し g を開く・畳む。上に留めた道から畳んだときは、その見出しをいちばん上へ。
    fn toggle_group(&mut self, g: usize, stuck: bool, cx: &mut Cx) {
        let mut shut = arrange::shut(&self.ui_state, &self.scope());
        self.group.shape.toggle(g, &mut shut);
        self.keep_shut(&shut, cx);
        if stuck {
            if let Some(row) = self.group.shape.groups.get(g).map(|g| g.from) {
                self.go_row(row);
            }
        }
    }

    fn all_groups(&mut self, open: bool, cx: &mut Cx) {
        let row = self.top_row();
        let mut shut = arrange::shut(&self.ui_state, &self.scope());
        self.group.shape.all(open, &mut shut);
        self.keep_shut(&shut, cx);
        self.go_row(row);
    }

    /// 段を足す（列の見出しの右クリックからも）。
    pub(super) fn add_level(&mut self, c: &str, cx: &mut Cx) {
        self.group.pop = None;
        if self.works_on() {
            return self.tell("作業でまとめている間は、段を使えません（「まとめない」で段に戻ります）", cx);
        }
        let mut a = self.arrange();
        match a.add(c) {
            Ok(()) => self.set_arrange(&a, cx),
            Err(e) => self.tell(e, cx),
        }
    }

    pub(super) fn drop_level(&mut self, c: &str, cx: &mut Cx) {
        let mut a = self.arrange();
        a.remove(c);
        self.set_arrange(&a, cx);
    }

    /// 見出しを押したとき、段の列なら向きを入れ替える（段はそのまま）。段の列でなければ false。
    pub(super) fn turn_level(&mut self, c: &str, cx: &mut Cx) -> bool {
        let mut a = self.arrange();
        if !a.has(c) {
            return false;
        }
        a.turn(c, &self.lot);
        self.set_arrange(&a, cx);
        true
    }

    /// 見えている見出しのうち、まだ中身を尋ねていない物を尋ねる。
    pub(super) fn ask_heads(&mut self, seen: Range<usize>, cx: &mut Cx) {
        let g = &self.group;
        let spans = seen.filter_map(|i| g.shape.entry(i).head).map(|h| (g.shape.groups[h].from, g.shape.groups[h].len));
        let new: Vec<(usize, usize)> = spans.filter(|s| !g.held.contains_key(s) && !g.asked.contains(s)).take(ASK).collect();
        if new.is_empty() {
            return;
        }
        self.group.asked.extend(&new);
        let seq = self.seq;
        let q = self.page_query(0, PAGE, vec![("heads", json!(new).to_string())]);
        let task = self.call(cx, "GET", "", q);
        cx.spawn(async move |this, cx| {
            let got = task.await;
            let _ = this.update(cx, |me, cx| {
                if seq != me.seq {
                    return;
                }
                if let Ok(Value::Array(heads)) = got.map(|mut d| d["heads"].take()) {
                    me.group.held.extend(new.into_iter().zip(heads));
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// 見出し行の、列 c の字（まとまりの中で同じ値か・何通りか。まだ数えていなければ空）。
    fn head_text(&self, h: usize, c: &str) -> (String, bool) {
        let g = &self.group.shape.groups[h];
        match self.group.held.get(&(g.from, g.len)).map(|v| &v[c]) {
            Some(Value::Number(n)) => (format!("{n}通り"), false),
            Some(Value::String(t)) => (t.clone(), true),
            _ => (String::new(), true),
        }
    }

    fn named(text: &str) -> String {
        if text.trim().is_empty() {
            "（空欄）".into()
        } else {
            text.into()
        }
    }

    fn level_name(&self, depth: usize) -> String {
        self.arrange().levels.get(depth).map(|l| self.layout().label(&l.column).to_string()).unwrap_or_default()
    }

    /// 突き合わせと試験に見せる、見出し行の字（1 列目は 段の名・値・件数）。
    pub(super) fn head_words(&self, h: usize, cols: &[crate::model::list::Col]) -> Vec<String> {
        let g = &self.group.shape.groups[h];
        let one = |(i, c): (usize, &crate::model::list::Col)| match i {
            0 => format!("{} {} {}件", self.level_name(g.depth), Self::named(&g.text), num(g.len as f64)),
            _ => self.head_text(h, &c.key).0,
        };
        cols.iter().enumerate().map(one).collect()
    }

    pub(super) fn group_vm(&self, seen: Range<usize>, cols: &[crate::model::list::Col]) -> Option<Vm> {
        let (a, l, s) = (self.arrange(), self.layout(), &self.group.shape);
        if !a.on() {
            return None;
        }
        let row = |i: usize| {
            let e = s.entry(i);
            if let Some(h) = e.head {
                return format!("{}{}", if s.groups[h].open { "▾" } else { "▸" }, s.groups[h].depth);
            }
            let deco = cols.iter().filter_map(|c| match s.deco(&e, &c.key) {
                Deco::Plain => None,
                Deco::Rep(_) => Some(format!("{} 省く", c.label)),
                Deco::Top(_, n) => Some(format!("{} {n}件", c.label)),
            });
            let cut = s.cut(&e).map(|d| format!("線{d}"));
            format!("{}{}", e.ind, deco.chain(cut).map(|t| format!("|{t}")).collect::<String>())
        };
        Some(Vm {
            levels: a.levels.iter().map(|x| (l.label(&x.column).to_string(), x.dir.mark())).collect(),
            look: a.look().map(|i| LOOKS[i].0),
            path: self.path().iter().map(|g| Self::named(&s.groups[*g].text)).collect(),
            at: seen.clone().map(|i| s.entry(i)).map(|e| e.head.map_or(format!("r{}", e.row), |h| format!("g{}", h + 1))).collect(),
            from: seen.start,
            total: s.count(self.pages.count),
            rows: seen.map(row).collect(),
        })
    }

    /// 見出し行が 1 列目に入る幅（手で決めた幅の列は替えない）と、中の行の字下げのぶん。
    pub(super) fn group_width(&self, w: f32, pad: f32, measure: crate::model::screen::Measure) -> f32 {
        let (a, s) = (self.arrange(), &self.group.shape);
        if !a.on() || !a.heads || s.groups.is_empty() {
            return w;
        }
        let need = |d: usize| {
            let long = s.groups.iter().filter(|g| g.depth == d).max_by_key(|g| g.text.len());
            long.map_or(0., |g| {
                let words = measure(&Self::named(&g.text), 13.5, true) + measure(&self.level_name(d), 11.5, true);
                let count = measure(&format!("{}件", num(self.pages.count as f64)), 11.5, true);
                words + count + d as f32 * STEP + 2. * pad + 60.
            })
        };
        let most = (0..a.levels.len()).map(need).fold(0., f32::max).min(HEAD_W);
        (w + a.levels.len() as f32 * STEP).max(most).round()
    }

    /// まとめた列の幅: 太い字と、繰り返しを省くときの件数まで入る幅（見出しだけのときは太い字まで）。
    pub(super) fn level_width(&self, c: &str, w: f32, pad: f32, measure: crate::model::screen::Measure) -> f32 {
        let a = self.arrange();
        let Some(d) = a.levels.iter().position(|l| l.column == c).filter(|_| a.heads || a.suppress) else { return w };
        let Some((text, n)) = self.group.shape.widest(d) else { return w };
        let pill = if a.suppress && !a.heads { measure(&format!("{}件", num(n as f64)), 11.5, true) + 22. } else { 0. };
        // 見出しは、名と並びの印（▲1）と幅を引く線の間を空けて
        let head = measure(self.layout().label(c), 13.5, true) + 40.;
        w.max(head).max((measure(&Self::named(text), 13.5, true) + pill + 2. * pad + 3.).min(HEAD_W)).round()
    }

    /// 行 e の 1 列目の字下げ。
    pub(super) fn indent(&self, e: &Entry) -> f32 {
        if self.group.shape.groups.is_empty() {
            0.
        } else {
            e.ind as f32 * STEP
        }
    }

    /// 省いた面・切れ目の線を、行のセルに当てる。group: 行の束の名（指を乗せると、省いた字を淡く出す）。
    pub(super) fn deco_cell(d: Div, t: Div, deco: &Deco, group: SharedString) -> Div {
        match deco {
            Deco::Plain => d.child(t),
            Deco::Rep(k) => {
                let c = hex(BLOCK[(*k).min(3)]);
                let t = t.text_color(alpha(pal::FAINT, 0.)).group_hover(group, |s| s.text_color(hex(pal::MUTED)));
                d.bg(c).border_color(c).child(t)
            }
            Deco::Top(k, n) => {
                let c = hex(BLOCK[(*k).min(3)]);
                let pill = (*n > 1).then(|| Self::count(*n).ml(u(6.)));
                d.bg(c).border_color(c).child(t.font_weight(FontWeight::EXTRA_BOLD).text_color(hex(pal::INK))).children(pill)
            }
        }
    }

    /// まとまりの切れ目の線（行の上の端）。
    pub(super) fn cut_line(&self, e: &Entry) -> Option<Div> {
        let k = self.group.shape.cut(e)?.min(3);
        Some(div().absolute().top_0().left_0().right_0().h(px(if k == 0 { 2. } else { 1. })).bg(hex(CUT[k])))
    }

    /// 中の行の左の線（どの見出しの中か）。
    pub(super) fn child_line(e: &Entry) -> Option<Div> {
        (e.ind > 0).then(|| div().absolute().top_0().bottom_0().left(u((e.ind - 1) as f32 * STEP)).w(u(3.)).bg(hex(CHILD_LINE)))
    }

    fn count(n: usize) -> Div {
        let d = line(format!("{}件", num(n as f64))).flex_none().px(u(7.)).rounded(u(999.)).bg(hex(pal::SURFACE));
        d.text_size(u(11.5)).font_weight(FontWeight::EXTRA_BOLD).text_color(hex(pal::H_INPUT))
    }

    /// 段の名の札（濃い札ほど上の段）。
    fn badge(name: String, depth: usize) -> Div {
        let (bg, ink) = match depth {
            0 => (pal::H_INPUT, pal::ON_FILL),
            1 => (0xc9d8ea, 0x244569),
            2 => (0xe3ebf4, 0x35587f),
            _ => (pal::SURFACE, 0x35587f),
        };
        let d = line(name).flex_none().px(u(6.)).rounded(u(4.)).bg(hex(bg)).text_color(hex(ink));
        let d = d.when(depth > 2, |d| d.border_1().border_color(hex(0xc9d8ea)));
        d.text_size(u(11.5)).font_weight(FontWeight::BOLD)
    }

    /// 見出し行の頭（開く印・段の名・値・件数）。
    fn head_label(&self, h: usize) -> Div {
        let g = &self.group.shape.groups[h];
        let mark = div().flex_none().w(u(16.)).text_size(u(11.)).text_color(hex(pal::H_INPUT)).child(if g.open { "▼" } else { "▶" });
        let value = line(Self::named(&g.text)).min_w_0().overflow_hidden().text_ellipsis().font_weight(FontWeight::EXTRA_BOLD);
        let value = value.text_color(hex(pal::INK));
        let d = div().flex().items_center().gap(u(6.)).min_w_0().child(mark);
        d.child(Self::badge(self.level_name(g.depth), g.depth)).child(value).child(Self::count(g.len))
    }

    /// 見出し行。at は (上の端, 高さ, 全部の列の幅)、part は描く列、sx は横に送った量。
    pub(super) fn head_line(&self, h: usize, at: (f32, f32, f32), part: Range<usize>, sx: f32, cx: &mut Cx) -> AnyElement {
        let g = &self.group.shape.groups[h];
        let (depth, bg) = (g.depth, hex(HEAD_BG[g.depth.min(3)]));
        let pad = f32::from(self.look().pad);
        let id = probe::id("lg", Some(&format!("{}:{}", g.from, depth)));
        let name: SharedString = format!("lgh-{h}").into();
        let row = div().id(id).group(name.clone()).absolute().left_0().top(u(at.0)).w(u(at.2)).h(u(at.1)).flex().bg(bg).cursor_pointer();
        let row = row.hover(|s| s.bg(hex(HEAD_HOVER))).border_t_1().border_color(hex(HEAD_LINE));
        let row = row.on_click(cx.listener(move |me, _, _, cx| me.toggle_group(h, false, cx)));
        let before = self.cols[..part.start].iter().map(|c| c.width).sum::<f32>();
        let cells = part.map(|i| {
            let c = &self.cols[i];
            let d = div().flex_none().w(u(c.width)).h_full().pl(u(pad)).pr(u(2.)).flex().items_center().overflow_hidden();
            if i == 0 {
                return d;
            }
            let (t, same) = self.head_text(h, &c.key);
            let t = line(t).when(!same, |t| t.text_size(u(11.5))).min_w_0().overflow_hidden().text_ellipsis();
            super::list::side(if c.align == crate::model::list::Side::Left { d } else { d.pr(u(pad)) }, c.align).child(if same {
                t.font_weight(FontWeight::BOLD).text_color(hex(pal::RO_INK))
            } else {
                // 指を乗せた地でも読める濃さ
                t.text_color(hex(pal::H_META))
            })
        });
        // 段・値・件数は、横に送っても左に留める
        let first = self.cols.first().map_or(0., |c| c.width);
        let bar = div().absolute().left(u(depth as f32 * STEP)).top_0().bottom_0().w(u(3.)).bg(hex(pal::H_INPUT));
        let label = div().absolute().left(u(sx)).top_0().h_full().w(u(first)).bg(bg).pl(u(pad + depth as f32 * STEP)).pr(u(4.));
        let label = label
            .group_hover(name, |s| s.bg(hex(HEAD_HOVER)))
            .flex()
            .items_center()
            .overflow_hidden()
            .child(self.head_label(h).max_w_full())
            .child(bar);
        row.child(div().flex_none().w(u(before))).children(cells).child(label).into_any_element()
    }

    /// 上に留める道: 道のすぐ下に見える行を包む見出し（その見出し行そのものが見えている間は無い）。
    fn path(&self) -> Vec<usize> {
        let y = -self.scroll.offset().y.as_f32() / self.big();
        if y < 0.5 {
            return Vec::new();
        }
        self.group.shape.over(self.rows.at(y + self.look().row_h()))
    }

    /// 送っている間、いま見ている行がどのまとまりの中かを、表の上に留めて見せる（押すと、いちばん内のまとまりを畳む）。
    pub(super) fn stuck_path(&self, w: f32, cx: &mut Cx) -> Option<AnyElement> {
        let path = self.path();
        path.last()?;
        let mut d = div().id("lg-path").w(u(w)).h(u(self.look().row_h())).px(u(f32::from(self.look().pad) - 4.));
        d = d.flex().items_center().gap(u(6.)).bg(hex(HEAD_BG[0])).border_b_1().border_color(hex(CUT[0])).occlude();
        for (i, at) in path.iter().copied().enumerate() {
            let g = &self.group.shape.groups[at];
            let value = line(Self::named(&g.text)).font_weight(FontWeight::EXTRA_BOLD).text_color(hex(pal::INK));
            d = d.when(i > 0, |d| d.child(line("›").text_color(hex(pal::MUTED))));
            // 段ごとに押せて、その段のまとまりを畳む
            let turn = div().flex_none().w(u(16.)).text_size(u(11.)).text_color(hex(pal::H_INPUT)).child("▼");
            let one = div().id(("lg-step", i)).flex().items_center().gap(u(6.)).h(u(24.)).px(u(4.)).rounded(u(6.)).cursor_pointer();
            let one = one.hover(|s| s.bg(hex(HEAD_HOVER))).child(turn);
            let one = one.child(Self::badge(self.level_name(g.depth), g.depth)).child(value).child(Self::count(g.len));
            let one = one.tooltip(|w, cx| Tooltip::new("いま見ている行のまとまりです。押すと、この段を畳みます").build(w, cx));
            d = d.child(one.on_click(cx.listener(move |me, _, _, cx| me.toggle_group(at, true, cx))));
        }
        let bar = div().absolute().left_0().top_0().bottom_0().w(u(3.)).bg(hex(pal::H_INPUT));
        Some(Row::new(div().absolute().top_0().left_0()).child(d.relative().child(bar), Some("lg-path".into())).done().into_any_element())
    }

    fn group_pop(&mut self, p: Pop, window: &mut Window, cx: &mut Cx) {
        let name = if p == Pop::Pick { "llGroupBtn" } else { "lgMore" };
        self.group.under = cx.try_global::<Probes>().and_then(|q| q.0.get(name)).map_or(0., |b| b.bottom().as_f32());
        let find = self.group.find.get_or_insert_with(|| {
            let st = cx.new(|cx| InputState::new(window, cx).placeholder("列を探す"));
            cx.subscribe_in(&st, window, |me: &mut ListView, _, ev: &InputEvent, _, cx| match ev {
                InputEvent::Change => cx.notify(),
                // 当たった列のいちばん上を足す
                InputEvent::PressEnter { .. } => {
                    if let Some(c) = me.addable(cx).first().filter(|_| me.group.pop.is_some()) {
                        me.add_level(c, cx);
                    }
                }
                _ => {}
            })
            .detach();
            st
        });
        let find = find.clone();
        // 済んだ知らせは右下に残っていて、低い窓では面の足元のボタンに被る
        crate::save::settled(cx);
        self.group.pop = if self.group.pop == Some(p) { None } else { Some(p) };
        self.asking = None;
        self.unread = None;
        // 列を選ぶ面を開いたら、すぐ打って探せる
        if matches!(self.group.pop, Some(Pop::Pick | Pop::More)) && self.arrange().levels.len() < MAX_SORTS {
            find.update(cx, |s, cx| {
                s.set_value("", window, cx);
                s.focus(window, cx);
            });
        }
        self.group.pick.set_offset(Default::default());
        cx.notify();
    }

    pub(super) fn group_esc(&mut self, cx: &mut Cx) -> bool {
        let had = self.group.pop.take().is_some() | self.group.lift.take().is_some();
        if had {
            cx.notify();
        }
        had
    }

    /// 面を外の押下で閉じる（開いたボタンの上なら、ボタンに任せる）。
    fn pop_shut(name: &'static str, cx: &mut Cx) -> impl Fn(&MouseDownEvent, &mut Window, &mut gpui::App) + 'static {
        let me = cx.entity();
        move |e: &MouseDownEvent, _: &mut Window, cx: &mut gpui::App| {
            let btn = cx.try_global::<Probes>().and_then(|p| p.0.get(name).copied());
            if !btn.is_some_and(|b| b.contains(&e.position)) {
                me.update(cx, |me, cx| {
                    me.group.pop = None;
                    cx.notify();
                });
            }
        }
    }

    /// 並び・まとめを読み込んだので、面を閉じて表を見せる。
    pub(super) fn group_shut(&mut self) {
        self.group.pop = None;
    }

    /// 段に足せる列（一覧と同じ並びで、隠している列もその後ろに）のうち、探す字の当たる物。
    fn addable(&self, cx: &gpui::App) -> Vec<String> {
        let a = self.arrange();
        let q = self.group.find.as_ref().map_or(String::new(), |s| s.read(cx).value().to_string());
        self.columns_named(&q).into_iter().filter(|c| !a.has(c)).collect()
    }

    /// 名（表示名・元の名）に q を含む列（一覧と同じ並びで、隠している列もその後ろに）。
    pub(super) fn columns_named(&self, q: &str) -> Vec<String> {
        let (l, q) = (self.layout(), q.trim().to_lowercase());
        let hit = |c: &String| [c, l.label(c)].iter().any(|t| t.to_lowercase().contains(&q));
        l.visible(&self.raw, &self.lot).into_iter().chain(l.hidden(&self.raw, &self.lot)).filter(hit).collect()
    }

    /// 段に足す列の並び（欄の高さ h のすぐ下に出す）。
    fn picks(&self, name: &'static str, h: f32, window: &Window, cx: &mut Cx) -> Div {
        let (a, l) = (self.arrange(), self.layout());
        let mut list = Row::new(div().flex().flex_col());
        let names = self.addable(cx);
        for c in &names {
            let id = probe::id("lg-add", Some(c));
            let key = c.clone();
            let opt = select_opt(l.label(c).to_string(), false).id(id.clone()).cursor_pointer();
            list = list.child(opt.on_click(cx.listener(move |me, _, _, cx| me.add_level(&key, cx))), Some(id));
        }
        let title = match a.levels.len() {
            0 => "同じ値の行をまとめる列".to_string(),
            MAX_SORTS => format!("まとめる段は {MAX_SORTS} つまでです"),
            n => format!("{} 段目に足す列", n + 1),
        };
        // 窓の下の端の近くまで伸ばす（題・探す欄・余白を除いた残りに、行を切らずに入るだけ）
        // 読めなかった訳が足元に出ている間は、その分だけ並びを縮める（面が上へずれて、開いたボタンに重ならないように）
        let bad = self.unread.as_ref().map_or(0., |(_, t)| 6. + 18. * (1 + t.chars().count().div_ceil(16)) as f32);
        let most = crate::widgets::rows_high(window, self.group.under, if name == "llGroupBtn" { 172. + bad } else { 92. });
        let full = a.levels.len() >= MAX_SORTS;
        let list = crate::widgets::long_list(div().id("lg-picks").child(list.done()), &self.group.pick, most);
        let picks = list;
        let list = select_list().id("lg-pick").occlude().w(u(250.)).child(select_group(title));
        let list = if full {
            list.child(line("帯の × で段を外すと、足せます").px(u(10.)).py(u(6.)).text_size(u(fs::SM)).text_color(hex(pal::H_META)))
        } else {
            let find = self.group.find.as_ref().filter(|_| self.names.len() > 12).map(|st| {
                let on = gpui::Focusable::focus_handle(st.read(cx), cx).is_focused(window);
                Row::new(div().px(u(8.)).pt(u(3.)).pb(u(6.))).child(plain_field(st, 28., 13., on), Some("lg-find".into())).done()
            });
            let none = names
                .is_empty()
                .then(|| line("当たる列がありません").px(u(10.)).py(u(6.)).text_size(u(fs::SM)).text_color(hex(pal::MUTED)));
            list.children(find).child(picks).children(none)
        };
        // 足元に、段・見せ方・並びのファイル（まとめていない間も届くように、ここに置く）
        let foot = (name == "llGroupBtn").then(|| self.io_foot(At::Order, "並び・まとめの設定ファイル", cx).mt(u(6.)).mx(u(10.)).mb(u(6.)));
        let list = list.children(foot).on_mouse_down_out(Self::pop_shut(name, cx));
        div().absolute().left_0().top(u(h + 2.)).child(drop_list(h, list, 2))
    }

    /// 件数の行の「まとめる」のボタン。
    pub(super) fn group_btn(&self, chip: gpui::Stateful<Div>, window: &Window, cx: &mut Cx) -> Div {
        let (open, n) = (self.group.pop == Some(Pop::Pick), self.arrange().levels.len());
        let on = open || n > 0;
        // 作業実績では、左の「まとめない・日ごと…」と言葉がぶつからないように、何でまとめるかを言う
        let word = if self.src.is_work() { "列でまとめる" } else { "まとめる" };
        let b = chip
            .rounded(u(7.))
            .bg(hex(if on { pal::LL_PALE } else { pal::SURFACE }))
            .border_color(hex(if on { pal::H_XFER } else { pal::LINE }))
            .text_color(hex(if on { pal::LL_TEAL_DARK } else { pal::H_META }))
            .text_size(u(fs::SM))
            .font_weight(FontWeight::BOLD)
            .gap(u(7.))
            .hover(|s| s.border_color(hex(pal::H_XFER)))
            .child(line(if n > 0 { format!("{word} {n}") } else { word.into() }))
            .child(line(if open { "▲" } else { "▼" }).text_size(u(8.)).text_color(hex(pal::MUTED)))
            .tooltip(|w, cx| Tooltip::new("値が同じ行をまとめ、件数と共通の値を見出しに出します（4 段まで重ねられます）").build(w, cx))
            .on_click(cx.listener(|me, _, w, cx| me.group_pop(Pop::Pick, w, cx)));
        let list = open.then(|| self.picks("llGroupBtn", 26., window, cx));
        Row::new(div().relative().flex_none()).child(b, Some("llGroupBtn".into())).done().children(list)
    }

    /// まとめの帯（まとめている間だけ、表のすぐ上に）。w は表の全体の幅。
    pub(super) fn group_band(&self, w: f32, window: &Window, cx: &mut Cx) -> Option<Div> {
        let (a, l) = (self.arrange(), self.layout());
        if !a.on() {
            return None;
        }
        let names: Vec<String> = a.levels.iter().map(|x| l.label(&x.column).to_string()).collect();
        let wide = |t: &str, size: f32| text_w(window, t, size, true) + 1.;
        // 段の名のほかに要る幅: 札 1 枚の 番号・向き・× と、端の言葉・「＋ 段を足す」・開く／畳む・「まとめない」
        let heads = a.heads && !self.group.shape.groups.is_empty();
        let fixed = names.len() as f32 * 84. + 60. + 104. + if heads { 144. } else { 0. } + 92.;
        let need: f32 = names.iter().map(|n| wide(n, 12.5)).sum();
        let looks = LOOKS.iter().map(|k| wide(k.0, 12.) + 20.).sum::<f32>();
        let roomy = fixed + looks + need <= w;
        let pics = fixed + looks + need + LOOKS.len() as f32 * PIC <= w;
        let most = ((w - fixed - 130.) / names.len() as f32).max(40.);
        let word = line("まとめ").flex_none().text_size(u(12.5)).font_weight(FontWeight::EXTRA_BOLD).text_color(hex(pal::LL_TEAL_DARK));
        let mut d = Row::new(div().flex().flex_none().items_center().gap(u(6.)).h(u(BAND - 6.)).mb(u(6.)).px(u(10.)).rounded(u(8.)));
        d = d.child(word.w(u(46.)), None);
        for (i, (lv, name)) in a.levels.iter().zip(&names).enumerate() {
            d = d.child(self.level_chip(i, &lv.column, name, lv.dir, if roomy { 400. } else { most }, cx), None);
        }
        let open = self.group.pop == Some(Pop::More);
        let full = a.levels.len() >= MAX_SORTS;
        let more = ghost_btn(if full { "段は 4 つまで" } else { "＋ 段を足す" })
            .id("lg-more")
            .h(u(26.))
            .px(u(9.))
            .border_dashed()
            .text_size(u(12.))
            .text_color(hex(pal::LL_TEAL_DARK));
        if full {
            let more = more.text_color(hex(pal::MUTED)).tooltip(|w, cx| Tooltip::new("どれかの × で段を外すと、足せます").build(w, cx));
            d = d.child(more, None);
        } else {
            let more = more.cursor_pointer().on_click(cx.listener(|me, _, w, cx| me.group_pop(Pop::More, w, cx)));
            let list = open.then(|| self.picks("lgMore", 26., window, cx));
            d = d.child(Row::new(div().relative().flex_none()).child(more, Some("lgMore".into())).done().children(list), None);
        }
        let rule = || div().flex_none().w(px(1.)).h(u(18.)).mx(u(4.)).bg(hex(CHIP_LINE));
        d = d.child(rule(), None).child(if roomy { self.look_seg(&a, pics, cx) } else { self.look_pick(&a, cx) }, None);
        if heads {
            d = d.child(rule(), None);
            for (id, words, open) in [("lg-open", "全部開く", true), ("lg-shut", "全部畳む", false)] {
                let b = link_btn(words).id(id).flex_none().px(u(4.)).on_click(cx.listener(move |me, _, _, cx| me.all_groups(open, cx)));
                d = d.child(b, Some(id.into()));
            }
        }
        let off = link_btn("× まとめない").id("lg-off").flex_none().px(u(4.));
        let off = off.tooltip(|w, cx| Tooltip::new("まとめるのをやめ、1 行ずつ並べます").build(w, cx));
        let off = off.on_click(cx.listener(|me, _, _, cx| me.set_arrange(&Arrange { levels: Vec::new(), ..me.arrange() }, cx)));
        Some(
            d.child(div().flex_1(), None).child(off, Some("lg-off".into())).done().bg(hex(0xf4faf9)).border_1().border_color(hex(0xdcefec)),
        )
    }

    /// 段の札（番号・列の名・向き・外す）。つかんで横へ引くと、段の順が替わる。
    fn level_chip(&self, i: usize, column: &str, name: &str, dir: Dir, most: f32, cx: &mut Cx) -> Div {
        let id = |k: &str| probe::id(k, Some(column));
        let (a, b, c, tip) = (column.to_string(), column.to_string(), column.to_string(), name.to_string());
        let lifted = self.group.lift.as_ref();
        let grip = div().flex().items_center().gap(u(5.)).cursor(CursorStyle::OpenHand).id(id("lg-grip"));
        let no = div().flex().flex_none().items_center().justify_center().size(u(18.)).rounded(u(5.)).bg(hex(pal::H_XFER));
        let no = no.text_size(u(11.)).text_color(hex(pal::ON_FILL)).child((i + 1).to_string());
        let grip = grip.child(no).child(line(name.to_string()).max_w(u(most)).overflow_hidden().text_ellipsis());
        let grip = grip.tooltip(move |w, cx| Tooltip::new(format!("{tip}（横へ引くと、段の順が替わります）")).build(w, cx)).on_mouse_down(
            MouseButton::Left,
            cx.listener(move |me, _, _, cx| {
                me.group.lift = Some((a.clone(), None));
                cx.notify();
            }),
        );
        let small = |k: &str, t: &'static str| {
            let d = div().id(id(k)).flex().flex_none().items_center().justify_center().size(u(20.)).rounded(u(999.)).cursor_pointer();
            d.text_size(u(12.)).hover(|s| s.bg(hex(0xd8f1ee))).child(t)
        };
        let words = match dir {
            Dir::Asc => "小さい順です。押すと大きい順にします",
            Dir::Desc => "大きい順です。押すと次の向きにします",
            Dir::First => "並べ替えの順です（そのロットのいちばん上に来る行の順）。押すと小さい順にします",
        };
        let turn = small("lg-dir", dir.mark()).tooltip(move |w, cx| Tooltip::new(words).build(w, cx));
        let turn = turn.on_click(cx.listener(move |me, _, _, cx| {
            me.turn_level(&b, cx);
        }));
        let off = small("lg-x", "×").tooltip(|w, cx| Tooltip::new("この段を外します").build(w, cx));
        let off = off.on_click(cx.listener(move |me, _, _, cx| me.drop_level(&c, cx)));
        // 置く所: この札の左（いちばん右の札は、右の端も）
        let last = i + 1 == self.arrange().levels.len();
        let to = lifted.and_then(|l| l.1);
        let edge = |d: Div| d.absolute().top_0().bottom_0().w(u(3.)).rounded(u(2.)).bg(hex(pal::ACCENT));
        let chip = Row::new(div().flex().items_center().gap(u(3.)).h(u(26.)).pl(u(4.)).pr(u(3.)).rounded(u(999.)).border_1())
            .child(grip, Some(id("lg-grip")))
            .child(turn, Some(id("lg-dir")))
            .child(off, Some(id("lg-x")))
            .done()
            .bg(hex(CHIP))
            .border_color(hex(CHIP_LINE))
            .text_size(u(12.5))
            .font_weight(FontWeight::EXTRA_BOLD)
            .text_color(hex(pal::LL_TEAL_DARK))
            .when(lifted.is_some_and(|l| l.0 == column && l.1.is_some()), |d| d.opacity(0.45));
        Row::new(div().relative().flex_none())
            .child(chip, Some(id("lg-lv")))
            .done()
            .children((to == Some(i)).then(|| edge(div()).left(u(-5.))))
            .children((last && to == Some(i + 1)).then(|| edge(div()).right(u(-5.))))
    }

    /// 段の札を引いている間の指の受け（画面のどこでも）。
    pub(super) fn group_over(&self, cx: &mut Cx) -> Option<AnyElement> {
        self.group.lift.as_ref()?;
        let (a, b) = (cx.entity(), cx.entity());
        let moved = move |x: f32, _: f32, held: bool, _: &mut Window, cx: &mut gpui::App| {
            a.update(cx, |me, cx| if held { me.lift_level(x, cx) } else { me.put_level(cx) })
        };
        Some(listen(moved, move |_, cx| b.update(cx, |me, cx| me.put_level(cx))).into_any_element())
    }

    /// 指の下の置く所: 札の真ん中より左なら、その前。引いた札の前後（動かない所）なら無し。
    fn lift_level(&mut self, x: f32, cx: &mut Cx) {
        let levels = self.arrange().levels;
        let mid = |c: &str| cx.try_global::<Probes>()?.0.get(probe::id("lg-lv", Some(c)).as_ref()).map(|b| b.center().x.as_f32());
        let at = levels.iter().position(|l| mid(&l.column).is_some_and(|m| x < m)).unwrap_or(levels.len());
        let Some((c, to)) = &mut self.group.lift else { return };
        let own = levels.iter().position(|l| l.column == *c).unwrap_or(0);
        let new = (at != own && at != own + 1).then_some(at);
        if *to != new {
            *to = new;
            cx.notify();
        }
    }

    fn put_level(&mut self, cx: &mut Cx) {
        if let Some((c, Some(to))) = self.group.lift.take() {
            let mut a = self.arrange();
            a.shift(&c, to);
            self.set_arrange(&a, cx);
        }
        cx.notify();
    }

    fn set_group_look(&mut self, i: usize, cx: &mut Cx) {
        self.group.pop = None;
        let (heads, suppress) = (LOOKS[i].2, LOOKS[i].3);
        self.set_arrange(&Arrange { heads, suppress, ..self.arrange() }, cx);
    }

    /// 見せ方の 4 つ（1 つだけ選ぶ）。
    fn look_seg(&self, a: &Arrange, pics: bool, cx: &mut Cx) -> Div {
        let mut d = Row::new(div().flex().flex_none()).sideways();
        for (i, (word, tip, ..)) in LOOKS.iter().enumerate() {
            let id = probe::id("lg-look", Some(word));
            let b = div().flex().items_center().h(u(26.)).px(u(9.)).border_1().text_size(u(12.)).cursor_pointer();
            let b =
                b.when(i > 0, |b| b.ml(px(-1.))).when(i == 0, |b| b.rounded_l(u(7.))).when(i + 1 == LOOKS.len(), |b| b.rounded_r(u(7.)));
            let b = if a.look() == Some(i) {
                b.bg(hex(pal::INPUT_SOFT)).border_color(hex(pal::H_INPUT)).text_color(hex(pal::H_INPUT)).font_weight(FontWeight::EXTRA_BOLD)
            } else {
                b.bg(hex(pal::SURFACE)).border_color(hex(pal::LINE)).hover(|s| s.bg(hex(pal::SURFACE_4)))
            };
            let b = b
                .gap(u(5.))
                .children(pics.then(|| Self::look_pic(i)))
                .child(line(*word))
                .id(id.clone())
                .tooltip(move |w, cx| Tooltip::new(*tip).build(w, cx));
            d = d.child(b.on_click(cx.listener(move |me, _, _, cx| me.set_group_look(i, cx))), Some(id));
        }
        d.done()
    }

    /// 見せ方の小さな絵（見出しの帯・省いた面・行の線）。
    fn look_pic(i: usize) -> Div {
        let (heads, block) = (LOOKS[i].2, LOOKS[i].3);
        let bar = |x: f32, y: f32, w: f32, h: f32, c: u32| div().absolute().left(u(x)).top(u(y)).w(u(w)).h(u(h)).bg(hex(c));
        let top = if heads { 5. } else { 0. };
        let x = if block {
            6.
        } else if heads {
            3.
        } else {
            0.
        };
        let rows = [0., 4., 8.].map(|y| y + top).into_iter().filter(|y| *y < 11.).map(|y| bar(x, y, 15. - x, 2., PIC_ROW));
        let d = div().relative().flex_none().w(u(15.)).h(u(11.)).children(rows);
        d.when(heads, |d| d.child(bar(0., 0., 15., 3., pal::H_INPUT))).when(block, |d| d.child(bar(0., top, 4.5, 11. - top, PIC_BLOCK)))
    }

    /// 帯が狭いときの見せ方（選ぶ欄）。
    fn look_pick(&self, a: &Arrange, cx: &mut Cx) -> Div {
        let open = self.group.pop == Some(Pop::Look);
        let b =
            select_box(a.look().map_or("", |i| LOOKS[i].0), open).id("lg-looks").h(u(26.)).w(u(124.)).text_size(u(12.)).cursor_pointer();
        let b = b.on_click(cx.listener(|me, _, w, cx| me.group_pop(Pop::Look, w, cx)));
        let mut d = Row::new(div().relative().flex_none()).child(b, Some("lgLooks".into())).done();
        if open {
            let mut list = Row::new(div().flex().flex_col());
            for (i, (word, ..)) in LOOKS.iter().enumerate() {
                let id = probe::id("lg-look", Some(word));
                let opt = select_opt(*word, a.look() == Some(i)).id(id.clone()).cursor_pointer();
                list = list.child(opt.on_click(cx.listener(move |me, _, _, cx| me.set_group_look(i, cx))), Some(id));
            }
            let list = select_list().id("lg-looklist").occlude().w(u(170.)).child(list.done());
            let list = list.on_mouse_down_out(Self::pop_shut("lgLooks", cx));
            d = d.child(div().absolute().left_0().top(u(28.)).child(drop_list(26., list, 2)));
        }
        d
    }

    /// 帯が表から取る高さ。
    pub(super) fn band_takes(&self) -> f32 {
        if self.arrange().on() {
            BAND
        } else {
            0.
        }
    }

    /// 帯に使える幅（表とスライサーを合わせた幅）。
    pub(super) fn band_room(win: f32) -> f32 {
        win - 2. * GAP - 34. - BAR
    }
}

//! 一覧のカードの設計を直す所（段 G3-5b。今の画面の lotlist-card.js の「デザインを直す」）: カードの足が道具の段に替わり、
//! 項目は掴んで動かす・四隅で大きさ・ダブルクリック（Enter）で項目の面。決まりは model::cardedit、ここは描くことと手を渡すだけ。
//!
//! 直すのは 1 枚のカードだけ（ほかのカードは保存した形のまま）。保存していない変更は、終える・閉じる前に道具の段で聞く。

use super::dnd::listen;
use super::list::ListView;
use super::listcard::{accent_of, bg_of, ink_of, screen, tip, Card, Plan, Pop, FOOT, HEAD};
use super::saved;
use crate::api::{api, q};
use crate::model::boards::scope_opts;
use crate::model::cardedit::{self as ce, calc, Draft, New, Opts, Side, Vm};
use crate::model::cardform::{Item, Kind};
use crate::model::cards;
use crate::probe::{self, Row};
use crate::theme::{fs, head_h, mix, pal, u};
use crate::widgets::{
    alpha, checkbox, drop_list, drop_right, drop_shadow, ghost_btn, ghost_off, hex, line, link_btn, long_list, plain_field, pop_box,
    primary_btn, primary_btn_off, radio, ringed, select_box, select_group, select_list, select_opt,
};
use gpui::prelude::*;
use gpui::{
    div, px, AnyElement, Context, CursorStyle, Div, Entity, Focusable, FontWeight, KeyDownEvent, MouseButton, MouseDownEvent, Pixels,
    Point, ScrollHandle, SharedString, Stateful, Window,
};
use gpui_component::input::{InputEvent, InputState, Textarea, TextareaState};
use serde_json::{json, Value};

type Cx<'a> = Context<'a, ListView>;
type Hand = Box<dyn Fn(&MouseDownEvent, &mut Window, &mut gpui::App)>;
type Click = Box<dyn Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App)>;

/// 道具の段を 1 段で出せるカードの幅・直すときの最小の幅
const ONE_ROW: f32 = 1000.;
const SLIM: f32 = 500.;
/// 直すカードのいちばん狭い幅（道具が 2 段で入る幅。1280 で 3 枚並べたカードの幅より小さく）
const LEAST: f32 = 400.;
/// 項目の面の幅・名の幅・カードとの間
const SIDE: f32 = 344.;
const NAME: f32 = 72.;
/// 書き出しの知らせの高さの目安（これより上にあるカードの足元は、知らせと重ならない）
const NOTE: f32 = 260.;
/// 式の書き方の例（空のときは欄の中に、書いた後は指を置くと出す）。
const EXAMPLE: &str = "例: [合金] + ' / ' + [調質]\n+ は数なら足し、字ならつなぎます";
const APART: f32 = 14.;
/// 直しているカードの下に足す空いた段
pub(super) const MORE: usize = 2;

/// 直すのをやめた後にすること。
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Leave {
    End,
    Close(u32),
    All,
    Start(u32),
}

/// 項目の面の選びの欄。
#[derive(Clone, Copy, PartialEq)]
enum Pick {
    Col,
    Insert,
    Tab,
}

struct Fields {
    label: Entity<InputState>,
    text: Entity<InputState>,
    expr: Entity<TextareaState>,
    name: Entity<InputState>,
    tab: Entity<InputState>,
}

/// 直している所。
pub(super) struct Edit {
    pub no: u32,
    pub d: Draft,
    side: bool,
    /// 項目の面を掴んで動かした所・掴んだ所と、そのときの面の所
    put: Option<(f32, f32)>,
    hold: Option<(Point<Pixels>, (f32, f32))>,
    /// 保存していない変更をどうするか聞いている（決まった後にすること）・保存できたら先へ進む
    ask: Option<Leave>,
    go: bool,
    err: String,
    busy: bool,
    pick: Option<Pick>,
    rename: Option<String>,
    /// 「消す」の 1 回目を押した
    sure: bool,
    home: String,
    std: bool,
    from: Point<Pixels>,
    f: Fields,
    roll: ScrollHandle,
    list: ScrollHandle,
}

/// 決まった形の押せる札（道具の段）。
fn tool(id: &'static str, label: impl Into<SharedString>, menu: Option<bool>) -> Stateful<Div> {
    let b = ghost_btn(label).h(u(28.)).px(u(10.)).gap(u(5.)).cursor_pointer();
    let mark = menu.map(|open| line(if open { "▲" } else { "▼" }).text_size(u(8.)).text_color(hex(pal::MUTED)));
    b.children(mark).id(id)
}

/// 並びの高さ（窓の高さの割合を、行を切らない高さに）。
fn whole(w: &Window, part: f32) -> f32 {
    (w.viewport_size().height.as_f32() / crate::theme::zoom() * part / 26.).floor().max(5.) * 26.
}

fn head(t: &'static str) -> Div {
    line(t).text_size(u(14.)).font_weight(FontWeight::EXTRA_BOLD)
}

/// 項目の面の 1 段（名と中身）。
fn row(t: &'static str, body: impl IntoElement) -> Div {
    let name = line(t).flex_none().w(u(NAME)).text_size(u(fs::SM)).font_weight(FontWeight::BOLD).text_color(hex(pal::MUTED));
    div().flex().items_center().gap(u(8.)).min_h(u(28.)).child(name).child(div().flex_1().min_w_0().child(body))
}

/// 名前と値の置き方の絵（薄い棒が名前・濃い棒が値）。
fn lab_pic(key: &str) -> Div {
    type Bar = (f32, f32, f32, f32);
    let (name, val): (Bar, Bar) = match key {
        "top" => ((6., 6., 20., 4.), (6., 14., 34., 7.)),
        "bottom" => ((6., 18., 20., 4.), (6., 6., 34., 7.)),
        "left" => ((6., 12., 14., 4.), (26., 10., 26., 7.)),
        "spread" => ((6., 12., 14., 4.), (34., 10., 18., 7.)),
        "legend" => ((8., -2., 18., 4.), (6., 11., 34., 7.)),
        "tag" => ((5., 8., 18., 11.), (28., 10., 24., 7.)),
        "inline" => ((6., 12., 14., 4.), (23., 10., 24., 7.)),
        _ => ((0., 0., 0., 0.), (6., 10., 34., 7.)),
    };
    let bar = |(x, y, w, h): (f32, f32, f32, f32), c: u32| div().absolute().left(u(x)).top(u(y)).w(u(w)).h(u(h)).rounded(u(2.)).bg(hex(c));
    let d = div().relative().flex_none().w(u(58.)).h(u(27.)).rounded(u(4.)).border_1().border_color(hex(pal::LINE)).bg(hex(pal::SURFACE));
    d.child(bar(name, if key == "tag" { 0x9dbad6 } else { 0xb4c0ca })).child(bar(val, 0x3f5468))
}

impl ListView {
    /* ---------- 始める・終える ---------- */

    /// no のカードを直しているなら、その下書き。
    pub(super) fn ce_of(&self, no: u32) -> Option<&Edit> {
        self.card.edit.as_ref().filter(|e| e.no == no)
    }

    pub(super) fn ce_start(&mut self, no: u32, w: &mut Window, cx: &mut Cx) {
        if self.card.edit.as_ref().is_some_and(|e| e.no != no) && !self.ce_leave(Leave::Start(no), cx) {
            return;
        }
        let all = self.designs();
        let Some(from) = self.design_now(&all).cloned() else { return };
        let input = |hint: &'static str, w: &mut Window, cx: &mut Cx| cx.new(|cx| InputState::new(w, cx).placeholder(hint));
        let (label, text) = (input("", w, cx), input("字", w, cx));
        let (name, tab) = (input("デザインの名前", w, cx), input("タブの名前", w, cx));
        let expr = cx.new(|cx| TextareaState::new(w, cx).placeholder(EXAMPLE));
        for (st, key) in [(&label, "label"), (&text, "text")] {
            cx.subscribe(st, move |me: &mut ListView, st, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Change) {
                    let t = st.read(cx).value().to_string();
                    me.ce_type(key, t, cx);
                }
            })
            .detach();
        }
        cx.subscribe(&expr, |me: &mut ListView, st, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change) {
                let t = st.read(cx).value().to_string();
                me.ce_type("expr", t, cx);
            }
        })
        .detach();
        cx.subscribe_in(&name, w, |me: &mut ListView, _, ev: &InputEvent, _, cx| match ev {
            InputEvent::PressEnter { .. } => me.ce_save_as(cx),
            InputEvent::Change => cx.notify(),
            _ => {}
        })
        .detach();
        cx.subscribe_in(&tab, w, |me: &mut ListView, _, ev: &InputEvent, _, cx| {
            if matches!(ev, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                me.ce_named(true, cx);
            }
        })
        .detach();
        let see = screen(w);
        if let Some(c) = self.card.at(no) {
            let (x, y, cw, ch) = c.rect;
            c.rect = crate::model::colpanel::inside((x, y, cw.max(LEAST), ch), see, head_h());
            w.focus(&c.focus.clone(), cx);
        }
        self.card.raise(no);
        self.card.pop = None;
        self.card.edit = Some(Edit {
            no,
            d: Draft::new(from),
            side: false,
            put: None,
            hold: None,
            ask: None,
            go: false,
            err: String::new(),
            busy: false,
            pick: None,
            rename: None,
            sure: false,
            home: String::new(),
            std: false,
            from: Point::default(),
            f: Fields { label, text, expr, name, tab },
            roll: ScrollHandle::new(),
            list: ScrollHandle::new(),
        });
        cx.notify();
    }

    /// 直すのを終えて to をする。保存していない変更があれば、先に道具の段で聞く（false: まだ終えていない）。
    pub(super) fn ce_leave(&mut self, to: Leave, cx: &mut Cx) -> bool {
        cx.notify();
        if let Some(e) = self.card.edit.as_mut().filter(|e| e.d.dirty()) {
            e.ask = Some(to);
            let no = e.no;
            self.card.pop = None;
            self.card.raise(no);
            return false;
        }
        self.ce_done(to, cx);
        true
    }

    fn ce_done(&mut self, to: Leave, cx: &mut Cx) {
        self.card.edit = None;
        self.card.pop = None;
        self.card.refocus = true;
        match to {
            Leave::End => {}
            Leave::Close(no) => self.card_shut(no, cx),
            Leave::All => self.card.clear(),
            Leave::Start(no) => self.card.start = Some(no),
        }
        cx.notify();
    }

    /// 表を替える前に: 保存していない変更があれば止めて、道具の段で聞く。
    /// then: 保存か捨てた後にすること（「表を替えて」）
    pub(super) fn ce_holds(&mut self, then: &str, cx: &mut Cx) -> bool {
        if self.card.edit.is_none() || self.ce_leave(Leave::End, cx) {
            return false;
        }
        self.tell(format!("カードのデザインに、保存していない変更があります。保存するか捨ててから、{then}ください"), cx);
        true
    }

    /// Esc: 開いている面・打っている所 → 項目の面 → 聞いている所 → 終える。
    pub(super) fn ce_esc(&mut self, cx: &mut Cx) -> bool {
        let Some(e) = &mut self.card.edit else { return false };
        cx.notify();
        self.card.refocus = true;
        if e.rename.take().is_some() || e.pick.take().is_some() {
            return true;
        }
        if std::mem::take(&mut e.side) || e.ask.take().is_some() {
            return true;
        }
        self.ce_leave(Leave::End, cx);
        true
    }

    /* ---------- 替える ---------- */

    pub(super) fn ce_with(&mut self, f: impl FnOnce(&mut Edit), cx: &mut Cx) {
        if let Some(e) = &mut self.card.edit {
            e.err.clear();
            let was = e.d.dirty();
            f(e);
            e.side &= e.d.item().is_some();
            // 次に直し始めたら、前の知らせ（保存しました など）は役目を終えている
            if !was && e.d.dirty() {
                self.told.0.clear();
            }
        }
        cx.notify();
    }

    fn ce_type(&mut self, key: &'static str, t: String, cx: &mut Cx) {
        self.ce_with(
            |e| {
                e.d.type_in(key, |it| match key {
                    "label" => it.label = t,
                    "expr" => it.expr = t,
                    _ => it.text = t,
                })
            },
            cx,
        );
    }

    /// 打つ欄の字を、選んだ項目に合わせる。
    fn ce_fill(&mut self, w: &mut Window, cx: &mut Cx) {
        let Some(e) = &self.card.edit else { return };
        let Some(it) = e.d.item().cloned() else { return };
        let hint = self.ce_name(&Item { label: String::new(), ..it.clone() });
        let (label, text, expr) = (e.f.label.clone(), e.f.text.clone(), e.f.expr.clone());
        for (st, t) in [(label, it.label), (text, it.text)] {
            st.update(cx, |s, cx| {
                s.set_placeholder(hint.clone(), w, cx);
                if s.value() != t.as_str() {
                    s.set_value(t, w, cx);
                }
            });
        }
        if expr.read(cx).value() != it.expr.as_str() {
            expr.update(cx, |s, cx| s.set_value(it.expr, w, cx));
        }
    }

    /// 項目の面を開く。
    fn ce_open(&mut self, w: &mut Window, cx: &mut Cx) {
        self.card.pop = None;
        self.ce_with(|e| (e.side, e.pick, e.put) = (true, None, None), cx);
        self.ce_fill(w, cx);
        // 開いたら、いちばん上の欄（名前・字）へすぐ打てる
        let Some(e) = &self.card.edit else { return };
        let Some(it) = e.d.item() else { return };
        let field = if matches!(it.kind, Kind::Section | Kind::Text) { &e.f.text } else { &e.f.label };
        field.clone().update(cx, |s, cx| {
            s.focus(w, cx);
            s.select_all(w, cx);
        });
        self.card.refocus = false;
    }

    /// 項目を押した（もう 1 回続けて押すと、項目の面）。
    fn ce_press(&mut self, id: &str, dir: &'static str, e: &MouseDownEvent, w: &mut Window, cx: &mut Cx) {
        w.prevent_default();
        cx.stop_propagation();
        self.card.pop = None;
        // 打つ欄に焦点が残ると、Delete・矢印が項目に効かない
        self.card.refocus = true;
        let (at, twice) = (e.position, e.click_count == 2 && dir.is_empty());
        self.ce_with(
            |e| {
                (e.from, e.pick) = (at, None);
                e.d.grab(id, dir);
                if twice {
                    e.d.drag = None;
                }
            },
            cx,
        );
        if twice {
            self.ce_open(w, cx);
        } else {
            self.ce_fill(w, cx);
        }
    }

    fn ce_drag(&mut self, (x, y): (f32, f32), cx: &mut Cx) {
        if let Some(e) = &mut self.card.edit {
            if let Some((from, (left, top))) = e.hold {
                e.put = Some((left + x - from.x.as_f32(), top + y - from.y.as_f32()));
                return cx.notify();
            }
        }
        let Some(e) = &self.card.edit else { return };
        let Some(k) = self.card.open.iter().position(|c| c.no == e.no) else { return };
        let vms = self.card_vms();
        let plan = self.card_plan(k, &vms[k]);
        let tab = self.card.open[k].tab.clone();
        if let Some(e) = &mut self.card.edit {
            let Some(d) = &e.d.drag else { return };
            let it = e.d.body.items.iter().find(|it| it.id == d.id);
            let Some((top, end)) = it.map(|it| (it.y, it.y + it.h)) else { return };
            let (dx, dy) = (x - e.from.x.as_f32(), y - e.from.y.as_f32());
            let base = if d.dir.starts_with('s') { end } else { top };
            let by = plan.row_at(plan.at(base) + dy) as i64 - base as i64;
            e.d.drag_to((dx / plan.unit).round() as i64, by, &tab);
        }
        cx.notify();
    }

    pub(super) fn ce_drop(&mut self, cx: &mut Cx) {
        if !self.ce_dragging() {
            return;
        }
        if let Some(e) = &mut self.card.edit {
            e.hold = None;
        }
        if let Some(why) = self.card.edit.as_mut().and_then(|e| e.d.drop()) {
            self.tell(why, cx);
        }
        cx.notify();
    }

    pub(super) fn ce_dragging(&self) -> bool {
        self.card.edit.as_ref().is_some_and(|e| e.d.drag.is_some() || e.hold.is_some())
    }

    pub(super) fn ce_listen(&self, cx: &mut Cx) -> impl IntoElement {
        let (a, b) = (cx.entity(), cx.entity());
        let moved = move |x: f32, y: f32, held: bool, _: &mut Window, cx: &mut gpui::App| {
            a.update(cx, |me, cx| if held { me.ce_drag((x, y), cx) } else { me.ce_drop(cx) })
        };
        listen(moved, move |_, cx| b.update(cx, |me, cx| me.ce_drop(cx)))
    }

    fn ce_add(&mut self, new: New, w: &mut Window, cx: &mut Cx) {
        let Some(tab) = self.ce_tab() else { return };
        let dates = ce::date_cols(&self.ce_cols(), &self.cond.dates, &[]);
        self.ce_with(|e| e.d.add(new, &dates, &tab), cx);
        self.ce_show();
        self.ce_open(w, cx);
    }

    /// 選んだ項目が見えるところまで、カードの中を送る。
    fn ce_show(&mut self) {
        let Some(e) = &self.card.edit else { return };
        let (Some(k), Some(it)) = (self.card.open.iter().position(|c| c.no == e.no), e.d.item()) else { return };
        let p = self.card_plan(k, &self.card_vms()[k]);
        let (top, end) = (p.at(it.y), p.at(it.y + it.h));
        let c = &self.card.open[k];
        let (high, mut o) = (c.scroll.bounds().size.height.as_f32(), c.scroll.offset());
        if top + o.y.as_f32() < 0. || end + o.y.as_f32() > high {
            o.y = px(-(top - high / 3.).max(0.));
            c.scroll.set_offset(o);
        }
    }

    fn ce_tab(&self) -> Option<String> {
        let no = self.card.edit.as_ref()?.no;
        Some(self.card.open.iter().find(|c| c.no == no)?.tab.clone())
    }

    /// 項目に置ける列（表示列の並びの順に、全部）。
    fn ce_cols(&self) -> Vec<String> {
        self.layout().arranged(&self.names, "")
    }

    /// 項目の名前（付けた名前 → 列の見出し）。
    fn ce_name(&self, it: &Item) -> String {
        cards::label(it, &|c| self.layout().label(c).to_string())
    }

    /// 式の答え（いまの行）。
    pub(super) fn ce_calc(&self, expr: &str, row: &Value) -> Result<String, String> {
        let l = self.layout();
        let value = |c: &str| match row.get(c) {
            Some(v) => v.clone(),
            None => self.names.iter().find(|n| l.label(n) == c).map_or(Value::Null, |n| row[n].clone()),
        };
        calc(expr, &value)
    }

    /* ---------- タブ ---------- */

    pub(super) fn ce_add_tab(&mut self, w: &mut Window, cx: &mut Cx) {
        let got = self.card.edit.as_mut().map(|e| (e.no, e.d.add_tab()));
        match got {
            Some((no, Ok(id))) => {
                if let Some(c) = self.card.at(no) {
                    c.tab = id.clone();
                }
                self.ce_rename(&id, w, cx);
            }
            Some((_, Err(why))) => self.tell(why, cx),
            None => {}
        }
    }

    pub(super) fn ce_rename(&mut self, id: &str, w: &mut Window, cx: &mut Cx) {
        let Some(e) = &mut self.card.edit else { return };
        let name = e.d.body.tabs.iter().find(|t| t.id == id).map(|t| t.name.clone()).unwrap_or_default();
        e.rename = Some(id.to_string());
        e.f.tab.update(cx, |s, cx| {
            s.set_value(name, w, cx);
            s.focus(w, cx);
            s.select_all(w, cx);
        });
        cx.notify();
    }

    fn ce_named(&mut self, ok: bool, cx: &mut Cx) {
        let Some(e) = &mut self.card.edit else { return };
        if let Some(id) = e.rename.take().filter(|_| ok) {
            let t = e.f.tab.read(cx).value().to_string();
            e.d.rename_tab(&id, &t);
            self.card.refocus = true;
        }
        cx.notify();
    }

    pub(super) fn ce_drop_tab(&mut self, id: &str, cx: &mut Cx) {
        let got = self.card.edit.as_mut().and_then(|e| Some((e.no, e.d.drop_tab(id)?)));
        if let Some((no, (n, to))) = got {
            let first = self.card.edit.as_ref().and_then(|e| e.d.body.tabs.first().map(|t| t.id.clone())).unwrap_or_default();
            if let Some(c) = self.card.at(no).filter(|c| c.tab == id) {
                c.tab = first;
            }
            let words = if n > 0 { format!("タブを外し、{n} 項目を「{to}」へ") } else { "タブを外しました".into() };
            self.tell(words, cx);
        }
        cx.notify();
    }

    /// 名前を変えているタブの打つ欄。
    pub(super) fn ce_tab_field(&self, id: &str, w: &Window, cx: &Cx) -> Option<Div> {
        let e = self.card.edit.as_ref().filter(|e| e.rename.as_deref() == Some(id))?;
        let on = e.f.tab.read(cx).focus_handle(cx).is_focused(w);
        Some(plain_field(&e.f.tab, 26., 13., on).w(u(130.)))
    }

    /* ---------- キー ---------- */

    fn ce_typing(&self, w: &Window, cx: &gpui::App) -> bool {
        self.card.edit.as_ref().is_some_and(|e| {
            let f = &e.f;
            [&f.label, &f.text, &f.name, &f.tab].iter().any(|s| s.read(cx).focus_handle(cx).is_focused(w))
                || f.expr.read(cx).focus_handle(cx).is_focused(w)
        })
    }

    /// 直しているカードのキー（None: カードのふだんのキーへ）。
    pub(super) fn ce_key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Cx) -> Option<bool> {
        let (k, m) = (e.keystroke.key.as_str(), e.keystroke.modifiers);
        let ed = self.card.edit.as_ref()?;
        if m.control && k == "s" {
            if ed.d.owned() {
                self.ce_save(cx);
            } else {
                self.ce_ask_name(w, cx);
            }
            return Some(true);
        }
        if k == "escape" {
            return None;
        }
        if self.ce_typing(w, cx) {
            return Some(false);
        }
        if m.control && k == "z" {
            self.ce_with(|e| e.d.undo(), cx);
            self.ce_fill(w, cx);
            return Some(true);
        }
        if ed.d.sel.is_empty() || m.control {
            return None;
        }
        let dir = match k {
            "left" => (-1, 0),
            "right" => (1, 0),
            "up" => (0, -1),
            "down" => (0, 1),
            "enter" => {
                self.ce_open(w, cx);
                return Some(true);
            }
            "delete" => {
                self.ce_with(|e| e.d.remove(), cx);
                return Some(true);
            }
            _ => return None,
        };
        let corner = match (m.shift, m.alt) {
            (true, true) => "nw",
            (true, false) => "se",
            (false, true) => return None,
            _ => "",
        };
        let tab = self.ce_tab()?;
        let got = self.card.edit.as_mut()?.d.nudge(dir, corner, &tab);
        match got {
            Ok(()) => self.ce_show(),
            Err(why) => self.tell(why, cx),
        }
        cx.notify();
        Some(true)
    }

    /* ---------- 保存 ---------- */

    /// 中身へ書いて、答えが届いたら after。失敗は言葉を面（聞いている段）に出す。
    fn ce_write(
        &mut self,
        (method, path, query, body): (&'static str, String, String, Value),
        after: impl FnOnce(&mut Self, Value, &mut Cx) + 'static,
        cx: &mut Cx,
    ) {
        let Some(e) = self.card.edit.as_mut().filter(|e| !e.busy) else { return };
        (e.busy, e.err) = (true, String::new());
        let task = api(cx).send_keep(cx, method, &path, query, body);
        cx.spawn(async move |this, cx| {
            let got = task.await;
            let _ = this.update(cx, |me, cx| {
                let bad = match &got {
                    Ok(d) => d["error"].as_str().map(String::from),
                    Err(e) => Some(e.clone()),
                };
                if let Some(e) = &mut me.card.edit {
                    e.busy = false;
                    e.go &= bad.is_none();
                    e.err = bad.clone().unwrap_or_default();
                }
                if let (None, Ok(d)) = (bad, got) {
                    after(me, d, cx);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// 書けた: 置いた設計を読み直し、書いた物を選んで、直し続ける（聞かれていたら先へ進む）。
    fn ce_saved(&mut self, d: &Value, words: String, cx: &mut Cx) {
        let id = crate::model::dash::id_of(d);
        self.card.pop = None;
        self.card.refocus = true;
        self.card_load(
            move |me, cx| {
                me.design_pick(&id, cx);
                let new = me.designs().into_iter().find(|x| x.id == id);
                let mut go = None;
                if let (Some(e), Some(new)) = (&mut me.card.edit, new) {
                    e.d.saved(new);
                    go = e.ask.filter(|_| std::mem::take(&mut e.go));
                }
                me.tell(words, cx);
                if let Some(to) = go {
                    me.ce_leave(to, cx);
                }
            },
            cx,
        );
    }

    /// 保存していないデザイン。書けないデザイン（組み込み・ほかの人の物）は、名前を付けて保存するまで保存できない。
    pub(super) fn ce_draft(&self) -> Option<super::leave::Draft> {
        let e = self.card.edit.as_ref().filter(|e| e.d.dirty())?;
        // 保存の答えは、置いた設計を読み直してから d に映る（誤りが無ければ、まだ待っている）
        Some(super::leave::Draft {
            name: format!("カードのデザイン「{}」", e.d.from.name), can: e.d.owned(), busy: e.err.is_empty()
        })
    }

    pub(super) fn ce_keep(&mut self, cx: &mut Cx) {
        if self.ce_draft().is_some() {
            self.ce_save(cx);
        }
    }

    pub(super) fn ce_hush(&mut self) {
        if let Some(e) = &mut self.card.edit {
            e.ask = None;
        }
    }

    pub(super) fn ce_undo(&mut self, cx: &mut Cx) {
        if self.card.edit.is_some() {
            self.ce_done(Leave::End, cx);
        }
    }

    fn ce_save(&mut self, cx: &mut Cx) {
        let Some(e) = self.card.edit.as_mut().filter(|e| e.d.owned()) else { return };
        if let Some(why) = e.d.fault() {
            e.err = why;
            return cx.notify();
        }
        let ask = json!({"body": e.d.body, "base_rev": e.d.from.rev});
        let to = ("PUT", format!("/api/card-forms/{}", e.d.from.id), String::new(), ask);
        let words = format!("「{}」を上書きしました", e.d.from.name);
        self.ce_write(to, |me, d, cx| me.ce_saved(&d, words, cx), cx);
    }

    /// 「名前を付けて保存」の面を開く。
    fn ce_ask_name(&mut self, w: &mut Window, cx: &mut Cx) {
        let all = scope_opts(self.ce_head(), "");
        let Some(e) = &mut self.card.edit else { return };
        let no = e.no;
        let name = format!("{}（直した）", e.d.from.name);
        let ok = |k: &str| all.iter().any(|o| o.ok && o.key == k);
        e.home = Some(e.d.from.home.as_str()).filter(|k| ok(k)).or(all.iter().find(|o| o.ok).map(|o| o.key.as_str())).unwrap_or("").into();
        (e.std, e.sure, e.err) = (false, false, String::new());
        e.f.name.update(cx, |s, cx| {
            s.set_value(name, w, cx);
            s.focus(w, cx);
            s.select_all(w, cx);
        });
        self.card.pop = Some(Pop::Save(no));
        cx.notify();
    }

    fn ce_save_as(&mut self, cx: &mut Cx) {
        let source = format!("card:{}", self.card_key());
        let all = self.designs();
        let Some(e) = &mut self.card.edit else { return };
        let name = e.f.name.read(cx).value().trim().to_string();
        let why = if name.is_empty() {
            Some("名前を入れてください".to_string())
        } else if e.home.is_empty() {
            Some("置ける所がありません（ログイン ID が分かりません）".into())
        } else {
            e.d.fault()
        };
        if let Some(why) = why {
            e.err = why;
            return cx.notify();
        }
        let (method, path, ask) = ce::save_as(&all, &name, &e.home, e.std, &source, &e.d.body);
        let home = crate::model::dash::scope_name(&e.home);
        let star = if e.std { "・★標準" } else { "" };
        let words = format!("「{name}」を保存しました（{home}{star}）");
        self.ce_write((method, path, String::new(), ask), |me, d, cx| me.ce_saved(&d, words, cx), cx);
    }

    fn ce_star(&mut self, cx: &mut Cx) {
        let Some(e) = &self.card.edit else { return };
        let on = !e.d.from.standard;
        let to = ("PUT", format!("/api/card-forms/{}", e.d.from.id), String::new(), json!({"standard": on, "base_rev": e.d.from.rev}));
        let words =
            if on { format!("「{}」を★標準にしました", e.d.from.name) } else { "★標準を外しました".to_string() };
        self.ce_write(to, |me, d, cx| me.ce_saved(&d, words, cx), cx);
    }

    fn ce_delete(&mut self, cx: &mut Cx) {
        let Some(e) = &mut self.card.edit else { return };
        if !std::mem::replace(&mut e.sure, true) {
            return cx.notify();
        }
        let ask = q(&[("rev", &e.d.from.rev.to_string())]);
        let to = ("DELETE", format!("/api/card-forms/{}", e.d.from.id), ask, json!({}));
        let words = format!("デザイン「{}」を消しました（組み込みの標準に戻しました）", e.d.from.name);
        let gone = move |me: &mut Self, _: Value, cx: &mut Cx| {
            me.ce_done(Leave::End, cx);
            me.card_load(
                move |me, cx| {
                    me.design_pick("b:standard", cx);
                    me.tell(words, cx);
                },
                cx,
            );
        };
        self.ce_write(to, gone, cx);
    }

    /* ---------- 見せる値 ---------- */

    pub(super) fn ce_vm(&self, no: u32) -> Option<Vm> {
        let e = self.ce_of(no)?;
        let named = |it: &Item| if matches!(it.kind, Kind::Section | Kind::Text) { it.text.clone() } else { self.ce_name(it) };
        let tab = self.card.open.iter().find(|c| c.no == no).map_or("", |c| c.tab.as_str());
        let row = self.card.open.iter().find(|c| c.no == no).map_or(&Value::Null, |c| &c.row);
        let side = e.d.item().filter(|_| e.side).map(|it| Side {
            head: format!("{}「{}」", ce::kind_name(it), named(it)),
            label: it.label.clone(),
            what: match it.kind {
                Kind::Field => it.col.clone(),
                Kind::Combo => it.expr.clone(),
                Kind::Dates => it.cols.join("・"),
                _ => it.text.clone(),
            },
            note: if it.kind == Kind::Combo { self.ce_calc(&it.expr, row).unwrap_or_else(|e| e) } else { String::new() },
            fold: (it.fold, it.shut),
            st: it.st.clone(),
        });
        Some(Vm {
            name: e.d.from.name.clone(),
            dirty: e.d.dirty(),
            undo: e.d.can_undo(),
            sel: e.d.item().map(&named).unwrap_or_default(),
            at: e.d.body.in_tab(tab).iter().map(|it| (named(it), it.x, it.y, it.w, it.h)).collect(),
            side,
            ask: e.ask.is_some(),
            err: e.err.clone(),
        })
    }

    /* ---------- 方眼の上 ---------- */

    /// 方眼の線（列の境と、1 段ごとの線）。
    pub(super) fn ce_grid(&self, p: &Plan, cols: usize, blank: bool) -> Div {
        let c = alpha(pal::H_INPUT, 0.06);
        let col = |i: usize| {
            let w = p.unit - p.gx;
            div().absolute().left(u(p.side + p.unit * i as f32)).top_0().bottom_0().w(u(w)).bg(c)
        };
        let hint = blank.then(|| {
            let t = "このタブは空です。下の「＋ 項目」で足すか、ほかのタブの項目をダブルクリックして「タブ」でここへ移します";
            let t =
                div().px(u(12.)).py(u(6.)).rounded(u(6.)).bg(hex(pal::SURFACE)).text_color(hex(pal::MUTED)).text_size(u(fs::SM)).child(t);
            div().absolute().inset_0().flex().items_center().justify_center().child(t)
        });
        div().absolute().inset_0().children((0..cols).map(col)).children(hint)
    }

    /// 項目に重ねる、掴む所と四隅のつまみ。
    pub(super) fn ce_grip(&self, k: usize, it: &Item, cx: &mut Cx) -> AnyElement {
        let on = self.card.edit.as_ref().is_some_and(|e| e.d.sel == it.id);
        let hold = |dir: &'static str, cx: &mut Cx| -> Hand {
            let id = it.id.clone();
            Box::new(cx.listener(move |me, e: &MouseDownEvent, w, cx| me.ce_press(&id, dir, e, w, cx)))
        };
        // 見出しの線は字が左の端にあるので、枠を少し外へ
        let out = if it.kind == Kind::Section { -5. } else { 0. };
        // 1 段目の見出しは段が低いので、枠を上へ広げて字を真ん中に見せる
        let up = if it.kind == Kind::Section && it.y == 0 { -5. } else { 0. };
        let d = div()
            .absolute()
            .top(u(up))
            .bottom_0()
            .left(u(out))
            .right(u(out))
            .rounded(u(5.))
            .block_mouse_except_scroll()
            .cursor(CursorStyle::OpenHand);
        let d = if on {
            d.border_2().border_color(hex(pal::H_INPUT))
        } else {
            d.border_1()
                .border_dashed()
                .border_color(hex(0x8fa9c2))
                .hover(|s| s.border_color(hex(pal::H_INPUT)).bg(alpha(pal::H_INPUT, 0.06)))
        };
        let d = d.on_mouse_down(MouseButton::Left, hold("", cx));
        let d = d.id(SharedString::from(format!("ce-it{k}-{}", it.id)));
        if !on {
            return d.into_any_element();
        }
        // つまみは角に大きめに置く（指が入る 16px。見える四角は 9px）
        let mut all = Row::new(div().absolute().top(u(up)).bottom_0().left(u(out)).right(u(out)));
        for dir in ["nw", "ne", "sw", "se"] {
            let cur = if matches!(dir, "nw" | "se") { CursorStyle::ResizeUpLeftDownRight } else { CursorStyle::ResizeUpRightDownLeft };
            let dot = div().size(u(9.)).rounded(u(2.)).bg(hex(pal::SURFACE)).border_2().border_color(hex(pal::H_INPUT));
            let z = div().absolute().flex().items_center().justify_center().size(u(16.)).cursor(cur).block_mouse_except_scroll().child(dot);
            let z = if dir.contains('n') { z.top(u(-7.)) } else { z.bottom(u(-7.)) };
            let z = if dir.contains('w') { z.left(u(-7.)) } else { z.right(u(-7.)) };
            all = all.child(z.on_mouse_down(MouseButton::Left, hold(dir, cx)), Some(probe::id("ce-rz", Some(dir))));
        }
        div().absolute().inset_0().child(d).child(all.sideways().done()).into_any_element()
    }

    /// 引いている間の、置く所の影。
    pub(super) fn ce_ghost(&self, p: &Plan) -> Option<Div> {
        let d = self.card.edit.as_ref()?.d.drag.as_ref().filter(|d| d.moved())?;
        let r = d.to;
        let (ink, words) =
            if d.ok { (pal::H_INPUT, format!("{} × {}", r.w, r.h)) } else { (pal::DANGER, "重なるので置けません".into()) };
        let (top, end) = (p.at(r.y as usize), p.at((r.y + r.h) as usize));
        let b = div().absolute().left(u(p.side + p.unit * r.x as f32)).top(u(p.top + top));
        let b = b.w(u(p.unit * r.w as f32 - p.gx)).h(u((end - top - p.gap).max(12.))).rounded(u(6.));
        let tag = line(words).px(u(8.)).py(u(2.)).rounded(u(999.)).bg(hex(ink)).text_color(hex(pal::ON_FILL));
        let tag = tag.text_size(u(12.)).font_weight(FontWeight::BOLD);
        let b = b.border_2().border_dashed().border_color(hex(ink)).bg(alpha(mix(pal::SURFACE, ink, 0.14), 0.98));
        Some(b.flex().items_center().justify_center().child(tag))
    }

    /// 書き出しの知らせの置き場（列の窓や、直しているカードの足元の段を隠さない所へよける）。
    pub fn note_side(&self, see: (f32, f32)) -> saved::Side {
        if let Some(p) = &self.panel {
            let (left, foot) = p.room();
            return saved::Side::Panel(left, foot);
        }
        // 右下の知らせの幅にかかるカードの、足元の段（直しているカードは道具の段）のいちばん高い所
        let edit = self.card.edit.as_ref().map(|e| e.no);
        let foots = self.card.open.iter().filter(|c| c.rect.0 + c.rect.2 > see.0 - saved::W).map(|c| {
            let (_, y, w, h) = c.rect;
            (see.1 - y - h).max(0.) + if edit == Some(c.no) { Self::ce_bar_high(w) } else { FOOT }
        });
        // 画面の上の方に置いたカードは、知らせと重ならない
        foots.filter(|f| *f < NOTE).reduce(f32::max).map_or(saved::Side::Corner, saved::Side::Above)
    }

    /* ---------- 道具の段 ---------- */

    pub(super) fn ce_bar_high(cw: f32) -> f32 {
        if cw >= ONE_ROW {
            44.
        } else {
            78.
        }
    }

    pub(super) fn ce_bar(&self, e: &Edit, cw: f32, w: &Window, cx: &mut Cx) -> Div {
        // two: 2 段・slim: 2 段で、字と余白も詰める
        let (two, slim) = (cw < ONE_ROW, cw < SLIM);
        let shell = div().flex().flex_none().h(u(Self::ce_bar_high(cw))).px(u(12.)).border_t_1().border_color(hex(pal::AMBER_LINE));
        let shell = shell.bg(hex(pal::AMBER_SOFT)).rounded_b(u(11.));
        if let Some(to) = e.ask {
            return shell.items_center().child(self.ce_asking(e, to, two, cx));
        }
        let dot = div().flex_none().size(u(9.)).rounded(u(999.)).bg(hex(pal::ACCENT));
        let name = line(format!("「{}」を直{}", e.d.from.name, if slim { "す" } else { "しています" }))
            .min_w_0()
            .text_ellipsis()
            .font_weight(FontWeight::EXTRA_BOLD);
        let state = if e.d.dirty() { "変更あり" } else { "変更なし" };
        let state = line(state).flex_none().px(u(8.)).rounded(u(999.)).text_size(u(12.)).font_weight(FontWeight::BOLD);
        let state = if e.d.dirty() {
            state.bg(hex(pal::SURFACE)).text_color(hex(pal::AMBER_INK)).border_1().border_color(hex(pal::AMBER_LINE))
        } else {
            state.text_color(hex(pal::MUTED))
        };
        let mut now = Row::new(div().flex().flex_1().min_w_0().items_center().gap(u(8.)));
        now = now.child(dot, None);
        now = if self.told.0.is_empty() {
            now.child(name.text_size(u(13.5)).text_color(hex(pal::AMBER_INK)), None)
        } else {
            let told = line(self.told.0.clone()).min_w_0().text_ellipsis().font_weight(FontWeight::BOLD);
            now.child(told.text_size(u(13.)).text_color(hex(pal::LL_TEAL_DARK)), None)
        };
        now = now.child(state, None);
        now = if !e.err.is_empty() && self.card.pop.is_none() {
            now.child(line(e.err.clone()).min_w_0().text_ellipsis().text_color(hex(pal::DANGER)).font_weight(FontWeight::BOLD), None)
        } else if e.d.item().is_some() {
            let open = tool("ce-open", "中身と見た目…", None).tooltip(tip("名前・中身・字・色・枠（ダブルクリック・Enter でも）"));
            let open = open.on_click(cx.listener(|me, _, w, cx| me.ce_open(w, cx)));
            let del = tool("ce-del", "外す", None).tooltip(tip("選んだ項目をカードから外します（Delete。元のデータは消えません）"));
            let del = del.on_click(cx.listener(|me, _, _, cx| me.ce_with(|e| e.d.remove(), cx)));
            let hint = "矢印で動かす・Shift＋矢印で大きさ・Delete で外す";
            let hint = line(if cw >= ONE_ROW + 300. && self.told.0.is_empty() { hint } else { "" });
            let hint = hint.flex_1().min_w_0().text_ellipsis().text_size(u(12.)).text_color(hex(pal::MUTED));
            now.child(hint, None).child(open, Some("ce-open".into())).child(del, Some("ce-del".into()))
        } else if !self.told.0.is_empty() {
            now
        } else {
            let hint = "項目を掴んで動かす・四隅で大きさ・ダブルクリックで中身";
            now.child(line(hint).min_w_0().text_ellipsis().text_size(u(12.)).text_color(hex(pal::MUTED)), None)
        };
        let menu = |p: Pop| self.card.pop == Some(p);
        let no = e.no;
        let pop = |p: Pop, cx: &mut Cx| -> Click { Box::new(cx.listener(move |me, _, _, cx| me.card_pop(p, cx))) };
        let hung = |b: Stateful<Div>, id: &'static str, body: Option<AnyElement>, right: bool| {
            let d = Row::new(div().relative().flex_none()).child(b, Some(id.into())).done();
            d.children(body.map(|b| {
                let at = div().absolute().top(u(30.));
                (if right { at.right_0() } else { at.left_0() }).child(b)
            }))
        };
        let trim = |b: Stateful<Div>| b.when(slim, |b| b.px(u(5.)).gap(u(3.)));
        let add = tool("ce-add", "＋ 項目", Some(menu(Pop::Add(no)))).on_click(pop(Pop::Add(no), cx));
        let add = hung(trim(add), "ce-add", menu(Pop::Add(no)).then(|| self.ce_adds(e, w, cx)), false);
        let look = tool("ce-look", "見栄え", Some(menu(Pop::Look(no)))).tooltip(tip("カード全体の色・詰め具合・角・方眼"));
        let look =
            hung(trim(look).on_click(pop(Pop::Look(no), cx)), "ce-look", menu(Pop::Look(no)).then(|| self.ce_looks(e, !slim, cx)), !slim);
        let tab = e.d.body.tabs().is_empty().then(|| {
            let t = tool("ce-tab", "＋ タブ", None).tooltip(tip("項目をタブに分けます（いまの項目は 1 つ目のタブに）"));
            trim(t).on_click(cx.listener(|me, _, w, cx| me.ce_add_tab(w, cx)))
        });
        let undo = if e.d.can_undo() {
            tool("ce-undo", "元に戻す", None).tooltip(tip("1 つ前に戻します（Ctrl＋Z）")).on_click(cx.listener(|me, _, w, cx| {
                me.ce_with(|e| e.d.undo(), cx);
                me.ce_fill(w, cx);
            }))
        } else {
            ghost_off("元に戻す").h(u(28.)).px(u(10.)).id("ce-undo")
        };
        let open = menu(Pop::Save(no));
        // 変えたら「保存」、変えていなければ「終える」が次の手
        let (save, done) = if e.d.dirty() {
            (primary_btn("保存").h(u(28.)).cursor_pointer().id("ce-save"), tool("ce-done", "終える", None))
        } else {
            (tool("ce-save", "保存", None), primary_btn("終える").h(u(28.)).cursor_pointer().id("ce-done"))
        };
        let save = save.gap(u(5.)).child(line(if open { "▲" } else { "▼" }).text_size(u(8.)));
        let save = save.on_click(cx.listener(move |me, _, w, cx| {
            if me.card.pop == Some(Pop::Save(no)) {
                me.card_pop(Pop::Save(no), cx);
            } else {
                me.ce_ask_name(w, cx);
            }
        }));
        let save = hung(trim(save), "ce-save", open.then(|| self.ce_saves(e, w, cx)), true);
        let done = done.when(slim, |b| b.px(u(7.))).on_click(cx.listener(|me, _, _, cx| {
            me.ce_leave(Leave::End, cx);
        }));
        let mut tools =
            Row::new(div().flex().flex_none().items_center().gap(u(if slim { 4. } else { 6. })).when(two, |d| d.w_full())).child(add, None);
        if let Some(t) = tab {
            tools = tools.child(t, Some("ce-tab".into()));
        }
        tools = tools.child(look, None);
        tools = tools.child(trim(undo), Some("ce-undo".into()));
        let tools = tools
            .child(div().when(two, |d| d.flex_1()).w(u(if slim { 0. } else { 6. })), None)
            .child(save, None)
            .child(done, Some("ce-done".into()));
        if two {
            shell.flex_col().justify_center().gap(u(6.)).child(now.done().flex_none()).child(tools.done())
        } else {
            shell.items_center().gap(u(12.)).child(now.done()).child(tools.done())
        }
    }

    /// 保存していない変更をどうするか聞く段。
    fn ce_asking(&self, e: &Edit, to: Leave, two: bool, cx: &mut Cx) -> Div {
        let what = match to {
            Leave::End => "直すのを終える",
            Leave::Close(_) => "カードを閉じる",
            Leave::All => "カードを全部閉じる",
            Leave::Start(_) => "ほかのカードを直す",
        };
        let words =
            if e.err.is_empty() { format!("{what}前に、保存していない変更をどうしますか") } else { e.err.clone() };
        let words = line(words).min_w_0().text_ellipsis().font_weight(FontWeight::EXTRA_BOLD);
        let words = words.text_color(hex(if e.err.is_empty() { pal::AMBER_INK } else { pal::DANGER }));
        let own = e.d.owned();
        let save = primary_btn(if own { "保存する" } else { "名前を付けて保存…" }).h(u(28.)).cursor_pointer().id("ce-ask-save");
        let save = save.on_click(cx.listener(move |me, _, w, cx| {
            if let Some(e) = &mut me.card.edit {
                e.go = true;
            }
            if own {
                me.ce_save(cx);
            } else {
                me.ce_ask_name(w, cx);
            }
        }));
        let no = e.no;
        let open = self.card.pop == Some(Pop::Save(no));
        let save = Row::new(div().relative().flex_none()).child(save, Some("ce-save".into())).done();
        let save = save.children(open.then(|| div().absolute().right_0().top(u(30.)).child(self.ce_name_box(e, cx))));
        let throw = tool("ce-ask-drop", "保存しない", None).text_color(hex(pal::DANGER)).tooltip(tip("直した所は消えます"));
        let throw = throw.on_click(cx.listener(move |me, _, _, cx| me.ce_done(to, cx)));
        let back = tool("ce-ask-back", "直しに戻る", None);
        let back = back.on_click(cx.listener(|me, _, _, cx| {
            me.card.pop = None;
            me.ce_with(|e| (e.ask, e.go) = (None, false), cx);
        }));
        let row = |d: Div| Row::new(d.flex().w_full().items_center().gap(u(8.)));
        // 狭いカードでは、聞く字とボタンを 2 段に
        let (ask, row) = if two {
            (Some(row(div()).child(words, None).done()), row(div().justify_end()))
        } else {
            (None, row(div()).child(words, None).child(div().flex_1(), None))
        };
        let row = row.child(save, None).child(throw, Some("ce-ask-drop".into())).child(back, Some("ce-ask-back".into()));
        div().flex().flex_col().w_full().gap(u(6.)).children(ask).child(row.done())
    }

    /// 「＋ 項目」の並び（置いていない列と、列でない物）。
    fn ce_adds(&self, e: &Edit, w: &Window, cx: &mut Cx) -> AnyElement {
        let (l, cols) = (self.layout(), self.ce_cols());
        let left = e.d.unplaced(&cols);
        let dates = ce::date_cols(&cols, &self.cond.dates, &[]).len();
        let opt = |id: String, name: String, note: String, new: New, cx: &mut Cx| {
            let d = select_opt(name, false).id(SharedString::from(id)).cursor_pointer();
            let d = d.child(line(note).flex_none().text_size(u(11.5)).text_color(hex(pal::MUTED)));
            d.on_click(cx.listener(move |me, _, w, cx| me.ce_add(new.clone(), w, cx)))
        };
        let mut list = Row::new(div().flex().flex_col());
        for c in &left {
            let id = format!("ce-add={}", l.label(c));
            list = list.child(opt(id.clone(), l.label(c).into(), String::new(), New::Field(c.clone()), cx), Some(id.into()));
        }
        let first = left.first().or(cols.first()).cloned().unwrap_or_default();
        let mut rest = Row::new(div().flex().flex_col());
        let more = [
            ("見出しの線", "まとまりを分ける", New::Line(false)),
            ("畳める見出し", "押して開く・畳む", New::Line(true)),
            ("日付のまとまり", "日付の順に並べ、間の日数を出す", New::Dates),
            ("組み合わせた項目", "式で列をつなぐ・計算する", New::Combo(first)),
            ("字", "決まった文", New::Text),
        ];
        for (name, note, new) in more {
            if new == New::Dates && dates == 0 {
                continue;
            }
            let id = format!("ce-add={name}");
            rest = rest.child(opt(id.clone(), name.into(), note.into(), new, cx), Some(id.into()));
        }
        let high = whole(w, 0.35);
        let title = if left.is_empty() {
            "列は全部置いてあります".to_string()
        } else {
            format!("置いていない列（{}）", left.len())
        };
        let body = select_list().id("ce-add-pop").occlude().w(u(340.)).child(select_group("列でない物")).child(rest.done());
        let body = body.child(div().h(px(1.)).my(u(4.)).bg(hex(pal::LINE_SOFT))).child(select_group(title));
        let body = body.when(!left.is_empty(), |d| d.child(long_list(div().id("ce-add-cols").child(list.done()), &e.list, high)));
        drop_list(28., body.on_mouse_down_out(self.pop_off("ce-add", cx)), 3)
    }

    /// 並んだ選び（1 つだけ。いまの物は藍の地）。
    fn ce_seg(name: &'static str, opts: Opts, cur: &str, hit: impl Fn(&mut Self, &str, &mut Cx) + Clone + 'static, cx: &mut Cx) -> Div {
        let mut d = Row::new(div().flex().flex_none().h(u(27.)).rounded(u(7.)).border_1().border_color(hex(pal::LINE)).overflow_hidden());
        for (i, (v, t)) in opts.iter().enumerate() {
            let (on, hit) = (*v == cur, hit.clone());
            let b = div().id((name, i)).flex().items_center().px(u(9.)).h_full().text_size(u(12.5)).cursor_pointer().child(line(*t));
            let b = b.when(i > 0, |b| b.border_l_1().border_color(hex(pal::LINE)));
            // 塗りの角を枠の丸みに合わせる（はみ出しを切る箱は四角く切るので、角が枠の外に点で残る）
            let b = b.when(i == 0, |b| b.rounded_l(u(6.))).when(i + 1 == opts.len(), |b| b.rounded_r(u(6.)));
            let b = if on {
                b.bg(hex(pal::H_INPUT)).text_color(hex(pal::ON_FILL)).font_weight(FontWeight::BOLD)
            } else {
                b.bg(hex(pal::SURFACE)).hover(|s| s.bg(hex(pal::INPUT_SOFT)))
            };
            d = d.child(b.on_click(cx.listener(move |me, _, _, cx| hit(me, v, cx))), Some(probe::id(name, Some(v))));
        }
        div().flex().child(d.done())
    }

    /// 色の見本の並び（「標準」は字の札。いまの物は輪で囲む）。
    fn ce_swatches(
        name: &'static str,
        opts: Opts,
        cur: &str,
        paint: fn(&str) -> (u32, u32),
        hit: impl Fn(&mut Self, &str, &mut Cx) + Clone + 'static,
        cx: &mut Cx,
    ) -> Div {
        let mut d = Row::new(div().flex().items_center().gap(u(3.)));
        for (i, (v, t)) in opts.iter().enumerate() {
            let (on, hit, (bg, ink)) = (*v == cur, hit.clone(), paint(v));
            let b = div().id((name, i)).flex().flex_none().items_center().justify_center().h(u(22.)).rounded(u(5.)).border_1();
            let b = b.border_color(hex(0xb9c6d0)).bg(hex(bg)).text_color(hex(ink)).font_weight(FontWeight::BOLD).cursor_pointer();
            let b = match (v.is_empty(), bg == pal::SURFACE && ink != pal::INK || *v == "ink") {
                (true, _) => b.px(u(5.)).text_size(u(11.)).child(line("標準")),
                (_, true) => b.w(u(20.)).text_size(u(13.)).child("あ"),
                // 字の無い見本は、選んだ物に ✓（輪だけでは弱い）
                _ => b.w(u(20.)).text_size(u(12.)).when(on, |b| b.child("✓")),
            };
            let b = if on { ringed_id(b, name, i) } else { b };
            let b = b.tooltip(tip(*t)).on_click(cx.listener(move |me, _, _, cx| hit(me, v, cx)));
            d = d.child(b, Some(probe::id(name, Some(if v.is_empty() { "標準" } else { v }))));
        }
        d.done()
    }

    /// 名前と値の置き方を、絵で選ぶ。
    fn ce_labs(name: &'static str, cur: &str, hit: impl Fn(&mut Self, &str, &mut Cx) + Clone + 'static, cx: &mut Cx) -> Div {
        let mut out = div().flex().flex_col().gap(u(5.));
        for (r, part) in ce::LAB.chunks(4).enumerate() {
            let mut d = Row::new(div().flex().gap(u(5.)));
            for (i, (v, t, why)) in part.iter().enumerate() {
                let (on, hit) = (*v == cur, hit.clone());
                let b = div().id((name, r * 4 + i)).flex().flex_col().flex_1().items_center().gap(u(3.)).py(u(5.)).rounded(u(7.));
                let b =
                    b.border(px(if on { 2. } else { 1. })).border_color(hex(if on { pal::H_INPUT } else { pal::LINE })).cursor_pointer();
                let b = b.bg(hex(if on { pal::INPUT_SOFT } else { pal::SURFACE })).hover(|s| s.border_color(hex(pal::H_INPUT)));
                let word = line(*t).text_size(u(11.5)).when(on, |t| t.font_weight(FontWeight::BOLD).text_color(hex(pal::H_INPUT)));
                let b = b.child(lab_pic(v)).child(word).tooltip(tip(*why));
                d = d.child(b.on_click(cx.listener(move |me, _, _, cx| hit(me, v, cx))), Some(probe::id(name, Some(v))));
            }
            out = out.child(d.done());
        }
        out
    }

    /// カード全体の見栄え。
    fn ce_looks(&self, e: &Edit, right: bool, cx: &mut Cx) -> AnyElement {
        let (b, th) = (&e.d.body, e.d.theme());
        let set = |key: &'static str| move |me: &mut Self, v: &str, cx: &mut Cx| me.ce_with(|e| e.d.look(key, v), cx);
        const RADIUS: Opts = &[("0", "角"), ("5", "少し"), ("9", "標準"), ("14", "丸く")];
        const ROW: Opts = &[("40", "低い"), ("48", "標準"), ("60", "高い")];
        const COLS: Opts = &[("8", "8"), ("12", "12"), ("16", "16"), ("24", "24")];
        let body = pop_box(SIDE + 12.).child(head("カード全体の見栄え"));
        let body = body
            .child(row("色", Self::ce_swatches("cl-accent", ce::ACCENTS, &th.accent, |k| (accent_of(k), pal::ON_FILL), set("accent"), cx)))
            .child(row("詰め具合", Self::ce_seg("cl-density", ce::DENSITY, &th.density, set("density"), cx)))
            .child(row("角の丸み", Self::ce_seg("cl-radius", RADIUS, &th.radius.to_string(), set("radius"), cx)))
            .child(row("段の高さ", Self::ce_seg("cl-row", ROW, &b.row.to_string(), set("row"), cx)))
            .child(row("方眼の列", Self::ce_seg("cl-cols", COLS, &b.cols.to_string(), set("cols"), cx)));
        let labs =
            line("名前と値の置き方（全部の項目に当てる）").text_size(u(fs::SM)).font_weight(FontWeight::BOLD).text_color(hex(pal::MUTED));
        let body = body.child(labs.mt(u(2.))).child(Self::ce_labs("cl-lab", e.d.lab_all(), set("lab"), cx));
        let body = body.id("ce-look-pop").occlude().on_mouse_down_out(self.pop_off("ce-look", cx));
        if right {
            drop_right(28., body, 3)
        } else {
            drop_list(28., body, 3)
        }
    }

    /// 「保存」の面: 上書き・名前を付けて保存・★標準・消す・元に戻す。
    fn ce_saves(&self, e: &Edit, _: &Window, cx: &mut Cx) -> AnyElement {
        self.ce_name_box(e, cx)
    }

    fn ce_name_box(&self, e: &Edit, cx: &mut Cx) -> AnyElement {
        let (own, asked) = (e.d.owned(), e.ask.is_some());
        let mut b = Row::new(pop_box(400.));
        let mut back = (e.d.dirty() && !asked).then(|| {
            let back =
                link_btn("変更を捨てる").id("cs-reset").cursor_pointer().tooltip(tip("保存した形に戻します（元に戻す で取り消せます）"));
            back.on_click(cx.listener(|me, _, w, cx| {
                me.card.pop = None;
                me.ce_with(|e| e.d.reset(), cx);
                me.ce_fill(w, cx);
            }))
        });
        if own && !asked {
            let over = format!("「{}」に上書き保存", e.d.from.name);
            let over = if e.d.dirty() {
                primary_btn(over).cursor_pointer().id("cs-over").on_click(cx.listener(|me, _, _, cx| me.ce_save(cx)))
            } else {
                primary_btn_off(over).id("cs-over").tooltip(tip("変更はありません"))
            };
            let key = line("Ctrl＋S").text_size(u(12.)).text_color(hex(pal::MUTED));
            let over = Row::new(div().flex().items_center().gap(u(10.))).child(over.min_w_0(), Some("cs-over".into())).child(key, None);
            // いまのデザインに効く手は上に、新しく作る手は線の下に分ける
            let star = if e.d.from.standard { "★標準を外す" } else { "このデザインを★標準にする" };
            let star = link_btn(star).id("cs-star").cursor_pointer().on_click(cx.listener(|me, _, _, cx| me.ce_star(cx)));
            let star = star.tooltip(tip("この表のカードを開いたときに、いまのデザインを当てます"));
            let del = link_btn(if e.sure { "本当に消す" } else { "このデザインを消す" }).id("cs-del").cursor_pointer();
            let del = del.text_color(hex(pal::DANGER)).on_click(cx.listener(|me, _, _, cx| me.ce_delete(cx)));
            let mut row = Row::new(div().flex().items_center().gap(u(16.)));
            // 消す前の念押しでは、ほかの手を引っ込めて何が起きるかを書く
            if e.sure {
                back = None;
                row = row.child(line("消すと元に戻せません").font_weight(FontWeight::BOLD), None);
            } else {
                row = row.child(star, Some("cs-star".into()));
                if let Some(back) = back.take() {
                    row = row.child(back, Some("cs-reset".into()));
                }
            }
            let mut row = row.child(div().flex_1(), None);
            if e.sure {
                let no = link_btn("やめる").id("cs-keep").cursor_pointer();
                row = row.child(no.on_click(cx.listener(|me, _, _, cx| me.ce_with(|e| e.sure = false, cx))), Some("cs-keep".into()));
            }
            let row = row.child(del, Some("cs-del".into()));
            b = b.child(over.done(), None).child(row.done(), None).child(div().h(px(1.)).bg(hex(pal::LINE_SOFT)), None);
        }
        b = b
            .child(head(if own && !asked { "別の名前で保存" } else { "名前を付けて保存" }), None)
            .child(plain_field(&e.f.name, 32., 13.5, true), Some("cs-name".into()));
        let mut homes = Row::new(div().flex().flex_col().gap(u(2.)));
        for o in scope_opts(self.ce_head(), &e.home) {
            let d = div()
                .id(SharedString::from(format!("cs-home-{}", o.key)))
                .flex()
                .items_center()
                .gap(u(7.))
                .min_h(u(26.))
                .child(radio(o.on, !o.ok));
            let d = d.child(line(o.name.clone()).flex_none().font_weight(FontWeight::BOLD));
            let note = if o.ok { format!("見える: {}・直せる: {}", o.see, o.edit) } else { o.why.clone() };
            let d = d.child(line(note).min_w_0().text_ellipsis().text_size(u(11.5)).text_color(hex(pal::MUTED)));
            let key = o.key.clone();
            let d = if o.ok {
                d.cursor_pointer().on_click(cx.listener(move |me, _, _, cx| me.ce_with(|e| e.home = key.clone(), cx)))
            } else {
                d.text_color(hex(pal::MUTED))
            };
            homes = homes.child(d, Some(probe::id("cs-home", Some(&o.key))));
        }
        let std = div().id("cs-std").flex().items_center().gap(u(7.)).cursor_pointer().child(checkbox(e.std, false, false));
        let std = std.child(line(if own && !asked {
            "新しい方を★標準にする"
        } else {
            "★標準にする（この表のカードを開いたときに当てる）"
        }));
        let std = std.on_click(cx.listener(|me, _, _, cx| me.ce_with(|e| e.std = !e.std, cx)));
        let go = if e.busy {
            primary_btn_off("保存しています").id("cs-ok")
        } else if own && !asked {
            ghost_btn("別の名前で保存").cursor_pointer().id("cs-ok").on_click(cx.listener(|me, _, _, cx| me.ce_save_as(cx)))
        } else {
            primary_btn("保存").cursor_pointer().id("cs-ok").on_click(cx.listener(|me, _, _, cx| me.ce_save_as(cx)))
        };
        let err = line(e.err.clone()).flex_1().min_w_0().text_size(u(12.5)).font_weight(FontWeight::BOLD).text_color(hex(pal::DANGER));
        let foot = Row::new(div().flex().items_center().gap(u(8.))).child(err.whitespace_normal(), None).child(go, Some("cs-ok".into()));
        b = b.child(homes.done(), None).child(std, Some("cs-std".into())).child(foot.done(), None);
        if let Some(back) = back {
            b = b.child(div().flex().child(back), Some("cs-reset".into()));
        }
        let off = self.pop_off("ce-save", cx);
        drop_right(28., b.done().id("ce-save-pop").occlude().on_mouse_down_out(off), 3)
    }

    /* ---------- 項目の面 ---------- */

    /// 項目の面（カードの左の外。空きが無ければ右、どちらも無ければカードの中の、選んだ項目と反対の側）。
    pub(super) fn ce_side(&self, vms: &[super::listcard::Vm], w: &Window, cx: &mut Cx) -> Option<Div> {
        let e = self.card.edit.as_ref().filter(|e| e.side)?;
        let it = e.d.item()?;
        let k = self.card.open.iter().position(|c| c.no == e.no)?;
        let (c, see) = (&self.card.open[k], screen(w));
        let p = self.card_plan(k, &vms[k]);
        let (x, y, cw, ch) = c.rect;
        let mid = p.side + p.unit * (it.x as f32 + it.w as f32 / 2.);
        let left = if x - SIDE - APART >= 8. {
            x - SIDE - APART
        } else if x + cw + SIDE + APART <= see.0 - 8. {
            x + cw + APART
        } else if mid > cw / 2. {
            x + 12.
        } else {
            x + cw - SIDE - 22.
        };
        // カードの中に出すときは、道具の段を隠さない
        let inside = left > x && left < x + cw;
        let end = if inside { y + ch - Self::ce_bar_high(cw) } else { see.1 };
        let dates = ce::date_cols(&self.ce_cols(), &self.cond.dates, &it.cols).len();
        let room = end - head_h() - 16.;
        // 低い窓では段の間を詰めて、送らずに全部見せる
        let gap = if Self::side_high(it, e, dates, 8.) <= room { 8. } else { 5. };
        let high = Self::side_high(it, e, dates, gap).min(room);
        let on = y + HEAD + p.top + p.at(it.y) + c.scroll.offset().y.as_f32();
        let from = x + p.side + p.unit * it.x as f32;
        let wide = (from, from + p.unit * it.w as f32 - p.gx);
        let at = (on, on + p.at(it.y + it.h) - p.at(it.y) - p.gap);
        let top_at = |left: f32| {
            let clear = ce::clear_of(wide, (left, left + SIDE), at, high, (head_h() + 8., see.1 - 8.));
            clear.unwrap_or((on - 40.).min(end - high - 8.).max(head_h() + 8.))
        };
        // カードの頭に掛かるなら、頭の字とボタンの間へ
        let left = if inside && top_at(left) < y + HEAD { ce::between((x, cw), wide, SIDE).unwrap_or(left) } else { left };
        let top = top_at(left);
        // 掴んで動かした面は、窓の外へ出さない
        let (left, top) =
            e.put.map_or((left, top), |(l, t)| (l.min(see.0 - SIDE - 8.).max(8.), t.min(see.1 - high - 8.).max(head_h() + 8.)));
        let d = div().absolute().left(u(left)).top(u(top - head_h())).w(u(SIDE)).h(u(high)).flex().flex_col().occlude();
        let d =
            d.rounded(u(10.)).border_2().border_color(hex(pal::H_INPUT)).bg(hex(pal::SURFACE)).text_size(u(13.)).text_color(hex(pal::INK));
        let d = d.shadow(vec![drop_shadow(0., 14., 40., alpha(0x0a1e2d, 0.30))]);
        let name = &vms[k].edit.as_ref()?.side.as_ref()?.head;
        let x = div().id("ci-x").flex().flex_none().items_center().justify_center().size(u(26.)).rounded(u(6.)).cursor_pointer().child("×");
        let x = x.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
        let x = x.hover(|s| s.bg(hex(pal::SURFACE_4))).text_size(u(16.)).tooltip(tip("閉じる（Esc）"));
        let x = x.on_click(cx.listener(|me, _, _, cx| {
            me.card.refocus = true;
            me.ce_with(|e| e.side = false, cx)
        }));
        let bar =
            Row::new(div().flex().flex_none().items_center().h(u(38.)).pl(u(12.)).pr(u(6.)).rounded_t(u(8.)).bg(hex(pal::INPUT_SOFT)));
        let title = line(name.clone()).flex_1().min_w_0().text_ellipsis().font_weight(FontWeight::EXTRA_BOLD).text_color(hex(pal::H_INPUT));
        let grab = cx.listener(move |me, m: &MouseDownEvent, _, cx| me.ce_with(|e| e.hold = Some((m.position, (left, top))), cx));
        let bar = bar.child(title, None).child(x, Some("ci-x".into())).done();
        let bar = bar.cursor(CursorStyle::OpenHand).on_mouse_down(MouseButton::Left, grab);
        let bar = Row::new(div()).child(bar, Some("ci-head".into())).done();
        let del = link_btn("この項目を外す").id("ci-del").cursor_pointer().text_color(hex(pal::DANGER));
        let del = del.on_click(cx.listener(|me, _, _, cx| me.ce_with(|e| e.d.remove(), cx)));
        let size = line(format!("{} × {} 升（四隅で変えられます）", it.w, it.h)).flex_1().text_size(u(12.)).text_color(hex(pal::MUTED));
        let foot = div().flex().flex_none().items_center().h(u(36.)).px(u(12.)).border_t_1().border_color(hex(pal::LINE_SOFT));
        let foot = Row::new(foot).child(size, None).child(del, Some("ci-del".into())).done();
        let body = div().id("ci-body").child(self.ce_fields(it, e, c, gap, w, cx));
        let body = long_list(body, &e.roll, high - 38. - 36. - 4.);
        let d = d.child(bar).child(div().flex_1().min_h_0().child(body)).child(foot);
        Some(d.on_key_down(cx.listener(|me, e: &KeyDownEvent, w, cx| {
            let done = match e.keystroke.key.as_str() {
                "escape" => me.ce_esc(cx),
                _ => me.ce_key(e, w, cx).unwrap_or(false),
            };
            if done {
                cx.stop_propagation();
            }
        })))
    }

    /// 面の高さ（ce_fields の段の高さと数から。gap: 段の間）。
    fn side_high(it: &Item, e: &Edit, dates: usize, gap: f32) -> f32 {
        const ROW: f32 = 28.;
        let mut rows = vec![ROW; if it.kind == Kind::Section { 3 } else { 5 }];
        rows.extend((!matches!(it.kind, Kind::Section | Kind::Text)).then_some(ROW));
        rows.extend((!e.d.body.tabs().is_empty()).then_some(ROW));
        match it.kind {
            Kind::Combo => rows.extend([64., ROW, 21.]),
            Kind::Dates => rows.push((dates.div_ceil(3) as f32 * 27. - 3.).max(ROW)),
            Kind::Section => rows.extend([ROW, ROW]),
            _ => rows.push(ROW),
        }
        if matches!(it.kind, Kind::Field | Kind::Combo) {
            rows.extend([20., 128.]);
        }
        // 頭・足・線・上下の余白
        38. + 36. + 8. + 20. + rows.iter().sum::<f32>() + gap * (rows.len() - 1) as f32
    }

    fn ce_fields(&self, it: &Item, e: &Edit, c: &Card, gap: f32, w: &Window, cx: &mut Cx) -> Div {
        let st = &it.st;
        let set = |key: &'static str| move |me: &mut Self, v: &str, cx: &mut Cx| me.ce_with(|e| e.d.style(key, v), cx);
        let on = |s: &Entity<InputState>, cx: &Cx| s.read(cx).focus_handle(cx).is_focused(w);
        let mut b = Row::new(div().flex().flex_col().gap(u(gap)).px(u(12.)).py(u(10.)));
        if !matches!(it.kind, Kind::Section | Kind::Text) {
            let f = plain_field(&e.f.label, 28., 13., on(&e.f.label, cx));
            b = b.child(row("名前", Row::new(div()).child(f, Some("ci-label".into())).done()), None);
        }
        match it.kind {
            Kind::Field => b = b.child(row("列", self.ce_pick(Pick::Col, self.layout().label(&it.col).to_string(), it, e, w, cx)), None),
            Kind::Combo => {
                let focus = e.f.expr.read(cx).focus_handle(cx).is_focused(w);
                let area = Textarea::new(&e.f.expr).appearance(false).h(u(58.)).w_full().text_size(u(13.));
                let f = div().h(u(64.)).px(u(2.)).py(u(2.)).border_1().border_color(hex(pal::LINE)).rounded(u(6.)).bg(hex(pal::SURFACE));
                let f = (if focus { ringed(f, pal::H_INPUT) } else { f }).child(area).id("ci-expr").tooltip(tip(EXAMPLE));
                let got = self.ce_calc(&it.expr, &c.row);
                let (ink, words) = match got {
                    Ok(t) if t.is_empty() => (pal::MUTED, "いまの行: （空）".to_string()),
                    Ok(t) => (pal::H_INPUT, format!("いまの行: {t}")),
                    Err(why) => (pal::DANGER, why),
                };
                b = b.child(row("式", Row::new(div()).child(f, Some("ci-expr".into())).done()), None);
                b = b.child(row("", self.ce_pick(Pick::Insert, "＋ 列を式に足す".into(), it, e, w, cx)), None);
                let words =
                    div().pl(u(NAME + 8.)).max_h(u(40.)).overflow_hidden().text_size(u(12.5)).font_weight(FontWeight::BOLD).child(words);
                b = b.child(words.text_color(hex(ink)), None);
            }
            Kind::Dates => {
                let mut d = Row::new(div().flex().flex_wrap().gap_x(u(12.)).gap_y(u(3.)));
                let cols = self.ce_cols();
                for col in ce::date_cols(&cols, &self.cond.dates, &it.cols) {
                    let (name, all, key) = (self.layout().label(&col).to_string(), cols.clone(), col.clone());
                    let on = it.cols.contains(&col);
                    let x =
                        div().id(SharedString::from(format!("ci-date-{col}"))).flex().items_center().gap(u(6.)).h(u(24.)).cursor_pointer();
                    let x = x.child(checkbox(on, false, false)).child(line(name.clone()));
                    let x = x.on_click(
                        cx.listener(move |me, _, _, cx| me.ce_with(|e| e.d.edit(|it| ce::turn_date(&mut it.cols, &key, &all)), cx)),
                    );
                    d = d.child(x, Some(probe::id("ci-date", Some(&name))));
                }
                b = b.child(row("入れる列", d.done()), None);
            }
            _ => {
                let f = plain_field(&e.f.text, 28., 13., on(&e.f.text, cx));
                b = b.child(row("字", Row::new(div()).child(f, Some("ci-text".into())).done()), None);
            }
        }
        if it.kind == Kind::Section {
            let check = |id: &'static str, t: &'static str, on: bool, off: bool| {
                let ink = if off { pal::DISABLED } else { pal::INK };
                div().id(id).flex().items_center().gap(u(6.)).child(checkbox(on, false, off)).child(line(t)).text_color(hex(ink))
            };
            let fold = check("ci-fold", "押して畳む", it.fold, false).cursor_pointer().on_click(
                cx.listener(|me, _, _, cx| me.ce_with(|e| e.d.edit(|it| (it.fold, it.shut) = (!it.fold, it.shut && !it.fold)), cx)),
            );
            let shut = check("ci-shut", "はじめは畳む", it.shut, !it.fold);
            let shut = if it.fold {
                shut.cursor_pointer().on_click(cx.listener(|me, _, _, cx| me.ce_with(|e| e.d.edit(|it| it.shut = !it.shut), cx)))
            } else {
                shut
            };
            let d = Row::new(div().flex().gap(u(14.))).child(fold, Some("ci-fold".into())).child(shut, Some("ci-shut".into()));
            b = b.child(row("畳む", d.done()), None);
        }
        if !e.d.body.tabs().is_empty() {
            let now = e.d.body.tab_of(&it.tab);
            let name = e.d.body.tabs.iter().find(|t| t.id == now).map_or(String::new(), |t| t.name.clone());
            b = b.child(row("タブ", self.ce_pick(Pick::Tab, name, it, e, w, cx)), None);
        }
        let bold = div().id("ci-bold").flex().items_center().gap(u(6.)).cursor_pointer().child(checkbox(st.bold, false, false));
        let bold = bold.child(line("太字").font_weight(FontWeight::BOLD));
        let flip = if st.bold { "false" } else { "true" };
        let bold = bold.on_click(cx.listener(move |me, _, _, cx| me.ce_with(|e| e.d.style("bold", flip), cx)));
        let size = Row::new(div().flex().items_center().gap(u(12.))).child(Self::ce_seg("ci-fs", ce::FS, &st.fs, set("fs"), cx), None);
        // 見出しの線と日付はいつも太字で、見出しは地も枠も持たない（効かない選びは出さない）
        let head = it.kind == Kind::Section;
        let size = if head || it.kind == Kind::Dates { size } else { size.child(bold, Some(probe::id("ci-bold", Some(flip)))) };
        b = b.child(row("字の大きさ", size.done()), None).child(
            row("字の色", Self::ce_swatches("ci-color", ce::COLORS, &st.color, |k| (pal::SURFACE, ink_of(k)), set("color"), cx)),
            None,
        );
        let align = row("揃え", Self::ce_seg("ci-align", ce::ALIGN, &st.align, set("align"), cx));
        b = if head {
            b.child(align, None)
        } else {
            b.child(row("地の色", Self::ce_swatches("ci-bg", ce::BGS, &st.bg, |k| (bg_of(k), pal::INK), set("bg"), cx)), None)
                .child(align, None)
                .child(row("枠", Self::ce_seg("ci-border", ce::BORDER, &st.border, set("border"), cx)), None)
        };
        if matches!(it.kind, Kind::Field | Kind::Combo) {
            let t = line("名前と値の置き方").text_size(u(fs::SM)).font_weight(FontWeight::BOLD).text_color(hex(pal::MUTED));
            b = b.child(t, None).child(Self::ce_labs("ci-lab", &st.lab, set("lab"), cx), None);
        }
        b.done()
    }

    /// 面の中の選びの欄（列・式に足す列・タブ）。
    fn ce_pick(&self, p: Pick, now: String, it: &Item, e: &Edit, w: &Window, cx: &mut Cx) -> Div {
        let open = e.pick == Some(p);
        let id = match p {
            Pick::Col => "ci-col",
            Pick::Insert => "ci-ins",
            Pick::Tab => "ci-tab",
        };
        let sel = select_box(now, open).h(u(28.)).id(id).cursor_pointer();
        let sel =
            sel.on_click(cx.listener(move |me, _, _, cx| me.ce_with(|e| e.pick = if e.pick == Some(p) { None } else { Some(p) }, cx)));
        let d = Row::new(div().relative()).child(sel, Some(id.into())).done();
        if !open {
            return d;
        }
        let l = self.layout();
        let all: Vec<(String, String, bool)> = match p {
            Pick::Tab => e.d.body.tabs.iter().map(|t| (t.id.clone(), t.name.clone(), t.id == e.d.body.tab_of(&it.tab))).collect(),
            _ => self.ce_cols().into_iter().map(|c| (c.clone(), l.label(&c).to_string(), p == Pick::Col && c == it.col)).collect(),
        };
        let mut list = Row::new(div().flex().flex_col());
        for (key, name, on) in all {
            let o = select_opt(name.clone(), on).id(SharedString::from(format!("{id}-{key}"))).cursor_pointer();
            let o = o.on_click(cx.listener(move |me, _, w, cx| me.ce_choose(p, &key, w, cx)));
            list = list.child(o, Some(format!("opt:{id}|{name}").into()));
        }
        let high = whole(w, 0.4);
        let body = select_list().id("ci-pop").occlude().w(u(240.)).child(long_list(div().id("ci-opts").child(list.done()), &e.list, high));
        let off = cx.listener(move |me, e: &MouseDownEvent, _, cx| {
            if !super::listcond::pressed(id, e, cx) {
                me.ce_with(|e| e.pick = None, cx);
            }
        });
        d.child(div().absolute().left_0().top(u(30.)).child(drop_list(28., body.on_mouse_down_out(off), 4)))
    }

    fn ce_choose(&mut self, p: Pick, key: &str, w: &mut Window, cx: &mut Cx) {
        let key = key.to_string();
        if p == Pick::Tab {
            let no = self.card.edit.as_ref().map_or(0, |e| e.no);
            if let Some(c) = self.card.at(no) {
                c.tab = key.clone();
            }
        }
        self.ce_with(
            |e| {
                e.pick = None;
                match p {
                    Pick::Col => e.d.edit(|it| it.col = key),
                    Pick::Insert => e.d.edit(|it| it.expr = ce::with_col(&it.expr, &key)),
                    Pick::Tab => e.d.to_tab(&key),
                }
            },
            cx,
        );
        self.ce_fill(w, cx);
    }
}

/// いま選んでいる色の輪。
fn ringed_id(b: Stateful<Div>, _: &'static str, _: usize) -> Stateful<Div> {
    b.border_2()
        .border_color(hex(pal::H_INPUT))
        .shadow(vec![gpui::BoxShadow { spread_radius: px(2.), ..drop_shadow(0., 0., 0., alpha(pal::H_INPUT, 0.30)) }])
}

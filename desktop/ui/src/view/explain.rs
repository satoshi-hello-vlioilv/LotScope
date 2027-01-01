//! 計算の考え方（段 G6-3）: 表の下の 3D。左に起点（仮の発生設備）か工程のメニュー、中に 3D、右に説明（既定は畳む）。
//! 見せる値は `model::explain`、場面は `model::explainscene`、描くのは `model::raster`。
//!
//! 3D は引くと回り、右ボタン（か Shift を押しながら）で引くとずれ、ホイールで近づく。動かしている間は粗く描き、止まったら描き直す。

use super::calc::{Calc, Cx, Pop};
use crate::api::api;
use crate::memo;
use crate::model::calc::Cond;
use crate::model::calccol::View;
use crate::model::explain::{empty, Doc, Item, Part, Story, Tone};
use crate::model::explainscene::{build, mix, tint, NOW, PAST};
use crate::model::raster::{self, SKY};
use crate::model::solid::{untangle, Eye, Kind, Scene, Side, Tag};
use crate::probe::{self, Row};
use crate::theme::{fs, pal, u, zoom};
use crate::widgets::{alpha, drop_list, drop_shadow, hex, line, long_list, rows_high, select_box, select_list, select_opt, text_w};
use gpui::prelude::*;
use gpui::{
    div, px, AnyElement, App, Bounds, Div, FontWeight, MouseButton, MouseDownEvent, Pixels, RenderImage, ScrollEvent, ScrollHandle,
};
use gpui::{SharedString, Stateful, Task, Window};
use gpui_component::scroll::Scrollbar;
use gpui_component::tooltip::Tooltip;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// 覚えの名前（今の画面と同じ）: 開いているか・説明を開いているか。
const LS_OPEN: &str = "tpa.explainOpen.v1";
const LS_TEXT: &str = "tpa.explainText.v1";
/// 仮の発生設備の赤・発見設備の赤。
const ORIGIN: u32 = 0x8a2a1c;
const FOUND: u32 = 0xc0392b;
const MENU: f32 = 200.;
const TEXT: f32 = 396.;
/// 開いているときの、いちばん低い高さ。
pub(super) const LOW: f32 = 300.;
/// 見る人が動く間・順に追うときの 1 工程の間・止まったとみなす間。
const MOVE: f32 = 0.55;
const TOUR: Duration = Duration::from_millis(1700);
const REST: Duration = Duration::from_millis(140);
const TICK: Duration = Duration::from_millis(16);

/// 絵を決める物（場面の番号・見方・見ている工程・大きさ・細かさ）。
type Cause = (usize, Eye, i64, (u32, u32), u32);

/// 描いた絵と、それを決めた物。
#[derive(Default)]
struct Shot {
    key: Option<Cause>,
    image: Option<Arc<RenderImage>>,
}

/// 枠の大きさと絵（描いて初めて分かる物）。
#[derive(Default)]
struct Seen {
    size: (f32, f32),
    /// 凡例まで含めた高さ
    tall: f32,
    /// 最後に見る位置を合わせた時の、枠の縦横比
    fit: f32,
    shot: Shot,
}

/// 3D の枠の中で引いている（ずらすか・前の指の位置）。
#[derive(Clone, Copy)]
struct Pull {
    slide: bool,
    at: (f32, f32),
}

pub(super) struct Explain {
    pub(super) open: bool,
    text: bool,
    /// 利用者が選んだ仮の発生設備（自動で選んだ物は覚えない）
    picked: Option<i64>,
    story: Option<Rc<Story>>,
    scene: Rc<Scene>,
    /// 場面の番号（組み直すと増える）
    made: usize,
    eye: Option<Eye>,
    /// 動いている途中（前の見方・行き先・始めた時）
    going: Option<(Eye, Eye, Instant)>,
    /// 粗く描いている間（止まったら描き直す）
    rough: bool,
    pull: Option<Pull>,
    /// 利用者が回した・近づいた（枠の大きさが変わっても、見る位置を戻さない）
    by_hand: bool,
    /// 動きの 1 こまずつ・止まったら描き直す待ち（問い合わせの数に入れ、確かめが止まるのを待てるようにする）
    run: Option<Task<()>>,
    rest: Option<Task<()>>,
    tour: Option<Task<()>>,
    seen: Rc<RefCell<Seen>>,
    menu_roll: ScrollHandle,
    text_roll: ScrollHandle,
}

impl Explain {
    pub(super) fn new() -> Self {
        Explain {
            open: true,
            text: false,
            picked: None,
            story: None,
            scene: Rc::default(),
            made: 0,
            eye: None,
            going: None,
            rough: false,
            pull: None,
            by_hand: false,
            run: None,
            rest: None,
            tour: None,
            seen: Rc::default(),
            menu_roll: ScrollHandle::new(),
            text_roll: ScrollHandle::new(),
        }
    }

    /// 覚え（字のまま覚えている。開く方は 0 のときだけ閉じる）。
    pub(super) fn recall(&mut self, ui_state: &Value) {
        let word = |k: &str| ui_state["keys"][k].as_str().map(str::to_string);
        self.open = word(LS_OPEN).as_deref() != Some("0");
        self.text = word(LS_TEXT).as_deref() == Some("1");
    }
}

/// 候補ロールの札の、折り返す幅。
const WIDE: f32 = 506.;

/// 出す札（字の行・種類・左上・大きさ）。
struct Card {
    lines: Vec<SharedString>,
    kind: Kind,
    now: bool,
    at: (f32, f32),
    size: (f32, f32),
}

impl Calc {
    // ---- 値 ----

    /// 計算し直した・見方を変えたので、見せる物を組み直す。
    pub(super) fn retell(&mut self, cx: &mut Cx) {
        if !self.explain.open {
            return;
        }
        let old = self.explain.story.take();
        let seen = old.as_ref().filter(|s| s.view == self.s.view);
        let tolerance = self.s.cond(Cond::Tol).trim().parse().unwrap_or(0.);
        let r = self.s.result.as_ref();
        let story = r.and_then(|r| Story::of(r, self.s.view, self.explain.picked, seen.map(|s| s.now), tolerance));
        let Some(mut story) = story else {
            self.stop_tour(cx);
            (self.explain.scene, self.explain.eye) = (Rc::default(), None);
            self.explain.made += 1;
            return cx.notify();
        };
        let start = |s: &Story| s.origin.as_ref().map(|o| o.no);
        // 起点も工程の並びも同じなら、見ている工程と向きはそのまま（打つたびに戻さない）
        let same = seen.filter(|s| start(s) == start(&story) && s.stations.iter().map(|p| p.no).eq(story.stations.iter().map(|p| p.no)));
        let keep = same.map(|s| s.now);
        if let Some(no) = keep {
            story.now = no;
        }
        let stand = |s: &Scene| keep.and_then(|no| s.eye(no, 1.));
        let was = stand(&self.explain.scene);
        self.explain.scene = Rc::new(build(&story));
        let now = stand(&self.explain.scene);
        self.explain.made += 1;
        self.explain.story = Some(Rc::new(story));
        // 値を直すと板の長さが変わり、工程の置き場もずれる。手で回していれば向きと遠さのまま付いていき、いなければ合わせ直す
        match (was, now) {
            (Some(was), Some(now)) if self.explain.by_hand => self.explain.eye = self.explain.eye.map(|e| e.follow(was, now)),
            (Some(_), Some(_)) => match (self.goal(), &mut self.explain.going) {
                (Some(to), Some(g)) => g.1 = to,
                (to, _) => self.explain.eye = to,
            },
            _ => {
                self.stop_tour(cx);
                (self.explain.eye, self.explain.going, self.explain.by_hand) = (None, None, false);
            }
        }
        cx.notify();
    }

    /// 起点を替える（計算の起点。見る工程もその設備へ）。
    pub(super) fn pick_origin(&mut self, no: i64, cx: &mut Cx) {
        self.stop_tour(cx);
        self.explain.picked = Some(no);
        self.explain.story = None;
        self.retell(cx);
    }

    /// 見る工程を替える（計算は変わらない）。
    pub(super) fn look_at(&mut self, no: i64, cx: &mut Cx) {
        let Some(s) = self.explain.story.as_mut().and_then(Rc::get_mut) else { return };
        if !s.stations.iter().any(|p| p.no == no) {
            return;
        }
        s.now = no;
        self.pop = None;
        if let (Some(from), Some(to)) = (self.explain.eye, self.goal()) {
            let start = cx.background_executor().now();
            self.explain.going = Some((from, to, start));
            (self.explain.rough, self.explain.by_hand) = (true, false);
            let hold = api(cx).hold();
            let run = cx.spawn(async move |this, cx| {
                let _hold = hold;
                loop {
                    cx.background_executor().timer(TICK).await;
                    let now = cx.background_executor().now();
                    let on = this.update(cx, |me, cx| me.step(now, cx)).unwrap_or(false);
                    if !on {
                        break;
                    }
                }
            });
            self.explain.run = Some(run);
        }
        cx.notify();
    }

    /// 動きの 1 こま。まだ続くか。
    fn step(&mut self, now: Instant, cx: &mut Cx) -> bool {
        let Some((from, to, start)) = self.explain.going else { return false };
        let k = (now.duration_since(start).as_secs_f32() / MOVE).min(1.);
        self.explain.eye = Some(from.mix(to, 1. - (1. - k).powi(3)));
        if k >= 1. {
            (self.explain.going, self.explain.rough) = (None, false);
        }
        cx.notify();
        k < 1.
    }

    /// 見ている工程の前に立つ位置。
    fn goal(&self) -> Option<Eye> {
        let (w, h) = self.explain.seen.borrow().size;
        let s = self.explain.story.as_ref()?;
        if w <= 0. || h <= 0. {
            return None;
        }
        self.explain.seen.borrow_mut().fit = w / h;
        self.explain.scene.eye(s.now, w / h)
    }

    /// 仮の発生設備から発見設備まで、見る工程だけを順に動かす。
    fn toggle_tour(&mut self, cx: &mut Cx) {
        if self.explain.tour.is_some() {
            return self.stop_tour(cx);
        }
        let Some(path) = self.explain.story.as_ref().map(|s| s.path()) else { return };
        let Some(first) = path.first() else { return };
        self.look_at(*first, cx);
        self.explain.tour = Some(cx.spawn(async move |this, cx| {
            for no in &path[1..] {
                cx.background_executor().timer(TOUR).await;
                if this.update(cx, |me, cx| me.look_at(*no, cx)).is_err() {
                    return;
                }
            }
            cx.background_executor().timer(TOUR).await;
            let _ = this.update(cx, |me, cx| {
                if let Some(t) = me.explain.tour.take() {
                    t.detach();
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn stop_tour(&mut self, cx: &mut Cx) {
        if self.explain.tour.take().is_some() {
            cx.notify();
        }
    }

    /// 手で見方を変える（動きの途中なら、その所から）。
    fn turn(&mut self, f: impl FnOnce(&mut Eye), cx: &mut Cx) {
        let Some(e) = self.explain.eye.as_mut() else { return };
        f(e);
        (self.explain.going, self.explain.run, self.explain.rough, self.explain.by_hand) = (None, None, true, true);
        let hold = api(cx).hold();
        let rest = cx.spawn(async move |this, cx| {
            let _hold = hold;
            cx.background_executor().timer(REST).await;
            let _ = this.update(cx, |me, cx| {
                me.explain.rough = false;
                cx.notify();
            });
        });
        self.explain.rest = Some(rest);
        cx.notify();
    }

    fn open_explain(&mut self, on: bool, cx: &mut Cx) {
        self.explain.open = on;
        memo::set_text(cx, &mut self.ui_state, LS_OPEN, if on { "1" } else { "0" });
        self.stop_tour(cx);
        self.retell(cx);
        cx.notify();
    }

    fn open_text(&mut self, on: bool, cx: &mut Cx) {
        self.explain.text = on;
        memo::set_text(cx, &mut self.ui_state, LS_TEXT, if on { "1" } else { "0" });
        cx.notify();
    }

    /// 表の行を押した: 転写は起点を、ピッチは見る工程を替える。
    pub(super) fn row_picked(&mut self, no: i64, cx: &mut Cx) {
        match self.s.view {
            _ if !self.explain.open || self.explain.story.is_none() => {}
            View::Pitch => self.look_at(no, cx),
            View::Transfer => self.pick_origin(no, cx),
        }
    }

    /// 見せる値（評価関数が、今の画面の字と突き合わせる）。
    pub(super) fn explain_shown(&self, window: &Window) -> Value {
        let x = &self.explain;
        if !x.open {
            return json!({"open": false});
        }
        let plain = |t: &str| t.replace('\u{1}', "");
        let (doc, says) = match &x.story {
            Some(s) => (s.doc(), vec![]),
            None => {
                let (says, doc) = empty(self.s.result.as_ref());
                (doc, says)
            }
        };
        let mut words = vec![plain(&doc.title), plain(&doc.sub)];
        for p in doc.steps.iter().flatten() {
            match p {
                Part::Text(t) | Part::Small(t) => words.push(plain(t)),
                Part::List(l) => words.extend(l.iter().cloned()),
                Part::Table(h, rows) => {
                    words.extend(h.iter().map(|h| h.to_string()));
                    words.extend(rows.iter().flat_map(|r| r.1.clone()));
                }
            }
        }
        words.extend(doc.verdict.iter().map(|v| v.0.clone()));
        let menu = x.story.as_ref().map(|s| {
            let m = s.menu();
            let items: Vec<_> =
                m.items.iter().map(|i| format!("{}|{}|{}|{}{}", i.rank, i.name, i.sub, i.value, if i.on { "*" } else { "" })).collect();
            json!([m.head, m.sub, items, m.note])
        });
        let (cards, hidden) = self.cards(window);
        let z = |v: f32| v.round();
        let mut tags: Vec<_> = self.tags(window).iter().map(|t| (t.1.lines.concat(), z(t.2 .0), z(t.2 .1))).collect();
        tags.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()).then(a.1.total_cmp(&b.1)));
        json!({
            "open": true, "sub": self.explain_sub(), "says": says.concat().split_whitespace().collect::<String>(), "text": x.text.then(|| words.concat().split_whitespace().collect::<String>()),
            "views": x.story.as_ref().map(|s| s.views().into_iter().map(|v| v.1).collect::<Vec<_>>()),
            "now": x.story.as_ref().map(|s| s.now), "menu": menu, "tags": tags, "cards": cards.iter().map(|c| c.lines.concat()).collect::<Vec<_>>(), "hidden": hidden, "stage": x.story.as_ref().map(|_| [z(x.seen.borrow().size.0), z(x.seen.borrow().size.1)]),
        })
    }

    // ---- 描く ----

    fn explain_sub(&self) -> &'static str {
        match self.s.view {
            View::Pitch => "ロールの跡のピッチを板でたどり、径の合うロールを絞る（3D）",
            View::Transfer => "汚れをコイルと展開した板でたどる（3D）",
        }
    }

    pub(super) fn explain_el(&mut self, window: &Window, cx: &mut Cx) -> AnyElement {
        if self.explain.eye.is_none() {
            self.explain.eye = self.goal();
        }
        let d = div().flex().flex_col().border_t_1().border_color(hex(pal::LINE));
        let d = d.child(self.explain_head(window, cx));
        if !self.explain.open {
            return d.flex_none().into_any_element();
        }
        let story = self.explain.story.clone();
        let (says, doc) = match &story {
            Some(s) => (vec![], self.explain.text.then(|| s.doc())),
            None => {
                let (says, doc) = empty(self.s.result.as_ref());
                (says, self.explain.text.then_some(doc))
            }
        };
        let body = div().flex().flex_1().min_h_0().border_t_1().border_color(hex(pal::LINE_SOFT));
        let menu = self.explain_menu(story.as_deref(), cx);
        let body = body.child(menu).child(self.stage(&says, story.is_some(), window, cx));
        let body = body.children(doc.map(|t| self.explain_doc(&t, window)));
        d.flex_1().flex_basis(px(0.)).min_h(u(LOW)).child(body).into_any_element()
    }

    /// 上の段: 開く／畳む・視点・説明を開く。
    fn explain_head(&self, window: &Window, cx: &mut Cx) -> Div {
        let open = self.explain.open;
        let t =
            div().id("explainToggle").flex().flex_none().items_baseline().gap(u(6.)).px(u(6.)).py(u(4.)).rounded(u(7.)).cursor_pointer();
        let t = t.text_color(hex(pal::H_XFER)).text_size(u(fs::MD)).font_weight(FontWeight::BOLD).hover(|s| s.bg(hex(0xeef6f5)));
        let sub = div().text_size(u(fs::XS)).font_weight(FontWeight::SEMIBOLD).text_color(hex(pal::MUTED)).child(self.explain_sub());
        let t = t.child(if open { "▾" } else { "▸" }).child("計算の考え方").child(sub);
        let t = t.on_click(cx.listener(move |me, _, _, cx| me.open_explain(!open, cx)));
        let mut d =
            Row::new(div().flex().flex_none().items_center().gap(u(12.)).px(u(12.)).h(u(50.))).child(t, Some("explainToggle".into()));
        if !open {
            return d.done();
        }
        if let Some(s) = &self.explain.story {
            d = d.child(self.views_el(s, window, cx), None);
        }
        d = d.child(div().flex_1(), None);
        let on = self.explain.text;
        let b = small_btn(if on { "説明を閉じる ◂" } else { "説明を開く ▸" }, on).id("explainTextToggle");
        d.child(b.on_click(cx.listener(move |me, _, _, cx| me.open_text(!on, cx))), Some("explainTextToggle".into())).done()
    }

    /// 視点（見る工程）: ◀・選び・▶・下流へ追う。
    fn views_el(&self, s: &Story, window: &Window, cx: &mut Cx) -> Div {
        let lead = div().flex().flex_col().mr(u(4.)).text_size(u(fs::XS)).line_height(u(13.)).text_color(hex(pal::H_META));
        let lead = lead.font_weight(FontWeight::EXTRA_BOLD).child("視点");
        let lead = lead.child(div().text_size(u(11.)).font_weight(FontWeight::SEMIBOLD).child("見る工程"));
        let d = div().flex().flex_none().items_center().gap(u(4.)).px(u(6.)).py(u(3.)).rounded(u(10.));
        let mut d = Row::new(d.bg(hex(0xf2f5f7)).border_1().border_color(hex(pal::LINE))).child(lead, None);
        let step = |t: &'static str, by: i64, tip: &'static str| {
            let b = small_btn(t, false).id(("x-move", (by + 1) as usize)).tooltip(move |w, cx| Tooltip::new(tip).build(w, cx));
            b.on_click(cx.listener(move |me, _, _, cx| {
                me.stop_tour(cx);
                if let Some(no) = me.explain.story.as_ref().map(|s| s.beside(by)) {
                    me.look_at(no, cx);
                }
            }))
        };
        let (left, right) = (step("◀", -1, "1 つ上流の工程を見る"), step("▶", 1, "1 つ下流の工程を見る"));
        d = d.child(left, Some(probe::id("x-move", Some("-1")))).child(self.view_field(s, window, cx), None);
        d = d.child(right, Some(probe::id("x-move", Some("1"))));
        if s.view == View::Transfer {
            let on = self.explain.tour.is_some();
            let b = small_btn(if on { "❚❚ 止める" } else { "▶ 下流へ追う" }, false).id("x-play");
            let b = b.tooltip(|w, cx| Tooltip::new("仮の発生設備から発見設備まで、カメラで順に追います").build(w, cx));
            d = d.child(b.on_click(cx.listener(|me, _, _, cx| me.toggle_tour(cx))), Some("x-play".into()));
        }
        d.done()
    }

    fn view_field(&self, s: &Story, window: &Window, cx: &mut Cx) -> Div {
        let all = s.views();
        let now = all.iter().find(|v| v.0 == s.now).map_or(String::new(), |v| v.1.clone());
        let open = self.pop == Some(Pop::Views);
        let b = select_box(now, open).h(u(26.)).w(u(176.)).text_size(u(fs::SM)).id("x-view").cursor_pointer();
        let b = b.when(!open, |b| b.tooltip(|w, cx| Tooltip::new("カメラで見る工程（計算は変わりません）").build(w, cx)));
        let b = b.on_click(cx.listener(|me, _, _, cx| me.toggle(Pop::Views, cx)));
        let field = Row::new(div().relative().flex_none()).child(b, Some("x-view".into())).done();
        if !open {
            return field;
        }
        let (need, high) = (26. * all.len() as f32, rows_high(window, crate::theme::HEADER_H, 40.).min(26. * 12.));
        let mut l = Row::new(div().flex().flex_col());
        for (i, (no, t)) in all.into_iter().enumerate() {
            let o = select_opt(t, no == s.now).id(("x-view-opt", i)).cursor_pointer().on_click(cx.listener(move |me, _, _, cx| {
                me.stop_tour(cx);
                me.look_at(no, cx);
            }));
            l = l.child(o, Some(SharedString::from(format!("opt:x-view|{no}"))));
        }
        let l = div().id("x-view-opts").child(l.done());
        let l = if need > high { long_list(l, &self.pop_roll, high) } else { div().child(l) };
        let list = select_list().occlude().w(u(210.)).child(l).on_mouse_down_out(self.away("x-view", cx));
        field.child(div().absolute().left_0().bottom_0().size_0().child(drop_list(26., list, 3)))
    }

    /// 左のメニュー。
    fn explain_menu(&self, story: Option<&Story>, cx: &mut Cx) -> AnyElement {
        let d = div()
            .relative()
            .flex_none()
            .w(u(MENU))
            .h_full()
            .rounded_bl(u(crate::theme::RADIUS))
            .bg(hex(pal::SURFACE_1))
            .border_r_1()
            .border_color(hex(pal::LINE_SOFT));
        let Some(s) = story else { return d.into_any_element() };
        let m = s.menu();
        let pitch = s.view == View::Pitch;
        let fill = if pitch { pal::H_PITCH } else { ORIGIN };
        let head = div().px(u(4.)).pt(u(2.)).pb(u(4.)).text_size(u(fs::XS)).line_height(u(16.)).font_weight(FontWeight::EXTRA_BOLD);
        let head = head.text_color(hex(if pitch { pal::H_META } else { ORIGIN })).child(m.head);
        let head = head.child(div().font_weight(FontWeight::SEMIBOLD).text_color(hex(pal::MUTED)).child(m.sub));
        let mut list = Row::new(div().flex().flex_col().gap(u(4.))).child(head, None);
        for i in &m.items {
            let no = i.no;
            let e = item_el(i, fill).on_click(cx.listener(move |me, _, _, cx| {
                me.stop_tour(cx);
                if pitch {
                    me.look_at(no, cx)
                } else {
                    me.pick_origin(no, cx)
                }
            }));
            list = list.child(e, Some(probe::id("x-item", Some(&no.to_string()))));
        }
        let note = div().px(u(4.)).pt(u(4.)).text_size(u(11.)).line_height(u(17.)).text_color(hex(pal::MUTED)).child(m.note);
        let list = div()
            .id("x-menu")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.explain.menu_roll)
            .child(div().p(u(8.)).pr(u(12.)).child(list.child(note, None).done()));
        let bar = super::calctable::skin(Scrollbar::vertical(&self.explain.menu_roll).id("x-menu-roll"), pal::SURFACE_1);
        d.child(list).child(div().absolute().inset_0().child(bar)).into_any_element()
    }

    /// 3D の枠と、下の帯（凡例）。
    fn stage(&self, says: &[&'static str], on: bool, window: &Window, cx: &mut Cx) -> Div {
        let d = div().flex().flex_col().flex_1().min_w_0().h_full().min_h_0();
        let sky = gpui::linear_gradient(180., gpui::linear_color_stop(hex(SKY.0), 0.), gpui::linear_color_stop(hex(SKY.1), 1.));
        let box_ = div().id("x-stage").relative().flex_1().min_h_0().w_full().overflow_hidden().bg(sky);
        if !on {
            let words = div().absolute().inset_0().flex().flex_col().items_center().justify_center().gap(u(2.)).px(u(20.));
            let words = words.text_size(u(fs::MD)).text_color(hex(pal::MUTED)).children(says.iter().map(|t| div().text_center().child(*t)));
            return d.child(box_.child(words));
        }
        let (cards, hidden) = self.cards(window);
        let e = box_.cursor_grab().child(self.picture(cx)).children(cards.iter().map(card_el));
        let down = |slide: bool| {
            cx.listener(move |me: &mut Calc, e: &MouseDownEvent, _, cx| {
                me.stop_tour(cx);
                me.explain.pull = Some(Pull {
                    slide: slide || e.modifiers.shift || e.modifiers.control,
                    at: (e.position.x.as_f32(), e.position.y.as_f32()),
                });
                cx.notify();
            })
        };
        let e = e.on_mouse_down(MouseButton::Left, down(false)).on_mouse_down(MouseButton::Right, down(true));
        let e = e.on_scroll(cx.listener(|me, e: &ScrollEvent, _, cx| {
            // 1 目盛り（3 行）で 5% 近づく・離れる
            let lines = e.delta.pixel_delta(px(40.)).y.as_f32() / 120.;
            if lines != 0. {
                me.stop_tour(cx);
                me.turn(|eye| eye.zoom(0.95f32.powf(lines)), cx);
            }
            cx.stop_propagation();
        }));
        let e = Row::new(div().flex().flex_col().flex_1().min_h_0()).child(e, Some("x-stage".into())).done();
        d.relative().child(self.measure(cx)).child(e).child(self.legend(hidden))
    }

    /// 絵と凡例を合わせた高さを測る（凡例の形を絵の高さで決めると、凡例が縮む → 絵が伸びる → 凡例が戻る、と描き直しが止まらない）。
    fn measure(&self, cx: &mut Cx) -> impl IntoElement {
        let (seen, id) = (self.explain.seen.clone(), cx.entity_id());
        let look = move |b: Bounds<Pixels>, _: &mut Window, cx: &mut App| {
            let h = b.size.height.as_f32() / zoom();
            if std::mem::replace(&mut seen.borrow_mut().tall, h) != h {
                cx.notify(id);
            }
        };
        gpui::canvas(look, |_, _, _, _| ()).absolute().inset_0()
    }

    /// 3D の絵（枠の大きさが分かってから描く。同じ見方なら描き直さない）。
    fn picture(&self, cx: &mut Cx) -> impl IntoElement {
        let x = &self.explain;
        let (seen, scene, eye, me) = (x.seen.clone(), x.scene.clone(), x.eye, cx.entity());
        let now = x.story.as_ref().map_or(0, |s| s.now);
        let (made, fine) = (x.made, if x.rough { 1 } else { 2 });
        let paint = move |b: Bounds<Pixels>, _: (), window: &mut Window, cx: &mut App| {
            let size = (b.size.width.as_f32() / zoom(), b.size.height.as_f32() / zoom());
            let mut s = seen.borrow_mut();
            if s.size != size {
                // 凡例の帯が 1 行伸び縮みするくらいでは、見る位置を動かさない（絵が跳ねる）。最後に合わせた時と比べる（窓を少しずつ引いても直る）
                let refit = !(0.95..=1.05).contains(&(size.0 / size.1.max(1.) / s.fit.max(0.01)));
                s.size = size;
                // 大きさが分かって初めて、見る位置と札の置き場が決まる
                let me = me.clone();
                cx.defer(move |cx| {
                    me.update(cx, |me, cx| {
                        if !me.explain.by_hand && (refit || me.explain.eye.is_none()) {
                            let goal = me.goal();
                            match (&mut me.explain.going, goal) {
                                (Some(g), Some(to)) => g.1 = to,
                                _ => me.explain.eye = goal,
                            }
                        }
                        cx.notify();
                    })
                });
            }
            let Some(eye) = eye else { return };
            // 画面の点にそろえる（ぼけない）
            let k = window.scale_factor();
            let (x0, y0) = ((b.origin.x.as_f32() * k).round(), (b.origin.y.as_f32() * k).round());
            let (w, h) = ((b.size.width.as_f32() * k).round() as u32, (b.size.height.as_f32() * k).round() as u32);
            let key = (made, eye, now, (w, h), fine);
            if s.shot.key != Some(key) {
                let p = raster::draw(&scene, &|w, h| eye.lens(w, h), (w, h), fine, k * zoom(), now);
                let Some(buf) = image::RgbaImage::from_raw(p.w, p.h, p.data).filter(|_| w > 0 && h > 0) else { return };
                let new = Arc::new(RenderImage::new(vec![image::Frame::new(buf)]));
                if let Some(old) = s.shot.image.replace(new) {
                    let _ = window.drop_image(old);
                }
                s.shot.key = Some(key);
            }
            if let Some(i) = &s.shot.image {
                let at = gpui::point(px(x0 / k), px(y0 / k));
                let area = Bounds::new(at, gpui::size(px(w as f32 / k), px(h as f32 / k)));
                let _ = window.paint_image(area, area, Default::default(), i.clone(), 0, false);
            }
        };
        gpui::canvas(|_, _, _| (), paint).absolute().inset_0()
    }

    /// 札の全部（大事さ・札・置いた点。見ている工程だけの札は、その工程を見ている間だけ）。
    fn tags(&self, window: &Window) -> Vec<(u8, Card, (f32, f32))> {
        let x = &self.explain;
        let (w, h) = x.seen.borrow().size;
        let (Some(eye), Some(s)) = (x.eye, &x.story) else { return vec![] };
        let lens = eye.lens(w, h);
        let one = |t: &Tag| {
            let (cx, cy) = lens.spot(t.at)?;
            let now = t.no == Some(s.now);
            let look = look(t.kind, now);
            let wide = |t: &str| text_w(window, t, look.size, true);
            let lines = if t.kind == Kind::Rolls { wrap(&t.text, WIDE, wide) } else { vec![t.text.clone()] };
            let (w, h) = (lines.iter().map(|l| wide(l)).fold(0., f32::max), (look.size * 1.3).round() * lines.len() as f32);
            let size = (w + 14. + look.line * 2., h + 4. + look.line * 2.);
            let lines = lines.into_iter().map(SharedString::from).collect();
            let left = match t.side {
                Side::Mid => cx - size.0 / 2.,
                Side::Left => cx - size.0,
                Side::Right => cx,
            };
            let card = Card { lines, kind: t.kind, now, at: (left, cy - size.1 / 2.), size };
            Some((t.rank(s.now), card, (cx, cy)))
        };
        x.scene.tags.iter().filter(|t| !t.only || t.no == Some(s.now)).filter_map(one).collect()
    }

    /// 出す札と、重なって出さなかった数。
    fn cards(&self, window: &Window) -> (Vec<Card>, usize) {
        let all = self.tags(window);
        let boxes: Vec<_> = all.iter().map(|(rank, c, _)| (*rank, (c.at.0, c.at.1, c.size.0, c.size.1))).collect();
        let (on, hidden) = untangle(&boxes, self.explain.seen.borrow().size);
        let mut all: Vec<_> = all.into_iter().map(|t| Some(t.1)).collect();
        (on.into_iter().filter_map(|i| all[i].take()).collect(), hidden)
    }

    /// 凡例の帯（狭い・低い 3D では言い添えを畳む。説明と並べて幅が無いときは「凡例」の 1 語だけにして、絵の高さを守る）と、隠した札の数。
    fn legend(&self, hidden: usize) -> Div {
        let seen = self.explain.seen.borrow();
        let (short, tiny) = (seen.size.0 < 1000. || seen.tall < 380., seen.size.0 < 600.);
        let pitch = self.s.view == View::Pitch;
        let item = |(mark, w): (Sign, Vec<(&'static str, bool)>)| {
            let t: String = w.iter().filter(|t| !short || !t.1).map(|t| t.0).collect();
            div().flex().flex_none().items_center().gap(u(5.)).child(mark_el(mark)).child(line(t))
        };
        let mut items = div().flex().flex_1().min_w_0().flex_wrap().items_center().gap_x(u(if short { 12. } else { 14. })).gap_y(u(3.));
        if tiny {
            // 狭い所では、入る分だけを 1 段に見せる（全部は指を置くと出る）
            let name = div().flex_none().font_weight(FontWeight::BOLD).child("凡例 ▴");
            items = items.h(u(17.)).overflow_hidden().child(name).children(legend(pitch).into_iter().map(item));
        } else {
            items = items.children(legend(pitch).into_iter().map(item));
        }
        if !short {
            items = items.child(div().text_color(hex(pal::MUTED)).child(note(pitch)));
        }
        // 指を置くと、見本と言い添えまで全部
        let tip = move |_: &mut Window, _: &mut App| {
            let all = legend(pitch).into_iter().map(|(mark, w)| {
                let t: String = w.iter().map(|t| t.0).collect();
                let mark = div().flex().flex_none().items_center().w(u(16.)).h(u(18.)).child(mark_el(mark));
                div().flex().gap(u(6.)).child(mark).child(div().flex_1().min_w_0().child(t))
            });
            div().flex().flex_col().gap(u(4.)).max_w(u(460.)).children(all).child(div().text_color(hex(pal::MUTED)).child(note(pitch)))
        };
        let d = div().id("x-legend").flex().flex_none().items_start().gap(u(14.)).px(u(12.)).py(u(5.)).bg(hex(pal::SURFACE));
        let d = d.border_t_1().border_color(hex(pal::LINE_SOFT)).text_size(u(fs::XS)).line_height(u(17.)).text_color(hex(pal::MUTED));
        let d = d.child(items).tooltip(move |w, cx| Tooltip::element(tip).build(w, cx));
        // 0 のときも場所を空けておく（出たり消えたりで凡例の段の数が変わると、絵の高さが変わって隠す数も変わる）
        let gone =
            div().id("x-hidden").flex_none().w(u(if tiny { 96. } else { 132. })).text_center().rounded(u(9.)).bg(hex(pal::SURFACE_4));
        let gone = gone.child(format!("{}札 {hidden} 個を隠し中", if tiny { "" } else { "重なる" })).when(hidden == 0, |d| d.invisible());
        let gone = gone.tooltip(|w, cx| {
            Tooltip::new("札どうしが重なるので、大事な札（見ている工程の名・赤い札・内径／外径・頭から何 m）を残して隠しています。ホイールで近づけると出ます").build(w, cx)
        });
        Row::new(div().flex_none()).child(d.child(gone), Some("x-legend".into())).done()
    }

    /// 右の説明。
    fn explain_doc(&self, t: &Doc, window: &Window) -> Div {
        let small = |t: &str| div().text_size(u(fs::XS)).text_color(hex(pal::MUTED)).child(t.to_string());
        let title = div().text_size(u(fs::LG)).line_height(u(22.)).font_weight(FontWeight::BOLD).child(t.title.clone());
        let mut d = div().flex().flex_col().gap(u(4.)).child(title);
        d = d.when(!t.sub.is_empty(), |d| d.child(small(&t.sub)));
        for (i, s) in t.steps.iter().enumerate() {
            let no = div().flex_none().w(u(18.)).text_color(hex(pal::MUTED)).font_weight(FontWeight::BOLD).child(format!("{}.", i + 1));
            let mut body = div().flex().flex_col().flex_1().min_w_0().gap(u(3.));
            for p in s {
                body = match p {
                    Part::Text(t) => body.child(rich(t)),
                    Part::Small(t) => body.child(small(t)),
                    Part::List(l) => {
                        body.children(l.iter().map(|t| div().flex().gap(u(6.)).child("・").child(div().flex_1().child(t.clone()))))
                    }
                    Part::Table(h, rows) => body.child(table_el(h, rows, window)),
                };
            }
            d = d.child(div().flex().child(no).child(body));
        }
        if let Some((t, ok)) = &t.verdict {
            let (bg, ink) = if *ok { (0xe0f3e8, pal::OK) } else { (super::calc::RO_BG, pal::INK) };
            let v = div().mt(u(4.)).px(u(10.)).py(u(6.)).rounded(u(8.)).bg(hex(bg)).text_color(hex(ink)).font_weight(FontWeight::BOLD);
            d = d.child(v.child(t.clone()));
        }
        let list = div().id("x-text").size_full().overflow_y_scroll().track_scroll(&self.explain.text_roll);
        let list = list.child(div().pl(u(14.)).pr(u(16.)).pt(u(10.)).pb(u(12.)).child(d));
        let bar = super::calctable::skin(Scrollbar::vertical(&self.explain.text_roll).id("x-text-roll"), pal::SURFACE);
        let out = div().relative().flex_none().w(u(TEXT)).h_full().border_l_1().border_color(hex(pal::LINE_SOFT));
        out.text_size(u(fs::SM)).line_height(u(19.5)).child(list).child(div().absolute().inset_0().child(bar))
    }

    /// 引いている間だけ置く、指の動きを受ける物（3D の枠の外へ出ても続く）。
    pub(super) fn pull_ear(&self, cx: &mut Cx) -> Option<impl IntoElement> {
        self.explain.pull?;
        let (a, b) = (cx.entity(), cx.entity());
        Some(
            gpui::canvas(
                |_, _, _| (),
                move |_, _, window, _| {
                    window.on_mouse_event(move |e: &gpui::MouseMoveEvent, phase, _, cx| {
                        if phase == gpui::DispatchPhase::Capture {
                            let held = e.pressed_button.is_some();
                            a.update(cx, |me, cx| me.pulled(held, (e.position.x.as_f32(), e.position.y.as_f32()), cx));
                        }
                    });
                    window.on_mouse_event(move |_: &gpui::MouseUpEvent, phase, _, cx| {
                        if phase == gpui::DispatchPhase::Capture {
                            b.update(cx, |me, cx| me.pulled(false, (0., 0.), cx));
                        }
                    });
                },
            )
            .absolute()
            .size_0(),
        )
    }

    fn pulled(&mut self, held: bool, at: (f32, f32), cx: &mut Cx) {
        let Some(p) = self.explain.pull else { return };
        if !held {
            self.explain.pull = None;
            return cx.notify();
        }
        self.explain.pull = Some(Pull { at, ..p });
        let h = self.explain.seen.borrow().size.1.max(1.) * zoom();
        let (dx, dy) = ((at.0 - p.at.0) / h, (at.1 - p.at.1) / h);
        self.turn(|e| if p.slide { e.slide(dx, dy) } else { e.turn(dx, dy) }, cx);
    }
}

/// 段の中の小さなボタン（高さ 26）。
fn small_btn(t: &'static str, on: bool) -> Div {
    let d = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .h(u(26.))
        .min_w(u(26.))
        .px(u(8.))
        .rounded(u(6.))
        .border_1()
        .cursor_pointer();
    let d = d.text_size(u(fs::SM)).font_weight(FontWeight::BOLD).whitespace_nowrap().child(t);
    if on {
        d.bg(hex(pal::H_META)).border_color(hex(pal::H_META)).text_color(hex(pal::ON_FILL))
    } else {
        d.bg(hex(pal::SURFACE)).border_color(hex(pal::LINE)).text_color(hex(pal::H_META)).hover(|s| s.bg(hex(0xe9eef2)))
    }
}

/// メニューの 1 つ（fill は選んだ物の地）。
fn item_el(i: &Item, fill: u32) -> Stateful<Div> {
    let (ink, soft, good) = if i.on { (pal::ON_FILL, 0xf3e4e0, 0xc8f0da) } else { (pal::INK, pal::MUTED, pal::OK) };
    let d = div().id(("x-item", i.no as usize)).relative().flex().items_center().gap(u(6.)).px(u(8.)).py(u(6.)).rounded(u(8.)).border_1();
    let d = d.text_size(u(fs::SM)).line_height(u(17.)).text_color(hex(ink)).cursor_pointer();
    let d = if i.on { d.bg(hex(fill)).border_color(hex(fill)) } else { d.bg(hex(pal::SURFACE)).border_color(hex(pal::LINE)) };
    let d = d.hover(|s| s.border_color(hex(0xb9c6cf)));
    let d = d.when(i.found, |d| d.child(div().absolute().left_0().top(u(4.)).bottom(u(4.)).w(u(3.)).rounded(u(2.)).bg(hex(FOUND))));
    let rank = div().flex_none().text_size(u(fs::XS)).font_weight(FontWeight::BOLD).text_color(hex(soft)).child(i.rank.clone());
    let name = div().flex_1().min_w_0().font_weight(FontWeight::BOLD).child(line(i.name.clone()));
    let value = div().flex_none().font_weight(FontWeight::EXTRA_BOLD).when(i.good, |d| d.text_color(hex(good))).child(i.value.clone());
    let sub = div().text_size(u(11.)).line_height(u(14.)).font_weight(FontWeight::SEMIBOLD).text_color(hex(soft));
    // 名と値の下の段は、値の下まで使う（「入側 140・出側 237 mm」が 1 段に入る）
    let words = div().flex().flex_col().flex_1().min_w_0().child(div().flex().gap(u(6.)).child(name).child(value));
    d.child(rank).child(words.when(!i.sub.is_empty(), |d| d.child(sub.child(i.sub.clone()))))
}

/// 「 ／ 」で並んだ名前を、幅 max に入るところで折り返す（名前の途中では折らない）。
fn wrap(t: &str, max: f32, wide: impl Fn(&str) -> f32) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for name in t.split_inclusive(" ／ ") {
        match out.last_mut() {
            Some(l) if wide(&format!("{l}{name}")) <= max => l.push_str(name),
            _ => out.push(name.into()),
        }
    }
    out
}

/// 札の見え方（地・字・枠〈太さ 0 なら無い〉・字の大きさ・点線か）。
struct Look {
    bg: gpui::Hsla,
    ink: u32,
    edge: u32,
    line: f32,
    size: f32,
    dash: bool,
}

fn look(k: Kind, now: bool) -> Look {
    let of = |bg, ink, size| Look { bg, ink, edge: 0, line: 0., size, dash: false };
    let white = alpha(0xffffff, 0.92);
    let name = |fill: u32, ink: u32, edge: u32, line: f32| {
        if now {
            Look { edge: fill, line, ..of(hex(fill), pal::ON_FILL, 14.) }
        } else {
            Look { edge, line, ..of(white, ink, 13.) }
        }
    };
    match k {
        Kind::Title => name(pal::H_XFER, pal::H_META, pal::LINE, 1.),
        Kind::Origin => name(ORIGIN, ORIGIN, FOUND, 2.),
        Kind::Found => name(FOUND, FOUND, 0xe2aaa4, 1.),
        Kind::Before => Look { dash: !now, ..name(pal::H_XFER, pal::QUIET, pal::LINE, 1.) },
        Kind::Red => of(hex(FOUND), pal::ON_FILL, 12.5),
        Kind::Key | Kind::Muted => of(alpha(0xf7fafc, 0.86), pal::MUTED, 12.),
        Kind::Plain => of(white, pal::INK, 12.),
        Kind::Off => of(hex(0xfff1d6), pal::WARN_INK, 12.),
        Kind::Edge => of(hex(0xe8eef9), 0x34507a, 12.),
        Kind::PastOff => Look { edge: pal::WARN_INK, line: 1., dash: true, ..of(hex(pal::SURFACE), pal::WARN_INK, 12.) },
        Kind::PastEdge => Look { edge: 0x34507a, line: 1., dash: true, ..of(hex(pal::SURFACE), 0x34507a, 12.) },
        Kind::Way => Look { edge: pal::H_XFER, line: 1., ..of(white, pal::H_XFER, 11.5) },
        Kind::Flow => of(hex(0xe6f2f1), 0x24635f, 11.5),
        Kind::Rolls => of(alpha(0xffffff, 0.95), pal::H_PITCH, 12.),
    }
}

fn card_el(c: &Card) -> Div {
    let l = look(c.kind, c.now);
    let d = div().absolute().left(u(c.at.0)).top(u(c.at.1)).w(u(c.size.0)).h(u(c.size.1)).flex().flex_col().items_center().justify_center();
    let d = d.rounded(u(6.)).bg(l.bg).text_color(hex(l.ink)).text_size(u(l.size)).line_height(u((l.size * 1.3).round()));
    let d = d.font_weight(FontWeight::BOLD).whitespace_nowrap();
    let d = d.when(l.line > 0., |d| d.border(u(l.line)).border_color(hex(l.edge))).when(l.dash, |d| d.border_dashed());
    let d = d.when(!matches!(c.kind, Kind::Key | Kind::Muted), |d| d.shadow(vec![drop_shadow(0., 1., 3., alpha(0x142837, 0.18))]));
    d.children(c.lines.iter().map(|t| div().child(t.clone())))
}

/// 凡例の見本。
#[derive(Clone, Copy)]
enum Sign {
    /// 縦の赤い線（n 本）
    Scars(usize),
    /// 字の見本（字・色）
    Glyph(&'static str, u32),
    Dot,
    /// オフ（面と縁の色・前工程までか）
    Off((u32, u32), bool),
    Glass,
    Divider,
}

type Words = Vec<(Sign, Vec<(&'static str, bool)>)>;

/// 凡例の項目（見本・言葉。true は、狭いときに畳む言い添え）。
fn legend(pitch: bool) -> Words {
    if pitch {
        return vec![
            (Sign::Scars(3), vec![("ロールの跡", false), ("（ピッチごと）", true)]),
            (
                Sign::Divider,
                vec![
                    ("板の左半分＝入側", false),
                    ("（前の工程の出側ピッチ）", true),
                    ("・右半分＝出側", false),
                    ("（その工程のピッチ）", true),
                ],
            ),
            (Sign::Glyph("→", tint::FLOW), vec![("次の工程へ", false), ("（板厚の比でピッチが伸びる）", true)]),
        ];
    }
    let lead = ("その工程の", true);
    vec![
        (Sign::Scars(2), vec![("汚れ", false), ("（2 か所）", true)]),
        (Sign::Glyph("↻", pal::DANGER), vec![("仮の発生設備で ", true), ("1 周して写る", false)]),
        (Sign::Dot, vec![("以降の設備: ", true), ("汚れのある肉厚", false), ("の位置", true)]),
        (Sign::Off(tint::LONG, false), vec![lead, ("丈のオフ", false), ("（頭・尾）", true)]),
        (Sign::Off(tint::EDGE, false), vec![lead, ("両エッジのオフ", false)]),
        (Sign::Off(tint::LONG, true), vec![("前工程までのオフ", false), ("（その外側・淡く）", true)]),
        (Sign::Glyph("→", tint::FLOW), vec![("次の工程へ", false), ("（巻き替えで頭⇄尾）", true)]),
        (Sign::Glyph("┄", tint::DEFECT), vec![("間隔の広がり", false)]),
        (
            Sign::Glass,
            vec![("テール", false), ("（最後端＝尾）: 巻取り後の姿。上巻き＝上・下巻き＝下から上流の側へ回り込み、先は中心の高さ", true)],
        ),
    ]
}

/// 縮尺の注。
fn note(pitch: bool) -> &'static str {
    if pitch {
        "板の長さ・厚さ・幅は全工程で同じ縮尺（長さ・厚さ・幅は平方根ほどに縮めて比べやすく）・跡の間隔は発見設備を基準にした実寸の比"
    } else {
        "板の長さ・厚さ・幅と径は全工程で同じ縮尺（長さ・厚さ・幅は平方根ほどに縮めて比べやすく）・工程の中の位置は実寸の比・2 本線の間隔は拡大（工程間の比は実寸）・巻き数は圧縮"
    }
}

fn mark_el(s: Sign) -> Div {
    let box_ = |w: f32, h: f32| div().flex_none().w(u(w)).h(u(h)).rounded(u(2.));
    match s {
        Sign::Scars(n) => div().flex().flex_none().gap(u(2.)).children((0..n).map(|_| div().w(u(3.)).h(u(12.)).bg(hex(tint::DEFECT)))),
        Sign::Glyph(t, c) => div().flex_none().text_color(hex(c)).font_weight(FontWeight::EXTRA_BOLD).child(t),
        Sign::Dot => box_(9., 9.).rounded(u(4.5)).bg(hex(tint::DEFECT)),
        Sign::Off((color, edge), past) => {
            let look = if past { PAST } else { NOW };
            box_(14., 9.).border_1().border_dashed().border_color(hex(edge)).bg(alpha(mix(tint::STRIP, color, look.0), look.1))
        }
        Sign::Glass => box_(14., 9.).border_1().border_color(hex(tint::RIM_INNER)).bg(alpha(tint::GLASS_OUTER, 0.35)),
        Sign::Divider => box_(3., 12.).bg(hex(pal::H_XFER)),
    }
}

/// \u{1} で囲んだ所を太くした文。
fn rich(t: &str) -> gpui::StyledText {
    let (mut all, mut marks) = (String::new(), vec![]);
    for (i, p) in t.split('\u{1}').enumerate() {
        let from = all.len();
        all.push_str(p);
        if i % 2 == 1 {
            marks.push((from..all.len(), gpui::HighlightStyle { font_weight: Some(FontWeight::EXTRA_BOLD), ..Default::default() }));
        }
    }
    gpui::StyledText::new(all).with_highlights(marks)
}

/// 説明の中の小さな表。列は見出しと値のうち長い方に合わせる（見出しも値も 1 段）。
fn table_el(heads: &[&'static str], rows: &[(Tone, Vec<String>)], window: &Window) -> Div {
    let long = |i: usize| {
        let top = text_w(window, heads[i], fs::XS, true);
        (rows.iter().fold(top, |m, r| m.max(text_w(window, &r.1[i], fs::XS, true))) + 7.).ceil()
    };
    let ws: Vec<_> = (0..heads.len()).map(long).collect();
    // 余りはどの列にも分ける（言葉の列だけが広く、数の列が詰まって見えないように）
    let cell = |i: usize, d: Div| {
        let d = d.px(u(3.)).py(u(2.)).whitespace_nowrap().flex().flex_col().flex_grow(1.).flex_shrink_0().flex_basis(u(ws[i]));
        d.when(i > 0, |d| d.items_end())
    };
    let row = |c: u32| div().flex().items_end().border_b_1().border_color(hex(c));
    let head = heads.iter().enumerate().map(|(i, t)| cell(i, div()).child(line(*t)));
    let head = row(pal::LINE).text_color(hex(pal::MUTED)).font_weight(FontWeight::SEMIBOLD).children(head);
    let mut d = div().flex().flex_col().text_size(u(fs::XS)).line_height(u(17.)).child(head);
    for (tone, r) in rows {
        let e = match tone {
            Tone::Plain => row(pal::LINE_SOFT),
            Tone::Origin => row(pal::LINE_SOFT).text_color(hex(ORIGIN)).font_weight(FontWeight::EXTRA_BOLD),
            Tone::Found => row(pal::LINE_SOFT).text_color(hex(FOUND)).font_weight(FontWeight::EXTRA_BOLD),
        };
        d = d.child(e.children(r.iter().enumerate().map(|(i, t)| cell(i, div()).child(line(SharedString::from(t.clone()))))));
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 長い候補ロールの並びは名前の切れ目で折り返し、字は 1 つも落とさない。
    #[test]
    fn roll_names_wrap_between_names() {
        let t = "あああ ／ いい ／ ううううう ほか 2 本";
        let l = wrap(t, 9., |t| t.chars().count() as f32);
        assert_eq!(l, ["あああ ／ ", "いい ／ ", "ううううう ほか 2 本"]);
        assert_eq!(wrap(t, 12., |t| t.chars().count() as f32)[0], "あああ ／ いい ／ ");
        assert_eq!(l.concat(), t);
    }
}

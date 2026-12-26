//! 品質の一覧（段 G3-1: 検索・件数・元データの時刻・表・並べ替え）。決まりは model::list、ここは描くことと問い合わせ。
//!
//! 表は見えている行だけを描く。送る箱（GPUI の overflow_scroll）の中に全部の行の高さの箱を置き、見えている行だけをその位置に置く。
//! 見出しと左に固定した列は、横に送った分だけ戻して同じ所に留める。まだ読んでいない行は、そのページを尋ねて、届くまで空けておく。

use crate::api::{api, Res};
use crate::memo;
use crate::model::list::{self, Col, Layout, Mood, Pages, Sort};
use crate::model::tabs;
use crate::probe::{self, Row};
use crate::theme::{fs, pal, u, GAP, HEADER_H, RADIUS};
use crate::widgets::{alpha, edit_field, hex, line, shadow_sm, text_w};
use gpui::prelude::*;
use gpui::{div, px, Context, Div, Entity, FontWeight, MouseButton, Pixels, Point, ScrollHandle, Task, Window};
use gpui_component::input::{InputEvent, InputState};
use serde_json::Value;
use std::ops::Range;
use std::time::Duration;

/// 1 行・見出しの高さ（今の画面の行間「ふつう」）
const ROW: f32 = 28.;
const HEAD: f32 = 27.;
/// 一度に読む行の数（1 ページ）
const PAGE: usize = 500;
/// 検索を打ち終えてから引くまで
const DEBOUNCE: Duration = Duration::from_millis(280);
/// 送り棒の溝
const BAR: f32 = 12.;
/// 縞・乗せた行・ロット番号を押せる印の下線（今の画面の一覧と同じ色）
const ODD: u32 = 0xfafcfd;
const HOVER: u32 = 0xeef6f8;

/// 引いている送り棒（縦か・つかんだ所の、つまみの頭からの距離）
#[derive(Clone, Copy)]
struct Grip {
    vertical: bool,
    from: f32,
}

pub struct ListView {
    ui_state: Value,
    pub table: String,
    names: Vec<String>,
    lot: String,
    source: Value,
    loaded: Option<f64>,
    pub sorts: Vec<Sort>,
    pub search: String,
    error: String,
    pages: Pages,
    /// 問い合わせの番号（追い越された古い答えを捨てる）
    seq: usize,
    busy: bool,
    field: Entity<InputState>,
    timer: Option<Task<()>>,
    scroll: ScrollHandle,
    grip: Option<Grip>,
    /// 言うことがあるとき、件数の行に出す（並べ替えのキーの上限 など）
    say: String,
}

/// 見せる値（Web の画面の DOM の字と突き合わせる）。
#[derive(serde::Serialize)]
pub struct Vm {
    pub count: String,
    pub fresh: (String, Mood),
    pub sorts: String,
    pub cols: Vec<Col>,
    /// 見えている行の番号と、列ごとの字（読んでいない行は None）
    pub rows: Vec<(usize, Option<Vec<String>>)>,
    pub note: String,
}

impl ListView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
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
        let first = api(cx).get(cx, "/api/ui-state", String::new());
        cx.spawn(async move |this, cx| {
            let got = first.await;
            let _ = this.update(cx, |me, cx| {
                me.ui_state = got.unwrap_or(Value::Null);
                me.table = tabs::memo(&me.ui_state, "tpa.lotlist.table.v1").as_str().unwrap_or("").to_string();
                me.sorts = me.kept();
                me.reload(cx);
            });
        })
        .detach();
        Self {
            ui_state: Value::Null,
            table: String::new(),
            names: Vec::new(),
            lot: String::new(),
            source: Value::Null,
            loaded: None,
            sorts: Vec::new(),
            search: String::new(),
            error: String::new(),
            pages: Pages::new(PAGE),
            seq: 0,
            busy: true,
            field,
            timer: None,
            scroll: ScrollHandle::new(),
            grip: None,
            say: String::new(),
        }
    }

    /// この表の覚えた並べ替え。
    fn kept(&self) -> Vec<Sort> {
        let mut s = list::sorts_of(&tabs::memo(&self.ui_state, "tpa.lotlist.sorts.v1")[&self.table]);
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

    /// 条件が変わった: いちばん上から読み直す（届くまでは前の表を出したまま、淡くする）。
    fn reload(&mut self, cx: &mut Context<Self>) {
        self.seq += 1;
        self.busy = true;
        self.say.clear();
        self.ask(0, cx);
        cx.notify();
    }

    fn ask(&mut self, page: usize, cx: &mut Context<Self>) {
        let seq = self.seq;
        let q = list::query(&self.table, &self.search, &self.sorts, page + 1, PAGE);
        let task = api(cx).send_keep(cx, "GET", "/api/lotlist", q, Value::Null);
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
                let words = other.map_or_else(|e| e, |d| d["error"].as_str().unwrap_or("").to_string());
                if first {
                    self.error = words;
                    self.busy = false;
                    self.pages = Pages::new(PAGE);
                } else {
                    self.pages.fail(page);
                    self.say = format!("続きを読めませんでした: {words}");
                }
                return;
            }
        };
        let rows = match d["rows"].take() {
            Value::Array(a) => a,
            _ => Vec::new(),
        };
        if !first {
            self.pages.put(page, rows);
            return;
        }
        self.busy = false;
        self.error.clear();
        let text = |k: &str| d[k].as_str().unwrap_or("").to_string();
        let guessed = self.table.is_empty();
        self.table = text("table");
        self.lot = text("lotColumn");
        self.names = d["columns"].as_array().into_iter().flatten().filter_map(|c| c.as_str().map(str::to_string)).collect();
        self.sorts = list::sorts_of(&d["sorts"]);
        self.source = d["source"].take();
        self.loaded = self.source["copiedAt"].as_f64();
        self.pages = Pages::new(PAGE);
        self.pages.count = d["count"].as_u64().unwrap_or(0) as usize;
        self.pages.put(0, rows);
        self.scroll.set_offset(Point { x: self.scroll.offset().x, y: px(0.) });
        // 表が初めて決まったら、その表の覚えた並べ替えで引き直す
        if guessed && !self.kept().is_empty() {
            self.sorts = self.kept();
            self.reload(cx);
        }
    }

    pub fn press_head(&mut self, column: &str, shift: bool, cx: &mut Context<Self>) {
        match list::click_sort(&self.sorts, column, shift) {
            Ok(s) => self.set_sorts(s, cx),
            Err(e) => {
                self.say = e;
                cx.notify();
            }
        }
    }

    fn set_sorts(&mut self, sorts: Vec<Sort>, cx: &mut Context<Self>) {
        self.sorts = sorts;
        let key = "tpa.lotlist.sorts.v1";
        let all = list::keep_sorts(&tabs::memo(&self.ui_state, key), &self.table, &self.sorts);
        memo::set(cx, &mut self.ui_state, key, &all);
        self.reload(cx);
    }

    /// 共有に新しい版があるか確かめて読み直す（新しい版を取り込んであれば、表示を更新するだけ）。
    fn refresh(&mut self, cx: &mut Context<Self>) {
        if list::fresh(&self.source, self.loaded).1 == Mood::New {
            return self.reload(cx);
        }
        let task = api(cx).send_keep(cx, "POST", "/api/lotlist/refresh", String::new(), Value::Null);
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
        let top = (-self.scroll.offset().y.as_f32()).max(0.);
        let from = (top / ROW) as usize;
        from.min(self.pages.count)..(((top + h) / ROW).ceil() as usize).min(self.pages.count)
    }

    pub fn view_model(&self, seen: Range<usize>, measure: crate::model::screen::Measure) -> Vm {
        let layout = Layout::of(&self.ui_state, &self.table);
        let pad = list::cell_pad(&self.ui_state);
        let cols = layout.cols(&self.names, &self.lot, self.pages.first(), &self.sorts, pad, measure);
        let texts = |r: &Value| cols.iter().map(|c| list::text(r, &c.key)).collect::<Vec<_>>();
        let rows = seen.map(|i| (i, self.pages.row(i).map(texts))).collect();
        let note = if !self.error.is_empty() {
            format!("品質異常を読めませんでした。{}", self.error)
        } else if self.names.is_empty() {
            "品質データを読んでいます…".into()
        } else if self.pages.count > 0 {
            String::new()
        } else if self.search.is_empty() {
            "この表に行がありません。".into()
        } else {
            format!("検索・絞り込みに当たる行がありません。いま効いているもの: 一覧を検索「{}」", self.search)
        };
        Vm {
            count: format!("全 {}件", crate::model::fmt::num(self.pages.count as f64)),
            fresh: list::fresh(&self.source, self.loaded),
            sorts: list::sort_words(&self.sorts, &layout),
            cols,
            rows,
            note,
        }
    }

    /// 表の箱の大きさ（窓の大きさから。上の段と件数の行の分を引く）。
    fn body(win: (f32, f32)) -> (f32, f32) {
        let top = HEADER_H + GAP + 12. + 46. + 40.;
        (win.0 - 2. * GAP - 34., (win.1 - top - GAP - 16. - HEAD).max(ROW))
    }

    fn head(&self, vm: &Vm, sx: f32, pad: f32, cx: &mut Context<Self>) -> Div {
        let mut row = Row::new(div().absolute().top_0().left(u(-sx)).h(u(HEAD)).flex());
        let cell = |c: &Col, cx: &mut Context<Self>| {
            let key = c.key.clone();
            div()
                .id(gpui::ElementId::Name(format!("lh-{key}").into()))
                .relative()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .w(u(c.width))
                .h(u(HEAD))
                .px(u(pad))
                .when(vm.cols.first() == Some(c), |d| d.rounded_tl(u(7.)))
                .border_r_1()
                .border_color(alpha(pal::ON_FILL, 0.18))
                .bg(hex(if c.lot { pal::H_INPUT } else { pal::H_META }))
                .text_color(hex(pal::ON_FILL))
                .text_size(u(13.))
                .font_weight(FontWeight::BOLD)
                .cursor_pointer()
                .hover(|s| s.opacity(0.88))
                .child(div().min_w_0().overflow_hidden().text_ellipsis().whitespace_nowrap().child(c.label.clone()))
                .when_some(c.sort, |d, (n, desc)| {
                    // 並べ替えている列: 琥珀の下線と、向き（2 つ以上なら順番も）
                    let n = if self.sorts.len() > 1 { (n + 1).to_string() } else { String::new() };
                    let mark = format!("{}{n}", if desc { "▼" } else { "▲" });
                    d.child(div().absolute().left_0().right_0().bottom_0().h(u(3.)).bg(hex(pal::ACCENT)))
                        .child(div().flex_none().ml(u(3.)).text_size(u(11.)).child(mark))
                })
                .on_click(cx.listener(move |me, ev: &gpui::ClickEvent, _, cx| me.press_head(&key, ev.modifiers().shift, cx)))
        };
        for c in &vm.cols {
            row = row.child(cell(c, cx), Some(probe::id("lh", Some(&c.key))));
        }
        let mut out =
            div().relative().flex_none().h(u(HEAD)).w_full().overflow_hidden().rounded_t(u(7.)).bg(hex(pal::H_META)).child(row.done());
        // 左に固定した先頭の列は、横に送った後だけ上に重ねる
        if let Some(c) = vm.cols.first().filter(|_| sx > 0.) {
            out = out.child(div().absolute().top_0().left_0().child(cell(c, cx)));
        }
        out
    }

    fn cell(c: &Col, text: &str, pad: f32) -> Div {
        let d = div().flex_none().w(u(c.width)).h_full().px(u(pad)).flex().items_center().border_b_1().border_color(hex(pal::LINE_SOFT));
        let d = if c.right { d.justify_end() } else { d };
        let t = div().min_w_0().overflow_hidden().text_ellipsis().whitespace_nowrap().child(text.to_string());
        d.child(if c.lot { t.text_size(u(14.)).font_weight(FontWeight::EXTRA_BOLD).text_color(hex(pal::H_INPUT)).underline() } else { t })
    }

    fn rows(&self, vm: &Vm, sx: f32, pad: f32) -> Vec<Div> {
        let one = |(i, texts): &(usize, Option<Vec<String>>)| {
            let bg = hex(if i % 2 == 1 { ODD } else { pal::SURFACE });
            let d = div().absolute().left_0().top(u(*i as f32 * ROW)).h(u(ROW)).flex().bg(bg).hover(|s| s.bg(hex(HOVER)));
            let Some(texts) = texts else {
                return d.w_full().border_b_1().border_color(hex(pal::LINE_SOFT));
            };
            let mut d = d;
            for (c, t) in vm.cols.iter().zip(texts) {
                d = d.child(Self::cell(c, t, pad));
            }
            if let Some((c, t)) = vm.cols.first().zip(texts.first()).filter(|_| sx > 0.) {
                let edge = div().absolute().top_0().left(u(sx)).h_full().border_r_1().border_color(hex(pal::LINE)).bg(bg);
                d = d.child(edge.child(Self::cell(c, t, pad)));
            }
            d
        };
        vm.rows.iter().map(one).collect()
    }

    /// 送り棒 1 本。len は溝の長さ、(see, all) は見える長さと全部の長さ。
    fn bar(&self, vertical: bool, len: f32, (see, all): (f32, f32), cx: &mut Context<Self>) -> Option<Div> {
        if all <= see + 0.5 {
            return None;
        }
        let o = self.scroll.offset();
        let at = -(if vertical { o.y } else { o.x }).as_f32();
        let thumb = (len * see / all).max(32.);
        let pos = (at / (all - see)).clamp(0., 1.) * (len - thumb);
        let t = div().absolute().rounded(u(999.)).bg(hex(pal::POP_LINE)).hover(|s| s.bg(hex(pal::MUTED)));
        let track = div().absolute().bg(hex(pal::SURFACE_4)).occlude();
        let (track, t) = if vertical {
            (track.top(u(HEAD)).right_0().w(u(BAR)).h(u(len)), t.top(u(pos)).left(u(2.)).w(u(BAR - 4.)).h(u(thumb)))
        } else {
            (track.left_0().bottom_0().h(u(BAR)).w(u(len)), t.left(u(pos)).top(u(2.)).h(u(BAR - 4.)).w(u(thumb)))
        };
        let start = if vertical { self.scroll.bounds().top() } else { self.scroll.bounds().left() }.as_f32();
        Some(track.child(t).on_mouse_down(
            MouseButton::Left,
            cx.listener(move |me, ev: &gpui::MouseDownEvent, _, cx| {
                let p = if vertical { ev.position.y } else { ev.position.x }.as_f32() - start;
                // つまみの上ならつかんだ所のまま、溝ならつまみの真ん中をそこへ
                let from = if (pos..=pos + thumb).contains(&p) { p - pos } else { thumb / 2. };
                me.grip = Some(Grip { vertical, from });
                me.pull(ev.position, cx);
            }),
        ))
    }

    /// つまみを引いた所へ送る。
    fn pull(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(g) = self.grip else { return };
        let (b, max, mut o) = (self.scroll.bounds(), self.scroll.max_offset(), self.scroll.offset());
        let (p, len, most) = if g.vertical {
            ((at.y - b.top()).as_f32(), b.size.height.as_f32(), max.y.as_f32())
        } else {
            ((at.x - b.left()).as_f32(), b.size.width.as_f32(), max.x.as_f32())
        };
        let thumb = (len * len / (len + most)).max(32.);
        let to = px(-((p - g.from) / (len - thumb).max(1.)).clamp(0., 1.) * most);
        if g.vertical {
            o.y = to;
        } else {
            o.x = to;
        }
        self.scroll.set_offset(o);
        cx.notify();
    }
}

impl Render for ListView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let size = window.viewport_size();
        let (bw, bh) = Self::body((size.width.as_f32(), size.height.as_f32()));
        let seen = self.seen(bh);
        if !self.busy {
            for p in self.pages.want(seen.clone()) {
                self.ask(p, cx);
            }
        }
        let measure = |t: &str, z: f32, b: bool| text_w(window, t, z, b);
        let vm = self.view_model(seen, &measure);
        let pad = list::cell_pad(&self.ui_state);
        // 送り棒の溝は中身の上に重なるので、そのぶん送れるようにする（いちばん下の行・右の列が隠れない）
        let (row_w, row_h) = (vm.cols.iter().map(|c| c.width).sum::<f32>(), self.pages.count as f32 * ROW);
        let (all_w, all_h) = (if row_h > bh { row_w + BAR } else { row_w }, if row_w > bw { row_h + BAR } else { row_h });
        let sx = -self.scroll.offset().x.as_f32();
        let focused = gpui::Focusable::focus_handle(self.field.read(cx), cx).is_focused(window);

        let search = Row::new(div().flex().items_center().h(u(44.)).px(u(10.)).rounded(u(8.)).bg(hex(0xedf6f5)))
            .child(edit_field(&self.field, 30., 13.5, focused, true).w(u(300.)), Some("llSearch".into()))
            .done();
        let (fresh, mood) = vm.fresh.clone();
        let (bg, edge, ink) = match mood {
            Mood::Plain => (pal::SURFACE_3, pal::LINE, pal::INK),
            Mood::New => (pal::ACCENT, pal::ACCENT, pal::ACCENT_INK),
            Mood::Warn => (pal::DANGER_BG, pal::DANGER_LINE, pal::DANGER),
        };
        let chip = |id: &'static str| {
            div().id(id).flex().flex_none().items_center().h(u(26.)).px(u(14.)).rounded(u(999.)).border_1().cursor_pointer()
        };
        let mut status = Row::new(div().flex().items_center().gap(u(12.)).h(u(40.)).px(u(2.)).text_size(u(fs::MD)))
            .child(line(vm.count.clone()).font_weight(FontWeight::EXTRA_BOLD), Some("llCount".into()))
            .child(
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
        if !vm.sorts.is_empty() {
            status = status.child(
                chip("ll-soff")
                    .gap(u(8.))
                    .bg(hex(pal::INPUT_SOFT))
                    .border_color(hex(pal::LINE))
                    .text_size(u(fs::SM))
                    .child(line(format!("並べ替え {}", vm.sorts)))
                    .child(line("× 外す").text_color(hex(pal::H_INPUT)).font_weight(FontWeight::BOLD))
                    .on_click(cx.listener(|me, _, _, cx| me.set_sorts(Vec::new(), cx))),
                Some("llSortOff".into()),
            );
        }
        if self.pages.loading() {
            status = status.child(line("続きを読んでいます").text_color(hex(pal::MUTED)).text_size(u(fs::SM)), None);
        }
        if !self.say.is_empty() {
            status = status.child(line(self.say.clone()).text_color(hex(pal::DANGER)).text_size(u(fs::SM)), None);
        }

        let body = if vm.note.is_empty() {
            let content = div().relative().w(u(all_w)).h(u(all_h)).children(self.rows(&vm, sx, pad));
            let scroller = div().id("ll-grid").w(u(bw)).h(u(bh)).overflow_scroll().track_scroll(&self.scroll).child(content);
            div()
                .relative()
                .flex()
                .flex_col()
                .child(self.head(&vm, sx, pad, cx))
                .child(scroller)
                .children(self.bar(true, bh, (bh, all_h), cx))
                .children(self.bar(false, bw, (bw, all_w), cx))
        } else {
            div().flex().items_center().justify_center().p(u(32.)).text_color(hex(pal::MUTED)).child(vm.note.clone())
        };
        let grid = div()
            .w(u(bw + 2.))
            .h(u(bh + HEAD + 2.))
            .border_1()
            .border_color(hex(pal::LINE))
            .rounded(u(8.))
            .overflow_hidden()
            .text_size(u(13.5))
            .when(self.busy && !self.names.is_empty(), |d| d.opacity(0.55))
            .child(body);
        let panel = div()
            .size_full()
            .bg(hex(pal::SURFACE))
            .rounded(u(RADIUS))
            .shadow(shadow_sm())
            .px(u(16.))
            .pt(u(12.))
            .child(search)
            .child(status.done())
            .child(grid);
        div()
            .size_full()
            .p(u(GAP))
            .on_mouse_move(cx.listener(|me, ev: &gpui::MouseMoveEvent, _, cx| {
                if ev.pressed_button == Some(MouseButton::Left) {
                    me.pull(ev.position, cx);
                } else {
                    me.grip = None;
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|me, _, _, _| me.grip = None))
            .child(panel)
    }
}

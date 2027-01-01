//! 品質の一覧の見出しの操作（段 G3-2）: 右の端を引いて幅（ダブルクリックで内容に合わせる）・見出しを引いて並べ替え・右クリックの面・
//! 「隠している列」の札。決まりは model::listcols。直した形は放した時・押した時に覚えへ書く。

use super::dnd::{listen, src_mark, ON_LINE};
use super::list::{ListView, BAR};
use crate::memo;
use crate::model::list::{Col, Layout};
use crate::model::listcols::{self, Act, HeadMenu, Tints, TINTS};
use crate::model::listcond;
use crate::model::tabs;
use crate::probe::{self, Row};
use crate::theme::{fs, pal, u, HEADER_H};
use crate::widgets::{alpha, drop_shadow, hex, line, path_icon};
use gpui::prelude::*;
use gpui::{anchored, deferred, div, point, px, Context, CursorStyle, Div, FontWeight, MouseButton, MouseDownEvent, Pixels, Point};
use gpui_component::tooltip::Tooltip;
use std::time::Duration;

/// 覚えの名。
pub(super) const KEY: &str = crate::model::list::LAYOUTS;
/// 見出しを引き始める指の動き（押しただけ・少しぶれた押下は並べ替え〈昇順・降順〉のまま）。
const START: f32 = 5.;
/// 表の端で引いている間、横へ送る間隔。
const EDGE: Duration = Duration::from_millis(16);
/// 幅を引く所の幅。
const GRIP: f32 = 9.;
/// 固定した列の右の端（錠の幅）。
pub(super) const LOCKED: f32 = 16.;

/// 錠（幅を固定した列。20×20 の絵。小さく出すので、胴は塗ったように線を詰める）
const LOCK: &str = "M4 10H16V18H4ZM5 12H15M5 14H15M5 16H15M6.5 10V6.5A3.5 3.5 0 0 1 13.5 6.5V10";

/// 引いて動かせる印（指を乗せた見出しの左の端に、点を 2 列×3 段）。
pub(super) fn drag_dots(ink: u32, group: gpui::SharedString) -> Div {
    let dot = || div().size(u(2.)).rounded(u(1.)).bg(hex(ink));
    let col = || div().flex().flex_col().justify_between().h(u(10.)).children((0..3).map(|_| dot()));
    let d = div().absolute().left(u(2.)).top_0().bottom_0().w(u(5.)).flex().items_center().justify_between();
    d.opacity(0.).group_hover(group, |s| s.opacity(0.8)).child(col()).child(col())
}

/// 引いている見出し。
pub struct Lift {
    key: String,
    from: Point<Pixels>,
    at: Point<Pixels>,
    on: bool,
    /// 置く所（列の番号・その右か）
    to: Option<(usize, bool)>,
}

/// 見出しでしている事。
#[derive(Default)]
pub struct Head {
    pub tints: Tints,
    /// 幅を引いている列（列・指の始まりの x・始まりの幅）
    pull: Option<(String, f32, f32)>,
    lift: Option<Lift>,
    /// 見出しを引いた後の、放した所の押下を並べ替え〈昇順・降順〉にしない
    pub moved: bool,
    /// 開いている面（右クリックした列。「隠している列」の札からなら無い）と、出す所
    pub(super) menu: Option<(Option<String>, Point<Pixels>)>,
}

impl ListView {
    /// いまの見せ方（「表示列」の窓を開いている間は、その下書き）。
    pub(super) fn layout(&self) -> Layout {
        self.panel.as_ref().map_or_else(|| self.saved_layout(), |p| p.s.draft.clone())
    }

    /// 見出しで直した形を残す（「表示列」の窓を開いている間は、その下書きに。保存は窓の「保存」で）。
    fn keep(&mut self, l: &Layout, cx: &mut Context<Self>) {
        if self.panel.is_some() {
            return self.draft(cx, |s, _| s.draft = l.clone());
        }
        self.write_layout(l, cx);
    }

    /// 直した形を覚えに書き、列を並べ直す（行は読み直さない）。
    pub(super) fn write_layout(&mut self, l: &Layout, cx: &mut Context<Self>) {
        let all = l.kept(&tabs::memo(&self.ui_state, KEY), &self.scope());
        memo::set(cx, &mut self.ui_state, KEY, &all);
        self.cols.clear();
        cx.notify();
    }

    fn head_act(&mut self, a: &Act, cx: &mut Context<Self>) {
        self.head.menu = None;
        if listcols::tint(&mut self.head.tints, a) {
            self.cols.clear();
        } else if let Some(l) = self.layout().acted(a, &self.names, &self.lot) {
            return self.keep(&l, cx);
        }
        cx.notify();
    }

    /// 右クリックの面を開いている列。
    pub(super) fn menu_on(&self, key: &str) -> bool {
        self.head.menu.as_ref().is_some_and(|m| m.0.as_deref() == Some(key))
    }

    /// 見出しの右の端（引いて幅・ダブルクリックで内容に合わせる）。
    pub(super) fn width_grip(&self, c: &Col, cx: &mut Context<Self>) -> impl IntoElement {
        let (key, w, locked) = (c.key.clone(), c.width, c.locked);
        let on = self.head.pull.as_ref().is_some_and(|p| p.0 == key);
        let group: gpui::SharedString = format!("lwg-{key}").into();
        let ink = listcols::ink_on(c.tint.unwrap_or(pal::H_META));
        let rest = if on { hex(pal::ACCENT) } else { alpha(ink, 0.28) };
        // 固定した列は、引く棒の代わりに錠を出す（引けないことが、乗せなくても分かる）
        let lock = div().absolute().right(u(2.)).top_0().bottom_0().flex().items_center().child(path_icon(LOCK, 13., hex(ink)));
        let bar = div().absolute().right(u(3.)).top(u(6.)).bottom(u(6.)).w(u(2.)).rounded(u(1.)).bg(rest);
        let tip = if locked {
            "この列は幅を固定しています（右クリックで解けます）"
        } else {
            "引くと列の幅が変わります（ダブルクリックで内容に合わせる）"
        };
        div()
            .id(gpui::ElementId::Name(format!("lw-{key}").into()))
            .group(group.clone())
            .w(u(if locked { LOCKED } else { GRIP }))
            .h_full()
            .cursor(if locked { CursorStyle::OperationNotAllowed } else { CursorStyle::ResizeLeftRight })
            .child(if locked { lock } else { bar.group_hover(group, |s| s.bg(hex(pal::ACCENT))) })
            .tooltip(move |w, cx| Tooltip::new(tip).build(w, cx))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |me, e: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    if locked {
                        return;
                    }
                    if e.click_count == 2 {
                        me.head.pull = None;
                        let l = me.layout().sized(&key, None);
                        return me.keep(&l, cx);
                    }
                    me.head.pull = Some((key.clone(), e.position.x.as_f32(), w));
                    cx.notify();
                }),
            )
    }

    /// 見出しを左で押した（引き始めるかは、動いてから決める）・右で押した（面を開く）。
    pub(super) fn head_hands(&self, d: Div, key: &str, cx: &mut Context<Self>) -> Div {
        let (left, right) = (key.to_string(), key.to_string());
        let d = src_mark(d, self.head.lift.as_ref().is_some_and(|l| l.on && l.key == key));
        d.on_mouse_down(
            MouseButton::Left,
            cx.listener(move |me, e: &MouseDownEvent, _, cx| {
                me.head.moved = false;
                me.head.lift = Some(Lift { key: left.clone(), from: e.position, at: e.position, on: false, to: None });
                cx.notify();
            }),
        )
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |me, e: &MouseDownEvent, w, cx| {
                // 見出しの下に出す（どの列の面かが見えたまま）
                let y = me.scroll.bounds().top() + px(4.);
                me.head.menu = Some((Some(right.clone()), point(e.position.x, y.max(e.position.y))));
                w.focus(&me.focus, cx);
                cx.notify();
            }),
        )
    }

    fn drag(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        if let Some((key, x0, w0)) = &self.head.pull {
            let w = listcols::hand_width(w0 + (at.x.as_f32() - x0) / self.big());
            if let Some(c) = self.cols.iter_mut().find(|c| c.key == *key) {
                c.width = w;
            }
            return cx.notify();
        }
        let Some(l) = &mut self.head.lift else { return };
        l.at = at;
        if !l.on {
            if (at.x - l.from.x).as_f32().hypot((at.y - l.from.y).as_f32()) < START {
                return;
            }
            l.on = true;
            self.head.moved = true;
            self.creep(cx);
        }
        self.aim();
        cx.notify();
    }

    /// 指の下の置く所を決め直す（表を横へ送った後も）。
    fn aim(&mut self) {
        let still = self.still();
        let z = self.big();
        let (sx, left) = (-self.scroll.offset().x.as_f32() / z, self.scroll.bounds().left());
        if let Some(l) = self.head.lift.as_mut().filter(|l| l.on) {
            l.to = listcols::drop_at(&self.cols, still, sx, (l.at.x - left).as_f32() / z);
        }
    }

    /// 引いている指が表の端に近い間、少しずつ横へ送る（見えていない列の隣へも置ける）。
    fn creep(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(EDGE).await;
            let go = this.update(cx, |me, cx| {
                let Some(l) = me.head.lift.as_ref().filter(|l| l.on) else { return false };
                let b = me.scroll.bounds();
                let by = listcols::edge_scroll((l.at.x - b.left()).as_f32(), b.size.width.as_f32());
                let mut o = me.scroll.offset();
                let to = (o.x - px(by)).clamp(-me.scroll.max_offset().x, px(0.));
                if to != o.x {
                    o.x = to;
                    me.scroll.set_offset(o);
                    me.aim();
                    cx.notify();
                }
                true
            });
            if !go.unwrap_or(false) {
                return;
            }
        })
        .detach();
    }

    fn drop_head(&mut self, cx: &mut Context<Self>) {
        if let Some((key, _, w0)) = self.head.pull.take() {
            let w = self.cols.iter().find(|c| c.key == key).map(|c| c.width);
            if let Some(w) = w.filter(|w| *w != w0) {
                let l = self.layout().sized(&key, Some(w));
                self.keep(&l, cx);
            }
        }
        if let Some(l) = self.head.lift.take().filter(|l| l.on) {
            let to = l.to.and_then(|(i, after)| Some((self.cols.get(i)?.key.clone(), after)));
            if let Some(n) = to.and_then(|(to, after)| self.layout().moved(&self.names, &self.lot, &l.key, &to, after)) {
                self.keep(&n, cx);
            }
        }
        cx.notify();
    }

    /// 引くのをやめる（Esc）。引いていたら true。
    pub(super) fn head_esc(&mut self, cx: &mut Context<Self>) -> bool {
        let had = self.head.menu.take().is_some() | self.head.lift.take().is_some_and(|l| l.on);
        let pulled = self.head.pull.take().is_some();
        if pulled {
            self.cols.clear();
        }
        cx.notify();
        had || pulled
    }

    /// 引いている間の指の受け・置く所の線・浮かぶ見出し（一覧の画面は見出しの帯の下から始まる）。h は表の高さ（どれも窓の px）。
    pub(super) fn head_over(&self, h: f32, cx: &mut Context<Self>) -> Vec<gpui::AnyElement> {
        let mut out = Vec::new();
        if self.head.pull.is_some() || self.head.lift.is_some() {
            let (a, b) = (cx.entity(), cx.entity());
            let moved = move |x: f32, y: f32, held: bool, _: &mut gpui::Window, cx: &mut gpui::App| {
                a.update(cx, |me, cx| if held { me.drag(point(px(x), px(y)), cx) } else { me.drop_head(cx) })
            };
            out.push(listen(moved, move |_, cx| b.update(cx, |me, cx| me.drop_head(cx))).into_any_element());
        }
        let Some(l) = self.head.lift.as_ref().filter(|l| l.on) else { return out };
        let b = self.scroll.bounds();
        let z = self.big();
        let head = (self.look().head_h() + super::listcond::FROW) * z;
        let (left, top) = (b.left().as_f32(), b.top().as_f32() - HEADER_H - head);
        let moving = l.to.filter(|(i, _)| self.cols.get(*i).is_some_and(|c| c.key != l.key));
        if let Some((i, after)) = moving {
            // 横に送っている間も、固定した列は左に留まる
            let sx = if i < self.still() { 0. } else { -self.scroll.offset().x.as_f32() };
            let x = self.cols[..i + usize::from(after)].iter().map(|c| c.width).sum::<f32>() * z - sx;
            let x = (left + x).clamp(left, left + b.size.width.as_f32());
            // 見出しの上は明るい琥珀、行の上は藍緑（どちらの地でも沈まない）。横の送り棒の手前で止める
            let h = if self.scroll.max_offset().x > px(0.5) { h - BAR } else { h };
            let line = |y: f32, h: f32, c: u32| div().absolute().left(u(x - 1.5)).top(u(y)).w(u(3.)).h(u(h)).bg(hex(c));
            out.push(line(top, head, pal::ACCENT).into_any_element());
            out.push(line(top + head, h, ON_LINE).into_any_element());
        }
        let name = self.cols.iter().find(|c| c.key == l.key).map(|c| c.label.clone()).unwrap_or_default();
        out.push(
            div()
                .absolute()
                .left(u(l.at.x.as_f32() + 12.))
                .top(u(l.at.y.as_f32() - HEADER_H + 10.))
                .flex()
                .items_center()
                .h(u(26.))
                .px(u(12.))
                .max_w(u(280.))
                .rounded(u(6.))
                .bg(hex(pal::H_META))
                .border_1()
                .border_color(alpha(pal::ON_FILL, 0.7))
                .shadow(vec![drop_shadow(0., 6., 16., alpha(0x0c2230, 0.28))])
                .text_size(u(13.))
                .font_weight(FontWeight::BOLD)
                .text_color(hex(pal::ON_FILL))
                .child(line(name))
                .into_any_element(),
        );
        out
    }

    /// 「隠している列」の札（隠した列があるときだけ）。押すと、戻せる列の並ぶ面。
    pub(super) fn hidden_chip(&self, chip: gpui::Stateful<Div>, n: usize, narrow: bool, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let open = |me: &mut Self, w: &mut gpui::Window, cx: &mut Context<Self>| {
            if me.head.menu.take().is_some() {
                return cx.notify();
            }
            let b = cx.try_global::<probe::Probes>().and_then(|p| p.0.get("llHidden").copied());
            let at = b.map(|b| point(b.origin.x, b.bottom() + px(4.))).unwrap_or_default();
            me.head.menu = Some((None, at));
            w.focus(&me.focus, cx);
            cx.notify();
        };
        chip.gap(u(8.))
            .bg(hex(pal::SURFACE_3))
            .border_color(hex(pal::LINE))
            .text_size(u(fs::SM))
            .font_weight(FontWeight::BOLD)
            .hover(|s| s.bg(hex(pal::SURFACE_4)))
            .child(line(format!("{} {n}", if narrow { "非表示" } else { "隠している列" })))
            .child(line("▼").text_size(u(8.)).text_color(hex(pal::MUTED)))
            .on_click(cx.listener(move |me, _, w, cx| open(me, w, cx)))
    }

    /// いま開いている面の見せる値。
    pub fn head_menu(&self) -> Option<HeadMenu> {
        let (col, _) = self.head.menu.as_ref()?;
        let mut m = listcols::head_menu(&self.layout(), &self.names, &self.lot, &self.head.tints, col.as_deref());
        if let Some(c) = &mut m.col {
            c.filtered = !listcond::of(&self.cond.fs, &c.key).is_empty();
            let a = self.arrange();
            (c.grouped, c.levels) = (a.has(&c.key), a.levels.len());
        }
        Some(m)
    }

    /// 右クリックの面（いちばん上に浮かべる。外を押す・Esc で閉じる）。
    pub(super) fn head_menu_box(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        let (m, at) = (self.head_menu()?, self.head.menu.as_ref()?.1);
        // 「隠している列」の札の上の押下は、札の側（開く／閉じる）に任せる
        let close = cx.listener(|me, e: &MouseDownEvent, _, cx| {
            let chip = cx.try_global::<probe::Probes>().and_then(|p| p.0.get("llHidden").copied());
            if me.head.menu.as_ref().is_some_and(|m| m.0.is_some()) || !chip.is_some_and(|b| b.contains(&e.position)) {
                me.head.menu = None;
                cx.notify();
            }
        });
        let body = self.menu_body(&m, cx).id("ll-colmenu").occlude().on_mouse_down_out(close);
        let at = anchored().position(at).snap_to_window_with_margin(px(8.)).child(body);
        Some(deferred(at).with_priority(2).into_any_element())
    }

    fn item(&self, id: String, words: &str, a: Act, cx: &mut Context<Self>) -> impl IntoElement {
        Self::item_box(id, words).on_click(cx.listener(move |me, _, _, cx| me.head_act(&a, cx)))
    }

    fn item_box(id: String, words: &str) -> gpui::Stateful<Div> {
        div()
            .id(gpui::ElementId::Name(id.into()))
            .flex()
            .items_center()
            .min_h(u(30.))
            .px(u(8.))
            .rounded(u(6.))
            .cursor_pointer()
            .hover(|s| s.bg(hex(pal::LL_PALE)))
            .child(div().min_w_0().overflow_hidden().text_ellipsis().whitespace_nowrap().child(words.to_string()))
    }

    fn menu_body(&self, m: &HeadMenu, cx: &mut Context<Self>) -> Div {
        let mut d = Row::new(
            div()
                .flex()
                .flex_col()
                .w(u(if m.col.is_some() { 270. } else { 210. }))
                .p(u(6.))
                .bg(hex(pal::SURFACE))
                .border_1()
                .border_color(hex(pal::POP_LINE))
                .rounded(u(10.))
                .shadow(vec![drop_shadow(0., 18., 44., alpha(0x0c2230, 0.24))])
                .text_size(u(13.))
                .text_color(hex(pal::INK)),
        );
        let head = div().mx(u(8.)).mt(u(4.)).mb(u(6.)).font_weight(FontWeight::EXTRA_BOLD).overflow_hidden().text_ellipsis();
        d = d.child(head.whitespace_nowrap().child(m.head.clone()), None);
        let label = |t: String| {
            let line = div().mx(u(8.)).mt(u(8.)).mb(u(4.)).pt(u(6.)).border_t_1().border_color(hex(pal::LINE_SOFT));
            line.text_size(u(12.)).font_weight(FontWeight::EXTRA_BOLD).text_color(hex(pal::MUTED)).child(t)
        };
        let named = |k: &str| probe::id("cm", Some(k));
        if let Some(c) = &m.col {
            let key = || c.key.clone();
            let (k, at) = (key(), self.head.menu.as_ref().map(|m| m.1).unwrap_or_default());
            let pick =
                Self::item_box("cm-filter".into(), "値で絞る…").on_click(cx.listener(move |me, _, w, cx| me.cond_open(&k, at, w, cx)));
            d = d.child(pick, Some(named("filter")));
            if c.filtered {
                let k = key();
                let off = Self::item_box("cm-unfilter".into(), "この列の絞り込みを外す");
                d = d.child(off.on_click(cx.listener(move |me, _, _, cx| me.cond_drop(&k, cx))), Some(named("unfilter")));
            }
            let k = key();
            let mark = Self::item_box("cm-mark".into(), "条件で色を付ける…");
            d = d.child(mark.on_click(cx.listener(move |me, _, w, cx| me.mark_open(&k, w, cx))), Some(named("mark")));
            d = d.child(div().flex_none().mx(u(8.)).my(u(4.)).h(px(1.)).bg(hex(pal::LINE_SOFT)), None);
            if c.lot {
                let why = "この列は隠せません（検索に使うため）";
                d = d.child(div().px(u(8.)).py(u(6.)).text_color(hex(pal::DISABLED)).child(why), None);
            } else {
                d = d.child(self.item("cm-hide".into(), "この列を隠す", Act::Hide(key()), cx), Some(named("hide")));
            }
            // まとめる段に足す・外す
            let k = key();
            if c.grouped {
                let off = Self::item_box("cm-ungroup".into(), "この列のまとめを外す").on_click(cx.listener(move |me, _, _, cx| {
                    me.head.menu = None;
                    me.drop_level(&k, cx);
                }));
                d = d.child(off, Some(named("ungroup")));
            } else if c.levels < crate::model::list::MAX_SORTS {
                let words = match c.levels {
                    0 => "この列でまとめる".to_string(),
                    n => format!("この列でまとめる（{}段目に足す）", n + 1),
                };
                let on = Self::item_box("cm-group".into(), &words).on_click(cx.listener(move |me, _, _, cx| {
                    me.head.menu = None;
                    me.add_level(&k, cx);
                }));
                d = d.child(on, Some(named("group")));
            }
            d = d.child(label(format!("幅: {}", c.width)), None);
            if !c.auto {
                d = d.child(self.item("cm-auto".into(), "幅を内容に合わせる（自動）", Act::Auto(key()), cx), Some(named("auto")));
            }
            let (words, a) = if c.locked {
                ("幅の固定を解く", Act::Unlock(key()))
            } else {
                let w = self.cols.iter().find(|x| x.key == c.key).map_or(120., |x| x.width);
                ("いまの幅で固定する", Act::Lock(key(), w))
            };
            d = d.child(self.item("cm-lock".into(), words, a, cx), Some(named("lock")));
            let now = c.tint.map_or("なし", |i| TINTS[i].0);
            let small = div().font_weight(FontWeight::NORMAL).child("この窓だけの目印（閉じると消えます）");
            d = d.child(label(format!("色: {now}")).child(small), None);
            d = d.child(self.tint_picks(c.tint, &c.key, cx), None);
            if c.tint.is_some() {
                d = d.child(self.item("cm-untint".into(), "この列の色を外す", Act::Untint(key()), cx), Some(named("untint")));
            }
            if c.tinted > usize::from(c.tint.is_some()) {
                let words = format!("すべての色を外す（{}列）", c.tinted);
                d = d.child(self.item("cm-untintAll".into(), &words, Act::UntintAll, cx), Some(named("untintAll")));
            }
        }
        if !m.hidden.is_empty() {
            if m.col.is_some() {
                d = d.child(label(format!("隠している列（{}）", m.hidden.len())), None);
            }
            // 多いときは中で送る（今の画面は 10 本までで、残りは「表示列」の窓から）
            let mut list = Row::new(div().flex().flex_col());
            for (k, l) in &m.hidden {
                let id = probe::id("cm-show", Some(k));
                list = list.child(self.item(id.to_string(), &format!("「{l}」を出す"), Act::Show(k.clone()), cx), Some(id));
            }
            let most = if m.col.is_some() { 160. } else { 360. };
            d = d.child(div().id("cm-hiddens").max_h(u(most)).overflow_y_scroll().child(list.done()), None);
            let rule = div().flex_none().mx(u(8.)).my(u(4.)).h(px(1.)).bg(hex(pal::LINE_SOFT));
            d = d.child(rule, None);
            d = d.child(self.item("cm-showAll".into(), "すべての列を表示", Act::ShowAll, cx), Some(named("showAll")));
        }
        if let Some(c) = &m.col {
            let key = c.key.clone();
            let open = Self::item_box("cm-panel".into(), "表示列の設定を開く…").on_click(cx.listener(move |me, _, w, cx| {
                me.head.menu = None;
                me.last_col = Some(key.clone());
                me.open_panel(w, cx);
            }));
            d = d.child(div().flex_none().mx(u(8.)).my(u(4.)).h(px(1.)).bg(hex(pal::LINE_SOFT)), None);
            d = d.child(open, Some(named("panel")));
        }
        d.done()
    }

    /// 目印の色 14 個（7 個ずつ 2 段）。
    fn tint_picks(&self, now: Option<usize>, key: &str, cx: &mut Context<Self>) -> Div {
        let one = |i: usize, cx: &mut Context<Self>| {
            let (name, color, mean) = TINTS[i];
            let a = Act::Tint(key.to_string(), i);
            let words = format!("{name} — {mean}");
            let ring = if now == Some(i) { pal::INK } else { pal::SURFACE };
            div()
                .id(("cm-tint", i))
                .size(u(28.))
                .p(u(2.))
                .rounded(u(7.))
                .border_2()
                .border_color(hex(ring))
                .cursor_pointer()
                .hover(|s| s.border_color(hex(pal::FAINT)))
                .child(div().size_full().rounded(u(4.)).bg(hex(color)))
                .tooltip(move |w, cx| Tooltip::new(words.clone()).build(w, cx))
                .on_click(cx.listener(move |me, _, _, cx| me.head_act(&a, cx)))
        };
        let mut rows = div().flex().flex_col().gap(u(2.)).px(u(4.)).pb(u(4.));
        for (r, half) in TINTS.chunks(7).enumerate() {
            let mut row = Row::new(div().flex().justify_between());
            for (i, t) in half.iter().enumerate() {
                row = row.child(one(r * 7 + i, cx), Some(probe::id("cm-tint", Some(t.0))));
            }
            rows = rows.child(row.done());
        }
        rows
    }
}

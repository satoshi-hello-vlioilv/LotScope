//! 「表の見せ方」の面（段 G3-2c: 列と文字）と、行の高さの測り。決まりは model::listlook。
//!
//! 触るとすぐ一覧に映し、覚えに書く（今の画面と同じ名前）。いちばん上に見えている行は、行の高さが替わっても同じ所に留める。

use super::dnd::listen;
use super::list::ListView;
use crate::memo;
use crate::model::lens;
use crate::model::listlook::{self as look, Look, Over, Rows, Vm};
use crate::probe::{self, Probes, Row};
use crate::theme::{pal, u, ui_font};
use crate::widgets::{alpha, drop_shadow, ghost_btn, hex, line, link_btn};
use gpui::prelude::*;
use gpui::{anchored, deferred, div, px, Context, Div, FontWeight, LineFragment, MouseButton, MouseDownEvent, Window};
use gpui_component::tooltip::Tooltip;

type Cx<'a> = Context<'a, ListView>;

/// 余白のつまみの溝の長さ・つまみの大きさ
const TRACK: f32 = 210.;
const KNOB: f32 = 14.;
/// 見本の列の幅
const SAMPLE_W: f32 = 118.;
/// 固定している列の札の地
const HELD: u32 = 0xdce8f3;
/// 折り返した行の高さをまとめて測る行の数（ページより小さく: 余白を引いている間も、見える所だけを測り直す）
const CHUNK: usize = 50;

/// 見せ方の面が開いている間の状態。
pub(super) struct Pop {
    /// 余白のつまみを引いている間
    grab: bool,
    /// キーで動かす段（look::PACK など）と、その焦点の枠を出すか（指で選んだら消す）
    row: usize,
    keys: bool,
    /// 開いてから、まだ何も選んでいない（初めの矢印は、いまの段に枠を出すだけ）
    fresh: bool,
}

/// 列ごとに折り返して何行になるか（字の大きさは表と同じ）。
fn wraps(w: &Window, size: f32, bold: bool) -> impl FnMut(&str, f32) -> usize {
    let mut f = gpui::font(ui_font());
    if bold {
        f.weight = FontWeight::EXTRA_BOLD;
    }
    let mut wrapper = w.text_system().line_wrapper(f, px(size));
    move |t, width| {
        // 全角でも入る短い字は測らない
        if t.len() as f32 * size <= width {
            return 1;
        }
        let one = [LineFragment::text(t)];
        wrapper.wrap_line(&one, px(width.max(1.)), Default::default()).count() + 1
    }
}

/// 「表の見せ方」のボタンに添える、いまの拡大（100% のときは出さない）。
pub(super) fn size_badge(z: f32) -> Div {
    let d = div().flex_none().px(u(5.)).rounded(u(4.)).bg(hex(pal::ACCENT)).text_color(hex(pal::ACCENT_INK));
    d.child(line(format!("{:.0}%", z * 100.)))
}

/// 横に並ぶ選びの 1 つ（n 個のうちの i 番目）。
fn seg_part((i, n): (usize, usize), on: bool) -> Div {
    let b = div().flex().items_center().h(u(26.)).px(u(9.)).border_1().text_size(u(12.)).cursor_pointer();
    let b = b.when(i > 0, |b| b.ml(px(-1.))).when(i == 0, |b| b.rounded_l(u(7.))).when(i + 1 == n, |b| b.rounded_r(u(7.)));
    if on {
        b.bg(hex(pal::INPUT_SOFT)).border_color(hex(pal::H_INPUT)).text_color(hex(pal::H_INPUT)).font_weight(FontWeight::EXTRA_BOLD)
    } else {
        b.bg(hex(pal::SURFACE)).border_color(hex(pal::LINE)).hover(|s| s.bg(hex(pal::SURFACE_4)))
    }
}

impl ListView {
    pub(super) fn look(&self) -> Look {
        Look::read(&self.ui_state)
    }

    /// 一覧の拡大（1 = 100%）。表の中の長さは拡大する前の px で持ち、窓の px とはこれで行き来する。
    pub(super) fn big(&self) -> f32 {
        look::size(&self.ui_state, &self.src.id) as f32 / 100.
    }

    /// 拡大を替える。いちばん上に見えている行は、同じ所に留める。
    pub(super) fn set_size(&mut self, to: i64, cx: &mut Cx) {
        let to = look::fit_size(to, look::tick(&self.ui_state));
        let old = self.big();
        if to as f32 / 100. == old {
            return;
        }
        let (k, v) = look::keep_size(&self.ui_state, &self.src.id, to);
        memo::set(cx, &mut self.ui_state, k, &v);
        let (mut o, by) = (self.scroll.offset(), self.big() / old);
        (o.x, o.y) = (o.x * by, o.y * by);
        self.scroll.set_offset(o);
        cx.notify();
    }

    /// 拡大を刻み by 個分。
    pub(super) fn step_size(&mut self, by: i64, cx: &mut Cx) {
        self.set_size(look::size(&self.ui_state, &self.src.id) + by * look::tick(&self.ui_state), cx);
    }

    /// 行の高さを、いまの見せ方・列の幅に合わせる（折り返すときは、見えているページの字を測る）。
    pub(super) fn fit_rows(&mut self, h: f32, w: &Window) {
        let l = self.look();
        let wrap = l.over == Over::Wrap;
        let widths = if wrap { self.cols.iter().map(|c| c.width).collect() } else { Vec::new() };
        let count = self.group.shape.count(self.pages.count);
        let key = (l.gap, count, self.loaded, widths);
        let mut o = self.scroll.offset();
        let z = self.big();
        let y = -o.y.as_f32() / z;
        let old = self.rows.clone();
        if self.rows_of.as_ref() != Some(&key) {
            self.rows = Rows::new(count, l.row_h(), CHUNK);
            self.rows_of = Some(key);
        }
        let mut to = self.rows.keep(&old, y);
        if wrap {
            let pad = 2. * f32::from(l.pad);
            let (mut plain, mut lot) = (wraps(w, 13.5, false), wraps(w, 14., true));
            // 測ると見える行が替わるので、替わらなくなるまで（多くて 3 回）
            let layout = self.layout();
            let shape = &self.group.shape;
            let read = |i: usize| shape.entry(i).head.is_some() || self.pages.row(shape.entry(i).row).is_some();
            for _ in 0..3 {
                let seen = self.rows.seen(to, h);
                let want = seen.start / CHUNK..=seen.end.max(1).saturating_sub(1) / CHUNK;
                let new =
                    want.filter(|p| !self.rows.measured(*p) && (p * CHUNK..((p + 1) * CHUNK).min(count)).all(read)).collect::<Vec<_>>();
                if new.is_empty() {
                    break;
                }
                let was = self.rows.clone();
                for p in new {
                    let (cols, pages) = (&self.cols, &self.pages);
                    let end = ((p + 1) * CHUNK).min(count);
                    let tall = (p * CHUNK..end).map(|i| {
                        let e = shape.entry(i);
                        let Some(r) = pages.row(e.row).filter(|_| e.head.is_none()) else { return l.row_h() };
                        let ind = self.indent(&e);
                        let n = cols.iter().enumerate().map(|(k, c)| {
                            let pad = if k == 0 { pad + ind } else { pad };
                            let t = layout.shown(r, &c.key);
                            if c.lot {
                                lot(&t, c.width - pad)
                            } else {
                                plain(&t, c.width - pad)
                            }
                        });
                        l.tall(n.max().unwrap_or(1))
                    });
                    let tall = tall.collect::<Vec<_>>();
                    self.rows.put(p, tall);
                }
                to = self.rows.keep(&was, to);
            }
        }
        if (to - y).abs() > 0.01 {
            o.y = px(-to * z);
            self.scroll.set_offset(o);
        }
    }

    fn keep_look(&mut self, l: Look, cx: &mut Cx) {
        let l = Look { pad: l.pad.min(look::PAD_MAX), ..l };
        for (k, v) in l.kept() {
            memo::set(cx, &mut self.ui_state, k, &v);
        }
        self.cols.clear();
        cx.notify();
    }

    pub(super) fn toggle_look(&mut self, w: &mut Window, cx: &mut Cx) {
        self.look_pop = if self.look_pop.is_some() { None } else { Some(Pop { grab: false, row: look::PACK, keys: false, fresh: true }) };
        w.focus(&self.focus, cx);
        cx.notify();
    }

    /// 面が開いている間のキー: ↑↓ で段・←→ でその段の選び・Enter で「ふつうに戻す」・Esc で閉じる。
    pub(super) fn look_key(&mut self, key: &str, cx: &mut Cx) -> bool {
        let l = self.look();
        let Some(p) = &mut self.look_pop else { return false };
        let top = if l == Look::default() { look::PACK } else { look::BACK };
        match key {
            "escape" => self.look_pop = None,
            "up" | "down" | "left" | "right" if std::mem::take(&mut p.fresh) => p.keys = true,
            "up" => (p.row, p.keys) = (p.row.saturating_sub(1).max(top), true),
            "down" => (p.row, p.keys) = ((p.row + 1).min(look::LENS), true),
            "left" | "right" => {
                p.keys = true;
                let by = if key == "left" { -1 } else { 1 };
                if p.row == look::SIZE {
                    self.step_size(by, cx);
                    return true;
                }
                if p.row == look::LENS {
                    self.set_lens(by < 0, cx);
                    return true;
                }
                let to = l.step(p.row, by as isize);
                self.keep_look(to, cx);
            }
            "enter" | "space" if p.row == look::BACK => {
                p.row = look::PACK;
                self.keep_look(Look::default(), cx);
            }
            _ => return false,
        }
        cx.notify();
        true
    }

    /// 指で選んだ: キーで動かす段もそこへ移し、焦点の枠は消す。
    fn pick_look(&mut self, row: usize, l: Look, cx: &mut Cx) {
        if let Some(p) = &mut self.look_pop {
            (p.row, p.keys, p.fresh) = (row, false, false);
        }
        self.keep_look(l, cx);
    }

    /// 指の所（窓の左から x）の余白にする。
    fn pull_pad(&mut self, x: f32, cx: &mut Cx) {
        let Some(b) = cx.try_global::<Probes>().and_then(|p| p.0.get("llCellPad").copied()) else { return };
        let k = b.size.width.as_f32() / TRACK;
        let part = (x - b.left().as_f32() - KNOB * k / 2.) / ((TRACK - KNOB) * k);
        let l = self.look();
        let pad = (part.clamp(0., 1.) * f32::from(look::PAD_MAX)).round() as u8;
        if pad != l.pad {
            self.keep_look(Look { pad, ..l }, cx);
        }
    }

    pub(super) fn look_vm(&self) -> Option<Vm> {
        self.look_pop.as_ref()?;
        let layout = self.layout();
        let texts = |r: &serde_json::Value| self.cols.iter().take(30).map(|c| layout.shown(r, &c.key)).collect::<Vec<_>>();
        let rows = self.pages.first().iter().take(40).flat_map(texts).collect::<Vec<_>>();
        Some(look::view(self.look(), &self.cols, look::sample(rows.iter().map(String::as_str))))
    }

    /// 横に並ぶ選び（1 つだけ選ぶ）。
    fn seg(
        &self,
        (name, row): (&str, usize),
        all: Vec<(&'static str, &'static str)>,
        on: Option<usize>,
        make: fn(Look, usize) -> Look,
        cx: &mut Cx,
    ) -> Div {
        let n = all.len();
        let mut d = Row::new(div().flex()).sideways();
        for (i, (word, id)) in all.into_iter().enumerate() {
            let on = on == Some(i);
            let id = probe::id(name, Some(if id.is_empty() { word } else { id }));
            let b = seg_part((i, n), on).child(line(word)).id(id.clone());
            d = d.child(b.on_click(cx.listener(move |me, _, _, cx| me.pick_look(row, make(me.look(), i), cx))), Some(id));
        }
        d.done()
    }

    fn pad_track(&self, l: Look, cx: &mut Cx) -> Div {
        let at = f32::from(l.pad) / f32::from(look::PAD_MAX) * (TRACK - KNOB);
        let bar = |w: f32, c: u32| div().absolute().left_0().top(u(8.)).w(u(w)).h(u(4.)).rounded(u(999.)).bg(hex(c));
        let knob = div().absolute().left(u(at)).top(u(3.)).size(u(KNOB)).rounded(u(999.)).bg(hex(pal::H_INPUT));
        let track =
            div().relative().w(u(TRACK)).h(u(20.)).cursor_pointer().child(bar(TRACK, pal::LINE)).child(bar(at + KNOB / 2., pal::H_INPUT));
        let track = track.child(knob.shadow(vec![drop_shadow(0., 1., 3., alpha(0x0c2230, 0.3))])).on_mouse_down(
            MouseButton::Left,
            cx.listener(|me, e: &MouseDownEvent, _, cx| {
                if let Some(p) = &mut me.look_pop {
                    (p.grab, p.row, p.keys, p.fresh) = (true, look::PAD, false, false);
                }
                me.pull_pad(e.position.x.as_f32(), cx);
            }),
        );
        let word = line(format!("左右 {}px", l.pad)).font_weight(FontWeight::BOLD).text_color(hex(pal::H_INPUT));
        Row::new(div().flex().items_center().gap(u(12.))).sideways().child(track, Some("llCellPad".into())).child(word, None).done()
    }

    /// 見本: 同じ幅の列に、同じ字を ふつう と いま で。
    fn samples(vm: &Vm) -> Div {
        let one = |word: &'static str, l: Look, now: bool| {
            let t = div().text_size(u(13.5)).child(vm.sample.clone());
            let t = match l.over {
                Over::Ellipsis => t.min_w_0().overflow_hidden().text_ellipsis().whitespace_nowrap(),
                Over::Clip => t.flex_none().whitespace_nowrap(),
                Over::Wrap => t.min_w_0().line_height(u(look::WRAP_LH)),
            };
            let edge = if now { pal::H_INPUT } else { pal::LINE };
            let cell = div().flex().w(u(SAMPLE_W)).px(u(f32::from(l.pad))).py(u(l.row_pad())).rounded(u(3.)).border_1().overflow_hidden();
            let cell = cell.border_color(hex(edge)).bg(hex(pal::SURFACE)).child(t);
            let word = line(word).text_size(u(11.5)).text_color(hex(if now { pal::H_INPUT } else { pal::MUTED }));
            div().flex().flex_col().gap(u(2.)).child(word.when(now, |d| d.font_weight(FontWeight::EXTRA_BOLD))).child(cell)
        };
        let plain = one("ふつう", Look::default(), false);
        let go = div().pt(u(22.)).font_weight(FontWeight::EXTRA_BOLD).text_color(hex(pal::H_INPUT)).child("→");
        div().flex().items_start().gap(u(8.)).child(plain).child(go).child(one("いま", vm.look, true))
    }

    /// ロット番号の横の虫眼鏡を出す・出さない。
    fn set_lens(&mut self, on: bool, cx: &mut Cx) {
        let (k, v) = lens::keep(&self.ui_state, on);
        memo::set(cx, &mut self.ui_state, k, &v);
        self.cols.clear();
        cx.notify();
    }

    fn lens_seg(&self, cx: &mut Cx) -> Div {
        let now = lens::on(&self.ui_state);
        let mut d = Row::new(div().flex().items_center()).sideways();
        for (i, (word, on)) in [("出す", true), ("出さない", false)].into_iter().enumerate() {
            let id = probe::id("vm-lens", Some(if on { "1" } else { "0" }));
            let b = seg_part((i, 2), on == now).child(line(word)).id(id.clone());
            let pick = cx.listener(move |me, _, _, cx| {
                if let Some(p) = &mut me.look_pop {
                    (p.row, p.keys, p.fresh) = (look::LENS, false, false);
                }
                me.set_lens(on, cx);
            });
            d = d.child(b.on_click(pick), Some(id));
        }
        let small = line("押すと LotDsp でそのロットを開くだけ").ml(u(10.)).text_size(u(11.5)).text_color(hex(pal::MUTED));
        d.child(small, None).done()
    }

    /// 左に固定する列: 先頭の列の札を並べ、押した列までを固定する（固定できない 5 列目からは出さない）。
    fn holds(&self, vm: &Vm, cx: &mut Cx) -> Div {
        let shape = || div().flex().items_center().h(u(28.)).max_w(u(92.)).px(u(7.)).rounded(u(4.)).border_1().text_size(u(12.));
        let mut d = Row::new(div().flex().flex_wrap().gap(u(3.)));
        let none = ("しない".to_string(), vm.look.freeze == 0, true);
        for (i, (word, on, _)) in std::iter::once(&none).chain(vm.heads.iter().filter(|h| h.2)).enumerate() {
            let last = *on && i == vm.look.freeze;
            let b = shape().child(line(word.clone()).min_w_0().overflow_hidden().text_ellipsis());
            let b = if *on {
                b.bg(hex(HELD)).border_color(hex(pal::H_INPUT)).text_color(hex(pal::H_INPUT)).font_weight(FontWeight::BOLD)
            } else {
                b.bg(hex(pal::SURFACE)).border_color(hex(pal::LINE)).hover(|s| s.border_color(hex(pal::H_INPUT)))
            };
            // 固定の右の端は太い線（どこまで留まるか）
            let b = b.when(last && i > 0, |b| b.border_r_4());
            let tip = if i == 0 {
                "固定しません".to_string()
            } else {
                format!("先頭から「{word}」まで（{i} 列）を、横に動かしても左に残します")
            };
            let id = probe::id("vm-fz", Some(&i.to_string()));
            let b = b.cursor_pointer().id(id.clone()).tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx));
            d = d.child(
                b.on_click(cx.listener(move |me, _, _, cx| me.pick_look(look::HOLD, Look { freeze: i, ..me.look() }, cx))),
                Some(id),
            );
        }
        d.done()
    }

    /// 大きさ: − いまの % ＋（% を押すと 100% へ）と、1 回で動く幅。
    fn sizes(&self, cx: &mut Cx) -> Div {
        let (now, tick) = (look::size(&self.ui_state, &self.src.id), look::tick(&self.ui_state));
        let mut d = Row::new(div().flex().items_center().gap(u(6.))).sideways();
        for (k, by) in [("down", -1), ("reset", 0), ("up", 1)] {
            let word = match by {
                0 if now == 100 => "100%".into(),
                0 => format!("↺ {now}%"),
                -1 => "−".into(),
                _ => "＋".into(),
            };
            let off = if by == 0 { now == 100 } else { look::fit_size(now + by * tick, tick) == now };
            let b = ghost_btn(word).id(k).h(u(26.)).justify_center().font_weight(FontWeight::BOLD);
            let b = b.w(u(if by == 0 { 64. } else { 30. })).px(u(0.));
            let b = if by == 0 && now != 100 { b.bg(hex(pal::ACCENT)).text_color(hex(pal::ACCENT_INK)) } else { b };
            let b = b.when(off && by != 0, |b| b.opacity(0.4)).when(!off, |b| {
                b.cursor_pointer().on_click(cx.listener(move |me, _, _, cx| {
                    if let Some(p) = &mut me.look_pop {
                        (p.row, p.keys, p.fresh) = (look::SIZE, false, false);
                    }
                    if by == 0 {
                        me.set_size(100, cx)
                    } else {
                        me.step_size(by, cx)
                    }
                }))
            });
            let b = b.when(by == 0 && !off, |b| b.tooltip(|w, cx| Tooltip::new("押すと 100% に戻ります").build(w, cx)));
            d = d.child(b, Some(probe::id("vm-size", Some(k))));
        }
        d = d.child(line("1 回で").ml(u(4.)).text_size(u(12.)).text_color(hex(pal::MUTED)), None);
        let n = look::TICKS.len();
        let mut steps = Row::new(div().flex()).sideways();
        for (i, t) in look::TICKS.into_iter().enumerate() {
            let id = probe::id("vm-tick", Some(&t.to_string()));
            let b = seg_part((i, n), t == tick).child(line(format!("{t}%"))).id(id.clone());
            let pick = cx.listener(move |me, _, _, cx| {
                let (k, v) = look::keep_tick(t);
                memo::set(cx, &mut me.ui_state, k, &v);
                me.set_size(look::size(&me.ui_state, &me.src.id), cx);
                cx.notify();
            });
            steps = steps.child(b.on_click(pick), Some(id));
        }
        d.child(steps.done(), None).done()
    }

    pub(super) fn look_box(&self, cx: &mut Cx) -> Option<Div> {
        let vm = self.look_vm()?;
        let l = vm.look;
        // 「表の見せ方」のボタンの上の押下は、ボタンの側（開く／閉じる）に任せる
        let close = cx.listener(|me, e: &MouseDownEvent, _, cx| {
            let btn = cx.try_global::<Probes>().and_then(|p| p.0.get("llViewBtn").copied());
            if !btn.is_some_and(|b| b.contains(&e.position)) {
                me.look_pop = None;
                cx.notify();
            }
        });
        let focus = self.look_pop.as_ref().filter(|p| p.keys).map(|p| p.row);
        let row = |at: usize, word: &'static str, small: &str, body: Div| {
            let mut name = div().flex_none().w(u(104.)).child(line(word).text_color(hex(pal::H_META)).font_weight(FontWeight::BOLD));
            if !small.is_empty() {
                name = name.child(line(small.to_string()).text_size(u(11.5)).text_color(hex(pal::MUTED)));
            }
            let ring = div()
                .absolute()
                .left(u(-6.))
                .right(u(-6.))
                .top(u(2.))
                .bottom(u(2.))
                .rounded(u(6.))
                .border_2()
                .border_color(hex(pal::ACCENT));
            let d = div().relative().flex().items_center().gap(u(10.)).py(u(7.)).border_t_1().border_color(hex(pal::LINE_SOFT));
            d.child(name).child(body).children((focus == Some(at)).then_some(ring))
        };
        let packs = look::PACKS.iter().map(|p| (p.0, "")).collect();
        let packs =
            self.seg(("vm-pack", look::PACK), packs, vm.pack, |l, i| Look { pad: look::PACKS[i].1, over: look::PACKS[i].2, ..l }, cx);
        let gaps = look::GAPS.iter().zip(["1", "2", "3", "4", "5"]).map(|(g, id)| (g.0, id)).collect();
        let gaps = self.seg(("vm-gap", look::GAP), gaps, Some(l.gap), |l, i| Look { gap: i, ..l }, cx);
        let overs = Over::ALL.iter().map(|o| (o.2, o.1)).collect();
        let on = Over::ALL.iter().position(|o| o.0 == l.over);
        let overs = self.seg(("vm-ov", look::OVER), overs, on, |l, i| Look { over: Over::ALL[i].0, ..l }, cx);
        // 窓が狭いと、送れる列を残すために、選んだ数より少なく留める
        let still = self.still();
        let held =
            if still < l.freeze.min(self.cols.len()) { format!("いまの幅では {still} 列") } else { "押した列まで".into() };
        let title = line("表の見せ方").font_weight(FontWeight::EXTRA_BOLD);
        let head = Row::new(div().flex().items_center().h(u(26.)).mb(u(6.))).sideways();
        let hint = line("↑↓ と ← → でも選べます").ml(u(10.)).text_size(u(11.5)).text_color(hex(pal::MUTED));
        let mut head = head.child(title, None).child(hint, None).child(div().flex_1(), None);
        if l != Look::default() {
            let back = link_btn("ふつうに戻す").px(u(4.)).rounded(u(4.)).border_2();
            let back = back.border_color(if focus == Some(look::BACK) { hex(pal::ACCENT) } else { hex(pal::SURFACE) });
            let back = back.id("vm-reset").on_click(cx.listener(|me, _, _, cx| me.pick_look(look::PACK, Look::default(), cx)));
            head = head.child(back, Some("vmReset".into()));
        }
        let body = div()
            .w(u(500.))
            .px(u(14.))
            .pt(u(8.))
            .pb(u(8.))
            .bg(hex(pal::SURFACE))
            .border_1()
            .border_color(hex(pal::POP_LINE))
            .rounded(u(10.))
            .shadow(vec![drop_shadow(0., 18., 44., alpha(0x0c2230, 0.22))])
            .text_size(u(13.))
            .text_color(hex(pal::INK))
            .child(head.done())
            .child(row(look::PACK, "詰め具合", if vm.pack.is_some() { "まとめて決める" } else { "自分で直した形" }, packs))
            .child(row(look::PAD, "セルの余白", "", self.pad_track(l, cx)))
            .child(row(look::OVER, "入り切らない字", "", overs))
            .child(row(look::GAP, "行間", "", gaps))
            .child(row(usize::MAX, "見本", "同じ幅の列", Self::samples(&vm)))
            .child(row(look::HOLD, "左に固定", &held, self.holds(&vm, cx)))
            .child(row(look::SIZE, "大きさ", "この一覧だけ", self.sizes(cx)))
            .child(row(look::LENS, "虫眼鏡", "番号の横", self.lens_seg(cx)))
            .id("ll-viewmenu")
            .occlude()
            .on_mouse_down_out(close);
        let body = div().child(body).children(self.look_pop.as_ref().is_some_and(|p| p.grab).then(|| {
            let (a, b) = (cx.entity(), cx.entity());
            let up = move |me: &mut Self, cx: &mut Cx| {
                if let Some(p) = &mut me.look_pop {
                    p.grab = false;
                }
                cx.notify();
            };
            listen(
                move |x, _, held, _, cx| a.update(cx, |me, cx| if held { me.pull_pad(x, cx) } else { up(me, cx) }),
                move |_, cx| b.update(cx, up),
            )
        }));
        // ボタンの右下に、右の端をそろえて
        let at = anchored().position_mode(gpui::AnchoredPositionMode::Local).anchor(gpui::Anchor::TopRight);
        let at = deferred(at.snap_to_window_with_margin(px(8.)).child(body)).with_priority(2);
        Some(div().absolute().right_0().bottom(u(-4.)).size_0().child(at))
    }
}

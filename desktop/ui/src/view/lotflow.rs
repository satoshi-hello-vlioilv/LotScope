//! ロットの流れの図（段 G2c-4h。今の画面の DashOps.lotgantt）。置き場と字は model::lotflow が決め、ここは描くだけ。
//!
//! 棒と糸は数が多いので 1 枚の canvas にまとめて描き、字と押せる物だけを要素にする。縦に送る図では、見えている所だけを描く。

use super::dash::Area;
use super::gantt::{paint_stripes, vline};
use super::look::{polyline, Ink};
use super::panel::{note, Hit, Nums, HALO};
use crate::model::gantt::At;
use crate::model::lotflow::face::{Button, Which};
use crate::model::lotflow::foot::{short_name, shown_text, Foot, Picked, GAP, HINT, LEGEND_GAP, OVER, OVER_MARK};
use crate::model::lotflow::pick::Press;
use crate::model::lotflow::steps::SPLIT;
use crate::model::lotflow::LT_COLORS;
use crate::model::lotflow::{
    rest, Act, FitNote, Flow, Item, Key, Lane, Lot, Role, Rule, CUE, CURVE, FOOT_ROW, KEY_ROW, REST_ROW, SWATCH_GAP, TINY,
};
use crate::probe::{self, Row};
use crate::theme::{pal, u};
use crate::widgets::{alpha, hex, rect, text_at, Align};
use gpui::prelude::*;
use gpui::{canvas, div, point, px, size, Bounds, ContentMask, Div, FontWeight, Hsla, PathBuilder, Pixels, ScrollHandle, Window};
use std::collections::HashSet;

/// 1 行おきのレーンの地・経過時間の目盛りの線・印と糸の灰（昼と夜）
const ALT: (u32, u32) = (0xf4f6f7, 0x243040);
const GRID: (u32, u32) = (0xe3e7e9, 0x3a4756);
const GRAY: (u32, u32) = (0x5a6f77, 0x9fb0bd);
const DAY: u32 = 0x5f6f76;
const NOW: (u32, u32) = (0xc9564a, 0xa3322a);
/// 待ちの糸の太さ（ふつう・触れた／選んだロット）と、ほかのロットを薄める濃さ
const THREAD: (f32, f32) = (1.4, 2.4);
const FADE: f32 = 0.18;
/// 何本も選んだとき、表に出している 1 本のほかの糸の太さと濃さ
const MATE: (f32, f32) = (1.6, 0.5);
/// 長い待ち（図の幅の 1/4 より長い）の糸の濃さの割合
const LONG: f32 = 0.55;
/// 細い棒の数の札の高さ
const CHIP: f32 = 11.;
/// 注意の地（--warn-soft）
const WARN_SOFT: u32 = 0xfff1d6;
fn by(ink: Ink, (day, night): (u32, u32)) -> Hsla {
    hex(if ink.night() { night } else { day })
}

fn text_color(r: Role, ink: Ink) -> Hsla {
    hex(match r {
        Role::Tick
        | Role::Head
        | Role::HeadSub
        | Role::LowNote
        | Role::Arrow
        | Role::Conc
        | Role::Hint
        | Role::Wait
        | Role::WaitTight
        | Role::Band => ink.muted,
        Role::Now if ink.night() => 0xf0a199,
        Role::Now => NOW.1,
        Role::Count | Role::CountChip => pal::ON_FILL,
        _ => ink.ink,
    })
}

/// 字 1 つ（縁取りの要る字は地の色で縁取る）
fn words(it: &Item, dy: f32, ink: Ink) -> Vec<Div> {
    let Item::Text { x, y, at, role, text, color } = it else { return vec![] };
    let (fs, bold) = role.font();
    let al = match at {
        At::Start => Align::Start,
        At::Middle => Align::Middle,
        At::End => Align::End,
    };
    // 細い棒の中の数は、字の下が棒の際に触れないように少し上げる
    let dy = if matches!(role, Role::CountOut | Role::CountChip) { dy - 0.6 } else { dy };
    let put = |t: &str, ox: f32, oy: f32, z: f32| {
        text_at(t.to_string(), x + ox, y + dy + oy, z, 900., al).when(bold, |d| d.font_weight(FontWeight::BOLD))
    };
    let one = |ox: f32, oy: f32| div().child(put(text, ox, oy, fs));
    let c = color.filter(|_| !ink.night()).map(hex).unwrap_or(text_color(*role, ink));
    let halo = matches!(role, Role::Label | Role::CountOut);
    // 棒の外の数は隣の段の棒に近いので、縁は左右だけ（上下にも付けると、下の棒の際を欠く）
    let flat = *role == Role::CountOut;
    let mut out: Vec<Div> = if halo {
        HALO.iter().filter(|(_, b)| !flat || *b == 0.).map(|(a, b)| one(*a, *b).text_color(hex(ink.surface))).collect()
    } else {
        vec![]
    };
    out.push(one(0., 0.).text_color(c));
    out
}

/// 線 1 本
fn rule(it: &Item, dy: f32, ink: Ink) -> Vec<Div> {
    let Item::Line { p: [x0, y0, x1, y1], kind } = it else { return vec![] };
    let (y0, y1) = (y0 + dy, y1 + dy);
    match kind {
        Rule::Grid => vline(*x0, (y0, y1), 1., (0., 0.), by(ink, GRID)),
        Rule::Day => vline(*x0, (y0, y1), 1., (3., 2.), hex(DAY)),
        Rule::Now => vline(*x0, (y0, y1), 1.4, (4., 3.), hex(NOW.0)),
        Rule::BandKey => vec![rect(x0 - 0.75, y0, 1.5, y1 - y0, hex(ink.muted)).opacity(0.55).rounded(u(1.))],
        Rule::Band => {
            let mut x = *x0;
            let mut out = vec![];
            while x < *x1 {
                out.push(rect(x, y0 - 0.5, 3_f32.min(x1 - x), 1., hex(ink.line)));
                x += 6.;
            }
            out
        }
    }
}

/// ひし形
fn rhomb(path: &mut PathBuilder, at: impl Fn(f32, f32) -> gpui::Point<Pixels>, (x, y, r): (f32, f32, f32)) {
    path.move_to(at(x, y - r));
    path.line_to(at(x + r, y));
    path.line_to(at(x, y + r));
    path.line_to(at(x - r, y));
    path.close();
}

/// ロットを触れた・選んだ間の濃さ（そのロットは 1・ほかは薄く）
fn fade(t: &Flow) -> impl Fn(&Lot) -> f32 {
    let any = t.lots.iter().any(|l| l.on || l.hot);
    move |l| if any && !(l.on || l.hot) { FADE } else { 1. }
}

/// 棒と糸（見えている所だけ。描く範囲は左の名前の欄と右の欄に掛からないように切る）
fn beads(t: &Flow, dy: f32, ink: Ink, panel: &str) -> impl IntoElement {
    let (w0, clip) = (t.w, (t.lw, t.lw + t.tw));
    let (surface, gray) = (hex(ink.surface), by(ink, GRAY));
    let (dense, thread, long) = (if t.dense { 0.6 } else { 1. }, t.thread, t.tw / 4.);
    let warn = hex(if ink.night() { pal::AMBER_LINE } else { pal::WARN_INK });
    let line = hex(ink.ink);
    let of = fade(t);
    let shapes = |up: bool| {
        let of = &of;
        let lots = t.lots.iter().filter(move |l| (l.on || l.hot) == up);
        lots.flat_map(move |l| {
            l.items.iter().filter(|i| !matches!(i, Item::Text { .. })).map(move |i| (i, of(l), (l.on || l.hot, l.lead || l.hot)))
        })
    };
    // 薄めるロット → 触れた・選んだロットの順に重ねる。終了の記録なしの印（◇）と数の札は、それぞれのどの棒よりも手前に
    // （後のロットの棒に欠かれて、印や札と分からなかった）
    let mut items: Vec<(Item, f32, (bool, bool))> = vec![];
    for up in [false, true] {
        let (front, rest): (Vec<_>, Vec<_>) =
            shapes(up).partition(|(i, ..)| matches!(i, Item::Open { .. } | Item::Chip { .. } | Item::Own { .. } | Item::Wait { .. }));
        items.extend(rest.into_iter().chain(front).map(|(i, f, up)| (i.clone(), f, up)));
    }
    canvas(probe_beads(t, dy, panel), move |b: Bounds<Pixels>, _, window: &mut Window, _| {
        let (k, dot) = (f32::from(b.size.width) / w0, window.scale_factor());
        let at = |x: f32, y: f32| point(b.origin.x + px(x * k), b.origin.y + px((y + dy) * k));
        let area = Bounds::new(point(at(clip.0, 0.).x, b.origin.y), size(px((clip.1 - clip.0) * k), b.size.height));
        let seen = window.content_mask().bounds.intersect(&area);
        // 見えていない高さの物は、形も作らない
        let off = |y0: f32, y1: f32| at(0., y0.max(y1) + 12.).y < seen.top() || at(0., y0.min(y1) - 12.).y > seen.bottom();
        // 端を画素に丸める（棒と札で同じ決まり。札が隣の棒とのすき間を埋めない）
        let snap = |v: f32| (v * dot).round() / dot;
        window.with_content_mask(Some(ContentMask { bounds: area }), |window| {
            for (it, faint, up) in &items {
                // lead … 触れたロットと、表に出している 1 本（何本も選んだときの、ほかの選んだロットと分ける）
                let (faint, (up, lead)) = (*faint, *up);
                let surface = surface.opacity(faint);
                match it {
                    Item::Thread { p: [x0, y0, x1, y1], curve, color } if !off(*y0, *y1) => {
                        let mut path = PathBuilder::stroke(px(if lead {
                            THREAD.1
                        } else if up {
                            MATE.0
                        } else {
                            THREAD.0
                        } * k));
                        path.move_to(at(*x0, *y0));
                        if *curve {
                            let dx = ((x1 - x0) / 2.).max(CURVE);
                            path.cubic_bezier_to(at(*x1, *y1), at(x0 + dx, *y0), at(x1 - dx, *y1));
                        } else {
                            path.line_to(at(*x1, *y1));
                        }
                        if let Ok(path) = path.build() {
                            // 長い待ちの糸は、図を斜めに横切って重なるので、さらに淡く
                            let quiet = if x1.min(clip.1) - x0 > long { thread * LONG } else { thread };
                            window.paint_path(
                                path,
                                if up { alpha(*color, if lead { 1. } else { MATE.1 }) } else { gray.opacity(quiet * faint) },
                            );
                        }
                    }
                    Item::Bead { x, y, w, h, r, color, run } if !off(*y, y + h) => {
                        // 高さは先に画素へ丸めて全部そろえ、置き場は後から丸める（端ごとに丸めると、同じ太さの棒が 3px と 4px に分かれた）
                        // 横は両端を画素に丸め、左右に 1 画素の縁を必ず残す（端が画素の途中だと、隣の棒とくっついて 1 本の長い棒に見えた）
                        let one = 1. / dot;
                        let x0 = snap(f32::from(at(*x, 0.).x));
                        let wide = (snap(f32::from(at(x + w, 0.).x)) - x0 - one).max(one);
                        // 角の丸みは幅に合わせて変える（決まった幅で切り替えると、丸い棒と四角い棒が同じ段に混ざる）
                        let round = |r: f32| px((r * k).min(wide / 4.));
                        let q = |e: f32, side: f32| {
                            let tall = snap((h - 2. * e) * k).max(one);
                            let top = snap(f32::from(at(0., y + h / 2.).y) - tall / 2.);
                            Bounds::new(point(px(x0 - side), px(top)), size(px(wide + 2. * side), px(tall)))
                        };
                        // 白い縁は、棒の際の外と内に半分ずつ（今の画面の stroke と同じ太さ。まとめた帯は 1.2・広げた段は 0.6）
                        let e = if *r <= 2. { 0.6_f32 } else { 0.3 }.min(w / 4.);
                        window.paint_quad(gpui::fill(q(-e, one), surface).corner_radii(round(r + e)));
                        window.paint_quad(
                            gpui::fill(q(e, 0.), alpha(*color, if up { 1. } else { dense * faint })).corner_radii(round((r - e).max(0.))),
                        );
                        if *run {
                            paint_stripes(q(0., 0.), 7. * k, 1.5 * k, alpha(0xffffff, 0.4 * faint), window);
                        }
                    }
                    Item::Chip { x, y, w, color } if !off(*y, *y) => {
                        let (a, c) = (snap(f32::from(at(*x, 0.).x)), snap(f32::from(at(x + w, 0.).x)));
                        // 字と同じだけ上げる（words）
                        let top = snap(f32::from(at(0., y - 0.6 - 3.8 - CHIP / 2.).y));
                        let (one, tall) = (1. / dot, snap(CHIP * k));
                        let q = |e: f32| Bounds::new(point(px(a), px(top - e)), size(px(c - a), px(tall + 2. * e)));
                        // 上下に 1 画素の縁（段の間隔より背が高いので、隣の段の棒とつながって見えた。左右は自分の棒の上なので付けない）
                        window.paint_quad(gpui::fill(q(one), surface).corner_radii(px(3. * k)));
                        window.paint_quad(gpui::fill(q(0.), alpha(*color, faint)).corner_radii(px(3. * k)));
                    }
                    Item::Open { x, y, r, color } if !off(*y, *y) => {
                        for (r, c) in [(r + 1., alpha(*color, faint)), (r - 1.4, surface)] {
                            let mut path = PathBuilder::fill();
                            rhomb(&mut path, at, (*x, *y, r));
                            if let Ok(path) = path.build() {
                                window.paint_path(path, c);
                            }
                        }
                    }
                    Item::End { x, y, color } if !off(*y, *y) => {
                        let q = Bounds::new(at(x - 1., *y), size(px(2. * k), px(4.5 * k)));
                        window.paint_quad(gpui::fill(q, alpha(*color, faint)));
                    }
                    // 一部が隠れた作業の、本当の始め〜終わりの枠
                    Item::Own { x, y, w, h } if lead && !off(*y, y + h) => {
                        let q = Bounds::new(at(x - 0.8, y - 0.8), size(px((w + 1.6) * k), px((h + 1.6) * k)));
                        let clear = alpha(0, 0.);
                        window.paint_quad(gpui::quad(q, px(2.8 * k), clear, px(1.6 * k), line, gpui::BorderStyle::Solid));
                    }
                    Item::Wait { x, y } if up && !off(*y, *y) => {
                        for (e, c) in [(1.5, surface), (0., warn)] {
                            let mut path = PathBuilder::fill();
                            path.move_to(at(*x, y - 6. - e));
                            path.line_to(at(x + 6. + e, y + 5. + e * 0.7));
                            path.line_to(at(x - 6. - e, y + 5. + e * 0.7));
                            path.close();
                            if let Ok(path) = path.build() {
                                window.paint_path(path, c);
                            }
                        }
                    }
                    _ => {}
                }
            }
        });
    })
    .absolute()
    .inset_0()
}

/// 道具（撮影・突き合わせ）が棒を押せるように、棒の置き場を控える（lg-lot=<パネル>:<何本目のロット>:<何本目の棒>。控えの要らない窓では何もしない）
fn probe_beads(t: &Flow, dy: f32, panel: &str) -> impl FnOnce(Bounds<Pixels>, &mut Window, &mut gpui::App) {
    let at = |(k, l): (usize, &Lot)| -> Vec<(String, [f32; 4])> {
        let beads = l.items.iter().filter_map(|i| if let Item::Bead { x, y, w, h, .. } = i { Some([*x, y + dy, *w, *h]) } else { None });
        beads.enumerate().map(|(i, r)| (format!("lg-lot={panel}:{k}:{i}"), r)).collect()
    };
    let (w, all): (f32, Vec<_>) = (t.w, if probe::deep() { t.lots.iter().enumerate().flat_map(at).collect() } else { vec![] });
    move |b, window, cx| {
        let k = f32::from(b.size.width) / w;
        for (id, r) in all {
            let q = Bounds::new(point(b.origin.x + px(r[0] * k), b.origin.y + px(r[1] * k)), size(px(r[2] * k), px(r[3] * k)));
            probe::put(id, q, window, cx);
        }
    }
}

/// 押せる所（透けた地。指を置くと淡く）
fn press(nums: &mut Nums, row: Row, d: Div, act: Act, name: &str, key: String) -> Row {
    let id = probe::id(name, Some(&key));
    let el = (nums.hook)(d, Hit::Lot(act), &id);
    row.child(el, Some(id))
}

/// レーンの頭（印・押せる名前・右の平均）と、設備ごとの帯
fn lane(l: &Lane, dy: f32, follow: f32, ink: Ink, nums: &mut Nums, mut row: Row) -> Row {
    for it in &l.bands {
        for d in rule(it, dy, ink).into_iter().chain(words(it, dy, ink)) {
            row = row.child(d, None);
        }
    }
    let dy = dy + follow;
    for it in &l.head {
        match it {
            Item::Mark { y, color } => {
                let c = color.map(hex).unwrap_or(by(ink, GRAY));
                row = row.child(rect(6., y + dy, 5., 12., c).rounded(u(1.5)), None);
            }
            Item::Top { x, y, w, h } => {
                let c = if ink.night() { alpha(pal::AMBER_LINE, 0.3) } else { hex(WARN_SOFT) };
                row = row.child(rect(*x, y + dy, *w, *h, c).rounded(u(h / 2.)), None);
            }
            Item::Exp { y, w, lane, open } => {
                let d = rect(12., y + dy, w - 12., 20., alpha(0, 0.)).rounded(u(4.)).hover(|s| s.bg(alpha(pal::MUTED, 0.14)));
                let key = format!("{}:{lane}", nums.panel);
                row = press(nums, row, d, Act::Lane(*lane, !open), "lg-exp", key);
            }
            _ => {
                for d in words(it, dy, ink) {
                    row = row.child(d, None);
                }
            }
        }
    }
    row
}

/// 目盛りの帯（日と時刻・鋳造の字・すべて広げる・右の欄の見出し）
fn band(t: &Flow, ink: Ink, nums: &mut Nums, mut row: Row) -> Row {
    // 目盛りの帯（なぞる所。押すのは図の全体〈lot_area〉が受ける。道具が引けるように置き場だけ控える）
    let bg = if t.zoom.is_some() { by(ink, ALT) } else { alpha(0, 0.) };
    row = row.child(rect(t.lw, 0., t.tw, t.ax - 2., bg), Some(probe::id("lg-plot", Some(nums.panel))));
    for it in &t.head {
        if let Item::Over { x, y, w, on } = it {
            row = row.child(rect(*x, *y, *w, 5., by(ink, if *on { GRAY } else { GRID })).rounded(u(2.5)), None);
        }
        if let Item::ExpAll { y, w, open } = it {
            let d = rect(6., *y, *w, 20., hex(ink.surface)).rounded(u(10.)).border_1().border_color(hex(ink.line));
            let key = nums.panel.to_string();
            row = press(nums, row, d.hover(|s| s.border_color(hex(GRAY.0))), Act::All(!open), "lg-expall", key);
        }
        for d in words(it, 0., ink) {
            row = row.child(d, None);
        }
    }
    if let Some(z) = &t.zoom {
        let d = div().absolute().left(u(t.lw + 2.)).top_0().h(u(18.)).px(u(6.)).flex().items_center().gap(u(8.)).rounded(u(4.));
        let d = d.border_1().border_color(hex(pal::AMBER_LINE)).bg(hex(pal::AMBER_PALE)).text_color(hex(pal::INK)).whitespace_nowrap();
        let back = div().font_weight(FontWeight::EXTRA_BOLD).text_color(hex(pal::AMBER_INK)).child("⟲ 元の範囲");
        let d = d.text_size(u(12.)).font_weight(FontWeight::BOLD).child(format!("拡大中 {z}")).child(back);
        row = press(nums, row, d, Act::Zoom(None), "lg-unzoom", nums.panel.to_string());
    }
    row
}

/// ロットの字（同じ棒の 数 は同じ所に 1 回だけ。重ねると字が太る）と、隠れた作業の印
fn labels(t: &Flow, dy: f32, seen: &dyn Fn(f32) -> bool, ink: Ink, nums: &mut Nums, mut row: Row) -> Row {
    let mut had = HashSet::new();
    let of = fade(t);
    // 触れた・選んだロットの字を先に（同じ棒の数を、薄めた字で取らない）
    let mut lots: Vec<&Lot> = t.lots.iter().rev().collect();
    lots.sort_by_key(|l| !(l.on || l.hot));
    let of = &of;
    // 薄めた字は、触れた・選んだロットの棒の下に隠れる（棒と字は別に描くので、字だけが棒の上に残る）
    let up: Vec<[f32; 4]> = lots
        .iter()
        .filter(|l| l.on || l.hot)
        .flat_map(|l| &l.items)
        .filter_map(|i| if let Item::Bead { x, y, w, h, .. } = i { Some([*x, *y, x + w, y + h]) } else { None })
        .collect();
    let under = |x: f32, y: f32| up.iter().any(|b| x > b[0] - 2. && x - 8. < b[2] && y > b[1] && y - 9. < b[3]);
    for (it, f) in lots.into_iter().flat_map(|l| l.items.iter().map(move |i| (i, of(l)))) {
        if let Item::Text { x, y, text, role, .. } = it {
            // ほかのロットの名は出さない（薄い字が、選んだ糸・▲ と重なる）
            if f < 1. && (*role == Role::Label || under(*x, *y)) {
                continue;
            }
            if seen(*y) && had.insert((x.to_bits(), y.to_bits(), text)) {
                // 棒の中の数は地の色の抜き字なので、薄めた棒の上でもそのまま（棒と一緒に薄めると、地と見分けられず消える）
                let f = match role {
                    Role::Count | Role::CountChip => 1.,
                    // 棒の外の数は、薄めた棒の数と同じくらいに読める濃さまで
                    Role::CountOut => f.max(0.55),
                    _ => f,
                };
                for d in words(it, dy, ink) {
                    row = row.child(d.when(f < 1., |d| d.opacity(f)), None);
                }
            }
        }
    }
    let mut n = 0;
    for it in &t.over {
        if let Item::Hidden { x, y, w, lane } = it {
            n += 1;
            if seen(*y) {
                let d = rect(x - w / 2., y - 12. + dy, *w, 12., alpha(0, 0.));
                let key = format!("{}:{lane}:{n}", nums.panel);
                row = press(nums, row, d, Act::Lane(*lane, true), "lg-cov", key);
            }
        }
        // 選んだ・触れた間は、隠れた作業の印も一緒に薄める
        for d in words(it, dy, ink) {
            row = row.child(d.when(!up.is_empty(), |d| d.opacity(0.45)), None);
        }
    }
    row
}

/// レーンの所（地 → 目盛りの線 → 棒と糸 → 字）。top・view … 見えている所（図の座標）
fn plot(t: &Flow, dy: f32, (top, view): (f32, f32), ink: Ink, nums: &mut Nums) -> Div {
    let seen = |y: f32| y > top - 60. && y < top + view + 60.;
    let mut row = Row::new(div().absolute().inset_0());
    for l in t.lanes.iter().filter(|l| l.alt) {
        row = row.child(rect(0., l.y + dy, t.w, l.h, by(ink, ALT)), None);
    }
    for it in &t.head {
        for d in rule(it, dy, ink) {
            row = row.child(d, None);
        }
    }
    row = row.child(beads(t, dy, ink, nums.panel), None);
    row = labels(t, dy, &seen, ink, nums, row);
    for l in &t.lanes {
        // 背の高いレーンを送っても、いまどの工程かが消えないように、頭がレーンの中を付いて来る
        let follow = if t.view.is_some() { l.cy.max((top + 16.).min(l.y + l.h - 10.)) - l.cy } else { 0. };
        row = lane(l, dy, follow, ink, nums, row);
    }
    row.done()
}

/// 記号の凡例の印
fn key_mark(k: &Key, ink: Ink) -> Option<Div> {
    let gray = by(ink, GRAY);
    let sw = || div().flex_none().relative().w(u(12.)).h(u(9.)).rounded(u(2.)).overflow_hidden();
    Some(match k {
        Key::Word("") => return None,
        Key::Word(t) => div().flex_none().mr(u(4.)).text_size(u(11.)).font_weight(FontWeight::BOLD).text_color(hex(ink.ink)).child(*t),
        Key::Name(t) => {
            div().flex_none().mr(u(4.)).text_size(u(11.)).font_weight(FontWeight::BOLD).text_color(hex(ink.ink)).child(t.clone())
        }
        Key::Bead => sw().border(u(1.5)).border_color(gray).bg(hex(ink.surface)),
        Key::Run => sw().border_1().border_color(gray).child(super::gantt::stripes(12., 9., 5., 2., hex(0xb8c2ca))),
        Key::Top => div().flex_none().w(u(12.)).h(u(9.)).rounded(u(4.5)).border_1().border_color(hex(pal::AMBER_LINE)).bg(hex(WARN_SOFT)),
        Key::End => div().flex_none().w(u(2.)).h(u(8.)).bg(hex(ink.ink)),
        Key::Open => {
            let g = ink.surface;
            let c = canvas(
                |_, _, _| (),
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let k = f32::from(b.size.width) / 12.;
                    let at = |x: f32, y: f32| point(b.origin.x + px(x * k), b.origin.y + px(y * k));
                    for (r, c) in [(6., gray), (3.4, hex(g))] {
                        let mut path = PathBuilder::fill();
                        rhomb(&mut path, at, (6., 6., r));
                        if let Ok(path) = path.build() {
                            window.paint_path(path, c);
                        }
                    }
                },
            );
            div().flex_none().size(u(12.)).child(c.size_full())
        }
        // 図の糸と同じ形
        Key::Thread(curve) => {
            let pts = if *curve {
                // 今の画面の印の曲線（M0 7.5 C6 7.5 6 1.5 12 1.5）を点の並びに
                let f = |t: f32| (18. * t * (1. - t) + 12. * t * t * t, 7.5 - 6. * (3. * t * t - 2. * t * t * t));
                (0..=10).map(|i| f(i as f32 / 10.)).collect()
            } else {
                vec![(0., 4.5), (12., 4.5)]
            };
            div().flex_none().relative().w(u(12.)).h(u(9.)).child(polyline(pts, 1.5, gray.opacity(0.5)))
        }
    })
}

/// 色の凡例（入るだけと「ほか n」）
fn legend(t: &Flow, ink: Ink) -> Div {
    let swatch = |c: &u32| div().flex_none().w(u(12.)).h(u(10.)).rounded(u(2.)).bg(hex(*c));
    let item = |(cs, name): &(Vec<u32>, String)| {
        let marks = div().flex().flex_none().gap(u(SWATCH_GAP)).children(cs.iter().map(swatch));
        let name = if t.foot.brief { short_name(name) } else { name };
        div().flex().flex_none().items_center().gap(u(4.)).child(marks).child(name.to_string())
    };
    let more = t.legend.len() - t.legend_n + t.legend_more;
    let d = div().flex().flex_none().items_center().gap(u(LEGEND_GAP)).font_weight(FontWeight::BOLD).text_color(hex(ink.ink));
    d.children(t.legend[..t.legend_n].iter().map(item)).when(more > 0, |d| {
        d.child(div().flex_none().font_weight(FontWeight::NORMAL).text_color(hex(ink.muted)).child(format!("ほか {more}")))
    })
}

/// 面を開く口の ▾
fn drop_mark(ink: Ink) -> Div {
    div().flex_none().ml(u(4.)).text_size(u(10.)).text_color(hex(ink.muted)).child("▾")
}

/// 下の段から面を開く口
fn open(nums: &mut Nums, row: Row, d: Div, which: Which) -> Row {
    let id = probe::id(which.probe(), Some(nums.panel));
    row.child((nums.hook)(d.hover(|s| s.border_color(hex(GRAY.0))), Hit::LotFace(which), &id), Some(id))
}

/// 「色 〈色分けの名〉 ▾」（この PC で替えている間は青い地と「この PC」の字）
fn color_btn(b: &Button, f: &Foot, ink: Ink) -> Div {
    let over = b.over && !ink.night();
    let (edge, bg) = if over { (pal::INFO_INK, pal::INFO_SOFT) } else { (ink.line, ink.surface) };
    let dots = [LT_COLORS[0], LT_COLORS[2], LT_COLORS[3]].into_iter().enumerate();
    let dots = dots.map(|(i, c)| div().size(u(7.)).rounded(u(999.)).bg(hex(c)).when(i > 0, |d| d.ml(u(-2.))));
    let d = div().flex().flex_none().items_center().gap(u(5.)).h(u(24.)).px(u(8.)).rounded(u(4.)).border_1();
    let d = d.border_color(hex(edge)).bg(hex(bg)).text_color(hex(if over { pal::MUTED } else { ink.muted }));
    let d = d.child(div().flex().flex_none().children(dots)).child("色");
    let name = div().flex_none().font_weight(FontWeight::BOLD).text_color(hex(if over { pal::INK } else { ink.ink }));
    let tag = div().flex_none().px(u(4.)).py(u(1.)).rounded(u(3.)).bg(hex(pal::SURFACE)).text_size(u(11.)).font_weight(FontWeight::BOLD);
    d.when(f.named, |d| d.child(name.child(b.name.clone())))
        .when(b.over, |d| d.child(tag.text_color(hex(pal::INFO_INK)).child(if f.tag { OVER } else { OVER_MARK })))
        .child("▾")
}

/// 選んだロットの札（1 本ならその色の枠に LT まで、何本もなら数と 1 本ずつの札。どちらも × で外す）
fn picked(p: &Picked, ink: Ink, nums: &mut Nums) -> Div {
    let pill = div().flex().items_center().gap(u(6.)).h(u(FOOT_ROW)).pl(u(10.)).rounded(u(999.)).border_1().text_color(hex(ink.ink));
    let bold = |t: String| div().flex_none().font_weight(FontWeight::BOLD).child(t);
    match p {
        Picked::One { color, name, split, lt } => {
            // LT の字から縮める（描いた数を押し出さない）
            let pill = pill.flex_shrink(1.).min_w_0().overflow_hidden().border_color(hex(*color));
            let mut row =
                Row::new(pill).child(div().flex_none().size(u(10.)).rounded(u(2.)).bg(hex(*color)), None).child(bold(name.clone()), None);
            if *split {
                let c = hex(if ink.night() { pal::AMBER_LINE } else { pal::WARN_INK });
                row = row.child(bold(SPLIT.into()).text_color(c), None);
            }
            if !lt.is_empty() {
                row = row.child(crate::widgets::line(lt.clone()), None);
            }
            super::lotsteps::unpick(nums, row, ink, "").done()
        }
        Picked::Set { word, n, mems, more } => {
            let head = if word.is_empty() { format!("{n} ロット") } else { format!("{word} {n} ロット") };
            let mut row = Row::new(pill.flex_none().border_color(hex(ink.ink))).child(bold(head), None);
            for (i, (key, name, on)) in mems.iter().enumerate() {
                let id = probe::id("lg-one", Some(&format!("{}:{i}", nums.panel)));
                let d = div().flex().flex_none().items_center().h(u(20.)).px(u(6.)).rounded(u(3.)).border_1().font_weight(FontWeight::BOLD);
                let (edge, bg) = if *on { (ink.ink, ink.surface) } else { (pal::POP_LINE, pal::SURFACE_4) };
                let bg = if ink.night() { ink.surface } else { bg };
                let d = d.border_color(hex(edge)).bg(hex(bg)).when(*on, |d| d.border_b_2()).child(name.clone());
                let el = (nums.hook)(d.hover(|s| s.border_color(hex(GRAY.0))), Hit::Pick(Press::One(key.clone())), &id);
                row = row.child(el, Some(id));
            }
            if !more.is_empty() {
                let d = div().flex().flex_none().items_center().h(u(20.)).px(u(6.)).rounded(u(4.)).border_1();
                let d = d.border_color(hex(ink.line)).bg(hex(ink.surface)).font_weight(FontWeight::BOLD);
                row = open(nums, row, d.child(format!("＋{}", more.len())).child(drop_mark(ink)), Which::Hid);
            }
            super::lotsteps::unpick(nums, row, ink, "").done()
        }
    }
}

/// 下の段（探す欄・色の凡例・選んだロット・描いた数・前から描く）と、記号の凡例の段
fn foot(t: &Flow, cue: &str, ink: Ink, nums: &mut Nums) -> Div {
    let f = &t.foot;
    let mut row = Row::new(div().flex().flex_none().items_center().gap(u(GAP)).h(u(FOOT_ROW)).overflow_hidden());
    let id = probe::id("lg-find", Some(nums.panel));
    row = row.child((nums.hook)(div(), Hit::LotFind(f.find_w, !f.miss.is_empty()), &id), Some(id));
    row = open(nums, row, color_btn(&t.color, f, ink), Which::Color);
    if t.foot.legend_n > 0 {
        row = row.child(legend(t, ink), None);
    }
    if !f.miss.is_empty() {
        let c = if ink.night() { hex(0xf0a199) } else { hex(pal::DANGER) };
        row = row.child(div().flex_none().font_weight(FontWeight::BOLD).text_color(c).child(f.miss.clone()), None);
    }
    if f.hint {
        row = row.child(div().flex_none().text_color(hex(ink.muted)).child(HINT), None);
    }
    if let Some(p) = &f.pick {
        row = row.child(picked(p, ink, nums), None);
    }
    // 伸びる物の左右の間が二重にならないように、間を 1 つ引く（段の幅の数え方〈foot::foot〉と同じに）
    row = row.child(div().flex_1().ml(u(-GAP)), None);
    if let Some((order, n, all)) = &t.shown {
        let d = div().flex().flex_none().items_center().font_weight(FontWeight::BOLD).text_color(hex(ink.ink));
        let d = d.child(shown_text(order, *n, *all, f.order));
        // 描いていないロットがあれば、その一覧を開く口
        row = if n < all {
            let d = d.h(u(24.)).px(u(6.)).rounded(u(4.)).border_1().border_color(hex(ink.line)).bg(hex(ink.surface));
            open(nums, row, d.child(drop_mark(ink)), Which::Rest)
        } else {
            row.child(d, None)
        };
    }
    let btn = |h: f32, t: &str| {
        let d = div().flex().flex_none().items_center().h(u(h)).border_1().bg(hex(ink.surface)).text_size(u(12.));
        d.child(t.to_string())
    };
    match &t.note {
        Some(FitNote::All(t)) => {
            let b = btn(20., "前から描く").px(u(6.)).rounded(u(3.)).border_color(hex(ink.line)).text_color(hex(ink.ink));
            let key = format!("{}:front", nums.panel);
            let inner = Row::new(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(u(8.))
                    .h(u(24.))
                    .pl(u(10.))
                    .pr(u(4.))
                    .rounded(u(4.))
                    .bg(hex(pal::INFO_SOFT))
                    .text_color(hex(pal::INFO_INK))
                    .font_weight(FontWeight::BOLD),
            )
            .child(div().when(!cue.is_empty(), |d| d.mr(u(8.))).child(cue.to_string()), None)
            .child(div().child(t.clone()), None);
            let b = b.font_weight(FontWeight::NORMAL).hover(|s| s.border_color(hex(pal::INFO_INK)));
            row = row.child(press(nums, inner, b, Act::Front(true), "lg-fit", key).done(), None);
        }
        Some(FitNote::Front) => {
            let b = btn(24., "↕ 全部描く").px(u(8.)).rounded(u(4.)).border_color(hex(pal::INFO_INK));
            let b = b.text_color(hex(pal::INFO_INK)).font_weight(FontWeight::BOLD);
            let key = format!("{}:all", nums.panel);
            row = press(nums, row, b, Act::Front(false), "lg-fit", key);
        }
        None => {}
    }
    let keys =
        t.keys.iter().map(|(k, name)| div().flex().flex_none().items_center().gap(u(4.)).children(key_mark(k, ink)).child(name.clone()));
    let keys = div()
        .flex()
        .flex_none()
        .items_center()
        .gap(u(12.))
        .h(u(KEY_ROW))
        .mt(u(4.))
        .overflow_hidden()
        .text_size(u(11.5))
        .text_color(hex(ink.muted))
        .children(keys);
    let up = t.drawer.as_ref().map_or(0., |d| d.h);
    let foot = div().absolute().left_0().right_0().bottom(u(up)).text_size(u(12.)).whitespace_nowrap().child(row.done());
    foot.when(!t.keys.is_empty(), |d| d.child(keys))
}

/// 送りの棒（右の溝。つまみの長さは見える高さ ÷ 図の高さ）
fn bar(h: f32, all: f32, top: f32, ink: Ink) -> Div {
    let th = (h * h / all).max(24.);
    let y = (h - th) * (top / (all - h).max(1.)).clamp(0., 1.);
    let thumb = div().absolute().left(u(2.)).right(u(2.)).top(u(y)).h(u(th)).rounded(u(4.)).bg(alpha(ink.muted, 0.55));
    div().absolute().right_0().top_0().w(u(10.)).h_full().child(thumb)
}

/// 図と下の段。w … 中身の幅
pub fn flow(t: &Flow, w: f32, ink: Ink, scroll: Option<&(ScrollHandle, ScrollHandle)>, nums: &mut Nums) -> Div {
    if !t.empty.is_empty() {
        return note(&t.empty, ink);
    }
    let drawer = t.drawer.as_ref().map(|d| super::lotsteps::drawer(d, w, scroll.map(|s| &s.1), ink, nums));
    let frame = || div().relative().size_full();
    // 図の全体: 押した所のロットを選び、触れた所の説明を出す
    let area = |body: Div, h: f32, scrolls: bool, nums: &mut Nums| {
        let id = probe::id("lg-area", Some(nums.panel));
        let hot = t.lots.iter().any(|l| l.hot);
        let body = body.absolute().top_0().left_0().w(u(w)).h(u(h)).when(hot, |d| d.cursor_pointer());
        let el = (nums.hook)(body, Hit::LotArea(Area { hits: t.hits.clone(), ax: t.ax, scrolls, range: t.range }), &id);
        Row::new(frame()).child(el, Some(id))
    };
    let Some((view, sc)) = t.view.zip(scroll.map(|s| &s.0)) else {
        let body = div().absolute().top_0().left_0().w(u(t.w)).h(u(t.h)).child(plot(t, 0., (0., t.h), ink, nums));
        let head = band(t, ink, nums, Row::new(div().absolute().inset_0())).done();
        let out = area(div().child(body.child(head)), t.h, false, nums).done();
        return out.when(t.low < 2, |d| d.child(foot(t, "", ink, nums))).children(drawer);
    };
    // 送る箱（目盛りの帯の下）と、上に留める目盛りの帯
    let k = f32::from(u(1.)).max(0.01);
    let all = t.h - t.ax;
    let top = (-f32::from(sc.offset().y) / k).clamp(0., (all - view).max(0.));
    let inner = div().flex_none().relative().w(u(t.w)).h(u(all)).child(plot(t, -t.ax, (top + t.ax, view), ink, nums));
    let sbox = div()
        .id(gpui::SharedString::from(format!("lg-scroll={}", nums.panel)))
        .absolute()
        .left_0()
        .top(u(t.ax))
        .w(u(w))
        .h(u(view))
        .flex()
        .flex_col()
        .overflow_y_scroll()
        .track_scroll(sc)
        .child(inner);
    let head = Row::new(div().absolute().left_0().top_0().w(u(w)).h(u(t.ax)).border_b_1().border_color(hex(ink.line)));
    // いまの線の頭は、目盛りの帯にも続けて出す
    let mut head = band(t, ink, nums, head).done().overflow_hidden();
    for it in &t.head {
        if let Item::Line { p, kind: Rule::Now } = it {
            head = head.children(vline(p[0], (p[1], t.ax), 1.4, (4., 3.), hex(NOW.0)));
        }
    }
    // 続きのレーンの数は、下の段があればそこに、無ければ図の下の端の段に（図の棒の上に札を重ねない）
    let cue = rest(t.lanes.iter().map(|l| (l.y, l.h)), t.ax + top + view, top + view >= all - 2.);
    let pill = t.low == 2 && !cue.is_empty();
    let more = (view >= TINY || pill) && top + view < all - 2.;
    let fade = gpui::linear_gradient(
        180.,
        gpui::linear_color_stop(hex(ink.surface).opacity(0.), 0.),
        gpui::linear_color_stop(hex(ink.surface), 0.7),
    );
    let shade = div().absolute().left_0().top(u(t.ax + view - CUE)).w(u(t.w)).h(u(CUE)).bg(fade);
    let left =
        div().absolute().left_0().top(u(t.ax + view)).w(u(t.w)).h(u(REST_ROW)).flex().items_center().justify_center().when(pill, |d| {
            let c = hex(if ink.night() { ink.ink } else { pal::INFO_INK });
            let tag = div().flex().items_center().h(u(18.)).px(u(8.)).rounded(u(9.)).border_1().border_color(c).bg(hex(ink.surface));
            d.child(tag.text_size(u(12.)).font_weight(FontWeight::BOLD).text_color(c).child(cue.clone()))
        });
    let rail = div().absolute().left(u(t.w)).right_0().top(u(t.ax)).h(u(view)).child(bar(view, all, top, ink));
    area(div().child(sbox).child(head), t.ax + view, true, nums)
        .done()
        .when(more, |d| d.child(shade))
        .when(pill, |d| d.child(left))
        .child(rail)
        .when(t.low < 2, |d| d.child(foot(t, &cue, ink, nums)))
        .children(drawer)
}

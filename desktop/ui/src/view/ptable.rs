//! 表だけの形を描く（model::ptable の Table。今の画面の .pv-table: 濃い灰青の見出し・淡い地の行の見出し・右寄せの数・
//! 小計と総計は地と太さで分ける）。置き場と大きさは決まっているので並べるだけ。夜の枠は地に字の色を少し混ぜた色にする
//! （dashboard.css の .is-frame-night .pv-table と同じ割合）。

use super::look::Ink;
use super::panel::Nums;
use super::table::press_look;
use crate::model::ptable::{Head, HeadKind, Kind, Row, Table, MEAS_FS, SMALL_FS};
use crate::probe::Row as Probe;
use crate::theme::{dash as dc, pal, tbl, u};
use crate::widgets::{alpha, hex};
use gpui::prelude::*;
use gpui::{div, AnyElement, Div, FontWeight};

/// 地の色（行の見出し・小計の列・総計の列・小計の行・その他の行・総計の行）と線。
struct Skin {
    head: u32,
    name: u32,
    stc: u32,
    gtc: u32,
    sub: u32,
    other: u32,
    grand: u32,
    line: u32,
    rule: u32,
    other_ink: u32,
}

/// 地 a に字の色 b を t だけ混ぜる（CSS の color-mix(in srgb)）。
fn mix(a: u32, b: u32, t: f32) -> u32 {
    [16, 8, 0].iter().fold(0, |acc, sh| {
        let (x, y) = (((a >> sh) & 255) as f32, ((b >> sh) & 255) as f32);
        acc | (((x + (y - x) * t).round() as u32) << sh)
    })
}

fn skin(ink: Ink) -> Skin {
    if ink.surface == pal::SURFACE {
        return Skin {
            head: pal::H_META,
            name: pal::SURFACE_2,
            stc: tbl::STC,
            gtc: tbl::GTC,
            sub: tbl::SUB,
            other: tbl::STC,
            grand: tbl::GRAND,
            line: pal::LINE_SOFT,
            rule: tbl::RULE,
            other_ink: tbl::OTHER_INK,
        };
    }
    let m = |t: f32| mix(ink.surface, ink.ink, t);
    Skin {
        head: m(0.22),
        name: m(0.07),
        stc: m(0.07),
        gtc: m(0.12),
        sub: m(0.1),
        other: m(0.05),
        grand: m(0.18),
        line: m(0.14),
        rule: m(0.4),
        other_ink: ink.muted,
    }
}

/// 隣へ重ねる幅: 置き場の端数の丸めで、隣との間に地の色の細い線が出ないように、後に描く隣の下へ 1px 重ねる（右の余白も同じだけ足す）。
const LAP: f32 = 1.;

fn head(h: &Head, t: &Table, k: &Skin) -> Div {
    let bg = match h.kind {
        HeadKind::Corner => tbl::CORNER,
        HeadKind::Col => k.head,
        HeadKind::Meas => tbl::MEAS,
        HeadKind::Sub | HeadKind::Grand => tbl::TOTAL,
    };
    let fs = if h.kind == HeadKind::Meas { MEAS_FS } else { t.fs };
    let d = div()
        .absolute()
        .left(u(h.x))
        .top(u(h.y))
        .w(u(h.w + LAP))
        .h(u(h.h))
        .px(u(t.ph))
        .flex()
        .flex_col()
        .justify_center()
        .overflow_hidden()
        .whitespace_nowrap()
        .bg(hex(bg))
        .border_b_1()
        .border_color(alpha(pal::ON_FILL, 0.18))
        .text_color(hex(pal::ON_FILL))
        .text_size(u(fs))
        .line_height(u(fs * 1.4))
        .font_weight(FontWeight::BOLD);
    // 1 列の見出しは、下の数と同じ寄せ（広い列で見出しと数が離れない）
    let d = match (h.kind, h.one, t.align.as_str()) {
        (HeadKind::Corner, ..) | (_, true, "left") => d.items_start(),
        (_, false, _) | (_, true, "center") => d.items_center(),
        _ => d.items_end().pr(u(t.ph + LAP)),
    };
    let d = h.text.lines().fold(d, |d, l| d.child(div().flex_none().child(l.to_string())));
    if h.small.is_empty() {
        return d;
    }
    d.child(
        div()
            .flex_none()
            .text_size(u(SMALL_FS))
            .line_height(u(SMALL_FS * 1.4))
            .font_weight(FontWeight::NORMAL)
            .text_color(alpha(pal::ON_FILL, 0.8))
            .child(h.small.clone()),
    )
}

/// 見出しの右の境（全部の見出しの後に描く: 隣の見出しの地が、端数の置き場で境を隠さない）。
fn head_edge(h: &Head) -> Div {
    div().absolute().left(u(h.x + h.w - 1.)).top(u(h.y)).w(u(1.)).h(u(h.h)).bg(alpha(pal::ON_FILL, 0.18))
}

fn row(r: &Row, t: &Table, k: &Skin, ink: Ink, nums: &mut Nums) -> Div {
    let (bg, bold) = match r.kind {
        Kind::Sub => (Some(k.sub), true),
        Kind::Grand => (Some(k.grand), true),
        Kind::Other => (Some(k.other), false),
        _ => (None, false),
    };
    let fg = if r.kind == Kind::Other { k.other_ink } else { ink.ink };
    // 総計の上の線 2px・その他の上の線 1px（行の高さに入っている）
    let ruled = |d: Div| match r.kind {
        Kind::Grand => d.border_t_2().border_color(hex(k.rule)),
        Kind::Other => d.border_t_1().border_dashed().border_color(hex(k.rule)),
        _ => d,
    };
    // 置き場は見出しと同じ数え方（左からの位置）で決める: 幅を並べるだけだと、端数の丸めが積もって見出しの境とずれる
    let mut x = 0.;
    let mut base = |w: f32| {
        let d = div()
            .absolute()
            .left(u(x))
            .top_0()
            .h_full()
            .w(u(w + LAP))
            .flex()
            .items_center()
            .pl(u(t.ph))
            .pr(u(t.ph + LAP))
            .overflow_hidden()
            .whitespace_nowrap();
        x += w;
        d
    };
    let mut out = Probe::new(ruled(div().relative().flex_none().w_full().overflow_hidden().h(u(r.h)).text_color(hex(fg))));
    let mut row_name = String::new();
    for n in &r.names {
        if !n.text.is_empty() {
            row_name = n.text.replace('\n', " ");
        }
        // 下の線は、縦にまとめた見出しの終わりの行だけ（枠は 1 色なので、線は中に敷く）
        let cell = base(n.w).bg(hex(bg.unwrap_or(k.name))).font_weight(FontWeight::BOLD);
        let text = n.text.lines().fold(div().flex().flex_col().items_start(), |d, l| d.child(l.to_string()));
        let cell = cell.child(text);
        let cell = if n.end { cell.child(div().absolute().left_0().right_0().bottom_0().h(u(1.)).bg(hex(k.line))) } else { cell };
        // 右の線は見出しの境（head_edge）と同じ所に（セルの枠にすると、重ねた隣のセルの地に隠れ、見出しの境ともずれた）
        let cell = cell.child(div().absolute().left(u(n.w - 1.)).top_0().bottom_0().w(u(1.)).bg(hex(k.line)));
        out = out.child(cell, None);
    }
    for (c, (w, kind)) in r.cells.iter().zip(&t.cols) {
        let tint = bg.or(match kind {
            Kind::Grand => Some(k.gtc),
            Kind::Sub => Some(k.stc),
            _ => None,
        });
        let bold = (bold || *kind == Kind::Grand) && !(t.plain && r.kind == Kind::Data);
        let cell = base(*w).border_b_1().border_color(hex(k.line));
        let cell = match t.align.as_str() {
            "left" => cell.justify_start(),
            "center" => cell.justify_center(),
            _ => cell.justify_end(),
        };
        let cell = if let Some(b) = tint { cell.bg(hex(b)) } else { cell };
        let cell = if bold { cell.font_weight(FontWeight::BOLD) } else { cell };
        let cell = match c.color.or(t.ncolor.filter(|_| r.kind != Kind::Other)) {
            Some(v) => cell.text_color(hex(v)),
            None => cell,
        };
        let cell = cell.child(c.text.clone());
        out = match &c.dr {
            Some(key) => {
                let (el, id) = nums.wrap(press_look(cell), key.clone(), c.text.clone(), row_name.clone());
                out.child(el, Some(id))
            }
            None => out.child(cell, None),
        };
    }
    out.done()
}

pub fn render(t: &Table, ink: Ink, nums: &mut Nums) -> AnyElement {
    let k = skin(ink);
    // 表の右の端には境を引かない（端の丸めで縁の少し内側に残り、二重の縁に見えた）
    let right = t.heads.iter().map(|h| h.x + h.w).fold(0., f32::max);
    let heads = t.heads.iter().fold(div().relative().flex_none().w_full().h(u(t.head_h)).overflow_hidden(), |d, h| d.child(head(h, t, &k)));
    let heads = t.heads.iter().filter(|h| h.x + h.w < right - 1.).fold(heads, |d, h| d.child(head_edge(h)));
    let body = div().flex().flex_col().bg(hex(ink.surface)).text_size(u(t.fs)).line_height(u(t.fs * 1.4));
    let body = t.rows.iter().fold(body.child(heads), |d, r| d.child(row(r, t, &k, ink, nums)));
    if t.rows.is_empty() {
        return div()
            .text_size(u(12.))
            .line_height(u(16.8))
            .text_color(hex(if ink.surface == pal::SURFACE { dc::NOTE_INK } else { ink.muted }))
            .child(t.empty)
            .into_any_element();
    }
    body.into_any_element()
}

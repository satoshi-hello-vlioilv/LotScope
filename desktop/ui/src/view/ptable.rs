//! 表だけの形を描く（model::ptable の Table。今の画面の .pv-table: 濃い灰青の見出し・淡い地の行の見出し・右寄せの数・
//! 小計と総計は地と太さで分ける）。置き場と大きさは決まっているので並べるだけ。夜の枠は地に字の色を少し混ぜた色にする
//! （dashboard.css の .is-frame-night .pv-table と同じ割合）。

use super::look::Ink;
use super::panel::{Hit, Nums};
use super::table::press_look;
use crate::model::ptable::{cell_at, Cell, Head, HeadKind, Kind, Name, Row, Sheet, Table, BLANK, MEAS_FS, SMALL_FS};
use crate::probe::Row as Probe;
use crate::theme::{dash as dc, pal, tbl, u};
use crate::widgets::{alpha, hex, text_w};
use gpui::prelude::*;
use gpui::{div, AnyElement, Div, FontWeight, Window};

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
    let m = |t: f32| crate::theme::mix(ink.surface, ink.ink, t);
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

/// 送る表の行で描く所: 見えている列の番号・行の見出しを横に留める分・見出しの字（上へ送られた段の字を足した物）。
struct Cut<'a> {
    cols: std::ops::Range<usize>,
    sx: f32,
    names: Vec<Name>,
    cells: &'a [(usize, Cell)],
    /// 右の端に留める総計の列（始まりの番号・左の端）
    pin: Option<(usize, f32)>,
    /// 字を書く列（端で途中が切れる列は、別の数に読めるので書かない）
    clear: std::ops::Range<usize>,
}

fn row(r: &Row, t: &Table, k: &Skin, ink: Ink, nums: &mut Nums, cut: Option<&Cut>) -> Div {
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
    let spot = |x: f32, w: f32| {
        div()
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
            .whitespace_nowrap()
    };
    let mut base = |w: f32| {
        let d = spot(x, w);
        x += w;
        d
    };
    let mut out = Probe::new(ruled(div().relative().flex_none().w_full().overflow_hidden().h(u(r.h)).text_color(hex(fg))));
    let mut row_name = String::new();
    let mut cells: Vec<(AnyElement, Option<gpui::SharedString>)> = Vec::new();
    for n in cut.map_or(&r.names, |c| &c.names) {
        if !n.text.is_empty() {
            row_name = n.text.replace('\n', " ");
        }
        // 下の線は、縦にまとめた見出しの終わりの行だけ（枠は 1 色なので、線は中に敷く）
        let cell = base(n.w).bg(hex(bg.unwrap_or(k.name))).font_weight(FontWeight::BOLD);
        let text = n.text.lines().fold(div().flex().flex_col().items_start(), |d, l| d.child(l.to_string()));
        let cell = cell.child(text);
        let cell = if n.end { cell.child(div().absolute().left_0().right_0().bottom_0().h(u(1.)).bg(hex(k.line))) } else { cell };
        // 右の線は見出しの境（head_edge）と同じ所に（セルの枠にすると、重ねた隣のセルの地に隠れ、見出しの境ともずれた）
        let cell = cell.child(div().absolute().left(u(n.w - 1.)).top_0().bottom_0().w(u(1.)).bg(hex(k.rule)));
        cells.push((cell.into_any_element(), None));
    }
    // 送る表の行の見出しは、横に留めたまま数の上に重ねる
    let stay = cut.map(|c| {
        let w: f32 = r.names.iter().map(|n| n.w).sum();
        let names = cells.drain(..).map(|c| c.0);
        div().absolute().left(u(c.sx)).top_0().h_full().w(u(w)).overflow_hidden().children(names)
    });
    // 数のセルの地・線・寄せ・色
    let dress = |d: Div, c: &Cell, kind: Kind| {
        let tint = bg.or(match kind {
            Kind::Grand => Some(k.gtc),
            Kind::Sub => Some(k.stc),
            _ => None,
        });
        let bold = (bold || kind == Kind::Grand) && !(t.plain && r.kind == Kind::Data);
        let cell = d.border_b_1().border_color(hex(k.line));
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
        cell.child(c.text.clone())
    };
    for (i, (w, kind)) in t.cols.iter().enumerate() {
        if cut.is_some_and(|x| !x.cols.contains(&i)) {
            base(*w);
            continue;
        }
        let Some(c) = cut.map_or_else(|| r.cells.get(i), |x| Some(if x.clear.contains(&i) { cell_at(x.cells, i) } else { &BLANK })) else {
            break;
        };
        let cell = dress(base(*w), c, *kind);
        cells.push(match &c.dr {
            Some(key) => {
                let (el, id) = nums.wrap(press_look(cell), key.clone(), c.text.clone(), row_name.clone());
                (el, Some(id))
            }
            None => (cell.into_any_element(), None),
        });
    }
    for (c, id) in cells {
        out = out.child(c, id);
    }
    // 右の端に留める総計の列（下を通る数が透けないように、面の色を敷く。左の境に線）
    let pinned = cut.and_then(|c| c.pin.map(|(from, left)| (c, from, left))).map(|(c, from, left)| {
        let (mut x, mut d) = (0., div().absolute().left(u(left)).top_0().h_full().bg(hex(ink.surface)));
        for (k, (w, kind)) in t.cols.iter().enumerate().skip(from) {
            d = d.child(dress(spot(x, *w), cell_at(c.cells, k), *kind));
            x += w;
        }
        d.w(u(x)).child(div().absolute().left_0().top_0().bottom_0().w(u(1.)).bg(hex(k.rule)))
    });
    out.done().children(pinned).children(stay)
}

pub fn render(t: &Table, ink: Ink, nums: &mut Nums) -> AnyElement {
    let k = skin(ink);
    // 表の右の端には境を引かない（端の丸めで縁の少し内側に残り、二重の縁に見えた）
    let right = t.heads.iter().map(|h| h.x + h.w).fold(0., f32::max);
    let heads = t.heads.iter().fold(div().relative().flex_none().w_full().h(u(t.head_h)).overflow_hidden(), |d, h| d.child(head(h, t, &k)));
    let heads = t.heads.iter().filter(|h| h.x + h.w < right - 1.).fold(heads, |d, h| d.child(head_edge(h)));
    let body = div().flex().flex_col().bg(hex(ink.surface)).text_size(u(t.fs)).line_height(u(t.fs * 1.4));
    let body = t.rows.iter().fold(body.child(heads), |d, r| d.child(row(r, t, &k, ink, nums, None)));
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

/// 送る表の、見えている所（(sx, sy) … 送った分・(w, h) … 見えている大きさ）。見出しの段は上に、行の見出しは左に留める。
/// 戻す箱は全部の大きさなので、送る箱（overflow_scroll）の中身に置く。
pub fn sheet(s: &Sheet, (sx, sy): (f32, f32), (w, h): (f32, f32), ink: Ink, window: &Window) -> Div {
    let (t, k) = (&s.t, skin(ink));
    let (rows, cols) = s.seen((sx, sy), (w, h));
    let (all_w, all_h) = s.whole();
    let mut d = div().relative().w(u(all_w)).h(u(all_h)).text_size(u(t.fs)).line_height(u(t.fs * 1.4));
    let mut still = |d: Div, _: Hit, _: &str| d.into_any_element();
    let mut hook: super::panel::Hook = &mut still;
    let mut nums = Nums { panel: "", facet: None, hook: &mut hook };
    // 総計は、送り切る前も下の端に留める
    let pin = s.pinned(sy, h);
    let side = s.pinned_cols(sx, w);
    let edge = side.map_or(sx + w, |(from, shift)| s.left + s.xs[from] + shift);
    let clear = s.whole_cols(sx, edge - s.left);
    let shown = rows.clone().filter(|i| pin.is_none_or(|p| s.clear_of(*i, p))).map(|i| (i, s.ys[i])).chain(pin);
    for (i, y) in shown {
        // いちばん上に見える行には、始まりが上へ送られた段の字も出す
        let names = if i == rows.start { s.top_names(i) } else { t.rows[i].names.clone() };
        let cut = Cut {
            cols: cols.clone(),
            sx,
            names,
            cells: &s.cells[i],
            pin: side.map(|(from, shift)| (from, s.left + s.xs[from] + shift)),
            clear: clear.clone(),
        };
        let r = row(&t.rows[i], t, &k, ink, &mut nums, Some(&cut)).hover(|x| x.bg(hex(HOVER)));
        d = d.child(div().absolute().left_0().top(u(t.head_h + y)).w(u(all_w)).child(r));
    }
    // 列をまたぐ見出しは、見えている幅の中に字を置く（始まりが左へ送られても、何の列かが分かる）
    let (from, to) = (sx + s.left, edge);
    let (whole_a, whole_b) = (s.left + s.xs[clear.start], s.left + s.xs[clear.end]);
    let mut top = div().absolute().left_0().top(u(sy)).w(u(all_w)).h(u(t.head_h)).overflow_hidden();
    for x in t.heads.iter().filter(|x| x.kind != HeadKind::Corner && x.x + x.w > from && x.x < to) {
        let (a, b) = if x.one { (x.x, x.x + x.w) } else { (x.x.max(from), (x.x + x.w).min(to)) };
        // 途中で切れる見出しは書かない（日付が別の日付に読めた）。列をまたぐ物は、見えている幅に字が入れば書く
        let cut = if x.one {
            x.x < whole_a - 0.5 || x.x + x.w > whole_b + 0.5
        } else {
            b - a < x.w - 0.5 && text_w(window, &x.text, t.fs, true) + t.ph * 2. > b - a
        };
        let x = Head { x: a, w: b - a, text: if cut { String::new() } else { x.text.clone() }, ..x.clone() };
        top = top.child(head(&x, t, &k)).child(head_edge(&x));
    }
    if let Some((from, shift)) = side {
        let edge = s.left + s.xs[from];
        for x in t.heads.iter().filter(|x| x.kind != HeadKind::Corner && x.x >= edge - 0.5) {
            let x = Head { x: x.x + shift, ..x.clone() };
            top = top.child(head(&x, t, &k)).child(head_edge(&x));
        }
    }
    if let Some(c) = t.heads.first() {
        let c = Head { x: sx, ..c.clone() };
        top = top.child(head(&c, t, &k)).child(head_edge(&c));
    }
    d.child(top)
}

/// 指を置いた行の地（.pv-table tbody tr:hover）。
const HOVER: u32 = 0xf4faf9;

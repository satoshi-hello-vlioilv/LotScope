//! 明細の分析の窓（今の画面の #dashDrill .dd2: dashboard-drill.js の paintFields・paintSetup・paintTree・paintRows と dashboard.css の .dd2・.dd-*）。
//!
//! 窓の全体（余白 14 の暗い幕の上の白い箱）・頭（明細の分析・データの札・パンくず・一時の表示・閉じる）・左の明細の列・上の分ける／数える・
//! 真ん中の階層の表・右の明細の行の表。見せる値は model::drill が決め、ここは描いて、押した物を DdAct で dash/drill.rs へ返すだけ。
//! 押せる物の名前は今の画面の data-dd-* の字（突き合わせの評価関数 gpui-vm-check.mjs が同じ名前で押す）。
//!
//! 行の表は、見える行だけを描く（今の画面の fitTable の draw と同じ: 表の高さは行の倍数・見出しは上に留める・横は下の細い送り棒）。
//! 表を置ける高さは前の描画で測る（`area`）。列の幅は見出しと初めの 200 行の字の幅（読んだ行が変わるまで覚える）。

use super::dash::{Dashboard, DdAct, Fields};
use super::dnd;
use crate::model::dnd::Role;
use crate::model::drill::{self as md, Col, Crumb, Field, Node, RowsView, Setup, Table, Tree, View};
use crate::probe::{self, Row};
use crate::theme::{fs, pal, u};
use crate::widgets::{alpha, drop_list, hex, line, plain_field, select_list, select_opt, text_w};
use gpui::prelude::*;
use gpui::{
    canvas, div, linear_color_stop, linear_gradient, point, px, AnyElement, BoxShadow, Context, Div, FontWeight, MouseButton, SharedString,
    Stateful, Window,
};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

type Cx<'a> = Context<'a, Dashboard>;

/// 行の表の置き場（描いた時の物。端の札の送り先・ホイール・送り棒が読む）。
#[derive(Clone, Debug, Default)]
pub struct Geo {
    /// 列の幅（番号の列を除く）・番号の列の幅・見える幅・見える行の数・横に送れる幅
    pub widths: Vec<f32>,
    pub lead: f32,
    pub w: f32,
    pub n: usize,
    pub max_x: f32,
    /// 細い送り棒の左の端（窓の座標）・幅・つまみの幅
    pub bar_x: f32,
    pub bar_w: f32,
    pub thumb: f32,
    /// 列の幅を測った時の答え（問い合わせの番号・読んだ行の数〈200 まで〉・並べ替え）
    key: (u64, usize, String, bool),
}

/// 描くのに要る物（窓の大きさ・状態・開いている選ぶ欄・知らせ・打つ欄・測った高さ・置き場）。
pub struct Ctx<'a> {
    pub st: &'a md::State,
    pub pick: Option<&'a str>,
    pub msg: Option<SharedString>,
    pub fields: &'a Fields,
    pub area: Rc<Cell<f32>>,
    pub geo: Rc<RefCell<Geo>>,
    pub ww: f32,
    pub wh: f32,
    /// 札を引いている物・キーボードで選んでいる札（段 G2c-2b-3。引いて置く部品 `view::dnd`）
    pub drag: Option<&'a crate::view::dnd::Drag>,
    pub chip_key: Option<crate::view::dnd::ChipKey>,
}

// 今の画面の色（dashboard.css の .dd2・.dd-*。この窓だけで使う）
const INK2: u32 = 0x1f2d3a;
const SUB: u32 = 0x3e4f60;
const LINE2: u32 = 0xd6dee6;
const BTN_LINE: u32 = 0xc9d3de;
const NAVY: u32 = 0x23466f;
const BLUE_LINE: u32 = 0xa9bfdc;
const BLUE_SOFT: u32 = 0xedf3fb;
const ORANGE: u32 = 0xe08a00;
const ORANGE_LINE: u32 = 0xe3b25a;
const GREEN: u32 = 0x2b5d34;
const PV_ROW: u32 = 0x2f7d78;
const PV_VAL: u32 = 0x8f6418;
const MAIN_PAD: f32 = 12.;
const FIELDS_W: f32 = 232.;
const GAP: f32 = 10.;
const ROW_H: f32 = md::ROW_H;

fn press(d: Div, id: &str, a: DdAct, cx: &mut Cx) -> Stateful<Div> {
    d.id(SharedString::from(id.to_string()))
        .cursor_pointer()
        .on_click(cx.listener(move |me: &mut Dashboard, _: &gpui::ClickEvent, w: &mut Window, cx| me.dd_act(a.clone(), w, cx)))
}

fn bold(t: impl Into<SharedString>, size: f32, color: u32) -> Div {
    div().flex_none().text_size(u(size)).font_weight(FontWeight::BOLD).text_color(hex(color)).child(t.into())
}

fn xbold(t: impl Into<SharedString>, size: f32, color: u32) -> Div {
    bold(t, size, color).font_weight(FontWeight::EXTRA_BOLD)
}

/// 下の線の影（inset 0 -3px 0 色）・左の線の影（inset 4px 0 0 色）。
fn inset(color: u32, x: f32, y: f32) -> Vec<BoxShadow> {
    vec![BoxShadow { color: hex(color), offset: point(px(x), px(y)), blur_radius: px(0.), spread_radius: px(0.), inset: true }]
}

/// 白い地の小さなボタン（.pv-btn: 高さ・枠 --line・角 7・字 12.5 太字）。
fn pv_btn(t: &str, h: f32) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .h(u(h))
        .px(u(10.))
        .rounded(u(7.))
        .border_1()
        .border_color(hex(pal::LINE))
        .bg(hex(pal::SURFACE))
        .text_size(u(fs::SM))
        .font_weight(FontWeight::BOLD)
        .text_color(hex(pal::INK))
        .whitespace_nowrap()
        .hover(|s| s.border_color(hex(pal::H_INPUT)).text_color(hex(pal::H_INPUT)))
        .child(t.to_string())
}

/// 藍の札（.dd-side・.dd2-unsel: 高さ 26・枠 #a9bfdc・淡い藍の地・字 12 の極太）。
fn blue_btn(t: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .h(u(26.))
        .px(u(9.))
        .rounded(u(6.))
        .border_1()
        .border_color(hex(BLUE_LINE))
        .bg(hex(BLUE_SOFT))
        .text_size(u(12.))
        .font_weight(FontWeight::EXTRA_BOLD)
        .text_color(hex(NAVY))
        .whitespace_nowrap()
        .hover(|s| s.bg(hex(0xd3e0f1)))
        .child(t.into())
}

/// 知らせの字（.dd-msg・.is-err・.is-no）。
fn msg(t: &str, kind: u8) -> Div {
    let d = div().m(u(8.)).text_size(u(13.5)).line_height(u(13.5 * 1.6)).child(t.to_string());
    match kind {
        1 => d.text_color(hex(0x9b1c1c)),
        2 => d.px(u(12.)).py(u(10.)).rounded(u(8.)).border_1().border_color(hex(0xe6c98f)).bg(hex(0xfff8e8)).text_color(hex(0x3d2c08)),
        _ => d.text_color(hex(SUB)),
    }
}

/// 窓の全体。
pub fn render(v: &View, c: &Ctx, window: &Window, cx: &mut Cx) -> Stateful<Div> {
    // 中の表の列の最小の計（分けていない・待っている間は 0 で、柱は今の画面の最小 468）
    let need = match &v.tree {
        Tree::Table { thn, lots_head, .. } => md::tree_min(*thn, lots_head.is_some()),
        _ => 0.,
    };
    let tree_w = md::tree_w(c.ww, need);
    let lower = div()
        .flex()
        .flex_1()
        .min_h_0()
        .gap(u(GAP))
        .items_start()
        .child(div().w(u(tree_w)).flex_none().h_full().flex().flex_col().child(tree(&v.tree, tree_w, cx)))
        .child(rows_box(&v.rows, c, tree_w, window, cx));
    let right = div().flex().flex_col().flex_1().min_w_0().gap(u(GAP)).child(setup(&v.setup, c, cx)).child(lower);
    // 列の欄は札を戻して外す所（dd-trash）
    let main = Row::new(div().flex().flex_1().min_h_0().gap(u(GAP)).pt(u(10.)).px(u(MAIN_PAD)).pb(u(12.)))
        .child(fields(&v.fields, v.hidden, c, window, cx), Some(dnd::trash_name("dd").into()))
        .child(right, None)
        .done();
    let bx = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .bg(hex(pal::SURFACE))
        .rounded(u(12.))
        .overflow_hidden()
        .shadow(vec![crate::widgets::drop_shadow(0., 18., 48., alpha(0x0a1423, 0.35))])
        .child(head(v, c, cx))
        .child(main);
    div()
        .id("dd")
        .flex()
        .w(u(c.ww))
        .h(u(c.wh))
        .p(u(14.))
        .bg(alpha(0x14202e, 0.42))
        .text_size(u(13.))
        // 字の行の高さは字の 1.4 倍（今の画面の body の line-height。子は受け継ぐ。GPUI の既定は約 1.6 倍で、列の行などが 4px ずつ高くなる）
        .line_height(gpui::relative(1.4))
        .text_color(hex(pal::INK))
        .occlude()
        .child(bx)
}

/// 頭: 明細の分析・データの札・パンくず・（知らせ）・一時の表示・閉じる。
fn head(v: &View, c: &Ctx, cx: &mut Cx) -> Div {
    let mut crumbs = Row::new(div().flex().items_center().gap(u(2.)).min_w_0().flex_shrink(1.).overflow_hidden());
    for (i, k) in v.crumbs.iter().enumerate() {
        if i > 0 {
            crumbs = crumbs.child(div().flex_none().text_size(u(16.)).text_color(hex(0x8a98a6)).child("›"), None);
        }
        let (el, id) = crumb(k, cx);
        crumbs = crumbs.child(el, id);
    }
    let mut h = Row::new(
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(u(10.))
            .min_h(u(52.))
            .py(u(6.))
            .pl(u(16.))
            .pr(u(10.))
            .bg(hex(pal::PLAIN_SOFT))
            .border_b_1()
            .border_color(hex(LINE2))
            .whitespace_nowrap(),
    )
    .child(bold("明細の分析", 15., INK2), None);
    if !v.src.is_empty() {
        h = h.child(
            bold(v.src.clone(), 12., SUB).px(u(8.)).py(u(1.)).rounded(u(999.)).bg(hex(pal::SURFACE)).border_1().border_color(hex(LINE2)),
            None,
        );
    }
    h = h.child(crumbs.done(), None).child(div().flex_1(), None);
    if let Some(m) = &c.msg {
        h = h.child(line(m.clone()).flex_shrink(1.).text_size(u(fs::SM)).text_color(hex(pal::H_META)), None);
    }
    let close = div()
        .flex()
        .flex_none()
        .items_center()
        .h(u(32.))
        .px(u(14.))
        .rounded(u(7.))
        .border_1()
        .border_color(hex(BTN_LINE))
        .bg(hex(pal::SURFACE))
        .text_size(u(13.))
        .font_weight(FontWeight::EXTRA_BOLD)
        .text_color(hex(SUB))
        .hover(|s| s.border_color(hex(0xa3322a)).text_color(hex(0xa3322a)))
        .child("閉じる ×");
    h.child(div().flex_none().text_size(u(12.)).text_color(hex(0x5d6b78)).child("一時の表示（組みは変わりません）"), None)
        .child(press(close, "dd-close", DdAct::Close, cx), Some("dd-close".into()))
        .done()
}

/// パンくずの 1 つの札（.dd2-cr: 高さ 42・小さい字・値・行の数。いまの段は白い地・橙の下線。押すとその段へ戻る）。
fn crumb(k: &Crumb, cx: &mut Cx) -> (AnyElement, Option<SharedString>) {
    let d = div()
        .flex()
        .flex_col()
        .flex_shrink(1.)
        .justify_center()
        .gap(u(1.))
        .h(u(42.))
        .px(u(10.))
        // 頭の帯に空きがあれば題を省かずに見せる（今の画面は 260px で留め、1728 でも「…の実績（総計）」が「…の実…」に省かれた）。
        // 狭い時は札どうしで縮み、字を … で省く
        .min_w(u(96.))
        .max_w(u(480.))
        .rounded(u(7.))
        .border_1()
        .border_color(gpui::transparent_black())
        .child(line(k.small.clone()).text_size(u(11.)).font_weight(FontWeight::BOLD).text_color(hex(0x5d6b78)))
        .child(
            div()
                .flex()
                .items_baseline()
                .gap(u(6.))
                .min_w_0()
                .child(line(k.value.clone()).flex_shrink(1.).text_size(u(13.5)).font_weight(FontWeight::BOLD).text_color(hex(if k.on {
                    INK2
                } else {
                    NAVY
                })))
                .child(div().flex_none().text_size(u(11.)).text_color(hex(0x5d6b78)).child(k.n.clone())),
        );
    match k.go {
        _ if k.on => (d.bg(hex(pal::SURFACE)).border_color(hex(ORANGE_LINE)).shadow(inset(ORANGE, 0., -3.)).into_any_element(), None),
        Some(g) => {
            let id = probe::id("dd-crumb", Some(&g.to_string()));
            let d = d.hover(|s| s.bg(hex(pal::SURFACE)).border_color(hex(BTN_LINE)));
            (press(d, &id, DdAct::Crumb(g), cx).into_any_element(), Some(id))
        }
        None => (d.into_any_element(), None),
    }
}

/// 左の明細の列（.dd2-fields: 見出し・列を探す・列の並び・畳んだ列の数）。
fn fields(list: &[Field], hidden: usize, c: &Ctx, window: &Window, cx: &mut Cx) -> Div {
    let f = c.fields;
    let mut items = Row::new(div().flex().flex_col().gap(u(2.)).px(u(6.)).pb(u(8.)));
    for x in list {
        let (el, id) = field(x, c, window, cx);
        items = items.child(el, Some(id));
    }
    if list.is_empty() {
        items = items
            .child(div().mx(u(12.)).mt(u(4.)).mb(u(8.)).text_size(u(12.)).text_color(hex(0x5d6b78)).child("当たる列がありません"), None);
    }
    let aside = div()
        .flex()
        .flex_col()
        .flex_none()
        .w(u(FIELDS_W))
        .min_h_0()
        .rounded(u(10.))
        .border_1()
        .border_color(hex(LINE2))
        .bg(hex(0xf7f9fb))
        .overflow_hidden()
        .child(
            div()
                .flex()
                .items_baseline()
                .gap(u(6.))
                .pt(u(9.))
                .px(u(12.))
                .pb(u(4.))
                .child(bold("明細の列", 13., pal::INK))
                .child(div().text_size(u(12.)).text_color(hex(0x5d6b78)).child(format!("{} 列", list.len()))),
        )
        .child(search_box(f, cx))
        .child(div().id("dd-fl").flex_1().min_h_0().overflow_y_scroll().child(items.done()));
    let mut d = dnd::trash(aside, c.drag, "dd");
    if hidden > 0 {
        d = d.child(
            div()
                .flex_none()
                .pt(u(6.))
                .px(u(12.))
                .pb(u(8.))
                .border_t_1()
                .border_color(hex(0xe3e9ef))
                .text_size(u(12.))
                .text_color(hex(0x5d6b78))
                .child(format!("値の無い {hidden} 列は出していません")),
        );
    }
    d
}

/// 列の種類の色（.dd2-k.is-date・is-num・is-text）。
fn kind_color(kind: &str) -> u32 {
    match kind {
        "日付" => 0x7a5bb5,
        "数" => 0xc06a1b,
        _ => 0x3f6591,
    }
}

/// 列の 1 行（名前・種類・＋）。ダブルクリックで「分ける」へ足す。
fn field(x: &Field, c: &Ctx, _window: &Window, cx: &mut Cx) -> (AnyElement, SharedString) {
    let id = probe::id("dd-f", Some(&x.col));
    let add_id = probe::id("dd-add", Some(&x.col));
    let mut add = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(u(26.))
        .rounded(u(6.))
        .border_1()
        .border_color(hex(BTN_LINE))
        .bg(hex(pal::SURFACE))
        .text_size(u(15.))
        .font_weight(FontWeight::EXTRA_BOLD)
        .text_color(hex(GREEN))
        .child("＋");
    let add: AnyElement = if x.on {
        add = add.opacity(0.35);
        add.into_any_element()
    } else {
        dnd::keep_down(press(add.hover(|s| s.bg(hex(0xe7f3ea)).border_color(hex(0x7fae8a))), &add_id, DdAct::Add(x.col.clone()), cx))
            .into_any_element()
    };
    let col = x.col.clone();
    let me_id = id.clone();
    let body = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .child(line(x.name.clone()).text_size(u(13.)).font_weight(FontWeight::BOLD).text_color(hex(if x.on { GREEN } else { pal::INK })))
        .child(
            div()
                .flex()
                .items_center()
                .text_size(u(11.))
                .font_weight(FontWeight::BOLD)
                .text_color(hex(0x5d6b78))
                .whitespace_nowrap()
                .child(div().flex_none().size(u(7.)).mr(u(4.)).rounded(u(2.)).bg(hex(kind_color(x.kind))))
                .child(x.info.clone()),
        );
    // 列は引いて「分ける」（数の列は「数える」にも）へ置ける（今の画面の dd2-f の data-dnd-roles）
    let row_box = dnd::field(div(), c.drag, "dd", &x.col, c.st.dnd_col_roles(&x.col), &x.name, cx);
    let row = Row::new(
        row_box
            .flex()
            .items_center()
            .gap(u(6.))
            .py(u(4.))
            .pl(u(8.))
            .pr(u(4.))
            .rounded(u(7.))
            .border_1()
            .border_color(gpui::transparent_black())
            .hover(|s| s.bg(hex(pal::SURFACE)).border_color(hex(BTN_LINE))),
    )
    .child(body, None)
    .child(add, (!x.on).then_some(add_id))
    .done()
    .id(id.clone())
    .on_click(cx.listener(move |me: &mut Dashboard, e: &gpui::ClickEvent, w: &mut Window, cx| {
        if me.dd_dbl(&me_id, e) {
            me.dd_act(DdAct::Add(col.clone()), w, cx);
        }
    }));
    (row.into_any_element(), id)
}

/// 選ぶ欄（札の中の白い小さな select: 高さ 24・角 5・字 12.5 太字・右に ▾）。
/// 開いているときは、選びの並び（list）を欄のすぐ下に浮かべる。
fn chip_sel(name: &str, label: &str, list: Option<AnyElement>, cx: &mut Cx) -> Stateful<Div> {
    let open = list.is_some();
    let mut d = div()
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .gap(u(4.))
        .h(u(24.))
        .px(u(6.))
        .rounded(u(5.))
        .border_1()
        .border_color(if open { hex(pal::H_XFER) } else { alpha(0xffffff, 0.5) })
        .bg(hex(pal::SURFACE))
        .text_size(u(fs::SM))
        .font_weight(FontWeight::BOLD)
        .text_color(hex(INK2))
        .whitespace_nowrap()
        .child(label.to_string())
        .child(div().text_size(u(10.)).text_color(hex(pal::MUTED)).child(if open { "▴" } else { "▾" }));
    if let Some(l) = list {
        d = d.child(div().absolute().left_0().top_full().mt(u(2.)).child(l));
    }
    dnd::keep_down(press(d, name, DdAct::Sel(name.to_string()), cx))
}

/// 丸い札（.pv-chip: 高さ 30・地の色・白い字・右に ×）。
fn pv_chip(bg: u32) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(u(4.))
        .h(u(30.))
        .pl(u(9.))
        .pr(u(3.))
        .rounded(u(999.))
        .bg(hex(bg))
        .text_size(u(fs::SM))
        .font_weight(FontWeight::EXTRA_BOLD)
        .text_color(hex(pal::ON_FILL))
        .whitespace_nowrap()
}

fn chip_x(id: &str, a: DdAct, cx: &mut Cx) -> Stateful<Div> {
    let d = div()
        .flex()
        .items_center()
        .justify_center()
        .size(u(20.))
        .rounded(u(999.))
        .text_size(u(13.))
        .hover(|s| s.bg(alpha(0xffffff, 0.25)))
        .child("×");
    dnd::keep_down(press(d, id, a, cx))
}

/// 札を置く枠（.dd2-slot: 高さ 38 から・破線の枠・薄い地）。
fn slot() -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(u(6.))
        .min_h(u(38.))
        .py(u(3.))
        .px(u(6.))
        .rounded(u(9.))
        .border_1()
        .border_dashed()
        .border_color(hex(0xb8c6d4))
        .bg(hex(pal::SURFACE_1))
}

fn slot_label(t: &str, sub: &str) -> Div {
    let d = div().flex().flex_col().flex_none().w(u(62.)).line_height(u(15.)).child(xbold(t.to_string(), 13., 0x2c3a48));
    if sub.is_empty() {
        d
    } else {
        d.child(bold(sub.to_string(), 11., 0x5d6b78))
    }
}

/// 分ける・数える（.dd2-setup）。
fn setup(s: &Setup, c: &Ctx, cx: &mut Cx) -> Div {
    let (pick, st) = (c.pick, c.st);
    let list = |n: &str, cx: &mut Cx| if pick == Some(n) { pick_list(n, s, st, cx) } else { None };
    let mut g = Row::new(dnd::slot(slot().min_w(u(240.)), c.drag, "dd", Role::Rows));
    for (i, ch) in s.chips.iter().enumerate() {
        let part_id = format!("dd-part={i}");
        let rm = format!("dd-rm={i}");
        let chip_box = dnd::chip(pv_chip(PV_ROW), c.drag, c.chip_key, ("dd", Role::Rows, i), &ch.name, PV_ROW, cx);
        let mut c = chip_box
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(u(17.))
                    .mr(u(4.))
                    .rounded(u(999.))
                    .bg(hex(GREEN))
                    .text_size(u(11.))
                    .child((i + 1).to_string()),
                None,
            )
            .child(div().child(ch.name.clone()), None);
        if let Some(p) = &ch.part {
            let l = list(&part_id, cx);
            c = c.child(chip_sel(&part_id, p, l, cx).ml(u(4.)), Some(part_id.clone().into()));
        }
        c = c.child(chip_x(&rm, DdAct::Rm(i), cx), Some(rm.into()));
        g = g.child(c.done(), Some(dnd::chip_name("dd", Role::Rows, i).into()));
    }
    if s.chips.is_empty() {
        g = g.child(div().px(u(6.)).text_size(u(fs::SM)).text_color(hex(0x5d6b78)).child("左の列をここへ引いて置く"), None);
    }
    let mut l1 = Row::new(div().flex().flex_wrap().items_center().gap(u(8.)).min_w_0())
        .child(slot_label("分ける", "上から階層"), None)
        .child(g.done(), Some(dnd::slot_name("dd", Role::Rows).into()));
    if !s.sug.is_empty() {
        let mut sug = Row::new(div().flex().flex_wrap().items_center().gap(u(5.)).min_w_0())
            .child(div().text_size(u(12.)).text_color(hex(0x5d6b78)).child(s.sug_head.clone()), None);
        for (col, name) in &s.sug {
            let id = probe::id("dd-sb", Some(col));
            let b = div()
                .flex()
                .flex_none()
                .items_center()
                .h(u(28.))
                .px(u(9.))
                .rounded(u(7.))
                .border_1()
                .border_dashed()
                .border_color(hex(0x8fb59a))
                .bg(hex(pal::SURFACE))
                .text_size(u(fs::SM))
                .font_weight(FontWeight::BOLD)
                .text_color(hex(GREEN))
                .whitespace_nowrap()
                .hover(|s| s.bg(hex(0xe7f3ea)))
                .child(format!("＋ {name}"));
            sug = sug.child(press(b, &id, DdAct::Add(col.clone()), cx), Some(id));
        }
        l1 = l1.child(sug.done(), None);
    }
    // 数える: 数え方（行の数・ロット数・合計・平均）と、合計・平均の列
    // 数えるの札は、合計・平均の列のときだけ引ける（行の数・ロット数は動かす物が無い。今の画面の chipAttrs の on）
    let vbox = pv_chip(PV_VAL).pl(u(3.));
    let vbox = if st.dnd_val_on() {
        dnd::chip(vbox, c.drag, c.chip_key, ("dd", Role::Vals, 0), s.vcol.as_deref().unwrap_or(""), PV_VAL, cx)
    } else {
        Row::new(vbox)
    };
    let mut v = vbox.child(chip_sel("dd-agg", &s.agg, list("dd-agg", cx), cx), Some("dd-agg".into()));
    if let Some(col) = &s.vcol {
        let l = list("dd-vcol", cx);
        v = v.child(chip_sel("dd-vcol", col, l, cx).ml(u(4.)), Some("dd-vcol".into()));
        v = v.child(chip_x("dd-vx", DdAct::Vx, cx), Some("dd-vx".into()));
    }
    let mut l2 = Row::new(div().flex().items_center().gap(u(8.)).min_w_0()).child(slot_label("数える", ""), None).child(
        Row::new(dnd::slot(slot(), c.drag, "dd", Role::Vals)).child(v.done(), Some(dnd::chip_name("dd", Role::Vals, 0).into())).done(),
        Some(dnd::slot_name("dd", Role::Vals).into()),
    );
    if s.all {
        l2 = l2
            .child(div().flex_1(), None)
            .child(press(pv_btn("すべて開く", 28.), "dd-openall", DdAct::OpenAll, cx), Some("dd-openall".into()))
            .child(press(pv_btn("すべて閉じる", 28.), "dd-closeall", DdAct::CloseAll, cx), Some("dd-closeall".into()));
    }
    div().flex().flex_col().flex_none().gap(u(6.)).min_w_0().child(l1.done()).child(l2.done())
}

/// 選ぶ欄の選び（開いている欄の名前 → 選び〈値・字・押せない〉といまの値）。
pub fn opts(name: &str, s: &Setup, st: &md::State) -> (Vec<(String, String, bool)>, String) {
    match name {
        "dd-agg" => {
            (md::AGG.iter().map(|(k, n)| (k.to_string(), n.to_string(), s.agg_off.iter().any(|x| x == k))).collect(), st.val.agg.clone())
        }
        "dd-vcol" => (s.vcols.iter().map(|c| (c.clone(), c.clone(), false)).collect(), st.val.column.clone()),
        _ => match name.strip_prefix("dd-part=").and_then(|i| i.parse::<usize>().ok()).and_then(|i| st.group.get(i)) {
            Some(g) => (md::PARTS.iter().map(|(k, n)| (k.to_string(), n.to_string(), false)).collect(), g.part.clone()),
            None => (Vec::new(), String::new()),
        },
    }
}

/// 開いている選ぶ欄の選びの並び（欄のすぐ下に浮かべる。押す名前は「opt:欄の名前|値」）。
fn pick_list(name: &str, s: &Setup, st: &md::State, cx: &mut Cx) -> Option<AnyElement> {
    let (list, cur) = opts(name, s, st);
    if list.is_empty() {
        return None;
    }
    let mut rows = Row::new(div().flex().flex_col());
    for (k, n, off) in &list {
        let id = format!("opt:{name}|{k}");
        let o = select_opt(n.clone(), *k == cur);
        if *off {
            rows = rows.child(o.opacity(0.45), None);
        } else {
            rows = rows.child(press(o, &id, DdAct::Pick(name.to_string(), k.clone()), cx), Some(id.into()));
        }
    }
    let key = name.to_string();
    let body = select_list()
        .id("dd-pick")
        .min_w(u(140.))
        .max_h(u(300.))
        .overflow_y_scroll()
        .occlude()
        .text_color(hex(pal::INK))
        .font_weight(FontWeight::NORMAL)
        .on_mouse_down_out(cx.listener(move |me: &mut Dashboard, e: &gpui::MouseDownEvent, w, cx| {
            // 欄の上の押下は欄の側（開く／閉じる）に任せる
            let on_box = cx.try_global::<probe::Probes>().and_then(|p| p.0.get(&key).copied()).is_some_and(|b| b.contains(&e.position));
            if !on_box && me.dd_pick_is(&key) {
                me.dd_act(DdAct::Sel(key.clone()), w, cx);
            }
        }))
        .child(rows.done());
    Some(drop_list(24., body, 4))
}

/// 列を探す欄（今の画面の input type=search: 字があると右の端に消す × が出る。押すと字を消して全部の列に戻る）。
/// 押す所の名前: 欄は dd-fq・× は dd-fqx。
fn search_box(f: &Fields, cx: &mut Cx) -> Div {
    let field = plain_field(&f.fq, 30., 13., f.ring(&f.fq)).border_color(hex(BTN_LINE)).rounded(u(7.));
    let row = Row::new(div().relative().flex_none().mt(u(2.)).mx(u(10.)).mb(u(6.)));
    if f.fq.read(cx).value().is_empty() {
        return row.child(field, Some("dd-fq".into())).done();
    }
    let x = div()
        .absolute()
        .top(u(6.))
        .right(u(6.))
        .flex()
        .items_center()
        .justify_center()
        .size(u(18.))
        .rounded(u(999.))
        .text_size(u(14.))
        .text_color(hex(0x6b7a88))
        .hover(|s| s.bg(hex(0xe3e9ef)).text_color(hex(INK2)))
        .child("×");
    // 打った字が × の下に入らないよう、欄の右の余白を × の分だけ広げる
    row.child(field.pr(u(28.)), Some("dd-fq".into())).child(press(x, "dd-fqx", DdAct::FqClear, cx), Some("dd-fqx".into())).done()
}

/// 真ん中の階層の表（.dd2-tree）。
fn tree(t: &Tree, w: f32, cx: &mut Cx) -> Div {
    // 柱の高さいっぱいに置く（左の列・右の行の表と下の端をそろえる。今の画面は中身の高さだけで、1728 では下に大きな空きが残った。
    // 分けた時は計の段が下の端に付く）
    let bx = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .rounded(u(10.))
        .border_1()
        .border_color(hex(LINE2))
        .bg(hex(pal::SURFACE))
        .overflow_hidden();
    match t {
        Tree::Wait => bx.child(msg("元の行を読んでいます…", 0)),
        Tree::Err(e) => bx.child(msg(e, 1)),
        Tree::No(e) => bx.child(msg(e, 2)),
        Tree::Empty { total, lots } => {
            let mut d = div()
                .flex()
                .flex_col()
                .items_center()
                .p(u(20.))
                .text_color(hex(SUB))
                .child(div().text_size(u(26.)).font_weight(FontWeight::BOLD).text_color(hex(INK2)).child(format!("{total} 行")));
            if let Some(l) = lots {
                d = d.child(bold(l.clone(), 13., SUB));
            }
            bx.child(d.child(
                div().mt(u(10.)).max_w(u(520.)).text_center().line_height(u(13. * 1.7)).child(
                    "左の列を「分ける」へ引いて置くと、この明細をその列の値ごとに数えます。2 つ以上置くと、上から順に階層で分けます。",
                ),
            ))
        }
        Tree::Table { head, thv, thn, lots_head, nodes, foot, foot_right } => {
            let (c1, c2) = md::tree_cols(w, *thn, lots_head.is_some());
            let num = |t: &str, wd: f32| div().w(u(wd)).flex_none().text_right().child(t.to_string());
            let mut th = div()
                .flex()
                .flex_none()
                .items_center()
                .gap(u(10.))
                .h(u(32.))
                .px(u(10.))
                .bg(hex(0xf3f6f9))
                .border_b_1()
                .border_color(hex(LINE2))
                .text_size(u(12.))
                .font_weight(FontWeight::EXTRA_BOLD)
                .text_color(hex(SUB))
                .whitespace_nowrap()
                .child(line(head.clone()).w(u(c1 + c2 + 10.)).flex_none())
                .child(num(thv, 64.));
            if *thn {
                th = th.child(num("行", 56.));
            }
            if let Some(l) = lots_head {
                th = th.child(num(l, 56.));
            }
            let mut body = Row::new(div().flex().flex_col());
            for n in nodes {
                let (el, id) = node(n, c1, c2, *thn, lots_head.is_some(), cx);
                body = body.child(el, id);
            }
            bx.child(th).child(div().id("dd-tb").flex_1().min_h_0().overflow_y_scroll().child(body.done())).child(
                div()
                    .flex()
                    .flex_none()
                    .items_baseline()
                    .gap(u(8.))
                    .h(u(32.))
                    .pt(u(7.))
                    .px(u(12.))
                    .border_t_1()
                    .border_color(hex(LINE2))
                    .bg(hex(pal::PLAIN_SOFT))
                    .font_weight(FontWeight::EXTRA_BOLD)
                    .whitespace_nowrap()
                    .child(format!("計 {foot}"))
                    .child(div().flex_1())
                    .child(
                        line(foot_right.clone()).flex_shrink(1.).text_size(u(12.)).font_weight(FontWeight::BOLD).text_color(hex(0x5d6b78)),
                    ),
            )
        }
    }
}

/// 節の 1 行（▸・名前・棒・数・行・ロット・「この中で分析 ›」）。押すと選ぶ・ダブルクリックでこの中で分析。
fn node(n: &Node, c1: f32, c2: f32, thn: bool, lots: bool, cx: &mut Cx) -> (AnyElement, Option<SharedString>) {
    let id = probe::id("dd-node", Some(&n.id));
    let group = SharedString::from(format!("dd-node-{}", n.id));
    let mut key = Row::new(div().flex().items_center().gap(u(4.)).w(u(c1)).flex_none().min_w_0().pl(u(n.lv as f32 * 22.)));
    if n.has {
        let tid = probe::id("dd-tog", Some(&n.id));
        let car = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(u(22.))
            .rounded(u(5.))
            .text_size(u(13.))
            .text_color(hex(SUB))
            .hover(|s| s.bg(hex(0xdde6f0)))
            .child(if n.open { "▾" } else { "▸" });
        let nid = n.id.clone();
        let car = car.id(tid.clone()).cursor_pointer().on_click(cx.listener(move |me: &mut Dashboard, _: &gpui::ClickEvent, w, cx| {
            cx.stop_propagation();
            me.dd_act(DdAct::Tog(nid.clone()), w, cx)
        }));
        key = key.child(car, Some(tid));
    } else {
        key = key.child(div().w(u(22.)).flex_none(), None);
    }
    key = key.child(line(n.text.clone()).font_weight(if n.lv == 0 { FontWeight::EXTRA_BOLD } else { FontWeight::BOLD }), None);
    let bar_c = match n.lv {
        0 => 0x6f8fb3,
        1 => 0x8faacb,
        _ => 0xadc2da,
    };
    let numc =
        |t: &str, wd: f32| div().w(u(wd)).flex_none().text_right().text_size(u(fs::SM)).text_color(hex(0x5d6b78)).child(t.to_string());
    let mut r = Row::new(
        div()
            .relative()
            .flex()
            .items_center()
            .gap(u(10.))
            .h(u(32.))
            .px(u(10.))
            .border_b_1()
            .border_color(hex(0xeef1f4))
            .group(group.clone()),
    )
    .child(key.done(), None)
    .child(
        div()
            .w(u(c2))
            .flex_none()
            .h(u(12.))
            .rounded(u(3.))
            .bg(hex(0xedf1f5))
            .overflow_hidden()
            .child(div().h_full().w(gpui::relative(n.w / 100.)).rounded(u(3.)).bg(hex(bar_c))),
        None,
    )
    .child(div().w(u(64.)).flex_none().text_right().font_weight(FontWeight::BOLD).child(n.v.clone()), None);
    if thn {
        r = r.child(numc(n.n.as_deref().unwrap_or(""), 56.), None);
    }
    if lots {
        r = r.child(numc(n.lots.as_deref().unwrap_or(""), 56.), None);
    }
    let mut ng = Row::new(div().w(u(124.)).flex_none().flex().justify_end());
    if !n.other {
        let gid = probe::id("dd-go", Some(&n.id));
        let sel = n.sel;
        let mut go = div()
            .flex()
            .items_center()
            .h(u(26.))
            .px(u(8.))
            .rounded(u(6.))
            .border_1()
            .border_color(gpui::transparent_black())
            .text_size(u(fs::SM))
            .font_weight(FontWeight::BOLD)
            .text_color(hex(0x6b7a88))
            .whitespace_nowrap()
            .child("この中で分析 ›");
        go = if sel {
            go.border_color(hex(ORANGE_LINE)).bg(hex(0xfff8ec)).text_color(hex(0x7a4a00)).font_weight(FontWeight::EXTRA_BOLD)
        } else {
            go.group_hover(group.clone(), |s| s.border_color(hex(BTN_LINE)).bg(hex(pal::SURFACE)).text_color(hex(SUB)))
        };
        let go = go.hover(|s| s.bg(hex(0xffe9c4)).border_color(hex(ORANGE)).text_color(hex(0x7a4a00)));
        let keys = n.keys.clone();
        let go = go.id(gid.clone()).cursor_pointer().on_click(cx.listener(move |me: &mut Dashboard, _: &gpui::ClickEvent, w, cx| {
            cx.stop_propagation();
            me.dd_act(DdAct::Go(keys.clone()), w, cx)
        }));
        ng = ng.child(go, Some(gid));
    }
    r = r.child(ng.done(), None);
    let mut d = r.done();
    if n.sel {
        d = d.bg(hex(0xe5eefa)).child(div().absolute().left_0().top_0().bottom_0().w(u(4.)).bg(hex(pal::H_INPUT)));
    } else if !n.other {
        d = d.hover(|s| s.bg(hex(0xf4f8fd)));
    }
    if n.other {
        return (d.text_color(hex(0x5d6b78)).into_any_element(), None);
    }
    let keys = n.keys.clone();
    let me_id = id.clone();
    let el = d.id(id.clone()).cursor_pointer().on_click(cx.listener(move |me: &mut Dashboard, e: &gpui::ClickEvent, w, cx| {
        if me.dd_dbl(&me_id, e) {
            if !keys.iter().any(|k| k.is_null()) {
                me.dd_act(DdAct::Go(keys.clone()), w, cx);
            }
        } else {
            me.dd_act(DdAct::Node(keys.clone()), w, cx);
        }
    }));
    (el.into_any_element(), Some(id))
}

/// 右の明細の行（.dd2-rows .dd-in）。
fn rows_box(r: &RowsView, c: &Ctx, tree_w: f32, window: &Window, cx: &mut Cx) -> Div {
    let bx = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .h_full()
        .gap(u(6.))
        .pt(u(8.))
        .px(u(12.))
        .pb(u(10.))
        .rounded(u(10.))
        .border_1()
        .border_color(hex(LINE2))
        .bg(hex(pal::SURFACE))
        .overflow_hidden();
    match r {
        RowsView::Wait => bx.child(msg("元の行を読んでいます…", 0)),
        RowsView::Err(e) => bx.child(msg(e, 1)),
        RowsView::No { title, msg: m } => bx.child(bold(title.clone(), 16., pal::INK)).child(msg(m, 2)),
        RowsView::Table(t) => rows_table(bx, t, c, tree_w, window, cx),
    }
}

/// 行の表の縦の送り棒の溝の幅。
const VBAR_W: f32 = 10.;

/// 明細の行の面: 題・行の数・確かめ・条件の札・端の札・行の表・計・一覧で開く／Excel／コピー。
fn rows_table(bx: Div, t: &Table, c: &Ctx, tree_w: f32, window: &Window, cx: &mut Cx) -> Div {
    let st = c.st;
    // 表の見える幅（窓の幅から: 余白 14・12・列 232・間 10・階層 tree_w・間 10・面の枠 1・余白 12・表の枠 1）
    let rows = &st.rv.rows;
    // 表の高さ: 置ける高さ（前の描画で測った）から、計 30・間 6・下の段 2＋30 と枠 1 を引き、行の倍数に
    let area = if c.area.get() > 0. { c.area.get() } else { (c.wh - 330.).max(200.) };
    let n = md::fit_rows(area - 30. - 6. - 32. - 1., ROW_H, rows.len());
    // 縦に送る表は、右に送り棒の溝を取る（最後の列の数字に重ねない）
    let gutter = if rows.len() > n { VBAR_W } else { 0. };
    let tw_w = (c.ww - 28. - 2. * MAIN_PAD - FIELDS_W - 2. * GAP - tree_w - 2. - 24. - 2. - gutter).max(100.);
    // 列の幅（見出しと初めの 200 行の字の幅。読んだ行が変わるまで覚える）
    let key = (st.rv.ask, rows.len().min(200), st.rv.sort.clone(), st.rv.desc);
    let (widths, lead) = {
        let g = c.geo.borrow();
        if g.key == key && g.widths.len() == t.cols.len() {
            (g.widths.clone(), g.lead)
        } else {
            drop(g);
            measure(&t.cols, rows, window)
        }
    };
    let total: f32 = lead + widths.iter().sum::<f32>();
    // 見える幅より狭いときは、列の幅を割合で広げる（今の画面の min-width:100%）
    let widths: Vec<f32> = if total < tw_w && total > lead {
        let k = (tw_w - lead) / (total - lead);
        widths.iter().map(|w| w * k).collect()
    } else {
        widths
    };
    let total = lead + widths.iter().sum::<f32>();
    let max_x = (total - tw_w).max(0.);
    let sx = st.rv.sx.clamp(0., max_x);
    let sy = st.rv.sy;
    let (left, right) = md::outside(&widths, lead, sx, tw_w);
    {
        let mut g = c.geo.borrow_mut();
        g.widths = widths.clone();
        g.lead = lead;
        g.w = tw_w;
        g.n = n;
        g.max_x = max_x;
        g.key = key;
    }
    // 題・行の数・確かめ・選んだ節を外す
    let mut ttl = Row::new(div().flex().flex_none().items_center().gap(u(10.)).min_w_0().whitespace_nowrap())
        .child(line(t.title.clone()).flex_shrink(1.).text_size(u(16.)).font_weight(FontWeight::BOLD), None)
        .child(
            div()
                .flex()
                .flex_none()
                .items_baseline()
                .child(div().text_size(u(22.)).font_weight(FontWeight::EXTRA_BOLD).child(t.big.clone()))
                .child(div().ml(u(3.)).text_size(u(13.)).text_color(hex(SUB)).child("行")),
            None,
        );
    if let Some(k) = &t.check {
        let (bg, fg) = if k.bad { (0xfdecec, 0x9b1c1c) } else { (0xe5f4ea, 0x17603a) };
        ttl = ttl.child(xbold(k.text.clone(), fs::SM, fg).px(u(9.)).py(u(2.)).rounded(u(999.)).bg(hex(bg)), None);
    }
    if t.unsel {
        ttl = ttl.child(press(blue_btn("× 選んだ節を外す"), "dd-unsel", DdAct::Unsel, cx), Some("dd-unsel".into()));
    }
    let mut bx = bx.child(ttl.done());
    for note in &t.notes {
        bx = bx.child(
            div()
                .flex_none()
                .px(u(8.))
                .py(u(3.))
                .rounded(u(6.))
                .border_1()
                .border_color(hex(0xf0d6a4))
                .bg(hex(0xfff8ec))
                .text_size(u(12.))
                .text_color(hex(0x6b4300))
                .child(note.clone()),
        );
    }
    // 条件の札と端の札
    let mut chips = Row::new(div().flex().flex_none().w_full().items_center().gap(u(5.)).min_w_0().overflow_hidden().whitespace_nowrap());
    for k in &t.conds {
        let (line_c, bg, ibg, ifg) = match k.from.as_str() {
            "cell" => (BLUE_LINE, BLUE_SOFT, 0xd3e0f1, NAVY),
            "path" => (ORANGE_LINE, 0xfff8ec, 0xffe6bd, 0x7a4a00),
            _ => (LINE2, 0xf6f8fa, 0xe4e9ef, SUB),
        };
        // パネルの条件の札（期間・設備…）は縮められる（値の字を … で省く）。押した数の札（cell）とパンくずの札（path）は、この明細が
        // 何の行かを言う主の札なので縮めない。幅が足りない時も、右の端の送る札（あと n 列 ›）は切れずに残る
        // （今の画面は札を縮めず、1280 の総計の明細で送る札が「あと」まで切れた）
        let shrink = if matches!(k.from.as_str(), "cell" | "path") { 0. } else { 1. };
        chips = chips.child(
            div()
                .flex()
                .flex_shrink(shrink)
                .min_w_0()
                .items_center()
                .gap(u(5.))
                .py(u(2.))
                .pl(u(3.))
                .pr(u(9.))
                .rounded(u(999.))
                .border_1()
                .border_color(hex(line_c))
                .bg(hex(bg))
                .text_size(u(fs::SM))
                .font_weight(FontWeight::BOLD)
                .text_color(hex(0x2c3a48))
                .child(xbold(k.what.clone(), fs::XS, ifg).flex_none().px(u(6.)).rounded(u(999.)).bg(hex(ibg)))
                .child(line(k.value.clone())),
            None,
        );
    }
    chips = chips.child(div().flex_1(), None);
    if left > 0 {
        chips = chips.child(press(blue_btn(format!("‹ 前 {left} 列")), "dd-side=-1", DdAct::Side(-1), cx), Some("dd-side=-1".into()));
    }
    if right > 0 {
        chips = chips.child(press(blue_btn(format!("あと {right} 列 ›")), "dd-side=1", DdAct::Side(1), cx), Some("dd-side=1".into()));
    }
    bx = bx.child(chips.done());
    // 行の表と計（置ける所の高さを測る）
    let area_cell = c.area.clone();
    let probe_h = canvas(
        move |b, window, _| {
            let h = b.size.height.as_f32();
            if (area_cell.get() - h).abs() > 0.5 {
                area_cell.set(h);
                window.refresh();
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full();
    let table = grid(t, &widths, lead, tw_w, n, sx, sy, max_x, c, cx);
    let ft = foot(t, cx);
    bx.child(div().relative().flex().flex_col().flex_1().min_h_0().gap(u(6.)).child(probe_h).child(table).child(ft))
}

/// 列の幅（見出し〈組みに使った列は点・並べ替えの印〉と初めの 200 行の字の幅に、左右の余白 8）と、番号の列の幅。
fn measure(cols: &[Col], rows: &[serde_json::Value], window: &Window) -> (Vec<f32>, f32) {
    let sample = &rows[..rows.len().min(200)];
    let widths = cols
        .iter()
        .map(|c| {
            let head = text_w(window, &c.name, fs::SM, true) + if c.used { 12. } else { 0. } + if c.sort.is_some() { 14. } else { 0. };
            let body = sample.iter().map(|r| text_w(window, &md::cell_text(&r[c.at]), fs::SM, c.used)).fold(0., f32::max);
            (head.max(body) + 16.).ceil()
        })
        .collect();
    let lead = (text_w(window, &rows.len().max(1).to_string(), fs::SM, false) + 16.).ceil();
    (widths, lead)
}

/// 行の表（見出しは上に留める・見える行だけ描く・横は sx だけ送る・下の細い送り棒・計）。
#[allow(clippy::too_many_arguments)]
fn grid(t: &Table, widths: &[f32], lead: f32, tw_w: f32, n: usize, sx: f32, sy: f32, max_x: f32, c: &Ctx, cx: &mut Cx) -> Div {
    let rows = &c.st.rv.rows;
    let total_w = lead + widths.iter().sum::<f32>();
    let cell = |w: f32| div().flex_none().w(u(w)).h_full().px(u(8.)).overflow_hidden().whitespace_nowrap();
    // 見出し
    let mut head = Row::new(
        div()
            .absolute()
            .top_0()
            .left(u(-sx))
            .w(u(total_w))
            .h(u(ROW_H))
            .flex()
            .bg(hex(0xf3f6f9))
            .border_b_1()
            .border_color(hex(LINE2))
            .text_size(u(fs::SM))
            .font_weight(FontWeight::EXTRA_BOLD)
            .text_color(hex(SUB))
            .line_height(u(26.)),
    )
    // 表は横に sx だけ送るので、見えている範囲の右の外の見出しも送れば見える（形の崩れの評価関数が横に切れたと数えない）
    .sideways()
    .child(cell(lead).text_right().text_color(hex(0x6b7a88)).child("#"), None);
    for (col, w) in t.cols.iter().zip(widths) {
        let mut d = cell(*w).flex().items_center();
        if col.used {
            d = d
                .bg(hex(0xdde8f5))
                .text_color(hex(NAVY))
                .child(div().flex_none().size(u(7.)).mr(u(5.)).rounded(u(999.)).bg(hex(pal::H_INPUT)));
        }
        // 並べ替えている列は、見出しの字を青にする（▼▲ だけより見つけやすい。今の画面は指を置いている間だけ青〈:hover〉）
        if col.sort.is_some() {
            d = d.text_color(hex(pal::H_INPUT));
        }
        let label = format!(
            "{}{}",
            col.name,
            match col.sort {
                Some(true) => " ▼",
                Some(false) => " ▲",
                None => "",
            }
        );
        d = d.child(label);
        if col.part {
            head = head.child(d, None);
        } else {
            let id = probe::id("dd-sort", Some(&col.name));
            head = head.child(press(d.hover(|s| s.text_color(hex(pal::H_INPUT))), &id, DdAct::Sort(col.name.clone()), cx), Some(id));
        }
    }
    // 見える行（上の端の行から n＋1 行）
    let top = (sy / ROW_H).floor() as usize;
    let off = sy - top as f32 * ROW_H;
    // 行は 1 行ずつ上の端の位置に置く（縦に積むと、1.25 倍などの表示で行の高さ 27 が 33.75 の画素に丸められ、ずれが行ごとに
    // 積もって下の行が送り棒の下へ押し出された。位置で置けば丸めは行ごとで積もらない）
    let mut body = div().absolute().left(u(-sx)).top(u(ROW_H - off)).w(u(total_w)).h(u((n + 1) as f32 * ROW_H)).text_size(u(fs::SM));
    for (k, (i, r)) in rows.iter().enumerate().skip(top).take(n + 1).enumerate() {
        let even = (i + 1) % 2 == 0;
        let mut tr = div()
            .absolute()
            .left_0()
            .top(u(k as f32 * ROW_H))
            .w(u(total_w))
            .flex()
            .h(u(ROW_H))
            .line_height(u(26.))
            .border_b_1()
            .border_color(hex(0xeef1f4))
            .child(
                cell(lead)
                    .text_right()
                    .text_color(hex(0x6b7a88))
                    .bg(hex(if even { 0xfafbfc } else { pal::SURFACE }))
                    .child((i + 1).to_string()),
            );
        for (col, w) in t.cols.iter().zip(widths) {
            let mut d = cell(*w).child(md::cell_text(&r[col.at]));
            d = match (col.used, even) {
                (true, false) => d.bg(hex(0xf4f8fd)).font_weight(FontWeight::BOLD),
                (true, true) => d.bg(hex(0xecf2fa)).font_weight(FontWeight::BOLD),
                (false, true) => d.bg(hex(0xfafbfc)),
                (false, false) => d,
            };
            tr = tr.child(d);
        }
        body = body.child(tr);
    }
    let tw_h = 1. + ROW_H + n as f32 * ROW_H;
    let max_y = md::max_sy(rows.len(), n, max_x > 0.);
    let mut tw = div()
        .id("dd-tw")
        .relative()
        .flex_none()
        .w_full()
        .h(u(tw_h))
        .overflow_hidden()
        .rounded_t(u(8.))
        .border_1()
        .border_b_0()
        .border_color(hex(0xdbe2ea))
        .bg(hex(pal::SURFACE))
        .child(body)
        .child(head.done())
        .on_scroll(cx.listener(move |me: &mut Dashboard, e: &gpui::ScrollEvent, _, cx| {
            let d = e.delta.pixel_delta(px(ROW_H));
            let (dx, dy) = (d.x.as_f32(), d.y.as_f32());
            // Shift＋ホイールは横（今の画面と同じ）
            let (dx, dy) = if e.modifiers.shift && dx == 0. { (-dy, 0.) } else { (-dx, -dy) };
            me.dd_scroll(dx, dy, cx);
        }));
    let gutter = if rows.len() > n { VBAR_W } else { 0. };
    // 右・下に続く印（薄い影）
    if sx < max_x - 1. {
        tw = tw.child(div().absolute().top_0().right(u(gutter)).bottom_0().w(u(22.)).bg(linear_gradient(
            90.,
            linear_color_stop(alpha(0xffffff, 0.), 0.),
            linear_color_stop(alpha(0x1f2d3a, 0.13), 1.),
        )));
    }
    if sy < max_y - 1. {
        tw = tw.child(div().absolute().left_0().right(u(gutter)).bottom_0().h(u(10.)).bg(linear_gradient(
            180.,
            linear_color_stop(alpha(0x1f2d3a, 0.), 0.),
            linear_color_stop(alpha(0x1f2d3a, 0.1), 1.),
        )));
    }
    if gutter > 0. {
        // 縦の位置（細いつまみ。ホイールで送る）
        let body_h = n as f32 * ROW_H;
        let th = (body_h * n as f32 / rows.len().max(1) as f32).clamp(24., body_h);
        let y = ROW_H + (sy / max_y.max(1.)) * (body_h - th);
        let trough = div().absolute().right_0().top_0().bottom_0().w(u(VBAR_W)).bg(hex(0xf3f6f9)).border_l_1().border_color(hex(0xdbe2ea));
        tw = tw.child(trough.child(div().absolute().right(u(2.)).top(u(y)).w(u(5.)).h(u(th)).rounded(u(3.)).bg(hex(0x8ea3ba))));
    }
    let mut tbox = div().relative().flex().flex_col().flex_none().min_w_0().child(tw);
    // 細い送り棒（表の下の縁に重ねる）
    if max_x > 0. {
        let k = tw_w / total_w;
        let thumb = (tw_w * k).round().max(24.);
        let x = ((sx / max_x.max(1.)) * (tw_w - thumb)).round();
        let geo = c.geo.clone();
        let bar = div()
            .id("dd-hbar")
            .absolute()
            .left(u(1.))
            .bottom(u(30.))
            .w(u(tw_w))
            .h(u(md::HBAR_H))
            .bg(alpha(0xeef2f6, 0.92))
            .border_t_1()
            .border_color(hex(0xdbe2ea))
            .cursor_pointer()
            .group("dd-hbar")
            .child(
                div()
                    .absolute()
                    .left(u(x))
                    .top(u(1.))
                    .w(u(thumb))
                    .h(u(5.))
                    .rounded(u(3.))
                    .bg(hex(0x8ea3ba))
                    .group_hover("dd-hbar", |s| s.bg(hex(0x5f7893))),
            )
            .child(
                canvas(
                    move |b, _, _| {
                        let mut g = geo.borrow_mut();
                        g.bar_x = b.origin.x.as_f32();
                        g.bar_w = b.size.width.as_f32();
                        g.thumb = thumb;
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|me: &mut Dashboard, e: &gpui::MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    me.dd_drag_at(e.position.x.as_f32(), true, cx);
                }),
            );
        tbox = tbox.child(bar);
    }
    tbox.child(
        div()
            .flex()
            .flex_none()
            .items_baseline()
            .gap(u(8.))
            .h(u(30.))
            .pt(u(6.))
            .px(u(10.))
            .border_1()
            .border_color(hex(LINE2))
            .rounded_b(u(8.))
            .bg(hex(pal::PLAIN_SOFT))
            .font_weight(FontWeight::EXTRA_BOLD)
            .whitespace_nowrap()
            .overflow_hidden()
            .child(format!("計 {}", t.sum))
            .child(div().flex_1())
            .child(div().flex_none().text_size(u(12.)).font_weight(FontWeight::BOLD).text_color(hex(0x5d6b78)).child(t.sum_right.clone())),
    )
}

/// 下の段（一覧で開く ›・↓ Excel に出力・コピー・読んでいます…）。
fn foot(t: &Table, cx: &mut Cx) -> Div {
    let list = div()
        .flex()
        .flex_none()
        .items_center()
        .h(u(30.))
        .px(u(12.))
        .rounded(u(8.))
        .text_size(u(fs::SM))
        .font_weight(FontWeight::BOLD)
        .whitespace_nowrap()
        .child("一覧で開く ›");
    // 押せないときは色を抜く（今の画面の .btn-primary:disabled。字を薄くせず、押せそうに見せない）。訳は指を置くと出る
    let why = t.list_why.clone();
    let list = if t.list_here {
        press(list.bg(hex(pal::ACCENT)).text_color(hex(pal::ACCENT_INK)).hover(|s| s.bg(hex(0xd69720))), "dd-list", DdAct::List, cx)
    } else {
        list.bg(hex(pal::SURFACE_4)).text_color(hex(pal::DISABLED)).id("dd-list")
    };
    let list = list.tooltip(move |w, cx| gpui_component::tooltip::Tooltip::new(why.clone()).build(w, cx));
    let mut d = Row::new(div().flex().flex_none().items_center().gap(u(8.)).mt(u(2.)))
        .child(list, t.list_here.then(|| "dd-list".into()))
        .child(
            press(super::saved::excel_look(div().flex_none().h(u(30.)).px(u(12.)), crate::save::busy(cx)), "dd-xlsx", DdAct::Xlsx, cx),
            Some("dd-xlsx".into()),
        )
        .child(press(pv_btn("コピー", 30.).px(u(12.)), "dd-copy", DdAct::Copy, cx), Some("dd-copy".into()));
    if t.loading {
        d = d.child(div().text_size(u(12.)).text_color(hex(0x5d6b78)).child("読んでいます…"), None);
    }
    d.done()
}

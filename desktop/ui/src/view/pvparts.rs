//! 行・列・値で組み立てる部品（今の画面の lotlist-pivot.js と dashboard-editor.js が同じ字・同じ見た目で使う .pv-*）。
//! ダッシュボードの組む所（頭 de）と、一覧の集計表・グラフ（頭 pv）が同じ物を描く: カラムの欄・文の札・選ぶ欄・計算列の札・値の計算の段。
//! 見せる値は `model::compose`・`model::pcalc`。押した物は `Act` で画面（Host）へ返す。押す所の名前は「頭-…」（頭だけが違う）。

use super::dnd;
use crate::model::compose::{Chip, FRow, Fields, FxHead, FxLine, Opt, VChip};
use crate::model::dnd::Role;
use crate::model::pcalc::{Item, Out, DECS, QUICK};
use crate::probe::{self, Row};
use crate::theme::{fs, pal, u};
use crate::widgets::{alpha, drop_list, edit_field, hex, line, long_list, path_icon, select_group, select_list, select_opt};
use gpui::prelude::*;
use gpui::{div, AnyElement, Context, Div, Entity, FontWeight, SharedString, Stateful, Window};
use gpui_component::input::InputState;

/// 行・列・値の札の色（lotlist-pivot.css の --pv-row・--pv-col・--pv-val）と、使っているカラムの札の地と枠・枠の破線。
pub const PV_ROW: u32 = 0x2f7d78;
pub const PV_COL: u32 = 0x4a62b0;
pub const PV_VAL: u32 = 0x8f6418;
const USED_BG: u32 = 0xf3faf9;
const USED_LINE: u32 = 0x9fcbc5;
pub const SLOT_LINE: u32 = 0xb9c7d4;
/// 値の計算の段の色
pub const BAND_BG: u32 = 0xfbf3e4;
pub const BAND_LINE: u32 = 0xecdcbc;
pub const BAND_INK: u32 = 0x6b4a10;
pub const BAND_RULE: u32 = 0xe2cfa6;
pub const SEG_ON: u32 = 0x41525f;
pub const LABEL: u32 = 0x56616b;
pub const BAD_LINE: u32 = 0xc9564a;
pub const BAD_BG: u32 = 0xfdf1ef;
pub const BAD_INK: u32 = 0xa5372c;

/// 押した物。
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    /// 行・列・値の札（役・列か @lots・@count）
    Add(String, String),
    /// 役の無い札（稼働の形の［色］など）
    Word(String),
    /// 段の札・値の札の ×
    X(String, usize),
    Mx(usize),
    Swap,
    /// 選ぶ欄を開く／閉じる・選びを選ぶ
    Sel(String),
    Pick(String, String),
    /// カラムの検索の字を消す
    ClearSearch,
    /// 計算列: 作る・まとまりを畳む／開く・自分で作った列を直す・読めない式を直す
    FxNew,
    FxFold,
    FxOpen(String),
    FxFix(String),
    /// よく使う計算（値・計算）・小数（値・桁）
    Quick(usize, &'static str),
    Dec(usize, Option<u64>),
}

/// 組み立てる画面。
pub trait Host: dnd::Host {
    /// 押す所の名前の頭
    const SCOPE: &'static str;
    /// 計算列を作る口の字と、まとまりの添え書き
    /// カラムの［行］［列］［値］に、いつも枠を出すか（出さない画面は、指が乗った札だけ）
    const BOXED: bool = false;
    const FX_NEW: &'static str;
    const FX_SUB: &'static str;
    fn pv_act(&mut self, a: Act, window: &mut Window, cx: &mut Context<Self>);
    /// 開いている選ぶ欄の名前と、欄の選び
    fn pv_sel(&self) -> Option<&str>;
    fn pv_opts(&self, name: &str) -> (Vec<Opt>, String);
}

/// 押す所の名前（頭-名前=値）。
fn id<H: Host>(name: &str, v: &str) -> SharedString {
    format!("{}-{name}={v}", H::SCOPE).into()
}

pub fn press<H: Host>(d: Div, id: &str, a: Act, cx: &mut Context<H>) -> Stateful<Div> {
    d.id(SharedString::from(id.to_string()))
        .cursor_pointer()
        .on_click(cx.listener(move |me: &mut H, _: &gpui::ClickEvent, w: &mut Window, cx| me.pv_act(a.clone(), w, cx)))
}

fn hint(t: &str) -> Div {
    div().min_w_0().text_size(u(12.)).text_color(hex(pal::MUTED)).child(t.to_string())
}

/// 札の中の白い小さな選ぶ欄（.pv-chip select: 高さ 20・白・角 5・字 11.5 太字）。
fn chip_sel<H: Host>(me: &H, name: &str, label: &str, cx: &mut Context<H>) -> Stateful<Div> {
    let open = me.pv_sel() == Some(name);
    let mut d = div()
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .gap(u(3.))
        .h(u(20.))
        .px(u(4.))
        .rounded(u(5.))
        .bg(alpha(0xffffff, 0.92))
        .text_size(u(11.5))
        .font_weight(FontWeight::BOLD)
        .text_color(hex(if name.contains("-show") { pal::H_META } else { pal::INK }))
        .max_w(u(7.5 * 11.5 + 16.))
        .child(line(label.to_string()))
        .child(div().flex_none().text_size(u(9.)).text_color(hex(pal::MUTED)).child(if open { "▴" } else { "▾" }));
    if open {
        if let Some(l) = pick_list(me, name, 20., cx) {
            d = d.child(div().absolute().left_0().top_full().mt(u(2.)).child(l));
        }
    }
    dnd::keep_down(press(d, name, Act::Sel(name.to_string()), cx))
}

/// 開いている選ぶ欄の選びの並び（押す名前は「opt:欄の名前|値」）。
/// 開いている長い選びの、欄の名前と送った所。
#[derive(Default)]
struct Picked(String, gpui::ScrollHandle);

impl gpui::Global for Picked {}

/// これより多い選びは、送り棒を付けて送る。
const LONG: usize = 10;

pub fn pick_list<H: Host>(me: &H, name: &str, h: f32, cx: &mut Context<H>) -> Option<AnyElement> {
    let (list, cur) = me.pv_opts(name);
    if list.is_empty() {
        return None;
    }
    let mut rows = Row::new(div().flex().flex_col());
    let mut group: Option<String> = None;
    for (k, n, off, g) in &list {
        if g.is_some() && *g != group {
            group = g.clone();
            rows = rows.child(select_group(g.clone().unwrap_or_default()), None);
        }
        let id = format!("opt:{name}|{k}");
        let o = select_opt(n.clone(), *k == cur);
        if *off {
            rows = rows.child(o.opacity(0.45), None);
        } else {
            rows = rows.child(press(o, &id, Act::Pick(name.to_string(), k.clone()), cx), Some(id.into()));
        }
    }
    let key = name.to_string();
    // 長い並び（月など）は、続きがあるのが見えるように送り棒を出す
    let rows = if list.len() > LONG {
        let kept = cx.default_global::<Picked>();
        if kept.0 != name {
            *kept = Picked(name.to_string(), Default::default());
        }
        let at = kept.1.clone();
        long_list(div().id("pv-pick-rows").child(rows.done()), &at, 312.)
    } else {
        rows.done()
    };
    let body = select_list()
        .id("pv-pick")
        .min_w(u(160.))
        .occlude()
        .text_color(hex(pal::INK))
        .font_weight(FontWeight::NORMAL)
        .on_mouse_down_out(cx.listener(move |me: &mut H, e: &gpui::MouseDownEvent, w, cx| {
            // 欄の上の押下は欄の側（開く／閉じる）に任せる
            let on_box = cx.try_global::<probe::Probes>().and_then(|p| p.0.get(&key).copied()).is_some_and(|b| b.contains(&e.position));
            if !on_box && me.pv_sel() == Some(key.as_str()) {
                me.pv_act(Act::Sel(key.clone()), w, cx);
            }
        }))
        .child(rows);
    Some(drop_list(h, body, 5))
}

/// 札を置く枠（.pv-slot: 高さ 32 から・破線の枠・薄い地）。
pub fn slot() -> Div {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(u(4.))
        .min_h(u(32.))
        .py(u(2.))
        .px(u(6.))
        .rounded(u(8.))
        .border(u(1.5))
        .border_dashed()
        .border_color(hex(SLOT_LINE))
        .bg(hex(pal::SURFACE_1))
}

pub fn ph(t: &str) -> Div {
    div().text_size(u(12.)).text_color(hex(pal::MUTED)).child(t.to_string())
}

/// 丸い札（.pv-chip: 高さ 26・地の色・白い字・右に ×）。
pub fn pv_chip(bg: u32) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(u(4.))
        .h(u(26.))
        .pl(u(9.))
        .pr(u(3.))
        .max_w(u(280.))
        .rounded(u(999.))
        .bg(hex(bg))
        .text_size(u(fs::SM))
        .font_weight(FontWeight::EXTRA_BOLD)
        .text_color(hex(pal::ON_FILL))
        .whitespace_nowrap()
}

/// ƒx の印（.fx-mark: 22×18・藍の地・白い斜めの字）。
pub fn fx_mark(bad: bool) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .w(u(22.))
        .h(u(18.))
        .rounded(u(5.))
        .bg(hex(if bad { 0x7d8996 } else { pal::H_INPUT }))
        .text_color(hex(pal::ON_FILL))
        .text_size(u(11.))
        .font_weight(FontWeight::EXTRA_BOLD)
        .italic()
        .child("ƒx")
}

/// 元の列の見出し（.fx-head.is-raw）。
fn raw_head() -> Div {
    div()
        .flex()
        .items_baseline()
        .gap(u(6.))
        .pt(u(8.))
        .pb(u(2.))
        .child(div().text_size(u(13.)).font_weight(FontWeight::BOLD).child("元の列"))
        .child(div().text_size(u(11.5)).text_color(hex(pal::MUTED)).child("データの列"))
}

fn none_line(t: &str) -> Div {
    div().p(u(8.)).text_color(hex(pal::MUTED)).child(t.to_string())
}

/// 札の × の形。
pub fn x_mark() -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(u(20.))
        .rounded(u(999.))
        .text_size(u(13.))
        .hover(|s| s.bg(alpha(0xffffff, 0.25)))
        .child("×")
}

fn chip_x<H: Host>(id: &str, a: Act, cx: &mut Context<H>) -> Stateful<Div> {
    dnd::keep_down(press(x_mark(), id, a, cx))
}

/// カラムの欄の 1 行（.pv-f: 名前と添え書き・行・列・値の札 26 ずつ）。札は押した形だけ色を付け、ほかは指を置くまで枠を出さない。
/// 行は引いて右の文の枠へ置ける（置ける役は押せる札〈行・列・値〉と同じ）。
fn field_row<H: Host>(me: &H, r: &FRow, cx: &mut Context<H>) -> Div {
    let bad = r.fx.as_ref().is_some_and(|x| x.bad);
    let bg = if r.used {
        USED_BG
    } else if r.special || bad {
        pal::SURFACE_2
    } else {
        pal::SURFACE
    };
    let group = SharedString::from(format!("pv-f-{}", r.key));
    let roles: Vec<Role> = Role::ALL.into_iter().zip(&r.btns).filter(|(_, b)| b.is_some() && r.word.is_none()).map(|(x, _)| x).collect();
    let row_box = dnd::field(div(), me.dnd(), (H::SCOPE, &r.key), roles, &r.name, cx);
    let card = row_box
        .flex()
        .flex_col()
        .py(u(4.))
        .px(u(6.))
        .rounded(u(7.))
        .border_1()
        .border_color(hex(if r.used { USED_LINE } else { pal::LINE_SOFT }))
        .bg(hex(bg))
        .group(group.clone())
        .when(r.off && r.fx.is_none(), |d| d.opacity(0.62));
    let mut row = Row::new(div().flex().items_center().gap(u(3.)));
    let b = div()
        .min_w_0()
        .text_size(u(12.5))
        .font_weight(FontWeight::BOLD)
        .line_height(gpui::relative(1.25))
        .line_clamp(2)
        .text_ellipsis()
        .child(r.name.clone());
    row = match &r.fx {
        // 計算列: ƒx の印・名前・自分で作った列は直す ✎（式は 2 段目）
        Some(x) => {
            let mut n = Row::new(div().flex().flex_1().items_center().gap(u(6.)).min_w_0())
                .child(fx_mark(bad), None)
                .child(b.when(bad, |d| d.text_color(hex(pal::MUTED))), None);
            if x.mine {
                n = n.child(fx_edit(&r.key, cx), Some(id::<H>("calcopen", &r.key)));
            }
            row.child(n.done(), None)
        }
        // 決まった段の札: 説明はボタンの下の、札の幅いっぱい（折り返して全部見せる）
        None if r.special => row.child(div().flex_1().min_w_0().child(b), None),
        None => {
            let sub = line(r.sub.clone()).text_size(u(11.)).text_color(hex(pal::MUTED));
            row.child(div().flex().flex_col().flex_1().min_w_0().child(b).child(sub), None)
        }
    };
    let ops = r.word.is_some();
    for (k, (role, word, color)) in [("rows", "行", PV_ROW), ("cols", "列", PV_COL), ("vals", "値", PV_VAL)].into_iter().enumerate() {
        // 稼働の形の札は 1 つ（字は［色］）: 行・列の空きも置かない
        if ops && r.btns[k].is_none() {
            continue;
        }
        // （色は行の札の緑。今の画面の .r-rows）
        let (word, color) = r.word.map_or((word, color), |w| (w, PV_ROW));
        let Some(on) = r.btns[k] else {
            row = row.child(div().flex_none().w(u(26.)), None);
            continue;
        };
        let g = group.clone();
        let b = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(u(26.))
            .h(u(22.))
            .rounded(u(5.))
            .border_1()
            .text_size(u(11.))
            .font_weight(FontWeight::BOLD)
            .child(word);
        // 指が乗った形の決まりは、押してある時（塗り）も持たせる（変えない形で）。gpui は字の色を前に覚えた「乗っている」で描き、
        // 決まりの無い間は覚えを更新しない。行に入れた（押した）後に札を外すと、指が離れていても字だけ濃く残っていた（作った後の採点で見つけた）
        let b = if on {
            b.bg(hex(color)).border_color(hex(color)).text_color(hex(pal::ON_FILL)).hover(|s| s)
        } else {
            let b = if H::BOXED { b.bg(hex(pal::SURFACE)).border_color(hex(pal::LINE)) } else { b.border_color(gpui::transparent_black()) };
            b.text_color(hex(pal::MUTED))
                .group_hover(g, |s| s.bg(hex(pal::SURFACE)).border_color(hex(pal::LINE)))
                .hover(|s| s.text_color(hex(pal::INK)).border_color(hex(pal::H_INPUT)))
        };
        let (name, a) = if ops {
            (id::<H>(if r.word == Some("キー") { "okeyp" } else { "opick" }, &r.key), Act::Word(r.key.clone()))
        } else {
            (id::<H>("add", &format!("{role}|{}", r.key)), Act::Add(role.into(), r.key.clone()))
        };
        // ボタンの上で押しても引き始めない（今の画面の pivot-dnd.js: button は掴まない）
        row = row.child(dnd::keep_down(press(b, &name, a, cx)), Some(name));
    }
    let card = card.child(row.done());
    let sub = |t: &String| div().text_size(u(11.)).line_height(gpui::relative(1.35)).text_color(hex(pal::MUTED)).child(t.clone());
    let card = card.when(r.special && r.fx.is_none(), |d| d.child(sub(&r.sub)));
    match &r.fx {
        Some(x) => card.child(fx_line(&r.key, x, cx)),
        None => card,
    }
}

/// 計算列のまとまりの見出し（.fx-head: ƒx の印・計算列 n・畳む／開く・添え書き・このパネルだけの列を作る口）。
fn fx_head<H: Host>(f: &FxHead, cx: &mut Context<H>) -> Div {
    let new = format!("{}-calcnew", H::SCOPE);
    let link =
        |t: &str| div().flex_none().text_size(u(12.)).font_weight(FontWeight::BOLD).text_color(hex(pal::H_INPUT)).child(t.to_string());
    let add = press(link(H::FX_NEW).underline(), &new, Act::FxNew, cx);
    let mut top = Row::new(div().flex().items_center().gap(u(6.))).child(fx_mark(false), None);
    if f.n + f.bad == 0 {
        return top.child(add, Some(new.into())).done().py(u(6.));
    }
    let n = div()
        .flex_none()
        .px(u(7.))
        .rounded(u(9.))
        .bg(hex(pal::INPUT_SOFT))
        .text_size(u(11.5))
        .font_weight(FontWeight::BOLD)
        .text_color(hex(pal::H_INPUT))
        .child(f.n.to_string());
    top = top
        .child(div().text_size(u(13.)).font_weight(FontWeight::BOLD).child("計算列"), None)
        .child(n, None)
        .child(div().flex_1(), None)
        .child(press(link(if f.folded { "開く ▾" } else { "畳む ▴" }), "fx-fold", Act::FxFold, cx), Some("fx-fold".into()));
    div()
        .flex()
        .flex_col()
        .gap(u(2.))
        .pt(u(6.))
        .pb(u(2.))
        .border_t_1()
        .border_color(hex(pal::LINE_SOFT))
        .child(top.done())
        .child(div().text_size(u(11.5)).text_color(hex(pal::MUTED)).child(f.sub(H::FX_SUB)))
        .child(Row::new(div().flex()).child(add, Some(new.into())).done())
}

/// 計算列の札の 2 段目（.fx-l: 式と種類。読めない式は理由と直す口）。
fn fx_line<H: Host>(name: &str, x: &FxLine, cx: &mut Context<H>) -> Div {
    let d = div().pl(u(28.)).text_size(u(11.5)).text_color(hex(pal::MUTED));
    if !x.bad {
        // 式は 2 行まで（続きは …）。種類はいつも次の行（折り返した行が「·」で始まらない）
        let code = div()
            .line_clamp(2)
            .text_ellipsis()
            .font_family(crate::theme::mono_font())
            .text_color(hex(pal::INK))
            .child(format!("= {}", x.formula));
        return d.child(code).child(line(x.kind.clone()));
    }
    let d = d.flex().flex_wrap().items_center().gap(u(4.));
    let (key, a) =
        if x.mine { (id::<H>("calcopen", name), Act::FxOpen(name.into())) } else { (id::<H>("fxfix", name), Act::FxFix(name.into())) };
    let fix = div().font_weight(FontWeight::BOLD).text_color(hex(pal::H_INPUT)).underline().child(x.fix());
    d.child(div().font_weight(FontWeight::BOLD).text_color(hex(0xa33a1c)).child("式が読めません"))
        .child("·")
        .child(dnd::keep_down(press(fix, &key, a, cx)))
}

/// 自分で作った列の名前の横の ✎（直す）。
fn fx_edit<H: Host>(name: &str, cx: &mut Context<H>) -> Stateful<Div> {
    let d = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(u(20.))
        .rounded(u(5.))
        .hover(|s| s.bg(hex(pal::INPUT_SOFT)))
        .child(path_icon("M4 16l1-4 8-8 3 3-8 8zM11 6l3 3", 14., hex(pal::H_INPUT)));
    dnd::keep_down(press(d, &id::<H>("calcopen", name), Act::FxOpen(name.into()), cx))
}

/// 行・列の枠（.pv-slot: 札が無ければ案内の字）。
pub fn dim_slot<H: Host>(me: &H, r: Role, chips: &[Chip], ph_text: &str, cx: &mut Context<H>) -> Div {
    let role = r.key();
    let mut d = Row::new(dnd::slot(slot(), me.dnd(), H::SCOPE, r));
    if chips.is_empty() {
        d = d.child(ph(ph_text), None);
    }
    let bg = if r == Role::Rows { PV_ROW } else { PV_COL };
    for (i, c) in chips.iter().enumerate() {
        let mut ch = dnd::chip(pv_chip(bg), me.dnd(), (H::SCOPE, r, i), &c.name, bg, cx).child(div().child(line(c.name.clone())), None);
        if let Some(p) = &c.part {
            let name = format!("{}-part={role}:{i}", H::SCOPE);
            ch = ch.child(chip_sel(me, &name, p, cx), Some(name.clone().into()));
        }
        let x = format!("{}-x={role}:{i}", H::SCOPE);
        ch = ch.child(chip_x(&x, Act::X(role.into(), i), cx), Some(x.clone().into()));
        d = d.child(ch.done(), Some(dnd::chip_name(H::SCOPE, r, i).into()));
    }
    d.done()
}

/// 値の札（名前・集計のしかた・決める数の欄 pars・表し方・×。× の無い札は引けない）。
pub fn val_chip<H: Host>(me: &H, m: &VChip, pars: Vec<(AnyElement, SharedString)>, can_x: bool, cx: &mut Context<H>) -> Div {
    let i = m.i;
    // p%点・Cpk の欄がある札は幅の上限を広げる（280 のままだと欄が札の外へはみ出し、行が折り返さない。今の画面は札が縮んで名前が消える）
    let wide = if m.par.is_empty() { 280. } else { 520. };
    let bg = if m.base { 0x5c6b78 } else { PV_VAL };
    let ch = pv_chip(bg).max_w(u(wide));
    // 合わせるデータの値は 1 つに決まっている: つまむ印も × も出さない（can_x が偽）
    let ch = if can_x { dnd::chip(ch, me.dnd(), (H::SCOPE, Role::Vals, i), &m.name, bg, cx) } else { Row::new(ch) };
    let mut ch = ch.child(div().child(line(m.name.clone())), None);
    if let Some(a) = &m.agg {
        let name = format!("{}-agg={i}", H::SCOPE);
        ch = ch.child(chip_sel(me, &name, a, cx), Some(name.clone().into()));
    }
    for (el, id) in pars {
        ch = ch.child(dnd::keep_down(div().child(el)), Some(id));
    }
    if !m.show.is_empty() {
        let name = format!("{}-show={i}", H::SCOPE);
        ch = ch.child(chip_sel(me, &name, &m.show, cx), Some(name.clone().into()));
    }
    if !can_x {
        return ch.done();
    }
    let x = format!("{}-mx={i}", H::SCOPE);
    ch.child(chip_x(&x, Act::Mx(i), cx), Some(x.clone().into())).done()
}

/// 行と列を入れ替える札（列に段が無い間は押せない: 入れ替えると行が空になり、何も出ない）。
pub fn swap<H: Host>(on: bool, cx: &mut Context<H>) -> (AnyElement, Option<SharedString>) {
    let sw = div()
        .flex()
        .items_center()
        .gap(u(3.))
        .h(u(26.))
        .px(u(8.))
        .rounded(u(7.))
        .border_1()
        .border_color(hex(pal::LINE))
        .bg(hex(pal::SURFACE))
        .text_size(u(12.))
        .font_weight(FontWeight::BOLD)
        .child(div().text_size(u(14.)).text_color(hex(PV_COL)).child("⇄"))
        .child("入れ替え");
    if !on {
        return (sw.opacity(0.45).into_any_element(), None);
    }
    let id = format!("{}-swap", H::SCOPE);
    let d = sw.hover(|x| x.border_color(hex(PV_COL)).bg(hex(0xeef1fb)));
    (press(d, &id, Act::Swap, cx).into_any_element(), Some(id.into()))
}

/// 文の言葉（「ごとに、」「別の」「を出す」）。
pub fn words(t: &str) -> Div {
    div().flex_none().font_weight(FontWeight::BOLD).text_color(hex(pal::H_META)).whitespace_nowrap().child(t.to_string())
}

/// カラムを検索する欄（字があるときだけ、右の端に消す ×）。
pub fn search_box<H: Host>(st: &Entity<InputState>, ring: bool, cx: &mut Context<H>) -> Div {
    let search = div().relative().child(edit_field(st, 28., 12.5, ring, false).pr(u(26.)));
    let id = format!("{}-searchx", H::SCOPE);
    if st.read(cx).value().is_empty() {
        search.child(div().absolute().left(u(9.)).top(u(5.)).text_size(u(12.5)).text_color(hex(pal::MUTED)).child("カラムを検索"))
    } else {
        // 字があるときだけ、右の端に消す ×（藍の太字。札の × と同じ大きさ）
        let x = div()
            .flex()
            .items_center()
            .justify_center()
            .size(u(20.))
            .rounded(u(999.))
            .text_size(u(14.))
            .font_weight(FontWeight::BOLD)
            .text_color(hex(pal::H_INPUT))
            .hover(|s| s.bg(hex(pal::INPUT_SOFT)));
        search.child(div().absolute().right(u(4.)).top(u(4.)).child(press(x.child("×"), &id, Act::ClearSearch, cx)))
    }
}

/// カラムの欄の並び（決まった札・計算列の見出しと列・元の列）。
pub fn field_list<H: Host>(me: &H, fields: Option<&Fields>, cx: &mut Context<H>) -> Div {
    let mut list = Row::new(div().flex().flex_col().gap(u(4.)).pr(u(2.)));
    match fields {
        Some(Fields::Wait) | None => list = list.child(none_line("カラムを読んでいます…"), None),
        Some(Fields::Err(e)) => list = list.child(none_line(e), None),
        Some(Fields::Rows { rows, fx, fx_at, raw_at, hint: h }) => {
            // 計算列の見出し（作る口）は、当たる列が無いときも残す。下に札の使い方（稼働の形）
            for (i, r) in rows.iter().map(Some).chain([None]).enumerate() {
                if i == *fx_at {
                    if let Some(f) = fx {
                        list = list.child(fx_head(f, cx), None);
                    }
                    if !h.is_empty() {
                        list = list.child(hint(h).pt(u(2.)).pb(u(4.)).line_height(gpui::relative(1.5)), None);
                    }
                }
                let Some(r) = r else { break };
                if Some(i) == *raw_at {
                    list = list.child(raw_head(), None);
                }
                let f = field_row(me, r, cx);
                list = list.child(f, Some(id::<H>("f", &r.key)));
            }
            if rows.is_empty() {
                list = list.child(none_line("当たるカラムがありません"), None);
            }
        }
    }
    list.done()
}

/// 変わり方の丸薬（.pc-out: 前 → 後・前が分からなければ「計 後」）。
fn out_pill(o: &Out) -> Div {
    let p = div()
        .flex()
        .flex_none()
        .items_center()
        .gap(u(5.))
        .px(u(10.))
        .py(u(2.))
        .rounded(u(999.))
        .bg(hex(pal::LL_PALE))
        .text_color(hex(pal::LL_TEAL_DARK))
        .font_weight(FontWeight::BOLD);
    match &o.before {
        Some(b) => p.child(b.clone()).child(div().font_weight(FontWeight::NORMAL).text_color(hex(LABEL)).child("→")).child(o.after.clone()),
        None => p.child(format!("計 {}", o.after)),
    }
}

/// よく使う計算の札（.pc-q: 丸薬・高さ 24・当てている札は琥珀の地）。作った数の式に名前を差し込む札も同じ形。
pub fn quick_btn(t: &str, on: bool) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .h(u(24.))
        .px(u(8.))
        .rounded(u(999.))
        .border_1()
        .border_color(hex(if on { PV_VAL } else { pal::LINE }))
        .bg(hex(if on { PV_VAL } else { pal::SURFACE }))
        .font_family(crate::theme::mono_font())
        .text_size(u(12.))
        .text_color(hex(if on { pal::ON_FILL } else { pal::INK }))
        .when(!on, |d| d.hover(|s| s.border_color(hex(PV_VAL)).text_color(hex(BAND_INK))))
        .child(t.to_string())
}

/// 選びの並び（.pc-dec・.pc-head: 枠・角 7）。枠で子を切らない（切ると、送る箱の外にある子の押す所の切り抜きが空になる）。
/// 角は端の子が丸める（seg_btn）。
pub fn seg_box() -> Div {
    div().flex().flex_none().rounded(u(7.)).border_1().border_color(hex(pal::LINE)).bg(hex(pal::SURFACE))
}

/// 選びの並びの k 番目（n 個のうち。高さ 24・12px・太くしない・選んだ札は濃い灰）。左の線は 2 つ目から・端の子は枠の内の角で丸める。
pub fn seg_btn(t: &str, on: bool, k: usize, n: usize) -> Div {
    const IN: f32 = 6.;
    div()
        .when(k == 0, |d| d.rounded_l(u(IN)))
        .when(k + 1 == n, |d| d.rounded_r(u(IN)))
        .flex()
        .items_center()
        .h(u(24.))
        .px(u(7.))
        .text_size(u(12.))
        .bg(hex(if on { SEG_ON } else { pal::SURFACE }))
        .text_color(hex(if on { pal::ON_FILL } else { pal::H_META }))
        .when(k > 0, |d| d.border_l_1().border_color(hex(pal::LINE)))
        .when(!on, |d| d.hover(|s| s.bg(hex(pal::SURFACE_1))))
        .child(t.to_string())
}

/// 値の計算の段の箱（.pc-band）。
pub fn band_box() -> Div {
    div()
        .flex()
        .flex_col()
        .gap(u(6.))
        .px(u(10.))
        .py(u(7.))
        .rounded(u(10.))
        .border_1()
        .border_color(hex(BAND_LINE))
        .bg(hex(BAND_BG))
        .text_size(u(12.5))
}

/// 段の見出し。
pub fn band_title() -> Div {
    div().flex_none().text_size(u(12.)).font_weight(FontWeight::EXTRA_BOLD).text_color(hex(BAND_INK)).child("値の計算")
}

/// 値 1 つの段の、どの画面にもある所（名前・式の欄・変わり方・よく使う計算・小数の桁）。name_w … 名前の欄の幅（値の段で縦にそろえる。0 は字の幅）。
pub fn band_item<H: Host>(it: &Item, st: &Entity<InputState>, (ring, name_w): (bool, Option<f32>), cx: &mut Context<H>) -> Row {
    let i = it.i;
    let mut r = Row::new(div().flex().flex_wrap().items_center().gap_x(u(8.)).gap_y(u(4.)));
    r = r.child(
        div()
            .flex_none()
            .font_weight(FontWeight::EXTRA_BOLD)
            .min_w(u(name_w.unwrap_or(0.)))
            .text_color(hex(pal::INK))
            .child(it.name.clone()),
        None,
    );
    let mut ex = edit_field(st, 26., 13., ring, false).w(u(92.)).flex_none();
    if it.bad.is_some() {
        ex = ex.border_color(hex(BAD_LINE)).bg(hex(BAD_BG));
    }
    r = r.child(ex, Some(probe::id("pc-in", Some(&i.to_string()))));
    let said = if let Some(e) = &it.bad {
        Some(div().flex_none().font_weight(FontWeight::BOLD).text_color(hex(BAD_INK)).child(e.clone()))
    } else {
        it.out.as_ref().map(out_pill)
    };
    // 値を縦に並べる所（名の幅をそろえる所）は、札と桁の欄も縦にそろうように、計算の前後と知らせを右の端に
    let (mid, end) = if name_w.is_some() { (None, said) } else { (said, None) };
    r = r.children(mid.map(|d| (d, None)));
    // よく使う計算（押すと当てる・当てている札をもう一度押すと外す）
    let mut qs = Row::new(div().flex().flex_none().gap(u(4.)));
    for q in QUICK {
        let on = it.quick.as_deref() == Some(q);
        let id = probe::id("pc-q", Some(&format!("{i}:{q}")));
        qs = qs.child(press(quick_btn(q, on), &id, Act::Quick(i, q), cx), Some(id));
    }
    r = r.child(qs.done(), None);
    // 小数の桁（自動・整数・1桁・2桁・3桁）
    let mut decs = Row::new(seg_box());
    for (k, (dg, t)) in DECS.iter().enumerate() {
        let key = dg.map(|d| d.to_string()).unwrap_or_default();
        let id = probe::id("pc-dec", Some(&format!("{i}:{key}")));
        decs = decs.child(press(seg_btn(t, it.dec == *dg, k, DECS.len()), &id, Act::Dec(i, *dg), cx), Some(id));
    }
    let dg = div().flex().flex_none().items_center().gap(u(6.)).child(div().text_color(hex(LABEL)).child("小数")).child(decs.done());
    r.child(dg, None).children(end.map(|d| (d, None)))
}

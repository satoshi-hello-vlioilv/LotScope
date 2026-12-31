//! パネルを絞る面（今の画面の .df-pop: 460・見出し〈状態の点と字〉・絞っている列の札・設備／期間／値・条件の畳める段・すべて外す／完了）と、
//! その中に埋め込む「値で絞る」部品（.vf-embed: 検索・（すべて選択）と値のチェックの並び〈件数の帯〉・条件で絞る・この列の絞り込みを外す）。
//! 描く物は見せる値（model::dfilter::DfPop・model::vfilter::VfView）で決まっていて、ここは描いて押した物を返すだけ。
//! 押せる物の名前（probe）は今の画面の data-* の印と同じ字（df-sec=eq・vf-v=CR1 など）。選ぶ欄は名前の欄を押すと下に選びが開き、
//! 選びは「opt:欄の名前|値」。浮かぶ「値で絞る」の面（.vf-pop。組む所の条件）も、同じ部品で描く（vf_pop）。

use super::dash::{Dashboard, Fields, PopAct};
use crate::model::dfilter::{DfPop, Opts, Sec};
use crate::model::vfilter::{self as vfm, Bit, Check, PopView, Vf, VfView};
use crate::probe::{self, Row};
use crate::theme::{pal, u};
use crate::widgets::{
    checkbox_in, drop_list, ghost_btn, ghost_off, hex, line, link_btn, plain_field, pop_box, primary_btn, primary_btn_off, ringed,
    select_box, select_group, select_list, select_opt,
};
use gpui::prelude::*;
use gpui::{div, Context, Div, Entity, EntityId, FontWeight, SharedString, Window};
use gpui_component::input::InputState;

/// 「値で絞る」の部品を置く画面（ダッシュボード・一覧）。押した物を受ける。
pub trait Host: Sized + 'static {
    fn vf_act(&mut self, a: DfAct, window: &mut Window, cx: &mut Context<Self>);
}

impl Host for Dashboard {
    fn vf_act(&mut self, a: DfAct, window: &mut Window, cx: &mut Context<Self>) {
        self.pop_act(PopAct::Df(a), window, cx)
    }
}

/// 部品の打つ欄（値を検索・条件の値 2 つ）と、いま入っている欄。
pub struct Typed<'a> {
    pub search: &'a Entity<InputState>,
    pub cv: &'a [Entity<InputState>; 2],
    pub focused: Option<EntityId>,
}

impl Typed<'_> {
    fn ring(&self, st: &Entity<InputState>) -> bool {
        self.focused == Some(st.entity_id())
    }

    /// 打つ欄（焦点の輪は、面のほかの部品と同じ藍緑）。
    fn field(&self, st: &Entity<InputState>) -> Div {
        let d = plain_field(st, 30., 13., false);
        if self.ring(st) {
            ringed(d, pal::H_XFER)
        } else {
            d
        }
    }
}

pub(super) fn typed(f: &Fields) -> Typed<'_> {
    Typed { search: &f.search, cv: &f.cv, focused: f.focused }
}

/// 部品の値を打つ欄へ写す（欄の案内と、値の要らない比べ方で打てなくするのも）。
pub fn sync_fields<H: 'static>(
    search: &Entity<InputState>,
    cv: &[Entity<InputState>; 2],
    v: Option<&Vf>,
    window: &mut Window,
    cx: &mut Context<H>,
) {
    let text = v.map(|v| v.search.clone()).unwrap_or_default();
    let conds: Vec<(String, String)> = v.map(|v| v.conds.iter().map(|c| (c.value.clone(), c.op.clone())).collect()).unwrap_or_default();
    search.update(cx, |s, cx| {
        if s.value() != text {
            s.set_value(text, window, cx);
        }
    });
    for (i, st) in cv.iter().enumerate() {
        let (val, op) = conds.get(i).cloned().unwrap_or_default();
        st.update(cx, |s, cx| {
            if s.value() != val {
                s.set_value(val, window, cx);
            }
            let hint = if vfm::rel_unit(&op).is_some() {
                "数（例: 7）"
            } else if vfm::is_text_op(&op) {
                "値（* ? が使えます）"
            } else {
                "値"
            };
            s.set_placeholder(hint, window, cx);
            s.set_disabled(vfm::no_value_op(&op), cx);
        });
    }
}

/// 部品の中で押した物を、部品の状態へ。
pub fn press_vf(x: &mut Vf, a: VfAct) {
    match a {
        VfAct::All(on) => x.toggle_all(on),
        VfAct::V(v, on) => x.toggle(&v, on),
        VfAct::AddMode(on) => x.add = on,
        VfAct::CTog => x.cond_toggle(),
        VfAct::CAdd => x.cond_add(),
        VfAct::CDel(i) => x.cond_del(i),
        VfAct::Clear => x.clear(),
    }
}

/// 打つ欄の字を部品の状態へ（which … 条件の番号。無ければ値の検索）。変わったら true。
pub fn type_vf(v: &mut Vf, which: Option<usize>, text: String) -> bool {
    match which {
        None if v.search != text => v.set_search(&text),
        Some(i) => match v.conds.get_mut(i) {
            Some(c) if c.value != text => c.value = text,
            _ => return false,
        },
        _ => return false,
    }
    true
}

type Cx<'a> = Context<'a, Dashboard>;

/// 値で絞る部品の中で押した物（eq: 設備の段の部品か）。
#[derive(Clone, Debug, PartialEq)]
pub enum VfAct {
    /// （すべて選択）・値 1 つ・「いまの選びに足す」
    All(bool),
    V(String, bool),
    AddMode(bool),
    /// 条件で絞るを開く・閉じる／足す／外す
    CTog,
    CAdd,
    CDel(usize),
    /// この列の絞り込みを外す
    Clear,
}

/// 面の中で押した物（今の画面の onClick・onChange の data-df-*）。
#[derive(Clone, Debug, PartialEq)]
pub enum DfAct {
    /// 段を開く・畳む（data-df-sec）
    Sec(String),
    /// 完了・すべて外す
    Close,
    Clear,
    /// この PC の絞り込みを、組んだ条件へ移す（編集のとき。保存すると全員に効く）
    ToConds,
    /// 絞っている列の札を押す（その列を直す）・× で外す
    FCol(String),
    FDel(String),
    /// 選ぶ欄を開く・閉じる（欄の名前）と、選びを押す（欄の名前・値）
    Sel(String),
    Pick(String, String),
    Vf(bool, VfAct),
    /// 浮かぶ「値で絞る」の面の下のボタン（OK・キャンセル・絞り込みを外す）
    PopOk,
    PopCancel,
    /// 一覧の列の並べ替え（asc・desc・無し）
    Sort(&'static str),
    PopClear,
}

fn act<H: Host>(d: Div, name: &str, a: DfAct, cx: &mut Context<H>) -> gpui::Stateful<Div> {
    let id = SharedString::from(name.to_string());
    d.id(id).cursor_pointer().on_click(cx.listener(move |me: &mut H, _: &gpui::ClickEvent, w: &mut Window, cx| me.vf_act(a.clone(), w, cx)))
}

/// 選ぶ欄と、開いているときの選びの並び（groups: 段の見出しの字〈無ければ段なし〉）。
fn select(name: &str, opts: &[(String, String, String)], cur: &str, open: bool, cx: &mut Cx) -> Div {
    let label = opts.iter().find(|o| o.0 == cur).map(|o| o.1.clone()).unwrap_or_default();
    let mut col = Row::new(div().flex().flex_col().gap(u(4.)).min_w_0());
    col = col.child(act(select_box(label, open), name, DfAct::Sel(name.to_string()), cx), Some(probe::id(name, None)));
    if open {
        col = col.child(opt_list(name, opts, cur, cx), None);
    }
    col.done()
}

/// 選びの並びを欄（高さ 30）の下に浮かべた物。外を押したら並びだけ閉じる（欄の上は欄の側に任せる）。
fn float_list<H: Host>(name: &SharedString, opts: &[(String, String, String)], cur: &str, cx: &mut Context<H>) -> Div {
    let key = name.clone();
    let out = cx.listener(move |me: &mut H, e: &gpui::MouseDownEvent, w, cx| {
        if !super::listcond::pressed(&key, e, cx) {
            me.vf_act(DfAct::Sel(key.to_string()), w, cx);
        }
    });
    let list = opt_list(name, opts, cur, cx).occlude().on_mouse_down_out(out);
    div().absolute().left_0().top(u(32.)).child(drop_list(30., list, 5))
}

/// 選びの並び（段の見出し・選び。押す名前は「opt:欄の名前|値」）。
fn opt_list<H: Host>(name: &str, opts: &[(String, String, String)], cur: &str, cx: &mut Context<H>) -> gpui::Stateful<Div> {
    let mut list = Row::new(div().flex().flex_col());
    let mut group = "";
    for (k, n, g) in opts {
        if !g.is_empty() && g != group {
            list = list.child(select_group(g.clone()), None);
            group = g;
        }
        let id = format!("opt:{name}|{k}");
        list = list.child(act(select_opt(n.clone(), k == cur), &id, DfAct::Pick(name.to_string(), k.clone()), cx), Some(id.into()));
    }
    select_list().id(SharedString::from(format!("{name}-list"))).max_h(u(260.)).overflow_y_scroll().child(list.done())
}

fn plain(o: &Opts) -> Vec<(String, String, String)> {
    o.iter().map(|(k, n)| (k.clone(), n.clone(), String::new())).collect()
}

/// 段の見出し（.df-sech: ▾/▸・名前・右に要約〈効いていれば藍緑の太字〉）。
fn sec_head(k: &str, s: &Sec, cx: &mut Cx) -> gpui::Stateful<Div> {
    let d = div()
        .flex()
        .items_center()
        .gap(u(8.))
        .min_h(u(36.))
        .px(u(4.))
        .rounded(u(6.))
        .hover(|x| x.bg(hex(pal::SURFACE_2)))
        .child(div().flex_none().w(u(10.)).text_color(hex(pal::MUTED)).child(if s.open { "▾" } else { "▸" }))
        .child(div().flex_none().text_size(u(13.5)).font_weight(FontWeight::BOLD).child(s.name.clone()))
        .child(
            line(s.sum.clone())
                .flex_1()
                .text_right()
                .text_size(u(12.5))
                .text_color(hex(if s.on { pal::LL_TEAL_DARK } else { pal::MUTED }))
                .when(s.on, |x| x.font_weight(FontWeight::BOLD)),
        );
    act(d, &probe::id("df-sec", Some(k)), DfAct::Sec(k.to_string()), cx)
}

/// 埋め込みの箱（.df-eqvf・.df-vf: 余白 10・枠・左 3px の藍緑・角丸 8・淡い地。GPUI は辺ごとの枠の色を持たないので、左の帯を 1 本足す）。
fn embed_box(inner: impl IntoElement) -> Div {
    div()
        .flex()
        .rounded(u(8.))
        .border_1()
        .border_color(hex(pal::LINE))
        .bg(hex(pal::SURFACE_1))
        .overflow_hidden()
        .child(div().flex_none().w(u(2.)).bg(hex(pal::H_XFER)))
        .child(div().flex_1().min_w_0().p(u(10.)).child(inner))
}

/// 面（win_h は窓の高さ: 面の高さを窓に収め、中を送る）。
pub fn render(v: &DfPop, f: &Fields, win_h: f32, cx: &mut Cx) -> Div {
    // 見出し（.db-pophead: 題・状態〈点と字。効いていれば琥珀〉・説明）
    let status = div()
        .flex()
        .items_center()
        .gap(u(6.))
        .text_size(u(12.5))
        .text_color(hex(if v.on { pal::AMBER_INK } else { pal::MUTED }))
        .when(v.on, |x| x.font_weight(FontWeight::BOLD))
        .child(div().size(u(8.)).rounded(u(999.)).bg(hex(if v.on { pal::ACCENT } else { pal::FAINT })))
        .child(v.status.clone());
    let mut top = div().flex().flex_col().gap(u(8.)).flex_none().child(
        div()
            .flex()
            .flex_col()
            .gap(u(2.))
            .child(div().text_size(u(14.)).font_weight(FontWeight::BOLD).child("このパネルを絞る"))
            .child(status)
            .child(div().text_size(u(12.)).text_color(hex(pal::MUTED)).child("この PC だけの絞り込みです。変えるとすぐ効きます")),
    );
    if !v.chips.is_empty() {
        let mut chips = Row::new(div().flex().flex_wrap().gap(u(6.)));
        for c in &v.chips {
            let body = div()
                .flex()
                .items_center()
                .gap(u(6.))
                .min_w_0()
                .max_w(u(340.))
                .overflow_hidden()
                .whitespace_nowrap()
                .child(
                    div()
                        .flex_none()
                        .font_weight(FontWeight::BOLD)
                        .text_color(hex(if c.on { pal::LL_TEAL_DARK } else { pal::H_INPUT }))
                        .child(c.col.clone()),
                )
                .child(line(c.rest.clone()));
            let x = div().flex().items_center().justify_center().size(u(20.)).rounded(u(999.)).hover(|s| s.bg(hex(0xd5e2ef))).child("×");
            let fcol = probe::id("df-fcol", Some(&c.col));
            let fdel = probe::id("df-fdel", Some(&c.col));
            let chip = Row::new(
                div()
                    .flex()
                    .items_center()
                    .gap(u(6.))
                    .max_w_full()
                    .pl(u(9.))
                    .pr(u(2.))
                    .py(u(2.))
                    .rounded(u(999.))
                    .border_1()
                    .border_color(hex(if c.on { pal::H_XFER } else { 0xc7d5e6 }))
                    .bg(hex(if c.on { pal::LL_PALE } else { pal::INPUT_SOFT }))
                    .text_size(u(12.5)),
            )
            .child(act(body, &fcol, DfAct::FCol(c.col.clone()), cx), Some(fcol.clone()))
            .child(act(x, &fdel, DfAct::FDel(c.col.clone()), cx), Some(fdel.clone()))
            .done();
            chips = chips.child(chip, None);
        }
        top = top.child(chips.done());
    }
    if !v.err.is_empty() {
        top = top.child(div().text_size(u(12.5)).text_color(hex(0xa3322a)).child(v.err.clone()));
    }
    // 段（設備・期間・値と条件。開くのは 1 つ）
    let sec = || div().flex().flex_col().border_t_1().border_color(hex(pal::LINE_SOFT));
    let body = || div().flex().flex_col().gap(u(8.)).px(u(2.)).pt(u(2.)).pb(u(10.));
    let mut mid = div().id("df-mid").flex().flex_col().flex_1().min_h_0().overflow_y_scroll();
    let items_h = (win_h - 580.).clamp(100., 260.);
    if let Some(s) = &v.eq {
        let mut x = Row::new(sec()).child(sec_head("eq", s, cx), Some(probe::id("df-sec", Some("eq"))));
        if s.open {
            let inner = match &v.vf_eq {
                Some(vf) => vf_render(vf, true, true, v.sel.as_deref(), &typed(f), items_h, cx),
                None => div().text_size(u(12.5)).text_color(hex(pal::MUTED)).child("設備を数えています…"),
            };
            x = x.child(body().child(embed_box(inner)), None);
        }
        mid = mid.child(x.done());
    }
    if let Some((s, b)) = &v.per {
        let mut x = Row::new(sec()).child(sec_head("per", s, cx), Some(probe::id("df-sec", Some("per"))));
        if s.open {
            let open = |k: &str| v.sel.as_deref() == Some(k);
            let mut r = Row::new(div().flex().flex_wrap().items_start().gap(u(6.)));
            r = r.child(div().w(u(220.)).child(select("df-pkind", &plain(&b.kinds), &b.kind, open("df-pkind"), cx)), None);
            if let Some((_, unit)) = &b.n {
                r = r.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(u(4.))
                        .h(u(30.))
                        .child(plain_field(&f.pn, 30., 13., f.ring(&f.pn)).w(u(72.)))
                        .child(unit.clone()),
                    Some(probe::id("df-pn", None)),
                );
            }
            if let Some(cols) = &b.cols {
                r = r.child(div().w(u(150.)).child(select("df-pcol", &plain(cols), &b.col, open("df-pcol"), cx)), None);
            }
            x = x.child(body().child(r.done()), None);
        }
        mid = mid.child(x.done());
    }
    {
        let s = &v.val;
        let mut x = Row::new(sec()).child(sec_head("val", s, cx), Some(probe::id("df-sec", Some("val"))));
        if s.open {
            let mut b = body();
            b = match &v.cols {
                Some(cols) => b.child(select("df-col", &plain(cols), &v.col, v.sel.as_deref() == Some("df-col"), cx)),
                None => b.child(div().text_size(u(12.5)).text_color(hex(pal::MUTED)).child("カラムを読んでいます…")),
            };
            if let Some(vf) = &v.vf {
                b = b.child(embed_box(vf_render(vf, false, true, v.sel.as_deref(), &typed(f), items_h, cx)));
            }
            x = x.child(b, None);
        }
        mid = mid.child(x.done());
    }
    // 下のボタン（すべて外す・完了。面が窓より高く中を送るときも見えたまま）
    let clear = if v.clear { ghost_btn("すべて外す") } else { ghost_off("すべて外す") };
    let mut acts = Row::new(div().flex().flex_none().items_center().gap(u(6.)).pt(u(8.)).border_t_1().border_color(hex(pal::LINE_SOFT)));
    acts = if v.clear {
        acts.child(act(clear, "df-clear", DfAct::Clear, cx), Some(probe::id("df-clear", None)))
    } else {
        acts.child(clear, Some(probe::id("df-clear", None)))
    };
    // 外す（左）と進める・閉じる（右）を離す
    acts = acts.child(div().flex_1(), None);
    if v.to_conds {
        let id = probe::id("df-move", None);
        let word = "パネルの条件にする";
        let b = if v.clear {
            act(ghost_btn(word), "df-move", DfAct::ToConds, cx).into_any_element()
        } else {
            ghost_off(word).into_any_element()
        };
        acts = acts.child(b, Some(id));
    }
    acts = acts.child(act(ghost_btn("完了"), "df-close", DfAct::Close, cx), Some(probe::id("df-close", None)));
    pop_box(460.).max_h(u(win_h - 16.)).child(top).child(mid).child(acts.done())
}

/// 値で絞る部品のチェック（.vf-embed input[type=checkbox]: 15・藍緑）。
fn vf_check(on: bool, mixed: bool) -> Div {
    checkbox_in(on, mixed, false, pal::H_XFER, 15.)
}

/// 読み方の 1 行（字・太字・型の印）。
fn bits(bs: &[Bit]) -> Div {
    let mut d = div().flex().flex_wrap().items_center();
    for b in bs {
        d = d.child(match b {
            Bit::Text(t) => div().child(t.clone()),
            Bit::Bold(t) => div().font_weight(FontWeight::BOLD).text_color(hex(pal::LL_TEAL_DARK)).child(t.clone()),
            Bit::Code(t) => {
                div().px(u(4.)).rounded(u(3.)).bg(hex(0xdcecea)).font_weight(FontWeight::BOLD).text_color(hex(pal::INK)).child(t.clone())
            }
        });
    }
    d
}

/// 浮かぶ「値で絞る」の面（今の画面の ValueFilter.open の .vf-pop: 幅 356・見出し〈列と状態〉・部品・下のボタン）。
/// 窓が低いときは、値の並び（3 行まで）と条件（1 つ分まで。中を送る）だけが縮む。OK の行はいつも面の中に見える（前は高さを数で見積もり、
/// 条件を 2 つ開くと OK が面の下へはみ出した。版 3.194.0）。
pub fn vf_pop<H: Host>(v: &PopView, f: &Typed, win_h: f32, cx: &mut Context<H>) -> Div {
    // OK を押せない訳は、いつも空けてある見出しの右で言う（行を足すと値の並びが縮む〈採点 2026-12-gpui-g3-3a-filter〉）
    let (state, ink) =
        if v.ok { (v.state.clone(), pal::MUTED) } else { ("値を 1 つ以上選ぶと OK を押せます".into(), pal::WARN_INK) };
    let head = div()
        .flex()
        .items_baseline()
        .gap(u(8.))
        .min_w_0()
        .pb(u(6.))
        .border_b_1()
        .border_color(hex(pal::LINE_SOFT))
        .child(line(v.label.clone()).flex_1().text_size(u(14.)).font_weight(FontWeight::BOLD))
        .child(div().flex_none().text_size(u(12.)).text_color(hex(ink)).child(state));
    let mut foot = Row::new(div().flex().flex_none().items_center().gap(u(6.)).pt(u(4.)));
    let clear = ghost_btn("絞り込みを外す");
    foot = if v.clear {
        foot.child(act(clear, "vf-clear", DfAct::PopClear, cx), Some(probe::id("vf-clear", None)))
    } else {
        foot.child(ghost_off("絞り込みを外す"), Some(probe::id("vf-clear", None)))
    };
    foot = foot
        .child(div().flex_1(), None)
        .child(act(ghost_btn("キャンセル"), "vf-cancel", DfAct::PopCancel, cx), Some(probe::id("vf-cancel", None)));
    let ok = if v.ok { primary_btn("OK") } else { primary_btn_off("OK") }.min_w(u(72.)).justify_center();
    foot = if v.ok {
        foot.child(act(ok, "vf-ok", DfAct::PopOk, cx), Some(probe::id("vf-ok", None)))
    } else {
        foot.child(ok, Some(probe::id("vf-ok", None)))
    };
    pop_box(356.)
        .max_h(u((win_h - 16.).min(620.)))
        .child(head.flex_none())
        .children(v.list.as_ref().map(|l| of_list(l, cx)))
        .child(vf_render(&v.vf, false, false, v.sel.as_deref(), f, 300., cx).flex_shrink(1.).min_h_0())
        .child(foot.done())
}

/// 一覧の列だけの段: 並べ替え（押すとすぐ効く）と、この列の固定の条件。
fn of_list<H: Host>(l: &vfm::OfList, cx: &mut Context<H>) -> Div {
    let mut d = Row::new(div().flex().gap(u(6.)));
    for (dir, word) in [("asc", "▲ 小さい順"), ("desc", "▼ 大きい順"), ("", "並べ替えを外す")] {
        if dir.is_empty() && l.sort.is_empty() {
            continue;
        }
        let on = !dir.is_empty() && l.sort == dir;
        let b = div().flex().flex_1().items_center().justify_center().h(u(28.)).rounded(u(6.)).border_1().text_size(u(13.));
        let b = if on {
            b.bg(hex(pal::LL_PALE)).border_color(hex(pal::H_XFER)).text_color(hex(pal::LL_TEAL_DARK)).font_weight(FontWeight::BOLD)
        } else {
            b.bg(hex(pal::SURFACE_2)).border_color(hex(pal::LINE)).hover(|s| s.border_color(hex(pal::H_XFER)))
        };
        let id = probe::id("vf-sort", Some(dir));
        d = d.child(act(b.child(line(word)), &id, DfAct::Sort(dir), cx), Some(id));
    }
    let fixed = div().px(u(8.)).py(u(4.)).rounded(u(6.)).bg(hex(pal::AMBER_PALE)).text_color(hex(pal::AMBER_INK)).text_size(u(12.));
    let fixed = (!l.locked.is_empty()).then(|| fixed.child(format!("固定: {}", l.locked)));
    div().flex().flex_none().flex_col().gap(u(8.)).child(d.done()).children(fixed)
}

/// 値で絞る部品。eq: 設備の段の部品（押した物を DfAct::Vf(true, …) で返す）。embed: 面の中に埋め込む形（下に状態と「この列の絞り込みを外す」。
/// 浮かぶ面は状態を見出しに出し、外すのは下のボタン）。
#[allow(clippy::too_many_arguments)]
fn vf_render<H: Host>(v: &VfView, eq: bool, embed: bool, sel: Option<&str>, f: &Typed, items_h: f32, cx: &mut Context<H>) -> Div {
    let a = |x: VfAct| DfAct::Vf(eq, x);
    let mut out = div().flex().flex_col().gap(u(8.)).min_w_0();
    // 検索（検索しているあいだは「いまの選びに足す」）
    let mut search = Row::new(div().flex().flex_col().gap(u(4.)));
    search = search.child(f.field(f.search), Some(probe::id("vf-search", None)));
    if let Some(add) = v.add {
        let d = div()
            .flex()
            .items_center()
            .gap(u(6.))
            .text_size(u(12.))
            .text_color(hex(pal::MUTED))
            .child(vf_check(add, false))
            .child("いまの選びに足す");
        search = search.child(act(d, "vf-addmode", a(VfAct::AddMode(!add)), cx), Some(probe::id("vf-addmode", None)));
    }
    out = out.child(search.done().flex_none());
    // 値の並び（.vf-list: 枠・角丸 8。（すべて選択）の段と、値の行〈チェック・字・件数の帯と数〉）
    // 浮かぶ面では、低い窓のとき並びと条件が縮む（並びは 3 行ぶんまで）。埋め込みの形は面ごと送るので縮めない
    let fit = |d: Div, min: f32| if embed { d.flex_none() } else { d.flex_shrink(1.).min_h(u(min)) };
    let mut list = fit(div(), if v.wait || !v.err.is_empty() { 40. } else { 34. + 28. * v.rows.len().clamp(1, 3) as f32 + 6. })
        .flex()
        .flex_col()
        .rounded(u(8.))
        .border_1()
        .border_color(hex(pal::LINE))
        .overflow_hidden()
        .text_size(u(13.));
    if !v.err.is_empty() {
        list = list.child(div().p(u(10.)).text_color(hex(pal::DANGER)).child(v.err.clone()));
    } else if v.wait {
        list = list.child(div().p(u(10.)).text_color(hex(pal::MUTED)).child("値を数えています…"));
    } else {
        let head = div()
            .flex()
            .items_center()
            .gap(u(8.))
            .px(u(10.))
            .py(u(6.))
            .border_b_1()
            .border_color(hex(pal::LINE_SOFT))
            .bg(hex(pal::SURFACE_2))
            .font_weight(FontWeight::BOLD)
            .child(vf_check(v.all == Check::On, v.all == Check::Mixed))
            .child(v.all_label.clone());
        let all_on = v.all != Check::On;
        list = list.child(
            Row::new(div().flex_none()).child(act(head, "vf-all", a(VfAct::All(all_on)), cx), Some(probe::id("vf-all", None))).done(),
        );
        let mut items = Row::new(div().flex().flex_col());
        if v.rows.is_empty() {
            items = items.child(div().p(u(10.)).text_color(hex(pal::MUTED)).child("当たる値がありません"), None);
        }
        for r in &v.rows {
            let ink = if r.zero { pal::FAINT } else { pal::INK };
            let mut row = div()
                .flex()
                .items_center()
                .gap(u(8.))
                .min_h(u(28.))
                .px(u(10.))
                .text_color(hex(ink))
                .hover(|s| s.bg(hex(pal::LL_PALE)))
                .child(vf_check(r.on, false))
                .child(line(r.label.clone()).flex_1().when(r.blank, |x| x.italic().text_color(hex(pal::MUTED))));
            if let Some(n) = &r.count {
                let bar = r.bar.unwrap_or(0.);
                let fill = if r.on { 0x9fd3cb } else { 0xcfe7e3 };
                row = row.child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(u(6.))
                        .w(u(104.))
                        .text_size(u(12.))
                        .text_color(hex(if r.zero { pal::FAINT } else { pal::MUTED }))
                        .child(div().flex_1().child(if r.zero {
                            div()
                        } else {
                            div().h(u(7.)).min_w(u(2.)).w(gpui::relative(bar)).rounded(u(2.)).bg(hex(fill))
                        }))
                        .child(div().w(u(44.)).flex_none().text_right().font_weight(FontWeight::SEMIBOLD).child(n.clone())),
                );
            }
            let id = probe::id("vf-v", Some(&r.value));
            items = items.child(act(row, &id, a(VfAct::V(r.value.clone(), !r.on)), cx), Some(id));
        }
        list = list.child(
            div()
                .id(if eq { "vf-items-eq" } else { "vf-items" })
                .py(u(2.))
                .max_h(u(items_h))
                .min_h_0()
                .overflow_y_scroll()
                .child(items.done()),
        );
    }
    out = out.child(list);
    out = out.children(v.more.clone().map(|t| div().flex_none().text_size(u(12.)).text_color(hex(pal::MUTED)).child(t)));
    // 条件で絞る（.vf-conds）
    if let Some(c) = &v.conds {
        let tog = div()
            .flex()
            .items_center()
            .gap(u(6.))
            .min_h(u(30.))
            .px(u(10.))
            .font_weight(FontWeight::BOLD)
            .child(div().w(u(10.)).text_color(hex(pal::MUTED)).font_weight(FontWeight::NORMAL).child(if c.open { "▾" } else { "▸" }))
            .child("条件で絞る")
            .child(div().ml_auto().text_size(u(11.)).text_color(hex(pal::MUTED)).font_weight(FontWeight::NORMAL).child(c.small.clone()));
        let mut bx = Row::new(
            fit(div(), if c.open { 104. } else { 32. })
                .flex()
                .flex_col()
                .rounded(u(8.))
                .border_1()
                .border_color(hex(if c.open { pal::LINE } else { pal::LINE_SOFT }))
                .bg(hex(pal::SURFACE_1)),
        );
        bx = bx.child(act(tog, "vf-ctog", a(VfAct::CTog), cx), Some(probe::id("vf-ctog", None)));
        if c.open {
            let mut body = Row::new(div().flex().flex_col().gap(u(6.)).px(u(10.)).pb(u(10.)));
            let ops: Vec<(String, String, String)> = c.ops.clone();
            for (i, r) in c.rows.iter().enumerate() {
                let opn = probe::id("vf-op", Some(&i.to_string()));
                let mut line_r = Row::new(div().flex().items_start().gap(u(6.)));
                if i > 0 {
                    line_r = line_r.child(
                        div()
                            .h(u(30.))
                            .flex()
                            .items_center()
                            .text_size(u(11.5))
                            .font_weight(FontWeight::BOLD)
                            .text_color(hex(pal::MUTED))
                            .child("かつ"),
                        None,
                    );
                }
                let open = sel == Some(opn.as_ref());
                let mut at =
                    div().relative().w(u(150.)).child(act(select_box(r.op_label.clone(), open), &opn, DfAct::Sel(opn.to_string()), cx));
                // 選びの並びは浮かべる（面の中の低い送る箱に置くと、送る箱が二重になって下の選びに届きにくい）
                if open {
                    at = at.child(float_list(&opn, &ops, &r.op, cx));
                }
                line_r = line_r.child(at, Some(opn.clone()));
                let fld = f.cv.get(i).map(|st| f.field(st)).unwrap_or_else(div);
                line_r = line_r.child(fld.flex_1().when(r.off, |x| x.opacity(0.5)), Some(probe::id("vf-val", Some(&i.to_string()))));
                let x = div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(u(26.))
                    .rounded(u(6.))
                    .text_color(hex(pal::MUTED))
                    .hover(|s| s.bg(hex(pal::DANGER_BG)).text_color(hex(pal::DANGER)))
                    .child("×");
                let del = probe::id("vf-cdel", Some(&i.to_string()));
                line_r = line_r.child(act(x, &del, a(VfAct::CDel(i)), cx), Some(del));
                body = body.child(line_r.done(), None);
                if let Some(rd) = &r.read {
                    let mut l = div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(u(8.))
                        .px(u(8.))
                        .py(u(4.))
                        .rounded(u(6.))
                        .bg(hex(pal::LL_PALE))
                        .text_color(hex(pal::RO_INK))
                        .text_size(u(12.))
                        .child(bits(rd));
                    if let Some(h) = &r.hits {
                        l = l.child(div().text_color(hex(pal::MUTED)).child(h.clone()));
                    }
                    body = body.child(l, None);
                }
            }
            if let Some(add) = &c.add {
                let b = div()
                    .flex()
                    .items_center()
                    .h(u(26.))
                    .px(u(10.))
                    .rounded(u(6.))
                    .border_1()
                    .border_dashed()
                    .border_color(hex(pal::LINE))
                    .text_color(hex(pal::LL_TEAL_DARK))
                    .hover(|s| s.border_color(hex(pal::H_XFER)).bg(hex(pal::LL_PALE)))
                    .child(add.clone());
                body = body.child(act(b.self_start(), "vf-cadd", a(VfAct::CAdd), cx), Some(probe::id("vf-cadd", None)));
            }
            bx = bx.child(div().id("vf-cbody").min_h_0().mt(u(-4.)).pt(u(4.)).overflow_y_scroll().child(body.done()), None);
        }
        out = out.child(bx.done());
    }
    if !embed {
        return out;
    }
    // 状態（n 種類・n を選んでいます）と、この列の絞り込みを外す
    let mut st = Row::new(div().flex().items_center().gap(u(10.)).text_size(u(12.)));
    st = st.child(div().text_color(hex(pal::MUTED)).child(v.state.clone()), None);
    if v.clear {
        st = st.child(
            act(link_btn("この列の絞り込みを外す").text_size(u(12.)).text_color(hex(pal::LL_TEAL_DARK)), "vf-clear", a(VfAct::Clear), cx),
            Some(probe::id("vf-clear", None)),
        );
    }
    out.child(st.done())
}

//! このパネルだけの列を作る・直す面（段 G2c-4c。今の画面の dashboard-editor.js の #deCalcBox と formula-builder.js）と、
//! カラムの欄の計算列の札（式と種類の段・✎ で直す）・まとまりの見出し（畳む・開く・作る口）。
//! 決まり（式の組み立て・読めるか・組みへの入れ方）は model::fcalc が持ち、ここは描いて押した物をつなぐ。

use super::compose::{de_row, hint, press, Cx, DeAct, LabelLine, DE_CEXPR, DE_CNAME, DE_FBCOUNT, DE_FBSEP, DE_FBSTART, DE_FBV};
use super::Dashboard;
use crate::model::compose::{FxHead, FxLine, FX_KEY};
use crate::model::fcalc::{self as fc, CalcVm, Part, PartsVm, Slot};
use crate::probe::{self, Row};
use crate::theme::{pal, u};
use crate::widgets::{alpha, edit_field, ghost_btn, hex, line, path_icon, primary_btn, primary_btn_off};
use gpui::prelude::*;
use gpui::{div, AnyElement, Div, FontWeight, SharedString, Stateful, Window};
use serde_json::json;

/// 作る面で押した物。
#[derive(Clone, Debug, PartialEq)]
pub enum CalcAct {
    /// 開く（空は新しく作る・名前なら直す）・やめる・作る／直す・消す（2 度押す）
    Open(String),
    /// 区分の列を新しく作る（「条件で分ける」から始める。ロットの流れの色分けの面から）
    Split,
    Close,
    Save,
    Del,
    /// 「部品から作る」を開く／畳む・形・項を足す／外す・式の欄へ（true は足す・false は置き換える）
    Parts,
    Kind(&'static str),
    AddTerm,
    DropTerm(usize),
    Apply(bool),
    /// 計算列のまとまりを畳む／開く
    Fold,
    /// 一覧で作った列の読めない式（直すのは一覧の画面）
    Fix,
}

/// 1 つの部品の打つ欄の数（部品の値の欄は項ごとに 1 つ）。項はこの数まで足せる。
pub const TERMS: usize = 8;
const OK_LINE: u32 = 0x3d7a4a;

fn act(a: CalcAct) -> DeAct {
    DeAct::Calc(a)
}

/// 打つ欄の行き先（番号 → 部品の欄）。
fn slot_of(i: usize) -> Option<Slot> {
    match i {
        DE_FBSEP => Some(Slot::Sep),
        DE_FBCOUNT => Some(Slot::Count),
        DE_FBSTART => Some(Slot::Start),
        i if (DE_FBV..DE_FBV + TERMS).contains(&i) => Some(Slot::Val(i - DE_FBV)),
        _ => None,
    }
}

impl Dashboard {
    pub(super) fn calc_act(&mut self, a: CalcAct, window: &mut Window, cx: &mut Cx) {
        let Some(c) = self.de() else { return };
        match a {
            CalcAct::Open(_) | CalcAct::Split => {
                let split = a == CalcAct::Split;
                let name = if let CalcAct::Open(n) = &a { n.as_str() } else { "" };
                c.calc_open(name, if split { "if" } else { "calc" });
                self.calc_fill(window, cx);
                let (eg_name, eg) = if split { fc::EG_SPLIT } else { fc::EG };
                self.fields.de.cexpr.clone().update(cx, |s, cx| s.set_placeholder(eg, window, cx));
                let st = self.fields.de.cname.clone();
                st.update(cx, |s, cx| s.set_placeholder(eg_name, window, cx));
                st.update(cx, |s, cx| s.focus(window, cx));
            }
            CalcAct::Close => c.calc = None,
            CalcAct::Save => {
                let Some(m) = c.calc_save(false) else { return };
                self.de_after_calc(m, window, cx);
            }
            CalcAct::Del => {
                let Some(e) = c.calc.as_mut() else { return };
                if !e.sure {
                    e.sure = true;
                } else if let Some(m) = c.calc_save(true) {
                    self.de_after_calc(m, window, cx);
                }
            }
            CalcAct::Parts => {
                if let Some(e) = c.calc.as_mut() {
                    e.parts = !e.parts;
                }
            }
            CalcAct::Kind(k) => {
                let cols = c.calc_cols();
                if let Some(e) = c.calc.as_mut() {
                    e.spec = fc::blank(k, &cols);
                }
                // 名前の欄の焦点を残さない（面が受けるので Esc は効く）
                window.focus(&self.pc_focus, cx);
                self.calc_fill(window, cx);
            }
            CalcAct::AddTerm | CalcAct::DropTerm(_) => {
                if let Some(e) = c.calc.as_mut() {
                    match a {
                        CalcAct::DropTerm(i) => fc::drop_term(&mut e.spec, i),
                        _ if e.spec.terms.len() < TERMS => fc::add_term(&mut e.spec),
                        _ => {}
                    }
                }
                self.calc_fill(window, cx);
            }
            CalcAct::Apply(insert) => {
                let cols = c.calc_cols();
                let Some(e) = c.calc.as_mut() else { return };
                let f = fc::build(&e.spec);
                // 式にしたら部品は畳み、式の欄を見せる（今の画面と同じ。部品は初めの形に戻る）
                (e.parts, e.spec) = (false, fc::blank(e.kind, &cols));
                let st = self.fields.de.cexpr.clone();
                st.update(cx, |s, cx| if insert { s.insert(f, window, cx) } else { s.set_value(f, window, cx) });
                let v = st.read(cx).value().to_string();
                if let Some(e) = self.de().and_then(|c| c.calc.as_mut()) {
                    e.expr = v;
                }
                self.calc_fill(window, cx);
            }
            CalcAct::Fold => {
                let ui = self.input.ui_state.get_or_insert_with(|| json!({"keys": {}, "rev": 0}));
                let mut m = crate::model::tabs::memo(ui, FX_KEY);
                if !m.is_object() {
                    m = json!({});
                }
                m["dash"] = json!(m["dash"] != json!(true));
                crate::memo::set(cx, ui, FX_KEY, &m);
            }
            CalcAct::Fix => self.say("一覧（品質など）を開き、「表示列」の「この列の作り方」で直してください", cx),
        }
        cx.notify();
    }

    /// 打つ欄（名前・式・部品の値）を、作っている列の字にそろえる。
    fn calc_fill(&mut self, window: &mut Window, cx: &mut Cx) {
        let Some(e) = self.de().and_then(|c| c.calc.clone()) else { return };
        let all: Vec<_> = self.fields.de.all().into_iter().cloned().collect::<Vec<_>>();
        let mut want = vec![(DE_CNAME, e.name.clone()), (DE_CEXPR, e.expr.clone())];
        for i in (DE_FBV..DE_FBV + TERMS).chain([DE_FBSEP, DE_FBCOUNT, DE_FBSTART]) {
            if let Some(s) = slot_of(i) {
                want.push((i, fc::get(&e.spec, &s).to_string()));
            }
        }
        for (i, v) in want {
            if all[i].read(cx).value() != v.as_str() {
                Self::set_field(&all[i], &v, window, cx);
            }
        }
    }

    /// 作る面の打つ欄が変わった（enter は Enter: 作れるときだけ作る）。
    pub(super) fn calc_field(&mut self, i: usize, enter: bool, window: &mut Window, cx: &mut Cx) {
        let v = self.fields.de.all()[i].read(cx).value().to_string();
        let Some(e) = self.de().and_then(|c| c.calc.as_mut()) else { return };
        match i {
            DE_CNAME => e.name = v,
            DE_CEXPR => e.expr = v,
            _ => {
                if let Some(s) = slot_of(i) {
                    fc::set(&mut e.spec, &s, &v);
                }
            }
        }
        if enter && matches!(i, DE_CNAME | DE_CEXPR) {
            self.calc_act(CalcAct::Save, window, cx);
        }
        cx.notify();
    }

    /// 部品の選ぶ欄で選んだ（name は pick_name）。
    pub(super) fn calc_pick(&mut self, name: &str, v: &str, window: &mut Window, cx: &mut Cx) {
        if let (Some(s), Some(e)) = (fc::slot(name), self.de().and_then(|c| c.calc.as_mut())) {
            fc::set(&mut e.spec, &s, v);
        }
        self.calc_fill(window, cx);
        cx.notify();
    }

    /// 作る面（.de-calcbox: 組む所の題の下から重ねる）。後ろは淡い幕で退かせる。
    pub(super) fn de_calcbox(&mut self, v: &CalcVm, cx: &mut Cx) -> Vec<Stateful<Div>> {
        let fd = &self.fields.de;
        let (name, expr) = (fd.cname.clone(), fd.cexpr.clone());
        let (rn, re) = (self.fields.ring(&name), self.fields.ring(&expr));
        let head = div()
            .flex()
            .flex_col()
            .gap(u(2.))
            .child(div().text_size(u(14.)).font_weight(FontWeight::BOLD).child(v.title.clone()))
            .child(hint("このパネルだけの列です。左のカラムの札に並び、行・列・値・条件に使えます"));
        let msg = div()
            .min_w_0()
            .text_size(u(12.))
            .text_color(hex(if v.warn {
                pal::DANGER
            } else if v.good {
                OK_LINE
            } else {
                pal::MUTED
            }))
            .flex()
            .gap(u(5.))
            .children(v.good.then_some("✓"))
            .child(div().min_w_0().child(v.msg.trim_start_matches("✓ ").to_string()));
        let mut col = Row::new(div().flex().flex_col().gap(u(8.)))
            .child(head, None)
            .child(
                de_row("名前", div().items_center())
                    .child(edit_field(&name, 30., 13., rn, false).flex_1().min_w_0(), Some(probe::id("de-calcname", None)))
                    .done(),
                None,
            )
            .child(
                de_row("式", div().items_center())
                    .child(
                        edit_field(&expr, 34., 13., re, false).flex_1().min_w_0().font_family(crate::theme::mono_font()),
                        Some(probe::id("de-calcexpr", None)),
                    )
                    .done(),
                None,
            )
            .child(de_row("", div().items_start()).line(LabelLine::Top).child(msg, None).done(), None);
        let open = v.parts.is_some();
        let sum = div()
            .flex()
            .items_center()
            .gap(u(5.))
            .text_size(u(12.5))
            .font_weight(FontWeight::BOLD)
            .text_color(hex(pal::H_INPUT))
            .child(div().text_size(u(10.)).child(if open { "▼" } else { "▶" }))
            .child("部品から作る（式ビルダー）");
        let line = Row::new(div().flex()).child(press(sum, "de-calcparts", act(CalcAct::Parts), cx), Some("de-calcparts".into())).done();
        col = col.child(line, None);
        if let Some(p) = &v.parts {
            col = col.child(self.calc_parts(p, cx), None);
        }
        let mut acts = Row::new(div().flex().items_center().gap(u(8.)));
        if v.del {
            let del = danger_btn(
                v.sure,
                if v.sure {
                    "もう一度押すと消します（使っている段・値・条件からも外します）"
                } else {
                    "この計算列を消す"
                },
            );
            acts = acts.child(press(del, "de-calcdel", act(CalcAct::Del), cx), Some("de-calcdel".into()));
        }
        acts = acts
            .child(div().flex().flex_1().min_w_0().justify_end().child(hint(&v.why)), None)
            .child(press(ghost_btn("やめる"), "de-calcx", act(CalcAct::Close), cx), Some("de-calcx".into()));
        acts = if v.ok {
            acts.child(press(primary_btn(v.go.clone()), "de-calcok", act(CalcAct::Save), cx), Some("de-calcok".into()))
        } else {
            acts.child(primary_btn_off(v.go.clone()), None)
        };
        let veil = div().id("de-calcveil").absolute().top_0().left_0().right_0().bottom_0().bg(alpha(pal::SURFACE, 0.72)).occlude();
        let card = div()
            .id("de-calcbox")
            .track_focus(&self.pc_focus)
            .absolute()
            .top(u(54.))
            .left(u(10.))
            .right(u(10.))
            .max_h(gpui::relative(0.9))
            .overflow_y_scroll()
            .p(u(12.))
            .rounded(u(10.))
            .border_1()
            .border_color(hex(pal::POP_LINE))
            .bg(hex(pal::SURFACE))
            .shadow(vec![crate::widgets::drop_shadow(0., 10., 28., alpha(0x142332, 0.18))])
            .occlude()
            .on_key_down(cx.listener(|me: &mut Dashboard, e: &gpui::KeyDownEvent, w, cx| {
                if e.keystroke.key == "escape" {
                    cx.stop_propagation();
                    me.calc_act(CalcAct::Close, w, cx);
                }
            }))
            .child(col.child(acts.done(), None).done());
        vec![veil, card]
    }

    /// 部品から作る（.fb）: 形の札 → 文 → できる式 → 式の欄へ。
    fn calc_parts(&mut self, p: &PartsVm, cx: &mut Cx) -> Div {
        let mut kinds = Row::new(div().flex().flex_wrap().gap(u(4.)));
        for ((k, _, _), (n, on)) in fc::KINDS.iter().zip(&p.kinds) {
            let d = div()
                .flex()
                .flex_none()
                .items_center()
                .h(u(26.))
                .px(u(10.))
                .rounded(u(999.))
                .border_1()
                .text_size(u(12.5))
                .border_color(hex(if *on { pal::H_INPUT } else { pal::LINE }))
                .bg(hex(if *on { pal::H_INPUT } else { pal::SURFACE }))
                .text_color(hex(if *on { pal::ON_FILL } else { pal::MUTED }))
                .when(*on, |d| d.font_weight(FontWeight::BOLD))
                .when(!*on, |d| d.hover(|s| s.border_color(hex(pal::H_INPUT)).text_color(hex(pal::INK))))
                .child(n.clone());
            let id = probe::id("fb-kind", Some(k));
            kinds = kinds.child(press(d, &id, act(CalcAct::Kind(k)), cx), Some(id));
        }
        // 離さない組（列の欄と値の欄・「小数」「区切り」とその欄）は 1 つの箱に入れ、組ごとに折り返す
        let new = || Row::new(div().flex().flex_none().items_center().gap(u(6.)));
        let mut s = div().flex().flex_wrap().items_center().gap(u(6.));
        let mut it = p.sentence.iter().peekable();
        while let Some(part) = it.next() {
            let (e, id) = self.calc_part(part, cx);
            let mut g = new().child(e, id);
            let pair = match (part, it.peek()) {
                (Part::Pick { slot: Slot::Col(_), .. }, Some(Part::Type { slot: Slot::Val(_), .. })) => true,
                (Part::Word { text }, Some(_)) => matches!(text.as_str(), "小数" | "区切り"),
                _ => false,
            };
            if let Some(n) = it.next_if(|_| pair) {
                let (e, id) = self.calc_part(n, cx);
                g = g.child(e, id);
            }
            s = s.child(g.done());
        }
        let lab =
            |t: &str| div().flex_none().text_size(u(11.5)).font_weight(FontWeight::BOLD).text_color(hex(pal::MUTED)).child(t.to_string());
        let bad = !p.err.is_empty();
        let out = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(u(8.))
            .pt(u(6.))
            .border_t_1()
            .border_dashed()
            .border_color(hex(pal::LINE))
            .child(lab("できる式"))
            .child(
                div()
                    .min_w_0()
                    .px(u(8.))
                    .py(u(2.))
                    .rounded(u(5.))
                    .border_1()
                    .border_color(hex(if bad { pal::DANGER_LINE } else { pal::LINE }))
                    .bg(hex(if bad { pal::DANGER_BG } else { pal::SURFACE }))
                    .font_family(crate::theme::mono_font())
                    .text_size(u(12.5))
                    .child(p.formula.clone()),
            )
            .when(bad, |d| d.child(div().min_w_0().text_size(u(12.)).text_color(hex(pal::DANGER)).child(p.err.clone())));
        let btn = |t: &str, main: bool| {
            div()
                .flex()
                .flex_none()
                .items_center()
                .h(u(28.))
                .px(u(12.))
                .rounded(u(6.))
                .border_1()
                .border_color(hex(if main { pal::H_INPUT } else { pal::LINE }))
                .bg(hex(if main { pal::H_INPUT } else { pal::SURFACE }))
                .text_color(hex(if main { pal::ON_FILL } else { pal::INK }))
                .text_size(u(12.5))
                .when(main, |d| d.font_weight(FontWeight::BOLD))
                .child(t.to_string())
        };
        let mut acts = Row::new(div().flex().gap(u(6.)));
        for (t, id, ins) in [("式にする", "fb-apply=replace", false), ("式の欄に足す", "fb-apply=insert", true)] {
            acts = if p.ok {
                acts.child(press(btn(t, !ins), id, act(CalcAct::Apply(ins)), cx), Some(id.into()))
            } else {
                acts.child(btn(t, !ins).opacity(0.45), None)
            };
        }
        div()
            .flex()
            .flex_col()
            .gap(u(8.))
            .p(u(10.))
            .rounded(u(8.))
            .border_1()
            .border_color(hex(pal::LINE))
            .bg(hex(pal::SURFACE_2))
            .child(kinds.done())
            .child(s)
            .child(out)
            .child(acts.done())
    }

    /// 文の 1 つの部品（字・選ぶ欄・打つ欄・項を足す／外す）と、押す所の名前。
    fn calc_part(&mut self, part: &Part, cx: &mut Cx) -> (AnyElement, Option<SharedString>) {
        match part {
            Part::Word { text } => {
                (div().flex_none().text_size(u(12.5)).text_color(hex(pal::MUTED)).child(text.clone()).into_any_element(), None)
            }
            Part::Pick { slot, text } => {
                let name = fc::pick_name(slot);
                // 列の欄はそろった幅（値を打つ項は狭く）・ほかは字の幅
                let w = match slot {
                    Slot::Col(_) if part_typed(text) => 104.,
                    Slot::Col(_) => 170.,
                    _ => text.chars().count() as f32 * 13. + 34.,
                };
                (self.de_select(&name, text, w, cx).into_any_element(), Some(name.into()))
            }
            Part::Type { slot, hint, text } => {
                let fd = &self.fields.de;
                let (st, id, w) = match slot {
                    Slot::Val(i) => (fd.fbv[*i].clone(), format!("fb-val={i}"), if hint.chars().count() > 5 { 130. } else { 96. }),
                    Slot::Sep => (fd.fbsep.clone(), "fb-sep".into(), 56.),
                    Slot::Start => (fd.fbstart.clone(), "fb-start".into(), 56.),
                    _ => (fd.fbcount.clone(), "fb-count".into(), 56.),
                };
                let ring = self.fields.ring(&st);
                let f = edit_field(&st, 30., 13., ring, false).relative().flex_none().w(u(w)).when(text.is_empty(), |d| {
                    // 空のときの案内（placeholder）
                    let t = div().absolute().left(u(8.)).top_0().bottom_0().flex().items_center().text_size(u(12.));
                    d.child(t.text_color(hex(pal::MUTED)).child(hint.clone()))
                });
                (f.into_any_element(), Some(id.into()))
            }
            Part::Drop { i } => {
                let id = probe::id("fb-drop", Some(&i.to_string()));
                (press(dashed("×", false), &id, act(CalcAct::DropTerm(*i)), cx).into_any_element(), Some(id))
            }
            Part::Add { text } => {
                (press(dashed(text, true), "fb-add", act(CalcAct::AddTerm), cx).into_any_element(), Some("fb-add".into()))
            }
        }
    }

    /// 計算列のまとまりの見出し（.fx-head: ƒx の印・計算列 n・畳む／開く・添え書き・このパネルだけの列を作る口）。
    pub(super) fn fx_head(&mut self, f: &FxHead, cx: &mut Cx) -> Div {
        let link =
            |t: &str| div().flex_none().text_size(u(12.)).font_weight(FontWeight::BOLD).text_color(hex(pal::H_INPUT)).child(t.to_string());
        let add = press(link("＋ このパネルだけの列").underline(), "de-calcnew", act(CalcAct::Open(String::new())), cx);
        let mut top = Row::new(div().flex().items_center().gap(u(6.))).child(super::compose::fx_mark(false), None);
        if f.n + f.bad == 0 {
            return top.child(add, Some("de-calcnew".into())).done().py(u(6.));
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
            .child(press(link(if f.folded { "開く ▾" } else { "畳む ▴" }), "fx-fold", act(CalcAct::Fold), cx), Some("fx-fold".into()));
        div()
            .flex()
            .flex_col()
            .gap(u(2.))
            .pt(u(6.))
            .pb(u(2.))
            .border_t_1()
            .border_color(hex(pal::LINE_SOFT))
            .child(top.done())
            .child(div().text_size(u(11.5)).text_color(hex(pal::MUTED)).child(f.sub()))
            .child(Row::new(div().flex()).child(add, Some("de-calcnew".into())).done())
    }

    /// 計算列の札の 2 段目（.fx-l: 式と種類。読めない式は理由と直す口）。
    pub(super) fn fx_line(&mut self, name: &str, x: &FxLine, cx: &mut Cx) -> Div {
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
        let (id, a) = if x.mine {
            (probe::id("de-calcopen", Some(name)), CalcAct::Open(name.into()))
        } else {
            (probe::id("de-fxfix", Some(name)), CalcAct::Fix)
        };
        let fix = div().font_weight(FontWeight::BOLD).text_color(hex(pal::H_INPUT)).underline().child(x.fix());
        d.child(div().font_weight(FontWeight::BOLD).text_color(hex(0xa33a1c)).child("式が読めません"))
            .child("·")
            .child(super::dnd::keep_down(press(fix, &id, act(a), cx)))
    }

    /// 自分で作った列の名前の横の ✎（直す）。
    pub(super) fn fx_edit(&self, name: &str, cx: &mut Cx) -> Stateful<Div> {
        let id = probe::id("de-calcopen", Some(name));
        let d = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(u(20.))
            .rounded(u(5.))
            .hover(|s| s.bg(hex(pal::INPUT_SOFT)))
            .child(path_icon("M4 16l1-4 8-8 3 3-8 8zM11 6l3 3", 14., hex(pal::H_INPUT)));
        super::dnd::keep_down(press(d, &id, act(CalcAct::Open(name.into())), cx))
    }
}

/// 列の欄が「値を打つ…」か（列を選んでいない項）。
fn part_typed(text: &str) -> bool {
    text == "値を打つ…"
}

/// 消すボタン（1 度押したら地も赤く。指を乗せても危ない色のまま）。
fn danger_btn(sure: bool, label: &'static str) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .h(u(30.))
        .px(u(13.))
        .rounded(u(8.))
        .border_1()
        .border_color(hex(if sure { pal::DANGER } else { pal::DANGER_LINE }))
        .bg(hex(if sure { pal::DANGER_BG } else { pal::SURFACE }))
        .text_color(hex(pal::DANGER))
        .text_size(u(crate::theme::fs::SM))
        .font_weight(FontWeight::BOLD)
        .hover(|s| s.bg(hex(pal::DANGER_BG)).border_color(hex(pal::DANGER)))
        .child(label)
}

/// 項を足す・外す札（.fb-add は破線・.fb-x は実線）。
fn dashed(t: &str, add: bool) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .h(u(26.))
        .px(u(if add { 8. } else { 6. }))
        .rounded(u(6.))
        .border_1()
        .when(add, |d| d.border_dashed())
        .border_color(hex(0xb9c9d6))
        .bg(hex(pal::SURFACE))
        .text_size(u(12.))
        .text_color(hex(if add { pal::H_INPUT } else { pal::MUTED }))
        .hover(|s| s.border_color(hex(pal::H_INPUT)))
        .child(t.to_string())
}

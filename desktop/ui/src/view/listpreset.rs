//! 一覧の検索の段の「プリセット ▾」（段 G3-3b）: 登録した条件・組み合わせに切り替え、同じ面の中で整える（組み合わせ・固定・削除）。
//! 登録は、効いている条件の並びの ☆ から。決まりは model::listpreset。

use super::list::ListView;
use super::listcond::pressed;
use crate::memo;
use crate::model::listcond as lc;
use crate::model::listpreset::{self as lp, Entry, Line, Vm};
use crate::model::tabs;
use crate::probe::{self, Row};
use crate::theme::{pal, u};
use crate::widgets::{ghost_btn, hex, line, link_btn, plain_field, pop_box, radio_in, switch_in, text_w};
use gpui::prelude::*;
use gpui::{anchored, deferred, div, px, AnyElement, Context, Div, Entity, FontWeight, MouseButton, MouseDownEvent, Stateful, Window};
use gpui_component::input::{InputEvent, InputState};
use gpui_component::tooltip::Tooltip;
use serde_json::Value;

type Cx<'a> = Context<'a, ListView>;

/// ボタンの名の幅の上限・面の幅・整える並びの列の幅（組み合わせ・固定・足す・削除）
const NAME: f32 = 150.;
const POP: f32 = 560.;
const COLS: [f32; 4] = [150., 44., 62., 66.];

#[derive(Clone, Copy, PartialEq)]
enum Open {
    Pick,
    Edit,
}

/// プリセットの面でしている事。
pub struct Preset {
    open: Option<Open>,
    /// 組み合わせの名を打っている登録・消すかを確かめている登録
    naming: Option<String>,
    sure: Option<String>,
    field: Entity<InputState>,
}

impl Preset {
    pub fn new(window: &mut Window, cx: &mut Cx) -> Self {
        let field = cx.new(|cx| InputState::new(window, cx).placeholder("名前（空で外す）"));
        cx.subscribe_in(&field, window, |me: &mut ListView, st, ev: &InputEvent, w, cx| {
            if matches!(ev, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                let text = st.read(cx).value().to_string();
                let enter = !matches!(ev, InputEvent::Blur);
                me.preset_group(&text, cx);
                if enter {
                    w.focus(&me.focus, cx);
                }
            }
        })
        .detach();
        Self { open: None, naming: None, sure: None, field }
    }
}

impl ListView {
    fn presets(&self) -> Value {
        tabs::memo(&self.ui_state, lc::PRESETS)
    }

    fn preset_lines(&self) -> Vec<Line> {
        lp::lines(&self.presets(), &self.table, &self.cond.fs)
    }

    pub(super) fn preset_vm(&self) -> Vm {
        let all = lp::entries(&self.presets(), &self.table);
        let memo = tabs::memo(&self.ui_state, lp::SELECTED);
        let now = lp::current(&memo, &self.table, &all);
        let off = now.map_or(0, |e| lp::off(e, &self.cond.fs));
        let none = ("なし".to_string(), "プリセットの条件を入れません".to_string(), now.is_none());
        let rows = || all.iter().map(|e| (e.name.clone(), lp::inside(e), now.is_some_and(|n| n.key == e.key)));
        Vm {
            name: now.map_or("なし".into(), |e| e.name.clone()),
            note: if off > 0 { format!("{off}件外し中") } else { String::new() },
            menu: (self.preset.open == Some(Open::Pick)).then(|| std::iter::once(none).chain(rows()).collect()),
            edit: (self.preset.open == Some(Open::Edit)).then(|| self.preset_lines()),
        }
    }

    fn preset_show(&mut self, open: Option<Open>, cx: &mut Cx) {
        (self.preset.open, self.preset.naming, self.preset.sure) = (open, None, None);
        cx.notify();
    }

    /// Esc: 名を打つのをやめる → 面を閉じる。閉じたら true。
    pub(super) fn preset_esc(&mut self, window: &mut Window, cx: &mut Cx) -> bool {
        let had = self.preset.open.is_some();
        let next = if self.preset.naming.is_some() { self.preset.open } else { None };
        if had {
            self.preset_show(next, cx);
            window.focus(&self.focus, cx);
        }
        had
    }

    /// 切り替える（前の物の条件は外し、手で足した条件と固定の条件は残す）。
    fn preset_switch(&mut self, to: Option<Entry>, cx: &mut Cx) {
        let all = lp::entries(&self.presets(), &self.table);
        let memo = tabs::memo(&self.ui_state, lp::SELECTED);
        let fs = lp::switched(&self.cond.fs, lp::current(&memo, &self.table, &all), to.as_ref());
        let next = lp::select(&memo, &self.table, to.as_ref().map_or("", |e| &e.key));
        memo::set(cx, &mut self.ui_state, lp::SELECTED, &next);
        self.preset_show(None, cx);
        self.set_conds(fs, cx);
    }

    fn preset_keep(&mut self, all: &Value, cx: &mut Cx) {
        memo::set(cx, &mut self.ui_state, lc::PRESETS, all);
        cx.notify();
    }

    /// 打っている登録の、組み合わせの名を決める。
    fn preset_group(&mut self, name: &str, cx: &mut Cx) {
        if let Some(id) = self.preset.naming.take() {
            let all = lp::grouped(&self.presets(), &id, name);
            self.preset_keep(&all, cx);
        }
    }

    /// 登録を直して、効いている条件の固定の印も合わせる（条件が変わったときだけ読み直す）。
    fn preset_fix(&mut self, all: &Value, id: &str, cx: &mut Cx) {
        self.preset_keep(all, cx);
        let fs = lp::settled(&self.cond.fs, all, &self.table, id);
        if fs != self.cond.fs {
            self.set_conds(fs, cx);
        }
    }

    /// 効いている条件の並びの ☆（登録する）と ★（登録済みの印。押せない）。
    pub(super) fn star(&self, i: usize, cx: &mut Cx) -> (Stateful<Div>, Option<gpui::SharedString>) {
        let known = self.cond.fs.get(i).is_some_and(|f| lp::saved(&self.presets(), &self.table, f).is_some());
        let d = div().id(("ll-condstar", i)).flex().flex_none().items_center().justify_center().gap(u(3.)).h(u(22.)).px(u(7.));
        let d = d.rounded(u(6.)).text_size(u(12.));
        if known {
            return (d.text_color(hex(pal::LL_TEAL_DARK)).child("★ 登録済み"), None);
        }
        let press = cx.listener(move |me, _, _, cx| {
            let Some(f) = me.cond.fs.get(i) else { return };
            let id = format!("p{:x}", chrono::Local::now().timestamp_millis());
            let all = lp::save(&me.presets(), &me.table, f, &id);
            me.preset_keep(&all, cx);
        });
        let d = d.text_color(hex(pal::H_META)).cursor_pointer().hover(|s| s.bg(hex(pal::SURFACE))).child("☆ 登録").on_click(press);
        (d, Some(probe::id("cond-save", Some(&i.to_string()))))
    }

    /// 「プリセット 朝 ▾」と、その幅。
    pub(super) fn preset_bar(&self, window: &Window, cx: &mut Cx) -> (Div, f32) {
        let vm = self.preset_vm();
        let on = vm.name != "なし";
        let w = |t: &str, bold| text_w(window, t, 12.5, bold);
        let gaps = if vm.note.is_empty() { 12. } else { 18. };
        let wide = (w("プリセット", false) + w(&vm.name, true).min(NAME) + w(&vm.note, true) + w("▾", true) + gaps + 32.).ceil();
        let b = ghost_btn("プリセット")
            .font_weight(FontWeight::NORMAL)
            .id("ll-preset")
            .w(u(wide))
            .gap(u(6.))
            .text_size(u(12.5))
            .cursor_pointer();
        let b = b.when(on, |d| d.bg(hex(pal::LL_PALE)).border_color(hex(pal::H_XFER)));
        let ink = if on { pal::LL_TEAL_DARK } else { pal::H_META };
        let b = b.child(line(vm.name.clone()).flex_1().font_weight(FontWeight::BOLD).text_color(hex(ink)));
        let b = b.when(!vm.note.is_empty(), |d| {
            d.child(div().flex_none().font_weight(FontWeight::BOLD).text_color(hex(pal::AMBER_INK)).child(vm.note.clone()))
        });
        let tip = if on {
            "押すと、別のプリセットへ切り替えられます"
        } else {
            "登録した条件の組み合わせを、押すだけで切り替えられます"
        };
        let b = b.child("▾").tooltip(move |w, cx| Tooltip::new(tip).build(w, cx)).on_click(cx.listener(|me, _, _, cx| {
            let to = me.preset.open.is_none().then_some(Open::Pick);
            me.preset_show(to, cx);
        }));
        let hold = Row::new(div().relative().flex_none()).child(b, Some("llPresetBtn".into())).done();
        (hold.children(self.preset_pop(&vm, window, cx)), wide)
    }

    fn preset_pop(&self, vm: &Vm, window: &Window, cx: &mut Cx) -> Option<AnyElement> {
        let edit = self.preset.open? == Open::Edit;
        let some = lp::of(&self.presets(), &self.table).next().is_some();
        let (title, note, turn) = if !some {
            ("プリセット", "登録した条件に、押すだけで切り替えられます", "")
        } else if edit {
            ("登録した条件を整える", "同じ名を付けた条件は、まとめて切り替えられます", "‹ 切り替えへ戻る")
        } else {
            ("プリセット", "押すと切り替わります（足すのではなく入れ替え）", "組み合わせ・固定を整える")
        };
        let turn = link_btn(turn).id("ll-pturn").cursor_pointer().on_click(cx.listener(move |me, _, _, cx| {
            me.preset_show(Some(if edit { Open::Pick } else { Open::Edit }), cx);
        }));
        let mut head = Row::new(div().flex().items_baseline().gap(u(8.)))
            .child(line(title).flex_none().text_size(u(14.)).font_weight(FontWeight::BOLD), None)
            .child(line(note).flex_1().text_size(u(12.)).text_color(hex(pal::MUTED)), None);
        if some {
            head = head.child(turn, Some("llPresetManage".into()));
        }
        let body = match (&vm.menu, &vm.edit) {
            _ if !some => {
                let how = "登録した条件はまだありません。列の ▾ で絞ってから、「条件 ▾」の並びの「☆ 登録」を押すと、ここに並びます。";
                div().text_color(hex(pal::MUTED)).line_height(u(20.)).child(how)
            }
            (Some(rows), _) => self.preset_picks(rows, cx),
            (_, Some(rows)) => self.preset_edits(rows, window, cx),
            _ => div(),
        };
        let mut b = pop_box(POP).child(head.done()).child(div().id("ll-plist").max_h(u(400.)).overflow_y_scroll().child(body));
        if some && edit {
            let t = "「固定」にした条件は、この表を開くたびに入り、切り替えても入ったままです";
            b = b.child(
                div().pt(u(8.)).border_t_1().border_color(hex(pal::LINE_SOFT)).text_size(u(12.)).text_color(hex(pal::MUTED)).child(t),
            );
        }
        let close = cx.listener(|me, e: &MouseDownEvent, _, cx| {
            if !pressed("llPresetBtn", e, cx) {
                // 打ちかけの組み合わせの名は、外を押したら決める
                let text = me.preset.field.read(cx).value().to_string();
                me.preset_group(&text, cx);
                me.preset_show(None, cx);
            }
        });
        let body = b.id("ll-presetmenu").occlude().on_mouse_down_out(close);
        let at = anchored().snap_to_window_with_margin(px(8.)).child(body);
        Some(div().absolute().left_0().top(u(34.)).child(deferred(at).with_priority(2)).into_any_element())
    }

    /// 切り替える物の並び（なし → 組み合わせ → 1 件ずつ）。
    fn preset_picks(&self, rows: &[(String, String, bool)], cx: &mut Cx) -> Div {
        let all = lp::entries(&self.presets(), &self.table);
        let mut out = Row::new(div().flex().flex_col().gap(u(2.)));
        let mut last = None;
        for (i, (name, inside, on)) in rows.iter().enumerate() {
            let e = i.checked_sub(1).and_then(|i| all.get(i)).cloned();
            let kind = e.as_ref().map(|e| e.group);
            if kind != last {
                let t = if kind == Some(true) { "組み合わせ" } else { "登録した条件（1 件ずつ）" };
                let t = div().pt(u(8.)).pb(u(2.)).text_size(u(12.)).font_weight(FontWeight::BOLD).text_color(hex(pal::MUTED)).child(t);
                out = out.child(t, None);
                last = kind;
            }
            // 1 件ずつの物は、名と中身が同じ字になるので、中身は組み合わせだけに
            let inside = (kind != Some(false) || !inside.ends_with(name.as_str())).then(|| inside.clone());
            let r =
                div().id(("ll-pk", i)).flex().items_center().gap(u(9.)).min_h(u(32.)).px(u(8.)).py(u(4.)).rounded(u(7.)).cursor_pointer();
            let r = r.when(*on, |d| d.bg(hex(pal::LL_PALE))).hover(|s| s.bg(hex(pal::SURFACE_4)));
            let words = div().flex().flex_col().flex_1().min_w_0().child(line(name.clone()).font_weight(FontWeight::BOLD));
            let words = words.children(inside.map(|t| line(t).text_size(u(12.)).text_color(hex(pal::MUTED))));
            // 選んでいる物から外した条件（この行をもう 1 回押すと、また入る）
            let left = e.as_ref().filter(|_| *on).map(|e| (e.group, lp::missing(e, &self.cond.fs))).filter(|t| !t.1.is_empty());
            let words = words.children(left.map(|(group, t)| {
                let what = if group {
                    format!("外し中: {t}（この行を押すと戻る）")
                } else {
                    "外し中（この行を押すと戻る）".into()
                };
                div().text_size(u(12.)).line_height(u(18.)).text_color(hex(pal::AMBER_INK)).child(what)
            }));
            // 選んでいなくても効いている物は、わけを添える
            let live = e.as_ref().filter(|_| !*on).and_then(|e| lp::live(e, &self.cond.fs)).map(|t| {
                let ink = if t == "固定" { pal::AMBER_INK } else { pal::LL_TEAL_DARK };
                div().flex_none().text_size(u(12.)).text_color(hex(ink)).child(t)
            });
            let r = r
                .child(radio_in(*on, false, pal::H_XFER))
                .child(words)
                .children(live)
                .on_click(cx.listener(move |me, _, _, cx| me.preset_switch(e.clone(), cx)));
            out = out.child(r, Some(probe::id("pk", Some(&i.to_string()))));
        }
        out.done()
    }

    /// 整える並び: 条件・組み合わせ・固定・足す・削除。
    fn preset_edits(&self, rows: &[Line], window: &Window, cx: &mut Cx) -> Div {
        let small = |t: &'static str| div().flex_none().text_size(u(12.)).text_color(hex(pal::MUTED)).child(t);
        let head = div().flex().items_center().gap(u(8.)).px(u(8.)).pb(u(4.)).child(small("条件").flex_1());
        let head = head
            .child(small("組み合わせ").w(u(COLS[0])))
            .child(small("固定").w(u(COLS[1])))
            .child(small("いま").w(u(COLS[2])))
            .child(div().w(u(COLS[3])));
        let mut out = div().flex().flex_col().child(head);
        for (i, l) in rows.iter().enumerate() {
            out = out.child(self.preset_line(i, l, window, cx));
            if self.preset.naming.as_deref() == Some(l.id.as_str()) {
                out = out.children(self.preset_names(cx));
            }
        }
        out
    }

    /// 打っている間に出す、もうある組み合わせの名（押すと入る）。
    fn preset_names(&self, cx: &mut Cx) -> Option<Div> {
        let names = lp::entries(&self.presets(), &self.table).into_iter().filter(|e| e.group).map(|e| e.name).collect::<Vec<_>>();
        if names.is_empty() {
            return None;
        }
        // 打つ欄のすぐ下から並べる
        let wide = COLS.iter().sum::<f32>() + 24.;
        let mut d = Row::new(div().w(u(wide)).flex().flex_wrap().items_center().gap(u(6.)));
        d = d.child(div().text_size(u(12.)).text_color(hex(pal::MUTED)).child("今ある組み合わせに入れる"), None);
        for (i, n) in names.into_iter().enumerate() {
            let b = ghost_btn("").h(u(26.)).px(u(9.)).text_size(u(12.5)).child(line(n.clone()).max_w(u(180.))).cursor_pointer();
            // 押した時に決める（放すまで待つと、欄の焦点が外れて先に決まる）
            let b = b.on_mouse_down(MouseButton::Left, cx.listener(move |me, _, _, cx| me.preset_group(&n, cx)));
            d = d.child(b, Some(probe::id("pm-name", Some(&i.to_string()))));
        }
        Some(div().flex().px(u(8.)).pb(u(8.)).child(div().flex_1()).child(d.done()))
    }

    fn preset_line(&self, i: usize, l: &Line, window: &Window, cx: &mut Cx) -> Div {
        let name = |k: &str| Some(probe::id(k, Some(&i.to_string())));
        let d = div().flex().items_center().gap(u(8.)).min_h(u(38.)).px(u(8.)).border_t_1().border_color(hex(pal::LINE_SOFT));
        let tip = l.name.clone();
        let cond = div()
            .child(l.name.clone())
            .line_clamp(2)
            .line_height(u(19.))
            .py(u(4.))
            .font_weight(FontWeight::BOLD)
            .id(("ll-pmc", i))
            .tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx));
        let mut d = Row::new(d).child(div().flex_1().min_w_0().child(cond), None);
        if self.preset.naming.as_deref() == Some(l.id.as_str()) {
            let focused = gpui::Focusable::focus_handle(self.preset.field.read(cx), cx).is_focused(window);
            d = d.child(plain_field(&self.preset.field, 28., 13., focused).w(u(COLS[0])), name("pm-group"));
        } else {
            let empty = l.group.is_empty();
            let (id, was) = (l.id.clone(), l.group.clone());
            let g = div().id(("ll-pmg", i)).flex().items_center().w(u(COLS[0])).h(u(28.)).px(u(8.)).rounded(u(6.)).border_1().cursor_text();
            let g = g.border_color(hex(pal::LINE)).bg(hex(pal::SURFACE)).hover(|s| s.border_color(hex(pal::H_INPUT)));
            let g = g.text_color(hex(if empty { pal::MUTED } else { pal::INK })).child(line(if empty {
                "入れない".into()
            } else {
                was.clone()
            }));
            let g = g.on_click(cx.listener(move |me, _, w, cx| {
                me.preset.field.update(cx, |f, cx| {
                    f.set_value(was.clone(), w, cx);
                    f.focus(w, cx);
                });
                (me.preset.naming, me.preset.sure) = (Some(id.clone()), None);
                cx.notify();
            }));
            d = d.child(g, name("pm-group"));
        }
        let (id, on) = (l.id.clone(), !l.always);
        let lock = div().id(("ll-pml", i)).w(u(COLS[1])).cursor_pointer().child(switch_in(l.always, pal::H_XFER));
        let lock = lock.on_click(cx.listener(move |me, _, _, cx| {
            let all = lp::always(&me.presets(), &id, on);
            me.preset_fix(&all, &id, cx);
        }));
        d = d.child(lock, name("pm-lock"));
        let act = |t: &'static str| div().flex().items_center().h(u(26.)).child(t);
        if l.on {
            d = d.child(act("適用中").w(u(COLS[2])).text_size(u(12.)).text_color(hex(pal::LL_TEAL_DARK)), None);
        } else {
            let conds = l.conds.clone();
            let b = link_btn("足す").id(("ll-pma", i)).w(u(COLS[2])).cursor_pointer();
            let b = b.on_click(cx.listener(move |me, _, _, cx| {
                let mut fs = me.cond.fs.clone();
                lp::add(&mut fs, &conds);
                me.set_conds(fs, cx);
            }));
            d = d.child(b, name("pm-apply"));
        }
        let (id, sure) = (l.id.clone(), self.preset.sure.as_deref() == Some(l.id.as_str()));
        let del =
            act(if sure { "削除する" } else { "削除" }).id(("ll-pmd", i)).w(u(COLS[3])).justify_center().rounded(u(6.)).cursor_pointer();
        let del = del.text_color(hex(if sure { pal::DANGER } else { pal::MUTED }));
        let del = del.hover(|s| s.bg(hex(pal::DANGER_BG)).text_color(hex(pal::DANGER)));
        let del = del.when(sure, |d| d.bg(hex(pal::DANGER_BG)).font_weight(FontWeight::BOLD)).on_click(cx.listener(move |me, _, _, cx| {
            if me.preset.sure.as_deref() != Some(id.as_str()) {
                (me.preset.sure, me.preset.naming) = (Some(id.clone()), None);
                return cx.notify();
            }
            me.preset.sure = None;
            let all = lp::removed(&me.presets(), &id);
            me.preset_fix(&all, &id, cx);
        }));
        d.child(del, name("pm-del")).done()
    }
}

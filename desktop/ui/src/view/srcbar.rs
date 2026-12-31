//! 一覧の画面の見出しの 2 段目（今の画面の lotlist.js の renderGroupBar・renderOneBar）: 見出しの帯から続く暗い段に、同じグループの元の札を並べる。
//! グループに入っていない元は、読む共有のファイルと、グループに入れる道を出す。どの一覧でも同じ高さなので、画面を替えても一覧が上下に跳ねない。

use super::list::{Ev, ListView};
use crate::api::api;
use crate::model::source::{self, Chip, Src};
use crate::probe::{self, Row};
use crate::theme::{fs, head as hc, pal, u, GAP};
use crate::widgets::{drop_right, hex, line, primary_btn, select_list, select_opt, text_w, white};
use gpui::prelude::*;
use gpui::{div, linear_color_stop, linear_gradient, px, rgb, App, Context, Div, FontWeight, SharedString, Window};
use gpui_component::tooltip::Tooltip;
use serde_json::json;

type Cx<'a> = Context<'a, ListView>;

/// 2 段目の高さ
pub(super) const BAR_H: f32 = 40.;
const CHIP_GAP: f32 = 2.;
const BTN_H: f32 = 28.;
const MANAGE: &str = "データ元を管理…";
const ADD: &str = "＋ データ元を足す";
const JOIN: &str = "グループに入れる ▾";

/// 2 段目の見せる値と、開いている面。
#[derive(Default)]
pub(super) struct Bar {
    pub(super) vm: Option<source::Bar>,
    /// データ元を書ける人
    can_edit: bool,
    open: bool,
    busy: bool,
}

/// データ元を足す・直す画面（マスタ管理）は、まだ移していない。
fn later(cx: &mut App) {
    let words = "今の画面の「マスタ管理」の「データ元」で足す・直すと、この画面にも出ます".to_string();
    crate::save::guide(cx, "データ元は、この画面ではまだ直せません", words);
}

fn tip(d: gpui::Stateful<Div>, words: String) -> gpui::Stateful<Div> {
    d.tooltip(move |w, cx| Tooltip::new(words.clone()).build(w, cx))
}

/// 右の、枠だけのボタン。
fn side_btn(id: &'static str, words: &str) -> gpui::Stateful<Div> {
    let d = div().id(id).flex().flex_none().items_center().h(u(BTN_H)).mb(u(5.)).px(u(12.)).rounded(u(7.)).border_1();
    let d = d.border_color(hex(hc::BAR_LINE)).text_color(hex(pal::ON_FILL)).text_size(u(12.5)).whitespace_nowrap().cursor_pointer();
    d.hover(|s| s.bg(white(0.14)).border_color(hex(pal::ON_FILL))).child(words.to_string())
}

/// 入り切らない札の番号（後ろから。いま開いている札は残す）。widths は札の幅、more は「ほか n 件 ▾」の幅。
fn hidden(widths: &[f32], on: Option<usize>, room: f32, more: f32) -> Vec<usize> {
    let mut all: f32 = widths.iter().map(|w| w + CHIP_GAP).sum::<f32>() - CHIP_GAP;
    let mut out = Vec::new();
    if all <= room {
        return out;
    }
    for i in (0..widths.len()).rev().filter(|i| Some(*i) != on) {
        if all + more <= room {
            break;
        }
        all -= widths[i] + CHIP_GAP;
        out.push(i);
    }
    out.reverse();
    out
}

impl ListView {
    /// データ元の決まりが届いた・替わった。
    pub fn set_src(&mut self, src: Src, vm: Option<source::Bar>, can_edit: bool, cx: &mut Cx) {
        self.src = src;
        (self.bar.vm, self.bar.can_edit) = (vm, can_edit);
        cx.notify();
    }

    pub(super) fn src_bar(&self, win: f32, window: &Window, cx: &mut Cx) -> Div {
        let narrow = win <= 1440.;
        let side = GAP + if narrow { 12. } else { 18. };
        let bar = div().flex().flex_none().items_end().w_full().h(u(BAR_H)).px(u(side)).gap(u(if narrow { 8. } else { 12. }));
        let bar = bar.bg(linear_gradient(110., linear_color_stop(rgb(pal::HEAD_FROM), 0.), linear_color_stop(rgb(pal::HEAD_TO), 1.)));
        let mut bar = Row::new(bar);
        let btn_w = |t: &str| text_w(window, t, 12.5, false) + 26. + if narrow { 8. } else { 12. };
        let mut room = win - 2. * side - btn_w(MANAGE);
        let mut add = None;
        match &self.bar.vm {
            Some(source::Bar::Group(chips)) => {
                if self.bar.can_edit {
                    room -= btn_w(ADD);
                    let b = side_btn("ll-src-add", ADD).on_click(|_, _, cx| later(cx));
                    add = Some((tip(b, "このグループに入れてデータ元を足します".into()), "ll-src-add"));
                }
                bar = bar.child(self.chips(chips, room, narrow, window, cx), None);
            }
            Some(source::Bar::One { file, place, groups, rev }) => {
                bar = bar.child(self.one(file, place, narrow), Some("ll-src-one".into()));
                if let Some(groups) = groups {
                    bar = bar.child(self.join_btn(groups, *rev, cx), None);
                }
            }
            // データ元の答えが無い間も、段の高さは空けておく
            None => bar = bar.child(div().flex_1(), None),
        }
        if let Some((b, id)) = add {
            bar = bar.child(b, Some(id.into()));
        }
        let manage = tip(side_btn("ll-src-manage", MANAGE), "データ元を足す・外す・並べる・グループを変えます".into());
        bar.child(manage.on_click(|_, _, cx| later(cx)), Some("ll-src-manage".into())).done()
    }

    fn chips(&self, chips: &[Chip], room: f32, narrow: bool, window: &Window, cx: &mut Cx) -> Div {
        let (pad, size) = if narrow { (7., 13.) } else { (14., 13.5) };
        let widths: Vec<f32> = chips.iter().map(|c| text_w(window, &c.name, size, true) + 2. * pad + 2.).collect();
        let more = |n: usize| format!("ほか {n} 件 ▾");
        let more_w = text_w(window, &more(chips.len()), 12.5, true) + 30.;
        let away = hidden(&widths, chips.iter().position(|c| c.on), room, more_w);
        let mut row = Row::new(div().flex().flex_1().min_w_0().items_end().gap(u(CHIP_GAP)));
        for c in chips.iter().enumerate().filter(|(i, _)| !away.contains(i)).map(|x| x.1) {
            let id = probe::id("eq", Some(&c.screen));
            let d = div().id(id).flex().flex_none().items_center().h(u(34.)).px(u(pad)).rounded_t(u(8.));
            let d = d.text_size(u(size)).font_weight(FontWeight::BOLD).whitespace_nowrap().child(c.name.clone());
            let d = match (c.on, c.off) {
                (true, _) => d.bg(hex(pal::BG)).text_color(hex(pal::INK)),
                // まだ開けない元は細い字で（色だけで分けない。訳は指を置くと出る）
                (_, true) => d.font_weight(FontWeight::NORMAL).text_color(hex(hc::BAR_NOTE)).cursor_not_allowed(),
                _ => {
                    let to = c.screen.clone();
                    let d = d.text_color(hex(hc::BAR_INK)).cursor_pointer().hover(|s| s.bg(white(0.16)).text_color(hex(pal::ON_FILL)));
                    d.on_click(cx.listener(move |_, _, _, cx| cx.emit(Ev::Go(to.clone()))))
                }
            };
            row = row.child(tip(d, c.tip.clone()), Some(probe::id("eq", Some(&c.name))));
        }
        if !away.is_empty() {
            let b = side_btn("eq-more", &more(away.len())).font_weight(FontWeight::BOLD).ml(u(6.)).mb(u(4.)).px(u(10.));
            let names = away.iter().map(|i| chips[*i].name.clone()).collect::<Vec<_>>().join("・");
            let b = tip(b, format!("入りきらないデータ元: {names}")).on_click(cx.listener(|me, _, _, cx| me.bar_flip(cx)));
            let mut at = Row::new(div().relative().flex_none()).child(b, Some("eq-more".into()));
            if self.bar.open {
                let mut list = Row::new(div().flex().flex_col());
                for c in away.iter().map(|i| &chips[*i]) {
                    let (id, to, off) = (probe::id("eq", Some(&c.screen)), c.screen.clone(), c.off);
                    let d = select_opt(c.name.clone(), false).id(id).min_h(u(32.));
                    let d = d.when(off, |d| d.text_color(hex(pal::DISABLED)).cursor_not_allowed()).when(!off, |d| {
                        d.cursor_pointer().on_click(cx.listener(move |me, _, _, cx| {
                            me.bar.open = false;
                            cx.emit(Ev::Go(to.clone()));
                        }))
                    });
                    list = list.child(tip(d, c.tip.clone()), Some(probe::id("eq", Some(&c.name))));
                }
                at = at.child(self.under(list.done(), cx), None);
            }
            row = row.child(at.done(), None);
        }
        row.done()
    }

    /// ボタンの右下に浮かべる並び。外を押すと閉じる。
    fn under(&self, list: Div, cx: &mut Cx) -> Div {
        let close = cx.listener(|me, e: &gpui::MouseDownEvent, _, cx| {
            // 開いたボタンの上の押下は、ボタンの側（開く／閉じる）に任せる
            let on =
                |id: &str| cx.try_global::<probe::Probes>().and_then(|p| p.0.get(id).copied()).is_some_and(|b| b.contains(&e.position));
            if !on("eq-more") && !on("ll-src-join") {
                me.bar.open = false;
                cx.notify();
            }
        });
        let list = select_list().id("ll-src-list").occlude().min_w(u(180.)).max_h(u(420.)).overflow_y_scroll().child(list);
        let list = list.text_color(hex(pal::INK)).font_weight(FontWeight::NORMAL).on_mouse_down_out(close);
        div().absolute().right_0().bottom(u(3.)).size(px(0.)).child(drop_right(BTN_H, list, 3))
    }

    fn bar_flip(&mut self, cx: &mut Cx) {
        self.bar.open = !self.bar.open;
        cx.notify();
    }

    /// Esc で面を閉じる。閉じたら true。
    pub(super) fn bar_esc(&mut self, cx: &mut Cx) -> bool {
        cx.notify();
        std::mem::take(&mut self.bar.open)
    }

    /// グループに入っていない元: 読む共有のファイルと、札が並ばない訳。
    fn one(&self, file: &str, place: &str, narrow: bool) -> Div {
        let row = div().flex().flex_1().min_w_0().items_center().h(u(34.)).gap(u(10.)).overflow_hidden();
        let row = row.text_size(u(13.)).text_color(hex(hc::BAR_NOTE)).whitespace_nowrap();
        let row = row.when(!file.is_empty(), |d| {
            let name = line(file.to_string()).min_w_0().text_ellipsis().text_color(hex(pal::ON_FILL)).font_weight(FontWeight::BOLD);
            d.child(div().flex_none().text_size(u(12.)).child("共有のファイル"))
                .child(tip(name.id("ll-src-file"), place.to_string()))
                .child(div().flex_none().w(px(1.)).h(u(14.)).bg(white(0.35)))
        });
        // 点線の枠の小さな空の四角 = 札の入る所が空
        let mark = div().flex_none().size(u(14.)).rounded(u(3.)).border_1().border_dashed().border_color(hex(hc::BAR_LINE));
        let mut why = "グループに入っていません".to_string();
        if !narrow {
            why += "（入れると、同じグループのデータ元がここに札で並びます）";
        }
        row.child(div().flex().min_w_0().items_center().gap(u(7.)).child(mark).child(line(why).min_w_0().text_ellipsis()))
    }

    fn join_btn(&self, groups: &[String], rev: u64, cx: &mut Cx) -> Div {
        let b = side_btn("ll-src-join", JOIN).when(self.bar.open, |d| d.bg(white(0.14)).border_color(hex(pal::ON_FILL)));
        let b = tip(b, format!("{}をグループに入れます（見出しのグループのタブの中の札になります）", self.src.name));
        let b = b.on_click(cx.listener(|me, _, _, cx| me.bar_flip(cx)));
        let mut at = Row::new(div().relative().flex_none()).child(b, Some("ll-src-join".into()));
        if self.bar.open {
            let head = div().px(u(28.)).py(u(4.)).text_size(u(fs::SM)).font_weight(FontWeight::BOLD).text_color(hex(pal::H_META));
            let mut list = Row::new(div().flex().flex_col()).child(head.child(format!("{}をグループに入れる", self.src.name)), None);
            for g in groups {
                let (id, to) = (probe::id("ll-src-to", Some(g)), g.clone());
                let d = select_opt(g.clone(), false).id(id.clone()).min_h(u(30.)).cursor_pointer();
                list = list.child(d.on_click(cx.listener(move |me, _, _, cx| me.join(&to, rev, cx))), Some(id));
            }
            let sub = line("マスタ管理の「データ元」で名前を付けます").text_size(u(11.5)).text_color(hex(pal::MUTED));
            let plus = div().flex_none().w(u(12.)).font_weight(FontWeight::BOLD).text_color(hex(pal::H_INPUT)).child("＋");
            let new = div().flex().items_start().gap(u(6.)).px(u(10.)).py(u(5.)).text_size(u(13.)).text_color(hex(pal::INK));
            let new = new.child(plus).child(div().flex().flex_col().gap(u(2.)).child(line("新しいグループ…")).child(sub));
            let new = new.hover(|s| s.bg(hex(pal::LL_PALE))).id("ll-src-new").cursor_pointer();
            let new = new.border_t_1().border_color(hex(pal::LINE_SOFT)).on_click(cx.listener(|me, _, _, cx| {
                me.bar_esc(cx);
                later(cx);
            }));
            at = at.child(self.under(list.child(new, Some("ll-src-new".into())).done(), cx), None);
        }
        at.done()
    }

    /// グループに入れる（データ元の行の右クリックの「グループ（押すと移す）」と同じ口）。
    fn join(&mut self, group: &str, rev: u64, cx: &mut Cx) {
        self.bar.open = false;
        if std::mem::replace(&mut self.bar.busy, true) {
            return;
        }
        let path = format!("/api/sources/{}/quick", crate::api::enc(self.src.key()));
        let task = api(cx).send(cx, "POST", &path, String::new(), json!({"グループ": group, "base_rev": rev}));
        let (name, group) = (self.src.name.clone(), group.to_string());
        cx.spawn(async move |this, cx| {
            let got = task.await;
            let _ = this.update(cx, |me, cx| {
                me.bar.busy = false;
                match got {
                    Ok(_) => me.tell(format!("{name}をグループ「{group}」に入れました"), cx),
                    Err(e) => crate::save::read(cx, false, "グループに入れられませんでした", e, None),
                }
                // 断られたときも読み直す（ほかの PC が先に替えたときは、版の番号が進んでいる）
                cx.emit(Ev::Sources);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}

/// マスタがまだ無いときの、足し方の案内。
pub fn no_master() -> Div {
    let p = |t: &str| div().mb(u(10.)).line_height(u(23.8)).child(t.to_string());
    let go = primary_btn("データ元を開く…").id("ll-src-open").on_click(|_, _, cx| later(cx));
    let card = div().max_w(u(640.)).px(u(28.)).py(u(24.)).rounded(u(12.)).border_1().border_color(hex(pal::LINE)).bg(hex(pal::SURFACE));
    let card = card.shadow(crate::widgets::shadow_sm()).text_color(hex(pal::INK)).text_size(u(fs::MD));
    let card =
        card.child(div().mb(u(10.)).text_size(u(18.)).font_weight(FontWeight::BOLD).child(SharedString::from("マスタはまだありません")));
    let card = card
        .child(p("製造条件・設備などのマスタ（共有の .sqlite3・.parquet）を、マスタ管理の「データ元」で足すと、ここに 1 つずつ札で並びます（役割を「マスタ」にします）。"))
        .child(p("足したマスタは、品質データ・作業実績・仕掛に「結合」で合わせ、列として使えます（鍵の列は自由に選べます）。"));
    div().p(u(GAP)).child(Row::new(card.flex().flex_col().items_start()).child(go, Some("ll-src-open".into())).done())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 札は後ろから「ほか n 件」へ入れる。いま開いている札は残す
    #[test]
    fn chips_fold_from_the_end() {
        let w = [50., 50., 50., 50.];
        assert_eq!(hidden(&w, Some(3), 206., 40.), Vec::<usize>::new());
        assert_eq!(hidden(&w, Some(3), 205., 40.), [2]);
        assert_eq!(hidden(&w, Some(0), 150., 40.), [2, 3]);
        assert_eq!(hidden(&w, Some(1), 10., 40.), [0, 2, 3]);
    }
}

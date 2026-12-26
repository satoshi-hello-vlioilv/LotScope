//! 組む所の ① データの下の設備の欄（段 G2c-4a。今の画面の dashboard-editor.js の equipHtml・eorderHtml・egroupHtml）:
//! 設備（選ぶ・チェックの並び）→ 並び（決まった順・手で並べる表）→ 出し方（系列・図を並べる・合算・グループ合算の札と、合算の名前・
//! グループ〈このパネルで作る・マスタ〉・グループに入らない設備）。設備を行・列に置いていれば、出し方は置いた所の知らせだけ。
//! 決まり（何を出すか・押すと組みがどう変わるか）は model::esplit が持ち、ここは描いて押した物を EqAct につなぐ。

use super::compose::{de_row, hint, icon_btn, press, seg, segs_box, Cx, DeAct, LabelLine, SUB_BG};
use super::Dashboard;
use crate::model::esplit::{self as es, EqOrder, EqPick, EqSplit, EqVm};
use crate::probe::{self, Row};
use crate::theme::{pal, u};
use crate::widgets::{checkbox, edit_field, hex, line, link_btn, path_icon};
use gpui::prelude::*;
use gpui::{div, Div, FontWeight, SharedString, Window};

/// 設備の欄の操作（data-de-eqopen・eqall〈ck-deq-clear も〉・ck-deq・eord・eomove・split・egsrc・egadd・egdel・egm・eqput）。
#[derive(Clone, Debug, PartialEq)]
pub enum EqAct {
    Open,
    All,
    Ck(String),
    Eord(bool),
    Move(usize, i64),
    Split(String),
    Src(String),
    GAdd,
    GDel(usize),
    GMember(usize, String),
    Put(String),
}

/// チェックの並びの 1 つの最小の幅と間（.df-grid: minmax(130px, 1fr)・gap 4）。
const CK_MIN: f32 = 130.;
const CK_GAP: f32 = 4.;
/// 選ぶ箱・グループの行の左の空き（.de-eqbox・.de-eg: margin-left 60）。
const BOX_LEFT: f32 = 60.;
/// 並びの表の縁と段の色（.de-eord: 縁 #d5dde3・段の間 #edf1f4・偶数段 #f7f9fa・⋮⋮ #6f7f88・番号 #5a6f77）。
const EO_LINE: u32 = 0xd5dde3;
const EO_ROW_LINE: u32 = 0xedf1f4;
const EO_EVEN: u32 = 0xf7f9fa;
const EO_GRIP: u32 = 0x6f7f88;
const EO_NO: u32 = 0x5a6f77;

/// 置き場（左・上・幅・高さ）。
type Rect4 = (f32, f32, f32, f32);

/// 置けない所の写しの枠と字（.de-ghost.is-bad）
const GHOST_BAD: u32 = 0xc0392b;
const GHOST_BAD_INK: u32 = 0x8a2a1c;

fn act(a: EqAct) -> DeAct {
    DeAct::Eq(a)
}

impl Dashboard {
    /// 設備の欄（従の段 .de-sub の面）。何も無ければ None（今の画面も面を出さない）。w は右の欄の中身の幅。
    pub(super) fn de_equip(&mut self, x: &EqVm, w: f32, cx: &mut Cx) -> Option<Div> {
        let pick = x.pick.as_ref()?;
        // 面の中身の幅（.de-sub: 左へ 6 はみ出し・内の余白 6）
        let inner = w + 6. - 12.;
        let mut col = div().flex().flex_col().gap(u(8.));
        col = col.child(self.eq_pick(pick, cx));
        if pick.open {
            col = col.child(self.eq_box(pick, inner - BOX_LEFT, cx));
        }
        if let Some(o) = &x.order {
            col = self.eq_order(col, o, cx);
        }
        if let Some(sp) = &x.split {
            col = self.eq_split(col, sp, inner, cx);
        }
        Some(
            div()
                .ml(u(-6.))
                .mt(u(2.))
                .p(u(6.))
                .rounded(u(8.))
                .bg(hex(SUB_BG))
                .shadow(vec![gpui::BoxShadow {
                    color: hex(pal::LINE),
                    offset: gpui::point(gpui::px(3.), gpui::px(0.)),
                    blur_radius: gpui::px(0.),
                    spread_radius: gpui::px(0.),
                    inset: true,
                }])
                .child(col),
        )
    }

    /// 設備の行（.de-eqbtn: 高さ 30・字 13・選んでいれば藍の縁と字）と「すべてに戻す」。
    fn eq_pick(&mut self, k: &EqPick, cx: &mut Cx) -> Div {
        let ink = if k.on { pal::H_INPUT } else { pal::INK };
        let b = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(u(8.))
            .h(u(30.))
            .max_w(u(420.))
            .px(u(10.))
            .rounded(u(7.))
            .border_1()
            .border_color(hex(if k.on { pal::H_INPUT } else { pal::EDIT_LINE }))
            .bg(hex(pal::EDIT_FIELD))
            .text_size(u(13.))
            .text_color(hex(ink))
            .when(k.on, |d| d.font_weight(FontWeight::BOLD))
            .hover(|s| s.border_color(hex(pal::H_INPUT)))
            .child(line(k.text.clone()))
            .child(div().text_size(u(11.)).text_color(hex(pal::MUTED)).child(if k.open { "▴" } else { "▾" }));
        let mut r = de_row("設備", div().items_center()).sub().child(press(b, "de-eqopen", act(EqAct::Open), cx), Some("de-eqopen".into()));
        if k.on {
            r = r.child(press(link_btn("すべてに戻す"), "de-eqall", act(EqAct::All), cx), Some("de-eqall".into()));
        }
        r.done()
    }

    /// 開いた選ぶ箱（.de-eqbox: 左 60 空け・枠・地 surface-1）。チェックの並び（checklistHtml の形: すべての設備・n を選んでいます・選びを外す・格子）。
    fn eq_box(&mut self, k: &EqPick, w: f32, cx: &mut Cx) -> Div {
        let bx = div()
            .ml(u(BOX_LEFT))
            .p(u(8.))
            .flex()
            .flex_col()
            .gap(u(6.))
            .rounded(u(8.))
            .border_1()
            .border_color(hex(pal::LINE))
            .bg(hex(pal::SURFACE_1));
        let Some(items) = &k.items else {
            return bx.child(div().text_size(u(12.5)).text_color(hex(pal::MUTED)).child("設備を数えています…"));
        };
        let none = k.picked == 0;
        let all = div()
            .flex()
            .items_center()
            .gap(u(5.))
            .text_size(u(13.))
            .font_weight(FontWeight::BOLD)
            .text_color(hex(pal::INK))
            .child(checkbox(none, false, false))
            .child("すべての設備");
        let mut head = Row::new(div().flex().items_center().gap(u(10.)))
            .child(press(all, "ck-deq-all", act(EqAct::All), cx), Some("ck-deq-all".into()));
        if !none {
            head = head
                .child(div().text_size(u(12.)).text_color(hex(pal::MUTED)).child(format!("{} を選んでいます", k.picked)), None)
                .child(press(link_btn("選びを外す"), "ck-deq-clear", act(EqAct::All), cx), Some("ck-deq-clear".into()));
        }
        // 格子（auto-fill minmax(130px, 1fr)・間 4・内 2）
        let avail = (w - 16. - 2. - 4.).max(CK_MIN);
        let cols = (((avail + CK_GAP) / (CK_MIN + CK_GAP)).floor() as usize).max(1);
        let mut grid = div().id("de-eqgrid").flex().flex_col().gap(u(CK_GAP)).p(u(2.)).max_h(u(210.)).overflow_y_scroll();
        if items.is_empty() {
            grid = grid.child(div().text_size(u(12.5)).text_color(hex(pal::MUTED)).child("当たる値がありません"));
        }
        for chunk in items.chunks(cols) {
            let mut r = Row::new(div().flex().gap(u(CK_GAP)));
            for it in chunk {
                let id = probe::id("ck-deq", Some(&it.value));
                let d = div()
                    .flex()
                    .flex_1()
                    .flex_basis(gpui::relative(0.))
                    .min_w_0()
                    .items_center()
                    .gap(u(6.))
                    .px(u(7.))
                    .py(u(4.))
                    .rounded(u(7.))
                    .border_1()
                    .border_color(hex(if it.on { pal::H_INPUT } else { pal::LINE }))
                    .bg(hex(if it.on { pal::INPUT_SOFT } else { pal::SURFACE }))
                    .text_size(u(13.))
                    .text_color(hex(pal::INK))
                    .child(checkbox(it.on, false, false))
                    .child(div().flex_1().min_w_0().overflow_hidden().text_ellipsis().whitespace_nowrap().child(if it.label.is_empty() {
                        "（空欄）".to_string()
                    } else {
                        it.label.clone()
                    }))
                    .child(div().flex_none().text_size(u(11.5)).text_color(hex(pal::MUTED)).child(it.n.clone()));
                r = r.child(press(d, &id, act(EqAct::Ck(it.value.clone())), cx), Some(id));
            }
            for _ in chunk.len()..cols {
                r = r.child(div().flex_1().flex_basis(gpui::relative(0.)), None);
            }
            grid = grid.child(r.done());
        }
        let mut bx = bx.child(head.done()).child(grid);
        if k.more > 0 {
            bx = bx.child(div().text_size(u(12.)).text_color(hex(pal::MUTED)).child(format!("ほか {}（検索で絞ってください）", k.more)));
        }
        bx
    }

    /// 並び（決まった順・手で並べるの札と添え書き）と、手で並べているときの番号つきの表（.de-eord）。
    fn eq_order(&mut self, col: Div, o: &EqOrder, cx: &mut Cx) -> Div {
        let mut segs = Row::new(segs_box());
        for (i, (k, n, _)) in es::EORDS.iter().enumerate() {
            let on = o.hand == !k.is_empty();
            let id = probe::id("de-eord", Some(if k.is_empty() { "def" } else { k }));
            segs = segs.child(press(seg(n, on, (i, es::EORDS.len())), &id, act(EqAct::Eord(!k.is_empty())), cx), Some(id));
        }
        let r =
            de_row("並び", div().items_center()).sub().line(LabelLine::First).child(segs.done(), None).child(hint(&o.hint), None).done();
        let col = col.child(r);
        if !o.hand {
            return col;
        }
        let Some(keys) = &o.keys else {
            return col.child(de_row("", div().items_center()).sub().child(hint("設備を数えています…"), None).done());
        };
        let many = keys.len() > es::EO_MANY;
        let rows = keys.len().div_ceil(if many { 2 } else { 1 });
        let mut cols_d = div().flex();
        let drag = self.eo_drag.as_ref().filter(|d| d.on).map(|d| d.from);
        for c in 0..(if many { 2 } else { 1 }) {
            let mut list = div().flex().flex_col().flex_1().min_w_0();
            if c > 0 {
                list = list.border_l_1().border_color(hex(EO_ROW_LINE));
            }
            let mut list = Row::new(list);
            for (j, i) in (c * rows..((c + 1) * rows).min(keys.len())).enumerate() {
                let n = &keys[i];
                let last = j + 1 == rows || i + 1 == keys.len();
                let mut li = Row::new(
                    div()
                        .flex()
                        .items_center()
                        .gap(u(4.))
                        .h(u(26.))
                        .pl(u(6.))
                        .pr(u(4.))
                        .text_size(u(12.5))
                        .when(i % 2 == 1, |d| d.bg(hex(EO_EVEN)))
                        .when(!last, |d| d.border_b_1().border_color(hex(EO_ROW_LINE)))
                        // 引いている元の札は淡く（今の画面の is-src）
                        .when(drag == Some(i), |d| d.opacity(0.4)),
                )
                .child(self.eo_grip(n, i, cx), Some(probe::id("de-eogrip", Some(&i.to_string()))))
                .child(div().min_w(u(18.)).flex().justify_end().text_size(u(11.5)).text_color(hex(EO_NO)).child((i + 1).to_string()), None)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .font_weight(FontWeight::BOLD)
                        .text_color(hex(pal::INK))
                        .child(n.clone()),
                    None,
                );
                for (d, g) in [(-1i64, "↑"), (1, "↓")] {
                    let ok = if d < 0 { i > 0 } else { i + 1 < keys.len() };
                    let id = probe::id("de-eomove", Some(&format!("{i}:{d}")));
                    // .de-eoc .icon-btn（24×22・字 13。端は押せず淡い）
                    let b = icon_btn(g, 24., 22., 13., ok);
                    li = if ok { li.child(press(b, &id, act(EqAct::Move(i, d)), cx), Some(id)) } else { li.child(b, Some(id)) };
                }
                list = list.child(li.done(), Some(probe::id("de-eorow", Some(&i.to_string()))));
            }
            cols_d = cols_d.child(list.done());
        }
        let table = div()
            .w_full()
            .max_w(u(if many { 520. } else { 320. }))
            .rounded(u(8.))
            .border_1()
            .border_color(hex(EO_LINE))
            .bg(hex(pal::SURFACE))
            .overflow_hidden()
            .child(cols_d);
        col.child(de_row("", div().items_start()).sub().line(LabelLine::Top).child(table, Some("de-eordlist".into())).done())
    }

    /// 出し方の行（札と説明と「設備を行に置く・列に置く」、または置いた所の知らせ）と、その下のまとめ方の行。
    fn eq_split(&mut self, mut col: Div, sp: &EqSplit, inner: f32, cx: &mut Cx) -> Div {
        if let Some(m) = &sp.mode {
            // 合わせた表: 行は設備と決まっているので、まとめ方だけを選ぶ
            let sel = self.de_select("de-egmode", m, 220., cx);
            col = col
                .child(de_row("まとめる", div().items_center()).sub().line(LabelLine::First).child(sel, Some("de-egmode".into())).done());
            return self.eq_groups(col, sp, inner, cx);
        }
        if !sp.placed.is_empty() {
            return col.child(de_row("出し方", div().items_center()).sub().child(hint(&sp.placed), None).done());
        }
        let mut chips = Row::new(div().flex().gap(u(6.)));
        for c in &sp.chips {
            let ico = es::SPLITS.iter().find(|x| x.0 == c.key).map(|x| x.3).unwrap_or("");
            let ink = if c.on { pal::H_INPUT } else { pal::H_META };
            let d = div()
                .flex()
                .flex_none()
                .items_center()
                .gap(u(5.))
                .h(u(30.))
                .px(u(8.))
                .rounded(u(7.))
                .border_1()
                .border_color(hex(if c.on { pal::H_INPUT } else { pal::EDIT_LINE }))
                .bg(hex(if c.on { pal::INPUT_SOFT } else { pal::EDIT_FIELD }))
                .text_size(u(12.5))
                .font_weight(FontWeight::BOLD)
                .text_color(hex(ink))
                .whitespace_nowrap()
                .hover(|s| s.border_color(hex(pal::H_INPUT)))
                .child(div().w(u(16.)).h(u(13.)).flex_none().overflow_hidden().child(path_icon(ico, 16., hex(ink))))
                .child(c.name.clone());
            let id = probe::id("de-split", Some(&c.key));
            chips = chips.child(press(d, &id, act(EqAct::Split(c.key.clone())), cx), Some(id));
        }
        let mut put = Row::new(div().flex().flex_wrap().items_center().gap(u(6.))).child(hint("設備を"), None);
        for (role, n, tip) in [
            ("rows", "行に置く", "設備を行の段の頭に置きます（設備ごとの行）"),
            ("cols", "列に置く", "設備を列の段の頭に置きます（設備ごとの列・系列）"),
        ] {
            let id = probe::id("de-eqput", Some(role));
            let _ = tip;
            let b = div()
                .flex()
                .items_center()
                .h(u(26.))
                .px(u(10.))
                .rounded(u(7.))
                .border_1()
                .border_color(hex(pal::LINE))
                .bg(hex(pal::SURFACE))
                .text_size(u(12.5))
                .font_weight(FontWeight::BOLD)
                .text_color(hex(pal::H_META))
                .hover(|s| s.border_color(hex(pal::H_INPUT)))
                .child(n);
            put = put.child(press(b, &id, act(EqAct::Put(role.to_string())), cx), Some(id));
        }
        let bx = div().flex().flex_col().gap(u(5.)).flex_1().min_w_0().child(chips.done()).child(hint(&sp.why)).child(put.done());
        col = col.child(de_row("出し方", div().items_start()).sub().line(LabelLine::First).child(bx, None).done());
        self.eq_groups(col, sp, inner, cx)
    }

    /// まとめ方の中身（グループの決め方・合算の名前・このパネルで作るグループ・マスタの組・入らない設備）。
    fn eq_groups(&mut self, mut col: Div, sp: &EqSplit, inner: f32, cx: &mut Cx) -> Div {
        if let Some(src) = &sp.src {
            let mut segs = Row::new(segs_box());
            for (i, (k, n)) in es::EG_SRCS.iter().enumerate() {
                let id = probe::id("de-egsrc", Some(k));
                segs = segs.child(press(seg(n, src == k, (i, es::EG_SRCS.len())), &id, act(EqAct::Src(k.to_string())), cx), Some(id));
            }
            col = col.child(de_row("", div().items_center()).sub().child(segs.done(), None).done());
        }
        if let Some((_, h)) = &sp.sum {
            let st = self.fields.de.egname.clone();
            let ring = self.fields.ring(&st);
            let name = div().text_size(u(12.5)).text_color(hex(pal::H_META)).child("名前");
            let field = div().w(u(160.)).child(edit_field(&st, 30., 13., ring, false));
            col = col.child(
                de_row("", div().items_center()).sub().child(name, None).child(field, Some("de-egname".into())).child(hint(h), None).done(),
            );
        }
        if let Some(gs) = &sp.groups {
            for (k, g) in gs.iter().enumerate() {
                col = col.child(self.eq_group(k, g, cx));
            }
            let add = div()
                .flex()
                .items_center()
                .h(u(28.))
                .px(u(10.))
                .rounded(u(7.))
                .border_1()
                .border_color(hex(pal::LINE))
                .bg(hex(pal::SURFACE))
                .text_size(u(12.5))
                .font_weight(FontWeight::BOLD)
                .text_color(hex(pal::H_INPUT))
                .hover(|s| s.border_color(hex(pal::H_INPUT)))
                .child("＋ グループ");
            let mut r = de_row("", div().items_center()).sub().child(press(add, "de-egadd", act(EqAct::GAdd), cx), Some("de-egadd".into()));
            r = r.child(hint(if sp.counting { "設備を数えています…" } else { "設備の札を押すと、グループに入ります" }), None);
            col = col.child(r.done());
        }
        if let Some(m) = &sp.master {
            let label = if m.sets.is_empty() { "（設備グループがまだありません）".to_string() } else { m.cur.clone() };
            let sel = self.de_select("de-egset", &label, 140., cx);
            col = col.child(
                de_row("", div().items_center())
                    .sub()
                    .child(sel, Some("de-egset".into()))
                    .child(hint("マスタ管理の「設備グループ」で足す・直す（直すと、このパネルにもすぐ効きます）"), None)
                    .done(),
            );
            if !m.prev.is_empty() {
                let mut prev = div().flex().flex_col().gap(u(2.)).text_size(u(12.5)).text_color(hex(pal::H_META));
                for (n, t) in &m.prev {
                    prev = prev.child(
                        div()
                            .flex()
                            .gap(u(8.))
                            .child(div().flex_none().font_weight(FontWeight::BOLD).text_color(hex(pal::INK)).child(n.clone()))
                            .child(div().min_w_0().child(t.clone())),
                    );
                }
                col = col.child(de_row("", div().items_center()).sub().child(prev, Some("de-egprev".into())).done());
            }
        }
        if let Some(rest) = &sp.rest {
            let sel = self.de_select("de-egrest", rest, 160., cx);
            let r = div().text_size(u(12.5)).text_color(hex(pal::H_META)).child("グループに入らない設備");
            col = col.child(de_row("", div().items_center()).sub().child(r, None).child(sel, Some("de-egrest".into())).done());
        }
        let _ = inner;
        col
    }

    /// このパネルで作るグループ 1 つ（.de-eg: 左 60 空け・枠・名前の欄・設備の丸い札・×）。
    fn eq_group(&mut self, k: usize, g: &es::EgGroup, cx: &mut Cx) -> Div {
        let mut r =
            Row::new(div().ml(u(BOX_LEFT)).flex().items_start().gap(u(6.)).p(u(6.)).rounded(u(8.)).border_1().border_color(hex(pal::LINE)));
        if let Some(st) = self.fields.de.egg.get(k).cloned() {
            let ring = self.fields.ring(&st);
            r = r.child(
                div().flex_none().w(u(130.)).child(edit_field(&st, 28., 13., ring, false).font_weight(FontWeight::BOLD)),
                Some(probe::id("de-eggname", Some(&k.to_string()))),
            );
        }
        let mut mem = Row::new(div().flex().flex_wrap().gap(u(4.)).flex_1().min_w_0());
        for (n, on, _title) in &g.members {
            let id = probe::id("de-egm", Some(&format!("{k}:{n}")));
            let b = div()
                .flex()
                .items_center()
                .h(u(26.))
                .px(u(9.))
                .rounded(u(999.))
                .border_1()
                .border_color(hex(if *on { pal::H_INPUT } else { pal::LINE }))
                .bg(hex(if *on { pal::H_INPUT } else { pal::SURFACE }))
                .text_size(u(12.5))
                .text_color(hex(if *on { pal::ON_FILL } else { pal::H_META }))
                .when(*on, |d| d.font_weight(FontWeight::BOLD))
                .child(n.clone());
            mem = mem.child(press(b, &id, act(EqAct::GMember(k, n.clone())), cx), Some(id));
        }
        // グループを外す × も組む所の .icon-btn（枠つき。書式のタブの × と同じ形）
        let x = icon_btn("×", 26., 26., 14., true);
        let id = probe::id("de-egdel", Some(&k.to_string()));
        r.child(mem.done(), None).child(press(x, &id, act(EqAct::GDel(k)), cx), Some(id)).done()
    }

    /// 設備の欄で押した物（組みを直し、要る物〈設備の候補・並べる設備〉を読む）。
    /// 並びの ⋮⋮（左ボタンで下げて 5px 動かすと引き始める。今の画面の data-de-eogrip）。
    fn eo_grip(&self, name: &str, i: usize, cx: &mut Cx) -> gpui::Stateful<Div> {
        self.eo_grip_of(name, i, es::EoWhat::Equip, cx)
    }

    /// 何の並びか（設備・合わせた表の行・行のグループ）を決めた ⋮⋮。
    pub(super) fn eo_grip_of(&self, name: &str, i: usize, what: es::EoWhat, cx: &mut Cx) -> gpui::Stateful<Div> {
        let n = name.to_string();
        div()
            .id(SharedString::from(format!("de-eogrip-{}-{name}", what.key())))
            .px(u(2.))
            .cursor_grab()
            .text_color(hex(EO_GRIP))
            .child("⋮⋮")
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(move |me, e: &gpui::MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    me.eo_drag = Some(es::EoDrag::new(&n, i, what.clone(), e.position.x.as_f32(), e.position.y.as_f32()));
                    cx.notify();
                }),
            )
    }

    /// 引いている元の札か（点線の空きにする）。
    pub(super) fn eo_src(&self, what: &es::EoWhat, name: &str) -> bool {
        self.eo_drag.as_ref().is_some_and(|d| d.on && d.name == name && d.what == *what)
    }

    /// 並びの札と表の置き場（描いた所の控えから。札は並びの順）。
    fn eo_rects(&self, cx: &Cx) -> (Vec<Rect4>, Option<Rect4>) {
        let Some(p) = cx.try_global::<probe::Probes>() else { return (Vec::new(), None) };
        let r = |b: &gpui::Bounds<gpui::Pixels>| (b.origin.x.as_f32(), b.origin.y.as_f32(), b.size.width.as_f32(), b.size.height.as_f32());
        let of = |k: &str, xs: &[String]| xs.iter().map_while(|x| p.0.get(&format!("{k}={x}")).map(r)).collect();
        match self.eo_drag.as_ref().map(|d| &d.what) {
            Some(es::EoWhat::Row(keys)) => (of("de-row", keys), p.0.get("de-rows").map(r)),
            Some(es::EoWhat::Group(names)) => (of("de-rgrp", names), p.0.get("de-rows").map(r)),
            _ => ((0..).map_while(|i| p.0.get(&format!("de-eorow={i}")).map(r)).collect(), p.0.get("de-eordlist").map(r)),
        }
    }

    fn eo_move(&mut self, x: f32, y: f32, pressed: bool, window: &mut Window, cx: &mut Cx) {
        if !pressed {
            self.eo_up(window, cx);
            return;
        }
        let (rows, list) = self.eo_rects(cx);
        if self.eo_drag.as_mut().is_some_and(|d| d.moved(x, y, &rows, list)) {
            cx.notify();
        }
    }

    /// 放した: 入る所があれば並べ替える（同じ所なら何もしない。今の画面の done）。
    fn eo_up(&mut self, window: &mut Window, cx: &mut Cx) {
        let Some(d) = self.eo_drag.take() else { return };
        cx.notify();
        let Some(to) = d.to.filter(|_| d.on) else { return };
        if d.what != es::EoWhat::Equip {
            self.board_drop(&d, to, window, cx);
            return;
        }
        let Some(c) = self.de() else { return };
        let all = c.eq.all_now(c.t()).map(<[_]>::to_vec);
        if es::eo_drop(c.t_mut(), all.as_deref(), &d.name, to) {
            self.de_changed(cx);
            self.de_sync(window, cx);
        }
    }

    /// 引いている間の層（窓のどこでも指を受ける所と、入る所の線〈今の画面の .de-dropline〉）。
    pub(super) fn eo_layer(&self, cx: &mut Cx) -> Option<gpui::AnyElement> {
        let d = self.eo_drag.as_ref()?;
        let me = cx.entity().downgrade();
        let me2 = me.clone();
        let listen = crate::view::dnd::listen(
            move |x, y, pressed, w, cx| {
                let _ = me.update(cx, |me, cx| me.eo_move(x, y, pressed, w, cx));
            },
            move |w, cx| {
                let _ = me2.update(cx, |me, cx| me.eo_up(w, cx));
            },
        );
        let (rows, list) = self.eo_rects(cx);
        // 合わせた表の行は、札の写しを並びの右に出し、入る番目（置けない所なら、置ける所）を言う（並びと入る所の線を隠さない）
        let ghost = list.filter(|_| d.on && d.what != es::EoWhat::Equip).map(|(l, _, w, _)| {
            let (to, ok) = self.board_ghost(d);
            div()
                .absolute()
                .left(gpui::px(l + w + 12.))
                .top(gpui::px(d.at.1 - 15.))
                .flex()
                .items_center()
                .gap(u(10.))
                .h(u(30.))
                .px(u(10.))
                .rounded(u(8.))
                .border_1()
                .border_color(hex(if ok { pal::H_INPUT } else { GHOST_BAD }))
                .bg(hex(pal::SURFACE))
                .shadow(crate::widgets::shadow_sm())
                .text_size(u(13.))
                .whitespace_nowrap()
                .child(div().font_weight(FontWeight::BOLD).text_color(hex(pal::INK)).child(format!("⋮⋮ {}", d.name)))
                .child(
                    div()
                        .text_size(u(12.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(hex(if ok { pal::H_INPUT } else { GHOST_BAD_INK }))
                        .child(to),
                )
        });
        let line =
            d.to.filter(|_| d.on)
                .and_then(|to| es::eo_line(&rows, d.from, to))
                .map(|(l, t, w)| div().absolute().left(u(l)).top(u(t)).w(u(w)).h(u(3.)).rounded(u(2.)).bg(hex(crate::view::dnd::ON_LINE)));
        let layer =
            div().absolute().top_0().left_0().size_full().when(d.on, |x| x.cursor_grabbing()).child(listen).children(line).children(ghost);
        Some(
            gpui::deferred(gpui::anchored().position(gpui::point(gpui::px(0.), gpui::px(0.))).child(layer))
                .with_priority(4)
                .into_any_element(),
        )
    }

    pub(super) fn eq_act(&mut self, a: EqAct, window: &mut Window, cx: &mut Cx) {
        let Some(c) = self.de() else { return };
        let mut msg: Option<String> = None;
        let mut changed = true;
        match a {
            EqAct::Open => {
                c.eq.open = !c.eq.open;
                changed = false;
            }
            EqAct::All => es::set_equips(c.t_mut(), Vec::new()),
            EqAct::Ck(v) => {
                let items = c.eq.items_now(&c.eq_host()).map(<[_]>::to_vec).unwrap_or_default();
                es::toggle_equip(c.t_mut(), &items, &v);
            }
            EqAct::Eord(hand) => {
                // 手で並べる: 並べる設備を読んでから、いまの並びで始める（今の画面の loadEoAll → eorderKeys）
                if hand && c.eq.need_all(c.t()) {
                    self.eq_load_all(true, cx);
                    return;
                }
                let all = c.eq.all_now(c.t()).map(<[_]>::to_vec);
                msg = es::set_eord(c.t_mut(), hand, all.as_deref()).map(str::to_string);
            }
            EqAct::Move(i, d) => {
                let all = c.eq.all_now(c.t()).map(<[_]>::to_vec);
                changed = es::eo_move(c.t_mut(), all.as_deref(), i, d);
            }
            EqAct::Split(v) => {
                let sets = c.eg_sets.clone();
                es::set_split(c.t_mut(), &v, &sets);
            }
            EqAct::Src(v) => {
                let sets = c.eg_sets.clone();
                es::set_egsrc(c.t_mut(), &v, &sets);
            }
            EqAct::GAdd => {
                if let Err(e) = es::eg_add(c.t_mut()) {
                    msg = Some(e);
                    changed = false;
                }
            }
            EqAct::GDel(k) => es::eg_del(c.t_mut(), k),
            EqAct::GMember(k, n) => es::eg_member(c.t_mut(), k, &n),
            EqAct::Put(role) => {
                if let Err(e) = es::eq_put(c.t_mut(), &role, crate::model::compose::MAX_DIMS) {
                    msg = Some(e);
                    changed = false;
                }
            }
        }
        if changed {
            self.de_changed(cx);
        }
        self.de_sync(window, cx);
        self.eq_load(cx);
        if let Some(m) = msg {
            self.say(&m, cx);
        }
        cx.notify();
    }

    /// 要る物を読む（設備の候補: 開いている・このパネルでグループを作る / 並べる設備: 手で並べている）。
    pub(super) fn eq_load(&mut self, cx: &mut Cx) {
        let Some(c) = self.input.edit.as_ref().and_then(|e| e.compose.as_ref()) else { return };
        if c.eq.want_items(&c.eq_host()) {
            self.eq_load_items(cx);
        }
        let Some(c) = self.input.edit.as_ref().and_then(|e| e.compose.as_ref()) else { return };
        if c.eq.want_all(c.t()) {
            self.eq_load_all(false, cx);
        }
    }

    /// 設備の候補を読む（loadEquips: 期間・条件の件数つき。並びは絞らないその元のすべて）。
    fn eq_load_items(&mut self, cx: &mut Cx) {
        let Some(c) = self.de() else { return };
        let key = es::EqState::items_key(&c.eq_host());
        c.eq.asked = key.clone();
        // 数えるのは eq_host の元と条件（合わせた表の形のままだと、数える側がまとまりを探す。loadEquips の visual: "none" と同じ）
        let mut host = c.eq_host().into_owned();
        host["visual"] = serde_json::json!("none");
        let (all, d) = crate::model::dfilter::equip_asks(&host);
        let a = crate::api::api(cx);
        let all = all.map(|b| a.send(cx, "POST", "/api/dashboard/query", String::new(), b));
        let d = a.send(cx, "POST", "/api/dashboard/query", String::new(), d);
        cx.spawn(async move |this, cx| {
            let all = match all {
                Some(t) => Some(t.await),
                None => None,
            };
            let d = d.await;
            let items = match (all.transpose(), d) {
                (Ok(all), Ok(d)) => crate::model::dfilter::equips_of(all.as_ref(), &d),
                _ => Vec::new(),
            };
            let _ = this.update(cx, |me, cx| {
                let Some(c) = me.de() else { return };
                let p = c.eq_host().into_owned();
                c.eq.take_items(&p, &key, items);
                c.eq.asked.clear();
                cx.notify();
            });
        })
        .detach();
    }

    /// 並べる設備を読む（loadEoAll: 期間・条件で絞らない）。start: 読んだら手で並べるを始める（data-de-eord=hand の続き）。
    fn eq_load_all(&mut self, start: bool, cx: &mut Cx) {
        let Some(c) = self.de() else { return };
        let key = es::EqState::all_key(c.t());
        c.eq.asked_all = key.clone();
        let ask = es::EqState::all_ask(c.t());
        let t = crate::api::api(cx).send(cx, "POST", "/api/dashboard/query", String::new(), ask);
        cx.spawn(async move |this, cx| {
            let r = t.await;
            let all: Vec<String> =
                r.map(|d| crate::model::dfilter::equips_of(None, &d).into_iter().map(|x| x.value).collect()).unwrap_or_default();
            let _ = this.update(cx, |me, cx| {
                let Some(c) = me.de() else { return };
                let p = c.t().clone();
                c.eq.take_all(&p, &key, all);
                c.eq.asked_all.clear();
                if start {
                    let all = c.eq.all_now(c.t()).map(<[_]>::to_vec);
                    let m = es::set_eord(c.t_mut(), true, all.as_deref());
                    me.de_changed(cx);
                    if let Some(m) = m {
                        me.say(m, cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}

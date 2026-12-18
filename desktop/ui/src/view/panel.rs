//! パネル（枠と中身）。枠は dashboard.css の .db-p（白い面・角丸 10・枠 1・影・題の段・添え書き・下の知らせ）、中身は形ごと
//! （数字・横棒・時の縦棒・合わせた表）。置き場と値は見せる値（model::screen::Panel）で決まっていて、ここは描くだけ。

use super::look::{arc, mark, Ink};
use super::table;
use crate::model::bubble::Bubble;
use crate::model::drill;
use crate::model::edit::Tools;
use crate::model::panel::{BarLayout, Bars, Facets, Kpi, Target, Trend};
use crate::model::screen::{Body, EditVm, Panel};
use crate::theme::{dash as dc, fs, pal, u};
use crate::widgets::{alpha, hex, icon, line, rect, shadow_sm, text_at, text_w, Align, Icon};
use gpui::prelude::*;
use gpui::{div, AnyElement, Div, FontWeight, Window};
use serde_json::Value;

/// スライサーが効いている印（.db-sbadge: 題の横の破線の札）。畳むか（絵だけ）は見せる値が決める（model::screen の head_fit）。
fn slice_badge(p: &Panel) -> Div {
    let d = div()
        .flex()
        .flex_shrink(1.)
        .min_w_0()
        .items_center()
        .h(u(20.))
        .rounded(u(999.))
        .border_1()
        .border_dashed()
        .border_color(hex(0x9db5d2))
        .bg(hex(pal::INPUT_SOFT))
        .text_color(hex(pal::H_INPUT))
        .text_size(u(11.5))
        .font_weight(FontWeight::BOLD)
        .whitespace_nowrap()
        .overflow_hidden();
    if p.badge_icon {
        d.px(u(5.)).child(icon(Icon::Filter, 12., hex(pal::H_INPUT)))
    } else {
        d.gap(u(3.)).px(u(7.)).child(icon(Icon::Filter, 11., hex(pal::H_INPUT))).child(line(p.badge.clone()))
    }
}

/// パネルの中の押せる物（見出しの「絞る」・絞り込みの札の ×）。押した時の動きは呼ぶ側（view::dash）が付ける。
#[derive(Clone, Debug, PartialEq)]
pub enum Hit {
    Filter,
    QDrop(String),
    /// 数（明細を開く印）
    Dr(Dr),
    /// 見出しの道具（段 G2c）: 組む（見ているときは編集に入る）・複製・消す（もう一度押すと消える）・狭いパネルの ⋯
    Edit,
    Dup,
    Del,
    More,
}

/// 編集の線の色（dashboard.css の .db-screen.is-edit .db-p の枠・.db-rz の角の印 #9aa7b2）。
const EDIT_LINE: u32 = 0xc9d4de;
const RZ_MARK: u32 = 0x9aa7b2;

/// 四隅の取っ手（.db-rz: 18×18。中に 9×9 の L の印〈線 2.5・端から 3〉。ふだんは薄く、パネルに指を置くか選ぶと藍）。
/// 名前は db-rz=<パネル>:<向き>（今の画面の .db-p[data-id] [data-rz]）。
fn corners(id: &str, sel: bool) -> Div {
    let group: gpui::SharedString = format!("db-p-{id}").into();
    let mut row = crate::probe::Row::new(div().absolute().inset_0());
    for dir in ["nw", "ne", "sw", "se"] {
        let (n, w) = (dir.starts_with('n'), dir.ends_with('w'));
        let mut box_ = div().absolute().size(u(18.));
        box_ = if n { box_.top_0() } else { box_.bottom_0() };
        box_ = if w { box_.left_0() } else { box_.right_0() };
        let mut mark = div().absolute().size(u(9.)).border_color(hex(if sel { pal::H_INPUT } else { RZ_MARK }));
        mark = if n { mark.top(u(3.)).border_t(u(2.5)) } else { mark.bottom(u(3.)).border_b(u(2.5)) };
        mark = if w { mark.left(u(3.)).border_l(u(2.5)) } else { mark.right(u(3.)).border_r(u(2.5)) };
        let mark = if sel { mark } else { mark.opacity(0.5).group_hover(group.clone(), |s| s.opacity(1.).border_color(hex(pal::H_INPUT))) };
        row = row.child(box_.child(mark), Some(crate::probe::id("db-rz", Some(&format!("{id}:{dir}")))));
    }
    row.done()
}

/// 編集の見出しの小さなボタン（.db-pbtn.is-ic: 高さ 24・幅 28 から・左右の余白 6・絵 14）。danger は消す（ふだんは灰・指を置くか
/// 1 回押すと赤の地）。
fn ic_btn(kind: Icon, word: &str, danger: bool, armed: bool, ink: Ink) -> Div {
    let d = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(u(4.))
        .h(u(24.))
        .min_w(u(28.))
        .px(u(6.))
        .rounded(u(6.))
        .border_1()
        .text_size(u(12.))
        .font_weight(FontWeight::BOLD)
        .whitespace_nowrap();
    if armed {
        return d
            .border_color(hex(0xc0392b))
            .bg(hex(0xfbe7e3))
            .text_color(hex(0x8a2a1c))
            .child(icon(kind, 14., hex(0x8a2a1c)))
            .child(word.to_string());
    }
    let (bg, line_c, meta) = ink.btn;
    let (c, hover_bg, hover_line, hover_ink) =
        if danger { (ink.muted, 0xfbe7e3, 0xc0392b, 0x8a2a1c) } else { (meta, bg, pal::H_INPUT, pal::H_INPUT) };
    d.group(IC_GROUP)
        .border_color(hex(line_c))
        .bg(hex(bg))
        .text_color(hex(c))
        .hover(move |s| s.bg(hex(hover_bg)).border_color(hex(hover_line)).text_color(hex(hover_ink)))
        .child(hover_icon(kind, 14., c, hover_ink))
        .when(!word.is_empty(), |d| d.child(word.to_string()))
}

const IC_GROUP: &str = "db-ic";

/// 指を置くと色の替わる絵（今の画面の絵は字の色〈currentColor〉で描くので、ボタンのホバーで絵も藍・赤になる。GPUI の線の絵は色を
/// 描く時に決めるので、2 つの色の絵を重ね、ボタン〈IC_GROUP〉に指が乗った間だけ上の絵を見せる）。
fn hover_icon(kind: Icon, size: f32, c: u32, hc: u32) -> Div {
    div()
        .relative()
        .flex_none()
        .size(u(size))
        .child(div().absolute().inset_0().group_hover(IC_GROUP, |s| s.opacity(0.)).child(icon(kind, size, hex(c))))
        .child(div().absolute().inset_0().opacity(0.).group_hover(IC_GROUP, |s| s.opacity(1.)).child(icon(kind, size, hex(hc))))
}

/// 押せる数（今の画面の data-dr）: 印の字・数の字（数字は単位まで・棒は題）・表の行の見出し（右クリックのメニューの名前）。
#[derive(Clone, Debug, PartialEq)]
pub struct Dr {
    pub key: String,
    pub text: String,
    pub row: String,
}

/// 数の印の押せる物の名前（dr=<パネル>|<印>）。
pub fn dr_id(panel: &str, key: &str) -> String {
    format!("dr={panel}|{key}")
}

/// 押せる数（指の形・ホバーの橙。今の画面の [data-dr]:hover）を、押す口に通す。
pub struct Nums<'a, 'b> {
    pub panel: &'a str,
    pub hook: &'a mut Hook<'b>,
}

impl Nums<'_, '_> {
    /// 押せる数を作る（名前と、描く物）。
    pub fn wrap(&mut self, d: Div, key: String, text: String, row: String) -> (AnyElement, gpui::SharedString) {
        let id = dr_id(self.panel, &key);
        let el = (self.hook)(d, Hit::Dr(Dr { key, text, row }), &id);
        (el, id.into())
    }
}

/// 押せる物に動きを付ける口（要素・押した物・名前〈probe〉→ 描く物）。撮影の道具などで動きが要らないときは、そのまま返す。
pub type Hook<'a> = &'a mut dyn FnMut(Div, Hit, &str) -> AnyElement;

/// パネルの題。スライサーで替えた期間の言葉は、今の画面の .db-tsw と同じ札（淡い藍の地・角の丸み 4・左右の余白 3・外の余白 1・
/// 下の線 1.5 の #9db5d2）にする。題の幅の見積もり（screen.rs の HeadParts の marked の 8）は、この札の余白と外の余白の和。
/// 入らないときは札の後の字から「…」で切る（札の前の字と札は切らない。題はふつう札の前の字が短い）。
fn title(p: &Panel, ink: Ink) -> Div {
    let text =
        || div().whitespace_nowrap().text_size(u(fs::MD)).line_height(u(19.6)).font_weight(FontWeight::BOLD).text_color(hex(ink.ink));
    let row = div().flex().items_center().flex_shrink(1.).min_w(u(fs::MD * 3.)).overflow_hidden();
    let Some(r) = p.title_mark.clone().filter(|r| r.end <= p.title.len()) else {
        return row.child(text().min_w_0().overflow_hidden().text_ellipsis().child(p.title.clone()));
    };
    let (head, word, tail) = (&p.title[..r.start], &p.title[r.clone()], &p.title[r.end..]);
    let chip = text()
        .flex_none()
        .mx(u(1.))
        .px(u(3.))
        .rounded(u(4.))
        .bg(hex(pal::INPUT_SOFT))
        .border_b(u(1.5))
        .border_color(hex(0x9db5d2))
        .text_color(hex(pal::H_INPUT))
        .child(word.to_string());
    let mut row = row;
    if !head.is_empty() {
        row = row.child(text().flex_none().child(head.to_string()));
    }
    row = row.child(chip);
    if !tail.is_empty() {
        row = row.child(text().flex_shrink(1.).min_w_0().overflow_hidden().text_ellipsis().child(tail.to_string()));
    }
    row
}

/// パネルを描く（x・y は窓の座標）。
/// radius は面の角の丸み（案の口 panel.radius。既定は CSS の --radius 10）。
/// ed は編集のとき（選んだパネル・引いているパネル）。
pub fn render(p: &Panel, radius: f32, window: &Window, ed: Option<&EditVm>, mut hook: Hook) -> Div {
    let r = p.rect;
    let (sel, dragged) = ed.map(|e| (e.sel == p.id, e.drag == p.id)).unwrap_or((false, false));
    // 字と線の色（夜の枠は暗い地に明るい字）
    let ink = Ink::of(&p.look.frame);
    // 題に「panel=<id>」の名前（押す操作の筋書きの right:panel=<id> は今の画面と同じく題を右クリックする。題の外は数の印のことがある）
    let mut head = crate::probe::Row::new(div().flex().flex_none().items_center().gap(u(8.)).min_h(u(26.)).h(u(26.)).overflow_hidden());
    if let Some(c) = p.dot {
        head = head.child(div().flex_none().size(u(9.)).rounded(u(999.)).bg(hex(c)), None);
    }
    head = head.child(title(p, ink), Some(crate::probe::id("panel", Some(&p.id))));
    if let Some((n, unit)) = &p.head_num {
        // 中身が低すぎる数字のパネルは、数を題の右に（model::screen の head_num。.db-hnum: 数 15 太字・単位 12 太字・間 3）
        let num = div()
            .flex()
            .flex_none()
            .items_baseline()
            .gap(u(3.))
            .child(
                div()
                    .text_size(u(15.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(hex(if p.emph { dc::EMPH_NUM } else { ink.ink }))
                    .child(n.clone()),
            )
            .when(!unit.is_empty(), |d| {
                d.child(div().text_size(u(12.)).font_weight(FontWeight::BOLD).text_color(hex(ink.muted)).child(unit.clone()))
            });
        head = head.child(num, None);
    }
    if !p.badge.is_empty() {
        head = head.child(slice_badge(p), None);
    }
    head = head.child(div().flex_1(), None);
    if let Some(w) = &p.warn {
        let mut b = div()
            .flex()
            .flex_shrink(1.)
            .min_w_0()
            .max_w(u((r.w * 0.6).min(12. * 26.)))
            .items_center()
            .gap(u(5.))
            .h(u(22.))
            .pl(u(7.))
            .pr(u(9.))
            .rounded(u(999.))
            .bg(hex(pal::AMBER_SOFT))
            .text_color(hex(pal::AMBER_INK))
            .text_size(u(12.))
            .font_weight(FontWeight::BOLD)
            .hover(|s| s.bg(hex(pal::AMBER_PALE)))
            .child(icon(Icon::Warn, 14., hex(pal::AMBER_INK)));
        // 絵と件数に畳んだ札は縮めない（.db-warnb.is-count）
        b = if w.head.is_empty() { b.flex_none().child(w.count.to_string()) } else { b.child(line(w.head.clone())) };
        if !w.more.is_empty() {
            b = b.child(div().flex_none().font_weight(FontWeight::NORMAL).child(w.more.clone()));
        }
        head = head.child(b, None);
    }
    let pbtn = |label: &str, quiet: bool, on: bool| {
        let d = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(u(4.))
            .h(u(24.))
            .px(u(9.))
            .rounded(u(6.))
            .border_1()
            .text_size(u(12.))
            .font_weight(FontWeight::BOLD)
            .text_color(hex(ink.btn.2))
            .whitespace_nowrap();
        let label = label.to_string();
        if quiet {
            d.border_color(gpui::transparent_black()).hover(|s| s.border_color(hex(ink.btn.1)).bg(hex(ink.btn.0))).child(label)
        } else if on {
            // 効いている（.db-filt.is-on: 淡い藍の地・藍の枠と字）
            d.border_color(hex(pal::H_INPUT))
                .bg(hex(pal::INPUT_SOFT))
                .text_color(hex(pal::H_INPUT))
                .child(icon(Icon::Filter, 13., hex(pal::H_INPUT)))
                .child(label)
        } else {
            d.border_color(hex(ink.btn.1))
                .bg(hex(ink.btn.0))
                .opacity(0.75)
                .hover(|s| s.opacity(1.))
                .child(icon(Icon::Filter, 13., hex(ink.btn.2)))
                .child(label)
        }
    };
    let fid = crate::probe::id("db-filter", Some(&p.id));
    let tool = |name: &str| crate::probe::id(name, Some(&p.id));
    match p.tools {
        Tools::View => {
            let filt = hook(pbtn(&p.filt, false, !p.quick.is_empty()), Hit::Filter, &fid);
            let eid = tool("db-edit");
            let edit = hook(pbtn("組む", true, false), Hit::Edit, &eid);
            head = head.child(filt, Some(fid)).child(edit, Some(eid));
        }
        Tools::Edit { .. } | Tools::Composing { filt: true } => {
            let on = !p.quick.is_empty();
            let f = if on {
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .gap(u(4.))
                    .h(u(24.))
                    .min_w(u(28.))
                    .px(u(6.))
                    .rounded(u(6.))
                    .border_1()
                    .border_color(hex(pal::H_INPUT))
                    .bg(hex(pal::INPUT_SOFT))
                    .text_color(hex(pal::H_INPUT))
                    .text_size(u(12.))
                    .font_weight(FontWeight::BOLD)
                    .child(icon(Icon::Filter, 13., hex(pal::H_INPUT)))
                    .child(p.filt.clone())
            } else {
                ic_btn(Icon::Filter, "", false, false, ink)
            };
            head = head.child(hook(f, Hit::Filter, &fid), Some(fid));
            if let Tools::Edit { armed } = p.tools {
                for (name, kind, hit, danger) in [
                    ("db-edit", Icon::Pen, Hit::Edit, false),
                    ("db-dup", Icon::Copy, Hit::Dup, false),
                    ("db-del", Icon::Bin, Hit::Del, true),
                ] {
                    let id = tool(name);
                    let b = ic_btn(kind, if danger && armed { "消す？" } else { "" }, danger, danger && armed, ink);
                    head = head.child(hook(b, hit, &id), Some(id));
                }
            } else {
                head = head.child(composing(ink), None);
            }
        }
        Tools::Composing { filt: false } => head = head.child(composing(ink), None),
        Tools::More => {
            let id = tool("db-more");
            let b = div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .w(u(30.))
                .h(u(24.))
                .rounded(u(6.))
                .border_1()
                .border_color(hex(pal::LINE))
                .bg(hex(pal::SURFACE))
                .text_size(u(15.))
                .font_weight(FontWeight::BOLD)
                .text_color(hex(pal::H_META))
                .hover(|s| s.border_color(hex(pal::H_INPUT)).text_color(hex(pal::H_INPUT)))
                .child("⋯");
            head = head.child(hook(b, Hit::More, &id), Some(id));
        }
    }

    let mut card = div()
        .absolute()
        .left(u(r.x))
        .top(u(r.y))
        .w(u(r.w))
        .h(u(r.h))
        .flex()
        .flex_col()
        .px(u(12.))
        .py(u(8.))
        .bg(hex(pal::SURFACE))
        .rounded(u(radius))
        .shadow(shadow_sm())
        .overflow_hidden();
    // 編集のとき（.db-screen.is-edit .db-p）: 枠 1.5 の淡い灰・選んだパネルは藍・引いている間は薄く。
    // 組んでいるパネル（.is-editing.is-focus）は琥珀の枠と、浮かせる大きな影（0 12px 36px --pop-shadow）。
    // 見せ方の枠と地（帯・線・地・影・夜）は view::look::frame（編集の枠は帯と線の色を上書きする）
    let editing = matches!(p.tools, Tools::Composing { .. });
    let edit_line = ed.map(|_| {
        if editing {
            pal::ACCENT
        } else if sel {
            pal::H_INPUT
        } else {
            EDIT_LINE
        }
    });
    card = super::look::frame(card, &p.look, edit_line, !editing && !sel);
    if editing {
        card = card.shadow(vec![gpui::BoxShadow {
            color: alpha(0x0c2230, 0.22),
            offset: gpui::point(gpui::px(0.), u(12.)),
            blur_radius: u(36.),
            spread_radius: gpui::px(0.),
            inset: false,
        }]);
    }
    if ed.is_some() {
        card = card.group(format!("db-p-{}", p.id)).when(dragged, |d| d.opacity(0.55));
        if let Some(strip) = super::look::edit_strip(&p.look, radius - 1.5) {
            card = card.child(strip);
        }
    }
    if p.emph {
        card = card.child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(u(4.))
                .rounded_tl(u(radius - 1.))
                .rounded_tr(u(radius - 1.))
                .bg(hex(dc::EMPH_BAR)),
        );
    }
    card = card.child(head.done());
    if !p.sub.is_empty() {
        card = card.child(
            line(p.sub.clone())
                .flex_none()
                .mt(u(-2.))
                .mb(u(2.))
                .ml(u(17.))
                .h(u(16.8))
                .text_size(u(12.))
                .line_height(u(16.8))
                .text_color(hex(ink.muted)),
        );
    }
    // この PC の絞り込みの札（.db-pq: 見出しの下・左 17・2 段まで。× で 1 つずつ外す）
    if !p.quick.is_empty() {
        let mut row = crate::probe::Row::new(
            div().flex().flex_none().flex_wrap().gap_x(u(6.)).gap_y(u(4.)).ml(u(17.)).mb(u(4.)).max_h(u(46.)).overflow_hidden(),
        );
        for (k, t) in &p.quick {
            let id = crate::probe::id("db-qdrop", Some(&format!("{}:{k}", p.id)));
            let x = div()
                .flex()
                .items_center()
                .justify_center()
                .size(u(20.))
                .rounded(u(999.))
                .hover(|s| s.bg(alpha(pal::H_INPUT, 0.14)))
                .child("×");
            let chip = div()
                .flex()
                .flex_none()
                .items_center()
                .gap(u(2.))
                .h(u(22.))
                .max_w(u(260.))
                .pl(u(9.))
                .pr(u(2.))
                .rounded(u(999.))
                .border_1()
                .border_color(hex(0xc7d5e6))
                .bg(hex(pal::INPUT_SOFT))
                .text_size(u(12.))
                .font_weight(FontWeight::BOLD)
                .text_color(hex(pal::H_INPUT))
                .child(line(t.clone()))
                .child(crate::probe::Row::new(div().flex_none()).child(hook(x, Hit::QDrop(k.clone()), &id), Some(id)).done());
            row = row.child(chip, None);
        }
        card = card.child(row.done());
    }
    // 数字のパネルの中身は切らない（数の行の高さは今の画面と同じ 1em で、カンマの尾は行の下へ出る。切ると 1280 で「1,200」が「1.200」に見えた。
    // 数は幅と高さに入るまで縮めるので横にははみ出さない。gpui の overflow_x_hidden は縦も要素の枠で切るので使えない〈Style::overflow_mask〉）
    let body = div().relative().flex_1().min_h_0();
    let body = if matches!(p.body, Body::Kpi(_)) { body } else { body.overflow_hidden() };
    let mut nums = Nums { panel: &p.id, hook: &mut hook };
    let body = match &p.body {
        Body::Wait => body.child(note("数えています…", ink)),
        Body::Error(e) => body.child(note(&format!("読めませんでした: {e}"), ink).text_color(hex(pal::DANGER))),
        Body::Later(v) => body.child(note(&format!("この形（{v}）は後の段で移します"), ink)),
        Body::Kpi(_) if p.head_num.is_some() => body,
        Body::Kpi(k) => body.child(kpi(k, p.body_w, p.body_h, window, ink, &mut nums)),
        Body::Facets(f) => body.child(facets(f, window, ink, &mut nums)),
        Body::Bars(b, l) => body.child(bars(b, l, ink, &p.look.style, &mut nums)),
        Body::Trend(t) => body.child(trend(t, p.body_w, p.body_h, ink, &p.look.style, &mut nums)),
        Body::Bubble(b) => body.child(bubble(b, window, ink)),
        Body::Board(b, f, ws) => body.child(table::render(b, f, ws, ink, &mut nums)),
    };
    card = card.child(body);
    if !p.foot.is_empty() {
        card = card.child(line(p.foot.clone()).flex_none().text_size(u(fs::XS)).text_color(hex(ink.meta)));
    }
    if ed.is_some() {
        card = card.child(corners(&p.id, sel));
    }
    card
}

fn note(t: &str, ink: Ink) -> Div {
    div().p(u(8.)).text_size(u(fs::SM)).text_color(hex(ink.muted)).child(t.to_string())
}

/// 設備ごとに並べる（.dp-facets: 格子・間 8。.dp-facet: 枠・角丸 8・淡い地・余白 2 6 4。題は色の印 9×9 と名前 12.5px 太字）。
fn facets(f: &Facets, window: &Window, ink: Ink, nums: &mut Nums) -> Div {
    if f.items.is_empty() {
        return note("当たる設備がありません（設備・条件・期間を見直してください）", ink);
    }
    // 数を収める箱: 大きさの見積もり（model の iw・ih: 枠の内・題の下 22）の後、今の画面は描いた箱（枠 1・余白 6 と 2・4・題 18 を除く）に
    // 収まるまで縮める。kpi は幅から 8 を引いて見るので、その分を足して渡す
    let (fit_w, fit_h) = (f.cw - 2. - 12. + 8., f.ch - 2. - 6. - 18.);
    let mut g = div().flex().flex_wrap().gap(u(8.)).size_full();
    for x in &f.items {
        let head = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(u(6.))
            .h(u(18.))
            .text_size(u(12.5))
            .font_weight(FontWeight::BOLD)
            .text_color(hex(ink.ink))
            .child(div().flex_none().size(u(9.)).rounded(u(2.)).bg(hex(x.color)))
            .child(line(x.name.clone()));
        g = g.child(
            div()
                .flex()
                .flex_col()
                .w(u(f.cw))
                .h(u(f.ch))
                .px(u(6.))
                .pt(u(2.))
                .pb(u(4.))
                .rounded(u(8.))
                .border_1()
                .border_color(hex(pal::LINE_SOFT))
                .bg(hex(pal::SURFACE_1))
                .overflow_hidden()
                .child(head)
                .child(div().flex_1().min_h_0().overflow_hidden().child(kpi(&x.kpi, fit_w, fit_h, window, ink, nums))),
        );
    }
    g
}

/// 数字: 数（入るまで 1px ずつ縮める）・単位・添え書き（数の横に 2 行まで）。
fn kpi(k: &Kpi, w: f32, h: f32, window: &Window, ink: Ink, nums: &mut Nums) -> Div {
    if let Some(t) = &k.target {
        return kpi_target(k, t, w, h, ink);
    }
    let unit_size = |z: f32| (z * 0.32).max(12.);
    let width = |z: f32| {
        text_w(window, &k.text, z, true)
            + if k.unit.is_empty() { 0. } else { text_w(window, &k.unit, unit_size(z), true) + unit_size(z) * 0.18 }
    };
    let mut z = k.size;
    let (limit_w, limit_h) = if k.row { (w * 0.62, h + 1.) } else { (w - 8., h - if k.meta.is_empty() { 0. } else { 22. } + 1.) };
    // 高さは今の画面と同じく行の高さで見る（.dp-num の line-height: 横に並べる形 1・縦 1.05）。字体の上下の幅〈ascent + descent〉で見ると、
    // Noto Sans CJK JP は 1.45em あり、1280 の 1 段のパネル〈中身の高さ 18.75px〉で数が Web より 4px 小さくなった
    let line_h = if k.row { 1. } else { 1.05 };
    while z > 12. && (width(z) > limit_w || z * line_h > limit_h) {
        z -= 1.;
    }
    let num = div()
        .flex()
        .flex_none()
        .items_baseline()
        .child(
            div()
                .text_size(u(z))
                .line_height(u(z * line_h))
                .font_weight(if k.bold { FontWeight::BOLD } else { FontWeight::NORMAL })
                .text_color(hex(k.color.unwrap_or(if k.emph { dc::EMPH_NUM } else { ink.ink })))
                .child(k.text.clone()),
        )
        .when(!k.unit.is_empty(), |d| {
            d.child(
                div()
                    .ml(u(unit_size(z) * 0.18))
                    .text_size(u(unit_size(z)))
                    .font_weight(FontWeight::BOLD)
                    .text_color(hex(ink.muted))
                    .child(k.unit.clone()),
            )
        });
    let num: AnyElement = if k.dr {
        let num = num.cursor_pointer().hover(|s| s.underline().text_decoration_2().text_decoration_color(hex(DR_HOVER)));
        let (el, id) = nums.wrap(num, drill::key(None, &[], &[], 0), format!("{}{}", k.text, k.unit), String::new());
        crate::probe::Row::new(div().flex_none()).child(el, Some(id)).done().into_any_element()
    } else {
        num.into_any_element()
    };
    let meta = div().min_w_0().text_size(u(12.)).line_height(u(16.2)).text_color(hex(ink.muted)).line_clamp(2).child(k.meta.clone());
    let box_ = div().size_full().flex();
    // 書式の配置（今の画面の [data-al]・[data-va]）: 縦に並べる形は横を items・縦を justify で、横 1 列は横を justify・縦を items で
    if k.row {
        let meta = if k.align.is_empty() || k.align == "left" { meta.flex_1() } else { meta.flex_initial() };
        let b = box_.flex_row().gap(u(14.));
        let b = match k.align.as_str() {
            "center" => b.justify_center(),
            "right" => b.justify_end(),
            _ => b,
        };
        let b = match k.valign.as_str() {
            "top" => b.items_start(),
            "bottom" => b.items_end(),
            _ => b.items_center(),
        };
        b.child(num).when(!k.meta.is_empty(), |d| d.child(meta))
    } else {
        let b = box_.flex_col();
        let (b, meta) = match k.align.as_str() {
            "center" => (b.items_center(), meta.text_center()),
            "right" => (b.items_end(), meta.text_right()),
            _ => (b, meta),
        };
        let b = match k.valign.as_str() {
            "top" => b.justify_start(),
            "bottom" => b.justify_end(),
            _ => b.justify_center(),
        };
        b.child(num).when(!k.meta.is_empty(), |d| d.child(meta))
    }
}

/// 目標までの棒の地（.dp-track の #e4e9ee）と、届いた達成率の色（.is-ok）。
const TRACK: u32 = 0xe4e9ee;
const RATE_OK: u32 = 0x1d6b46;

/// 目標に対する進み（今の画面の kpiTarget）: bar … 数と達成率の行・目標までの棒・目標と添え書き（縦に並べ、間 6）／
/// row … 中身が 90px 未満の 1 行に数・棒・達成率と目標／gauge … 半円のメーター（真ん中に数・下に達成率と目標・添え書き）。
fn kpi_target(k: &Kpi, t: &Target, w: f32, h: f32, ink: Ink) -> Div {
    let num_c = hex(t.ncolor.unwrap_or(if k.emph { dc::EMPH_NUM } else { ink.ink }));
    let unit_z = (t.size * 0.32).max(12.);
    let num = |z: f32| {
        div()
            .flex()
            .flex_none()
            .items_baseline()
            .child(
                div()
                    .text_size(u(z))
                    .line_height(u(z * 1.05))
                    .font_weight(if k.bold { FontWeight::BOLD } else { FontWeight::NORMAL })
                    .text_color(num_c)
                    .child(t.num.clone()),
            )
            .when(!t.unit.is_empty(), |d| {
                d.child(
                    div()
                        .ml(u(unit_z * 0.18))
                        .text_size(u(unit_z))
                        .font_weight(FontWeight::BOLD)
                        .text_color(hex(ink.muted))
                        .child(t.unit.clone()),
                )
            })
    };
    let ok_mark = if t.ok { "✓ " } else { "" };
    let rate_c = hex(if t.ok { RATE_OK } else { ink.meta });
    let goal = format!("{}{}", t.goal, t.unit);
    let track = || {
        div()
            .h(u(10.))
            .rounded(u(5.))
            .bg(hex(TRACK))
            .overflow_hidden()
            .child(div().h_full().w(gpui::relative(t.fill as f32)).rounded(u(5.)).bg(hex(t.color)))
    };
    let small = |x: String| div().text_size(u(12.)).text_color(hex(ink.muted)).whitespace_nowrap().child(x);
    match t.look.as_str() {
        "gauge" => {
            let r = (h - 34.).min(w / 2. - 12.).max(24.);
            let (cx, cy) = (w / 2., r + 6.);
            let th = (r * 0.22).max(8.);
            let a = std::f32::consts::PI * (1. - t.fill as f32);
            let mut dial =
                div().relative().flex_none().w(u(w)).h(u(cy + 4.)).child(arc((cx, cy), r, th, std::f32::consts::PI, 0., hex(TRACK)));
            if t.fill > 0. {
                dial = dial.child(arc((cx, cy), r, th, std::f32::consts::PI, a, hex(t.color)));
            }
            let base = cy - r * 0.18;
            let unit = (t.size * 0.4).max(crate::model::panel::GAUGE_UNIT_MIN).round();
            dial = dial.child(
                div()
                    .absolute()
                    .left_0()
                    .top(u(base - t.size * 0.98))
                    .w(u(w))
                    .h(u(t.size * 1.25))
                    .flex()
                    .justify_center()
                    .items_baseline()
                    .font_weight(FontWeight::EXTRA_BOLD)
                    .child(div().text_size(u(t.size)).text_color(hex(t.ncolor.unwrap_or(ink.ink))).child(t.num.clone()))
                    .child(div().text_size(u(unit)).font_weight(FontWeight::BOLD).text_color(hex(ink.muted)).child(t.unit.clone())),
            );
            let rate = div()
                .flex()
                .flex_wrap()
                .justify_center()
                .items_baseline()
                .gap(u(10.))
                .child(div().text_size(u(13.)).font_weight(FontWeight::BOLD).text_color(rate_c).child(format!("{ok_mark}達成 {}", t.rate)))
                .child(small(format!("目標 {goal}")))
                .when(!k.meta.is_empty(), |d| d.child(small(k.meta.clone())));
            div().size_full().flex().flex_col().items_center().justify_center().child(dial).child(rate)
        }
        "row" => div().size_full().flex().items_center().gap(u(12.)).child(num(t.size)).child(track().flex_1().min_w(u(40.))).child(
            div()
                .flex()
                .flex_none()
                .items_baseline()
                .text_size(u(15.))
                .font_weight(FontWeight::EXTRA_BOLD)
                .text_color(rate_c)
                .child(format!("{ok_mark}{}", t.rate))
                .child(small(format!("／{goal}")).ml(u(2.)).font_weight(FontWeight::SEMIBOLD)),
        ),
        _ => {
            let meta = if k.meta.is_empty() { format!("目標 {goal}") } else { format!("目標 {goal}　{}", k.meta) };
            // 書式の配置（今の画面の [data-al] .dp-kbar: 横は数と達成率の行と添え書きを寄せ、棒は幅いっぱい。縦は上・下に寄せる）
            let row = div().flex().items_baseline().gap(u(12.)).child(num(t.size)).child(
                div().text_size(u(15.)).font_weight(FontWeight::EXTRA_BOLD).text_color(rate_c).child(format!("{ok_mark}{}", t.rate)),
            );
            let (row, foot) = match k.align.as_str() {
                "center" => (row.justify_center(), small(meta).text_center()),
                "right" => (row.justify_end(), small(meta).text_right()),
                _ => (row, small(meta)),
            };
            let b = div().size_full().flex().flex_col().gap(u(6.));
            let b = match k.valign.as_str() {
                "top" => b.justify_start(),
                "bottom" => b.justify_end(),
                _ => b.justify_center(),
            };
            b.child(row).child(track()).child(foot.overflow_hidden().text_ellipsis())
        }
    }
}

/// 横棒: 名前（右寄せ・入らなければ「…」）・棒・値の札。
fn bars(b: &Bars, l: &BarLayout, ink: Ink, style: &str, nums: &mut Nums) -> Div {
    let g = div().size_full().relative();
    if b.empty {
        return g.child(note("当たる行がありません（条件・期間を見直してください）", ink));
    }
    let mut g = crate::probe::Row::new(g);
    for (i, r) in b.rows.iter().enumerate() {
        let mid = l.pt + l.rh * (i as f32 + 0.5);
        g = g.child(text_at(r.name.clone(), l.pl - 8., mid + 4., 11., l.pl - 10., Align::End).text_color(hex(ink.axis)), None);
        let bw = l.iw * (r.v / b.max) as f32;
        let by = l.pt + l.rh * i as f32 + (l.rh - l.bh) / 2.;
        let (el, id) = nums.wrap(
            dr_rect(mark(l.pl, by, bw, l.bh, r.color, 1., style)),
            drill::key(None, &drill::strs(&r.key), &[], 0),
            r.title.clone(),
            String::new(),
        );
        g = g.child(el, Some(id));
        let lab = text_at(r.text.clone(), l.pl + bw + 6., by + l.bh - 2., 11., l.pr + 40., Align::Start);
        g = g.child(
            if b.strong { lab.font_weight(FontWeight::BOLD).text_color(hex(ink.value)) } else { lab.text_color(hex(ink.axis)) },
            None,
        );
    }
    g.done()
}

/// 押せる数のホバーの色（今の画面の #e0a030）。
const DR_HOVER: u32 = 0xe0a030;

/// グラフの押せる棒（指の形・ホバーで橙の縁 2px）。
fn dr_rect(d: Div) -> Div {
    d.cursor_pointer().hover(|s| s.border_2().border_color(hex(DR_HOVER)))
}

/// 時の縦棒: 縦の目盛りと補助線・棒（不透明度 .82）・底の線・横の札・値の札。
fn trend(t: &Trend, w: f32, h: f32, ink: Ink, style: &str, nums: &mut Nums) -> Div {
    let g = div().size_full().relative();
    if t.empty {
        return g.child(note("描く行がありません。", ink));
    }
    let mut g = crate::probe::Row::new(g);
    let l = t.layout;
    let n = t.days.len();
    let base = l.pt + l.ih;
    for (f, label) in &t.ticks {
        let y = l.pt + l.ih * (1. - f);
        g = g.child(rect(l.pl, y, w - 56. - l.pl, 1., alpha(dc::GRID_LINE, ink.rule)), None);
        g = g.child(text_at(label.clone(), l.pl - 6., y + 4., 11., l.pl - 8., Align::End).text_color(hex(ink.axis)), None);
    }
    let slot = l.iw / n.max(1) as f32;
    let every = t.days.iter().skip(1).position(|d| !d.tick.is_empty()).map(|i| i + 1).unwrap_or(n.max(1));
    let mut labels = Vec::new();
    for (i, d) in t.days.iter().enumerate() {
        let x = l.x(i, n);
        if d.v != 0. {
            let y = l.pt + l.ih * (1. - (d.v / t.max) as f32);
            let bar = dr_rect(mark(x - l.bw / 2., y, l.bw, base - y, t.color, 0.82, style));
            let (el, id) = nums.wrap(bar, drill::key(None, &[Value::String(d.key.clone())], &[], 0), d.title.clone(), String::new());
            g = g.child(el, Some(id));
            if !d.label.is_empty() {
                // 値の札は棒を全部描いた後に重ねる（後の棒に隠れない。今の画面の SVG も札を後に描く）。
                // 今の画面の .pv-vl は白い縁（stroke 4px）で、隣の棒に掛かっても字が読める。GPUI の字には縁が無いので、字の幅の白い板を敷く
                let lw = d.label.chars().count() as f32 * 6.4 + 4.;
                labels.push(
                    text_at(d.label.clone(), x, y - 5., 11., lw, Align::Middle)
                        .font_weight(FontWeight::BOLD)
                        .text_color(hex(ink.value))
                        .bg(alpha(ink.surface, 0.9))
                        .rounded(u(3.)),
                );
            }
        }
        if !d.tick.is_empty() {
            g = g.child(
                text_at(d.tick.clone(), x, h - l.pb + 16., 11., (slot * every as f32 - 4.).max(8.), Align::Middle)
                    .text_color(hex(ink.axis)),
                None,
            );
        }
    }
    g = g.child(rect(l.pl, base, w - l.pr - l.pl, 1., alpha(dc::BASE_LINE, ink.rule)), None);
    for lab in labels {
        g = g.child(lab, None);
    }
    g.done()
}

/// 白い縁の代わりの板（今の画面の SVG の字は白い縁〈stroke 4px〉で、線・円に掛かっても読める。GPUI の字には縁が無いので、字の幅の白い板を敷く）。
fn plate(d: Div, ink: Ink) -> Div {
    d.bg(alpha(ink.surface, 0.9)).rounded(u(3.))
}

/// 横の破線（基準線: 6 引いて 3 空ける。太さ 1.6）。
fn dashed(x0: f32, x1: f32, y: f32, color: gpui::Hsla) -> Vec<Div> {
    let mut out = Vec::new();
    let mut x = x0;
    while x < x1 {
        out.push(rect(x, y - 0.8, 6f32.min(x1 - x), 1.6, color));
        x += 9.;
    }
    out
}

/// バブル: 補助線と目盛り（縦・横）・基準線・円（不透明度 .45 の地と縁）・名前・軸の名前・凡例の段。
/// 縦軸の名前は、今の画面の左の回した字（rotate -90）の所へ、1 字ずつ積む縦書きで置く（GPUI の字は回せない。GPUI_PLAN の「GPUI に同じ物が無い所」）。
fn bubble(b: &Bubble, window: &Window, ink: Ink) -> Div {
    // 凡例の段（高さ 20。書式の凡例が「下」でなければ図の上: 今の画面の .dp-legend）
    let legend = (!b.legend.is_empty())
        .then(|| div().flex_none().h(u(20.)).flex().items_center().text_size(u(12.)).text_color(hex(ink.meta)).child(b.legend.clone()));
    let chart = bubble_chart(b, window, ink);
    let mut col = div().size_full().flex().flex_col();
    match legend {
        Some(l) if b.legend_below => col = col.child(chart).child(l),
        Some(l) => col = col.child(l).child(chart),
        None => col = col.child(chart),
    }
    col
}

/// バブルの図（凡例の段を引いた高さ b.h の中に、目盛り・基準線・円・名前・軸の名前を置く）。
fn bubble_chart(b: &Bubble, window: &Window, ink: Ink) -> Div {
    let g = div().flex_none().w_full().h(u(b.h)).relative();
    if !b.empty.is_empty() {
        return g.child(note(&b.empty, ink));
    }
    let mut g = crate::probe::Row::new(g);
    let (x0, x1, top, bottom) = (b.pl, b.w - b.pr, b.pt, b.h - b.pb);
    for (y, t) in &b.yticks {
        if b.grid {
            g = g.child(rect(x0, *y, x1 - x0, 1., alpha(dc::GRID_LINE, ink.rule)), None);
        }
        g = g.child(text_at(t.clone(), x0 - 6., y + 4., 11., x0 - 8., Align::End).text_color(hex(ink.axis)), None);
    }
    let gap = if b.xticks.len() > 1 { (b.xticks[1].0 - b.xticks[0].0).abs() } else { x1 - x0 };
    for (x, t) in &b.xticks {
        if b.grid {
            g = g.child(rect(*x, top, 1., bottom - top, alpha(dc::GRID_LINE, ink.rule)), None);
        }
        g = g.child(text_at(t.clone(), *x, bottom + 16., 11., (gap - 2.).max(8.), Align::Middle).text_color(hex(ink.axis)), None);
    }
    for r in &b.refs {
        for seg in dashed(x0, x1, r.y, hex(r.color)) {
            g = g.child(seg, None);
        }
        let tw = text_w(window, &r.text, 11., false) + 4.;
        g = g.child(plate(text_at(r.text.clone(), x1 - 2., r.y - 4., 11., tw, Align::End).text_color(hex(r.color)), ink), None);
    }
    for d in &b.dots {
        let dot = div()
            .absolute()
            .left(u(d.x - d.r))
            .top(u(d.y - d.r))
            .size(u(d.r * 2.))
            .rounded_full()
            .bg(alpha(d.color, 0.45))
            .border_1()
            .border_color(hex(d.color));
        g = g.child(dot, None);
    }
    for n in &b.names {
        let w = crate::model::panel::js_len(&n.text) as f32 * 11. + 2.;
        g = g.child(
            plate(text_at(n.text.clone(), n.x, n.y, 11., w, Align::Start).font_weight(FontWeight::BOLD).text_color(hex(ink.value)), ink),
            None,
        );
    }
    let name = |t: &str, x: f32, base: f32, w: f32, al: Align| {
        text_at(t.to_string(), x, base, 12., w, al).font_weight(FontWeight::BOLD).text_color(hex(ink.axis_name))
    };
    g = g.child(name(&b.xname, x0 + (x1 - x0) / 2., b.h - 6., x1 - x0, Align::Middle), None);
    // 縦軸の名前: 今の画面と同じ左（x=14 を中心に回した所）へ、1 字ずつ積む縦書きで置く。縦に入らない低い図だけ、描く所の左上に横書き
    let lh = 13.;
    let n = crate::widgets::stack_chars(&b.yname).len() as f32;
    if n * lh <= bottom - top {
        let col = crate::widgets::stacked_text(&b.yname, 12., lh).font_weight(FontWeight::BOLD).text_color(hex(ink.axis_name));
        g = g.child(div().absolute().left(u(1.)).w(u(14.)).top(u(top + (bottom - top - n * lh) / 2.)).child(col), None);
    } else {
        g = g.child(
            plate(name(&b.yname, x0 + 4., top - 1., (text_w(window, &b.yname, 12., true) + 4.).min(x1 - x0 - 4.), Align::Start), ink),
            None,
        );
    }
    g.done()
}

/// 組んでいるパネルの「組んでいます」（.db-pbtn.is-on[data-db-editing]: 藍の地・白い字・押せない）。
fn composing(ink: Ink) -> gpui::Div {
    // 夜の枠は暗い地のボタン（.db-p.is-frame-night .db-pbtn）
    let (bg, line_c, fg) = if ink.night() { ink.btn } else { (pal::H_INPUT, pal::H_INPUT, pal::ON_FILL) };
    div()
        .flex()
        .flex_none()
        .items_center()
        .h(u(24.))
        .px(u(9.))
        .rounded(u(6.))
        .border_1()
        .border_color(hex(line_c))
        .bg(hex(bg))
        .text_size(u(12.))
        .font_weight(FontWeight::BOLD)
        .text_color(hex(fg))
        .whitespace_nowrap()
        .child("組んでいます")
}

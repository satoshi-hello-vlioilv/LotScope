//! パネル（枠と中身）。枠は dashboard.css の .db-p（白い面・角丸 10・枠 1・影・題の段・添え書き・下の知らせ）、中身は形ごと
//! （数字・横棒・時の縦棒・合わせた表）。置き場と値は見せる値（model::screen::Panel）で決まっていて、ここは描くだけ。

use super::table;
use crate::model::drill;
use crate::model::panel::{BarLayout, Bars, Facets, Kpi, Trend};
use crate::model::screen::{Body, Panel};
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
fn title(p: &Panel) -> Div {
    let text =
        || div().whitespace_nowrap().text_size(u(fs::MD)).line_height(u(19.6)).font_weight(FontWeight::BOLD).text_color(hex(pal::INK));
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
pub fn render(p: &Panel, radius: f32, window: &Window, mut hook: Hook) -> Div {
    let r = p.rect;
    // 題に「panel=<id>」の名前（押す操作の筋書きの right:panel=<id> は今の画面と同じく題を右クリックする。題の外は数の印のことがある）
    let mut head = crate::probe::Row::new(div().flex().flex_none().items_center().gap(u(8.)).min_h(u(26.)).h(u(26.)).overflow_hidden());
    if let Some(c) = p.dot {
        head = head.child(div().flex_none().size(u(9.)).rounded(u(999.)).bg(hex(c)), None);
    }
    head = head.child(title(p), Some(crate::probe::id("panel", Some(&p.id))));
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
            .text_color(hex(pal::H_META))
            .whitespace_nowrap();
        let label = label.to_string();
        if quiet {
            d.border_color(gpui::transparent_black()).hover(|s| s.border_color(hex(pal::LINE)).bg(hex(pal::SURFACE))).child(label)
        } else if on {
            // 効いている（.db-filt.is-on: 淡い藍の地・藍の枠と字）
            d.border_color(hex(pal::H_INPUT))
                .bg(hex(pal::INPUT_SOFT))
                .text_color(hex(pal::H_INPUT))
                .child(icon(Icon::Filter, 13., hex(pal::H_INPUT)))
                .child(label)
        } else {
            d.border_color(hex(pal::LINE))
                .bg(hex(pal::SURFACE))
                .opacity(0.75)
                .hover(|s| s.opacity(1.))
                .child(icon(Icon::Filter, 13., hex(pal::H_META)))
                .child(label)
        }
    };
    let fid = crate::probe::id("db-filter", Some(&p.id));
    let filt = hook(pbtn(&p.filt, false, !p.quick.is_empty()), Hit::Filter, &fid);
    head = head.child(filt, Some(fid)).child(pbtn("組む", true, false), None);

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
        .border_1()
        .border_color(hex(pal::LINE_SOFT))
        .shadow(shadow_sm())
        .overflow_hidden();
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
                .text_color(hex(pal::MUTED)),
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
    let body = div().relative().flex_1().min_h_0().overflow_hidden();
    let mut nums = Nums { panel: &p.id, hook: &mut hook };
    let body = match &p.body {
        Body::Wait => body.child(note("数えています…")),
        Body::Error(e) => body.child(note(&format!("読めませんでした: {e}")).text_color(hex(pal::DANGER))),
        Body::Later(v) => body.child(note(&format!("この形（{v}）は後の段で移します"))),
        Body::Kpi(k) => body.child(kpi(k, p.body_w, p.body_h, window, &mut nums)),
        Body::Facets(f) => body.child(facets(f, window, &mut nums)),
        Body::Bars(b, l) => body.child(bars(b, l, &mut nums)),
        Body::Trend(t) => body.child(trend(t, p.body_w, p.body_h, &mut nums)),
        Body::Board(b, f, ws) => body.child(table::render(b, f, ws, &mut nums)),
    };
    card = card.child(body);
    if !p.foot.is_empty() {
        card = card.child(line(p.foot.clone()).flex_none().text_size(u(fs::XS)).text_color(hex(pal::H_META)));
    }
    card
}

fn note(t: &str) -> Div {
    div().p(u(8.)).text_size(u(fs::SM)).text_color(hex(pal::MUTED)).child(t.to_string())
}

/// 設備ごとに並べる（.dp-facets: 格子・間 8。.dp-facet: 枠・角丸 8・淡い地・余白 2 6 4。題は色の印 9×9 と名前 12.5px 太字）。
fn facets(f: &Facets, window: &Window, nums: &mut Nums) -> Div {
    if f.items.is_empty() {
        return note("当たる設備がありません（設備・条件・期間を見直してください）");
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
            .text_color(hex(pal::INK))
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
                .child(div().flex_1().min_h_0().overflow_hidden().child(kpi(&x.kpi, fit_w, fit_h, window, nums))),
        );
    }
    g
}

/// 数字: 数（入るまで 1px ずつ縮める）・単位・添え書き（数の横に 2 行まで）。
fn kpi(k: &Kpi, w: f32, h: f32, window: &Window, nums: &mut Nums) -> Div {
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
                .font_weight(FontWeight::BOLD)
                .text_color(hex(if k.emph { dc::EMPH_NUM } else { pal::INK }))
                .child(k.text.clone()),
        )
        .when(!k.unit.is_empty(), |d| {
            d.child(
                div()
                    .ml(u(unit_size(z) * 0.18))
                    .text_size(u(unit_size(z)))
                    .font_weight(FontWeight::BOLD)
                    .text_color(hex(pal::MUTED))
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
    let meta =
        div().flex_1().min_w_0().text_size(u(12.)).line_height(u(16.2)).text_color(hex(pal::MUTED)).line_clamp(2).child(k.meta.clone());
    let box_ = div().size_full().flex();
    if k.row {
        box_.flex_row().items_center().gap(u(14.)).child(num).when(!k.meta.is_empty(), |d| d.child(meta))
    } else {
        box_.flex_col().justify_center().child(num).when(!k.meta.is_empty(), |d| d.child(meta))
    }
}

/// 横棒: 名前（右寄せ・入らなければ「…」）・棒・値の札。
fn bars(b: &Bars, l: &BarLayout, nums: &mut Nums) -> Div {
    let g = div().size_full().relative();
    if b.empty {
        return g.child(note("当たる行がありません（条件・期間を見直してください）"));
    }
    let mut g = crate::probe::Row::new(g);
    for (i, r) in b.rows.iter().enumerate() {
        let mid = l.pt + l.rh * (i as f32 + 0.5);
        g = g.child(text_at(r.name.clone(), l.pl - 8., mid + 4., 11., l.pl - 10., Align::End).text_color(hex(dc::AXIS)), None);
        let bw = l.iw * (r.v / b.max) as f32;
        let by = l.pt + l.rh * i as f32 + (l.rh - l.bh) / 2.;
        let (el, id) = nums.wrap(
            dr_rect(rect(l.pl, by, bw, l.bh, hex(r.color))),
            drill::key(None, &drill::strs(&r.key), &[], 0),
            r.title.clone(),
            String::new(),
        );
        g = g.child(el, Some(id));
        let lab = text_at(r.text.clone(), l.pl + bw + 6., by + l.bh - 2., 11., l.pr + 40., Align::Start);
        g = g.child(
            if b.strong { lab.font_weight(FontWeight::BOLD).text_color(hex(dc::VALUE_INK)) } else { lab.text_color(hex(dc::AXIS)) },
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
fn trend(t: &Trend, w: f32, h: f32, nums: &mut Nums) -> Div {
    let g = div().size_full().relative();
    if t.empty {
        return g.child(note("描く行がありません。"));
    }
    let mut g = crate::probe::Row::new(g);
    let l = t.layout;
    let n = t.days.len();
    let base = l.pt + l.ih;
    for (f, label) in &t.ticks {
        let y = l.pt + l.ih * (1. - f);
        g = g.child(rect(l.pl, y, w - 56. - l.pl, 1., hex(dc::GRID_LINE)), None);
        g = g.child(text_at(label.clone(), l.pl - 6., y + 4., 11., l.pl - 8., Align::End).text_color(hex(dc::AXIS)), None);
    }
    let slot = l.iw / n.max(1) as f32;
    let every = t.days.iter().skip(1).position(|d| !d.tick.is_empty()).map(|i| i + 1).unwrap_or(n.max(1));
    for (i, d) in t.days.iter().enumerate() {
        let x = l.x(i, n);
        if d.v != 0. {
            let y = l.pt + l.ih * (1. - (d.v / t.max) as f32);
            let bar = dr_rect(rect(x - l.bw / 2., y, l.bw, base - y, alpha(t.color, 0.82)));
            let (el, id) = nums.wrap(bar, drill::key(None, &[Value::String(d.key.clone())], &[], 0), d.title.clone(), String::new());
            g = g.child(el, Some(id));
            if !d.label.is_empty() {
                let lw = d.label.chars().count() as f32 * 6.4 + 4.;
                g = g.child(
                    text_at(d.label.clone(), x, y - 5., 11., lw + 8., Align::Middle)
                        .font_weight(FontWeight::BOLD)
                        .text_color(hex(dc::VALUE_INK)),
                    None,
                );
            }
        }
        if !d.tick.is_empty() {
            g = g.child(
                text_at(d.tick.clone(), x, h - l.pb + 16., 11., (slot * every as f32 - 4.).max(8.), Align::Middle)
                    .text_color(hex(dc::AXIS)),
                None,
            );
        }
    }
    g.child(rect(l.pl, base, w - l.pr - l.pl, 1., hex(dc::BASE_LINE)), None).done()
}

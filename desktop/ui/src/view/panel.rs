//! パネル（枠と中身）。枠は dashboard.css の .db-p（白い面・角丸 10・枠 1・影・題の段・添え書き・下の知らせ）、中身は形ごと
//! （数字・横棒・時の縦棒・合わせた表）。置き場と値は見せる値（model::screen::Panel）で決まっていて、ここは描くだけ。

use super::look::{arc, mark, polygon, polyline, Ink};
use super::table;
use crate::model::bubble::Bubble;
use crate::model::drill;
use crate::model::edit::Tools;
use crate::model::facet::{self, Facets};
use crate::model::kpilay as kl;
use crate::model::panel::{js_len, BarLayout, Bars, Kpi, RefLine, Target};
use crate::model::screen::{Body, EditVm, Panel};
use crate::model::tip;
use crate::model::trend::{self, DotForm, Key, Leg, LegMark, Shape, Trend, LEGEND_H};
use crate::theme::{dash as dc, fs, pal, u, zoom};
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
    /// 稼働のガントの横の範囲の札（ow-seth=24 など）
    Win(String),
    /// ABC 分析の設備の札（空は全設備）・設備の選ぶ欄を開く／閉じる・開いた並び（外を押すと閉じる）
    Eq(String),
    EqOpen,
    EqList,
    /// ロットの流れの、レーンを広げる・まとめる・前から描く
    Lot(crate::model::lotflow::Act),
    /// 下の段から開く面の口
    LotFace(crate::model::lotflow::face::Which),
    /// ロットを選ぶ・外す・工程表の下へ送る・図の全体（押した所で選ぶ・触れると説明）・探す欄（幅・当たらなかったか）
    Pick(crate::model::lotflow::pick::Press),
    StepsEnd,
    LotArea(super::dash::Area),
    LotFind(f32, bool),
    /// 図の全体（指を置くと、下の物の説明を出す）
    Tips(std::rc::Rc<Vec<crate::model::tip::Zone>>),
    /// パネルのスライサーの値の札（None は「× 選びを外す」）・見出しの「積み上げ｜合計」（true は合計）
    Spv(Option<String>),
    Flat(bool),
    /// 数（明細を開く印）
    Dr(Dr),
    /// 見出しの道具（段 G2c）: 組む（見ているときは編集に入る）・複製・消す（もう一度押すと消える）・狭いパネルの ⋯
    Edit,
    Dup,
    Del,
    More,
}

impl Hit {
    /// 絵だけの操作の説明（指を置くと出る。今の画面の title）。字のある札には要らない
    pub fn hint(&self, editing: bool) -> Option<&'static str> {
        Some(match self {
            Hit::Filter => "このパネルだけを、設備・期間・値で絞ります（この PC の見え方）",
            Hit::Edit if editing => "このパネルを組む（Enter）",
            Hit::Edit => "このパネルを組み直す（編集に入ります）",
            Hit::Dup => "同じパネルを空いた所に足す",
            Hit::Del => "このパネルを消す（Delete。もう一度押すと消えます）",
            Hit::More => "このパネルの操作（組む・複製・消す）",
            _ => return None,
        })
    }
}

/// 合計で見ている間の知らせの地と字（.db-flatnote）
const FLAT_NOTE: (u32, u32) = (0xe8eef6, 0x1d4e89);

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

/// 設備ごとに並べた図の中の数は、印にその設備の名（f）を足す。
fn in_facet(key: String, facet: Option<&str>) -> String {
    match facet {
        Some(f) => format!("{},\"f\":{}}}", key.trim_end_matches('}'), Value::String(f.to_string())),
        None => key,
    }
}

/// 図の中の、四角でない押せる物（ドーナツの輪など）の数の印。name … 図の箱の名（tips=パネル か tips=パネル|設備）。
pub(super) fn zone_dr(name: &str, z: &crate::model::tip::Zone) -> Option<Dr> {
    let k = z.key.as_ref()?;
    let key = drill::key(None, &drill::strs(&k.r), &drill::strs(&k.c), k.m);
    Some(Dr { key: in_facet(key, name.split_once('|').map(|x| x.1)), text: z.text.clone(), row: String::new() })
}

/// 数の印の押せる物の名前（dr=<パネル>|<印>）。
pub fn dr_id(panel: &str, key: &str) -> String {
    format!("dr={panel}|{key}")
}

/// 押せる数（指の形・ホバーの橙。今の画面の [data-dr]:hover）を、押す口に通す。
pub struct Nums<'a, 'b> {
    pub panel: &'a str,
    /// 設備ごとに並べた図の中なら、その設備の名前（印の f。どの設備の数か）
    pub facet: Option<&'a str>,
    pub hook: &'a mut Hook<'b>,
}

impl Nums<'_, '_> {
    /// 図の箱に、指を置いたときの説明を付ける（箱の左上が zones の座標の元）。
    pub fn tips(&mut self, chart: Div, zones: Vec<crate::model::tip::Zone>) -> Div {
        if zones.is_empty() {
            return chart;
        }
        let id = format!("tips={}{}", self.panel, self.facet.map(|f| format!("|{f}")).unwrap_or_default());
        let el = (self.hook)(chart, Hit::Tips(std::rc::Rc::new(zones)), &id);
        crate::probe::Row::new(div().flex_none().w_full()).child(el, Some(id.into())).done()
    }

    /// 押せる数を作る（名前と、描く物）。
    pub fn wrap(&mut self, d: Div, key: String, text: String, row: String) -> (AnyElement, gpui::SharedString) {
        let key = in_facet(key, self.facet);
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
    // 字の箱の中で字は 1.5px ほど下に寄る（左の点・右の札と高さをそろえる）
    let row = div().relative().top(u(-1.5)).flex().items_center().flex_shrink(1.).min_w(u(fs::MD * 3.)).overflow_hidden();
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
/// scroll … ロットの流れの、図と工程表の送った所
pub fn render(
    p: &Panel,
    radius: f32,
    window: &Window,
    ed: Option<&EditVm>,
    scroll: Option<&(gpui::ScrollHandle, gpui::ScrollHandle)>,
    mut hook: Hook,
) -> Div {
    let r = p.rect;
    let (sel, dragged) = ed.map(|e| (e.sel == p.id, e.drag == p.id)).unwrap_or((false, false));
    // 字と線の色（夜の枠は暗い地に明るい字）
    let ink = Ink::of(&p.look.frame);
    // 題に「panel=<id>」の名前（押す操作の筋書きの right:panel=<id> は今の画面と同じく題を右クリックする。題の外は数の印のことがある）
    // 組んでいて絞るまで外した狭い見出しは、間も詰める（字は縮めずに枠だけ縮めるので、右の「組んでいます」が端で切れた）
    let gap = if matches!(p.tools, crate::model::edit::Tools::Composing { filt: false }) { 5. } else { 8. };
    let mut head = crate::probe::Row::new(div().flex().flex_none().items_center().gap(u(gap)).min_h(u(26.)).h(u(26.)).overflow_hidden());
    if let Some(c) = p.dot {
        // 点と題の間は詰めない（2 段目の字の始まりと題をそろえる）
        head = head.child(div().flex_none().mr(u(8. - gap)).size(u(9.)).rounded(u(999.)).bg(hex(c)), None);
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
                // 和字の下の端は数字より下に出るので、数の下の端にそろえて 1.5 上げる
                let w = div().relative().top(u(-1.5)).text_size(u(12.)).font_weight(FontWeight::BOLD).text_color(hex(ink.muted));
                d.child(w.child(unit.clone()))
            });
        head = head.child(num, None);
    }
    if !p.badge.is_empty() {
        head = head.child(slice_badge(p), None);
    }
    for b in p.own.iter().flat_map(super::win::badges) {
        head = head.child(b, None);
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
    if let Some((on, words)) = p.flat {
        // 「積み上げ｜合計」（.db-flat: いまの見せ方が濃い）
        let mut b = crate::probe::Row::new(
            div().flex().flex_none().rounded(u(6.)).border_1().border_color(hex(ink.btn.1)).bg(hex(ink.btn.0)).overflow_hidden(),
        );
        for (i, w) in words.into_iter().enumerate() {
            let (this, name) = (i == 1, crate::probe::id("db-flat", Some(&format!("{}:{i}", p.id))));
            let d = div()
                .flex()
                .items_center()
                .h(u(22.))
                .px(u(9.))
                .text_size(u(12.))
                .font_weight(FontWeight::BOLD)
                .text_color(hex(ink.btn.2))
                .when(this, |d| d.border_l_1().border_color(hex(ink.btn.1)))
                .when(this == on, |d| d.bg(hex(pal::H_INPUT)).text_color(hex(pal::ON_FILL)))
                // 丸い枠は中の地を切らないので、端の角を合わせる
                .map(|d| if this { d.rounded_r(u(5.)) } else { d.rounded_l(u(5.)) })
                .child(w);
            b = b.child(hook(d, Hit::Flat(this), &name), Some(name));
        }
        head = head.child(b.done(), None);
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
            d.border_color(gpui::transparent_black())
                .bg(hex(ink.surface))
                .hover(|s| s.border_color(hex(ink.btn.1)).bg(hex(ink.btn.0)))
                .child(label)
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
        card = card.shadow(vec![crate::widgets::drop_shadow(0., 12., 36., alpha(0x0c2230, 0.22))]);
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
                .overflow_hidden()
                // 角の丸みは高さの半分までに詰められるので、丸みの入る高さの帯を上の 4px だけ見せる
                .child(div().h(u(2. * radius)).rounded(u(radius - 1.)).bg(hex(dc::EMPH_BAR))),
        );
    }
    card = card.child(head.done());
    if let Some(bar) = &p.win {
        card = card.child(super::win::row(&p.sub, bar, ink.muted, |d, key| {
            let id = crate::probe::id("ow-bar", Some(&format!("{}:{key}", p.id)));
            (hook(d, Hit::Win(key.to_string()), &id), id)
        }));
    } else if !p.sub.is_empty() || !p.flat_note.is_empty() {
        let mut row = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(u(8.))
            .mt(u(-2.))
            .mb(u(2.))
            .ml(u(17.))
            .h(u(16.8))
            .text_size(u(12.))
            .line_height(u(16.8))
            .text_color(hex(ink.muted))
            .child(line(p.sub.clone()));
        if !p.flat_note.is_empty() {
            // 合計で見ている間の知らせ（.db-flatnote）
            row = row.child(
                div()
                    .flex_none()
                    .px(u(8.))
                    .relative()
                    .top(u(1.5))
                    .line_height(u(15.))
                    .rounded(u(9.))
                    .bg(hex(FLAT_NOTE.0))
                    .text_size(u(11.5))
                    .font_weight(FontWeight::BOLD)
                    .text_color(hex(FLAT_NOTE.1))
                    .child(p.flat_note.clone()),
            );
        }
        card = card.child(row);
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
    // 数字のパネルの中身は、中身の枠で切らない（数の行の高さは今の画面と同じ 1em で、カンマの尾は行の下へ出る。切ると 1280 で「1,200」が「1.200」に見えた。
    // gpui の overflow_x_hidden は縦も要素の枠で切るので使えない〈Style::overflow_mask〉）。代わりに、下へ KPI_TAIL だけ広げた枠で切る（版 3.178.0。
    // 一番小さい 12px でも入らない置き方〈1280 の低いパネルで上下に 2 つ〉は、今の画面と同じく枠の外を描かない。切らないと上の見出しに重なった）
    let body = div().relative().flex_1().min_h_0();
    let body = if matches!(p.body, Body::Kpi(_)) { body } else { body.overflow_hidden() };
    let mut nums = Nums { panel: &p.id, facet: None, hook: &mut hook };
    let body =
        match &p.body {
            Body::Wait => body.child(note("数えています…", ink)),
            Body::Error(e) => body.child(note(&format!("読めませんでした: {e}"), ink).text_color(hex(pal::DANGER))),
            Body::Later(v) => body.child(note(&format!("この形（{v}）は後の段で移します"), ink)),
            Body::Kpi(_) if p.head_num.is_some() => body,
            Body::Kpi(k) => {
                body.child(div().absolute().top_0().left_0().right_0().bottom(u(-KPI_TAIL)).overflow_hidden().child(
                    div().absolute().top_0().left_0().right_0().bottom(u(KPI_TAIL)).child(kpi(k, p.body_w, p.body_h, ink, &mut nums)),
                ))
            }
            Body::Facets(f) => body.child(facets(f, window, ink, &p.look.style, &mut nums)),
            Body::Bars(..) | Body::Trend(_) | Body::Long(_) | Body::Bubble(_) | Body::Plot(_) => {
                body.child(chart(&p.body, p.body_w, window, ink, &p.look.style, &mut nums))
            }
            Body::Slicer(t) => body.child(super::spanel::render(t, ink, &mut nums)),
            Body::Gantt(t) => body.child(super::gantt::gantt(t, p.body_w, ink, &mut nums)),
            Body::Lots(t) => body.child(super::lotflow::flow(t, p.body_w, ink, scroll, &mut nums)),
            Body::Steps(t) => body.child(super::lotsteps::sheet(t, p.body_w, p.body_h, scroll.map(|s| &s.1), ink, &mut nums)),
            Body::Abc(t) => body.child(super::abc::abc(t, p.body_w, p.body_h, ink, &mut nums)),
            Body::Table(t) => body.child(super::ptable::render(t, ink, &mut nums)),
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

pub(super) fn note(t: &str, ink: Ink) -> Div {
    div().py(u(6.)).text_size(u(fs::SM)).text_color(hex(ink.muted)).child(t.to_string())
}

/// グラフ 1 つ（幅 w。パネルの中身でも、設備ごとに並べた小さな図でも同じ）。
pub(super) fn chart(b: &Body, w: f32, window: &Window, ink: Ink, style: &str, nums: &mut Nums) -> Div {
    match b {
        Body::Bars(b, l) => bars(b, l, w, window, ink, style, nums),
        Body::Trend(t) => trend(t, w, window, ink, style, nums),
        Body::Long(t) => super::long::long(t, w, window, ink, style, nums),
        Body::Bubble(b) => bubble(b, window, ink, nums),
        Body::Plot(t) => super::plot::plot(t, w, window, ink, style, nums),
        _ => div(),
    }
}

/// 設備ごとに並べる（.dp-facets: 格子・間 8。.dp-facet: 枠・角丸 8・淡い地・余白 2 6 4。題は色の印 9×9 と名前 12.5px 太字）。
fn facets(f: &Facets, window: &Window, ink: Ink, style: &str, nums: &mut Nums) -> Div {
    if f.items.is_empty() {
        return note("当たる設備がありません（設備・条件・期間を見直してください）", ink);
    }
    // 画素へ切り下げて 1 画素引く（並べる所の始まりが画素の途中だと、幅だけ切り下げても端の枠の線が欄の外へ出て切れた）
    let sf = window.scale_factor() * zoom();
    let snap = |v: f32, px: f32| ((v * sf).floor() - px) / sf;
    let mut cells = f.items.iter().enumerate().map(|(i, x)| {
        // 切り下げは行の右端の 1 つだけ（全部を切り下げると、列の数だけ積もってパネルの右が空いた）。前の枠の端数の分も 1 画素よけて引く
        let cw = if (i + 1) % f.cols == 0 { snap(f.cw, 2.) } else { f.cw };
        let mut nums = Nums { panel: nums.panel, facet: Some(&x.name), hook: &mut *nums.hook };
        let body = match &x.body {
            Body::Kpi(k) => kpi(k, f.cw - facet::PAD_W + 8., f.ch - facet::PAD_H, ink, &mut nums),
            Body::Table(t) => div().child(super::ptable::render(t, ink, &mut nums)),
            b => chart(b, f.cw - facet::PAD_W, window, ink, style, &mut nums),
        };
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
        div()
            .flex_none()
            .flex()
            .flex_col()
            .w(u(cw))
            .h(u(snap(f.ch, 1.)))
            .px(u(6.))
            .pt(u(2.))
            .pb(u(4.))
            .rounded(u(8.))
            .border_1()
            .border_color(hex(pal::LINE_SOFT))
            .bg(hex(pal::SURFACE_1))
            .overflow_hidden()
            .child(head)
            .child(div().flex_1().min_h_0().overflow_hidden().child(body))
    });
    let mut g = div().flex().flex_col().gap(u(8.)).size_full();
    for _ in 0..f.items.len().div_ceil(f.cols) {
        g = g.child(div().flex().flex_none().gap(u(8.)).children(cells.by_ref().take(f.cols)));
    }
    g
}

/// 数字: 数・単位・添え書き（下・上・横 1 列）・添えの値、または 2 つ以上を同じ大きさで並べた数。
/// 大きさ（数の字・添え書きの字・添え書きを出すか）は `model::kpilay::fit` が決めた物（描く側は測らない）。
fn kpi(k: &Kpi, w: f32, h: f32, ink: Ink, nums: &mut Nums) -> Div {
    if let Some(t) = &k.target {
        return kpi_target(k, t, w, h, ink);
    }
    let f = &k.fit;
    let num_c = |c: Option<u32>| hex(c.unwrap_or(if k.emph { dc::EMPH_NUM } else { ink.ink }));
    let lh = if k.row { 1. } else { kl::NUM_LH };
    // 数と単位（.dp-num と small）。押すと明細（今の画面の DR(i)）
    let mut num_el = |text: &str, unit: &str, color: Option<u32>, dr: bool, i: usize| -> AnyElement {
        let uz = kl::unit_z(f.z);
        let d = div()
            .flex()
            .flex_none()
            .items_baseline()
            .child(
                div()
                    .relative()
                    .top(u(-f.z * NUM_RISE))
                    .text_size(u(f.z))
                    .line_height(u(f.z * lh))
                    .font_weight(if k.bold { FontWeight::BOLD } else { FontWeight::NORMAL })
                    .text_color(num_c(color))
                    .child(text.to_string()),
            )
            .when(!unit.is_empty(), |d| {
                d.child(
                    div()
                        .relative()
                        .top(u(-f.z * UNIT_RISE))
                        .ml(u(uz * 0.18))
                        .text_size(u(uz))
                        .font_weight(FontWeight::BOLD)
                        .text_color(hex(ink.muted))
                        .child(unit.to_string()),
                )
            });
        let i = k.at.get(i).copied().unwrap_or(i);
        if !dr {
            return d.into_any_element();
        }
        let d = d.cursor_pointer().hover(|s| s.underline().text_decoration_2().text_decoration_color(hex(DR_HOVER)));
        let (el, id) = nums.wrap(d, drill::key(None, &[], &[], i), format!("{text}{unit}"), String::new());
        crate::probe::Row::new(div().flex_none()).child(el, Some(id)).done().into_any_element()
    };
    // 添え書き（.dp-kmeta: 縦は 1 行で切る・横 1 列は 2 行まで）。入らなければ出さない（中身は出さない）
    let meta = (!k.meta.is_empty() && !f.meta_hid).then(|| {
        let m = div().min_w_0().text_size(u(f.meta_z)).line_height(u(f.meta_z * kl::META_LH)).text_color(hex(ink.muted));
        if k.row {
            m.line_clamp(2).child(k.meta.clone())
        } else {
            m.flex_none().child(line(k.meta.clone()))
        }
    });
    let main: AnyElement = match &k.pair {
        Some(p) => kpi_pair(p, f, ink, &mut num_el).into_any_element(),
        None => {
            let n = num_el(&k.text, &k.unit, k.color, k.dr, 0);
            if k.subs.is_empty() {
                n
            } else {
                // 添えの値（.dp-ksub: 12.5px・名前は淡い字・数は太字。間 4 14）
                let mut subs = div().flex().flex_wrap().gap_x(u(14.)).gap_y(u(4.)).text_size(u(kl::SUB_Z)).line_height(u(kl::SUB_H));
                subs = match k.align.as_str() {
                    "center" => subs.justify_center(),
                    "right" => subs.justify_end(),
                    _ => subs,
                };
                for s in &k.subs {
                    subs = subs.child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap(u(6.))
                            .child(div().text_color(hex(ink.muted)).child(s.name.clone()))
                            .child(div().font_weight(FontWeight::BOLD).text_color(num_c(s.color)).child(s.text.clone())),
                    );
                }
                div().flex().flex_col().gap(u(kl::GAP)).child(n).child(subs).into_any_element()
            }
        }
    };
    let box_ = div().size_full().flex();
    // 書式の配置（今の画面の [data-al]・[data-va]）: 縦に並べる形は横を items・縦を justify で、横 1 列は横を justify・縦を items で
    if k.row {
        let meta = meta.map(|m| if k.align.is_empty() || k.align == "left" { m.flex_1() } else { m.flex_initial() });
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
        b.child(main).when_some(meta, |d, m| d.child(m))
    } else {
        let b = box_.flex_col().gap(u(if k.pair.is_some() { kl::PAIR_GAP } else { kl::GAP }));
        let (b, meta) = match k.align.as_str() {
            "center" => (b.items_center(), meta.map(|m| m.text_center())),
            "right" => (b.items_end(), meta.map(|m| m.text_right())),
            _ => (b, meta),
        };
        let b = match k.valign.as_str() {
            "top" => b.justify_start(),
            "bottom" => b.justify_end(),
            _ => b.justify_center(),
        };
        // 期間を上（kmeta top）は添え書きを数の前に
        match (k.top, meta) {
            (true, Some(m)) => b.child(m).child(main),
            (false, Some(m)) => b.child(main).child(m),
            (_, None) => b.child(main),
        }
    }
}

/// 数字のパネルの中身を切る枠を、中身の枠より下へ広げる大きさ（カンマ・字の尾の分）。
const KPI_TAIL: f32 = 8.;

/// 大きな数の字を描く位置だけを上へ寄せる割り（数の字の大きさに掛ける。置き場の計算は変えない）。gpui の字の基線は、
/// 同じ行の高さでも今の画面（Chromium）より下に来る（1728 で測った: 数の字 61px で 6.4px・87px で 7.2px 下。版 3.178.0）。
/// 寄せないと、添えの値があるときにカンマの尾が添えの値の字に重なる。単位の字（小さい字）は下へのずれが半分なので半分寄せる。
const NUM_RISE: f32 = 0.08;
const UNIT_RISE: f32 = 0.04;

/// 数と単位の字を 1 つ描く（字・単位・色・明細を開けるか・値の番号）。
type NumEl<'a> = dyn FnMut(&str, &str, Option<u32>, bool, usize) -> AnyElement + 'a;

/// 2 つ以上の値を並べる（.dp-kpair）: side … 左右に同じ幅で並べ、2 つ目からは左に仕切りの線（余白 0 18・最初は左 0）。名前は数の上。
/// stack … 名前と数の 2 列の表（名前の後 12・行の間 2）で、数の右端をそろえる。
fn kpi_pair(p: &kl::KPair, f: &kl::Fit, ink: Ink, num_el: &mut NumEl) -> Div {
    let name = |t: &str| div().text_size(u(kl::NAME_Z)).line_height(u(kl::NAME_H)).text_color(hex(ink.muted)).child(line(t.to_string()));
    if f.inline {
        // 2 行では入らない低いパネル: 名前と数を 1 行に（名前の基線を数の基線にそろえる。下の上下に並べる形と同じ測り）
        let name_pb = (f.z * 0.145 - 3.5).max(0.);
        let mut g = div().flex().flex_none().items_end();
        for (i, x) in p.items.iter().enumerate() {
            g = g.child(
                div()
                    .flex()
                    .flex_none()
                    .items_end()
                    .gap(u(kl::INLINE_GAP))
                    .pl(u(if i == 0 { 0. } else { kl::SIDE_PAD }))
                    .pr(u(kl::SIDE_PAD))
                    .when(i > 0, |d| d.border_l_1().border_color(hex(pal::LINE)))
                    .child(div().flex_none().pb(u(name_pb)).child(name(&x.name)))
                    .child(num_el(&x.text, &x.unit, x.color, x.dr, i)),
            );
        }
        return g;
    }
    if p.side {
        // 横 1 列は欄を中身の幅に（f.cell）、ほかは面の幅を同じ割りで分ける
        let mut g = div().flex().min_w_0();
        g = if f.cell > 0. { g.flex_none() } else { g.w_full() };
        for (i, x) in p.items.iter().enumerate() {
            let cell = div().flex().flex_col().min_w_0();
            let cell = if f.cell > 0. { cell.flex_none().w(u(f.cell)) } else { cell.flex_1() };
            let cell = cell
                .overflow_hidden()
                .pl(u(if i == 0 { 0. } else { kl::SIDE_PAD }))
                .pr(u(kl::SIDE_PAD))
                .when(i > 0, |d| d.border_l_1().border_color(hex(pal::LINE)))
                .child(name(&x.name))
                .child(num_el(&x.text, &x.unit, x.color, x.dr, i));
            g = g.child(cell);
        }
        return g;
    }
    // 上下に並べる: 行ごとに名前と数を 1 つの行（高さは数の行）に置き、名前の基線を数の基線にそろえる（今の画面の grid の align-items: baseline。
    // gpui は基線で並べないので、行の下から測る: 数の基線は行の下から 0.145em〈行の高さ 1.05em の中の字の下の空き〉・名前の基線は名前の行の下から 3.5px）
    let row_h = f.z * kl::NUM_LH;
    let name_pb = (f.z * 0.145 - 3.5).max(0.);
    let mut rows = div().flex().flex_col().flex_none().w(u(f.name_w + kl::STACK_COL + f.num_w)).gap(u(kl::STACK_ROW));
    for (i, x) in p.items.iter().enumerate() {
        let n = num_el(&x.text, &x.unit, x.color, x.dr, i);
        rows = rows.child(
            div()
                .flex()
                .items_end()
                .h(u(row_h))
                .child(div().flex_none().w(u(f.name_w)).pb(u(name_pb)).child(name(&x.name)))
                .child(div().flex().flex_1().justify_end().items_end().ml(u(kl::STACK_COL)).child(n)),
        );
    }
    rows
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

/// 横棒: 名前（右寄せ・入らなければ「…」）・棒・値の札（棒の中に入れば中へ）・基準線（縦の破線と、上の名前）。
fn bars(b: &Bars, l: &BarLayout, w: f32, window: &Window, ink: Ink, style: &str, nums: &mut Nums) -> Div {
    if b.empty {
        return div().size_full().relative().child(note("当たる行がありません（条件・期間を見直してください）", ink));
    }
    let chart = bars_chart(b, l, window.scale_factor() * zoom(), ink, style, nums);
    let chart = nums.tips(chart, tip::bars(b, l));
    with_legend(chart, &b.legend, b.legend_below, "", w, window, ink)
}

fn bars_chart(b: &Bars, l: &BarLayout, scale: f32, ink: Ink, style: &str, nums: &mut Nums) -> Div {
    let bottom = l.pt + l.rh * b.rows.len() as f32;
    let mut g = crate::probe::Row::new(div().flex_none().w_full().h(u(bottom + 4.)).relative());
    for (i, r) in b.rows.iter().enumerate() {
        let mid = l.pt + l.rh * (i as f32 + 0.5);
        g = g.child(text_at(r.name.clone(), l.pl - 8., mid + 4., b.fs, l.pl - 10., Align::End).text_color(hex(ink.axis)), None);
        for c in &r.cells {
            // 隣り合う棒の間が 0 と 1px でそろわないので、画素にそろえる
            let (x, y, bw, bh) = super::look::snap(c.rect, scale);
            let (el, id) = nums.wrap(
                dr_rect(mark(x, y, bw, bh, c.color, 1., style)),
                drill::key(None, &drill::strs(&r.key), &drill::strs(&c.c), b.m),
                c.title.clone(),
                String::new(),
            );
            g = g.child(el, Some(id));
            // 数値ラベルが棒の中なら白い字（.pv-in）、入らなければ棒の右（置き場は model の place_bars）
            g = match c.at {
                Some((x, y, true)) => g.child(in_label(text_at(c.text.clone(), x, y, b.fs, c.rect.2 - 4., Align::End)), None),
                Some((x, y, false)) => {
                    let t = text_at(c.side().0, x, y, b.fs, l.pr + 40., Align::Start);
                    let t = if b.strong { t.font_weight(FontWeight::BOLD).text_color(hex(ink.value)) } else { t.text_color(hex(ink.axis)) };
                    g.child(t, None)
                }
                None => g,
            };
        }
    }
    if b.signed {
        g = g.child(rect(l.pl + l.iw * b.zero, l.pt, 1., bottom - l.pt, alpha(dc::BASE_LINE, ink.rule)), None);
    }
    // 基準線（refLinesX: 棒の欄の横の割合の所に、名前の帯の上〜最後の行の下まで縦の破線。名前は線の右、帯の中）
    // 線は棒の右の値の札の所で切る（model の place_bars が segs に入れる）
    for r in &b.refs {
        let x = l.pl + l.iw * r.at;
        for &(y0, y1) in &r.segs {
            for seg in dashed_v(x, y0, y1, hex(r.color)) {
                g = g.child(seg, None);
            }
        }
        g = g.child(ref_label(r, x + 3., l.rt + 10., b.fs, Align::Start, ink), None);
    }
    g.done()
}

/// 棒の中の値の札（.pv-vl.pv-in: 白い太字）。
pub(super) fn in_label(d: Div) -> Div {
    d.font_weight(FontWeight::BOLD).text_color(gpui::white())
}

/// 基準線の名前（.pv-ax.pv-ref-t: 軸の字の灰の太字・白い縁〈GPUI は板〉。Web は fill に線の色を書くが、.pv-ax の CSS の fill が勝って灰で出る。
/// 線の色の赤 #c9564a は白の上で 4.27 しかなく小さい字に読みにくいので、色は線だけが持つ。夜の枠は ink.axis が明るい灰）。
/// 夜の枠の平均線の色（図の線・札の縁・凡例。今の画面の --d）。
pub(super) fn night_line(c: u32, ink: Ink) -> u32 {
    crate::model::look::mix(c, ink.ink, 0.6)
}

pub(super) fn ref_label(r: &RefLine, x: f32, base: f32, fs: f32, al: Align, ink: Ink) -> Div {
    plate(
        text_at(r.text.clone(), x, base, fs, r.tw, al).font_weight(FontWeight::BOLD).text_color(hex(if ink.night() {
            ink.value
        } else {
            ink.axis
        })),
        ink,
    )
}

/// 押せる数のホバーの色（今の画面の #e0a030）。
const DR_HOVER: u32 = 0xe0a030;

/// グラフの押せる棒（指の形。指の下の物の縁は、押せない物も同じ形で dash::tips が付ける。ここでも縁を付けると二重になる）。
pub(super) fn dr_rect(d: Div) -> Div {
    d.cursor_pointer()
}

/// 時の縦棒（段 G2c-4b-1。今の画面の trendChart）: 凡例の段（書式で下でなければ図の上）と図。
fn trend(t: &Trend, w: f32, window: &Window, ink: Ink, style: &str, nums: &mut Nums) -> Div {
    let chart = trend_chart(t, w, window.scale_factor() * zoom(), ink, style, nums);
    let chart = nums.tips(chart, tip::trend(t));
    let chart = t.legend_more.iter().rev().fold(chart, |c, l| with_legend(c, l, t.legend_below, "", w, window, ink));
    with_legend(chart, &t.legend, t.legend_below, "", w, window, ink)
}

/// 図に凡例の段を添える（書式で「下」なら図の下・ほかは上。無ければ図だけ）。say … 凡例と同じ段に並べる知らせ（.dp-lnote: 淡い字）。
pub(super) fn with_legend(chart: Div, legend: &[Leg], below: bool, say: &str, w: f32, window: &Window, ink: Ink) -> Div {
    let col = div().size_full().flex().flex_col();
    if legend.is_empty() {
        return col.child(chart);
    }
    let mut row = legend_row(legend, w, window, ink);
    if !say.is_empty() {
        row = row.child(div().flex_none().text_color(hex(ink.muted)).child(say.to_string()));
    }
    if below {
        col.child(chart).child(row)
    } else {
        col.child(row).child(chart)
    }
}

/// 凡例の段（.dp-legend .pv-legend: 高さ 20・折り返さない・間 12・12px の灰の字。棒は 11×11 の角丸 2・線は 16×3・
/// 見出し〈.pv-legcap〉は墨の太字で、後ろの項目との間を詰める〈margin-right -6〉）。
/// 系列が多くて幅に入りきらなければ、間を 12px から 4px まで詰める（名前を途中で切らない。今の画面の --lg と同じ）。
fn legend_row(items: &[Leg], w: f32, window: &Window, ink: Ink) -> Div {
    let wide: f32 = items
        .iter()
        .map(|it| {
            let mark = match it.mark {
                LegMark::Cap | LegMark::More => 0.,
                LegMark::Line | LegMark::Dash | LegMark::Short => 21.,
                LegMark::Bar => 16.,
            };
            // 字の箱は画素へ切り上がるので 1px 足す
            text_w(window, &it.name, 12., it.mark == LegMark::Cap) + 1. + mark
        })
        .sum();
    let gap = ((w - wide) / items.len().saturating_sub(1).max(1) as f32).floor().min(12.);
    // 詰めるときは印と自分の字の間も詰め（印がどちらの字の物か、間の差で分かる）、余った幅を並べる側で配る
    // （間を数で決めると、画素への丸めが積み重なって最後の名前が切れた）
    let tight = gap < 10.;
    let own = if tight { 3. } else { 5. };
    let row = div().flex_none().h(u(LEGEND_H)).flex().items_center().overflow_hidden().whitespace_nowrap();
    let mut row = if tight { row.w_full().justify_between() } else { row.gap(u(gap)) };
    row = row.text_size(u(12.)).text_color(hex(ink.meta));
    // 形を分けた線の凡例は、丸の線にも丸を描く（ほかの線だけに印があると、丸が無印に見えた）
    let forms = items.iter().any(|x| x.form != DotForm::Round);
    for (i, it) in items.iter().enumerate() {
        let item = match it.mark {
            LegMark::Cap => {
                let d = div().flex_none().font_weight(FontWeight::BOLD).text_color(hex(ink.ink)).mr(u(-6.)).child(it.name.clone());
                if i > 0 {
                    d.ml(u(6.))
                } else {
                    d
                }
            }
            LegMark::More => div().flex_none().text_color(hex(ink.muted)).child(it.name.clone()),
            m => {
                let (len, sh) = if m != LegMark::Bar { (if tight { 11. } else { 16. }, 3.) } else { (11., 11.) };
                let sw = div().flex_none().w(u(len)).h(u(sh)).rounded(u(2.)).mr(u(own)).relative().top(u(0.5));
                let dash = |on: f32, step: f32| {
                    (0..).map(move |i| i as f32 * step).take_while(move |x| *x < len).map(move |x| (x, on.min(len - x)))
                };
                let segs: Vec<(f32, f32)> = match m {
                    LegMark::Dash if tight => dash(4.5, 6.5).collect(),
                    LegMark::Dash => dash(6., 10.).collect(),
                    LegMark::Short => dash(3., 6.5).collect(),
                    _ => Vec::new(),
                };
                let c = if ink.night() && matches!(m, LegMark::Dash | LegMark::Short) { night_line(it.color, ink) } else { it.color };
                let sw = if segs.is_empty() { sw.bg(hex(c)) } else { sw.children(segs.iter().map(|&(x, l)| rect(x, 0., l, sh, hex(c)))) };
                // 線の点の形を線の真ん中に
                let sw = match it.form {
                    DotForm::Round if !forms => sw,
                    f => sw.child(leg_dot(f, len, it.color)),
                };
                div().flex_none().flex().items_center().child(sw).child(it.name.clone())
            }
        };
        row = row.child(item);
    }
    row
}

/// 凡例の線（長さ len・太さ 3）の真ん中に重ねる 8px の印（丸・四角・三角）。
fn leg_dot(form: DotForm, len: f32, color: u32) -> Div {
    let d = div().absolute().left(u(len / 2. - 4.)).top(u(-2.5)).size(u(8.));
    match form {
        DotForm::Tri => d.child(polygon(vec![(4., 0.), (8., 8.), (0., 8.)], hex(color))),
        DotForm::Round => d.rounded(u(4.)).border(u(1.8)).border_color(hex(color)).bg(hex(0xffffff)),
        DotForm::Square => d.bg(hex(color)),
        DotForm::Full => d.rounded(u(4.)).bg(hex(color)),
    }
}

/// 時の縦棒の図（凡例の段を引いた高さ t.h）: 縦の目盛りと補助線 → 印（積み上げ・積み上げ面・棒・面・線と点。model の並びのまま）→
/// 横の札・底の線 → 棒の中の値の札 → 基準線 → 値の札（今の画面の SVG の並び）。
fn trend_chart(t: &Trend, w: f32, scale: f32, ink: Ink, style: &str, nums: &mut Nums) -> Div {
    let g = div().flex_none().w_full().h(u(t.h)).relative();
    if t.empty {
        return g.child(note("描く行がありません。", ink));
    }
    let mut g = crate::probe::Row::new(g);
    let l = t.layout;
    let n = t.n;
    let base = l.pt + l.ih;
    // 縦の目盛り（今の画面の axisY）: 左は描く所の左に右寄せ・右は右の空きに左寄せ。補助線は左に引き、左が無ければ右に引く
    let grid_x1 = w - l.pr;
    let left = !t.ticks.is_empty();
    for (ticks, right) in [(&t.ticks, false), (&t.rticks, true)] {
        for (f, label) in ticks {
            let y = l.pt + l.ih * (1. - f);
            if t.grid && right != left {
                g = g.child(rect(l.pl, y, grid_x1 - l.pl, 1., alpha(dc::GRID_LINE, ink.rule)), None);
            }
            let tx = if right {
                text_at(label.clone(), w - l.cut - 50., y + 4., t.fs, 48., Align::Start)
            } else {
                text_at(label.clone(), l.pl - 6., y + 4., t.fs, l.pl - 8., Align::End)
            };
            g = g.child(tx.text_color(hex(ink.axis)), None);
        }
    }
    let key = |k: &Key| {
        let r: Vec<Value> = k.r.iter().map(|x| Value::String(x.clone())).collect();
        let c: Vec<Value> = k.c.iter().map(|x| Value::String(x.clone())).collect();
        drill::key(None, &r, &c, k.m)
    };
    for s in &t.shapes {
        match s {
            Shape::Rect { x, y, w, h, color, op, key: k, title, styled } => {
                let (x, y, w, h) = super::look::snap((*x, *y, *w, *h), scale);
                let bar = mark(x, y, w, h, *color, *op, if *styled { style } else { "" });
                g = match k {
                    Some(k) => {
                        let (el, id) = nums.wrap(dr_rect(bar), key(k), title.clone(), String::new());
                        g.child(el, Some(id))
                    }
                    None => g.child(bar, None),
                };
            }
            Shape::Fill { pts, color, op, .. } => {
                g = g.child(div().absolute().size_full().child(polygon(pts.clone(), alpha(*color, *op))), None);
            }
            Shape::Line { pts, color, width, dash, halo, styled } => {
                // 太い線（スタイル）: 系列の色の線は 3.6（今の画面の ST.apply）
                let width = if *styled && style == "bold" { 3.6 } else { *width };
                // 積み上げ棒に重ねる全体の線は白い縁（.pv-halo: 太さ 5・不透明度 .85）を先に敷く。破線は 6 引いて 4 空ける
                if *halo {
                    g = g.child(div().absolute().size_full().child(polyline(pts.clone(), 5., alpha(ink.surface, 0.85))), None);
                }
                let pieces = if *dash { trend::dash_runs(pts, 6., 4.) } else { vec![pts.clone()] };
                for p in pieces {
                    g = g.child(div().absolute().size_full().child(polyline(p, width, hex(*color))), None);
                }
            }
            Shape::Dot { x, y, r, color, form, key: k, title } => {
                let r = r + if *form == DotForm::Round { 0.9 } else { 0.4 };
                let dot = div().absolute().left(u(x - r)).top(u(y - r)).size(u(r * 2.));
                let dot = match form {
                    DotForm::Round => dot.rounded_full().bg(hex(ink.surface)).border(u(1.8)).border_color(hex(*color)),
                    DotForm::Square => dot.bg(hex(*color)),
                    DotForm::Full => dot.rounded_full().bg(hex(*color)),
                    // 三角は下に描き、押す所だけを上に置く
                    DotForm::Tri => {
                        let pts = vec![(*x, y - r - 1.2), (x + r + 1., y + r + 0.2), (x - r - 1., y + r + 0.2)];
                        g = g.child(div().absolute().size_full().child(polygon(pts, hex(*color))), None);
                        dot
                    }
                };
                g = match k {
                    Some(k) => {
                        let (el, id) = nums.wrap(dr_rect(dot), key(k), title.clone(), String::new());
                        g.child(el, Some(id))
                    }
                    None => g.child(dot, None),
                };
            }
        }
    }
    let slot = l.iw / n.max(1) as f32;
    let mut shown = t.xticks.iter().enumerate().filter(|x| !x.1.is_empty()).map(|x| x.0);
    let every = shown.next().zip(shown.next()).map_or(n.max(1), |(a, b)| b - a);
    for (i, tick) in t.xticks.iter().enumerate() {
        if tick.is_empty() {
            continue;
        }
        let (x, at) = (l.x(i, n), t.h - l.pb + 16.);
        g = if t.rot > 0 {
            g.child(crate::widgets::rot_text(tick, x, at, t.rot, t.fs, hex(ink.axis)), None)
        } else if tick.contains('\n') {
            // 折った字（項目の軸）: 段の間は字の大きさ + 2
            for (j, line) in tick.split('\n').enumerate() {
                let y = at + j as f32 * (t.fs + 2.);
                g = g.child(text_at(line.to_string(), x, y, t.fs, slot.max(8.), Align::Middle).text_color(hex(ink.axis)), None);
            }
            g
        } else {
            g.child(text_at(tick.clone(), x, at, t.fs, (slot * every as f32 - 4.).max(8.), Align::Middle).text_color(hex(ink.axis)), None)
        };
    }
    g = g.child(rect(l.pl, t.zero, w - l.pr - l.pl, 1., alpha(dc::BASE_LINE, ink.rule)), None);
    // 月で区切った日の図・上の段（設備など）のある縦棒: 境目の縦の点線（.pv-msep: 3 引いて 3 空ける）と、上の月の名前（.pv-mname）
    for x in &t.seps {
        // 名前の段には引かない（短くした名前の字に重なった）
        let mut y = t.name_y + 4.;
        while y < base {
            g = g.child(rect(x - 0.5, y, 1., 3f32.min(base - y), hex(dc::MONTH_SEP)), None);
            y += 6.;
        }
    }
    for (x, name) in &t.months {
        let nm =
            text_at(name.clone(), *x, t.name_y, 11.5, 320., Align::Middle).font_weight(FontWeight::EXTRA_BOLD).text_color(hex(ink.month));
        g = g.child(nm, None);
    }
    // 全角の字と % は 2 つ分（「100%」が「10…」に切れた）
    let lw = |s: &str| (js_len(s) + s.chars().filter(|c| !c.is_ascii() || *c == '%').count()) as f32 * 6.4 + 4.;
    for x in &t.insides {
        // 縦棒の中の字は、棒の色を濃くした縁取り（今の画面の .pv-in。明るい緑の棒の上の白い字は、縁が無いと読みにくい）
        if let Some(c) = x.color {
            for (dx, dy) in HALO {
                let t = text_at(x.text.clone(), x.x + dx * THIN, x.y + dy * THIN, t.fs, lw(&x.text), Align::Middle);
                g = g.child(t.font_weight(FontWeight::BOLD).text_color(hex(crate::model::look::mix(c, 0, 0.67))), None);
            }
        }
        g = g.child(in_label(text_at(x.text.clone(), x.x, x.y, t.fs, lw(&x.text), Align::Middle)), None);
    }
    for r in &t.refs {
        // 線は値の札の所で切り（model の ref_gaps）、名前は描く所の右の外（ref_pad・ref_names: 近い線の名前は 13px 離す）
        for &(a, b) in &r.segs {
            for seg in dashed(a, b, r.at, hex(r.color)) {
                g = g.child(seg, None);
            }
        }
        g = g.child(ref_label(r, r.tx, r.ty, t.fs, if t.column { Align::End } else { Align::Start }, ink), None);
    }
    // 値の札は印を全部描いた後に重ねる（後の印に隠れない）。今の画面の .pv-vl は白い縁（stroke 4px）で、棒・線に掛かっても字が読める。
    // GPUI の字には縁が無いので、字の幅の白い板を敷く。棒の中へ入れた札（線の点が棒の上の札の所を通る日）は 1 つ目の系列の色の板に白い字
    for x in &t.labels {
        let txt = text_at(x.text.clone(), x.x, x.y, t.fs, if x.inside { lw(&x.text).min(l.bw) } else { lw(&x.text) }, Align::Middle);
        let lab = if x.inside {
            in_label(txt).bg(hex(x.color.unwrap_or(ink.value))).rounded(u(3.))
        } else {
            // 線の値の札は線の色を濃くした字（夜の枠は暗い地なので線の色のまま）
            let c = x.color.map_or(ink.value, |c| if ink.night() { c } else { crate::model::look::text_ink(c) });
            // 書式で決めた側が線の上になる札だけ板を敷く。ほかは字に沿った縁取り（板は棒を横に切って見えた）
            if x.plate {
                plate(txt.font_weight(FontWeight::BOLD).text_color(hex(c)), ink)
            } else {
                let fw = lw(&x.text);
                let k = if t.column { THIN } else { 1. };
                for (dx, dy) in HALO {
                    let t = text_at(x.text.clone(), x.x + dx * k, x.y + dy * k, t.fs, fw, Align::Middle);
                    g = g.child(t.font_weight(FontWeight::BOLD).text_color(hex(ink.surface)), None);
                }
                txt.font_weight(FontWeight::BOLD).text_color(hex(c))
            }
        };
        g = g.child(lab, None);
    }
    // 積み上げ面の層の中に入らない名: 層の色の引き出し線と、墨の字
    for o in &t.outs {
        let y = o.y - 4.;
        g = g.child(
            div().absolute().size_full().child(polyline(vec![(o.x0, o.mid), (o.x0 + 11., o.mid), (o.x - 4., y)], 1.4, hex(o.color))),
            None,
        );
        let name = text_at(o.text.clone(), o.x, o.y, t.fs, w - o.x, Align::Start);
        g = g.child(name.font_weight(FontWeight::BOLD).text_color(hex(ink.value)), None);
    }
    g.done()
}

/// 字の縁取り（今の画面の SVG の白い縁 stroke 4px）: 同じ字を地の色で 8 方へ 1.8px ずらして先に置く。
pub(super) const HALO: [(f32, f32); 8] = [(-1.8, 0.), (1.8, 0.), (0., -1.8), (0., 1.8), (-1.3, -1.3), (1.3, -1.3), (-1.3, 1.3), (1.3, 1.3)];

/// 縦棒の値の札の縁取りの細さ（隣の棒の角を削らない）。
pub(super) const THIN: f32 = 0.6;

/// 白い縁の代わりの板（今の画面の SVG の字は白い縁〈stroke 4px〉で、線・円に掛かっても読める。GPUI の字には縁が無いので、字の幅の白い板を敷く）。
fn plate(d: Div, ink: Ink) -> Div {
    d.bg(hex(ink.surface)).rounded(u(3.))
}

/// 横の破線（基準線: 6 引いて 3 空ける。太さ 1.6）。
pub(super) fn dashed(x0: f32, x1: f32, y: f32, color: gpui::Hsla) -> Vec<Div> {
    let mut out = Vec::new();
    let mut x = x0;
    while x < x1 {
        out.push(rect(x, y - 0.8, 6f32.min(x1 - x), 1.6, color));
        x += 9.;
    }
    out
}

/// 縦の破線（横棒の基準線: 6 引いて 3 空ける。太さ 1.6）。
pub(super) fn dashed_v(x: f32, y0: f32, y1: f32, color: gpui::Hsla) -> Vec<Div> {
    let mut out = Vec::new();
    let mut y = y0;
    while y < y1 {
        out.push(rect(x - 0.8, y, 1.6, 6f32.min(y1 - y), color));
        y += 9.;
    }
    out
}

/// バブル: 補助線と目盛り（縦・横）・基準線・円（不透明度 .45 の地と縁）・名前・軸の名前・凡例の段。
/// 縦軸の名前は、今の画面の左の回した字（rotate -90）の所へ、1 字ずつ積む縦書きで置く（GPUI の字は回せない。GPUI_PLAN の「GPUI に同じ物が無い所」）。
fn bubble(b: &Bubble, window: &Window, ink: Ink, nums: &mut Nums) -> Div {
    // 凡例の段（高さ 20。書式の凡例が「下」でなければ図の上: 今の画面の .dp-legend）
    let legend = (!b.legend.is_empty())
        .then(|| div().flex_none().h(u(20.)).flex().items_center().text_size(u(12.)).text_color(hex(ink.meta)).child(b.legend.clone()));
    let chart = nums.tips(bubble_chart(b, window, ink), tip::bubble(b));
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
        let tw = text_w(window, &r.text, 11., true) + 4.;
        g = g.child(
            plate(
                text_at(r.text.clone(), x1 - 2., r.y - 4., 11., tw, Align::End).font_weight(FontWeight::BOLD).text_color(hex(ink.axis)),
                ink,
            ),
            None,
        );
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

#[cfg(test)]
mod tests {
    use super::Hit;

    /// 絵だけの操作の説明は、今の画面のボタンの title と同じ字（どちらかだけを直すと落ちる）
    #[test]
    fn tool_hints_match_the_web() {
        let web = include_str!("../../../../program/app/static/js/dashboard.js");
        for (hit, editing) in
            [(Hit::Filter, true), (Hit::Edit, true), (Hit::Edit, false), (Hit::Dup, true), (Hit::Del, true), (Hit::More, true)]
        {
            let t = hit.hint(editing).unwrap();
            assert!(web.contains(&format!("\"{t}\"")), "{t}");
        }
        assert!(Hit::Eq(String::new()).hint(true).is_none(), "字のある札には要らない");
    }
}

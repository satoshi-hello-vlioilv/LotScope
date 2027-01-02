//! 見出し帯（今の画面の header: 名前と版・タブ・状態の札・自分の札・マスタ管理・アプリ・終了）。寸法と色は app.css・lotlist.css と同じ。
//! タブが帯に入りきらないときは、今の画面の fitTabs と同じ順に詰める（そのまま → 詰めた形 → 後ろのタブを「ほか N ▾」へ）。

use crate::model::notice::{self, Kind};
use crate::model::screen::{Head, Status};
use crate::model::tabs::{Role, Tab};
use crate::probe::Row;
use crate::theme::{fs, head as hc, pal, u, HEADER_H};
use crate::widgets::{alpha, hex, icon, text_w, white};
use gpui::prelude::*;
use gpui::{div, linear_color_stop, linear_gradient, rgb, AnyElement, Div, FontWeight, Window};
use gpui_component::tooltip::Tooltip;

/// タブの並びの寸法（左の外の余白・タブの間・タブの左右の余白・印の幅〈印 15px と字との間 7px。印を出さない形は 0〉）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TabMetrics {
    pub margin: f32,
    pub gap: f32,
    pub pad: f32,
    pub icon: f32,
}

/// 印の大きさと、印と字の間（lotlist.css の .screen-tab svg・gap）。
const ICON: f32 = 15.;
const ICON_GAP: f32 = 7.;
/// 計算のタブに添えるロットの札: 名前との間と、左右の余白
const LOT_GAP: f32 = 6.;
const LOT_PAD: f32 = 8.;

/// 窓の幅で変わる形（@media 1680・1440）と、詰めた形（is-tight）。
pub fn metrics(win_w: f32, tight: bool) -> TabMetrics {
    if tight {
        TabMetrics { margin: 8., gap: 2., pad: 7., icon: 0. }
    } else if win_w <= 1440. {
        TabMetrics { margin: 14., gap: 3., pad: 6., icon: 0. }
    } else if win_w <= 1680. {
        TabMetrics { margin: 10., gap: 3., pad: 10., icon: 0. }
    } else {
        TabMetrics { margin: 28., gap: 4., pad: 18., icon: ICON + ICON_GAP }
    }
}

/// タブの並びの幅（字の幅の並びから）。
pub fn tabs_w(names: &[f32], m: TabMetrics) -> f32 {
    m.margin + names.iter().map(|w| w + 2. * m.pad + m.icon).sum::<f32>() + m.gap * names.len().saturating_sub(1) as f32
}

/// 詰め方（fitTabsNow）: avail はタブの並びに使える幅、names は字の幅、selected は選んだタブ、more は「ほか N ▾」のタブの字の幅。
/// → (詰めた形か, 後ろから隠すタブの番号)
pub fn fit(avail: f32, win_w: f32, names: &[f32], selected: Option<usize>, more: impl Fn(usize) -> f32) -> (bool, Vec<usize>) {
    if tabs_w(names, metrics(win_w, false)) <= avail {
        return (false, Vec::new());
    }
    let m = metrics(win_w, true);
    if tabs_w(names, m) <= avail {
        return (true, Vec::new());
    }
    let mut hidden: Vec<usize> = Vec::new();
    for i in (0..names.len()).rev() {
        if Some(i) == selected {
            continue;
        }
        hidden.push(i);
        let shown: Vec<f32> =
            names.iter().enumerate().filter(|(j, _)| !hidden.contains(j)).map(|(_, w)| *w).chain([more(hidden.len())]).collect();
        if tabs_w(&shown, m) <= avail {
            break;
        }
    }
    (true, hidden)
}

/// 状態の札の字（データ元・接続・動き）。narrow（1440 以下）は「データ元: 」を消す。
fn pills(h: &Head, narrow: bool) -> [String; 3] {
    [if narrow { h.route.clone() } else { format!("データ元: {}", h.route) }, notice::link(h.linked).0.into(), h.status.word().into()]
}

/// 右の組の幅（状態の札・区切り・自分の札・マスタ管理・アプリ・終了と、その間）。
fn right_w(window: &Window, h: &Head, narrow: bool) -> f32 {
    let t = |s: &str, bold: bool| text_w(window, s, fs::SM, bold);
    let hstat = 2. + 8. + pills(h, narrow).iter().map(|p| t(p, false) + 20.).sum::<f32>() + 2.;
    let mut parts = vec![hstat, 13., t(&h.role_name, false) + 24., t("アプリ ▾", true) + 28., t("終了", true) + 30.];
    if h.master {
        parts.push(t("マスタ管理", true) + 28.);
    }
    8. + parts.iter().sum::<f32>() + 8. * (parts.len() - 1) as f32
}

/// 帯の中の、タブの詰め方。
pub struct Room {
    pub m: TabMetrics,
    /// 帯に入りきらないタブの番号
    pub away: Vec<usize>,
    /// 付け替えた名前の幅の上限
    name_max: f32,
}

/// 名前と版の幅。
fn brand_w(h: &Head, narrow: bool, window: &Window) -> f32 {
    let (name, ver) = (text_w(window, &h.name, fs::XL, true), text_w(window, &badge_words(h), 11., true) + 14. + tag_w(h, window));
    if narrow {
        name.max(ver)
    } else {
        (name + 8. + ver).max(text_w(window, &h.subtitle, 12., false))
    }
}

/// 版の横の札の色（地・字）。
fn tag_color(k: Kind) -> (u32, u32) {
    match k {
        Kind::Ready => (pal::OK, pal::ON_FILL),
        Kind::Recommend => (pal::INPUT_SOFT, pal::H_INPUT),
        Kind::Old => (pal::ACCENT, pal::ACCENT_INK),
    }
}

/// 版の横の札の幅（前の空きも）。
fn tag_w(h: &Head, window: &Window) -> f32 {
    h.tag.as_ref().map_or(0., |t| TAG_GAP + 12. + text_w(window, &t.words, 11., true))
}

const TAG_GAP: f32 = 6.;

fn badge_words(h: &Head) -> String {
    format!("VER{}", h.version)
}

/// 帯の左右の余白。
fn side(narrow: bool) -> f32 {
    if narrow {
        12.
    } else {
        18.
    }
}

/// タブを帯に収める。edit: 名前を直している画面と、その欄の幅。
pub fn room(h: &Head, selected: &str, win_w: f32, window: &Window, edit: Option<(&str, f32)>) -> Room {
    let narrow = win_w <= 1440.;
    let avail = win_w - 2. * side(narrow) - brand_w(h, narrow, window) - right_w(window, h, narrow);
    // 付け替えた長い名前は「…」で切る（.is-renamed .tab-name の max-width）
    let name_max = fs::MD
        * if narrow {
            6.5
        } else if win_w <= 1680. {
            8.
        } else {
            9.
        };
    let least = fs::MD * 6.5;
    // 計算のタブには、取り込んだロットの札が付く
    let lot_w = if h.lot.is_empty() { 0. } else { LOT_GAP + 2. * LOT_PAD + text_w(window, &h.lot, fs::SM, true) };
    let width = |t: &Tab, max: f32| match edit {
        Some((s, w)) if s == t.screen => w,
        _ => {
            let w = text_w(window, &t.name, fs::MD, true);
            (if t.renamed { w.min(max) } else { w }) + if t.screen == "calc" { lot_w } else { 0. }
        }
    };
    let sel = h.tabs.iter().position(|t| t.screen == selected);
    let try_fit = |max: f32| {
        let names: Vec<f32> = h.tabs.iter().map(|t| width(t, max)).collect();
        let (tight, away) = fit(avail, win_w, &names, sel, |n| text_w(window, &more(n).name, fs::MD, true));
        Room { m: metrics(win_w, tight), away, name_max: max }
    };
    let first = try_fit(name_max);
    if first.away.is_empty() || !h.tabs.iter().any(|t| t.renamed) {
        return first;
    }
    // 付け替えた名前をもう少し切れば全部並ぶなら、「ほか」へ隠さずに切る（どの画面も 1 手で開ける）
    let less = |i: i32| Some(name_max - 4. * i as f32).filter(|max| *max >= least);
    (1..).map_while(less).map(try_fit).find(|r| r.away.is_empty()).unwrap_or(first)
}

/// 「ほか N ▾」の札。
pub fn more(n: usize) -> Tab {
    Tab { name: format!("ほか {n} ▾"), ..Tab::default() }
}

/// タブの並びの箱。
pub fn nav(m: TabMetrics) -> Div {
    div().flex().items_end().h_full().gap(u(m.gap)).ml(u(m.margin)).mr_auto().flex_shrink(1.).min_w_0()
}

/// キーで来た焦点の輪（.screen-tab:focus-visible）。
pub fn ring(s: gpui::StyleRefinement) -> gpui::StyleRefinement {
    s.shadow(vec![gpui::BoxShadow {
        color: hex(pal::ACCENT),
        offset: gpui::point(gpui::px(0.), gpui::px(0.)),
        blur_radius: gpui::px(0.),
        spread_radius: u(2.),
        inset: true,
    }])
    .border_color(hex(pal::ACCENT))
}

/// タブ 1 枚の形。on: 選んでいる・joined: 2 段目のある画面（一覧）を選んでいる。edit: 名前を直している欄（名前の代わりに置く）。
pub fn tab(h: &Head, t: &Tab, (on, joined): (bool, bool), room: &Room, edit: Option<AnyElement>) -> Div {
    let m = room.m;
    let d = div()
        .flex()
        .flex_none()
        .items_center()
        .h(u(40.))
        .px(u(m.pad))
        .rounded_tl(u(9.))
        .rounded_tr(u(9.))
        .text_size(u(fs::MD))
        .font_weight(FontWeight::BOLD)
        .whitespace_nowrap();
    let d = if m.icon > 0. && !t.screen.is_empty() {
        d.gap(u(ICON_GAP)).child(icon(
            t.icon.into(),
            ICON,
            if on { hex(if joined { pal::ON_FILL } else { pal::INK }) } else { white(0.82) },
        ))
    } else {
        d
    };
    // 選んだタブにも hover を付けておく: 外すと指の印の見張りも外れ、次に選びが移ったとき、古い印のまま白い字で残る
    let d = if on && joined {
        // 一覧の画面: 2 段目の帯へつながる（上に青緑の線）
        d.border_t(u(3.)).pb(u(3.)).border_color(hex(hc::JOIN)).text_color(hex(pal::ON_FILL)).hover(|s| s)
    } else if on {
        d.bg(hex(hc::TAB_SEL)).text_color(hex(pal::INK)).hover(|s| s)
    } else {
        d.bg(white(0.08)).text_color(white(0.82)).hover(|s| s.bg(white(0.18)).text_color(hex(pal::ON_FILL)))
    };
    if let Some(e) = edit {
        d.child(e)
    } else if t.renamed {
        d.child(div().max_w(u(room.name_max)).overflow_hidden().text_ellipsis().child(t.name.clone()))
    } else {
        let lot = (t.screen == "calc" && !h.lot.is_empty()).then(|| {
            let d = div().ml(u(LOT_GAP)).px(u(LOT_PAD)).rounded(u(999.)).text_size(u(fs::SM)).line_height(u(20.));
            if on { d.bg(hex(hc::LOT_BG)).text_color(hex(pal::H_INPUT)) } else { d.bg(white(0.16)) }.child(h.lot.clone())
        });
        d.child(t.name.clone()).children(lot)
    }
}

/// 見出し帯のボタン（タブのほか）
#[derive(Clone, Copy)]
pub enum Btn {
    /// 版の札（更新履歴）
    Ver,
    /// 版の横の札（更新あり など）
    New,
    /// 自分の権限
    Me,
    Master,
    /// 「アプリ ▾」
    App,
    /// 終了
    Quit,
}

/// 見出し帯のボタンを押したときにする事
pub type OnPress = std::rc::Rc<dyn Fn(Btn, &mut Window, &mut gpui::App)>;

/// 見出し帯（nav: タブの並び・tips: 権限の札と「アプリ」の説明。面を開いている間は、版の札の説明も出さない）。
pub fn render(h: &Head, win_w: f32, nav: Div, tips: Option<[String; 2]>, press: OnPress) -> AnyElement {
    let narrow = win_w <= 1440.;
    let [me_tip, app_tip] = tips.map_or([None, None], |t| t.map(Some));
    let hand = |d: Div, id: &'static str, b: Btn, tip: Option<String>| {
        let press = press.clone();
        let d = d.id(id).cursor_pointer().on_click(move |_, w, cx| press(b, w, cx));
        let d = d.when_some(tip, |d, t| d.tooltip(move |w, cx| Tooltip::new(t.clone()).build(w, cx)));
        Row::new(div().flex_none()).child(d, Some(id.into())).done()
    };
    let badge = div()
        .flex_none()
        .px(u(6.))
        .py(u(2.))
        .rounded(u(4.))
        .border_1()
        .border_color(white(0.35))
        .bg(white(0.08))
        .text_color(hex(hc::INK))
        .text_size(u(11.))
        .line_height(u(11.))
        .font_weight(FontWeight::BOLD)
        .opacity(0.7)
        .hover(|s| s.opacity(1.).bg(white(0.2)))
        .child(badge_words(h));
    let quiet = me_tip.is_some();
    let ver_tip = quiet.then(|| "更新履歴を開く".into());
    let badge = hand(badge, "verBadge", Btn::Ver, ver_tip);
    let new = h.tag.as_ref().map(|t| {
        let (bg, ink) = tag_color(t.kind);
        let d = div().flex_none().px(u(6.)).py(u(3.)).rounded(u(4.)).bg(hex(bg)).text_color(hex(ink));
        let d = d.text_size(u(11.)).line_height(u(11.)).font_weight(FontWeight::BOLD).whitespace_nowrap().child(t.words.clone());
        hand(d, "verNew", Btn::New, Some(t.tip.clone()).filter(|t| quiet && !t.is_empty()))
    });
    let badge = div().flex().flex_none().items_center().gap(u(TAG_GAP)).child(badge).children(new);
    let title = div().text_size(u(fs::XL)).line_height(u(25.2)).font_weight(FontWeight::BOLD).whitespace_nowrap().child(h.name.clone());
    let brand = if narrow {
        div().flex().flex_col().flex_none().child(badge).child(title)
    } else {
        div()
            .flex()
            .flex_col()
            .flex_none()
            .justify_center()
            .gap(u(1.))
            .child(div().flex().items_center().gap(u(8.)).child(title).child(badge))
            .child(
                div()
                    .text_size(u(12.))
                    .line_height(u(14.4))
                    .font_weight(FontWeight::MEDIUM)
                    .opacity(0.78)
                    .whitespace_nowrap()
                    .child(h.subtitle.clone()),
            )
    };

    let ps = pills(h, narrow);
    let mut hstat = div()
        .flex()
        .flex_none()
        .items_center()
        .h(u(32.))
        .px(u(4.))
        .rounded(u(999.))
        .bg(gpui::rgba(0x0000002e))
        .border_1()
        .border_color(white(0.16));
    for (i, p) in ps.iter().enumerate() {
        let mut pill = div().px(u(10.)).py(u(3.)).text_size(u(fs::SM)).whitespace_nowrap();
        pill = match i {
            0 if h.paste => pill.bg(hex(pal::ACCENT)).text_color(hex(pal::ACCENT_INK)).rounded_l(u(999.)),
            1 if !h.linked => pill.bg(alpha(pal::DANGER, 0.5)).text_color(hex(pal::ON_FILL)),
            1 => pill.text_color(hex(hc::CONN_OK)),
            2 if !matches!(h.status, Status::Idle | Status::Stop) => {
                let pill = pill.rounded_r(u(999.));
                match h.status {
                    Status::Error => pill.bg(alpha(pal::DANGER, 0.5)).text_color(hex(pal::ON_FILL)),
                    Status::Ask | Status::Busy => pill.bg(hex(pal::ACCENT)).text_color(hex(pal::ACCENT_INK)),
                    _ => pill.bg(alpha(pal::OK, 0.35)).text_color(hex(pal::ON_FILL)),
                }
            }
            _ => pill.text_color(hex(hc::INK)),
        };
        if i > 0 {
            pill = pill.border_l_1().border_color(white(0.18));
        }
        let pill = pill.child(p.clone());
        hstat = if i == 1 {
            let tip = notice::link(h.linked).1;
            hstat.child(pill.id("conn").tooltip(move |w, cx| Tooltip::new(tip).build(w, cx)))
        } else {
            hstat.child(pill)
        };
    }
    let role_line = match h.role {
        Role::Dev => hex(hc::ROLE_DEV),
        Role::Maint => hex(hc::ROLE_MAINT),
        Role::Op => hex(hc::ROLE_OP),
        Role::User => white(0.3),
    };
    let me = div()
        .flex_none()
        .px(u(11.))
        .py(u(4.))
        .rounded(u(999.))
        .border_1()
        .border_color(role_line)
        .bg(white(0.08))
        .text_color(hex(pal::ON_FILL))
        .text_size(u(fs::SM))
        .whitespace_nowrap()
        .hover(|s| s.bg(white(0.18)))
        .child(h.role_name.clone());
    let me = hand(me, "meChip", Btn::Me, me_tip);
    let ghost = |label: &str| {
        div()
            .flex()
            .flex_none()
            .items_center()
            .h(u(32.))
            .px(u(13.))
            .rounded(u(8.))
            .border_1()
            .border_color(white(0.45))
            .bg(white(0.08))
            .text_color(hex(pal::ON_FILL))
            .text_size(u(fs::SM))
            .font_weight(FontWeight::BOLD)
            .whitespace_nowrap()
            .hover(|s| s.bg(white(0.2)))
            .child(label.to_string())
    };
    let quit = div()
        .flex()
        .flex_none()
        .items_center()
        .h(u(32.))
        .px(u(14.))
        .rounded(u(8.))
        .border_1()
        .border_color(gpui::transparent_black())
        .text_color(hex(pal::ON_FILL))
        .text_size(u(fs::SM))
        .font_weight(FontWeight::BOLD)
        .opacity(0.85)
        .hover(|s| s.bg(hex(pal::DANGER)).border_color(hex(pal::DANGER)).opacity(1.))
        .child("終了");
    let quit = hand(quit, "quitBtn", Btn::Quit, Some("アプリを終了します（保存していない変更があれば聞きます）".into()));
    let mut right = div()
        .flex()
        .flex_none()
        .items_center()
        .gap(u(8.))
        .ml(u(8.))
        .child(hstat)
        .child(div().w(u(1.)).h(u(22.)).mx(u(6.)).bg(white(0.22)))
        .child(me);
    if h.master {
        right = right.child(hand(ghost("マスタ管理"), "masterBtn", Btn::Master, None));
    }
    let mut app = ghost("アプリ ▾").relative();
    if h.app_dot {
        // 今の画面の .app-dot: 9px の黄の丸（上と右から 4px）に、外へ 2px の暗い縁（box-shadow 0 0 0 2px rgba(0,0,0,.25)）
        app = app.child(
            div()
                .absolute()
                .top(u(2.))
                .right(u(2.))
                .size(u(13.))
                .rounded(u(999.))
                .bg(gpui::hsla(0., 0., 0., 0.25))
                .flex()
                .items_center()
                .justify_center()
                .child(div().size(u(9.)).rounded(u(999.)).bg(hex(pal::ACCENT))),
        );
    }
    right = right.child(hand(app, "appBtn", Btn::App, app_tip)).child(quit);

    div()
        .flex()
        .flex_none()
        .items_center()
        .h(u(HEADER_H))
        .px(u(side(narrow)))
        .bg(linear_gradient(110., linear_color_stop(rgb(pal::HEAD_FROM), 0.), linear_color_stop(rgb(pal::HEAD_TO), 1.)))
        .text_color(hex(pal::ON_FILL))
        .child(brand)
        .child(nav)
        .child(right)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_fold_in_the_web_order() {
        let names = [100., 30., 120., 30., 30., 40., 80.];
        let wide = tabs_w(&names, metrics(1728., false));
        assert_eq!(fit(wide, 1728., &names, Some(0), |_| 50.), (false, vec![]));
        let tight = tabs_w(&names, metrics(1728., true));
        assert_eq!(fit(tight, 1728., &names, Some(0), |_| 50.), (true, vec![]));
        // まだ入らなければ、選んでいないタブを後ろから隠す（選んだタブは隠さない）
        let (t, hidden) = fit(tight - 60., 1728., &names, Some(6), |_| 20.);
        assert!(t && !hidden.contains(&6) && hidden[0] == 5, "{hidden:?}");
        assert_eq!(metrics(1500., false).pad, 10.);
        assert_eq!(metrics(1440., false), TabMetrics { margin: 14., gap: 3., pad: 6., icon: 0. });
        // 広い窓の普段の形だけ印を出す（印の分だけ広い）
        assert_eq!(metrics(1728., false).icon, 22.);
        assert_eq!(tabs_w(&[10.], metrics(1728., false)), 28. + 10. + 36. + 22.);
    }
}

//! 見出し帯（今の画面の header: 名前と版・タブ・状態の札・自分の札・マスタ管理・アプリ・終了）。寸法と色は app.css・lotlist.css と同じ。
//! タブが帯に入りきらないときは、今の画面の fitTabs と同じ順に詰める（そのまま → 詰めた形 → 後ろのタブを「ほか N ▾」へ）。

use crate::model::screen::{Head, Status};
use crate::model::tabs::{Role, Tab};
use crate::probe::{self, Row};
use crate::theme::{fs, head as hc, pal, u, HEADER_H};
use crate::widgets::{alpha, hex, icon, text_w, white};
use gpui::prelude::*;
use gpui::{div, linear_color_stop, linear_gradient, rgb, AnyElement, FontWeight, Window};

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
    [if narrow { h.route.clone() } else { format!("データ元: {}", h.route) }, "接続 ●".into(), h.status.word().into()]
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

/// タブを押したときにする事（画面の名前を渡す）
pub type OnTab = std::rc::Rc<dyn Fn(&str, &mut Window, &mut gpui::App)>;

/// 見出し帯のボタンを押したときにする事
pub type OnPress = std::rc::Rc<dyn Fn(&mut Window, &mut gpui::App)>;

/// 見出し帯で押せる物の先。
pub struct Acts {
    pub tab: OnTab,
    pub master: OnPress,
}

/// 見出し帯。joined: 2 段目のある画面（一覧）を選んでいる。can: 開ける画面か（まだ移していないタブは押しても替わらない）
pub fn render(
    h: &Head,
    (selected, joined): (&str, bool),
    win_w: f32,
    window: &Window,
    acts: Acts,
    can: &dyn Fn(&str) -> bool,
) -> AnyElement {
    let (on_tab, on_master) = (acts.tab, acts.master);
    let narrow = win_w <= 1440.;
    let side = if narrow { 12. } else { 18. };
    let name_w = text_w(window, &h.name, fs::XL, true);
    let ver = format!("VER{}", h.version);
    let badge_w = text_w(window, &ver, 11., true) + 14.;
    let brand_w = if narrow { name_w.max(badge_w) } else { (name_w + 8. + badge_w).max(text_w(window, &h.subtitle, 12., false)) };
    let avail = win_w - 2. * side - brand_w - right_w(window, h, narrow);
    // 計算のタブには、取り込んだロットの札が付く
    let lot_w = if h.lot.is_empty() { 0. } else { LOT_GAP + 2. * LOT_PAD + text_w(window, &h.lot, fs::SM, true) };
    let names: Vec<f32> =
        h.tabs.iter().map(|t| text_w(window, &t.name, fs::MD, true) + if t.screen == "calc" { lot_w } else { 0. }).collect();
    let sel = h.tabs.iter().position(|t| t.screen == selected);
    let (tight, hidden) = fit(avail, win_w, &names, sel, |n| text_w(window, &format!("ほか {n} ▾"), fs::MD, true));
    let m = metrics(win_w, tight);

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
        .child(ver);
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

    let tab = |t: &Tab, mark: bool| {
        let on = t.screen == selected;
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
        let d = if mark && m.icon > 0. {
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
            let bar = div().absolute().top_0().left_0().right_0().h(u(3.)).bg(hex(hc::JOIN)).rounded_t(u(9.));
            d.relative().text_color(hex(pal::ON_FILL)).child(bar).hover(|s| s)
        } else if on {
            d.bg(hex(hc::TAB_SEL)).text_color(hex(pal::INK)).hover(|s| s)
        } else {
            d.bg(white(0.08)).text_color(white(0.82)).hover(|s| s.bg(white(0.18)).text_color(hex(pal::ON_FILL)))
        };
        if t.renamed {
            d.child(div().max_w(u(fs::MD * 9.)).overflow_hidden().text_ellipsis().child(t.name.clone()))
        } else {
            let lot = (t.screen == "calc" && !h.lot.is_empty()).then(|| {
                let d = div().ml(u(LOT_GAP)).px(u(LOT_PAD)).rounded(u(999.)).text_size(u(fs::SM)).line_height(u(20.));
                if on { d.bg(hex(hc::LOT_BG)).text_color(hex(pal::H_INPUT)) } else { d.bg(white(0.16)) }.child(h.lot.clone())
            });
            d.child(t.name.clone()).children(lot)
        }
    };
    let mut nav = Row::new(div().flex().items_end().h_full().gap(u(m.gap)).ml(u(m.margin)).mr_auto().flex_shrink(1.).min_w_0());
    for (i, t) in h.tabs.iter().enumerate() {
        if !hidden.contains(&i) {
            let (go, to) = (on_tab.clone(), t.screen.clone());
            let on = can(&to);
            let id = probe::id("tab", Some(&t.screen));
            let e = tab(t, true).id(id.clone());
            nav = nav.child(e.when(on, |e| e.cursor_pointer().on_click(move |_, window, cx| go(&to, window, cx))), Some(id));
        }
    }
    if !hidden.is_empty() {
        let more =
            Tab {
                screen: String::new(), name: format!("ほか {} ▾", hidden.len()), renamed: false, icon: crate::model::tabs::Icon::Grp
            };
        nav = nav.child(tab(&more, false), None);
    }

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
        hstat = hstat.child(pill.child(p.clone()));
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
        .child(h.role_name.clone());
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
        let b = ghost("マスタ管理").id("masterBtn").cursor_pointer().on_click(move |_, w, cx| on_master(w, cx));
        right = right.child(crate::probe::Row::new(div()).child(b, Some("masterBtn".into())).done());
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
    right = right.child(app).child(quit);

    div()
        .flex()
        .flex_none()
        .items_center()
        .h(u(HEADER_H))
        .px(u(side))
        .bg(linear_gradient(110., linear_color_stop(rgb(pal::HEAD_FROM), 0.), linear_color_stop(rgb(pal::HEAD_TO), 1.)))
        .text_color(hex(pal::ON_FILL))
        .child(brand)
        .child(nav.done())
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

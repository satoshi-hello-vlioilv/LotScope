//! 書き出しの知らせ（右下に浮かぶ。版 3.212.0）: 途中の様子・置いた場所・失敗。閉じるまで残る（今の画面の shared.js の saved）。

use crate::api::api;
use crate::probe::Row;
use crate::save::{self, Note};
use crate::theme::{fs, pal, u};
use crate::widgets::{alpha, hex, line, path_icon};
use gpui::prelude::*;
use gpui::{deferred, div, px, relative, AnyElement, App, BoxShadow, Div, FontWeight, SharedString, Stateful};
use serde_json::json;

pub(super) const W: f32 = 440.;

/// 下向きの矢印と受け皿（書き出す）
const DOWN: &str = "M10 2.5V12.5M6.3 8.8L10 12.5L13.7 8.8M3.8 15.6H16.2";

/// 「Excel に出力」の見た目（一覧でも明細でも同じ形・同じ色）。off なら押せない形（地を灰色にして、隣の押せるボタンと見分ける）。
pub fn excel_look<D: Styled + ParentElement + InteractiveElement>(d: D, label: &'static str, off: bool) -> D {
    let ink = if off { pal::DISABLED } else { pal::OK };
    let d = d
        .flex()
        .items_center()
        .gap(u(6.))
        .rounded(u(7.))
        .border_1()
        .bg(hex(if off { pal::SURFACE_4 } else { pal::SURFACE }))
        .border_color(hex(if off { pal::LINE_SOFT } else { pal::LL_XL_LINE }))
        .text_color(hex(ink))
        .text_size(u(fs::SM))
        .font_weight(FontWeight::BOLD)
        .child(path_icon(DOWN, 14., hex(ink)))
        .child(line(label));
    if off {
        d.cursor_default()
    } else {
        d.hover(|s| s.bg(hex(pal::LL_XL_BG)).border_color(hex(pal::OK)))
    }
}

fn button(id: &'static str, label: &'static str, main: bool) -> Stateful<Div> {
    let d = div().id(id).flex().items_center().h(u(28.)).px(u(12.)).rounded(u(6.)).border_1().cursor_pointer().text_size(u(12.5));
    let d = if main {
        d.bg(hex(pal::H_INPUT)).border_color(hex(pal::H_INPUT)).text_color(hex(pal::SURFACE)).font_weight(FontWeight::BOLD)
    } else {
        d.bg(hex(pal::SURFACE)).border_color(hex(pal::LINE)).text_color(hex(pal::INK)).hover(|s| s.border_color(hex(pal::H_INPUT)))
    };
    d.child(line(label))
}

/// フォルダを開いて、置いたファイルを選んだ形にする（窓が受け持つ）。
fn reveal(path: String, cx: &mut App) {
    let task = api(cx).send_keep(cx, "POST", "/__desktop/reveal", String::new(), json!({"path": path}));
    cx.spawn(async move |cx| {
        let words = match task.await {
            Ok(d) if d["error"].is_null() => return,
            Ok(d) => d["error"].as_str().unwrap_or("フォルダを開けませんでした。").to_string(),
            Err(_) => "フォルダを開けませんでした。".into(),
        };
        cx.update(|cx| save::tell(cx, &words));
    })
    .detach();
}

/// 明細の窓の、左の欄の右の端（知らせはその隣の表の上に出す）
const DRILL_LEFT: f32 = 280.;
/// 明細の窓の、表の合計の段の上の端まで（合計を隠さない）
const DRILL_FOOT: f32 = 64.;

/// 列の窓の、「保存」の段の上の端まで
const PANEL_FOOT: f32 = 72.;

/// 知らせの置き場。右下に出すのが基本で、そこに押すボタンの段がある窓では、段を隠さない所へよける。
#[derive(Clone, Copy, PartialEq)]
pub enum Side {
    Corner,
    /// 明細の窓: 左の表の側
    Drill,
    /// 一覧の「表示列」の窓（画面の左の端・下の端から窓までの空き）: 足元の段の上の、列の並びの側（右の札を隠さない）
    Panel(f32, f32),
    /// カードを直しているとき（画面の下の端から、足元のボタンの段の上の端まで）
    Above(f32),
}

/// 窓の下に浮かべる知らせ（無ければ None）。
pub fn over(side: Side, cx: &App) -> Option<AnyElement> {
    // 画面を写す間だけは出さない
    let note = save::note(cx).filter(|_| !crate::shot::hiding(cx))?;
    let (edge, ink, head): (u32, u32, SharedString) = match &note {
        Note::Busy { title, .. } => (pal::H_INPUT, pal::INK, title.clone().into()),
        Note::Done { head, why, .. } if why.is_empty() => (pal::OK, pal::OK, format!("✓ {head}").into()),
        // 頼みと違う形で置いた
        Note::Done { head, .. } => (pal::AMBER_LINE, pal::WARN_INK, format!("⚠ {head}").into()),
        Note::Fail { head, .. } => (pal::DANGER, pal::DANGER, format!("✕ {head}").into()),
        Note::Read { ok: None, title, .. } => (pal::H_INPUT, pal::INK, title.clone().into()),
        Note::Read { ok: Some(true), title, .. } => (pal::OK, pal::OK, format!("✓ {title}").into()),
        Note::Read { title, .. } => (pal::DANGER, pal::DANGER, format!("✕ {title}").into()),
    };
    let head = div().pr(u(26.)).text_size(u(13.5)).font_weight(FontWeight::BOLD).text_color(hex(ink)).child(head);
    let close = div()
        .id("saved-x")
        .absolute()
        .right(u(8.))
        .top(u(6.))
        .size(u(24.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(u(6.))
        .cursor_pointer()
        .text_size(u(16.))
        .text_color(hex(pal::MUTED))
        .hover(|s| s.bg(hex(pal::SURFACE_4)).text_color(hex(pal::INK)))
        .child("×")
        .on_click(|_, _, cx| save::close(cx));
    let small = |t: &str| div().text_size(u(fs::SM)).text_color(hex(pal::MUTED)).child(t.to_string());
    let mut body = Row::new(div().flex().flex_col().gap(u(6.)).py(u(12.)).pr(u(14.)).pl(u(16.))).child(head, None);
    match &note {
        Note::Busy { now, part, .. } => {
            let bar = div().h_full().rounded(u(3.)).bg(hex(pal::H_INPUT)).w(relative(part.clamp(0.02, 1.)));
            let stop = button("saved-stop", "やめる", false).on_click(|_, _, cx| save::close(cx));
            let foot = Row::new(div().flex().items_center().justify_between().gap(u(10.))).child(small(now), None);
            body = body
                .child(div().h(u(6.)).rounded(u(3.)).bg(hex(pal::SURFACE_4)).child(bar), None)
                .child(foot.child(stop, Some("saved-stop".into())).done(), None);
        }
        Note::Done { why, path, msg, .. } => {
            if !why.is_empty() {
                body = body.child(div().child(why.clone()), None);
            }
            // 名前は題に出ているので、場所はフォルダだけ（写すのは全文）
            let dir = path.parent().unwrap_or(path).display().to_string();
            let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            // 終わりの時刻と拡張子まで読めるように、長い名前は折り返す
            let name = div().child(name).text_size(u(13.)).font_weight(FontWeight::BOLD);
            let path = path.display().to_string();
            let place = div()
                .flex()
                .gap(u(8.))
                .rounded(u(5.))
                .bg(hex(pal::SURFACE_4))
                .px(u(7.))
                .py(u(3.))
                .font_family(crate::theme::mono_font())
                .text_size(u(12.5))
                .child(small("置いた場所").flex_none().font_family(crate::theme::ui_font()))
                .child(div().min_w_0().child(dir));
            let to = path.clone();
            let open = button("saved-reveal", "フォルダを開く", true).on_click(move |_, _, cx| reveal(to.clone(), cx));
            let copy = button("saved-copy", "パスをコピー", false).on_click(move |_, _, cx| {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(path.clone()));
                save::tell(cx, "✓ コピーしました");
            });
            let acts = Row::new(div().flex().items_center().gap(u(6.)).mt(u(2.)))
                .child(open, Some("saved-reveal".into()))
                .child(copy, Some("saved-copy".into()))
                .child(small(msg).text_color(hex(if msg.starts_with('✓') { pal::OK } else { pal::DANGER })), None);
            body = body.child(name, None).child(place, None).child(acts.done(), None);
        }
        Note::Fail { words, .. } => body = body.child(div().child(words.clone()), None),
        Note::Read { words, undo, .. } => {
            if !words.is_empty() {
                body = body.child(div().child(words.clone()), None);
            }
            if *undo {
                let b = button("saved-undo", "元に戻す", false).on_click(|_, _, cx| save::undo(cx));
                body = body.child(Row::new(div().flex().mt(u(2.))).child(b, Some("saved-undo".into())).done(), None);
            }
        }
    }
    let aside = save::aside(cx).to_string();
    let hue =
        [('✓', pal::OK), ('⚠', pal::WARN_INK), ('…', pal::H_META)].iter().find(|(c, _)| aside.starts_with(*c)).map_or(pal::DANGER, |h| h.1);
    if !aside.is_empty() {
        body = body.child(div().text_color(hex(hue)).child(aside), None);
    }
    // 途中は「やめる」だけ（× と 2 つ並べると、閉じるだけなのか止まるのか迷う）
    let busy = matches!(note, Note::Busy { .. });
    // Row は子の番号で置き場を控えるので、× は別の Row に
    let inner = Row::new(div().relative().ml(u(4.))).child(body.done(), None);
    let inner = if busy { inner } else { inner.child(close, Some("saved-x".into())) };
    let shadow = BoxShadow { offset: gpui::point(u(0.), u(14.)), blur_radius: u(36.), ..crate::widgets::shadow_sm()[0].clone() };
    // 左の 4px が知らせの種類の帯
    let edge = div().absolute().left(u(5.)).top(u(11.)).bottom(u(11.)).w(u(4.)).rounded(u(2.)).bg(hex(edge));
    let card = div()
        .w(u(W))
        .occlude()
        .relative()
        .bg(hex(pal::SURFACE))
        .border_1()
        .border_color(hex(pal::LINE))
        .rounded(u(10.))
        .shadow(vec![BoxShadow { color: alpha(0x142837, 0.22), ..shadow }])
        .text_size(u(12.5))
        .text_color(hex(pal::INK))
        .child(edge)
        .child(inner.done());
    let at = div().absolute();
    let at = match side {
        Side::Drill => at.left(u(DRILL_LEFT)).bottom(u(DRILL_FOOT)),
        Side::Panel(left, foot) => at.left(px(left) + u(16.)).bottom(px(foot) + u(PANEL_FOOT)),
        Side::Above(foot) => at.right(u(24.)).bottom(px(foot) + u(12.)),
        Side::Corner => at.right(u(24.)).bottom(u(24.)),
    };
    // 後から開いた面（右クリックの面・選びの並び・聞く窓は 2 から）は、知らせの上に出す
    Some(deferred(at.child(card)).with_priority(1).into_any_element())
}

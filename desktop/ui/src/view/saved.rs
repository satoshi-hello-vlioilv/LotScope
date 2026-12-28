//! 書き出しの知らせ（右下に浮かぶ。版 3.212.0）: 途中の様子・置いた場所・失敗。閉じるまで残る（今の画面の shared.js の saved）。

use crate::api::api;
use crate::probe::Row;
use crate::save::{self, Note};
use crate::theme::{fs, pal, u};
use crate::widgets::{alpha, hex, line, path_icon};
use gpui::prelude::*;
use gpui::{deferred, div, relative, AnyElement, App, BoxShadow, Div, FontWeight, SharedString, Stateful};
use serde_json::json;

const W: f32 = 440.;

/// 下向きの矢印と受け皿（書き出す）
const DOWN: &str = "M10 2.5V12.5M6.3 8.8L10 12.5L13.7 8.8M3.8 15.6H16.2";

/// 「Excel に出力」の見た目（一覧でも明細でも同じ形・同じ色）。off なら押せない形（地を灰色にして、隣の押せるボタンと見分ける）。
pub fn excel_look<D: Styled + ParentElement + InteractiveElement>(d: D, off: bool) -> D {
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
        .child(line("Excel に出力"));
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

/// 窓の下に浮かべる知らせ（無ければ None）。右下に出す。明細の窓では右下に押したばかりのボタンの段があるので、左の表の側に出す。
pub fn over(drill: bool, cx: &App) -> Option<AnyElement> {
    let note = save::note(cx)?;
    let (edge, ink, head): (u32, u32, SharedString) = match &note {
        Note::Busy { title, .. } => (pal::H_INPUT, pal::INK, title.clone().into()),
        Note::Done { path, .. } => {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            (pal::OK, pal::OK, format!("✓ 書き出しました「{name}」").into())
        }
        Note::Fail(_) => (pal::DANGER, pal::DANGER, "✕ 書き出せませんでした".into()),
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
        Note::Done { path, msg } => {
            // 名前は題に出ているので、場所はフォルダだけ（写すのは全文）
            let dir = path.parent().unwrap_or(path).display().to_string();
            let path = path.display().to_string();
            let place = div()
                .rounded(u(5.))
                .bg(hex(pal::SURFACE_4))
                .px(u(7.))
                .py(u(3.))
                .font_family(crate::theme::mono_font())
                .text_size(u(12.5))
                .child(dir);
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
            body = body.child(small("置いた場所"), None).child(place, None).child(acts.done(), None);
        }
        Note::Fail(words) => body = body.child(div().child(words.clone()), None),
    }
    // 途中は「やめる」だけ（× と 2 つ並べると、閉じるだけなのか止まるのか迷う）
    let busy = matches!(note, Note::Busy { .. });
    // Row は子の番号で置き場を控えるので、× は別の Row に
    let inner = Row::new(div().relative().ml(u(4.)).rounded_l(u(7.)).rounded_r(u(9.)).bg(hex(pal::SURFACE))).child(body.done(), None);
    let inner = if busy { inner } else { inner.child(close, Some("saved-x".into())) };
    let shadow = BoxShadow { offset: gpui::point(u(0.), u(14.)), blur_radius: u(36.), ..crate::widgets::shadow_sm()[0].clone() };
    // 地の色が左の 4px に見えて、知らせの種類の帯になる
    let card = div()
        .w(u(W))
        .occlude()
        .bg(hex(edge))
        .border_1()
        .border_color(hex(pal::LINE))
        .rounded(u(10.))
        .shadow(vec![BoxShadow { color: alpha(0x142837, 0.22), ..shadow }])
        .text_size(u(12.5))
        .text_color(hex(pal::INK))
        .child(inner.done());
    let at = div().absolute();
    let at = if drill { at.left(u(DRILL_LEFT)).bottom(u(DRILL_FOOT)) } else { at.right(u(24.)).bottom(u(24.)) };
    Some(deferred(at.child(card)).with_priority(9).into_any_element())
}

//! 図に指を置いたときの説明の札と、指の下の物の縁（ダッシュボードのパネルと、一覧の集計表の図が使う）。
//! どの物の字かは `model::tip` が決め、指の動きは画面ごとに受ける。

use crate::model::tip::{self, Tip, Zone};
use crate::probe::Probes;
use crate::theme::{pal, u, HEADER_H};
use crate::widgets::{hex, shadow_sm, text_w};
use gpui::prelude::*;
use gpui::{div, App, FontWeight, Window};

/// 説明の札の幅の上限・指からの間・字の大きさ（1 段目・ほか）
const TIP_W: f32 = 360.;
const TIP_GAP: f32 = 14.;
/// 図の下の端の、目盛りの字と軸の名の高さ（説明の札はこれを隠さない側へ出す）
const AXIS_H: f32 = 34.;
const FS: (f32, f32) = (12.5, 12.);

/// 指が動いた後の説明（触れた物が替わっていなければ None）。(panel, name) … パネルと図の箱の名〈probe〉・(win, at) … 指の窓の座標と図の座標。
pub fn moved(
    now: &Option<Tip>,
    (panel, name): (&str, &str),
    zones: &[Zone],
    (win, at): ((f32, f32), Option<(f32, f32)>),
    cx: &App,
) -> Option<Option<Tip>> {
    let z = at.and_then(|p| tip::at(zones, p)).map(|i| &zones[i]);
    let same = match (now, z) {
        (Some(t), Some(z)) => t.chart == name && t.area == z.area && t.lines.iter().map(String::as_str).eq(z.text.split('\n')),
        (None, None) => true,
        _ => false,
    };
    if same {
        return None;
    }
    let b = cx.try_global::<Probes>().and_then(|p| p.0.get(name).copied());
    let span = b.map_or((0., f32::MAX), |b| (f32::from(b.origin.y), f32::from(b.origin.y + b.size.height) - AXIS_H));
    let lines = |z: &Zone| z.text.split('\n').map(str::to_string).collect();
    Some(z.map(|z| Tip { panel: panel.into(), win, lines: lines(z), chart: name.into(), area: z.area.clone(), span }))
}

/// 指の下の物の縁（白を挟んだ濃い線。どの形の物も同じ縁。濃い棒の上や重なった円の中でも見分けがつく）。
pub fn mark(a: &tip::Area) -> gpui::AnyElement {
    let ring = |x: f32, y: f32, w: f32, h: f32, r: f32| {
        let inner = div().size_full().border(u(1.)).border_color(hex(0xffffff)).rounded(u((r - 1.5).max(0.)));
        let d = div().absolute().left(u(x)).top(u(y)).w(u(w)).h(u(h)).border(u(1.5)).border_color(hex(pal::INK)).rounded(u(r));
        d.child(inner).into_any_element()
    };
    match a {
        tip::Area::Rect(x, y, w, h) => ring(x - 1.5, y - 1.5, w + 3., h + 3., 2.),
        tip::Area::Dot(x, y, r) => ring(x - r - 1.5, y - r - 1.5, 2. * r + 3., 2. * r + 3., r + 1.5),
        tip::Area::Line(x0, y0, x1, y1) => {
            // 線は囲まずに、同じ 2 色の実線に替える（囲むと、線のすぐ上の数と札に被る。白も名の札の来ない下・右だけ）
            let (w, h) = ((x1 - x0).abs(), (y1 - y0).abs());
            let on = |o: f32| div().absolute().left(u(x0.min(*x1) - 1.)).top(u(y0.min(*y1) - 1.)).w(u(w + o)).h(u(h + o));
            div().absolute().inset_0().child(on(3.5).bg(hex(0xffffff))).child(on(2.).bg(hex(pal::INK))).into_any_element()
        }
        tip::Area::Poly(ps) => {
            let around: Vec<_> = ps.iter().chain(ps.iter().take(2)).copied().collect();
            let line = |w: f32, c: u32| super::look::polyline(around.clone(), w, hex(c));
            div().absolute().inset_0().child(line(4., 0xffffff)).child(line(1.75, pal::INK)).into_any_element()
        }
    }
}

/// 説明の札（1 段目は太字。指の右下に出し、窓の端では内側へ寄せる。(roof, floor) は図の上の端と、目盛りの字の上の端）
pub fn card(lines: &[String], (x, y): (f32, f32), (ww, wh): (f32, f32), (roof, floor): (f32, f32), window: &Window) -> gpui::Div {
    let fs = |i: usize| if i == 0 { FS.0 } else { FS.1 };
    let wide = lines.iter().enumerate().map(|(i, t)| text_w(window, t, fs(i), i == 0)).fold(0., f32::max);
    let w = (wide + 21.).ceil().min(TIP_W);
    let rows: f32 = lines.iter().map(|t| (text_w(window, t, FS.0, false) / (TIP_W - 24.)).ceil().max(1.)).sum();
    let h = rows * 18. + 14.;
    let left = if x + TIP_GAP + w > ww - 4. { (x - TIP_GAP - w).max(4.) } else { x + TIP_GAP };
    // 札は指の右へずれているので、上下は図の中へ滑らせてよい（目盛りの字と軸の名を隠さない）。図に収まらない低さなら指の下のまま
    let slid = (y + TIP_GAP).min((floor - h).max(y - TIP_GAP - h));
    let low = if slid >= roof { slid } else { y + TIP_GAP };
    let top = if low + h > wh - 4. { (y - TIP_GAP - h).max(4.) } else { low };
    let line = |(i, t): (usize, &String)| div().text_size(u(fs(i))).when(i == 0, |d| d.font_weight(FontWeight::BOLD)).child(t.clone());
    let d = div().absolute().left(u(left)).top(u(top - HEADER_H)).w(u(w)).flex().flex_col().px(u(9.)).py(u(6.)).rounded(u(6.));
    let d = d.border_1().border_color(hex(pal::POP_LINE)).bg(hex(pal::SURFACE)).text_color(hex(pal::INK)).line_height(u(18.));
    d.shadow(shadow_sm()).children(lines.iter().enumerate().map(line))
}

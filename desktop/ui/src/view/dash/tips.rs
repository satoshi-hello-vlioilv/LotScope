//! 図に指を置いたときの説明の札（段 G2c-5b）。どの物の字かは model::tip が決め、ここは指の動きを受けて札を描く。

use super::*;
use crate::model::tip::{self, Tip, Zone};
use gpui::{MouseMoveEvent, Pixels, Point};

/// 押した後、指がこれだけ動くまで説明を出さない（指の下に来た物の説明が図を覆わない）
pub(super) const STILL: f32 = 4.;
/// 説明の札の幅の上限・指からの間・字の大きさ（1 段目・ほか）
const TIP_W: f32 = 360.;
const TIP_GAP: f32 = 14.;
/// 図の下の端の、目盛りの字と軸の名の高さ（説明の札はこれを隠さない側へ出す）
const AXIS_H: f32 = 34.;
const FS: (f32, f32) = (12.5, 12.);

impl Dashboard {
    /// 図の中の窓の座標 → 図の座標（name … 図の箱の名〈probe〉。組んでいるパネルは縮めて描く分を戻す）
    pub(super) fn in_chart(&self, id: &str, name: &str, e: Point<Pixels>, cx: &Context<Self>) -> Option<(f32, f32)> {
        let b = cx.try_global::<probe::Probes>()?.0.get(name).copied()?;
        let k = if self.input.edit.as_ref().and_then(|e| e.compose.as_ref()).is_some_and(|c| c.id == id) { self.comp_zoom } else { 1. };
        Some((f32::from(e.x - b.origin.x) / k, f32::from(e.y - b.origin.y) / k))
    }

    /// 押したばかりで、指がまだ動いていないか（動いたら忘れる）
    pub(super) fn still(&mut self, win: (f32, f32)) -> bool {
        if self.lot_still.is_some_and(|s| (s.0 - win.0).hypot(s.1 - win.1) < STILL) {
            return true;
        }
        self.lot_still = None;
        false
    }

    /// 触れた物が替わったときだけ描き直す
    fn tip_move(&mut self, id: &str, name: &str, zones: &[Zone], e: &MouseMoveEvent, cx: &mut Context<Self>) {
        let win = (f32::from(e.position.x), f32::from(e.position.y));
        if e.dragging() || self.still(win) {
            return;
        }
        let hit = self.in_chart(id, name, e.position, cx).and_then(|p| tip::at(zones, p));
        let on = |t: &Tip, z: &Zone| t.chart == name && t.area == z.area && t.lines.iter().map(String::as_str).eq(z.text.split('\n'));
        let z = hit.map(|i| &zones[i]);
        let same = match (&self.input.tip, z) {
            (Some(t), Some(z)) => on(t, z),
            (None, None) => true,
            _ => false,
        };
        if !same {
            let b = cx.try_global::<probe::Probes>().and_then(|p| p.0.get(name).copied());
            let span = b.map_or((0., f32::MAX), |b| (f32::from(b.origin.y), f32::from(b.origin.y + b.size.height) - AXIS_H));
            let lines = |z: &Zone| z.text.split('\n').map(str::to_string).collect();
            self.input.tip = z.map(|z| Tip { panel: id.into(), win, lines: lines(z), chart: name.into(), area: z.area.clone(), span });
            cx.notify();
        }
    }

    /// 図の箱に、指の動きを受ける口を付ける（押すと説明を片付ける）
    pub(super) fn tip_area(&self, d: gpui::Div, id: &str, name: &str, zones: Rc<Vec<Zone>>, cx: &mut Context<Self>) -> AnyElement {
        let (pid, key) = (id.to_string(), name.to_string());
        if cx.has_global::<probe::Probes>() {
            cx.global_mut::<probe::Probes>().3.insert(key.clone(), zones.clone());
        }
        let on = self.input.tip.as_ref().filter(|t| t.chart == name).map(|t| tip::marked(&zones, t));
        d.children(on.into_iter().flatten().map(|a| mark(&a)))
            .id(SharedString::from(name.to_string()))
            .on_mouse_move(cx.listener(move |me, e: &MouseMoveEvent, _, cx| me.tip_move(&pid, &key, &zones, e, cx)))
            // キーを押しても説明を残す（Ctrl+Shift+S で、見えているまま画像にする）
            .hover_listener_mode(gpui::HoverListenerMode::InputModalityIndependent)
            .on_hover(cx.listener(|me, on: &bool, _, cx| {
                if !on && me.input.tip.take().is_some() {
                    cx.notify();
                }
            }))
            .capture_any_mouse_down(cx.listener(|me, e: &gpui::MouseDownEvent, _, cx| {
                me.lot_still = Some((f32::from(e.position.x), f32::from(e.position.y)));
                if me.input.tip.take().is_some() {
                    cx.notify();
                }
            }))
            .into_any_element()
    }
}

/// 指の下の物の縁（白を挟んだ濃い線。どの形の物も同じ縁。濃い棒の上や重なった円の中でも見分けがつく）。
fn mark(a: &tip::Area) -> gpui::AnyElement {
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
            let line = |w: f32, c: u32| super::super::look::polyline(around.clone(), w, hex(c));
            div().absolute().inset_0().child(line(4., 0xffffff)).child(line(1.75, pal::INK)).into_any_element()
        }
    }
}

/// 説明の札（1 段目は太字。指の右下に出し、窓の端では内側へ寄せる。(roof, floor) は図の上の端と、目盛りの字の上の端）
pub(super) fn card(lines: &[String], (x, y): (f32, f32), (ww, wh): (f32, f32), (roof, floor): (f32, f32), window: &Window) -> gpui::Div {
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

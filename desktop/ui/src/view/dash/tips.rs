//! 図に指を置いたときの説明の札（段 G2c-5b）。どの物の字かは model::tip が決め、ここは指の動きを受けて札を描く。

use super::*;
use crate::model::tip::{self, Tip, Zone};
use gpui::{MouseMoveEvent, Pixels, Point};

/// 押した後、指がこれだけ動くまで説明を出さない（指の下に来た物の説明が図を覆わない）
pub(super) const STILL: f32 = 4.;
/// 説明の札の幅の上限・指からの間・字の大きさ（1 段目・ほか）
const TIP_W: f32 = 360.;
const TIP_GAP: f32 = 14.;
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
            let lines = |z: &Zone| z.text.split('\n').map(str::to_string).collect();
            self.input.tip = z.map(|z| Tip { panel: id.into(), win, lines: lines(z), chart: name.into(), area: z.area.clone() });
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
        d.children(on.into_iter().flatten().filter_map(mark))
            .id(SharedString::from(name.to_string()))
            .on_mouse_move(cx.listener(move |me, e: &MouseMoveEvent, _, cx| me.tip_move(&pid, &key, &zones, e, cx)))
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

/// 指の下の物の縁（白を挟んだ濃い線。棒の色・重なった円の中でも見分けがつく）。面は囲みが層の境と紛れるので付けない（層の名が説明に出る）
fn mark(a: &tip::Area) -> Option<gpui::Div> {
    let ring = |x: f32, y: f32, w: f32, h: f32, r: f32| {
        let inner = div().size_full().border(u(1.)).border_color(hex(0xffffff)).rounded(u((r - 1.5).max(0.)));
        div().absolute().left(u(x)).top(u(y)).w(u(w)).h(u(h)).border(u(1.5)).border_color(hex(pal::INK)).rounded(u(r)).child(inner)
    };
    match *a {
        tip::Area::Rect(x, y, w, h) => Some(ring(x - 1.5, y - 1.5, w + 3., h + 3., 2.)),
        tip::Area::Dot(x, y, r) => Some(ring(x - r - 1.5, y - r - 1.5, 2. * r + 3., 2. * r + 3., r + 1.5)),
        // 線は、同じ所に太い帯を薄く敷く
        tip::Area::Line(x0, y0, x1, y1) => {
            let (w, h) = ((x1 - x0).abs(), (y1 - y0).abs());
            let d = div().absolute().left(u(x0.min(x1) - 2.)).top(u(y0.min(y1) - 2.)).w(u(w + 4.)).h(u(h + 4.));
            Some(d.bg(crate::widgets::alpha(pal::INK, 0.22)))
        }
        tip::Area::Poly(_) => None,
    }
}

/// 説明の札（1 段目は太字。指の右下に出し、窓の端では内側へ寄せる）
pub(super) fn card(lines: &[String], (x, y): (f32, f32), (ww, wh): (f32, f32), window: &Window) -> gpui::Div {
    let fs = |i: usize| if i == 0 { FS.0 } else { FS.1 };
    let wide = lines.iter().enumerate().map(|(i, t)| text_w(window, t, fs(i), i == 0)).fold(0., f32::max);
    let w = (wide + 21.).ceil().min(TIP_W);
    let rows: f32 = lines.iter().map(|t| (text_w(window, t, FS.0, false) / (TIP_W - 24.)).ceil().max(1.)).sum();
    let h = rows * 18. + 14.;
    let left = if x + TIP_GAP + w > ww - 4. { (x - TIP_GAP - w).max(4.) } else { x + TIP_GAP };
    let top = if y + TIP_GAP + h > wh - 4. { (y - TIP_GAP - h).max(4.) } else { y + TIP_GAP };
    let line = |(i, t): (usize, &String)| div().text_size(u(fs(i))).when(i == 0, |d| d.font_weight(FontWeight::BOLD)).child(t.clone());
    let d = div().absolute().left(u(left)).top(u(top - HEADER_H)).w(u(w)).flex().flex_col().px(u(9.)).py(u(6.)).rounded(u(6.));
    let d = d.border_1().border_color(hex(pal::POP_LINE)).bg(hex(pal::SURFACE)).text_color(hex(pal::INK)).line_height(u(18.));
    d.shadow(shadow_sm()).children(lines.iter().enumerate().map(line))
}

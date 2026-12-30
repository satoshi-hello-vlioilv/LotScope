//! 図に指を置いたときの説明の札（段 G2c-5b）。どの物の字かは model::tip が決め、ここは指の動きを受けて札を描く。

use super::*;
use crate::model::tip::{self, Zone};
use crate::view::tips::{mark, moved};
use gpui::{MouseMoveEvent, Pixels, Point};

/// 押した後、指がこれだけ動くまで説明を出さない（指の下に来た物の説明が図を覆わない）
pub(super) const STILL: f32 = 4.;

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
        let at = self.in_chart(id, name, e.position, cx);
        if let Some(t) = moved(&self.input.tip, (id, name), zones, (win, at), cx) {
            self.input.tip = t;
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
        // 四角でない押せる物（ドーナツの輪など）は、図の箱が受けて明細を開く（編集のときは開かない）
        let press = zones.iter().any(|z| z.key.is_some()) && self.input.edit.is_none();
        let over =
            press && self.input.tip.as_ref().is_some_and(|t| t.chart == name && zones.iter().any(|z| z.key.is_some() && z.area == t.area));
        let d = if over { d.cursor_pointer() } else { d };
        let d = if press {
            let (pid, key, zones) = (pid.clone(), key.clone(), zones.clone());
            d.on_mouse_up(
                gpui::MouseButton::Left,
                cx.listener(move |me, e: &gpui::MouseUpEvent, w, cx| {
                    // 押したまま引いて離したときは開かない
                    if !me.still((f32::from(e.position.x), f32::from(e.position.y))) {
                        return;
                    }
                    let at = me.in_chart(&pid, &key, e.position, cx);
                    let z = at.and_then(|p| tip::at(&zones, p)).map(|i| &zones[i]);
                    if let Some(dr) = z.and_then(|z| crate::view::panel::zone_dr(&key, z)) {
                        me.open_drill(&pid, &dr, w, cx);
                    }
                }),
            )
        } else {
            d
        };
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

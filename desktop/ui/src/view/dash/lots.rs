//! ロットの流れのパネルで押した物・触れた物・探す欄（段 G2c-4h-2）。

use super::*;
use crate::model::lotflow::face::{self, Which};
use crate::model::lotflow::hit::{At, Hits};
use crate::model::lotflow::pick::{Hover, Press};
use crate::model::lotflow::{Act, Range};
use gpui::{MouseMoveEvent, Pixels, Point};

/// 押した後、指がこれだけ動くまで説明を出さない（指の下に来た物の説明が図を覆わない）
const STILL: f32 = 4.;
/// 説明の札の幅の上限・指からの間
const TIP_W: f32 = 360.;
const TIP_GAP: f32 = 14.;

/// 図の置き場の読み方: 目盛りの帯の高さ・縦に送る図か
#[derive(Clone, Debug)]
pub struct Area {
    pub hits: Rc<Hits>,
    pub ax: f32,
    pub scrolls: bool,
    pub range: Range,
}

/// なぞっている所（パネル・図の x の始めと今）
#[derive(Clone, Debug)]
pub struct Sweep {
    panel: String,
    x: (f32, f32),
}

/// なぞったとみなす長さ（これより短ければ押しただけ）
const SWEEP_MIN: f32 = 6.;

impl PartialEq for Area {
    fn eq(&self, o: &Self) -> bool {
        Rc::ptr_eq(&self.hits, &o.hits) && self.range == o.range
    }
}

impl Dashboard {
    /// 開いている組みのパネル 1 つ
    fn lot_panel(&self, id: &str) -> Option<Value> {
        self.panels().into_iter().find(|p| p["id"] == id)
    }

    /// 見え方を替える（この画面のあいだだけ）
    pub(super) fn lot_act(&mut self, id: &str, a: Act, cx: &mut Context<Self>) {
        let Some(p) = self.lot_panel(id) else { return };
        self.input.lots.entry(id.to_string()).or_default().act(&p, a);
        self.input.lot_hot = None;
        cx.notify();
    }

    /// 選ぶ・外す（どのロットの流れのパネルにも映る）
    pub(in crate::view) fn lot_press(&mut self, id: &str, at: Press, cx: &mut Context<Self>) {
        let Some(Ok(d)) = self.input.answers.get(id) else { return };
        let had = self.input.pick.focus.clone();
        self.input.pick.press(d, at);
        self.input.lot_hot = None;
        // 別のロットの表は上から
        if had != self.input.pick.focus {
            self.lot_scroll.values().for_each(|s| s.1.set_offset(Default::default()));
        }
        cx.notify();
    }

    /// 下の段の口（描いた数・畳んだ札・色）を押した: 面を開く・同じ口なら閉じる
    pub(super) fn lot_face(&mut self, id: &str, which: Which, window: &mut Window, cx: &mut Context<Self>) {
        let next = Some((id.to_string(), which));
        if self.input.pop == Some(Kind::Lots) && self.input.lot_face == next {
            return self.close_pop(cx);
        }
        self.pop_at = cx.try_global::<probe::Probes>().and_then(|x| x.0.get(&format!("{}={id}", which.probe())).copied());
        self.input.pop = Some(Kind::Lots);
        self.input.lot_face = next;
        self.input.menu = None;
        self.input.lot_hot = None;
        self.input.confirm.clear();
        window.focus(&self.focus, cx);
        cx.notify();
        // 色分けできる列は、読む物（元・設備・計算列）ごとに 1 回だけ読む
        let Some(ask) = self.lot_panel(id).filter(|_| which == Which::Color).map(|p| crate::model::dfilter::fields_ask(&p)) else { return };
        let key = ask.to_string();
        if self.input.lot_cols.contains_key(&key) {
            return;
        }
        let keys = self.lot_panel(id).map(|p| p["ops"]["keys"].clone()).unwrap_or_default();
        let task = api(cx).send(cx, "POST", "/api/dashboard/fields", String::new(), ask);
        cx.spawn(async move |this, cx| {
            let cols = task.await.map(|d| crate::model::opstab::few_cols(&d["fields"], &keys)).unwrap_or_default();
            this.update(cx, |me, cx| {
                me.input.lot_cols.insert(key, cols);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 開いている面を閉じて、開いていたパネルと種類を返す
    pub(in crate::view) fn lot_face_close(&mut self, cx: &mut Context<Self>) -> Option<(String, Which)> {
        let was = self.input.lot_face.take();
        self.close_pop(cx);
        was
    }

    /// 色分けを替える（この PC の見え方。組みの色と同じ物を選ぶと、覚えを消して組みの色に戻る）
    pub(in crate::view) fn lot_color(&mut self, id: &str, to: &str, cx: &mut Context<Self>) {
        let Some(p) = self.lot_panel(id) else { return };
        let (did, memo, _, _) = self.here();
        let mut mine = memo["lcolor"][did.as_str()].as_object().cloned().unwrap_or_default();
        match face::memo(&p, to) {
            Some(v) => mine.insert(id.to_string(), v),
            None => mine.remove(id),
        };
        self.remember(slice::put(&memo, "lcolor", &did, (!mine.is_empty()).then_some(Value::Object(mine))), cx);
    }

    /// 色分けに使う区分の列を式で作る（組む所を開いて、計算列を作る面も開く）
    pub(in crate::view) fn lot_calc(&mut self, id: &str, cx: &mut Context<Self>) {
        self.edit_panel(id, cx);
        if let Some(c) = self.de() {
            c.pending_calc = true;
        }
        cx.notify();
    }

    /// 表の下へ送る
    pub(super) fn lot_steps_end(&mut self, id: &str, cx: &mut Context<Self>) {
        self.lot_scroll.entry(id.to_string()).or_default().1.scroll_to_bottom();
        cx.notify();
    }

    /// 窓の座標 → 図の座標と、留めた目盛りの帯の上か
    fn lot_at(&self, id: &str, a: &Area, e: Point<Pixels>, cx: &Context<Self>) -> Option<(f32, f32, bool)> {
        let b = cx.try_global::<probe::Probes>()?.0.get(&format!("lg-area={id}")).copied()?;
        let k = if self.input.edit.as_ref().and_then(|e| e.compose.as_ref()).is_some_and(|c| c.id == id) { self.comp_zoom } else { 1. };
        let (x, y) = (f32::from(e.x - b.origin.x) / k, f32::from(e.y - b.origin.y) / k);
        let band = a.scrolls && y < a.ax;
        let top = if a.scrolls && !band { self.lot_scroll.get(id).map_or(0., |s| -f32::from(s.0.offset().y) / k) } else { 0. };
        Some((x, y + top, band))
    }

    fn lot_hit(&self, id: &str, a: &Area, e: Point<Pixels>, cx: &Context<Self>) -> Option<At> {
        let (x, y, band) = self.lot_at(id, a, e, cx)?;
        a.hits.at((x, y), band)
    }

    /// 目盛りの帯の上なら、図の x
    fn lot_axis(&self, id: &str, a: &Area, e: Point<Pixels>, cx: &Context<Self>) -> Option<f32> {
        let (x, y, band) = self.lot_at(id, a, e, cx)?;
        ((band || !a.scrolls && y < a.ax) && y >= 0. && x >= a.range.x.0 && x <= a.range.x.1).then_some(x)
    }

    /// なぞっている間（窓のどこでも）と、放した所。放したらその範囲に拡大する
    fn lot_sweep(&mut self, a: &Area, e: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(id) = self.lot_sweep.as_ref().map(|s| s.panel.clone()) else { return };
        let Some((x, ..)) = self.lot_at(&id, a, e, cx) else { return };
        if let Some(s) = self.lot_sweep.as_mut() {
            s.x.1 = x.clamp(a.range.x.0, a.range.x.1);
        }
        cx.notify();
    }

    fn lot_swept(&mut self, a: &Area, cx: &mut Context<Self>) {
        let Some(s) = self.lot_sweep.take() else { return };
        if (s.x.0 - s.x.1).abs() >= SWEEP_MIN {
            self.lot_dragged = true;
            self.lot_act(&s.panel, a.range.zoom_to(s.x.0, s.x.1), cx);
        }
        cx.notify();
    }

    /// 触れた物が替わったときだけ描き直す
    fn lot_move(&mut self, id: &str, a: &Area, e: &MouseMoveEvent, cx: &mut Context<Self>) {
        let win = (f32::from(e.position.x), f32::from(e.position.y));
        if e.dragging() || self.lot_still.is_some_and(|s| (s.0 - win.0).hypot(s.1 - win.1) < STILL) {
            return;
        }
        self.lot_still = None;
        let old = self.input.lot_hot.as_ref().filter(|h| h.panel == id).and_then(|h| a.hits.at((h.at.0, h.at.1), h.at.2));
        let new = self.lot_hit(id, a, e.position, cx);
        if old != new {
            let at = self.lot_at(id, a, e.position, cx).filter(|_| new.is_some());
            self.input.lot_hot = at.map(|at| Hover { panel: id.into(), at, win });
            cx.notify();
        }
    }

    pub(super) fn lot_leave(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.input.lot_hot.as_ref().is_some_and(|h| h.panel == id) {
            self.input.lot_hot = None;
            cx.notify();
        }
    }

    /// 図の押下・指の動き・キーを受ける所
    pub(super) fn lot_area(&self, d: gpui::Stateful<gpui::Div>, id: &str, a: Area, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let (p1, p2, p3, p4) = (id.to_string(), id.to_string(), id.to_string(), id.to_string());
        let (a1, a2, a4) = (a.clone(), a.clone(), a);
        let editing = self.input.edit.is_some();
        let focus = self.lot_focus.get(id).filter(|_| !editing).cloned();
        let f2 = focus.clone();
        let (p5, p6, a3) = (id.to_string(), id.to_string(), a2.clone());
        let sweep = self.lot_sweep.as_ref().filter(|s| s.panel == id).map(|s| {
            let (x0, x1) = (s.x.0.min(s.x.1), s.x.0.max(s.x.1));
            let (me, me2, a4, a5) = (cx.entity(), cx.entity(), a2.clone(), a2.clone());
            let listen = crate::view::dnd::listen(
                move |x, y, down, _, cx| {
                    me.update(cx, |me, cx| if down { me.lot_sweep(&a4, gpui::point(px(x), px(y)), cx) } else { me.lot_swept(&a4, cx) })
                },
                move |_, cx| me2.update(cx, |me, cx| me.lot_swept(&a5, cx)),
            );
            let (edge, ring) = (hex(pal::EDIT_FOCUS), crate::widgets::alpha(pal::EDIT_FOCUS, 0.22));
            let band = div().absolute().top_0().bottom_0().left(u(x0)).w(u(x1 - x0)).bg(ring).border_1().border_color(edge);
            div().absolute().inset_0().child(band).child(listen)
        });
        let d = d.children(sweep).on_scroll(cx.listener(move |me, e: &gpui::ScrollEvent, w, cx| {
            // 目盛りの帯か、縦に送らない図の上（縦に送る図の上は、送るのに使う）
            let y = f32::from(e.delta.pixel_delta(w.line_height()).y);
            let at = me.lot_at(&p6, &a3, e.position, cx).filter(|q| q.0 >= a3.range.x.0 && q.0 <= a3.range.x.1);
            let Some((x, ..)) = at.filter(|q| y != 0. && (q.2 || !a3.scrolls)) else { return };
            me.lot_act(&p6, a3.range.zoom_by(x, y > 0.), cx);
            cx.stop_propagation();
        }));
        d.when_some(focus, |d, f| d.track_focus(&f))
            .on_mouse_move(cx.listener(move |me, e: &MouseMoveEvent, _, cx| me.lot_move(&p1, &a1, e, cx)))
            .on_hover(cx.listener(move |me, on: &bool, _, cx| {
                if !on {
                    me.lot_leave(&p2, cx);
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |me, e: &gpui::MouseDownEvent, w, cx| {
                    me.lot_still = Some((f32::from(e.position.x), f32::from(e.position.y)));
                    if let Some(f) = &f2 {
                        w.focus(f, cx);
                    }
                    me.input.lot_hot = None;
                    me.lot_dragged = false;
                    if let Some(x) = me.lot_axis(&p5, &a4, e.position, cx) {
                        if e.click_count == 2 {
                            me.lot_act(&p5, Act::Zoom(None), cx);
                        } else {
                            me.lot_sweep = Some(Sweep { panel: p5.clone(), x: (x, x) });
                            // 編集のときのパネルを動かす操作に渡さない
                            cx.stop_propagation();
                        }
                    }
                    cx.notify();
                }),
            )
            .on_click(cx.listener(move |me, e: &gpui::ClickEvent, _, cx| {
                // なぞって拡大した後の離しは、選びにしない
                if std::mem::take(&mut me.lot_dragged) {
                    return;
                }
                let hit = me.lot_hit(&p3, &a2, e.position(), cx);
                match hit.map(|h| a2.hits.press(h)) {
                    Some(Some(at)) => me.lot_press(&p3, at, cx),
                    // 図の空いた所（目盛りの帯を除く）を押すと、選んだロットを外す
                    None if !me.input.pick.keys.is_empty()
                        && me.lot_at(&p3, &a2, e.position(), cx).is_some_and(|q| !q.2 && q.1 > a2.ax) =>
                    {
                        me.lot_press(&p3, Press::Clear, cx)
                    }
                    _ => {}
                }
            }))
            .on_key_down(cx.listener(move |me, e: &gpui::KeyDownEvent, _, cx| {
                let by = match e.keystroke.key.as_str() {
                    "escape" if !me.input.pick.keys.is_empty() => {
                        me.lot_press(&p4, Press::Clear, cx);
                        return cx.stop_propagation();
                    }
                    "down" => 1,
                    "up" => -1,
                    _ => return,
                };
                if let Some(k) = me.lot_drawn.get(&p4).and_then(|a| a.next(&me.input.pick.focus, by)) {
                    me.lot_press(&p4, Press::One(k), cx);
                    cx.stop_propagation();
                }
            }))
    }

    /// 探す欄（パネルごと）。描く前に、選びと欄の字をそろえる
    pub(super) fn lot_fields(&mut self, ids: &[String], window: &mut Window, cx: &mut Context<Self>) {
        self.lot_find.retain(|id, _| ids.contains(id));
        self.lot_focus.retain(|id, _| ids.contains(id));
        for id in ids {
            self.lot_focus.entry(id.clone()).or_insert_with(|| cx.focus_handle());
            let find = self.input.pick.find.clone();
            if !self.lot_find.contains_key(id) {
                let st = cx.new(|cx| InputState::new(window, cx).placeholder("キーで探す").default_value(find.clone()));
                let pid = id.clone();
                let sub = cx.subscribe_in(&st, window, move |me, st, ev: &InputEvent, _, cx| match ev {
                    InputEvent::PressEnter { .. } => {
                        let q = st.read(cx).value().to_string();
                        if let Some(Ok(d)) = me.input.answers.get(&pid) {
                            me.input.pick.find(d, &q);
                        }
                        cx.notify();
                    }
                    InputEvent::Focus | InputEvent::Blur => cx.notify(),
                    InputEvent::Change => {}
                });
                self.lot_find.insert(id.clone(), (st, find, sub));
                continue;
            }
            let Some((st, had, _)) = self.lot_find.get_mut(id) else { continue };
            // 選び（ほかのパネル・図の押下）で探した字が替わったときだけ、欄に入れる（打っている途中の字は消さない）
            if *had != find {
                *had = find.clone();
                if st.read(cx).value() != find {
                    st.update(cx, |s, cx| s.set_value(find, window, cx));
                }
            }
        }
    }

    pub(super) fn lot_find_box(&self, id: &str, w: f32, miss: bool, window: &Window, cx: &mut Context<Self>) -> gpui::Div {
        let Some((st, ..)) = self.lot_find.get(id) else { return div() };
        let on = gpui::Focusable::focus_handle(st.read(cx), cx).is_focused(window);
        let d = crate::widgets::edit_field(st, 24., 12., on, false).w(u(w)).px(u(6.)).rounded(u(4.));
        // 入った印の輪は、パネルの左の端で欠けて右だけに残るので、枠を太くして代える
        let d = d.shadow(vec![]).when(on, |d| d.border_2());
        let d = if miss {
            d.bg(hex(pal::DANGER_BG)).border_color(hex(pal::DANGER))
        } else {
            d.bg(hex(pal::SURFACE)).when(!on, |d| d.border_color(hex(pal::LINE)))
        };
        let pid = id.to_string();
        // 編集のとき、欄の押下をパネルの見出し（引いて動かす・焦点を取る）に渡さない
        let d = d.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
        // Enter は探すだけ（編集のときの「選んだパネルを組む」に渡さない）
        let d = d.on_key_down(|e: &gpui::KeyDownEvent, _, cx| {
            if e.keystroke.key == "enter" {
                cx.stop_propagation();
            }
        });
        d.capture_key_down(cx.listener(move |me, e: &gpui::KeyDownEvent, _, cx| {
            if e.keystroke.key == "escape" && !me.input.pick.keys.is_empty() {
                me.lot_press(&pid, Press::Clear, cx);
                cx.stop_propagation();
            }
        }))
    }

    /// 触れた物の説明の札（窓の端では内側へ寄せる）
    pub(super) fn lot_tip(&self, vm: &screen::Dash, (ww, wh): (f32, f32), window: &Window) -> Option<gpui::Div> {
        let hot = self.input.lot_hot.as_ref()?;
        let p = vm.panels.iter().find(|p| p.id == hot.panel)?;
        let screen::Body::Lots(f) = &p.body else { return None };
        if f.tip.is_empty() {
            return None;
        }
        let wide = f.tip.iter().enumerate().map(|(i, t)| text_w(window, t, if i == 0 { 12.5 } else { 12. }, i == 0)).fold(0., f32::max);
        let w = (wide + 21.).ceil().min(TIP_W);
        let rows: f32 = f.tip.iter().map(|t| (text_w(window, t, 12.5, false) / (TIP_W - 24.)).ceil().max(1.)).sum();
        let h = rows * 18. + 14.;
        let (x, y) = hot.win;
        let left = if x + TIP_GAP + w > ww - 4. { (x - TIP_GAP - w).max(4.) } else { x + TIP_GAP };
        let top = if y + TIP_GAP + h > wh - 4. { (y - TIP_GAP - h).max(4.) } else { y + TIP_GAP };
        let line = |(i, t): (usize, &String)| {
            div().text_size(u(if i == 0 { 12.5 } else { 12. })).when(i == 0, |d| d.font_weight(FontWeight::BOLD)).child(t.clone())
        };
        let d = div().absolute().left(u(left)).top(u(top - HEADER_H)).w(u(w)).flex().flex_col().px(u(9.)).py(u(6.)).rounded(u(6.));
        let d = d.border_1().border_color(hex(pal::POP_LINE)).bg(hex(pal::SURFACE)).text_color(hex(pal::INK)).line_height(u(18.));
        Some(d.shadow(shadow_sm()).children(f.tip.iter().enumerate().map(line)))
    }
}

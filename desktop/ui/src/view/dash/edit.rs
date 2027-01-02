//! 編集のモード（段 G2c-1。今の画面の dashboard.js の S.edit の枝）: 道具の 2 段・パネルの道具（組む・複製・消す・⋯）・見出しで動かす・
//! 四隅で大きさ・空いたマスで足す・元に戻す（Ctrl+Z）・並べ方と段・保存・名前を付けて保存・やめる（変えた所を捨てるかの確かめ）。
//! 置き場の決まり（重なり・空き・大きさ・並べ方）は model::edit が持ち、ここは押した物を操作につなぎ、描く。
//! 組む所（パネルの中身を組む面）は段 G2c-2 で移す。それまでは「組む」を押すとパネルを選び、そう知らせる。

use super::{Dashboard, PopAct};
use crate::model::boards;
use crate::model::edit::{self as me, Add, Bar, Edit, Limits};
use crate::model::grid::{self, Rect};
use crate::model::pop::Kind;
use crate::model::screen::{self, EditVm};
use crate::probe::{self, Row};
use crate::theme::{fs, head_h, pal, u};
use crate::view::leave::Draft;
use crate::widgets::{hex, icon, line, select_list, select_opt, Icon};
use gpui::prelude::*;
use gpui::{anchored, deferred, div, px, AnyElement, Context, Div, FontWeight, KeyDownEvent, SharedString, Window};
use serde_json::{json, Value};

type Cx<'a> = Context<'a, Dashboard>;

/// 道具の段の押せる物（編集のとき）。
#[derive(Clone, Debug, PartialEq)]
pub enum EdAct {
    Leave,
    Stay,
    Discard,
    Add,
    Flow(bool),
    RowsOpen,
    Rows(i64),
    Undo,
    Save,
    SaveAs,
}

/// 引き始めた所（窓の座標）と、升の大きさ（升＋間）。
#[derive(Clone, Copy, Debug)]
pub struct DragAt {
    pub x0: f32,
    pub y0: f32,
    pub cw: f32,
    pub ch: f32,
}

impl Dashboard {
    fn lim(&self) -> Limits {
        Limits::of(self.input.list.as_ref().unwrap_or(&Value::Null))
    }

    /// 編集に入る（今の画面の data-db-editmode・editing()。明細は閉じる）。入ったら true（もう入っていれば false）。
    pub(super) fn edit_on(&mut self, cx: &mut Cx) -> bool {
        if self.input.edit.is_some() {
            return false;
        }
        let (cur, _) = screen::current(&self.input);
        let Some(cur) = cur else { return false };
        let mut e = Edit::begin(&cur["body"], self.lim());
        // 右クリックのメニューから入ったら、押したパネルを選んだ形で始まる（どのパネルへの操作かを見失わない）
        e.sel = std::mem::take(&mut self.touched);
        self.input.edit = Some(e);
        self.input.drill = None;
        self.input.menu = None;
        self.rows_open = false;
        cx.notify();
        true
    }

    /// 道具の段の「編集」・右クリックの「編集に入る」。
    pub(super) fn edit_enter(&mut self, cx: &mut Cx) {
        if self.edit_on(cx) {
            let hint = self.input.edit.as_ref().map(me::hint).unwrap_or_default();
            self.say(&hint, cx);
        }
    }

    /// 空から作る（今の画面の startBlank）。
    pub(super) fn edit_blank(&mut self, cx: &mut Cx) {
        self.input.edit = Some(Edit::blank(self.lim()));
        self.input.drill = None;
        self.say("「＋ パネル」か、空いたマスを押してパネルを足します", cx);
        self.refresh(false, cx);
    }

    /// 組みを替えた後（今の画面の commit の後半: 描き直し・組みが変わったパネルだけ引き直す・知らせ）。
    pub(super) fn edit_after(&mut self, msg: Option<&str>, cx: &mut Cx) {
        self.refresh(false, cx);
        if let Some(m) = msg.filter(|m| !m.is_empty()) {
            self.say(m, cx);
        }
        cx.notify();
    }

    /// パネルを足す（道具の「＋ パネル」・空いたマス・右クリックの「パネルを足す」）。
    pub(super) fn edit_add(&mut self, at: Add, cx: &mut Cx) {
        self.edit_on(cx);
        let src = self
            .input
            .sources
            .as_ref()
            .and_then(|s| s["items"].as_array().and_then(|a| a.iter().find(|x| slice_truthy(&x["place"]))).map(|x| x["key"].clone()))
            .and_then(|k| k.as_str().map(str::to_string))
            .unwrap_or_else(|| "work".into());
        let Some(e) = self.input.edit.as_mut() else { return };
        // 足したら、そのパネルの組む所を開く（今の画面の addPanel の openEditor(p.id, true)。やめると足したのを取り消す）
        match e.add(at, &src) {
            Ok(id) => self.de_open(&id, true, cx),
            Err(m) => self.say(&m, cx),
        }
    }

    pub(super) fn edit_dup(&mut self, id: &str, cx: &mut Cx) {
        self.edit_on(cx);
        let Some(e) = self.input.edit.as_mut() else { return };
        match e.duplicate(id) {
            Ok(_) => self.edit_after(Some("複製しました"), cx),
            Err(m) if !m.is_empty() => self.say(&m, cx),
            Err(_) => {}
        }
    }

    /// 消す（1 回目はもう一度押すと消える印・2 回目で消す。now は右クリックの「このパネルを消す」: 印を付けてすぐ消す）。
    pub(super) fn edit_del(&mut self, id: &str, now: bool, cx: &mut Cx) {
        self.edit_on(cx);
        let Some(e) = self.input.edit.as_mut() else { return };
        if now {
            e.confirm = format!("del:{id}");
        }
        if e.remove(id) {
            self.input.answers.remove(id);
            self.edit_after(Some("消しました（元に戻す で戻せます）"), cx);
        } else {
            cx.notify();
        }
    }

    pub(super) fn edit_undo(&mut self, cx: &mut Cx) {
        if self.input.edit.as_mut().is_some_and(Edit::undo) {
            self.edit_after(Some("元に戻しました"), cx);
        }
    }

    /// 「組む」（見ているときは編集に入る）: そのパネルの組む所を開く（今の画面の openEditor(id)）。
    pub(super) fn edit_panel(&mut self, id: &str, cx: &mut Cx) {
        self.de_open(id, false, cx);
    }

    /// 保存していない下書き（画面の枠が、閉じる・開き直す前に聞く）。組む所で直している途中の物も数える。
    pub fn drafts(&self) -> Vec<Draft> {
        let Some(e) = self.input.edit.as_ref().filter(|e| e.layout != e.saved && !(e.blank && e.panels().is_empty())) else {
            return Vec::new();
        };
        let cur = screen::current(&self.input).0;
        if e.blank {
            // 置く名前がまだ無いので、ここからは保存できない（名前を付けて保存は、ダッシュボードで）
            return vec![Draft { name: "新しいダッシュボード".into(), can: false, busy: false }];
        }
        let name = format!("ダッシュボード「{}」の並び・パネル", cur.and_then(|x| x["name"].as_str()).unwrap_or(""));
        vec![Draft { name, can: me::can_save(cur, &self.list()), busy: self.saving }]
    }

    /// 下書きを保存する（答えは drafts の busy が消えてから）。
    pub fn keep_drafts(&mut self, cx: &mut Cx) {
        if let Some(e) = self.input.edit.as_mut() {
            e.compose_put();
            e.compose_apply();
            self.edit_save(cx);
        }
    }

    /// 下書きを捨てて、保存した並びへ戻す。
    pub fn drop_drafts(&mut self, cx: &mut Cx) {
        let Some(e) = self.input.edit.take() else { return };
        self.input.answers.clear();
        self.keys.clear();
        if e.blank {
            self.refresh(true, cx);
        } else {
            let id = screen::current(&self.input).0.map(crate::model::dash::id_of).unwrap_or_default();
            self.open(&id, cx);
        }
    }

    /// 道具の段の押せる物。
    pub(super) fn ed_act(&mut self, a: EdAct, window: &mut Window, cx: &mut Cx) {
        let open_rows = a == EdAct::RowsOpen && !self.rows_open;
        self.rows_open = false;
        let Some(e) = self.input.edit.as_mut() else { return };
        match a {
            EdAct::Leave if e.dirty() => {
                e.confirm = "leave".into();
                cx.notify();
            }
            EdAct::Leave => {
                self.input.edit = None;
                self.refresh(false, cx);
            }
            EdAct::Stay => {
                e.confirm.clear();
                cx.notify();
            }
            EdAct::Discard => self.drop_drafts(cx),
            EdAct::Add => self.edit_add(Add::Free, cx),
            EdAct::Flow(scroll) => {
                let m = e.set_flow(scroll);
                self.input.scroll = 0.;
                self.edit_after(m.as_deref(), cx);
            }
            EdAct::RowsOpen => {
                self.rows_open = open_rows;
                cx.notify();
            }
            EdAct::Rows(n) => {
                let m = e.set_rows(n);
                self.edit_after(m.as_deref(), cx);
            }
            EdAct::Undo => self.edit_undo(cx),
            EdAct::Save => self.edit_save(cx),
            EdAct::SaveAs => self.toggle_pop(Kind::SaveAs, "db-saveas", window, cx),
        }
    }

    /// 組みを置き場へ書く（今の画面の writeLayout）。書けたら、開いている物をその物にし、保存した形を書き替える（サーバーが直した組みなら、それに替える）。
    fn write_layout(
        &mut self,
        method: &str,
        id: Option<String>,
        body: Value,
        done: String,
        then: impl FnOnce(&mut Self, Result<(), String>, &mut Cx) + 'static,
        cx: &mut Cx,
    ) {
        let path = match &id {
            Some(id) => format!("/api/dashboards/{id}"),
            None => "/api/dashboards".into(),
        };
        self.write(
            method,
            path,
            String::new(),
            body,
            move |me: &mut Self, r, cx| match r {
                Ok(d) => {
                    me.memo_put("id", d["id"].clone(), cx);
                    me.reload(
                        move |me, cx| {
                            if let Some(e) = me.input.edit.as_mut() {
                                if d["body"].is_object() && d["body"] != e.layout {
                                    e.layout = d["body"].clone();
                                }
                                e.saved = e.layout.clone();
                                e.blank = false;
                            }
                            me.say(&done, cx);
                            then(me, Ok(()), cx);
                            me.refresh(false, cx);
                        },
                        cx,
                    );
                }
                Err(e) => then(me, Err(e), cx),
            },
            cx,
        );
    }

    /// 保存（今の画面の save: 組み込みは入れ替える物として置く・ほかは中身だけ上書き）。
    fn edit_save(&mut self, cx: &mut Cx) {
        let list = self.list();
        let (cur, _) = screen::current(&self.input);
        let Some(it) = cur.cloned() else { return };
        let Some(layout) = self.input.edit.as_ref().map(|e| e.layout.clone()) else { return };
        if self.saving || !me::can_save(Some(&it), &list) {
            return;
        }
        self.saving = true;
        self.say("保存しています…", cx);
        let name = it["name"].as_str().unwrap_or("").to_string();
        let id = crate::model::dash::id_of(&it);
        let (method, target, body, done) = if it["builtin"].as_bool() == Some(true) {
            let mut b = layout;
            b["replaces"] = json!(id.get(2..).unwrap_or(""));
            let all = list["canEditDefault"].as_bool() == Some(true);
            (
                "POST",
                None,
                json!({"name": name, "scope": me::swap_scope(&list), "standard": id == boards::id_text(&list["standardId"]), "body": b}),
                format!(
                    "組み込みの「{name}」を直した物と入れ替えました（{}。▾ の「組み込みに戻す」で戻せます）",
                    if all { "全員" } else { "自分の一覧" }
                ),
            )
        } else {
            ("PUT", Some(id), json!({"body": layout, "base_rev": it["rev"]}), "保存しました".to_string())
        };
        self.write_layout(
            method,
            target,
            body,
            done,
            |me, r, cx| {
                me.saving = false;
                if let Err(e) = r {
                    me.say(&format!("✕ {e}"), cx);
                }
                cx.notify();
            },
            cx,
        );
        cx.notify();
    }

    /// 名前を付けて保存（今の画面の saveAs: 同じ置き場の同じ名前は上書き・ほかは新しく。負ける★は印があれば外す）。
    pub(super) fn edit_save_as(&mut self, cx: &mut Cx) {
        let name = self.input.save.name.trim().to_string();
        if name.is_empty() {
            self.input.save.err = "名前を入れてください".into();
            cx.notify();
            return;
        }
        let Some(layout) = self.input.edit.as_ref().map(|e| e.layout.clone()) else { return };
        let list = self.list();
        let v = self.input.save.clone();
        let p = boards::save_plan(&list, &name, &v.scope, v.std);
        if !p.ok {
            return;
        }
        let beaten = p.beaten.filter(|b| b["canEdit"].as_bool() == Some(true) && !v.keep_star).cloned();
        self.input.save.err = "保存しています…".into();
        let what = if p.kind == "new" { "保存しました" } else { "上書きしました" };
        let (method, target, body) = match p.row {
            Some(row) if p.kind == "over" => {
                let mut b = json!({"body": layout, "base_rev": row["rev"]});
                if v.std {
                    b["standard"] = json!(true);
                }
                ("PUT", Some(crate::model::dash::id_of(row)), b)
            }
            _ => ("POST", None, json!({"name": name, "scope": v.scope, "standard": v.std, "body": layout})),
        };
        let done = format!("「{name}」を{what}");
        self.write_layout(
            method,
            target,
            body,
            done.clone(),
            move |me, r, cx| match r {
                Err(e) => {
                    me.input.save.err = format!("✕ {e}");
                    cx.notify();
                }
                Ok(()) => {
                    if me.input.pop == Some(Kind::SaveAs) {
                        me.close_pop(cx);
                    }
                    let Some(b) = beaten else { return };
                    // ★を外すだけ（開いている物・並びは替えない）
                    let bname = b["name"].as_str().unwrap_or("").to_string();
                    me.write(
                        "PUT",
                        format!("/api/dashboards/{}", crate::model::dash::id_of(&b)),
                        String::new(),
                        json!({"standard": false, "base_rev": b["rev"]}),
                        move |me, r, cx| {
                            let msg = match &r {
                                Ok(_) => format!("{done}（「{bname}」の★を外しました）"),
                                Err(e) => format!("{done}。「{bname}」の★は外せませんでした（{e}）"),
                            };
                            me.reload(move |me, cx| me.say(&msg, cx), cx);
                        },
                        cx,
                    );
                }
            },
            cx,
        );
        cx.notify();
    }

    /// 見出し・四隅を押した（今の画面の onDown）。x・y は窓の座標、rect はパネルの置き場（窓の座標）。
    pub(super) fn edit_down(&mut self, id: &str, rect: Rect, x: f32, y: f32, cx: &mut Cx) {
        const RZ: f32 = 18.;
        let (l, r, t, b) = (x - rect.x < RZ, rect.x + rect.w - x < RZ, y - rect.y < RZ, rect.y + rect.h - y < RZ);
        let dir = match (t, b, l, r) {
            (true, _, true, _) => Some("nw"),
            (true, _, _, true) => Some("ne"),
            (_, true, true, _) => Some("sw"),
            (_, true, _, true) => Some("se"),
            _ => None,
        };
        // どこを押しても、そのパネルを選ぶ
        if let Some(e) = self.input.edit.as_mut().filter(|e| e.sel != id) {
            e.sel = id.into();
            cx.notify();
        }
        // 見出しの段（枠・上の余白 8・題の段 26）の外は、四隅でなければ引かない
        if dir.is_none() && y - rect.y > 1.5 + grid::PANEL_PAD_Y + grid::HEAD_H {
            return;
        }
        let Some((g, rows)) = self.grid else { return };
        let Some(e) = self.input.edit.as_mut() else { return };
        e.drag_start(id, dir);
        e.confirm.clear();
        let cw = (g.w - grid::GAP * (grid::COLS - 1) as f32) / grid::COLS as f32 + grid::GAP;
        let ch = (g.h - grid::GAP * (rows.max(1) - 1) as f32) / rows.max(1) as f32 + grid::GAP;
        self.drag_at = Some(DragAt { x0: x, y0: y, cw, ch });
        cx.notify();
    }

    /// 引いている（今の画面の onMove）。
    pub(super) fn edit_move(&mut self, x: f32, y: f32, cx: &mut Cx) {
        let Some(d) = self.drag_at else { return };
        self.drag_pt = (x, y);
        self.edge_scroll(cx);
        let (dx, dy) = (((x - d.x0) / d.cw).round() as i64, ((y - d.y0) / d.ch).round() as i64);
        if let Some(e) = self.input.edit.as_mut() {
            e.drag_to(dx, dy);
            cx.notify();
        }
    }

    /// 放した（今の画面の onUp）。
    pub(super) fn edit_up(&mut self, cx: &mut Cx) {
        if self.drag_at.take().is_none() {
            return;
        }
        self.edge_task = None;
        self.input.grow = 0;
        let Some(e) = self.input.edit.as_mut() else { return };
        let (moved, msg) = e.drag_end();
        if moved {
            self.edit_after(None, cx);
        } else if let Some(m) = msg {
            self.say(&m, cx);
        }
        cx.notify();
    }

    /// キー（今の画面の onKey の編集の枝）: Ctrl+Z 元に戻す・選んだパネルを 矢印 動かす／Shift＋矢印 右下の角／Alt＋Shift＋矢印 左上の角・
    /// Enter 組む・Delete 消す。受けたら true。
    /// panel … 焦点のあるパネル（空なら選んだパネル）
    pub(super) fn edit_key(&mut self, ev: &KeyDownEvent, panel: &str, cx: &mut Cx) -> bool {
        let k = &ev.keystroke;
        let Some(e) = self.input.edit.as_mut() else { return false };
        // 組んでいる間は、グリッドのキー（動かす・大きさ・組む・消す・元に戻す）を使わない（今の画面は幕がグリッドを覆う）
        if e.compose.is_some() {
            return false;
        }
        if (k.modifiers.control || k.modifiers.platform) && k.key == "z" {
            self.edit_undo(cx);
            return true;
        }
        let id = if panel.is_empty() { e.sel.clone() } else { panel.to_string() };
        let Some(p) = e.panel(&id) else { return false };
        let r = me::R::of(p);
        let step = match k.key.as_str() {
            "left" => Some((-1, 0)),
            "right" => Some((1, 0)),
            "up" => Some((0, -1)),
            "down" => Some((0, 1)),
            _ => None,
        };
        if let Some((dx, dy)) = step {
            let (shift, alt) = (k.modifiers.shift, k.modifiers.alt);
            let n = if shift && alt {
                me::sized(&r, if dx != 0 { "w" } else { "n" }, dx, dy, me::COLS, e.room_rows())
            } else if shift {
                me::R { w: r.w + dx, h: r.h + dy, ..r }
            } else {
                me::R { x: r.x + dx, y: r.y + dy, ..r }
            };
            if e.fits(&n, &id) {
                e.commit(|l| {
                    if let Some(q) = l["panels"].as_array_mut().and_then(|a| a.iter_mut().find(|q| q["id"].as_str() == Some(id.as_str()))) {
                        n.put(q);
                    }
                });
                self.edit_after(None, cx);
            } else {
                self.say(
                    if shift {
                        "それ以上は大きくできません（ほかのパネルか、グリッドの端）"
                    } else {
                        "そこへは動かせません（ほかのパネルか、グリッドの端）"
                    },
                    cx,
                );
            }
            return true;
        }
        match k.key.as_str() {
            "enter" => {
                self.edit_panel(&id, cx);
                true
            }
            "delete" => {
                self.edit_del(&id, false, cx);
                true
            }
            _ => false,
        }
    }

    /// 道具の段（2 段。今の画面の paintBar の編集の枝）。pick はダッシュボードを選ぶ札。
    pub(super) fn edit_tools(&self, b: &Bar, pick: AnyElement, cx: &mut Cx) -> Div {
        // 1 段目: 選ぶ札・編集中・知らせ・（空き）・やめる／捨てるかの確かめ
        let mut r1 = Row::new(div().flex().items_center().gap(u(8.)).h(u(34.)).min_w_0()).child(pick, None).child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .h(u(24.))
                .px(u(10.))
                .rounded(u(999.))
                .bg(hex(pal::AMBER_SOFT))
                .border_1()
                .border_color(hex(pal::AMBER_LINE))
                .text_color(hex(pal::AMBER_INK))
                .text_size(u(12.5))
                .font_weight(FontWeight::EXTRA_BOLD)
                .child("編集中"),
            None,
        );
        if let Some(m) = self.msg_now(cx) {
            r1 = r1.child(line(m.clone()).text_size(u(fs::SM)).text_color(hex(pal::H_META)), None);
        }
        r1 = r1.child(div().flex_1(), None);
        if b.armed {
            let (stay, sid) = press(crate::widgets::ghost_btn("戻る"), "db-stay", EdAct::Stay, cx);
            let (go, gid) = press(danger_btn("捨てる"), "db-discard", EdAct::Discard, cx);
            r1 = r1
                .child(
                    div()
                        .flex_none()
                        .text_size(u(12.5))
                        .font_weight(FontWeight::BOLD)
                        .text_color(hex(0x8a2a1c))
                        .child("変えた所を捨てますか"),
                    None,
                )
                .child(stay, Some(sid))
                .child(go, Some(gid));
        } else {
            let (leave, lid) = press(crate::widgets::ghost_btn(b.leave.clone()), "db-leave", EdAct::Leave, cx);
            r1 = r1.child(leave, Some(lid));
        }
        // 2 段目: ＋ パネル・並べ方・段（枚数）・スライサー ▾・効いているスライサー・元に戻す・流れの印・（空き）・状態・保存・名前を付けて保存
        let (add, aid) = press(pv_btn("＋ パネル", true), "db-add", EdAct::Add, cx);
        let mut r2 = Row::new(div().flex().items_center().gap(u(8.)).h(u(32.)).min_w_0()).child(add, Some(aid));
        let mut flow = Row::new(
            div().flex().flex_none().rounded(u(9.)).border_1().border_color(hex(pal::LINE)).bg(hex(pal::SURFACE)).overflow_hidden(),
        );
        for (scroll, word, kind) in [(false, "1 画面に収める", Icon::Fit), (true, "縦に並べる", Icon::Scroll)] {
            let on = scroll == b.scroll;
            let ink = if on { pal::ON_FILL } else { pal::INK };
            let mut d = div()
                .flex()
                .items_center()
                .gap(u(6.))
                .h(u(30.))
                .px(u(11.))
                .text_size(u(13.))
                .text_color(hex(ink))
                .child(icon(kind, 16., hex(ink)))
                .child(word);
            d = if on { d.bg(hex(pal::H_INPUT)).font_weight(FontWeight::BOLD) } else { d.hover(|s| s.bg(hex(pal::INPUT_SOFT))) };
            // 丸い枠は中の地を切らないので、端の角を合わせる
            d = if scroll { d.rounded_r(u(8.)) } else { d.rounded_l(u(8.)) };
            if scroll {
                d = d.border_l_1().border_color(hex(pal::LINE));
            }
            let name = probe::id("db-flow", Some(if scroll { "scroll" } else { "fit" }));
            let el = d
                .id(name.clone())
                .cursor_pointer()
                .on_click(cx.listener(move |me: &mut Self, _: &gpui::ClickEvent, w, cx| me.ed_act(EdAct::Flow(scroll), w, cx)));
            flow = flow.child(el, Some(name));
        }
        r2 = r2.child(flow.done(), None);
        if b.scroll {
            r2 = r2.child(
                div().flex_none().text_size(u(12.5)).font_weight(FontWeight::BOLD).text_color(hex(pal::H_META)).child(b.count.clone()),
                None,
            );
        } else {
            r2 = r2.child(self.rows_select(b, cx), None);
        }
        let off = if b.slicer_off { "スライサー OFF ▾" } else { "スライサー ▾" };
        let cfg = pv_btn(off, true)
            .id("ds-cfg")
            .cursor_pointer()
            .when(self.input.pop == Some(Kind::Cfg), |d| d.border_color(hex(pal::H_INPUT)))
            .on_click(cx.listener(|me: &mut Self, _: &gpui::ClickEvent, w, cx| me.toggle_pop(Kind::Cfg, "ds-cfg", w, cx)));
        r2 = r2.child(cfg, Some(probe::id("ds-cfg", None)));
        if !b.slice_word.is_empty() {
            let clear = div()
                .id("ds-clear")
                .flex()
                .flex_none()
                .items_center()
                .h(u(24.))
                .px(u(8.))
                .rounded(u(999.))
                .border_1()
                .border_color(hex(0xc7d5e6))
                .bg(hex(pal::INPUT_SOFT))
                .text_size(u(12.))
                .font_weight(FontWeight::BOLD)
                .text_color(hex(pal::H_INPUT))
                .cursor_pointer()
                .hover(|s| s.border_color(hex(pal::H_INPUT)))
                .on_click(cx.listener(|me: &mut Self, _: &gpui::ClickEvent, _, cx| me.slice_act(crate::model::slice::Act::Clear, cx)))
                .child(format!("スライサー {} ×", b.slice_word));
            r2 = r2.child(clear, Some(probe::id("ds-clear", None)));
        }
        let undo_ink = if b.undo { pal::INK } else { pal::MUTED };
        let undo = pv_btn("", b.undo).gap(u(5.)).text_color(hex(undo_ink)).child(icon(Icon::Undo, 14., hex(undo_ink))).child("元に戻す");
        if b.undo {
            let (u_, uid) = press(undo, "db-undo", EdAct::Undo, cx);
            r2 = r2.child(u_, Some(uid));
        } else {
            r2 = r2.child(off_btn(undo), None);
        }
        r2 = r2.child(flow_marks(b.dirty), None).child(div().flex_1().min_w(u(8.)), None);
        // 状態（変更なし・未保存の変更）
        let state = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(u(6.))
            .text_size(u(12.5))
            .text_color(hex(if b.dirty { pal::AMBER_INK } else { pal::MUTED }))
            .when(b.dirty, |d| d.font_weight(FontWeight::BOLD))
            .child(div().size(u(8.)).rounded(u(999.)).bg(hex(if b.dirty { pal::ACCENT } else { pal::OK })))
            .child(if b.dirty { "未保存の変更" } else { "変更なし" });
        r2 = r2.child(state, None);
        if b.can_save {
            let label = if self.saving { "保存しています…" } else { "保存" };
            if b.dirty && !self.saving {
                let save = crate::widgets::primary_btn(label).min_w(u(64.)).justify_center().font_weight(FontWeight::EXTRA_BOLD);
                let (s, sid) = press(save, "db-save", EdAct::Save, cx);
                r2 = r2.child(s, Some(sid));
            } else {
                r2 = r2.child(
                    crate::widgets::primary_btn_off(label)
                        // .db-tools .db-save:disabled は線の枠（1px var(--line)）と太さ 800
                        .border_color(hex(pal::LINE))
                        .min_w(u(64.))
                        .justify_center()
                        .font_weight(FontWeight::EXTRA_BOLD),
                    None,
                );
            }
        }
        let save_as = if b.can_save {
            div()
                .flex()
                .flex_none()
                .items_center()
                .h(u(28.))
                .px(u(10.))
                .rounded(u(7.))
                .text_size(u(12.5))
                .font_weight(FontWeight::SEMIBOLD)
                .border_1()
                .border_color(gpui::transparent_black())
                .text_color(hex(pal::MUTED))
                .hover(|s| s.bg(hex(pal::SURFACE_3)).underline().border_color(hex(pal::H_INPUT)).text_color(hex(pal::H_INPUT)))
                .child("名前を付けて保存…")
        } else {
            crate::widgets::primary_btn("名前を付けて保存…")
        };
        // 面を開いている間は、指を置いた形と同じ青の縁（ほかの開く札〈今の画面の .db-pick[aria-expanded]〉と同じ。名前を打つ間も開いていると分かる）
        let open = b.can_save && self.input.pop == Some(Kind::SaveAs);
        let save_as = save_as.when(open, |d| d.bg(hex(pal::SURFACE_3)).border_color(hex(pal::H_INPUT)).text_color(hex(pal::H_INPUT)));
        let (sa, said) = press(save_as, "db-saveas", EdAct::SaveAs, cx);
        r2 = r2.child(sa, Some(said));
        div().flex().flex_col().gap(u(6.)).child(r1.done()).child(r2.done())
    }

    /// 段の数の選ぶ欄（今の画面の <label>段<select data-db-rows>。下限より少ない段は選べない）。押す名前は欄が db-rows・選びが opt:db-rows|n。
    fn rows_select(&self, b: &Bar, cx: &mut Cx) -> Div {
        let open = self.rows_open;
        let sel = crate::widgets::select_box(b.rows_now.to_string(), open)
            .w(u(36.))
            .h(u(26.))
            .px(u(5.))
            .gap(u(2.))
            .rounded(u(6.))
            .text_size(u(12.5))
            .border_color(hex(if open { pal::H_XFER } else { pal::EDIT_LINE }))
            .bg(hex(pal::EDIT_FIELD))
            .id("db-rows")
            .cursor_pointer()
            .on_click(cx.listener(|me: &mut Self, _: &gpui::ClickEvent, w, cx| me.ed_act(EdAct::RowsOpen, w, cx)));
        let mut wrap =
            Row::new(div().relative().flex().flex_none().items_center().gap(u(5.)).text_size(u(12.5)).font_weight(FontWeight::BOLD))
                .child(div().text_color(hex(pal::H_META)).child("段"), None)
                .child(sel, Some(probe::id("db-rows", None)));
        if open {
            let mut rows = Row::new(div().flex().flex_col());
            for (n, off) in &b.rows {
                let id = format!("opt:db-rows|{n}");
                let o = select_opt(n.to_string(), *n == b.rows_now).min_w(u(58.));
                if *off {
                    rows = rows.child(o.opacity(0.45), None);
                } else {
                    let n = *n;
                    let el = o
                        .id(SharedString::from(id.clone()))
                        .cursor_pointer()
                        .on_click(cx.listener(move |me: &mut Self, _: &gpui::ClickEvent, w, cx| me.ed_act(EdAct::Rows(n), w, cx)));
                    rows = rows.child(el, Some(id.into()));
                }
            }
            let list = select_list()
                .id("db-rows-list")
                .max_h(u(300.))
                .overflow_y_scroll()
                .occlude()
                .on_mouse_down_out(cx.listener(|me: &mut Self, e: &gpui::MouseDownEvent, _, cx| {
                    let on_box =
                        cx.try_global::<probe::Probes>().and_then(|p| p.0.get("db-rows").copied()).is_some_and(|b| b.contains(&e.position));
                    if !on_box && me.rows_open {
                        me.rows_open = false;
                        cx.notify();
                    }
                }))
                .child(rows.done());
            wrap = wrap.child(
                div()
                    .absolute()
                    .top(u(28.))
                    .right_0()
                    .child(deferred(anchored().snap_to_window_with_margin(px(8.)).child(list)).with_priority(4)),
                None,
            );
        }
        wrap.done()
    }

    /// 空いたマスと、引いている所の影（グリッドの上。窓の座標から見出し帯の高さを引いて置く）。
    pub(super) fn edit_grid(&self, v: &EditVm, cx: &mut Cx) -> (Div, Option<Div>) {
        let mut cells = Row::new(div().absolute().top_0().left_0().size_full());
        // 右クリックのメニューが開いている間は、押したマスの色を残す（「ここにパネルを足す」の「ここ」）
        let hot = self.input.menu.as_ref().filter(|m| m.panel.is_empty()).and_then(|_| self.menu_cell());
        for (x, y, r) in &v.cells {
            let id = probe::id("db-cell", Some(&format!("{x},{y}")));
            let (x, y) = (*x, *y);
            let c = div()
                .id(id.clone())
                .absolute()
                .left(u(r.x))
                .top(u(r.y - head_h()))
                .w(u(r.w))
                .h(u(r.h))
                .rounded(u(8.))
                .border(u(1.5))
                .border_dashed()
                .border_color(hex(0xc9d4de))
                .opacity(0.75)
                .cursor_pointer()
                .when(hot == Some((x, y)), |d| d.border_color(hex(pal::H_INPUT)).bg(hex(pal::INPUT_SOFT)).opacity(1.))
                .hover(|s| s.border_color(hex(pal::H_INPUT)).bg(hex(pal::INPUT_SOFT)).opacity(1.))
                .on_click(cx.listener(move |me: &mut Self, _: &gpui::ClickEvent, _, cx| me.edit_add(Add::At(x, y), cx)));
            cells = cells.child(c, Some(id));
        }
        let ghost = v.ghost.as_ref().map(|(r, t, ok)| {
            let (line_c, ink) = if *ok { (pal::H_INPUT, pal::H_INPUT) } else { (0xc0392b, 0x8a2a1c) };
            div()
                .absolute()
                .left(u(r.x))
                .top(u(r.y - head_h()))
                .w(u(r.w))
                .h(u(r.h))
                .flex()
                .items_center()
                .justify_center()
                .rounded(u(10.))
                .border_2()
                .border_color(hex(line_c))
                .bg(if *ok { crate::widgets::alpha(pal::H_INPUT, 0.10) } else { crate::widgets::alpha(0xc0392b, 0.08) })
                .text_size(u(13.))
                .font_weight(FontWeight::EXTRA_BOLD)
                .text_color(hex(ink))
                .child(t.clone())
        });
        (cells.done(), ghost)
    }
}

/// 名前を付けて保存の面の押した物（PopAct の SaveAs・KeepStar から）。
impl Dashboard {
    pub(super) fn save_as_act(&mut self, a: &PopAct, cx: &mut Cx) {
        match a {
            PopAct::SaveAsGo => self.edit_save_as(cx),
            PopAct::KeepStar(keep) => {
                self.input.save.keep_star = *keep;
                cx.notify();
            }
            _ => {}
        }
    }
}

/// 道具の段の押せる物（名前は今の画面の data-* の印）。
fn press(d: Div, name: &str, a: EdAct, cx: &mut Cx) -> (AnyElement, SharedString) {
    let id = probe::id(name, None);
    let el = d
        .id(id.clone())
        .cursor_pointer()
        .on_click(cx.listener(move |me: &mut Dashboard, _: &gpui::ClickEvent, w, cx| me.ed_act(a.clone(), w, cx)))
        .into_any_element();
    (el, id)
}

/// 白い地の小さなボタン（.pv-btn: 高さ 28・角丸 7・字 12.5 太字・左右の余白 10。押せる〈live〉なら、指を置くと藍の枠と字）。
fn pv_btn(label: &str, live: bool) -> Div {
    let d = div()
        .flex()
        .flex_none()
        .items_center()
        .h(u(28.))
        .px(u(10.))
        .rounded(u(7.))
        .border_1()
        .border_color(hex(pal::LINE))
        .bg(hex(pal::SURFACE))
        .text_size(u(12.5))
        .font_weight(FontWeight::BOLD)
        .text_color(hex(pal::INK))
        .whitespace_nowrap()
        .when(live, |d| d.hover(|s| s.border_color(hex(pal::H_INPUT)).text_color(hex(pal::H_INPUT))));
    if label.is_empty() {
        d
    } else {
        d.child(label.to_string())
    }
}

/// 危ない操作の白い地のボタン（.pv-btn.is-danger: 字は赤。指を置くと赤い枠と濃い赤の字）。
fn danger_btn(label: &str) -> Div {
    pv_btn(label, false).text_color(hex(0xa3322a)).hover(|s| s.border_color(hex(0xc0392b)).text_color(hex(0x8a2a1c)))
}

/// 押せないボタン（.pv-btn:disabled・.btn-primary:disabled: 地を抜いて静かに。字は薄くしない。pv_btn(_, false) に当てる〈指を置いても変わらない〉）。
fn off_btn(d: Div) -> Div {
    d.bg(hex(pal::SURFACE_4)).border_color(hex(pal::LINE_SOFT)).text_color(hex(pal::MUTED)).font_weight(FontWeight::MEDIUM)
}

/// 流れの印（.db-fl: ① パネルを組んで「当てる」 → ② 保存。変えた所があると ② を橙で目立たせる）。
fn flow_marks(dirty: bool) -> Div {
    let step = |n: &str, t: &str, hot: bool| {
        div()
            .flex()
            .items_center()
            .gap(u(5.))
            .font_weight(if hot { FontWeight::EXTRA_BOLD } else { FontWeight::SEMIBOLD })
            .text_color(hex(if hot { pal::AMBER_INK } else { pal::MUTED }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(u(16.))
                    .rounded(u(999.))
                    .bg(hex(if hot { pal::ACCENT } else { 0xeef2f5 }))
                    .text_color(hex(if hot { pal::ACCENT_INK } else { pal::MUTED }))
                    .text_size(u(11.))
                    .font_weight(FontWeight::BOLD)
                    .child(n.to_string()),
            )
            .child(t.to_string())
    };
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(u(6.))
        .text_size(u(12.5))
        .text_color(hex(pal::MUTED))
        .child(step("1", "パネルを組んで「当てる」", false))
        .child("→")
        .child(step("2", "保存", dirty))
}

fn slice_truthy(v: &Value) -> bool {
    crate::model::slice::truthy(v)
}

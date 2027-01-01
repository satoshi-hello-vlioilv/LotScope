//! 実績の設備の登録（データ元「実績」の「設備」の段）: 直すこと・探し直す・並べ替え・表示・名前・表・結ぶファイル。決まりは `model::srcwork`。

use super::sources::{grip_mark, Mood};
use super::*;
use crate::model::srcwork::{self as wk, Line, Next, Tone};
use crate::view::dnd::listen;
use crate::widgets::{edit_field, ghost_btn, switch_in};
use gpui::{MouseButton, MouseDownEvent, Pixels, SharedString};
use std::cell::RefCell;
use std::rc::Rc;

const ROW: f32 = 34.;

/// その場で直している欄。
struct Cell {
    id: i64,
    field: &'static str,
    old: String,
    st: Option<Entity<InputState>>,
}

struct Lift {
    key: String,
    y0: Pixels,
    on: bool,
    /// 差し込む所（行の上の番号）
    to: Option<usize>,
}

#[derive(Default)]
pub(super) struct Work {
    pub data: Option<Value>,
    err: String,
    cell: Option<Cell>,
    lift: Option<Lift>,
    at: Option<String>,
    skips: bool,
    tops: Rc<RefCell<Vec<(f32, f32)>>>,
}

impl Master {
    fn work(&mut self) -> Option<&mut Work> {
        self.src.card.as_mut().map(|c| &mut c.work)
    }

    pub(super) fn work_load(&mut self, cx: &mut Cx) {
        let task = api(cx).get(cx, "/api/masters/worklog", String::new());
        cx.spawn(async move |this, cx| {
            let got = task.await;
            let _ = this.update(cx, |me, cx| {
                let Some(w) = me.work() else { return };
                match got {
                    Ok(d) => (w.data, w.err) = (Some(d), String::new()),
                    Err(e) => w.err = format!("作業実績の登録を読めませんでした: {e}"),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// 知らせは頁の下の段に出す（表を送っても見える）。
    fn work_say(&mut self, mood: Mood, words: impl Into<String>) {
        if let Some(c) = &mut self.src.card {
            c.said = Some((mood, words.into()));
        }
    }

    /// 送った後: 断られたら理由を出し、どちらでも読み直す。
    fn work_done(&mut self, got: &Value, words: String, cx: &mut Cx) {
        // 直せた答えは設備の一覧そのもの（フォルダの誤りの字 error も持つ）なので、一覧が無いときだけ誤りとして読む
        match got["error"].as_str().filter(|_| got["items"].is_null()) {
            Some(_) if got["kind"] == "conflict" => {
                self.work_say(Mood::Bad, "開いたあとに、ほかの PC がこの設備を直しました。読み直したので、もう一度直してください。")
            }
            Some(e) => self.work_say(Mood::Bad, format!("✕ {e}")),
            None => {
                self.work_say(Mood::Ok, words);
                cx.emit(Ev::Changed);
            }
        }
        self.work_load(cx);
    }

    pub(super) fn work_put(&mut self, id: i64, mut change: Value, words: String, cx: &mut Cx) {
        if self.saving || !self.work_can() {
            return;
        }
        let items = self.work().and_then(|w| w.data.as_ref()).and_then(|d| d["items"].as_array()).cloned().unwrap_or_default();
        let Some(x) = items.iter().find(|x| x["id"] == id) else { return };
        change["base_rev"] = x["rev"].clone();
        let words = format!("✓ 「{}」の{words}", x["name"].as_str().unwrap_or(""));
        let send = ("PUT", format!("/api/masters/worklog/{id}"), String::new(), change);
        self.push(send, "保存", move |me, got, cx| me.work_done(&got, words, cx), cx);
    }

    fn work_scan(&mut self, cx: &mut Cx) {
        if self.saving {
            return;
        }
        self.work_say(
            Mood::Wait,
            "決まりに合うファイルを探し、設備の登録に当てています…（共有のフォルダを読むので、数秒かかることがあります）",
        );
        let then = |me: &mut Self, got: Value, cx: &mut Cx| {
            let (words, warn) = wk::scanned(&got["result"]);
            me.work_done(&got, words.clone(), cx);
            if warn && !got["items"].is_null() {
                me.work_say(Mood::Wait, words);
            }
        };
        self.push(("POST", "/api/masters/worklog/scan".into(), String::new(), json!({})), "登録", then, cx);
    }

    fn work_order(&mut self, keys: Vec<String>, cx: &mut Cx) {
        let send = ("PUT", "/api/masters/worklog/order".to_string(), String::new(), json!({ "keys": keys }));
        let words = "✓ 設備の並びを変えました（実績のタブも同じ並びです）".to_string();
        self.push(send, "保存", move |me, got, cx| me.work_done(&got, words, cx), cx);
    }

    /// key の行を、いまの並びの to 番目の上へ移す。
    fn work_move(&mut self, key: &str, to: usize, cx: &mut Cx) {
        let keys: Vec<String> = self.work_lines().into_iter().map(|l| l.key).collect();
        let Some(i) = keys.iter().position(|k| k == key) else { return };
        if to == i || to == i + 1 || self.saving {
            return;
        }
        let mut new = keys.clone();
        let k = new.remove(i);
        new.insert(if to > i { to - 1 } else { to }.min(new.len()), k);
        self.work_order(new, cx);
    }

    fn work_ask_drop(&mut self, l: &Line, cx: &mut Cx) {
        let words =
            format!("「{}」の登録を消します。フォルダのファイルは消しません（次に探し直すと、新しい設備として足されます）。", l.name);
        self.sure("設備の登録を消しますか", words, "登録を消す", Sure::Work(l.id), cx);
    }

    pub(super) fn work_drop(&mut self, id: i64, cx: &mut Cx) {
        let items = self.work().and_then(|w| w.data.as_ref()).and_then(|d| d["items"].as_array()).cloned().unwrap_or_default();
        let Some(x) = items.iter().find(|x| x["id"] == id) else { return };
        let words = format!("✓ 「{}」の登録を消しました", x["name"].as_str().unwrap_or(""));
        let send = ("DELETE", format!("/api/masters/worklog/{id}"), format!("rev={}", x["rev"]), json!({}));
        self.push(send, "削除", move |me, got, cx| me.work_done(&got, words, cx), cx);
    }

    fn work_can(&self) -> bool {
        let d = self.src.card.as_ref().and_then(|c| c.work.data.as_ref());
        d.is_some_and(|d| d["canEdit"] == true) && !self.down()
    }

    fn work_lines(&self) -> Vec<Line> {
        let d = self.src.card.as_ref().and_then(|c| c.work.data.as_ref());
        d.map(|d| wk::lines(d, self.work_can())).unwrap_or_default()
    }

    fn work_next(&mut self, n: Next, cx: &mut Cx) {
        match n {
            Next::Skips => {
                if let Some(w) = self.work() {
                    w.skips = !w.skips;
                }
            }
            Next::Conn(f) => self.conn_jump(&f, cx),
            Next::Scan => self.work_scan(cx),
            Next::Relink(id) => {
                if let Some(c) = &mut self.src.card {
                    c.pick = Some(format!("wl.{id}"));
                }
            }
        }
        cx.notify();
    }

    /// 「設備」の段のキー（受けたら true）。
    pub(super) fn work_key(&mut self, e: &KeyDownEvent, free: bool, cx: &mut Cx) -> bool {
        let Some(w) = self.work() else { return false };
        let k = e.keystroke.key.as_str();
        if k == "escape" {
            let on = w.lift.take().is_some() || w.cell.take().is_some();
            self.due |= on;
            return on;
        }
        if !free || w.data.is_none() {
            return false;
        }
        let keys: Vec<String> = self.work_lines().into_iter().map(|l| l.key).collect();
        let at = self.work().and_then(|w| w.at.clone()).and_then(|a| keys.iter().position(|k| *k == a));
        let (down, last) = (k == "down", keys.len().saturating_sub(1));
        match (k, at) {
            ("up" | "down", Some(i)) if e.keystroke.modifiers.alt => {
                let to = if down { i + 2 } else { i.saturating_sub(1) };
                if self.work_can() && (down && i < last || !down && i > 0) {
                    self.work_move(&keys[i].clone(), to, cx);
                }
            }
            ("up" | "down", at) => {
                let i = at.map_or(0, |i| if down { (i + 1).min(last) } else { i.saturating_sub(1) });
                if let Some(w) = self.work() {
                    w.at = keys.get(i).cloned();
                }
            }
            _ => return false,
        }
        true
    }

    fn work_commit(&mut self, cx: &mut Cx) {
        let Some(c) = self.work().and_then(|w| w.cell.take()) else { return };
        let v = c.st.map(|s| s.read(cx).value().trim().to_string()).unwrap_or_default();
        if v != c.old {
            self.work_put(c.id, json!({ c.field: v }), format!("{}を直しました", c.field), cx);
        }
        cx.notify();
    }

    /// 直している字の欄を作る（窓が要る）。
    pub(super) fn work_dress(&mut self, window: &mut Window, cx: &mut Cx) {
        let Some(c) = self.work().and_then(|w| w.cell.as_mut()).filter(|c| c.st.is_none()) else { return };
        let old = c.old.clone();
        let st = cx.new(|cx| InputState::new(window, cx).placeholder(if c.field == "表" { "自動" } else { "" }).default_value(old));
        cx.subscribe(&st, |me: &mut Self, _, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                me.work_commit(cx);
            }
        })
        .detach();
        st.read(cx).focus_handle(cx).focus(window, cx);
        c.st = Some(st);
    }

    // ---- 描く ----

    pub(super) fn work_view(&self, room: f32, window: &mut Window, cx: &mut Cx) -> Div {
        let Some(w) = self.src.card.as_ref().map(|c| &c.work) else { return div() };
        let out = div().flex().flex_col().gap(u(10.));
        let Some(d) = &w.data else {
            let t = if w.err.is_empty() { "実績のフォルダを読んでいます…".to_string() } else { w.err.clone() };
            return out.child(div().text_color(hex(pal::MUTED)).child(t));
        };
        let can = self.work_can();
        let bad = d["error"].as_str().filter(|t| !t.is_empty()).map(|e| {
            let b = div()
                .px(u(14.))
                .py(u(10.))
                .rounded(u(8.))
                .border_1()
                .border_color(hex(pal::DANGER_LINE))
                .bg(hex(pal::DANGER_BG))
                .text_size(u(13.));
            let b =
                b.line_height(u(20.)).text_color(hex(0xa33a2c)).child(div().font_weight(FontWeight::BOLD).child("フォルダに届きません。"));
            b.child(format!("{e}\n場所・ネットワークのつながりを確かめてください。前に写した設備は、写しのまま見られます。"))
        });
        let lines = wk::lines(d, can);
        let out = out.children(bad).children(self.work_todo(d, can, cx));
        out.child(self.work_sum(d, lines.len(), can, cx)).child(self.work_table(&lines, room, can, window, cx))
    }

    fn work_todo(&self, d: &Value, can: bool, cx: &mut Cx) -> Option<Div> {
        let list = wk::todos(d, can);
        let open = self.src.card.as_ref().is_some_and(|c| c.work.skips) && self.ask.is_none();
        if list.is_empty() {
            return None;
        }
        let b = div().relative().flex().flex_col().gap(u(6.)).px(u(14.)).py(u(10.)).rounded(u(10.)).border_1();
        let b = b.border_color(hex(pal::AMBER_LINE)).bg(hex(pal::AMBER_PALE)).text_size(u(13.));
        let b = b.child(div().text_size(u(14.)).font_weight(FontWeight::BOLD).child(format!("直すことが {} つあります", list.len())));
        let mut skip = open.then(|| self.skip_list(cx));
        Some(b.children(list.into_iter().enumerate().map(|(i, t)| {
            let d = div().flex().items_center().gap(u(10.)).min_h(u(26.));
            // 「設備名: 文」の設備名を太く（どの設備かを先に読む）
            let (name, rest) = t.text.split_once(": ").map_or(("", t.text.as_str()), |(a, b)| (a, b));
            let name = (!name.is_empty()).then(|| div().flex_none().font_weight(FontWeight::BOLD).child(name.to_string()));
            let words = div().flex().gap(u(6.)).min_w_0().line_height(u(19.)).children(name).child(div().min_w_0().child(rest.to_string()));
            let note = (!t.note.is_empty()).then(|| div().flex_none().text_size(u(fs::SM)).text_color(hex(0x6b5a33)).child(t.note.clone()));
            let mut r = Row::new(d).child(tag(&t.tag, t.tone), None).child(words, None);
            if let Some(n) = note {
                r = r.child(n, None);
            }
            let Some((word, next)) = t.next else { return r.done() };
            let id = probe::id("wlFix", Some(&i.to_string()));
            let face = (next == Next::Skips).then(|| skip.take()).flatten();
            let b = ghost_btn(word).h(u(26.)).id(id.clone()).cursor_pointer();
            let b = b.on_click(cx.listener(move |me, _, _, cx| me.work_next(next.clone(), cx)));
            let b = div().relative().flex_none().child(b);
            let b = b.children(face.map(|f| div().absolute().left_0().bottom_0().child(crate::widgets::drop_list(26., f, 2))));
            r.child(b, Some(id)).done()
        })))
    }

    fn work_sum(&self, d: &Value, n: usize, can: bool, cx: &mut Cx) -> Div {
        let r = Row::new(div().flex().items_center().gap(u(8.)).min_h(u(28.)));
        let mut r = r.child(div().font_weight(FontWeight::BOLD).child(format!("設備 {n} 台")), None);
        for (t, tone) in wk::tally(d) {
            r = r.child(tag(&t, tone), None);
        }
        if !can {
            return r.done();
        }
        let b = ghost_btn("↻ フォルダを探し直す")
            .h(u(28.))
            .id("wlScan")
            .cursor_pointer()
            .on_click(cx.listener(|me, _, _, cx| me.work_scan(cx)));
        let why = "フォルダの中で決まりに合うファイルを探し、新しい設備を足し、名前が変わったファイルをたどって登録を直します";
        r = r.child(tip(b, why), Some("wlScan".into()));
        let t = "⠿ を引いて並べ替え（選んで Alt＋↑↓ でも）。実績のタブも同じ並びになります";
        r.child(line(t).flex_1().min_w_0().text_size(u(fs::SM)).text_color(hex(pal::MUTED)), None).done()
    }

    fn work_table(&self, lines: &[Line], room: f32, can: bool, window: &mut Window, cx: &mut Cx) -> Div {
        if lines.is_empty() {
            return div().py(u(20.)).text_color(hex(pal::MUTED)).child("まだ設備がありません。「接続」の段でフォルダを確かめて「フォルダを探し直す」を押すと、決まりに合うファイルを設備として並べます。");
        }
        let (grip, show, at, size, act) = (30., 64., 140., 84., 104.);
        let left = room - 2. - grip - show - at - size - act;
        let (name, table) = ((left * 0.22).round(), (left * 0.2).round());
        let ws = [grip, show, name, left - name - table, at, size, table, act];
        let cell = |i: usize| div().flex().flex_none().items_center().gap(u(6.)).h_full().w(u(ws[i])).px(u(8.)).overflow_hidden();
        let head = div().flex().flex_none().h(u(32.)).bg(hex(pal::SURFACE_4)).border_b_1().border_color(hex(pal::LINE)).rounded_t(u(7.));
        let head = head.text_size(u(fs::SM)).font_weight(FontWeight::BOLD).text_color(hex(0x4b5f72));
        let names = ["", "表示", "設備名", "ファイル", "最後の更新", "大きさ", "表", ""];
        let head = head.children(names.into_iter().enumerate().map(|(i, t)| cell(i).when(i == 4 || i == 5, |d| d.justify_end()).child(t)));
        let Some(w) = self.src.card.as_ref().map(|c| &c.work) else { return div() };
        let n = lines.len();
        let to = w.lift.as_ref().filter(|l| l.on).and_then(|l| l.to);
        let tops = w.tops.clone();
        let rows = div().flex().flex_col().on_children_prepainted(move |b, _, _| {
            *tops.borrow_mut() = b.iter().map(|b| (b.top().as_f32(), b.size.height.as_f32())).collect();
        });
        let mut list = Vec::new();
        for (i, l) in lines.iter().enumerate() {
            let line_at = |top: bool| {
                let d = div().absolute().left_0().right_0().h(u(3.)).bg(hex(pal::H_INPUT));
                if top {
                    d.top_0()
                } else {
                    d.bottom_0()
                }
            };
            let d = self.work_row(l, &cell, can && n > 1, window, cx);
            let d = d.when(to == Some(i), |d| d.child(line_at(true))).when(to == Some(n) && i + 1 == n, |d| d.child(line_at(false)));
            list.push(d.when(i + 1 < n, |d| d.border_b_1().border_color(hex(pal::LINE_SOFT))));
        }
        let d = div()
            .relative()
            .flex()
            .flex_col()
            .border_1()
            .border_color(hex(pal::LINE))
            .rounded(u(8.))
            .child(head)
            .child(rows.children(list));
        if w.lift.is_none() {
            return d;
        }
        let (a, b) = (cx.entity(), cx.entity());
        let moved = move |_: f32, y: f32, held: bool, _: &mut Window, cx: &mut gpui::App| a.update(cx, |me, cx| me.work_drag(y, held, cx));
        d.child(listen(moved, move |_, cx| b.update(cx, |me, cx| me.work_land(cx))))
    }

    fn work_drag(&mut self, y: f32, held: bool, cx: &mut Cx) {
        if !held {
            return self.work_land(cx);
        }
        let Some(w) = self.work() else { return };
        let Some(l) = &mut w.lift else { return };
        l.on |= (y - l.y0.as_f32()).abs() > 4.;
        if l.on {
            let tops = w.tops.borrow();
            l.to = Some(tops.iter().position(|(top, h)| y < top + h / 2.).unwrap_or(tops.len()));
            cx.notify();
        }
    }

    fn work_land(&mut self, cx: &mut Cx) {
        if let Some(l) = self.work().and_then(|w| w.lift.take()).filter(|l| l.on) {
            if let Some(to) = l.to {
                self.work_move(&l.key, to, cx);
            }
        }
        cx.notify();
    }

    fn work_row(&self, l: &Line, cell: &dyn Fn(usize) -> Div, grip: bool, window: &mut Window, cx: &mut Cx) -> Div {
        let can = self.work_can();
        let Some(w) = self.src.card.as_ref().map(|c| &c.work) else { return div() };
        let (key, rid) = (l.key.clone(), l.id);
        let at = w.at.as_ref() == Some(&key);
        let d = div().relative().flex().flex_none().h(u(ROW)).text_size(u(13.5)).group("wl-row");
        let d = d.text_color(hex(if l.on { pal::INK } else { pal::QUIET })).bg(hex(if at { pal::INPUT_SOFT } else { pal::SURFACE }));
        let d = d.when(!at, |d| d.hover(|s| s.bg(hex(pal::SURFACE_3))));
        let d = d.when(w.lift.as_ref().is_some_and(|x| x.on && x.key == key), |d| d.opacity(0.45));
        let mut r = Row::new(d);
        let id = |t: &str| probe::id(t, Some(&l.name));
        let c = cell(0).px(u(4.)).justify_center().text_size(u(15.)).text_color(hex(0x8d9ba6));
        r = if grip {
            let k = key.clone();
            let c = c.id(id("wlGrip")).cursor_grab().child(grip_mark()).on_mouse_down(
                MouseButton::Left,
                cx.listener(move |me, e: &MouseDownEvent, win, cx| {
                    me.focus.focus(win, cx);
                    if let Some(w) = me.work() {
                        w.at = Some(k.clone());
                        w.lift = Some(Lift { key: k.clone(), y0: e.position.y, on: false, to: None });
                    }
                    cx.notify();
                }),
            );
            r.child(tip(c, "つかんで並べ替え（選んで Alt＋↑↓ でも）"), Some(id("wlGrip")))
        } else {
            r.child(c, None)
        };
        let c = cell(1).id(id("wlShow")).child(switch_in(l.on, pal::H_XFER));
        let c = tip(c, format!("実績のタブで、この設備を選べるようにするか（いま: {}）", if l.on { "表示する" } else { "表示しない" }));
        let on = !l.on;
        let c = c.when(can, |c| {
            c.cursor_pointer().on_click(cx.listener(move |me, _, _, cx| {
                let words = if on { "設備を実績のタブに出しました" } else { "設備を実績のタブから外しました" };
                me.work_put(rid, json!({ "表示": on }), words.into(), cx);
            }))
        });
        r = r.child(c, Some(id("wlShow")));
        r = r.child(self.work_cell(l, "設備名", &l.name, cell(2), window, cx), Some(id("wlName")));
        let tags = l.tags.iter().enumerate().map(|(i, (t, tone, why))| {
            tip(div().id(SharedString::from(format!("wltag-{rid}-{i}"))).flex_none().child(tag(t, *tone)), why.clone())
        });
        let file = cell(3).child(line(l.file.clone()).min_w_0().font_family(crate::theme::mono_font()).text_size(u(fs::SM))).children(tags);
        let file = if l.relink {
            let loose =
                self.src.card.as_ref().and_then(|c| c.work.data.as_ref()).and_then(|d| d["new"].as_array()).cloned().unwrap_or_default();
            let mut opts = vec![(String::new(), "結ぶファイルを選ぶ…".to_string())];
            opts.extend(loose.iter().filter_map(|f| f["file"].as_str()).map(|f| (f.to_string(), f.to_string())));
            file.child(self.choose(&format!("wl.{rid}"), &opts, "", (210., false), window, cx))
        } else {
            file
        };
        r = r.child(file, None);
        let num = |i: usize, t: &str| cell(i).justify_end().text_size(u(13.)).child(line(t.to_string()));
        r = r.child(num(4, &l.at), None).child(num(5, &l.size), None);
        r = r.child(self.work_cell(l, "表", &l.table, cell(6), window, cx), Some(id("wlTable")));
        if !can {
            return r.child(cell(7), None).done();
        }
        // 「登録を消す」は、行に乗せたときだけ色を付ける（いつも届くが、目立たせない）
        let b = ghost_btn("登録を消す").h(u(26.)).px(u(8.)).border_color(hex(pal::LINE)).text_color(hex(pal::MUTED)).text_size(u(fs::SM));
        let b = b.group_hover("wl-row", |s| s.text_color(hex(pal::DANGER)).border_color(hex(pal::DANGER_LINE)));
        let line = l.clone();
        let b = b.id(id("wlDel")).cursor_pointer().on_click(cx.listener(move |me, _, _, cx| me.work_ask_drop(&line, cx)));
        let b = tip(b, "この設備の登録を消します（この設備の表示ルールは、同じキーの行が無くなるので使われなくなります）");
        r.child(Row::new(cell(7).justify_end()).child(b, Some(id("wlDel"))).done(), None).done()
    }

    /// 押すとその場で直せる字。
    fn work_cell(&self, l: &Line, field: &'static str, v: &str, c: Div, window: &Window, cx: &mut Cx) -> Stateful<Div> {
        let key = SharedString::from(format!("wl-{field}-{}", l.id));
        let now = self.src.card.as_ref().and_then(|c| c.work.cell.as_ref()).filter(|x| x.id == l.id && x.field == field);
        if let Some(st) = now.and_then(|x| x.st.as_ref()) {
            let on = st.read(cx).focus_handle(cx).is_focused(window);
            return c.px(u(2.)).child(edit_field(st, 28., 13.5, on, false).flex_1().min_w_0()).id(key);
        }
        let t = if v.is_empty() { "自動" } else { v };
        let d = div()
            .flex()
            .items_center()
            .flex_1()
            .min_w_0()
            .h(u(26.))
            .px(u(6.))
            .rounded(u(6.))
            .border_1()
            .border_color(gpui::transparent_black());
        let d = d.child(line(t.to_string()).when(field == "設備名", |d| d.font_weight(FontWeight::BOLD)));
        let d = d.when(v.is_empty(), |d| d.text_color(hex(pal::MUTED)));
        if !self.work_can() {
            return c.px(u(2.)).child(d).id(key);
        }
        let d = d.group_hover("wl-row", |s| s.border_color(hex(pal::EDIT_LINE)).bg(hex(pal::EDIT_FIELD)));
        let (id, old) = (l.id, v.to_string());
        let c = c.px(u(2.)).child(d).id(key).cursor_text().on_click(cx.listener(move |me, _, _, cx| {
            me.work_commit(cx);
            if let Some(w) = me.work() {
                w.cell = Some(Cell { id, field, old: old.clone(), st: None });
            }
            cx.notify();
        }));
        tip(c, format!("押すと{field}を直せます（Enter で決める・Esc でやめる）"))
    }

    pub(super) fn work_shown(&self) -> Value {
        let Some(w) = self.src.card.as_ref().map(|c| &c.work) else { return Value::Null };
        let Some(d) = &w.data else { return if w.err.is_empty() { Value::Null } else { json!({"wait": w.err}) } };
        let can = self.work_can();
        let todo: Vec<_> = wk::todos(d, can).into_iter().map(|t| json!([t.tag, t.text, t.note, t.next.map(|n| n.0)])).collect();
        let rows: Vec<_> = wk::lines(d, can)
            .into_iter()
            .map(|l| json!([l.name, l.on, l.file, l.tags.iter().map(|t| &t.0).collect::<Vec<_>>(), l.at, l.size, l.table, l.relink]))
            .collect();
        json!({"todo": todo, "tally": wk::tally(d).into_iter().map(|t| t.0).collect::<Vec<_>>(), "rows": rows})
    }
}

fn tag(t: &str, tone: Tone) -> Div {
    let (bg, ink) = match tone {
        Tone::Bad => (pal::DANGER_BG, 0xa33a2c),
        Tone::Warn => (0xffe2a8, pal::AMBER_INK),
        Tone::Plain => (pal::PLAIN_SOFT, pal::PLAIN_INK),
    };
    let d = div().flex().flex_none().items_center().h(u(21.)).px(u(9.)).rounded(u(11.)).bg(hex(bg)).text_color(hex(ink));
    d.text_size(u(fs::SM)).font_weight(FontWeight::BOLD).child(t.to_string())
}

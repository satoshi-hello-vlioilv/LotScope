//! データ元の結合の欄: 相手 → 鍵 → 方式（2 つの円の 4 枚）→ 持ってくる列 → 試した数。決まりは `model::srcjoin`。

use super::sources::venn;
use super::*;
use crate::model::sources as so;
use crate::model::srcjoin::{self as jn, Join, Tone};
use crate::widgets::{checkbox_in, dashed, ghost_btn};
use gpui::SharedString;

/// 打ち終えてから試すまで。
const CALM: Duration = Duration::from_millis(450);

/// 試した答え。
#[derive(Default)]
pub(super) struct Trial {
    pub stats: Vec<Value>,
    /// 数えなかった設備（実績）
    pub skipped: Value,
    /// 悪い知らせか・言葉（数えている間は None）
    pub note: Option<(bool, String)>,
    seq: usize,
}

impl Master {
    fn src_word(&self, key: &str) -> String {
        let d = self.src.data.as_ref();
        d.and_then(|d| so::by_key(so::items(d), key)).and_then(|x| x["name"].as_str()).unwrap_or(key).to_string()
    }

    /// 開いたとき: 相手の列を読み、試す。
    pub(super) fn join_ready(&mut self, cx: &mut Cx) {
        let Some(c) = &self.src.card else { return };
        for k in c.f.joins.iter().map(|j| j.with.clone()).filter(|k| !k.is_empty()).collect::<Vec<_>>() {
            self.cols_load(k, cx);
        }
        self.join_try(Duration::ZERO, cx);
    }

    /// 元を替えた: 前の元で組んだ結合は捨てる。
    pub(super) fn join_reset(&mut self, cx: &mut Cx) {
        if let Some(c) = &mut self.src.card {
            c.f.joins = vec![Join::default()];
        }
        self.join_try(CALM, cx);
    }

    fn join_left(&self, i: usize) -> Option<Vec<String>> {
        let c = self.src.card.as_ref()?;
        let of = |k: &str| c.cols.get(k).and_then(|x| x.got.as_ref()).map(|x| x.list.clone());
        jn::left_cols(of(&c.f.left_key()).as_deref(), &c.f.joins, i, of, |k| self.src_word(k))
    }

    fn join_right(&self, i: usize) -> Option<Vec<String>> {
        let c = self.src.card.as_ref()?;
        Some(c.cols.get(&c.f.joins.get(i)?.with)?.got.as_ref()?.list.clone())
    }

    /// 列を読み終えた: 相手を選んだ直後の鍵の見当を入れ直す。
    pub(super) fn join_heal(&mut self, cx: &mut Cx) {
        let n = self.src.card.as_ref().map_or(0, |c| c.f.joins.len());
        for i in 0..n {
            let (l, r) = (self.join_left(i), self.join_right(i));
            let Some(j) = self.src.card.as_mut().and_then(|c| c.f.joins.get_mut(i)) else { return };
            if j.pending && l.is_some() && r.is_some() {
                j.suggest(l.as_deref(), r.as_deref());
                self.join_try(CALM, cx);
            }
        }
    }

    /// 欄の値（「番号.with」「番号.l.鍵の番号」「番号.r.鍵の番号」）。
    pub(super) fn join_set(&mut self, id: &str, v: String, cx: &mut Cx) {
        let p: Vec<&str> = id.split('.').collect();
        let n = |i: usize| p.get(i).and_then(|t| t.parse::<usize>().ok()).unwrap_or(0);
        let (i, k) = (n(0), n(2));
        let Some(j) = self.src.card.as_mut().and_then(|c| c.f.joins.get_mut(i)) else { return };
        if p.get(1) == Some(&"with") {
            (j.with, j.cols) = (v.clone(), Vec::new());
            self.cols_load(v, cx);
            let (l, r) = (self.join_left(i), self.join_right(i));
            if let Some(j) = self.src.card.as_mut().and_then(|c| c.f.joins.get_mut(i)) {
                j.suggest(l.as_deref(), r.as_deref());
            }
        } else if let Some(x) = j.on.get_mut(k) {
            if p.get(1) == Some(&"l") {
                x.0 = v;
            } else {
                x.1 = v;
            }
        }
        self.join_try(CALM, cx);
    }

    fn join_edit(&mut self, f: impl FnOnce(&mut Vec<Join>), again: bool, cx: &mut Cx) {
        if let Some(c) = &mut self.src.card {
            f(&mut c.f.joins);
            c.pick = None;
        }
        if again {
            self.join_try(CALM, cx);
        }
        cx.notify();
    }

    /// 試す: 組み終えた所までを当てて数える（写している間は、写し終えるまで）。
    fn join_try(&mut self, wait: Duration, cx: &mut Cx) {
        let Some(c) = &mut self.src.card else { return };
        let t = &mut c.trial;
        t.seq += 1;
        let my = t.seq;
        (t.stats, t.skipped, t.note) = (Vec::new(), Value::Null, None);
        let joins = jn::value(jn::ready(&c.f.joins));
        cx.notify();
        if joins.as_array().is_none_or(Vec::is_empty) {
            return;
        }
        let body = match c.f.is_new() {
            true => json!({"base": c.f.left_key(), "joins": joins}),
            false => json!({"key": c.f.key(), "joins": joins}),
        };
        let hold = api(cx).hold();
        cx.spawn(async move |this, cx| {
            let _hold = hold;
            cx.background_executor().timer(wait).await;
            loop {
                let same = this.update(cx, |me, _| me.src.card.as_ref().is_some_and(|c| c.trial.seq == my));
                if !same.unwrap_or(false) {
                    return;
                }
                let task = cx.update(|cx| api(cx).send_keep(cx, "POST", "/api/sources/join/preview", String::new(), body.clone()));
                let got = task.await.unwrap_or_else(|e| json!({ "error": e }));
                let copying = got["kind"] == "copying";
                let _ = this.update(cx, |me, cx| {
                    let Some(t) = me.src.card.as_mut().map(|c| &mut c.trial).filter(|t| t.seq == my) else { return };
                    match got["error"].as_str() {
                        None => {
                            t.stats = got["stats"].as_array().cloned().unwrap_or_default();
                            t.skipped = if got["byEquip"] == true { got.clone() } else { Value::Null };
                        }
                        Some(_) if copying => {
                            t.note = Some((false, "相手のファイルを手元へ写しています…（写し終えると数が出ます）".into()));
                        }
                        Some(e) => t.note = Some((true, format!("✕ {e}"))),
                    }
                    cx.notify();
                });
                if !copying {
                    return;
                }
                cx.background_executor().timer(Duration::from_secs(2)).await;
            }
        })
        .detach();
    }

    // ---- 描く ----

    /// 相手に選べるデータ元（1 ファイルの元のうち、自分と元でない物）。
    fn join_targets(&self) -> Vec<(String, String)> {
        let (Some(c), Some(d)) = (&self.src.card, &self.src.data) else { return Vec::new() };
        let (me, left) = (c.f.key(), c.f.left_key());
        let all = so::items(d).iter().filter(|x| x["kind"] == "file" && x["key"] != me && x["key"] != left.as_str());
        all.map(|x| (so::text(&x["key"]), so::text(&x["name"]))).collect()
    }

    pub(super) fn join_view(&self, room: f32, window: &mut Window, cx: &mut Cx) -> Div {
        let Some(c) = &self.src.card else { return div() };
        let can = self.src_can();
        let note = "ほかのデータ元の列を、鍵が同じ行から持ってきます（上から順に重ねます）";
        let out = div().flex().flex_col().gap(u(10.)).child(div().text_size(u(fs::SM)).text_color(hex(pal::MUTED)).child(note));
        let out = out.children((0..c.f.joins.len()).map(|i| self.join_item(i, room, window, cx)));
        if !can {
            return out.when(c.f.joins.is_empty(), |d| d.child("結合はありません。"));
        }
        let t = if c.f.joins.is_empty() { "＋ 結合を足す" } else { "＋ 結合を足す（この答えに、さらに重ねる）" };
        let none = self.join_targets().is_empty();
        let b = dashed(t, true).h(u(28.)).id("jnAdd");
        let b = if none {
            tip(b.opacity(0.6), "合わせられるデータ元がありません（データ元を足すと選べます）")
        } else {
            b.cursor_pointer().on_click(cx.listener(|me, _, _, cx| {
                me.join_edit(|v| v.push(Join::default()), false, cx);
                if let Some(c) = &mut me.src.card {
                    // 続けて相手を選ぶ
                    c.pick = Some(format!("j.{}.with", c.f.joins.len() - 1));
                }
            }))
        };
        out.child(Row::new(div().flex()).child(b, Some("jnAdd".into())).done())
    }

    fn join_item(&self, i: usize, room: f32, window: &mut Window, cx: &mut Cx) -> Div {
        let Some((c, j)) = self.src.card.as_ref().and_then(|c| Some((c, c.f.joins.get(i)?))) else { return div() };
        let can = self.src_can();
        let id = |t: &str| probe::id(t, Some(&i.to_string()));
        let lab =
            |t: &'static str| div().flex_none().text_size(u(fs::SM)).font_weight(FontWeight::BOLD).text_color(hex(pal::RO_INK)).child(t);
        let d = div()
            .flex()
            .flex_col()
            .gap(u(10.))
            .px(u(12.))
            .py(u(10.))
            .rounded(u(8.))
            .border_1()
            .border_color(hex(0xd7e1ec))
            .bg(hex(pal::SURFACE_1));
        // 相手
        let mut opts = vec![(String::new(), "選んでください…".to_string())];
        opts.extend(self.join_targets());
        let mut top = Row::new(div().flex().items_center().gap(u(10.))).child(lab("相手"), None);
        top = top.child(self.choose(&format!("j.{i}.with"), &opts, &j.with, (240., !can), window, cx), None);
        let err = c.cols.get(&j.with).map(|x| x.err.clone()).unwrap_or_default();
        top = top.child(div().flex_1().min_w_0().text_size(u(fs::SM)).text_color(hex(pal::MUTED)).child(line(err)), None);
        if can {
            let b = ghost_btn("外す").h(u(28.)).text_color(hex(0xa3302a)).id(id("jnDel")).cursor_pointer();
            let b = b.on_click(cx.listener(move |me, _, _, cx| me.join_edit(|v| drop(v.remove(i)), true, cx)));
            top = top.child(tip(b, "この結合を外す（保存すると効きます）"), Some(id("jnDel")));
        }
        let d = d.child(top.done());
        if j.with.is_empty() {
            return d;
        }
        let (me, other) = (self.src_word(&c.f.left_key()), self.src_word(&j.with));
        let keys = div().flex().flex_col().gap(u(6.)).child(lab("鍵（全部が同じ値の行を合わせる）"));
        let keys = keys.children((0..j.on.len()).map(|k| self.join_key((i, k), (&me, &other), window, cx)));
        let add = can.then(|| {
            let b = dashed("＋ 鍵を足す", true).id(id("jnKey")).cursor_pointer();
            let b = b.on_click(cx.listener(move |me, _, _, cx| me.join_edit(|v| v[i].on.push(Default::default()), true, cx)));
            Row::new(div().flex()).child(b, Some(id("jnKey"))).done()
        });
        let way = div().flex().items_center().gap(u(8.)).child(lab("方式（どの行を残すか）"));
        let way = way.child(
            div().text_size(u(fs::SM)).text_color(hex(0x4c5864)).child(format!("実線の円＝{me}・点線の円＝{other}・塗った所が残る行")),
        );
        let ways = div().flex().flex_col().gap(u(4.)).child(way).child(self.join_ways(i, (&me, &other), room - 26., cx));
        // 当たった数は方式のすぐ下（持ってくる列は長いので、その下だと送らないと見えない）
        d.child(keys.children(add)).child(ways).child(self.join_result(i, (&me, &other))).child(self.join_cols(i, cx))
    }

    fn join_key(&self, (i, k): (usize, usize), (me, other): (&str, &str), window: &mut Window, cx: &mut Cx) -> Div {
        let Some(j) = self.src.card.as_ref().and_then(|c| c.f.joins.get(i)) else { return div() };
        let can = self.src_can();
        let side = |t: &str, bg: u32, ink: u32| {
            let d = div().flex_none().max_w(u(140.)).px(u(8.)).py(u(2.)).rounded(u(10.)).bg(hex(bg)).text_color(hex(ink));
            d.text_size(u(12.)).child(line(t.to_string()))
        };
        let opts = |list: Option<Vec<String>>, cur: &str| {
            let mut v = vec![(String::new(), "列を選ぶ…".to_string())];
            let known = list.is_some();
            v.extend(list.unwrap_or_default().into_iter().map(|c| (c.clone(), c)));
            if !v.iter().any(|x| x.0 == cur) {
                v.push((cur.into(), if known { format!("{cur}（ありません）") } else { cur.into() }));
            }
            v
        };
        let (a, b) = j.on[k].clone();
        let (l, r) = (opts(self.join_left(i), &a), opts(self.join_right(i), &b));
        let row = Row::new(div().flex().items_center().gap(u(6.)));
        let row = row
            .child(side(me, 0xe4effb, 0x1f4f86), None)
            .child(self.choose(&format!("j.{i}.l.{k}"), &l, &a, (220., !can), window, cx), None);
        let eq = div().w(u(20.)).text_center().font_weight(FontWeight::BOLD).text_color(hex(0x2c5f99)).child("＝");
        let row = row.child(eq, None).child(side(other, 0xfbefdc, 0x7a4a0c), None);
        let row = row.child(self.choose(&format!("j.{i}.r.{k}"), &r, &b, (220., !can), window, cx), None);
        if !can || j.on.len() < 2 {
            return row.done();
        }
        let id = probe::id("jnKeyDel", Some(&format!("{i}.{k}")));
        let x = dashed("×", false).id(id.clone()).cursor_pointer();
        let x = x.on_click(cx.listener(move |me, _, _, cx| me.join_edit(|v| drop(v[i].on.remove(k)), true, cx)));
        row.child(tip(x, "この鍵を外す"), Some(id)).done()
    }

    fn join_ways(&self, i: usize, (me, other): (&str, &str), room: f32, cx: &mut Cx) -> Div {
        let Some((c, j)) = self.src.card.as_ref().and_then(|c| Some((c, c.f.joins.get(i)?))) else { return div() };
        let can = self.src_can();
        let n = c.trial.stats.get(i).map_or([None; 4], jn::counts);
        let w = (room - 24.) / 4.;
        let mut r = Row::new(div().flex().gap(u(8.)));
        for (k, (how, name)) in jn::HOWS.into_iter().enumerate() {
            let on = j.how == how;
            let id = probe::id("jnHow", Some(&format!("{i}.{how}")));
            let d = div().id(id.clone()).flex().flex_col().flex_none().gap(u(2.)).w(u(w)).min_h(u(54.)).py(u(6.)).px(u(10.)).rounded(u(9.));
            let d = if on {
                d.border_2().border_color(hex(0x3f7fcf)).bg(hex(0xf2f7fd))
            } else {
                d.border_1().border_color(hex(pal::LINE)).bg(hex(pal::SURFACE))
            };
            let note = jn::how_note(how, me, other);
            // 絵と題を 1 段に、残る行の説明は札の幅いっぱいに（絵の横だと、狭い画面で 1 枚だけ 2 段に折れて題がずれた）
            let head = div()
                .flex()
                .items_center()
                .gap(u(8.))
                .child(venn(how, 40.))
                .child(line(name).text_size(u(13.5)).font_weight(FontWeight::BOLD));
            let head = head.child(div().flex_1());
            let count = n[k].map_or(" ".to_string(), |n| format!("{} 行", crate::model::fmt::num(n as f64)));
            let head = head.child(line(count).flex_none().text_size(u(13.)).font_weight(FontWeight::BOLD));
            let words = line(note.clone()).text_size(u(12.)).text_color(hex(0x4c5864));
            let d = tip(d.child(head).child(words), format!("{name}: {note}"));
            let d = d.when(can, |d| {
                d.cursor_pointer().hover(|s| s.border_color(hex(0x9db9d8))).on_click(cx.listener(move |me, _, _, cx| {
                    // 残る行の数は方式によらず同じ答えから出せるので、試し直さない
                    me.join_edit(|v| v[i].how = how.into(), i + 1 < me.src.card.as_ref().map_or(0, |c| c.f.joins.len()), cx);
                }))
            });
            r = r.child(d, Some(id));
        }
        r.done()
    }

    fn join_cols(&self, i: usize, cx: &mut Cx) -> Div {
        let Some(j) = self.src.card.as_ref().and_then(|c| c.f.joins.get(i)) else { return div() };
        let can = self.src_can();
        let lab = div().flex_none().text_size(u(fs::SM)).font_weight(FontWeight::BOLD).text_color(hex(pal::RO_INK)).child("持ってくる列");
        let mut r = Row::new(div().flex().flex_wrap().items_center().gap_x(u(8.)).gap_y(u(6.))).child(lab, None);
        let Some(right) = self.join_right(i) else {
            return r.child(div().text_size(u(fs::SM)).text_color(hex(pal::MUTED)).child("列を読んでいます…"), None).done();
        };
        for col in j.bring(&right) {
            let on = j.takes(col);
            let id = probe::id("jnCol", Some(&format!("{i}.{col}")));
            let d = div().id(id.clone()).flex().flex_none().items_center().gap(u(5.)).h(u(25.)).px(u(9.)).rounded(u(12.)).border_1();
            let d = if on { d.border_color(hex(0xdcbd8c)).bg(hex(0xfffaf2)) } else { d.border_color(hex(pal::LINE)).bg(hex(pal::SURFACE)) };
            let ink = if on { pal::INK } else { pal::MUTED };
            let d =
                d.text_size(u(13.)).text_color(hex(ink)).child(checkbox_in(on, false, !can, pal::H_INPUT, 14.)).child(line(col.clone()));
            let col = col.clone();
            let d = d.when(can, |d| {
                d.cursor_pointer().on_click(cx.listener(move |me, _, _, cx| {
                    let right = me.join_right(i).unwrap_or_default();
                    me.join_edit(|v| v[i].toggle(&col, &right), true, cx);
                }))
            });
            r = r.child(d, Some(id));
        }
        r.done()
    }

    /// 当たった数の帯の言葉（無ければ待ちの言葉）。
    fn join_words(&self, i: usize, me: &str, other: &str) -> (u32, Vec<(Tone, String)>) {
        let Some((c, j)) = self.src.card.as_ref().and_then(|c| Some((c, c.f.joins.get(i)?))) else { return (0, Vec::new()) };
        let plain = |t: &str| vec![(Tone::Plain, t.to_string())];
        match (c.trial.stats.get(i), &c.trial.note) {
            (Some(st), _) => {
                let mut v = jn::result(st, &j.how, me, other);
                v.extend(jn::skipped(&c.trial.skipped));
                (0xf1f6ec, v)
            }
            _ if !j.complete() => (pal::SURFACE_3, plain("鍵の列を両方とも選ぶと、当たる行の数を出します。")),
            (_, Some((true, t))) => (0xfdf0ef, vec![(Tone::Warn, t.clone())]),
            (_, Some((_, t))) => (pal::SURFACE_3, plain(t)),
            _ => (pal::SURFACE_3, plain("数えています…")),
        }
    }

    fn join_result(&self, i: usize, (me, other): (&str, &str)) -> Div {
        let (bg, words) = self.join_words(i, me, other);
        let d = div().flex().flex_wrap().gap_x(u(14.)).gap_y(u(4.)).px(u(10.)).py(u(6.)).rounded(u(6.)).bg(hex(bg)).text_size(u(13.));
        d.children(words.into_iter().map(|(t, w)| {
            let (ink, bold) = match t {
                Tone::Good => (0x1d6b33, true),
                Tone::Plain => (0x3b4a57, false),
                Tone::Note => (0x8a4b00, false),
                Tone::Warn => (0xa3302a, true),
            };
            div().line_height(u(20.)).text_color(hex(ink)).when(bold, |d| d.font_weight(FontWeight::BOLD)).child(SharedString::from(w))
        }))
    }

    pub(super) fn join_shown(&self) -> Value {
        let Some(c) = &self.src.card else { return Value::Null };
        let me = self.src_word(&c.f.left_key());
        let one = |(i, j): (usize, &Join)| {
            let other = self.src_word(&j.with);
            if j.with.is_empty() {
                return json!({"with": "", "how": j.how, "on": [], "counts": [], "cols": [], "words": []});
            }
            let n = c.trial.stats.get(i).map_or([None; 4], jn::counts);
            let words: Vec<String> = self.join_words(i, &me, &other).1.into_iter().map(|w| w.1).collect();
            let all = self.join_right(i).unwrap_or_default();
            let cols: Vec<_> = j.bring(&all).into_iter().map(|c| json!([c, j.takes(c)])).collect();
            json!({"with": other, "how": j.how, "on": j.on, "counts": n, "cols": cols, "words": words})
        };
        c.f.joins.iter().enumerate().map(one).collect()
    }
}

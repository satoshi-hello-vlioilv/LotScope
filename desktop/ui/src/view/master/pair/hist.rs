//! 変換表の「履歴と戻す」の窓: 左に戻せる時点、右に戻すと何が変わるか（または標準を決める前の確かめ）。決まりは `model::convhist`。
//! 見た目の工夫（今の画面との違い）:
//! - 上の段は 1 段（標準の行き先と、その決め直し）。時点とは何かは、窓の題の隣で 1 文で言う
//! - 戻すボタンと、どの時点かは送っても残る（送るのは表だけ）
//! - 保存していない直しがあるときは戻せない（今の画面は、断らずに直しを捨てる）

use super::*;
use crate::model::conv as cn;
use crate::model::convhist::{self as ch, Hist, Kind, Mode, St, Undo};
use crate::widgets::{checkbox_in, drop_right, link_btn};

/// 左の幅。
const LEFT: f32 = 330.;
/// 「行を見る」の列の幅。
const MORE: f32 = 104.;
const HELD: &str = "保存していない直しがあります。この窓を閉じて、保存するか元に戻してから戻してください";

/// 右の表の列の幅（印・表・今・戻すと。変わる所は残り）。
const COLS: [f32; 4] = [30., 170., 76., 76.];

/// 窓と、左右の送り。
#[derive(Default)]
pub(super) struct Win {
    pub(super) h: Option<Hist>,
    left: ScrollHandle,
    right: ScrollHandle,
}

impl Win {
    pub(super) fn close(&mut self) {
        self.h = None;
    }
}

fn to_top(s: &ScrollHandle) {
    s.set_offset(gpui::point(gpui::px(0.), gpui::px(0.)));
}

fn at(id: &str) -> String {
    format!("{}/history/{id}", path(Tab::Conv))
}

impl Master {
    /// 開く。name: その表を含む時点だけ。want: 初めに選ぶ時点。
    pub(super) fn hist_open(&mut self, name: Option<String>, want: &str, cx: &mut Cx) {
        (self.pair.said, self.pair.pick) = (None, None);
        self.pair.win.h = Some(Hist { name, ..Hist::default() });
        to_top(&self.pair.win.left);
        // 下の頁の欄に、窓を開いた後のキーが入らないようにする
        self.due = true;
        self.hist_list(want.into(), cx);
    }

    fn hist_query(&self) -> String {
        let name = self.pair.win.h.as_ref().and_then(|h| h.name.as_deref());
        name.map_or(String::new(), |n| crate::api::q(&[("name", n)]))
    }

    /// 読む。読んでいる間に窓が閉じた・見る範囲が変わったら捨てる。
    fn hist_read(&mut self, to: String, query: String, then: impl FnOnce(&mut Hist, Value) -> bool + 'static, cx: &mut Cx) {
        let task = api(cx).get(cx, &to, query);
        let was = self.pair.win.h.as_ref().map(|h| h.name.clone());
        cx.spawn(async move |this, cx| {
            let got = task.await;
            let _ = this.update(cx, |me, cx| {
                let Some(h) = me.pair.win.h.as_mut().filter(|h| Some(&h.name) == was.as_ref()) else { return };
                let next = match got {
                    Ok(v) => then(h, v),
                    Err(e) => {
                        h.msg = Some((false, format!("✕ {e}")));
                        false
                    }
                };
                if next {
                    me.hist_det(cx);
                }
                // 知らせの帯が出て一覧の高さが縮んでも、選んでいる時点を見える所に保つ
                let h = me.pair.win.h.as_ref();
                if let Some(i) = h.and_then(|h| h.points().iter().position(|p| p["id"] == h.sel)) {
                    me.pair.win.left.scroll_to_item(i);
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn hist_list(&mut self, want: String, cx: &mut Cx) {
        let then = move |h: &mut Hist, v: Value| {
            h.take_list(v, &want);
            !h.sel.is_empty()
        };
        self.hist_read(format!("{}/history", path(Tab::Conv)), self.hist_query(), then, cx);
    }

    fn hist_det(&mut self, cx: &mut Cx) {
        let Some(sel) = self.pair.win.h.as_ref().map(|h| h.sel.clone()) else { return };
        let then = {
            let sel = sel.clone();
            move |h: &mut Hist, v: Value| {
                if h.sel == sel {
                    h.take_det(v);
                }
                false
            }
        };
        self.hist_read(at(&sel), self.hist_query(), then, cx);
    }

    fn hist_pick(&mut self, id: String, cx: &mut Cx) {
        let Some(h) = &mut self.pair.win.h else { return };
        (h.mode, h.msg, h.undo) = (Mode::Diff, None, None);
        h.sel = id;
        to_top(&self.pair.win.right);
        self.hist_det(cx);
        cx.notify();
    }

    fn hist_all(&mut self, cx: &mut Cx) {
        let Some(h) = &mut self.pair.win.h else { return };
        (h.name, h.msg, h.undo) = (None, None, None);
        let sel = h.sel.clone();
        self.hist_list(sel, cx);
        cx.notify();
    }

    /// 標準を決める前の確かめ。戻す先の行の数は、同梱・標準の時点の違いから読む。
    fn hist_std(&mut self, mode: Mode, cx: &mut Cx) {
        let Some(h) = &mut self.pair.win.h else { return };
        (h.mode, h.msg, h.undo) = (mode, None, None);
        h.std.clear();
        let has = h.list["standardPoint"].is_object();
        to_top(&self.pair.win.right);
        let items = cn::arr(&self.pair.data.get(&Tab::Conv).unwrap_or(&Value::Null)["items"]).to_vec();
        let (b, s) = (api(cx).get(cx, &at("bundled"), String::new()), has.then(|| api(cx).get(cx, &at("standard"), String::new())));
        cx.spawn(async move |this, cx| {
            let b = b.await;
            let s = match s {
                Some(t) => t.await.map(Some),
                None => Ok(None),
            };
            let _ = this.update(cx, |me, cx| {
                let Some(h) = me.pair.win.h.as_mut().filter(|h| h.mode == mode) else { return };
                match (b, s) {
                    (Ok(b), Ok(s)) => h.take_std(&items, &b, s.as_ref()),
                    (Err(e), _) | (_, Err(e)) => h.msg = Some((false, format!("✕ {e}"))),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// 書いた後: 断られたら理由を窓の中に出し（false）、どちらでも並びを読み直す。
    fn hist_wrote(&mut self, got: &Value, cx: &mut Cx) -> bool {
        let err = got["error"].as_str().filter(|e| !e.is_empty()).map(str::to_string);
        self.pair.said = None;
        let (ok, late) = (err.is_none(), got["kind"] == "conflict");
        let Some(h) = &mut self.pair.win.h else { return ok };
        let want = h.sel.clone();
        if let Some(e) = err {
            let e = if late {
                "開いたあとに、ほかの PC がこの変換表を直しました。読み直したので、違いを見てからもう一度押してください。".into()
            } else {
                format!("✕ {e}（表は変えていません）")
            };
            h.msg = Some((false, e));
        } else {
            h.mode = Mode::Diff;
        }
        if ok || late {
            self.reload(cx);
            self.hist_list(want, cx);
        }
        ok
    }

    /// 「1 表だけ」の並びを開く・閉じる。
    fn hist_menu(&mut self, cx: &mut Cx) {
        self.pair.pick = (self.pair.shut.take().as_deref() != Some("keep")).then(|| "keep".into());
        cx.notify();
    }

    /// 手でバックアップを取る（None は全体）。
    fn hist_keep(&mut self, one: Option<String>, cx: &mut Cx) {
        self.pair.pick = None;
        let why = one.as_ref().map_or("手で取った全体のバックアップ".into(), |n| format!("「{n}」を手で残した形"));
        let body = json!({"names": one.as_ref().map(|n| [n]), "why": why});
        let then = move |me: &mut Self, got: Value, cx: &mut Cx| {
            if me.hist_wrote(&got, cx) {
                let n = me.pair.data.get(&Tab::Conv).map_or(0, |d| cn::arr(&d["items"]).len());
                let what = one.map_or(format!("全体（{n} 表）"), |n| format!("「{n}」だけ"));
                let when = cn::arr(&got["history"]["points"]).iter().find(|p| p["id"] == got["created"]);
                let when = when.map_or(String::new(), |p| format!("（時点 {}）", ch::title(p)));
                me.hist_said(format!("✓ {what}をバックアップしました{when}"), None);
            }
        };
        self.push(("POST", format!("{}/history", path(Tab::Conv)), String::new(), body), "バックアップ", then, cx);
    }

    fn hist_said(&mut self, words: String, undo: Option<Undo>) {
        if let Some(h) = &mut self.pair.win.h {
            (h.msg, h.undo) = (Some((true, words)), undo);
        }
    }

    fn hist_set_std(&mut self, cx: &mut Cx) {
        let Some(mode) = self.pair.win.h.as_ref().map(|h| h.mode) else { return };
        let (from, words) = match mode {
            Mode::Now => ("current", "✓ 今の表を標準にしました（前の標準は時点に残しました）"),
            _ => ("bundled", "✓ 標準を同梱のプリセットにしました（表の中身は変えていません。前の標準は時点に残しました）"),
        };
        let then = move |me: &mut Self, got: Value, cx: &mut Cx| {
            if me.hist_wrote(&got, cx) {
                me.hist_said(words.into(), None);
                me.pair.say(Mood::Ok, words);
                cx.emit(Ev::Changed);
            }
        };
        self.push(("POST", format!("{}/defaults", path(Tab::Conv)), String::new(), json!({"from": from})), "保存", then, cx);
    }

    /// 戻す（all: 全体）。undo: 戻したのを取り消す。
    fn hist_back(&mut self, all: bool, undo: Option<Undo>, cx: &mut Cx) {
        if self.saving || self.dirty() {
            return;
        }
        let Some(h) = &self.pair.win.h else { return };
        let again = undo.is_some();
        let (id, body, what, to) = match undo {
            Some(u) => (u.id.clone(), if u.all { json!({"all": true}) } else { json!({"names": u.names}) }, u, "戻す前の形".to_string()),
            None => {
                let (body, what) = h.restore(all);
                (h.sel.clone(), body, what, h.to())
            }
        };
        let then = move |me: &mut Self, got: Value, cx: &mut Cx| {
            // 出している表は、戻した後も名前で追う
            let name = me.pair.now.as_ref().map(|x| x.0.name().to_string());
            if !me.hist_wrote(&got, cx) {
                return;
            }
            let mine = cn::arr(&got["items"]).iter().find(|x| x["name"].as_str() == name.as_deref());
            (me.sel, me.pair.now) = (mine.and_then(|x| x["id"].as_i64()), None);
            let undo = got["before"].as_str().filter(|_| !again).map(|b| Undo { id: b.into(), ..what.clone() });
            me.hist_said(Hist::restored(&what, &to), undo);
            let n = if what.all { "全体".to_string() } else { format!("{} 表", got["restored"]) };
            me.pair.say(Mood::Ok, format!("✓ {n}を{to}に戻しました"));
            cx.emit(Ev::Changed);
        };
        self.push(("POST", format!("{}/restore", at(&id)), String::new(), body), "戻す", then, cx);
    }

    /// 窓のキー。窓が開いている間は、どのキーも下の頁へ渡さない。
    pub(super) fn hist_key(&mut self, k: &str) -> bool {
        if self.pair.win.h.is_none() {
            return false;
        }
        if k == "escape" && self.pair.pick.take().is_none() {
            self.pair.win.close();
        }
        true
    }

    // ---- 描く ----

    /// 一覧の上のボタン（履歴を見られる人だけ）。
    pub(super) fn hist_btn(&self, cx: &mut Cx) -> Option<Div> {
        self.conv_kept().then(|| {
            let b = ghost_btn("履歴と戻す").w_full().justify_center().h(u(28.)).id("cvHist").cursor_pointer();
            let b = b.on_click(cx.listener(|me, _, _, cx| me.hist_open(None, "", cx)));
            let b = tip(b, "変換表を書く前の形・手で取ったバックアップ・同梱のプリセットを選び、戻すと何が変わるかを見てから戻します");
            Row::new(div().flex().flex_col().mt(u(3.))).child(b, Some("cvHist".into())).done()
        })
    }

    /// 直している表の履歴（題の段に置く）。
    pub(super) fn hist_one(&self, name: &str, cx: &mut Cx) -> Option<(Btn, Option<SharedString>)> {
        self.conv_kept().then(|| {
            let (b, name) = (ghost_btn("履歴と戻す").h(u(28.)).id("cvHistOne").cursor_pointer(), name.to_string());
            let b = b.on_click(cx.listener(move |me, _, _, cx| me.hist_open(Some(name.clone()), "", cx)));
            (tip(b, "この表を含む時点だけを並べ、この表だけを戻せます（標準・同梱の形にも）"), Some("cvHistOne".into()))
        })
    }

    /// 窓（開いていなければ None）。w・h はアプリの窓の大きさ。
    pub(in crate::view::master) fn hist_box(&self, (w, h): (f32, f32), cx: &mut Cx) -> Option<Div> {
        let x = self.pair.win.h.as_ref()?;
        let (w, h) = ((w * 0.94).min(1180.), (h * 0.88).min(860.));
        let t = x.name.as_ref().map_or("変換表の履歴と戻す".to_string(), |n| format!("「{n}」の履歴と戻す"));
        let keep = x.list["keep"]["auto"].as_u64().unwrap_or(50);
        let note = format!("変換表を書くたびに、書く前の形を自動で残します（新しい {keep} 回分）");
        let shut = ghost_btn("閉じる").h(u(30.)).id("cvhShut").cursor_pointer().on_click(cx.listener(|me, _, _, cx| {
            me.pair.win.close();
            cx.notify();
        }));
        let head = div().flex().flex_none().items_center().gap(u(12.)).px(u(18.)).h(u(52.)).border_b_1().border_color(hex(pal::LINE));
        let t = line(t).flex_none().text_size(u(16.)).font_weight(FontWeight::BOLD);
        let head = Row::new(head).child(t, None).child(small(&note).flex_1().min_w_0(), None).child(shut, Some("cvhShut".into())).done();
        let right = match x.mode {
            Mode::Diff => self.hist_diff(x, w - LEFT - 1., cx),
            m => self.hist_sure(x, m, cx),
        };
        let body = div().flex().flex_1().min_h_0().child(self.hist_left(x, cx)).child(right);
        let card = div().flex().flex_col().w(u(w)).h(u(h)).rounded(u(12.)).overflow_hidden().bg(hex(pal::SURFACE)).text_size(u(fs::MD));
        let card = card.text_color(hex(pal::INK)).shadow(vec![drop_shadow(0., 18., 48., alpha(0x0a192d, 0.3))]);
        let card = card.child(head).child(self.hist_strip(x, cx)).children(self.hist_msg(x, cx)).child(body);
        let d = div().absolute().inset_0().occlude().flex().items_center().justify_center().bg(alpha(0x0f1e32, 0.32));
        Some(d.child(card))
    }

    /// 標準（「標準に戻す」の行き先）と、その決め直し。
    fn hist_strip(&self, x: &Hist, cx: &mut Cx) -> Div {
        let d = div().flex().flex_none().items_center().gap(u(8.)).px(u(18.)).py(u(8.)).bg(hex(pal::SURFACE_2)).border_b_1();
        let d = d.border_color(hex(pal::LINE)).text_size(u(13.));
        let now = div().flex_none().font_weight(FontWeight::BOLD).child(cn::word(&x.list["standard"]).to_string());
        let what = div().flex_none().text_color(hex(pal::MUTED)).child("標準（各表を戻す先）:");
        let mut r = Row::new(d).child(what, None).child(now, None).child(div().flex_1(), None);
        for (mode, t, id) in
            [(Mode::Now, "今の表を標準にする…", "cvhStdNow"), (Mode::Bundled, "同梱のプリセットを標準にする…", "cvhStdPre")]
        {
            let b = ghost_btn(t).h(u(28.)).when(x.mode == mode, |b| b.bg(hex(pal::INPUT_SOFT)).border_color(hex(pal::H_INPUT)));
            let b = b.id(id).cursor_pointer().on_click(cx.listener(move |me, _, _, cx| me.hist_std(mode, cx)));
            r = r.child(tip(b, "何がどう変わるかを見てから決めます（表の中身は変わりません）"), Some(id.into()));
        }
        r.done()
    }

    fn hist_msg(&self, x: &Hist, cx: &mut Cx) -> Option<Div> {
        let wait = self.pair.said.as_ref().filter(|s| s.0 == Mood::Wait);
        let said = x.msg.as_ref().map(|(ok, t)| (if *ok { Mood::Ok } else { Mood::Bad }, t.clone()));
        // 「元に戻す」は、知らせの文のすぐ後ろへ（帯の外の右端に置くと、文から離れて気づきにくい）
        let b = said_box(wait.or(said.as_ref())?).flex().items_center().gap(u(12.)).min_h(u(38.));
        let undo = x.undo.clone().filter(|_| wait.is_none()).map(|back| {
            let b = ghost_btn("元に戻す").h(u(26.)).id("cvhUndo").cursor_pointer();
            b.on_click(cx.listener(move |me, _, _, cx| me.hist_back(back.all, Some(back.clone()), cx)))
        });
        let b = match undo {
            Some(undo) => b.child(Row::new(div().flex_none()).child(undo, Some("cvhUndo".into())).done()),
            None => b,
        };
        Some(div().flex().flex_none().px(u(18.)).py(u(10.)).child(b))
    }

    fn hist_left(&self, x: &Hist, cx: &mut Cx) -> Div {
        let d = div().flex().flex_col().flex_none().w(u(LEFT)).min_h_0().gap(u(8.)).pl(u(18.)).py(u(12.)).border_r_1();
        let mut d = d.border_color(hex(pal::LINE));
        if let Some(n) = &x.name {
            let all = link_btn("全部の表の時点 ›").id("cvhAll").cursor_pointer().on_click(cx.listener(|me, _, _, cx| me.hist_all(cx)));
            let r = Row::new(div().flex().flex_none().items_center().justify_between().pr(u(12.)).text_size(u(fs::SM)));
            d = d.child(r.child(line(format!("「{n}」を含む時点")), None).child(all, Some("cvhAll".into())).done());
        }
        let mut pins = Row::new(div().flex().flex_col().flex_none().gap(u(6.)).pr(u(12.)));
        for p in x.pins() {
            pins = pins.children([self.hist_point(x, p, None, cx)]);
        }
        let head = |t: String| div().flex_none().text_size(u(fs::SM)).font_weight(FontWeight::BOLD).text_color(hex(pal::MUTED)).child(t);
        let bad = x.list["unreadable"].as_u64().filter(|n| *n > 0).map_or(String::new(), |n| format!("・読めない {n} は飛ばしました"));
        let head = head(format!("戻せる時点（新しい順{bad}）"));
        let mut list = div().gap(u(6.));
        for (i, p) in x.points().iter().enumerate() {
            // 札ごとに包む（送る面の子のままだと、押す所が送る前の位置で測られる）
            list = list.child(Row::new(div().flex().flex_col().flex_none()).children([self.hist_point(x, p, Some(i), cx)]).done());
        }
        if x.points().is_empty() {
            let t = if x.list.is_null() {
                "読んでいます…"
            } else {
                "まだありません。\n変換表を書くと、書く前の形がここに残ります"
            };
            list = list.child(div().text_size(u(fs::SM)).text_color(hex(pal::MUTED)).child(t));
        }
        let d = d.child(pins.done()).child(self.hist_make(x, cx)).child(head);
        d.child(rolled("cvh-list", &self.pair.win.left, list, pal::SURFACE).flex_1())
    }

    /// バックアップを取る（全体・この表だけ）。
    fn hist_make(&self, x: &Hist, cx: &mut Cx) -> Div {
        let busy = self.saving;
        let b =
            |t: &str| if busy { ghost_off(t.to_string()) } else { ghost_btn(t.to_string()) }.h(u(28.)).px(u(8.)).flex_1().justify_center();
        let all = b("＋ 全体を残す").id("cvhKeep").cursor_pointer().on_click(cx.listener(|me, _, _, cx| {
            if !me.saving {
                me.hist_keep(None, cx);
            }
        }));
        let all = tip(all, "今の全部の表を、手で取ったバックアップとして残します（標準は変わりません）");
        let r = Row::new(div().flex().flex_none().gap(u(6.)).pr(u(12.))).child(all, Some("cvhKeep".into()));
        if let Some(n) = x.name.clone() {
            let one = b("＋ この表だけ残す").id("cvhKeepOne").cursor_pointer().on_click(cx.listener(move |me, _, _, cx| {
                if !me.saving {
                    me.hist_keep(Some(n.clone()), cx);
                }
            }));
            return r.child(one, Some("cvhKeepOne".into())).done();
        }
        let open = self.pair.pick.as_deref() == Some("keep");
        let one = b("＋ 1 表だけ残す ▾").id("cvhKeepOne").cursor_pointer().on_click(cx.listener(|me, _, _, cx| me.hist_menu(cx)));
        let one = tip(one, "選んだ 1 表だけを残します");
        let Some(names) = open.then(|| self.pair.data.get(&Tab::Conv).map(|d| cn::arr(&d["items"]).to_vec())).flatten() else {
            return r.child(one, Some("cvhKeepOne".into())).done();
        };
        let mut l = Row::new(select_list().occlude().min_w(u(200.)));
        for x in &names {
            let n = cn::word(&x["name"]).to_string();
            let id = probe::id("cvhKeepAt", Some(&n));
            let o = select_opt(n.clone(), false).id(id.clone()).cursor_pointer();
            l = l.child(o.on_click(cx.listener(move |me, _, _, cx| me.hist_keep(Some(n.clone()), cx))), Some(id));
        }
        let l = l.done().on_mouse_down_out(cx.listener(|me, _, _, cx| {
            me.pair.shut = me.pair.pick.take();
            cx.notify();
        }));
        let r = r.child(one, Some("cvhKeepOne".into())).done();
        div().relative().flex_none().child(r).child(div().absolute().right(u(12.)).bottom_0().child(drop_right(28., l, 3)))
    }

    /// 時点の札（i は新しい順の番号。固定の時点は id で呼ぶ）。
    fn hist_point(&self, x: &Hist, p: &Value, i: Option<usize>, cx: &mut Cx) -> (Btn, Option<SharedString>) {
        let id = cn::word(&p["id"]).to_string();
        let name = probe::id("cvhPt", Some(&i.map_or(id.clone(), |i| i.to_string())));
        let on = x.mode == Mode::Diff && x.sel == id;
        let d = div().relative().flex().flex_col().flex_none().gap(u(1.)).px(u(11.)).py(u(6.)).rounded(u(8.)).border_1();
        let d = if on {
            d.border_color(hex(pal::H_INPUT)).bg(hex(pal::INPUT_SOFT))
        } else {
            d.border_color(hex(pal::LINE)).bg(hex(pal::SURFACE))
        };
        let d = d.when(!on, |d| d.hover(|s| s.border_color(hex(pal::H_INPUT))));
        let top = div().flex().items_center().gap(u(6.)).child(line(ch::title(p)).text_size(u(13.5)).font_weight(FontWeight::BOLD));
        let top = top.child(kind_tag(Kind::of(p))).children(ch::scope(p).map(|t| tag_of(t, pal::SURFACE, pal::RO_INK)));
        let vs = ch::versus(p, x.name.is_some());
        let same = vs == "今と同じ";
        let vs = line(vs).text_size(u(fs::SM)).text_color(hex(if same { pal::MUTED } else { pal::WARN_INK }));
        let vs = vs.when(!same, |d| d.font_weight(FontWeight::BOLD));
        // 残した人は段の右へ離して置き、切らない（長い理由の方を「…」にする。全部の字は指すと出る）
        let who = div().flex_none().text_size(u(fs::XS)).text_color(hex(if on { pal::RO_INK } else { pal::MUTED })).child(ch::who(p));
        let what = line(ch::reason(p).to_string()).flex_1().min_w_0().text_size(u(fs::SM)).text_color(hex(pal::RO_INK));
        let what = div().flex().items_center().gap(u(8.)).child(what).child(who);
        let bar = on.then(|| div().absolute().left_0().top(u(5.)).bottom(u(5.)).w(u(3.)).rounded(u(2.)).bg(hex(pal::H_INPUT)));
        let d = d.children(bar);
        let (why, d) = (ch::why(p), d.child(top).child(what).child(vs).id(name.clone()));
        let d = d.cursor_pointer().on_click(cx.listener(move |me, _, _, cx| me.hist_pick(id.clone(), cx)));
        (tip(d, why), Some(name))
    }

    /// 右: 戻すと何が変わるか。
    fn hist_diff(&self, x: &Hist, w: f32, cx: &mut Cx) -> Div {
        let box_ = div().flex().flex_col().flex_1().min_w_0().min_h_0();
        let hint = |t: &str| div().p(u(18.)).text_color(hex(pal::MUTED)).child(t.to_string());
        if x.det.is_null() {
            let t = if x.msg.as_ref().is_some_and(|m| !m.0) {
                "左の時点を押すと、戻すと何が変わるかを出します"
            } else {
                "読んでいます…"
            };
            return box_.child(hint(t));
        }
        let p = &x.det["point"];
        let top =
            div().flex().items_center().gap(u(8.)).child(line(ch::title(p)).flex_none().text_size(u(16.)).font_weight(FontWeight::BOLD));
        let top = top.child(kind_tag(Kind::of(p))).children(ch::scope(p).map(|t| tag_of(t, pal::SURFACE, pal::RO_INK)));
        let top = top.child(line(ch::why(p)).min_w_0().text_size(u(fs::SM)).text_color(hex(pal::MUTED)));
        let [a, b, c] = x.say();
        let say = div().flex().text_size(u(13.)).child(a).child(div().font_weight(FontWeight::BOLD).child(b)).child(c);
        let std = x.std_move().map(|(a, b)| {
            let d = div().text_size(u(13.)).text_color(hex(pal::WARN_INK));
            d.child(format!("全体を戻すと、標準も「{a}」から「{b}」に戻ります"))
        });
        let held = self.dirty();
        let off = held || self.saving;
        let (t, ok) = x.go();
        let go = if ok && !off {
            primary_btn(t).id("cvhGo").cursor_pointer().on_click(cx.listener(|me, _, _, cx| me.hist_back(false, None, cx)))
        } else {
            primary_btn_off(t).id("cvhGo")
        };
        let mut acts = Row::new(div().flex().items_center().gap(u(8.)).mt(u(4.))).child(go, Some("cvhGo".into()));
        if let Some(t) = x.go_all() {
            let b = if off { ghost_off(t) } else { ghost_btn(t) }.id("cvhGoAll");
            let b = b.when(!off, |b| b.cursor_pointer().on_click(cx.listener(|me, _, _, cx| me.hist_back(true, None, cx))));
            acts = acts.child(b, Some("cvhGoAll".into()));
        }
        let note = div().flex_1().min_w_0().text_size(u(fs::SM)).line_height(u(18.));
        let (words, ink) = match (held, x.changes().is_empty()) {
            (true, _) => (HELD, pal::DANGER),
            (_, true) => ("今と同じなので、戻す表はありません", pal::MUTED),
            _ => ("戻した後でも取り消せます（戻す前の形も自動で残します）", pal::MUTED),
        };
        let note = note.text_color(hex(ink)).child(words);
        let head = div().flex().flex_col().flex_none().gap(u(5.)).px(u(18.)).pt(u(12.)).pb(u(10.)).child(top).child(say).children(std);
        let head = head.child(acts.child(note, None).done());
        box_.child(head).child(self.hist_table(x, w - 36., cx))
    }

    /// 変わる表の並びと、開いた表の行。
    fn hist_table(&self, x: &Hist, w: f32, cx: &mut Cx) -> Div {
        let one = x.name.is_some();
        let skip = usize::from(one);
        let cells = ["", "表", "今", "戻すと"];
        let head =
            div().flex().children((skip..4).map(|i| th(cells[i], Some(COLS[i])))).child(th("変わる所", None)).child(th("", Some(MORE)));
        let mut list = Row::new(div().flex().flex_col());
        if !x.changes().is_empty() {
            list = list.child(head.h(u(28.)).items_center().bg(hex(pal::SURFACE_2)), None);
        }
        for t in x.changes() {
            let name = cn::word(&t["name"]).to_string();
            let open = x.open.as_ref() == Some(&name);
            let d = div().flex().items_center().min_h(u(36.)).py(u(4.)).border_t_1().border_color(hex(pal::LINE_SOFT)).text_size(u(13.));
            let mut r = Row::new(d);
            if !one {
                let (id, n) = (probe::id("cvhPick", Some(&name)), name.clone());
                let c = div().flex().flex_none().justify_center().w(u(COLS[0])).id(id.clone()).cursor_pointer();
                let c = c.child(checkbox_in(x.picks.contains(&name), false, false, pal::H_INPUT, 16.)).on_click(cx.listener(
                    move |me, _, _, cx| {
                        if let Some(h) = &mut me.pair.win.h {
                            h.flip(&n);
                        }
                        cx.notify();
                    },
                ));
                r = r.child(tip(c, format!("「{name}」を戻す")), Some(id));
            }
            let num = |k: &str, i: usize| td(ch::lines(t[k].as_u64()), Some(COLS[i]));
            r = r.child(td(name.clone(), Some(COLS[1])).font_weight(FontWeight::BOLD), None);
            r = r.child(num("now", 2), None).child(num("then", 3), None);
            let (st, words) = (ch::st(t), ch::changes(t).into_iter().enumerate());
            let words = words.map(|(i, t)| div().flex_none().child(if i > 0 { format!("・{t}") } else { t }));
            let what = div()
                .flex()
                .flex_wrap()
                .flex_1()
                .min_w_0()
                .items_center()
                .px(u(8.))
                .child(div().flex().flex_none().w(u(62.)).child(st_tag(st)))
                .children(words);
            r = r.child(what, None);
            let mut more = div().flex().flex_none().justify_end().w(u(MORE)).pr(u(4.));
            if !cn::arr(&t["rows"]).is_empty() {
                let (id, n) = (probe::id("cvhRows", Some(&name)), name.clone());
                let b = link_btn(if open { "行を閉じる ▴" } else { "行を見る ▾" }).id(id.clone()).cursor_pointer();
                let b = b.on_click(cx.listener(move |me, _, _, cx| {
                    if let Some(h) = &mut me.pair.win.h {
                        h.unfold(&n);
                    }
                    cx.notify();
                }));
                more = Row::new(more).child(b, Some(id)).done();
            }
            list = list.child(r.child(more, None).done(), None);
            if open {
                list = list.child(rows_box(t), None);
            }
        }
        let same = x.same();
        if !same.is_empty() {
            let t = if one {
                "この表は変わりません".into()
            } else {
                format!("変わらない {} 表: {}", same.len(), same.join("・"))
            };
            let t = div().flex_1().min_w_0().text_color(hex(pal::MUTED)).line_height(u(20.)).child(t);
            let d = div().flex().gap(u(8.)).px(u(8.)).py(u(8.)).border_t_1().border_color(hex(pal::LINE_SOFT)).text_size(u(fs::SM));
            list = list.child(d.child(st_tag(St::Same)).child(t), None);
        }
        rolled("cvh-right", &self.pair.win.right, div().child(list.done().w(u(w))), pal::SURFACE).flex_1().mx(u(18.)).mb(u(12.))
    }

    /// 右: 標準を決める前の確かめ。
    fn hist_sure(&self, x: &Hist, mode: Mode, cx: &mut Cx) -> Div {
        let now = mode == Mode::Now;
        let t = if now { "今の表を標準にしますか？" } else { "同梱のプリセットを標準にしますか？" };
        let n = self.pair.data.get(&Tab::Conv).map_or(0, |d| cn::arr(&d["items"]).len());
        let what = if now {
            format!("今の {n} 表を、各表を戻す先にします。")
        } else {
            "各表を戻す先を、アプリに入っている元の形にします。".into()
        };
        let say = div().flex().text_size(u(13.)).child(div().font_weight(FontWeight::BOLD).child("表の中身は変わりません。")).child(what);
        let old = div().text_size(u(13.)).child(format!("今の標準（{}）は時点に残すので、あとで戻せます。", cn::word(&x.list["standard"])));
        let yes = if now { "今の表を標準にする" } else { "同梱のプリセットを標準にする" };
        let yes = if self.saving { primary_btn_off(yes) } else { primary_btn(yes) }.id("cvhStdYes").cursor_pointer();
        let yes = yes.on_click(cx.listener(|me, _, _, cx| {
            if !me.saving {
                me.hist_set_std(cx);
            }
        }));
        let no = ghost_btn("やめる").h(u(30.)).id("cvhStdNo").cursor_pointer().on_click(cx.listener(|me, _, _, cx| {
            if let Some(h) = &mut me.pair.win.h {
                h.mode = Mode::Diff;
            }
            cx.notify();
        }));
        let acts = Row::new(div().flex().items_center().gap(u(8.)).mt(u(4.)))
            .child(yes, Some("cvhStdYes".into()))
            .child(no, Some("cvhStdNo".into()));
        let head = div().flex().flex_col().flex_none().gap(u(5.)).px(u(18.)).pt(u(12.)).pb(u(10.));
        let head = head.child(div().text_size(u(16.)).font_weight(FontWeight::BOLD).child(t)).child(say).child(old).child(acts.done());
        let cols = [Some(200.), Some(110.), Some(150.), None];
        let heads = ["表", "今の表", "今の戻す先", "決めた後の戻す先"];
        let top =
            div().flex().items_center().h(u(28.)).bg(hex(pal::SURFACE_2)).children(heads.into_iter().zip(cols).map(|(t, w)| th(t, w)));
        let row = |r: &ch::StdRow| {
            let same = r.std == r.then;
            let d = div().flex().items_center().h(u(34.)).border_t_1().border_color(hex(pal::LINE_SOFT)).text_size(u(13.));
            let d = d.when(same, |d| d.text_color(hex(pal::MUTED))).child(td(r.name.clone(), cols[0]).font_weight(FontWeight::BOLD));
            let d = d.child(td(format!("{} 行", r.now), cols[1])).child(td(ch::lines(r.std), cols[2]));
            d.child(td(ch::lines(r.then), Some(70.))).child(st_tag(if same { St::Same } else { St::Chg }))
        };
        let list = div().flex().flex_col().child(top).children(x.std.iter().map(row));
        let list = rolled("cvh-right", &self.pair.win.right, div().child(list), pal::SURFACE)
            .flex_1()
            .ml(u(18.))
            .mr(u(18. - ROLL - 2.))
            .mb(u(12.));
        div().flex().flex_col().flex_1().min_w_0().min_h_0().child(head).child(list)
    }

    /// 窓の字（Web の窓の字と比べる）。
    pub(in crate::view::master) fn hist_shown(&self) -> Value {
        let Some(x) = &self.pair.win.h else { return Value::Null };
        let card = |p: &Value| {
            let on = x.mode == Mode::Diff && p["id"] == x.sel.as_str();
            json!([ch::title(p), Kind::of(p).word(), ch::scope(p), ch::why(p), ch::versus(p, x.name.is_some()), on])
        };
        let det = (x.mode == Mode::Diff && !x.det.is_null()).then(|| {
            let (go, ok) = x.go();
            let tables = x.changes().into_iter().map(|t| {
                let name = cn::word(&t["name"]);
                let rows: Option<Vec<_>> = (x.open.as_deref() == Some(name))
                    .then(|| ch::rows(t).into_iter().map(|(i, a, st, b)| json!([i, a, st.word(), b])).collect());
                let on = x.name.is_none().then(|| x.picks.iter().any(|p| p == name));
                json!([
                    on,
                    name,
                    ch::lines(t["now"].as_u64()),
                    ch::lines(t["then"].as_u64()),
                    ch::st(t).word(),
                    ch::changes(t).join("・"),
                    rows
                ])
            });
            json!({"title": ch::title(&x.det["point"]), "say": x.say().concat(), "std": x.std_move(), "go": [go, ok], "all": x.go_all(),
                "tables": tables.collect::<Vec<_>>(), "same": x.name.is_none().then(|| x.same())})
        });
        let sure = (x.mode != Mode::Diff).then(|| {
            let rows = x.std.iter().map(|r| json!([r.name, format!("{} 行", r.now), ch::lines(r.std), ch::lines(r.then), r.std == r.then]));
            json!([x.mode == Mode::Now, rows.collect::<Vec<_>>()])
        });
        json!({"name": x.name, "standard": x.list["standard"], "msg": x.msg.as_ref().map(|m| &m.1), "undo": x.undo.is_some(),
            "pins": x.pins().map(card).collect::<Vec<_>>(), "points": x.points().iter().map(card).collect::<Vec<_>>(), "det": det, "sure": sure})
    }
}

/// 縦に送る面と、いつも見える送り棒（棒の幅は右に空ける）。list の子が、送る先（scroll_to_item）の番号になる。
pub(in crate::view::master) fn rolled(id: &'static str, s: &ScrollHandle, list: Div, bg: u32) -> Div {
    let bar = crate::view::calctable::skin(Scrollbar::vertical(s).id(SharedString::from(format!("{id}-bar"))), bg);
    let bar = div().absolute().top_0().bottom_0().right_0().w(u(ROLL)).child(bar);
    let list = list.id(id).flex().flex_col().min_h_0().pr(u(ROLL + 2.)).overflow_y_scroll().track_scroll(s);
    div().relative().flex().flex_col().min_h_0().child(list).child(bar)
}

/// 開いた表の行の違い。
fn rows_box(t: &Value) -> Div {
    const W: [f32; 3] = [52., 250., 76.];
    let none = |t: &str| t.starts_with('（') && t != "（空欄）";
    let head = div().flex().items_center().h(u(26.)).children(["行", "今の出す値", ""].into_iter().zip(W).map(|(t, w)| th(t, Some(w))));
    let d = div().flex().flex_col().ml(u(30.)).mr(u(4.)).mb(u(8.)).rounded(u(6.)).border_1().border_color(hex(pal::LINE));
    let d = d.bg(hex(pal::SURFACE_1)).child(head.child(th("戻すと", None)));
    d.children(ch::rows(t).into_iter().map(|(i, now, st, then)| {
        let ink = |t: &str| hex(if none(t) { pal::MUTED } else { pal::INK });
        let r = div().flex().items_center().min_h(u(28.)).border_t_1().border_color(hex(pal::LINE_SOFT)).text_size(u(13.));
        let r = r.child(td(i.to_string(), Some(W[0])).text_color(hex(pal::MUTED)));
        let a = td(now.clone(), Some(W[1])).text_color(ink(&now)).when(st == St::Gone, |d| d.line_through().text_color(hex(pal::DANGER)));
        r.child(a).child(div().flex().flex_none().w(u(W[2])).child(st_tag(st))).child(td(then.clone(), None).text_color(ink(&then)))
    }))
}

fn th(t: &str, w: Option<f32>) -> Div {
    let d = line(t.to_string()).px(u(8.)).text_size(u(fs::SM)).font_weight(FontWeight::BOLD).text_color(hex(pal::MUTED));
    sized(d, w)
}

fn td(t: String, w: Option<f32>) -> Div {
    sized(line(t).px(u(8.)), w)
}

fn sized(d: Div, w: Option<f32>) -> Div {
    match w {
        Some(w) => d.flex_none().w(u(w)),
        None => d.flex_1().min_w_0(),
    }
}

fn tag_of(t: String, bg: u32, ink: u32) -> Div {
    let d = div().flex_none().px(u(7.)).rounded(u(5.)).border_1().border_color(hex(if bg == pal::SURFACE { pal::POP_LINE } else { bg }));
    d.bg(hex(bg)).text_color(hex(ink)).text_size(u(11.)).line_height(u(17.)).font_weight(FontWeight::BOLD).child(t)
}

fn kind_tag(k: Kind) -> Div {
    let (bg, ink) = match k {
        // 緑は「標準」と「戻る」だけ（どちらでもない同梱は紫）
        Kind::Bundled => (0xf0ebfa, 0x5b3d99),
        Kind::Standard => (pal::OK_BG, pal::OK),
        Kind::Hand => (pal::INFO_SOFT, pal::INFO_INK),
        Kind::Auto => (pal::PLAIN_SOFT, pal::PLAIN_INK),
    };
    tag_of(k.word().into(), bg, ink)
}

fn st_tag(s: St) -> Div {
    let (bg, ink) = match s {
        St::Chg => (pal::AMBER_SOFT, pal::AMBER_INK),
        St::Same => (pal::PLAIN_SOFT, pal::PLAIN_INK),
        St::Back => (pal::OK_BG, pal::OK),
        St::Gone => (pal::DANGER_BG, 0xa33a2c),
    };
    tag_of(s.word().into(), bg, ink)
}

//! マスタ管理の「マスタの置き場」の頁: いまの置き場・全員の置き場・置き場を変える欄・これまでの置き場。
//! 決まりは `model::placeform`。今の画面との違い:
//! - これまでの置き場は、1 手で上の欄へ入る（道を写して打ち直さない）
//! - 結果は頁のいちばん上の帯で言い、次の手まで残す

use super::pair::rolled;
use super::rows::chip;
use super::sources::{said_box, Mood, Said};
use super::srcform::pick_btn;
use super::*;
use crate::model::conv::{arr, word};
use crate::model::master::Tone;
use crate::model::pathpick::same;
use crate::model::placeform::{self as pf, Kind, Tag};
use crate::model::srcform::Pick;
use crate::theme::mono_font;
use crate::view::pathpick::{self, PathPick};
use crate::widgets::{edit_field, ghost_btn, primary_btn, primary_btn_off};
use gpui::px;

/// 打つのが止まってから確かめるまでの間。
const REST: Duration = Duration::from_millis(350);
const WIDE: f32 = 1040.;
const PICK: Pick = Pick {
    purpose: "master",
    title: "マスタの置き場を置く場所を選ぶ",
    note: "マスタを入れる、上のフォルダを選びます（印つきを選ぶと、そこへ切り替えます）。",
};

/// 変えられるかの様子。
#[derive(Clone, Default)]
enum Check {
    #[default]
    None,
    /// 送らずに分かること・確かめている間の字（押せないボタンの隣に出す）
    Say(String),
    Got(Value),
}

/// 欄（上のフォルダ・名前）。
#[derive(Clone, Copy, PartialEq)]
enum Part {
    Parent,
    Name,
}

#[derive(Default)]
pub(super) struct Spot {
    d: Value,
    err: Option<String>,
    parent: String,
    name: String,
    /// 打つ欄（値を外から入れたときは作り直す）
    ins: Option<[Entity<InputState>; 2]>,
    /// よく使う場所
    places: Vec<Value>,
    path: Option<Entity<PathPick>>,
    check: Check,
    seq: usize,
    said: Option<Said>,
    roll: ScrollHandle,
}

impl Spot {
    pub(super) fn close(&mut self) {
        *self = Spot { seq: self.seq + 1, ..Spot::default() };
    }

    /// 結果の帯（頁のいちばん上）が見える所へ送る。
    fn to_top(&self) {
        self.roll.set_offset(gpui::point(px(0.), px(0.)));
    }

    pub(super) fn say(&mut self, mood: Mood, words: String) {
        self.said = Some((mood, words));
        self.to_top();
    }
}

fn why(got: &Value) -> Option<String> {
    got["error"].as_str().map(str::to_string)
}

impl Master {
    // ---- 読む ----

    /// 読み直す。欄は、まだ開いていなければ、いまの置き場から始める。
    pub(super) fn sp_load(&mut self, cx: &mut Cx) {
        let (a, b) = (api(cx).get(cx, "/api/masters/place", String::new()), api(cx).get(cx, "/api/fs/places", String::new()));
        cx.spawn(async move |this, cx| {
            let (got, places) = (a.await, b.await);
            let _ = this.update(cx, |me, cx| {
                let s = &mut me.spot;
                s.places = places.map(|p| arr(&p["items"]).to_vec()).unwrap_or_default();
                match got {
                    Ok(d) => {
                        let first = s.d.is_null();
                        (s.d, s.err) = (d, None);
                        if first {
                            let cur = pf::now(&s.d).to_string();
                            let (p, n) = if cur.is_empty() { (String::new(), "Masters".into()) } else { pf::split(&cur) };
                            me.sp_fill(p, Some(n), cx);
                        }
                    }
                    Err(e) => s.err = Some(format!("置き場を読めませんでした: {e}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// 欄へ値を入れる（名前は None なら、いまのまま）。
    fn sp_fill(&mut self, parent: String, name: Option<String>, cx: &mut Cx) {
        let s = &mut self.spot;
        (s.parent, s.ins) = (parent, None);
        if let Some(n) = name {
            s.name = n;
        }
        self.sp_check(false, cx);
    }

    /// 変えられるかを確かめる。rest: 打っている途中なので、止まるまで待つ。
    fn sp_check(&mut self, rest: bool, cx: &mut Cx) {
        let s = &mut self.spot;
        s.seq += 1;
        if s.d["canChange"] != true {
            return;
        }
        if let Some(t) = pf::early(pf::now(&s.d), &s.parent, &s.name) {
            s.check = Check::Say(t.into());
            return cx.notify();
        }
        // 前の答えは、値が変わった時点で使わない（押せるボタンも止める）
        s.check = Check::Say("確かめています…".into());
        let (my, body) = (s.seq, json!({"parent": s.parent, "name": s.name}));
        let hold = api(cx).hold();
        cx.spawn(async move |this, cx| {
            if rest {
                cx.background_executor().timer(REST).await;
            }
            let Ok(Some(task)) = this.update(cx, |me, cx| {
                (me.spot.seq == my).then(|| api(cx).send_keep(cx, "POST", "/api/masters/place/check", String::new(), body))
            }) else {
                return;
            };
            let got = task.await.unwrap_or_else(|e| json!({"ok": false, "error": e}));
            drop(hold);
            let _ = this.update(cx, |me, cx| {
                if me.spot.seq == my {
                    me.spot.check = Check::Got(got);
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    // ---- 変える ----

    fn sp_ready(&self) -> Option<&Value> {
        match &self.spot.check {
            Check::Got(v) if pf::kind(v) != Kind::No && !self.saving => Some(v),
            _ => None,
        }
    }

    fn sp_go(&mut self, cx: &mut Cx) {
        let Some(pl) = self.sp_ready() else { return };
        let words = if pl["mode"] == "switch" { "切り替えています…" } else { "写しています…" };
        self.spot.say(Mood::Wait, words.into());
        let body = json!({"parent": self.spot.parent, "name": self.spot.name});
        let then = |me: &mut Self, got: Value, cx: &mut Cx| match why(&got) {
            Some(e) => me.spot.say(Mood::Bad, format!("✕ {e}")),
            None => me.sp_moved(got, cx),
        };
        self.push(("POST", "/api/masters/place/move".into(), String::new(), body), "変更", then, cx);
    }

    /// 変えた: 配る版の覚えにも新しい置き場を書き、全員の PC が移れるようにする。
    fn sp_moved(&mut self, got: Value, cx: &mut Cx) {
        let dest = word(&got["dest"]).to_string();
        let body = json!({ "dir": dest });
        let then = move |me: &mut Self, pin: Value, cx: &mut Cx| {
            let bad = why(&pin);
            let mut lines = vec![format!(
                "✓ マスタの置き場を {dest} に変えました。{}",
                if bad.is_none() {
                    "配る版の覚えにも書いたので、全員の PC が数秒〜30 分で移ります。"
                } else {
                    ""
                }
            )];
            lines.extend(Some(word(&got["warning"]).to_string()).filter(|t| !t.is_empty()));
            lines.extend(
                bad.map(|e| format!("配る版の覚えに新しい置き場を書けませんでした（{e}）。ほかの PC は前の置き場の印をたどって移ります。")),
            );
            let mood = if lines.len() > 1 { Mood::Wait } else { Mood::Ok };
            me.sp_fresh((mood, lines.join("\n")), cx);
        };
        self.push(("POST", "/__desktop/release/masters".into(), String::new(), body), "変更", then, cx);
    }

    /// この PC を全員の置き場へ切り替える。
    fn sp_follow(&mut self, cx: &mut Cx) {
        let dir = word(&self.spot.d["pin"]["dir"]).to_string();
        let (parent, name) = pf::split(&dir);
        let then = move |me: &mut Self, got: Value, cx: &mut Cx| match why(&got) {
            Some(e) => me.spot.say(Mood::Bad, format!("✕ そろえられませんでした: {e}")),
            None => me.sp_fresh((Mood::Ok, format!("✓ この PC のマスタの置き場を、全員の置き場（{dir}）に切り替えました。")), cx),
        };
        let body = json!({"parent": parent, "name": name});
        self.push(("POST", "/api/masters/place/move".into(), String::new(), body), "変更", then, cx);
    }

    /// この PC の置き場を、全員の置き場にする。
    fn sp_publish(&mut self, cx: &mut Cx) {
        let dir = pf::now(&self.spot.d).to_string();
        let then = move |me: &mut Self, got: Value, cx: &mut Cx| match why(&got) {
            Some(e) => me.spot.say(Mood::Bad, format!("✕ 配れませんでした: {e}")),
            None => {
                let words = format!("✓ この PC の置き場（{dir}）を、全員のマスタの置き場にしました。全員の PC が数秒〜30 分で移ります。");
                me.spot.say(Mood::Ok, words);
                me.sp_load(cx);
            }
        };
        self.push(("POST", "/__desktop/release/masters".into(), String::new(), json!({"dir": ""})), "変更", then, cx);
    }

    /// 置き場が変わった: 読んであるマスタを、全部新しい置き場から読み直す。
    fn sp_fresh(&mut self, said: Said, cx: &mut Cx) {
        self.spot.close();
        self.spot.said = Some(said);
        self.sp_load(cx);
        self.revs.clear();
        let first = self.status(cx);
        cx.spawn(async move |this, cx| {
            first.await;
            let _ = this.update(cx, |me, cx| {
                for t in Tab::ALL.into_iter().filter(|t| t.def().is_some() || t.own()) {
                    if me.have(t) {
                        me.load(t, cx);
                    }
                }
                cx.emit(Ev::Changed);
            });
        })
        .detach();
    }

    fn sp_pick(&mut self, cx: &mut Cx) {
        if self.spot.path.is_some() {
            return;
        }
        let v = cx.new(|cx| PathPick::new(PICK, self.spot.parent.clone(), String::new(), cx));
        cx.subscribe(&v, |me: &mut Self, v, ev: &pathpick::Ev, cx| {
            me.spot.path = None;
            if let pathpick::Ev::Picked(p) = ev {
                let place = v.read(cx).marked() || pf::chips(&me.spot.places, "").iter().any(|c| c.2 && same(&c.1, p));
                let (a, b) = pf::picked(p, place);
                me.sp_fill(a, b, cx);
            }
            cx.notify();
        })
        .detach();
        self.spot.path = Some(v);
        cx.notify();
    }

    // ---- 描く ----

    fn sp_dress(&mut self, window: &mut Window, cx: &mut Cx) {
        let s = &mut self.spot;
        if s.ins.is_some() || s.d["canChange"] != true {
            return;
        }
        let make = |part: Part, v: String, hint: &'static str, window: &mut Window, cx: &mut Cx| {
            let st = cx.new(|cx| InputState::new(window, cx).placeholder(hint).default_value(v));
            cx.subscribe(&st, move |me: &mut Self, st, ev: &InputEvent, cx| match ev {
                InputEvent::Change => {
                    let v = st.read(cx).value().to_string();
                    let at = if part == Part::Parent { &mut me.spot.parent } else { &mut me.spot.name };
                    if *at != v {
                        *at = v;
                        me.sp_check(true, cx);
                    }
                }
                InputEvent::PressEnter { .. } => me.sp_go(cx),
                _ => {}
            })
            .detach();
            st
        };
        let parent = make(Part::Parent, s.parent.clone(), "例: \\\\サーバー\\共有\\検査データ", window, cx);
        s.ins = Some([parent, make(Part::Name, s.name.clone(), "", window, cx)]);
    }

    pub(super) fn sp_page(&mut self, window: &mut Window, cx: &mut Cx) -> Div {
        self.sp_dress(window, cx);
        let d = div().flex().flex_col().pl(u(18.)).pr(u(4.)).pt(u(10.)).bg(hex(pal::SURFACE)).rounded_br(u(CORNER));
        let s = &self.spot;
        if s.d.is_null() {
            let t = s.err.clone().unwrap_or_else(|| "読んでいます…".into());
            return d.child(div().py(u(40.)).flex().justify_center().text_color(hex(pal::MUTED)).child(t));
        }
        let col = div().flex().flex_col().flex_none().gap(u(10.)).w_full().max_w(u(WIDE)).pr(u(6.)).pb(u(10.));
        let col = col.children(s.said.as_ref().map(|s| div().flex().child(said_box(s))));
        let col = col.child(self.sp_now()).child(self.sp_pin(cx)).child(self.sp_form(window, cx)).child(self.sp_hist(cx));
        d.child(rolled("spRoll", &s.roll, div().child(col), pal::SURFACE).flex_1())
    }

    /// いまの置き場。
    fn sp_now(&self) -> Div {
        let (d, at) = (&self.spot.d, Place::of(&self.spot.d));
        let (bg, ink) = match at {
            Place::Local => (pal::PLAIN_SOFT, pal::PLAIN_INK),
            Place::Down => (pal::DANGER_BG, pal::DANGER),
            Place::Shared | Place::Checking => (0xe3f4f1, 0x1d6b62),
        };
        let dot = div().flex_none().size(u(8.)).rounded(u(4.)).bg(hex(ink));
        let tag = div().flex().flex_none().items_center().gap(u(6.)).h(u(24.)).px(u(10.)).rounded(u(12.)).bg(hex(bg)).text_color(hex(ink));
        let tag = tag.text_size(u(12.)).font_weight(FontWeight::BOLD).child(dot).child(sp_tag(at));
        let (what, from) = pf::about(d);
        let dir = div().text_size(u(fs::LG)).line_height(u(22.)).font_weight(FontWeight::BOLD);
        let dir = match pf::now(d) {
            "" => dir.child("この PC の中だけ"),
            p => dir.font_family(mono_font()).child(p.to_string()),
        };
        let text =
            div().flex().flex_col().flex_1().min_w_0().gap(u(3.)).child(dir).child(note(format!("{what} {from}").trim().to_string()));
        let d = div().flex().gap(u(12.)).px(u(16.)).py(u(11.)).rounded(u(10.)).border_1().border_color(hex(pal::LINE));
        d.bg(hex(pal::SURFACE_2)).child(tag).child(text)
    }

    /// 全員のマスタの置き場。ずれているときだけ、橙の行と直す手を出す。
    fn sp_pin(&self, cx: &mut Cx) -> Div {
        let p = pf::pin(&self.spot.d);
        let d = div().flex().flex_wrap().items_center().gap_x(u(8.)).gap_y(u(6.)).px(u(14.)).py(u(8.)).rounded(u(10.)).border_1();
        let d = match p.same {
            Some(false) => d.border_color(hex(pal::AMBER_LINE)).bg(hex(pal::AMBER_SOFT)),
            _ => d.border_color(hex(pal::LINE)).bg(hex(pal::SURFACE)),
        };
        let head = div().id("spPinHead").flex_none().text_size(u(13.5)).font_weight(FontWeight::BOLD).child("全員のマスタの置き場");
        let head = if p.tip.is_empty() { head } else { tip(head, p.tip.clone()) };
        let mut r = Row::new(d.text_size(u(13.))).child(head, None);
        if !p.dir.is_empty() {
            let code = div().id("spPinDir").flex_none().px(u(6.)).py(u(1.)).rounded(u(4.)).bg(hex(pal::SURFACE_4)).font_family(mono_font());
            r = r.child(tip(code.text_size(u(fs::SM)).child(pf::short(&p.dir)), p.dir.clone()), None);
        }
        for (i, t) in p.tags.iter().enumerate() {
            r = r.child(self.sp_chip(i, t, p.same == Some(true)), None);
        }
        if !p.note.0.is_empty() {
            let t = div().id("spPinNote").text_color(hex(pal::MUTED)).child(p.note.0);
            r = r.child(if p.note.1.is_empty() { t } else { tip(t, p.note.1) }, None);
        }
        r = r.child(div().flex_1(), None);
        if p.follow {
            let b = if self.saving {
                primary_btn_off("この PC をそろえる")
            } else {
                primary_btn("この PC をそろえる").cursor_pointer()
            };
            let b = b.id("spFollow").on_click(cx.listener(|me, _, _, cx| {
                if !me.saving {
                    me.sp_follow(cx);
                }
            }));
            let words = "この PC のマスタの置き場を、全員の置き場に切り替えます（写さずに切り替える）";
            r = r.child(tip(b, words), Some("spFollow".into()));
        }
        if p.publish {
            let b = ghost_btn("この PC の置き場を配る").h(u(30.)).id("spPublish").cursor_pointer();
            let b = b.on_click(cx.listener(|me, _, _, cx| {
                if !me.saving {
                    me.sp_publish(cx);
                }
            }));
            let here = if pf::now(&self.spot.d).is_empty() { "手元のみ" } else { pf::now(&self.spot.d) };
            r = r.child(tip(b, format!("この PC の置き場（{here}）を、配る版の覚えに書いて全員に配ります")), Some("spPublish".into()));
        }
        r.done()
    }

    fn sp_chip(&self, i: usize, (t, why, care): &Tag, same: bool) -> Stateful<Div> {
        let tone = match (i, care) {
            (_, true) => Tone::Amber,
            (0, _) if same => Tone::Ok,
            _ => Tone::Plain,
        };
        // 橙の帯の中では、札の地が帯に溶けるので、白い地と枠にする
        let d = match care {
            true => chip(&format!("⚠ {t}"), tone).bg(hex(pal::SURFACE)).border_1().border_color(hex(pal::AMBER_LINE)),
            false => chip(t, tone),
        };
        let d = d.id(("spTag", i));
        if why.is_empty() {
            d
        } else {
            tip(d, why.clone())
        }
    }

    /// 置き場を変える欄。
    fn sp_form(&self, window: &mut Window, cx: &mut Cx) -> Div {
        let s = &self.spot;
        let card = sec(
            "置き場を変える",
            "変えると、配る版の覚えにも新しい置き場を書きます。全員の PC が、起動したとき・30 分ごとに受け取って移ります。",
        );
        let Some([parent, name]) = &s.ins else {
            let why = Some(word(&s.d["why"])).filter(|t| !t.is_empty()).unwrap_or("この PC では置き場を変えられません。");
            return card.child(note(format!("{why} 変えるときは、開発者・メンテナンス者の PC から変えてください。")));
        };
        let cur = pf::now(&s.d);
        // 共有のときは、下の案内（変えたい所だけ直す）だけで足りる
        let lead = cur.is_empty().then(|| note("共有フォルダ（全員の PC から届く所）と、マスタを入れるフォルダの名前を決めます。".into()));
        let label = |t: &str| div().text_size(u(fs::SM)).font_weight(FontWeight::BOLD).text_color(hex(pal::MUTED)).child(t.to_string());
        let on = |st: &Entity<InputState>, cx: &Cx| st.read(cx).focus_handle(cx).is_focused(window);
        let (a, b) = (on(parent, cx), on(name, cx));
        let field = |st: &Entity<InputState>, on: bool| edit_field(st, 32., 13.5, on, false).flex_1().min_w_0().font_family(mono_font());
        let open = s.path.clone();
        let pick = pick_btn("spPick".into(), PICK.purpose, open.is_some());
        let pick = pick.on_click(cx.listener(|me, _, _, cx| me.sp_pick(cx)));
        let up = Row::new(div().flex().items_center().gap(u(6.))).child(field(parent, a), Some("spParent".into()));
        let up = up.child(pick, Some("spPick".into())).done();
        // 窓は、欄の左の端にそろえて下に開く
        let up = div().relative().child(up);
        let up = up.children(open.map(|v| div().absolute().left_0().bottom_0().child(crate::widgets::drop_list(32., v, 3))));
        let down = Row::new(div().flex()).child(field(name, b), Some("spName".into()));
        let col = || div().flex().flex_col().gap(u(4.)).min_w_0();
        let sep = div().flex_none().pb(u(4.)).text_size(u(18.)).font_weight(FontWeight::BOLD).text_color(hex(pal::MUTED));
        let grid = div().flex().items_end().gap(u(8.));
        let grid = grid
            .child(col().flex_grow(3.).flex_basis(px(0.)).child(label("置く場所（上のフォルダ）")).child(up))
            .child(sep.child(pf::sep(cur).to_string()))
            .child(col().flex_grow(1.4).flex_basis(px(0.)).child(label("フォルダの名前")).child(down.done()));
        let card = card.children(lead).child(grid).children(self.sp_chips(cx));
        let (mut card, mut word, mut wait) = (card, "写して、この置き場に変える", None);
        match &s.check {
            Check::None => {}
            Check::Say(t) => wait = Some(note(t.clone()).flex_1().min_w_0()),
            Check::Got(pl) => {
                word = pf::go(pl);
                let (care, main, then) = pf::verdict(pl);
                let mood = match pf::kind(pl) {
                    Kind::No => Mood::Bad,
                    _ if !care.is_empty() => Mood::Wait,
                    _ => Mood::Ok,
                };
                let t = [care, main, then.to_string()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n");
                card = card.child(tree_box(&pf::tree(cur, (&s.parent, &s.name), pl))).child(div().flex().child(said_box(&(mood, t))));
            }
        }
        let go = if self.sp_ready().is_some() { primary_btn(word).cursor_pointer() } else { primary_btn_off(word) };
        let go = go.h(u(32.)).px(u(16.)).id("spGo").on_click(cx.listener(|me, _, _, cx| me.sp_go(cx)));
        let acts = Row::new(div().flex().items_center().gap(u(12.))).child(go, Some("spGo".into()));
        card.child(wait.into_iter().fold(acts, |r, t| r.child(t, None)).done())
    }

    /// よく使う場所の札。
    fn sp_chips(&self, cx: &mut Cx) -> Option<Div> {
        let list = pf::chips(&self.spot.places, &self.spot.parent);
        if list.is_empty() {
            return None;
        }
        let head = div().flex_none().text_size(u(fs::XS)).font_weight(FontWeight::BOLD).text_color(hex(pal::MUTED)).child("よく使う場所");
        let mut r = Row::new(div().flex().flex_wrap().items_center().gap(u(6.))).child(head, None);
        for (i, (label, path, place)) in list.into_iter().enumerate() {
            let id = probe::id("spChip", Some(&i.to_string()));
            let code =
                line(path.clone()).font_family(mono_font()).text_size(u(12.)).font_weight(FontWeight::BOLD).text_color(hex(pal::H_INPUT));
            let b = div().id(id.clone()).flex().flex_col().min_w_0().max_w(u(420.)).px(u(10.)).py(u(4.)).rounded(u(8.)).border_1();
            let b = b.border_color(hex(pal::LINE)).bg(hex(pal::SURFACE)).cursor_pointer();
            let b = b.hover(|s| s.border_color(hex(pal::H_INPUT)).bg(hex(pal::INPUT_SOFT)));
            let b = b.child(code).child(div().text_size(u(fs::XS)).line_height(u(15.)).text_color(hex(pal::MUTED)).child(label));
            let b = tip(b, path.clone()).on_click(cx.listener(move |me, _, _, cx| {
                let (a, b) = pf::picked(&path, place);
                me.sp_fill(a, b, cx);
            }));
            r = r.child(b, Some(id));
        }
        Some(r.done())
    }

    /// これまでの置き場。
    fn sp_hist(&self, cx: &mut Cx) -> Div {
        let can = self.spot.d["canChange"] == true;
        let how = if can { "「上の欄へ入れる」を押すと、写さずに切り替えて戻せます。" } else { "" };
        let list = pf::history(&self.spot.d);
        if list.is_empty() {
            return sec("これまでの置き場", "").child(note("まだ変えていません。".into()));
        }
        let card = sec("これまでの置き場", &format!("前の置き場のマスタは、消さずに残しています。{how}"));
        card.child(div().flex().flex_col().gap(u(4.)).children(list.into_iter().enumerate().map(|(i, (dir, when, back))| {
            let d = div().flex().items_center().gap(u(12.)).min_h(u(32.)).px(u(10.)).rounded(u(7.)).bg(hex(pal::SURFACE_2));
            let at = match dir.as_str() {
                "" => line("この PC の中だけ（手元のみ）".to_string()),
                p => line(p.to_string()).font_family(mono_font()),
            };
            let mut r = Row::new(d.text_size(u(13.))).child(at.min_w_0(), None);
            r = r.child(div().flex_none().text_size(u(12.)).text_color(hex(pal::MUTED)).child(when), None).child(div().flex_1(), None);
            if can && dir.is_empty() {
                r = r.child(note("手元のみには、この画面からは戻せません".into()), None);
            }
            if back {
                let id = probe::id("spBack", Some(&i.to_string()));
                let b = ghost_btn("↑ 上の欄へ入れる").id(id.clone()).cursor_pointer();
                let b = b.on_click(cx.listener(move |me, _, _, cx| {
                    let (a, b) = pf::split(&dir);
                    me.sp_fill(a, Some(b), cx);
                    me.spot.to_top();
                }));
                r = r.child(tip(b, "この置き場を「置き場を変える」の欄へ入れて、切り替えられるかを確かめます"), Some(id));
            }
            r.done()
        })))
    }

    /// 頁の字（Web の頁の字と比べる）。
    pub(super) fn sp_shown(&self, cx: &gpui::App) -> Value {
        let s = &self.spot;
        if s.d.is_null() {
            return json!({ "err": s.err });
        }
        let (what, from) = pf::about(&s.d);
        let p = pf::pin(&s.d);
        let tags: Vec<_> = p.tags.iter().map(|t| json!([t.0, t.1])).collect();
        let acts = [(p.follow, "この PC をそろえる"), (p.publish, "この PC の置き場を配る")];
        let acts: Vec<_> = acts.into_iter().filter(|a| a.0).map(|a| a.1).collect();
        let cur = pf::now(&s.d);
        let form = s.ins.as_ref().map(|_| {
            let (tree, say, go) = match &s.check {
                Check::Got(pl) => {
                    let (a, b, c) = pf::verdict(pl);
                    (pf::tree(cur, (&s.parent, &s.name), pl), format!("{a}{b}{c}"), pf::go(pl))
                }
                Check::Say(t) => (vec![], t.clone(), ""),
                Check::None => (vec![], String::new(), ""),
            };
            let tree: Vec<_> =
                tree.iter().map(|r| json!([r.path, r.items.iter().map(|i| json!([i.0, i.2])).collect::<Vec<_>>()])).collect();
            let chips: Vec<_> = pf::chips(&s.places, &s.parent).into_iter().map(|c| json!([c.1, c.0])).collect();
            json!({"parent": s.parent, "name": s.name, "tree": tree, "say": say, "go": self.sp_ready().map(|_| go), "chips": chips})
        });
        json!({
            "now": [sp_tag(Place::of(&s.d)), if cur.is_empty() { "この PC の中だけ" } else { cur }, format!("{what} {from}").trim()],
            "pin": {"dir": pf::short(&p.dir), "off": p.same == Some(false), "tags": tags, "note": p.note, "acts": acts},
            "form": form,
            "why": s.ins.is_none().then(|| word(&s.d["why"])),
            "hist": pf::history(&s.d).into_iter().map(|h| json!([h.0, h.1])).collect::<Vec<_>>(),
            "path": s.path.as_ref().map(|p| p.read(cx).shown()),
            "said": s.said.as_ref().map(|s| s.1.clone()),
        })
    }
}

fn sp_tag(at: Place) -> &'static str {
    if at == Place::Down {
        "届かない"
    } else {
        at.tag()
    }
}

/// 説明の字。
fn note(t: String) -> Div {
    div().text_size(u(fs::SM)).line_height(u(20.)).text_color(hex(pal::MUTED)).child(t)
}

fn sec(title: &str, sub: &str) -> Div {
    let d = div().flex().flex_col().gap(u(7.)).px(u(16.)).py(u(11.)).rounded(u(10.)).border_1().border_color(hex(pal::LINE));
    let head = div().text_size(u(fs::MD)).font_weight(FontWeight::BOLD).child(title.to_string());
    d.bg(hex(pal::SURFACE)).child(div().flex().flex_col().gap(u(3.)).child(head).children((!sub.is_empty()).then(|| note(sub.into()))))
}

/// 変えたあとのフォルダの形: 残す置き場は灰、写す・切り替える置き場は藍緑、使えないときは赤。
fn tree_box(roots: &[pf::Root]) -> Div {
    let d = div().flex().flex_wrap().gap_x(u(28.)).gap_y(u(6.)).px(u(12.)).py(u(8.)).rounded(u(8.)).bg(hex(pal::SURFACE_2));
    d.font_family(mono_font()).text_size(u(fs::SM)).children(roots.iter().map(|r| {
        let top = if r.path.is_empty() { "（場所）" } else { &r.path };
        let kids = div().flex().flex_col().ml(u(8.)).border_l_1().border_color(hex(0xc3d0db));
        let kids = kids.children(r.items.iter().map(|(name, k, why)| {
            let (ink, bg, em_ink, em_bg) = match k {
                Kind::Old => (pal::MUTED, pal::SURFACE_2, pal::PLAIN_INK, pal::PLAIN_SOFT),
                Kind::No => (pal::DANGER, pal::DANGER_BG, pal::DANGER, pal::DANGER_BG),
                _ => (pal::H_INPUT, pal::INPUT_SOFT, pal::H_INPUT, pal::INPUT_SOFT),
            };
            let arm = div().flex_none().w(u(10.)).h(px(1.)).bg(hex(0xc3d0db));
            let n = div().px(u(4.)).rounded(u(3.)).bg(hex(bg)).text_color(hex(ink));
            let n = n.when(*k != Kind::Old, |d| d.font_weight(FontWeight::BOLD)).child(name.clone());
            let em =
                div().flex_none().px(u(7.)).rounded(u(999.)).bg(hex(em_bg)).text_color(hex(em_ink)).font_family(crate::theme::ui_font());
            let em = em.text_size(u(fs::XS)).when(*k != Kind::Old, |d| d.font_weight(FontWeight::BOLD)).child(why.clone());
            div().flex().items_center().gap(u(4.)).h(u(24.)).child(arm).child("📁").child(n).child(em)
        }));
        div().flex().flex_col().min_w_0().child(div().line_height(u(22.)).child(format!("📁 {top}"))).child(kids)
    }))
}

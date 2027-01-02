//! マスタ管理の「マスタの置き場」の頁: いまの置き場・全員の置き場・置き場を変える欄・これまでの置き場。
//! 決まりは `model::placeform`。今の画面との違い:
//! - これまでの置き場は、1 手で上の欄へ入る（道を写して打ち直さない）
//! - 結果は頁のいちばん上の帯で言い、次の手まで残す

use super::bed::{Bed, Plot};
use super::rows::chip;
use super::sources::{said_box, Mood, Said};
use super::*;
use crate::model::conv::{arr, word};
use crate::model::master::Tone;
use crate::model::placeform::{self as pf, Tag};
use crate::theme::mono_font;
use crate::view::roll::rolled;
use crate::widgets::{blue_btn, ghost_btn, primary_btn_off};
use gpui::px;

/// 頁の幅の上限。
/// 置き場の行の題の幅（道の始まる所をそろえる）。
pub(super) const HEAD: f32 = 138.;
pub(super) const WIDE: f32 = 1040.;

#[derive(Default)]
pub(super) struct Spot {
    pub(super) d: Value,
    err: Option<String>,
    /// 置き場を変える欄
    pub(super) plot: Plot,
    said: Option<Said>,
    roll: ScrollHandle,
}

impl Spot {
    pub(super) fn close(&mut self) {
        self.plot.close();
        *self = Spot { plot: std::mem::take(&mut self.plot), ..Spot::default() };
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

pub(super) fn why(got: &Value) -> Option<String> {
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
                s.plot.places = places.map(|p| arr(&p["items"]).to_vec()).unwrap_or_default();
                match got {
                    Ok(d) => {
                        let first = s.d.is_null();
                        (s.d, s.err) = (d, None);
                        if first {
                            let cur = pf::now(&s.d).to_string();
                            let (p, n) = if cur.is_empty() { (String::new(), "Masters".into()) } else { pf::split(&cur) };
                            me.bd_fill(Bed::Master, p, Some(n), cx);
                        }
                    }
                    Err(e) => s.err = Some(format!("置き場を読めませんでした: {e}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    // ---- 変える ----

    pub(super) fn sp_go(&mut self, cx: &mut Cx) {
        let Some(pl) = self.bd_ready(Bed::Master) else { return };
        let words = if pl["mode"] == "switch" { "切り替えています…" } else { "写しています…" };
        self.spot.say(Mood::Wait, words.into());
        let body = self.bd_body(Bed::Master);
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
    fn sp_follow(&mut self, dir: String, cx: &mut Cx) {
        let (parent, name) = pf::split(&dir);
        let then = move |me: &mut Self, got: Value, cx: &mut Cx| match why(&got) {
            Some(e) => me.sp_say(Mood::Bad, format!("✕ そろえられませんでした: {e}")),
            None => me.sp_fresh((Mood::Ok, format!("✓ この PC のマスタの置き場を、全員の置き場（{dir}）に切り替えました。")), cx),
        };
        let body = json!({"parent": parent, "name": name});
        self.push(("POST", "/api/masters/place/move".into(), String::new(), body), "変更", then, cx);
    }

    /// この PC の置き場を、全員の置き場にする。
    fn sp_publish(&mut self, dir: String, cx: &mut Cx) {
        let then = move |me: &mut Self, got: Value, cx: &mut Cx| match why(&got) {
            Some(e) => me.sp_say(Mood::Bad, format!("✕ 配れませんでした: {e}")),
            None => {
                let words = format!("✓ この PC の置き場（{dir}）を、全員のマスタの置き場にしました。全員の PC が数秒〜30 分で移ります。");
                me.sp_say(Mood::Ok, words);
                me.sp_again(cx);
            }
        };
        self.push(("POST", "/__desktop/release/masters".into(), String::new(), json!({"dir": ""})), "変更", then, cx);
    }

    /// 結果を、いま開いている頁（マスタの置き場・アプリの配布）の帯で言う。
    pub(super) fn sp_say(&mut self, mood: Mood, words: String) {
        if self.tab == Tab::Release {
            self.rel.say(mood, words);
        } else {
            self.spot.say(mood, words);
        }
    }

    fn sp_again(&mut self, cx: &mut Cx) {
        if self.tab == Tab::Release {
            self.rl_load(true, cx);
        } else {
            self.sp_load(cx);
        }
    }

    /// 置き場が変わった: 読んであるマスタを、全部新しい置き場から読み直す。
    fn sp_fresh(&mut self, said: Said, cx: &mut Cx) {
        self.spot.close();
        self.sp_say(said.0, said.1);
        self.sp_again(cx);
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

    // ---- 描く ----

    pub(super) fn sp_page(&mut self, window: &mut Window, cx: &mut Cx) -> Div {
        self.bd_dress(Bed::Master, window, cx);
        let d = div().flex().flex_col().pl(u(18.)).pr(u(4.)).pt(u(10.)).bg(hex(pal::SURFACE)).rounded_br(u(CORNER));
        let s = &self.spot;
        if s.d.is_null() {
            let t = s.err.clone().unwrap_or_else(|| "読んでいます…".into());
            return d.child(div().py(u(40.)).flex().justify_center().text_color(hex(pal::MUTED)).child(t));
        }
        let col = div().flex().flex_col().flex_none().gap(u(10.)).w_full().max_w(u(WIDE)).pr(u(6.)).pb(u(10.));
        let col = col.children(s.said.as_ref().map(|s| div().flex().child(said_box(s))));
        let col = col.child(self.sp_now()).child(self.sp_pin(&self.spot.d, cx)).child(self.sp_form(window, cx)).child(self.sp_hist(cx));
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
    pub(super) fn sp_pin(&self, d: &Value, cx: &mut Cx) -> Div {
        let p = pf::pin(d);
        let b = div().flex().flex_wrap().items_center().gap_x(u(8.)).gap_y(u(6.)).px(u(14.)).py(u(8.)).rounded(u(10.)).border_1();
        let b = match p.same {
            Some(false) => b.border_color(hex(pal::AMBER_LINE)).bg(hex(pal::AMBER_SOFT)),
            _ => b.border_color(hex(pal::LINE)).bg(hex(pal::SURFACE)),
        };
        let head =
            div().id("spPinHead").flex_none().w(u(HEAD)).text_size(u(13.5)).font_weight(FontWeight::BOLD).child("全員のマスタの置き場");
        let head = if p.tip.is_empty() { head } else { tip(head, p.tip.clone()) };
        let mut r = Row::new(b.text_size(u(13.))).child(head, None);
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
        // 2 つの手は 1 組のまま右に置く（片方だけ次の段に落とさない）
        let mut acts = Row::new(div().flex().flex_none().gap(u(8.)));
        if p.follow {
            let b = if self.saving {
                primary_btn_off("この PC をそろえる")
            } else {
                blue_btn("この PC をそろえる").h(u(30.)).cursor_pointer()
            };
            let to = p.dir.clone();
            let b = b.id("spFollow").on_click(cx.listener(move |me, _, _, cx| {
                if !me.saving {
                    me.sp_follow(to.clone(), cx);
                }
            }));
            let words = "この PC のマスタの置き場を、全員の置き場に切り替えます（写さずに切り替える）";
            acts = acts.child(tip(b, words), Some("spFollow".into()));
        }
        if p.publish {
            let b = ghost_btn("この PC の置き場を配る").h(u(30.)).id("spPublish").cursor_pointer();
            let mine = pf::now(d).to_string();
            let b = b.on_click(cx.listener(move |me, _, _, cx| {
                if !me.saving {
                    me.sp_publish(mine.clone(), cx);
                }
            }));
            let here = if pf::now(d).is_empty() { "手元のみ" } else { pf::now(d) };
            acts =
                acts.child(tip(b, format!("この PC の置き場（{here}）を、配る版の覚えに書いて全員に配ります")), Some("spPublish".into()));
        }
        r.child(div().flex_1(), None).child(acts.done(), None).done()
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
        if s.plot.ins.is_none() {
            let why = Some(word(&s.d["why"])).filter(|t| !t.is_empty()).unwrap_or("この PC では置き場を変えられません。");
            return card.child(note(format!("{why} 変えるときは、開発者・メンテナンス者の PC から変えてください。")));
        }
        // 共有のときは、下の案内（変えたい所だけ直す）だけで足りる
        let first = pf::now(&s.d).is_empty();
        let lead = first.then(|| note("共有フォルダ（全員の PC から届く所）と、マスタを入れるフォルダの名前を決めます。".into()));
        self.bd_form(Bed::Master, card.children(lead), window, cx)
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
                    me.bd_fill(Bed::Master, a, Some(b), cx);
                    me.spot.to_top();
                }));
                r = r.child(tip(b, "この置き場を「置き場を変える」の欄へ入れて、切り替えられるかを確かめます"), Some(id));
            }
            r.done()
        })))
    }

    pub(super) fn pin_shown(d: &Value) -> Value {
        let p = pf::pin(d);
        let tags: Vec<_> = p.tags.iter().map(|t| json!([t.0, t.1])).collect();
        let acts = [(p.follow, "この PC をそろえる"), (p.publish, "この PC の置き場を配る")];
        let acts: Vec<_> = acts.into_iter().filter(|a| a.0).map(|a| a.1).collect();
        json!({"dir": pf::short(&p.dir), "off": p.same == Some(false), "tags": tags, "note": p.note, "acts": acts})
    }

    /// 頁の字（Web の頁の字と比べる）。
    pub(super) fn sp_shown(&self, cx: &gpui::App) -> Value {
        let s = &self.spot;
        if s.d.is_null() {
            return json!({ "err": s.err });
        }
        let (what, from) = pf::about(&s.d);
        let cur = pf::now(&s.d);
        json!({
            "now": [sp_tag(Place::of(&s.d)), if cur.is_empty() { "この PC の中だけ" } else { cur }, format!("{what} {from}").trim()],
            "pin": Self::pin_shown(&s.d),
            "form": self.bd_shown(Bed::Master),
            "why": s.plot.ins.is_none().then(|| word(&s.d["why"])),
            "hist": pf::history(&s.d).into_iter().map(|h| json!([h.0, h.1])).collect::<Vec<_>>(),
            "path": s.plot.path.as_ref().map(|p| p.read(cx).shown()),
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
pub(super) fn note(t: String) -> Div {
    div().text_size(u(fs::SM)).line_height(u(20.)).text_color(hex(pal::MUTED)).child(t)
}

pub(super) fn sec(title: &str, sub: &str) -> Div {
    let d = div().flex().flex_col().gap(u(7.)).px(u(16.)).py(u(11.)).rounded(u(10.)).border_1().border_color(hex(pal::LINE));
    let head = div().text_size(u(fs::MD)).font_weight(FontWeight::BOLD).child(title.to_string());
    d.bg(hex(pal::SURFACE)).child(div().flex().flex_col().gap(u(3.)).child(head).children((!sub.is_empty()).then(|| note(sub.into()))))
}

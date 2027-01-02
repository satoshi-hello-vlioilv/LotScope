//! マスタ管理の「アプリの配布」の頁: 配布の置き場・全員のマスタの置き場・配布の流れ・新しい PC へ渡すアドレス・置いてある版。
//! 決まりは `model::release`。置き場（BOX・共有）をたどるのは遅いので、覚えた答えを先に出し、裏でたどり直す。今の画面との違い:
//! - 結果は頁のいちばん上の帯で言い、次の手まで残す（待つ間も、表を隠す窓は出さない）
//! - 版を置くボタンは、置いてある版の表の見出しに置く（押した結果が出る所のすぐ上）

use super::bed::{Bed, Plot};
use super::place::{note, why, HEAD};
use super::rows::chip;
use super::sources::{said_box, Mood, Said};
use super::*;
use crate::model::conv::{arr, word};
use crate::model::master::Tone;
use crate::model::placeform as pf;
use crate::model::release::{self as rl, Act, Fresh, Step, Ver};
use crate::theme::mono_font;
use crate::view::roll::rolled;
use crate::widgets::{blue_btn, danger_btn, ghost_btn, primary_btn, primary_btn_off};

const PATH: &str = "/__desktop/release";
/// 進み具合を聞く間。
const TICK: Duration = Duration::from_millis(400);
/// 「もう一度押すと消す」の間。
const ARM: Duration = Duration::from_secs(4);
/// 表の列（名前・幅）。「元の ZIP」が余りを取る。
const COLS: [(&str, f32); 6] = [("版", 78.), ("状態", 190.), ("置いた日時・PC／人", 254.), ("元の ZIP", 0.), ("大きさ", 80.), ("", 176.)];
const ROW: f32 = 34.;
/// 配っている行の地（札の地より淡く。札の形を残す）。
const LIVE: u32 = 0xf3faf6;

/// 置いている最中の ZIP。
struct Busy {
    name: String,
    size: f64,
    p: Value,
}

#[derive(Default)]
pub(super) struct Rel {
    pub(super) d: Value,
    fresh: Fresh,
    err: Option<String>,
    /// 置き場ごとに使っている PC（/api/masters/place の using）
    using: Value,
    fleet: Value,
    /// 配布の置き場を変える欄（開いているか）
    pub(super) form: bool,
    pub(super) plot: Plot,
    busy: Option<Busy>,
    /// 消すのを 1 度押した版・消している版
    armed: Option<String>,
    gone: Option<String>,
    copied: bool,
    said: Option<Said>,
    /// 知らせを版の一覧のすぐ上に出すか（版の行・ZIP の操作のとき）
    near: bool,
    roll: ScrollHandle,
    turn: u64,
}

impl Rel {
    /// 頁を離れる。読んだ答えと、置いている最中の ZIP は残す（戻ったときにすぐ出す）。
    pub(super) fn close(&mut self) {
        self.plot.close();
        (self.form, self.armed, self.copied, self.said) = (false, None, false, None);
        self.turn += 1;
    }

    pub(super) fn say(&mut self, mood: Mood, words: String) {
        self.said = Some((mood, words));
        if self.near {
            return;
        }
        self.roll.set_offset(gpui::point(gpui::px(0.), gpui::px(0.)));
    }
}

impl Master {
    pub(super) fn rl_can(&self) -> bool {
        self.rel.d["me"]["canRelease"] == true
    }

    // ---- 読む ----

    /// 読む。changed: 置いた・配った後なので、覚えた答えは使わない。
    pub(super) fn rl_load(&mut self, changed: bool, cx: &mut Cx) {
        let r = &mut self.rel;
        r.turn += 1;
        r.fresh = Fresh::Checking;
        let turn = r.turn;
        let known = !r.d.is_null();
        let (place, fleet, spots) = (
            api(cx).get(cx, "/api/masters/place", String::new()),
            api(cx).get(cx, "/api/presence", String::new()),
            api(cx).get(cx, "/api/fs/places", String::new()),
        );
        cx.spawn(async move |this, cx| {
            let ask = |q: &str, cx: &mut gpui::AsyncApp| {
                let q = q.to_string();
                cx.update(|cx| api(cx).send_keep(cx, "GET", PATH, q, Value::Null))
            };
            if !changed && !known {
                let got = ask("cached=1", cx).await;
                let more = this.update(cx, |me, cx| me.rel.turn == turn && me.rl_got(got, cx));
                if !more.unwrap_or(false) {
                    return;
                }
            }
            let got = ask("", cx).await;
            let _ = this.update(cx, |me, cx| {
                if me.rel.turn == turn {
                    me.rl_got(
                        got.map(|mut d| {
                            d["cached"] = json!(false);
                            d
                        }),
                        cx,
                    );
                }
            });
        })
        .detach();
        cx.spawn(async move |this, cx| {
            let (place, fleet, spots) = (place.await, fleet.await, spots.await);
            let _ = this.update(cx, |me, cx| {
                let r = &mut me.rel;
                r.using = place.map(|p| p["using"].clone()).unwrap_or_default();
                r.fleet = fleet.map(|f| f["fleet"].clone()).unwrap_or_default();
                r.plot.places = spots.map(|p| arr(&p["items"]).to_vec()).unwrap_or_default();
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// 答えを受け取る。→ 覚えた答えなので、まだたどり直すか
    fn rl_got(&mut self, got: crate::api::Res<Value>, cx: &mut Cx) -> bool {
        let r = &mut self.rel;
        cx.notify();
        let d = match got {
            Ok(d) if d["error"].is_string() => Err(word(&d["error"]).to_string()),
            other => other,
        };
        match d {
            Ok(d) => {
                let old = d["cached"] == true;
                r.fresh = if old { Fresh::Checking } else { Fresh::New };
                r.err = None;
                // 同じ中身なら、変える欄に打っている物を捨てない
                if !rl::alike(&r.d, &d) && !old && r.form {
                    r.plot.check = Default::default();
                    r.d = d;
                    self.bd_check(Bed::Release, false, cx);
                } else {
                    r.d = d;
                }
                old
            }
            Err(e) => {
                r.fresh = Fresh::Stale;
                r.err = Some(e);
                false
            }
        }
    }

    // ---- 押す ----

    /// 版の行の手。
    fn rl_act(&mut self, act: Act, ver: String, cx: &mut Cx) {
        if self.saving || self.rel.busy.is_some() {
            return;
        }
        self.rel.near = true;
        match act {
            Act::Give | Act::Back => self.rl_give(act, ver, cx),
            Act::Push | Act::Unpush => self.rl_push(ver, act == Act::Push, cx),
            Act::Remove if self.rel.armed.as_ref() == Some(&ver) => self.rl_remove(ver, cx),
            Act::Remove => {
                self.rel.armed = Some(ver.clone());
                cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(ARM).await;
                    let _ = this.update(cx, |me, cx| {
                        if me.rel.armed.as_ref() == Some(&ver) {
                            me.rel.armed = None;
                            cx.notify();
                        }
                    });
                })
                .detach();
                cx.notify();
            }
        }
    }

    /// 送って、答えを帯で言い、置き場からたどり直す。
    fn rl_send(&mut self, path: &str, body: Value, none: &'static str, ok: impl FnOnce(&Value) -> (bool, String) + 'static, cx: &mut Cx) {
        let then = move |me: &mut Self, got: Value, cx: &mut Cx| {
            (me.rel.armed, me.rel.gone) = (None, None);
            match why(&got) {
                Some(e) => me.rel.say(Mood::Bad, format!("✕ {}", if e.is_empty() { none.into() } else { e })),
                None => {
                    let (fine, t) = ok(&got);
                    me.rel.say(if fine { Mood::Ok } else { Mood::Wait }, t);
                }
            }
            me.rl_load(true, cx);
        };
        self.push(("POST", format!("{PATH}/{path}"), String::new(), body), "保存", then, cx);
    }

    fn rl_give(&mut self, act: Act, ver: String, cx: &mut Cx) {
        let cur = rl::live(&self.rel.d).to_string();
        let what = if act == Act::Back { "配る版に戻しています" } else { "配っています" };
        let words = format!("版 {ver} を{what}…\n置き場の ZIP の指紋を確かめ、配る入口（exe）を置いています。数秒〜数十秒かかります。");
        self.rel.say(Mood::Wait, words);
        self.rl_send("distribute", json!({ "version": ver }), "配る版を決められませんでした。", move |got| rl::given(got, &cur), cx);
    }

    fn rl_push(&mut self, ver: String, on: bool, cx: &mut Cx) {
        let words = if on {
            format!("✓ {ver} を推奨アップデートにしました。まだこの版でない PC に、次に確かめたとき（起動・30 分ごと）から控えめな知らせが出ます。")
        } else {
            format!("✓ {ver} の推奨の札を外しました（配る版はそのままです）。")
        };
        let body = json!({"version": ver, "on": on});
        self.rl_send("recommend", body, "推奨の札を変えられませんでした。", move |_| (true, words), cx);
    }

    fn rl_remove(&mut self, ver: String, cx: &mut Cx) {
        (self.rel.armed, self.rel.gone) = (None, Some(ver.clone()));
        self.rl_send("remove", json!({ "version": ver }), "版を消せませんでした。", move |got| rl::removed(got, &ver), cx);
    }

    /// ZIP を選んで置く。置いている間は進み具合を出す。
    fn rl_put(&mut self, cx: &mut Cx) {
        if self.saving || self.rel.busy.is_some() {
            return;
        }
        self.rel.near = true;
        cx.spawn(async move |this, cx| {
            let (name, bytes) = match crate::save::choose(cx, "置く").await {
                None => return,
                Some(Ok(v)) => v,
                Some(Err(e)) => {
                    let _ = this.update(cx, |me, cx| {
                        me.rel.say(Mood::Bad, format!("✕ {e}"));
                        cx.notify();
                    });
                    return;
                }
            };
            let Ok(task) = this.update(cx, |me, cx| {
                me.rel.busy = Some(Busy { name: name.clone(), size: bytes.len() as f64, p: Value::Null });
                me.rel.said = None;
                me.rl_watch(cx);
                cx.notify();
                api(cx).send_bytes(cx, &format!("{PATH}/place"), crate::api::q(&[("name", &name)]), bytes)
            }) else {
                return;
            };
            let got = task.await.unwrap_or_else(|e| json!({ "error": e }));
            let _ = this.update(cx, |me, cx| {
                me.rel.busy = None;
                match why(&got) {
                    Some(e) => me.rel.say(Mood::Bad, format!("✕ {e}")),
                    None => {
                        let (v, size) = (word(&got["version"]), rl::mb(&got["bytes"]));
                        me.rel.say(
                            Mood::Ok,
                            format!("✓ 版 {v} を置きました（{size}）。試してから、一覧の「この版を配る」を押してください。"),
                        );
                    }
                }
                me.rl_load(true, cx);
            });
        })
        .detach();
    }

    /// 置いている間、進み具合を聞く。
    fn rl_watch(&mut self, cx: &mut Cx) {
        cx.spawn(async move |this, cx| loop {
            let task = cx.update(|cx| api(cx).send_keep(cx, "GET", "/__desktop/release/progress", String::new(), Value::Null));
            let got = task.await;
            let on = this.update(cx, |me, cx| {
                let (Some(b), Ok(p)) = (&mut me.rel.busy, got) else { return me.rel.busy.is_some() };
                b.p = p;
                cx.notify();
                true
            });
            if !on.unwrap_or(false) {
                return;
            }
            cx.background_executor().timer(TICK).await;
        })
        .detach();
    }

    // ---- 配布の置き場を変える ----

    pub(super) fn rl_form(&mut self, cx: &mut Cx) {
        let r = &mut self.rel;
        (r.form, r.near) = (!r.form, false);
        let places = std::mem::take(&mut r.plot.places);
        r.plot.close();
        r.plot.places = places;
        if r.form {
            r.plot.copy = rl::can_copy(&r.d);
            let (a, b) = pf::split(rl::here(&r.d));
            self.bd_fill(Bed::Release, a, Some(b), cx);
        }
        cx.notify();
    }

    pub(super) fn rl_move(&mut self, cx: &mut Cx) {
        if self.bd_ready(Bed::Release).is_none() {
            return;
        }
        self.rel.say(Mood::Wait, "置き場を変えています…".into());
        let body = self.bd_body(Bed::Release);
        let then = |me: &mut Self, got: Value, cx: &mut Cx| match why(&got) {
            Some(e) => me.rel.say(Mood::Bad, format!("✕ {e}")),
            None => {
                let (dest, copied) = (word(&got["dest"]).to_string(), got["started"] == true);
                me.saving = true;
                cx.spawn(async move |this, cx| {
                    if copied {
                        if let Err(e) = copying(&this, cx).await {
                            let _ = this.update(cx, |me, cx| {
                                me.saving = false;
                                me.rel.say(Mood::Bad, format!("✕ {e}\n写しかけの物は片付けました。前の置き場はそのままです。"));
                                cx.notify();
                            });
                            return;
                        }
                    }
                    let st = cx.update(|cx| api(cx).get(cx, "/api/settings", String::new())).await.unwrap_or_default();
                    let rev = arr(&st["items"]).iter().find(|x| x["key"] == "update.source").and_then(|x| x["rev"].as_u64()).unwrap_or(0);
                    let _ = this.update(cx, |me, cx| me.rl_point(dest, rev, copied, cx));
                })
                .detach();
            }
        };
        self.push(("POST", "/api/release/place/move".into(), String::new(), body), "変更", then, cx);
    }

    /// 参照先「更新の置き場」を、新しい置き場に書き換える（全員の PC に効く）。
    fn rl_point(&mut self, dest: String, rev: u64, copied: bool, cx: &mut Cx) {
        self.rel.say(Mood::Wait, "参照先「更新の置き場」を書き換えています…".into());
        let was = word(&self.rel.d["found"]).to_string();
        let body = json!({"value": dest, "base_rev": rev});
        let then = move |me: &mut Self, got: Value, cx: &mut Cx| match why(&got) {
            Some(e) => {
                let head = if copied { "写し終えましたが、" } else { "" };
                me.rel.say(
                    Mood::Bad,
                    format!(
                        "✕ {head}参照先を書き換えられませんでした: {e}\n「データ元」の「更新の置き場」に {dest} を入れて保存してください。"
                    ),
                );
            }
            None => {
                me.rl_form(cx);
                me.rel.say(Mood::Ok, rl::moved(&dest, &was, copied));
                me.rl_load(true, cx);
                if me.have(Tab::Sources) {
                    me.load(Tab::Sources, cx);
                }
                cx.emit(Ev::Changed);
            }
        };
        self.push(("PUT", "/api/settings/update.source".into(), String::new(), body), "保存", then, cx);
    }

    // ---- 描く ----

    pub(super) fn rl_page(&mut self, window: &mut Window, cx: &mut Cx) -> Div {
        self.bd_dress(Bed::Release, window, cx);
        let d = div().flex().flex_col().pl(u(18.)).pr(u(4.)).pt(u(10.)).bg(hex(pal::SURFACE)).rounded_br(u(CORNER));
        let r = &self.rel;
        if r.d.is_null() {
            let (t, sub) = match &r.err {
                Some(e) => (format!("アプリの配布を読めませんでした: {e}"), ""),
                None => (
                    "アプリの配布の置き場を読んでいます…".to_string(),
                    "BOX・共有の置き場は、数秒〜数十秒かかることがあります。2 回目からは前に読んだ内容をすぐ出し、裏で確かめ直します。",
                ),
            };
            let t = div().flex().flex_col().items_center().gap(u(6.)).py(u(40.)).text_color(hex(pal::MUTED)).child(t);
            return d.child(t.when(!sub.is_empty(), |d| d.child(note(sub.into()))));
        }
        let col = div().flex().flex_col().flex_none().gap(u(10.)).w_full().pr(u(6.)).pb(u(10.));
        // 版の操作の結果は一覧のすぐ上に、置き場の操作の結果は頁の上に出す（押した所の近く）
        let top = r.form || !r.near || r.d["reachable"] != true;
        let mut col = col.children(r.said.as_ref().filter(|_| top).map(|s| div().flex().child(said_box(s))));
        if r.d["reachable"] != true {
            col = col.child(self.rl_where(cx)).children(r.form.then(|| self.rl_change(window, cx)));
            return d.child(rolled("rlRoll", &r.roll, div().child(col), pal::SURFACE).flex_1());
        }
        // 2 つの置き場は 1 組に見せる
        let places = div().flex().flex_col().rounded(u(10.)).border_1().border_color(hex(pal::LINE));
        let places = places.child(self.rl_where(cx).border_0());
        let places = places.child(self.sp_pin(&self.rl_pin(), cx).border_0().border_t_1().rounded(gpui::px(0.)).rounded_b(u(9.)));
        col = col.child(places).children(r.form.then(|| self.rl_change(window, cx))).child(self.rl_flow());
        if let Some((t, why)) = rl::stopped(&r.fleet) {
            let d = div().id("rlStopped").px(u(12.)).py(u(7.)).rounded(u(8.)).bg(hex(pal::AMBER_SOFT)).text_color(hex(pal::AMBER_INK));
            col = col.child(tip(d.text_size(u(13.)).font_weight(FontWeight::BOLD).child(t), why));
        }
        col = col.child(self.rl_entry(cx)).child(self.rl_versions(cx));
        let bad: Vec<&str> = arr(&r.d["problems"]).iter().map(word).collect();
        col = col.children((!bad.is_empty()).then(|| note(format!("読めない物: {}", bad.join("\n")))));
        d.child(rolled("rlRoll", &r.roll, div().child(col), pal::SURFACE).flex_1())
    }

    /// 全員のマスタの置き場の行に渡す形（「マスタの置き場」の頁と同じ部品を使う）。
    pub(super) fn rl_pin(&self) -> Value {
        let d = &self.rel.d;
        let pin = match (rl::live(d).is_empty(), d["distributed"]["masters"].is_object()) {
            (true, _) => Value::Null,
            (_, true) => d["distributed"]["masters"].clone(),
            _ => json!({}),
        };
        json!({"mode": self.place["mode"], "dir": self.place["dir"], "canChange": self.rl_can(), "pin": pin, "using": self.rel.using})
    }

    /// 配布の置き場の行（届かないときは、理由と、変えるボタン）。
    fn rl_where(&self, cx: &mut Cx) -> Div {
        let r = &self.rel;
        let ok = r.d["reachable"] == true;
        let d = div().flex().flex_wrap().items_center().gap_x(u(8.)).gap_y(u(6.)).px(u(14.)).py(u(8.)).rounded(u(10.)).border_1();
        let d = match ok {
            true => d.border_color(hex(pal::LINE)).bg(hex(pal::SURFACE)),
            false => d.border_color(hex(pal::DANGER_LINE)).bg(hex(pal::DANGER_BG)),
        };
        let head = div().flex_none().w(u(HEAD)).text_size(u(13.5)).font_weight(FontWeight::BOLD).child("配布の置き場");
        let at = rl::here(&r.d).to_string();
        let code = div().id("rlDir").min_w_0().px(u(6.)).py(u(1.)).rounded(u(4.)).bg(hex(pal::SURFACE_4)).font_family(mono_font());
        let code = tip(code.text_size(u(fs::SM)).child(line(pf::short(&at))), at);
        let (state, tone) = if ok { ("届いています", Tone::Ok) } else { ("⚠ 届きません", Tone::Off) };
        let (t, why) = rl::fresh(&r.d, r.fresh);
        let ink = match r.fresh {
            Fresh::Stale => pal::DANGER,
            _ => pal::MUTED,
        };
        // 届かないときは、✓ を付けない（良い知らせに見える）
        let t = if ok { t } else { t.trim_start_matches("✓ ").to_string() };
        let fresh = tip(div().id("rlFresh").flex_none().text_size(u(fs::SM)).text_color(hex(ink)).child(t), why);
        let mut row = Row::new(d.text_size(u(13.))).child(head, None).child(code, None).child(chip(state, tone), None);
        if r.d["adjusted"] == true {
            row = row.child(note("この PC での BOX の見え方に合わせて探しました".into()), None);
        }
        row = row.child(fresh, None).child(div().flex_1(), None);
        if self.rl_can() && r.busy.is_none() && !r.form {
            let b = ghost_btn("配布の置き場を変える…").h(u(30.)).id("rlChange").cursor_pointer().on_click(cx.listener(|me, _, _, cx| {
                if !me.saving {
                    me.rl_form(cx);
                }
            }));
            let words = "配布の置き場の場所・フォルダの名前を変えます（置いてある版を写して、全員の PC の参照先を切り替えます）";
            row = row.child(tip(b, words), Some("rlChange".into()));
        }
        let row = row.done();
        if ok {
            return row;
        }
        // 理由が「（置き場）に届きません。」だけなら、札と同じことなので繰り返さない
        let why = Some(word(&r.d["why"])).filter(|t| !t.ends_with(" に届きません。")).unwrap_or("");
        let why = format!(
            "{why} BOX の同期・権限と、「データ元」の「更新の置き場」を確かめてください。各 PC は届かないあいだ、いまの版のまま開きます。"
        );
        let d = div().flex().flex_col().pb(u(10.)).rounded(u(10.)).border_1().border_color(hex(pal::DANGER_LINE)).bg(hex(pal::DANGER_BG));
        d.child(row.border_0()).child(note(why.trim().to_string()).px(u(14.)).text_color(hex(pal::INK)))
    }

    fn rl_change(&self, window: &mut Window, cx: &mut Cx) -> Div {
        let sub = "置く場所（上のフォルダ）とフォルダの名前を決めます。いまの置き場から始めているので、変えたい所だけ直してください。";
        let card = place::sec("配布の置き場を変える", sub).border_color(hex(pal::H_INPUT));
        self.bd_form(Bed::Release, card, window, cx)
    }

    /// 配布の流れ: 3 つの段を矢印でつなぐ。
    fn rl_flow(&self) -> Div {
        let (pushed, next) = (rl::pushed(&self.rel.d), rl::next(&self.rel.d));
        let mut d = div().flex().items_stretch().gap(u(8.));
        for (i, (head, now, sub, at)) in rl::flow(&self.rel.d).into_iter().enumerate() {
            if i > 0 {
                d = d.child(div().flex().flex_none().items_center().text_size(u(fs::MD)).text_color(hex(pal::MUTED)).child("▶"));
            }
            let (bar, bg) = match at {
                // 青い枠は、次に手を出す段だけ
                _ if Some(i) == next => (pal::H_INPUT, pal::INPUT_SOFT),
                Step::Done | Step::Plain => (pal::LINE, pal::SURFACE_2),
                Step::Wait => (pal::AMBER_LINE, pal::AMBER_SOFT),
            };
            let b = div().flex().flex_col().gap(u(3.)).flex_basis(gpui::px(0.)).flex_grow(if i == 2 { 1.4 } else { 1. }).min_w_0();
            let b = b.px(u(12.)).py(u(9.)).rounded(u(10.)).border_1().border_color(hex(bar)).bg(hex(bg));
            let now = div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(u(8.))
                .text_size(u(fs::MD))
                .font_weight(FontWeight::BOLD)
                .child(div().min_w_0().max_w_full().child(now));
            let now = now.when(i == 1 && pushed, |d| d.child(chip("↻ 推奨アップデート", Tone::Amber)));
            let b = b.child(div().text_size(u(fs::SM)).text_color(hex(pal::MUTED)).font_weight(FontWeight::BOLD).child(head)).child(now);
            d = d.child(b.child(div().text_size(u(12.)).line_height(u(18.)).text_color(hex(pal::MUTED)).child(sub)));
        }
        d
    }

    /// 新しい PC へ渡すアドレス。
    fn rl_entry(&self, cx: &mut Cx) -> Div {
        let e = &self.rel.d["entry"];
        let card = div().flex().flex_col().gap(u(6.)).px(u(14.)).py(u(9.)).rounded(u(10.)).border_1().border_color(hex(pal::LINE));
        let head = div().flex_none().text_size(u(fs::MD)).font_weight(FontWeight::BOLD).child("新しい PC へ");
        if e["exists"] != true {
            let say = note("配る版を決めると、置き場に配る入口（exe）を置き、ここに渡すアドレスが出ます。".into());
            return card.child(div().flex().items_center().gap(u(10.)).child(head).child(say.flex_1().min_w_0()));
        }
        let path = word(&e["path"]).to_string();
        let code = div().id("rlEntry").min_w_0().px(u(8.)).py(u(4.)).rounded(u(6.)).bg(hex(pal::SURFACE_4)).font_family(mono_font());
        let code = tip(code.text_size(u(13.)).child(line(path.clone())), path.clone());
        let b =
            ghost_btn(if self.rel.copied { "✓ コピーしました" } else { "アドレスをコピー" }).h(u(30.)).id("rlCopyPath").cursor_pointer();
        let b = b.on_click(cx.listener(move |me, _, _, cx| {
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(path.clone()));
            me.rel.copied = true;
            cx.notify();
        }));
        let row = Row::new(div().flex().items_center().gap(u(10.))).child(head, None).child(code, None).child(
            tip(b, "その PC へ配る版が写って開き、「この PC に入れる」でショートカットを作れます。BOX の見え方が人で違っても開けます"),
            Some("rlCopyPath".into()),
        );
        let how =
            "このアドレスを渡し、ダブルクリックしてもらいます（ZIP の展開は要りません）。自分に見えるアドレスのまま渡して構いません。";
        card.child(row.done()).child(note(how.into()))
    }

    /// 置いてある版の表と、版を置くボタン（置いている間は進み具合）。
    fn rl_versions(&self, cx: &mut Cx) -> Div {
        let r = &self.rel;
        let can = self.rl_can();
        let sub = match can {
            true => "置くだけでは配りません（試してから「この版を配る」）。同じ版はもう一度置けません。".to_string(),
            false => {
                let role = Some(word(&r.d["me"]["role"])).filter(|t| !t.is_empty()).unwrap_or("-");
                format!("版を置く・配る版を決めるのは、開発者・メンテナンス者だけです（この PC は「{role}」）。")
            }
        };
        let title = div().text_size(u(fs::MD)).font_weight(FontWeight::BOLD).child("置いてある版");
        let head = div().flex().flex_col().flex_1().min_w_0().gap(u(3.)).child(title).children(r.busy.is_none().then(|| note(sub)));
        let mut top = Row::new(div().flex().items_center().gap(u(12.))).child(head, None);
        if can && r.busy.is_none() {
            let b = if self.saving {
                primary_btn_off("ZIP から版を置く…")
            } else {
                primary_btn("ZIP から版を置く…").cursor_pointer()
            };
            let b = b.h(u(32.)).px(u(16.)).id("rlZip").on_click(cx.listener(|me, _, _, cx| me.rl_put(cx)));
            top = top.child(tip(b, "GitHub Releases で受け取った ZIP を選びます"), Some("rlZip".into()));
        }
        let d = div().flex().flex_col().gap(u(8.)).child(top.done()).children(r.busy.as_ref().map(busy_box));
        let d = d.children(r.said.as_ref().filter(|_| r.near && !r.form).map(|s| div().flex().child(said_box(s))));
        let vers = rl::versions(&r.d, r.busy.is_some() || self.saving);
        if vers.is_empty() {
            let t = if can {
                "まだ版を置いていません。「ZIP から版を置く…」で置いてください。"
            } else {
                "まだ版を置いていません。"
            };
            let empty = div().flex().justify_center().py(u(22.)).rounded(u(10.)).border_1().border_color(hex(pal::LINE));
            return d.child(empty.child(note(t.into())));
        }
        let cell = |i: usize| {
            let d = div().flex().items_center().gap(u(6.)).px(u(10.)).overflow_hidden();
            let d = if COLS[i].1 > 0. { d.flex_none().w(u(COLS[i].1)) } else { d.flex_1().min_w_0() };
            d.when(i >= 4, |d| d.justify_end())
        };
        let head = div().flex().h(u(32.)).bg(hex(pal::SURFACE_4)).border_b_1().border_color(hex(pal::LINE)).rounded_t(u(9.));
        let head = head.text_size(u(fs::SM)).font_weight(FontWeight::BOLD).text_color(hex(pal::MUTED));
        let head = head.children(COLS.iter().enumerate().map(|(i, c)| cell(i).child(c.0)));
        let t = div().flex().flex_col().rounded(u(10.)).border_1().border_color(hex(pal::LINE)).text_size(u(13.)).child(head);
        d.child(t.children(vers.iter().enumerate().map(|(i, v)| {
            let d = div().flex().h(u(ROW)).when(i > 0, |d| d.border_t_1().border_color(hex(pal::LINE_SOFT)));
            let d = d.when(v.live, |d| d.bg(hex(LIVE))).when(i + 1 == vers.len(), |d| d.rounded_b(u(9.)));
            let gone = r.gone.as_ref() == Some(&v.version);
            let name = line(v.version.clone()).font_weight(FontWeight::BOLD).when(gone, |d| d.line_through());
            let who = line(format!("{} {}", v.when, v.who).trim().to_string());
            d.child(cell(0).child(name))
                .child(cell(1).children(v.tags.iter().map(|(t, k)| chip(t, *k))))
                .child(cell(2).child(who))
                .child(tip(
                    cell(3).id(probe::id("rlSrc", Some(&v.version))).child(line(v.zip.clone()).text_color(hex(pal::MUTED))),
                    v.zip.clone(),
                ))
                .child(cell(4).child(v.size.clone()))
                .child(if gone { cell(5).child(note("消しています…".into())) } else { self.rl_acts(v, cell(5), cx) })
        })))
    }

    fn rl_acts(&self, v: &Ver, d: Div, cx: &mut Cx) -> Div {
        let mut r = Row::new(d);
        for act in shown_acts(v, &self.rel.armed) {
            let ver = v.version.clone();
            let id = probe::id(key(act), Some(&ver));
            let armed = act == Act::Remove && self.rel.armed.as_ref() == Some(&ver);
            let b = match act {
                _ if armed => danger_btn("もう一度押すと消す"),
                Act::Give => blue_btn(act.word()),
                Act::Remove => ghost_btn(act.word()).text_color(hex(pal::DANGER)),
                _ => ghost_btn(act.word()),
            };
            let b = b.h(u(28.)).px(u(10.)).text_size(u(fs::SM)).id(id.clone()).cursor_pointer();
            let b = b.on_click(cx.listener(move |me, _, _, cx| me.rl_act(act, ver.clone(), cx)));
            r = r.child(tip(b, act.tip()), Some(id));
        }
        r.done()
    }

    /// 頁の字（Web の頁の字と比べる）。
    pub(super) fn rl_shown(&self, cx: &gpui::App) -> Value {
        let r = &self.rel;
        if r.d.is_null() {
            return json!({ "err": r.err });
        }
        let steps = if r.d["reachable"] == true { rl::flow(&r.d).to_vec() } else { vec![] };
        let flow: Vec<_> = steps.into_iter().map(|f| json!([f.0, f.1, f.2, f.3 == Step::Wait])).collect();
        let vers = rl::versions(&r.d, r.busy.is_some() || self.saving);
        let vers: Vec<_> = vers
            .iter()
            .map(|v| {
                let acts = shown_acts(v, &r.armed).into_iter().map(|a| match a {
                    Act::Remove if r.armed.as_ref() == Some(&v.version) => "もう一度押すと消す",
                    a => a.word(),
                });
                json!([
                    v.version,
                    v.live,
                    v.tags.iter().map(|t| t.0).collect::<Vec<_>>(),
                    format!("{} {}", v.when, v.who).trim(),
                    v.zip,
                    v.size,
                    acts.collect::<Vec<_>>()
                ])
            })
            .collect();
        let pin = (r.d["reachable"] == true).then(|| Self::pin_shown(&self.rl_pin()));
        json!({
            "dir": rl::here(&r.d), "ok": r.d["reachable"], "why": r.d["why"], "fresh": rl::fresh(&r.d, r.fresh).0, "adjusted": r.d["adjusted"] == true,
            "change": self.rl_can() && r.busy.is_none() && !r.form, "pin": pin, "flow": flow, "pushed": rl::pushed(&r.d),
            "entry": (r.d["entry"]["exists"] == true).then(|| &r.d["entry"]["path"]), "copied": r.copied,
            "put": r.d["reachable"] == true && self.rl_can() && r.busy.is_none(), "busy": r.busy.as_ref().map(|b| rl::progress(&b.name, b.size, &b.p)),
            "rows": vers, "problems": arr(&r.d["problems"]), "stopped": rl::stopped(&r.fleet),
            "form": self.bd_shown(Bed::Release), "path": r.plot.path.as_ref().map(|p| p.read(cx).shown()),
            "said": r.said.as_ref().map(|s| &s.1),
        })
    }
}

/// 行に出す手。消すのを確かめている間は、押し間違えないように、その 1 つだけにする。
fn shown_acts(v: &Ver, armed: &Option<String>) -> Vec<Act> {
    let only = armed.as_ref() == Some(&v.version);
    v.acts.iter().copied().filter(|a| !only || *a == Act::Remove).collect()
}

/// 操作の名（突き合わせの筋書きが使う）。
fn key(a: Act) -> &'static str {
    match a {
        Act::Give | Act::Back => "rlGive",
        Act::Remove => "rlDel",
        Act::Push | Act::Unpush => "rlPush",
    }
}

/// 写し終えるまで、進み具合を帯に出す。
async fn copying(this: &gpui::WeakEntity<Master>, cx: &mut gpui::AsyncApp) -> Result<(), String> {
    loop {
        cx.background_executor().timer(TICK).await;
        let task = cx.update(|cx| api(cx).send_keep(cx, "GET", "/api/release/place/progress", String::new(), Value::Null));
        let p = task.await.unwrap_or_default();
        if p["state"] == "failed" {
            return Err(Some(word(&p["error"])).filter(|t| !t.is_empty()).unwrap_or("写せませんでした。").into());
        }
        if p["state"] != "running" {
            return Ok(());
        }
        let on = this.update(cx, |me, cx| {
            me.rel.said = Some((Mood::Wait, rl::moving(&p).0));
            cx.notify();
        });
        if on.is_err() {
            return Ok(());
        }
    }
}

/// 版を置いている最中の箱。
fn busy_box(b: &Busy) -> Div {
    let (words, at, sub) = rl::progress(&b.name, b.size, &b.p);
    let d = div()
        .flex()
        .flex_col()
        .gap(u(6.))
        .px(u(14.))
        .py(u(10.))
        .rounded(u(10.))
        .border_1()
        .border_color(hex(pal::LINE))
        .bg(hex(pal::SURFACE_2));
    let bar = div().h(u(6.)).rounded(u(3.)).bg(hex(pal::LINE)).overflow_hidden();
    let fill = div().h_full().rounded(u(3.)).bg(hex(pal::H_INPUT));
    // 割合の分からない間は、薄い色で満たす（進んだように見せない）
    let fill = match at {
        Some(v) => fill.w(gpui::relative(v as f32)),
        None => fill.w_full().opacity(0.25),
    };
    let head = div().text_size(u(13.5)).font_weight(FontWeight::BOLD).child(words);
    // 題と進み具合は 1 段に（1280 でも、下の一覧の最後の行まで送らずに見える）
    let top = div().flex().items_center().gap(u(12.)).child(head.flex_none()).child(note(sub).flex_1().min_w_0().truncate());
    d.child(top).child(bar.child(fill)).child(note("置き終わるまでお待ちください。途中で閉じても、置きかけの版は配られません。".into()))
}

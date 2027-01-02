//! 版と接続の知らせ: 心拍（/api/heartbeat）と更新の係（/__desktop/update）に尋ね続け、見出しの札・下の 2 つの帯（切断・推奨
//! アップデート）・更新履歴の窓の上の箱に出す。見せる値は model::notice。

use super::leave::{To, BAND};
use super::Frame;
use crate::api::api;
use crate::model::notice::{self as nt, About, Line, Tone};
use crate::model::tabs;
use crate::probe::Row;
use crate::stops::hold_blue;
use crate::theme::{fs, mono_font, pal, u};
use crate::widgets::{alpha, blue_btn, ghost_btn, hex, primary_btn, primary_btn_off, rich, text_w};
use gpui::prelude::*;
use gpui::{div, Context, Div, FontWeight, Window};
use gpui_component::tooltip::Tooltip;
use serde_json::{json, Value};
use std::time::Duration;

type Cx<'a> = Context<'a, Frame>;

#[derive(Default)]
pub(super) struct Notice {
    pub(super) known: nt::Known,
    /// 開き直しを頼んでいる（答えを待つ間・頼んだ後はこの窓が閉じる）
    pub(super) leaving: bool,
    /// 更新の係に尋ねる糸（尋ね直すと、前の待ちを捨てる）
    poll: Option<gpui::Task<()>>,
    /// 心拍の糸（始め直すと、すぐに 1 回打つ）
    beat: Option<gpui::Task<()>>,
}

pub(super) fn now() -> i64 {
    chrono::Local::now().timestamp_millis()
}

impl Frame {
    /// 心拍と更新の係への問い合わせを始める（設定を読んだ後。間は設定の heartbeat_interval_seconds）。
    pub(super) fn listen(&mut self, window: &mut Window, cx: &mut Cx) {
        let every = self.input.config.as_ref().and_then(|c| c["heartbeat_interval_seconds"].as_f64()).unwrap_or(3.).max(1.);
        // 切断は、権限の答えにもある（1 つ目の心拍を待たずに言う）
        if self.notice.beat.is_none() {
            self.notice.known.revoked = self.input.me.as_ref().map(|m| m["revoked"].clone()).unwrap_or_default();
            self.ask_update(cx);
        }
        self.notice.beat = Some(cx.spawn_in(window, async move |this, cx| loop {
            let Ok(task) = this.update(cx, |_, cx| api(cx).send_keep(cx, "POST", "/api/heartbeat", String::new(), json!({}))) else {
                return;
            };
            let got = task.await.ok().filter(|d| d.get("error").is_none());
            let on = this.update_in(cx, |me, window, cx| {
                me.learn(|k| k.beat(got.as_ref()), cx);
                if let Some(d) = &got {
                    me.orders(&d["order"], window, cx);
                }
                // 権限をまだ読めていなければ、心拍が通るたびに読み直す
                if got.is_some() && me.input.me.is_none() {
                    me.reread_me(cx);
                }
                !me.leave.quit
            });
            if !on.unwrap_or(false) {
                return;
            }
            cx.background_executor().timer(Duration::from_secs_f64(every)).await;
        }));
    }

    /// 分かった事を覚える（変わったときだけ描き直す）。
    fn learn(&mut self, with: impl FnOnce(&mut nt::Known), cx: &mut Cx) {
        let old = self.notice.known.clone();
        with(&mut self.notice.known);
        if self.notice.known != old {
            cx.notify();
        }
    }

    /// 更新の係に尋ね、次もまた尋ねる（係が無い形〈開発のとき〉なら、もう尋ねない）。
    fn ask_update(&mut self, cx: &mut Cx) {
        self.notice.poll = Some(cx.spawn(async move |this, cx| loop {
            let Ok(task) = this.update(cx, |_, cx| api(cx).send_keep(cx, "GET", "/__desktop/update", String::new(), json!({}))) else {
                return;
            };
            let Some(got) = task.await.ok().filter(|d| d["state"].is_string()) else { return };
            let Ok(wait) = this.update(cx, |me, cx| {
                me.learn(|k| k.update = Some(got), cx);
                me.notice.known.wait()
            }) else {
                return;
            };
            cx.background_executor().timer(Duration::from_secs(wait)).await;
        }));
    }

    /// 開き直して、取り込んだ版にする（窓はこの後に閉じる）。保存していない変更は、先に leave_for が聞く。
    pub(super) fn reopen(&mut self, cx: &mut Cx) {
        if std::mem::replace(&mut self.notice.leaving, true) {
            return;
        }
        crate::memo::flush(cx);
        let task = api(cx).send_keep(cx, "POST", "/__desktop/update/apply", String::new(), json!({}));
        cx.spawn(async move |this, cx| {
            let got = task.await;
            let _ = this.update(cx, |me, cx| {
                let why = match got {
                    Ok(d) => d.get("error").map(crate::model::sources::text),
                    Err(e) => Some(e),
                };
                if let Some(why) = why {
                    me.notice.leaving = false;
                    crate::save::read(cx, false, "開き直せませんでした", why, None);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// 推奨アップデートの、いま帯を出す物（「あとで」で畳んでいれば無い）。
    fn recommend_band(&self) -> Option<nt::Recommend> {
        let memo = self.input.ui_state.as_ref().map(|ui| tabs::memo(ui, nt::SNOOZE)).unwrap_or(Value::Null);
        self.notice.known.recommended().filter(|r| !nt::snoozed(&memo, &r.version, now()))
    }

    /// 版の横の札を押した: 畳んだ帯を戻す・取り込み済みなら開き直す・まだなら更新履歴の窓で言う。
    pub(super) fn tag_press(&mut self, window: &mut Window, cx: &mut Cx) {
        let k = &self.notice.known;
        if k.recommended().is_some() && self.recommend_band().is_none() {
            self.keep([(nt::SNOOZE, Value::Null)], cx);
            return cx.notify();
        }
        if nt::about(k, "").is_some_and(|a| a.go.is_some()) {
            self.leave_for(To::Update, window, cx);
        } else {
            self.open_log(window, cx);
        }
    }

    /// 見出しの版の横の札（開き直している間は、その事だけを言う。帯のボタンが言っていれば任せる）。
    pub(super) fn tag(&self) -> Option<nt::Tag> {
        let t = nt::tag(&self.notice.known)?;
        Some(if self.notice.leaving && self.recommend_band().is_none() && !self.ordered() {
            nt::Tag { words: LEAVING.into(), tip: String::new(), ..t }
        } else {
            t
        })
    }

    /// 更新履歴の窓の上の箱の、版のこと。
    pub(super) fn about(&self) -> Option<About> {
        nt::about(&self.notice.known, &self.head().name)
    }

    /// 箱の中の「開き直す」。
    pub(super) fn go_btn(&self, go: &str) -> Div {
        if self.notice.leaving {
            primary_btn_off(LEAVING)
        } else {
            primary_btn(go.to_string())
        }
    }

    /// 見出しのすぐ下の帯（更新の指示 → 切断 → 推奨アップデート）と、合わせた高さ（中身はその下から始まる）。
    pub(super) fn bands(&self, window: &Window, cx: &mut Cx) -> (Vec<Div>, f32) {
        // マスタ管理の大きな窓が開いている間、更新の指示は窓のいちばん上に出す（見出しの上に場所を空けるのは枠。中身の始まりは同じ）
        let top = self.band_on_top(cx);
        let order = if top { None } else { self.order_band(cx) };
        let cut = nt::revoked(&self.notice.known.revoked).map(|t| {
            // 字が入り切らない窓では折り返す
            let room = window.viewport_size().width.as_f32() - 2. * 18. - 18. - 10.;
            let high = 16. + 18. * (text_w(window, &t, fs::SM, true) * 1.02 / room).ceil();
            let d = div().flex().flex_none().items_center().gap(u(10.)).h(u(high)).px(u(18.)).line_height(u(18.));
            let d = d.bg(hex(pal::DANGER_BG)).text_color(hex(0x8f2a1d));
            let d = d.border_b_1().border_color(hex(pal::DANGER_LINE)).text_size(u(fs::SM)).font_weight(FontWeight::BOLD);
            (d.child(mark("!", pal::DANGER)).child(div().flex_1().min_w_0().child(t)), high)
        });
        let rec = self.recommend_band().map(|r| (self.recommend(&r, cx), REC));
        let all = order.map(|d| (d, BAND)).into_iter().chain(cut).chain(rec);
        let (all, highs): (Vec<Div>, Vec<f32>) = all.unzip();
        (all, highs.iter().sum::<f32>() + if top { BAND } else { 0. })
    }

    fn recommend(&self, r: &nt::Recommend, cx: &mut Cx) -> Div {
        let mark = mark("↻", pal::H_INPUT);
        let name =
            div().flex_none().text_color(hex(pal::H_INPUT)).font_weight(FontWeight::BOLD).child(format!("推奨アップデート {}", r.version));
        let note = div().flex_1().min_w_0().truncate().text_color(hex(0x41566c)).child(r.note.clone());
        let d = div().flex().flex_none().items_center().gap(u(10.)).min_w_0().h(u(REC)).pl(u(18.)).pr(u(16.));
        let d = d.bg(hex(pal::INPUT_SOFT)).border_b_1().border_color(hex(0xb9cde2)).text_size(u(fs::SM));
        let d = Row::new(d).child(mark, None).child(name, None).child(note, None);
        if self.notice.leaving {
            return d.child(small(primary_btn_off(LEAVING)), None).done();
        }
        let (version, ready) = (r.version.clone(), r.ready);
        let later = tipped(
            self.held(small(ghost_btn("あとで")).border_1().id("recLater"), "recLater", cx),
            "4 時間は帯を出しません（見出しの札は残ります）",
        );
        let later = later.on_click(cx.listener(move |me, _, _, cx| {
            me.keep([(nt::SNOOZE, nt::snooze(&version, now()))], cx);
            cx.notify();
        }));
        let (words, tip) = if ready {
            ("更新して開き直す", "今の作業の覚え（表示の設定・選んだ値）はそのままです")
        } else {
            ("取り込みの様子", "新しい版を取り込んでいます。様子と取り込めないときの理由は更新履歴の窓で")
        };
        let go = tipped(
            hold_blue(small(blue_btn(words)).border_1().border_color(hex(pal::H_INPUT)).id("recGo"), &self.stops.of("recGo", cx)),
            tip,
        )
        .on_click(cx.listener(move |me, _, w, cx| {
            if ready {
                me.leave_for(To::Update, w, cx);
            } else {
                me.open_log(w, cx);
            }
        }));
        d.child(later, Some("recLater".into())).child(go, Some("recGo".into())).done()
    }

    /// 箱の見せる値（字は今の画面のように 1 つにつなぐ）。
    pub(super) fn about_shown(&self) -> Value {
        let a = self.about();
        let line = |l: &Line| match l {
            Line::Say(t) => t.replace('\u{1}', ""),
            Line::Path(name, t) => format!("{name}{t}"),
        };
        let about = a.map(|a| json!([format!("{:?}", a.tone), a.lines.iter().map(line).collect::<String>(), a.go]));
        json!([about, nt::notes(&self.notice.known)])
    }

    /// 見せる値（突き合わせの道具）。
    pub(super) fn notice_shown(&self) -> Value {
        let (link, tip) = nt::link(self.notice.known.linked());
        let tag = self.tag().map(|t| json!([t.words, t.tip, format!("{:?}", t.kind)]));
        let rec = self.recommend_band().map(|r| json!([r.version, r.note, r.ready]));
        json!({"link": [link, tip], "tag": tag, "cut": nt::revoked(&self.notice.known.revoked), "rec": rec})
    }
}

/// 推奨アップデートの帯の高さ。
const REC: f32 = 36.;
pub(super) const LEAVING: &str = "開き直しています…";

fn small(d: Div) -> Div {
    d.h(u(24.)).px(u(10.)).text_size(u(12.5))
}

pub(super) fn tipped(d: gpui::Stateful<Div>, tip: impl Into<gpui::SharedString>) -> gpui::Stateful<Div> {
    let tip = tip.into();
    d.cursor_pointer().tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx))
}

/// 帯と箱の頭の、丸い印。
pub(super) fn mark(sign: &'static str, color: u32) -> Div {
    let d = div().flex().flex_none().items_center().justify_center().size(u(18.)).rounded(u(9.)).bg(hex(color));
    d.text_color(hex(pal::ON_FILL)).text_size(u(12.)).font_weight(FontWeight::BOLD).child(sign)
}

/// 箱の地と枠の色。
pub(super) fn tone_color(t: Tone) -> (gpui::Hsla, gpui::Hsla) {
    match t {
        Tone::Ready => (hex(pal::OK_BG), alpha(pal::OK, 0.35)),
        Tone::Warn => (hex(pal::AMBER_SOFT), alpha(pal::WARN_INK, 0.3)),
        Tone::Info => (hex(pal::INPUT_SOFT), hex(pal::LINE_SOFT)),
    }
}

/// 版のことの字。
pub(super) fn about_lines(a: &About) -> Div {
    let line = |l: &Line| match l {
        Line::Say(t) => div().min_w_0().child(rich(t)),
        Line::Path(name, t) => {
            let path = div().flex_1().min_w_0().font_family(mono_font()).text_size(u(fs::XS)).child(t.clone());
            div().flex().items_baseline().gap(u(6.)).min_w_0().child(div().flex_none().child(name.trim_end())).child(path)
        }
    };
    let (sign, color) = match a.tone {
        Tone::Ready => ("✓", pal::OK),
        Tone::Warn => ("!", pal::WARN_INK),
        Tone::Info => ("i", pal::H_INPUT),
    };
    let lines = div().flex().flex_col().flex_1().min_w_0().children(a.lines.iter().map(line));
    div().flex().flex_1().gap(u(10.)).min_w_0().child(div().mt(u(3.)).child(mark(sign, color))).child(lines)
}

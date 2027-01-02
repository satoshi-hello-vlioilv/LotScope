//! 画面を離れる前の確かめと、管理する人からの指示: 終了・窓の ×・更新して開き直す（保存していない変更があれば 1 つの窓でまとめて聞く）、
//! 使用の禁止の覆い、配る版への更新の帯。字と数え方は model::order・確かめの窓は view::leave。
//!
//! タブの行き来では聞かない（画面ごとの下書きは、戻ればそのまま残っている）。

use super::notice::{mark, now, tipped};
use super::{Closed, Frame};
use crate::api::api;
use crate::model::order::{self as od, Phase, Tick, Update};
use crate::probe::Row;
use crate::theme::{fs, pal, u};
use crate::view::leave::{Card, Draft};
use crate::widgets::{alpha, drop_shadow, ghost_btn, hex, primary_btn, primary_btn_off, ringed, topped};
use gpui::prelude::*;
use gpui::{div, Context, Div, FocusHandle, FontWeight, Keystroke, Window};
use serde_json::{json, Value};
use std::time::Duration;

type Cx<'a> = Context<'a, Frame>;

/// 更新の指示の帯の高さ。
pub(super) const BAND: f32 = 46.;

/// 確かめた後にすること。
#[derive(Clone, Copy)]
pub(super) enum To {
    /// 終了する（言葉: どこから終えたか）
    Quit(&'static str),
    /// 取り込んだ版で開き直す
    Update,
}

impl To {
    fn words(self) -> &'static str {
        match self {
            Self::Quit(w) => w,
            Self::Update => "更新して開き直す",
        }
    }
}

/// 使用の禁止の覆い。
struct Ban {
    order: Value,
    /// 保存していない変更がある（閉じると失われる）
    drafts: bool,
    /// キーで選んでいるボタン
    at: usize,
    /// 確かめ直している・確かめた時刻
    busy: bool,
    asked: String,
}

#[derive(Default)]
pub(super) struct Leave {
    ask: Option<(To, Card)>,
    ban: Option<Ban>,
    /// 覆い・窓を出す前に焦点のあった所
    back: Option<FocusHandle>,
    /// 保存が済むのを待つ糸
    wait: Option<gpui::Task<()>>,
    /// 終わる途中（窓はこの後に閉じる）
    pub(super) quit: bool,
    order: Option<(Update, Tick)>,
    /// 画面を起こし直す前に数えていた指示
    last: Option<Update>,
    beat: Option<gpui::Task<()>>,
}

impl Frame {
    /// 保存していない下書き（どの画面の物も）。
    fn drafts(&mut self, cx: &mut Cx) -> Vec<Draft> {
        let mut all = self.dash.read(cx).drafts();
        for l in self.lists_in_order() {
            all.extend(l.update(cx, |l, cx| l.drafts(cx)));
        }
        all.extend(self.master.read(cx).drafts());
        all
    }

    fn keep_drafts(&mut self, cx: &mut Cx) {
        self.dash.update(cx, |d, cx| d.keep_drafts(cx));
        for l in self.lists_in_order() {
            l.update(cx, |l, cx| l.keep_drafts(cx));
        }
        self.master.update(cx, |k, cx| k.keep_drafts(cx));
    }

    fn drop_drafts(&mut self, cx: &mut Cx) {
        self.dash.update(cx, |d, cx| d.drop_drafts(cx));
        for l in self.lists_in_order() {
            l.update(cx, |l, cx| l.drop_drafts(cx));
        }
        self.master.update(cx, |k, cx| k.drop_drafts(cx));
    }

    /// 終了・窓の ×。使用の禁止の間は保存できないので聞かず、捨てて閉じるボタンを選ばせる（捨てるのは、覆いのボタンだけ）。
    pub(super) fn quit(&mut self, words: &'static str, window: &mut Window, cx: &mut Cx) {
        match &mut self.leave.ban {
            Some(b) if b.drafts => b.at = 1,
            Some(_) => self.go_on(To::Quit(words), cx),
            None => self.leave_for(To::Quit(words), window, cx),
        }
        cx.notify();
    }

    /// 窓の × を押した → もう閉じてよいか（閉じる途中にもう一度押したら、待たずに閉じる）。
    pub fn close_asked(&mut self, window: &mut Window, cx: &mut Cx) -> bool {
        let going = self.leave.quit;
        self.quit("アプリを閉じる", window, cx);
        going
    }

    /// 保存していない変更があれば聞いてから、無ければすぐに進む。
    pub(super) fn leave_for(&mut self, to: To, window: &mut Window, cx: &mut Cx) {
        if self.leave.ask.is_some() || self.leave.quit || self.notice.leaving {
            return;
        }
        let d = self.drafts(cx);
        if d.is_empty() {
            return self.go_on(to, cx);
        }
        self.master.update(cx, |k, cx| k.hush(cx));
        for l in self.lists_in_order() {
            l.update(cx, |l, cx| l.hush(cx));
        }
        let can = d.iter().all(|x| x.can);
        self.leave.ask = Some((to, Card::new(to.words().into(), d.into_iter().map(|x| x.name).collect(), can)));
        self.hold_focus(window, cx);
    }

    fn go_on(&mut self, to: To, cx: &mut Cx) {
        match to {
            To::Update => self.reopen(cx),
            To::Quit(_) => self.close(cx),
        }
    }

    /// 覚えを送り、使い終わりを知らせて、窓を閉じてもらう。
    fn close(&mut self, cx: &mut Cx) {
        if std::mem::replace(&mut self.leave.quit, true) {
            return;
        }
        crate::memo::flush(cx);
        let task = api(cx).send_keep(cx, "POST", "/api/shutdown", String::new(), json!({}));
        cx.spawn(async move |this, cx| {
            let _ = task.await;
            let _ = this.update(cx, |_, cx| cx.emit(Closed));
        })
        .detach();
    }

    /// 後ろの欄に字が入らないよう、焦点を枠へ移す（戻せるように覚えて）。
    fn hold_focus(&mut self, window: &mut Window, cx: &mut Cx) {
        if self.leave.back.is_none() {
            self.leave.back = window.focused(cx).filter(|f| *f != self.base);
        }
        window.focus(&self.base, cx);
        cx.notify();
    }

    fn give_focus(&mut self, window: &mut Window, cx: &mut Cx) {
        if let Some(f) = self.leave.back.take() {
            window.focus(&f, cx);
        }
        cx.notify();
    }

    /// 確かめの窓・覆いが出ている間のキー → 受けたか（後ろの画面へは 1 つも渡さない）。
    pub(super) fn leave_key(&mut self, k: &Keystroke, window: &mut Window, cx: &mut Cx) -> bool {
        let (key, shift) = (k.key.as_str(), k.modifiers.shift);
        if let Some(b) = &mut self.leave.ban {
            match key {
                "tab" | "left" | "right" | "up" | "down" => b.at = 1 - b.at,
                "enter" | "space" => {
                    let at = b.at;
                    self.ban_press(at, window, cx);
                }
                _ => {}
            }
        } else if let Some((_, card)) = &mut self.leave.ask {
            if let Some(b) = card.key(key, shift) {
                self.ask_press(b, window, cx);
            }
        } else {
            return false;
        }
        cx.notify();
        true
    }

    fn ask_press(&mut self, b: &'static str, window: &mut Window, cx: &mut Cx) {
        let Some((to, card)) = &mut self.leave.ask else { return };
        let to = *to;
        match b {
            "back" => {
                (self.leave.ask, self.leave.wait) = (None, None);
                self.give_focus(window, cx);
            }
            _ if card.busy => {}
            "discard" => {
                self.leave.ask = None;
                self.drop_drafts(cx);
                self.give_focus(window, cx);
                self.go_on(to, cx);
            }
            _ => {
                card.start();
                self.keep_drafts(cx);
                let hold = api(cx).hold();
                self.leave.wait = Some(cx.spawn_in(window, async move |this, cx| loop {
                    cx.background_executor().timer(Duration::from_millis(60)).await;
                    if !this.update_in(cx, |me, w, cx| me.still_saving(w, cx)).unwrap_or(false) {
                        drop(hold);
                        return;
                    }
                }));
            }
        }
        cx.notify();
    }

    /// 保存の様子を見る: 全部済めば進み、済まない物があれば名を言って残る。まだ待つなら true。
    fn still_saving(&mut self, window: &mut Window, cx: &mut Cx) -> bool {
        let d = self.drafts(cx);
        let Some((to, card)) = &mut self.leave.ask else { return false };
        // 保存できなかった物が 1 つあれば、ほかを待たずに言う
        let bad = d.iter().find(|x| !x.busy);
        if let (None, false) = (bad, d.is_empty()) {
            return true;
        }
        cx.notify();
        if let Some(x) = bad {
            card.failed(&x.name);
            return false;
        }
        let to = *to;
        self.leave.ask = None;
        self.give_focus(window, cx);
        self.go_on(to, cx);
        false
    }

    /* ---- 管理する人からの指示 ---- */

    /// 心拍の答えの order を受ける。
    pub(super) fn orders(&mut self, o: &Value, window: &mut Window, cx: &mut Cx) {
        self.take_ban(&o["ban"], window, cx);
        let on = self.leave.order.as_ref().map(|x| &x.0);
        if on.is_some_and(|x| x.same(&o["update"])) {
            return;
        }
        let was = self.leave.order.take().is_some();
        let Some(new) = Update::take(&o["update"], self.leave.last.as_ref(), now()) else {
            if was {
                cx.notify();
            }
            return;
        };
        self.leave.order = Some((new, Tick { phase: Phase::Wait, go: false, check: false }));
        self.tick(window, cx);
        self.leave.beat = Some(cx.spawn_in(window, async move |this, cx| loop {
            cx.background_executor().timer(Duration::from_secs(1)).await;
            if !this.update_in(cx, |me, w, cx| me.tick(w, cx)).unwrap_or(false) {
                return;
            }
        }));
    }

    /// 1 秒ごと: 残りを数え、時が来たら開き直しへ進む。指示が無くなれば false。
    fn tick(&mut self, window: &mut Window, cx: &mut Cx) -> bool {
        // 聞いている途中・開き直している途中と、禁止で保存できない間は、開き直さない
        let held = self.leave.ask.is_some() || self.notice.leaving || self.leave.ban.as_ref().is_some_and(|b| b.drafts);
        let up = self.notice.known.update.clone();
        let Some((o, was)) = self.leave.order.as_mut().filter(|_| !self.leave.quit) else { return false };
        let t = o.tick(up.as_ref(), held, now());
        if t != *was {
            *was = t;
            cx.notify();
        }
        self.leave.last = Some(o.clone());
        if t.check {
            api(cx).send_keep(cx, "POST", "/__desktop/update/check", String::new(), json!({})).detach();
        }
        if t.go {
            self.leave_for(To::Update, window, cx);
        }
        true
    }

    fn take_ban(&mut self, b: &Value, window: &mut Window, cx: &mut Cx) {
        if let Some(old) = self.leave.ban.as_mut() {
            (old.busy, old.asked) = (false, if old.busy { chrono::Local::now().format("%H:%M:%S").to_string() } else { old.asked.clone() });
        }
        let Some(b) = Some(b).filter(|b| b.is_object()) else {
            if self.leave.ban.take().is_none() {
                return;
            }
            if self.drafts(cx).is_empty() {
                // 禁止の間に断られた読み込みが残らないよう、始めからそろえる
                let last = self.leave.last.take();
                cx.defer_in(window, move |me, window, cx| {
                    *me = Self::new(window, cx);
                    me.leave.last = last;
                    cx.notify();
                });
            } else {
                crate::save::read(cx, true, "使用が許可に戻りました", "続きから保存できます".into(), None);
                self.give_focus(window, cx);
            }
            return;
        };
        if self.leave.ban.as_ref().is_some_and(|x| ["by", "at", "reason"].iter().all(|k| x.order[*k] == b[*k])) {
            return cx.notify();
        }
        let drafts = !self.drafts(cx).is_empty();
        (self.leave.ask, self.leave.wait) = (None, None);
        self.leave.ban = Some(Ban { order: b.clone(), drafts, at: 0, busy: false, asked: String::new() });
        self.hold_focus(window, cx);
    }

    fn ban_press(&mut self, i: usize, window: &mut Window, cx: &mut Cx) {
        let Some(b) = &mut self.leave.ban else { return };
        b.at = i;
        if i == 1 {
            self.go_on(To::Quit(""), cx);
        } else if !std::mem::replace(&mut b.busy, true) {
            self.listen(window, cx);
        }
        cx.notify();
    }

    /* ---- 描く ---- */

    /// いちばん上に重ねる物（使用の禁止の覆いか、確かめの窓）。
    pub(super) fn leave_over(&self, cx: &mut Cx) -> Option<gpui::AnyElement> {
        let d = match (&self.leave.ban, &self.leave.ask) {
            (Some(b), _) => self.cover(b, cx),
            (None, Some((_, card))) => {
                let me = cx.entity().downgrade();
                card.draw(std::rc::Rc::new(move |b, w, cx| {
                    let _ = me.update(cx, |me, cx| me.ask_press(b, w, cx));
                }))
            }
            _ => return None,
        };
        Some(gpui::deferred(d).with_priority(9).into_any_element())
    }

    fn cover(&self, b: &Ban, cx: &mut Cx) -> Div {
        let mut list = div().flex().flex_col().gap(u(4.)).my(u(14.)).px(u(14.)).py(u(12.)).rounded(u(8.)).bg(hex(pal::SURFACE_3));
        for (k, v) in od::ban(&b.order, self.input.me.as_ref()) {
            let k = div().flex_none().w(u(72.)).text_color(hex(pal::MUTED)).child(k);
            list = list.child(div().flex().child(k).child(div().flex_1().min_w_0().font_weight(FontWeight::BOLD).child(v)));
        }
        let warn = b.drafts.then(|| {
            let d = div().mb(u(14.)).text_color(hex(pal::WARN_INK)).font_weight(FontWeight::BOLD);
            d.child("保存していない変更があります。閉じると失われます。許可に戻れば、続きから保存できます。")
        });
        let btn = |i: usize, id: &'static str, d: Div, cx: &mut Cx| {
            let d = d.h(u(34.)).px(u(16.));
            let d = if b.at == i { ringed(d.border_1(), pal::H_INPUT) } else { d };
            d.id(id).cursor_pointer().on_click(cx.listener(move |me, _, w, cx| me.ban_press(i, w, cx)))
        };
        let again = if b.busy { primary_btn_off("確かめています…") } else { primary_btn("いま確かめ直す") };
        let again = btn(0, "banAgain", again, cx);
        let quit =
            if b.drafts { ghost_btn("変更を捨てて閉じる").text_color(hex(0xa33a2c)) } else { ghost_btn("アプリを閉じる") };
        let quit = btn(1, "banQuit", quit, cx);
        let acts = Row::new(div().flex().items_center().gap(u(8.))).child(again, Some("banAgain".into()));
        let acts = acts.child(quit, Some("banQuit".into()));
        // 押しても何も変わらないときに、確かめた事が分かるように
        let asked = (!b.asked.is_empty()).then(|| {
            let d = div().mt(u(10.)).text_size(u(fs::SM)).font_weight(FontWeight::BOLD);
            d.child(format!("{} に確かめました。まだ止められています。", b.asked))
        });
        let head = div().flex().items_center().gap(u(10.)).mb(u(16.)).text_size(u(21.)).font_weight(FontWeight::BOLD);
        let head = head.child(div().ml(u(-4.)).text_size(u(32.)).text_color(hex(pal::DANGER)).child("⊘")).child("使用を止められています");
        let card = topped(pal::DANGER).w(u(560.)).text_size(u(fs::MD)).line_height(u(25.));
        let card = card.px(u(32.)).pt(u(22.)).pb(u(26.)).child(head);
        let card = card.child("この PC とログインID の組では、いまアプリを使えません。使うには、止めた人に連絡してください。許可に戻ると、この画面は自動で消えます。");
        let card = card.child(list).children(warn).child(acts.done()).children(asked);
        let card = card.shadow(vec![drop_shadow(0., 10., 40., alpha(0x0c2230, 0.22))]);
        div().absolute().inset_0().occlude().flex().items_center().justify_center().bg(hex(pal::BG)).child(card)
    }

    /// 更新の指示の帯を出しているか。
    pub(super) fn ordered(&self) -> bool {
        self.leave.order.is_some()
    }

    /// 更新の指示の帯を、窓のいちばん上に重ねるか（マスタ管理の大きな窓が見出しを覆う間）。
    pub(super) fn band_on_top(&self, cx: &gpui::App) -> bool {
        self.leave.order.is_some() && self.master.read(cx).on
    }

    /// 配る版への更新の帯。
    pub(super) fn order_band(&self, cx: &mut Cx) -> Option<Div> {
        let (o, t) = self.leave.order.as_ref()?;
        let why = div().id("updWhy").flex_1().min_w_0().truncate().child(o.why.clone());
        let d = div().flex().flex_none().items_center().gap(u(12.)).h(u(BAND)).px(u(18.)).bg(hex(pal::AMBER_PALE)).border_b_2();
        let d = d.border_color(hex(pal::AMBER_LINE)).text_color(hex(pal::AMBER_INK)).text_size(u(fs::MD)).whitespace_nowrap();
        // 取り込めないときは、取り込んでいる途中と一目で分かるように、印も題も替える
        let (sign, name) = match t.phase {
            Phase::Error => ("!", format!("{} へまだ更新できません", o.version)),
            _ => ("↻", format!("{} へ更新します", o.version)),
        };
        let name = div().flex_none().text_size(u(15.)).font_weight(FontWeight::BOLD).child(name);
        let d = Row::new(d).child(mark(sign, pal::AMBER_INK), None).child(name, None).child(tipped(why, o.why.clone()), None);
        let btn = |b: Div| b.h(u(32.)).px(u(14.));
        if self.notice.leaving {
            return Some(d.child(btn(primary_btn_off(super::notice::LEAVING)), None).done());
        }
        let d = match t.phase {
            Phase::Count(left) => {
                let left =
                    div().flex_none().w(u(46.)).text_right().text_size(u(20.)).font_weight(FontWeight::EXTRA_BOLD).child(od::clock(left));
                let d = d.child(div().flex_none().child(SAY_COUNT), None).child(left, None);
                let more = (!o.more).then(|| {
                    let b = self.held(btn(ghost_btn(MORE)).id("updMore"), "updMore", cx).cursor_pointer();
                    b.on_click(cx.listener(|me, _, w, cx| {
                        if let Some((o, _)) = &mut me.leave.order {
                            o.extend();
                        }
                        me.tick(w, cx);
                    }))
                });
                match more {
                    Some(b) => d.child(b, Some("updMore".into())),
                    None => d,
                }
            }
            p => d.child(div().flex_none().child(say(p)), None),
        };
        let b = if matches!(t.phase, Phase::Count(_) | Phase::Ask) {
            let b = self.held(btn(primary_btn(GO)).id("updGo"), "updGo", cx).cursor_pointer();
            (b.on_click(cx.listener(|me, _, w, cx| me.leave_for(To::Update, w, cx))), "updGo")
        } else {
            let b = self.held(btn(ghost_btn(HOW)).id("updHow"), "updHow", cx).cursor_pointer();
            (b.on_click(cx.listener(|me, _, w, cx| me.open_log(w, cx))), "updHow")
        };
        Some(d.child(b.0, Some(b.1.into())).done())
    }

    /// 見せる値（突き合わせの道具）。
    pub(super) fn leave_shown(&self) -> Value {
        let ban = self.leave.ban.as_ref().map(|b| json!([od::ban(&b.order, self.input.me.as_ref()), b.drafts]));
        let order = self.leave.order.as_ref().map(|(o, t)| {
            if self.notice.leaving {
                return json!([o.version, o.why, "", [super::notice::LEAVING]]);
            }
            let btns: Vec<&str> = match t.phase {
                Phase::Count(_) if !o.more => vec![MORE, GO],
                Phase::Count(_) | Phase::Ask => vec![GO],
                _ => vec![HOW],
            };
            json!([o.version, o.why, if let Phase::Count(_) = t.phase { SAY_COUNT } else { say(t.phase) }, btns])
        });
        json!({"ask": self.leave.ask.as_ref().map(|a| a.1.shown()), "ban": ban, "order": order, "going": self.leave.quit || self.notice.leaving})
    }
}

const SAY_COUNT: &str = "自動で開き直すまで";
const MORE: &str = "5 分延ばす（1 回だけ）";
const GO: &str = "保存を確かめて今すぐ更新";
const HOW: &str = "取り込みの様子";

fn say(p: Phase) -> &'static str {
    match p {
        Phase::Error => "新しい版を取り込めません。取り込めるまで、このまま使えます",
        Phase::Ask => "保存していない変更の答えを待っています",
        _ => "新しい版を取り込んでいます。終わると残り時間が出ます",
    }
}

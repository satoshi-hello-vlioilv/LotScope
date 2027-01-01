//! ロット番号で LotDsp を読む（段 G6-2）: 問い合わせ中の面（段階・経過・案内・中止）と、読めないときの貼り付けの面。
//! どの道で読み、読めなければどうするかは `model::lotfetch`。読めたロットは `Calc::take` が表と計算へ入れる。

use super::calc::{Calc, Cx};
use crate::api::api;
use crate::memo;
use crate::model::lotfetch::{self as lf, Mark, Next, Progress, Roads, Way};
use crate::model::screen::Status;
use crate::model::{lens, tabs};
use crate::probe::Row;
use crate::theme::{fs, pal, u};
use crate::widgets::{alpha, drop_shadow, ghost_btn, ghost_off, hex, line};
use gpui::prelude::*;
use gpui::{div, AnyElement, Div, FocusHandle, Focusable, FontWeight, KeyDownEvent, MouseButton, Task, Window};
use serde_json::{json, Value};
use std::time::{Duration, Instant};

/// 段階を尋ねる間と、読めた後に API の様子を尋ね直すまでの間（中身が裏で項目名を学ぶ）。
const POLL: Duration = Duration::from_millis(500);
const LEARN: Duration = Duration::from_secs(4);
/// 開いた直後の「中止」は受けない（検索を始めた操作の続きで押されるのを防ぐ）
const SETTLE: Duration = Duration::from_millis(300);
const STATUS: &str = "/api/lots/fetch-lotdsp/status";

/// 検索の覚え（計算の画面が持つ）。
pub(super) struct Ask {
    pub config: Value,
    fetch: Option<Fetch>,
    /// 貼り付けの面を出している理由
    pub paste: Option<String>,
    focus: FocusHandle,
    /// 面を出したので、キーを受ける所を移す
    due: bool,
}

struct Fetch {
    p: Progress,
    t0: Instant,
    stopping: bool,
    /// 落とすと、答えが届いても使わない
    _run: [Task<()>; 2],
}

impl Ask {
    pub fn new(cx: &mut Cx) -> Self {
        Self { config: Value::Null, fetch: None, paste: None, focus: cx.focus_handle(), due: false }
    }

    /// 読み終えた: どちらの面も閉じる。
    pub fn done(&mut self) {
        (self.fetch, self.paste) = (None, None);
    }

    /// 画面に重ねる面が出ているか。
    pub fn up(&self) -> bool {
        self.fetch.is_some() || self.paste.is_some()
    }
}

impl Calc {
    fn roads(&self) -> Roads {
        Roads::of(&self.ask.config, &tabs::memo(&self.ui_state, lf::LS_ROUTE), chrono::Utc::now().timestamp_millis() as f64)
    }

    /// 見出し帯の「データ元」の札の字（設定を読む前は無い）。
    pub fn route(&self) -> Option<(String, bool)> {
        (!self.ask.config.is_null()).then(|| tabs::route(Some(&self.ask.config), self.roads().win_first))
    }

    /// 検索欄のロット番号（前後の空白を除き、大文字に）。
    fn lot_asked(&self, cx: &gpui::App) -> String {
        self.query.read(cx).value().trim().to_uppercase()
    }

    /// 一覧で押したロットを検索する。
    pub fn search_for(&mut self, lot: &str, window: &mut Window, cx: &mut Cx) {
        self.query.update(cx, |st, cx| st.set_value(lot.to_string(), window, cx));
        self.search(window, cx);
    }

    /// 「検索」: 使える道の先頭から読む。
    pub(super) fn search(&mut self, window: &mut Window, cx: &mut Cx) {
        if self.ask.fetch.is_some() {
            return;
        }
        let lot = self.lot_asked(cx);
        if lot.is_empty() {
            self.query.read(cx).focus_handle(cx).focus(window, cx);
            return self.fail("ロット番号を入力してください（LotDsp はロット番号で検索します）。".into(), cx);
        }
        self.query.update(cx, |st, cx| st.set_value(lot.clone(), window, cx));
        match self.roads().first() {
            Some(way) => self.read_by(way, lot, cx),
            None => self.open_paste(lf::PASTE_WHY.into(), cx),
        }
    }

    fn read_by(&mut self, way: Way, lot: String, cx: &mut Cx) {
        (self.note, self.error, self.status) = (None, None, Status::Ask);
        (self.cell, self.pop) = (None, None);
        let (path, body) = way.ask(&lot);
        let task = api(cx).send_keep(cx, "POST", path, String::new(), body);
        let p = Progress::new(&lot, way);
        let run = cx.spawn(async move |this, cx| {
            let got = task.await.unwrap_or_else(|e| json!({"kind": "network", "error": format!("アプリに届きません: {e}")}));
            let _ = this.update(cx, |me, cx| me.heard(way, lot, got, cx));
        });
        let poll = cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(POLL).await;
            // API の道は段階を尋ねない（経過の秒を描き直すだけ）
            let ask = (way != Way::Api).then(|| cx.update(|cx| api(cx).get(cx, STATUS, String::new())));
            let st = match ask {
                Some(t) => t.await.unwrap_or(Value::Null),
                None => Value::Null,
            };
            let on = this.update(cx, |me, cx| {
                if let Some(f) = &mut me.ask.fetch {
                    f.p.heard(&st);
                }
                cx.notify();
            });
            if on.is_err() {
                return;
            }
        });
        self.ask.paste = None;
        self.ask.due = true;
        self.ask.fetch = Some(Fetch { p, t0: Instant::now(), stopping: false, _run: [run, poll] });
        cx.notify();
    }

    /// 答えが届いた: 読めたら取り込み、読めなければ次の手へ。
    fn heard(&mut self, way: Way, lot: String, got: Value, cx: &mut Cx) {
        let Some(f) = &mut self.ask.fetch else { return };
        if got["lot"].is_object() {
            f.p.got();
            if way == Way::Direct {
                // 見えない Edge で読めた＝社内。窓を先に使う覚えは要らない
                memo::forget(cx, &mut self.ui_state, lf::LS_ROUTE);
            }
            let via = way.via(&got["seconds"]);
            return self.take(got, lot, via, cx);
        }
        let stopping = f.stopping;
        let roads = self.roads();
        self.ask.fetch = None;
        if got["kind"] == "not_ready" {
            self.ask_api(Duration::ZERO, cx);
        }
        match lf::next(way, roads, &got, stopping) {
            Next::Stop => self.status = Status::Stop,
            Next::Tell(why) => self.fail(why, cx),
            Next::Paste(why) => self.open_paste(why, cx),
            Next::Go { way, remember } => {
                if remember {
                    let now = chrono::Utc::now().timestamp_millis();
                    memo::set(cx, &mut self.ui_state, lf::LS_ROUTE, &json!({"v": "win", "at": now}));
                }
                self.read_by(way, lot, cx);
            }
        }
        cx.notify();
    }

    fn halt(&mut self, cx: &mut Cx) {
        let Some(f) = &mut self.ask.fetch else { return };
        if f.stopping || f.t0.elapsed() < SETTLE {
            return;
        }
        if f.p.way == Way::Api {
            (self.ask.fetch, self.status) = (None, Status::Stop);
        } else {
            f.stopping = true;
            api(cx).send(cx, "POST", "/api/lots/fetch-lotdsp/cancel", String::new(), json!({})).detach();
        }
        cx.notify();
    }

    /// LotDsp の API の様子を尋ね直す（学び終えたら、次から API で読む）。
    pub(super) fn ask_api_later(&self, cx: &mut Cx) {
        if !self.roads().api {
            self.ask_api(LEARN, cx);
        }
    }

    fn ask_api(&self, wait: Duration, cx: &mut Cx) {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            let task = cx.update(|cx| api(cx).get(cx, "/api/lots/lotdsp-api/status", String::new()));
            let Ok(got) = task.await else { return };
            let _ = this.update(cx, |me, cx| {
                if me.ask.config.is_object() {
                    me.ask.config["lotdsp_api"] = got;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    // ---- 貼り付け ----

    fn open_paste(&mut self, why: String, cx: &mut Cx) {
        (self.ask.paste, self.ask.due, self.error, self.status) = (Some(why), true, None, Status::Idle);
        cx.notify();
    }

    fn shut_paste(&mut self, cx: &mut Cx) {
        self.ask.paste = None;
        cx.notify();
    }

    /// クリップボードの中身を取り込む（表の形のある HTML を先に。無ければタブ区切りの字）。
    fn paste(&mut self, cx: &mut Cx) {
        let (html, lot) = (copied(cx), self.lot_asked(cx));
        match html {
            Some(h) => self.import(&h, &lot, "貼り付け", cx),
            None => self.fail(
                "貼り付ける物がありません。LotDsp の進度情報の画面で Ctrl+A → Ctrl+C をしてから、もう一度貼り付けてください。".into(),
                cx,
            ),
        }
    }

    fn pick_saved(&mut self, cx: &mut Cx) {
        let lot = self.lot_asked(cx);
        cx.spawn(async move |this, cx| {
            let Some(got) = crate::save::choose(cx, "取り込む").await else { return };
            let _ = this.update(cx, |me, cx| match got {
                Ok((_, bytes)) => me.import(&String::from_utf8_lossy(&bytes), &lot, "保存ファイル", cx),
                Err(e) => me.fail(e, cx),
            });
        })
        .detach();
    }

    fn open_site(&mut self, cx: &mut Cx) {
        match lens::site(&self.ask.config) {
            Ok(url) => cx.open_url(&url),
            Err(e) => self.fail(e, cx),
        }
    }

    // ---- 描く ----

    /// 窓の全体に重ねる面（出していなければ None）。
    pub fn over(&mut self, window: &mut Window, cx: &mut Cx) -> Option<AnyElement> {
        let on = self.ask.up();
        let here = self.ask.focus.contains_focused(window, cx);
        if on && (std::mem::take(&mut self.ask.due) || !here) {
            self.ask.focus.focus(window, cx);
        } else if !on && here {
            window.blur(cx);
        }
        let (card, dim) = match (&self.ask.fetch, &self.ask.paste) {
            (Some(f), _) => (fetch_card(f, cx), 0.38),
            (None, Some(why)) => (self.paste_card(why, cx), 0.6),
            _ => return None,
        };
        let card = card.bg(hex(pal::SURFACE)).text_color(hex(pal::INK)).overflow_hidden();
        let card = card.shadow(vec![drop_shadow(0., 18., 50., alpha(0x0a1e32, 0.28))]);
        let d = div().absolute().inset_0().occlude().flex().items_center().justify_center().bg(alpha(0x0f1f2e, dim));
        let d = d.track_focus(&self.ask.focus).on_key_down(cx.listener(|me, e: &KeyDownEvent, _, cx| me.over_key(e, cx)));
        Some(d.child(card).into_any_element())
    }

    fn over_key(&mut self, e: &KeyDownEvent, cx: &mut Cx) {
        let k = &e.keystroke;
        match (k.key.as_str(), k.modifiers.control, self.ask.fetch.is_some()) {
            ("escape", _, true) => self.halt(cx),
            ("escape", _, false) => self.shut_paste(cx),
            ("v", true, false) => self.paste(cx),
            _ => {}
        }
        // 面の下の画面へは、どのキーも渡さない
        cx.stop_propagation();
    }

    fn paste_card(&self, why: &str, cx: &mut Cx) -> Div {
        let x = div().id("lotdsp-x").flex().items_center().justify_center().size(u(28.)).rounded(u(7.)).cursor_pointer();
        let x = x.text_size(u(18.)).text_color(hex(pal::MUTED)).hover(|s| s.bg(hex(pal::SURFACE_4))).child("×");
        let x = x.on_click(cx.listener(|me, _, _, cx| me.shut_paste(cx)));
        let head = div().flex().items_center().h(u(52.)).pl(u(18.)).pr(u(12.)).border_b_1().border_color(hex(pal::LINE));
        let head = Row::new(head)
            .child(div().flex_1().text_size(u(16.)).font_weight(FontWeight::BOLD).child("LotDsp 進度情報から取込"), None)
            .child(x, Some("lotdsp-x".into()));
        let lot = Some(self.lot_asked(cx)).filter(|t| !t.is_empty()).unwrap_or_else(|| "-".into());
        let open = ghost_btn("LotDsp を開く").id("lotdsp-open").cursor_pointer().on_click(cx.listener(|me, _, _, cx| me.open_site(cx)));
        let open = Row::new(div().flex().flex_wrap().items_center().gap_x(u(6.)))
            .child(open, Some("lotdsp-open".into()))
            .child(line("ロット番号"), None);
        let open = open
            .child(div().font_weight(FontWeight::BOLD).child(lot), None)
            .child(line("を検索し、「進度情報」タブを出します。"), None)
            .done();
        let copy = div().flex().items_center().gap(u(4.)).child("進度情報の画面で").children(keys("A")).child("→").children(keys("C"));
        let spot =
            div().id("lotdsp-paste").flex().flex_col().items_center().justify_center().gap(u(3.)).h(u(74.)).rounded(u(8.)).cursor_pointer();
        let spot = spot.border_2().border_dashed().border_color(hex(pal::EDIT_FOCUS)).bg(hex(super::calc::EDIT_BG));
        let spot = spot
            .hover(|s| s.bg(hex(pal::EDIT_FIELD)))
            .child(div().font_weight(FontWeight::BOLD).child("ここを押すか、Ctrl+V で貼り付けます"));
        let spot = spot.child(div().text_size(u(fs::SM)).text_color(hex(pal::MUTED)).child("貼り付けると、そのまま取り込みます"));
        let spot = spot.on_click(cx.listener(|me, _, _, cx| me.paste(cx)));
        let file = ghost_btn("保存した HTML を選ぶ").id("lotdsp-file").cursor_pointer();
        let file = file.on_click(cx.listener(|me, _, _, cx| me.pick_saved(cx)));
        let or = line("「名前を付けて保存」した画面でも取り込めます").text_size(u(fs::SM)).text_color(hex(pal::MUTED));
        let foot = Row::new(div().flex().items_center().gap(u(10.))).child(file, Some("lotdsp-file".into())).child(or, None).done();
        let step = |n: &'static str, d: Div| {
            let no = div().flex().flex_none().items_center().justify_center().size(u(22.)).rounded(u(11.)).bg(hex(pal::INPUT_SOFT));
            let no = no.text_size(u(fs::SM)).font_weight(FontWeight::BOLD).text_color(hex(pal::H_INPUT)).child(n);
            div().flex().items_center().gap(u(10.)).min_h(u(30.)).child(no).child(d.flex_1().min_w_0())
        };
        let bad = self.error.clone().map(|t| {
            let d = div().px(u(12.)).py(u(8.)).rounded(u(8.)).bg(hex(pal::DANGER_BG)).text_color(hex(pal::DANGER)).text_size(u(fs::SM));
            d.font_weight(FontWeight::BOLD).child(t)
        });
        let busy =
            (self.status == Status::Busy).then(|| line("取り込んでいます…").text_color(hex(pal::H_INPUT)).font_weight(FontWeight::BOLD));
        let body = div().flex().flex_col().gap(u(10.)).px(u(20.)).pt(u(14.)).pb(u(18.)).text_size(u(fs::MD));
        let body = body.child(div().text_color(hex(pal::MUTED)).line_height(u(21.)).child(why.to_string()));
        let body = body
            .child(step("1", open))
            .child(step("2", copy))
            .child(step("3", div().child(Row::new(div()).child(spot, Some("lotdsp-paste".into())).done())));
        let body = body.child(div().pl(u(32.)).child(foot)).children(busy).children(bad);
        div().w(u(600.)).rounded(u(12.)).on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()).child(head.done()).child(body)
    }

    /// 面の見せる値（評価関数が今の画面の字と突き合わせる）。
    pub fn over_shown(&self, cx: &gpui::App) -> Value {
        let mark = |m: Mark| match m {
            Mark::Done => "済",
            Mark::Skip => "飛",
            Mark::Now => "今",
            Mark::Wait => "",
        };
        let fetch = self.ask.fetch.as_ref().map(|f| {
            let steps: Vec<_> = f.p.steps().into_iter().map(|(m, t)| format!("{}{t}", mark(m))).collect();
            let hint = f.p.hint.then_some(lf::LOGIN_HINT);
            json!({"lot": f.p.lot, "route": f.p.way.title(), "steps": steps, "hint": hint, "stopping": f.stopping})
        });
        let paste = self.ask.paste.as_ref().map(|why| json!({"why": why, "lot": self.lot_asked(cx)}));
        json!({"fetch": fetch, "paste": paste})
    }
}

/// 問い合わせ中の面。
fn fetch_card(f: &Fetch, cx: &mut Cx) -> Div {
    let big = |t: &str| div().text_size(u(fs::LG)).font_weight(FontWeight::BOLD).child(t.to_string());
    let head = div().flex().items_center().justify_between().gap(u(10.)).child(big("LotDsp に問い合わせ中"));
    let head = head.child(big(&f.p.lot).text_color(hex(pal::H_INPUT)));
    let route = div().mt(u(4.)).mb(u(12.)).text_size(u(fs::SM)).text_color(hex(pal::MUTED)).child(f.p.way.title());
    let steps = div().flex().flex_col().gap(u(7.)).children(f.p.steps().into_iter().map(|(m, t)| step_row(m, t)));
    let hint = f.p.hint.then(|| {
        let d = div().mt(u(12.)).px(u(10.)).py(u(8.)).rounded(u(8.)).bg(hex(pal::AMBER_SOFT)).text_color(hex(pal::AMBER_INK));
        d.text_size(u(fs::SM)).line_height(u(19.)).child(lf::LOGIN_HINT)
    });
    let b = if f.stopping {
        ghost_off("中止しています…").id("fetchCancel")
    } else {
        ghost_btn("中止（Esc）").id("fetchCancel").cursor_pointer().on_click(cx.listener(|me, _, _, cx| me.halt(cx)))
    };
    let time = div().flex_1().text_size(u(fs::SM)).text_color(hex(pal::MUTED)).child(format!("{} 秒", f.t0.elapsed().as_secs()));
    let foot = div().flex().items_center().mt(u(14.)).pt(u(10.)).border_t_1().border_color(hex(pal::LINE));
    let foot = Row::new(foot).child(time, None).child(b, Some("fetchCancel".into())).done();
    div().w(u(420.)).rounded(u(14.)).px(u(20.)).pt(u(18.)).pb(u(14.)).child(head).child(route).child(steps).children(hint).child(foot)
}

/// 段階の 1 行（済み＝緑の丸に ✓・今＝藍の太い輪・まだ＝灰の輪・飛ばした＝破線の輪に取り消し線）。
fn step_row(m: Mark, t: &'static str) -> Div {
    let dot = div().flex().flex_none().items_center().justify_center().size(u(16.)).rounded(u(8.)).border_2();
    let d = div().flex().items_center().gap(u(10.)).text_size(u(fs::MD));
    let quiet = pal::QUIET;
    match m {
        Mark::Done => {
            let tick =
                div().text_size(u(11.)).line_height(u(12.)).font_weight(FontWeight::EXTRA_BOLD).text_color(hex(pal::ON_FILL)).child("✓");
            d.child(dot.border_color(hex(pal::OK)).bg(hex(pal::OK)).child(tick)).child(t)
        }
        Mark::Now => {
            let dot = dot.border_color(hex(pal::H_INPUT)).child(div().size(u(6.)).rounded(u(3.)).bg(hex(pal::H_INPUT)));
            d.font_weight(FontWeight::BOLD).child(dot).child(t)
        }
        Mark::Skip => d.text_color(hex(quiet)).child(dot.border_dashed().border_color(hex(pal::LINE))).child(div().line_through().child(t)),
        Mark::Wait => d.text_color(hex(quiet)).child(dot.border_color(hex(pal::LINE))).child(t),
    }
}

/// Ctrl+字 の鍵の形。
fn keys(key: &'static str) -> [Div; 3] {
    let cap = |t: &'static str| {
        let d = div().flex_none().px(u(6.)).rounded(u(4.)).border_1().border_b_2().border_color(hex(pal::LINE)).bg(hex(pal::SURFACE_4));
        d.text_size(u(fs::SM)).line_height(u(18.)).child(t)
    };
    [cap("Ctrl"), div().flex_none().child("+"), cap(key)]
}

/// クリップボードの HTML（無ければ、タブ区切りの字を表にした物）。
fn copied(cx: &gpui::App) -> Option<String> {
    #[cfg(windows)]
    if let Ok(h) = arboard::Clipboard::new().and_then(|mut c| c.get().html()) {
        return Some(h);
    }
    let text = cx.read_from_clipboard().and_then(|c| c.text()).filter(|t| !t.trim().is_empty())?;
    Some(lf::tsv_table(&text))
}

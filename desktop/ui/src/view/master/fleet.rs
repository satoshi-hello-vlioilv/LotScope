//! マスタ管理の「利用状況」の頁: PC ごとの状況（絞る札・並べ替えのできる表・使用の許可・版・確かめの欄）と、使用の履歴（保存期間も）。
//! 決まりは `model::presence`。見た目の工夫（今の画面との違い）:
//! - 操作の結果は、表のすぐ上に残る帯で言う（今の画面は数秒で消える）
//! - 履歴は表だけを送る（見出しと保存期間は、送っても見える）
//! - 「記録を消す」は元に戻せないので、確かめてから消す

use super::rows::{chip, role_chip, MONO};
use super::sources::{said_box, Mood, Said};
use super::*;
use crate::model::master::Tone;
use crate::model::presence::{self as pz, Act, Allow, Filter, Line, Sort, Ver};
use crate::view::roll::rolled;
use crate::widgets::{danger_btn, drop_from, edit_field, ghost_btn, link_btn, pop_box, primary_btn, primary_btn_off};
use crate::widgets::{radio_in, switch_in, text_w};

/// 一覧を読み直す間（開いている間だけ）。
const EVERY: Duration = Duration::from_secs(10);
const HEAD: f32 = 34.;
const ROW: f32 = 38.;
/// 確かめの欄の幅。
const POP: f32 = 430.;
/// 履歴の行の高さと、1 回に出す数。
const USE_ROW: f32 = 32.;
const MORE: u64 = 300;
/// 送り棒のための右の空き（`rolled` と同じ）。
const BAR: f32 = 12.;
/// 履歴の列（名前・幅）。余りは等しく配る。
const USES: [(&str, f32); 7] =
    [("日付", 148.), ("時刻", 150.), ("使った時間", 96.), ("PC名", 140.), ("ログインID", 116.), ("権限区分", 132.), ("版", 190.)];
const WAY_GAP: f32 = 21.;

/// 確かめの欄の中身。
#[derive(Clone, PartialEq)]
enum Ask {
    /// 使用を止める（PC・選んでいる止め方〈true: 禁止・false: 切断〉）
    Stop(String, bool),
    /// 更新させる（None: 更新させられる PC の全部）
    Update(Option<String>),
}

struct Pop {
    ask: Ask,
    /// 出す所（右の端・上の端）
    at: (f32, f32),
    reason: Option<Entity<InputState>>,
}

pub(super) struct Fleet {
    hist: bool,
    d: Value,
    ui: Value,
    filter: Filter,
    pop: Option<Pop>,
    /// 履歴の答え・絞っている PC・出す数
    uses: Value,
    only: Option<String>,
    limit: u64,
    days: Option<Entity<InputState>>,
    said: Option<Said>,
    err: Option<String>,
    roll: ScrollHandle,
    poll: Option<Task<()>>,
    /// いちばん新しい読みの番号（前の読みの答えが後から来ても使わない）
    turn: u64,
}

impl Default for Fleet {
    fn default() -> Self {
        Self {
            hist: false,
            d: Value::Null,
            ui: Value::Null,
            filter: Filter::All,
            pop: None,
            uses: Value::Null,
            only: None,
            limit: MORE,
            days: None,
            said: None,
            err: None,
            roll: ScrollHandle::new(),
            poll: None,
            turn: 0,
        }
    }
}

impl Fleet {
    pub(super) fn close(&mut self) {
        (self.pop, self.said, self.poll, self.days) = (None, None, None, None);
        self.turn += 1;
    }

    fn sort(&self) -> Sort {
        let t = self.ui["keys"][pz::SORT].as_str().unwrap_or("");
        Sort::read(&serde_json::from_str(t).unwrap_or(Value::Null))
    }

    fn to_top(&self) {
        self.roll.set_offset(gpui::point(gpui::px(0.), gpui::px(0.)));
    }

    fn item(&self, key: &str) -> Option<&Value> {
        pz::items(&self.d).iter().find(|x| x["key"] == key)
    }

    /// 確かめの欄で更新させる PC。
    fn list(&self, one: Option<&str>) -> Vec<&Value> {
        match one {
            Some(k) => self.item(k).into_iter().collect(),
            None => pz::goers(&self.d),
        }
    }
}

impl Master {
    // ---- 読む ----

    /// 読み直す（見ている方だけ）。一覧は、見ている間 10 秒ごとに読み直す。
    pub(super) fn fl_load(&mut self, cx: &mut Cx) {
        let f = &mut self.fleet;
        f.turn += 1;
        let (turn, hist) = (f.turn, f.hist);
        let limit = f.limit.to_string();
        let mut q = vec![("limit", limit.as_str())];
        q.extend(f.only.as_deref().map(|k| ("key", k)));
        let (path, q) = if hist { ("/api/presence/sessions", crate::api::q(&q)) } else { ("/api/presence", String::new()) };
        let task = api(cx).get(cx, path, q);
        // 並べ方の覚えは、初めの 1 回だけ読む
        let ui = f.ui.is_null().then(|| api(cx).get(cx, "/api/ui-state", String::new()));
        f.poll = Some(cx.spawn(async move |this, cx| {
            let got = task.await;
            let ui = match ui {
                Some(t) => t.await.ok(),
                None => None,
            };
            let on = this.update(cx, |me, cx| {
                let f = &mut me.fleet;
                if f.turn != turn {
                    return false;
                }
                if let Some(ui) = ui {
                    f.ui = ui;
                }
                crate::memo::catch_up(cx, &mut f.ui);
                match got {
                    Ok(d) if hist => {
                        if f.uses["historyDays"] != d["historyDays"] {
                            f.days = None;
                        }
                        (f.uses, f.err) = (d, None);
                    }
                    Ok(d) => (f.d, f.err) = (d, None),
                    Err(e) => f.err = Some(e),
                }
                cx.notify();
                !hist
            });
            if !matches!(on, Ok(true)) {
                return;
            }
            loop {
                cx.background_executor().timer(EVERY).await;
                // 確かめの欄を開いている間と、送っている間は読み直さない
                let again = this.update(cx, |me, cx| {
                    let go = me.fleet.pop.is_none() && !me.saving && me.ask.is_none();
                    if go {
                        me.fl_load(cx);
                    }
                    go
                });
                if !matches!(again, Ok(false)) {
                    return;
                }
            }
        }));
    }

    fn fl_view(&mut self, hist: bool, only: Option<String>, cx: &mut Cx) {
        let f = &mut self.fleet;
        f.close();
        (f.hist, f.only, f.limit, f.uses) = (hist, only, MORE, Value::Null);
        f.to_top();
        self.fl_load(cx);
        cx.notify();
    }

    fn fl_say(&mut self, mood: Mood, words: impl Into<String>) {
        self.fleet.said = Some((mood, words.into()));
    }

    // ---- 操作 ----

    /// 一覧で押した手。元に戻せる手はすぐに、相手の作業を止める手（禁止・切断・更新）と記録を消す手は確かめてから。
    fn fl_act(&mut self, act: Act, key: &str, cx: &mut Cx) {
        self.fleet.said = None;
        let Some(x) = self.fleet.item(key) else { return };
        let pc = x["pc"].as_str().unwrap_or("").to_string();
        let login = x["login"].as_str().unwrap_or("").to_string();
        match act {
            Act::Stop(ban) => self.fl_ask(Ask::Stop(key.into(), ban), &format!("pzs={key}"), cx),
            Act::Update => self.fl_ask(Ask::Update(Some(key.into())), &format!("pzu={key}"), cx),
            Act::Unban => self.fl_order("unban", vec![key.into()], String::new(), format!("{pc} の使用を許可に戻しました"), cx),
            Act::Cancel => self.fl_order("cancel", vec![key.into()], String::new(), format!("{pc} の更新の指示を取り消しました"), cx),
            Act::Allow => self.fl_send("allow", json!({ "key": key }), ("できませんでした", format!("{pc} の切断を解きました")), cx),
            Act::Forget => {
                let words = format!("「{pc} ／ {login}」の記録と使用の履歴を消します。元に戻せません。");
                self.sure("記録を消しますか", words, "記録を消す", Sure::Forget(key.into()), cx);
            }
        }
        cx.notify();
    }

    pub(super) fn fl_forget(&mut self, key: &str, cx: &mut Cx) {
        self.fl_send("forget", json!({ "key": key }), ("消せませんでした", "記録を消しました".into()), cx);
    }

    /// 押した物のすぐ下に、確かめの欄を出す。まとめての更新は札の下から（札の内訳を隠さない）、止める欄は切り替えの左から右へ（PC名を隠さない）。
    fn fl_ask(&mut self, ask: Ask, near: &str, cx: &mut Cx) {
        let z = crate::theme::zoom();
        let card = probe::id("pzc", Some(Filter::Outdated.say().0));
        let of = |id: &str| cx.try_global::<probe::Probes>().and_then(|p| p.0.get(id).copied());
        let (x, y) = of(near).map_or((600., 200.), |b| {
            (if near == "pzGo" { b.right() } else { b.left() + gpui::px(POP * z) }.as_f32(), b.bottom().as_f32())
        });
        let y = of(&card).filter(|_| near == "pzGo").map_or(y, |b| b.bottom().as_f32());
        let at = (x / z, y / z + 4.);
        self.fleet.said = None;
        self.fleet.pop = Some(Pop { ask, at, reason: None });
        cx.notify();
    }

    fn fl_send(&mut self, to: &str, body: Value, (bad, good): (&'static str, String), cx: &mut Cx) {
        let send = ("POST", format!("/api/presence/{to}"), String::new(), body);
        let then = move |me: &mut Self, got: Value, cx: &mut Cx| {
            (me.fleet.pop, me.notice) = (None, None);
            match got["error"].as_str() {
                Some(e) => me.fl_say(Mood::Bad, format!("✕ {bad}: {e}")),
                None => {
                    let left = got["skipped"].as_array().map_or(&[][..], Vec::as_slice);
                    let why = left.first().and_then(|x| x["why"].as_str()).unwrap_or("");
                    let rest =
                        if left.is_empty() { String::new() } else { format!("。{} 台は見送りました（{why}）", left.len()) };
                    me.fl_say(Mood::Ok, format!("✓ {good}{rest}"));
                }
            }
            me.fl_load(cx);
        };
        self.push(send, "指示", then, cx);
    }

    fn fl_order(&mut self, act: &str, keys: Vec<String>, reason: String, good: String, cx: &mut Cx) {
        self.fl_send("order", json!({"act": act, "keys": keys, "reason": reason}), ("指示できませんでした", good), cx);
    }

    /// 確かめの欄で決めた。
    fn fl_yes(&mut self, cx: &mut Cx) {
        let Some(p) = self.fleet.pop.as_ref().filter(|_| !self.saving) else { return };
        let reason = p.reason.as_ref().map(|r| r.read(cx).value().trim().to_string()).unwrap_or_default();
        match p.ask.clone() {
            Ask::Update(one) => {
                let list = self.fleet.list(one.as_deref());
                let keys: Vec<String> = list.iter().filter_map(|x| x["key"].as_str().map(str::to_string)).collect();
                let to = self.fleet.d["fleet"]["latest"].as_str().unwrap_or("");
                let good = format!("{} 台に {to} への更新を指示しました", keys.len());
                self.fl_order("update", keys, reason, good, cx);
            }
            Ask::Stop(key, ban) => {
                let pc = self.fleet.item(&key).and_then(|x| x["pc"].as_str()).unwrap_or("").to_string();
                if ban {
                    self.fl_order("ban", vec![key], reason, format!("{pc} の使用を禁止しました"), cx);
                } else {
                    let good = format!("{pc} を 5 分だけ切断しました");
                    self.fl_send("disconnect", json!({"key": key, "reason": reason}), ("切断できませんでした", good), cx);
                }
            }
        }
    }

    fn fl_keep(&mut self, cx: &mut Cx) {
        let Some(st) = self.fleet.days.as_ref().filter(|_| !self.saving) else { return };
        let send = ("POST", "/api/presence/retention".to_string(), String::new(), json!({"days": st.read(cx).value().to_string()}));
        let then = |me: &mut Self, got: Value, cx: &mut Cx| {
            match got["error"].as_str() {
                Some(e) => me.fl_say(Mood::Bad, format!("✕ {e}")),
                None => {
                    let words = format!("✓ 使用の履歴を {} 日残すようにしました（全員の PC に効きます）。", got["historyDays"]);
                    me.fl_say(Mood::Ok, words);
                }
            }
            me.fl_load(cx);
        };
        self.push(send, "保存", then, cx);
    }

    pub(super) fn fl_prune(&mut self, cx: &mut Cx) {
        let send = ("POST", "/api/presence/prune".to_string(), String::new(), json!({}));
        let then = |me: &mut Self, got: Value, cx: &mut Cx| {
            match got["error"].as_str() {
                Some(e) => me.fl_say(Mood::Bad, format!("✕ {e}")),
                None => me.fl_say(Mood::Ok, format!("✓ {} ファイル（{} 回分）を消しました。", got["files"], got["sessions"])),
            }
            me.fl_load(cx);
        };
        self.push(send, "整理", then, cx);
    }

    pub(super) fn fl_key(&mut self, k: &str) -> bool {
        self.tab == Tab::Presence && k == "escape" && self.fleet.pop.take().is_some()
    }

    // ---- 描く ----

    fn fl_dress(&mut self, window: &mut Window, cx: &mut Cx) {
        let f = &mut self.fleet;
        if let Some(p) = f.pop.as_mut().filter(|p| p.reason.is_none()) {
            let st = cx.new(|cx| InputState::new(window, cx).placeholder("理由（任意・相手の画面に出ます）"));
            st.read(cx).focus_handle(cx).focus(window, cx);
            p.reason = Some(st);
        }
        if f.hist && f.days.is_none() && f.uses["can"]["canForget"] == true {
            let v = f.uses["historyDays"].to_string();
            let st = cx.new(|cx| InputState::new(window, cx).default_value(v));
            cx.subscribe(&st, |me: &mut Self, _, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::PressEnter { .. }) {
                    me.fl_keep(cx);
                }
            })
            .detach();
            f.days = Some(st);
        }
    }

    pub(super) fn fl_page(&mut self, w: f32, window: &mut Window, cx: &mut Cx) -> Div {
        self.fl_dress(window, cx);
        let w = w - 36.;
        let d = div().flex().flex_col().px(u(18.)).pt(u(10.)).pb(u(14.)).bg(hex(pal::SURFACE_2)).rounded_br(u(CORNER));
        let d = d.child(self.fl_views(cx));
        let d = d.children(self.fleet.said.as_ref().map(|s| div().flex().flex_none().pb(u(10.)).child(said_box(s))));
        let wait = |t: String| div().py(u(40.)).flex().justify_center().text_color(hex(pal::MUTED)).child(t);
        let data = if self.fleet.hist { &self.fleet.uses } else { &self.fleet.d };
        if data.is_null() {
            return d.child(wait(self.fleet.err.clone().unwrap_or_else(|| "読んでいます…".into())));
        }
        if self.fleet.hist {
            return d.child(self.fl_uses(window, cx)).child(self.fl_days(window, cx));
        }
        d.child(self.fl_cards(cx)).child(self.fl_table(w, window, cx)).children(self.fl_pop(window, cx))
    }

    /// 見方の切り替えと、記録の置き場。
    fn fl_views(&self, cx: &mut Cx) -> Div {
        let d = div().flex().flex_none().items_center().gap(u(2.)).mb(u(10.)).border_b_1().border_color(hex(pal::LINE));
        let mut r = Row::new(d);
        for (key, word) in [("status", "PC ごとの状況"), ("history", "使用の履歴")] {
            let (hist, id) = (key == "history", probe::id("pzv", Some(key)));
            let on = hist == self.fleet.hist;
            let b = div().id(id.clone()).flex().flex_none().items_center().h(u(34.)).px(u(16.)).mb(u(-1.)).border_b_3().cursor_pointer();
            let b = b.font_weight(FontWeight::BOLD).text_size(u(13.5)).child(word);
            let b = if on {
                b.border_color(hex(pal::H_INPUT)).text_color(hex(pal::H_INPUT))
            } else {
                b.border_color(gpui::transparent_black()).text_color(hex(pal::MUTED)).hover(|s| s.text_color(hex(pal::INK)))
            };
            r = r.child(b.on_click(cx.listener(move |me, _, _, cx| me.fl_view(hist, None, cx))), Some(id));
        }
        if self.fleet.hist || self.fleet.d.is_null() {
            return r.done();
        }
        let (t, dir) = pz::place(&self.fleet.d);
        let bad =
            (self.fleet.d["readable"] != true).then(|| div().flex_none().text_color(hex(pal::DANGER)).child("記録を読めませんでした。"));
        let full = format!("{t} {dir}");
        let p = div().id("pzPlace").flex().min_w_0().gap(u(6.)).text_size(u(fs::SM)).text_color(hex(pal::MUTED));
        let p = p.child(div().flex_none().child(t)).child(line(dir).font_family(MONO).text_size(u(12.))).children(bad);
        r.child(div().flex_1().min_w(u(16.)), None).child(tip(p, full), None).done()
    }

    /// 数の札（押すと絞る）と、配る版。
    fn fl_cards(&self, cx: &mut Cx) -> Div {
        let mut r = Row::new(div().flex().flex_none().items_stretch().gap(u(10.)).mb(u(10.)));
        let shape = || {
            let d = div().flex().flex_none().items_center().min_w(u(112.)).min_h(u(64.)).rounded(u(10.)).border_1().bg(hex(pal::SURFACE));
            d.border_color(hex(pal::LINE))
        };
        let put = |a: String, b: Div, c: String, ink: u32| {
            let d = div().flex().flex_col().px(u(14.)).py(u(8.));
            let d = d.child(div().text_size(u(fs::SM)).text_color(hex(ink)).child(a)).child(b);
            d.children((!c.is_empty()).then(|| div().text_size(u(12.)).text_color(hex(ink)).child(c)))
        };
        let goers = pz::goers(&self.fleet.d).len();
        for (f, n, why) in pz::cards(&self.fleet.d) {
            let (on, warn) = (f == self.fleet.filter, f == Filter::Outdated && n > 0);
            let id = probe::id("pzc", Some(f.say().0));
            let ink = if warn { pal::WARN_INK } else { pal::MUTED };
            let num =
                div().flex().items_baseline().gap(u(3.)).child(div().text_size(u(21.)).font_weight(FontWeight::BOLD).child(n.to_string()));
            let num = num.child(div().text_size(u(fs::SM)).text_color(hex(pal::MUTED)).child("台"));
            let head = if on && !warn { pal::H_INPUT } else { ink };
            let mut b = put(f.say().1.into(), num.text_color(hex(if warn { pal::WARN_INK } else { pal::INK })), why, head);
            if on {
                b = b.font_weight(FontWeight::BOLD);
            }
            let to = if on { Filter::All } else { f };
            let b = b.id(id.clone()).h_full().cursor_pointer().on_click(cx.listener(move |me, _, _, cx| {
                me.fleet.filter = to;
                me.fleet.to_top();
                cx.notify();
            }));
            let hint = match f {
                Filter::All => "すべての PC を出します".to_string(),
                f => format!("「{}」の PC だけを出します（もう一度押すと、すべて）", f.say().1),
            };
            let card = match (on, warn) {
                (true, true) => shape().bg(hex(pal::AMBER_PALE)).border_color(hex(pal::ACCENT)).border_2(),
                (true, false) => shape().bg(hex(pal::INPUT_SOFT)).border_color(hex(pal::H_INPUT)).border_2(),
                (false, true) => shape().bg(hex(pal::AMBER_SOFT)).border_color(hex(pal::AMBER_LINE)),
                _ => shape().hover(|s| s.border_color(hex(pal::H_INPUT))),
            };
            let mut c = Row::new(card).child(tip(b, hint), Some(id));
            if warn && goers > 0 {
                let go = primary_btn(format!("↻ {goers} 台を更新させる…")).mr(u(12.)).id("pzGo").cursor_pointer();
                let go = go.on_click(cx.listener(|me, _, _, cx| me.fl_ask(Ask::Update(None), "pzGo", cx)));
                c = c.child(go, Some("pzGo".into()));
            }
            r = r.child(c.done(), None);
        }
        let [a, b, c] = pz::latest(&self.fleet.d);
        let b = div().text_size(u(21.)).font_weight(FontWeight::BOLD).text_color(hex(pal::INK)).child(b);
        r.child(div().flex_1(), None).child(shape().border_dashed().bg(hex(pal::SURFACE_2)).child(put(a, b, c, pal::MUTED)), None).done()
    }

    /// 列の幅と左右の余白: 中身に合わせ、余りは 8 つの列に等しく配る。狭ければ余白を詰める。
    fn fl_widths(&self, lines: &[Line], w: f32, window: &Window) -> ([f32; 9], f32) {
        let mut ws = [0f32; 9];
        for (i, c) in pz::COLS.iter().enumerate() {
            ws[i] = text_w(window, c.label, fs::SM, true) + 18.;
        }
        let small = |t: &str| text_w(window, t, fs::SM, true);
        for l in lines {
            let allow = match &l.allow {
                Allow::Always(_) => small("いつも許可"),
                Allow::Switch { word, .. } => 42. + small(word),
            };
            let ver = match l.ver.0 {
                Ver::Go => small(l.ver.1) + 40.,
                Ver::Wait => small(l.ver.1) + small("取り消す") + 8.,
                _ => small(l.ver.1),
            };
            let role = if l.role.is_empty() { "一般ユーザー" } else { l.role.as_str() };
            let all = [
                text_w(window, &l.pc, fs::MD, true) + if l.me { 62. } else { 0. },
                l.login.chars().count() as f32 * 8.,
                small(role) + 20.,
                allow,
                small(&l.last) + if l.online { 20. } else { 4. },
                text_w(window, &l.version, fs::MD, true) + 8. + ver,
                text_w(window, &l.count, fs::MD, false),
                text_w(window, &l.time, fs::MD, false),
                small("履歴") + small("記録を消す") + 14.,
            ];
            for (a, b) in ws.iter_mut().zip(all) {
                *a = a.max(b + 2.);
            }
        }
        let sum: f32 = ws.iter().sum();
        let pad = ((w - sum) / 18.).clamp(4., 14.);
        let more = ((w - sum - 9. * 2. * pad) / 8.).max(0.);
        for (i, a) in ws.iter_mut().enumerate() {
            *a += 2. * pad + if i < 8 { more } else { 0. };
        }
        (ws, pad)
    }

    fn fl_table(&self, w: f32, window: &Window, cx: &mut Cx) -> Div {
        let (f, sort) = (&self.fleet, self.fleet.sort());
        let lines = pz::lines(&f.d, f.filter, sort, chrono::Local::now().naive_local());
        let (ws, pad) = self.fl_widths(&lines, w - 2. - BAR, window);
        let cell = |i: usize| {
            let d = div().flex().flex_none().items_center().gap(u(6.)).w(u(ws[i])).px(u(pad)).overflow_hidden();
            d.when(i < 8 && pz::COLS[i].num || i == 8, |d| d.justify_end())
        };
        let mut head = Row::new(
            div().flex().flex_none().h(u(HEAD)).bg(hex(pal::SURFACE_4)).border_b_1().border_color(hex(pal::LINE)).rounded_t(u(9.)),
        );
        for (i, c) in pz::COLS.iter().enumerate() {
            let (on, id) = (sort.at == i, probe::id("pzt", Some(c.key)));
            let (mark, ink) = match (on, sort.down) {
                (true, true) => ("▼", pal::H_INPUT),
                (true, false) => ("▲", pal::H_INPUT),
                _ => ("↕", pal::MUTED),
            };
            let b = cell(i).h_full().gap(u(4.)).text_size(u(fs::SM)).font_weight(FontWeight::BOLD).cursor_pointer();
            let b = b.text_color(hex(if on { pal::H_INPUT } else { 0x4b5f72 })).hover(|s| s.bg(hex(pal::INPUT_SOFT)));
            let b = b.child(div().flex_none().child(c.label)).child(div().flex_none().text_size(u(11.5)).text_color(hex(ink)).child(mark));
            let b = b.id(id.clone()).on_click(cx.listener(move |me, _, _, cx| {
                let to = me.fleet.sort().press(i).memo();
                crate::memo::set(cx, &mut me.fleet.ui, pz::SORT, &to);
                me.fleet.to_top();
                cx.notify();
            }));
            head = head.child(tip(b, format!("「{}」で並べ替えます", c.label)), Some(id));
        }
        let b = div().flex().flex_col().min_h_0().rounded(u(10.)).border_1().border_color(hex(pal::LINE)).bg(hex(pal::SURFACE));
        let b = b.child(head.done());
        if lines.is_empty() {
            let t = div().flex().justify_center().py(u(36.)).text_color(hex(pal::MUTED)).child(pz::empty(f.filter));
            return b.child(t);
        }
        let tall = lines.len() as f32 * ROW;
        let list = div().children(lines.iter().map(|l| self.fl_row(l, &cell, cx)));
        b.h(u(HEAD + 2. + tall)).child(rolled("pz-list", &f.roll, list, pal::SURFACE).flex_1().rounded_b(u(9.)))
    }

    fn fl_row(&self, l: &Line, cell: &impl Fn(usize) -> Div, cx: &mut Cx) -> Div {
        // 下地と線は、送り棒の下まで通す
        let d = div().flex().flex_none().h(u(ROW)).mr(u(-BAR)).border_b_1().border_color(hex(pal::LINE_SOFT));
        let d = d.when(l.banned, |d| d.bg(hex(pal::DANGER_BG))).when(l.me && !l.banned, |d| d.bg(hex(0xf5f9fd)));
        // 確かめの欄を開いている行（どの PC の話かを、表の中でも示す）
        let asked = matches!(self.fleet.pop.as_ref().map(|p| &p.ask), Some(Ask::Stop(k, _) | Ask::Update(Some(k))) if *k == l.key);
        let d = d.when(asked, |d| d.bg(hex(pal::INPUT_SOFT)));
        let name = line(l.pc.clone()).flex_none().font_weight(FontWeight::BOLD);
        let last = if l.online { chip(&l.last, Tone::Ok) } else { line(l.last.clone()).text_color(hex(pal::RO_INK)) };
        let last = match l.at.is_empty() {
            true => cell(4).child(last).into_any_element(),
            false => {
                tip(cell(4).child(last).id(probe::id("pzl", Some(&l.key))), l.at.replace('T', " ").replace('-', "/")).into_any_element()
            }
        };
        d.child(cell(0).child(name).children(l.me.then(|| chip("あなた", Tone::Info))))
            .child(cell(1).child(line(l.login.clone()).font_family(MONO)))
            .child(cell(2).child(role_chip(&l.role)))
            .child(self.fl_allow(l, cell(3), cx))
            .child(last)
            .child(self.fl_ver(l, cell(5), cx))
            .child(cell(6).child(line(l.count.clone())))
            .child(cell(7).child(line(l.time.clone())))
            .child(self.fl_acts(l, cell(8), cx))
    }

    /// 使用の許可: 止められない PC は字だけ。ほかは切り替えの札（字が状態を言う）。
    fn fl_allow(&self, l: &Line, d: Div, cx: &mut Cx) -> Div {
        let (act, word, can, why) = match &l.allow {
            Allow::Always(why) => {
                let t = div().id(probe::id("pza", Some(&l.key))).text_size(u(fs::SM)).text_color(hex(pal::MUTED)).child("いつも許可");
                return d.child(tip(t, *why));
            }
            Allow::Switch { act, word, can, why } => (*act, *word, *can, why.clone()),
        };
        let (fill, ink) = match act {
            Act::Unban => (pal::DANGER, pal::DANGER),
            Act::Allow => (pal::ACCENT, pal::WARN_INK),
            _ => (pal::H_XFER, pal::INK),
        };
        let off = matches!(act, Act::Unban | Act::Allow);
        let sw = switch_in(!off, fill).when(off, |d| d.bg(hex(fill)));
        let id = probe::id("pzs", Some(&l.key));
        let t = div().text_size(u(fs::SM)).text_color(hex(ink)).when(ink != pal::INK, |d| d.font_weight(FontWeight::BOLD)).child(word);
        let b = div().id(id.clone()).flex().flex_none().items_center().gap(u(6.)).child(sw).child(t);
        let key = l.key.clone();
        let b = match can {
            true => b.cursor_pointer().on_click(cx.listener(move |me, _, _, cx| me.fl_act(act, &key, cx))),
            false => b.opacity(0.6),
        };
        Row::new(d).child(tip(b, why), Some(id)).done()
    }

    fn fl_ver(&self, l: &Line, d: Div, cx: &mut Cx) -> Div {
        let (v, word, why) = &l.ver;
        let (id, key) = (probe::id("pzu", Some(&l.key)), l.key.clone());
        let r = Row::new(d).child(div().flex_none().font_weight(FontWeight::BOLD).child(l.version.clone()), None);
        if *v == Ver::Go {
            let b =
                div().flex().flex_none().items_center().h(u(26.)).px(u(10.)).rounded(u(13.)).border_1().border_color(hex(pal::AMBER_LINE));
            let b = b.bg(hex(pal::AMBER_SOFT)).text_color(hex(pal::WARN_INK)).text_size(u(fs::SM)).font_weight(FontWeight::BOLD);
            let b = b.hover(|s| s.bg(hex(pal::AMBER_PALE))).child(format!("↻ {word}")).id(id.clone()).cursor_pointer();
            let b = b.on_click(cx.listener(move |me, _, _, cx| me.fl_act(Act::Update, &key, cx)));
            return r.child(tip(b, why.clone()), Some(id)).done();
        }
        let ink = match v {
            Ver::Ok => pal::OK,
            Ver::Skip | Ver::Ban if *word != "次に開くと禁止" => pal::MUTED,
            Ver::Wait => pal::H_INPUT,
            _ => pal::WARN_INK,
        };
        let t = div().id(probe::id("pzw", Some(&l.key))).flex_none().text_size(u(fs::SM)).font_weight(FontWeight::BOLD);
        let r = r.child(tip(t.text_color(hex(ink)).child(*word), why.clone()), None);
        if *v != Ver::Wait {
            return r.done();
        }
        let b = link_btn("取り消す").id(id.clone()).cursor_pointer();
        r.child(b.on_click(cx.listener(move |me, _, _, cx| me.fl_act(Act::Cancel, &key, cx))), Some(id)).done()
    }

    fn fl_acts(&self, l: &Line, d: Div, cx: &mut Cx) -> Div {
        let (h, f) = (probe::id("pzh", Some(&l.key)), probe::id("pzf", Some(&l.key)));
        let (k, key) = (l.key.clone(), l.key.clone());
        let hist = link_btn("履歴").id(h.clone()).cursor_pointer();
        let hist = hist.on_click(cx.listener(move |me, _, _, cx| me.fl_view(true, Some(k.clone()), cx)));
        // 消せない PC でも、「履歴」の置き場をそろえる
        let wide = div().flex().flex_none().justify_end().min_w(u(66.));
        let del = l.forget.then(|| {
            let b = div().id(f.clone()).flex_none().text_size(u(fs::SM)).text_color(hex(pal::MUTED)).underline().cursor_pointer();
            let b = b.hover(|s| s.text_color(hex(pal::DANGER))).child("記録を消す");
            b.on_click(cx.listener(move |me, _, _, cx| me.fl_act(Act::Forget, &key, cx)))
        });
        let del = del.map(|b| tip(b, "この PC の記録と使用の履歴を消します"));
        let del = Row::new(wide).children(del.map(|b| (b, Some(f)))).done();
        let hist = tip(hist, "この PC・ログインID の使用の履歴（いつ・どの版で・何分）");
        Row::new(d.gap(u(8.))).child(hist, Some(h)).child(del, None).done()
    }

    // ---- 確かめの欄 ----

    /// 決めるボタンの字・赤いか。
    fn fl_go(&self, ask: &Ask) -> (String, bool) {
        match ask {
            Ask::Stop(_, true) => ("使用を禁止する".into(), true),
            Ask::Stop(_, false) => ("5 分だけ切断する".into(), false),
            Ask::Update(one) => (pz::update_ask(&self.fleet.d, &self.fleet.list(one.as_deref()), one.is_none()).yes, false),
        }
    }

    fn fl_pop(&self, window: &Window, cx: &mut Cx) -> Option<AnyElement> {
        let p = self.fleet.pop.as_ref()?;
        let d = pop_box(POP).px(u(16.)).py(u(14.)).occlude();
        let small = |t: &str| div().text_size(u(12.)).line_height(u(18.)).text_color(hex(pal::MUTED)).child(t.to_string());
        let title = |t: String| div().text_size(u(fs::LG)).font_weight(FontWeight::BOLD).child(t);
        let d = match &p.ask {
            Ask::Stop(key, ban) => {
                let a = pz::stop_ask(self.fleet.item(key)?);
                let mut r = Row::new(d).child(title(a.title), None);
                let n = a.ways.len();
                for (i, (way, word, say)) in a.ways.into_iter().enumerate() {
                    let (on, id) = (way == *ban, probe::id("pzWay", Some(if way { "ban" } else { "cut" })));
                    let (ink, bg) = if way { (pal::DANGER, pal::DANGER_BG) } else { (pal::H_INPUT, pal::INPUT_SOFT) };
                    let top = div().flex().items_center().gap(u(8.)).child(radio_in(on, false, ink));
                    let top = top.child(div().font_weight(FontWeight::BOLD).child(word));
                    let b = div().flex().flex_col().gap(u(2.)).px(u(9.)).py(u(7.)).rounded(u(8.)).border_1().cursor_pointer();
                    let b = if on { b.border_color(hex(ink)).bg(hex(bg)) } else { b.border_color(hex(pal::LINE)) };
                    let b = b.child(top).child(small(say).pl(u(WAY_GAP))).id(id.clone()).on_click(cx.listener(move |me, _, _, cx| {
                        if let Some(Pop { ask: Ask::Stop(_, ban), .. }) = &mut me.fleet.pop {
                            *ban = way;
                        }
                        cx.notify();
                    }));
                    r = r.child(b, Some(id));
                    if way && (i + 1 == n || a.note.is_some()) {
                        let note = a.note.clone().map(|t| small(&t).text_color(hex(pal::WARN_INK)));
                        r = r.children(note.map(|d| (d, None)));
                    }
                }
                r.done()
            }
            Ask::Update(one) => {
                let a = pz::update_ask(&self.fleet.d, &self.fleet.list(one.as_deref()), one.is_none());
                let part = |t: String, pcs: Vec<String>, say: &str, old: bool| {
                    let t = div().flex_none().w(u(112.)).child(t).when(!old, |d| d.font_weight(FontWeight::BOLD));
                    let pcs = div().flex().flex_wrap().gap_x(u(12.)).children(pcs.into_iter().map(|p| div().flex_none().child(p)));
                    let b = div().flex_1().min_w_0().flex().flex_col().gap(u(2.)).child(pcs);
                    let b = b.children((!say.is_empty()).then(|| small(say)));
                    div().flex().gap(u(12.)).when(old, |d| d.text_color(hex(pal::MUTED))).child(t).child(b)
                };
                let left = a.left.len();
                let d = d.child(title(a.title)).children(a.parts.into_iter().map(|(t, pcs, say)| part(t, pcs, say, false)));
                d.children((left > 0).then(|| part(format!("外れる {left} 台"), a.left, "", true)))
            }
        };
        let st = p.reason.as_ref()?;
        let on = st.read(cx).focus_handle(cx).is_focused(window);
        let reason = Row::new(div()).child(edit_field(st, 32., 13., on, false), Some("pzReason".into())).done();
        let (go, red) = self.fl_go(&p.ask);
        let yes = match (self.saving, red) {
            (true, _) => primary_btn_off("送っています…"),
            (_, true) => danger_btn(go),
            _ => primary_btn(go),
        };
        let yes = yes.h(u(32.)).id("pzYes").cursor_pointer().on_click(cx.listener(|me, _, _, cx| me.fl_yes(cx)));
        let no = ghost_btn("やめる").h(u(32.)).id("pzNo").cursor_pointer().on_click(cx.listener(|me, _, _, cx| {
            me.fleet.pop = None;
            cx.notify();
        }));
        let foot = Row::new(div().flex().justify_end().gap(u(8.)).mt(u(4.)));
        let foot = foot.child(no, Some("pzNo".into())).child(yes, Some("pzYes".into())).done();
        let d = d.child(reason).child(foot).on_mouse_down_out(cx.listener(|me, _, _, cx| {
            me.fleet.pop = None;
            cx.notify();
        }));
        Some(drop_from(p.at, d, 3))
    }

    // ---- 使用の履歴 ----

    /// 表（見出しは留め、見える行だけを描く）。終わりに「さらに表示」。
    fn fl_uses(&self, window: &Window, cx: &mut Cx) -> Div {
        let f = &self.fleet;
        let (list, more) = (pz::uses(&f.uses), f.uses["more"] == true);
        let cell = |i: usize| {
            let d = div().flex().items_center().gap(u(6.)).px(u(12.)).overflow_hidden();
            let d = d.w(u(USES[i].1)).flex_grow(1.).flex_shrink_0();
            d.when(i == 2, |d| d.justify_end())
        };
        let who = match &f.only {
            Some(k) => {
                let t = div().px(u(10.)).py(u(3.)).rounded(u(12.)).bg(hex(pal::INPUT_SOFT)).font_weight(FontWeight::BOLD);
                let t = t.child(format!("{} の履歴だけ", pz::only(&f.uses, k)));
                let b = ghost_btn("すべての PC に戻す").h(u(26.)).id("pzAll").cursor_pointer();
                let b = b.on_click(cx.listener(|me, _, _, cx| me.fl_view(true, None, cx)));
                Row::new(div()).child(t, None).child(b, Some("pzAll".into())).done()
            }
            None => div().text_color(hex(pal::MUTED)).child("すべての PC の使い始め（新しい順）"),
        };
        let who = who.flex().flex_none().items_center().gap(u(8.)).h(u(28.)).mb(u(6.)).text_size(u(fs::SM));
        let head = div()
            .flex()
            .flex_none()
            .h(u(HEAD))
            .bg(hex(pal::SURFACE_4))
            .border_b_1()
            .border_color(hex(pal::LINE))
            .rounded_t(u(9.))
            .pr(u(BAR));
        let head = head.text_size(u(fs::SM)).font_weight(FontWeight::BOLD).text_color(hex(0x4b5f72));
        let head = head.children(USES.iter().enumerate().map(|(i, (t, _))| cell(i).child(*t)));
        let b = div().flex().flex_col().min_h_0().rounded(u(10.)).border_1().border_color(hex(pal::LINE)).bg(hex(pal::SURFACE)).child(head);
        let d = div().flex().flex_col().min_h_0().child(who);
        if list.is_empty() {
            let t = div().flex().justify_center().py(u(36.)).text_color(hex(pal::MUTED));
            return d.child(b.child(t.child("まだ使用の履歴がありません（版 3.3.0 から記録します）。")));
        }
        let z = crate::theme::zoom();
        let high = f.roll.bounds().size.height.as_f32().max(window.viewport_size().height.as_f32() * 0.5) / z;
        let from = ((-f.roll.offset().y.as_f32() / z / USE_ROW).floor().max(0.) as usize).min(list.len());
        let to = (from + (high / USE_ROW).ceil() as usize + 1).min(list.len());
        let rows = list[from..to].iter().map(|x| {
            // 同じ日の 2 行目からは日付を出さず、日の区切りの線を濃くする
            let d = div().flex().flex_none().h(u(USE_ROW)).mr(u(-BAR)).pr(u(BAR)).text_size(u(13.)).border_t_1();
            let d = d.border_color(hex(if x.same { pal::LINE_SOFT } else { pal::LINE }));
            let end = match &x.to {
                Some(t) => div().child(format!("{}〜{t}", x.from)),
                None => div().flex().items_center().gap(u(4.)).child(format!("{}〜", x.from)).child(chip("● 使用中", Tone::Ok)),
            };
            let role = if x.role.is_empty() { div().text_color(hex(pal::MUTED)).child("-") } else { role_chip(&x.role) };
            let was = x.was.as_ref().map(|t| chip(&format!("{t} から更新"), Tone::Info));
            d.child(cell(0).children((!x.same).then(|| div().font_weight(FontWeight::BOLD).child(x.day.clone()))))
                .child(cell(1).child(end))
                .child(cell(2).child(x.long.clone()))
                .child(cell(3).child(line(x.pc.clone()).font_weight(FontWeight::BOLD)))
                .child(cell(4).child(line(x.login.clone()).font_family(MONO)))
                .child(cell(5).child(role))
                .child(cell(6).child(div().font_weight(FontWeight::BOLD).child(x.version.clone())).children(was))
        });
        let gap = |n: usize| div().flex_none().h(u(n as f32 * USE_ROW));
        let more = more.then(|| {
            let b = ghost_btn("さらに表示").id("pzMore").cursor_pointer().on_click(cx.listener(|me, _, _, cx| {
                me.fleet.limit += MORE;
                me.fl_load(cx);
            }));
            Row::new(div().flex().justify_center().py(u(8.))).child(b, Some("pzMore".into())).done()
        });
        let tall = list.len() as f32 * USE_ROW + if more.is_some() { 46. } else { 0. };
        let body = div().child(gap(from)).children(rows).child(gap(list.len() - to)).children(more);
        d.child(b.h(u(HEAD + 2. + tall)).child(rolled("pz-uses", &f.roll, body, pal::SURFACE).flex_1().rounded_b(u(9.))))
    }

    /// 保存期間（残す日数と、古い記録の整理）。
    fn fl_days(&self, window: &Window, cx: &mut Cx) -> Div {
        let d = &self.fleet.uses;
        let days = d["historyDays"].as_u64().unwrap_or(0);
        let card = div().flex().flex_col().flex_none().gap(u(6.)).mt(u(10.)).px(u(14.)).py(u(10.)).rounded(u(10.)).border_1();
        let card = card.border_color(hex(pal::LINE)).bg(hex(pal::SURFACE));
        let note = |t: String| div().text_size(u(fs::SM)).line_height(u(19.)).text_color(hex(pal::MUTED)).child(t);
        let head = div().flex_none().font_weight(FontWeight::BOLD).child("保存期間");
        let top = div().flex().items_center().gap(u(8.));
        let hint = note(format!("使用の履歴は {days} 日残します。古い分は、各 PC が使い始めるときに自動で消えます。使わなくなった PC の分は「古い記録を今すぐ整理」で消せます。"));
        let Some(st) = &self.fleet.days else {
            let who = note("残す日数を変える・整理するのは、メンテナンス者以上です。".into());
            return card.child(top.child(head)).child(hint).child(who);
        };
        let on = st.read(cx).focus_handle(cx).is_focused(window);
        let save =
            if self.saving || st.read(cx).value() == days.to_string().as_str() { ghost_btn("保存") } else { primary_btn("保存") }
                .id("pzDaysSave")
                .cursor_pointer();
        let save = save.on_click(cx.listener(|me, _, _, cx| me.fl_keep(cx)));
        let prune = ghost_btn("古い記録を今すぐ整理…").text_color(hex(pal::DANGER)).id("pzPrune").cursor_pointer();
        let prune = prune.on_click(cx.listener(move |me, _, _, cx| {
            if !me.saving {
                me.fleet.said = None;
                let words = format!("{days} 日より古い使用の履歴を、すべての PC の分まとめて消します。元に戻せません。");
                me.sure("古い記録を整理しますか", words, "整理する", Sure::Prune, cx);
            }
        }));
        let low = |v: &Value, n: u64| v.as_u64().unwrap_or(n);
        let (lo, hi) = (low(&d["range"][0], 30), low(&d["range"][1], 3650));
        let say = div().flex_none().text_size(u(13.)).text_color(hex(pal::RO_INK));
        let top = Row::new(top)
            .child(head.mr(u(10.)), None)
            .child(say.child("残す日数"), None)
            .child(edit_field(st, 30., 13., on, false).w(u(84.)), Some("pzDays".into()))
            .child(div().flex_none().text_size(u(13.)).text_color(hex(pal::RO_INK)).child("日"), None)
            .child(save, Some("pzDaysSave".into()))
            .child(div().flex_none().text_size(u(fs::SM)).text_color(hex(pal::MUTED)).child(format!("{lo}〜{hi} 日")), None)
            .child(div().flex_1(), None)
            .child(prune, Some("pzPrune".into()));
        card.child(top.done()).child(hint)
    }

    /// 頁の字（Web の頁の字と比べる）。
    pub(super) fn fl_shown(&self, cx: &gpui::App) -> Value {
        let f = &self.fleet;
        let said = f.said.as_ref().map(|s| s.1.clone());
        if f.hist {
            let d = &f.uses;
            let rows: Vec<_> = pz::uses(d)
                .into_iter()
                .map(|x| json!([x.day, x.same, x.from, x.to, x.long, x.pc, x.login, x.role, x.version, x.was]))
                .collect();
            let only = f.only.as_ref().map(|k| pz::only(d, k));
            let days = f.days.as_ref().map(|s| s.read(cx).value().to_string());
            return json!({"hist": true, "only": only, "rows": rows, "more": d["more"] == true, "days": days, "keep": d["historyDays"], "said": said});
        }
        let d = &f.d;
        if d.is_null() {
            return json!({"hist": false, "err": f.err});
        }
        let sort = f.sort();
        let heads: Vec<_> = pz::COLS
            .iter()
            .enumerate()
            .map(|(i, c)| json!([c.label, (i == sort.at).then_some(if sort.down { "▼" } else { "▲" })]))
            .collect();
        let rows = pz::lines(d, f.filter, sort, chrono::Local::now().naive_local()).into_iter().map(|l| {
            let allow = match &l.allow {
                Allow::Always(why) => json!(["いつも許可", false, why]),
                Allow::Switch { word, can, why, .. } => json!([word, can, why]),
            };
            json!([l.pc, l.me, l.banned, l.login, l.role, allow, l.last, l.version, l.ver.1, l.ver.2, l.count, l.time, l.forget])
        });
        let rows: Vec<_> = rows.collect();
        let n = pz::goers(d).len();
        let cards: Vec<_> = pz::cards(d).into_iter().map(|(k, n, why)| json!([k.say().1, n, why, k == f.filter])).collect();
        let (place, dir) = pz::place(d);
        let pop = f.pop.as_ref().map(|p| {
            let go = self.fl_go(&p.ask).0;
            match &p.ask {
                Ask::Stop(k, ban) => {
                    let a = pz::stop_ask(f.item(k).unwrap_or(&Value::Null));
                    let ways: Vec<_> = a.ways.iter().map(|w| json!([w.1, w.2, w.0 == *ban])).collect();
                    json!({"title": a.title, "ways": ways, "note": a.note, "go": go})
                }
                Ask::Update(one) => {
                    let a = pz::update_ask(d, &f.list(one.as_deref()), one.is_none());
                    let parts: Vec<_> = a.parts.iter().map(|x| json!([x.0, x.1, x.2])).collect();
                    json!({"title": a.title, "parts": parts, "left": a.left, "go": go})
                }
            }
        });
        let empty = rows.is_empty().then(|| pz::empty(f.filter));
        let go = (n > 0 && pz::cards(d)[3].1 > 0).then(|| format!("↻ {n} 台を更新させる…"));
        json!({"hist": false, "place": [place, dir, d["readable"] == true], "cards": cards, "go": go, "latest": pz::latest(d),
            "heads": heads, "rows": rows, "empty": empty, "pop": pop, "said": said})
    }
}

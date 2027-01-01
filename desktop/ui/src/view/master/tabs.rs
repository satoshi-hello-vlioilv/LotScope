//! マスタ管理の「アクセス権限」の「見出しのタブ」: 区分ごとの表・人ごとの例外・保存の段。決まりは `model::tabaccess`。

use super::sources::{said_box, Mood, Said};
use super::*;
use crate::model::menu::Menu;
use crate::model::tabaccess::{self as ta, Line, Look, Put, Rules};
use crate::widgets::{checkbox_in, dashed, drop_right, ghost_btn, primary_btn, primary_btn_off};
use gpui::MouseDownEvent;
use gpui_component::scroll::Scrollbar;

/// 表の段の高さ・見出しの高さ・送り棒の幅。
const ROW: f32 = 32.;
const HEAD: f32 = 46.;
const ROLL: f32 = 10.;
/// 表のいちばん広い幅（広い画面でも、名前と升の間が空きすぎない）。
const WIDE: f32 = 1240.;
// 文の切れ目で 2 行に分ける（1 つに続けると、窓の幅で語の途中から折れる）
const NOTE: [&str; 2] = [
    "出さないタブは、その人の見出しから外れ、一覧・集計・ダッシュボードのパネルでも読めません。",
    "人ごとの例外は、区分の決まりより先に効きます。あとから足したデータ元は、決めるまで全員に出ます。",
];

#[derive(Default)]
pub(super) struct Tabs {
    data: Option<Value>,
    err: Option<String>,
    /// 画面の覚え（畳んだグループ）
    ui: Value,
    /// 直している決まりと、読んだときの決まり
    now: Rules,
    was: Rules,
    only: bool,
    person: Option<i64>,
    /// 開いているメニュー（タブ・人の行。None は「＋ 例外」）と、キーで選んでいる項目・いまの押下で閉じたメニュー
    menu: Option<(String, Option<i64>)>,
    hot: Option<usize>,
    shut: Option<(String, Option<i64>)>,
    said: Option<Said>,
    /// 置き場の様子で見た版（ほかの PC の変更に気づく）
    rev: Option<Value>,
    roll: ScrollHandle,
}

impl Tabs {
    pub(super) fn dirty(&self) -> bool {
        self.now != self.was
    }

    /// 直した所を捨てる。
    pub(super) fn reset(&mut self) {
        (self.now, self.menu) = (self.was.clone(), None);
    }

    /// 頁を離れる（絞りと知らせも消す）。
    pub(super) fn close(&mut self) {
        self.reset();
        (self.said, self.person, self.only) = (None, None, false);
    }

    pub(super) fn say(&mut self, mood: Mood, words: impl Into<String>) {
        self.said = Some((mood, words.into()));
    }

    fn folded(&self) -> Vec<String> {
        let v = crate::model::tabs::memo(&self.ui, ta::FOLD);
        v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).collect()
    }

    fn fold(&mut self, g: &str, cx: &mut gpui::App) {
        let mut all = self.folded();
        match all.iter().position(|x| x == g) {
            Some(i) => drop(all.remove(i)),
            None => all.push(g.into()),
        }
        crate::memo::set(cx, &mut self.ui, ta::FOLD, &json!(all));
    }
}

impl Master {
    fn ta_can(&self) -> bool {
        self.ta.data.as_ref().is_some_and(|d| d["canEdit"] == true) && !self.down()
    }

    fn ta_access(&self) -> &[Value] {
        self.rows.get(&Tab::Access).map_or(&[], Vec::as_slice)
    }

    fn ta_look(&self) -> Look<'_> {
        Look { find: &self.find, only: self.ta.only, person: self.ta.person }
    }

    /// 決まりを読む（人の行は、アクセス権限の表と一緒に読む）。
    pub(super) fn ta_load(&mut self, cx: &mut Cx) {
        let a = api(cx);
        let (rules, ui) = (a.get(cx, "/api/masters/tabaccess", String::new()), api(cx).get(cx, "/api/ui-state", String::new()));
        cx.spawn(async move |this, cx| {
            let (rules, ui) = (rules.await, ui.await);
            let _ = this.update(cx, |me, cx| {
                if let Ok(ui) = ui {
                    me.ta.ui = ui;
                    crate::memo::catch_up(cx, &mut me.ta.ui);
                }
                match rules {
                    Ok(d) => {
                        // 直している途中の下書きは消さない（保存するときに、読んだ版を確かめる）
                        if !me.ta.dirty() {
                            me.ta.was = ta::rules(&d);
                            me.ta.now = me.ta.was.clone();
                            me.ta.data = Some(d);
                        }
                        me.ta.err = None;
                    }
                    Err(e) => me.ta.err = Some(format!("見出しのタブの決まりを読めませんでした: {e}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// ほかの PC が決まりを変えた: 直していなければ読み直し、直している途中なら知らせるだけ（下書きを消さない）。
    pub(super) fn ta_placed(&mut self, cx: &mut Cx) {
        let now = self.place["masters"]["tab_access"]["revision"].clone();
        let same = self.ta.rev.replace(now.clone()).is_none_or(|r| r == now);
        if same || self.saving || !self.by_tabs() || self.ta.data.as_ref().is_none_or(|d| d["revision"] == now) {
            return;
        }
        if self.ta.dirty() {
            self.ta.say(
                Mood::Wait,
                "この間に、ほかの PC がタブの決まりを変えました。このまま保存すると断られます（「元に戻す」で、新しい決まりを読みます）。",
            );
        } else {
            self.ta_load(cx);
        }
    }

    pub(super) fn ta_save(&mut self, go: Option<Go>, cx: &mut Cx) {
        let Some(d) = self.ta.data.as_ref().filter(|_| !self.saving && self.ta_can() && self.ta.dirty()) else { return };
        let to = ("PUT", "/api/masters/tabaccess".to_string(), String::new(), ta::body(d, &self.ta.now));
        self.ta.said = None;
        let then = move |me: &mut Self, got: Value, cx: &mut Cx| {
            if let Some(e) = got["error"].as_str().filter(|e| !e.is_empty()) {
                if got["kind"] == "conflict" {
                    me.ta.reset();
                    me.ta.say(Mood::Bad, "開いたあとに、ほかの PC がタブの決まりを変えました。読み直したので、もう一度直してください。");
                    me.ta_load(cx);
                } else {
                    me.ta.say(Mood::Bad, format!("✕ {e}"));
                }
                return me.unsaved(cx);
            }
            me.ta.was = me.ta.now.clone();
            let words = "✓ 見出しのタブの決まりを保存しました。全員の PC で、次にマスタ管理を閉じたとき・開き直したときから効きます。";
            me.ta.say(Mood::Ok, words);
            me.ta_load(cx);
            cx.emit(Ev::Changed);
            if let Some(go) = go {
                me.go(go, cx);
            }
        };
        self.push(to, "保存", then, cx);
    }

    /// 人ごとの例外を、その人の行へ置く（押したときにすぐ）。
    fn ta_put(&mut self, put: Put, _: &mut Window, cx: &mut Cx) {
        self.ta.menu = None;
        let (Some(d), Some(row)) = (&self.ta.data, self.ta_access().iter().find(|r| r["id"] == put.id)) else { return };
        if self.saving || !self.ta_can() {
            return;
        }
        let said = ta::put_said(d, row, &put);
        let to = ("PUT", format!("/api/masters/access/{}", put.id), String::new(), ta::put_body(row, &put));
        self.ta.said = None;
        let then = move |me: &mut Self, got: Value, cx: &mut Cx| {
            match got["error"].as_str().filter(|e| !e.is_empty()) {
                Some(e) => me.ta.say(Mood::Bad, format!("✕ {e}")),
                None => {
                    me.ta.say(Mood::Ok, said);
                    cx.emit(Ev::Changed);
                }
            }
            me.edit = None;
            me.reload(cx);
        };
        self.push(to, "保存", then, cx);
    }

    fn ta_menu(&self) -> Option<Menu<Put>> {
        let (key, id) = self.ta.menu.as_ref()?;
        ta::menu(self.ta_access(), key, *id)
    }

    /// 見出しのタブの頁で使うキー。true なら、ここで済んだ。
    pub(super) fn ta_key(&mut self, k: &str, free: bool, window: &mut Window, cx: &mut Cx) -> bool {
        if let Some(m) = self.ta_menu() {
            let (acts, hot) = (m.acts(), self.ta.hot);
            let n = acts.len().max(1);
            match k {
                "escape" => self.ta.menu = None,
                "down" => self.ta.hot = Some(hot.map_or(0, |h| (h + 1) % n)),
                "up" => self.ta.hot = Some(hot.map_or(n - 1, |h| (h + n - 1) % n)),
                "enter" | "space" => {
                    if let Some(a) = hot.and_then(|h| acts.into_iter().nth(h)) {
                        self.ta_put(a, window, cx);
                    }
                }
                _ => {}
            }
            return true;
        }
        // 人ごとの表のためのキー（行を送る・消す）は、ここでは効かせない
        free && matches!(k, "up" | "down" | "delete" | "enter")
    }

    // ---- 描く ----

    /// 道具の段の、検索の欄より右。
    pub(super) fn ta_tools(&self, r: Row, cx: &mut Cx) -> Div {
        let on = self.ta.only;
        let b = div().id("taOnly").flex().flex_none().items_center().gap(u(6.)).h(u(30.)).px(u(4.)).cursor_pointer();
        let b = b.text_size(u(13.)).text_color(hex(pal::RO_INK)).child(checkbox_in(on, false, false, pal::H_INPUT, 15.));
        let b = b.child("出さない・例外のある物だけ").on_click(cx.listener(|me, _, _, cx| {
            me.ta.only = !me.ta.only;
            cx.notify();
        }));
        let sums = self.ta.data.as_ref().map(|d| {
            let (tabs, off, ex) = ta::sums(d, &self.ta.now, self.ta_access());
            let seen = ta::seen(&ta::lines(d, &self.ta.now, self.ta_access(), &self.ta_look(), &[]));
            let tabs = if seen == tabs { format!("タブ {tabs} 個") } else { format!("タブ {tabs} 個のうち {seen} 個") };
            format!("{tabs}・出さない {off} か所・例外 {ex}")
        });
        let sums = div().flex_none().text_size(u(13.)).text_color(hex(pal::MUTED)).child(sums.unwrap_or_default());
        r.child(b, Some("taOnly".into())).child(div().flex_1(), None).child(sums, None).done()
    }

    pub(super) fn ta_page(&self, w: f32, window: &mut Window, cx: &mut Cx) -> Div {
        let page = div().flex().flex_col().flex_1().min_h_0().gap(u(10.)).px(u(18.)).pt(u(12.)).pb(u(14.));
        let Some(d) = &self.ta.data else {
            let t = self.ta.err.clone().unwrap_or_else(|| "見出しのタブの決まりを読んでいます…".into());
            return page.child(div().p(u(10.)).text_color(hex(pal::MUTED)).child(t));
        };
        let w = (w - 36.).min(WIDE);
        let roles = ta::roles(d);
        // 名前・区分（開発者を含む）・例外の幅
        let (name, role) = if w < 1100. { (230., 108.) } else { (300., 132.) };
        let ws = [name, role, w - 2. - name - role * (roles.len() + 1) as f32 - ROLL];
        let rows = ta::lines(d, &self.ta.now, self.ta_access(), &self.ta_look(), &self.ta.folded());
        let can = self.ta_can() && !self.saving;
        let mut body = Row::new(div().flex().flex_col());
        for (i, l) in rows.iter().enumerate() {
            // いちばん下の段の線は引かない（面の枠と重なり、角の丸みからはみ出す）
            let ruled = i + 1 < rows.len();
            body = body.child(self.ta_line((l, ruled), &roles, ws, can, window, cx), None);
        }
        let none = rows.is_empty().then(|| div().px(u(14.)).py(u(28.)).text_color(hex(pal::MUTED)).child(ta::empty(&self.ta_look())));
        let list = div().id("ta-list").flex().flex_col().min_h_0().overflow_y_scroll().track_scroll(&self.ta.roll);
        let bar = crate::view::calctable::skin(Scrollbar::vertical(&self.ta.roll).id("ta-roll"), pal::SURFACE);
        let bar = div().absolute().top(u(HEAD)).bottom_0().right_0().w(u(ROLL)).child(bar);
        let card = div().relative().flex().flex_col().min_h_0().w(u(w)).rounded(u(10.)).border_1().border_color(hex(pal::LINE));
        let card = card.bg(hex(pal::SURFACE)).child(heads(&roles, ws)).child(list.child(body.done()).children(none)).child(bar);
        page.child(self.ta_people(w, cx)).child(card).child(self.ta_foot(d, w, cx))
    }

    /// 「人」の段: 登録した人を区分と例外の数で並べる。押すと、その人の例外のあるタブだけに絞る。
    fn ta_people(&self, w: f32, cx: &mut Cx) -> Div {
        let all = ta::people(self.ta_access());
        let d = div().flex().flex_none().flex_wrap().items_center().gap(u(6.)).w(u(w)).text_size(u(13.)).text_color(hex(pal::MUTED));
        let mut r = Row::new(d).child(div().mr(u(2.)).font_weight(FontWeight::BOLD).text_color(hex(pal::INK)).child("人で絞る"), None);
        if all.is_empty() {
            let b = ghost_btn("人ごとの表で足す ›").h(u(26.)).id("taPeople").cursor_pointer();
            let b = b.on_click(cx.listener(|me, _, _, cx| me.set_tabs(false, cx)));
            return r.child("例外にできる人がまだいません", None).child(b, Some("taPeople".into())).done();
        }
        for (id, who, role, n) in all {
            let on = self.ta.person == Some(id);
            let key = probe::id("tp", Some(&id.to_string()));
            let b = div().id(key.clone()).flex().flex_none().items_center().gap(u(5.)).h(u(26.)).px(u(10.)).rounded(u(13.)).border_1();
            let b = if on {
                b.border_color(hex(pal::H_INPUT)).bg(hex(pal::INPUT_SOFT)).text_color(hex(pal::H_INPUT)).font_weight(FontWeight::BOLD)
            } else {
                b.border_color(hex(pal::LINE)).bg(hex(pal::SURFACE)).text_color(hex(pal::INK)).hover(|s| s.border_color(hex(pal::H_INPUT)))
            };
            let small = div().text_size(u(fs::SM)).font_weight(FontWeight::NORMAL).text_color(hex(pal::MUTED)).child(role.clone());
            let num = (n > 0).then(|| {
                let d =
                    div().px(u(6.)).rounded(u(9.)).bg(hex(if on { pal::SURFACE } else { pal::INPUT_SOFT })).text_color(hex(pal::H_INPUT));
                d.text_size(u(fs::SM)).child(format!("例外 {n}"))
            });
            let why = if on {
                "もう一度押すと、全部のタブに戻します"
            } else {
                "この人の例外のあるタブだけを出します"
            };
            let b = tip(b.cursor_pointer().child(who.clone()).child(small).children(num), format!("{who}（{role}）: {why}"));
            let b = b.on_click(cx.listener(move |me, _, _, cx| {
                me.ta.person = (me.ta.person != Some(id)).then_some(id);
                cx.notify();
            }));
            r = r.child(b, Some(key));
        }
        r.done()
    }

    fn ta_line(&self, (l, ruled): (&Line, bool), roles: &[String], ws: [f32; 3], can: bool, window: &mut Window, cx: &mut Cx) -> Div {
        let d = div().flex().flex_none().min_h(u(ROW)).when(ruled, |d| d.border_b_1()).border_color(hex(pal::LINE_SOFT));
        let cell = || div().flex().flex_none().items_center().justify_center().w(u(ws[1]));
        match l {
            Line::Group { name, keys, shut, cells } => {
                let id = probe::id("tf", Some(name));
                let g = name.clone();
                let turn =
                    div().flex_none().w(u(16.)).text_size(u(11.)).text_color(hex(pal::MUTED)).child(if *shut { "▶" } else { "▼" });
                let n = div().font_weight(FontWeight::NORMAL).text_color(hex(pal::MUTED)).child(keys.len().to_string());
                let b = div().id(id.clone()).flex().items_center().gap(u(5.)).w(u(ws[0])).h_full().px(u(10.)).cursor_pointer();
                let b = b.font_weight(FontWeight::BOLD).child(turn).child(line(name.clone())).child(n);
                let b = b.on_click(cx.listener(move |me, _, _, cx| {
                    me.ta.fold(&g, cx);
                    cx.notify();
                }));
                let mut r = Row::new(d.bg(hex(pal::SURFACE_4))).child(b, Some(id)).child(cell(), None);
                for (x, role) in cells.iter().zip(roles) {
                    let id = probe::id("tg", Some(&format!("{name}|{role}")));
                    let b = div().flex().items_center().h(u(22.)).px(u(9.)).rounded(u(11.)).border_1().text_size(u(fs::SM));
                    let ink = if x.off > 0 { pal::DANGER } else { pal::MUTED };
                    let b = b.border_color(hex(pal::LINE)).bg(hex(pal::SURFACE)).text_color(hex(ink)).font_weight(FontWeight::BOLD);
                    let b = b.id(id.clone()).child(x.word());
                    let does = if x.off == x.all { "全部出す" } else { "全部出さない" };
                    let b = tip(b, format!("「{name}」の {} 個を、{role}に{does}", x.all));
                    let (keys, role) = (keys.clone(), role.clone());
                    let b = b.when(can, |b| {
                        b.cursor_pointer().hover(|s| s.border_color(hex(pal::H_INPUT))).on_click(cx.listener(move |me, _, _, cx| {
                            let roles = me.ta.data.as_ref().map(ta::roles).unwrap_or_default();
                            ta::flip_all(&mut me.ta.now, &roles, &keys, &role);
                            (me.ta.said, me.ta.menu) = (None, None);
                            cx.notify();
                        }))
                    });
                    r = r.child(cell().child(Row::new(div()).child(b, Some(id)).done()), None);
                }
                r.done()
            }
            Line::Tab { key, name, listed, off, ex } => {
                let t = div().flex().flex_none().items_center().gap(u(6.)).w(u(ws[0])).pl(u(31.)).pr(u(8.));
                let t = t.text_color(hex(if *listed { pal::INK } else { pal::MUTED })).child(line(name.clone()));
                // 見出しに出していないデータ元は、色だけでなく言葉でも分ける
                let t = t.when(!*listed, |t| t.child(div().flex_none().text_size(u(fs::XS)).child("見出しに無い")));
                let lock =
                    mark(true).bg(hex(0xe3e8ee)).border_color(hex(0xe3e8ee)).text_color(hex(0x4d5868)).id(probe::id("tl", Some(key)));
                let lock = tip(lock.child("✓"), "開発者はいつも全部のタブを見ます（決める人を締め出さない）");
                let mut r = Row::new(d.hover(|s| s.bg(hex(0xf6f9fd)))).child(t, None).child(cell().child(lock), None);
                for (off, role) in off.iter().zip(roles) {
                    r = r.child(cell().child(self.ta_cell(key, name, role, *off, can, cx)), None);
                }
                r.child(self.ta_exs((key, name), ex, (ws[2], can), window, cx), None).done()
            }
        }
    }

    /// 区分の決まりの升。読んだときから変えた升は、橙の輪と点で分かる。
    fn ta_cell(&self, key: &str, name: &str, role: &str, off: bool, can: bool, cx: &mut Cx) -> Div {
        let id = probe::id("tc", Some(&format!("{key}|{role}")));
        let new = off != ta::hidden(&self.ta.was, key, role);
        let b = mark(!off).id(id.clone()).child(if off { "✕" } else { "✓" });
        let b = match (off, can) {
            (true, _) => b.bg(hex(0xc0392b)).border_color(hex(0xc0392b)).text_color(hex(pal::ON_FILL)),
            _ => b.bg(hex(0xe3f4e9)).border_color(hex(0x8cc9a2)).text_color(hex(0x1d6b3a)),
        };
        let b = tip(
            b,
            format!(
                "{name}を{role}に{}",
                match (off, can) {
                    (true, true) => "出さない（押すと出す）",
                    (false, true) => "出す（押すと出さない）",
                    (true, false) => "出さない",
                    (false, false) => "出す",
                }
            ),
        );
        let (k, x) = (key.to_string(), role.to_string());
        let b = b.when(can, |b| {
            b.cursor_pointer().on_click(cx.listener(move |me, _, _, cx| {
                let roles = me.ta.data.as_ref().map(ta::roles).unwrap_or_default();
                let off = !ta::hidden(&me.ta.now, &k, &x);
                ta::flip(&mut me.ta.now, &roles, &k, &x, off);
                (me.ta.said, me.ta.menu) = (None, None);
                cx.notify();
            }))
        });
        let dot = new.then(|| {
            let d = div().absolute().top(u(-3.)).right(u(-3.)).size(u(9.)).rounded(u(5.)).border_1().border_color(hex(pal::SURFACE));
            d.bg(hex(pal::ACCENT))
        });
        Row::new(div().relative()).child(b, Some(id)).done().children(dot)
    }

    /// 人ごとの例外の札と「＋ 例外」。
    fn ta_exs(&self, (key, name): (&str, &str), ex: &[ta::Ex], (w, can): (f32, bool), window: &mut Window, cx: &mut Cx) -> Div {
        let d = div().flex().flex_wrap().items_center().gap(u(5.)).w(u(w)).flex_none().px(u(10.)).py(u(4.));
        let mut r = Row::new(d);
        let chips = ex.iter().map(|e| {
            let (bg, rim, ink) = if e.show { (0xdcf3e4, 0xa8dcb9, 0x1d6b3a) } else { (0xfde2e2, 0xf3b4b4, 0x9b1c1c) };
            let b = div().flex().items_center().h(u(22.)).px(u(9.)).rounded(u(11.)).border_1().border_color(hex(rim)).bg(hex(bg));
            let b = b.text_size(u(fs::SM)).text_color(hex(ink)).child(format!("{}{}", if e.show { "＋" } else { "−" }, e.who));
            let does = if e.show { "出す" } else { "出さない" };
            (Some(e.id), b, format!("{} だけ、区分（{}）の決まりと違って{does}。押して替える・外す", e.who, e.role))
        });
        // 例外にできる人がいないうちは出さない（「人で絞る」の段に、足す所への道を出す）
        let add = (can && !ta::people(self.ta_access()).is_empty()).then(|| {
            let b = dashed("＋ 例外", true).h(u(22.)).text_size(u(fs::SM));
            (None, b, format!("{name}を、ある人だけ出す・出さない"))
        });
        for (who, b, words) in chips.chain(add) {
            let at = (key.to_string(), who);
            let id = probe::id("tx", Some(&format!("{key}|{}", who.map_or("+".into(), |i| i.to_string()))));
            let open = self.ta.menu.as_ref() == Some(&at);
            let b = b.id(id.clone()).when(can, |b| {
                let at = at.clone();
                b.cursor_pointer().on_click(cx.listener(move |me, _, _, cx| {
                    me.ta.menu = (me.ta.shut.take().as_ref() != Some(&at)).then(|| at.clone());
                    me.ta.hot = None;
                    cx.notify();
                }))
            });
            let b = if open { b } else { tip(b, words) };
            let b = Row::new(div()).child(b, Some(id)).done();
            let pop = if open { self.ta_pop(window, cx) } else { None };
            r = r.child(div().relative().child(b).children(pop.map(|p| div().absolute().right_0().bottom_0().child(p))), None);
        }
        r.done()
    }

    fn ta_pop(&self, window: &Window, cx: &mut Cx) -> Option<AnyElement> {
        let m = self.ta_menu()?;
        let high = window.viewport_size().height.as_f32() / crate::theme::zoom() * 0.5;
        let body = crate::view::menu::rows(&m, self.ta.hot, |me: &mut Self, a, w, cx| me.ta_put(a, w, cx), cx);
        let body = body.id("ta-menu").occlude().max_h(u(high)).overflow_y_scroll();
        let body = body.on_mouse_down_out(cx.listener(|me, _: &MouseDownEvent, _, cx| {
            me.ta.shut = me.ta.menu.take();
            cx.notify();
        }));
        Some(drop_right(22., body, 4))
    }

    /// 表の下の 1 段: 決まりの説明（済んだら、その知らせ）と保存。
    fn ta_foot(&self, d: &Value, w: f32, cx: &mut Cx) -> Div {
        let say = |t: String| div().text_size(u(13.)).text_color(hex(pal::MUTED)).child(t);
        // 知らせは説明の代わりに出す（上に差し込むと、見ていた段がずれる）
        let left = match &self.ta.said {
            Some(s) => div().flex().child(said_box(s)),
            None => div().text_size(u(fs::SM)).line_height(u(18.)).text_color(hex(pal::MUTED)).children(NOTE.map(|t| div().child(t))),
        };
        let mut r = Row::new(div().flex().flex_none().items_center().gap(u(8.)).w(u(w)).min_h(u(36.)));
        r = r.child(left.flex_1().min_w_0().mr(u(8.)), None);
        if !self.can_write() {
            r = r.child(say(m::read_only_why(&self.me)), None);
        } else {
            let n = ta::changes(&self.ta.now, &self.ta.was, &ta::roles(d));
            if n > 0 {
                let t =
                    div().flex().items_center().gap(u(6.)).text_size(u(13.)).font_weight(FontWeight::BOLD).text_color(hex(pal::AMBER_INK));
                let dot = div().size(u(9.)).rounded(u(5.)).bg(hex(pal::ACCENT));
                r = r.child(t.child(dot).child(format!("保存していない変更 {n} か所")), None);
                let b = ghost_btn("元に戻す").id("taUndo").cursor_pointer().on_click(cx.listener(|me, _, _, cx| {
                    me.ta.reset();
                    me.ta.said = None;
                    me.ta_load(cx);
                    cx.notify();
                }));
                r = r.child(tip(b, "変えた升を、開いたときの決まりに戻します"), Some("taUndo".into()));
            }
            let (down, busy) = (self.down(), self.saving);
            let b = if down || busy || n == 0 {
                let why = if down {
                    super::rows::DOWN
                } else if busy {
                    "保存しています"
                } else {
                    "変えた升はありません"
                };
                tip(primary_btn_off(if busy { "保存しています…" } else { "保存" }).h(u(34.)).id("taSave"), why)
            } else {
                let b = primary_btn("保存").h(u(34.)).id("taSave").cursor_pointer();
                tip(b.on_click(cx.listener(|me, _, _, cx| me.save(None, cx))), "区分の決まりを 1 回で置きます（Ctrl+Enter）")
            };
            r = r.child(b, Some("taSave".into()));
        }
        r.done()
    }

    pub(super) fn ta_shown(&self) -> Value {
        let Some(d) = self.ta.data.as_ref().filter(|_| self.by_tabs()) else { return Value::Null };
        let rows = ta::lines(d, &self.ta.now, self.ta_access(), &self.ta_look(), &self.ta.folded());
        let none = rows.is_empty().then(|| ta::empty(&self.ta_look()));
        let chip = |e: &ta::Ex| format!("{}{}", if e.show { "＋" } else { "−" }, e.who);
        let rows: Vec<_> = rows
            .iter()
            .map(|l| match l {
                Line::Group { name, keys, shut, cells } => {
                    json!({"group": name, "n": keys.len(), "shut": shut, "cells": cells.iter().map(|c| c.word()).collect::<Vec<_>>()})
                }
                Line::Tab { name, listed, off, ex, .. } => {
                    json!({"tab": name, "listed": listed, "off": off, "ex": ex.iter().map(chip).collect::<Vec<_>>()})
                }
            })
            .collect();
        let people: Vec<_> =
            ta::people(self.ta_access()).into_iter().map(|(id, who, role, n)| json!([who, role, n, self.ta.person == Some(id)])).collect();
        let (tabs, off, ex) = ta::sums(d, &self.ta.now, self.ta_access());
        let menu = self.ta_menu().map(|m| {
            let rows: Vec<_> = m.rows.iter().filter_map(super::sources::menu_words).collect();
            json!({"head": m.head, "rows": rows})
        });
        json!({"roles": ta::roles(d), "only": self.ta.only, "rows": rows, "none": none, "people": people, "sums": [tabs, off, ex],
            "dirty": self.ta.dirty(), "can": self.ta_can(), "menu": menu, "said": self.ta.said.as_ref().map(|s| &s.1)})
    }
}

/// ✓・✕ の升。
fn mark(on: bool) -> Div {
    let d = div().flex().flex_none().items_center().justify_center().size(u(24.)).rounded(u(6.)).border_1().text_size(u(14.));
    d.font_weight(FontWeight::EXTRA_BOLD).when(!on, |d| d.text_size(u(13.)))
}

fn heads(roles: &[String], ws: [f32; 3]) -> Div {
    let two = |a: String, b: &'static str| {
        let small = div().text_size(u(fs::XS)).font_weight(FontWeight::NORMAL).child(b);
        div().flex().flex_col().justify_center().line_height(u(16.)).child(div().child(a)).when(!b.is_empty(), |d| d.child(small))
    };
    let d = div().flex().flex_none().h(u(HEAD)).rounded_t(u(9.)).bg(hex(pal::SURFACE_3)).border_b_1().border_color(hex(pal::LINE));
    let d = d.text_size(u(fs::SM)).font_weight(FontWeight::BOLD).text_color(hex(0x4b5f72));
    let role = |t: String, b: &'static str| two(t, b).items_center().flex_none().w(u(ws[1]));
    let d = d.child(two("タブ".into(), "✓ 出す・✕ 出さない（押すと替わる）").flex_none().w(u(ws[0])).px(u(12.)));
    let d = d.child(role(ta::DEV.into(), "いつも全部")).children(roles.iter().map(|r| role(r.clone(), "")));
    d.child(two("人ごとの例外".into(), "＋ 出す・− 出さない（押すとすぐ効く）").flex_none().w(u(ws[2])).px(u(12.)))
}

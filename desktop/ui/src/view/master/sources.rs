//! マスタ管理の「データ元」: 一覧（グループの見出し・状態・見出しのタブ・結合）・引いて並べ替え・行のメニュー・そのほかの接続。

use super::*;
use crate::model::menu::{Menu, Row as MRow};
use crate::model::sources::{self as so, Act, Group, Join, Line, Other, To, Tone};
use crate::view::dnd::listen;
use crate::widgets::{edit_field, find_field, ghost_btn, ghost_off, icon, primary_btn, primary_btn_off, switch_in, Icon};
use gpui::{anchored, canvas, deferred, point, px, MouseButton, MouseDownEvent, Pixels, Point, SharedString};
use gpui_component::scroll::Scrollbar;
use std::cell::RefCell;
use std::rc::Rc;

const ROW: f32 = 38.;
const HEAD: f32 = 34.;
const ROLL: f32 = 10.;
/// 引き始めたとみなす動き。
const START: f32 = 4.;
const NEW_NOTE: &str = "⠿ を引いてデータ元を入れます（入れると見出しにこのグループのタブが出ます）";

/// 知らせの色。
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Mood {
    Ok,
    Bad,
    Wait,
}

pub(super) type Said = (Mood, String);

/// 直す欄にしている行。
#[derive(Clone, PartialEq)]
pub enum Open {
    Row(String),
    /// 足す（入れるグループ）
    New(String),
    /// 結合した表を作る（元）
    View(String),
    Other(String),
}

/// 名前を打っているグループ（空は新しいグループ）と、決めた後に移す元。
struct Naming {
    from: String,
    st: Option<Entity<InputState>>,
    then: Option<String>,
}

/// そのほかの接続の欄。
struct OtherForm {
    st: Option<Entity<InputState>>,
    now: String,
    saved: String,
    said: Option<Said>,
}

/// 引いている行。
struct Lift {
    key: String,
    from: Point<Pixels>,
    at: Point<Pixels>,
    on: bool,
    to: Option<To>,
}

/// 行の置き場（引いた指が、どこの上にあるか）。
#[derive(Clone)]
enum Spot {
    /// 見出し・空のグループ: そのグループの最後へ
    Group(String),
    Row(String, String),
    /// 落とせない行
    Off,
}

type Spots = Rc<RefCell<Vec<(f32, f32)>>>;

/// 直前に移した元（帯の「元に戻す」）。
struct Last {
    key: String,
    to: String,
    from: To,
    views: Vec<String>,
}

#[derive(Default)]
pub(super) struct Src {
    pub(super) data: Option<Value>,
    err: Option<String>,
    /// 画面の覚え（畳んだグループ）
    ui: Value,
    pub(super) fresh: Vec<String>,
    pub(super) said: Option<Said>,
    last: Option<Last>,
    menu: Option<(String, Point<Pixels>)>,
    hot: Option<usize>,
    lift: Option<Lift>,
    naming: Option<Naming>,
    pub(super) open: Option<Open>,
    /// 確かめてから開く行
    next: Option<Open>,
    /// ほかの画面から開いたとき、一覧が届いたら開く行
    pub(super) aim: Option<Open>,
    other: Option<OtherForm>,
    /// データ元を直す欄
    pub(super) card: Option<Box<super::srcform::Card>>,
    /// 読み直した後で開き直す段
    pub(super) again: Option<crate::model::srcform::Sec>,
    /// 開いた欄が見える所まで送る
    pub(super) reveal: bool,
    /// キーで選んでいる行
    at: Option<String>,
    spots: Spots,
}

impl Src {
    fn list(&self) -> &[Value] {
        self.data.as_ref().map_or(&[], so::items)
    }

    fn shut(&self) -> Vec<String> {
        let t = self.ui["keys"][so::SHUT].as_str().unwrap_or("[]");
        serde_json::from_str(t).unwrap_or_default()
    }

    pub(super) fn dirty(&self) -> bool {
        self.other.as_ref().is_some_and(|o| o.now != o.saved) || self.card.as_ref().is_some_and(|c| c.f.dirty())
    }

    /// 保存していない欄の名前。
    pub(super) fn dirty_name(&self) -> String {
        match &self.card {
            Some(c) if c.f.is_new() => c.f.title().into(),
            Some(c) => format!("データ元「{}」の欄", c.f.title()),
            None => "そのほかの接続の欄".into(),
        }
    }

    /// 欄を閉じる（直した字は捨てる）。
    pub(super) fn close(&mut self) {
        (self.open, self.other, self.naming, self.menu, self.card) = (None, None, None, None, None);
    }
}

impl Master {
    pub(super) fn src_can(&self) -> bool {
        self.src.data.as_ref().is_some_and(|d| d["canEdit"] == true) && !self.down()
    }

    fn src_others_can(&self) -> bool {
        self.src.data.as_ref().is_some_and(|d| d["othersCanEdit"] == true) && !self.down()
    }

    pub(super) fn src_load(&mut self, cx: &mut Cx) {
        let (list, ui) = (api(cx).get(cx, "/api/sources", String::new()), api(cx).get(cx, "/api/ui-state", String::new()));
        cx.spawn(async move |this, cx| {
            let (list, ui) = (list.await, ui.await);
            let _ = this.update(cx, |me, cx| {
                if let Ok(ui) = ui {
                    me.src.ui = ui;
                    crate::memo::catch_up(cx, &mut me.src.ui);
                }
                match list {
                    Ok(d) => (me.src.data, me.src.err) = (Some(d), None),
                    Err(e) => me.src.err = Some(format!("データ元を読めませんでした: {e}")),
                }
                let there = |me: &Self, o: &Open| match o {
                    Open::Row(k) => so::by_key(me.src.list(), k).is_some(),
                    Open::New(_) => me.src_can(),
                    _ => true,
                };
                let aim = me.src.aim.take().filter(|o| there(me, o));
                if aim.is_some() {
                    me.src.next = aim;
                    me.src_opened(cx);
                } else if me.src.open.as_ref().is_some_and(|o| matches!(o, Open::Row(_)) && !there(me, o)) {
                    me.src.close();
                } else if let Some(sec) = me.src.again.take() {
                    me.card_open(Some(sec), cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// 変えた後: 知らせを出し、読み直す。
    pub(super) fn src_done(&mut self, words: String, cx: &mut Cx) {
        self.src.said = (!words.is_empty()).then_some((Mood::Ok, words));
        self.src_again(cx);
    }

    fn src_again(&mut self, cx: &mut Cx) {
        self.reload(cx);
        cx.emit(Ev::Changed);
    }

    /// 断られた: 理由を出し、読み直す。
    fn src_bad(&mut self, got: &Value, cx: &mut Cx) -> bool {
        let Some(e) = got["error"].as_str() else { return false };
        let words = if got["kind"] == "conflict" {
            "開いたあとに、ほかの PC がこのデータ元を変えました。読み直しました。".to_string()
        } else {
            format!("✕ {e}")
        };
        self.src.said = Some((Mood::Bad, words));
        self.src.last = None;
        self.reload(cx);
        true
    }

    fn src_name(&self, key: &str) -> String {
        so::by_key(self.src.list(), key).and_then(|x| x["name"].as_str()).unwrap_or(key).to_string()
    }

    /// その場で変える（見出しのタブ・グループ）。行の版で送る。
    fn quick(&mut self, key: &str, mut change: Value, then: impl FnOnce(&mut Self, &mut Cx) + 'static, cx: &mut Cx) {
        let rev = so::by_key(self.src.list(), key).map(|x| x["rev"].clone()).filter(|r| !r.is_null());
        change["base_rev"] = rev.unwrap_or(json!(0));
        let to = ("POST", format!("/api/sources/{key}/quick"), String::new(), change);
        let then = move |me: &mut Self, got: Value, cx: &mut Cx| {
            if !me.src_bad(&got, cx) {
                then(me, cx);
            }
        };
        self.push(to, "保存", then, cx);
    }

    fn src_show(&mut self, key: &str, on: bool, cx: &mut Cx) {
        if self.saving {
            return;
        }
        let name = self.src_name(key);
        let words = if on {
            format!("✓ {name}を見出しのタブに出しました。")
        } else {
            format!("✓ {name}を見出しのタブから外しました（結合・ダッシュボードには使えます）。")
        };
        self.src.last = None;
        self.quick(key, json!({"画面": if on { "有" } else { "無" }}), |me, cx| me.src_done(words, cx), cx);
    }

    /// グループの全部を出す・出さない（1 つずつ、行の版で送る）。
    fn src_show_all(&mut self, g: String, on: bool, cx: &mut Cx) {
        let hit = |x: &&Value| x["group"].as_str().unwrap_or("") == g && so::can_hide(x) && (x["listed"] == true) != on;
        let keys: Vec<String> = self.src.list().iter().filter(hit).filter_map(|x| x["key"].as_str()).map(str::to_string).collect();
        if self.saving || keys.is_empty() {
            return;
        }
        let words =
            format!("✓ {}の {} 件を見出しのタブ{}。", so::group_name(&g), keys.len(), if on { "に出しました" } else { "から外しました" });
        self.src.last = None;
        self.src_show_next(keys, on, words, cx);
    }

    fn src_show_next(&mut self, mut keys: Vec<String>, on: bool, words: String, cx: &mut Cx) {
        if keys.is_empty() {
            return self.src_done(words, cx);
        }
        let k = keys.remove(0);
        let change = json!({"画面": if on { "有" } else { "無" }});
        self.quick(&k, change, move |me, cx| me.src_show_next(keys, on, words, cx), cx);
    }

    /// 動かす（グループが変わるなら先にグループを、それから並びを送る）。
    fn src_move(&mut self, key: String, to: To, undo: bool, cx: &mut Cx) {
        if self.saving {
            return;
        }
        self.src.at = Some(key.clone());
        let plan = match so::plan(self.src.list(), &key, &to) {
            Err(e) => {
                self.src.said = Some((Mood::Bad, e));
                return cx.notify();
            }
            Ok(None) => return,
            Ok(Some(p)) => p,
        };
        match plan.group.clone() {
            Some(g) => {
                let k = key.clone();
                self.quick(&k, json!({ "グループ": g }), move |me, cx| me.src_order(key, to, plan, undo, cx), cx);
            }
            None => self.src_order(key, to, plan, undo, cx),
        }
    }

    fn src_order(&mut self, key: String, to: To, plan: so::Plan, undo: bool, cx: &mut Cx) {
        let send = ("POST", "/api/sources/order".to_string(), String::new(), json!({"keys": plan.order}));
        let name = self.src_name(&key);
        let then = move |me: &mut Self, got: Value, cx: &mut Cx| {
            if me.src_bad(&got, cx) {
                return;
            }
            me.src.fresh.retain(|g| *g != to.group);
            let wher = so::group_name(&to.group);
            let words = if undo {
                format!("✓ {name}を元の置き場（{wher}）へ戻しました。")
            } else {
                let at = if to.near.is_some() { "その位置" } else { "最後" };
                format!("✓ {name}を{wher}の{at}へ動かしました。見出しのタブの並びも同じになります。")
            };
            // グループを移したら、どこで開くかと「元に戻す」の帯。並べ替えだけなら 1 行の知らせ
            let over = to.group != plan.from.group && !undo;
            me.src.last = over.then_some(Last { key, to: to.group, from: plan.from, views: plan.views });
            me.src_done(if over { String::new() } else { words }, cx);
        };
        self.push(send, "保存", then, cx);
    }

    fn src_undo(&mut self, cx: &mut Cx) {
        if let Some(l) = self.src.last.take() {
            self.src_move(l.key, l.from, true, cx);
        }
    }

    // ---- グループ ----

    fn src_ask_name(&mut self, from: &str, then: Option<String>, cx: &mut Cx) {
        (self.src.naming, self.src.said) = (Some(Naming { from: from.into(), st: None, then }), None);
        cx.notify();
    }

    /// 打った名前を決める。
    fn src_named(&mut self, cx: &mut Cx) {
        let Some(n) = self.src.naming.take() else { return };
        let name = so::tidy(n.st.as_ref().map(|s| s.read(cx).value().to_string()).unwrap_or_default().as_str());
        self.due = true;
        cx.notify();
        if name.is_empty() || name == n.from {
            return;
        }
        match n.then {
            Some(key) => self.src_move(key, To { group: name, near: None, after: false }, false, cx),
            None if n.from.is_empty() => {
                if !self.src.fresh.contains(&name) {
                    self.src.fresh.push(name.clone());
                }
                let words = format!("✓ グループ「{name}」を作りました。⠿ を引いてデータ元を入れてください（入れるまでは保存されません）。");
                self.src.said = Some((Mood::Ok, words));
            }
            None => self.src_rename(n.from, name, cx),
        }
    }

    /// 名前を変える（to が空なら消す）。画面で作っただけの空のグループは、送らずに直す。
    fn src_regroup(&mut self, from: String, to: String, then: impl FnOnce(&mut Self, &mut Cx) + 'static, cx: &mut Cx) {
        let used = self.src.list().iter().any(|x| x["group"] == from);
        let after = {
            let (from, to) = (from.clone(), to.clone());
            move |me: &mut Self, cx: &mut Cx| {
                match me.src.fresh.iter().position(|g| *g == from) {
                    Some(i) if to.is_empty() => drop(me.src.fresh.remove(i)),
                    Some(i) => me.src.fresh[i] = to,
                    None => {}
                }
                then(me, cx);
            }
        };
        if !used {
            return after(self, cx);
        }
        let send = ("POST", "/api/sources/groups".to_string(), String::new(), json!({"from": from, "to": to}));
        let then = move |me: &mut Self, got: Value, cx: &mut Cx| {
            if !me.src_bad(&got, cx) {
                after(me, cx);
            }
        };
        self.push(send, "保存", then, cx);
    }

    fn src_rename(&mut self, from: String, to: String, cx: &mut Cx) {
        let then = {
            let (from, to) = (from.clone(), to.clone());
            move |me: &mut Self, cx: &mut Cx| {
                let mut shut = me.src.shut();
                if let Some(i) = shut.iter().position(|g| *g == from) {
                    shut[i] = to.clone();
                    crate::memo::set(cx, &mut me.src.ui, so::SHUT, &json!(shut));
                }
                me.src_done(format!("✓ グループ「{from}」を「{to}」にしました。見出しのタブの名前も変わります。"), cx);
            }
        };
        self.src_regroup(from, to, then, cx);
    }

    fn src_ask_drop(&mut self, g: String, cx: &mut Cx) {
        let n = self.src.list().iter().filter(|x| x["group"] == g).count();
        if n == 0 {
            return self.src_drop(g, cx);
        }
        let words = format!(
            "グループ「{g}」を消します。中の {n} 件のデータ元は消えず、グループなしへ移ります（見出しには 1 つずつタブが出ます）。"
        );
        self.sure("グループを消しますか", words, "グループを消す", Sure::Group(g), cx);
    }

    pub(super) fn src_drop(&mut self, g: String, cx: &mut Cx) {
        let n = self.src.list().iter().filter(|x| x["group"] == g).count();
        let more = if n > 0 { format!("。{n} 件のデータ元はグループなしへ移りました") } else { String::new() };
        let words = format!("✓ グループ「{g}」を消しました{more}。");
        self.src_regroup(g, String::new(), move |me, cx| me.src_done(words, cx), cx);
    }

    fn src_fold(&mut self, g: &str, cx: &mut Cx) {
        let mut shut = self.src.shut();
        match shut.iter().position(|x| x == g) {
            Some(i) => drop(shut.remove(i)),
            None => shut.push(g.into()),
        }
        crate::memo::set(cx, &mut self.src.ui, so::SHUT, &json!(shut));
        cx.notify();
    }

    // ---- 開く・そのほかの接続 ----

    /// 行を直す欄にする（直している途中なら、どうするかを聞いてから）。
    pub(super) fn src_go(&mut self, to: Option<Open>, cx: &mut Cx) {
        self.src.next = to;
        self.leave(Go::Open, cx);
    }

    pub(super) fn src_what(&self) -> String {
        match &self.src.next {
            None => "欄を閉じる",
            Some(Open::New(_)) => "データ元を足す",
            Some(Open::View(_)) => "結合した表を作る",
            Some(Open::Row(_)) => "ほかのデータ元を開く",
            Some(Open::Other(_)) => "ほかの接続を開く",
        }
        .into()
    }

    pub(super) fn src_opened(&mut self, cx: &mut Cx) {
        self.src.close();
        (self.src.said, self.src.last, self.src.open) = (None, None, self.src.next.take());
        if let Some(Open::Other(k)) = &self.src.open {
            let v = self.src.data.iter().flat_map(so::others).find(|o| o.key == *k).map(|o| o.value).unwrap_or_default();
            self.src.other = Some(OtherForm { st: None, now: v.clone(), saved: v, said: None });
        } else {
            self.card_open(None, cx);
        }
        self.src.reveal = self.src.open.is_some();
        self.due = true;
        cx.notify();
    }

    fn other_key(&self) -> Option<String> {
        match &self.src.open {
            Some(Open::Other(k)) => Some(k.clone()),
            _ => None,
        }
    }

    fn other_check(&mut self, cx: &mut Cx) {
        let (Some(key), Some(d), Some(f)) = (self.other_key(), &self.src.data, &mut self.src.other) else { return };
        f.said = Some((Mood::Wait, "確かめています…".into()));
        let task = api(cx).send_keep(cx, "POST", &so::check_path(d, &key), String::new(), json!({"key": key, "value": f.now}));
        cx.spawn(async move |this, cx| {
            let got = task.await.unwrap_or_else(|e| json!({ "error": e }));
            let _ = this.update(cx, |me, cx| {
                let Some(f) = me.src.other.as_mut() else { return };
                f.said = Some(checked(&got));
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// そのほかの接続を保存する（空は既定に戻す）。
    pub(super) fn other_save(&mut self, value: Option<String>, go: Option<Go>, cx: &mut Cx) {
        let (Some(key), Some(d), Some(f)) = (self.other_key(), &self.src.data, &self.src.other) else { return };
        if self.saving || !self.src_others_can() {
            return;
        }
        let value = value.unwrap_or_else(|| f.now.trim().to_string());
        let name = so::others(d).into_iter().find(|o| o.key == key).map(|o| o.name).unwrap_or_default();
        let send = ("PUT", format!("/api/settings/{key}"), String::new(), json!({"value": value, "base_rev": so::other_rev(d, &key)}));
        let then = move |me: &mut Self, got: Value, cx: &mut Cx| {
            if let Some(e) = got["error"].as_str() {
                let words = if got["kind"] == "conflict" {
                    "開いたあとに、ほかの PC がこの項目を変えました。読み直してから直してください。".to_string()
                } else {
                    format!("✕ {e}")
                };
                if let Some(f) = &mut me.src.other {
                    f.said = Some((Mood::Bad, words));
                }
                return me.unsaved(cx);
            }
            me.src.close();
            me.src_done(
                if value.is_empty() {
                    format!("✓ {name}を既定に戻しました。")
                } else {
                    format!("✓ {name}を保存しました。すぐ効きます（ほかの PC にも数秒で届きます）。")
                },
                cx,
            );
            if let Some(go) = go {
                me.go(go, cx);
            }
        };
        self.push(send, "保存", then, cx);
    }

    fn ask_other_reset(&mut self, name: &str, cx: &mut Cx) {
        let words = format!("{name}を配った設定（既定）に戻します。全員の PC に効きます。");
        self.sure("既定に戻しますか", words, "既定に戻す", Sure::Other, cx);
    }

    /// 保存中の PC を待つ間の言葉（開いている欄か、一覧の上）。
    pub(super) fn src_wait(&mut self, words: String) {
        let said = Some((Mood::Wait, words));
        match (&mut self.src.card, &mut self.src.other) {
            (Some(c), _) => c.said = said,
            (_, Some(f)) => f.said = said,
            _ => self.src.said = said,
        }
    }

    // ---- メニュー・キー・引く ----

    fn src_menu(&self) -> Option<Menu<Act>> {
        let (k, at) = self.src.menu.as_ref()?;
        so::menu(self.src.list(), &self.src.fresh, k, (at.x.as_f32(), at.y.as_f32()))
    }

    fn src_act(&mut self, act: Act, _: &mut Window, cx: &mut Cx) {
        let Some((key, _)) = self.src.menu.take() else { return };
        match act {
            Act::Open => self.src_go(Some(Open::Row(key)), cx),
            Act::Show(on) => self.src_show(&key, on, cx),
            Act::NewGroup => self.src_ask_name("", Some(key), cx),
            Act::View => self.src_go(Some(Open::View(key)), cx),
            Act::Move(to) => {
                let here = so::by_key(self.src.list(), &key).is_some_and(|x| x["group"].as_str().unwrap_or("") == to.group);
                if to.near.is_some() || !here {
                    self.src_move(key, to, false, cx);
                }
            }
        }
        cx.notify();
    }

    /// データ元の頁のキー。受けたら true（打つ欄に字が入っている間は、Esc と決めるキーだけ）。
    pub(super) fn src_key(&mut self, e: &KeyDownEvent, free: bool, window: &mut Window, cx: &mut Cx) -> bool {
        let (k, alt) = (e.keystroke.key.as_str(), e.keystroke.modifiers.alt);
        if let Some(m) = self.src_menu() {
            let n = m.acts().len();
            let hot = self.src.hot;
            match k {
                "escape" => self.src.menu = None,
                "down" => self.src.hot = Some(hot.map_or(0, |h| (h + 1) % n)),
                "up" => self.src.hot = Some(hot.map_or(n - 1, |h| (h + n - 1) % n)),
                "enter" | "space" => {
                    if let Some(a) = hot.and_then(|h| m.acts().into_iter().nth(h)) {
                        self.src_act(a, window, cx);
                    }
                }
                _ => {}
            }
            return true;
        }
        if let Some(c) = &mut self.src.card {
            if k == "escape" && c.pick.take().is_some() {
                return true;
            }
            if c.f.sec == crate::model::srcform::Sec::Equip && self.work_key(e, free, cx) {
                return true;
            }
        }
        if k == "escape" {
            if self.src.lift.take().is_some() || self.src.naming.take().is_some() {
                self.due = true;
                return true;
            }
            if self.src.open.is_some() {
                self.src_go(None, cx);
                return true;
            }
            return false;
        }
        if !free || self.src.card.is_some() {
            return false;
        }
        let keys = self.src_keys();
        let at = self.src.at.as_ref().and_then(|a| keys.iter().position(|k| k == a));
        match (k, at) {
            ("up" | "down", Some(i)) if alt => {
                if let Some(to) = so::step(self.src.list(), &keys[i], k == "down").filter(|_| self.src_can()) {
                    self.src_move(keys[i].clone(), to, false, cx);
                }
            }
            ("down", _) => self.src.at = keys.get(at.map_or(0, |i| i + 1).min(keys.len().saturating_sub(1))).cloned(),
            ("up", _) => self.src.at = keys.get(at.map_or(0, |i| i.saturating_sub(1))).cloned(),
            ("enter", Some(i)) => self.src_go(Some(Open::Row(keys[i].clone())), cx),
            ("f10" | "menu" | "contextmenu", Some(i)) if self.src_can() && (k != "f10" || e.keystroke.modifiers.shift) => {
                let at = self.src_below(&keys[i]);
                (self.src.menu, self.src.hot) = (Some((keys[i].clone(), at)), Some(0));
            }
            _ => return false,
        }
        true
    }

    /// 行のつかむ所のすぐ下（キーで開くメニューの置き場）。
    fn src_below(&self, key: &str) -> Point<Pixels> {
        // 置き場は、見出し・行・空の段の並びの順に覚えてある
        let blocks = self.src_groups().into_iter().flat_map(|g| {
            let rows = g.lines.into_iter().map(|l| l.key);
            std::iter::once(String::new()).chain(rows).chain(g.empty.then(String::new))
        });
        let at = blocks.zip(self.src.spots.borrow().iter()).find(|(k, _)| k == key).map(|(_, (top, h))| top + h);
        let b = self.roll.bounds();
        point(b.left() + u(8.), at.map_or(b.top(), px))
    }

    fn src_groups(&self) -> Vec<Group> {
        let Some(d) = &self.src.data else { return Vec::new() };
        so::page(d, &so::Look { find: &self.find, shut: &self.src.shut(), fresh: &self.src.fresh, can: self.src_can() })
    }

    /// 出ている行の鍵（上から）。
    fn src_keys(&self) -> Vec<String> {
        self.src_groups().into_iter().flat_map(|g| g.lines).map(|l| l.key).collect()
    }

    fn src_drag(&mut self, at: Point<Pixels>, held: bool, spots: &[Spot], cx: &mut Cx) {
        if !held {
            return self.src_land(cx);
        }
        let Some(l) = &mut self.src.lift else { return };
        l.at = at;
        l.on |= (at.y - l.from.y).as_f32().abs() > START;
        if !l.on {
            return;
        }
        // 上下の端では、少しずつ送る
        let (b, o) = (self.roll.bounds(), self.roll.offset());
        let by = if at.y < b.top() + u(24.) {
            u(12.)
        } else if at.y > b.bottom() - u(24.) {
            -u(12.)
        } else {
            px(0.)
        };
        self.roll.set_offset(point(px(0.), (o.y + by).clamp(-self.roll.max_offset().y, px(0.))));
        let y = at.y.as_f32();
        let tops = self.src.spots.borrow();
        let hit = tops.iter().zip(spots).find(|((top, h), _)| y >= *top && y < top + h);
        l.to = hit.and_then(|((top, h), s)| match s {
            Spot::Group(g) => Some(To { group: g.clone(), near: None, after: false }),
            Spot::Row(k, g) if *k != l.key => Some(To { group: g.clone(), near: Some(k.clone()), after: y > top + h / 2. }),
            _ => None,
        });
        cx.notify();
    }

    fn src_land(&mut self, cx: &mut Cx) {
        if let Some((k, to)) = self.src.lift.take().filter(|l| l.on).and_then(|l| l.to.map(|t| (l.key, t))) {
            self.src_move(k, to, false, cx);
        }
        cx.notify();
    }

    /// 窓が要る支度: 打つ欄を作る。
    pub(super) fn src_dress(&mut self, window: &mut Window, cx: &mut Cx) {
        if let Some(n) = self.src.naming.as_mut().filter(|n| n.st.is_none()) {
            let from = n.from.clone();
            let st = cx.new(|cx| InputState::new(window, cx).placeholder("グループの名前（例: 台帳）").default_value(from));
            cx.subscribe(&st, |me: &mut Self, _, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::PressEnter { .. }) {
                    me.src_named(cx);
                }
            })
            .detach();
            st.read(cx).focus_handle(cx).focus(window, cx);
            n.st = Some(st);
        }
        let key = self.other_key();
        if let Some(f) = self.src.other.as_mut().filter(|f| f.st.is_none()) {
            let o = self.src.data.iter().flat_map(so::others).find(|o| Some(&o.key) == key.as_ref());
            let hint = format!("既定: {}", o.as_ref().map_or("（空）", |o| so::or_empty(&o.default)));
            let now = f.now.clone();
            let st = cx.new(|cx| InputState::new(window, cx).placeholder(hint).default_value(now));
            cx.subscribe(&st, |me: &mut Self, st, ev: &InputEvent, cx| match ev {
                InputEvent::Change => {
                    if let Some(f) = &mut me.src.other {
                        f.now = st.read(cx).value().to_string();
                        cx.notify();
                    }
                }
                InputEvent::PressEnter { .. } => me.other_save(None, None, cx),
                _ => {}
            })
            .detach();
            st.read(cx).focus_handle(cx).focus(window, cx);
            f.st = Some(st);
        }
    }

    // ---- 描く ----

    pub(super) fn src_page(&mut self, w: f32, window: &mut Window, cx: &mut Cx) -> Div {
        self.src_dress(window, cx);
        let page = div().relative().flex().flex_col();
        let Some(d) = &self.src.data else {
            let t = self.src.err.clone().unwrap_or_else(|| "データ元を読んでいます…".into());
            return page.child(div().p(u(28.)).text_color(hex(pal::MUTED)).child(t));
        };
        let can = self.src_can();
        let lead = so::lead(d, can);
        let others = if self.find.trim().is_empty() { so::others(d) } else { Vec::new() };
        let groups = self.src_groups();
        let ws = widths(w - ROLL);
        let mut spots = Vec::new();
        let mut list: Vec<AnyElement> = Vec::new();
        // 開いた欄の上の端（送って見せる所）
        let (mut high, mut card_at) = (0., 0.);
        if matches!(self.src.open, Some(Open::New(_) | Open::View(_))) {
            spots.push(Spot::Off);
            list.push(self.card_view(w, window, cx).into_any_element());
        }
        for g in &groups {
            high += HEAD;
            spots.push(Spot::Group(g.name.clone()));
            list.push(self.src_head(g, window, cx).into_any_element());
            for l in &g.lines {
                if self.src.open == Some(Open::Row(l.key.clone())) && self.src.card.is_some() {
                    card_at = high;
                    spots.push(Spot::Off);
                    list.push(self.card_view(w, window, cx).into_any_element());
                    continue;
                }
                high += ROW;
                spots.push(if so::movable(&json!({"key": l.key})) { Spot::Row(l.key.clone(), g.name.clone()) } else { Spot::Off });
                list.push(self.src_line(l, &ws, can, cx).into_any_element());
            }
            if g.empty {
                spots.push(Spot::Group(g.name.clone()));
                list.push(self.src_empty(&g.name).into_any_element());
            }
        }
        if groups.is_empty() {
            let t = format!("「{}」に当たるデータ元はありません。", self.find.trim());
            list.push(div().py(u(40.)).text_center().text_color(hex(pal::MUTED)).child(t).into_any_element());
        }
        if let Some(i) = others.iter().position(|o| self.src.open == Some(Open::Other(o.key.clone()))) {
            card_at = high + HEAD + ROW * i as f32;
        }
        if std::mem::take(&mut self.src.reveal) {
            self.roll.set_offset(point(px(0.), -u(card_at)));
        }
        let tops = self.src.spots.clone();
        let rows = div().flex().flex_col().w(u(w)).flex_none().children(list).on_children_prepainted(move |b, _, _| {
            *tops.borrow_mut() = b.iter().map(|b| (b.top().as_f32(), b.size.height.as_f32())).collect();
        });
        let more = (!others.is_empty()).then(|| self.src_others(&others, &ws, window, cx));
        let foot = self.card_foot(cx);
        // 下に段が無いときは、窓の丸い角に行の四角い角を重ねない
        let room = if foot.is_some() { 0. } else { 12. };
        let body = div().id("srRows").flex().flex_col().flex_1().mb(u(room)).min_h_0().overflow_y_scroll().track_scroll(&self.roll);
        let body = body.child(rows).children(more).on_scroll(cx.listener(|_, _, _, cx| cx.notify()));
        let bar = crate::view::calctable::skin(Scrollbar::vertical(&self.roll).id("sr-roll"), pal::SURFACE_1);
        let bar = div().absolute().top_0().bottom_0().right_0().w(u(ROLL)).child(bar);
        let body = div().relative().flex().flex_col().flex_1().min_h_0().child(body).child(bar);
        let page = page.child(self.src_tools(lead, can, window, cx)).children(self.src_note(window, cx)).children(self.src_moved(cx));
        let page = page.child(heads(&ws)).child(body).children(foot);
        let page = match &self.src.lift {
            Some(_) => {
                let (a, b, spots) = (cx.entity(), cx.entity(), Rc::new(spots));
                let moved = move |x: f32, y: f32, held: bool, _: &mut Window, cx: &mut gpui::App| {
                    a.update(cx, |me, cx| me.src_drag(point(px(x), px(y)), held, &spots, cx))
                };
                page.child(listen(moved, move |_, cx| b.update(cx, |me, cx| me.src_land(cx))))
            }
            None => page,
        };
        page.children(self.src_ghost()).children(self.src_pop(cx))
    }

    fn src_tools(&self, lead: String, can: bool, window: &Window, cx: &mut Cx) -> Div {
        let d = div().flex().flex_none().items_center().gap(u(8.)).h(u(52.)).px(u(18.)).border_b_1().border_color(hex(pal::LINE));
        let on = self.query.read(cx).focus_handle(cx).is_focused(window);
        let tell =
            "どれも手元へ写してから読みます（共有を直接は読みません）。⠿ を引くか、右クリック・Alt＋↑↓ で並べ替え・グループへ移せます";
        let lead = tip(div().id("srLead").flex_1().min_w_0().child(line(lead).text_size(u(13.))), tell);
        let find = find_field(&self.query, (32., 14.), on, true).w(u(260.));
        let r = Row::new(d).child(lead, None).child(find, Some("masterSearch".into()));
        if !can {
            let t = div().id("masterRO").px(u(9.)).py(u(2.)).rounded(u(999.)).bg(hex(pal::PLAIN_SOFT)).text_color(hex(pal::PLAIN_INK));
            let t = t.text_size(u(fs::SM)).font_weight(FontWeight::BOLD).child("閲覧のみ");
            let why = if self.down() {
                "共有フォルダに届かないため、いまは保存できません".into()
            } else {
                m::read_only_why(&self.me)
            };
            return r.child(tip(t, why), None).done();
        }
        let g = ghost_btn("＋ グループ").id("srGroup").cursor_pointer().on_click(cx.listener(|me, _, _, cx| me.src_ask_name("", None, cx)));
        let g = tip(g, "グループを作り、データ元を引いて入れます。グループは見出しで 1 つのタブになり、中に札で並びます");
        let v = ghost_btn("＋ 結合した表").id("srView").cursor_pointer();
        let v = v.on_click(cx.listener(|me, _, _, cx| me.src_go(Some(Open::View(String::new())), cx)));
        let v = tip(v, "見出しに出さないデータ元どうしも、任意の鍵で合わせて 1 つの表として見られます");
        let a = primary_btn("＋ データ元を足す").id("srAdd").cursor_pointer();
        let a = a.on_click(cx.listener(|me, _, _, cx| me.src_go(Some(Open::New(String::new())), cx)));
        r.child(g, Some("srGroup".into())).child(v, Some("srView".into())).child(a, Some("srAdd".into())).done()
    }

    /// 新しいグループの名前を打つ段か、知らせの 1 行。
    fn src_note(&self, window: &Window, cx: &mut Cx) -> Option<Div> {
        let d = || div().flex().flex_none().items_center().mx(u(18.)).mt(u(8.)).mb(u(8.));
        if self.src.naming.as_ref().is_some_and(|n| n.from.is_empty()) {
            return Some(d().child(self.src_naming(window, cx)));
        }
        self.src.said.as_ref().map(|s| d().child(said_box(s)))
    }

    /// グループの名前を打つ所。
    fn src_naming(&self, window: &Window, cx: &mut Cx) -> Div {
        let Some((n, st)) = self.src.naming.as_ref().and_then(|n| Some((n, n.st.as_ref()?))) else { return div() };
        let on = st.read(cx).focus_handle(cx).is_focused(window);
        let f = edit_field(st, 28., 13., on, false).w(u(220.));
        let ok = primary_btn(if n.from.is_empty() { "作る" } else { "変える" }).h(u(28.)).id("srNameOk").cursor_pointer();
        let ok = ok.on_click(cx.listener(|me, _, _, cx| me.src_named(cx)));
        let no = ghost_btn("やめる").h(u(28.)).id("srNameNo").cursor_pointer().on_click(cx.listener(|me, _, _, cx| {
            (me.src.naming, me.due) = (None, true);
            cx.notify();
        }));
        let r = Row::new(div().flex().items_center().gap(u(6.)));
        r.child(f, Some("srName".into())).child(ok, Some("srNameOk".into())).child(no, Some("srNameNo".into())).done()
    }

    /// 移した直後の帯（どこで開くか・元に戻す）。
    fn src_moved(&self, cx: &mut Cx) -> Option<Div> {
        let l = self.src.last.as_ref()?;
        let (title, more) = so::moved(so::by_key(self.src.list(), &l.key)?, &l.to, &l.views);
        let d = div().flex().flex_none().items_center().gap(u(12.)).mx(u(18.)).my(u(8.)).pl(u(14.)).pr(u(8.)).h(u(42.));
        let d = d.rounded(u(9.)).bg(hex(pal::HEAD_FROM)).text_color(hex(pal::ON_FILL)).text_size(u(13.));
        let back = ghost_btn("元に戻す").h(u(28.)).id("srUndo").cursor_pointer().on_click(cx.listener(|me, _, _, cx| me.src_undo(cx)));
        let x = div().id("srMovedClose").flex().items_center().justify_center().size(u(28.)).rounded(u(6.)).text_size(u(16.)).child("×");
        let x = x.cursor_pointer().hover(|s| s.bg(white(0.16))).on_click(cx.listener(|me, _, _, cx| {
            me.src.last = None;
            cx.notify();
        }));
        let more = tip(div().id("srMovedMore").flex_1().min_w_0().child(line(more.clone()).text_color(white(0.88))), more);
        let r = Row::new(d).child(line(title).flex_none().font_weight(FontWeight::BOLD), None).child(more, None);
        Some(r.child(back, Some("srUndo".into())).child(tip(x, "帯を閉じる"), Some("srMovedClose".into())).done())
    }

    /// グループの見出しの行。
    fn src_head(&self, g: &Group, window: &Window, cx: &mut Cx) -> Div {
        let name = g.name.clone();
        let d = div().relative().flex().flex_none().items_center().gap(u(4.)).h(u(HEAD)).pl(u(8.)).pr(u(12. + ROLL));
        let d = d.bg(hex(pal::SURFACE_4)).border_b_1().border_color(hex(pal::LINE));
        let d = d.when(self.src_over(|t| t.near.is_none() && t.group == name), |d| {
            d.child(div().absolute().inset_0().border_2().border_color(hex(pal::H_INPUT)).bg(alpha(pal::H_INPUT, 0.1)))
        });
        let link = |id: SharedString, t: &'static str, ink: u32| {
            let d = div().id(id).flex_none().px(u(6.)).py(u(3.)).rounded(u(4.)).text_size(u(fs::SM)).font_weight(FontWeight::BOLD);
            d.text_color(hex(ink)).cursor_pointer().hover(|s| s.bg(hex(pal::INFO_SOFT))).child(t)
        };
        let fold = {
            let (k, id) = (name.clone(), probe::id("srFold", Some(&name)));
            let d = div().id(id.clone()).flex().flex_none().items_center().gap(u(6.)).px(u(4.)).h(u(24.)).rounded(u(4.)).cursor_pointer();
            let d = d.hover(|s| s.bg(hex(pal::INPUT_SOFT))).on_click(cx.listener(move |me, _, _, cx| me.src_fold(&k, cx)));
            let mark = div().w(u(12.)).text_size(u(11.)).text_color(hex(pal::MUTED)).child(if g.shut { "▶" } else { "▼" });
            let title = if name.is_empty() { "グループなし".to_string() } else { name.clone() };
            let d = d.child(mark).child(line(title).font_weight(FontWeight::BOLD));
            let words = if name.is_empty() {
                "見出しに 1 つずつタブが出ます".to_string()
            } else {
                format!("見出しの「{name}」のタブの中に、出すデータ元が札で並びます")
            };
            (tip(d, words), Some(id))
        };
        let r = Row::new(d).child(fold.0, fold.1);
        let note = line(g.note.clone()).min_w_0().text_size(u(fs::SM)).text_color(hex(pal::MUTED));
        let mut r = r.child(note, None);
        if self.src.naming.as_ref().is_some_and(|n| !n.from.is_empty() && n.from == name) {
            return r.child(self.src_naming(window, cx).ml(u(8.)), None).done();
        }
        if g.edit {
            let (a, b, c) = (name.clone(), name.clone(), name.clone());
            let id = probe::id("srInto", Some(&name));
            let add = link(id.clone(), "＋ ここに足す", pal::INFO_INK);
            let add = add.on_click(cx.listener(move |me, _, _, cx| me.src_go(Some(Open::New(a.clone())), cx)));
            r = r.child(tip(add, format!("グループ「{name}」に入れてデータ元を足します")), Some(id));
            let id = probe::id("srRename", Some(&name));
            let ren = link(id.clone(), "名前を変える", pal::INFO_INK);
            r = r.child(ren.on_click(cx.listener(move |me, _, _, cx| me.src_ask_name(&b, None, cx))), Some(id));
            let id = probe::id("srDrop", Some(&name));
            let del = link(id.clone(), "グループを消す", pal::DANGER);
            let del = del.on_click(cx.listener(move |me, _, _, cx| me.src_ask_drop(c.clone(), cx)));
            r = r.child(tip(del, "グループをやめます（中のデータ元は消えず、グループなしへ移ります）"), Some(id));
        }
        r = r.child(div().flex_1(), None);
        if let Some((all, none)) = g.all {
            for (key, t, on, can) in [("1", "全部出す", true, all), ("0", "全部出さない", false, none)] {
                let id = probe::id("srAll", Some(&format!("{name}|{key}")));
                if !can {
                    let d = div().flex_none().px(u(6.)).text_size(u(fs::SM)).text_color(hex(pal::QUIET)).child(t);
                    r = r.child(d, None);
                    continue;
                }
                let g = name.clone();
                let b = link(id.clone(), t, pal::INFO_INK);
                r = r.child(b.on_click(cx.listener(move |me, _, _, cx| me.src_show_all(g.clone(), on, cx))), Some(id));
            }
        }
        r.done()
    }

    /// いま指が指している置き場か。
    fn src_over(&self, f: impl Fn(&To) -> bool) -> bool {
        self.src.lift.as_ref().filter(|l| l.on).and_then(|l| l.to.as_ref()).is_some_and(f)
    }

    fn src_empty(&self, _: &str) -> Div {
        let d = div().flex().flex_none().items_center().h(u(ROW)).pl(u(34.)).border_b_1().border_color(hex(pal::LINE));
        d.text_size(u(fs::SM)).text_color(hex(pal::MUTED)).child(NEW_NOTE)
    }

    fn src_line(&self, l: &Line, ws: &[f32; 7], can: bool, cx: &mut Cx) -> Div {
        let key = l.key.clone();
        let cell = |i: usize| div().flex().flex_none().items_center().gap(u(6.)).h_full().w(u(ws[i])).px(u(8.)).overflow_hidden();
        let ink = if l.listed { pal::INK } else { pal::QUIET };
        let d = div().relative().flex().flex_none().items_center().h(u(ROW)).border_b_1().border_color(hex(pal::LINE_SOFT));
        let here = self.src.at.as_ref() == Some(&key);
        let d = d.bg(hex(if here { pal::INPUT_SOFT } else { pal::SURFACE })).text_color(hex(ink)).hover(|s| s.bg(hex(pal::SURFACE_3)));
        let d = d.when(self.src.lift.as_ref().is_some_and(|x| x.on && x.key == key), |d| d.opacity(0.45));
        let mut r = Row::new(d);
        // つかむ所
        let id = probe::id("srGrip", Some(&key));
        let grip = cell(0).px(u(4.)).justify_center().text_size(u(15.)).text_color(hex(0x8d9ba6));
        r = if l.grip {
            let k = key.clone();
            let g = grip.id(id.clone()).cursor_grab().child(grip_mark()).on_mouse_down(
                MouseButton::Left,
                cx.listener(move |me, e: &MouseDownEvent, w, cx| {
                    me.focus.focus(w, cx);
                    (me.src.at, me.src.menu) = (Some(k.clone()), None);
                    me.src.lift = Some(Lift { key: k.clone(), from: e.position, at: e.position, on: false, to: None });
                    cx.notify();
                }),
            );
            r.child(tip(g, "つかんで並べ替え・グループへ移す（選んで Alt＋↑↓ でも）"), Some(id))
        } else {
            r.child(grip, None)
        };
        // 名前
        let id = probe::id("sr", Some(&key));
        let k = key.clone();
        let tree = l.tree.then(|| div().flex_none().pl(u(8.)).text_color(hex(0x8d9ba6)).child("└"));
        let weight = if l.listed { FontWeight::BOLD } else { FontWeight::SEMIBOLD };
        let name = cell(1).id(id.clone()).cursor_pointer().children(tree).child(line(l.name.clone()).min_w_0().font_weight(weight));
        let name = name.children(l.role.as_ref().map(role_tag));
        let name = name.on_click(cx.listener(move |me, _, _, cx| me.src_go(Some(Open::Row(k.clone())), cx)));
        r = r.child(tip(name, l.tip.clone()), Some(id));
        let skip = (key == "work").then(|| so::work_skips(&self.place)).flatten();
        let file = cell(2).id(probe::id("srFile", Some(&key)));
        let file = match skip {
            // 読めない行があるときは、ファイルの名前よりそちらを先に言う
            Some((t, why)) => tip(file.child(warn_tag(t)), why),
            None => tip(
                file.child(line(l.file.clone()).min_w_0().font_family(crate::theme::mono_font()).text_size(u(fs::SM))),
                l.file_tip.clone(),
            ),
        };
        r = r.child(file, None);
        // 状態
        let st = &l.state;
        let c = cell(3).id(probe::id("srState", Some(&key))).child(state_dot(st));
        r = r.child(if st.tip.is_empty() { c } else { tip(c, st.tip.clone()) }, None);
        // 見出しのタブ
        let id = probe::id("srShow", Some(&key));
        let word = if l.listed { "出す" } else { "出さない" };
        let sw_ink = if l.locked { 0x8fb5b1 } else { pal::H_XFER };
        let c = cell(4).id(id.clone()).child(switch_in(l.listed, sw_ink)).child(
            line(word).text_size(u(fs::SM)).font_weight(if l.listed { FontWeight::BOLD } else { FontWeight::NORMAL }).text_color(hex(
                match (l.locked, l.listed) {
                    (true, _) => 0x3f6461,
                    (_, true) => pal::LL_TEAL_DARK,
                    _ => pal::RO_INK,
                },
            )),
        );
        let c = c.when(l.locked, |c| c.child(icon(Icon::Lock, 12., hex(pal::MUTED))));
        let c = tip(c, l.tab_tip.clone());
        r = if l.locked || !can {
            r.child(c, None)
        } else {
            let (k, on) = (key.clone(), !l.listed);
            r.child(c.cursor_pointer().on_click(cx.listener(move |me, _, _, cx| me.src_show(&k, on, cx))), Some(id))
        };
        // 結合
        r = r.child(cell(5).children(l.join.as_ref().map(|j| join_tag(j, &key))), None);
        let id = probe::id("srEdit", Some(&key));
        let b = ghost_btn(if can { "変える…" } else { "見る" }).h(u(28.)).id(id.clone()).cursor_pointer();
        let k = key.clone();
        let b = b.on_click(cx.listener(move |me, _, _, cx| me.src_go(Some(Open::Row(k.clone())), cx)));
        let b = Row::new(cell(6).justify_end().pr(u(10.))).child(b, Some(id)).done();
        let d = r.child(b, None).done();
        // 置く所の線（行の上か下）
        let line_at = |after| self.src_over(|t| t.near.as_ref() == Some(&key) && t.after == after);
        let mark = || div().absolute().left_0().right_0().h(u(3.)).bg(hex(pal::H_INPUT));
        let d = d.when(line_at(false), |d| d.child(mark().top_0())).when(line_at(true), |d| d.child(mark().bottom_0()));
        d.on_mouse_down(
            MouseButton::Right,
            cx.listener(move |me, e: &MouseDownEvent, w, cx| {
                me.focus.focus(w, cx);
                me.src.at = Some(key.clone());
                if me.src_can() {
                    (me.src.menu, me.src.hot) = (Some((key.clone(), e.position)), None);
                }
                cx.notify();
            }),
        )
    }

    // ---- そのほかの接続 ----

    fn src_others(&self, list: &[Other], ws: &[f32; 7], window: &Window, cx: &mut Cx) -> Div {
        let can = self.src_others_can();
        let d = div().flex().flex_none().items_center().gap(u(8.)).h(u(HEAD)).px(u(12.)).bg(hex(pal::SURFACE_4));
        let d = d.border_b_1().border_color(hex(pal::LINE)).child(line("そのほかの接続").font_weight(FontWeight::BOLD));
        let head = d.child(line(so::others_note(list)).min_w_0().text_size(u(fs::SM)).text_color(hex(pal::MUTED)));
        let open = self.other_key();
        let mut r = Row::new(div().flex().flex_col().flex_none()).child(head, None);
        for o in list {
            if open.as_ref() == Some(&o.key) {
                r = r.child(self.other_card(o, can, window, cx), None);
                continue;
            }
            let id = probe::id("oth", Some(&o.key));
            let go = |k: String| {
                move |me: &mut Self, _: &gpui::ClickEvent, _: &mut Window, cx: &mut Cx| me.src_go(Some(Open::Other(k.clone())), cx)
            };
            let name = div().id(id.clone()).flex().flex_none().items_center().h_full().w(u(ws[1])).px(u(8.)).cursor_pointer();
            let name = name.child(line(o.name.clone()).font_weight(FontWeight::BOLD)).on_click(cx.listener(go(o.key.clone())));
            let now = div().id(probe::id("othNow", Some(&o.key))).flex().flex_1().min_w_0().items_center().gap(u(8.)).px(u(8.));
            let now =
                now.child(line(so::or_empty(&o.now).to_string()).min_w_0().font_family(crate::theme::mono_font()).text_size(u(fs::SM)));
            let now = now.when(!o.changed, |d| {
                let t = div().flex_none().px(u(7.)).rounded(u(999.)).border_1().border_color(hex(pal::LINE)).text_size(u(fs::XS));
                d.child(t.text_color(hex(pal::MUTED)).child("既定"))
            });
            let now = tip(now, o.now.clone());
            let eid = probe::id("othEdit", Some(&o.key));
            let b = ghost_btn(if can { "変える…" } else { "見る" }).h(u(28.)).id(eid.clone()).cursor_pointer();
            let b = b.on_click(cx.listener(go(o.key.clone())));
            let b = Row::new(div().flex_none().pr(u(10. + ROLL))).child(b, Some(eid)).done();
            let d = div().flex().flex_none().items_center().h(u(ROW)).border_b_1().border_color(hex(pal::LINE_SOFT)).pl(u(ws[0]));
            let d = d.hover(|s| s.bg(hex(pal::SURFACE_3)));
            r = r.child(Row::new(d).child(name, Some(id)).child(now, None).child(b, None).done(), None);
        }
        r.done()
    }

    fn other_card(&self, o: &Other, can: bool, window: &Window, cx: &mut Cx) -> Div {
        let d =
            div().flex().flex_col().flex_none().gap(u(10.)).ml(u(12.)).mr(u(12. + ROLL)).my(u(8.)).px(u(16.)).py(u(12.)).rounded(u(10.));
        let d = d.border_1().border_color(hex(0xa9c2d8)).bg(hex(pal::SURFACE));
        let d = d.shadow(vec![drop_shadow(0., 4., 14., alpha(0x0c2230, 0.1))]);
        let (bg, ink, t) = match o.changed {
            true => (pal::AMBER_SOFT, pal::WARN_INK, "マスタで変更"),
            false => (pal::PLAIN_SOFT, pal::PLAIN_INK, "既定（配った設定）"),
        };
        let tag = div().px(u(9.)).rounded(u(999.)).bg(hex(bg)).text_color(hex(ink)).text_size(u(fs::SM)).font_weight(FontWeight::BOLD);
        let head = div().flex().items_center().gap(u(10.)).child(line(o.name.clone()).text_size(u(15.)).font_weight(FontWeight::BOLD));
        let d = d.child(head.child(tag.child(t)));
        let d = d.child(div().text_size(u(fs::SM)).line_height(u(19.)).text_color(hex(pal::MUTED)).child(o.hint.clone()));
        let Some(f) = &self.src.other else { return d };
        let field = match &f.st {
            Some(st) if can => edit_field(st, 32., 13.5, st.read(cx).focus_handle(cx).is_focused(window), true),
            _ => div()
                .flex()
                .items_center()
                .h(u(32.))
                .px(u(8.))
                .rounded(u(7.))
                .bg(hex(pal::PLAIN_SOFT))
                .child(so::or_empty(&o.now).to_string()),
        };
        let name = div().text_size(u(13.)).font_weight(FontWeight::BOLD).text_color(hex(pal::RO_INK)).child(o.label.clone());
        let now = format!("いま効いている値: {}", so::or_empty(&o.now));
        let now = div().text_size(u(fs::XS)).text_color(hex(pal::MUTED)).child(now);
        let field = Row::new(div().flex().flex_col().gap(u(4.))).child(name, None).child(field, Some("othField".into())).child(now, None);
        let check =
            ghost_btn("確かめる").h(u(32.)).id("othCheck").cursor_pointer().on_click(cx.listener(|me, _, _, cx| me.other_check(cx)));
        let save = match can && !self.saving {
            true => {
                let b = primary_btn("保存").h(u(32.)).px(u(20.)).id("othSave").cursor_pointer();
                b.on_click(cx.listener(|me, _, _, cx| me.other_save(None, None, cx)))
            }
            false => primary_btn_off("保存").h(u(32.)).px(u(20.)).id("othSave"),
        };
        let mut acts =
            Row::new(div().flex().items_center().gap(u(8.))).child(check, Some("othCheck".into())).child(save, Some("othSave".into()));
        let n = o.name.clone();
        let (b, why) = match o.changed && can {
            true => (ghost_btn("既定に戻す").cursor_pointer(), "マスタの値を消して、配った設定（既定）に戻します"),
            false => (ghost_off("既定に戻す"), if can { "いまの値が既定（配った設定）です" } else { "直す権限がありません" }),
        };
        let b = b.h(u(32.)).id("othReset");
        let b = b.when(o.changed && can, |b| b.on_click(cx.listener(move |me, _, _, cx| me.ask_other_reset(&n, cx))));
        acts = acts.child(tip(b, why), Some("othReset".into()));
        if o.key == "lotdsp_import.url" {
            // 調べる画面（今の画面の /lotdsp-link）は段 G7-5 で移す。それまでは置き場と理由だけを見せる
            let b = ghost_off("LotDsp の項目を調べる").h(u(32.)).id("othLink");
            acts = acts.child(tip(b, "LotDsp の API の項目と画面の見出しの紐づけを調べる画面です（この画面への移しはこれからです）"), None);
        }
        let x = ghost_btn("閉じる").h(u(32.)).id("othClose").cursor_pointer().on_click(cx.listener(|me, _, _, cx| me.src_go(None, cx)));
        let acts = acts.child(div().flex_1(), None).child(x, Some("othClose".into())).done();
        d.child(field.done()).child(acts).children(f.said.as_ref().map(said_box))
    }

    // ---- 重ねる物 ----

    fn src_ghost(&self) -> Option<AnyElement> {
        let l = self.src.lift.as_ref().filter(|l| l.on)?;
        let d = div().px(u(10.)).py(u(4.)).rounded(u(6.)).bg(hex(pal::HEAD_FROM)).text_color(hex(pal::ON_FILL)).text_size(u(fs::SM));
        let d = d.font_weight(FontWeight::BOLD).shadow(vec![drop_shadow(0., 6., 16., alpha(0x0c2230, 0.28))]);
        let d = d.child(line(self.src_name(&l.key)));
        let at = anchored().position(point(l.at.x + u(12.), l.at.y + u(8.))).child(d);
        Some(deferred(at).with_priority(4).into_any_element())
    }

    fn src_pop(&self, cx: &mut Cx) -> Option<AnyElement> {
        let m = self.src_menu()?;
        let close = cx.listener(|me, _: &MouseDownEvent, _, cx| {
            me.src.menu = None;
            cx.notify();
        });
        let body = crate::view::menu::rows(&m, self.src.hot, |me: &mut Self, a, w, cx| me.src_act(a, w, cx), cx);
        let body = body.id("sr-menu").occlude().on_mouse_down_out(close);
        let at = anchored().position(point(px(m.x), px(m.y))).snap_to_window_with_margin(px(8.)).child(body);
        Some(deferred(at).with_priority(4).into_any_element())
    }

    pub(super) fn src_shown(&self, cx: &gpui::App) -> Value {
        let Some(d) = &self.src.data else { return Value::Null };
        let row = |l: &Line| {
            let role = l.role.as_ref().map_or("", |r| &r.0);
            let j = l.join.as_ref().map_or(String::new(), |j| format!("{}{}", j.word, j.hit));
            let skip = if l.key == "work" { so::work_skips(&self.place).map(|s| s.0) } else { None };
            json!([
                format!("{}{}", if l.tree { "└" } else { "" }, l.name),
                role,
                l.file,
                format!("{} {}", l.state.word, l.state.at).trim(),
                if l.listed { "出す" } else { "出さない" },
                l.locked,
                j,
                l.grip,
                skip
            ])
        };
        let groups: Vec<_> = self
            .src_groups()
            .iter()
            .map(|g| json!({"name": g.name, "note": g.note, "shut": g.shut, "edit": g.edit, "all": g.all, "empty": g.empty, "rows": g.lines.iter().map(row).collect::<Vec<_>>()}))
            .collect();
        let find = self.find.trim().is_empty();
        let others: Vec<_> = so::others(d).iter().map(|o| json!([o.name, so::or_empty(&o.now), o.changed])).collect();
        let menu = self.src_menu().map(|m| {
            let rows: Vec<_> = m.rows.iter().filter_map(menu_words).collect();
            json!({"head": m.head, "rows": rows})
        });
        let other = self.src.other.as_ref().and_then(|f| {
            let o = so::others(d).into_iter().find(|o| Some(&o.key) == self.other_key().as_ref())?;
            Some(json!({"label": o.label, "hint": o.hint, "value": f.now, "now": so::or_empty(&o.now), "changed": o.changed, "said": f.said.as_ref().map(|s| &s.1)}))
        });
        let moved = self.src.last.as_ref().and_then(|l| Some(so::moved(so::by_key(self.src.list(), &l.key)?, &l.to, &l.views)));
        json!({"lead": so::lead(d, self.src_can()), "groups": groups, "others": if find { others } else { Vec::new() }, "menu": menu, "other": other, "card": self.card_shown(cx),
            "moved": moved, "said": self.src.said.as_ref().map(|s| &s.1), "naming": self.src.naming.as_ref().map(|n| &n.from)})
    }
}

pub(super) fn menu_words<A>(r: &MRow<A>) -> Option<Value> {
    Some(match r {
        MRow::Sep => return None,
        MRow::Group(g) => json!(g),
        MRow::Foot(t) => json!(t),
        MRow::Item(i) => json!([i.label, i.icon == "✓", i.disabled, i.why, i.key]),
    })
}

/// 確かめた答えの言葉。
pub(super) fn checked(got: &Value) -> Said {
    let words = ["message", "error"].iter().find_map(|k| got[*k].as_str()).unwrap_or("確かめられませんでした");
    if got["ok"] == true {
        (Mood::Ok, format!("✓ {words}"))
    } else {
        (Mood::Bad, format!("✕ {words}"))
    }
}

/// 知らせの 1 行。
pub(super) fn said_box((mood, words): &Said) -> Div {
    let (bg, rim, ink) = match mood {
        Mood::Ok => (pal::OK_BG, 0xb9dfca, 0x17613d),
        Mood::Bad => (pal::DANGER_BG, pal::DANGER_LINE, 0xa33a2c),
        Mood::Wait => (0xeaf1f8, 0xbcd0e4, 0x23415f),
    };
    let d = div().flex_1().min_w_0().px(u(12.)).py(u(7.)).rounded(u(8.)).border_1().border_color(hex(rim)).bg(hex(bg));
    d.text_color(hex(ink)).text_size(u(13.)).line_height(u(19.)).child(words.clone())
}

pub(super) fn role_tag((t, view): &(String, bool)) -> Div {
    let (bg, ink) = if *view { (pal::INFO_SOFT, pal::INFO_INK) } else { (pal::PLAIN_SOFT, 0x44576a) };
    let d = div().flex_none().px(u(9.)).rounded(u(999.)).bg(hex(bg)).text_color(hex(ink));
    d.text_size(u(fs::SM)).font_weight(FontWeight::BOLD).child(t.clone())
}

pub(super) fn warn_tag(t: String) -> Div {
    let d = div().flex_none().px(u(8.)).py(u(1.)).rounded(u(999.)).bg(hex(pal::AMBER_SOFT)).text_color(hex(pal::AMBER_INK));
    d.text_size(u(fs::XS)).font_weight(FontWeight::BOLD).child(t)
}

/// 状態の点と言葉。
pub(super) fn state_dot(st: &so::State) -> Div {
    let dot = div().flex_none().size(u(8.)).rounded(u(4.)).bg(hex(match st.tone {
        Tone::Ok => pal::OK,
        Tone::Bad => pal::DANGER,
        Tone::Quiet => 0x9aa6b0,
    }));
    let at = (!st.at.is_empty()).then(|| div().flex_none().text_size(u(fs::XS)).text_color(hex(pal::MUTED)).child(st.at.clone()));
    let word = line(st.word.clone()).min_w_0().text_size(u(13.));
    div().flex().min_w_0().items_center().gap(u(6.)).child(dot).child(word).children(at)
}

fn join_tag(j: &Join, key: &str) -> Stateful<Div> {
    let d = div().id(probe::id("srJoin", Some(key))).flex().min_w_0().items_center().gap(u(5.)).text_size(u(fs::SM));
    let d = if j.how.is_empty() {
        let t = div().min_w_0().px(u(8.)).rounded(u(999.)).bg(hex(pal::AMBER_SOFT)).text_color(hex(0x7a4f00)).text_size(u(fs::XS));
        d.child(t.font_weight(FontWeight::BOLD).child(line(j.word.clone())))
    } else {
        let hit = (!j.hit.is_empty()).then(|| line(j.hit.clone()).flex_none().font_weight(FontWeight::BOLD).text_color(hex(0x17613d)));
        d.child(venn(&j.how, 24.)).child(line(j.word.clone()).min_w_0().text_color(hex(pal::INFO_INK))).children(hit)
    };
    tip(d, j.tip.clone())
}

/// 結合の形の絵（2 つの円。残す側と、当たった所を塗る）。
pub(super) fn venn(how: &str, w: f32) -> impl IntoElement {
    let (l, r) = (matches!(how, "left" | "full"), matches!(how, "right" | "full"));
    canvas(
        |_, _, _| {},
        move |b, _, window, _| {
            let dash = [px((w / 13.).max(2.)), px((w / 20.).max(1.6))];
            let k = b.size.width.as_f32() / 60.;
            let at = |x: f32, y: f32| point(b.left() + px(x * k), b.top() + px(y * k));
            let disc = |cx: f32, window: &mut Window, fill: gpui::Hsla| {
                let mut p = gpui::PathBuilder::fill();
                ring(&mut p, cx, at);
                if let Ok(p) = p.build() {
                    window.paint_path(p, fill);
                }
            };
            let fill = |on: bool| hex(if on { 0x9fc2ea } else { pal::SURFACE });
            disc(23., window, fill(l));
            disc(37., window, fill(r));
            // 重なり: 2 つの弧で囲む（円の半径 13・中心の間 14 → 交わる所は中央の上下 10.95）
            let mut p = gpui::PathBuilder::fill();
            let h = (13f32 * 13. - 7. * 7.).sqrt();
            let rad = point(px(13. * k), px(13. * k));
            p.move_to(at(30., 18. - h));
            p.arc_to(rad, px(0.), false, true, at(30., 18. + h));
            p.arc_to(rad, px(0.), false, true, at(30., 18. - h));
            if let Ok(p) = p.build() {
                window.paint_path(p, hex(0x3f7fcf));
            }
            for (cx, ink) in [(23., 0x2c5f99), (37., 0xa5661a)] {
                let p = gpui::PathBuilder::stroke(px((1.8 * k).max(1.)));
                // 相手の円は点線（言葉の「点線の円＝相手」と同じ。色だけで見分けさせない）
                let mut p = if cx > 30. { p.dash_array(&dash) } else { p };
                ring(&mut p, cx, at);
                if let Ok(p) = p.build() {
                    window.paint_path(p, hex(ink));
                }
            }
        },
    )
    .flex_none()
    .w(u(w))
    .h(u(w * 0.6))
}

/// つかむ印（字の点が行の箱の上に寄るので、行の字の中心まで下げる）。
pub(super) fn grip_mark() -> Div {
    div().relative().top(u(3.)).child("⠿")
}

fn ring(p: &mut gpui::PathBuilder, cx: f32, at: impl Fn(f32, f32) -> Point<Pixels>) {
    let rad = point(at(13., 0.).x - at(0., 0.).x, at(0., 13.).y - at(0., 0.).y);
    p.move_to(at(cx - 13., 18.));
    p.arc_to(rad, px(0.), false, true, at(cx + 13., 18.));
    p.arc_to(rad, px(0.), false, true, at(cx - 13., 18.));
}

/// 列の幅（つかむ所・名前・ファイル・状態・見出しのタブ・結合・変える…）。
fn widths(w: f32) -> [f32; 7] {
    let (grip, tab, act) = (30., 124., 96.);
    let (name, file, state) = ((w * 0.24).round(), (w * 0.2).round(), (w * 0.15).max(150.).round());
    [grip, name, file, state, tab, w - grip - name - file - state - tab - act, act]
}

fn heads(ws: &[f32; 7]) -> Div {
    let d = div().flex().flex_none().items_center().h(u(32.)).bg(hex(pal::SURFACE_3)).border_b_1().border_color(hex(pal::LINE));
    let d = d.text_size(u(fs::SM)).font_weight(FontWeight::BOLD).text_color(hex(0x4b5f72));
    let one = |(t, w): (&'static str, &f32)| div().flex_none().w(u(*w)).px(u(8.)).child(t);
    d.children(["", "名前", "ファイル", "状態", "見出しのタブ", "結合", ""].into_iter().zip(ws).map(one))
}

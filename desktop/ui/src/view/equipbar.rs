//! 実績の一覧の、設備を選ぶ段（今の画面の lotlist.js の loadEquips・switchEquip・renderEquipBar・saveEquipOrder・scheduleHeal）。
//! 決まりは model::equips、札を描く所は view::srcbar。
//!
//! 設備を替えると、その設備の覚え（条件・並び・表示列…）に入れ替わる。検索の字はそのまま（同じロットを、設備を替えて探せる）。
//! ファイルが見つからない・共有に届かない間は、間を空けて探し直し、見つかりしだい開く。

use super::list::ListView;
use crate::api::api;
use crate::memo;
use crate::model::equips::{self, Empty, Equips};
use crate::model::sched;
use crate::model::source::{Bar, Chip};
use crate::model::tabs;
use crate::probe::{self, Probes};
use gpui::prelude::*;
use gpui::{AnyElement, Context, FocusHandle, KeyDownEvent, Task, Window};
use serde_json::{json, Value};
use std::time::{Duration, Instant};

type Cx<'a> = Context<'a, ListView>;

/// 読めなくなってからこの間は「待っている」と出し、短い間で探し直す。過ぎたら理由を出し、長い間で探し直す
const PATIENCE: Duration = Duration::from_secs(30);
const HEAL_FAST: Duration = Duration::from_secs(3);
const HEAL: Duration = Duration::from_secs(10);
/// 引き始める指の動き
const START: f32 = 5.;

/// つかんだ札。
struct Lift {
    key: String,
    from: f32,
    /// 引き始めたか・置く所（並びの番号の前）
    on: bool,
    to: Option<usize>,
}

/// 実績の設備の状態（ほかの元では使わない）。
pub(super) struct Equipment {
    got: Option<Equips>,
    /// 一覧を読めなかった訳の種類と、読めなくなった時
    kind: String,
    since: Option<Instant>,
    heal: Option<Task<()>>,
    lift: Option<Lift>,
    /// 引いた後の、放した所の札の押下は、選んだことにしない
    dragged: bool,
    busy: bool,
    pub(super) focus: FocusHandle,
}

impl Equipment {
    pub(super) fn new(cx: &mut Cx) -> Self {
        Self { got: None, kind: String::new(), since: None, heal: None, lift: None, dragged: false, busy: false, focus: cx.focus_handle() }
    }

    /// まだ設備を読んでいる（次にする事は、まだ無い）。
    pub(super) fn waits(&self) -> bool {
        self.got.is_none()
    }

    /// 差し込む線を出す所（並びの番号の前）。
    pub(super) fn to(&self) -> Option<usize> {
        self.lift.as_ref().filter(|l| l.on)?.to
    }

    /// 引いている札か。
    pub(super) fn lifted(&self, key: &str) -> bool {
        self.lift.as_ref().is_some_and(|l| l.on && l.key == key)
    }
}

impl ListView {
    /// 設備を選ぶ元で、まだ開く設備が決まっていない。
    pub(super) fn no_equip(&self) -> bool {
        self.src.by_equip() && self.src.equip.0.is_empty()
    }

    /// 設備の札（読むまでは None）。
    pub(super) fn equip_bar(&self) -> Option<Bar> {
        if self.src.sched {
            return self.sched_bar();
        }
        let e = self.equip.got.as_ref().filter(|_| self.src.is_work())?;
        let chip = |x: &equips::Equip| Chip {
            screen: x.key.clone(),
            name: x.name.clone(),
            tip: x.tip.clone(),
            on: x.key == self.src.equip.0,
            off: x.missing,
            stale: x.stale,
            dot: None,
        };
        Some(Bar::Equips { chips: e.list.iter().map(chip).collect(), edit: e.edit })
    }

    /// 設備を読み、開く設備を決めて、一覧を引く。share は、共有の新しい版も確かめる。
    pub(super) fn equips_load(&mut self, share: bool, cx: &mut Cx) {
        if self.src.sched {
            return self.sched_load(cx);
        }
        self.equip.heal = None;
        self.busy = true;
        let q = if share { crate::api::q(&[("fresh", "1")]) } else { String::new() };
        let task = api(cx).get(cx, "/api/worklog/files", q);
        cx.spawn(async move |this, cx| {
            let got = task.await;
            let _ = this.update(cx, |me, cx| {
                let first = me.equip.got.is_none();
                let new = Equips::take(&got);
                if me.src.equip.0.is_empty() && me.src.equip.1.is_empty() {
                    me.src.equip.0 = tabs::memo(&me.ui_state, equips::LAST).as_str().unwrap_or("").into();
                }
                let (cur, name) = me.src.equip.clone();
                let next = new.next(&cur, &name, first);
                me.equip.got = Some(new);
                if first || next != cur {
                    let drill = me.drill.take();
                    me.turn_equip(&next, cx);
                    if let Some(d) = drill.filter(|_| !next.is_empty()) {
                        if !d.table.is_empty() {
                            me.turn_table(d.table.clone());
                        }
                        me.drill = Some(d);
                    }
                }
                if share && !me.no_equip() {
                    me.share(cx);
                } else {
                    me.reload(cx);
                }
                me.heal_later(cx);
            });
        })
        .detach();
        cx.notify();
    }

    /// 設備を替え、その設備の覚えに入れ替える（引き直しは呼ぶ側）。
    pub(super) fn turn_equip(&mut self, key: &str, cx: &mut Cx) {
        let sched = self.src.sched;
        let name = if sched { self.sched_name(key) } else { self.equip.got.as_ref().and_then(|e| e.get(key)).map(|e| e.name.clone()) };
        // 開ける設備が無い間も、名前は控えておく（登録を作り直した後、同じ名前の設備を開く）
        let name = name.unwrap_or_else(|| self.src.equip.1.clone());
        self.src.equip = (key.into(), name);
        if !key.is_empty() {
            memo::set(cx, &mut self.ui_state, if sched { sched::LAST } else { equips::LAST }, &key.into());
        }
        self.drill = None;
        self.names.clear();
        self.cols.clear();
        self.source = Value::Null;
        self.pages.count = 0;
        self.equip_read();
        self.sched_clear();
        self.turn_table(self.src.table(&self.ui_state));
    }

    /// 札を押した・← → で移った。
    pub(super) fn pick_equip(&mut self, key: &str, cx: &mut Cx) {
        if std::mem::take(&mut self.equip.dragged) || key == self.src.equip.0 || self.ce_holds("設備を替えて", cx) {
            return;
        }
        self.turn_equip(key, cx);
        self.reload(cx);
    }

    /// 名前で開く（ダッシュボードの明細から）。
    pub(super) fn equip_named(&mut self, name: &str, cx: &mut Cx) {
        let key = self.equip.got.as_ref().and_then(|e| e.list.iter().find(|x| x.name == name)).map(|x| x.key.clone());
        match key {
            Some(k) if k != self.src.equip.0 => self.turn_equip(&k, cx),
            Some(_) => {}
            // 設備をまだ読んでいない: 読んだときに、この名前の設備を開く
            None => self.src.equip = (String::new(), name.into()),
        }
    }

    /// 一覧を読めなかった。
    pub(super) fn equip_fail(&mut self, kind: &str, cx: &mut Cx) {
        if self.src.is_work() {
            self.equip.kind = kind.into();
            self.equip.since.get_or_insert_with(Instant::now);
            self.heal_later(cx);
        }
    }

    /// 一覧を読めた（設備を替えたときも、訳を忘れる）。
    pub(super) fn equip_read(&mut self) {
        self.equip.kind.clear();
        (self.equip.since, self.equip.heal) = (None, None);
    }

    fn heals(&self) -> bool {
        self.src.is_work() && self.equip.got.as_ref().is_some_and(|e| e.heals(&self.src.equip.0, &self.equip.kind))
    }

    /// まだ「待っている」と言う間か。
    fn patient(&self) -> bool {
        self.equip.since.is_some_and(|t| t.elapsed() < PATIENCE)
    }

    /// 見せている間、間を空けて設備を探し直す。
    pub(super) fn heal_later(&mut self, cx: &mut Cx) {
        if !self.heals() || self.equip.heal.is_some() {
            return;
        }
        let wait = if self.patient() { HEAL_FAST } else { HEAL };
        self.equip.heal = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            let _ = this.update(cx, |me, cx| {
                // 自分を落としても、この先は待たないので止まらない
                if let Some(t) = me.equip.heal.take() {
                    t.detach();
                }
                if me.awake() && me.heals() {
                    me.equips_load(false, cx);
                }
            });
        }));
    }

    /// 表の所の案内の字（設備を選べない・読めるのを待っている）。
    pub(super) fn equip_note(&self) -> Option<String> {
        if self.src.sched {
            return self.sched_note();
        }
        if !self.src.is_work() {
            return None;
        }
        let again = if self.heals() { "見つかりしだい開きます（10 秒ごとに探し直しています）。" } else { "" };
        if self.no_equip() {
            let Some(e) = self.equip.got.as_ref() else { return Some("設備を探しています…".into()) };
            let Empty { why, who, .. } = e.empty();
            return Some(format!("作業実績の設備を選べません。{why}{again}{who}"));
        }
        if !self.error.is_empty() && self.heals() {
            let name = &self.src.equip.1;
            return Some(if self.patient() {
                format!(
                    "{name}の作業実績を読み込んでいます。設備の登録と実績ファイルを確かめています。見つかりしだい開きます。{}",
                    self.error
                )
            } else {
                format!("{name}の作業実績を読めませんでした。{}{again}", self.error)
            });
        }
        None
    }

    /// 案内から登録して開けるファイルの数。
    pub(super) fn adoptable(&self) -> usize {
        self.equip.got.as_ref().filter(|_| self.no_equip()).map_or(0, |e| e.empty().adopt)
    }

    /// 見つけた実績ファイルを設備として登録し、最初の設備を開く。
    pub(super) fn adopt(&mut self, cx: &mut Cx) {
        if std::mem::replace(&mut self.equip.busy, true) {
            return;
        }
        let task = api(cx).send(cx, "POST", "/api/masters/worklog/scan", String::new(), json!({}));
        cx.spawn(async move |this, cx| {
            let got = task.await;
            let _ = this.update(cx, |me, cx| {
                me.equip.busy = false;
                match got {
                    Ok(_) => {
                        me.equip.got = None;
                        me.equips_load(false, cx);
                    }
                    Err(e) => crate::save::read(cx, false, "設備を登録できませんでした", e, None),
                }
            });
        })
        .detach();
    }

    /// 並びを置く（全員で 1 つ）。先に並べて見せ、断られたら戻す。
    fn put_order(&mut self, key: &str, at: usize, cx: &mut Cx) {
        let Some(e) = self.equip.got.as_mut().filter(|e| e.edit) else { return };
        let Some(list) = e.moved(key, at) else { return };
        let keys: Vec<&str> = list.iter().map(|x| x.key.as_str()).collect();
        let body = json!({"keys": keys});
        let before = std::mem::replace(&mut e.list, list);
        let task = api(cx).send(cx, "PUT", "/api/masters/worklog/order", String::new(), body);
        cx.spawn(async move |this, cx| {
            let got = task.await;
            let _ = this.update(cx, |me, cx| match got {
                Ok(_) => me.tell("設備の並びを変えました（全員の実績の設備の並びに効きます）", cx),
                Err(why) => {
                    if let Some(e) = &mut me.equip.got {
                        e.list = before;
                    }
                    crate::save::read(cx, false, "設備の並びを保存できませんでした", why, None);
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    /// 札を押し下げた（引き始めるかは、指の動きで決まる）。
    pub(super) fn equip_grab(&mut self, key: &str, x: f32, cx: &mut Cx) {
        self.equip.dragged = false;
        self.equip.lift = Some(Lift { key: key.into(), from: x, on: false, to: None });
        cx.notify();
    }

    /// 札を引いている間の指の受け（画面のどこでも）。
    pub(super) fn equip_over(&self, cx: &mut Cx) -> Option<AnyElement> {
        self.equip.lift.as_ref()?;
        let (a, b) = (cx.entity(), cx.entity());
        let moved = move |x: f32, _: f32, held: bool, _: &mut Window, cx: &mut gpui::App| {
            a.update(cx, |me, cx| if held { me.equip_drag(x, cx) } else { me.equip_drop(cx) })
        };
        Some(super::dnd::listen(moved, move |_, cx| b.update(cx, |me, cx| me.equip_drop(cx))).into_any_element())
    }

    /// 指の下の置く所: 見えている札の真ん中より左なら、その前。引いた札の前後（動かない所）なら無し。
    fn equip_drag(&mut self, x: f32, cx: &mut Cx) {
        let (Some(l), Some(e)) = (&mut self.equip.lift, &self.equip.got) else { return };
        if !l.on && (x - l.from).abs() < START {
            return;
        }
        l.on = true;
        let mid = |n: &str| cx.try_global::<Probes>()?.0.get(probe::id("eq", Some(n)).as_ref()).map(|b| b.center().x.as_f32());
        let seen: Vec<(usize, f32)> = e.list.iter().enumerate().filter_map(|(i, c)| Some((i, mid(&c.name)?))).collect();
        let at = seen.iter().find(|c| x < c.1).map(|c| c.0).or(seen.last().map(|c| c.0 + 1));
        let from = e.list.iter().position(|c| c.key == l.key);
        l.to = at.filter(|at| from.is_some_and(|f| *at != f && *at != f + 1));
        cx.notify();
    }

    fn equip_drop(&mut self, cx: &mut Cx) {
        let Some(l) = self.equip.lift.take() else { return };
        self.equip.dragged = l.on;
        cx.notify();
        let from = self.equip.got.as_ref().and_then(|e| e.list.iter().position(|c| c.key == l.key));
        if let (Some(to), Some(from)) = (l.to, from) {
            self.put_order(&l.key, if to > from { to - 1 } else { to }, cx);
        }
    }

    /// 札に焦点がある間のキー: ← → で隣の設備へ、Ctrl+Shift+← → で並びを動かす。
    pub(super) fn equip_key(&mut self, e: &KeyDownEvent, cx: &mut Cx) {
        let right = match e.keystroke.key.as_str() {
            "left" => false,
            "right" => true,
            _ => return,
        };
        // 見つからない設備は飛ばす
        let list: Vec<(String, bool)> = match self.equip_bar() {
            Some(Bar::Equips { chips, .. } | Bar::Sched { chips, .. }) => chips.into_iter().map(|c| (c.screen, !c.off)).collect(),
            _ => return,
        };
        let cur = self.src.equip.0.clone();
        let Some(i) = list.iter().position(|x| x.0 == cur) else { return };
        let m = e.keystroke.modifiers;
        cx.stop_propagation();
        if m.control && m.shift {
            if let Some(at) = if right { Some(i + 1) } else { i.checked_sub(1) } {
                self.put_order(&cur, at, cx);
            }
        } else if !m.modified() {
            let ok = |x: &&(String, bool)| x.1;
            let to = if right { list[i + 1..].iter().find(ok) } else { list[..i].iter().rev().find(ok) };
            if let Some(k) = to.map(|x| x.0.clone()) {
                self.equip.dragged = false;
                self.pick_equip(&k, cx);
            }
        }
    }
}

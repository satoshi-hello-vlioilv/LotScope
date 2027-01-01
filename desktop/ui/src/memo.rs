//! 画面の覚え（今の画面の localStorage の tpa.* と、その控え /api/ui-state。shared.js の uiState と同じ形）。
//!
//! 覚えは GET /api/ui-state の答え（{keys: {名前: JSON の字}, rev}）を画面ごとに持ち、書き替えたら手元の控えを直し、変わった名前を
//! 1.5 秒まとめて POST /api/ui-state（{changed: {名前: 字}, removed: [名前]}）で送る（今の画面と同じ控えを読み書きするので、
//! 今の画面で覚えた選びが GPUI でも出る・その逆も）。送り終えるまでは問い合わせの口に「待っている」と数える（撮影の道具が途中を撮らない）。

use crate::api::{api, Hold, Res};
use gpui::{App, Global, Task};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::time::Duration;

/// 変わった名前をまとめて送るまでの間（shared.js の DELAY_MS）。
const DELAY: Duration = Duration::from_millis(1500);

#[derive(Default)]
struct Sync {
    /// 送っていない名前 → 字（消した名前は None）
    pending: BTreeMap<String, Option<String>>,
    timer: Option<Task<()>>,
    hold: Option<Hold>,
    /// 開いてから書き替えた名前 → 字。画面ごとの控えは、見せるときにここから新しくする（書かないと、同じ名前を持つ
    /// ほかの画面が、前の控えからその名前を丸ごと書いて、こちらの直しを消す）
    latest: BTreeMap<String, Option<String>>,
}

impl Global for Sync {}

/// 覚えを書き替える: 手元の控え（ui_state）を直し、変わったときだけ送る予定に入れる。
pub fn set(cx: &mut App, ui_state: &mut Value, name: &str, v: &Value) {
    set_text(cx, ui_state, name, &serde_json::to_string(v).unwrap_or_default());
}

/// 字のまま覚える名前（今の画面の setRaw。JSON の字にしない）。
pub fn set_text(cx: &mut App, ui_state: &mut Value, name: &str, text: &str) {
    if ui_state["keys"][name].as_str() == Some(text) {
        return;
    }
    if !ui_state.is_object() {
        *ui_state = json!({"keys": {}, "rev": 0});
    }
    if !ui_state["keys"].is_object() {
        ui_state["keys"] = Value::Object(Map::new());
    }
    ui_state["keys"][name] = Value::String(text.into());
    touch(cx, name, Some(text.into()));
}

/// 覚えを消す（覚えていなければ何もしない）。
pub fn forget(cx: &mut App, ui_state: &mut Value, name: &str) {
    if ui_state["keys"].as_object_mut().and_then(|k| k.remove(name)).is_some() {
        touch(cx, name, None);
    }
}

/// 手元の控えに、ほかの画面が書き替えた名前を写す（画面を見せるとき・読み終えたとき）。替わったら true。
pub fn catch_up(cx: &App, ui_state: &mut Value) -> bool {
    cx.try_global::<Sync>().is_some_and(|s| overlay(ui_state, &s.latest))
}

fn overlay(ui_state: &mut Value, latest: &BTreeMap<String, Option<String>>) -> bool {
    if latest.is_empty() {
        return false;
    }
    if !ui_state["keys"].is_object() {
        *ui_state = json!({"keys": {}, "rev": 0});
    }
    let Some(keys) = ui_state["keys"].as_object_mut() else { return false };
    let mut moved = false;
    for (k, v) in latest {
        let new = v.clone().map(Value::String);
        if keys.get(k) != new.as_ref() {
            moved = true;
            match new {
                Some(v) => keys.insert(k.clone(), v),
                None => keys.remove(k),
            };
        }
    }
    moved
}

fn touch(cx: &mut App, name: &str, text: Option<String>) {
    let hold = api(cx).hold();
    let timer = cx.spawn(async move |cx| {
        cx.background_executor().timer(DELAY).await;
        cx.update(flush);
    });
    let s = cx.default_global::<Sync>();
    s.latest.insert(name.to_string(), text.clone());
    s.pending.insert(name.to_string(), text);
    s.timer = Some(timer);
    // 前の待ちの印は、新しい印に替えてから落とす（数が 0 になる間を作らない）
    let _old = s.hold.replace(hold);
}

/// 名前の組 names を values に入れ替え（values に無い名前は消す）、送り終えるまで待てる形で返す。手元の控えは、読み直して替える。
pub fn replace(cx: &mut App, ui_state: &Value, names: &[String], values: &Map<String, Value>) -> Task<Res<Value>> {
    for k in names {
        let (old, new) = (ui_state["keys"][k].as_str(), values.get(k).and_then(Value::as_str));
        if old != new {
            touch(cx, k, new.map(str::to_string));
        }
    }
    send(cx).unwrap_or_else(|| Task::ready(Ok(Value::Null)))
}

/// 送っていない名前を今すぐ送る。
pub fn flush(cx: &mut App) {
    if let Some(t) = send(cx) {
        t.detach();
    }
}

fn send(cx: &mut App) -> Option<Task<Res<Value>>> {
    let s = cx.default_global::<Sync>();
    let pending = std::mem::take(&mut s.pending);
    s.timer = None;
    let hold = s.hold.take();
    if pending.is_empty() {
        return None;
    }
    let mut changed = Map::new();
    let mut removed = Vec::new();
    for (k, v) in pending {
        match v {
            Some(t) => {
                changed.insert(k, Value::String(t));
            }
            None => removed.push(Value::String(k)),
        }
    }
    let task = api(cx).send(cx, "POST", "/api/ui-state", String::new(), json!({"changed": changed, "removed": removed}));
    Some(cx.background_executor().spawn(async move {
        let got = task.await;
        drop(hold);
        got
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 画面ごとの控えは、ほかの画面が書いた名前・消した名前だけを写し、残りはそのまま
    #[test]
    fn stale_copies_catch_up() {
        let mut ui = json!({"keys": {"並び": "前", "消す": "1", "自分": "x"}, "rev": 4});
        let latest = BTreeMap::from([("並び".to_string(), Some("後".to_string())), ("消す".into(), None)]);
        assert!(overlay(&mut ui, &latest) && !overlay(&mut ui, &latest));
        assert_eq!(ui, json!({"keys": {"並び": "後", "自分": "x"}, "rev": 4}));
        let mut none = Value::Null;
        assert!(!overlay(&mut none, &BTreeMap::new()) && none.is_null(), "読む前の印（null）は、書き替えが無ければ残す");
        assert!(overlay(&mut none, &latest));
        assert_eq!(none["keys"], json!({"並び": "後"}));
    }
}

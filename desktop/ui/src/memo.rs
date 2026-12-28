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
}

impl Global for Sync {}

/// 覚えを書き替える: 手元の控え（ui_state）を直し、変わったときだけ送る予定に入れる。
pub fn set(cx: &mut App, ui_state: &mut Value, name: &str, v: &Value) {
    let text = serde_json::to_string(v).unwrap_or_default();
    if ui_state["keys"][name].as_str() == Some(text.as_str()) {
        return;
    }
    if !ui_state.is_object() {
        *ui_state = json!({"keys": {}, "rev": 0});
    }
    if !ui_state["keys"].is_object() {
        ui_state["keys"] = Value::Object(Map::new());
    }
    ui_state["keys"][name] = Value::String(text.clone());
    touch(cx, name, Some(text));
}

fn touch(cx: &mut App, name: &str, text: Option<String>) {
    let hold = api(cx).hold();
    let timer = cx.spawn(async move |cx| {
        cx.background_executor().timer(DELAY).await;
        cx.update(flush);
    });
    let s = cx.default_global::<Sync>();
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

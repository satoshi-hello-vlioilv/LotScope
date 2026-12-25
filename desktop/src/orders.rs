//! 管理する人から 1 台ずつへの指示（版 3.195.0）: 使用の禁止（許可に戻すまで続く）と、配る版への更新。
//!
//! 置き場は利用状況のフォルダの下の `orders/<PC@ログインID>.json`（1 台 1 ファイル・書くのは管理する人だけ。受けた PC は書かない・消さない）:
//!     {key, login, pc, ban: {by, byPc, reason, at}, update: {version, by, byPc, reason, at}}
//! 直下に置かないのは、前の版（3.194.0 まで）が直下の *.json を「いま使っている」の印として読み、古ければ片付けるため。
//!
//! 受けた PC の決まり:
//! - 確かめるのは心拍のとき（CHECK_SEC ごと）。問い合わせごとの門（shell::answer）は、確かめた物を見るだけで共有を読まない（共有が遅くても画面を待たせない）
//! - 置き場に届かないときは、最後に確かめた指示のまま（この PC の local/order.json に控える）。共有を外して禁止を抜けられず、許可の PC を止めもしない
//! - 開発者には禁止を効かせない（全員を締め出して誰も戻せない形を作らない）
//! - 更新の指示は、配る版と同じ版への物だけが効く（後で配る版を変えたら、前の指示は効かない）
//!
//! これはアプリの中の運用の決まりで、共有フォルダを書ける人を締め出す守り（OS の権限）の代わりではない。

use crate::access::{key_ok, ROLE_DEVELOPER};
use crate::presence::{write_json_atomic, Doc};
use crate::worksum::{py_str, truthy};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub const DIR: &str = "orders";
/// 指示を読む最初の版（これより前の PC は、指示を置いても従わない）
pub const FIRST_VERSION: &str = "3.195.0";
/// この PC の控え（最後に確かめた指示）
const REMEMBER: &str = "order.json";
const CHECK_SEC: f64 = 5.0;
/// 更新の指示を受けてから開き直すまでの間（相手が作業を保存する時間）
pub const GRACE_SEC: i64 = 300;
const REASON_CHARS: usize = 200;

pub type Order = Map<String, Value>;

fn file(presence: &Path, key: &str) -> Option<PathBuf> {
    key_ok(key).then(|| presence.join(DIR).join(format!("{key}.json")))
}

/// 1 台の指示。Some(空) は指示なし・None は確かめられない（置き場に届かない・読めないファイル）
pub fn of(presence: &Path, key: &str) -> Option<Order> {
    let p = file(presence, key)?;
    match crate::presence::read(&p) {
        Doc::Ok(Value::Object(m)) => Some(m),
        // 置き場の親が見えるときだけ「無い」と言える（共有が外れると、どのファイルも「無い」に見える）
        Doc::Missing if presence.parent().is_some_and(Path::exists) => Some(Order::new()),
        _ => None,
    }
}

/// 指示のある鍵の全部（読めないファイルは飛ばす）
pub fn all(presence: &Path) -> Vec<(String, Order)> {
    crate::presence::json_files(&presence.join(DIR))
        .iter()
        .filter_map(|p| {
            let key = crate::presence::stem(p);
            of(presence, &key).filter(|o| !o.is_empty()).map(|o| (key, o))
        })
        .collect()
}

/// 1 台の指示の what（ban・update）を書く・None で外す。ほかの指示はそのまま。どれも無くなればファイルを消す
pub fn set(presence: &Path, key: &str, login: &str, pc: &str, what: &str, v: Option<Value>) -> bool {
    let Some(p) = file(presence, key) else { return false };
    // 読めないファイルの上には書かない（もう片方の指示を黙って消さない）
    let Some(mut o) = of(presence, key) else { return false };
    match v {
        Some(v) => o.insert(what.into(), v),
        None => o.remove(what),
    };
    if !o.contains_key("ban") && !o.contains_key("update") {
        return clear(presence, key);
    }
    for (k, v) in [("key", key), ("login", login), ("pc", pc)] {
        o.insert(k.into(), json!(v));
    }
    write_json_atomic(&p, &Value::Object(o), b" ", 1.0).is_ok()
}

pub fn clear(presence: &Path, key: &str) -> bool {
    let Some(p) = file(presence, key) else { return false };
    match std::fs::remove_file(p) {
        Ok(()) => true,
        Err(e) => e.kind() == std::io::ErrorKind::NotFound && presence.parent().is_some_and(Path::exists),
    }
}

/// 指示に添える「だれが・いつ・なぜ」
pub fn stamp(by: &str, by_pc: &str, reason: &str, at: &str) -> Value {
    json!({"by": by, "byPc": by_pc, "reason": reason.trim().chars().take(REASON_CHARS).collect::<String>(), "at": at})
}

fn part(o: &Order, what: &str) -> Option<Value> {
    o.get(what).filter(|v| v.is_object() && truthy(v)).cloned()
}

/// いま効いている禁止（開発者には効かない）
pub fn ban(o: &Order, role: &str) -> Option<Value> {
    part(o, "ban").filter(|_| role != ROLE_DEVELOPER)
}

/// いま効いている更新の指示: 配る版への物で、まだその版でないとき
pub fn update(o: &Order, version: &str, distributed: Option<&str>) -> Option<Value> {
    part(o, "update").filter(|u| {
        let to = u["version"].as_str().unwrap_or("");
        !to.is_empty() && to != version && distributed == Some(to)
    })
}

/// この PC への指示（心拍が確かめ、門が見る。窓の 1 つ）
#[derive(Default)]
pub struct Own(Mutex<Seen>);

#[derive(Default)]
struct Seen {
    at: f64,
    key: String,
    role: String,
    order: Order,
    loaded: bool,
}

impl Own {
    /// 心拍から: CHECK_SEC ごとに置き場を確かめ、確かめられたら控える。届かなければ最後に確かめた物のまま
    pub fn refresh(&self, presence: Option<&Path>, local_root: &Path, key: &str, role: &str, now: f64) -> Order {
        self.load(local_root);
        {
            let s = self.0.lock().unwrap();
            if s.key == key && s.role == role && (now - s.at).abs() < CHECK_SEC {
                return s.order.clone();
            }
        }
        let got = presence.and_then(|d| of(d, key)); // 錠の外で読む（共有が遅いあいだ、門を待たせない）
        let mut s = self.0.lock().unwrap();
        let known = s.key == key;
        let changed = match got {
            Some(o) => {
                let diff = !known || s.order != o || s.role != role;
                s.order = o;
                diff
            }
            None if !known => {
                s.order = Order::new();
                false
            }
            None => false,
        };
        (s.at, s.key, s.role) = (now, key.into(), role.into());
        if changed {
            let p = local_root.join(REMEMBER);
            if s.order.is_empty() {
                let _ = std::fs::remove_file(p);
            } else {
                let _ = write_json_atomic(&p, &json!({"key": key, "role": role, "order": s.order}), b" ", 1.0);
            }
        }
        s.order.clone()
    }

    /// 門から: 確かめてある禁止（共有は読まない。起動の直後は前の控え）
    pub fn banned(&self, local_root: &Path) -> Option<Value> {
        self.load(local_root);
        let s = self.0.lock().unwrap();
        ban(&s.order, &s.role)
    }

    fn load(&self, local_root: &Path) {
        let mut s = self.0.lock().unwrap();
        if s.loaded {
            return;
        }
        s.loaded = true;
        let Doc::Ok(v) = crate::presence::read(&local_root.join(REMEMBER)) else { return };
        s.key = v["key"].as_str().unwrap_or("").into();
        s.role = v["role"].as_str().unwrap_or("").into();
        s.order = v["order"].as_object().cloned().unwrap_or_default();
        s.at = f64::NEG_INFINITY;
    }
}

/// 禁止の間も答える道: 生きているか・自分のこと・この PC の画面の控え（許可に戻ったかを確かめる・開き直した後に設定が消えないため）
pub fn open_while_banned(method: &str, path: &str) -> bool {
    matches!(
        (method, path),
        (_, "/api/heartbeat" | "/api/health" | "/api/build" | "/api/changelog" | "/api/ui-state" | "/api/shutdown")
            | ("GET", "/api/access/me")
    )
}

/// 断る言葉（403 banned）
pub fn refusal(b: &Value) -> String {
    let s = |k: &str| b.get(k).filter(|v| truthy(v)).map(py_str).unwrap_or_default();
    let why = Some(s("reason")).filter(|r| !r.is_empty()).map(|r| format!("理由: {r}")).unwrap_or_default();
    format!(
        "この PC では使用を止められています（止めた人: {}）。{why}",
        Some(s("by")).filter(|x| !x.is_empty()).unwrap_or("管理する人".into())
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_work::TestWork;

    fn place(name: &str) -> (TestWork, PathBuf, PathBuf) {
        let d = TestWork::new(std::env::temp_dir().join(format!("da-orders-{name}-{}", std::process::id())));
        let (pres, local) = (d.join("share").join("presence_tpa"), d.join("local"));
        std::fs::create_dir_all(&pres).unwrap();
        std::fs::create_dir_all(&local).unwrap();
        (d, pres, local)
    }

    #[test]
    fn a_ban_and_an_update_live_side_by_side() {
        let (_d, pres, _) = place("pair");
        let k = "PC-1@sato";
        let st = |r: &str| stamp("boss", "PC-0", r, "2026-12-25T10:00:00");
        assert!(set(&pres, k, "sato", "PC-1", "ban", Some(st("  移動  "))) && set(&pres, k, "sato", "PC-1", "update", Some(st(""))));
        let o = of(&pres, k).unwrap();
        assert_eq!((o["ban"]["reason"].as_str(), o["login"].as_str()), (Some("移動"), Some("sato")), "理由の端の空きは落とす");
        assert!(set(&pres, k, "sato", "PC-1", "ban", None));
        assert!(of(&pres, k).unwrap().contains_key("update"), "許可に戻しても、更新の指示は残る");
        assert!(set(&pres, k, "sato", "PC-1", "update", None));
        assert!(!file(&pres, k).unwrap().exists(), "指示が無くなればファイルを残さない");
        assert!(!set(&pres, "../x", "", "", "ban", Some(st(""))), "鍵の正しくない PC には書かない");
        std::fs::write(file(&pres, k).unwrap(), "{こわれ").unwrap();
        assert!(!set(&pres, k, "sato", "PC-1", "ban", Some(st(""))), "読めないファイルの上には書かない");
    }

    #[test]
    fn an_unreachable_share_keeps_the_last_confirmed_order() {
        let (d, pres, local) = place("offline");
        let k = "PC-1@sato";
        let own = Own::default();
        assert!(own.refresh(Some(&pres), &local, k, "一般ユーザー", 0.0).is_empty() && own.banned(&local).is_none());
        assert!(set(&pres, k, "sato", "PC-1", "ban", Some(stamp("boss", "", "", ""))));
        assert!(own.refresh(Some(&pres), &local, k, "一般ユーザー", 1.0).is_empty(), "CHECK_SEC の間は読み直さない");
        assert!(own.refresh(Some(&pres), &local, k, "一般ユーザー", 6.0).contains_key("ban"));
        std::fs::rename(d.join("share"), d.join("off")).unwrap();
        assert!(own.refresh(Some(&pres), &local, k, "一般ユーザー", 12.0).contains_key("ban"), "共有を外しても抜けられない");
        assert!(Own::default().banned(&local).is_some(), "開き直しても、控えから効く");
        std::fs::rename(d.join("off"), d.join("share")).unwrap();
        assert!(set(&pres, k, "sato", "PC-1", "ban", None));
        assert!(own.refresh(Some(&pres), &local, k, "一般ユーザー", 18.0).is_empty() && own.banned(&local).is_none());
        assert!(!local.join(REMEMBER).exists(), "許可に戻れば控えも消える");
    }

    #[test]
    fn only_live_orders_take_effect() {
        let o = json!({"ban": {"by": "a"}, "update": {"version": "3.196.0"}}).as_object().cloned().unwrap();
        assert!(ban(&o, "一般ユーザー").is_some() && ban(&o, ROLE_DEVELOPER).is_none(), "開発者は止めない");
        assert!(update(&o, "3.195.0", Some("3.196.0")).is_some());
        assert!(update(&o, "3.196.0", Some("3.196.0")).is_none(), "もうその版");
        assert!(
            update(&o, "3.195.0", Some("3.197.0")).is_none() && update(&o, "3.195.0", None).is_none(),
            "配る版が変わった・決まっていない"
        );
    }

    #[test]
    fn a_banned_pc_can_only_ask_about_itself() {
        for (m, p) in [("POST", "/api/heartbeat"), ("GET", "/api/access/me"), ("POST", "/api/shutdown"), ("POST", "/api/ui-state")] {
            assert!(open_while_banned(m, p), "{p}");
        }
        for (m, p) in
            [("GET", "/api/lotlist"), ("POST", "/api/presence/order"), ("GET", "/api/masters/equipment"), ("POST", "/api/access/me")]
        {
            assert!(!open_while_banned(m, p), "{p}");
        }
        assert_eq!(refusal(&json!({"by": "sato", "reason": "移動"})), "この PC では使用を止められています（止めた人: sato）。理由: 移動");
        assert_eq!(refusal(&json!({})), "この PC では使用を止められています（止めた人: 管理する人）。");
    }
}

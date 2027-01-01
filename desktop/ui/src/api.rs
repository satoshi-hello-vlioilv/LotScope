//! 問い合わせ（中身 lotscope_core の振り分け `shell::dev_route` と同じ道）。
//!
//! 今の画面（WebView）が `fetch("/api/…")` で尋ねている物を、HTTP ではなく関数で直接呼ぶ。答えの形は今までと同じ JSON
//! （焼いた表の試験がそのまま効く）。画面からは裏の糸（background executor）で呼び、画面の糸を止めない。

use gpui::{App, Global, Task};
use serde_json::Value;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

pub use lotscope_core::shell::Reply;

/// 答える係。撮影の道具は「中身（Lot）＋作り物の窓」、後の段の窓は「中身＋窓のこと」を渡す。
pub trait Backend: Send + Sync + 'static {
    fn call(&self, method: &str, path: &str, query: &str, body: &[u8]) -> Reply;

    /// 答えをまだ返さない道か。製品では使わない（call が答えるまで裏の糸で待つ）。撮影の場面は糸が 1 本なので call の中では
    /// 待てず、問い合わせ中の面を撮るときに、ここで待たせる。
    fn waits(&self, _path: &str) -> bool {
        false
    }
}

/// 問い合わせの答え（失敗は利用者に見せる言葉）。
pub type Res<T> = Result<T, String>;

/// 問い合わせの口（画面のどこからでも `api(cx)` で取る）。
#[derive(Clone)]
pub struct Api {
    backend: Arc<dyn Backend>,
    count: Arc<Count>,
}

/// 裏の糸で流した問い合わせの数と、失敗の言葉。撮影の道具が「読み込みが済んだか・失敗が無いか」を、画面ごとの作りに
/// よらず 1 か所で見る（決めた時間だけ待って撮ると、読み込み中や「読めません」の画面でも撮れてしまう）。
#[derive(Default)]
struct Count {
    started: AtomicUsize,
    done: AtomicUsize,
    errors: Mutex<Vec<String>>,
}

impl Global for Api {}

/// 待っている印（`Api::hold`）。落とすと済んだに数える。
pub struct Hold(Arc<Count>);

impl Drop for Hold {
    fn drop(&mut self) {
        self.0.done.fetch_add(1, Ordering::SeqCst);
    }
}

/// 画面のどこからでも問い合わせの口を取る。
pub fn api(cx: &App) -> Api {
    cx.global::<Api>().clone()
}

/// 問い合わせの字（`a=1&b=2`）を作る。値は URL の決まりで包む（中身の読み方 percent_decode がほどく）。
pub fn q(pairs: &[(&str, &str)]) -> String {
    pairs.iter().map(|(k, v)| format!("{}={}", enc(k), enc(v))).collect::<Vec<_>>().join("&")
}

/// 道や問い合わせに入れる字。
pub fn enc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// 答えを JSON にする（失敗の答え {"error": …} はその言葉を返す）。
pub fn json_of(r: Reply) -> Res<Value> {
    let v: Value = serde_json::from_slice(&r.body).unwrap_or(Value::Null);
    if r.status >= 400 {
        return Err(v["error"].as_str().map(str::to_string).unwrap_or_else(|| format!("{} の答え", r.status)));
    }
    Ok(v)
}

impl Api {
    pub fn new(backend: Arc<dyn Backend>) -> Self {
        Self { backend, count: Arc::default() }
    }

    /// 流した問い合わせが 1 つ以上あり、全部が答えた（撮影の道具が待つ）。
    pub fn settled(&self) -> bool {
        let started = self.count.started.load(Ordering::SeqCst);
        started > 0 && self.count.done.load(Ordering::SeqCst) == started
    }

    /// 裏の糸の問い合わせの失敗の言葉（道・言葉）。
    pub fn errors(&self) -> Vec<String> {
        self.count.errors.lock().map(|e| e.clone()).unwrap_or_default()
    }

    /// 裏の糸で流し、数と失敗を控える（get・send の共通）。keep は失敗の答え（{"error": …} の本文）を答えとして返す（失敗に数えない）。
    fn spawn(&self, cx: &App, method: String, path: String, query: String, body: Vec<u8>, keep: bool) -> Task<Res<Value>> {
        let me = self.clone();
        // 待たせている間は「読み込み中」に数えない（撮影の道具が、問い合わせ中の面を撮れるように）
        let waits = me.backend.waits(&path);
        if !waits {
            me.count.started.fetch_add(1, Ordering::SeqCst);
        }
        let clock = cx.background_executor().clone();
        cx.background_executor().spawn(async move {
            if waits {
                while me.backend.waits(&path) {
                    clock.timer(std::time::Duration::from_millis(50)).await;
                }
                me.count.started.fetch_add(1, Ordering::SeqCst);
            }
            let reply = me.backend.call(&method, &path, &query, &body);
            let told = keep.then(|| serde_json::from_slice::<Value>(&reply.body).ok()).flatten().filter(|v| v["error"].is_string());
            let r = told.map_or_else(|| json_of(reply), Ok);
            if let (Err(e), Ok(mut errs)) = (&r, me.count.errors.lock()) {
                errs.push(format!("{method} {path}: {e}"));
            }
            me.count.done.fetch_add(1, Ordering::SeqCst);
            r
        })
    }

    /// 今の糸で答えを待つ（小さな問い合わせ・試験だけ。画面からは get・send を使う）。
    pub fn call_json(&self, method: &str, path: &str, query: &str, body: Option<&Value>) -> Res<Value> {
        let body = body.map(bytes).unwrap_or_default();
        json_of(self.backend.call(method, path, query, &body))
    }

    /// GET（裏の糸で）。
    pub fn get(&self, cx: &App, path: &str, query: String) -> Task<Res<Value>> {
        self.spawn(cx, "GET".into(), path.into(), query, vec![], false)
    }

    /// POST・PUT・DELETE など、本文の JSON を添えて（裏の糸で）。query は問い合わせの字（`q` で作る。無ければ空）。
    pub fn send(&self, cx: &App, method: &str, path: &str, query: String, body: Value) -> Task<Res<Value>> {
        self.spawn(cx, method.into(), path.into(), query, bytes(&body), false)
    }

    /// send と同じだが、失敗の答え（{"error": …}）も答えの本文として返す（今の画面の fetch(…).json() と同じ。言葉を画面に出す所が使う）。
    pub fn send_keep(&self, cx: &App, method: &str, path: &str, query: String, body: Value) -> Task<Res<Value>> {
        self.spawn(cx, method.into(), path.into(), query, bytes(&body), true)
    }

    /// ファイルの中身をそのまま送る（POST）。失敗の答えも、答えの本文として返す。
    pub fn send_bytes(&self, cx: &App, path: &str, query: String, body: Vec<u8>) -> Task<Res<Value>> {
        self.spawn(cx, "POST".into(), path.into(), query, body, true)
    }

    /// 後で流す問い合わせを待っている印（写している間の引き直しなど）。落とすまで「読み込み中」に数える（撮影の道具が途中の画面を撮らない）。
    pub fn hold(&self) -> Hold {
        self.count.started.fetch_add(1, Ordering::SeqCst);
        Hold(self.count.clone())
    }
}

fn bytes(v: &Value) -> Vec<u8> {
    serde_json::to_vec(v).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_round_trips_through_the_core_decoder() {
        let s = q(&[("name", "仕掛 A&B=1"), ("p", r"C:\共有\a b")]);
        let back: Vec<(String, String)> = s
            .split('&')
            .map(|kv| {
                let (k, v) = kv.split_once('=').unwrap();
                (lotscope_core::shell::percent_decode(k), lotscope_core::shell::percent_decode(v))
            })
            .collect();
        assert_eq!(back, vec![("name".into(), "仕掛 A&B=1".into()), ("p".into(), r"C:\共有\a b".into())]);
    }

    /// 中身の表は GPUI と同じ組み立ての中でも鍵を字の順で持つ（答え・書くファイルの字が今の窓と同じ）。GPUI は preserve_order を入れるので、
    /// 画面の側の serde_json は送った順になる（ここが落ちたら GPUI が入れなくなった印。写し vendor/serde_json を外してよいか見直す）。
    #[test]
    fn the_core_keeps_sorted_keys_under_gpui() {
        assert!(
            lotscope_core::shell::json_keys_sorted(),
            "中身の serde_json に preserve_order が届いた（desktop/Cargo.toml の serde_json の写しを見る）"
        );
        let mut m = serde_json::Map::new();
        m.insert("b".into(), serde_json::json!(1));
        m.insert("a".into(), serde_json::json!(2));
        assert_eq!(m.keys().next().map(String::as_str), Some("b"), "画面の側は GPUI の preserve_order で送った順");
    }

    struct Nobody;
    impl Backend for Nobody {
        fn call(&self, _: &str, _: &str, _: &str, _: &[u8]) -> Reply {
            lotscope_core::shell::error_reply(404, "x", "無い")
        }
    }

    /// 待っている印がある間は、済んだに数えない（写している間の引き直しの前に撮らない）。
    #[test]
    fn holds_count_as_loading() {
        let a = Api::new(Arc::new(Nobody));
        let h = a.hold();
        assert!(!a.settled());
        drop(h);
        assert!(a.settled());
    }

    #[test]
    fn errors_carry_the_core_words() {
        let r = lotscope_core::shell::error_reply(503, "x", "読めません");
        assert_eq!(json_of(r), Err("読めません".to_string()));
    }
}

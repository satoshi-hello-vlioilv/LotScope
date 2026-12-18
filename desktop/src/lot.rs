//! 品質異常の 3 つの問い合わせに窓（Rust）が答える係: 一覧（GET /api/lotlist）・データの時刻（GET /api/lotlist/source）・
//! 再読込（POST /api/lotlist/refresh）。答えの形は前の版（lotlist）と同じ。
//!
//! - 設定（元ファイル・写す間隔・古さのしきい・既定の表と件数・係）は窓が束に組む（src/bundle.rs。版 3.112.0 から）。
//!   10 秒覚え、参照先を保存したら（invalidate）すぐ組み直す
//! - 設定の係（desktop.lotlist_engine）は段 ④（版 3.118.0）から見ない（いつも窓が係）。前の版の比べる口（問い合わせの engine=python）は
//!   版 3.132.0 で外した（付いていても同じに答える）
//! - 写しの係（mirror.rs）は 1 つだけで、窓が持つ

use crate::access::Gate;
use crate::dashboard;
use crate::formula::Tables;
use crate::lists::{Conf, Lists, Quality};
use crate::lotlist::{self, Args};
use crate::master_store::Store;
use crate::mirror::DbMirror;
use crate::pivot;
use crate::presence::{self, Presence};
use crate::worksum::{self, Grouping};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// 設定を覚える長さ（ほかの PC が参照先を直したときも、遅くともこれで切り替わる）。
pub const SETTINGS_TTL: Duration = Duration::from_secs(10);

/// 元の場所と表（版 3.173.0。Lot::places・keep_tables）
struct Held {
    kind: HeldKind,
    key: String,
    place: String,
    table: String,
    /// 登録の表が空のとき、この PC の写しで読んでいる表（台帳。写しが無ければ空）
    read: String,
}

#[derive(Clone, Copy, PartialEq)]
enum HeldKind {
    Lot,
    Src,
    Work,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub source: String,
    pub refresh_seconds: i64,
    pub stale_hours: f64,
    pub table: String,
    pub page_size: i64,
    /// 計算列の式の conv が引く変換表（マスタ「変換表」）と、その版（版が変わったときだけ読み直す）
    pub conversions_rev: String,
    pub conversions: Value,
    /// 一覧の段取りの材料（版 3.60.0。データ元・作業実績の登録・勤務体系・出さないタブ）
    pub lists: Value,
    /// 権限の判定の材料（版 3.65.0。名乗りとマスタ・利用状況の置き場。src/access.rs）
    pub access: Value,
    /// 転写距離・ピッチ計算の設定（版 3.72.0。配った設定の calculation。src/calc.rs）。答えに無い（前の版の束）ときは None
    pub calculation: Option<Value>,
    /// 一覧の表示の設定の範囲（版 3.78.0。src/ui_defaults.rs）。答えに無い（前の版の束）ときは None
    pub ui_profile_keys: Option<Vec<String>>,
    /// 組めない節 → {why, file, seed?, window?}（版 3.102.0。bundle::SECTIONS。その節を使う道だけ 503 kind settings で断る）
    pub broken: Value,
}

impl Settings {
    pub fn from_json(v: &Value) -> Settings {
        let num = |k: &str, d: f64| v.get(k).and_then(Value::as_f64).unwrap_or(d);
        Settings {
            source: v["source"].as_str().unwrap_or("").into(),
            refresh_seconds: num("refresh_seconds", 60.0) as i64,
            stale_hours: num("stale_hours", 36.0),
            table: v["table"].as_str().unwrap_or("").into(),
            page_size: num("page_size", 500.0) as i64,
            conversions_rev: v["conversions"]["rev"].to_string(),
            conversions: v["conversions"]["tables"].clone(),
            lists: v["lists"].clone(),
            access: v["access"].clone(),
            calculation: v.get("calculation").cloned(),
            ui_profile_keys: v
                .get("uiProfileKeys")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()),
            broken: v.get("broken").filter(|b| b.is_object()).cloned().unwrap_or_else(|| json!({})),
        }
    }

    /// 道が使う節のうち組めない物があれば、その道の答え（503 kind settings。どのファイル・どの行を言う。版 3.102.0）。
    /// 前は 1 つのマスタが読めないと束全部を組まなかった
    pub fn refuse(&self, need: &[&str]) -> Option<(u16, Value)> {
        let b = self.broken.as_object()?;
        // 警告（表でない行を飛ばして組んだ節）は断らない（版 3.102.0 の作った後の採点の割れ 2）
        let hit: Vec<(&str, &Value)> = need.iter().filter_map(|n| b.get(*n).filter(|w| w["warn"] != true).map(|w| (*n, w))).collect();
        if hit.is_empty() {
            return None;
        }
        // 理由はファイルごとに 1 つ（版 3.109.0。前は節ごとに同じ文を「／」で並べ、参照先なら同じ文が 2〜3 回出た）
        let mut whys: Vec<String> = vec![];
        let mut files: Vec<&str> = vec![];
        for (_, w) in &hit {
            let (file, why) = (w["file"].as_str().unwrap_or(""), w["why"].as_str().unwrap_or(""));
            if (!file.is_empty() && files.contains(&file)) || whys.iter().any(|x| x.as_str() == why) {
                continue;
            }
            files.push(file);
            whys.push(why.to_string());
        }
        crate::delegate::note("settings_refused");
        Some((
            503,
            json!({"error": format!("設定を組めません: {}。ファイルを直すと、この画面も読めるようになります。", whys.join(" ／ ")),
                   "kind": "settings", "broken": hit.iter().map(|(n, _)| *n).collect::<Vec<_>>()}),
        ))
    }
}

/// ダッシュボードの数える係が使う節の全部（設備の木・設備グループの選べる設備・元の決まらない問い合わせ）
pub const DASH_ALL: [&str; 5] = ["lot_list", "dash", "sources", "work", "shifts"];

/// 道が使う束の節（版 3.102.0。tests/fixtures/bundle_cases.json の routes と同じ）。conv は計算列の式が変換表を引くか。
/// 版 3.112.0（作った後の採点の割れ 4）: その道が本当に使う節だけ（前は品質・作業実績・データ元の一覧がデータ元の節や品質の節も要り、
/// 1 つの段の壊れでほかの一覧まで断った）。データ元の節が組めないときの品質・作業実績の一覧は、データ元の行の決め（ロット番号の列）を既定で読む
pub fn sections_for(path: &str, conv: bool) -> Vec<&'static str> {
    let mut v: Vec<&'static str> = if path.starts_with("/api/lotlist") {
        vec!["lot_list"]
    } else if path.starts_with("/api/worklog") {
        vec!["work", "shifts"]
    } else if path.starts_with("/api/src/") || path == "/api/dashboard/sources" {
        vec!["sources"]
    } else if path.starts_with("/api/dashboard/") {
        DASH_ALL.to_vec()
    } else {
        vec![]
    };
    if conv && !v.is_empty() {
        v.push("conversions");
    }
    v
}

/// 元（"lot"・"work"・"src:キー"・データ元のキー）が使う節（版 3.112.0。割れ 4）。分からない元は全部
pub fn sections_of_source(src: &str) -> Vec<&'static str> {
    match src {
        "lot" => vec!["dash", "lot_list"],
        "work" => vec!["dash", "work", "shifts"],
        "" => DASH_ALL.to_vec(),
        _ => vec!["dash", "sources"],
    }
}

/// ダッシュボードのパネルの問い合わせ（本文）が使う節（版 3.112.0。割れ 4）: パネルと合わせる別のデータの元（"source" の字）ごとの節の和。
/// 元が書いていない・本文が読めないときは全部。計算列の式が変換表を引けば変換表も
pub fn sections_for_body(body: &[u8]) -> Vec<&'static str> {
    fn walk(v: &Value, out: &mut Vec<String>) {
        match v {
            Value::Object(m) => {
                for (k, x) in m {
                    match (k.as_str(), x) {
                        ("source", Value::String(s)) => out.push(s.clone()),
                        _ => walk(x, out),
                    }
                }
            }
            Value::Array(a) => a.iter().for_each(|x| walk(x, out)),
            _ => {}
        }
    }
    let mut srcs = vec![];
    if let Ok(v) = serde_json::from_slice::<Value>(body) {
        walk(&v, &mut srcs);
    }
    if srcs.is_empty() {
        srcs.push(String::new());
    }
    let mut need: Vec<&'static str> = vec![];
    for s in &srcs {
        for n in sections_of_source(s) {
            if !need.contains(&n) {
                need.push(n);
            }
        }
    }
    need.sort_by_key(|n| DASH_ALL.iter().position(|x| x == n).unwrap_or(9));
    if uses_conv("", body) {
        need.push("conversions");
    }
    need
}

/// 問い合わせ（引数・本文）が計算列の式で変換表（conv）を引くか
fn uses_conv(query: &str, body: &[u8]) -> bool {
    let q = lotlist::parse_query(query).into_iter().any(|(_, v)| v.contains("conv("));
    q || String::from_utf8_lossy(body).contains("conv(")
}

/// 試験だけが束を差し込む口（版 3.112.0）。窓（main.rs）はこの口を持たない: 試験の組み立て（cfg(test)・Cargo.toml の dev-dependencies が
/// 入れる feature "testing"）にだけある。束を組む係（set_bundle）の無い Lot にだけ効く（係があれば窓が組む）。
/// 窓が束をほかに尋ねた前の口（AskSettings・main.rs の lot_settings・ask_update_settings）は版 3.112.0 で消した
#[cfg(any(test, feature = "testing"))]
pub mod given {
    use serde_json::Value;
    use std::cell::Cell;
    type F = dyn Fn() -> Result<Value, String>;
    thread_local! { static ASK: Cell<Option<*const F>> = const { Cell::new(None) }; }

    /// f の間だけ、この糸の Lot が束を ask から読む（束を組む係が無い Lot だけ）
    pub fn with<T>(ask: &dyn Fn() -> Result<Value, String>, f: impl FnOnce() -> T) -> T {
        struct Reset(Option<*const F>);
        impl Drop for Reset {
            fn drop(&mut self) {
                ASK.with(|a| a.set(self.0));
            }
        }
        // SAFETY: ask は f の間だけ生きている。指す物は同じ糸の f の中でだけ読み、抜けるとき（panic でも）前の値へ戻す
        let p: *const F = unsafe { std::mem::transmute::<*const (dyn Fn() -> Result<Value, String> + '_), *const F>(ask) };
        let _r = Reset(ASK.with(|a| a.replace(Some(p))));
        f()
    }

    pub(crate) fn ask() -> Option<Result<Value, String>> {
        // SAFETY: with の中（指す物が生きている間）だけ Some
        ASK.with(|a| a.get()).map(|p| unsafe { (*p)() })
    }
}

pub struct Lot {
    cache_dir: PathBuf,
    lists: Lists,
    mirror: Mutex<Option<Arc<DbMirror>>>,
    settings: Mutex<Option<(Instant, Settings)>>,
    tables: Mutex<Option<(String, Arc<Tables>)>>,
    /// ダッシュボードのパネルの答えの控え（版 3.62.0。src/dashboard.rs）
    dash: Mutex<dashboard::Cache>,
    /// ダッシュボードのパネルの問い合わせの段（版 3.97.0。src/progress.rs。GET /api/dashboard/progress）
    progress: Arc<crate::progress::Progress>,
    /// 権限の判定と書き込みの門番（版 3.65.0。src/access.rs）。マスタを書いた後（after_write）に覚えを捨てる
    gate: Gate,
    /// 利用状況・使用の履歴・心拍（版 3.71.0。src/presence.rs。書き手は窓の 1 つ）
    presence: Arc<Presence>,
    /// この PC の作業場所（画面の設定の控え ui_state.json・配る版の覚え want.json の置き場）
    local_root: PathBuf,
    /// 設定の束を自分で組む係（版 3.84.0。src/bundle.rs）。窓（main.rs）が入れる。無い・組めないときは答えない（製品では 503）
    bundle: Mutex<Option<Arc<crate::bundle::Builder>>>,
    /// 画面（GET /）を描く係（版 3.85.0。src/page.rs）。型と指紋を覚える
    page: crate::page::Page,
    /// 足すデータ元のキーを作る係（版 3.90.0。既定は sources_write::new_key。突き合わせの試験は焼いた表と同じ並びに差し替える）
    new_key: Mutex<Option<NewKey>>,
    /// 画面（GET /）を描けなかった・既定の形に落とした最後の理由（記録: main.rs が desktop.log に書く）
    page_why: Mutex<String>,
    /// いまの時刻（秒。版 3.91.0: 作業実績の登録の古さ〈mark_stale〉。突き合わせの試験は焼いた表と同じ時刻に差し替える）
    clock: Mutex<Option<Clock>>,
    /// 配布の置き場を写す係（版 3.95.0。src/release_place.rs。このプロセスに 1 つ。写している印はこの PC の作業場所の release_move.json）
    release: crate::release_place::Mover,
    /// LotDsp の係（版 3.98.0。src/lotdsp.rs・lotdsp_direct.rs。見えない Edge・錠・中止・学びの覚えはこのプロセスに 1 つ）
    pub lotdsp: Arc<crate::lotdsp::Lotdsp>,
}

/// いまの時刻（秒）を答える係
pub type Clock = Arc<dyn Fn() -> f64 + Send + Sync>;

/// 足すデータ元のキーを作る係
pub type NewKey = Arc<dyn Fn() -> String + Send + Sync>;

thread_local! {
    /// いま答えている問い合わせが読む道（GET・HEAD）か（版 3.118.0 の作った後の採点の割れ 1。handle_body が置き、me_read が見る）
    static READING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// 権限の表を読めない（共有も写しも）ときの断り（版 3.118.0 の作った後の採点の割れ 1。前の版と同じ 503 と言葉）
fn me_unreadable(e: &str) -> (u16, Value) {
    (503, json!({"error": e, "kind": "master_unreadable"}))
}

/// 権限の表を読めないときに読む道が続ける me（版 3.118.0 の作った後の採点の割れ 1）: 3.117.3 と同じく、出さないタブ無し・
/// 書けない（can_write は偽）。区分は一般ユーザー・マスタ編集は「閲覧のみ」・読めない理由は unreadable
pub fn viewer_me(access: &Value, why: &str) -> Value {
    let who = access.get("who").and_then(Value::as_object).cloned().unwrap_or_default();
    let mut f = crate::access::flags(
        &[],
        who.get("login").and_then(Value::as_str).unwrap_or(""),
        who.get("pc").and_then(Value::as_str).unwrap_or(""),
    );
    f.insert("role".into(), json!(crate::access::ROLE_USER));
    f.insert("masterEdit".into(), json!("閲覧のみ"));
    f.insert("hiddenTabs".into(), json!([]));
    let caps = crate::access::capabilities(&f);
    let mut out = who;
    out.insert("rows".into(), json!([]));
    out.insert("flags".into(), Value::Object(f));
    out.insert("caps".into(), caps);
    out.insert("revoked".into(), Value::Null);
    out.insert("unreadable".into(), json!(why));
    Value::Object(out)
}

/// 断りの答え（Err）なら、その答えで受け口を抜ける（受け口の戻りは Option<(状態, 答え)>）
macro_rules! or_answer {
    ($e:expr) => {
        match $e {
            Ok(v) => v,
            Err(r) => return Some(r),
        }
    };
}

/// 受け口が権限（me）を決める決め方（版 3.143.0。採点「リファクタリングの計画」の first_fixes 2）。前は 20 の受け口が
/// 「書く道は権限の表を読み直す → me → 門番」を同じ順で手で書き、読み直しを忘れた受け口があった（設備・ロールのマスタ・結合を試す道。
/// 権限を下げた直後の 2 秒は、覚えた前の権限で書けた）。決める順は Lot::me_for の 1 か所
#[derive(Clone, Copy, Default)]
struct Rule<'a> {
    /// 書く道: 決める前に権限の表を読み直す（覚えた権限で書かない）
    writes: bool,
    /// 読む道でも、権限の表を読めなければ理由つきの 503（me_strict の道。読めないとき閲覧のみで続けない）
    strict: bool,
    /// 書き込みの門番（access::guard）に通す道（method, path）
    guard: Option<(&'a str, &'a str)>,
}

impl<'a> Rule<'a> {
    fn read() -> Rule<'a> {
        Rule::default()
    }

    fn writes(writes: bool) -> Rule<'a> {
        Rule { writes, ..Rule::default() }
    }

    fn strict(self) -> Rule<'a> {
        Rule { strict: true, ..self }
    }

    fn guarded(self, method: &'a str, path: &'a str) -> Rule<'a> {
        Rule { guard: Some((method, path)), ..self }
    }
}

impl Lot {
    pub fn new(cache_dir: PathBuf) -> Lot {
        // 全列の検索の索引の置き場（版 3.66.0。src/search_index.rs。写しの係の片付けとぶつからない下のフォルダ）
        crate::search_index::set_dir(cache_dir.join("search_index"));
        let local_root = cache_dir.parent().map(PathBuf::from).unwrap_or_else(|| cache_dir.clone());
        Lot {
            release: crate::release_place::Mover::new(Some(local_root.join("release_move.json"))),
            lotdsp: Arc::new(crate::lotdsp::Lotdsp::new(
                local_root.clone(),
                crate::lotdsp_direct::Direct::new(
                    Box::new(crate::lotdsp_direct::RealLaunch),
                    crate::lotdsp_direct::system_clock(),
                    Arc::new(|s| std::thread::sleep(Duration::from_secs_f64(s.max(0.0)))),
                ),
            )),
            presence: Arc::new(Presence::new(local_root.clone(), presence::system_clock())),
            local_root,
            lists: Lists::new(&cache_dir),
            cache_dir,
            mirror: Mutex::default(),
            settings: Mutex::default(),
            tables: Mutex::default(),
            dash: Mutex::default(),
            progress: Arc::default(),
            gate: Gate::default(),
            bundle: Mutex::default(),
            page: crate::page::Page::default(),
            new_key: Mutex::default(),
            page_why: Mutex::default(),
            clock: Mutex::default(),
        }
    }

    /// 足すデータ元のキーの作り方を差し替える（試験: 焼いた表と同じ並び）
    #[cfg(any(test, feature = "testing"))]
    pub fn set_new_key(&self, f: NewKey) {
        *self.new_key.lock().unwrap() = Some(f);
    }

    /// いまの時刻の係を差し替える（試験: 焼いた表と同じ時刻）
    #[cfg(any(test, feature = "testing"))]
    pub fn set_clock(&self, f: Clock) {
        *self.clock.lock().unwrap() = Some(f);
    }

    fn now(&self) -> f64 {
        match self.clock.lock().unwrap().clone() {
            Some(f) => f(),
            None => std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0),
        }
    }

    /// 作業実績の登録の 6 本（版 3.91.0。src/worklog_write.rs）を窓が受ける。フォルダの中身は一覧の段取りと同じ覚え（lists.found_fresh）、
    /// 書く道は権限を読み直して門番に通し、窓の書く係で書く。書いたら一覧の設定（作業実績の行）と権限の覚えを捨てる。組めない・窓が答えない形は None
    fn worklog_route(
        &self,
        method: &str,
        path: &str,
        route: crate::worklog_write::Route,
        query: &str,
        body: &[u8],
    ) -> Option<(u16, Value)> {
        use crate::worklog_write::{Route, NAME};
        // 窓が束を組める形だけ（データ元の書く道と同じ）。束の材料を組めない形は 答えない（製品では 503）
        let builder = self.bundle.lock().unwrap().clone()?;
        let inp = builder.inputs().ok()?;
        for name in [NAME, "path_settings"] {
            inp.check(name).ok()?;
        }
        // 作業実績の節が組めなければ理由つきで断る（版 3.112.0 の作った後の採点の割れ 1）
        if let Some(r) = self.refused(&["work"]) {
            return Some(r);
        }
        let s = self.settings().ok()?;
        let work = &s.lists["work"];
        if !s.access.is_object() || !work.is_object() {
            return None;
        }
        let writes = !matches!(route, Route::Get | Route::Files);
        let me = or_answer!(self.me_for(&s.access, Rule::writes(writes).guarded(method, path)));
        let place = crate::access::Place::from_json(&s.access["place"]);
        let rows = place.rows(NAME).ok()?;
        let store = self.store_for(&s.access)?;
        let (folder, pattern) = (work["folder"].as_str()?.to_string(), work["pattern"].as_str()?.to_string());
        let cx = crate::worklog_write::Ctx {
            rows: &rows,
            work,
            found: &|fresh| self.lists.found_fresh(&folder, &pattern, fresh),
            can_edit: crate::access::can_write(&me, NAME),
            now: self.now(),
            new_key: &|| match self.new_key.lock().unwrap().clone() {
                Some(f) => Some(f()),
                None => crate::worklog_write::new_key(),
            },
            unreadable: place.share_problem(NAME),
            same_columns: &|key, file| self.lists.work_same_columns(key, &folder, file),
        };
        let before = if writes { self.places() } else { vec![] };
        let (status, v) = crate::worklog_write::handle(&store, route, query, body, &cx)?;
        if writes && (200..300).contains(&status) {
            self.invalidate(); // 一覧の設定（作業実績の行・設備の名前）を次の問い合わせで組み直す
            self.keep_tables(&store, &before);
            self.gate.forget();
        }
        Some((status, v))
    }

    /// 変換表の 8 本（版 3.93.0。src/conversions_write.rs）を窓が受ける。材料は窓の束の材料（名乗り・置き場）、
    /// 書く道は権限を読み直して門番に通し、窓の書く係で書く。書いたら一覧の設定（式の conv の表・画面の埋める物）を捨てる
    /// （外から書いたときの after_write と同じ。書けずに断った答えでも、取り込みは前の書き込みが残りうるので捨てる）。
    /// 組めない・窓が答えない形は None（答えない。製品では 503）
    fn conversions_route(
        &self,
        method: &str,
        path: &str,
        route: crate::conversions_write::Route,
        query: &str,
        body: &[u8],
    ) -> Option<(u16, Value)> {
        use crate::conversions_write::Route;
        let builder = self.bundle.lock().unwrap().clone()?;
        let inp = builder.inputs().ok()?;
        let access = json!({"who": inp.who, "place": inp.place});
        let writes = !matches!(route, Route::List | Route::Export);
        let me = or_answer!(self.me_for(&access, Rule::writes(writes).guarded(method, path)));
        let store = self.store_for(&access)?;
        let place = crate::access::Place::from_json(&inp.place);
        let (status, v) = crate::conversions_write::handle(&store, &me, &place, route, query, body)?;
        if writes {
            self.invalidate(); // 一覧の設定（変換表の表と版の印）を次の問い合わせで組み直す
        }
        Some((status, v))
    }

    /// 設備グループの 4 本（版 3.94.0。src/equipgroups_write.rs）を窓が受ける。材料は変換表と同じ（窓の束の材料: 名乗り・置き場）。
    /// 選べる設備（実際に出てくる設備）は設備の木と同じ dashboard::equipment_seen で数える（作業実績の設備〈表示しない設備も〉と設備マスタは
    /// 置き場から読み、データ元の設備の列はダッシュボードの数え方で数える）。書いたら一覧の設定（ダッシュボードの設備グループ）を捨てる。
    /// 組めない・窓が答えない・選べる設備を数えられない形は None（答えない。製品では 503）
    fn equipgroups_route(
        &self,
        method: &str,
        path: &str,
        route: crate::equipgroups_write::Route,
        query: &str,
        body: &[u8],
    ) -> Option<(u16, Value)> {
        use crate::equipgroups_write::Route;
        let builder = self.bundle.lock().unwrap().clone()?;
        let inp = builder.inputs().ok()?;
        let access = json!({"who": inp.who, "place": inp.place});
        let writes = route != Route::List;
        let me = or_answer!(self.me_for(&access, Rule::writes(writes).guarded(method, path)));
        let store = self.store_for(&access)?;
        let place = crate::access::Place::from_json(&inp.place);
        // 作業実績の設備（work_log.ordered の順・表示しない設備も）→ 設備マスタ（行の順）。名前は Python の str(v or "")（並び・表は
        // repr の字〈['X']〉・大きな数は桁のまま。版 3.108.0。前は並び・表・大きな数なら任せた）
        let known = || -> Option<Vec<(String, &'static str)>> {
            let work = place.rows("work_log_files").ok()?;
            let equip = place.rows("equipment_master").ok()?;
            let mut out = vec![];
            for (rows, from) in [(crate::bundle::work_order(work.iter().collect())?, "作業実績"), (equip.iter().collect(), "設備マスタ")]
            {
                for r in rows {
                    let n = r.get("設備名").filter(|v| worksum::truthy(v));
                    out.push((n.map(worksum::py_str).unwrap_or_default(), from));
                }
            }
            Some(out)
        };
        let refusal: std::cell::RefCell<Option<(u16, Value)>> = std::cell::RefCell::new(None);
        let seen = || -> Option<Vec<Value>> {
            let known = known()?;
            // 選べる設備はデータ元の設備の列をダッシュボードの数え方で数える: その節が組めなければ理由つきで断る（版 3.112.0 の作った後の
            // 採点の割れ 1。数えるときだけ見る: 道の初めに束を組むと、前の版が置かない歩で共有に最初の版を置いてしまう）
            if let Some(r) = self.refused(&DASH_ALL) {
                *refusal.borrow_mut() = Some(r);
                return None;
            }
            self.with_dash(&DASH_ALL, |cx| dashboard::equipment_seen(cx, &known))
        };
        let r = crate::equipgroups_write::handle(&store, &me, &place, route, query, body, &seen);
        if let Some(x) = refusal.borrow_mut().take() {
            return Some(x);
        }
        // 窓が答えない形で、数える材料の節が組めないなら理由つきで断る（中身へ回さない）
        let Some((status, v)) = r else { return self.refused(&DASH_ALL) };
        if writes {
            self.invalidate(); // 一覧の設定（ダッシュボードの設備グループ）を次の問い合わせで組み直す
        }
        Some((status, v))
    }

    /// 設定の束を窓が組む（版 3.84.0）。入れると、束は窓が組み、組めない形は答えない（製品では 503）
    pub fn set_bundle(&self, b: crate::bundle::Builder) {
        *self.bundle.lock().unwrap() = Some(Arc::new(b));
        self.invalidate();
    }

    /// 起動の初期値（版 3.110.0。src/seeds.rs。係は窓の 1 つ: shell::SERVES に seeds）。束の材料で置き場を決め（引っ越しの印を
    /// たどった後）、種まきと同じ書く係（master_store::shared_store）で当てる。
    /// 束の材料を組めなければ当てずに次の起動へ（理由を返す）。wait は錠を待つ間（main.rs の裏の糸は 1 秒眠る。試験は数えるだけ）
    pub fn run_seeds(&self, wait: &dyn Fn(std::time::Duration)) -> Result<crate::seeds::Outcome, String> {
        let b = self.bundle.lock().unwrap().clone().ok_or_else(|| "束の材料がありません".to_string())?;
        // 置き場の材料だけを読む（版 3.110.0 の作った後の採点の割れ 2: 束を組めない配った設定〈NaN・Infinity・大きな整数〉でも当てる。
        // 前は束の失敗で当てなかった）
        let (who, place) = b.place_inputs().map_err(|e| format!("マスタの置き場を読めません（{}）", e.why))?;
        // 念のため（割れ 1）: 置き場に引っ越しの印が残り、引っ越し先のフォルダがあるのにまだ前の置き場なら当てない（次の起動へ）。
        // 引っ越し先に届かない印は、窓も前の版もたどらずに前の置き場を使い続けるので、そのまま当てる
        let share = place["shareDir"].as_str().unwrap_or("");
        let moved = std::fs::read(std::path::Path::new(share).join(crate::master_place::MOVED_FILENAME))
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .and_then(|m| m["to"].as_str().map(str::to_string))
            .filter(|to| !to.trim().is_empty() && std::path::Path::new(to.trim()).is_dir() && to.trim() != share);
        if let (false, Some(to)) = (share.is_empty(), moved) {
            return Err(format!("引っ越しの印のある置き場（{share} → {to}）には当てません（次の起動で引っ越し先に当てます）"));
        }
        let store = crate::master_store::shared_store(&json!({"who": who, "place": place}))
            .ok_or_else(|| "マスタの置き場が決まりません".to_string())?;
        Ok(crate::seeds::run(&store, wait))
    }

    /// 窓が組んだ束（組めなければ None）。試験だけの口
    #[cfg(any(test, feature = "testing"))]
    pub fn own_bundle(&self) -> Option<Result<Value, &'static str>> {
        let b = self.bundle.lock().unwrap().clone()?;
        Some(b.build().map_err(|e| e.why))
    }

    /// 画面（GET /・HEAD /。版 3.85.0）を窓が描く。束を組む係が無い・画面の型を描けない形は None（答えない。製品では理由を画面の字で 500）。
    /// 窓が読めない埋める物（画面の控え・初期設定・変換表）・組めない束の材料は、前の版と同じ既定の形（空の控え・既定の見せ方・
    /// 空の変換表）に落として描く（画面は開き、画面の JS が心拍を送れる。作った後の採点の指摘 7）。版 3.143.0: 前は中身の様子（ready・starting）
    /// で「中身に描かせる」枝があったが、版 3.119.0 から窓は中身を起こさない（いつも absent）ので、製品が通る枝だけにした
    pub fn page(&self, head: bool) -> Option<crate::page::Html> {
        let why = |w: String| {
            *self.page_why.lock().unwrap() = w;
            None
        };
        let Some(b) = self.bundle.lock().unwrap().clone() else { return why("束を組む係が無い".into()) };
        let profile: Vec<String> = crate::bundle::tables()["uiProfileKeys"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|x| x.as_str().map(String::from))
            .collect();
        // 読めない物は前の版と同じ既定の形に落とす（空の控え・既定の見せ方・空の変換表）
        let fill = |s: Option<Value>, p: Option<Value>, c: Option<Value>| crate::page::Parts {
            ui_state: s.unwrap_or_else(|| json!({"rev": 0, "keys": {}})),
            ui_profile: p.unwrap_or_else(|| json!({"keys": profile, "defaults": {}, "updatedAt": "", "updatedBy": {}})),
            conversions: c.unwrap_or_else(|| json!({"items": [], "revision": null})),
        };
        let ui_state = presence::ui_state::load_exact(&b.env().local);
        let inp = match b.inputs() {
            Ok(i) => i,
            // 束の材料を組めない（配った設定が JSON でない など）: 既定の形で窓が描く（版 3.111.0。画面が開き、画面の JS が心拍を送れる
            // ＝入れ替えた直後の確かめが「環境」の失敗で戻さない。src/boot.rs）
            Err(e) => {
                *self.page_why.lock().unwrap() = format!("束の材料: {}（既定の形で描いた）", e.why);
                return self.page.index(&b.env().program, fill(ui_state, None, None), head);
            }
        };
        // 初期設定・変換表が共有にまだ無ければ、前の版の画面と同じく読むときに最初の版を置く（版 3.105.0。inp.check が Place::seed で置く）
        let ui_profile = inp
            .check("ui_defaults")
            .ok()
            .and_then(|_| inp.rows("ui_defaults").ok())
            .and_then(|r| crate::ui_defaults::profile_of(&r, &profile));
        let conversions = inp
            .check("conversions")
            .ok()
            .and_then(|_| crate::page::conversion_views(&inp.rows("conversions").ok()?, inp.revision("conversions").ok()?).ok());
        let parts = fill(ui_state, ui_profile, conversions);
        let html = self.page.index(&b.env().program, parts, head);
        if html.is_none() {
            return why("画面の型・指紋".into());
        }
        html
    }

    /// 画面を描けなかった・既定の形に落とした最後の理由（記録）
    pub fn page_why(&self) -> String {
        self.page_why.lock().unwrap().clone()
    }

    /// GET /api/config（版 3.85.0）。束を組む係が無い・組めない形は None
    fn config_route(&self) -> Option<(u16, Value)> {
        let b = self.bundle.lock().unwrap().clone()?;
        b.config().ok()
    }

    /// ダッシュボードの数える係の持ち物を組んで f に渡す（POST /api/dashboard/query・GET /api/dashboard/equip-tree）
    fn with_dash<T>(&self, need: &[&str], f: impl FnOnce(&dashboard::Ctx) -> Option<T>) -> Option<T> {
        let s = self.settings().ok()?;
        if s.lists.get("dash").is_none_or(Value::is_null) {
            return None; // 束にダッシュボードの材料が無い（前の版の Python の形）: 答えない（製品では 503）
        }
        // 数える材料の節を組めない（版 3.102.0）: 欠けた材料で数えない（道は呼ぶ側が 503 で断る。設備グループの選べる設備は 答えない（製品では 503））
        if s.broken.as_object().is_some_and(|b| need.iter().any(|n| b.get(*n).is_some_and(|w| w["warn"] != true))) {
            return None;
        }
        let m = self.mirror(&s);
        let lists = self.lists_of(&s)?; // 窓が権限を決められない: 答えない（製品では 503）
        let conf = Conf { v: &lists };
        let q = Quality { mirror: m, table: &s.table, page_size: s.page_size };
        let cx = dashboard::Ctx {
            lists: &self.lists,
            conf: &conf,
            q: &q,
            now: dashboard::now_of(&conf),
            conv: &self.tables(&s),
            cache: &self.dash,
            drill: None,
        };
        f(&cx)
    }

    /// 道が使う節のどれかが組めなければ、その答え（503 kind settings・理由つき。版 3.112.0 の作った後の採点の割れ 1: 前はこの形を
    /// 中身へ回し、中身が起きない PC では理由の無い 503 になった）
    fn refused(&self, need: &[&str]) -> Option<(u16, Value)> {
        let s = self.settings().ok()?;
        s.refuse(need)
    }

    /// 置き場の答え（一覧の設定の access）に合わせた書く係（置き場か名乗りが変われば作り直す）
    fn store_for(&self, conf: &Value) -> Option<Arc<Store>> {
        // 置き場と名乗りごとに 1 つの書く係（版 3.105.0 から master_store::shared_store。窓の読み〈access::Place〉が共有にまだ無いマスタを
        // 読むときに、同じ係が種をまく）
        crate::master_store::shared_store(conf)
    }

    /// 権限のマスタを書く 4 本（版 3.68.0。src/access_write.rs）を窓が受ける。権限を読み直して門番に通し、窓の書く係で書く。
    /// me（版 3.118.0 の作った後の採点の割れ 1）: 権限の表を読めないとき、読む道（GET・HEAD）は viewer_me で続け（3.117.3 と同じ）、
    /// 書く道は理由つきの 503 で断る（読めない権限で書かない）
    fn me_read(&self, access: &Value) -> Result<Value, (u16, Value)> {
        match self.gate.me(access) {
            Ok(m) => Ok(m),
            Err(e) if READING.with(|r| r.get()) => Ok(viewer_me(access, &e)),
            Err(e) => Err(me_unreadable(&e)),
        }
    }

    /// me（版 3.118.0 の作った後の採点の割れ 1）: 権限の表を読めないとき、読む道も理由つきの 503（3.117.3 も断った道:
    /// /api/access/me・/api/masters/access・/api/ui-defaults・/api/masters/tabaccess・/api/presence）
    fn me_strict(&self, access: &Value) -> Result<Value, (u16, Value)> {
        self.gate.me(access).map_err(|e| me_unreadable(&e))
    }

    /// 受け口の権限を決める（版 3.143.0。Rule の順: 書く道は権限の表を読み直す → me → 門番）。Err はそのまま答える断り
    /// （権限の表を読めない 503・門番の 403・切断の 403）
    fn me_for(&self, access: &Value, rule: Rule) -> Result<Value, (u16, Value)> {
        if rule.writes {
            self.gate.forget(); // 書く前は、いまの権限の表で決める
        }
        let me = if rule.strict { self.me_strict(access)? } else { self.me_read(access)? };
        if let Some((method, path)) = rule.guard {
            if let Some((status, kind, msg)) = crate::access::guard(method, path, &me) {
                return Err((status, json!({"error": msg, "kind": kind})));
            }
        }
        Ok(me)
    }

    /// 設定の access で権限を決め、書く係・me・置き場を f に渡す（版 3.143.0。行のマスタの受け口: セット・見方・カード・組み方・
    /// ダッシュボード・書式が同じ段を書いていた）。判定の材料（access）が無い・書く係を作れない形は None（製品では 503）
    fn with_store(
        &self,
        rule: Rule,
        f: impl FnOnce(&Store, &Value, &crate::access::Place) -> Option<(u16, Value)>,
    ) -> Option<(u16, Value)> {
        let s = self.settings().ok()?;
        if !s.access.is_object() {
            return None;
        }
        let me = or_answer!(self.me_for(&s.access, rule));
        let place = crate::access::Place::from_json(&s.access["place"]);
        let store = self.store_for(&s.access)?;
        f(&store, &me, &place)
    }

    /// 判定の材料（access）が無い・me を決められないときは None（答えない。製品では 503）
    fn access_write(&self, method: &str, path: &str, route: crate::access_write::Route, query: &str, body: &[u8]) -> Option<(u16, Value)> {
        let s = self.settings().ok()?;
        if !s.access.is_object() || crate::master_rows::unreadable(body) {
            return None;
        }
        let me = or_answer!(self.me_for(&s.access, Rule::writes(true).guarded(method, path)));
        let store = self.store_for(&s.access)?;
        let tabs = crate::access::Place::from_json(&s.access["place"]).rows("tab_access").ok()?;
        let (status, v) = crate::access_write::handle(&store, &me, route, query, body, &tabs)?;
        if (200..300).contains(&status) {
            self.invalidate(); // 一覧の設定（出さないタブ）と権限の覚えを捨てる
            self.gate.forget();
        }
        Some((status, v))
    }

    /// 権限の読む 2 本（版 3.76.0。GET /api/access/me・/api/masters/access）を窓の me から答える（main.rs）。
    /// 判定の材料（access）が無い・中身の版が分からない・me を決められないときは None（答えない。製品では 503）。
    /// 版は心拍・利用状況と同じ元（program の version.py）。版 3.111.0 から中身が生きているかは見ない（中身が止まっても、
    /// 窓が決めた me で出さないタブ・権限の札・マスタ管理の入口を描く。前は止まると 503 になり、画面が出さないタブを出した）
    pub fn access_read(&self, method: &str, path: &str) -> Option<(u16, Value)> {
        let route = crate::access::read_route(method, path)?;
        let s = self.settings().ok()?;
        if !s.access.is_object() {
            return None;
        }
        let version = self.presence.app_version();
        if version.is_empty() {
            return None;
        }
        let me = or_answer!(self.me_for(&s.access, Rule::read().strict()));
        Some((200, crate::access::read_answer(route, &me, &version)))
    }

    /// 勤務体系の 4 本（版 3.75.0。src/shifts_write.rs）を窓が受ける。書く道は権限を読み直して門番に通し、窓の書く係で書く。
    /// 判定の材料（access）が無い・me を決められない・マスタを読めない・窓が答えない形は None（答えない。製品では 503）
    fn shifts_route(&self, method: &str, path: &str, route: crate::shifts_write::Route, query: &str, body: &[u8]) -> Option<(u16, Value)> {
        // 勤務体系のファイルが読めない（節が組めない）: 理由つきで断る（版 3.112.0 の作った後の採点の割れ 1。前は中身へ回した）
        if let Some(r) = self.refused(&["shifts"]) {
            return Some(r);
        }
        let s = self.settings().ok()?;
        if !s.access.is_object() {
            return None;
        }
        let writes = route != crate::shifts_write::Route::List;
        let me = or_answer!(self.me_for(&s.access, Rule::writes(writes).guarded(method, path)));
        let place = crate::access::Place::from_json(&s.access["place"]);
        let read = || -> Option<crate::shifts_write::Read> {
            Some(crate::shifts_write::Read {
                shifts: place.rows_all(crate::shifts_write::NAME).ok()?,
                work_logs: place.rows("work_log_files").ok()?,
                unreadable: place.share_problem(crate::shifts_write::NAME),
            })
        };
        let store = self.store_for(&s.access)?;
        let (status, v) = crate::shifts_write::handle(&store, &me, route, query, body, &read()?, &read)?;
        if writes && ((200..300).contains(&status) || v["saved"] == json!(true)) {
            self.invalidate(); // 一覧の設定（勤務体系を直せるか・作業実績のまとめの直）を捨てる（書いて読み直せなかった 503 も）
        }
        Some((status, v))
    }

    /// 読めない行を何行目かで消す道（版 3.108.0。master_rows::rows_delete。前の版と同じ答え・言葉）。
    /// 門番は道のマスタの名前で見る（access::guard）。判定の材料が無い・me を決められないときは None（答えない。製品では 503）
    fn rows_route(&self, method: &str, path: &str, name: &str, row: &str, query: &str) -> Option<(u16, Value)> {
        let s = self.settings().ok()?;
        if !s.access.is_object() {
            return None;
        }
        or_answer!(self.me_for(&s.access, Rule::writes(true).guarded(method, path)));
        let store = self.store_for(&s.access)?;
        let answer = crate::master_rows::rows_delete(&store, name, row, query)?;
        if answer.0 == 200 {
            self.invalidate(); // 一覧の設定（束の材料）を次の問い合わせで組み直す
            self.gate.forget();
            // 参照先・実績の設備の行を消した: 品質の写しの当て直しと実績のフォルダの覚えを捨てる（参照先を書いた後の後始末と同じ。
            // 版 3.108.0 の作った後の採点の割れ 5: 前は覚えを捨てず、消した直後の読みが古かった）
            if name == "path_settings" || name == "work_log_files" {
                self.lists.forget_listing();
            }
            if name == "path_settings" {
                self.warm();
            }
        }
        Some(answer)
    }

    /// 設備・ロールのマスタの 8 本（版 3.77.0。src/equip_write.rs）を窓が受ける。書く道は権限を読み直して門番に通し、窓の書く係で書く
    /// （版 3.143.0: 前は書く前に読み直さず、権限を下げた直後の 2 秒は覚えた前の権限で書けた）。
    /// 判定の材料（access）が無い・me を決められない・マスタを読めない・窓が答えない形は None（製品では 503）
    fn equip_route(&self, method: &str, path: &str, route: crate::equip_write::Route, query: &str, body: &[u8]) -> Option<(u16, Value)> {
        let s = self.settings().ok()?;
        if !s.access.is_object() {
            return None;
        }
        or_answer!(self.me_for(&s.access, Rule::writes(method != "GET").guarded(method, path)));
        let rows = crate::access::Place::from_json(&s.access["place"]).rows_all(route.kind().name()).ok()?;
        let store = self.store_for(&s.access)?;
        let (status, v) = crate::equip_write::handle(&store, route, query, body, &rows)?;
        if method != "GET" && (200..300).contains(&status) {
            self.invalidate(); // 一覧の設定（設備名の読み替え）を捨てる（外から書いたときの after_write と同じ）
        }
        Some((status, v))
    }

    /// 一覧の表示の初期設定の 2 本（版 3.78.0。src/ui_defaults.rs）を窓が受ける。置けるのは開発者だけ（route が見る。門番の外）。
    /// 判定の材料（access）・範囲の名前が無い・me を決められない・置き場を読めない・窓が答えない形は None（答えない。製品では 503）
    fn ui_defaults_route(&self, route: crate::ui_defaults::Route, body: &[u8]) -> Option<(u16, Value)> {
        let s = self.settings().ok()?;
        let profile = s.ui_profile_keys.clone()?;
        if !s.access.is_object() {
            return None;
        }
        let me = or_answer!(self.me_for(&s.access, Rule::writes(route == crate::ui_defaults::Route::Put).strict()));
        let rows = crate::access::Place::from_json(&s.access["place"]).rows(crate::ui_defaults::NAME).ok()?;
        let store = self.store_for(&s.access)?;
        crate::ui_defaults::handle(&store, &me, route, body, &rows, &profile)
    }

    /// ダッシュボードのセットの 4 本（版 3.79.0。src/dash_sets.rs）。設定・権限・置き場が無い・窓が答えない形は None（答えない。製品では 503）
    fn dash_sets_route(&self, route: crate::dash_sets::Route, query: &str, body: &[u8]) -> Option<(u16, Value)> {
        self.with_store(Rule::writes(route != crate::dash_sets::Route::List), |store, me, place| {
            crate::dash_sets::answer(store, me, route, query, body, place)
        })
    }

    /// 一覧の見方の 5 本（版 3.129.0。src/view_presets.rs）。行の決まりはセットと同じ（preset_rows）。差の道（plan）は置き場を読まない
    fn views_route(&self, route: crate::view_presets::Route, query: &str, body: &[u8]) -> Option<(u16, Value)> {
        if route == crate::view_presets::Route::Plan {
            return Some(crate::view_presets::plan_answer(body));
        }
        self.with_store(Rule::writes(!matches!(route, crate::view_presets::Route::List)), |store, me, place| {
            crate::view_presets::answer(store, me, route, query, body, place)
        })
    }

    /// ダッシュボードの 5 本（版 3.82.0。src/dashboards_write.rs）。書けるかは範囲で決める（セットと同じ。門番の外）
    fn dashboards_route(&self, route: crate::dashboards_write::Route, query: &str, body: &[u8]) -> Option<(u16, Value)> {
        self.with_store(Rule::writes(route != crate::dashboards_write::Route::List), |store, me, place| {
            crate::dashboards_write::answer(store, me, route, query, body, place)
        })
    }

    /// 集計表・グラフの組み方のプリセットの 5 本（版 3.81.0。src/pivot_presets.rs）。書けるかは範囲で決める（セットと同じ。門番の外）
    fn presets_route(&self, route: crate::pivot_presets::Route, query: &str, body: &[u8]) -> Option<(u16, Value)> {
        self.with_store(Rule::writes(route != crate::pivot_presets::Route::List), |store, me, place| {
            crate::pivot_presets::answer(store, me, route, query, body, place)
        })
    }

    /// カードの設計の 4 本（版 3.80.0。src/card_forms.rs）。書けるかは範囲で決める（セットと同じ。門番の外）
    fn cards_route(&self, route: crate::card_forms::Route, query: &str, body: &[u8]) -> Option<(u16, Value)> {
        self.with_store(Rule::writes(route != crate::card_forms::Route::List), |store, me, place| {
            crate::card_forms::answer(store, me, route, query, body, place)
        })
    }

    /// 共有の書式の 4 本（版 3.80.0。src/formats_write.rs）。書くのは門番（現場のマスタと同じ権限）を通す。設定・権限・置き場が無い・
    /// 窓が答えない形は None（答えない。製品では 503）
    fn formats_route(
        &self,
        method: &str,
        path: &str,
        route: crate::formats_write::Route,
        query: &str,
        body: &[u8],
    ) -> Option<(u16, Value)> {
        let rule = Rule::writes(route != crate::formats_write::Route::List).guarded(method, path);
        self.with_store(rule, |store, me, place| crate::formats_write::answer(store, me, route, query, body, place))
    }

    /// データ元の並び（版 3.87.0。GET /api/sources: src/sources_list.rs）。窓の束を組めない・権限や置き場を決められない・
    /// 前の版と同じに組めない形は None（答えない。製品では 503）。スケジュールのカードは窓の係の状態から（版 3.102.0: 前は設定を組めないとき中身に
    /// 尋ね、中身が起きていなければ写しの様子が黙って消えた。いまは組めない理由を cardWhy に添える）
    /// 名乗り・置き場・設定は、この道が読む材料（Builder::inputs）から取る（束全体を組めない PC〈共有にまだ設備マスタなどの最初の版が
    /// 無い〉でも答える。束の答えと、この道で読んだ並びの 2 つの時点を混ぜない）
    pub fn sources_list(&self) -> Option<(u16, Value)> {
        let builder = self.bundle.lock().unwrap().clone()?;
        let inp = builder.inputs().ok()?;
        let s = self.settings().ok()?;
        // データ元の節が組めなければ理由つきで断る
        if let Some(r) = s.refuse(&["sources"]) {
            return Some(r);
        }
        let access = json!({"who": inp.who, "place": inp.place});
        let me = self.gate.me(&access).unwrap_or_else(|e| viewer_me(&access, &e)); // 読む道（main.rs が直に呼ぶ）
        let store = self.store_for(&access)?;
        // スケジュールのカード（版 3.96.0）: 窓の係の状態のファイルから（前の版と同じ所を読む）
        let cfg = crate::schedule::Cfg::from_section(inp.eff.get("schedule"));
        let own = || {
            Some(match &cfg {
                Ok(c) => self.lists.sched.card(c),
                Err(why) => json!({"mirror": null, "cardWhy": format!("スケジュールの設定を組めません（{why}）")}),
            })
        };
        let live = crate::sources_list::Live {
            lot: self.mirror.lock().unwrap().clone(),
            cache: self.cache_dir.clone(),
            src: &self.lists.src,
            joins: self.cache_dir.join("joins"),
            card: &own,
        };
        crate::sources_list::answer(&inp, &me, &store, &live).map(|v| (200, v))
    }

    /// 元ごとの場所と表（版 3.173.0。keep_tables）: 品質・足したデータ元（ファイル）・作業実績の設備の、場所・登録の表・この PC の写しで
    /// 読んでいる表（登録の表が空のときだけ尋ねる）。設定を組めなければ空
    fn places(&self) -> Vec<Held> {
        let Ok(s) = self.settings() else { return vec![] };
        let str_of = |v: &Value| v.as_str().unwrap_or("").to_string();
        let read = |m: Option<Arc<DbMirror>>, table: &str| {
            if table.is_empty() {
                m.map(|m| m.copy_table()).unwrap_or_default()
            } else {
                String::new()
            }
        };
        let mut out = vec![Held {
            kind: HeldKind::Lot,
            key: String::new(),
            place: s.source.clone(),
            table: s.table.clone(),
            read: read(self.mirror.lock().unwrap().clone(), &s.table),
        }];
        let files = s.lists["sources"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|x| x["kind"] == "file" && str_of(&x["api"]).starts_with("/api/src/"));
        for x in files {
            let (key, table) = (str_of(&x["key"]), str_of(&x["table"]));
            out.push(Held { kind: HeldKind::Src, read: read(self.lists.src.peek(&key), &table), key, place: str_of(&x["place"]), table });
        }
        for r in s.lists["work"]["rows"].as_array().into_iter().flatten() {
            let (key, table) = (str_of(&r["キー"]), str_of(&r["表"]));
            out.push(Held {
                kind: HeldKind::Work,
                read: read(self.lists.work.peek(&key), &table),
                key,
                place: str_of(&r["ファイル名"]),
                table,
            });
        }
        out
    }

    /// 元の場所を替えて保存したとき、登録の表が空のままなら、この PC が前の場所で読んでいた表の名を登録に置く（版 3.173.0。採点の指摘 ⑤:
    /// 前の元を読んだことの無い PC でも、Parquet の写しの表の名がファイル名の幹にならず、共有の書式〈表示の書式の 表〉・見え方・カードの形の
    /// 鍵が外れない。データ元の一覧の「表」は「自動」から名に替わって見える）。before は書く前の places
    fn keep_tables(&self, store: &Store, before: &[Held]) {
        if before.iter().all(|b| b.read.is_empty()) {
            return;
        }
        let after = self.places();
        let mut wrote = false;
        for b in before.iter().filter(|b| !b.read.is_empty()) {
            let moved = after.iter().any(|a| a.kind == b.kind && a.key == b.key && a.place != b.place && a.table.is_empty());
            if moved {
                wrote |= match b.kind {
                    HeldKind::Lot => crate::settings_write::keep_table(store, &b.read),
                    HeldKind::Src => crate::sources_write::keep_table(store, &b.key, &b.read),
                    HeldKind::Work => crate::worklog_write::keep_table(store, &b.key, &b.read),
                };
            }
        }
        if wrote {
            self.invalidate();
        }
    }

    /// 参照先の項目の 2 本（版 3.89.0。src/settings_write.rs）を窓が受ける。材料は窓の束の材料（Inputs）、
    /// 書く道は権限を読み直して門番に通し、窓の書く係で書く。書いたら一覧の設定を捨て、品質の元・実績のフォルダを当て直す
    /// （前の版と同じ。更新の置き場は main.rs が更新の係を起こす）。組めない・窓が答えない形は None（答えない。製品では 503）
    pub fn settings_route(&self, route: crate::settings_write::Route, query: &str, body: &[u8]) -> Option<(u16, Value)> {
        use crate::settings_write::{Route, NAME};
        let builder = self.bundle.lock().unwrap().clone()?;
        let inp = builder.inputs().ok()?;
        inp.check(NAME).ok()?;
        let access = json!({"who": inp.who, "place": inp.place});
        let (method, path) = match &route {
            Route::Get => ("GET", "/api/settings".to_string()),
            Route::Put(k) => ("PUT", format!("/api/settings/{k}")),
        };
        or_answer!(self.me_for(&access, Rule::writes(method != "GET").guarded(method, &path)));
        let store = self.store_for(&access)?;
        match route {
            Route::Get => {
                let items = inp.settings_items().ok()?;
                let share = inp.place["shareDir"].as_str().unwrap_or("");
                Some((200, crate::settings_write::get_answer(items, &store, share, &builder.config_file())))
            }
            Route::Put(key) => {
                // 版 3.112.0（作った後の採点の割れ 1）: 段が表でない配った設定にも参照先の行は書く（重ねるときにその段を飛ばすので、
                // 書いた後に重ねて落ちる形は無い。効かないことは束の settingsBroken が言う）
                inp.settings_items().ok()?;
                let rows = crate::access::Place::from_json(&inp.place).rows(NAME).ok()?;
                let before = if key == "lot_list.source" { self.places() } else { vec![] };
                let (status, v) = crate::settings_write::put(&store, &key, query, body, &rows)?;
                if (200..300).contains(&status) {
                    self.invalidate(); // 一覧の設定（元ファイル・間隔・しきい・実績の決まり）を次の問い合わせで組み直す
                    self.keep_tables(&store, &before);
                    match crate::settings_write::after_of(&key) {
                        "lot_list." => self.warm(), // 品質の写しを、起動し直さずに新しい元・間隔へ切り替える（lot_mirror と同じ）
                        "work_log." => self.lists.forget_listing(), // 実績のフォルダ・決まりを変えた → 次は探し直す
                        _ => {}
                    }
                }
                Some((status, v))
            }
        }
    }

    /// 更新と配布の流れの 4 本（版 3.95.0。src/release_place.rs）: GET /api/update/settings・POST /api/release/place/check・move・
    /// GET progress。材料は窓の束の材料。
    /// 束の材料を組めない形は、更新の置き場は理由つきの 503 で断り、move の門番は「権限を読めない」で断る（引っ越しを動かさない）
    pub fn release_route(&self, route: crate::release_place::Route, body: &[u8]) -> Option<(u16, Value)> {
        use crate::release_place::Route;
        if route == Route::Settings {
            // 決まらない形（版 3.112.0 の作った後の採点の割れ 1）: 窓が理由つきで断る（中身へ回さない）
            self.bundle.lock().unwrap().as_ref()?;
            return Some(self.update_settings().map(|v| (200, v)).unwrap_or_else(|| {
                (503, json!({"error": "更新の置き場が決まりません（全員の設定ファイルが読めない・update の段が表でない）。設定ファイルを直すと確かめます。",
                             "kind": "settings"}))
            }));
        }
        let builder = self.bundle.lock().unwrap().clone();
        // 中身のフォルダから相対の道を見る（前の版の今のフォルダ）
        let cwd = builder.as_ref().map(|b| b.env().program.clone()).unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
        let me = || -> Result<Value, String> {
            let b = builder.as_ref().ok_or("設定の束を組む係がありません")?;
            let inp = b.inputs().map_err(|e| format!("配った設定・マスタの置き場を読めません: {}", e.why))?;
            self.gate.forget(); // 置き場を変える前は、いまの権限の表で決める
            self.gate.me(&json!({"who": inp.who, "place": inp.place}))
        };
        crate::release_place::handle(route, body, &me, &self.release, &cwd)
    }

    /// マスタの置き場の 4 本（版 3.101.0。src/master_place.rs）: GET /api/masters/status・place・POST place/check・move。
    /// 材料は窓の書く係（置き場ごとに 1 つ）と束の材料（配った設定の置き場・この PC の作業場所）。束を組めない形・
    /// 窓が答えない形は答えない（製品では 503）。写して切り替えたら、一覧の設定と権限の覚えを捨てる
    /// （次に束を組むとき、この PC の覚え master_share.json から新しい置き場を読む）
    fn place_route(&self, route: crate::master_place::Route, body: &[u8]) -> Option<(u16, Value)> {
        let s = self.settings().ok()?;
        if !s.access.is_object() {
            return None;
        }
        let builder = self.bundle.lock().unwrap().clone()?;
        let store = self.store_for(&s.access)?;
        let local = crate::master_place::Local { configured: builder.configured_dir().ok()?, root: store.local_root().to_path_buf() };
        let cwd = builder.env().program.clone();
        let mv = route == crate::master_place::Route::Move;
        let me = || {
            if mv {
                self.gate.forget(); // 置き場を変える前は、いまの権限の表で決める
            }
            self.gate.me(&s.access)
        };
        let r = crate::master_place::handle(route, body, &store, &local, &me, &cwd)?;
        if mv && r.0 == 200 {
            self.invalidate();
            self.gate.forget();
        }
        Some(r)
    }

    /// 「参照…」の 2 本（版 3.101.0。src/folder_browse.rs）: POST /api/fs/browse・GET /api/fs/places
    fn fs_route(&self, route: crate::folder_browse::Route, body: &[u8]) -> Option<(u16, Value)> {
        let s = self.settings().ok()?;
        if !s.access.is_object() {
            return None;
        }
        let me = || self.gate.me(&s.access);
        let app_paths = || -> Option<Vec<(String, String, String)>> {
            let builder = self.bundle.lock().unwrap().clone()?;
            let inp = builder.inputs().ok()?;
            let text = |v: Option<&Value>| -> Option<String> {
                match v {
                    None | Some(Value::Null) => Some(String::new()),
                    Some(x) if !crate::worksum::truthy(x) => Some(String::new()),
                    Some(Value::String(x)) => Some(x.clone()),
                    Some(x @ (Value::Number(_) | Value::Bool(_))) => Some(crate::worksum::py_str(x)),
                    _ => None,
                }
            };
            let src = text(inp.eff.get("lot_list").and_then(|l| l.get("source")))?;
            let wl = text(inp.eff.get("work_log").and_then(|l| l.get("folder")))?;
            let store = self.store_for(&s.access)?;
            let local = crate::master_place::Local { configured: String::new(), root: store.local_root().to_path_buf() };
            let mut out = vec![
                ("master".into(), "マスタの置き場".into(), store.share_dir().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default()),
                ("quality".into(), "品質データのフォルダ".into(), crate::folder_browse::parent_of(&src)),
                ("worklog".into(), "作業実績のフォルダ".into(), wl),
                // 更新の置き場が決まらない形（版 3.112.0）は候補に出さない（空）
                ("release".into(), "配布の置き場".into(), inp.update_source().unwrap_or_default()),
            ];
            for h in local.history() {
                out.push(("oldmaster".into(), "前のマスタの置き場".into(), text(h.get("dir"))?));
            }
            Some(out)
        };
        crate::folder_browse::handle(route, body, &me, &app_paths)
    }

    /// 参照先の「確かめる」（POST /api/settings/check。版 3.101.0。入口はデータ元の conn/check と同じ builder::check_entry）
    fn settings_check_route(&self, body: &[u8]) -> Option<(u16, Value)> {
        let inp = self.bundle.lock().unwrap().clone()?.inputs().ok()?;
        let need = ["dash", "work"];
        if let Some(r) = self.refused(&need) {
            return Some(r);
        }
        self.with_dash(&need, |cx| {
            let pattern = cx.conf.work().get("pattern").and_then(Value::as_str).unwrap_or("").to_string();
            crate::builder::settings_check(body, &inp.settings, &inp.eff, &pattern)
        })
    }

    /// タブの権限を読む（GET /api/masters/tabaccess。版 3.101.0。src/access_write.rs の tabs_answer）
    fn tabaccess_route(&self) -> Option<(u16, Value)> {
        let s = self.settings().ok()?;
        if !s.access.is_object() {
            return None;
        }
        // データ元のタブの並びはデータ元の節（組めなければ理由つきで断る。版 3.112.0）
        if let Some(r) = self.refused(&["sources"]) {
            return Some(r);
        }
        let me = or_answer!(self.me_for(&s.access, Rule::read().strict()));
        let store = self.store_for(&s.access)?;
        let tabs = crate::access::Place::from_json(&s.access["place"]).rows("tab_access").ok()?;
        let parts = self.bundle.lock().unwrap().clone()?.inputs().ok()?.sources_parts().ok()?;
        crate::access_write::tabs_answer(&store, &me, &tabs, &parts.items)
    }

    /// 調べる道具の画面（GET /lotdsp-link。版 3.98.0）。型を描けなければ None（窓は 500 で答える）
    pub fn lotdsp_page(&self, head: bool) -> Option<crate::page::Html> {
        let b = self.bundle.lock().unwrap().clone()?;
        self.page.lotdsp_link(&b.env().program, head)
    }

    /// LotDsp の 9 本の答え（版 3.98.0。src/lotdsp.rs）。材料は窓の束の材料（配った設定・参照先・設備マスタ）
    pub fn lotdsp_route(&self, route: crate::lotdsp::Route, query: &str, body: &[u8]) -> (u16, Value) {
        let builder = self.bundle.lock().unwrap().clone();
        let inputs = || -> Result<crate::lotdsp::Inputs, String> {
            let b = builder.as_ref().ok_or("設定の束を組む係がありません")?;
            let (app, eff, equipment) = b.lotdsp_inputs().map_err(str::to_string)?;
            Ok(crate::lotdsp::Inputs { app, eff, equipment })
        };
        let t0 = Instant::now();
        let clock = move || t0.elapsed().as_secs_f64();
        self.lotdsp.handle(route, query, body, &inputs, &clock)
    }

    /// GET /api/update/settings の答え（版 3.95.0。更新の係・配布の画面と操作〈main.rs〉もここから読む）。束の材料を組めない・
    /// 更新の置き場を前の版と同じ字にできない形は None（答えない。製品では 503）
    /// 版 3.112.0（採点の指摘 1）: 置き場は update.source の段だけで決まり、ほかの段が壊れても配った設定が NaN でも決まる。
    /// None は更新の置き場が決まらない形（配った設定が読めず参照先にも無い・update の段が表でない・マスタの置き場が決まらない）: 更新の係は
    /// 確かめずに控えた置き場を残し（窓の通しの 4d で見つけた: 空の字を答えると控えを空で上書きした）、配布の画面は理由つきで断る
    pub fn update_settings(&self) -> Option<Value> {
        let builder = self.bundle.lock().unwrap().clone()?;
        let inp = builder.inputs().ok()?;
        let source = inp.update_source().ok()?;
        let me = self.gate.me(&json!({"who": inp.who, "place": inp.place}));
        let share = inp.place["shareDir"].as_str().unwrap_or("").to_string();
        Some(crate::release_place::settings_answer(&source, &me, &share))
    }

    /// データ元の書く道の 7 本（版 3.90.0。src/sources_write.rs）を窓が受ける。材料は窓の束の材料（GET /api/sources と同じ並び）、
    /// 書く道は権限を読み直して門番に通し、窓の書く係で書く。書いたら一覧の設定と権限の覚えを捨てる（外から書いたときの after_write と同じ）。
    /// 接続の設定で参照先の項目を書いたときは、参照先を書いたときと同じ後始末（品質の写し・実績のフォルダの覚え）。組めない・窓が答えない形は None
    /// 組む所の読み 7 本（版 3.99.0。src/builder.rs）。None は 答えない（製品では 503）
    pub fn builder_route(&self, method: &str, route: crate::builder::Route, query: &str, body: &[u8]) -> Option<(u16, Value)> {
        use crate::builder::{self, Route as B};
        let qs = lotlist::parse_query(query);
        // その道の元が使う節が組めなければ理由つきで断る（版 3.112.0 の作った後の採点の割れ 1・4）
        let source = qs.iter().find(|(k, _)| k == "source").map(|(_, v)| v.clone()).unwrap_or_default();
        let need: Vec<&'static str> = match &route {
            B::Check => vec![],
            B::SrcColumns(key) | B::ConnCheck(key) => sections_of_source(key),
            B::JoinPreview | B::JsonProbe | B::JsonPreview => vec!["dash", "sources"],
            B::Fields if method == "GET" => sections_of_source(&source),
            B::Fields => sections_for_body(body),
            B::DataColumns => DASH_ALL.to_vec(),
        };
        if let Some(r) = self.refused(&need) {
            return Some(r);
        }
        match route {
            B::Check => builder::check(body),
            B::SrcColumns(key) => self.with_dash(&need, |cx| builder::src_columns(cx, &key)),
            B::ConnCheck(key) => {
                let inp = self.bundle.lock().unwrap().clone()?.inputs().ok()?;
                let parts = inp.sources_parts().ok()?;
                self.with_dash(&need, |cx| {
                    let pattern = cx.conf.work().get("pattern").and_then(Value::as_str).unwrap_or("").to_string();
                    let proxy = builder::use_system_proxy(&inp.eff);
                    builder::conn_check(&builder::ConnInputs { items: &parts.items, pattern, proxy }, &key, body)
                })
            }
            B::JoinPreview => {
                // 書き込みの門番（「試す」は答えのファイルを作るので、データ元を書ける段だけ。版 3.143.0 から書く前に権限を読み直す）
                let inp = self.bundle.lock().unwrap().clone()?.inputs().ok()?;
                let parts = inp.sources_parts().ok()?;
                let access = json!({"who": inp.who, "place": inp.place});
                or_answer!(self.me_for(&access, Rule::writes(true).guarded(method, "/api/sources/join/preview")));
                self.with_dash(&need, |cx| builder::join_preview(cx, &parts.items, body))
            }
            B::JsonProbe | B::JsonPreview => {
                // JSON の列（版 3.120.0）: 読むだけ（分けた表は作らない）。鍵の照らし合わせは設備マスタの設備名
                let inp = self.bundle.lock().unwrap().clone()?.inputs().ok()?;
                let parts = inp.sources_parts().ok()?;
                if route == B::JsonProbe {
                    return self.with_dash(&need, |cx| builder::json_probe(cx, &parts.items, body));
                }
                let place = crate::access::Place::from_json(&inp.place);
                let master: Vec<String> = place
                    .rows("equipment_master")
                    .unwrap_or_default()
                    .iter()
                    .filter_map(|r| r.get("設備名").map(worksum::py_str))
                    .filter(|n| !n.is_empty())
                    .collect();
                self.with_dash(&need, |cx| builder::json_preview(cx, &parts.items, body, &master))
            }
            B::Fields | B::DataColumns => {
                // 待っている間の段（決め 7）: 写した・読んだ設備 n/m を GET /api/dashboard/progress で答える
                let tag = qs.iter().find(|(k, _)| k == "ask").map(|(_, v)| v.clone()).unwrap_or_default();
                let guard = self.progress.begin(&tag, body);
                let r = self.with_dash(&need, |cx| {
                    if route == B::Fields {
                        builder::fields(cx, method == "POST", query, body)
                    } else {
                        builder::data_columns(cx)
                    }
                });
                drop(guard);
                r
            }
        }
    }

    pub fn sources_write_route(
        &self,
        method: &str,
        path: &str,
        route: crate::sources_write::Route,
        query: &str,
        body: &[u8],
    ) -> Option<(u16, Value)> {
        let builder = self.bundle.lock().unwrap().clone()?;
        let inp = builder.inputs().ok()?;
        for name in ["data_sources", "path_settings"] {
            inp.check(name).ok()?;
        }
        // データ元の節が組めなければ理由つきで断る（版 3.112.0 の作った後の採点の割れ 1）
        if let Some(r) = self.refused(&["sources"]) {
            return Some(r);
        }
        let parts = inp.sources_parts().ok()?;
        let access = json!({"who": inp.who, "place": inp.place});
        or_answer!(self.me_for(&access, Rule::writes(true).guarded(method, path)));
        let store = self.store_for(&access)?;
        let place = crate::access::Place::from_json(&inp.place);
        let rows = place.rows(crate::sources_write::NAME).ok()?;
        let ps_rows = place.rows(crate::settings_write::NAME).ok()?;
        let settings = inp.settings.clone();
        let settings_ok = |k: &str| crate::bundle::sections_ok(&settings, k);
        let cx = crate::sources_write::Ctx {
            items: &parts.items,
            rows: &rows,
            ps_rows: &ps_rows,
            new_key: &|| match self.new_key.lock().unwrap().clone() {
                Some(f) => Some(f()),
                None => crate::sources_write::new_key(),
            },
            settings_ok: &settings_ok,
        };
        let before = self.places();
        let done = crate::sources_write::handle(&store, &route, query, body, &cx)?;
        let (status, v) = done.answer;
        if (200..300).contains(&status) {
            self.invalidate(); // 一覧の設定（データ元の並び・場所・結合）を次の問い合わせで組み直す
            self.keep_tables(&store, &before);
            self.gate.forget(); // データ元を書いた: 次の問い合わせで me を読み直す（after_write と同じ）
            match done.setting.as_deref().map(crate::settings_write::after_of) {
                Some("lot_list.") => self.warm(),
                Some("work_log.") => self.lists.forget_listing(),
                _ => {}
            }
        }
        Some((status, v))
    }

    /// 書き込みの道が、一覧の設定（段取りの材料）に効くマスタを変えたか（版 3.60.0。main.rs の after が見て invalidate する）。
    /// 参照先・データ元・作業実績の登録・勤務体系・権限・タブの権限・変換表・マスタの置き場。画面の状態の保存・生存の知らせのような
    /// 頻繁な書き込みでは尋ね直さない
    pub fn changes_settings(method: &str, path: &str, status: u16) -> bool {
        const LIST_MASTERS: &[&str] = &[
            "/api/settings/",
            "/api/sources",
            "/api/masters/worklog",
            "/api/masters/shifts",
            "/api/masters/access",
            "/api/masters/tabaccess",
            "/api/masters/conversions",
            "/api/masters/place",
            "/api/masters/equipment",
            "/api/masters/equipgroups",
            "/api/masters/rows/", // 読めない行を何行目かで消す（版 3.108.0。Python が答えたときも一覧の設定を組み直す）
        ];
        method != "GET" && method != "HEAD" && (200..300).contains(&status) && LIST_MASTERS.iter().any(|p| path.starts_with(p))
    }

    /// 外から（ほかの PC・前の版）マスタを書いたあと: 一覧の設定に効くマスタなら、次の問い合わせで設定を尋ね直し、権限の覚えを捨てる
    /// （版 3.119.0 で前の名前 after_write〈中身が答えたあとの後始末〉から替えた。試験が外からの書き込みを作るときに呼ぶ）
    pub fn after_write(&self, method: &str, path: &str, status: u16) {
        if Self::changes_settings(method, path, status) {
            self.invalidate();
            self.gate.forget();
            // 参照先・データ元の接続を書いた（実績のフォルダ・決まりかもしれない）: フォルダの覚えも捨てる（A → B → A と置き直した 10 秒の内に古い中身を返さない）
            if path.starts_with("/api/settings/") || path.starts_with("/api/sources") || path.starts_with("/api/masters/place") {
                self.lists.forget_listing();
            }
        }
    }

    /// 参照先を保存したとき: 次の問い合わせで設定を尋ね直す。
    pub fn invalidate(&self) {
        *self.settings.lock().unwrap() = None;
    }

    /// 設定の束（版 3.112.0 から窓が組む）。組めない節は束の broken（理由つき。その節の道だけ 503 kind settings）、
    /// 配った設定の段の壊れは settingsBroken。束を組めないのは置き場が決まらない形（配った設定が読めず、この PC の覚えも無い）だけで、
    /// そのときは Err（道は答えず、出さないタブを出さない＝前と同じ fail-closed）。共有にまだ無いマスタを置けず写しも無い節（seed）が
    /// ある束は覚えない（次の問い合わせでまき直す。採点の指摘 5）
    fn settings(&self) -> Result<Settings, String> {
        if let Some((at, s)) = self.settings.lock().unwrap().as_ref() {
            if at.elapsed() < SETTINGS_TTL {
                return Ok(s.clone());
            }
        }
        let Some(b) = self.bundle.lock().unwrap().clone() else {
            // 束を組む係の無い Lot（試験の組み立てだけ: 束を差し込む given）
            #[cfg(any(test, feature = "testing"))]
            if let Some(v) = given::ask() {
                let s = Settings::from_json(&v?);
                *self.settings.lock().unwrap() = Some((Instant::now(), s.clone()));
                return Ok(s);
            }
            return Err("束を組む係がありません".into());
        };
        let mut v = b.build().map_err(|e| e.say())?;
        let seed = v["broken"].as_object().is_some_and(|m| m.values().any(|w| w["seed"] == true));
        // スケジュールの設定（版 3.96.0）: 窓の束の材料の schedule の段（effective_settings と同じ重ね方）
        if let (Ok(inp), Some(l)) = (b.inputs(), v.get_mut("lists").and_then(Value::as_object_mut)) {
            l.insert("scheduleConf".into(), inp.eff.get("schedule").cloned().unwrap_or(Value::Null));
        }
        let s = Settings::from_json(&v);
        if !seed {
            *self.settings.lock().unwrap() = Some((Instant::now(), s.clone()));
        }
        Ok(s)
    }

    /// 段取りの材料（lists）に、窓が決めた権限を重ねた物（版 3.65.1。順 5 の 1 段目 b）: 出さないタブ（hidden）と勤務体系を直せるか
    /// （work.canEditShifts）は、門番と同じ窓の me から決める（判定の元を 1 つに。窓が権限を受け持つとき、束はこの 2 つを決めず null で返す）。
    /// None なら窓は答えない（製品では 503）: 判定の材料（access）があるのに窓が me を決められない（権限の表を読めない）・材料が無く束も
    /// 決めていない（hidden が null）。材料が無く束が決めた値がある（窓が権限を受け持たない前の版の束）ときは、その値のまま
    pub fn lists_of(&self, s: &Settings) -> Option<Value> {
        let mut v = s.lists.clone();
        if !s.access.is_object() {
            let python_decided = v.is_null() || v["hidden"].is_array();
            return python_decided.then_some(v);
        }
        // 版 3.118.0 の作った後の採点の割れ 1: 権限の表を読めないときは、3.117.3 と同じく
        // 出さないタブ無し・勤務体系は直せない、で続ける（前は None で中身へ回し、製品では一覧・作業実績・データ元・ダッシュボードが 503 になった）
        let m = self.gate.me(&s.access).unwrap_or_else(|e| viewer_me(&s.access, &e));
        if let Some(o) = v.as_object_mut() {
            o.insert("hidden".into(), m["flags"]["hiddenTabs"].clone());
            if let Some(w) = o.get_mut("work").and_then(Value::as_object_mut) {
                w.insert("canEditShifts".into(), json!(crate::access::can_write(&m, "shift_patterns")));
            }
        }
        Some(v)
    }

    /// 道に答える前の権限の判定と門番（access::Gate::check）。材料（名乗り・置き場）は一覧の設定と一緒に 10 秒覚える。
    /// 道（path）は百分率符号を戻した物を渡す（前の版も戻してから道を合わせる）
    pub fn access_check(&self, method: &str, path: &str) -> Result<Option<String>, (u16, &'static str, String)> {
        let conf = self.settings().ok().map(|s| s.access).filter(Value::is_object);
        self.gate.check(method, path, conf.as_ref())
    }

    /// 変換表（設定の版が前と同じなら読み解いた表を使い回す）
    fn tables(&self, s: &Settings) -> Arc<Tables> {
        let mut cur = self.tables.lock().unwrap();
        if let Some((rev, t)) = cur.as_ref() {
            if *rev == s.conversions_rev {
                return t.clone();
            }
        }
        let t = Arc::new(Tables::from_json(&s.conversions));
        *cur = Some((s.conversions_rev.clone(), t.clone()));
        t
    }

    /// 設定に合わせた写しの係（無ければ作り、変わっていれば切り替えて、背景の周回を始める）。
    fn mirror(&self, s: &Settings) -> Arc<DbMirror> {
        let mut cur = self.mirror.lock().unwrap();
        // 写しで読む表の決まり（版 3.173.0）: 登録の表（lot_list.table）→ この PC の前の写しで読んでいた表 → ファイル名の幹
        let rule = crate::mirror::TableRule { preferred: s.table.clone(), ..Default::default() };
        let m = match cur.as_ref() {
            Some(m) => {
                let renamed = m.set_table_rule(rule);
                if !m.reconfigure(&s.source, s.refresh_seconds, s.stale_hours) && renamed {
                    m.wake(); // 登録の表を直した: Parquet の写しは表の名を替えて写し直す（周回が決める）
                }
                m.clone()
            }
            None => {
                let m = DbMirror::new("lot_list", &s.source, &self.cache_dir, s.refresh_seconds, s.stale_hours);
                m.set_table_rule(rule);
                *cur = Some(m.clone());
                m
            }
        };
        m.start();
        m
    }

    /// 起動の直後: 設定を尋ねて写し始める（一覧を開いたときに待たせない）。
    pub fn warm(&self) {
        if let Ok(s) = self.settings() {
            self.mirror(&s);
        }
    }

    /// 写しの係への知らせ（作業実績・データ元の「写して」・スケジュールの「取って」。版 3.60.0 に受け身の中身のために作った形）。
    /// 版 3.119.0 の製品は呼ばない（中身の係を消した）。lot の試験が写しの係を直に起こすのに使う
    pub fn notice(&self, v: &Value) {
        self.lists.notice(v);
    }

    /// ダッシュボードの答えの控えを空にする（試験だけの口: 控えを使わずに数え直す形を作る）
    #[cfg(any(test, feature = "testing"))]
    pub fn forget_dashboard(&self) {
        *self.dash.lock().unwrap() = dashboard::Cache::default();
    }

    /// 利用状況に書く版を、中身（program）の置き場から読む（main.rs）
    pub fn set_program(&self, program: PathBuf) {
        self.presence.set_program(program);
    }

    /// 使い終わり（終了ボタン。main.rs）: いま使っているの印を消し、記録を最後まで書く
    pub fn leave(&self) {
        self.presence.leave();
        crate::delegate::flush();
    }

    /// 心拍（POST /api/heartbeat。版 3.71.0）。先に me を決め、利用状況を書く。窓が生きていれば 200 で、答えの python に中身の様子
    /// （いつも absent。前の版の画面が読む）を添える。me を決められなければ書かずに空の答え（前の版と同じ）。設定を組めなければ 503
    /// （窓は me を決められない）。判定の材料が無い（前の版の束）ときは None（答えない。製品では 503。書かない）。
    /// 版 3.143.0: 前は中身の様子を引数で受け、起きている（ready・starting）ときは中身に任せたが、版 3.119.0 から中身を起こさないので外した
    pub fn heartbeat(&self) -> Option<(u16, Value)> {
        // 版 3.118.0: 窓の言葉（中身は起こさない。kind は振り分けの window_unanswered と同じ）
        let down = || {
            Some((
                503,
                json!({"error": "設定を組めないので、名乗りを決められません（配った設定が読めず、この PC に覚えた置き場もありません）。",
                       "kind": "window_unanswered", "route": "POST /api/heartbeat"}),
            ))
        };
        // 束を組めない（置き場が決まらない）: 窓は me を決められない（書かない）
        let Ok(s) = self.settings() else { return down() };
        if !s.access.is_object() {
            return None;
        }
        let me = self.gate.me(&s.access);
        self.presence.configure(crate::access::Place::from_json(&s.access["place"]).presence);
        Some((
            200,
            match me {
                Ok(m) => {
                    // 版 3.133.0: 答えを作ってから裏の糸を立てる。答えの version は前の心拍までに裏の糸が数え終えた値だけで、
                    // 同じ心拍が立てた数え（裏の糸）とは競わない（前は糸を立てた直後に答えたので、主の糸が数 ms 止まると値・止まらなければ
                    // null と、CPU の混み具合で揺れた）。起動して最初の心拍はいつも null で、版の札は数え終えた後の心拍から出る
                    // （共有が遅いと 2 回目もまだ null になりうる。前の普通の回と同じ振る舞い）。数えるのは今までどおり裏の糸
                    let a = self.presence.answer_with_python(&m);
                    self.presence.beat_async(&m);
                    a
                }
                Err(_) => {
                    let p = self.presence.answer_with_python(&json!({}));
                    json!({"version": null, "revoked": null, "python": p["python"]})
                }
            },
        ))
    }

    /// 利用状況の 7 本と画面の設定の控え（版 3.71.0）。me を決められないときは None（答えない。製品では 503）
    fn presence_route(&self, method: &str, path: &str, query: &str, body: &[u8]) -> Option<(u16, Value)> {
        match (method, path) {
            ("GET", "/api/ui-state") => return presence::ui_state::load_exact(&self.local_root).map(|v| (200, v)),
            ("POST", "/api/ui-state") => return presence::ui_state::post(&self.local_root, body),
            _ => {}
        }
        let s = self.settings().ok()?;
        if !s.access.is_object() {
            return None;
        }
        let me = or_answer!(self.me_for(&s.access, Rule::read().strict()));
        self.presence.handle_with_place(&me, &crate::access::Place::from_json(&s.access["place"]), method, path, query, body)
    }

    /// 転写距離・ピッチ計算と検査計の有無（版 3.72.0。src/calc.rs）。設定の calculation・置き場が無い形は
    /// 答えない（製品では 503）。版 3.116.0 から本文の形（前の版が例外で答える形・大きな整数）はどれも窓が答える
    fn calc_route(&self, path: &str, body: &[u8]) -> Option<(u16, Value)> {
        let s = self.settings().ok()?;
        let calculation = s.calculation.as_ref()?;
        if !s.access.is_object() {
            return None;
        }
        let place = crate::access::Place::from_json(&s.access["place"]);
        // 読めないマスタは、読めない理由の言葉のまま渡す（計算がそのマスタを読む所で答える。前は窓が答えず任せた）
        let masters = crate::calc::Masters::read(place.rows_told("equipment_master"), place.rows_told("roll_master"));
        crate::calc::handle(path, body, calculation, &masters)
    }

    /// 試験の入口（版 3.112.0）: 束を組む係の無い Lot に束を差し込んで道を当てる（lot::given）。窓（main.rs）には無い
    #[cfg(any(test, feature = "testing"))]
    pub fn handle_body_with(
        &self,
        method: &str,
        path: &str,
        query: &str,
        body: &[u8],
        ask: &dyn Fn() -> Result<Value, String>,
    ) -> Option<(u16, Value)> {
        given::with(ask, || self.handle_body(method, path, query, body))
    }

    #[cfg(any(test, feature = "testing"))]
    pub fn handle_with(&self, method: &str, path: &str, query: &str, ask: &dyn Fn() -> Result<Value, String>) -> Option<(u16, Value)> {
        given::with(ask, || self.handle(method, path, query))
    }

    #[cfg(any(test, feature = "testing"))]
    pub fn access_read_with(&self, method: &str, path: &str, ask: &dyn Fn() -> Result<Value, String>) -> Option<(u16, Value)> {
        given::with(ask, || self.access_read(method, path))
    }

    #[cfg(any(test, feature = "testing"))]
    pub fn access_check_with(
        &self,
        method: &str,
        path: &str,
        ask: &dyn Fn() -> Result<Value, String>,
    ) -> Result<Option<String>, (u16, &'static str, String)> {
        given::with(ask, || self.access_check(method, path))
    }

    #[cfg(any(test, feature = "testing"))]
    pub fn warm_with(&self, ask: &dyn Fn() -> Result<Value, String>) {
        given::with(ask, || self.warm())
    }

    #[cfg(any(test, feature = "testing"))]
    pub fn heartbeat_with(&self, ask: &dyn Fn() -> Result<Value, String>) -> Option<(u16, Value)> {
        given::with(ask, || self.heartbeat())
    }

    /// 心拍の裏の糸が書いている最中か（版 3.133.0。試験の片づけが糸の終わりを待ってから作業場所を消す。製品の窓には組まれない）
    #[cfg(any(test, feature = "testing"))]
    pub fn presence_beating(&self) -> bool {
        self.presence.beating()
    }

    /// 試験の作業場所を片づける（版 3.133.0 の作った後の採点の割れ 2・版 3.134.0）: この Lot の写しの係（品質・作業実績・データ元の全部）に
    /// 止める印を立て、心拍の裏の糸と写しの係の糸が終わるのを待って（最大 10 秒）から消す。決まりは試験の片づけの係と同じ
    /// （crate::test_work::finish: 束から外れた係も dir の下なら止める・落ちた回と TPA_KEEP_WORK=1 は残して場所を言う）。
    /// exe の試験（main.rs の Work）と lib の試験 removing_the_test_work_stops_the_mirrors が呼ぶ
    #[cfg(any(test, feature = "testing"))]
    pub fn remove_test_work(&self, dir: &std::path::Path) {
        let mut mirrors = self.lists.stop_mirrors();
        if let Some(m) = self.mirror.lock().unwrap().clone() {
            m.stop();
            mirrors.push(m);
        }
        crate::test_work::finish(dir, &|| self.presence_beating() || mirrors.iter().any(|m| m.running()));
    }

    #[cfg(test)]
    fn settings_with(&self, ask: &dyn Fn() -> Result<Value, String>) -> Result<Settings, String> {
        given::with(ask, || self.settings())
    }

    /// 本文のある問い合わせも見る入口（main.rs）。ダッシュボードのパネルの数（POST /api/dashboard/query。版 3.62.0）は本文 {panel} で答え、
    /// ほかは handle と同じ
    pub fn handle_body(&self, method: &str, path: &str, query: &str, body: &[u8]) -> Option<(u16, Value)> {
        READING.with(|r| r.set(matches!(method, "GET" | "HEAD")));
        // 書く道の本文の門（版 3.104.0。src/body.rs）: どの係よりも先。読めない本文は窓が断り、
        // 整数の -0 は 0 に書き直して部品へ渡す（版 3.132.0 から前の版の比べる口 ?engine=python は見ない: 付いていても同じに答える）
        let gated;
        let body: &[u8] = match crate::body::gate(method, path, body) {
            crate::body::Gate::Refuse(status, v) => return Some((status, v)),
            crate::body::Gate::Pass(b) => {
                gated = b;
                &gated
            }
        };
        // LotDsp の 9 本（版 3.98.0）: 窓がただ 1 つの係。どの形も窓が答える
        if let Some(route) = crate::lotdsp::route_of(method, path) {
            return Some(self.lotdsp_route(route, query, body));
        }
        if let Some(route) = crate::release_place::route_of(method, path) {
            return self.release_route(route, body);
        }
        // 置き場と設定の 8 本（版 3.101.0）: マスタの置き場の 4 本・「参照…」の 2 本・参照先の「確かめる」・タブの権限を読む
        if let Some(route) = crate::master_place::route_of(method, path) {
            return self.place_route(route, body);
        }
        if let Some(route) = crate::folder_browse::route_of(method, path) {
            return self.fs_route(route, body);
        }
        match (method, path) {
            ("POST", "/api/settings/check") => return self.settings_check_route(body),
            ("GET", "/api/masters/tabaccess") => return self.tabaccess_route(),
            _ => {}
        }
        // 組む所の読み 7 本（版 3.99.0。src/builder.rs）: 窓が答え、窓が同じに答えられない形だけ 答えない（製品では 503）
        if let Some(route) = crate::builder::route_of(method, path) {
            return self.builder_route(method, route, query, body);
        }
        if let Some(route) = crate::access_write::route_of(method, path) {
            return self.access_write(method, path, route, query, body);
        }
        if crate::calc::is_route(method, path) {
            return self.calc_route(path, body);
        }
        if let Some((decoded, name, row)) = crate::master_rows::rows_route_of(method, path) {
            return self.rows_route(method, &decoded, &name, &row, query);
        }
        if let Some(route) = crate::shifts_write::route_of(method, path) {
            return self.shifts_route(method, path, route, query, body);
        }
        if let Some(route) = crate::settings_write::route_of(method, path) {
            return self.settings_route(route, query, body);
        }
        if let Some(route) = crate::sources_write::route_of(method, path) {
            return self.sources_write_route(method, path, route, query, body);
        }
        if let Some(route) = crate::worklog_write::route_of(method, path) {
            return self.worklog_route(method, path, route, query, body);
        }
        if let Some(route) = crate::conversions_write::route_of(method, path) {
            return self.conversions_route(method, path, route, query, body);
        }
        if let Some(route) = crate::equipgroups_write::route_of(method, path) {
            return self.equipgroups_route(method, path, route, query, body);
        }
        if let Some(route) = crate::equip_write::route_of(method, path) {
            return self.equip_route(method, path, route, query, body);
        }
        if let Some(route) = crate::ui_defaults::route_of(method, path) {
            return self.ui_defaults_route(route, body);
        }
        if let Some(route) = crate::dash_sets::route_of(method, path) {
            return self.dash_sets_route(route, query, body);
        }
        if let Some(route) = crate::view_presets::route_of(method, path) {
            return self.views_route(route, query, body);
        }
        if let Some(route) = crate::card_forms::route_of(method, path) {
            return self.cards_route(route, query, body);
        }
        if let Some(route) = crate::pivot_presets::route_of(method, path) {
            return self.presets_route(route, query, body);
        }
        if let Some(route) = crate::dashboards_write::route_of(method, path) {
            return self.dashboards_route(route, query, body);
        }
        if let Some(route) = crate::formats_write::route_of(method, path) {
            return self.formats_route(method, path, route, query, body);
        }
        if presence::is_route(method, path) || path == "/api/ui-state" {
            return self.presence_route(method, path, query, body);
        }
        // 最初の画面が尋ねる読む道（版 3.85.0）: 画面の設定・ダッシュボードのデータの並び・設備の木
        match (method, path) {
            ("GET", "/api/config") => return self.config_route(),
            ("GET", "/api/dashboard/sources") => {
                let s = self.settings().ok()?;
                if let Some(r) = s.refuse(&sections_for(path, false)) {
                    return Some(r);
                }
                let lists = self.lists_of(&s)?;
                let mut v = dashboard::sources_answer(&Conf { v: &lists }, &crate::bundle::tables()["periods"])?;
                // JSON の列を分けた表（版 3.120.0）: 最後に組んだ数（何行を何行に分け、何行を数えていないか。パネルの添え書き）
                for x in v["items"].as_array_mut().into_iter().flatten() {
                    let Some(spec) = x.get("expand").and_then(|e| crate::json_expand::Spec::parse(e).ok()) else { continue };
                    let key = x["key"].as_str().unwrap_or("").strip_prefix("src:").unwrap_or("").to_string();
                    x["expandStats"] = self.lists.expander.recent(&key, &spec).unwrap_or(Value::Null);
                }
                return Some((200, v));
            }
            ("GET", "/api/dashboard/equip-tree") => {
                if let Some(r) = self.settings().ok().and_then(|s| s.refuse(&sections_for(path, false))) {
                    return Some(r);
                }
                return self.with_dash(&DASH_ALL, dashboard::equip_tree_answer).map(|v| (200, v));
            }
            // スケジュールの設備のタブと設定・データ元の一覧の行の様子（版 3.96.0）
            ("GET", "/api/schedule" | "/api/schedule/card") => {
                let s = self.settings().ok()?;
                // スケジュールの段が表でない（版 3.112.0 の作った後の採点の割れ 1）: 理由つきで断る（前は中身へ回した）
                let cfg = match crate::schedule::Cfg::from_section(Some(s.lists.get("scheduleConf")?)) {
                    Ok(c) => c,
                    Err(why) => {
                        return Some((
                            503,
                            json!({"error": format!("スケジュールの設定を組めません（{why}）。全員の設定ファイルの「schedule」を直してください"),
                                                 "kind": "settings"}),
                        ))
                    }
                };
                return Some((200, if path == "/api/schedule" { self.lists.sched.meta(&cfg) } else { self.lists.sched.card(&cfg) }));
            }
            _ => {}
        }
        // 待っているパネルの段（版 3.97.0）: 窓の覚えから答える（知らない印は返さない）
        if (method, path) == ("GET", "/api/dashboard/progress") {
            return Some((200, self.progress.answer(query)));
        }
        // 明細（版 3.126.0）: パネルの数の元の行（数を尋ねたときと同じ組みと、押したセルの鍵）
        if (method, path) == ("POST", "/api/dashboard/drill") {
            let need = sections_for_body(body);
            if let Some(r) = self.refused(&need) {
                return Some(r);
            }
            return self.with_dash(&need, |cx| dashboard::drill(cx, body));
        }
        if (method, path) != ("POST", "/api/dashboard/query") {
            return self.handle(method, path, query);
        }
        let qs = lotlist::parse_query(query);
        let tag = qs.iter().find(|(k, _)| k == "ask").map(|(_, v)| v.clone()).unwrap_or_default();
        let guard = self.progress.begin(&tag, body);
        // パネルと合わせる別のデータの元が使う節だけ（版 3.112.0 の作った後の採点の割れ 4。前はどのパネルも全部の節を要った）
        let need = sections_for_body(body);
        if let Some(r) = self.refused(&need) {
            return Some(r);
        }
        let r = self.with_dash(&need, |cx| dashboard::query(cx, body));
        drop(guard); // 答えた・答えない形のどちらも段を済みに
        r
    }

    /// 窓が答える問い合わせなら (状態, 答え)。答えないなら None（製品では 503）。
    /// 品質（/api/lotlist）・作業実績（/api/worklog）・データ元（/api/src/<キー>）の一覧・スライサー・データの時刻・再読込（版 3.60.0 から
    /// 作業実績・データ元も。段取りは src/lists.rs）
    pub fn handle(&self, method: &str, path: &str, query: &str) -> Option<(u16, Value)> {
        let route = Route::of(method, path)?;
        let s = match self.settings() {
            Ok(s) => s,
            // 設定を組めない → 答えない（製品では 503）（同じ理由の答えが返る）
            Err(_) => return None,
        };
        // 段取りの材料（lists）の無い束（前の版の束）では、品質だけを今までどおり受け持つ
        if s.lists.is_null() && !matches!(route, Route::Lot(_)) {
            return None;
        }
        // 道が使う節を組めない（版 3.102.0）: 理由つきで断る（ほかの節の道は答え続ける）
        if let Some(r) = s.refuse(&sections_for(path, uses_conv(query, &[]))) {
            return Some(r);
        }
        let m = self.mirror(&s);
        let qs = lotlist::parse_query(query);
        let arg = |k: &str| qs.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone()).unwrap_or_default();
        let lists = &self.lists;
        // データの時刻・再読込は出さないタブを見ない（前の版から）: 権限を決める前に答える（窓が me を決められなくても窓の写しの係が答え、
        // 同じ台帳に写しの係を 2 つ動かさない）
        let raw = Conf { v: &s.lists };
        match &route {
            Route::Lot(Kind::Source) => return Some((200, m.source_info())),
            Route::Lot(Kind::Refresh) => {
                let r = m.refresh();
                return Some((200, json!({"result": r, "source": m.source_info()})));
            }
            Route::Work(Kind::Source) => {
                return Some(match lists.work.peek(&arg("equip")) {
                    None => (404, json!({"error": "まだ開いていない設備です。", "kind": "unknown"})),
                    Some(w) => (200, w.source_info()),
                })
            }
            // スケジュール（版 3.96.0 から窓が係）: データの時刻は覚えから答えて古い設備を裏で取り直し、再読込は今すぐ取り直す
            // （cm3。出さないタブは見ない）
            Route::Src(key, Kind::Source) if raw.source(key).is_some_and(|d| d["kind"] == "cm3") => {
                return lists.sch_source(&raw, &arg("equip"));
            }
            Route::Src(key, Kind::Refresh) if raw.source(key).is_some_and(|d| d["kind"] == "cm3") => {
                let q = Quality { mirror: m.clone(), table: &s.table, page_size: s.page_size };
                return lists.sch_refresh(&raw, &q, key, &arg("equip"));
            }
            Route::Src(key, Kind::Source) => {
                let d = raw.source(key);
                let k = d.and_then(|d| d["base"].as_str()).filter(|b| !b.is_empty()).unwrap_or(key).to_string();
                let mm = if k == "lot" { Some(m.clone()) } else { lists.src.peek(&k) };
                return Some(match mm {
                    None => (404, json!({"error": "まだ開いていないデータ元です。", "kind": "unknown"})),
                    Some(x) => (200, x.source_info()),
                });
            }
            _ => {}
        }
        let lists_v = self.lists_of(&s)?; // 窓が権限を決められない: 答えない（製品では 503）（出さないタブを見る道）
        let conf = Conf { v: &lists_v };
        let q = Quality { mirror: m.clone(), table: &s.table, page_size: s.page_size };
        let (what, plan) = match &route {
            Route::Lot(k) => (*k, lists.lot_plan(&conf, &q, true)),
            Route::Work(k) => (*k, lists.work_plan(&conf, &q, &arg("equip"), *k != Kind::Refresh, true)),
            Route::Src(key, k) => {
                let refresh = *k == Kind::Refresh;
                match lists.src_plan_eq(&conf, &q, key, !refresh, !refresh, &arg("equip"), false) {
                    Ok(None) => return None, // 窓が答えない形（スケジュールの設定を組めない・係を降りた）は Python
                    Ok(Some(p)) => (*k, Ok(p)),
                    Err(f) => (*k, Err(f)),
                }
            }
        };
        let plan = match plan {
            Ok(p) => p,
            Err(f) => return Some(f),
        };
        let source = plan.source.clone();
        if what == Kind::Refresh {
            let mm = plan.mirror.clone().or_else(|| match &route {
                Route::Src(key, _) => lists.src.peek(key),
                _ => None,
            });
            return Some(match mm {
                None => (404, json!({"error": "まだ開いていないデータ元です。", "kind": "unknown"})),
                Some(x) => {
                    let r = x.refresh();
                    (200, json!({"result": r, "source": x.source_info()}))
                }
            });
        }
        let path = plan.path.clone()?;
        let today = chrono::Local::now().date_naive();
        let opts = plan.opts();
        let args = Args::from_query(query);
        if what == Kind::Slicer {
            // columns があれば計算列の値の組（式が使う列）、無ければ列の値（前の版と同じ振り分け）
            let cols = arg("columns");
            let answer = if cols.is_empty() {
                lotlist::slicer(&path, &args, &arg("column"), &arg("key"), &opts, today)
            } else {
                lotlist::slicer_combos(&path, &args, &cols, &opts, today)
            };
            return Some(match answer {
                Ok(v) => (200, v),
                Err((400, e)) => (400, json!({"error": e})),
                Err((st, e)) => (st, json!({"error": e, "source": source})),
            });
        }
        if what == Kind::Pivot {
            return Some(self.pivot(&route, &plan, &conf, &s, &qs, path, today));
        }
        // 作業でまとめる（work=1。作業実績だけ）: 直はその設備の勤務体系
        let pattern = plan.equip.as_ref().and_then(|e| e["name"].as_str()).map(|n| worksum::pattern_for(&conf.shifts(), n));
        let mut grouping = match (&route, pattern) {
            (Route::Work(_), Some(p)) => Grouping::from_query(&qs, p.as_ref()),
            _ => None,
        };
        // スケジュールの答えに添える数（設備の札・HOT の札）。組めなければ 答えない（製品では 503）
        let extra = match plan.sched {
            Some(_) => Some(lists.sch_extra(&plan)?),
            None => None,
        };
        Some(match lotlist::query(&path, &args, &opts, today, &self.tables(&s), grouping.as_mut()) {
            Ok(mut v) => {
                v["source"] = source;
                if let Some(x) = extra {
                    v["schedule"] = x;
                }
                if let Some(e) = &plan.equip {
                    v["equip"] = e.clone();
                    if let Some(w) = v.get_mut("work").and_then(Value::as_object_mut) {
                        w.insert("canEditShifts".into(), json!(conf.work()["canEditShifts"].as_bool().unwrap_or(false)));
                    }
                }
                (200, v)
            }
            Err(e) => {
                let mut v = json!({"error": e, "source": source});
                if let Some(eq) = &plan.equip {
                    v["equip"] = eq.clone();
                }
                (503, v)
            }
        })
    }
}

impl Lot {
    /// 集計表・グラフ（前の版と同じ答え・同じ失敗）。
    /// 作業実績は、作業日・直・ロット数をその設備の勤務体系・作業開始の列（start）・日付の数え方（basis）で決める
    #[allow(clippy::too_many_arguments)]
    fn pivot(
        &self,
        route: &Route,
        plan: &crate::lists::Plan,
        conf: &Conf,
        s: &Settings,
        qs: &[(String, String)],
        path: PathBuf,
        today: chrono::NaiveDate,
    ) -> (u16, Value) {
        let arg = |k: &str| qs.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone()).unwrap_or_default();
        let opts = plan.opts();
        let pattern = match route {
            Route::Work(_) => {
                Some(plan.equip.as_ref().and_then(|e| e["name"].as_str()).and_then(|n| worksum::pattern_for(&conf.shifts(), n)))
            }
            _ => None,
        };
        let work = pattern.as_ref().map(|p| pivot::Work {
            clock: worksum::Clock::new(p.as_ref().map(|x| x.segments.clone()).unwrap_or_default()),
            basis: if qs.iter().any(|(k, _)| k == "basis") { arg("basis") } else { "work".into() },
            start: arg("start"),
        });
        let part = pivot::Part {
            path,
            table: arg("table"),
            preferred_table: opts.table.clone(),
            candidates: opts.candidates,
            work,
            equip: None,
            name: String::new(),
            lot_col: opts.lot_col.clone(),
        };
        let tables = self.tables(s);
        // 計算列（版 3.121.0。一覧の表示列で作った列）: 画面が今の表の式を calc で添える。ダッシュボードの組む所と同じ道で数える
        let calc = crate::formula::clean_calc(&arg("calc"));
        let got = if arg("fields") == "1" {
            pivot::fields(&part, calc.as_ref(), &tables, 300)
        } else {
            let (search, filters, rows, cols, measures, month, bx) =
                (arg("search"), arg("filters"), arg("rows"), arg("cols"), arg("measures"), arg("month"), arg("box"));
            let ask = pivot::Ask {
                search: &search,
                filters: &filters,
                rows: &rows,
                cols: &cols,
                measures: &measures,
                today,
                month: &month,
                box_col: &bx,
                period: None,
                now: chrono::Local::now().naive_local(),
                calc: calc.as_ref(),
                conv: &tables,
                equips: &[],
                egroups: None,
                sets: None,
                bases: None,
                drill: None,
                flow: None,
            };
            pivot::query(part, &ask).map(|mut v| {
                if let Some(p) = &pattern {
                    v["shiftPattern"] = json!(p.as_ref().map(|x| x.name.clone()).unwrap_or_default());
                }
                v
            })
        };
        match got {
            Ok(v) => (200, v),
            Err(pivot::Fail::Invalid(e)) => (400, json!({"error": e})),
            Err(pivot::Fail::Down(e)) => (503, json!({"error": e, "source": plan.source})),
        }
    }
}

/// 問い合わせの種類（一覧・スライサー・集計・データの時刻・再読込）
#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    List,
    Slicer,
    /// 集計表・グラフ（版 3.61.0。fields=1 は左のカラムの札。src/pivot.rs）
    Pivot,
    Source,
    Refresh,
}

/// 窓が受け持つ道（品質・作業実績・データ元）
enum Route {
    Lot(Kind),
    Work(Kind),
    Src(String, Kind),
}

impl Route {
    fn of(method: &str, path: &str) -> Option<Route> {
        let kind = |rest: &str| match (method, rest) {
            ("GET", "") => Some(Kind::List),
            ("GET", "/slicer") => Some(Kind::Slicer),
            ("GET", "/pivot") => Some(Kind::Pivot),
            ("GET", "/source") => Some(Kind::Source),
            ("POST", "/refresh") => Some(Kind::Refresh),
            _ => None,
        };
        if let Some(rest) = path.strip_prefix("/api/lotlist") {
            return kind(rest).map(Route::Lot);
        }
        if let Some(rest) = path.strip_prefix("/api/worklog") {
            return kind(rest).map(Route::Work);
        }
        let rest = path.strip_prefix("/api/src/")?;
        let (key, tail) = match rest.find('/') {
            Some(i) => (&rest[..i], &rest[i..]),
            None => (rest, ""),
        };
        let key = percent_decode(key);
        (!key.is_empty()).then_some(())?;
        kind(tail).map(|k| Route::Src(key, k))
    }
}

fn percent_decode(s: &str) -> String {
    lotlist::parse_query(&format!("k={}", s.replace('+', "%2B"))).first().map(|(_, v)| v.clone()).unwrap_or_default()
}

#[cfg(test)]
mod tests;

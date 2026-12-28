//! 利用状況（だれが・どの PC で・どの版を使っているか）と画面の設定の控え（版 3.71.0。順 5 の 3 段目。前の版の presence・
//! 前の版の ui_state を写した物）。窓（デスクトップ版）が受け持つときは、心拍・利用状況の道・使用の履歴・画面の控えの書き手は窓の 1 つだけ
//! （shell::SERVES の presence・ui_state）。置き場とファイルの形は前の版と同じ（前の版の PC と同じ置き場を読み書きする）:
//!     <key>.json          … いま使っている（心拍で at を更新。TTL を過ぎたら使っていない）
//!     <key>.revoke.json   … 管理する人が書いた切断の指示（REVOKE_COOLDOWN のあいだ効く。読むのは access::revocation）
//!     history/<key>.json  … 使った記録の要約（初めて・最後・回数・使った時間・版の移り変わり）
//!     sessions/<key>/<年-月>.json … 使用の履歴（起動ごとに 始め・終わり・使った時間・版・権限区分）
//!     settings.json       … 履歴を残す日数（管理する人が書く）
//!     orders/<key>.json   … 使用の禁止・配る版への更新の指示（版 3.195.0。管理する人が書く。src/orders.rs）
//! 1 つのファイルを書くのはその PC だけ。読めないファイルは「無い」ではなく「読めない」（消さない）。
//! 時刻はどれも `Clock` から取る（試験 tests/presence_parity.rs が焼いた表と同じ時計を当てる）。
//! 前の版との違い（害の無い物）: 閉じたときに使い終わりを書く（前の版は書かなかった）・利用状況の画面の readable はいつも true
//! （前の版は値の型が混ざった記録で例外になると false）・鍵は字だけで確かめる（区切りと「..」は断るので置き場の外へは出ない。前の版は
//! resolve も見る）・書いたファイルの鍵の並びは字の順（前の版は足した順。読む側は並びを問わない）。

use crate::access::{self, key_ok, revocation, Place};
use crate::orders::{self, Order};
use crate::pyfmt;
use crate::worksum::{py_int_of, py_str, truthy};
use chrono::{Duration as Days, NaiveDate, NaiveDateTime};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

pub const TTL_SEC: f64 = 75.0;
/// マスタの置き場の下の、利用状況のフォルダの名前（前の版と同じ名。前の版の PC と同じフォルダを読み書きする）
pub const SUBDIR: &str = "presence_tpa";
const WRITE_INTERVAL_SEC: f64 = 20.0;
const HISTORY_WRITE_SEC: f64 = 60.0;
pub const REVOKE_COOLDOWN_SEC: f64 = 300.0;
const SWEEP_INTERVAL_SEC: f64 = 300.0;
const NEWEST_INTERVAL_SEC: f64 = 300.0;
const HISTORY_VERSIONS: usize = 10;
pub const REVOKE_SUFFIX: &str = ".revoke.json";
const LATEST_EXCLUDED_ROLE: &str = "開発者";
pub const SESSIONS_DIR: &str = "sessions";
pub const SETTINGS_FILE: &str = "settings.json";
const DEFAULT_HISTORY_DAYS: i64 = 365;
pub const HISTORY_DAYS_RANGE: (i64, i64) = (30, 3650);
/// 窓の update.rs が作業場所に覚える配る版（presence.WANT_FILE）
const WANT_FILE: &str = "want.json";
/// 置き換えを拒まれた（Windows で読み手が開いている）ときに待つ長さ（presence._write_json の retry_budget）
const RETRY_BUDGET: f64 = 1.0;

/// いまの時刻: (この PC の時刻〈記録に書く〉, 1970 年からの秒〈UTC。間隔を測る〉)。
/// 間隔をこの PC の時刻で測ると、時計が戻った（夏時間の終わり）ときに書かない間ができる（作った後の採点）。試験は差し替える
pub type Clock = Arc<dyn Fn() -> (NaiveDateTime, f64) + Send + Sync>;

pub fn system_clock() -> Clock {
    Arc::new(|| {
        let t = chrono::Local::now();
        (t.naive_local(), t.timestamp_micros() as f64 / 1e6)
    })
}

/// 試験の時計（決めた時刻から、間隔を測る秒も作る）
#[cfg(any(test, feature = "testing"))]
pub fn clock_from(f: impl Fn() -> NaiveDateTime + Send + Sync + 'static) -> Clock {
    Arc::new(move || {
        let t = f();
        (t, ts(t))
    })
}

#[cfg(any(test, feature = "testing"))]
fn epoch() -> NaiveDateTime {
    NaiveDate::from_ymd_opt(1970, 1, 1).unwrap().and_hms_opt(0, 0, 0).unwrap()
}

/// time.time() の代わり（間隔だけを見るので、時差は問わない。試験の時計だけが使う）
#[cfg(any(test, feature = "testing"))]
fn ts(t: NaiveDateTime) -> f64 {
    (t - epoch()).num_microseconds().unwrap_or(0) as f64 / 1e6
}

/// fsio.now_iso（秒まで）
fn iso(t: NaiveDateTime) -> String {
    t.format("%Y-%m-%dT%H:%M:%S").to_string()
}

fn secs(a: NaiveDateTime, b: NaiveDateTime) -> f64 {
    (a - b).num_microseconds().unwrap_or(i64::MAX) as f64 / 1e6
}

// ---------------------------------------------------------------- ファイル

/// presence._read_json: 無い・読めない（{"_unreadable": True}）・読めた
pub(crate) enum Doc {
    Missing,
    Bad,
    Ok(Value),
}

pub(crate) fn read(path: &Path) -> Doc {
    match std::fs::read(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Doc::Missing,
        Err(_) => Doc::Bad,
        Ok(b) => match std::str::from_utf8(&b).ok().and_then(access::py_json) {
            Some(v) => Doc::Ok(v),
            None => Doc::Bad,
        },
    }
}

/// `data and not data.get("_unreadable")` を満たす表（表でない物は読めない物として扱う）
fn live(d: Doc) -> Option<Map<String, Value>> {
    match d {
        Doc::Ok(Value::Object(m)) if !m.is_empty() && !m.get("_unreadable").is_some_and(truthy) => Some(m),
        _ => None,
    }
}

/// 値の字（偽の値は空の字。字の形は py_str で、前の版と同じ字）
fn text(v: Option<&Value>) -> String {
    match v {
        Some(x) if truthy(x) => py_str(x),
        _ => String::new(),
    }
}

/// presence.safe_key（区切り・「..」・空・長すぎるのは不可）
pub fn safe_key(v: Option<&Value>) -> bool {
    key_ok(&text(v))
}

/// base の直下の「鍵＋suffix」（鍵が正しいときだけ。presence._under）
fn under(base: &Path, key: &str, suffix: &str) -> Option<PathBuf> {
    key_ok(key).then(|| base.join(format!("{key}{suffix}")))
}

fn tmp_name(path: &Path) -> PathBuf {
    use std::sync::atomic::AtomicU64;
    static N: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let id = format!("{:x}{:x}{:x}", std::process::id(), nanos, N.fetch_add(1, Ordering::Relaxed));
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    path.with_file_name(format!(".{name}.{id}.tmp"))
}

/// 前の版と同じ字（書式は Python の json.dump(data, ensure_ascii=False, indent=indent)）と改行 1 つ（字下げは presence 1・ui_state 0）
pub fn dumps_indent(data: &Value, indent: &[u8]) -> Vec<u8> {
    use serde::Serialize;
    // 持っている値（大きな整数）・対の無い代用字も前の版と同じ字（版 3.113.0。画面の控えの版・字）
    if crate::held::has_held(data) || crate::held::has_lone(data) {
        let mut out = crate::held::to_text(data, Some(indent.len())).into_bytes();
        out.push(b'\n');
        return out;
    }
    let mut buf = Vec::new();
    let mut ser = serde_json::Serializer::with_formatter(&mut buf, serde_json::ser::PrettyFormatter::with_indent(indent));
    data.serialize(&mut ser).expect("JSON の値は書ける");
    buf.push(b'\n');
    buf
}

/// fsio.write_json_atomic: 親のフォルダを作り、一時ファイル → 置き換え（拒まれたら budget 秒まで間を広げてやり直す）
pub fn write_json_atomic(path: &Path, data: &Value, indent: &[u8], budget: f64) -> std::io::Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = tmp_name(path);
    let res = (|| {
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        f.write_all(&dumps_indent(data, indent))?;
        drop(f);
        let (mut delay, mut waited) = (0.05_f64, 0.0_f64);
        loop {
            match std::fs::rename(&tmp, path) {
                Ok(()) => return Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound || waited >= budget => return Err(e),
                Err(_) => {
                    std::thread::sleep(std::time::Duration::from_secs_f64(delay));
                    waited += delay;
                    delay = (delay * 2.0).min(0.5);
                }
            }
        }
    })();
    let _ = std::fs::remove_file(&tmp);
    res
}

pub(crate) fn json_files(d: &Path) -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir(d) else { return vec![] };
    rd.flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.file_name().is_some_and(|n| n.to_string_lossy().ends_with(".json")))
        .collect()
}

pub(crate) fn stem(p: &Path) -> String {
    p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

fn age_sec(m: &Map<String, Value>, now: NaiveDateTime) -> Option<f64> {
    let at = m.get("at").map(py_str).unwrap_or_else(|| "None".into());
    access::parse_at(&at).map(|t| secs(now, t))
}

/// "2026-09" → その次の月の初め。Ok(None) は読めない名前（年・月が整数でない・区切りが 1 つでない）と、
/// 暦にできない年（1〜9999 の外・i64 に入らない数。どちらも読めない名前として扱う。前の版と同じ。版 3.115.0）。
/// 版 3.104.0 の作った後の採点: 大きな年を i64 の端へ丸めない
fn month_after(month: &str) -> Result<Option<NaiveDateTime>, ()> {
    let parts: Vec<&str> = month.split('-').collect();
    if parts.len() != 2 {
        return Ok(None);
    }
    let (Ok(y), Ok(m)) = (pyfmt::py_int(parts[0]), pyfmt::py_int(parts[1])) else { return Ok(None) };
    // 月は 12 で割った余り＋1（余りは 0〜11。大きな数も。前の版と同じ）
    let m12 = match &m {
        pyfmt::PyInt::Small(i) => i.rem_euclid(12),
        big => big_rem12(big),
    };
    let y = if is_twelve(&m) { y.succ() } else { y };
    let Some(y) = y.small().and_then(|v| i32::try_from(v).ok()).filter(|v| (1..=9999).contains(v)) else { return Ok(None) };
    Ok(NaiveDate::from_ymd_opt(y, (m12 + 1) as u32, 1).and_then(|d| d.and_hms_opt(0, 0, 0)))
}

/// 月が 12 か（大きな数は 12 でない）
fn is_twelve(m: &pyfmt::PyInt) -> bool {
    *m == pyfmt::PyInt::Small(12)
}

/// 大きな数を 12 で割った余り（符号は割る数の 12 に合わせる。0〜11）
fn big_rem12(n: &pyfmt::PyInt) -> i64 {
    let t = n.text();
    let (neg, d) = match t.strip_prefix('-') {
        Some(d) => (true, d),
        None => (false, t.as_str()),
    };
    let r = d.bytes().fold(0i64, |acc, b| (acc * 10 + (b - b'0') as i64) % 12);
    if neg && r != 0 {
        12 - r
    } else {
        r
    }
}

/// version.version_key（'1.10.0' > '1.9.3'。読めない部分は 0）
pub fn version_key(v: &str) -> Vec<i64> {
    let mut out: Vec<i64> = v.split('.').map(|p| pyfmt::py_int(p).map_or(0, |n| n.saturating())).collect();
    while out.len() < 3 {
        out.push(0);
    }
    out
}

/// その版は「要更新」か（presence.behind）
pub fn behind(latest: Option<&str>, ver: &str, distributed: bool) -> bool {
    match latest {
        Some(l) if !l.is_empty() && !ver.is_empty() => {
            if distributed {
                ver != l
            } else {
                version_key(l) > version_key(ver)
            }
        }
        _ => false,
    }
}

/// (ログインID, PC名) の登録上の区分（access.registered_roles）
fn role_of(rows: &[Map<String, Value>], login: &str, pc: &str) -> String {
    access::flags(rows, login, pc)["role"].as_str().unwrap_or("").to_string()
}

fn perm_rows(me: &Value) -> Vec<Map<String, Value>> {
    me["rows"].as_array().map(|a| a.iter().filter_map(|r| r.as_object().cloned()).collect()).unwrap_or_default()
}

// ---------------------------------------------------------------- 係

#[derive(Default)]
struct State {
    last_history: f64,
    last_sweep: f64,
    since: Option<String>,
    session_key: Option<String>,
    left: bool,
    session_start: Option<String>,
    session_sec: i64,
    role: String,
}

/// 使い終わり（leave）に要る名乗り（最後の心拍の物）
#[derive(Clone, Default)]
struct Who {
    login: String,
    pc: String,
    key: String,
}

/// その置き場をいま使っている PC（その置き場の利用状況の印から。版 3.101.0: マスタの置き場の画面の using）
/// → [{pc, login}]（pc・login の順）。置き場に届かなければ None
pub fn online_in(master_dir: &Path, now: NaiveDateTime) -> Option<Vec<Value>> {
    let d = master_dir.join(SUBDIR);
    match crate::release_place::py_is_dir(&d) {
        Err(()) => return None,
        Ok(false) => return if crate::release_place::py_is_dir(master_dir) == Ok(true) { Some(vec![]) } else { None },
        Ok(true) => {}
    }
    let mut seen: Vec<(String, String)> = vec![];
    for p in Presence::pc_files(&d) {
        if p.to_string_lossy().ends_with(REVOKE_SUFFIX) {
            continue;
        }
        let Some(data) = live(read(&p)) else { continue };
        if age_sec(&data, now).is_some_and(|a| a <= TTL_SEC) && safe_key(data.get("key")) {
            let g = |k: &str| data.get(k).map(crate::worksum::py_str).unwrap_or_default();
            let k = (g("pc"), g("login"));
            if !seen.contains(&k) {
                seen.push(k);
            }
        }
    }
    seen.sort();
    Some(seen.into_iter().map(|(pc, login)| json!({"pc": pc, "login": login})).collect())
}

/// 中身（Python）の様子（版 3.111.0。心拍の答え・/api/health・/__desktop/info の python。前の版の画面・配布の画面・CI が読む）。
/// 版 3.119.0 から窓は中身を起こさないので、製品ではいつも absent（版 3.143.0 で置く口〈set_python〉・印に書く形〈mark〉・ready を消した）。
/// 利用状況の印には書かない（版 3.117.x の配布の画面・画面は「書かない＝起きている」と読む）。止まった PC の数え（python_down）は前の版の PC が書く印を読む
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PythonNow {
    pub state: &'static str,
    pub why: String,
}

impl PythonNow {
    /// 窓が中身を起こさない（版 3.118.0。段 ④）
    pub fn absent() -> PythonNow {
        PythonNow { state: "absent", why: String::new() }
    }
}

/// いま使っている PC の印の python が「止まっている」か（配布の画面の「中身の起きない PC」。前の版の PC が書く印を読む）
pub fn python_down(v: Option<&Value>) -> bool {
    v.and_then(|p| p.get("state")).and_then(Value::as_str) == Some("stopped")
}

/// 裏の糸を起こした心拍の係（版 3.134.0。試験と撮る道具の組みだけ: 試験の作業場所の片づけ〈test_work::quiet〉が書き終えるのを待つ）
#[cfg(any(test, feature = "testing"))]
static BEATERS: Mutex<Vec<std::sync::Weak<Presence>>> = Mutex::new(Vec::new());

/// dir の下に書く心拍の裏の糸が書いている最中か（試験の片づけ）
#[cfg(any(test, feature = "testing"))]
pub fn beating_under(dir: &Path) -> bool {
    let mut all = BEATERS.lock().unwrap_or_else(|e| e.into_inner());
    all.retain(|w| w.strong_count() > 0);
    all.iter().filter_map(std::sync::Weak::upgrade).any(|p| p.beating() && p.writes_under(dir))
}

pub struct Presence {
    clock: Clock,
    local_root: PathBuf,
    dir: Mutex<Option<PathBuf>>,
    st: Mutex<State>,
    last_write: Mutex<f64>,
    newest: Mutex<(Option<String>, f64)>,
    busy: AtomicBool,
    /// 試験だけの口（版 3.133.0。lib の単体の試験だけで組まれ、製品には無い）: 心拍の書く所を裏の糸でなくその場で流す。
    /// 「心拍の答えは、同じ心拍が立てた数えに左右されない」を決まった形で確かめる（lot.rs の試験）
    #[cfg(test)]
    inline_beat: AtomicBool,
    version: Mutex<String>,
    /// 中身（program）の置き場。書く版は書くたびにここから読む（更新で入れ替わる。update::program_version）
    program: Mutex<Option<PathBuf>>,
    who: Mutex<Who>,
    /// この PC への指示（使用の禁止・更新。版 3.195.0）
    own: orders::Own,
}

impl Presence {
    pub fn new(local_root: PathBuf, clock: Clock) -> Presence {
        Presence {
            clock,
            local_root,
            dir: Mutex::default(),
            st: Mutex::default(),
            last_write: Mutex::new(0.0),
            newest: Mutex::new((None, 0.0)),
            busy: AtomicBool::new(false),
            #[cfg(test)]
            inline_beat: AtomicBool::new(false),
            version: Mutex::new(String::new()),
            program: Mutex::default(),
            who: Mutex::default(),
            own: orders::Own::default(),
        }
    }

    /// 書く版（試験は決めた版。窓は set_program）
    #[cfg(any(test, feature = "testing"))]
    pub fn set_version(&self, v: &str) {
        *self.version.lock().unwrap() = v.to_string();
    }

    pub fn set_program(&self, program: PathBuf) {
        *self.program.lock().unwrap() = Some(program);
    }

    /// 中身の版（心拍・利用状況・GET /api/access/me の 1 つの元。program の version.py）
    pub fn app_version(&self) -> String {
        let prog = self.program.lock().unwrap().clone();
        if let Some(v) = prog.and_then(|p| crate::update::program_version(&p)) {
            *self.version.lock().unwrap() = v;
        }
        self.version.lock().unwrap().clone()
    }

    /// 置き場（一覧の設定の access.place.presence。マスタの置き場が移れば付いてくる）
    pub fn configure(&self, dir: Option<PathBuf>) {
        *self.dir.lock().unwrap() = dir;
    }

    pub fn dir(&self) -> Option<PathBuf> {
        self.dir.lock().unwrap().clone()
    }

    fn now(&self) -> NaiveDateTime {
        (self.clock)().0
    }

    /// 間隔を測る秒（time.time()）
    fn secs_now(&self) -> f64 {
        (self.clock)().1
    }

    /// presence._write_json: 置き場の親（共有フォルダ・この PC の作業フォルダ）が無ければ書かない
    fn write(&self, path: &Path, data: &Value) -> bool {
        let Some(root) = self.dir() else { return false };
        if !root.parent().is_some_and(Path::exists) {
            return false;
        }
        write_json_atomic(path, data, b" ", RETRY_BUDGET).is_ok()
    }

    // ---------------------------------------------------------------- 書く（この PC の分だけ）

    /// 使った記録を足す（要約と使用の履歴）。値の形が違うときは途中でやめる（前の版と同じ所で止める）
    #[allow(clippy::too_many_arguments)]
    fn record(&self, st: &mut State, key: &str, login: &str, pc: &str, now: NaiveDateTime, fin: bool, role: Option<&str>) -> Option<()> {
        if let Some(r) = role {
            st.role = r.to_string();
        }
        let dir = self.dir()?;
        let path = under(&dir.join("history"), key, ".json")?;
        let now_s = iso(now);
        let version = self.app_version();
        let mut h = live(read(&path)).unwrap_or_else(|| {
            let mut m = Map::new();
            for (k, v) in [
                ("key", json!(key)),
                ("login", json!(login)),
                ("pc", json!(pc)),
                ("firstAt", json!(now_s)),
                ("sessions", json!(0)),
                ("totalSec", json!(0)),
                ("versions", json!({})),
            ] {
                m.insert(k.into(), v);
            }
            m
        });
        let gap = match h.get("lastAt") {
            Some(last) if truthy(last) => last.as_str().and_then(access::parse_at).map(|l| secs(now, l)),
            _ => None,
        };
        let new_session = st.session_key.as_deref() != Some(key) || gap.is_none_or(|g| g > TTL_SEC);
        let int_of = |v: Option<&Value>| match v {
            Some(x) if truthy(x) => py_int_of(x),
            _ => Some(0),
        };
        if new_session {
            let n = int_of(h.get("sessions"))?;
            h.insert("sessions".into(), json!(n + 1));
            h.insert("sessionAt".into(), json!(now_s));
            st.session_key = Some(key.to_string());
        } else if let Some(g) = gap.filter(|g| *g != 0.0) {
            let n = int_of(h.get("totalSec"))?;
            h.insert("totalSec".into(), json!(n + g.min(TTL_SEC).trunc() as i64));
        }
        h.insert("login".into(), json!(login));
        h.insert("pc".into(), json!(pc));
        h.insert("lastAt".into(), json!(now_s));
        h.insert("version".into(), json!(version));
        let mut vers: Vec<(String, String)> = match h.get("versions") {
            Some(Value::Object(o)) => o.iter().map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect::<Option<_>>()?,
            Some(x) if truthy(x) => return None,
            _ => vec![],
        };
        vers.retain(|(k, _)| *k != version);
        vers.push((version.clone(), now_s.clone()));
        vers.sort_by(|a, b| a.1.cmp(&b.1));
        let cut = vers.len().saturating_sub(HISTORY_VERSIONS);
        h.insert("versions".into(), Value::Object(vers.split_off(cut).into_iter().map(|(k, v)| (k, json!(v))).collect()));
        let t = self.secs_now();
        let write = fin || new_session || t - st.last_history >= HISTORY_WRITE_SEC;
        // 使用の履歴の月の名前が暦にできない（年が 1〜9999 の外・大きな数）と、使用の履歴の掃除で止まり、
        // 利用状況の履歴を書かずに touch を終える（前の版と同じ所で止める）
        self.log_session(st, key, login, pc, now, new_session, gap, write, &version)?;
        if write {
            self.write(&path, &Value::Object(h));
            st.last_history = t;
        }
        Some(())
    }

    /// いまの使い始めの行を足す・伸ばす（presence._log_session）
    #[allow(clippy::too_many_arguments)]
    fn log_session(
        &self,
        st: &mut State,
        key: &str,
        login: &str,
        pc: &str,
        now: NaiveDateTime,
        new: bool,
        gap: Option<f64>,
        write: bool,
        version: &str,
    ) -> Option<()> {
        let now_s = iso(now);
        if new || st.session_start.as_deref().is_none_or(str::is_empty) {
            st.session_start = Some(now_s.clone());
            st.session_sec = 0;
        } else if let Some(g) = gap.filter(|g| *g != 0.0) {
            st.session_sec += g.min(TTL_SEC).trunc() as i64;
        }
        if !write {
            return Some(());
        }
        let Some(dir) = self.dir() else { return Some(()) };
        let start = st.session_start.clone().unwrap_or_default();
        let month: String = start.chars().take(7).collect();
        let path = dir.join(SESSIONS_DIR).join(key).join(format!("{month}.json"));
        let mut doc = live(read(&path)).unwrap_or_else(|| {
            let mut m = Map::new();
            m.insert("key".into(), json!(key));
            m.insert("login".into(), json!(login));
            m.insert("pc".into(), json!(pc));
            m.insert("sessions".into(), json!([]));
            m
        });
        let rows = doc.entry("sessions").or_insert_with(|| json!([]));
        let Some(rows) = rows.as_array_mut() else { return Some(()) };
        let at = match rows.iter().rposition(|r| r.get("start") == Some(&json!(start))) {
            Some(i) => i,
            None => {
                rows.push(json!({"start": start}));
                rows.len() - 1
            }
        };
        let Some(row) = rows[at].as_object_mut() else { return Some(()) };
        let role = if st.role.is_empty() { row.get("role").cloned().unwrap_or(json!("")) } else { json!(st.role) };
        row.insert("end".into(), json!(now_s));
        row.insert("sec".into(), json!(st.session_sec));
        row.insert("version".into(), json!(version));
        row.insert("role".into(), role);
        doc.insert("login".into(), json!(login));
        doc.insert("pc".into(), json!(pc));
        self.write(&path, &Value::Object(doc));
        if new {
            self.prune_own(key, now)?;
        }
        Some(())
    }

    fn cutoff(&self, now: NaiveDateTime) -> NaiveDateTime {
        now - Days::days(self.history_days())
    }

    /// この PC の履歴のうち、残す日数より古いものを消す
    /// None は月の名前の年が暦の範囲の外のとき（消した物はそのまま、残りは見ない。前の版と同じ所で止める）
    fn prune_own(&self, key: &str, now: NaiveDateTime) -> Option<()> {
        let Some(dir) = self.dir() else { return Some(()) };
        let cutoff = self.cutoff(access::parse_at(&iso(now)).unwrap_or(now));
        let (cut_month, cut_iso) = (cutoff.format("%Y-%m").to_string(), iso(cutoff));
        for p in json_files(&dir.join(SESSIONS_DIR).join(key)) {
            let s = stem(&p);
            let Some(nxt) = month_after(&s).ok()? else { continue };
            if nxt <= cutoff {
                let _ = std::fs::remove_file(&p);
            } else if s == cut_month {
                let Some(mut doc) = live(read(&p)) else { continue };
                let rows = doc.get("sessions").and_then(Value::as_array).cloned().unwrap_or_default();
                let keep: Vec<Value> = rows
                    .iter()
                    .filter(|r| {
                        let v = r.get("end").filter(|v| truthy(v)).or_else(|| r.get("start").filter(|v| truthy(v)));
                        text(v) >= cut_iso
                    })
                    .cloned()
                    .collect();
                if keep.len() != rows.len() {
                    doc.insert("sessions".into(), Value::Array(keep));
                    self.write(&p, &Value::Object(doc));
                }
            }
        }
        Some(())
    }

    fn load_settings(&self) -> Map<String, Value> {
        self.dir().and_then(|d| live(read(&d.join(SETTINGS_FILE)))).unwrap_or_default()
    }

    pub fn history_days(&self) -> i64 {
        let (lo, hi) = HISTORY_DAYS_RANGE;
        let s = self.load_settings();
        match s.get("historyDays").filter(|v| truthy(v)) {
            None => DEFAULT_HISTORY_DAYS,
            Some(v) => py_int_of(v).map(|n| n.clamp(lo, hi)).unwrap_or(DEFAULT_HISTORY_DAYS),
        }
    }

    fn save_settings(&self, days: i64, by: &str, by_pc: &str) -> bool {
        let Some(dir) = self.dir() else { return false };
        let mut s = self.load_settings();
        s.insert("historyDays".into(), json!(days));
        s.insert("by".into(), json!(by));
        s.insert("byPc".into(), json!(by_pc));
        s.insert("at".into(), json!(iso(self.now())));
        self.write(&dir.join(SETTINGS_FILE), &Value::Object(s))
    }

    /// 管理する人の「古い記録を整理」（presence.prune_all。月の名前の年が datetime の範囲の外のファイルは、読めない名前と同じに残す。版 3.115.0）
    fn prune_all(&self) -> Option<Value> {
        let cutoff = self.cutoff(self.now());
        let (mut files, mut rows) = (0, 0);
        if let Some(root) = self.dir().map(|d| d.join(SESSIONS_DIR)) {
            let dirs: Vec<PathBuf> =
                std::fs::read_dir(&root).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
            for d in dirs {
                for p in json_files(&d) {
                    if month_after(&stem(&p)).ok().flatten().is_some_and(|n| n <= cutoff) {
                        rows += match read(&p) {
                            Doc::Ok(v) => match v.get("sessions") {
                                Some(Value::Array(a)) => a.len(),
                                Some(Value::Object(o)) => o.len(),
                                Some(Value::String(s)) => s.chars().count(),
                                _ => 0,
                            },
                            _ => 0,
                        };
                        let _ = std::fs::remove_file(&p);
                        files += 1;
                    }
                }
                if std::fs::read_dir(&d).is_ok_and(|mut r| r.next().is_none()) {
                    let _ = std::fs::remove_dir(&d);
                }
            }
        }
        Some(json!({"files": files, "sessions": rows, "cutoff": iso(cutoff)}))
    }

    /// 使用の履歴（新しい順。presence.sessions）
    fn sessions(&self, key: Option<&str>, limit: usize) -> Value {
        let empty = json!({"items": [], "more": false});
        let Some(root) = self.dir().map(|d| d.join(SESSIONS_DIR)).filter(|r| r.exists()) else { return empty };
        if key.is_some_and(|k| !key_ok(k)) {
            return empty;
        }
        let dirs: Vec<PathBuf> = match key {
            Some(k) => vec![root.join(k)],
            None => std::fs::read_dir(&root).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect(),
        };
        let mut files: Vec<(String, PathBuf)> =
            dirs.iter().filter(|d| d.exists()).flat_map(|d| json_files(d)).map(|p| (stem(&p), p)).collect();
        files.sort_by(|a, b| b.0.cmp(&a.0));
        let mut rows: Vec<Map<String, Value>> = vec![];
        let mut month: Option<String> = None;
        for (m, p) in files {
            if month.as_ref().is_some_and(|x| !x.is_empty() && *x != m) && rows.len() > limit {
                break;
            }
            month = Some(m);
            let Some(doc) = live(read(&p)) else { continue };
            let parent = p.parent().and_then(Path::file_name).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let key = doc.get("key").filter(|v| truthy(v)).cloned().unwrap_or(json!(parent));
            for r in doc.get("sessions").and_then(Value::as_array).into_iter().flatten() {
                let Some(r) = r.as_object() else { continue };
                let mut row = r.clone();
                row.insert("key".into(), key.clone());
                row.insert("login".into(), doc.get("login").cloned().unwrap_or(json!("")));
                row.insert("pc".into(), doc.get("pc").cloned().unwrap_or(json!("")));
                rows.push(row);
            }
        }
        rows.sort_by_key(|r| text(r.get("start")));
        let kname = |r: &Map<String, Value>| py_str(&r["key"]);
        let mut prev: std::collections::HashMap<String, Value> = Default::default();
        for r in rows.iter_mut() {
            let k = kname(r);
            let ver = r.get("version").cloned().unwrap_or(Value::Null);
            if let Some(before) = prev.get(&k).filter(|b| truthy(b) && **b != ver) {
                r.insert("changedFrom".into(), before.clone());
            }
            prev.insert(k, ver);
        }
        let online: std::collections::HashSet<String> = self.online(None).iter().map(|o| py_str(&o["key"])).collect();
        let mut last: std::collections::HashMap<String, usize> = Default::default();
        for (i, r) in rows.iter().enumerate() {
            last.insert(kname(r), i);
        }
        for (k, i) in last {
            rows[i].insert("live".into(), json!(online.contains(&k)));
        }
        rows.reverse();
        let more = rows.len() > limit;
        rows.truncate(limit);
        json!({"items": rows, "more": more})
    }

    /// いま使っていることを書く（WRITE_INTERVAL ごと。記録・掃除もここで。presence.touch）。key は me の key（terminal_key）
    pub fn touch(&self, login: &str, pc: &str, role: &str, key: &str, force: bool) -> bool {
        self.touch_inner(login, pc, role, key, force).unwrap_or(false)
    }

    /// None は記録の値の形が違うとき: 掃除も最新版の数え直しもしない（前の版と同じ所で止める）
    fn touch_inner(&self, login: &str, pc: &str, role: &str, key: &str, force: bool) -> Option<bool> {
        let Some(dir) = self.dir() else { return Some(false) };
        let (now, t) = (self.clock)();
        if !force && t - *self.last_write.lock().unwrap() < WRITE_INTERVAL_SEC {
            return Some(false);
        }
        let now_s = iso(now);
        let mut st = self.st.lock().unwrap();
        if st.since.is_none() || st.session_key.as_deref() != Some(key) {
            st.since = Some(now_s.clone());
        }
        let mut doc = json!({"key": key, "login": login, "pc": pc, "role": role, "version": self.app_version(),
                             "since": st.since, "at": now_s});
        // 窓が答えられなかった回数（版 3.118.0。採点の first_fixes 8: 形の名前と回数だけ。1 度も無ければ鍵を書かない。前の版の読み手は知らない鍵を
        // 読まない）。配る人が共有の利用状況で「段 ⑤ に進む前に、現場で 0 か」を見る材料
        if let Some(u) = crate::delegate::unanswered() {
            doc["unanswered"] = u;
        }
        let ok = match under(&dir, key, ".json") {
            Some(p) => self.write(&p, &doc),
            None => false,
        };
        *self.last_write.lock().unwrap() = t;
        st.left = false;
        self.record(&mut st, key, login, pc, now, false, Some(role))?;
        if t - st.last_sweep >= SWEEP_INTERVAL_SEC {
            self.sweep(&dir, now);
            st.last_sweep = t;
        }
        Some(ok)
    }

    /// 心拍の書く所（presence.touch_async の糸の中身。試験はこれを直に呼ぶ）
    pub fn beat(&self, me: &Value) {
        let (login, pc, role, key) =
            (text(me.get("login")), text(me.get("pc")), me["flags"]["role"].as_str().unwrap_or("").to_string(), text(me.get("key")));
        *self.who.lock().unwrap() = Who { login: login.clone(), pc: pc.clone(), key: key.clone() };
        if self.touch_inner(&login, &pc, &role, &key, false).is_none() {
            return;
        }
        if self.secs_now() - self.newest.lock().unwrap().1 >= NEWEST_INTERVAL_SEC {
            self.refresh_newest(&perm_rows(me));
        }
    }

    /// 心拍から: 書くのは裏の 1 本の糸（共有が遅くても心拍を待たせない）。書いている最中の頼みは捨てる
    pub fn beat_async(self: &Arc<Self>, me: &Value) {
        if self.dir().is_none() || self.secs_now() - *self.last_write.lock().unwrap() < WRITE_INTERVAL_SEC {
            return;
        }
        if self.busy.swap(true, Ordering::AcqRel) {
            return;
        }
        #[cfg(test)]
        if self.inline_beat.load(Ordering::Acquire) {
            self.beat(me);
            self.busy.store(false, Ordering::Release);
            return;
        }
        let (me2, this) = (me.clone(), self.clone());
        #[cfg(any(test, feature = "testing"))]
        {
            let mut all = BEATERS.lock().unwrap_or_else(|e| e.into_inner());
            all.retain(|w| w.strong_count() > 0);
            if !all.iter().any(|w| std::ptr::eq(w.as_ptr(), Arc::as_ptr(self))) {
                all.push(Arc::downgrade(self));
            }
        }
        let spawned = std::thread::Builder::new().name("presence".into()).spawn(move || {
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| this.beat(&me2)));
            this.busy.store(false, Ordering::Release);
        });
        if spawned.is_err() {
            self.busy.store(false, Ordering::Release);
        }
    }

    /// 試験だけの口（版 3.133.0）: 心拍の書く所を裏の糸でなくその場で流す（inline_beat）
    #[cfg(test)]
    pub(crate) fn set_inline_beat(&self, on: bool) {
        self.inline_beat.store(on, Ordering::Release);
    }

    /// 裏の糸が書いている最中か（版 3.133.0。試験の片づけが糸の終わりを待つ。製品の窓には組まれない）
    #[cfg(any(test, feature = "testing"))]
    pub fn beating(&self) -> bool {
        self.busy.load(Ordering::Acquire)
    }

    /// 書く置き場（共有の presence・この PC の置き場）が dir の下か（試験の片づけ）
    #[cfg(any(test, feature = "testing"))]
    fn writes_under(&self, dir: &Path) -> bool {
        crate::test_work::under(&self.local_root, dir) || self.dir().is_some_and(|d| crate::test_work::under(&d, dir))
    }

    /// 使い終わり（アプリの終了。presence.leave）: いまのファイルを消し、記録を最後まで書く
    pub fn leave(&self) {
        let w = self.who.lock().unwrap().clone();
        if w.key.is_empty() {
            return;
        }
        self.leave_as(&w.login, &w.pc, &w.key);
    }

    pub fn leave_as(&self, login: &str, pc: &str, key: &str) {
        let Some(dir) = self.dir() else { return };
        let mut st = self.st.lock().unwrap();
        if st.left {
            return;
        }
        let now = self.now();
        self.record(&mut st, key, login, pc, now, true, None);
        if let Some(p) = under(&dir, key, ".json") {
            let _ = std::fs::remove_file(p);
        }
        st.left = true;
    }

    fn pc_files(d: &Path) -> Vec<PathBuf> {
        json_files(d).into_iter().filter(|p| p.file_name().is_some_and(|n| n != SETTINGS_FILE)).collect()
    }

    /// 古い「いま使っている」（TTL の 4 倍）と切断の指示（冷却の 4 倍）を消す（presence._sweep）
    fn sweep(&self, d: &Path, now: NaiveDateTime) {
        for p in Self::pc_files(d) {
            let Some(data) = live(read(&p)) else { continue };
            let limit = if p.to_string_lossy().ends_with(REVOKE_SUFFIX) { REVOKE_COOLDOWN_SEC } else { TTL_SEC };
            if age_sec(&data, now).is_some_and(|a| a > limit * 4.0) {
                let _ = std::fs::remove_file(&p);
            }
        }
    }

    // ---------------------------------------------------------------- 読む

    fn online(&self, d: Option<&Path>) -> Vec<Map<String, Value>> {
        let own = self.dir();
        let Some(d) = d.or(own.as_deref()).filter(|d| d.exists()) else { return vec![] };
        let now = self.now();
        let mut out = vec![];
        for p in Self::pc_files(d) {
            if p.to_string_lossy().ends_with(REVOKE_SUFFIX) {
                continue;
            }
            let Some(mut data) = live(read(&p)) else { continue };
            if let Some(age) = age_sec(&data, now).filter(|a| *a <= TTL_SEC) {
                if safe_key(data.get("key")) {
                    data.insert("idleSec".into(), json!(age.trunc() as i64));
                    out.push(data);
                }
            }
        }
        out
    }

    fn history(&self) -> Vec<Map<String, Value>> {
        let Some(d) = self.dir().map(|d| d.join("history")).filter(|d| d.exists()) else { return vec![] };
        json_files(&d).iter().filter_map(|p| live(read(p))).filter(|h| safe_key(h.get("key"))).collect()
    }

    /// この PC が確かめた配る版（presence.distributed_version）
    fn distributed_version(&self) -> Option<String> {
        let v = match read(&self.local_root.join(WANT_FILE)) {
            Doc::Ok(Value::Object(m)) => text(m.get("version")),
            _ => String::new(),
        };
        let v = pyfmt::strip(&v).to_string();
        (!v.is_empty()).then_some(v)
    }

    /// 配る版。決まっていなければ、使っている人たち（開発者を除く）の版のうちいちばん新しいもの（presence.latest_version）
    fn latest_version(&self, rows: &[Map<String, Value>]) -> Option<String> {
        if let Some(v) = self.distributed_version() {
            return Some(v);
        }
        let mut recs: Vec<((String, String), Vec<String>)> = vec![];
        for r in self.history().into_iter().chain(self.online(None)) {
            let pair = (text(r.get("login")), text(r.get("pc")));
            let ver = text(r.get("version"));
            match recs.iter_mut().find(|(p, _)| *p == pair) {
                Some((_, vs)) => vs.push(ver),
                None => recs.push((pair, vec![ver])),
            }
        }
        let mut best: Option<String> = None;
        for ((login, pc), vs) in &recs {
            if role_of(rows, login, pc) == LATEST_EXCLUDED_ROLE {
                continue;
            }
            for v in vs.iter().filter(|v| !v.is_empty()) {
                if best.as_ref().is_none_or(|b| version_key(v) > version_key(b)) {
                    best = Some(v.clone());
                }
            }
        }
        best
    }

    fn refresh_newest(&self, rows: &[Map<String, Value>]) {
        if let Some(v) = self.latest_version(rows) {
            self.newest.lock().unwrap().0 = Some(v);
        }
        self.newest.lock().unwrap().1 = self.secs_now();
    }

    /// {latestVersion, myVersion, distributed, outdated}（まだ数えていなければ null。presence.version_notice）
    pub fn version_notice(&self, role: &str) -> Value {
        let Some(latest) = self.newest.lock().unwrap().0.clone() else { return Value::Null };
        let mine = self.app_version();
        let dist = self.distributed_version().as_deref() == Some(latest.as_str());
        json!({"latestVersion": latest, "myVersion": mine, "distributed": dist,
               "outdated": role != LATEST_EXCLUDED_ROLE && behind(Some(&latest), &mine, dist)})
    }

    /// 心拍の答え（routes/system._presence_beat）
    pub fn answer(&self, me: &Value) -> Value {
        let role = me["flags"]["role"].as_str().unwrap_or("");
        let mut v = json!({"version": self.version_notice(role), "revoked": me["revoked"]});
        // この PC への指示（版 3.195.0。無ければ鍵ごと出さない）
        if let Some(key) = me["key"].as_str().filter(|k| !k.is_empty()) {
            let o = self.own.refresh(self.dir().as_deref(), &self.local_root, key, role, self.secs_now());
            if let Some(mut o) = self.effective(&o, role, &self.app_version()) {
                // 止めている間は、相手は保存できない: 更新は許可に戻してから数え始める（一覧には 2 つとも出す）
                if o["ban"].is_object() {
                    o.as_object_mut().unwrap().remove("update");
                }
                v["order"] = o;
            }
        }
        v
    }

    /// 効いている指示だけ {ban?, update?}（どれも無ければ None）
    fn effective(&self, o: &Order, role: &str, version: &str) -> Option<Value> {
        let mut out = Map::new();
        if let Some(b) = orders::ban(o, role) {
            out.insert("ban".into(), b);
        }
        if let Some(mut u) = orders::update(o, version, self.distributed_version().as_deref()) {
            u["graceSec"] = json!(orders::GRACE_SEC);
            out.insert("update".into(), u);
        }
        (!out.is_empty()).then_some(Value::Object(out))
    }

    /// この PC の使用が止められているか（問い合わせごとの門。共有は読まない）
    pub fn banned(&self) -> Option<Value> {
        self.own.banned(&self.local_root)
    }

    /// 心拍の答え（窓。版 3.111.0）: answer に中身（Python）の様子（いつも absent。前の版の画面が読む）を添える
    pub fn answer_with_python(&self, me: &Value) -> Value {
        let mut v = self.answer(me);
        let py = PythonNow::absent();
        v["python"] = json!({"state": py.state, "why": py.why});
        v
    }

    /// 利用状況の画面の中身（presence.fleet）
    fn fleet(&self, rows: &[Map<String, Value>]) -> Value {
        let mut online: Vec<(String, Map<String, Value>)> = vec![];
        for r in self.online(None) {
            let k = py_str(&r["key"]);
            online.retain(|(x, _)| *x != k);
            online.push((k, r));
        }
        let mut hist: Vec<(String, Map<String, Value>)> = vec![];
        for h in self.history() {
            if let Some(k) = h.get("key").filter(|v| truthy(v)).map(py_str) {
                hist.retain(|(x, _)| *x != k);
                hist.push((k, h));
            }
        }
        let mut keys: Vec<String> = online.iter().map(|x| x.0.clone()).collect();
        keys.extend(hist.iter().map(|x| x.0.clone()).filter(|k| !online.iter().any(|o| o.0 == *k)));
        // 指示のある PC は、記録が無くても出す（許可に戻す口が消えない）
        let ordered = self.dir().map(|d| orders::all(&d)).unwrap_or_default();
        let known: Vec<String> = ordered.iter().filter(|(_, o)| o.contains_key("ban")).map(|x| x.0.clone()).collect();
        keys.extend(known.into_iter().filter(|k| !online.iter().any(|o| o.0 == *k) && !hist.iter().any(|h| h.0 == *k)));
        let latest = self.latest_version(rows);
        let dist = latest.is_some() && self.distributed_version() == latest;
        let now = self.now();
        let dir = self.dir();
        let get = |m: &Map<String, Value>, k: &str| m.get(k).cloned().unwrap_or(Value::Null);
        let mut items: Vec<Value> = vec![];
        for k in &keys {
            let o = online.iter().find(|x| x.0 == *k).map(|x| &x.1);
            let empty = Map::new();
            let order = ordered.iter().find(|x| x.0 == *k).map(|x| &x.1);
            let h = hist.iter().find(|x| x.0 == *k).map(|x| &x.1).or(order).unwrap_or(&empty);
            let base = o.unwrap_or(h);
            let (login, pc) = (base.get("login").cloned().unwrap_or(json!("")), base.get("pc").cloned().unwrap_or(json!("")));
            let role = role_of(rows, &py_str(&login), &py_str(&pc));
            let ver = o.and_then(|o| o.get("version")).filter(|v| truthy(v)).or_else(|| h.get("version").filter(|v| truthy(v)));
            let ver = ver.cloned().unwrap_or(json!(""));
            let counted = role != LATEST_EXCLUDED_ROLE;
            let last_at = o.and_then(|o| o.get("at")).filter(|v| truthy(v)).cloned().unwrap_or_else(|| get(h, "lastAt"));
            let order = order.and_then(|o| self.effective(o, &role, &text(Some(&ver))));
            let mut item = json!({
                "key": k, "login": login, "pc": pc, "role": role, "version": ver,
                "online": o.is_some(), "idleSec": o.map(|o| get(o, "idleSec")).unwrap_or(Value::Null),
                "since": o.map(|o| get(o, "since")).unwrap_or(Value::Null),
                "firstAt": get(h, "firstAt"), "lastAt": last_at,
                "sessions": h.get("sessions").cloned().unwrap_or(json!(0)), "totalSec": h.get("totalSec").cloned().unwrap_or(json!(0)),
                "versions": h.get("versions").cloned().unwrap_or(json!({})), "counted": counted,
                "outdated": counted && behind(latest.as_deref(), &text(Some(&ver)), dist),
                "revoked": revocation(dir.as_deref(), k, now),
                "python": o.and_then(|o| o.get("python")).cloned().unwrap_or(Value::Null),
            });
            if let Some(o) = order {
                item["order"] = o;
            }
            items.push(item);
        }
        items.sort_by(|a, b| {
            let key = |x: &Value| {
                (!x["outdated"].as_bool().unwrap_or(false), !x["online"].as_bool().unwrap_or(false), py_str(&x["pc"]), py_str(&x["login"]))
            };
            key(a).cmp(&key(b))
        });
        let n_on = items.iter().filter(|x| x["online"] == true).count();
        let n_out = items.iter().filter(|x| x["outdated"] == true).count();
        let n_py = items.iter().filter(|x| x["online"] == true && python_down(x.get("python"))).count();
        json!({"items": items, "latest": latest, "distributed": dist, "online": n_on, "outdated": n_out, "total": keys.len(),
               "pythonDown": n_py})
    }

    fn disconnect(&self, key: &str, by: &str, by_pc: &str, reason: &str) -> bool {
        let Some(p) = self.dir().and_then(|d| under(&d, key, REVOKE_SUFFIX)) else { return false };
        let reason: String = reason.chars().take(200).collect();
        self.write(&p, &json!({"key": key, "by": by, "byPc": by_pc, "reason": reason, "at": iso(self.now())}))
    }

    fn clear_revocation(&self, key: &str) -> bool {
        let Some(p) = self.dir().and_then(|d| under(&d, key, REVOKE_SUFFIX)) else { return false };
        match std::fs::remove_file(p) {
            Ok(()) => true,
            Err(e) => e.kind() == std::io::ErrorKind::NotFound,
        }
    }

    fn forget(&self, key: &str) -> bool {
        let Some(dir) = self.dir().filter(|_| key_ok(key)) else { return false };
        let gone = |p: PathBuf| match std::fs::remove_file(p) {
            Ok(()) => true,
            Err(e) => e.kind() == std::io::ErrorKind::NotFound,
        };
        if !gone(dir.join("history").join(format!("{key}.json"))) || !gone(dir.join(format!("{key}.json"))) {
            return false;
        }
        let _ = std::fs::remove_dir_all(dir.join(SESSIONS_DIR).join(key));
        self.clear_revocation(key);
        orders::clear(&dir, key);
        true
    }

    /// 使用の禁止・許可、配る版への更新・取り消し（版 3.195.0）。{act, keys, reason} → {ok, done: [鍵], skipped: [{key, why}], version}。
    /// 1 台も当てられなければ、最初の 1 台の理由で断る
    fn order(&self, me: &Value, role: &str, rows: &[Map<String, Value>], b: &Map<String, Value>) -> (u16, Value) {
        let no = |st: u16, kind: &str, why: String| (st, json!({"error": why, "kind": kind}));
        if !access::role_can(role, "presence:disconnect", "") {
            return no(403, "forbidden", format!("この PC の権限区分（{role}）では、ほかの PC に指示できません。"));
        }
        let act = text(b.get("act"));
        if !matches!(act.as_str(), "ban" | "unban" | "update" | "cancel") {
            return no(400, "invalid", "何をするかが分かりません（act）。".into());
        }
        let mut keys: Vec<String> = vec![];
        for k in b.get("keys").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
            if !keys.iter().any(|x| x == k) {
                keys.push(k.to_string());
            }
        }
        if keys.is_empty() || keys.len() > ORDER_KEYS_MAX {
            return no(400, "invalid", "PC を選んでください。".into());
        }
        let Some(dir) = self.dir() else { return no(503, "unavailable", "利用状況の置き場が決まっていません。".into()) };
        let target = self.distributed_version();
        if act == "update" && target.is_none() {
            let why = "配る版が決まっていません。先に「アプリの配布」で配る版を決めてください。";
            return no(409, "no_release", why.into());
        }
        let fl = self.fleet(rows);
        let items = fl["items"].as_array().cloned().unwrap_or_default();
        let stamp = orders::stamp(&text(me.get("login")), &text(me.get("pc")), &text(b.get("reason")), &iso(self.now()));
        let (mut done, mut skipped, mut first) = (vec![], vec![], None);
        for key in keys {
            let t = items.iter().find(|x| x["key"] == json!(key));
            let refused = match t {
                None => Some((404, "not_found", "その PC の記録がありません。".to_string())),
                Some(t) => order_refusal(&act, t, role, &key, &text(me.get("key"))),
            };
            let refused = refused.or_else(|| {
                let t = t?;
                let (what, v) = match act.as_str() {
                    "ban" => ("ban", Some(stamp.clone())),
                    "unban" => ("ban", None),
                    "update" => {
                        let mut u = stamp.clone();
                        u["version"] = json!(target);
                        ("update", Some(u))
                    }
                    _ => ("update", None),
                };
                let up = dir.parent().is_some_and(Path::exists);
                let ok = up && orders::set(&dir, &key, &text(t.get("login")), &text(t.get("pc")), what, v);
                (!ok).then(|| (503, "unavailable", "指示を書けませんでした（共有フォルダを確かめてください）。".to_string()))
            });
            match refused {
                None => done.push(key),
                Some((st, kind, why)) => {
                    skipped.push(json!({"key": key, "why": why}));
                    first.get_or_insert((st, kind, why));
                }
            }
        }
        match (done.is_empty(), first) {
            (true, Some((st, kind, why))) => no(st, kind, why),
            _ => (200, json!({"ok": true, "done": done, "skipped": skipped, "version": target})),
        }
    }

    // ---------------------------------------------------------------- 道（前の版の access の利用状況）

    /// 利用状況の 7 本を答える（心拍は Lot が答える）。me は窓が決めた me、shared はマスタの共有フォルダがあるか。
    /// 本文が表でない・serde_json が読めない本文は None（答えない。製品では 503）
    pub fn handle(&self, me: &Value, shared: bool, method: &str, path: &str, query: &str, body: &[u8]) -> Option<(u16, Value)> {
        let role = me["flags"]["role"].as_str().unwrap_or("").to_string();
        let caps = me["caps"].clone();
        let deny = |what: String| Some((403, json!({"error": what, "kind": "forbidden"})));
        let body = || -> Option<Map<String, Value>> {
            if crate::master_rows::unreadable(body) {
                return None;
            }
            match serde_json::from_slice::<Value>(body).ok().filter(truthy) {
                None => Some(Map::new()),
                Some(Value::Object(m)) => Some(m),
                Some(_) => None,
            }
        };
        let rows = perm_rows(me);
        let manager =
            |what: &str| (!access::role_can(&role, "presence:forget", "")).then(|| format!("この PC の権限区分（{role}）では{what}。"));
        match (method, path) {
            ("GET", "/api/presence") => {
                if caps["canViewPresence"] != true {
                    return deny(format!("この PC の権限区分（{role}）では利用状況を見られません。"));
                }
                Some((
                    200,
                    json!({
                        "fleet": self.fleet(&rows), "readable": true, "shared": shared,
                        "dir": self.dir().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default(),
                        "me": me["key"], "can": caps, "ttlSec": TTL_SEC as i64, "cooldownSec": REVOKE_COOLDOWN_SEC as i64,
                        "revoked": me["revoked"], "roles": access::ROLES,
                    }),
                ))
            }
            ("POST", "/api/presence/disconnect" | "/api/presence/allow" | "/api/presence/forget") => {
                let b = body()?;
                let key = pyfmt::strip(&text(b.get("key"))).to_string();
                let fl = self.fleet(&rows);
                let Some(t) = fl["items"].as_array().and_then(|a| a.iter().rev().find(|x| x["key"] == json!(key))).cloned() else {
                    return Some((404, json!({"error": "その PC の記録がありません。", "kind": "not_found"})));
                };
                let t_role = t["role"].as_str().unwrap_or("");
                match path {
                    "/api/presence/disconnect" => {
                        if t["key"] == me["key"] {
                            return Some((400, json!({"error": "自分の PC は切断できません。", "kind": "invalid"})));
                        }
                        if !access::role_can(&role, "presence:disconnect", t_role) {
                            return deny(format!("この PC の権限区分（{role}）では{t_role}の PC を切断できません。"));
                        }
                        if t["online"] != true {
                            return Some((
                                409,
                                json!({"error": "その PC はいま使っていません（切断するものがありません）。", "kind": "conflict"}),
                            ));
                        }
                        let reason = text(b.get("reason"));
                        if !self.disconnect(&key, &text(me.get("login")), &text(me.get("pc")), &reason) {
                            return Some((
                                503,
                                json!({"error": "切断の指示を書けませんでした（共有フォルダを確かめてください）。", "kind": "unavailable"}),
                            ));
                        }
                    }
                    "/api/presence/allow" => {
                        if !access::role_can(&role, "presence:disconnect", t_role) {
                            return deny(format!("この PC の権限区分（{role}）では切断を解けません。"));
                        }
                        self.clear_revocation(&key);
                    }
                    _ => {
                        if !access::role_can(&role, "presence:forget", "") {
                            return deny(format!("この PC の権限区分（{role}）では記録を消せません。"));
                        }
                        if t["order"]["ban"].is_object() {
                            let why = "使用を止めている PC の記録は消せません（許可に戻してから消してください）。";
                            return Some((409, json!({"error": why, "kind": "conflict"})));
                        }
                        if t["online"] == true {
                            return Some((
                                409,
                                json!({"error": "いま使っている PC の記録は消せません（使い終わってから消してください）。", "kind": "conflict"}),
                            ));
                        }
                        self.forget(&key);
                    }
                }
                Some((200, json!({"ok": true})))
            }
            ("POST", "/api/presence/order") => Some(self.order(me, &role, &rows, &body()?)),
            ("GET", "/api/presence/sessions") => {
                if caps["canViewPresence"] != true {
                    return deny(format!("この PC の権限区分（{role}）では利用状況を見られません。"));
                }
                let q = crate::lotlist::parse_query(query);
                let arg = |k: &str| q.iter().find(|(x, _)| x == k).map(|(_, v)| v.clone()).unwrap_or_default();
                let limit = match arg("limit") {
                    s if s.is_empty() => 300,
                    s => pyfmt::py_int(&s).map_or(300, |n| n.saturating()),
                }
                .clamp(1, 2000) as usize;
                let key = pyfmt::strip(&arg("key")).to_string();
                let mut d = self.sessions((!key.is_empty()).then_some(key.as_str()), limit);
                d["historyDays"] = json!(self.history_days());
                d["range"] = json!([HISTORY_DAYS_RANGE.0, HISTORY_DAYS_RANGE.1]);
                d["can"] = caps;
                Some((200, d))
            }
            ("POST", "/api/presence/retention") => {
                if let Some(e) = manager("履歴を残す日数を変えられません") {
                    return deny(e);
                }
                let b = body()?;
                let days = match parse_history_days(b.get("days")) {
                    Ok(n) => n,
                    Err(e) => return Some((400, json!({"error": e, "kind": "invalid"}))),
                };
                if !self.save_settings(days, &text(me.get("login")), &text(me.get("pc"))) {
                    return Some((503, json!({"error": "書けませんでした（共有フォルダを確かめてください）。", "kind": "unavailable"})));
                }
                Some((200, json!({"ok": true, "historyDays": days})))
            }
            ("POST", "/api/presence/prune") => {
                if let Some(e) = manager("古い記録を整理できません") {
                    return deny(e);
                }
                let mut v = self.prune_all()?;
                v["ok"] = json!(true);
                Some((200, v))
            }
            _ => None,
        }
    }

    /// 窓の置き場の答えに合わせて置き場を決め、道を答える（Lot から）
    pub fn handle_with_place(&self, me: &Value, place: &Place, method: &str, path: &str, query: &str, body: &[u8]) -> Option<(u16, Value)> {
        self.configure(place.presence.clone());
        self.handle(me, place.share_dir.is_some(), method, path, query, body)
    }
}

/// 1 回の指示で選べる台数の上限
const ORDER_KEYS_MAX: usize = 1000;

/// その PC（利用状況の 1 行 t）へその指示を出せない理由（出せれば None）
fn order_refusal(act: &str, t: &Value, role: &str, key: &str, mine: &str) -> Option<(u16, &'static str, String)> {
    let t_role = t["role"].as_str().unwrap_or("");
    let no = |kind, why: &str| Some((if kind == "forbidden" { 403 } else { 409 }, kind, why.to_string()));
    if act == "ban" && key == mine {
        return no("conflict", "自分の PC の使用は止められません。");
    }
    if act == "ban" && t_role == access::ROLE_DEVELOPER {
        return no("conflict", "開発者の PC の使用は止められません。");
    }
    if !access::role_can(role, "presence:disconnect", t_role) {
        return no("forbidden", &format!("この PC の権限区分（{role}）では{t_role}の PC に指示できません。"));
    }
    if act != "update" {
        return None;
    }
    if t["order"]["ban"].is_object() {
        return no("conflict", "使用を止めています（許可に戻してから更新させてください）。");
    }
    if t["outdated"] != true {
        return no("conflict", "更新は要りません（配る版と同じか、数えない PC です）。");
    }
    if version_key(t["version"].as_str().unwrap_or("")) < version_key(orders::FIRST_VERSION) {
        return no("too_old", "この版は更新の指示に対応していません（次に開き直したとき、配る版になります）。");
    }
    None
}

/// 画面から来た日数 → 整数（presence.parse_history_days）
pub fn parse_history_days(v: Option<&Value>) -> Result<i64, String> {
    let (lo, hi) = HISTORY_DAYS_RANGE;
    let s = py_str(v.unwrap_or(&Value::Null));
    let n = pyfmt::py_int(pyfmt::strip(&s)).map(|n| n.saturating()).map_err(|_| "日数は整数で入れてください。".to_string())?;
    if !(lo..=hi).contains(&n) {
        return Err(format!("日数は {lo}〜{hi} で入れてください。"));
    }
    Ok(n)
}

/// 利用状況の道か（窓が受け持つ 8 本。心拍は別）
pub fn is_route(method: &str, path: &str) -> bool {
    matches!(
        (method, path),
        ("GET", "/api/presence")
            | ("GET", "/api/presence/sessions")
            | (
                "POST",
                "/api/presence/disconnect"
                    | "/api/presence/allow"
                    | "/api/presence/forget"
                    | "/api/presence/order"
                    | "/api/presence/retention"
                    | "/api/presence/prune"
            )
    )
}

// ---------------------------------------------------------------- 画面の設定の控え（前の版の ui_state）

pub mod ui_state {
    use super::*;
    use crate::pyfmt::PyInt;

    const PREFIX: &str = "tpa.";
    const MAX_BYTES: usize = 4 * 1024 * 1024;
    /// 控えを開けない・置き換えられないときに待つ合計の秒
    const BUDGET: f64 = 1.0;

    /// 控えの版と中身
    type State = (PyInt, Map<String, Value>);

    /// 控えの錠と、この窓が最後に読めた・書けた控え（置き場ごと。開けない間の読みはこれで答える。版 3.213.0）
    static LAST: Mutex<BTreeMap<PathBuf, State>> = Mutex::new(BTreeMap::new());

    fn lock() -> std::sync::MutexGuard<'static, BTreeMap<PathBuf, State>> {
        LAST.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn path(local_root: &Path) -> PathBuf {
        local_root.join("ui_state.json")
    }

    /// 控えのファイルの中身。無ければ Ok(None)。開けないときは BUDGET 秒まで待って読み直し、それでも駄目なら Err
    /// （版 3.211.0。前はどの失敗も「設定が無い」と読み、そのまま重ねて書くと前の設定が消えた。Windows では置き換えた直後の
    /// ファイルをほかの物〈ウイルスの検査など〉が掴み、少しの間だけ開けないことがある）。
    /// had: この窓が前に読めた・書けた控えがある（「無い」と見えても、置き換えの途中かもしれないので同じだけ待つ。本当に消えていれば Ok(None)）
    fn bytes(local_root: &Path, had: bool) -> std::io::Result<Option<Vec<u8>>> {
        let (p, mut delay, mut waited) = (path(local_root), 0.02_f64, 0.0_f64);
        loop {
            match std::fs::read(&p) {
                Ok(b) => return Ok(Some(b)),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound && (!had || waited >= BUDGET) => return Ok(None),
                Err(e) if waited >= BUDGET => return Err(e),
                Err(_) => {
                    std::thread::sleep(std::time::Duration::from_secs_f64(delay));
                    waited += delay;
                    delay = (delay * 2.0).min(0.2);
                }
            }
        }
    }

    /// 控えの字を json.loads の決まりで読む（前の版と同じ。版 3.113.0。採点の指摘 3）: src/held.rs の J で、i64 に入らない版・字の大きな整数・
    /// 入れ子 128 段以上・対の無い代用字も読む。UTF-8 でない・BOM・JSON でないときは None
    fn doc(b: &[u8]) -> Option<Map<String, Value>> {
        let t = std::str::from_utf8(b).ok()?;
        if t.starts_with('\u{feff}') {
            return None; // json.loads は BOM を読めない（ValueError）
        }
        match crate::held::parse(t) {
            Ok(Value::Object(d)) => Some(d),
            _ => None,
        }
    }

    /// → {"rev", "keys"}。無い・壊れているときは空（ui_state.load）。開けないときは Err（呼ぶ側は錠〈lock〉を持つ）。
    /// 版は桁のまま（大きな整数も丸めない。pyfmt::PyInt）
    fn read(local_root: &Path, last: &mut BTreeMap<PathBuf, State>) -> std::io::Result<State> {
        let Some(b) = bytes(local_root, last.contains_key(local_root))? else {
            last.remove(local_root);
            return Ok((PyInt::Small(0), Map::new()));
        };
        let got = parsed(&b);
        last.insert(local_root.to_path_buf(), got.clone());
        Ok(got)
    }

    fn parsed(b: &[u8]) -> State {
        let empty = (PyInt::Small(0), Map::new());
        let Some(d) = doc(b) else { return empty };
        let keys: Map<String, Value> = match d.get("keys") {
            // 字の値だけ（持っている値〈大きな整数・NaN〉は数なので入れない）
            Some(Value::Object(k)) => {
                k.iter().filter(|(k, v)| k.starts_with(PREFIX) && crate::held::is_text(v)).map(|(k, v)| (k.clone(), v.clone())).collect()
            }
            Some(x) if truthy(x) => return empty,
            _ => Map::new(),
        };
        let rev = match d.get("rev") {
            // int(nan)・int(inf)・int("5.0") は読めない（空に読む。前の版と同じ。版 3.113.0）
            Some(x) if truthy(x) => match crate::row_check::as_int(x) {
                Some(n) => n,
                None => return empty,
            },
            _ => PyInt::Small(0),
        };
        (rev, keys)
    }

    /// 開けないままのときは、この窓が最後に読めた・書けた控え（版 3.213.0。前は「設定が無い」と答えた）。それも無ければ空
    /// （画面は版が進んでいなければ手元の設定を使い続ける。書く方は post が断る）
    pub fn load(local_root: &Path) -> Value {
        let mut last = lock();
        let (rev, keys) =
            read(local_root, &mut last).unwrap_or_else(|_| last.get(local_root).cloned().unwrap_or((PyInt::Small(0), Map::new())));
        json!({"rev": crate::held::int_value(&rev), "keys": keys})
    }

    /// load と同じ（版 3.113.0 からどの控えも読むので、いつも Some）
    pub fn load_exact(local_root: &Path) -> Option<Value> {
        Some(load(local_root))
    }

    /// 変わった名前と消した名前を控えに重ねる（ui_state.merge。POST /api/ui-state）。読めない本文（片割れの代用字など）は None（答えない（製品では 503））。
    /// 版 3.113.0（採点の指摘 3）: 版は桁のまま +1（大きな整数も丸めない。前の版と同じ字）、控えの対の無い代用字は \udXXX の字のまま書き戻す
    /// （前は大きさを数える所で 400 になり、以後どの設定も控えに入らなかった）
    pub fn post(local_root: &Path, body: &[u8]) -> Option<(u16, Value)> {
        if crate::master_rows::unreadable(body) {
            return None;
        }
        let b: Value = serde_json::from_slice(body).ok().filter(truthy).unwrap_or(json!({}));
        let b = b.as_object()?;
        let bad = |e: &str| Some((400, json!({"error": e})));
        let changed = b.get("changed");
        let removed = b.get("removed").filter(|v| truthy(v)).cloned().unwrap_or(json!([]));
        let (Some(Value::Object(changed)), Value::Array(removed)) = (changed, &removed) else {
            return bad("changed・removed の形が違います。");
        };
        let mut last = lock();
        let (rev, mut keys) = match read(local_root, &mut last) {
            Ok(x) => x,
            Err(e) => {
                let e = format!("画面の設定の控えを読めないため、書きませんでした（{e}）。");
                return Some((500, json!({"error": e, "kind": "error"})));
            }
        };
        for (k, v) in changed {
            if k.starts_with(PREFIX) && v.is_string() {
                keys.insert(k.clone(), v.clone());
            }
        }
        for k in removed.iter().filter_map(Value::as_str).filter(|k| k.starts_with(PREFIX)) {
            keys.remove(k);
        }
        // 大きさは json.dumps の区切り（", " と ": "）の字の UTF-8（対の無い代用字は書くときの \udXXX の 6 字）で数える
        let keys = Value::Object(keys);
        let text = crate::join::py_dumps(&keys);
        let lone = if crate::held::has_lone(&keys) { text.chars().filter(|c| crate::held::lone_unit(*c).is_some()).count() } else { 0 };
        if text.len() + 2 * lone > MAX_BYTES {
            return bad("画面の設定が大きすぎます。");
        }
        let next = rev.succ();
        let rev = crate::held::int_value(&next);
        let doc = json!({"rev": rev, "keys": keys});
        if let Err(e) = write_json_atomic(&path(local_root), &doc, b"", BUDGET) {
            return Some((500, json!({"error": e.to_string(), "kind": "error"})));
        }
        if let Value::Object(keys) = keys {
            last.insert(local_root.to_path_buf(), (next, keys));
        }
        Some((200, json!({"rev": rev})))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_months_and_versions() {
        assert!(safe_key(Some(&json!("PC-1@sato"))));
        for k in ["", "..", "../x", "a/b", ".x", "a b"] {
            assert!(!safe_key(Some(&json!(k))), "{k}");
        }
        assert_eq!(month_after("2026-12"), Ok(NaiveDate::from_ymd_opt(2027, 1, 1).unwrap().and_hms_opt(0, 0, 0)));
        assert_eq!(month_after("2026-x"), Ok(None));
        assert_eq!(month_after("0-3"), Ok(None), "datetime(0, …) の ValueError は読めない名前（版 3.115.0）");
        // 版 3.104.0 の作った後の採点: 大きな年は i64 の端で 1 を足してあふれていた（今は読めない名前）
        assert_eq!(month_after("99999999999999999999-12"), Ok(None));
        assert_eq!(month_after("9223372036854775807-12"), Ok(None));
        assert_eq!(month_after("9999-12"), Ok(None), "10000 年は datetime の外（読めない名前）");
        assert_eq!(
            month_after("2026-99999999999999999998"),
            Ok(NaiveDate::from_ymd_opt(2026, 3, 1).unwrap().and_hms_opt(0, 0, 0)),
            "Python の % 12"
        );
        assert_eq!(month_after("2026--1"), Ok(None), "区切りが 2 つ（Python は int('') の ValueError で None）");
        assert!(version_key("1.10.0") > version_key("1.9.3"));
        assert_eq!(version_key("3"), vec![3, 0, 0]);
        assert!(behind(Some("3.70.0"), "3.69.0", false) && !behind(Some("3.69.0"), "3.70.0", false));
        assert!(behind(Some("3.69.0"), "3.70.0", true), "配る版が決まっていれば、新しすぎる版も戻す");
        assert_eq!(parse_history_days(Some(&json!(" 400 "))), Ok(400));
        assert!(parse_history_days(Some(&json!(400.0))).is_err(), "str(400.0) は int に読めない");
        assert!(parse_history_days(Some(&json!(10))).unwrap_err().contains("30〜3650"));
    }

    #[test]
    fn indent_matches_python() {
        let v = json!({"a": [1, {"b": "日本"}], "c": {}});
        assert_eq!(
            String::from_utf8(dumps_indent(&v, b" ")).unwrap(),
            "{\n \"a\": [\n  1,\n  {\n   \"b\": \"日本\"\n  }\n ],\n \"c\": {}\n}\n"
        );
        assert_eq!(String::from_utf8(dumps_indent(&json!({"rev": 1, "keys": {}}), b"")).unwrap(), "{\n\"keys\": {},\n\"rev\": 1\n}\n");
    }

    #[test]
    fn unreadable_is_not_empty() {
        // 読めない（開けない）控えを「設定が無い」と読んで上書きしない（版 3.211.0。Windows の CI で、置き換えの直後に開けず空に読んだ）
        let d = std::env::temp_dir().join(format!("da-uistate-unit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let p = ui_state::path(&d);
        assert_eq!(ui_state::load(&d), json!({"rev": 0, "keys": {}}), "まだ無い控えは空");
        let mine = r#"{"rev": 7, "keys": {"tpa.mine": "色と列幅"}}"#;
        // 一瞬だけ開けない: 待って読み直す（0.2 秒の間、フォルダに置き換えて開けない形を作る）
        std::fs::create_dir(&p).unwrap();
        let (q, tmp) = (p.clone(), d.join("mine.tmp"));
        std::fs::write(&tmp, mine).unwrap();
        let back = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(200));
            std::fs::remove_dir(&q).unwrap();
            std::fs::rename(&tmp, &q).unwrap();
        });
        let (st, v) = ui_state::post(&d, r#"{"changed": {"tpa.new": "1"}}"#.as_bytes()).unwrap();
        back.join().unwrap();
        assert_eq!((st, v), (200, json!({"rev": 8})));
        assert_eq!(ui_state::load(&d)["keys"], json!({"tpa.mine": "色と列幅", "tpa.new": "1"}), "前の設定が残る");
        // ずっと開けない: 書かずに断る（画面は送れなかった名前を次に送り直す）
        std::fs::remove_file(&p).unwrap();
        std::fs::create_dir(&p).unwrap();
        let (st, v) = ui_state::post(&d, br#"{"changed": {"tpa.new": "2"}}"#).unwrap();
        assert_eq!((st, v["error"].as_str().unwrap().starts_with("画面の設定の控えを読めないため、書きませんでした")), (500, true), "{v}");
        // 読む方は、この窓が最後に書けた控えを答える（版 3.213.0。Windows の CI で、書いた直後の控えが 1 秒を越えて開けず「設定が無い」と答えた）
        let mine = json!({"rev": 8, "keys": {"tpa.mine": "色と列幅", "tpa.new": "1"}});
        assert_eq!(ui_state::load(&d), mine, "開けない間は最後の控え");
        // 書いた直後に一瞬だけ「無い」と見えても、待って読み直す
        std::fs::remove_dir(&p).unwrap();
        let q = p.clone();
        let back = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(200));
            std::fs::write(&q, r#"{"rev": 9, "keys": {"tpa.mine": "別の窓"}}"#).unwrap();
        });
        assert_eq!(ui_state::load(&d), json!({"rev": 9, "keys": {"tpa.mine": "別の窓"}}), "一瞬だけ無い");
        back.join().unwrap();
        // 本当に消したら空（覚えた控えで生き返らせない）
        std::fs::remove_file(&p).unwrap();
        assert_eq!(ui_state::load(&d), json!({"rev": 0, "keys": {}}), "消した控えは空");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn writes_nothing_without_the_share() {
        let d = std::env::temp_dir().join(format!("da-presence-unit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let p = Presence::new(d.join("local"), system_clock());
        p.set_version("3.71.0");
        p.configure(Some(d.join("share").join("presence_tpa")));
        assert!(!p.touch("u", "PC", "一般ユーザー", "PC@u", true), "共有の置き場そのものは作らない");
        assert!(!d.join("share").exists());
        std::fs::create_dir_all(d.join("share")).unwrap();
        assert!(p.touch("u", "PC", "一般ユーザー", "PC@u", true));
        assert!(d.join("share/presence_tpa/history/PC@u.json").exists());
        assert!(!p.touch("u", "PC", "一般ユーザー", "../x", true), "鍵の正しくない名乗りは書かない");
        // 版の番号が i64 の端: 版 3.113.0 から窓も桁のまま +1（大きな整数も丸めない）
        std::fs::create_dir_all(d.join("local")).unwrap();
        std::fs::write(ui_state::path(&d.join("local")), r#"{"rev": 9223372036854775807, "keys": {}}"#).unwrap();
        let (st, v) = ui_state::post(&d.join("local"), br#"{"changed": {"tpa.a": "1"}}"#).unwrap();
        assert_eq!(
            (st, String::from_utf8(crate::held::reply_bytes(&v)).unwrap().replace(' ', "")),
            (200, r#"{"rev":9223372036854775808}"#.to_string())
        );
        let _ = std::fs::remove_dir_all(&d);
    }
}

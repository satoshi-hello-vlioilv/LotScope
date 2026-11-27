//! 設定の束（版 3.84.0。Python の GET /api/lotlist/settings の答え）を窓が自分で組む。
//!
//! 前は窓が 10 秒ごとに Python へ束を尋ね、窓が受け持つ道（一覧・集計・ダッシュボード・保存の道・権限・使用の履歴・計算）も、
//! Python が答えないと全部 Python へ回していた（lot.rs の settings が Err）。この部品は同じ束を、配った設定（config/appsettings.json）と
//! マスタの置き場から組む。決まりの元は Python の 1 か所で、窓は Python から焼いた表（bundle_tables.json。前の版の道具 bundle-tables が焼き、
//! 古い表は 前の版の試験 test_bundle_tables が止める）と、ここに写した組み方を持つ。答えが Python と同じことは desktop/tests/bundle_parity.rs が
//! 焼いた表 desktop/tests/baked（前の版の答え合わせ役 settings） と突き合わせて確かめる。
//!
//! 組む物（前の版の lotlist の lotlist_settings・lists_settings・_access_place・_conversions と同じ）:
//! - source・refresh_seconds・stale_hours・table・page_size … 配った設定に参照先マスタ（path_settings）を重ねた lot_list（path_settings.effective）
//! - engine … 配った設定の desktop.lotlist_engine（既定 rust）
//! - conversions … 変換表の表（conversions.tables）と版の印（窓が読み直すかを決める字。Python の字とは別の形で、比べない）
//! - lists … hidden・work.canEditShifts は窓が権限を受け持つので null。dash（設備の名前・設備グループ・試験の「いま」）・sources（データ元の並び）・
//!   work（作業実績の決まりと登録）・shifts（勤務体系）
//! - access … who（名乗り。前の版の identity と同じ順）と place（マスタ・利用状況の置き場）。置き場の引っ越しの印をたどる係は窓の 1 つ
//!   （follow_moved。Python は窓が名乗ると印をたどらず、この PC の覚え master_share.json を読み直すだけ）
//! - calculation・uiProfileKeys
//!
//! 版 3.112.0（段 ③ の最初）から、窓は束を Python に尋ねない（尋ねる口〈lot.rs の AskSettings・main.rs の lot_settings〉を消した）。
//! 配った設定は Python の json.loads と同じく 1 か所（read_settings。src/held.rs の印の字で NaN・Infinity・大きな整数・代用字）で読み、
//! 段が表でない形（Python も落ちた形を含む）は、その段だけ組まず理由（settingsBroken・節の broken の stage）を付ける。置き場・名乗り・権限・
//! 更新の置き場は、どの段が壊れても組む。決めは仕様から人が書いた事例の表 program/tests/fixtures/appsettings_cases.json
//! （cargo test --test appsettings_cases。Python は 前の版の試験 test_appsettings_cases）。束を組まないのは、配った設定が読めず、この PC の
//! 覚えた置き場も無い（置き場が決まらない）ときだけ。

use crate::access::Place;
use crate::pyfmt::{self, PyInt};
use crate::worksum::{equipment_list, py_str};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::Instant;

static TABLES: LazyLock<Value> = LazyLock::new(|| serde_json::from_str(include_str!("bundle_tables.json")).expect("bundle_tables.json"));

/// Python から焼いた決まりの表（page.rs も使う）
pub fn tables() -> &'static Value {
    &TABLES
}

fn t(path: &[&str]) -> &'static Value {
    let mut v: &Value = &TABLES;
    for k in path {
        v = &v[*k];
    }
    v
}

/// 束・節を組めない理由（版 3.112.0 から Python に尋ねない: 節の broken か置き場が決まらない Err）。版 3.109.0 の作った後の採点の割れ 1: 組めない理由を作った所で、原因のマスタの行（file・row）と、
/// Python も同じ形で組めないか（python_too）を持つ（前は理由の字だけで、window_why が節のファイルの隔てた行を当て推量で原因と言った）
#[derive(Debug, Clone, PartialEq)]
pub struct Py {
    pub why: &'static str,
    /// 原因のマスタの名前（.json の前）と、その行（Inputs::row_no が何行目かを探す）
    pub file: Option<&'static str>,
    pub row: Option<Value>,
    /// Python も同じ所で落ちて節を組めない（窓が Python に尋ねても同じ。window にしない）
    pub python_too: bool,
    /// 字を組み立てた理由（版 3.112.0。置き場が決まらない理由など。あれば why より先に言う）
    pub text: Option<String>,
}

/// Py の作り（理由の字だけ。原因の行は at で添える）
#[allow(non_snake_case)]
pub fn Py(why: &'static str) -> Py {
    Py { why, file: None, row: None, python_too: false, text: None }
}

impl Py {
    /// 原因のマスタの行を添える（先に添えた物があればそのまま）
    pub fn at(mut self, file: &'static str, row: &Value) -> Py {
        if self.file.is_none() {
            self.file = Some(file);
            self.row = Some(row.clone());
        }
        self
    }

    /// Python も同じ形で落ちる（節は Python でも組めない）
    pub fn python_too(mut self) -> Py {
        self.python_too = true;
        self
    }

    /// 組み立てた理由の字を添える
    pub fn why_text(mut self, t: String) -> Py {
        self.text = Some(t);
        self
    }

    /// 利用者に言う理由（組み立てた字があればそれ）
    pub fn say(&self) -> String {
        self.text.clone().unwrap_or_else(|| self.why.to_string())
    }
}
type R<T> = Result<T, Py>;

// ------------------------------------------------------------------ Python の字の扱い
/// Python の str(v).strip()（None は ""。表・並びは Python の repr の字〈['x']〉。版 3.109.0: 前は組まずに節を broken にした）。
/// 持っている大きな整数（src/held.rs の印の字）は桁の字（worksum::py_str）
fn s(v: Option<&Value>) -> R<String> {
    match v {
        None | Some(Value::Null) => Ok(String::new()),
        Some(x) => Ok(pyfmt::strip(&py_str(x)).to_string()),
    }
}

/// Python の真偽（bool(v)。窓のほかの部品が使う: sources_list.rs）
pub fn py_truthy(v: &Value) -> bool {
    truthy(Some(v))
}

/// Python の真偽（bool(v)）
fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|f| f != 0.0),
        Some(Value::String(x)) => !x.is_empty(),
        Some(Value::Array(a)) => !a.is_empty(),
        Some(Value::Object(o)) => !o.is_empty(),
    }
}

/// `v or {}` を表として（真で表でなければ Python は .get で落ちる）
fn dict_or_empty(v: Option<&Value>) -> R<Map<String, Value>> {
    match v {
        Some(Value::Object(o)) => Ok(o.clone()),
        x if !truthy(x) => Ok(Map::new()),
        // Python の `(v or {}).get` も落ちる（版 3.112.0: Python も組めない形。窓が Python に尋ねても同じなので window にしない）
        _ => Err(Py("表でない段").python_too()),
    }
}

/// Python の _get(d, "a.b.c")（表の中だけをたどる。無ければ None）
fn dotted<'a>(d: &'a Value, key: &str) -> Option<&'a Value> {
    let mut cur = d;
    for part in key.split('.') {
        cur = cur.as_object()?.get(part)?;
    }
    Some(cur)
}

/// Python の `v not in (None, "")`
fn present(v: Option<&Value>) -> bool {
    !matches!(v, None | Some(Value::Null)) && v != Some(&Value::String(String::new()))
}

/// 一覧の係（desktop.lotlist_engine。版 3.112.0 の作った後の採点の割れ 1: 束とデータ元の並び・見出しのタブで同じ 1 か所の決め）。
/// 段 ④（版 3.118.0。利用者の決め）から、いつも rust（配った設定に "python" が残っていても窓が係。中身は起こさないので戻す先が無い）。
/// 残っている設定は起動のときに記録へ 1 行（retired_settings・main.rs）
pub fn engine_of(_settings: &Value) -> Value {
    json!("rust")
}

/// 段 ④（版 3.118.0）から効かない、Python へ戻す設定（配った設定に残っていれば → "段.鍵=値" の並び）。desktop.lotlist_engine と
/// schedule.fetch_engine の値が rust・window でない物（字の前後の空白と大文字小文字は見ない）
pub fn retired_settings(settings: &Value) -> Vec<String> {
    let mut out = vec![];
    for (stage, key, keep) in [("desktop", "lotlist_engine", "rust"), ("schedule", "fetch_engine", "window")] {
        let Some(v) = settings.get(stage).and_then(|s| s.get(key)) else { continue };
        let t = v.as_str().map(|x| crate::pyfmt::strip(x).to_ascii_lowercase());
        if v.is_null() || t.as_deref().is_some_and(|x| x.is_empty() || x == keep) {
            continue;
        }
        out.push(format!("{stage}.{key}={v}"));
    }
    out
}

/// 値の形の名前（理由の言葉。版 3.112.0）
fn kind_name(v: &Value) -> String {
    match v {
        Value::Null => "null".into(),
        Value::Bool(_) => "真偽".into(),
        Value::Number(_) => "数".into(),
        _ if crate::held::is_held(v) => format!("数 {}", py_str(v)),
        Value::String(x) => format!("字「{}」", x.chars().take(20).collect::<String>()),
        Value::Array(_) => "並び".into(),
        Value::Object(_) => "表".into(),
    }
}

/// 数でない値（NaN・Infinity の印の字）を null にした写し（Python の答え〈前の版の web の _finite〉と同じ。版 3.112.0）
fn finite(v: Value) -> Value {
    match v {
        x if crate::held::is_nonfinite(&x) => Value::Null,
        Value::Array(a) => Value::Array(a.into_iter().map(finite).collect()),
        Value::Object(m) => Value::Object(m.into_iter().map(|(k, x)| (k, finite(x))).collect()),
        x => x,
    }
}

/// fsio.unquote_path（写しは lists::unquote_path の 1 つ。版 3.101.0）
fn unquote(x: &str) -> String {
    crate::lists::unquote_path(x)
}

/// Python の int(字)（10 進。前後の空白・符号・数字の間の _。大きな数も並べ替えに使えるよう i128 で持つ。読めなければ None）
/// Python の int(字)（窓のほかの部品が使う。page.rs・presence.rs）
pub fn wide_int_text(x: &str) -> Option<i128> {
    wide_int_str(x)
}

fn wide_int_str(x: &str) -> Option<i128> {
    pyfmt::py_int(x).ok().map(|n| n.wide_saturating())
}

/// Python の int(値)（JSON の値: 真偽は 0・1、小数は 0 の向きへ切る、字は int(字)）。読めなければ None（Python は落ちる）。
/// 版 3.104.0 から pyfmt::py_int_of の 1 つ。並べる順は Python の int と同じく大きな数も桁で比べる（PyInt の Ord。作った後の採点:
/// 前は i128 の端へ丸め、端を超える 2 行の順が Python と変わった）
fn wide_int(v: &Value) -> Option<PyInt> {
    pyfmt::py_int_of(v.into()).ok()
}

/// int(字)（並べる鍵。大きな数も桁で比べる）
fn int_key(x: &str) -> Option<PyInt> {
    pyfmt::py_int(x).ok()
}

/// int(x)（JSON の値。読めなければ Python は落ちる）
fn int_of(v: Option<&Value>) -> R<PyInt> {
    match v {
        None | Some(Value::Null) => Ok(PyInt::Small(0)),
        Some(x) => wide_int(x).ok_or(Py("int() で読めない値")),
    }
}

/// Python の str(v or "")（空白は落とさない。表・並びは Python の repr の字。版 3.109.0: 前は組まなかった）
fn pstr(v: Option<&Value>) -> R<String> {
    match v {
        x if !truthy(x) => Ok(String::new()),
        Some(x) => Ok(py_str(x)),
        None => Ok(String::new()),
    }
}

/// Python の json.loads と同じに読む（NaN・Infinity も読む。この PC の覚え・配る版の覚え・引っ越しの印・配った設定の置き場の段のため）。
/// NaN などは null に読み替える（これらのファイルで使う値〈dir・to・at・setAt・chosenAt・master_share〉には効かない）
fn lenient_json(t: &str) -> Option<Value> {
    if let Ok(v) = serde_json::from_str(t) {
        return Some(v);
    }
    let mut out = String::with_capacity(t.len());
    let (mut in_str, mut esc) = (false, false);
    let mut rest = t;
    while let Some(c) = rest.chars().next() {
        if in_str {
            out.push(c);
            if esc {
                esc = false;
            } else if c == '\\' {
                esc = true;
            } else if c == '"' {
                in_str = false;
            }
            rest = &rest[c.len_utf8()..];
            continue;
        }
        if c == '"' {
            in_str = true;
        }
        let tok = ["-Infinity", "Infinity", "NaN"].into_iter().find(|k| rest.starts_with(k));
        if let Some(k) = tok {
            out.push_str("null");
            rest = &rest[k.len()..];
            continue;
        }
        out.push(c);
        rest = &rest[c.len_utf8()..];
    }
    serde_json::from_str(&out).ok()
}

// ------------------------------------------------------------------ 道（pathlib の str(Path(x))）
/// str(Path(x))。POSIX は区切りの重なりと「.」を除き、末尾の / を外す（先頭がちょうど // は残す）。Windows は / を \ にそろえ、
/// ドライブ・UNC の根を残して同じに整える（Windows の字が同じかは verify.py の通しで見る）
pub fn py_path(x: &str) -> String {
    if cfg!(windows) {
        win_path(x)
    } else {
        posix_path(x)
    }
}

/// str(PurePosixPath(x))（release_place の事例の表が両方の決まりを使う）
pub fn posix_path(x: &str) -> String {
    if x.is_empty() {
        return ".".into();
    }
    let root = if x.starts_with("//") && !x.starts_with("///") {
        "//"
    } else if x.starts_with('/') {
        "/"
    } else {
        ""
    };
    let parts: Vec<&str> = x.split('/').filter(|p| !p.is_empty() && *p != ".").collect();
    let body = parts.join("/");
    if root.is_empty() && body.is_empty() {
        ".".into()
    } else {
        format!("{root}{body}")
    }
}

/// str(PureWindowsPath(x))
pub fn win_path(x: &str) -> String {
    let x = x.replace('/', "\\");
    if x.is_empty() {
        return ".".into();
    }
    let (root, rest): (String, &str) = if let Some(r) = x.strip_prefix("\\\\") {
        // UNC: \\server\share が根
        let mut it = r.splitn(3, '\\');
        let server = it.next().unwrap_or("");
        let share = it.next().unwrap_or("");
        let rest = it.next().unwrap_or("");
        (format!("\\\\{server}\\{share}\\"), rest)
    } else if x.len() >= 2 && x.as_bytes()[1] == b':' {
        let drive = &x[..2];
        let r = &x[2..];
        match r.strip_prefix('\\') {
            Some(r) => (format!("{drive}\\"), r),
            None => (drive.to_string(), r),
        }
    } else if let Some(r) = x.strip_prefix('\\') {
        ("\\".into(), r)
    } else {
        (String::new(), x.as_str())
    };
    let parts: Vec<&str> = rest.split('\\').filter(|p| !p.is_empty() && *p != ".").collect();
    let body = parts.join("\\");
    if root.is_empty() && body.is_empty() {
        ".".into()
    } else {
        format!("{root}{body}")
    }
}

/// os.path.expandvars（POSIX: $NAME・${NAME}。Windows: さらに %NAME%。無い名前はそのまま残す）
pub fn expandvars(x: &str) -> String {
    if !x.contains('$') && !(cfg!(windows) && x.contains('%')) {
        return x.into();
    }
    let cs: Vec<char> = x.chars().collect();
    let is_name = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut out = String::new();
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        if c == '%' && cfg!(windows) {
            if let Some(j) = cs[i + 1..].iter().position(|&d| d == '%') {
                let name: String = cs[i + 1..i + 1 + j].iter().collect();
                if j == 0 {
                    out.push('%'); // %% は % 1 つ
                } else if let Ok(v) = std::env::var(&name) {
                    out.push_str(&v);
                } else {
                    out.push('%');
                    out.push_str(&name);
                    out.push('%');
                }
                i += j + 2;
                continue;
            }
        }
        if c == '$' {
            if cs.get(i + 1) == Some(&'{') {
                if let Some(j) = cs[i + 2..].iter().position(|&d| d == '}') {
                    let name: String = cs[i + 2..i + 2 + j].iter().collect();
                    match std::env::var(&name) {
                        Ok(v) if !name.is_empty() => out.push_str(&v),
                        _ => out.extend(&cs[i..i + 3 + j]),
                    }
                    i += j + 3;
                    continue;
                }
            } else {
                let n = cs[i + 1..].iter().take_while(|&&d| is_name(d)).count();
                if n > 0 {
                    let name: String = cs[i + 1..i + 1 + n].iter().collect();
                    match std::env::var(&name) {
                        Ok(v) => out.push_str(&v),
                        Err(_) => out.extend(&cs[i..i + 1 + n]),
                    }
                    i += n + 1;
                    continue;
                }
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

// ------------------------------------------------------------------ 名乗り（前の版の identity）
/// SHA-1（presence.terminal_key の 6 字に使う。依存を増やさないためにここで数える）
pub fn sha1_hex(data: &[u8]) -> String {
    let mut h: [u32; 5] = [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0];
    let mut msg = data.to_vec();
    let bits = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bits.to_be_bytes());
    for chunk in msg.chunks(64) {
        let mut w = [0u32; 80];
        for (i, word) in chunk.chunks(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h[0], h[1], h[2], h[3], h[4]);
        for (i, wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | (!b & d), 0x5A827999),
                20..=39 => (b ^ c ^ d, 0x6ED9EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDC),
                _ => (b ^ c ^ d, 0xCA62C1D6),
            };
            let tmp = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(*wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = tmp;
        }
        for (x, y) in h.iter_mut().zip([a, b, c, d, e]) {
            *x = x.wrapping_add(y);
        }
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}

/// presence.terminal_key: 「PC@ログイン」。ファイル名に使えない字・空白は _（101 字目から切る）、変えたら sha1 の頭 6 字を足す
pub fn terminal_key(login: &str, pc: &str) -> String {
    let raw = format!("{}@{}", if pc.is_empty() { "?" } else { pc }, if login.is_empty() { "?" } else { login });
    let safe: String = raw.chars().map(|c| if "\\/:*?\"<>|".contains(c) || pyfmt::is_space(c) { '_' } else { c }).take(100).collect();
    if safe == raw {
        safe
    } else {
        format!("{safe}-{}", &sha1_hex(raw.as_bytes())[..6])
    }
}

fn env_nonempty(k: &str) -> Option<String> {
    std::env::var(k).ok().map(|v| pyfmt::strip(&v).to_string()).filter(|v| !v.is_empty())
}

/// identity.current_login_id: os.getlogin → getpass.getuser（LOGNAME・USER・LNAME・USERNAME → この利用者の名前）→ USERNAME → USER → LOGNAME
pub fn login_id() -> String {
    if let Some(v) = os_login() {
        return v;
    }
    // getpass.getuser: 空でない（空白だけでも）最初の環境の値。無ければ利用者の名前。その答えを strip して空なら次へ
    let user = ["LOGNAME", "USER", "LNAME", "USERNAME"]
        .iter()
        .find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty()))
        .or_else(account_name)
        .unwrap_or_default();
    let user = pyfmt::strip(&user).to_string();
    if !user.is_empty() {
        return user;
    }
    ["USERNAME", "USER", "LOGNAME"].iter().find_map(|k| env_nonempty(k)).unwrap_or_default()
}

#[cfg(windows)]
fn os_login() -> Option<String> {
    // os.getlogin は Windows では GetUserNameW
    use windows::core::PWSTR;
    use windows::Win32::System::WindowsProgramming::GetUserNameW;
    let mut buf = vec![0u16; 257];
    let mut n = buf.len() as u32;
    unsafe { GetUserNameW(Some(PWSTR(buf.as_mut_ptr())), &mut n) }.ok()?;
    let v = String::from_utf16_lossy(&buf[..n.saturating_sub(1) as usize]);
    Some(pyfmt::strip(&v).to_string()).filter(|v| !v.is_empty())
}

#[cfg(not(windows))]
fn os_login() -> Option<String> {
    // os.getlogin（utmp）は端末の無い窓では読めない（OSError）ことが多い。窓は環境と利用者の名前で同じ順をたどる
    None
}

#[cfg(windows)]
fn account_name() -> Option<String> {
    None
}

#[cfg(not(windows))]
fn account_name() -> Option<String> {
    // getpass.getuser の最後: pwd.getpwuid(os.getuid())
    use std::os::unix::fs::MetadataExt;
    let uid = std::fs::metadata("/proc/self").ok()?.uid();
    let text = std::fs::read_to_string("/etc/passwd").ok()?;
    text.lines().find_map(|l| {
        let f: Vec<&str> = l.split(':').collect();
        (f.len() > 2 && f[2] == uid.to_string()).then(|| f[0].to_string())
    })
}

fn usable(v: &str) -> String {
    let v = pyfmt::strip(v);
    let low = v.to_lowercase();
    if t(&["uselessPcNames"]).as_array().is_some_and(|a| a.iter().any(|x| x.as_str() == Some(low.as_str()))) {
        String::new()
    } else {
        v.chars().take(80).collect()
    }
}

#[cfg(windows)]
fn host_name() -> String {
    // socket.gethostname（CPython の Windows: GetComputerNameExW(ComputerNamePhysicalDnsHostname)）
    use windows::core::PWSTR;
    use windows::Win32::System::SystemInformation::{ComputerNamePhysicalDnsHostname, GetComputerNameExW};
    let mut n: u32 = 0;
    let _ = unsafe { GetComputerNameExW(ComputerNamePhysicalDnsHostname, None, &mut n) };
    let mut buf = vec![0u16; n.max(1) as usize];
    if unsafe { GetComputerNameExW(ComputerNamePhysicalDnsHostname, Some(PWSTR(buf.as_mut_ptr())), &mut n) }.is_err() {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..n as usize])
}

#[cfg(not(windows))]
fn host_name() -> String {
    std::fs::read_to_string("/proc/sys/kernel/hostname").map(|x| x.trim_end_matches('\n').to_string()).unwrap_or_default()
}

/// 設定の値ごとに覚えた PC 名（設定の値 → (名前, どこから)）
type PcCache = (String, (String, String));

/// identity.resolve_pc_name: 設定（この端末の名前）→ ホスト名 → COMPUTERNAME → platform.node → HOSTNAME → FQDN → /etc/hostname
/// （使えない名前〈localhost など〉は飛ばし、80 字まで）→ (名前, どこから)
pub fn pc_name(over: &str) -> (String, String) {
    static CACHE: LazyLock<Mutex<Vec<PcCache>>> = LazyLock::new(Mutex::default);
    let key = pyfmt::strip(over).to_string();
    if let Some((_, v)) = CACHE.lock().unwrap().iter().find(|(k, _)| *k == key) {
        return v.clone();
    }
    let etc = || std::fs::read_to_string("/etc/hostname").map(|x| pyfmt::strip(&x).to_string()).unwrap_or_default();
    let host = host_name();
    let cands: Vec<(&str, String)> = vec![
        ("設定（この端末の名前）", key.clone()),
        ("ホスト名", host.clone()),
        ("COMPUTERNAME", std::env::var("COMPUTERNAME").unwrap_or_default()),
        ("platform.node", host.clone()),
        ("HOSTNAME", std::env::var("HOSTNAME").unwrap_or_default()),
        ("FQDN", host.split('.').next().unwrap_or("").to_string()),
        ("/etc/hostname", if cfg!(windows) { String::new() } else { etc() }),
    ];
    let got = cands.into_iter().find_map(|(label, v)| {
        let u = usable(&v);
        (!u.is_empty()).then(|| (u, label.to_string()))
    });
    let v = got.unwrap_or_default();
    CACHE.lock().unwrap().push((key, v.clone()));
    v
}

// ------------------------------------------------------------------ 置き場（前の版の master_store の MasterStore）
/// 束を組む材料の置き場。base は MasterStore の base（data/ の親。製品では program）・program は同梱の最初の中身
/// （app/master_defaults）と配った設定の置き場・local はこの PC の作業場所（master_share.json・want.json・master_cache）
#[derive(Debug, Clone)]
pub struct Env {
    pub base: PathBuf,
    pub program: PathBuf,
    pub local: PathBuf,
    /// 配った設定のファイル（TRANSFER_APP_CONFIG があればそれ・無ければ config/appsettings.json・それも無ければ見本）
    pub config: PathBuf,
    /// 試験の「いま」（TPA_DASHBOARD_NOW。Python の DASHBOARD_NOW。製品では無い）
    pub now: Option<String>,
}

impl Env {
    /// 製品の形（窓が中身〈program〉と作業場所から決める。app_env.config_path と同じ順）
    pub fn production(program: &Path, local: &Path) -> Env {
        // 相対の道は中身のフォルダから（前の版の Python は中身のフォルダで動いた）
        let config = std::env::var_os("TRANSFER_APP_CONFIG")
            .map(|v| program.join(v))
            .unwrap_or_else(|| program.join("config").join("appsettings.json"));
        let config = if config.exists() { config } else { program.join("config").join("appsettings.example.json") };
        // create_app の base は Path(__file__).resolve() の親（道を解いた形）
        let program = resolved(program);
        Env {
            base: program.clone(),
            program: program.clone(),
            local: local.to_path_buf(),
            config,
            now: std::env::var("TPA_DASHBOARD_NOW").ok().filter(|v| !v.is_empty()),
        }
    }
}

/// Path.resolve() と同じく道を解く（Windows の \\?\ の頭は外す）。解けなければそのまま
fn resolved(p: &Path) -> PathBuf {
    let Ok(c) = std::fs::canonicalize(p) else { return p.to_path_buf() };
    let t = c.to_string_lossy().into_owned();
    if let Some(r) = t.strip_prefix("\\\\?\\UNC\\") {
        PathBuf::from(format!("\\\\{r}"))
    } else if let Some(r) = t.strip_prefix("\\\\?\\") {
        PathBuf::from(r)
    } else {
        c
    }
}

fn join(a: &str, b: &str) -> String {
    py_path(&format!("{a}{}{b}", if cfg!(windows) { "\\" } else { "/" }))
}

/// 置き場の見分け（master_store._norm）
fn norm(p: &str) -> String {
    p.replace('/', "\\").trim_end_matches('\\').to_lowercase()
}

/// 配った設定の字（BOM 付きの UTF-8〈メモ帳の「UTF-8 (BOM 付き)」〉も読む。RFC 8259 §8.1。版 3.102.0: 前は serde が
/// 「expected value」で読めず、束を組めなかった。Python の app_env.load_settings も utf-8-sig で読む）
pub fn read_config(p: &Path) -> Option<String> {
    let t = std::fs::read_to_string(p).ok()?;
    Some(t.strip_prefix('\u{feff}').map(str::to_string).unwrap_or(t))
}

fn read_json(p: &Path) -> Option<Value> {
    let b = std::fs::read(p).ok()?;
    let b = b.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&b);
    lenient_json(std::str::from_utf8(b).ok()?)
}

fn py_float(v: Option<&Value>) -> R<f64> {
    // 持っている大きな整数（src/held.rs の印の字）は float(int)。NaN・Infinity の印は有限でない数
    if let Some(d) = v.and_then(crate::held::big_digits) {
        return d.parse::<f64>().ok().filter(|f| f.is_finite()).ok_or(Py("有限でない数"));
    }
    let f = match v {
        Some(Value::Number(n)) => n.as_f64().ok_or(Py("数"))?,
        Some(Value::Bool(b)) => *b as i64 as f64,
        Some(Value::String(x)) => pyfmt::py_float(x).map_err(|_| Py("float() で読めない字"))?,
        _ => return Err(Py("float() で読めない値")),
    };
    if f.is_finite() {
        Ok(f)
    } else {
        Err(Py("有限でない数"))
    }
}

#[derive(Debug, Clone)]
struct Store {
    share: Option<String>,
    shared: Vec<String>,
    lock_ttl: f64,
    refresh: f64,
}

/// 束を組む係（窓に 1 つ。置き場の引っ越しの印をたどる係も兼ねる）
pub struct Builder {
    pub env: Env,
    moved_checked: Mutex<Option<Instant>>,
    /// この版で束を組めなかった理由（記録・試験）
    pub last_skip: Mutex<Option<&'static str>>,
}

impl Builder {
    pub fn new(env: Env) -> Builder {
        Builder { env, moved_checked: Mutex::default(), last_skip: Mutex::default() }
    }

    fn local(&self, name: &str) -> PathBuf {
        self.env.local.join(name)
    }

    /// 置き場の段（master_share）を読む（版 3.112.0: どの値が壊れていても置き場は組む。読めない値は焼いた既定にし、理由を problems に足す。
    /// 前は段が表でない・共有の名前が字でない・秒が数でないと束全部を組まず、Python に尋ねた）
    fn store(&self, settings: &Value, problems: &mut Vec<Value>) -> Store {
        let cfg = match dict_or_empty(settings.get("master_share")) {
            Ok(c) => c,
            Err(_) => {
                problems.push(self.problem(
                    "master_share",
                    format!("表でない（{}）ので、置き場の段を空として読みました", kind_name(&settings["master_share"])),
                ));
                Map::new()
            }
        };
        let raw = match cfg.get("dir") {
            Some(v) if truthy(Some(v)) => s(Some(v)).unwrap_or_default(),
            _ => String::new(),
        };
        let mut share = (!raw.is_empty()).then(|| py_path(&expandvars(&raw)));
        let dflt = t(&["store", "sharedDefault"]).clone();
        let masters = cfg.get("masters").filter(|m| truthy(Some(m))).cloned().unwrap_or_else(|| dflt.clone());
        let mut shared: Vec<String> = match &masters {
            Value::Array(a) if a.iter().all(Value::is_string) => a.iter().filter_map(|x| x.as_str().map(String::from)).collect(),
            Value::String(x) if !crate::held::is_held(&masters) => x.chars().map(String::from).collect(), // set("abc") は字ごと
            m => {
                problems.push(self.problem(
                    "master_share.masters",
                    format!("共有に置くマスタの名前の並びが読めない（{}）ので、既定の名前で置きました", kind_name(m)),
                ));
                dflt.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect()
            }
        };
        for n in t(&["store", "sharedAlways"]).as_array().into_iter().flatten() {
            shared.push(n.as_str().unwrap_or("").into());
        }
        shared.sort();
        shared.dedup();
        let mut secs = |k: &str, dflt: f64| -> f64 {
            match cfg.get(k) {
                None => dflt,
                v => py_float(v).unwrap_or_else(|_| {
                    problems.push(self.problem(
                        &format!("master_share.{k}"),
                        format!("数でない（{}）ので、既定の {} 秒で見ています", py_str(v.unwrap_or(&Value::Null)), pyfmt::float_repr(dflt)),
                    ));
                    dflt
                }),
            }
        };
        let lock_ttl = secs("lock_ttl_seconds", t(&["store", "lockTtl"]).as_f64().unwrap_or(20.0));
        let refresh = secs("refresh_seconds", t(&["store", "refresh"]).as_f64().unwrap_or(5.0));
        // この PC が覚えた置き場（画面で変えた・引っ越し先をたどった）があれば、設定ファイルの値より先に使う
        if let Some(Value::Object(o)) = read_json(&self.local(t(&["store", "override"]).as_str().unwrap_or("master_share.json"))) {
            if let Some(v) = o.get("dir").filter(|v| truthy(Some(v))) {
                let ov = s(Some(v)).unwrap_or_default();
                if !ov.is_empty() {
                    share = Some(py_path(&ov));
                }
            }
        }
        Store { share, shared, lock_ttl, refresh }
    }

    /// この PC が覚えた置き場があるか（master_share.json の dir。配った設定が読めないとき、置き場はこれだけで決まる）
    fn remembered(&self) -> bool {
        matches!(read_json(&self.local(t(&["store", "override"]).as_str().unwrap_or("master_share.json"))),
                 Some(Value::Object(o)) if o.get("dir").is_some_and(|v| truthy(Some(v)) && s(Some(v)).is_ok_and(|x| !x.is_empty())))
    }

    /// 配った設定のファイルの名前（理由の言葉）
    pub fn config_name(&self) -> String {
        self.env.config.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "appsettings.json".into())
    }

    /// 配った設定の段の壊れ（版 3.112.0。束の settingsBroken・事例の表 appsettings_cases.json の stages）
    fn problem(&self, stage: &str, why: String) -> Value {
        let file = self.config_name();
        json!({"stage": stage, "file": file, "why": format!("配った設定（{file}）の「{stage}」が{why}。")})
    }

    /// 配った設定を Python の json.loads と同じに読む（版 3.112.0。読むのはこの 1 か所: src/held.rs の印の字で NaN・Infinity・
    /// 大きな整数・対の無い代用字を持つ。前は serde で読めないと束全部を Python に尋ねた）。→ (設定, 読めない理由)。読めなければ空の表
    pub fn read_settings(&self) -> (Value, Option<String>) {
        let Some(text) = read_config(&self.env.config) else {
            return (json!({}), Some("読めません（ファイルが開けない・UTF-8 でない）".into()));
        };
        match crate::held::parse(&text) {
            Ok(v) if v.is_object() => (v, None),
            Ok(v) => (json!({}), Some(format!("表（{{ … }}）でありません（{}）", kind_name(&v)))),
            Err(crate::held::Bad::Broken(e)) => (json!({}), Some(format!("JSON として読めません（{e}）"))),
        }
    }

    /// 設定ファイルの master_share.dir（Python の MasterStore.configured_dir: Path(os.path.expandvars(dir))。無ければ ""）。版 3.101.0
    /// 版 3.112.0（作った後の採点の割れ 1）: 配った設定が読めない・置き場の段が表でないときは ""（配った設定の値は読めない。置き場の画面は
    /// この PC の覚えた置き場で答える。前は Err で「マスタの置き場」の 4 本を中身へ回し、中身が起きない PC で置き場を直す画面が開かなかった）
    pub fn configured_dir(&self) -> R<String> {
        let (v, bad) = self.read_settings();
        if bad.is_some() {
            return Ok(String::new());
        }
        let Ok(cfg) = dict_or_empty(v.get("master_share")) else { return Ok(String::new()) };
        let raw = match cfg.get("dir") {
            Some(x) if truthy(Some(x)) => s(Some(x))?,
            _ => String::new(),
        };
        Ok(if raw.is_empty() { raw } else { py_path(&expandvars(&raw)) })
    }

    fn override_doc(&self) -> Map<String, Value> {
        match read_json(&self.local(t(&["store", "override"]).as_str().unwrap_or(""))) {
            Some(Value::Object(o)) => o,
            _ => Map::new(),
        }
    }

    /// 配る版の覚えの置き場へ移るべきなら、その場所（master_store._pin_target）
    fn pin_target(&self) -> Option<String> {
        let pin = match read_json(&self.local(t(&["store", "pin"]).as_str().unwrap_or("want.json")))? {
            Value::Object(o) => o.get("masters")?.as_object()?.clone(),
            _ => return None,
        };
        let dir = s(pin.get("dir")).ok().filter(|d| !d.is_empty())?;
        let chosen = pstr(self.override_doc().get("chosenAt")).unwrap_or_default();
        if !chosen.is_empty() && pstr(pin.get("setAt")).unwrap_or_default() <= chosen {
            return None;
        }
        let d = py_path(&dir);
        let p = Path::new(&d);
        let marked = t(&["store", "markers"]).as_array().into_iter().flatten().any(|m| p.join(m.as_str().unwrap_or("")).is_file());
        (p.is_dir() && marked).then_some(d)
    }

    fn moved_to(folder: &str) -> Option<Map<String, Value>> {
        match read_json(&Path::new(folder).join(t(&["store", "moved"]).as_str().unwrap_or("_MOVED.json")))? {
            Value::Object(o) if s(o.get("to")).is_ok_and(|x| !x.is_empty()) => Some(o),
            _ => None,
        }
    }

    /// 引っ越しの印をたどる（master_store.follow_moved。窓が名乗ったときの係は窓の 1 つ。Python はこの PC の覚えを読み直すだけ）。
    /// 移ったら新しい置き場を覚えて（master_share.json）、その置き場を返す。数秒（refresh_seconds）に 1 回だけ見るのと錠は呼ぶ側（place_of）
    fn follow_moved(&self, st: &Store, who: &Value) -> Option<String> {
        if let Some(pin) = self.pin_target() {
            if st.share.as_ref().is_some_and(|sh| norm(&pin) == norm(sh)) {
                return None;
            }
            self.retarget(st, &pin, who);
            return Some(pin);
        }
        let share = st.share.clone()?;
        let (mut cur, mut hops, mut last_at) = (share.clone(), 0, None::<String>);
        let mut seen = vec![norm(&share)];
        while hops < t(&["store", "movedHops"]).as_i64().unwrap_or(5) {
            let Some(m) = Self::moved_to(&cur) else { break };
            let at = pstr(m.get("at")).unwrap_or_default();
            if last_at.as_ref().is_some_and(|l| at <= *l) {
                break;
            }
            let nxt = py_path(&s(m.get("to")).unwrap_or_default());
            if !Path::new(&nxt).is_dir() || norm(&nxt) == norm(&cur) {
                break;
            }
            cur = nxt;
            hops += 1;
            last_at = Some(at);
            if seen.contains(&norm(&cur)) {
                break;
            }
            seen.push(norm(&cur));
        }
        if hops == 0 || norm(&cur) == norm(&share) {
            return None;
        }
        self.retarget(st, &cur, who);
        Some(cur)
    }

    /// 置き場を new に切り替えたことを、この PC に覚える（master_store.retarget(persist=True)。履歴は新しい順に 10 個）
    fn retarget(&self, st: &Store, new: &str, who: &Value) {
        let now = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string();
        let by = json!({"pc": who["pc"], "login": who["login"]});
        let old = self.override_doc();
        let mut hist = vec![json!({"dir": st.share.clone().unwrap_or_default(), "until": now, "by": by})];
        if let Some(Value::Array(h)) = old.get("history") {
            hist.extend(h.iter().filter(|x| x.is_object()).cloned());
        }
        hist.truncate(t(&["store", "historyKeep"]).as_u64().unwrap_or(10) as usize);
        let mut doc = json!({"dir": new, "at": now, "by": by, "history": hist});
        if let Some(c) = old.get("chosenAt").filter(|c| truthy(Some(c))) {
            doc["chosenAt"] = c.clone();
        }
        let _ = crate::master_store::write_json_atomic(&self.local(t(&["store", "override"]).as_str().unwrap_or("")), &doc);
    }
}

// ------------------------------------------------------------------ 参照先の重ね（前の版の path_settings の effective・parse）
/// 画面から来た字 → その項目の値（Ok(None) は空・合わない値で、既定のまま。Python の parse の ValueError と同じ）。
/// 読み方は書く道と同じ 1 つの関数（settings_write::parse_value。版 3.89.0）。ブラウザの欄・並びの値は 答えない（製品では 503）
fn parse_item(item: &Value, raw: Option<&Value>) -> Option<Value> {
    use crate::settings_write::{parse_value, Bad};
    // 並び・表の値は Python の str()（repr）の字として読む（版 3.112.0。前は Python に読ませた）
    let raw = match raw {
        Some(x @ (Value::Array(_) | Value::Object(_))) => Some(Value::String(py_str(x))),
        x => x.cloned(),
    };
    match parse_value(item, raw.as_ref()) {
        Ok(v) => v,
        Err(Bad::Invalid(_)) | Err(Bad::Python) => None,
    }
}

fn set_dotted(d: &mut Value, key: &str, v: Value) -> R<()> {
    let parts: Vec<&str> = key.split('.').collect();
    let mut cur = d;
    for p in &parts[..parts.len() - 1] {
        let o = cur.as_object_mut().ok_or(Py("設定の段が表でない"))?;
        cur = o.entry(p.to_string()).or_insert_with(|| json!({}));
    }
    cur.as_object_mut().ok_or(Py("設定の段が表でない"))?.insert(parts[parts.len() - 1].into(), v);
    Ok(())
}

/// 参照先マスタを配った設定に重ねる（path_settings.effective）。重ねる項目は焼いた表の items（束は pathItems、/api/config は configItems も）。
/// 版 3.112.0: 値を重ねる段が表でない（字・null・並び・数）項目は重ねずに飛ばし（Python の path_settings._set も同じに直した。前は
/// Python が落ちて起動できず、窓も束を組まなかった）、理由を返す（束の settingsBroken）。→ (重ねた設定, 段の壊れ)
fn effective(settings: &Value, rows: &[Value], items: &[&str], file: &str) -> (Value, Vec<Value>) {
    let mut by: Vec<(String, &Value)> = vec![];
    for r in rows {
        let Some(o) = r.as_object() else { continue };
        // str(r.get("項目") or "")。strip しない（Python の by_key と同じ）
        let k = if truthy(o.get("項目")) { o.get("項目").map(py_str).unwrap_or_default() } else { String::new() };
        match by.iter_mut().find(|(n, _)| *n == k) {
            Some(slot) => slot.1 = r,
            None => by.push((k, r)),
        }
    }
    // 段ごとに 1 つ（重ねなかった項目を並べる）
    let mut skipped: Vec<(String, Vec<String>)> = vec![];
    let mut skip = |key: &str| {
        let stage = key.rsplit_once('.').map(|(a, _)| a).unwrap_or(key).to_string();
        match skipped.iter_mut().find(|(s, _)| *s == stage) {
            Some((_, keys)) => keys.push(key.to_string()),
            None => skipped.push((stage, vec![key.to_string()])),
        }
    };
    // 束に出ない項目も Python は重ねる。その段が表でなければ重ねない（理由だけ）
    for key in t(&["otherItems"]).as_array().into_iter().flatten().filter_map(Value::as_str) {
        let Some((_, row)) = by.iter().find(|(n, _)| n == key) else { continue };
        let def = t(&["settingsItems"]).as_array().into_iter().flatten().find(|i| i["key"] == key);
        let mine = items.iter().any(|k| t(&[k]).as_array().into_iter().flatten().any(|i| i["key"] == key));
        if !mine && !sections_ok(settings, key) && def.is_some_and(|d| parse_item(d, row.get("値")).is_some()) {
            skip(key);
        }
    }
    let mut eff = settings.clone();
    for item in items.iter().flat_map(|k| t(&[k]).as_array().into_iter().flatten()) {
        let key = item["key"].as_str().unwrap_or("");
        if let Some((_, row)) = by.iter().find(|(n, _)| n == key) {
            if let Some(v) = parse_item(item, row.get("値")) {
                if sections_ok(settings, key) {
                    let _ = set_dotted(&mut eff, key, v);
                } else {
                    skip(key);
                }
            }
        }
    }
    let problems = skipped
        .into_iter()
        .map(|(stage, keys)| {
            let at = settings_stage_kind(settings, &keys[0]);
            json!({"stage": stage, "file": file,
                   "why": format!("配った設定（{file}）の「{stage}」が表でない（{at}）ので、参照先の {} を重ねていません。", keys.join("・"))})
        })
        .collect();
    (eff, problems)
}

/// 値を重ねる段のうち表でない段の形の名前（理由の言葉）
fn settings_stage_kind(settings: &Value, key: &str) -> String {
    let parts: Vec<&str> = key.split('.').collect();
    let mut cur = settings;
    for p in &parts[..parts.len() - 1] {
        match cur.get(p) {
            Some(v) if v.is_object() => cur = v,
            Some(v) => return kind_name(v),
            None => break,
        }
    }
    String::new()
}

// ------------------------------------------------------------------ データ元の並び（前の版の data_sources の sources）
fn num_of(v: Option<&Value>, dflt: &Value) -> R<Value> {
    let x = s(v)?;
    let Ok(n) = pyfmt::py_float(&x) else { return Ok(dflt.clone()) };
    if !n.is_finite() {
        // Python も int(inf) で落ちて節を組めない（window にしない）
        return Err(Py("データ元の行の間隔が inf・nan（Python は int() で落ちる）").python_too());
    }
    // int(n) if n == int(n) else n。i64・u64 に入らない整数も Python の int(float) の桁のまま（版 3.109.0。src/held.rs の印の字。
    // 前は組まずに節を window にした。写しの係へは lists::num が飽和の秒で渡す）
    if n.fract() != 0.0 {
        return Ok(json!(n));
    }
    match serde_json::Number::from_f64(n).map(|f| pyfmt::py_int_of(pyfmt::IntArg::Num(&f))) {
        Some(Ok(i)) => Ok(crate::held::int_value(&i)),
        _ => Ok(json!(n)),
    }
}

/// 数の設定（写し直す間隔・古さの警告の時間）を読む（版 3.106.0。Python の services/num_setting.read と同じ決まり。作業実績・品質・
/// データ元の読みと「接続」の段は、どれもこの 1 つの部品）: null・空の字は既定（読めた扱い）、Python の float() で読める値はそのまま、
/// 読めない字は既定（読めない）。並び・表は Python の知らせの字（repr）を窓が作れないので束を組まない
pub(crate) fn num_setting(v: &Value, dflt: &Value) -> R<(Value, bool)> {
    match v {
        Value::Null => Ok((dflt.clone(), true)),
        Value::String(x) if x.is_empty() => Ok((dflt.clone(), true)),
        // 持っている大きな整数（src/held.rs の印の字。版 3.109.0）は数（float() で読める）
        Value::String(_) if crate::held::big_digits(v).is_some() => Ok((v.clone(), true)),
        // NaN・Infinity（印の字。版 3.112.0）は float() で読める（答えでは null）
        Value::String(_) if crate::held::is_nonfinite(v) => Ok((v.clone(), true)),
        Value::String(x) => Ok(if pyfmt::py_float(x).is_ok() { (v.clone(), true) } else { (dflt.clone(), false) }),
        // 並び・表は float() が TypeError（既定と知らせ。知らせの字は Python の str()〈repr〉。版 3.112.0: 前は束を組まなかった）
        Value::Array(_) | Value::Object(_) => Ok((dflt.clone(), false)),
        _ => Ok((v.clone(), true)),
    }
}

/// 数の設定の欄の名前と単位（num_setting.LABELS と同じ。接続の段の欄の名前〈bundle_tables.json の connSpecs〉と同じ言葉）
pub(crate) fn num_label(key: &str) -> (&'static str, &'static str, &'static str) {
    if key.starts_with("stale") {
        ("stale", "古さの警告（時間）", "時間")
    } else {
        ("refresh", "確かめる間隔（秒）", "秒")
    }
}

/// 読めなかった数の設定の知らせ（num_setting.warn と同じ言葉。key は設定の項目の名前か接続の欄の id）
pub(crate) fn num_warn(key: &str, v: &Value, dflt: &Value) -> String {
    let (_, label, unit) = num_label(key);
    // 出どころを言う（版 3.107.0。num_setting.SOURCE と同じ。前は「既定の値」と言い、欄の空の字「既定: 36」と同じ言葉だった）
    format!("全員の設定ファイルの{label}の値「{}」が数ではないので、{} {unit}で見ています。", py_str(v), py_str(dflt))
}

/// /api/config の数の設定（版 3.112.0。事例の表 num_setting_cases.json の config）: max_rows は Python の int()、心拍の秒は float()。
/// 読めない値（字・null・並び・NaN を int()）は Python が落ちる形で、窓は既定（25・3.0）。NaN・Infinity の秒は Python と同じく答えの null
/// （画面は既定の 3 秒）。大きな整数は桁のまま
pub(crate) fn config_num(key: &str, v: Option<&Value>) -> Value {
    let Some(v) = v else { return if key == "max_rows" { json!(25) } else { json!(3.0) } };
    if key == "max_rows" {
        return match wide_int(v) {
            Some(n) => crate::held::int_value(&n),
            None => json!(25),
        };
    }
    if crate::held::is_nonfinite(v) {
        return Value::Null;
    }
    match py_float(Some(v)) {
        Ok(f) => json!(f),
        Err(_) if matches!(v, Value::String(x) if pyfmt::py_float(x).is_ok_and(|f| !f.is_finite())) => Value::Null,
        Err(_) => json!(3.0),
    }
}

/// 写し直す間隔・古いとみなす時間・1 頁の件数（data_sources.read_params）
fn read_params(settings: &Value, key: &str, row: &Map<String, Value>) -> R<Value> {
    let src = dict_or_empty(settings.get("sources"))?;
    let mut out = t(&["sources", "readDefaults"]).as_object().cloned().unwrap_or_default();
    for layer in [src.get("defaults"), src.get(key)] {
        for (k, v) in dict_or_empty(layer)? {
            if out.contains_key(&k) && present(Some(&v)) {
                out.insert(k, v);
            }
        }
    }
    let bind = t(&["sources", "connBind", key]);
    for (k, field) in [("refresh_seconds", "refresh"), ("stale_hours", "stale")] {
        let b = bind.get(field).and_then(Value::as_str);
        let col = t(&["sources", "rowRead", k]).as_str().unwrap_or("");
        if let Some(v) = b.and_then(|b| dotted(settings, b)).filter(|v| present(Some(v))) {
            out.insert(k.into(), v.clone());
        } else if !row.is_empty() && !s(row.get(col))?.is_empty() {
            let d = out[k].clone();
            out.insert(k.into(), num_of(row.get(col), &d)?);
        }
    }
    // 数の設定は num_setting で読む（版 3.106.0。読めない字は既定）
    for k in ["refresh_seconds", "stale_hours"] {
        let d = t(&["sources", "readDefaults", k]);
        let v = num_setting(out.get(k).unwrap_or(&Value::Null), d)?.0;
        out.insert(k.into(), v);
    }
    Ok(Value::Object(out))
}

/// 並びの字（Python の `it.get(k) or []` を回す: 字は 1 字ずつ・表は鍵・数と真は落ちる）
fn py_iter(v: Option<&Value>) -> R<Vec<Value>> {
    match v {
        x if !truthy(x) => Ok(vec![]),
        Some(Value::Array(a)) => Ok(a.clone()),
        Some(Value::String(x)) => Ok(x.chars().map(|c| json!(c.to_string())).collect()),
        Some(Value::Object(o)) => Ok(o.keys().map(|k| json!(k)).collect()),
        _ => Err(Py("回せない値")),
    }
}

/// 行の「結合」の決まりの並び（data_join.parse。事例の表 rowshape_cases.json の sources を確かめる。読めなければ None）
pub fn joins_value(v: Option<&Value>) -> Option<Value> {
    joins_of(v).ok()
}

/// 行の「結合」→ 決まりの並び（data_join.parse）
fn joins_of(v: Option<&Value>) -> R<Value> {
    let items: Vec<Value> = match v {
        Some(Value::Array(a)) => a.clone(),
        Some(Value::String(x)) if !pyfmt::strip(x).is_empty() => {
            // 整数の -0 は Python と同じ 0 と読む（版 3.107.0。読み手は master_rows::inner_text の 1 つ）
            // 大きな整数・NaN・Infinity・深い入れ子も Python の json.loads と同じ J で読み、印の字で持つ（版 3.112.0。前は NaN・深い入れ子で
            // 節を window にし、束を Python に尋ねた）。読めない字は Python の except と同じく結合なし
            match crate::held::parse(&crate::master_rows::inner_text(x)) {
                Ok(Value::Array(a)) => a,
                _ => vec![],
            }
        }
        _ => vec![],
    };
    let hows = t(&["join", "hows"]).as_array().cloned().unwrap_or_default();
    let max_keys = t(&["join", "maxKeys"]).as_u64().unwrap_or(8) as usize;
    let max_joins = t(&["join", "maxJoins"]).as_u64().unwrap_or(6) as usize;
    let mut out = vec![];
    for it in items {
        let Value::Object(it) = it else { continue };
        let mut on = vec![];
        for p in py_iter(it.get("on"))? {
            if let Value::Array(p) = p {
                if p.len() == 2 {
                    let (a, b) = (s(Some(&p[0]))?, s(Some(&p[1]))?);
                    if !a.is_empty() && !b.is_empty() {
                        on.push(json!([a, b]));
                    }
                }
            }
        }
        on.truncate(max_keys);
        let how = it.get("how").filter(|h| hows.contains(h)).cloned().unwrap_or(json!("left"));
        let mut cols = vec![];
        for c in py_iter(it.get("cols"))? {
            let c = s(Some(&c))?;
            if !c.is_empty() {
                cols.push(json!(c));
            }
        }
        out.push(json!({"with": s(it.get("with"))?, "how": how, "on": on, "cols": cols}));
    }
    out.truncate(max_joins);
    Ok(Value::Array(out))
}

/// 並べる鍵（並びの番号・組み込みが先・id）と元
type Keyed = ((PyInt, i128, PyInt), Map<String, Value>);

fn order_of(v: &str) -> PyInt {
    let x = if v.is_empty() { "1000000" } else { v };
    int_key(x).unwrap_or(PyInt::Small(1_000_000))
}

/// いま効いているデータ元の並び（data_sources.sources）を、束に出す鍵だけにした物
fn sources(settings: &Value, rows: &[Value]) -> R<Vec<Value>> {
    // role（版 3.85.0）: ダッシュボードのデータの並び（/api/dashboard/sources）を窓が束から答える
    const KEEP: [&str; 14] =
        ["key", "kind", "name", "role", "place", "table", "base", "broken", "api", "lotSet", "joins", "read", "equipColumn", "equipMode"];
    Ok(sources_all(settings, rows, false)?
        .into_iter()
        .map(|d| {
            let mut o: Map<String, Value> = KEEP.iter().map(|k| (k.to_string(), d.get(*k).cloned().unwrap_or(Value::Null))).collect();
            // JSON の列の展開（版 3.120.0）: 決まりのある元だけ（無い元の束は前と同じ形）
            if let Some(e) = d.get("expand") {
                o.insert("expand".into(), e.clone());
            }
            Value::Object(o)
        })
        .collect())
}

/// data_sources.sources の全部の鍵（版 3.87.0。GET /api/sources: src/sources_list.rs）
pub(crate) fn sources_full(settings: &Value, rows: &[Value]) -> R<Vec<Map<String, Value>>> {
    sources_all(settings, rows, true)
}

/// data_sources.sources。full でなければ束に出す鍵の材料だけを作る（束は備考などの字を読まない: 読めない字で束を組めなくしない）
fn sources_all(settings: &Value, rows: &[Value], full: bool) -> R<Vec<Map<String, Value>>> {
    let mut by: Vec<(String, Map<String, Value>)> = vec![];
    for r in rows {
        let o = r.as_object().ok_or(Py("データ元の行が表でない"))?;
        let k = s(o.get("キー")).map_err(|e| e.at("data_sources", r))?;
        match by.iter_mut().find(|(n, _)| *n == k) {
            Some(slot) => slot.1 = o.clone(),
            None => by.push((k, o.clone())),
        }
    }
    let builtins = t(&["sources", "builtins"]).as_array().cloned().unwrap_or_default();
    let mut out: Vec<Map<String, Value>> = vec![];
    for b in &builtins {
        let bk = b["key"].as_str().unwrap_or("");
        let row = by.iter().find(|(n, _)| n == bk).map(|(_, r)| r.clone()).unwrap_or_default();
        // 行から作る所の誤りは、その行を原因に添える（版 3.109.0 の作った後の採点の割れ 1。行の無い組み込みは添えない）
        let one = || -> R<Map<String, Value>> {
            let mut d = b.as_object().cloned().unwrap_or_default();
            d.insert("builtin".into(), json!(true));
            if full {
                d.insert("id".into(), row.get("id").cloned().unwrap_or(Value::Null));
                d.insert("rev".into(), row.get("rev").cloned().unwrap_or(Value::Null));
                d.insert("note".into(), json!(s(row.get("備考"))?));
                d.insert("storage".into(), json!(if b["settings"].is_object() { "settings" } else { "master" }));
                d.insert("pattern".into(), json!(""));
            }
            let dflt: Map<String, Value>;
            if b["kind"] == "cm3" {
                let place = s(b["settings"]["place"].as_str().and_then(|k| dotted(settings, k)))?;
                d.insert("place".into(), json!(place));
                d.insert("table".into(), json!(""));
                dflt = json!({"equip_column": b["equipColumn"], "equip_mode": b["equipMode"]}).as_object().cloned().unwrap();
            } else if b["settings"].is_object() {
                let keys = &b["settings"];
                let get = |k: &str| keys[k].as_str().and_then(|k| dotted(settings, k));
                d.insert("place".into(), json!(unquote(&s(get("place"))?)));
                d.insert("table".into(), json!(s(get("table"))?));
                if full && keys.get("pattern").is_some_and(|p| truthy(Some(p))) {
                    d.insert("pattern".into(), json!(s(get("pattern"))?));
                }
                dflt = json!({"equip_column": b["equipColumn"], "equip_mode": b["equipMode"]}).as_object().cloned().unwrap();
            } else {
                let mut m = t(&["sources", "wipDefault"]).as_object().cloned().unwrap_or_default();
                let src = dict_or_empty(settings.get("sources"))?;
                m.extend(dict_or_empty(src.get(bk))?);
                let place = {
                    let p = s(row.get("場所"))?;
                    if p.is_empty() {
                        s(m.get("source"))?
                    } else {
                        p
                    }
                };
                let table = {
                    let p = s(row.get("表"))?;
                    if p.is_empty() {
                        s(m.get("table"))?
                    } else {
                        p
                    }
                };
                d.insert("place".into(), json!(unquote(&place)));
                d.insert("table".into(), json!(table));
                if full {
                    d.insert("placeDefault".into(), json!(unquote(&s(m.get("source"))?)));
                }
                dflt = m;
            }
            let has_row = !row.is_empty();
            let ec = if has_row { s(row.get("設備の列"))? } else { s(dflt.get("equip_column"))? };
            d.insert("equipColumn".into(), json!(ec));
            let mut em = if has_row { s(row.get("設備の取り出し方"))? } else { String::new() };
            if em.is_empty() {
                em = s(dflt.get("equip_mode"))?;
            }
            if em.is_empty() {
                em = "そのまま".into();
            }
            d.insert("equipMode".into(), json!(em));
            let name = s(row.get("表示名"))?;
            d.insert("name".into(), if name.is_empty() { b["name"].clone() } else { json!(name) });
            d.insert("read".into(), read_params(settings, bk, &row)?);
            d.insert("lotSet".into(), json!(s(row.get("ロット番号の列"))?));
            let joins = if b["kind"] == "cm3" && !has_row {
                joins_of(Some(&Value::Array(vec![t(&["sources", "scheduleJoin"]).clone()])))?
            } else {
                joins_of(row.get("結合"))?
            };
            d.insert("joins".into(), joins);
            d.insert("order".into(), json!(s(row.get("並び"))?));
            d.insert("id".into(), row.get("id").cloned().unwrap_or(Value::Null));
            if full {
                if b["kind"] == "cm3" && !has_row {
                    d.insert("joinsDefault".into(), json!(true));
                }
                d.insert("listed".into(), json!(matches!(bk, "lot" | "work") || s(row.get("画面"))? != "無"));
                d.insert("rowRead".into(), row_read(&row)?);
                let groupable = t(&["sources", "groupable"]).as_array().is_some_and(|g| g.iter().any(|x| x.as_str() == Some(bk)));
                d.insert("groupSet".into(), json!(if groupable { s(row.get("グループ"))? } else { String::new() }));
            }
            Ok(d)
        };
        let d = one().map_err(|e| if row.is_empty() { e } else { e.at("data_sources", &Value::Object(row.clone())) })?;
        out.push(d);
    }
    // 足した元は行の順（同じキーの行が 2 つあれば 2 つとも。Python の added は rows を回す）
    for row in rows {
        let r = row.as_object().ok_or(Py("データ元の行が表でない"))?;
        let k = &s(r.get("キー")).map_err(|e| e.at("data_sources", row))?;
        if k.is_empty() || builtins.iter().any(|b| b["key"].as_str() == Some(k)) {
            continue;
        }
        let one = || -> R<Value> {
            let name = s(r.get("表示名"))?;
            let mode = s(r.get("設備の取り出し方"))?;
            let role = s(r.get("役割"))?;
            let mut d = json!({"key": k, "name": if name.is_empty() { k.clone() } else { name }, "kind": "file",
                       "role": if role.is_empty() { "その他".to_string() } else { role },
                       "place": unquote(&s(r.get("場所"))?), "table": s(r.get("表"))?, "equipColumn": s(r.get("設備の列"))?,
                       "equipMode": if mode.is_empty() { "そのまま".to_string() } else { mode }, "builtin": false,
                       "api": format!("/api/src/{k}"), "id": r.get("id").cloned().unwrap_or(Value::Null),
                       "read": read_params(settings, k, r)?, "lotSet": s(r.get("ロット番号の列"))?, "joins": joins_of(r.get("結合"))?,
                       "order": s(r.get("並び"))?, "base": s(r.get("元"))?});
            // JSON の列の展開（版 3.120.0。src/json_expand.rs）: 決まりのある行だけ（無い行の答えは前と同じ形）
            let expand = s(r.get("展開"))?;
            if !expand.is_empty() {
                d["expand"] = json!(expand);
            }
            if full {
                let o = d.as_object_mut().unwrap();
                o.insert("pattern".into(), json!(""));
                o.insert("screen".into(), json!(format!("src:{k}")));
                o.insert("listed".into(), json!(s(r.get("画面"))? != "無"));
                o.insert("storage".into(), json!("master"));
                o.insert("settings".into(), Value::Null);
                o.insert("rev".into(), r.get("rev").cloned().unwrap_or(Value::Null));
                o.insert("note".into(), json!(s(r.get("備考"))?));
                o.insert("rowRead".into(), row_read(r)?);
                o.insert("groupSet".into(), json!(s(r.get("グループ"))?));
            }
            Ok(d)
        };
        let d = one().map_err(|e| e.at("data_sources", row))?;
        out.push(d.as_object().cloned().unwrap());
    }
    // 並び: 実績（work）だけ決まった置き場。品質も「並び」の列で並べ、グループに入れられる（版 3.122.0。前は品質・実績の 2 つを頭に固定）
    let work = out.iter().position(|d| d["key"] == "work").map(|i| out.remove(i));
    let rest = std::mem::take(&mut out);
    let mut keyed: Vec<Keyed> = vec![];
    for d in rest {
        let builtin = d["builtin"] == true;
        let order = d["order"].as_str().unwrap_or("").to_string();
        let a = if !order.is_empty() || !builtin {
            order_of(&order)
        } else if d.get("last") == Some(&json!(true)) {
            PyInt::Small(10_000_000)
        } else if d["key"] == "lot" {
            // 並べていない品質は前と同じくいちばん頭（ほかの組み込みの行の id に負けない。版 3.122.0）
            PyInt::Small(-1)
        } else {
            PyInt::Small(0)
        };
        // int() で読めない id（"x"）は 0（版 3.108.0。Python の data_sources.sources と同じ。前は Python が落ちた）
        let id = if truthy(d.get("id")) { wide_int(&d["id"]).unwrap_or(PyInt::Small(0)) } else { PyInt::Small(0) };
        keyed.push(((a, if builtin { 0 } else { 1 }, id), d));
    }
    keyed.sort_by(|a, b| a.0.cmp(&b.0));
    out.extend(keyed.into_iter().map(|(_, d)| d));
    // 実績は品質の後ろ（品質が頭のとき。前と同じ並び）、品質を動かしたら頭（グループなしのいちばん上）
    if let Some(w) = work {
        let at = usize::from(out.first().is_some_and(|d| d["key"] == "lot"));
        out.insert(at, w);
    }
    // 結合した表: 場所・表は元の物
    let snapshot = out.clone();
    for d in out.iter_mut() {
        let base = d.get("base").and_then(Value::as_str).unwrap_or("").to_string();
        if base.is_empty() {
            continue;
        }
        match snapshot.iter().rev().find(|x| x["key"].as_str() == Some(base.as_str())) {
            Some(b) if !b.get("base").and_then(Value::as_str).is_some_and(|x| !x.is_empty()) && b["kind"] == "file" => {
                d.insert("kind".into(), json!("view"));
                d.insert("place".into(), b["place"].clone());
                d.insert("table".into(), b["table"].clone());
                if full {
                    d.insert("baseName".into(), b["name"].clone());
                }
            }
            _ => {
                d.insert("kind".into(), json!("view"));
                d.insert("place".into(), json!(""));
                d.insert("table".into(), json!(""));
                d.insert("broken".into(), json!(true));
            }
        }
    }
    if full {
        groups_and_uses(&mut out);
    }
    Ok(out)
}

/// 行の「確かめる間隔」「古さの警告」の字（data_sources の rowRead）
fn row_read(row: &Map<String, Value>) -> R<Value> {
    let mut o = Map::new();
    for (_, col) in t(&["sources", "rowRead"]).as_object().into_iter().flatten() {
        let col = col.as_str().unwrap_or("");
        o.insert(col.into(), json!(s(row.get(col))?));
    }
    Ok(Value::Object(o))
}

/// グループ（見出しのタブのまとまり）・結合の要約（data_join.describe）・使っている元（usedBy）
fn groups_and_uses(out: &mut [Map<String, Value>]) {
    let tl = &t(&["sourcesList"]);
    let (no_group, master) = (tl["noGroup"].as_str().unwrap_or("-"), tl["masterRole"].as_str().unwrap_or("マスタ"));
    let mut names: Vec<(String, Value)> = vec![];
    for d in out.iter() {
        let k = d["key"].as_str().unwrap_or("").to_string();
        match names.iter_mut().find(|(n, _)| *n == k) {
            Some(slot) => slot.1 = d["name"].clone(),
            None => names.push((k, d["name"].clone())),
        }
    }
    let snapshot: Vec<Map<String, Value>> = out.to_vec();
    for (i, d) in out.iter_mut().enumerate() {
        let set = d["groupSet"].as_str().unwrap_or("").to_string();
        // 組み込みの既定のグループ（版 3.128.0: 品質データは「品質」。行のグループが空〈前の版の行・行が無い〉なら既定。「-」はグループから出した印）
        let dflt = d.get("groupDefault").and_then(Value::as_str).unwrap_or("").to_string();
        let group = if set == no_group {
            String::new()
        } else if !set.is_empty() {
            set
        } else if !dflt.is_empty() {
            dflt
        } else if d["role"].as_str() == Some(master) && d["api"].as_str().is_some_and(|a| a.starts_with("/api/src/")) {
            master.to_string()
        } else {
            String::new()
        };
        d.insert("group".into(), json!(group));
        let text: Vec<String> = d["joins"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|j| {
                let w = j["with"].as_str().unwrap_or("");
                let name = names.iter().find(|(n, _)| n == w).map(|(_, v)| py_str(v)).unwrap_or_else(|| w.to_string());
                let how = tl["howLabels"][j["how"].as_str().unwrap_or("")].as_str().unwrap_or("");
                let on: Vec<String> = j["on"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|p| format!("{} = {}", p[0].as_str().unwrap_or(""), p[1].as_str().unwrap_or("")))
                    .collect();
                format!("{name} を{how}（{}）", on.join("・"))
            })
            .collect();
        d.insert("joinText".into(), json!(text.join("・")));
        let key = d["key"].clone();
        let used: Vec<Value> = snapshot
            .iter()
            .enumerate()
            .filter(|(j, x)| {
                *j != i && (x.get("base") == Some(&key) || x["joins"].as_array().into_iter().flatten().any(|jn| jn["with"] == key))
            })
            .map(|(_, x)| x["key"].clone())
            .collect();
        d.insert("usedBy".into(), Value::Array(used));
    }
    // 結合した表は元のグループに並ぶ（版 3.122.0。元を動かすと一緒に動く。元が見つからない〈broken〉表は自分のグループのまま）
    let groups: Vec<(Value, Value)> = out.iter().map(|d| (d["key"].clone(), d["group"].clone())).collect();
    for d in out.iter_mut() {
        if d["kind"] != "view" {
            continue;
        }
        if let Some((_, g)) = groups.iter().rev().find(|(k, _)| d.get("base") == Some(k)) {
            d.insert("group".into(), g.clone());
        }
    }
}

// ------------------------------------------------------------------ 設備グループ（前の版の equip_groups の view・ordered）
/// 設備グループの行のルール（equip_groups.rules_of）→ (当てる決まり, 除く設備, 当てていない決まり〈{op, value, why}〉)。
/// 読めない・重い・窓で写せない正規表現の決まりは、その決まりだけを当てずに理由を添えて残し、ほかは残す（版 3.102.0。Python と同じ。
/// 前は Python が 1 つでも断る決まりがあると全部を消し、窓は正規表現があると束を Python に尋ねた）
pub(crate) fn group_rules(row: &Map<String, Value>) -> R<(Value, Value, Vec<Value>)> {
    let text = if truthy(row.get("ルール")) { row.get("ルール").cloned().unwrap() } else { json!("{}") };
    let d: Value = match &text {
        Value::String(x) => {
            // 大きな整数も印の字で読む（版 3.109.0。比べ方〈op〉・値は str() で桁の字）
            if crate::master_rows::text_split_held(x) {
                return Err(Py("設備グループのルールが窓の読めない JSON（NaN・深い入れ子）"));
            }
            crate::held::text_value(x).unwrap_or(json!({}))
        }
        _ => json!({}), // json.loads(数・表) は TypeError → {}
    };
    let d = if d.is_object() { d } else { json!({}) };
    let ops = t(&["equipGroups", "ruleOps"]).as_array().cloned().unwrap_or_default();
    let max = t(&["equipGroups", "maxRules"]).as_u64().unwrap_or(12) as usize;
    let mut rules: Vec<Value> = vec![];
    let mut unapplied: Vec<Value> = vec![];
    if let Some(Value::Array(a)) = d.get("rules") {
        for r in a.iter().take(max) {
            // 読めない決まりも黙って外さず、理由を添えて残す（版 3.102.0 の作った後の採点の割れ 4。Python の rules_of と同じ）
            let Some(o) = r.as_object() else {
                unapplied.push(json!({"op": null, "value": "", "why": "読めない決まりです（表でない）。"}));
                continue;
            };
            if matches!(o.get("op"), Some(Value::Array(_) | Value::Object(_))) {
                return Err(Py("設備グループのルールの op が並び・表（Python は in で落ちる）").python_too());
            }
            let raw = if truthy(o.get("value")) { s(o.get("value"))? } else { String::new() };
            let val: String = pyfmt::strip(&raw).chars().take(80).collect();
            let op = match o.get("op") {
                None | Some(Value::Null) => None,
                Some(Value::String(x)) if x.is_empty() => None,
                Some(x) => Some(x),
            };
            let Some(op) = op else {
                unapplied.push(json!({"op": null, "value": val, "why": "読めない決まりです（比べ方〈op〉がありません）。"}));
                continue;
            };
            if !ops.contains(op) {
                unapplied.push(json!({"op": op, "value": val, "why": format!("読めない決まりです（知らない比べ方「{}」）。", py_str(op))}));
                continue;
            }
            if val.is_empty() {
                continue;
            }
            if op == "regex" {
                // equip_groups.clean_rules と同じ順: 書き方（equip_regex）→ 読めるか → 重さ（formula.regex_risk）
                let why = crate::equip_regex::why_of(&val);
                let units: Vec<u16> = val.encode_utf16().collect();
                let why = if !why.is_empty() {
                    format!("正規表現「{val}」は{why}。")
                } else if fancy_regex::Regex::new(&val).is_err() {
                    return Err(Py("設備グループの正規表現を窓が読めない（Python の re の言葉で断る）"));
                } else if let Some(risk) = crate::formula::regex_risk(&units) {
                    format!("正規表現「{val}」: {risk}")
                } else {
                    String::new()
                };
                if !why.is_empty() {
                    unapplied.push(json!({"op": op, "value": val, "why": why}));
                    continue;
                }
            }
            let x = json!({"op": op, "value": val});
            if !rules.contains(&x) {
                rules.push(x);
            }
        }
    }
    let ex = if rules.is_empty() && unapplied.is_empty() { vec![] } else { eq_list(d.get("except"))? };
    Ok((json!(rules), json!(ex), unapplied))
}

/// 設備の並び（shifts.equipment_list）。並びの中の並び・表も Python の str()（repr）の字（版 3.109.0。worksum::equipment_list が py_str で
/// 字にする。前は組まずに節を window にした）
fn eq_list(v: Option<&Value>) -> R<Vec<String>> {
    Ok(equipment_list(v))
}

fn group_order(row: &Map<String, Value>) -> PyInt {
    if !truthy(row.get("表示順")) {
        return PyInt::Small(0);
    }
    wide_int(&row["表示順"]).unwrap_or(PyInt::Small(0))
}

pub(crate) fn group_views(rows: &[Value]) -> R<Vec<Value>> {
    let mut keyed = vec![];
    for r in rows {
        let o = r.as_object().ok_or(Py("設備グループの行が表でない"))?;
        let id = if truthy(o.get("id")) { int_of(o.get("id")).map_err(|e| e.at("equipment_groups", r))? } else { PyInt::Small(0) };
        keyed.push(((group_order(o), id), o));
    }
    keyed.sort_by(|a, b| a.0.cmp(&b.0));
    let set_default = t(&["equipGroups", "setDefault"]).clone();
    let mut out = vec![];
    for (_, o) in keyed {
        let row = Value::Object(o.clone());
        let (rules, ex, unapplied) = group_rules(o).map_err(|e| e.at("equipment_groups", &row))?;
        let pick = |k: &str, d: Value| o.get(k).filter(|v| truthy(Some(v))).cloned().unwrap_or(d);
        let mut v = json!({"id": o.get("id").cloned().unwrap_or(Value::Null), "name": pick("名称", json!("")), "set": pick("まとめ方", set_default.clone()),
                        "equipment": eq_list(o.get("設備")).map_err(|e| e.at("equipment_groups", &row))?, "rules": rules, "except": ex, "order": crate::held::int_value(&group_order(o)),
                        "note": pick("備考", json!("")), "rev": o.get("rev").cloned().unwrap_or(json!(1)),
                        "updated_at": o.get("updated_at").cloned().unwrap_or(json!("")), "updated_by": pick("updated_by", json!({}))});
        if !unapplied.is_empty() {
            v["unapplied"] = json!(unapplied); // 当てていない決まりと理由（無ければ鍵を出さない。Python の rules_of と同じ）
        }
        out.push(v);
    }
    Ok(out)
}

// ------------------------------------------------------------------ 変換表（前の版の conversions の tables）
/// conversions._j: 並び・表はそのまま、空でない字は JSON として読み、型が既定と違えば既定
fn conv_j(v: Option<&Value>, list: bool, keep_big: bool) -> R<Value> {
    let dflt = if list { json!([]) } else { json!({}) };
    let x = match v {
        Some(x @ (Value::Array(_) | Value::Object(_))) => return Ok(x.clone()),
        Some(Value::String(t)) if !pyfmt::strip(t).is_empty() && !crate::held::is_held(v.unwrap()) => {
            // i64・u64 に入らない整数は桁のまま持つ（版 3.108.0。src/held.rs）。式が引く形（conv_tables）も版 3.112.0 から同じ
            // （式の conv は印の字を画面の JavaScript と同じ数の字で比べる: formula::json_text。前は Python に尋ねた）
            if keep_big && crate::master_rows::split_wide(t.as_bytes()) {
                let x = (crate::master_rows::json_depth(t.as_bytes()) < crate::master_rows::SERDE_DEPTH)
                    .then(|| crate::held::parse(&crate::master_rows::inner_text(t)).ok())
                    .flatten()
                    .filter(|x| !crate::held::has_nonfinite(x) && !crate::held::has_lone(x))
                    .ok_or(Py("変換表の字が窓の読めない JSON"))?;
                return Ok(if x.is_array() == list && (x.is_array() || x.is_object()) { x } else { dflt });
            }
            if crate::master_rows::text_split_py(t) {
                return Err(Py("変換表の字が窓の読めない JSON"));
            }
            match serde_json::from_str::<Value>(&crate::master_rows::inner_text(t)) {
                Ok(x) => x,
                Err(_) => return Ok(dflt),
            }
        }
        _ => return Ok(dflt),
    };
    Ok(if x.is_array() == list && (x.is_array() || x.is_object()) { x } else { dflt })
}

fn conv_order(o: &Map<String, Value>) -> PyInt {
    match o.get("表示順") {
        None | Some(Value::Null) => PyInt::Small(0),
        Some(x) => wide_int(x).unwrap_or(PyInt::Small(0)),
    }
}

/// conversions.ordered の順（表示順 → id。同じなら元の順）の行の位置（版 3.93.0 から変換表の道〈src/conversions_write.rs〉も使う）
pub fn conv_order_index(rows: &[Value]) -> R<Vec<usize>> {
    let mut keyed = vec![];
    for (i, r) in rows.iter().enumerate() {
        let o = r.as_object().ok_or(Py("変換表の行が表でない"))?;
        // int() で読めない id（"y"）は 0（版 3.108.0。Python の conversions.ordered と同じ。前は Python が落ちた）
        let id = if truthy(o.get("id")) { wide_int(&o["id"]).unwrap_or(PyInt::Small(0)) } else { PyInt::Small(0) };
        keyed.push(((conv_order(o), id), i));
    }
    keyed.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(keyed.into_iter().map(|(_, i)| i).collect())
}

/// 変換表の行（conversions.view の表示順を除いた形）を ordered（表示順 → id）の順に
fn conv_rows(rows: &[Value], keep_big: bool) -> R<Vec<(PyInt, Value)>> {
    let mut out = vec![];
    for i in conv_order_index(rows)? {
        let o = rows[i].as_object().ok_or(Py("変換表の行が表でない"))?;
        let one = || -> R<(PyInt, Value)> {
            let order = conv_order(o);
            let rows = match conv_j(o.get("判定"), true, keep_big)? {
            Value::Array(a) => a
                .into_iter()
                .filter_map(|x| x.as_object().cloned())
                .map(|x| json!({"when": x.get("when").filter(|w| w.is_object()).cloned().unwrap_or(json!({})), "out": x.get("out").cloned().unwrap_or(json!(""))}))
                .collect(),
            _ => vec![],
        };
            let other = match o.get("その他") {
                x if !truthy(x) => String::new(),
                // 並び・表は Python の str()（repr。版 3.113.0。前は Python に尋ねた）
                Some(x) => py_str(x),
                None => String::new(),
            };
            Ok((
                order,
                json!({"id": o.get("id").cloned().unwrap_or(Value::Null), "name": pstr(o.get("名前"))?, "inputs": conv_j(o.get("入力"), true, keep_big)?,
                                "rows": rows, "other": other, "apply": conv_j(o.get("当て方"), false, keep_big)?}),
            ))
        };
        out.push(one().map_err(|e| e.at("conversions", &rows[i]))?);
    }
    Ok(out)
}

/// 変換表の画面の形（conversions.view。表示順も）を ordered の順に。表示順が JSON の数（i64）に入らなければ Err（画面は Python が描く）
pub fn conv_views(rows: &[Value]) -> R<Vec<Value>> {
    conv_rows(rows, true)?
        .into_iter()
        .map(|(order, mut v)| {
            v["order"] = crate::held::int_value(&order); // 大きな表示順も桁のまま（版 3.108.0）
            Ok(v)
        })
        .collect()
}

/// 式の conv が引く形（conversions.tables: 名前ごとに最初の表）
fn conv_tables(rows: &[Value]) -> R<Value> {
    let mut out = Map::new();
    for (_, v) in conv_rows(rows, true)? {
        let name = v["name"].as_str().unwrap_or("").to_string();
        if name.is_empty() || out.contains_key(&name) {
            continue;
        }
        out.insert(name, json!({"inputs": v["inputs"], "rows": v["rows"], "other": v["other"]}));
    }
    Ok(Value::Object(out))
}

// ------------------------------------------------------------------ 束を組む
/// work_log.ordered を、選んだ行（ダッシュボードの表示する設備など）に。並びが字にできなければ None
pub fn work_order(rows: Vec<&Value>) -> Option<Vec<&Value>> {
    let mut keyed = vec![];
    for (i, r) in rows.into_iter().enumerate() {
        let n = int_key(&pstr(r.get("並び")).ok()?);
        keyed.push(((n.is_none(), n.unwrap_or(PyInt::Small(0)), i), r));
    }
    keyed.sort_by(|a, b| a.0.cmp(&b.0));
    Some(keyed.into_iter().map(|(_, r)| r).collect())
}

/// work_log.ordered: 並びの番号 → 番号の無い行は登録の順で後ろに
fn work_ordered(rows: &[Value]) -> R<Vec<&Value>> {
    let mut keyed = vec![];
    for (i, r) in rows.iter().enumerate() {
        let raw = pstr(r.get("並び"))?;
        let n = int_key(&raw);
        keyed.push(((n.is_none(), n.unwrap_or(PyInt::Small(0)), i), r));
    }
    keyed.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(keyed.into_iter().map(|(_, r)| r).collect())
}

fn name_of(r: &Value, k: &str) -> R<String> {
    match r.get(k) {
        x if !truthy(x) => Ok(String::new()),
        // 並び・表の名前は Python の str() の字（['X']。版 3.108.0。前は束を組めず、設備グループの選べる設備も Python に任せた）
        Some(x) => Ok(py_str(x)),
        None => Ok(String::new()),
    }
}

/// 束・画面・/api/config の材料（Builder::inputs）
pub struct Inputs {
    /// 配った設定（APP_SETTINGS）
    pub settings: Value,
    /// 参照先マスタを重ねた設定（effective_settings。束に出る項目だけ）
    pub eff: Value,
    pub who: Value,
    /// マスタの置き場（束の access.place）
    pub place: Value,
    p: Place,
    /// 配った設定の段の壊れ（版 3.112.0。{stage, file, why}。束の settingsBroken）
    problems: Vec<Value>,
    /// 配った設定が読めない理由（版 3.112.0。読めなければ設定は空の表で、配った設定を使う節を組まない）
    config_bad: Option<String>,
    /// 配った設定のファイルの名前（理由の言葉）
    config_name: String,
}

impl Inputs {
    /// 窓が Python と同じに読めないマスタ（共有にまだ無い）は組まない。版 3.109.0（H3）: i64・u64 に入らない整数のファイルも
    /// src/held.rs の印の字で読み（前は Place::split_file で Python に尋ねた）、データ元・実績の設備の読めない行（値が並び・表）も
    /// Python の str()（repr）で読む（前は Python に尋ねた）
    pub fn check(&self, name: &str) -> R<()> {
        if !self.p.seed(name) {
            return Err(Py("共有にまだ無いマスタ（Python が写しから最初の版を作る）"));
        }
        Ok(())
    }

    /// マスタの行（MasterRepository の読み方: 前の名前の列を今の名前へ・版の無い行は 1）。表でない行は飛ばす
    /// （版 3.102.0。Python の MasterRepository._list と同じ。飛ばした行は束の節の broken の警告〈warn〉が言う）
    pub fn rows(&self, name: &str) -> R<Vec<Value>> {
        let rows = self.p.rows(name).map_err(|_| Py("マスタが読めない"))?;
        Ok(rows.iter().filter_map(|r| norm_row(name, r)).collect())
    }

    /// 行が置き場のファイルの何行目か（版 3.109.0。rows と同じ形にそろえてから、最初に同じ行。表でない行・隔てた行も数える）
    pub fn row_no(&self, name: &str, row: &Value) -> Option<usize> {
        let all = self.p.rows_all(name).ok()?;
        all.iter().position(|r| norm_row(name, r).as_ref() == Some(row)).map(|i| i + 1)
    }

    /// マスタの版の番号（MasterStore.revision。読めなければ Err）
    pub fn revision(&self, name: &str) -> R<i64> {
        self.p.revision(name).map_err(|_| Py("マスタの版が読めない"))
    }

    /// 参照先の項目ごとの答え（GET /api/settings の items。path_settings.effective の items。版 3.89.0）。Python と同じに組めなければ Err
    pub fn settings_items(&self) -> R<Vec<Value>> {
        self.check("path_settings")?;
        effective_items(&self.settings, &self.rows("path_settings")?)
    }

    /// 更新の置き場（GET /api/update/settings の source。版 3.95.0）: `str((effective_settings(app).get("update") or {}).get("source") or "")`。
    /// 版 3.112.0: 決めるのは update.source の段だけ（ほかの段〈lot_list など〉が壊れていても、配った設定が NaN でも決まる。更新の係が
    /// 置き場を見失って直した版を配れなくならないように）。参照先が読めない・共有にまだ無いときは配った設定で動く（effective_settings と同じ）。
    /// update の段が表でない（字・並び・数・null）ときは参照先の値を重ねず（Python の _set も飛ばす）、配った設定の値も読めないので ""（更新を確かめない）
    /// Err は置き場が決まらない形（窓の通しの 4d で見つけた: 前は空の字を答え、更新の係が控えた置き場を空で上書きして、次の起動で
    /// 新しい版を見つけられなかった）: 配った設定が読めず参照先にも更新の置き場が無い・update の段が表でない字・並び・数（null は「置かない」の空）
    pub fn update_source(&self) -> R<String> {
        let _ = self.check("path_settings");
        let rows = self.rows("path_settings").unwrap_or_default();
        let v = update_source_of(&self.settings, &rows);
        let up = self.settings.get("update");
        // 参照先に置き場の行がある（画面で決めた）のに段が null（版 3.112.0 の作った後の採点の割れ 5: 前は空と答え、控えを空で上書きした）
        let item =
            t(&["settingsItems"]).as_array().into_iter().flatten().find(|i| i["key"] == "update.source").cloned().unwrap_or(Value::Null);
        let row_value = rows
            .iter()
            .rev()
            .find(|r| r.get("項目").filter(|v| truthy(Some(v))).map(py_str).as_deref() == Some("update.source"))
            .and_then(|r| parse_item(&item, r.get("値")));
        let unknown_stage = up.is_some_and(|u| (truthy(Some(u)) && !u.is_object()) || (u.is_null() && row_value.is_some()));
        if (self.config_bad.is_some() && !truthy(Some(&v))) || unknown_stage {
            return Err(Py("更新の置き場が決まらない（配った設定が読めない・update の段が表でない）"));
        }
        Ok(if truthy(Some(&v)) { py_str(&v) } else { String::new() })
    }

    /// 配った設定の段の壊れ（版 3.112.0。束の settingsBroken・事例の表の stages）
    pub fn problems(&self) -> &[Value] {
        &self.problems
    }
}

/// effective_settings の update.source（版 3.112.0: update.source の段だけを見る）
fn update_source_of(settings: &Value, rows: &[Value]) -> Value {
    let item = t(&["settingsItems"]).as_array().into_iter().flatten().find(|i| i["key"] == "update.source").cloned().unwrap_or(Value::Null);
    // dict の内包表記と同じく後ろの行が勝つ
    let row = rows.iter().rev().find(|r| r.get("項目").filter(|v| truthy(Some(v))).map(py_str).as_deref() == Some("update.source"));
    let up = settings.get("update");
    let table = match up {
        None => true,
        Some(v) => v.is_object(),
    };
    if let (Some(v), true) = (row.and_then(|r| parse_item(&item, r.get("値"))), table) {
        return v;
    }
    match up {
        Some(Value::Object(o)) => o.get("source").cloned().unwrap_or(Value::Null),
        _ => Value::Null,
    }
}

/// GET /api/sources のうち、マスタと設定から決まる部分（版 3.87.0。写しの様子・行の数・結合の数・スケジュールのカードは src/sources_list.rs）
pub struct SourcesParts {
    /// データ元の並び（data_sources.sources の全部の鍵）に conn・placeChanged・shellLists・equipCount を足した物
    pub items: Vec<Map<String, Value>>,
    pub others: Vec<Value>,
    pub new_conn: Value,
    /// スケジュールの設備の数（schedule.config の equipments。カードを Python に尋ねられないとき）
    pub schedule_equips: usize,
}

/// 参照先の値を配った設定に重ねられるか（path_settings._set: 途中の段が無ければ作り、表なら下りる。表でない段〈字・null・並び〉は Python が落ちる）
pub fn sections_ok(settings: &Value, key: &str) -> bool {
    let parts: Vec<&str> = key.split('.').collect();
    let mut cur = settings;
    for p in &parts[..parts.len() - 1] {
        match cur.get(p) {
            None => return true,
            Some(v) if v.is_object() => cur = v,
            Some(_) => return false,
        }
    }
    true
}

/// path_settings.effective の items（項目ごとの答え: 既定・マスタの値・効いている値・版）
fn effective_items(settings: &Value, rows: &[Value]) -> R<Vec<Value>> {
    let mut by: Vec<(String, &Value)> = vec![];
    for r in rows {
        let k = pstr(r.get("項目"))?;
        match by.iter_mut().find(|(n, _)| *n == k) {
            Some(slot) => slot.1 = r,
            None => by.push((k, r)),
        }
    }
    let mut out = vec![];
    for it in t(&["settingsItems"]).as_array().into_iter().flatten() {
        let key = it["key"].as_str().unwrap_or("");
        let default = dotted(settings, key).cloned().unwrap_or(Value::Null);
        let row = by.iter().find(|(n, _)| n == key).map(|(_, r)| *r);
        // 値を重ねる段が表でなくても、項目の答えは値を言う（Python の path_settings.effective も _set を飛ばして項目は返す。版 3.112.0）
        let value = row.and_then(|r| parse_item(it, r.get("値")));
        let mut o = it.as_object().cloned().unwrap_or_default();
        let has = value.is_some();
        o.insert("default".into(), default.clone());
        o.insert("value".into(), value.clone().unwrap_or(Value::Null));
        o.insert("effective".into(), value.unwrap_or(default));
        o.insert("source".into(), json!(if has { "master" } else { "default" }));
        for k in ["id", "rev", "updated_at", "updated_by"] {
            o.insert(k.into(), row.and_then(|r| r.get(k)).cloned().unwrap_or(Value::Null));
        }
        out.push(Value::Object(o));
    }
    Ok(out)
}

/// data_sources.conn_bind（項目 → 置き場。並びは答えの順）
fn conn_bind(item: &Map<String, Value>) -> Vec<(String, String)> {
    let tl = &t(&["sourcesList"]);
    let pairs = |v: &Value| -> Vec<(String, String)> {
        v.as_array()
            .into_iter()
            .flatten()
            .map(|p| (p[0].as_str().unwrap_or("").to_string(), p[1].as_str().unwrap_or("").to_string()))
            .collect()
    };
    if item.get("kind").and_then(Value::as_str) == Some("view") || truthy(item.get("base")) {
        return vec![("lot".into(), "row:ロット番号の列".into())];
    }
    let key = item.get("key").and_then(Value::as_str).unwrap_or("");
    let bound = &tl["connBind"][key];
    if bound.is_array() {
        pairs(bound)
    } else if item.get("kind").and_then(Value::as_str) == Some("file") {
        pairs(&tl["connFile"])
    } else {
        vec![]
    }
}

/// data_sources.conn_of（接続の設定の欄の並び）
fn conn_of(item: &Map<String, Value>, row: Option<&Map<String, Value>>, items: &[Value], defaults: &Map<String, Value>) -> R<Value> {
    let specs = &t(&["sourcesList", "connSpecs"]);
    let mut out = vec![];
    for (field, place) in conn_bind(item) {
        let mut o = Map::new();
        o.insert("id".into(), json!(field));
        o.extend(specs[field.as_str()].as_object().cloned().unwrap_or_default());
        if let Some(col) = place.strip_prefix("row:") {
            let v = s(row.and_then(|r| r.get(col)))?;
            let dflt = defaults.get(&field).cloned().unwrap_or(json!(""));
            let eff = if v.is_empty() { dflt.clone() } else { json!(v) };
            let rev = row.and_then(|r| r.get("rev")).filter(|x| truthy(Some(x))).cloned().unwrap_or(json!(0));
            o.extend([
                ("bind".into(), json!("row")),
                ("item".into(), json!(col)),
                ("value".into(), json!(v)),
                ("default".into(), dflt),
                ("effective".into(), eff),
                ("rev".into(), rev),
            ]);
        } else {
            let it =
                items.iter().find(|i| i["key"].as_str() == Some(place.as_str())).and_then(Value::as_object).cloned().unwrap_or_default();
            if !it.is_empty() {
                for k in ["kind", "min", "max", "hint", "check_url"] {
                    if let Some(v) = it.get(k) {
                        o.insert(k.into(), v.clone());
                    }
                }
            }
            let blank = |k: &str| it.get(k).filter(|x| !x.is_null()).cloned().unwrap_or(json!(""));
            let rev = it.get("rev").filter(|x| truthy(Some(x))).cloned().unwrap_or(json!(0));
            let (mut dflt, mut eff) = (blank("default"), it.get("effective").cloned().unwrap_or(Value::Null));
            // 配った設定の数の設定が数でなければ、既定と効いている値を写しの係と同じ既定に替えて知らせる（版 3.106.0。data_sources.conn_of）
            let mut warns: Vec<String> = vec![];
            if field == "refresh" || field == "stale" {
                let code = t(&["sources", "readDefaults", if field == "refresh" { "refresh_seconds" } else { "stale_hours" }]);
                for x in [&mut eff, &mut dflt] {
                    if !num_setting(x, code)?.1 {
                        warns.push(num_warn(&field, x, code));
                        *x = code.clone();
                    }
                }
            }
            o.extend([
                ("bind".into(), json!("settings")),
                ("item".into(), json!(place)),
                ("value".into(), blank("value")),
                ("default".into(), dflt),
                ("effective".into(), eff),
                ("rev".into(), rev),
            ]);
            if let Some(w) = warns.first() {
                o.insert("warn".into(), json!(w));
            }
        }
        out.push(Value::Object(o));
    }
    Ok(Value::Array(out))
}

/// schedule.config の設備の数（「、」「,」「，」・空白で区切り、「:」の前が設備。同じ設備は 1 つ）
fn schedule_equips(eff: &Value) -> R<usize> {
    // 段が表でない（版 3.112.0 の作った後の採点の割れ 1）: 設備の数は 0（データ元の並びは答える。段の壊れは束の settingsBroken）
    let Ok(raw) = dict_or_empty(eff.get("schedule")) else { return Ok(0) };
    if truthy(raw.get("hot")) && !raw.get("hot").is_some_and(Value::is_object) {
        return Err(Py("schedule.hot が表でない（Python は落ちる）"));
    }
    let v = match raw.get("equipments") {
        Some(v) if present(Some(v)) => v.clone(),
        _ => t(&["sourcesList", "schedule", "equipments"]).clone(),
    };
    let text = match &v {
        Value::Array(a) => {
            let mut parts = vec![];
            for x in a {
                if x.is_array() || x.is_object() {
                    return Err(Py("設備の並びに表・並び"));
                }
                parts.push(py_str(x));
            }
            parts.join(",")
        }
        Value::Object(_) => return Err(Py("設備が表")),
        x if !truthy(Some(x)) => String::new(),
        x => py_str(x),
    };
    let mut codes: Vec<String> = vec![];
    for w in text.split(|c: char| matches!(c, ',' | '、' | '，') || pyfmt::is_space(c)).filter(|w| !w.is_empty()) {
        let code = w.split(':').next().unwrap_or("").to_string();
        if !code.is_empty() && !codes.contains(&code) {
            codes.push(code);
        }
    }
    Ok(codes.len())
}

impl Inputs {
    /// GET /api/sources のマスタと設定から決まる部分（前の版の sources の sources_list）。Python と同じに組めなければ Err
    pub fn sources_parts(&self) -> R<SourcesParts> {
        for name in ["path_settings", "data_sources", "work_log_files"] {
            self.check(name)?;
        }
        let ps_rows = self.rows("path_settings")?;
        let ds_rows = self.rows("data_sources")?;
        let wl_rows = self.rows("work_log_files")?;
        let mut changed: Vec<String> = vec![];
        for r in &ps_rows {
            if !pyfmt::strip(&pstr(r.get("値"))?).is_empty() {
                changed.push(pstr(r.get("項目"))?);
            }
        }
        let mut shown = 0;
        for r in &wl_rows {
            let v = if truthy(r.get("表示")) { pstr(r.get("表示"))? } else { "有".into() };
            if v != "無" {
                shown += 1;
            }
        }
        let items_ps = effective_items(&self.settings, &ps_rows)?;
        let engine_rust = engine_of(&self.settings) == "rust";
        let mut items = sources_full(&self.eff, &ds_rows)?;
        for x in items.iter_mut() {
            let key = x["key"].as_str().unwrap_or("").to_string();
            let mut row = None;
            for r in &ds_rows {
                if pstr(r.get("キー"))? == key {
                    row = r.as_object();
                    break;
                }
            }
            let dr = read_params(&self.eff, &key, &Map::new())?;
            let mut defaults = Map::new();
            defaults.insert("place".into(), x.get("placeDefault").cloned().unwrap_or(json!("")));
            defaults.insert("refresh".into(), dr["refresh_seconds"].clone());
            defaults.insert("stale".into(), dr["stale_hours"].clone());
            let conn = conn_of(x, row, &items_ps, &defaults)?;
            x.insert("conn".into(), conn);
            if key == "lot" {
                x.insert("placeChanged".into(), json!(changed.iter().any(|c| c == "lot_list.source" || c == "lot_list.table")));
                x.insert("shellLists".into(), json!(engine_rust));
            }
            if x.get("kind").and_then(Value::as_str) == Some("folder") {
                x.insert("equipCount".into(), json!(shown));
            }
        }
        let others: Vec<Value> = items_ps.iter().filter(|i| !truthy(i.get("page"))).cloned().collect();
        let dr = read_params(&self.eff, "+", &Map::new())?;
        let mut defaults = Map::new();
        defaults.insert("refresh".into(), dr["refresh_seconds"].clone());
        defaults.insert("stale".into(), dr["stale_hours"].clone());
        let plus = json!({"key": "+", "kind": "file"});
        let new_conn = conn_of(plus.as_object().unwrap(), None, &items_ps, &defaults)?;
        Ok(SourcesParts { items, others, new_conn, schedule_equips: schedule_equips(&self.eff)? })
    }
}

impl Builder {
    /// 名乗り（identity.current と terminal_key）。PC 名は設定の「この端末の名前」があればそれ。版 3.112.0: identity の段が表でなくても
    /// 名乗りは組む（端末の名前を使わず OS の名前。理由は problems。前は束全部を組まなかった）
    pub fn who(settings: &Value) -> R<Value> {
        Ok(Self::who_of(settings).0)
    }

    fn who_of(settings: &Value) -> (Value, bool) {
        let (over, bad) = match settings.get("identity") {
            Some(Value::Object(o)) => match o.get("pc_name") {
                x if !truthy(x) => (String::new(), false),
                Some(x) => (s(Some(x)).unwrap_or_default(), false),
                None => (String::new(), false),
            },
            x if !truthy(x) => (String::new(), false),
            _ => (String::new(), true),
        };
        let login = login_id();
        let (pc, source) = pc_name(&over);
        (json!({"login": login, "pc": pc, "pcSource": source, "key": terminal_key(&login, &pc)}), bad)
    }

    /// 作業場所（この PC の ui_state.json・lotdsp_api_map.json の置き場）とプログラムの置き場
    pub fn env(&self) -> &Env {
        &self.env
    }

    /// GET /api/config（前の版の system の config）→ (状態, 答え)。版 3.113.0 から窓はどの形も答える（採点の指摘 4。前は LotDsp の学びの
    /// 形・待つ秒の読めない字などで Err にして中身へ回した）: lotdsp_import が表でなければ Python の StageBroken と同じ理由つきの 503、
    /// api・direct の段が表でない・秒が読めない・request_fields が表でない・extra_args が並びでない形は既定で読む（Python も同じに直した。
    /// 事例は tests/fixtures/rowshape_cases.json の config）。学びの覚えは lotdsp::KeyMap の 1 か所で読む（/api/lotdsp/status と同じ答え）
    pub fn config(&self) -> R<(u16, Value)> {
        let inp = self.inputs()?;
        let _ = inp.check("path_settings");
        let (eff, _) =
            effective(&inp.settings, &inp.rows("path_settings").unwrap_or_default(), &["pathItems", "configItems"], &inp.config_name);
        let li = match eff.get("lotdsp_import") {
            None => Map::new(),
            x if !truthy(x) => Map::new(),
            Some(Value::Object(o)) => o.clone(),
            Some(v) => {
                // path_settings.StageBroken（版 3.112.0 の作った後の採点の割れ 3）と同じ言葉
                let kind = match v {
                    Value::String(_) if crate::held::is_held(v) => "数",
                    Value::String(_) => "字",
                    Value::Array(_) => "並び",
                    _ => "数",
                };
                let why = format!(
                    "配った設定の「lotdsp_import」が表でない（{kind}）ので組めません。「lotdsp_import」を {{ … }} の形に直してください"
                );
                return Ok((
                    503,
                    json!({"error": format!("設定を組めません: {why}。ファイルを直すと、この画面も読めるようになります。"), "kind": "settings",
                           "broken": ["lotdsp_import"]}),
                ));
            }
        };
        let sub = |k: &str| -> Map<String, Value> { li.get(k).and_then(Value::as_object).cloned().unwrap_or_default() };
        let (a, d) = (sub("api"), sub("direct"));
        // str(li.get("url") or "").strip()（偽の値〈0・false・[]・{}〉は空。版 3.113.0 の作った後の採点の割れ 5: 前は「0」「False」と読み LotDsp を有効と答えた）
        let url = if truthy(li.get("url")) { s(li.get("url"))? } else { String::new() };
        let flag = |m: &Map<String, Value>, k: &str| m.get(k).map(|v| truthy(Some(v))).unwrap_or(true);
        let api_on = flag(&a, "enabled") && (!url.is_empty() || truthy(a.get("search_url")));
        let direct_on = flag(&d, "enabled") && !url.is_empty();
        // 心拍・表示の初期設定の段（版 3.112.0）: 表でない（null・字）なら空の段として読む（Python の s.get(k, {}).get は落ちる。
        // 事例の表 appsettings_cases.json の「心拍の段が null」）
        let section = |k: &str| -> Map<String, Value> { eff.get(k).and_then(Value::as_object).cloned().unwrap_or_default() };
        let (beat, ui) = (section("presence"), section("ui_defaults"));
        let max_rows = config_num("max_rows", ui.get("max_rows"));
        let interval = config_num("heartbeat_interval_seconds", beat.get("heartbeat_interval_seconds"));
        let km = crate::lotdsp::KeyMap::load(&self.env.local.join("lotdsp_api_map.json")).status(api_on);
        let brand = read_json(&self.env.program.join("app").join("brand.json")).ok_or(Py("brand.json が読めない"))?;
        Ok((
            200,
            json!({"lotdsp_url": li.get("url").cloned().unwrap_or(json!("")), "lotdsp_direct": direct_on,
                  "lotdsp_login_window": direct_on && flag(&d, "login_window"), "lotdsp_api": km,
                  "default_unwind": t(&["defaultUnwind"]), "defaults": eff.get("ui_defaults").filter(|v| v.is_object()).cloned().unwrap_or(json!({})),
                  "max_rows": max_rows, "heartbeat_interval_seconds": interval,
                  "app": {"name": brand["name"], "subtitle": brand["subtitle"]}}),
        ))
    }

    /// 束（Python の GET /api/lotlist/settings と同じ形。版 3.112.0 から答えに settingsBroken〈配った設定の段の壊れ〉も）。
    /// Err は置き場が決まらない形だけ（窓は Python に尋ねない）
    pub fn build(&self) -> R<Value> {
        let r = self.build_inner();
        *self.last_skip.lock().unwrap() = r.as_ref().err().map(|e| e.why);
        r
    }

    /// 配った設定のファイル（app_env.config_path を問い合わせのたびに: TRANSFER_APP_CONFIG か config/appsettings.json。無ければ見本。
    /// 基の置き場は create_app の BASE_DIR〈中身を解いた道〉）。GET /api/settings の config_file（版 3.89.0）
    pub fn config_file(&self) -> String {
        let base = resolved(&self.env.program);
        // str(Path(字)) は字のまま（相対の道も）。有るかは Python の今のフォルダ＝中身のフォルダから見る
        let (text, at) = match std::env::var_os("TRANSFER_APP_CONFIG") {
            Some(v) => (PathBuf::from(&v), base.join(&v)),
            None => {
                let p = base.join("config").join("appsettings.json");
                (p.clone(), p)
            }
        };
        let p = if at.exists() { text } else { base.join("config").join("appsettings.example.json") };
        py_path(&p.to_string_lossy())
    }

    /// LotDsp の道の材料（版 3.98.0。src/lotdsp.rs）: (配った lotdsp_import, 参照先を重ねた lotdsp_import, 設備マスタの行)。
    /// 読めなければ Err の字（「設定の束」「参照先」「設備マスタ」。道は 503 kind settings で断る。Python の routes/lots._inputs と同じ順・同じ字。
    /// 作った後の採点の割れ 4: 前は黙って空の設備マスタ・配った設定に戻り、誤った理由で断った）
    pub fn lotdsp_inputs(&self) -> Result<(Value, Value, Vec<Value>), &'static str> {
        let inp = self.inputs().map_err(|_| "設定の束")?;
        // 版 3.109.0（H3）: 大きな整数のファイルも読む（前は split_file で 503「参照先」「設備マスタ」。Python は答えた）
        let rows = inp.rows("path_settings").map_err(|_| "参照先")?;
        let equipment = inp.rows("equipment_master").map_err(|_| "設備マスタ")?;
        let (eff, _) = effective(&inp.settings, &rows, &["pathItems", "configItems"], &inp.config_name);
        let app = inp.settings.get("lotdsp_import").cloned().unwrap_or(Value::Null);
        let eff_li = eff.get("lotdsp_import").cloned().unwrap_or(Value::Null);
        Ok((app, eff_li, equipment))
    }

    /// 置き場の材料（版 3.110.0。作った後の採点の割れ 1・2）: 配った設定の寛い読みから名乗りと置き場を組み、引っ越しの印をたどる。
    /// 束の材料（厳しい読み）の失敗と切り離す（配った設定に NaN・Infinity・i64 を超える整数があっても置き場は決まる）。
    /// この PC の覚え（master_share.json）を読む所から、印をたどって覚えを書き終えるまでを moved_checked の錠の中の 1 本にする。
    /// 前は覚えを読んでから錠を取り、錠は印をたどる前に外したので、同じ瞬間に束を組んだほかの糸（更新の係・warm・最初の画面）が
    /// たどり終える前の古い覚えを読み、「見たばかり」でたどらずに前の置き場を使った（起動の初期値・種まきが古い共有へ書いた。300 回中 122 回）
    fn place_of(&self, settings: &Value, problems: &mut Vec<Value>) -> (Value, Store) {
        let (who, bad) = Self::who_of(settings);
        if bad {
            problems.push(self.problem(
                "identity",
                format!("表でない（{}）ので、この端末の名前を使わずに名乗りました", kind_name(&settings["identity"])),
            ));
        }
        let mut last = self.moved_checked.lock().unwrap_or_else(|e| e.into_inner());
        let mut store = self.store(settings, problems);
        if !last.is_some_and(|l| l.elapsed().as_secs_f64() < store.refresh) {
            *last = Some(Instant::now());
            if let Some(moved) = self.follow_moved(&store, &who) {
                store.share = Some(moved);
            }
        }
        (who, store)
    }

    /// 置き場の材料の place（Lot::store_for・access::Place が読む形）
    fn place_json(&self, st: &Store) -> Value {
        let base = py_path(&self.env.base.to_string_lossy());
        // 同梱の最初の中身は master_store.DEFAULTS_DIR（Path(__file__).resolve() から決まる。道を解いた形）
        let program = py_path(&resolved(&self.env.program).to_string_lossy());
        let local = py_path(&self.env.local.to_string_lossy());
        let cache = join(&local, "master_cache");
        let presence = match &st.share {
            Some(sh) => join(sh, t(&["store", "presenceSubdir"]).as_str().unwrap_or("presence_tpa")),
            None => join(&local, "presence"),
        };
        json!({"shareDir": st.share.clone().unwrap_or_default(), "shared": st.shared, "data": join(&base, "data"),
               "defaults": join(&join(&program, "app"), "master_defaults"), "cache": cache, "presence": presence,
               "lockTtl": st.lock_ttl, "refreshSeconds": st.refresh})
    }

    /// 置き場が決まらない理由（版 3.112.0）: 配った設定が読めず、この PC の覚え（master_share.json）も無いときだけ。置き場の段が壊れていても、
    /// 読めれば置き場は決まる（焼いた既定と problems）
    fn place_unknown(&self, bad: &Option<String>) -> Option<String> {
        let why = bad.as_ref()?;
        (!self.remembered())
            .then(|| format!("配った設定（{}）が{why}。この PC の覚えた置き場も無いので、マスタの置き場が決まりません", self.config_name()))
    }

    /// 起動の初期値の材料（版 3.110.0。Lot::run_seeds）: (名乗り, 置き場)。束を組めない配った設定でも、置き場の段と名乗りが読めれば返す
    pub fn place_inputs(&self) -> R<(Value, Value)> {
        let (settings, bad) = self.read_settings();
        // 配った設定が読めないときは当てない（この PC の覚えだけで決めた置き場に、全員の最初の版を置かない）
        if bad.is_some() {
            return Err(Py("置き場の段が読めない"));
        }
        let (who, st) = self.place_of(&settings, &mut vec![]);
        Ok((who, self.place_json(&st)))
    }

    /// 束・画面・/api/config が使う材料（配った設定・参照先を重ねた設定・名乗り・マスタの置き場）。版 3.112.0: 配った設定が窓の読めない字
    /// （NaN・Infinity・大きな整数）でも、段が表でなくても組む（理由は problems。事例の表 tests/fixtures/appsettings_cases.json）。
    /// Err は置き場が決まらない形（配った設定が読めず、この PC の覚えも無い）だけ。窓は束を Python に尋ねない
    pub fn inputs(&self) -> R<Inputs> {
        let (settings, bad) = self.read_settings();
        let mut problems = vec![];
        // 引っ越しの印をたどる係は窓の 1 つ（Python は窓が名乗るとたどらない）。置き場の段と名乗りから先にたどる（起動の初期値も同じ材料）
        let (who, st) = self.place_of(&settings, &mut problems);
        if let Some(why) = self.place_unknown(&bad) {
            *self.last_skip.lock().unwrap() = Some("置き場が決まらない");
            return Err(Py("置き場が決まらない（配った設定が読めず、この PC の覚えも無い）").why_text(why));
        }
        let place = self.place_json(&st);
        let p = Place::from_json(&place);
        // 置き場の書く係（種をまく係）を作って覚えさせ（版 3.105.0）、どの問い合わせでも読むマスタ（参照先・門番の権限 2 つ）の種をまく
        // （Python はどの道でも参照先〈effective_settings〉を、門番のある道は権限を読み、共有にまだ無ければ最初の版を置く）
        let _ = crate::master_store::shared_store(&json!({"who": who, "place": place}));
        for n in EVERY_READ {
            p.seed(n);
        }
        let mut inp = Inputs { settings, eff: Value::Null, who, place, p, problems, config_bad: bad, config_name: self.config_name() };
        // 参照先が読めなくても配った設定で動く（effective_settings と同じ）
        let (eff, more) = effective(&inp.settings, &inp.rows("path_settings").unwrap_or_default(), &["pathItems"], &inp.config_name);
        inp.eff = eff;
        inp.problems.extend(more);
        Ok(inp)
    }

    fn build_inner(&self) -> R<Value> {
        let inp = self.inputs()?;
        let (settings, eff, who, place) = (&inp.settings, &inp.eff, inp.who.clone(), inp.place.clone());
        let mut problems = inp.problems.clone();
        let engine = engine_of(settings);
        // 版 3.112.0: 表でなければ既定の rust（前は束全部を組まなかった。Python の lot_engine は落ちて起動できない）
        if let Some(x) = settings.get("desktop").filter(|x| truthy(Some(x)) && !x.is_object()) {
            problems.push(self.problem("desktop", format!("表でない（{}）ので、一覧の係は既定の rust", kind_name(x))));
        }
        // 節ごとに組む（版 3.102.0）。組めない節は値を null にし、理由（どのファイル・どの行）を broken に書く。黙って空や既定に替えない
        let mut broken = Map::new();
        // 配った設定が読めない（版 3.112.0）: 配った設定を使う節（品質・データ元・作業実績）は組まない（空の設定で組むと「元が無い」と
        // 誤って答える）。マスタだけで組む節（設備・勤務体系・変換表）は組む
        // 配った設定の段が表でない（字・並び・数）節も組まない（Python の `.get` も落ちる形。理由は段の名前）
        let config_stage = |name: &str| -> Option<Value> {
            let file = &inp.config_name;
            let stage = match name {
                "lot_list" => "lot_list",
                "work" => "work_log",
                "sources" => "sources",
                _ => return None,
            };
            if let Some(why) = &inp.config_bad {
                return Some(
                    json!({"why": format!("配った設定（{file}）が{why}。設定ファイルを直すと読めます"), "file": file, "stage": ""}),
                );
            }
            let v = eff.get(stage).filter(|v| truthy(Some(v)) && !v.is_object())?;
            Some(
                json!({"why": format!("配った設定（{file}）の「{stage}」が表でない（{}）ので組めません。「{stage}」を {{ … }} の形に直してください",
                                       kind_name(v)), "file": file, "stage": stage}),
            )
        };
        let mut section = |name: &str, f: &dyn Fn() -> R<Value>| -> Value {
            if let Some(w) = config_stage(name) {
                broken.insert(name.into(), w);
                return Value::Null;
            }
            let why = section_broken(&inp, name);
            let warn = why.as_ref().is_some_and(|w| w["warn"] == true);
            if let Some(w) = why {
                broken.insert(name.into(), w);
                if !warn {
                    return Value::Null;
                }
            }
            // 表でない行だけ（警告）なら、節は読める行で組む（版 3.102.0 の作った後の採点の割れ 2）
            match f() {
                Ok(v) => v,
                Err(e) => {
                    broken.insert(name.into(), window_why(&inp, name, &e));
                    Value::Null
                }
            }
        };
        let rows = |name: &str| inp.rows(name);
        let ll = section("lot_list", &|| Ok(Value::Object(dict_or_empty(eff.get("lot_list"))?)));
        let get = |k: &str, d: Value| if ll.is_null() { Value::Null } else { ll.get(k).cloned().unwrap_or(d) };
        let wl_rows = || rows("work_log_files");
        let work = section("work", &|| {
            let wl_rows = wl_rows()?;
            // 作業実績の決まり（work_log.params）
            let mut wl = t(&["workDefaults"]).as_object().cloned().unwrap_or_default();
            for (k, v) in dict_or_empty(eff.get("work_log"))? {
                if present(Some(&v)) {
                    wl.insert(k, v);
                }
            }
            let folder = match wl.get("folder") {
                x if !truthy(x) => String::new(),
                x => unquote(&s(x)?),
            };
            wl.insert("folder".into(), json!(folder));
            // 古さの警告の時間・確かめる間隔（版 3.106.0。work_log.params）: num_setting で読み、読めなければ既定で続けて settingsWarn で知らせる
            let mut warn: Vec<Value> = vec![];
            for k in ["stale_hours", "refresh_seconds"] {
                let d = t(&["workDefaults", k]);
                let v = wl.get(k).cloned().unwrap_or(Value::Null);
                let (got, ok) = num_setting(&v, d)?;
                if !ok {
                    let (f, label, _) = num_label(k);
                    warn.push(json!({"field": f, "label": label, "text": num_warn(k, &v, d)}));
                }
                wl.insert(k.into(), got);
            }
            Ok(json!({"folder": wl["folder"], "pattern": wl["pattern"], "table": wl["table"], "refresh_seconds": wl["refresh_seconds"],
                      "stale_hours": wl["stale_hours"], "page_size": wl["page_size"], "settingsWarn": warn,
                      "rows": wl_rows.iter().map(|r| Value::Object(["キー", "設備名", "ファイル名", "ファイルID", "表示", "表", "並び"].iter()
                          .map(|k| (k.to_string(), r.get(*k).cloned().unwrap_or(Value::Null))).collect())).collect::<Vec<_>>(),
                      "canEditShifts": null}))
        });
        let dash = section("dash", &|| {
            // 設備の名前（作業実績の設備 → 設備マスタ）
            let wl_rows = wl_rows()?;
            let eq_rows = rows("equipment_master")?;
            let mut names: Vec<String> = vec![];
            for r in work_ordered(&wl_rows)?.into_iter().chain(eq_rows.iter()) {
                let n = name_of(r, "設備名")?;
                if !pyfmt::strip(&n).is_empty() && !names.contains(&n) {
                    names.push(n);
                }
            }
            let groups = group_views(&rows("equipment_groups")?)?;
            Ok(json!({"equipNames": names, "equipGroups": groups, "now": self.env.now}))
        });
        let srcs = section("sources", &|| Ok(json!(sources(eff, &rows("data_sources")?)?)));
        let conversions = section("conversions", &|| {
            let tables = conv_tables(&rows("conversions")?)?;
            let conv_rev = format!("rs:{}", &sha1_hex(tables.to_string().as_bytes())[..16]);
            Ok(json!({"rev": conv_rev, "tables": tables}))
        });
        let conversions = if conversions.is_null() { json!({"rev": null, "tables": {}}) } else { conversions };
        let shifts = section("shifts", &|| Ok(json!(rows("shift_patterns")?)));
        let lists = json!({"hidden": null, "dash": dash, "sources": srcs, "work": work, "shifts": shifts});
        // 品質の写しの間隔・古さ（lot_list_params。版 3.106.0 から num_setting で読む）
        let num_get = |k: &str, d: Value| -> R<Value> {
            if ll.is_null() {
                Ok(Value::Null)
            } else {
                Ok(num_setting(&get(k, d.clone()), &d)?.0)
            }
        };
        let (refresh, stale) = (num_get("refresh_seconds", json!(60))?, num_get("stale_hours", json!(36))?);
        let mut out = json!({"source": get("source", json!("")), "refresh_seconds": refresh,
                  "stale_hours": stale, "table": get("table", json!("")), "page_size": get("page_size", json!(500)),
                  "engine": engine, "conversions": conversions, "lists": lists,
                  "access": {"who": who, "place": place},
                  "calculation": settings.get("calculation").cloned().unwrap_or(json!({})),
                  "uiProfileKeys": t(&["uiProfileKeys"]), "broken": broken});
        // 配った設定の段の壊れ（版 3.112.0）。答えにだけ載せる（共有には書かない。前の版の窓・Python は知らない鍵を読まない）
        if !problems.is_empty() {
            out["settingsBroken"] = json!(problems);
        }
        // 答えは Flask の jsonify と同じ形（NaN・Infinity は null。大きな整数は印の字のまま＝答えでは桁）
        Ok(finite(out))
    }
}

/// 窓がどの問い合わせでも読むマスタ（版 3.105.0。束の材料の参照先と、門番の権限 2 つ）。束の材料を読むときに種をまく。
/// 窓が Python のその道より多く置いてよいのは、これと束の節のマスタ（SECTIONS）だけ（tests/seed_reads_parity.rs が確かめる）
pub const EVERY_READ: [&str; 3] = ["path_settings", "access_permissions", "tab_access"];

/// 束の節（版 3.102.0）と、節が使うマスタ（Python の routes/lotlist.SECTIONS と同じ。tests/fixtures/bundle_cases.json）
pub const SECTIONS: [(&str, &[&str]); 6] = [
    ("lot_list", &["path_settings"]),
    ("sources", &["data_sources", "path_settings"]),
    ("work", &["work_log_files", "path_settings"]),
    ("dash", &["work_log_files", "equipment_master", "equipment_groups"]),
    ("shifts", &["shift_patterns"]),
    ("conversions", &["conversions"]),
];

/// マスタの行の形をそろえる（MasterRepository の読み方: 前の名前の列を今の名前へ・版の無い行は 1。表でない行は None）
fn norm_row(name: &str, r: &Value) -> Option<Value> {
    let mut o = r.as_object()?.clone();
    if let Some(renamed) = t(&["renamed", name]).as_object() {
        for (old, new) in renamed {
            if let Some(v) = o.remove(old) {
                o.entry(new.as_str().unwrap_or("").to_string()).or_insert(v);
            }
        }
    }
    o.entry("rev").or_insert(json!(1));
    Some(Value::Object(o))
}

/// 窓が節を組めなかった理由（版 3.109.0）。原因は組めない理由を作った所が Py に添えたマスタの行（file・row）で、何行目かは
/// Inputs::row_no が探す（作った後の採点の割れ 1: 前は節のファイルの隔てた行を当て推量で原因と言い、無ければ節の全部のファイルを並べた）。
/// Python も同じ所で落ちる形（python_too）は window にしない（Python に尋ねても組めない）。ほかは window: true（窓だけが組めない形の印。
/// 版 3.112.0 から Lot::settings は Python に尋ねず、その節の道を理由つきで断る。settings_oracle の場面では任せる歩に数える）
fn window_why(inp: &Inputs, name: &str, e: &Py) -> Value {
    let mut out = match (e.file, e.row.as_ref()) {
        (Some(f), Some(row)) => {
            let at = inp.row_no(f, row).map(|n| format!(" の {n} 行目")).unwrap_or_default();
            json!({"why": format!("{f}.json{at}を{}組めません（{}）", if e.python_too { "" } else { "窓が Python と同じに" }, e.why),
                   "file": format!("{f}.json")})
        }
        // 行に結べない理由（配った設定・参照先を重ねた設定）。Python も落ちる形は配った設定の段の形（版 3.112.0: 配った設定のファイルの名前で言う）、
        // ほかは節の材料のファイルの名前で言う（行は言わない）
        _ => {
            let files = SECTIONS.iter().find(|(n, _)| *n == name).map(|(_, f)| *f).unwrap_or(&[]);
            let f = if e.python_too { inp.config_name.clone() } else { files.first().map(|f| format!("{f}.json")).unwrap_or_default() };
            json!({"why": format!("{name} の節を{}組めません（{}）", if e.python_too { "" } else { "窓が Python と同じに" }, e.why), "file": f})
        }
    };
    if !e.python_too {
        out["window"] = json!(true);
    }
    out
}

/// 表でない行の理由の言葉（Python の master_repository.bad_rows_text と同じ）
pub fn bad_rows_text(name: &str, bad: &[usize]) -> String {
    let shown: Vec<String> = bad.iter().take(5).map(|n| n.to_string()).collect();
    format!("{name}.json の {}{} 行目が読めません（表でない行）", shown.join("・"), if bad.len() > 5 { " ほか" } else { "" })
}

/// 節が使うマスタが組めるか → 組めなければ {why, file, seed?, window?}・表でない行だけなら {why, file, warn: true}（Python の section_broken と同じ順で見る）。
/// seed: 共有にまだ無く、窓が置けなかったマスタ（版 3.105.0 から窓も読むときに Place::seed で置く。置けなかった〈錠・書けない〉ときだけ
/// 版 3.112.0 から写しがあれば写しで組み、写しも無いときだけ seed。Lot::settings はその束を覚えない）・
/// window: 窓が Python と同じに読めない字（Python は組めることがある）
fn section_broken(inp: &Inputs, name: &str) -> Option<Value> {
    let files = SECTIONS.iter().find(|(n, _)| *n == name).map(|(_, f)| *f).unwrap_or(&[]);
    // 表でない行だけなら警告（warn。節は読める行で組む）。読めないファイル・窓の読めない字・種まきは組めない（見つけたらすぐ返す）
    let mut warn: Option<Value> = None;
    for f in files {
        let file = format!("{f}.json");
        // 共有にまだ無ければ最初の版を置いてから読む（版 3.105.0）。置けなかった（ほかの PC が錠を持っている・書けない）ときは、
        // この PC の写し（master_cache）があれば写しで組む（Python の _maybe_refresh と同じ。版 3.112.0: 前は束を Python に尋ねた）。
        // 写しも無い（入れたばかりの PC）ときだけ、その節を組まない（seed。覚えずに次の問い合わせでまき直す: Lot::settings）
        if !inp.p.seed(f) && !inp.p.cache.join(&file).is_file() {
            return Some(
                json!({"why": format!("共有の {file} の最初の版をほかの PC が置いている途中か、共有に書けません（共有の錠）。少し待つと読めます"),
                               "file": file, "seed": true}),
            );
        }
        if let Some(why) = inp.p.unreadable(f) {
            return Some(json!({"why": why, "file": file}));
        }
        match inp.p.rows_all(f) {
            Err(e) => return Some(json!({"why": format!("{file}: {e}"), "file": file, "window": true})),
            Ok(rows) => {
                let bad: Vec<usize> = rows.iter().enumerate().filter(|(_, r)| !r.is_object()).map(|(i, _)| i + 1).collect();
                if !bad.is_empty() && warn.is_none() {
                    warn =
                        Some(json!({"why": format!("{}。その行を飛ばして読みました", bad_rows_text(f, &bad)), "file": file, "warn": true}));
                }
            }
        }
    }
    warn
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 版 3.122.0: 品質（lot）・スケジュール（sch）もグループに入り、品質も「並び」で並ぶ（実績だけ決まった置き場）。結合した表は元のグループに並ぶ
    #[test]
    fn quality_data_moves_like_other_sources() {
        let keys = |v: &[Map<String, Value>]| v.iter().map(|d| d["key"].as_str().unwrap_or("").to_string()).collect::<Vec<_>>();
        let group = |v: &[Map<String, Value>], k: &str| {
            v.iter().find(|d| d["key"] == k).map(|d| d["group"].as_str().unwrap_or("").to_string()).unwrap()
        };
        // 並べていない品質は前と同じくいちばん頭（組み込みの行の id に負けない）、実績はその後ろ
        let rows = vec![
            json!({"キー": "wip", "id": 1, "並び": ""}),
            json!({"キー": "lot", "id": 5, "並び": "", "グループ": ""}),
            json!({"キー": "s1", "id": 7, "表示名": "品質＋条件", "元": "lot", "並び": "40", "結合": "[]"}),
        ];
        let v = sources_full(&json!({}), &rows).unwrap();
        assert_eq!(keys(&v)[..3], ["lot", "work", "wip"]);
        // 品質を「工程」の 2 つ目へ（並び 30）・スケジュールも「工程」へ: 実績はグループなしの頭、結合した表は元（品質）のグループに並ぶ
        let rows = vec![
            json!({"キー": "wip", "id": 1, "並び": "10"}),
            json!({"キー": "s2", "id": 2, "表示名": "スラブ", "場所": "x.sqlite3", "役割": "マスタ", "グループ": "工程", "並び": "20"}),
            json!({"キー": "lot", "id": 5, "並び": "30", "グループ": "工程"}),
            json!({"キー": "sch", "id": 6, "並び": "35", "グループ": "工程"}),
            json!({"キー": "s1", "id": 7, "表示名": "品質＋条件", "元": "lot", "並び": "40", "グループ": "台帳", "結合": "[]"}),
        ];
        let v = sources_full(&json!({}), &rows).unwrap();
        assert_eq!(keys(&v), ["work", "wip", "s2", "lot", "sch", "s1"]);
        assert_eq!([group(&v, "lot"), group(&v, "sch"), group(&v, "s1"), group(&v, "work")], ["工程", "工程", "工程", ""]);
        // 実績の行にグループが書いてあっても入れない
        let v = sources_full(&json!({}), &[json!({"キー": "work", "id": 3, "グループ": "工程"})]).unwrap();
        assert_eq!(group(&v, "work"), "");
    }

    /// 版 3.128.0（改良依頼 8。決め方: ui-proposals/2026-11-qualitytab の C）: 品質データ（lot）は既定でグループ「品質」に入る。
    /// 行のグループが空（前の版の行・行が無い）なら既定、「-」はグループから出した印、ほかのグループの名前はそのまま。
    /// グループ「品質」をすでに作っていた人は、その頭に品質データが入る（並べていない品質はいちばん頭）
    #[test]
    fn quality_data_starts_in_the_quality_group() {
        let keys = |v: &[Map<String, Value>]| v.iter().map(|d| d["key"].as_str().unwrap_or("").to_string()).collect::<Vec<_>>();
        let of = |v: &[Map<String, Value>], k: &str, f: &str| {
            v.iter().find(|d| d["key"] == k).map(|d| d[f].as_str().unwrap_or("").to_string()).unwrap()
        };
        // 行が無い・前の版の行（グループが空）: 既定のグループ「品質」・名前「品質データ」・groupSet は空のまま（行は書き換えない）
        for rows in [vec![], vec![json!({"キー": "lot", "id": 5, "並び": "", "グループ": ""})]] {
            let v = sources_full(&json!({}), &rows).unwrap();
            assert_eq!(
                (of(&v, "lot", "group"), of(&v, "lot", "name"), of(&v, "lot", "groupSet")),
                ("品質".into(), "品質データ".into(), String::new())
            );
            assert_eq!(of(&v, "lot", "groupDefault"), "品質");
            assert_eq!(keys(&v)[..2], ["lot", "work"]);
        }
        // 前の版で名前を変えた人の名前はそのまま
        let v = sources_full(&json!({}), &[json!({"キー": "lot", "id": 5, "表示名": "異常ロット"})]).unwrap();
        assert_eq!((of(&v, "lot", "name"), of(&v, "lot", "group")), ("異常ロット".into(), "品質".into()));
        // グループから出した（「-」）: グループなし・頭
        let v = sources_full(&json!({}), &[json!({"キー": "lot", "id": 5, "グループ": "-"})]).unwrap();
        assert_eq!((of(&v, "lot", "group"), keys(&v)[0].clone()), (String::new(), "lot".to_string()));
        // 前の版でほかのグループに入れていた: そのまま
        let v = sources_full(&json!({}), &[json!({"キー": "lot", "id": 5, "並び": "30", "グループ": "工程"})]).unwrap();
        assert_eq!(of(&v, "lot", "group"), "工程");
        // 同じ名前のグループ「品質」がすでにある: 品質データがその頭（並べていない品質はいちばん頭）。結合した表も元に付いて「品質」
        let rows = vec![
            json!({"キー": "s3", "id": 8, "表示名": "クレーム台帳", "場所": "c.sqlite3", "役割": "品質", "グループ": "品質", "並び": "10"}),
            json!({"キー": "s4", "id": 9, "表示名": "検査成績", "場所": "k.sqlite3", "役割": "品質", "グループ": "品質", "並び": "11"}),
            json!({"キー": "s1", "id": 7, "表示名": "品質＋条件", "元": "lot", "並び": "40", "結合": "[]"}),
        ];
        let v = sources_full(&json!({}), &rows).unwrap();
        let in_q: Vec<String> = v.iter().filter(|d| d["group"] == "品質").map(|d| d["key"].as_str().unwrap_or("").to_string()).collect();
        assert_eq!(in_q, ["lot", "s3", "s4", "s1"]);
        // 実績・仕掛は既定のグループを持たない
        assert_eq!((of(&v, "work", "group"), of(&v, "wip", "group")), (String::new(), String::new()));
    }

    #[test]
    fn python_engines_are_retired() {
        // 段 ④（版 3.118.0。採点の first_fixes 5）: 一覧の係はいつも rust（"python" が残っていても）。残った設定は記録の 1 行に出す
        for s in [json!({"desktop": {"lotlist_engine": "python"}}), json!({"desktop": "x"}), json!({})] {
            assert_eq!(engine_of(&s), json!("rust"), "{s}");
        }
        let s = json!({"desktop": {"lotlist_engine": " Python "}, "schedule": {"fetch_engine": "python"}});
        assert_eq!(retired_settings(&s), [r#"desktop.lotlist_engine=" Python ""#, r#"schedule.fetch_engine="python""#]);
        let quiet = json!({"desktop": {"lotlist_engine": "RUST"}, "schedule": {"fetch_engine": "window"}});
        assert!(retired_settings(&quiet).is_empty() && retired_settings(&json!({"schedule": {"fetch_engine": null}})).is_empty());
    }

    /// 数の設定の読み方（版 3.106.0）: program/tests/fixtures/num_setting_cases.json（Python は 前の版の試験 test_num_setting）を、束の num_setting・
    /// num_warn と一覧の lists::num（写しの係へ渡す数）が同じに読むか
    #[test]
    fn num_setting_like_the_table() {
        let table: Value = serde_json::from_str(include_str!("../../program/tests/fixtures/num_setting_cases.json")).unwrap();
        let mut bad = vec![];
        for c in table["cases"].as_array().unwrap() {
            let (v, d) = (&c["value"], &c["default"]);
            let (got, ok) = num_setting(v, d).unwrap();
            let w = if ok { String::new() } else { num_warn(c["key"].as_str().unwrap(), v, d) };
            if (got.clone(), ok, w.as_str()) != (c["want"].clone(), c["ok"].as_bool().unwrap(), c["warn"].as_str().unwrap()) {
                bad.push(format!("{}: 窓 {got} {ok} {w}", c["name"]));
            }
            if let Some(n) = c["num"].as_f64() {
                let read = crate::lists::num(&got, d.as_f64().unwrap());
                if read != n {
                    bad.push(format!("{} の lists::num: {read}（表 {n}）", c["name"]));
                }
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
        // 版 3.112.0: 並び・表は既定と知らせ（字は Python の str()〈repr〉。前は束を組まなかった）
        assert_eq!(num_setting(&json!([1]), &json!(36)).unwrap(), (json!(36), false));
        assert_eq!(
            num_warn("stale_hours", &json!([1]), &json!(36)),
            "全員の設定ファイルの古さの警告（時間）の値「[1]」が数ではないので、36 時間で見ています。"
        );
        // 版 3.112.0（採点の指摘 6）: 配った設定を J で読んだ値（NaN・Infinity・1e400・大きな整数・-0・並び・表）と /api/config の数
        for c in table["jcases"].as_array().unwrap() {
            let v = crate::held::parse(c["j"].as_str().unwrap()).unwrap();
            let d = &c["default"];
            let (got, ok) = num_setting(&v, d).unwrap();
            let w = if ok { String::new() } else { num_warn(c["key"].as_str().unwrap(), &v, d) };
            let want = (c["wantRepr"].as_str().unwrap(), c["ok"].as_bool().unwrap(), c["warn"].as_str().unwrap());
            if (crate::held::repr(&got).as_str(), ok, w.as_str()) != want {
                bad.push(format!("{}: 窓 {} {ok} {w}", c["name"], crate::held::repr(&got)));
            }
        }
        for c in table["config"].as_array().unwrap() {
            let v = crate::held::parse(c["j"].as_str().unwrap()).unwrap();
            let got = config_num(c["key"].as_str().unwrap(), Some(&v));
            let ok = match c["want"].as_str() {
                Some(b) => b.strip_prefix("@big:") == crate::held::big_digits(&got),
                None => got == c["want"] && got.is_f64() == c["want"].is_f64(),
            };
            if !ok {
                bad.push(format!("{}: 窓 {got}（表 {}）", c["name"], c["want"]));
            }
        }
        assert!(config_num("max_rows", None) == json!(25) && config_num("heartbeat_interval_seconds", None) == json!(3.0), "無ければ既定");
        assert!(bad.is_empty(), "{}", bad.join("\n"));
        // 言葉は 1 か所の決まり: 接続の段の欄の名前（Python から焼いた connSpecs）と同じ
        for k in ["stale", "refresh"] {
            assert_eq!(t(&["sourcesList", "connSpecs", k, "label"]).as_str(), Some(num_label(k).1), "{k}");
        }
    }

    #[test]
    fn sha1_matches_known_digests() {
        assert_eq!(sha1_hex(b""), "da39a3ee5e6b4b0d3255bfef95601890afd80709");
        assert_eq!(sha1_hex(b"abc"), "a9993e364706816aba3e25717850c26c9cd0d89d");
        assert_eq!(sha1_hex("PC 1@山田".as_bytes()).len(), 40);
        let long = vec![b'a'; 1000];
        assert_eq!(sha1_hex(&long), "291e9a6c66994949b57ba5e650361e98fc36b1ba");
    }

    #[test]
    fn terminal_keys_are_like_python() {
        assert_eq!(terminal_key("yamada", "PC01"), "PC01@yamada");
        // 名乗れないときの「?」もファイル名に使えない字なので「_」にして sha1 を足す（Python の presence.terminal_key の答え）
        assert_eq!(terminal_key("", ""), "_@_-06d90d");
        assert_eq!(terminal_key("a b", "C:1"), "C_1@a_b-b5ea73");
    }

    #[test]
    fn paths_are_like_pathlib() {
        if cfg!(windows) {
            assert_eq!(py_path("C:/a//b/"), "C:\\a\\b");
            assert_eq!(py_path("\\\\srv\\share\\x\\"), "\\\\srv\\share\\x");
        } else {
            assert_eq!(py_path("/a//b/./c/"), "/a/b/c");
            assert_eq!(py_path("//a/b"), "//a/b");
            assert_eq!(py_path("///a"), "/a");
            assert_eq!(py_path(""), ".");
        }
    }
}

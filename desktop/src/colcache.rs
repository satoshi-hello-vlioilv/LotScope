//! 作業実績の列の写し（版 3.152.0）。ダッシュボードは、パネルごとに別の問い合わせが同時に走り、どれも同じ設備ファイルを最初から最後まで読み直していた
//! （作業実績 1 台 6 万行・12 台で、先絞りの述語の評価が走査の約 9 割）。このファイルは、読んだ列を窓のメモリに置き、同じ設備ファイルの別のパネル・
//! スライサーで期間や設備を替えた別の問いが、ファイルを読まずに同じ列を使えるようにする。
//!
//! 作り:
//! - **列ごとの写し**: (設備ファイル, 表) ごとの入れ物に、列の名前 → `Arc<Col>`。`Col` は 16 バイトのセル（空・整数・小数・字と塊の置き場）と字の置き場（アリーナ）。
//!   パネルは使う列だけを引き、足りない列だけを 1 回の走査（`ORDER BY rowid`）で足す。列ごとに持つので、別の列を使うパネルは同じ列を分け合える
//!   （作業開始の列は全パネルで 1 つ）。字の辞書は付けない（測ると読みが重くなり、メモリは減らなかった）
//! - **同時に来たときは 1 回だけ読む**（単一飛行）: 入れ物ごとの錠。最初の問いが読み終えるまで、同じファイルを使う別の問いは待って、できた写しを使う
//! - **古い答えを返さない**: 署名（更新時刻・大きさ・SQLite の見出しの書き換えの回数・-wal の時刻と大きさ。全列検索の索引と同じ部品〈search_index.rs〉）が
//!   読む前と後で同じときだけ写しを入れる。署名が変われば入れ物ごと捨てる。写しの係が更新のたびに世代のファイルを置き換える
//!   （key.gN.sqlite3。旧世代は消える）ので、ファイルの無くなった入れ物も捨てる
//! - **メモリの上限と手放し**: 上限（既定 256 MB）を超えたら、使われていない古い列から捨てる。使われなくなって 5 分たてば全部手放す（裏の糸が 1 分おきに見る）
//! - **今の道へ戻す問い**: 使えるのは、検索・フィルタ（SQL の関数）・計算列・明細（drill）を使わない問いで、rowid を持つ本物の表で、行が `min_rows`
//!   （既定 5,000）以上のもの。それ以外・写せなかった（署名が読み中に変わった・字の置き場が 4 GB を超える）ときは、呼ぶ側が今の SQL の道で読む（答えは同じ）
//! - **期間の先絞り**: SQL の先絞り（pivot.rs の `period_prefilter`）と同じ行の集合を Rust で求める（`Col::keep`）。先絞りは近道で、正確な期間の判定はあとの集計がする。
//!   評価関数: tests/colcache.rs が、SQLite の述語と同じ答えになることを値ごとに突き合わせる
//!
//! - **表の大きさの上限**: 頼まれた列だけで上限を超える表（行の数 × 列の数 × 16 バイトの見積もり、読んだあとは実際の大きさ）は写さず、今の道で答える
//!   （1 つの問いで上限を超える常駐を作らない）
//! - **列の名**: SQLite の列の名は大文字・小文字を区別しないので、写しの鍵は小文字にそろえる（同じ列が 2 つの鍵で入って倍のメモリになるのを防ぐ）
//! - **限り**: 署名（更新時刻・大きさ・見出しの回数・-wal）が同じで中身だけ違うファイル（更新時刻を保ったまま同じ大きさで置き換えた複写）は見分けられない。
//!   写しの係は世代のファイルを新しい名で置くので、その道では起きない
//!
//! 設定（環境変数。試験・測りのため）: `TPA_COLCACHE_MIN` 写しを使う最小の行の数（0 で全部写す。メモリの道を試験で通す）、`TPA_COLCACHE_MB` 上限（MB）、
//! `TPA_COLCACHE_IDLE_S` 使われなくなってから手放すまでの秒（既定 300。0 なら使うたびに手放す＝使い回しだけ）、
//! `TPA_COLCACHE_OFF=1` 使わない（今の道だけ）、`TPA_COLCACHE_LOG=1` 列を読むたびに標準エラーへ 1 行

use crate::worksum::Own;
use rusqlite::types::ValueRef;
use rusqlite::Connection;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, Mutex, Once};
use std::time::{Duration, Instant};

/// 写しを使う最小の行の数（これより小さい表は今の道。写す得が小さい）
const MIN_ROWS: usize = 5_000;
/// 常駐の上限
const BUDGET_MB: usize = 256;
/// 使われなくなってから手放すまで（秒）
const IDLE_S: usize = 300;
/// 手放しを見る間隔
const SWEEP_EVERY: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, Debug)]
enum Cell {
    N,
    I(i64),
    F(f64),
    T(u32, u32),
    B(u32, u32),
}

/// 1 列の写し（rowid の順）
#[derive(Default, Debug)]
pub struct Col {
    cells: Vec<Cell>,
    arena: Vec<u8>,
}

/// 先絞りの述語の字の型（pivot.rs の PRE_GLOB と同じ: `dddd[-/.]dd[-/.]dd*`）
fn glob_ok(b: &[u8]) -> bool {
    let d = |k: usize| b[k].is_ascii_digit();
    b.len() >= 10
        && (0..4).all(d)
        && matches!(b[4], b'-' | b'/' | b'.')
        && d(5)
        && d(6)
        && matches!(b[7], b'-' | b'/' | b'.')
        && d(8)
        && d(9)
}

impl Col {
    pub fn len(&self) -> usize {
        self.cells.len()
    }
    pub fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }
    /// 使っているメモリ（バイト）
    pub fn bytes(&self) -> usize {
        self.cells.capacity() * std::mem::size_of::<Cell>() + self.arena.capacity()
    }
    fn push(&mut self, v: ValueRef<'_>) -> Option<()> {
        let cell = match v {
            ValueRef::Null => Cell::N,
            ValueRef::Integer(i) => Cell::I(i),
            ValueRef::Real(f) => Cell::F(f),
            ValueRef::Text(t) | ValueRef::Blob(t) => {
                let at = u32::try_from(self.arena.len()).ok()?;
                let len = u32::try_from(t.len()).ok()?;
                u32::try_from(self.arena.len() + t.len()).ok()?; // 字の置き場が 4 GB を超えたら写さない（今の道へ戻る）
                self.arena.extend_from_slice(t);
                if matches!(v, ValueRef::Text(_)) {
                    Cell::T(at, len)
                } else {
                    Cell::B(at, len)
                }
            }
        };
        self.cells.push(cell);
        Some(())
    }
    /// 値の列から作る（試験用）
    pub fn from_values(values: &[rusqlite::types::Value]) -> Col {
        use rusqlite::types::Value as V;
        let mut c = Col::default();
        for v in values {
            let r = match v {
                V::Null => ValueRef::Null,
                V::Integer(i) => ValueRef::Integer(*i),
                V::Real(f) => ValueRef::Real(*f),
                V::Text(t) => ValueRef::Text(t.as_bytes()),
                V::Blob(b) => ValueRef::Blob(b),
            };
            c.push(r).expect("試験の値が大きすぎる");
        }
        c
    }
    /// i 番目の値（pivot の `Own`。SQL の道の `Own::of_ref` と同じ変換）
    pub fn own(&self, i: usize) -> Own {
        match self.cells[i] {
            Cell::N => Own::None,
            Cell::I(v) => Own::Int(v),
            Cell::F(v) => Own::Float(v),
            Cell::T(o, l) => Own::Text(String::from_utf8_lossy(&self.arena[o as usize..(o + l) as usize]).into_owned()),
            Cell::B(o, l) => Own::Blob(self.arena[o as usize..(o + l) as usize].to_vec()),
        }
    }
    /// 期間の先絞りに残る行か（pivot.rs の `period_prefilter` の述語と同じ: 空・字の型に合わない値は残し、合う値は日付が lo〜hi。
    /// 整数・小数は字にしても型に合わない〈区切りの字が無い〉ので残す。lo・hi は余白つきの範囲〈`pivot::period_bounds`〉）
    pub fn keep(&self, i: usize, lo: &str, hi: &str) -> bool {
        let b: &[u8] = match self.cells[i] {
            Cell::N | Cell::I(_) | Cell::F(_) => return true,
            Cell::T(o, l) | Cell::B(o, l) => &self.arena[o as usize..(o + l) as usize],
        };
        if !glob_ok(b) {
            return true;
        }
        let mut k = [0u8; 10];
        k[..4].copy_from_slice(&b[..4]);
        k[4] = b'-';
        k[5..7].copy_from_slice(&b[5..7]);
        k[7] = b'-';
        k[8..10].copy_from_slice(&b[8..10]);
        k.as_slice() >= lo.as_bytes() && k.as_slice() <= hi.as_bytes()
    }
}

struct Slot {
    col: Arc<Col>,
    last: Instant,
}

#[derive(Default)]
struct Entry {
    sig: String,
    cols: HashMap<String, Slot>,
    last: Option<Instant>,
}

type Key = (PathBuf, String);

static STORE: LazyLock<Mutex<HashMap<Key, Arc<Mutex<Entry>>>>> = LazyLock::new(Default::default);
/// いま持っているメモリ（バイト）
static TOTAL: AtomicUsize = AtomicUsize::new(0);
/// 列を読んだ回数（試験が「同時に来ても 1 回」を見る）
static LOADS: AtomicUsize = AtomicUsize::new(0);
static SWEEPER: Once = Once::new();

fn env_usize(name: &str) -> Option<usize> {
    std::env::var(name).ok().and_then(|v| v.trim().parse().ok())
}

pub fn min_rows() -> usize {
    env_usize("TPA_COLCACHE_MIN").unwrap_or(MIN_ROWS)
}

fn budget() -> usize {
    env_usize("TPA_COLCACHE_MB").unwrap_or(BUDGET_MB) * 1024 * 1024
}

/// 使われなくなってから手放すまで（0 なら、裏の糸の見回りのたびに全部手放す）
pub fn idle() -> Duration {
    Duration::from_secs(env_usize("TPA_COLCACHE_IDLE_S").unwrap_or(IDLE_S) as u64)
}

/// 読んだ直後・署名を見直す前に呼ぶ口（試験が「読んでいる間の書き換え」を起こす。本番では何も入れない）
type Hook = Arc<dyn Fn() + Send + Sync>;
static AFTER_LOAD: LazyLock<Mutex<Option<Hook>>> = LazyLock::new(Default::default);

#[doc(hidden)]
pub fn set_after_load_hook(h: Option<Hook>) {
    if let Ok(mut g) = AFTER_LOAD.lock() {
        *g = h;
    }
}

fn off() -> bool {
    std::env::var("TPA_COLCACHE_OFF").map(|v| v == "1").unwrap_or(false)
}

/// いま持っているメモリ（バイト）
pub fn resident_bytes() -> usize {
    TOTAL.load(Ordering::SeqCst)
}

/// 列を読んだ回数（試験用）
pub fn loads() -> usize {
    LOADS.load(Ordering::SeqCst)
}

/// 設備ファイルの署名（更新時刻・大きさ・見出しの書き換えの回数・-wal。全列検索の索引と同じ部品）
fn signature(p: &Path) -> String {
    format!(
        "{}|{:?}|{}",
        crate::search_index::stamp(p),
        crate::search_index::change_counter(p),
        crate::search_index::stamp(Path::new(&format!("{}-wal", p.display())))
    )
}

fn qi(s: &str) -> String {
    format!("\"{}\"", s.replace('"', "\"\""))
}

fn drop_entry(e: &mut Entry) {
    let freed: usize = e.cols.values().map(|s| s.col.bytes()).sum();
    TOTAL.fetch_sub(freed.min(TOTAL.load(Ordering::SeqCst)), Ordering::SeqCst);
    e.cols.clear();
}

/// 足りない列を 1 回の走査で読む（rowid の順。索引つきの表で、索引の順に変わらないよう NOT INDEXED）
fn load(c: &Connection, table: &str, names: &[String]) -> Option<Vec<Col>> {
    let sel = names.iter().map(|x| qi(x)).collect::<Vec<_>>().join(", ");
    let mut st = c.prepare(&format!("SELECT {sel} FROM {} NOT INDEXED ORDER BY rowid", qi(table))).ok()?;
    let mut cols: Vec<Col> = names.iter().map(|_| Col::default()).collect();
    let mut rows = st.query([]).ok()?;
    while let Some(r) = rows.next().ok()? {
        for (i, col) in cols.iter_mut().enumerate() {
            col.push(r.get_ref(i).ok()?)?;
        }
    }
    for col in cols.iter_mut() {
        col.cells.shrink_to_fit();
        col.arena.shrink_to_fit();
    }
    Some(cols)
}

/// 問い 1 つぶんの写しの頼み
pub struct Ask<'a> {
    pub path: &'a Path,
    pub table: &'a str,
    /// 選ぶ列（SQL の SELECT と同じ並び。重複してよい。None は NULL の置き場）
    pub cols: &'a [Option<String>],
    /// 期間の先絞り（列・余白つきの lo・hi。`pivot::period_bounds`）
    pub period: Option<(&'a str, &'a str, &'a str)>,
}

/// 写しを使える問いか（集計と稼働が同じ条件を使う）: 検索・フィルタ・明細が無い（`plain`）・選ぶ列が 1 つはある・どの列も元の列（`special` は計算列・行の番号の列）
pub fn usable(plain: bool, cols: &[Option<String>], special: impl Fn(&str) -> bool) -> bool {
    plain && cols.iter().any(Option::is_some) && !cols.iter().flatten().any(|x| special(x))
}

/// 列の鍵（SQLite の列の名は ASCII の大文字・小文字を区別しない）
fn key_of(x: &str) -> String {
    x.to_ascii_lowercase()
}

/// 当たる行を写しから作る。None は今の SQL の道へ戻す（呼ぶ側が読む）。`whole` は表全体の行の数
pub fn rows(c: &Connection, ask: &Ask, whole: i64) -> Option<Vec<Vec<Own>>> {
    if off() || whole < 0 || (whole as usize) < min_rows() || !crate::search_index::has_rowid(c, ask.table) {
        return None;
    }
    // 頼む列（鍵〈小文字〉と、SELECT に使う名の組。重複は 1 つ）
    let mut want: Vec<(String, String)> = vec![];
    for x in ask.cols.iter().flatten().map(String::as_str).chain(ask.period.map(|p| p.0)) {
        if !want.iter().any(|w| w.0 == key_of(x)) {
            want.push((key_of(x), x.to_string()));
        }
    }
    if want.is_empty() {
        return None;
    }
    // 頼まれた列だけで上限を超える表は写さない（行の数 × 列の数 × セル 1 つの大きさ。字の置き場は読んだあとに実際の大きさで見る）
    if (whole as usize).saturating_mul(want.len()).saturating_mul(std::mem::size_of::<Cell>()) > budget() {
        return None;
    }
    start_sweeper();
    let ent = STORE.lock().ok()?.entry((ask.path.to_path_buf(), ask.table.to_string())).or_default().clone();
    let held: Vec<(String, Arc<Col>)> = {
        let mut e = ent.lock().ok()?;
        let sig = signature(ask.path);
        if e.sig != sig {
            drop_entry(&mut e);
            e.sig = sig.clone();
        }
        let missing: Vec<&(String, String)> = want.iter().filter(|x| !e.cols.contains_key(&x.0)).collect();
        if !missing.is_empty() {
            forget_gone();
            let t0 = Instant::now();
            let names: Vec<String> = missing.iter().map(|m| m.1.clone()).collect();
            let got = load(c, ask.table, &names)?;
            let hook = AFTER_LOAD.lock().ok().and_then(|g| g.clone());
            if let Some(h) = hook {
                h();
            }
            LOADS.fetch_add(1, Ordering::SeqCst);
            if std::env::var_os("TPA_COLCACHE_LOG").is_some() {
                eprintln!(
                    "colcache: 読んだ {} の列 {:?}（{} 行。{:?}。常駐 {} MB）",
                    ask.path.display(),
                    names,
                    whole,
                    t0.elapsed(),
                    resident_bytes() >> 20
                );
            }
            // 読んでいる間に署名が変わった・列の長さが表と合わない写しは入れない（今の道へ戻る）
            if signature(ask.path) != sig || got.iter().any(|g| g.len() as i64 != whole) {
                return None;
            }
            // 読んだ大きさ（字の置き場を含む）と、すでにある列の大きさの合計が上限を超えるなら入れない（上限を超える常駐を作らない）
            let held_now: usize = want.iter().filter_map(|x| e.cols.get(&x.0)).map(|s| s.col.bytes()).sum();
            if held_now + got.iter().map(Col::bytes).sum::<usize>() > budget() {
                return None;
            }
            let now = Instant::now();
            for (m, col) in missing.iter().zip(got) {
                TOTAL.fetch_add(col.bytes(), Ordering::SeqCst);
                e.cols.insert(m.0.clone(), Slot { col: Arc::new(col), last: now });
            }
        }
        // 写しの行の数が表全体の行の数と合わない（署名が同じでも合わない異常）は、捨てて今の道へ戻る
        if want.iter().any(|x| e.cols[&x.0].col.len() as i64 != whole) {
            drop_entry(&mut e);
            return None;
        }
        let now = Instant::now();
        e.last = Some(now);
        want.iter()
            .map(|x| {
                let s = e.cols.get_mut(&x.0).expect("読んだ列");
                s.last = now;
                (x.0.clone(), s.col.clone())
            })
            .collect()
    };
    let keys: Vec<String> = want.iter().map(|x| x.0.clone()).collect();
    evict(&keys, ask);
    let by_name = |x: &str| held.iter().find(|(n, _)| *n == key_of(x)).map(|(_, c)| c.clone()).expect("頼んだ列");
    let n = held.first().map(|(_, c)| c.len())?;
    let picks: Vec<Option<Arc<Col>>> = ask.cols.iter().map(|x| x.as_deref().map(by_name)).collect();
    let keep: Vec<usize> = match ask.period {
        Some((pc, lo, hi)) => {
            let pc = by_name(pc);
            (0..n).filter(|&i| pc.keep(i, lo, hi)).collect()
        }
        None => (0..n).collect(),
    };
    Some(keep.iter().map(|&i| picks.iter().map(|p| p.as_ref().map(|c| c.own(i)).unwrap_or(Own::None)).collect()).collect())
}

/// 上限を超えたら、使われていない古い列から捨てる（いま頼まれた列と、ほかの問いが持っている物〈Arc〉は、持っている間は実体が残る）
fn evict(keep: &[String], ask: &Ask) {
    let limit = budget();
    while TOTAL.load(Ordering::SeqCst) > limit {
        let entries: Vec<(Key, Arc<Mutex<Entry>>)> = match STORE.lock() {
            Ok(m) => m.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
            Err(_) => return,
        };
        let mut oldest: Option<(Instant, Arc<Mutex<Entry>>, String)> = None;
        for (k, ent) in &entries {
            let Ok(e) = ent.try_lock() else { continue };
            for (name, s) in &e.cols {
                let mine = k.0 == ask.path && k.1 == ask.table && keep.contains(name);
                if !mine && oldest.as_ref().is_none_or(|o| s.last < o.0) {
                    oldest = Some((s.last, ent.clone(), name.clone()));
                }
            }
        }
        let Some((_, ent, name)) = oldest else { return };
        let Ok(mut e) = ent.try_lock() else { return }; // 読み込み中の入れ物は待たない（次の機会に捨てる）
        if let Some(s) = e.cols.remove(&name) {
            TOTAL.fetch_sub(s.col.bytes().min(TOTAL.load(Ordering::SeqCst)), Ordering::SeqCst);
        }
    }
}

/// ファイルの無くなった入れ物（写しの係が置き換えた旧世代）を捨てる
fn forget_gone() {
    let entries: Vec<(Key, Arc<Mutex<Entry>>)> = match STORE.lock() {
        Ok(m) => m.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
        Err(_) => return,
    };
    for (k, ent) in entries {
        if k.0.exists() {
            continue;
        }
        if let Ok(mut e) = ent.try_lock() {
            drop_entry(&mut e);
            if let Ok(mut m) = STORE.lock() {
                m.remove(&k);
            }
        }
    }
}

/// 使われなくなって `idle` たった入れ物を手放す（裏の糸が呼ぶ。試験は idle を短くして呼ぶ）
pub fn sweep(idle: Duration) {
    forget_gone();
    let entries: Vec<Arc<Mutex<Entry>>> = match STORE.lock() {
        Ok(m) => m.values().cloned().collect(),
        Err(_) => return,
    };
    for ent in entries {
        if let Ok(mut e) = ent.try_lock() {
            if e.last.is_some_and(|l| l.elapsed() >= idle) {
                drop_entry(&mut e);
                e.last = None;
            }
        }
    }
}

fn start_sweeper() {
    SWEEPER.call_once(|| {
        let _ = std::thread::Builder::new().name("colcache-sweep".into()).spawn(|| loop {
            std::thread::sleep(SWEEP_EVERY);
            sweep(idle());
        });
    });
}

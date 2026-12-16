//! Parquet のデータ元（版 3.167.0。段 P1）。Parquet のファイルを、アプリが SQLite の行として扱う値に写す。
//!
//! - 写しの係（mirror.rs）が、共有の元 `.parquet` を手元へ生のまま写した後、ここで SQLite の世代ファイルに変える（to_sqlite）。
//!   後ろ（一覧・集計・ダッシュボード・検索・結合）は今の SQLite の道のまま読む。表は 1 つで、名前はファイル名の幹（table_name）。
//!   作業実績の設備ファイル（lists.rs の作業実績の束）は「実績」にそろえる（版 3.168.0。設備ごとに表の名前が違うと、表に結ぶ書式・計算列が
//!   当たらない。tests/parquet_dash.rs がダッシュボードの全部の組で SQLite の設備ファイルと同じ答えになるのを見る）
//! - 変える前に、写しの大きさの見込み（need_bytes）と手元の空き（free_bytes）を比べ、足りなければ写さずに見送る（ディスクを満たしては消すを繰り返さない）
//! - 「確かめる」（builder.rs の check_sqlite）は、行の数と列をファイルの末尾の情報（footer）から読み、値の例は先頭の行を
//!   メモリの SQLite に写して、SQLite のファイルと同じ関数で出す（info・head_db）
//! - 型の写し方（cell）は 1 つの関数だけ。人が仕様から書いた事例の表 `program/tests/fixtures/parquet_cases.json` を
//!   `cargo test --test parquet_cases` が流す。写し方を変えたら CONV_VERSION を上げる（写しの台帳の印に入り、写しを作り直させる）
//!
//! 型の写し方（SQLite の 5 つの型へ。宣言型は付けない〈型の寄せで '007' が 7 に変わらないよう〉）:
//! - 整数（符号あり・なし）→ 整数。i64 に入らない符号なしの整数は字（10 進の桁）
//! - 小数（16・32・64 ビット）→ 小数。32・16 ビットは、その精度で戻せるいちばん短い 10 進の字を経て 64 ビットにする
//!   （0.1f32 → 0.1・16 ビットの 0.1〈0.0999755859375〉→ 0.1）。整数の値はそのまま（16 ビットの 65504 を 65500 にしない）。
//!   NaN は空（SQLite も NaN を空にする）
//! - 10 進（Decimal）→ 桁が小数点以下に無く i64 に入れば整数、入らなければ字（桁のまま）、小数点以下があれば小数
//! - 真偽 → 整数 1・0（pandas の to_sql と同じ）
//! - 字（Utf8・LargeUtf8・Utf8View）→ 字。辞書（pandas の category）は辞書を引いた値
//! - バイナリ → BLOB
//! - 日付（Date32・Date64）→ 字「YYYY-MM-DD」
//! - 日時（Timestamp）→ 字「YYYY-MM-DD HH:MM:SS」（秒未満があれば「.ffffff」まで。ナノ秒は 9 桁）。
//!   時差の付いた日時（UTC に合わせた物）は、列に書かれた時刻帯の名によらず、この PC の時刻（夏時間も）に直す。時差の無い物はそのまま。
//!   古い Spark などの INT96 の日時は、時差の印が無い（Arrow では時差なしの日時）ので、書かれた値（ふつうは UTC）のまま見える
//! - 時刻（Time32・Time64）→ 字「HH:MM:SS」（秒未満は日時と同じ）
//! - 期間（Duration）→ 小数（秒）
//! - 入れ子（List・Struct・Map など）→ JSON の字（アプリの「JSON の列を展開」で開ける）
//! - そのほかの型（Interval など）→ Arrow の見せ方の字
//! - 列の名前: 空の名前は「列n」。SQLite は ASCII の大文字小文字を同じ名と見る（全角は別の名）ので、重なる名前は「_2」「_3」を足す。
//!   SQLite が行の番号に使う名（rowid・oid・_rowid_）も重なる名と見る（列の値でなく行の番号を引かないよう）。
//!   列が 1 本も無い・2000 本（SQLite の上限）を超える Parquet は写さない（plan_columns。「確かめる」も同じ決まりで言う）
//! - 表の名前: ファイル名の幹（作業実績の設備ファイルは「実績」）。SQLite が自分の表に使う「sqlite_」で始まる名は「表_」を前に足す

use arrow_array::cast::AsArray;
use arrow_array::types::*;
use arrow_array::{Array, ArrayRef, RecordBatch, RecordBatchReader};
use arrow_schema::{DataType, TimeUnit};
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use rusqlite::types::Value as Sql;
use rusqlite::Connection;
use serde_json::{json, Value};
use std::path::Path;

/// 写し方の版（写しの台帳の印 `conv` に入る。上げると、元が同じでも写しを作り直す）
pub const CONV_VERSION: i64 = 2;
/// 一度に読む行の数
const BATCH: usize = 8192;
/// 「確かめる」で値の例のために写す先頭の行の数（先頭の塊を読めるかの確かめも兼ねる）
pub const HEAD_ROWS: usize = 20_000;
/// SQLite の表の列の上限（SQLITE_MAX_COLUMN の既定）
pub const MAX_COLUMNS: usize = 2000;
/// SQLite が行の番号に使う名（列の名に使うと、行の番号でなく列の値を引く）
const ROWID_NAMES: [&str; 3] = ["rowid", "oid", "_rowid_"];
/// フォルダの Parquet（Spark などが書く、中に分けたファイルが並ぶ形）に言う字
pub const DIR_TEXT: &str = "Parquet のフォルダ（中に分けたファイルが並ぶ形）はまだ読めません。1 つの .parquet ファイルを選んでください";

/// 元のファイルを開く（共有の元は写しの係と同じ開き方: Windows で書き手の置き換えを妨げない）
fn open_file(path: &Path) -> Result<std::fs::File, String> {
    crate::mirror::open_shared(&path.to_string_lossy()).map_err(|e| crate::mirror::os_error_text(&e))
}

/// .parquet のファイルか（拡張子で見る。大文字小文字を見ない）
pub fn is_parquet(path: &Path) -> bool {
    path.extension().and_then(|x| x.to_str()).is_some_and(|x| x.eq_ignore_ascii_case("parquet"))
}

/// 書き終えた Parquet か（先頭と末尾の印 PAR1・末尾の情報が読めるか）。書き手が書いている途中のファイルは末尾が欠ける。
/// ダメなら理由（画面に出す字）
pub fn footer_check(path: &Path) -> Result<(), String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = open_file(path)?;
    let len = f.metadata().map_err(|e| crate::mirror::os_error_text(&e))?.len();
    if len < 12 {
        return Err(format!("Parquet として短すぎます（{len} バイト）"));
    }
    let mut head = [0u8; 4];
    let mut tail = [0u8; 4];
    f.read_exact(&mut head).map_err(|e| crate::mirror::os_error_text(&e))?;
    f.seek(SeekFrom::End(-4)).and_then(|_| f.read_exact(&mut tail)).map_err(|e| crate::mirror::os_error_text(&e))?;
    if &head != b"PAR1" || &tail != b"PAR1" {
        return Err("Parquet の先頭か末尾の印（PAR1）がありません".into());
    }
    metadata(path).map(|_| ())
}

/// 末尾の情報（footer）
fn metadata(path: &Path) -> Result<parquet::file::metadata::ParquetMetaData, String> {
    parquet::file::metadata::ParquetMetaDataReader::new()
        .parse_and_finish(&open_file(path)?)
        .map_err(|e| format!("Parquet の末尾の情報が読めません: {e}"))
}

/// 手元の SQLite の写しの大きさの見込み（バイト。末尾の情報から）。字の列は広げた大きさ（書き手が残していれば）、日付・日時は字にした大きさで見る。
/// 書き手が字の広げた大きさを残さない辞書の列は小さめに出るので、変える途中で満ちたとき（mirror.rs）は済んだ割合から見込み直す
pub fn need_bytes(path: &Path) -> Result<u64, String> {
    use parquet::basic::{LogicalType, Type as Phys};
    let m = metadata(path)?;
    let rows = m.file_metadata().num_rows().max(0) as u64;
    let cols = m.file_metadata().schema_descr().num_columns() as u64;
    let mut body = 0f64;
    for rg in m.row_groups() {
        for c in rg.columns() {
            let factor = match (c.column_descr().logical_type_ref(), c.column_type()) {
                (Some(LogicalType::Timestamp { .. }), _) | (_, Phys::INT96) => 3.25, // 8 バイト → 「YYYY-MM-DD HH:MM:SS.ffffff」
                (Some(LogicalType::Date), _) => 2.5,                                 // 4 バイト → 「YYYY-MM-DD」
                (Some(LogicalType::Time { .. }), _) => 2.0,
                _ => 1.0,
            };
            let base = c.unencoded_byte_array_data_bytes().map_or(c.uncompressed_size().max(0) as f64, |u| u.max(0) as f64);
            body += base * factor;
        }
    }
    // 行ごとの見出し（列ごとに 1 バイト〈型〉と行の番号・長さ）と、頁の余り（約 15%）
    Ok(((body + (rows * (cols + 6)) as f64) * 1.15) as u64 + (1 << 20))
}

/// path の置き場（フォルダ）の、いま書ける空き（バイト）。測れなければ None（見送らずに写す）。
/// 試験は TPA_DISK_FREE_MB で空きを決められる（満ちたディスクを作らずに、見送りの道を通す）
pub fn free_bytes(dir: &Path) -> Option<u64> {
    if let Some(mb) = std::env::var("TPA_DISK_FREE_MB").ok().and_then(|v| v.parse::<u64>().ok()) {
        return Some(mb << 20);
    }
    disk_free(dir)
}

#[cfg(unix)]
fn disk_free(dir: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let c = std::ffi::CString::new(dir.as_os_str().as_bytes()).ok()?;
    let mut st = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    // SAFETY: c は NUL で終わる道の字、st は statvfs が書き切る置き場。成功（0）のときだけ読む
    if unsafe { libc::statvfs(c.as_ptr(), st.as_mut_ptr()) } != 0 {
        return None;
    }
    // SAFETY: 上で statvfs が 0 を返した（書き切った）
    let st = unsafe { st.assume_init() };
    // 型は OS ごとに違う（Linux は u64・macOS の f_bavail は u32）ので u64 へそろえる
    #[allow(clippy::unnecessary_cast)]
    let (avail, frsize) = (st.f_bavail as u64, st.f_frsize as u64);
    Some(avail.saturating_mul(frsize))
}

#[cfg(windows)]
fn disk_free(dir: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    let w: Vec<u16> = dir.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let mut free = 0u64;
    // SAFETY: w は NUL で終わる UTF-16 の道。free は呼んでいる間だけ書かれる
    unsafe { windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(PCWSTR(w.as_ptr()), Some(&mut free), None, None) }.ok()?;
    Some(free)
}

#[cfg(not(any(unix, windows)))]
fn disk_free(_: &Path) -> Option<u64> {
    None
}

/// 表の名前（ファイル名の幹。空なら data。SQLite が自分の表に使う「sqlite_」で始まる名は「表_」を前に足す）
pub fn table_name(path: &Path) -> String {
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).filter(|s| !s.trim().is_empty()).unwrap_or_else(|| "data".into());
    if stem.to_ascii_lowercase().starts_with("sqlite_") {
        format!("表_{stem}")
    } else {
        stem
    }
}

/// 列の名前（空は「列n」・ASCII の大文字小文字を同じと見て重なる名前と、行の番号の名に「_2」…）
pub fn column_names(fields: &[String]) -> Vec<String> {
    let mut seen: std::collections::HashSet<String> = ROWID_NAMES.iter().map(|x| x.to_string()).collect();
    let mut out = vec![];
    for (i, f) in fields.iter().enumerate() {
        let base = if f.trim().is_empty() { format!("列{}", i + 1) } else { f.clone() };
        let mut name = base.clone();
        let mut k = 2;
        while !seen.insert(name.to_ascii_lowercase()) {
            name = format!("{base}_{k}");
            k += 1;
        }
        out.push(name);
    }
    out
}

fn open(path: &Path) -> Result<ParquetRecordBatchReaderBuilder<std::fs::File>, String> {
    ParquetRecordBatchReaderBuilder::try_new(open_file(path)?).map_err(|e| e.to_string())
}

/// 写しの表の列の名前（column_names）。列が 1 本も無い・SQLite の上限を超える Parquet は写せない（字は画面に出す訳）
pub fn plan_columns(schema: &arrow_schema::Schema) -> Result<Vec<String>, String> {
    let n = schema.fields().len();
    if n == 0 {
        return Err("列が 1 本もありません".into());
    }
    if n > MAX_COLUMNS {
        return Err(format!("列が多すぎます（{n} 本。手元の写し〈SQLite〉に入るのは {MAX_COLUMNS} 本まで）"));
    }
    Ok(column_names(&schema.fields().iter().map(|f| f.name().clone()).collect::<Vec<_>>()))
}

/// 末尾の情報から (表の名前, 行の数, 列の名前)
pub fn info(path: &Path) -> Result<(String, i64, Vec<String>), String> {
    let b = open(path)?;
    let rows = b.metadata().file_metadata().num_rows();
    Ok((table_name(path), rows, plan_columns(b.schema())?))
}

// ------------------------------------------------------------------ 値の写し方

/// 1 つのセルを SQLite の値へ（写し方は冒頭の説明。Parquet の読み手〈段 P2〉も同じ関数を使う）
pub fn cell(a: &dyn Array, i: usize) -> Sql {
    if a.is_null(i) {
        return Sql::Null;
    }
    macro_rules! int {
        ($t:ty) => {
            Sql::Integer(a.as_primitive::<$t>().value(i) as i64)
        };
    }
    match a.data_type() {
        DataType::Null => Sql::Null,
        DataType::Boolean => Sql::Integer(a.as_boolean().value(i) as i64),
        DataType::Int8 => int!(Int8Type),
        DataType::Int16 => int!(Int16Type),
        DataType::Int32 => int!(Int32Type),
        DataType::Int64 => int!(Int64Type),
        DataType::UInt8 => int!(UInt8Type),
        DataType::UInt16 => int!(UInt16Type),
        DataType::UInt32 => int!(UInt32Type),
        DataType::UInt64 => {
            let v = a.as_primitive::<UInt64Type>().value(i);
            i64::try_from(v).map(Sql::Integer).unwrap_or_else(|_| Sql::Text(v.to_string()))
        }
        DataType::Float16 => real(short_f16(a.as_primitive::<Float16Type>().value(i).to_f32())),
        DataType::Float32 => real(short_f64(a.as_primitive::<Float32Type>().value(i))),
        DataType::Float64 => real(a.as_primitive::<Float64Type>().value(i)),
        DataType::Decimal32(_, s) => decimal(a.as_primitive::<Decimal32Type>().value(i) as i128, *s),
        DataType::Decimal64(_, s) => decimal(a.as_primitive::<Decimal64Type>().value(i) as i128, *s),
        DataType::Decimal128(_, s) => decimal(a.as_primitive::<Decimal128Type>().value(i), *s),
        DataType::Decimal256(_, s) => {
            let v = a.as_primitive::<Decimal256Type>().value(i);
            match v.to_i128() {
                Some(x) => decimal(x, *s),
                None => decimal_text(&v.to_string(), *s),
            }
        }
        DataType::Utf8 => Sql::Text(a.as_string::<i32>().value(i).to_string()),
        DataType::LargeUtf8 => Sql::Text(a.as_string::<i64>().value(i).to_string()),
        DataType::Utf8View => Sql::Text(a.as_string_view().value(i).to_string()),
        DataType::Binary => Sql::Blob(a.as_binary::<i32>().value(i).to_vec()),
        DataType::LargeBinary => Sql::Blob(a.as_binary::<i64>().value(i).to_vec()),
        DataType::BinaryView => Sql::Blob(a.as_binary_view().value(i).to_vec()),
        DataType::FixedSizeBinary(_) => Sql::Blob(a.as_fixed_size_binary().value(i).to_vec()),
        DataType::Date32 => Sql::Text(date_text(a.as_primitive::<Date32Type>().value(i) as i64)),
        DataType::Date64 => Sql::Text(date_text(a.as_primitive::<Date64Type>().value(i).div_euclid(86_400_000))),
        DataType::Timestamp(u, tz) => {
            let (v, per) = match u {
                TimeUnit::Second => (a.as_primitive::<TimestampSecondType>().value(i), 1),
                TimeUnit::Millisecond => (a.as_primitive::<TimestampMillisecondType>().value(i), 1_000),
                TimeUnit::Microsecond => (a.as_primitive::<TimestampMicrosecondType>().value(i), 1_000_000),
                TimeUnit::Nanosecond => (a.as_primitive::<TimestampNanosecondType>().value(i), 1_000_000_000),
            };
            Sql::Text(stamp_text(v, per, tz.is_some()))
        }
        DataType::Time32(u) => {
            let (v, per) = match u {
                TimeUnit::Millisecond => (a.as_primitive::<Time32MillisecondType>().value(i) as i64, 1_000),
                _ => (a.as_primitive::<Time32SecondType>().value(i) as i64, 1),
            };
            Sql::Text(clock_text(v, per))
        }
        DataType::Time64(u) => {
            let (v, per) = match u {
                TimeUnit::Nanosecond => (a.as_primitive::<Time64NanosecondType>().value(i), 1_000_000_000),
                _ => (a.as_primitive::<Time64MicrosecondType>().value(i), 1_000_000),
            };
            Sql::Text(clock_text(v, per))
        }
        DataType::Duration(u) => {
            let (v, per) = match u {
                TimeUnit::Second => (a.as_primitive::<DurationSecondType>().value(i), 1.0),
                TimeUnit::Millisecond => (a.as_primitive::<DurationMillisecondType>().value(i), 1e3),
                TimeUnit::Microsecond => (a.as_primitive::<DurationMicrosecondType>().value(i), 1e6),
                TimeUnit::Nanosecond => (a.as_primitive::<DurationNanosecondType>().value(i), 1e9),
            };
            Sql::Real(v as f64 / per)
        }
        DataType::Dictionary(k, _) => {
            macro_rules! dict {
                ($t:ty) => {{
                    let d = a.as_dictionary::<$t>();
                    match d.key(i) {
                        Some(k) => cell(d.values().as_ref(), k),
                        None => Sql::Null,
                    }
                }};
            }
            match k.as_ref() {
                DataType::Int8 => dict!(Int8Type),
                DataType::Int16 => dict!(Int16Type),
                DataType::Int32 => dict!(Int32Type),
                DataType::Int64 => dict!(Int64Type),
                DataType::UInt8 => dict!(UInt8Type),
                DataType::UInt16 => dict!(UInt16Type),
                DataType::UInt32 => dict!(UInt32Type),
                _ => dict!(UInt64Type),
            }
        }
        DataType::List(_)
        | DataType::LargeList(_)
        | DataType::FixedSizeList(..)
        | DataType::ListView(_)
        | DataType::LargeListView(_)
        | DataType::Struct(_)
        | DataType::Map(..) => Sql::Text(json_of(a, i).to_string()),
        _ => Sql::Text(shown(a, i)),
    }
}

fn real(v: f64) -> Sql {
    if v.is_nan() {
        Sql::Null
    } else {
        Sql::Real(v)
    }
}

/// 32 ビット以下の小数を、短い 10 進の字を経て 64 ビットに（0.1f32 → 0.1。f32 as f64 は 0.10000000149011612 になる）
fn short_f64(v: f32) -> f64 {
    if v.is_finite() && v.fract() == 0.0 {
        v as f64 // 整数の値はそのまま（短い字は 123456792 を 123456790 にする）
    } else if v.is_finite() {
        v.to_string().parse().unwrap_or(v as f64)
    } else {
        v as f64
    }
}

/// 16 ビットの小数（の値を f32 にした物）を、16 ビットで同じ値に戻るいちばん短い 10 進の字を経て 64 ビットに
/// （16 ビットの 0.1 は 0.0999755859375。f32 の短い字は 0.099975586 になる）
fn short_f16(v: f32) -> f64 {
    type F16 = <Float16Type as arrow_array::ArrowPrimitiveType>::Native;
    if v.is_finite() && v.fract() != 0.0 {
        for p in 0..5 {
            let s = format!("{v:.p$e}");
            if s.parse::<f32>().is_ok_and(|x| F16::from_f32(x).to_f32() == v) {
                return s.parse().unwrap_or(v as f64);
            }
        }
    }
    short_f64(v)
}

fn decimal(v: i128, scale: i8) -> Sql {
    if scale <= 0 {
        let m = 10i128.checked_pow((-scale) as u32).and_then(|m| v.checked_mul(m));
        return match m.and_then(|x| i64::try_from(x).ok()) {
            Some(x) => Sql::Integer(x),
            None => decimal_text(&v.to_string(), scale),
        };
    }
    decimal_text(&v.to_string(), scale)
}

/// 10 進の字（符号つきの整数の桁と scale）→ 小数点以下があれば小数、無ければ字（桁のまま）
fn decimal_text(digits: &str, scale: i8) -> Sql {
    let (neg, d) = match digits.strip_prefix('-') {
        Some(d) => (true, d),
        None => (false, digits),
    };
    let sign = if neg { "-" } else { "" };
    if scale <= 0 {
        return Sql::Text(format!("{sign}{d}{}", "0".repeat((-scale) as usize)));
    }
    let s = scale as usize;
    let d = format!("{d:0>width$}", width = s + 1);
    let text = format!("{sign}{}.{}", &d[..d.len() - s], &d[d.len() - s..]);
    real(text.parse().unwrap_or(f64::NAN))
}

/// 1970-01-01 からの日数 → (年, 月, 日)（先発グレゴリオ暦。chrono の範囲の外でも答える）
fn ymd(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { yoe + era * 400 + 1 } else { yoe + era * 400 }, m, d)
}

fn date_text(days: i64) -> String {
    let (y, m, d) = ymd(days);
    format!("{y:04}-{m:02}-{d:02}")
}

/// 秒未満の字（無ければ空。マイクロ秒までは 6 桁、ナノ秒は 9 桁）
fn frac_text(frac: i64, per: i64) -> String {
    if frac == 0 {
        return String::new();
    }
    if per > 1_000_000 {
        format!(".{frac:09}")
    } else {
        format!(".{:06}", frac * (1_000_000 / per))
    }
}

/// 日時の字。local は UTC に合わせた日時（時差の付いた型）で、この PC の時刻に直す
fn stamp_text(v: i64, per: i64, local: bool) -> String {
    let secs = v.div_euclid(per);
    let frac = v.rem_euclid(per);
    let secs = if local { secs + local_offset(secs) } else { secs };
    let (y, m, d) = ymd(secs.div_euclid(86_400));
    let s = secs.rem_euclid(86_400);
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}{}", s / 3600, s / 60 % 60, s % 60, frac_text(frac, per))
}

/// その時点のこの PC の時差（秒。夏時間も）。chrono の範囲の外は 0
pub fn local_offset(utc_secs: i64) -> i64 {
    use chrono::{Offset, TimeZone};
    chrono::DateTime::from_timestamp(utc_secs, 0)
        .map(|t| chrono::Local.offset_from_utc_datetime(&t.naive_utc()).fix().local_minus_utc() as i64)
        .unwrap_or(0)
}

fn clock_text(v: i64, per: i64) -> String {
    let secs = v.div_euclid(per);
    let frac = v.rem_euclid(per);
    format!("{:02}:{:02}:{:02}{}", secs / 3600, secs / 60 % 60, secs % 60, frac_text(frac, per))
}

/// Arrow の見せ方の字（まれな型のため）
fn shown(a: &dyn Array, i: usize) -> String {
    arrow_cast::display::ArrayFormatter::try_new(a, &arrow_cast::display::FormatOptions::default())
        .map(|f| f.value(i).to_string())
        .unwrap_or_else(|e| format!("（読めない値: {e}）"))
}

/// 入れ子の値の JSON（中の値も cell と同じ写し方。バイナリは 16 進の字）
pub fn json_of(a: &dyn Array, i: usize) -> Value {
    if a.is_null(i) {
        return Value::Null;
    }
    let list = |v: ArrayRef| Value::Array((0..v.len()).map(|k| json_of(v.as_ref(), k)).collect());
    match a.data_type() {
        DataType::List(_) => list(a.as_list::<i32>().value(i)),
        DataType::LargeList(_) => list(a.as_list::<i64>().value(i)),
        DataType::FixedSizeList(..) => list(a.as_fixed_size_list().value(i)),
        DataType::ListView(_) => list(a.as_list_view::<i32>().value(i)),
        DataType::LargeListView(_) => list(a.as_list_view::<i64>().value(i)),
        DataType::Struct(fs) => {
            let s = a.as_struct();
            let mut m = serde_json::Map::new();
            for (k, f) in fs.iter().enumerate() {
                m.insert(f.name().clone(), json_of(s.column(k).as_ref(), i));
            }
            Value::Object(m)
        }
        DataType::Map(..) => {
            let e = a.as_map().value(i);
            let (k, v) = (e.column(0), e.column(1));
            let mut m = serde_json::Map::new();
            for r in 0..e.len() {
                let key = match cell(k.as_ref(), r) {
                    Sql::Text(t) => t,
                    other => sql_json(other).to_string(),
                };
                m.insert(key, json_of(v.as_ref(), r));
            }
            Value::Object(m)
        }
        _ => sql_json(cell(a, i)),
    }
}

fn sql_json(v: Sql) -> Value {
    match v {
        Sql::Null => Value::Null,
        Sql::Integer(n) => json!(n),
        Sql::Real(f) => serde_json::Number::from_f64(f).map(Value::Number).unwrap_or(Value::Null),
        Sql::Text(t) => Value::String(t),
        Sql::Blob(b) => Value::String(b.iter().map(|x| format!("{x:02x}")).collect()),
    }
}

// ------------------------------------------------------------------ SQLite へ

/// 写すときの失敗（full: ディスクの空きが足りない・stopped: 係を止めた）
#[derive(Debug)]
pub struct ConvError {
    pub text: String,
    pub full: bool,
    pub stopped: bool,
}

fn conv_err(e: impl std::fmt::Display) -> ConvError {
    ConvError { text: e.to_string(), full: false, stopped: false }
}

fn sql_conv_err(e: rusqlite::Error) -> ConvError {
    let full = matches!(&e, rusqlite::Error::SqliteFailure(f, _) if f.code == rusqlite::ErrorCode::DiskFull);
    ConvError { text: e.to_string(), full, stopped: false }
}

/// 写す途中の知らせ（済んだ行・全部の行）。真を返すと止める
pub type Tick<'a> = &'a dyn Fn(u64, u64) -> bool;

/// 表を作り、読み手の行を全部（max_rows があればそこまで）入れる。入れた行の数
fn fill(
    c: &mut Connection,
    table: &str,
    reader: impl RecordBatchReader,
    max_rows: Option<usize>,
    total: u64,
    tick: Tick,
) -> Result<i64, ConvError> {
    let cols = plan_columns(&reader.schema()).map_err(conv_err)?;
    let q = crate::lotlist::qi;
    c.execute_batch(&format!("CREATE TABLE {} ({})", q(table), cols.iter().map(|n| q(n)).collect::<Vec<_>>().join(", ")))
        .map_err(sql_conv_err)?;
    let tx = c.transaction().map_err(sql_conv_err)?;
    let mut n = 0usize;
    {
        let marks = vec!["?"; cols.len()].join(", ");
        let mut st = tx.prepare(&format!("INSERT INTO {} VALUES ({marks})", q(table))).map_err(sql_conv_err)?;
        for b in reader {
            if tick(n as u64, total) {
                return Err(ConvError { text: "止めました".into(), full: false, stopped: true });
            }
            let b: RecordBatch = b.map_err(conv_err)?;
            let take = max_rows.map_or(b.num_rows(), |m| b.num_rows().min(m - n));
            for i in 0..take {
                st.execute(rusqlite::params_from_iter(b.columns().iter().map(|a| cell(a.as_ref(), i)))).map_err(sql_conv_err)?;
            }
            n += take;
            if max_rows.is_some_and(|m| n >= m) {
                break;
            }
        }
    }
    tx.commit().map_err(sql_conv_err)?;
    Ok(n as i64)
}

/// Parquet の全部の行を、新しい SQLite のファイル dst（表は table_name）へ写す。入れた行の数。
/// tick は読む塊ごとに呼ぶ（済んだ行・全部の行。真を返すと止める: 係を止めたとき）
pub fn to_sqlite(src: &Path, dst: &Path, table: &str, tick: Tick) -> Result<i64, ConvError> {
    let _ = std::fs::remove_file(dst);
    let b = open(src).map_err(conv_err)?;
    let total = b.metadata().file_metadata().num_rows().max(0) as u64;
    let reader = b.with_batch_size(BATCH).build().map_err(conv_err)?;
    let mut c = Connection::open(dst).map_err(sql_conv_err)?;
    c.execute_batch("PRAGMA journal_mode=OFF; PRAGMA synchronous=OFF;").map_err(sql_conv_err)?;
    fill(&mut c, table, reader, None, total, tick)
}

/// 先頭の rows 行をメモリの SQLite に写す（「確かめる」の値の例。アプリの関数〈SortKey など〉も入れる）
pub fn head_db(src: &Path, rows: usize) -> Result<Connection, String> {
    let reader = open(src)?.with_batch_size(BATCH.min(rows.max(1))).build().map_err(|e| e.to_string())?;
    let mut c = Connection::open_in_memory().map_err(|e| e.to_string())?;
    crate::lotlist::add_functions(&c)?;
    fill(&mut c, &table_name(src), reader, Some(rows), rows as u64, &|_, _| false).map_err(|e| e.text)?;
    Ok(c)
}

//! SQLite の表 → Parquet のファイル（試験と測りの道具が使う。製品は Parquet を書かない）。
//! 列の型は、その列に入っている値の型（SQLite の typeof）から決める: 整数だけ → Int64・整数と小数 → Float64・字だけ → Utf8・
//! バイト列 → Binary・空だけ → Utf8。字と数が混ざる列は、値を写し直すと型が変わる（数が字になる）ので、混ざった列の名前を返して呼び手に決めさせる。
//! 試験（tests/parquet_dash.rs）と測りの道具（examples/parquet_bench.rs。#[path] でこのファイルを読む）が同じ書き方を使う。
#![allow(dead_code)]

use arrow_array::builder::{BinaryBuilder, Float64Builder, Int64Builder, StringBuilder};
use arrow_array::{ArrayRef, RecordBatch};
use arrow_schema::{DataType, Field, Schema};
use parquet::arrow::ArrowWriter;
use parquet::file::properties::WriterProperties;
use rusqlite::types::ValueRef;
use std::path::Path;
use std::sync::Arc;

/// 列の型（値の型の集まりから決めた物）
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Int,
    Real,
    Text,
    Blob,
}

impl Kind {
    fn data_type(self) -> DataType {
        match self {
            Kind::Int => DataType::Int64,
            Kind::Real => DataType::Float64,
            Kind::Text => DataType::Utf8,
            Kind::Blob => DataType::Binary,
        }
    }
}

/// 書いた結果: 行の数・列ごとの型・字と数が混ざった列（字にした）
pub struct Written {
    pub rows: usize,
    pub kinds: Vec<(String, Kind)>,
    pub mixed: Vec<String>,
}

fn q(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

/// 列の型を値から決める → (型, 字と数が混ざったか)
fn kind_of(c: &rusqlite::Connection, table: &str, col: &str) -> Result<(Kind, bool), String> {
    let sql = format!("SELECT DISTINCT typeof({}) FROM {}", q(col), q(table));
    let mut st = c.prepare(&sql).map_err(|e| e.to_string())?;
    let types: Vec<String> = st.query_map([], |r| r.get(0)).map_err(|e| e.to_string())?.filter_map(Result::ok).collect();
    let has = |t: &str| types.iter().any(|x| x == t);
    let num = has("integer") || has("real");
    Ok(match (has("blob"), has("text"), has("real"), has("integer")) {
        (true, false, false, false) => (Kind::Blob, false),
        (true, _, _, _) => (Kind::Text, true),
        (false, true, _, _) => (Kind::Text, num),
        (false, false, true, _) => (Kind::Real, false),
        (false, false, false, true) => (Kind::Int, false),
        _ => (Kind::Text, false),
    })
}

/// SQLite の表 table を dst に Parquet で書く（行の順は rowid の順。row_group は 1 つの行の群の行の数）
pub fn sqlite_to_parquet(src: &Path, table: &str, dst: &Path, row_group: usize) -> Result<Written, String> {
    let c = rusqlite::Connection::open_with_flags(src, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(|e| e.to_string())?;
    let cols: Vec<String> = {
        let st = c.prepare(&format!("SELECT * FROM {} LIMIT 0", q(table))).map_err(|e| e.to_string())?;
        st.column_names().into_iter().map(String::from).collect()
    };
    let mut kinds = vec![];
    let mut mixed = vec![];
    for col in &cols {
        let (k, m) = kind_of(&c, table, col)?;
        if m {
            mixed.push(col.clone());
        }
        kinds.push((col.clone(), k));
    }
    let schema = Arc::new(Schema::new(kinds.iter().map(|(n, k)| Field::new(n, k.data_type(), true)).collect::<Vec<_>>()));
    let props = WriterProperties::builder().set_max_row_group_row_count(Some(row_group.max(1))).build();
    let file = std::fs::File::create(dst).map_err(|e| e.to_string())?;
    let mut w = ArrowWriter::try_new(file, schema.clone(), Some(props)).map_err(|e| e.to_string())?;
    let pick: Vec<String> =
        kinds.iter().map(|(n, k)| if *k == Kind::Text && mixed.contains(n) { format!("CAST({} AS TEXT)", q(n)) } else { q(n) }).collect();
    let mut st = c.prepare(&format!("SELECT {} FROM {} ORDER BY rowid", pick.join(","), q(table))).map_err(|e| e.to_string())?;
    let mut rows = st.query([]).map_err(|e| e.to_string())?;
    let mut total = 0usize;
    let mut cols_b: Vec<Builder> = kinds.iter().map(|(_, k)| Builder::new(*k)).collect();
    let mut n = 0usize;
    while let Some(r) = rows.next().map_err(|e| e.to_string())? {
        for (i, b) in cols_b.iter_mut().enumerate() {
            b.push(r.get_ref(i).map_err(|e| e.to_string())?);
        }
        n += 1;
        if n == 8192 {
            flush(&mut w, &schema, &mut cols_b)?;
            total += n;
            n = 0;
        }
    }
    if n > 0 || total == 0 {
        flush(&mut w, &schema, &mut cols_b)?;
        total += n;
    }
    w.close().map_err(|e| e.to_string())?;
    Ok(Written { rows: total, kinds, mixed })
}

fn flush(w: &mut ArrowWriter<std::fs::File>, schema: &Arc<Schema>, cols: &mut [Builder]) -> Result<(), String> {
    let arrays: Vec<ArrayRef> = cols.iter_mut().map(Builder::finish).collect();
    let batch = RecordBatch::try_new(schema.clone(), arrays).map_err(|e| e.to_string())?;
    w.write(&batch).map_err(|e| e.to_string())
}

/// 列 1 本の組み立て
pub enum Builder {
    Int(Int64Builder),
    Real(Float64Builder),
    Text(StringBuilder),
    Blob(BinaryBuilder),
}

impl Builder {
    pub fn new(k: Kind) -> Builder {
        match k {
            Kind::Int => Builder::Int(Int64Builder::new()),
            Kind::Real => Builder::Real(Float64Builder::new()),
            Kind::Text => Builder::Text(StringBuilder::new()),
            Kind::Blob => Builder::Blob(BinaryBuilder::new()),
        }
    }

    /// 値を 1 つ足す（字と数が混ざった列は、読むときに SQLite が字にした物〈CAST AS TEXT〉が来る。小数の列の整数は小数にする）
    pub fn push(&mut self, v: ValueRef) {
        match (self, v) {
            (Builder::Int(b), ValueRef::Integer(i)) => b.append_value(i),
            (Builder::Real(b), ValueRef::Real(f)) => b.append_value(f),
            (Builder::Real(b), ValueRef::Integer(i)) => b.append_value(i as f64),
            (Builder::Text(b), ValueRef::Text(t)) => b.append_value(String::from_utf8_lossy(t)),
            (Builder::Blob(b), ValueRef::Blob(x)) => b.append_value(x),
            (Builder::Int(b), _) => b.append_null(),
            (Builder::Real(b), _) => b.append_null(),
            (Builder::Text(b), _) => b.append_null(),
            (Builder::Blob(b), _) => b.append_null(),
        }
    }

    pub fn finish(&mut self) -> ArrayRef {
        match self {
            Builder::Int(b) => Arc::new(b.finish()),
            Builder::Real(b) => Arc::new(b.finish()),
            Builder::Text(b) => Arc::new(b.finish()),
            Builder::Blob(b) => Arc::new(b.finish()),
        }
    }
}

//! 一覧の「まとめる段」: 段の値（書式の後の、見えている字）が同じ行を 1 か所に集めた並びと、まとまりの切れ目・件数を、
//! 絞った行の全部から作る（新しい画面〈desktop/ui〉の一覧が使う。見えるページだけを読むので、まとまりは中身の側で数える）。
//!
//! 並びは、画面が送る並べ替え（段の列が先頭のキー）で並べた行を、段ごとに「最初に出た順」で集めた物。並べ替えの鍵だけでは隣り合わない値
//! （全角と半角・時刻だけの書式・段に並べ替えの無いロット番号）も、必ず 1 つのまとまりになる。作った並びは、写しの世代と条件が同じ間は使い回す。

use crate::lotlist::{json_of, qi, sql_err};
use crate::{cell, colfmt};
use rusqlite::types::Value as SqlValue;
use rusqlite::{params_from_iter, Connection, Row};
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Mutex};

/// 段の数・1 回に中身を数えるまとまりの数の上限
const MAX_LEVELS: usize = 4;
const MAX_HEADS: usize = 400;
/// 1 回の問い合わせに書く行の番号の数
const CHUNK: usize = 500;

/// 段の並びと列の書式（書式の無い列は元の値の字）。
pub struct Plan {
    pub levels: Vec<String>,
    formats: Value,
    lot: String,
    /// 列でなく SQL の式で分けるとき（作業でまとめる）: 鍵の式と、式の関数が持つ物（勤務体系・日付の数え方）の印
    key: Option<(String, String)>,
}

impl Plan {
    /// 式 key の字が同じ行を 1 つにまとめる段取り（空の字の行は、どれともまとめない）。salt は、同じ式でも答えが替わる物の印。
    pub fn by_key(key: &str, salt: String) -> Self {
        Self { levels: vec![key.into()], formats: Value::Null, lot: key.into(), key: Some((key.into(), salt)) }
    }

    /// 段を読む SQL。
    fn select(&self) -> String {
        match &self.key {
            Some((k, _)) => k.clone(),
            None => self.levels.iter().map(|c| qi(c)).collect::<Vec<_>>().join(", "),
        }
    }

    /// 問い合わせの levels（列の名の JSON の並び）と formats（列 → 書式の JSON）から。表に無い列の段は除く。段が無ければ None。
    pub fn of(levels: &str, formats: &str, cs: &[String], lot: &str) -> Option<Self> {
        let names: Vec<String> = serde_json::from_str(levels).ok()?;
        let mut out: Vec<String> = Vec::new();
        for c in names {
            if cs.contains(&c) && !out.contains(&c) && out.len() < MAX_LEVELS {
                out.push(c);
            }
        }
        let formats = serde_json::from_str(formats).unwrap_or(Value::Null);
        (!out.is_empty()).then(|| Self { levels: out, formats, lot: lot.into(), key: None })
    }

    /// 列 c の値の、一覧に出る字。
    fn shown(&self, c: &str, v: &Value) -> String {
        colfmt::apply(&self.formats[c], &cell::words(v))
    }

    /// 同じ値とみなす字（前後の空白は除く。ロット番号は大小も同じにする）。
    fn same(&self, c: &str, shown: &str) -> String {
        let t = shown.trim();
        if self.key.is_some() {
            shown.into()
        } else if c == self.lot {
            t.to_uppercase()
        } else {
            t.into()
        }
    }
}

/// 集めた並び。
#[derive(Debug, Default, PartialEq)]
pub struct Arranged {
    /// 行の印（行の番号。番号の無い表は、並べ替えた中の何番目か）
    pub ids: Vec<i64>,
    /// いちばん深い段のまとまり（行の数・段ごとの、最初の行の字）
    pub runs: Vec<(usize, Vec<String>)>,
}

/// 並べ替えた行（印と、段ごとの字）を、段の値が同じ行どうし続くように集める。ロット番号が空の行は、どれともまとめない。
fn arranged(plan: &Plan, rows: Vec<(i64, Vec<String>)>) -> Arranged {
    // (上の段のまとまり, 値) → まとまりの番号。番号は最初に出た順なので、番号の順に並べると「最初に出た順」になる
    let mut seen: HashMap<(usize, String), usize> = HashMap::new();
    let mut list: Vec<(Vec<usize>, i64, Vec<String>)> = Vec::with_capacity(rows.len());
    let mut alone = 0;
    for (id, texts) in rows {
        let mut path = Vec::with_capacity(texts.len());
        for (c, t) in plan.levels.iter().zip(&texts) {
            let mut key = plan.same(c, t);
            if key.is_empty() && *c == plan.lot {
                alone += 1;
                key = format!("\0{alone}");
            }
            let n = seen.len();
            let up = path.last().map_or(0, |p| p + 1);
            path.push(*seen.entry((up, key)).or_insert(n));
        }
        list.push((path, id, texts));
    }
    list.sort_by(|a, b| a.0.cmp(&b.0));
    let mut out = Arranged::default();
    let mut last: Option<Vec<usize>> = None;
    for (path, id, texts) in list {
        out.ids.push(id);
        if last.as_ref() == Some(&path) {
            if let Some(r) = out.runs.last_mut() {
                r.0 += 1;
            }
        } else {
            out.runs.push((1, texts));
            last = Some(path);
        }
    }
    out
}

/// 並べ替えた行の問い合わせ（表・条件・並べ替え・行の番号の名）。
pub struct From<'a> {
    pub c: &'a Connection,
    pub path: &'a Path,
    pub table: &'a str,
    pub cs: &'a [String],
    pub wh: &'a str,
    pub order: &'a str,
    pub params: &'a [SqlValue],
    pub rid: Option<&'a str>,
}

impl From<'_> {
    /// 行を 1 つずつ渡す。
    fn each(&self, cols: &str, tail: &str, params: &[SqlValue], mut f: impl FnMut(&Row) -> rusqlite::Result<()>) -> Result<(), String> {
        let mut st = self.c.prepare(&format!("SELECT {cols} FROM {}{tail}", qi(self.table))).map_err(sql_err)?;
        let mut rows = st.query(params_from_iter(params.iter())).map_err(sql_err)?;
        while let Some(r) = rows.next().map_err(sql_err)? {
            f(r).map_err(sql_err)?;
        }
        Ok(())
    }

    fn read(&self, plan: &Plan) -> Result<Arranged, String> {
        let cols = format!("{}, {}", self.rid.unwrap_or("0"), plan.select());
        let mut rows = Vec::new();
        self.each(&cols, &format!("{}{}", self.wh, self.order), self.params, |r| {
            let id = if self.rid.is_some() { r.get(0)? } else { rows.len() as i64 };
            let mut texts = Vec::with_capacity(plan.levels.len());
            for (i, c) in plan.levels.iter().enumerate() {
                texts.push(plan.shown(c, &json_of(r.get_ref(i + 1)?)));
            }
            rows.push((id, texts));
            Ok(())
        })?;
        Ok(arranged(plan, rows))
    }

    /// 集めた並び（写しの世代・条件・段が同じ間は、前に作った物）。
    pub fn arranged(&self, plan: &Plan) -> Result<Arc<Arranged>, String> {
        static LAST: Mutex<Vec<(String, Arc<Arranged>)>> = Mutex::new(Vec::new());
        let at = std::fs::metadata(self.path).and_then(|m| m.modified()).ok();
        let Some(at) = at else { return self.read(plan).map(Arc::new) };
        let formats: Vec<&Value> = plan.levels.iter().map(|c| &plan.formats[c]).collect();
        let key = format!("{:?}", (self.path, at, self.table, self.wh, self.order, self.params, &plan.levels, &plan.key, formats));
        let held = || LAST.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, a)) = held().iter().find(|(k, _)| *k == key) {
            return Ok(a.clone());
        }
        let a = Arc::new(self.read(plan)?);
        let mut m = held();
        if m.len() >= 4 {
            m.remove(0);
        }
        m.push((key, a.clone()));
        Ok(a)
    }

    /// 印 ids の行を、その順に渡す（何番目か・行の値。値は raw の列の並び）。
    fn rows_of(&self, ids: &[i64], mut f: impl FnMut(usize, Vec<Value>)) -> Result<(), String> {
        let at: HashMap<i64, usize> = ids.iter().enumerate().map(|(i, id)| (*id, i)).collect();
        let values = |r: &Row, from: usize| {
            (from..r.as_ref().column_count()).map(|i| r.get_ref(i).map(json_of)).collect::<rusqlite::Result<Vec<_>>>()
        };
        let Some(rid) = self.rid else {
            let mut n = -1;
            return self.each("*", &format!("{}{}", self.wh, self.order), self.params, |r| {
                n += 1;
                if let Some(i) = at.get(&n) {
                    f(*i, values(r, 0)?);
                }
                Ok(())
            });
        };
        for part in ids.chunks(CHUNK) {
            let list = part.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
            self.each(&format!("{rid}, *"), &format!(" WHERE {rid} IN ({list})"), &[], |r| {
                if let Some(i) = at.get(&r.get(0)?) {
                    f(*i, values(r, 1)?);
                }
                Ok(())
            })?;
        }
        Ok(())
    }

    /// 1 ページの行。
    pub fn page(&self, a: &Arranged, start: usize, size: usize) -> Result<Vec<Vec<Value>>, String> {
        let ids = &a.ids[start.min(a.ids.len())..(start + size).min(a.ids.len())];
        let mut out = vec![Vec::new(); ids.len()];
        self.rows_of(ids, |i, v| out[i] = v)?;
        Ok(out)
    }

    /// まとまり（始まりと行の数）ごとの、列の中身: まとまりの中で同じなら字・違えば何通りあるか。
    pub fn heads(&self, plan: &Plan, a: &Arranged, spans: &str) -> Result<Vec<Value>, String> {
        let spans: Vec<(usize, usize)> = serde_json::from_str(spans).unwrap_or_default();
        let mut out = Vec::new();
        for (from, n) in spans.into_iter().take(MAX_HEADS) {
            let from = from.min(a.ids.len());
            let ids = &a.ids[from..from.saturating_add(n).min(a.ids.len())];
            // 列ごとの、違う値と、いちばん上の行の字
            let mut sets: Vec<(HashSet<String>, usize, String)> = vec![(HashSet::new(), usize::MAX, String::new()); self.cs.len()];
            self.rows_of(ids, |i, v| {
                for ((c, v), s) in self.cs.iter().zip(&v).zip(&mut sets) {
                    let t = plan.shown(c, v);
                    s.0.insert(if *c == plan.lot { plan.same(c, &t) } else { t.clone() });
                    if i < s.1 {
                        (s.1, s.2) = (i, t);
                    }
                }
            })?;
            let one = |(c, s): (&String, (HashSet<String>, usize, String))| {
                (c.clone(), if s.0.len() > 1 { json!(s.0.len()) } else { json!(s.2) })
            };
            out.push(Value::Object(self.cs.iter().zip(sets).map(one).collect::<Map<_, _>>()));
        }
        Ok(out)
    }
}

impl Arranged {
    /// まとまりの切れ目（[行の数, 段ごとの字…]）。
    pub fn runs_json(&self) -> Value {
        let one = |(n, t): &(usize, Vec<String>)| Value::Array(std::iter::once(json!(n)).chain(t.iter().map(|t| json!(t))).collect());
        Value::Array(self.runs.iter().map(one).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(levels: &[&str], formats: Value) -> Plan {
        let cs = ["lot", "a", "b"].map(String::from);
        Plan::of(&json!(levels).to_string(), &formats.to_string(), &cs, "lot").unwrap()
    }

    /// 作業の鍵でまとめるとき: 大小も空白もそのまま比べ、鍵の無い行は 1 行ずつ。
    #[test]
    fn a_key_is_compared_as_it_is() {
        let p = Plan::by_key("K(\"a\")", String::new());
        let row = |i: i64, t: &str| (i, vec![t.to_string()]);
        let a = arranged(&p, vec![row(1, "x"), row(2, "X"), row(3, ""), row(4, "x"), row(5, "")]);
        assert_eq!((a.ids, a.runs.iter().map(|r| r.0).collect::<Vec<_>>()), (vec![1, 4, 2, 3, 5], vec![2, 1, 1, 1]));
        assert_eq!(p.select(), "K(\"a\")", "列の名でなく式のまま読む");
    }

    #[test]
    fn rows_with_the_same_words_come_together() {
        let row = |i: i64, t: &[&str]| (i, t.iter().map(|x| x.to_string()).collect::<Vec<_>>());
        let p = plan(&["a", "b"], Value::Null);
        let a =
            arranged(&p, vec![row(1, &["x", "1"]), row(2, &["y", "1"]), row(3, &["x ", "2"]), row(4, &["x", "1"]), row(5, &["y", "1"])]);
        assert_eq!(a.ids, [1, 4, 3, 2, 5], "最初に出た順のまま、同じ値を集める");
        assert_eq!(a.runs_json(), json!([[2, "x", "1"], [1, "x ", "2"], [2, "y", "1"]]));
        // ロット番号: 大小と空白は同じロット・番号の無い行はまとめない
        let p = plan(&["lot"], Value::Null);
        let a = arranged(&p, vec![row(1, &["L1"]), row(2, &[""]), row(3, &["l1 "]), row(4, &[""])]);
        assert_eq!((a.ids, a.runs.iter().map(|r| r.0).collect::<Vec<_>>()), (vec![1, 3, 2, 4], vec![2, 1, 1]));
        // 空の値は、ロット番号のほかの列では 1 つのまとまり
        let p = plan(&["a"], Value::Null);
        assert_eq!(arranged(&p, vec![row(1, &[""]), row(2, &["x"]), row(3, &[" "])]).ids, [1, 3, 2]);
        assert!(Plan::of("[\"無い\"]", "", &["a".into()], "").is_none() && Plan::of("", "", &["a".into()], "").is_none());
    }

    #[test]
    fn pages_and_heads_follow_the_gathered_order() {
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch(
            "CREATE TABLE t(lot, a, b); INSERT INTO t VALUES ('L1','2026/1/2',1.5),('L2','2026/1/30',2),('L3','2026/2/1',2),('l1','2026-01-05',1.5),('L4',NULL,3);
             CREATE VIEW v AS SELECT * FROM t;",
        )
        .unwrap();
        let cs = ["lot", "a", "b"].map(String::from);
        let p = plan(&["a"], json!({"a": {"kind": "datetime", "pattern": "yyyy/MM"}, "b": {"kind": "number", "decimals": "0"}}));
        for (table, rid) in [("t", Some("rowid")), ("v", None)] {
            let f = From {
                c: &c,
                path: Path::new("/無い"),
                table,
                cs: &cs,
                wh: " WHERE b < ?",
                order: " ORDER BY a DESC",
                params: &[SqlValue::Integer(9)],
                rid,
            };
            let a = f.arranged(&p).unwrap();
            assert_eq!(a.runs_json(), json!([[1, "2026/02"], [3, "2026/01"], [1, ""]]), "{table}: 見えている字でまとめる");
            let lots = |s, n| f.page(&a, s, n).unwrap().iter().map(|r| r[0].as_str().unwrap().to_string()).collect::<Vec<_>>().join(" ");
            assert_eq!((lots(0, 3), lots(3, 9), lots(9, 9)), ("L3 L2 L1".into(), "l1 L4".into(), String::new()), "{table}");
            let h = f.heads(&p, &a, "[[1,3],[0,1],[2,2]]").unwrap();
            assert_eq!(h[0], json!({"lot": 2, "a": "2026/01", "b": "2"}), "{table}: 書式の後の字で数える");
            assert_eq!((&h[1]["lot"], &h[2]["lot"]), (&json!("L3"), &json!("L1")), "大小だけ違うロットは同じ");
        }
    }
}

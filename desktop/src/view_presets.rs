//! 一覧の「見方」の道（版 3.129.0。利用者の改良依頼 9 2026-11-27。決め方: 採点「見方」（program/docs/SCORING_RECORDS.md の行） の H）:
//!
//! ```text
//! GET    /api/views?target=&source=&table=  … その表の見方の並び（自分だけ → 全員（共有）→ 全員の既定）・★標準（standardId）・書けるか。
//!                                              前の版の共有の書式（display_formats）と初期設定（ui_defaults）から移した見方も並べる（下の「移し方」）
//! POST   /api/views          … 足す（201。{name, scope: default|all|me, standard, target, body, note}）
//! PUT    /api/views/<id>     … 直す（名前・中身・標準・備考。本文 base_rev は開いたときの行の版）
//! DELETE /api/views/<id>     … 消す（?rev= は開いたときの行の版。無い行・見方でない行は何もせず ok）
//! POST   /api/views/plan     … 当てる前の差と当てた後の表示列（{columns, current, body, tables, sorts} → {diff, counts, merged, missing}。置き場を読まない）
//! ```
//!
//! 見方は「表示列の設定（並び・隠す・幅・揃え・表示名・書式・計算列の式・ルールで作る列）＋使っている読み替えルール＋変換表の当て方
//! （式の conv と、変換表の名前・版）＋並べ替え・まとめ」。条件・スライサー・色付けは一覧の「プリセット ▾」（保存した見方）に残す。
//!
//! 行の決まり（範囲 me・all・default／★標準の順／書ける人の門 Who.gate／同じ組の名前は 1 つ）は src/preset_rows.rs をそのまま使う
//! （ダッシュボード・セット・カードの設計と同じ仕組み）。置き場はマスタ dashboards の行のうち元が `view:<表示列の対象>` の物。
//!
//! 移し方（前の版から。どれも前の物を消さず、読めない行はそのまま残して飛ばす）:
//! - 共有の書式（display_formats）の行のうち、元（lot・work・src:<キー>）と表がこの一覧と同じ物を、「全員（共有）」の見方として並べる
//!   （id は `f<行の id>`。中身は表示列・ルール・並べ替え・まとめ。条件・スライサー・色付けなどは parts に添え、画面が 1 度だけプリセット側へ移す）。
//!   同じ名前の見方を「全員（共有）」に置いたら、そちらが代わる（1 度だけ移る: 2 つ並ばない）
//! - 初期設定（ui_defaults の tpa.lotlist.layout.v1 のこの対象）を、「全員の既定」の見方「初期設定（開発者が配った見方）」として並べ、
//!   ★標準がほかに無ければ ★ にする（id は `uidef`。書き換えは開発者が全員の既定へ保存して代える）
//! - この PC の表示列の保存した設定（tpa.lotlist.colPresets.v1）は画面が 1 度だけ「自分だけ」へ POST する（lotlist-views.js）

use crate::master_rows::{self, base_rev};
use crate::master_store::Store;
use crate::preset_rows::{self as pr, Answer, Who, DASHBOARDS};
use crate::pyfmt::PyInt;
use serde_json::{json, Map, Value};

pub const PREFIX: &str = "view:";
const WHAT: &str = "見方";
const TEXT_MAX: usize = 2_000_000;
/// 表示列の設定の鍵（lotlist-columns.js の KEYS）
pub const LAYOUT_KEYS: [&str; 11] =
    ["order", "hidden", "widths", "locks", "names", "formats", "aligns", "formulas", "rules", "builds", "ruleCols"];
/// 前の書式の部品のうち、見方に入れずプリセット側へ移す物
const PARTS: [&str; 6] = ["filters", "presets", "views", "slicer", "marks", "adhoc"];
pub const UIDEF_ID: &str = "uidef";
pub const UIDEF_NAME: &str = "初期設定（開発者が配った見方）";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Route {
    List,
    Create,
    Plan,
    Update(PyInt),
    Delete(PyInt),
}

pub fn route_of(method: &str, path: &str) -> Option<Route> {
    let rest = path.strip_prefix("/api/views")?;
    match (method, rest) {
        ("GET", "") => Some(Route::List),
        ("POST", "") => Some(Route::Create),
        ("POST", "/plan") => Some(Route::Plan),
        (m @ ("PUT" | "DELETE"), r) => {
            let id = crate::pyfmt::path_int(r.strip_prefix('/')?)?;
            Some(if m == "PUT" { Route::Update(id) } else { Route::Delete(id) })
        }
        _ => None,
    }
}

fn bad(msg: impl Into<String>) -> Answer {
    (400, json!({"error": msg.into(), "kind": "error"}))
}

/// 表示列の対象（lotlist:<表>・worklog:<設備>:<表>）か
pub fn target_ok(t: &str) -> bool {
    let n = t.chars().count();
    (t.starts_with("lotlist:") || t.starts_with("worklog:")) && (9..=160).contains(&n) && !t.chars().any(char::is_control)
}

fn strs(v: Option<&Value>) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for x in v.and_then(Value::as_array).into_iter().flatten() {
        if let Some(s) = x.as_str().filter(|s| !s.is_empty() && s.chars().count() <= 200) {
            if !out.iter().any(|o| o == s) {
                out.push(s.to_string());
            }
        }
    }
    out.truncate(3000);
    out
}

fn str_map(v: Option<&Value>) -> Map<String, Value> {
    v.and_then(Value::as_object)
        .map(|o| o.iter().filter(|(k, x)| !k.is_empty() && x.is_string()).map(|(k, x)| (k.clone(), x.clone())).collect())
        .unwrap_or_default()
}

/// 表示列の設定を決まった形にそろえる（lotlist-columns.js の norm と safeLayout: 揃えは決まった言葉・幅は 20〜900 の数。版 3.52.1 の脆弱性の直しと同じ）
pub fn clean_layout(v: &Value) -> Value {
    let mut o = Map::new();
    for k in ["order", "hidden", "locks"] {
        o.insert(k.into(), json!(strs(v.get(k))));
    }
    let mut widths = Map::new();
    for (c, w) in v.get("widths").and_then(Value::as_object).into_iter().flatten() {
        if let Some(n) = w.as_f64().filter(|n| n.is_finite() && *n > 0.0) {
            widths.insert(c.clone(), json!(n.clamp(20.0, 900.0).round() as i64));
        }
    }
    o.insert("widths".into(), Value::Object(widths));
    let mut aligns = Map::new();
    for (c, a) in v.get("aligns").and_then(Value::as_object).into_iter().flatten() {
        let mut x = Map::new();
        if let Some(d) = a.get("data").and_then(Value::as_str).filter(|d| ["left", "center", "right"].contains(d)) {
            x.insert("data".into(), json!(d));
        }
        if let Some(h) = a.get("head").and_then(Value::as_str).filter(|h| ["", "follow", "left", "center", "right"].contains(h)) {
            x.insert("head".into(), json!(h));
        }
        if !x.is_empty() {
            aligns.insert(c.clone(), Value::Object(x));
        }
    }
    o.insert("aligns".into(), Value::Object(aligns));
    for k in ["names", "formulas", "rules", "ruleCols"] {
        o.insert(k.into(), Value::Object(str_map(v.get(k))));
    }
    for k in ["formats", "builds"] {
        let m: Map<String, Value> = v
            .get(k)
            .and_then(Value::as_object)
            .map(|m| m.iter().filter(|(c, _)| !c.is_empty()).map(|(c, x)| (c.clone(), x.clone())).collect())
            .unwrap_or_default();
        o.insert(k.into(), Value::Object(m));
    }
    Value::Object(o)
}

fn layout_empty(l: &Value) -> bool {
    LAYOUT_KEYS.iter().all(|k| match l.get(*k) {
        Some(Value::Array(a)) => a.is_empty(),
        Some(Value::Object(o)) => o.is_empty(),
        _ => true,
    })
}

/// 見方の中身をそろえる（字で来たら JSON として読む）→ (中身, 置く字)。表示列が空なら誤り
pub fn clean_body(body: Option<&Value>) -> Result<(Value, String), String> {
    let parsed;
    let body = match body {
        Some(Value::String(t)) => {
            parsed = serde_json::from_str::<Value>(t).map_err(|_| "見方の中身の形が違います。".to_string())?;
            &parsed
        }
        Some(b) => b,
        None => return Err("見方の中身がありません。".into()),
    };
    let Some(b) = body.as_object() else { return Err("見方の中身の形が違います。".into()) };
    let columns = clean_layout(b.get("columns").unwrap_or(&Value::Null));
    if layout_empty(&columns) {
        return Err("見方に入れる表示列がありません。".into());
    }
    let mut out = Map::new();
    out.insert("columns".into(), columns);
    if let Some(r) = b.get("rules").and_then(Value::as_object).filter(|r| !r.is_empty()) {
        out.insert(
            "rules".into(),
            json!(r.iter().filter(|(_, x)| x.is_object()).map(|(k, x)| (k.clone(), x.clone())).collect::<Map<_, _>>()),
        );
    }
    let conv: Vec<Value> = b
        .get("conv")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|c| {
            c.get("name")
                .and_then(Value::as_str)
                .filter(|n| !n.is_empty())
                .map(|n| json!({"name": n, "rev": c.get("rev").cloned().unwrap_or(Value::Null)}))
        })
        .take(200)
        .collect();
    if !conv.is_empty() {
        out.insert("conv".into(), json!(conv));
    }
    let sorts: Vec<Value> = b
        .get("sorts")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|s| {
            let c = s.get("column").and_then(Value::as_str).filter(|c| !c.is_empty())?;
            let d = s.get("dir").and_then(Value::as_str).filter(|d| *d == "asc" || *d == "desc").unwrap_or("asc");
            Some(json!({"column": c, "dir": d}))
        })
        .take(10)
        .collect();
    if !sorts.is_empty() {
        out.insert("sorts".into(), json!(sorts));
    }
    if let Some(a) = b.get("arrange").filter(|a| a.is_object()) {
        out.insert("arrange".into(), a.clone());
    }
    let out = Value::Object(out);
    let text = crate::join::py_dumps(&out);
    if text.len() > TEXT_MAX {
        return Err("見方の中身が大きすぎます（2 MB まで）。".into());
    }
    Ok((out, text))
}

fn view_body(row: &Map<String, Value>) -> Value {
    let t = row.get("中身").and_then(Value::as_str).unwrap_or("{}");
    clean_body(Some(&json!(t))).map(|(b, _)| b).unwrap_or_else(|_| json!({"columns": clean_layout(&Value::Null)}))
}

/// 共有の書式の行 → (見方の中身, プリセット側へ移す部品)。中身が読めない・表示列が無い行は None（行はそのまま残る）
pub fn from_format(row: &Map<String, Value>) -> Option<(Value, Value)> {
    let t = row.get("中身")?.as_str()?;
    let b: Value = serde_json::from_str(t).ok()?;
    let o = b.as_object()?;
    o.get("columns")?;
    let (body, _) = clean_body(Some(&b)).ok()?;
    Some((body, format_parts(row).unwrap_or_else(|| json!({}))))
}

/// 書式の行の、プリセット側へ移す部品だけ（中身が読めない・部品が無ければ None）
pub fn format_parts(row: &Map<String, Value>) -> Option<Value> {
    let b: Value = serde_json::from_str(row.get("中身")?.as_str()?).ok()?;
    let o = b.as_object()?;
    let parts: Map<String, Value> =
        PARTS.iter().filter_map(|k| o.get(*k).filter(|v| crate::worksum::truthy(v)).map(|v| (k.to_string(), v.clone()))).collect();
    (!parts.is_empty()).then_some(Value::Object(parts))
}

/// 初期設定（ui_defaults の行 {名前, 値}）→ この対象の見方の中身（表示列と、使っている読み替えルール）
pub fn from_defaults(rows: &[Value], target: &str) -> Option<Value> {
    let val = |key: &str| -> Option<Value> {
        rows.iter()
            .filter_map(Value::as_object)
            .find(|r| r.get("名前").and_then(Value::as_str) == Some(key))
            .and_then(|r| r.get("値")?.as_str().and_then(|t| serde_json::from_str(t).ok()))
    };
    let layouts = val("tpa.lotlist.layout.v1")?;
    let l = layouts.get(target)?;
    let mut body = json!({"columns": l});
    if let Some(all) = val("tpa.lotlist.rules.v1") {
        let used: Map<String, Value> = l
            .get("rules")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .chain(l.get("ruleCols").and_then(Value::as_object).into_iter().flatten())
            .filter_map(|(_, n)| n.as_str())
            .filter_map(|n| all.get(n).filter(|r| r.is_object()).map(|r| (n.to_string(), r.clone())))
            .collect();
        if !used.is_empty() {
            body["rules"] = Value::Object(used);
        }
    }
    clean_body(Some(&body)).ok().map(|(b, _)| b)
}

/* ------------------------------------------------------------------ 当てる前の差と当てた後の形（置き場を読まない） */

/// 式の conv('表', …) から変換表の名前（lotlist-columns.js の CONV_RE と同じ: 引用符の中の字）
pub fn conv_refs(expr: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut rest = expr;
    while let Some(i) = rest.find("conv(") {
        let after = rest[i + 5..].trim_start();
        let mut ch = after.chars();
        if let Some(q @ ('\'' | '"')) = ch.next() {
            let body = &after[1..];
            if let Some(j) = body.find(q) {
                let name = &body[..j];
                if !name.is_empty() && !out.iter().any(|o| o == name) {
                    out.push(name.to_string());
                }
            }
        }
        rest = &rest[i + 5..];
    }
    out
}

fn obj<'a>(l: &'a Value, k: &str) -> Option<&'a Map<String, Value>> {
    l.get(k).and_then(Value::as_object)
}

/// 作った列（式・ルールで作る列）の名前の並び（式の表の順 → ルールの列）
fn made(l: &Value) -> Vec<String> {
    let mut out: Vec<String> = obj(l, "formulas").into_iter().flatten().map(|(k, _)| k.clone()).collect();
    for k in obj(l, "ruleCols").into_iter().flatten().map(|(k, _)| k) {
        if !out.contains(k) {
            out.push(k.clone());
        }
    }
    out
}

/// 見えている列（lotlist-columns.js の ordered・visible: 並びの列 → 並びに無い列は元の順。隠した列を除く）
pub fn visible(columns: &[String], l: &Value) -> Vec<String> {
    let mut all: Vec<String> = columns.to_vec();
    for c in made(l) {
        if !all.contains(&c) {
            all.push(c);
        }
    }
    let order = strs(l.get("order"));
    let hidden = strs(l.get("hidden"));
    let mut out: Vec<String> = order.into_iter().filter(|c| all.contains(c)).collect();
    for c in &all {
        if !out.contains(c) {
            out.push(c.clone());
        }
    }
    out.retain(|c| !hidden.contains(c));
    out
}

fn expr_of(l: &Value, c: &str) -> (Option<String>, Option<String>) {
    let f = obj(l, "formulas").and_then(|m| m.get(c)).and_then(Value::as_str).map(str::to_string);
    let r = obj(l, "ruleCols").and_then(|m| m.get(c)).and_then(Value::as_str).map(str::to_string);
    (f, r)
}

fn conv_names(l: &Value, extra: Option<&Value>) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for (_, e) in obj(l, "formulas").into_iter().flatten() {
        for n in conv_refs(e.as_str().unwrap_or("")) {
            if !out.contains(&n) {
                out.push(n);
            }
        }
    }
    for c in extra.and_then(Value::as_array).into_iter().flatten() {
        if let Some(n) = c.get("name").and_then(Value::as_str) {
            if !out.iter().any(|o| o == n) {
                out.push(n.to_string());
            }
        }
    }
    out
}

/// 当てる前の差と当てた後の表示列。columns … 一覧の元の列（作った列を含まない）・current … いまの表示列の設定・body … 見方の中身・
/// tables … マスタにある変換表の名前（None なら確かめない）・sorts … いまの並べ替え。
/// 差: 表示列（hide 隠す・show 出す〈足す〉・same 同じ。標準に無い自分の作った列は calc.keep に数え、hide に入れない）・
/// 計算列（same 同じ式・add 足す〈式が違えば was〉・keep 残す＝標準に無い自分の列。消さずに隠す）・変換表（same・add・keep・missing）。
/// 当てた後の形 merged は、見方の表示列に、残す列（式・ルール・作り方）を足して隠した物
pub fn plan(columns: &[String], current: &Value, body: &Value, tables: Option<&[String]>, sorts: Option<&Value>) -> Value {
    let cur = clean_layout(current);
    let std = clean_layout(body.get("columns").unwrap_or(&Value::Null));
    let std_made = made(&std);
    let keep: Vec<String> = made(&cur).into_iter().filter(|c| !std_made.contains(c)).collect();
    let vis_cur = visible(columns, &cur);
    let vis_std = visible(columns, &std);
    let hide: Vec<&String> = vis_cur.iter().filter(|c| !vis_std.contains(c) && !keep.contains(c)).collect();
    let show: Vec<&String> = vis_std.iter().filter(|c| !vis_cur.contains(c)).collect();
    let same: Vec<&String> = vis_std.iter().filter(|c| vis_cur.contains(c)).collect();
    let (mut c_same, mut c_add) = (vec![], vec![]);
    for c in &std_made {
        let (f, r) = expr_of(&std, c);
        let (cf, cr) = expr_of(&cur, c);
        let what = json!({"column": c, "expr": f.clone().unwrap_or_default(), "rule": r.clone().unwrap_or_default()});
        if made(&cur).contains(c) && cf == f && cr == r {
            c_same.push(what);
        } else {
            let mut w = what;
            if made(&cur).contains(c) {
                w["was"] = json!(cr.map(|r| format!("ルール「{r}」")).or(cf).unwrap_or_default());
            }
            c_add.push(w);
        }
    }
    let conv_cur = conv_names(&cur, None);
    let conv_std = conv_names(&std, body.get("conv"));
    let missing: Vec<&String> = match tables {
        Some(t) => conv_std.iter().filter(|n| !t.contains(n)).collect(),
        None => vec![],
    };
    // 当てた後: 見方の表示列 ＋ 残す列（消さずに隠す）
    let mut merged = std.clone();
    for c in &keep {
        for k in ["formulas", "ruleCols", "builds"] {
            if let Some(v) = obj(&cur, k).and_then(|m| m.get(c)) {
                merged[k][c] = v.clone();
            }
        }
        if let Some(r) = obj(&cur, "rules").and_then(|m| m.get(c)) {
            merged["rules"][c] = r.clone();
        }
        for k in ["order", "hidden"] {
            let a = merged[k].as_array_mut().unwrap();
            if !a.iter().any(|x| x == c) {
                a.push(json!(c));
            }
        }
    }
    let sorts_same = match (sorts, body.get("sorts")) {
        (_, None) => Value::Null,
        (s, Some(b)) => json!(s.cloned().unwrap_or(json!([])) == *b),
    };
    let diff = json!({
        "columns": {"hide": hide, "show": show, "same": same},
        "calc": {"same": c_same, "add": c_add, "keep": keep},
        "conv": {"same": conv_std.iter().filter(|n| conv_cur.contains(n)).collect::<Vec<_>>(),
                 "add": conv_std.iter().filter(|n| !conv_cur.contains(n)).collect::<Vec<_>>(),
                 "keep": conv_cur.iter().filter(|n| !conv_std.contains(n)).collect::<Vec<_>>(),
                 "missing": missing},
        "sortsSame": sorts_same,
    });
    let n = |p: &str| diff.pointer(p).and_then(Value::as_array).map_or(0, Vec::len);
    let counts = json!({"hide": n("/columns/hide"), "show": n("/columns/show"), "same": n("/columns/same"),
        "calcSame": n("/calc/same"), "calcAdd": n("/calc/add"), "calcKeep": n("/calc/keep"),
        "convSame": n("/conv/same"), "convAdd": n("/conv/add"), "convKeep": n("/conv/keep"), "missing": n("/conv/missing")});
    // 標準と同じか（表示列・計算列・変換表・並べ替えに差が無い）
    let differs = ["hide", "show", "calcAdd", "calcKeep", "convAdd"].iter().any(|k| counts[*k].as_u64().unwrap_or(0) > 0)
        || sorts_same == json!(false);
    json!({"diff": diff, "counts": counts, "merged": merged, "differs": differs})
}

pub fn plan_answer(body: &[u8]) -> Answer {
    let Ok(d) = serde_json::from_slice::<Value>(body) else { return bad("本文が読めません。") };
    let columns = strs(d.get("columns"));
    let tables: Option<Vec<String>> =
        d.get("tables").and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect());
    let b = match clean_body(d.get("body")) {
        Ok((b, _)) => b,
        Err(m) => return bad(m),
    };
    (200, plan(&columns, d.get("current").unwrap_or(&Value::Null), &b, tables.as_deref(), d.get("sorts")))
}

/* ------------------------------------------------------------------ 置き場を読む・書く */

fn query_of(query: &str) -> (String, String, String) {
    let q = crate::lotlist::parse_query(query);
    let g = |k: &str| q.iter().find(|(a, _)| a == k).map(|(_, v)| v.clone()).unwrap_or_default();
    (g("target"), g("source"), g("table"))
}

/// 置き場から行を読んで答える（Lot::views_route の入口）。置き場を読めないときは None（答えない（製品では 503））
pub fn answer(store: &Store, me: &Value, route: Route, query: &str, body: &[u8], place: &crate::access::Place) -> Option<Answer> {
    if route == Route::Plan {
        return Some(plan_answer(body));
    }
    if route == Route::List && !store.seed_absent(&[DASHBOARDS.name]) {
        return None;
    }
    let rows = place.rows_all(DASHBOARDS.name).ok()?;
    let (formats, defaults) = if route == Route::List {
        (place.rows_all(crate::formats_write::NAME).unwrap_or_default(), place.rows(crate::ui_defaults::NAME).unwrap_or_default())
    } else {
        (vec![], vec![])
    };
    let unreadable = if route == Route::List { place.share_problem(DASHBOARDS.name) } else { None };
    handle(store, me, route, query, body, &rows, &formats, &defaults, unreadable)
}

/// 一覧の答え（置き場の行・書式の行・初期設定の行から。試験 tests/view_preset_cases.rs の入口）
pub fn list(
    who: &Who,
    rows: &[&Map<String, Value>],
    formats: &[Value],
    defaults: &[Value],
    target: &str,
    source: &str,
    table: &str,
) -> Value {
    let src = format!("{PREFIX}{target}");
    let mine: Vec<&Map<String, Value>> =
        rows.iter().copied().filter(|r| r.get("元").and_then(Value::as_str) == Some(src.as_str()) && pr::visible(r, &who.login)).collect();
    let std = pr::standard_for(&mine, &src, &who.login);
    let mut items: Vec<Value> = mine.iter().map(|r| who.view(r, view_body(r))).collect();
    let key = |v: Option<&Value>| crate::access::normalize_part(v);
    // 共有の書式 → 全員（共有）。同じ名前の全員（共有）の見方があれば、そちらが代わる
    let shared_names: Vec<String> = mine.iter().filter(|r| pr::scope_of(r) == "all").map(|r| key(r.get("名前"))).collect();
    let mut parts_only: Vec<Value> = vec![];
    if !source.is_empty() {
        for f in formats.iter().filter_map(Value::as_object) {
            if f.get("元").and_then(Value::as_str) != Some(source) || f.get("表").and_then(Value::as_str).unwrap_or("") != table {
                continue;
            }
            if shared_names.contains(&key(f.get("名前"))) {
                continue;
            }
            let Some((body, parts)) = from_format(f) else {
                // 表示列の無い書式（条件・スライサー・色付けだけ）は、部品だけを画面がプリセット側へ移す
                if let Some(p) = format_parts(f) {
                    parts_only.push(json!({"id": format!("f{}", crate::worksum::py_str(f.get("id").unwrap_or(&Value::Null))), "name": f.get("名前").cloned().unwrap_or(json!("")), "parts": p}));
                }
                continue;
            };
            let id = f.get("id").cloned().unwrap_or(Value::Null);
            items.push(json!({"id": format!("f{}", crate::worksum::py_str(&id)), "name": f.get("名前").cloned().unwrap_or(json!("")),
                "source": src, "scope": "all", "login": "", "standard": false, "body": body, "note": f.get("備考").cloned().unwrap_or(json!("")),
                "rev": f.get("rev").cloned().unwrap_or(json!(1)), "updatedAt": f.get("updated_at").cloned().unwrap_or(json!("")),
                "updatedBy": f.get("updated_by").cloned().unwrap_or(json!({})), "canEdit": false, "builtin": false,
                "migrated": {"from": "display_formats", "id": id, "rev": f.get("rev").cloned().unwrap_or(json!(1))}, "parts": parts}));
        }
    }
    // 初期設定 → 全員の既定（★がほかに無ければ★）
    let mut std_id = std.and_then(|r| r.get("id")).cloned().unwrap_or(Value::Null);
    if let Some(body) = from_defaults(defaults, target) {
        let has_default = mine.iter().any(|r| pr::scope_of(r) == "default" && key(r.get("名前")) == key(Some(&json!(UIDEF_NAME))));
        if !has_default {
            let star = std_id.is_null();
            items.push(json!({"id": UIDEF_ID, "name": UIDEF_NAME, "source": src, "scope": "default", "login": "", "standard": star, "body": body,
                "note": "", "rev": 1, "updatedAt": "", "updatedBy": {}, "canEdit": false, "builtin": false, "migrated": {"from": "ui_defaults"}}));
            if star {
                std_id = json!(UIDEF_ID);
            }
        }
    }
    pr::sort_views(&mut items);
    json!({"items": items, "standardId": std_id, "target": target, "login": who.login, "canEditCommon": who.common_ok, "canEditDefault": who.default_ok,
           "partsOnly": parts_only})
}

#[allow(clippy::too_many_arguments)]
pub fn handle(
    store: &Store,
    me: &Value,
    route: Route,
    query: &str,
    body: &[u8],
    rows: &[Value],
    formats: &[Value],
    defaults: &[Value],
    unreadable: Option<String>,
) -> Option<Answer> {
    let (all, iso) = pr::read_rows(rows, DASHBOARDS.name)?;
    let rows = &pr::good_rows(DASHBOARDS.name, &all, &iso)[..];
    let who = Who::of(me, DASHBOARDS.name);
    if route == Route::List {
        let (target, source, table) = query_of(query);
        if !target_ok(&target) {
            return Some(bad("表示列の対象（target）が違います。"));
        }
        let refs: Vec<&Map<String, Value>> = rows.iter().filter_map(Value::as_object).collect();
        let mut out = list(&who, &refs, formats, defaults, &target, &source, &table);
        crate::row_check::notes(out.as_object_mut().unwrap(), DASHBOARDS.name, &all, &iso, unreadable);
        return Some((200, out));
    }
    if master_rows::unreadable_u64_ok(body) {
        return None;
    }
    let blank = body.iter().all(|b| b.is_ascii_whitespace());
    let parsed: Value = if blank { Value::Null } else { serde_json::from_slice(body).ok()? };
    let is_view = |r: &Map<String, Value>| r.get("元").and_then(Value::as_str).is_some_and(|s| s.starts_with(PREFIX));
    let find = |id: &PyInt, delete: bool| pr::find_row(DASHBOARDS.name, &all, &iso, id, delete);
    if let Route::Delete(id) = &route {
        if crate::worksum::truthy(&parsed) && !parsed.is_object() {
            return None;
        }
        let base = base_rev(&parsed, query);
        let found = match find(id, true) {
            Ok(f) => f,
            Err(a) => return Some(a),
        };
        let Some(old) = found.filter(is_view) else { return Some((200, json!({"ok": true}))) };
        if let Err(a) = who.gate(&old, WHAT) {
            return Some(a);
        }
        return Some(match master_rows::delete(store, &DASHBOARDS, id, base) {
            Ok(()) => (200, json!({"ok": true})),
            Err(e) => (e.status(), e.payload()),
        });
    }
    if blank || !parsed.is_object() {
        return Some(bad("本文が読めません。"));
    }
    let d = parsed.as_object().unwrap();
    let body_text = |b: Option<&Value>| -> Result<String, String> { clean_body(b).map(|(_, t)| t) };
    let (row, base, id) = match route {
        Route::Create => {
            let target = d.get("target").and_then(Value::as_str).unwrap_or("");
            if !target_ok(target) {
                return Some(bad("表示列の対象（target）が違います。"));
            }
            let src = format!("{PREFIX}{target}");
            let row = match pr::clean_row(d, &who.login, false, Some(&src), &body_text) {
                Ok(r) => r,
                Err(m) => return Some(bad(m)),
            };
            if let Err(a) = who.gate(&row, WHAT) {
                return Some(a);
            }
            (row, None, None)
        }
        Route::Update(id) => {
            let base = base_rev(&parsed, query);
            let found = match find(&id, false) {
                Ok(f) => f,
                Err(a) => return Some(a),
            };
            let Some(old) = found.filter(is_view) else {
                return Some(bad(format!("見方 id={id} が見つかりません（ほかの PC が消した可能性があります）。")));
            };
            if let Err(a) = who.gate(&old, WHAT) {
                return Some(a);
            }
            let mut row = match pr::clean_row(d, &who.login, true, None, &body_text) {
                Ok(r) => r,
                Err(m) => return Some(bad(m)),
            };
            row.retain(|k, _| ["名前", "中身", "標準", "備考"].contains(&k.as_str()));
            (row, base, Some(id))
        }
        _ => return None,
    };
    Some(match pr::write(store, &DASHBOARDS, id.as_ref(), &row, base, WHAT) {
        Ok(Value::Object(done)) => (if id.is_none() { 201 } else { 200 }, who.view(&done, view_body(&done))),
        Ok(_) => (500, json!({"error": "見方を書けませんでした。", "kind": "error"})),
        Err(e) => (e.status(), e.payload()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conv_refs_reads_quoted_names() {
        assert_eq!(conv_refs("conv('課名', [設備]) & conv( \"管理分類\" , [a])"), vec!["課名", "管理分類"]);
        assert!(conv_refs("[重量]/1000").is_empty());
    }

    /// 書けない人（一般ユーザー・閲覧のみ）は全員（共有）・全員の既定に置けず 403（ダッシュボードと同じ門 Who.gate。書く前に断る）。
    /// マスタを書ける一般ユーザーは全員（共有）までで、全員の既定は開発者だけ
    #[test]
    fn only_writers_place_shared_views() {
        let dir = std::env::temp_dir().join(format!("tpa-views-{}", std::process::id()));
        let d = |k: &str| {
            let p = dir.join(k);
            std::fs::create_dir_all(&p).unwrap();
            p
        };
        let store = Store::new(crate::master_store::Config {
            data: d("data"),
            defaults: d("defaults"),
            share_dir: None,
            shared: vec![],
            local_root: dir.clone(),
            cache: d("cache"),
            pc: "pc".into(),
            login: "u1".into(),
            role: "rs".into(),
            lock_ttl: 20.0,
        });
        let body = |scope: &str| {
            serde_json::to_vec(&json!({"name": "x", "scope": scope, "target": "lotlist:仕掛", "body": {"columns": {"order": ["a"]}}}))
                .unwrap()
        };
        let ask = |me: &Value, scope: &str| handle(&store, me, Route::Create, "", &body(scope), &[], &[], &[], None).map(|a| a.0);
        let viewer = json!({"login": "u1", "flags": {"role": "一般ユーザー", "masterEdit": "閲覧のみ"}});
        assert_eq!(ask(&viewer, "all"), Some(403));
        assert_eq!(ask(&viewer, "default"), Some(403));
        let writer = json!({"login": "u1", "flags": {"role": "一般ユーザー", "masterEdit": "編集可"}});
        assert_eq!(ask(&writer, "default"), Some(403));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn routes() {
        assert_eq!(route_of("GET", "/api/views"), Some(Route::List));
        assert_eq!(route_of("POST", "/api/views/plan"), Some(Route::Plan));
        assert!(matches!(route_of("PUT", "/api/views/12"), Some(Route::Update(_))));
        assert_eq!(route_of("GET", "/api/viewsx"), None);
    }
}

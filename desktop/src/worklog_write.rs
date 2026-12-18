//! 作業実績の登録の道（版 3.91.0）。次の、マスタ管理の 5 本と、作業実績のタブが開くたびに呼ぶ 1 本を窓が受ける:
//!
//! ```text
//! GET    /api/masters/worklog          … 登録の行（いま結んでいるファイル・状態）と、まだ登録していないファイル（?fresh=1 はフォルダを読み直す）
//! POST   /api/masters/worklog/scan     … フォルダを探し直し、登録に当てる（名前が変わったファイルをたどる・新しい設備を足す）
//! PUT    /api/masters/worklog/order    … 設備の並び（{keys}）
//! PUT    /api/masters/worklog/<id>     … 設備名・表示・表・備考・結ぶファイル（ファイル名）を直す
//! DELETE /api/masters/worklog/<id>     … 消す
//! GET    /api/worklog/files            … 作業実績のタブで選べる設備（?all=1 は表示しない行も・?fresh=1）
//! ```
//!
//! 決まりは前の版と同じ（評価関数: tests/worklog_write_parity.rs ← 焼いた表 desktop/tests/baked（前の版の答え合わせ役 worklog_write））:
//! services/work_log の view・match（同じ名前 → 同じファイルID〈same_fid。前の版と同じ決まり〉の順・taken つき）・ordered・order_numbers・
//! mark_stale と、master_repository の work_log_sync・update・delete・order。フォルダの中身と 10 秒の覚えは src/lists.rs の 1 つ（found_fresh）。
//!
//! 窓が答えない（製品では 503）形: 読めない・空の本文（前の版は 400 の HTML）・表でない真の本文（500）・
//! 並びや表の値（Python の str() の repr）・版の番号に 10 進でない数の字・i64 に入らない id・置き場の行を窓が同じに読めない・
//! 古さの警告の時間が数で読めない・百分率符号の道。

use crate::lists::{match_files, same_fid, stem_ext, Found, Matched};
use crate::master_rows::{base_rev, normalize_all, py_int, stamped, Spec};
use crate::master_store::{next_id, MasterError, Store};
use crate::pyfmt;
use crate::pyfmt::PyInt;
use crate::worksum::{py_str, truthy};
use serde_json::{json, Map, Value};

pub const NAME: &str = "work_log_files";
const FIELDS: [&str; 8] = ["キー", "設備名", "ファイル名", "ファイルID", "表示", "表", "備考", "並び"];
const SPEC: Spec = Spec { name: NAME, fields: &FIELDS, unique: Some("キー"), renamed: &[] };

#[derive(Debug, Clone, PartialEq)]
pub enum Route {
    Get,
    Scan,
    Order,
    Update(PyInt),
    Delete(PyInt),
    Files,
}

/// Python の int(字)（\d+ の道の id。Unicode の数字も・先頭の 0 も）。i64 に入らなければ None（答えない（製品では 503））。
/// 版 3.93.0 から変換表の道（src/conversions_write.rs）も使う
pub(crate) fn id_of(s: &str) -> Option<PyInt> {
    pyfmt::path_int(s)
}

/// 窓が受ける道か
pub fn route_of(method: &str, path: &str) -> Option<Route> {
    match (method, path) {
        ("GET", "/api/masters/worklog") => Some(Route::Get),
        ("POST", "/api/masters/worklog/scan") => Some(Route::Scan),
        ("PUT", "/api/masters/worklog/order") => Some(Route::Order),
        ("GET", "/api/worklog/files") => Some(Route::Files),
        (m @ ("PUT" | "DELETE"), p) => {
            let id = id_of(p.strip_prefix("/api/masters/worklog/")?)?;
            Some(if m == "PUT" { Route::Update(id) } else { Route::Delete(id) })
        }
        _ => None,
    }
}

type Answer = (u16, Value);
pub struct Delegate;
type D<T> = Result<T, Delegate>;

/// str(v or "") の字（偽の値は ""・並びと表は repr の字。版 3.113.0 から窓も repr で読む〈前は答えなかった〉）
fn s_or(v: Option<&Value>) -> D<String> {
    match v {
        Some(x) if truthy(x) => Ok(py_str(x)),
        _ => Ok(String::new()),
    }
}

/// r.get(k) or ""（値はそのまま）
fn or_empty(r: &Value, k: &str) -> Value {
    r.get(k).filter(|v| truthy(v)).cloned().unwrap_or(json!(""))
}

// ------------------------------------------------------------------ 並び（work_log.ordered・order_numbers）
/// 並びの番号（int(str(並び or "").strip())。読めなければ None）。版 3.108.0 から Python の int と同じく桁のまま比べる（PyInt。
/// 前は 39 桁から答えなかった）
fn order_num(r: &Value) -> D<Option<PyInt>> {
    let t = s_or(r.get("並び"))?;
    let t = pyfmt::strip(&t);
    if t.is_empty() {
        return Ok(None);
    }
    Ok(pyfmt::py_int(t).ok())
}

/// ordered: 並びの番号 → 番号の無い行は登録の順で後ろ（行の位置の並び）
fn ordered(rows: &[Value]) -> D<Vec<usize>> {
    let mut keyed = vec![];
    for (i, r) in rows.iter().enumerate() {
        let n = order_num(r)?;
        keyed.push((n.is_none(), n.unwrap_or(PyInt::Small(0)), i));
    }
    keyed.sort();
    Ok(keyed.into_iter().map(|(_, _, i)| i).collect())
}

/// order_numbers: keys の行だけを、その行たちのいまの所へ keys の順で入れ直し、全部に 1 から番号（行の位置, 番号）
fn order_numbers(rows: &[Value], keys: &[String]) -> D<Vec<(usize, String)>> {
    let cur = ordered(rows)?;
    let key_of = |i: usize| rows[i].get("キー").cloned().unwrap_or(Value::Null);
    let mut seen: Vec<String> = vec![];
    for k in keys {
        if cur.iter().any(|&i| key_of(i) == json!(k)) && !seen.contains(k) {
            seen.push(k.clone());
        }
    }
    let in_seen = |i: usize| key_of(i).as_str().is_some_and(|k| seen.iter().any(|s| s == k));
    let moved: Vec<usize> = seen.iter().flat_map(|k| cur.iter().copied().filter(move |&i| key_of(i) == json!(k))).collect();
    let mut it = moved.into_iter();
    let new: Vec<usize> = cur.iter().map(|&i| if in_seen(i) { it.next().unwrap_or(i) } else { i }).collect();
    Ok(new.into_iter().enumerate().map(|(n, i)| (i, (n + 1).to_string())).collect())
}

// ------------------------------------------------------------------ 結ぶ（work_log.match）
/// match: order の順の行をフォルダのファイルに結ぶ（lists::match_files。名前・ファイルID・拡張子だけ違う〈形式を替えた〉の順）
fn match_rows(rows: &[Value], order: &[usize], found: &[Found]) -> D<Matched> {
    let mut files = vec![(String::new(), String::new()); rows.len()];
    for &i in order {
        files[i] = (s_or(rows[i].get("ファイル名"))?, s_or(rows[i].get("ファイルID"))?);
    }
    Ok(match_files(&files, order, found))
}

/// 隔てた行（held: その行のファイル名〈小文字〉）と幹が同じファイルは、形式を替えたと結ばない（版 3.171.0。一覧・読み〈lists::resolve〉は
/// 全部の行で当てるので、隔てた行と同じ幹のふつうの行は幹が 1 つに決まらず結ばない。それと同じにする。作った後の採点の割れ）。
/// 結ばなかった行は見つからない行へ。隔てた行の幹を返す（同じ幹の新しいファイルも足さない）
fn keep_apart(m: &mut Matched, held: &[String], found: &[Found]) -> Vec<String> {
    let stems: Vec<String> = held.iter().filter(|h| !h.is_empty()).map(|h| stem_ext(h).0).collect();
    let (keep, shared): (Vec<_>, Vec<_>) = m.reformed.iter().partition(|&&(_, fi)| !stems.contains(&stem_ext(&found[fi].file).0));
    m.reformed = keep;
    m.missing.extend(shared.into_iter().map(|(i, _)| i));
    stems
}

/// 名前と形式を一緒に替えたファイル（版 3.173.0。lists::respell_pairs）を、列の並びがこの PC の写しと同じときだけ形式を替えた組へ移す
/// （キー・設備名・表・備考はそのまま＝キーで覚えた書式・ダッシュボードのパネルの設備が外れない）
fn respell(m: &mut Matched, have: &[Value], found: &[Found], same_columns: &dyn Fn(&str, &str) -> bool) {
    let col = |r: &Value, k: &str| r.get(k).filter(|v| truthy(v)).map(py_str).unwrap_or_default();
    let files: Vec<(String, String)> = have.iter().map(|r| (col(r, "ファイル名"), String::new())).collect();
    let names: Vec<String> = have.iter().map(|r| col(r, "設備名")).collect();
    let pairs = crate::lists::respell_pairs(&files, &names, &m.missing, &m.new, found);
    for (i, fi) in pairs {
        let key = have[i].get("キー").filter(|v| truthy(v)).map(py_str).unwrap_or_default();
        if !key.is_empty() && same_columns(&key, &found[fi].file) {
            m.reformed.push((i, fi));
            m.missing.retain(|&x| x != i);
            m.new.retain(|&x| x != fi);
        }
    }
}

/// ファイルの答え（前の版と同じ形。小数の書き方は JSON に任せる。整数の大きさは u64）
fn file_json(f: &Found) -> Value {
    json!({"file": f.file, "equipment": f.equipment, "size": f.size, "mtime": f.mtime})
}

/// view（items・new・error）
fn view(rows: &[Value], found: &[Found], err: &str) -> D<(Vec<Value>, Vec<Value>)> {
    let order = ordered(rows)?;
    let m = if err.is_empty() {
        match_rows(rows, &order, found)?
    } else {
        Matched { linked: vec![], renamed: vec![], reformed: vec![], new: vec![], missing: order.clone() }
    };
    let mut items = vec![];
    for &i in &order {
        let r = &rows[i];
        let hit = m
            .linked
            .iter()
            .find(|(x, _)| *x == i)
            .map(|(_, f)| ("ok", *f))
            .or_else(|| m.renamed.iter().find(|(x, _)| *x == i).map(|(_, f)| ("renamed", *f)))
            .or_else(|| m.reformed.iter().find(|(x, _)| *x == i).map(|(_, f)| ("reformed", *f)));
        let (state, f) = match hit {
            Some((s, f)) => (s, Some(&found[f])),
            None => (if err.is_empty() { "missing" } else { "unknown" }, None),
        };
        let shown = if truthy(r.get("表示").unwrap_or(&Value::Null)) { s_or(r.get("表示"))? } else { "有".into() };
        items.push(json!({
            "id": r.get("id").cloned().unwrap_or(Value::Null), "key": or_empty(r, "キー"), "name": or_empty(r, "設備名"),
            "file": or_empty(r, "ファイル名"), "visible": shown != "無", "table": or_empty(r, "表"), "note": or_empty(r, "備考"),
            "rev": r.get("rev").cloned().unwrap_or(json!(1)), "state": state, "now": f.map(|f| f.file.clone()).unwrap_or_default(),
            "size": f.map(|f| json!(f.size)).unwrap_or(Value::Null), "mtime": f.map(|f| json!(f.mtime)).unwrap_or(Value::Null),
            "updated_at": r.get("updated_at").cloned().unwrap_or(json!("")),
            "updated_by": r.get("updated_by").filter(|v| truthy(v)).cloned().unwrap_or(json!({})),
        }));
    }
    Ok((items, m.new.iter().map(|&fi| file_json(&found[fi])).collect()))
}

/// mark_stale（ageHours は Python の round(…, 1)・0 以下のしきいは言わない）
fn mark_stale(items: &mut [Value], stale_hours: f64, now: f64) {
    for x in items.iter_mut() {
        let age = x["mtime"].as_f64().filter(|m| *m != 0.0).map(|m| (now - m) / 3600.0);
        x["ageHours"] = age.map(|a| json!(crate::aggregate::py_round(a, 1))).unwrap_or(Value::Null);
        x["stale"] = json!(age.is_some_and(|a| stale_hours > 0.0 && a > stale_hours));
    }
}

// ------------------------------------------------------------------ 道
/// 道に要る物（窓の束の材料から）
pub struct Ctx<'a> {
    /// 作業実績の登録の行（置き場のファイルのまま）
    pub rows: &'a [Value],
    /// 作業実績の決まり（一覧の設定の work: folder・pattern・stale_hours）
    pub work: &'a Value,
    /// フォルダの中身（fresh は読み直す。src/lists.rs の覚え）
    pub found: &'a dyn Fn(bool) -> Result<Vec<Found>, String>,
    /// この PC が作業実績の登録を書けるか（access::can_write）
    pub can_edit: bool,
    /// いま（秒。mark_stale）
    pub now: f64,
    /// 新しい行のキー（work_log.new_key: 16 進 12 字。試験は差し替える）
    pub new_key: &'a dyn Fn() -> Option<String>,
    /// 共有のファイルが読めない理由（access::Place::share_problem。一覧の unreadable）
    pub unreadable: Option<String>,
    /// キーの設備のこの PC の写しと、フォルダのファイル（名前）の列の並びが同じか（版 3.173.0。名前と形式を一緒に替えたファイルを
    /// 同じ設備に結ぶ確かめ〈lists::respell_pairs〉。写しが無い・読めないなら false＝結ばない）
    pub same_columns: &'a dyn Fn(&str, &str) -> bool,
    /// キーの設備のファイルを新しいファイル（名前）へ替えるとき、表が空なら置く表の名（版 3.173.0。この PC の写しの DbMirror::table_for。
    /// 同じ書き込みで置く: 別に書くと版が 2 つ上がり、答えの行が古くなる〈作った後の採点の割れ 4〉）
    pub keep_table: &'a dyn Fn(&str, &str) -> Option<String>,
}

/// 行（r）のファイルを file へ替えるとき、表が空なら、この PC が前のファイルで読んでいた表の名（Ctx::keep_table）を入れる
fn keep_table_in(r: &mut Map<String, Value>, file: &str, cx: &Ctx) {
    let key = r.get("キー").filter(|v| truthy(v)).map(py_str).unwrap_or_default();
    if key.is_empty() || r.get("表").is_some_and(truthy) {
        return;
    }
    if let Some(t) = (cx.keep_table)(&key, file) {
        r.insert("表".into(), json!(t));
    }
}

fn of_master(e: MasterError) -> Answer {
    match e {
        MasterError::Error(m) => crate::master_rows::error_answer(&m),
        e => (e.status(), e.payload()),
    }
}

/// 配った設定の古さの時間が数でないときの知らせ（版 3.106.0。束の work の settingsWarn。読めない時間は束が既定に替えてある）
fn settings_warn(work: &Value) -> Value {
    work.get("settingsWarn").cloned().unwrap_or(json!([]))
}

/// 古さの警告の時間（float(stale_hours or 0)）。読めなければ 答えない（製品では 503）
fn stale_of(work: &Value) -> D<f64> {
    let v = &work["stale_hours"];
    if !truthy(v) {
        return Ok(0.0);
    }
    match v {
        Value::Number(n) => n.as_f64().ok_or(Delegate),
        Value::String(s) => pyfmt::py_float(s).map_err(|_| Delegate),
        Value::Bool(b) => Ok(*b as i64 as f64),
        _ => Err(Delegate),
    }
}

/// _master_view（GET の答え。書いた後も）
fn master_view(store: &Store, cx: &Ctx, rows: &[Value], fresh: bool) -> D<Value> {
    let (found, err) = match (cx.found)(fresh) {
        Ok(f) => (f, String::new()),
        Err(e) => (vec![], e),
    };
    let (mut items, new) = view(rows, &found, &err)?;
    mark_stale(&mut items, stale_of(cx.work)?, cx.now);
    let mut out = json!({"folder": cx.work["folder"], "pattern": cx.work["pattern"], "canEdit": cx.can_edit, "shared": store.is_shared(NAME),
              "revision": store.revision(NAME), "staleHours": cx.work["stale_hours"], "settingsWarn": settings_warn(cx.work), "items": items,
              "new": new, "error": err});
    notes(&mut out, cx);
    Ok(out)
}

/// 登録の読めない行の知らせ（版 3.113.0。採点の指摘 6）: 表でない行（一覧から飛ばす）と、一覧には出すが
/// 触れる書きを断る行（字の版・数でない値）を、ほかのマスタの一覧と同じ skipped・unreadable で添える（前は黙って飛ばし、窓は道を中身へ回した）
fn notes(out: &mut Value, cx: &Ctx) {
    let mut all = cx.rows.to_vec();
    crate::row_check::normalize_like_specs(NAME, &mut all);
    let iso = crate::row_check::check(NAME, &all, crate::row_check::fields_of(NAME));
    if let Some(o) = out.as_object_mut() {
        crate::row_check::notes(o, NAME, &all, &iso, cx.unreadable.clone());
    }
}

/// 本文（get_json(force=True)〈silent でない〉 or {}）: 空・読めない本文と表でない真の本文は答えない（前の版は 400 の HTML・500）
fn strict_body(body: &[u8]) -> D<Map<String, Value>> {
    if body.iter().all(|b| b.is_ascii_whitespace()) || crate::master_rows::unreadable(body) || crate::master_rows::split_number(body) {
        return Err(Delegate);
    }
    let v: Value = serde_json::from_slice(body).map_err(|_| Delegate)?;
    match v {
        Value::Object(o) => Ok(o),
        v if !truthy(&v) => Ok(Map::new()),
        _ => Err(Delegate),
    }
}

/// 読む前に正規化した行（repo.work_logs(): 表でない行は飛ばす・版の無い行は 1）
fn normalized(rows: &[Value]) -> Vec<Value> {
    let mut r: Vec<Value> = rows.iter().filter(|x| x.is_object()).cloned().collect();
    normalize_all(&mut r, &SPEC);
    r
}

/// 窓が受ける 6 本を答える（門番は呼ぶ側が通した）。窓が答えない形は None
pub fn handle(store: &Store, route: Route, query: &str, body: &[u8], cx: &Ctx) -> Option<Answer> {
    // 読めない行（row_check）は、読みでは使い、触れる書きだけを断る（前の版と同じ。版 3.108.0。参照先と同じ。隔てると設備が消える）。
    // 版 3.113.0 から窓も同じに読む（表でない行は飛ばして skipped で知らせ、値の並び・表は str() の repr。触れる書きは master_rows の
    // update・delete・prepare が前の版と同じ言葉で断る）。前は読めない行・並びの値が 1 つでもあれば道を全部中身へ回した（採点の指摘 6）
    let q = crate::lotlist::parse_query(query);
    let flag = |k: &str| q.iter().any(|(n, v)| n == k && v == "1");
    let rows = normalized(cx.rows);
    let ok = |v: D<Value>| v.ok().map(|v| (200, v));
    // 書いた後の答え（_master_view）は古さの時間を読む。読めない形は書く前に 答えない（製品では 503）（書いた後に答えないと、書き直しで版が 2 つ上がる）
    // 並びの番号（ordered）も同じ（39 桁を超える並びは 答えない（製品では 503））
    if matches!(route, Route::Scan | Route::Order) && (stale_of(cx.work).is_err() || ordered(&rows).is_err()) {
        return None;
    }
    match route {
        Route::Get => ok(master_view(store, cx, &rows, flag("fresh"))),
        Route::Files => {
            let (found, err) = match (cx.found)(flag("fresh")) {
                Ok(f) => (f, String::new()),
                Err(e) => (vec![], e),
            };
            let (mut items, new) = view(&rows, &found, &err).ok()?;
            if !flag("all") {
                items.retain(|x| x["visible"] == json!(true));
            }
            mark_stale(&mut items, stale_of(cx.work).ok()?, cx.now);
            let mut out = json!({"folder": cx.work["folder"], "pattern": cx.work["pattern"], "canEdit": cx.can_edit,
                              "staleHours": cx.work["stale_hours"], "settingsWarn": settings_warn(cx.work), "items": items, "new": new,
                              "error": err});
            notes(&mut out, cx);
            Some((200, out))
        }
        Route::Scan => {
            let found = match (cx.found)(true) {
                Ok(f) => f,
                Err(e) => return Some((503, json!({"error": e, "kind": "unreachable"}))),
            };
            let r = store.write(NAME, |have, stamp| {
                // 表でない行は書かない・読めない行は隔てる（版 3.108.0。前の版と同じ）。隔てた行には結ばず、
                // その行のファイルも新しい設備として足さない（行はそのまま書き戻す）
                let iso = crate::master_rows::prepare(have, &SPEC)?;
                // 名前でも、ファイルID でも（名前を変えたファイル）当たれば足さない（版 3.108.0 の作った後の採点の割れ 6）
                let bad: Vec<&Map<String, Value>> = iso.iter().filter_map(|(i, _, _)| have[*i].as_object()).collect();
                let held: Vec<String> =
                    bad.iter().map(|o| o.get("ファイル名").filter(|v| truthy(v)).map(py_str).unwrap_or_default().to_lowercase()).collect();
                let fids: Vec<String> = bad.iter().filter_map(|o| o.get("ファイルID").filter(|v| truthy(v)).map(py_str)).collect();
                let good: Vec<usize> = (0..have.len()).filter(|i| !crate::row_check::is_isolated(&iso, *i)).collect();
                let mut m = match_rows(have, &good, &found).map_err(|_| MasterError::Error("行の形が変わりました".into()))?;
                let held_stems = keep_apart(&mut m, &held, &found);
                respell(&mut m, have, &found, cx.same_columns);
                m.new.retain(|&fi| {
                    !held.contains(&found[fi].file.to_lowercase())
                        && !held_stems.contains(&stem_ext(&found[fi].file).0)
                        && !fids.iter().any(|x| same_fid(&found[fi].fid, x))
                });
                let key = || (cx.new_key)().ok_or_else(|| MasterError::Error("新しいキーを作れません（乱数を取れない）".into()));
                let missing: Vec<Value> = m.missing.iter().map(|&i| have[i].get("設備名").cloned().unwrap_or(Value::Null)).collect();
                let (mut renamed, mut reformed) = (vec![], vec![]);
                for &(i, fi) in m.linked.iter().chain(&m.renamed).chain(&m.reformed) {
                    let f = &found[fi];
                    let r = have[i].as_object_mut().ok_or_else(|| MasterError::Error("行の形が違います".into()))?;
                    let mut changed = false;
                    if r.get("ファイル名") != Some(&json!(f.file)) {
                        // 形式を替えて結んだ行（版 3.171.0）は別に知らせる（キー・設備名・表・備考・並びはそのまま。ファイル名とファイルID だけ書き直す）
                        let to = if m.reformed.contains(&(i, fi)) { &mut reformed } else { &mut renamed };
                        to.push(json!({"id": r.get("id").cloned().unwrap_or(Value::Null), "name": r.get("設備名").cloned().unwrap_or(Value::Null),
                                       "from": r.get("ファイル名").cloned().unwrap_or(Value::Null), "to": f.file}));
                        keep_table_in(r, &f.file, cx);
                        r.insert("ファイル名".into(), json!(f.file));
                        changed = true;
                    }
                    let have_fid = r.get("ファイルID").filter(|v| truthy(v)).map(py_str).unwrap_or_default();
                    if !f.fid.is_empty() && !same_fid(&have_fid, &f.fid) {
                        r.insert("ファイルID".into(), json!(f.fid));
                        changed = true;
                    }
                    if !r.get("キー").is_some_and(truthy) {
                        r.insert("キー".into(), json!(key()?));
                        changed = true;
                    }
                    if changed {
                        let rev = r.get("rev").map(|v| py_int(v).ok_or_else(|| MasterError::Error("版が読めません".into()))).transpose()?.unwrap_or(1);
                        r.insert("rev".into(), json!(rev + 1));
                        stamped(r, stamp);
                    }
                }
                let mut added = vec![];
                for &fi in &m.new {
                    let f = &found[fi];
                    let mut row = Map::new();
                    row.insert("id".into(), json!(next_id(have)));
                    row.insert("キー".into(), json!(key()?));
                    for (k, v) in [("設備名", &f.equipment), ("ファイル名", &f.file), ("ファイルID", &f.fid)] {
                        row.insert(k.into(), json!(v));
                    }
                    row.insert("表示".into(), json!("有"));
                    row.insert("表".into(), json!(""));
                    row.insert("備考".into(), json!(""));
                    row.insert("rev".into(), json!(1));
                    stamped(&mut row, stamp);
                    added.push(row.get("設備名").cloned().unwrap_or(Value::Null));
                    have.push(Value::Object(row));
                }
                // 書いた後の一覧（_master_view は repo.work_logs() で組む: 作業実績の登録は読めない行も一覧に出す〈row_check::FILTERED に無い〉。
                // 版 3.113.0 の前は隔てた行を除いていた〈読めない行があれば道を中身へ回したので出なかった〉）
                let now: Vec<Value> = have.iter().filter(|r| r.is_object()).cloned().collect();
                Ok((added, renamed, reformed, missing, now))
            });
            match r {
                Err(e) => Some(of_master(e)),
                Ok((added, renamed, reformed, missing, now_rows)) => {
                    let mut v = master_view(store, cx, &normalized(&now_rows), false).ok()?;
                    v["result"] =
                        json!({"added": added, "renamed": renamed, "reformed": reformed, "missing": missing, "files": found.len()});
                    Some((200, v))
                }
            }
        }
        Route::Order => {
            let data = strict_body(body).ok()?;
            let keys = match data.get("keys") {
                Some(Value::Array(a)) if !a.is_empty() => a,
                _ => return Some((400, json!({"error": "並べるキー（keys）がありません。", "kind": "error", "type": "ValueError"}))),
            };
            let mut ks = vec![];
            for k in keys {
                ks.push(match k {
                    Value::Array(_) | Value::Object(_) => return None,
                    k => py_str(k),
                });
            }
            order_numbers(&rows, &ks).ok()?; // 窓が読めない並びの番号は書く前に答えない
            let r = store.write(NAME, |have, stamp| {
                // 隔てた行は並べず、そのまま書き戻す（版 3.108.0。前の版と同じ）
                let iso = crate::master_rows::prepare(have, &SPEC)?;
                let good: Vec<usize> = (0..have.len()).filter(|i| !crate::row_check::is_isolated(&iso, *i)).collect();
                let sub: Vec<Value> = good.iter().map(|&i| have[i].clone()).collect();
                let plan = order_numbers(&sub, &ks).map_err(|_| MasterError::Error("行の形が変わりました".into()))?;
                for (j, n) in plan {
                    let i = good[j];
                    let cur = s_or(have[i].get("並び")).map_err(|_| MasterError::Error("並びが読めません".into()))?;
                    if cur != n {
                        let r = have[i].as_object_mut().ok_or_else(|| MasterError::Error("行の形が違います".into()))?;
                        r.insert("並び".into(), json!(n));
                        let rev = r
                            .get("rev")
                            .map(|v| py_int(v).ok_or_else(|| MasterError::Error("版が読めません".into())))
                            .transpose()?
                            .unwrap_or(1);
                        r.insert("rev".into(), json!(rev + 1));
                        stamped(r, stamp);
                    }
                }
                Ok(have.iter().filter(|r| r.is_object()).cloned().collect::<Vec<_>>())
            });
            match r {
                Err(e) => Some(of_master(e)),
                Ok(now_rows) => ok(master_view(store, cx, &normalized(&now_rows), false)),
            }
        }
        Route::Update(id) => {
            // base_rev() は本文を silent で読む（読めなければ確かめない）。続いて本文を get_json(force=True) で読む
            let parsed = crate::master_rows::py_body(body)?;
            let base = base_rev(&parsed, query);
            let mut data = strict_body(body).ok()?;
            data.remove("base_rev");
            if let Some(name) = data.get("ファイル名").cloned() {
                let want = match &name {
                    Value::Array(_) | Value::Object(_) => return None,
                    v => py_str(v),
                };
                let found = match (cx.found)(true) {
                    Ok(f) => f,
                    Err(e) => {
                        let kind = if e.starts_with("ファイル名の決まり") { "ValueError" } else { "FolderError" };
                        return Some((400, json!({"error": e, "kind": "error", "type": kind})));
                    }
                };
                let Some(f) = found.iter().find(|x| x.file.to_lowercase() == want.to_lowercase()) else {
                    return Some((
                        400,
                        json!({"error": format!("「{want}」はフォルダにありません。"), "kind": "error", "type": "ValueError"}),
                    ));
                };
                data.insert("ファイル名".into(), json!(f.file));
                data.insert("ファイルID".into(), json!(f.fid));
            }
            // work_log_update: 決めた列だけ（キーは変えない）・表示は「無」か「有」・設備名は空にできない
            let mut d = Map::new();
            for (k, v) in &data {
                if FIELDS.contains(&k.as_str()) && k != "キー" {
                    // 並び・表は本文の門が断る（body_rules.TYPES。版 3.106.0）。ここで見るのは大きな数だけ
                    if !crate::master_rows::num_plain(v) {
                        return None;
                    }
                    d.insert(k.clone(), v.clone());
                }
            }
            if let Some(v) = d.get("表示").cloned() {
                d.insert("表示".into(), json!(if pyfmt::strip(&py_str(&v)) == "無" { "無" } else { "有" }));
            }
            if d.contains_key("設備名") && crate::master_rows::clean(d.get("設備名")).is_empty() {
                return Some(of_master(MasterError::Invalid("設備名を入れてください。".into())));
            }
            // 結ぶファイルを替えた（「結ぶファイル」で選び直した）: 表が空なら前のファイルで読んでいた表の名を同じ書き込みで置く（版 3.173.0）
            let want_id = py_str(&crate::held::int_value(&id));
            let cur = cx.rows.iter().find(|r| r.get("id").is_some_and(|x| py_str(x) == want_id)).and_then(Value::as_object);
            if let (Some(file), Some(cur)) = (d.get("ファイル名").map(py_str), cur) {
                let mut r = cur.clone();
                let same = r.get("ファイル名").is_some_and(|x| py_str(x).to_lowercase() == file.to_lowercase());
                if !same && !d.get("表").or(r.get("表")).is_some_and(truthy) {
                    r.insert("表".into(), json!(""));
                    keep_table_in(&mut r, &file, cx);
                    if let Some(t) = r.get("表").filter(|t| truthy(t)) {
                        d.insert("表".into(), t.clone());
                    }
                }
            }
            match crate::master_rows::update(store, &SPEC, &id, &d, base, &crate::master_rows::no_check) {
                Ok(row) => Some((200, row)),
                Err(e) => Some(of_master(e)),
            }
        }
        Route::Delete(id) => {
            let parsed = crate::master_rows::py_body(body)?;
            let base = base_rev(&parsed, query);
            match crate::master_rows::delete(store, &SPEC, &id, base) {
                Ok(()) => Some((200, json!({"status": "deleted", "id": crate::held::int_value(&id)}))),
                Err(e) => Some(of_master(e)),
            }
        }
    }
}

/// 新しい行のキー（work_log.new_key: uuid4 の 16 進の頭 12 字）。乱数を取れなければ None
pub fn new_key() -> Option<String> {
    let mut b = [0u8; 6];
    getrandom::fill(&mut b).ok()?;
    Some(b.iter().map(|x| format!("{x:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routes_and_ids_are_like_python() {
        assert_eq!(route_of("PUT", "/api/masters/worklog/１"), Some(Route::Update(PyInt::Small(1))));
        assert_eq!(route_of("DELETE", "/api/masters/worklog/0001"), Some(Route::Delete(PyInt::Small(1))));
        assert_eq!(route_of("PUT", "/api/masters/worklog/order"), Some(Route::Order));
        assert_eq!(route_of("PUT", "/api/masters/worklog/-1"), None);
        assert_eq!(
            route_of("PUT", "/api/masters/worklog/99999999999999999999"),
            Some(Route::Update(PyInt::Big("99999999999999999999".into()))),
            "i64 に入らない id も桁のまま（版 3.108.0）"
        );
        assert_eq!(route_of("DELETE", "/api/masters/worklog/order"), None);
        assert_eq!(route_of("GET", "/api/worklog/files"), Some(Route::Files));
    }

    #[test]
    fn relink_cases_match_the_table() {
        // 版 3.171.0: 行とファイルの結び方（名前・ファイルID・形式を替えた）を、人が書いた事例の表と突き合わせる
        let p = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../program/tests/fixtures/relink_cases.json");
        let v: Value = serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap();
        let named = |x: &Value| match x {
            Value::Array(a) => (a[0].as_str().unwrap().to_string(), a[1].as_str().unwrap().to_string()),
            x => (x.as_str().unwrap().to_string(), String::new()),
        };
        for c in v["cases"].as_array().unwrap() {
            let rows: Vec<Value> =
                c["rows"].as_array().unwrap().iter().map(named).map(|(f, id)| json!({"ファイル名": f, "ファイルID": id})).collect();
            let found: Vec<Found> = c["found"]
                .as_array()
                .unwrap()
                .iter()
                .map(named)
                .map(|(file, fid)| Found { file, fid, equipment: String::new(), size: 0, mtime: 0.0 })
                .collect();
            // held: 隔てた行（読めない行。「探す」は結ばず、その幹のファイルも足さない）の並びの番号
            let held: Vec<usize> =
                c["held"].as_array().map(|a| a.iter().map(|x| x.as_u64().unwrap() as usize).collect()).unwrap_or_default();
            let order: Vec<usize> = (0..rows.len()).filter(|i| !held.contains(i)).collect();
            let mut m = match_rows(&rows, &order, &found).ok().unwrap();
            let held_names: Vec<String> = held.iter().map(|&i| rows[i]["ファイル名"].as_str().unwrap().to_lowercase()).collect();
            keep_apart(&mut m, &held_names, &found);
            // 読み（lists::resolve。全部の行で当てる）が当てるファイルは、「探す」が結ぶファイルと同じ（読みと探すで食い違わない）
            for &i in &order {
                let scan = m.linked.iter().chain(&m.renamed).chain(&m.reformed).find(|x| x.0 == i).map(|x| found[x.1].file.clone());
                let read = crate::lists::resolve(&rows, i, "", &found).map(|p| p.file_name().unwrap().to_string_lossy().to_string());
                assert_eq!(read, scan, "{}: {} 行目の読みと探す", c["name"], i);
            }
            let file = |i: usize| rows[i]["ファイル名"].as_str().unwrap().to_string();
            let pairs = |ps: &[(usize, usize)]| json!(ps.iter().map(|&(i, f)| json!([file(i), found[f].file])).collect::<Vec<_>>());
            let got = json!({
                "linked": pairs(&m.linked), "renamed": pairs(&m.renamed), "reformed": pairs(&m.reformed),
                "missing": m.missing.iter().map(|&i| file(i)).collect::<Vec<_>>(),
                "new": m.new.iter().map(|&f| found[f].file.clone()).collect::<Vec<_>>(),
            });
            assert_eq!(got, c["want"], "{}", c["name"]);
        }
    }

    #[test]
    fn respell_cases_match_the_table() {
        // 版 3.173.0: 名前と形式を一緒に替えたファイルを「探す」が同じ設備に結ぶ（respell）を、人が書いた事例の表（relink_cases.json の respell）と突き合わせる
        let p = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../program/tests/fixtures/relink_cases.json");
        let v: Value = serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap();
        let strs = |x: &Value| -> Vec<String> { x.as_array().unwrap().iter().map(|s| s.as_str().unwrap().to_string()).collect() };
        for c in v["respell"].as_array().unwrap() {
            // 行はファイル名か [ファイル名, 設備名]
            let rows: Vec<Value> = c["rows"]
                .as_array()
                .unwrap()
                .iter()
                .enumerate()
                .map(|(i, r)| {
                    let (f, n) = match r {
                        Value::Array(a) => (a[0].clone(), a[1].clone()),
                        f => (f.clone(), json!("")),
                    };
                    json!({"ファイル名": f, "設備名": n, "ファイルID": "", "キー": format!("k{i}")})
                })
                .collect();
            let found: Vec<Found> = strs(&c["found"])
                .into_iter()
                .map(|file| Found { file, fid: String::new(), equipment: String::new(), size: 0, mtime: 0.0 })
                .collect();
            let same = strs(&c["same"]);
            let order: Vec<usize> = (0..rows.len()).collect();
            let mut m = match_rows(&rows, &order, &found).ok().unwrap();
            respell(&mut m, &rows, &found, &|key, file| key.starts_with('k') && same.iter().any(|s| s == file));
            let file = |i: usize| rows[i]["ファイル名"].as_str().unwrap().to_string();
            let got = json!({
                "reformed": m.reformed.iter().map(|&(i, f)| json!([file(i), found[f].file])).collect::<Vec<_>>(),
                "missing": m.missing.iter().map(|&i| file(i)).collect::<Vec<_>>(),
                "new": m.new.iter().map(|&f| found[f].file.clone()).collect::<Vec<_>>(),
            });
            assert_eq!(got, c["want"], "{}", c["name"]);
        }
    }

    #[test]
    fn rows_without_a_key_keep_their_own_numbers() {
        let rows = vec![
            json!({"キー": "a1", "並び": "1"}),
            json!({"キー": "b1", "並び": "2"}),
            json!({"キー": null, "並び": "3"}),
            json!({"並び": "4"}),
        ];
        let got: Vec<(usize, String)> = order_numbers(&rows, &["b1".into(), "a1".into()]).ok().unwrap();
        assert_eq!(got, vec![(1, "1".into()), (0, "2".into()), (2, "3".into()), (3, "4".into())]);
        // 並びの番号: 全角・前後の空白は読む、2.0・true は番号なし（後ろ）
        let rows = vec![json!({"並び": 2.0}), json!({"並び": " ２ "}), json!({"並び": true}), json!({"並び": "1"})];
        assert_eq!(ordered(&rows).ok().unwrap(), vec![3, 1, 0, 2]);
    }
}

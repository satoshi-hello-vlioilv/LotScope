//! 数えるときのパネル（今の画面の dashboard.js の asked と、dashboard-filter.js の merge・slice・sliceHits と同じ決まり）。
//!
//! 組んだパネルに、帯のスライサー（ダッシュボード全体の期間・設備）・この PC のパネルの絞り込み（quick）・パネルのスライサーの選び（pick）を
//! 重ねて、問い合わせ（POST /api/dashboard/query）に渡すパネルを作る。覚え（tpa.dash.v1）を書き替える関数（set_slice など）も、
//! 今の画面の setSlice と同じ決まり（空の物を消す・何も無ければダッシュボードの項を消す）でここに置く。

use serde_json::{json, Map, Value};

fn arr(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or(&[])
}

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

/// JS の真偽（undefined・null・false・0・""・NaN は偽）。
pub fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0. && !f.is_nan()),
        Value::String(t) => !t.is_empty(),
        _ => true,
    }
}

/// `x.n || 7`（JS と同じく、偽の n は 7）。
fn n_or_7(per: &Value) -> Value {
    if truthy(&per["n"]) {
        per["n"].clone()
    } else {
        json!(7)
    }
}

/// 期間を組んでいるか（`o.period && o.period.kind`）。
fn has_period(o: &Value) -> bool {
    truthy(&o["period"]) && truthy(&o["period"]["kind"])
}

/// パネルの数える元（合わせた表はまとまり・合わせたデータは側・ほかはパネル自身）。
pub(super) fn parts(p: &Value) -> Vec<&Value> {
    if s(p, "visual") == "board" {
        arr(&p["groups"]).iter().collect()
    } else if truthy(&p["link"]) {
        arr(&p["link"]["sides"]).iter().collect()
    } else {
        vec![p]
    }
}

fn parts_mut(x: &mut Value) -> Vec<&mut Value> {
    if s(x, "visual") == "board" {
        x["groups"].as_array_mut().map(|a| a.iter_mut().collect()).unwrap_or_default()
    } else if truthy(&x["link"]) {
        x["link"]["sides"].as_array_mut().map(|a| a.iter_mut().collect()).unwrap_or_default()
    } else {
        vec![x]
    }
}

/// スライサーがそのパネルに効くか → (期間, 設備)。sl はこのダッシュボードの選び（{period, equips, set}。無ければ Null）。
pub fn hits(p: &Value, sl: &Value, can_equip: &dyn Fn(&str) -> bool) -> (bool, bool) {
    if !truthy(sl) || truthy(&p["noslice"]) {
        return (false, false);
    }
    let per = has_period(sl);
    let eq = !arr(&sl["equips"]).is_empty();
    let ps = parts(p);
    let period = per && ps.iter().any(|o| has_period(o));
    let equip = eq
        && if s(p, "visual") == "board" {
            let col = p["rows"]["column"].as_str().filter(|c| !c.is_empty()).unwrap_or("@equip");
            col == "@equip"
        } else {
            ps.iter().any(|o| can_equip(s(o, "source")))
        };
    (period, equip)
}

/// 帯のスライサーをパネルに当てる（当たらなければ p のまま）。
pub fn slice(p: &Value, sl: &Value, can_equip: &dyn Fn(&str) -> bool) -> Value {
    let (hp, he) = hits(p, sl, can_equip);
    if !hp && !he {
        return p.clone();
    }
    let per = &sl["period"];
    let picked: Vec<Value> = arr(&sl["equips"]).to_vec();
    let set_per = |o: &mut Value| {
        if !hp || !has_period(o) {
            return;
        }
        let column = o["period"]["column"].clone();
        o["period"] = if s(per, "kind") == "range" {
            let to = if truthy(&per["to"]) { per["to"].clone() } else { per["from"].clone() };
            json!({"column": column, "kind": "range", "from": per["from"], "to": to})
        } else {
            json!({"column": column, "kind": per["kind"], "n": n_or_7(per)})
        };
    };
    // 設備はスライサーで「絞る」だけ（パネルが設備を選んでいなければ、選んだ設備の計）
    let set_eq = |o: &mut Value| {
        if !he {
            return;
        }
        let own: Vec<Value> = arr(&o["equips"]).to_vec();
        if own.is_empty() && !truthy(&o["esplit"]) && !truthy(&o["egroup"]) {
            o["esplit"] = json!("sum");
        }
        let mut eq: Vec<Value> = if own.is_empty() { picked.clone() } else { own.into_iter().filter(|e| picked.contains(e)).collect() };
        if eq.is_empty() {
            eq = vec![json!("（スライサーの設備に当たりません）")];
        }
        o["equips"] = Value::Array(eq);
    };
    let mut x = p.clone();
    if s(&x, "visual") == "board" {
        for g in parts_mut(&mut x) {
            set_per(g);
        }
        set_eq(&mut x);
    } else if truthy(&x["link"]) {
        for sd in parts_mut(&mut x) {
            set_per(sd);
            if can_equip(s(sd, "source")) {
                set_eq(sd);
            }
        }
    } else {
        set_per(&mut x);
        set_eq(&mut x);
    }
    x
}

/// この PC のパネルの絞り込み（{filters, equips, period}）が空か。
pub fn quick_empty(q: &Value) -> bool {
    !truthy(q) || (arr(&q["filters"]).is_empty() && arr(&q["equips"]).is_empty() && !has_period(q))
}

/// 組んだパネル＋この PC の絞り込み → 数えるときのパネル。
pub fn merge(p: &Value, q: &Value) -> Value {
    if quick_empty(q) {
        return p.clone();
    }
    let mut x = p.clone();
    if !arr(&q["equips"]).is_empty() {
        x["equips"] = q["equips"].clone();
    }
    let mut fs: Vec<Value> = arr(&x["filters"]).to_vec();
    fs.extend(arr(&q["filters"]).iter().cloned());
    x["filters"] = Value::Array(fs);
    if s(&x, "visual") != "board" && has_period(q) {
        x["period"] = json!({"column": q["period"]["column"], "kind": q["period"]["kind"], "n": n_or_7(&q["period"])});
    }
    x
}

/// スライサーのパネルの列（行の段 1 つ目）。
fn pick_column(sp: &Value) -> &str {
    arr(&sp["body"]["rows"]).first().map(|r| s(r, "column")).unwrap_or("")
}

/// p を絞るスライサーのパネルの条件 → [(データ, 条件)]（同じデータ・選んだ値があるもの）。picks はこのダッシュボードの pick（id → 値）。
pub fn pick_filters(panels: &[Value], p: &Value, picks: &Value) -> Vec<(String, Value)> {
    panels
        .iter()
        .filter(|sp| s(sp, "visual") == "slicer" && sp["id"] != p["id"] && !pick_column(sp).is_empty())
        .filter_map(|sp| {
            let vals = arr(&picks[s(sp, "id")]);
            (!vals.is_empty()).then(|| {
                let value = serde_json::to_string(vals).unwrap_or_default();
                (s(sp, "source").to_string(), json!({"column": pick_column(sp), "op": "in", "value": value}))
            })
        })
        .collect()
}

/// パネルのスライサーの選びを当てる（合わせた表はまとまりごと・合わせたデータは同じデータの側だけ）。
pub fn with_picks(p: &Value, fs: &[(String, Value)]) -> Value {
    if fs.is_empty() || truthy(&p["noslice"]) {
        return p.clone();
    }
    let mut x = p.clone();
    for o in parts_mut(&mut x) {
        let mine: Vec<Value> = fs.iter().filter(|(src, _)| src == s(o, "source")).map(|(_, f)| f.clone()).collect();
        if !mine.is_empty() {
            let mut all: Vec<Value> = arr(&o["filters"]).to_vec();
            all.extend(mine);
            o["filters"] = Value::Array(all);
        }
    }
    x
}

/// 覚え（tpa.dash.v1）の中の、ダッシュボード id の項。
pub fn of<'a>(memo: &'a Value, key: &str, id: &str) -> &'a Value {
    &memo[key][id]
}

/// 帯のスライサーがこのパネルに効く選び（パネルが「スライサーに従わない」・帯を出さない設定なら Null）。
pub fn slice_of<'a>(p: &Value, slice: &'a Value, off: bool) -> &'a Value {
    static NULL: Value = Value::Null;
    if truthy(&p["noslice"]) || off {
        &NULL
    } else {
        slice
    }
}

/// 数えるときのパネル（組んだパネル＋スライサー＋この PC のパネルの絞り込み＋パネルのスライサーの選び）。
pub struct Ask<'a> {
    pub panels: &'a [Value],
    /// このダッシュボードの帯のスライサーの選び・pick・quick（覚えの項。無ければ Null）
    pub slice: &'a Value,
    pub picks: &'a Value,
    pub quick: &'a Value,
    /// 稼働のガントの横の範囲（この PC の見え方 gwin）
    pub win: &'a Value,
    /// ロットの流れの色分け（この PC の見え方 lcolor）
    pub color: &'a Value,
    /// 帯を出さない（効きもしない）
    pub off: bool,
    pub can_equip: &'a dyn Fn(&str) -> bool,
}

impl Ask<'_> {
    pub fn asked(&self, p: &Value) -> Value {
        let sliced = slice(p, slice_of(p, self.slice, self.off), self.can_equip);
        let merged = merge(&sliced, &self.quick[s(p, "id")]);
        let seen = super::win::with_view(&with_picks(&merged, &pick_filters(self.panels, p, self.picks)), self.win);
        super::link::with_calc(super::lotflow::face::with_color(&seen, self.color, false))
    }

    /// 帯のスライサーがこのパネルに効くか → (期間, 設備)。
    pub fn hit(&self, p: &Value) -> (bool, bool) {
        hits(p, slice_of(p, self.slice, self.off), self.can_equip)
    }

    /// このパネルを絞っているパネルのスライサーの選び → [(列, 値)]（picksOn）。
    pub fn picks_on(&self, p: &Value) -> Vec<(String, Vec<String>)> {
        if truthy(&p["noslice"]) {
            return Vec::new();
        }
        let srcs: Vec<&str> = parts(p).iter().map(|o| s(o, "source")).collect();
        pick_filters(self.panels, p, self.picks)
            .into_iter()
            .filter(|(src, _)| srcs.contains(&src.as_str()))
            .map(|(_, f)| {
                let vals: Vec<String> = serde_json::from_str(s(&f, "value")).unwrap_or_default();
                (s(&f, "column").to_string(), vals)
            })
            .collect()
    }

    /// スライサーが効くパネルの数。
    pub fn hit_count(&self) -> usize {
        self.panels
            .iter()
            .filter(|p| {
                let (a, b) = hits(p, self.slice, self.can_equip);
                a || b
            })
            .count()
    }
}

/// パネルが組んだ期間（合わせた表は期間を組んだ最初のまとまり。無ければ None）。
pub fn own_period(p: &Value) -> Option<&Value> {
    parts(p).into_iter().find(|o| has_period(o)).map(|o| &o["period"])
}

/// 月を n か月前へ（今月 0・先月 1・n か月前）。
pub fn period_back(k: i64) -> Value {
    match k {
        k if k <= 0 => json!({"kind": "this_month"}),
        1 => json!({"kind": "last_month"}),
        k => json!({"kind": "month", "n": k}),
    }
}

/// 今月から何か月前か（今月 0・先月 1・n か月前 n。月でなければ None）。
pub fn back_of(per: &Value) -> Option<i64> {
    if !has_period_kind(per) {
        return None;
    }
    match s(per, "kind") {
        "this_month" => Some(0),
        "last_month" => Some(1),
        "month" => Some(per["n"].as_i64().filter(|n| *n != 0).unwrap_or(1)),
        _ => None,
    }
}

fn has_period_kind(per: &Value) -> bool {
    truthy(per) && truthy(&per["kind"])
}

/// 覚えのダッシュボードの項を書き替える（setSlice・setQuick・setPick の共通: 空なら項を消し、何も無ければ key ごと空の物にする）。
pub fn put(memo: &Value, key: &str, id: &str, v: Option<Value>) -> Value {
    let mut m = if memo.is_object() { memo.clone() } else { json!({}) };
    let mut all: Map<String, Value> = m[key].as_object().cloned().unwrap_or_default();
    match v {
        Some(v) => {
            all.insert(id.to_string(), v);
        }
        None => {
            all.remove(id);
        }
    }
    m[key] = Value::Object(all);
    m
}

/// 帯のスライサーの選びを替える（setSlice: 期間・設備の空の物は消し、期間・設備・まとめ方のどれも無ければ項を消す）。
pub fn set_slice(memo: &Value, id: &str, v: &Value) -> Value {
    let mut x: Map<String, Value> = v.as_object().cloned().unwrap_or_default();
    if !has_period_kind(&x.get("period").cloned().unwrap_or(Value::Null)) {
        x.remove("period");
    }
    if x.get("equips").map(arr).is_none_or(<[Value]>::is_empty) {
        x.remove("equips");
    }
    let keep = ["period", "equips", "set"].iter().any(|k| x.get(*k).is_some_and(truthy));
    put(memo, "slice", id, keep.then_some(Value::Object(x)))
}

/// 押した札の操作（今の画面の data-ds-* の押下と同じ）。
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    /// 期間の札（"" は組んだまま）
    Period(String),
    /// 月を送る（1 は前の月・-1 は次の月）
    Back(i64),
    /// 設備: すべて
    All,
    /// 設備グループの札（選んでいれば外す）
    Group(String),
    /// × 外す（まとめ方 set だけ残す）
    Clear,
}

/// 帯の操作 → 新しい選び（setSlice に渡す前の物）。groups はまとめ方の設備グループ（model::dash::equip_groups）。
pub fn act(sl: &Value, a: &Act, groups: &[(String, Vec<String>)]) -> Value {
    let mut x = if sl.is_object() { sl.clone() } else { json!({}) };
    match a {
        Act::Period(k) => {
            x["period"] = if k.is_empty() {
                Value::Null
            } else if k == "days" {
                json!({"kind": k, "n": 7})
            } else {
                json!({"kind": k})
            };
        }
        Act::Back(d) => {
            let k0 = back_of(&sl["period"]).unwrap_or(0);
            x["period"] = period_back((k0 + d).max(0));
        }
        Act::All => x["equips"] = json!([]),
        Act::Group(name) => {
            let cur: Vec<&str> = arr(&sl["equips"]).iter().filter_map(Value::as_str).collect();
            let g = groups.iter().find(|(n, _)| n == name);
            let on = g.is_some_and(|(_, m)| cur.len() == m.len() && m.iter().all(|e| cur.contains(&e.as_str())));
            x["equips"] = match g {
                Some((_, m)) if !on => json!(m),
                _ => json!([]),
            };
        }
        Act::Clear => {
            let mut o = json!({});
            if !sl["set"].is_null() {
                o["set"] = sl["set"].clone();
            }
            return o;
        }
    }
    x
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eq_all(_: &str) -> bool {
        true
    }
    fn eq_lot(src: &str) -> bool {
        src == "lot"
    }

    #[test]
    fn slice_period_only_hits_panels_with_a_period() {
        let sl = json!({"period": {"kind": "today"}});
        let kpi = json!({"id": "a", "visual": "kpi", "source": "lot", "period": {"column": "発生日", "kind": "days", "n": 30}});
        let wip = json!({"id": "b", "visual": "kpi", "source": "wip"});
        assert_eq!(hits(&kpi, &sl, &eq_lot), (true, false));
        assert_eq!(hits(&wip, &sl, &eq_lot), (false, false));
        assert_eq!(slice(&kpi, &sl, &eq_lot)["period"], json!({"column": "発生日", "kind": "today", "n": 7}));
        assert_eq!(slice(&wip, &sl, &eq_lot), wip);
        let range = json!({"period": {"kind": "range", "from": "2026-10-01"}});
        assert_eq!(
            slice(&kpi, &range, &eq_lot)["period"],
            json!({"column": "発生日", "kind": "range", "from": "2026-10-01", "to": "2026-10-01"})
        );
    }

    #[test]
    fn slice_equips_narrow_or_sum() {
        let sl = json!({"equips": ["A", "B"]});
        let bare = json!({"id": "a", "visual": "bars", "source": "lot"});
        let own = json!({"id": "b", "visual": "bars", "source": "lot", "equips": ["B", "C"]});
        let off = json!({"id": "c", "visual": "bars", "source": "lot", "equips": ["C"]});
        let x = slice(&bare, &sl, &eq_all);
        assert_eq!((x["esplit"].clone(), x["equips"].clone()), (json!("sum"), json!(["A", "B"])));
        assert_eq!(slice(&own, &sl, &eq_all)["equips"], json!(["B"]));
        assert_eq!(slice(&off, &sl, &eq_all)["equips"], json!(["（スライサーの設備に当たりません）"]));
        // 合わせた表は行の段が設備のときだけ
        let board = json!({"id": "d", "visual": "board", "rows": {"column": "不良名"}, "groups": [{"source": "lot"}]});
        assert_eq!(hits(&board, &sl, &eq_all), (false, false));
        // スライサーに従わない
        assert_eq!(hits(&json!({"noslice": true, "source": "lot"}), &sl, &eq_all), (false, false));
    }

    #[test]
    fn merge_and_picks() {
        let p = json!({"id": "a", "visual": "bars", "source": "lot", "filters": [{"column": "x", "op": "eq", "value": "1"}]});
        let q = json!({"equips": ["A"], "filters": [{"column": "y", "op": "in", "value": "[\"2\"]"}], "period": {"column": "日", "kind": "today"}});
        let m = merge(&p, &q);
        assert_eq!(m["filters"].as_array().unwrap().len(), 2);
        assert_eq!(m["period"], json!({"column": "日", "kind": "today", "n": 7}));
        assert_eq!(merge(&p, &json!({})), p);
        let panels = vec![p.clone(), json!({"id": "s", "visual": "slicer", "source": "lot", "body": {"rows": [{"column": "合金"}]}})];
        let fs = pick_filters(&panels, &p, &json!({"s": ["A1100"]}));
        assert_eq!(fs, vec![("lot".to_string(), json!({"column": "合金", "op": "in", "value": "[\"A1100\"]"}))]);
        assert_eq!(with_picks(&p, &fs)["filters"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn acts_follow_set_slice() {
        let gs = vec![("CR ライン".to_string(), vec!["CR1".to_string(), "CR2".to_string()])];
        let memo = json!({"id": "1"});
        let m = set_slice(&memo, "1", &act(&Value::Null, &Act::Period("today".into()), &gs));
        assert_eq!(m["slice"]["1"], json!({"period": {"kind": "today"}}));
        let sl = m["slice"]["1"].clone();
        let m = set_slice(&m, "1", &act(&sl, &Act::Group("CR ライン".into()), &gs));
        assert_eq!(m["slice"]["1"]["equips"], json!(["CR1", "CR2"]));
        // 同じグループをもう一度押すと外れる
        let sl = m["slice"]["1"].clone();
        let m2 = set_slice(&m, "1", &act(&sl, &Act::Group("CR ライン".into()), &gs));
        assert!(m2["slice"]["1"].get("equips").is_none());
        // 月を送る: 何も無い → 前の月（先月）→ さらに前（2 か月前）→ 次の月
        let m = set_slice(&memo, "1", &act(&Value::Null, &Act::Back(1), &gs));
        assert_eq!(m["slice"]["1"]["period"], json!({"kind": "last_month"}));
        let m = set_slice(&m, "1", &act(&m["slice"]["1"], &Act::Back(1), &gs));
        assert_eq!(m["slice"]["1"]["period"], json!({"kind": "month", "n": 2}));
        let m = set_slice(&m, "1", &act(&m["slice"]["1"], &Act::Back(-1), &gs));
        assert_eq!(m["slice"]["1"]["period"], json!({"kind": "last_month"}));
        // × 外す: 項ごと消える
        let m = set_slice(&m, "1", &act(&m["slice"]["1"], &Act::Clear, &gs));
        assert!(m["slice"].get("1").is_none());
        assert_eq!(m["id"], json!("1"));
    }
}

//! スライサーの面（今の画面の dashboard-slicer.js の pickHtml・calHtml・cfgHtml と、dashboard.js の面の操作と同じ決まり）。
//!
//! 面は 1 つだけ開く: 「設備…」（設備グループの見出しの下に設備のチェック）・日付の暦（始めの日と終わりの日を押す）・
//! 「スライサー ▾」（帯を出す／出さない・出す物・パネルのスライサー）。ここは面の中身と、押した後の覚え（tpa.dash.v1）を作るだけ。

use super::dash::{self, equip_groups};
use super::fmt;
use super::slice;
use serde::Serialize;
use serde_json::{json, Map, Value};

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

fn arr(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or(&[])
}

fn strings(v: &Value) -> Vec<String> {
    arr(v).iter().filter_map(Value::as_str).map(str::to_string).collect()
}

/// 開いている面。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Kind {
    /// ダッシュボードを選ぶ面（道具の段の札）
    Board,
    Pick,
    Date,
    Cfg,
    /// 「セットとして保存…」（名前・置き場・★）
    SetSave,
    /// 「名前を付けて保存…」（編集のとき。名前・置き場・★・行き先）
    SaveAs,
    /// パネルを絞る（設備・期間・値と条件。開いているパネルは DashIn.filter）
    Filter,
    /// 浮かぶ「値で絞る」の面（組む所の条件。状態は DashIn.vfp）
    Vf,
    /// 稼働のガントの横の範囲を決める面（状態は DashIn.win）
    Win,
    /// ロットの流れの下の段から開く面（一覧・色分け。状態は DashIn.lot_face）
    Lots,
    /// パネルの題を変える（パネルは DashIn.title）
    Title,
}

/// 帯の出す物（今の画面の PART_KEYS）と、面の言葉（名前・中身）。
pub const PARTS: [(&str, &str, &str); 3] = [
    ("period", "期間", "組んだまま・今日・前日・直近 7 日・今月・先月・月の ◀ ▶"),
    ("date", "日付", "暦で日・期間を選ぶ"),
    ("equip", "設備", "設備グループの札・設備…"),
];

/// どこにも入らない設備のまとまりの名前（今の画面の NONE）。
pub const NONE: &str = "（グループなし）";

/// 帯の設定（barCfg）: ダッシュボードの設定 slicer の上に、この PC の見え方 bar を重ねた物（編集中は bar を重ねない）。
pub fn bar_cfg(memo: &Value, id: &str, body: &Value, edit: bool) -> Value {
    let mut o: Map<String, Value> = body["slicer"].as_object().cloned().unwrap_or_default();
    if !edit {
        for (k, v) in memo["bar"][id].as_object().into_iter().flatten() {
            o.insert(k.clone(), v.clone());
        }
    }
    Value::Object(o)
}

/// 帯を出さないか（off）。
pub fn bar_off(cfg: &Value) -> bool {
    slice::truthy(&cfg["off"])
}

/// 帯に出す物（parts が無ければ全部）。
pub fn bar_parts(cfg: &Value) -> Vec<String> {
    match cfg["parts"].as_array() {
        Some(_) => strings(&cfg["parts"]),
        None => PARTS.iter().map(|p| p.0.to_string()).collect(),
    }
}

/// 帯の設定を変える（見ているとき: この PC の見え方 bar に重ねる。off を戻してダッシュボードも off でなければ消す）。
pub fn set_bar_cfg(memo: &Value, id: &str, body: &Value, patch: &Value) -> Value {
    let mut o: Map<String, Value> = memo["bar"][id].as_object().cloned().unwrap_or_default();
    for (k, v) in patch.as_object().into_iter().flatten() {
        o.insert(k.clone(), v.clone());
    }
    if o.get("off") == Some(&Value::Bool(false)) && !slice::truthy(&body["slicer"]["off"]) {
        o.remove("off");
    }
    let mut m = if memo.is_object() { memo.clone() } else { json!({}) };
    let mut all: Map<String, Value> = m["bar"].as_object().cloned().unwrap_or_default();
    all.insert(id.to_string(), Value::Object(o));
    m["bar"] = Value::Object(all);
    m
}

/// 編集のとき、帯の設定を組みに書く（今の画面の setBarCfg の編集の枝: off と、全部でない parts だけを残す。何も無ければ slicer を消す）。
pub fn put_layout_bar(l: &mut Value, patch: &Value) {
    let mut all: Map<String, Value> = l["slicer"].as_object().cloned().unwrap_or_default();
    for (k, v) in patch.as_object().into_iter().flatten() {
        all.insert(k.clone(), v.clone());
    }
    let mut o = Map::new();
    if slice::truthy(all.get("off").unwrap_or(&Value::Null)) {
        o.insert("off".into(), Value::Bool(true));
    }
    if let Some(parts) = all.get("parts").filter(|p| p.is_array()) {
        let have = strings(parts);
        if PARTS.iter().any(|p| !have.iter().any(|h| h == p.0)) {
            o.insert("parts".into(), json!(PARTS.iter().map(|p| p.0).filter(|k| have.iter().any(|h| h == k)).collect::<Vec<_>>()));
        }
    }
    if let Some(m) = l.as_object_mut() {
        if o.is_empty() {
            m.remove("slicer");
        } else {
            m.insert("slicer".into(), Value::Object(o));
        }
    }
}

/// 出す物のチェックを替えた → 新しい parts（並びは PARTS の順）。
pub fn toggle_part(cur: &[String], key: &str, on: bool) -> Vec<String> {
    PARTS.iter().map(|p| p.0).filter(|k| if *k == key { on } else { cur.iter().any(|c| c == k) }).map(str::to_string).collect()
}

/// まとめ方の設備グループと、どこにも入らない設備（groupsOf。名前・設備・グループなしか）。
pub fn groups_all(tree: &Value, set: &str) -> Vec<(String, Vec<String>, bool)> {
    let gs = equip_groups(tree, set);
    if gs.is_empty() && arr(&tree["sets"]).is_empty() {
        return Vec::new();
    }
    let used: Vec<&String> = gs.iter().flat_map(|g| &g.1).collect();
    let rest: Vec<String> = strings(&tree["names"]).into_iter().filter(|n| !used.contains(&n)).collect();
    let mut out: Vec<(String, Vec<String>, bool)> = gs.into_iter().map(|(n, m)| (n, m, false)).collect();
    if !rest.is_empty() {
        out.push((NONE.to_string(), rest, true));
    }
    out
}

/// 「設備…」の面の設備グループ 1 つ。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PickGroup {
    /// 名前（まとめ方が無ければ空〈見出しを出さない〉）
    pub name: String,
    /// 「2 / 6 台」（選んでいなければ「6 台」）
    pub count: String,
    pub all: bool,
    pub mixed: bool,
    pub members: Vec<(String, bool)>,
}

/// 「設備…」の面。設備の札がまだ無ければ None（「設備を数えています…」）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Pick {
    /// まとめ方（2 つ以上あるときだけ選ぶ欄を出す）と、選んでいるまとめ方
    pub sets: Vec<String>,
    pub set: String,
    pub groups: Vec<PickGroup>,
}

pub fn pick(sl: &Value, tree: &Value) -> Option<Pick> {
    tree["names"].as_array()?;
    let eq = strings(&sl["equips"]);
    let sets: Vec<String> = arr(&tree["sets"]).iter().map(|x| s(x, "name").to_string()).collect();
    let set = if s(sl, "set").is_empty() { sets.first().cloned().unwrap_or_default() } else { s(sl, "set").to_string() };
    let mut gs = groups_all(tree, s(sl, "set"));
    if gs.is_empty() {
        gs.push((String::new(), strings(&tree["names"]), false));
    }
    let groups = gs
        .into_iter()
        .map(|(name, members, _)| {
            let n = members.iter().filter(|m| eq.contains(m)).count();
            let all = n == members.len() && n > 0;
            PickGroup {
                count: if n > 0 { format!("{n} / {} 台", members.len()) } else { format!("{} 台", members.len()) },
                name,
                all,
                mixed: n > 0 && !all,
                members: members.into_iter().map(|m| (m.clone(), eq.contains(&m))).collect(),
            }
        })
        .collect();
    Some(Pick { sets: if sets.len() > 1 { sets } else { Vec::new() }, set, groups })
}

/// 設備のチェックを替えた（グループの見出しならその設備をまとめて）→ 新しい選び（設備は設備の札の並び）。
pub fn toggle_equips(sl: &Value, tree: &Value, names: &[String], on: bool) -> Value {
    let mut eq = strings(&sl["equips"]);
    for n in names {
        eq.retain(|e| e != n);
        if on {
            eq.push(n.clone());
        }
    }
    let mut x = if sl.is_object() { sl.clone() } else { json!({}) };
    x["equips"] = json!(strings(&tree["names"]).into_iter().filter(|n| eq.contains(n)).collect::<Vec<_>>());
    x
}

/// 暦の状態: 見ている月（'YYYY-MM'）と、押した始めの日（終わりを待っている）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cal {
    pub month: String,
    pub from: String,
}

/// 暦を開く: 日付で決めていればその終わりの月、ほかは今日の月（openCal）。
pub fn cal_open(per: &Value, today: &str) -> Cal {
    let base = if s(per, "kind") == "range" {
        if s(per, "to").is_empty() {
            s(per, "from")
        } else {
            s(per, "to")
        }
    } else {
        today
    };
    Cal { month: base.get(0..7).unwrap_or("").to_string(), from: String::new() }
}

/// 暦の月を送る（n か月先。負は前）。
pub fn cal_move(c: &Cal, n: i64) -> Cal {
    let (y, m) = ym(&c.month);
    let k = y * 12 + m - 1 + n;
    Cal { month: format!("{}-{:02}", k.div_euclid(12), k.rem_euclid(12) + 1), from: c.from.clone() }
}

fn ym(month: &str) -> (i64, i64) {
    let y = month.get(0..4).and_then(|t| t.parse().ok()).unwrap_or(1970);
    let m = month.get(5..7).and_then(|t| t.parse().ok()).unwrap_or(1);
    (y, m)
}

/// 暦の日 1 つ。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Day {
    /// 'YYYY-MM-DD'
    pub date: String,
    pub n: u32,
    /// 始めか終わりの日・その間・今日
    pub end: bool,
    pub inside: bool,
    pub today: bool,
}

/// 日付の暦の面。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CalPop {
    /// 「2026年10月」
    pub title: String,
    /// 1 日の曜日（日曜 0）
    pub first: u32,
    pub days: Vec<Day>,
    pub say: String,
    /// 打つ欄（から・まで）の値
    pub from: String,
    pub to: String,
    /// 日付で決めている（「日付を外す」を出す）
    pub range: bool,
}

pub fn cal_pop(c: &Cal, per: &Value, today: &str) -> CalPop {
    use chrono::{Datelike, NaiveDate};
    let (y, m) = ym(&c.month);
    let first = NaiveDate::from_ymd_opt(y as i32, m as u32, 1).unwrap_or_default();
    let next = if m == 12 { NaiveDate::from_ymd_opt(y as i32 + 1, 1, 1) } else { NaiveDate::from_ymd_opt(y as i32, m as u32 + 1, 1) };
    let n = next.map(|d| (d - first).num_days()).unwrap_or(30) as u32;
    let range = s(per, "kind") == "range";
    let a = if !c.from.is_empty() {
        c.from.clone()
    } else if range {
        s(per, "from").to_string()
    } else {
        String::new()
    };
    let b = if !c.from.is_empty() {
        String::new()
    } else if range {
        if s(per, "to").is_empty() {
            s(per, "from").to_string()
        } else {
            s(per, "to").to_string()
        }
    } else {
        String::new()
    };
    let days = (1..=n)
        .map(|i| {
            let d = format!("{y}-{m:02}-{i:02}");
            Day { end: d == a || d == b, inside: !a.is_empty() && !b.is_empty() && d > a && d < b, today: d == today, n: i, date: d }
        })
        .collect();
    let say = if c.from.is_empty() {
        "始めの日と終わりの日を押すと当たります（1 日だけは同じ日を 2 回）".to_string()
    } else {
        format!("始めの日 {}。終わりの日を押してください（同じ日なら 1 日だけ）", fmt::md(&c.from))
    };
    CalPop {
        title: format!("{y}年{m}月"),
        first: first.weekday().num_days_from_sunday(),
        days,
        say,
        to: if b.is_empty() { a.clone() } else { b },
        from: a,
        range,
    }
}

/// 日を押した: 始めの日が無ければ覚え（None を返す）、あれば並べ替えて日付の期間を返す（setRange）。
/// 打った日付の字 → 'YYYY-MM-DD'（区切りは - か /）。strict なら月と日が 2 桁そろったときだけ（打っている途中の「2026/10/1」で
/// 「まで」が効いて面が閉じないように。Enter では 1 桁も受ける）。暦に無い日（2 月 30 日）は None。
pub fn parse_day(t: &str, strict: bool) -> Option<String> {
    let t = t.trim();
    let parts: Vec<&str> = t.split(['-', '/']).collect();
    let [y, m, d] = parts.as_slice() else { return None };
    let digits = |x: &str, lo: usize, hi: usize| x.len() >= lo && x.len() <= hi && x.bytes().all(|b| b.is_ascii_digit());
    let lo = if strict { 2 } else { 1 };
    if !digits(y, 4, 4) || !digits(m, lo, 2) || !digits(d, lo, 2) {
        return None;
    }
    let (y, m, d): (i32, u32, u32) = (y.parse().ok()?, m.parse().ok()?, d.parse().ok()?);
    chrono::NaiveDate::from_ymd_opt(y, m, d).map(|x| x.format("%Y-%m-%d").to_string())
}

/// 暦の打つ欄（今の画面の onPopChange の data-ds-from・data-ds-to）: 「から」は始めの日として覚えるだけ、「まで」を打つと
/// 「から」の日と合わせて当たる（→ 日付の範囲）。打った字が日付でなければ何もしない。
pub fn cal_typed(c: &Cal, from: &str, to: &str, which_to: bool, strict: bool) -> (Cal, Option<Value>) {
    let (a, b) = (parse_day(from, strict), parse_day(to, strict));
    if !which_to {
        return match a {
            Some(a) => (Cal { month: c.month.clone(), from: a }, None),
            None => (c.clone(), None),
        };
    }
    match (a, b) {
        (Some(a), Some(b)) => {
            let (from, to) = if a <= b { (a, b) } else { (b, a) };
            (Cal { month: c.month.clone(), from: String::new() }, Some(json!({"kind": "range", "from": from, "to": to})))
        }
        _ => (c.clone(), None),
    }
}

pub fn cal_day(c: &Cal, day: &str) -> (Cal, Option<Value>) {
    if c.from.is_empty() {
        return (Cal { month: c.month.clone(), from: day.to_string() }, None);
    }
    let (from, to) = if c.from.as_str() <= day { (c.from.clone(), day.to_string()) } else { (day.to_string(), c.from.clone()) };
    (Cal { month: c.month.clone(), from: String::new() }, Some(json!({"kind": "range", "from": from, "to": to})))
}

/// 「スライサー ▾」の面。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CfgPop {
    pub edit: bool,
    pub on: bool,
    /// 見出しの説明（だれに効くか）と、帯を出しているかの言葉
    pub note: String,
    pub state: String,
    /// 出す物（鍵・名前・中身・選んでいるか）
    pub parts: Vec<(String, String, String, bool)>,
    /// パネルのスライサーの数と、その言葉（「2 枚あります」・「まだありません」）
    pub slicers: usize,
    pub slicers_text: String,
}

pub fn cfg_pop(cfg: &Value, edit: bool, slicers: usize) -> CfgPop {
    let parts = bar_parts(cfg);
    let on = !bar_off(cfg);
    CfgPop {
        edit,
        on,
        note: if edit {
            "編集中: 変えた所はこのダッシュボードに入ります（保存すると全員に効きます）"
        } else {
            "この PC の見え方です（全員の分は編集で）"
        }
        .into(),
        state: if on { "道具の行の下に出しています" } else { "出していません（パネルにも効きません）" }.into(),
        parts: PARTS.iter().map(|(k, n, t)| (k.to_string(), n.to_string(), t.to_string(), parts.iter().any(|p| p == k))).collect(),
        slicers,
        slicers_text: if slicers > 0 { format!("{slicers} 枚あります") } else { "まだありません".into() },
    }
}

/// 面の見せる値。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum Pop {
    Board(super::boards::BoardPop),
    /// 設備の札がまだ無い（数えています）
    PickWait,
    Pick(Pick),
    Date(CalPop),
    Cfg(CfgPop),
    SetSave(super::boards::SetSave),
    SaveAs(super::boards::SaveAs),
    Filter(Box<super::dfilter::DfPop>),
    Vf(Box<super::vfilter::PopView>),
    Win(Box<super::win::WinPop>),
    /// ロットの流れの一覧・色分け
    Lots(Box<super::lotflow::face::Face>),
    Title(TitlePop),
}

/// パネルの題を変える面（今の画面は prompt。言葉は同じ）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TitlePop {
    pub head: String,
    pub note: String,
    /// 組みから付ける題（欄が空のときに淡く見せる）
    pub auto: String,
}

/// 日付で決めた期間の短い字（帯の札と同じ）。
pub fn range_word(per: &Value) -> String {
    fmt::span(s(per, "from"), s(per, "to"))
}

/// 期間の言葉（暦で当てた後の知らせ「日付 10/1〜10/2 で数えています」）。
pub fn range_say(per: &Value) -> String {
    format!("日付 {} で数えています", range_word(per))
}

/// 設備グループの名前（帯の札と同じ言葉。dash::eq_word の短い入口）。
pub fn eq_word(list: &[String], tree: &Value, set: &str) -> String {
    dash::eq_word(list, &equip_groups(tree, set))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree() -> Value {
        json!({"names": ["CR1", "CR2", "L-1", "L-2", "ANF"], "sets": [{"name": "ライン別", "groups": [
            {"name": "CR ライン", "members": ["CR1", "CR2"]}, {"name": "L ライン", "members": ["L-1", "L-2"]}]}]})
    }

    #[test]
    fn typed_days() {
        assert_eq!(parse_day("2026-10-01", true).as_deref(), Some("2026-10-01"));
        assert_eq!(parse_day(" 2026/9/5 ", false).as_deref(), Some("2026-09-05"));
        // 打っている途中・暦に無い日・字が違う
        assert_eq!(parse_day("2026/10/1", true), None);
        assert_eq!(parse_day("2026-02-30", true), None);
        assert_eq!(parse_day("26-10-01", true), None);
        assert_eq!(parse_day("2026-10-01-1", true), None);
        let c = Cal { month: "2026-10".into(), from: String::new() };
        // 「から」だけ: 覚えるだけ・「まで」: 逆の順でも小さい方から
        let (c1, r) = cal_typed(&c, "2026-10-05", "", false, true);
        assert_eq!((c1.from.as_str(), r), ("2026-10-05", None));
        let (c2, r) = cal_typed(&c1, "2026-10-05", "2026-09-28", true, true);
        assert_eq!(c2.from, "");
        assert_eq!(r, Some(json!({"kind": "range", "from": "2026-09-28", "to": "2026-10-05"})));
        // 「から」が日付でなければ「まで」は効かない
        assert_eq!(cal_typed(&c, "2026-10", "2026-10-03", true, true).1, None);
    }

    #[test]
    fn pick_groups_and_toggles() {
        let t = tree();
        let p = pick(&json!({"equips": ["CR1"]}), &t).unwrap();
        assert_eq!(p.groups.len(), 3, "グループなしの設備も 1 つのまとまり");
        assert_eq!((p.groups[0].count.as_str(), p.groups[0].mixed, p.groups[0].all), ("1 / 2 台", true, false));
        assert_eq!(p.groups[2].name, NONE);
        let x = toggle_equips(&json!({"equips": ["CR1"]}), &t, &["L-1".into(), "L-2".into()], true);
        assert_eq!(x["equips"], json!(["CR1", "L-1", "L-2"]));
        let x = toggle_equips(&x, &t, &["CR1".into()], false);
        assert_eq!(x["equips"], json!(["L-1", "L-2"]));
        assert!(pick(&Value::Null, &json!({})).is_none(), "設備の札がまだ無い");
    }

    #[test]
    fn calendar_range() {
        let c = cal_open(&Value::Null, "2026-10-03");
        assert_eq!(c.month, "2026-10");
        let p = cal_pop(&c, &Value::Null, "2026-10-03");
        assert_eq!((p.title.as_str(), p.first, p.days.len()), ("2026年10月", 4, 31));
        assert!(p.days[2].today);
        let (c, none) = cal_day(&c, "2026-10-05");
        assert!(none.is_none() && c.from == "2026-10-05");
        assert!(cal_pop(&c, &Value::Null, "").days[4].end);
        let (_, per) = cal_day(&c, "2026-10-02");
        assert_eq!(per, Some(json!({"kind": "range", "from": "2026-10-02", "to": "2026-10-05"})));
        let per = json!({"kind": "range", "from": "2026-09-28", "to": "2026-10-02"});
        let p = cal_pop(&cal_open(&per, "2026-10-03"), &per, "2026-10-03");
        assert!(p.days[0].inside && p.days[1].end && p.range);
        assert_eq!(cal_move(&Cal { month: "2026-01".into(), from: String::new() }, -1).month, "2025-12");
    }

    #[test]
    fn bar_cfg_layers() {
        let body = json!({"slicer": {"parts": ["period", "equip"]}});
        let memo = set_bar_cfg(&json!({}), "1", &body, &json!({"off": true}));
        let cfg = bar_cfg(&memo, "1", &body, false);
        assert!(bar_off(&cfg));
        assert_eq!(bar_parts(&cfg), vec!["period", "equip"]);
        assert!(!bar_off(&bar_cfg(&memo, "1", &body, true)), "編集中はこの PC の見え方を重ねない");
        let memo = set_bar_cfg(&memo, "1", &body, &json!({"off": false}));
        assert!(memo["bar"]["1"].get("off").is_none());
        assert_eq!(toggle_part(&["period".into(), "equip".into()], "date", true), vec!["period", "date", "equip"]);
    }
}

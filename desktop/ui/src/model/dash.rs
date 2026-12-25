//! ダッシュボードの道具の段・絞りの段・パネルの枠の中身（今の画面の dashboard.js・dashboard-slicer.js・dashboard-panels.js と同じ決まり）。
//!
//! 入力は問い合わせの答え（/api/dashboards・/api/dashboard/equip-tree・/api/dashboard/sources・パネルの答え）と覚え（tpa.dash.v1）だけ。

use super::fmt;
use crate::theme::dash as col;
use serde_json::Value;

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

fn arr(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or(&[])
}

/// ボードを選ぶ札（.db-pick）: 名前・置き場の添え字・既定の★。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Picker {
    pub name: String,
    pub scope: String,
    pub star: bool,
}

/// 置き場の言葉（shared.js の SCOPE_NAME）。
pub fn scope_name(scope: &str) -> &'static str {
    match scope {
        "me" => "自分だけ",
        "all" => "全員（共有）",
        "default" => "全員の既定",
        _ => "",
    }
}

/// 開くダッシュボード（覚えの id → 既定 → 一覧の最後）。
pub fn current<'a>(list: &'a Value, remembered: &str) -> Option<&'a Value> {
    let items = arr(&list["items"]);
    // 組み込みを入れ替えた物は、組み込みの id（replaces）でも見つかる
    let by = |id: &str| {
        (!id.is_empty())
            .then(|| items.iter().find(|it| id_of(it) == id).or_else(|| items.iter().find(|it| id_text(&it["replaces"]) == id)))
            .flatten()
    };
    by(remembered).or_else(|| by(&id_text(&list["standardId"]))).or_else(|| items.last())
}

fn id_text(v: &Value) -> String {
    match v {
        Value::String(t) => t.clone(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

pub fn id_of(it: &Value) -> String {
    id_text(&it["id"])
}

/// 札の中身（ダッシュボードが無ければ「ダッシュボード」だけ）。
pub fn picker(list: &Value, it: Option<&Value>) -> Picker {
    let Some(it) = it else { return Picker { name: "ダッシュボード".into(), scope: String::new(), star: false } };
    let tail = if it["builtin"].as_bool() == Some(true) {
        "・組み込み"
    } else if !id_text(&it["replaces"]).is_empty() {
        "・組み込みと入れ替え"
    } else {
        ""
    };
    Picker {
        name: s(it, "name").into(),
        scope: format!("{}{tail}", scope_name(s(it, "scope"))),
        star: !id_of(it).is_empty() && id_of(it) == id_text(&list["standardId"]),
    }
}

/// 時刻の字（「HH:MM の数」）。引き直した時刻（この PC の時計。0 なら空）。
pub fn when(hour: u32, minute: u32) -> String {
    format!("{hour:02}:{minute:02} の数")
}

/// 絞りの段の札 1 つ。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Chip {
    pub label: String,
    pub on: bool,
}

/// 絞りの段（.ds-bar）の中身。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Slicer {
    pub periods: Vec<Chip>,
    /// 月を送る組の真ん中の字・選んだ形・▶ が押せるか
    pub month: String,
    pub month_on: bool,
    pub month_next: bool,
    pub date: Chip,
    pub equips: Vec<Chip>,
    pub equip_pick: Chip,
    /// 「n / m 枚に効いています」（効いていなければ None）
    pub hits: Option<String>,
    /// 帯に出す物（period・date・equip。「スライサー ▾」で選ぶ）
    pub parts: Vec<String>,
    /// 出す物が 1 つも無いときの言葉（ほかは空）
    pub none: String,
}

impl Slicer {
    pub fn has(&self, part: &str) -> bool {
        self.parts.iter().any(|p| p == part)
    }
}

/// 期間の札（鍵〈今の画面の data-ds-period〉・字）。
pub const PERIODS: [(&str, &str); 6] =
    [("", "組んだまま"), ("today", "今日"), ("yesterday", "前日"), ("days", "直近 7 日"), ("this_month", "今月"), ("last_month", "先月")];

/// n か月前の月の名前（today は 'YYYY-MM-DD'。年が違えば「YYYY年M月」）。
pub fn month_name(k: i64, today: &str) -> String {
    let (y, m) = match (today.get(0..4).and_then(|t| t.parse::<i64>().ok()), today.get(5..7).and_then(|t| t.parse::<i64>().ok())) {
        (Some(y), Some(m)) => (y, m),
        _ => (1970, 1),
    };
    let t = y * 12 + (m - 1) - k;
    let (ty, tm) = (t.div_euclid(12), t.rem_euclid(12) + 1);
    if ty == y {
        format!("{tm}月")
    } else {
        format!("{ty}年{tm}月")
    }
}

/// 設備グループ（まとめ方 set の。重なる設備は先のグループ・空のグループは出さない）→ [(名前, 設備)]。
pub fn equip_groups(tree: &Value, set: &str) -> Vec<(String, Vec<String>)> {
    let sets = arr(&tree["sets"]);
    let Some(st) = sets.iter().find(|x| s(x, "name") == set).or_else(|| sets.first()) else { return Vec::new() };
    let mut used: Vec<String> = Vec::new();
    arr(&st["groups"])
        .iter()
        .filter_map(|g| {
            let members: Vec<String> = arr(&g["members"])
                .iter()
                .filter_map(Value::as_str)
                .filter(|n| {
                    let fresh = !used.iter().any(|u| u == n);
                    if fresh {
                        used.push(n.to_string());
                    }
                    fresh
                })
                .map(str::to_string)
                .collect();
            (!members.is_empty()).then(|| (s(g, "name").to_string(), members))
        })
        .collect()
}

fn same(a: &[String], b: &[String]) -> bool {
    a.len() == b.len() && a.iter().all(|x| b.contains(x))
}

/// 絞りの段の中身。slice は覚えのこのダッシュボードの選び（{period, equips, set}。無ければ Null）、today は答えの「いま」の日、
/// hits は (効くパネルの数, パネルの数)。
/// parts は帯に出す物（period・date・equip）。
pub fn slicer(slice: &Value, tree: &Value, today: &str, hits: (usize, usize), parts: &[String]) -> Slicer {
    let per = &slice["period"];
    let eq: Vec<String> = arr(&slice["equips"]).iter().filter_map(Value::as_str).map(str::to_string).collect();
    let k = super::slice::back_of(per);
    let kind = s(per, "kind");
    let periods = PERIODS
        .iter()
        .map(|&(key, label)| Chip { label: label.into(), on: kind == key && (key != "days" || per["n"].as_i64().unwrap_or(7) == 7) })
        .collect();
    let range = kind == "range";
    let date = if range {
        let (from, to) = (s(per, "from"), s(per, "to"));
        Chip { label: format!("日付 {}", fmt::span(from, to)), on: true }
    } else {
        Chip { label: "日付…".into(), on: false }
    };
    let gs = equip_groups(tree, s(slice, "set"));
    let mut equips = vec![Chip { label: "すべて".into(), on: eq.is_empty() }];
    equips.extend(gs.iter().map(|(name, members)| Chip { label: name.clone(), on: !eq.is_empty() && same(&eq, members) }));
    let custom = !eq.is_empty() && !gs.iter().any(|(_, m)| same(&eq, m));
    let active = !kind.is_empty() || !eq.is_empty();
    Slicer {
        periods,
        month: k.map(|k| month_name(k, today)).unwrap_or_else(|| "月".into()),
        month_on: k.is_some_and(|k| k > 1),
        month_next: k.is_some_and(|k| k > 0),
        date,
        equips,
        equip_pick: Chip { label: if custom { format!("設備 {}", eq.len()) } else { "設備…".into() }, on: custom },
        hits: active.then(|| format!("{} / {} 枚に効いています", hits.0, hits.1)),
        parts: parts.to_vec(),
        none: if parts.is_empty() { "出す物がありません（スライサー ▾ で選びます）".into() } else { String::new() },
    }
}

/// データの種類の色（題の点・系列の 1 色目）: 品質データ・作業実績・ほかのデータ元。
pub fn source_color(source: &str) -> u32 {
    match source {
        "lot" => col::SRC_LOT,
        "work" => col::SRC_WORK,
        _ => col::SRC_OTHER,
    }
}

/// 期間の短い言葉（periodWord）: 数 n を持つ種類は「直近 n 日」など、ほかは期間の種類の名前。
fn period_word(pr: &Value) -> Option<String> {
    let n = |max: i64, def: i64| pr["n"].as_f64().map(|v| v.trunc() as i64).filter(|v| *v != 0).unwrap_or(def).clamp(1, max);
    Some(match s(pr, "kind") {
        "days" => format!("直近 {} 日", n(3660, 7)),
        "days_before" => format!("直近 {} 日（今日を除く）", n(3660, 7)),
        "months" => format!("直近 {} か月", n(120, 3)),
        "years" => format!("直近 {} 年", n(10, 3)),
        _ => return None,
    })
}

/// 期間の字（periodText）: 「前日 10/2（現場歴）」「直近 14 日 9/20〜10/3（現場歴）」。答えに期間が無ければ空。
pub fn period_text(panel: &Value, d: &Value) -> String {
    // 稼働のガントの見る範囲を決めたとき
    if d["window"].is_array() {
        return super::win::text(panel, d);
    }
    let pr = &d["period"];
    if !pr.is_object() {
        return String::new();
    }
    let basis = if s(pr, "column") == "@workday" {
        if s(panel, "basis") == "cal" {
            "（太陽暦）".to_string()
        } else {
            "（現場歴）".to_string()
        }
    } else {
        format!("（{}）", s(pr, "column"))
    };
    let ranges = arr(&pr["ranges"]);
    let span = ranges.first().map(|r| fmt::span(s(r, "from"), s(r, "to"))).unwrap_or_default();
    let name = period_word(pr).unwrap_or_else(|| if s(pr, "kind") == "range" { String::new() } else { s(pr, "name").to_string() });
    format!("{}{}{span}{basis}{}", name, if name.is_empty() { "" } else { " " }, if ranges.len() > 1 { "・設備で日が違います" } else { "" })
}

/// 設備の並びの短い字（eqWord）: 設備グループとちょうど同じならグループの名前（スライサーの札と同じ言葉）、ほかは 3 つまで。
pub fn eq_word(list: &[String], groups: &[(String, Vec<String>)]) -> String {
    if let Some((name, _)) = groups.iter().find(|(_, m)| same(m, list)) {
        return name.clone();
    }
    let head = list.iter().take(3).map(String::as_str).collect::<Vec<_>>().join("・");
    if list.len() > 3 {
        format!("{head} ほか {}", list.len() - 3)
    } else {
        head
    }
}

/// スライサーの期間の短い言葉（sliceWord）: 日付は「10/5〜10/20」、数 n の種類は「直近 7 日」、月は月の名前、今日・前日。
pub fn slice_word(per: &Value, today: &str) -> String {
    let kind = s(per, "kind");
    if kind == "range" {
        return fmt::span(s(per, "from"), s(per, "to"));
    }
    if let Some(w) = period_word(per).filter(|_| matches!(kind, "days" | "days_before" | "months" | "years")) {
        return w;
    }
    match kind {
        "month" | "this_month" | "last_month" => super::slice::back_of(per).map(|k| month_name(k, today)).unwrap_or_default(),
        "today" => "今日".into(),
        "yesterday" => "前日".into(),
        _ => String::new(),
    }
}

/// 題の中の期間の言葉（前日・昨日・今日・本日・今月・先月・直近 n 日）のいちばん左の所（バイトの範囲）。
pub fn period_in_title(t: &str) -> Option<std::ops::Range<usize>> {
    const WORDS: [&str; 6] = ["前日", "昨日", "今日", "本日", "今月", "先月"];
    for (i, _) in t.char_indices() {
        let rest = &t[i..];
        if let Some(w) = WORDS.iter().find(|w| rest.starts_with(**w)) {
            return Some(i..i + w.len());
        }
        if let Some(r) = rest.strip_prefix("直近") {
            // 直近\s*\d+\s*日（\s は全角の空白も）
            let r1 = r.trim_start();
            let digits = r1.len() - r1.trim_start_matches(|c: char| c.is_ascii_digit()).len();
            if digits > 0 {
                let r2 = r1[digits..].trim_start();
                if r2.starts_with('日') {
                    return Some(i..t.len() - r2.len() + '日'.len_utf8());
                }
            }
        }
    }
    None
}

/// スライサーで期間を替えたパネルの題（titleHtml の字）: 題の期間の言葉をスライサーの期間の言葉に置き換える → (題, 替えた所)。
pub fn slice_title(title: &str, word: Option<&str>) -> (String, Option<std::ops::Range<usize>>) {
    match (word, period_in_title(title)) {
        (Some(w), Some(r)) => {
            let out = format!("{}{w}{}", &title[..r.start], &title[r.end..]);
            (out, Some(r.start..r.start + w.len()))
        }
        _ => (title.to_string(), None),
    }
}

/// 設備を手で並べた作業実績のパネルに、設備の決まった順の名前（_eqs）を付ける（系列の色を決める: trend の hand_rank）。ほかはそのまま。
pub fn with_eqs(panel: &Value, sources: &[Value]) -> Value {
    let mut p = panel.clone();
    if !arr(&p["eorder"]).is_empty() && s(&p, "source") == "work" {
        let eqs = sources.iter().find(|x| s(x, "key") == "work").map(|w| arr(&w["equips"])).unwrap_or(&[]);
        p["_eqs"] = eqs.iter().map(|e| e["name"].clone()).collect();
    }
    p
}

/// パネルの添え書き（metaOf。合わせた表は空）: 「実績・全設備　前日 10/2（現場歴）」。sources は /api/dashboard/sources の items。
pub fn meta_text(panel: &Value, d: Option<&Value>, sources: &[Value], groups: &[(String, Vec<String>)]) -> String {
    if s(panel, "visual") == "board" {
        return String::new();
    }
    let name = |k: &str| sources.iter().find(|x| s(x, "key") == k).map(|x| s(x, "name").to_string()).unwrap_or_else(|| k.to_string());
    let sides = arr(&panel["link"]["sides"]);
    if !sides.is_empty() {
        // 別のデータを合わせたパネル: データごとの役割・元・作り方
        let one = |x: &Value| {
            let role = match s(x, "role") {
                "target" => "目標：",
                "actual" => "実績：",
                _ => "",
            };
            let title = match s(x, "title") {
                "" if role.is_empty() => name(s(x, "source")),
                "" => super::linkedit::data_of(&name(s(x, "source"))),
                t => t.to_string(),
            };
            format!("{role}{title}{}", if s(x, "build") == "cum" { "（積み上げ）" } else { "" })
        };
        return sides.iter().map(one).collect::<Vec<_>>().join(" ／ ");
    }
    let src = s(panel, "source");
    let mut src_name = name(src);
    if src_name.is_empty() {
        src_name = d.map(|d| s(d, "sourceName").to_string()).unwrap_or_default();
    }
    let equip = if !s(panel, "equip").is_empty() {
        let work = sources.iter().find(|x| s(x, "key") == "work");
        work.and_then(|w| arr(&w["equips"]).iter().find(|e| s(e, "key") == s(panel, "equip")))
            .map(|e| s(e, "name").to_string())
            .unwrap_or_default()
    } else {
        let eqs: Vec<String> = arr(&panel["equips"]).iter().filter_map(Value::as_str).map(str::to_string).collect();
        if eqs.is_empty() {
            String::new()
        } else {
            eq_word(&eqs, groups)
        }
    };
    let split = d
        .map(|d| s(d, "esplit"))
        .filter(|e| !e.is_empty() && arr(&panel["equips"]).len() != 1)
        .map(|e| {
            format!(
                "（{}）",
                match e {
                    "series" if panel["egroup"].is_object() => "グループごとの系列",
                    "series" => "設備ごとの系列",
                    "facet" => "設備ごとに並べる",
                    "sum" => "合算",
                    _ => "",
                }
            )
        })
        .unwrap_or_default();
    let head = format!(
        "{src_name}{}{split}",
        if !equip.is_empty() {
            format!("・{equip}")
        } else if src == "work" {
            "・全設備".into()
        } else {
            String::new()
        }
    );
    let per = d.map(|d| period_text(panel, d)).unwrap_or_default();
    let n = arr(&panel["filters"]).len();
    let cond = if n > 0 { format!("条件 {n}") } else { String::new() };
    [head, per, cond].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join("　")
}

/// パネルの知らせ（notes）: 読めない設備・写している設備・効かない条件・設備を見分けられない・note・直の知らせ。
pub fn notes(d: &Value) -> Vec<String> {
    let mut out = Vec::new();
    let all: Vec<&Value> = arr(&d["failed"]).iter().chain(arr(&d["skipped"])).collect();
    // 合わせたデータがどちらも読めない設備は 1 回だけ
    let names = |copying: bool| {
        let mut out: Vec<&str> = Vec::new();
        for n in all.iter().filter(|x| (s(x, "kind") == "copying") == copying).map(|x| s(x, "name")) {
            if !out.contains(&n) {
                out.push(n);
            }
        }
        out.join("・")
    };
    let (wait, bad) = (names(true), names(false));
    if !wait.is_empty() {
        out.push(format!("写しています（写し終えると数に入ります）: {wait}"));
    }
    if !bad.is_empty() {
        out.push(format!("読めない設備: {bad}"));
    }
    let ig: Vec<&str> = arr(&d["ignoredFilters"]).iter().filter_map(Value::as_str).collect();
    if !ig.is_empty() {
        out.push(format!("効かない条件（表に無い列）: {}", ig.join("・")));
    }
    if d["equipIgnored"].as_bool() == Some(true) {
        out.push("このデータは設備を見分けられないので、設備の選び・まとめは効きません（データ元で設備の列を決めてください）".into());
    }
    if !s(d, "note").is_empty() {
        out.push(s(d, "note").into());
    }
    if let Some(n) = d["bases"]["outside"].as_f64().filter(|n| *n != 0.) {
        out.push(format!("直の分からない実績が {} 行あります（勤務体系の直の外・時刻なし。稼働直・稼働率には入りません）", fmt::num(n)));
    }
    let ns: Vec<&str> = arr(&d["bases"]["noShift"]).iter().filter_map(Value::as_str).collect();
    if !ns.is_empty() {
        out.push(format!("勤務体系の無い設備（{}）は、1日の直数が 0 なので直で割れません（マスタ管理の「勤務体系」）", ns.join("・")));
    }
    out
}

/// 注意の札の字（warnLabel）。width はパネルの中の幅（外の幅 − 枠 2）。→ (頭の字〈狭ければ空〉, 「ほか n」〈無ければ空〉, 件数)
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Warn {
    pub head: String,
    pub more: String,
    pub count: usize,
    pub all: Vec<String>,
}

/// これより狭いパネルの注意の札は、絵と件数だけ・これより広いパネルは 1 件の中身（設備名）まで（dashboard.js の NARROW・WARN_FULL）。
pub const NARROW: f32 = 360.;
pub const WARN_FULL: f32 = 560.;

pub fn warn(notes: &[String], width: f32) -> Option<Warn> {
    let first = notes.first()?;
    let count = notes.len();
    if width < NARROW {
        return Some(Warn { head: String::new(), more: String::new(), count, all: notes.to_vec() });
    }
    let (head, detail) = match first.find([':', '：']) {
        Some(i) if i > 0 => {
            let sep = first[i..].chars().next().map_or(1, char::len_utf8);
            (first[..i].to_string(), first[i + sep..].trim_start().to_string())
        }
        _ => (first.clone(), String::new()),
    };
    let head = if count == 1 && !detail.is_empty() && width >= WARN_FULL { format!("{head}: {detail}") } else { head };
    Some(Warn { head, more: if count > 1 { format!("ほか {}", count - 1) } else { String::new() }, count, all: notes.to_vec() })
}

/// パネルの見せ方の枠（frame。無ければ emph なら強調・ほかは標準）。
pub fn is_emph(panel: &Value) -> bool {
    match s(panel, "frame") {
        "" => panel["emph"].as_bool() == Some(true),
        f => f == "emph",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn picker_and_current() {
        let list = json!({"standardId": "b:standard", "items": [
            {"id": 3, "name": "自分の", "scope": "me"},
            {"id": "b:standard", "name": "標準", "scope": "default", "builtin": true, "standard": false},
            {"id": 7, "name": "差し替え", "scope": "all", "replaces": "b:other"}]});
        let it = current(&list, "");
        assert_eq!(picker(&list, it), Picker { name: "標準".into(), scope: "全員の既定・組み込み".into(), star: true });
        let it = current(&list, "3");
        assert_eq!(picker(&list, it), Picker { name: "自分の".into(), scope: "自分だけ".into(), star: false });
        assert_eq!(picker(&list, None).name, "ダッシュボード");
        assert_eq!(picker(&list, current(&list, "b:other")).scope, "全員（共有）・組み込みと入れ替え");
        assert_eq!(current(&json!({"items": [{"id": 1}, {"id": 2}]}), "9").map(id_of), Some("2".into()));
    }

    fn tree() -> Value {
        json!({"names": ["CR1", "CR2", "L-1", "L-2", "L-3", "ANF"], "sets": [{"name": "ライン別", "groups": [
            {"name": "CR ライン", "members": ["CR1", "CR2"]}, {"name": "L ライン", "members": ["L-1", "L-2", "L-3", "CR2"]}, {"name": "空", "members": ["CR1"]}]}]})
    }

    #[test]
    fn slicer_default_and_choices() {
        let sl = slicer(&Value::Null, &tree(), "2026-10-03", (0, 6), &[]);
        let on: Vec<&str> = sl.periods.iter().filter(|c| c.on).map(|c| c.label.as_str()).collect();
        assert_eq!(on, ["組んだまま"]);
        assert_eq!(sl.equips.iter().map(|c| c.label.as_str()).collect::<Vec<_>>(), ["すべて", "CR ライン", "L ライン"]);
        assert!(sl.equips[0].on && sl.hits.is_none() && sl.month == "月" && !sl.month_next && sl.date.label == "日付…");
        let sl =
            slicer(&json!({"period": {"kind": "month", "n": 11}, "equips": ["L-3", "L-1", "L-2"]}), &tree(), "2026-10-03", (4, 6), &[]);
        assert_eq!((sl.month.as_str(), sl.month_on, sl.month_next), ("2025年11月", true, true));
        assert!(sl.equips[2].on && !sl.equips[0].on && !sl.equip_pick.on);
        assert_eq!(sl.hits.as_deref(), Some("4 / 6 枚に効いています"));
        let sl = slicer(
            &json!({"period": {"kind": "range", "from": "2026-10-05", "to": "2026-10-20"}, "equips": ["ANF"]}),
            &tree(),
            "2026-10-03",
            (1, 6),
            &[],
        );
        assert_eq!((sl.date.label.as_str(), sl.date.on, sl.equip_pick.label.as_str()), ("日付 10/5〜10/20", true, "設備 1"));
        assert!(sl.periods.iter().all(|c| !c.on));
        let sl = slicer(&json!({"period": {"kind": "days", "n": 14}}), &tree(), "2026-10-03", (1, 6), &[]);
        assert!(sl.periods.iter().all(|c| !c.on), "直近 7 日の札は n 7 だけ");
    }

    #[test]
    fn period_and_meta() {
        let srcs = vec![
            json!({"key": "work", "name": "実績", "equips": [{"key": "k1", "name": "ANF"}]}),
            json!({"key": "src:wip", "name": "仕掛"}),
        ];
        let d = json!({"period": {"column": "@workday", "kind": "days", "n": 14, "name": "直近 n 日", "ranges": [{"from": "2026-09-20", "to": "2026-10-03"}]}});
        let p = json!({"source": "work", "visual": "time"});
        assert_eq!(meta_text(&p, Some(&d), &srcs, &[]), "実績・全設備　直近 14 日 9/20〜10/3（現場歴）");
        let d1 = json!({"period": {"column": "@workday", "kind": "yesterday", "name": "前日", "ranges": [{"from": "2026-10-02", "to": "2026-10-02"}, {}]}});
        assert_eq!(period_text(&json!({"basis": "cal"}), &d1), "前日 10/2（太陽暦）・設備で日が違います");
        assert_eq!(meta_text(&json!({"source": "src:wip", "visual": "bar"}), Some(&json!({})), &srcs, &[]), "仕掛");
        let p = json!({"source": "work", "equip": "k1", "filters": [{}, {}], "visual": "bar"});
        assert_eq!(meta_text(&p, Some(&json!({})), &srcs, &[]), "実績・ANF　条件 2");
        let p = json!({"source": "work", "equips": ["A", "B", "C", "D"], "visual": "bar"});
        assert_eq!(meta_text(&p, Some(&json!({"esplit": "sum"})), &srcs, &[]), "実績・A・B・C ほか 1（合算）");
        assert_eq!(meta_text(&json!({"visual": "board"}), None, &srcs, &[]), "");
        // グループ合算は「グループごとの系列」（前は「設備ごとの系列」のまま）
        let mut q = json!({"source": "work", "visual": "time"});
        assert_eq!(meta_text(&q, Some(&json!({"esplit": "series"})), &srcs, &[]), "実績・全設備（設備ごとの系列）");
        q["egroup"] = json!({"mode": "panel"});
        assert_eq!(meta_text(&q, Some(&json!({"esplit": "series"})), &srcs, &[]), "実績・全設備（グループごとの系列）");
        // 設備を手で並べた作業実績のパネルだけに、決まった順の名前を付ける
        let src = [json!({"key": "work", "equips": [{"name": "CR1"}, {"name": "SL1"}]})];
        assert_eq!(with_eqs(&json!({"source": "work", "eorder": ["SL1"]}), &src)["_eqs"], json!(["CR1", "SL1"]));
        assert!(with_eqs(&json!({"source": "work"}), &src)["_eqs"].is_null());
        assert!(with_eqs(&json!({"source": "src:x", "eorder": ["B"]}), &src)["_eqs"].is_null());
        let r = json!({"period": {"column": "日付", "kind": "range", "name": "x", "ranges": [{"from": "2026-10-01", "to": "2026-10-03"}]}});
        assert_eq!(period_text(&json!({}), &r), "10/1〜10/3（日付）");
    }

    #[test]
    fn notes_and_warn_label() {
        let d = json!({"failed": [{"name": "SL3", "kind": "missing"}, {"name": "X", "kind": "copying"}], "skipped": [{"name": "SL4"}], "ignoredFilters": ["列"]});
        let n = notes(&d);
        assert_eq!(n, ["写しています（写し終えると数に入ります）: X", "読めない設備: SL3・SL4", "効かない条件（表に無い列）: 列"]);
        let one = vec!["読めない設備: SL3".to_string()];
        assert_eq!(warn(&one, 702.).map(|w| w.head), Some("読めない設備: SL3".into()));
        assert_eq!(warn(&one, 559.).map(|w| w.head), Some("読めない設備".into()), "560 未満は頭だけ（kpi の 4 列のパネル）");
        let w = warn(&n, 600.).unwrap();
        assert_eq!((w.head.as_str(), w.more.as_str(), w.count), ("写しています（写し終えると数に入ります）", "ほか 2", 3));
        let w = warn(&one, 300.).unwrap();
        assert_eq!((w.head.as_str(), w.count), ("", 1));
        assert!(warn(&[], 900.).is_none());
    }

    #[test]
    fn frames_and_colors() {
        assert!(is_emph(&json!({"frame": "emph"})) && is_emph(&json!({"emph": true})) && !is_emph(&json!({"frame": "card", "emph": true})));
        assert_eq!((source_color("lot"), source_color("work"), source_color("src:wip")), (col::SRC_LOT, col::SRC_WORK, col::SRC_OTHER));
        assert_eq!(month_name(0, "2026-01-15"), "1月");
        assert_eq!(month_name(1, "2026-01-15"), "2025年12月");
    }

    #[test]
    fn slice_words_and_titles() {
        let today = "2026-10-03";
        assert_eq!(slice_word(&json!({"kind": "today"}), today), "今日");
        assert_eq!(slice_word(&json!({"kind": "days", "n": 7}), today), "直近 7 日");
        assert_eq!(slice_word(&json!({"kind": "last_month"}), today), "9月");
        assert_eq!(slice_word(&json!({"kind": "month", "n": 10}), today), "2025年12月");
        assert_eq!(slice_word(&json!({"kind": "range", "from": "2026-10-01", "to": "2026-10-02"}), today), "10/1〜10/2");
        assert_eq!(slice_title("前日の実績本数", Some("今日")), ("今日の実績本数".into(), Some(0..6)));
        assert_eq!(slice_title("直近 14 日の実績本数", Some("9月")).0, "9月の実績本数");
        assert_eq!(slice_title("直近　3日の数", Some("今日")).0, "今日の数");
        assert_eq!(slice_title("仕掛ロット数", Some("今日")), ("仕掛ロット数".into(), None));
        assert_eq!(slice_title("前日の実績", None).1, None);
        let gs = vec![("CR ライン".to_string(), vec!["CR1".to_string(), "CR2".to_string()])];
        assert_eq!(eq_word(&["CR2".into(), "CR1".into()], &gs), "CR ライン");
        assert_eq!(eq_word(&["A".into(), "B".into(), "C".into(), "D".into()], &gs), "A・B・C ほか 1");
    }
}

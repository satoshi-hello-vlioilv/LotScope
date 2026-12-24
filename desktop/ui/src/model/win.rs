//! 稼働のガントの横の範囲と、題の横の札の見せる値（段 G2c-4f）。今の画面の dashboard-ops.js の winBar・winFormHtml・winAct・badge と同じ決まり。
//!
//! 範囲 w は Null（期間の日）・{mode: "now", h, at}（いまを置いて、いまに付いて動く h 時間）・{mode: "fix", from, to}（日時で決めた範囲）。
//! この PC の見え方として、ダッシュボードごと・パネルごとに覚える（tpa.dash.v1 の gwin）。答えの範囲は窓（operation::view_window）が決める。
//! 押した札の名前（ow-seth=24 など。今の画面の data-ow-* の印と同じ）から次の w を決める所（act）は 1 つで、添え書きの行の札と面が同じ物を使う。

use super::gantt::{hm, hours, pct, sec, when};
use super::panel::{arr, s};
use super::pop::{cal_pop, Cal, CalPop};
use super::screen::Measure;
use chrono::{Datelike, Timelike};
use serde::Serialize;
use serde_json::{json, Value};

/// 長さの札（時間）と、いまの置き場の札
const HS: [i64; 5] = [6, 12, 24, 48, 72];
const ATS: [(f64, &str); 3] = [(0.5, "中央"), (0.75, "右から 1/4"), (1., "右の端")];
const HOUR: f64 = 3600.;
/// 添え書きの行の高さ（.db-psub.has-ow: 札 24 と下の余白 4）と、字と札の間・字の左の余白
pub const ROW_H: f32 = 28.;
pub const GAP: f32 = 14.;
pub const LEFT: f32 = 17.;

/// 札 1 つ。key は押した物の名前（ow-seth=24・ow-open=fix など）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Chip {
    pub key: String,
    pub text: String,
    /// 面を開く札の ▾
    pub caret: bool,
    pub on: bool,
    /// 面が開いている（押した形）
    pub open: bool,
    pub tip: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum Item {
    /// 太字の小さな字（説明）
    Label(String, String),
    Sep,
    Chips(Vec<Chip>),
}

/// 添え書きの行の右の札の並び。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Bar {
    pub items: Vec<Item>,
    /// 長さと置き場を 1 つの札に畳んだ
    pub compact: bool,
}

/// 範囲を決める面が開いているときの状態（パネル・日時で決める面か・開いている時の選ぶ欄）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WinIn {
    pub panel: String,
    pub fix: bool,
    pub sel: String,
    /// 開いている暦（どちらの日か from・to と、見ている月）
    pub cal: Option<(String, Cal)>,
}

/// 面の日時の 1 行（から・まで）: 鍵・名前・日（打つ欄に入れる）・時・ずらす札。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Edge {
    pub key: &'static str,
    pub name: &'static str,
    pub date: String,
    pub hour: u32,
    /// 時の欄の字（分のある時刻〈期間の日の端 5:45 など〉はそのまま）
    pub time: String,
    pub open: bool,
    pub steps: Vec<Chip>,
    /// 日を選ぶ暦（開いているときだけ）
    pub cal: Option<CalPop>,
}

/// 範囲を決める面。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct WinPop {
    pub title: &'static str,
    /// 札の行（長さ・いまの置き場）
    pub rows: Vec<(&'static str, Vec<Chip>)>,
    pub edges: Vec<Edge>,
    /// 見本の帯の「いま」の位置（0〜1。範囲の外なら None）と、下の字
    pub at: Option<f64>,
    pub say: String,
}

/// 題の横の札: 全体の稼働率（字・率・内訳・説明）と、区間の分からない作業（字・設備・説明）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Badge {
    pub rate: [String; 4],
    pub no_end: Option<[String; 3]>,
    /// ロットの流れの注意の小札（終了の記録なし・同じキーの別ロット・キーが空）
    pub warns: Vec<Warn>,
    /// 題が切れるときに隠した内訳（稼働率・区間なしと注意の小札の説明の字）
    pub short: (bool, bool),
}

/// 注意の小札: 全部の字・詰めた字・静かな札か（題が切れるときは先に隠す）・説明。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Warn {
    pub full: String,
    pub brief: String,
    pub plain: bool,
    pub tip: String,
    /// 題がまだ切れるとき、注意の札の 1 件へ移してよいか
    #[serde(skip)]
    pub folds: bool,
}

/// 図の様子: いまの範囲 w・答えの「いま」・答えの範囲（秒）。
#[derive(Clone, Debug, PartialEq)]
pub struct State {
    pub w: Value,
    pub now: f64,
    pub span: Option<(f64, f64)>,
}

/// 決めた範囲（形の合わない物は Null）。
pub fn win_of(p: &Value) -> Value {
    let w = &p["ops"]["win"];
    if matches!(s(w, "mode"), "now" | "fix") {
        w.clone()
    } else {
        Value::Null
    }
}

/// この PC の見え方の範囲を重ねた組み（今の画面の withView）。win は覚えの gwin のこのダッシュボードの項。
pub fn with_view(p: &Value, win: &Value) -> Value {
    let w = &win[s(p, "id")];
    if s(p, "visual") != "gantt" || !w.is_object() {
        return p.clone();
    }
    let mut p = p.clone();
    if !p["ops"].is_object() {
        p["ops"] = json!({});
    }
    p["ops"]["win"] = w.clone();
    p
}

/// 答えの範囲。範囲を決めていなければ、設備の見る範囲を合わせた物。
fn span(d: &Value) -> Option<(f64, f64)> {
    let pair = |v: &Value| Some((sec(&v[0])?, sec(&v[1])?));
    if d["window"].is_array() {
        return pair(&d["window"]);
    }
    arr(&d["equips"]).iter().filter_map(|e| pair(&e["view"])).reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
}

pub fn state(p: &Value, d: &Value) -> State {
    State { w: win_of(p), now: sec(&d["now"]).unwrap_or(0.), span: span(d) }
}

fn mdhm(t: f64) -> String {
    let x = when(t);
    format!("{}/{} {}", x.month(), x.day(), hm(t))
}

fn ymdhm(t: f64) -> String {
    when(t).format("%Y-%m-%d %H:%M").to_string()
}

fn len_h(s: (f64, f64)) -> i64 {
    (((s.1 - s.0) / HOUR + 0.5).floor() as i64).max(1)
}

/// ◀ ▶ でずらす時間（長さの 1/4）
fn shift_h(s: (f64, f64)) -> i64 {
    ((len_h(s) as f64 / 4. + 0.5).floor() as i64).max(1)
}

/// 範囲の字（添え書き）: 「10/3 4:30〜10/4 4:30・24 時間（いまに付いて動く）」。範囲が無ければ空。
pub fn text(p: &Value, d: &Value) -> String {
    let Some(s0) = span(d) else { return String::new() };
    let same = when(s0.0).date() == when(s0.1 - 0.001).date();
    let end = if same { hm(s0.1) } else { mdhm(s0.1) };
    let live = if s(&win_of(p), "mode") == "now" { "（いまに付いて動く）" } else { "" };
    format!("{}〜{end}・{} 時間{live}", mdhm(s0.0), len_h(s0))
}

fn fix(a: f64, b: f64) -> Value {
    json!({ "mode": "fix", "from": ymdhm(a), "to": ymdhm(b.max(a + HOUR)) })
}

/// いまを置く範囲（長さ・置き場のどちらかを替える。期間の日・日時の範囲からは 24 時間・右から 1/4 で始める）。
fn now_win(w: &Value, k: &str, v: Value) -> Value {
    let now = s(w, "mode") == "now";
    let mut o =
        json!({ "mode": "now", "h": if now { w["h"].clone() } else { json!(24) }, "at": if now { w["at"].clone() } else { json!(0.75) } });
    o[k] = v;
    o
}

/// 押した札（名前）→ 次の範囲（None は何もしない・Some(Null) は期間の日に戻す）。
pub fn act(key: &str, st: &State) -> Option<Value> {
    let (k, v) = key.split_once('=')?;
    let s0 = st.span.unwrap_or((st.now - 24. * HOUR, st.now));
    match k {
        "ow-set" => Some(Value::Null),
        "ow-seth" => Some(now_win(&st.w, "h", json!(v.parse::<i64>().ok()?))),
        // 1 は整数で持つ（今の画面の JSON の字と同じ）
        "ow-setat" => Some(now_win(&st.w, "at", serde_json::from_str(v).ok()?)),
        "ow-nudge" => {
            let a = ((s0.0 + shift_h(s0) as f64 * HOUR * v.parse::<f64>().ok()?) / HOUR + 0.5).floor() * HOUR;
            Some(fix(a, a + (s0.1 - s0.0)))
        }
        "ow-step" => {
            let (edge, n) = v.split_once(',')?;
            let n = n.parse::<f64>().ok()? * HOUR;
            let (a, z) = if edge == "from" { (s0.0 + n, s0.1) } else { (s0.0, s0.1 + n) };
            Some(fix(a.min(z - HOUR), z.max(a + HOUR)))
        }
        _ => None,
    }
}

/// 日時の欄を読む（日は 2026-10-02 か 2026/10/02・時は 0〜23）。読めなければ None。
pub fn typed(from: (&str, u32), to: (&str, u32)) -> Option<Value> {
    let at = |(d, h): (&str, u32)| {
        // 月と日が 2 桁そろうまでは、打っている途中と見る
        let d = chrono::NaiveDate::parse_from_str(&d.replace('/', "-"), "%Y-%m-%d").ok().filter(|_| d.len() == 10)?;
        Some(d.and_hms_opt(h, 0, 0)?.and_utc().timestamp() as f64)
    };
    let (a, b) = (at(from)?, at(to)?);
    Some(fix(a.min(b), a.max(b)))
}

fn at_name(at: f64) -> String {
    ATS.iter().find(|x| x.0 == at).map(|x| x.1.to_string()).unwrap_or_else(|| format!("左から {}%", (at * 100. + 0.5).floor()))
}

fn chip(key: String, on: bool, text: impl Into<String>, tip: String) -> Chip {
    Chip { key, text: text.into(), caret: false, on, open: false, tip }
}

fn items(st: &State, open: Option<bool>, compact: bool) -> Vec<Item> {
    let (w, mode) = (&st.w, s(&st.w, "mode"));
    let (now, h, at) = (mode == "now", w["h"].as_i64(), w["at"].as_f64());
    let mut first = vec![chip("ow-set=period".into(), w.is_null(), "期間の日", "パネルの期間（作業日）で見る".into())];
    let label = |t: &str| Item::Label(t.into(), String::new());
    let mut out = vec![Item::Label(
        "範囲".into(),
        "横の範囲。この PC の見え方として、ダッシュボードごと・パネルごとに覚えます（保存しません）".into(),
    )];
    if compact {
        let text = if now { format!("{} 時間・{}", h.unwrap_or(0), at_name(at.unwrap_or(0.))) } else { "いまを置く".into() };
        let c = chip("ow-open=now".into(), now, text, "いまを置いた範囲の長さと置き場を決める".into());
        first.push(Chip { caret: true, open: open == Some(false), ..c });
        out.push(Item::Chips(first));
    } else {
        first.extend(HS.iter().map(|x| {
            let tip = format!("いまの前後 {x} 時間（時間がたつと一緒に動く）");
            chip(format!("ow-seth={x}"), now && h == Some(*x), format!("{x} 時間"), tip)
        }));
        out.extend([Item::Chips(first), Item::Sep, label(if now { "いまを" } else { "24 時間で いまを" })]);
        out.push(Item::Chips(ats(now.then_some(at).flatten(), |n| {
            format!("いまを範囲の{n}に置く{}", if now { "" } else { "（長さは 24 時間で始める）" })
        })));
    }
    out.push(Item::Sep);
    let is_fix = mode == "fix";
    let c = chip("ow-open=fix".into(), is_fix, "日時…", "日時（時の単位）で範囲を決める（範囲は左の添え書きに出ます）".into());
    let mut last = vec![Chip { open: open == Some(true), ..c }];
    if let Some(s0) = st.span.filter(|_| is_fix) {
        for (n, t, word) in [(-1, "◀", "前"), (1, "▶", "後ろ")] {
            last.push(chip(format!("ow-nudge={n}"), false, t, format!("範囲を{word}へ（{} 時間）", shift_h(s0))));
        }
    }
    out.push(Item::Chips(last));
    out
}

fn ats(at: Option<f64>, tip: impl Fn(&str) -> String) -> Vec<Chip> {
    ATS.iter().map(|(v, n)| chip(format!("ow-setat={v}"), at == Some(*v), *n, tip(n))).collect()
}

/// 札の並びの幅（.ow-chips の間 6・.ds-chips の間 3・札の左右の余白 8 と枠 1・線 1 と外の余白 4）。
fn width(items: &[Item], measure: Measure) -> f32 {
    let chip = |c: &Chip| measure(&c.text, 12., true) + 18. + if c.caret { 5. + measure("▾", 12., false) } else { 0. };
    let one = |i: &Item| match i {
        Item::Label(t, _) => measure(t, 12., true),
        Item::Sep => 9.,
        Item::Chips(cs) => cs.iter().map(chip).sum::<f32>() + 3. * (cs.len() as f32 - 1.),
    };
    items.iter().map(one).sum::<f32>() + 6. * (items.len() as f32 - 1.)
}

/// 添え書きの後ろの「・24 時間（いまに付いて動く）」「（現場歴）」を落とす。
fn without_len(t: &str) -> &str {
    let head = match t.strip_suffix('）').and_then(|x| x.rfind('（')) {
        Some(i) => &t[..i],
        None => t,
    };
    let len =
        head.strip_suffix(" 時間").and_then(|x| x.rfind('・').filter(|i| x[i + '・'.len_utf8()..].bytes().all(|b| b.is_ascii_digit())));
    len.map_or(head, |i| &head[..i])
}

/// 添え書きの行の右の札。meta は左の添え書き・w は行の幅。添え書きの字が切れるなら、長さと置き場を 1 つの札に畳む。
/// open … この図の面が開いていれば Some(日時で決める面か)。
/// それでも切れるなら「範囲」の言葉を出さず、添え書きの元の名 → 後ろの長さ・暦の言葉の順に落とす（いま見ている範囲の日時を残す）。
/// 返すのは札と、出す添え書き。
pub fn bar(st: &State, open: Option<bool>, meta: &str, w: f32, measure: Measure) -> (Bar, String) {
    let fits = |meta: &str, items: &[Item]| (measure(meta, 12., false) + GAP + width(items, measure)) <= w + 0.02;
    let full = items(st, open, false);
    if fits(meta, &full) {
        return (Bar { items: full, compact: false }, meta.to_string());
    }
    let mut small = items(st, open, true);
    if fits(meta, &small) {
        return (Bar { items: small, compact: true }, meta.to_string());
    }
    small.remove(0);
    let a = meta.split_once('　').map_or(meta, |x| x.1);
    let word = if fits(a, &small) { a } else { without_len(a) };
    (Bar { items: small, compact: true }, word.to_string())
}

/// 範囲を決める面の見せる値。
pub fn pop(i: &WinIn, st: &State) -> WinPop {
    let s0 = st.span;
    let mut out = WinPop {
        title: if i.fix { "日時で決める範囲" } else { "いまを置く範囲" },
        rows: vec![],
        edges: vec![],
        at: None,
        say: String::new(),
    };
    let now = s(&st.w, "mode") == "now";
    if i.fix {
        let (a, b) = s0.unwrap_or((st.now - 24. * HOUR, st.now));
        out.edges = [("from", "から", a), ("to", "まで", b)]
            .into_iter()
            .map(|(key, name, t)| Edge {
                key,
                name,
                date: ymdhm(t)[..10].to_string(),
                hour: when(t).hour(),
                time: hm(t),
                open: i.sel == key,
                cal: i.cal.as_ref().filter(|c| c.0 == key).map(|c| {
                    let per = json!({"kind": "range", "from": ymdhm(a)[..10], "to": ymdhm(b)[..10]});
                    cal_pop(&c.1, &per, &ymdhm(st.now)[..10])
                }),
                steps: [(-24, "−1 日"), (-1, "−1 時"), (1, "＋1 時"), (24, "＋1 日")]
                    .into_iter()
                    .map(|(n, t)| chip(format!("ow-step={key},{n}"), false, t, String::new()))
                    .collect(),
            })
            .collect();
    } else {
        let h = st.w["h"].as_i64().filter(|_| now);
        out.rows = vec![
            ("長さ", HS.iter().map(|x| chip(format!("ow-seth={x}"), h == Some(*x), format!("{x} 時間"), String::new())).collect()),
            ("いまの置き場", ats(st.w["at"].as_f64().filter(|_| now), |_| String::new())),
        ];
    }
    out.at = if now { st.w["at"].as_f64() } else { s0.filter(|s| (s.0..=s.1).contains(&st.now)).map(|s| (st.now - s.0) / (s.1 - s.0)) };
    out.say = format!(
        "{}{}",
        s0.map(|s| format!("{}〜{}", mdhm(s.0), mdhm(s.1))).unwrap_or_default(),
        if out.at.is_none() { "（いまは範囲の外）" } else { "" }
    );
    out
}

/// 題の横の札（稼働のガントの答えに計があるとき）。
pub fn badge(p: &Value, d: &Value) -> Option<Badge> {
    if s(p, "visual") == "lotgantt" && s(d, "kind") == "lotgantt" && s(&p["ops"], "view") != "steps" {
        return Some(super::lotflow::badge(d));
    }
    let t = &d["total"];
    if s(p, "visual") != "gantt" || s(d, "kind") != "gantt" || !t.is_object() {
        return None;
    }
    let min = |k: &str| hours(t[k].as_f64().unwrap_or(0.));
    let count = |e: &Value| e["noEnd"].as_i64().unwrap_or(0);
    let bad: Vec<&Value> = arr(&d["equips"]).iter().filter(|e| count(e) > 0).collect();
    let no_end = (!bad.is_empty()).then(|| {
        let n: i64 = bad.iter().map(|e| count(e)).sum();
        let more = if bad.len() > 2 { format!(" ほか {}", bad.len() - 2) } else { String::new() };
        let who = bad.iter().take(2).map(|e| s(e, "name")).collect::<Vec<_>>().join("・") + &more;
        let why = |e: &Value| e["why"].as_object().into_iter().flatten().map(|(k, n)| format!("{k} {n} 本")).collect::<Vec<_>>().join("・");
        let each = bad.iter().map(|e| format!("{} {} 本（{}）", s(e, "name"), count(e), why(e))).collect::<Vec<_>>().join("、");
        let tip = format!("区間（作業開始〜作業終了）が分からないので棒にしていない作業: {each}。稼働率にも入りません");
        [format!("区間なし {n} 本"), who, tip]
    });
    Some(Badge {
        rate: [
            "全体の稼働率".into(),
            pct(t["rate"].as_f64()),
            format!("稼働 {} ／ 勤務 {}", min("busyMin"), min("shiftMin")),
            "全部の設備の稼働 ÷ 勤務時間（直の時間）".into(),
        ],
        no_end,
        warns: vec![],
        short: (false, false),
    })
}

impl Badge {
    /// 率の名（詰めるときは「全体の」を省く: 題を切らない）。
    pub fn name(&self) -> &str {
        let n = self.rate[0].as_str();
        if self.short.0 {
            n.strip_prefix("全体の").unwrap_or(n)
        } else {
            n
        }
    }

    /// 注意の小札の字（題が切れるときは詰めた字）
    pub fn warn_text<'a>(&self, w: &'a Warn) -> &'a str {
        if self.short.1 {
            &w.brief
        } else {
            &w.full
        }
    }

    /// 題が切れるときに注意の札の 1 件へ移せる札（ガントの「区間なし」・ロットの流れの「終了の記録なし」「同じキーの別ロット」）の数
    pub fn ends(&self) -> usize {
        self.no_end.iter().count() + self.warns.iter().filter(|w| w.folds).count()
    }

    /// その札を外し、全文（注意の札の 1 件に書く字）を返す
    pub fn take_end(&mut self) -> Option<String> {
        if let Some([_, _, tip]) = self.no_end.take() {
            return Some(tip);
        }
        let i = self.warns.iter().position(|w| w.folds)?;
        Some(self.warns.remove(i).tip)
    }

    /// 札の幅（.og-badge: 左右の余白 10・枠 1・間 6・率は 16 の極太。.og-nbadge は左の外の余白 4）。
    pub fn widths(&self, measure: Measure) -> Vec<f32> {
        let small = |t: &str, off: bool| if off { 0. } else { 6. + measure(t, 12., false) };
        let r = &self.rate;
        let mut out = vec![22. + measure(self.name(), 12., false) + 6. + measure(&r[1], 16., true) + small(&r[2], self.short.0)];
        if let Some(n) = &self.no_end {
            out.push(4. + 22. + measure(&n[0], 12., true) + small(&n[1], self.short.1));
        }
        out.extend(self.warns.iter().map(|w| 4. + 22. + measure(self.warn_text(w), 12., true)));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 札を畳んでも入らない狭い行では、いま見ている範囲の日時が残るように、元の名 → 長さの順に落とす
    #[test]
    fn narrow_row_keeps_the_dates() {
        let m = |t: &str, z: f32, _: bool| t.chars().map(|c| if c.is_ascii() { 0.6 } else { 1. }).sum::<f32>() * z;
        let st = State { w: fix(0., 7200.), now: 0., span: Some((0., 7200.)) };
        let meta = "実績・全設備　10/2 18:00〜10/4 20:00・50 時間";
        let small = width(&items(&st, None, true)[1..], &m) + GAP;
        let date = m("10/2 18:00〜10/4 20:00", 12., false);
        let len = m("・50 時間", 12., false);
        assert_eq!(bar(&st, None, meta, 2000., &m).1, meta);
        assert_eq!(bar(&st, None, meta, small + date + len, &m).1, "10/2 18:00〜10/4 20:00・50 時間");
        let (b, word) = bar(&st, None, meta, small + date, &m);
        assert_eq!(word, "10/2 18:00〜10/4 20:00");
        assert!(!b.items.iter().any(|i| matches!(i, Item::Label(..))), "「範囲」の言葉も出さない");
        assert_eq!(without_len("直近 14 日 9/20〜10/3（現場歴）"), "直近 14 日 9/20〜10/3");
        assert_eq!(without_len("10/2 18:00〜10/3 18:00・24 時間（いまに付いて動く）"), "10/2 18:00〜10/3 18:00");
        assert_eq!(without_len("直近 3 時間"), "直近 3 時間");
    }

    /// 日の欄の暦: 押した方の日の行にだけ出て、いまの範囲の始め・終わりが印になる
    #[test]
    fn calendar_opens_under_its_own_edge() {
        let t = |x: &str| sec(&json!(x)).unwrap();
        let st = State { w: Value::Null, now: t("2026-10-03 06:00:00"), span: Some((t("2026-10-02 18:00:00"), t("2026-10-04 20:00:00"))) };
        let cal = Some(("to".to_string(), Cal { month: "2026-10".into(), from: String::new() }));
        let v = pop(&WinIn { fix: true, cal, ..Default::default() }, &st);
        assert!(v.edges[0].cal.is_none());
        let c = v.edges[1].cal.as_ref().unwrap();
        assert_eq!(c.title, "2026年10月");
        assert_eq!(c.days.iter().filter(|d| d.end).map(|d| d.n).collect::<Vec<_>>(), [2, 4]);
        assert!(c.days[2].inside && c.days[2].today);
    }

    fn day() -> Value {
        json!({"kind": "gantt", "now": "2026-10-03 22:30:00", "total": {"rate": 0.625, "busyMin": 900, "shiftMin": 1440},
            "equips": [{"name": "A", "view": ["2026-10-02 07:00:00", "2026-10-03 07:00:00"], "noEnd": 2, "why": {"作業終了が空": 2}},
                {"name": "B", "view": ["2026-10-02 08:00:00", "2026-10-03 08:00:00"], "noEnd": 1, "why": {"作業終了に時刻が無い": 1}},
                {"name": "C", "noEnd": 1, "why": {}}, {"name": "D"}]})
    }

    #[test]
    fn next_range_by_chip() {
        let st = |w: Value| State { w, ..state(&json!({}), &day()) };
        let none = st(Value::Null);
        assert_eq!(act("ow-seth=48", &none), Some(json!({"mode": "now", "h": 48, "at": 0.75})), "期間の日からは右から 1/4 で始める");
        assert_eq!(act("ow-setat=1", &none), Some(json!({"mode": "now", "h": 24, "at": 1})), "期間の日からは 24 時間で始める");
        let now = st(json!({"mode": "now", "h": 6, "at": 0.5}));
        assert_eq!(act("ow-setat=0.75", &now), Some(json!({"mode": "now", "h": 6, "at": 0.75})), "長さは前のまま");
        assert_eq!(act("ow-set=period", &now), Some(Value::Null));
        // 範囲は 10/2 7:00〜10/3 8:00（25 時間）。1/4 は 6 時間
        assert_eq!(act("ow-nudge=-1", &none), Some(json!({"mode": "fix", "from": "2026-10-02 01:00", "to": "2026-10-03 02:00"})));
        assert_eq!(act("ow-step=to,24", &none), Some(json!({"mode": "fix", "from": "2026-10-02 07:00", "to": "2026-10-04 08:00"})));
        let short = State { span: Some((none.now - 3600., none.now)), ..none.clone() };
        assert_eq!(
            act("ow-step=from,24", &short),
            Some(json!({"mode": "fix", "from": "2026-10-03 21:30", "to": "2026-10-04 22:30"})),
            "始めが終わりを追い越したら 1 時間は残し、終わりも動かす"
        );
        assert_eq!(act("ow-open=fix", &none), None);
        assert_eq!(
            typed(("2026/10/04", 3), ("2026-10-02", 9)),
            Some(json!({"mode": "fix", "from": "2026-10-02 09:00", "to": "2026-10-04 03:00"})),
            "逆に打っても読める"
        );
        assert_eq!(typed(("2026/10/", 3), ("2026-10-02", 9)), None);
    }

    #[test]
    fn words_of_the_range() {
        let d = day();
        assert_eq!(text(&json!({}), &d), "10/2 7:00〜10/3 8:00・25 時間");
        let mut d = d;
        d["window"] = json!(["2026-10-03 18:00:00", "2026-10-04 00:00:00"]);
        let p = with_view(&json!({"id": "g", "visual": "gantt"}), &json!({"g": {"mode": "now", "h": 6, "at": 0.75}}));
        assert_eq!(text(&p, &d), "10/3 18:00〜0:00・6 時間（いまに付いて動く）", "同じ日の終わりは日を言わない");
        assert_eq!(with_view(&json!({"id": "g", "visual": "bar"}), &json!({"g": {"mode": "now"}})), json!({"id": "g", "visual": "bar"}));
        let v = pop(&WinIn::default(), &state(&p, &d));
        assert_eq!((v.at, v.say.as_str()), (Some(0.75), "10/3 18:00〜10/4 0:00"));
        let v = pop(&WinIn { fix: true, ..Default::default() }, &state(&json!({}), &day()));
        assert_eq!((v.at, v.say.as_str()), (None, "10/2 7:00〜10/3 8:00（いまは範囲の外）"));
        assert_eq!((v.edges[1].date.as_str(), v.edges[1].hour), ("2026-10-03", 8));
    }

    #[test]
    fn chips_fold_when_the_words_would_be_cut() {
        let m = |t: &str, z: f32, _: bool| t.chars().count() as f32 * z;
        let keys = |b: &Bar| {
            b.items.iter().flat_map(|i| if let Item::Chips(c) = i { c.clone() } else { vec![] }).map(|c| (c.key, c.on)).collect::<Vec<_>>()
        };
        let st = State { w: json!({"mode": "now", "h": 24, "at": 0.75}), ..state(&json!({}), &day()) };
        let full = bar(&st, None, "実績", 2000., &m).0;
        assert_eq!(keys(&full).iter().filter(|k| k.1).map(|k| k.0.as_str()).collect::<Vec<_>>(), ["ow-seth=24", "ow-setat=0.75"]);
        let small = bar(&st, Some(false), "実績", 500., &m).0;
        assert_eq!(keys(&small).iter().map(|k| k.0.as_str()).collect::<Vec<_>>(), ["ow-set=period", "ow-open=now", "ow-open=fix"]);
        let Item::Chips(c) = &small.items[1] else { panic!() };
        assert_eq!((c[1].text.as_str(), c[1].on, c[1].open), ("24 時間・右から 1/4", true, true));
        let fixed = bar(&State { w: fix(0., 3600.), ..st }, None, "実績", 2000., &m).0;
        assert_eq!(keys(&fixed).last().map(|k| k.0.as_str()), Some("ow-nudge=1"), "日時の範囲だけ ◀ ▶ を出す");
    }

    #[test]
    fn badges_next_to_the_title() {
        let b = badge(&json!({"visual": "gantt"}), &day()).unwrap();
        assert_eq!(b.rate[..3], ["全体の稼働率", "63%", "稼働 15 時間 ／ 勤務 24 時間"]);
        let n = b.no_end.unwrap();
        assert_eq!((n[0].as_str(), n[1].as_str()), ("区間なし 4 本", "A・B ほか 1"));
        assert!(n[2].contains("A 2 本（作業終了が空 2 本）、B 1 本"));
        assert_eq!(badge(&json!({"visual": "bar"}), &day()), None);
    }
}

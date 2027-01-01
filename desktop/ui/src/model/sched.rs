//! スケジュール（設備ごとの作業予定と HOT コイル作業順）だけの見せる値（段 G5-3。今の画面の lotlist-schedule.js）。
//! 一覧そのもの（列・並べ替え・絞り込み…）は品質と同じ仕組みで、ここは設備の並び・表の上の段・作業の流れの図・行の区分の色を決める。
//! 数と行は中身（schedule.rs）が答えた物をそのまま見せる（画面で数え直さない）。

use chrono::{Datelike, Duration, NaiveDateTime, Timelike};
use serde_json::{json, Value};

/// 覚え（最後に見た設備・作業の流れの図を出すか）
pub const LAST: &str = "tpa.sch.equip.v1";
pub const FLOW: &str = "tpa.sch.timeline.v1";
/// HOT コイル作業順の設備のキー
pub const HOT: &str = "__HOT__";
/// 釜番の色（淡い 16 色。完了予定の早い釜番から順に）
const KAMA: [u32; 16] = [
    0xffd6a5, 0xcaffbf, 0x9bf6ff, 0xbdb2ff, 0xffc6ff, 0xfdffb6, 0xa0c4ff, 0xffadad, 0xd0f4de, 0xe4c1f9, 0xfcf6bd, 0xa9def9, 0xf1c0e8,
    0xcfbaf0, 0xb9fbc0, 0xfbe0c3,
];
/// 色の決まっていない設備の色（順に）
const OTHER: [u32; 4] = [0x7c3aed, 0x0891b2, 0xbe123c, 0x4d7c0f];
/// 釜番の無いロットの色
const NONE: u32 = 0xe5e7eb;
/// 時刻の順に並ぶ列（この列の昇順か、並べ替えなしのときだけ、日付の境に線を引く）
const TIMES: [&str; 6] = ["No", "完了予定", "完了予定日時", "開始予定", "開始予定日時", "HOT順"];

fn arr(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or(&[])
}

/// 値の字（無ければ空。数は小数点以下が無ければ整数で）。
fn t(v: &Value, k: &str) -> String {
    match &v[k] {
        Value::String(s) => s.clone(),
        Value::Number(n) => match n.as_f64().filter(|f| f.fract() == 0.) {
            Some(f) => format!("{f:.0}"),
            None => n.to_string(),
        },
        _ => String::new(),
    }
}

fn or<'a>(s: &'a str, none: &'a str) -> &'a str {
    if s.is_empty() {
        none
    } else {
        s
    }
}

fn cut(s: &str, from: usize, to: usize) -> String {
    s.chars().skip(from).take(to - from).collect()
}

fn time(s: &str) -> Option<NaiveDateTime> {
    NaiveDateTime::parse_from_str(&cut(s, 0, 16), "%Y-%m-%d %H:%M").ok()
}

/// 設備で決まる表の名。
pub fn table(equip: &str) -> &'static str {
    if equip == HOT {
        "HOT"
    } else {
        "予定"
    }
}

/// 列の見せ方の初めの形（列の設定を残していない表だけに使う）。
pub fn columns(table: &str) -> Value {
    // 日時・区分・停止の文が「…」で切れない幅（月/日 時:分 が 1 行に入る）
    let widths = json!({"完了予定": 100, "開始予定": 100, "区分": 76, "停止内容": 200});
    let formats = json!({"圧下率": {"type": "number", "decimals": 1, "suffix": "%"}});
    if table == "HOT" {
        return json!({"order": ["HOT順", "設備", "開始予定", "完了予定", "No", "ロットNo", "パス", "前工程", "釜番"],
            "hidden": ["区分", "停止内容", "総パス", "完了予定日時", "開始予定日時", "実績_設備ｺｰｽ", "設計_PIT炉番炉順"],
            "widths": widths, "formats": formats});
    }
    let prev = r#"regreplace(trim([実績_設備ｺｰｽ]), "^.* ", "")"#;
    let next = r#"if(split(trim([残仕掛設備ｺｰｽ]), " ", 1) = "", "完了", split(trim([残仕掛設備ｺｰｽ]), " ", 1))"#;
    json!({"order": ["No", "完了予定", "区分", "ロットNo", "パス", "総パス", "前工程", "設計_PIT炉番炉順", "材質", "入側板厚", "出側板厚",
            "圧下率", "冷延幅", "製品板厚", "製品幅", "形状", "用途名", "次工程", "停止内容"],
        "hidden": ["設備", "開始予定", "完了予定日時", "開始予定日時", "実績_設備ｺｰｽ", "次の設備"],
        "names": {"設計_PIT炉番炉順": "釜番"}, "formulas": {"前工程": prev, "次の設備": next}, "widths": widths, "formats": formats})
}

/// 設備の色（L-1 青・L-2 緑・L-3 橙。ほかは HOT の設備の並びの順に）。
pub fn eq_color(eq: &str, all: &[String]) -> u32 {
    match eq {
        "L-1" => 0x2563eb,
        "L-2" => 0x16a34a,
        "L-3" => 0xea580c,
        _ => OTHER[all.iter().position(|e| e == eq).unwrap_or(0) % OTHER.len()],
    }
}

/// 設備の 1 つ。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Equip {
    pub key: String,
    pub name: String,
    /// 予定の元の画面
    pub url: String,
    pub tip: String,
}

/// 設備の並び（/api/schedule の答え）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Meta {
    pub list: Vec<Equip>,
    pub hot: Vec<String>,
    /// 新しい予定を確かめる間隔（秒）
    pub auto: u64,
}

impl Meta {
    pub fn take(d: &Value) -> Self {
        let hot: Vec<String> = arr(&d["hot"]["equipments"]).iter().filter_map(Value::as_str).map(str::to_string).collect();
        let one = |e: &Value| {
            let name = t(e, "name");
            Equip { key: t(e, "key"), tip: format!("{name} の作業予定（予定の元）"), name, url: t(e, "viewUrl") }
        };
        let mut list: Vec<Equip> = arr(&d["equipments"]).iter().map(one).collect();
        if !hot.is_empty() {
            let tip = format!("{} で前工程が {} のロットを、完了予定の順にまとめた一覧", hot.join("・"), t(&d["hot"], "prevValue"));
            list.push(Equip { key: HOT.into(), name: t(&d["hot"], "title"), url: String::new(), tip });
        }
        Self { list, hot, auto: d["autoRefreshSec"].as_u64().unwrap_or(60).max(5) }
    }

    pub fn get(&self, key: &str) -> Option<&Equip> {
        self.list.iter().find(|e| e.key == key)
    }

    /// 開く設備（覚えた設備が無くなっていれば最初の設備）。
    pub fn next(&self, cur: &str) -> String {
        self.get(cur).or(self.list.first()).map(|e| e.key.clone()).unwrap_or_default()
    }
}

/// 行の区分の色。
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum Kind {
    Stop,
    Inspect,
    /// 次の工程も自分の設備
    Own,
}

pub fn kind(r: &Value) -> Option<Kind> {
    match r["区分"].as_str() {
        Some("設備停止") => Some(Kind::Stop),
        Some("点検") => Some(Kind::Inspect),
        _ => (!t(r, "次工程").is_empty() && t(r, "次工程") == t(r, "設備")).then_some(Kind::Own),
    }
}

/// 時刻の順に並んでいるか。sorts は（列・降順か）の先頭。
pub fn timed(first: Option<(&str, bool)>) -> bool {
    first.is_none_or(|(c, desc)| !desc && TIMES.contains(&c))
}

/// 上の行と日付が替わる所か。
pub fn day_turns(prev: &Value, r: &Value) -> bool {
    let day = |r: &Value| cut(&t(r, "完了予定"), 0, 5);
    !day(r).is_empty() && day(r) != day(prev)
}

/// 選んだ区分・釜番・設備（一覧の絞り込みに足す。設備を替えると外れる）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pick {
    pub kind: String,
    pub kama: Vec<String>,
    pub eq: Vec<String>,
}

fn flip(list: &mut Vec<String>, k: &str) {
    match list.iter().position(|x| x == k) {
        Some(i) => drop(list.remove(i)),
        None => list.push(k.into()),
    }
}

impl Pick {
    /// 札を押した（eq: は HOT の設備・空はすべて）。
    pub fn press(&mut self, key: &str) {
        match key.strip_prefix("eq:") {
            Some("") => self.eq.clear(),
            Some(eq) => flip(&mut self.eq, eq),
            None => self.kind = if self.kind == key { String::new() } else { key.into() },
        }
    }

    /// 釜番の札・図の帯を押した（None はすべて）。
    pub fn press_kama(&mut self, k: Option<&str>) {
        match k {
            Some(k) => flip(&mut self.kama, k),
            None => self.kama.clear(),
        }
    }

    /// 一覧の絞り込みに足す条件。d は一覧の答えの schedule。
    pub fn conds(&self, hot: bool, d: &Value) -> Vec<Value> {
        let one = |c: &str, v: Value| json!({"column": c, "op": "in", "value": v.to_string()});
        if hot {
            let set = |c: &str, l: &Vec<String>| (!l.is_empty()).then(|| one(c, json!(l)));
            return [set("釜番", &self.kama), set("設備", &self.eq)].into_iter().flatten().collect();
        }
        match self.kind.as_str() {
            "inspect" => vec![one("区分", json!(["点検"]))],
            "stop" => vec![one("区分", json!(["設備停止"]))],
            "miss" => vec![one("ロットNo", json!(arr(&d["summary"]["missLots"])))],
            _ => Vec::new(),
        }
    }
}

/// 札の色。
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum Look {
    Plain,
    Inspect,
    Stop,
    Miss,
    /// 0 本
    Empty,
}

/// 押して絞る丸い札。
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Chip {
    pub key: String,
    pub text: String,
    pub count: String,
    pub small: String,
    pub on: bool,
    pub look: Look,
    /// 頭の点の色（設備・釜番）
    #[serde(skip)]
    pub dot: Option<u32>,
    #[serde(skip)]
    pub tip: String,
}

/// 図の帯。place・width は図の幅を 1 とした所。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Band {
    pub kama: String,
    pub text: String,
    #[serde(skip)]
    pub place: f64,
    #[serde(skip)]
    pub width: f64,
    #[serde(skip)]
    pub color: u32,
    pub dim: bool,
    #[serde(skip)]
    pub tip: String,
}

/// 図の横の目盛り。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Tick {
    #[serde(skip)]
    pub place: f64,
    pub text: String,
    pub day: bool,
}

/// 設備 1 つの段。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Lane {
    pub eq: String,
    #[serde(skip)]
    pub color: u32,
    pub bands: Vec<Band>,
}

/// 作業の流れの図。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Flow {
    pub ticks: Vec<Tick>,
    pub lanes: Vec<Lane>,
    #[serde(skip)]
    pub now: Option<f64>,
}

/// HOT コイル作業順だけの物。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Hot {
    pub rule: String,
    pub notes: Vec<String>,
    /// 図（隠しているときは None・描ける予定が無ければ段が空）
    pub flow: Option<Flow>,
    pub kama: Vec<Chip>,
}

/// 表の上の段。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Strip {
    pub lead: (String, String),
    #[serde(skip)]
    pub lead_tip: &'static str,
    pub label: &'static str,
    pub chips: Vec<Chip>,
    /// 右の時刻（名・値）
    pub meta: Vec<(&'static str, String)>,
    #[serde(skip)]
    pub meta_tip: String,
    /// 予定の元に届かない
    pub down: bool,
    pub hot: Option<Hot>,
}

fn range(list: &[&Value]) -> String {
    let at: Vec<String> = list.iter().map(|r| t(r, "完了予定")).filter(|x| !x.is_empty()).collect();
    match (at.first(), at.last()) {
        (Some(a), Some(b)) => format!("{a} ～ {b}"),
        _ => "-".into(),
    }
}

/// 取った道の字。
fn via(v: &Value) -> String {
    if t(v, "engine").is_empty() {
        return String::new();
    }
    let proxy = t(v, "proxy");
    let way = if proxy.is_empty() { "直".to_string() } else { format!("プロキシ {proxy} 越し") };
    format!("取った係: 窓（Rust）・{}・{way}", if v["tls"] == true { "https" } else { "http" })
}

/// 設備ごとの予定の段。d は一覧の答えの schedule。
pub fn line(d: &Value, pick: &Pick) -> Strip {
    let m = &d["summary"];
    let n = |k: &str| or(&t(m, k), "0").to_string();
    let chip = |key: &str, text: &str, count: Option<String>, look: Look, tip: String| Chip {
        key: key.into(),
        text: text.into(),
        count: count.unwrap_or_default(),
        small: String::new(),
        on: pick.kind == key,
        look,
        dot: None,
        tip,
    };
    // 次の設備停止（同じ日なら時刻だけ）
    let next = t(&m["nextStop"], "time");
    let mut stop = chip("stop", "設備停止", Some(n("stop")), Look::Stop, "設備停止の行だけを出します".into());
    if !next.is_empty() {
        stop.tip += &format!("\n次の設備停止: {next} {}", t(&m["nextStop"], "text"));
        let same = cut(&next, 0, 5) == cut(&t(m, "first"), 0, 5);
        stop.small = format!("次 {}", if same { cut(&next, 6, 99) } else { next });
    }
    let mut chips = vec![
        chip("", "すべて", None, Look::Plain, "区分で絞らない".into()),
        chip("inspect", "点検", Some(n("inspect")), Look::Inspect, "点検の行（ロットNo か用途名に点検の言葉）だけを出します".into()),
        stop,
    ];
    if d["joined"] == true {
        let miss = arr(&m["missLots"]).len().to_string();
        let tip = "仕掛（データ元「仕掛」）に同じロットが無い製造の行だけを出します".into();
        chips.push(chip("miss", "仕掛に無い", Some(miss), Look::Miss, tip));
    }
    let err = t(m, "error");
    let down = (!err.is_empty()).then(|| format!("いまは予定の元に届きません（{err}）。前に取れた予定を出しています"));
    let tips: Vec<String> = down.into_iter().chain([via(&m["via"])]).filter(|x| !x.is_empty()).collect();
    let part = |k: &str, a: usize, b: usize| cut(or(&t(m, k), "-"), if t(m, k).is_empty() { 0 } else { a }, b);
    Strip {
        lead: (n("count"), format!("件 製造・ロット {}", n("lots"))),
        lead_tip: "設備停止・点検を除いた製造の行の数（2 パス目も 1 件と数える）と、ロットの数",
        label: "区分",
        chips,
        meta: vec![
            ("完了予定", format!("{} ～ {}", or(&t(m, "first"), "-"), or(&t(m, "last"), "-"))),
            ("予定の元の更新", part("updateTime", 5, 16)),
            ("取得", part("fetchedAt", 11, 16)),
        ],
        meta_tip: tips.join("\n"),
        down: !err.is_empty(),
        hot: None,
    }
}

/// 釜番と、その色（完了予定の早い順）。
fn kamas(all: &[Value]) -> Vec<(String, u32)> {
    let mut out: Vec<(String, u32)> = Vec::new();
    let mut seen = 0;
    for r in all {
        let k = t(r, "釜番").trim().to_string();
        if out.iter().any(|x| x.0 == k) {
            continue;
        }
        let color = if k.is_empty() { NONE } else { KAMA[seen % KAMA.len()] };
        seen += usize::from(!k.is_empty());
        out.push((k, color));
    }
    out
}

/// HOT コイル作業順の段。d は一覧の答えの schedule・all は絞り込む前の全部の行（HOT順）・flow は図を出すか。
pub fn hot(d: &Value, all: &[Value], pick: &Pick, flow_on: bool, now: NaiveDateTime) -> Strip {
    let h = &d["hot"];
    let eqs: Vec<String> = arr(&h["equipments"]).iter().filter_map(Value::as_str).map(str::to_string).collect();
    let prev = or(&t(h, "prevValue"), "HOT").to_string();
    let every = |on: bool, key: &str, tip: &str| Chip {
        key: key.into(),
        text: "すべて".into(),
        count: String::new(),
        small: String::new(),
        on,
        look: Look::Plain,
        dot: None,
        tip: tip.into(),
    };
    let of_eq = |eq: &String| {
        let list: Vec<&Value> = all.iter().filter(|r| t(r, "設備") == *eq).collect();
        let when = if list.is_empty() { "予定なし".to_string() } else { range(&list) };
        Chip {
            key: format!("eq:{eq}"),
            text: eq.clone(),
            count: format!("{} 本", list.len()),
            small: String::new(),
            on: pick.eq.contains(eq),
            look: if list.is_empty() { Look::Empty } else { Look::Plain },
            dot: Some(eq_color(eq, &eqs)),
            tip: format!("{eq}: {when}（押すとこの設備だけを出します）"),
        }
    };
    let colors = kamas(all);
    let of_kama = |(k, c): &(String, u32)| {
        let list: Vec<&Value> = all.iter().filter(|r| t(r, "釜番").trim() == k).collect();
        let mut per: Vec<(String, usize)> = Vec::new();
        for r in &list {
            let eq = t(r, "設備");
            match per.iter_mut().find(|x| x.0 == eq) {
                Some(x) => x.1 += 1,
                None => per.push((eq, 1)),
            }
        }
        let small: Vec<String> = per.iter().map(|(e, n)| if *n > 1 { format!("{e}×{n}") } else { e.clone() }).collect();
        Chip {
            key: k.clone(),
            text: or(k, "（釜番なし）").into(),
            count: list.len().to_string(),
            small: small.join(" "),
            on: pick.kama.contains(k),
            look: Look::Plain,
            dot: Some(*c),
            tip: range(&list),
        }
    };
    let mut notes = Vec::new();
    if t(h, "kamaColumn").is_empty() {
        notes.push(format!("仕掛に「{}」の列が無いため、釜番は空欄です", or(&t(h, "kamaConfigured"), "設計_PIT炉番炉順")));
    }
    if t(h, "resultColumn").is_empty() {
        notes.push("仕掛に「実績_設備ｺｰｽ」の列が無いため、前工程を見分けられません".into());
    }
    let left = |k: &str| h["counts"][k].as_u64().filter(|n| *n > 0);
    notes.extend(left("noMaster").map(|n| format!("仕掛に無いロット {n} 件は前工程が分からないため除きました")));
    notes.extend(left("otherNext").map(|n| format!("前工程が HOT でも次の設備が別のロット {n} 件は除きました")));
    notes.extend(arr(&h["errors"]).iter().filter_map(Value::as_str).map(str::to_string));
    let ways: Vec<String> =
        eqs.iter().map(|e| (e, via(&d["perEquipment"][e]["via"]))).filter(|x| !x.1.is_empty()).map(|(e, v)| format!("{e}: {v}")).collect();
    Strip {
        lead: (all.len().to_string(), format!("本 対象（前工程 {prev}）")),
        lead_tip: "HOT コイル作業順に並んだロットの数",
        label: "設備",
        chips: std::iter::once(every(pick.eq.is_empty(), "eq:", "設備で絞らない")).chain(eqs.iter().map(of_eq)).collect(),
        meta: vec![("完了予定", range(&all.iter().collect::<Vec<_>>()))],
        meta_tip: ways.join("\n"),
        down: false,
        hot: Some(Hot {
            rule: format!(
                "{} の予定から、前工程（実績_設備ｺｰｽ の最後）が {prev} で、次の設備（残仕掛設備ｺｰｽ の最初）がその設備のロットの 1 パス目を、完了予定の順に",
                eqs.join("・")
            ),
            notes,
            flow: flow_on.then(|| flow(all, &eqs, pick, &colors, now)),
            kama: if colors.is_empty() {
                Vec::new()
            } else {
                std::iter::once(every(pick.kama.is_empty(), "", "釜番で絞らない")).chain(colors.iter().map(of_kama)).collect()
            },
        }),
    }
}

fn flow(all: &[Value], eqs: &[String], pick: &Pick, colors: &[(String, u32)], now: NaiveDateTime) -> Flow {
    // 帯は開始予定（前の行の完了予定）～完了予定。開始が分からなければ 10 分の長さ
    let ten = Duration::minutes(10);
    let blocks: Vec<(&Value, NaiveDateTime, NaiveDateTime)> = all
        .iter()
        .filter_map(|r| {
            let end = time(&t(r, "完了予定日時"))?;
            let from = time(&t(r, "開始予定日時")).filter(|s| *s < end).unwrap_or(end - ten);
            Some((r, from, end))
        })
        .collect();
    let (Some(a), Some(b)) = (blocks.iter().map(|x| x.1).min(), blocks.iter().map(|x| x.2).max()) else {
        return Flow { ticks: Vec::new(), lanes: Vec::new(), now: None };
    };
    let pad = ten.max((b - a) / 100);
    let (a, b) = (a - pad, b + pad);
    let span = (b - a).num_seconds() as f64;
    let place = |x: NaiveDateTime| (x - a).num_seconds() as f64 / span;
    let hours = span / 3600.;
    let step = [(12., 1), (24., 2), (48., 3)].into_iter().find(|x| hours <= x.0).map_or(6, |x| x.1);
    let mut at = a.date().and_hms_opt(a.hour(), 0, 0).unwrap_or(a) + Duration::hours(1);
    let mut ticks = Vec::new();
    while at < b {
        if at.hour().is_multiple_of(step) {
            let day = at.hour() == 0;
            let text = if day { format!("{}/{}", at.month(), at.day()) } else { at.format("%H:00").to_string() };
            ticks.push(Tick { place: place(at), text, day });
        }
        at += Duration::hours(1);
    }
    let band = |eq: &str, r: &Value, from: NaiveDateTime, end: NaiveDateTime| {
        let kama = t(r, "釜番").trim().to_string();
        let g = |k: &str| t(r, k);
        Band {
            text: or(&kama, &g("ロットNo")).into(),
            place: place(from),
            width: (end - from).num_seconds() as f64 / span,
            color: colors.iter().find(|x| x.0 == kama).map_or(NONE, |x| x.1),
            dim: !pick.kama.is_empty() && !pick.kama.contains(&kama),
            tip: format!(
                "{eq}　{} ～ {}\nロット {}\n釜番 {}\n{} {}→{} × {}",
                or(&g("開始予定"), "?"),
                g("完了予定"),
                g("ロットNo"),
                or(&kama, "なし"),
                g("材質"),
                g("入側板厚"),
                g("出側板厚"),
                g("冷延幅")
            ),
            kama,
        }
    };
    let lane = |eq: &String| Lane {
        eq: eq.clone(),
        color: eq_color(eq, eqs),
        bands: blocks.iter().filter(|x| t(x.0, "設備") == *eq).map(|(r, s, e)| band(eq, r, *s, *e)).collect(),
    };
    Flow { ticks, lanes: eqs.iter().map(lane).collect(), now: Some(now).filter(|n| *n > a && *n < b).map(place) }
}

/// 帯に入らない字を帯の上の 2 段に置く。bands は（帯の真ん中・字の幅・帯に入るか）→ 段（None は帯の中か、置けない）。
pub fn tags(bands: &[(f32, f32, bool)]) -> Vec<Option<usize>> {
    let mut ends = [f32::NEG_INFINITY; 2];
    bands
        .iter()
        .map(|(mid, w, fits)| {
            let row = ends.iter().position(|e| !fits && e + 4. <= mid - w / 2.)?;
            ends[row] = mid + w / 2.;
            Some(row)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(eq: &str, kama: &str, from: &str, end: &str) -> Value {
        json!({"設備": eq, "釜番": kama, "ロットNo": format!("{eq}{kama}"), "開始予定日時": from, "完了予定日時": end,
            "開始予定": cut(from, 5, 16).replace('-', "/"), "完了予定": cut(end, 5, 16).replace('-', "/"), "材質": "A1", "入側板厚": 6.0})
    }

    fn rows() -> Vec<Value> {
        vec![
            row("L-1", "P1", "2026-10-03 08:00", "2026-10-03 09:00"),
            row("L-2", "P2", "2026-10-03 09:30", "2026-10-03 09:20"),
            row("L-1", "P1 ", "2026-10-03 22:30", "2026-10-04 01:00"),
            row("L-1", "", "", "2026-10-04 02:00"),
        ]
    }

    /// 設備の並びの終わりに HOT。覚えた設備が無くなっていれば最初の設備。
    #[test]
    fn hot_comes_after_the_equipments() {
        let d = json!({"equipments": [{"key": "L-1", "name": "L-1", "viewUrl": "http://x"}], "autoRefreshSec": 30,
            "hot": {"equipments": ["L-1", "L-2"], "title": "HOTコイル作業順", "prevValue": "HOT"}});
        let m = Meta::take(&d);
        assert_eq!(m.list.iter().map(|e| e.key.as_str()).collect::<Vec<_>>(), ["L-1", HOT]);
        assert_eq!((m.next("L-9").as_str(), m.next(HOT).as_str(), m.auto), ("L-1", HOT, 30));
        assert_eq!(m.list[1].tip, "L-1・L-2 で前工程が HOT のロットを、完了予定の順にまとめた一覧");
        assert_eq!((Meta::take(&json!({"hot": {"equipments": []}})).next("x"), eq_color("L-7", &m.hot)), (String::new(), OTHER[0]));
    }

    /// 行の色と日付の境。時刻の順に並んでいないときは境を引かない。
    #[test]
    fn rows_show_their_kind_and_the_turn_of_the_day() {
        let r = |k: &str, next: &str| kind(&json!({"区分": k, "次工程": next, "設備": "L-1"}));
        assert_eq!(
            [r("設備停止", ""), r("点検", "L-1"), r("", "L-1"), r("", "L-2")],
            [Some(Kind::Stop), Some(Kind::Inspect), Some(Kind::Own), None]
        );
        assert!(timed(None) && timed(Some(("No", false))) && !timed(Some(("No", true))) && !timed(Some(("材質", false))));
        let day = |s: &str| json!({"完了予定": s});
        assert!(day_turns(&day("10/03 23:50"), &day("10/04 00:10")) && !day_turns(&day("10/03 08:00"), &day("10/03 09:00")));
        assert!(!day_turns(&day("10/03 08:00"), &day("")));
    }

    /// 札の選びは、設備の予定では区分 1 つ・HOT では釜番と設備をいくつでも。
    #[test]
    fn picks_become_conditions() {
        let d = json!({"summary": {"missLots": ["A", "B"]}});
        let mut p = Pick::default();
        assert!(p.conds(false, &d).is_empty());
        p.press("stop");
        assert_eq!(p.conds(false, &d), [json!({"column": "区分", "op": "in", "value": "[\"設備停止\"]"})]);
        p.press("miss");
        assert_eq!(p.conds(false, &d)[0]["value"], "[\"A\",\"B\"]");
        p.press("miss");
        assert!(p.kind.is_empty());
        p.press("eq:L-1");
        p.press_kama(Some("P1"));
        p.press_kama(Some(""));
        assert_eq!(p.conds(true, &d).iter().map(|c| c["value"].as_str().unwrap()).collect::<Vec<_>>(), ["[\"P1\",\"\"]", "[\"L-1\"]"]);
        p.press_kama(Some("P1"));
        p.press("eq:");
        assert_eq!((p.kama.clone(), p.eq.len()), (vec![String::new()], 0));
    }

    /// 設備の段: 次の停止は同じ日なら時刻だけ。届かないときは前の予定と知らせる。
    #[test]
    fn line_says_the_numbers_of_the_answer() {
        let mut d = json!({"joined": true, "summary": {"count": 42, "lots": 40, "inspect": 2, "stop": 3, "missLots": ["A"], "first": "10/03 08:12",
            "last": "10/05 01:00", "nextStop": {"time": "10/03 12:00", "text": "点検（7分）"}, "updateTime": "2026/10/03 08:00:11",
            "fetchedAt": "2026/10/03 08:05:00", "via": {"engine": "rs", "tls": true}}});
        let v = line(&d, &Pick { kind: "stop".into(), ..Pick::default() });
        let text = |c: &Chip| format!("{}{}{}{}", if c.on { "*" } else { "" }, c.text, c.count, c.small);
        assert_eq!(v.chips.iter().map(text).collect::<Vec<_>>(), ["すべて", "点検2", "*設備停止3次 12:00", "仕掛に無い1"]);
        assert_eq!(v.lead, ("42".into(), "件 製造・ロット 40".into()));
        assert_eq!(v.meta.iter().map(|m| m.1.as_str()).collect::<Vec<_>>(), ["10/03 08:12 ～ 10/05 01:00", "10/03 08:00", "08:05"]);
        assert_eq!((v.meta_tip.as_str(), v.down), ("取った係: 窓（Rust）・https・直", false));
        d["summary"]["error"] = json!("時間切れ");
        d["summary"]["nextStop"]["time"] = json!("10/04 12:00");
        d["joined"] = json!(false);
        let v = line(&d, &Pick::default());
        assert!(v.down && v.meta_tip.starts_with("いまは予定の元に届きません（時間切れ）") && v.chips.len() == 3);
        assert_eq!((v.chips[2].small.as_str(), v.chips[0].on), ("次 10/04 12:00", true));
        assert_eq!(line(&json!({}), &Pick::default()).meta[1].1, "-");
    }

    /// HOT の段: 数は絞り込む前の全部の行で。釜番の色は早い順・釜番なしは灰。
    #[test]
    fn hot_counts_every_row() {
        let d = json!({"hot": {"equipments": ["L-1", "L-2", "L-3"], "prevValue": "HOT", "kamaColumn": "釜", "resultColumn": "",
            "counts": {"noMaster": 2, "otherNext": 0}, "errors": ["L-3: 届きません"]}});
        let p = Pick { kama: vec!["P2".into()], ..Pick::default() };
        let v = hot(&d, &rows(), &p, true, time("2026-10-03 12:00").unwrap());
        assert_eq!(
            v.chips.iter().map(|c| format!("{}{}", c.text, c.count)).collect::<Vec<_>>(),
            ["すべて", "L-13 本", "L-21 本", "L-30 本"]
        );
        assert_eq!((v.chips[3].look, v.chips[0].on, v.lead.0.as_str()), (Look::Empty, true, "4"));
        let h = v.hot.unwrap();
        assert_eq!(h.notes.len(), 3);
        assert_eq!(
            h.kama.iter().map(|c| format!("{}{} {}", c.text, c.count, c.small)).collect::<Vec<_>>(),
            ["すべて ", "P12 L-1×2", "P21 L-2", "（釜番なし）1 L-1"]
        );
        assert_eq!((h.kama[1].dot, h.kama[3].dot, h.kama[2].on), (Some(KAMA[0]), Some(NONE), true));
        let f = h.flow.unwrap();
        assert_eq!(f.lanes.iter().map(|l| l.bands.len()).collect::<Vec<_>>(), [3, 1, 0]);
        assert!(f.lanes[0].bands[0].dim && !f.lanes[1].bands[0].dim);
        // 開始が完了より後・開始の無い帯は 10 分
        let min = |b: &Band| b.width / f.lanes[0].bands[0].width * 60.;
        assert!((min(&f.lanes[1].bands[0]) - 10.).abs() < 0.01 && (min(&f.lanes[0].bands[2]) - 10.).abs() < 0.01);
        assert_eq!(f.ticks.iter().map(|t| t.text.as_str()).collect::<Vec<_>>()[..2], ["08:00", "10:00"]);
        assert_eq!(f.ticks.iter().filter(|t| t.day).map(|t| t.text.as_str()).collect::<Vec<_>>(), ["10/4"]);
        assert!(f.now.is_some_and(|n| n > 0.2 && n < 0.3));
        assert!(hot(&d, &[], &p, false, time("2026-10-03 12:00").unwrap()).hot.unwrap().flow.is_none());
        assert!(hot(&d, &[], &p, true, time("2026-10-03 12:00").unwrap()).hot.unwrap().flow.unwrap().lanes.is_empty());
    }

    /// 列の初めの形は表ごと。予定の表だけ、前工程と次の設備を式の列で足す。
    #[test]
    fn columns_start_with_a_layout_per_table() {
        let (plan, hot) = (columns(table("L-1")), columns(table(HOT)));
        assert_eq!((&plan["order"][0], &hot["order"][0]), (&json!("No"), &json!("HOT順")));
        assert_eq!((&plan["names"]["設計_PIT炉番炉順"], &plan["widths"]["完了予定"]), (&json!("釜番"), &json!(100)));
        assert!(plan["formulas"]["前工程"].is_string() && hot["formulas"].is_null());
    }

    /// 帯に入らない字は上の 2 段へ。どちらにも重なる物は出さない。
    #[test]
    fn long_names_go_above_in_two_rows() {
        assert_eq!(
            tags(&[(20., 30., false), (30., 30., false), (40., 30., false), (45., 30., true), (60., 30., false)]),
            [Some(0), Some(1), None, None, Some(0)]
        );
    }
}

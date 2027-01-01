//! マスタ管理の「利用状況」: PC ごとの一覧（並べ替え・絞り込み・使用の許可・版）と、使用の履歴。
//! 中身の箱の答え（GET /api/presence・/api/presence/sessions）を、見せる字と押せる手にする。描く所は view/master/fleet.rs。

use std::cmp::Ordering;

use serde_json::{json, Value};

use super::conv::{arr, word};
use super::lotflow::natural;
use super::numfmt::to_fixed;
use super::pivot::comma;

/// 並べ方を覚える名（今の画面と同じ）。
pub const SORT: &str = "tpa.presence.sort";
/// 指示（使用の禁止・更新）を読むのは、この版から。前の版の PC には、次に開いて配る版になったときから効く。
const SINCE: &str = "3.195.0";

pub struct Col {
    pub key: &'static str,
    pub label: &'static str,
    pub num: bool,
    /// 初めに押したときの向き（使った日・回数・時間は、多い・新しい方から）
    down: bool,
}

const fn col(key: &'static str, label: &'static str, num: bool, down: bool) -> Col {
    Col { key, label, num, down }
}

pub const COLS: [Col; 8] = [
    col("pc", "PC名", false, false),
    col("login", "ログインID", false, false),
    col("role", "権限区分", false, false),
    col("allow", "使用の許可", false, false),
    col("last", "最後に使った", false, true),
    col("ver", "版", false, false),
    col("count", "回数", true, true),
    col("time", "時間", true, true),
];

/// 版を数の組で読む（読めない所は 0）。
pub(super) fn nums(v: &Value) -> [u32; 3] {
    let mut out = [0; 3];
    for (o, t) in out.iter_mut().zip(word(v).split('.')) {
        *o = t.parse().unwrap_or(0);
    }
    out
}

fn ban(x: &Value) -> Option<&Value> {
    Some(&x["order"]["ban"]).filter(|v| v.is_object())
}

fn cut(x: &Value) -> Option<&Value> {
    Some(&x["revoked"]).filter(|v| v.is_object())
}

fn old(x: &Value) -> bool {
    nums(&x["version"]) < nums(&json!(SINCE))
}

fn online(x: &Value) -> bool {
    x["online"] == true
}

/// 並べ方（列の番号・大きい方から）。
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Sort {
    pub at: usize,
    pub down: bool,
}

impl Sort {
    pub fn read(memo: &Value) -> Self {
        let at = COLS.iter().position(|c| memo["k"] == c.key);
        at.map_or(Sort { at: 5, down: false }, |at| Sort { at, down: memo["d"].as_f64() < Some(0.) })
    }

    pub fn memo(self) -> Value {
        json!({"k": COLS[self.at].key, "d": if self.down { -1 } else { 1 }})
    }

    /// 見出しを押す: 同じ列なら逆に、別の列ならその列の初めの向きで。
    pub fn press(self, at: usize) -> Self {
        Sort { at, down: if at == self.at { !self.down } else { COLS[at].down } }
    }

    /// 同じ値の中は、使っている PC → PC名 → ログインID の順。
    fn cmp(self, a: &Value, b: &Value, roles: &[Value]) -> Ordering {
        let text = |k: &str| natural(word(&a[k]), word(&b[k]));
        let num = |k: &str| a[k].as_f64().unwrap_or(0.).total_cmp(&b[k].as_f64().unwrap_or(0.));
        let role = |x: &Value| roles.iter().position(|r| *r == x["role"]);
        let may = |x: &Value| if ban(x).is_some() { 0 } else { 2 - u8::from(cut(x).is_some()) };
        let o = match COLS[self.at].key {
            "role" => role(a).cmp(&role(b)),
            "allow" => may(a).cmp(&may(b)),
            "last" => online(a).cmp(&online(b)).then_with(|| word(&a["lastAt"]).cmp(word(&b["lastAt"]))),
            "ver" => nums(&a["version"]).cmp(&nums(&b["version"])),
            "count" => num("sessions"),
            "time" => num("totalSec"),
            k => text(k),
        };
        let o = if self.down { o.reverse() } else { o };
        o.then_with(|| online(b).cmp(&online(a))).then_with(|| text("pc")).then_with(|| text("login"))
    }
}

/// 上の札で絞る。
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Filter {
    #[default]
    All,
    Online,
    Banned,
    Outdated,
}

impl Filter {
    pub const ALL: [Filter; 4] = [Filter::All, Filter::Online, Filter::Banned, Filter::Outdated];

    pub fn say(self) -> (&'static str, &'static str) {
        match self {
            Filter::All => ("all", "すべて"),
            Filter::Online => ("online", "いま使っている"),
            Filter::Banned => ("banned", "使用禁止"),
            Filter::Outdated => ("outdated", "要更新"),
        }
    }

    fn has(self, x: &Value) -> bool {
        match self {
            Filter::All => true,
            Filter::Online => online(x),
            Filter::Banned => ban(x).is_some(),
            Filter::Outdated => x["outdated"] == true,
        }
    }
}

/// 版のそばに出す 1 言。
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ver {
    Ok,
    /// 開発者の PC（最新版に数えない）
    Skip,
    Ban,
    Wait,
    /// 次に開くと更新
    Old,
    /// 更新させられる
    Go,
    /// 要更新（まだ指示できない）
    None,
}

pub fn ver(x: &Value, d: &Value) -> Ver {
    match () {
        _ if x["counted"] != true => Ver::Skip,
        _ if x["outdated"] != true => Ver::Ok,
        _ if ban(x).is_some() => Ver::Ban,
        _ if d["fleet"]["distributed"] != true => Ver::None,
        _ if old(x) => Ver::Old,
        _ if x["order"]["update"].is_object() => Ver::Wait,
        _ if d["can"]["canDisconnect"] == true => Ver::Go,
        _ => Ver::None,
    }
}

/// だれが・いつ・なぜ指示したか。
fn stamp(o: &Value) -> String {
    let or = |v: &Value, t: &str| if word(v).is_empty() { t.to_string() } else { word(v).to_string() };
    let pc = if word(&o["byPc"]).is_empty() { String::new() } else { format!("（{}）", word(&o["byPc"])) };
    let at: String = word(&o["at"]).chars().take(16).collect();
    let why = if word(&o["reason"]).is_empty() { String::new() } else { format!("・理由: {}", word(&o["reason"])) };
    format!("{}{pc}・{}{why}", or(&o["by"], "管理する人"), at.replace('T', " ").replace('-', "/"))
}

/// 使用の許可の升。
#[derive(Clone, PartialEq, Debug)]
pub enum Allow {
    /// 止められない（自分・開発者）と、その訳
    Always(&'static str),
    Switch {
        act: Act,
        word: &'static str,
        can: bool,
        why: String,
    },
}

/// 一覧で押せる手。
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    /// 止め方を選ぶ欄を出す（false: 開発者。切断だけ）
    Stop(bool),
    Unban,
    /// 切断を解く
    Allow,
    Update,
    Cancel,
    Forget,
}

pub fn allow(x: &Value, d: &Value) -> Allow {
    let can = &d["can"];
    let dev = x["role"] == "開発者";
    let may = can[if dev { "canDisconnectDeveloper" } else { "canDisconnect" }] == true;
    if x["key"] == d["me"] {
        return Allow::Always("自分の PC の使用は止められません");
    }
    if dev && cut(x).is_none() && !(online(x) && may) {
        return Allow::Always("開発者の PC の使用は止められません（全員が締め出されて戻せなくなるのを防ぐため）");
    }
    let (act, word_, why) = match (ban(x), cut(x)) {
        (Some(b), _) => (Act::Unban, "禁止", format!("{}。押すと許可に戻します", stamp(b))),
        (_, Some(c)) => {
            let min = (c["remainingSec"].as_f64().unwrap_or(0.) / 60.).ceil();
            (Act::Allow, "切断中", format!("{} が切断・あと約 {min} 分（マスタに書けません）。押すとすぐ解きます", word(&c["by"])))
        }
        _ if dev => {
            (Act::Stop(false), "許可", "押すと、5 分だけの切断（マスタに書けなくする）を選べます。開発者の使用の禁止はできません".into())
        }
        _ => (Act::Stop(true), "許可", "押すと、使用の禁止か、5 分だけの切断（マスタに書けなくする）を選べます".into()),
    };
    Allow::Switch { act, word: word_, can: may, why }
}

/// 使った時間。
pub fn hours(sec: u64) -> String {
    if sec >= 3600 {
        format!("{} 時間", to_fixed(sec as f64 / 3600., 1))
    } else {
        format!("{} 分", (sec + 30) / 60)
    }
}

/// いつ使ったか（now・at はこの PC の時計の「年-月-日T時:分:秒」）。
pub fn ago(at: &str, now: chrono::NaiveDateTime) -> String {
    let Ok(t) = chrono::NaiveDateTime::parse_from_str(at, "%Y-%m-%dT%H:%M:%S%.f") else { return "-".into() };
    match (now - t).num_seconds() {
        s if s < 90 => "いま".into(),
        s if s < 3600 => format!("{} 分前", (s + 30) / 60),
        s if s < 86400 => format!("{} 時間前", (s + 1800) / 3600),
        _ => at[..10].replace('-', "/"),
    }
}

/// 一覧の 1 行。
#[derive(Clone, PartialEq, Debug)]
pub struct Line {
    pub key: String,
    pub pc: String,
    pub me: bool,
    pub banned: bool,
    pub login: String,
    pub role: String,
    pub allow: Allow,
    pub last: String,
    pub online: bool,
    pub at: String,
    pub version: String,
    /// 版のそばの 1 言（種類・字・訳）
    pub ver: (Ver, &'static str, String),
    pub count: String,
    pub time: String,
    /// 記録を消せる（使っていない・禁止していない）
    pub forget: bool,
}

fn or_dash(v: &Value) -> String {
    Some(word(v)).filter(|t| !t.is_empty()).unwrap_or("-").to_string()
}

fn ver_word(x: &Value, d: &Value) -> (Ver, &'static str, String) {
    let to = word(&d["fleet"]["latest"]);
    let v = ver(x, d);
    let (t, why) = match v {
        Ver::Ok => ("✓ 最新", "いまの配る版です".into()),
        Ver::Skip => ("対象外", "開発者の PC は試しの版を使うので最新版に数えません".into()),
        Ver::Ban if old(x) => {
            ("次に開くと禁止", format!("版 {SINCE} より前の PC は禁止の指示を読みません。次に開き直して {to} になったときから止まります"))
        }
        Ver::Ban => ("禁止中", "使用を許可に戻してから更新させられます".into()),
        Ver::None => ("要更新", format!("最新版は {to}。「アプリの配布」で配る版を決めると、ここから更新させられます")),
        Ver::Old => (
            "次に開くと更新",
            format!("版 {SINCE} より前の PC には、開いたままの更新の指示が届きません。次に開き直したとき {to} になります"),
        ),
        Ver::Wait => ("更新待ち", format!("{}。相手が {to} で開き直すと消えます", stamp(&x["order"]["update"]))),
        Ver::Go => ("更新させる", format!("{to} への更新を指示します（確かめの欄が出ます）")),
    };
    (v, t, why)
}

pub fn items(d: &Value) -> &[Value] {
    arr(&d["fleet"]["items"])
}

pub fn lines(d: &Value, f: Filter, s: Sort, now: chrono::NaiveDateTime) -> Vec<Line> {
    let mut list: Vec<&Value> = items(d).iter().filter(|x| f.has(x)).collect();
    list.sort_by(|a, b| s.cmp(a, b, arr(&d["roles"])));
    let one = |x: &Value| Line {
        key: word(&x["key"]).into(),
        pc: or_dash(&x["pc"]),
        me: x["key"] == d["me"],
        banned: ban(x).is_some(),
        login: or_dash(&x["login"]),
        role: word(&x["role"]).into(),
        allow: allow(x, d),
        last: if online(x) { "● 使用中".into() } else { ago(word(&x["lastAt"]), now) },
        online: online(x),
        at: word(&x["lastAt"]).into(),
        version: or_dash(&x["version"]),
        ver: ver_word(x, d),
        count: format!("{} 回", comma(x["sessions"].as_u64().unwrap_or(0))),
        time: hours(x["totalSec"].as_f64().unwrap_or(0.) as u64),
        forget: !online(x) && d["can"]["canForget"] == true && ban(x).is_none(),
    };
    list.into_iter().map(one).collect()
}

/// 上の札: 絞り・台数・要更新の内訳（更新させられない台数とその理由）。
pub fn cards(d: &Value) -> Vec<(Filter, usize, String)> {
    let n = |k: Ver| items(d).iter().filter(|x| ver(x, d) == k).count();
    let why = [(Ver::Wait, "更新待ち"), (Ver::Old, "次に開くと更新"), (Ver::Ban, "禁止中"), (Ver::None, "配る版が未決定")];
    let why: Vec<String> = why.into_iter().filter(|(k, _)| n(*k) > 0).map(|(k, t)| format!("{t} {}", n(k))).collect();
    let one = |f: Filter| {
        let n = items(d).iter().filter(|x| f.has(x)).count();
        (f, n, if f == Filter::Outdated && n > 0 { why.join("・") } else { String::new() })
    };
    Filter::ALL.into_iter().map(one).collect()
}

/// 更新させられる PC。
pub fn goers(d: &Value) -> Vec<&Value> {
    items(d).iter().filter(|x| ver(x, d) == Ver::Go).collect()
}

/// 配る版の札（名前・版・訳）。
pub fn latest(d: &Value) -> [String; 3] {
    let (a, c) = if d["fleet"]["distributed"] == true {
        ("配る版", "「アプリの配布」で決めた版")
    } else {
        ("最新版", "使っている版のうち最も新しい物")
    };
    [a.into(), or_dash(&d["fleet"]["latest"]), c.into()]
}

/// 記録の置き場（言葉・場所）。
pub fn place(d: &Value) -> (String, String) {
    let t = if d["shared"] == true {
        "共有フォルダ"
    } else {
        "この PC の中だけ（共有フォルダが決まっていません）"
    };
    (format!("記録の置き場: {t}"), word(&d["dir"]).into())
}

pub fn empty(f: Filter) -> String {
    match f {
        Filter::All => "まだ記録がありません。".into(),
        f => format!("「{}」の PC はありません。", f.say().1),
    }
}

/// 止め方を選ぶ欄: 題・選べる止め方（禁止か・名前・訳）・前の版の断り。
#[derive(Clone, PartialEq, Debug)]
pub struct StopAsk {
    pub title: String,
    pub ways: Vec<(bool, &'static str, &'static str)>,
    pub note: Option<String>,
}

pub fn stop_ask(x: &Value) -> StopAsk {
    let dev = x["role"] == "開発者";
    let mut ways = Vec::new();
    if !dev {
        let t = "許可に戻すまで、この PC とログインID の組ではアプリを使えず、相手の保存していない変更も保存できません。";
        ways.push((true, "使用を禁止する", t));
    }
    if online(x) && cut(x).is_none() {
        ways.push((false, "5 分だけマスタに書けなくする（切断）", "画面は見られます。5 分で自動で戻ります。"));
    }
    let note = (!dev && old(x)).then(|| {
        let v = or_dash(&x["version"]);
        format!("この PC の版（{v}）は禁止の指示を読みません。次に開いて新しい版になったときから止まります。")
    });
    StopAsk { title: format!("{} ／ {} の使用を止めますか", word(&x["pc"]), word(&x["login"])), ways, note }
}

/// 更新させる前の確かめ: 使用中・使っていない PC と、（全部のとき）外れる PC とその理由。
#[derive(Clone, PartialEq, Debug)]
pub struct UpdateAsk {
    pub title: String,
    pub parts: Vec<(String, Vec<String>, &'static str)>,
    pub left: Vec<String>,
    pub yes: String,
}

pub fn update_ask(d: &Value, list: &[&Value], all: bool) -> UpdateAsk {
    let to = word(&d["fleet"]["latest"]);
    let on = "相手の画面に知らせ、5 分後に開き直します（相手は 1 回だけ 5 分延ばせます）。保存していない変更があれば、相手が答えるまで待ちます。";
    let part = |t: &str, want: bool, say: &'static str| {
        let pcs: Vec<String> = list.iter().filter(|x| online(x) == want).map(|x| word(&x["pc"]).into()).collect();
        (!pcs.is_empty()).then(|| (format!("{t} {} 台", pcs.len()), pcs, say))
    };
    let parts = [part("使用中", true, on), part("使っていない", false, "次に開いたとき、すぐに更新します。")];
    let why = [(Ver::Wait, "更新待ち"), (Ver::Ban, "使用禁止中"), (Ver::Old, "次に開くと更新")];
    let left =
        |(k, t): (Ver, &str)| items(d).iter().filter(|x| ver(x, d) == k).map(|x| format!("{}（{t}）", word(&x["pc"]))).collect::<Vec<_>>();
    let n = list.len();
    UpdateAsk {
        title: format!("{n} 台を {to} へ更新させますか"),
        parts: parts.into_iter().flatten().collect(),
        left: if all { why.into_iter().flat_map(left).collect() } else { Vec::new() },
        yes: format!("{n} 台を更新させる"),
    }
}

/// 使用の履歴の 1 行。
#[derive(Clone, PartialEq, Debug)]
pub struct Use {
    pub day: String,
    /// 上の行と同じ日（日付を出さず、日の区切りを目で追えるように）
    pub same: bool,
    pub from: String,
    /// 終わり（使っている最中は None）
    pub to: Option<String>,
    pub long: String,
    pub pc: String,
    pub login: String,
    pub role: String,
    pub version: String,
    /// 前の使い始めの版（ここで変わったとき）
    pub was: Option<String>,
}

fn day(at: &str) -> String {
    use chrono::Datelike;
    let Some(d) = at.get(..10).and_then(|d| chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()) else { return "-".into() };
    let w = ["日", "月", "火", "水", "木", "金", "土"][d.weekday().num_days_from_sunday() as usize];
    format!("{}（{w}）", d.format("%Y/%m/%d"))
}

pub fn uses(d: &Value) -> Vec<Use> {
    let mut last = String::new();
    let time = |v: &Value| word(v).get(11..16).unwrap_or("-").to_string();
    let one = |x: &Value| {
        let day = day(word(&x["start"]));
        let same = day == last;
        last.clone_from(&day);
        Use {
            day,
            same,
            from: time(&x["start"]),
            to: (x["live"] != true).then(|| time(&x["end"])),
            long: hours(x["sec"].as_f64().unwrap_or(0.) as u64),
            pc: or_dash(&x["pc"]),
            login: or_dash(&x["login"]),
            role: word(&x["role"]).into(),
            version: or_dash(&x["version"]),
            was: Some(word(&x["changedFrom"]).to_string()).filter(|t| !t.is_empty()),
        }
    };
    arr(&d["items"]).iter().map(one).collect()
}

/// 履歴をどの PC に絞っているか。
pub fn only(d: &Value, key: &str) -> String {
    arr(&d["items"]).first().map_or(key.into(), |x| format!("{} ／ {}", word(&x["pc"]), word(&x["login"])))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pc(pc: &str, v: &str, on: bool, more: Value) -> Value {
        let mut x = json!({"key": format!("{pc}@u"), "pc": pc, "login": "u", "role": "一般ユーザー", "version": v, "online": on,
            "counted": true, "outdated": v != "3.196.0", "lastAt": "2026-12-01T08:00:00", "sessions": 1200, "totalSec": 5400});
        for (k, v) in more.as_object().unwrap() {
            x[k] = v.clone();
        }
        x
    }

    fn fleet(items: Vec<Value>) -> Value {
        json!({"fleet": {"items": items, "latest": "3.196.0", "distributed": true}, "me": "ME@u",
            "can": {"canDisconnect": true, "canDisconnectDeveloper": true, "canForget": true}, "roles": ["開発者", "一般ユーザー"]})
    }

    fn now() -> chrono::NaiveDateTime {
        chrono::NaiveDate::from_ymd_opt(2026, 12, 1).unwrap().and_hms_opt(10, 0, 0).unwrap()
    }

    /// 並べ替え: 版は数として比べ、同じ値の中は使っている PC から。もう一度押すと逆、別の列は列ごとの向きから。
    #[test]
    fn versions_sort_as_numbers() {
        let list = vec![pc("B", "3.9.0", false, json!({})), pc("A", "3.10.0", false, json!({})), pc("C", "3.9.0", true, json!({}))];
        let d = fleet(list);
        let order = |s: Sort| lines(&d, Filter::All, s, now()).into_iter().map(|l| l.pc).collect::<String>();
        let s = Sort::read(&Value::Null);
        assert_eq!((order(s), order(s.press(5))), ("CBA".into(), "ACB".into()));
        assert_eq!((s.press(6).memo(), s.press(0).memo()), (json!({"k": "count", "d": -1}), json!({"k": "pc", "d": 1})));
        assert_eq!(Sort::read(&json!({"k": "time", "d": -1})), Sort { at: 7, down: true });
    }

    /// 版のそばの 1 言: 更新させられるのは、指示を読む版で、禁止も指示もされていない PC だけ。
    #[test]
    fn only_a_reachable_pc_can_be_told_to_update() {
        let list = vec![
            pc("A", "3.195.0", true, json!({})),
            pc("B", "3.190.0", true, json!({})),
            pc("C", "3.195.0", true, json!({"order": {"ban": {"by": "k"}}})),
            pc("D", "3.195.0", true, json!({"order": {"update": {"by": "k"}}})),
            pc("E", "3.196.0", true, json!({})),
            pc("F", "9.9.9", true, json!({"counted": false})),
        ];
        let mut d = fleet(list);
        let all: Vec<_> = items(&d).iter().map(|x| ver(x, &d)).collect();
        assert_eq!(all, [Ver::Go, Ver::Old, Ver::Ban, Ver::Wait, Ver::Ok, Ver::Skip]);
        assert_eq!(cards(&d)[3].2, "更新待ち 1・次に開くと更新 1・禁止中 1");
        let ask = update_ask(&d, &goers(&d), true);
        assert_eq!((ask.title.as_str(), ask.parts.len()), ("1 台を 3.196.0 へ更新させますか", 1));
        assert_eq!(ask.left, ["D（更新待ち）", "C（使用禁止中）", "B（次に開くと更新）"]);
        d["fleet"]["distributed"] = json!(false);
        assert_eq!(ver(&d["fleet"]["items"][0], &d), Ver::None);
    }

    /// 止められない PC（自分・開発者）と、禁止・切断の戻し方。
    #[test]
    fn nobody_locks_everyone_out() {
        let d = fleet(vec![]);
        let act = |x: &Value, d: &Value| match allow(x, d) {
            Allow::Always(_) => None,
            Allow::Switch { act, can, .. } => Some((act, can)),
        };
        let dev = |on: bool| pc("D", "3.196.0", on, json!({"role": "開発者"}));
        assert_eq!((act(&pc("ME", "3.196.0", true, json!({})), &d), act(&dev(false), &d)), (None, None));
        assert_eq!(act(&dev(true), &d), Some((Act::Stop(false), true)));
        assert_eq!(act(&pc("A", "3.196.0", true, json!({"order": {"ban": {}}})), &d), Some((Act::Unban, true)));
        let off = json!({"revoked": {"by": "k", "remainingSec": 61}});
        let Allow::Switch { act: a, why, .. } = allow(&pc("A", "3.196.0", true, off), &d) else { panic!() };
        assert_eq!((a, why.contains("あと約 2 分")), (Act::Allow, true));
        assert_eq!(stop_ask(&dev(true)).ways.len(), 1);
        assert!(stop_ask(&pc("A", "3.190.0", false, json!({}))).ways[0].0);
    }

    /// 時の言葉: いま・分・時間・日付。使った時間は 1 時間から小数 1 桁。
    #[test]
    fn times_read_at_a_glance() {
        let t = |s: &str| ago(s, now());
        assert_eq!([t("2026-12-01T09:59:00"), t("2026-12-01T09:30:00")], ["いま", "30 分前"]);
        assert_eq!([t("2026-12-01T07:00:00"), t("2026-11-28T07:00:00"), t("")], ["3 時間前", "2026/11/28", "-"]);
        assert_eq!([hours(4500), hours(3599), hours(0)], ["1.3 時間", "60 分", "0 分"]);
        assert_eq!(comma(1234567), "1,234,567");
    }

    /// 履歴: 同じ日の 2 行目からは日付を出さず、版が変わった使い始めに前の版を添える。
    #[test]
    fn a_day_is_named_once() {
        let d = json!({"items": [
            {"start": "2026-12-02T08:00:00", "live": true, "sec": 600, "pc": "A", "login": "u", "version": "3.2.0", "changedFrom": "3.1.0"},
            {"start": "2026-12-02T07:00:00", "end": "2026-12-02T07:30:00", "sec": 1800, "pc": "A", "login": "u"},
            {"start": "2026-12-01T07:00:00", "end": "2026-12-01T07:30:00", "sec": 1800, "pc": "A", "login": "u"}]});
        let u = uses(&d);
        assert_eq!((u[0].day.as_str(), u[0].same, u[1].same, u[2].same), ("2026/12/02（水）", false, true, false));
        assert_eq!((u[0].to.as_deref(), u[1].to.as_deref(), u[0].was.as_deref()), (None, Some("07:30"), Some("3.1.0")));
        assert_eq!(only(&d, "A@u"), "A ／ u");
    }
}

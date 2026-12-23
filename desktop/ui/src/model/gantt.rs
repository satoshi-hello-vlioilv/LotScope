//! 稼働のガントの見せる値（段 G2c-4f）。今の画面の dashboard-ops.js の gantt と同じ決まり。
//!
//! 横 ＝ 時刻・縦 ＝ 設備。勤務時間の地・直の境・作業日の区切り・作業の棒・区間の分からない作業の札・稼働率・「いま」の線の置き場と字を決める。
//! 横の範囲は答え（窓の operation::gantt の view）の通り: 期間より前から続く作業・いま動いている作業は、端で切って「続く」の印を付ける。
//! 描く側（view::gantt）は、ここで決めた置き場のとおりに描くだけ。

use super::numfmt::to_fixed;
use super::panel::{arr, s};
use super::screen::Measure;
use super::trend::fit_w;
use chrono::{Datelike, NaiveDateTime, Timelike};
use serde::Serialize;
use serde_json::Value;

/// 作業の棒の色（色分けの無いとき）
pub const WORK: u32 = 0x2f7d78;
/// 色分けの色（白い字が 4.5 以上で読める濃さ。藍は ABC の色なので使わない）
pub const CATS: [u32; 8] = [0x9a5f12, 0x0f6f63, 0x5e46a8, 0x4a7318, 0x953f68, 0x5a6f77, 0x7a5410, 0x2f5f7a];
/// 上の段（日付と時刻の目盛り）・下の段（凡例）の高さ
pub const AXIS_H: f32 = 38.;
pub const FOOT_H: f32 = 20.;
const HOUR: i64 = 3600;
/// 凡例に出す区分の数（残りは「ほか n」）
const LEGEND_MAX: usize = 8;

/// 塗る四角の役（色は描く側）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Fill {
    /// 勤務の外（斜線の地）
    Off,
    /// 勤務時間（true は 1 行おきの少し濃い地）
    On(bool),
    Bar(u32),
    /// 作業中の棒に重ねる縞
    Run,
    /// 区間の分からない作業の札
    NoEnd,
    RateTrack,
    RateFill,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Rule {
    /// 直の境・作業日の区切り・その行だけの作業日の区切り・いま
    Shift,
    Day,
    OwnDay,
    Now,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Role {
    Tick,
    Unit,
    Day,
    Head,
    HeadSub,
    Now,
    Bar,
    /// 作業中の棒の字（縞の上なので縁を付ける）
    BarRun,
    Msg,
    Warn,
    NoEnd,
    Name,
    NameErr,
    Rate,
    RateSub,
}

impl Role {
    /// 字の大きさ・太字か
    pub fn font(self) -> (f32, bool) {
        match self {
            Role::Tick | Role::Unit | Role::HeadSub | Role::Bar | Role::BarRun | Role::RateSub => (11., false),
            Role::Head | Role::Now | Role::NoEnd => (11., true),
            Role::Day => (11.5, true),
            Role::Msg => (12., false),
            Role::Warn => (12., true),
            Role::Name | Role::NameErr | Role::Rate => (12.5, true),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum At {
    Start,
    Middle,
    End,
}

/// 図の印 1 つ（描く順に並ぶ。後ろの物が上）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum Item {
    Rect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        fill: Fill,
        tip: String,
    },
    Rule {
        x: f32,
        y0: f32,
        y1: f32,
        kind: Rule,
        tip: String,
    },
    /// 端の「続く」の印（‹・›）。x は棒の端
    Cut {
        x: f32,
        y: f32,
        h: f32,
        left: bool,
    },
    /// y は字の並び線
    Text {
        x: f32,
        y: f32,
        at: At,
        role: Role,
        text: String,
        tip: String,
    },
}

/// 下の段の印。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Mark {
    On,
    Off,
    Run,
    Color(u32),
    /// 印の無い字（ほか n）
    None,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Gantt {
    /// 図の高さ（下の段は含まない）
    pub h: f32,
    pub items: Vec<Item>,
    /// 下の段: 記号の凡例・色の凡例
    pub keys: Vec<(Mark, String)>,
    pub legend: Vec<(Mark, String)>,
    /// 描いた設備の数
    pub shown: usize,
    /// 色を決めた区分の順（次に描くときに渡すと、範囲を替えても同じ区分は同じ色）
    pub cats: Vec<String>,
    /// 出す物が無いときの知らせ
    pub empty: String,
}

fn txt(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}

fn at(v: &Value) -> Option<NaiveDateTime> {
    at_str(v.as_str()?)
}

fn at_str(t: &str) -> Option<NaiveDateTime> {
    NaiveDateTime::parse_from_str(&t.replace('T', " "), "%Y-%m-%d %H:%M:%S%.f").ok()
}

/// 秒（地域の時刻のまま。夏時間の無い前提は今の画面と同じ）
pub(super) fn sec(v: &Value) -> Option<f64> {
    at(v).map(|t| t.and_utc().timestamp_millis() as f64 / 1000.)
}

pub(super) fn when(t: f64) -> NaiveDateTime {
    chrono::DateTime::from_timestamp_millis((t * 1000.).round() as i64).unwrap_or_default().naive_utc()
}

/// 7:05
pub fn hm(t: f64) -> String {
    let d = when(t);
    format!("{}:{:02}", d.hour(), d.minute())
}

/// 10/3(土)
pub fn day_text(t: f64) -> String {
    const WD: [&str; 7] = ["日", "月", "火", "水", "木", "金", "土"];
    let d = when(t);
    format!("{}/{}({})", d.month(), d.day(), WD[d.weekday().num_days_from_sunday() as usize])
}

/// 稼働率の字（1 割より下は小数 1 桁・勤務体系が無ければ「–」）
pub fn pct(r: Option<f64>) -> String {
    r.map_or("–".into(), |r| format!("{}%", to_fixed(r * 100., usize::from(r < 0.1))))
}

pub(super) fn hours(min: f64) -> String {
    format!("{} 時間", if min >= 600. { format!("{}", (min / 60. + 0.5).floor()) } else { to_fixed(min / 60., 1) })
}

/// 区間を出せないわけの短い言い方。「作業終了が空」は「終了の記録なし」（同じ行の作業中の棒と取り違えない言い方）
fn why_short(why: &[(String, i64)]) -> String {
    let Some((first, _)) = why.first() else { return String::new() };
    let w = match first.as_str() {
        "作業終了が空" => "終了の記録なし",
        "作業終了に時刻が無い" => "終了に時刻なし",
        "作業終了が日時と読めない" => "終了が読めない",
        "作業終了が作業開始より前" => "終了が開始より前",
        "作業開始が日時と読めない" => "開始が読めない",
        w => w,
    };
    if why.len() > 1 {
        format!("{w} ほか")
    } else {
        w.into()
    }
}

fn whys(e: &Value) -> Vec<(String, i64)> {
    e["why"].as_object().into_iter().flatten().map(|(k, n)| (k.clone(), n.as_i64().unwrap_or(0))).collect()
}

/// 区分の色の覚えの鍵（同じ元の同じ列なら、パネルが違っても同じ色）
pub fn cats_key(p: &Value) -> String {
    format!("{}|{}", s(p, "source"), s(&p["ops"], "color"))
}

/// 答えが届いたときに、色を決めた区分の順を覚え足す。
pub fn remember(cats: &mut std::collections::HashMap<String, Vec<String>>, p: &Value, d: &Value) {
    if s(d, "kind") == "gantt" {
        let own = cats.entry(cats_key(p)).or_default();
        *own = cat_order(own, arr(&d["equips"])).0;
    }
}

/// 区分の順: 前に決めた順はそのまま・初めて出た区分は多い順（同じ数は名の順）に後ろへ。色は順の番号で決まる
pub(super) fn cat_order(prev: &[String], eqs: &[Value]) -> (Vec<String>, Vec<String>) {
    let mut n: Vec<(String, usize)> = vec![];
    for o in eqs.iter().flat_map(|e| arr(&e["ops"])) {
        let Some(c) = o[3].as_str().filter(|c| !c.is_empty()) else { continue };
        match n.iter_mut().find(|x| x.0 == c) {
            Some(x) => x.1 += 1,
            None => n.push((c.to_string(), 1)),
        }
    }
    // 同じ数は字の順（JS の文字列の比べ方 ＝ UTF-16 の並び）
    n.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.encode_utf16().cmp(b.0.encode_utf16())));
    let mut all = prev.to_vec();
    n.iter().filter(|x| !prev.contains(&x.0)).for_each(|x| all.push(x.0.clone()));
    let here = all.iter().filter(|c| n.iter().any(|x| x.0 == **c)).cloned().collect();
    (all, here)
}

/// 横の範囲（秒）: 設備ごとの見る範囲 → 勤務時間 → 期間の日の順に、有る物を合わせる
fn span_of(d: &Value, eqs: &[Value]) -> (f64, f64) {
    let join = |xs: Vec<(f64, f64)>| {
        (!xs.is_empty()).then(|| xs.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |a, x| (a.0.min(x.0), a.1.max(x.1))))
    };
    let pair = |v: &Value| Some((sec(&v[0])?, sec(&v[1])?));
    join(eqs.iter().filter_map(|e| pair(&e["view"])).collect())
        .or_else(|| join(eqs.iter().flat_map(|e| arr(&e["windows"])).filter_map(pair).collect()))
        .or_else(|| {
            let day = |i: usize| at_str(&format!("{} 00:00:00", d["range"][i].as_str()?)).map(|t| t.and_utc().timestamp() as f64);
            Some((day(0)?, day(1)? + 86400.))
        })
        .unwrap_or((0., 86400.))
}

/// 作業の棒の説明
fn op_tip(o: &Value, (t0, t1): (f64, f64), run: bool, cut_left: bool, color: &str) -> String {
    let min = ((t1 - t0) / 60. + 0.5).floor();
    let long = if min >= 1440. { format!("{} 時間", to_fixed(min / 60., 1)) } else { format!("{min} 分") };
    let end = if run {
        "いま（作業終了がまだありません）".into()
    } else if when(t0).date() != when(t1).date() {
        format!("{} {}", day_text(t1), hm(t1))
    } else {
        hm(t1)
    };
    let name = Some(txt(&o[2])).filter(|n| !n.is_empty()).unwrap_or("作業");
    let split = o[4].as_i64().filter(|n| *n > 1).map(|n| format!("（{n} 本に分割）")).unwrap_or_default();
    let mut t = format!("{name}{split}\n{} {}〜{end}（{long}）", day_text(t0), hm(t0));
    if o[5] == "c" || cut_left {
        t += "\n期間より前から続いている作業";
    }
    if let Some(c) = o[3].as_str().filter(|c| !c.is_empty()) {
        t += &format!("\n{color}: {c}");
    }
    t
}

/// 組みと答えから図を決める。prev … 前に色を決めた区分の順（p の _cats。無ければ空）。返す字は図の下の知らせ（描けなかった設備の数）。
pub fn gantt(p: &Value, d: &Value, w: f32, h: f32, measure: Measure) -> (Gantt, String) {
    let eqs = arr(&d["equips"]);
    if eqs.is_empty() {
        return (Gantt { empty: "当たる設備がありません".into(), ..Default::default() }, String::new());
    }
    let (x0, x1) = span_of(d, eqs);
    let span = (x1 - x0).max(HOUR as f64);
    let color_by = s(&p["ops"], "color");
    let prev: Vec<String> = arr(&p["_cats"]).iter().map(|c| txt(c).to_string()).collect();
    let (order, cats) = cat_order(&prev, eqs);
    let color_of = |c: &str| order.iter().position(|x| x == c).map_or(WORK, |i| CATS[i % CATS.len()]);
    let legend = cats.len() > 1 || (cats.len() == 1 && !color_by.is_empty());

    let name_w = eqs.iter().map(|e| measure(s(e, "name"), 12.5, true)).fold(0., f32::max) + 16.;
    let lw = name_w.min((w * 0.2).max(120.)).max(44.);
    let rw = if w >= 620. {
        156.
    } else if w >= 420. {
        92.
    } else {
        56.
    };
    let tw = (w - lw - rw - 8.).max(60.);
    let avail = h - AXIS_H - FOOT_H;
    let mut rh = (avail / eqs.len() as f32).floor().min(64.);
    let mut shown = eqs.len();
    if rh < 14. {
        rh = 14.;
        shown = ((avail / 14.).floor().max(1.) as usize).min(eqs.len());
    }
    let x = |t: f64| lw + ((t - x0) / span) as f32 * tw;
    let right = lw + tw;
    let mut g: Vec<Item> = vec![];
    let text = |x: f32, y: f32, at: At, role: Role, text: String, tip: String| Item::Text { x, y, at, role, text, tip };

    // 時刻の目盛り（幅に合わせて 1・2・3・4・6・12・24 時間おき）。端の目盛りは図の内へ寄せる
    let min_w = if (x1 - x0) / 86400. > 1.5 { 34. } else { 30. };
    let per_h = tw / (span / HOUR as f64) as f32;
    let step = [1, 2, 3, 4, 6, 12, 24].into_iter().find(|n| per_h * *n as f32 >= min_w).unwrap_or(24);
    // 1 日おきの目盛りは 0 時だけになり、何も言わない。日付の札に任せる（ロットの流れと同じ）
    let hours = step < 24 || !eqs.iter().any(|e| !arr(&e["days"]).is_empty());
    let mut t = (x0 / HOUR as f64).floor() as i64 * HOUR;
    // 「いま」は目盛りの段に、線の真上の目盛りとして置く。重なる時の数は書かない（日付の札に食い込まない）
    let now = sec(&d["now"]).filter(|n| (x0..=x1).contains(n)).map(x);
    let now_w = measure("いま", 11., true) / 2.;
    let now_x = now.map(|n| n.min(right - now_w).max(lw + now_w));
    while hours && t as f64 <= x1 {
        let hour = t.rem_euclid(86400) / HOUR;
        if t as f64 >= x0 && hour % step == 0 {
            let tx = x(t as f64);
            let (dx, a) = if tx - lw < 10. {
                (1., At::Start)
            } else if right - tx < 10. {
                (-1., At::End)
            } else {
                (0., At::Middle)
            };
            let room = now_w + measure(&hour.to_string(), 11., false) / 2. + 4. + if a == At::Middle { 0. } else { 5. };
            if now_x.is_none_or(|n| (tx - n).abs() >= room) {
                g.push(text(tx + dx, AXIS_H - 4., a, Role::Tick, hour.to_string(), String::new()));
            }
        }
        t += HOUR;
    }
    // 作業日の区切り: いちばん多くの設備で同じ区切りに線と日付。勤務体系が違う設備は、その行だけ自分の区切り
    let day_key = |e: &Value| arr(&e["days"]).iter().map(|x| txt(&x[0])).collect::<Vec<_>>().join(",");
    let mut counts: Vec<(String, usize)> = vec![];
    for k in eqs.iter().map(day_key).filter(|k| !k.is_empty()) {
        match counts.iter_mut().find(|c| c.0 == k) {
            Some(c) => c.1 += 1,
            None => counts.push((k, 1)),
        }
    }
    counts.sort_by_key(|c| std::cmp::Reverse(c.1));
    let main_key = counts.first().map(|c| c.0.clone()).unwrap_or_default();
    let days = eqs.iter().find(|e| day_key(e) == main_key).map(|e| arr(&e["days"])).unwrap_or(&[]);
    let basis = if d["basis"] == "cal" { "太陽暦" } else { "現場歴" };
    let bottom = AXIS_H + shown as f32 * rh;
    // 日付の札: 曜日つきが 1 日の幅に入らなければ月/日だけにし、それも入らなければ何日かおきに書く
    let noon = |day: &Value| at_str(&format!("{} 12:00:00", txt(&day[2]))).map(|n| n.and_utc().timestamp() as f64);
    let brief = |t: f64| format!("{}/{}", when(t).month(), when(t).day());
    let wide = |d: &Value| Some(x(sec(&d[1])?).min(right) - x(sec(&d[0])?).max(lw));
    let dw = days.iter().filter_map(wide).fold(1., f32::max);
    let widest = |f: &dyn Fn(f64) -> String| days.iter().filter_map(noon).map(|t| measure(&f(t), 12., true)).fold(0., f32::max) + 6.;
    let full = dw > widest(&day_text);
    let every = if full { 1 } else { ((widest(&brief) / dw).ceil() as usize).max(1) };
    // 間を空けて書くとき、範囲の端で切れた最初の日は飛ばす（切れた日の細い所に書くと、次の札までの間がそろわない）
    let skip = usize::from(every > 1 && days.len() > 1 && wide(&days[0]).is_some_and(|w| w < dw * 0.9));
    let named = |i: usize| i >= skip && (i - skip).is_multiple_of(every);
    for (i, day) in days.iter().enumerate() {
        let Some(from) = sec(&day[0]) else { continue };
        let last = if named(i) { &days[(i + every).min(days.len()) - 1] } else { day };
        let (Some(to), Some(until)) = (sec(&day[1]), sec(&last[1])) else { continue };
        let (a, b) = (x(from).max(lw), x(until).min(right));
        if i > 0 {
            g.push(Item::Rule { x: a, y0: AXIS_H + 1., y1: bottom, kind: Rule::Day, tip: String::new() });
        }
        let Some(t) = noon(day).filter(|_| named(i)) else { continue };
        let lbl = if full { day_text(t) } else { brief(t) };
        if b - a > measure(&lbl, 12., true) + 6. {
            let tip = format!("{} の作業日（{basis}）: {}〜翌 {}", day_text(t), hm(from), hm(to));
            g.push(text(a + 3., 11., At::Start, Role::Day, lbl, tip));
        }
    }
    if hours {
        g.push(text(lw - 6., AXIS_H - 4., At::End, Role::Unit, "時".into(), String::new()));
    }
    g.push(text(
        right + 10.,
        AXIS_H - 4.,
        At::Start,
        Role::Head,
        "稼働率".into(),
        "稼働率 ＝ 作業していた時間 ÷ 勤務時間（直の時間）".into(),
    ));
    if rw >= 156. {
        let hx = right + 10. + measure("稼働率", 11., true) + 40.;
        g.push(text(hx, AXIS_H - 4., At::Start, Role::HeadSub, "稼働/勤務 h".into(), String::new()));
    }
    let cx =
        Cx { x0, x1, lw, tw, rw, rh, now, hours, color_by, main_key: &main_key, x: &x, color_of: &color_of, day_key: &day_key, measure };
    for (i, e) in eqs.iter().take(shown).enumerate() {
        row(&mut g, e, i, &cx);
    }
    // いま（範囲がいまを含むとき。端に置いたいまも引く）。字は線の真上（図の外へは出ない）
    if let Some((nx, tx)) = now.zip(now_x) {
        g.push(Item::Rule { x: nx, y0: AXIS_H - 2., y1: bottom, kind: Rule::Now, tip: String::new() });
        g.push(text(tx, AXIS_H - 4., At::Middle, Role::Now, "いま".into(), String::new()));
    }

    let mut keys = vec![(Mark::On, "勤務時間".to_string()), (Mark::Off, "勤務の外".to_string())];
    if !legend {
        keys.push((Mark::Color(WORK), "作業".into()));
    }
    if eqs.iter().flat_map(|e| arr(&e["ops"])).any(|o| o[5] == "r") {
        keys.push((Mark::Run, "作業中".into()));
    }
    let mut leg: Vec<(Mark, String)> = vec![];
    if legend {
        leg.extend(cats.iter().take(LEGEND_MAX).map(|c| (Mark::Color(color_of(c)), c.clone())));
        if cats.len() > LEGEND_MAX {
            leg.push((Mark::None, format!("ほか {}", cats.len() - LEGEND_MAX)));
        }
    }
    let more = eqs.len() - shown;
    let note = if more > 0 { format!("ほか {more} 台（パネルを高くすると出ます）") } else { String::new() };
    (Gantt { h: bottom + 2., items: g, keys, legend: leg, shown, cats: order, empty: String::new() }, note)
}

/// 行を描くときの、図に共通の物。
struct Cx<'a> {
    x0: f64,
    x1: f64,
    lw: f32,
    tw: f32,
    rw: f32,
    rh: f32,
    /// 「いま」の線の x（範囲がいまを含むとき）
    now: Option<f32>,
    /// 時の目盛りがある（無ければ 1 日おき。直の境の線は日の境だけ）
    hours: bool,
    color_by: &'a str,
    main_key: &'a str,
    x: &'a dyn Fn(f64) -> f32,
    color_of: &'a dyn Fn(&str) -> u32,
    day_key: &'a dyn Fn(&Value) -> String,
    measure: Measure<'a>,
}

/// 設備 1 台の行。
fn row(g: &mut Vec<Item>, e: &Value, i: usize, c: &Cx) {
    let (y, bh) = (AXIS_H + i as f32 * c.rh, (c.rh * 0.62).round().max(8.));
    let (by, right, mid) = (y + (c.rh - bh) / 2., c.lw + c.tw, y + c.rh / 2.);
    let name = s(e, "name");
    let error = s(e, "error");
    let ops = arr(&e["ops"]);
    let rect = |x: f32, y: f32, w: f32, h: f32, r: f32, fill: Fill, tip: String| Item::Rect { x, y, w, h, r, fill, tip };
    g.push(rect(c.lw, y + 1., c.tw, c.rh - 2., 0., Fill::Off, String::new()));
    let days = arr(&e["days"]);
    for (k, w) in arr(&e["windows"]).iter().enumerate() {
        let (Some(from), Some(to)) = (sec(&w[0]), sec(&w[1])) else { continue };
        let (a, mut b) = ((c.x)(from), (c.x)(to));
        // 次の直との 1.5 未満の間は埋める（勤務の外の斜線が、点のよごれに見えた）
        if let Some(n) = arr(&e["windows"]).get(k + 1).and_then(|n| sec(&n[0])).map(c.x).filter(|n| n - b < 1.5) {
            b = n + 0.5;
        }
        let day = txt(&w[3]).get(5..).unwrap_or("").replacen('-', "/", 1);
        let tip = format!("{}（{day}）{}〜{}", txt(&w[2]), hm(from), hm(to));
        g.push(rect(a, y + 1., (b - a).max(0.), c.rh - 2., 0., Fill::On(i % 2 == 1), tip));
        // 長い範囲では日の境だけに（短い作業の棒と紛れる）
        if k > 0 && (c.hours || days.iter().any(|d| d[0] == w[0])) {
            g.push(Item::Rule { x: a, y0: y + 1., y1: y + c.rh - 1., kind: Rule::Shift, tip: String::new() });
        }
    }
    if !days.is_empty() && (c.day_key)(e) != c.main_key {
        for a in days.iter().skip(1).filter_map(|d| sec(&d[0])).map(c.x).filter(|a| *a > c.lw && *a < right) {
            let pat = Some(s(e, "pattern")).filter(|x| !x.is_empty()).unwrap_or("なし");
            let tip = format!("{name} の作業日の区切り（勤務体系 {pat}）");
            g.push(Item::Rule { x: a, y0: y + 1., y1: y + c.rh - 1., kind: Rule::OwnDay, tip });
        }
    }
    let spans: Vec<(&Value, f64, f64)> = ops.iter().filter_map(|o| Some((o, sec(&o[0])?, sec(&o[1])?))).collect();
    // 棒の字は、次の棒の始まりまでに入るときだけ
    let mut starts: Vec<f32> = spans.iter().map(|o| (c.x)(o.1.max(c.x0))).collect();
    starts.sort_by(f32::total_cmp);
    for (o, t0, t1) in spans {
        let (cut_l, cut_r, run) = (t0 < c.x0, t1 > c.x1, o[5] == "r");
        let a = (c.x)(t0.max(c.x0));
        let b = (c.x)(t1.min(c.x1)).max(a + 1.5);
        let cat = o[3].as_str().unwrap_or("");
        let color = if cat.is_empty() { WORK } else { (c.color_of)(cat) };
        g.push(rect(a, by, b - a, bh, 2., Fill::Bar(color), op_tip(o, (t0, t1), run, cut_l, c.color_by)));
        if run {
            g.push(rect(a, by, b - a, bh, 2., Fill::Run, String::new()));
        }
        // 続く印は、入る幅の棒にだけ（細い棒では白い印が淡い地に出て見えない）
        let wide = b - a >= 7.;
        if cut_l && wide {
            g.push(Item::Cut { x: a, y: by, h: bh, left: true });
        }
        if (cut_r || run) && wide {
            g.push(Item::Cut { x: b, y: by, h: bh, left: false });
        }
        let lab = txt(&o[2]);
        let room = b.min(starts.iter().copied().find(|x| *x > a + 0.5).unwrap_or(f32::INFINITY)) - a;
        let pad = if cut_l { 6. } else { 0. };
        if !lab.is_empty() && c.rh >= 18. && room > (c.measure)(lab, 11., false) + 8. + pad {
            let role = if run { Role::BarRun } else { Role::Bar };
            g.push(Item::Text { x: a + 4. + pad, y: by + bh / 2. + 3.6, at: At::Start, role, text: lab.into(), tip: String::new() });
        }
    }
    // 棒の無い行は、そのわけを行の中に。棒はあるが区間の分からない作業があれば、行の右の端に札
    let why = whys(e);
    let why_all = why.iter().map(|(k, n)| format!("{k} {n} 本")).collect::<Vec<_>>().join("・");
    let (count, no_end) = (e["count"].as_i64().unwrap_or(0), e["noEnd"].as_i64().unwrap_or(0));
    let msg = if !error.is_empty() {
        format!("読めません: {error}")
    } else if ops.is_empty() && no_end > 0 {
        format!("作業 {count} 本の区間が分かりません（{why_all}）")
    } else if ops.is_empty() {
        "この期間の作業はありません".into()
    } else {
        String::new()
    };
    if !msg.is_empty() {
        let role = if !error.is_empty() || no_end > 0 { Role::Warn } else { Role::Msg };
        // 字の下に地を敷き（直の境の線が字を貫かない）、「いま」の線が掛かるなら線の右へ（入らなければ線の手前で止める）
        let width = |t: &str| (c.measure)(t, role.font().0, role.font().1);
        let (full, left, end) = (width(&msg), c.lw + 8., right - 8.);
        let hit = c.now.filter(|n| *n > c.lw + 2. && *n < c.lw + 14. + full);
        let (tx, to) = match hit {
            Some(n) if n + 10. + full <= end => (n + 10., end),
            Some(n) => (left, (n - 8.).max(left + 60.)),
            None => (left, end),
        };
        let text = fit_w(&msg, to - tx, role.font().0, role.font().1, c.measure);
        g.push(rect(tx - 4., y + 1., width(&text) + 8., c.rh - 2., 0., Fill::On(i % 2 == 1), String::new()));
        g.push(Item::Text { x: tx, y: mid + 4., at: At::Start, role, text, tip: msg });
    } else if no_end > 0 {
        let tip =
            format!("{name}: 作業 {count} 本のうち {no_end} 本は区間が分からないので棒にしていません（{why_all}）。稼働率にも入りません");
        let mut t = format!("区間なし {no_end}・{}", why_short(&why));
        if c.rh < 18. || (c.measure)(&t, 11., true) + 20. > (c.tw * 0.4).min(260.) {
            t = format!("区間なし {no_end}");
        }
        let (tw, ph) = ((c.measure)(&t, 11., true), (c.rh - 4.).clamp(14., 18.));
        // 「いま」の線が字を横切るなら、線の手前へ
        let end = right - 6.;
        let end = c.now.filter(|n| *n < end + 2. && *n > end - tw - 18.).map_or(end, |n| n - 4.);
        let (px, py) = (end - tw - 16., y + (c.rh - ph) / 2.);
        g.push(rect(px, py, tw + 16., ph, ph / 2., Fill::NoEnd, tip));
        g.push(Item::Text { x: px + 8., y: py + ph / 2. + 3.4, at: At::Start, role: Role::NoEnd, text: t, tip: String::new() });
    }
    let pat = Some(s(e, "pattern")).filter(|x| !x.is_empty()).unwrap_or("なし（稼働率を出せません）");
    let (role, tip) =
        if error.is_empty() { (Role::Name, format!("{name}　勤務体系: {pat}")) } else { (Role::NameErr, format!("{name}: {error}")) };
    let text = fit_w(name, c.lw - 10., 12.5, true, c.measure);
    g.push(Item::Text { x: c.lw - 8., y: mid + 4., at: At::End, role, text, tip });
    // 稼働率: 数と細い棒（勤務時間に対する割合）。広いときは稼働／勤務の時間も
    let rate = e["rate"].as_f64();
    let min = |k: &str| e[k].as_f64().unwrap_or(0.);
    let tip = if !error.is_empty() {
        format!("{name}: 読めないので稼働率を出せません")
    } else if rate.is_none() {
        format!("{name}: 勤務体系が無いので稼働率を出せません（マスタ管理の「勤務体系」）")
    } else {
        let out =
            if min("outsideMin") > 0. { format!("（勤務時間の外の稼働 {}）", hours(min("outsideMin"))) } else { String::new() };
        format!("{name}: 稼働 {} ／ 勤務 {}{out}", hours(min("busyMin")), hours(min("shiftMin")))
    };
    let rx = right + 10.;
    g.push(Item::Text { x: rx, y: mid + 4., at: At::Start, role: Role::Rate, text: pct(rate), tip: tip.clone() });
    let bw = if c.rw >= 156. {
        c.rw - 42. - 66. - 10.
    } else if c.rw >= 92. {
        c.rw - 42. - 10.
    } else {
        0.
    };
    if let Some(r) = rate.filter(|_| bw > 14.) {
        let bx = rx + 42.;
        g.push(rect(bx, mid - 3., bw, 6., 3., Fill::RateTrack, String::new()));
        g.push(rect(bx, mid - 3., r.min(1.) as f32 * bw, 6., 3., Fill::RateFill, String::new()));
        if c.rw >= 156. {
            let text = format!("{}/{}", to_fixed(min("busyMin") / 60., 1), to_fixed(min("shiftMin") / 60., 0));
            g.push(Item::Text { x: bx + bw + 6., y: mid + 4., at: At::Start, role: Role::RateSub, text, tip });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn est(t: &str, z: f32, _: bool) -> f32 {
        t.chars().map(|c| if c.is_ascii() { 0.6 } else { 1. }).sum::<f32>() * z
    }

    /// 10/2 7:00 から 1 日。ops は [始め, 終わり, 名前, 区分, 本数, 印]
    fn day(eqs: &[(&str, Value)]) -> Value {
        let win = json!(["2026-10-02 07:00:00", "2026-10-03 07:00:00"]);
        let eqs: Vec<Value> = eqs
            .iter()
            .map(|(n, ops)| {
                json!({"name": n, "view": win, "windows": [win], "days": [["2026-10-02 07:00:00", "2026-10-03 07:00:00", "2026-10-02"]],
                "ops": ops, "why": {}, "rate": 0.5, "busyMin": 60, "shiftMin": 120})
            })
            .collect();
        json!({"kind": "gantt", "equips": eqs, "basis": "work", "now": "2026-10-03 06:00:00"})
    }

    fn bars(g: &Gantt) -> Vec<(u32, String)> {
        g.items
            .iter()
            .filter_map(|i| match i {
                Item::Rect { fill: Fill::Bar(c), tip, .. } => Some((*c, tip.lines().next().unwrap_or("").to_string())),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn categories_keep_their_colors_when_the_range_moves() {
        let op = |h: u32, n: &str, c: &str| json!([format!("2026-10-02 {h:02}:00:00"), format!("2026-10-02 {:02}:30:00", h), n, c, 1, ""]);
        let mut p = json!({"source": "work", "visual": "gantt", "ops": {"color": "合金"}});
        let first = day(&[("CR1", json!([op(8, "A", "甲"), op(9, "B", "甲"), op(10, "C", "乙")]))]);
        // 範囲を送ると乙の方が多い
        let next = day(&[("CR1", json!([op(8, "D", "乙"), op(9, "E", "乙"), op(10, "F", "甲")]))]);
        let mut cats = std::collections::HashMap::new();
        remember(&mut cats, &p, &first);
        remember(&mut cats, &p, &next);
        p["_cats"] = json!(cats[&cats_key(&p)]);
        let g = gantt(&p, &next, 700., 200., &est).0;
        assert_eq!(bars(&g), [(CATS[1], "D".into()), (CATS[1], "E".into()), (CATS[0], "F".into())], "甲はいつも 1 番の色");
        assert_eq!(g.legend, [(Mark::Color(CATS[0]), "甲".into()), (Mark::Color(CATS[1]), "乙".into())]);
    }

    /// 日付の札は、曜日つき → 月/日 → 何日かおき の順に詰める。1 日おきの目盛りの「0」は出さない（14 日の範囲で「0 0 0 …」だけになり、どの日か読めなかった）
    #[test]
    fn day_labels_shrink_instead_of_disappearing() {
        let days: Vec<Value> = (1..=14)
            .map(|d| json!([format!("2026-09-{d:02} 07:00:00"), format!("2026-09-{:02} 07:00:00", d + 1), format!("2026-09-{d:02}")]))
            .collect();
        let d = json!({"kind": "gantt", "basis": "work", "now": "2026-10-03 06:00:00", "equips": [{"name": "CR1", "ops": [], "why": {},
            "view": ["2026-09-01 07:00:00", "2026-09-15 07:00:00"], "windows": [["2026-09-01 07:00:00", "2026-09-15 07:00:00"]],
            "days": days, "rate": 0.5, "busyMin": 60, "shiftMin": 120}]});
        let texts = |w: f32, want: Role| {
            let g = gantt(&json!({"source": "work", "visual": "gantt"}), &d, w, 200., &est).0;
            let pick = |i: &Item| match i {
                Item::Text { role, text, .. } if *role == want => Some(text.clone()),
                _ => None,
            };
            g.items.iter().filter_map(pick).collect::<Vec<_>>()
        };
        assert_eq!(texts(1400., Role::Day)[..2], ["9/1(火)", "9/2(水)"]);
        assert_eq!(texts(900., Role::Day).len(), 14, "月/日だけなら毎日入る");
        assert_eq!(texts(900., Role::Day)[1], "9/2");
        assert_eq!(texts(500., Role::Day)[..3], ["9/1", "9/3", "9/5"], "入らなければ 1 日おき");
        assert!(texts(500., Role::Tick).is_empty() && texts(500., Role::Unit).is_empty(), "0 だけの目盛りは出さない");
    }

    /// 作業の無い行の字は、「いま」の線が掛かれば線の右へ置き、下に地を敷く。「いま」の字は目盛りの段にあり、近い時の数は書かない
    #[test]
    fn empty_row_text_and_now_label_keep_clear() {
        let mut d = day(&[("CR1", json!([]))]);
        d["now"] = json!("2026-10-02 10:00:00");
        let g = gantt(&json!({"source": "work", "visual": "gantt"}), &d, 700., 200., &est).0;
        let line = g.items.iter().find_map(|i| match i {
            Item::Rule { x, kind: Rule::Now, .. } => Some(*x),
            _ => None,
        });
        let at = |want: Role| {
            g.items.iter().filter_map(move |i| match i {
                Item::Text { x, y, role, text, .. } if *role == want => Some((*x, *y, text.clone())),
                _ => None,
            })
        };
        let msg = at(Role::Msg).next().unwrap();
        assert_eq!(msg.0, line.unwrap() + 10., "線の右から");
        let plate = g.items.iter().any(|i| matches!(i, Item::Rect { x, fill: Fill::On(_), .. } if *x == msg.0 - 4.));
        assert!(plate, "字の下に地");
        let now = at(Role::Now).next().unwrap();
        assert_eq!(now.1, AXIS_H - 4., "目盛りの段");
        assert!(at(Role::Tick).all(|t| (t.0 - now.0).abs() > 12. && t.2 != "10"), "近い時の数は書かない");
        assert!(at(Role::Tick).count() > 3);
    }

    /// 「区間なし」の札の字を「いま」の線が横切るなら、札を線の手前へ寄せる
    #[test]
    fn no_end_badge_steps_aside_for_now() {
        let mut d = day(&[("CR1", json!([["2026-10-02 08:00:00", "2026-10-02 09:00:00", "A", "", 1, ""]]))]);
        d["equips"][0]["noEnd"] = json!(1);
        d["equips"][0]["why"] = json!({"終了の記録なし": 1});
        let mut ends = |now: &str| {
            d["now"] = json!(now);
            let g = gantt(&json!({"source": "work", "visual": "gantt"}), &d, 700., 200., &est).0;
            let line = g.items.iter().find_map(|i| match i {
                Item::Rule { x, kind: Rule::Now, .. } => Some(*x),
                _ => None,
            });
            let badge = g.items.iter().find_map(|i| match i {
                Item::Rect { x, w, fill: Fill::NoEnd, .. } => Some(x + w),
                _ => None,
            });
            (line.unwrap(), badge.unwrap())
        };
        let (far, free) = ends("2026-10-02 12:00:00");
        assert!(far < free, "線が札に掛からなければ右の端のまま");
        let (line, badge) = ends("2026-10-03 05:00:00");
        assert_eq!(badge, line - 4., "札は線の手前で終わる");
    }

    #[test]
    fn rows_that_do_not_fit_are_counted() {
        let one = json!([["2026-10-02 08:00:00", null, "A", "", 1, "r"]]);
        let names = ["CR1", "CR2", "DL2", "HOT", "L-1"];
        let d = day(&names.map(|n| (n, one.clone())));
        let p = json!({"source": "work", "visual": "gantt"});
        let (g, note) = gantt(&p, &d, 700., AXIS_H + FOOT_H + 14. * 3. + 5., &est);
        assert_eq!((g.shown, note.as_str()), (3, "ほか 2 台（パネルを高くすると出ます）"), "描けなかった設備を黙って落とさない");
        assert!(g.keys.contains(&(Mark::Run, "作業中".into())) && g.keys.contains(&(Mark::Color(WORK), "作業".into())));
        assert_eq!(gantt(&p, &d, 700., 400., &est).1, "");
        assert_eq!(gantt(&p, &json!({"equips": []}), 700., 400., &est).0.empty, "当たる設備がありません");
    }
}

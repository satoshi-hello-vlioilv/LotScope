//! 勤務体系（日勤・交替勤務など）の直す欄の決まり: 下書き・24 時間の帯・すき間と重なり・日を跨ぐ区分。

use serde::Serialize;
use serde_json::{json, Value};

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

fn arr(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

pub fn strs(v: &Value) -> Vec<String> {
    arr(v).iter().filter_map(Value::as_str).map(str::to_string).collect()
}

/// 日を跨いだ後の時間帯を、どの日に数えるか。
pub const DAY_OFF: [(i64, &str); 3] = [(-1, "前の日として数える（−1日）"), (0, "暦どおり（0日）"), (1, "翌日として数える（＋1日）")];
/// 1 日の分。
const DAY: u32 = 1440;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Seg {
    pub name: String,
    pub start: String,
    pub end: String,
    /// 日付の数え方（跨がない区分は None）
    #[serde(rename = "dayOffset")]
    pub off: Option<i64>,
}

/// 時刻（時:分）→ 分。
pub fn minute(t: &str) -> Option<u32> {
    let (h, m) = t.split_once(':')?;
    let n = |t: &str| (!t.is_empty() && t.len() <= 2).then(|| t.parse::<u32>().ok()).flatten();
    Some(n(h)? * 60 + n(m)?).filter(|v| m.len() == 2 && *v < DAY)
}

/// 打った時刻をそろえる（全角・「8」「815」「8.15」も読む。読めない字はそのまま）。
pub fn tidy(t: &str) -> String {
    let t = lotscope_core::access::py_nfkc_upper(t.trim()).replace(['.', '時', ' '], ":");
    let t = t.trim_end_matches(['分', ':']);
    let digits = !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
    let full = match t.len() {
        1 | 2 if digits => format!("{t}:00"),
        3 | 4 if digits => format!("{}:{}", &t[..t.len() - 2], &t[t.len() - 2..]),
        _ => t.to_string(),
    };
    minute(&full).map_or(t.to_string(), |v| format!("{:02}:{:02}", v / 60, v % 60))
}

impl Seg {
    fn span(&self) -> Option<(u32, u32)> {
        Some((minute(&self.start)?, minute(&self.end)?)).filter(|(a, b)| a != b)
    }

    /// 終わりが翌日になる（終わりが始まりと同じか前）。
    pub fn cross(&self) -> bool {
        matches!((minute(&self.start), minute(&self.end)), (Some(a), Some(b)) if b <= a)
    }

    /// 帯に描く片（左端・幅。1 日を 1 とした割合）。
    pub fn pieces(&self) -> Vec<(f32, f32)> {
        let one = |a: u32, b: u32| (a as f32 / DAY as f32, (b - a) as f32 / DAY as f32);
        match self.span() {
            Some((a, b)) if b < a => vec![one(a, DAY), one(0, b)],
            Some((a, b)) => vec![one(a, b)],
            None => Vec::new(),
        }
    }
}

/// どの区分にも入らない分と、重なる分。
pub fn cover(segs: &[Seg]) -> (usize, usize) {
    let mut used = vec![0u8; DAY as usize];
    for (a, b) in segs.iter().filter_map(Seg::span) {
        let mut m = a;
        while m != b {
            used[m as usize] = used[m as usize].saturating_add(1);
            m = (m + 1) % DAY;
        }
    }
    (used.iter().filter(|x| **x == 0).count(), used.iter().filter(|x| **x > 1).count())
}

/// 帯の下の言葉（気を付けることか・字）。
pub fn cover_words(segs: &[Seg]) -> (bool, String) {
    let hours = |m: usize| super::fmt::num((m as f64 / 6.).round() / 10.);
    match cover(segs) {
        _ if segs.is_empty() => (false, "区分がありません".into()),
        (_, over) if over > 0 => (true, format!("区分が {} 時間重なっています（早い区分に数えます）", hours(over))),
        (gap, _) if gap > 0 => {
            (true, format!("どの区分にも入らない時間が {} 時間あります（その時刻の作業は「直の外」に数えます）", hours(gap)))
        }
        _ => (false, "24 時間がすき間なく区分に入っています".into()),
    }
}

/// 直している体系。
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Draft {
    pub id: Option<i64>,
    pub rev: Value,
    pub name: String,
    pub equipment: Vec<String>,
    pub note: String,
    pub segs: Vec<Seg>,
}

impl Draft {
    pub fn of(p: &Value) -> Self {
        let seg = |g: &Value| Seg {
            name: s(g, "name").into(),
            start: s(g, "start").into(),
            end: s(g, "end").into(),
            off: (g["crosses"] == true).then(|| g["dayOffset"].as_i64()).flatten(),
        };
        Draft {
            id: p["id"].as_i64(),
            rev: p["rev"].clone(),
            name: s(p, "name").into(),
            equipment: strs(&p["equipment"]),
            note: s(p, "note").into(),
            segs: arr(&p["segments"]).iter().map(seg).collect(),
        }
    }

    /// 送る中身。日を跨ぐ区分で選んでいないときは、決まった数え方を送る。
    pub fn body(&self, day: i64) -> Value {
        let seg = |g: &Seg| json!({"name": g.name, "start": g.start, "end": g.end, "dayOffset": g.cross().then(|| g.off.unwrap_or(day))});
        let segs: Vec<Value> = self.segs.iter().map(seg).collect();
        let mut b = json!({"name": self.name, "equipment": self.equipment, "segments": segs, "note": self.note});
        if self.id.is_some() {
            b["base_rev"] = self.rev.clone();
        }
        b
    }

    /// 直したか（版は見ない。跨がない区分に残った数え方も見ない）。
    pub fn same(&self, o: &Draft) -> bool {
        self.id == o.id
            && self.body(0)["segments"] == o.body(0)["segments"]
            && (&self.name, &self.equipment, &self.note) == (&o.name, &o.equipment, &o.note)
    }

    pub fn template(&mut self, t: &Value) {
        if self.name.is_empty() {
            self.name = s(t, "label").into();
        }
        self.segs = Draft::of(t).segs;
    }

    /// 区分を足す（前の区分の終わりから始める）。
    pub fn add(&mut self) {
        let start = self.segs.last().map_or("08:00".into(), |g| g.end.clone());
        self.segs.push(Seg { start, ..Seg::default() });
    }

    pub fn shift(&mut self, i: usize, down: bool) {
        let j = if down { i + 1 } else { i.wrapping_sub(1) };
        if i < self.segs.len() && j < self.segs.len() {
            self.segs.swap(i, j);
        }
    }

    pub fn equip_words(&self) -> String {
        match self.equipment.len() {
            0 => "全設備共通（どれも選んでいないので既定として使います）".into(),
            n => format!("{n} 設備に当てる"),
        }
    }
}

/// 札の入切。
pub fn flip(list: &mut Vec<String>, x: &str) {
    match list.iter().position(|n| n == x) {
        Some(i) => drop(list.remove(i)),
        None => list.push(x.into()),
    }
}

/// 札に並べる設備（選べる物と、もう無いが選んである物）。
pub fn names(all: &Value, mine: &[String]) -> Vec<String> {
    let mut v = strs(all);
    for n in mine {
        if !v.contains(n) {
            v.push(n.clone());
        }
    }
    v
}

/// 左の一覧の 1 行（番号・名前・添え書き）。
pub fn line(p: &Value) -> (i64, String, String) {
    (p["id"].as_i64().unwrap_or(0), s(p, "name").into(), format!("{}・{}区分", s(p, "equipmentText"), arr(&p["segments"]).len()))
}

/// 保存した後の知らせ。
pub fn saved(d: &Draft) -> String {
    format!("✓ 「{}」を保存しました（{}区分）。作業実績の「日＋直ごと」にすぐ効きます", d.name, d.segs.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn g(name: &str, start: &str, end: &str) -> Seg {
        Seg { name: name.into(), start: start.into(), end: end.into(), off: None }
    }

    /// 打った時刻は、全角・区切りなしでも時:分にそろう。読めない字は消さない。
    #[test]
    fn typed_times_are_tidied() {
        let t = ["8", "815", "８：１５", "2300", "8.15", "7:00"].map(tidy);
        assert_eq!(t, ["08:00", "08:15", "08:15", "23:00", "08:15", "07:00"]);
        assert_eq!((tidy("25:00"), tidy("朝"), tidy("")), ("25:00".into(), "朝".into(), String::new()));
    }

    /// 日を跨ぐ区分は、帯の右端と左端の 2 つに分かれる。同じ時刻どうしは描かない。
    #[test]
    fn a_night_shift_has_two_pieces() {
        let n = g("3直", "23:00", "07:00");
        assert!(n.cross() && !g("1直", "07:00", "15:00").cross());
        let p = n.pieces();
        assert_eq!(p.len(), 2);
        assert!((p[0].1 * 24. - 1.).abs() < 0.001 && p[1].0 == 0. && (p[1].1 * 24. - 7.).abs() < 0.001);
        assert!(g("x", "08:00", "08:00").pieces().is_empty() && g("x", "08:00", "").pieces().is_empty());
    }

    /// すき間と重なりを時間で言う。重なりが先。
    #[test]
    fn gaps_and_overlaps_are_told() {
        let three = [g("1直", "07:00", "15:00"), g("2直", "15:00", "23:00"), g("3直", "23:00", "07:00")];
        assert_eq!(cover_words(&three), (false, "24 時間がすき間なく区分に入っています".into()));
        assert!(cover_words(&three[..2]).1.contains("8 時間あります"));
        let over = [g("a", "07:00", "15:30"), g("b", "15:00", "23:00")];
        assert_eq!(cover_words(&over), (true, "区分が 0.5 時間重なっています（早い区分に数えます）".into()));
        assert!(!cover_words(&[]).0);
    }

    /// 跨がない区分には数え方を送らず、跨ぐ区分には決まった数え方を入れる。直したかどうかも、送る中身で見る。
    #[test]
    fn only_crossing_shifts_send_a_day() {
        let p = json!({"id": 3, "rev": 7, "name": "交替", "equipment": ["CR1"], "note": "", "segments": [
            {"name": "1直", "start": "07:00", "end": "15:00", "crosses": false, "dayOffset": 0},
            {"name": "3直", "start": "23:00", "end": "07:00", "crosses": true, "dayOffset": 1}]});
        let was = Draft::of(&p);
        let mut d = was.clone();
        d.segs[1].off = None;
        let b = d.body(-1);
        assert_eq!((&b["segments"][0]["dayOffset"], &b["segments"][1]["dayOffset"], &b["base_rev"]), (&Value::Null, &json!(-1), &json!(7)));
        assert!(!d.same(&was));
        d = was.clone();
        d.segs[0].off = Some(1);
        assert!(d.same(&was));
        assert!(Draft::default().body(0).get("base_rev").is_none());
    }

    /// テンプレートは、付けた名前を替えない。区分は前の終わりから足す。端の区分は動かない。
    #[test]
    fn a_template_keeps_the_typed_name() {
        let t = json!({"label": "日勤", "segments": [{"name": "日勤", "start": "08:15", "end": "17:05"}]});
        let mut d = Draft { name: "夜".into(), ..Draft::default() };
        d.template(&t);
        assert_eq!((d.name.as_str(), d.segs.len()), ("夜", 1));
        d.add();
        assert_eq!(d.segs[1].start, "17:05");
        d.shift(0, false);
        d.shift(1, true);
        assert_eq!(d.segs[0].name, "日勤");
        d.shift(1, false);
        assert_eq!(d.segs[1].name, "日勤");
    }
}

//! 一覧のカードの設計（段 G3-5a）: 方眼に置いた項目・組み込みのデザイン・タブ・畳める見出し・日付のまとまり。
//!
//! 今の画面の card-form.js と同じ決まり。置いた設計の形は中身の card_forms（/api/card-forms）が決める。

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// 1 つのタブに入れる項目の数（組み込みの「タブで分ける」。超えたら割る）
const TAB_MAX: usize = 36;
/// 長い字の列（1 段まるごと・2 段の高さ）
const LONG: [&str; 7] = ["備考", "コメント", "メモ", "内容", "詳細", "所見", "理由"];
/// 列の名で分けるまとまり（当たらない列は「そのほか」）
const GROUPS: [(&str, &[&str]); 3] = [
    ("不良", &["不良", "異常", "欠陥", "ロット", "設備", "発生"]),
    ("製造条件", &["合金", "調質", "材質", "質別", "品種", "板厚", "板幅", "厚さ", "幅", "重量", "長さ", "比重", "鋳造", "寸法", "数量"]),
    ("検査", &["検査", "判定", "担当", "工程", "入力", "確認"]),
];
const REST: &str = "そのほか";
const DATE_WORDS: [&str; 11] = ["日付", "日時", "年月日", "発生日", "検査日", "入力日", "作業日", "開始日", "終了日", "期限", "時刻"];

fn has(c: &str, words: &[&str]) -> bool {
    words.iter().any(|w| c.contains(w))
}

/// 長い字の入る列。
pub fn long(c: &str) -> bool {
    has(c, &LONG)
}

/// 名前から見て日付の列。
pub fn date_like(c: &str) -> bool {
    has(c, &DATE_WORDS) || c.ends_with('日')
}

/// 項目の種類。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Field,
    Combo,
    Text,
    Section,
    Dates,
}

/// 項目の見栄え（鍵は中身の card_forms と同じ）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Style {
    pub fs: String,
    pub bold: bool,
    pub color: String,
    pub bg: String,
    pub align: String,
    pub lab: String,
    pub border: String,
}

impl Default for Style {
    fn default() -> Self {
        let s = String::from;
        Self { fs: s("m"), bold: false, color: s(""), bg: s(""), align: s("left"), lab: s("top"), border: s("line") }
    }
}

/// 項目 1 つ（位置と大きさは方眼の升）。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Item {
    pub id: String,
    pub kind: Kind,
    pub col: String,
    pub cols: Vec<String>,
    pub label: String,
    pub text: String,
    pub expr: String,
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
    pub tab: String,
    pub fold: bool,
    pub shut: bool,
    pub st: Style,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tab {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Theme {
    pub accent: String,
    pub density: String,
    pub radius: u32,
}

impl Default for Theme {
    fn default() -> Self {
        Self { accent: "blue".into(), density: "normal".into(), radius: 9 }
    }
}

/// 設計の中身。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Body {
    pub cols: usize,
    pub row: usize,
    pub theme: Theme,
    pub items: Vec<Item>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tabs: Vec<Tab>,
}

impl Default for Body {
    fn default() -> Self {
        Self { cols: 12, row: 48, theme: Theme::default(), items: Vec::new(), tabs: Vec::new() }
    }
}

impl Body {
    pub fn read(v: &Value) -> Self {
        serde_json::from_value(v.clone()).unwrap_or_default()
    }

    /// 分けて出すタブ（2 つ以上のときだけ）。
    pub fn tabs(&self) -> &[Tab] {
        if self.tabs.len() >= 2 {
            &self.tabs
        } else {
            &[]
        }
    }

    /// いま出すタブ（無い名なら先頭）。
    pub fn tab_of(&self, want: &str) -> &str {
        let ts = self.tabs();
        ts.iter().find(|t| t.id == want).or(ts.first()).map_or("", |t| t.id.as_str())
    }

    /// そのタブの項目（タブの書いていない項目は先頭のタブ）。
    pub fn in_tab(&self, tab: &str) -> Vec<&Item> {
        let Some(first) = self.tabs().first() else { return self.items.iter().collect() };
        let now = self.tab_of(tab);
        self.items.iter().filter(|it| if it.tab.is_empty() { first.id == now } else { it.tab == now }).collect()
    }

    /// 畳んでいる見出し（はじめに畳んでおく物と、この PC で開いた・畳んだ物）。
    pub fn shut(&self, mine: &Value) -> BTreeSet<String> {
        let folds = self.items.iter().filter(|it| it.kind == Kind::Section && it.fold);
        folds.filter(|it| mine[&it.id].as_bool().unwrap_or(it.shut)).map(|it| it.id.clone()).collect()
    }
}

/// 畳んだ見出しの下を、次の見出しまで隠して詰める。
#[derive(Debug, Default)]
pub struct Folds {
    ranges: Vec<(usize, usize)>,
    end: usize,
    /// 見出し → 隠した項目の数
    pub count: BTreeMap<String, usize>,
}

impl Folds {
    pub fn new(items: &[&Item], shut: &BTreeSet<String>) -> Self {
        let mut secs: Vec<&&Item> = items.iter().filter(|it| it.kind == Kind::Section).collect();
        secs.sort_by_key(|it| it.y);
        let mut f = Self { end: items.iter().map(|it| it.y + it.h).max().unwrap_or(0), ..Self::default() };
        for (k, s) in secs.iter().enumerate().filter(|(_, s)| s.fold && shut.contains(&s.id)) {
            let (a, b) = (s.y + s.h, secs.get(k + 1).map_or(usize::MAX, |n| n.y));
            f.ranges.push((a, b));
            let under = items.iter().filter(|it| it.kind != Kind::Section && it.y >= a && it.y < b).count();
            f.count.insert(s.id.clone(), under);
        }
        f
    }

    pub fn hides(&self, it: &Item) -> bool {
        self.ranges.iter().any(|(a, b)| it.y >= *a && it.y < *b)
    }

    /// 詰めた後の段。
    pub fn y(&self, y: usize) -> usize {
        y - self.ranges.iter().map(|(a, b)| y.min(*b).min(self.end).saturating_sub(*a)).sum::<usize>()
    }
}

/// 日付の字 → 分（1970/1/1 からの。読めなければ無い）。
pub fn minutes(t: &str) -> Option<i64> {
    let s: Vec<char> = t.trim().chars().collect();
    let (y, m, d, hm) = (0..s.len()).find_map(|i| dated(&s[i..])).or_else(|| packed(&s))?;
    let day = chrono::NaiveDate::from_ymd_opt(y as i32, m as u32, 1)?.signed_duration_since(chrono::NaiveDate::default()).num_days();
    let (h, mi) = hm.unwrap_or((0, 0));
    Some((day + d - 1) * 1440 + h * 60 + mi)
}

type Ymd = (i64, i64, i64, Option<(i64, i64)>);

/// 頭から lo〜hi 桁の数（とった残り）。
fn digits(s: &[char], lo: usize, hi: usize) -> Option<(i64, &[char])> {
    let n = s.iter().take(hi).take_while(|c| c.is_ascii_digit()).count();
    (n >= lo).then(|| (s[..n].iter().fold(0, |a, c| a * 10 + i64::from(*c as u32 - 48)), &s[n..]))
}

/// 空白をはさんだ区切りの字 1 つ。
fn mark(s: &[char], word: char) -> Option<&[char]> {
    let s = &s[s.iter().take_while(|c| c.is_whitespace()).count()..];
    let (c, rest) = s.split_first()?;
    let ok = matches!(c, '-' | '/' | '.') || *c == word;
    ok.then(|| &rest[rest.iter().take_while(|c| c.is_whitespace()).count()..])
}

/// 2026/4/1・2026年4月1日・2026-04-01T10:05 など。
fn dated(s: &[char]) -> Option<Ymd> {
    let (y, s) = digits(s, 4, 4)?;
    let (m, s) = digits(mark(s, '年')?, 1, 2)?;
    let (d, s) = digits(mark(s, '月')?, 1, 2)?;
    let time = || {
        let n = s.iter().take_while(|c| !c.is_ascii_digit()).count();
        let (h, s) = (1..=3).contains(&n).then(|| digits(&s[n..], 1, 2)).flatten()?;
        let (c, s) = s.split_first()?;
        matches!(c, ':' | '時').then(|| digits(s, 2, 2)).flatten().map(|(mi, _)| (h, mi))
    };
    Some((y, m, d, time()))
}

/// 20260401・202604011005。
fn packed(s: &[char]) -> Option<Ymd> {
    let (y, s) = digits(s, 4, 4)?;
    let (m, s) = digits(s, 2, 2)?;
    let (d, s) = digits(s, 2, 2)?;
    let time = digits(s, 2, 2).and_then(|(h, s)| digits(s, 2, 2).map(|(mi, _)| (h, mi)));
    Some((y, m, d, time))
}

/// 前の日付からの間（「＋3日」「＋5時間」「同じ日」）。
pub fn gap(a: i64, b: i64) -> String {
    let near = |n: i64, unit: i64| (n + unit / 2).div_euclid(unit);
    match b - a {
        n if n < 0 => String::new(),
        n if n < 1440 => match near(n, 60) {
            0 => "同じ日".to_string(),
            h => format!("＋{h}時間"),
        },
        n => format!("＋{}日", near(n, 1440)),
    }
}

/// 日付のまとまりの 1 つ（前の日付からの間・名前・値・読めたか）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Date {
    pub gap: String,
    pub label: String,
    pub text: String,
    pub ok: bool,
}

/// 日付の列の値を、日付の順に（読めない・空の値は後ろ）。
pub fn dates(list: Vec<(String, String)>) -> Vec<Date> {
    let mut all: Vec<(Option<i64>, String, String)> = list.into_iter().map(|(l, t)| (minutes(&t), l, t)).collect();
    all.sort_by_key(|x| (x.0.is_none(), x.0));
    let mut last = None;
    let one = |(at, label, text): (Option<i64>, String, String)| {
        let gap = last.zip(at).map_or(String::new(), |(a, b)| gap(a, b));
        last = at.or(last);
        Date { gap, label, text, ok: at.is_some() }
    };
    all.into_iter().map(one).collect()
}

/// 似た名前の列のまとまり（末尾の番号を除いた名前・「_」の前の頭が 3 つ以上で同じ）→ (名, [(列, 短い名)])。
fn families(cols: &[String]) -> Vec<(String, Vec<(String, String)>)> {
    let mut all: Vec<(String, Vec<(String, String)>)> = Vec::new();
    for c in cols {
        let stem = c.trim_end_matches(|x: char| x.is_ascii_digit() || ('０'..='９').contains(&x));
        let head = stem.trim_end_matches(|x: char| x.is_whitespace() || "_-#№".contains(x));
        let (name, short) = if stem.len() < c.len() && !head.is_empty() {
            (head, &c[stem.len()..])
        } else {
            match c.split_once('_') {
                Some((a, b)) if !b.is_empty() && (1..=20).contains(&a.chars().count()) => (a, b),
                _ => continue,
            }
        };
        let one = (c.clone(), short.to_string());
        match all.iter_mut().find(|f| f.0 == name) {
            Some(f) => f.1.push(one),
            None => all.push((name.to_string(), vec![one])),
        }
    }
    all.retain(|f| f.1.len() >= 3);
    all
}

/// 選べる設計（組み込み・置いた物）。
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Design {
    pub id: String,
    pub name: String,
    pub note: String,
    /// 置いた所（「組み込み」「自分だけ」「全員」…）
    pub scope: String,
    pub standard: bool,
    pub body: Body,
    /// 置いた物: 置き場の鍵・上書きできるか・版の番号
    pub home: String,
    pub edit: bool,
    pub rev: i64,
}

/// 組み込みを組む係（項目の名を通しの番号で付ける。描くたびに変わらない）。
#[derive(Default)]
struct Maker {
    n: usize,
}

/// 並べた項目と、次に空く段。
type Flow = (Vec<Item>, usize);

fn base36(mut n: usize) -> String {
    let mut out = Vec::new();
    while n > 0 {
        out.push(char::from_digit((n % 36) as u32, 36).unwrap_or('0'));
        n /= 36;
    }
    out.iter().rev().collect()
}

fn st(f: impl FnOnce(&mut Style)) -> Style {
    let mut s = Style::default();
    f(&mut s);
    s
}

fn big() -> Style {
    st(|s| (s.fs, s.bold) = ("l".into(), true))
}

/// いちばん先に見る物（不良名。無ければ先頭）を大きく。赤いのは不良名だけ。
fn emphasize(items: &mut [Item]) {
    let k = items.iter().position(|x| bad(&x.col));
    if let Some(it) = items.get_mut(k.unwrap_or(0)) {
        it.st = Style { color: if k.is_some() { "red" } else { "" }.into(), ..big() };
    }
}

/// 赤く出す列（不良の名）。
fn bad(c: &str) -> bool {
    has(c, &["不良名", "異常名", "不良"])
}

fn grouped(list: &[String]) -> Vec<(&'static str, Vec<String>)> {
    let mut g: Vec<(&str, Vec<String>)> = GROUPS.iter().map(|x| (x.0, Vec::new())).chain([(REST, Vec::new())]).collect();
    for c in list {
        let k = GROUPS.iter().position(|x| has(c, x.1)).unwrap_or(GROUPS.len());
        g[k].1.push(c.clone());
    }
    g.retain(|x| !x.1.is_empty());
    g
}

impl Maker {
    fn id(&mut self) -> String {
        self.n += 1;
        format!("b{}", base36(self.n))
    }

    fn section(&mut self, text: &str, y: usize, fold: bool, shut: bool) -> Item {
        Item { id: self.id(), kind: Kind::Section, text: text.into(), y, w: 12, h: 1, fold, shut, ..Item::default() }
    }

    /// per 個ずつ並べる（長い字の列は 1 段まるごと・2 段）。
    fn flow(&mut self, list: &[(String, String)], per: usize, y0: usize, st: &Style, span: usize) -> Flow {
        let (mut out, mut x, mut y, w) = (Vec::new(), 0, y0, span / per);
        for (col, label) in list {
            let long = long(col);
            if long && x > 0 {
                (x, y) = (0, y + 1);
            }
            let (w, h) = if long { (span, 2) } else { (w, 1) };
            let id = self.id();
            out.push(Item { id, col: col.clone(), label: label.clone(), x, y, w, h, st: st.clone(), ..Item::default() });
            x += w;
            if x >= span {
                (x, y) = (0, y + h);
            }
        }
        (out, if x > 0 { y + 1 } else { y })
    }

    fn plain(&mut self, list: &[String], per: usize, y0: usize, st: &Style, span: usize) -> Flow {
        let list: Vec<(String, String)> = list.iter().map(|c| (c.clone(), String::new())).collect();
        self.flow(&list, per, y0, st, span)
    }

    /// まとまりごとに見出しの線（fold: 畳める。「そのほか」ははじめ畳んでおく）。
    fn sectioned(&mut self, list: &[String], fold: bool, y0: usize) -> Flow {
        let used = grouped(list);
        if used.len() < 2 {
            return self.plain(list, 3, y0, &Style::default(), 12);
        }
        let (mut items, mut y) = (Vec::new(), y0);
        for (k, (name, l)) in used.iter().enumerate() {
            items.push(self.section(name, y, fold, fold && *name == REST));
            let (mut f, next) = self.plain(l, 3, y + 1, &if k == 0 { big() } else { Style::default() }, 12);
            if k == 0 {
                emphasize(&mut f);
            }
            items.extend(f);
            y = next;
        }
        (items, y)
    }
}

/// 組み込みの設計（cols: 出す列の並び。dates: 中身が日付と見た列）。
pub fn builtins(cols: &[String], dates: &[String]) -> Vec<Design> {
    let mut m = Maker::default();
    let theme = |density: &str, radius| Theme { density: density.into(), radius, ..Theme::default() };
    let std = m.sectioned(cols, false, 0).0;
    // タブで分ける: まとまりを 1 つずつのタブに
    let (mut tabs, mut tabbed): (Vec<Tab>, Vec<Item>) = Default::default();
    for (g, (name, l)) in grouped(cols).iter().enumerate() {
        for (k, part) in l.chunks(TAB_MAX).enumerate() {
            let id = format!("t{}", tabs.len() + 1);
            let name = if l.len() > TAB_MAX { format!("{name} {}", k + 1) } else { name.to_string() };
            let first = g + k == 0;
            let mut f = m.plain(part, 3, 0, &if first { big() } else { Style::default() }, 12).0;
            if first {
                emphasize(&mut f);
            }
            f.iter_mut().for_each(|it| it.tab = id.clone());
            tabbed.extend(f);
            tabs.push(Tab { id, name });
        }
    }
    // 似た名前をまとめる: まとまりに入らない列は上に、似た名前は畳める見出しの下に 6 つずつ
    let fams = families(cols);
    let inside = |c: &String| fams.iter().any(|f| f.1.iter().any(|x| x.0 == *c));
    let out: Vec<String> = cols.iter().filter(|c| !inside(c)).cloned().collect();
    let (mut family, mut y) = m.sectioned(&out, false, 0);
    for (name, l) in &fams {
        family.push(m.section(&format!("{name}（{}）", l.len()), y, true, false));
        let f = m.flow(l, 6, y + 1, &Style::default(), 12);
        family.extend(f.0);
        y = f.1;
    }
    // 日付をまとめる: 日付の列を 1 つの項目に集め、ほかは標準の形
    let is_date = |c: &&String| dates.contains(c) || date_like(c);
    let dcols: Vec<String> = cols.iter().filter(is_date).cloned().collect();
    let dated = (dcols.len() >= 2).then(|| {
        let rest: Vec<String> = cols.iter().filter(|c| !is_date(c)).cloned().collect();
        let rest = m.sectioned(&rest, false, 2).0;
        let (id, label) = (m.id(), format!("日付（{}）", dcols.len()));
        let head = Item { id, kind: Kind::Dates, cols: dcols.clone(), label, w: 12, h: 2, ..Item::default() };
        [vec![head], rest].concat()
    });
    let fold = m.sectioned(cols, true, 0).0;
    let rest = m.plain(cols.get(3..).unwrap_or(&[]), 4, 3, &Style::default(), 12).0;
    let key = |(i, c): (usize, &String), m: &mut Maker| {
        let st = Style { fs: "xl".into(), bold: true, color: if i == 0 && bad(c) { "red" } else { "" }.into(), ..Style::default() };
        Item { id: m.id(), col: c.clone(), x: i * 4, w: 4, h: 2, st, ..Item::default() }
    };
    let mut keys: Vec<Item> = cols.iter().take(3).enumerate().map(|x| key(x, &mut m)).collect();
    keys.push(m.section(REST, 2, false, false));
    keys.extend(rest);
    let lab = |l: &str, b: &str| st(|s| (s.lab, s.border) = (l.into(), b.into()));
    let two = m.plain(cols, 2, 0, &lab("left", "line"), 12).0;
    let ledger = m.plain(cols, 2, 0, &lab("spread", "none"), 12).0;
    let form = m.plain(cols, 3, 0, &lab("legend", "line"), 12).0;
    // 多くの列を 1 画面に（名前を左・値を右の両端、低い段・詰める）
    let low = st(|s| (s.lab, s.fs) = ("spread".into(), "s".into()));
    let mut dense =
        |per, span| Body { cols: span, row: 32, theme: theme("compact", 5), items: m.plain(cols, per, 0, &low, span).0, tabs: vec![] };
    let (d4, d5, d6) = (dense(4, 12), dense(5, 20), dense(6, 24));
    let body = |items| Body { items, ..Body::default() };
    let names = fams.iter().map(|f| f.0.as_str()).collect::<Vec<_>>().join("・");
    let mut all = vec![
        ("standard", "標準", "まとまりごとに見出しの線・3 列".to_string(), body(std)),
        ("tabs", "タブで分ける", "まとまりごとにタブ（多ければ 2 つに割る）".into(), Body { tabs, ..body(tabbed) }),
        ("fold", "畳める見出し", "見出しを押して開く・畳む（そのほかは畳んでおく）".into(), body(fold)),
    ];
    if !fams.is_empty() {
        all.push(("family", "似た名前をまとめる", format!("{names} を畳める見出しの下に 6 列"), body(family)));
    }
    if let Some(items) = dated {
        let note = format!("日付 {} 列を日付の順に並べ、間の日数", dcols.len());
        all.push(("dates", "日付をまとめる", note, body(items)));
    }
    all.extend([
        ("key", "要点", "先頭の 3 つを大きく".to_string(), body(keys)),
        ("two", "2 段", "名前を左に 2 列".into(), Body { row: 40, ..body(two) }),
        ("ledger", "明細", "名前と値を両端に 2 列".into(), Body { row: 36, theme: theme("compact", 5), ..body(ledger) }),
        ("form", "フォーム", "名前を枠の線に乗せる".into(), Body { row: 52, theme: theme("roomy", 5), ..body(form) }),
        ("dense4", "4 列", "多くの列を 1 画面に（4 列）".into(), d4),
        ("dense5", "5 列", "多くの列を 1 画面に（5 列）".into(), d5),
        ("dense6", "6 列", "多くの列を 1 画面に（6 列）".into(), d6),
    ]);
    let one = |(id, name, note, body): (&str, &str, String, Body)| Design {
        id: format!("b:{id}"),
        name: name.into(),
        note,
        scope: "組み込み".into(),
        standard: false,
        body,
        ..Design::default()
    };
    all.into_iter().map(one).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn names(l: &[&str]) -> Vec<String> {
        l.iter().map(|s| s.to_string()).collect()
    }

    fn of<'a>(all: &'a [Design], id: &str) -> &'a Body {
        &all.iter().find(|d| d.id == id).unwrap().body
    }

    #[test]
    fn builtins_group_columns_by_their_names() {
        let cols = names(&["発生日", "設備", "不良名", "重量", "検査日", "備考", "項目01", "項目02", "項目03"]);
        let all = builtins(&cols, &[]);
        let std = of(&all, "b:standard");
        let secs: Vec<_> = std.items.iter().filter(|i| i.kind == Kind::Section).map(|i| (i.text.as_str(), i.y)).collect();
        assert_eq!(secs, [("不良", 0), ("製造条件", 2), ("検査", 4), ("そのほか", 6)]);
        let bad = std.items.iter().find(|i| i.col == "不良名").unwrap();
        assert_eq!((bad.x, bad.y, bad.st.color.as_str(), bad.st.fs.as_str()), (8, 1, "red", "l"));
        // 長い字の列は 1 段まるごと・2 段。続く列は次の段から
        let long = std.items.iter().find(|i| i.col == "備考").unwrap();
        assert_eq!((long.x, long.y, long.w, long.h), (0, 7, 12, 2));
        assert_eq!(std.items.iter().find(|i| i.col == "項目01").unwrap().y, 9);
        let fam = of(&all, "b:family").items.iter().find(|i| i.fold).unwrap().text.clone();
        assert_eq!((fam.as_str(), of(&all, "b:tabs").tabs().len(), of(&all, "b:dates").items[0].cols.len()), ("項目（3）", 4, 2));
        assert!(of(&all, "b:fold").shut(&json!({})).len() == 1, "「そのほか」だけ、はじめは畳む");
        assert_eq!(of(&all, "b:dense5").items[1].x, 4);
        assert_eq!(builtins(&names(&["重量", "板厚"]), &[]).len(), 10, "まとまりも日付も無ければ、その 2 つは出さない");
    }

    #[test]
    fn a_folded_section_closes_up_to_the_next_one() {
        let sec = |id: &str, y, fold| Item { id: id.into(), kind: Kind::Section, y, w: 12, h: 1, fold, ..Item::default() };
        let one = |id: &str, y, h| Item { id: id.into(), y, w: 4, h, ..Item::default() };
        let b =
            Body { items: vec![sec("a", 0, true), one("1", 1, 1), one("2", 2, 2), sec("b", 4, true), one("3", 5, 1)], ..Body::default() };
        let shut = b.shut(&json!({"a": true}));
        let f = Folds::new(&b.in_tab(""), &shut);
        assert_eq!(
            b.items.iter().map(|i| (f.hides(i), f.y(i.y))).collect::<Vec<_>>(),
            [(false, 0), (true, 1), (true, 1), (false, 1), (false, 2)]
        );
        assert_eq!(f.count["a"], 2);
        // 置いた設計の「はじめは畳む」は、この PC で開いたら効かない
        let kept = Body::read(
            &json!({"items": [{"id": "s", "kind": "section", "fold": true, "shut": true, "h": 1}], "tabs": [{"id": "t1", "name": "基本"}]}),
        );
        assert!(kept.shut(&json!({})).contains("s") && kept.shut(&json!({"s": false})).is_empty() && kept.tabs().is_empty());
    }

    #[test]
    fn dates_come_in_order_with_the_days_between() {
        let at = |s| minutes(s).unwrap();
        assert_eq!(at("2026/04/01"), at("20260401"));
        assert_eq!(at("2026年4月1日 10時05分"), at("2026-04-01T10:05:30"));
        assert_eq!((minutes("26/04/01"), minutes("2026/13/01"), minutes("abc")), (None, None, None));
        let l = [
            ("検査日", "2026/04/04"),
            ("空", ""),
            ("発生日", "2026/04/01"),
            ("入力日時", "2026-04-04T08:15"),
            ("同じ", "2026/04/04 08:20"),
        ];
        let d = dates(l.iter().map(|x| (x.0.to_string(), x.1.to_string())).collect());
        assert_eq!(
            d.iter().map(|x| (x.label.as_str(), x.gap.as_str())).collect::<Vec<_>>(),
            [("発生日", ""), ("検査日", "＋3日"), ("入力日時", "＋8時間"), ("同じ", "同じ日"), ("空", "")]
        );
        assert!(!d[4].ok);
    }
}

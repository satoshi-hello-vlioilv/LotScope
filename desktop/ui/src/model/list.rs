//! 品質の一覧（今の画面の lotlist.js・lotlist-columns.js・virtual-rows.js）の決まり。画面の作りを知らない純粋な関数だけを置く。
//!
//! 今の画面は、離れた所へ送ると、間のページを順に全部読んでから見せる（10 万行のいちばん下まで 約 12 秒）。ここでは見えている所の
//! ページだけを読む（`Pages`。1 ページ 約 50 ms）。並べ替え・絞り込みは中身が全部の行に当てるので、どのページから読んでも並びは同じ。

use super::screen::Measure;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::ops::Range;

/// 並べ替えのキーの上限（中身の決まりと同じ）。
pub const MAX_SORTS: usize = 4;
pub const SORTS: &str = "tpa.lotlist.sorts.v1";
/// 列の幅を中身から決めるときの下限と上限。
const AUTO: (f32, f32) = (30., 320.);
/// ロット番号の横の虫眼鏡のぶん。
const LENS_W: f32 = 22.;
/// この幅（全角 12 字ほど）までの値は、少ししか無くても「…」にしない（今の画面の WHOLE_W）
const WHOLE: f32 = 170.;
/// 覚えておくページの数（超えたら、見ている所から遠いページを捨てる）。
const KEEP: usize = 40;

/// 見せ方の覚えの名（表ごと）。
pub const LAYOUTS: &str = "tpa.lotlist.layout.v1";

/// 列の並び・幅・名前など（覚え tpa.lotlist.layout.v1 の、この表のぶん）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout(Value);

/// 列 1 つの見せ方。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Col {
    pub key: String,
    pub label: String,
    pub width: f32,
    /// データと見出しの揃え
    pub align: Side,
    pub head: Side,
    /// ロット番号の列（押せる・虫眼鏡が付く）
    pub lot: bool,
    /// 並べ替え（何番目か・大きい順か）
    pub sort: Option<(usize, bool)>,
    /// 幅を固定している（見出しの端を引いても変わらない）
    pub locked: bool,
    /// 目印の色（この窓だけ）
    pub tint: Option<u32>,
}

/// 揃え。
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Left,
    Center,
    Right,
}

impl Side {
    fn of(t: &str) -> Option<Self> {
        Some(match t {
            "left" => Self::Left,
            "center" => Self::Center,
            "right" => Self::Right,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Sort {
    pub column: String,
    pub desc: bool,
}

/// 覚えと、置いたカードの設計で使う、表の名。
pub fn target(table: &str) -> String {
    format!("lotlist:{table}")
}

impl Layout {
    /// 覚えの字（GET /api/ui-state の keys）と表の名から。
    pub fn of(ui_state: &Value, table: &str) -> Self {
        Self(super::tabs::memo(ui_state, LAYOUTS)[target(table)].clone())
    }

    pub(super) fn from_value(v: Value) -> Self {
        Self(v)
    }

    pub fn value(&self) -> &Value {
        &self.0
    }

    /// 手で決めた幅。
    pub fn hand(&self, c: &str) -> Option<f32> {
        self.0["widths"][c].as_f64().filter(|w| *w > 0.).map(|w| super::listcols::hand_width(w as f32))
    }

    pub(super) fn list(&self, k: &str) -> Vec<&str> {
        self.0[k].as_array().into_iter().flatten().filter_map(Value::as_str).collect()
    }

    pub fn label<'a>(&'a self, c: &'a str) -> &'a str {
        self.0["names"][c].as_str().filter(|n| !n.is_empty()).unwrap_or(c)
    }

    /// 列の書式（無ければ null）。
    pub fn format(&self, c: &str) -> &Value {
        &self.0["formats"][c]
    }

    /// セルに出す字（読み替えルールが決めた字か、列の書式を当てた字）。
    pub fn shown(&self, row: &Value, c: &str) -> String {
        super::made::seen(row, c).map_or_else(|| self.formatted_text(row, c), str::to_string)
    }

    /// 列の書式を当てた字（読み替える前）。
    pub fn formatted_text(&self, row: &Value, c: &str) -> String {
        super::colfmt::apply(self.format(c), &text(row, c))
    }

    /// 出す列を並びの順に。ロット番号は隠せない。
    pub fn visible(&self, cols: &[String], lot: &str) -> Vec<String> {
        let hidden = self.list("hidden");
        self.arranged(cols, lot).into_iter().filter(|c| c == lot || !hidden.contains(&c.as_str())).collect()
    }

    /// 隠した列も入れた並び。覚えに無い列は後ろ、ロット番号はまだ並べていないときだけ先頭。
    pub fn arranged(&self, cols: &[String], lot: &str) -> Vec<String> {
        let order = self.list("order");
        let mut seen = HashSet::new();
        let known = |c: &&str| cols.iter().any(|x| x == c);
        let mut out: Vec<&str> = order.iter().copied().filter(known).chain(cols.iter().map(String::as_str)).collect();
        out.retain(|c| seen.insert(*c));
        if !order.contains(&lot) {
            if let Some(i) = out.iter().position(|c| *c == lot) {
                let c = out.remove(i);
                out.insert(0, c);
            }
        }
        out.into_iter().map(str::to_string).collect()
    }

    /// データと見出しの揃え（決めていなければ、数の書式の列は右・ほかは左、見出しは中央）。
    pub fn sides(&self, c: &str) -> (Side, Side) {
        let a = |k: &str| self.0["aligns"][c][k].as_str().unwrap_or("");
        let data = Side::of(a("data")).unwrap_or(match self.format(c)["kind"].as_str() {
            Some("number") => Side::Right,
            _ => Side::Left,
        });
        let head = if a("head") == "follow" { data } else { Side::of(a("head")).unwrap_or(Side::Center) };
        (data, head)
    }

    /// 決めた幅。無ければ、見出しと先頭 40 行の字から決める（数の列はいちばん長い数・字の列は、WHOLE までの短い値は切らず、
    /// 長い文だけ長い 1 割を「…」に任せる）。
    fn width(&self, c: &str, rows: &[Value], pad: f32, measure: Measure) -> (f32, bool) {
        if let Some(w) = self.hand(c) {
            return (w, true);
        }
        let texts: Vec<String> = rows.iter().take(40).map(|r| self.shown(r, c)).collect();
        let mut ws: Vec<f32> = texts.iter().map(|t| measure(t, 13.5, false)).collect();
        ws.sort_by(f32::total_cmp);
        let filled: Vec<&str> = texts.iter().map(|t| t.trim()).filter(|t| !t.is_empty()).collect();
        let numeric = !filled.is_empty() && filled.iter().filter(|t| numeral(t)).count() * 10 >= filled.len() * 8;
        let at = if numeric { ws.len().saturating_sub(1) } else { (ws.len() * 9 / 10).min(ws.len().saturating_sub(1)) };
        let short = ws.iter().rev().find(|w| **w <= WHOLE).copied().unwrap_or(0.);
        let body = ws.get(at).copied().unwrap_or(0.).max(short) + pad * 2. + 4.;
        let head = measure(self.label(c), 13., true) + pad * 2. + 10.;
        (body.max(head).clamp(AUTO.0, AUTO.1).round(), false)
    }

    /// 出す列の見せ方。rows は先頭のページ（幅を決める）。
    pub fn cols(&self, names: &[String], lot: &str, rows: &[Value], sorts: &[Sort], pad: f32, measure: Measure) -> Vec<Col> {
        self.visible(names, lot)
            .into_iter()
            .map(|c| {
                let (w, fixed) = self.width(&c, rows, pad, measure);
                let is_lot = c == lot;
                let (align, head) = self.sides(&c);
                Col {
                    label: self.label(&c).to_string(),
                    width: w + if is_lot && !fixed { LENS_W } else { 0. },
                    align,
                    head,
                    lot: is_lot,
                    sort: sorts.iter().position(|s| s.column == c).map(|i| (i, sorts[i].desc)),
                    locked: self.locked(&c),
                    tint: None,
                    key: c,
                }
            })
            .collect()
    }
}

/// 横に sx だけ送った幅 w の窓に、少しでも見えている列の番号。
pub fn seen_cols(cols: &[Col], sx: f32, w: f32) -> Range<usize> {
    let ends = |x: &mut f32, c: &Col| {
        *x += c.width;
        Some(*x)
    };
    let ends: Vec<f32> = cols.iter().scan(0., ends).collect();
    let from = ends.partition_point(|e| *e <= sx);
    let to = ends.partition_point(|e| *e < sx + w);
    from..(to + 1).min(cols.len()).max(from)
}

pub use super::cell::text;

/// 数に読める字（`[-+]?[\d,]*\.?\d+(e[-+]?\d+)?`）。
fn numeral(t: &str) -> bool {
    let t = t.strip_prefix(['-', '+']).unwrap_or(t);
    let (m, e) = match t.split_once(['e', 'E']) {
        Some((m, e)) => (m, Some(e.strip_prefix(['-', '+']).unwrap_or(e))),
        None => (t, None),
    };
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let head = |s: &str| s.bytes().all(|b| b.is_ascii_digit() || b == b',');
    let body = match m.split_once('.') {
        Some((a, b)) => head(a) && digits(b),
        None => head(m) && m.ends_with(|c: char| c.is_ascii_digit()),
    };
    body && e.is_none_or(digits)
}

/// 見出しを押した後の並べ替え: 小さい順 → 大きい順 → 外す。shift は、ほかのキーを残してその列だけを回す。上限を超えて足すときは言葉を返す。
pub fn click_sort(sorts: &[Sort], column: &str, shift: bool) -> Result<Vec<Sort>, String> {
    let key = |desc| Sort { column: column.to_string(), desc };
    let at = sorts.iter().position(|s| s.column == column);
    if !shift {
        return Ok(match at {
            Some(i) if sorts.len() == 1 => (!sorts[i].desc).then(|| key(true)).into_iter().collect(),
            _ => vec![key(false)],
        });
    }
    let mut out = sorts.to_vec();
    match at {
        Some(i) if out[i].desc => drop(out.remove(i)),
        Some(i) => out[i].desc = true,
        None if out.len() < MAX_SORTS => out.push(key(false)),
        None => return Err(format!("並べ替えのキーは、まとめる段と合わせて{MAX_SORTS}つまでです")),
    }
    Ok(out)
}

pub fn sorts_json(sorts: &[Sort]) -> Value {
    sorts.iter().map(|s| json!({"column": s.column, "dir": if s.desc { "desc" } else { "asc" }})).collect()
}

/// 中身が確かめた並べ替え（実在する列だけ）を読む。
pub fn sorts_of(v: &Value) -> Vec<Sort> {
    let one = |s: &Value| Some(Sort { column: s["column"].as_str()?.to_string(), desc: s["dir"].as_str() == Some("desc") });
    v.as_array().into_iter().flatten().filter_map(one).collect()
}

/// どの行か（表・検索・条件）。一覧と集計表が同じ物を使う。
pub fn narrow<'a>(table: &'a str, search: &'a str, filters: &'a str) -> Vec<(&'static str, &'a str)> {
    [("table", table), ("search", search), ("filters", filters)].into_iter().filter(|x| !x.1.is_empty()).collect()
}

/// 1 ページの問い合わせの字（GET /api/lotlist）。page は 1 から。more: 並べ替えと、まとめる段（arrange の sent）。
pub fn query(table: &str, search: &str, filters: &str, more: &[(&str, String)], page: usize, size: usize) -> String {
    let (page, size) = (page.to_string(), size.to_string());
    let mut q = narrow(table, search, filters);
    q.push(("page", &page));
    q.push(("page_size", &size));
    q.extend(more.iter().map(|(k, v)| (*k, v.as_str())));
    crate::api::q(&q)
}

/// 覚えに並べ替えを書く（tpa.lotlist.sorts.v1 の、この表のぶん。空なら消す）。
pub fn keep_sorts(all: &Value, table: &str, sorts: &[Sort]) -> Value {
    let mut m: Map<String, Value> = all.as_object().cloned().unwrap_or_default();
    if sorts.is_empty() {
        m.remove(table);
    } else {
        m.insert(table.to_string(), sorts_json(sorts));
    }
    Value::Object(m)
}

/// 元データの札（字・強め方）。loaded は、いま出している一覧を読んだときの写しの時刻（copiedAt）。
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub enum Mood {
    Plain,
    /// 新しい版を取り込んだ（押すと表示を更新）
    New,
    Warn,
}

/// 時刻の札の字（月/日 時:分。この PC の時計）。
pub fn hm(sec: f64) -> String {
    use chrono::{Datelike, Local, TimeZone, Timelike};
    match Local.timestamp_opt(sec as i64, 0).single() {
        Some(t) if sec != 0. => format!("{}/{:02} {:02}:{:02}", t.month(), t.day(), t.hour(), t.minute()),
        _ => String::new(),
    }
}

/// データの古さ（48 時間未満は時間で・ほかは日で）。
fn age(h: f64) -> String {
    if h < 48. {
        format!("{}時間前", (h + 0.5).floor())
    } else {
        format!("{}日前", (h / 24.).floor())
    }
}

pub fn fresh(source: &Value, loaded: Option<f64>) -> (String, Mood) {
    if !source.is_object() {
        return ("元データ 確認中".into(), Mood::Plain);
    }
    let on = |k: &str| source[k].as_bool() == Some(true);
    let at = hm(source["at"].as_f64().unwrap_or(0.));
    let newer = loaded.zip(source["copiedAt"].as_f64()).is_some_and(|(l, c)| c > l + 0.5);
    if on("stale") {
        let old = source["ageHours"].as_f64().map(age).unwrap_or_default();
        (format!("元データが古い {at}（{old}）"), Mood::Warn)
    } else if !on("mirrored") {
        let t = if on("unreachable") {
            "共有に届きません（写しもまだありません）"
        } else {
            "共有から手元へ写しています（写し終えると一覧が出ます）"
        };
        (t.into(), Mood::Warn)
    } else if newer {
        (format!("新しい版を取り込みました（{at}）・押すと表示を更新"), Mood::New)
    } else if on("unreachable") {
        (format!("共有に届きません・前の写し（{at}）を表示中"), Mood::Warn)
    } else {
        (format!("元データ {at}"), Mood::Plain)
    }
}

/// 並べ替えの札の字（「重量 ▼ › 板厚 ▲」）。
pub fn sort_words(sorts: &[Sort], layout: &Layout) -> String {
    let one = |s: &Sort| format!("{} {}", layout.label(&s.column), if s.desc { "▼" } else { "▲" });
    sorts.iter().map(one).collect::<Vec<_>>().join(" › ")
}

/// 読んだページ（とびとび）。行の番号は 0 から、ページの番号も 0 から。
#[derive(Debug, Default)]
pub struct Pages {
    pub count: usize,
    pub size: usize,
    got: BTreeMap<usize, Vec<Value>>,
    /// 尋ねている最中のページ
    asked: HashSet<usize>,
}

impl Pages {
    pub fn new(size: usize) -> Self {
        Self { size: size.max(1), ..Self::default() }
    }

    pub fn row(&self, i: usize) -> Option<&Value> {
        self.got.get(&(i / self.size))?.get(i % self.size)
    }

    /// 読んである行のそれぞれに（計算列の値を書き直す）。
    pub fn each(&mut self, f: impl FnMut(&mut Value)) {
        self.got.values_mut().flatten().for_each(f);
    }

    pub fn first(&self) -> &[Value] {
        self.got.get(&0).map(Vec::as_slice).unwrap_or(&[])
    }

    /// 読んである行のうち、当たる行の番号。
    pub fn alike(&self, hit: impl Fn(&Value) -> bool) -> Vec<usize> {
        let rows = self.got.iter().flat_map(|(p, rows)| rows.iter().enumerate().map(move |(k, r)| (p * self.size + k, r)));
        rows.filter(|(_, r)| hit(r)).map(|(i, _)| i).collect()
    }

    /// 見えている行に要る、まだ読んでも尋ねてもいないページ。返したページは尋ねている最中にする。
    pub fn want(&mut self, rows: impl IntoIterator<Item = usize>) -> Vec<usize> {
        let pages: BTreeSet<usize> = rows.into_iter().filter(|i| *i < self.count).map(|i| i / self.size).collect();
        let new: Vec<usize> = pages.into_iter().filter(|p| !self.got.contains_key(p) && !self.asked.contains(p)).collect();
        self.asked.extend(&new);
        new
    }

    /// 届いたページを入れる。多くなったら、いちばん遠いページから捨てる（先頭のページは列の幅を決めるので残す）。
    pub fn put(&mut self, page: usize, rows: Vec<Value>) {
        self.asked.remove(&page);
        self.got.insert(page, rows);
        while self.got.len() > KEEP {
            let far = self.got.keys().copied().filter(|p| *p != 0 && *p != page).max_by_key(|p| p.abs_diff(page));
            let Some(far) = far else { break };
            self.got.remove(&far);
        }
    }

    /// 読めなかったページ（次に見えたときに尋ね直す）。
    pub fn fail(&mut self, page: usize) {
        self.asked.remove(&page);
    }

    pub fn loading(&self) -> bool {
        !self.asked.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cols(t: &str) -> Vec<String> {
        t.split(' ').map(str::to_string).collect()
    }

    #[test]
    fn list_columns_follow_the_saved_order() {
        let none = Layout::default();
        assert_eq!(none.visible(&cols("設備 ロット 重量"), "ロット"), cols("ロット 設備 重量"), "まだ並べていなければロット番号が先頭");
        let l = Layout(json!({"order": ["重量", "ロット", "無い列"], "hidden": ["設備", "ロット"]}));
        assert_eq!(l.visible(&cols("設備 ロット 重量 新しい列"), "ロット"), cols("重量 ロット 新しい列"));
    }

    #[test]
    fn list_width_keeps_numbers_whole() {
        let m: Measure = &|t, _, _| t.chars().count() as f32 * 10.;
        let l = Layout::default();
        let row = |i: usize| json!({"数": if i == 0 { 123456789012_i64 } else { 5 }, "字": if i == 0 { "一行に収まらないくらい長い長い説明の文" } else { "短い値" }, "札": if i == 0 { "ＣＲ２" } else { "L" }});
        let rows: Vec<Value> = (0..20).map(row).collect();
        assert_eq!(l.width("数", &rows, 10., m).0, 144., "数は途中で切らない");
        assert_eq!(l.width("字", &rows, 10., m).0, 54., "長い文は長い 1 割を「…」に任せる");
        assert_eq!(l.width("札", &rows, 10., m).0, 54., "短い値は、少なくても切らない");
        assert_eq!(Layout(json!({"widths": {"数": 55}})).width("数", &rows, 10., m), (55., true));
    }

    #[test]
    fn only_the_seen_columns_are_drawn() {
        let names = cols("あ い う え");
        let l = Layout(json!({"widths": {"あ": 100, "い": 100, "う": 100, "え": 100}}));
        let cs = l.cols(&names, "", &[], &[], 10., &|_, _, _| 0.);
        assert_eq!(seen_cols(&cs, 0., 150.), 0..2);
        assert_eq!(seen_cols(&cs, 100., 100.), 1..2, "ちょうど端の列は描かない");
        assert_eq!(seen_cols(&cs, 99., 102.), 0..3, "1px でも見える列は描く");
        assert_eq!(seen_cols(&cs, 300., 500.), 3..4);
        assert_eq!(seen_cols(&[], 0., 100.), 0..0);
    }

    #[test]
    fn cell_words_match_the_web() {
        let t = |v: Value| text(&json!({"a": v}), "a");
        assert_eq!((t(json!("要確認\r\n再検査\t済\n")), t(json!(" 元の 空白 "))), ("要確認 再検査 済".into(), " 元の 空白 ".into()));
        assert_eq!(t(json!(0.1 + 0.2)), "0.3", "小数の誤差を見せない");
        assert_eq!(t(json!(4963.914811584558)), "4963.91481158");
        assert_eq!(t(json!(-0.0)), "0");
        assert_eq!(t(json!(12345678901234567_i64)), "12345678901234568", "Web の画面と同じ値");
        assert_eq!((t(json!(1415.0)), t(json!("1e-05")), t(Value::Null)), ("1415".into(), "1e-05".into(), String::new()));
    }

    #[test]
    fn numerals() {
        for t in ["1", "-1,234.5", ".5", "1e-05", "+3E+2"] {
            assert!(numeral(t), "{t}");
        }
        for t in ["", "abc", "1.", "1e", "2026/05/01", "1,", "-"] {
            assert!(!numeral(t), "{t}");
        }
    }

    #[test]
    fn head_click_goes_round() {
        let a = click_sort(&[], "重量", false).unwrap();
        let b = click_sort(&a, "重量", false).unwrap();
        assert_eq!((a[0].desc, b[0].desc), (false, true));
        assert!(click_sort(&b, "重量", false).unwrap().is_empty(), "3 回目で元の順へ");
        let two = click_sort(&b, "板厚", true).unwrap();
        assert_eq!(two.len(), 2, "Shift は足す");
        assert_eq!(click_sort(&two, "重量", false).unwrap(), vec![Sort { column: "重量".into(), desc: false }], "ただ押すと、その列だけ");
        let four = click_sort(&click_sort(&two, "c", true).unwrap(), "d", true).unwrap();
        assert!(click_sort(&four, "e", true).is_err(), "上限は 4 つ");
    }

    #[test]
    fn fresh_words() {
        let src = |v: Value| fresh(&v, Some(100.)).1;
        assert_eq!(src(json!({"mirrored": true, "at": 1.0, "copiedAt": 100.0})), Mood::Plain);
        assert_eq!(src(json!({"mirrored": true, "at": 1.0, "copiedAt": 101.0})), Mood::New);
        assert_eq!(src(json!({"mirrored": false})), Mood::Warn);
        let (t, m) = fresh(&json!({"mirrored": true, "stale": true, "ageHours": 50.0}), None);
        assert!(t.ends_with("（2日前）") && m == Mood::Warn, "{t}");
        assert_eq!(fresh(&Value::Null, None).0, "元データ 確認中");
    }

    #[test]
    fn only_the_seen_pages_are_read() {
        let mut p = Pages::new(500);
        p.count = 100_000;
        assert_eq!(p.want(99_960..100_010), vec![199], "いちばん下へ飛んでも、間のページは読まない");
        assert!(p.loading() && p.want(99_960..100_000).is_empty(), "尋ねている最中のページは二度尋ねない");
        p.put(199, vec![json!({"a": 1}); 500]);
        assert!(p.row(99_999).is_some() && p.row(0).is_none() && !p.loading());
        assert_eq!(p.want(499..501), vec![0, 1], "境目をまたぐと 2 ページ");
        p.fail(1);
        assert_eq!(p.want(499..501), vec![1], "読めなかったページは尋ね直す");
    }

    #[test]
    fn far_pages_are_dropped_but_the_first_stays() {
        let mut p = Pages::new(10);
        p.count = 10_000;
        for i in 0..=KEEP + 5 {
            p.put(i, vec![json!({"i": i}); 10]);
        }
        assert_eq!(p.got.len(), KEEP);
        assert!(!p.first().is_empty(), "列の幅を決める先頭のページは残す");
        assert!(p.row(10).is_none() && p.row((KEEP + 5) * 10).is_some());
    }

    #[test]
    fn query_carries_search_and_sorts() {
        let s = [Sort { column: "a".into(), desc: true }];
        let back = |q: String| lotscope_core::shell::percent_decode(&q);
        assert_eq!(
            back(query("仕掛", "L1", "[1]", &[("sorts", sorts_json(&s).to_string())], 2, 500)),
            r#"table=仕掛&search=L1&filters=[1]&page=2&page_size=500&sorts=[{"column":"a","dir":"desc"}]"#
        );
        assert_eq!(query("", "", "", &[], 1, 500), "page=1&page_size=500");
        assert_eq!(sorts_of(&sorts_json(&s)), s);
    }
}

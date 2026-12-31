//! 一覧の「まとめる段」（今の画面の lotlist.js の arrange・arrangedEntries）: 段の覚え・送る並べ替え・まとまりから描く行を作る決まり。
//!
//! 今の画面は読んだページの中だけでまとまりを数える。ここでは、中身（lotscope_core::gather）が絞った行の全部から作った切れ目（runs）を
//! 受け取るので、件数も「n通り」も、一覧の全部の行で正しい。

use super::list::{sorts_json, Layout, Sort, MAX_SORTS};
use super::tabs::memo;
use serde_json::{json, Map, Value};
use std::collections::HashSet;

/// 覚え（表ごと）: 段と見せ方・畳んだまとまり。
pub const ARRANGE: &str = "tpa.lotlist.arrange.v1";
pub const SHUT: &str = "tpa.lotlist.collapsed.v1";

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Dir {
    Asc,
    Desc,
    /// ロット番号の、いちばん上の段だけ: 並べ替えの順（そのロットのいちばん上に来る行の順）
    First,
}

impl Dir {
    fn word(self) -> &'static str {
        match self {
            Self::Asc => "asc",
            Self::Desc => "desc",
            Self::First => "first",
        }
    }

    pub fn mark(self) -> &'static str {
        match self {
            Self::Asc => "▲",
            Self::Desc => "▼",
            Self::First => "≡",
        }
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Level {
    pub column: String,
    pub dir: Dir,
}

/// まとめの見せ方: 名・説明・見出し行を付けるか・同じ値の繰り返しを省くか。
pub const LOOKS: [(&str, &str, bool, bool); 4] = [
    ("並べるだけ", "値が同じ行を続けて並べ、まとまりの切れ目に線を引きます", false, false),
    ("見出し行", "まとまりごとに見出し（値・件数・共通の値）を付けます。押すと畳めます", true, false),
    ("繰り返しを省く", "まとめた列の同じ値を 1 つにし、縦につながった面で見せます", false, true),
    ("見出し＋省く", "見出し行で区切り、中の行のまとめた列は値を見せません", true, true),
];

/// この表の段と見せ方。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Arrange {
    pub levels: Vec<Level>,
    pub heads: bool,
    pub suppress: bool,
}

impl Default for Arrange {
    fn default() -> Self {
        Self { levels: Vec::new(), heads: true, suppress: false }
    }
}

impl Arrange {
    /// 覚えから。この表に無い列の段は出さない（names が空の間は、まだ分からないので残す）。
    pub fn of(ui_state: &Value, table: &str, names: &[String], lot: &str) -> Self {
        let v = &memo(ui_state, ARRANGE)[table];
        if !v.is_object() {
            // 以前の「ロット番号でまとめる」（一度も段を決めていない表だけ）
            let old = memo(ui_state, "tpa.lotlist.features.v1")["group"] == true && !lot.is_empty();
            let first = old.then(|| Level { column: lot.into(), dir: Dir::First });
            return Self { levels: first.into_iter().collect(), ..Self::default() };
        }
        let mut levels: Vec<Level> = Vec::new();
        for l in v["levels"].as_array().into_iter().flatten() {
            let Some(c) = l["column"].as_str().filter(|c| names.is_empty() || names.iter().any(|n| n == c)) else { continue };
            if levels.len() >= MAX_SORTS || levels.iter().any(|x| x.column == c) {
                continue;
            }
            let dir = match l["dir"].as_str() {
                Some("desc") => Dir::Desc,
                Some("first") if levels.is_empty() && (l["lot"] == true || c == lot) => Dir::First,
                _ => Dir::Asc,
            };
            levels.push(Level { column: c.into(), dir });
        }
        Self { levels, heads: v["heads"] != false, suppress: v["suppress"] == true }
    }

    /// 覚えの全体に、この表の分を書いた形。
    pub fn keep(&self, all: &Value, table: &str, lot: &str) -> Value {
        let mut m: Map<String, Value> = all.as_object().cloned().unwrap_or_default();
        let one = |l: &Level| json!({"column": l.column, "dir": l.dir.word(), "lot": l.column == lot});
        let levels: Vec<Value> = self.levels.iter().map(one).collect();
        m.insert(table.into(), json!({"levels": levels, "heads": self.heads, "suppress": self.suppress}));
        Value::Object(m)
    }

    pub fn on(&self) -> bool {
        !self.levels.is_empty()
    }

    pub fn has(&self, c: &str) -> bool {
        self.levels.iter().any(|l| l.column == c)
    }

    /// 段を足す（もう無理なら言葉を返す）。
    pub fn add(&mut self, c: &str) -> Result<(), String> {
        if self.levels.len() >= MAX_SORTS {
            return Err(format!("まとめる段は{MAX_SORTS}つまでです"));
        }
        if !self.has(c) {
            self.levels.push(Level { column: c.into(), dir: Dir::Asc });
        }
        Ok(())
    }

    pub fn remove(&mut self, c: &str) {
        self.levels.retain(|l| l.column != c);
        self.settle();
    }

    /// 向きを次へ: ▲ → ▼ →（いちばん上のロット番号だけ ≡ →）▲。
    pub fn turn(&mut self, c: &str, lot: &str) {
        let Some(i) = self.levels.iter().position(|l| l.column == c) else { return };
        let l = &mut self.levels[i];
        l.dir = match l.dir {
            Dir::Asc => Dir::Desc,
            Dir::Desc if i == 0 && c == lot => Dir::First,
            _ => Dir::Asc,
        };
    }

    /// 段 c を、at 番目の段の前へ（いちばん下は段の数）。
    pub fn shift(&mut self, c: &str, at: usize) {
        let Some(i) = self.levels.iter().position(|l| l.column == c) else { return };
        let l = self.levels.remove(i);
        let at = if at > i { at - 1 } else { at };
        self.levels.insert(at.min(self.levels.len()), l);
        self.settle();
    }

    /// ≡（並べ替えの順）は、いちばん上の段でだけ使える。
    fn settle(&mut self) {
        for l in self.levels.iter_mut().skip(1).filter(|l| l.dir == Dir::First) {
            l.dir = Dir::Asc;
        }
    }

    pub fn look(&self) -> Option<usize> {
        LOOKS.iter().position(|l| (l.2, l.3) == (self.heads, self.suppress))
    }

    /// 段の列を除いた、見出しで決めた並べ替え（まとまりの中の並び）と、送れる数。
    pub fn inner<'a>(&self, sorts: &'a [Sort]) -> (Vec<&'a Sort>, usize) {
        let own = self.levels.iter().filter(|l| l.dir != Dir::First).count();
        (sorts.iter().filter(|s| !self.has(&s.column)).collect(), MAX_SORTS - own)
    }

    /// 問い合わせに足す物: 並べ替え（段が先）・段の列・列の書式（行の値とまとまりを、見えている字で数えるため）。
    pub fn sent(&self, sorts: &[Sort], layout: &Layout) -> Vec<(&'static str, String)> {
        let key = |l: &Level| {
            let mut v = json!({"column": l.column, "dir": l.dir.word()});
            if let Some(k) = key_kind(layout.format(&l.column)) {
                v["key"] = k.into();
            }
            v
        };
        let mut all: Vec<Value> = self.levels.iter().filter(|l| l.dir != Dir::First).map(key).collect();
        let (inner, room) = self.inner(sorts);
        let inner: Vec<Sort> = inner.into_iter().take(room).cloned().collect();
        all.extend(sorts_json(&inner).as_array().cloned().unwrap_or_default());
        let mut out = Vec::new();
        if !all.is_empty() {
            out.push(("sorts", Value::Array(all).to_string()));
        }
        if self.on() {
            let levels: Vec<&str> = self.levels.iter().map(|l| l.column.as_str()).collect();
            out.push(("levels", json!(levels).to_string()));
            if layout.value()["formats"].is_object() {
                out.push(("formats", layout.value()["formats"].to_string()));
            }
        }
        out
    }
}

/// 値を丸めて見せる書式の、中身に頼む並べ替えの鍵（日付だけ・年月・年・小数の桁）。時刻まで見せる書式と書式なしは、元の値のまま。
fn key_kind(f: &Value) -> Option<String> {
    match f["kind"].as_str()? {
        "number" => {
            let d = &f["decimals"];
            let n = d.as_f64().or_else(|| d.as_str().filter(|t| !t.is_empty()).map(|t| t.parse().unwrap_or(0.)))?;
            Some(format!("round:{}", n.clamp(0., 10.)))
        }
        "datetime" => {
            let p = f["pattern"].as_str().filter(|p| !p.is_empty()).unwrap_or("yyyy/MM/dd");
            // '…' で囲んだ字は、そのまま出す字
            let t: String = p.split('\'').step_by(2).collect();
            let has = |cs: &[char]| t.contains(cs);
            let kind = match () {
                () if has(&['H', 'h', 'm', 's']) || t.contains("tt") => return None,
                () if has(&['d']) => "date",
                () if has(&['M']) => "month",
                () if has(&['y']) => "year",
                () => return None,
            };
            Some(kind.into())
        }
        _ => None,
    }
}

/// 畳んだまとまりの鍵（この表のぶん）。
pub fn shut(ui_state: &Value, table: &str) -> HashSet<String> {
    let v = &memo(ui_state, SHUT)[table];
    v.as_array().into_iter().flatten().filter_map(|k| k.as_str().map(str::to_string)).collect()
}

/// 覚えの全体に、この表の畳んだまとまりを書いた形（字の順にそろえる。空なら消す）。
pub fn keep_shut(all: &Value, table: &str, shut: &HashSet<String>) -> Value {
    let mut m: Map<String, Value> = all.as_object().cloned().unwrap_or_default();
    let mut list: Vec<&String> = shut.iter().collect();
    list.sort();
    if list.is_empty() {
        m.remove(table);
    } else {
        m.insert(table.into(), json!(list));
    }
    Value::Object(m)
}

/// いちばん深い段の値が同じ、続いた行。
#[derive(Clone, Debug, PartialEq)]
struct Run {
    from: usize,
    /// 段ごとの字
    texts: Vec<String>,
    /// 前のまとまりと初めて違う段
    differs: usize,
    /// 段ごとの、同じ値が続く終わり
    ends: Vec<usize>,
    /// いちばん上の段の、何番目のまとまりか
    band: usize,
}

/// 見出し行 1 つ（行 from から len 行。2 行以上のまとまりだけ）。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Group {
    pub depth: usize,
    pub from: usize,
    pub len: usize,
    pub text: String,
    #[serde(skip)]
    pub key: String,
    pub open: bool,
}

/// 描く 1 行（見出し行か、一覧の行 row）。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Entry {
    pub head: Option<usize>,
    pub row: usize,
    run: usize,
    /// 包んでいる見出しの数（字下げ）
    pub ind: usize,
    /// 包んでいる見出しの、いちばん下の行
    pub last: bool,
}

/// 行のセルの、まとめによる見え方。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub enum Deco {
    Plain,
    /// 上の行・包む見出しと同じ値なので、字を出さない面（段の深さ）
    Rep(usize),
    /// 面の始まり: 値を太く、続く行の数を横に（段の深さ・行の数）
    Top(usize, usize),
}

/// まとまりから作った、描く行の並び。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shape {
    runs: Vec<Run>,
    pub groups: Vec<Group>,
    entries: Vec<Entry>,
    arrange: Arrange,
    /// 一覧の行の数
    rows: usize,
    /// 作業でまとめた並び（段は無い）: 開いているまとまりの鍵
    works: Option<HashSet<String>>,
}

impl Shape {
    /// runs は中身の答え（[[行の数, 段ごとの字…]…]）、shut は畳んだまとまりの鍵。
    pub fn new(a: &Arrange, runs: &Value, lot: &str, shut: &HashSet<String>) -> Self {
        let mut s = Self { arrange: a.clone(), ..Self::default() };
        let n = a.levels.len();
        // 同じ値とみなす字（中身の gather と同じ: 空白を除く・ロット番号は大小も同じ・空のロット番号はどれとも違う）
        let same = |d: usize, t: &str| if a.levels[d].column == lot { t.trim().to_uppercase() } else { t.trim().to_string() };
        let mut keys: Vec<Vec<String>> = Vec::new();
        let mut from = 0;
        for r in runs.as_array().into_iter().flatten() {
            let len = r[0].as_u64().unwrap_or(0) as usize;
            let texts: Vec<String> = (1..=n).map(|i| r[i].as_str().unwrap_or("").to_string()).collect();
            let key: Vec<String> = texts.iter().enumerate().map(|(d, t)| same(d, t)).collect();
            let alone = |d: usize| a.levels[d].column == lot && key[d].is_empty();
            let differs = keys.last().map_or(0, |k: &Vec<String>| (0..n).find(|d| k[*d] != key[*d] || alone(*d)).unwrap_or(n));
            let band = s.runs.last().map_or(0, |r: &Run| r.band + usize::from(differs == 0));
            s.runs.push(Run { from, texts, differs, ends: vec![from + len; n], band });
            keys.push(key);
            from += len;
        }
        for i in (1..s.runs.len()).rev() {
            for d in 0..s.runs[i].differs {
                s.runs[i - 1].ends[d] = s.runs[i].ends[d];
            }
        }
        if a.heads {
            for (r, k) in s.runs.iter().zip(&keys) {
                for d in r.differs..n {
                    let len = r.ends[d] - r.from;
                    if len < 2 {
                        break;
                    }
                    let key = format!("{d}:{}", k[..=d].join("\u{1f}"));
                    s.groups.push(Group { depth: d, from: r.from, len, text: r.texts[d].clone(), open: !shut.contains(&key), key });
                }
            }
        }
        s.rows = from;
        s.lay();
        s
    }

    /// 作業でまとめた並び: 作業開始が同じ行（分割したロット）は先頭の 1 行だけにし、開いた作業だけ全部の行を出す。
    /// runs は中身の答え（[[行の数, 作業の鍵]…]。鍵の無い行は 1 行ずつ）。
    pub fn works(runs: &Value, open: &HashSet<String>) -> Self {
        let mut s = Self { works: Some(open.clone()), ..Self::default() };
        for (band, r) in runs.as_array().into_iter().flatten().enumerate() {
            let len = r[0].as_u64().unwrap_or(0) as usize;
            let texts = vec![r[1].as_str().unwrap_or("").to_string()];
            s.runs.push(Run { from: s.rows, texts, differs: 0, ends: vec![s.rows + len], band });
            s.rows += len;
        }
        s.lay();
        s
    }

    /// 作業の先頭の行の、ほかの行の数と、開いているか（分割の無い作業・段でまとめた並びでは None）。
    pub fn split(&self, e: &Entry) -> Option<(usize, bool)> {
        let (open, r) = (self.works.as_ref()?, self.runs.get(e.run)?);
        let more = r.ends[0] - r.from - 1;
        (e.row == r.from && more > 0).then(|| (more, open.contains(&r.texts[0])))
    }

    /// 行 row の作業の鍵。
    pub fn work_key(&self, row: usize) -> Option<&str> {
        self.works.as_ref()?;
        self.runs[..self.runs.partition_point(|r| r.from <= row)].last().map(|r| r.texts[0].as_str())
    }

    /// 開いた作業の行か（2 行目から）。
    pub fn sub(&self, e: &Entry) -> bool {
        self.works.is_some() && self.runs.get(e.run).is_some_and(|r| e.row > r.from)
    }

    /// 分割したロットのある並びか（＋n の札の幅を取る）。
    pub fn has_split(&self) -> bool {
        self.works.is_some() && self.runs.iter().any(|r| r.ends[0] - r.from > 1)
    }

    /// 開いているまとまりの行を並べ直す。
    fn lay(&mut self) {
        self.entries.clear();
        if let Some(open) = &self.works {
            for (k, r) in self.runs.iter().enumerate() {
                let end = if open.contains(&r.texts[0]) { r.ends[0] } else { r.from + 1 };
                self.entries.extend((r.from..end).map(|row| Entry { head: None, row, run: k, ind: 0, last: row + 1 == r.ends[0] }));
            }
            return;
        }
        // 包んでいる見出しの終わりの行・次の見出し・畳んで隠している終わりの行
        let (mut over, mut g, mut hide): (Vec<usize>, usize, usize) = (Vec::new(), 0, 0);
        for (k, r) in self.runs.iter().enumerate() {
            over.retain(|e| *e > r.from);
            while let Some(h) = self.groups.get(g).filter(|h| h.from == r.from) {
                if r.from >= hide {
                    self.entries.push(Entry { head: Some(g), row: r.from, run: k, ind: h.depth, last: false });
                    over.push(h.from + h.len);
                    if !h.open {
                        hide = h.from + h.len;
                    }
                }
                g += 1;
            }
            if r.from >= hide {
                let end = self.runs.get(k + 1).map_or(self.rows, |r| r.from);
                let (ind, stop) = (over.len(), over.last().copied());
                self.entries.extend((r.from..end).map(|row| Entry { head: None, row, run: k, ind, last: stop == Some(row + 1) }));
            }
        }
    }

    /// まとまり g を開く・畳む。変わった鍵を shut に入れる・外す。
    pub fn toggle(&mut self, g: usize, shut: &mut HashSet<String>) {
        let Some(h) = self.groups.get_mut(g) else { return };
        h.open = !h.open;
        if h.open {
            shut.remove(&h.key);
        } else {
            shut.insert(h.key.clone());
        }
        self.lay();
    }

    /// 全部のまとまりを開く・畳む。
    pub fn all(&mut self, open: bool, shut: &mut HashSet<String>) {
        for h in &mut self.groups {
            h.open = open;
            if open {
                shut.remove(&h.key);
            } else {
                shut.insert(h.key.clone());
            }
        }
        self.lay();
    }

    /// 見せ方（見出し行・省く）だけを替えた形かを、作り直す前に確かめる。
    pub fn made_for(&self, a: &Arrange) -> bool {
        self.arrange == *a
    }

    pub fn on(&self) -> bool {
        self.works.is_some() || self.arrange.on()
    }

    /// 描く行の数（まとめていなければ、一覧の行の数）。
    pub fn count(&self, rows: usize) -> usize {
        if self.on() {
            self.entries.len()
        } else {
            rows
        }
    }

    pub fn entry(&self, i: usize) -> Entry {
        if self.on() {
            self.entries.get(i).copied().unwrap_or_default()
        } else {
            Entry { row: i, ..Entry::default() }
        }
    }

    /// いちばん上の段の、まとまりの数。
    pub fn bands(&self) -> usize {
        self.runs.last().map_or(0, |r| r.band + 1)
    }

    /// 段 d の、いちばん長い字と、いちばん多く続く行の数（列の幅を決める）。
    pub fn widest(&self, d: usize) -> Option<(&str, usize)> {
        let long = self.runs.iter().max_by_key(|r| r.texts[d].chars().count())?;
        Some((&long.texts[d], self.runs.iter().map(|r| r.ends[d] - r.from).max()?))
    }

    /// 一覧の行 row を見せている所（まとまりの頭の行は、それを包む見出しから。畳んでいれば、その見出し）。
    pub fn place(&self, row: usize) -> usize {
        if self.on() {
            let i = self.entries.partition_point(|e| e.row < row);
            if self.entries.get(i).is_some_and(|e| e.row == row) {
                i
            } else {
                i.saturating_sub(1)
            }
        } else {
            row
        }
    }
    /// 行のセル（列 c）の、まとめによる見え方。
    pub fn deco(&self, e: &Entry, c: &str) -> Deco {
        let (Some(d), true) = (self.arrange.levels.iter().position(|l| l.column == c), self.arrange.suppress) else { return Deco::Plain };
        let Some(r) = self.runs.get(e.run) else { return Deco::Plain };
        if d < e.ind || e.head.is_none() && (e.row > r.from || d < r.differs) {
            Deco::Rep(d)
        } else if self.arrange.heads {
            Deco::Plain
        } else {
            Deco::Top(d, r.ends[d] - e.row)
        }
    }

    /// 行 e を含む、深さ d のまとまりの行の数。
    pub fn block(&self, e: &Entry, d: usize) -> usize {
        let from = self.runs[..=e.run].iter().rfind(|r| r.differs <= d).map_or(0, |r| r.from);
        self.runs[e.run].ends[d] - from
    }

    /// 見出し行を付けないときの、まとまりの切れ目の線（初めて違う段の深さ）。
    pub fn cut(&self, e: &Entry) -> Option<usize> {
        let r = self.runs.get(e.run)?;
        (self.works.is_none() && !self.arrange.heads && e.row > 0 && e.row == r.from).then_some(r.differs)
    }

    /// 描く行 i の交互の地（段でまとめているときは、いちばん上の段のまとまりごと）。
    pub fn alt(&self, i: usize, e: &Entry) -> bool {
        if !self.arrange.on() {
            return i % 2 == 1;
        }
        self.runs.get(e.run).is_some_and(|r| r.band % 2 == 1)
    }

    /// 描く行 i を包む見出し（浅い順。i が見出しなら、それより浅い物）。
    pub fn over(&self, i: usize) -> Vec<usize> {
        let e = self.entry(i);
        let end = e.head.unwrap_or_else(|| self.groups.partition_point(|g| g.from <= e.row));
        let mut out = Vec::new();
        for d in (0..e.ind).rev() {
            out.extend(self.groups[..end].iter().rposition(|g| g.depth == d && g.from + g.len > e.row));
        }
        out.reverse();
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(k: &str, v: Value) -> Value {
        json!({"keys": {k: v.to_string()}})
    }

    fn names(t: &str) -> Vec<String> {
        t.split(' ').map(str::to_string).collect()
    }

    fn by(cs: &[(&str, Dir)]) -> Arrange {
        Arrange { levels: cs.iter().map(|(c, dir)| Level { column: c.to_string(), dir: *dir }).collect(), ..Arrange::default() }
    }

    #[test]
    fn levels_are_read_kept_and_sent() {
        let v = json!({"t": {"levels": [{"column": "設備", "dir": "desc"}, {"column": "無い"}, {"column": "ロット", "dir": "first", "lot": true}], "suppress": true}, "他": 1});
        let st = state(ARRANGE, v.clone());
        let mut a = Arrange::of(&st, "t", &names("設備 ロット 日"), "ロット");
        assert_eq!(a, Arrange { suppress: true, ..by(&[("設備", Dir::Desc), ("ロット", Dir::Asc)]) }, "≡ は、いちばん上の段でだけ");
        assert_eq!(a.keep(&v, "t", "ロット")["t"]["levels"][1], json!({"column": "ロット", "dir": "asc", "lot": true}));
        assert_eq!(a.keep(&v, "t", "ロット")["他"], 1);
        // 段が並べ替えの先頭・段の列は見出しの並べ替えから除く・合わせて 4 つまで
        let sorts: Vec<Sort> = ["設備", "日", "a", "b"].map(|c| Sort { column: c.into(), desc: false }).into();
        let l = Layout::from_value(json!({"formats": {"設備": {"kind": "datetime", "pattern": "yyyy'd'/MM"}}}));
        let sent = a.sent(&sorts, &l);
        let order: Value = serde_json::from_str(&sent[0].1).unwrap();
        assert_eq!(order[0], json!({"column": "設備", "dir": "desc", "key": "month"}));
        assert_eq!(
            order.as_array().unwrap().iter().map(|x| x["column"].as_str().unwrap()).collect::<Vec<_>>(),
            ["設備", "ロット", "日", "a"]
        );
        assert_eq!((sent[1].clone(), sent[2].0), (("levels", "[\"設備\",\"ロット\"]".into()), "formats"));
        assert_eq!(a.inner(&sorts).1, 2);
        // 向き・順・足す・外す
        a.turn("設備", "ロット");
        a.shift("ロット", 0);
        a.turn("ロット", "ロット");
        a.turn("ロット", "ロット");
        assert_eq!(a.levels, by(&[("ロット", Dir::First), ("設備", Dir::Asc)]).levels);
        assert_eq!(a.sent(&[], &Layout::default())[0].1, "[{\"column\":\"設備\",\"dir\":\"asc\"}]", "≡ の段は並べ替えに入れない");
        a.shift("ロット", 2);
        assert_eq!(a.levels, by(&[("設備", Dir::Asc), ("ロット", Dir::Asc)]).levels, "下の段へ動かすと ≡ をやめる");
        assert!(a.add("x").is_ok() && a.add("y").is_ok() && a.add("z").is_err());
        a.remove("設備");
        assert_eq!(a.levels.len(), 3);
        // 以前の「ロット番号でまとめる」は、一度も段を決めていない表だけ
        let old = |v: Value| json!({"keys": {"tpa.lotlist.features.v1": "{\"group\":true}", ARRANGE: v.to_string()}});
        assert_eq!(Arrange::of(&old(json!({})), "t", &[], "ロット"), by(&[("ロット", Dir::First)]));
        assert!(!Arrange::of(&old(json!({"t": {"levels": []}})), "t", &[], "ロット").on());
    }

    #[test]
    fn rounded_values_are_sorted_as_shown() {
        let k = |f: Value| key_kind(&f).unwrap_or_default();
        let d = |p: &str| k(json!({"kind": "datetime", "pattern": p}));
        assert_eq!(
            [d("yyyy/MM/dd"), d(""), d("MM/dd HH:mm"), d("yyyy年M月"), d("yyyy"), d("'d'")],
            ["date", "date", "", "month", "year", ""]
        );
        let n = |v: Value| k(json!({"kind": "number", "decimals": v}));
        assert_eq!(
            [n(json!("1")), n(json!(2)), n(json!("")), k(json!({"kind": "text"})), k(Value::Null)],
            ["round:1", "round:2", "", "", ""]
        );
    }

    /// 描く行を短い字で（見出しは 深さ:字×行の数、行は番号）。
    fn words(s: &Shape, rows: usize) -> String {
        let one = |i: usize| {
            let e = s.entry(i);
            match e.head {
                Some(g) => format!("{}:{}x{}", s.groups[g].depth, s.groups[g].text, s.groups[g].len),
                None => format!("{}{}", e.row, if e.last { "." } else { "" }),
            }
        };
        (0..s.count(rows)).map(one).collect::<Vec<_>>().join(" ")
    }

    /// 作業でまとめた並び: 分割したロットは先頭の 1 行だけ。開くと、その作業の行が続く。
    #[test]
    fn works_fold_their_split_lots() {
        let runs = json!([[1, "a"], [3, "b"], [1, null], [2, "c"]]);
        let mut open = HashSet::new();
        let s = Shape::works(&runs, &open);
        assert!(s.on() && s.has_split());
        assert_eq!((words(&s, 7).as_str(), s.bands()), ("0. 1 4. 5", 4));
        assert_eq!((s.split(&s.entry(0)), s.split(&s.entry(1)), s.split(&s.entry(3))), (None, Some((2, false)), Some((1, false))));
        assert_eq!((s.work_key(3), s.alt(1, &s.entry(1)), s.cut(&s.entry(1))), (Some("b"), true, None));
        open.insert("b".into());
        let s = Shape::works(&runs, &open);
        assert_eq!(words(&s, 7), "0. 1 2 3. 4. 5");
        assert_eq!(
            (s.split(&s.entry(1)), s.sub(&s.entry(1)), s.sub(&s.entry(3)), s.sub(&s.entry(4))),
            (Some((2, true)), false, true, false)
        );
        // 分割の無い並びと、まとめない並び
        assert!(!Shape::works(&json!([[1, "a"]]), &open).has_split());
        assert!(!Shape::new(&Arrange::default(), &Value::Null, "", &open).on());
    }

    #[test]
    fn heads_wrap_runs_of_two_or_more() {
        let a = by(&[("設備", Dir::Asc), ("ロット", Dir::Asc)]);
        let runs = json!([[2, "A", "L1"], [1, "A", "L2"], [1, "B", "l2"], [2, "C", ""], [2, "C", " L3"]]);
        let mut shut = HashSet::new();
        let mut s = Shape::new(&a, &runs, "ロット", &shut);
        assert_eq!(words(&s, 8), "0:Ax3 1:L1x2 0 1. 2. 3 0:Cx4 1:x2 4 5. 1: L3x2 6 7.");
        assert_eq!((s.over(3), s.over(1), s.over(4), s.over(5)), (vec![0, 1], vec![0], vec![0], vec![]));
        assert_eq!((s.alt(0, &s.entry(0)), s.alt(5, &s.entry(5)), s.alt(6, &s.entry(6))), (false, true, false));
        s.toggle(0, &mut shut);
        assert_eq!((words(&s, 8), s.place(2), s.place(4)), ("0:Ax3 3 0:Cx4 1:x2 4 5. 1: L3x2 6 7.".into(), 0, 2));
        assert_eq!(Shape::new(&a, &runs, "ロット", &shut), s, "読み直しても畳んだまま");
        assert_eq!(super::shut(&state(SHUT, keep_shut(&Value::Null, "t", &shut)), "t"), shut);
        s.all(false, &mut shut);
        assert_eq!((words(&s, 8), shut.len()), ("0:Ax3 3 0:Cx4".into(), 5));
        s.all(true, &mut shut);
        assert_eq!((s.count(8), keep_shut(&json!({"t": [1]}), "t", &shut)), (13, json!({})));
        // まとめていなければ、一覧の行のまま
        assert_eq!((Shape::default().count(9), Shape::default().entry(7).row, Shape::default().place(7)), (9, 7, 7));
    }

    #[test]
    fn repeats_become_one_block() {
        let runs = json!([[2, "A", "1"], [1, "A", "2"], [1, "B", "2"]]);
        let mut a = Arrange { heads: false, suppress: true, ..by(&[("x", Dir::Asc), ("y", Dir::Asc)]) };
        let s = Shape::new(&a, &runs, "", &HashSet::new());
        let all = |s: &Shape, c: &str| (0..s.count(4)).map(|i| s.deco(&s.entry(i), c)).collect::<Vec<_>>();
        assert_eq!(all(&s, "x"), [Deco::Top(0, 3), Deco::Rep(0), Deco::Rep(0), Deco::Top(0, 1)]);
        assert_eq!(all(&s, "y"), [Deco::Top(1, 2), Deco::Rep(1), Deco::Top(1, 1), Deco::Top(1, 1)]);
        assert_eq!(all(&s, "z"), vec![Deco::Plain; 4]);
        assert_eq!((0..4).map(|i| s.cut(&s.entry(i))).collect::<Vec<_>>(), [None, None, Some(1), Some(0)]);
        // 途中の行からも、まとまり全部の行の数が分かる（送った先の頭に出す）
        let whole = |i: usize| [0, 1].map(|d| s.block(&s.entry(i), d));
        assert_eq!([0, 1, 2, 3].map(whole), [[3, 2], [3, 2], [3, 1], [1, 1]]);
        // 見出し行もあるとき: 包む見出しの値だけを省く
        a.heads = true;
        let s = Shape::new(&a, &runs, "", &HashSet::new());
        assert_eq!(all(&s, "x"), [Deco::Plain, Deco::Rep(0), Deco::Rep(0), Deco::Rep(0), Deco::Rep(0), Deco::Plain]);
        assert_eq!(all(&s, "y"), [Deco::Plain, Deco::Plain, Deco::Rep(1), Deco::Rep(1), Deco::Plain, Deco::Plain]);
        assert_eq!(s.cut(&s.entry(5)), None);
        assert_eq!((a.look(), LOOKS[3].0), (Some(3), "見出し＋省く"));
    }
}

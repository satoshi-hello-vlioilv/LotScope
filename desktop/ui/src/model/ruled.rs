//! 読み替えルールを直す所（表示列の窓の中で開く）。直した内容は、覚えの形（model::rules）のまま持つ。

use lotscope_core::formula::check;
use serde_json::{json, Value};

use super::fmt::num;
use super::list::{self, Layout};
use super::made::Made;
use super::rules::{self, Hit, Path, Rule, DEEP, OPS};

/// ルールの名前の字数。
const NAME: usize = 60;
/// 試した結果に並べる行の数。
const TRIES: usize = 12;

/// 打つ欄: 行の出す値・条件の左辺（式）・右辺・範囲の終わり。
#[derive(Clone, Debug, PartialEq)]
pub enum Field {
    Name,
    Out(usize),
    Side(Path, &'static str),
}

impl Field {
    pub fn key(&self) -> String {
        match self {
            Self::Name => "lr-name".into(),
            Self::Out(i) => format!("lr-text={i}"),
            Self::Side(p, s) => format!("lr-{s}={}", path_key(p)),
        }
    }
}

pub fn path_key(p: &[usize]) -> String {
    p.iter().map(usize::to_string).collect::<Vec<_>>().join(".")
}

/// 直しているルールへの操作。
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Side(Path, &'static str, Value),
    Op(Path, &'static str),
    /// かつ ⇄ または
    Join(Path),
    /// 条件を足す（または なら true）
    Add(Path, bool),
    Paren(Path),
    Wrap(Path),
    Unwrap(Path),
    Remove(Path),
    Row,
    Else,
    RowDrop(usize),
    RowMove(usize, bool),
    Color(usize, &'static str),
    Shown(bool),
}

/// 窓の下で聞いていること。
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum Ask {
    Leave,
    Delete,
}

pub struct Editor {
    /// 新しいルールなら打つ名前・覚えてあるルールならその名前
    pub name: String,
    pub saved: bool,
    /// 開いた列
    pub col: String,
    /// 読み替えではなく、この列の値そのものをルールで作る（元の値が無い）
    pub makes: bool,
    pub shown: bool,
    pub rows: Vec<Value>,
    pub ask: Option<Ask>,
    /// 保存を断った訳と、直す欄
    pub why: String,
    pub bad: Option<Field>,
    /// 中身が替わった: 次に描くときに試し直す
    pub stale: bool,
    was: (String, bool, Vec<Value>),
    tried: Tried,
}

/// 読んだ行で試した答え。
#[derive(Clone, Debug, Default)]
struct Tried {
    /// 行ごとの、最初に当たった件数
    hits: Vec<usize>,
    all: usize,
    list: Vec<Try>,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Try {
    /// 条件が見た値（元の値の無い列は、ロット番号）
    pub from: String,
    pub to: String,
    pub color: &'static str,
    /// 当たった行（1 から）
    pub row: Option<usize>,
    /// 当たっても、字も色も替わらない
    pub kept: bool,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct RowVm {
    pub read: String,
    pub text: String,
    pub color: String,
    /// 当たった件数の言葉と、ここへは来ない・当たらない
    pub stat: String,
    pub dead: bool,
    /// どれにも当てはまらないとき
    pub other: bool,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Vm {
    pub title: String,
    /// 使っている列（新しいルールは、名前の使いみち）
    pub usage: String,
    pub used: usize,
    pub shown: bool,
    pub rows: Vec<RowVm>,
    pub tries: Vec<Try>,
    /// 試した行の数と、そのうち条件に当てはまった数
    pub base: String,
    pub sum: String,
    /// 保存していない変更がある
    pub dirty: bool,
    pub ask: Option<Ask>,
    pub why: String,
}

fn conds(r: &Value) -> &[Value] {
    r["conditions"].as_array().map_or(&[], Vec::as_slice)
}

/// 名前を付けて覚えてあるルールの名（名前の順）。
pub fn names(book: &Value) -> Vec<String> {
    let mut n: Vec<String> = book.as_object().into_iter().flatten().map(|(k, _)| k.clone()).collect();
    n.sort();
    n
}

/// 条件の辺の選び（鍵・字・替えた後の中身）。
pub fn sides(left: bool, makes: bool, own: &str, cols: &[(String, String)]) -> Vec<(String, String, Value)> {
    let me = (left && !makes).then(|| ("self".to_string(), format!("この列（{own}）"), json!({"kind": "self"})));
    let typed = (!left).then(|| ("value".to_string(), super::fcalc::TYPED.to_string(), json!({"kind": "value", "value": ""})));
    let col = |(c, name): &(String, String)| (format!("c:{c}"), name.clone(), json!({"kind": "column", "column": c}));
    let fx = [("calc".to_string(), "式を書く…".to_string(), json!({"kind": "calc", "expr": ""}))];
    me.into_iter().chain(typed).chain(cols.iter().map(col)).chain(fx).collect()
}

/// 辺のいまの選びの鍵。
pub fn side_key(s: &Value) -> String {
    match s["kind"].as_str() {
        Some("column") => format!("c:{}", s["column"].as_str().unwrap_or("")),
        Some(k) => k.into(),
        None => String::new(),
    }
}

impl Editor {
    /// 名前が空なら新しいルール。
    pub fn open(book: &Value, name: &str, col: &str, makes: bool, cols: &[(String, String)]) -> Self {
        let body = &book[name];
        let saved = !name.is_empty() && body["rows"].is_array();
        let mut e = Self {
            name: name.into(),
            saved,
            col: col.into(),
            makes,
            shown: body["self"] == "shown",
            rows: body["rows"].as_array().cloned().unwrap_or_default(),
            ask: None,
            why: String::new(),
            bad: None,
            stale: true,
            was: Default::default(),
            tried: Tried::default(),
        };
        if e.rows.is_empty() {
            e.rows.push(e.blank_row(cols));
        }
        e.was = e.now();
        e
    }

    fn now(&self) -> (String, bool, Vec<Value>) {
        (self.name.clone(), self.shown, self.rows.clone())
    }

    pub fn dirty(&self) -> bool {
        self.now() != self.was
    }

    pub fn body(&self) -> Value {
        json!({"rows": self.rows, "self": if self.shown { "shown" } else { "raw" }})
    }

    /// 新しい条件の左辺（作る列には元の値が無いので、先頭の列）。
    fn left(&self, cols: &[(String, String)]) -> Value {
        match cols.first().filter(|_| self.makes) {
            Some(c) => json!({"kind": "column", "column": c.0}),
            None => json!({"kind": "self"}),
        }
    }

    fn blank_row(&self, cols: &[(String, String)]) -> Value {
        json!({"conditions": [rules::blank("and", &self.left(cols))], "text": "", "color": ""})
    }

    /// 保存できない訳と、直す欄。
    pub fn refuse(&self, book: &Value) -> Option<(String, Option<Field>)> {
        let name = self.name.trim();
        let bad = |t: &str| check(t).err().map(|e| e.message());
        for (f, v) in self.fields() {
            let (i, why) = match &f {
                Field::Out(i) => (*i, v.strip_prefix('=').and_then(bad)),
                Field::Side(p, s) if self.side(p, s)["kind"] == "calc" => (p[0], bad(&v)),
                _ => continue,
            };
            if let Some(why) = why {
                return Some((format!("{} 行目の式に誤りがあります: {why}", i + 1), Some(f)));
            }
        }
        let named = Some(Field::Name);
        match () {
            _ if name.is_empty() => Some(("ルールの名前を入れてください（例: 合否、管理区分）".into(), named)),
            _ if !self.saved && !book[name].is_null() => Some((format!("「{name}」はもうあります。別の名前にしてください"), named)),
            _ if self.rows.is_empty() => Some(("行がありません。「＋ 行を足す」から作ってください".into(), None)),
            _ => None,
        }
    }

    /// 条件の辺。
    pub fn side(&self, p: &[usize], side: &str) -> Value {
        rules::item(&mut self.rows.clone(), p).map_or(Value::Null, |c| c[side].clone())
    }

    /// 打つ欄と、いまの字（上から描く順）。
    pub fn fields(&self) -> Vec<(Field, String)> {
        fn walk(items: &[Value], p: &Path, out: &mut Vec<(Field, String)>) {
            for (i, it) in items.iter().enumerate() {
                let p: Path = p.iter().copied().chain([i]).collect();
                if let Some(x) = it["items"].as_array() {
                    walk(x, &p, out);
                    continue;
                }
                for s in ["left", "right", "right2"] {
                    let k = match it[s]["kind"].as_str() {
                        Some("value") => "value",
                        Some("calc") => "expr",
                        _ => continue,
                    };
                    let v = &it[s][k];
                    out.push((Field::Side(p.clone(), s), v.as_str().map_or_else(|| super::drill::cell_text(v), str::to_string)));
                }
            }
        }
        let mut out = vec![(Field::Name, self.name.clone())];
        for (i, r) in self.rows.iter().enumerate() {
            walk(conds(r), &vec![i], &mut out);
            out.push((Field::Out(i), r["text"].as_str().unwrap_or("").to_string()));
        }
        out
    }

    fn told_off(&mut self) {
        self.why.clear();
        self.bad = None;
    }

    /// 打った字を入れる。
    pub fn typed(&mut self, f: &Field, v: &str) {
        self.stale |= *f != Field::Name;
        self.told_off();
        match f {
            Field::Name => self.name = v.chars().take(NAME).collect(),
            Field::Out(i) => {
                if let Some(r) = self.rows.get_mut(*i) {
                    r["text"] = v.into();
                }
            }
            Field::Side(p, s) => {
                if let Some(c) = rules::item(&mut self.rows, p) {
                    let k = if c[*s]["kind"] == "calc" { "expr" } else { "value" };
                    c[*s][k] = v.into();
                }
            }
        }
    }

    pub fn act(&mut self, a: &Act, cols: &[(String, String)]) {
        self.stale = true;
        self.told_off();
        let left = self.left(cols);
        let rows = &mut self.rows;
        match a {
            Act::Side(p, s, to) => {
                if let Some(c) = rules::item(rows, p) {
                    rules::set_side(c, s, to.clone());
                }
            }
            Act::Op(p, op) => {
                if let Some(c) = rules::item(rows, p) {
                    rules::set_op(c, op);
                }
            }
            Act::Join(p) => {
                if let Some(c) = rules::item(rows, p) {
                    c["join"] = if c["join"] == "or" { "and" } else { "or" }.into();
                }
            }
            Act::Add(p, or) => rules::add(rows, p, rules::blank(if *or { "or" } else { "and" }, &left)),
            Act::Paren(p) => rules::add(rows, p, json!({"join": "and", "items": [rules::blank("and", &left)]})),
            Act::Wrap(p) => rules::wrap(rows, p),
            Act::Unwrap(p) => rules::unwrap(rows, p),
            Act::Remove(p) => rules::remove(rows, p),
            Act::Row => {
                // 「どれにも当てはまらないとき」の下では使われないので、その上へ
                let at = rows.iter().position(|r| conds(r).is_empty()).unwrap_or(rows.len());
                let new = self.blank_row(cols);
                self.rows.insert(at, new);
            }
            Act::Else => rows.push(json!({"conditions": [], "text": "", "color": ""})),
            Act::RowDrop(i) => {
                if *i < rows.len() {
                    rows.remove(*i);
                }
            }
            Act::RowMove(i, up) => {
                let to = if *up { i.checked_sub(1) } else { Some(i + 1) };
                if let Some(to) = to.filter(|t| *t < rows.len()) {
                    rows.swap(*i, to);
                }
            }
            Act::Color(i, c) => {
                if let Some(r) = rows.get_mut(*i) {
                    r["color"] = (*c).into();
                }
            }
            Act::Shown(on) => self.shown = *on,
        }
    }

    /// 「どれにも当てはまらないとき」の行があるか（1 つだけ）。
    pub fn has_else(&self) -> bool {
        self.rows.iter().any(|r| conds(r).is_empty())
    }

    /// 中へかっこを足せる深さか（p は足す先の並び）。
    pub fn deeper(p: &[usize]) -> bool {
        p.len() <= DEEP
    }

    /// 読んだ行で試し直す。
    pub fn retried(mut self, made: &Made, l: &Layout, lot: &str, rows: &[Value]) -> Self {
        self.retry(made, l, lot, rows);
        self
    }

    pub fn retry(&mut self, made: &Made, l: &Layout, lot: &str, rows: &[Value]) {
        let rule = Rule::new(&self.body());
        let mut t = Tried { hits: vec![0; self.rows.len()], all: rows.len(), list: Vec::new() };
        for (n, r) in rows.iter().enumerate() {
            let hit = made.hit(l, &self.col, &rule, self.makes, r);
            if let Some(h) = &hit {
                t.hits[h.row] += 1;
            }
            if n >= TRIES {
                continue;
            }
            let own = if self.makes { String::new() } else { l.formatted_text(r, &self.col) };
            let from = match (self.makes, self.shown) {
                (true, _) => list::text(r, lot),
                (_, true) => own.clone(),
                _ => list::text(r, &self.col),
            };
            let Hit { row, text, color } = hit.clone().unwrap_or_default();
            let kept = hit.is_some() && text.is_empty() && color.is_empty();
            let to = if text.is_empty() { own } else { text };
            t.list.push(Try { from, to, color, row: hit.map(|_| row + 1), kept });
        }
        self.tried = t;
    }

    pub fn view(&self, l: &Layout, used: &[String]) -> Vm {
        let own = l.label(&self.col);
        // 手を付けていない新しいルールは、まだ数を言わない（空欄の条件に当たった数が出てしまう）
        let begun = self.saved || self.dirty();
        let row = |(i, r): (usize, &Value)| {
            let (n, other, dead) = (self.tried.hits.get(i).copied().unwrap_or(0), conds(r).is_empty(), rules::dead(&self.rows, i));
            let stat = match () {
                _ if dead => "上に「どれにも当てはまらないとき」があるので、ここへは来ません".into(),
                _ if self.tried.all == 0 || !begun => String::new(),
                _ => format!("{} 件", num(n as f64)),
            };
            RowVm {
                read: if other {
                    "どれにも当てはまらないとき".into()
                } else {
                    rules::read(conds(r), &|c| l.label(c).to_string(), own)
                },
                text: r["text"].as_str().unwrap_or("").into(),
                color: r["color"].as_str().unwrap_or("").into(),
                stat,
                dead,
                other,
            }
        };
        // 条件に当てはまった数（「どれにも当てはまらないとき」は、当てはまらなかった分）
        let hit: usize = self.tried.hits.iter().zip(&self.rows).filter(|x| !conds(x.1).is_empty()).map(|x| x.0).sum();
        let few = used.iter().take(4).cloned().collect::<Vec<_>>().join("、");
        let usage = match used.len() {
            _ if !self.saved => "名前を付けておくと、ほかの列でも使えます".into(),
            0 => "まだどの列でも使っていません".into(),
            n if n > 4 => format!("{few} ほか {} 件", n - 4),
            _ => few,
        };
        Vm {
            title: if self.saved { format!("ルール「{}」", self.name) } else { "新しいルール".into() },
            usage,
            shown: self.shown,
            rows: self.rows.iter().enumerate().map(row).collect(),
            tries: self.tried.list.clone(),
            base: format!("読み込んだ {} 行で試しました", num(self.tried.all as f64)),
            sum: if begun {
                format!("条件に当てはまる {} 行・それ以外 {} 行", num(hit as f64), num(self.tried.all.saturating_sub(hit) as f64))
            } else {
                "条件を入れると、当てはまる行の数が出ます".into()
            },
            used: used.len(),
            dirty: self.dirty(),
            ask: self.ask,
            why: self.why.clone(),
        }
    }
}

/// 比べ方の選び（式が真かだけを見るのは、左辺が式のとき）。
pub fn ops(calc: bool) -> impl Iterator<Item = (&'static str, &'static str)> {
    OPS.iter().filter(move |o| calc || o.0 != "formula").map(|o| (o.0, o.1))
}

/* ---- 列に付ける ---- */

impl Layout {
    fn marked(&self, k: &str, c: &str, name: &str) -> Self {
        let mut m = self.value()[k].as_object().cloned().unwrap_or_default();
        if name.is_empty() {
            m.remove(c);
        } else {
            m.insert(c.into(), name.into());
        }
        self.with(k, Value::Object(m))
    }

    /// 読み替えに使うルール（空なら外す）。
    pub fn ruled(&self, c: &str, name: &str) -> Self {
        self.marked("rules", c, name)
    }

    /// 作った列 c の値を、ルール name で決める（空なら、いまの式のまま式の列に戻す）。色のために読み替えにも付ける。
    pub fn made_by(&self, c: &str, name: &str, book: &Value, cols: &[String]) -> Self {
        let l = self.marked("ruleCols", c, name);
        if name.is_empty() {
            l
        } else {
            l.synced(book, cols)
        }
    }

    /// 列の値を決めているルール。
    pub fn maker(&self, c: &str) -> Option<&str> {
        self.value()["ruleCols"][c].as_str().filter(|n| !n.is_empty())
    }

    /// 読み替えのルール。
    pub fn reader(&self, c: &str) -> Option<&str> {
        self.value()["rules"][c].as_str().filter(|n| !n.is_empty())
    }

    /// ルールで作る列の式を、ルールと同じ意味の式にそろえる（ルールが無ければ空欄）。元のデータの列には付けない。
    pub fn synced(&self, book: &Value, cols: &[String]) -> Self {
        let by = self.value()["ruleCols"].as_object().cloned().unwrap_or_default();
        let mut l = self.clone();
        for (c, name) in &by {
            let name = name.as_str().unwrap_or("");
            if name.is_empty() || cols.contains(c) {
                l = l.marked("ruleCols", c, "");
                continue;
            }
            let rows = book[name]["rows"].as_array().map_or(&[][..], Vec::as_slice);
            let expr = rules::formula(rows, "''").0;
            l = l.marked("formulas", c, &expr).marked("rules", c, name).marked("builds", c, "");
        }
        l
    }

    /// 消したルールを、付いている列から外す（ルールで作った列は、空欄の式の列として残る）。
    pub fn unruled(&self, name: &str) -> Self {
        let mut l = self.clone();
        for k in ["ruleCols", "rules"] {
            for (c, n) in self.value()[k].as_object().into_iter().flatten() {
                if n == name {
                    l = l.marked(k, c, "");
                }
            }
        }
        l
    }
}

/// ルールを使っている列（覚えの全部の表と、直している表 table の下書き）。
pub fn used(all: &Value, table: &str, draft: &Layout, name: &str) -> Vec<String> {
    let key = super::source::target(table);
    let mut out = Vec::new();
    let mut take = |t: &str, l: &Layout| {
        for (c, n) in l.value()["rules"].as_object().into_iter().flatten() {
            if n == name {
                out.push(format!("{}（{}）", l.label(c), t.strip_prefix("lotlist:").unwrap_or(t)));
            }
        }
    };
    take(&key, draft);
    for (t, v) in all.as_object().into_iter().flatten().filter(|x| *x.0 != key) {
        take(t, &Layout::from_value(v.clone()));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cols() -> Vec<(String, String)> {
        vec![("a".into(), "え".into()), ("b".into(), "b".into())]
    }

    fn raw() -> Vec<String> {
        vec!["lot".into(), "a".into(), "b".into()]
    }

    #[test]
    fn a_rule_is_built_and_tried_on_the_loaded_rows() {
        let mut e = Editor::open(&json!({}), "", "a", false, &cols());
        assert!(!e.dirty() && e.refuse(&json!({})).unwrap().0.contains("名前"));
        let blank = [json!({"lot": "L0", "a": ""})];
        e.retry(&Made::default(), &Layout::default(), "lot", &blank);
        let v = e.view(&Layout::default(), &[]);
        assert_eq!(
            (v.rows[0].stat.as_str(), v.sum.as_str()),
            ("", "条件を入れると、当てはまる行の数が出ます"),
            "手を付ける前は数を言わない"
        );
        e.typed(&Field::Name, "合否");
        e.act(&Act::Op(vec![0, 0], "ge"), &cols());
        e.typed(&Field::Side(vec![0, 0], "right"), "5");
        e.typed(&Field::Out(0), "良");
        e.act(&Act::Color(0, "ok"), &cols());
        e.act(&Act::Else, &cols());
        e.act(&Act::Row, &cols());
        assert_eq!(e.rows.iter().map(|r| conds(r).len()).collect::<Vec<_>>(), [1, 1, 0], "行は「どれにも」の上に足す");
        e.act(&Act::RowDrop(1), &cols());
        e.typed(&Field::Out(1), "=concat([b], '!')");
        let l = Layout::from_value(json!({"names": {"a": "え"}, "formats": {"a": {"kind": "number", "suffix": "t"}}}));
        let rows = [json!({"lot": "L1", "a": 7, "b": "x"}), json!({"lot": "L2", "a": 3, "b": "y"})];
        let mut m = Made::default();
        m.renew(&l, &raw());
        e.retry(&m, &l, "lot", &rows);
        let v = e.view(&l, &[]);
        assert_eq!(v.rows[0].read, "え ≧ 「5」");
        assert_eq!(v.rows.iter().map(|r| r.stat.as_str()).collect::<Vec<_>>(), ["1 件", "1 件"]);
        assert_eq!((v.sum.as_str(), v.dirty, v.tries[0].kept), ("条件に当てはまる 1 行・それ以外 1 行", true, false));
        let t = |i: usize| (v.tries[i].from.as_str(), v.tries[i].to.as_str(), v.tries[i].color, v.tries[i].row);
        assert_eq!((t(0), t(1)), (("7", "良", "ok", Some(1)), ("3", "y!", "", Some(2))));
        assert!(e.dirty() && e.refuse(&json!({})).is_none());
        assert!(e.refuse(&json!({"合否": {"rows": []}})).unwrap().0.contains("もうあります"));
        e.typed(&Field::Out(1), "=[b");
        let (why, at) = e.refuse(&json!({})).unwrap();
        assert!(why.starts_with("2 行目の式") && at == Some(Field::Out(1)), "誤りのある欄を指す");
        e.act(&Act::RowMove(1, true), &cols());
        assert!(e.view(&l, &[]).rows[1].dead);
    }

    #[test]
    fn fields_follow_the_tree() {
        let mut e = Editor::open(&json!({}), "", "z", true, &cols());
        assert_eq!(e.side(&[0, 0], "left"), json!({"kind": "column", "column": "a"}), "作る列には「この列」が無い");
        e.act(&Act::Paren(vec![0]), &cols());
        e.act(&Act::Op(vec![0, 1, 0], "between"), &cols());
        e.act(&Act::Side(vec![0, 0], "left", json!({"kind": "calc", "expr": "[a] > 1"})), &cols());
        let keys: Vec<String> = e.fields().iter().map(|f| f.0.key()).collect();
        assert_eq!(keys, ["lr-name", "lr-left=0.0", "lr-right=0.1.0", "lr-right2=0.1.0", "lr-text=0"]);
        assert!(Editor::deeper(&[0]) && Editor::deeper(&[0, 1, 0]) && !Editor::deeper(&[0, 1, 0, 0]));
    }

    #[test]
    fn a_column_made_by_a_rule_follows_the_rule() {
        let row = |t: &str| json!({"rows": [{"conditions": [], "text": t}]});
        let l = Layout::from_value(json!({"formulas": {"z": "[a]"}, "names": {"a": "え"}}));
        let by = l.made_by("z", "R", &json!({"R": row("甲")}), &raw());
        assert_eq!((by.maker("z"), by.reader("z"), &by.value()["formulas"]["z"]), (Some("R"), Some("R"), &json!("'甲'")));
        assert_eq!(by.synced(&json!({"R": row("乙")}), &raw()).value()["formulas"]["z"], "'乙'");
        assert_eq!(by.synced(&json!({}), &raw()).value()["formulas"]["z"], "''", "ルールが無ければ空欄");
        assert_eq!(by.written("z", "[b]", &raw()).maker("z"), None);
        let off = by.unruled("R");
        assert_eq!((off.maker("z"), off.reader("z"), off.made("z", &raw())), (None, None, true));
        let odd = Layout::from_value(json!({"ruleCols": {"a": "R"}}));
        assert_eq!(odd.synced(&json!({"R": row("甲")}), &raw()).maker("a"), None, "元の列は作り替えない");
        let all = json!({"lotlist:仕掛": {"rules": {"b": "R"}}, "lotlist:在庫": {"rules": {"c": "R", "d": "S"}}});
        assert_eq!(used(&all, "仕掛", &l.ruled("a", "R"), "R"), ["え（仕掛）", "c（在庫）"], "直している表は下書きで");
    }
}

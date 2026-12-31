//! 「表示列」の窓（今の画面の lotlist-columns.js の openPanel〜bindPanelSave）の決まり。画面の作りを知らない純粋な関数だけを置く。
//!
//! 直した形は下書き（`State::draft`。表 1 つの見せ方まるごと）に入れ、一覧にはすぐ映す。「保存」で覚えに書き、閉じると捨てる
//! （違いがあれば、捨てる前に聞く）。窓を開いている間の見出しの操作（幅・並び・隠す）も同じ下書きに入る。
//! 式の列はここで作る・直す・消す（計算は model::made）。組み立て・読み替え・変換表は後の段（G3-7b〜7d）で移す。覚えにあるその項は、読んだまま残す。

use super::colfmt;
use super::conv;
use super::fcalc::{self, Part, Spec, Term};
use super::fmt::num;
use super::list::{self, Layout};
use super::listcols::hand_width;
use super::menu::{Item, Menu, Row};
use lotscope_core::formula::check;
use serde_json::{json, Map, Value};
use std::collections::HashSet;

/// 表示名の長さの上限。
const NAME: usize = 40;
/// 書式の打つ欄（日付の形・単位の前と後）の項と、空のときの例
pub const FORMAT_KEYS: [(&str, &str); 3] = [("pattern", "yyyy/MM/dd"), ("prefix", "前（例: ¥）"), ("suffix", "後（例: mm）")];
/// 値の整え方の段で、元の値と出る字を並べて見せる数
const TRIES: usize = 3;

/// 並びの動かし先。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub enum Spot {
    Top,
    Up,
    Down,
    Bottom,
    /// この列の前（true なら後ろ）
    By(String, bool),
}

/// 幅の決め方。
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Wide {
    Auto,
    Manual,
    Locked,
}

impl Wide {
    pub const ALL: [(Self, &str, &str); 3] = [
        (Self::Auto, "自動", "見出しと実データの先頭40行から幅を決め直します。"),
        (Self::Manual, "手で決める", "入れた幅にします。入り切らない文字は「…」で切り、元の値はマウスを乗せると出ます。"),
        (Self::Locked, "固定", "幅を動かしません。見出しの右端の取っ手も掴めなくなります。"),
    ];

    fn note(self) -> &'static str {
        Self::ALL.iter().find(|w| w.0 == self).map_or("", |w| w.2)
    }
}

/// 揃えの選び（覚えの字・言葉）。
pub const DATA_SIDES: [(&str, &str); 4] = [("", "自動"), ("left", "左"), ("center", "中央"), ("right", "右")];
pub const HEAD_SIDES: [(&str, &str); 4] = [("", "中央（既定）"), ("follow", "データに合わせる"), ("left", "左"), ("right", "右")];

fn side_name(k: &str) -> &'static str {
    match k {
        "left" => "左",
        "center" => "中央",
        "right" => "右",
        "follow" => "データに合わせる",
        _ => "",
    }
}

/// 欠けた項・空の揃えの違いを除いて比べる形。
fn plain(l: &Layout) -> Value {
    let mut v = l.with("order", l.value().get("order").filter(|o| o.is_array()).cloned().unwrap_or_else(|| json!([]))).value().clone();
    if let Some(a) = v["aligns"].as_object_mut() {
        a.retain(|_, x| {
            if let Some(x) = x.as_object_mut() {
                x.retain(|_, s| s.as_str().is_some_and(|s| !s.is_empty()));
            }
            x.as_object().is_some_and(|x| !x.is_empty())
        });
    }
    v
}

impl Layout {
    fn map(&self, k: &str) -> Map<String, Value> {
        self.value()[k].as_object().cloned().unwrap_or_default()
    }

    /// この画面で作った列か（元のデータに無い列）。
    pub fn made(&self, c: &str, cols: &[String]) -> bool {
        self.value()["formulas"].get(c).is_some() && !cols.iter().any(|x| x == c)
    }

    /// 列（まとめて）を to へ動かす。並びが変わらなければ None。
    pub fn placed(&self, cols: &[String], lot: &str, moving: &[&str], to: &Spot) -> Option<Self> {
        let old = self.ordered(cols, lot);
        let is = |c: &String| moving.contains(&c.as_str());
        let (go, mut rest): (Vec<String>, Vec<String>) = old.iter().cloned().partition(is);
        let first = old.iter().position(is)?;
        let last = old.iter().rposition(is)?;
        let at = match to {
            Spot::Top => 0,
            Spot::Bottom => rest.len(),
            Spot::Up => first.saturating_sub(1),
            Spot::Down => (last + 2).saturating_sub(go.len()),
            Spot::By(c, after) => rest.iter().position(|x| x == c)? + usize::from(*after),
        };
        let at = at.min(rest.len());
        rest.splice(at..at, go);
        (rest != old).then(|| self.with("order", json!(rest)))
    }

    /// 列（まとめて）を隠す・出す（ロット番号は隠れない）。
    pub fn veiled(&self, which: &[&str], lot: &str, hide: bool) -> Self {
        let mut h: Vec<&str> = self.list("hidden");
        h.retain(|c| hide || !which.contains(c));
        for c in which.iter().filter(|c| hide && **c != lot) {
            if !h.contains(c) {
                h.push(c);
            }
        }
        self.with("hidden", json!(h))
    }

    /// 表示名（空・元の名前と同じなら外す）。
    pub fn renamed(&self, c: &str, name: &str) -> Self {
        let name: String = name.trim().chars().take(NAME).collect();
        let mut m = self.map("names");
        if name.is_empty() || name == c {
            m.remove(c);
        } else {
            m.insert(c.into(), name.into());
        }
        self.with("names", Value::Object(m))
    }

    /// 揃え（part は data・head。"" は自動へ戻す）。
    pub fn aligned(&self, c: &str, part: &str, side: &str) -> Self {
        let mut m = self.map("aligns");
        let mut a = m.get(c).and_then(Value::as_object).cloned().unwrap_or_default();
        if side.is_empty() {
            a.remove(part);
        } else {
            a.insert(part.into(), side.into());
        }
        if a.is_empty() {
            m.remove(c);
        } else {
            m.insert(c.into(), Value::Object(a));
        }
        self.with("aligns", Value::Object(m))
    }

    /// 列の書式の項 k を v に（種類を「そのまま」にすると書式ごと外す）。
    pub fn formatted(&self, c: &str, k: &str, v: Value) -> Self {
        let mut m = self.map("formats");
        match colfmt::changed(self.format(c), k, v) {
            Some(f) => drop(m.insert(c.into(), f)),
            None => drop(m.remove(c)),
        }
        self.with("formats", Value::Object(m))
    }

    pub fn wide(&self, c: &str) -> Wide {
        match (self.locked(c), self.hand(c)) {
            (true, _) => Wide::Locked,
            (_, Some(_)) => Wide::Manual,
            _ => Wide::Auto,
        }
    }

    /// 幅の決め方を替える。now は、手で決めた幅がまだ無いときに入れる、いまの幅。
    pub fn widened(&self, c: &str, w: Wide, now: f32) -> Self {
        let l = match w {
            Wide::Auto => self.sized(c, None),
            _ => self.sized(c, Some(self.hand(c).unwrap_or(now))),
        };
        l.mark("locks", c, w == Wide::Locked)
    }

    /// 並んでいる列の、手で決めた幅を外す（固定した列は残す）。外した列の数と。
    pub fn fitted(&self, which: &[String]) -> (Self, usize) {
        let mut m = self.map("widths");
        let was = m.len();
        m.retain(|c, _| self.locked(c) || !which.contains(c));
        let n = was - m.len();
        (self.with("widths", Value::Object(m)), n)
    }

    /// 列 c の式を expr に（元のデータの列で空なら、式を外す）。組み立て・ルールで作った印は外れる。
    pub fn written(&self, c: &str, expr: &str, cols: &[String]) -> Self {
        let mut m = self.map("formulas");
        if m.get(c).and_then(Value::as_str).unwrap_or("") == expr {
            return self.clone();
        }
        if expr.trim().is_empty() && !self.made(c, cols) {
            m.remove(c);
        } else {
            m.insert(c.into(), expr.into());
        }
        let mut l = self.with("formulas", Value::Object(m));
        for k in ["builds", "ruleCols"] {
            let mut m = l.map(k);
            if m.remove(c).is_some() {
                l = l.with(k, Value::Object(m));
            }
        }
        l
    }

    /// 式の列を 1 つ作り、after のすぐ右（無ければ末尾）へ置く。同じ名前があれば 2・3… を付ける。copy は、作り方と整え方を写す列。
    pub fn with_made(&self, name: &str, expr: &str, after: Option<&str>, copy: Option<&str>, d: Data) -> (Self, String) {
        let mut order = self.ordered(d.cols, d.lot);
        let name: String = name.trim().chars().take(NAME).collect();
        let free = |n: &String| !order.contains(n);
        let name = Some(name.clone()).filter(free).or_else(|| (2..).map(|i| format!("{name}{i}")).find(free)).unwrap_or(name);
        let at = after.and_then(|a| order.iter().position(|c| c == a)).map_or(order.len(), |i| i + 1);
        order.insert(at, name.clone());
        let mut m = self.map("formulas");
        m.insert(name.clone(), expr.into());
        let mut l = self.with("order", json!(order)).with("formulas", Value::Object(m));
        for k in copy.iter().flat_map(|_| ["builds", "formats", "aligns", "rules", "ruleCols"]) {
            let mut m = l.map(k);
            if let Some(v) = copy.and_then(|c| m.get(c)).cloned() {
                m.insert(name.clone(), v);
                l = l.with(k, Value::Object(m));
            }
        }
        (l, name)
    }

    /// 作った列を消す（覚えの全部の項から）。
    pub fn without(&self, gone: &[String]) -> Self {
        let mut l = self.clone();
        for (k, v) in self.value().as_object().into_iter().flatten() {
            let kept = match v {
                Value::Array(a) => {
                    Value::Array(a.iter().filter(|x| !x.as_str().is_some_and(|x| gone.iter().any(|g| g == x))).cloned().collect())
                }
                Value::Object(m) => {
                    Value::Object(m.iter().filter(|(c, _)| !gone.contains(c)).map(|(c, x)| (c.clone(), x.clone())).collect())
                }
                _ => continue,
            };
            l = l.with(k, kept);
        }
        l
    }

    /// 新しく作った列に付けた表示名を、列の名そのものにする（保存する前だけ。もう使われている名・式に書けない名は、表示名のまま）。
    /// 替えた列を (前の名, 新しい名) で返す。held は、ほかの覚えが前の名を使っているか。
    pub fn settled(&self, saved: &Self, cols: &[String], held: impl Fn(&str) -> bool) -> (Self, Vec<(String, String)>) {
        let mut l = self.clone();
        let mut moved = Vec::new();
        for c in self.map("formulas").keys() {
            let name = self.label(c).to_string();
            let taken = cols.contains(&name) || l.value()["formulas"].get(&name).is_some() || name == "この列" || name.contains(['[', ']']);
            if !self.fresh(c, saved, cols) || name == *c || taken || held(c) {
                continue;
            }
            l = l.renamed(c, "");
            let word = |x: &Value| if x.as_str() == Some(c) { json!(name) } else { x.clone() };
            let (old, new) = (format!("[{c}]"), format!("[{name}]"));
            for (k, v) in l.clone().value().as_object().into_iter().flatten() {
                let v = match v {
                    Value::Array(a) => Value::Array(a.iter().map(word).collect()),
                    Value::Object(m) => {
                        let text = |x: &Value| match x.as_str().filter(|_| k == "formulas") {
                            Some(t) => json!(t.replace(&old, &new)),
                            None => x.clone(),
                        };
                        Value::Object(m.iter().map(|(x, v)| (if x == c { name.clone() } else { x.clone() }, text(v))).collect())
                    }
                    _ => continue,
                };
                l = l.with(k, v);
            }
            moved.push((c.clone(), name));
        }
        (l, moved)
    }

    /// まだ保存していない、作った列か。
    pub fn fresh(&self, c: &str, saved: &Self, cols: &[String]) -> bool {
        self.made(c, cols) && saved.value()["formulas"].get(c).is_none()
    }

    /// 式に誤りがあって、保存してある式から替わっている列（保存する前に直してもらう）。
    fn broken(&self, saved: &Self) -> Vec<String> {
        let all = self.map("formulas");
        let bad = |c: &str, f: &Value| {
            f != &saved.value()["formulas"][c] && f.as_str().is_some_and(|f| !f.trim().is_empty() && check(f).is_err())
        };
        all.iter().filter(|(c, f)| bad(c, f)).map(|(c, _)| c.clone()).collect()
    }

    /// 式で c を使っている列（表示名で書いた物も）。
    fn users(&self, c: &str) -> Vec<String> {
        let all = self.map("formulas");
        let reads = |f: &Value| f.as_str().and_then(|f| check(f).ok()).is_some_and(|u| u.iter().any(|x| x == c || x == self.label(c)));
        all.iter().filter(|(k, f)| *k != c && reads(f)).map(|(k, _)| self.label(k).to_string()).collect()
    }

    /// 1 列の見せ方・整え方を戻す（作り方と並び・表示は残す）。
    pub fn plain_col(&self, c: &str) -> Self {
        let mut l = self.mark("locks", c, false);
        for k in ["names", "formats", "aligns", "widths", "rules"] {
            let mut m = l.map(k);
            m.remove(c);
            l = l.with(k, Value::Object(m));
        }
        l
    }

    /// 既定に戻す（作った列は残す）。
    pub fn cleared(&self) -> Self {
        let mut l = self.clone();
        for k in ["order", "hidden", "locks"] {
            l = l.with(k, json!([]));
        }
        for k in ["widths", "names", "formats", "aligns", "rules"] {
            l = l.with(k, json!({}));
        }
        l
    }

    /// 保存した設定を当てる。いまの表に無い列は飛ばし、その数も返す（作った列は式が元なので、いつも持ち込める）。
    pub fn applied(&self, body: &Value, cols: &[String]) -> (Self, usize) {
        let b = Self::from_value(body.clone()).with("builds", self.value()["builds"].clone());
        let mut have: HashSet<&str> = cols.iter().map(String::as_str).collect();
        have.extend(body["formulas"].as_object().into_iter().flat_map(Map::keys).map(String::as_str));
        let mut named = HashSet::new();
        let mut l = self.clone();
        for (k, v) in b.value().as_object().into_iter().flatten() {
            let kept = match v {
                Value::Array(a) => {
                    let known = |x: &&Value| x.as_str().is_some_and(|c| have.contains(c));
                    named.extend(a.iter().filter_map(Value::as_str));
                    Value::Array(a.iter().filter(known).cloned().collect())
                }
                Value::Object(m) => {
                    named.extend(m.keys().map(String::as_str));
                    Value::Object(m.iter().filter(|(c, _)| have.contains(c.as_str())).map(|(c, x)| (c.clone(), x.clone())).collect())
                }
                _ => continue,
            };
            l = l.with(k, kept);
        }
        (l, named.iter().filter(|c| !have.contains(**c)).count())
    }

    /// 見せ方の、既定から変えたことの言葉（無ければ None）。
    fn look(&self, c: &str) -> Option<String> {
        let a = |k: &str| side_name(self.value()["aligns"][c][k].as_str().unwrap_or(""));
        let mut out = Vec::new();
        let name = self.label(c);
        if name != c {
            out.push(format!("表示名「{name}」"));
        }
        let px = self.hand(c).map(|w| format!("{w:.0}px"));
        match (self.locked(c), px) {
            (true, w) => out.push(format!("幅 固定 {}", w.unwrap_or_else(|| "px".into()))),
            (_, Some(w)) => out.push(format!("幅 {w}")),
            _ => {}
        }
        if !a("data").is_empty() {
            out.push(format!("揃え {}", a("data")));
        }
        if !a("head").is_empty() {
            out.push(format!("見出し {}", a("head")));
        }
        (!out.is_empty()).then(|| out.join("・"))
    }

    /// 既定から変えたこと（一覧の琥珀の点の説明）。
    fn changes(&self, c: &str, made: bool) -> Vec<String> {
        let v = self.value();
        let mut out: Vec<String> = self.look(c).map(|t| format!("見せ方（{t}）")).into_iter().collect();
        if !made && v["formulas"][c].as_str().is_some_and(|f| !f.trim().is_empty()) {
            out.push("作り方（式で作り替え）".into());
        }
        let f = colfmt::summary(self.format(c));
        if !f.is_empty() {
            out.push(format!("値の整え方（{f}）"));
        }
        if let Some(r) = v["rules"][c].as_str().filter(|r| !r.is_empty()) {
            out.push(format!("読み替え（「{r}」）"));
        }
        out
    }
}

/// 状態の札。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Chip {
    #[default]
    All,
    Src,
    Calc,
    Shown,
    Hidden,
}

impl Chip {
    pub fn key(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Src => "src",
            Self::Calc => "calc",
            Self::Shown => "shown",
            Self::Hidden => "hidden",
        }
    }
}

/// 保存していない違いを聞いている、その先にすること。
#[derive(Clone, Debug, PartialEq)]
pub enum Then {
    Close,
    /// この表に替える
    Table(String),
    /// この設備（キー・名前）に替える
    Equip(String, String),
}

/// 右の札の段。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Look,
    Made,
    Rule,
    Fmt,
}

impl Step {
    pub fn key(self) -> &'static str {
        ["look", "fx", "rule", "fmt"][self as usize]
    }

    pub fn word(self) -> &'static str {
        ["見せ方", "この列の作り方", "読み替え", "値の整え方"][self as usize]
    }
}

/// 窓の状態。
#[derive(Clone, Debug)]
pub struct State {
    pub draft: Layout,
    /// 部品から組み立てている式（式の欄を手で直したら、組み立ては外れる）
    parts: Option<Parts>,
    pub q: String,
    pub chip: Chip,
    /// 選んでいる列（右クリック・動かすの相手）と、Shift の始まり
    pub sel: HashSet<String>,
    anchor: Option<String>,
    /// 右の札に出している列
    pub focus: Option<String>,
    /// 開いている段（1 つだけ）
    pub step: Option<Step>,
    /// 「保存した設定」の面・選んだ設定・消す前のもう一度
    pub more: bool,
    pub preset: String,
    pub armed: bool,
    pub note: String,
    /// 知らせに出している操作の前（知らせが替わったら、戻す相手も無い）
    undo: Option<Box<Undo>>,
    pub ask: Option<Then>,
    /// 誤りがあるので保存を断った列と、そのときの式（直したら言わない）
    refused: Option<(String, Value)>,
    /// 式の欄に打っている間（引数がまだ足りないことを、誤りと言わない）
    pub writing: bool,
}

/// 部品からの組み立て: どの列の式か・部品・差し込んだ所の前と後ろの字。
#[derive(Clone, Debug, PartialEq)]
pub struct Parts {
    of: String,
    pub spec: Spec,
    around: (String, String),
}

impl Parts {
    /// 組み立てた式。計算の途中に差し込んだ計算は、先に決まるようにかっこで包む。
    pub fn formula(&self) -> String {
        let (before, after) = &self.around;
        let near = |c: Option<char>| c.is_some_and(|c| "+-*/%&".contains(c));
        let mut spec = self.spec.clone();
        if matches!(spec.kind.as_str(), "calc" | "join") && spec.terms.iter().any(|t| !t.empty()) {
            // 足したばかりの空の項は、答えを変えない
            spec.terms.retain(|t| !t.empty());
        }
        let inner = fcalc::build(&spec);
        let bare = spec.kind == "calc" && spec.terms.len() > 1 && spec.decimals.is_empty();
        if bare && (near(before.trim_end().chars().last()) || near(after.trim_start().chars().next())) {
            format!("{before}({inner}){after}")
        } else {
            format!("{before}{inner}{after}")
        }
    }
}

/// 操作の前の、下書きと選び。
#[derive(Clone, Debug)]
struct Undo {
    note: String,
    draft: Layout,
    sel: HashSet<String>,
    focus: Option<String>,
}

/// 並びの材料（元のデータの列・ロット番号の列・読んだ行・全部の件数）。
#[derive(Clone, Copy)]
pub struct Data<'a> {
    pub cols: &'a [String],
    pub lot: &'a str,
    pub rows: &'a [Value],
    pub count: usize,
}

impl State {
    pub fn open(l: Layout, d: Data, focus: Option<&str>) -> Self {
        let focus = focus.filter(|c| l.ordered(d.cols, d.lot).iter().any(|x| x == c)).map(str::to_string);
        let focus = focus.or_else(|| l.visible(d.cols, d.lot).into_iter().next());
        let made = focus.as_ref().is_some_and(|c| l.made(c, d.cols));
        Self {
            focus,
            draft: l,
            parts: None,
            q: String::new(),
            chip: Chip::All,
            sel: HashSet::new(),
            anchor: None,
            step: Some(if made { Step::Made } else { Step::Look }),
            more: false,
            preset: String::new(),
            armed: false,
            note: String::new(),
            undo: None,
            ask: None,
            refused: None,
            writing: false,
        }
    }

    /// いま組み立てている部品（式の欄が、組み立てた式のままのときだけ）。
    pub fn parts(&self) -> Option<&Parts> {
        let p = self.parts.as_ref().filter(|p| self.focus.as_ref() == Some(&p.of))?;
        (self.draft.value()["formulas"][&p.of].as_str() == Some(p.formula().as_str())).then_some(p)
    }

    /// 右の列の式を、部品から組み立てたか（その後で式を直接直していても）。
    pub fn composed(&self) -> bool {
        self.parts.as_ref().is_some_and(|p| self.focus.as_ref() == Some(&p.of))
    }

    /// 部品の文に添える断り: 文だけでは分からないこと・差し込んだ所の前後の式・式を直接直して文を閉じたこと。
    fn parts_notes(&self) -> Vec<String> {
        let Some(p) = self.parts() else {
            let of = self.parts.as_ref().filter(|p| self.focus.as_ref() == Some(&p.of));
            let typed = of.is_some_and(|p| !self.draft.value()["formulas"][&p.of].as_str().unwrap_or("").trim().is_empty());
            return typed
                .then(|| "式を直接直したので、部品の文は閉じました（「式の形」から組み立て直せます）".into())
                .into_iter()
                .collect();
        };
        let (before, after) = (p.around.0.trim(), p.around.1.trim());
        let inside = !(before.is_empty() && after.is_empty());
        let around =
            inside.then(|| format!("この文の答えを、書いてある式に入れています: {before} （文の答え） {after}").trim_end().to_string());
        around.into_iter().chain(fcalc::notes(&p.spec).into_iter().map(str::to_string)).collect()
    }

    /// 式の形を選んだ: 組み立てている間は部品を取り替え、そうでなければ字を打つ所（around の間）に差し込む。→ 組み立てた式
    pub fn compose(&mut self, spec: Spec, around: (String, String)) -> Option<String> {
        let around = self.parts().map_or(around, |p| p.around.clone());
        self.parts = Some(Parts { of: self.focus.clone()?, spec, around });
        self.parts.as_ref().map(Parts::formula)
    }

    /// 部品を直す。→ 組み立てた式（変わらなければ None）
    pub fn recompose(&mut self, f: impl FnOnce(&mut Spec)) -> Option<String> {
        self.parts()?;
        let p = self.parts.as_mut()?;
        let was = p.spec.clone();
        f(&mut p.spec);
        (p.spec != was).then(|| p.formula())
    }

    /// ルールで作る新しい列に、まだ名が無ければルールの名を付ける（同じ名の列があれば付けない）。
    pub fn named_after(&mut self, rule: &str, saved: &Layout, d: Data) {
        let Some(c) = self.focus.clone() else { return };
        let l = &self.draft;
        let plain = l.maker(&c) == Some(rule) && l.fresh(&c, saved, d.cols) && l.label(&c) == c;
        if plain && l.arranged(d.cols, d.lot).iter().all(|x| x != rule && l.label(x) != rule) {
            self.draft = l.renamed(&c, rule);
        }
    }

    /// 変換表をこの表の列に当てる（off は外した表）。
    pub fn convert(&mut self, items: &[Value], off: &[String], d: Data) {
        let was = self.now();
        let order = self.draft.ordered(d.cols, d.lot);
        let plans = conv::plans(items, off, &order, &self.draft.value()["formulas"]);
        if !plans.iter().any(conv::Plan::ready) {
            return;
        }
        self.draft = conv::applied(&self.draft, &plans, order, d.cols);
        // 当てた列を右に出す（答えをその場で見られるように）
        let mut new = plans.iter().filter(|p| p.ready()).flat_map(|p| p.targets.iter().map(|t| &t.column));
        self.focus = self.draft.ordered(d.cols, d.lot).into_iter().find(|c| new.clone().any(|x| x == c)).or_else(|| new.next().cloned());
        self.sel.clear();
        self.say(conv::told(&plans), was);
    }

    /// 読み替えを外し、同じ意味の式をこの列の作り方に入れる。
    pub fn formulated(&mut self, expr: &str, note: String, d: Data) {
        let Some(c) = self.focus.clone() else { return };
        let was = (self.draft.clone(), self.sel.clone(), self.focus.clone());
        self.draft = self.draft.ruled(&c, "").written(&c, expr, d.cols);
        self.step = Some(Step::Made);
        self.say(note, was);
    }

    /// 下書きを替えたことを知らせ、1 回で戻せるようにする。
    fn say(&mut self, note: String, was: (Layout, HashSet<String>, Option<String>)) {
        let (draft, sel, focus) = was;
        self.undo = Some(Box::new(Undo { note: note.clone(), draft, sel, focus }));
        self.note = note;
    }

    fn now(&self) -> (Layout, HashSet<String>, Option<String>) {
        (self.draft.clone(), self.sel.clone(), self.focus.clone())
    }

    /// いま知らせている操作を戻せるか。
    fn can_undo(&self) -> bool {
        self.undo.as_ref().is_some_and(|u| u.note == self.note)
    }

    /// 知らせに出している操作を戻す。
    pub fn undo(&mut self) {
        let Some(u) = self.undo.take().filter(|u| u.note == self.note) else { return };
        (self.draft, self.sel, self.focus) = (u.draft, u.sel, u.focus);
        self.note = "元に戻しました".into();
    }

    /// 覚えと本当に違うか（同じ値を入れ直しただけなら違わない）。
    pub fn dirty(&self, saved: &Layout) -> bool {
        plain(&self.draft) != plain(saved)
    }

    /// 札と名前で絞った、左の一覧に並ぶ列。
    pub fn listed(&self, d: Data) -> Vec<String> {
        let (l, hidden) = (&self.draft, self.draft.list("hidden"));
        let q = self.q.trim().to_lowercase();
        let on = |c: &String| {
            let (hid, made) = (hidden.contains(&c.as_str()), l.made(c, d.cols));
            let state = match self.chip {
                Chip::All => true,
                Chip::Src => !made,
                Chip::Calc => made,
                Chip::Shown => !hid,
                Chip::Hidden => hid,
            };
            state && (q.is_empty() || c.to_lowercase().contains(&q) || l.label(c).to_lowercase().contains(&q))
        };
        let mut out = l.ordered(d.cols, d.lot);
        out.retain(on);
        out
    }

    /// 行を押した（Ctrl で足す・Shift で範囲。もう選んでいる行は、まとめて引けるように選びを崩さない）。
    pub fn press(&mut self, c: &str, ctrl: bool, shift: bool, d: Data) {
        let cols = self.listed(d);
        let at = |x: &str| cols.iter().position(|k| k == x);
        if let (true, Some(a), Some(b)) = (shift, self.anchor.as_deref().and_then(at), at(c)) {
            self.sel = cols[a.min(b)..=a.max(b)].iter().cloned().collect();
        } else if ctrl {
            if !self.sel.remove(c) {
                self.sel.insert(c.into());
            }
            self.anchor = Some(c.into());
        } else if !self.sel.contains(c) {
            self.only(c);
        }
        self.focus = Some(c.into());
        self.note.clear();
    }

    /// この列だけを選ぶ。
    pub fn only(&mut self, c: &str) {
        self.sel = HashSet::from([c.to_string()]);
        self.anchor = Some(c.into());
        self.focus = Some(c.into());
    }

    /// 操作の相手（見えている選んだ列。無ければ右に出している列）。
    pub fn targets(&self, d: Data) -> Vec<String> {
        let mut t = self.listed(d);
        t.retain(|c| self.sel.contains(c));
        if t.is_empty() {
            t.extend(self.focus.clone());
        }
        t
    }

    /// 並んでいる列を、まとめて出す・隠す。
    pub fn all(&mut self, d: Data) {
        let cols = self.listed(d);
        let which: Vec<&str> = cols.iter().map(String::as_str).collect();
        let (on, _) = self.all_box(&cols, d.lot);
        self.draft = self.draft.veiled(&which, d.lot, on);
        self.note.clear();
    }

    /// 「全部」の印（全部出ている・一部だけ出ている）。
    fn all_box(&self, cols: &[String], lot: &str) -> (bool, bool) {
        let hidden = self.draft.list("hidden");
        let n = cols.iter().filter(|c| *c == lot || !hidden.contains(&c.as_str())).count();
        (n > 0 && n == cols.len(), n > 0 && n < cols.len())
    }

    pub fn fit(&mut self, d: Data) {
        let was = self.now();
        let (l, n) = self.draft.fitted(&self.listed(d));
        self.draft = l;
        self.say(format!("{n}列の幅を内容に合わせました"), was);
    }

    /// 式の列を作り、作り方の段を開く（after のすぐ右。無ければ、右に出している列の右）。
    pub fn add(&mut self, name: &str, expr: &str, after: Option<&str>, copy: Option<&str>, d: Data) {
        let was = self.now();
        let after = after.or(self.focus.as_deref()).map(str::to_string);
        let (l, name) = self.draft.with_made(name, expr, after.as_deref(), copy, d);
        self.draft = l;
        // 作った列が、絞りで見えないことが無いように
        (self.chip, self.q) = (Chip::All, String::new());
        self.only(&name);
        self.step = Some(Step::Made);
        self.say(format!("「{name}」を作りました"), was);
    }

    /// 保存できない式の列があれば、その列の作り方の段を開く。
    pub fn halted(&mut self, saved: &Layout) -> bool {
        let Some(c) = self.draft.broken(saved).into_iter().next() else { return false };
        (self.chip, self.q) = (Chip::All, String::new());
        self.only(&c);
        self.refused = Some((c.clone(), self.draft.value()["formulas"][&c].clone()));
        self.step = Some(Step::Made);
        self.ask = None;
        self.note.clear();
        true
    }

    /// 誤りのある式のままなので保存を断ったところか（直し始めたら言わない）。
    fn refusing(&self) -> bool {
        self.refused.as_ref().is_some_and(|(c, f)| &self.draft.value()["formulas"][c] == f)
    }

    /// 右に出している列の式が、書いている途中か（何を書くと使えるか）。
    fn short(&self, c: &str) -> Option<String> {
        if !self.writing || self.focus.as_deref() != Some(c) || self.refusing() {
            return None;
        }
        missing(self.draft.value()["formulas"][c].as_str()?)
    }

    /// 右の札を別の列へ替えた後、開いておく段（作った列は作り方・元の列は見せ方。値の整え方は、列を替えても開いたまま）。
    pub fn turned(&mut self, was: Option<&str>, d: Data) {
        let made = |c: Option<&str>| c.is_some_and(|c| self.draft.made(c, d.cols));
        let (old, now) = (made(was), made(self.focus.as_deref()));
        if old != now && matches!(self.step, Some(Step::Look | Step::Made)) {
            self.step = Some(if now { Step::Made } else { Step::Look });
        }
    }

    /// 見せ方を既定に戻す。
    pub fn reset(&mut self) {
        let was = self.now();
        self.draft = self.draft.cleared();
        self.say("既定に戻しました".into(), was);
    }

    /// 作った列を消す。右の札は、消した所にある列へ。
    pub fn drop_made(&mut self, cs: &[String], d: Data) {
        let gone: Vec<String> = cs.iter().filter(|c| self.draft.made(c, d.cols)).cloned().collect();
        let Some(first) = gone.first() else { return };
        let was = self.now();
        let at = self.listed(d).iter().position(|c| c == first).unwrap_or(0);
        let mut users: Vec<String> = gone.iter().flat_map(|c| self.draft.users(c)).collect();
        users.retain(|u| !gone.iter().any(|g| self.draft.label(g) == u));
        let what = if gone.len() == 1 { format!("「{}」", self.draft.label(first)) } else { format!("{} 列", gone.len()) };
        self.draft = self.draft.without(&gone);
        self.sel.clear();
        let left = self.listed(d);
        if let Some(c) = left.get(at).or(left.last()) {
            self.only(c);
        }
        let used = if users.is_empty() {
            String::new()
        } else {
            format!("。「{}」の式が使っていたので、直してください", users.join("」「"))
        };
        self.say(format!("{what}を削除しました{used}"), was);
    }

    /// 保存した設定を読み込む。
    pub fn load(&mut self, p: &Value, d: Data) {
        let was = self.now();
        let name = p["name"].as_str().unwrap_or("");
        let (l, skipped) = self.draft.applied(&p["body"], d.cols);
        self.draft = l;
        self.preset = name.into();
        self.armed = false;
        let more = if skipped > 0 { format!("（{skipped}列ぶんは飛ばしました）") } else { String::new() };
        self.say(format!("「{name}」を読み込みました{more}"), was);
    }
}

/// 保存した設定（この表のぶん）。
pub fn presets<'a>(all: &'a Value, table: &str) -> Vec<&'a Value> {
    let mine = |p: &&Value| p["table"].as_str() == Some(table) && p["name"].is_string();
    all.as_array().into_iter().flatten().filter(mine).collect()
}

/// name の設定を body に替えた物（body が None なら消した物）。
pub fn kept_presets(all: &Value, table: &str, name: &str, body: Option<&Layout>) -> Value {
    let other = |p: &&Value| p["table"].as_str() != Some(table) || p["name"].as_str() != Some(name);
    let mut out: Vec<Value> = all.as_array().into_iter().flatten().filter(other).cloned().collect();
    if let Some(l) = body {
        out.push(json!({"table": table, "name": name, "body": l.value()}));
    }
    Value::Array(out)
}

/// 登録する名前（前後の空白を除き、40 字まで）。
pub fn preset_name(t: &str) -> String {
    t.trim().chars().take(NAME).collect()
}

/// 引数が足りないだけの式なら、あと幾つ要るか。
fn missing(f: &str) -> Option<String> {
    let e = check(f).err()?.message();
    if e.contains("[ ] が閉じて") {
        return Some("列の名前を ] で閉じると使えます".into());
    }
    if e == ") が必要です" {
        return Some("かっこを ) で閉じると使えます".into());
    }
    if e.contains("途中で終わって") {
        return Some("続きを書くと使えます".into());
    }
    if e.contains("引用符が閉じて") {
        return Some("文字を引用符で閉じると使えます".into());
    }
    let (_, rest) = e.split_once("は引数が")?;
    let num = |t: &str| t.chars().take_while(char::is_ascii_digit).collect::<String>().parse::<usize>().ok();
    num(rest)?.checked_sub(num(rest.split_once('（')?.1)?).filter(|n| *n > 0).map(|n| format!("かっこの中に、あと {n} つ入れてください"))
}

/// 左の一覧の 1 行。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Line {
    pub key: String,
    /// 見せる名（まだ保存していない作った列は、付けた名前）
    pub title: String,
    /// 付けた表示名（無ければ空）
    pub name: String,
    pub sel: bool,
    pub focus: bool,
    pub shown: bool,
    pub lot: bool,
    pub made: bool,
    pub changes: Vec<String>,
    /// 値のある最初の行の、一覧に出る字（無ければ None）と、書式で替わったときの元の値
    pub sample: Option<String>,
    pub was: Option<String>,
    /// 元のデータの列を、式で作り替えている
    pub over: bool,
    /// 式に誤りがある
    pub bad: bool,
    /// 値を引いている変換表
    pub conv: Option<String>,
}

/// 右の札。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Detail {
    pub key: String,
    pub label: String,
    /// まだ保存していない、作った列
    pub fresh: bool,
    pub made: bool,
    pub lot: bool,
    pub have: String,
    pub kind: &'static str,
    /// 見せ方の段の見出しに出す今の値（変えていれば true）
    pub look: (String, bool),
    pub wide: Wide,
    pub wide_note: &'static str,
    pub width: String,
    pub data: String,
    pub head: String,
    /// 値の整え方の段の見出しに出す今の値と、段の中身
    pub fmt: (String, bool),
    pub format: Format,
    /// 作り方の段の見出しに出す今の値と、段の中身
    pub fx: (String, bool),
    pub calc: Calc,
    /// 部品から組み立てている間の、形の名と文
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parts: Option<(&'static str, Vec<Part>)>,
    /// 部品の文に添える断り
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub parts_note: Vec<String>,
    /// 読み替えの段の見出しに出す今の値
    pub read: (String, bool),
}

/// 答えの表で、使った値を列ごとに分けて見せる数。
const SPLIT: usize = 2;
/// 向く列かを見る行の数。
const SEEN: usize = 50;

/// 作り方の段の中身。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Calc {
    pub expr: String,
    /// 式の読みの答え（使っている列・誤りの訳・まだ無いときの手引き）と、その気分
    pub words: String,
    pub mood: Mood,
    /// 答えの表の左の見出し（式が使う列。使っていなければ空。3 列からは 1 つにまとめる）
    pub from_head: Vec<String>,
    /// 時間の差だけの式なら、答えの単位
    pub unit: &'static str,
    /// 式が使う列の値と、式の答え（読んだ行の先頭から TRIES 件）
    pub tries: Vec<(Vec<String>, String)>,
    /// 組み立て・ルールで作った式を打ち直すときの断り
    pub from: String,
    /// この列を使っている式の列
    pub users: Vec<String>,
}

/// 式の読みの気分。
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum Mood {
    None,
    Good,
    Warn,
    Bad,
}

/// 値の整え方の段の中身。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Format {
    pub kind: String,
    /// 小数の桁（"" はそのまま）
    pub decimals: String,
    pub thousands: bool,
    pub pattern: String,
    /// 選べる日付の形と、この列の値をその形にした字
    pub patterns: Vec<(&'static str, String)>,
    pub prefix: String,
    pub suffix: String,
    /// 元の値と、一覧に出る字（違う値を先頭から TRIES 件）
    pub tries: Vec<(String, String)>,
    /// 選んだ種類で読めない値の数の断り（空は、全部読める）
    pub unread: String,
}

/// 窓の見せる値。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Vm {
    pub title: String,
    pub chips: Vec<(Chip, String, bool)>,
    /// 名前で絞っているときの言葉
    pub q: Option<String>,
    pub all: (bool, bool),
    pub lines: Vec<Line>,
    pub count: String,
    pub note: String,
    /// 知らせている操作を、1 回で戻せる
    pub undo: bool,
    /// 知らせは、式が書きかけだという断り
    pub half: bool,
    /// 式に誤りのある列の断り（操作の知らせが無ければ出す）
    pub wrong: String,
    pub detail: Option<Detail>,
    pub presets: Vec<String>,
    pub preset: String,
    pub ask: bool,
}

pub fn view(s: &State, saved: &Layout, table: &str, presets: Vec<String>, d: Data) -> Vm {
    let l = &s.draft;
    let (all, hidden) = (l.ordered(d.cols, d.lot), l.list("hidden"));
    let out = |c: &String| c == d.lot || !hidden.contains(&c.as_str());
    let shown = all.iter().filter(|c| out(c)).count();
    let made = all.iter().filter(|c| l.made(c, d.cols)).count();
    let cols = s.listed(d);
    let chips = [
        (Chip::All, "すべて", all.len()),
        (Chip::Src, "元データ", all.len() - made),
        (Chip::Calc, "計算・操作", made),
        (Chip::Shown, "表示中", shown),
        (Chip::Hidden, "非表示中", all.len() - shown),
    ];
    // 0 件の札は出さない（選んでいる札は、外せるように残す）
    let chips = chips.into_iter().filter(|(c, _, n)| *c == Chip::All || *n > 0 || *c == s.chip);
    let first = |c: &str| d.rows.iter().find(|r| !list::text(r, c).trim().is_empty());
    let fx = |c: &str| l.value()["formulas"][c].as_str().filter(|f| !f.trim().is_empty());
    let line = |c: &String| Line {
        title: if l.fresh(c, saved, d.cols) { l.label(c).to_string() } else { c.clone() },
        over: !l.made(c, d.cols) && fx(c).is_some(),
        bad: fx(c).is_some_and(|f| check(f).is_err()) && s.short(c).is_none(),
        name: Some(l.label(c)).filter(|n| n != c).unwrap_or("").to_string(),
        sel: s.sel.contains(c),
        focus: s.focus.as_ref() == Some(c),
        shown: out(c),
        lot: c == d.lot,
        conv: fx(c).and_then(conv::used).map(str::to_string),
        made: l.made(c, d.cols),
        // 新しい列に付けた名前は、表示名ではなく列の名になるので、「変えた」に数えない
        changes: if l.fresh(c, saved, d.cols) { l.renamed(c, "").changes(c, true) } else { l.changes(c, l.made(c, d.cols)) },
        was: first(c).map(|r| (list::text(r, c), l.shown(r, c))).filter(|(was, now)| was != now).map(|x| x.0),
        sample: first(c).map(|r| l.shown(r, c)),
        key: c.clone(),
    };
    let q = s.q.trim();
    let n = s.targets(d).len();
    let picked = if s.sel.len() > 1 && n > 1 {
        format!("／ {}列を選択中（そのままドラッグでまとめて移動）", n)
    } else {
        String::new()
    };
    let short = s.focus.as_ref().filter(|c| s.note.is_empty() && s.short(c).is_some());
    let half = short.is_some();
    let note = if let Some(c) = short {
        format!("「{}」の式が書きかけです（書き終えると保存できます）", l.label(c))
    } else if s.note.is_empty() && s.dirty(saved) {
        "一覧に反映しています（保存すると次に開いたときも同じ形で出ます）".into()
    } else {
        s.note.clone()
    };
    let broken = |c: &&String| fx(c).is_some_and(|f| check(f).is_err()) && s.short(c).is_none();
    let wrong: Vec<String> = all.iter().filter(broken).map(|c| format!("「{}」", l.label(c))).collect();
    let wrong = if wrong.is_empty() || !s.note.is_empty() {
        String::new()
    } else {
        let tail = if l.broken(saved).is_empty() {
            "あるため、空欄で出ています"
        } else {
            "あります（直すと保存できます）"
        };
        format!("{}{}の式に誤りが{tail}", if s.refusing() { "保存していません。" } else { "" }, wrong.concat())
    };
    Vm {
        wrong,
        title: format!("表示列の設定（品質データ：{table}）"),
        chips: chips.map(|(c, w, n)| (c, format!("{w} {n}"), s.chip == c)).collect(),
        q: (!q.is_empty()).then(|| format!("「{q}」で絞り込み中（{}列中{}列）", all.len(), cols.len())),
        all: s.all_box(&cols, d.lot),
        lines: cols.iter().map(line).collect(),
        count: format!("{shown} / {} 列{picked}", all.len()),
        note,
        undo: s.can_undo(),
        half,
        detail: s.focus.as_ref().filter(|c| all.contains(c)).map(|c| {
            let mut x = detail(l, c, d);
            x.parts_note = s.parts_notes();
            x.parts = s.parts().map(|p| {
                let cols: Vec<String> = fx_cols(l, d.cols, d.lot, c).into_iter().map(|c| c.0).collect();
                let name = fcalc::KINDS.iter().find(|k| k.0 == p.spec.kind).map_or("", |k| k.1);
                (name, fcalc::sentence(&p.spec, &cols))
            });
            x.fresh = l.fresh(c, saved, d.cols);
            if x.fresh {
                x.look = look_word(&l.renamed(c, ""), c);
            }
            if let Some(t) = s.short(c) {
                x.fx.0 = "書きかけ".into();
                (x.calc.words, x.calc.mood) = (t, Mood::None);
            }
            x
        }),
        presets,
        preset: s.preset.clone(),
        ask: s.ask.is_some(),
    }
}

fn look_word(l: &Layout, c: &str) -> (String, bool) {
    l.look(c).map_or_else(|| ("自動".into(), false), |t| (t, true))
}

fn detail(l: &Layout, c: &str, d: Data) -> Detail {
    let vals: Vec<String> = d.rows.iter().map(|r| list::text(r, c)).filter(|t| !t.trim().is_empty()).collect();
    let made = l.made(c, d.cols);
    let wide = l.wide(c);
    let a = |k: &str| l.value()["aligns"][c][k].as_str().unwrap_or("").to_string();
    let part = if d.rows.len() < d.count { "読み込んだ行・" } else { "" };
    let n = |v: usize| num(v as f64);
    let calc = calc_of(l, c, d);
    let fx = match (made, calc.mood) {
        (false, Mood::None) => ("元の値のまま".to_string(), false),
        (true, Mood::None) => ("式を入れてください".into(), true),
        (_, Mood::Bad) => ("式に誤り".into(), true),
        _ if conv::used(&calc.expr).is_some() => (format!("変換表「{}」", conv::used(&calc.expr).unwrap_or("")), true),
        _ if l.maker(c).is_some() => (format!("ルール「{}」", l.maker(c).unwrap_or("")), true),
        (true, _) => ("式で作る列".into(), true),
        (false, _) => ("式で作り替え".into(), true),
    };
    Detail {
        parts: None,
        parts_note: Vec::new(),
        fresh: false,
        label: l.label(c).to_string(),
        made,
        lot: c == d.lot,
        have: format!("{} / {}（{part}空欄 {}）", n(vals.len()), n(d.rows.len()), n(d.rows.len() - vals.len())),
        kind: if l.maker(c).is_some() { "ルールで決まる値" } else { kind(&vals) },
        look: look_word(l, c),
        wide,
        wide_note: wide.note(),
        width: l.hand(c).map(|w| format!("{w:.0}")).unwrap_or_default(),
        data: a("data"),
        head: a("head"),
        fmt: Some(colfmt::summary(l.format(c))).filter(|t| !t.is_empty()).map_or_else(|| ("そのまま".into(), false), |t| (t, true)),
        format: format_of(
            l.format(c),
            d.rows.iter().map(|r| (list::text(r, c), l.shown(r, c))).filter(|t| !t.0.trim().is_empty()).collect(),
        ),
        read: l.reader(c).map_or_else(|| ("しない".into(), false), |n| (n.into(), true)),
        fx,
        calc,
        key: c.to_string(),
    }
}

/// 式の後ろに余りがあるとき、どの字の前で切れたか（そこまでは式として読める、いちばん長い頭を探す）と直し方。
pub fn hint(expr: &str) -> Option<String> {
    let cuts = expr.char_indices().map(|(i, _)| i).filter(|i| *i > 0).rev();
    let at = cuts.filter(|i| expr[*i..].starts_with(|c: char| !c.is_whitespace())).find(|i| {
        // 数・名前の途中では切らない
        let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || matches!(c, '.' | '_'));
        !(word(expr[..*i].chars().last()) && word(expr[*i..].chars().next())) && check(&expr[..*i]).is_ok()
    })?;
    let rest = expr[at..].trim_end();
    let end = match rest.chars().next()? {
        ')' => return Some("「)」が 1 つ多く付いています".into()),
        // 記号から始まる余りは、つなぐ記号の抜けではない
        c if !(c.is_alphanumeric() || matches!(c, '[' | '(' | '\'' | '"')) => return None,
        '[' => rest.find(']').map_or(rest.len(), |i| i + 1),
        _ => rest.find(|c: char| c.is_whitespace() || matches!(c, '[' | '(' | ')')).filter(|i| *i > 0).unwrap_or(rest.len()),
    };
    Some(format!("「{}」の前に、+ - * / などのつなぐ記号を入れてください", &rest[..end]))
}

/// 時間の差（datediff）だけの式の、答えの単位。
fn unit(f: &str) -> &'static str {
    let f = f.trim().replace('"', "'");
    if !f.starts_with("datediff(") || f.matches('(').count() != 1 {
        return "";
    }
    let last = f.rsplit(',').next().unwrap_or("").trim();
    [("'d')", "日"), ("'h')", "時間"), ("'m')", "分"), ("'s')", "秒")].iter().find(|u| u.0 == last).map_or("", |u| u.1)
}

fn calc_of(l: &Layout, c: &str, d: Data) -> Calc {
    let word = |k: &str| l.value()[k][c].as_str().unwrap_or("").to_string();
    let (expr, made) = (word("formulas"), l.made(c, d.cols));
    let names = l.value()["names"].as_object();
    let known = |x: &String| {
        x == "この列" && !made
            || d.cols.contains(x)
            || l.value()["formulas"].get(x).is_some()
            || names.into_iter().flatten().any(|(_, n)| n.as_str() == Some(x))
    };
    let list = |v: &[String]| v.iter().map(|x| format!("[{x}]")).collect::<Vec<_>>().join("・");
    let (words, mood) = match check(&expr) {
        _ if expr.trim().is_empty() && made => ("式を書くと、下に答えが出ます。例: [重量] / 1000".to_string(), Mood::None),
        _ if expr.trim().is_empty() => ("いまは元の値のまま。式を書くと、この列の値を作り替えます（[この列] は元の値）".into(), Mood::None),
        Err(e) => (e.message(), Mood::Bad),
        Ok(u) => {
            let lost: Vec<String> = u.iter().filter(|x| !known(x)).cloned().collect();
            match (lost.is_empty(), u.is_empty()) {
                (false, _) => (format!("{} という列がありません（空欄として計算します）", list(&lost)), Mood::Warn),
                (_, true) => ("使える式です（列は使っていません）".into(), Mood::Good),
                _ => (format!("使える式です（使っている列: {}）", list(&u)), Mood::Good),
            }
        }
    };
    let rows = d.rows.iter().take(if matches!(mood, Mood::Good | Mood::Warn) { TRIES } else { 0 });
    // 式が使う列の値（この列は、作り替える前の値。1 列だけなら名前は見出しに出す）
    let used = check(&expr).unwrap_or_default();
    let col = |x: &str| match x {
        "この列" => c.to_string(),
        x if d.cols.contains(&x.to_string()) => x.to_string(),
        x => names.into_iter().flatten().find(|(_, n)| n.as_str() == Some(x)).map_or(x, |(k, _)| k).to_string(),
    };
    let named = |x: &str| if col(x) == c { "元の値".to_string() } else { x.to_string() };
    let read = |r: &Value, x: &str| match col(x) {
        k if k == c => super::cell::words(super::made::before(r, c)),
        k => list::text(r, &k),
    };
    let gave = |r: &Value| match &used[..] {
        all if all.len() <= SPLIT => all.iter().map(|x| read(r, x)).collect(),
        // 列が多ければ値だけを並べる（列の名は、すぐ上の「使っている列」に同じ順で出ている）
        all => {
            let words = all.iter().map(|x| Some(read(r, x)).filter(|t| !t.is_empty()).unwrap_or("空欄".into()));
            vec![words.collect::<Vec<_>>().join("・")]
        }
    };
    let from_head =
        if used.len() <= SPLIT { used.iter().map(|x| named(x)).collect() } else { vec!["使った値（上の列の順）".into()] };
    let from = match (word("ruleCols"), l.value()["builds"][c].is_array()) {
        (r, _) if !r.is_empty() => format!("ルール「{r}」で作った列です。式を打ち直すと、ルールとのつながりが外れます"),
        (_, true) => "組み立てて作った式です。式を打ち直すと、組み立ての形では開けなくなります".into(),
        _ => String::new(),
    };
    let tries: Vec<(Vec<String>, String)> = rows.map(|r| (gave(r), list::text(r, c))).collect();
    // 読める式でも、答えが出ていなければ、そう言う
    let (words, mood) = if mood == Mood::Good && !tries.is_empty() && tries.iter().all(|t| t.1.trim().is_empty()) {
        (format!("式は読めましたが、先頭 {} 件の答えはどれも空欄です。使う列と条件を見直してください", tries.len()), Mood::Warn)
    } else {
        (words, mood)
    };
    Calc { unit: unit(&expr), words, mood, from_head, tries, from, users: l.users(c), expr }
}

/// 値の整え方の段。vals は元の値と、一覧に出る字（読み替えに当たれば、その字）。
fn format_of(f: &Value, vals: Vec<(String, String)>) -> Format {
    let word = |k: &str| f[k].as_str().unwrap_or("").to_string();
    let kind = f["kind"].as_str().unwrap_or("");
    let bad = vals.iter().filter(|v| !colfmt::reads(kind, &v.0)).count();
    let what = if kind == "number" { "数" } else { "日付" };
    let unread = match bad {
        0 => String::new(),
        n if n == vals.len() => format!("{what}に読める値が見つからないので、元の値のまま出します"),
        n => format!("読み込んだ {} 件のうち {} 件は{what}に読めないので、元の値のまま出します", num(vals.len() as f64), num(n as f64)),
    };
    let mut tries: Vec<(String, String)> = Vec::new();
    for v in vals {
        if tries.len() < TRIES && tries.iter().all(|t| t.0 != v.0) {
            tries.push(v);
        }
    }
    // 読める日付が無い列は、形の字だけを見せる
    let day = tries.iter().find_map(|t| colfmt::parse(&t.0));
    Format {
        kind: word("kind"),
        decimals: colfmt::decimals(f).map(|n| n.to_string()).unwrap_or_default(),
        thousands: f["thousands"] == true,
        pattern: Some(word("pattern")).filter(|p| !p.is_empty()).unwrap_or_else(|| colfmt::PATTERNS[0].into()),
        patterns: colfmt::PATTERNS.iter().map(|p| (*p, day.map(|t| colfmt::date_text(t, p)).unwrap_or_default())).collect(),
        prefix: word("prefix"),
        suffix: word("suffix"),
        tries,
        unread,
    }
}

/// 式に入れられる列: 式での名と、添える元の名（作り替える元の列は、作り替える前の値が先頭）。
pub fn fx_cols(l: &Layout, names: &[String], lot: &str, own: &str) -> Vec<(String, String)> {
    let me = (!l.made(own, names)).then(|| ("この列".to_string(), "作り替える前の値".to_string()));
    let rest = l.arranged(names, lot).into_iter().filter(|c| c != own);
    let one = |c: String| {
        let name = l.label(&c).to_string();
        let note = if name == c { String::new() } else { c };
        (name, note)
    };
    me.into_iter().chain(rest.map(one)).collect()
}

/// 式の形の始まりの組み立て。形に向く列を入れ、条件は先頭の行の値を境にする（入れてすぐ、答えの出方が見えるように）。cols は (名前, 値を読む列)。
pub fn begun(form: &str, cols: Vec<(String, String)>, rows: &[Value]) -> Spec {
    let cols = suited(form, cols, rows);
    let names: Vec<String> = cols.iter().map(|c| c.0.clone()).collect();
    let mut spec = fcalc::blank(form, &names);
    let first = cols.first().and_then(|c| rows.iter().map(|r| list::text(r, &c.1)).find(|t| !t.trim().is_empty()));
    if let ("if", Some(v)) = (form, &first) {
        // 数は、先頭の値を切りのよい数（いちばん上の桁だけ）に下げた境目から
        let num = v.trim().parse::<f64>().ok().filter(|n| n.is_finite());
        if num.is_some() {
            spec.cmp = ">=".into();
        }
        let v = match num {
            Some(n) if n >= 10. => (n / 10f64.powf(n.log10().floor())).floor() * 10f64.powf(n.log10().floor()),
            _ => 0.,
        };
        let v = if v > 0. { v.to_string() } else { first.unwrap_or_default().trim().to_string() };
        (spec.terms[1], spec.terms[3]) = (Term::val(&v), Term::val("×"));
    }
    spec
}

/// 形に向く列を前に並べる（計算・丸め・条件は数、時間の差は日付。ほかの形は並びのまま）。
fn suited(form: &str, cols: Vec<(String, String)>, rows: &[Value]) -> Vec<(String, String)> {
    let want = match form {
        "calc" | "round" | "if" => "数値",
        "span" => "日付",
        _ => "",
    };
    let fits = |c: &str| {
        let vals: Vec<String> = rows.iter().take(SEEN).map(|r| list::text(r, c)).filter(|t| !t.trim().is_empty()).collect();
        kind(&vals).starts_with(want)
    };
    let (mut yes, no): (Vec<_>, Vec<_>) = cols.into_iter().partition(|(_, c)| want.is_empty() || fits(c));
    yes.extend(no);
    yes
}

/// 値の種類の見立て（8 割を超えて日付・数なら、そう言う）。
fn kind(vals: &[String]) -> &'static str {
    let most = |n: usize| n * 10 >= vals.len() * 8;
    let dates = vals.iter().filter(|v| dated(v)).count();
    let nums = vals.iter().filter(|v| !dated(v) && v.replace(',', "").trim().parse::<f64>().is_ok_and(f64::is_finite)).count();
    match () {
        _ if vals.is_empty() => "値がありません",
        _ if most(dates) => "日付らしい値が多い",
        _ if most(nums) => "数値らしい値が多い",
        _ => "文字が多い",
    }
}

/// 日付・時刻の形か（今の画面の parseDateTime と同じ形: 2026/1/2・26-01-02・20260102・12:34。後ろに時刻が付いてもよい）。
fn dated(v: &str) -> bool {
    let v = v.trim();
    let (day, time) = v.split_once([' ', 'T']).map_or((v, None), |(a, b)| (a, Some(b.trim_start())));
    let clock = |t: &str| {
        let p: Vec<&str> = t.split(':').collect();
        let two = |x: &&str| x.len() == 2 && x.bytes().all(|b| b.is_ascii_digit());
        (2..=3).contains(&p.len()) && matches!(p[0].len(), 1 | 2) && p[0].bytes().all(|b| b.is_ascii_digit()) && p[1..].iter().all(two)
    };
    if time.is_none() && clock(day) {
        return true;
    }
    let digits = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
    let (y, m, dd) = if digits(day) && day.len() == 8 {
        (&day[..4], &day[4..6], &day[6..])
    } else {
        let p: Vec<&str> = day.trim_end_matches('日').split(['/', '-', '.', '年', '月']).collect();
        let [y, m, dd] = p[..] else { return false };
        (y, m, dd)
    };
    let short = |t: &str| digits(t) && t.len() <= 2;
    let ok = matches!(y.len(), 2 | 4) && digits(y) && short(m) && short(dd);
    let (m, dd): (u32, u32) = (m.parse().unwrap_or(0), dd.parse().unwrap_or(0));
    ok && (1..=12).contains(&m) && (1..=31).contains(&dd) && time.is_none_or(clock)
}

/// 左の一覧の右クリックで直すこと。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub enum RowAct {
    Hide(Vec<String>, bool),
    Rename(String),
    Move(Vec<String>, Spot),
    Reset(String),
    /// 作り方の段を開く・この列を読む列を右に作る・複製・作った列を消す・式を外す
    Fx(String),
    New(String),
    Copy(String),
    Drop(Vec<String>),
    Clear(String),
}

/// 作った列を消す項目（cs が空なら、消せない訳を添えて押せない形）。
fn drop_item(cs: Vec<String>, many: bool) -> Row<RowAct> {
    let words = if many && !cs.is_empty() { format!("作った列を削除（{}）", cs.len()) } else { "この列を削除".into() };
    let none = cs.is_empty();
    let mut i = Item::new("🗑", if none && many { "作った列を削除".into() } else { words }, RowAct::Drop(cs)).key("Delete");
    i.danger = !none;
    Row::Item(i.off(none).why("元データの列は消せません。「隠す」で一覧から外せます"))
}

/// 右クリックの面（2 つ以上選んでいて、その中の行なら、まとめての操作）。
pub fn menu(s: &State, c: &str, x: f32, y: f32, d: Data) -> Menu<RowAct> {
    let (l, hidden) = (&s.draft, s.draft.list("hidden"));
    let is_hidden = |c: &str| c != d.lot && hidden.contains(&c);
    let item = |icon: &str, words: String, key: &str, off: bool, why: &str, act: RowAct| {
        Row::Item(Item::new(icon, words, act).key(key).off(off).why(why))
    };
    let group = |t: &str| Row::Group(t.to_string());
    let go = |cs: &[String], to: Spot| RowAct::Move(cs.to_vec(), to);
    let made = |rows, head| Menu { head, panel: String::new(), rows, x, y, more: false };
    if s.sel.contains(c) && s.sel.len() > 1 {
        let cs = s.targets(d);
        let hid = cs.iter().filter(|k| is_hidden(k)).count();
        let shown = cs.iter().filter(|k| *k != d.lot).count() - hid;
        let tail = |n: usize| if n > 0 { format!("（{n}）") } else { String::new() };
        let head = format!("{} 列を選んでいます", cs.len());
        let rows = vec![
            group("表示"),
            item("＋", format!("選んだ列をすべて出す{}", tail(hid)), "", hid == 0, "", RowAct::Hide(cs.clone(), false)),
            item("－", format!("選んだ列をすべて隠す{}", tail(shown)), "", shown == 0, "", RowAct::Hide(cs.clone(), true)),
            group("並び"),
            item("↥", "いちばん上へ".into(), "", false, "", go(&cs, Spot::Top)),
            item("↧", "いちばん下へ".into(), "", false, "", go(&cs, Spot::Bottom)),
            Row::Sep,
            drop_item(cs.iter().filter(|c| l.made(c, d.cols)).cloned().collect(), true),
        ];
        return made(rows, head);
    }
    let (made_col, lot, hid) = (l.made(c, d.cols), c == d.lot, is_hidden(c));
    let one = [c.to_string()];
    let ord = l.ordered(d.cols, d.lot);
    let i = ord.iter().position(|x| x == c).unwrap_or(0);
    let (top, end) = (i == 0, i + 1 >= ord.len());
    let changed = l.changes(c, made_col).iter().any(|t| !t.starts_with("作り方"));
    let why = if lot { "ロット番号の列は押して検索するので、隠せません" } else { "" };
    let (icon, words) = if hid { ("＋", "一覧に出す") } else { ("－", "一覧から隠す") };
    let fx = l.value()["formulas"][c].as_str().is_some_and(|f| !f.trim().is_empty());
    let write = match (fx, made_col) {
        (true, _) => "式を直す",
        (_, true) => "式を書く",
        _ => "式で値を作り替える",
    };
    let mut rows = vec![
        group("表示"),
        item(icon, words.into(), "", lot, why, RowAct::Hide(one.to_vec(), !hid)),
        item("✎", "表示名を変える".into(), "F2", false, "", RowAct::Rename(c.into())),
        group("並び"),
        item("↥", "いちばん上へ".into(), "", top, "", go(&one, Spot::Top)),
        item("↑", "1 つ上へ".into(), "Alt+↑", top, "", go(&one, Spot::Up)),
        item("↓", "1 つ下へ".into(), "Alt+↓", end, "", go(&one, Spot::Down)),
        item("↧", "いちばん下へ".into(), "", end, "", go(&one, Spot::Bottom)),
        group("作る・整える"),
        item("ƒ", write.into(), "", false, "", RowAct::Fx(c.into())),
        item("＋", "この列から新しい列を作る".into(), "", false, "", RowAct::New(c.into())),
        item("↺", "見せ方・整え方を戻す".into(), "", !changed, "変えていません", RowAct::Reset(c.into())),
    ];
    if made_col {
        rows.insert(rows.len() - 1, item("⧉", "この列を複製".into(), "", false, "", RowAct::Copy(c.into())));
    }
    rows.push(Row::Sep);
    rows.push(if fx && !made_col {
        item("⌫", "式を外す（元の値に戻す）".into(), "", false, "", RowAct::Clear(c.into()))
    } else {
        drop_item(if made_col { one.to_vec() } else { Vec::new() }, false)
    });
    made(rows, format!("{}{}", l.label(c), if made_col { "（作った列）" } else { "" }))
}

/// 面の項目を、キーで 1 つ動かした先（n は押せる項目の数。動かすキーでなければ None）。
pub fn step(n: usize, at: Option<usize>, key: &str) -> Option<usize> {
    let last = n.checked_sub(1)?;
    match (key, at) {
        ("home", _) | ("down", None) => Some(0),
        ("end", _) | ("up", None | Some(0)) => Some(last),
        ("down", Some(i)) => Some((i + 1) % n),
        ("up", Some(i)) => Some(i - 1),
        _ => None,
    }
}

/// 窓の置き場（左・上・幅・高さ）。
pub type Rect = (f32, f32, f32, f32);
/// 幅と高さの下限。
pub const LEAST: (f32, f32) = (820., 460.);

/// 出すときの置き場: 覚えた所（無ければ真ん中の上寄り）。見出しの帯（top より上）を覆わず、画面に収める。
pub fn place(kept: &Value, screen: (f32, f32), top: f32) -> Rect {
    let n = |k: &str| kept[k].as_f64().map(|v| v as f32);
    let r = match (n("x"), n("y"), n("w"), n("h")) {
        (Some(x), Some(y), Some(w), Some(h)) if w >= LEAST.0 && h >= LEAST.1 => Some((x, y, w, h)),
        _ => None,
    };
    let floor = top + 8.;
    let w = r.map_or(1240., |r| r.2).min(screen.0 - 24.);
    let room = screen.1 - floor - 12.;
    let h = r.map_or(780., |r| r.3).min(room).max(LEAST.1.min(room));
    let x = r.map_or((screen.0 - w) / 2., |r| r.0).min(screen.0 - w - 12.).max(12.);
    let y = r.map_or(40., |r| r.1).min(screen.1 - h - 12.).max(floor);
    (x, y, w, h)
}

/// 画面が小さくなったときの置き場（つかめる所と、大きさを画面の中に残す）。
pub fn inside((x, y, w, h): Rect, screen: (f32, f32), top: f32) -> Rect {
    let (w, h) = (w.min(screen.0), h.min(screen.1 - top));
    (x.min(screen.0 - w).max(0.), y.min(screen.1 - h), w, h)
}

/// 浮く窓を動かせる範囲: 画面の大きさ・上の端・いちばん小さい大きさ・吸い付く線（画面の端と、ほかの窓の辺）。
pub struct Frame {
    screen: (f32, f32),
    top: f32,
    least: (f32, f32),
    xs: Vec<f32>,
    ys: Vec<f32>,
}

impl Frame {
    pub fn new(screen: (f32, f32), top: f32, least: (f32, f32)) -> Self {
        Self { screen, top, least, xs: vec![0., screen.0], ys: vec![top, screen.1] }
    }

    /// ほかの窓の辺へも吸い付く。
    pub fn beside(mut self, others: impl Iterator<Item = Rect>) -> Self {
        for (x, y, w, h) in others {
            self.xs.extend([x, x + w]);
            self.ys.extend([y, y + h]);
        }
        self
    }
}

/// つかんだ所（窓の頭なら動かす・縁なら大きさ）で、指が (dx, dy) 動いた後の置き場。線へは 8 で吸い付く。
pub fn dragged(r: Rect, edge: &str, (dx, dy): (f32, f32), f: &Frame) -> Rect {
    let (mut x, mut y, mut w, mut h) = r;
    let (screen, top, least, xs, ys) = (f.screen, f.top, f.least, &f.xs, &f.ys);
    let far = |v: f32| move |e: &f32| (e - v).abs();
    let stick = |v: f32, ends: &[f32]| {
        let near = ends.iter().copied().filter(|e| far(v)(e) <= 8.);
        near.min_by(|a, b| far(v)(a).total_cmp(&far(v)(b))).unwrap_or(v)
    };
    if edge == "move" {
        let near = |at: f32, len: f32, ends: &[f32]| match stick(at, ends) {
            v if v != at => v,
            _ => stick(at + len, ends) - len,
        };
        x = near(x + dx, w, xs).clamp(0., screen.0 - 80.);
        y = near(y + dy, h, ys).clamp(top, (screen.1 - 40.).max(top));
        return (x, y, w, h);
    }
    let (right, foot) = (x + w, y + h);
    if edge.contains('e') {
        w = (stick(right + dx, xs) - x).max(least.0);
    }
    if edge.contains('s') {
        h = (stick(foot + dy, ys) - y).max(least.1);
    }
    if edge.contains('w') {
        x = stick(x + dx, xs).min(right - least.0).max(0.);
        w = right - x;
    }
    if edge.contains('n') {
        y = stick(y + dy, ys).min(foot - least.1).max(top);
        h = foot - y;
    }
    (x, y, w, h)
}

/// 縦の送り棒（溝の長さは見える高さ）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Roll {
    see: f32,
    more: f32,
    /// つまみの上の端と長さ
    pub at: f32,
    pub thumb: f32,
}

impl Roll {
    /// see は見える高さ、more は見えていない残り、by は送った量（送る物が無ければ None）。
    pub fn of(see: f32, more: f32, by: f32) -> Option<Self> {
        let thumb = (see * see / (see + more)).max(32.);
        (see > thumb && more > 0.5).then(|| Self { see, more, at: (by / more).clamp(0., 1.) * (see - thumb), thumb })
    }

    /// つまみの上の端を at に置いたときの、送る量。
    pub fn offset(self, at: f32) -> f32 {
        (at / (self.see - self.thumb)).clamp(0., 1.) * self.more
    }
}

/// 引いている行の置き場: 指の下の行（鍵・上の端・高さ）と、その下半分か。
pub fn drop_line<'a>(lines: impl Iterator<Item = (&'a str, f32, f32)>, y: f32) -> Option<(&'a str, bool)> {
    let mut last = None;
    for (k, top, h) in lines {
        if y < top + h {
            return Some((k, y > top + h / 2.));
        }
        last = Some((k, true));
    }
    last
}

/// 打った幅（数でなければ None。範囲に丸める）。
pub fn typed_width(t: &str) -> Option<f32> {
    t.trim().parse::<f32>().ok().filter(|w| w.is_finite() && *w > 0.).map(hand_width)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cols(t: &str) -> Vec<String> {
        t.split(' ').filter(|c| !c.is_empty()).map(str::to_string).collect()
    }
    fn lay(v: Value) -> Layout {
        Layout::from_value(v)
    }
    fn data<'a>(cols: &'a [String], rows: &'a [Value]) -> Data<'a> {
        Data { cols, lot: "lot", rows, count: rows.len() }
    }

    #[test]
    fn several_columns_move_together() {
        let (c, l) = (cols("lot a b c d e"), lay(json!({"hidden": ["c"]})));
        let go = |m: &[&str], to: Spot| l.placed(&c, "lot", m, &to).map(|l| l.ordered(&c, "lot").join(" "));
        let some = |t: &str| Some(t.to_string());
        assert_eq!(go(&["d", "b"], Spot::Top), some("b d lot a c e"));
        assert_eq!(go(&["b", "d"], Spot::Bottom), some("lot a c e b d"));
        // 1 つ上へ・下へは、離れて選んだ列も寄せて動かす（今の画面と同じ）
        assert_eq!(go(&["b", "d"], Spot::Up), some("lot b d a c e"));
        assert_eq!(go(&["b", "c"], Spot::Down), some("lot a d b c e"));
        assert_eq!(go(&["a"], Spot::By("d".into(), true)), some("lot b c d a e"));
        // 端・自分の隣・知らない列では動かない
        assert_eq!(go(&["lot"], Spot::Up), None);
        assert_eq!(go(&["e"], Spot::Down), None);
        assert_eq!(go(&["a"], Spot::By("b".into(), false)), None);
        assert_eq!(go(&["a"], Spot::By("a".into(), true)), None);
        assert_eq!(go(&["無い"], Spot::Top), None);
    }

    #[test]
    fn looks_are_kept_reset_and_compared() {
        let (c, l) = (cols("lot a b"), lay(json!({"formulas": {"z": "1"}, "rules": {"a": "色"}})));
        let long = "あ".repeat(50);
        assert_eq!(l.renamed("a", &long).label("a").chars().count(), 40);
        let named = l.renamed("a", " 板厚 ").widened("a", Wide::Manual, 88.4).aligned("a", "data", "right").aligned("a", "head", "follow");
        assert_eq!((named.label("a"), named.wide("a"), named.hand("a")), ("板厚", Wide::Manual, Some(88.)));
        assert_eq!(named.look("a").as_deref(), Some("表示名「板厚」・幅 88px・揃え 右・見出し データに合わせる"));
        assert_eq!(named.changes("a", false).last().map(String::as_str), Some("読み替え（「色」）"));
        let fixed = named.widened("a", Wide::Locked, 1.);
        assert_eq!((fixed.wide("a"), fixed.hand("a"), fixed.fitted(&c).1), (Wide::Locked, Some(88.), 0));
        assert_eq!(fixed.widened("a", Wide::Auto, 1.).wide("a"), Wide::Auto);
        assert_eq!((named.fitted(&c).1, named.fitted(&c).0.hand("a")), (1, None));
        // 同じ値を入れ直しただけなら、違わない
        let mut s = State::open(l.clone(), data(&c, &[]), None);
        assert!(!s.dirty(&l));
        s.draft = l.renamed("a", "x").renamed("a", "a").aligned("a", "head", "left").aligned("a", "head", "");
        assert!(!s.dirty(&l));
        s.draft = l.renamed("a", "x");
        assert!(s.dirty(&l));
        // 1 列を戻す・既定に戻す: 作った列は残る
        assert_eq!(fixed.plain_col("a").value()["rules"], json!({}));
        assert_eq!(fixed.plain_col("a").wide("a"), Wide::Auto);
        let all = fixed.veiled(&["b", "lot"], "lot", true);
        assert_eq!(all.value()["hidden"], json!(["b"]));
        assert_eq!((all.cleared().value()["hidden"].clone(), all.cleared().value()["formulas"].clone()), (json!([]), json!({"z": "1"})));
    }

    #[test]
    fn the_list_is_narrowed_and_selected() {
        let (c, rows) = (cols("lot a b c"), [json!({"a": " "}), json!({"a": "7", "b": "2026/10/2 8:05"})]);
        let d = data(&c, &rows);
        let l = lay(json!({"hidden": ["b"], "names": {"c": "ABC"}, "formulas": {"z": "1"}}));
        let mut s = State::open(l.clone(), d, Some("無い"));
        assert_eq!(s.focus.as_deref(), Some("lot"));
        let names = |s: &State| view(s, &l, "表", vec![], d).chips.into_iter().map(|c| c.1).collect::<Vec<_>>().join(" ");
        assert_eq!(names(&s), "すべて 5 元データ 4 計算・操作 1 表示中 4 非表示中 1");
        s.chip = Chip::Calc;
        assert_eq!(s.listed(d), cols("z"));
        (s.chip, s.q) = (Chip::All, " abC ".into());
        assert_eq!(s.listed(d), cols("c"));
        assert_eq!(view(&s, &l, "表", vec![], d).q.as_deref(), Some("「abC」で絞り込み中（5列中1列）"));
        s.q.clear();
        s.press("a", false, false, d);
        s.press("c", false, true, d);
        assert_eq!(s.targets(d), cols("a b c"));
        // 選んだ行を押しても選びは崩れない・Ctrl で外す
        s.press("b", false, false, d);
        s.press("b", true, false, d);
        assert_eq!(s.targets(d), cols("a c"));
        let vm = view(&s, &l, "表", vec![], d);
        assert_eq!(vm.count, "4 / 5 列／ 2列を選択中（そのままドラッグでまとめて移動）");
        assert_eq!((vm.lines[1].sample.as_deref(), vm.lines[3].sample.as_deref()), (Some("7"), None));
        assert_eq!((vm.lines[2].shown, vm.lines[4].made, vm.all), (false, true, (false, true)));
        let b = vm.detail.unwrap();
        assert_eq!((b.key.as_str(), b.have.as_str(), b.kind), ("b", "1 / 2（空欄 1）", "日付らしい値が多い"));
        // まとめて出す → もう一度で隠す（ロット番号は残る）
        s.all(d);
        assert_eq!(s.draft.hidden(&c, "lot"), cols(""));
        s.all(d);
        assert_eq!(s.draft.visible(&c, "lot"), cols("lot"));
        // 絞って見えない列は、まとめて動かす相手にしない
        s.q = "abc".into();
        assert_eq!(s.targets(d), cols("c"));
        assert_eq!(view(&s, &l, "表", vec![], d).count, "1 / 5 列");
    }

    #[test]
    fn columns_are_made_copied_and_dropped() {
        let c = cols("lot a b");
        let d = data(&c, &[]);
        let l = lay(json!({"names": {"a": "重さ"}, "formulas": {"計算列": "1"}, "formats": {"計算列": {"kind": "number"}}}));
        let mut s = State::open(l, d, Some("a"));
        (s.q, s.chip) = ("重".into(), Chip::Src);
        s.add("計算列", "", None, None, d);
        assert_eq!((s.listed(d), s.focus.as_deref()), (cols("lot a 計算列2 b 計算列"), Some("計算列2")), "右に出している列のすぐ右");
        assert_eq!(s.step, Some(Step::Made));
        s.draft = s.draft.written("計算列2", "[重さ] * 2", &c);
        s.add("写し", "[計算列2]", Some("計算列"), Some("計算列"), d);
        assert_eq!(s.draft.value()["formats"]["写し"], json!({"kind": "number"}));
        assert_eq!(s.draft.users("a"), ["計算列2"], "表示名で書いた式も数える");
        s.drop_made(&cols("計算列2 a"), d);
        assert_eq!(s.listed(d), cols("lot a b 計算列 写し"), "元のデータの列は消さない");
        assert_eq!((s.focus.as_deref(), s.draft.value()["order"].clone()), (Some("b"), json!(["lot", "a", "b", "計算列", "写し"])));
        assert!(s.note.contains("「写し」の式が使っていた"), "{}", s.note);
    }

    /// 知らせている操作だけを、1 回で戻す（下書き・選び・右の札とも。別の知らせに替わったら戻さない）
    #[test]
    fn the_announced_change_can_be_undone_once() {
        let c = cols("lot a b");
        let d = data(&c, &[]);
        let mut s = State::open(lay(json!({"names": {"a": "重さ"}})), d, Some("a"));
        s.add("計", "[a]", None, None, d);
        s.drop_made(&cols("計"), d);
        assert!(s.can_undo());
        s.undo();
        assert_eq!((s.focus.as_deref(), s.draft.value()["formulas"]["計"].as_str()), (Some("計"), Some("[a]")));
        assert_eq!((s.note.as_str(), s.can_undo()), ("元に戻しました", false));
        s.reset();
        assert_eq!((s.draft.label("a"), s.can_undo()), ("a", true));
        s.undo();
        assert_eq!(s.draft.label("a"), "重さ");
        s.reset();
        s.press("b", false, false, d);
        s.undo();
        assert_eq!((s.draft.label("a"), s.focus.as_deref()), ("a", Some("b")), "次の操作の後は、古い戻しが効かない");
    }

    /// 引数を書いている途中は、誤りと言わずに、あと幾つ要るかを言う（欄を出たら誤り）。誤りのある式は保存の前に開く
    #[test]
    fn a_formula_being_written_is_not_called_broken() {
        let c = cols("lot a b");
        let (saved, old) = (lay(json!({})), lay(json!({"formulas": {"z": "[a"}})));
        let mut s = State::open(lay(json!({"formulas": {"z": "split([a])"}})), data(&c, &[]), Some("z"));
        let seen = |s: &State| {
            let v = view(s, &saved, "仕掛", vec![], data(&c, &[]));
            let d = v.detail.unwrap();
            (d.calc.words, d.calc.mood, v.lines.last().unwrap().bad, v.wrong)
        };
        s.writing = true;
        assert_eq!(seen(&s), ("かっこの中に、あと 2 つ入れてください".into(), Mood::None, false, String::new()));
        s.writing = false;
        assert_eq!((seen(&s).1, seen(&s).2, seen(&s).3.contains("直すと保存できます")), (Mood::Bad, true, true));
        s.only("a");
        assert!(s.halted(&saved) && s.focus.as_deref() == Some("z"));
        assert!(seen(&s).3.starts_with("保存していません。"));
        s.writing = true;
        assert_eq!(seen(&s).1, Mood::Bad, "欄に打ち込む形のまま保存を押しても、断りを出す");
        s.writing = false;
        s.draft = s.draft.written("z", "split([b])", &c);
        assert!(seen(&s).3.starts_with("「z」"), "直し始めたら、断ったことは言わない");
        s.draft = old.clone();
        assert!(!s.halted(&old), "前から誤りのある式は、ほかの直しの保存を止めない");
        let hint = |t: &str| hint(t).unwrap_or_default();
        assert_eq!(hint("[重量] 1000"), "「1000」の前に、+ - * / などのつなぐ記号を入れてください");
        assert!(hint("[重量] [板幅] + 1").starts_with("「[板幅]」の前に"));
        assert_eq!((hint("([重量] + 1))"), hint("[重量] +")), ("「)」が 1 つ多く付いています".into(), String::new()));
        assert_eq!((unit("datediff([a], [b], 'm')"), unit("datediff([a], [b], 'm') / 60"), unit("[a]")), ("分", "", ""));
        assert_eq!((missing("left(1, 2, 3)"), missing("1 2")), (None, None));
        assert!(missing("mid(1)").unwrap().contains("あと 1 つ") && missing("[a").unwrap().contains(']') && missing("'a").is_some());
        assert!(missing("1 +").unwrap().contains("続き") && missing("round(1, 2").unwrap().contains(')'));
    }

    /// 作った列に付けた名前は、保存するときに列の名になる（使われている名・式に書けない名・ほかの覚えが使う列は、表示名のまま）
    #[test]
    fn a_new_column_is_saved_under_its_name() {
        let c = cols("lot a b");
        let l = lay(json!({
            "formulas": {"x": "[a]", "y": "[x] + 1", "z": "1", "w": "2"},
            "names": {"x": "トン", "y": "a", "z": "[だめ]", "w": "使う"},
            "order": ["lot", "x", "a"], "formats": {"x": {"kind": "number"}}, "hidden": ["x"],
        }));
        let (out, moved) = l.settled(&lay(json!({})), &c, |c| c == "w");
        assert_eq!(moved, [("x".to_string(), "トン".to_string())]);
        let v = out.value();
        assert_eq!(v["formulas"], json!({"トン": "[a]", "y": "[トン] + 1", "z": "1", "w": "2"}));
        assert_eq!(
            (&v["order"], &v["hidden"], &v["formats"]["トン"]),
            (&json!(["lot", "トン", "a"]), &json!(["トン"]), &json!({"kind": "number"}))
        );
        assert_eq!(v["names"], json!({"y": "a", "z": "[だめ]", "w": "使う"}));
        assert!(l.settled(&l, &c, |_| false).1.is_empty(), "保存してある列の名は替えない");
    }

    /// 部品の文と式の欄はいつも同じ式を指す。手で直した式には、部品を出さない
    #[test]
    fn a_new_column_takes_the_name_of_its_rule() {
        let c = cols("lot a b");
        let l = lay(json!({"formulas": {"計算列": ""}, "ruleCols": {"計算列": "区分"}}));
        let named = |l: &Layout, rule: &str, saved: &Layout| {
            let mut s = State::open(l.clone(), data(&c, &[]), Some("計算列"));
            s.named_after(rule, saved, data(&c, &[]));
            s.draft.label("計算列").to_string()
        };
        let none = Layout::default();
        assert_eq!(named(&l, "区分", &none), "区分");
        assert_eq!(named(&l, "区分", &l), "計算列", "保存した列の名は替えない");
        assert_eq!(named(&l.renamed("計算列", "手で付けた名"), "区分", &none), "手で付けた名");
        let same = lay(json!({"formulas": {"計算列": ""}, "ruleCols": {"計算列": "a"}}));
        assert_eq!(named(&same, "a", &none), "計算列", "同じ名の列があれば付けない");
    }

    #[test]
    fn a_rule_turns_into_the_same_formula() {
        let c = cols("lot a b");
        let l = lay(json!({"rules": {"a": "重さ"}}));
        let mut s = State::open(l.clone(), data(&c, &[]), Some("a"));
        s.formulated("if([この列] = '1', '重い', [この列])", "入れました".into(), data(&c, &[]));
        let v = s.draft.value();
        assert_eq!(
            (s.draft.reader("a"), &v["formulas"]["a"]),
            (None, &json!("if([この列] = '1', '重い', [この列])")),
            "二重に読み替えない"
        );
        assert_eq!((s.step, s.note.as_str()), (Some(Step::Made), "入れました"));
        s.undo();
        assert!(s.draft == l, "1 回で元のルールに戻る");
    }

    #[test]
    fn parts_and_the_formula_stay_together() {
        let c = cols("lot a b");
        let l = lay(json!({"formulas": {"z": ""}}));
        let mut s = State::open(l, data(&c, &[]), Some("z"));
        let put = |s: &mut State, t: Option<String>| s.draft = s.draft.written("z", &t.unwrap(), &cols("lot a b"));
        let calc = || begun("calc", vec![("a".into(), "a".into()), ("b".into(), "b".into())], &[]);
        let t = s.compose(calc(), ("2 * ".into(), String::new()));
        assert_eq!(t.as_deref(), Some("2 * ([a] + [b])"), "計算の途中に入れた計算は先に決まる");
        put(&mut s, t);
        let t = s.recompose(fcalc::add_term);
        assert_eq!(t.as_deref(), Some("2 * ([a] + [b])"), "足したばかりの空の項は、答えを変えない");
        assert_eq!(s.parts().unwrap().spec.terms.len(), 3);
        let t = s.compose(fcalc::blank("cut", &c), ("x".into(), "y".into()));
        assert_eq!(t.as_deref(), Some("2 * left([lot], 2)"), "形を替えると、同じ所の部品だけ替わる");
        put(&mut s, t);
        assert_eq!(s.recompose(|_| {}), None, "変わらなければ書かない");
        assert_eq!(view(&s, &s.draft, "仕掛", vec![], data(&c, &[])).detail.unwrap().parts.unwrap().0, "文字を取り出す");
        put(&mut s, Some("2 * left([lot], 3)".into()));
        assert!(s.parts().is_none() && s.recompose(fcalc::add_term).is_none(), "手で直したら、組み立ては外れる");
        assert_eq!(s.compose(calc(), Default::default()).as_deref(), Some("[a] + [b]"), "外れた後は、字を打つ所に差し込む");
    }

    /// 式の形は、形に向く列と値で始まる。答えが全部空なら、そう言う
    #[test]
    fn a_form_starts_with_columns_that_fit() {
        let rows = [json!({"lot": "L1", "a": 7, "t": "2026/1/2", "u": "2026/1/3"}), json!({"lot": "L2", "a": 3, "t": "2026/1/2", "u": ""})];
        let all = || ["lot", "a", "t", "u"].map(|c| (c.to_string(), c.to_string())).to_vec();
        let eg = |form: &str, cols, rows: &[Value]| fcalc::build(&begun(form, cols, rows));
        assert_eq!(eg("if", all(), &rows), "if([a] >= 7, '○', '×')");
        assert_eq!(eg("if", all(), &[json!({"a": "3705.3"})]), "if([a] >= 3000, '○', '×')", "境目は切りのよい数");
        assert!(eg("span", all(), &rows).contains("[t], [u]"));
        assert!(eg("round", all(), &rows).contains("[a]"));
        assert!(eg("cut", all(), &rows).contains("[lot]"));
        let c = cols("lot a t u");
        let d = detail(&lay(json!({"formulas": {"z": "[a] + [t]"}})), "z", data(&c, &rows));
        assert_eq!(
            (d.calc.mood, d.calc.from_head, d.calc.tries[0].0.clone()),
            (Mood::Warn, cols("a t"), vec!["7".to_string(), "2026/1/2".to_string()])
        );
    }

    /// 作った列へ替えたら式が見え、元の列へ戻したら見せ方が見える。値の整え方は開いたまま
    #[test]
    fn the_step_that_opens_fits_the_column() {
        let c = cols("lot a");
        let mut s = State::open(lay(json!({"formulas": {"z": "[a]"}})), data(&c, &[]), Some("z"));
        assert_eq!(s.step, Some(Step::Made));
        let go = |s: &mut State, to: &str| {
            let was = s.focus.clone();
            s.only(to);
            s.turned(was.as_deref(), data(&c, &[]));
            s.step
        };
        assert_eq!((go(&mut s, "a"), go(&mut s, "z")), (Some(Step::Look), Some(Step::Made)));
        s.step = Some(Step::Fmt);
        assert_eq!((go(&mut s, "a"), go(&mut s, "z")), (Some(Step::Fmt), Some(Step::Fmt)));
        s.only("a");
        s.step = Some(Step::Made);
        assert_eq!(go(&mut s, "lot"), Some(Step::Made), "同じ種類の列の間では替えない");
    }

    /// 誤りのある列は左の並びでも分かり、作り替えた列には印が付く
    #[test]
    fn broken_and_rewritten_columns_are_marked_in_the_lines() {
        let c = cols("lot a b");
        let l = lay(json!({"formulas": {"z": "[a", "a": "[この列] * 2", "b": " "}}));
        let mut s = State::open(l.clone(), data(&c, &[]), None);
        let v = view(&s, &l, "仕掛", vec![], data(&c, &[]));
        let marks: Vec<_> = v.lines.iter().map(|x| (x.key.as_str(), x.over, x.bad)).collect();
        assert_eq!(marks, [("lot", false, false), ("a", true, false), ("b", false, false), ("z", false, true)]);
        assert!(v.wrong.contains("「z」") && !v.undo);
        s.fit(data(&c, &[]));
        let v = view(&s, &l, "仕掛", vec![], data(&c, &[]));
        assert!(v.undo && v.wrong.is_empty(), "操作の知らせと戻すボタンを、断りで隠さない");
    }

    #[test]
    fn the_making_step_reads_the_formula() {
        let c = cols("lot a b");
        let rows = [json!({"lot": "1", "a": 7})];
        let l = lay(json!({"formulas": {"z": "[a] + [無い]", "y": "[a", "x": ""}, "builds": {"z": [{}]}, "ruleCols": {"y": "色"}}));
        let at = |c: &str, l: &Layout| detail(l, c, data(&cols("lot a b"), &rows));
        let z = at("z", &l);
        assert_eq!((z.calc.mood, z.calc.words.as_str()), (Mood::Warn, "[無い] という列がありません（空欄として計算します）"));
        assert!(z.calc.from.starts_with("組み立てて") && at("y", &l).calc.from.contains("「色」"));
        assert_eq!((at("y", &l).fx.0.as_str(), at("y", &l).calc.tries.len()), ("式に誤り", 0));
        assert_eq!((at("x", &l).fx, at("a", &l).fx), (("式を入れてください".into(), true), ("元の値のまま".into(), false)));
        // 打ち直すと、組み立て・ルールの印は外れる。元の列は、空にすると式ごと外れる
        let l = l.written("z", "[a]", &c).written("y", "[a]", &c).written("a", "[この列] * 2", &c);
        assert_eq!((&l.value()["builds"], &l.value()["ruleCols"]), (&json!({}), &json!({})));
        let a = at("a", &l);
        assert_eq!((a.calc.mood, a.calc.tries[0].0[0].as_str(), a.calc.users), (Mood::Good, "7", cols("z y")));
        let l = l.written("a", " ", &c).written("z", "", &c);
        assert_eq!((l.value()["formulas"].get("a"), &l.value()["formulas"]["z"]), (None, &json!("")));
        let m = menu(&State::open(l.clone(), data(&c, &rows), None), "z", 0., 0., data(&c, &rows));
        assert!(m.acts().contains(&RowAct::Drop(cols("z"))));
        assert!(!menu(&State::open(l, data(&c, &rows), None), "a", 0., 0., data(&c, &rows)).acts().contains(&RowAct::Drop(cols("a"))));
    }

    #[test]
    fn the_format_step_shows_what_the_list_will_show() {
        let (c, rows) = (cols("lot a b"), [json!({"a": 7.5, "b": "2026/10/2"}), json!({"a": 7.5}), json!({"a": "x"}), json!({"a": 1234})]);
        let d = data(&c, &rows);
        let l = lay(json!({"rules": {"a": "判定"}}));
        let f = l.formatted("a", "kind", "number".into()).formatted("a", "decimals", "0".into()).formatted("a", "thousands", true.into());
        let mut s = State::open(f.clone(), d, Some("a"));
        let vm = view(&s, &l, "表", vec![], d);
        assert_eq!((vm.lines[1].was.as_deref(), vm.lines[1].sample.as_deref()), (Some("7.5"), Some("8")));
        assert_eq!(
            (vm.lines[2].was.as_deref(), vm.lines[2].sample.as_deref()),
            (None, Some("2026/10/2")),
            "替わらない値に元の値は添えない"
        );
        let t = vm.detail.unwrap();
        assert_eq!(t.fmt, ("数値・小数0桁・3桁区切り".into(), true));
        let pairs = |t: &Format| t.tries.iter().map(|(a, b)| format!("{a}>{b}")).collect::<Vec<_>>().join(" ");
        assert_eq!(pairs(&t.format), "7.5>8 x>x 1234>1,234", "違う値だけを並べ、読めない値は元のまま");
        assert_eq!(t.read, ("判定".into(), true));
        assert_eq!(f.shown(&rows[3], "a"), "1,234", "一覧も同じ字");
        // 読み替えに当たった値は、読み替えた字で見せる
        let book = json!({"判定": {"rows": [{"conditions": [{"left": {"kind": "self"}, "op": "eq", "right": {"kind": "value", "value": "1234"}}], "text": "重い"}]}});
        let mut hit = rows.to_vec();
        let mut made = super::super::made::Made::default();
        made.use_rules(book);
        made.renew(&f, &c);
        hit.iter_mut().for_each(|r| made.fill(r));
        let r = view(&s, &l, "表", vec![], data(&c, &hit));
        assert_eq!(pairs(&r.detail.unwrap().format), "7.5>8 x>x 1234>重い");
        let r = view(&s, &l, "表", vec![], data(&c, &hit[3..]));
        assert_eq!((r.lines[1].was.as_deref(), r.lines[1].sample.as_deref()), (Some("1234"), Some("重い")));
        assert_eq!(t.format.unread, "読み込んだ 4 件のうち 1 件は数に読めないので、元の値のまま出します");
        let b = f.formatted("b", "kind", "number".into());
        let b = view(&State::open(b.clone(), d, Some("b")), &b, "表", vec![], d).detail.unwrap();
        assert!(b.format.unread.starts_with("数に読める値が見つからない"));
        // 日付の形は、この列の値で見せる
        s.focus = Some("b".into());
        let b = view(&s, &l, "表", vec![], d).detail.unwrap();
        assert_eq!((b.fmt.1, b.format.patterns[5].clone()), (false, ("M月d日", "10月2日".into())));
        // 「そのまま」へ戻すと、書式ごと外れて元の形と同じになる
        s.draft = f.formatted("a", "kind", "".into());
        assert!(!s.dirty(&l));
    }

    #[test]
    fn row_menu_items() {
        let c = cols("lot a b");
        let d = data(&c, &[]);
        let mut s = State::open(lay(json!({"hidden": ["b"]})), d, None);
        let words = |s: &State, k: &str| {
            let one = |r: Row<RowAct>| match r {
                Row::Item(i) => Some(format!("{}{}", i.label, if i.disabled { "×" } else { "" })),
                _ => None,
            };
            menu(s, k, 0., 0., d).rows.into_iter().filter_map(one).collect::<Vec<_>>().join(" ")
        };
        assert_eq!(words(&s, "lot"), "一覧から隠す× 表示名を変える いちばん上へ× 1 つ上へ× 1 つ下へ いちばん下へ 式で値を作り替える この列から新しい列を作る 見せ方・整え方を戻す× この列を削除×");
        assert!(words(&s, "b").starts_with("一覧に出す 表示名を変える いちばん上へ 1 つ上へ 1 つ下へ×"));
        s.sel = cols("lot a b").into_iter().collect();
        let go = |at, k| step(3, at, k);
        assert_eq!((go(None, "down"), go(Some(2), "down"), go(Some(0), "up"), go(Some(1), "end")), (Some(0), Some(0), Some(2), Some(2)));
        assert_eq!((go(None, "x"), step(0, None, "down")), (None, None));
        // キーで選ぶ番号は、押せる項目だけを数える
        assert_eq!(menu(&s, "lot", 0., 0., d).acts().len(), 4);
        assert_eq!(words(&s, "a"), "選んだ列をすべて出す（1） 選んだ列をすべて隠す（1） いちばん上へ いちばん下へ 作った列を削除×");
    }

    #[test]
    fn presets_are_per_table_and_skip_unknown_columns() {
        let c = cols("lot a b");
        let l = lay(json!({"hidden": ["a", "無い"], "widths": {"b": 90, "別": 80}, "formulas": {"z": "[b]"}, "names": {"z": "計"}}));
        let all = kept_presets(&json!([{"table": "他", "name": "x", "body": {}}]), "表", "x", Some(&l));
        let mine = presets(&all, "表");
        assert_eq!((mine.len(), all.as_array().unwrap().len()), (1, 2));
        let mut s = State::open(lay(json!({"names": {"a": "消える"}})), data(&c, &[]), None);
        s.load(mine[0], data(&c, &[]));
        assert_eq!(s.note, "「x」を読み込みました（2列ぶんは飛ばしました）");
        let v = s.draft.value();
        assert_eq!((&v["hidden"], &v["widths"], &v["names"]), (&json!(["a"]), &json!({"b": 90}), &json!({"z": "計"})));
        // 同じ名前は上書き・消すのはこの表のぶんだけ
        assert_eq!(presets(&kept_presets(&all, "表", "x", Some(&l)), "表").len(), 1);
        assert_eq!(kept_presets(&all, "表", "x", None).as_array().unwrap().len(), 1);
        assert_eq!(preset_name("  出荷 "), "出荷");
    }

    #[test]
    fn values_are_told_apart() {
        let k = |t: &str| kind(&cols(t));
        assert_eq!((k(""), k("1 2,000 -3.5 x 5 6"), k("a 1 b")), ("値がありません", "数値らしい値が多い", "文字が多い"));
        for t in ["2026/1/2", "26-01-02", "20260102", "2026年1月2日", "8:05", "2026/10/2 8:05:30", "2026-10-02T08:05"] {
            assert!(dated(t), "{t}");
        }
        for t in ["2026/13/1", "20261301", "1.5", "8:5", "2026/1", "A-1-2", "2026/1/2 朝"] {
            assert!(!dated(t), "{t}");
        }
    }

    #[test]
    fn the_window_stays_on_the_screen() {
        let (big, small) = ((1728., 1152.), (1280., 720.));
        assert_eq!(place(&Value::Null, big, 54.), (244., 62., 1240., 780.));
        // 小さい画面・はみ出す覚えは、収まる所と大きさに
        assert_eq!(place(&Value::Null, small, 54.), (20., 62., 1240., 646.));
        assert_eq!(place(&json!({"x": 900, "y": 900, "w": 1000, "h": 700}), small, 54.), (268., 62., 1000., 646.));
        assert_eq!(inside((700., 500., 1000., 600.), small, 54.), (280., 120., 1000., 600.));
        assert_eq!(inside((0., 60., 1400., 900.), small, 54.), (0., 54., 1280., 666.));
        let r = (100., 100., 900., 500.);
        let f = Frame::new(big, 54., LEAST);
        assert_eq!(dragged(r, "move", (50., 20.), &f), (150., 120., 900., 500.));
        assert_eq!(dragged(r, "move", (-95., -900.), &f), (0., 54., 900., 500.));
        assert_eq!(dragged(r, "se", (40., 30.), &f), (100., 100., 940., 530.));
        // 左・上の縁は、反対の縁を動かさない（下限で止まる）
        assert_eq!(dragged(r, "nw", (500., 500.), &f), (180., 140., 820., 460.));
        // ほかの窓の辺には、近い方へ吸い付く
        let f = f.beside([(1003., 0., 300., 300.), (1009., 0., 50., 50.)].into_iter());
        assert_eq!(dragged(r, "e", (5., 0.), &f), (100., 100., 903., 500.));
    }

    #[test]
    fn the_scroll_bar_follows_and_moves_the_list() {
        assert_eq!((Roll::of(500., 0., 0.), Roll::of(0., 900., 0.)), (None, None));
        let r = Roll::of(500., 500., 250.).unwrap();
        assert_eq!((r.thumb, r.at, r.offset(r.at)), (250., 125., 250.));
        // 長い一覧でもつかめる長さ・端より先へは送らない
        let long = Roll::of(320., 99_680., 99_680.).unwrap();
        assert_eq!((long.thumb, long.at, long.offset(9999.), long.offset(-5.)), (32., 288., 99_680., 0.));
    }

    #[test]
    fn dragged_rows_and_typed_widths() {
        let l = [("a", 0., 34.), ("b", 34., 34.)];
        let at = |y: f32| drop_line(l.into_iter(), y);
        assert_eq!((at(-5.), at(20.), at(40.), at(500.)), (Some(("a", false)), Some(("a", true)), Some(("b", false)), Some(("b", true))));
        assert_eq!((typed_width("9999"), typed_width(" 5 "), typed_width("x"), typed_width("0")), (Some(900.), Some(20.), None, None));
    }
}

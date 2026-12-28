//! このパネルだけの列（計算列）を作る面の決まり（段 G2c-4c・版 3.186.0）。今の画面の formula-builder.js（部品から式を組む）と
//! dashboard-editor.js の openCalc・calcHtml・saveCalc。
//! 式の読み方は中身（lotscope_core::formula）の 1 か所。ここは部品 → 式の字と、作った列をパネルの組みに入れるところだけを持つ。
//! 事例は今の画面の tools/formula-builder-check.mjs と同じ表（program/tests/fixtures/formula_builder_cases.json）。

use super::compose::Compose;
use serde::Serialize;
use serde_json::{json, Map, Value};

/// 名前と式の長さの上限（今の画面の欄の maxlength）
pub const NAME_MAX: usize = 60;

/// 作る形（印・名前・説明）。並びは今の画面の札の並び。
pub const KINDS: [(&str, &str, &str); 8] = [
    ("calc", "計算する", "列や数を ＋ − × ÷ でつなぎます（例: 重量 ÷ 板幅）"),
    ("if", "条件で分ける", "条件に合うかで、出す値を分けます（例: 重量が 1000 以上なら「重」）"),
    ("join", "文字をつなぐ", "列や文字を、区切りを挟んでつなぎます（例: 合金-調質）"),
    ("cut", "文字を取り出す", "左から・右から・途中から、何文字かを取り出します"),
    ("fill", "空なら別の値", "空欄のときだけ、別の列や文字を出します"),
    ("round", "数を丸める", "小数の桁を決めて四捨五入します"),
    ("count", "文字を数える", "文字数・ある字が何回出てくるか・バイト数（全角 2・半角 1）を数えます"),
    ("span", "時間の差", "2 つの日時の差を、分・時間・日で出します（例: 作業開始から作業終了までの分）"),
];
/// 列の代わりに、値を打つ。
pub const TYPED: &str = "値を打つ…";
/// 項はこの数まで足せる（値の欄も同じ数）。
pub const TERMS: usize = 8;
type Opts = &'static [(&'static str, &'static str)];
const OPS: Opts = &[("+", "＋"), ("-", "−"), ("*", "×"), ("/", "÷")];
const CMPS: Opts = &[
    ("=", "と同じ"),
    ("<>", "と違う"),
    (">", "より大きい"),
    (">=", "以上"),
    ("<", "より小さい"),
    ("<=", "以下"),
    ("contains", "を含む"),
    ("startswith", "で始まる"),
    ("endswith", "で終わる"),
    ("empty", "が空欄"),
    ("notempty", "が空欄でない"),
];
const CUTS: Opts = &[("left", "左から"), ("right", "右から"), ("mid", "途中（何文字目から）")];
const COUNTS: Opts = &[("len", "の文字数"), ("count", "の中の字の数"), ("lenb", "のバイト数")];
const SPANS: Opts = &[("m", "分"), ("h", "時間"), ("d", "日")];
const CALC_DECS: Opts =
    &[("", "そのまま"), ("0", "0桁に丸める"), ("1", "1桁に丸める"), ("2", "2桁に丸める"), ("3", "3桁に丸める"), ("4", "4桁に丸める")];
const ROUND_DECS: Opts = &[("0", "0桁"), ("1", "1桁"), ("2", "2桁"), ("3", "3桁"), ("4", "4桁"), ("5", "5桁")];

/// 項: 列か、打った値（列の名前が空なら値）。op は「計算する」の 2 つ目からの印。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Term {
    pub col: String,
    pub val: String,
    pub op: String,
}

impl Term {
    fn col(c: &str) -> Self {
        Self { col: c.into(), ..Default::default() }
    }
    pub fn val(v: &str) -> Self {
        Self { val: v.into(), ..Default::default() }
    }

    pub fn empty(&self) -> bool {
        self.col.is_empty() && self.val.is_empty()
    }

    /// 項 → 式の字。列は [名前]。値は数に読めれば数、ほかは文字。
    fn text(&self) -> String {
        if !self.col.is_empty() {
            return format!("[{}]", self.col);
        }
        let v = self.val.trim();
        if is_num(v) {
            v.into()
        } else {
            quote(&self.val)
        }
    }
}

/// 部品の組み立て。項の意味は形で決まる: calc・join は並び、if は 左・右・なら・そうでなければ、fill は 元・別の値、
/// count は 元・数える字、span は から・まで、cut・round は 元 だけ。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Spec {
    pub kind: String,
    pub terms: Vec<Term>,
    pub cmp: String,
    pub how: String,
    pub sep: String,
    pub unit: String,
    pub decimals: String,
    pub count: String,
    pub start: String,
}

/// 数に読める字か（^-?\d+(\.\d+)?$）。
fn is_num(v: &str) -> bool {
    let digits = |x: &str| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit());
    let v = v.strip_prefix('-').unwrap_or(v);
    match v.split_once('.') {
        Some((a, b)) => digits(a) && digits(b),
        None => digits(v),
    }
}

/// 文字 → 式の文字。式の決まりは '…' か "…" で、中で引用符を重ねる書き方は無い。両方を含めば ' の所で分けて concat でつなぐ。
fn quote(v: &str) -> String {
    if !v.contains('\'') {
        format!("'{v}'")
    } else if !v.contains('"') {
        format!("\"{v}\"")
    } else {
        format!("concat({})", v.split('\'').map(|x| format!("'{x}'")).collect::<Vec<_>>().join(", \"'\", "))
    }
}

/// 打つ欄の数（読めなければ 0。lo〜hi に収める）→ 式の数の字。
fn num(v: &str, lo: f64, hi: f64) -> String {
    let n = v.trim().parse::<f64>().ok().filter(|n| n.is_finite()).unwrap_or(0.);
    format!("{}", n.clamp(lo, hi) + 0.)
}

/// 組み立て → 式の字（足りなければ空）。
pub fn build(s: &Spec) -> String {
    let t = |i: usize| s.terms.get(i).map_or("''".to_string(), Term::text);
    let all = || s.terms.iter().map(Term::text).collect::<Vec<_>>();
    match s.kind.as_str() {
        "calc" | "join" if s.terms.is_empty() => String::new(),
        "calc" => {
            let mut body = t(0);
            for x in &s.terms[1..] {
                let op = if OPS.iter().any(|o| o.0 == x.op) { &x.op } else { "+" };
                body += &format!(" {op} {}", x.text());
            }
            if s.decimals.is_empty() {
                body
            } else {
                format!("round({body}, {})", num(&s.decimals, 0., 8.))
            }
        }
        "if" => {
            let (a, b) = (t(0), t(1));
            let cond = match s.cmp.as_str() {
                "empty" => format!("trim(text({a})) = ''"),
                "notempty" => format!("trim(text({a})) <> ''"),
                f @ ("contains" | "startswith" | "endswith") => format!("{f}({a}, {b})"),
                op => format!("{a} {} {b}", if op.is_empty() { "=" } else { op }),
            };
            format!("if({cond}, {}, {})", t(2), t(3))
        }
        "join" if s.terms.len() == 1 => format!("text({})", t(0)),
        // 区切りがあるときは textjoin（空の値を飛ばす: 空の列の所で区切りが 2 つ並ばない）
        "join" if !s.sep.is_empty() => format!("textjoin({}, 1, {})", Term::val(&s.sep).text(), all().join(", ")),
        "join" => format!("concat({})", all().join(", ")),
        "cut" => {
            let n = num(&s.count, 0., f64::MAX);
            match s.how.as_str() {
                "right" => format!("right({}, {n})", t(0)),
                "mid" => format!("mid({}, {}, {n})", t(0), num(&s.start, 1., f64::MAX)),
                _ => format!("left({}, {n})", t(0)),
            }
        }
        "fill" => format!("coalesce({}, {})", t(0), t(1)),
        "round" => format!("round({}, {})", t(0), num(&s.decimals, 0., 8.)),
        "count" if s.how == "count" => format!("count({}, {})", t(0), t(1)),
        "count" => format!("{}({})", if s.how == "lenb" { "lenb" } else { "len" }, t(0)),
        "span" => {
            let u = if SPANS.iter().any(|x| x.0 == s.unit) { &s.unit } else { "m" };
            format!("datediff({}, {}, '{u}')", t(0), t(1))
        }
        _ => String::new(),
    }
}

/// 形ごとの最初の組み立て（列は 1 つ目・2 つ目の列で埋める＝何も選ばなくても式の形が見える）。
pub fn blank(kind: &str, cols: &[String]) -> Spec {
    let a = Term::col(cols.first().map_or("", String::as_str));
    let b = Term::col(cols.get(1).map_or("", String::as_str));
    let base = Spec { kind: kind.into(), ..Default::default() };
    match kind {
        "calc" => Spec { terms: vec![a, Term { op: "+".into(), ..b }], ..base },
        "if" => Spec { terms: vec![a, Term::val(""), Term::val("○"), Term::val("")], cmp: "=".into(), ..base },
        "join" => Spec { terms: vec![a, b], sep: "-".into(), ..base },
        "cut" => Spec { terms: vec![a], how: "left".into(), count: "2".into(), start: "1".into(), ..base },
        "fill" => Spec { terms: vec![a, Term::val("-")], ..base },
        "round" => Spec { terms: vec![a], decimals: "1".into(), ..base },
        "count" => Spec { terms: vec![a, Term::val("、")], how: "len".into(), ..base },
        "span" => Spec { terms: vec![a, b], unit: "m".into(), ..base },
        _ => base,
    }
}

/* ---- 文の部品（sentenceHtml）: 並びの順に描く ---- */

/// 打つ欄・選ぶ欄の行き先。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Slot {
    /// i 番目の項の列（選ぶ欄。空の値は「値を打つ…」）・値（打つ欄）・印（選ぶ欄）
    Col(usize),
    Val(usize),
    Op(usize),
    Cmp,
    How,
    Unit,
    Decimals,
    Sep,
    Count,
    Start,
}

/// 文の 1 つの部品。
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "t")]
pub enum Part {
    /// 地の字
    Word { text: String },
    /// 選ぶ欄（いまの字）
    Pick {
        #[serde(skip)]
        slot: Slot,
        text: String,
    },
    /// 打つ欄（いまの字）
    Type {
        #[serde(skip)]
        slot: Slot,
        text: String,
        hint: String,
    },
    /// 項を外す
    Drop { i: usize },
    /// 項を足す
    Add { text: String },
}

/// 選ぶ欄の名前（fb-col=<項>・fb-op=<項>・fb-cmp・fb-how・fb-unit・fb-dec）と、その逆。
pub fn pick_name(s: &Slot) -> String {
    match s {
        Slot::Col(i) => format!("fb-col={i}"),
        Slot::Op(i) => format!("fb-op={i}"),
        Slot::Cmp => "fb-cmp".into(),
        Slot::How => "fb-how".into(),
        Slot::Unit => "fb-unit".into(),
        _ => "fb-dec".into(),
    }
}

pub fn slot(name: &str) -> Option<Slot> {
    let at = |p: &str| name.strip_prefix(p).and_then(|i| i.parse().ok());
    match name {
        "fb-cmp" => Some(Slot::Cmp),
        "fb-how" => Some(Slot::How),
        "fb-unit" => Some(Slot::Unit),
        "fb-dec" => Some(Slot::Decimals),
        _ => at("fb-col=").map(Slot::Col).or_else(|| at("fb-op=").map(Slot::Op)),
    }
}

/// 選ぶ欄の候補（値・名前）。
pub fn options(s: &Spec, slot: &Slot, cols: &[String]) -> Vec<(String, String)> {
    let of = |o: Opts| o.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
    match slot {
        Slot::Col(_) => [(String::new(), TYPED.to_string())].into_iter().chain(cols.iter().map(|c| (c.clone(), c.clone()))).collect(),
        Slot::Op(_) => of(OPS),
        Slot::Cmp => of(CMPS),
        Slot::How => of(if s.kind == "cut" { CUTS } else { COUNTS }),
        Slot::Unit => of(SPANS),
        Slot::Decimals => of(if s.kind == "calc" { CALC_DECS } else { ROUND_DECS }),
        _ => Vec::new(),
    }
}

/// 欄のいまの値。
pub fn get<'a>(s: &'a Spec, slot: &Slot) -> &'a str {
    let t = |i: &usize| s.terms.get(*i);
    match slot {
        Slot::Col(i) => t(i).map_or("", |x| &x.col),
        Slot::Val(i) => t(i).map_or("", |x| &x.val),
        Slot::Op(i) => t(i).map_or("", |x| &x.op),
        Slot::Cmp => &s.cmp,
        Slot::How => &s.how,
        Slot::Unit => &s.unit,
        Slot::Decimals => &s.decimals,
        Slot::Sep => &s.sep,
        Slot::Count => &s.count,
        Slot::Start => &s.start,
    }
}

/// 欄に値を入れる（列を選ぶと打った値は消す）。
pub fn set(s: &mut Spec, slot: &Slot, v: &str) {
    let to = match slot {
        Slot::Col(i) | Slot::Val(i) | Slot::Op(i) => {
            let Some(t) = s.terms.get_mut(*i) else { return };
            match slot {
                Slot::Col(_) => {
                    if !v.is_empty() {
                        t.val.clear();
                    }
                    &mut t.col
                }
                Slot::Val(_) => &mut t.val,
                _ => &mut t.op,
            }
        }
        Slot::Cmp => &mut s.cmp,
        Slot::How => &mut s.how,
        Slot::Unit => &mut s.unit,
        Slot::Decimals => &mut s.decimals,
        Slot::Sep => &mut s.sep,
        Slot::Count => &mut s.count,
        Slot::Start => &mut s.start,
    };
    *to = v.into();
}

/// 項を足す（calc・join だけ）。
pub fn add_term(s: &mut Spec) {
    if s.terms.len() >= TERMS {
        return;
    }
    let op = if s.kind == "calc" { "+" } else { "" };
    s.terms.push(Term { op: op.into(), ..Default::default() });
}

/// 項を外す（はじめの 2 つは残す）。
pub fn drop_term(s: &mut Spec, i: usize) {
    if i > 1 && i < s.terms.len() {
        s.terms.remove(i);
    }
}

/// 選ぶ欄の幅（列の欄はそろえ、値を打つ項は狭く。ほかは字の幅）・打つ欄の幅。
pub fn part_w(p: &Part) -> f32 {
    match p {
        Part::Pick { slot: Slot::Col(_), text } => [170., 104.][usize::from(text == TYPED)],
        Part::Pick { text, .. } => text.chars().count() as f32 * 13. + 34.,
        Part::Type { slot: Slot::Val(_), hint, .. } => [96., 130.][usize::from(hint.chars().count() > 5)],
        _ => 56.,
    }
}

/// 文だけでは分からないことの断り: まだ式に入っていない空の項・先に決まる計算。
pub fn notes(s: &Spec) -> Vec<&'static str> {
    let full: Vec<&Term> = s.terms.iter().filter(|t| !t.empty()).collect();
    let calc = s.kind == "calc";
    let any = |ops: &str| full.iter().skip(1).any(|t| if t.op.is_empty() { ops.contains('+') } else { ops.contains(&t.op) });
    let blank = (calc || s.kind == "join") && full.len() < s.terms.len();
    let first = calc && any("*/%") && any("+-");
    [(blank, "空の項は、まだ式に入れていません"), (first, "× ÷ を、＋ − より先に計算します")].iter().filter(|x| x.0).map(|x| x.1).collect()
}

/// 次の欄を導く字。
const LEADS: [&str; 6] = ["もし", "なら", "そうでなければ", "小数", "区切り", "（数える字"];

/// 文を、離さない組に分ける（組ごとに折り返す）。続きを導く字と計算の印は次の欄に、ほかの字・比べ方・× は前の欄に付ける。
pub fn pairs(s: &[Part]) -> Vec<&[Part]> {
    let stay = |a: &Part, b: &Part| match (a, b) {
        (Part::Pick { slot: Slot::Col(_), .. }, Part::Type { slot: Slot::Val(_), .. }) => true,
        (Part::Pick { slot: Slot::Op(_), .. }, _) => true,
        (Part::Word { text }, _) if LEADS.contains(&text.as_str()) => true,
        (_, Part::Word { text }) => !LEADS.contains(&text.as_str()),
        (_, Part::Pick { slot: Slot::Cmp, .. } | Part::Drop { .. }) => true,
        _ => false,
    };
    s.chunk_by(stay).collect()
}

/// 文の部品の並び（sentenceHtml）。
pub fn sentence(s: &Spec, cols: &[String]) -> Vec<Part> {
    let word = |t: &str| Part::Word { text: t.into() };
    let pick = |slot: Slot| {
        let (list, v) = (options(s, &slot, cols), get(s, &slot));
        // 並びに無い値は、今の画面の選ぶ欄と同じく先頭を見せる
        let text = list.iter().find(|o| o.0 == v).or(list.first()).map_or(String::new(), |o| o.1.clone());
        Part::Pick { slot, text }
    };
    let typed = |slot: Slot, hint: &str| Part::Type { text: get(s, &slot).into(), slot, hint: hint.into() };
    let mut out = Vec::new();
    let term = |out: &mut Vec<Part>, i: usize, hint: &str| {
        out.push(pick(Slot::Col(i)));
        if s.terms.get(i).is_none_or(|t| t.col.is_empty()) {
            out.push(typed(Slot::Val(i), hint));
        }
    };
    const V: &str = "数か文字";
    const E: &str = "空のまま＝空欄";
    match s.kind.as_str() {
        "calc" | "join" => {
            let calc = s.kind == "calc";
            for i in 0..s.terms.len() {
                if i > 0 {
                    out.push(if calc { pick(Slot::Op(i)) } else { word("と") });
                }
                term(&mut out, i, V);
                if i > 1 {
                    out.push(Part::Drop { i });
                }
            }
            if s.terms.len() < TERMS {
                out.push(Part::Add { text: if calc { "＋ 項を足す" } else { "＋ 足す" }.into() });
            }
            if calc {
                out.extend([word("小数"), pick(Slot::Decimals)]);
            } else {
                out.extend([word("区切り"), typed(Slot::Sep, "なし")]);
            }
        }
        "if" => {
            out.push(word("もし"));
            term(&mut out, 0, V);
            out.push(word("が"));
            if !matches!(s.cmp.as_str(), "empty" | "notempty") {
                term(&mut out, 1, V);
            }
            out.extend([pick(Slot::Cmp), word("なら")]);
            term(&mut out, 2, E);
            out.push(word("そうでなければ"));
            term(&mut out, 3, E);
        }
        "cut" => {
            term(&mut out, 0, V);
            out.extend([word("の"), pick(Slot::How)]);
            if s.how == "mid" {
                out.extend([typed(Slot::Start, ""), word("文字目から")]);
            }
            out.extend([typed(Slot::Count, ""), word("文字")]);
        }
        "fill" => {
            term(&mut out, 0, V);
            out.push(word("が空なら"));
            term(&mut out, 1, V);
            out.push(word("を出す"));
        }
        "round" => {
            term(&mut out, 0, V);
            out.extend([word("を小数"), pick(Slot::Decimals), word("に丸める")]);
        }
        "count" => {
            term(&mut out, 0, V);
            out.push(pick(Slot::How));
            if s.how == "count" {
                out.push(word("（数える字"));
                term(&mut out, 1, V);
                out.push(word("）"));
            }
        }
        "span" => {
            term(&mut out, 0, V);
            out.push(word("から"));
            term(&mut out, 1, V);
            out.extend([word("までを"), pick(Slot::Unit), word("で")]);
        }
        _ => {}
    }
    out
}

/* ---- 作る・直す面 ---- */

/// 作っている列（calcEdit）。was は直す前の名前（新しく作るときは空）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CalcEdit {
    pub was: String,
    pub name: String,
    pub expr: String,
    pub spec: Spec,
    /// 部品の始まりの形（KINDS の名。色分けから開いたときは「条件で分ける」）
    pub kind: &'static str,
    /// 「部品から作る」を開いているか（式がまだ無ければ開いて始める）
    pub parts: bool,
    /// 「この計算列を消す」を 1 度押した（もう一度で消す）
    pub sure: bool,
}

/// 空の欄の例（名前・式）。区分の列を作るときは、分ける形の例
pub const EG: (&str, &str) = ("例: 板厚の差", "例: [出側板厚] - [入側板厚]");
pub const EG_SPLIT: (&str, &str) = ("例: 板厚の区分", "例: if([板厚] >= 3, \"厚\", \"薄\")");

/// 作る面の見せる値（calcHtml と式ビルダー）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CalcVm {
    pub title: String,
    pub name: String,
    pub expr: String,
    pub msg: String,
    pub warn: bool,
    /// 式が読めた（緑で知らせる）
    pub good: bool,
    /// 決めるボタンが押せないとき、何をすれば押せるか
    pub why: String,
    pub ok: bool,
    /// 消す口（直しているとき）・決めるボタンの字
    pub del: bool,
    pub sure: bool,
    pub go: String,
    pub parts: Option<PartsVm>,
}

/// 式ビルダーの見せる値。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PartsVm {
    pub kinds: Vec<(String, bool)>,
    pub sentence: Vec<Part>,
    pub formula: String,
    pub err: String,
    pub ok: bool,
}

/// 読めない式の理由（読めれば None）。
fn wrong(f: &str) -> Option<String> {
    lotscope_core::formula::check(f).err().map(|e| e.message())
}

/// 作れない訳を、することの言葉で（作れるなら None）。chk は式の読み（式が空なら None、読めれば Some(None)）。
fn why(no_name: bool, dup: bool, chk: &Option<Option<String>>) -> Option<&'static str> {
    match chk {
        _ if dup => Some("別の名前にすると"),
        None if no_name => Some("名前と式を入れると"),
        None => Some("式を入れると"),
        Some(Some(_)) => Some("式を直すと"),
        Some(None) if no_name => Some("名前を入れると"),
        Some(None) => None,
    }
}

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

/// このパネルで作った列の名前と式（ownOf）。
pub fn own_of(calc: &Value) -> Map<String, Value> {
    let own = calc["own"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    own.iter()
        .filter_map(|n| {
            let (n, f) = (n.as_str()?, &calc["formulas"][n.as_str()?]);
            (!f.as_str()?.is_empty()).then(|| (n.to_string(), f.clone()))
        })
        .collect()
}

impl Compose {
    /// 部品に使える列（読めない列と、直している列そのものは外す）。
    pub fn calc_cols(&self) -> Vec<String> {
        let was = self.calc.as_ref().map_or("", |c| c.was.as_str());
        let list = self.fields.as_ref().and_then(|f| f["fields"].as_array()).map(Vec::as_slice).unwrap_or(&[]);
        list.iter()
            .filter(|f| !super::compose::truthy(&f["error"]) && text(f, "column") != was)
            .map(|f| text(f, "column").to_string())
            .collect()
    }

    /// 作る面を開く（openCalc。名前が空なら新しく作る）。
    pub fn calc_open(&mut self, name: &str, kind: &'static str) {
        let expr = text(&self.t()["calc"]["formulas"], name).to_string();
        self.calc =
            Some(CalcEdit { was: name.into(), name: name.into(), parts: expr.is_empty(), expr, spec: Spec::default(), kind, sure: false });
        let spec = blank(kind, &self.calc_cols());
        if let Some(c) = &mut self.calc {
            c.spec = spec;
        }
    }

    /// 作る面の見せる値。
    pub fn calc_vm(&self) -> Option<CalcVm> {
        let c = self.calc.as_ref()?;
        let name = c.name.trim();
        let fields = self.fields.as_ref().and_then(|f| f["fields"].as_array()).map(Vec::as_slice).unwrap_or(&[]);
        let dup = !name.is_empty() && name != c.was && fields.iter().any(|f| text(f, "column") == name);
        let chk = (!c.expr.trim().is_empty()).then(|| wrong(&c.expr));
        let msg = match &chk {
            _ if dup => "同じ名前の列があります。別の名前にしてください".into(),
            Some(None) => "✓ 読める式です".into(),
            Some(Some(e)) => e.clone(),
            None => "列は [名前]。＋ − × ÷・文字は '…'。下の部品で組み、「式にする」を押すとここに入ります".into(),
        };
        let edit = !c.was.is_empty();
        let parts = c.parts.then(|| {
            let f = build(&c.spec);
            let err = if f.is_empty() { None } else { wrong(&f) };
            PartsVm {
                kinds: KINDS.iter().map(|k| (k.1.to_string(), k.0 == c.spec.kind)).collect(),
                sentence: sentence(&c.spec, &self.calc_cols()),
                ok: !f.is_empty() && err.is_none(),
                err: err.unwrap_or_default(),
                formula: if f.is_empty() { "（まだ組み立てていません）".into() } else { f },
            }
        });
        Some(CalcVm {
            title: if edit { "計算列を直す" } else { "計算列を作る" }.into(),
            name: c.name.clone(),
            expr: c.expr.clone(),
            msg,
            warn: dup || matches!(chk, Some(Some(_))),
            good: !dup && matches!(chk, Some(None)),
            why: why(name.is_empty(), dup, &chk).map_or(String::new(), |w| format!("{w}{}", if edit { "直せます" } else { "作れます" })),
            ok: !name.is_empty() && !dup && matches!(chk, Some(None)),
            del: edit,
            sure: c.sure,
            go: if edit { "直す" } else { "作る" }.into(),
            parts,
        })
    }

    /// 計算列を置く（名前を変えたら、使っている行・列・値・条件・期間・稼働の形の列の名前も替える）・消す（saveCalc）。
    /// 知らせの字を返す。置けない形（名前が無い・式が読めない・同じ名前）は None で、何も変えない。
    pub fn calc_save(&mut self, remove: bool) -> Option<String> {
        if !remove && !self.calc_vm()?.ok || remove && self.calc.as_ref()?.was.is_empty() {
            return None;
        }
        let c = self.calc.take()?;
        let (name, was) = (c.name.trim().to_string(), c.was);
        let mut own = own_of(&self.t()["calc"]);
        own.shift_remove(&was);
        if !remove {
            own.insert(name.clone(), json!(c.expr.trim()));
        }
        if !was.is_empty() {
            swap_column(self.t_mut(), &was, (!remove).then_some(name.as_str()));
        }
        let mut formulas = self.t()["calc"]["formulas"].as_object().cloned().unwrap_or_default();
        formulas.shift_remove(&was);
        formulas.extend(own.clone());
        let mut calc = if self.t()["calc"].is_object() { self.t()["calc"].clone() } else { json!({"names": {}}) };
        calc["formulas"] = Value::Object(formulas);
        if let Some(o) = calc.as_object_mut() {
            o.shift_remove("own");
            if !own.is_empty() {
                o.insert("own".into(), json!(own.keys().collect::<Vec<_>>()));
            }
        }
        self.t_mut()["calc"] = calc;
        self.fields = None;
        Some(match (remove, was.is_empty()) {
            (true, _) => format!("計算列「{was}」を消しました"),
            (_, true) => format!("計算列「{name}」を作りました。左のカラムの札から使えます"),
            _ => format!("計算列「{name}」を直しました"),
        })
    }
}

/// パネルの組みの中の列の名前を替える（to が無ければ、その列を使う段・値・条件を外す）。
fn swap_column(p: &mut Value, was: &str, to: Option<&str>) {
    // 列を名指す表の並び（{column: …}）
    let list = |v: &mut Value| {
        if let Some(xs) = v.as_array_mut() {
            xs.retain_mut(|x| {
                if text(x, "column") != was {
                    return true;
                }
                if let Some(n) = to {
                    x["column"] = json!(n);
                }
                to.is_some()
            });
        }
    };
    if p["body"].is_object() {
        for k in ["rows", "cols", "measures"] {
            list(&mut p["body"][k]);
        }
        if p["body"]["measures"].as_array().is_none_or(Vec::is_empty) {
            p["body"]["measures"] = json!([{"agg": "lots"}]);
        }
    }
    list(&mut p["filters"]);
    if text(&p["period"], "column") == was {
        match to {
            Some(n) => p["period"]["column"] = json!(n),
            None => p["period"] = Value::Null,
        }
    }
    // 稼働を見る形の列（作業開始・作業終了・色分け・棒の字・量・品種）
    if let Some(o) = p.get_mut("ops").and_then(Value::as_object_mut) {
        for k in ["start", "end", "color", "label", "qty"] {
            if o.get(k).and_then(Value::as_str) == Some(was) {
                match to {
                    Some(n) => o.insert(k.into(), json!(n)),
                    None => o.shift_remove(k),
                };
            }
        }
        let cls: Option<Vec<Value>> = match o.get("cls") {
            Some(Value::Array(xs)) => Some(xs.clone()),
            Some(x @ Value::String(_)) => Some(vec![x.clone()]),
            _ => None,
        };
        if let Some(xs) = cls {
            let mut xs: Vec<Value> =
                xs.into_iter().filter_map(|x| if x.as_str() == Some(was) { to.map(|n| json!(n)) } else { Some(x) }).collect();
            match xs.len() {
                0 => o.shift_remove("cls"),
                1 => o.insert("cls".into(), xs.remove(0)),
                _ => o.insert("cls".into(), Value::Array(xs)),
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn term(v: &Value) -> Term {
        Term { col: text(v, "col").into(), val: text(v, "val").into(), op: text(v, "op").into() }
    }

    /// 今の画面の組み立ての形（left・from・terms …）→ Spec
    fn spec(v: &Value) -> Spec {
        let raw = |k: &str| match &v[k] {
            Value::String(x) => x.clone(),
            Value::Null => String::new(),
            x => x.to_string(),
        };
        let kind = raw("kind");
        let keys: &[&str] = match kind.as_str() {
            "if" => &["left", "right", "then", "else"],
            "fill" => &["from", "alt"],
            "count" => &["from", "what"],
            "span" => &["from", "to"],
            _ => &["from"],
        };
        let terms = match v["terms"].as_array() {
            Some(xs) => xs.iter().map(term).collect(),
            None => keys.iter().map(|k| term(&v[k])).collect(),
        };
        Spec {
            terms,
            cmp: raw("cmp"),
            how: raw("how"),
            sep: raw("sep"),
            unit: raw("unit"),
            decimals: raw("decimals"),
            count: raw("count"),
            start: raw("start"),
            kind,
        }
    }

    #[test]
    fn builds_the_same_formula_as_the_web() {
        let t: Value = serde_json::from_str(include_str!("../../../../program/tests/fixtures/formula_builder_cases.json")).unwrap();
        for c in t["cases"].as_array().unwrap() {
            let f = build(&spec(&c["spec"]));
            assert_eq!(f, text(c, "formula"), "{}", c["name"]);
            assert!(f.is_empty() || wrong(&f).is_none(), "{}: 読める式", c["name"]);
        }
        for c in t["blanks"].as_array().unwrap() {
            let cols: Vec<String> = c["cols"].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect();
            assert_eq!(build(&blank(text(c, "kind"), &cols)), text(c, "formula"), "最初の形 {} {cols:?}", c["kind"]);
        }
        assert_eq!(t["blanks"].as_array().unwrap().len(), KINDS.len() * 3);
    }

    fn words(s: &Spec) -> String {
        sentence(s, &["甲".into(), "乙".into()])
            .iter()
            .map(|p| match p {
                Part::Word { text } => text.clone(),
                Part::Pick { text, .. } => format!("〔{text}〕"),
                Part::Type { text, .. } => format!("［{text}］"),
                Part::Drop { i } => format!("×{i}"),
                Part::Add { text } => format!("({text})"),
            })
            .collect()
    }

    #[test]
    fn the_sentence_follows_what_is_picked() {
        let cols = ["甲".to_string(), "乙".to_string()];
        let mut s = blank("calc", &cols);
        add_term(&mut s);
        set(&mut s, &Slot::Op(2), "/");
        assert_eq!(words(&s), "〔甲〕〔＋〕〔乙〕〔÷〕〔値を打つ…〕［］×2(＋ 項を足す)小数〔そのまま〕");
        set(&mut s, &Slot::Val(2), "3");
        assert_eq!(build(&s), "[甲] + [乙] / 3");
        set(&mut s, &Slot::Col(2), "甲");
        assert_eq!((build(&s).as_str(), s.terms[2].val.as_str()), ("[甲] + [乙] / [甲]", ""), "列を選ぶと打った値は消える");
        drop_term(&mut s, 1);
        assert_eq!(s.terms.len(), 3, "はじめの 2 つは外せない");
        drop_term(&mut s, 2);
        assert_eq!(s.terms.len(), 2);
        let mut s = blank("if", &cols);
        assert_eq!(words(&s), "もし〔甲〕が〔値を打つ…〕［］〔と同じ〕なら〔値を打つ…〕［○］そうでなければ〔値を打つ…〕［］");
        set(&mut s, &Slot::Cmp, "empty");
        assert_eq!(words(&s), "もし〔甲〕が〔が空欄〕なら〔値を打つ…〕［○］そうでなければ〔値を打つ…〕［］", "空欄は比べる値が無い");
        let mut s = blank("cut", &cols);
        assert_eq!(words(&s), "〔甲〕の〔左から〕［2］文字");
        set(&mut s, &Slot::How, "mid");
        assert_eq!(words(&s), "〔甲〕の〔途中（何文字目から）〕［1］文字目から［2］文字");
        let mut s = blank("count", &cols);
        set(&mut s, &Slot::How, "count");
        assert_eq!(words(&s), "〔甲〕〔の中の字の数〕（数える字〔値を打つ…〕［、］）");
        assert_eq!(words(&blank("join", &cols)), "〔甲〕と〔乙〕(＋ 足す)区切り［-］");
        assert_eq!(words(&blank("fill", &cols)), "〔甲〕が空なら〔値を打つ…〕［-］を出す");
        assert_eq!(words(&blank("round", &cols)), "〔甲〕を小数〔1桁〕に丸める");
        assert_eq!(words(&blank("span", &cols)), "〔甲〕から〔乙〕までを〔分〕で");
    }

    /// 折り返しても「が」「で」「×」で行が始まらず、「なら」「そうでなければ」は次の欄と並ぶ
    #[test]
    fn what_the_sentence_leaves_unsaid_is_noted() {
        let t = |v: &str, op: &str| Term { op: op.into(), ..Term::val(v) };
        let spec = |kind: &str, terms: Vec<Term>| Spec { kind: kind.into(), terms, ..Default::default() };
        assert_eq!(notes(&spec("calc", vec![t("1", ""), t("2", "+"), t("3", "/")])), ["× ÷ を、＋ − より先に計算します"]);
        assert_eq!(notes(&spec("calc", vec![t("1", "+"), t("2", "*"), t("", "+")])), ["空の項は、まだ式に入れていません"]);
        assert_eq!(notes(&spec("join", vec![t("1", ""), t("", "")])).len(), 1);
        assert!(notes(&spec("if", vec![t("", ""); 4])).is_empty(), "空欄を出す形では、空が答え");
    }

    #[test]
    fn the_sentence_breaks_between_phrases() {
        let c = ["a".to_string(), "b".to_string()];
        let phrases = |k: &str| {
            let s = sentence(&blank(k, &c), &c);
            let word = |p: &Part| match p {
                Part::Word { text } | Part::Add { text } => text.clone(),
                Part::Pick { text, .. } => format!("〔{text}〕"),
                Part::Type { text, .. } => format!("［{text}］"),
                Part::Drop { .. } => "×".into(),
            };
            pairs(&s).iter().map(|g| g.iter().map(word).collect::<String>()).collect::<Vec<_>>().join("/")
        };
        assert_eq!(phrases("if"), "もし〔a〕が/〔値を打つ…〕［］〔と同じ〕/なら〔値を打つ…〕［○］/そうでなければ〔値を打つ…〕［］");
        assert_eq!(phrases("span"), "〔a〕から/〔b〕までを/〔分〕で");
        assert_eq!(phrases("calc"), "〔a〕/〔＋〕〔b〕/＋ 項を足す/小数〔そのまま〕");
        let mut s = blank("calc", &c);
        (0..20).for_each(|_| add_term(&mut s));
        let all = sentence(&s, &c);
        assert_eq!(s.terms.len(), TERMS);
        assert!(!all.iter().any(|p| matches!(p, Part::Add { .. })), "足せる数まで足したら、足す札を出さない");
        assert!(matches!(pairs(&all)[2], [Part::Pick { slot: Slot::Op(2), .. }, .., Part::Drop { i: 2 }]));
    }

    fn panel() -> Compose {
        let p = json!({"id": "p1", "visual": "bar", "source": "work", "title": "", "period": {"column": "差", "kind": "days", "n": 7},
            "body": {"rows": [{"column": "差", "part": ""}, {"column": "設備"}], "cols": [], "measures": [{"agg": "sum", "column": "差"}]},
            "filters": [{"column": "差", "op": "in"}, {"column": "材質"}], "ops": {"start": "差", "color": "材質", "cls": ["差", "材質"]},
            "calc": {"formulas": {"差": "[甲] - [乙]", "一覧の式": "[甲]"}, "names": {}, "own": ["差"]}});
        let mut c = Compose::open(&p, &[], false);
        c.fields = Some(
            json!({"fields": [{"column": "甲"}, {"column": "乙"}, {"column": "差", "calc": true}, {"column": "壊", "error": "読めない"}]}),
        );
        c
    }

    #[test]
    fn a_new_column_is_checked_then_kept_in_the_panel() {
        let mut c = panel();
        c.calc_open("", "calc");
        let v = c.calc_vm().unwrap();
        assert_eq!((v.title.as_str(), v.go.as_str(), v.ok, v.del), ("計算列を作る", "作る", false, false));
        assert_eq!(c.calc_cols(), ["甲", "乙", "差"], "読めない列は部品に出さない");
        assert_eq!(v.parts.unwrap().formula, "[甲] + [乙]", "式が無ければ部品を開いて始める");
        assert_eq!(c.calc_save(false), None, "名前も式も無ければ置かない");
        let set = |c: &mut Compose, n: &str, e: &str| {
            let x = c.calc.as_mut().unwrap();
            (x.name, x.expr) = (n.into(), e.into());
            c.calc_vm().unwrap()
        };
        let v = set(&mut c, "甲", "[乙]");
        assert_eq!((v.ok, v.warn, v.msg.as_str()), (false, true, "同じ名前の列があります。別の名前にしてください"));
        let v = set(&mut c, "倍", "[乙] *");
        assert!(!v.ok && v.warn && !v.msg.is_empty(), "読めない式は理由を出す: {}", v.msg);
        let v = set(&mut c, " 倍 ", "[乙] * 2 ");
        assert_eq!((v.ok, v.warn, v.msg.as_str()), (true, false, "✓ 読める式です"));
        assert_eq!(c.calc_save(false).unwrap(), "計算列「倍」を作りました。左のカラムの札から使えます");
        assert_eq!(
            c.p["calc"],
            json!({"formulas": {"差": "[甲] - [乙]", "一覧の式": "[甲]", "倍": "[乙] * 2"}, "names": {}, "own": ["差", "倍"]})
        );
        assert!(c.calc.is_none() && c.fields.is_none(), "面を閉じ、カラムを読み直す");
    }

    #[test]
    fn renaming_and_removing_follow_every_use() {
        let mut c = panel();
        c.calc_open("差", "calc");
        assert_eq!((c.calc_vm().unwrap().go.as_str(), c.calc_vm().unwrap().parts), ("直す", None), "式があれば部品は畳んで始める");
        assert_eq!(c.calc_cols(), ["甲", "乙"], "直している列そのものは部品に出さない");
        c.calc.as_mut().unwrap().name = "厚み差".into();
        assert_eq!(c.calc_save(false).unwrap(), "計算列「厚み差」を直しました");
        assert_eq!((&c.p["body"]["rows"][0]["column"], &c.p["body"]["measures"][0]["column"]), (&json!("厚み差"), &json!("厚み差")));
        assert_eq!((&c.p["filters"][0]["column"], &c.p["period"]["column"]), (&json!("厚み差"), &json!("厚み差")));
        assert_eq!(c.p["ops"], json!({"start": "厚み差", "color": "材質", "cls": ["厚み差", "材質"]}));
        assert_eq!(c.p["calc"]["own"], json!(["厚み差"]));

        let mut c = panel();
        c.calc_open("差", "calc");
        assert_eq!(c.calc_save(true).unwrap(), "計算列「差」を消しました");
        assert_eq!(c.p["body"]["rows"], json!([{"column": "設備"}]));
        assert_eq!(c.p["body"]["measures"], json!([{"agg": "lots"}]), "値が無くなればロット数");
        assert_eq!((&c.p["filters"], &c.p["period"]), (&json!([{"column": "材質"}]), &Value::Null));
        assert_eq!(c.p["ops"], json!({"color": "材質", "cls": "材質"}));
        assert_eq!(c.p["calc"], json!({"formulas": {"一覧の式": "[甲]"}, "names": {}}), "一覧の式は残す");
    }
}

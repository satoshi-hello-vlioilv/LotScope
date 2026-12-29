//! 値の計算の段と割る数・基準の数（段 G2c-2b-2。今の画面の pivot-calc.js の html・prevHtml・remember と、dashboard-editor.js の
//! perHtml・popHtml・ownFormHtml・setPer・addBase・saveOwn・renameBase・値の札の決める数〈p%点の p・Cpk の規格〉）。
//!
//! 値の計算の段は ② の文のすぐ下の 1 段: 値ごとに、計算の式（四則演算）・変わり方（いまの総計 → 計算した総計）・よく使う計算・小数の桁・
//! 割る数（÷ 基準 ▾）・単位の字・見出しに式を出すか。式の読み方は窓の num_expr（今の画面の num-format.js の expr と同じ答え）。
//! 割る数の面と基準の数を値にする面は、組む所の右の欄に重ねる引き出し（基準の数ごとの例〈いちばん上の設備〉と総計・作った数を作る・直す）。

use super::compose::{Compose, BASE_FIXED, MAX_MEASURES};
use super::{fmt, panel};
use lotscope_core::num_expr;
use serde::Serialize;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

/// よく使う計算（QUICK）と小数の桁の札（DECS: 桁・字）。
pub const QUICK: [&str; 3] = ["÷1000", "×100", "÷60"];
pub const DECS: [(Option<u64>, &str); 5] = [(None, "自動"), (Some(0), "整数"), (Some(1), "1桁"), (Some(2), "2桁"), (Some(3), "3桁")];
/// 直の数を読む基準の数（BASE_SHIFT。作業日・直の分からないデータでは使えない）。
const BASE_SHIFT: [&str; 3] = ["稼働直", "1日の直数", "期間の直数"];
/// 作った数の式の案内（ownFormHtml の初めの字と、打つ間の字）。
pub const FORM_NOTE: &str =
    "式は決まった数（［稼働直］など）と ＋ − × ÷ で書きます。設備ごとに足さない式は、セルの数（総計は全設備の和）で計算します";
pub const FORM_NOTE_SHORT: &str = "式は決まった数（［稼働直］など）と ＋ − × ÷ で書きます";

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

fn arr(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or(&[])
}

/* ---- 計算の無い総計の覚え（remember） ---- */

/// 値の鍵（集計・列・決める数・基準の数。計算・表し方・割る数は除く）→ 計算の無い総計。
pub type Raws = BTreeMap<String, f64>;

fn raw_key(m: &Value) -> String {
    let t = |k: &str| match &m[k] {
        Value::Null => String::new(),
        Value::String(x) => x.clone(),
        v => v.to_string(),
    };
    ["agg", "column", "p", "lsl", "usl", "base"].map(t).join("\u{1f}")
}

fn grand(d: &Value, j: usize) -> Option<f64> {
    panel::cell(d, &[], &[]).and_then(|v| v.get(j)).and_then(Value::as_f64)
}

/// 答えを見て、計算・表し方・割る数の無い値の総計を覚える（今の画面の remember。答えの値の並び d.measures で見る）。
pub fn remember(raws: &mut Raws, d: &Value) {
    for (j, m) in arr(&d["measures"]).iter().enumerate() {
        let plain = ["expr", "show", "per"].iter().all(|k| !super::slice::truthy(&m[*k]));
        if let (true, Some(v)) = (plain, grand(d, j)) {
            raws.insert(raw_key(m), v);
        }
    }
}

/* ---- 基準の数（決まった数と作った数） ---- */

/// 基準の数の名前（baseNames: 決まった数・作った数の順）。
pub fn base_names(own: &Value) -> Vec<String> {
    BASE_FIXED.iter().map(|x| x.0.to_string()).chain(arr(own).iter().map(|o| s(o, "name").to_string())).collect()
}

/// 基準の数の中身（baseOf: 名前・数え方の字・単位・決まった数か・作った数の組み）。
#[derive(Clone, Debug, PartialEq)]
pub struct BaseInfo {
    pub name: String,
    pub how: String,
    pub unit: String,
    pub fixed: bool,
    pub own: Option<Value>,
}

pub fn base_of(name: &str, own: &Value) -> Option<BaseInfo> {
    if let Some(f) = BASE_FIXED.iter().find(|x| x.0 == name) {
        return Some(BaseInfo { name: name.into(), how: f.1.into(), unit: f.2.into(), fixed: true, own: None });
    }
    let o = arr(own).iter().find(|o| s(o, "name") == name)?;
    let how = num_expr::show_text(s(o, "expr")).replace(['[', ']'], "")
        + if super::slice::truthy(&o["each"]) { "（設備ごとに足す）" } else { "" };
    Some(BaseInfo { name: name.into(), how, unit: s(o, "unit").into(), fixed: false, own: Some(o.clone()) })
}

/// 作業日・直の分からないデータでは使えない基準の数か（直の数か、直の数を読む作った数）。
fn needs_shift(b: &BaseInfo) -> bool {
    BASE_SHIFT.contains(&b.name.as_str())
        || b.own.as_ref().is_some_and(|o| num_expr::var_names(s(o, "expr")).iter().any(|v| BASE_SHIFT.contains(&v.as_str())))
}

/// 基準の数の字（fmtBase: 小数 1 桁まで・% の数は % を付ける。無ければ –）。
fn base_text(v: Option<f64>, b: &BaseInfo) -> String {
    match v {
        None => "–".into(),
        Some(v) => fmt::upto(v, 1) + if b.unit == "%" { "%" } else { "" },
    }
}

/* ---- 値の計算の段の見せる値 ---- */

/// 変わり方（いまの総計 → 計算した総計。前が分からなければ「計 後」）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Out {
    pub before: Option<String>,
    pub after: String,
}

/// 値 1 つの段（.pc-item）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Item {
    pub i: usize,
    pub name: String,
    /// 読めない式の理由（打った字を当てられなかった。直すまで出す）
    pub bad: Option<String>,
    pub out: Option<Out>,
    /// 当てているよく使う計算・小数の桁
    pub quick: Option<String>,
    pub dec: Option<u64>,
    /// 割る数の札（None は出さない・Some("") は「基準」）
    pub per: Option<String>,
    /// 単位の欄の空のときの案内（いま付いている単位）
    pub unit_ph: String,
    /// 見出しに式を出さないか（式のある値だけ）
    pub head: Option<bool>,
}

impl Item {
    /// 計算も小数の桁も決めていない（誤りも無い）。
    pub fn plain(&self) -> bool {
        self.bad.is_none() && self.out.is_none() && self.quick.is_none() && self.dec.is_none()
    }
}

/// 値の計算の段（.pc-band）。all_head は式のある値が 2 つ以上のときの「すべての値で見出しに式を出す」、note は灰の札の知らせ。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Band {
    pub items: Vec<Item>,
    pub all_head: Option<bool>,
    pub note: bool,
}

/// 式から書いた字の空白を除いた形（cur: よく使う計算の札の on）。
fn cur(m: &Value) -> String {
    s(m, "expr").chars().filter(|c| !c.is_whitespace()).collect()
}

/// 値の名前（計算と割る数を除いた measName）。
pub fn bare_name(m: &Value) -> String {
    let mut b = m.clone();
    if let Some(o) = b.as_object_mut() {
        o.remove("expr");
        o.remove("per");
    }
    if !b["role"].is_null() && super::slice::truthy(&b["name"]) {
        return s(&b, "name").into();
    }
    super::compose::meas_label(&b)
}

impl Compose {
    /// 値の計算の段（calcBand。② の文の値の並びと同じ）。ans は組むパネルのいまの答え、raws は計算の無い総計の覚え、own は作った基準の数。
    pub fn band(&self, ans: Option<&Value>, raws: &Raws, own: &Value) -> Option<Band> {
        let ms = arr(&self.body()["measures"]);
        if ms.is_empty() {
            return None;
        }
        let ans = ans.filter(|a| a["cells"].is_array());
        let names = base_names(own);
        // 長期推移の「見るもの」が割る数を決める間は、割る数の札と灰の札の段（基準の数）を出さない
        let lt = super::ltkind::kind(&self.p).is_some();
        // 合わせるデータは割る数を持たない（割るのは「計算する」の式）
        let side = self.side.is_some();
        let fm = &self.p["fmt"];
        // 一覧の集計表の計算した後の数は、表と同じ桁（札だけ 623.884・表は 623.88 になった）
        let auto = |j: usize| {
            let vals = ans.into_iter().flat_map(|a| arr(&a["cells"])).filter_map(|c| c["v"][j].as_f64());
            super::ptable::auto_digits(vals)
        };
        let num = |v: f64, m: &Value, after: Option<usize>| match after {
            Some(j) if self.list && m["dec"].is_null() => panel::meas_fmt(fm, m).text_auto(v, auto(j)),
            _ => panel::meas_fmt(fm, m).text(v),
        };
        let items = ms
            .iter()
            .enumerate()
            .filter(|(_, m)| !lt || s(m, "agg") != "base")
            .map(|(j, m)| {
                let ex = num_expr::compile_with(s(m, "expr"), (!self.list).then_some(&names[..]), true).ok().flatten();
                Item {
                    i: j,
                    name: bare_name(m),
                    bad: self.pc_bad.get(&j).cloned(),
                    out: prev(m, j, ans, raws, ex.as_ref(), &num),
                    quick: QUICK.iter().find(|q| **q == cur(m)).map(|q| q.to_string()),
                    dec: m["dec"].as_u64(),
                    per: (s(m, "agg") != "base" && !lt && !side && !self.list).then(|| s(m, "per").to_string()),
                    unit_ph: if m["utext"].is_null() {
                        let hint = match &fm["utext"] {
                            Value::String(t) => t.clone(),
                            _ => panel::unit(&json!({"source": self.t()["source"]}), m),
                        };
                        if hint.is_empty() {
                            "書式のまま".into()
                        } else {
                            hint
                        }
                    } else {
                        "なし".into()
                    },
                    head: (!self.list && super::slice::truthy(&m["expr"])).then(|| super::slice::truthy(&m["hideExpr"])),
                }
            })
            .collect();
        let exprs = ms.iter().filter(|m| super::slice::truthy(&m["expr"])).count();
        Some(Band {
            items,
            all_head: (exprs >= 2 && !self.list)
                .then(|| ms.iter().all(|m| !super::slice::truthy(&m["expr"]) || !super::slice::truthy(&m["hideExpr"]))),
            note: !lt && ms.iter().any(|m| s(m, "agg") == "base"),
        })
    }
}

/// 変わり方（prevHtml）。割る数のある値は、計算の前（答えの pre か覚えた総計に式を当てた数。前の単位は「/直」を外した字・自然な桁）→ 割った後の総計。
/// 式だけの値は、覚えた総計 → 式を当てた数（基準の数を読む式〈［稼働直］〉はセルごとに違うので、後の総計だけ）。
fn prev(
    m: &Value,
    j: usize,
    d: Option<&Value>,
    raws: &Raws,
    ex: Option<&num_expr::Expr>,
    num: &dyn Fn(f64, &Value, Option<usize>) -> String,
) -> Option<Out> {
    let expr = s(m, "expr");
    let truthy = super::slice::truthy;
    if expr.is_empty() && !truthy(&m["per"]) {
        return None;
    }
    let after = d.and_then(|d| grand(d, j));
    let shown = truthy(&m["show"]);
    if truthy(&m["per"]) {
        let pre = d.and_then(|d| d["pre"].get(j)).and_then(Value::as_f64);
        let raw0 = if shown { None } else { pre.or_else(|| raws.get(&raw_key(m)).copied()) };
        let before = raw0.and_then(|r| match ex {
            Some(e) => e.apply_env(r, &|_| None),
            None if expr.is_empty() => Some(r),
            None => None,
        });
        let mut bare = m.clone();
        if let Some(o) = bare.as_object_mut() {
            o.remove("dec");
            if let Some(u) = m["utext"].as_str() {
                o.insert("utext".into(), json!(u.split('/').next().unwrap_or("")));
            }
        }
        let after = after?;
        return Some(Out { before: before.map(|b| num(b, &bare, None)), after: num(after, m, Some(j)) });
    }
    let has_name = expr.contains('[') || expr.contains('［');
    let raw = if shown || has_name { None } else { raws.get(&raw_key(m)).copied() };
    if let (Some(r), Some(e)) = (raw, ex) {
        let mut b = m.clone();
        b.as_object_mut().map(|o| o.remove("dec"));
        return Some(Out { before: Some(num(r, &b, None)), after: e.apply(r).map(|t| num(t, m, Some(j))).unwrap_or_else(|| "–".into()) });
    }
    after.map(|a| Out { before: None, after: num(a, m, Some(j)) })
}

/* ---- 値の計算の直し方 ---- */

/// 数を JSON の数に（今の画面の +x.value と同じく、整数は整数の字〈90・1〉で持つ。90.0 にしない）。
pub fn jnum(x: f64) -> Value {
    if x.fract() == 0. && x.abs() < 1e15 {
        json!(x as i64)
    } else {
        json!(x)
    }
}

/// いつも 0 で割る式の知らせ（読めるが、図も表も空になる）。
const BY_ZERO: &str = "0 で割るので計算できません";

/// どの数を入れても 0 で割る式か（基準の数を読む式は、数が決まるまで分からない）。
fn by_zero(txt: &str, e: &num_expr::Expr) -> bool {
    !txt.contains(['[', '［']) && e.apply(1.).is_none() && e.apply(2.5).is_none()
}

impl Compose {
    fn meas_mut(&mut self, i: usize) -> Option<&mut Map<String, Value>> {
        self.t_mut()["body"]["measures"].get_mut(i).and_then(Value::as_object_mut)
    }

    /// 式を当てる（PivotCalc の set）。読めなければ理由（当てない。直すまで段に出す）。→ 変わったか。
    /// 新しく式を当てた値は、見出しに式を出さない（既定）。式を外したら見出しの決めも外す。
    pub fn set_expr(&mut self, i: usize, txt: &str, own: &Value) -> Result<bool, String> {
        let txt = txt.trim();
        let names = base_names(own);
        let read = num_expr::compile_with(txt, (!self.list).then_some(&names[..]), true);
        if let Err(e) = read.and_then(|e| e.filter(|e| by_zero(txt, e)).map_or(Ok(()), |_| Err(BY_ZERO.to_string()))) {
            self.pc_bad.insert(i, e.clone());
            return Err(e);
        }
        self.pc_bad.remove(&i);
        let list = self.list;
        let Some(m) = self.meas_mut(i) else { return Ok(false) };
        if m.get("expr").and_then(Value::as_str).unwrap_or("") == txt {
            return Ok(false);
        }
        if txt.is_empty() {
            m.remove("expr");
            m.remove("hideExpr");
        } else {
            // 一覧の集計表の見出しは、いつも式を言う（見出しの切り替えが無い）
            if !list && !m.get("expr").is_some_and(super::slice::truthy) {
                m.insert("hideExpr".into(), json!(true));
            }
            m.insert("expr".into(), json!(txt));
        }
        Ok(true)
    }

    /// よく使う計算の札（押すと当てる・当てている札をもう一度押すと外す）。→ 当てた字。
    pub fn quick(&mut self, i: usize, q: &str, own: &Value) -> String {
        let on = self.body()["measures"].get(i).is_some_and(|m| cur(m) == q);
        let v = if on { "" } else { q };
        let _ = self.set_expr(i, v, own);
        v.to_string()
    }

    /// 打っている式を当てる。→ 変わったか（None: 読めない字だが、打っている途中〈「÷」だけ など〉なのでまだ責めずに待つ。待つ間の後に now で呼ぶ）。
    /// now は Enter・欄を出た。前から理由が出ていれば、字に合わせてすぐ直す。
    pub fn typed(&mut self, i: usize, v: &str, now: bool, own: &Value) -> Option<bool> {
        let had = self.pc_bad.contains_key(&i);
        match self.set_expr(i, v, own) {
            Ok(changed) => Some(changed),
            Err(_) if now || had => Some(false),
            Err(_) => {
                self.pc_bad.remove(&i);
                None
            }
        }
    }

    /// 小数の桁（None は自動。0〜6 に収める）。
    pub fn set_dec(&mut self, i: usize, dec: Option<u64>) {
        if let Some(m) = self.meas_mut(i) {
            match dec {
                Some(d) => m.insert("dec".into(), json!(d.min(6))),
                None => m.remove("dec"),
            };
        }
    }

    /// 単位の字。どれかの値に単位を決めたら、まだ決めていない値は「単位なし」にする（パネルの書式の単位を重ねない）。→ 変わったか。
    pub fn set_unit(&mut self, i: usize, v: &str) -> bool {
        let ms = match self.t_mut()["body"]["measures"].as_array_mut() {
            Some(ms) if i < ms.len() => ms,
            _ => return false,
        };
        if ms[i]["utext"].as_str() == Some(v) {
            return false;
        }
        for (j, x) in ms.iter_mut().enumerate() {
            if j == i {
                x["utext"] = json!(v);
            } else if x["utext"].is_null() {
                x["utext"] = json!("");
            }
        }
        true
    }

    /// 見出しに式を出さない（hide）・出す。
    pub fn set_head(&mut self, i: usize, hide: bool) {
        if let Some(m) = self.meas_mut(i) {
            if hide {
                m.insert("hideExpr".into(), json!(true));
            } else {
                m.remove("hideExpr");
            }
        }
    }

    /// すべての式のある値で、見出しに式を出す（show）・出さない。
    pub fn set_all_head(&mut self, show: bool) {
        for m in self.t_mut()["body"]["measures"].as_array_mut().into_iter().flatten() {
            let Some(o) = m.as_object_mut() else { continue };
            if !o.get("expr").is_some_and(super::slice::truthy) {
                continue;
            }
            if show {
                o.remove("hideExpr");
            } else {
                o.insert("hideExpr".into(), json!(true));
            }
        }
    }

    /// 値の札の決める数（p%点の p〈1〜99。読めなければ 90〉・Cpk の規格の下限 lsl・上限 usl〈空は外す〉）。
    /// → Ok(当てたか)・Err(知らせ。規格の下限か上限が要る・下限 < 上限)。打っている途中の字（「-」だけ など）は当てない。
    pub fn set_par(&mut self, i: usize, k: &str, v: &str) -> Result<bool, String> {
        let v = v.trim();
        let Some(m) = self.meas_mut(i) else { return Ok(false) };
        if k == "p" {
            let p = v.parse::<f64>().ok().filter(|x| *x != 0.).unwrap_or(90.).clamp(1., 99.);
            m.insert("p".into(), jnum(p));
            return Ok(true);
        }
        if v.is_empty() {
            m.remove(k);
        } else {
            let Ok(x) = v.parse::<f64>() else { return Ok(false) };
            m.insert(k.into(), jnum(x));
        }
        let (lo, hi) = (m.get("lsl").and_then(Value::as_f64), m.get("usl").and_then(Value::as_f64));
        match (lo, hi) {
            (None, None) => Err("Cpk は規格の下限か上限が要ります".into()),
            (Some(a), Some(b)) if a >= b => Err("規格は 下限 < 上限 にしてください".into()),
            _ => Ok(true),
        }
    }

    /// 割る数を当てる（setPer）。単位は「本/直」「t/直」に（見出しには式も割る数も出さない）。name が空なら割らない。
    pub fn set_per(&mut self, i: usize, name: &str, own: &Value) {
        let (work, fu) = (s(self.t(), "source") == "work", self.p["fmt"]["utext"].clone());
        let unit = base_of(name, own).map(|b| b.unit).unwrap_or_default();
        let Some(m) = self.meas_mut(i) else { return };
        let agg = m.get("agg").and_then(Value::as_str).unwrap_or("").to_string();
        let bare = match m.get("utext") {
            Some(Value::String(u)) => u.split('/').next().unwrap_or("").to_string(),
            Some(v) if !v.is_null() => v.to_string(),
            _ => match &fu {
                Value::String(u) => u.clone(),
                _ if agg == "lots" => if work { "本" } else { "ロット" }.into(),
                _ if agg == "count" => "件".into(),
                _ => String::new(),
            },
        };
        if name.is_empty() {
            m.remove("per");
            if m.get("utext").is_some_and(|u| !u.is_null()) {
                m.insert("utext".into(), json!(bare));
            }
            if !m.get("expr").is_some_and(super::slice::truthy) {
                m.remove("hideExpr");
            }
            return;
        }
        m.insert("per".into(), json!(name));
        let u = if !unit.is_empty() && unit != "%" { unit } else { name.to_string() };
        m.insert("utext".into(), json!(format!("{bare}/{u}")));
        m.insert("hideExpr".into(), json!(true));
        if m.get("dec").is_none_or(Value::is_null) {
            m.insert("dec".into(), json!(if agg == "lots" || agg == "count" { 2 } else { 1 }));
        }
    }

    /// 基準の数を値にする（addBase。灰の札）。→ 知らせ（もうある・値は 6 つまで）。
    pub fn add_base(&mut self, name: &str, own: &Value) -> Result<(), String> {
        let Some(b) = base_of(name, own) else { return Ok(()) };
        let ms = arr(&self.body()["measures"]);
        if ms.iter().any(|m| s(m, "agg") == "base" && s(m, "base") == name) {
            return Err(format!("「{name}」はもう値にあります"));
        }
        if ms.len() >= MAX_MEASURES {
            return Err(format!("値は {MAX_MEASURES} つまでです"));
        }
        let dec = if b.fixed || b.unit == "%" { 0 } else { 1 };
        if let Some(l) = self.t_mut()["body"]["measures"].as_array_mut() {
            l.push(json!({"agg": "base", "base": name, "utext": b.unit, "dec": dec}));
        }
        Ok(())
    }
}

/// 名前を変えた作った数に、値（割る数・基準の数の値・式の［名前］）を付いていかせる（renameBase）。
pub fn rename_base(x: &mut Value, from: &str, to: &str) {
    for m in x["body"]["measures"].as_array_mut().into_iter().flatten() {
        if s(m, "per") == from {
            m["per"] = json!(to);
        }
        if s(m, "agg") == "base" && s(m, "base") == from {
            m["base"] = json!(to);
        }
        if let Some(e) = m["expr"].as_str() {
            m["expr"] = json!(rename_in(e, from, to));
        }
    }
}

/// 式の［名前］（全角の括弧も・中の前後の空白は無視）の from を [to] に。
fn rename_in(e: &str, from: &str, to: &str) -> String {
    let cs: Vec<char> = e.chars().collect();
    let (open, close) = (|c: char| c == '[' || c == '［', |c: char| c == ']' || c == '］');
    let mut out = String::new();
    let mut k = 0;
    while k < cs.len() {
        if open(cs[k]) {
            if let Some(end) = cs[k + 1..].iter().position(|c| open(*c) || close(*c)).map(|p| p + k + 1).filter(|p| close(cs[*p])) {
                let inner: String = cs[k + 1..end].iter().collect();
                if inner.trim() == from {
                    out.push_str(&format!("[{to}]"));
                } else {
                    out.extend(&cs[k..=end]);
                }
                k = end + 1;
                continue;
            }
        }
        out.push(cs[k]);
        k += 1;
    }
    out
}

/* ---- 割る数の面・基準の数を値にする面（引き出し） ---- */

/// 開いている面（i は値の番号。None は基準の数を値に足す面）と、作った数を作る・直す所。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PerPop {
    pub i: Option<usize>,
    pub form: Option<OwnForm>,
}

/// 作った数を作る・直す所（名前・式・単位の字は打つ欄が持つ）。was は直す前の名前（作るときは空）。msg は知らせと、読めない印。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OwnForm {
    pub was: String,
    pub each: bool,
    pub msg: (String, bool),
}

/// 基準の数ごとの例（いちばん上の設備）と総計（同じデータ・期間・条件で、行＝設備）。key は数えた組み（変われば数え直す）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Nums {
    pub key: String,
    pub rows: Option<BTreeMap<String, [Option<f64>; 2]>>,
    pub ex: String,
    pub busy: bool,
    pub err: String,
}

/// 面の 1 行（.cp-it）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PopItem {
    pub name: String,
    pub how: String,
    pub ex: String,
    pub tot: String,
    /// 使えない（作業日・直の分からないデータ）・もう値にある・作った数（✎ で直せる）・選んでいる
    pub off: bool,
    pub had: bool,
    pub edit: bool,
    pub on: bool,
}

/// 作った数を作る・直す所の見せる値。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FormVm {
    pub title: String,
    pub each: bool,
    pub msg: String,
    pub bad: bool,
    pub save: String,
}

/// 面の見せる値。none は「なし（割らない）」（割る数の面だけ。押せるか）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PopVm {
    /// 開いた札（値の番号。None は基準の数を値に足す面）
    pub at: Option<usize>,
    pub add: bool,
    pub title: String,
    pub ex_head: String,
    pub fixed: Vec<PopItem>,
    pub own: Vec<PopItem>,
    pub note: Option<String>,
    pub none: Option<bool>,
    pub form: Option<FormVm>,
}

impl Compose {
    fn is_work(&self) -> bool {
        s(self.t(), "source") == "work"
    }

    /// 数える組みの鍵（numKey）。
    pub fn nums_key(&self, own: &Value) -> String {
        let p = &self.p;
        json!([p["source"], p["equips"], p["filters"], p["search"], p["period"], p["basis"], own]).to_string()
    }

    /// 数える問い合わせ（loadBaseNums: 6 つずつ）。名前の並びと、/api/dashboard/query に送る物。作業実績でなければ直の数を読む物は数えない。
    pub fn nums_asks(&self, own: &Value) -> Vec<(Vec<String>, Value)> {
        let work = self.is_work();
        let names: Vec<String> =
            base_names(own).into_iter().filter(|n| work || base_of(n, own).is_some_and(|b| !needs_shift(&b))).collect();
        names
            .chunks(6)
            .map(|part| {
                let mut q = self.p.clone();
                if let Some(o) = q.as_object_mut() {
                    for k in ["link", "groups", "esplit"] {
                        o.remove(k);
                    }
                }
                q["id"] = json!("capnums");
                q["visual"] = json!("none");
                q["body"] = json!({"rows": if work { json!([{"column": "@equip", "part": ""}]) } else { json!([]) }, "cols": [], "grand": true,
                    "measures": part.iter().map(|n| json!({"agg": "base", "base": n})).collect::<Vec<_>>(), "bases": own});
                (part.to_vec(), json!({"panel": q}))
            })
            .collect()
    }

    /// 数えた答えを入れる（答えに cells が無ければ、その理由で止める）。
    pub fn nums_take(&mut self, key: &str, got: Vec<(Vec<String>, Result<Value, String>)>) {
        if self.nums.key != key {
            return;
        }
        let mut rows = BTreeMap::new();
        let (mut ex, mut err) = (String::new(), String::new());
        for (part, r) in got {
            let d = match r {
                Ok(d) if d["cells"].is_array() => d,
                Ok(d) => {
                    err = s(&d, "error").to_string();
                    break;
                }
                Err(_) => break,
            };
            let first = d["orders"][0][0].as_str().map(str::to_string);
            if let Some(f) = &first {
                ex = d["labels"][0][f].as_str().filter(|x| !x.is_empty()).unwrap_or(f).to_string();
            }
            let tot = panel::cell(&d, &[], &[]);
            let one = first.as_deref().and_then(|f| panel::cell(&d, &[f], &[]));
            for (k, n) in part.iter().enumerate() {
                let v = |c: Option<&[Value]>| c.and_then(|v| v.get(k)).and_then(Value::as_f64);
                rows.insert(n.clone(), [v(one), v(tot)]);
            }
        }
        self.nums = Nums { key: key.into(), rows: Some(rows), ex, busy: false, err };
    }

    /// 面を開く（openPop。同じ札をもう一度押すと閉じる）。→ 数え直すか。
    pub fn pop_toggle(&mut self, i: Option<usize>, own: &Value) -> bool {
        if self.per_pop.as_ref().is_some_and(|p| p.i == i) {
            self.per_pop = None;
            return false;
        }
        self.per_pop = Some(PerPop { i, form: None });
        let key = self.nums_key(own);
        if self.nums.key == key && (self.nums.rows.is_some() || self.nums.busy) {
            return false;
        }
        self.nums = Nums { key, busy: true, ..Default::default() };
        true
    }

    /// 作った数を作る所・直す所を開く（was が空なら作る）。→ 打つ欄に入れる字（名前・式・単位）。
    pub fn form_open(&mut self, was: &str, own: &Value) -> (String, String, String) {
        let o = arr(own).iter().find(|o| !was.is_empty() && s(o, "name") == was).cloned().unwrap_or(Value::Null);
        let expr = s(&o, "expr").to_string();
        let msg = form_msg(&expr, true);
        if let Some(p) = self.per_pop.as_mut() {
            p.form = Some(OwnForm { was: was.into(), each: super::slice::truthy(&o["each"]), msg });
        }
        (s(&o, "name").into(), expr, s(&o, "unit").into())
    }

    /// 作る所の式を打った（打つ間の知らせ）。
    pub fn form_typed(&mut self, expr: &str) {
        if let Some(f) = self.per_pop.as_mut().and_then(|p| p.form.as_mut()) {
            f.msg = form_msg(expr, false);
        }
    }

    /// 作った数を作る・直す（saveOwn）。→ Ok(新しい並び・名前を変えたなら（前, 後）)・Err は知らせ（所に出す）。
    pub fn form_save(&mut self, name: &str, expr: &str, unit: &str, own: &Value) -> Result<(Value, Option<(String, String)>), String> {
        let Some(f) = self.per_pop.as_ref().and_then(|p| p.form.clone()) else { return Err(String::new()) };
        let name: String = name.trim().chars().take(16).collect();
        let expr: String = expr.trim().chars().take(60).collect();
        let fail = |me: &mut Self, m: String| {
            if let Some(x) = me.per_pop.as_mut().and_then(|p| p.form.as_mut()) {
                x.msg = (m.clone(), true);
            }
            Err(m)
        };
        if name.is_empty() || name.contains(['[', ']']) {
            return fail(self, "名前を入れてください（［］は使えません）".into());
        }
        if BASE_FIXED.iter().any(|x| x.0 == name) || arr(own).iter().any(|b| s(b, "name") == name && name != f.was) {
            return fail(self, format!("「{name}」はもうあります。ほかの名前にしてください"));
        }
        let fixed: Vec<String> = BASE_FIXED.iter().map(|x| x.0.to_string()).collect();
        match num_expr::compile_with(&expr, Some(&fixed), false) {
            Ok(Some(_)) => {}
            Ok(None) => return fail(self, "式を入れてください".into()),
            Err(e) => return fail(self, e),
        }
        let mut item = json!({"name": name, "expr": expr});
        if f.each {
            item["each"] = json!(true);
        }
        let unit: String = unit.trim().chars().take(6).collect();
        if !unit.is_empty() {
            item["unit"] = json!(unit);
        }
        let list: Vec<Value> = if f.was.is_empty() {
            arr(own).iter().cloned().chain([item]).collect()
        } else {
            arr(own).iter().map(|b| if s(b, "name") == f.was { item.clone() } else { b.clone() }).collect()
        };
        let ren = (!f.was.is_empty() && f.was != name).then(|| (f.was.clone(), name.clone()));
        if let Some((a, b)) = &ren {
            rename_base(&mut self.p, a, b);
        }
        if let Some(p) = self.per_pop.as_mut() {
            p.form = None;
        }
        self.nums.key.clear();
        Ok((Value::Array(list), ren))
    }

    /// 面の見せる値。
    pub fn pop_vm(&self, own: &Value) -> Option<PopVm> {
        let pp = self.per_pop.as_ref()?;
        let ms = arr(&self.body()["measures"]);
        let m = pp.i.and_then(|i| ms.get(i));
        if let Some(f) = &pp.form {
            return Some(PopVm {
                at: pp.i,
                add: pp.i.is_none(),
                title: if f.was.is_empty() { "基準の数を作る".into() } else { format!("「{}」を直す", f.was) },
                ex_head: String::new(),
                fixed: vec![],
                own: vec![],
                note: None,
                none: None,
                form: Some(FormVm {
                    title: String::new(),
                    each: f.each,
                    msg: f.msg.0.clone(),
                    bad: f.msg.1,
                    save: if f.was.is_empty() { "作る" } else { "直す" }.into(),
                }),
            });
        }
        let sel = m.map(|m| s(m, "per").to_string()).unwrap_or_default();
        let have: Vec<&str> =
            if m.is_some() { vec![] } else { ms.iter().filter(|x| s(x, "agg") == "base").map(|x| s(x, "base")).collect() };
        let (work, rows) = (self.is_work(), self.nums.rows.clone().unwrap_or_default());
        let item = |n: &str| {
            let b = base_of(n, own).unwrap_or(BaseInfo { name: n.into(), how: String::new(), unit: String::new(), fixed: true, own: None });
            let off = !work && needs_shift(&b);
            let r = rows.get(n).copied().unwrap_or([None, None]);
            PopItem {
                name: n.into(),
                how: b.how.clone(),
                ex: if off { "–".into() } else { base_text(r[0], &b) },
                tot: if off { "–".into() } else { base_text(r[1], &b) },
                off,
                had: have.contains(&n),
                edit: b.own.is_some(),
                on: !sel.is_empty() && n == sel,
            }
        };
        Some(PopVm {
            at: pp.i,
            add: pp.i.is_none(),
            title: match m {
                Some(m) => format!("「{}」を割る数（あたり）", bare_name(m)),
                None => "基準の数を値に（表の列として足す）".into(),
            },
            ex_head: if self.nums.ex.is_empty() { "例".into() } else { format!("例 {}", self.nums.ex) },
            fixed: BASE_FIXED.iter().map(|x| item(x.0)).collect(),
            own: arr(own).iter().map(|o| item(s(o, "name"))).collect(),
            note: if self.nums.busy {
                Some("数を数えています…".into())
            } else {
                (!self.nums.err.is_empty()).then(|| self.nums.err.clone())
            },
            none: m.map(|_| !sel.is_empty()),
            form: None,
        })
    }
}

/// 作る所の式の知らせ（初め: 読めなければ理由・読めれば長い案内／打つ間: 字があって読めなければ理由・ほかは短い案内）。
fn form_msg(expr: &str, first: bool) -> (String, bool) {
    let fixed: Vec<String> = BASE_FIXED.iter().map(|x| x.0.to_string()).collect();
    let err = if expr.is_empty() && first { None } else { num_expr::compile_with(expr, Some(&fixed), false).err() };
    match err {
        Some(e) if first || !expr.trim().is_empty() => (e, true),
        _ => ((if first { FORM_NOTE } else { FORM_NOTE_SHORT }).into(), false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::compose::own_default;

    fn c(ms: Value) -> Compose {
        Compose::open(&json!({"id": "p", "visual": "time", "source": "work", "body": {"rows": [], "measures": ms}}), &[], false)
    }

    /// 読めない式の知らせは、その値の物: 値を外す・並べ替える・集計を替えると、隣の値の誤りには移らない。
    #[test]
    fn a_bad_expr_never_moves_to_its_neighbour() {
        let own = own_default();
        let bad = || {
            let mut x = c(json!([{"agg": "sum", "column": "重量"}, {"agg": "sum", "column": "板幅"}]));
            assert!(x.set_expr(0, "÷", &own).is_err());
            x
        };
        let mut x = bad();
        x.remove_value(0);
        assert!(x.pc_bad.is_empty(), "外した");
        let mut x = bad();
        let mut l = x.dnd_lists();
        l.vals.reverse();
        x.set_lists(l);
        assert!(x.pc_bad.is_empty(), "並べ替えた");
        let mut x = bad();
        x.set_agg(0, "avg");
        assert!(x.pc_bad.is_empty(), "集計を替えた");
        let mut x = bad();
        let l = x.dnd_lists();
        x.set_lists(l);
        assert!(x.pc_bad.contains_key(&0), "行・列だけを動かしたら残る");
    }

    #[test]
    fn expr_sets_hides_and_clears() {
        let own = own_default();
        let mut x = c(json!([{"agg": "sum", "column": "重量"}]));
        assert!(x.set_expr(0, "÷", &own).is_err());
        assert!(x.pc_bad.contains_key(&0));
        assert_eq!(x.set_expr(0, " ÷1000 ", &own), Ok(true));
        assert!(x.pc_bad.is_empty());
        assert_eq!(x.body()["measures"][0], json!({"agg": "sum", "column": "重量", "expr": "÷1000", "hideExpr": true}));
        // 式を書き替えただけなら見出しの決めはそのまま・外したら見出しの決めも外す
        x.set_head(0, false);
        assert_eq!(x.set_expr(0, "×100", &own), Ok(true));
        assert!(x.body()["measures"][0]["hideExpr"].is_null());
        assert_eq!(x.quick(0, "×100", &own), "");
        assert_eq!(x.body()["measures"][0], json!({"agg": "sum", "column": "重量"}));
        // 基準の数の名前は使える・知らない名前は読めない
        assert_eq!(x.set_expr(0, "÷[稼働直]", &own), Ok(true));
        assert_eq!(x.set_expr(0, "÷[無い]", &own), Err("「無い」という基準の数はありません".into()));
    }

    #[test]
    fn unit_marks_the_others_unitless() {
        let mut x = c(json!([{"agg": "sum", "column": "重量"}, {"agg": "lots"}, {"agg": "count", "utext": "件"}]));
        assert!(x.set_unit(0, "t"));
        assert!(!x.set_unit(0, "t"));
        let ms = &x.body()["measures"];
        assert_eq!((ms[0]["utext"].clone(), ms[1]["utext"].clone(), ms[2]["utext"].clone()), (json!("t"), json!(""), json!("件")));
    }

    #[test]
    fn per_sets_units_and_digits_like_the_web() {
        let own = own_default();
        let mut x =
            c(json!([{"agg": "lots"}, {"agg": "sum", "column": "重量", "utext": "t"}, {"agg": "sum", "column": "重量", "expr": "÷1000"}]));
        x.set_per(0, "稼働直", &own);
        x.set_per(1, "換算稼働日", &own);
        x.set_per(2, "稼働率", &own);
        let ms = x.body()["measures"].clone();
        assert_eq!(ms[0], json!({"agg": "lots", "per": "稼働直", "utext": "本/直", "hideExpr": true, "dec": 2}));
        assert_eq!(ms[1], json!({"agg": "sum", "column": "重量", "utext": "t/日", "per": "換算稼働日", "hideExpr": true, "dec": 1}));
        assert_eq!(ms[2]["utext"], json!("/稼働率"));
        // 外すと「/直」を外した字に戻り、式の無い値は見出しの決めも外す
        x.set_per(0, "", &own);
        assert_eq!(x.body()["measures"][0], json!({"agg": "lots", "utext": "本", "dec": 2}));
        x.set_per(2, "", &own);
        assert_eq!(x.body()["measures"][2]["hideExpr"], json!(true));
    }

    #[test]
    fn base_values_and_params() {
        let own = own_default();
        let mut x = c(json!([{"agg": "cpk", "column": "板厚"}]));
        assert_eq!(x.add_base("稼働率", &own), Ok(()));
        assert_eq!(x.add_base("稼働率", &own), Err("「稼働率」はもう値にあります".into()));
        assert_eq!(x.body()["measures"][1], json!({"agg": "base", "base": "稼働率", "utext": "%", "dec": 0}));
        // 打っている途中の字（「-」だけ）は当てない・空にすると規格が要ると言う
        assert_eq!(x.set_par(0, "lsl", "-"), Ok(false));
        assert_eq!(x.set_par(0, "lsl", ""), Err("Cpk は規格の下限か上限が要ります".into()));
        assert_eq!(x.set_par(0, "lsl", "2"), Ok(true));
        assert_eq!(x.set_par(0, "usl", "1.5"), Err("規格は 下限 < 上限 にしてください".into()));
        assert_eq!(x.set_par(0, "usl", "3"), Ok(true));
        assert_eq!(x.set_par(0, "p", "120"), Ok(true));
        assert_eq!(x.body()["measures"][0]["p"], json!(99), "整数は整数の字で持つ（今の画面の +x.value）");
    }

    #[test]
    fn band_shows_before_and_after() {
        let own = own_default();
        let mut x = c(
            json!([{"agg": "sum", "column": "重量", "expr": "÷1000", "utext": "t", "dec": 1}, {"agg": "lots", "per": "稼働直", "utext": "本/直", "dec": 2}]),
        );
        let mut raws = Raws::new();
        remember(&mut raws, &json!({"measures": [{"agg": "sum", "column": "重量"}], "cells": [{"r": [], "c": [], "v": [3720800.0]}]}));
        let d = json!({"cells": [{"r": [], "c": [], "v": [3720.8, 5.25]}], "pre": [null, 322.0]});
        let b = x.band(Some(&d), &raws, &own).unwrap();
        assert_eq!(b.items[0].out, Some(Out { before: Some("3,720,800t".into()), after: "3,720.8t".into() }));
        assert_eq!(b.items[1].out, Some(Out { before: Some("322本".into()), after: "5.25本/直".into() }));
        assert_eq!((b.items[0].per.clone(), b.items[1].per.clone()), (Some(String::new()), Some("稼働直".into())));
        assert_eq!(b.items[0].quick.as_deref(), Some("÷1000"));
        assert_eq!(b.all_head, None);
        // 覚えが無ければ後の総計だけ
        x.set_dec(0, None);
        let b = x.band(Some(&d), &Raws::new(), &own).unwrap();
        assert_eq!(b.items[0].out, Some(Out { before: None, after: "3,720.8t".into() }));
    }

    #[test]
    fn rename_follows_names() {
        let mut p = json!({"body": {"measures": [{"agg": "base", "base": "稼働率"}, {"agg": "sum", "per": "稼働率", "expr": "÷［ 稼働率 ］×[稼働直]"}]}});
        rename_base(&mut p, "稼働率", "稼働の率");
        assert_eq!(p["body"]["measures"][0]["base"], json!("稼働の率"));
        assert_eq!(p["body"]["measures"][1]["per"], json!("稼働の率"));
        assert_eq!(p["body"]["measures"][1]["expr"], json!("÷[稼働の率]×[稼働直]"));
    }

    #[test]
    fn form_checks_like_the_web() {
        let own = own_default();
        let mut x = c(json!([{"agg": "lots"}]));
        x.pop_toggle(Some(0), &own);
        assert_eq!(x.form_open("", &own), (String::new(), String::new(), String::new()));
        assert_eq!(x.pop_vm(&own).unwrap().form.unwrap().msg, FORM_NOTE);
        assert_eq!(x.form_save("", "", "", &own), Err("名前を入れてください（［］は使えません）".into()));
        assert_eq!(x.form_save("稼働率", "[稼働直]", "", &own), Err("「稼働率」はもうあります。ほかの名前にしてください".into()));
        assert_eq!(x.form_save("新", "", "", &own), Err("式を入れてください".into()));
        assert_eq!(x.form_save("新", "x+1", "", &own), Err("基準の数の式に値（x）は使えません".into()));
        let (list, ren) = x.form_save("新", "[稼働日]×2", "日", &own).unwrap();
        assert_eq!(list[2], json!({"name": "新", "expr": "[稼働日]×2", "unit": "日"}));
        assert_eq!(ren, None);
        // 直すと名前の変わりを返す
        x.form_open("稼働率", &list);
        let (_, ren) = x.form_save("稼働の率", "[稼働直]÷[期間の直数]×100", "%", &list).unwrap();
        assert_eq!(ren, Some(("稼働率".into(), "稼働の率".into())));
    }

    #[test]
    fn pop_lists_numbers_and_marks() {
        let own = own_default();
        let mut x = c(json!([{"agg": "base", "base": "稼働日"}, {"agg": "lots", "per": "稼働直"}]));
        assert!(x.pop_toggle(None, &own));
        let key = x.nums.key.clone();
        let asks = x.nums_asks(&own);
        assert_eq!(asks.iter().map(|a| a.0.len()).collect::<Vec<_>>(), vec![6, 1]);
        let d = |vs: Vec<f64>| {
            Ok(
                json!({"orders": [["CR1"]], "labels": [{"CR1": "CR1"}], "cells": [{"r": [], "c": [], "v": vs.clone()}, {"r": ["CR1"], "c": [], "v": vs}]}),
            )
        };
        x.nums_take(&key, vec![(asks[0].0.clone(), d(vec![60., 20., 3., 31., 93., 20.])), (asks[1].0.clone(), d(vec![64.5]))]);
        let v = x.pop_vm(&own).unwrap();
        assert_eq!((v.title.as_str(), v.ex_head.as_str(), v.none), ("基準の数を値に（表の列として足す）", "例 CR1", None));
        assert!(v.fixed[1].had && !v.fixed[0].had);
        assert_eq!((v.own[1].tot.as_str(), v.own[1].edit), ("64.5%", true));
        assert_eq!(v.own[0].how, "稼働直÷1日の直数（設備ごとに足す）");
        // 割る数の面は選んでいる数に印・なし（割らない）は押せる
        assert!(!x.pop_toggle(Some(1), &own));
        let v = x.pop_vm(&own).unwrap();
        assert!(v.fixed[0].on);
        assert_eq!(v.none, Some(true));
        assert_eq!(v.title, "「ロット数」を割る数（あたり）");
    }

    /// いつも 0 で割る式は当てずに、わけを言う（図も表も、理由なしに空になった）。0 にならない数もある式は当てる。
    #[test]
    fn a_calc_that_always_divides_by_zero_is_refused() {
        let mut x = Compose { list: true, p: json!({"body": {"measures": [{"agg": "sum", "column": "重量"}]}}), ..Default::default() };
        assert_eq!(x.set_expr(0, "÷0", &Value::Null), Err(BY_ZERO.to_string()));
        assert!(x.pc_bad.contains_key(&0) && x.p["body"]["measures"][0]["expr"].is_null());
        assert_eq!(x.set_expr(0, "100÷(x-1)", &Value::Null), Ok(true));
    }

    /// 一覧の集計表の札は、表と同じ桁で書く。
    #[test]
    fn the_total_in_the_band_has_the_digits_of_the_table() {
        let ms = json!([{"agg": "sum", "column": "重量", "expr": "÷1000"}]);
        let d = json!({"measures": ms, "cells": [{"r": ["a"], "c": [], "v": [12.3456]}, {"r": [], "c": [], "v": [623.884]}]});
        let mut x = Compose { list: true, p: json!({"body": {"measures": ms}}), ..Default::default() };
        let after = |x: &Compose| x.band(Some(&d), &Raws::new(), &Value::Null).unwrap().items[0].out.clone().unwrap().after;
        assert_eq!(after(&x), "623.88");
        x.list = false;
        assert_eq!(after(&x), "623.884");
    }
}

//! 数の表示形式（Excel の「セルの書式設定 → 表示形式」と同じ書式コード）。今の画面の num-format.js の format・check・hasLiteral・bare・build と同じ答え。
//!
//! 読めるコード（num-format.js の頭の説明と同じ）: 区分は ; で 4 つまで（正;負;0;文字）・[>=100] などの条件・[赤] [Red] などの字の色・
//! 0 # ? . ,（桁区切り・数の欄の後ろなら 1,000 で割る）・%・E+00 E-00・"字" と \字・_x（空白）・*x（読み飛ばす）・@・General・G/標準・標準。
//! 事例の表は今の画面と同じ program/tests/fixtures/num_format_cases.json（cases・built・warns は Excel の決まりから人が決めた答え、
//! grid は今の画面の答えを焼いた物）。今の画面の癖（数の欄より前の「,」は字の並びの最後に付く・整数の欄の無いコードは整数の桁を出さない・
//! General の指数の形で末尾に 0 が無いと小文字の e のまま など）も同じに写す。

use super::fmt::{round_dec, Digits};
use serde_json::Value;

/// 字の色（[赤] [Red] など）。
const COLORS: [(&str, &str); 16] = [
    ("red", "#c62828"),
    ("赤", "#c62828"),
    ("blue", "#1f5fbf"),
    ("青", "#1f5fbf"),
    ("green", "#2e7d32"),
    ("緑", "#2e7d32"),
    ("yellow", "#8a6d00"),
    ("黄", "#8a6d00"),
    ("magenta", "#a3218e"),
    ("紫", "#a3218e"),
    ("cyan", "#00838f"),
    ("水", "#00838f"),
    ("black", "#1f2933"),
    ("黒", "#1f2933"),
    ("white", "#ffffff"),
    ("白", "#ffffff"),
];

/// 表示形式の分類（鍵・名前。標準は ""）。
pub const CATS: [(&str, &str); 6] =
    [("", "標準"), ("num", "数値"), ("cur", "通貨"), ("pct", "パーセンテージ"), ("sci", "指数"), ("custom", "ユーザー定義")];
/// 負の数の形（鍵・-1234 の見本の名前）。
pub const NEGS: [(&str, &str); 5] =
    [("minus", "-1,234"), ("tri", "▲1,234"), ("paren", "(1,234)"), ("red", "-1,234（赤）"), ("redtri", "▲1,234（赤）")];

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Lit(String),
    /// 数の欄（0 # ?）・小数の所か・指数の所か
    D {
        c: char,
        frac: bool,
        exp: bool,
    },
    Dot,
    Comma,
    Pct,
    Exp {
        plus: bool,
    },
    At,
    Gen,
}

#[derive(Clone, Debug, PartialEq)]
struct Cond {
    op: String,
    v: f64,
}

#[derive(Clone, Debug)]
struct Section {
    cond: Option<Cond>,
    color: String,
    toks: Vec<Tok>,
    group: bool,
    scale: i32,
    warn: Vec<String>,
}

/// 区分に分ける（"…"・\x・_x・*x・[…] の中の ; は区切りでない）。4 つまで。
fn split(code: &[char]) -> Vec<Vec<char>> {
    let (mut out, mut cur, mut q) = (Vec::new(), Vec::new(), false);
    let mut i = 0;
    while i < code.len() {
        let ch = code[i];
        if q {
            cur.push(ch);
            if ch == '"' {
                q = false;
            }
        } else if ch == '"' {
            q = true;
            cur.push(ch);
        } else if matches!(ch, '\\' | '_' | '*') {
            cur.push(ch);
            if let Some(&n) = code.get(i + 1) {
                cur.push(n);
            }
            i += 1;
        } else if ch == '[' && code[i + 1..].contains(&']') {
            let j = i + 1 + code[i + 1..].iter().position(|&c| c == ']').unwrap_or(0);
            cur.extend_from_slice(&code[i..=j]);
            i = j;
        } else if ch == ';' {
            out.push(std::mem::take(&mut cur));
        } else {
            cur.push(ch);
        }
        i += 1;
    }
    out.push(cur);
    out.truncate(4);
    out
}

/// "…" と \x を外した字（unquote）。
fn unquote(s: &[char]) -> String {
    let mut a = Vec::new();
    let mut i = 0;
    while i < s.len() {
        if s[i] == '"' {
            if let Some(j) = s[i + 1..].iter().position(|&c| c == '"') {
                a.extend_from_slice(&s[i + 1..i + 1 + j]);
                i += j + 2;
                continue;
            }
        }
        a.push(s[i]);
        i += 1;
    }
    let mut out = String::new();
    let mut k = 0;
    while k < a.len() {
        if a[k] == '\\' && k + 1 < a.len() {
            out.push(a[k + 1]);
            k += 2;
        } else {
            out.push(a[k]);
            k += 1;
        }
    }
    out
}

fn lower(s: &[char]) -> Vec<char> {
    s.iter().map(|c| c.to_ascii_lowercase()).collect()
}

/// General・G/標準 の、いちばん左の位置と長さ。
fn find_general(s: &[char]) -> Option<(usize, usize)> {
    let l = lower(s);
    let pats: [Vec<char>; 2] = ["general".chars().collect(), "g/標準".chars().collect()];
    (0..l.len()).find_map(|i| pats.iter().find(|p| l[i..].starts_with(p)).map(|p| (i, p.len())))
}

/// 条件の [ ] の中（<=100 など）。
fn cond_of(b: &str) -> Option<Cond> {
    let op = ["<=", ">=", "<>", "<", ">", "="].into_iter().find(|o| b.starts_with(o))?;
    let rest = b[op.len()..].trim_start();
    let num_ok = {
        let t = rest.strip_prefix('-').unwrap_or(rest);
        let (m, e) = match t.find(['e', 'E']) {
            Some(k) => (&t[..k], Some(&t[k + 1..])),
            None => (t, None),
        };
        !m.is_empty()
            && m.chars().all(|c| c.is_ascii_digit() || c == '.')
            && e.is_none_or(|e| {
                let e = e.strip_prefix(['+', '-']).unwrap_or(e);
                !e.is_empty() && e.chars().all(|c| c.is_ascii_digit())
            })
    };
    num_ok.then(|| Cond { op: op.into(), v: js_number(rest) })
}

/// Number(字)（読めなければ NaN）。
fn js_number(s: &str) -> f64 {
    let t = s.trim();
    if t.is_empty() {
        return 0.;
    }
    t.parse::<f64>().unwrap_or(f64::NAN)
}

/// 1 つの区分を読む。
fn section(src: &[char]) -> Section {
    let mut s: &[char] = src;
    let (mut cond, mut color, mut warn) = (None, String::new(), Vec::new());
    loop {
        let lead = s.iter().take_while(|c| c.is_whitespace()).count();
        if s.get(lead) != Some(&'[') {
            break;
        }
        let Some(j) = s[lead + 1..].iter().position(|&c| c == ']') else { break };
        let inner: String = s[lead + 1..lead + 1 + j].iter().collect();
        let b = inner.trim();
        if let Some(c) = cond_of(b) {
            cond = Some(c);
        } else if let Some((_, c)) = COLORS.iter().find(|(k, _)| *k == b.to_lowercase() || *k == b) {
            color = (*c).into();
        } else if b.get(..5).is_some_and(|h| h.eq_ignore_ascii_case("color")) && b.len() > 5 && b[5..].chars().all(|c| c.is_ascii_digit()) {
            color = String::new();
        } else {
            warn.push(format!("[{b}] は使えません"));
        }
        s = &s[lead + 2 + j..];
    }
    let mut toks: Vec<Tok> = Vec::new();
    fn lit(toks: &mut Vec<Tok>, x: &str) {
        if let Some(Tok::Lit(v)) = toks.last_mut() {
            v.push_str(x);
        } else {
            toks.push(Tok::Lit(x.into()));
        }
    }
    let st: String = s.iter().collect();
    let whole_gen = ["general", "g/標準", "標準"].iter().any(|g| st.trim().to_lowercase() == *g);
    if let Some((at, len)) = find_general(s).or(whole_gen.then_some((0, s.len()))) {
        if at > 0 {
            lit(&mut toks, &unquote(&s[..at]));
        }
        toks.push(Tok::Gen);
        if at + len < s.len() {
            lit(&mut toks, &unquote(&s[at + len..]));
        }
        return Section { cond, color, toks, group: false, scale: 0, warn };
    }
    let (mut after_dot, mut saw_exp) = (false, false);
    let mut i = 0;
    while i < s.len() {
        let ch = s[i];
        match ch {
            '"' => match s[i + 1..].iter().position(|&c| c == '"') {
                Some(j) => {
                    lit(&mut toks, &s[i + 1..i + 1 + j].iter().collect::<String>());
                    i += j + 1;
                }
                None => {
                    lit(&mut toks, &s[i + 1..].iter().collect::<String>());
                    i = s.len();
                }
            },
            '\\' => {
                lit(&mut toks, &s.get(i + 1).map(|c| c.to_string()).unwrap_or_default());
                i += 1;
            }
            '_' => {
                lit(&mut toks, " ");
                i += 1;
            }
            '*' => i += 1,
            '0' | '#' | '?' => toks.push(Tok::D { c: ch, frac: after_dot, exp: saw_exp }),
            '.' if !after_dot && !saw_exp => {
                after_dot = true;
                toks.push(Tok::Dot);
            }
            ',' => toks.push(Tok::Comma),
            '%' => toks.push(Tok::Pct),
            'E' | 'e' if matches!(s.get(i + 1), Some('+' | '-')) && !saw_exp => {
                saw_exp = true;
                toks.push(Tok::Exp { plus: s[i + 1] == '+' });
                i += 1;
            }
            '@' => toks.push(Tok::At),
            _ => {
                if ch.is_ascii_alphabetic() {
                    warn.push(if "ymdhsYMDHS".contains(ch) {
                        "日付・時刻の書式は使えません（数に使う書式です）".to_string()
                    } else {
                        format!("「{ch}」は \"\" で囲んでください")
                    });
                }
                lit(&mut toks, &ch.to_string());
            }
        }
        i += 1;
    }
    // , の意味: 数の欄の間なら桁区切り、数の欄の後ろなら 1,000 で割る、数の欄より前ならそのままの字（今の画面と同じく字の並びの最後に付く）
    let (mut group, mut scale) = (false, 0);
    let int_d = |t: &Tok| matches!(t, Tok::D { frac: false, exp: false, .. });
    let n0 = toks.len();
    let mut skip = vec![false; n0];
    for k in 0..n0 {
        if toks[k] != Tok::Comma {
            continue;
        }
        let before = toks[..k].iter().any(int_d);
        let after = toks[k + 1..].iter().find(|t| matches!(t, Tok::D { .. } | Tok::Dot | Tok::Exp { .. }));
        if before && after.is_some_and(int_d) {
            group = true;
        } else if before {
            scale += 1;
        } else {
            lit(&mut toks, ",");
        }
        skip[k] = true;
    }
    let toks = toks.into_iter().enumerate().filter(|(k, _)| !skip.get(*k).copied().unwrap_or(false)).map(|(_, t)| t).collect();
    Section { cond, color, toks, group, scale, warn }
}

struct Compiled {
    secs: Vec<Section>,
    warn: Vec<String>,
}

fn compile(code: &str) -> Compiled {
    let cs: Vec<char> = code.chars().collect();
    let secs: Vec<Section> = split(&cs).iter().map(|s| section(s)).collect();
    let mut warn: Vec<String> = Vec::new();
    for w in secs.iter().flat_map(|s| s.warn.iter()) {
        if !warn.contains(w) {
            warn.push(w.clone());
        }
    }
    Compiled { secs, warn }
}

fn test(c: &Cond, v: f64) -> bool {
    match c.op.as_str() {
        ">" => v > c.v,
        ">=" => v >= c.v,
        "<" => v < c.v,
        "<=" => v <= c.v,
        "=" => v == c.v,
        _ => v != c.v,
    }
}

/// 値に使う区分と、− を付けるか。
fn choose(secs: &[Section], v: f64) -> (&Section, bool) {
    let nums = &secs[..secs.len().min(3)];
    if nums.iter().any(|x| x.cond.is_some()) {
        let neg = |x: &Section| x.cond.as_ref().is_some_and(|c| (c.op == "<" || c.op == "<=") && c.v <= 0.);
        for x in nums.iter().take(2) {
            if x.cond.as_ref().is_some_and(|c| test(c, v)) {
                return (x, v < 0. && !neg(x));
            }
        }
        let rest = nums.iter().enumerate().find(|(i, x)| *i >= 1 && x.cond.is_none()).map(|(_, x)| x).unwrap_or(&nums[nums.len() - 1]);
        return (rest, v < 0.);
    }
    match nums.len() {
        1 => (&nums[0], v < 0.),
        _ if v < 0. => (&nums[1], false),
        3 if v == 0. => (&nums[2], false),
        _ => (&nums[0], false),
    }
}

/// Math.round（ちょうど半分は +∞ の側）。
fn js_round(x: f64) -> f64 {
    let f = x.floor();
    if x - f >= 0.5 {
        f + 1.
    } else {
        f
    }
}

/// x.toFixed(n)（二進の値をそのまま書き下した字から丸める）。
pub(super) fn to_fixed(x: f64, n: usize) -> String {
    if !x.is_finite() || x.abs() >= 1e21 {
        return js_str(x);
    }
    let (_, int, mut frac) = round_dec(x, n, Digits::Exact);
    frac.extend(std::iter::repeat_n('0', n - frac.len()));
    let neg = x < 0.;
    format!("{}{int}{}{frac}", if neg { "-" } else { "" }, if n > 0 { "." } else { "" })
}

/// String(数)（JavaScript の数の字: 1e-6 ≤ |x| < 1e21 は小数の形、ほかは指数の形）。
fn js_str(x: f64) -> String {
    if x.is_nan() {
        return "NaN".into();
    }
    if x.is_infinite() {
        return if x > 0. { "Infinity".into() } else { "-Infinity".into() };
    }
    let a = x.abs();
    if x == 0. || (1e-6..1e21).contains(&a) {
        return format!("{}", if x == 0. { 0. } else { x });
    }
    let e = format!("{x:e}");
    let (m, p) = e.split_once('e').unwrap_or((&e, "0"));
    if p.starts_with('-') {
        format!("{m}e{p}")
    } else {
        format!("{m}e+{p}")
    }
}

/// 丸め（0.1 + 0.2 の誤差を出さない: 十進の字で n 桁ずらして丸め、戻す）→ 小数 n 桁の字。
fn fixed(x: f64, n: usize) -> String {
    let shifted = if x != 0. && !(1e-6..1e21).contains(&x.abs()) { f64::NAN } else { js_number(&format!("{}e{n}", js_str(x))) };
    let r = js_round(shifted);
    let back = if r.is_finite() && r.abs() < 1e21 { js_number(&format!("{}e-{n}", js_str(r))) } else { f64::NAN };
    to_fixed(if back.is_finite() { back } else { x }, n)
}

fn group_digits(s: &str) -> String {
    let b: Vec<char> = s.chars().collect();
    let mut out = String::new();
    for (i, c) in b.iter().enumerate() {
        let rest = b.len() - i;
        if i > 0 && rest.is_multiple_of(3) && b[..i].iter().all(|c| c.is_ascii_digit()) && b[i..].iter().all(|c| c.is_ascii_digit()) {
            out.push(',');
        }
        out.push(*c);
    }
    out
}

/// 既定の形（General）: 1e11 以上・1e-9 未満は指数の形、ほかは 10 桁の精度で丸めた数の字。
fn general(x: f64) -> String {
    if !x.is_finite() {
        return js_str(x);
    }
    let a = x.abs();
    if a != 0. && (a >= 1e11 || a < 1e-9) {
        // x.toExponential(5)（1.23450e+12）→ 末尾の 0 と「.」を外して E に（末尾に 0 が無ければ e のまま）→ 指数 1 桁は 0 を足す
        let e = format!("{x:.5e}");
        let (m, p) = e.split_once('e').unwrap_or((&e, "0"));
        let p = if p.starts_with('-') { p.to_string() } else { format!("+{p}") };
        let m2 = m.trim_end_matches('0');
        if m2.len() < m.len() {
            let m2 = m2.trim_end_matches('.');
            let mut out = format!("{m2}E{p}");
            let ec: Vec<char> = out.chars().collect();
            let n = ec.len();
            if n >= 2 && ec[n - 1].is_ascii_digit() && (ec[n - 2] == 'E' || (ec[n - 2] == '-' && n >= 3 && ec[n - 3] == 'E')) {
                out.insert(n - 1, '0');
            }
            return out;
        }
        return format!("{m}e{p}");
    }
    js_str(js_number(&format!("{x:.9e}")))
}

/// 数を 1 つの区分で書く（v は符号を除いた値）。
fn number(sec: &Section, v: f64) -> String {
    let toks = &sec.toks;
    if toks.contains(&Tok::Gen) {
        return toks
            .iter()
            .map(|t| match t {
                Tok::Gen => general(v),
                Tok::Lit(s) => s.clone(),
                _ => String::new(),
            })
            .collect();
    }
    let pct = toks.iter().filter(|t| **t == Tok::Pct).count() as i32;
    let mut x = v * 100f64.powi(pct) / 1000f64.powi(sec.scale);
    let idx = |f: &dyn Fn(bool, bool) -> bool| -> Vec<usize> {
        toks.iter().enumerate().filter(|(_, t)| matches!(t, Tok::D { frac, exp, .. } if f(*frac, *exp))).map(|(i, _)| i).collect()
    };
    let int_t = idx(&|f, e| !f && !e);
    let frac_t = idx(&|f, e| f && !e);
    let exp_t = idx(&|_, e| e);
    let ch = |i: usize| match toks[i] {
        Tok::D { c, .. } => c,
        _ => ' ',
    };
    let has_exp = toks.iter().any(|t| matches!(t, Tok::Exp { .. }));
    let mut e: i32 = 0;
    if has_exp && x != 0. {
        let zeros = int_t.iter().filter(|&&i| ch(i) == '0').count();
        let lead = (if zeros > 0 { zeros } else { int_t.len() }).max(1) as i32;
        let l = x.log10().floor() as i32;
        e = l - (lead - 1);
        if int_t.len() > 1 && int_t.iter().any(|&i| ch(i) == '#') {
            let n = int_t.len() as i32;
            e = (l as f64 / n as f64).floor() as i32 * n;
        }
        x /= 10f64.powf(e as f64);
        if js_number(&fixed(x, frac_t.len())) >= 10f64.powi(int_t.len().max(1) as i32) {
            x /= 10.;
            e += 1;
        }
    }
    let fx = fixed(x, frac_t.len());
    let (ip, fp) = fx.split_once('.').unwrap_or((&fx, ""));
    let any0 = int_t.iter().any(|&i| ch(i) == '0');
    let mut int_digits = if ip == "0" && !any0 { String::new() } else { ip.to_string() };
    if any0 {
        let first0 = int_t.iter().position(|&i| ch(i) == '0').unwrap_or(0);
        let min_len = int_t.len() - first0;
        let n = int_digits.chars().count();
        if n < min_len {
            int_digits = "0".repeat(min_len - n) + &int_digits;
        }
    }
    let mut out_of: std::collections::HashMap<usize, String> = std::collections::HashMap::new();
    if sec.group {
        for (k, &i) in int_t.iter().enumerate() {
            out_of.insert(i, if k == 0 { group_digits(&int_digits) } else { String::new() });
        }
    } else {
        let mut rest: Vec<char> = int_digits.chars().collect();
        for k in (0..int_t.len()).rev() {
            let i = int_t[k];
            let o = if k == 0 {
                if rest.is_empty() {
                    if ch(i) == '?' {
                        " ".into()
                    } else {
                        String::new()
                    }
                } else {
                    std::mem::take(&mut rest).into_iter().collect()
                }
            } else if let Some(c) = rest.pop() {
                c.to_string()
            } else if ch(i) == '?' {
                " ".into()
            } else {
                String::new()
            };
            out_of.insert(i, o);
        }
    }
    let mut fd: Vec<String> = fp.chars().map(|c| c.to_string()).collect();
    for k in (0..frac_t.len()).rev() {
        if fd.get(k).map(String::as_str) != Some("0") || ch(frac_t[k]) == '0' {
            break;
        }
        fd[k] = if ch(frac_t[k]) == '?' { " ".into() } else { String::new() };
    }
    for (k, &i) in frac_t.iter().enumerate() {
        out_of.insert(i, fd.get(k).cloned().unwrap_or_default());
    }
    let ez = exp_t.iter().filter(|&&i| ch(i) == '0').count();
    let ed = e.unsigned_abs().to_string();
    let ed = if ed.len() < ez { "0".repeat(ez - ed.len()) + &ed } else { ed };
    for (k, &i) in exp_t.iter().enumerate() {
        out_of.insert(i, if k == 0 { ed.clone() } else { String::new() });
    }
    toks.iter()
        .enumerate()
        .map(|(i, t)| match t {
            Tok::Lit(s) => s.clone(),
            Tok::Pct => "%".into(),
            Tok::Dot => ".".into(),
            Tok::Exp { plus } => format!(
                "E{}",
                if e < 0 {
                    "-"
                } else if *plus {
                    "+"
                } else {
                    ""
                }
            ),
            Tok::D { .. } => out_of.remove(&i).unwrap_or_default(),
            _ => String::new(),
        })
        .collect()
}

/// 書いた字と、その区分の字の色（"#c62828" など。無ければ空）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Out {
    pub text: String,
    pub color: String,
}

/// 値（JSON の数・字・null）をコードで書く（今の画面の format）。数でない値は 4 つ目の区分（@）か、そのままの字。
pub fn format_value(v: &Value, code: &str) -> Out {
    match v {
        Value::Null => Out::default(),
        Value::String(s) if s.is_empty() => Out::default(),
        Value::Number(n) => format(n.as_f64().unwrap_or(f64::NAN), code),
        Value::String(s) => format_str(s, code),
        other => format_str(&other.to_string(), code),
    }
}

fn format_str(s: &str, code: &str) -> Out {
    let c = compile(code);
    let t = c.secs.get(3).or_else(|| (c.secs.len() == 1 && c.secs[0].toks.contains(&Tok::At)).then(|| &c.secs[0]));
    match t {
        Some(t) => Out {
            text: t
                .toks
                .iter()
                .map(|x| match x {
                    Tok::At => s.to_string(),
                    Tok::Lit(l) => l.clone(),
                    _ => String::new(),
                })
                .collect(),
            color: t.color.clone(),
        },
        None => Out { text: s.into(), color: String::new() },
    }
}

/// 数をコードで書く。
pub fn format(v: f64, code: &str) -> Out {
    if !v.is_finite() {
        return format_str(&js_str(v), code);
    }
    let c = compile(code);
    let (s, minus) = choose(&c.secs, v);
    if s.toks.is_empty() && s.color.is_empty() {
        return Out::default();
    }
    let body = number(s, v.abs());
    let zeroish = minus && !body.chars().any(|c| ('1'..='9').contains(&c));
    Out { text: format!("{}{body}", if minus && !zeroish { "-" } else { "" }), color: s.color.clone() }
}

/// 数をコードで書いた字。
pub fn text(v: f64, code: &str) -> String {
    format(v, code).text
}

/// コードの知らせ（使えない字など）。空なら使える。
pub fn check(code: &str) -> Vec<String> {
    compile(code).warn
}

/// そのままの字（単位など）を含むか（数字の自動の単位「本・件」を出さない決め手）。1 つ目の区分だけを見る。
pub fn has_literal(code: &str) -> bool {
    compile(code).secs.first().is_some_and(|s| {
        s.toks
            .iter()
            .any(|t| matches!(t, Tok::Lit(v) if !v.trim().is_empty() && !v.chars().all(|c| c.is_whitespace() || "-+()".contains(c))))
    })
}

/// コードから字（"t"・\本）を外した物（今の画面と同じく、先に "…" を外し、後で \x を外す）。
pub fn bare(code: &str) -> String {
    let cs: Vec<char> = code.chars().collect();
    let mut a: Vec<char> = Vec::new();
    let mut i = 0;
    while i < cs.len() {
        if cs[i] == '"' {
            i += 1 + cs[i + 1..].iter().position(|&c| c == '"').map(|j| j + 1).unwrap_or(cs.len() - i - 1);
        } else {
            a.push(cs[i]);
            i += 1;
        }
    }
    let mut out = String::new();
    let mut k = 0;
    while k < a.len() {
        if a[k] == '\\' && k + 1 < a.len() && a[k + 1] != '\n' {
            k += 2;
        } else {
            out.push(a[k]);
            k += 1;
        }
    }
    out.trim().to_string()
}

/// 画面の選び {cat, dec, sep, neg, pre, suf, code} → 書式コード（標準は ""）。
pub fn build(ui: &Value) -> String {
    let st = |k: &str| match &ui[k] {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    };
    let dec = match &ui["dec"] {
        Value::Number(n) => n.as_f64().unwrap_or(0.),
        Value::String(s) => js_number(s),
        _ => 0.,
    };
    let dec = if dec.is_nan() { 0 } else { dec.clamp(0., 6.) as usize };
    let frac = if dec > 0 { format!(".{}", "0".repeat(dec)) } else { String::new() };
    let q = |s: &str| if s.is_empty() { String::new() } else { format!("\"{}\"", s.replace('"', "")) };
    let cat = st("cat");
    match cat.as_str() {
        "" => String::new(),
        "custom" => st("code"),
        "pct" => format!("{}0{frac}%{}", q(&st("pre")), q(&st("suf"))),
        "sci" => format!("{}0{}E+00{}", q(&st("pre")), if frac.is_empty() { ".00" } else { &frac }, q(&st("suf"))),
        _ => {
            let pre = if cat == "cur" && ui["pre"].is_null() { "¥".to_string() } else { st("pre") };
            let body = format!("{}{}{frac}{}", q(&pre), if ui["sep"] == Value::Bool(false) { "0" } else { "#,##0" }, q(&st("suf")));
            match st("neg").as_str() {
                "tri" => format!("{body};\"▲\"{body}"),
                "paren" => format!("{body};({body})"),
                "red" => format!("{body};[赤]-{body}"),
                "redtri" => format!("{body};[赤]\"▲\"{body}"),
                _ => body,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn table() -> Value {
        serde_json::from_str(include_str!("../../../../program/tests/fixtures/num_format_cases.json")).unwrap()
    }

    /// 今の画面と同じ事例の表（Excel の決まりから決めた cases と、今の画面の答えを焼いた grid）で、字と色が同じ。
    #[test]
    fn codes_match_the_table() {
        let t = table();
        let mut bad = Vec::new();
        for c in t["cases"].as_array().unwrap().iter().chain(t["grid"].as_array().unwrap()) {
            let got = format_value(&c[1], c[0].as_str().unwrap());
            if got.text != c[2].as_str().unwrap() || got.color != c[3].as_str().unwrap() {
                bad.push(format!("{} {} → {:?} {:?}（期待 {} {}）", c[0], c[1], got.text, got.color, c[2], c[3]));
            }
        }
        assert!(bad.is_empty(), "{} 件ちがう:\n{}", bad.len(), bad.join("\n"));
    }

    /// 画面の選び → コード → 字・知らせ・そのままの字・字を外したコード。
    #[test]
    fn build_check_and_literals() {
        let t = table();
        for c in t["built"].as_array().unwrap() {
            let code = build(&c[0]);
            let got = if code.is_empty() { String::new() } else { text(c[1].as_f64().unwrap(), &code) };
            assert_eq!(got, c[2].as_str().unwrap(), "{} → {code}", c[0]);
        }
        for c in t["warns"].as_array().unwrap() {
            assert_eq!(!check(c[0].as_str().unwrap()).is_empty(), c[1].as_bool().unwrap(), "{}", c[0]);
        }
        for c in t["literal"].as_array().unwrap() {
            assert_eq!(has_literal(c[0].as_str().unwrap()), c[1].as_bool().unwrap(), "{}", c[0]);
        }
        for c in t["bare"].as_array().unwrap() {
            assert_eq!(bare(c[0].as_str().unwrap()), c[1].as_str().unwrap(), "{}", c[0]);
        }
        assert_eq!(build(&json!({"cat": "cur", "dec": 0})), "\"¥\"#,##0");
        assert_eq!(build(&json!({"cat": "cur", "dec": 0, "pre": ""})), "#,##0");
    }
}

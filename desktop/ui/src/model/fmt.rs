//! 数・日付の字（今の画面の lotlist-pivot-charts.js の fmt・short と、dashboard-panels.js の md・ago と同じ字）。
//!
//! 丸めは JavaScript の決まりに合わせる。ちょうど半分は 0 から遠い方へ（Rust の `format!("{:.3}")` は偶数の方へ丸めるので、端の値で字が変わる）。
//! 丸める元の十進の字は、toLocaleString（V8 の ICU）は値を読み戻せるいちばん短い字（1.0005 → 1.001）、toFixed は二進の値をそのまま
//! 書き下した字（1.0005 は 1.000499… → 1.000）で、元が違う（Chromium で確かめた）。

/// 値の字（fmt）: 整数は 3 桁ごとに「,」。整数でない値は、小数を |v| ≥ 1000 なら 1 桁・ほかは 3 桁まで（後ろの 0 は付けない）。
pub fn num(v: f64) -> String {
    if !v.is_finite() {
        return if v.is_nan() {
            "NaN".into()
        } else if v > 0. {
            "∞".into()
        } else {
            "-∞".into()
        };
    }
    let digits = if v.fract() == 0. {
        0
    } else if v.abs() >= 1000. {
        1
    } else {
        3
    };
    let (neg, int, frac) = round_dec(v, digits, Digits::Shortest);
    let mut s = String::new();
    if neg {
        s.push('-'); // 負の 0 も「-0」（toLocaleString と同じ）
    }
    s.push_str(&group(&int));
    if !frac.is_empty() {
        s.push('.');
        s.push_str(&frac);
    }
    s
}

/// グラフの目盛り・値の札の短い字（short）: 1 億以上は「x.x億」・1 万以上は「x.x万」（区切りの「,」は付けず、.0 は消す）、ほかは小数 2 桁まで。
pub fn short(v: f64) -> String {
    let a = v.abs();
    let unit = |d: f64, word: &str| {
        let (neg, int, frac) = round_dec(v / d, 1, Digits::Exact);
        format!("{}{}{}{}{word}", if neg { "-" } else { "" }, int, if frac.is_empty() { "" } else { "." }, frac)
    };
    if a >= 1e8 {
        unit(1e8, "億")
    } else if a >= 1e4 {
        unit(1e4, "万")
    } else {
        // Math.round(v*100)/100（ちょうど半分は +∞ の側）
        num((v * 100. + 0.5).floor() / 100.)
    }
}

/// 桁を決めた字（toLocaleString("ja-JP", {minimumFractionDigits: dg, maximumFractionDigits: dg})）: 3 桁ごとに「,」・小数は dg 桁（後ろの 0 も付ける）。
pub fn fixed(v: f64, dg: usize) -> String {
    if !v.is_finite() {
        return num(v);
    }
    let (neg, int, frac) = round_dec(v, dg, Digits::Shortest);
    let mut s = String::new();
    if neg {
        s.push('-');
    }
    s.push_str(&group(&int));
    if dg > 0 {
        s.push('.');
        s.push_str(&frac);
        s.extend(std::iter::repeat_n('0', dg - frac.len()));
    }
    s
}

/// 小数を dg 桁までにした字（toLocaleString("ja-JP", {maximumFractionDigits: dg})）: 3 桁ごとに「,」・後ろの 0 は付けない。
pub fn upto(v: f64, dg: usize) -> String {
    if !v.is_finite() {
        return num(v);
    }
    let (neg, int, frac) = round_dec(v, dg, Digits::Shortest);
    let mut s = String::new();
    if neg {
        s.push('-');
    }
    s.push_str(&group(&int));
    if !frac.is_empty() {
        s.push('.');
        s.push_str(&frac);
    }
    s
}

/// 数の書式（今の画面の lotlist-pivot-charts.js の F〈digits・unit〉と、measFmt が足す suffix）。
/// 書式コード（num。Excel と同じ表示形式。model::numfmt）があれば、単位で割った数をその形で書き、値ごとの桁より先に立つ（measFmt と同じ決まり）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fm {
    /// 小数の桁（None は決めていない）
    pub digits: Option<usize>,
    /// 割る単位（"" と "auto" は自動・none・k・man・m・oku）
    pub unit: String,
    /// 書式コード（空は決めていない）
    pub num: String,
    /// 数の後ろに付ける値ごとの単位の字（None は付けない）
    pub suffix: Option<String>,
}

impl Fm {
    fn plain(&self) -> bool {
        self.digits.is_none() && self.unit.is_empty() && self.num.is_empty()
    }

    /// 書式コードで書く前に割る数（千・万・百万・億。自動と none は割らない）。
    fn div(&self) -> f64 {
        match self.unit.as_str() {
            "k" => 1e3,
            "man" => 1e4,
            "m" => 1e6,
            "oku" => 1e8,
            _ => 1.,
        }
    }

    /// 数の字の色（書式コードの [赤] など。今の画面の numHtml）。無ければ None。
    pub fn color(&self, v: f64) -> Option<u32> {
        if self.num.is_empty() {
            return None;
        }
        let c = super::numfmt::format(v / self.div(), &self.num).color;
        u32::from_str_radix(c.strip_prefix('#')?, 16).ok()
    }

    /// 値の札・目盛りの字（nf）: 自動の単位で桁を決めていなければ short。ほかは単位で割り、桁で書く。
    pub fn nf(&self, v: f64) -> String {
        let u = if self.unit.is_empty() { "auto" } else { self.unit.as_str() };
        if !self.num.is_empty() {
            return super::numfmt::text(v / self.div(), &self.num);
        }
        if u == "auto" && self.digits.is_none() {
            return short(v);
        }
        let (div, suf) = match u {
            "k" => (1e3, "千"),
            "man" => (1e4, "万"),
            "m" => (1e6, "百万"),
            "oku" => (1e8, "億"),
            "none" => (1., ""),
            _ if v.abs() >= 1e8 => (1e8, "億"),
            _ if v.abs() >= 1e4 => (1e4, "万"),
            _ => (1., ""),
        };
        let x = v / div;
        let t = match self.digits {
            Some(dg) => fixed(x, dg),
            None => num((x * 100. + 0.5).floor() / 100.),
        };
        t + suf
    }

    /// 数の字（numText）: 書式が空なら fmt（丸めない）。ほかは nf。値ごとの単位の字を後ろに付ける。
    pub fn text(&self, v: f64) -> String {
        self.text_auto(v, None)
    }

    /// 値の札・軸の目盛りの字: nf の後ろに suffix（率の %）を付ける。書式コードを決めていれば、その字のまま。
    pub fn tag(&self, v: f64) -> String {
        match &self.suffix {
            Some(u) if self.num.is_empty() => self.nf(v) + u,
            _ => self.nf(v),
        }
    }

    /// 表の数の字: 桁を決めていなければ、表でそろえた桁 auto で書く（今の画面の TDIG）。
    pub fn text_auto(&self, v: f64, auto: Option<usize>) -> String {
        let t = match auto {
            Some(dg) if self.plain() => fixed(v, dg),
            _ if self.plain() => num(v),
            _ => self.nf(v),
        };
        match &self.suffix {
            Some(s) => t + s,
            None => t,
        }
    }
}

/// 日付 "YYYY-MM-DD…" → "M/D"（0 を付けない）。形が違えば空。
pub fn md(s: &str) -> String {
    let b = s.as_bytes();
    if b.len() < 10 || b[4] != b'-' || b[7] != b'-' {
        return String::new();
    }
    match (s[5..7].parse::<u32>(), s[8..10].parse::<u32>()) {
        (Ok(m), Ok(d)) => format!("{m}/{d}"),
        _ => String::new(),
    }
}

/// 期間の日の幅: 1 日だけなら "10/2"、違えば "9/20〜10/3"（〜 は U+301C）。
pub fn span(from: &str, to: &str) -> String {
    if from == to || to.is_empty() {
        md(from)
    } else {
        format!("{}〜{}", md(from), md(to))
    }
}

/// 字の中の同じ年の期間を短く: "直近 14 日 2026-09-20〜2026-10-03" → "直近 14 日 2026/9/20〜10/3"（年をまたぐ期間はそのまま）。
pub fn short_range(t: &str) -> String {
    let day = |x: &str| x.len() == 10 && x.bytes().enumerate().all(|(i, b)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() });
    let short = || {
        let (a, b) = t.split_once('〜')?;
        let (head, from) = a.split_at_checked(a.len().checked_sub(10)?)?;
        let (to, tail) = b.split_at_checked(10)?;
        (day(from) && day(to) && from[..4] == to[..4]).then(|| format!("{head}{}/{}〜{}{tail}", &from[..4], md(from), md(to)))
    };
    short().unwrap_or_else(|| t.to_string())
}

/// UNIX 秒 → この PC の地域の時刻の "M/D HH:MM"（写しの時刻。0 なら空）。
pub fn ago(sec: f64) -> String {
    use chrono::{Datelike, Local, TimeZone, Timelike};
    if sec <= 0. || !sec.is_finite() {
        return String::new();
    }
    match Local.timestamp_millis_opt((sec * 1000.) as i64).single() {
        Some(t) => format!("{}/{} {:02}:{:02}", t.month(), t.day(), t.hour(), t.minute()),
        None => String::new(),
    }
}

/// 3 桁ごとに「,」（整数の字）。
fn group(int: &str) -> String {
    let n = int.len();
    let mut out = String::with_capacity(n + n / 3);
    for (i, ch) in int.chars().enumerate() {
        if i > 0 && (n - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// 丸める元の十進の字。
#[derive(Clone, Copy)]
pub(crate) enum Digits {
    /// 値を読み戻せるいちばん短い字（toLocaleString）
    Shortest,
    /// 二進の値をそのまま書き下した字（toFixed）
    Exact,
}

/// 小数 digits 桁へ丸める（ちょうど半分は 0 から遠い方へ）→ (負か, 整数の字, 小数の字〈後ろの 0 を除く〉)。
pub(crate) fn round_dec(v: f64, digits: usize, from: Digits) -> (bool, String, String) {
    // 倍精度の値は小数 1074 桁までで書き切れる（最も小さい指数 2^-1074）。この桁なら Rust の字は丸めの無い本当の十進の字。
    // Rust の {} は読み戻せるいちばん短い字（指数の形は使わない）
    let exact = match from {
        Digits::Shortest => format!("{}", v.abs()),
        Digits::Exact => format!("{:.1100}", v.abs()),
    };
    let (int, frac) = exact.split_once('.').unwrap_or((&exact, ""));
    let mut ds: Vec<u8> = int.bytes().chain(frac.bytes().chain(std::iter::repeat(b'0')).take(digits)).map(|b| b - b'0').collect();
    if frac.as_bytes().get(digits).is_some_and(|&b| b >= b'5') {
        let mut i = ds.len();
        loop {
            if i == 0 {
                ds.insert(0, 1);
                break;
            }
            i -= 1;
            if ds[i] == 9 {
                ds[i] = 0;
            } else {
                ds[i] += 1;
                break;
            }
        }
    }
    let cut = ds.len() - digits;
    let int: String = ds[..cut].iter().map(|d| (b'0' + d) as char).collect();
    let int = match int.trim_start_matches('0') {
        "" => "0".to_string(),
        t => t.to_string(),
    };
    let frac: String = ds[cut..].iter().map(|d| (b'0' + d) as char).collect();
    (v.is_sign_negative(), int, frac.trim_end_matches('0').to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 明細の札の期間: 同じ年は年を 1 度だけ・年をまたぐ期間と期間でない字はそのまま。
    #[test]
    fn a_range_in_one_year_says_the_year_once() {
        assert_eq!(short_range("直近 14 日 2026-09-20〜2026-10-03"), "直近 14 日 2026/9/20〜10/3");
        for t in ["2025-12-20〜2026-01-03", "前日 2026-10-02", "L-1〜L-3", "〜", ""] {
            assert_eq!(short_range(t), t);
        }
    }

    /// 字は今の画面（Chromium の toLocaleString("ja-JP")・toFixed）で確かめた物。
    #[test]
    fn num_matches_the_web() {
        for (v, want) in [
            (0., "0"),
            (1200., "1,200"),
            (21., "21"),
            (-1234567., "-1,234,567"),
            (999.9996, "1,000"),
            (1.0005, "1.001"), // 二進では 1.000499… だが、toLocaleString は短い字 1.0005 から丸める
            (0.0005, "0.001"),
            (1234.56, "1,234.6"),
            (1234.25, "1,234.3"), // ちょうど半分は 0 から遠い方（Rust の {:.1} は 1234.2）
            (-2.5005, "-2.501"),
            (-0.0001, "-0"),
            (0.1 + 0.2, "0.3"),
        ] {
            assert_eq!(num(v), want, "{v}");
        }
    }

    #[test]
    fn short_matches_the_web() {
        for (v, want) in [
            (654., "654"),
            (40., "40"),
            (12.345, "12.35"),
            (120000., "12万"),
            (123456., "12.3万"),
            (12345678., "1234.6万"),
            (1.25e8, "1.3億"), // toFixed(1) はちょうど半分を大きい方へ
            (14500., "1.4万"), // 1.45 は二進で 1.4499…（toFixed は書き下した字から丸める。短い字からなら 1.5）
            (-15000., "-1.5万"),
        ] {
            assert_eq!(short(v), want, "{v}");
        }
    }

    /// 字は今の画面（Chromium の numText・nf）で確かめた物。
    #[test]
    fn fm_matches_the_web() {
        assert_eq!(fixed(21.475, 1), "21.5");
        assert_eq!(fixed(1234.5, 2), "1,234.50");
        assert_eq!(fixed(0.25, 0), "0");
        assert_eq!(fixed(2.5, 0), "3");
        assert_eq!(fixed(-1.05, 1), "-1.1");
        let one = Fm { digits: Some(1), unit: "none".into(), ..Fm::default() };
        assert_eq!(one.nf(21.475), "21.5");
        assert_eq!(one.nf(123456.), "123,456.0");
        let man = Fm { digits: Some(1), unit: "man".into(), ..Fm::default() };
        assert_eq!(man.nf(123456.), "12.3万");
        let auto = Fm { digits: Some(0), ..Fm::default() };
        assert_eq!(auto.nf(123456.), "12万");
        assert_eq!(Fm::default().nf(12.345), "12.35"); // short
        assert_eq!(Fm::default().text(12.3456), "12.346"); // fmt（丸めない）
        let t = Fm { digits: Some(2), unit: "none".into(), suffix: Some("本/直".into()), ..Fm::default() };
        assert_eq!(t.text(3.), "3.00本/直");
        let u = Fm { suffix: Some("t".into()), unit: "none".into(), ..Fm::default() };
        assert_eq!(u.text(12.3456), "12.35t"); // 桁を決めていない値ごとの単位は 2 桁で丸める
    }

    #[test]
    fn dates() {
        assert_eq!(md("2026-10-02"), "10/2");
        assert_eq!(md("2026-09-20 08:00:00"), "9/20");
        assert_eq!(md("10/2"), "");
        assert_eq!(span("2026-10-02", "2026-10-02"), "10/2");
        assert_eq!(span("2026-09-20", "2026-10-03"), "9/20〜10/3");
        assert_eq!(ago(0.), "");
    }
}

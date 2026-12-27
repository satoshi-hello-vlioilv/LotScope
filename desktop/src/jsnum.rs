//! 数の字（JavaScript の toLocaleString("ja-JP")・toFixed と同じ字）。画面（desktop/ui の model::fmt）と、一覧のまとめ（gather）が使う。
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
pub enum Digits {
    /// 値を読み戻せるいちばん短い字（toLocaleString）
    Shortest,
    /// 二進の値をそのまま書き下した字（toFixed）
    Exact,
}

/// 小数 digits 桁へ丸める（ちょうど半分は 0 から遠い方へ）→ (負か, 整数の字, 小数の字〈後ろの 0 を除く〉)。
pub fn round_dec(v: f64, digits: usize, from: Digits) -> (bool, String, String) {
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

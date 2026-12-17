//! 日時の字の速い道の評価関数（版 3.169.0）。
//!
//! 作業開始・終了の字を読む pyfmt::to_datetime は、多くの字（ASCII の年月日［時分秒］・14 桁）を字を作らずに読む速い道
//! （quick_stamp）と、前の版の道（to_datetime_slow）の 2 つを持つ。答えが 1 字も変わらないことを、前の版の道を答えにして見る:
//! 1. 人が仕様から書いた端の字の表（全角・午前午後・秒の小数・24 時・無い日・14 桁・Python の空白・時刻の別の列）
//! 2. 乱数の字（字の部品をつないだ乱れた字と、形に合う字の幅と値をゆらした字）で to_datetime と前の版の道が同じ
//! 3. ロットの鍵（worksum::LotKey）が work_key の字と 1 対 1（鍵が同じ ⇔ 字が同じ）
//! 4. operation::dt_of の速い道が chrono の読み（前の版の道）と同じ（秒 60・無い日・形の崩れ）
use chrono::NaiveDateTime;
use lotscope_core::operation::dt_of;
use lotscope_core::pyfmt::{quick_stamp, to_datetime, to_datetime_slow, Py, Stamp};
use lotscope_core::worksum::{work_key, work_lot_key, LotKey};

/// 決まった種から同じ並びを出す乱数（xorshift）。n 未満の数を返す
fn rng(seed: u64) -> impl FnMut(u64) -> u64 {
    let mut s = seed;
    move |n| {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        s % n
    }
}

/// 1 つの値を、答えの道・速い道・ロットの鍵で確かめる。速い道が決めたら true
fn check(v: &Py, t: &Py) -> bool {
    let want = to_datetime_slow(v, t);
    assert_eq!(to_datetime(v, t), want, "{v:?} {t:?}");
    let k = work_key(v, t);
    assert_eq!(work_lot_key(v, t), LotKey::of(k.clone()), "{v:?} {t:?}");
    match quick_stamp(v, t) {
        Some(got) => {
            assert_eq!(got.map(|s| s.text()), want, "速い道 {v:?} {t:?}");
            true
        }
        None => false,
    }
}

#[test]
fn edge_cases() {
    // (値, 時刻の列, 答え, 速い道が決めるか)
    let cases: &[(&str, Option<&str>, Option<&str>, bool)] = &[
        ("2024/1/2", None, Some("2024-01-02"), true),
        ("2024-01-02 8:05", None, Some("2024-01-02 08:05:00"), true),
        ("2024.01.02T08:05:30.123", None, Some("2024-01-02 08:05:30"), true),
        ("20240102080530", None, Some("2024-01-02 08:05:30"), true),
        ("  2024/01/02 08:05:30\u{1c}", None, Some("2024-01-02 08:05:30"), true),
        ("2024/02/29", None, Some("2024-02-29"), true),
        ("2023/02/29", None, None, true),
        ("2023/02/29 08:00", None, None, true),
        ("20230229080000", None, None, true),
        ("20240102240000", None, None, true),
        ("2024/01/02 24:00", None, Some("2024-01-02"), false), // 時刻が範囲の外: 前の版は日付だけを返す
        ("2024/01/02 08:60", None, Some("2024-01-02"), false),
        ("2024/01/02 8:05 PM", None, Some("2024-01-02 20:05:00"), false),
        ("2024/01/02 午後 8:05", None, Some("2024-01-02 20:05:00"), false),
        ("２０２４/01/02 08:05", None, Some("2024-01-02 08:05:00"), false),
        ("2024/01/02", Some("8:05"), Some("2024-01-02 08:05:00"), false),
        ("2024/01/02", Some("8:05 PM"), Some("2024-01-02 20:05:00"), false),
        ("2024/01/02 08:05:30", Some("9:00"), Some("2024-01-02 08:05:30"), false),
        ("", None, None, false),
        ("不明", None, None, false),
    ];
    for (v, t, want, quick) in cases {
        let (v, t) = (Py::Text(v), t.map(Py::Text).unwrap_or(Py::None));
        assert_eq!(to_datetime_slow(&v, &t).as_deref(), *want, "前の版の道 {v:?} {t:?}");
        assert_eq!(check(&v, &t), *quick, "速い道が決めるか {v:?} {t:?}");
    }
    // 14 桁の整数は字と同じに読む。桁の違う整数・小数は前の版の道（シリアル値など）
    for (v, quick) in
        [(Py::Int(20240102080530), true), (Py::Int(20230229080000), true), (Py::Int(45000), false), (Py::Float(45000.5), false)]
    {
        assert_eq!(check(&v, &Py::None), quick, "{v:?}");
    }
    assert_eq!(to_datetime(&Py::Int(20240102080530), &Py::None).as_deref(), Some("2024-01-02 08:05:30"));
}

#[test]
fn fuzz_same_as_slow() {
    let mut r = rng(12345);
    // 字の部品（| で区切る。数字・区切り・空白・T・:・午前午後・全角・Python の空白・端の値）
    let atoms: Vec<&str> = concat!(
        "0|1|2|3|9|12|2024|1999|0000|9999|13|29|30|31|24|59|60|/|-|.| |T|:|AM|PM|am|p.m.|午前|午後|５|２０２４|\t|\u{3000}|\u{1c}|",
        "年|月|日|a|Z|\n|+09:00|000|0.5|20240101|123456|2024/02/29|2023/02/29|2024-1-1| 8:15|T08:15:30.123|2024.12.31"
    )
    .split('|')
    .collect();
    let (mut quick, mut shaped) = (0, 0);
    let pick = |r: &mut dyn FnMut(u64) -> u64, k: u64| (0..k).map(|_| atoms[r(atoms.len() as u64) as usize]).collect::<String>();
    for _ in 0..200_000 {
        let k = 1 + r(8);
        let s = pick(&mut r, k);
        let k = r(3);
        let tv = pick(&mut r, k);
        for t in [Py::None, Py::Text(&tv)] {
            check(&Py::Text(&s), &t);
        }
    }
    // 形に合う字（年月日時分秒の幅と値をゆらす）と 14 桁の数
    let seps = ["/", "-", "."];
    for _ in 0..200_000 {
        let (shape, s1, s2) = (r(5), seps[r(3) as usize], seps[r(3) as usize]);
        let mut w = |max: u64, wid: usize| {
            let x = r(max);
            if r(2) == 0 {
                format!("{x:0wid$}")
            } else {
                x.to_string()
            }
        };
        let (y, mo, d) = (w(10000, 4), w(14, 2), w(33, 2));
        let tail = match shape {
            0 => String::new(),
            1 => format!(" {}:{}", w(26, 2), w(62, 2)),
            2 => format!("T{}:{}:{}", w(26, 2), w(62, 2), w(62, 2)),
            3 => format!(" {}:{}:{}.{}", w(26, 2), w(62, 2), w(62, 2), w(1000, 1)),
            _ => format!(" {}:{}:{} ", w(26, 2), w(62, 2), w(62, 2)),
        };
        let s = format!("{y}{s1}{mo}{s2}{d}{tail}");
        shaped += 1;
        quick += usize::from(check(&Py::Text(&s), &Py::None));
        let i = 10_000_000_000_000 + r(90_000_000_000_000) as i64;
        let t = i.to_string();
        assert!(check(&Py::Int(i), &Py::None) && check(&Py::Text(&t), &Py::None), "14 桁は速い道 {i}");
    }
    // 形に合う字の多くを速い道が決めている（決めなければ速くならない。決めないのは時刻が範囲の外の字）
    assert!(quick * 2 > shaped, "速い道が決めた字 {quick} / {shaped}");
}

#[test]
fn lot_key_is_one_to_one() {
    // 鍵が同じ ⇔ work_key の字が同じ（日時の字・日付だけの字・読めない字・空）
    let mut r = rng(777);
    let mut keys: Vec<(String, LotKey)> = vec![];
    for _ in 0..3000 {
        let s = match r(6) {
            0 => format!("2024/{}/{} {}:{:02}:{:02}", 1 + r(2), 1 + r(3), r(3), r(2), r(2)),
            1 => format!("2024-0{}-0{}", 1 + r(2), 1 + r(3)),
            2 => format!("2024-0{}-0{} 00:00:00", 1 + r(2), 1 + r(3)),
            3 => format!("２０２４/0{}/0{}", 1 + r(2), 1 + r(3)),
            4 => ["不明", "", " ", "x"][r(4) as usize].to_string(),
            _ => format!("{}", 20240101000000 + r(3) as i64),
        };
        let v = Py::Text(&s);
        keys.push((work_key(&v, &Py::None), work_lot_key(&v, &Py::None)));
    }
    for (a, ka) in &keys {
        assert_eq!(LotKey::of(a.clone()), *ka);
        assert_eq!(ka.is_empty(), a.is_empty(), "{a:?}");
        for (b, kb) in keys.iter().take(300) {
            assert_eq!(a == b, ka == kb, "{a:?} {b:?}");
        }
    }
    // 日時からの鍵（作業の鍵。版 3.170.0）は、その日時の字の鍵と同じ（0〜9999 年の外も・閏年の 2/29・0 時と 23:59:59 も）
    let fmt = "%Y-%m-%d %H:%M:%S";
    for t in ["2024-02-29 00:00:00", "2024-12-31 23:59:59", "0001-01-01 00:00:00", "9999-12-31 23:59:59", "0999-05-06 07:08:09"] {
        let t = chrono::NaiveDateTime::parse_from_str(t, fmt).unwrap();
        assert_eq!(LotKey::at(t), LotKey::of(t.format(fmt).to_string()), "{t}");
    }
    for d in [chrono::NaiveDate::from_ymd_opt(10000, 1, 1).unwrap(), chrono::NaiveDate::from_ymd_opt(-1, 3, 4).unwrap()] {
        let t = d.and_hms_opt(1, 2, 3).unwrap();
        assert_eq!(LotKey::at(t), LotKey::of(t.format(fmt).to_string()), "{t}");
        assert!(matches!(LotKey::at(t), LotKey::Text(_)), "{t}");
    }
    let base = chrono::NaiveDate::from_ymd_opt(2020, 1, 1).unwrap().and_hms_opt(0, 0, 0).unwrap();
    for _ in 0..20000 {
        let t = base + chrono::Duration::seconds(r(1 << 28) as i64);
        assert_eq!(LotKey::at(t), LotKey::of(t.format(fmt).to_string()), "{t}");
    }
    // 字と数の行き来（text と parse は 1 対 1。日付だけは時刻つきと分ける）
    for s in ["2024-01-02", "2024-01-02 00:00:00", "0001-01-01", "9999-12-31 23:59:59"] {
        let st = Stamp::parse(s).expect(s);
        assert_eq!(st.text(), s);
    }
    assert_ne!(Stamp::parse("2024-01-02").unwrap().code(), Stamp::parse("2024-01-02 00:00:00").unwrap().code());
    for s in ["2024-1-02", "2024/01/02", "2024-01-02T00:00:00", "２０２４-01-02", "2024-01-02 0:00:00"] {
        assert_eq!(Stamp::parse(s), None, "{s}");
    }
}

#[test]
fn dt_of_same_as_chrono() {
    let slow = |s: &str| {
        (s.chars().count() >= 16)
            .then(|| {
                NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S").or_else(|_| NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M")).ok()
            })
            .flatten()
    };
    let mut r = rng(4242);
    let mut list: Vec<String> = [
        "2024-01-02 08:05:30",
        "2024-01-02 08:05:60",
        "2024-02-30 08:05:30",
        "2024-01-02 24:00:00",
        "2024-01-02 08:05",
        "2024-01-02",
        "２０２４-01-02 08:05:30",
    ]
    .map(String::from)
    .to_vec();
    for _ in 0..100_000 {
        list.push(format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", r(10000), r(14), r(33), r(26), r(62), r(62)));
    }
    for s in &list {
        assert_eq!(dt_of(s), slow(s), "{s}");
    }
}

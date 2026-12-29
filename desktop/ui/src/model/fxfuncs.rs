//! 計算列の式で使える関数の一覧（「＋ 関数を入れる」の選びと、書いている関数の書き方の案内）。
//! 名前・引数・説明は今の画面の候補（list-formula.js の SIGS）と同じ（試験が突き合わせる）。並びは使う場面ごと。

/// 名前・引数・説明。
pub type Func = (&'static str, &'static str, &'static str);

pub const GROUPS: [(&str, &[Func]); 6] = [
    (
        "切り替える・合うかを見る",
        &[
            ("if", "条件, 真のとき, 偽のとき", "条件で切り替える"),
            ("ifs", "条件1, 答え1, …, どれでもない時", "条件を順に見て、最初に合った答え"),
            ("switch", "x, 値1, 答え1, …, どれでもない時", "値で切り替える"),
            ("and", "", "論理（a and b）"),
            ("or", "", "論理（a or b）"),
            ("not", "", "論理（not a）"),
            ("in", "x, 値1, 値2, …", "値のどれかと同じか（1／0）"),
            ("contains", "x, 字", "字を含むか"),
            ("startswith", "x, 字", "字で始まるか"),
            ("endswith", "x, 字", "字で終わるか"),
            ("like", "x, 型", "型（* 何文字でも・? 1 字・~ の後はその字）に合うか（英字の大小は区別しない。= と contains は区別する）"),
            ("match", "x, 正規表現", "正規表現に合うか"),
            ("cmp", "a, b", "比べる（数に読めれば数で・-1／0／1）"),
            ("isblank", "x", "空か（1／0）"),
            ("isnum", "x", "数か（'-1' も 1・'0123' は 0）"),
            ("isdigits", "x", "半角の数字だけか（'0123' も 1・'-1' は 0）"),
            ("isdate", "x", "date で日付として読めるか（2026/10/1・20261001 は 1。時刻だけ・和暦は 0）"),
        ],
    ),
    (
        "字を取り出す・つなぐ",
        &[
            ("left", "x, 文字数", "左から切り出す"),
            ("right", "x, 文字数", "右から切り出す"),
            ("mid", "x, 何文字目, 文字数", "途中を切り出す（位置は1から）"),
            ("split", "x, 区切り, 何番目", "区切って何番目か（負は後ろから）"),
            ("textbefore", "x, 区切り, 何番目", "区切りの前（何番目を省くと 1・負は後ろから。無ければ空）"),
            ("textafter", "x, 区切り, 何番目", "区切りの後（何番目を省くと 1・負は後ろから。無ければ空）"),
            ("extract", "x, 正規表現, 組", "正規表現で抜き出す"),
            ("find", "x, 字", "字の位置（無ければ0）"),
            ("findlast", "x, 字", "字が最後に出る位置（無ければ0）"),
            ("concat", "a, b", "つなぐ"),
            ("textjoin", "区切り, 空を飛ばす, 値…", "区切りでつなぐ（空を飛ばす 1 なら空の値を飛ばす）"),
            ("coalesce", "a, b", "空ならb"),
        ],
    ),
    (
        "字を置き換える・整える",
        &[
            ("replace", "x, 字, 置く字, 何番目", "字を置き換える（何番目を省くと全部）"),
            ("regreplace", "x, 正規表現, 置く字", "正規表現で置き換える"),
            ("trim", "x", "前後の空白を取る"),
            ("clean", "x", "空白をそろえ、制御字を消す"),
            ("upper", "x", "大文字へ"),
            ("lower", "x", "小文字へ"),
            ("hankaku", "x", "全角の英数を半角へ"),
            ("zenkaku", "x", "半角の英数・記号・カナを全角へ（~ は ～・\\ は ＼）"),
            ("katakana", "x", "ひらがな・半角カナをカタカナへ"),
            ("hiragana", "x", "カタカナ・半角カナをひらがなへ"),
            ("padleft", "x, 桁, 字", "左を字で埋める"),
            ("padright", "x, 桁, 字（省くと空白）", "右を字で埋める"),
            ("rept", "x, 回数", "字をくり返す"),
            ("text", "x", "文字として読む"),
        ],
    ),
    (
        "数を計算する・数える",
        &[
            ("round", "x, 桁", "四捨五入"),
            ("roundup", "x, 桁", "切り上げ（0 から遠い側）"),
            ("rounddown", "x, 桁", "切り捨て（0 の側）"),
            ("int", "x", "小数を切り捨てた整数（小さい側）"),
            ("ceil", "x", "小数を切り上げた整数"),
            ("abs", "x", "絶対値"),
            ("num", "x", "数として読む"),
            ("sum", "a, b, …", "数の合計"),
            ("avg", "a, b, …", "数の平均"),
            ("min", "a, b, …", "いちばん小さい数"),
            ("max", "a, b, …", "いちばん大きい数"),
            ("sqrt", "x", "平方根"),
            ("len", "x", "文字数"),
            ("lenb", "x", "バイト数（全角 2・半角 1）"),
            ("count", "x, 字", "字が何回出てくるか"),
            ("regcount", "x, 正規表現", "正規表現に合う所の数"),
        ],
    ),
    (
        "日時",
        &[
            ("date", "日時", "年月日（2026-10-01 の形）"),
            ("year", "日時", "年"),
            ("month", "日時", "月"),
            ("day", "日時", "日"),
            ("hour", "日時", "時"),
            ("minute", "日時", "分"),
            ("weekday", "日時", "曜日（1＝日 〜 7＝土）"),
            ("datediff", "始め, 終わり, 'm'", "日時の差（d＝日・h＝時間・m＝分・s＝秒）"),
            (
                "kamadate",
                "釜番, 基準日",
                "釜番（週・曜日・何番目の 3 桁）→ 基準日にいちばん近い日付（前の月・その月・次の月から。基準日を省くと今日）",
            ),
        ],
    ),
    ("変換表", &[("conv", "'変換表', 値…", "変換表で読み替える（マスタ「変換表」）")]),
];

/// 並びに出す短い説明（かっこの中の細かい決まりは、入れた後の案内で見せる）。
pub fn brief(f: &Func) -> String {
    let note = match f.0 {
        "and" => "どちらの条件にも合うか",
        "or" => "どちらかの条件に合うか",
        "not" => "条件に合わないか",
        _ => f.2,
    };
    let mut deep = 0;
    let mut out = String::new();
    for c in note.chars() {
        match c {
            '（' => deep += 1,
            '）' => deep -= 1,
            _ if deep == 0 => out.push(c),
            _ => {}
        }
    }
    out
}

/// 書き方（and・or・not は、かっこを使わず間・前に書く）。
pub fn form(f: &Func) -> String {
    match f.0 {
        "and" | "or" => format!("a {} b", f.0),
        "not" => "not a".into(),
        name => format!("{name}({})", f.1),
    }
}

/// 式に差し込む字と、差し込んだ後に字を打つ所（終わりから戻る字数）。
pub fn put(f: &Func) -> (String, usize) {
    if f.1.is_empty() {
        (format!(" {} ", f.0), 0)
    } else {
        (format!("{}()", f.0), 1)
    }
}

/// 名前・引数・説明のどれかに q の字がある関数を、まとまりごとに。
pub fn find(q: &str) -> Vec<(&'static str, Vec<&'static Func>)> {
    let q = q.trim().to_lowercase();
    let hit = |f: &&Func| q.is_empty() || f.0.contains(&q) || f.1.to_lowercase().contains(&q) || f.2.to_lowercase().contains(&q);
    let out = GROUPS.iter().map(|(g, fs)| (*g, fs.iter().filter(hit).collect::<Vec<_>>()));
    out.filter(|g| !g.1.is_empty()).collect()
}

/// 式の at（字の境目のバイト）で書いている関数（かっこの中なら、いちばん内側の関数）。列の名前と字の中のかっこは数えない。
pub fn writing(src: &str, at: usize) -> Option<&'static Func> {
    let (mut open, mut quote, mut name) = (Vec::new(), None, String::new());
    for c in src.get(..at)?.chars() {
        match (quote, c) {
            (Some(q), c) => {
                if c == q {
                    quote = None;
                }
                continue;
            }
            (_, '[') => quote = Some(']'),
            (_, '\'' | '"') => quote = Some(c),
            (_, '(') => open.push(std::mem::take(&mut name)),
            (_, ')') => {
                open.pop();
            }
            (_, c) if c.is_ascii_alphanumeric() || c == '_' => {
                name.push(c.to_ascii_lowercase());
                continue;
            }
            // 名前とかっこの間は空けてよい
            (_, c) if c.is_whitespace() => continue,
            _ => {}
        }
        name.clear();
    }
    let all = || GROUPS.iter().flat_map(|g| g.1);
    open.iter().rev().find_map(|n| all().find(|f| f.0 == n && !f.1.is_empty()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 今の画面の候補（list-formula.js の SIGS）と、名前・引数・説明が同じ（足した関数の書き忘れも落とす）
    #[test]
    fn the_functions_are_the_ones_the_window_knows() {
        let js = include_str!("../../../../program/app/static/js/list-formula.js");
        let from = js.find("const SIGS=[").unwrap();
        let part = &js[from..from + js[from..].find("\n ];").unwrap()];
        let part: String = part.lines().filter(|l| !l.trim_start().starts_with("//")).collect();
        let (mut words, mut cs) = (Vec::new(), part.chars());
        while let Some(q) = cs.next() {
            if q != '\'' && q != '"' {
                continue;
            }
            let mut w = String::new();
            while let Some(c) = cs.next().filter(|c| *c != q) {
                w.push(if c == '\\' { cs.next().unwrap() } else { c });
            }
            words.push(w);
        }
        let mut web: Vec<Vec<String>> = words.chunks(3).map(<[String]>::to_vec).collect();
        let mut here: Vec<Vec<String>> =
            GROUPS.iter().flat_map(|g| g.1).map(|f| vec![f.0.to_string(), f.1.to_string(), f.2.to_string()]).collect();
        web.sort();
        here.sort();
        assert!(web.len() > 60);
        assert_eq!(here, web);
    }

    /// 書いている関数は、いちばん内側のかっこの名前（列の名前・字の中のかっこ・足し算のかっこは数えない）
    #[test]
    fn the_function_being_written_is_found_at_the_caret() {
        let name = |s: &str| writing(s, s.len()).map(|f| f.0);
        assert_eq!(name("left([客先], "), Some("left"));
        assert_eq!(name("if(left([客先], 1) = 'A', "), Some("if"));
        assert_eq!(name("if((1 + "), Some("if"));
        assert_eq!(name("LEFT ("), Some("left"));
        assert_eq!(name("left([幅(mm)], 2)"), None);
        assert_eq!(name("left([abs(x"), Some("left"), "列の名前の中のかっこは数えない");
        assert_eq!(name("concat('mid(', "), Some("concat"));
        assert_eq!(name("[重量] / 1000"), None);
        assert_eq!(writing("left(1)", 5).map(|f| f.0), Some("left"));
        assert!(writing("重", 1).is_none());
    }

    /// 探す字は、名前にも説明にも効く。並びの説明はかっこの中を省く
    #[test]
    fn functions_are_found_by_what_they_do() {
        let names = |q: &str| find(q).into_iter().flat_map(|g| g.1).map(|f| f.0).collect::<Vec<_>>();
        assert_eq!(names("区切って"), ["split"]);
        assert_eq!(names("DATED"), ["datediff"]);
        assert!(names("無い名前").is_empty());
        assert_eq!(find("").len(), GROUPS.len());
        let brief = |n: &str| brief(find(n)[0].1.iter().find(|f| f.0 == n).unwrap());
        assert_eq!((brief("find").as_str(), brief("and").as_str()), ("字の位置", "どちらの条件にも合うか"));
        let f = |n: &str| find(n).into_iter().flat_map(|g| g.1).find(|f| f.0 == n).unwrap();
        assert_eq!((form(f("abs")), put(f("abs"))), ("abs(x)".into(), ("abs()".into(), 1)));
        assert_eq!((form(f("and")), put(f("and"))), ("a and b".into(), (" and ".into(), 0)));
    }
}

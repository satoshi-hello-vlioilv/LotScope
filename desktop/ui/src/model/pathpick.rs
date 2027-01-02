//! 場所（フォルダ・ファイル）を選ぶ窓の決まり: 貼った字を整える・開く所・選ぶ物・左の場所・知らせ。

use serde::Serialize;
use serde_json::Value;

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

fn arr(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

/// 選ぶ物がファイルなら、その呼び名（フォルダなら None）。
pub fn file_word(purpose: &str) -> Option<&'static str> {
    match purpose {
        "sqlite" | "exe" => Some("ファイル"),
        _ => None,
    }
}

/// 貼った字を整える（前後の引用符と空白、file:/// を外す）。
pub fn tidy(t: &str) -> String {
    let t = t.trim().trim_matches(|c| c == '"' || c == '\'').trim();
    let Some(rest) = t.get(..5).filter(|h| h.eq_ignore_ascii_case("file:")).map(|_| &t[5..]) else { return t.into() };
    let rest = lotscope_core::path_gate::percent_decode(rest);
    let Some(body) = rest.strip_prefix("//") else { return t.into() };
    let (host, path) = body.split_at(body.find('/').unwrap_or(body.len()));
    let drive = path.len() > 2 && path.as_bytes()[1].is_ascii_alphabetic() && path.as_bytes()[2] == b':';
    match host {
        "" | "localhost" if drive => path[1..].replace('/', "\\"),
        "" | "localhost" => path.into(),
        h => format!("\\\\{h}{}", path.replace('/', "\\")),
    }
}

/// 1 つ上のフォルダ（共有は \\サーバー\共有 より上へ行かない）。
pub fn up(p: &str) -> String {
    let share = p.strip_prefix("\\\\").is_some_and(|r| r.split('\\').count() == 2 && !r.ends_with('\\'));
    let cut = p.rfind(['\\', '/']).filter(|i| !share && i + 1 < p.len());
    let u = match cut {
        Some(0) => &p[..1],
        Some(i) => &p[..i],
        None => p,
    };
    let drive = u.len() == 2 && u.as_bytes()[0].is_ascii_alphabetic() && u.ends_with(':');
    if drive {
        format!("{u}\\")
    } else {
        u.into()
    }
}

pub fn same(a: &str, b: &str) -> bool {
    let n = |t: &str| tidy(t).trim_end_matches(['\\', '/']).to_lowercase();
    n(a) == n(b)
}

/// 開く所: 欄の値。空なら、このアプリで使っている最初の届く場所（フォルダを選ぶ欄は、その 1 つ上）。
pub fn start(value: &str, places: &[Value], purpose: &str) -> Option<String> {
    let v = tidy(value);
    if !v.is_empty() {
        return Some(v);
    }
    let reach = |x: &&Value| x["reach"] == true;
    let first = places.iter().filter(reach).find(|x| x["group"] == "app").or_else(|| places.iter().find(reach))?;
    let p = s(first, "path");
    Some(if file_word(purpose).is_none() && first["group"] == "app" { up(p) } else { p.into() })
}

/// 選ぶ物のアドレス（フォルダを選ぶ欄で行を選んでいなければ、いまのフォルダ）。
pub fn chosen(d: &Value, sel: Option<usize>, purpose: &str) -> Option<String> {
    let e = sel.and_then(|i| arr(&d["entries"]).get(i));
    let (file, dir) = (file_word(purpose).is_some(), |e: &&Value| e["dir"] == true);
    if file {
        return e.filter(|e| !dir(e)).map(|e| s(e, "path").into());
    }
    let path = e.filter(dir).map_or(s(d, "path"), |e| s(e, "path"));
    (!path.is_empty()).then(|| path.into())
}

/// 選ぶフォルダに「使える場所」の印が付いているか。
pub fn marked(d: &Value, sel: Option<usize>) -> bool {
    let e = sel.and_then(|i| arr(&d["entries"]).get(i)).filter(|e| e["dir"] == true).unwrap_or(d);
    e["mark"]["tone"] == "ok"
}

/// 開いた所でファイルを選んでおく行。
pub fn preset(d: &Value) -> Option<usize> {
    let f = s(d, "file");
    arr(&d["entries"]).iter().position(|e| !f.is_empty() && e["name"] == f)
}

/// 上の知らせ（悪い知らせか・字）。
pub fn state(d: &Value) -> Option<(bool, String)> {
    let bad = [s(d, "problem"), s(d, "error")].into_iter().find(|t| !t.is_empty());
    let mark = s(&d["mark"], "text");
    bad.map(|t| (true, t.into())).or_else(|| (!mark.is_empty()).then(|| (false, format!("このフォルダ: {mark}"))))
}

/// 並びの下の知らせ（空・ほかの件数）。
pub fn foot(d: &Value, purpose: &str) -> Option<String> {
    let n = |k: &str| d[k].as_u64().unwrap_or(0);
    if n("more") > 0 {
        return Some(format!("ほか {} 件（アドレスを打って絞ってください）", n("more")));
    }
    if s(d, "path").is_empty() || !arr(&d["entries"]).is_empty() {
        return None;
    }
    let none = match purpose {
        "exe" => "選べるファイル（.exe）もフォルダもありません",
        p if file_word(p).is_some() => "選べるファイル（.sqlite3・.parquet）もフォルダもありません",
        _ => "中にフォルダはありません",
    };
    Some(format!("{none}{}", if n("others") > 0 { format!("（ファイル {} 個）", n("others")) } else { String::new() }))
}

pub fn when(iso: &str) -> String {
    iso.replace('T', " ").replace('-', "/")
}

/// 左の場所。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Place {
    pub label: String,
    pub path: String,
    pub on: bool,
    pub off: bool,
}

/// 左の場所の段（題・場所）。
pub fn side(places: &[Value], here: &str) -> Vec<(&'static str, Vec<Place>)> {
    let of = |g: &str| {
        let mine = places.iter().filter(|x| x["group"] == g);
        let one = |x: &Value| Place {
            label: s(x, "label").into(),
            path: s(x, "path").into(),
            on: !here.is_empty() && same(s(x, "path"), here),
            off: x["reach"] == false,
        };
        mine.map(one).collect::<Vec<_>>()
    };
    [("このアプリで使っている場所", of("app")), ("この PC", of("pc"))].into_iter().filter(|(_, v)| !v.is_empty()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// エクスプローラー・ブラウザから貼った字を、そのまま使える場所にする。
    #[test]
    fn pasted_paths_are_tidied() {
        assert_eq!(tidy(" \"C:\\台帳\\a.sqlite3\" "), "C:\\台帳\\a.sqlite3");
        assert_eq!(tidy("file:///C:/Box/%E5%8F%B0%E5%B8%B3"), "C:\\Box\\台帳");
        assert_eq!(tidy("file://sv01/共有/a"), "\\\\sv01\\共有\\a");
        assert_eq!(tidy("file:///home/a"), "/home/a");
    }

    /// 共有の根・ドライブの根より上へは行かない。
    #[test]
    fn up_stops_at_the_root() {
        assert_eq!(up("\\\\sv\\共有\\工程"), "\\\\sv\\共有");
        assert_eq!(up("\\\\sv\\共有"), "\\\\sv\\共有");
        assert_eq!((up("C:\\台帳"), up("/tmp"), up("/a/b")), ("C:\\".into(), "/".into(), "/a".into()));
    }

    /// 空の欄は、フォルダなら使っている場所の 1 つ上から開く（並ぶフォルダが見える）。
    #[test]
    fn an_empty_field_starts_beside_a_used_place() {
        let p = [json!({"group": "app", "path": "/x/a", "reach": false}), json!({"group": "app", "path": "/x/b", "reach": true})];
        assert_eq!(start("", &p, "worklog").unwrap(), "/x");
        assert_eq!(start("", &p, "sqlite").unwrap(), "/x/b");
        assert_eq!(start(" /y ", &p, "sqlite").unwrap(), "/y");
        assert!(start("", &[], "sqlite").is_none());
    }

    /// ファイルを選ぶ欄でフォルダは選べない。フォルダを選ぶ欄は、いまのフォルダも選べる。
    #[test]
    fn only_the_right_kind_can_be_chosen() {
        let d = json!({"path": "/x", "entries": [{"name": "a", "path": "/x/a", "dir": true}, {"name": "b", "path": "/x/b", "dir": false}], "file": "b"});
        assert_eq!((chosen(&d, Some(0), "sqlite"), chosen(&d, Some(1), "sqlite")), (None, Some("/x/b".into())));
        assert_eq!((chosen(&d, None, "worklog"), chosen(&d, Some(0), "worklog")), (Some("/x".into()), Some("/x/a".into())));
        assert_eq!(preset(&d), Some(1));
        assert!(foot(&json!({"path": "/x", "entries": [], "others": 3}), "worklog").unwrap().ends_with("（ファイル 3 個）"));
    }
}

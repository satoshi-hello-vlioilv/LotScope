//! マスタ管理の「マスタの置き場」: いまの置き場・全員の置き場・変える先の確かめ・これまでの置き場。
//! 置き場は「上のフォルダ＋フォルダの名前」で決める。中身の箱の答え（/api/masters/place・place/check）を字と形にする。
//! 描く所は view/master/place.rs。

use serde_json::Value;

use super::conv::{arr, word};
use super::master::{who, Place};
use super::pathpick::{same, tidy};

pub const ENDS: [char; 2] = ['\\', '/'];

/// 置き場を、上のフォルダと名前に分ける。
pub fn split(p: &str) -> (String, String) {
    let s = tidy(p);
    let s = s.trim_end_matches(ENDS);
    match s.rfind(ENDS) {
        None => (String::new(), s.into()),
        Some(i) => (if i == 0 { &s[..1] } else { &s[..i] }.into(), s[i + 1..].into()),
    }
}

/// 道の区切り（いまの置き場に合わせる）。
pub fn sep(cur: &str) -> char {
    if cur.contains('/') && !cur.contains('\\') {
        '/'
    } else {
        '\\'
    }
}

/// いまの置き場（手元のみなら空）。
pub fn now(d: &Value) -> &str {
    if d["mode"] == "shared" {
        word(&d["dir"])
    } else {
        ""
    }
}

/// 前の置き場を使う PC が残っている札の頭。
const LEFT: &str = "前の置き場に";

/// いまの置き場の説明（状態・決めた所）。
pub fn about(d: &Value) -> (&'static str, &'static str) {
    let what = match Place::of(d) {
        Place::Local => "アプリの data/ に保存しています。ほかの PC とは共有していません。共有するときは、下で共有フォルダを選びます。",
        Place::Down => "共有の置き場に届きません。前に取り込んだ写しを表示中で、届くまで保存できません。",
        Place::Checking => "共有の置き場の答えが遅く、届くかを確かめています。前に取り込んだ写しを表示中で、保存はできます（届かなければ、保存のときに断ります）。",
        // 全員の置き場と違うのに「全員で同じ」とは言わない
        Place::Shared if pin(d).same == Some(false) => "この PC だけ、全員の置き場と違う共有フォルダのマスタを使っています。",
        // 変えた直後など、前の置き場を使う PC が残る間も同じ
        Place::Shared if pin(d).tags.iter().any(|t| t.0.starts_with(LEFT)) => "共有フォルダに置いています。まだ前の置き場を使っている PC があります。",
        Place::Shared => "共有フォルダに置き、全員の PC で同じマスタを使っています。",
    };
    let from = match (d["mode"] == "shared", d["override"] == true) {
        (false, _) => "",
        (_, true) => "この PC で選んだ置き場です（設定ファイルより先に使います）。",
        _ => "設定ファイル（master_share.dir）で決めた置き場です。",
    };
    (what, from)
}

/// 確かめる前に分かること（送らずに言う字）。None なら、中身の箱に確かめる。
pub fn early(cur: &str, parent: &str, name: &str) -> Option<&'static str> {
    if parent.trim().is_empty() {
        return Some("置く場所（上のフォルダ）を入れると、変えられるかを確かめます。");
    }
    let dest = format!("{}{}{}", tidy(parent).trim_end_matches(ENDS), sep(cur), name.trim());
    let here = !cur.is_empty() && dest.to_lowercase() == cur.to_lowercase();
    here.then_some("いまの置き場です。変えるときは、置く場所かフォルダの名前を直してください。")
}

/// 確かめた答えの種類。
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    /// いまの置き場（消さずに残す）
    Old,
    Copy,
    Switch,
    /// 何も写さず、空のまま切り替える（配布の置き場だけ）
    Empty,
    No,
}

pub fn kind(pl: &Value) -> Kind {
    match (pl["ok"] == true, pl["mode"] == "switch") {
        (false, _) => Kind::No,
        (_, true) => Kind::Switch,
        _ => Kind::Copy,
    }
}

/// 決めるボタンの字。
pub fn go(pl: &Value) -> &'static str {
    if pl["mode"] == "switch" {
        "この置き場に切り替える"
    } else {
        "写して、この置き場に変える"
    }
}

/// 確かめた結果の字（注意・答え・変えた後に起きること）。
pub fn verdict(pl: &Value) -> (String, String, &'static str) {
    if kind(pl) == Kind::No {
        let why = [&pl["problem"], &pl["error"]].into_iter().map(word).find(|t| !t.is_empty());
        return (String::new(), format!("✕ {}", why.unwrap_or("変えられません。")), "");
    }
    let care = Some(word(&pl["caution"])).filter(|t| !t.is_empty()).map_or(String::new(), |t| format!("⚠ {t}"));
    let then = "変えたあと、ほかの PC はマスタを読みに行くついでに（数秒ごと）新しい置き場へ移ります。前の置き場のマスタは消しません。";
    (care, format!("✓ {}", word(&pl["note"])), then)
}

/// 変えた後のフォルダの形: 上のフォルダごとに、中の置き場（名前・種類・添える字）。
#[derive(Clone, PartialEq, Debug)]
pub struct Root {
    pub path: String,
    pub items: Vec<Item>,
}

/// 木の中の 1 つ（名前・種類・添える字）。
pub type Item = (String, Kind, String);

pub fn tree(cur: &str, (parent, name): (&str, &str), pl: &Value) -> Vec<Root> {
    let (at, was) = split(cur);
    let to = tidy(parent).trim_end_matches(ENDS).to_string();
    let k = kind(pl);
    let why = match k {
        Kind::Switch => "← 既にマスタがある（写さずに切り替える）".to_string(),
        Kind::Copy => {
            let what = if cur.is_empty() { "この PC のマスタ" } else { "いまの置き場のマスタと利用状況の記録" };
            let kb = ((pl["bytes"].as_f64().unwrap_or(0.) / 1024.).round() as u64).max(1);
            format!("← {what}を写す（{} ファイル・{kb} KB）", pl["files"])
        }
        _ => "使えません".into(),
    };
    let name = if name.trim().is_empty() { "（名前）" } else { name.trim() };
    let old = (!cur.is_empty()).then(|| (was, Kind::Old, "いまの置き場・消さずに残す".to_string()));
    roots(at, old, to, (name.to_string(), k, why))
}

/// いまの置き場（at の中の old）と新しい置き場（to の中の new）を、同じフォルダの中なら 1 つにまとめる。
pub fn roots(at: String, old: Option<Item>, to: String, new: Item) -> Vec<Root> {
    let root = |path: String, items| Root { path, items };
    match old {
        None => vec![root(to, vec![new])],
        Some(old) if !at.is_empty() && at.to_lowercase() == to.to_lowercase() => vec![root(to, vec![old, new])],
        Some(old) => vec![root(at, vec![old]), root(to, vec![new])],
    }
}

/// 長い道は、先頭（サーバー）と末尾の 2 段を残して真ん中を縮める。
pub fn short(p: &str) -> String {
    let unc = p.starts_with("\\\\");
    let parts: Vec<&str> = p.split(ENDS).filter(|t| !t.is_empty()).collect();
    if parts.len() <= 3 {
        return p.into();
    }
    format!("{}{}\\…\\{}", if unc { "\\\\" } else { "" }, parts[0], parts[parts.len() - 2..].join("\\"))
}

/// 札（字・訳・注意か）。
pub type Tag = (String, String, bool);

/// 全員のマスタの置き場の行。
#[derive(Clone, PartialEq, Debug)]
pub struct Pin {
    /// 全員の置き場（まだ配っていなければ空）
    pub dir: String,
    /// この PC がそろっているか（None: まだ配っていない）
    pub same: Option<bool>,
    pub tags: Vec<Tag>,
    /// 置き場の無いとき・配れないときの字と訳
    pub note: (&'static str, &'static str),
    /// いつ・だれが配ったか
    pub tip: String,
    /// 押せる手: この PC をそろえる・この PC の置き場を配る
    pub follow: bool,
    pub publish: bool,
}

pub fn stamp(v: &Value) -> String {
    word(v).replace('T', " ").chars().take(16).collect()
}

pub fn pin(d: &Value) -> Pin {
    let (p, mine, can) = (&d["pin"], now(d), d["canChange"] == true);
    let (dir, known) = (word(&p["dir"]), p.is_object());
    let local = "この PC は手元のみ（配れません）";
    let local_why = "この PC のマスタは手元のみ（この PC の中だけ）なので、全員へ配れません。全員へ配るには、マスタの置き場を共有フォルダにしてください";
    let lone = can && known && mine.is_empty();
    if dir.is_empty() {
        let note = match () {
            _ if !known => ("配る版を決めると、決めた人の PC の置き場を一緒に全員へ配ります", ""),
            _ if lone => (local, local_why),
            _ => ("まだ配っていません（各 PC は、前の置き場の印をたどって移ります）", ""),
        };
        let publish = can && known && !lone;
        return Pin { dir: String::new(), same: None, tags: vec![], note, tip: String::new(), follow: false, publish };
    }
    let ok = same(dir, mine);
    let whose = [&p["setBy"], &p["setPc"]].into_iter().map(word).filter(|t| !t.is_empty()).collect::<Vec<_>>().join("・");
    let tip = format!("{} {whose} が配りました。配る版と一緒に全員の PC へ届き、各 PC は起動したとき・30 分ごとに受け取って、数秒でこの置き場へ移ります。マスタの置き場を変えると、ここも新しい置き場になります。", stamp(&p["setAt"]));
    let mut tags = vec![match (ok, mine.is_empty()) {
        (true, _) => ("✓ この PC も同じ".into(), String::new(), false),
        (_, true) => ("この PC は手元のみ".into(), "この PC の中だけ（手元のみ）".into(), true),
        _ => ("この PC だけ別".into(), mine.to_string(), true),
    }];
    tags.extend(count(d, dir));
    let reach = arr(&d["using"]).iter().find(|u| same(word(&u["dir"]), dir)).is_none_or(|u| u["reachable"] != false);
    let note = if !ok && lone { (local, local_why) } else { ("", "") };
    Pin { dir: dir.into(), same: Some(ok), tags, note, tip, follow: !ok && can && reach, publish: !ok && can && !lone }
}

/// その置き場を使っている PC の数と、ほかの置き場に残っている数。
fn count(d: &Value, dir: &str) -> Vec<Tag> {
    let names = |u: &Value| {
        let one = |x: &Value| if word(&x["pc"]).is_empty() { word(&x["login"]) } else { word(&x["pc"]) }.to_string();
        arr(&u["pcs"]).iter().map(one).collect::<Vec<_>>().join("・")
    };
    let n = |u: &Value| arr(&u["pcs"]).len();
    let (here, rest): (Vec<&Value>, Vec<&Value>) = arr(&d["using"]).iter().partition(|u| same(word(&u["dir"]), dir));
    let mut out = vec![];
    if let Some(u) = here.first() {
        match u["reachable"].as_bool() {
            None => return vec![("確かめ中".into(), format!("{dir} の答えが遅く、届くかを確かめています"), false)],
            Some(false) => {
                let why = format!("{dir} に届きません（この PC の見え方・つながりを確かめてください）。届かないあいだ、この PC は今の置き場のまま使います");
                return vec![("この PC から届きません".into(), why, true)];
            }
            _ if n(u) == 0 => out.push(("使っている PC 0 台".into(), "いまこの置き場を使っている PC はありません".into(), false)),
            _ => out.push((format!("使っている PC {} 台", n(u)), format!("いまこの置き場を使っている PC: {}", names(u)), false)),
        }
    }
    let rest: Vec<&Value> = rest.into_iter().filter(|u| n(u) > 0).collect();
    if !rest.is_empty() {
        let list: Vec<String> = rest.iter().map(|u| format!("{}: {}", word(&u["dir"]), names(u))).collect();
        let why = format!("{}\n（起動したとき・30 分ごとに、全員の置き場へ移ります）", list.join("\n"));
        out.push((format!("{LEFT} {} 台", rest.iter().map(|u| n(u)).sum::<usize>()), why, true));
    }
    out
}

/// これまでの置き場: 道（空なら手元のみ）・いつまで、だれが変えたか・上の欄へ入れて戻せるか。
pub fn history(d: &Value) -> Vec<(String, String, bool)> {
    let one = |h: &Value| {
        let (dir, by) = (word(&h["dir"]), &h["by"]);
        let named = !word(&by["pc"]).is_empty() || !word(&by["login"]).is_empty();
        let by = if named { format!("・{} が変えた", who(by)) } else { String::new() };
        let back = d["canChange"] == true && !dir.is_empty() && !same(dir, now(d));
        (dir.to_string(), format!("{} まで{by}", stamp(&h["until"])), back)
    };
    arr(&d["history"]).iter().map(one).collect()
}

/// 欄の下に出す、よく使う場所（名・道・前から置き場か）。いまの置き場と、欄に入っている物は出さない。
pub fn chips(places: &[Value], parent: &str, mine: &str) -> Vec<(String, String, bool)> {
    let fit = |x: &&Value| x["group"] == "app" && x["reach"] != false && x["key"] != mine && !same(word(&x["path"]), parent);
    places
        .iter()
        .filter(fit)
        .map(|x| (word(&x["label"]).into(), word(&x["path"]).into(), mine == "master" && x["key"] == "oldmaster"))
        .collect()
}

/// 選んだ場所を欄へ入れる形（上のフォルダ・名前）。前から置き場なら分けて入れ、ふつうのフォルダなら、その中に置く（名前はそのまま）。
pub fn picked(path: &str, place: bool) -> (String, Option<String>) {
    if !place {
        return (path.into(), None);
    }
    let (a, b) = split(path);
    (a, Some(b))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// 置き場は上のフォルダと名前に分け、選んだ場所が前から置き場のときだけ名前も替える。
    #[test]
    fn a_place_is_a_parent_and_a_name() {
        let s = |p: &str| {
            let (a, b) = split(p);
            format!("{a}|{b}")
        };
        assert_eq!(
            [s("\\\\sv\\kyo\\Masters\\"), s("/Masters"), s("\"C:\\a\\b\""), s("x")],
            ["\\\\sv\\kyo|Masters", "/|Masters", "C:\\a|b", "|x"]
        );
        assert_eq!(picked("\\\\sv\\old", true), ("\\\\sv".into(), Some("old".into())));
        assert_eq!(picked("\\\\sv\\kyo", false), ("\\\\sv\\kyo".into(), None));
    }

    /// 送る前に分かること（空・いまの置き場）は、確かめに行かずに言う。
    #[test]
    fn the_present_place_is_known_at_once() {
        let e = |p: &str, n: &str| early("\\\\sv\\kyo\\Masters", p, n).map(|t| t.chars().take(5).collect::<String>());
        assert_eq!([e(" ", "M"), e("\\\\SV\\kyo\\", "masters")], [Some("置く場所（".into()), Some("いまの置き".into())]);
        assert_eq!(e("\\\\sv\\kyo", "Masters2"), None);
    }

    /// 変えた後の形: 同じフォルダの中なら 1 つの木に並べ、いまの置き場は残る物として出す。
    #[test]
    fn the_old_place_stays_in_the_picture() {
        let pl = json!({"ok": true, "mode": "copy", "files": 9, "bytes": 90000});
        let t = tree("\\\\sv\\kyo\\Masters", ("\\\\sv\\kyo", "M2"), &pl);
        assert_eq!((t.len(), t[0].items[0].1, t[0].items[1].1), (1, Kind::Old, Kind::Copy));
        assert_eq!(t[0].items[1].2, "← いまの置き場のマスタと利用状況の記録を写す（9 ファイル・88 KB）");
        let t = tree("\\\\sv\\kyo\\Masters", ("\\\\sv2\\x", ""), &json!({"ok": false}));
        assert_eq!((t.len(), t[1].items[0].0.as_str(), t[1].items[0].1), (2, "（名前）", Kind::No));
        assert_eq!(tree("", ("\\\\sv\\kyo", "M"), &pl).len(), 1);
    }

    /// 全員の置き場: 違うときだけ、そろえる・配る手を出す。届かない置き場へはそろえられない。
    #[test]
    fn a_strayed_pc_is_told_how_to_return() {
        let mut d = json!({"mode": "shared", "reachable": true, "dir": "\\\\sv\\a\\M", "canChange": true, "pin": {"dir": "\\\\sv\\a\\m/"},
            "using": [{"dir": "\\\\sv\\a\\M", "reachable": true, "pcs": [{"pc": "P1"}]}, {"dir": "\\\\sv\\old", "reachable": true, "pcs": [{"pc": "P2"}, {"login": "u"}]}]});
        let p = pin(&d);
        assert_eq!((p.same, p.follow, p.publish), (Some(true), false, false));
        assert!(about(&d).0.contains("まだ前の置き場"));
        d["using"][1]["pcs"] = json!([]);
        assert!(about(&d).0.contains("全員の PC で同じ"));
        d["using"][1]["pcs"] = json!([{"pc": "P2"}, {"login": "u"}]);
        assert_eq!(
            p.tags.iter().map(|t| t.0.as_str()).collect::<Vec<_>>(),
            ["✓ この PC も同じ", "使っている PC 1 台", "前の置き場に 2 台"]
        );
        d["dir"] = json!("\\\\sv\\b\\c\\d\\M");
        let p = pin(&d);
        assert!(about(&d).0.contains("この PC だけ"));
        assert_eq!((p.same, p.follow, p.publish, p.tags[0].0.as_str()), (Some(false), true, true, "この PC だけ別"));
        d["using"][0]["reachable"] = json!(false);
        assert!(!pin(&d).follow);
        d["mode"] = json!("local");
        assert_eq!((pin(&d).publish, pin(&d).note.0), (false, "この PC は手元のみ（配れません）"));
    }

    /// これまでの置き場は、いまの置き場と手元のみのほかを、欄へ入れて戻せる。
    #[test]
    fn an_old_place_can_be_chosen_again() {
        let d = json!({"mode": "shared", "dir": "\\\\sv\\a", "canChange": true, "history": [
            {"dir": "\\\\sv\\old", "until": "2026-12-01T08:00:30", "by": {"pc": "P1", "login": "u"}}, {"dir": "", "until": ""}, {"dir": "\\\\SV\\a\\", "until": ""}]});
        let h = history(&d);
        assert_eq!(h[0].1, "2026-12-01 08:00 まで・P1／u が変えた");
        assert_eq!(h.iter().map(|x| x.2).collect::<Vec<_>>(), [true, false, false]);
    }
}

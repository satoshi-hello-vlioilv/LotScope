//! マスタ管理の「アプリの配布」: 配布の流れ（版を置く → 配る版を選ぶ → 各 PC がそろう）・置いてある版・配布の置き場の変え方。
//! 窓の答え（/__desktop/release）と中身の箱の答え（/api/release/place/check）を、字と形にする。描く所は view/master/release.rs。

use serde_json::{json, Value};

use super::conv::{arr, word};
use super::master::Tone;
use super::numfmt::to_fixed;
use super::pathpick::tidy;
use super::placeform::{self as pf, Kind, Root};
use super::presence::nums;

pub fn mb(v: &Value) -> String {
    format!("{} MB", to_fixed(v.as_f64().unwrap_or(0.) / 1_048_576., 1))
}

/// 配る版（まだ決めていなければ空）。
pub fn live(d: &Value) -> &str {
    word(&d["distributed"]["version"])
}

/// 推奨アップデートの札が付いているか。
pub fn pushed(d: &Value) -> bool {
    let r = &d["distributed"]["recommended"];
    !r.is_null() && r != false
}

/// 置いてある版を答えた時が「いつの物か」。
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Fresh {
    /// 前に読んだ内容を出して、置き場をたどり直している
    #[default]
    Checking,
    New,
    /// たどり直せなかった
    Stale,
}

pub fn fresh(d: &Value, f: Fresh) -> (String, String) {
    let at: String = word(&d["checkedAt"]).chars().skip(11).take(5).collect();
    let when = if at.is_empty() { "前に".to_string() } else { format!("{at} に") };
    match f {
        Fresh::Checking => (
            format!("最新を確かめています（{when}読んだ内容を表示中）"),
            "前に読んだ内容を表示しています。置き場をたどり直し、変わっていれば描き直します".into(),
        ),
        Fresh::Stale => {
            (format!("確かめられませんでした（{when}読んだ内容）"), format!("置き場をたどり直せませんでした。表示は{when}読んだ内容です"))
        }
        Fresh::New if at.is_empty() => ("✓ 確かめた最新".into(), "置き場をたどって確かめた内容です".into()),
        Fresh::New => (format!("✓ {at} に確かめた最新"), "置き場をたどって確かめた内容です".into()),
    }
}

/// 同じ置き場の答えか（時刻と、覚えた答えかを除く）。同じなら描き直さない。
pub fn alike(a: &Value, b: &Value) -> bool {
    let bare = |v: &Value| {
        let mut v = v.clone();
        if let Some(m) = v.as_object_mut() {
            m.remove("cached");
            m.remove("checkedAt");
        }
        v
    };
    bare(a) == bare(b)
}

/// 流れの段の様子。
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Step {
    /// まだ・ふつう
    Plain,
    Done,
    /// この PC がまだそろっていない
    Wait,
}

/// 流れの 1 段: 題・いまの様子・添える字・段の様子。
pub type Stage = (&'static str, String, String, Step);

pub fn flow(d: &Value) -> [Stage; 3] {
    let (cur, mine) = (live(d), word(&d["me"]["current"]));
    let dist = &d["distributed"];
    let n = arr(&d["versions"]).len();
    let put = if n == 0 { Step::Plain } else { Step::Done };
    let one = ("① 版を置く", format!("{n} 版を置いてあります"), "GitHub Releases の ZIP を選ぶ".to_string(), put);
    if cur.is_empty() {
        let all = "決まるまでは、いちばん新しい版を取り込みます";
        return [
            one,
            ("② 配る版を選ぶ", "まだ決めていません".into(), "一覧の「この版を配る」で決める".into(), Step::Plain),
            ("③ 各 PC がそろう", all.into(), AFTER.into(), Step::Plain),
        ];
    }
    let was = word(&dist["previous"]);
    let by =
        [pf::stamp(&dist["setAt"]), word(&dist["setBy"]).to_string()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ");
    let by = if was.is_empty() { by } else { format!("{by}・前は {was}") };
    let (said, at) = if mine == cur {
        (format!("この PC は配る版（{cur}）で動いています"), Step::Done)
    } else {
        (format!("この PC は開き直すと {mine} → {cur} になります"), Step::Wait)
    };
    [one, ("② 配る版を選ぶ", format!("配る版 {cur}"), by, Step::Done), ("③ 各 PC がそろう", said, AFTER.into(), at)]
}

const AFTER: &str = "起動したとき・30 分ごとに確かめ、取り込んでから開き直したときにそろいます（データ・設定は触りません）";

/// 版の行で押せる手。
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    Give,
    /// 前の版に戻す
    Back,
    Remove,
    Push,
    Unpush,
}

impl Act {
    pub fn word(self) -> &'static str {
        match self {
            Act::Give => "この版を配る",
            Act::Back => "この版に戻す",
            Act::Remove => "消す",
            Act::Push => "推奨にする",
            Act::Unpush => "推奨を外す",
        }
    }

    pub fn tip(self) -> &'static str {
        match self {
            Act::Give => "全員の PC が、次に確かめたとき（起動・30 分ごと）にこの版を取り込みます",
            Act::Back => "配る版を、この版に戻します",
            Act::Remove => "置き場からこの版を消します（配っている版は消せません）",
            Act::Push => "この版を使っていない PC に、更新を促す控えめな知らせを出します（「推奨を外す」で止められます）",
            Act::Unpush => "各 PC への知らせを止めます（配る版はそのまま）",
        }
    }
}

/// 置いてある版の 1 行。
#[derive(Clone, PartialEq, Debug)]
pub struct Ver {
    pub version: String,
    pub live: bool,
    pub tags: Vec<(&'static str, Tone)>,
    pub when: String,
    pub who: String,
    pub zip: String,
    pub size: String,
    pub acts: Vec<Act>,
}

/// busy: 版を置いている最中は、どの手も出さない。
/// 次に手を出す段（0 置く・1 選ぶ）。配る版が決まっていれば無い。
pub fn next(d: &Value) -> Option<usize> {
    match (arr(&d["versions"]).is_empty(), live(d).is_empty()) {
        (true, _) => Some(0),
        (_, true) => Some(1),
        _ => None,
    }
}

pub fn versions(d: &Value, busy: bool) -> Vec<Ver> {
    let (cur, was, mine) = (live(d), word(&d["distributed"]["previous"]), word(&d["me"]["current"]));
    let can = d["me"]["canRelease"] == true && !busy;
    let one = |v: &Value| {
        let ver = word(&v["version"]);
        let on = ver == cur;
        let tags = [
            (on, "配っている", Tone::Ok),
            (on && pushed(d), "↻ 推奨", Tone::Amber),
            (!was.is_empty() && ver == was, "前に配った", Tone::Plain),
            (ver == mine, "この PC", Tone::Info),
        ];
        let older = !cur.is_empty() && nums(&v["version"]) < nums(&json!(cur));
        let acts = match (can, on) {
            (false, _) => vec![],
            (_, true) => vec![if pushed(d) { Act::Unpush } else { Act::Push }],
            _ => vec![if older { Act::Back } else { Act::Give }, Act::Remove],
        };
        let some = |vs: &[&Value]| vs.iter().map(|v| word(v)).filter(|t| !t.is_empty()).map(str::to_string).collect::<Vec<_>>();
        let or = |t: String| if t.is_empty() { "-".to_string() } else { t };
        Ver {
            version: ver.into(),
            live: on,
            tags: tags.into_iter().filter(|t| t.0).map(|t| (t.1, t.2)).collect(),
            when: or(pf::stamp(&v["placedAt"])),
            who: some(&[&v["placedPc"], &v["placedBy"]]).join("／"),
            zip: or(some(&[&v["source"], &v["zip"]]).into_iter().next().unwrap_or_default()),
            size: mb(&v["bytes"]),
            acts,
        }
    };
    arr(&d["versions"]).iter().map(one).collect()
}

/// 版を置いている最中の様子: いまの段・進み（分からない間は None）・添える字。
pub fn progress(name: &str, size: f64, p: &Value) -> (&'static str, Option<f64>, String) {
    let stage = if p["state"] == "running" { Some(word(&p["stage"])).filter(|t| !t.is_empty()).unwrap_or("check") } else { "send" };
    let (words, total) = (
        match stage {
            "copy" => "置き場へ写しています",
            "finish" => "写した物を確かめて仕上げています",
            "send" => "ZIP を送っています",
            _ => "ZIP の中身を確かめています（このアプリの物か・版・exe）",
        },
        p["total"].as_f64().unwrap_or(0.),
    );
    let copying = stage == "copy" && total > 0.;
    let at = match stage {
        "finish" => Some(1.),
        _ => copying.then(|| (p["done"].as_f64().unwrap_or(0.) / total * 100.).round() / 100.),
    };
    let mut t = format!("{name}（{}）", mb(&json!(size)));
    if copying {
        t += &format!("・{} / {}", mb(&p["done"]), mb(&p["total"]));
    }
    if let Some(s) = p["elapsed"].as_f64() {
        t += &format!("・経過 {} 秒", s.round());
    }
    (words, at, t)
}

/// 配った後の言葉（良いか・字）。
pub fn given(got: &Value, cur: &str) -> (bool, String) {
    let was = if cur.is_empty() { String::new() } else { format!("（前は {cur}）") };
    let back = if cur.is_empty() {
        String::new()
    } else {
        format!("\n戻すときは、一覧の {cur} の「この版に戻す」を押すだけです。")
    };
    let t = format!(
        "✓ 配る版を {} にしました{was}。全員の PC が次に確かめたとき（起動・30 分ごと）に取り込み、開き直したときにそろいます。{back}",
        word(&got["version"])
    );
    with_notes(t, got)
}

pub fn removed(got: &Value, ver: &str) -> (bool, String) {
    with_notes(format!("✓ 版 {ver} を置き場から消しました。もう一度使うときは、GitHub Releases の ZIP から置き直せます。"), got)
}

/// 気を付けること（notes）があれば、下の行に足す。
fn with_notes(t: String, got: &Value) -> (bool, String) {
    let notes = arr(&got["notes"]);
    (notes.is_empty(), notes.iter().fold(t, |t, n| format!("{t}\n{}", word(n))))
}

/// 中身の起きない PC（前の版が残っている PC）の知らせ: 字と訳。
pub fn stopped(fleet: &Value) -> Option<(String, String)> {
    let n = fleet["pythonDown"].as_u64().filter(|n| *n > 0)?;
    let list: Vec<&Value> = arr(&fleet["items"]).iter().filter(|x| x["online"] == true && x["python"]["state"] == "stopped").collect();
    let mut vers: Vec<&str> = vec![];
    for x in &list {
        let v = word(&x["version"]);
        if !vers.contains(&v) {
            vers.push(v);
        }
    }
    let or = |v: &Value, none: &str| if word(v).is_empty() { none.to_string() } else { word(v).to_string() };
    let why = list.iter().map(|x| format!("{}／{}: {}", or(&x["pc"], "-"), or(&x["login"], "-"), or(&x["python"]["why"], "理由不明")));
    Some((format!("⚠ 中身（Python）の起きない PC {n} 台（版 {}）", vers.join("・")), why.collect::<Vec<_>>().join("\n")))
}

// ---- 配布の置き場を変える ----

/// いまの置き場（この PC での見え方。届かないときは、参照先の字の 1 つ目）。
pub fn here(d: &Value) -> &str {
    match word(&d["found"]) {
        "" => word(&d["folder"]).split(';').next().unwrap_or("").trim(),
        f => f,
    }
}

/// いまの版を、新しい置き場へ写せるか（届かない置き場からは写せない）。
pub fn can_copy(d: &Value) -> bool {
    d["reachable"] == true && !word(&d["found"]).is_empty()
}

pub fn kind(pl: &Value) -> Kind {
    match (pl["ok"] == true, word(&pl["mode"])) {
        (false, _) => Kind::No,
        (_, "copy") => Kind::Copy,
        (_, "switch") => Kind::Switch,
        _ => Kind::Empty,
    }
}

pub fn go(pl: &Value) -> &'static str {
    if pl["mode"] == "copy" {
        "写して、この置き場に変える"
    } else {
        "この置き場に切り替える"
    }
}

/// 確かめた結果の字。
pub fn verdict(pl: &Value) -> String {
    match kind(pl) {
        Kind::No => {
            let why = [&pl["problem"], &pl["error"]].into_iter().map(word).find(|t| !t.is_empty());
            format!("✕ {}", why.unwrap_or("変えられません。"))
        }
        Kind::Copy => format!("✓ {}\n写す量 {} ファイル・{}", word(&pl["note"]), pl["files"], mb(&pl["bytes"])),
        _ => format!("✓ {}", word(&pl["note"])),
    }
}

/// 変えた後のフォルダの形。
pub fn tree(d: &Value, (parent, name): (&str, &str), pl: &Value) -> Vec<Root> {
    let (at, was) = pf::split(word(&d["found"]));
    let to = tidy(parent).trim_end_matches(pf::ENDS).to_string();
    let k = kind(pl);
    let why = match k {
        Kind::Copy => "← いまの置き場を写す",
        Kind::Switch => "← 既に置き場（写さずに切り替える）",
        Kind::Empty => "← 空のまま切り替える",
        _ => "使えません",
    };
    let name = if name.trim().is_empty() { "（名前）" } else { name.trim() };
    let old = (!was.is_empty()).then(|| (was, Kind::Old, "いまの置き場・消さずに残す".to_string()));
    pf::roots(at, old, to, (name.to_string(), k, why.to_string()))
}

/// 新しい置き場の中に入る物（版のフォルダと、配る版か。最後は覚えと入口）。
pub fn inside(d: &Value, pl: &Value) -> Vec<(String, bool)> {
    if !matches!(kind(pl), Kind::Copy | Kind::Switch) {
        return vec![];
    }
    let cur = live(d);
    arr(&d["versions"]).iter().map(|v| word(&v["version"])).map(|v| (v.to_string(), v == cur)).collect()
}

/// 写している最中の字と進み。
pub fn moving(p: &Value) -> (String, f32) {
    let total = p["total"].as_f64().unwrap_or(0.);
    let n = |k: &str| p[k].as_u64().unwrap_or(0);
    let secs = p["elapsed"].as_f64().unwrap_or(0.).round();
    let (a, b) = (mb(&p["done"]), mb(&p["total"]));
    let t = format!("写しています… {} / {} ファイル・{a} / {b}（経過 {secs} 秒）", n("files"), n("totalFiles"));
    let at = if total > 0. { (p["done"].as_f64().unwrap_or(0.) / total).min(1.) as f32 } else { 0. };
    (t, at)
}

/// 変えた後の言葉。
pub fn moved(dest: &str, was: &str, copied: bool) -> String {
    let mut t = format!("✓ 配布の置き場を {dest} に変えました。全員の PC が次に確かめたときから、新しい置き場を見ます。\n新しい PC へ渡すアドレスも変わりました（下の「アドレスをコピー」で写し直してください）。");
    if copied {
        t += &format!("\n前の置き場（{was}）は残しています。要らなければ、全員がそろったあとで手で消してください。");
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Value {
        json!({"reachable": true, "found": "\\\\sv\\haifu\\App", "checkedAt": "2026-12-28T09:05:00",
            "distributed": {"version": "3.9.0", "previous": "3.8.0", "setAt": "2026-12-20T10:00:00", "setBy": "sato"},
            "me": {"canRelease": true, "current": "3.8.0"},
            "versions": [{"version": "3.10.0", "bytes": 15_728_640}, {"version": "3.9.0"}, {"version": "3.8.0", "placedPc": "P1", "placedBy": "u", "zip": "a.zip"}]})
    }

    /// 前の版へは「戻す」、新しい版は「配る」。配っている版は消せず、置いている間はどの手も出さない。
    #[test]
    fn an_older_version_is_a_way_back() {
        let d = sample();
        let v = versions(&d, false);
        let acts: Vec<_> = v.iter().map(|x| x.acts.clone()).collect();
        assert_eq!(acts, [vec![Act::Give, Act::Remove], vec![Act::Push], vec![Act::Back, Act::Remove]]);
        assert_eq!((v[0].size.as_str(), v[2].who.as_str(), v[2].zip.as_str(), v[1].when.as_str()), ("15.0 MB", "P1／u", "a.zip", "-"));
        assert_eq!(v[2].tags.iter().map(|t| t.0).collect::<Vec<_>>(), ["前に配った", "この PC"]);
        assert!(versions(&d, true).iter().all(|x| x.acts.is_empty()));
    }

    /// この PC が配る版でないときだけ、3 つ目の段で「開き直すと変わる」と言う。
    #[test]
    fn the_flow_says_what_this_pc_has_to_do() {
        let mut d = sample();
        let f = flow(&d);
        assert_eq!((f[2].1.as_str(), f[2].3), ("この PC は開き直すと 3.8.0 → 3.9.0 になります", Step::Wait));
        assert_eq!(f[1].2, "2026-12-20 10:00 sato・前は 3.8.0");
        d["me"]["current"] = json!("3.9.0");
        assert_eq!(flow(&d)[2].3, Step::Done);
        assert_eq!(next(&d), None);
        d["distributed"] = Value::Null;
        assert_eq!(next(&d), Some(1));
        assert_eq!((flow(&d)[1].1.as_str(), flow(&d)[2].3), ("まだ決めていません", Step::Plain));
    }

    /// 覚えた答えと、たどり直した答えが同じなら、描き直さない（時刻が違うだけでは変わったと見ない）。
    #[test]
    fn a_later_look_at_the_same_place_is_no_change() {
        let a = sample();
        let mut b = a.clone();
        (b["checkedAt"], b["cached"]) = (json!("2026-12-28T10:00:00"), json!(true));
        assert!(alike(&a, &b));
        b["versions"][0]["version"] = json!("3.11.0");
        assert!(!alike(&a, &b));
        assert_eq!(fresh(&a, Fresh::Checking).0, "最新を確かめています（09:05 に読んだ内容を表示中）");
        assert_eq!(fresh(&json!({}), Fresh::New).0, "✓ 確かめた最新");
    }

    /// 進みは、写す量が分かるまで割合を言わない。
    #[test]
    fn progress_is_not_invented() {
        let p = |v: Value| progress("a.zip", 1_048_576., &v);
        assert_eq!(p(json!({})), ("ZIP を送っています", None, "a.zip（1.0 MB）".into()));
        let q = p(json!({"state": "running", "stage": "copy", "done": 524_288, "total": 1_048_576, "elapsed": 2.4}));
        assert_eq!((q.1, q.2.as_str()), (Some(0.5), "a.zip（1.0 MB）・0.5 MB / 1.0 MB・経過 2 秒"));
        assert_eq!(p(json!({"state": "running", "stage": "copy", "total": 0})).1, None);
    }

    /// 変えた後の形: 写す・切り替えるときだけ、置いてある版を中に見せる。
    #[test]
    fn versions_are_drawn_only_where_they_will_be() {
        let d = sample();
        let pl = |m: &str| json!({"ok": true, "mode": m, "note": "n", "files": 3, "bytes": 0});
        assert_eq!(inside(&d, &pl("copy")).iter().filter(|x| x.1).count(), 1);
        assert!(inside(&d, &pl("empty")).is_empty() && inside(&d, &json!({"ok": false})).is_empty());
        let t = tree(&d, ("\\\\sv\\haifu\\", "New"), &pl("empty"));
        assert_eq!((t.len(), t[0].items[1].1), (1, Kind::Empty));
        assert_eq!((go(&pl("copy")), verdict(&pl("copy")).as_str()), ("写して、この置き場に変える", "✓ n\n写す量 3 ファイル・0.0 MB"));
        assert_eq!(here(&json!({"found": null, "folder": "\\\\a\\b; C:\\c"})), "\\\\a\\b");
    }
}

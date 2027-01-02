//! 見出しの右の「アプリ」のメニュー・ショートカットの窓・更新履歴・自分の権限の面の、見せる値
//! （今の画面の app.js の openAppMenu・openShortcut・openChangelog・#meChip）。太くする所は \u{1} で囲む（widgets::rich）。

use super::sources::text;
use serde_json::Value;

/// ショートカットを置く場所 1 つ。
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub path: String,
    pub name: String,
    /// この PC のアプリを指すショートカットがある
    pub ok: bool,
}

/// 道を比べる形に（斜線をそろえ、大文字小文字を見ない）。
fn norm(t: &str) -> String {
    t.replace('/', "\\").to_lowercase()
}

/// link がこの場所の中にあるか。
fn within(link: &str, place: &str) -> bool {
    norm(link).starts_with(&format!("{}\\", norm(place).trim_end_matches('\\')))
}

/// 置く場所ごとの有無。
pub fn places(install: &Value) -> Vec<Place> {
    let list = |k: &str| install["shortcut"][k].as_array().cloned().unwrap_or_default();
    let links: Vec<String> = list("links").iter().map(text).collect();
    let place = |v: &Value| {
        let path = text(v);
        let low = norm(&path);
        let has = |ws: &[&str]| ws.iter().any(|w| low.contains(w));
        let name = if has(&["desktop", "デスクトップ"]) {
            "デスクトップ"
        } else if has(&["programs", "start menu", "スタート", "applications"]) {
            "スタート"
        } else {
            path.split(['\\', '/']).rfind(|p| !p.is_empty()).unwrap_or("")
        };
        Place { name: name.into(), ok: links.iter().any(|l| within(l, &path)), path }
    };
    list("places").iter().map(place).collect()
}

/// この PC のアプリがあるか。
fn installed(i: &Value) -> bool {
    i["installed"] == true
}

/// ショートカットが欠けているか（この PC のアプリがあるのに、置く場所のどれかに無い）。
pub fn missing(install: &Value) -> bool {
    installed(install) && places(install).iter().any(|p| !p.ok)
}

/// 起動のときに、ショートカットを作るか尋ねるか（決めるのは窓）。
pub fn asks(install: Option<&Value>) -> bool {
    install.is_some_and(|i| i["shortcut"]["ask"] == true)
}

/// メニューの項目。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Shortcut,
    Changelog,
    Print,
    Shot,
    Copy,
}

impl Act {
    pub fn id(self) -> &'static str {
        match self {
            Act::Shortcut => "amShortcut",
            Act::Changelog => "amChangelog",
            Act::Print => "amPrint",
            Act::Shot => "amShot",
            Act::Copy => "amCopy",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub act: Act,
    pub name: &'static str,
    /// いまの様子か、何が起きるか
    pub sub: String,
    pub off: bool,
    /// 欠けている（下の字を目立つ色に）
    pub warn: bool,
}

/// 「アプリ」のメニュー。画面を写す 3 つの前に区切りの線を引く。
pub fn menu(install: Option<&Value>, version: &str) -> Vec<Row> {
    let sub = match install {
        None => "デスクトップ版の窓で使えます".into(),
        Some(i) if !installed(i) => "この PC のアプリがまだありません（共有・BOX の exe から一度開くと作れます）".into(),
        Some(i) => {
            let ps: Vec<String> = places(i).iter().map(|p| format!("{} {}", p.name, if p.ok { "✓" } else { "✕" })).collect();
            if ps.is_empty() {
                "作る場所が分かりません".into()
            } else {
                ps.join("・")
            }
        }
    };
    let row = |act, name, sub: String| Row { act, name, sub, off: false, warn: false };
    let short =
        Row {
            off: !install.is_some_and(installed), warn: install.is_some_and(missing), ..row(Act::Shortcut, "ショートカットを作る", sub)
        };
    vec![
        short,
        row(Act::Changelog, "更新履歴", format!("いまの版 {version}")),
        row(Act::Print, "画面を印刷…", "いま見えている画面を用紙 1 枚に（Ctrl＋P）".into()),
        row(Act::Shot, "画面を画像で保存", "ハードコピー（PNG。Ctrl＋Shift＋S）".into()),
        row(Act::Copy, "画面の画像をコピー", "Excel・メール・チャットに貼り付ける".into()),
    ]
}

/// 「アプリ」のボタンの説明。
pub fn tip(dot: bool) -> &'static str {
    if dot {
        "ショートカットが欠けています（押して「ショートカットを作る」）"
    } else {
        "ショートカット・更新履歴"
    }
}

/// 自分の権限の面の下の言葉。
pub const ME_NOTE: &str = "権限は「マスタ管理」の「アクセス権限」で決まります（ログインID・PC名の組）。登録が無ければ一般ユーザーです。自分の区分は自分では変えられません。";

/// 自分の権限（名・値・添え書き）。読めていなければ出さない。
pub fn me(me: Option<&Value>) -> Option<Vec<(&'static str, String, String)>> {
    let m = me?;
    let or = |k: &str, no: &str| Some(text(&m[k])).filter(|t| !t.is_empty()).unwrap_or_else(|| no.into());
    Some(vec![
        ("ログインID", or("loginId", "（取れません）"), String::new()),
        ("PC名", or("pcName", "（取れません）"), format!("（{}）", or("pcNameSource", "-"))),
        ("権限区分", or("role", ""), String::new()),
        ("マスタ編集", or("masterEdit", ""), String::new()),
        ("版", or("version", ""), String::new()),
    ])
}

/// 権限の札の説明。
pub fn me_tip(me: Option<&Value>) -> String {
    let Some(m) = me else { return "ログインID・PC名・権限".into() };
    let or = |k: &str, no: &str| Some(text(&m[k])).filter(|t| !t.is_empty()).unwrap_or_else(|| no.into());
    let (who, pc) = (or("loginId", "（ログインID 不明）"), or("pcName", "（PC名 不明）"));
    format!("{who} ／ {pc}・{}・マスタ編集「{}」", or("role", ""), or("masterEdit", ""))
}

/// 作った後の知らせ。
#[derive(Clone, Debug, PartialEq)]
pub struct Made {
    pub ok: bool,
    pub words: String,
    /// 作った物の道
    pub made: Vec<String>,
    pub bad: Vec<String>,
}

/// 作った物を、場所の名と名前で言う（どの場所か分からなければ道のまま）。
pub fn made_at(link: &str, places: &[Place]) -> String {
    let file = link.rsplit(['\\', '/']).next().unwrap_or(link);
    let name = file.strip_suffix(".lnk").unwrap_or(file);
    places.iter().find(|p| within(link, &p.path)).map_or(link.into(), |p| format!("{}の「{name}」", p.name))
}

/// 作れなかった物の見出し。
pub const NOT_MADE: &str = "作れなかったもの:";

/// 窓の答え（POST /__desktop/shortcut）を、知らせの字に。
pub fn made(got: Result<&Value, &String>) -> Made {
    match got {
        Err(why) => Made { ok: false, words: format!("✕ {why}"), made: vec![], bad: vec![] },
        Ok(d) => {
            let list = |k: &str| d[k].as_array().into_iter().flatten().map(text).collect::<Vec<_>>();
            let (made, bad) = (list("made"), list("problems"));
            let words = format!("ショートカットを作りました:{}", if made.is_empty() { " なし" } else { "" });
            Made { ok: bad.is_empty(), words, made, bad }
        }
    }
}

/// ショートカットの窓の字。
#[derive(Clone, Debug, PartialEq)]
pub struct Short {
    pub title: &'static str,
    pub lead: String,
    pub places: Vec<Place>,
    /// 箇条書き（ボタンの名前を太く）
    pub notes: [&'static str; 3],
    pub dir: String,
    pub go: &'static str,
    /// 作れない訳（空なら作れる）
    pub why: &'static str,
}

/// asked: 起動のときに尋ねた形。
pub fn short(i: &Value, asked: bool) -> Short {
    let (name, places) = (text(&i["name"]), places(i));
    let (any, all) = (places.iter().any(|p| p.ok), !places.is_empty() && places.iter().all(|p| p.ok));
    Short {
        title: if asked { "ショートカットを作りますか" } else { "ショートカット" },
        lead: format!("デスクトップとスタートに「{name}」を作ると、次からはそこから開けます（スタートの検索で「{name}」と打つと出ます）。"),
        notes: [
            "\u{1}この PC の物が開きます\u{1}。共有・BOX につながっていなくても開けます（起動に要る物はもうこの PC へ写してあります）。",
            "新しい版は、これまでどおり自動で入れ替わります（ショートカットはそのまま使えます）。",
            "あとからでも、右上の「アプリ」→「ショートカットを作る」から作れます（消してしまったとき・断ったときも）。",
        ],
        dir: text(&i["appDir"]),
        go: if all {
            "作り直す"
        } else if any {
            "無い所に作る"
        } else {
            "作る"
        },
        why: if installed(i) {
            ""
        } else {
            "この PC のアプリ（app）がまだありません。共有・BOX の exe から一度開いてください"
        },
        places,
    }
}

/// 更新履歴の窓の上の知らせ（ショートカットが 1 つも無いときの入口。字と、開く物の道）。
pub fn no_link(install: Option<&Value>) -> Option<(String, String)> {
    let i = install.filter(|i| installed(i))?;
    if i["shortcut"]["links"].as_array().is_some_and(|l| !l.is_empty()) {
        return None;
    }
    let no = if i["shortcut"]["declined"] == true { "（「今後たずねない」にしてあります）" } else { "" };
    let words = format!("ショートカットがありません{no}。作ると、デスクトップとスタートからこの PC の物を開けます。");
    Some((words, text(&i["appDir"])))
}

/// 更新履歴の 1 版。
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub version: String,
    pub date: String,
    /// いまの版
    pub now: bool,
    pub notes: Vec<String>,
}

pub const NO_LOG: &str = "更新履歴を読めませんでした。少し待ってからもう一度押してください。";

/// 更新履歴（いまの版・版の並び）。読めない形の答えは None。
pub fn entries(d: &Value) -> Option<(String, Vec<Entry>)> {
    let version = text(&d["version"]);
    let one = |e: &Value| {
        let v = text(&e["version"]);
        let notes = e["notes"].as_array().into_iter().flatten().map(text).collect();
        Entry { now: v == version, version: v, date: text(&e["date"]), notes }
    };
    let all = d["entries"].as_array()?.iter().map(one).collect();
    Some((version, all))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// 作った物は、長い道ではなく場所の名で言う（どの場所でもない物だけ道のまま）。
    #[test]
    fn a_made_shortcut_is_told_by_its_place() {
        let i = json!({"shortcut": {"places": ["C:\\Users\\a\\Desktop"]}});
        let ps = places(&i);
        assert_eq!(made_at("c:/users/a/desktop/LotScope.lnk", &ps), "デスクトップの「LotScope」");
        assert_eq!(made_at("D:\\x\\LotScope.lnk", &ps), "D:\\x\\LotScope.lnk");
    }

    fn pc(links: Value, declined: bool) -> Value {
        json!({"installed": true, "name": "LotScope", "appDir": "C:\\app",
            "shortcut": {"places": ["C:\\Users\\u\\Desktop", "C:\\Users\\u\\Start Menu\\Programs\\"], "links": links, "declined": declined}})
    }

    /// 置く場所は、利用者の言葉（デスクトップ・スタート）で言い、知らない場所はフォルダの名で言う
    #[test]
    fn places_are_named_in_the_users_words() {
        let mut i = pc(json!(["c:/users/u/desktop/LotScope.lnk"]), false);
        i["shortcut"]["places"].as_array_mut().unwrap().push(json!("D:\\共用\\道具\\"));
        let got: Vec<_> = places(&i).into_iter().map(|p| (p.name, p.ok)).collect();
        assert_eq!(got, [("デスクトップ".to_string(), true), ("スタート".into(), false), ("道具".into(), false)]);
        assert_eq!(menu(Some(&i), "1")[0].sub, "デスクトップ ✓・スタート ✕・道具 ✕");
    }

    /// 窓の外・この PC にアプリが無いときは、ショートカットを作れず、訳を言う
    #[test]
    fn the_shortcut_row_is_off_without_the_app() {
        let row = |i: Option<&Value>| menu(i, "1").remove(0);
        assert!(row(None).off && row(None).sub.contains("デスクトップ版の窓"));
        let none = json!({"installed": false, "shortcut": {"places": ["C:\\Desktop"]}});
        assert!(row(Some(&none)).off && !row(Some(&none)).warn && row(Some(&none)).sub.contains("まだありません"));
        assert!(!short(&none, false).why.is_empty());
        let some = pc(json!([]), false);
        assert!(!row(Some(&some)).off && row(Some(&some)).warn && short(&some, false).why.is_empty());
    }

    /// 作るボタンの名は、いまの有無で変わる（全部ある: 作り直す・片方: 無い所に作る・無い: 作る）
    #[test]
    fn the_button_says_what_it_will_make() {
        let go = |l: Value| short(&pc(l, false), true).go;
        assert_eq!(go(json!([])), "作る");
        assert_eq!(go(json!(["C:\\Users\\u\\Desktop\\a.lnk"])), "無い所に作る");
        assert_eq!(go(json!(["C:\\Users\\u\\Desktop\\a.lnk", "C:\\Users\\u\\Start Menu\\Programs\\a.lnk"])), "作り直す");
    }

    /// 更新履歴の上の入口は、ショートカットが 1 つも無いときだけ出て、断った人にはそのことも言う
    #[test]
    fn the_changelog_offers_a_shortcut_only_without_any() {
        assert!(no_link(Some(&pc(json!(["x"]), false))).is_none() && no_link(None).is_none());
        assert!(!no_link(Some(&pc(json!([]), false))).unwrap().0.contains("今後たずねない"));
        assert!(no_link(Some(&pc(json!([]), true))).unwrap().0.contains("今後たずねない"));
    }

    /// 一部だけ作れたときは、作れた物と作れなかった訳の両方を、失敗の色で言う
    #[test]
    fn a_half_made_shortcut_is_told_as_a_failure() {
        let m = made(Ok(&json!({"made": ["a.lnk"], "problems": ["スタート: 書けません"]})));
        assert!(!m.ok && m.made == ["a.lnk"] && m.bad.len() == 1);
        assert!(made(Ok(&json!({"made": ["a.lnk"]}))).ok);
        assert_eq!(made(Err(&"止まりました".into())).words, "✕ 止まりました");
    }

    /// 更新履歴は、いまの版に印を付け、並びの無い答えは読めないとする
    #[test]
    fn the_running_version_is_marked() {
        let (v, e) =
            entries(&json!({"version": "2", "entries": [{"version": "3"}, {"version": "2", "date": "d", "notes": ["a"]}]})).unwrap();
        assert_eq!((v.as_str(), e[0].now, e[1].now, e[1].notes.len()), ("2", false, true, 1));
        assert!(entries(&json!({"error": "x"})).is_none());
    }
}

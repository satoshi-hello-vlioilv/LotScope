//! 版と接続の知らせ: 接続の札・見出しの「更新あり」の札・切断の帯・推奨アップデートの帯・更新履歴の窓の上の箱の、見せる値
//! （今の画面の app.js の setConn・paintVersionNotice・paintRecommend・updateText）。材料は心拍（/api/heartbeat）と更新の係
//! （/__desktop/update）の答え。太くする所は \u{1} で囲む（widgets::rich）。

use super::sources::text;
use serde_json::{json, Value};

/// 推奨の帯を畳んだ覚え（{version, until}。この PC だけ）
pub const SNOOZE: &str = "tpa.recommend.later";
const SNOOZE_MS: i64 = 4 * 3600 * 1000;

/// 心拍と更新の係から分かっている事。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Known {
    /// 心拍が言う、ほかの人の版（version）
    pub version: Value,
    /// 切断（管理する人が一時的に止めた）
    pub revoked: Value,
    /// 更新の係の今（読めなければ前のまま）
    pub update: Option<Value>,
    /// 続けて届かなかった心拍の数
    pub fails: u32,
}

impl Known {
    /// 心拍の答え。本文が無くても接続は通っている。
    pub fn beat(&mut self, got: Option<&Value>) {
        let Some(d) = got else {
            self.fails += 1;
            return;
        };
        self.fails = 0;
        self.version = d["version"].clone();
        if let Some(r) = d.get("revoked") {
            self.revoked = r.clone();
        }
    }

    /// 接続できているか（1 回の取りこぼしでは切れたと言わない）。
    pub fn linked(&self) -> bool {
        self.fails < 2
    }

    fn up(&self, k: &str) -> String {
        self.update.as_ref().map(|u| text(&u[k])).unwrap_or_default()
    }

    /// 取り込み済みで、開き直せば使える版。
    fn ready(&self) -> Option<String> {
        (self.up("state") == "ready").then(|| self.up("ready"))
    }

    fn outdated(&self) -> bool {
        self.version["outdated"] == true
    }

    /// 更新の係へ次に尋ねるまでの秒（確かめている・取り込んでいる間は短く）。
    pub fn wait(&self) -> u64 {
        if matches!(self.up("state").as_str(), "checking" | "staging" | "idle") {
            2
        } else {
            60
        }
    }

    /// 配る版に推奨の札が付き、この PC がまだその版でない。
    pub fn recommended(&self) -> Option<Recommend> {
        let d = &self.update.as_ref()?["distributed"];
        let (version, r) = (text(&d["version"]), &d["recommended"]);
        let on = r.is_object() && !version.is_empty() && version != self.up("current");
        on.then(|| Recommend { note: text(&r["note"]), ready: self.ready().as_ref() == Some(&version), version })
    }
}

/// 接続の札の字と説明。
pub fn link(ok: bool) -> (&'static str, &'static str) {
    if ok {
        ("接続 ●", "アプリ（窓）と接続中")
    } else {
        ("未接続 ○", "アプリ（窓）と接続できません。少し待っても戻らなければ、アプリを開き直してください。")
    }
}

/// 推奨アップデート。
#[derive(Clone, Debug, PartialEq)]
pub struct Recommend {
    pub version: String,
    pub note: String,
    /// 取り込み済み（開き直せる）
    pub ready: bool,
}

/// 「あとで」で畳んでいるか（版ごとに 4 時間）。
pub fn snoozed(memo: &Value, version: &str, now: i64) -> bool {
    text(&memo["version"]) == version && memo["until"].as_i64().is_some_and(|t| now < t)
}

pub fn snooze(version: &str, now: i64) -> Value {
    json!({"version": version, "until": now + SNOOZE_MS})
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// 取り込み済み（押すと開き直す）
    Ready,
    /// 推奨（押すと帯か、開き直す）
    Recommend,
    /// 古いだけ（押すと更新のこと）
    Old,
}

/// 見出しの版の横の札。
#[derive(Clone, Debug, PartialEq)]
pub struct Tag {
    pub kind: Kind,
    pub words: String,
    pub tip: String,
}

pub fn tag(k: &Known) -> Option<Tag> {
    if let Some(r) = k.recommended() {
        let note = if r.note.is_empty() { String::new() } else { format!("（{}）", r.note) };
        let tip = format!("推奨アップデート {}{note}。押すと知らせを開きます", r.version);
        return Some(Tag { kind: Kind::Recommend, words: format!("↻ 推奨 {}", r.version), tip });
    }
    if let Some(v) = k.ready() {
        let (words, tip) = if k.up("direction") == "down" {
            (format!("配る版 {v} に戻す"), format!("配る版が {v} に戻されました（取り込み済み）。押すとすぐ {v} で開き直します"))
        } else {
            let tip = format!("新しい版 {v} を取り込みました。押すとすぐ新しい版で開き直します（押すまでは今の版のまま）");
            (format!("更新あり {v}"), tip)
        };
        return Some(Tag { kind: Kind::Ready, words, tip });
    }
    k.outdated().then(|| {
        let (latest, mine) = (text(&k.version["latestVersion"]), text(&k.version["myVersion"]));
        let (words, tip) = if k.version["distributed"] == true {
            (format!("配る版 {latest}"), format!("配る版は {latest}・いまの版は {mine} です。押すと更新のこと"))
        } else {
            ("新しい版あり".into(), format!("ほかの人が新しい版（{latest}）を使っています。いまの版は {mine} です。押すと更新のしかた"))
        };
        Tag { kind: Kind::Old, words, tip }
    })
}

/// 切断の帯の字。
pub fn revoked(r: &Value) -> Option<String> {
    let or = |k: &str, no: &str| Some(text(&r[k])).filter(|t| !t.is_empty()).unwrap_or_else(|| no.into());
    let wrap = |t: String, head: &str, tail: &str| if t.is_empty() { t } else { format!("{head}{t}{tail}") };
    r.is_object().then(|| {
        let (pc, why) = (wrap(or("byPc", ""), "（", "）"), wrap(or("reason", ""), " 理由: ", ""));
        let min = (r["remainingSec"].as_f64().unwrap_or(0.) / 60.).ceil();
        let who = or("by", "管理する人");
        format!("この PC は {who}{pc} により一時的に切断されています（あと約 {min} 分）。そのあいだマスタは読むだけです。{why}")
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tone {
    Ready,
    Warn,
    Info,
}

/// 箱の 1 行。
#[derive(Clone, Debug, PartialEq)]
pub enum Line {
    Say(String),
    /// 場所の名と、その道（道は等幅）
    Path(&'static str, String),
}

/// 更新履歴の窓の上の、版のこと。
#[derive(Clone, Debug, PartialEq)]
pub struct About {
    pub tone: Tone,
    pub lines: Vec<Line>,
    /// 開き直すボタンの字（開き直せなければ None）
    pub go: Option<String>,
}

pub fn about(k: &Known, app: &str) -> Option<About> {
    let say = |t: String| Some(Line::Say(t)).filter(|l| *l != Line::Say(String::new()));
    let of = |tone, lines: Vec<Option<Line>>| Some(About { tone, lines: lines.into_iter().flatten().collect(), go: None });
    let (latest, mine, spread) = (text(&k.version["latestVersion"]), text(&k.version["myVersion"]), k.version["distributed"] == true);
    let old = k.outdated();
    let newer = match (old, spread) {
        (false, _) => String::new(),
        (_, true) => format!("\u{1}配る版は {latest} です（いまの版 {mine}）。\u{1}"),
        _ => format!("\u{1}新しい版（{latest}）を使っている人がいます。\u{1}"),
    };
    let Some(u) = &k.update else {
        let t = format!("{newer}アプリを終了し、新しい版の ZIP を展開したフォルダから開いてください。");
        return old.then(|| of(Tone::Warn, vec![say(t)])).flatten();
    };
    let d = &u["distributed"];
    let dist = if d.is_object() {
        format!("配る版 {}（{} {}）", text(&d["version"]), text(&d["setAt"]), text(&d["setBy"]))
    } else {
        String::new()
    };
    let failed: Vec<String> = u["failed"].as_array().into_iter().flatten().map(text).collect();
    let failed = if failed.is_empty() {
        String::new()
    } else {
        format!("版 {} は起動できなかったため使っていません（前の版で開いています）。", failed.join("・"))
    };
    // 置き場の 2 行: 道・見つけ方と確かめた時
    let place = |mut lines: Vec<Option<Line>>, place: String| {
        if !place.is_empty() {
            let mut tail = String::new();
            if u["adjusted"] == true {
                tail += "（この PC での BOX の見え方に合わせて探しました）";
            }
            let at = k.up("checkedAt");
            if !at.is_empty() {
                tail += &format!("（{at} に確かめた）");
            }
            if !dist.is_empty() {
                tail += &format!("・{dist}");
            }
            lines.extend([Some(Line::Path("更新の置き場: ", place)), say(tail)]);
        }
        lines.push(say(failed.clone()));
        lines
    };
    let at = Some(k.up("found")).filter(|t| !t.is_empty()).unwrap_or_else(|| k.up("source"));
    let detail = k.up("detail");
    match k.up("state").as_str() {
        "ready" => {
            let v = k.up("ready");
            let (head, go) = if k.up("direction") == "down" {
                (format!("\u{1}配る版が {v} に戻されました（取り込み済み）。\u{1}"), format!("{v} で開き直す"))
            } else {
                (format!("\u{1}新しい版 {v} を取り込みました。\u{1}"), "更新して開き直す".into())
            };
            let lines = if k.up("direction") == "down" {
                let next = format!("「{go}」でその版になります。このまま使い続けても、次に開いたときに {v} で開きます。");
                vec![say(head + &next), say(dist.clone()), say(failed.clone())]
            } else {
                let next = "「更新して開き直す」で新しい版になります。このまま使い続けても、次に開いたときに新しい版で開きます。";
                vec![say(head + next), say(failed.clone())]
            };
            of(Tone::Ready, lines).map(|a| About { go: Some(go), ..a })
        }
        "staging" => of(Tone::Info, vec![say(format!("版 {detail} を取り込んでいます…（そのまま使えます）"))]),
        "checking" | "idle" => of(Tone::Info, vec![say("更新の置き場を確かめています…".into())]),
        "error" => {
            let why = Some(k.up("problem")).filter(|t| !t.is_empty()).unwrap_or(detail);
            of(Tone::Warn, place(vec![say(format!("\u{1}更新を取り込めません。\u{1}{why}"))], at))
        }
        "off" => old
            .then(|| {
                let how = "「マスタ管理」→「データ元」の「そのほかの接続」の「更新の置き場」に、配る ZIP を置くフォルダを入れると、各 PC が自動で取り込みます。";
                of(Tone::Warn, vec![say(newer + how)])
            })
            .flatten(),
        _ if old => {
            let how = if spread {
                "開き直すと配る版になります。".into()
            } else {
                format!("置き場にまだありません。「マスタ管理」→「アプリの配布」で、配る ZIP（{app}-{latest}-windows.zip）を置いて配ってください。")
            };
            of(Tone::Warn, place(vec![say(newer + &how)], at))
        }
        _ => (!failed.is_empty()).then(|| of(Tone::Info, vec![say(failed.clone())])).flatten(),
    }
}

/// この PC へ写した版の知らせ。
pub fn notes(k: &Known) -> Vec<String> {
    k.update.as_ref().and_then(|u| u["notes"].as_array()).into_iter().flatten().map(text).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known(version: Value, update: Value) -> Known {
        Known { version, update: Some(update), ..Known::default() }
    }

    /// 1 回の取りこぼしでは「未接続」と言わず、2 回続いたら言い、1 回届けば戻す
    #[test]
    fn one_missed_beat_is_not_a_cut() {
        let mut k = Known::default();
        k.beat(None);
        assert!(k.linked());
        k.beat(None);
        assert!(!k.linked());
        k.beat(Some(&json!({})));
        assert!(k.linked());
    }

    /// 札は 1 つだけ: 推奨 → 取り込み済み → 古い の順に選ぶ
    #[test]
    fn the_tag_says_the_most_useful_one() {
        let old = json!({"outdated": true, "latestVersion": "3", "myVersion": "1", "distributed": true});
        let word = |k: &Known| tag(k).map(|t| (t.kind, t.words));
        assert_eq!(word(&known(old.clone(), json!({"state": "latest"}))), Some((Kind::Old, "配る版 3".into())));
        assert_eq!(word(&known(old.clone(), json!({"state": "ready", "ready": "3"}))), Some((Kind::Ready, "更新あり 3".into())));
        let up = json!({"state": "ready", "ready": "3", "current": "1", "distributed": {"version": "3", "recommended": {"note": "n"}}});
        assert_eq!(word(&known(old, up)), Some((Kind::Recommend, "↻ 推奨 3".into())));
        assert_eq!(tag(&known(Value::Null, json!({"state": "latest"}))), None);
    }

    /// 推奨は、もうその版を使っている PC には出さず、「あとで」は 4 時間だけ・その版だけ
    #[test]
    fn a_recommendation_rests_for_four_hours() {
        let up = |now: &str| json!({"state": "latest", "current": now, "distributed": {"version": "3", "recommended": {}}});
        assert!(known(Value::Null, up("3")).recommended().is_none());
        assert!(!known(Value::Null, up("2")).recommended().unwrap().ready);
        let m = snooze("3", 1000);
        assert!(snoozed(&m, "3", 1000 + SNOOZE_MS - 1) && !snoozed(&m, "3", 1000 + SNOOZE_MS) && !snoozed(&m, "4", 1000));
    }

    /// 取り込めないときは、訳・置き場の道・起動できなかった版を、別の行で言う
    #[test]
    fn a_failed_update_says_why_and_where() {
        let u = json!({"state": "error", "problem": "届きません", "source": "B:\\x", "checkedAt": "12/31", "failed": ["2"]});
        let a = about(&known(Value::Null, u), "LotScope").unwrap();
        assert_eq!((a.tone, a.lines.len(), a.go), (Tone::Warn, 4, None));
        assert_eq!(a.lines[1], Line::Path("更新の置き場: ", "B:\\x".into()));
    }

    /// 戻された版は、その版の名で開き直すと言う
    #[test]
    fn going_back_names_the_version() {
        let u = json!({"state": "ready", "ready": "2", "direction": "down"});
        assert_eq!(about(&known(Value::Null, u), "LotScope").unwrap().go.as_deref(), Some("2 で開き直す"));
        assert!(about(&known(Value::Null, json!({"state": "latest"})), "LotScope").is_none());
    }

    /// 切断の残りは分に切り上げ、理由が無ければ言わない
    #[test]
    fn a_cut_off_tells_who_and_how_long() {
        let t = revoked(&json!({"by": "山", "remainingSec": 61})).unwrap();
        assert!(t.contains("山 により") && t.contains("あと約 2 分") && !t.contains("理由"));
        assert_eq!(revoked(&Value::Null), None);
    }
}

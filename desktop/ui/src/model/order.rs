//! 管理する人からの指示（心拍の答えの order）: 使用の禁止の面に出す字と、配る版への更新の数え方
//! （今の画面の app.js の paintBan・takeUpdateOrder・tickUpdateOrder）。決めるのは中身（desktop/src/orders.rs）で、ここは知らせるだけ。

use super::sources::text;
use serde_json::Value;

/// 知らせてから開き直すまでの、いちばん短い間（読み直した後・取り込めた後）。
const NOTICE_MS: i64 = 60_000;
/// 1 回だけ延ばせる間。「戻る」を選んだ後に、もう一度聞くまでの間も同じ。
const MORE_MS: i64 = 5 * 60_000;

/// 指示した人（PC）。
fn by(o: &Value) -> String {
    let (who, pc) = (text(&o["by"]), text(&o["byPc"]));
    let who = if who.is_empty() { "管理する人".into() } else { who };
    if pc.is_empty() {
        who
    } else {
        format!("{who}（{pc}）")
    }
}

/// 使用の禁止の面の、名と中身の並び（止めた人・日時・理由・対象）。
pub fn ban(b: &Value, me: Option<&Value>) -> Vec<(&'static str, String)> {
    let or = |t: String, no: &str| if t.is_empty() { no.to_string() } else { t };
    let mine = |k: &str| or(me.map(|m| text(&m[k])).unwrap_or_default(), "-");
    let at: String = text(&b["at"]).chars().take(16).collect();
    vec![
        ("止めた人", by(b)),
        ("日時", at.replace('T', " ").replace('-', "/")),
        ("理由", or(text(&b["reason"]), "（書かれていません）")),
        ("対象", format!("{} ／ {}", mine("pcName"), mine("loginId"))),
    ]
}

/// 配る版への更新の指示（残りはこの窓で数える）。
#[derive(Clone, Debug, PartialEq)]
pub struct Update {
    at: String,
    pub version: String,
    /// だれの指示か・理由
    pub why: String,
    /// 開き直す時刻（ミリ秒）
    until: i64,
    /// 延ばした（1 回だけ）
    pub more: bool,
    /// 新しい版を取り込めた
    ready: bool,
    /// 次に開き直しを聞いてよい時刻
    ask: i64,
    /// 次に更新の置き場を確かめさせる時刻
    check: i64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    /// 新しい版を取り込んでいる
    Wait,
    /// 取り込めない
    Error,
    /// 残りの秒を数えている
    Count(i64),
    /// 保存していない変更の答えを待っている
    Ask,
}

/// 1 秒ごとの答え: 今の段・いま開き直しを始めるか・いま置き場を確かめさせるか
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tick {
    pub phase: Phase,
    pub go: bool,
    pub check: bool,
}

impl Update {
    /// 指示を受け取る。同じ指示を前に数えていたら（last）続きから。ただし 1 分は知らせてから。
    pub fn take(o: &Value, last: Option<&Update>, now: i64) -> Option<Update> {
        if !o.is_object() {
            return None;
        }
        let (at, version) = (text(&o["at"]), text(&o["version"]));
        if let Some(l) = last.filter(|l| l.same(o)) {
            return Some(Update { until: l.until.max(now + NOTICE_MS), ask: 0, check: 0, ..l.clone() });
        }
        let reason = text(&o["reason"]);
        let why = if reason.is_empty() { String::new() } else { format!("・理由: {reason}") };
        let grace = o["graceSec"].as_i64().filter(|s| *s > 0).unwrap_or(300) * 1000;
        let why = format!("{} の指示{why}", by(o));
        Some(Update { at, version, why, until: now + grace, more: false, ready: false, ask: 0, check: 0 })
    }

    /// この指示のままか（読み直さずに数え続けてよい）。
    pub fn same(&self, o: &Value) -> bool {
        o.is_object() && self.at == text(&o["at"]) && self.version == text(&o["version"])
    }

    /// 今の段。up: 更新の係の答え・leaving: 開き直している途中か聞いている途中
    pub fn tick(&mut self, up: Option<&Value>, leaving: bool, now: i64) -> Tick {
        let state = up.map(|u| text(&u["state"])).unwrap_or_default();
        let ready = state == "ready" && up.is_some_and(|u| text(&u["ready"]) == self.version);
        if ready && !self.ready {
            (self.ready, self.until) = (true, self.until.max(now + NOTICE_MS));
        }
        let check = !ready && now > self.check;
        if check {
            self.check = now + NOTICE_MS;
        }
        let left = (self.until - now + 999).max(0) / 1000;
        let phase = match (ready, left) {
            (false, _) if state == "error" => Phase::Error,
            (false, _) => Phase::Wait,
            (true, 0) => Phase::Ask,
            (true, n) => Phase::Count(n),
        };
        let go = phase == Phase::Ask && now >= self.ask && !leaving;
        if go {
            self.ask = now + MORE_MS;
        }
        Tick { phase, go, check }
    }

    /// 5 分延ばす（1 回だけ）。
    pub fn extend(&mut self) {
        if !std::mem::replace(&mut self.more, true) {
            self.until += MORE_MS;
        }
    }
}

/// 残りの字（分:秒）。
pub fn clock(left: i64) -> String {
    format!("{}:{:02}", left / 60, left % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn order() -> Value {
        json!({"at": "a", "version": "9", "by": "山", "byPc": "PC1", "reason": "直し", "graceSec": 300})
    }

    fn up() -> Value {
        json!({"state": "ready", "ready": "9"})
    }

    /// 取り込めるまでは開き直さず、取り込めてから少なくとも 1 分は知らせる
    #[test]
    fn a_late_download_still_gets_a_minute() {
        let mut u = Update::take(&order(), None, 0).unwrap();
        assert_eq!(u.tick(Some(&json!({"state": "staging"})), false, 400_000), Tick { phase: Phase::Wait, go: false, check: true });
        assert_eq!(u.tick(Some(&up()), false, 400_000).phase, Phase::Count(60));
        assert!(u.tick(Some(&up()), false, 460_000).go);
    }

    /// 延ばせるのは 1 回だけ
    #[test]
    fn the_time_can_be_extended_once() {
        let mut u = Update::take(&order(), None, 0).unwrap();
        u.extend();
        u.extend();
        assert_eq!(u.tick(Some(&up()), false, 0).phase, Phase::Count(600));
    }

    /// 「戻る」を選んだら、帯を残して 5 分は聞かない。聞いている途中にも聞かない
    #[test]
    fn going_back_is_left_alone_for_five_minutes() {
        let mut u = Update::take(&order(), None, 0).unwrap();
        u.tick(Some(&up()), false, 0);
        assert!(!u.tick(Some(&up()), true, 300_000).go);
        assert!(u.tick(Some(&up()), false, 300_000).go);
        assert!(!u.tick(Some(&up()), false, 599_000).go);
        assert!(u.tick(Some(&up()), false, 600_000).go);
    }

    /// 同じ指示は続きから数え、別の指示は始めから数える
    #[test]
    fn the_same_order_goes_on_counting() {
        let old = Update::take(&order(), None, 0).unwrap();
        let on = |o: &Value, now| Update::take(o, Some(&old), now).unwrap().tick(Some(&up()), false, now).phase;
        assert_eq!(on(&order(), 100_000), Phase::Count(200));
        assert_eq!(on(&order(), 290_000), Phase::Count(60));
        let mut new = order();
        new["at"] = json!("b");
        assert_eq!(on(&new, 290_000), Phase::Count(300));
        assert!(Update::take(&Value::Null, Some(&old), 0).is_none());
    }

    /// 使用の禁止は、だれに頼めばよいかを必ず言う
    #[test]
    fn a_ban_names_who_to_ask() {
        let rows = ban(&json!({"at": "2026-12-31T09:12:33", "by": "山"}), Some(&json!({"pcName": "PC9"})));
        let t: Vec<&str> = rows.iter().map(|r| r.1.as_str()).collect();
        assert_eq!(t, ["山", "2026/12/31 09:12", "（書かれていません）", "PC9 ／ -"]);
        assert_eq!(clock(65), "1:05");
    }
}

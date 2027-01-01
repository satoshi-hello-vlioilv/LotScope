//! LotDsp を読む道の決まり（段 G6-2）: どの道から始め、読めなかったときに次にどうするか、読んでいる間の段階。
//! 道は LotDsp の API（ログインなし）→ 見えない Edge → LotDsp の窓（利用者がログイン）→ 貼り付け の順。
//! 問い合わせも描画もしない（画面は view/lotdsp.rs）。今の画面は static/js/app.js の runSearch・fetchDirect・fetchModal。
use serde_json::{json, Value};

/// 「ログインが要った」を覚える鍵（今の画面と同じ。{v: "win", at: 時刻}）
pub const LS_ROUTE: &str = "tpa.lotdsp.route.v2";
/// 覚えておく長さ（VPN の 1 日のあいだ）
const ROUTE_TTL_MS: f64 = 12. * 3600. * 1000.;
pub const LOGIN_HINT: &str = "🔑 開いた LotDsp の窓で、ID・パスワードを入れてログイン（VPN の画面では「検索」）を押してください。\
     ロット番号は入れてあります。済めば、続きはこのアプリが読みます（ID・パスワードはこのアプリでは扱いません）。";
pub const PASTE_WHY: &str = "LotDsp の画面の写しから取り込みます。";

/// アプリが読む道。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Api,
    Direct,
    Win,
}

type Step = (&'static str, &'static str);
const API: [Step; 2] = [("call", "LotDsp の API に問い合わせ"), ("import", "取り込み・計算")];
const DIRECT: [Step; 6] = [
    ("reach", "LotDsp に届くか"),
    ("open", "見えない Edge を起動"),
    ("load", "LotDsp を開く"),
    ("search", "ロット番号で検索"),
    ("read", "進度情報を読む"),
    ("import", "取り込み・計算"),
];
const WIN: [Step; 7] = [
    ("reach", "LotDsp に届くか"),
    ("open", "LotDsp の窓を開く"),
    ("load", "LotDsp を開く"),
    ("login", "窓でログイン（あなた）"),
    ("search", "ロット番号で検索"),
    ("read", "進度情報を読む"),
    ("import", "取り込み・計算"),
];

impl Way {
    fn steps(self) -> &'static [Step] {
        match self {
            Way::Api => &API,
            Way::Direct => &DIRECT,
            Way::Win => &WIN,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Way::Api => "LotDsp の API（ログインなし）",
            Way::Direct => "このアプリで直接（社内・ログイン不要）",
            Way::Win => "LotDsp の窓（ログインはあなた・続きはこのアプリ）",
        }
    }

    /// 問い合わせ先と本文。
    pub fn ask(self, lot: &str) -> (&'static str, Value) {
        match self {
            Way::Api => ("/api/lots/fetch-lotdsp-api", json!({"lot_no": lot})),
            Way::Direct | Way::Win => ("/api/lots/fetch-lotdsp", json!({"lot_no": lot, "login_window": self == Way::Win})),
        }
    }

    /// 取込の知らせに添える「どの道で読んだか」（API は出どころの名が言うので秒だけ）。
    pub fn via(self, seconds: &Value) -> String {
        let s = format!("{seconds} 秒");
        match self {
            Way::Api => s,
            Way::Direct => format!("このアプリで直接・{s}"),
            Way::Win => format!("LotDsp の窓・{s}"),
        }
    }
}

/// いま使える道（設定と、ログインが要った覚え）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Roads {
    pub api: bool,
    pub direct: bool,
    pub win: bool,
    /// ログインが要ったことを覚えている（最初から窓で読む）
    pub win_first: bool,
}

impl Roads {
    pub fn of(config: &Value, memo: &Value, now_ms: f64) -> Self {
        let api = &config["lotdsp_api"];
        let direct = config["lotdsp_direct"] != false;
        let win = direct && on(&config["lotdsp_login_window"]);
        let kept = memo["v"] == "win" && memo["at"].as_f64().is_some_and(|at| now_ms - at < ROUTE_TTL_MS);
        Self { api: on(&api["ready"]) && on(&api["enabled"]), direct, win, win_first: win && kept }
    }

    /// 「検索」を押して最初に使う道（無ければ貼り付け）。
    pub fn first(self) -> Option<Way> {
        if self.api {
            Some(Way::Api)
        } else {
            self.second()
        }
    }

    /// API の次の道。
    fn second(self) -> Option<Way> {
        match (self.direct, self.win_first) {
            (false, _) => None,
            (_, true) => Some(Way::Win),
            _ => Some(Way::Direct),
        }
    }
}

fn on(v: &Value) -> bool {
    !matches!(v, Value::Null | Value::Bool(false))
}

/// 読めなかったときの次の手。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Next {
    /// 利用者が中止した
    Stop,
    /// 別の道でも同じ答えなので、そのまま言う
    Tell(String),
    /// 別の道で読む（remember: ログインが要ったことを覚える）
    Go { way: Way, remember: bool },
    /// 貼り付けの面を出す（理由）
    Paste(String),
}

/// way で読めなかった答え（error・kind）→ 次の手。
pub fn next(way: Way, roads: Roads, got: &Value, cancelled: bool) -> Next {
    let kind = got["kind"].as_str().unwrap_or("");
    let why = got["error"].as_str().filter(|t| !t.is_empty()).unwrap_or("LotDsp を読めませんでした").to_string();
    if cancelled || kind == "cancelled" {
        return Next::Stop;
    }
    if way == Way::Api {
        return match (kind, roads.second()) {
            ("not_found", _) => Next::Tell(why),
            (_, Some(way)) => Next::Go { way, remember: false },
            (_, None) => Next::Paste(PASTE_WHY.into()),
        };
    }
    match kind {
        "not_found" | "invalid" | "busy" | "parse" | "network" => Next::Tell(why),
        "login" if way == Way::Direct && roads.win => Next::Go { way: Way::Win, remember: true },
        "login" if way == Way::Win => {
            Next::Paste(format!("{why}。{PASTE_WHY_TAIL}（もう一度「検索」を押すと、LotDsp の窓をまた開きます）。"))
        }
        "login" => Next::Paste(format!("LotDsp にログインが要ります（VPN）。このアプリはパスワードを扱わないため、{PASTE_WHY}")),
        _ => Next::Paste(format!("このアプリでは読めませんでした（{why}）。{PASTE_WHY}")),
    }
}

const PASTE_WHY_TAIL: &str = "LotDsp の画面の写しから取り込みます";

/// 段階の印。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Done,
    /// 要らなかったので飛ばした
    Skip,
    Now,
    Wait,
}

/// 読んでいる間の面の中身。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Progress {
    pub lot: String,
    pub way: Way,
    at: usize,
    reused: bool,
    login: bool,
    /// 窓でのログインを待っている
    pub hint: bool,
}

impl Progress {
    pub fn new(lot: &str, way: Way) -> Self {
        Self { lot: lot.into(), way, at: 0, reused: false, login: false, hint: false }
    }

    /// 段階を尋ねた答え（/api/lots/fetch-lotdsp/status）。変わったら true。
    pub fn heard(&mut self, st: &Value) -> bool {
        let Some(stage) = st["stage"].as_str().filter(|_| on(&st["busy"])) else { return false };
        let before = self.clone();
        self.reused = on(&st["reused"]);
        self.hint = stage == "login";
        self.login |= self.hint;
        self.go(stage);
        *self != before
    }

    /// 読めた（取り込みへ）。
    pub fn got(&mut self) {
        self.hint = false;
        self.reused = false;
        self.go("import");
    }

    fn go(&mut self, stage: &str) {
        if let Some(i) = self.way.steps().iter().position(|s| s.0 == stage) {
            self.at = i;
        }
    }

    /// 段階の並び（印と字）。
    pub fn steps(&self) -> Vec<(Mark, &'static str)> {
        let skipped = |key: &str| match key {
            "reach" | "open" => self.reused,
            "login" => !self.login,
            _ => false,
        };
        let mark = |(i, (key, name)): (usize, &Step)| {
            let m = match i.cmp(&self.at) {
                std::cmp::Ordering::Less if skipped(key) => Mark::Skip,
                std::cmp::Ordering::Less => Mark::Done,
                std::cmp::Ordering::Equal => Mark::Now,
                std::cmp::Ordering::Greater => Mark::Wait,
            };
            (m, *name)
        };
        self.way.steps().iter().enumerate().map(mark).collect()
    }
}

/// 貼り付けた字（HTML が無いとき）を、タブ区切りの行だけの表にする。
pub fn tsv_table(text: &str) -> String {
    let esc = |t: &str| t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;");
    let row = |l: &str| format!("<tr>{}</tr>", l.split('\t').map(|c| format!("<td>{}</td>", esc(c))).collect::<String>());
    format!("<table>{}</table>", text.lines().filter(|l| l.contains('\t')).map(row).collect::<String>())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: Roads = Roads { api: true, direct: true, win: true, win_first: false };

    /// 道の順は API → 見えない Edge → 窓 → 貼り付け。ログインが要った覚えは 12 時間だけ効く。
    #[test]
    fn the_first_way_follows_the_settings_and_the_memory() {
        let c = |api: bool| json!({"lotdsp_api": {"ready": api, "enabled": true}, "lotdsp_login_window": true});
        let memo = json!({"v": "win", "at": 1000.});
        assert_eq!(Roads::of(&c(true), &memo, 2000.).first(), Some(Way::Api));
        assert_eq!(Roads::of(&c(false), &memo, 2000.).first(), Some(Way::Win));
        assert_eq!(Roads::of(&c(false), &memo, 1000. + ROUTE_TTL_MS).first(), Some(Way::Direct));
        let off = json!({"lotdsp_direct": false, "lotdsp_login_window": true});
        assert_eq!(Roads::of(&off, &memo, 2000.).first(), None);
    }

    /// 該当なしなど、どの道でも同じ答えは回さずに言う。ログインが要れば窓へ回して覚え、どれも使えなければ貼り付け。
    #[test]
    fn a_failure_goes_to_the_next_way_only_when_it_can_help() {
        let got = |k: &str| json!({"kind": k, "error": "だめ"});
        assert_eq!(next(Way::Api, ALL, &got("not_found"), false), Next::Tell("だめ".into()));
        assert_eq!(next(Way::Api, ALL, &got("not_ready"), false), Next::Go { way: Way::Direct, remember: false });
        assert_eq!(next(Way::Direct, ALL, &got("login"), false), Next::Go { way: Way::Win, remember: true });
        assert_eq!(next(Way::Direct, ALL, &got("busy"), false), Next::Tell("だめ".into()));
        assert_eq!(next(Way::Direct, ALL, &got("login"), true), Next::Stop);
        assert_eq!(
            next(Way::Direct, ALL, &got("edge"), false),
            Next::Paste("このアプリでは読めませんでした（だめ）。LotDsp の画面の写しから取り込みます。".into())
        );
        let none = Roads { api: true, ..Roads::default() };
        assert_eq!(next(Way::Api, none, &got("error"), false), Next::Paste(PASTE_WHY.into()));
    }

    /// 段階は今の所まで済みの印。使い回しの起動と、要らなかったログインは飛ばした印。
    #[test]
    fn steps_show_what_is_done_skipped_and_now() {
        let mut p = Progress::new("L1", Way::Win);
        assert!(!p.heard(&json!({"busy": false, "stage": "read"})), "読んでいなければ動かさない");
        assert!(p.heard(&json!({"busy": true, "stage": "search", "reused": true})));
        let marks: Vec<Mark> = p.steps().iter().map(|s| s.0).collect();
        assert_eq!(marks, [Mark::Skip, Mark::Skip, Mark::Done, Mark::Skip, Mark::Now, Mark::Wait, Mark::Wait]);
        p.heard(&json!({"busy": true, "stage": "login"}));
        assert!(p.hint);
        p.got();
        assert!(!p.hint && p.steps()[3].0 == Mark::Done && p.steps()[6].0 == Mark::Now);
    }

    /// タブ区切りの行だけを表にし、字は逃がす。
    #[test]
    fn pasted_text_becomes_a_table() {
        assert_eq!(tsv_table("見出し\r\na\t<b>\r\n"), "<table><tr><td>a</td><td>&lt;b&gt;</td></tr></table>");
    }
}

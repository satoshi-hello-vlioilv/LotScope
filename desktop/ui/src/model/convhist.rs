//! 変換表の「履歴と戻す」の窓: 戻せる時点の札・戻すと何が変わるか・標準の決め直し・知らせ。
//! 違いは中身の箱が比べた答え（GET …/history/<id>）で、ここは選ぶ・言葉にするだけ。描く所は view/master/pair/hist.rs。

use serde_json::{json, Value};

use super::conv::{arr, word};
use super::convedit::{out_words, short_at};

/// 右の欄: 戻すと何が変わるか・標準を決める前の確かめ。
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Mode {
    #[default]
    Diff,
    /// 今の表を標準にする
    Now,
    /// 同梱のプリセットを標準にする
    Bundled,
}

/// 表の違いの種類（札の色と字）。
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum St {
    Chg,
    Same,
    Back,
    Gone,
}

impl St {
    fn of(v: &Value) -> Self {
        match word(v) {
            "chg" => St::Chg,
            "back" | "add" => St::Back,
            "gone" | "del" => St::Gone,
            _ => St::Same,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            St::Chg => "変わる",
            St::Same => "同じ",
            St::Back => "戻る",
            St::Gone => "消える",
        }
    }
}

/// 時点の種類の札。
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Bundled,
    Standard,
    Auto,
    Hand,
}

impl Kind {
    pub fn of(p: &Value) -> Self {
        match (p["bundled"] == true, p["id"] == "standard", p["auto"] == true) {
            (true, true, _) => Kind::Standard,
            (true, ..) => Kind::Bundled,
            (_, _, true) => Kind::Auto,
            _ => Kind::Hand,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Kind::Bundled => "同梱",
            Kind::Standard => "標準",
            Kind::Auto => "自動",
            Kind::Hand => "手で",
        }
    }

    /// ファイルの無い時点（戻すのは、そこにある表だけ）。
    pub fn fixed(self) -> bool {
        matches!(self, Kind::Bundled | Kind::Standard)
    }
}

/// 戻したのを取り消す先（戻す前の時点と、戻した表。all: 全体）。
#[derive(Clone, PartialEq, Debug)]
pub struct Undo {
    pub id: String,
    pub names: Vec<String>,
    pub all: bool,
}

/// 標準を決める前の確かめの 1 行: 表・今の行の数・今の戻す先・決めた後の戻す先。
#[derive(Clone, PartialEq, Debug)]
pub struct StdRow {
    pub name: String,
    pub now: usize,
    pub std: Option<u64>,
    pub then: Option<u64>,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Hist {
    /// この表を含む時点だけ（None は全部の表）
    pub name: Option<String>,
    pub sel: String,
    pub list: Value,
    pub det: Value,
    /// 行まで開いている表
    pub open: Option<String>,
    /// 戻す表
    pub picks: Vec<String>,
    pub mode: Mode,
    /// 知らせ（良い知らせか・字）
    pub msg: Option<(bool, String)>,
    pub undo: Option<Undo>,
    pub std: Vec<StdRow>,
}

impl Hist {
    /// 固定の時点（同梱・標準）と、戻せる時点（新しい順）。
    pub fn pins(&self) -> impl Iterator<Item = &Value> {
        [&self.list["bundled"], &self.list["standardPoint"]].into_iter().filter(|p| p.is_object())
    }

    pub fn points(&self) -> &[Value] {
        arr(&self.list["points"])
    }

    /// 時点の並びを受け取る。選ぶのは want → 今と違ういちばん新しい時点 → いちばん新しい時点 → 同梱。
    pub fn take_list(&mut self, list: Value, want: &str) {
        self.list = list;
        let id = |p: &Value| word(&p["id"]).to_string();
        let keep = self.pins().chain(self.points()).any(|p| p["id"] == want);
        let first = || self.points().iter().find(|p| p["changed"].as_u64() > Some(0) || p["changed"] == true).or(self.points().first());
        self.sel = if keep { want.into() } else { first().or(self.pins().next()).map_or(String::new(), id) };
    }

    /// 違いを受け取る。変わる表は全部選び、行の変わる最初の表は行まで開く。
    pub fn take_det(&mut self, det: Value) {
        self.det = det;
        self.picks = self.changes().iter().map(|t| word(&t["name"]).to_string()).collect();
        self.open = self.changes().iter().find(|t| !arr(&t["rows"]).is_empty()).map(|t| word(&t["name"]).into());
    }

    pub fn changes(&self) -> Vec<&Value> {
        arr(&self.det["tables"]).iter().filter(|t| t["st"] != "same").collect()
    }

    pub fn same(&self) -> Vec<&str> {
        arr(&self.det["tables"]).iter().filter(|t| t["st"] == "same").map(|t| word(&t["name"])).collect()
    }

    pub fn flip(&mut self, name: &str) {
        let n = self.picks.len();
        self.picks.retain(|p| p != name);
        if self.picks.len() == n {
            self.picks.push(name.into());
        }
    }

    pub fn unfold(&mut self, name: &str) {
        self.open = if self.open.as_deref() == Some(name) { None } else { Some(name.into()) };
    }

    /// 戻すボタンの字。戻す物が無ければ押せない（2 つ目）。
    pub fn go(&self) -> (String, bool) {
        let what = if Kind::of(&self.det["point"]).fixed() { "形" } else { "時点" };
        match &self.name {
            Some(n) => (format!("「{n}」をこの{what}に戻す"), !self.changes().is_empty()),
            None => (format!("選んだ {} 表を戻す", self.picks.len()), !self.picks.is_empty()),
        }
    }

    /// 「全体をこの時点に戻す」の字（全体の時点を、全部の表の窓で見ているときだけ）。
    pub fn go_all(&self) -> Option<String> {
        let p = &self.det["point"];
        (self.name.is_none() && !Kind::of(p).fixed() && p["scope"] == "all")
            .then(|| format!("全体（{} 表と標準）をこの時点に戻す", p["tables"]))
    }

    /// 戻すと何が変わるかの文（前・強める所・後）。
    pub fn say(&self) -> [String; 3] {
        let what = if Kind::of(&self.det["point"]).fixed() { "形" } else { "時点" };
        let (ch, lead) = (self.changes(), format!("この{what}に戻すと: "));
        match &self.name {
            Some(_) => [lead, ch.first().map_or("変わりません".into(), |t| changes(t).join("・")), "（ほかの表は変えません）".into()],
            None if ch.is_empty() => [lead, "今と同じです".into(), format!("（{} 表とも変わりません）", self.same().len())],
            None => [lead, format!("{} 表が変わります", ch.len()), format!("（同じ {} 表は変わりません）", self.same().len())],
        }
    }

    /// 全体を戻すと標準も変わるとき: 今の標準 → 戻る標準。
    pub fn std_move(&self) -> Option<(&str, &str)> {
        let s = &self.det["standard"];
        (self.go_all().is_some() && s.is_object() && s["same"] != true).then(|| (word(&s["now"]), word(&s["then"])))
    }

    /// 戻すときに送る本文と、戻す表（all: 全体）。見た版より後に変わっていれば、中身の箱が断る。
    pub fn restore(&self, all: bool) -> (Value, Undo) {
        let names = self.name.clone().map_or_else(|| self.picks.clone(), |n| vec![n]);
        let mut body = if all { json!({"all": true}) } else { json!({"names": names}) };
        body["revision"] = self.det["revision"].clone();
        (body, Undo { id: String::new(), names, all })
    }

    /// 戻した後の知らせ（to: どの形に戻したか）。
    pub fn restored(what: &Undo, to: &str) -> String {
        let names: String = what.names.iter().map(|n| format!("「{n}」")).collect();
        format!("✓ {}を{to}に戻しました。戻す前の形も時点に残しました", if what.all { "全体".into() } else { names })
    }

    /// いま選んでいる時点の呼び名（知らせで使う）。
    pub fn to(&self) -> String {
        let p = &self.det["point"];
        format!("{}{}", title(p), if Kind::of(p).fixed() { "" } else { " の形" })
    }

    /// 標準を決める前の確かめ。戻す先の行の数は、同梱・標準の時点の違いから読む（標準を決めていなければ同梱と同じ）。
    pub fn take_std(&mut self, items: &[Value], bundled: &Value, standard: Option<&Value>) {
        let (b, s) = (arr(&bundled["tables"]), arr(&standard.unwrap_or(bundled)["tables"]));
        let then = |v: &[Value], n: &str| v.iter().find(|t| t["name"] == n).and_then(|t| t["then"].as_u64());
        let mut names: Vec<&str> = Vec::new();
        for n in b.iter().chain(s).map(|t| word(&t["name"])) {
            if !names.contains(&n) {
                names.push(n);
            }
        }
        let now = |n: &str| items.iter().find(|x| x["name"] == n).map_or(0, |x| arr(&x["rows"]).len());
        let mine = self.mode == Mode::Now;
        let row = |n: &str| {
            let now = now(n);
            StdRow { name: n.into(), now, std: then(s, n), then: if mine { Some(now as u64) } else { then(b, n) } }
        };
        self.std = names.into_iter().map(row).collect();
    }
}

/// 時点の題。
pub fn title(p: &Value) -> String {
    match Kind::of(p) {
        Kind::Bundled => "同梱のプリセット".into(),
        Kind::Standard => "標準（自分で決めた表）".into(),
        _ => short_at(word(&p["at"])),
    }
}

/// 全体か、いくつの表か（固定の時点には付けない）。
pub fn scope(p: &Value) -> Option<String> {
    let n = || format!("{} 表", arr(&p["scope"]).len());
    (!Kind::of(p).fixed()).then(|| if p["scope"] == "all" { "全体".into() } else { n() })
}

/// 何の時点か（なぜ残したか）。
pub fn reason(p: &Value) -> &str {
    match Kind::of(p) {
        Kind::Standard => "各表の「標準に戻す」の戻す先",
        Kind::Bundled => "アプリに入っている元の形",
        _ => word(&p["why"]),
    }
}

/// だれが・どの PC で残したか（固定の時点は空）。
pub fn who(p: &Value) -> String {
    let (login, pc) = (word(&p["by"]["login"]), word(&p["by"]["pc"]));
    let pc = if pc.is_empty() { String::new() } else { format!("（{pc}）") };
    format!("{login}{pc}")
}

/// 何の時点か・だれが残したか（1 行で言う形）。
pub fn why(p: &Value) -> String {
    [reason(p), &who(p)].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ")
}

/// 時点の札の 3 行目: 今との違い（named: 1 つの表だけを見ている）。
pub fn versus(p: &Value, named: bool) -> String {
    match (named && p["diff"].is_object(), p["changed"].as_u64()) {
        (true, _) if p["diff"]["st"] == "same" => "今と同じ".into(),
        (true, _) => changes(&p["diff"]).join("・"),
        (_, Some(n)) if n > 0 => format!("今と違う表 {n}"),
        _ => "今と同じ".into(),
    }
}

/// 表の違いの種類。
pub fn st(t: &Value) -> St {
    St::of(&t["st"])
}

/// 違いの言葉（1 つずつ。途中で折らない）。
pub fn changes(d: &Value) -> Vec<String> {
    match st(d) {
        St::Same => return vec!["変わりません".into()],
        St::Back => return vec![format!("表が戻ります（{} 行）", d["then"])],
        St::Gone => return vec![format!("この時点に無い表なので、消えます（{} 行）", d["now"])],
        St::Chg => {}
    }
    let n = |k: &str, t: &str| d[k].as_u64().filter(|n| *n > 0).map(|n| format!("{n} {t}"));
    let setup = (d["setup"] == true).then(|| "入力・当て方が変わる".to_string());
    let all: Vec<String> = [n("del", "行が消える"), n("add", "行が戻る"), n("chg", "行が変わる"), setup].into_iter().flatten().collect();
    if all.is_empty() {
        vec!["変わりません".into()]
    } else {
        all
    }
}

/// 行の違い: 行の番号・今の出す値・種類・戻すと。
pub fn rows(t: &Value) -> Vec<(u64, String, St, String)> {
    let row = |r: &Value| {
        let kind = St::of(&r["kind"]);
        let now = if kind == St::Back { "（無い）".into() } else { out_words(word(&r["now"])) };
        let then = if kind == St::Gone { "（行が無くなる）".into() } else { out_words(word(&r["then"])) };
        (r["i"].as_u64().unwrap_or(0) + 1, now, kind, then)
    };
    arr(&t["rows"]).iter().map(row).collect()
}

/// 行の数の字（無い表は —）。
pub fn lines(n: Option<u64>) -> String {
    n.map_or("—".into(), |n| format!("{n} 行"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(name: &str, st: &str, rows: Value) -> Value {
        json!({"name": name, "st": st, "now": 3, "then": 2, "setup": false, "del": 1, "add": 0, "chg": 1, "rows": rows})
    }

    fn det() -> Value {
        let rows = json!([{"i": 0, "kind": "chg", "now": "A", "then": ""}, {"i": 2, "kind": "del", "now": "C", "then": null},
            {"i": 3, "kind": "add", "now": null, "then": "D"}]);
        json!({"point": {"id": "p2", "at": "2026-12-01T08:05:00", "scope": "all", "tables": 9}, "revision": 4,
            "tables": [t("戻", "back", json!([])), t("同", "same", json!([])), t("変", "chg", rows)], "standard": {"same": true}})
    }

    /// はじめに選ぶのは、今と違ういちばん新しい時点。読み直した後は、選んでいた時点のまま。
    #[test]
    fn the_newest_different_point_is_chosen() {
        let list = json!({"bundled": {"id": "bundled", "bundled": true}, "standardPoint": null,
            "points": [{"id": "p3", "changed": 0}, {"id": "p2", "changed": 2}]});
        let pick = |list: &Value, want: &str| {
            let mut h = Hist::default();
            h.take_list(list.clone(), want);
            h.sel
        };
        assert_eq!((pick(&list, "").as_str(), pick(&list, "p3").as_str(), pick(&list, "消えた").as_str()), ("p2", "p3", "p2"));
        let same = json!({"bundled": {"id": "bundled", "bundled": true}, "points": [{"id": "p3", "changed": 0}]});
        assert_eq!(pick(&same, ""), "p3");
        assert_eq!(pick(&json!({"bundled": {"id": "bundled", "bundled": true}, "points": []}), ""), "bundled");
    }

    /// 違いを開くと、変わる表だけが選ばれ、行の変わる最初の表が開く。戻すときに送るのは選んだ表と見た版。
    #[test]
    fn only_the_changed_tables_go_back() {
        let mut h = Hist::default();
        h.take_det(det());
        assert_eq!((h.picks.clone(), h.open.as_deref(), h.same()), (vec!["戻".into(), "変".into()], Some("変"), vec!["同"]));
        h.flip("戻");
        let (body, undo) = h.restore(false);
        assert_eq!((body, undo.names), (json!({"names": ["変"], "revision": 4}), vec!["変".to_string()]));
        assert_eq!(h.restore(true).0, json!({"all": true, "revision": 4}));
        assert_eq!((h.go(), h.go_all().as_deref()), (("選んだ 1 表を戻す".into(), true), Some("全体（9 表と標準）をこの時点に戻す")));
        h.flip("変");
        assert!(!h.go().1);
        h.name = Some("変".into());
        assert_eq!((h.restore(false).1.names, h.go_all()), (vec!["変".to_string()], None));
    }

    /// 違いは、消える・戻る・変わる行の数で言う。行ごとには、今の値と戻した値を並べる。
    #[test]
    fn a_difference_reads_as_words() {
        let d = det();
        assert_eq!(changes(&d["tables"][2]), ["1 行が消える", "1 行が変わる"]);
        assert_eq!(changes(&d["tables"][0]), ["表が戻ります（2 行）"]);
        assert_eq!(changes(&json!({"st": "gone", "now": 5})), ["この時点に無い表なので、消えます（5 行）"]);
        let r = rows(&d["tables"][2]);
        assert_eq!(r[0], (1, "A".into(), St::Chg, "（空欄）".into()));
        assert_eq!((r[1].3.as_str(), r[2].1.as_str()), ("（行が無くなる）", "（無い）"));
    }

    /// 時点の札: 手で取ったか・どこまでか・だれが残したか・今と違うか。
    #[test]
    fn a_point_says_when_who_and_how_far() {
        let p = json!({"id": "x", "at": "2026-12-01T08:05:00", "auto": true, "scope": ["A", "B"], "why": "保存", "by": {"login": "u", "pc": "PC1"}, "changed": 2});
        assert_eq!((title(&p).as_str(), Kind::of(&p), scope(&p).as_deref()), ("12/1 08:05", Kind::Auto, Some("2 表")));
        assert_eq!((why(&p).as_str(), versus(&p, false).as_str()), ("保存 · u（PC1）", "今と違う表 2"));
        let one = json!({"diff": {"st": "chg", "add": 1}, "changed": 5});
        assert_eq!((versus(&one, true).as_str(), Kind::of(&one)), ("1 行が戻る", Kind::Hand));
        let std = json!({"id": "standard", "bundled": true, "auto": false});
        assert_eq!((title(&std).as_str(), scope(&std), Kind::of(&std).fixed()), ("標準（自分で決めた表）", None, true));
    }

    /// 標準を決める前の確かめ: 今の表を標準にすると今の行の数に、同梱にすると同梱の行の数になる。
    #[test]
    fn the_standard_shows_where_it_will_lead() {
        let items = [json!({"name": "A", "rows": [1, 2, 3]})];
        let (b, s) =
            (json!({"tables": [{"name": "A", "then": 5}]}), json!({"tables": [{"name": "A", "then": 4}, {"name": "B", "then": 1}]}));
        let mut h = Hist { mode: Mode::Now, ..Hist::default() };
        h.take_std(&items, &b, Some(&s));
        assert_eq!(h.std[0], StdRow { name: "A".into(), now: 3, std: Some(4), then: Some(3) });
        h.mode = Mode::Bundled;
        h.take_std(&items, &b, Some(&s));
        assert_eq!((h.std[0].then, h.std[1].then, h.std.len()), (Some(5), None, 2));
        h.take_std(&items, &b, None);
        assert_eq!((h.std[0].std, h.std.len()), (Some(5), 1));
    }
}

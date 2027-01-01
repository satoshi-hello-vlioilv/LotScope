//! 一覧の元（品質・仕掛・マスタ・足した元）の決まり。同じ一覧の部品を元ごとに使い回すための、口・覚えの範囲・名前・待ちの字の 1 か所
//! （今の画面の lotlist.js の SOURCES・fileSource と、app.js の見出しのグループ）。
//!
//! 覚え（条件・並び・表示列・スライサー…）は「範囲」ごと。品質は表の名前のまま、実績は wl:設備:表、ほかは src:キー:表
//! （名前や場所を変えても離れない）。

use super::equips;
use super::tabs::{hidden, memo};
use serde_json::{json, Value};

/// 品質の一覧の、最後に見た表・ほかの元の、元ごとに最後に見た表
const LOT_TABLE: &str = "tpa.lotlist.table.v1";
const SRC_TABLE: &str = "tpa.src.table.v1";
/// グループで最後に開いた元（マスタだけは前からの覚えもある）
const GROUP: &str = "tpa.grp.v1";
const MASTER: &str = "tpa.mst.v1";
const MST: &str = "マスタ";

/// 一覧の元 1 つ。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Src {
    /// lot か work か src:キー（スライサーの開閉と、組み方の置き場の名にも使う）
    pub id: String,
    /// 問い合わせの口の頭
    pub api: String,
    pub name: String,
    /// 共有のファイルの場所
    pub place: String,
    pub group: String,
    /// マスタ（ロットの一覧ではない）
    pub master: bool,
    /// 設備ごとの作業予定（スケジュール）
    pub sched: bool,
    /// 実績・スケジュールの、いま見ている設備（キーと名前）
    pub equip: (String, String),
}

impl Default for Src {
    /// 品質（データ元の答えを読む前・読めないときも、一覧は開ける）。
    fn default() -> Self {
        let s = |t: &str| t.to_string();
        Self {
            id: s("lot"),
            api: s("/api/lotlist"),
            name: s("品質異常"),
            place: String::new(),
            group: String::new(),
            master: false,
            sched: false,
            equip: Default::default(),
        }
    }
}

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

/// 覚えの範囲 → 列の見せ方・カードの設計の鍵。
pub fn target(scope: &str) -> String {
    if scope.starts_with("src:") {
        scope.to_string()
    } else if let Some(rest) = scope.strip_prefix("wl:") {
        format!("worklog:{rest}")
    } else {
        format!("lotlist:{scope}")
    }
}

/// 覚えの範囲 → 元の id（品質の範囲は表の名前だけ）。
pub fn id_of(scope: &str) -> &str {
    match scope.strip_prefix("src:") {
        Some(rest) => rest.find(':').map_or(scope, |i| &scope[..i + 4]),
        None if scope.starts_with("wl:") => "work",
        None => "lot",
    }
}

impl Src {
    fn of(d: &Value) -> Self {
        let lot = s(d, "key") == "lot";
        let group = if d["listed"] == true { group_of(d) } else { "" };
        Self {
            id: if lot { "lot".into() } else { s(d, "screen").into() },
            api: s(d, "api").into(),
            name: s(d, "name").into(),
            place: s(d, "place").into(),
            group: group.into(),
            master: s(d, "role") == MST,
            sched: s(d, "kind") == "cm3",
            equip: Default::default(),
        }
    }

    /// 設備ごとのファイルを読む元（実績）。
    pub fn is_work(&self) -> bool {
        self.id == "work"
    }

    /// 設備を選んで見る元（実績・スケジュール）。
    pub fn by_equip(&self) -> bool {
        self.is_work() || self.sched
    }

    pub fn is_lot(&self) -> bool {
        self.id == "lot"
    }

    /// この元の画面の鍵（品質の画面は list）。
    pub fn screen(&self) -> &str {
        if self.is_lot() {
            "list"
        } else {
            &self.id
        }
    }

    /// 表の覚えの範囲。
    pub fn scope(&self, table: &str) -> String {
        if self.is_lot() {
            table.to_string()
        } else if self.is_work() {
            format!("wl:{}:{table}", self.equip.0)
        } else {
            format!("{}:{table}", self.id)
        }
    }

    /// 読んでいる間に言う名。
    pub fn noun(&self) -> &str {
        if self.is_lot() {
            "品質データ"
        } else {
            &self.name
        }
    }

    /// Excel のシートの名。
    pub fn title(&self) -> String {
        if self.is_work() {
            format!("{}の作業実績", self.equip.1)
        } else {
            self.name.clone()
        }
    }

    /// 口の、後ろの道（"" は一覧そのもの）。
    pub fn path(&self, rest: &str) -> String {
        format!("{}{rest}", self.api)
    }

    /// 問い合わせの字に、どの設備かを添える（設備を選ぶ元だけ）。
    pub fn asked(&self, q: String) -> String {
        if self.equip.0.is_empty() {
            return q;
        }
        let e = crate::api::q(&[("equip", &self.equip.0)]);
        if q.is_empty() {
            e
        } else {
            format!("{e}&{q}")
        }
    }

    /// いま見ている所の名（設備を選ぶ元は「設備・表」）。
    pub fn at(&self, table: &str) -> String {
        if self.by_equip() {
            format!("{}・{table}", self.equip.1)
        } else {
            table.into()
        }
    }

    pub fn key(&self) -> &str {
        self.id.strip_prefix("src:").unwrap_or(&self.id)
    }

    /// 最後に見た表の覚えの名と、その中の鍵（品質は 1 つだけなので鍵が無い）。
    fn table_memo(&self) -> (&'static str, Option<&str>) {
        match self.id.as_str() {
            "lot" => (LOT_TABLE, None),
            "work" => (equips::TABLES, Some(&self.equip.0)),
            _ => (SRC_TABLE, Some(self.key())),
        }
    }

    /// 最後に見た表（スケジュールの表は、設備で決まる）。
    pub fn table(&self, ui_state: &Value) -> String {
        if self.sched {
            return super::sched::table(&self.equip.0).into();
        }
        let (name, key) = self.table_memo();
        let m = memo(ui_state, name);
        key.map_or(&m, |k| &m[k]).as_str().unwrap_or("").to_string()
    }

    /// 最後に見た表を覚える（覚えの名と、書く値）。
    pub fn keep_table(&self, ui_state: &Value, table: &str) -> (&'static str, Value) {
        let (name, key) = self.table_memo();
        let Some(key) = key else { return (name, table.into()) };
        let mut all = Some(memo(ui_state, name)).filter(Value::is_object).unwrap_or_else(|| json!({}));
        all[key] = table.into();
        (name, all)
    }
}

/// 画面に出してよく、一覧で開ける元（1 ファイルの元・品質・実績・スケジュール）。
fn shown(d: &Value, me: Option<&Value>) -> bool {
    d["listed"] == true && !hidden(me, s(d, "key")) && (matches!(s(d, "key"), "lot" | "work") || s(d, "api").starts_with("/api/src/"))
}

/// 入っているグループ（実績は設備の札を並べるので、グループに入れない）。
fn group_of(d: &Value) -> &str {
    if s(d, "key") == "work" {
        ""
    } else {
        s(d, "group")
    }
}

/// 札 1 枚。
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Chip {
    pub screen: String,
    pub name: String,
    pub tip: String,
    pub on: bool,
    /// ファイルが見つからない（実績の設備）
    pub off: bool,
    /// 更新が止まっている（実績の設備）
    pub stale: bool,
    /// 名の頭の点の色（スケジュールの設備）
    #[serde(skip)]
    pub dot: Option<u32>,
}

/// 見出しの 2 段目。
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub enum Bar {
    /// グループの元の札
    Group(Vec<Chip>),
    /// 実績の設備の札（並べ替えられるか）
    Equips { chips: Vec<Chip>, edit: bool },
    /// スケジュールの設備の札（確かめる間隔の字・予定の元の画面・入っているグループの札）
    Sched { chips: Vec<Chip>, auto: String, url: String, group: Vec<Chip> },
    /// グループに入っていない元（共有のファイルの名と場所・入れられるグループ〈元を書ける人だけ〉）
    One { file: String, place: String, groups: Option<Vec<String>>, rev: u64 },
}

/// データ元の並び（/api/sources の答えと、権限）。
#[derive(Clone, Copy)]
pub struct Sources<'a> {
    pub got: Option<&'a Value>,
    pub me: Option<&'a Value>,
}

impl<'a> Sources<'a> {
    fn items(self) -> impl Iterator<Item = &'a Value> {
        self.got.and_then(|d| d["items"].as_array()).into_iter().flatten()
    }

    fn members(self, group: &str) -> Vec<&'a Value> {
        self.items().filter(|d| shown(d, self.me) && group_of(d) == group).collect()
    }

    pub fn def(self, id: &str) -> Option<&'a Value> {
        let screen = if id == "lot" { "list" } else { id };
        self.items().find(|d| s(d, "screen") == screen)
    }

    /// この元の決まり（答えに無ければ None）。
    pub fn src(self, id: &str) -> Option<Src> {
        self.def(id).map(Src::of)
    }

    /// タブの画面の鍵 → 開く元。グループは最後に開いた元（無くなっていれば先頭）。開けなければ None。
    pub fn open(self, screen: &str, ui_state: &Value) -> Option<Src> {
        // 品質の入ったグループのタブの鍵は list
        let lot = self.def("lot").filter(|d| shown(d, self.me)).map_or("", |d| group_of(d));
        let group = match screen {
            "mst" => MST,
            "list" if lot.is_empty() => return Some(self.src("lot").unwrap_or_default()),
            "list" => lot,
            _ => match screen.strip_prefix("grp:") {
                Some(g) => g,
                None => return self.def(screen).filter(|d| shown(d, self.me)).map(Src::of),
            },
        };
        let all: Vec<&Value> = self.members(group);
        let kept = memo(ui_state, GROUP)[group].as_str().map(str::to_string);
        let want = kept.or_else(|| match group {
            MST => memo(ui_state, MASTER).as_str().map(str::to_string),
            g if g == lot => Some("list".into()),
            _ => None,
        });
        let hit = all.iter().find(|d| Some(s(d, "screen")) == want.as_deref()).or(all.first());
        hit.map(|d| Src::of(d))
    }

    /// 元の画面の鍵 → 見出しのタブの鍵。
    pub fn tab(self, id: &str) -> String {
        let Some(d) = self.def(id).filter(|d| shown(d, self.me)) else { return if id == "lot" { "list".into() } else { id.into() } };
        match group_of(d) {
            "" => s(d, "screen").into(),
            MST => "mst".into(),
            g if self.def("lot").is_some_and(|l| shown(l, self.me) && group_of(l) == g) => "list".into(),
            g => format!("grp:{g}"),
        }
    }

    /// 2 段目（データ元の答えが無い間は None）。
    pub fn bar(self, src: &Src) -> Option<Bar> {
        let d = self.def(&src.id)?;
        // 実績の段は、設備を読んだ一覧が自分で組む
        if src.is_work() {
            return None;
        }
        let place = s(d, "place").to_string();
        let group = group_of(d);
        if !group.is_empty() && shown(d, self.me) {
            let chip = |m: &Value| {
                let at = if s(m, "place").is_empty() { "場所が決まっていません" } else { s(m, "place") };
                Chip {
                    screen: s(m, "screen").into(),
                    name: s(m, "name").into(),
                    tip: format!("{}（{at}）", s(m, "name")),
                    on: s(m, "screen") == src.screen(),
                    off: false,
                    stale: false,
                    dot: None,
                }
            };
            return Some(Bar::Group(self.members(group).into_iter().map(chip).collect()));
        }
        let groups = (self.got?["canEdit"] == true).then(|| {
            let mut out: Vec<String> = Vec::new();
            for g in self.items().map(group_of).filter(|g| !g.is_empty()) {
                if !out.iter().any(|x| x == g) {
                    out.push(g.into());
                }
            }
            out
        });
        let file = place.rsplit(['\\', '/']).next().unwrap_or("").to_string();
        Some(Bar::One { file, place, groups, rev: d["rev"].as_u64().unwrap_or(0) })
    }

    /// 開いた元を、そのグループの覚えに入れる（覚えの名と値。グループに入っていなければ無し）。
    pub fn keep_open(self, src: &Src, ui_state: &Value) -> Vec<(&'static str, Value)> {
        let Some(g) = self.def(&src.id).filter(|d| shown(d, self.me)).map(group_of).filter(|g| !g.is_empty()) else {
            return Vec::new();
        };
        let mut all = Some(memo(ui_state, GROUP)).filter(Value::is_object).unwrap_or_else(|| json!({}));
        all[g] = src.screen().into();
        let mut out = vec![(GROUP, all)];
        if g == MST {
            out.push((MASTER, src.screen().into()));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(key: &str, screen: &str, group: &str, more: Value) -> Value {
        let api = if key == "lot" { "/api/lotlist".to_string() } else { format!("/api/src/{key}") };
        let mut d = json!({"key": key, "screen": screen, "group": group, "api": api, "name": format!("名{key}"), "place": format!("\\\\共有\\{key}.sqlite3"), "listed": true});
        more.as_object().into_iter().flatten().for_each(|(k, v)| d[k] = v.clone());
        d
    }

    fn state(k: &str, v: Value) -> Value {
        json!({"keys": {k: v.to_string()}})
    }

    /// 覚えの範囲と鍵は、品質は前からの名のまま、ほかの元は元の鍵つき（名前の変わった元でも離れない）
    #[test]
    fn scopes_keep_the_sources_apart() {
        let (lot, wip) = (Src::default(), Src::of(&item("wip", "src:wip", "", json!({}))));
        assert_eq!((lot.scope("異常"), wip.scope("仕掛")), ("異常".into(), "src:wip:仕掛".into()));
        assert_eq!((target("異常"), target("src:wip:仕掛")), ("lotlist:異常".into(), "src:wip:仕掛".into()));
        assert_eq!(["異常", "src:wip:仕掛:2", "wl:CR1:表"].map(id_of), ["lot", "src:wip", "work"]);
        assert_eq!((lot.screen(), wip.screen(), wip.path("/slicer")), ("list", "src:wip", "/api/src/wip/slicer".to_string()));
        assert_eq!((lot.asked("a=1".into()), wip.at("仕掛")), ("a=1".into(), "仕掛".into()));
    }

    /// 実績は設備ごとに覚えを分け、問い合わせにどの設備かを添える。グループには入れない
    #[test]
    fn work_is_kept_per_equipment() {
        let def = item("work", "work", "工程", json!({"api": "/api/worklog"}));
        let mut w = Src::of(&def);
        assert_eq!((w.asked("a=1".into()), w.group.as_str()), ("a=1".into(), ""));
        w.equip = ("k1".into(), "CR1".into());
        assert_eq!(
            (w.scope("実績"), target(&w.scope("実績")), w.at("実績")),
            ("wl:k1:実績".into(), "worklog:k1:実績".into(), "CR1・実績".into())
        );
        assert_eq!((w.asked(String::new()), w.asked("a=1".into())), ("equip=k1".into(), "equip=k1&a=1".into()));
        let st = state(equips::TABLES, json!({"k1": "実績", "k2": "別"}));
        assert_eq!((w.table(&st), w.keep_table(&st, "新")), ("実績".into(), (equips::TABLES, json!({"k1": "新", "k2": "別"}))));
        let got = json!({"items": [item("lot", "list", "工程", json!({})), def]});
        let me = json!({});
        let all = Sources { got: Some(&got), me: Some(&me) };
        assert_eq!((all.open("work", &Value::Null).map(|s| s.id), all.tab("work")), (Some("work".into()), "work".into()));
        assert!(matches!(all.bar(&all.src("lot").unwrap()), Some(Bar::Group(c)) if c.len() == 1));
    }

    /// スケジュールも問い合わせにどの設備かを添える。表は設備で決まり、覚えは表ごと（設備では分けない）
    #[test]
    fn schedule_table_follows_the_equipment() {
        let mut s = Src::of(&item("sch", "src:sch", "", json!({"kind": "cm3"})));
        s.equip = ("L-1".into(), "L-1".into());
        assert_eq!((s.table(&Value::Null), s.asked(String::new()), s.at("予定")), ("予定".into(), "equip=L-1".into(), "L-1・予定".into()));
        assert_eq!((s.scope("予定"), s.by_equip(), s.is_work()), ("src:sch:予定".into(), true, false));
        s.equip.0 = super::super::sched::HOT.into();
        assert_eq!(s.table(&Value::Null), "HOT");
    }

    /// 最後に見た表は元ごとに覚え、ほかの元の覚えを消さない
    #[test]
    fn last_table_is_kept_per_source() {
        let wip = Src::of(&item("wip", "src:wip", "", json!({})));
        let st = state(SRC_TABLE, json!({"m1": "表A", "wip": "古い"}));
        assert_eq!(wip.table(&st), "古い");
        assert_eq!(wip.keep_table(&st, "新しい"), (SRC_TABLE, json!({"m1": "表A", "wip": "新しい"})));
        assert_eq!(Src::default().table(&state(LOT_TABLE, json!("異常"))), "異常");
        assert_eq!(Src::default().keep_table(&Value::Null, "異常"), (LOT_TABLE, json!("異常")));
    }

    /// グループのタブは最後に開いた元を開き、無くなっていれば先頭。品質の入ったグループの鍵は list
    #[test]
    fn group_tabs_open_the_last_source() {
        let got = json!({"items": [item("lot", "list", "工程", json!({})), item("wip", "src:wip", "工程", json!({})),
            item("sch", "src:sch", "", json!({"kind": "cm3"})), item("m1", "src:m1", "マスタ", json!({"role": "マスタ"})),
            item("m2", "src:m2", "マスタ", json!({"role": "マスタ"})), item("x", "src:x", "", json!({"listed": false}))]});
        let me = json!({"hiddenTabs": []});
        let all = Sources { got: Some(&got), me: Some(&me) };
        let id = |sc: &str, st: &Value| all.open(sc, st).map(|s| s.id);
        assert_eq!(id("list", &Value::Null), Some("lot".into()));
        assert_eq!(id("list", &state(GROUP, json!({"工程": "src:wip"}))), Some("src:wip".into()));
        assert_eq!(id("mst", &Value::Null), Some("src:m1".into()));
        assert_eq!(id("mst", &state(MASTER, json!("src:m2"))), Some("src:m2".into()));
        assert_eq!(id("mst", &state(GROUP, json!({"マスタ": "src:gone"}))), Some("src:m1".into()));
        assert_eq!((id("src:sch", &Value::Null), id("src:x", &Value::Null)), (Some("src:sch".into()), None));
        assert_eq!(
            (all.tab("lot"), all.tab("src:wip"), all.tab("src:m1"), all.tab("src:sch")),
            ("list".into(), "list".into(), "mst".into(), "src:sch".into())
        );
        let m2 = all.src("src:m2").unwrap();
        assert!(m2.master && !all.src("lot").unwrap().master);
        assert_eq!(
            all.keep_open(&m2, &state(GROUP, json!({"工程": "list"}))),
            vec![(GROUP, json!({"工程": "list", "マスタ": "src:m2"})), (MASTER, json!("src:m2"))]
        );
        // 見られない元は、札にも出さず開かない
        let deny = json!({"hiddenTabs": ["m1"]});
        assert_eq!(Sources { got: Some(&got), me: Some(&deny) }.open("mst", &Value::Null).map(|s| s.id), Some("src:m2".into()));
    }

    /// 2 段目: グループの元は札で並べ、入っていない元は共有のファイルと、入れられるグループ（書ける人だけ）を言う
    #[test]
    fn second_row_says_where_the_source_belongs() {
        let mut got = json!({"canEdit": true, "items": [item("lot", "list", "工程", json!({})), item("sch", "src:sch", "工程", json!({"kind": "cm3"})),
            item("wip", "src:wip", "", json!({"rev": 3})), item("m1", "src:m1", "マスタ", json!({"place": ""}))]});
        let me = json!({});
        let bar = |got: &Value, id: &str| {
            let all = Sources { got: Some(got), me: Some(&me) };
            all.bar(&all.src(id).unwrap()).unwrap()
        };
        let Bar::Group(chips) = bar(&got, "lot") else { panic!("札で並ぶはず") };
        let seen: Vec<_> = chips.iter().map(|c| (c.screen.as_str(), c.on, c.off)).collect();
        assert_eq!(seen, [("list", true, false), ("src:sch", false, false)]);
        assert_eq!(chips[0].tip, "名lot（\\\\共有\\lot.sqlite3）");
        let one = |groups| Bar::One { file: "wip.sqlite3".into(), place: "\\\\共有\\wip.sqlite3".into(), groups, rev: 3 };
        assert_eq!(bar(&got, "src:wip"), one(Some(vec!["工程".into(), "マスタ".into()])));
        got["canEdit"] = json!(false);
        assert_eq!(bar(&got, "src:wip"), one(None));
        let Bar::Group(chips) = bar(&got, "src:m1") else { panic!("札で並ぶはず") };
        assert_eq!(chips[0].tip, "名m1（場所が決まっていません）");
        assert_eq!(Sources { got: None, me: None }.bar(&Src::default()), None);
    }
}

//! 見出し帯の中身（今の画面の app.js の loadSources・applyTabs・tabHidden・paintLotdspRoute・loadMe と同じ決まり）。
//!
//! 入力は問い合わせの答え（/api/sources・/api/access/me・/api/ui-state・/api/config）だけ。画面の作り（GPUI）を知らない純粋な関数。

use super::menu::{Item, Menu, Row};
use serde_json::{json, Map, Value};

/// この PC の覚え（{order: 画面の鍵の並び, names: 画面の鍵 → 付け替えた名前}）
pub const KEY: &str = "tpa.tabs.v1";
/// 名前の長さの上限（字）
pub const NAME_MAX: usize = 24;

/// タブの絵（今の画面と同じ種類。is-tight・狭い窓では出さない）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub enum Icon {
    #[default]
    Dash,
    List,
    Calc,
    Work,
    /// データ元（書類）
    Src,
    /// 予定（暦。データ元の種類 cm3）
    Sch,
    Mst,
    /// まとまり（フォルダ）
    Grp,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
pub struct Tab {
    /// 画面の鍵（dash・list・calc・work・src:…・grp:…・mst）
    pub screen: String,
    pub name: String,
    /// 利用者が名前を付け替えた（字を切る）
    pub renamed: bool,
    pub icon: Icon,
    /// 元の名前
    #[serde(skip)]
    pub def: String,
    /// Alt と一緒に押すと開く数字（並びを変えても画面ごとに同じ。無ければ空）
    #[serde(skip)]
    pub alt: String,
    /// 指を置いたときの説明
    #[serde(skip)]
    pub tip: String,
}

impl Tab {
    fn new(screen: &str, name: &str, icon: Icon, alt: String, tip: String) -> Self {
        let tip = if alt.is_empty() { tip } else { format!("{tip}（Alt+{alt}）") };
        Self { screen: screen.into(), name: name.into(), renamed: false, icon, def: name.into(), alt, tip }
    }
}

/// 決まったタブと、権限で出す・出さないを決める鍵（FIXED_TAB_KEY）。
const FIXED: [(&str, &str, Icon); 4] =
    [("dash", "dash", Icon::Dash), ("list", "lot", Icon::List), ("calc", "calc", Icon::Calc), ("work", "work", Icon::Work)];
const MST: &str = "マスタ";

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

/// 出さないタブか（tabHidden）。権限の答え（me）をまだ読めていない・読めなかったときは、決まりのあるタブを全部出さない（fail-closed）。
pub fn hidden(me: Option<&Value>, key: &str) -> bool {
    match me {
        None => true,
        Some(me) => me["hiddenTabs"].as_array().is_some_and(|a| a.iter().any(|x| x.as_str() == Some(key))),
    }
}

/// タブの並びと名前（loadSources・applyTabs）。items は /api/sources の items（答えの順のまま）、me は /api/access/me（読めなければ None）、
/// memo は覚え tpa.tabs.v1（{order, names}。/api/ui-state の keys の字を JSON に読んだ物。無ければ Null）。
pub fn build(items: &[Value], me: Option<&Value>, memo: &Value) -> Vec<Tab> {
    let listed = |d: &Value| d["listed"].as_bool().unwrap_or(false) && !hidden(me, s(d, "key"));
    let groupable = |d: &Value| listed(d) && (s(d, "api").starts_with("/api/src/") || s(d, "key") == "lot");
    let group_screen = |g: &str| if g == MST { "mst".to_string() } else { format!("grp:{g}") };
    let by_key = |k: &str| items.iter().find(|d| s(d, "key") == k);
    // 品質の入ったまとまり（#tabList が兼ねる）
    let lg =
        items.iter().find(|d| s(d, "screen") == "list" && !s(d, "group").is_empty() && groupable(d)).map(|d| s(d, "group")).unwrap_or("");
    let named = |list: &[&Value]| list.iter().map(|d| s(d, "name")).collect::<Vec<_>>().join("・");
    let members = |g: &str| items.iter().filter(|d| groupable(d) && s(d, "group") == g).collect::<Vec<_>>();
    let switch = |g: &str| format!("{g}（{}）。中の札で切り替えます", named(&members(g)));
    let mut tabs: Vec<(Tab, bool)> = FIXED
        .iter()
        .enumerate()
        .map(|(i, &(screen, key, icon))| {
            let name = match screen {
                "dash" => by_key("dash").map(|d| s(d, "name")).filter(|n| !n.is_empty()).unwrap_or("ダッシュボード"),
                "list" if !lg.is_empty() => lg,
                "list" => by_key("lot").map(|d| s(d, "name")).unwrap_or("品質"),
                "calc" => by_key("calc").map(|d| s(d, "name")).filter(|n| !n.is_empty()).unwrap_or("転写・ピッチ計算"),
                _ => by_key("work").map(|d| s(d, "name")).unwrap_or("実績"),
            };
            let tip = match screen {
                "dash" => "仕掛・実績・品質データを、パネルのグラフや表で一度に見る".into(),
                "list" if !lg.is_empty() => switch(lg),
                "list" => "品質データの異常ロットを絞り込み、ロット番号を押して計算へ".into(),
                "calc" => "転写・ピッチ計算。検索欄でロット番号を直接問い合わせることもできます".into(),
                _ => "設備ごとの作業実績を、品質と同じ絞り込み・表示列で見ます".into(),
            };
            (Tab::new(screen, name, icon, i.to_string(), tip), hidden(me, key))
        })
        .collect();
    // 決まったタブの後は、データ元 → まとまり → マスタの順に 4〜9
    let mut alts = (4..=9).map(|n| n.to_string());
    let mut alt = || alts.next().unwrap_or_default();
    // データ元のタブ（まとまりに入らない物）
    for d in items.iter().filter(|d| listed(d) && s(d, "api").starts_with("/api/src/") && s(d, "group").is_empty()) {
        let (icon, tip) = if s(d, "kind") == "cm3" {
            (Icon::Sch, "予定の元の設備ごとの作業予定を、仕掛と突き合わせて見ます".into())
        } else {
            let place = Some(s(d, "place")).filter(|p| !p.is_empty()).unwrap_or("場所が決まっていません");
            (Icon::Src, format!("{}（{place}）を、品質と同じ絞り込み・表示列で見ます", s(d, "name")))
        };
        tabs.push((Tab::new(s(d, "screen"), s(d, "name"), icon, alt(), tip), false));
    }
    // まとまりのタブ（品質の入ったまとまりは #tabList が兼ねる・マスタは別）
    let mut groups: Vec<&str> = Vec::new();
    for d in items.iter().filter(|d| groupable(d)) {
        let g = s(d, "group");
        if !g.is_empty() && g != MST && g != lg && !groups.contains(&g) {
            groups.push(g);
        }
    }
    for g in groups {
        tabs.push((Tab::new(&format!("grp:{g}"), g, Icon::Grp, alt(), switch(g)), false));
    }
    let masters = members(MST);
    let tip = if masters.is_empty() {
        "マスタ（製造条件・設備など）。マスタ管理の「データ元」で足すと並びます".into()
    } else {
        format!("マスタ（{}）を、品質と同じ絞り込み・表示列で見ます", named(&masters))
    };
    tabs.push((Tab::new("mst", MST, Icon::Mst, alt(), tip), false));
    // 並び: 覚えの順 → 決まりの順（base）
    let mut base: Vec<String> = FIXED.iter().map(|f| f.0.to_string()).collect();
    for d in items {
        let sc = if !s(d, "group").is_empty() && groupable(d) { group_screen(s(d, "group")) } else { s(d, "screen").to_string() };
        if !base.contains(&sc) {
            base.push(sc);
        }
    }
    if !base.iter().any(|b| b == "mst") {
        base.push("mst".into());
    }
    let prefs = Prefs::read(memo);
    let rank = |sc: &str| match prefs.order.iter().position(|o| o == sc) {
        Some(i) => i,
        None => 1000 + base.iter().position(|b| b == sc).unwrap_or(999),
    };
    let mut out: Vec<Tab> = tabs.into_iter().filter(|(_, denied)| !denied).map(|(t, _)| t).collect();
    out.sort_by_key(|t| rank(&t.screen)); // 安定（同じ順位は元の並び）
    for t in &mut out {
        if let Some(n) = prefs.names.get(&t.screen).and_then(Value::as_str).filter(|n| !n.is_empty()) {
            t.renamed = n != t.def;
            t.name = n.into();
        }
    }
    out
}

/// この PC の、タブの並びと名前。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Prefs {
    pub order: Vec<String>,
    pub names: Map<String, Value>,
}

impl Prefs {
    pub fn read(memo: &Value) -> Self {
        let order = memo["order"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect());
        Self { order: order.unwrap_or_default(), names: memo["names"].as_object().cloned().unwrap_or_default() }
    }

    /// 覚える物（何も変えていなければ空）。
    pub fn value(&self) -> Value {
        let mut out = json!({});
        if !self.order.is_empty() {
            out["order"] = json!(self.order);
        }
        if !self.names.is_empty() {
            out["names"] = json!(self.names);
        }
        out
    }

    /// 並びも名前も元のままか。
    pub fn plain(&self) -> bool {
        self.order.is_empty() && self.names.is_empty()
    }

    /// 名前を付け替える（空か元の名前なら、付け替えをやめる）。
    pub fn name(&mut self, t: &Tab, name: &str) {
        let n: String = name.trim().chars().take(NAME_MAX).collect();
        if n.is_empty() || n == t.def {
            self.names.remove(&t.screen);
        } else {
            self.names.insert(t.screen.clone(), n.into());
        }
    }

    /// from 番目のタブを、並びの to 番目へ。動かせなければ false。
    pub fn put(&mut self, tabs: &[Tab], from: usize, to: usize) -> bool {
        if from == to || from >= tabs.len() || to >= tabs.len() {
            return false;
        }
        let mut keys: Vec<String> = tabs.iter().map(|t| t.screen.clone()).collect();
        let k = keys.remove(from);
        keys.insert(to, k);
        self.order = keys;
        true
    }
}

/// メニューでする事。
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Rename(String),
    /// 元の名前に戻す
    Back(String),
    Left(String),
    Right(String),
    /// 並びと名前を元に戻す
    Reset,
    Go(String),
}

/// タブの右クリックのメニュー。
pub fn menu(tabs: &[Tab], screen: &str, prefs: &Prefs, at: (f32, f32)) -> Option<Menu<Act>> {
    let i = tabs.iter().position(|t| t.screen == screen)?;
    let (t, me) = (&tabs[i], || screen.to_string());
    let own = prefs.names.contains_key(screen);
    let (first, last) = (i == 0, i + 1 == tabs.len());
    let when = |on: bool, t: &'static str| if on { t } else { "" };
    let back = if own { format!("「{}」に戻します", t.def) } else { "名前は変えていません".into() };
    let rows = vec![
        Row::Item(Item::new("✎", "名前を変える…", Act::Rename(me())).key("F2")),
        Row::Item(Item::new("↺", "元の名前に戻す", Act::Back(me())).off(!own).why(&back)),
        Row::Sep,
        Row::Item(Item::new("←", "左へ移す", Act::Left(me())).key("Ctrl+⇧+←").off(first).why(when(first, "いちばん左です"))),
        Row::Item(Item::new("→", "右へ移す", Act::Right(me())).key("Ctrl+⇧+→").off(last).why(when(last, "いちばん右です"))),
        Row::Sep,
        Row::Item(
            Item::new("⟲", "タブの並びと名前を元に戻す", Act::Reset)
                .off(prefs.plain())
                .why(when(prefs.plain(), "並びも名前も元のままです")),
        ),
    ];
    Some(Menu { head: format!("タブ「{}」", t.name), panel: String::new(), rows, x: at.0, y: at.1, more: false })
}

/// 「ほか N ▾」のメニュー（帯に入りきらないタブ）。
pub fn rest(tabs: &[Tab], away: &[String], at: (f32, f32)) -> Menu<Act> {
    let of = |t: &Tab| {
        let key = if t.alt.is_empty() { String::new() } else { format!("Alt+{}", t.alt) };
        Row::Item(Item::new("", t.name.clone(), Act::Go(t.screen.clone())).key(&key))
    };
    let rows = tabs.iter().filter(|t| away.contains(&t.screen)).map(of).collect();
    Menu { head: "ほかのタブ".into(), panel: String::new(), rows, x: at.0, y: at.1, more: false }
}

/// ← → で移る先（端まで行ったら反対の端へ）。
pub fn beside<'a>(tabs: &'a [Tab], at: &str, right: bool) -> Option<&'a str> {
    let n = tabs.len();
    let i = tabs.iter().position(|t| t.screen == at)?;
    Some(&tabs[(i + if right { 1 } else { n - 1 }) % n].screen)
}

/// 覚えの字（/api/ui-state の keys[name]。字の JSON）を読む。無い・読めなければ Null。
pub fn memo(ui_state: &Value, name: &str) -> Value {
    ui_state["keys"][name].as_str().and_then(|t| serde_json::from_str(t).ok()).unwrap_or(Value::Null)
}

/// データ元の札の字（paintLotdspRoute）: 「LotDsp（直接）」など。win_first は「窓でログインする道を先に使う」覚え（12 時間）。
/// → (札の字〈「データ元: 」の後〉, 貼り付けだけ〈アンバーの地〉)
pub fn route(config: Option<&Value>, win_first: bool) -> (String, bool) {
    let direct = config.is_none_or(|c| c["lotdsp_direct"].as_bool() != Some(false));
    let api = config.map(|c| &c["lotdsp_api"]);
    let ready = api.is_some_and(|a| a["ready"].as_bool() == Some(true) && a["enabled"].as_bool() == Some(true));
    let win = direct && config.is_some_and(|c| c["lotdsp_login_window"].as_bool() == Some(true)) && win_first;
    let how = if ready {
        "API・ログインなし"
    } else if win {
        "窓・ログインは利用者"
    } else if direct {
        "直接"
    } else {
        "貼り付け"
    };
    (format!("LotDsp（{how}）"), !direct)
}

/// 自分の札の区分（roleKey）: 枠の色を決める。
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum Role {
    Dev,
    Maint,
    Op,
    User,
}

pub fn role(name: &str) -> Role {
    match name {
        "開発者" => Role::Dev,
        "メンテナンス者" => Role::Maint,
        "設備作業者" => Role::Op,
        _ => Role::User,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn item(key: &str, name: &str, screen: &str, group: &str, api: &str, kind: &str) -> Value {
        json!({"key": key, "name": name, "screen": screen, "group": group, "api": api, "kind": kind, "listed": true})
    }

    /// 場面の /api/sources（ui_window_scene.py の登録）と同じ並び。
    fn scene_items() -> Vec<Value> {
        vec![
            item("lot", "品質データ", "list", "品質", "/api/lotlist", "file"),
            item("work", "実績", "work", "", "/api/worklog", "folder"),
            item("wip", "仕掛", "src:wip", "", "/api/src/wip", "file"),
            item("sf", "製造条件マスタ", "src:sf", "マスタ", "/api/src/sf", "file"),
            item("se", "設備マスタ", "src:se", "マスタ", "/api/src/se", "file"),
            item("sch", "スケジュール", "src:sch", "", "/api/src/sch", "cm3"),
        ]
    }

    fn names(t: &[Tab]) -> Vec<&str> {
        t.iter().map(|t| t.name.as_str()).collect()
    }

    #[test]
    fn scene_tabs_match_the_web() {
        let me = json!({"hiddenTabs": []});
        let t = build(&scene_items(), Some(&me), &Value::Null);
        assert_eq!(names(&t), ["ダッシュボード", "品質", "転写・ピッチ計算", "実績", "仕掛", "マスタ", "スケジュール"]);
        assert_eq!(t.iter().map(|t| t.icon).collect::<Vec<_>>()[4..], [Icon::Src, Icon::Mst, Icon::Sch]);
    }

    /// 権限を読めていない間は、決まりのあるタブ（と権限で隠れるデータ元）を出さない。マスタはいつも出す。
    #[test]
    fn unknown_access_hides_fixed_tabs() {
        let t = build(&scene_items(), None, &Value::Null);
        assert_eq!(names(&t), ["マスタ"]);
        let me = json!({"hiddenTabs": ["calc", "wip"]});
        let t = build(&scene_items(), Some(&me), &Value::Null);
        assert_eq!(names(&t), ["ダッシュボード", "品質", "実績", "マスタ", "スケジュール"]);
    }

    /// 覚えの順・名前が勝ち、覚えに無いタブは後ろに決まりの順で並ぶ。
    #[test]
    fn memo_order_and_names() {
        let me = json!({"hiddenTabs": []});
        let memo = json!({"order": ["src:sch", "dash"], "names": {"dash": "全体"}});
        let t = build(&scene_items(), Some(&me), &memo);
        assert_eq!(names(&t), ["スケジュール", "全体", "品質", "転写・ピッチ計算", "実績", "仕掛", "マスタ"]);
        assert!(t[1].renamed && !t[0].renamed);
    }

    /// 品質がまとまりに入っていなければ品質データの名前、ほかのまとまりは 1 つのタブ。
    #[test]
    fn groups() {
        let me = json!({"hiddenTabs": []});
        let mut items = scene_items();
        items[0]["group"] = json!("");
        items[2]["group"] = json!("工程");
        items[5]["group"] = json!("工程");
        let t = build(&items, Some(&me), &Value::Null);
        assert_eq!(names(&t), ["ダッシュボード", "品質データ", "転写・ピッチ計算", "実績", "工程", "マスタ"]);
        assert_eq!(t[4].screen, "grp:工程");
    }

    fn scene() -> Vec<Tab> {
        build(&scene_items(), Some(&json!({"hiddenTabs": []})), &Value::Null)
    }

    /// Alt の数字は画面ごとに同じ: 決まったタブが 0〜3、その後はデータ元 → まとまり → マスタの順（並びを変えても、名前を変えても替わらない）。
    #[test]
    fn alt_digits_stay_with_the_screen() {
        let memo = json!({"order": ["mst", "src:sch"], "names": {"mst": "台帳"}});
        let t = build(&scene_items(), Some(&json!({"hiddenTabs": ["work"]})), &memo);
        let got: Vec<_> = t.iter().map(|t| (t.screen.as_str(), t.alt.as_str())).collect();
        assert_eq!(got, [("mst", "6"), ("src:sch", "5"), ("dash", "0"), ("list", "1"), ("calc", "2"), ("src:wip", "4")]);
        assert!(t[0].tip.ends_with("（Alt+6）") && t[0].def == "マスタ", "{}", t[0].tip);
    }

    /// 名前: 空か元の名前なら付け替えをやめる・前後の空きは落とす・長さは 24 字まで。何も変えていなければ、覚えも空になる。
    #[test]
    fn names_fall_back_to_the_first_one() {
        let t = &scene()[0];
        let mut p = Prefs::default();
        p.name(t, &format!("  {}", "あ".repeat(30)));
        assert_eq!(p.names["dash"].as_str().unwrap().chars().count(), NAME_MAX);
        p.name(t, " ダッシュボード ");
        assert!(p.plain());
        p.name(t, "全体");
        p.name(t, "  ");
        assert_eq!(p.value(), json!({}));
    }

    /// 並べ替えは、動かした後の全部のタブの並びを覚える。端を越える所・同じ所へは動かさない。
    #[test]
    fn moving_remembers_the_whole_order() {
        let t = scene();
        let mut p = Prefs::default();
        assert!(!p.put(&t, 0, 7) && !p.put(&t, 2, 2) && p.plain());
        assert!(p.put(&t, 5, 1));
        assert_eq!(p.order[..3], ["dash", "mst", "list"]);
        let again = build(&scene_items(), Some(&json!({"hiddenTabs": []})), &p.value());
        assert_eq!(names(&again)[..3], ["ダッシュボード", "マスタ", "品質"]);
        assert_eq!((beside(&t, "dash", false), beside(&t, "src:sch", true)), (Some("src:sch"), Some("dash")));
    }

    /// メニューは、できない事を灰にして訳を出す。
    #[test]
    fn menu_says_why_not() {
        let t = scene();
        let off = |m: &Menu<Act>| {
            let why = |r: &Row<Act>| match r {
                Row::Item(i) if i.disabled => Some(i.why.clone()),
                _ => None,
            };
            m.rows.iter().filter_map(why).collect::<Vec<_>>()
        };
        let mut p = Prefs::default();
        let m = menu(&t, "dash", &p, (0., 0.)).unwrap();
        assert_eq!(off(&m), ["名前は変えていません", "いちばん左です", "並びも名前も元のままです"]);
        p.name(&t[6], "予定");
        let m = menu(&t, "src:sch", &p, (0., 0.)).unwrap();
        assert_eq!(off(&m), ["いちばん右です"]);
        assert!(menu(&t, "src:none", &p, (0., 0.)).is_none());
    }

    #[test]
    fn route_words() {
        let c = json!({"lotdsp_direct": true, "lotdsp_login_window": true, "lotdsp_api": {"enabled": true, "ready": false}});
        assert_eq!(route(Some(&c), false), ("LotDsp（直接）".into(), false));
        assert_eq!(route(Some(&c), true).0, "LotDsp（窓・ログインは利用者）");
        assert_eq!(route(Some(&json!({"lotdsp_api": {"enabled": true, "ready": true}})), false).0, "LotDsp（API・ログインなし）");
        assert_eq!(route(Some(&json!({"lotdsp_direct": false})), false), ("LotDsp（貼り付け）".into(), true));
        assert_eq!(route(None, false).0, "LotDsp（直接）");
    }

    #[test]
    fn memo_reads_the_ui_state() {
        let st = json!({"keys": {"tpa.dash.v1": "{\"id\":\"b:standard\"}", "bad": "{"}});
        assert_eq!(memo(&st, "tpa.dash.v1")["id"], "b:standard");
        assert_eq!(memo(&st, "bad"), Value::Null);
        assert_eq!(memo(&st, "none"), Value::Null);
    }
}

//! 見出し帯の中身（今の画面の app.js の loadSources・applyTabs・tabHidden・paintLotdspRoute・loadMe と同じ決まり）。
//!
//! 入力は問い合わせの答え（/api/sources・/api/access/me・/api/ui-state・/api/config）だけ。画面の作り（GPUI）を知らない純粋な関数。

use serde_json::Value;

/// タブの絵（今の画面と同じ種類。is-tight・狭い窓では出さない）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum Icon {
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

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Tab {
    /// 画面の鍵（dash・list・calc・work・src:…・grp:…・mst）
    pub screen: String,
    pub name: String,
    /// 利用者が名前を付け替えた（字を切る）
    pub renamed: bool,
    pub icon: Icon,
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
    let mut tabs: Vec<(Tab, bool)> = FIXED
        .iter()
        .map(|&(screen, key, icon)| {
            let name = match screen {
                "dash" => by_key("dash").map(|d| s(d, "name")).filter(|n| !n.is_empty()).unwrap_or("ダッシュボード"),
                "list" if !lg.is_empty() => lg,
                "list" => by_key("lot").map(|d| s(d, "name")).unwrap_or("品質"),
                "calc" => by_key("calc").map(|d| s(d, "name")).filter(|n| !n.is_empty()).unwrap_or("転写・ピッチ計算"),
                _ => by_key("work").map(|d| s(d, "name")).unwrap_or("実績"),
            };
            (Tab { screen: screen.into(), name: name.into(), renamed: false, icon }, hidden(me, key))
        })
        .collect();
    // データ元のタブ（まとまりに入らない物）
    for d in items.iter().filter(|d| listed(d) && s(d, "api").starts_with("/api/src/") && s(d, "group").is_empty()) {
        let icon = if s(d, "kind") == "cm3" { Icon::Sch } else { Icon::Src };
        tabs.push((Tab { screen: s(d, "screen").into(), name: s(d, "name").into(), renamed: false, icon }, false));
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
        tabs.push((Tab { screen: format!("grp:{g}"), name: g.into(), renamed: false, icon: Icon::Grp }, false));
    }
    tabs.push((Tab { screen: "mst".into(), name: MST.into(), renamed: false, icon: Icon::Mst }, false));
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
    let order: Vec<&str> = memo["order"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    let rank = |sc: &str| match order.iter().position(|o| *o == sc) {
        Some(i) => i,
        None => 1000 + base.iter().position(|b| b == sc).unwrap_or(999),
    };
    let mut out: Vec<Tab> = tabs.into_iter().filter(|(_, denied)| !denied).map(|(t, _)| t).collect();
    out.sort_by_key(|t| rank(&t.screen)); // 安定（同じ順位は元の並び）
    for t in &mut out {
        if let Some(n) = memo["names"][t.screen.as_str()].as_str().filter(|n| !n.is_empty()) {
            t.name = n.into();
            t.renamed = true;
        }
    }
    out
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

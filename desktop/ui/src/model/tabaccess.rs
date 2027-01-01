//! マスタ管理の「アクセス権限」の「見出しのタブ」（今の画面の master-tabaccess.js）の見せる値: どのタブをどの区分に出すか（区分の決まり。
//! 下書きにして 1 回で置く）と、人ごとの例外（押したときに、その人のアクセス権限の行へ置く）。

use super::menu::{Item, Menu, Row as MRow};
use super::vfilter::{wild_has, wild_test};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

/// いつも全部のタブを見る区分（決める人を締め出さない）。
pub const DEV: &str = "開発者";
/// 畳んだグループの覚え。
pub const FOLD: &str = "tpa.ta.folded.v1";
const SHOW: &str = "出す";
const HIDE: &str = "出さない";

/// タブ → 出さない区分（出さない区分の無いタブは持たない）。
pub type Rules = BTreeMap<String, Vec<String>>;

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

fn words(v: &Value) -> Vec<String> {
    v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).collect()
}

/// 決める区分（開発者のほか）。
pub fn roles(d: &Value) -> Vec<String> {
    words(&d["roles"])
}

pub fn rules(d: &Value) -> Rules {
    let all = d["rules"].as_object().into_iter().flatten();
    all.map(|(k, v)| (k.clone(), words(v))).filter(|(_, v)| !v.is_empty()).collect()
}

pub fn hidden(r: &Rules, key: &str, role: &str) -> bool {
    role != DEV && r.get(key).is_some_and(|v| v.iter().any(|x| x == role))
}

/// タブ key を区分 role に出さない（off）・出す。並びは区分の並びにそろえる（同じ決まりは、いつも同じ形）。
pub fn flip(r: &mut Rules, roles: &[String], key: &str, role: &str, off: bool) {
    let now: Vec<String> = roles.iter().filter(|x| if *x == role { off } else { hidden(r, key, x) }).cloned().collect();
    if now.is_empty() {
        r.remove(key);
    } else {
        r.insert(key.into(), now);
    }
}

/// まとめて: 1 つでも出しているなら全部出さない。全部出していないなら、全部出す。
pub fn flip_all(r: &mut Rules, roles: &[String], keys: &[String], role: &str) {
    let off = !keys.iter().all(|k| hidden(r, k, role));
    keys.iter().for_each(|k| flip(r, roles, k, role, off));
}

/// 読んだときから変えた升の数。
pub fn changes(now: &Rules, was: &Rules, roles: &[String]) -> usize {
    let keys: std::collections::BTreeSet<&String> = now.keys().chain(was.keys()).collect();
    keys.iter().map(|k| roles.iter().filter(|r| hidden(now, k, r) != hidden(was, k, r)).count()).sum()
}

/// 人の呼び方（ログイン ID。無ければ PC の名前）。
pub fn who(row: &Value) -> String {
    match (s(row, "ログインID"), s(row, "PC名")) {
        ("", "") => "（だれでも）".into(),
        ("", pc) => format!("PC {pc}"),
        (id, _) => id.into(),
    }
}

/// その人の例外（タブ → 出すか）。壊れた字は、無いものとする。
fn own(row: &Value) -> Map<String, Value> {
    serde_json::from_str(s(row, "タブの例外")).unwrap_or_default()
}

/// 人ごとの例外 1 つ。
#[derive(Clone, Debug, PartialEq)]
pub struct Ex {
    pub id: i64,
    pub who: String,
    pub role: String,
    pub show: bool,
}

/// タブ → 人ごとの例外（人の並び）。
pub fn exceptions(access: &[Value]) -> BTreeMap<String, Vec<Ex>> {
    let mut out: BTreeMap<String, Vec<Ex>> = BTreeMap::new();
    for row in access {
        let Some(id) = row["id"].as_i64() else { continue };
        for (k, v) in own(row) {
            out.entry(k).or_default().push(Ex { id, who: who(row), role: s(row, "権限区分").into(), show: v == SHOW });
        }
    }
    out
}

/// 例外にできる人（開発者のほか）: 行の id・名前・区分・例外の数。
pub fn people(access: &[Value]) -> Vec<(i64, String, String, usize)> {
    let ex = exceptions(access);
    let n = |id: i64| ex.values().flatten().filter(|e| e.id == id).count();
    let on = access.iter().filter(|r| s(r, "権限区分") != DEV);
    on.filter_map(|r| r["id"].as_i64().map(|id| (id, who(r), s(r, "権限区分").to_string(), n(id)))).collect()
}

/// 見出しのグループ（画面・グループなし・名前のあるグループの順）と、その中のタブ。
pub fn groups(d: &Value) -> Vec<(String, Vec<&Value>)> {
    let tabs: Vec<&Value> = d["tabs"].as_array().into_iter().flatten().collect();
    let screen = |t: &&&Value| t["kind"] == "screen";
    let mut out: Vec<(String, Vec<&Value>)> = vec![
        ("画面".into(), tabs.iter().filter(screen).copied().collect()),
        ("グループなし".into(), tabs.iter().filter(|t| !screen(t) && s(t, "group").is_empty()).copied().collect()),
    ];
    for t in tabs.iter().filter(|t| !s(t, "group").is_empty()) {
        let g = s(t, "group");
        match out.iter_mut().skip(2).find(|x| x.0 == g) {
            Some(x) => x.1.push(t),
            None => out.push((g.into(), vec![t])),
        }
    }
    out.retain(|x| !x.1.is_empty());
    out
}

/// 絞り方（探す字・出さない／例外のある物だけ・人の行の id）。
#[derive(Default)]
pub struct Look<'a> {
    pub find: &'a str,
    pub only: bool,
    pub person: Option<i64>,
}

/// グループの見出しの升（出さない数と全部の数）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct All {
    pub off: usize,
    pub all: usize,
}

impl All {
    pub fn word(self) -> String {
        match self.off {
            0 => "全部 ✓".into(),
            n if n == self.all => "全部 ✕".into(),
            n => format!("✕ {n}"),
        }
    }
}

/// 表の 1 段。
#[derive(Clone, Debug, PartialEq)]
pub enum Line {
    Group {
        name: String,
        keys: Vec<String>,
        shut: bool,
        cells: Vec<All>,
    },
    /// off: 区分ごとの「出さない」
    Tab {
        key: String,
        name: String,
        listed: bool,
        off: Vec<bool>,
        ex: Vec<Ex>,
    },
}

/// 表の段（当たるタブの無いグループは出さない。探している間は、畳んだグループも開く）。
pub fn lines(d: &Value, r: &Rules, access: &[Value], look: &Look, folded: &[String]) -> Vec<Line> {
    let (roles, ex, q) = (roles(d), exceptions(access), look.find.trim());
    let of = |k: &str| ex.get(k).cloned().unwrap_or_default();
    let named = |name: &str| match q {
        "" => true,
        _ if wild_has(q) => wild_test("contains", q, name),
        _ => name.to_lowercase().contains(&q.to_lowercase()),
    };
    let hit = |t: &Value| {
        let k = s(t, "key");
        named(s(t, "name"))
            && (!look.only || r.contains_key(k) || !of(k).is_empty())
            && look.person.is_none_or(|p| of(k).iter().any(|e| e.id == p))
    };
    let mut out = Vec::new();
    for (name, tabs) in groups(d) {
        let seen: Vec<&&Value> = tabs.iter().filter(|t| hit(t)).collect();
        if seen.is_empty() {
            continue;
        }
        let keys: Vec<String> = tabs.iter().map(|t| s(t, "key").to_string()).collect();
        let cells = roles.iter().map(|x| All { off: keys.iter().filter(|k| hidden(r, k, x)).count(), all: keys.len() }).collect();
        let shut = q.is_empty() && folded.contains(&name);
        out.push(Line::Group { name, keys, shut, cells });
        if shut {
            continue;
        }
        out.extend(seen.into_iter().map(|t| {
            let key = s(t, "key").to_string();
            let off = roles.iter().map(|x| hidden(r, &key, x)).collect();
            Line::Tab { name: s(t, "name").into(), listed: t["listed"] != false, off, ex: of(&key), key }
        }));
    }
    out
}

/// まとめの数: タブ・出さない所・人ごとの例外。
pub fn sums(d: &Value, r: &Rules, access: &[Value]) -> (usize, usize, usize) {
    let tabs = d["tabs"].as_array().map_or(0, Vec::len);
    (tabs, r.values().map(Vec::len).sum(), exceptions(access).values().map(Vec::len).sum())
}

/// 絞って見えているタブの数。
pub fn seen(lines: &[Line]) -> usize {
    lines.iter().filter(|l| matches!(l, Line::Tab { .. })).count()
}

/// 当たるタブが無いときの言葉。
pub fn empty(look: &Look) -> String {
    if look.person.is_some() {
        "この人の例外はまだありません（行の「＋ 例外」で足せます）。".into()
    } else if look.find.trim().is_empty() {
        "出さないタブ・例外のあるタブは、まだありません。".into()
    } else {
        format!("「{}」に当たるタブはありません。", look.find.trim())
    }
}

/// 保存で送る物（全部のタブを書く。決めた事が無いタブは空）。
pub fn body(d: &Value, r: &Rules) -> Value {
    let keys = d["tabs"].as_array().into_iter().flatten().map(|t| s(t, "key"));
    let all: Map<String, Value> = keys.map(|k| (k.to_string(), json!(r.get(k).cloned().unwrap_or_default()))).collect();
    json!({"rules": all, "base_rev": d["revision"]})
}

/// 人ごとの例外を替える（だれの行・どのタブ・出す／出さない／外す）。
#[derive(Clone, Debug, PartialEq)]
pub struct Put {
    pub id: i64,
    pub key: String,
    pub to: Option<bool>,
}

/// その人の行に置く物（ほかの項目はそのまま）。
pub fn put_body(row: &Value, put: &Put) -> Value {
    let mut ex = own(row);
    match put.to {
        Some(on) => ex.insert(put.key.clone(), json!(if on { SHOW } else { HIDE })),
        None => ex.remove(&put.key),
    };
    let keep = ["ログインID", "PC名", "権限区分", "マスタ編集", "有効", "備考"];
    let mut out: Map<String, Value> = keep.map(|k| (k.to_string(), json!(s(row, k)))).into_iter().collect();
    out.extend([("タブの例外".to_string(), Value::Object(ex)), ("base_rev".to_string(), row["rev"].clone())]);
    Value::Object(out)
}

/// 置いた後の知らせ。
pub fn put_said(d: &Value, row: &Value, put: &Put) -> String {
    let tab = d["tabs"].as_array().into_iter().flatten().find(|t| s(t, "key") == put.key);
    let name = tab.map_or(put.key.as_str(), |t| s(t, "name"));
    match put.to {
        Some(on) => format!("✓ {} だけ「{name}」を{}にしました。", who(row), if on { SHOW } else { HIDE }),
        None => format!("✓ {} の「{name}」の例外を外しました（区分の決まりに戻ります）。", who(row)),
    }
}

/// 例外のメニュー。id が無ければ「＋ 例外」（まだ例外の無い人を選ぶ）、あればその人の札（替える・外す）。
pub fn menu(access: &[Value], key: &str, id: Option<i64>) -> Option<Menu<Put>> {
    let item = |icon: &str, label: String, id: i64, to: Option<bool>| MRow::Item(Item::new(icon, label, Put { id, key: key.into(), to }));
    let (head, rows) = match id {
        Some(id) => {
            let row = access.iter().find(|r| r["id"] == id)?;
            // いまの決まりには ✓ を付ける
            let now = exceptions(access).remove(key).and_then(|v| v.into_iter().find(|e| e.id == id)).map(|e| e.show);
            let icon = |on: bool, t: &'static str| if now == Some(on) { "✓" } else { t };
            let rows = vec![
                item(icon(true, "＋"), "この人だけ出す".into(), id, Some(true)),
                item(icon(false, "−"), "この人だけ出さない".into(), id, Some(false)),
                MRow::Sep,
                item("↺", "例外を外す（区分の決まりに戻す）".into(), id, None),
            ];
            (format!("{}（{}）", who(row), s(row, "権限区分")), rows)
        }
        None => {
            let has = exceptions(access).remove(key).unwrap_or_default();
            let free = people(access).into_iter().filter(|p| !has.iter().any(|e| e.id == p.0));
            let mut rows: Vec<MRow<Put>> = free
                .flat_map(|(id, who, role, _)| {
                    [("＋", "だけ出す", true), ("−", "だけ出さない", false)]
                        .map(|(i, t, on)| item(i, format!("{who}（{role}）{t}"), id, Some(on)))
                })
                .collect();
            if rows.is_empty() {
                let none = Item::new("", "例外にできる人がいません", Put { id: 0, key: key.into(), to: None });
                rows.push(MRow::Item(none.off(true).why("「人ごと」の表で人を足すと、ここに並びます")));
            }
            ("だれだけ例外にするか".into(), rows)
        }
    };
    Some(Menu { head, panel: String::new(), rows, x: 0., y: 0., more: false })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data() -> Value {
        json!({"canEdit": true, "revision": 3, "roles": ["メンテナンス者", "一般ユーザー"], "rules": {"lot": ["一般ユーザー"], "wip": []}, "tabs": [
            {"key": "dash", "name": "ダッシュボード", "kind": "screen", "group": "", "listed": true},
            {"key": "lot", "name": "品質データ", "kind": "file", "group": "品質", "listed": true},
            {"key": "wip", "name": "仕掛", "kind": "file", "group": "", "listed": false},
            {"key": "m1", "name": "設備マスタ", "kind": "file", "group": "マスタ"},
            {"key": "q2", "name": "品質の予備", "kind": "file", "group": "品質"}]})
    }

    fn access() -> Vec<Value> {
        let row = |id: i64, login: &str, pc: &str, role: &str, ex: &str| json!({"id": id, "rev": id + 10, "ログインID": login, "PC名": pc, "権限区分": role, "マスタ編集": "○", "有効": "○", "備考": "", "タブの例外": ex});
        vec![
            row(1, "boss", "", DEV, "{}"),
            row(2, "yamada", "", "一般ユーザー", "{\"lot\":\"出す\"}"),
            row(3, "", "PC-7", "メンテナンス者", "こわれた字"),
        ]
    }

    /// 区分の決まり: 升は区分の並びで持ち、戻せば読んだときと同じ形になる。開発者は、いつも全部のタブを見る。
    #[test]
    fn a_cell_flips_and_comes_back() {
        let (d, mut r) = (data(), rules(&data()));
        let rs = roles(&d);
        assert_eq!(r.len(), 1);
        flip(&mut r, &rs, "lot", "メンテナンス者", true);
        assert_eq!(r["lot"], ["メンテナンス者", "一般ユーザー"]);
        assert_eq!(changes(&r, &rules(&d), &rs), 1);
        flip(&mut r, &rs, "lot", "メンテナンス者", false);
        assert_eq!((r.clone(), changes(&r, &rules(&d), &rs)), (rules(&d), 0));
        r.insert("dash".into(), vec![DEV.into()]);
        assert!(!hidden(&r, "dash", DEV));
    }

    /// グループの見出しの升: 1 つでも出していれば全部出さない・全部出していなければ全部出す。
    #[test]
    fn a_group_cell_hides_all_then_shows_all() {
        let (d, mut r) = (data(), rules(&data()));
        let (rs, keys) = (roles(&d), vec!["lot".to_string(), "q2".to_string()]);
        flip_all(&mut r, &rs, &keys, "一般ユーザー");
        assert_eq!(r.len(), 2);
        flip_all(&mut r, &rs, &keys, "一般ユーザー");
        assert!(r.is_empty());
        let word = |off| All { off, all: 2 }.word();
        assert_eq!([word(0), word(1), word(2)], ["全部 ✓", "✕ 1", "全部 ✕"]);
    }

    /// 表の段: 画面・グループなし・名前のあるグループの順。探す・絞る・人を選ぶで減り、探している間は畳んだグループも開く。
    #[test]
    fn the_table_follows_the_search_and_the_person() {
        let (d, r, a) = (data(), rules(&data()), access());
        let show = |look: Look, folded: &[&str]| -> Vec<String> {
            let folded: Vec<String> = folded.iter().map(|x| x.to_string()).collect();
            let word = |l: Line| match l {
                Line::Group { name, shut, .. } => format!("{}{name}", if shut { "▸" } else { "▾" }),
                Line::Tab { name, .. } => name,
            };
            lines(&d, &r, &a, &look, &folded).into_iter().map(word).collect()
        };
        let all = show(Look::default(), &["マスタ"]);
        assert_eq!(all, ["▾画面", "ダッシュボード", "▾グループなし", "仕掛", "▾品質", "品質データ", "品質の予備", "▸マスタ"]);
        assert_eq!(show(Look { find: "設備*", ..Look::default() }, &["マスタ"]), ["▾マスタ", "設備マスタ"]);
        assert_eq!(show(Look { only: true, ..Look::default() }, &[]), ["▾品質", "品質データ"]);
        assert_eq!(show(Look { person: Some(2), ..Look::default() }, &[]), ["▾品質", "品質データ"]);
        assert!(show(Look { person: Some(3), ..Look::default() }, &[]).is_empty());
        assert_eq!(sums(&d, &r, &a), (5, 1, 1));
        assert_eq!(seen(&lines(&d, &r, &a, &Look { find: "品質", ..Look::default() }, &[])), 2);
    }

    /// 人ごとの例外: 開発者は選べない・壊れた字は例外なし・もう例外のある人は「＋ 例外」に出ない・外すとその項だけ消える。
    #[test]
    fn exceptions_are_kept_on_the_persons_row() {
        let (d, a) = (data(), access());
        let names: Vec<_> = people(&a).into_iter().map(|p| (p.1, p.3)).collect();
        assert_eq!(names, [("yamada".to_string(), 1), ("PC PC-7".to_string(), 0)]);
        let labels =
            |m: Menu<Put>| m.rows.into_iter().filter_map(|r| if let MRow::Item(i) = r { Some(i.label) } else { None }).collect::<Vec<_>>();
        let add = labels(menu(&a, "lot", None).unwrap());
        assert_eq!(add, ["PC PC-7（メンテナンス者）だけ出す", "PC PC-7（メンテナンス者）だけ出さない"]);
        assert_eq!(labels(menu(&a[..1], "lot", None).unwrap()), ["例外にできる人がいません"]);
        let chip = menu(&a, "lot", Some(2)).unwrap();
        let icons: Vec<_> = chip.rows.iter().filter_map(|r| if let MRow::Item(i) = r { Some(i.icon.as_str()) } else { None }).collect();
        assert_eq!((chip.head.as_str(), icons), ("yamada（一般ユーザー）", vec!["✓", "−", "↺"]));
        let put = |to| Put { id: 2, key: "wip".into(), to };
        let b = put_body(&a[1], &put(Some(false)));
        assert_eq!((&b["タブの例外"], &b["base_rev"], &b["有効"]), (&json!({"lot": "出す", "wip": "出さない"}), &json!(12), &json!("○")));
        let off = Put { id: 2, key: "lot".into(), to: None };
        assert_eq!(put_body(&a[1], &off)["タブの例外"], json!({}));
        // 1 つ外しても、ほかのタブの例外は残る
        let two = json!({"id": 2, "タブの例外": b["タブの例外"].to_string()});
        assert_eq!(put_body(&two, &off)["タブの例外"], json!({"wip": "出さない"}));
        assert_eq!(put_said(&d, &a[1], &off), "✓ yamada の「品質データ」の例外を外しました（区分の決まりに戻ります）。");
        assert_eq!(put_said(&d, &a[1], &put(Some(false))), "✓ yamada だけ「仕掛」を出さないにしました。");
    }

    /// 保存は全部のタブを書き、読んだ版を添える（ほかの PC が先に変えたら断られる）。
    #[test]
    fn saving_writes_every_tab_with_the_revision() {
        let d = data();
        let b = body(&d, &rules(&d));
        assert_eq!(b, json!({"rules": {"dash": [], "lot": ["一般ユーザー"], "wip": [], "m1": [], "q2": []}, "base_rev": 3}));
    }
}

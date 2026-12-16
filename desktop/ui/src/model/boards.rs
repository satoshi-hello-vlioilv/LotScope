//! ダッシュボードを選ぶ面（今の画面の dashboard.js の pickHtml・setsHtml・hiddenHtml）と、セット（束。道具の段のタブ）の見せる値。
//!
//! 読むもの: /api/dashboards の答え（一覧・★・外した組み込み・書ける置き場）と /api/dashboard-sets の答え（セット・★）と、
//! 覚え（tpa.dash.v1 の id・set）。置き場の並びと言葉は今の画面の TPA.scope（自分だけ → 全員（共有）→ 全員の既定）。
//! 面の押せる物は、今の画面の data-* の印と同じ名前（`db-open=<id>`・`db-set=<id>`・`db-std` など。押すと何をするかは view::dash の BoardAct）。

use super::dash::{id_of, scope_name};
use serde::Serialize;
use serde_json::Value;

/// 置き場の並び（先にある★が勝つ）。
pub const ORDER: [&str; 3] = ["me", "all", "default"];

/// 置き場の「直せる」人（TPA.scope.SCOPES の edit）。
pub fn scope_edit(scope: &str) -> &'static str {
    match scope {
        "me" => "自分で",
        "all" => "マスタを書ける人",
        "default" => "開発者だけ",
        _ => "",
    }
}

/// 置き場の「見える」人（TPA.scope.SCOPES の see）。
pub fn scope_see(scope: &str) -> &'static str {
    match scope {
        "me" => "この ID にだけ",
        "all" | "default" => "全員",
        _ => "",
    }
}

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

fn arr(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or(&[])
}

/// id の字（数でも字でも）。
pub fn id_text(v: &Value) -> String {
    match v {
        Value::String(t) => t.clone(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

/// 一覧から id で探す（組み込みを入れ替えた物は、組み込みの id でも。今の画面の byId）。
pub fn by_id<'a>(list: &'a Value, id: &str) -> Option<&'a Value> {
    if id.is_empty() {
        return None;
    }
    let items = arr(&list["items"]);
    items.iter().find(|x| id_of(x) == id).or_else(|| items.iter().find(|x| s(x, "replaces") == id))
}

/// いま使っているセットの id（覚えの set。"" はセットを使わない・覚えが無ければ★のセット。今の画面の loadSets）。
pub fn set_id(memo: &Value, sets: &Value) -> Option<String> {
    let std = Some(id_text(&sets["standardId"])).filter(|x| !x.is_empty());
    let m = &memo["set"];
    let none = m.as_str() == Some("");
    let want = if none {
        None
    } else if m.is_null() {
        std.clone()
    } else {
        Some(id_text(m))
    };
    let has = |w: &Option<String>| w.as_ref().is_some_and(|w| arr(&sets["items"]).iter().any(|x| id_of(x) == *w));
    if has(&want) {
        want
    } else if none {
        None
    } else {
        std
    }
}

/// いま使っているセット。
pub fn cur_set<'a>(sets: &'a Value, set: Option<&str>) -> Option<&'a Value> {
    let set = set?;
    arr(&sets["items"]).iter().find(|x| id_of(x) == set)
}

/// セットのダッシュボード（見えない物・消えた物は飛ばす。同じ物は 1 つ。今の画面の setDash）。
pub fn set_dash<'a>(list: &'a Value, st: Option<&Value>) -> Vec<&'a Value> {
    let mut out: Vec<&Value> = Vec::new();
    for k in st.map(|st| arr(&st["body"]["items"])).unwrap_or(&[]) {
        if let Some(x) = by_id(list, &id_text(k)) {
            if !out.iter().any(|o| std::ptr::eq(*o, x)) {
                out.push(x);
            }
        }
    }
    out
}

/// セットのタブに入っているか（組み込みを入れ替えた物は、組み込みの id でも。inItems）。
pub fn in_items(st: Option<&Value>, x: Option<&Value>) -> bool {
    let (Some(st), Some(x)) = (st, x) else { return false };
    let items: Vec<String> = arr(&st["body"]["items"]).iter().map(id_text).collect();
    items.contains(&id_of(x)) || (!s(x, "replaces").is_empty() && items.iter().any(|k| k == s(x, "replaces")))
}

/// セットの並びの中の鍵（itemKey）。
pub fn item_key(st: &Value, x: &Value) -> String {
    let items: Vec<String> = arr(&st["body"]["items"]).iter().map(id_text).collect();
    if items.contains(&id_of(x)) {
        id_of(x)
    } else if !s(x, "replaces").is_empty() {
        s(x, "replaces").to_string()
    } else {
        id_of(x)
    }
}

/// 道具の段のタブ（セットを使っているとき）。いまの物がセットの外なら、点線のタブで足す（out）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Tab {
    pub id: String,
    pub name: String,
    pub on: bool,
    pub out: bool,
}

/// セットの札（名前・置き場・★）とタブ。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SetBar {
    pub name: String,
    pub scope: String,
    pub star: bool,
    pub tabs: Vec<Tab>,
}

pub fn set_bar(list: &Value, sets: &Value, set: Option<&str>, cur: Option<&Value>) -> Option<SetBar> {
    let st = cur_set(sets, set)?;
    let ds = set_dash(list, Some(st));
    let cid = cur.map(id_of).unwrap_or_default();
    let mut tabs: Vec<Tab> = ds.iter().map(|x| Tab { id: id_of(x), name: s(x, "name").into(), on: id_of(x) == cid, out: false }).collect();
    if let Some(it) = cur.filter(|it| !ds.iter().any(|x| id_of(x) == id_of(it))) {
        tabs.push(Tab { id: String::new(), name: s(it, "name").into(), on: true, out: true });
    }
    Some(SetBar {
        name: s(st, "name").into(),
        scope: format!("セット・{}", scope_name(s(st, "scope"))),
        star: id_of(st) == id_text(&sets["standardId"]),
        tabs,
    })
}

/// 面の行（ダッシュボード 1 枚・セット 1 つ）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Line {
    /// 押す物の名前（db-open=<id>・db-set=<id>）
    pub key: String,
    pub name: String,
    pub on: bool,
    /// ★: 「★ 最初に開く」（効いている）・「☆」（付けたが先の置き場の★に負けている）・空
    pub star: String,
    pub star_off: bool,
    /// 組み込みと入れ替え・いまのセットのタブに入っている
    pub swap: bool,
    pub inset: bool,
    /// 右の小さな字（「6 枚・組み込み」）と、セットの中のダッシュボードの名前
    pub small: String,
    pub inner: String,
}

/// 置き場ごとのまとまり（見出し: 印・名前・直せる人）。scope が空なら見出しなし（「セットを使わない」）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Group {
    pub scope: String,
    pub name: String,
    pub edit: String,
    pub rows: Vec<Line>,
}

/// 面のボタン（名前は今の画面の data-* の印。on は押せる）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Btn {
    pub key: String,
    pub label: String,
    pub on: bool,
    pub danger: bool,
    pub armed: bool,
}

fn btn(key: &str, label: impl Into<String>, on: bool) -> Btn {
    Btn { key: key.into(), label: label.into(), on, danger: false, armed: false }
}

fn danger(key: &str, armed: bool, label: &str) -> Btn {
    Btn {
        key: key.into(), label: if armed { "もう一度押すと消えます".into() } else { label.into() }, on: true, danger: true, armed
    }
}

/// 外した組み込み（戻せるのは、外した置き場を書ける人）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Hidden {
    pub id: String,
    pub scope: String,
    pub name: String,
    pub from: String,
    pub ok: bool,
}

/// ダッシュボードを選ぶ面。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct BoardPop {
    /// いま開いている（セットの名前・ダッシュボードの名前）
    pub now_set: String,
    pub now_name: String,
    /// ① セット: 「セットを使わない」と置き場ごとのセット・いまのセットの操作（何に効くか・ボタン）・「セットとして保存…」
    pub sets: Vec<Group>,
    pub set_for: String,
    pub set_acts: Vec<Btn>,
    pub set_save: String,
    /// ② ダッシュボード: 見出し（枚数）・置き場ごとの並び・ボタン・外した組み込み
    pub title: String,
    pub boards: Vec<Group>,
    pub acts: Vec<Btn>,
    pub hidden: Vec<Hidden>,
}

/// 確かめの段（もう一度押すと消える）: 「remove」・「setdel」・空。
pub fn board_pop(list: &Value, sets: &Value, set: Option<&str>, cur: Option<&Value>, confirm: &str) -> BoardPop {
    let st = cur_set(sets, set);
    let std = id_text(&list["standardId"]);
    let set_std = id_text(&sets["standardId"]);
    let cid = cur.map(id_of).unwrap_or_default();
    let can_default = list["canEditDefault"].as_bool() == Some(true);
    let login = !s(list, "login").is_empty();
    let items = arr(&list["items"]);
    let group = |xs: Vec<Line>, k: &str| Group { scope: k.into(), name: scope_name(k).into(), edit: scope_edit(k).into(), rows: xs };

    // ① セット
    let mut set_groups = vec![Group {
        scope: String::new(),
        name: String::new(),
        edit: String::new(),
        rows: vec![Line {
            key: "db-set=".into(),
            name: "セットを使わない".into(),
            on: st.is_none(),
            star: String::new(),
            star_off: false,
            swap: false,
            inset: false,
            small: "1 枚ずつ開く".into(),
            inner: String::new(),
        }],
    }];
    for k in ORDER {
        let rows: Vec<Line> = arr(&sets["items"])
            .iter()
            .filter(|x| s(x, "scope") == k)
            .map(|x| {
                let ds = set_dash(list, Some(x));
                Line {
                    key: format!("db-set={}", id_of(x)),
                    name: s(x, "name").into(),
                    on: st.is_some_and(|st| id_of(st) == id_of(x)),
                    star: if id_of(x) == set_std { "★ 最初に開く".into() } else { String::new() },
                    star_off: false,
                    swap: false,
                    inset: false,
                    small: format!("{} 枚", ds.len()),
                    inner: ds.iter().map(|d| s(d, "name")).collect::<Vec<_>>().join("・"),
                }
            })
            .collect();
        if !rows.is_empty() {
            set_groups.push(group(rows, k));
        }
    }
    let (mut set_for, mut set_acts) = (String::new(), Vec::new());
    if let Some(st) = st {
        let edit = st["canEdit"].as_bool() == Some(true);
        let n = arr(&st["body"]["items"]).len();
        let max = sets["max"].as_u64().unwrap_or(12) as usize;
        if edit {
            if let Some(it) = cur.filter(|it| in_items(Some(st), Some(it))) {
                let key = item_key(st, it);
                let pos = arr(&st["body"]["items"]).iter().position(|k| id_text(k) == key);
                set_for = format!("「{}」のタブ", s(it, "name"));
                set_acts.push(btn("db-setmove=-1", "← 左へ", pos.is_some_and(|p| p > 0)));
                set_acts.push(btn("db-setmove=1", "右へ →", pos.is_some_and(|p| p + 1 < n)));
                set_acts.push(btn("db-setout", "− セットから外す", true));
            } else {
                let name = cur.map(|it| s(it, "name")).unwrap_or("");
                set_acts.push(btn(
                    "db-setin",
                    format!("＋「{name}」をセットに入れる"),
                    cur.is_some() && set_dash(list, Some(st)).len() < max,
                ));
            }
        }
        if id_of(st) != set_std && edit {
            set_acts.push(btn("db-setstd", "★ 最初に開くセットにする", true));
        }
        if edit {
            set_acts.push(danger("db-setdel", confirm == "setdel", "このセットを消す"));
        }
    }

    // ② ダッシュボード
    let mut boards = Vec::new();
    for k in ORDER {
        let rows: Vec<Line> = items
            .iter()
            .filter(|x| s(x, "scope") == k)
            .map(|x| {
                let is_std = id_of(x) == std;
                let builtin = x["builtin"].as_bool() == Some(true);
                Line {
                    key: format!("db-open={}", id_of(x)),
                    name: s(x, "name").into(),
                    on: id_of(x) == cid,
                    star: if is_std {
                        "★ 最初に開く".into()
                    } else if x["standard"].as_bool() == Some(true) {
                        "☆".into()
                    } else {
                        String::new()
                    },
                    star_off: !is_std && x["standard"].as_bool() == Some(true),
                    swap: !s(x, "replaces").is_empty(),
                    inset: in_items(st, Some(x)),
                    small: format!("{} 枚{}", arr(&x["body"]["panels"]).len(), if builtin { "・組み込み" } else { "" }),
                    inner: String::new(),
                }
            })
            .collect();
        if !rows.is_empty() {
            boards.push(group(rows, k));
        }
    }
    let mut acts = Vec::new();
    if let Some(it) = cur {
        let builtin = it["builtin"].as_bool() == Some(true);
        let edit = it["canEdit"].as_bool() == Some(true);
        if !builtin && edit && id_of(it) != std {
            acts.push(btn("db-std", "★ 最初に開く物にする", true));
        }
    }
    acts.push(btn("db-new", "＋ 空から作る", true));
    if let Some(it) = cur {
        let builtin = it["builtin"].as_bool() == Some(true);
        let edit = it["canEdit"].as_bool() == Some(true);
        if !s(it, "replaces").is_empty() && edit {
            acts.push(btn("db-unswap", "組み込みに戻す", true));
        }
        if if builtin { can_default || login } else { edit } {
            acts.push(danger("db-remove", confirm == "remove", "いまの物を消す"));
        }
    }
    let hidden = arr(&list["hidden"])
        .iter()
        .map(|x| {
            let scope = s(x, "scope");
            Hidden {
                id: s(x, "id").into(),
                scope: scope.into(),
                name: s(x, "name").into(),
                from: if scope == "default" { "全員の一覧から" } else { "自分の一覧から" }.into(),
                ok: if scope == "default" { can_default } else { login },
            }
        })
        .collect();
    BoardPop {
        now_set: st.map(|st| s(st, "name").to_string()).unwrap_or_else(|| "（セットを使わない）".into()),
        now_name: cur.map(|it| s(it, "name").to_string()).unwrap_or_default(),
        sets: set_groups,
        set_for,
        set_acts,
        set_save: if st.is_some() {
            "いまのセットのタブの並びを、名前を付けて別のセットとして置きます"
        } else {
            "いまのダッシュボードから、新しいセットを作ります"
        }
        .into(),
        // 「1 枚」は枚数でなく、1 枚ずつ開く物という意味（セットの「束」と対になる見出し。今の画面と同じ決まった字）
        title: "② ダッシュボード（1 枚）".into(),
        boards,
        acts,
        hidden,
    }
}

/// 組み込みの鍵（"b:standard" → "standard"）。
pub fn builtin_key(id: &str) -> &str {
    id.strip_prefix("b:").unwrap_or(id)
}

/// 外した組み込みの置き場ごとの鍵（hiddenKeys）。
pub fn hidden_keys(list: &Value, scope: &str) -> Vec<String> {
    arr(&list["hidden"]).iter().filter(|x| s(x, "scope") == scope).map(|x| builtin_key(s(x, "id")).to_string()).collect()
}

/// 置き場の選び 1 つ（名前・見える・直せる。書けない置き場は押せず、理由を添える）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ScopeOpt {
    pub key: String,
    pub name: String,
    pub see: String,
    pub edit: String,
    pub ok: bool,
    pub why: String,
    pub on: bool,
}

/// 置き場の選び（今の画面の scopeField: 自分だけ・全員（共有）・全員の既定〈書ける人だけに出す〉）。
pub fn scope_opts(list: &Value, cur: &str) -> Vec<ScopeOpt> {
    let can_default = list["canEditDefault"].as_bool() == Some(true);
    ORDER
        .iter()
        .filter(|k| **k != "default" || can_default)
        .map(|k| {
            let (ok, why) = match *k {
                "me" => (!s(list, "login").is_empty(), "ログイン ID が分かりません"),
                "all" => (list["canEditCommon"].as_bool() == Some(true), "全員（共有）に置けるのは、マスタを書ける権限の人だけです"),
                _ => (can_default, ""),
            };
            ScopeOpt {
                key: k.to_string(),
                name: scope_name(k).into(),
                see: scope_see(k).into(),
                edit: scope_edit(k).into(),
                ok,
                why: if ok { String::new() } else { why.into() },
                on: *k == cur,
            }
        })
        .collect()
}

/// 「セットとして保存…」の打った物（名前・置き場・★・知らせ）。開くときに最初の値（save_open）で始める。
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct SaveIn {
    pub name: String,
    pub scope: String,
    pub std: bool,
    pub err: String,
    /// 名前を付けて保存: 負ける★を外す印を外した（今の画面の #dbUnstar。既定は入っている）
    pub keep_star: bool,
}

/// 開いたときの値: 名前は「いまのセットの名前 のコピー」か「わたしのセット」・置き場は全員の既定（書ける人）か自分だけ・★は入れる。
pub fn save_open(list: &Value, sets: &Value, set: Option<&str>) -> SaveIn {
    let st = cur_set(sets, set);
    SaveIn {
        name: st.map(|st| format!("{} のコピー", s(st, "name"))).unwrap_or_else(|| "わたしのセット".into()),
        scope: if list["canEditDefault"].as_bool() == Some(true) { "default" } else { "me" }.into(),
        std: true,
        err: String::new(),
        keep_star: false,
    }
}

/// 「セットとして保存…」の面（今の画面の setSaveHtml）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SetSave {
    pub title: String,
    /// 何を並べるか（「標準 をタブに並べたセットを置きます」）
    pub note: String,
    pub name: String,
    pub scopes: Vec<ScopeOpt>,
    pub std: bool,
    /// 並べるダッシュボードの id（いまのセットのタブ・無ければいまの物）
    pub items: Vec<String>,
    pub err: String,
}

pub fn set_save(list: &Value, sets: &Value, set: Option<&str>, cur: Option<&Value>, v: &SaveIn) -> SetSave {
    let items: Vec<String> = match cur_set(sets, set) {
        Some(st) => arr(&st["body"]["items"]).iter().map(id_text).collect(),
        None => cur.map(|it| vec![id_of(it)]).unwrap_or_default(),
    };
    // 名前は id がそのまま当たる物だけ（今の画面の S.list.find。入れ替えた物〈replaces〉は見ない）
    let names: Vec<&str> = items
        .iter()
        .filter_map(|k| arr(&list["items"]).iter().find(|x| id_of(x) == *k))
        .map(|x| s(x, "name"))
        .filter(|n| !n.is_empty())
        .collect();
    let names = if names.is_empty() { "（ダッシュボードがありません）".to_string() } else { names.join("・") };
    SetSave {
        title: "セットとして保存".into(),
        note: format!("{names} をタブに並べたセットを置きます"),
        name: v.name.clone(),
        scopes: scope_opts(list, &v.scope),
        std: v.std,
        items,
        err: v.err.clone(),
    }
}

/// 「名前を付けて保存…」を開いたときの値（今の画面の saveAsHtml: 名前はいまの物の名前・置き場はいまの物の置き場〈組み込みは入れ替えの
/// 置き場・直せない物は自分だけ〉・★はいまの物が標準なら入れる）。
pub fn save_as_open(list: &Value, cur: Option<&Value>) -> SaveIn {
    let scope = match cur {
        Some(it) if it["builtin"].as_bool() == Some(true) => super::edit::swap_scope(list).to_string(),
        Some(it) if it["canEdit"].as_bool() == Some(true) => s(it, "scope").to_string(),
        _ => String::new(),
    };
    SaveIn {
        name: cur.map(|it| s(it, "name").to_string()).unwrap_or_else(|| "わたしのダッシュボード".into()),
        scope: if scope.is_empty() { "me".into() } else { scope },
        std: cur.is_some_and(|it| id_of(it) == id_text(&list["standardId"])),
        err: String::new(),
        keep_star: false,
    }
}

/// 名前を付けて保存の行き先（今の画面の savePlan）: 同じ置き場の同じ名前 → 上書き（over。直せる物だけ）／組み込みと同じ名前
/// （自分だけ・全員の既定）→ 組み込みの代わり（swap）／ほか → 新しく（new）。★を付けるとき、先の置き場に★があれば、その★に負ける（beaten）。
#[derive(Clone, Debug, PartialEq)]
pub struct Plan<'a> {
    pub kind: &'static str,
    pub row: Option<&'a Value>,
    pub ok: bool,
    pub beaten: Option<&'a Value>,
}

pub fn save_plan<'a>(list: &'a Value, name: &str, scope: &str, star: bool) -> Plan<'a> {
    let items = arr(&list["items"]);
    let same = items.iter().find(|x| x["builtin"].as_bool() != Some(true) && s(x, "scope") == scope && s(x, "name") == name);
    let builtin = |x: &&Value| x["builtin"].as_bool() == Some(true) || !s(x, "replaces").is_empty();
    let builtin_name = items.iter().filter(builtin).chain(arr(&list["hidden"])).any(|x| s(x, "name") == name);
    let (kind, ok) = match same {
        Some(r) => ("over", r["canEdit"].as_bool() == Some(true)),
        None if scope != "all" && builtin_name => ("swap", true),
        None => ("new", true),
    };
    let rank = |k: &str| ORDER.iter().position(|o| *o == k);
    let top = by_id(list, &id_text(&list["standardId"]));
    let beaten = top.filter(|t| {
        star && t["builtin"].as_bool() != Some(true) && rank(s(t, "scope")) < rank(scope) && same.is_none_or(|r| id_of(r) != id_of(t))
    });
    Plan { kind, row: same, ok, beaten }
}

/// 「名前を付けて保存…」の面（今の画面の saveAsHtml と paintSavePlan）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SaveAs {
    pub title: String,
    pub note: String,
    pub name: String,
    pub scopes: Vec<ScopeOpt>,
    pub std: bool,
    /// 書けない置き場の物と同じ名前（帯の字。書けるときは空）
    pub no: String,
    /// 負ける★を外す印（字・添え書き・入っているか・押せるか）
    pub unstar: Option<(String, String, bool, bool)>,
    /// 保存のボタンの字・説明・押せるか・行き先（new・over・swap）
    pub button: String,
    pub tip: String,
    pub ok: bool,
    pub kind: String,
    pub err: String,
}

pub fn save_as(list: &Value, v: &SaveIn) -> SaveAs {
    let name = v.name.trim();
    let p = save_plan(list, name, &v.scope, v.std);
    let at = format!("「{name}」〔{}〕", scope_name(&v.scope));
    let unstar = p.beaten.map(|b| {
        let can = b["canEdit"].as_bool() == Some(true);
        (
            format!("「{}」〔{}〕の★を外す", s(b, "name"), scope_name(s(b, "scope"))),
            if can {
                "外さないと、アプリを開いたときはそちらが先に出ます".to_string()
            } else {
                "その★が先に効くので、アプリを開いたときはそちらが出ます（外せるのは直せる人だけ）".to_string()
            },
            can && !v.keep_star,
            can,
        )
    });
    let tip = match p.kind {
        "swap" => format!(
            "組み込みの「{name}」を、いまの並びで置き換えます（{}。▾ の「組み込みに戻す」で戻せます）",
            if v.scope == "me" { "自分の一覧だけ" } else { "全員の一覧" }
        ),
        "over" => format!("{at}を、いまの並びで上書きします"),
        _ => format!("{at}として新しく置きます"),
    };
    SaveAs {
        title: "名前を付けて保存".into(),
        note: "同じ置き場に同じ名前があれば上書きします".into(),
        name: v.name.clone(),
        scopes: scope_opts(list, &v.scope),
        std: v.std,
        no: if !name.is_empty() && !p.ok {
            format!("{at}は直せない置き場の物です。別の名前にしてください")
        } else {
            String::new()
        },
        unstar,
        button: if name.is_empty() {
            "保存".into()
        } else {
            format!("{at}に{}", if p.kind == "new" { "保存" } else { "上書き保存" })
        },
        tip,
        ok: !name.is_empty() && p.ok,
        kind: p.kind.into(),
        err: v.err.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn list() -> Value {
        json!({"standardId": "b:standard", "canEditDefault": true, "login": "root", "hidden": [{"id": "b:old", "scope": "me", "name": "古い"}],
        "items": [
            {"id": "b:standard", "name": "標準", "scope": "default", "builtin": true, "body": {"panels": [{}, {}]}},
            {"id": 7, "name": "わたしの", "scope": "me", "canEdit": true, "standard": true, "body": {"panels": [{}]}},
            {"id": 9, "name": "入れ替え", "scope": "all", "canEdit": true, "replaces": "b:line", "body": {"panels": []}}
        ]})
    }

    fn sets() -> Value {
        json!({"standardId": 3, "max": 12, "items": [{"id": 3, "name": "朝", "scope": "me", "canEdit": true, "body": {"items": ["7", "b:line"]}}]})
    }

    #[test]
    fn set_choice_follows_memo_then_star() {
        assert_eq!(set_id(&json!({}), &sets()), Some("3".into()));
        assert_eq!(set_id(&json!({"set": ""}), &sets()), None);
        assert_eq!(set_id(&json!({"set": 99}), &sets()), Some("3".into()));
        assert_eq!(set_id(&json!({"set": 3}), &sets()), Some("3".into()));
    }

    #[test]
    fn tabs_and_lines() {
        let l = list();
        let cur = by_id(&l, "b:standard");
        let bar = set_bar(&l, &sets(), Some("3"), cur).unwrap();
        // 入れ替えた物は組み込みの id でもタブに入る・いまの物がセットの外なら点線のタブ
        assert_eq!(
            bar.tabs.iter().map(|t| (t.name.as_str(), t.on, t.out)).collect::<Vec<_>>(),
            [("わたしの", false, false), ("入れ替え", false, false), ("標準", true, true)]
        );
        let p = board_pop(&l, &sets(), Some("3"), cur, "");
        assert_eq!(p.now_set, "朝");
        assert_eq!(p.boards.iter().map(|g| g.scope.as_str()).collect::<Vec<_>>(), ["me", "all", "default"]);
        // ★は効いている物だけ塗る・負けている★は白抜き
        assert_eq!(p.boards[0].rows[0].star, "☆");
        assert_eq!(p.boards[2].rows[0].star, "★ 最初に開く");
        assert!(p.boards[1].rows[0].inset && p.boards[1].rows[0].swap);
        assert_eq!(p.set_acts[0].key, "db-setin");
        // 組み込みは開発者なら外せる（確かめの段で字が替わる）
        let armed = board_pop(&l, &sets(), Some("3"), cur, "remove");
        assert_eq!(armed.acts.last().map(|b| b.label.as_str()), Some("もう一度押すと消えます"));
        let mine = board_pop(&l, &sets(), Some("3"), by_id(&l, "7"), "");
        assert_eq!(mine.set_for, "「わたしの」のタブ");
        assert_eq!(
            mine.set_acts.iter().map(|b| (b.key.as_str(), b.on)).take(2).collect::<Vec<_>>(),
            [("db-setmove=-1", false), ("db-setmove=1", true)]
        );
        assert_eq!(hidden_keys(&l, "me"), ["old"]);
    }

    #[test]
    fn set_save_starts_and_lists_scopes() {
        let (l, st) = (list(), sets());
        let v = save_open(&l, &st, Some("3"));
        assert_eq!((v.name.as_str(), v.scope.as_str(), v.std), ("朝 のコピー", "default", true));
        assert_eq!(save_open(&l, &st, None).name, "わたしのセット");
        // 全員の既定を書けない人は、自分だけで始まり、全員の既定の札は出さない
        let mut nl = l.clone();
        nl["canEditDefault"] = json!(false);
        assert_eq!(save_open(&nl, &st, None).scope, "me");
        assert_eq!(
            scope_opts(&nl, "me").iter().map(|o| (o.key.as_str(), o.ok, o.on)).collect::<Vec<_>>(),
            [("me", true, true), ("all", false, false)]
        );
        // 並べる物はいまのセットのタブ（名前は id がそのまま当たる物だけ）・セットが無ければいまの物
        let ss = set_save(&l, &st, Some("3"), None, &v);
        assert_eq!(ss.items, ["7", "b:line"]);
        assert_eq!(ss.note, "わたしの をタブに並べたセットを置きます");
        let one = set_save(&l, &st, None, l["items"].get(0), &v);
        assert_eq!((one.items.clone(), one.note.as_str()), (vec!["b:standard".to_string()], "標準 をタブに並べたセットを置きます"));
        assert_eq!(set_save(&l, &st, None, None, &v).note, "（ダッシュボードがありません） をタブに並べたセットを置きます");
    }
}

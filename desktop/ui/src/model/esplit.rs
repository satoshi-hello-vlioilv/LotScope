//! 組む所の ① データの下の設備の欄（設備の選び・並び・出し方とまとめ方）。今の画面の dashboard-editor.js の
//! equipHtml・eorderHtml・egroupHtml と、その操作（setEquips・data-de-eord・eomove・de-split・egsrc・eg*・eqput）。
//! 合わせた表・別のデータと合わせる・稼働の形の設備の欄は、その組み方を移す段（G2c-4 の後の小段）で足す。

use serde::Serialize;
use serde_json::{json, Value};

use super::vfilter::Val;

/// 出し方の札（鍵・名前・説明・絵の線。今の画面の SPLITS）。
pub const SPLITS: [(&str, &str, &str, &str); 4] = [
    (
        "series",
        "系列に分ける",
        "設備ごとの系列（グラフは設備ごとの色の棒・線、表は設備ごとの列）",
        "M3 16V9h2v7M7 16V6h2v10M11 16v-5h2v5M15 16V4h2v12",
    ),
    ("facet", "図を並べる", "設備ごとに小さな表・グラフを並べる（縦軸は同じ）", "M3 3h6v6H3zM11 3h6v6h-6zM3 11h6v6H3zM11 11h6v6h-6z"),
    ("sum", "合算", "選んだ設備（選ばなければすべて）を合わせて 1 つ", "M4 16V5h12v11"),
    ("group", "グループ合算", "グループ（このパネルで作る・マスタの設備グループ）ごとに合わせる", "M3 16V8h5v8M12 16V4h5v12M3 6h5M12 2h5"),
];
/// グループの決め方・グループに入らない設備（EG_SRCS・EG_RESTS）。
pub const EG_SRCS: [(&str, &str); 2] = [("panel", "このパネルで作る"), ("master", "設備グループのマスタ")];
/// 合わせた表の行のまとめ方（鍵・名前。egmode）。
pub const EG_MODES: [(&str, &str); 4] = [
    ("", "まとめない（1 台ずつ）"),
    ("sum", "選んだ設備を合算して 1 つに"),
    ("panel", "このパネルでグループを作って合算"),
    ("master", "設備グループのマスタから合算"),
];
pub const EG_RESTS: [(&str, &str); 3] = [("keep", "そのまま 1 台ずつ出す"), ("other", "「その他の設備」にまとめる"), ("hide", "出さない")];
/// 並びの札（決まった順・手で並べる）。
pub const EORDS: [(&str, &str, &str); 2] = [
    ("", "決まった順", "作業実績の設備の並び（マスタ管理で決めた順）・データ元は名前の順"),
    ("hand", "手で並べる", "設備の順を ⋮⋮ を引くか ↑↓ で決めます（表・グラフ・系列・ガントの行・ABC の設備）"),
];
/// チェックの並びに出す数の上限（MAX_SHOW）。
const MAX_SHOW: usize = 300;
/// 並べる設備がこの数を超えると 2 段組み（is-many）。
pub const EO_MANY: usize = 12;
/// このパネルで作るグループの数の上限（名前の欄の数。設備 1 台ずつのグループより多くは要らない）。
pub const EG_MAX: usize = 16;
/// 名前の欄の長さの上限（maxlength）。
pub const NAME_MAX: usize = 40;

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

fn arr(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or(&[])
}

fn strs(v: &Value) -> Vec<String> {
    arr(v).iter().filter_map(Value::as_str).map(str::to_string).collect()
}

/// 設備の欄の読んだ物（設備の候補〈期間・条件の件数つき〉と、並べる設備〈期間・条件で絞らないその元のすべて〉）と開いているか。
/// 鍵（key・all_key）は、読んだときの元・期間・条件（読み直すかを決める。eqKey・eoKey）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EqState {
    pub open: bool,
    pub items: Option<Vec<Val>>,
    pub key: String,
    pub all: Option<Vec<String>>,
    pub all_key: String,
    /// 問い合わせを送った鍵（答えを待つ間に同じ物を 2 度送らない）
    pub asked: String,
    pub asked_all: String,
}

impl EqState {
    /// 設備の候補を読む鍵（loadEquips: 元・設備・条件・期間）。
    pub fn items_key(p: &Value) -> String {
        json!([p["source"], s(p, "equip"), if p["filters"].is_array() { p["filters"].clone() } else { json!([]) }, p["period"]]).to_string()
    }

    /// 並べる設備を読む鍵（loadEoAll: 元・設備）。
    pub fn all_key(p: &Value) -> String {
        json!([p["source"], s(p, "equip")]).to_string()
    }

    /// 設備の候補を読むか（開いている・このパネルでグループを作る形で、まだ読んでいない〈鍵が替わった〉）。
    pub fn want_items(&self, p: &Value) -> bool {
        let k = Self::items_key(p);
        (self.open || s(&p["egroup"], "mode") == "panel") && !(self.items.is_some() && self.key == k) && self.asked != k
    }

    /// 並べる設備を読むか（手で並べていて、まだ読んでいない）。
    pub fn want_all(&self, p: &Value) -> bool {
        let k = Self::all_key(p);
        !arr(&p["eorder"]).is_empty() && !(self.all.is_some() && self.all_key == k) && self.asked_all != k
    }

    /// 手で並べるを選んだとき（並べる設備がまだ無ければ読む。今の画面の loadEoAll の後に並べる）。
    pub fn need_all(&self, p: &Value) -> bool {
        self.all_now(p).is_none() && self.asked_all != Self::all_key(p)
    }

    /// 並べる設備を数える問い合わせ（期間・条件で絞らない。今の画面の loadEoAll）。
    pub fn all_ask(p: &Value) -> Value {
        super::dfilter::equip_asks(&json!({"source": p["source"], "equip": s(p, "equip"), "calc": p["calc"]})).1
    }

    /// 読んだ候補を当てる（読んでいる間に元・期間・条件が替わっていたら捨てる）。
    pub fn take_items(&mut self, p: &Value, key: &str, items: Vec<Val>) {
        if Self::items_key(p) == key {
            self.key = key.to_string();
            self.items = Some(items);
        }
    }

    pub fn take_all(&mut self, p: &Value, key: &str, all: Vec<String>) {
        if Self::all_key(p) == key {
            self.all_key = key.to_string();
            self.all = Some(all);
        }
    }

    /// 元を替えたとき（setSource: 並べる設備は元ごと・選ぶ欄は閉じる）。
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// 読んだ候補（鍵が今の組みと同じときだけ）。
    pub fn items_now(&self, p: &Value) -> Option<&[Val]> {
        self.items.as_deref().filter(|_| self.key == Self::items_key(p))
    }

    pub fn all_now(&self, p: &Value) -> Option<&[String]> {
        self.all.as_deref().filter(|_| self.all_key == Self::all_key(p))
    }
}

/// いまの出し方（サーバーの dashboard.split_of と同じ決め方）。
pub fn split_of(p: &Value) -> &str {
    match s(&p["egroup"], "mode") {
        "sum" => "sum",
        "panel" | "master" => "group",
        _ if !s(p, "esplit").is_empty() => s(p, "esplit"),
        _ if arr(&p["equips"]).len() >= 2 => "series",
        _ => "sum",
    }
}

/// 選んだ設備の字（eqText: 無ければ「すべての設備」・4 台からは「ほか n」）。
pub fn eq_text(list: &[String]) -> String {
    if list.is_empty() {
        return "すべての設備".into();
    }
    let head = list.iter().take(3).cloned().collect::<Vec<_>>().join("・");
    if list.len() > 3 {
        format!("{head} ほか {}", list.len() - 3)
    } else {
        head
    }
}

/// 並べる設備（選んだ設備か、その元のすべての設備）を、いまの手で並べた順に（eorderKeys。並びに無い設備は元の順で後ろ）。
pub fn eorder_keys(p: &Value, all: Option<&[String]>) -> Vec<String> {
    let picked = strs(&p["equips"]);
    let base = if picked.is_empty() { all.map(<[String]>::to_vec).unwrap_or_default() } else { picked };
    let eo = strs(&p["eorder"]);
    let at = |n: &str| eo.iter().position(|x| x == n);
    let mut v: Vec<(usize, String)> = base.into_iter().enumerate().map(|(i, n)| (at(&n).unwrap_or(1_000_000 + i), n)).collect();
    v.sort_by_key(|x| x.0);
    v.into_iter().map(|x| x.1).collect()
}

fn rule_text(r: &Value) -> String {
    let w = match s(r, "op") {
        "prefix" => "で始まる",
        "suffix" => "で終わる",
        "contains" => "を含む",
        "equals" => "と同じ",
        "regex" => "に当たる",
        _ => "",
    };
    format!("「{}」{w}", s(r, "value"))
}

/* ---- 見せる値 ---- */

/// チェックの並びの 1 つ（値・字・件数の字・選んでいるか）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CkItem {
    pub value: String,
    pub label: String,
    pub n: String,
    pub on: bool,
}

/// 設備を選ぶ行（ボタンの字・選んでいるか・開いているか）と、開いているときのチェックの並び（読んでいる間は None）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct EqPick {
    pub text: String,
    pub on: bool,
    pub open: bool,
    pub items: Option<Vec<CkItem>>,
    /// 選んでいる数（0 は「すべての設備」）・出しきれなかった数
    pub picked: usize,
    pub more: usize,
}

/// 並びの行（手で並べるか・添え書き）と、手で並べているときの並び（読んでいる間は None）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct EqOrder {
    pub hand: bool,
    pub hint: String,
    pub keys: Option<Vec<String>>,
}

/// 出し方の札（鍵・名前・説明・絵の線・いまの出し方か）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SplitChip {
    pub key: String,
    pub name: String,
    pub tip: String,
    pub ico: String,
    pub on: bool,
}

/// このパネルで作るグループ 1 つ（名前・空のときの字・設備の札〈名前・入っているか・ほかのグループにも入っている知らせ〉）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct EgGroup {
    pub name: String,
    pub ph: String,
    pub members: Vec<(String, bool, String)>,
}

/// マスタのまとめ方（選べる名前・いまの名前・その中身〈グループの名前・設備と決まりの字〉）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct EgMaster {
    pub sets: Vec<String>,
    pub cur: String,
    pub prev: Vec<(String, String)>,
}

/// 出し方の行。設備を行・列に置いていれば、その知らせだけ（placed）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct EqSplit {
    /// 合わせた表の行のまとめ方の字（表では札の代わりに選ぶ欄で出す）
    pub mode: Option<String>,
    pub placed: String,
    pub chips: Vec<SplitChip>,
    pub why: String,
    /// グループの決め方（グループ合算のとき。panel・master）
    pub src: Option<String>,
    /// 合算の名前と添え書き（合算のとき）
    pub sum: Option<(String, String)>,
    /// このパネルで作るグループと、設備をまだ数えているか
    pub groups: Option<Vec<EgGroup>>,
    pub counting: bool,
    pub master: Option<EgMaster>,
    /// グループに入らない設備（グループ合算のとき）
    pub rest: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct EqVm {
    pub pick: Option<EqPick>,
    pub order: Option<EqOrder>,
    pub split: Option<EqSplit>,
}

/// 設備の欄の見せる値。can: その元に設備がある（作業実績・設備のあるデータ元）。sets: マスタの設備グループ（egroupSets）。
pub fn eq_vm(p: &Value, can: bool, st: &EqState, sets: &[Value]) -> EqVm {
    if !can {
        return EqVm::default();
    }
    let list = strs(&p["equips"]);
    let items = st.items_now(p);
    let pick = EqPick {
        text: eq_text(&list),
        on: !list.is_empty(),
        open: st.open,
        items: (st.open).then_some(items).flatten().map(|it| {
            it.iter()
                .take(MAX_SHOW)
                .map(|x| CkItem {
                    value: x.value.clone(),
                    label: x.label.clone(),
                    n: x.count.map(|n| format!("{}件", super::fmt::num(n as f64))).unwrap_or_default(),
                    on: list.contains(&x.value),
                })
                .collect()
        }),
        picked: list.len(),
        more: items.map(|it| it.len().saturating_sub(MAX_SHOW)).unwrap_or(0),
    };
    let hand = !arr(&p["eorder"]).is_empty();
    let ops = super::compose::OPS_KINDS.contains(&s(p, "visual"));
    let order = EqOrder {
        hand,
        hint: if ops {
            // 稼働の形は値で並べない: 何の順になるかを言う
            match s(p, "visual") {
                "gantt" => "ガントの行の順",
                "lotgantt" => "工程の段の順（決まった順は流れの順）",
                _ => "設備の札の順",
            }
        } else if hand {
            "値の大きい順にしていれば、そちらが先です"
        } else {
            "設備の段・系列の順"
        }
        .into(),
        // 並べる設備がまだ無い（数えている）間は None（今の画面は「設備を数えています…」）
        keys: if hand { Some(eorder_keys(p, st.all_now(p))).filter(|k| !k.is_empty()) } else { None },
    };
    // 合わせた表の並びは、行の並びの欄で決める
    let order = (s(p, "visual") != "board").then_some(order);
    EqVm { pick: Some(pick), order, split: (!ops).then(|| split_vm(p, &list, items, sets)) }
}

fn split_vm(p: &Value, list: &[String], items: Option<&[Val]>, sets: &[Value]) -> EqSplit {
    let body = &p["body"];
    // 合わせた表の行は設備と決まっている（置いた所の知らせは要らない）
    let board = s(p, "visual") == "board";
    let placed = ["rows", "cols"]
        .iter()
        .filter(|_| !board)
        .find_map(|r| arr(&body[*r]).iter().find(|d| matches!(s(d, "column"), "@equip" | "@egroup")).map(|d| (*r, d)));
    if let Some((role, d)) = placed {
        let at = if role == "rows" { "行" } else { "列" };
        return EqSplit {
            mode: None,
            placed: format!("設備は「{at}」に置いています（{}ごとに出ます）", super::compose::dim_label(d)),
            chips: Vec::new(),
            why: String::new(),
            src: None,
            sum: None,
            groups: None,
            counting: false,
            master: None,
            rest: None,
        };
    }
    let eg = &p["egroup"];
    let mode = s(eg, "mode");
    let cur = split_of(p);
    let chips = SPLITS
        .iter()
        .filter(|_| !board)
        .map(|(k, n, tip, ico)| SplitChip {
            key: k.to_string(),
            name: n.to_string(),
            tip: tip.to_string(),
            ico: ico.to_string(),
            on: cur == *k,
        })
        .collect();
    let why = SPLITS.iter().find(|x| !board && x.0 == cur).map(|x| x.2).unwrap_or("").to_string();
    let groups = (mode == "panel").then(|| {
        let all: Vec<String> = items.map(|it| it.iter().map(|x| x.value.clone()).collect()).unwrap_or_default();
        let gs = arr(&eg["groups"]);
        // 設備が先に入ったグループ（先のグループで数える）
        let first = |n: &str| gs.iter().position(|g| strs(&g["members"]).iter().any(|m| m == n));
        gs.iter()
            .enumerate()
            .map(|(k, g)| {
                let mem = strs(&g["members"]);
                let names = if all.is_empty() { mem.clone() } else { all.clone() };
                EgGroup {
                    name: s(g, "name").to_string(),
                    ph: format!("グループ {}", k + 1),
                    members: names
                        .into_iter()
                        .map(|n| {
                            let on = mem.contains(&n);
                            let title = match first(&n) {
                                Some(j) if j != k => format!("グループ {} にも入っています（先のグループで数えます）", j + 1),
                                _ => String::new(),
                            };
                            (n, on, title)
                        })
                        .collect(),
                }
            })
            .collect()
    });
    let master = (mode == "master").then(|| {
        let cur_set = s(eg, "set");
        let prev = sets
            .iter()
            .find(|x| s(x, "name") == cur_set)
            .map(|x| {
                arr(&x["groups"])
                    .iter()
                    .map(|g| {
                        let parts: Vec<String> = strs(&g["equipment"]).into_iter().chain(arr(&g["rules"]).iter().map(rule_text)).collect();
                        (s(g, "name").to_string(), parts.join("・"))
                    })
                    .collect()
            })
            .unwrap_or_default();
        EgMaster { sets: sets.iter().map(|x| s(x, "name").to_string()).collect(), cur: cur_set.to_string(), prev }
    });
    EqSplit {
        mode: board.then(|| EG_MODES.iter().find(|x| x.0 == mode).unwrap_or(&EG_MODES[0]).1.to_string()),
        placed: String::new(),
        chips,
        why,
        src: (!board && cur == "group").then(|| mode.to_string()),
        sum: (mode == "sum").then(|| (s(eg, "name").to_string(), format!("{}を 1 つの行（値）にします", eq_text(list)))),
        counting: mode == "panel" && items.is_none(),
        groups,
        master,
        rest: matches!(mode, "panel" | "master").then(|| {
            let r = s(eg, "rest");
            EG_RESTS.iter().find(|x| x.0 == r).unwrap_or(&EG_RESTS[0]).1.to_string()
        }),
    }
}

/* ---- 操作（どれも組みの p を直す。今の画面の操作と同じ） ---- */

fn obj(p: &mut Value) -> &mut serde_json::Map<String, Value> {
    if !p.is_object() {
        *p = json!({});
    }
    p.as_object_mut().expect("組み")
}

fn first_set(sets: &[Value]) -> String {
    sets.first().map(|x| s(x, "name").to_string()).unwrap_or_default()
}

/// 選ぶ設備を決める（setEquips。空はすべて＝書かない）。
pub fn set_equips(p: &mut Value, list: Vec<String>) {
    if list.is_empty() {
        obj(p).remove("equips");
    } else {
        p["equips"] = json!(list);
    }
}

/// 設備を 1 つ選ぶ／外す（チェックの並び）。並びは候補の順にそろえる。
pub fn toggle_equip(p: &mut Value, items: &[Val], value: &str) {
    let mut set = strs(&p["equips"]);
    if let Some(i) = set.iter().position(|x| x == value) {
        set.remove(i);
    } else {
        set.push(value.to_string());
    }
    set_equips(p, items.iter().map(|i| i.value.clone()).filter(|v| set.contains(v)).collect());
}

/// 出し方を決める（data-de-split）→ 設備の候補を読むか（グループ合算にしたとき）。
pub fn set_split(p: &mut Value, v: &str, sets: &[Value]) -> bool {
    let eg = p["egroup"].clone();
    let mode = s(&eg, "mode");
    match v {
        "sum" => {
            let mut n = json!({"mode": "sum", "rest": "keep"});
            if mode == "sum" && !eg["name"].is_null() {
                n["name"] = eg["name"].clone();
            }
            p["egroup"] = n;
            obj(p).remove("esplit");
            false
        }
        "group" => {
            if !matches!(mode, "panel" | "master") {
                p["egroup"] = json!({"mode": if sets.is_empty() { "panel" } else { "master" }, "rest": "keep", "set": first_set(sets),
                    "groups": [{"name": "グループ 1", "members": []}]});
            }
            obj(p).remove("esplit");
            true
        }
        _ => {
            obj(p).remove("egroup");
            p["esplit"] = json!(v);
            false
        }
    }
}

/// グループの決め方（data-de-egsrc: panel・master）→ 設備の候補を読むか。
pub fn set_egsrc(p: &mut Value, v: &str, sets: &[Value]) -> bool {
    let eg = &mut p["egroup"];
    eg["mode"] = json!(v);
    if v == "panel" && arr(&eg["groups"]).is_empty() {
        eg["groups"] = json!([{"name": "グループ 1", "members": []}]);
    }
    if v == "master" && s(eg, "set").is_empty() {
        eg["set"] = json!(first_set(sets));
    }
    v == "panel"
}

/// 合算の名前・グループの名前（空のグループ名は「グループ k+1」）・マスタのまとめ方・グループに入らない設備。
pub fn set_egname(p: &mut Value, v: &str) {
    p["egroup"]["name"] = json!(clip(v));
}

pub fn set_eggname(p: &mut Value, k: usize, v: &str) {
    let n = clip(v);
    if let Some(g) = p["egroup"]["groups"].get_mut(k) {
        g["name"] = json!(if n.is_empty() { format!("グループ {}", k + 1) } else { n });
    }
}

pub fn set_egset(p: &mut Value, v: &str) {
    p["egroup"]["set"] = json!(v);
}

pub fn set_egrest(p: &mut Value, v: &str) {
    p["egroup"]["rest"] = json!(v);
}

fn clip(v: &str) -> String {
    v.trim().chars().take(NAME_MAX).collect()
}

/// グループを足す・外す・設備を入れる／外す（data-de-egadd・egdel・egm）。
pub fn eg_add(p: &mut Value) -> Result<(), String> {
    let n = arr(&p["egroup"]["groups"]).len();
    if n >= EG_MAX {
        return Err(format!("グループは {EG_MAX} までです"));
    }
    if !p["egroup"]["groups"].is_array() {
        p["egroup"]["groups"] = json!([]);
    }
    if let Some(a) = p["egroup"]["groups"].as_array_mut() {
        a.push(json!({"name": format!("グループ {}", n + 1), "members": []}));
    }
    Ok(())
}

pub fn eg_del(p: &mut Value, k: usize) {
    if let Some(a) = p["egroup"]["groups"].as_array_mut().filter(|a| k < a.len()) {
        a.remove(k);
    }
}

pub fn eg_member(p: &mut Value, k: usize, n: &str) {
    let Some(g) = p["egroup"]["groups"].get_mut(k) else { return };
    let mut m = strs(&g["members"]);
    if let Some(i) = m.iter().position(|x| x == n) {
        m.remove(i);
    } else {
        m.push(n.to_string());
    }
    g["members"] = json!(m);
}

/// 並び（data-de-eord）: 手で並べる＝いまの並びから始める。→ 並べる設備が無いときの知らせ。
pub fn set_eord(p: &mut Value, hand: bool, all: Option<&[String]>) -> Option<&'static str> {
    if !hand {
        obj(p).remove("eorder");
        return None;
    }
    let ks = eorder_keys(p, all);
    let none = ks.is_empty();
    p["eorder"] = json!(ks);
    none.then_some("並べる設備がありません")
}

/// 並べた設備を 1 つ前・後ろへ（data-de-eomove）。端を越えるなら何もしない。→ 動かしたか。
pub fn eo_move(p: &mut Value, all: Option<&[String]>, i: usize, d: i64) -> bool {
    let mut ks = eorder_keys(p, all);
    let j = i as i64 + d;
    if i >= ks.len() || j < 0 || j as usize >= ks.len() {
        return false;
    }
    let x = ks.remove(i);
    ks.insert(j as usize, x);
    p["eorder"] = json!(ks);
    true
}

/// 引いて置く（⋮⋮）: name をほかの札の並びの to 番目の前へ。→ 動いたか（同じ所なら書かない）。
pub fn eo_drop(p: &mut Value, all: Option<&[String]>, name: &str, to: usize) -> bool {
    let mut ks = eorder_keys(p, all);
    let Some(from) = ks.iter().position(|x| x == name) else { return false };
    ks.remove(from);
    let to = to.min(ks.len());
    ks.insert(to, name.to_string());
    if to == from {
        return false;
    }
    p["eorder"] = json!(ks);
    true
}

/// 並びの ⋮⋮ を引いている物（今の画面の eoDragStart の ed8）。from は引いている設備の番号・to は入る所（引いている札を除いた並びの番号。外なら None）。
#[derive(Clone, Debug, PartialEq)]
pub struct EoDrag {
    pub what: EoWhat,
    pub name: String,
    pub from: usize,
    pub start: (f32, f32),
    pub at: (f32, f32),
    /// 5px 動いて引き始めたか（押しただけ・少しぶれた押下は引かない）
    pub on: bool,
    pub to: Option<usize>,
}

/// 引いて並べる物: 設備の並び・合わせた表の行（同じグループの札の鍵）・行のグループ（見出しの名前。「グループなし」は入れない）。
#[derive(Clone, Debug, PartialEq)]
pub enum EoWhat {
    Equip,
    Row(Vec<String>),
    Group(Vec<String>),
}

impl EoWhat {
    pub fn key(&self) -> &'static str {
        match self {
            Self::Equip => "eq",
            Self::Row(_) => "row",
            Self::Group(_) => "grp",
        }
    }
}

/// 引き始める指の動き（px）。
pub const EO_START: f32 = 5.;

impl EoDrag {
    pub fn new(name: &str, from: usize, what: EoWhat, x: f32, y: f32) -> Self {
        Self { what, name: name.to_string(), from, start: (x, y), at: (x, y), on: false, to: None }
    }

    /// 指が動いた。rows は並びの札の置き場（左・上・幅・高さ。並びの順）、list は表の置き場。→ 描き直しが要るか。
    pub fn moved(&mut self, x: f32, y: f32, rows: &[(f32, f32, f32, f32)], list: Option<(f32, f32, f32, f32)>) -> bool {
        self.at = (x, y);
        if !self.on {
            if (x - self.start.0).hypot(y - self.start.1) < EO_START {
                return false;
            }
            self.on = true;
        }
        // 表の外へ大きく出たら入れない（左右 40px・上下 20px までは表の内とみる）
        let inside = list.is_some_and(|(l, t, w, h)| x >= l - 40. && x <= l + w + 40. && y >= t - 20. && y <= t + h + 20.);
        self.to = inside.then(|| eo_index(rows, self.from, x, y));
        true
    }
}

/// 入る所: 指にいちばん近い札（横は札の外への距離・縦は札の真ん中からの距離）の、真ん中より上ならその前・下なら後ろ
/// （2 段組みでも同じ決まり。番号は引いている札を除いた並びで数える。今の画面の eoDragStart の move）。
pub fn eo_index(rows: &[(f32, f32, f32, f32)], from: usize, x: f32, y: f32) -> usize {
    let items: Vec<_> = rows.iter().enumerate().filter(|(k, _)| *k != from).map(|(_, r)| *r).collect();
    let (mut i, mut best) = (items.len(), f32::INFINITY);
    for (k, &(l, t, w, h)) in items.iter().enumerate() {
        let cy = t + h / 2.;
        let d = (l - x).max(0.).max(x - (l + w)).hypot(y - cy);
        if d < best {
            best = d;
            i = if y < cy { k } else { k + 1 };
        }
    }
    i
}

/// 入る所の線（左・上・幅。引いている札を除いた並びの to 番目の札の上の縁、終わりなら最後の札の下の縁。今の画面の line）。
pub fn eo_line(rows: &[(f32, f32, f32, f32)], from: usize, to: usize) -> Option<(f32, f32, f32)> {
    let items: Vec<_> = rows.iter().enumerate().filter(|(k, _)| *k != from).map(|(_, r)| *r).collect();
    match items.get(to) {
        Some(&(l, t, w, _)) => Some((l, t - 2., w)),
        None => items.last().map(|&(l, t, w, h)| (l, t + h, w)),
    }
}

/// 設備を行・列の段の頭に置く（data-de-eqput。要望 2）。数字の形は、行なら縦棒・列なら形なしに。→ 置けないときの知らせ。
pub fn eq_put(p: &mut Value, role: &str, max_dims: usize) -> Result<(), String> {
    let other = if role == "rows" { "cols" } else { "rows" };
    if arr(&p["body"][role]).len() >= max_dims {
        return Err(format!("{}の段は {max_dims} つまでです", if role == "rows" { "行" } else { "列" }));
    }
    let keep = |v: &Value| -> Vec<Value> { arr(v).iter().filter(|d| s(d, "column") != "@equip").cloned().collect() };
    p["body"][other] = json!(keep(&p["body"][other]));
    let mut mine = vec![json!({"column": "@equip", "part": ""})];
    mine.extend(keep(&p["body"][role]));
    p["body"][role] = json!(mine);
    if s(p, "visual") == "kpi" {
        p["visual"] = json!(if role == "rows" { "column" } else { "none" });
    }
    obj(p).remove("esplit");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(n: &str, c: i64) -> Val {
        Val { value: n.into(), label: n.into(), count: Some(c) }
    }

    fn sets() -> Vec<Value> {
        vec![
            json!({"name": "ライン別", "groups": [{"name": "CR ライン", "equipment": ["CR1", "CR2"], "rules": [{"op": "prefix", "value": "L-"}]}]}),
        ]
    }

    #[test]
    fn split_of_follows_the_server() {
        assert_eq!(split_of(&json!({})), "sum", "選ばなければ合算");
        assert_eq!(split_of(&json!({"equips": ["A", "B"]})), "series", "2 台からは系列");
        assert_eq!(split_of(&json!({"equips": ["A", "B"], "esplit": "facet"})), "facet");
        assert_eq!(split_of(&json!({"esplit": "facet", "egroup": {"mode": "sum"}})), "sum", "まとめ方が先");
        assert_eq!(split_of(&json!({"egroup": {"mode": "master"}})), "group");
        assert_eq!(split_of(&json!({"egroup": {"mode": "panel"}, "esplit": "series"})), "group");
    }

    #[test]
    fn eq_text_and_order_keys() {
        assert_eq!(eq_text(&[]), "すべての設備");
        let four: Vec<String> = ["A", "B", "C", "D"].map(String::from).to_vec();
        assert_eq!(eq_text(&four[..3]), "A・B・C");
        assert_eq!(eq_text(&four), "A・B・C ほか 1");
        let all: Vec<String> = ["A", "B", "C", "D"].map(String::from).to_vec();
        // 並びに書いた設備が先（書いた順）・書いていない設備は元の順で後ろ
        let p = json!({"eorder": ["C", "A"]});
        assert_eq!(eorder_keys(&p, Some(&all)), ["C", "A", "B", "D"]);
        // 選んだ設備があれば、それだけを並べる
        let p = json!({"eorder": ["C", "A"], "equips": ["D", "A"]});
        assert_eq!(eorder_keys(&p, Some(&all)), ["A", "D"]);
    }

    #[test]
    fn vm_pick_order_and_split() {
        let mut st = EqState::default();
        let p = json!({"source": "work", "equips": ["CR1", "CR2"], "body": {"rows": [{"column": "@workday"}], "cols": []}});
        assert_eq!(eq_vm(&p, false, &st, &[]), EqVm::default(), "設備の無い元は出さない");
        let x = eq_vm(&p, true, &st, &[]);
        let pk = x.pick.unwrap();
        assert_eq!((pk.text.as_str(), pk.on, pk.open, pk.items.is_none()), ("CR1・CR2", true, false, true));
        st.open = true;
        let key = EqState::items_key(&p);
        st.take_items(&p, &key, vec![v("CR1", 1200), v("CR2", 3), v("L-1", 0)]);
        let pk = eq_vm(&p, true, &st, &[]).pick.unwrap();
        let items = pk.items.unwrap();
        assert_eq!(
            items.iter().map(|i| (i.label.as_str(), i.n.as_str(), i.on)).collect::<Vec<_>>(),
            [("CR1", "1,200件", true), ("CR2", "3件", true), ("L-1", "0件", false)]
        );
        // 期間を替えると、読んだ候補は古い（読んでいる形に戻る）
        let mut q = p.clone();
        q["period"] = json!({"kind": "today"});
        assert!(eq_vm(&q, true, &st, &[]).pick.unwrap().items.is_none() && st.want_items(&q));
        let x = eq_vm(&p, true, &st, &[]);
        let sp = x.split.unwrap();
        assert_eq!(sp.chips.iter().filter(|c| c.on).map(|c| c.key.as_str()).collect::<Vec<_>>(), ["series"]);
        assert_eq!(sp.why, SPLITS[0].2);
        assert_eq!(x.order.unwrap(), EqOrder { hand: false, hint: "設備の段・系列の順".into(), keys: None });
        // 設備を行に置いていれば、出し方の札の代わりにその知らせ
        let p = json!({"source": "work", "body": {"rows": [], "cols": [{"column": "@egroup", "part": "ライン別"}]}});
        let sp = eq_vm(&p, true, &st, &[]).split.unwrap();
        assert!(sp.chips.is_empty() && sp.placed == "設備は「列」に置いています（設備グループごとに出ます）");
    }

    #[test]
    fn vm_groups_sum_and_master() {
        let mut st = EqState::default();
        let mut p = json!({"source": "work", "body": {"rows": [], "cols": []}});
        // グループ合算: マスタがあればマスタから・無ければこのパネルで作る
        assert!(set_split(&mut p, "group", &sets()));
        assert_eq!((s(&p["egroup"], "mode"), s(&p["egroup"], "set")), ("master", "ライン別"));
        let sp = eq_vm(&p, true, &st, &sets()).split.unwrap();
        assert_eq!(sp.src.as_deref(), Some("master"));
        assert_eq!(sp.master.unwrap().prev, [("CR ライン".to_string(), "CR1・CR2・「L-」で始まる".to_string())]);
        assert_eq!(sp.rest.as_deref(), Some("そのまま 1 台ずつ出す"));
        assert!(set_egsrc(&mut p, "panel", &sets()));
        let sp = eq_vm(&p, true, &st, &sets()).split.unwrap();
        assert!(sp.counting, "設備を数えている間");
        assert_eq!(sp.groups.as_ref().unwrap()[0].members, Vec::<(String, bool, String)>::new());
        let key = EqState::items_key(&p);
        st.take_items(&p, &key, vec![v("CR1", 1), v("CR2", 1)]);
        eg_member(&mut p, 0, "CR1");
        eg_add(&mut p).unwrap();
        eg_member(&mut p, 1, "CR1");
        let gs = eq_vm(&p, true, &st, &sets()).split.unwrap().groups.unwrap();
        assert_eq!(gs[1].name, "グループ 2");
        assert_eq!(gs[0].members[0], ("CR1".to_string(), true, String::new()));
        assert_eq!(gs[1].members[0], ("CR1".to_string(), true, "グループ 1 にも入っています（先のグループで数えます）".to_string()));
        eg_del(&mut p, 0);
        assert_eq!(arr(&p["egroup"]["groups"]).len(), 1);
        set_eggname(&mut p, 0, "  ");
        assert_eq!(p["egroup"]["groups"][0]["name"], "グループ 1", "空の名前は番号の名前");
        // 合算: 名前は前の合算の名前だけ持ち越す
        p["equips"] = json!(["CR1"]);
        assert!(!set_split(&mut p, "sum", &sets()));
        assert!(p["egroup"]["name"].is_null() && p.get("esplit").is_none());
        set_egname(&mut p, "主ライン");
        set_split(&mut p, "sum", &sets());
        assert_eq!(eq_vm(&p, true, &st, &sets()).split.unwrap().sum, Some(("主ライン".into(), "CR1を 1 つの行（値）にします".into())));
        // 系列・図を並べる: まとめ方を消して esplit
        set_split(&mut p, "facet", &sets());
        assert!(p.get("egroup").is_none() && p["esplit"] == "facet");
    }

    #[test]
    fn hand_order_and_put() {
        let all: Vec<String> = ["A", "B", "C"].map(String::from).to_vec();
        let mut p = json!({"source": "work", "visual": "kpi", "esplit": "facet", "body": {"rows": [{"column": "作業日"}], "cols": [{"column": "@equip"}]}});
        assert_eq!(set_eord(&mut p, true, Some(&[])), Some("並べる設備がありません"));
        assert_eq!(set_eord(&mut p, true, Some(&all)), None);
        assert_eq!(p["eorder"], json!(["A", "B", "C"]));
        assert!(!eo_move(&mut p, Some(&all), 0, -1), "端は越えない");
        assert!(eo_move(&mut p, Some(&all), 0, 1));
        assert_eq!(p["eorder"], json!(["B", "A", "C"]));
        assert!(eo_drop(&mut p, Some(&all), "C", 0));
        assert_eq!(p["eorder"], json!(["C", "B", "A"]));
        assert!(!eo_drop(&mut p, Some(&all), "C", 0), "同じ所");
        set_eord(&mut p, false, Some(&all));
        assert!(p.get("eorder").is_none());
        // 行に置く: 列の設備は外し、行の頭に。数字の形は縦棒に
        eq_put(&mut p, "rows", 3).unwrap();
        assert_eq!(p["body"]["rows"], json!([{"column": "@equip", "part": ""}, {"column": "作業日"}]));
        assert_eq!((p["body"]["cols"].clone(), p["visual"].clone(), p.get("esplit").is_none()), (json!([]), json!("column"), true));
        p["body"]["cols"] = json!([{"column": "a"}, {"column": "b"}, {"column": "c"}]);
        assert_eq!(eq_put(&mut p, "cols", 3), Err("列の段は 3 つまでです".into()));
        // 数字の形で列に置く: 形なし（表だけ）に
        let mut k = json!({"visual": "kpi", "body": {"rows": [], "cols": []}});
        eq_put(&mut k, "cols", 3).unwrap();
        assert_eq!((k["body"]["cols"][0]["column"].clone(), k["visual"].clone()), (json!("@equip"), json!("none")));
    }

    /// ⋮⋮ を引く: 5px 動くまでは引かない・いちばん近い札の真ん中より上ならその前・表の外では入れない・入る所の線（今の画面の eoDragStart）。
    #[test]
    fn eo_drag_rule() {
        // 1 段組みの 3 つの札（幅 300・高さ 26）
        let rows: Vec<_> = (0..3).map(|i| (10., 100. + 26. * i as f32, 300., 26.)).collect();
        let list = Some((10., 100., 300., 78.));
        let mut d = EoDrag::new("A", 0, EoWhat::Equip, 50., 113.);
        assert!(!d.moved(52., 115., &rows, list), "5px 未満は引かない");
        assert!(!d.on && d.to.is_none());
        // B の真ん中（139）より下 → B の後ろ（A を除いた並びの 1）
        assert!(d.moved(50., 145., &rows, list));
        assert_eq!(d.to, Some(1));
        // C の真ん中（165）より下 → 終わり（2）。線は最後の札の下の縁
        d.moved(50., 170., &rows, list);
        assert_eq!(d.to, Some(2));
        assert_eq!(eo_line(&rows, 0, 2), Some((10., 178., 300.)));
        // B の真ん中より上 → B の前（0）。線は B の上の縁 − 2
        d.moved(50., 130., &rows, list);
        assert_eq!(d.to, Some(0));
        assert_eq!(eo_line(&rows, 0, 0), Some((10., 124., 300.)));
        // 表の外（下へ 20px より先）→ 入れない
        d.moved(50., 200., &rows, list);
        assert_eq!(d.to, None);
        // 2 段組み: 右の段の札に近ければ、その札で決める（横は札の外への距離）
        let two = vec![(0., 0., 100., 26.), (0., 26., 100., 26.), (110., 0., 100., 26.), (110., 26., 100., 26.)];
        assert_eq!(eo_index(&two, 0, 160., 30.), 2, "右の段の 2 つ目の真ん中（39）より上 → その前（A を除くと 2）");
        assert_eq!(eo_index(&two, 3, 160., 5.), 2, "右の段の 1 つ目の真ん中より上 → その前");
    }

    /// グループは 16 まで（GPUI の打つ欄の数。今の画面は上限なし: GPUI_PLAN 段 G2c-4a）・足した名前は「グループ n」。
    #[test]
    fn eg_add_caps_at_the_fields() {
        let mut p = json!({"egroup": {"mode": "panel"}});
        for _ in 0..EG_MAX {
            eg_add(&mut p).unwrap();
        }
        assert_eq!(arr(&p["egroup"]["groups"]).len(), EG_MAX);
        assert_eq!(p["egroup"]["groups"][EG_MAX - 1]["name"], json!(format!("グループ {EG_MAX}")));
        assert_eq!(eg_add(&mut p), Err(format!("グループは {EG_MAX} までです")));
        assert_eq!(arr(&p["egroup"]["groups"]).len(), EG_MAX, "上限では足さない");
    }

    /// 読むか: 開いた・このパネルで作るときだけ候補を読む・読んでいる間は二度読まない・鍵が替われば読み直す・古い答えは捨てる。
    #[test]
    fn eq_state_reads_once_per_key() {
        let mut st = EqState::default();
        let mut p = json!({"source": "work", "period": {"kind": "yesterday"}});
        assert!(!st.want_items(&p), "閉じていれば読まない");
        st.open = true;
        assert!(st.want_items(&p));
        let k = EqState::items_key(&p);
        st.asked = k.clone();
        assert!(!st.want_items(&p), "読んでいる間は二度読まない");
        p["period"] = json!({"kind": "days", "n": 14});
        assert!(st.want_items(&p), "期間が替われば読み直す");
        st.take_items(&p, &k, vec![Val { value: "A".into(), label: "A".into(), count: Some(1) }]);
        assert!(st.items_now(&p).is_none(), "前の鍵の答えは捨てる");
        let k2 = EqState::items_key(&p);
        st.take_items(&p, &k2, vec![Val { value: "A".into(), label: "A".into(), count: Some(1) }]);
        assert_eq!(st.items_now(&p).map(<[_]>::len), Some(1));
        assert!(!st.want_items(&p));
        // 遅れて届いた前の鍵の答えは、いまの答えを上書きしない
        st.take_items(&p, &k, Vec::new());
        assert_eq!(st.items_now(&p).map(<[_]>::len), Some(1), "古い答えで上書きしない");
        // 並べる設備: 手で並べていなければ読まない・並べていれば一度だけ
        assert!(!st.want_all(&p));
        p["eorder"] = json!(["A"]);
        assert!(st.want_all(&p) && st.need_all(&p));
        st.asked_all = EqState::all_key(&p);
        assert!(!st.want_all(&p) && !st.need_all(&p));
        st.reset();
        assert!(!st.open && st.items.is_none());
    }
}

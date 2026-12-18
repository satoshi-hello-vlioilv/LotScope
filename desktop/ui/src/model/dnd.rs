//! 行・列・値の札を引いて組み替える決まり（今の画面の static/js/pivot-dnd.js の move・remove。段 G2c-2b-3・版 3.175.0）。
//! 組む所（`view::dash::compose`）と明細（`view::drill` の分ける段）が同じ決まりで使う。画面に関わらない。
//! 事例は人が仕様から書いた表 `program/tests/fixtures/pivot_dnd_cases.json`（今の画面の tools/pivot-dnd-check.mjs も同じ表を流す）。
//!
//! - 同じ枠の中 … 並べ替え／行 ⇔ 列 … 移す（置いた先が満ちていれば、置いた所の札と入れ替える）
//! - カラムの札 … その所に足す（別の枠にあれば移す・同じ枠にあれば並べ替え。1 つだけ置ける所は置き換える）
//! - 値 ⇔ 行・列 … 動かさない（数え方が違う）

use super::panel::s;
use serde_json::Value;

/// 枠（役）。行・列は段、値は数え方。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    Rows,
    Cols,
    Vals,
}

impl Role {
    pub const ALL: [Role; 3] = [Role::Rows, Role::Cols, Role::Vals];
    /// 画面の data-role の名（rows・cols・vals）。
    pub fn key(self) -> &'static str {
        match self {
            Role::Rows => "rows",
            Role::Cols => "cols",
            Role::Vals => "vals",
        }
    }
    pub fn from_key(k: &str) -> Option<Role> {
        Role::ALL.into_iter().find(|r| r.key() == k)
    }
    /// 知らせの字の名（行・列・値）。
    pub fn name(self) -> &'static str {
        match self {
            Role::Rows => "行",
            Role::Cols => "列",
            Role::Vals => "値",
        }
    }
    /// 段（行・列）か。
    pub fn is_dim(self) -> bool {
        self != Role::Vals
    }
    /// 段の相手（行 ⇔ 列）。値は無い。
    pub fn other(self) -> Option<Role> {
        match self {
            Role::Rows => Some(Role::Cols),
            Role::Cols => Some(Role::Rows),
            Role::Vals => None,
        }
    }
}

/// 3 つの枠の札。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lists {
    pub rows: Vec<Value>,
    pub cols: Vec<Value>,
    pub vals: Vec<Value>,
}

impl Lists {
    pub fn get(&self, r: Role) -> &Vec<Value> {
        match r {
            Role::Rows => &self.rows,
            Role::Cols => &self.cols,
            Role::Vals => &self.vals,
        }
    }
    pub fn get_mut(&mut self, r: Role) -> &mut Vec<Value> {
        match r {
            Role::Rows => &mut self.rows,
            Role::Cols => &mut self.cols,
            Role::Vals => &mut self.vals,
        }
    }
}

/// 枠ごとに置ける数（None は限りなし）。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Max {
    pub rows: Option<usize>,
    pub cols: Option<usize>,
    pub vals: Option<usize>,
}

impl Max {
    pub fn of(rows: usize, cols: usize, vals: usize) -> Max {
        Max { rows: Some(rows), cols: Some(cols), vals: Some(vals) }
    }
    fn cap(&self, r: Role) -> usize {
        match r {
            Role::Rows => self.rows,
            Role::Cols => self.cols,
            Role::Vals => self.vals,
        }
        .unwrap_or(usize::MAX)
    }
}

/// 引いた物: 枠の中の札（役と番号）か、カラムの欄の札（足す物と置ける役）。
#[derive(Clone, Debug, PartialEq)]
pub enum From {
    Chip { role: Role, i: usize },
    Col { item: Value, roles: Vec<Role> },
}

/// 置く所（役と、動かす札を含めた並びでの差し込む番号）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct To {
    pub role: Role,
    pub index: usize,
}

/// 動かした結果（動かなければ lists は None・msg に理由）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Moved {
    pub lists: Option<Lists>,
    pub msg: String,
}

fn moved(l: Lists, msg: impl Into<String>) -> Moved {
    Moved { lists: Some(l), msg: msg.into() }
}
fn stay(msg: impl Into<String>) -> Moved {
    Moved { lists: None, msg: msg.into() }
}
/// 同じ値か（列と数え方が同じ）。
fn same(a: &Value, b: &Value) -> bool {
    s(a, "column") == s(b, "column") && s(a, "agg") == s(b, "agg")
}

/// 引いた物を置く所へ動かす（写しを返す。今の画面の move）。
pub fn move_to(lists: &Lists, from: &From, to: To, max: Max) -> Moved {
    let mut l = lists.clone();
    let cap = |r: Role| max.cap(r);
    match from {
        From::Chip { role, i } => {
            let (fr, i) = (*role, *i);
            if i >= l.get(fr).len() {
                return stay("");
            }
            if fr.is_dim() != to.role.is_dim() {
                return stay(format!("{}の札は{}に置けません", fr.name(), to.role.name()));
            }
            let item = l.get_mut(fr).remove(i);
            let len = l.get(to.role).len();
            let mut at = to.index.min(len);
            if fr == to.role {
                if to.index > i {
                    at = len.min(to.index - 1);
                }
                if at == i {
                    return stay("");
                }
                l.get_mut(to.role).insert(at, item);
                return moved(l, "");
            }
            if len >= cap(to.role) {
                // 置いた先が満ちていたら、置いた所の札と入れ替える（Excel のピボットの並びの入れ替えと同じ考え）
                let k = at.min(len.saturating_sub(1));
                let out = std::mem::replace(&mut l.get_mut(to.role)[k], item);
                let msg = format!("{}は {} つまでなので、「{}」と入れ替えました", to.role.name(), cap(to.role), s(&out, "column"));
                l.get_mut(fr).insert(i, out);
                return moved(l, msg);
            }
            l.get_mut(to.role).insert(at, item);
            moved(l, "")
        }
        From::Col { item, roles } => {
            if !roles.contains(&to.role) {
                return stay(format!("このカラムは{}に置けません", to.role.name()));
            }
            let c = cap(to.role);
            if to.role.is_dim() {
                let col = s(item, "column");
                let was = [Role::Rows, Role::Cols]
                    .into_iter()
                    .filter_map(|r| l.get(r).iter().position(|x| s(x, "column") == col).map(|k| (r, k)))
                    .next_back();
                if let Some((wr, k)) = was {
                    if wr == to.role {
                        return move_to(lists, &From::Chip { role: wr, i: k }, to, max);
                    }
                    l.get_mut(wr).remove(k);
                }
                let dims = l.get_mut(to.role);
                if c == 1 && !dims.is_empty() {
                    *dims = vec![item.clone()]; // 1 つだけ置ける所は置き換える
                    return moved(l, "");
                }
                if dims.len() >= c {
                    return stay(format!(
                        "{}の段は {c} つまでです（札を外すか、置いた札と入れ替えるには札どうしを引いてください）",
                        to.role.name()
                    ));
                }
                let at = to.index.min(dims.len());
                dims.insert(at, item.clone());
                return moved(l, "");
            }
            if let Some(k) = l.vals.iter().position(|x| same(x, item)) {
                return move_to(lists, &From::Chip { role: Role::Vals, i: k }, to, max);
            }
            if c == 1 && !l.vals.is_empty() {
                l.vals = vec![item.clone()];
                return moved(l, "");
            }
            if l.vals.len() >= c {
                return stay(format!("値は {c} つまでです"));
            }
            let at = to.index.min(l.vals.len());
            l.vals.insert(at, item.clone());
            moved(l, "")
        }
    }
}

/// 外す（カラムの欄へ戻した・Delete）。無い札は None。値が空になるときは、呼ぶ側が既定の値を入れる。
pub fn remove(lists: &Lists, role: Role, i: usize) -> Option<Lists> {
    let mut l = lists.clone();
    (i < l.get(role).len()).then(|| {
        l.get_mut(role).remove(i);
        l
    })
}

/// 引いている物（画面の札の元）: 枠の中の札か、カラムの欄の札（列の名と置ける役）。足す物は置く役が決まってから作る（今の画面の itemOf）。
#[derive(Clone, Debug, PartialEq)]
pub enum Src {
    Chip { role: Role, i: usize },
    Col { key: String, roles: Vec<Role> },
}

impl Src {
    /// この役の枠へ置けるか（札は段どうし・値どうし。カラムは置ける役だけ。今の画面の roleOk）。
    pub fn role_ok(&self, r: Role) -> bool {
        match self {
            Src::Chip { role, .. } => role.is_dim() == r.is_dim(),
            Src::Col { roles, .. } => roles.contains(&r),
        }
    }
}

/// 放した（置く所 to か、カラムの欄へ戻した trash）。item_of は足す物（列の名と置く役から）。今の画面の drop。
pub fn drop(lists: &Lists, src: &Src, to: Option<To>, trash: bool, max: Max, item_of: impl Fn(&str, Role) -> Value) -> Moved {
    match (src, to) {
        (Src::Chip { role, i }, _) if trash => Moved { lists: remove(lists, *role, *i), msg: String::new() },
        (_, None) => stay(""),
        (Src::Chip { role, i }, Some(to)) => move_to(lists, &From::Chip { role: *role, i: *i }, to, max),
        (Src::Col { key, roles }, Some(to)) => move_to(lists, &From::Col { item: item_of(key, to.role), roles: roles.clone() }, to, max),
    }
}

/// キーボードで動かす（札に焦点。今の画面の Alt＋← → ↑ ↓）。→ (結果, 動いた後の札の役と番号)。動かせない向きは None。
pub fn key_move(lists: &Lists, role: Role, i: usize, key: Key, max: Max) -> Option<(Moved, Role, usize)> {
    let chip = From::Chip { role, i };
    match key {
        Key::Left if i > 0 => Some((move_to(lists, &chip, To { role, index: i - 1 }, max), role, i - 1)),
        Key::Right => Some((move_to(lists, &chip, To { role, index: i + 2 }, max), role, i + 1)),
        Key::Swap => {
            let to = role.other()?;
            let n = lists.get(to).len();
            Some((move_to(lists, &chip, To { role: to, index: n }, max), to, n))
        }
        _ => None,
    }
}

/// キーボードの向き（Alt＋← → と、Alt＋↑ ↓ の行 ⇔ 列）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Left,
    Right,
    Swap,
}

/// 枠の中の差し込む番号（今の画面の indexIn）。札の箱（左・上・幅・高さ）の並びと、指の位置から。
/// 札が 2 段に折れていても、同じ段の札だけを比べる（上の段より上なら前・同じ段で真ん中より左なら前）。引いている札は飛ばす。
pub fn index_in(chips: &[(f32, f32, f32, f32)], dragging: Option<usize>, x: f32, y: f32) -> usize {
    for (k, &(l, t, w, h)) in chips.iter().enumerate() {
        if Some(k) == dragging {
            continue;
        }
        if y < t - 4. || (y <= t + h + 4. && x < l + w / 2.) {
            return k;
        }
    }
    chips.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn arr(v: &Value) -> Vec<Value> {
        v.as_array().cloned().unwrap_or_default()
    }
    fn lists_of(v: &Value) -> Lists {
        Lists { rows: arr(&v["rows"]), cols: arr(&v["cols"]), vals: arr(&v["vals"]) }
    }
    fn names(l: &Lists) -> Value {
        let n = |xs: &Vec<Value>| {
            xs.iter()
                .map(|x| if s(x, "column").is_empty() { s(x, "agg").to_string() } else { s(x, "column").to_string() })
                .collect::<Vec<_>>()
        };
        json!({"rows": n(&l.rows), "cols": n(&l.cols), "vals": n(&l.vals)})
    }
    fn max_of(v: &Value) -> Max {
        let g = |k: &str| v[k].as_u64().unwrap() as usize;
        Max::of(g("rows"), g("cols"), g("vals"))
    }
    fn from_of(v: &Value) -> From {
        if v["item"].is_object() {
            From::Col { item: v["item"].clone(), roles: arr(&v["roles"]).iter().filter_map(|r| Role::from_key(r.as_str()?)).collect() }
        } else {
            From::Chip { role: Role::from_key(s(v, "role")).unwrap(), i: v["i"].as_u64().unwrap() as usize }
        }
    }

    /// 人が書いた事例の表（program/tests/fixtures/pivot_dnd_cases.json）。今の画面の tools/pivot-dnd-check.mjs と同じ表。
    #[test]
    fn dnd_cases_match_the_table() {
        let t: Value = serde_json::from_str(include_str!("../../../../program/tests/fixtures/pivot_dnd_cases.json")).unwrap();
        let base = lists_of(&t["base"]);
        let mut bad = Vec::new();
        for c in arr(&t["move"]) {
            let l = if c["lists"].is_object() { lists_of(&c["lists"]) } else { base.clone() };
            let max = max_of(if c["max"].is_object() { &c["max"] } else { &t["max_default"] });
            let to = To { role: Role::from_key(s(&c["to"], "role")).unwrap(), index: c["to"]["index"].as_u64().unwrap() as usize };
            let r = move_to(&l, &from_of(&c["from"]), to, max);
            let got = r.lists.as_ref().map(names).unwrap_or(Value::Null);
            let want_msg = s(&c, "msg");
            let msg_ok = if want_msg.is_empty() { r.msg.is_empty() } else { r.msg.contains(want_msg) };
            if got != c["want"] || !msg_ok {
                bad.push(format!("{}: {got} {:?}", s(&c, "name"), r.msg));
            }
        }
        for c in arr(&t["remove"]) {
            let f = &c["from"];
            let got = remove(&base, Role::from_key(s(f, "role")).unwrap(), f["i"].as_u64().unwrap() as usize)
                .as_ref()
                .map(names)
                .unwrap_or(Value::Null);
            if got != c["want"] {
                bad.push(format!("{}: {got}", s(&c, "name")));
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }

    /// どの動かし方でも、札の数は保たれ、上限を超えない（総当たり。今の画面の確かめの 6）。
    #[test]
    fn dnd_keeps_chips() {
        let t: Value = serde_json::from_str(include_str!("../../../../program/tests/fixtures/pivot_dnd_cases.json")).unwrap();
        let base = lists_of(&t["base"]);
        let max = max_of(&t["max_default"]);
        for fr in Role::ALL {
            for i in 0..base.get(fr).len() {
                for tr in Role::ALL {
                    for k in 0..=base.get(tr).len() {
                        let Some(l) = move_to(&base, &From::Chip { role: fr, i }, To { role: tr, index: k }, max).lists else { continue };
                        let mut all: Vec<String> =
                            Role::ALL.iter().flat_map(|r| l.get(*r).iter().map(|x| format!("{}{}", s(x, "column"), s(x, "agg")))).collect();
                        assert_eq!(all.len(), 6, "{fr:?} {i} → {tr:?} {k}");
                        all.sort();
                        all.dedup();
                        assert_eq!(all.len(), 6, "{fr:?} {i} → {tr:?} {k}");
                        assert!(l.rows.len() <= 3 && l.cols.len() <= 3);
                    }
                }
            }
        }
    }

    /// 放す: カラムの欄へ戻すと外す・置く所が無ければ動かない・カラムは置く役の物を作って足す。
    #[test]
    fn dnd_drop_paths() {
        let t: Value = serde_json::from_str(include_str!("../../../../program/tests/fixtures/pivot_dnd_cases.json")).unwrap();
        let base = lists_of(&t["base"]);
        let max = max_of(&t["max_default"]);
        let item = |c: &str, r: Role| if r == Role::Vals { json!({"agg": "sum", "column": c}) } else { json!({"column": c, "part": ""}) };
        let chip = Src::Chip { role: Role::Rows, i: 0 };
        assert_eq!(names(&drop(&base, &chip, None, true, max, item).lists.unwrap())["rows"], json!(["作業日", "直"]));
        assert!(drop(&base, &chip, None, false, max, item).lists.is_none());
        let col = Src::Col { key: "重量2".into(), roles: vec![Role::Rows, Role::Cols, Role::Vals] };
        assert!(drop(&base, &col, None, true, max, item).lists.is_none(), "カラムの札は外す物が無い");
        let r = drop(&base, &col, Some(To { role: Role::Vals, index: 2 }), false, max, item).lists.unwrap();
        assert_eq!(r.vals[2], json!({"agg": "sum", "column": "重量2"}));
        let r = drop(&base, &col, Some(To { role: Role::Cols, index: 1 }), false, max, item).lists.unwrap();
        assert_eq!(r.cols[1], json!({"column": "重量2", "part": ""}));
        assert!(col.role_ok(Role::Vals) && chip.role_ok(Role::Cols) && !chip.role_ok(Role::Vals));
    }

    /// キーボード（Alt＋← → ↑ ↓）と、差し込む番号。
    #[test]
    fn dnd_keys_and_index() {
        let t: Value = serde_json::from_str(include_str!("../../../../program/tests/fixtures/pivot_dnd_cases.json")).unwrap();
        let base = lists_of(&t["base"]);
        let max = max_of(&t["max_default"]);
        let (r, role, i) = key_move(&base, Role::Rows, 0, Key::Right, max).unwrap();
        assert_eq!((names(&r.lists.unwrap())["rows"].clone(), role, i), (json!(["作業日", "設備", "直"]), Role::Rows, 1));
        assert!(key_move(&base, Role::Rows, 0, Key::Left, max).is_none());
        let (r, role, i) = key_move(&base, Role::Cols, 0, Key::Swap, max).unwrap();
        assert_eq!((role, i), (Role::Rows, 3));
        assert!(r.msg.contains("「直」と入れ替えました"), "{}", r.msg);
        assert!(key_move(&base, Role::Vals, 0, Key::Swap, max).is_none());
        // 1 段に 3 枚（幅 60・間 4）と、折れた 2 段目に 1 枚
        let chips = [(0., 0., 60., 20.), (64., 0., 60., 20.), (128., 0., 60., 20.), (0., 26., 60., 20.)];
        assert_eq!(index_in(&chips, None, 10., 10.), 0);
        assert_eq!(index_in(&chips, None, 40., 10.), 1);
        assert_eq!(index_in(&chips, None, 300., 10.), 3, "1 段目の後ろは 2 段目の前");
        assert_eq!(index_in(&chips, None, 300., 36.), 4);
        assert_eq!(index_in(&chips, Some(1), 80., 10.), 2, "引いている札は飛ばす");
    }
}

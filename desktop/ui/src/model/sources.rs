//! マスタ管理の「データ元」（今の画面の master-sources.js）の決まり: 一覧（グループ・状態・見出しのタブ・結合）・行のメニュー・
//! 並べ替えとグループの移し方・そのほかの接続。受け取るのは GET /api/sources の答えで、画面は持たない。

use super::fmt;
use super::menu::{Item, Menu, Row};
use super::vfilter::{wild_has, wild_test};
use serde::Serialize;
use serde_json::{json, Value};

/// 畳んだグループの覚え（今の画面の localStorage と同じ名前）。
pub const SHUT: &str = "tpa.sr.collapsed.v1";
/// グループの名前の長さ。
pub const NAME_MAX: usize = 24;

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

pub fn items(d: &Value) -> &[Value] {
    d["items"].as_array().map_or(&[], Vec::as_slice)
}

pub fn by_key<'a>(list: &'a [Value], key: &str) -> Option<&'a Value> {
    list.iter().find(|x| x["key"] == key)
}

/// 見出しのタブを外せるか（品質と実績のタブは、アプリの決まったタブ）。
pub fn can_hide(x: &Value) -> bool {
    x["key"] != "lot" && x["key"] != "work"
}

/// 並べられるか（実績だけは、いつもいちばん上）。
pub fn movable(x: &Value) -> bool {
    x["key"] != "work"
}

/// グループへ移せるか（結合した表は、元に付いて動く）。
pub fn regroupable(x: &Value) -> bool {
    movable(x) && x["kind"] != "view"
}

/// 決めていないときのグループ（品質データは「品質」、役割「マスタ」の元は「マスタ」）。
pub fn def_group(x: &Value) -> &str {
    match s(x, "groupDefault") {
        "" if x["role"] == "マスタ" && x["kind"] != "view" && x["key"] != "lot" => "マスタ",
        g => g,
    }
}

/* ---------- 場所の字 ---------- */

pub fn sep(p: &str) -> char {
    if p.contains('\\') {
        '\\'
    } else {
        '/'
    }
}

fn place(x: &Value) -> String {
    let p = s(x, "place");
    if x["kind"] == "folder" {
        format!("{p}{}{}", sep(p), s(x, "pattern"))
    } else {
        p.to_string()
    }
}

fn file(p: &str) -> &str {
    p.rsplit(['\\', '/']).next().unwrap_or("")
}

fn dir(p: &str) -> &str {
    let f = file(p);
    if f.is_empty() {
        ""
    } else {
        p[..p.len() - f.len()].trim_end_matches(['\\', '/'])
    }
}

/* ---------- 一覧の 1 行 ---------- */

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub enum Tone {
    Ok,
    Bad,
    Quiet,
}

/// 状態（行の数と、写した時刻）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct State {
    pub tone: Tone,
    pub word: String,
    pub at: String,
    pub tip: String,
}

pub fn state(x: &Value) -> State {
    let of = |tone, word: &str, at: &str, tip: String| State { tone, word: word.into(), at: at.into(), tip };
    let m = &x["mirror"];
    let (view, got) = (x["kind"] == "view", m["mirrored"] == true);
    let time = |keys: [&str; 2]| fmt::ago(keys.iter().find_map(|k| m[*k].as_f64().filter(|t| *t > 0.)).unwrap_or(0.));
    let hm = |t: &str| t.split(' ').nth(1).unwrap_or("").to_string();
    let n = x["equipCount"].as_i64();
    match s(x, "kind") {
        "folder" => {
            let n = n.map_or("-".into(), |n| n.to_string());
            return of(Tone::Ok, &format!("{n} 台"), "", "設備ごとに写して読みます".into());
        }
        "cm3" if got => {
            let t = time(["checkedAt", "copiedAt"]);
            let tone = if m["unreachable"] == true { Tone::Bad } else { Tone::Ok };
            let word = n.map_or("取った".into(), |n| format!("{n} 設備"));
            return of(tone, &word, &hm(&t), format!("予定の元から最後に取った {t}"));
        }
        "cm3" => return of(Tone::Quiet, "まだ取っていない", "", "開くと予定の元から取ります".into()),
        "view" if x["broken"] == true => return of(Tone::Bad, "元がありません", "", String::new()),
        _ => {}
    }
    if !got {
        let word = if view { "まだ組んでいない" } else { "まだ写していない" };
        return of(Tone::Quiet, word, "", "開くと共有から手元へ写します".into());
    }
    let t = time(["copiedAt", "at"]);
    let rows = x["rows"].as_f64();
    if view && rows.is_none() {
        return of(Tone::Quiet, "開くと組む", "", format!("元を写した {t}。開くと元の写しに結合を当てて組み、行の数が出ます"));
    }
    if m["unreachable"] == true {
        return of(Tone::Bad, "届かない", &hm(&t), format!("共有に届きません。写した {t} の物で見ています"));
    }
    let word = rows.map_or("写した".into(), |n| format!("{} 行", fmt::num(n)));
    of(Tone::Ok, &word, &hm(&t), format!("写した {t}"))
}

/// 結合の列: 合わせた相手（how はベン図の形）か、使われている先（how が空）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Join {
    pub how: String,
    pub word: String,
    /// 当たった行の数（相手に当たった行 / 全部の行）
    pub hit: String,
    pub tip: String,
}

fn join(x: &Value, list: &[Value]) -> Option<Join> {
    let name = |k: &Value| {
        let k = k.as_str().unwrap_or("");
        by_key(list, k).map_or(k, |x| s(x, "name")).to_string()
    };
    let none = Vec::new();
    let joins = x["joins"].as_array().unwrap_or(&none);
    if let Some(j) = joins.first() {
        let view = x["kind"] == "view";
        let more = if joins.len() > 1 { format!(" ほか {}", joins.len() - 1) } else { String::new() };
        let st = &x["joinStats"][0];
        let n = |k: &str| fmt::num(st[k].as_f64().unwrap_or(0.));
        return Some(Join {
            how: s(j, "how").into(),
            word: format!("{}{}{more}", if view { "＋ " } else { "" }, name(&j["with"])),
            hit: if st.is_object() { format!("{}/{}", n("hit"), n("rows")) } else { String::new() },
            tip: format!("{}: {}", if view { "元の表に足した相手" } else { "この元に合わせた相手" }, s(x, "joinText")),
        });
    }
    let by: Vec<String> = x["usedBy"].as_array().unwrap_or(&none).iter().map(name).collect();
    (!by.is_empty()).then(|| Join {
        how: String::new(),
        word: if by.len() == 1 { format!("← {}で使う", by[0]) } else { format!("← {} つの結合で使う", by.len()) },
        hit: String::new(),
        tip: format!("{} が、このデータ元を使っています", by.join("・")),
    })
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Line {
    pub key: String,
    /// 元の下に └ で並ぶ（結合した表）
    pub tree: bool,
    pub name: String,
    /// 役割の札と、結合した表か
    pub role: Option<(String, bool)>,
    pub tip: String,
    pub file: String,
    pub file_tip: String,
    pub state: State,
    pub listed: bool,
    /// 見出しのタブを外せない
    pub locked: bool,
    pub tab_tip: String,
    pub join: Option<Join>,
    /// つかんで動かせる
    pub grip: bool,
}

/// 役割の札（結合した表・グループの外で、名前に役割の字が無い元）。
pub fn role(x: &Value) -> Option<(String, bool)> {
    if x["kind"] == "view" {
        return Some(("結合した表".into(), true));
    }
    (s(x, "group").is_empty() && !s(x, "name").contains(s(x, "role"))).then(|| (s(x, "role").into(), false))
}

fn of_line(x: &Value, list: &[Value], can: bool) -> Line {
    let (name, view) = (s(x, "name"), x["kind"] == "view");
    let base = s(x, "baseName");
    let at = place(x);
    let listed = x["listed"] == true;
    let word = match (view, file(&at)) {
        (true, _) => format!("元: {}", if base.is_empty() { "（ありません）" } else { base }),
        (false, "") => "（決まっていません）".into(),
        (false, f) => f.into(),
    };
    let equip = match s(x, "equipColumn") {
        "" => "設備は見分けない".into(),
        c => format!("設備の列 {c}（{}）", s(x, "equipMode")),
    };
    let table = Some(s(x, "table")).filter(|t| !t.is_empty()).unwrap_or("自動");
    let tab_tip = match (can_hide(x), listed) {
        (false, _) => {
            format!("{name}のタブはアプリの決まったタブなので、外せません（出す人はアクセス権限の「見出しのタブ」で決めます）")
        }
        (_, true) => "見出しのタブに出しています（押すと出さない。結合・ダッシュボードには使えます）".into(),
        _ => "見出しのタブに出していません（押すと出す）".into(),
    };
    Line {
        key: s(x, "key").into(),
        tree: view && list.iter().any(|b| b["key"] == x["base"] && s(b, "group") == s(x, "group")),
        name: name.into(),
        role: role(x),
        tip: format!("表 {table}・{equip}\n押すと直す欄になります"),
        file: word,
        file_tip: if view { format!("{base} の写しに結合を当てた表") } else { at },
        state: state(x),
        listed,
        locked: !can_hide(x),
        tab_tip,
        join: join(x, list),
        grip: can && movable(x),
    }
}

/* ---------- グループ ---------- */

/// グループの並び（なし → 最初の元の順 → まだ空のグループ）。
pub fn groups(list: &[Value], fresh: &[String]) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for g in list.iter().map(|x| s(x, "group")).chain(fresh.iter().map(String::as_str)) {
        if !g.is_empty() && !v.iter().any(|x| x == g) {
            v.push(g.into());
        }
    }
    v
}

/// グループの中の元（結合した表は、同じグループの元のすぐ下）。
fn mates<'a>(list: &'a [Value], g: &str) -> Vec<&'a Value> {
    let all: Vec<&Value> = list.iter().filter(|x| s(x, "group") == g).collect();
    let under = |x: &Value| x["kind"] == "view" && all.iter().any(|b| b["key"] == x["base"]);
    let mut out = Vec::new();
    for x in all.iter().filter(|x| !under(x)) {
        out.push(*x);
        out.extend(all.iter().filter(|v| v["kind"] == "view" && v["base"] == x["key"]));
    }
    out
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Group {
    /// 空はグループなし
    pub name: String,
    pub note: String,
    pub shut: bool,
    /// 名前を変える・消す・ここに足す
    pub edit: bool,
    /// 全部出す・全部出さないが押せるか（外せる元が無ければ出さない）
    pub all: Option<(bool, bool)>,
    pub lines: Vec<Line>,
    /// まだ何も入っていない
    pub empty: bool,
}

/// 画面だけの様子（探す字・畳んだグループ・作ったばかりの空のグループ）。
pub struct Look<'a> {
    pub find: &'a str,
    pub shut: &'a [String],
    pub fresh: &'a [String],
    /// 直せるか
    pub can: bool,
}

fn hit(x: &Value, q: &str) -> bool {
    let t = format!("{} {} {}", s(x, "name"), file(&place(x)), s(x, "group"));
    q.is_empty() || if wild_has(q) { wild_test("contains", q, &t) } else { t.to_lowercase().contains(&q.to_lowercase()) }
}

/// 一覧。探しているときは、当たった元のあるグループだけを開いて出す。
pub fn page(d: &Value, look: &Look) -> Vec<Group> {
    let (list, q) = (items(d), look.find.trim());
    let names = std::iter::once(String::new()).chain(groups(list, look.fresh));
    let one = |g: String| {
        let all = mates(list, &g);
        let vis: Vec<&Value> = all.iter().filter(|x| hit(x, q)).copied().collect();
        if !q.is_empty() && vis.is_empty() {
            return None;
        }
        let on = all.iter().filter(|x| x["listed"] == true).count();
        let mut dirs: Vec<&str> = all.iter().filter(|x| x["kind"] == "file").map(|x| dir(s(x, "place"))).collect();
        dirs.sort_unstable();
        dirs.dedup();
        let at = if !g.is_empty() && dirs.len() == 1 && !dirs[0].is_empty() { format!("・{}", dirs[0]) } else { String::new() };
        let hide = all.iter().filter(|x| can_hide(x)).count();
        let some = all.iter().any(|x| can_hide(x) && x["listed"] == true);
        let shut = q.is_empty() && look.shut.contains(&g);
        Some(Group {
            note: format!("{} 件・出す {on}{at}", all.len()),
            shut,
            edit: look.can && !g.is_empty(),
            all: (look.can && hide > 0).then_some((on < all.len(), some)),
            lines: if shut { Vec::new() } else { vis.into_iter().map(|x| of_line(x, list, look.can)).collect() },
            empty: all.is_empty() && !shut,
            name: g,
        })
    };
    names.filter_map(one).collect()
}

/// 上の 1 行（数は、どのグループを畳んでいても全部）。
pub fn lead(d: &Value, can: bool) -> String {
    let on = items(d).iter().filter(|x| x["listed"] == true).count();
    format!("共有のデータ {} 件（見出しに出す {on}）{}", items(d).len(), if can { "・⠿ で並べ替え" } else { "" })
}

/* ---------- 動かす ---------- */

/// 動かす先（near が無ければグループの最後）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct To {
    pub group: String,
    pub near: Option<String>,
    pub after: bool,
}

/// 動かすときに送る物。
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    /// 先に変えるグループ（変わらなければ None）
    pub group: Option<String>,
    pub order: Vec<String>,
    /// 元の置き場（元に戻す）
    pub from: To,
    /// 一緒に移る、結合した表
    pub views: Vec<String>,
}

/// 動かす段取り。動かせない元は None、結合した表をほかのグループへは理由。
pub fn plan(list: &[Value], key: &str, to: &To) -> Result<Option<Plan>, String> {
    let Some(x) = by_key(list, key).filter(|x| movable(x)) else { return Ok(None) };
    let was = s(x, "group");
    if x["kind"] == "view" && to.group != was {
        let base = Some(s(x, "baseName")).filter(|b| !b.is_empty()).unwrap_or("元");
        return Err(format!("結合した表は元（{base}）と同じグループに並びます。元を移すと一緒に移ります。"));
    }
    // 前の置き場: 同じグループの前の元の後ろ（いちばん上なら、次の元の前）
    let sib: Vec<&Value> = list.iter().filter(|x| s(x, "group") == was && regroupable(x)).collect();
    let at = sib.iter().position(|x| x["key"] == key);
    let prev = at.and_then(|i| i.checked_sub(1)).map(|i| sib[i]);
    let next = sib.get(at.map_or(0, |i| i + 1));
    let near = prev.or(next.copied()).map(|x| s(x, "key").to_string());
    let from = To { group: was.into(), near, after: prev.is_some() };
    // 決めていないときのグループがある元を外へ出すときは「-」（自動で戻らない印）
    let (set, def) = (s(x, "groupSet"), def_group(x));
    let want = if to.group.is_empty() && !def.is_empty() { "-" } else { &to.group };
    let same = set == want || (set.is_empty() && !def.is_empty() && to.group == def);
    let mut order: Vec<String> = list.iter().filter(|x| movable(x) && x["key"] != key).map(|x| s(x, "key").to_string()).collect();
    let spot = |k: &str| order.iter().position(|x| x == k);
    let end = || list.iter().rev().find(|x| x["key"] != key && movable(x) && s(x, "group") == to.group);
    let at = match to.near.as_deref().and_then(spot) {
        Some(i) => i + usize::from(to.after),
        None => end().and_then(|x| spot(s(x, "key"))).map_or(order.len(), |i| i + 1),
    };
    order.insert(at, key.into());
    let views = list.iter().filter(|v| v["kind"] == "view" && v["base"] == key).map(|v| s(v, "name").to_string()).collect();
    Ok(Some(Plan { group: (!same).then(|| want.to_string()), order, from, views }))
}

/// 上か下の元の隣へ（端なら None）。
pub fn step(list: &[Value], key: &str, down: bool) -> Option<To> {
    let g = s(by_key(list, key)?, "group");
    let v: Vec<&str> = list.iter().filter(|x| s(x, "group") == g && movable(x)).map(|x| s(x, "key")).collect();
    let i = v.iter().position(|k| *k == key)?;
    let to = if down { v.get(i + 1)? } else { v.get(i.checked_sub(1)?)? };
    Some(To { group: g.into(), near: Some(to.to_string()), after: down })
}

/// 「グループ」の言い方（題・知らせ）。
pub fn group_name(g: &str) -> String {
    if g.is_empty() {
        "グループなし".into()
    } else {
        format!("「{g}」")
    }
}

/// グループの名前を整える（前後と続く空白・長さ）。
pub fn tidy(t: &str) -> String {
    t.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(NAME_MAX).collect()
}

/// グループを移した後の帯（題・どこで開くか）。
pub fn moved(x: &Value, to: &str, views: &[String]) -> (String, String) {
    let wher = match (x["listed"] == true, to) {
        (false, _) => "見出しのタブには出していません".into(),
        (_, "") => "見出しに 1 つのタブで出ます".into(),
        _ => format!("「{to}」のタブの 2 段目の札で開きます"),
    };
    let more =
        if views.is_empty() { String::new() } else { format!("・結合した表「{}」も一緒に移りました", views.join("・")) };
    (format!("✓ {}を{}へ移しました", s(x, "name"), group_name(to)), format!("{wher}{more}"))
}

/* ---------- 行のメニュー ---------- */

#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum Act {
    Open,
    Show(bool),
    Move(To),
    NewGroup,
    /// この元で結合した表を作る
    View,
}

pub fn menu(list: &[Value], fresh: &[String], key: &str, (x0, y0): (f32, f32)) -> Option<Menu<Act>> {
    let x = by_key(list, key)?;
    let cur = s(x, "group");
    let item = |icon: &str, label: &str, act: Act| Item::new(icon, label, act);
    let mut rows = vec![Row::Item(item("✎", "変える…", Act::Open))];
    if can_hide(x) {
        let on = x["listed"] == true;
        let (icon, label) = if on { ("○", "見出しのタブに出さない") } else { ("●", "見出しのタブに出す") };
        rows.push(Row::Item(item(icon, label, Act::Show(!on))));
    }
    if movable(x) {
        rows.push(Row::Sep);
        for (down, icon, label, keys, why) in
            [(false, "↑", "上へ", "Alt+↑", "グループのいちばん上です"), (true, "↓", "下へ", "Alt+↓", "グループのいちばん下です")]
        {
            let to = step(list, key, down);
            let none = To { group: cur.into(), near: None, after: down };
            let mut it = item(icon, label, Act::Move(to.clone().unwrap_or(none)));
            it.key = keys.into();
            if to.is_none() {
                (it.disabled, it.why) = (true, why.into());
            }
            rows.push(Row::Item(it));
        }
        let view = x["kind"] == "view";
        let base = Some(s(x, "baseName")).filter(|b| !b.is_empty()).unwrap_or("元");
        rows.push(Row::Group("グループ（押すと移す）".into()));
        for (i, g) in std::iter::once(String::new()).chain(groups(list, fresh)).enumerate() {
            let label = if g.is_empty() { "グループなし" } else { &g };
            let mut it = item(if g == cur { "✓" } else { "" }, label, Act::Move(To { group: g.clone(), near: None, after: false }));
            it.disabled = view;
            if view && i == 0 {
                it.why = format!("結合した表は元（{base}）と同じグループに並びます。元を移すと一緒に移ります");
            }
            rows.push(Row::Item(it));
        }
        let mut it = item("＋", "新しいグループ…", Act::NewGroup);
        it.disabled = view;
        rows.push(Row::Item(it));
    }
    if x["kind"] == "file" {
        rows.push(Row::Sep);
        rows.push(Row::Item(item("⊕", "この元で結合した表を作る…", Act::View)));
    }
    if x["builtin"] == true {
        let t = match (can_hide(x), movable(x)) {
            (_, false) => ["消す・タブを外す・グループはできません", "決まった元で、いつもいちばん上に並びます"],
            (false, _) => ["消す・タブを外すはできません（決まった元）", "グループへ移す・並べるは、ほかの元と同じ"],
            _ => ["消せません（アプリの決まったデータ元）", "タブの出し入れ・グループは、ほかの元と同じ"],
        };
        rows.push(Row::Foot(t.map(String::from).to_vec()));
    }
    Some(Menu { head: format!("データ元「{}」", s(x, "name")), panel: String::new(), rows, x: x0, y: y0, more: false })
}

/* ---------- そのほかの接続 ---------- */

/// 値の字（無ければ空）。
pub fn text(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(t) => t.clone(),
        // 24.0 は 24（今の画面の数の字と同じ）
        Value::Number(n) if n.as_f64().is_some_and(|v| v.fract() == 0. && v.abs() < 1e15) => format!("{}", n.as_f64().unwrap_or(0.)),
        v => v.to_string(),
    }
}

/// データ元ではない接続（ロット問い合わせ・更新の置き場・ブラウザ）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Other {
    pub key: String,
    pub kind: String,
    pub name: String,
    /// いま効いている値
    pub now: String,
    /// マスタで変えている
    pub changed: bool,
    pub label: String,
    pub hint: String,
    pub value: String,
    pub default: String,
}

pub fn others(d: &Value) -> Vec<Other> {
    let list = d["others"].as_array().map_or(&[][..], Vec::as_slice);
    let one = |o: &Value| Other {
        key: s(o, "key").into(),
        kind: s(o, "kind").into(),
        name: s(o, "label").split('（').next().unwrap_or("").into(),
        now: text(&o["effective"]),
        changed: o["source"] == "master",
        label: s(o, "label").into(),
        hint: s(o, "hint").into(),
        value: text(&o["value"]),
        default: text(&o["default"]),
    };
    list.iter().map(one).collect()
}

pub fn others_note(list: &[Other]) -> String {
    format!("データ元ではない所（{}）", list.iter().map(|o| o.name.as_str()).collect::<Vec<_>>().join("・"))
}

/// 空の値の見せ方。
pub fn or_empty(t: &str) -> &str {
    if t.is_empty() {
        "（空）"
    } else {
        t
    }
}

/// 確かめる口（項目に決まりが無ければ、設定の確かめ）。
pub fn check_path(d: &Value, key: &str) -> String {
    let o = d["others"].as_array().and_then(|v| v.iter().find(|o| o["key"] == key));
    o.and_then(|o| o["check_url"].as_str()).unwrap_or("/api/settings/check").to_string()
}

/// 直したときの行の版。
pub fn other_rev(d: &Value, key: &str) -> Value {
    let o = d["others"].as_array().and_then(|v| v.iter().find(|o| o["key"] == key));
    o.map(|o| o["rev"].clone()).filter(|r| !r.is_null()).unwrap_or(json!(0))
}

/* ---------- 読めない行（実績の設備の登録） ---------- */

/// 実績の行に出す、読めない行の札（字・説明）。
pub fn work_skips(place: &Value) -> Option<(String, String)> {
    skip_tag(place["masters"]["work_log_files"]["skipped"].as_array()?)
}

/// 読めない行の札の字と説明（無ければ None）。
pub fn skip_tag(list: &[Value]) -> Option<(String, String)> {
    if list.is_empty() {
        return None;
    }
    let first: Vec<String> = list.iter().take(3).map(|x| format!("{} 行目（{}）", x["row"], s(x, "why"))).collect();
    let more = if list.len() > 3 { " ほか" } else { "" };
    let tip = format!("work_log_files.json の {}{more}が読めません。「設備」の段の札を押すと理由と消し方", first.join("・"));
    Some((format!("⚠ 実績の設備の読めない行 {}", list.len()), tip))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn src(key: &str, kind: &str, group: &str) -> Value {
        json!({"key": key, "name": format!("{key}の表"), "kind": kind, "group": group, "groupSet": group, "groupDefault": "",
            "role": "その他", "listed": true, "builtin": false, "place": format!("/共有/台帳/{key}.sqlite3"), "table": "", "equipColumn": "",
            "mirror": {"mirrored": true, "copiedAt": 1000.0}, "rows": 1200, "joins": [], "usedBy": []})
    }

    fn with(mut x: Value, more: Value) -> Value {
        for (k, v) in more.as_object().unwrap() {
            x[k] = v.clone();
        }
        x
    }

    /// 実績・a・b（台帳）・a を元にした結合した表 v・c（空の役割「マスタ」）
    fn scene() -> Value {
        json!({"items": [
            with(src("work", "folder", ""), json!({"name": "実績", "role": "実績", "builtin": true, "pattern": "実績_*.sqlite3", "equipCount": 12})),
            src("a", "file", ""),
            src("b", "file", "台帳"),
            with(src("v", "view", ""), json!({"base": "a", "baseName": "aの表", "joins": [{"with": "b", "how": "left"}],
                "joinStats": [{"hit": 900, "rows": 1200}], "joinText": "bの表 を左外部結合"})),
            with(src("c", "file", "マスタ"), json!({"role": "マスタ", "groupSet": "", "listed": false})),
        ]})
    }

    fn look<'a>(find: &'a str, shut: &'a [String], fresh: &'a [String]) -> Look<'a> {
        Look { find, shut, fresh, can: true }
    }

    fn keys(g: &Group) -> Vec<&str> {
        g.lines.iter().map(|l| l.key.as_str()).collect()
    }

    /// グループは最初の元の順、空のグループは後ろ。結合した表は、元のすぐ下に └ で並ぶ。
    #[test]
    fn views_sit_under_their_base() {
        let fresh = ["新しい".to_string()];
        let p = page(&scene(), &look("", &[], &fresh));
        assert_eq!(p.iter().map(|g| g.name.as_str()).collect::<Vec<_>>(), ["", "台帳", "マスタ", "新しい"]);
        assert_eq!(keys(&p[0]), ["work", "a", "v"]);
        assert!(p[0].lines[2].tree && !p[0].lines[1].tree);
        assert_eq!((p[1].note.as_str(), p[3].empty), ("1 件・出す 1・/共有/台帳", true));
        // 外せる元が無いグループは、全部出す・出さないを出さない。出ていない元だけなら「全部出す」だけ押せる
        assert_eq!((p[2].all, p[3].all), (Some((true, false)), None));
    }

    /// 畳んだグループは数だけを出す。探している間は畳まず、当たった元だけを出す。
    #[test]
    fn a_search_opens_folded_groups() {
        let shut = ["台帳".to_string()];
        assert!(page(&scene(), &look("", &shut, &[]))[1].lines.is_empty());
        let p = page(&scene(), &look("B.SQL", &shut, &[]));
        assert_eq!((p.len(), keys(&p[0])), (1, vec!["b"]));
        // * ? は型として読む。グループの名前でも当たる
        assert_eq!(page(&scene(), &look("?の*sqlite3 台", &shut, &[])).len(), 1);
        assert_eq!(keys(&page(&scene(), &look("台帳", &[], &[]))[0]), ["b"]);
    }

    /// 結合の列: 自分が合わせた相手（数つき）が先。使われるだけの元は「← … で使う」。
    #[test]
    fn a_join_names_the_partner() {
        let mut d = scene();
        d["items"][2]["usedBy"] = json!(["v"]);
        let list = items(&d);
        let j = join(&list[3], list).unwrap();
        assert_eq!((j.how.as_str(), j.word.as_str(), j.hit.as_str()), ("left", "＋ bの表", "900/1,200"));
        assert_eq!(join(&list[2], list).unwrap().word, "← vの表で使う");
        assert_eq!(join(&list[1], list), None);
    }

    /// 状態の字: 写していない・届かない・まだ組んでいない表を言い分ける。
    #[test]
    fn a_state_says_what_will_happen() {
        let st = |x: Value| state(&x);
        assert_eq!(st(src("a", "file", "")).word, "1,200 行");
        let far = json!({"mirror": {"mirrored": true, "copiedAt": 1000.0, "unreachable": true}});
        assert_eq!(
            (st(with(src("a", "file", ""), far.clone())).word.as_str(), st(with(src("a", "file", ""), far)).tone),
            ("届かない", Tone::Bad)
        );
        assert_eq!(st(with(src("a", "file", ""), json!({"mirror": null}))).word, "まだ写していない");
        assert_eq!(st(with(src("v", "view", ""), json!({"mirror": null}))).word, "まだ組んでいない");
        assert_eq!(st(with(src("v", "view", ""), json!({"rows": null}))).word, "開くと組む");
        assert_eq!(st(with(src("v", "view", ""), json!({"broken": true}))).tone, Tone::Bad);
        assert_eq!(st(with(src("s", "cm3", ""), json!({"equipCount": 3}))).word, "3 設備");
    }

    /// 動かす段取り: 並びの全部の鍵を送り、元に戻せる置き場を覚える。実績は動かさない。
    #[test]
    fn a_move_keeps_every_key() {
        let d = scene();
        let list = items(&d);
        let to = |g: &str, near: Option<&str>, after| To { group: g.into(), near: near.map(str::to_string), after };
        let p = plan(list, "a", &to("台帳", Some("b"), true)).unwrap().unwrap();
        assert_eq!((p.group.as_deref(), p.order.join(" ")), (Some("台帳"), "b a v c".to_string()));
        assert_eq!((p.from, p.views), (to("", None, false), vec!["vの表".to_string()]));
        // グループの最後（空のグループは、いちばん後ろ）
        assert_eq!(plan(list, "a", &to("台帳", None, false)).unwrap().unwrap().order.join(" "), "b a v c");
        assert_eq!(plan(list, "a", &to("新しい", None, false)).unwrap().unwrap().order.join(" "), "b v c a");
        assert!(plan(list, "work", &to("台帳", None, false)).unwrap().is_none());
        assert!(plan(list, "v", &to("台帳", None, false)).unwrap_err().contains("元（aの表）"));
    }

    /// 自動でグループに入る元: 外へ出すときは「-」を送り、元のグループへ戻すときは何も決めない。
    #[test]
    fn leaving_the_default_group_is_marked() {
        let d = scene();
        let g = |to: &str| plan(items(&d), "c", &To { group: to.into(), near: None, after: false }).unwrap().unwrap().group;
        assert_eq!((g("").as_deref(), g("マスタ"), g("台帳").as_deref()), (Some("-"), None, Some("台帳")));
    }

    /// 行のメニュー: 端の元は上へ・下へが押せず理由を言い、いまのグループに印が付く。決まった元は、できないことを最後に言う。
    #[test]
    fn a_menu_says_why_not() {
        let d = scene();
        let m = menu(items(&d), &[], "b", (0., 0.)).unwrap();
        let off: Vec<_> =
            m.rows.iter().filter_map(|r| if let Row::Item(i) = r { i.disabled.then_some(i.why.as_str()) } else { None }).collect();
        assert_eq!(off, ["グループのいちばん上です", "グループのいちばん下です"]);
        let on: Vec<_> =
            m.rows.iter().filter_map(|r| if let Row::Item(i) = r { (i.icon == "✓").then_some(i.label.as_str()) } else { None }).collect();
        assert_eq!(on, ["台帳"]);
        let m = menu(items(&d), &[], "work", (0., 0.)).unwrap();
        assert_eq!(m.rows.len(), 2);
        assert!(matches!(&m.rows[1], Row::Foot(t) if t[0].starts_with("消す・タブを外す・グループ")));
        // 結合した表は、グループを選べない（理由は 1 度だけ）
        let m = menu(items(&d), &[], "v", (0., 0.)).unwrap();
        let why = m.rows.iter().filter(|r| matches!(r, Row::Item(i) if i.why.contains("元を移すと")));
        assert_eq!(why.count(), 1);
    }
}

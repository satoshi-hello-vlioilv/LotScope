//! 組む所の合わせた表（段 G2c-4j。今の画面の dashboard-editor.js の toBoard・fromBoard・boardHtml・lookHtml・groupActsHtml）:
//! 行をそろえて、データの数を横に並べる 1 枚の表。「表全体」の札は行・並び・見出し・設備のまとめを、まとまり ①〜④ の札は
//! そのまとまりのデータ・列・値・条件（ふつうのパネルの形にした写し）と見せ方を組む。札の切り替えと写しの書き戻しは
//! model::linkedit（合わせるデータと同じ流れ）、行の並びの決まりは model::board（描く表と同じ）。

use super::board::{color_of, group_title, tree};
use super::compose::{dim_label, truthy, Compose, Opt};
use super::linkedit::{Tab, Vm as LinkVm};
use super::panel::{arr, s};
use lotscope_core::layout_clean::SIDE_MARKS as MARKS;
use serde::Serialize;
use serde_json::{json, Value};
use std::borrow::Cow;

/// まとまりの数の上限・まとまりの列の段の上限・見出しの字の上限
pub const MAX_GROUPS: usize = 4;
pub const MAX_COLS: usize = 2;
pub const TITLE_MAX: usize = 40;

/// 見せ方（鍵・名前・説明・列の段が要るか）。
pub const LOOKS: [(&str, &str, &str, bool); 8] = [
    ("bar", "棒と数", "棒の長さと数", false),
    ("heat", "数と濃淡", "数の大きさを地の濃さで", false),
    ("num", "数だけ", "数だけを並べる", false),
    ("stack", "積み上げ帯", "列の段（直など）の内訳を 1 本の帯に積む", true),
    ("share", "割合", "行の計に対する割合（%）", false),
    ("dot", "点と数", "線の上の点の位置で大きさ", false),
    ("signal", "信号", "しきい値で ●よい・▲注意・✕要対応", false),
    ("spark", "小さな線", "列の段（日など）の移りを 1 本の線で", true),
];
/// まとまりの色（空はデータの種類の色）。
pub const COLORS: [&str; 6] = ["", "#7658ae", "#5c8a2a", "#8a5f18", "#5a6f77", "#8e4f76"];
/// 行の並び（並べ方と向き・名前）。
pub const ORDERS: [(&str, &str); 5] = [
    ("value:desc", "値の大きい順"),
    ("value:asc", "値の小さい順"),
    ("name", "名前の順"),
    ("equip", "設備の並び（作業実績の設備の並び）"),
    ("manual", "手で並べた順"),
];
/// 信号の悪い向き。
pub const DIRS: [(&str, &str); 2] = [("high", "大きいほど悪い"), ("low", "小さいほど悪い")];
/// この組みの選ぶ欄（幅を選びの最長にそろえる物）。
pub const SELECTS: [&str; 6] = ["de-brows", "de-egmode", "de-border", "de-bgroup", "de-btree", "de-ldir"];

/// 見せ方の札で押した物。
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Look(&'static str),
    Color(&'static str),
    Total(bool),
    Zero(bool),
    /// 行の札: 1 つ上・下へ（-1・1）、出す／隠す
    Step(String, i64),
    Show(String),
}

/// 行の札 1 つ（鍵・隠しているか・上へ・下へ動かせるか）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RowItem {
    pub key: String,
    pub hidden: bool,
    pub up: bool,
    pub down: bool,
}

/// 行の札のまとまり（見出しの名前〈まとめなければ空〉・グループに入らない行か）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RowGroup {
    pub name: String,
    pub none: bool,
    pub items: Vec<RowItem>,
}

impl RowGroup {
    /// 「9 台」・隠した行があれば「8 台・隠した 1」（表の見出しの台数は見えている行だけ。groupCount）。
    pub fn count(&self) -> String {
        match self.items.iter().filter(|x| x.hidden).count() {
            0 => format!("{} 台", self.items.len()),
            h => format!("{} 台・隠した {h}", self.items.len() - h),
        }
    }
}

/// 「表全体」の札の中身（選ぶ欄はいまの選びの字。group は値の順のときだけ・tree は設備グループのマスタがあるときだけ）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Whole {
    pub rows: String,
    pub by: String,
    pub group: Option<String>,
    pub tree: Option<String>,
    pub list: Vec<RowGroup>,
}

/// まとまりの見せ方の節と足（色は字と塗る色・選んでいるか）。
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct GroupVm {
    pub looks: Vec<(&'static str, &'static str, bool)>,
    pub colors: Vec<(&'static str, u32, bool)>,
    /// 信号の悪い向きの字（信号のときだけ。しきい値の字は打つ欄が持つ）
    pub limits: Option<&'static str>,
    pub total: Option<bool>,
    pub zero: bool,
    pub placeholder: String,
    pub left: bool,
    pub right: bool,
    pub del: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Vm {
    pub whole: Option<Whole>,
    pub group: Option<GroupVm>,
}

/// まとまり → ふつうのパネルの形（groupView。行の段は表全体の物・値は 1 つ）。
fn group_view(p: &Value, g: &Value) -> Value {
    let or = |k: &str, v: Value| if truthy(&g[k]) { g[k].clone() } else { v };
    let mut t = json!({"visual": "none", "source": g["source"], "equip": or("equip", json!("")), "equips": or("equips", json!([])), "filters": or("filters", json!([])),
        "search": or("search", json!("")), "period": or("period", Value::Null), "basis": or("basis", json!("work")),
        "body": {"rows": [p["rows"]], "cols": or("cols", json!([])), "measures": [or("measure", json!({"agg": "lots"}))], "grand": true}});
    if truthy(&g["calc"]) {
        t["calc"] = g["calc"].clone();
    }
    t
}

fn equip_dim() -> Value {
    json!({"column": "@equip", "part": ""})
}

fn new_group(source: &Value) -> Value {
    json!({"title": "", "source": source, "equip": "", "filters": [], "search": "", "period": null, "basis": "work", "measure": {"agg": "lots"},
        "cols": [], "look": "num", "total": true, "zero": false, "color": ""})
}

fn drop_keys(p: &mut Value, keys: &[&str]) {
    if let Some(o) = p.as_object_mut() {
        for k in keys {
            o.remove(*k);
        }
    }
}

/// 組みの字（値の順は向きも）。
fn by_key(o: &Value) -> String {
    match s(o, "by") {
        "" | "value" => format!("value:{}", if s(o, "dir") == "asc" { "asc" } else { "desc" }),
        k => k.into(),
    }
}

impl Compose {
    /// 合わせた表のまとまりを組んでいるか（合わせるデータの札は in_side）。
    pub fn in_group(&self) -> bool {
        self.is_board() && self.side.is_some()
    }

    /// 「表全体」の札か。
    pub fn board_whole(&self) -> bool {
        self.is_board() && self.side.is_none()
    }

    pub(super) fn groups(&self) -> &[Value] {
        arr(&self.p["groups"])
    }

    pub(super) fn view_group(&self, i: usize) -> Option<Value> {
        self.groups().get(i).map(|g| group_view(&self.p, g))
    }

    fn group_mut(&mut self) -> Option<&mut Value> {
        let i = self.side_at().filter(|_| self.is_board())?;
        // 組み直した表は、前の版の条件を引き継がない
        drop_keys(&mut self.p, &["legacy"]);
        self.p["groups"].get_mut(i)
    }

    /// 組んだ写しをまとまりへ書き戻す（pushGroup。変えていなければ触らない: 札を移っただけで組みは変わらない）。
    pub(super) fn push_group(&mut self) {
        let Some((i, t)) = self.side.clone() else { return };
        if self.view_group(i).is_none_or(|v| v == t) {
            return;
        }
        let Some(g) = self.group_mut().and_then(Value::as_object_mut) else { return };
        for k in ["source", "equip", "filters", "search", "period", "basis"] {
            g.insert(k.into(), t[k].clone());
        }
        g.insert("measure".into(), arr(&t["body"]["measures"]).first().cloned().unwrap_or_else(|| json!({"agg": "lots"})));
        g.insert("cols".into(), t["body"]["cols"].clone());
        for (k, have) in [("equips", !arr(&t["equips"]).is_empty()), ("calc", truthy(&t["calc"]))] {
            if have {
                g.insert(k.into(), t[k].clone());
            } else {
                g.remove(k);
            }
        }
    }

    /// ふつうのパネル → 合わせた表（いまの組みを 1 つ目のまとまりに。行の段は設備。toBoard）→ 知らせ。
    pub(super) fn board_begin(&mut self) -> Option<String> {
        if self.is_board() {
            return None;
        }
        let p = &mut self.p;
        // 題に前の行の段の名（「仕掛区分ごとの…」）があれば自動の題に戻す（行は設備になる）
        if arr(&p["body"]["rows"]).iter().any(|d| s(p, "title").contains(&format!("{}ごと", dim_label(d)))) {
            p["title"] = json!("");
        }
        let mut g = new_group(&p["source"]);
        for k in ["equip", "filters", "search", "period", "basis", "calc"] {
            if truthy(&p[k]) {
                g[k] = p[k].clone();
            }
        }
        if let Some(m) = arr(&p["body"]["measures"]).first() {
            g["measure"] = m.clone();
        }
        g["cols"] = arr(&p["body"]["cols"]).iter().take(MAX_COLS).cloned().collect();
        if arr(&g["cols"]).is_empty() {
            g["look"] = json!("bar");
        }
        drop_keys(p, &["source", "equip", "filters", "search", "period", "basis", "calc", "body", "sort", "top"]);
        p["visual"] = json!("board");
        p["rows"] = equip_dim();
        p["groups"] = json!([g]);
        p["order"] = json!({"by": "value", "group": 0, "dir": "desc", "list": [], "hide": []});
        self.select(Some(0));
        Some("合わせた表にしました。行は設備です（「表全体」で変えられます）".into())
    }

    /// 合わせた表 → ふつうのパネル（1 つ目のまとまりの組みで。fromBoard）。
    /// 描けるのは 1 つ目のまとまりだけなので、外れるまとまりと戻し方の断りを返し、両方の名の入った題は自動に戻す。
    pub(super) fn board_end(&mut self) -> Option<String> {
        self.push_side();
        let names: Vec<String> =
            self.groups().iter().enumerate().map(|(i, g)| format!("{}「{}」", MARKS[i], group_title(g, None))).collect();
        let said = (names.len() > 1).then(|| {
            self.p["title"] = json!("");
            format!("{}だけで描きます。{}は外れました（「やめる」で、組む前の表に戻せます）", names[0], names[1..].concat())
        });
        self.side = None;
        let g = self.groups().first().cloned().unwrap_or_else(|| new_group(&json!("work")));
        let v = group_view(&self.p, &g);
        let p = &mut self.p;
        for k in ["source", "equip", "filters", "search", "period", "basis", "calc"] {
            if !v[k].is_null() || k == "period" {
                p[k] = v[k].clone();
            }
        }
        let rows = if truthy(&p["rows"]) { p["rows"].clone() } else { equip_dim() };
        p["body"] = json!({"rows": [rows], "cols": v["body"]["cols"], "measures": v["body"]["measures"], "grand": false, "labels": true, "chartAt": 0});
        p["visual"] = json!("none");
        p["sort"] = json!("desc");
        p["top"] = json!(0);
        drop_keys(p, &["rows", "groups", "order", "legacy"]);
        self.eq.reset();
        said
    }

    /// まとまりのデータを key に替える前に: 見出しに前のデータの名があれば、見出しも自動に戻す（「仕掛ロット数」の下に品質の数を出さない）。
    pub fn retitle(&mut self, key: &str, sources: &[Value]) {
        if !self.in_group() || s(self.t(), "source") == key {
            return;
        }
        let was = sources.iter().find(|x| s(x, "key") == s(self.t(), "source")).map(|x| s(x, "name").to_string()).unwrap_or_default();
        if let Some(g) = self.group_mut().filter(|g| !was.is_empty() && s(g, "title").contains(&was)) {
            g["title"] = json!("");
        }
    }

    /// まとまりを足して組む（addGroup）→ 足せない訳。
    pub(super) fn group_add(&mut self) -> Result<(), String> {
        self.push_side();
        let n = self.groups().len();
        if n >= MAX_GROUPS {
            return Err(format!("列のまとまりは {MAX_GROUPS} つまでです"));
        }
        let src = self.groups().last().map(|g| g["source"].clone()).filter(truthy).unwrap_or_else(|| json!("work"));
        if let Some(gs) = self.p["groups"].as_array_mut() {
            gs.push(new_group(&src));
        }
        drop_keys(&mut self.p, &["legacy"]);
        self.select(Some(n));
        Ok(())
    }

    /// 組んでいるまとまりを左（-1）・右（1）へ。値の順のまとまりも付いていく（moveGroup）。
    pub(super) fn group_shift(&mut self, d: i32) -> bool {
        self.push_side();
        let Some(i) = self.side_at() else { return false };
        let Some(j) = i.checked_add_signed(d as isize).filter(|j| *j < self.groups().len()) else { return false };
        if let Some(gs) = self.p["groups"].as_array_mut() {
            gs.swap(i, j);
        }
        let at = self.p["order"]["group"].as_u64().unwrap_or(0) as usize;
        if at == i || at == j {
            self.p["order"]["group"] = json!(i + j - at);
        }
        self.side = self.view_group(j).map(|v| (j, v));
        true
    }

    /// 組んでいるまとまりを外し、表全体へ（removeGroup）→ 外せない訳。値の順のまとまりは、同じ物を指し続ける
    /// （外した物を指していたら、残った物の中へ）。
    pub(super) fn group_del(&mut self) -> Result<(), String> {
        let Some(i) = self.side_at() else { return Ok(()) };
        if self.groups().len() <= 1 {
            return Err("まとまりは 1 つ以上要ります（表をやめるときは、ほかの形を選びます）".into());
        }
        self.side = None;
        if let Some(gs) = self.p["groups"].as_array_mut() {
            gs.remove(i);
        }
        let last = self.groups().len() - 1;
        let at = self.p["order"]["group"].as_u64().unwrap_or(0) as usize;
        self.p["order"]["group"] = json!(if at > i { at - 1 } else { at }.min(last));
        self.select(None);
        Ok(())
    }

    /* ---- 行の札（いまの答えから） ---- */

    /// 行の鍵の並び（隠した行も・グループの順。rowKeys）→（鍵・グループの名前）。
    fn row_keys(&self, d: Option<&Value>) -> Vec<(String, String)> {
        let Some(d) = d else { return Vec::new() };
        tree(&self.p, d).into_iter().flat_map(|b| b.keys.into_iter().map(move |k| (k, b.name.clone()))).collect()
    }

    /// 手で並べる: いまの見え方の並び（隠した行も）を覚えて、key を to 番目（key を抜いた並びでの位置）へ（moveRow）→ 動いたか。
    fn move_row(&mut self, d: Option<&Value>, key: &str, to: usize) -> bool {
        let mut keys: Vec<String> = self.row_keys(d).into_iter().map(|x| x.0).collect();
        let Some(from) = keys.iter().position(|k| k == key) else { return false };
        let k = keys.remove(from);
        let to = to.min(keys.len());
        keys.insert(to, k);
        self.p["order"]["by"] = json!("manual");
        self.p["order"]["list"] = json!(keys);
        to != from
    }

    /// 行の札を引いて置く: 同じグループの札（引いている札を除く）の to 番目の前へ。→ 入る番目（並び全体。0 から）。
    pub fn row_slot(&self, d: Option<&Value>, key: &str, to: usize) -> Option<usize> {
        let keys = self.row_keys(d);
        let mine = keys.iter().find(|x| x.0 == key)?.1.clone();
        let rest: Vec<&(String, String)> = keys.iter().filter(|x| x.0 != key).collect();
        let same: Vec<usize> = rest.iter().enumerate().filter(|(_, x)| x.1 == mine).map(|(i, _)| i).collect();
        Some(match (same.get(to), same.last()) {
            (Some(i), _) => *i,
            (None, Some(i)) => i + 1,
            (None, None) => keys.iter().position(|x| x.0 == key)?,
        })
    }

    /// 行の札を引いて置いた → 動いたか（同じ所なら並べ方も変えない）。
    pub fn drop_row(&mut self, d: Option<&Value>, key: &str, to: usize) -> bool {
        let now = self.row_keys(d).iter().position(|x| x.0 == key);
        match self.row_slot(d, key, to) {
            Some(at) if Some(at) != now => self.move_row(d, key, at),
            _ => false,
        }
    }

    /// グループの見出しを to 番目（引いている物を抜いた並びでの位置）へ（moveGroupRow。「グループなし」はいつも終わり）→ 動いたか。
    pub fn drop_row_group(&mut self, d: Option<&Value>, name: &str, to: usize) -> bool {
        let Some(d) = d else { return false };
        let mut names: Vec<String> = tree(&self.p, d).into_iter().filter(|b| !b.none).map(|b| b.name).collect();
        let Some(from) = names.iter().position(|n| n == name) else { return false };
        let n = names.remove(from);
        let to = to.min(names.len());
        names.insert(to, n);
        self.p["order"]["glist"] = json!(names);
        to != from
    }

    /// 見せ方の節・行の札で押した → 組みが変わったか。
    pub fn board_act(&mut self, a: Act, d: Option<&Value>) -> bool {
        match a {
            Act::Step(key, by) => {
                let Some(at) = self.row_keys(d).iter().position(|x| x.0 == key) else { return false };
                return at.checked_add_signed(by as isize).is_some_and(|to| self.move_row(d, &key, to));
            }
            Act::Show(key) => {
                let mut hide = arr(&self.p["order"]["hide"]).to_vec();
                match hide.iter().position(|k| k.as_str() == Some(&key)) {
                    Some(i) => {
                        hide.remove(i);
                    }
                    None => hide.push(json!(key)),
                }
                self.p["order"]["hide"] = Value::Array(hide);
            }
            a => {
                let Some(g) = self.group_mut() else { return false };
                match a {
                    Act::Look(k) => g["look"] = json!(k),
                    Act::Color(c) => g["color"] = json!(c),
                    Act::Total(on) => g["total"] = json!(on),
                    Act::Zero(on) => g["zero"] = json!(on),
                    Act::Step(..) | Act::Show(_) => {}
                }
            }
        }
        true
    }

    /// 選ぶ欄で選んだ → 知らせ。
    pub fn board_pick(&mut self, name: &str, v: &str, d: Option<&Value>) -> Option<String> {
        match name {
            "de-brows" if v == "@equip" => self.p["rows"] = equip_dim(),
            "de-egmode" => return self.set_egmode(v),
            "de-border" => {
                let (by, dir) = v.split_once(':').unwrap_or((v, ""));
                if by == "manual" && arr(&self.p["order"]["list"]).is_empty() {
                    // 手で並べるは、いまの見え方の並びから始める
                    self.p["order"]["list"] = json!(self.row_keys(d).into_iter().map(|x| x.0).collect::<Vec<_>>());
                }
                self.p["order"]["by"] = json!(by);
                if !dir.is_empty() {
                    self.p["order"]["dir"] = json!(dir);
                }
            }
            "de-bgroup" => self.p["order"]["group"] = json!(v.parse::<usize>().unwrap_or(0)),
            "de-btree" if v.is_empty() => drop_keys(&mut self.p["order"], &["tree", "glist"]),
            "de-btree" => self.p["order"]["tree"] = json!(v),
            "de-ldir" => self.set_limit("dir", json!(v)),
            _ => {}
        }
        None
    }

    /// 設備をまとめる（表全体。data-de-egmode）→ 知らせ。
    fn set_egmode(&mut self, v: &str) -> Option<String> {
        if v.is_empty() {
            drop_keys(&mut self.p, &["egroup"]);
            return None;
        }
        let old = &self.p["egroup"];
        let mut eg = json!({"mode": v, "rest": if truthy(&old["rest"]) { old["rest"].clone() } else { json!("keep") }});
        if v == "panel" {
            eg["groups"] = if truthy(&old["groups"]) { old["groups"].clone() } else { json!([{"name": "グループ 1", "members": []}]) };
        }
        if v == "master" {
            eg["set"] = json!(self.eg_sets.first().map(|x| s(x, "name")).unwrap_or(""));
        }
        self.p["egroup"] = eg;
        (v == "sum" && arr(&self.p["equips"]).is_empty())
            .then(|| "選んだ設備を合算します（設備を選ばなければ、すべての設備の計）".to_string())
    }

    /// 信号のしきい値と向き（注意 warn・要対応 alert・dir。どちらの値も無ければ消す）。
    fn set_limit(&mut self, k: &str, v: Value) {
        let Some(g) = self.group_mut() else { return };
        let mut l = if g["limits"].is_object() { g["limits"].clone() } else { json!({"dir": "high"}) };
        if v.is_null() {
            drop_keys(&mut l, &[k]);
        } else {
            l[k] = v;
        }
        if l["warn"].is_null() && l["alert"].is_null() {
            drop_keys(g, &["limits"]);
        } else {
            g["limits"] = l;
        }
    }

    /// しきい値の欄に打った（空は消す・読めない字は当てない）→ 変わったか。
    pub fn type_limit(&mut self, k: &str, text: &str) -> bool {
        let v = match text.trim() {
            "" => Value::Null,
            t => match t.parse::<f64>() {
                Ok(x) if x.is_finite() => super::pcalc::jnum(x),
                _ => return false,
            },
        };
        let was = self.side_at().map(|i| self.p["groups"][i]["limits"][k].clone()).unwrap_or_default();
        if !self.in_group() || was == v {
            return false;
        }
        self.set_limit(k, v);
        true
    }

    /// まとまりの見出しを打った → 変わったか。
    pub fn type_gtitle(&mut self, text: &str) -> bool {
        let v: String = text.trim().chars().take(TITLE_MAX).collect();
        let was = self.side_at().map(|i| s(&self.p["groups"][i], "title").to_string());
        if !self.in_group() || was.as_deref() == Some(&v) {
            return false;
        }
        if let Some(g) = self.group_mut() {
            g["title"] = json!(v);
        }
        true
    }

    /// まとまりの打つ欄の字（見出し・注意・要対応）。まとまりの札でなければ空。
    pub fn group_texts(&self) -> [String; 3] {
        let Some(i) = self.side_at().filter(|_| self.is_board()) else { return Default::default() };
        let g = &self.p["groups"][i];
        let n = |k: &str| super::fmttab::num_text(&g["limits"][k]);
        [s(g, "title").into(), n("warn"), n("alert")]
    }

    /// 設備の欄が読む組み（eqHost・loadEquips の base）: 表全体では、数える元は 1 つ目のまとまり・設備の選びとまとめは表の物。
    pub fn eq_host(&self) -> Cow<'_, Value> {
        if !self.board_whole() {
            return Cow::Borrowed(self.t());
        }
        let mut v = self.view_group(0).unwrap_or_else(|| json!({}));
        v["visual"] = json!("board");
        for k in ["equips", "egroup"] {
            v[k] = self.p[k].clone();
        }
        Cow::Owned(v)
    }

    /* ---- 見せる値 ---- */

    fn group_name(&self, i: usize) -> String {
        format!("{} {}", MARKS[i], group_title(&self.groups()[i], None))
    }

    /// 札（表全体・まとまり ①〜④・＋ まとまり）。
    pub fn board_tabs(&self, sources: &[Value]) -> LinkVm {
        let at = self.side_at();
        let head = Tab { name: "表全体".into(), small: "行・並び".into(), on: at.is_none(), ..Default::default() };
        let gs = self.groups().iter().enumerate().take(MARKS.len()).map(|(i, g)| Tab {
            i: Some(i),
            name: self.group_name(i),
            small: sources.iter().find(|x| x["key"] == g["source"]).map(|x| s(x, "name").to_string()).unwrap_or_default(),
            on: at == Some(i),
            color: Some(color_of(g)),
            ..Default::default()
        });
        LinkVm {
            tabs: std::iter::once(head).chain(gs).collect(),
            more: self.groups().len() < MAX_GROUPS,
            add: "＋ まとまり",
            ..Default::default()
        }
    }

    /// 合わせた表の組む所の見せる値（d … いまの答え）。
    pub fn board_vm(&self, d: Option<&Value>) -> Vm {
        if !self.is_board() {
            return Vm::default();
        }
        let Some(i) = self.side_at() else { return Vm { whole: Some(self.board_whole_vm(d)), group: None } };
        let g = &self.groups()[i];
        let has_cols = !arr(&g["cols"]).is_empty();
        let color = s(g, "color");
        let n = self.groups().len();
        let auto = json!({"source": g["source"], "measure": g["measure"], "basis": g["basis"]});
        Vm {
            whole: None,
            group: Some(GroupVm {
                looks: LOOKS.iter().filter(|x| !x.3 || has_cols).map(|x| (x.0, x.1, s(g, "look") == x.0)).collect(),
                // 積み上げ帯は列ごとの色・数だけの見せ方は色を使わないので、色は選ばせない
                colors: COLORS
                    .iter()
                    .filter(|_| !matches!(s(g, "look"), "num" | "share" | "signal") && (s(g, "look") != "stack" || !has_cols))
                    .map(|c| (*c, color_of(&json!({"source": g["source"], "color": c})), color == *c))
                    .collect(),
                limits: (s(g, "look") == "signal").then(|| if s(&g["limits"], "dir") == "low" { DIRS[1].1 } else { DIRS[0].1 }),
                total: has_cols.then(|| truthy(&g["total"])),
                zero: truthy(&g["zero"]),
                placeholder: group_title(&auto, None),
                left: i > 0,
                right: i + 1 < n,
                del: n > 1,
            }),
        }
    }

    fn board_whole_vm(&self, d: Option<&Value>) -> Whole {
        let label = |name: &str| {
            let (list, cur) = self.board_opts(name).unwrap_or_default();
            list.into_iter().find(|x| x.0 == cur).map(|x| x.1).unwrap_or_default()
        };
        let hide = arr(&self.p["order"]["hide"]);
        let list = d.map(|d| tree(&self.p, d)).unwrap_or_default().into_iter().map(|b| {
            let n = b.keys.len();
            let items = b.keys.into_iter().enumerate();
            RowGroup {
                name: b.name,
                none: b.none,
                items: items
                    .map(|(k, key)| RowItem { hidden: hide.iter().any(|h| h.as_str() == Some(&key)), up: k > 0, down: k + 1 < n, key })
                    .collect(),
            }
        });
        let is_equip = s(&self.p["rows"], "column") == "@equip";
        Whole {
            rows: label("de-brows"),
            by: label("de-border"),
            group: by_key(&self.p["order"]).starts_with("value").then(|| label("de-bgroup")),
            tree: (is_equip && !self.eg_sets.is_empty()).then(|| label("de-btree")),
            list: list.filter(|g| !g.items.is_empty()).collect(),
        }
    }

    /// 選ぶ欄の選びといまの値。この組みの欄でなければ None。
    pub fn board_opts(&self, name: &str) -> Option<(Vec<Opt>, String)> {
        let own = |k: &str, n: &str| (k.to_string(), n.to_string(), false, None);
        let col = s(&self.p["rows"], "column");
        Some(match name {
            "de-brows" => {
                let mut xs = vec![own("@equip", "設備")];
                if col != "@equip" {
                    xs.push(own(col, col));
                }
                (xs, col.into())
            }
            "de-egmode" => (super::esplit::EG_MODES.iter().map(|x| own(x.0, x.1)).collect(), s(&self.p["egroup"], "mode").into()),
            "de-border" => (ORDERS.iter().map(|x| own(x.0, x.1)).collect(), by_key(&self.p["order"])),
            "de-bgroup" => (
                (0..self.groups().len().min(MARKS.len())).map(|i| own(&i.to_string(), &format!("{}の計", self.group_name(i)))).collect(),
                self.p["order"]["group"].as_u64().unwrap_or(0).to_string(),
            ),
            "de-btree" => {
                let sets = self.eg_sets.iter().map(|x| own(s(x, "name"), s(x, "name")));
                (std::iter::once(own("", "付けない")).chain(sets).collect(), s(&self.p["order"], "tree").into())
            }
            "de-ldir" => {
                let dir = self.side_at().map(|i| s(&self.p["groups"][i]["limits"], "dir")).unwrap_or("");
                (DIRS.iter().map(|x| own(x.0, x.1)).collect(), if dir == "low" { "low" } else { "high" }.into())
            }
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn work() -> Compose {
        let p = json!({"id": "p1", "visual": "column", "source": "work", "equip": "CR2", "period": {"kind": "yesterday"},
            "body": {"rows": [{"column": "鋼種"}], "cols": [{"column": "@shift"}, {"column": "a"}, {"column": "b"}], "measures": [{"agg": "sum", "column": "重量"}, {"agg": "lots"}]}, "sort": "desc", "top": 5});
        let mut c = Compose::open(&p, &[], false);
        c.set_visual("board");
        c
    }

    /// 答え: 仕掛の数が L-1 30・CR2 20・CAL 6（まとまり 1 つ）。
    fn answer() -> Value {
        let cell = |k: &str, n: i64| json!({"r": [k], "c": [], "v": [n]});
        json!({"groups": [{"dims": {"cols": [], "rows": [{"column": "@equip"}]}, "sourceName": "実績",
            "cells": [{"r": [], "c": [], "v": [56]}, cell("L-1", 30), cell("CR2", 20), cell("CAL", 6)],
            "labels": [{}], "orders": [["CAL", "CR2", "L-1"]]}], "equipOrder": []})
    }

    fn keys(c: &Compose, d: &Value) -> Vec<String> {
        c.row_keys(Some(d)).into_iter().map(|x| x.0).collect()
    }

    /// まとまりが 2 つ以上の表を別の形へ替えると、外れるまとまりと戻し方を断り、題は自動に戻る。隠した行は台数に出る。
    #[test]
    fn leaving_a_board_tells_which_groups_go() {
        let mut c = work();
        c.group_add().unwrap();
        c.p["title"] = json!("重量と本数");
        let (reload, msg) = c.set_visual("bar");
        let msg = msg.unwrap();
        assert!(reload && msg.starts_with("①「") && msg.contains("だけで描きます。②「") && msg.contains("外れました（「やめる」"), "{msg}");
        assert_eq!(s(&c.p, "title"), "");
        let it = |hidden| RowItem { key: "A".into(), hidden, up: false, down: false };
        let g = |items| RowGroup { name: "g".into(), none: false, items };
        assert_eq!((g(vec![it(false), it(true)]).count(), g(vec![it(false)]).count()), ("1 台・隠した 1".into(), "1 台".into()));
    }

    /// 合わせた表にする: いまの組みが 1 つ目のまとまり（値は 1 つ目・列は 2 段まで）になり、行は設備。ふつうの形へ戻すと、まとまりの組みが残る。
    #[test]
    fn board_and_back_keeps_the_first_group() {
        let mut c = work();
        assert!(c.in_group() && c.side_at() == Some(0));
        let g = c.p["groups"][0].clone();
        assert_eq!((s(&g, "source"), s(&g, "equip"), s(&g, "look")), ("work", "CR2", "num"));
        assert_eq!(g["measure"], json!({"agg": "sum", "column": "重量"}));
        assert_eq!(arr(&g["cols"]).len(), MAX_COLS);
        assert_eq!(c.p["rows"], equip_dim());
        assert!(c.p.get("body").is_none() && c.p.get("source").is_none() && c.p.get("top").is_none());
        // まとまりの札で組むと、まとまりへ書き戻る（行の段は表全体の物なので動かない）
        c.add_dim("rows", "鋼種").unwrap();
        c.add_value("@count").unwrap();
        assert!(c.add_dim("cols", "c").unwrap_err().contains("2 つまで"));
        c.push_side();
        assert_eq!((c.p["groups"][0]["measure"].clone(), c.p["rows"].clone()), (json!({"agg": "count"}), equip_dim()));
        // 1 つ目のまとまりのカラムを読み終えてから形を替える（足りない値・段をカラムから選ぶため）
        assert_eq!(c.set_visual("column"), (true, None));
        assert_eq!((s(&c.p, "visual"), c.pending_vis.take().as_deref()), ("none", Some("column")));
        c.asked = c.fields_ask();
        c.set_visual("column");
        assert_eq!(s(&c.p, "visual"), "column");
        assert!(!c.is_board() && c.side_at().is_none());
        assert_eq!((s(&c.p, "source"), c.p["period"].clone()), ("work", json!({"kind": "yesterday"})));
        assert_eq!(c.p["body"]["rows"], json!([equip_dim()]));
        assert_eq!(c.p["body"]["measures"], json!([{"agg": "count"}]));
        assert!(c.p.get("groups").is_none() && c.p.get("order").is_none());
    }

    /// まとまりを足す（4 つまで）・左右へ動かす・外す: 並びの「どのまとまりの計で」は同じ物を指し続ける。
    #[test]
    fn groups_move_with_the_order_they_carry() {
        let mut c = work();
        for _ in 0..3 {
            c.group_add().unwrap();
        }
        assert!(c.group_add().unwrap_err().contains("4 つまで"));
        assert_eq!(c.side_at(), Some(3));
        for (i, t) in ["A", "B", "C", "D"].iter().enumerate() {
            c.p["groups"][i]["title"] = json!(t);
        }
        let at = |c: &Compose| s(&c.p["groups"][c.p["order"]["group"].as_u64().unwrap() as usize], "title").to_string();
        c.p["order"]["group"] = json!(3);
        assert!(c.group_shift(-1) && !c.group_shift(5));
        assert_eq!((c.side_at(), at(&c)), (Some(2), "D".into()));
        // 前のまとまりを外しても、並びは D のまま
        c.select(Some(0));
        c.group_del().unwrap();
        assert_eq!((c.side_at(), at(&c)), (None, "D".into()));
        // 指していた物を外したら、残った物の中へ。最後の 1 つは外せない
        c.select(Some(2));
        c.group_del().unwrap();
        c.select(Some(1));
        c.group_del().unwrap();
        assert_eq!(c.p["order"]["group"], json!(0));
        c.select(Some(0));
        assert!(c.group_del().unwrap_err().contains("1 つ以上"));
    }

    /// 行の札: ↑↓・引いて置く・隠す。手で並べるは、いまの見え方の並び（隠した行も）から始まる。
    #[test]
    fn rows_move_from_the_order_on_screen() {
        let (mut c, d) = (work(), answer());
        assert_eq!(keys(&c, &d), ["L-1", "CR2", "CAL"]);
        assert!(!c.board_act(Act::Step("L-1".into(), -1), Some(&d)));
        assert_eq!(s(&c.p["order"], "by"), "value");
        c.board_act(Act::Show("CR2".into()), Some(&d));
        assert!(c.board_act(Act::Step("CAL".into(), -1), Some(&d)));
        assert_eq!((s(&c.p["order"], "by"), keys(&c, &d)), ("manual", vec!["L-1".into(), "CAL".into(), "CR2".into()]));
        assert_eq!(c.p["order"]["hide"], json!(["CR2"]));
        // 同じ所へ置いても何も変わらない・終わりへ置く
        assert!(!c.drop_row(Some(&d), "CAL", 1));
        assert!(c.drop_row(Some(&d), "L-1", 2));
        assert_eq!(keys(&c, &d), ["CAL", "CR2", "L-1"]);
        c.board_act(Act::Show("CR2".into()), Some(&d));
        assert_eq!(c.p["order"]["hide"], json!([]));
    }

    /// 設備グループの見出し: 札は同じグループの中で動き、見出しはグループごと動く（「グループなし」は動かない）。まとめないに戻すと並びも消える。
    #[test]
    fn rows_stay_inside_their_heading() {
        let (mut c, mut d) = (work(), answer());
        c.eg_sets = vec![json!({"name": "ライン別"})];
        d["tree"] = json!([{"name": "焼鈍", "members": ["CAL"]}, {"name": "圧延", "members": ["L-1", "CR2"]}]);
        c.board_pick("de-btree", "ライン別", Some(&d));
        let names = |c: &Compose| tree(&c.p, &d).into_iter().map(|b| b.name).collect::<Vec<_>>();
        if names(&c).len() < 2 {
            panic!("見出しが出ない: {:?}", names(&c));
        }
        let first = names(&c)[0].clone();
        assert!(c.drop_row_group(Some(&d), &first, 1));
        assert_eq!(names(&c)[1], first);
        assert!(!c.drop_row_group(Some(&d), super::super::board::NONE_GROUP, 0));
        // 圧延の 2 本: 1 本目の前へ置いても、焼鈍の前には出ない
        let at = keys(&c, &d).iter().position(|k| k == "L-1").unwrap().min(keys(&c, &d).iter().position(|k| k == "CR2").unwrap());
        assert_eq!(c.row_slot(Some(&d), "CR2", 0), Some(at));
        // 終わりより下に置いても、次の見出しの行の下へは出ない
        assert_eq!(c.row_slot(Some(&d), "CR2", 9), Some(at + 1));
        c.board_pick("de-btree", "", Some(&d));
        assert!(c.p["order"].get("tree").is_none() && c.p["order"].get("glist").is_none());
    }

    /// 合わせた表にすると、前の行の段の名の入った題は自動に戻る（行は設備になる。ほかの題は残る）。
    #[test]
    fn a_title_naming_the_old_rows_goes_with_them() {
        for (title, keep) in [("設備ごとの仕掛", false), ("自分の題", true)] {
            let mut c = work();
            c.board_end();
            c.p["title"] = json!(title);
            assert!(c.board_begin().is_some());
            assert_eq!(s(&c.p, "title"), if keep { title } else { "" });
        }
    }

    /// データを替えると、前のデータの名の入った見出しは自動に戻る（ほかの見出しは残る）。
    #[test]
    fn a_title_naming_the_old_data_goes_with_it() {
        let srcs = [json!({"key": "src:wip", "name": "仕掛"}), json!({"key": "work", "name": "実績"})];
        let mut c = work();
        c.select(Some(0));
        let from = s(&c.p["groups"][0], "source").to_string();
        let name = s(srcs.iter().find(|x| s(x, "key") == from).unwrap(), "name");
        let other = srcs.iter().map(|x| s(x, "key")).find(|k| *k != from).unwrap();
        for (title, keep) in [(format!("{name}ロット数"), false), ("自分の題".to_string(), true)] {
            c.p["groups"][0]["title"] = json!(title);
            c.retitle(&from, &srcs);
            assert_eq!(s(&c.p["groups"][0], "title"), title, "同じデータなら触らない");
            c.retitle(other, &srcs);
            assert_eq!(s(&c.p["groups"][0], "title"), if keep { title.as_str() } else { "" });
        }
    }

    /// 見せ方・しきい値・見出しと、設備のまとめ・並びの選び。
    #[test]
    fn looks_limits_and_picks() {
        let (mut c, d) = (work(), answer());
        c.board_act(Act::Look("signal"), None);
        assert!(!c.type_limit("warn", "x") && c.type_limit("warn", "10") && !c.type_limit("warn", "10"));
        c.board_pick("de-ldir", "low", None);
        assert_eq!(c.p["groups"][0]["limits"], json!({"dir": "low", "warn": 10}));
        assert!(c.type_limit("warn", ""));
        assert!(c.p["groups"][0].get("limits").is_none());
        assert!(c.type_gtitle("  仕掛  ") && !c.type_gtitle("仕掛"));
        assert_eq!(c.group_texts()[0], "仕掛");
        // 列の段が無いまとまりでは、列の要る見せ方（積み上げ帯・小さな線）と計の列を出さない
        assert_eq!(c.board_vm(None).group.unwrap().looks.len(), 8);
        c.set_lists(super::super::dnd::Lists { rows: vec![equip_dim()], cols: vec![], vals: vec![json!({"agg": "lots"})] });
        c.push_side();
        let g = c.board_vm(None).group.unwrap();
        assert_eq!((g.looks.len(), g.total, g.del), (6, None, false));
        c.select(None);
        assert!(c.board_pick("de-egmode", "sum", None).is_some_and(|m| m.contains("合算")));
        assert_eq!(c.p["egroup"], json!({"mode": "sum", "rest": "keep"}));
        c.board_pick("de-egmode", "", None);
        assert!(c.p.get("egroup").is_none());
        c.board_pick("de-border", "manual", Some(&d));
        assert_eq!(c.p["order"]["list"], json!(["L-1", "CR2", "CAL"]));
        c.board_pick("de-border", "value:asc", Some(&d));
        assert_eq!(keys(&c, &d), ["CAL", "CR2", "L-1"]);
    }
}

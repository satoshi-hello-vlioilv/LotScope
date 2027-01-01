//! 転写・ピッチ計算の表の列（段 G6-1）: 列の定義・表のタブ（転写・ピッチ）・見せる列と並びの覚え・「列表示」の面。
//! 今の画面の static/js/app.js の COLS・VIEWS・orderedKeys・moveCol・buildColPanel と同じ決まり。
//!
//! 覚えは `tpa.colOverrides.v1`（{タブ: {列: 見せるか}}）と `tpa.colOrder.v1`（{タブ: [列…]}）。まとまり（基礎情報・作業実績入力・…）の
//! 順は変えず、まとまりの中だけ並べ替える。覚えた並びに無い列（後で足した列）は、そのまとまりの後ろに元の順で入る。

use serde_json::{json, Value};

pub const LS_SEEN: &str = "tpa.colOverrides.v1";
pub const LS_ORDER: &str = "tpa.colOrder.v1";

/// 見出しの帯の色（入力・転写・ピッチ・情報）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Input,
    Xfer,
    Pitch,
    Meta,
}

/// セルの種類。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    No,
    /// 字を打つ（設備）
    Text,
    /// 数を打つ
    Num,
    /// 選ぶ（選べる字と、空欄の言葉）
    Pick(&'static [&'static str], &'static str),
    /// 取り込んだ値（直さない）
    Ro,
    /// 計算した数（小数の桁まで）
    Calc(usize),
    /// 計算した字（ライン・面・側）
    Word,
    HeadTail,
    Match,
    Cands,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Col {
    pub key: &'static str,
    pub name: &'static str,
    pub unit: &'static str,
    pub tone: Tone,
    pub kind: Kind,
    /// 最小の幅
    pub w: f32,
}

impl Col {
    /// 「列表示」の面の名（単位つき）。
    pub fn label(&self) -> String {
        if self.unit.is_empty() {
            self.name.into()
        } else {
            format!("{} ({})", self.name, self.unit)
        }
    }

    pub fn editable(&self) -> bool {
        matches!(self.kind, Kind::Text | Kind::Num | Kind::Pick(..))
    }

    /// 動かせない列（左に留まる No.・設備）。
    pub fn fixed(&self) -> bool {
        fixed(self.key)
    }
}

const fn c(key: &'static str, name: &'static str, unit: &'static str, tone: Tone, kind: Kind, w: f32) -> Col {
    Col { key, name, unit, tone, kind, w }
}

use Kind::*;
use Tone::*;

/// 列の全部（幅は今の画面と同じ。巻取は「自動」と ▾ が切れない 68）。
pub const COLS: [Col; 33] = [
    c("no", "No.", "", Meta, No, 40.),
    c("equipment", "設備", "名称", Meta, Text, 78.),
    c("unwind", "巻出", "方向", Meta, Pick(&["", "上", "下"], "―"), 56.),
    c("rewind_master", "巻取", "方向", Input, Pick(&["", "上", "下", "-"], "自動"), 68.),
    c("line_direction", "ライン", "方向", Meta, Word, 50.),
    c("face_state", "面", "", Meta, Word, 40.),
    c("side_state", "側", "", Meta, Word, 40.),
    c("thickness", "板厚", "mm", Input, Num, 69.),
    c("width", "板幅", "mm", Input, Num, 71.),
    c("weight", "作業後重量", "kg", Input, Num, 78.),
    c("work_date", "作業日", "", Meta, Ro, 134.),
    c("design_split", "分割数", "設計", Input, Num, 54.),
    c("horizontal_split", "横割", "数", Input, Num, 48.),
    c("vertical_split", "縦割", "数", Input, Num, 48.),
    c("off_front_m", "総オフ前", "m", Input, Num, 64.),
    c("off_back_m", "総オフ後", "m", Input, Num, 67.),
    c("after_length_m", "作業後全長", "m", Xfer, Calc(0), 75.),
    c("inner_diameter_mm", "内径", "mm", Input, Num, 64.),
    c("inner_length_m", "内巻長さ", "m", Xfer, Calc(1), 69.),
    c("inner_thickness_mm", "内巻肉厚", "mm", Xfer, Calc(1), 69.),
    c("width_loss_kg", "幅落ち", "kg", Xfer, Calc(0), 62.),
    c("length_loss_kg", "丈落ち", "kg", Xfer, Calc(0), 62.),
    c("length_loss_m", "丈落ち", "m", Xfer, Calc(0), 62.),
    c("position_from_a_m", "汚れ位置A", "m", Xfer, Calc(1), 76.),
    c("transfer_distance_m", "転写距離", "計算 m", Xfer, Calc(3), 80.),
    c("agreement_percent", "一致率", "%", Xfer, Calc(2), 61.),
    c("head_tail", "頭尾", "", Xfer, HeadTail, 46.),
    c("transfer_match", "判定", "", Xfer, Match, 76.),
    c("pitch_in_mm", "入側ピッチ", "mm", Tone::Pitch, Calc(0), 76.),
    c("diameter_in_mm", "入側径", "mm", Tone::Pitch, Calc(0), 70.),
    c("pitch_out_mm", "出側ピッチ", "mm", Tone::Pitch, Calc(0), 76.),
    c("diameter_out_mm", "出側径", "mm", Tone::Pitch, Calc(0), 70.),
    c("roll_candidates", "候補ロール", "マスタ検索", Tone::Pitch, Cands, 260.),
];

/// 名前の列。
pub fn col(key: &str) -> Option<&'static Col> {
    COLS.iter().find(|c| c.key == key)
}

/// 左に留まる列。
pub fn fixed(key: &str) -> bool {
    matches!(key, "no" | "equipment")
}

/// 表のタブ。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Transfer,
    Pitch,
}

/// 列のまとまり（名前と、元の順の列）。
type Group = (&'static str, &'static [&'static str]);

const BASE: &[&str] = &["no", "equipment"];
const INPUTS: &[&str] = &[
    "unwind",
    "thickness",
    "width",
    "weight",
    "work_date",
    "design_split",
    "horizontal_split",
    "vertical_split",
    "off_front_m",
    "off_back_m",
];
const XFER_INPUTS: &[&str] = &[
    "unwind",
    "thickness",
    "width",
    "weight",
    "work_date",
    "design_split",
    "horizontal_split",
    "vertical_split",
    "off_front_m",
    "off_back_m",
    "inner_diameter_mm",
];
const TRANSFER: [Group; 4] = [
    ("基礎情報", BASE),
    ("作業実績入力", XFER_INPUTS),
    ("巻方向・面/側", &["rewind_master", "line_direction", "face_state", "side_state"]),
    (
        "転写計算結果",
        &[
            "after_length_m",
            "inner_length_m",
            "inner_thickness_mm",
            "width_loss_kg",
            "length_loss_kg",
            "length_loss_m",
            "position_from_a_m",
            "transfer_distance_m",
            "agreement_percent",
            "head_tail",
            "transfer_match",
        ],
    ),
];
const PITCH: [Group; 3] = [
    ("基礎情報", BASE),
    ("作業実績入力", INPUTS),
    ("ピッチ計算結果", &["pitch_in_mm", "diameter_in_mm", "pitch_out_mm", "diameter_out_mm", "roll_candidates"]),
];
/// 初めは出さない列（参考の値。「列表示」で出す）。
const HIDDEN: [&str; 7] =
    ["line_direction", "face_state", "side_state", "width_loss_kg", "length_loss_kg", "length_loss_m", "position_from_a_m"];

impl View {
    pub const ALL: [View; 2] = [View::Transfer, View::Pitch];

    pub fn key(self) -> &'static str {
        match self {
            View::Transfer => "transfer",
            View::Pitch => "pitch",
        }
    }

    pub fn from_key(k: &str) -> Option<View> {
        Self::ALL.into_iter().find(|v| v.key() == k)
    }

    pub fn label(self) -> &'static str {
        match self {
            View::Transfer => "入力＋転写計算",
            View::Pitch => "入力＋ピッチ計算",
        }
    }

    fn groups(self) -> &'static [Group] {
        match self {
            View::Transfer => &TRANSFER,
            View::Pitch => &PITCH,
        }
    }

    /// 列の入るまとまりの番号。
    pub fn group_of(self, key: &str) -> Option<usize> {
        self.groups().iter().position(|g| g.1.contains(&key))
    }

    /// 同じまとまりの、動かせる列どうしか（引いて置ける相手）。
    pub fn same_group(self, a: &str, b: &str) -> bool {
        !fixed(a) && !fixed(b) && self.group_of(a).is_some() && self.group_of(a) == self.group_of(b)
    }
}

/// 「列表示」の面の 1 行。
#[derive(Clone, Debug, PartialEq)]
pub struct PanelRow {
    pub key: &'static str,
    pub label: String,
    pub on: bool,
    pub up: bool,
    pub down: bool,
}

/// 「列表示」の面（まとまりの名と行・並びを直してあるか）。
#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    pub title: String,
    pub groups: Vec<(&'static str, Vec<PanelRow>)>,
    pub moved: bool,
}

/// 見せる列と並びの覚え（2 つとも、タブごとの全部）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Memo {
    pub seen: Value,
    pub order: Value,
}

impl Memo {
    /// 画面の覚え（/api/ui-state）から。
    pub fn of(ui_state: &Value) -> Self {
        let read = |k: &str| {
            ui_state["keys"][k].as_str().and_then(|t| serde_json::from_str::<Value>(t).ok()).filter(Value::is_object).unwrap_or(json!({}))
        };
        Self { seen: read(LS_SEEN), order: read(LS_ORDER) }
    }

    pub fn visible(&self, v: View, key: &str) -> bool {
        match self.seen[v.key()].get(key) {
            Some(x) => *x != Value::Bool(false),
            None => !(v == View::Transfer && HIDDEN.contains(&key)),
        }
    }

    /// 列の並び（隠した列も）。
    pub fn ordered(&self, v: View) -> Vec<&'static str> {
        let saved: Vec<&str> = self.order[v.key()].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        let rank = |k: &str| saved.iter().position(|s| *s == k).unwrap_or(usize::MAX);
        let mut out = Vec::new();
        for (_, keys) in v.groups() {
            let mut l = keys.to_vec();
            l.sort_by_key(|k| rank(k)); // 安定な並べ替え（覚えに無い列は元の順）
            out.extend(l);
        }
        out
    }

    /// 見せる列。
    pub fn cols(&self, v: View) -> Vec<&'static Col> {
        self.ordered(v).into_iter().filter(|k| self.visible(v, k)).filter_map(col).collect()
    }

    /// 列を出す・隠す。
    pub fn show(&self, v: View, key: &str, on: bool) -> Self {
        let mut m = self.clone();
        m.seen[v.key()][key] = on.into();
        m
    }

    /// key を同じまとまりの to の前（after なら後ろ）へ。動かせなければ None。
    pub fn moved(&self, v: View, key: &str, to: &str, after: bool) -> Option<Self> {
        if key == to || !v.same_group(key, to) {
            return None;
        }
        let key = col(key)?.key;
        let mut order: Vec<&str> = self.ordered(v).into_iter().filter(|k| *k != key).collect();
        let at = order.iter().position(|k| *k == to)?;
        order.insert(at + usize::from(after), key);
        let mut m = self.clone();
        m.order[v.key()] = json!(order);
        Some(m)
    }

    /// 1 つ上・下へ（面の ▲▼）。
    pub fn stepped(&self, v: View, key: &str, down: bool) -> Option<Self> {
        let l: Vec<&str> = self.ordered(v).into_iter().filter(|k| *k == key || v.same_group(k, key)).collect();
        let at = l.iter().position(|k| *k == key)?;
        let to = if down { l.get(at + 1)? } else { l.get(at.checked_sub(1)?)? };
        self.moved(v, key, to, down)
    }

    /// 並びを元に戻す（このタブだけ）。
    pub fn plain(&self, v: View) -> Self {
        let mut m = self.clone();
        if let Some(o) = m.order.as_object_mut() {
            o.remove(v.key());
        }
        m
    }

    pub fn panel(&self, v: View) -> Panel {
        let order = self.ordered(v);
        let groups = v.groups().iter().filter_map(|(name, keys)| {
            let l: Vec<&Col> = order.iter().filter(|k| keys.contains(k) && !fixed(k)).filter_map(|k| col(k)).collect();
            let n = l.len();
            let rows = l.into_iter().enumerate().map(|(i, c)| PanelRow {
                key: c.key,
                label: c.label(),
                on: self.visible(v, c.key),
                up: i > 0,
                down: i + 1 < n,
            });
            (n > 0).then(|| (*name, rows.collect()))
        });
        Panel {
            title: format!("「{}」で表示する列", v.label()), groups: groups.collect(), moved: self.order.get(v.key()).is_some()
        }
    }
}

/// 少し足りないだけなら詰める割合（字が切れない所まで。1728 の転写の表が、横へ送らずに入る）。
const SQUEEZE: f32 = 0.95;

/// 表の幅 width に、列の最小の幅を比例して広げる（少し足りなければ詰め、もっと足りなければ最小のまま横へ送る）。
pub fn widths(cols: &[&Col], width: f32) -> Vec<f32> {
    let sum: f32 = cols.iter().map(|c| c.w).sum();
    let k = width / sum.max(1.);
    let k = if k < SQUEEZE { 1. } else { k };
    cols.iter().map(|c| c.w * k).collect()
}

/// まとまりが変わる最初の列か（細い境の線）。設備のすぐ右は留まる列の線があるので引かない。
pub fn group_start(v: View, cols: &[&Col], i: usize) -> bool {
    i > 0 && !cols[i - 1].fixed() && v.group_of(cols[i].key) != v.group_of(cols[i - 1].key)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(m: &Memo, v: View) -> Vec<&'static str> {
        m.cols(v).iter().map(|c| c.key).collect()
    }

    /// 参考の列は初めは隠れ、覚えで出せる。まとまりの順は変わらず、覚えに無い列は後ろに元の順で入る。
    #[test]
    fn columns_follow_the_memory_inside_their_group() {
        let m = Memo::of(&json!({"keys": {}}));
        assert!(!keys(&m, View::Transfer).contains(&"face_state"));
        assert!(keys(&m.show(View::Transfer, "face_state", true), View::Transfer).contains(&"face_state"));
        let saved = Memo::of(&json!({"keys": {LS_ORDER: r#"{"pitch":["weight","roll_candidates","unwind"]}"#}}));
        let p = keys(&saved, View::Pitch);
        assert_eq!(&p[..5], ["no", "equipment", "weight", "unwind", "thickness"]);
        assert_eq!(p[p.len() - 5], "roll_candidates", "ほかのまとまりへは出ない: {p:?}");
    }

    /// 動かせるのは同じまとまりの中だけ。No.・設備は動かない。端の ▲▼ は押せない。
    #[test]
    fn columns_move_only_inside_their_group() {
        let m = Memo::of(&Value::Null);
        let v = View::Transfer;
        assert_eq!(m.moved(v, "thickness", "after_length_m", false), None);
        assert_eq!(m.moved(v, "equipment", "no", false), None);
        let n = m.moved(v, "weight", "unwind", false).unwrap();
        assert_eq!(&n.ordered(v)[..5], ["no", "equipment", "weight", "unwind", "thickness"]);
        assert_eq!(n.stepped(v, "weight", false), None);
        assert_eq!(&n.stepped(v, "weight", true).unwrap().ordered(v)[2..5], ["unwind", "weight", "thickness"]);
        assert!(n.panel(v).moved && !n.plain(v).panel(v).moved);
        let rows = &n.panel(v).groups[0];
        assert_eq!((rows.0, rows.1[0].label.as_str(), rows.1[0].up, rows.1[0].down), ("作業実績入力", "作業後重量 (kg)", false, true));
    }

    /// 表が広ければ最小の幅を比例して広げ、少し足りないだけなら詰め、もっと足りなければ最小のまま横へ送る。
    #[test]
    fn widths_grow_or_squeeze_a_little() {
        let m = Memo::of(&Value::Null);
        let cols = m.cols(View::Transfer);
        let min: f32 = cols.iter().map(|c| c.w).sum();
        assert!((widths(&cols, min * 2.).iter().sum::<f32>() - min * 2.).abs() < 0.1);
        assert!((widths(&cols, min * 0.96).iter().sum::<f32>() - min * 0.96).abs() < 0.1);
        assert!((widths(&cols, 100.).iter().sum::<f32>() - min).abs() < 0.1);
    }
}

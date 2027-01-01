//! 品質の一覧の、見出しで直す列の見せ方（幅・並び・隠す・固定・色。今の画面の lotlist-columns.js の bindHeader・openHeaderMenu）。
//!
//! 直した形は、今の画面と同じ覚え tpa.lotlist.layout.v1 に書く。まだ GPUI に無い項（書式・読み替え・計算列 など）は、読んだまま残す。
//! 色だけは覚えに書かない（今の画面も、列を動かすときの一時の目印。窓を閉じると消える）。

use super::colpanel::Spot;
use super::list::{Col, Layout};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashSet};

/// 手で決める幅の下限と上限。
const HAND: (f32, f32) = (20., 900.);
/// 覚えの項（並びの物・名前ごとの物）。欠けた項は空で足す（今の画面の norm）。
const LISTS: [&str; 3] = ["order", "hidden", "locks"];
const MAPS: [&str; 8] = ["widths", "names", "formats", "aligns", "formulas", "rules", "builds", "ruleCols"];

/// 目印の色 14 個（名前・色・使い道）。
pub const TINTS: [(&str, u32, &str); 14] = [
    ("灰", 0x8a96a0, "目立たせない"),
    ("石", 0xa39585, "参考"),
    ("青緑", 0x2f7d78, "転写・注目"),
    ("水", 0x3aa6b9, "確認中"),
    ("青", 0x3a78c2, "情報"),
    ("藍", 0x3f5a91, "入力"),
    ("緑", 0x3f8d55, "良い・完了"),
    ("黄緑", 0x86a83a, "軽い"),
    ("黄", 0xd1a92b, "注意"),
    ("橙", 0xdc7f2a, "要対応"),
    ("茶", 0x8b5e3c, "保留"),
    ("赤", 0xc0392b, "停止・異常"),
    ("桃", 0xd35d8e, "特記"),
    ("紫", 0x7b5ab5, "別扱い"),
];

/// 列の名 → 目印の色（TINTS の番号）。
pub type Tints = BTreeMap<String, usize>;

/// 見出しの右クリックで直すこと。
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Hide(String),
    Show(String),
    ShowAll,
    /// 内容に合わせる幅へ戻す（固定も解く）
    Auto(String),
    /// いまの幅（px）で固定する
    Lock(String, f32),
    Unlock(String),
    Tint(String, usize),
    Untint(String),
    UntintAll,
}

/// 今の画面と同じ、手で決めた幅の丸め。
pub fn hand_width(w: f32) -> f32 {
    w.clamp(HAND.0, HAND.1).round()
}

impl Layout {
    pub fn locked(&self, c: &str) -> bool {
        self.list("locks").contains(&c)
    }

    /// 列を全部、並びの順に（隠した列・計算列も。計算列を落とすと、今の画面で作った列の置き場が消える）。
    pub fn ordered(&self, cols: &[String], lot: &str) -> Vec<String> {
        let mut all = cols.to_vec();
        let made = self.value()["formulas"].as_object().into_iter().flat_map(Map::keys);
        all.extend(made.filter(|c| !cols.contains(c)).cloned());
        self.arranged(&all, lot)
    }

    /// 隠している列を、並びの順に（まだ GPUI に出せない計算列は言わない。ロット番号は隠れない）。
    pub fn hidden(&self, cols: &[String], lot: &str) -> Vec<String> {
        let h = self.list("hidden");
        self.ordered(cols, lot).into_iter().filter(|c| c != lot && h.contains(&c.as_str()) && cols.contains(c)).collect()
    }

    pub(super) fn with(&self, k: &str, v: Value) -> Self {
        let mut m = self.value().as_object().cloned().unwrap_or_default();
        for (names, empty) in [(&LISTS[..], json!([])), (&MAPS[..], json!({}))] {
            for n in names {
                if m.get(*n).is_none_or(Value::is_null) {
                    m.insert(n.to_string(), empty.clone());
                }
            }
        }
        m.insert(k.to_string(), v);
        Self::from_value(Value::Object(m))
    }

    /// 決まった項だけを、空の項も埋めて（書き出す・よその設定を取り込む）。
    pub fn full(&self) -> Value {
        let pick = |names: &[&str], empty: Value| -> Vec<(String, Value)> {
            let one = |n: &&str| (n.to_string(), Some(&self.value()[*n]).filter(|v| !v.is_null()).unwrap_or(&empty).clone());
            names.iter().map(one).collect()
        };
        Value::Object(pick(&LISTS, json!([])).into_iter().chain(pick(&MAPS, json!({}))).collect())
    }

    /// 並びの項 k から c を外す（add なら終わりに足す）。
    pub(super) fn mark(&self, k: &str, c: &str, add: bool) -> Self {
        let mut l: Vec<&str> = self.list(k).into_iter().filter(|x| *x != c).collect();
        if add {
            l.push(c);
        }
        self.with(k, json!(l))
    }

    /// 幅を決める（None は決めた幅を外す）。
    pub fn sized(&self, c: &str, w: Option<f32>) -> Self {
        let mut m = self.value()["widths"].as_object().cloned().unwrap_or_default();
        match w {
            Some(w) => drop(m.insert(c.to_string(), json!(hand_width(w) as i64))),
            None => drop(m.remove(c)),
        }
        self.with("widths", Value::Object(m))
    }

    /// 列 c を to の前（after なら後ろ）へ移す。同じ所へは None。
    pub fn moved(&self, cols: &[String], lot: &str, c: &str, to: &str, after: bool) -> Option<Self> {
        self.placed(cols, lot, &[c], &Spot::By(to.to_string(), after))
    }

    /// 右クリックの項目を当てる（色は別。最後の 1 列・ロット番号は隠せない）。
    pub fn acted(&self, a: &Act, cols: &[String], lot: &str) -> Option<Self> {
        Some(match a {
            Act::Hide(c) if c == lot || self.visible(cols, lot).len() <= 1 => return None,
            Act::Hide(c) => self.mark("hidden", c, true),
            Act::Show(c) => self.mark("hidden", c, false),
            Act::ShowAll => self.with("hidden", json!([])),
            Act::Auto(c) => self.sized(c, None).mark("locks", c, false),
            Act::Lock(c, w) => self.sized(c, Some(*w)).mark("locks", c, true),
            Act::Unlock(c) => self.mark("locks", c, false),
            Act::Tint(..) | Act::Untint(_) | Act::UntintAll => return None,
        })
    }

    /// 覚え全部の、この表のぶんを替えた物。
    pub fn kept(&self, all: &Value, table: &str) -> Value {
        let mut m = all.as_object().cloned().unwrap_or_default();
        m.insert(super::source::target(table), self.value().clone());
        Value::Object(m)
    }
}

/// 色の項目を当てる（色の項目でなければ false）。
pub fn tint(t: &mut Tints, a: &Act) -> bool {
    match a {
        Act::Tint(c, i) => drop(t.insert(c.clone(), *i)),
        Act::Untint(c) => drop(t.remove(c)),
        Act::UntintAll => t.clear(),
        _ => return false,
    }
    true
}

/// 見出しの右クリックの面・「隠している列」の札の面。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct HeadMenu {
    pub head: String,
    /// 右クリックした列（「隠している列」の札からなら無い）
    pub col: Option<HeadCol>,
    /// 隠している列（列の名・見出し）
    pub hidden: Vec<(String, String)>,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct HeadCol {
    pub key: String,
    pub lot: bool,
    /// いまの幅の決まり方
    pub width: &'static str,
    pub locked: bool,
    /// もう内容に合わせた幅（「内容に合わせる」は要らない）
    pub auto: bool,
    pub tint: Option<usize>,
    /// 色を付けた列の数
    pub tinted: usize,
    /// この列で絞り込んでいる（「この列の絞り込みを外す」を出す）
    pub filtered: bool,
    /// この列でまとめている・いまの段の数
    pub grouped: bool,
    pub levels: usize,
}

pub fn head_menu(l: &Layout, cols: &[String], lot: &str, tints: &Tints, col: Option<&str>) -> HeadMenu {
    let hidden: Vec<_> = l.hidden(cols, lot).into_iter().map(|c| (c.clone(), l.label(&c).to_string())).collect();
    HeadMenu {
        head: col.map_or_else(|| format!("隠している列（{}）", hidden.len()), |c| l.label(c).to_string()),
        hidden,
        col: col.map(|c| HeadCol {
            key: c.to_string(),
            lot: c == lot,
            width: if l.locked(c) {
                "固定（動かさない）"
            } else if l.hand(c).is_some() {
                "手で決めた幅"
            } else {
                "内容に合わせる（自動）"
            },
            locked: l.locked(c),
            auto: !l.locked(c) && l.hand(c).is_none(),
            tint: tints.get(c).copied(),
            tinted: tints.len(),
            filtered: false,
            grouped: false,
            levels: 0,
        }),
    }
}

/// 地の色の上の字の色（白と濃い字のうち、明るさの差が大きい方。黄・橙・黄緑の見出しで白が読めなくならないように）。
pub fn ink_on(bg: u32) -> u32 {
    use crate::theme::pal::{INK, ON_FILL};
    let lum = |c: u32| {
        let ch = |s: u32| {
            let v = ((c >> s) & 255) as f32 / 255.;
            if v <= 0.03928 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * ch(16) + 0.7152 * ch(8) + 0.0722 * ch(0)
    };
    let ratio = |c: u32| (lum(c).max(lum(bg)) + 0.05) / (lum(c).min(lum(bg)) + 0.05);
    if ratio(ON_FILL) >= ratio(INK) {
        ON_FILL
    } else {
        INK
    }
}

/// 引いている見出しを置く所: 指の下の列と、その真ん中より右か。x は見えている表の左の端から。sx は横に送った量
/// （送っている間、先頭の still 列は左に留まるので、その上では留まっている列）。
pub fn drop_at(cols: &[Col], still: usize, sx: f32, x: f32) -> Option<(usize, bool)> {
    let last = cols.len().checked_sub(1)?;
    let hit = |mut left: f32, cols: &[Col]| {
        for (i, c) in cols.iter().enumerate() {
            if x < left + c.width {
                return Some((i, x > left + c.width / 2.));
            }
            left += c.width;
        }
        None
    };
    hit(0., &cols[..still.min(cols.len())]).or_else(|| hit(-sx, cols)).or(Some((last, true)))
}

/// 引いている指が表の左右の端に近いとき、横へ送る量（1 回分。端に近いほど速い）。
pub fn edge_scroll(x: f32, w: f32) -> f32 {
    const NEAR: f32 = 48.;
    const MOST: f32 = 18.;
    let pull = |d: f32| ((NEAR - d) / NEAR).clamp(0., 1.) * MOST;
    pull(w - x) - pull(x)
}

/// 知らない列の色を落とす（表を読み直して列が無くなったとき）。
pub fn prune(t: &mut Tints, cols: &[String]) {
    let known: HashSet<&String> = cols.iter().collect();
    t.retain(|c, _| known.contains(c));
}

#[cfg(test)]
mod tests {
    use super::super::list::Side;
    use super::*;

    fn cols(t: &str) -> Vec<String> {
        t.split(' ').map(str::to_string).collect()
    }
    fn lay(v: Value) -> Layout {
        Layout::from_value(v)
    }
    fn col(w: f32) -> Col {
        Col {
            key: String::new(),
            label: String::new(),
            width: w,
            align: Side::Left,
            head: Side::Center,
            lot: false,
            sort: None,
            locked: false,
            tint: None,
        }
    }

    #[test]
    fn a_moved_column_keeps_the_hidden_and_made_ones() {
        let l = lay(json!({"hidden": ["b"], "formulas": {"z": "1"}, "names": {"a": "あ"}}));
        let got = l.moved(&cols("a b lot c"), "lot", "c", "a", false).unwrap();
        assert_eq!(got.value()["order"], json!(["lot", "c", "a", "b", "z"]));
        assert_eq!((&got.value()["hidden"], &got.value()["names"]["a"]), (&json!(["b"]), &json!("あ")));
        assert_eq!(got.value()["ruleCols"], json!({}));
        // 同じ所・知らない列の隣へは動かない
        assert_eq!(l.moved(&cols("a b lot c"), "lot", "a", "lot", true), None);
        assert_eq!(l.moved(&cols("a b"), "", "a", "無い", true), None);
    }

    #[test]
    fn head_menu_acts_change_the_kept_layout() {
        let (c, l) = (cols("lot a b"), lay(json!({})));
        let act = |l: &Layout, a: Act| l.acted(&a, &c, "lot");
        let one = act(&l, Act::Hide("a".into())).unwrap();
        assert_eq!((one.visible(&c, "lot"), one.hidden(&c, "lot")), (cols("lot b"), cols("a")));
        assert_eq!(act(&l, Act::Hide("lot".into())), None);
        assert_eq!(lay(json!({"hidden": ["b"]})).acted(&Act::Hide("a".into()), &cols("a b"), ""), None);
        assert_eq!(act(&one, Act::Show("a".into())).unwrap().hidden(&c, "lot"), Vec::<String>::new());
        let fixed = act(&one, Act::Lock("b".into(), 88.4)).unwrap();
        assert!(fixed.locked("b"));
        assert_eq!(fixed.value()["widths"], json!({"b": 88}));
        // 固定を解いても幅は残り、自動にすると幅も固定も外れる
        assert_eq!(act(&fixed, Act::Unlock("b".into())).unwrap().hand("b"), Some(88.));
        let auto = act(&fixed, Act::Auto("b".into())).unwrap();
        assert_eq!((auto.locked("b"), auto.hand("b")), (false, None));
        // ほかの表の覚えは残る
        assert_eq!(l.sized("a", Some(5000.)).kept(&json!({"lotlist:x": 1}), "t")["lotlist:t"]["widths"], json!({"a": 900}));
        assert_eq!(one.kept(&json!({"lotlist:x": 1}), "t")["lotlist:x"], 1);
    }

    #[test]
    fn head_menu_words() {
        let l =
            lay(json!({"hidden": ["b", "lot", "z"], "names": {"b": "板"}, "widths": {"a": 90}, "locks": ["c"], "formulas": {"z": "1"}}));
        let mut t = Tints::new();
        assert!(tint(&mut t, &Act::Tint("a".into(), 4)) && !tint(&mut t, &Act::ShowAll));
        let m = head_menu(&l, &cols("lot a b c"), "lot", &t, Some("a"));
        let h = m.col.unwrap();
        assert_eq!((h.width, h.tint, h.tinted, h.lot, h.auto), ("手で決めた幅", Some(4), 1, false, false));
        assert_eq!(m.hidden, [("b".to_string(), "板".to_string())]);
        let width = |c| head_menu(&l, &cols("lot a b c"), "lot", &t, Some(c)).col.unwrap().width;
        assert_eq!((width("c"), width("lot")), ("固定（動かさない）", "内容に合わせる（自動）"));
        assert_eq!(head_menu(&l, &cols("lot a b c"), "lot", &t, None).head, "隠している列（1）");
        // 黄・橙の見出しの字は濃い字、藍・赤は白
        assert_eq!(
            [0xd1a92b, 0xdc7f2a, 0x3f5a91, 0xc0392b, crate::theme::pal::H_META].map(ink_on),
            [0x1b2733, 0x1b2733, 0xffffff, 0xffffff, 0xffffff]
        );
        prune(&mut t, &cols("b"));
        assert!(t.is_empty());
    }

    #[test]
    fn a_dragged_head_lands_by_the_half_under_the_finger() {
        let c = [col(100.), col(50.), col(60.)];
        assert_eq!(drop_at(&c, 1, 0., 40.), Some((0, false)));
        assert_eq!(drop_at(&c, 1, 0., 130.), Some((1, true)));
        assert_eq!(drop_at(&c, 1, 0., 999.), Some((2, true)));
        // 横に 80 送った: 先頭の列の下に潜った 2 列目は選ばない
        assert_eq!(drop_at(&c, 1, 80., 60.), Some((0, true)));
        assert_eq!(drop_at(&c, 1, 80., 110.), Some((2, true)));
        // 留める列が無ければ、送った先の列。2 つ留めれば、2 つ目の上はその列
        assert_eq!((drop_at(&c, 0, 80., 60.), drop_at(&c, 2, 80., 110.)), (Some((1, true)), Some((1, false))));
        assert_eq!(drop_at(&[], 1, 0., 0.), None);
        assert_eq!(edge_scroll(500., 1000.), 0.);
        assert!(edge_scroll(990., 1000.) > 10. && edge_scroll(-20., 1000.) == -18.);
    }
}

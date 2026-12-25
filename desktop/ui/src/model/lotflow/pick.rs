//! 選んだロット（段 G2c-4h-2。今の画面の lotPick・setPick・findLots・batchOf）。どのロットの流れのパネルにも同じ選びを映す。

use super::steps::{lt, name};
use super::{read_lots, L};
use crate::model::gantt::sec;
use serde::Serialize;
use serde_json::{json, Value};

/// 何本も選んだわけ
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub enum Why {
    #[default]
    One,
    /// 同じ作業（1 回の炉など）に入った全ロット
    Batch,
    /// 探して当たった全ロット
    Find,
}

/// 選んだロット。focus … 工程表に出す 1 本・find … 探す欄の字・miss … 当たらなかった字
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pick {
    pub keys: Vec<String>,
    pub focus: String,
    pub why: Why,
    pub find: String,
    pub miss: String,
}

/// 指で触れている所（パネル・図の座標・留めた目盛りの帯の上か・窓の座標）
#[derive(Clone, Debug, PartialEq)]
pub struct Hover {
    pub panel: String,
    pub at: (f32, f32, bool),
    pub win: (f32, f32),
}

/// 押した物
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Press {
    /// 図のロット（1 本だけ選んでいるロットをもう一度押すと外す）
    Lot(String),
    /// まとめた棒（作業の印・押した棒のロット）: その作業の全ロット。もう一度押すと外す
    Bead(String, String),
    /// 工程表の ×n: その作業の全ロット（表のロットのまま）
    Batch(String),
    /// 札: この 1 本に絞る
    One(String),
    /// 工程表に出す 1 本だけを替える（組はそのまま）
    Focus(String),
    Clear,
}

impl Pick {
    pub fn is(&self, key: &str) -> bool {
        self.keys.iter().any(|k| k == key)
    }

    fn set(&mut self, keys: Vec<String>, focus: Option<String>, why: Why) {
        let focus = if keys.is_empty() { String::new() } else { focus.unwrap_or_else(|| keys[0].clone()) };
        // 探す欄の字は、探して選んだ間だけ残す（欄の字と選んだロットを食い違わせない）
        let find = if why == Why::Find { std::mem::take(&mut self.find) } else { String::new() };
        *self = Self { keys, focus, why, find, miss: String::new() };
    }

    pub fn press(&mut self, d: &Value, at: Press) {
        match at {
            Press::Lot(k) if self.keys.len() == 1 && self.is(&k) => self.set(vec![], None, Why::One),
            Press::Lot(k) | Press::One(k) => self.set(vec![k], None, Why::One),
            Press::Bead(batch, k) => {
                let keys = batch_of(d, &batch);
                let same = keys.len() == self.keys.len() && keys.iter().all(|k| self.is(k));
                self.set(if same { vec![] } else { keys }, Some(k), Why::Batch);
            }
            Press::Batch(batch) => self.set(batch_of(d, &batch), Some(self.focus.clone()), Why::Batch),
            Press::Focus(k) => self.set(self.keys.clone(), Some(k), self.why),
            Press::Clear => self.set(vec![], None, Why::One),
        }
    }

    /// 探す欄の字で選ぶ（Enter）。当たらなければ選びはそのまま、その字を言う
    pub fn find(&mut self, d: &Value, q: &str) {
        self.find = q.to_string();
        let keys = find_lots(d, q);
        if keys.is_empty() {
            self.miss = q.to_string();
        } else {
            self.set(keys, None, Why::Find);
        }
    }

    /// 組みに添える形（flow が読む _lg の pick）。drawer … 選んだロットの工程表を図の下に出すか
    pub fn put(&self, p: &mut Value, drawer: bool, hot: Option<(f32, f32, bool)>) {
        p["_lg"]["pick"] = json!({"keys": self.keys, "focus": self.focus, "why": self.why, "find": self.find, "miss": self.miss, "drawer": drawer, "hot": hot});
    }

    pub(super) fn read(p: &Value) -> Self {
        let v = &p["_lg"]["pick"];
        let t = |k: &str| v[k].as_str().unwrap_or("").to_string();
        let why = match v["why"].as_str() {
            Some("Batch") => Why::Batch,
            Some("Find") => Why::Find,
            _ => Why::One,
        };
        let keys = v["keys"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
        Self { keys, focus: t("focus"), why, find: t("find"), miss: t("miss") }
    }

    /// 下の段の出ない低いパネルで、選んだロットを言う字（札と同じ言葉。選んでいなければ無し）
    /// (n, count) … 描いた数と全部の数。fits … 図の上に入る字か（入らなければ「・工程 …」→ 外し方の順に畳む。描いた数は残す）
    pub(super) fn told(&self, all: &[L], (n, count): (usize, usize), fits: &dyn Fn(&str) -> bool) -> Option<String> {
        let drawn = if n < count { format!("　{n}／{count} ロット") } else { String::new() };
        match self.keys.len() {
            0 => None,
            1 => all.iter().find(|l| l.key == self.focus).map(|l| {
                let full = format!("{}　{}", name(l), lt(l));
                let short = full.split('・').next().unwrap_or("");
                let off = "（もう一度押すと外れる）";
                let says = [format!("{full}{off}{drawn}"), format!("{short}{off}{drawn}"), format!("{short}{drawn}")];
                says.iter().find(|t| fits(t)).unwrap_or(&says[2]).clone()
            }),
            k => Some(format!("{} {k} ロット{drawn}", self.word())),
        }
    }

    /// 何本も選んだときの言い方（「同じ作業の」「当たる」）
    pub(super) fn word(&self) -> &'static str {
        if self.why == Why::Batch {
            "同じ作業の"
        } else {
            "当たる"
        }
    }
}

fn lots(d: &Value) -> Vec<L> {
    read_lots(d, sec(&d["now"]))
}

/// 1 回の作業に入ったロット（答えの全ロットから）
pub(super) fn batch_in<'a>(all: &'a [L], batch: &'a str) -> impl Iterator<Item = &'a L> + 'a {
    all.iter().filter(move |l| l.steps.iter().any(|s| s.batch == batch))
}

fn batch_of(d: &Value, batch: &str) -> Vec<String> {
    batch_in(&lots(d), batch).map(|l| l.key.clone()).collect()
}

/// 空白で分けた語のどれもがキーの値のどれかと同じロット。無ければ、どれもがキーの値のどれかに含まれるロット。
/// 値は集計と同じそろえ方（全角・半角、大文字・小文字、整数の「.0」を問わない）
fn find_lots(d: &Value, q: &str) -> Vec<String> {
    let norm = lotscope_core::operation::lot_part;
    let words: Vec<String> = q.split(|c: char| c.is_whitespace() || matches!(c, '・' | '･')).map(norm).filter(|w| !w.is_empty()).collect();
    if words.is_empty() {
        return vec![];
    }
    let all: Vec<(String, Vec<String>)> = lots(d).into_iter().map(|l| (l.key, l.parts.iter().map(|p| norm(p)).collect())).collect();
    let hits = |hit: &dyn Fn(&str, &str) -> bool| -> Vec<String> {
        let of = |ps: &[String]| words.iter().all(|w| ps.iter().any(|p| hit(p, w)));
        all.iter().filter(|(_, ps)| of(ps)).map(|(k, _)| k.clone()).collect()
    };
    let same = hits(&|p, w| p == w);
    if same.is_empty() {
        hits(&|p, w| p.contains(w))
    } else {
        same
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 炉（設備 1）に A1・A2 が一緒に入る答え
    fn answer() -> Value {
        let st = |h: u32, eq: u32| json!([format!("2026-10-02T{h:02}:00:00"), format!("2026-10-02T{:02}:00:00", h + 1), eq, "", "", ""]);
        let lot = |k: &str, h: u32| json!({"key": k, "parts": [k.split('/').next(), k.split('/').nth(1)], "state": "done", "steps": [st(h, 0), st(12, 1)]});
        json!({"now": "2026-10-03T00:00:00", "keys": ["鋳造番号", "ロット番号"],
            "lots": [lot("A1/7", 1), lot("A1/17", 3), {"key": "B2/7", "parts": ["B2", "7"], "state": "done", "steps": [st(5, 0)]}]})
    }

    fn find(q: &str) -> Vec<String> {
        find_lots(&answer(), q)
    }

    #[test]
    fn finding_takes_exact_values_before_partial_ones() {
        assert_eq!(find("7"), ["A1/7", "B2/7"], "同じ値があれば、含むだけのロット（17）は選ばない");
        assert_eq!(find("ａ１　７.0"), ["A1/7"], "全角・小文字・.0 を問わず、語のどれもが当たる");
        assert_eq!(find("A"), ["A1/7", "A1/17"], "同じ値が無ければ、含むロット");
        assert!(find("Z9").is_empty() && find("  ").is_empty());
    }

    #[test]
    fn a_miss_keeps_the_choice_and_says_the_word() {
        let (d, mut p) = (answer(), Pick::default());
        p.find(&d, "A1");
        assert_eq!((p.keys.len(), p.focus.as_str(), p.why, p.find.as_str()), (2, "A1/7", Why::Find, "A1"));
        p.find(&d, "Z9");
        assert_eq!((p.keys.len(), p.miss.as_str()), (2, "Z9"), "当たらないとき、選びは残す");
        p.press(&d, Press::One("B2/7".into()));
        assert_eq!((p.keys.len(), p.find.as_str(), p.miss.as_str()), (1, "", ""), "ほかの選び方で選ぶと、探した字は消す");
    }

    #[test]
    fn a_shared_bar_picks_every_lot_in_the_work() {
        let (d, mut p) = (answer(), Pick::default());
        let batch = lots(&d)[1].steps[1].batch.clone();
        p.press(&d, Press::Bead(batch.clone(), "A1/17".into()));
        assert_eq!((p.keys.join(","), p.focus.as_str(), p.why), ("A1/7,A1/17".into(), "A1/17", Why::Batch));
        p.press(&d, Press::Focus("A1/7".into()));
        assert_eq!((p.keys.len(), p.focus.as_str(), p.why), (2, "A1/7", Why::Batch), "表のロットを替えても、組は残す");
        p.press(&d, Press::Bead(batch.clone(), "A1/7".into()));
        assert!(p.keys.is_empty() && p.focus.is_empty(), "同じ棒をもう一度押すと外す");
        p.press(&d, Press::Lot("B2/7".into()));
        p.press(&d, Press::Lot("B2/7".into()));
        assert!(p.keys.is_empty(), "同じロットをもう一度押すと外す");
    }
}

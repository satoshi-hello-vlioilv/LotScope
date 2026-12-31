//! 一覧を Excel に出す（版 3.212.0。今の画面の lotlist-export.js）: いまの検索・条件・スライサー・並びに当たる全件を、
//! 表示列のまま・見えている字で。色付けは同じ色で塗る。最後の「出力の条件」に、どの一覧を・いつ・どの絞り込みで出したかを残す。

use super::list::{Layout, Sort};
use super::listmark::{Hits, Rule, TONES};
use super::xlsx::{words, Sheet, Tint};
use lotscope_core::jsnum::num;
use serde_json::Value;

/// 1 回に引く行（中身の 1 ページの上限）
pub const PAGE: usize = 5000;
/// Excel の 1 枚の行の上限（見出しを除く）
pub const MAX: usize = 1_048_575;

/// 出す物（読んだ行と、読み始めたときの見え方）。
pub struct Job {
    /// 一覧の名前（シートの名前。データ元に付けた名前）
    pub title: String,
    pub layout: Layout,
    pub cols: Vec<String>,
    pub lot: String,
    pub rules: Vec<Rule>,
    pub hits: Hits,
    pub rows: Vec<Value>,
    /// 出力の条件（項目・中身）
    pub conds: Vec<[String; 2]>,
    /// 作業でまとめているとき: 行の頭に足す列（見出しと、行ごとの中身）と、日・直ごとのロット数のシート
    pub work: Option<Works>,
}

/// 作業でまとめた一覧に足す物。
pub struct Works {
    pub heads: Vec<String>,
    pub cells: Vec<Vec<Value>>,
    pub sheet: Sheet,
}

impl Job {
    /// Excel のシート（when は出力した日時）。
    pub fn sheets(mut self, when: String) -> Vec<Sheet> {
        let work = self.work.take();
        let more = work.as_ref().map_or(0, |w| w.heads.len());
        let lead = |i: usize| work.as_ref().and_then(|w| w.cells.get(i)).cloned().unwrap_or_else(|| vec![Value::from(""); more]);
        let first = work.iter().flat_map(|w| &w.heads).cloned().map(Value::from);
        let head = first.chain(self.cols.iter().map(|c| self.layout.label(c).into())).collect();
        // ロット番号は書式を当てず、元の字のまま
        let cell = |r: &Value, c: &String| if *c == self.lot { super::list::text(r, c) } else { self.layout.shown(r, c) };
        let line = |(i, r): (usize, &Value)| lead(i).into_iter().chain(self.cols.iter().map(|c| Value::String(cell(r, c)))).collect();
        let rows = std::iter::once(head).chain(self.rows.iter().enumerate().map(line)).collect();
        let tint = |i: usize| -> Vec<Option<Tint>> {
            let p = self.hits.paint(i, &self.rules);
            let cells = self.cols.iter().map(|c| p.cell(c).map(|t| (t.key, false)).or(p.row.map(|t| (t.key, true))));
            std::iter::repeat_n(None, more).chain(cells).collect()
        };
        let mut tints: Vec<_> = (0..self.rows.len()).map(tint).collect();
        if tints.iter().flatten().all(Option::is_none) {
            tints.clear();
        } else {
            tints.insert(0, Vec::new());
        }
        self.conds.push(["出力した行".into(), format!("{} 行", num(self.rows.len() as f64))]);
        self.conds.push(["出力した日時".into(), when]);
        let main = Sheet { name: self.title, rows, head: true, tints, digits: Vec::new() };
        std::iter::once(main).chain(work.map(|w| w.sheet)).chain([words("出力の条件", self.conds)]).collect()
    }
}

/// 出力の条件の、色付けの行。
pub fn mark_words(rules: &[Rule]) -> impl Iterator<Item = [String; 2]> + '_ {
    let at = |r: &Rule| if r.row { "行全体" } else { "条件の列のセル" };
    rules
        .iter()
        .filter(|r| r.live())
        .map(move |r| [format!("色付け: {}（{}）", TONES[r.tone].name, TONES[r.tone].means), format!("{}（{}）", r.words(), at(r))])
}

/// 出力の条件の、並べ替えの行。
pub fn sort_words(order: &[Sort], layout: &Layout) -> [String; 2] {
    let one = |s: &Sort| format!("{} {}", layout.label(&s.column), if s.desc { "▼" } else { "▲" });
    let all = order.iter().map(one).collect::<Vec<_>>().join("・");
    ["並べ替え".into(), if all.is_empty() { "（元の順）".into() } else { all }]
}

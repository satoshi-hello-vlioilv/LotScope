//! 図の下の段（段 G2c-4h-2。今の画面の lgFoot・lgFootFit）: 探す欄・色の凡例・選んだロット（か使い方の一言）・描いた数。
//! 横に入らないときは、軽い物から順に畳む。

use super::steps::{lt, name, names, run_of, SPLIT};
use super::{FitNote, Scene, SWATCH_GAP};
use serde::Serialize;

/// 探す欄の幅（ふつう・詰めた形の下限）と、段の中の間
pub const FIND: f32 = 118.;
const FIND_MIN: f32 = 88.;
pub const GAP: f32 = 12.;
pub const LEGEND_GAP: f32 = 10.;
pub const HINT: &str = "ロットを押すと選び、ほかの工程の同じロットも浮きます";

/// 選んだロットの札
#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum Picked {
    One {
        color: u32,
        name: String,
        split: bool,
        lt: String,
    },
    /// 何本も: 言い方（狭いと空）・数・1 本ずつの札（キー・名・工程表に出す 1 本か）・畳んだ数
    Set {
        word: String,
        n: usize,
        mems: Vec<(String, String, bool)>,
        more: usize,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Foot {
    pub find: String,
    pub find_w: f32,
    /// 当たらなかった字の知らせ
    pub miss: String,
    /// 使い方の一言を出すか
    pub hint: bool,
    pub pick: Option<Picked>,
    /// 出す色の凡例の数（0 … 選んだロットの札のために出さない）
    pub legend_n: usize,
    /// 描いた数に順の名を付けるか
    pub order: bool,
}

/// 段に並べる物
pub(super) struct Row<'a> {
    pub w: f32,
    pub legend: &'a [(Vec<u32>, String)],
    pub legend_more: usize,
    pub shown: Option<&'a (String, usize, usize)>,
    pub note: Option<&'a FitNote>,
    /// 「▼ あと n レーン」の字
    pub cue: &'a str,
    /// 引き出しを出すか（頭が LT を言うので、札では繰り返さない）
    pub det: bool,
}

impl Row<'_> {
    fn legend_w(&self, sc: &Scene, k: usize) -> f32 {
        let word = |t: &str| (sc.measure)(t, 12., true);
        let one = |(cs, t): &(Vec<u32>, String)| cs.len() as f32 * 12. + (cs.len() as f32 - 1.) * SWATCH_GAP + 4. + word(t);
        let more = self.legend.len() - k + self.legend_more;
        let rest = if more > 0 { LEGEND_GAP + (sc.measure)(&format!("ほか {more}"), 12., false) } else { 0. };
        self.legend[..k].iter().map(one).sum::<f32>() + LEGEND_GAP * k.saturating_sub(1) as f32 + rest
    }

    /// 右の物（描いた数・前から描く）の幅（左の間も）
    fn right_w(&self, sc: &Scene, order: bool) -> f32 {
        let word = |t: &str| (sc.measure)(t, 12., true);
        let shown = |(o, n, all): &(String, usize, usize)| GAP + word(&shown_text(o, *n, *all, order));
        let note = match self.note {
            Some(FitNote::All(t)) => {
                let cue = if self.cue.is_empty() { 0. } else { word(self.cue) + 8. };
                GAP + 10. + cue + word(t) + 8. + (sc.measure)("前から描く", 12., false) + 14. + 4.
            }
            Some(FitNote::Front) => GAP + word("↕ 全部描く") + 18.,
            None => 0.,
        };
        self.shown.map_or(0., shown) + note
    }
}

pub fn shown_text(order: &str, n: usize, all: usize, with: bool) -> String {
    if with {
        format!("{order}に {n}／{all} ロット")
    } else {
        format!("{n}／{all} ロット")
    }
}

pub(super) fn foot(sc: &Scene, row: &Row) -> Foot {
    let pick = &sc.pick;
    let word = |t: &str| (sc.measure)(t, 12., true);
    let plain = |t: &str| (sc.measure)(t, 12., false);
    let at = |k: &String| sc.all.iter().position(|l| l.key == *k);
    let set: Vec<usize> = pick.keys.iter().filter_map(at).collect();
    let mut f = Foot { find: pick.find.clone(), find_w: FIND, legend_n: row.legend.len(), order: true, ..Default::default() };
    if !pick.miss.is_empty() {
        f.miss = format!("「{}」に当たるロットはありません（この期間・条件のロットから探します）", pick.miss);
    }
    // 選んだロットの札: 1 本（色 10・名・注意・LT・× 24。間 6・左の余白 10・枠 2）か、何本もの札（入るだけ）
    let names = names(sc, &set);
    let one = (pick.keys.len() == 1).then(|| set.first()).flatten().map(|i| &sc.all[*i]);
    let sizes: Vec<f32> = names.iter().map(|t| word(t) + 14.).collect();
    let on = set.iter().position(|i| sc.all[*i].key == pick.focus).unwrap_or(0);
    let count = format!("{} ロット", pick.keys.len());
    // 札の幅（言い方を出すか・何本の札か）。LT は入るだけ（下で縮める）
    let full = one.filter(|_| !row.det).map(lt).unwrap_or_default();
    let one_w = |l: &super::L, lt_w: f32| {
        12. + 10. + 6. + word(&name(l)) + if l.split { 6. + word(SPLIT) } else { 0. } + if lt_w > 0. { 6. + lt_w } else { 0. } + 6. + 24.
    };
    let head_w = |said: bool| 12. + if said { word(pick.word()) + 4. } else { 0. } + word(&count) + 6. + 24.;
    let more_w = |n: usize| if n > 0 { word(&format!("＋{n}")) + 20. } else { 0. };
    let set_w = |said: bool, r: &std::ops::Range<usize>| {
        head_w(said) + sizes[r.clone()].iter().sum::<f32>() + 6. * r.len() as f32 + more_w(sizes.len() - r.len())
    };
    let mut said = true;
    let mut mems = 0..sizes.len();
    f.hint = pick.keys.is_empty() && f.miss.is_empty();
    // 札に出す LT（狭い段では「・工程 …」から畳む。途中で切れた字を見せない）
    let shown = std::cell::Cell::new(full.as_str());
    let need = |f: &Foot, said: bool, mems: &std::ops::Range<usize>| {
        let area = if let Some(l) = one {
            GAP + one_w(l, plain(shown.get()))
        } else if pick.keys.len() > 1 {
            GAP + set_w(said, mems)
        } else {
            0.
        } + if f.miss.is_empty() { 0. } else { GAP + word(&f.miss) }
            + if f.hint { GAP + plain(HINT) } else { 0. };
        let legend = if f.legend_n > 0 { GAP + row.legend_w(sc, f.legend_n) } else { 0. };
        f.find_w + legend + area + row.right_w(sc, f.order)
    };
    let bad = |f: &Foot, said: bool, mems: &std::ops::Range<usize>| need(f, said, mems) > row.w;
    // 使い方の一言 → 色の凡例を後ろから（1 つは残す）→ 札の言い方 → 札を入るだけ → 探す欄 → 描いた数の順の名 → 色の凡例
    if bad(&f, said, &mems) {
        f.hint = false;
    }
    while f.legend_n > 1 && bad(&f, said, &mems) {
        f.legend_n -= 1;
    }
    if one.is_none() && bad(&f, said, &mems) {
        said = false;
    }
    let thin = |f: &Foot, said: bool| {
        // 札のほかの物を除いた幅（畳んだ数の口の分も）
        let room = row.w - need(f, said, &(on..on)) + more_w(sizes.len());
        let all = 0..sizes.len();
        if sizes.is_empty() || !bad(f, said, &all) {
            all
        } else {
            run_of(&sizes, on, 6., room - more_w(sizes.len()))
        }
    };
    if sizes.len() > 1 {
        mems = thin(&f, said);
    }
    if bad(&f, said, &mems) {
        f.find_w = (plain(if f.find.is_empty() { "キーで探す" } else { &f.find }) + 14.).clamp(FIND_MIN, FIND);
        mems = thin(&f, said);
    }
    if bad(&f, said, &mems) {
        f.order = false;
        mems = thin(&f, said);
    }
    if bad(&f, said, &mems) && !(pick.keys.is_empty() && f.miss.is_empty()) {
        f.legend_n = 0;
        mems = thin(&f, said);
    }
    for short in [full.split('・').next().unwrap_or(""), ""] {
        if bad(&f, said, &mems) {
            shown.set(short);
        }
    }
    f.pick = if let Some(l) = one {
        let li = at(&l.key).unwrap_or(0);
        Some(Picked::One { color: sc.lot_color(li), name: name(l), split: l.split, lt: shown.get().into() })
    } else {
        (!pick.keys.is_empty()).then(|| Picked::Set {
            word: if said { pick.word().into() } else { String::new() },
            n: pick.keys.len(),
            more: sizes.len() - mems.len(),
            mems: mems.map(|i| (sc.all[set[i]].key.clone(), names[i].clone(), i == on)).collect(),
        })
    };
    f
}

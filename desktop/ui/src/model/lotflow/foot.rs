//! 図の下の段（段 G2c-4h-2。今の画面の lgFoot・lgFootFit）: 探す欄・色の凡例・選んだロット（か使い方の一言）・描いた数。
//! 横に入らないときは、軽い物から順に畳む。

use super::steps::{lt, name, names, run_of, SPLIT};
use super::{FitNote, Scene, SWATCH_GAP};
use serde::Serialize;

/// 探す欄の幅（ふつう・詰めた形の下限）と、段の中の間
pub const FIND: f32 = 118.;
const FIND_MIN: f32 = 80.;
/// 溢れと見ない端数（今の画面の spill と同じ。入る入らないの境で、画面の倍率の丸めで畳み方が変わらないように）
const SPILL: f32 = 0.5;
pub const GAP: f32 = 12.;
pub const LEGEND_GAP: f32 = 10.;
/// この PC で色を替えている印
pub const OVER: &str = "⟲ この PC";
/// 狭いときの印（OVER の頭の字だけ。戻す口「⟲ 組んだ色…に戻す」と同じ字。青い地だけにしない）
pub const OVER_MARK: &str = "⟲";
/// 隣どうしを 2 色で分ける凡例の、短い形（何を分けるかは「色 ▾」の名が、何色かは見本が言う）
pub const ALT: &str = "交互";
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
        /// 畳んだ札のキー（「＋n ▾」）
        more: Vec<String>,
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
    /// 色の凡例を短い名（short_name）で出すか
    pub brief: bool,
    /// 「色 ▾」に色分けの名を出すか
    pub named: bool,
    /// 「色 ▾」の替えた印を「この PC」の字で出すか（畳むと OVER_MARK の 1 字）
    pub tag: bool,
}

/// 段に並べる物
pub(super) struct Row<'a> {
    pub w: f32,
    pub legend: &'a [(Vec<u32>, String)],
    pub legend_more: usize,
    /// 凡例の名に短い形があるか（LT の長さの範囲・隣どうしの 2 色）
    pub brief: bool,
    pub shown: Option<&'a (String, usize, usize)>,
    pub note: Option<&'a FitNote>,
    /// 「▼ あと n レーン」の字
    pub cue: &'a str,
    pub color: &'a super::face::Button,
    /// 引き出しを出すか（頭が LT を言うので、札では繰り返さない）
    pub det: bool,
}

impl Row<'_> {
    fn legend_w(&self, sc: &Scene, k: usize, brief: bool) -> f32 {
        let word = |t: &str| (sc.measure)(t, 12., true);
        let one = |(cs, t): &(Vec<u32>, String)| {
            cs.len() as f32 * 12. + (cs.len() as f32 - 1.) * SWATCH_GAP + 4. + word(if brief { short_name(t) } else { t })
        };
        let more = self.legend.len() - k + self.legend_more;
        let rest = if more > 0 { LEGEND_GAP + (sc.measure)(&format!("ほか {more}"), 12., false) } else { 0. };
        self.legend[..k].iter().map(one).sum::<f32>() + LEGEND_GAP * k.saturating_sub(1) as f32 + rest
    }

    /// 「色 ▾」の幅（左の間も。余白 8・枠 1・点 17・間 5。名と「この PC」の印）
    fn color_w(&self, sc: &Scene, named: bool, tag: bool) -> f32 {
        let plain = |t: &str| (sc.measure)(t, 12., false);
        let name = if named { 5. + (sc.measure)(&self.color.name, 12., true) } else { 0. };
        let tag = if self.color.over { 5. + 8. + (sc.measure)(if tag { OVER } else { OVER_MARK }, 11., true) } else { 0. };
        GAP + 18. + 17. + 5. + plain("色") + name + tag + 5. + plain("▾")
    }

    /// 右の物（描いた数・前から描く）の幅（左の間も）
    fn right_w(&self, sc: &Scene, order: bool) -> f32 {
        let word = |t: &str| (sc.measure)(t, 12., true);
        // 描いていないロットがあれば、一覧を開く口（余白 6・枠 1・▾）
        let shown = |(o, n, all): &(String, usize, usize)| {
            GAP + word(&shown_text(o, *n, *all, order)) + if n < all { 14. + 4. + (sc.measure)("▾", 10., true) } else { 0. }
        };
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

/// 凡例の短い名（「短い 〜23.0h」→「短い」・「途中（まだ流れている）」→「途中」・「隣の鋳造番号を 2 色で交互」→「交互」）。
/// 値の名をそのまま出す凡例には使わない（Row.brief）
pub fn short_name(t: &str) -> &str {
    if t.ends_with(ALT) {
        return ALT;
    }
    t.split([' ', '（']).next().unwrap_or(t)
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
    let mut f = Foot {
        find: pick.find.clone(),
        find_w: FIND,
        legend_n: row.legend.len(),
        order: true,
        named: true,
        tag: true,
        ..Default::default()
    };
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
    let more_w = |n: usize| if n > 0 { word(&format!("＋{n}")) + 14. + 4. + (sc.measure)("▾", 10., true) + 6. } else { 0. };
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
        let legend = if f.legend_n > 0 { GAP + row.legend_w(sc, f.legend_n, f.brief) } else { 0. };
        f.find_w + row.color_w(sc, f.named, f.tag) + legend + area + row.right_w(sc, f.order)
    };
    let find_w = |f: &Foot| (plain(if f.find.is_empty() { "キーで探す" } else { &f.find }) + 18.).clamp(FIND_MIN, FIND);
    let bad = |f: &Foot, said: bool, mems: &std::ops::Range<usize>| need(f, said, mems) > row.w + SPILL;
    // 使い方の一言 → 凡例の範囲の字 →（選んでいなければ）探す欄・描いた数の順の名 →「この PC」→ 色の凡例を後ろから（1 つは残す）→ 色分けの名 → 札の言い方 → 札を入るだけ → 探す欄 → 描いた数の順の名 → 色の凡例
    if bad(&f, said, &mems) {
        f.hint = false;
    }
    if bad(&f, said, &mems) {
        f.brief = row.brief;
    }
    // 何色が何かと、何で色分けしたかは、探す欄の広さと順の名より先に残す（図に多い色の意味が「ほか 3」に隠れていた）
    if pick.keys.is_empty() && f.miss.is_empty() {
        if bad(&f, said, &mems) {
            f.find_w = find_w(&f);
        }
        if bad(&f, said, &mems) {
            f.order = false;
        }
    }
    if bad(&f, said, &mems) {
        f.tag = false;
    }
    while f.legend_n > 1 && bad(&f, said, &mems) {
        f.legend_n -= 1;
    }
    if bad(&f, said, &mems) {
        f.named = false;
    }
    if one.is_none() && bad(&f, said, &mems) {
        said = false;
    }
    let thin = |f: &Foot, said: bool| {
        // 札のほかの物を除いた幅（畳んだ数の口の分も）
        let room = row.w + SPILL - need(f, said, &(on..on)) + more_w(sizes.len());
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
        f.find_w = find_w(&f);
        mems = thin(&f, said);
    }
    if bad(&f, said, &mems) {
        f.order = false;
        mems = thin(&f, said);
    }
    if bad(&f, said, &mems) {
        f.legend_n = 0;
        mems = thin(&f, said);
        // 凡例を外して空いたら、色分けの名を戻す（見本も名も無いと、何の色か分からない）
        let named = f.named;
        f.named = true;
        f.named = named || !bad(&f, said, &mems);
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
            more: (0..sizes.len()).filter(|i| !mems.contains(i)).map(|i| sc.all[set[i]].key.clone()).collect(),
            mems: mems.map(|i| (sc.all[set[i]].key.clone(), names[i].clone(), i == on)).collect(),
        })
    };
    f
}

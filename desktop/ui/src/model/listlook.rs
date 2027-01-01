//! 品質の一覧の「表の見せ方」のうち、列と文字（段 G3-2c）: 余白・入り切らない字・左に固定する列の数・行間と、行の高さと位置。
//!
//! 覚えの名前と値は今の画面（lotlist-columns.js の KEY）と同じ。表によらず、この PC で 1 つ。

use super::list::Col;
use super::tabs::memo;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::ops::Range;

/// 左右の余白・左に固定する列の数の上限
pub const PAD_MAX: u8 = 14;
pub const FREEZE_MAX: usize = 4;
/// 行間の名前と、上下の余白
pub const GAPS: [(&str, f32); 5] = [("いちばん詰める", 1.), ("詰める", 2.), ("ふつう", 4.), ("広め", 7.), ("いちばん広い", 11.)];
/// 詰め具合（余白と入り切らない字をまとめて決める）
pub const PACKS: [(&str, u8, Over); 4] =
    [("ゆったり", 12, Over::Ellipsis), ("ふつう", 10, Over::Ellipsis), ("詰める", 4, Over::Ellipsis), ("最も詰める", 1, Over::Clip)];
/// 折り返した字の行の高さ（字 13.5px の 1.35 倍）と、折り返さない行の字の高さ
pub const WRAP_LH: f32 = 18.25;
const LINE: f32 = 20.;
/// 左に固定した列が隠さずに残す、送れる列の幅
const LEFT: f32 = 160.;

/// 入り切らない字。
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Over {
    #[default]
    Ellipsis,
    Clip,
    Wrap,
}

impl Over {
    /// 覚えの字・ボタンの字
    pub const ALL: [(Self, &'static str, &'static str); 3] =
        [(Self::Ellipsis, "ellipsis", "「…」で切る"), (Self::Clip, "clip", "記号なしで切る"), (Self::Wrap, "wrap", "折り返して全部出す")];
}

/// 列と文字の決め。
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct Look {
    pub pad: u8,
    pub over: Over,
    pub freeze: usize,
    /// 行間（GAPS の番号）
    pub gap: usize,
}

/// 覚えの無いときの決め（面では「ふつう」）
impl Default for Look {
    fn default() -> Self {
        Self { pad: 10, over: Over::Ellipsis, freeze: 1, gap: 2 }
    }
}

/// 面の段（上から）。BACK は題の右の「ふつうに戻す」
pub const BACK: usize = 0;
pub const PACK: usize = 1;
pub const PAD: usize = 2;
pub const OVER: usize = 3;
pub const GAP: usize = 4;
pub const HOLD: usize = 5;
pub const SIZE: usize = 6;
pub const LENS: usize = 7;

const KEYS: [&str; 4] = ["tpa.lotlist.cellPad.v1", "tpa.lotlist.overflow.v1", "tpa.lotlist.freeze.v1", "tpa.lotlist.rowGap.v1"];
/// 一覧の拡大（%。元の id ごと）と、つまみ 1 回で動く幅
const SIZE_KEY: &str = "tpa.lotlist.zoom.v2";
const TICK_KEY: &str = "tpa.lotlist.zoomStep.v1";
const SIZES: (i64, i64) = (60, 200);
pub const TICKS: [i64; 4] = [5, 10, 20, 25];

impl Look {
    pub fn read(ui_state: &Value) -> Self {
        let v = KEYS.map(|k| memo(ui_state, k));
        // 覚えの数は字でも書ける（今の画面の +値 と同じに読む）
        let n = |v: &Value| v.as_f64().or_else(|| v.as_str()?.trim().parse().ok()).filter(|n| n.is_finite());
        Self {
            pad: n(&v[0]).map_or(10, |n| n.clamp(0., f64::from(PAD_MAX)) as u8),
            over: Over::ALL.iter().find(|o| v[1] == o.1).map_or(Over::Ellipsis, |o| o.0),
            freeze: n(&v[2]).map_or(1, |n| n.clamp(0., FREEZE_MAX as f64) as usize),
            gap: n(&v[3]).filter(|n| *n != 0.).map_or(2, |n| n.clamp(1., 5.) as usize - 1),
        }
    }

    /// 覚えに書く名前と値。
    pub fn kept(self) -> [(&'static str, Value); 4] {
        let over = Over::ALL.iter().find(|o| o.0 == self.over).map_or("ellipsis", |o| o.1);
        let v = [json!(self.pad), json!(over), json!(self.freeze), json!(self.gap + 1)];
        let mut v = v.into_iter();
        KEYS.map(|k| (k, v.next().unwrap_or_default()))
    }

    /// 上下の余白・折り返さない行の高さ・見出しの高さ。
    pub fn row_pad(self) -> f32 {
        GAPS[self.gap].1
    }
    pub fn row_h(self) -> f32 {
        LINE + 2. * self.row_pad()
    }
    pub fn head_h(self) -> f32 {
        LINE - 1. + 2. * self.row_pad()
    }

    /// 折り返して n 行になった行の高さ（下の線の分を入れる）。
    pub fn tall(self, n: usize) -> f32 {
        (n as f32 * WRAP_LH + 1. + 2. * self.row_pad()).max(self.row_h())
    }

    /// 面の段 row の選びを、キーで by だけ動かした形（端では止まる）。詰め具合がどれでもないときは「ふつう」から。
    pub fn step(self, row: usize, by: isize) -> Self {
        let go = |at: usize, last: usize| at.saturating_add_signed(by).min(last);
        match row {
            PACK => {
                let p = PACKS[self.pack().map_or(1, |i| go(i, PACKS.len() - 1))];
                Self { pad: p.1, over: p.2, ..self }
            }
            PAD => Self { pad: go(self.pad.into(), PAD_MAX.into()) as u8, ..self },
            OVER => {
                let at = Over::ALL.iter().position(|o| o.0 == self.over).unwrap_or(0);
                Self { over: Over::ALL[go(at, Over::ALL.len() - 1)].0, ..self }
            }
            GAP => Self { gap: go(self.gap, GAPS.len() - 1), ..self },
            HOLD => Self { freeze: go(self.freeze, FREEZE_MAX), ..self },
            _ => self,
        }
    }

    /// 当たっている詰め具合。
    pub fn pack(self) -> Option<usize> {
        PACKS.iter().position(|p| (p.1, p.2) == (self.pad, self.over))
    }

    /// 左に留める列の数。窓の幅 w に送れる列が残る分だけ（残らないと、横に送っても何も見えない）。
    pub fn still(self, cols: &[Col], w: f32) -> usize {
        let mut x = 0.;
        let fit = |c: &&Col| {
            x += c.width;
            x + LEFT <= w
        };
        cols.iter().take(self.freeze).take_while(fit).count()
    }
}

/// 行の位置（折り返すと行ごとに高さが違う）。測っていないページは、折り返さない行の高さで見込む。
#[derive(Clone, Debug, PartialEq)]
pub struct Rows {
    pub count: usize,
    base: f32,
    size: usize,
    /// ページ → その中の行の下の端（ページの頭から）
    pages: BTreeMap<usize, Vec<f32>>,
}

impl Default for Rows {
    fn default() -> Self {
        Self::new(0, LINE, 1)
    }
}

impl Rows {
    pub fn new(count: usize, base: f32, size: usize) -> Self {
        Self { count, base, size: size.max(1), pages: BTreeMap::new() }
    }

    pub fn measured(&self, page: usize) -> bool {
        self.pages.contains_key(&page)
    }

    /// ページの行の高さを入れる。
    pub fn put(&mut self, page: usize, tall: impl IntoIterator<Item = f32>) {
        let mut y = 0.;
        let ends = tall.into_iter().map(|h| {
            y += h;
            y
        });
        let ends = ends.collect::<Vec<f32>>();
        self.pages.insert(page, ends);
    }

    /// 行 i の上の端（i が数と同じなら、いちばん下）。
    pub fn top(&self, i: usize) -> f32 {
        let (p, k) = (i / self.size, i % self.size);
        let more = |(_, e): (&usize, &Vec<f32>)| e.last().map_or(0., |y| y - e.len() as f32 * self.base);
        let before = (p * self.size) as f32 * self.base + self.pages.range(..p).map(more).sum::<f32>();
        let inside = |e: &Vec<f32>| k.checked_sub(1).map_or(0., |k| e.get(k).or(e.last()).copied().unwrap_or(0.));
        before + self.pages.get(&p).map_or(k as f32 * self.base, inside)
    }

    pub fn all(&self) -> f32 {
        self.top(self.count)
    }

    /// 上から y の所にある行。
    pub fn at(&self, y: f32) -> usize {
        let (mut lo, mut hi) = (0, self.count);
        while lo < hi {
            let mid = (lo + hi) / 2;
            if self.top(mid + 1) <= y {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        lo
    }

    /// y から高さ h の間に、少しでも見えている行。
    pub fn seen(&self, y: f32, h: f32) -> Range<usize> {
        let from = self.at(y.max(0.));
        let mut to = from;
        while to < self.count && self.top(to) < y + h {
            to += 1;
        }
        from..to
    }

    /// 高さを替えた後も、いちばん上に見えている行を同じ所に留める送りの量（old で y まで送っていたとき）。
    pub fn keep(&self, old: &Self, y: f32) -> f32 {
        let i = old.at(y).min(self.count);
        // 行の中ほどまで送っていたら、同じ割合の所
        let part = (y - old.top(i)) / (old.top(i + 1) - old.top(i)).max(1.);
        self.top(i) + part * (self.top((i + 1).min(self.count)) - self.top(i))
    }
}

/// 見本に使う字: 読み終えた行のうち、長めの値（32 字まで）。無ければ日時。
pub fn sample<'a>(texts: impl IntoIterator<Item = &'a str>) -> String {
    let mut best = "2025-09-17T08:15:00";
    let len = |s: &str| s.encode_utf16().count();
    for t in texts {
        if len(t) > len(best) && len(t) <= 32 {
            best = t;
        }
    }
    best.to_string()
}

/// 元 id の一覧の拡大（%）。
pub fn size(ui_state: &Value, id: &str) -> i64 {
    memo(ui_state, SIZE_KEY)[id].as_i64().filter(|z| (SIZES.0..=SIZES.1).contains(z)).unwrap_or(100)
}

pub fn tick(ui_state: &Value) -> i64 {
    memo(ui_state, TICK_KEY).as_i64().filter(|s| TICKS.contains(s)).unwrap_or(10)
}

/// 刻み tick で止まれる、いちばん近い大きさ（どの刻みでも 100% に止まるように、100% から数える）。
pub fn fit_size(to: i64, tick: i64) -> i64 {
    let n = ((to - 100) as f64 / tick as f64).round() as i64;
    100 + n.clamp((SIZES.0 - 100) / tick, (SIZES.1 - 100) / tick) * tick
}

/// 元 id の拡大を覚える（100% は書かない。覚えの名と、書く値）。
pub fn keep_size(ui_state: &Value, id: &str, to: i64) -> (&'static str, Value) {
    let mut all = memo(ui_state, SIZE_KEY).as_object().cloned().unwrap_or_default();
    all.remove(id);
    if to != 100 {
        all.insert(id.into(), to.into());
    }
    (SIZE_KEY, all.into())
}

pub fn keep_tick(tick: i64) -> (&'static str, Value) {
    (TICK_KEY, tick.into())
}

/// 「表の見せ方」の面の見せる値。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Vm {
    pub look: Look,
    pub pack: Option<usize>,
    /// 左に固定する列を選ぶ札（しない の右。固定しているか・押せるか）
    pub heads: Vec<(String, bool, bool)>,
    pub sample: String,
}

pub fn view(look: Look, cols: &[Col], sample: String) -> Vm {
    let head = |(i, c): (usize, &Col)| (c.label.clone(), i < look.freeze, i < FREEZE_MAX);
    let heads = cols.iter().take(FREEZE_MAX + 2).enumerate().map(head).collect();
    Vm { look, pack: look.pack(), heads, sample }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::list::Side;

    fn col(w: f32) -> Col {
        let t = String::new;
        Col { key: t(), label: t(), width: w, align: Side::Left, head: Side::Left, lot: false, sort: None, locked: false, tint: None }
    }
    fn state(v: [&str; 4]) -> Value {
        json!({"keys": KEYS.iter().zip(v).filter(|x| !x.1.is_empty()).map(|(k, v)| (k.to_string(), json!(v))).collect::<serde_json::Map<_, _>>()})
    }

    /// 拡大は元ごとに覚え、どの刻みでも 100% に止まり、範囲の外へは出ない
    #[test]
    fn size_is_kept_per_source() {
        let st = |v: Value| json!({"keys": {SIZE_KEY: v.to_string()}});
        let ui = st(json!({"lot": 120, "src:wip": 900}));
        assert_eq!((size(&ui, "lot"), size(&ui, "src:wip"), size(&Value::Null, "lot")), (120, 100, 100));
        assert_eq!(keep_size(&ui, "src:wip", 80).1, json!({"lot": 120, "src:wip": 80}));
        assert_eq!(keep_size(&ui, "lot", 100).1, json!({"src:wip": 900}));
        assert_eq!([(125, 10), (300, 25), (10, 25), (96, 20), (0, 5)].map(|(to, t)| fit_size(to, t)), [130, 200, 75, 100, 60]);
        assert_eq!((tick(&Value::Null), tick(&json!({"keys": {TICK_KEY: "25"}})), tick(&json!({"keys": {TICK_KEY: "7"}}))), (10, 25, 10));
    }

    #[test]
    fn the_look_reads_and_keeps_what_the_other_screen_keeps() {
        let plain = Look::default();
        assert_eq!(Look::read(&json!({})), plain);
        assert_eq!(Look::read(&state(["\"x\"", "\"zz\"", "null", "0"])), plain);
        let far = Look { pad: 14, over: Over::Wrap, freeze: 4, gap: 4 };
        assert_eq!(Look::read(&state(["99", "\"wrap\"", "9", "9"])), far);
        assert_eq!(Look::read(&state(["-3", "\"clip\"", "0", "1"])), Look { pad: 0, over: Over::Clip, freeze: 0, gap: 0 });
        assert_eq!(far.kept(), [(KEYS[0], json!(14)), (KEYS[1], json!("wrap")), (KEYS[2], json!(4)), (KEYS[3], json!(5))]);
        assert_eq!((plain.row_h(), plain.head_h(), far.row_h()), (28., 27., 42.));
        assert_eq!((plain.pack(), far.pack(), Look { pad: 1, over: Over::Clip, ..far }.pack()), (Some(1), None, Some(3)));
        // 折り返しても、1 行なら折り返さない行と同じ高さ
        assert_eq!((plain.tall(0), plain.tall(1), plain.tall(3)), (28., 28., 63.75));
    }

    #[test]
    fn keys_move_each_choice_and_stop_at_the_ends() {
        let l = Look::default();
        assert_eq!((l.step(PACK, 1), l.step(PACK, -1).pad), (Look { pad: 4, ..l }, 12));
        assert_eq!(Look { pad: 1, over: Over::Clip, ..l }.step(PACK, 1), Look { pad: 1, over: Over::Clip, ..l });
        // どの詰め具合でもない形からは「ふつう」へ
        assert_eq!(Look { pad: 7, ..l }.step(PACK, 1), l);
        assert_eq!(
            (l.step(PAD, 1).pad, Look { pad: PAD_MAX, ..l }.step(PAD, 1).pad, Look { pad: 0, ..l }.step(PAD, -1).pad),
            (11, PAD_MAX, 0)
        );
        assert_eq!((l.step(OVER, -1).over, l.step(OVER, 1).step(OVER, 1).step(OVER, 1).over), (Over::Ellipsis, Over::Wrap));
        assert_eq!((l.step(GAP, 1).gap, Look { gap: 4, ..l }.step(GAP, 1).gap), (3, 4));
        assert_eq!((l.step(HOLD, -1).step(HOLD, -1).freeze, Look { freeze: FREEZE_MAX, ..l }.step(HOLD, 1).freeze), (0, FREEZE_MAX));
        assert_eq!(l.step(BACK, 1), l);
    }

    #[test]
    fn frozen_columns_leave_room_to_scroll() {
        let look = Look { pad: 10, over: Over::Ellipsis, freeze: 3, gap: 2 };
        let cols = [100., 200., 300., 50.].map(col);
        assert_eq!((look.still(&cols, 1000.), look.still(&cols, 700.), look.still(&cols, 200.)), (3, 2, 0));
        assert_eq!(Look { freeze: 0, ..look }.still(&cols, 1000.), 0);
    }

    #[test]
    fn rows_of_different_heights_stay_where_they_were() {
        let mut r = Rows::new(10, 10., 4);
        assert_eq!((r.all(), r.at(35.), r.seen(35., 20.)), (100., 3, 3..6));
        let old = r.clone();
        r.put(0, [10., 30., 10., 10.]);
        r.put(2, [20., 10.]);
        assert_eq!((r.top(1), r.top(2), r.top(4), r.top(8), r.top(9), r.all()), (10., 40., 60., 100., 120., 130.));
        assert_eq!((r.at(39.), r.at(40.), r.at(119.), r.at(999.)), (1, 2, 8, 10));
        assert_eq!((r.seen(125., 50.), r.seen(-5., 12.)), (9..10, 0..1));
        // 上のページの高さが分かっても、見ていた行（5 行目の中ほど）が動かない
        assert_eq!(r.keep(&old, 45.), 65.);
        assert_eq!((r.keep(&old, 0.), r.keep(&old, 15.)), (0., 25.));
        assert_eq!((r.measured(0), r.measured(1)), (true, false));
        // まだ何も読んでいない形からも移れる
        assert_eq!((r.keep(&Rows::default(), 0.), Rows::default().seen(0., 99.), Rows::default().all()), (0., 0..0, 0.));
    }

    #[test]
    fn the_sample_is_a_long_value_but_not_too_long() {
        assert_eq!(sample(["短い"]), "2025-09-17T08:15:00");
        let long = "あ".repeat(33);
        assert_eq!(sample(["12345678901234567890", long.as_str(), "x"]), "12345678901234567890");
        let v = view(
            Look { pad: 1, over: Over::Clip, freeze: 2, gap: 0 },
            &[col(1.), col(1.), col(1.), col(1.), col(1.), col(1.), col(1.)],
            String::new(),
        );
        assert_eq!(
            v.heads.iter().map(|h| (h.1, h.2)).collect::<Vec<_>>(),
            [(true, true), (true, true), (false, true), (false, true), (false, false), (false, false)]
        );
    }
}

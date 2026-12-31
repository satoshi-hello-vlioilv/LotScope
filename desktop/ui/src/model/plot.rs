//! 図の下絵（段 G4-2）: 軸の決まりが形ごとに違う図（積み上げ・ドーナツ・ツリーマップ…）を、置き場の決まった印（四角・線・面・点・字）の
//! 並びで表す。形ごとの関数は下絵を返すだけで、描く所（view::plot）・指を置いたときの説明・明細を開く鍵は、どの形でも同じ 1 つ。

mod control;
mod flow;
mod part;
mod rank;
mod relate;
mod spread;

use super::panel::{self, arr, axis_fs, label_fmt, label_mode, panel_fmt, ref_lines, s, RefLine};
use super::screen::Measure;
use super::tip::{Area, Zone};
use super::trend::{self, CatAxis, DotForm, Key, Leg, LegMark, LEGEND_H};
use super::{fmt, look, series, slice::truthy};
use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;

/// 印の色。決まった色か、枠（昼・夜）で替わる役の色。
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub enum Tone {
    Raw(u32),
    /// 補助線・底の線・軸の字・値の字・墨の字・地
    Grid,
    Base,
    Axis,
    Value,
    Ink,
    Surface,
    /// 塗った色の上の字（白い字に、地の色を濃くした縁）
    Over(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub enum At {
    Start,
    Middle,
    End,
}

/// 図の字 1 つ（y は字の下の線・w は使ってよい幅）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Word {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub fs: f32,
    pub at: At,
    pub bold: bool,
    pub tone: Tone,
    /// 傾き（度。0 は横）
    pub rot: u16,
}

impl Word {
    /// 細い字にして、大きさを決める。
    pub fn plain(&mut self, fs: f32) {
        (self.bold, self.fs) = (false, fs);
    }
}

/// 印 1 つ。後の印が上に載る。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum Mark {
    /// 四角（r … 角の丸み・key … 押すと開く明細・styled … スタイル〈角丸・影など〉を当てる系列の棒）
    Box {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        tone: Tone,
        op: f32,
        key: Option<Key>,
        title: String,
        styled: bool,
    },
    /// 点の並びで囲んだ面
    Area {
        pts: Vec<(f32, f32)>,
        tone: Tone,
        op: f32,
    },
    Line {
        pts: Vec<(f32, f32)>,
        tone: Tone,
        width: f32,
    },
    Word(Word),
}

/// 図 1 つ。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Plot {
    /// 描けないわけ（空なら描く）
    pub empty: String,
    pub w: f32,
    pub h: f32,
    pub marks: Vec<Mark>,
    /// 基準線: 横（値が縦）と縦（値が横）
    pub refs: Vec<RefLine>,
    pub vrefs: Vec<RefLine>,
    pub zones: Vec<Zone>,
    /// 凡例の段（図の上。書式で「下」なら下）
    pub legend: Vec<Vec<Leg>>,
    pub legend_below: bool,
    /// 縦に送っても残す、図の上の高さ（ヒートマップの物差しと列の名）
    pub head: f32,
    /// 描いた値の端（下・上。散布図は横の下・上も）: 並べた図の軸と濃さを、描いた分だけでそろえる
    #[serde(skip)]
    pub reach: Vec<f64>,
}

impl Plot {
    /// 上の段（y より上の印。送っても残す）と、残りに分ける。
    pub fn split(mut self, y: f32) -> (Plot, Plot) {
        let top = |m: &Mark| match m {
            Mark::Box { y, .. } => *y,
            Mark::Area { pts, .. } | Mark::Line { pts, .. } => pts.iter().map(|p| p.1).fold(f32::MAX, f32::min),
            Mark::Word(x) => x.y,
        };
        let (head, mut rest): (Vec<Mark>, Vec<Mark>) = std::mem::take(&mut self.marks).into_iter().partition(|m| top(m) < y);
        for m in &mut rest {
            match m {
                Mark::Box { y: at, .. } | Mark::Word(Word { y: at, .. }) => *at -= y,
                Mark::Area { pts, .. } | Mark::Line { pts, .. } => pts.iter_mut().for_each(|p| p.1 -= y),
            }
        }
        for z in &mut self.zones {
            z.area = z.area.up(y);
        }
        let band = Plot { h: y, marks: head, zones: Vec::new(), refs: Vec::new(), vrefs: Vec::new(), ..self.clone() };
        (band, Plot { h: self.h - y, marks: rest, legend: Vec::new(), ..self })
    }
}

/// 下絵で描く形か（ほかの形は、それぞれの係か後の段）。
pub fn has(visual: &str) -> bool {
    matches!(visual, "stack" | "stack100" | "hstack" | "hstack100" | "donut" | "treemap" | "pareto" | "waterfall")
        || matches!(visual, "hist" | "box" | "violin" | "heat" | "scatter")
        || matches!(visual, "control" | "xbar" | "diag45" | "sankey" | "swimlane")
}

/// 図と、下の知らせ。
pub fn plot(p: &Value, d: &Value, w: f32, h: f32, measure: Measure) -> (Plot, String) {
    let c = Draw::new(p, d, (w, h), measure);
    if arr(&d["measures"]).is_empty() || series::row_leaves(d).is_empty() {
        return c.none(super::ptable::EMPTY);
    }
    match s(p, "visual") {
        v @ ("stack" | "stack100") => part::stack(c, v == "stack100"),
        v @ ("hstack" | "hstack100") => part::hstack(c, v == "hstack100"),
        "donut" => part::donut(c),
        "pareto" => rank::pareto(c),
        "waterfall" => rank::waterfall(c),
        "hist" => spread::hist(c),
        v @ ("box" | "violin") => spread::boxes(c, v == "violin"),
        "heat" => relate::heat(c),
        "scatter" => relate::scatter(c),
        "control" => control::control(c),
        "xbar" => control::xbar(c),
        "diag45" => control::diag45(c),
        "sankey" => flow::sankey(c),
        "swimlane" => flow::swimlane(c),
        _ => part::treemap(c),
    }
}

/// 同じロットが 2 つの項目にあると、項目の数を足した計は重複の無い数より大きい
const LAPS: &str = "ロット数は重なりを含みます";
const MINUS: &str = "0 より小さい値は描いていません";
/// 種類が多くて切れた答えの「その他」は、行の計（重複の無い数）から出した列を引いた残り
const LEFT_LOTS: &str = "その他は、出したロットを除いた数です";
/// 違う値（重量と数量など）を 1 本に積んだとき
const MIXED: &str = "違う値を足して積んでいます";
/// 凡例に名前が入りきらないとき
const HINT: &str = "色の名前は、棒を指すと出ます";
/// 行の種類が多すぎて、来なかった行の分を正しく数えられないとき
const FEWER: &str = "行が多く、下位の分は実際より少なめです";
/// 並べたパレート図の線の読み方
const CUM: &str = "線は累積の割合";
/// ロリポップの数が隣と重なって書けないとき
pub const NARROW_DOT: &str = "書けない数は、点を指すと出ます";
/// 棒に入らない数値ラベルがあるとき
const NARROW: &str = "入らない数は、棒を指すと出ます";
/// 書式で決めた軸の範囲を、棒が超えたとき
const PAST: &str = "軸の範囲を超える棒は途中まで";
/// 積み上げの軸の最小が 0 より大きく、下の種類が隠れるとき
const LOW: &str = "軸の最小より下は描いていません";
/// パレート図に、使わない縦軸の最小が決めてあるとき
const FROM_ZERO: &str = "縦軸は 0 から（最小は使いません）";
/// 軸の上の端を超えたか（割り切れない小数や、小数 2 桁に丸めた割合を足した揺れ〈100.01%〉は見ない）。
fn beyond(v: f64, top: f64) -> bool {
    v > top + top.abs() * 1e-3
}

/// 色の上の字: 薄い色（灰の「その他」・淡い 2 周目の色・パステル）の上は濃い字、ほかは白い字（濃い縁つき）。
fn on(color: u32) -> Tone {
    if look::white_contrast(color) < 3. {
        Tone::Value
    } else {
        Tone::Over(color)
    }
}

/// 幅に入らない知らせは、指し方の案内を短くし、見れば分かることから省く（「広げると出ます」が切れて読めなかった。数の無い四角があることは最後まで言う）。
pub fn fit_note(note: String, w: f32, measure: Measure) -> String {
    fit_note_with(note, w, measure, MORE)
}

/// 「新しい方の 5 行まで」→「新しい 5 行」。
fn newest_short(x: &str) -> String {
    let n = x.strip_prefix("新しい方の ").and_then(|x| x.strip_suffix(" 行まで"));
    n.map_or(x.to_string(), |n| format!("新しい {n} 行"))
}

/// 一覧の集計表の図の知らせ（図の幅は、表との境目を引いて広げる）。
pub fn fit_note_list(note: String, w: f32, measure: Measure) -> String {
    fit_note_with(note, w, measure, MORE_LIST)
}

fn fit_note_with(note: String, w: f32, measure: Measure, more: &str) -> String {
    let long = measure(&note, 12., false) > w;
    let note = if long { note.replace(spread::BAND, "（淡い帯）") } else { note };
    let mut xs: Vec<&str> = note.split('・').collect();
    let over = |xs: &[&str]| measure(&xs.join("・"), 12., false) > w;
    if over(&xs) {
        xs.iter_mut().filter(|x| [NARROW, NARROW_TILE, NARROW_DOT, NARROW_MID, NARROW_CELL].contains(x)).for_each(|x| *x = NARROW_ANY);
    }
    if over(&xs) {
        for lead in [part::FINE, "図ごとに"] {
            xs.iter_mut().for_each(|x| *x = x.strip_prefix(lead).unwrap_or(x));
        }
    }
    let drop = |xs: &mut Vec<&str>, hint: &str| {
        if measure(&xs.join("・"), 12., false) > w {
            xs.retain(|x| *x != hint);
        }
    };
    [spread::WHISK, SMALL, HINT, BROKEN, CUM].iter().for_each(|x| drop(&mut xs, x));
    // 何件描いたかは残し、言い方だけを縮める（図の読み方の方が、広げれば出ることより先に要る）
    for tail in DRAWN {
        if over(&xs) {
            xs.iter_mut().for_each(|x| *x = x.strip_suffix(tail).unwrap_or(x));
        }
    }
    // 数の無い箱があることは、中央値の読み方に含めて短く言う。日付は横軸で分かり、赤い丸は見れば分かる
    if over(&xs) && xs.contains(&NARROW_ANY) {
        if let Some(x) = xs.iter_mut().find(|x| **x == spread::MID) {
            *x = spread::MID_TIP;
            xs.retain(|x| *x != NARROW_ANY);
        }
    }
    // 読み方は、「＝」を省いた短い言い方で残す
    for (a, b) in [(spread::WIDE_IS, spread::WIDE), (spread::DIA_IS, spread::DIA), (spread::DOTS_ARE, spread::DOTS)] {
        if over(&xs) {
            xs.iter_mut().filter(|x| **x == a).for_each(|x| *x = b);
        }
    }
    let short: Vec<String> = xs.iter().map(|x| newest_short(x)).collect();
    let read = xs.contains(&spread::MID_TIP);
    if over(&xs) && (read || xs.contains(&spread::WIDE)) {
        xs.iter_mut().zip(&short).for_each(|(x, s)| *x = s);
    }
    if read {
        // 丸は描いてあるのに読み方が無いのがいちばん困るので、◆ の読み方を先に落とす
        [spread::DIA, spread::DOTS].iter().for_each(|x| drop(&mut xs, x));
    }
    if over(&xs) {
        xs.iter_mut().filter(|x| **x == NARROW_NAME).for_each(|x| *x = NARROW_NAME_SHORT);
    }
    [NARROW_NAME_SHORT, NARROW_ANY].iter().for_each(|x| drop(&mut xs, x));
    // ほとんどの数が無い図の断りは、落とさずに短く言う
    if over(&xs) && xs.contains(&FEW_CELLS) {
        xs.iter_mut().filter(|x| **x == FEW_CELLS).for_each(|x| *x = NARROW_ANY);
        drop(&mut xs, relate::BLANK_OUT);
    }
    // 印の読み方と（空欄）の断りは、短い言い方で残す
    for (a, b) in [(control::RUN_IS, "■＝同じ側に 9 点以上"), (control::NO_PLACE, "（空欄）は除外")] {
        if over(&xs) {
            xs.iter_mut().filter(|x| **x == a).for_each(|x| *x = b);
        }
    }
    // 除いた群の数は、短い言い方で残す
    let lone = xs.iter().position(|x| x.contains("だけの群（"));
    let brief = lone.and_then(|i| xs[i].split_once("だけの群（")).and_then(|x| x.1.split_once('）'));
    let brief = brief.map(|x| format!("1 つだけの群 {} は除外", x.0));
    if let (true, Some(i), Some(t)) = (over(&xs), lone, &brief) {
        xs[i] = t;
    }
    // 限界が目安であることは、短い言い方で残す
    let rough = xs.iter().position(|x| x.starts_with("群の大きさは ") && x.contains("目安"));
    let brief = rough.map(|i| xs[i].split_once("平均の ").and_then(|x| x.1.split_once(' ')).map_or("", |x| x.0));
    let brief = brief.map(|n| format!("限界は n={n} の目安"));
    if let (true, Some(i), Some(t)) = (over(&xs), rough, &brief) {
        xs[i] = t;
    }
    drop(&mut xs, control::LIMITS_XR);
    if over(&xs) {
        xs.iter_mut().filter(|x| **x == control::UNTOLD).for_each(|x| *x = NARROW_ANY);
    }
    // それでも入らなければ、終わりの物から「続きは…」に替える（途中で切れると、どんな断りかが読めない）
    if over(&xs) && xs.contains(&control::ROUGH) {
        xs.iter_mut().filter(|x| **x == control::ROUGH).for_each(|x| *x = "限界は目安");
    }
    if over(&xs) {
        // 描いていない範囲の図のことは、続きのありかと 1 つに言う（どちらも広げれば出る）
        let more = if xs.contains(&control::NO_LOW) { control::NO_LOW_MORE } else { more };
        xs.retain(|x| *x != control::NO_LOW);
        xs.push(more);
        while xs.len() > 2 && over(&xs) {
            let last = xs.len() - 2;
            // 限界が目安であることは、落とす前にいちばん短い言い方で
            if brief.as_deref() == Some(xs[last]) {
                xs[last] = "限界は目安";
            } else {
                xs.remove(last);
            }
        }
    }
    xs.join("・")
}

/// 描いた数の知らせの、省いてよい終わり
const DRAWN: [&str; 3] = ["を描いています（広げると出ます）", "（広げると出ます）", "を描いています"];
/// 箱ひげ図・バイオリンの中央値が隣と重なって書けないとき
pub const NARROW_MID: &str = "書けない中央値は、指すと出ます";
/// ヒートマップの升に数が入らないとき
pub const NARROW_CELL: &str = "入らない数は、升を指すと出ます";
/// 半分より多い升に数が入らないとき（どの図でも、この断りは落とさない）
pub const FEW_CELLS: &str = "升の数は、指すと出ます";

/// 点の名前が、ほかの名前・線と重なって書けないとき
const NARROW_NAME: &str = "書けない名前は、点を指すと出ます";
const NARROW_NAME_SHORT: &str = "名前は指すと出ます";
/// 図の上に 1 段で書く傾向の数の高さ
const STRIP: f32 = 18.;
const STRIP_GAP: f32 = 12.;
/// 入らない知らせの続きのありか
const MORE: &str = "続きは広げると出ます";
const MORE_LIST: &str = "続きは幅を広げると出ます";
/// まとめた「その他」の棒を途中で切ったとき（切れ目も見える）
const BROKEN: &str = "その他の棒は途中まで";
/// 数が入らないときの短い断り
const NARROW_ANY: &str = "数は指すと出ます";
/// ツリーマップの、小さい四角をまとめたとき（灰の四角にも「その他」と書く）
const SMALL: &str = "小さい分は「その他」に";
/// ツリーマップの四角に数が入らないとき
const NARROW_TILE: &str = "入らない数は、四角を指すと出ます";
/// 答えに来る行の種類の上限（窓の答えの決まり。これより多い表は、残りが来ない）
const ROWS_MAX: usize = 2000;

pub use control::OFF_LINE;
pub use flow::is_newest;
pub use part::{kinds, pile_top};
pub use rank::reach;
pub use relate::heat_need;

/// 描いていない分の断りか（並べた図では「ほか n 設備」のすぐ後ろに置く: 終わりに置くと、幅が足りないとき先に落ちた）。
pub fn warns(x: &str) -> bool {
    [
        OUTSIDE,
        PAST,
        LOW,
        MINUS,
        FROM_ZERO,
        OFF_REF,
        FEW_CELLS,
        spread::RAW,
        spread::NO_BLANK,
        control::NO_PLACE,
        control::NO_LOW,
        control::LONE,
        control::ROUGH,
        control::LONE_BLANK,
        control::OUT_IS,
        control::NO_LCL_XR,
        control::NO_LIMITS_MANY,
        control::NO_BAND_MANY,
        control::UNTOLD,
        control::OLD_COLS,
        flow::DEEPER,
        control::SOME_COLS,
    ]
    .contains(&x)
}

/// 並べた図の読み方の順: 範囲の外を描いていないこと → 赤い ◆ の読み方 → （空欄）を除いたこと → ほか
/// （幅が足りないとき、終わりの物から落ちる）。
pub fn signs_first(marks: &mut [String]) {
    let first = [OUTSIDE, control::OUT_IS, control::NO_PLACE];
    marks.sort_by_key(|x| first.iter().position(|y| x == y).unwrap_or(first.len()));
}

/// 赤い印の色の、白い地の上の字
const ALERT_INK: u32 = 0xa5372c;
/// 赤い印（外れ値・最小二乗の直線）
const ALERT: u32 = 0xc9564a;
/// 書式で決めた軸の範囲の外の値があるとき
pub(super) const OUTSIDE: &str = "軸の範囲の外は描いていません";
/// 横の範囲の外にある縦の基準線があるとき
const OFF_REF: &str = "範囲の外の基準線は描いていません";
/// 横の面（傾向の数の表）の幅・1 行の高さ
const SIDE_W: f32 = 236.;
const SIDE_ROW: f32 = 19.;

/// 足して全体にならない値の、言い方（「平均など」か「表し方「累計」の値」）。
fn no_sum_name(m: &Value) -> String {
    if s(m, "role") == "calc" {
        "計算（率・差など）の値".into()
    } else if per_name(m).is_some() {
        "割った値".into()
    } else if series::ADDITIVE.contains(&s(m, "agg")) {
        format!("表し方「{}」の値", super::compose::show_name(s(m, "show")))
    } else {
        "平均など".into()
    }
}

/// 「その他」の色
const REST: u32 = 0xa9b4be;

/// 割る数の名前（「稼働直」など）。割った値は、行ごとに割る数が違うので足せない。
/// 別のデータと合わせた計算（率・差など）の式の［ ］は、割る数でなく元の数の名前なので、割る数とは読まない。
fn per_name(m: &Value) -> Option<String> {
    let per = s(m, "per");
    if s(m, "role") == "calc" {
        None
    } else if per.is_empty() {
        super::compose::vars_of(s(m, "expr")).into_iter().next()
    } else {
        Some(per.to_string())
    }
}

/// 足して全体になる値か（件数・ロット数・合計で、累計・前との差などの表し方を当てず、割ってもいない）。
/// across … 列の段を 1 本に積むか（分母が 1 本の中でそろう「行の計に対する %」は足せて、列ごとに分母の違う「列の計に対する %」は足せない）。
fn sums_up(m: &Value, across: bool) -> bool {
    let show = matches!((s(m, "show"), across), ("" | "pct_total", _) | ("pct_col", false) | ("pct_row", true));
    series::ADDITIVE.contains(&s(m, "agg")) && show && per_name(m).is_none()
}

/// 割合の字（今の画面の pct: 小数 1 桁）。
pub fn pct(v: f64) -> String {
    format!("{}%", super::numfmt::to_fixed((v * 1000. + 0.5).floor() / 10., 1))
}

/// 上の線（重ねる字）
pub const BAR: char = '\u{304}';

/// 描く欄: 左・右・上・下の空きを除いた所。
#[derive(Clone, Copy, Debug)]
pub(super) struct Frame {
    pub x0: f32,
    pub x1: f32,
    pub y0: f32,
    pub y1: f32,
}

impl Frame {
    pub fn iw(&self) -> f32 {
        self.x1 - self.x0
    }
    pub fn ih(&self) -> f32 {
        self.y1 - self.y0
    }
}

/// 図を組む係: 答え・書式と、溜めた印。
pub(super) struct Draw<'a> {
    pub p: &'a Value,
    pub d: &'a Value,
    pub w: f32,
    pub h: f32,
    pub measure: Measure<'a>,
    pub fs: f32,
    /// グラフにする値の番号・数値ラベル（上・中）・一覧の集計表の図か
    pub j: usize,
    pub top: bool,
    pub inside: bool,
    pub list: bool,
    /// 名前ごとの色の書式
    pub sfm: Value,
    /// 値の札・目盛りの数の書式
    pub lf: fmt::Fm,
    pub nf: fmt::Fm,
    pub out: Plot,
    /// 傾向の数の表の、何行目からを図の横か上に書いたか（書いていなければ、どの行も下の知らせで言う）
    told: usize,
    /// 答えの升（行の鍵・列の鍵 → 値の並び。行の数だけ頭から探すと、行の多い表で 2 乗に重くなる）
    cells: Cells<'a>,
}

type Cells<'a> = HashMap<(Vec<&'a str>, Vec<&'a str>), &'a [Value]>;

fn cells_of(d: &Value) -> Cells<'_> {
    fn key(x: &Value) -> Vec<&str> {
        arr(x).iter().filter_map(Value::as_str).collect()
    }
    arr(&d["cells"]).iter().map(|x| ((key(&x["r"]), key(&x["c"])), arr(&x["v"]))).collect()
}

impl<'a> Draw<'a> {
    fn new(p: &'a Value, d: &'a Value, (w, h): (f32, f32), measure: Measure<'a>) -> Self {
        let (fm, ms) = (&p["fmt"], arr(&d["measures"]));
        let j = (p["body"]["chartAt"].as_u64().unwrap_or(0) as usize).min(ms.len().saturating_sub(1));
        let (top, inside) = label_mode(p);
        let m = ms.get(j).unwrap_or(&Value::Null);
        let mut lf = label_fmt(fm, m);
        // 箱ひげ・バイオリンの数は、表し方を当てる前の元の数（板厚 1 が「1%」と出た）
        if s(m, "show").starts_with("pct_") && !matches!(s(p, "visual"), "box" | "violin" | "xbar") {
            lf.suffix = Some("%".into()); // 割合の「54.5」が、ロット数に読めた
        }
        let nf = fmt::Fm { suffix: lf.suffix.clone(), ..panel_fmt(fm) };
        let legend_below = s(fm, "legend") == "bottom";
        let out = Plot {
            empty: String::new(),
            w,
            h,
            marks: Vec::new(),
            refs: Vec::new(),
            vrefs: Vec::new(),
            zones: Vec::new(),
            legend: Vec::new(),
            legend_below,
            head: 0.,
            reach: Vec::new(),
        };
        Self {
            p,
            d,
            w,
            h,
            measure,
            fs: axis_fs(p),
            j,
            top,
            inside,
            list: truthy(&p["list"]),
            sfm: series::ser_fmt(fm, ms),
            lf,
            nf,
            out,
            told: usize::MAX,
            cells: cells_of(d),
        }
    }

    pub fn none(mut self, why: &str) -> (Plot, String) {
        self.out.empty = why.to_string();
        (self.out, String::new())
    }

    pub fn measures(&self) -> &'a [Value] {
        arr(&self.d["measures"])
    }

    /// 並べた図の 1 つで、種類の色を全部の設備で決めてあるか。
    pub fn many(&self) -> bool {
        !arr(&self.p["_kinds"]).is_empty()
    }

    /// 値の字が幅 w に入るか。
    pub fn holds(&self, t: &str, w: f32) -> bool {
        self.wide(t, self.fs, true) + 2. <= w
    }

    /// 足し上げる値（件数・ロット数・合計）か。割合・内訳は、足し上げない値では描けない。表し方（累計・前との差など）を当てた値も、
    /// 足して全体になるのは、総計に対する % と、図の向きに合う計に対する % だけ（sums_up）。
    pub fn adds(&self) -> bool {
        let across = s(self.p, "visual").contains("stack") && !arr(&self.d["dims"]["cols"]).is_empty();
        sums_up(&self.measures()[self.j], across)
    }

    /// 図の数の計が、表の数と違うわけ（重なりを含むロット数・描けない負の値）。total … 描いた数の計。
    pub fn untold(&self, total: f64, minus: bool, came: usize) -> String {
        let m = &self.measures()[self.j];
        let whole =
            self.value(&[], &[], self.j).filter(|w| s(m, "agg") == "lots" && s(m, "show").is_empty() && self.adds() && total > *w + 0.5);
        let lots = whole.map_or(String::new(), |w| format!("{LAPS}・重複なしは {}", fmt::num(w)));
        // 重複の無い総計から、重なりを含む計を引いて残りを出すので、来なかった行の分は実際より少ない
        let few = s(m, "agg") == "lots" && self.kinds(came) > came;
        // 来なかった行の計が負なら、描いた計が表の総計より大きい
        let below = !few
            && self.adds()
            && self.kinds(came) > came
            && self.value(&[], &[], self.j).is_some_and(|w| total - w > w.abs() * 1e-9 + 1e-6);
        notes(&[&lots, if few { FEWER } else { "" }, if minus || below { MINUS } else { "" }])
    }

    /// 下と上の端（panel::tight_range）。whole … 値がどれも整数。
    pub fn range(&self, v: f64, whole: bool) -> (f64, f64) {
        // 割合を足した 100.01% で、軸の上が 150% まで空かないように
        let v = if self.lf.suffix.is_some() && beyond(v, 100.) { v } else { v.min(if self.lf.suffix.is_some() { 100. } else { f64::MAX }) };
        panel::tight_range(&self.p["fmt"], v, whole)
    }

    /// 縦（横棒は横）の目盛りを置く割合。上の端が 1.5・2.5・3（× 10 の何乗か）なら、刻みがきりの良い数になるように 3 つか 5 つに分ける。
    /// len … 目盛りの並ぶ長さ・whole … 値がどれも整数の図の上の端（trend::whole_top）。
    pub fn steps(len: f32, (lo, top): (f64, f64), whole: f64) -> &'static [f32] {
        let m = top / 10f64.powf(top.max(1e-9).log10().floor());
        let n = panel::TIGHT.iter().find(|x| lo == 0. && (x.0 - m).abs() < 1e-9 && (top / x.1).fract() == 0.).map_or(0, |x| x.1 as usize);
        if n > 0 && len >= if n > 3 { 110. } else { 80. } {
            trend::EVEN[n - 1]
        } else {
            trend::fr_of(len, whole)
        }
    }

    /// 範囲を超えて途中で切れた棒の切れ目（白い斜めの線。at … 切れた端の近くの真ん中・half … 棒の太さの半分）。
    pub fn tear(&mut self, (x, y): (f32, f32), half: f32, across: bool) {
        let n = half + 2.;
        let l = if across { vec![(x - 3., y + n), (x + 3., y - n)] } else { vec![(x - n, y + 3.), (x + n, y - 3.)] };
        self.line(l, Tone::Surface, 3.);
    }

    /// 横の字の置き方（切れない所を探す: trend::roomy_axis）。
    pub fn roomy_axis(&self, names: &[String], x0: f32, x1: f32) -> (f32, CatAxis) {
        trend::roomy_axis(names, (x0, x1), (self.h, self.fs), trend::x_rot(&self.p["fmt"]), &[], self.measure)
    }

    /// 並びの順に意味のある図（管理図・時のレーン）の横の字: 傾けずに、重ならない間隔で間引く（書式で向きを決めていれば、その向き）。
    pub fn seq_axis(&self, names: &[String], x0: f32, x1: f32) -> (f32, CatAxis) {
        if trend::x_rot(&self.p["fmt"]) > 0 {
            return self.roomy_axis(names, x0, x1);
        }
        let slot = (x1 - x0) / names.len().max(1) as f32;
        let short: Vec<String> = names.iter().map(|t| self.fit(t, slot.max(120.), self.fs, false)).collect();
        let need = short.iter().map(|t| self.wide(t, self.fs, false)).fold(0., f32::max) + 12.;
        let every = (need / slot).ceil().max(1.) as usize;
        let ticks = short.into_iter().enumerate().map(|(i, t)| if i % every == 0 { t } else { String::new() });
        (x0, CatAxis { extra: 0., rot: 0, every, ticks: ticks.collect() })
    }

    /// 横の字の下までの高さ（傾けた字は、字の始まりが線に近い）。
    pub fn below(&self, ca: &CatAxis) -> f32 {
        ca.extra + if ca.rot > 0 { 18. } else { 24. }
    }

    /// 行の種類の本当の数（答えに来るのは ROWS_MAX まで。n … 来た行の数）。
    pub fn kinds(&self, n: usize) -> usize {
        self.d["truncated"]["rows"].as_u64().filter(|_| n >= ROWS_MAX).map_or(n, |k| (k as usize).max(n))
    }

    /// 描ける行の種類の数（came … 来た行・n … うち値のある行）。切れた答えでは、来なかった行の値の有る無しは分からないので、全部の種類。
    pub fn kinds_drawn(&self, came: usize, n: usize) -> usize {
        let all = self.kinds(came);
        if all > came {
            all
        } else {
            n
        }
    }

    /// 行の種類が多くて切れた答えから、大きい順に選んだとき（来なかった種類に、もっと大きい物があるかもしれない）。
    pub fn picked(&self) -> String {
        let n = series::row_leaves(self.d).len();
        if self.kinds(n) > n {
            format!("大きい順は、並びの先頭 {} 種類の中から", fmt::num(n as f64))
        } else {
            String::new()
        }
    }

    /// 行の種類が多すぎて答えに来なかった分: 総計から来た行の計 sum を引いた残りと、その種類の数。n … 来た行の数（値の無い行も。上位 n を決めた図は、残りを入れない）。
    /// signed … 負の残りも返す（滝グラフ。重なりのあるロット数の負の残りは、重なりの分なので返さない）。
    pub fn unseen(&self, n: usize, sum: f64, signed: bool) -> Option<(f64, usize)> {
        let kinds = self.kinds(n);
        let left = self.value(&[], &[], self.j)? - sum;
        let below = signed && left < 0. && s(&self.measures()[self.j], "agg") != "lots";
        // 小数を足した揺れ（1e-10 ほど）は、残りと見ない（値の無い「その他」が出た）
        let any = left > sum.abs() * 1e-9 + 1e-6;
        (self.adds() && kinds > n && (any || below)).then_some((left, kinds - n))
    }

    pub fn meas_name(&self) -> String {
        series::name(self.measures(), &self.measures()[self.j])
    }

    pub fn wide(&self, t: &str, fs: f32, bold: bool) -> f32 {
        (self.measure)(t, fs, bold)
    }

    pub fn fit(&self, t: &str, w: f32, fs: f32, bold: bool) -> String {
        trend::fit_w(t, w, fs, bold, self.measure)
    }

    /// 名前の色（書式で決めていればその色 → 並べた図で決めた色 → own）。
    pub fn color(&self, name: &str, own: u32) -> u32 {
        series::color_of(&self.sfm, name).or_else(|| self.kind_color(name)).unwrap_or(own)
    }

    /// 並べた図の、どの設備でも同じになる色（種類の名前の並び _kinds の順に配る。設備ごとに配ると、同じ種類が違う色になる）。
    fn kind_color(&self, name: &str) -> Option<u32> {
        let i = arr(&self.p["_kinds"]).iter().position(|k| k == name)?;
        let pal = super::look::base_colors(self.p);
        // 種類が色の数を超えたら、2 周目は淡い色で（同じ色が、隣の図では別の種類になる取り違えを防ぐ）
        let round = i / pal.len();
        (round < 2).then(|| if round == 0 { pal[i] } else { super::look::lighten(pal[i % pal.len()], 0.5) })
    }

    /// 行 r・列 c の値（j 番目）。
    pub fn value(&self, r: &[String], c: &[String], j: usize) -> Option<f64> {
        let key = (r.iter().map(String::as_str).collect(), c.iter().map(String::as_str).collect());
        self.cells.get(&key).and_then(|v| panel::num_of(v.get(j)))
    }

    /// 凡例を置き、残りの高さを図に渡す（書式の凡例「なし」と低い図では出さない）。入りきらない名があれば false（系列を減らして置き直す）。
    pub fn legend(&mut self, items: Vec<Leg>) -> bool {
        let least = if self.list { 96. } else { 150. };
        self.legend_from(items, least)
    }

    /// least … 凡例を出すいちばん低い図の高さ。
    pub fn legend_from(&mut self, items: Vec<Leg>, least: f32) -> bool {
        self.h = self.out.h;
        self.out.legend.clear();
        if s(&self.p["fmt"], "legend") == "none" || items.is_empty() || self.h < least {
            return true;
        }
        let most = match self.h {
            h if self.list && h >= 260. => 3,
            h if self.list && h >= 150. => 2,
            _ => 1,
        };
        let rows = trend::wrap_legend(items, self.w, most, self.measure);
        let all = !rows.iter().flatten().any(|l| l.mark == LegMark::More);
        self.h = (self.h - LEGEND_H * rows.len() as f32).max(60.);
        self.out.legend = rows;
        all
    }

    pub fn word(&mut self, text: impl Into<String>, (x, y): (f32, f32), w: f32, at: At, tone: Tone) -> &mut Word {
        let (bold, text) = (!matches!(tone, Tone::Axis), self.barred(text.into(), (x, y), at, tone));
        self.out.marks.push(Mark::Word(Word { text, x, y, w, fs: self.fs, at, bold, tone, rot: 0 }));
        match self.out.marks.last_mut() {
            Some(Mark::Word(x)) => x,
            _ => unreachable!("いま入れた字"),
        }
    }

    /// 平均の印「X̄」の上の線は、線の印で引く（重ねる字 U+0304 は、字体で右へずれて「X¯」に見えた）。戻りは線を除いた字。
    fn barred(&mut self, text: String, (x, y): (f32, f32), at: At, tone: Tone) -> String {
        let bold = !matches!(tone, Tone::Axis);
        let plain = text.replace(BAR, "");
        let whole = self.wide(&plain, self.fs, bold);
        let x = match at {
            At::Start => x,
            At::Middle => x - whole / 2.,
            At::End => x - whole,
        };
        let mut head = String::new();
        for part in text.split(BAR).collect::<Vec<_>>().split_last().map_or(&[][..], |p| p.1) {
            head += part;
            let last = head.chars().last().map_or(0., |c| self.wide(&c.to_string(), self.fs, bold));
            let (end, y) = (x + self.wide(&head, self.fs, bold), y - self.fs * 0.86);
            self.line(vec![(end - last + 0.5, y), (end - 0.5, y)], tone, 1.2);
        }
        plain
    }

    /// 色の印（10×10）。
    pub fn swatch(&mut self, (x, y): (f32, f32), color: u32) {
        let (tone, op) = (Tone::Raw(color), 1.);
        self.out.marks.push(Mark::Box { x, y, w: 10., h: 10., r: 2., tone, op, key: None, title: String::new(), styled: false });
    }

    /// 点（at を真ん中に、半径 r）。
    pub fn dot(&mut self, (x, y): (f32, f32), r: f32, tone: Tone) {
        let d = r * 2.;
        self.out.marks.push(Mark::Box { x: x - r, y: y - r, w: d, h: d, r, tone, op: 1., key: None, title: String::new(), styled: false });
    }

    pub fn line(&mut self, pts: Vec<(f32, f32)>, tone: Tone, width: f32) {
        self.out.marks.push(Mark::Line { pts, tone, width });
    }

    /// 系列の棒 1 つ（指を置くと title・押すと key の明細）。
    pub fn bar(&mut self, (x, y, w, h): (f32, f32, f32, f32), color: u32, op: f32, key: Option<Key>, title: String) {
        self.out.zones.push(Zone::new(Area::Rect(x, y, w, h), title.clone()));
        self.out.marks.push(Mark::Box { x, y, w, h, r: 0., tone: Tone::Raw(color), op, key, title, styled: true });
    }

    /// 塗った四角（押せず、説明も無い）。
    pub fn fill(&mut self, (x, y, w, h): (f32, f32, f32, f32), tone: Tone, op: f32) {
        self.out.marks.push(Mark::Box { x, y, w, h, r: 0., tone, op, key: None, title: String::new(), styled: false });
    }

    /// 段の重なった名（「（空欄） / 調質 T6」）が入らないとき、後ろの段の名を残して前を切る（前だけが残って、どれも同じ名に見えた）。
    pub fn fit_tail(&self, name: &str, room: f32) -> String {
        let wide = |t: &str| self.wide(t, self.fs, false);
        let Some((head, tail)) = name.rsplit_once(" / ").filter(|_| wide(name) > room) else {
            return self.fit(name, room, self.fs, false);
        };
        let rest = room - wide(&format!(" / {tail}"));
        if rest >= self.fs * 2. {
            return format!("{} / {tail}", self.fit(head, rest, self.fs, false));
        }
        self.fit(&format!("…{tail}"), room, self.fs, false)
    }

    /// 右に傾向の数の表を置き、残りの幅を図に渡す（一覧の集計表の、広い図だけ）。
    /// 狭い図では、図の上に 1 段で書き、その高さを返す（入らない分は頭の行から除き、下の知らせで言う。said 行より後ろは除かない）。
    pub fn side(&mut self, title: &str, rows: &[(&str, String)], said: usize) -> f32 {
        let wide = self.side_fits(rows.len(), self.w - 760. + SIDE_W);
        self.side_if(wide, title, rows, said)
    }

    /// 横に余る幅 room と図の高さに、n 行の表が入るか。
    pub fn side_fits(&self, n: usize, room: f32) -> bool {
        room >= SIDE_W && self.h >= n as f32 * SIDE_ROW + 32.
    }

    /// wide なら横の表に、そうでなければ図の上の 1 段に。
    pub fn side_if(&mut self, wide: bool, title: &str, rows: &[(&str, String)], said: usize) -> f32 {
        if !wide {
            let need = |c: &Self, i: usize| -> f32 {
                rows[i..].iter().map(|(k, v)| c.wide(k, c.fs, false) + c.wide(v, c.fs, true) + 6. + STRIP_GAP).sum::<f32>() + 8. - STRIP_GAP
            };
            // 組になる数（X̄ の平均・UCL・LCL）の途中からは始めない
            let of = |i: usize| rows[i].0.split_once('の').map(|x| x.0);
            let whole = |i: usize| i == 0 || of(i).is_none() || of(i) != of(i - 1);
            self.told = (0..said).find(|i| whole(*i) && need(self, *i) <= self.w).unwrap_or(said);
            let mut x = 8.;
            for (k, v) in &rows[self.told..] {
                let (kw, vw) = (self.wide(k, self.fs, false) + 4., self.wide(v, self.fs, true) + 2.);
                if x + kw + vw > self.w {
                    break;
                }
                self.word(*k, (x, 12.), kw, At::Start, Tone::Axis);
                self.word(v.clone(), (x + kw, 12.), vw, At::Start, Tone::Value);
                x += kw + vw + STRIP_GAP;
            }
            return STRIP;
        }
        let (x0, x1) = (self.w - SIDE_W + 24., self.w - 8.);
        let title = self.fit(title, x1 - x0, self.fs, true);
        self.word(title, (x0, 16.), x1 - x0, At::Start, Tone::Ink);
        for (i, (k, v)) in rows.iter().enumerate() {
            let y = 24. + SIDE_ROW * i as f32;
            self.line(vec![(x0, y), (x1, y)], Tone::Grid, 1.);
            self.word(*k, (x0, y + 14.), 110., At::Start, Tone::Axis);
            self.word(v.clone(), (x1, y + 14.), 110., At::End, Tone::Ink);
        }
        (self.w, self.told) = (self.w - SIDE_W, 0);
        0.
    }

    /// 傾向の数の i 行目を、図の横か上に書いたか（書いたなら、下の知らせでは繰り返さない）。
    pub fn told(&self, i: usize) -> bool {
        i >= self.told
    }

    /// 縦の基準線の名前のために、上に空ける帯。
    pub fn ref_band(&self) -> f32 {
        if arr(&self.p["fmt"]["refs"]).is_empty() {
            0.
        } else {
            panel::REF_BAND
        }
    }

    /// 0 から始めない軸の範囲（箱ひげ・散布図）: 並べた図では全部の図の端（_extent）でそろえ、基準線も入れる。i … 0 が縦・1 が横。
    pub fn span(&self, (lo, hi): (f64, f64), i: usize) -> (f64, f64, Vec<f64>) {
        let ext = arr(&self.p["_extent"]);
        let end = |k: usize, own: f64| ext.get(2 * i + k).and_then(Value::as_f64).unwrap_or(own);
        let (mut lo, mut hi) = (end(0, lo), end(1, hi));
        if i > 0 {
            return super::bubble::nice_range(lo, hi);
        }
        for v in arr(&self.p["fmt"]["refs"]).iter().filter_map(|r| r["value"].as_f64()) {
            (lo, hi) = (lo.min(v), hi.max(v));
        }
        let own = super::bubble::nice_range(lo, hi);
        let r = super::bubble::range_fix(&self.p["fmt"], own.clone());
        // 決めた端の外に値の全部があるとき、幅の無い軸（同じ数が並ぶ目盛り）にしない
        if r.1 - r.0 < (own.1 - own.0) * 1e-6 {
            let (a, b, ticks) = super::bubble::nice_range(r.0, r.0 + own.1 - own.0);
            return (r.0, b, ticks.into_iter().filter(|t| *t >= a.max(r.0)).collect());
        }
        r
    }

    /// 注意の線と字の色（管理限界の赤・中心線の緑・点をつなぐ青）: 字は昼の枠で濃い赤に（白い地で 4.27 しか無かった）、夜の枠では明るく。
    pub fn sign(&self, c: u32, text: bool) -> u32 {
        if look::frame_of(self.p) == "night" {
            look::lighten(c, 0.45)
        } else if text && c == ALERT {
            ALERT_INK
        } else {
            c
        }
    }

    /// 縦の目盛りの字に要る、左の空き。
    pub fn gutter(&self, r: &(f64, f64, Vec<f64>)) -> f32 {
        let wide = r.2.iter().map(|t| self.wide(&self.nf.nf(*t), self.fs, false)).fold(0., f32::max);
        (wide + 12.).max(44.)
    }

    /// 0 から始めない縦の目盛り（詰まるときは 1 つおき）。
    pub fn span_axis(&mut self, f: &Frame, r: &(f64, f64, Vec<f64>)) {
        let at = |t: f64| panel::frac_of(t, r.0, r.1);
        let gap = match r.2.as_slice() {
            [a, .., b] if r.2.len() > 2 => (at(*b) - at(*a)) * f.ih() / (r.2.len() - 1) as f32,
            _ => f32::MAX,
        };
        let every = if gap < 16. { 2 } else { 1 };
        let ticks: Vec<_> = r.2.iter().step_by(every).map(|t| (at(*t), self.nf.nf(*t))).collect();
        self.y_axis(f, &ticks);
    }

    /// 縦の目盛り（割合と字）と補助線。
    pub fn y_axis(&mut self, f: &Frame, ticks: &[(f32, String)]) {
        let grid = self.p["fmt"]["grid"].as_bool() != Some(false);
        for (k, t) in ticks {
            let y = f.y1 - f.ih() * k;
            if grid {
                self.line(vec![(f.x0, y), (f.x1, y)], Tone::Grid, 1.);
            }
            self.word(t.clone(), (f.x0 - 6., y + 4.), f.x0 - 8., At::End, Tone::Axis);
        }
    }

    /// 横の目盛り（値が横に伸びる図）。端の字は描く所からはみ出さない側へ寄せる。
    pub fn x_axis(&mut self, f: &Frame, ticks: &[(f32, String)]) {
        self.x_ticks(f, ticks, false);
    }

    /// under … 端の目盛りの数も、図の外の余白に入るなら線の真下に書く。
    fn x_ticks(&mut self, f: &Frame, ticks: &[(f32, String)], under: bool) {
        let grid = self.p["fmt"]["grid"].as_bool() != Some(false);
        for (k, t) in ticks {
            let x = f.x0 + f.iw() * k;
            if grid {
                self.line(vec![(x, f.y0), (x, f.y1)], Tone::Grid, 1.);
            }
            let half = self.wide(t, self.fs, false) / 2.;
            let at = match *k {
                _ if under && x - half >= 0. && x + half <= self.w => At::Middle,
                k if k <= 0. => At::Start,
                k if k >= 1. => At::End,
                _ => At::Middle,
            };
            self.word(t.clone(), (x, f.y1 + 14.), f.iw() / 2., at, Tone::Axis);
        }
    }

    /// 項目の名（折る・傾ける・間引くは cat_axis）と、底の線。
    pub fn cats(&mut self, f: &Frame, ca: &CatAxis) {
        let slot = f.iw() / ca.ticks.len().max(1) as f32;
        for (i, t) in ca.ticks.iter().enumerate().filter(|x| !x.1.is_empty()) {
            let x = f.x0 + slot * (i as f32 + 0.5);
            for (k, l) in t.split('\n').enumerate() {
                let y = f.y1 + 16. + k as f32 * (self.fs + 2.);
                self.word(l, (x, y), (slot * ca.every as f32 - 4.).max(8.), At::Middle, Tone::Axis).rot = ca.rot;
            }
        }
        self.line(vec![(f.x0, f.y1), (f.x1, f.y1)], Tone::Base, 1.);
    }

    /// 横の基準線（値が縦の図）: 名前は線の右の端の上。near（左・右・上・下）に掛かるなら、掛かる物のいちばん少ない端（右上 → 右下 → 左上 → 左下）。
    pub fn refs(&mut self, f: &Frame, at: impl Fn(f64) -> f32, near: &[[f32; 4]]) {
        let fs = self.fs;
        let mut refs = ref_lines(&self.p["fmt"], at);
        for r in &mut refs {
            // 図の幅に入らない名は、枠の外であることを矢印だけで言う（縦の目盛りの字に載った）
            if self.wide(&r.text, fs, true) + 6. > f.iw() {
                r.text = r.text.replace(panel::OUT_OF, if r.at < (f.y0 + f.y1) / 2. { " ↑" } else { " ↓" });
                r.text = self.fit(&r.text, f.iw() - 6., fs, true);
            }
            r.tw = self.wide(&r.text, fs, true) + 4.;
            let (right, left, up, low) = (f.x1 - 2., f.x0 + 2. + r.tw, r.at - 4., r.at + 13.);
            let hits = |(x, y): &(f32, f32)| {
                let over = near.iter().filter(|q| x - r.tw < q[1] && q[0] < *x && y - 11. < q[3] && q[2] < y + 3.).count();
                over + if *y > f.y1 { near.len() + 1 } else { 0 }
            };
            let spot = [(right, up), (right, low), (left, up), (left, low)].into_iter().min_by_key(hits).unwrap_or((right, up));
            (r.segs, r.tx, r.ty) = (vec![(f.x0, f.x1)], spot.0, spot.1);
            self.out.zones.push(Zone::new(Area::Line(f.x0, r.at, f.x1, r.at), r.tip.clone()));
        }
        self.out.refs = refs;
    }

    /// 縦の基準線（値が横の図）: 名前は上の帯（REF_BAND）の中。
    pub fn vrefs(&mut self, f: &Frame, at: impl Fn(f64) -> f32) -> &'static str {
        let fs = self.fs;
        let mut refs = ref_lines(&self.p["fmt"], at);
        let all = refs.len();
        // 描く所の外の線は描かず、そう言う（ヒストグラムの横の範囲は、答えの値で決まる）
        refs.retain(|r| r.at >= f.x0 - 0.5 && r.at <= f.x1 + 0.5);
        for r in &mut refs {
            r.tw = self.wide(&r.text, fs, true) + 4.;
            let right = r.at + 3. + r.tw <= self.w;
            (r.segs, r.tx, r.ty) = (vec![(f.y0 - panel::REF_BAND, f.y1)], if right { r.at + 3. } else { r.at - 3. - r.tw }, f.y0 - 4.);
            self.out.zones.push(Zone::new(Area::Line(r.at, f.y0, r.at, f.y1), r.tip.clone()));
        }
        let off = if refs.len() < all { OFF_REF } else { "" };
        self.out.vrefs = refs;
        off
    }
}

/// 色の印の付いた凡例 1 つ。
pub(super) fn leg(name: &str, color: u32) -> Leg {
    Leg { name: name.to_string(), color, mark: LegMark::Bar, form: DotForm::Round }
}

/// 下の知らせをつなぐ（空は抜く）。
pub(super) fn notes(xs: &[&str]) -> String {
    xs.iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join("・")
}

/// 図の試験の道具: 形と答えから図と知らせを組む（p … パネルの、形のほかの設定）。
#[cfg(test)]
pub(super) fn drawn(p: &Value, d: &Value, (w, h): (f32, f32)) -> (Plot, String) {
    let wide = |t: &str, fs: f32, _: bool| t.chars().map(|c| if c.is_ascii() { 0.58 } else { 1. }).sum::<f32>() * fs;
    plot(p, d, w, h, &wide)
}

/// 図の試験の道具: 描いた字（字・横・縦）。
#[cfg(test)]
pub(super) fn words(p: &Plot) -> Vec<(&str, f32, f32)> {
    p.marks.iter().filter_map(|m| if let Mark::Word(x) = m { Some((x.text.as_str(), x.x, x.y)) } else { None }).collect()
}

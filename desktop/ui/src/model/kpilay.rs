//! 数字のパネルの置き方（今の画面の dashboard-panels.js の kpi・kpiPair・squeeze と、組む所の ④ 置き方
//! 〈dashboard-editor.js の kpiLayHtml・kfit〉）。
//!
//! 置き方は 2 つの段: 値の並べ方（kpair: 無し＝主と添え・side＝左右に 2 つ・stack＝上下に 2 つ）と、
//! 期間・元の置き場（kmeta: 無し＝数の下・top＝数の上・row＝数の右に横 1 列）。
//! 選んだ置き方は黙って替えない（利用者の報告 2026-11-11）。入りきらなければ数を縮め、それでも入らなければ添え書きを 11px にし、
//! なお入らなければ添え書きを出さない。数が 16px 未満・添え書きを出せない形は「きつい」の印（組む所の ④ で直し方を知らせる）。
//! 大きさを決めるのは描く側でなくここ（字の幅を測る `Measure` を受ける）: 描く側と組む所の知らせが同じ答えを見る。

use super::look::Chip;
use super::panel::Kpi;
use super::screen::Measure;
use serde::Serialize;
use serde_json::Value;

/// 添え書き（.dp-kmeta）の字の大きさ（入らなければ 11px）と行の高さの割り（描く側の line-height 16.2 / 12）。
pub const META_Z: f32 = 12.;
pub const META_MIN: f32 = 11.;
pub const META_LH: f32 = 1.35;
/// 添えの値の段（.dp-ksub 12.5px の 1 行）と、値の名前（.dp-kv>small 12px）の高さ。
pub const SUB_Z: f32 = 12.5;
pub const SUB_H: f32 = 18.;
pub const NAME_Z: f32 = 12.;
pub const NAME_H: f32 = 16.2;
/// 縦に並べる間（.dp-kpi gap 4・.is-pair 6）・左右の札の余白（.dp-kpair.is-side .dp-kv の padding 0 18px と仕切りの線 1）・
/// 上下の札の名前と数の間（column-gap 12）と行の間（row-gap 2）。
pub const GAP: f32 = 4.;
pub const PAIR_GAP: f32 = 6.;
pub const SIDE_PAD: f32 = 18.;
pub const STACK_COL: f32 = 12.;
pub const STACK_ROW: f32 = 2.;
/// 数の字の高さの割り（.dp-num の line-height: 縦 1.05・横 1 列 1）と、数がこれより小さいと「きつい」。
pub const NUM_LH: f32 = 1.05;
pub const TIGHT_PX: f32 = 16.;

/// 添えの値（主の数の下に 12.5px で。今の画面の .dp-ksub）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct KSub {
    pub name: String,
    pub text: String,
    pub color: Option<u32>,
}

/// 並べる値 1 つ（名前・数・単位・字の色・明細を開けるか）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct KItem {
    pub name: String,
    pub text: String,
    pub unit: String,
    pub color: Option<u32>,
    pub dr: bool,
}

/// 2 つ以上の値を同じ大きさで並べる（side＝左右・仕切りの線／stack＝上下・数の右端をそろえる）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct KPair {
    pub side: bool,
    pub items: Vec<KItem>,
}

/// 描く大きさ（数の字・添え書きの字・添え書きを出さないか）と、きつい印（今の画面の data-ktight: "16" か "12 hid"。空はきつくない）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Fit {
    pub z: f32,
    pub meta_z: f32,
    pub meta_hid: bool,
    pub tight: String,
    /// 左右に並べた横 1 列の 1 つの欄の幅（今の画面の grid の 1fr が中身の幅に縮む形。どの欄も一番広い欄の幅）。0 は面の幅を同じ割りで分ける
    pub cell: f32,
    /// 上下に並べた形の名前の列と数の列の幅（今の画面の grid の max-content 2 列。行ごとに名前と数をそろえて描く）
    pub name_w: f32,
    pub num_w: f32,
    /// 並べた値が選んだ形（名前の下に数・2 行）のままでは数を一番小さくしても入らないとき、名前と数を 1 行に並べて切らずに見せる
    /// （「ロット数 1,200 ロット │ 製造材質の種類の数 3」。今の画面は切れたまま描く。GPUI が先に直した所。版 3.178.0）。z はこの形で入る大きさ
    pub inline: bool,
}

impl Fit {
    /// 見積もりのまま（大きさを合わせる前）。
    pub fn at(z: f32) -> Fit {
        Fit { z, meta_z: META_Z, meta_hid: false, tight: String::new(), cell: 0., name_w: 0., num_w: 0., inline: false }
    }
}

/// 単位の字の大きさ（.dp-num small: max(12px, .32em)）と、数の後ろの間（.18em）。
pub fn unit_z(z: f32) -> f32 {
    (z * 0.32).max(12.)
}

/// 数と単位の幅。
fn num_w(text: &str, unit: &str, z: f32, bold: bool, m: Measure) -> f32 {
    m(text, z, bold) + if unit.is_empty() { 0. } else { m(unit, unit_z(z), true) + unit_z(z) * 0.18 }
}

/// 書式の字の大きさの割り（.dp-num の nsize）。
pub fn size_rate(fm: &Value) -> f32 {
    match fm["nsize"].as_str().unwrap_or("") {
        "s" => 0.75,
        "l" => 1.25,
        "xl" => 1.5,
        _ => 1.,
    }
}

/// 2 つ以上を並べる形の、字の大きさの見積もり（今の画面の kpiPair の size）。
pub fn pair_size(pair: &KPair, fm: &Value, has_meta: bool, row: bool, w: f32, h: f32) -> f32 {
    let n = pair.items.len().max(1) as f32;
    let z = size_rate(fm);
    let room = h - if has_meta && !row { 20. } else { 0. };
    let wn = if row && has_meta { w * 0.62 } else { w };
    let longest = pair
        .items
        .iter()
        .map(|x| super::panel::js_len(&x.text) as f32 * 0.62 + super::panel::js_len(&x.unit) as f32 * 0.36 + 0.4)
        .fold(0f32, f32::max)
        .max(0.1);
    let by_h = (if pair.side { room - 18. } else { room / n - 14. }) * 0.9 * z;
    let by_w = ((if pair.side { wn / n } else { wn * 0.7 }) - 28.) / longest;
    (72. * z).min(by_h).min(by_w).max(14.).round()
}

/// 数字の大きさを決める（今の画面の kpi・kpiPair の縮め／広げ と squeeze）。w・h は数を描く箱の大きさ。
pub fn fit(k: &Kpi, fm: &Value, w: f32, h: f32, m: Measure) -> Fit {
    let has_meta = !k.meta.is_empty();
    let over = |z: f32, mz: f32, hid: bool| -> bool {
        let meta_h = if has_meta && !hid && !k.row { mz * META_LH } else { 0. };
        match &k.pair {
            None if k.row => z > h + 1. || num_w(&k.text, &k.unit, z, k.bold, m) > w * 0.62,
            None => {
                let need = z * NUM_LH + if k.subs.is_empty() { 0. } else { GAP + SUB_H } + if meta_h > 0. { GAP + meta_h } else { 0. };
                need > h + 1. || num_w(&k.text, &k.unit, z, k.bold, m) > w - 8.
            }
            Some(p) => {
                let n = p.items.len().max(1);
                let wn = if k.row && has_meta { w * 0.62 } else { w };
                let nums: Vec<f32> = p.items.iter().map(|x| num_w(&x.text, &x.unit, z, k.bold, m)).collect();
                let meta_h = if meta_h > 0. { PAIR_GAP + meta_h } else { 0. };
                let (need_w, need_h, fits_w) = if p.side && k.row {
                    // 横 1 列: 欄は中身の幅（一番広い欄にそろう）。数の右に期間・元
                    let natural = side_cell(p, &nums, m) * n as f32;
                    (natural, NAME_H + z * NUM_LH + meta_h, natural <= w + 1.)
                } else if p.side {
                    let cell = wn / n as f32;
                    let fits = nums.iter().enumerate().all(|(i, x)| *x <= cell - side_pad(i) + 0.5);
                    let natural = nums.iter().enumerate().map(|(i, x)| x + side_pad(i)).sum::<f32>();
                    (natural, NAME_H + z * NUM_LH + meta_h, fits)
                } else {
                    let name = p.items.iter().map(|x| m(&x.name, NAME_Z, false)).fold(0f32, f32::max);
                    let natural = name + STACK_COL + nums.iter().copied().fold(0f32, f32::max);
                    (natural, n as f32 * z * NUM_LH + (n - 1) as f32 * STACK_ROW + meta_h, natural <= wn + 1.)
                };
                need_h > h + 1. || !fits_w || (k.row && has_meta && need_w > w * 0.66)
            }
        }
    };
    let mut z = k.size;
    // 縮める（1 つの数は 1px ずつ〈版 3.149.0〉・並べた数は 2px ずつ）
    let step = if k.pair.is_some() { 2. } else { 1. };
    while z > 12. && over(z, META_Z, false) {
        z -= step;
    }
    // 並べた数は、空きがあれば大きくする（高さの 6 割まで。今の画面の kpiPair）
    if let Some(p) = &k.pair {
        let n = p.items.len().max(1) as f32;
        let room = h - if has_meta && !k.row { 20. } else { 0. };
        let cap = (88. * size_rate(fm)).min(if p.side { room } else { room / n } * 0.6);
        while z + 2. <= cap && !over(z + 2., META_Z, false) {
            z += 2.;
        }
    }
    // 選んだ置き方のまま入らない: 添え書きを 11px に → なお入らなければ出さず、数を入るだけ大きくし直す
    let mut mz = META_Z;
    if has_meta && over(z, mz, false) {
        mz = META_MIN;
    }
    let mut hid = false;
    if has_meta && over(z, mz, false) {
        hid = true;
        let cap = 88f32.min(h);
        while z + 2. <= cap && !over(z + 2., mz, true) {
            z += 2.;
        }
    }
    let tight =
        if z < TIGHT_PX || hid || over(z, mz, hid) { format!("{}{}", z.round(), if hid { " hid" } else { "" }) } else { String::new() };
    let mut f = Fit { z, meta_z: mz, meta_hid: hid, tight, ..Fit::at(z) };
    if let Some(p) = &k.pair {
        if over(z, mz, hid) {
            if let Some(zi) = inline_z(k, p, w, h, mz, hid, m) {
                f.z = zi;
                f.inline = true;
                return f;
            }
        }
        let nums: Vec<f32> = p.items.iter().map(|x| num_w(&x.text, &x.unit, z, k.bold, m)).collect();
        if p.side && k.row {
            f.cell = side_cell(p, &nums, m);
        } else if !p.side {
            f.name_w = p.items.iter().map(|x| m(&x.name, NAME_Z, false)).fold(0f32, f32::max).ceil() + 1.;
            f.num_w = nums.iter().copied().fold(0f32, f32::max).ceil() + 1.;
        }
    }
    f
}

/// 名前と数の間（1 行に並べる形。.dp-ksub の span の gap と同じ 6）。
pub const INLINE_GAP: f32 = 6.;

/// 並べた値を 1 行に並べる形の数の字の大きさ（入らなければ None）: 高さは数の行だけ・幅は「名前・間・数」と左右の余白の和。
/// 書式の大きさから 1px ずつ縮め、12px でも入らなければ None（そのまま切れる形で描く）。
fn inline_z(k: &Kpi, p: &KPair, w: f32, h: f32, mz: f32, hid: bool, m: Measure) -> Option<f32> {
    let has_meta = !k.meta.is_empty() && !hid;
    let room = h - if has_meta && !k.row { PAIR_GAP + mz * META_LH } else { 0. };
    let wn = if k.row && has_meta { w * 0.62 } else { w };
    let width = |z: f32| -> f32 {
        p.items
            .iter()
            .enumerate()
            .map(|(i, x)| m(&x.name, NAME_Z, false) + INLINE_GAP + num_w(&x.text, &x.unit, z, k.bold, m) + side_pad(i))
            .sum()
    };
    let mut z = k.size.min((room / NUM_LH).floor());
    while z > 12. && width(z) > wn {
        z -= 1.;
    }
    (z >= 12. && z * NUM_LH.max(1.) <= room + 1. && width(z) <= wn + 1. && NAME_H <= room + 1.).then_some(z)
}

/// 左右に並べた欄の余白（.dp-kv: 0 18。最初の欄は左 0。2 つ目からは左の線 1）。
fn side_pad(i: usize) -> f32 {
    if i == 0 {
        SIDE_PAD
    } else {
        2. * SIDE_PAD + 1.
    }
}

/// 横 1 列の左右の 1 つの欄の幅: 名前と数の広い方に余白を足した物の、全部の欄で一番広い物。
fn side_cell(p: &KPair, nums: &[f32], m: Measure) -> f32 {
    p.items.iter().zip(nums).enumerate().map(|(i, (x, n))| n.max(m(&x.name, NAME_Z, false)) + side_pad(i)).fold(0f32, f32::max).ceil() + 1.
}

// ---- 組む所の ④ 置き方 ----

/// ④ 置き方の見本の札（2 段・3 つずつ）と、きつい形の知らせ。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct KLay {
    /// 値の並べ方（主と添え・左右に 2 つ・上下に 2 つ）。値が 1 つのときは並べる 2 つを押せない
    pub pair: Vec<Chip>,
    pub two: bool,
    /// 期間・元の置き場（期間を下・期間を上・横 1 列）
    pub meta: Vec<Chip>,
    pub note: String,
}

/// 値が 2 つ以上でないと並べられない札の説明（今の画面の disabled の title）。
pub const NEED_TWO: &str = "値が 2 つ以上のときに選べます（② の値に足すと並びます）";

/// ④ の見せる値（p は組んでいるパネル・tight はそのパネルを描いた時のきつい印）。
pub fn klay(p: &Value, tight: &str) -> KLay {
    let fm = &p["fmt"];
    let n = p["body"]["measures"].as_array().map_or(0, Vec::len);
    let pair = fm["kpair"].as_str().unwrap_or("");
    let meta = fm["kmeta"].as_str().unwrap_or("");
    let chip = |key: &str, name: &str, on: bool| Chip { key: key.into(), name: name.into(), tip: String::new(), on };
    KLay {
        pair: vec![
            chip("", "主と添え", pair.is_empty()),
            chip("side", "左右に 2 つ", pair == "side"),
            chip("stack", "上下に 2 つ", pair == "stack"),
        ],
        two: n >= 2,
        meta: vec![chip("", "期間を下", meta.is_empty()), chip("top", "期間を上", meta == "top"), chip("row", "横 1 列", meta == "row")],
        note: note(fm, tight),
    }
}

/// きつい形の知らせ（今の画面の kfit）: 期間・元を出せないときは、出す直し方を・数が小さくなったときは、その大きさを。
pub fn note(fm: &Value, tight: &str) -> String {
    if tight.is_empty() {
        return String::new();
    }
    let kmeta = fm["kmeta"].as_str().unwrap_or("");
    let place = match kmeta {
        "top" => "期間を上",
        "row" => "横 1 列",
        _ => "期間を下",
    };
    let mut it = tight.split(' ');
    let px = it.next().unwrap_or("");
    if it.next().is_some() {
        let how = if kmeta == "row" { "パネルを広くする" } else { "「横 1 列」を選ぶ" };
        format!(
            "このパネルの高さでは「{place}」に期間・元が入らないので、期間・元を出していません（数にマウスを置くと出ます）。パネルを高くするか、{how}と出せます"
        )
    } else {
        format!("このパネルの大きさでは「{place}」に置くと、数が {px}px まで小さくなります。パネルを大きくするか、ほかの置き方を選ぶと数を大きく出せます")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// 字の幅の見積もり（数字・英字は 0.6em・ほかは 1em）。
    fn m(t: &str, z: f32, _: bool) -> f32 {
        t.chars().map(|c| if c.is_ascii() { 0.6 } else { 1. }).sum::<f32>() * z
    }

    fn kpi(p: Value, vals: Value, meta: &str, w: f32, h: f32) -> Kpi {
        // 値の宣言は、値の並びと同じ数（本物の答えと同じ形）
        let ms = [json!({"agg": "lots"}), json!({"agg": "count"}), json!({"agg": "sum", "column": "重量"})];
        let ms = &ms[..vals.as_array().map_or(0, Vec::len)];
        let d = json!({"cells": [{"c": [], "r": [], "v": vals}], "measures": ms});
        super::super::panel::kpi(&p, &d, meta.into(), w, h, &m)
    }

    /// 置き場（期間を上・横 1 列）・添えの値（高さに空きがあるときだけ）・並べる形（値が 2 つ以上のときだけ・3 つまで）。
    #[test]
    fn places_and_pairs() {
        let k = kpi(json!({"source": "src:wip", "fmt": {"kmeta": "top"}}), json!([1200, 30, 5]), "仕掛", 535., 200.);
        assert!(k.top && !k.row && k.pair.is_none());
        assert_eq!(k.subs.iter().map(|x| (x.name.as_str(), x.text.as_str())).collect::<Vec<_>>(), [("件数", "30"), ("重量の合計", "5")]);
        let k = kpi(json!({"source": "src:wip"}), json!([1200, 30]), "仕掛", 535., 60.);
        assert!(k.subs.is_empty(), "低いパネルは添えの値を出さない");
        let k = kpi(json!({"source": "src:wip", "fmt": {"kpair": "side"}}), json!([1200, 30, 5]), "仕掛", 535., 120.);
        let p = k.pair.as_ref().unwrap();
        assert!(p.side && k.subs.is_empty());
        assert_eq!(
            p.items.iter().map(|x| format!("{}|{}{}", x.name, x.text, x.unit)).collect::<Vec<_>>(),
            ["ロット数|1,200ロット", "件数|30件", "重量の合計|5"]
        );
        let k = kpi(json!({"source": "src:wip", "fmt": {"kpair": "stack"}}), json!([1200]), "", 535., 120.);
        assert!(k.pair.is_none(), "値が 1 つなら並べない");
    }

    /// 縮める決まり: 入れば見積もりのまま・低いと縮める・添え書きは 11px → 出さない（そのときは数を入るだけ大きく）・きつい印。
    #[test]
    fn squeeze_and_tight() {
        let k = kpi(json!({"source": "src:wip"}), json!([1200]), "仕掛 元 12/18", 535., 200.);
        assert_eq!((k.fit.meta_z, k.fit.meta_hid, k.fit.tight.as_str()), (12., false, ""));
        assert_eq!(k.fit.z, k.size);
        // 中身 30px: 数と添え書きを上下に重ねる高さが無い → 添え書きを出さず、数は高さいっぱい
        let k = kpi(json!({"source": "src:wip"}), json!([1200]), "仕掛 元 12/18", 535., 30.);
        assert!(k.fit.meta_hid);
        assert!(k.fit.tight.ends_with(" hid"), "{}", k.fit.tight);
        assert!(k.fit.z * NUM_LH <= 31. && k.fit.z >= 26., "{}", k.fit.z);
        // 横 1 列は高さ 30px でも添え書きを横に出せる
        let k = kpi(json!({"source": "src:wip", "fmt": {"kmeta": "row"}}), json!([1200]), "仕掛 元 12/18", 535., 30.);
        assert_eq!((k.fit.meta_hid, k.fit.tight.as_str()), (false, ""));
        // 狭い幅は数が 12px まで縮み、なお入らないので添え書きも出さない（今の画面の squeeze は数が幅に入らないときも添え書きを外す）
        let k = kpi(json!({"source": "src:wip", "fmt": {"kmeta": "row"}}), json!([123456789]), "仕掛", 60., 30.);
        assert_eq!((k.fit.z, k.fit.meta_hid, k.fit.tight.as_str()), (12., true, "12 hid"));
        // 添え書きの無い狭いパネルは、数が 16px 未満で「きつい」（添え書きは外さない）
        let k = kpi(json!({"source": "src:wip"}), json!([123456789]), "", 100., 80.);
        assert!(k.fit.z < TIGHT_PX && !k.fit.meta_hid && k.fit.tight == format!("{}", k.fit.z), "{:?}", k.fit);
        // 並べた数は空きがあれば大きくし、どの数も同じ大きさ
        let k = kpi(json!({"source": "src:wip", "fmt": {"kpair": "side"}}), json!([1200, 30]), "", 535., 200.);
        assert!(k.fit.z > 40. && k.fit.tight.is_empty(), "{:?}", k.fit);
    }

    /// 並べた値が 2 行（名前の下に数）では入らない低いパネルは、名前と数を 1 行に並べて切らない（GPUI が先に直した所）。
    /// きつい印は今の画面と同じ（④ の知らせは同じ字）。2 行で入るパネル・1 行でも入らない狭いパネルは 1 行にしない。
    #[test]
    fn inline_when_two_rows_do_not_fit() {
        for pair in ["side", "stack"] {
            let k = kpi(json!({"source": "src:wip", "fmt": {"kpair": pair}}), json!([1200, 30]), "仕掛", 380., 26.);
            assert!(k.fit.inline && !k.fit.tight.is_empty(), "{pair}: {:?}", k.fit);
            assert!(k.fit.z >= 12. && k.fit.z * NUM_LH <= 27., "{pair}: {:?}", k.fit);
            let k = kpi(json!({"source": "src:wip", "fmt": {"kpair": pair}}), json!([1200, 30]), "", 535., 200.);
            assert!(!k.fit.inline, "{pair}: 2 行で入る");
            let k = kpi(json!({"source": "src:wip", "fmt": {"kpair": pair}}), json!([1200, 30]), "", 60., 26.);
            assert!(!k.fit.inline, "{pair}: 1 行でも入らない");
        }
    }

    /// ④ の札（値が 1 つなら並べる 2 つは押せない）と、きつい形の知らせの字（今の画面の kfit）。
    #[test]
    fn klay_and_note() {
        let p = json!({"visual": "kpi", "fmt": {"kmeta": "row", "kpair": "side"}, "body": {"measures": [{"agg": "lots"}]}});
        let l = klay(&p, "");
        assert_eq!(
            (l.pair.iter().position(|c| c.on), l.meta.iter().position(|c| c.on), l.two, l.note.as_str()),
            (Some(1), Some(2), false, "")
        );
        assert_eq!(
            note(&p["fmt"], "12 hid"),
            "このパネルの高さでは「横 1 列」に期間・元が入らないので、期間・元を出していません（数にマウスを置くと出ます）。パネルを高くするか、パネルを広くすると出せます"
        );
        assert_eq!(
            note(&json!({}), "14"),
            "このパネルの大きさでは「期間を下」に置くと、数が 14px まで小さくなります。パネルを大きくするか、ほかの置き方を選ぶと数を大きく出せます"
        );
        assert!(note(&json!({"kmeta": "top"}), "12 hid").ends_with("「横 1 列」を選ぶと出せます"));
    }

    /// データどうしの計算があれば、計算を先（大きい数）に、元の数はその計に使った数で出す（全部の計だと割り算が合わない）。
    #[test]
    fn a_calc_comes_first_with_the_numbers_it_used() {
        let d = json!({"cells": [{"c": [], "r": [], "v": [649, 24, 2225]}],
            "measures": [{"name": "実績", "role": "", "side": 0}, {"name": "品質", "role": "", "side": 1}, {"name": "率", "role": "calc", "calc": 0, "utext": "%"}],
            "link": {"calcs": [{"terms": {"①": 534, "②": 24}, "span": "2026/09/21〜2026/10/01", "miss": []}]}});
        let k = super::super::panel::kpi(&json!({"source": "work"}), &d, String::new(), 535., 200., &m);
        assert_eq!((k.text.as_str(), k.at.as_slice()), ("2,225", [2, 0, 1].as_slice()));
        assert_eq!(k.subs.iter().map(|x| x.text.as_str()).collect::<Vec<_>>(), ["534", "24"]);
    }
}

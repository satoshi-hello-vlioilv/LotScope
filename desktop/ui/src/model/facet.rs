//! 設備ごとに並べる（esplit の facet。今の画面の dashboard-panels.js の facets）: 設備ごとの答え（d.facets）を、同じ形の小さな図にして
//! 格子に並べる。小さな図は 1 枚のパネルと同じ係（screen::fig）が描き、ここは格子の形・設備の色・そろえた縦軸だけを決める。

use super::panel::{arr, num_of, s};
use super::screen::Body;
use super::{look, series, trend};
use serde_json::{json, Value};

/// 並べた小さな図 1 つ（設備の名前・色の印・中身）。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Facet {
    pub name: String,
    pub color: u32,
    pub body: Body,
}

/// 並べる格子（列の数・1 つの幅と高さ）と、入らない設備の知らせ。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Facets {
    /// 1 段に並べる数（描く側はこの数で段を分ける。幅の足し算の端数に任せて折り返すと 1 つ少なく並んだ）
    pub cols: usize,
    pub cw: f32,
    pub ch: f32,
    pub items: Vec<Facet>,
    pub more: String,
}

/// 小さな図の枠・余白・題の段（.dp-facet の枠 1・左右の余白 6・上 2・下 4・題 18）を除いた中身の大きさ。
pub const PAD_W: f32 = 14.;
pub const PAD_H: f32 = 26.;

/// 格子の形（今の画面の facets: 列の数は、小さな図がパネルの縦横の比に合う数〈数字は横長 2.2・ほかは 1.4〉。最小の大きさ
/// 〈数字 120×64・ほか 200×120〉に入らなければ、入るだけ並べる）→ (列の数・並べる数・1 つの幅・高さ)。
pub fn facet_grid(n: usize, w: f32, h: f32, kpi_like: bool) -> (usize, usize, f32, f32) {
    let (min_w, min_h) = if kpi_like { (120., 64.) } else { (200., 120.) };
    let ratio: f32 = if kpi_like { 2.2 } else { 1.4 };
    let fit = n.min(((w / (min_w + 8.)).floor().max(1.) * (h / (min_h + 8.)).floor().max(1.)) as usize);
    let mut best: Option<(usize, f32, f32, f32)> = None;
    for cols in 1..=n {
        let rows = n.div_ceil(cols);
        let cw = (w - (cols - 1) as f32 * 8.) / cols as f32;
        let ch = (h - (rows - 1) as f32 * 8.) / rows as f32;
        let score = if cw >= min_w && ch >= min_h { 1e6 } else { 0. } - ((cw / ch) / ratio).ln().abs();
        if best.is_none_or(|b| score > b.3) {
            best = Some((cols, cw, ch, score));
        }
    }
    let Some((bc, bw, bh, _)) = best else { return (1, 0, w, h) };
    let all = bw >= min_w && bh >= min_h;
    let shown = if all { n } else { fit };
    let cols = if all { bc } else { ((w / (min_w + 8.)).floor() as usize).max(1) };
    let rows = shown.div_ceil(cols).max(1);
    (cols, shown, (w - (cols - 1) as f32 * 8.) / cols as f32, (h - (rows - 1) as f32 * 8.) / rows as f32)
}

/// 積む形（縦軸の最大は積んだ高さで決める。今の画面の STACKS）
const STACKS: [&str; 6] = ["time", "stack", "stack100", "hstack", "hstack100", "stackarea"];

/// 設備の答えのいちばん大きい値（j 番目の値の葉。積む形は列を合わせた値）。
fn leaf_max(panel: &Value, a: &Value, j: usize) -> f64 {
    let (nr, nc) = (arr(&a["dims"]["rows"]).len(), arr(&a["dims"]["cols"]).len());
    let nc = if STACKS.contains(&s(panel, "visual")) { 0 } else { nc };
    let leaf = |x: &&Value| arr(&x["r"]).len() == nr && arr(&x["c"]).len() == nc;
    arr(&a["cells"]).iter().filter(leaf).filter_map(|x| num_of(x["v"].get(j))).fold(0., f64::max)
}

/// 並べた図を作る。draw … 1 つの図（その設備だけの組み・答え・幅・高さ）を描く係。
pub fn facets(panel: &Value, d: &Value, w: f32, h: f32, draw: impl Fn(&Value, &Value, f32, f32) -> Body) -> Facets {
    let fs = arr(&d["facets"]);
    let (w, h) = (w.floor().max(60.), h.floor().max(40.));
    let kpi = s(panel, "visual") == "kpi";
    let (cols, shown, cw, ch) = facet_grid(fs.len(), w, h, kpi);
    // 色は重ねるときのその設備の色（書式で名前に決めた色 → 手で並べた順 → 並びの順。系列の色の 2 つ目から）
    let pal = look::series_colors(panel);
    let names: Vec<String> = fs.iter().map(|f| s(f, "name").to_string()).collect();
    let rank = trend::hand_rank(panel, &names);
    let color = |i: usize| {
        let k = rank.as_ref().and_then(|r| r.get(i).copied()).unwrap_or(i);
        series::color_of(&panel["fmt"], &names[i]).unwrap_or(pal[(k + 1) % pal.len()])
    };
    // 縦軸は全部の小さな図で同じ（設備どうしを高さで比べられる）
    let ms = arr(&d["measures"]).len().max(1);
    let j = (panel["body"]["chartAt"].as_u64().unwrap_or(0) as usize).min(ms - 1);
    let top = fs.iter().take(shown).map(|f| leaf_max(panel, &f["answer"], j)).fold(0., f64::max);
    let mut one = panel.clone();
    one["esplit"] = json!("");
    if !one["fmt"].is_object() {
        one["fmt"] = json!({});
    }
    if kpi && s(&one["fmt"], "legend").is_empty() {
        one["fmt"]["legend"] = json!("none");
    }
    if !kpi && s(panel, "visual") != "none" && one["fmt"]["ymax"].is_null() && top > 0. {
        one["fmt"]["ymax"] = json!(top);
    }
    let items = (0..shown)
        .map(|i| {
            one["_facetColor"] = json!(look::hex_text(color(i)));
            Facet { name: names[i].clone(), color: color(i), body: draw(&one, &fs[i]["answer"], cw, ch) }
        })
        .collect();
    let more = if fs.len() > shown {
        format!("ほか {} 設備（パネルを大きくすると出ます）", fs.len() - shown)
    } else {
        String::new()
    };
    Facets { cols, cw, ch, items, more }
}

/// 明細に渡す組み: 並べた図の数なら、その設備だけに絞る（印の f）。
pub fn only(asked: &Value, equip: Option<&str>) -> Value {
    let mut q = asked.clone();
    if let Some(e) = equip {
        q["equips"] = json!([e]);
        q["esplit"] = json!("");
    }
    q
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 設備ごとに並べる格子（答えは今の画面の facets を node で流した値）。
    #[test]
    fn facet_grid_matches_web() {
        // (設備の数・幅・高さ・数字か) → (列の数・並べる数・1 つの幅・高さ)
        type Case = ((usize, f32, f32, bool), (usize, usize, f32, f32));
        let cases: [Case; 5] = [
            ((2, 535., 72., true), (2, 2, 263.5, 72.)),
            ((5, 535., 72., true), (4, 4, 127.75, 72.)),
            ((12, 400., 300., true), (3, 12, 128., 69.)),
            ((3, 900., 400., false), (2, 3, 446., 196.)),
            ((7, 300., 60., true), (2, 2, 146., 60.)),
        ];
        for ((n, w, h, k), want) in cases {
            assert_eq!(facet_grid(n, w, h, k), want, "{n} {w}x{h}");
        }
    }

    fn draw(p: &Value, _: &Value, _: f32, _: f32) -> Body {
        Body::Later(p["fmt"]["ymax"].to_string())
    }

    /// 色は書式の名前ごとの色か、系列の色の 2 つ目から。入らない設備は「ほか n 設備」。
    #[test]
    fn facets_colors_and_more() {
        let one =
            |v: i64| json!({"cells": [{"r": [], "c": [], "v": [v]}], "dims": {"rows": [], "cols": []}, "measures": [{"agg": "count"}]});
        let d = json!({"facets": [{"name": "CR1", "answer": one(5)}, {"name": "L-1", "answer": one(9)}, {"name": "X", "answer": one(1)}]});
        let p = json!({"visual": "kpi", "source": "work", "fmt": {"colors": {"L-1": "#123456"}}});
        let f = facets(&p, &d, 535., 72., draw);
        let got: Vec<(&str, u32)> = f.items.iter().map(|x| (x.name.as_str(), x.color)).collect();
        assert_eq!(got, vec![("CR1", 0xb5822a), ("L-1", 0x123456), ("X", 0xc9564a)]);
        assert!(f.more.is_empty() && f.cols == 3);
        let small = facets(&p, &d, 130., 60., draw);
        assert_eq!((small.items.len(), small.more.as_str()), (1, "ほか 2 設備（パネルを大きくすると出ます）"));
    }

    /// グラフは全部の小さな図で縦軸をそろえる: 積む形は列を合わせた値・ほかは列ごとの値の最大。書式で決めた最大と、数字の形はそのまま。
    #[test]
    fn facets_share_the_axis() {
        let one = |a: i64, b: i64| {
            json!({"dims": {"rows": [{}], "cols": [{}]}, "cells": [
                {"r": ["x"], "c": ["p"], "v": [a]}, {"r": ["x"], "c": ["q"], "v": [b]}, {"r": ["x"], "c": [], "v": [a + b]}, {"r": [], "c": [], "v": [999]}]})
        };
        let d = json!({"measures": [{"agg": "lots"}], "facets": [{"name": "A", "answer": one(3, 4)}, {"name": "B", "answer": one(6, 5)}]});
        let tops = |p: Value| facets(&p, &d, 900., 400., draw).items.into_iter().map(|x| x.body).collect::<Vec<_>>();
        let all = |t: &str| vec![Body::Later(t.into()), Body::Later(t.into())];
        assert_eq!(tops(json!({"visual": "time"})), all("11.0"));
        assert_eq!(tops(json!({"visual": "bar"})), all("6.0"));
        assert_eq!(tops(json!({"visual": "bar", "fmt": {"ymax": 20}})), all("20"));
        assert_eq!(tops(json!({"visual": "kpi"})), all("null"));
    }

    /// 明細は、押した図の設備だけを開く（前は全部の設備を合わせた明細が開き、見せた数と合わなかった）。
    #[test]
    fn drill_opens_the_facet_equipment_only() {
        let q = json!({"equips": ["CR1", "CR2"], "esplit": "facet", "visual": "bar"});
        assert_eq!(only(&q, Some("CR2")), json!({"equips": ["CR2"], "esplit": "", "visual": "bar"}));
        assert_eq!(only(&q, None), q);
    }
}

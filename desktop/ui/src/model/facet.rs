//! 設備ごとに並べる（esplit の facet。今の画面の dashboard-panels.js の facets）: 設備ごとの答え（d.facets）を、同じ形の小さな図にして
//! 格子に並べる。小さな図は 1 枚のパネルと同じ係（screen::fig）が描き、ここは格子の形・設備の色・そろえた縦軸だけを決める。

use super::panel::{arr, is_time_dim, num_of, s};
use super::screen::Body;
use super::{look, series, trend};
use serde_json::{json, Value};
use std::collections::BTreeSet;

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

/// 設備ごとの小さな図の日付をそろえる（今の画面の sameDays）: ある設備だけに無い日は 0 本の行を足す（率・平均は空）。前は設備ごとに
/// 始まりと終わりの日が違い、同じ横の位置が違う日だった。日付 1 段の図だけ。足し上げない値の棒には足さない（0 と読める）。
fn same_days(panel: &Value, fs: &[Value]) -> Vec<Value> {
    let a0 = &fs.first().unwrap_or(&Value::Null)["answer"];
    let (rows, vis) = (arr(&a0["dims"]["rows"]), s(panel, "visual"));
    let sums: Vec<bool> =
        arr(&a0["measures"]).iter().map(|m| series::ADDITIVE.contains(&s(m, "agg")) && !super::slice::truthy(&m["show"])).collect();
    let on =
        matches!(vis, "time" | "line" | "area" | "combo" | "stackarea") || (matches!(vis, "bar" | "column") && sums.iter().all(|x| *x));
    if rows.len() != 1 || !is_time_dim(&rows[0]) || !on {
        return fs.to_vec();
    }
    let days_of = |f: &Value| -> BTreeSet<String> {
        let cells = arr(&f["answer"]["cells"]).iter().filter(|c| arr(&c["r"]).len() == 1);
        cells.filter_map(|c| c["r"][0].as_str().map(String::from)).collect()
    };
    let all: BTreeSet<String> = fs.iter().flat_map(days_of).collect();
    let mut labels = serde_json::Map::new();
    for l in fs.iter().filter_map(|f| f["answer"]["labels"][0].as_object()) {
        labels.extend(l.clone());
    }
    let zero: Vec<Value> = sums.iter().map(|s| if *s { json!(0) } else { Value::Null }).collect();
    let fill = |f: &Value| {
        let mut f = f.clone();
        let have = days_of(&f);
        let a = &mut f["answer"];
        if let Some(cells) = a["cells"].as_array_mut() {
            cells.extend(all.difference(&have).map(|k| json!({"r": [k], "c": [], "v": zero})));
        }
        for (key, v) in [("orders", json!(all)), ("labels", json!(labels))] {
            match a[key].as_array_mut() {
                Some(x) if !x.is_empty() => x[0] = v,
                _ => a[key] = json!([v]),
            }
        }
        f
    };
    fs.iter().map(fill).collect()
}

/// 小さな表の知らせ（ptable の rest_text）から、省いた物の名（「列」「古い行」「列・古い行」）。省いていなければ None。
fn left_out(notes: &[String]) -> Option<String> {
    let parts = || notes.iter().flat_map(|n| n.split('・'));
    let name = |k: &str| {
        let mine: Vec<&str> = parts().filter(|x| x.contains(&format!(" {k}"))).collect();
        (!mine.is_empty()).then(|| format!("{}{k}", if mine.iter().any(|x| x.starts_with("古い方の")) { "古い" } else { "" }))
    };
    let on: Vec<String> = ["列", "行"].iter().filter_map(|k| name(k)).collect();
    (!on.is_empty()).then(|| on.join("・"))
}

/// 並べた図を作る。draw … 1 つの図（その設備だけの組み・答え・幅・高さ）を描く係（図と下の知らせ）。
pub fn facets(panel: &Value, d: &Value, w: f32, h: f32, draw: impl Fn(&Value, &Value, f32, f32) -> (Body, String)) -> Facets {
    let mut fs = same_days(panel, arr(&d["facets"]));
    // 期間も渡す（長期推移の途中の月は期間の終わりで決まる。渡さないと、設備ごとの図だけ途中の月も月平均に入れていた）
    for f in &mut fs {
        if f["answer"]["period"].is_null() {
            f["answer"]["period"] = d["period"].clone();
        }
    }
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
    let mut one = panel.clone();
    one["esplit"] = json!("");
    // 長期推移・設備の実力の棒は月の合計・割った値なので、日の値でなく描いた図の縦軸の上でそろえる
    let long = matches!(s(panel, "visual"), "longterm" | "capacity");
    let high = |f: &Value| match long.then(|| draw(&one, &f["answer"], cw, ch).0) {
        Some(Body::Long(t)) => t.top,
        _ => leaf_max(panel, &f["answer"], j),
    };
    let top = fs.iter().take(shown).map(high).fold(0., f64::max);
    let top = super::panel::ref_top(&panel["fmt"], top);
    if !one["fmt"].is_object() {
        one["fmt"] = json!({});
    }
    if kpi && s(&one["fmt"], "legend").is_empty() {
        one["fmt"]["legend"] = json!("none");
    }
    if !kpi && s(panel, "visual") != "none" && one["fmt"]["ymax"].is_null() && top > 0. {
        one["fmt"]["ymax"] = json!(top);
    }
    let mut cut = String::new(); // 小さな図が行を切ったときの知らせ（「新しい方の 5 / 14 を…」の頭）
    let (mut notes, mut marks): (Vec<String>, Vec<String>) = Default::default();
    let items = (0..shown)
        .map(|i| {
            one["_facetColor"] = json!(look::hex_text(color(i)));
            let (body, note) = draw(&one, &fs[i]["answer"], cw, ch);
            if let (true, Some((head, _))) = (cut.is_empty(), note.split_once(" / ")) {
                cut = format!("図ごとに{head} 行まで");
            }
            // 長期推移の目盛りの ※ のわけは、並べた図の下で 1 回だけ言う（前は ※ だけが出て、わけがどこにも無かった）
            for x in note.split('・').filter(|x| long && x.starts_with('※')) {
                let x = x.split_once("は途中なので、").map_or(x.to_string(), |(m, _)| format!("{m}は途中（月平均に含めず）"));
                if !marks.contains(&x) {
                    marks.push(x);
                }
            }
            if s(panel, "visual") == "none" {
                notes.push(note);
            }
            Facet { name: names[i].clone(), color: color(i), body }
        })
        .collect();
    // 小さな表は、何を省いたか（列か行か・日付なら古い方）を言う。直し方は、後ろの「ほか n 設備」と 1 回だけ言う
    if let Some(t) = left_out(&notes) {
        cut = format!("入らない{t}は省いています{}", if fs.len() > shown { "" } else { "（大きくすると増えます）" });
    }
    let more =
        if fs.len() > shown { format!("ほか {} 設備（大きくすると増えます）", fs.len() - shown) } else { String::new() };
    let more = [cut].into_iter().chain(marks).chain([more]).filter(|x| !x.is_empty()).collect::<Vec<_>>().join("・");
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

    fn draw(p: &Value, _: &Value, _: f32, _: f32) -> (Body, String) {
        (Body::Later(p["fmt"]["ymax"].to_string()), String::new())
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
        assert_eq!((small.items.len(), small.more.as_str()), (1, "ほか 2 設備（大きくすると増えます）"));
        // 小さな図が行を切ったら、何行までかも言う（前は日付を切ったことが分からなかった）
        let cut = |p: &Value, a: &Value, w: f32, h: f32| (draw(p, a, w, h).0, "新しい方の 5 / 14 を描いています".to_string());
        assert_eq!(facets(&p, &d, 130., 60., cut).more, "図ごとに新しい方の 5 行まで・ほか 2 設備（大きくすると増えます）");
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
        assert_eq!(tops(json!({"visual": "bar", "fmt": {"refs": [{"value": 8}]}})), all("8.0"), "基準線も入る高さ");
        assert_eq!(tops(json!({"visual": "kpi"})), all("null"));
    }

    /// 長期推移の縦軸は、日の値でなく描いた図の上（月の合計）でそろえる（前は日の最大で棒が切れ、8 も 14 も同じ高さに見えた）。
    #[test]
    fn facets_of_long_term_share_the_month_top() {
        let one = |v: i64| {
            let cells: Vec<Value> = (1..=3).map(|k| json!({"r": [format!("2026-09-0{k}")], "c": [], "v": [v]})).collect();
            json!({"dims": {"rows": [{"column": "@workday", "part": ""}], "cols": []}, "measures": [{"agg": "lots"}], "cells": cells})
        };
        let d = json!({"measures": [{"agg": "lots"}], "facets": [{"name": "A", "answer": one(3)}, {"name": "B", "answer": one(6)}]});
        let est = |t: &str, z: f32, _: bool| t.chars().count() as f32 * z;
        let go = |p: &Value, a: &Value, w: f32, h: f32| {
            let (t, n) = super::super::long::long(p, a, w, h, 0., &est);
            (Body::Long(t), n)
        };
        let f = facets(&json!({"visual": "longterm", "source": "work"}), &d, 900., 400., go);
        let tops: Vec<f64> = f.items.iter().map(|x| if let Body::Long(t) = &x.body { t.top } else { 0. }).collect();
        assert_eq!(tops, [20., 20.], "月の合計は 9 と 18");
    }

    /// 並べた図も、途中の月は期間の終わりで決めて月平均に入れない（前は期間が渡らず、8 と 1 で 4.5 になった）。基準線も縦軸に入る。
    #[test]
    fn facets_keep_the_period_and_the_targets() {
        let one = |sep: i64, oct: i64| {
            let cells = json!([{"r": ["2026-09-20"], "c": [], "v": [sep]}, {"r": ["2026-10-02"], "c": [], "v": [oct]}]);
            json!({"dims": {"rows": [{"column": "@workday", "part": ""}], "cols": []}, "measures": [{"agg": "lots"}], "cells": cells})
        };
        let d = json!({"measures": [{"agg": "lots"}], "period": {"ranges": [{"from": "2026-09-01", "to": "2026-10-03"}]},
            "facets": [{"name": "A", "answer": one(8, 1)}, {"name": "B", "answer": one(6, 2)}]});
        let est = |t: &str, z: f32, _: bool| t.chars().count() as f32 * z;
        let go = |p: &Value, a: &Value, w: f32, h: f32| {
            let (t, n) = super::super::long::long(p, a, w, h, 0., &est);
            (Body::Long(t), n)
        };
        let p = json!({"visual": "longterm", "source": "work", "fmt": {"refs": [{"value": 30, "label": "目標"}]}});
        let f = facets(&p, &d, 1600., 400., go);
        for (x, avg) in f.items.iter().zip(["8", "6"]) {
            let Body::Long(t) = &x.body else { panic!("長期推移の図でない") };
            assert!(t.texts.iter().any(|q| q.text == format!("2026年の月平均（1 か月） {avg}")), "{:?}", t.texts);
            assert!(t.top >= 30. && t.refs[0].text == "目標 30", "{} {}", t.top, t.refs[0].text);
        }
        // 目盛りの ※ のわけは、狭い図でも下の知らせで 1 回だけ言う
        let f = facets(&p, &d, 620., 200., go);
        assert_eq!(f.more, "※ 10月は途中（月平均に含めず）");
    }

    /// 小さな図の日付は全部の設備で同じ: 無い日は、足し上げる値なら 0・率や平均なら空。足し上げない値の横棒には足さない。
    #[test]
    fn facets_share_the_days() {
        let one = |days: &[&str]| {
            let cells: Vec<Value> = days.iter().map(|k| json!({"r": [k], "c": [], "v": [2]})).collect();
            json!({"dims": {"rows": [{"column": "@workday", "part": ""}], "cols": []}, "cells": cells, "orders": [days], "labels": [{}]})
        };
        let days = |vis: &str, agg: &str| {
            let with = |mut a: Value| {
                a["measures"] = json!([{"agg": agg}]);
                a
            };
            let fs = [
                json!({"name": "A", "answer": with(one(&["2026-09-21", "2026-09-22"]))}),
                json!({"name": "B", "answer": with(one(&["2026-09-20"]))}),
            ];
            let out = same_days(&json!({"visual": vis}), &fs);
            let row = |c: &Value| (c["r"][0].as_str().unwrap()[8..].to_string(), c["v"][0].as_i64());
            let mut b: Vec<_> = arr(&out[1]["answer"]["cells"]).iter().map(row).collect();
            b.sort();
            (b, arr(&out[1]["answer"]["orders"][0]).len())
        };
        let d = |k: &str, v: Option<i64>| (k.to_string(), v);
        assert_eq!(days("time", "lots"), (vec![d("20", Some(2)), d("21", Some(0)), d("22", Some(0))], 3));
        assert_eq!(days("line", "avg"), (vec![d("20", Some(2)), d("21", None), d("22", None)], 3));
        assert_eq!(days("bar", "sum").0.len(), 3);
        assert_eq!(days("bar", "avg"), (vec![d("20", Some(2))], 1));
        // 並べる図（facets）に渡る答えもそろっている
        let ans = |k: &str| json!({"dims": {"rows": [{"column": "@workday", "part": ""}], "cols": []}, "measures": [{"agg": "lots"}], "cells": [{"r": [k], "c": [], "v": [2]}]});
        let d = json!({"measures": [{"agg": "lots"}], "facets": [{"name": "A", "answer": ans("2026-09-21")}, {"name": "B", "answer": ans("2026-09-20")}]});
        let count = |_: &Value, a: &Value, _: f32, _: f32| (Body::Later(arr(&a["cells"]).len().to_string()), String::new());
        let f = facets(&json!({"visual": "time"}), &d, 900., 400., count);
        assert!(f.items.iter().all(|x| x.body == Body::Later("2".into())));
    }

    /// 明細は、押した図の設備だけを開く（前は全部の設備を合わせた明細が開き、見せた数と合わなかった）。
    #[test]
    fn drill_opens_the_facet_equipment_only() {
        let q = json!({"equips": ["CR1", "CR2"], "esplit": "facet", "visual": "bar"});
        assert_eq!(only(&q, Some("CR2")), json!({"equips": ["CR2"], "esplit": "", "visual": "bar"}));
        assert_eq!(only(&q, None), q);
    }

    #[test]
    fn small_tables_say_what_was_left_out() {
        let t = |xs: &[&str]| left_out(&xs.iter().map(|x| x.to_string()).collect::<Vec<_>>());
        let old = "古い方の 7 行は省いています（大きくすると増えます）";
        assert_eq!(t(&["", ""]), None, "省いていなければ言わない");
        assert_eq!(t(&["", old]).as_deref(), Some("古い行"), "列を省いていないのに列と言わない");
        assert_eq!(t(&["ほか 3 列（大きくすると増えます）"]).as_deref(), Some("列"));
        assert_eq!(t(&["ほか 3 列・古い方の 2 行は省いています（大きくすると増えます）"]).as_deref(), Some("列・古い行"));
    }
}

//! 設備ごとに並べる（esplit の facet。今の画面の dashboard-panels.js の facets）: 設備ごとの答え（d.facets）を、同じ形の小さな図にして
//! 格子に並べる。小さな図は 1 枚のパネルと同じ係（screen::fig）が描き、ここは格子の形・設備の色・そろえた縦軸だけを決める。

use super::panel::{arr, is_time_dim, num_of, s};
use super::screen::Body;
use super::{look, plot, series, trend};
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
    // ヒストグラムは、1 段目（区間）ごとの計を棒にする
    let nr = if s(panel, "visual") == "hist" { 1 } else { nr };
    let nc = if STACKS.contains(&s(panel, "visual")) { 0 } else { nc };
    let nc = if s(panel, "visual") == "hist" { 0 } else { nc };
    let leaf = |x: &&Value| arr(&x["r"]).len() == nr && x["r"][0] != "" && arr(&x["c"]).len() == nc;
    arr(&a["cells"]).iter().filter(leaf).filter_map(|x| num_of(x["v"].get(j))).fold(0., f64::max)
}

/// 設備ごとの小さな図の日付をそろえる（今の画面の sameDays）: ある設備だけに無い日は 0 本の行を足す（率・平均は空）。前は設備ごとに
/// 始まりと終わりの日が違い、同じ横の位置が違う日だった。日付 1 段の図だけ。足し上げない値の棒には足さない（0 と読める）。
fn same_days(panel: &Value, fs: &[Value]) -> Vec<Value> {
    let a0 = &fs.first().unwrap_or(&Value::Null)["answer"];
    let (rows, vis) = (arr(&a0["dims"]["rows"]), s(panel, "visual"));
    let boxes = matches!(vis, "box" | "violin"); // 箱のある日だけでそろえ、無い設備は場所を空ける
    let heat = matches!(vis, "heat" | "swimlane") || boxes; // 日付の行をそろえる（その日が無い設備の升は空）
    let sums: Vec<bool> =
        arr(&a0["measures"]).iter().map(|m| series::ADDITIVE.contains(&s(m, "agg")) && !super::slice::truthy(&m["show"])).collect();
    let on = heat
        || matches!(vis, "time" | "line" | "area" | "combo" | "stackarea")
        || (matches!(vis, "bar" | "column") && sums.iter().all(|x| *x));
    if rows.len() != 1 || !is_time_dim(&rows[0]) || !on {
        return fs.to_vec();
    }
    let days_of = |f: &Value| -> BTreeSet<String> {
        let cells = arr(&f["answer"][if boxes { "boxes" } else { "cells" }]).iter().filter(|c| arr(&c["r"]).len() == 1);
        cells.filter_map(|c| c["r"][0].as_str().map(String::from)).collect()
    };
    let all: BTreeSet<String> = fs.iter().flat_map(days_of).collect();
    let mut labels = serde_json::Map::new();
    for l in fs.iter().filter_map(|f| f["answer"]["labels"][0].as_object()) {
        labels.extend(l.clone());
    }
    let zero: Vec<Value> = sums.iter().map(|s| if *s && !heat { json!(0) } else { Value::Null }).collect();
    let fill = |f: &Value| {
        let mut f = f.clone();
        let have = days_of(&f);
        let a = &mut f["answer"];
        if let Some(cells) = a["cells"].as_array_mut() {
            if boxes {
                cells.retain(|c| c["r"][0].as_str().is_none_or(|k| all.contains(k)));
            }
            cells.extend(all.difference(&have).map(|k| json!({"r": [k], "c": [], "v": zero})));
        }
        for (key, v) in [("orders", json!(all)), ("labels", json!(labels))] {
            match a[key].as_array_mut() {
                Some(x) if !x.is_empty() => x[0] = v,
                _ => a[key] = json!([v]),
            }
        }
        if boxes {
            a["even"] = json!(true);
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
        (!mine.is_empty()).then(|| format!("{}{k}", if mine.iter().any(|x| x.starts_with("古い")) { "古い" } else { "" }))
    };
    let on: Vec<String> = ["列", "行"].iter().filter_map(|k| name(k)).collect();
    (!on.is_empty()).then(|| on.join("・"))
}

/// 設備ごとのヒートマップの列をそろえる（同じ横の位置が、設備によって違う材質だった）。その列の無い設備の升は空。
/// 直の決まりが設備で違うなど、列がほとんど重ならないときは、そろえない（空の列ばかりになる）。
fn same_cols(panel: &Value, whole: &Value, mut fs: Vec<Value>) -> Vec<Value> {
    let a0 = &fs.first().unwrap_or(&Value::Null)["answer"];
    let (nr, nc) = (arr(&a0["dims"]["rows"]).len(), arr(&a0["dims"]["cols"]).len());
    if s(panel, "visual") != "heat" || nc == 0 {
        return fs;
    }
    let own: Vec<Vec<Vec<String>>> = fs.iter().map(|f| series::col_leaves(&f["answer"])).collect();
    let mut all: Vec<Vec<String>> = Vec::new();
    for k in own.iter().flatten() {
        if !all.contains(k) {
            all.push(k.clone());
        }
    }
    if all.len() * 2 > own.iter().map(Vec::len).max().unwrap_or(0) * 3 {
        return fs;
    }
    // 並びと名前は、全部の設備を合わせた答えの物（行の頭に設備の段が 1 つ多い）
    let off = arr(&whole["dims"]["rows"]).len();
    let none: Vec<Value> = arr(&a0["measures"]).iter().map(|_| Value::Null).collect();
    for (f, have) in fs.iter_mut().zip(&own) {
        let a = &mut f["answer"];
        if let Some(cells) = a["cells"].as_array_mut() {
            cells.extend(all.iter().filter(|k| !have.contains(k)).map(|k| json!({"r": [], "c": k, "v": none})));
        }
        for key in ["orders", "labels"] {
            if let Some(x) = a[key].as_array_mut() {
                for (i, x) in x.iter_mut().skip(nr).enumerate().filter(|(i, _)| !whole[key][off + i].is_null()) {
                    *x = whole[key][off + i].clone();
                }
            }
        }
    }
    fs
}

/// 並べた図を作る。draw … 1 つの図（その設備だけの組み・答え・幅・高さ）を描く係（図と下の知らせ）。
pub fn facets(panel: &Value, d: &Value, w: f32, h: f32, draw: impl Fn(&Value, &Value, f32, f32) -> (Body, String)) -> Facets {
    let mut fs = same_cols(panel, d, same_days(panel, arr(&d["facets"])));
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
    let hist = s(panel, "visual") == "hist"; // 1 つ目の値を描く
    let j = if hist { 0 } else { j };
    let mut one = panel.clone();
    one["esplit"] = json!("");
    // 長期推移・設備の実力の棒は月の合計・割った値なので、日の値でなく描いた図の縦軸の上でそろえる
    let long = matches!(s(panel, "visual"), "longterm" | "capacity");
    let pile = matches!(s(panel, "visual"), "stack" | "hstack"); // 値を 2 つ以上積む形は、積んだ高さでそろえる
    let high = |f: &Value| match long.then(|| draw(&one, &f["answer"], cw, ch).0) {
        Some(Body::Long(t)) => t.top,
        _ if pile => plot::pile_top(panel, &f["answer"]),
        _ => leaf_max(panel, &f["answer"], j),
    };
    let top = fs.iter().take(shown).map(high).fold(0., f64::max);
    // 滝グラフは前の棒に積むので、1 本の大きさでなく積んだ所の端でそろえる（1 本の最大で切ると、計がどの設備も同じ高さになった）
    let fall = s(panel, "visual") == "waterfall";
    one["_many"] = json!(true); // 並べた図は、どれも同じ割り付けにする（ドーナツの輪の大きさ）
                                // 同じ種類は、どの設備の図でも同じ色（色の数を超えたら淡い色で 2 周目まで。それでも足りなければ 1 つの図の中で色が重なるので、設備ごとに配る）
    let mut kinds: Vec<String> = Vec::new();
    for k in fs.iter().take(shown).flat_map(|f| plot::kinds(panel, &f["answer"])) {
        if !kinds.contains(&k) {
            kinds.push(k);
        }
    }
    if (2..=pal.len() * 2).contains(&kinds.len()) {
        one["_kinds"] = json!(kinds);
    }
    if fall {
        let ends = fs.iter().take(shown).map(|f| plot::reach(panel, &f["answer"])).fold((0f64, 0f64), |a, b| (a.0.min(b.0), a.1.max(b.1)));
        one["_extent"] = json!([ends.0, ends.1]);
    }
    // 0 から始めない軸（箱ひげ・散布図）と色の濃さは、描いた値の端でそろえる（平均の最大で切ると、ひげや外れ値が切れた）
    // 描いていない古い日の値は入れない（物差しの上の端が、どの升にも無い数になった）
    let spans = matches!(s(panel, "visual"), "box" | "violin" | "heat" | "scatter" | "control" | "xbar" | "diag45" | "swimlane");
    if s(panel, "visual") == "heat" {
        // 列の名の高さも、いちばん高い図にそろえる（描く行の数と、行の高さの位置が同じになる）
        let head = |f: &Value| if let Body::Plot(t) = draw(&one, &f["answer"], cw, ch).0 { t.head } else { 0. };
        one["_head"] = json!(fs.iter().take(shown).map(head).fold(0., f32::max));
    }
    let reach = |f: &Value| match draw(&one, &f["answer"], cw, ch).0 {
        Body::Plot(t) if !t.reach.is_empty() => Some(t.reach),
        _ => None,
    };
    let ends: Vec<Vec<f64>> = fs.iter().take(shown).filter(|_| spans).filter_map(reach).collect();
    if let Some(e) =
        ends.into_iter().reduce(|a, b| (0..a.len()).map(|i| if i % 2 == 0 { a[i].min(b[i]) } else { a[i].max(b[i]) }).collect())
    {
        one["_extent"] = json!(e);
    }
    let fixed = fall || spans;
    // ヒストグラムの基準線は横の値の物なので、縦の範囲に入れない
    let top = if hist { top } else { super::panel::ref_top(&panel["fmt"], top) };
    if !one["fmt"].is_object() {
        one["fmt"] = json!({});
    }
    if kpi && s(&one["fmt"], "legend").is_empty() {
        one["fmt"]["legend"] = json!("none");
    }
    if !kpi && !fixed && s(panel, "visual") != "none" && one["fmt"]["ymax"].is_null() && top > 0. {
        one["fmt"]["ymax"] = json!(top);
    }
    let mut cut = String::new(); // 小さな図が行を切ったときの知らせ（「新しい方の 5 / 14 を…」の頭）
    let (mut notes, mut marks, mut cols_cut): (Vec<String>, Vec<String>, Vec<String>) = Default::default();
    let items = (0..shown)
        .map(|i| {
            one["_facetColor"] = json!(look::hex_text(color(i)));
            let (body, note) = draw(&one, &fs[i]["answer"], cw, ch);
            let note = days_cut(note);
            if let (true, Some(head)) = (cut.is_empty(), rows_cut(&note)) {
                cut = format!("図ごとに{head} 行まで");
            }
            cols_cut.extend(note.split('・').filter(|x| x.starts_with(COLS_CUT)).map(String::from));
            // 長期推移の目盛りの ※ のわけは、並べた図の下で 1 回だけ言う（前は ※ だけが出て、わけがどこにも無かった）
            for x in note.split('・').filter(|x| long && x.starts_with('※')) {
                let x = x.split_once("は途中なので、").map_or(x.to_string(), |(m, _)| format!("{m}は途中（月平均に含めず）"));
                if !marks.contains(&x) {
                    marks.push(x);
                }
            }
            // 下絵の図の知らせのうち、どの設備にも言えること（数の入らない字）を 1 回だけ言う
            for x in note.split('・').filter(|_| plot::has(s(panel, "visual"))).filter_map(shared) {
                if !marks.iter().any(|m| m == x) {
                    marks.push(x.to_string());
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
        cut = format!("入らない{t}は省略{}", if fs.len() > shown { "" } else { "（広げると出ます）" });
    }
    // 列を切ったこと（行とは別に言う。設備で数が違えば、数は言わない）
    cols_cut.dedup();
    if let Some(x) = cols_cut.first() {
        let some = format!("{}{}分だけ", COLS_CUT, if x.contains("新しい") { "新しい方の" } else { "先頭の" });
        let x = if cols_cut.len() == 1 { x.clone() } else { some };
        cut = [cut, x].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join("・");
    }
    plot::signs_first(&mut marks);
    // 数がほとんど入らない図があれば、弱い方の断りは繰り返さない
    if marks.iter().any(|x| x == plot::FEW_CELLS) {
        marks.retain(|x| x != plot::NARROW_CELL);
    }
    let more = if fs.len() > shown { format!("ほか {} 設備（広げると出ます）", fs.len() - shown) } else { String::new() };
    // 下絵の図の知らせは長くなりやすいので、切れても残る先頭に「ほか n 設備」を置く
    let (first, last) = if plot::has(s(panel, "visual")) { (more, String::new()) } else { (String::new(), more) };
    Facets { cols, cw, ch, items, more: joined(first, &marks, cut, last) }
}

/// ヒートマップの列を切った知らせの始まり（「列は先頭の 11 / 30」）
const COLS_CUT: &str = "列は";

/// 日を切った知らせ（スイムレーン図）の終わりと、並べた図での言い方（日の数は設備で違う）
const NEW_DAYS: &str = "日付は新しい方の分だけ";

/// 入らないレーンの知らせも、数は設備で違う。
const LANES_CUT: &str = " レーン（広げると出ます）";
const SOME_LANES: &str = "レーンは一部だけ";

fn days_cut(note: String) -> String {
    let say = |x: &str| match (plot::is_newest(x), x.ends_with(LANES_CUT)) {
        (true, _) => NEW_DAYS.to_string(),
        (_, true) => SOME_LANES.to_string(),
        _ => x.to_string(),
    };
    note.split('・').map(say).collect::<Vec<_>>().join("・")
}

/// 種類が多くて答えに先頭の分しか来ていないときの知らせの終わり（散布図）
const FEW_KINDS: &str = " 種類のうち先頭の分";
const OLD_KINDS: &str = " 種類のうち古い方の分";

/// 1 つの図の知らせのうち、どの設備にも言えること（数と線の名は設備で違うので、言わない）。
fn shared(x: &str) -> Option<&str> {
    let any = x.contains('＝') || plot::warns(x) || !x.contains(|k: char| k.is_ascii_digit());
    match x {
        x if x.ends_with(plot::OFF_LINE) => Some("軸の範囲の外の線は描いていません"),
        x if x.ends_with(OLD_KINDS) => Some("種類が多い設備は古い方の分だけ"),
        x if x.ends_with(FEW_KINDS) => Some("種類が多い設備は先頭の分だけ"),
        x => Some(x).filter(|x| !x.is_empty() && any),
    }
}

/// 並べた図の下の知らせ: 「ほか n 設備」・描いていない分の断り・行を切ったこと・読み方の順（入らない分は終わりから落ちる）。
fn joined(first: String, marks: &[String], cut: String, last: String) -> String {
    let (warn, read): (Vec<_>, Vec<_>) = marks.iter().cloned().partition(|x| plot::warns(x));
    let xs = [vec![first], warn, vec![cut], read, vec![last]].concat();
    xs.into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join("・")
}

/// 行を切った知らせ（「新しい方の 5 / 14 を…」）の頭（「新しい方の 5」）。名前や段のつなぎの「 / 」（「作業日 / 作業者」）とは、前後の数で見分ける。
fn rows_cut(note: &str) -> Option<&str> {
    let digit = |k: Option<char>| k.is_some_and(|k| k.is_ascii_digit());
    let of = |x: &str| x.split_once(" / ").is_some_and(|(a, b)| digit(a.chars().last()) && digit(b.chars().next()) && !a.contains('「'));
    note.split('・').find(|x| of(x) && !x.starts_with(COLS_CUT)).and_then(|x| x.split(" / ").next())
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

    /// 行を切った知らせの頭は、名前や段をつなぐ「 / 」と取り違えない。
    #[test]
    fn a_cut_is_told_from_a_name() {
        assert_eq!(rows_cut("新しい方の 5 / 14 を描いています"), Some("新しい方の 5"));
        assert_eq!(rows_cut("大きい順・上位 4 / 14 件・平均は足せません"), Some("上位 4"));
        assert_eq!(rows_cut("面積＝件数・細かすぎるので「作業日 / 作業者」までで分けています"), None);
        assert_eq!(rows_cut("色＝作業日 / 作業者"), None);
        assert_eq!(rows_cut("「板厚 0.5 / 1 級」までで分けています"), None);
    }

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
        assert_eq!((small.items.len(), small.more.as_str()), (1, "ほか 2 設備（広げると出ます）"));
        // 小さな図が行を切ったら、何行までかも言う（前は日付を切ったことが分からなかった）
        let cut = |p: &Value, a: &Value, w: f32, h: f32| (draw(p, a, w, h).0, "新しい方の 5 / 14 を描いています".to_string());
        assert_eq!(facets(&p, &d, 130., 60., cut).more, "図ごとに新しい方の 5 行まで・ほか 2 設備（広げると出ます）");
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
            let (t, n) = super::super::long::long(p, a, w, h, &est);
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
            let (t, n) = super::super::long::long(p, a, w, h, &est);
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
        // 箱ひげ図は、箱のある日だけでそろえる（数の無い 22 日は出さない）
        let mut fs = [json!({"answer": one(&["2026-09-21", "2026-09-22"])}), json!({"answer": one(&["2026-09-20"])})];
        fs[0]["answer"]["boxes"] = json!([{"r": ["2026-09-21"]}]);
        fs[1]["answer"]["boxes"] = json!([{"r": ["2026-09-20"]}]);
        for f in same_days(&json!({"visual": "box"}), &fs) {
            assert_eq!((&f["answer"]["orders"][0], &f["answer"]["even"]), (&json!(["2026-09-20", "2026-09-21"]), &json!(true)));
            assert_eq!(arr(&f["answer"]["cells"]).len(), 2);
        }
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
        let old = "古い 7 行は省略（広げると出ます）";
        assert_eq!(t(&["", ""]), None, "省いていなければ言わない");
        assert_eq!(t(&["", old]).as_deref(), Some("古い行"), "列を省いていないのに列と言わない");
        assert_eq!(t(&["ほか 3 列（広げると出ます）"]).as_deref(), Some("列"));
        assert_eq!(t(&["ほか 3 列・古い 2 行は省略（広げると出ます）"]).as_deref(), Some("列・古い行"));
    }

    /// 滝グラフを並べるときは、1 本の大きさでなく積んだ所の端で目盛りをそろえる（切れない・同じ高さは同じ数）。
    #[test]
    fn falls_share_the_stacked_top() {
        let one = |vals: &[i64]| {
            let k = |i: usize| format!("行{i}");
            let cells: Vec<Value> = vals.iter().enumerate().map(|(i, v)| json!({"r": [k(i)], "c": [], "v": [v]})).collect();
            json!({"cells": cells, "dims": {"rows": [{"column": "工程", "part": ""}], "cols": []}, "measures": [{"agg": "count"}],
                "orders": [(0..vals.len()).map(k).collect::<Vec<_>>()]})
        };
        let d = json!({"facets": [{"name": "A", "answer": one(&[3, 3, 3])}, {"name": "B", "answer": one(&[9, 9, 10])}]});
        let p = json!({"visual": "waterfall", "source": "lot", "fmt": {"labels": "top"}});
        let wide = |t: &str, fs: f32, _: bool| t.chars().count() as f32 * fs * 0.6;
        let f = facets(&p, &d, 700., 240., |a, b, w, h| {
            let (g, note) = plot::plot(a, b, w, h, &wide);
            (Body::Plot(g), note)
        });
        let total = |i: usize| match &f.items[i].body {
            Body::Plot(g) => g
                .marks
                .iter()
                .filter_map(|m| if let plot::Mark::Box { h, title, .. } = m { title.starts_with("計").then_some(*h) } else { None })
                .next()
                .unwrap(),
            _ => unreachable!("滝グラフ"),
        };
        assert!((total(1) / total(0) - 28. / 9.).abs() < 0.05, "{} {}", total(0), total(1));
    }

    /// 並べたヒートマップは、列を切ったことを行と取り違えずに言い、列の名の高さが違っても行の位置をそろえる。
    #[test]
    fn heat_facets_line_up_and_say_what_is_cut() {
        assert_eq!(rows_cut("新しい方の 5 / 14 を描いています・列は先頭の 11 / 30"), Some("新しい方の 5"));
        assert_eq!(rows_cut("列は先頭の 11 / 30"), None);
        let days: Vec<String> = (1..=14).map(|i| format!("2026-01-{i:02}")).collect();
        let one = |n: usize, long: &str| {
            let ks: Vec<String> = (0..n).map(|i| format!("{}{long}", char::from(b'A' + i as u8))).collect();
            let cells: Vec<Value> = days.iter().flat_map(|r| ks.iter().map(move |k| json!({"r": [r], "c": [k], "v": [3]}))).collect();
            json!({"dims": {"rows": [{"column": "作業日", "part": "date"}], "cols": [{"column": "区分"}]}, "measures": [{"agg": "count"}],
                "orders": [days, ks], "cells": cells})
        };
        let wide = |t: &str, fs: f32, _: bool| t.chars().count() as f32 * fs * 0.6;
        let show = |a: Value, b: Value| {
            let d = json!({"facets": [{"name": "A", "answer": a}, {"name": "B", "answer": b}], "measures": [{"agg": "count"}]});
            facets(&json!({"visual": "heat", "fmt": {}}), &d, 460., 200., |a, b, w, h| {
                let (g, note) = plot::plot(a, b, w, h, &wide);
                (Body::Plot(g), note)
            })
        };
        let f = show(one(12, "1直"), one(20, "の長い名前"));
        let ys = |i: usize| match &f.items[i].body {
            Body::Plot(g) => {
                let mut v: Vec<i32> = g
                    .zones
                    .iter()
                    .filter_map(|z| if let crate::model::tip::Area::Rect(_, y, _, _) = z.area { Some(y as i32) } else { None })
                    .collect();
                v.dedup();
                v
            }
            _ => unreachable!("ヒートマップ"),
        };
        assert_eq!(ys(0), ys(1));
        assert!(f.more.contains("図ごとに新しい方の") && f.more.contains("列は先頭の ") && f.more.contains(" / 20"), "{}", f.more);
        let f = show(one(25, "1直"), one(20, "2直"));
        assert!(f.more.contains("列は先頭の分だけ"), "{}", f.more);
    }

    /// 並べたスイムレーンのレーンが日のときは、どの設備も同じ日が同じ高さに並ぶ（無い日は空けておく）。
    #[test]
    fn day_lanes_line_up_between_facets() {
        let one = |days: &[&str]| {
            let cells: Vec<Value> = days.iter().map(|k| json!({"r": [k], "c": ["1直"], "v": [3]})).collect();
            json!({"dims": {"rows": [{"column": "作業日", "part": "date"}], "cols": [{"column": "直"}]}, "measures": [{"agg": "count"}],
                "orders": [days, ["1直"]], "cells": cells})
        };
        let d = [("A", one(&["2026-09-01", "2026-09-02"])), ("B", one(&["2026-09-02", "2026-09-03"]))];
        let fs: Vec<Value> = d.into_iter().map(|(n, a)| json!({"name": n, "answer": a})).collect();
        let got = same_days(&json!({"visual": "swimlane"}), &fs);
        for f in &got {
            assert_eq!(f["answer"]["orders"][0], json!(["2026-09-01", "2026-09-02", "2026-09-03"]));
        }
        assert!(
            arr(&got[1]["answer"]["cells"]).iter().any(|c| c["r"][0] == "2026-09-01" && c["v"][0].is_null()),
            "空ける日に 0 と書かない"
        );
    }

    /// スイムレーン図が切った日の数は設備で違うので、数でなく「新しい方の分だけ」と 1 回だけ言う（前は「…日」を「…行まで」と言った）。
    #[test]
    fn cut_days_are_said_once_without_numbers() {
        let one = |n: usize| {
            let days: Vec<String> = (0..n).map(|i| format!("2026-{:02}-{:02}", 1 + i / 28, 1 + i % 28)).collect();
            let cells: Vec<Value> = days.iter().map(|k| json!({"r": ["1直"], "c": [k], "v": [3]})).collect();
            json!({"dims": {"rows": [{"column": "直"}], "cols": [{"column": "作業日", "part": "date"}]}, "measures": [{"agg": "count"}],
                "orders": [["1直"], days], "cells": cells})
        };
        let d = json!({"facets": [{"name": "A", "answer": one(100)}, {"name": "B", "answer": one(200)}], "measures": [{"agg": "count"}]});
        let wide = |t: &str, fs: f32, _: bool| t.chars().count() as f32 * fs * 0.6;
        let f = facets(&json!({"visual": "swimlane", "fmt": {}}), &d, 460., 200., |a, b, w, h| {
            let (g, note) = plot::plot(a, b, w, h, &wide);
            (Body::Plot(g), note)
        });
        assert_eq!(f.more.matches(NEW_DAYS).count(), 1, "{}", f.more);
        assert!(!f.more.contains("行まで") && !f.more.contains("日を描いています"), "{}", f.more);
    }

    /// 並べた図の軸と濃さは、描いた分の値の端でそろえる（描いていない古い日の値は入れない）。
    #[test]
    fn what_is_not_drawn_does_not_set_the_scale() {
        let days: Vec<String> = (1..=14).map(|i| format!("2026-01-{i:02}")).collect();
        let one = |k: i64| {
            let cells: Vec<Value> =
                days.iter().enumerate().map(|(i, r)| json!({"r": [r], "c": ["1直"], "v": [if i == 0 { 99 } else { k }]})).collect();
            json!({"dims": {"rows": [{"column": "作業日", "part": "date"}], "cols": [{"column": "直"}]}, "measures": [{"agg": "count"}],
                "orders": [days, ["1直"]], "cells": cells})
        };
        let d = json!({"facets": [{"name": "A", "answer": one(2)}, {"name": "B", "answer": one(3)}], "measures": [{"agg": "count"}]});
        let wide = |t: &str, fs: f32, _: bool| t.chars().count() as f32 * fs * 0.6;
        let ends = std::cell::RefCell::new(Vec::new());
        facets(&json!({"visual": "heat", "fmt": {}}), &d, 700., 200., |a, b, w, h| {
            ends.borrow_mut().push(a["_extent"].clone());
            let (g, note) = plot::plot(a, b, w, h, &wide);
            (Body::Plot(g), note)
        });
        assert_eq!(ends.into_inner().last(), Some(&json!([2., 3.])));
    }

    /// 値を 2 つ以上積む図を並べるときは、積んだ高さで目盛りをそろえる（1 つの値の最大で切ると、どれも同じ高さになる）。
    #[test]
    fn piles_share_the_stacked_top() {
        let one = |a: i64, b: i64| {
            json!({"cells": [{"r": ["x"], "c": [], "v": [a, b]}], "dims": {"rows": [{"column": "工程", "part": ""}], "cols": []},
                "measures": [{"agg": "count"}, {"agg": "sum", "column": "数"}], "orders": [["x"]]})
        };
        let d = json!({"facets": [{"name": "A", "answer": one(2, 4)}, {"name": "B", "answer": one(3, 9)}], "measures": [{"agg": "count"}, {"agg": "sum"}]});
        let p = json!({"visual": "stack", "source": "lot", "fmt": {}});
        let wide = |t: &str, fs: f32, _: bool| t.chars().count() as f32 * fs * 0.6;
        let f = facets(&p, &d, 700., 240., |a, b, w, h| {
            let (g, note) = plot::plot(a, b, w, h, &wide);
            (Body::Plot(g), note)
        });
        let high = |i: usize| match &f.items[i].body {
            Body::Plot(g) => {
                g.marks.iter().filter_map(|m| if let plot::Mark::Box { h, styled: true, .. } = m { Some(*h) } else { None }).sum::<f32>()
            }
            _ => unreachable!("積み上げ"),
        };
        assert!((high(1) / high(0) - 2.).abs() < 0.02, "{} {}", high(0), high(1));
    }

    /// 並べた図で、同じ種類は同じ色（設備ごとに種類の並びが違っても）。色の数を超えるときは、1 つの図の中で重ならない方を採る。
    #[test]
    fn a_kind_has_one_color_in_every_box() {
        let one = |names: &[String]| {
            let cells: Vec<Value> = names.iter().enumerate().map(|(i, n)| json!({"r": [n], "c": [], "v": [90 - i]})).collect();
            json!({"cells": cells, "dims": {"rows": [{"column": "作業者", "part": ""}], "cols": []}, "measures": [{"agg": "count"}], "orders": [names]})
        };
        let mark = |n: &[usize]| n.iter().map(|i| format!("者{i:02}")).collect::<Vec<_>>();
        let wide = |t: &str, fs: f32, _: bool| t.chars().count() as f32 * fs * 0.6;
        for v in ["donut", "treemap"] {
            let d = json!({"facets": [{"name": "A", "answer": one(&mark(&[1, 2, 3]))}, {"name": "B", "answer": one(&mark(&[3, 1]))}]});
            let f = facets(&json!({"visual": v, "source": "lot", "fmt": {}}), &d, 700., 240., |a, b, w, h| {
                (Body::Plot(plot::plot(a, b, w, h, &wide).0), String::new())
            });
            let of = |i: usize, name: &str| {
                let Body::Plot(g) = &f.items[i].body else { unreachable!("下絵の図") };
                let k = g.zones.iter().position(|z| z.text.starts_with(name)).unwrap();
                let tones = g.marks.iter().filter_map(|m| match m {
                    plot::Mark::Area { tone, .. } | plot::Mark::Box { tone, styled: true, .. } => Some(*tone),
                    _ => None,
                });
                tones.collect::<Vec<_>>()[k]
            };
            assert_eq!((of(0, "者01"), of(0, "者03")), (of(1, "者01"), of(1, "者03")), "{v}");
            assert_ne!(of(0, "者01"), of(0, "者03"));
        }
        // 種類が色の数（12 前後）を超えても、2 周目の淡い色で、どの図でも同じ色・違う種類は違う色
        let d = json!({"facets": [{"name": "A", "answer": one(&mark(&[1, 2, 3, 4, 5, 6, 7])) }, {"name": "B", "answer": one(&mark(&[8, 9, 10, 11, 12, 13, 14, 15, 7]))},
            {"name": "C", "answer": one(&mark(&[15, 1]))}]});
        let f = facets(&json!({"visual": "donut", "source": "lot", "fmt": {}}), &d, 1200., 260., |a, b, w, h| {
            (Body::Plot(plot::plot(a, b, w, h, &wide).0), String::new())
        });
        let mut seen: std::collections::HashMap<String, plot::Tone> = Default::default();
        for i in &f.items {
            let Body::Plot(g) = &i.body else { unreachable!("下絵の図") };
            let tones = g.marks.iter().filter_map(|m| if let plot::Mark::Area { tone, .. } = m { Some(*tone) } else { None });
            for (z, t) in g.zones.iter().zip(tones).filter(|(z, _)| z.text.starts_with('者')) {
                let name = z.text.split(':').next().unwrap().to_string();
                assert_eq!(*seen.entry(name.clone()).or_insert(t), t, "{name}");
            }
        }
        let tones: Vec<_> = seen.values().collect();
        assert!(seen.len() > 12 && tones.iter().enumerate().all(|(i, t)| !tones[..i].contains(t)), "{seen:?}");
    }

    /// 並べた図の知らせのうち、どの設備にも言えることは下に 1 回だけ残す（設備ごとに違う数は言わない）。
    #[test]
    fn shared_notes_stay_once() {
        let one = json!({"cells": [{"r": ["a"], "c": [], "v": [1]}], "dims": {"rows": [{"column": "工程", "part": ""}], "cols": []}, "measures": [{"agg": "count"}]});
        let d = json!({"facets": [{"name": "A", "answer": one}, {"name": "B", "answer": one}]});
        let p = json!({"visual": "pareto", "source": "lot", "fmt": {}});
        let f =
            facets(&p, &d, 700., 240., |_, _, _, _| (Body::Later(String::new()), "大きい順・上位 3 件で 80%・その他の棒は途中まで".into()));
        assert_eq!(f.more, "大きい順・その他の棒は途中まで");
    }

    /// 並べたヒストグラムの縦軸は、区間ごとの計（段の頭）の最大でそろえる。空欄の区間・2 つ目の値は見ない。
    #[test]
    fn histograms_share_the_bin_top() {
        let d = json!({"dims": {"rows": [{"part": "bin"}, {"column": "直"}], "cols": []}, "cells": [
            {"r": [""], "c": [], "v": [99, 1]}, {"r": ["0"], "c": [], "v": [7, 500]}, {"r": ["0", "1直"], "c": [], "v": [4, 9]}]});
        assert_eq!(leaf_max(&json!({"visual": "hist"}), &d, 0), 7.);
        assert_eq!(leaf_max(&json!({"visual": "column"}), &d, 0), 4.);
    }

    /// 並べたヒートマップは、どの設備の図も同じ列（全部を合わせた並び）と同じ日付の行にする。無い所は空のまま。
    #[test]
    fn heat_maps_share_their_columns_and_days() {
        let dims = |rows: Value| json!({"rows": rows, "cols": [{"column": "材質", "part": ""}]});
        let day = json!({"column": "作業日", "part": "date"});
        let one = |cells: &[(&str, &str)]| {
            let cells: Vec<Value> = cells.iter().map(|(r, c)| json!({"r": [r], "c": [c], "v": [1]})).collect();
            let of = |k: &str| cells.iter().map(|x| x[k][0].clone()).collect::<Vec<_>>();
            json!({"answer": {"dims": dims(json!([day])), "measures": [{"agg": "count"}], "orders": [of("r"), of("c")], "labels": [{}, {}], "cells": cells}})
        };
        let whole =
            json!({"dims": dims(json!([{"column": "@equip"}, day])), "orders": [[], [], ["薄", "厚"]], "labels": [{}, {}, {"薄": "うす"}]});
        let p = json!({"visual": "heat"});
        let fs = same_cols(&p, &whole, same_days(&p, &[one(&[("2026-01-01", "厚")]), one(&[("2026-01-02", "薄"), ("2026-01-02", "厚")])]));
        for f in &fs {
            let a = &f["answer"];
            assert_eq!(series::col_leaves(a), [["薄"], ["厚"]]);
            assert_eq!(series::row_leaves(a), [["2026-01-01"], ["2026-01-02"]]);
            assert_eq!(a["labels"][1]["薄"], "うす");
        }
        let apart = same_cols(&p, &whole, vec![one(&[("2026-01-01", "厚")]), one(&[("2026-01-01", "薄")])]);
        assert_eq!(series::col_leaves(&apart[0]["answer"]), [["厚"]]);
        assert_eq!(same_cols(&json!({"visual": "bar"}), &whole, vec![one(&[("a", "厚")])]).len(), 1);
    }

    /// 並べた図の下でも、描いていない線・まとめた段・古い方だけの分を言う（字に数があると、設備ごとの数と間違えて落としていた）。
    #[test]
    fn small_charts_tell_what_every_one_shares() {
        assert_eq!(shared("−3σ の線は範囲の外"), Some("軸の範囲の外の線は描いていません"));
        assert_eq!(shared("4 段目からは合わせて描いています"), Some("4 段目からは合わせて描いています"));
        assert_eq!(shared("2,100 種類のうち古い方の分"), Some("種類が多い設備は古い方の分だけ"));
        assert_eq!((shared("帯の外 2 点"), shared("")), (None, None));
    }

    /// 並べた図の下では、描いていない分の断りを図の読み方より先に言う（終わりに置くと、幅が足りないとき先に落ちた）。
    #[test]
    fn what_is_left_out_comes_first() {
        let marks = ["太線＝中央値", plot::OUTSIDE].map(String::from);
        let t = joined("ほか 9 設備".into(), &marks, "図ごとに 5 行まで".into(), String::new());
        assert_eq!(t, format!("ほか 9 設備・{}・図ごとに 5 行まで・太線＝中央値", plot::OUTSIDE));
    }
}

//! グラフの系列（段 G2c-3c）: 系列の名前・前の名・描いた色と形・系列ごとの書式（今の画面の dashboard-panels.js の seriesNamer・serAliases・serFmt、
//! dashboard-editor.js の seriesNames、lotlist-pivot-charts.js の cof・trendSeries の形と目盛り）。
//! 組む所の書式のタブ（model::fmttab の「系列」）と、グラフを描く所（model::panel の横棒・時の縦棒）が同じ決まりを使う。

use super::compose::{meas_head, meas_label};
use super::panel::{arr, cat_colors_in, is_time_dim, js_sort, label, s};
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};

/// 足し上げる集計（ADDITIVE）。
/// 足し上げる数え方（件数・ロット数・合計・n）。時の段では無い日を 0 にし、棒にできる（平均などは線）。
pub const ADDITIVE: [&str; 4] = ["count", "lots", "sum", "n"];

/// 行の名前で系列にする形（seriesNames: 1 系列で行が 16 まで）。
const ROW_SERIES: [&str; 9] = ["column", "bar", "lollipop", "donut", "treemap", "pareto", "bubble", "box", "violin"];
const ROW_SERIES_MAX: usize = 16;
/// 列の葉の系列は 12 まで。
const COL_SERIES_MAX: usize = 12;
/// 名前で色を決める形（色の組を選んだとき: chart の rowColor）。
const PAL_ROW: [&str; 6] = ["column", "bar", "lollipop", "donut", "treemap", "bubble"];
/// 名前ごとの色にする行の数（few: 全部の行が 8 つまで）。
const FEW_MAX: usize = 8;

/// 値の名（measName: 役割と名前があれば名前・ほかは式つきの名）。
fn meas_name(m: &Value) -> String {
    if !m["role"].is_null() && m["name"].as_str().is_some_and(|n| !n.is_empty()) {
        return s(m, "name").to_string();
    }
    meas_label(m)
}

/// 系列の名前（seriesNamer: 見出しの字。式を外した名が別の値と同じになるときだけ、式つきの名で見分ける）。
pub fn name(ms: &[Value], m: &Value) -> String {
    let h = meas_head(m);
    if ms.iter().filter(|x| meas_head(x) == h).count() > 1 {
        return meas_name(m);
    }
    h
}

/// 値 m の系列の名と、前の名（式つきの名・式を外した名。serAliases）。
pub fn aliases(ms: &[Value], m: &Value) -> Vec<String> {
    let n = name(ms, m);
    let mut out = vec![n.clone()];
    for x in [meas_name(m), meas_head(m)] {
        if x != n && !out.contains(&x) {
            out.push(x);
        }
    }
    out
}

/// 書式の系列ごとの色・書式（fmt.colors・fmt.series）を、いまの系列の名で引ける形に（前の名で決めた物を写す。serFmt）。
pub fn ser_fmt(fm: &Value, ms: &[Value]) -> Value {
    let mut out = fm.clone();
    for k in ["colors", "series"] {
        let Some(src) = fm[k].as_object() else { continue };
        let mut map: Option<Map<String, Value>> = None;
        for m in ms {
            let a = aliases(ms, m);
            if src.get(&a[0]).is_some_and(|v| !v.is_null()) {
                continue;
            }
            if let Some(o) = a[1..].iter().find(|x| src.get(*x).is_some_and(|v| !v.is_null())) {
                map.get_or_insert_with(|| src.clone()).insert(a[0].clone(), src[o].clone());
            }
        }
        if let Some(m) = map {
            out[k] = Value::Object(m);
        }
    }
    out
}

/// 書式で名前に決めた色（cof の F.colors[name]）。
pub fn color_of(fm: &Value, name: &str) -> Option<u32> {
    super::look::hex_of(&fm["colors"][name])
}

/// 行の葉（行の段の数がそろったセルの鍵を、段ごとの並び〈orders〉の順に。buildModel の rows の data）。
pub fn row_leaves(d: &Value) -> Vec<Vec<String>> {
    leaves(d, "r", arr(&d["dims"]["rows"]).len(), 0)
}

pub fn col_leaves(d: &Value) -> Vec<Vec<String>> {
    leaves(d, "c", arr(&d["dims"]["cols"]).len(), arr(&d["dims"]["rows"]).len())
}

fn leaves(d: &Value, key: &str, n: usize, off: usize) -> Vec<Vec<String>> {
    if n == 0 {
        return Vec::new();
    }
    let mut seen: HashSet<Vec<&str>> = HashSet::new();
    let mut have: Vec<Vec<&str>> = Vec::new();
    for c in arr(&d["cells"]).iter().filter(|c| arr(&c[key]).len() == n) {
        let p: Vec<&str> = arr(&c[key]).iter().map(|k| k.as_str().unwrap_or("")).collect();
        if seen.insert(p.clone()) {
            have.push(p);
        }
    }
    // 段ごとの、鍵 → 並びの番号（同じ鍵が 2 つあれば先の番号）
    let order = |i: usize| -> HashMap<&str, usize> {
        arr(&d["orders"][off + i]).iter().enumerate().rev().filter_map(|(k, o)| Some((o.as_str()?, k))).collect()
    };
    let orders: Vec<_> = (0..n).map(order).collect();
    have.sort_by_cached_key(|p| p.iter().zip(&orders).map(|(k, o)| o.get(k).copied().unwrap_or(usize::MAX)).collect::<Vec<_>>());
    have.into_iter().map(|p| p.into_iter().map(String::from).collect()).collect()
}

/// 行の葉を、グラフと同じに並べ替えて（大きい順・小さい順。同じ値は元の並び）上位 N に切る（今の画面の trimRows。
/// 入る数〈fit〉は描く所の高さで決まるので、ここでは切らない）。値はグラフにする値（chartAt）。
fn trim_rows(panel: &Value, d: &Value, rows: &mut Vec<Vec<String>>) {
    let j = (panel["body"]["chartAt"].as_u64().unwrap_or(0) as usize).min(arr(&d["measures"]).len().saturating_sub(1));
    let how = s(panel, "sort");
    // 行ごとの計は 1 回だけ引く（比べるたびに答えの升を頭から探すと、行の多い表で重い）
    let mut sums: HashMap<Vec<&str>, f64> = HashMap::new();
    if matches!(how, "desc" | "asc") {
        for x in arr(&d["cells"]).iter().filter(|x| arr(&x["c"]).is_empty()) {
            let r = arr(&x["r"]).iter().filter_map(Value::as_str).collect();
            sums.insert(r, x["v"].get(j).and_then(Value::as_f64).unwrap_or(0.));
        }
    }
    let val = |p: &Vec<String>| sums.get(&p.iter().map(String::as_str).collect::<Vec<_>>()).copied().unwrap_or(0.);
    match how {
        "desc" => rows.sort_by(|a, b| val(b).total_cmp(&val(a))),
        "asc" => rows.sort_by(|a, b| val(a).total_cmp(&val(b))),
        _ => {}
    }
    if let Some(t) = panel["top"].as_u64().filter(|t| *t > 0) {
        rows.truncate(t as usize);
    }
}

/// 描く行の葉（trimRows）: 並べ替えて、入る数 fit か上位 N に切る。日付の並びで切るときは新しい方を残す。戻りは葉と、切ったときの知らせ。
pub fn fit_rows(panel: &Value, d: &Value, fit: usize) -> (Vec<Vec<String>>, String) {
    fit_leaves(panel, d, fit, row_leaves(d))
}

/// 葉を選んでから（描く数の無い行を除くなど）、入る数に切る。
pub fn fit_leaves(panel: &Value, d: &Value, fit: usize, mut rows: Vec<Vec<String>>) -> (Vec<Vec<String>>, String) {
    let all = rows.clone();
    let total = rows.len();
    let newest = s(panel, "sort").is_empty()
        && panel["top"].as_u64().unwrap_or(0) == 0
        && arr(&d["dims"]["rows"]).first().is_some_and(is_time_dim)
        && total > fit.max(1);
    if newest {
        rows.drain(..total - fit.max(1));
    } else {
        trim_rows(panel, d, &mut rows);
        rows.truncate(fit.max(1));
    }
    // 「設備 → 日付」を幅で切るとき: 端の設備が 3 本以下しか入らなければ設備の切れ目で止め、出した設備と残りの数を言う
    let mut span = String::new();
    let plain = s(panel, "sort").is_empty() && panel["top"].as_u64().unwrap_or(0) == 0 && !newest;
    if plain && rows.len() < total && rows.first().is_some_and(|p| p.len() > 1 && day_name(d, p, "").is_some()) {
        let up = |p: &[String]| p[..p.len() - 1].to_vec();
        let end = up(&rows[rows.len() - 1]);
        let part = rows.iter().filter(|p| up(p) == end).count();
        if part <= 3 && part < rows.len() && part < all.iter().filter(|p| up(p) == end).count() {
            rows.truncate(rows.len() - part);
        }
        let last = up(&rows[rows.len() - 1]);
        let count = |v: &[Vec<String>]| v.iter().filter(|p| up(p) == last).count();
        let cut = if count(&rows) < count(&all) { " の途中" } else { "" };
        let groups = |v: &[Vec<String>]| {
            let mut g: Vec<Vec<String>> = v.iter().map(|p| up(p)).collect();
            g.dedup();
            g
        };
        let (shown, left) = (groups(&rows), groups(&all).len());
        let name = |i: usize| leaf_name(d, &shown[i], 0);
        let who = if shown.len() > 1 { format!("{}〜{}", name(0), name(shown.len() - 1)) } else { name(0) };
        let dims = arr(&d["dims"]["rows"]);
        let unit = if dims.len() == 2 && s(&dims[0], "column") == "@equip" { "設備" } else { "組" };
        let more = if left > shown.len() { format!("・ほか {} {unit}", left - shown.len()) } else { String::new() };
        span = format!("（{who}{cut}{more}）");
    }
    // 全部見る手を言う（上位 n で切った・縦棒の 80 本の限りで切ったときは、大きくしても増えない）
    // （一覧の集計表の図は、広げる口が無いので言わない）
    if panel["top"].as_u64().unwrap_or(0) == 0 && !super::slice::truthy(&panel["list"]) && fit < super::column::MAX_ROWS {
        span = match span.strip_suffix('）') {
            Some(head) => format!("{head}。広げると出ます）"),
            None => "（広げると出ます）".into(),
        };
    }
    let how = match s(panel, "sort") {
        "desc" => "大きい順に ",
        "asc" => "小さい順に ",
        _ if newest => "新しい方の ",
        _ => "",
    };
    let note = if rows.len() < total {
        format!("{how}{} / {total} {}を描いています{span}", rows.len(), row_unit(d))
    } else {
        String::new()
    };
    (rows, note)
}

/// 行の数の単位: 段が 1 つで日なら「日」・設備なら「設備」・ほかは「行」。
fn row_unit(d: &Value) -> &'static str {
    let [x] = arr(&d["dims"]["rows"]) else { return "行" };
    match (s(x, "column"), s(x, "part")) {
        ("@workday", "") => "日",
        ("@equip", _) => "設備",
        (c, "date") if !c.starts_with('@') => "日",
        _ => "行",
    }
}

/// いちばん下の段が時の段なら、その短い形（10/2。tickLabel）。
pub fn day_name(d: &Value, p: &[String], xd: &str) -> Option<String> {
    let (k, x) = (p.last()?, &d["dims"]["rows"][p.len() - 1]);
    let text = is_time_dim(x).then(|| super::trend::tick_text(k, super::trend::time_part(x), xd))?;
    // 日付の無い行（空欄）は、札の字のまま（字の無い棒になっていた）
    Some(if text.is_empty() { label(d, p.len() - 1, k) } else { text })
}

/// 行の葉の横の字（catName）: いちばん下の段が時の段なら短い形（10/2。上の段があれば「ANF 10/2」）、ほかは行の名前。
pub fn cat_name(d: &Value, p: &[String], xd: &str) -> String {
    match day_name(d, p, xd) {
        Some(t) if p.len() > 1 => format!("{} {t}", leaf_name(d, &p[..p.len() - 1], 0)),
        Some(t) => t,
        None => leaf_name(d, p, 0),
    }
}

/// 行の葉の off 段目からの名前。どの段の日付も短い形で書く（「2026/09/28(月) / 通常」は狭い所で切れて、どの日か分からない）。
pub fn short_leaf(d: &Value, p: &[String], off: usize, xd: &str) -> String {
    let one = |i: usize| day_name(d, &p[..=i], xd).unwrap_or_else(|| label(d, i, &p[i]));
    (off..p.len()).map(one).collect::<Vec<_>>().join(" / ")
}

/// 縦棒の上の段の帯（upBands）: 行が「設備など → 日付」で、上の段が 1 続きずつ並ぶときの（始め・終わり・名前）。
/// 日付だけ・並べ替えでばらけたときは空。
pub fn up_bands(d: &Value, rows: &[Vec<String>]) -> Vec<(usize, usize, String)> {
    if !rows.first().is_some_and(|p| p.len() > 1 && day_name(d, p, "").is_some()) {
        return Vec::new();
    }
    runs_of(rows, |p| leaf_name(d, &p[..p.len() - 1], 0))
}

/// 1 段目の名前の帯（一覧の集計表の縦棒: 段が 2 つ以上で、下の段が日付でないとき。上の段まで横の目盛りに書くと、字が切れて
/// 同じ字が並ぶ）。
pub fn top_bands(d: &Value, rows: &[Vec<String>]) -> Vec<(usize, usize, String)> {
    if !rows.first().is_some_and(|p| p.len() > 1) {
        return Vec::new();
    }
    runs_of(rows, |p| leaf_name(d, &p[..1], 0))
}

/// 1 段目と、いちばん下の段の間の段の帯（上の段の帯の中のまとまり。段が 3 つ以上のとき）。
pub fn mid_bands(d: &Value, rows: &[Vec<String>]) -> Vec<(usize, usize, String)> {
    if !rows.first().is_some_and(|p| p.len() > 2) {
        return Vec::new();
    }
    // 名前は上の段まで入れて比べる（隣の設備の同じ合金を 1 つにしない）
    let mid = |p: &[String]| p[1..p.len() - 1].iter().enumerate().map(|(i, k)| label(d, 1 + i, k)).collect::<Vec<_>>().join(" / ");
    let runs = runs_of(rows, |p| leaf_name(d, &p[..p.len() - 1], 0));
    runs.into_iter().map(|(a, b, _)| (a, b, mid(&rows[a]))).collect()
}

fn runs_of(rows: &[Vec<String>], name_of: impl Fn(&[String]) -> String) -> Vec<(usize, usize, String)> {
    let mut out: Vec<(usize, usize, String)> = Vec::new();
    for (i, p) in rows.iter().enumerate() {
        let name = name_of(p);
        match out.iter().position(|b| b.2 == name) {
            Some(k) if k + 1 == out.len() => out[k].1 = i,
            Some(_) => return Vec::new(),
            None => out.push((i, i, name)),
        }
    }
    out
}

/// 葉の名前（段の札を「 / 」でつなぐ。rowName・colName）。
pub fn leaf_name(d: &Value, p: &[String], off: usize) -> String {
    p.iter().enumerate().map(|(i, k)| label(d, off + i, k)).collect::<Vec<_>>().join(" / ")
}

/// 行の名前ごとの色（chart の rowColor: 行の段が 1 つ・列の段なし・作業日など @ でも時の段でもなく・全部の行が 8 つまで。
/// 色の組を選んだ横棒・縦棒など〈列の段なし〉も名前ごとに組の色）。名前ごとの色にしないときは None。
pub fn row_colors(panel: &Value, d: &Value) -> Option<Vec<(String, u32)>> {
    let rows_dim = arr(&d["dims"]["rows"]);
    let nc = arr(&d["dims"]["cols"]).len();
    let leaves = row_leaves(d);
    let r0 = rows_dim.first();
    // 一覧の集計表は色の数まで（今の画面の fewColors: 色が足りないと、別の名前が同じ色になる）。ダッシュボードは 8 つまで（今の画面と同じ）
    let most = if panel["list"] == true { crate::theme::dash::CAT.len() } else { FEW_MAX };
    let few =
        rows_dim.len() == 1 && nc == 0 && r0.is_some_and(|r| !s(r, "column").starts_with('@') && !is_time_dim(r)) && leaves.len() <= most;
    let pal = super::look::palette_of(&panel["fmt"]);
    let by_pal = pal.is_some() && nc == 0 && PAL_ROW.contains(&s(panel, "visual"));
    // 一覧の集計表で 1 つだけに絞った行は、名前の色にしない（絞っただけで棒の色が替わった）
    let few = few && !(panel["list"] == true && leaves.len() == 1);
    if !(few || by_pal) || leaves.is_empty() {
        return None;
    }
    let mut names: Vec<String> = leaves.iter().map(|p| leaf_name(d, p, 0)).collect();
    js_sort(&mut names);
    Some(cat_colors_in(&names, pal.as_deref().unwrap_or(&crate::theme::dash::CAT)))
}

/// 系列の 1 つ（組む所の「系列」の行）: 名前・描いた色・描いた形と目盛り（時系列・線・面・組み合わせ。ほかは None）。
#[derive(Clone, Debug, PartialEq)]
pub struct Drawn {
    pub name: String,
    pub color: u32,
    pub kind: Option<&'static str>,
    pub axis: Option<&'static str>,
}

/// 時系列・線・面・組み合わせの形か（組む所の COMBO_VIS: 系列ごとに形と目盛りを決められる）。
pub fn combo_vis(v: &str) -> bool {
    matches!(v, "combo" | "time" | "line" | "area")
}

/// 描いている形（shapeOf）: 時系列を選んでも、行の 1 段目が時の段でなければ縦棒。
pub fn shape_of<'a>(visual: &'a str, d: &Value) -> &'a str {
    if visual == "time" && !super::trend::is_time(d) {
        "column"
    } else {
        visual
    }
}

/// 線・面の形か（LINE_VIS: 数値ラベルは「付ける」だけ）。
pub fn line_vis(v: &str) -> bool {
    matches!(v, "line" | "area")
}

/// いまの答えの系列（seriesNames: 列の段があれば列の葉〈12 まで〉、1 系列で行が 16 までの形は行の葉、ほかは値）と、描いた色・形・目盛り。
/// 色は書式の名前の色 → 描いた色（cof）→ 系列の色の i 番目（組む所の shown）。
pub fn drawn(panel: &Value, d: &Value) -> Vec<Drawn> {
    if d["cells"].as_array().is_none() || d["dims"].is_null() {
        return Vec::new();
    }
    let ms = arr(&d["measures"]);
    let fm = ser_fmt(&panel["fmt"], ms);
    let colors = super::trend::ser_colors(panel, d);
    let at = |i: usize| colors[i % colors.len()];
    let visual = shape_of(s(panel, "visual"), d);
    let nr = arr(&d["dims"]["rows"]).len();
    let cols = col_leaves(d);
    let named = |n: String, c: u32| Drawn { color: color_of(&fm, &n).unwrap_or(c), name: n, kind: None, axis: None };
    let mut out: Vec<Drawn> = if !cols.is_empty() {
        // 図と同じ色（種類は名前で決まる色。前は並びの順の色で、書式の「系列」の色の四角が図と違った。版 3.219.0）
        let names: Vec<String> = cols.iter().map(|p| leaf_name(d, p, nr)).collect();
        let colors = super::trend::col_colors(panel, d, &names, usize::from(combo_vis(visual)));
        names.into_iter().zip(colors).take(COL_SERIES_MAX).map(|(n, c)| named(n, c)).collect()
    } else {
        let mut rows = row_leaves(d);
        trim_rows(panel, d, &mut rows);
        if ROW_SERIES.contains(&visual) && rows.len() <= ROW_SERIES_MAX {
            // 行の色: 名前ごとの色（rowColor）か、1 つ目の値の系列の色（cof(値の名, 系列の色の 1 つ目)）
            let rc = row_colors(panel, d);
            let j = (panel["body"]["chartAt"].as_u64().unwrap_or(0) as usize).min(ms.len().saturating_sub(1));
            let base = ms.get(j).map(|m| color_of(&fm, &name(ms, m)).unwrap_or(at(j))).unwrap_or(at(0));
            rows.iter()
                .map(|p| {
                    let n = leaf_name(d, p, 0);
                    let c = rc.as_ref().and_then(|x| x.iter().find(|(k, _)| *k == n)).map(|x| x.1).unwrap_or(base);
                    named(n, c)
                })
                .collect()
        } else {
            ms.iter().enumerate().map(|(i, m)| named(name(ms, m), at(i))).collect()
        }
    };
    if combo_vis(visual) {
        kinds(visual, d, &fm, &mut out);
    }
    out
}

/// 時系列・線・面・組み合わせの、系列ごとの描いた形と目盛り（trendSeries の SER: stack は bar・sarea は area に）。
fn kinds(visual: &str, d: &Value, fm: &Value, out: &mut [Drawn]) {
    let ms = arr(&d["measures"]);
    let Some(m0) = ms.first() else { return };
    let nc = arr(&d["dims"]["cols"]).len();
    let additive = |m: &Value| ADDITIVE.contains(&s(m, "agg")) && !super::compose::truthy(&m["show"]);
    let extra = nc > 0 && ms.len() > 1;
    let stack = nc > 0 && additive(m0) && (visual == "time" || (visual == "combo" && extra));
    let kind0 = match visual {
        "time" if stack => "stack",
        "time" => "bar",
        "area" => "area",
        _ => "line",
    };
    // 系列（列の葉か値）: (形・目盛り・積む・全体の線)
    let mut ser: Vec<(&'static str, &'static str, bool, bool)> = Vec::new();
    if nc > 0 {
        let col_kind = if stack {
            "stack"
        } else if kind0 == "bar" {
            "line"
        } else {
            kind0
        };
        // 組む所に並ぶのは列の葉だけ（2 つ目からの値の全体の線は並ばない: seriesNames）
        ser.extend(out.iter().map(|_| (col_kind, "left", stack, false)));
    } else {
        ser.extend(ms.iter().enumerate().map(|(j, m)| {
            // 2 つ目からと、足せない数え方（平均など）の棒は線
            let k = if j > 0 || (kind0 == "bar" && !ADDITIVE.contains(&s(m, "agg"))) { "line" } else { kind0 };
            (k, if j == 0 || super::trend::one_axis(d, j) { "left" } else { "right" }, false, false)
        }));
    }
    let combo = visual == "combo";
    let sfm = &fm["series"];
    let mut auto_axis = vec![false; ser.len()];
    for (i, q) in ser.iter_mut().enumerate() {
        let Some(nm) = out.get(i).map(|x| x.name.clone()) else { continue };
        let f = &sfm[nm.as_str()];
        let auto = combo && !q.2 && !q.3;
        match s(f, "kind") {
            "bar" => q.0 = "bar",
            "line" => q.0 = "line",
            "area" => q.0 = "area",
            _ if auto => q.0 = if i == 0 { "bar" } else { "line" },
            _ => {}
        }
        match s(f, "axis") {
            "left" => q.1 = "left",
            "right" => q.1 = "right",
            _ if auto => auto_axis[i] = true,
            _ => {}
        }
    }
    // 組み合わせの目盛りの既定: 1 つ目の系列と桁が 3 倍より違う系列は右の目盛り
    if auto_axis.iter().any(|a| *a) {
        let peak = |j: usize| peak_of(d, nc, j);
        let a = peak(0);
        for i in 0..ser.len() {
            if auto_axis[i] {
                let b = peak(i);
                ser[i].1 = if i == 0 || a == 0. || b == 0. || (b / a <= 3. && a / b <= 3.) { "left" } else { "right" };
            }
        }
    }
    for (x, q) in out.iter_mut().zip(ser) {
        x.kind = Some(match q.0 {
            "stack" => "bar",
            k => k,
        });
        x.axis = Some(q.1);
    }
}

/// 系列 i の値の絶対値の最大（列の段が無ければ値 i の行の葉の値。列の段では列 i の 1 つ目の値）。
fn peak_of(d: &Value, nc: usize, i: usize) -> f64 {
    let nr = arr(&d["dims"]["rows"]).len();
    let cols = col_leaves(d);
    arr(&d["cells"])
        .iter()
        .filter(|c| arr(&c["r"]).len() == nr && nr > 0)
        .filter_map(|c| {
            let cp: Vec<String> = arr(&c["c"]).iter().map(|k| k.as_str().unwrap_or("").to_string()).collect();
            if nc == 0 {
                cp.is_empty().then(|| c["v"][i].as_f64()).flatten()
            } else {
                (cols.get(i) == Some(&cp)).then(|| c["v"][0].as_f64()).flatten()
            }
        })
        .fold(0., |a: f64, v| a.max(v.abs()))
}

/// 積み上げを一時的に合計にした答え（今の画面の flatAnswer: 列の段を外す。列の段の頭が空の数〈その行の全体〉は答えにいつもある）。
pub fn flat(d: &Value) -> Value {
    let nr = d["dims"]["rows"].as_array().map_or(0, Vec::len);
    let mut x = d.clone();
    x["dims"]["cols"] = serde_json::json!([]);
    if let Some(a) = x["cells"].as_array_mut() {
        a.retain(|c| c["c"].as_array().is_none_or(Vec::is_empty));
    }
    for k in ["orders", "labels"] {
        if let Some(a) = x[k].as_array_mut() {
            a.truncate(nr);
        }
    }
    x
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn wip() -> Value {
        json!({"cells": [{"c": [], "r": [], "v": [1200]}, {"c": [], "r": ["$生産"], "v": [654]}, {"c": [], "r": ["$保留"], "v": [216]}],
            "dims": {"cols": [], "rows": [{"column": "仕掛区分", "part": ""}]},
            "labels": [{"$保留": "保留", "$生産": "生産"}], "measures": [{"agg": "lots"}], "orders": [["$保留", "$生産"]]})
    }

    /// 行の名前の系列は、グラフと同じ並べ替え・上位 N（段 G2c-3c-2。今の画面の trimRows。前は答えの並びのままで、大きい順の横棒と食い違った）。
    #[test]
    fn drawn_rows_follow_the_chart_order() {
        let names = |p: Value| drawn(&p, &wip()).into_iter().map(|x| x.name).collect::<Vec<_>>();
        assert_eq!(names(json!({"visual": "bar"})), ["保留", "生産"], "並べ替えなし: 答えの並び");
        assert_eq!(names(json!({"visual": "bar", "sort": "desc"})), ["生産", "保留"]);
        assert_eq!(names(json!({"visual": "bar", "sort": "asc"})), ["保留", "生産"]);
        assert_eq!(names(json!({"visual": "bar", "sort": "desc", "top": 1})), ["生産"], "上位 N で切る");
    }

    /// 系列の名前: 横棒は行の葉（並びの順・名前ごとの色・書式の色が勝つ）、時系列は値の名（形は棒・左の目盛り）。
    #[test]
    fn drawn_rows_and_measures() {
        let p = json!({"visual": "bar", "source": "lot", "fmt": {"colors": {"生産": "#123456"}}});
        let got: Vec<(String, u32)> = drawn(&p, &wip()).into_iter().map(|x| (x.name, x.color)).collect();
        let rc = row_colors(&p, &wip()).unwrap();
        assert_eq!(got, vec![("保留".into(), rc.iter().find(|x| x.0 == "保留").unwrap().1), ("生産".into(), 0x123456)]);
        let t = json!({"visual": "time", "source": "work"});
        let d = json!({"cells": [{"c": [], "r": ["2026-10-01"], "v": [3]}], "dims": {"cols": [], "rows": [{"column": "@workday", "part": ""}]},
            "measures": [{"agg": "lots"}], "orders": [["2026-10-01"]]});
        let x = drawn(&t, &d);
        assert_eq!((x.len(), x[0].kind, x[0].axis), (1, Some("bar"), Some("left")));
        assert_eq!(x[0].color, super::super::look::series_colors(&t)[0]);
        // 平均（足し上げない値）は線
        let d2 = json!({"cells": [], "dims": {"cols": [], "rows": [{"column": "@workday", "part": ""}]}, "measures": [{"agg": "avg", "column": "重量"}]});
        assert_eq!(drawn(&t, &d2)[0].kind, Some("line"));
    }

    /// 行の名前の色: 一覧の集計表は色の数（6）まで（7 つ目からは 1 色。別の名前が同じ色にならない）。ダッシュボードは 8 つまで。
    #[test]
    fn list_rows_never_share_a_color() {
        let of = |n: usize, list: bool| {
            let cells: Vec<Value> = (0..n).map(|i| json!({"c": [], "r": [format!("設備{i}")], "v": [1]})).collect();
            let orders: Vec<String> = (0..n).map(|i| format!("設備{i}")).collect();
            let d = json!({"cells": cells, "dims": {"cols": [], "rows": [{"column": "設備", "part": ""}]}, "measures": [{"agg": "count"}], "orders": [orders]});
            row_colors(&json!({"visual": "column", "source": "lot", "list": list, "fmt": {}}), &d)
        };
        let six = of(6, true).unwrap();
        assert!(six.iter().enumerate().all(|(i, a)| six[..i].iter().all(|b| a.1 != b.1)), "{six:?}");
        assert_eq!((of(7, true), of(8, false).map(|x| x.len())), (None, Some(8)));
    }

    /// 一覧の集計表で 1 つだけに絞った行は、名前の色にしない（絞っただけで棒の色が替わった）。ダッシュボードは名前の色のまま。
    #[test]
    fn one_row_keeps_the_color_of_the_series() {
        let d = json!({"cells": [{"c": [], "r": ["CR1"], "v": [1]}], "dims": {"cols": [], "rows": [{"column": "設備", "part": ""}]},
            "measures": [{"agg": "count"}], "orders": [["CR1"]]});
        let of = |list: bool| row_colors(&json!({"visual": "column", "source": "lot", "list": list, "fmt": {}}), &d).is_some();
        assert_eq!((of(true), of(false)), (false, true));
    }

    /// 時系列を選んでも行の 1 段目が時の段でなければ縦棒で描くので、系列の形も目盛りも言わない（今の画面と同じ）。
    #[test]
    fn time_on_names_has_no_shape() {
        let x = drawn(&json!({"visual": "time", "source": "lot"}), &wip());
        assert!(!x.is_empty() && x.iter().all(|x| x.kind.is_none() && x.axis.is_none()));
    }

    /// 組み合わせの既定（1 つ目は棒・ほかは線・桁が 3 倍より違えば右）と、書式の形・目盛りが勝つ。前の名で決めた色も引く。
    #[test]
    fn combo_kinds_and_aliases() {
        let d = json!({"cells": [{"c": [], "r": ["a"], "v": [10, 100]}, {"c": [], "r": ["b"], "v": [20, 25]}],
            "dims": {"cols": [], "rows": [{"column": "x", "part": ""}]}, "measures": [{"agg": "lots"}, {"agg": "count"}], "orders": [["a", "b"]]});
        let p = json!({"visual": "combo", "source": "lot"});
        let x = drawn(&p, &d);
        assert_eq!(
            x.iter().map(|q| (q.kind, q.axis)).collect::<Vec<_>>(),
            vec![(Some("bar"), Some("left")), (Some("line"), Some("right"))]
        );
        let n1 = x[1].name.clone();
        let p2 = json!({"visual": "combo", "source": "lot", "fmt": {"series": {n1.clone(): {"kind": "area", "axis": "left"}}}});
        assert_eq!(drawn(&p2, &d)[1].kind, Some("area"));
        assert_eq!(drawn(&p2, &d)[1].axis, Some("left"));
        // 前の名（式つき）で決めた色は、いまの名（見出し）でも引ける
        let ms = vec![json!({"agg": "sum", "column": "重量", "expr": "÷1000", "per": "", "hideExpr": true})];
        let a = aliases(&ms, &ms[0]);
        let fm = json!({"colors": {a.last().unwrap().clone(): "#abcdef"}});
        if a.len() > 1 {
            assert_eq!(color_of(&ser_fmt(&fm, &ms), &a[0]), Some(0xabcdef));
        }
        // 時系列を選んでも縦棒で描いているとき（行の 1 段目が日付でない）は、縦棒と同じ系列（行の名前ごと。形・目盛りは無い）
        let d = json!({"cells": [{"c": [], "r": ["a"], "v": [10]}, {"c": [], "r": ["b"], "v": [20]}],
            "dims": {"cols": [], "rows": [{"column": "x", "part": ""}]}, "measures": [{"agg": "lots"}], "orders": [["a", "b"]]});
        let of = |v: &str| drawn(&json!({"visual": v, "source": "lot"}), &d);
        assert_eq!(of("time"), of("column"));
        assert_eq!(of("time").iter().map(|q| (q.name.as_str(), q.kind)).collect::<Vec<_>>(), [("a", None), ("b", None)]);
    }

    /// 列の段の系列の色は、図に描いた色（種類は名前で決まる色）。
    #[test]
    fn drawn_columns_have_the_color_of_the_chart() {
        let cell = |c: &str| json!({"c": [c], "r": ["a"], "v": [10]});
        let d = json!({"cells": [cell("厚"), cell("薄")], "dims": {"cols": [{"column": "区分", "part": ""}], "rows": [{"column": "x", "part": ""}]},
            "measures": [{"agg": "lots"}], "orders": [["a"], ["厚", "薄"]]});
        let p = json!({"visual": "stack", "source": "lot"});
        let names: Vec<String> = vec!["厚".into(), "薄".into()];
        let got: Vec<u32> = drawn(&p, &d).iter().map(|x| x.color).collect();
        assert_eq!(got, super::super::trend::col_colors(&p, &d, &names, 0));
        assert_ne!(got[0], super::super::look::series_colors(&p)[0], "並びの順の色ではない");
    }

    /// 合計にした答え: 列の段を外し、その行の全体の数（列の段の頭が空の数）だけを残す
    #[test]
    fn flat_keeps_the_whole_of_each_row() {
        let d = serde_json::json!({"dims": {"rows": ["日"], "cols": ["直"]}, "orders": [["$1"], ["$a", "$b"]], "labels": [{"$1": "1"}, {}],
            "cells": [{"r": ["$1"], "c": ["$a"], "v": [2]}, {"r": ["$1"], "c": ["$b"], "v": [3]}, {"r": ["$1"], "c": [], "v": [5]}, {"r": [], "c": [], "v": [5]}]});
        let x = flat(&d);
        assert_eq!(x["cells"].as_array().unwrap().len(), 2);
        assert_eq!(x["cells"][0]["v"][0], 5);
        assert_eq!((x["dims"]["cols"].as_array().unwrap().len(), x["orders"].as_array().unwrap().len()), (0, 1));
        assert_eq!(x["labels"].as_array().unwrap().len(), 1);
    }
}

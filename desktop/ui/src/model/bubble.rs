//! バブル（bubble）の見せる値。今の画面の lotlist-pivot-charts.js の bubbleChart と、ダッシュボードのパネル（dashboard-panels.js の
//! 詰めた形 compact・凡例の段・名前ごとの色）と同じ決まりで、答えとパネルの組み・中身の大きさから、描く物（円・目盛り・基準線・名前・軸の名前・凡例）を決める。
//!
//! - 行の葉ごとに 1 つの円。1 つ目の値＝横・2 つ目＝縦・3 つ目＝円の大きさ（面積が |値| に比例。最大の円の半径は図の短い辺の 1/9〈8〜40〉、最小 2.5）
//! - 大きい円から描く（小さい円が上に見える）。色は書式の名前ごとの色 → 名前の色（行の段が 1 つで種類が 8 つまで）→ 系列の色の i 番目
//! - 横・縦の目盛りは 0 から始めない（niceRange。縦は書式の縦軸の範囲 ymin・ymax を当てる）。縦の目盛りの字は 16px より詰まれば 1 つおき
//! - 名前（行の名前を 8 字まで）は、数値ラベルが上・中のとき、点が 60 までなら、ほかの名前・円と重ならない物だけ
//! - 色の組（書式の palette）は名前ごとの色と系列の色に当てる（段 G2c-3a）。別のデータと合わせた答え（link）の役割の色は段 G2c-4 で写す

use super::compose::{meas_head, meas_label};
use super::panel::{arr, cat_colors_in, is_time_dim, js_len, js_sort, label, labels_on, panel_fmt, s};
use serde_json::Value;

/// 点 1 つ（行の鍵・横・縦・大きさの値）
type Pt = (Vec<String>, f64, f64, f64);

/// 当たる行が無いときの知らせ（dashboard-panels.js の .dp-empty の字）
pub const EMPTY_ROWS: &str = "当たる行がありません（条件・期間を見直してください）";

/// 警告の赤（基準線の既定の色。lotlist-pivot-charts.js の ALERT）
const ALERT: u32 = 0xc9564a;

/// 円 1 つ（描く順。大きい円から）。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Dot {
    pub x: f32,
    pub y: f32,
    pub r: f32,
    pub color: u32,
    /// 円の題（「CR1: 12.5, 3・大きさ 40」）と、行の鍵の並び
    pub title: String,
    pub key: Vec<String>,
}

/// 置けた名前（字の左の端と字の下の線〈y〉）。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Name {
    pub x: f32,
    pub y: f32,
    pub text: String,
}

/// 基準線（横の線と右の端の字）。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Ref {
    pub y: f32,
    pub color: u32,
    pub text: String,
    pub tip: String,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Bubble {
    /// 描けないときの知らせ（値が 3 つ無い・3 つの値がそろう点が無い）。ほかは空
    pub empty: String,
    /// 図の大きさ（凡例の段を引いた高さ）と、描く所の左・右・上・下の余白
    pub w: f32,
    pub h: f32,
    pub pl: f32,
    pub pr: f32,
    pub pt: f32,
    pub pb: f32,
    /// 横の目盛り（横の位置と字）・縦の目盛り（縦の位置と字）・補助線を引くか
    pub xticks: Vec<(f32, String)>,
    pub yticks: Vec<(f32, String)>,
    pub grid: bool,
    pub refs: Vec<Ref>,
    pub dots: Vec<Dot>,
    pub names: Vec<Name>,
    /// 軸の名前（「〇〇の平均 →」）と、凡例の字（「円の大きさ＝件数」。凡例の段を出さないときは空）
    pub xname: String,
    pub yname: String,
    pub legend: String,
    /// 凡例の段を図の下に置くか（書式の凡例が「下」のとき。ほかは図の上: dashboard-panels.js の legBottom）
    pub legend_below: bool,
}

/// きりの良い範囲（niceRange: 0 から始めない。lo〜hi を 4〜6 つに分ける刻み 1・2・2.5・5・10 × 10^k）→ (下・上・目盛り)。
pub fn nice_range(lo: f64, hi: f64) -> (f64, f64, Vec<f64>) {
    let (mut lo, mut hi) = (lo, hi);
    // !(hi > lo) と同じ（NaN も広げる）
    if hi.partial_cmp(&lo) != Some(std::cmp::Ordering::Greater) {
        let pad = if hi.abs() * 0.1 != 0. { hi.abs() * 0.1 } else { 1. };
        lo -= pad;
        hi += pad;
    }
    let raw = (hi - lo) / 4.;
    let e = 10f64.powf(raw.log10().floor());
    let step = [1., 2., 2.5, 5., 10.].iter().map(|k| k * e).find(|x| *x >= raw).unwrap_or(10. * e);
    let (a, b) = ((lo / step).floor() * step, (hi / step).ceil() * step);
    let mut ticks = Vec::new();
    let mut t = a;
    while t <= b + step / 2. && ticks.len() < 1000 {
        ticks.push(js_round(t / step) * step);
        t += step;
    }
    (a, b, ticks)
}

/// JS の Math.round（ちょうど半分は大きい方へ）。
fn js_round(x: f64) -> f64 {
    (x + 0.5).floor()
}

/// 書式の縦軸の範囲（rangeFix: ymin・ymax を決めていれば、その範囲の内の目盛りだけ）。
pub(super) fn range_fix(fm: &Value, r: (f64, f64, Vec<f64>)) -> (f64, f64, Vec<f64>) {
    let (ymin, ymax) = (fm["ymin"].as_f64(), fm["ymax"].as_f64());
    if ymin.is_none() && ymax.is_none() {
        return r;
    }
    let lo = ymin.unwrap_or(r.0);
    let hi = match ymax {
        Some(h) if h > lo => h,
        _ => r.1.max(lo + 1e-9),
    };
    let ticks = nice_range(lo, hi).2.into_iter().filter(|t| *t >= lo - 1e-9 && *t <= hi + 1e-9).collect();
    (lo, hi, ticks)
}

/// 字の色（#rrggbb）→ 色。読めなければ None。
fn hex(c: &Value) -> Option<u32> {
    c.as_str().and_then(|t| t.strip_prefix('#')).filter(|t| t.len() == 6).and_then(|t| u32::from_str_radix(t, 16).ok())
}

/// 名前を n 字まで（clip: 長ければ n−1 字と「…」。字の数は JS の length）。
pub(super) fn clip(t: &str, n: usize) -> String {
    if js_len(t) <= n {
        return t.to_string();
    }
    let mut out = String::new();
    for ch in t.chars() {
        if js_len(&out) + ch.len_utf16() > n - 1 {
            break;
        }
        out.push(ch);
    }
    out + "…"
}

/// 系列の名前（seriesNamer: 見出しの字。式を外した名が別の値と同じになるときだけ、式つきの名で見分ける）。
fn series_name(ms: &[Value], m: &Value) -> String {
    let h = meas_head(m);
    if ms.iter().filter(|x| meas_head(x) == h).count() > 1 {
        if !m["role"].is_null() && m["name"].as_str().is_some_and(|n| !n.is_empty()) {
            return s(m, "name").to_string();
        }
        return meas_label(m);
    }
    h
}

/// 行の葉（buildModel の rows の data: 行の段の数がそろったセルの鍵を、段ごとの並び〈orders〉の順に）。
fn leaf_paths(d: &Value, nr: usize) -> Vec<Vec<String>> {
    let mut have: Vec<Vec<String>> = Vec::new();
    for c in arr(&d["cells"]) {
        let r: Vec<String> = arr(&c["r"]).iter().map(|k| k.as_str().unwrap_or("").to_string()).collect();
        if nr > 0 && r.len() == nr && !have.contains(&r) {
            have.push(r);
        }
    }
    let rank = |i: usize, k: &str| arr(&d["orders"][i]).iter().position(|o| o.as_str() == Some(k)).unwrap_or(1_000_000_000);
    have.sort_by(|a, b| (0..nr).map(|i| rank(i, &a[i]).cmp(&rank(i, &b[i]))).find(|o| o.is_ne()).unwrap_or(std::cmp::Ordering::Equal));
    have
}

/// 行の全体（列の段の頭が空）のセルの j 番目の値（数でなければ None）。
fn value(d: &Value, path: &[String], j: usize) -> Option<f64> {
    arr(&d["cells"])
        .iter()
        .find(|c| {
            arr(&c["c"]).is_empty() && arr(&c["r"]).len() == path.len() && arr(&c["r"]).iter().zip(path).all(|(k, p)| k.as_str() == Some(p))
        })
        .and_then(|c| c["v"][j].as_f64())
}

/// 点の名前（freeLabels）: 点の箱とほかの名前に重ならず、area（左・右・上・下の端）を出ない物だけ。dots … (x, y, 半径)・most … 名前の字の数の上限・wide … 字の幅・
/// round … 右上に置けないとき、左上・右下・左下・真上・真下にも置くか（そのときは、ほかの点の方が近い所には置かない: 別の点の名前に読めた）。
pub(super) fn free_names(
    dots: &[(f32, f32, f32)],
    names: &[String],
    most: usize,
    area: [f32; 4],
    wide: &dyn Fn(&str) -> f32,
    round: bool,
) -> Vec<Name> {
    let mut boxes: Vec<[f32; 4]> = dots.iter().map(|(x, y, r)| [x - r, x + r, y - r, y + r]).collect();
    let mut out = Vec::new();
    // 名前の箱から点の縁までの隔たり
    let gap = |b: &[f32; 4], (x, y, r): &(f32, f32, f32)| (b[0] - x).max(x - b[1]).max(0.).hypot((b[2] - y).max(y - b[3]).max(0.)) - r;
    for (i, ((x, y, r), name)) in dots.iter().zip(names).enumerate() {
        let text = clip(name, most);
        let tw = wide(&text);
        let at = |left: bool, low: bool| {
            let (x0, y0) = (if left { x - r - 2. - tw } else { x + r + 2. }, if low { y + r - 1. } else { y - r - 13. });
            [x0, x0 + tw, y0, y0 + 14.]
        };
        let free = |b: &[f32; 4]| {
            b[0] >= area[0]
                && b[1] <= area[1]
                && b[2] >= area[2]
                && b[3] <= area[3]
                && !boxes.iter().any(|q| b[0] < q[1] && q[0] < b[1] && b[2] < q[3] && q[2] < b[3])
        };
        let mine = |b: &[f32; 4]| {
            let others = dots.iter().take(names.len()).enumerate().filter(|(k, _)| *k != i);
            // 字の真ん中も、自分の点にいちばん近い（隣の点の真下に来ると、その点の名に見える）
            let mid = |q: &(f32, f32, f32)| ((b[0] + b[1]) / 2. - q.0).hypot((b[2] + b[3]) / 2. - q.1);
            !round || others.map(|x| x.1).all(|q| gap(b, q) > gap(b, &dots[i]) + 3. && mid(q) > mid(&dots[i]))
        };
        // 真上・真下（直線が点を斜めに通るときも、離れずに置ける）
        let mid = |low: bool| {
            let y0 = if low { y + r + 2. } else { y - r - 16. };
            [x - tw / 2., x + tw / 2., y0, y0 + 14.]
        };
        let spots = [at(false, false), at(true, false), at(false, true), at(true, true), mid(false), mid(true)];
        let Some(b) = spots.into_iter().take(if round { 6 } else { 1 }).find(|b| free(b) && mine(b)) else { continue };
        boxes.push(b);
        out.push(Name { x: b[0], y: b[3] - 2., text });
    }
    out
}

/// パネルの中身の幅 w・高さ h（凡例の段を含む）のバブル。
pub fn bubble(panel: &Value, d: &Value, w: f32, h: f32) -> Bubble {
    let fm = &panel["fmt"];
    let ms = arr(&d["measures"]);
    // 凡例の段（dashboard-panels.js の wantLegend: 書式で消していなければ、高さ 150 から。gh は凡例の 20 を引いた高さ）
    let legend_on = s(fm, "legend") != "none" && h >= 150.;
    let gh = (h - if legend_on { 20. } else { 0. }).max(60.);
    // 詰めた形の余白（pad(ctx, 64, 48) など。ダッシュボードのパネルはいつも詰めた形）
    let (pl, pr, pt, pb) = (48f32, 24f32, 14f32, 40f32);
    let mut out = Bubble {
        empty: String::new(),
        w,
        h: gh,
        pl,
        pr,
        pt,
        pb,
        xticks: Vec::new(),
        yticks: Vec::new(),
        grid: fm["grid"].as_bool() != Some(false),
        refs: Vec::new(),
        dots: Vec::new(),
        names: Vec::new(),
        xname: String::new(),
        yname: String::new(),
        legend: String::new(),
        legend_below: s(fm, "legend") == "bottom",
    };
    // 当たる行が無い（今の画面のパネルは形を描く前に言う: dashboard-panels.js の .dp-empty）
    let rows_dim = arr(&d["dims"]["rows"]);
    let nr = rows_dim.len();
    let paths = leaf_paths(d, nr);
    if paths.is_empty() {
        out.empty = EMPTY_ROWS.into();
        return out;
    }
    if ms.len() < 3 {
        out.empty = "バブルは、値を 3 つ入れると描けます（1 つ目＝横・2 つ目＝縦・3 つ目＝円の大きさ）。".into();
        return out;
    }
    let name_of = |p: &[String]| p.iter().enumerate().map(|(i, k)| label(d, i, k)).collect::<Vec<_>>().join(" / ");
    let mut pts: Vec<Pt> = paths.iter().filter_map(|p| Some((p.clone(), value(d, p, 0)?, value(d, p, 1)?, value(d, p, 2)?))).collect();
    if pts.is_empty() {
        out.empty = "3 つの値がそろう点がありません。".into();
        return out;
    }
    let (iw, ih) = (w - pl - pr, gh - pt - pb);
    let fold = |f: fn(f64, f64) -> f64, init: f64, g: fn(&Pt) -> f64| pts.iter().map(g).fold(init, f);
    let rx = nice_range(fold(f64::min, f64::INFINITY, |p| p.1), fold(f64::max, f64::NEG_INFINITY, |p| p.1));
    let ry = range_fix(fm, nice_range(fold(f64::min, f64::INFINITY, |p| p.2), fold(f64::max, f64::NEG_INFINITY, |p| p.2)));
    let xp = |v: f64| pl + iw * ((v - rx.0) / (rx.1 - rx.0)) as f32;
    let yp = |v: f64| pt + ih * (1. - ((v - ry.0) / (ry.1 - ry.0)) as f32);
    let zmax = Some(fold(f64::max, 0., |p| p.3.abs())).filter(|z| *z != 0.).unwrap_or(1.);
    let rmax = (iw.min(ih) / 9.).clamp(8., 40.);
    let nfm = panel_fmt(fm);
    // 縦の目盛り（axisRange: 3 つ以上で、間が 16px に足りなければ 1 つおき）
    let n = ry.2.len();
    let gap = if n >= 3 { (yp(ry.2[0]) - yp(ry.2[n - 1])).abs() / (n - 1) as f32 } else { f32::INFINITY };
    out.yticks = ry.2.iter().enumerate().filter(|(i, _)| n < 3 || gap >= 16. || i % 2 == 0).map(|(_, t)| (yp(*t), nfm.nf(*t))).collect();
    out.xticks = rx.2.iter().map(|t| (xp(*t), nfm.nf(*t))).collect();
    // 基準線（refLines: 描く所の外の線は描かない）
    out.refs = arr(&fm["refs"])
        .iter()
        .filter_map(|r| {
            let v = r["value"].as_f64()?;
            let y = yp(v);
            (y >= pt - 0.5 && y <= pt + ih + 0.5).then(|| {
                let l = s(r, "label");
                Ref {
                    y,
                    color: hex(&r["color"]).unwrap_or(ALERT),
                    text: format!("{l}{}{}", if l.is_empty() { "" } else { " " }, nfm.nf(v)),
                    tip: super::panel::ref_tip(r),
                }
            })
        })
        .collect();
    // 色: 名前の色（行の段が 1 つ・列の段なし・作業日など @ でも時の段でもなく・全部の行が 8 つまで）か、系列の色の i 番目
    let nc = arr(&d["dims"]["cols"]).len();
    let r0 = rows_dim.first();
    let few = nr == 1 && nc == 0 && r0.is_some_and(|r| !s(r, "column").starts_with('@') && !is_time_dim(r)) && paths.len() <= 8;
    // 色の組を選んだバブル（列の段なし）も、名前ごとに組の色（今の画面の rowColor）
    let pal = super::look::palette_of(fm);
    let named = if few || (pal.is_some() && nc == 0) {
        let mut names: Vec<String> = paths.iter().map(|p| name_of(p)).collect();
        js_sort(&mut names);
        cat_colors_in(&names, pal.as_deref().unwrap_or(&crate::theme::dash::CAT))
    } else {
        Vec::new()
    };
    let series = super::look::series_colors(panel);
    let fmt_v = super::fmt::num;
    pts.sort_by(|a, b| b.3.abs().total_cmp(&a.3.abs()));
    for (i, (p, x, y, z)) in pts.iter().enumerate() {
        let name = name_of(p);
        let fallback = named.iter().find(|(nm, _)| *nm == name).map(|c| c.1).unwrap_or(series[i % series.len()]);
        let color = hex(&fm["colors"][name.as_str()]).unwrap_or(fallback);
        let r = (rmax * ((z.abs() / zmax).sqrt()) as f32).max(2.5);
        let title = format!("{name}: {}, {}・大きさ {}", fmt_v(*x), fmt_v(*y), fmt_v(*z));
        out.dots.push(Dot { x: xp(*x), y: yp(*y), r, color, title, key: p.clone() });
    }
    // 名前（freeLabels: 円の箱とほかの名前に重ならず、図の右・上を出ない物だけ。字の幅は 1 字 11px ＋ 2）
    let lb = Some(s(fm, "labels")).filter(|l| !l.is_empty()).unwrap_or(if labels_on(panel) { "top" } else { "none" });
    if matches!(lb, "top" | "inside" | "both") && pts.len() <= 60 {
        let dots: Vec<_> = out.dots.iter().map(|o| (o.x, o.y, o.r)).collect();
        let names: Vec<String> = pts.iter().map(|(p, ..)| name_of(p)).collect();
        out.names = free_names(&dots, &names, 8, [0., w, 0., f32::MAX], &|t| js_len(t) as f32 * 11. + 2., false);
    }
    out.xname = format!("{} →", series_name(ms, &ms[0]));
    out.yname = format!("{} →", series_name(ms, &ms[1]));
    if legend_on {
        out.legend = format!("円の大きさ＝{}", series_name(ms, &ms[2]));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// 人が書いた事例の表（program/tests/fixtures/bubble_cases.json）。want に書いた欄だけを比べる（位置は 0.01px まで）。
    #[test]
    fn bubble_cases_match_the_table() {
        let t: Value = serde_json::from_str(include_str!("../../../../program/tests/fixtures/bubble_cases.json")).unwrap();
        let near = |a: f32, b: &Value| (a - b.as_f64().unwrap() as f32).abs() < 0.01;
        let color = |c: u32| format!("#{c:06x}");
        let mut bad = Vec::new();
        for c in arr(&t["cases"]) {
            let name = s(c, "name");
            let b = bubble(&c["panel"], &c["answer"], c["w"].as_f64().unwrap() as f32, c["h"].as_f64().unwrap() as f32);
            let w = &c["want"];
            let mut check = |ok: bool, what: &str| {
                if !ok {
                    bad.push(format!("{name}: {what}"));
                }
            };
            for k in ["empty", "xname", "yname", "legend"] {
                if let Some(x) = w[k].as_str() {
                    let got = match k {
                        "empty" => &b.empty,
                        "xname" => &b.xname,
                        "yname" => &b.yname,
                        _ => &b.legend,
                    };
                    check(got == x, &format!("{k}: {got:?} / {x:?}"));
                }
            }
            if let Some(h) = w.get("h") {
                check(near(b.h, h), &format!("h: {} / {h}", b.h));
            }
            for (k, got) in [("xticks", &b.xticks), ("yticks", &b.yticks)] {
                if let Some(x) = w.get(k) {
                    let ok = got.len() == arr(x).len()
                        && got.iter().zip(arr(x)).all(|(g, e)| near(g.0, &e[0]) && e[1].as_str() == Some(g.1.as_str()));
                    check(ok, &format!("{k}: {got:?} / {x}"));
                }
            }
            if let Some(x) = w.get("refs") {
                let ok = b.refs.len() == arr(x).len()
                    && b.refs
                        .iter()
                        .zip(arr(x))
                        .all(|(g, e)| near(g.y, &e["y"]) && color(g.color) == s(e, "color") && g.text == s(e, "text"));
                check(ok, &format!("refs: {:?} / {x}", b.refs));
            }
            if let Some(x) = w.get("dots") {
                let ok = b.dots.len() == arr(x).len()
                    && b.dots.iter().zip(arr(x)).all(|(g, e)| {
                        let named = cat_colors_in(&[g.key.join(" / ")], &crate::theme::dash::CAT)[0].1;
                        json!(g.key) == e["key"]
                            && near(g.x, &e["x"])
                            && near(g.y, &e["y"])
                            && near(g.r, &e["r"])
                            && e["color"].as_str().is_none_or(|c| c == color(g.color))
                            && e["title"].as_str().is_none_or(|t| t == g.title)
                            && (e["named"].as_bool() != Some(true) || g.color == named)
                    });
                check(ok, &format!("dots: {:?} / {x}", b.dots));
            }
            if let Some(x) = w.get("names") {
                let ok = b.names.len() == arr(x).len()
                    && b.names.iter().zip(arr(x)).all(|(g, e)| near(g.x, &e["x"]) && near(g.y, &e["y"]) && g.text == s(e, "text"));
                check(ok, &format!("names: {:?} / {x}", b.names));
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    #[test]
    fn nice_range_matches_the_web() {
        // lotlist-pivot-charts.js の niceRange を Node で流した答え（関数の字をそのまま取り出して流した。浮動小数の端の字まで）
        let cases: [(f64, f64, f64, f64, &[f64]); 7] = [
            (10., 30., 10., 30., &[10., 15., 20., 25., 30.]),
            (0.034, 24.07, 0., 30., &[0., 10., 20., 30.]),
            (-3., 7., -5., 7.5, &[-5., -2.5, 0., 2.5, 5., 7.5]),
            (0., 0., -1., 1., &[-1., -0.5, 0., 0.5, 1.]),
            (50., 50., 45., 55., &[45., 47.5, 50., 52.5, 55.]),
            (0.1, 0.7, 0., 0.8, &[0., 0.2, 0.4, 0.6000000000000001, 0.8]),
            (1234., 98765., 0., 100000., &[0., 25000., 50000., 75000., 100000.]),
        ];
        for (a, b, lo, hi, ticks) in cases {
            assert_eq!(nice_range(a, b), (lo, hi, ticks.to_vec()), "{a}〜{b}");
        }
    }

    /// 点の名は、字の真ん中も自分の点にいちばん近い所にだけ置く（隣の点の真下に来ると、その点の名に見えた）。
    #[test]
    fn a_name_is_not_under_another_dot() {
        let dots = [(50., 50., 3.4), (80., 34., 3.4), (50., 28., 3.4), (24., 46., 3.4), (50., 74., 3.4), (24., 66., 3.4)];
        let names: Vec<String> = (0..6).map(|i| format!("9/2{i}")).collect();
        let put = free_names(&dots, &names, 10, [0., 200., 0., 200.], &|_| 40., true);
        assert!(!put.is_empty());
        for x in &put {
            let i = names.iter().position(|n| *n == x.text).unwrap();
            let far = |q: &(f32, f32, f32)| (x.x + 20. - q.0).hypot(x.y - 5. - q.1);
            assert!(dots.iter().enumerate().all(|(k, q)| k == i || far(q) > far(&dots[i])), "{} {put:?}", x.text);
        }
    }
}

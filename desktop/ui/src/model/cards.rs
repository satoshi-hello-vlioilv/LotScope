//! 一覧のカード（段 G3-5a）: 開いている窓の置き場・並べ方と、カードに出す項目の見せる値。
//!
//! 今の画面の lotlist-card.js と同じ決まり。設計（どの項目をどこに）は cardform が決める。

use super::cardform::{self, Body, Date, Folds, Item, Kind};
use super::colpanel::Rect;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::BTreeSet;

/// 開ける枚数・ずらして重ねる幅・いちばん小さい大きさ
pub const MAX: usize = 8;
const CASCADE: f32 = 44.;
/// 組み合わせた項目の式が読めないときに出す字
pub const UNREAD: &str = "（式を読めません）";
pub const LEAST: (f32, f32) = (300., 220.);
/// 並べ方（名前・絵の札の説明）
pub const LAYS: [(&str, &str, &str); 5] = [
    ("row", "横に並べる", "左から右へ 1 列に並べます（比べるとき）"),
    ("col", "縦に積む", "上から下へ積みます"),
    ("grid", "格子", "縦横に敷き詰めます（枚数が多いとき）"),
    ("right", "右半分に", "画面の右半分に並べ、左の一覧を見えたままにします"),
    ("stack", "重ねる", "少しずつずらして重ねます（見出しが全部見える）"),
];

/// 覚えた置き場（画面に収める）。無ければ area いっぱい。
pub fn first(kept: &Value, area: Rect, screen: (f32, f32), top: f32) -> Rect {
    let n = |k: &str| kept[k].as_f64().map(|v| v as f32);
    let (Some(x), Some(y), Some(w), Some(h)) = (n("x"), n("y"), n("w"), n("h")) else { return area };
    let (w, h) = (w.min(screen.0 - 8.).max(LEAST.0), h.min(screen.1 - top - 8.).max(LEAST.1));
    (x.min(screen.0 - w).max(0.), y.min(screen.1 - h).max(top), w, h)
}

/// 前のカード r から少し右下へずらす。はみ出す分は縮めて、前のカードの見出しをいつも残す（縮めきれないときは左・上へ戻す）。
pub fn beside((x, y, w, h): Rect, screen: (f32, f32), top: f32) -> Rect {
    let step = |at: f32, size: f32, end: f32, least: f32, from: f32| {
        let left = size.min(end - 8. - at - CASCADE);
        if left >= least {
            (at + CASCADE, left)
        } else {
            ((at - CASCADE).max(from), size)
        }
    };
    let ((x, w), (y, h)) = (step(x, w, screen.0, LEAST.0, 8.), step(y, h, screen.1, LEAST.1, top));
    (x, y, w, h)
}

/// 開いている n 枚を、area の中に kind で並べる。小さくなりすぎる並べ方は格子に替える。
pub fn tile(kind: &str, n: usize, area: Rect) -> Vec<Rect> {
    const GAP: f32 = 8.;
    let (mut x, y, mut w, h) = area;
    if kind == "right" {
        x += (w + GAP) / 2.;
        w = (w - GAP) / 2.;
    }
    if kind == "stack" {
        // 重なりの段ごとに、下のカードの見出しが 1 段まるごと見える幅
        let (cw, ch, step) = ((w * 0.55).round(), (h * 0.8).round(), 44.0_f32);
        let step = step.min((h - ch) / (n.max(2) - 1) as f32);
        return (0..n).map(|k| (x + w - cw - (n - 1 - k) as f32 * step, y + k as f32 * step, cw, ch)).collect();
    }
    let square = (n as f32).sqrt().ceil() as usize;
    let mut cols = match kind {
        "row" => n,
        "col" => 1,
        "right" => 1 + usize::from(n > 3),
        _ => square,
    };
    let one = |cols: usize| {
        let rows = n.div_ceil(cols);
        ((w - GAP * (cols - 1) as f32) / cols as f32, (h - GAP * (rows - 1) as f32) / rows as f32)
    };
    if one(cols).0 < LEAST.0 || one(cols).1 < LEAST.1 {
        cols = square;
    }
    let (cw, ch) = one(cols);
    (0..n).map(|k| (x + (k % cols) as f32 * (cw + GAP), y + (k / cols) as f32 * (ch + GAP), cw, ch)).collect()
}

/// 開いた・畳んだ見出しの覚え（デザインごと）を書き替えた全体。
pub fn fold(all: &Value, key: &str, body: &Body, id: &str) -> Value {
    let mut all = if all.is_object() { all.clone() } else { json!({}) };
    let shut = body.shut(&all[key]).contains(id);
    if !all[key].is_object() {
        all[key] = json!({});
    }
    all[key][id] = json!(!shut);
    all
}

/// 描く項目 1 つ（位置は方眼の升。y は畳んだ分を詰めた後）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Cell {
    #[serde(rename = "kind", serialize_with = "kind_of")]
    pub it: Item,
    #[serde(skip)]
    pub y: usize,
    pub label: String,
    pub text: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub dates: Vec<Date>,
    /// ほかのカードと値が違う
    pub diff: bool,
    /// 畳める見出し: 開いているか・畳んで隠した数
    #[serde(skip_serializing_if = "Option::is_none")]
    pub open: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub held: Option<usize>,
}

/// 段ごとの上の位置（終わりに全体の高さ）。見出しだけの段は、見出しの字の高さに縮める（空きを作らない）。
pub fn tops(cells: &[Cell], rows: usize, row: f32, gap: f32) -> Vec<f32> {
    let high = |y: usize| {
        let mut on = cells.iter().filter(|c| (c.y..c.y + c.it.h.max(1)).contains(&y)).peekable();
        let head = on.peek().is_some() && on.all(|c| c.it.kind == Kind::Section && c.it.h < 2);
        let least = if y == 0 { 24. } else { 31. };
        if head {
            row.min(least)
        } else {
            row
        }
    };
    let mut at = vec![0.];
    for y in 0..rows {
        at.push(at[y] + high(y) + gap);
    }
    at
}

fn kind_of<S: serde::Serializer>(it: &Item, s: S) -> Result<S::Ok, S::Error> {
    it.kind.serialize(s)
}

/// 1 行ぶんの値の引き方。
pub struct Seen<'a> {
    pub text: &'a dyn Fn(&str) -> String,
    pub label: &'a dyn Fn(&str) -> String,
    pub calc: &'a dyn Fn(&str) -> Result<String, String>,
    pub diff: &'a BTreeSet<String>,
    /// 空欄の項目を隠す
    pub hide: bool,
}

/// 項目の名前（付けた名前 → 列の見出し）。
pub fn label(it: &Item, of: &dyn Fn(&str) -> String) -> String {
    match it.kind {
        _ if !it.label.is_empty() => it.label.clone(),
        Kind::Field => of(&it.col),
        Kind::Combo => "組み合わせ".into(),
        Kind::Dates => "日付".into(),
        Kind::Text | Kind::Section => String::new(),
    }
}

/// いまのタブに出す項目と、使う段の数。
pub fn cells(body: &Body, tab: &str, shut: &BTreeSet<String>, see: &Seen) -> (Vec<Cell>, usize) {
    let list = body.in_tab(tab);
    let folds = Folds::new(&list, shut);
    let one = |it: &&Item| {
        let own = || it.cols.iter().map(|c| ((see.label)(c), (see.text)(c))).collect();
        let dates = if it.kind == Kind::Dates { cardform::dates(own()) } else { Vec::new() };
        let text = match it.kind {
            Kind::Field => (see.text)(&it.col),
            Kind::Dates => dates.iter().map(|d| d.text.as_str()).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" "),
            Kind::Combo => (see.calc)(&it.expr).unwrap_or_else(|_| UNREAD.into()),
            Kind::Text | Kind::Section => it.text.clone(),
        };
        let label = label(it, see.label);
        let plain = matches!(it.kind, Kind::Section | Kind::Text);
        let fold = it.kind == Kind::Section && it.fold;
        (plain || !see.hide || !text.trim().is_empty()).then(|| Cell {
            y: folds.y(it.y),
            label,
            text,
            dates,
            diff: it.kind == Kind::Field && see.diff.contains(&it.col),
            open: fold.then(|| !shut.contains(&it.id)),
            held: folds.count.get(&it.id).copied(),
            it: (*it).clone(),
        })
    };
    let seen: Vec<&&Item> = list.iter().filter(|it| !folds.hides(it)).collect();
    let mut out: Vec<Cell> = seen.iter().copied().filter_map(one).collect();
    if see.hide {
        let gone: Vec<&Item> = seen.iter().map(|it| **it).filter(|it| !out.iter().any(|c| c.it.id == it.id)).collect();
        widen(&mut out, &gone, body.cols, &folds);
        // 空欄を隠して空いた段は詰める
        let used: BTreeSet<usize> = out.iter().flat_map(|c| c.y..c.y + c.it.h.max(1)).collect();
        out.iter_mut().for_each(|c| c.y = used.range(..c.y).count());
    }
    let rows = out.iter().map(|c| c.y + c.it.h.max(1)).max().unwrap_or(0);
    (out, rows)
}

/// 空欄を隠して空いた横の穴を、同じ段の隣の項目が広がって埋める（右へ、次に左へ）。
fn widen(out: &mut [Cell], gone: &[&Item], cols: usize, folds: &Folds) {
    let high = |it: &Item| it.h.max(1);
    let hole = |x: usize, y: usize| gone.iter().any(|g| (g.x..g.x + g.w).contains(&x) && (0..high(g)).any(|r| folds.y(g.y + r) == y));
    for k in 0..out.len() {
        if out[k].it.kind == Kind::Section {
            continue;
        }
        let free = |out: &[Cell], x: usize| {
            let (y, h) = (out[k].y, high(&out[k].it));
            let held = |y: usize| out.iter().any(|c| (c.it.x..c.it.x + c.it.w).contains(&x) && (c.y..c.y + high(&c.it)).contains(&y));
            (y..y + h).all(|y| hole(x, y) && !held(y))
        };
        while out[k].it.x + out[k].it.w < cols && free(out, out[k].it.x + out[k].it.w) {
            out[k].it.w += 1;
        }
        while out[k].it.x > 0 && free(out, out[k].it.x - 1) {
            (out[k].it.x, out[k].it.w) = (out[k].it.x - 1, out[k].it.w + 1);
        }
    }
}

/// 日時の短い字（2025-01-13T08:15:00 → 2025-01-13 08:15。00 でない秒は残す）。日時でなければ None。
pub fn brief(text: &str) -> Option<String> {
    let (day, time) = text.trim().split_once('T')?;
    let num = |s: &str, by: char, n: usize| s.split(by).count() == n && s.chars().all(|c| c.is_ascii_digit() || c == by);
    (num(day, '-', 3) && num(time, ':', 3)).then(|| format!("{day} {}", time.strip_suffix(":00").unwrap_or(time)))
}

/// 折り返した行の高さ（字の大きさに掛ける）
pub const LINE: f32 = 1.15;

/// 値の字の大きさと、折り返すか。幅 room・高さ high に入るまで（11 より小さくしない）縮め、入らなければ折り返す。
/// 1 段の高さで折り返しも入らないときは、いちばん小さい字の 1 行（はみ出す分は「…」）。
/// tall は、縮める前に折り返してよい項目（2 段以上の高さ）。
pub fn fit(base: f32, room: f32, high: f32, tall: bool, wide: &dyn Fn(f32) -> f32) -> (f32, bool) {
    let sizes = || {
        [1., 0.92, 0.84, 0.77, 0.7, 0.62, 0.55]
            .map(|k| (base * k * 10.).round() / 10.)
            .into_iter()
            .filter(move |s| *s >= 11.0_f32.min(base))
    };
    let lines = |s: f32| (wide(s) * 1.05 / room.max(1.)).ceil();
    let wraps = |s: &f32| lines(*s) * s * LINE <= high;
    let least = sizes().fold(base, f32::min);
    match sizes().find(|s| wide(*s) <= room) {
        Some(s) if !tall || s == base => (s, false),
        _ => sizes().find(wraps).map_or((least, tall), |s| (s, true)),
    }
}

/// カードが 2 枚になって棚が出る: 棚と見出しに掛かるカードを、一覧の 1 行目（top）まで下げる。
pub fn below((x, y, w, h): Rect, top: f32) -> Rect {
    let y2 = y.max(top);
    (x, y2, w, (h - (y2 - y)).max(LEAST.1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cards_stay_on_the_screen() {
        let (big, small) = ((1728., 1152.), (1280., 720.));
        let area = (220., 160., 1492., 980.);
        assert_eq!(first(&Value::Null, area, big, 52.), area);
        assert_eq!(first(&json!({"x": 900, "y": 300, "w": 1000, "h": 900}), area, small, 52.), (280., 60., 1000., 660.));
        assert_eq!(beside((100., 100., 400., 300.), big, 52.), (144., 144., 400., 300.));
        assert_eq!(beside(area, big, 52.), (264., 204., 1456., 940.), "前のカードの見出しが残る");
        assert_eq!(beside((980., 480., 300., 236.), small, 52.), (936., 436., 300., 236.), "縮めきれないときは左上へ");
        assert_eq!(below((200., 100., 400., 300.), 138.), (200., 138., 400., 262.));
    }

    #[test]
    fn tiles_fill_the_area_without_getting_too_small() {
        let area = (12., 160., 1208., 540.);
        assert_eq!(tile("row", 2, area), [(12., 160., 600., 540.), (620., 160., 600., 540.)]);
        assert_eq!(tile("row", 5, area), tile("grid", 5, area), "5 枚を横に並べると細すぎる");
        assert_eq!(tile("right", 2, area)[1], (620., 434., 600., 266.));
        let s = tile("stack", 3, area);
        assert!(s.iter().all(|r| r.0 >= 12. && r.1 + r.3 <= 700.) && s[1].1 - s[0].1 == 44.);
        assert!(tile("stack", 8, area).iter().all(|r| r.1 + r.3 <= 700.5));
    }

    fn body() -> Body {
        let cols: Vec<String> = ["不良名", "設備", "重量", "幅", "長さ", "数量", "検査日", "項目01"].map(String::from).into();
        cardform::builtins(&cols, &[]).into_iter().find(|d| d.id == "b:fold").unwrap().body
    }

    #[test]
    fn empty_items_leave_no_hole_and_folds_are_kept() {
        let b = body();
        let text = |c: &str| if ["重量", "幅", "長さ"].contains(&c) { String::new() } else { format!("{c}の値") };
        let label = |c: &str| format!("「{c}」");
        let diff = BTreeSet::from(["設備".to_string()]);
        let see = |hide| Seen { text: &text, label: &label, calc: &|_| Ok(String::new()), diff: &diff, hide };
        let mine = fold(&Value::Null, "k", &b, &b.items[0].id);
        let shut = b.shut(&mine["k"]);
        let (all, rows) = cells(&b, "", &shut, &see(false));
        assert_eq!((all[0].open, all[0].held, all[1].text.as_str(), all[1].y), (Some(false), Some(2), "製造条件", 1));
        let (some, less) = cells(&b, "", &BTreeSet::new(), &see(true));
        // 空欄だけの 1 段が無くなり、下の数量が上がる
        assert_eq!(some.iter().map(|c| (c.it.col.as_str(), c.y)).filter(|c| c.0 == "数量").collect::<Vec<_>>(), [("数量", 3)]);
        // 見出しだけの段は低く、項目の段はそのまま
        assert_eq!(
            tops(&all, rows, 48., 8.)[..3],
            [0., 32., 32. + if all.iter().any(|c| c.y == 1 && c.it.kind != Kind::Section) { 56. } else { 39. }]
        );
        assert!(some.iter().any(|c| c.diff && c.label == "「設備」") && rows > 0 && less > 0);
        assert!(b.shut(&fold(&mine, "k", &b, &b.items[0].id)["k"]).iter().all(|id| *id != b.items[0].id));
    }

    #[test]
    fn neighbours_grow_into_the_hidden_places() {
        let one = |col: &str, x, y| Item { id: col.into(), col: col.into(), x, y, w: 4, h: 1, ..Item::default() };
        let b = Body { items: vec![one("a", 0, 0), one("b", 4, 0), one("c", 8, 0), one("d", 0, 1), one("e", 4, 1)], ..Body::default() };
        let spots = |empty: &[&str]| {
            let text = |c: &str| if empty.contains(&c) { String::new() } else { c.to_string() };
            let calc = |_: &str| Ok(String::new());
            let see = Seen { text: &text, label: &|c| c.into(), calc: &calc, diff: &BTreeSet::new(), hide: true };
            let (out, _) = cells(&b, "", &BTreeSet::new(), &see);
            out.iter().map(|c| (c.it.col.clone(), c.it.x, c.it.w)).filter(|c| c.0 != "d" && c.0 != "e").collect::<Vec<_>>()
        };
        assert_eq!(spots(&["b"]), [("a".to_string(), 0, 8), ("c".to_string(), 8, 4)]);
        assert_eq!(spots(&["a", "c"]), [("b".to_string(), 0, 12)]);
        assert_eq!(spots(&["e"]).len(), 3, "もとから空いている所へは広げない");
    }

    #[test]
    fn long_values_shrink_then_wrap() {
        let wide = |n: f32| move |s: f32| n * s;
        assert_eq!(brief("2025-01-13T08:15:00").as_deref(), Some("2025-01-13 08:15"));
        assert_eq!(brief("2025-01-13T08:15:30").as_deref(), Some("2025-01-13 08:15:30"));
        assert!(brief("TLV").is_none() && brief("2025-01-13").is_none());
        assert_eq!(fit(16., 160., 20., false, &wide(10.)), (16., false));
        assert_eq!(fit(16., 160., 20., false, &wide(11.)), (13.4, false));
        assert_eq!(fit(16., 160., 40., false, &wide(20.)), (14.7, true));
        assert_eq!(fit(16., 160., 80., true, &wide(12.)), (16., true), "高い項目は縮めずに折り返す");
        assert_eq!(fit(16., 60., 26., false, &wide(15.)), (11.2, false), "1 段で入らなければ、折り返して切らずに「…」");
        assert_eq!(fit(13.5, 50., 20., false, &wide(9.)).0, 11.3, "11 より小さくしない");
    }
}

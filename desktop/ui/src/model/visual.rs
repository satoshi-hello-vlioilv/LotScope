//! 形の登録（今の画面の lotlist-pivot-charts.js の GROUPS・DEFS と、dashboard-editor.js の EXTRA・OPS_VIS）と、
//! 組む所の ③ 形の見せる値（visualsHtml: いまの形・向く形 4 つまで・すべての形の目的ごとの並び）。
//!
//! 絵（icon）は今の画面と同じ 20×20 の SVG の道の字（線の太さ・端の丸めは描く側: widgets::path_icon）。
//! fit は「いまの組み方に向くか」（今の画面の fit が "" を返す時）。組み方の形（Fit）は今の画面の fitInfo と同じ鍵。

use serde::Serialize;

/// いまの組み方（fitInfo: 行・列の段の数・値の数・数のカラムの値の数・足し上げる値の数・1 つ目の値が足し上げるか・
/// 行の 1 段目が時か・年月か・作業実績か・数の区間か）。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fit {
    pub rows: usize,
    pub cols: usize,
    pub meas: usize,
    pub num_meas: usize,
    pub add_meas: usize,
    pub additive: bool,
    pub time: bool,
    pub month: bool,
    pub work: bool,
    pub bin: bool,
}

/// 形の 1 つ（鍵・名前・目的のまとまり・絵・向くか〈None は今の画面の fit が無い形: 表は行があるとき・ほかは行が無いとき〉）。
pub struct Def {
    pub k: &'static str,
    pub n: &'static str,
    pub g: &'static str,
    pub icon: &'static str,
    fit: Option<fn(&Fit) -> bool>,
}

const fn d(k: &'static str, n: &'static str, g: &'static str, icon: &'static str, fit: fn(&Fit) -> bool) -> Def {
    Def { k, n, g, icon, fit: Some(fit) }
}

const fn x(k: &'static str, n: &'static str, icon: &'static str) -> Def {
    Def { k, n, g: "", icon, fit: None }
}

/// 種類の段（行があり、時でも区間でもない）
fn kind_rows(f: &Fit) -> bool {
    f.rows > 0 && !f.time && !f.bin
}

/// 内訳を積む形（行があり、列の段か足し上げる値が 2 つ以上で、値が足し上げる）
fn stacks(f: &Fit) -> bool {
    f.rows > 0 && (f.cols > 0 || f.add_meas > 1) && f.additive
}

/// 割合の形（種類の段・列なし・足し上げる値）
fn shares(f: &Fit) -> bool {
    kind_rows(f) && f.additive && f.cols == 0
}

/// 分布を比べる形（種類の段で、値に数のカラム）
fn spreads(f: &Fit) -> bool {
    f.num_meas > 0 && kind_rows(f)
}

/// 目的のまとまり（GROUPS）。
pub const GROUPS: [(&str, &str); 6] = [
    ("trend", "推移を見る"),
    ("compare", "比べる・順位"),
    ("part", "内訳を見る"),
    ("dist", "ばらつきを見る"),
    ("rel", "関係を見る"),
    ("table", "表"),
];

/// グラフの形（DEFS。並びは今の画面と同じ）。
pub const DEFS: [Def; 30] = [
    d("time", "時系列", "trend", "M3 17h14M5 15v-4M8 15V8M11 15v-3M14 15V6M4 9l4-3 3 4 5-6", |f| f.time),
    d("longterm", "長期推移", "trend", "M3 17h14M4 15v-5M7 15v-5M9.5 3v14M12 15V8M14.5 15v-6M17 15V7M3 9h14", |f| {
        f.time && f.month && f.additive
    }),
    d("capacity", "設備の実力", "trend", "M3 17h14M5 15V9M8 15V8M10.5 3v14M13 15V7M16 15V6M3 6h14", |f| f.time && f.month && f.work),
    d("line", "折れ線", "trend", "M3 15l4-5 3 3 4-6 3 3", |f| f.time),
    d("area", "面", "trend", "M3 17h14M3 15l4-6 3 3 4-5 3 3v5H3z", |f| f.time),
    d("control", "管理図", "trend", "M3 5h14M3 15h14M3 10h14M4 11l3-3 3 4 3-5 3 3", |f| f.time && !f.additive),
    d("xbar", "X̄-R管理図", "trend", "M3 3h14M3 9h14M4 7l3-2 3 3 3-3 3 2M3 12h14M3 17h14M4 15l3-1 3 1 3-2 3 1", |f| {
        f.rows > 0 && f.num_meas > 0
    }),
    d("swimlane", "スイムレーン", "trend", "M2 3h16M2 8h16M2 13h16M2 18h16M4 5h3v2H4zM9 10h4v2H9zM6 15h3v2H6zM14 5h3v2h-3z", |f| {
        f.rows >= 2 || (f.rows > 0 && f.cols > 0)
    }),
    d("combo", "組み合わせ", "compare", "M3 17h14M5 15v-5M9 15V8M13 15v-6M3 9l4-3 4 2 6-4", |f| {
        f.rows > 0 && (f.meas > 1 || f.cols > 0)
    }),
    d("column", "縦棒", "compare", "M3 17h14M5 15V9M9 15V5M13 15v-4M16 15V8", kind_rows),
    d("bar", "横棒", "compare", "M3 3v14M3 5h10M3 9h14M3 13h6", kind_rows),
    d("lollipop", "ロリポップ", "compare", "M3 17h14M5 15V9M9 15V5M13 15v-4M16 15V8M5 8.5h.1M9 4.5h.1M13 10.5h.1M16 7.5h.1", kind_rows),
    d("pareto", "パレート図", "compare", "M3 17h14M4 15V5M7 15V8M10 15v-4M13 15v-2M4 6c4-3 9-3 12-3", |f| kind_rows(f) && f.additive),
    d("waterfall", "ウォーターフォール", "part", "M3 17h14M4 15V9M7 9V6M10 6v4M13 10V8M16 15V8", |f| f.rows > 0 && !f.bin),
    d("stack", "積み上げ", "part", "M3 17h14M5 15v-4M5 11V7M10 15V9M10 9V4M15 15v-3M15 12V9", stacks),
    d("stack100", "100%積み上げ", "part", "M3 3h14M3 17h14M5 17V3M10 17V3M15 17V3M5 10h5M10 7h5M15 12h0", stacks),
    d("hstack", "積み上げ横棒", "part", "M3 3v14M3 5h5M8 5h4M3 10h8M11 10h5M3 15h3M6 15h4", stacks),
    d("hstack100", "100%積み上げ横棒", "part", "M3 3v14M17 3v14M3 5h6M9 5h8M3 10h10M13 10h4M3 15h4M7 15h10", stacks),
    d("stackarea", "積み上げ面", "part", "M3 17h14M3 15l4-3 4 1 6-4v8H3zM3 11l4-4 4 2 6-5", |f| f.time && f.cols > 0 && f.additive),
    d("donut", "ドーナツ", "part", "M10 3a7 7 0 1 0 7 7h-4a3 3 0 1 1-3-3zM12 3.3a7 7 0 0 1 4.7 4.7h-4.2", shares),
    d(
        "sankey",
        "サンキー図",
        "part",
        "M3 4h2v5H3zM3 12h2v4H3zM15 3h2v7h-2zM15 13h2v3h-2zM5 6c5 0 5-2 10-2M5 7.5c5 0 5 4 10 4M5 14c5 0 5 1 10 1.5",
        |f| (f.rows >= 2 || (f.rows > 0 && f.cols > 0)) && f.additive,
    ),
    d("treemap", "ツリーマップ", "part", "M3 3h14v14H3zM11 3v14M3 11h8M11 8h6M14 8v9", shares),
    d("hist", "ヒストグラム", "dist", "M3 17h14M4 15v-3M7 15V8M10 15V4M13 15V9M16 15v-4", |f| f.bin),
    d("box", "箱ひげ図", "dist", "M6 3v3M6 14v3M4 6h4v8H4zM4 10h4M14 5v2M14 13v3M12 7h4v6h-4zM12 9h4", spreads),
    d(
        "violin",
        "バイオリン",
        "dist",
        "M6 3c-2 3 2 4 0 7s-2 4 0 7c2-3-2-4 0-7s2-4 0-7zM14 3c-2 4 2 5 0 7s-2 4 0 7c2-3-2-4 0-7s2-3 0-7z",
        spreads,
    ),
    d(
        "heat",
        "ヒートマップ",
        "rel",
        "M3 3h4v4H3zM8 3h4v4H8zM13 3h4v4h-4zM3 8h4v4H3zM8 8h4v4H8zM13 8h4v4h-4zM3 13h4v4H3zM8 13h4v4H8zM13 13h4v4h-4z",
        |f| f.rows > 0 && f.cols > 0,
    ),
    d("scatter", "散布図", "rel", "M3 3v14h14M6 13h.1M8 10h.1M10 11h.1M12 7h.1M14 6h.1M9 14h.1", |f| f.num_meas >= 2),
    d("bubble", "バブル", "rel", "M3 3v14h14M7 12h.1M7 12a2 2 0 1 0 0 .1M12 8a3 3 0 1 0 0 .1M14 13a1.5 1.5 0 1 0 0 .1", |f| {
        f.num_meas >= 3 || f.meas >= 3
    }),
    d("diag45", "45度線管理図", "rel", "M3 3v14h14M4 16L16 4M4 12L12 4M8 16l8-8M8 11h.1M11 9h.1M13 6h.1", |f| f.num_meas >= 2),
    d("none", "表だけ", "table", "M3 4h14v12H3zM3 8h14M3 12h14M8 4v12", |_| true),
];

/// 数と表の形（EXTRA: 数字・表・合わせた表・スライサー）。
pub const EXTRA: [Def; 4] = [
    x("kpi", "数字", "M4 15V5l-2 2M8 6a2 2 0 1 1 4 0c0 2-4 4-4 9h4M14 5h4l-3 4a3 3 0 1 1-2 5"),
    Def { k: "none", n: "表", g: "", icon: "M3 4h14v12H3zM3 8h14M3 12h14M8 4v12", fit: None },
    x("board", "合わせた表", "M3 4h14v12H3zM3 8h14M7 4v12M12 4v12"),
    x("slicer", "スライサー", "M3 4h14M3 9h14M3 14h9M6 2v4M13 7v4M9 12v4"),
];

/// 稼働を見る形（OPS_VIS）。
pub const OPS: [Def; 3] = [
    x("gantt", "稼働（ガント）", "M3 5h7M6 9h9M3 13h5M10 13h6M3 17h14"),
    x("abc", "ABC 分析", "M3 17h14M4 15V4M8 15V8M12 15v-4M16 15v-2M4 5c3-1 8 0 12 6"),
    x("lotgantt", "ロットの流れ", "M3 5h4M9 5h3M5 10h5M12 10h3M7 15h3M13 15h4M7 5v5M12 10v5"),
];

impl Def {
    /// いまの組み方に向くか（今の画面の `x.fit ? !x.fit(f) : x.k === "none" ? f.rows : !f.rows`）。
    pub fn fits(&self, f: &Fit) -> bool {
        match self.fit {
            Some(g) => g(f),
            None if self.k == "none" => f.rows > 0,
            None => f.rows == 0,
        }
    }
}

/// 形の名前（DEFS の n。知らない形は鍵のまま）。
pub fn name(k: &str) -> &str {
    DEFS.iter().find(|x| x.k == k).map_or(k, |x| x.n)
}

/// 形の絵（組む所の札・ほかの所の形の印。数と表・稼働の形も）。
/// 値を 1 つしか描けない形か（DEFS の one）。
pub fn one(k: &str) -> bool {
    matches!(
        k,
        "longterm"
            | "control"
            | "swimlane"
            | "column"
            | "bar"
            | "lollipop"
            | "pareto"
            | "waterfall"
            | "stack"
            | "stack100"
            | "hstack"
            | "hstack100"
            | "stackarea"
            | "donut"
            | "sankey"
            | "treemap"
            | "heat"
    )
}

pub fn icon(k: &str) -> &'static str {
    EXTRA.iter().chain(&OPS).chain(&DEFS).find(|x| x.k == k).map_or("", |x| x.icon)
}

/// 形の札（鍵・名前・選んでいるか）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Form {
    pub k: String,
    pub n: String,
    pub on: bool,
}

/// ③ 形（いまの形・向く形・すべての形の数・開いているか・目的ごとの並び〈開いているときだけ〉）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Vis {
    pub cur: Option<Form>,
    pub fit: Vec<Form>,
    pub all: usize,
    pub open: bool,
    pub grid: Vec<(String, Vec<Form>)>,
    /// いまの形の一言（合わせた表だけ。向く形の代わりに出す）
    pub hint: &'static str,
}

/// 見せる値（visual はいまの形・ops は稼働の形か・open は「すべての形」を開いているか）。
pub fn vis(visual: &str, f: &Fit, ops: bool, open: bool) -> Vis {
    // 設備の実力は長期推移の「見るもの」の 1 つ（形の札は長期推移 1 枚）
    let is_on = |x: &Def| visual == x.k || (x.k == "longterm" && visual == "capacity");
    let form = |x: &Def| Form { k: x.k.into(), n: x.n.into(), on: is_on(x) };
    let defs = || DEFS.iter().filter(|x| x.k != "capacity");
    let all: Vec<&Def> = EXTRA.iter().chain(&OPS).chain(defs().filter(|x| x.k != "none")).collect();
    let cur = all.iter().find(|x| is_on(x)).map(|x| form(x));
    // 今の画面の isOps(x) は形の登録に visual が無いので常に偽（稼働の形も「行が無いとき向く」で並ぶ）
    let board = visual == "board";
    let fit = if board {
        Vec::new()
    } else if ops {
        OPS.iter().filter(|x| x.k != visual).map(form).collect()
    } else {
        all.iter().filter(|x| !is_on(x) && x.k != "board" && x.k != "slicer" && x.fits(f)).take(4).map(|x| form(x)).collect()
    };
    let grid = if open {
        let mut g = vec![("数と表".to_string(), EXTRA.iter().map(form).collect()), ("稼働".to_string(), OPS.iter().map(form).collect())];
        g.extend(
            GROUPS.iter().filter(|(k, _)| *k != "table").map(|(k, n)| (n.to_string(), defs().filter(|x| x.g == *k).map(form).collect())),
        );
        g
    } else {
        Vec::new()
    };
    Vis { cur, fit, all: all.len(), open, grid, hint: if board { "行をそろえて、データの数を横に並べる" } else { "" } }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 今の画面の数（すべての形 35・目的の並び 7 段）と、向く形の選び（組み方ごとに今の画面の fit を手で当てた答え）。
    #[test]
    fn 向く形とすべての形() {
        let none = vis("kpi", &Fit::default(), false, true);
        assert_eq!(none.all, 35);
        assert_eq!(none.cur.as_ref().map(|c| c.n.as_str()), Some("数字"));
        // 行が無い: 向く形は fit の無い稼働の形だけ（今の画面と同じ。表だけは「すべての形」に入らない）
        let names = |v: &Vis| v.fit.iter().map(|c| c.n.clone()).collect::<Vec<_>>();
        assert_eq!(names(&none), ["稼働（ガント）", "ABC 分析", "ロットの流れ"]);
        assert_eq!(none.grid.len(), 7);
        assert_eq!(none.grid[0].1.iter().map(|c| c.n.as_str()).collect::<Vec<_>>(), ["数字", "表", "合わせた表", "スライサー"]);
        assert!(none.grid.iter().all(|(_, xs)| xs.iter().all(|c| c.k != "capacity")));
        // 種類の段・値 3 つ（数のカラム 3 つ）: 表・X̄-R管理図・組み合わせ・縦棒（4 つまで）
        let f = Fit { rows: 1, meas: 3, num_meas: 3, ..Default::default() };
        let v = vis("bubble", &f, false, false);
        assert_eq!(v.cur.as_ref().map(|c| c.n.as_str()), Some("バブル"));
        assert_eq!(names(&v), ["表", "X̄-R管理図", "組み合わせ", "縦棒"]);
        assert!(v.grid.is_empty());
        // 設備の実力は長期推移の札が選ばれる・稼働の形はほかの稼働の形を向く形に
        assert_eq!(vis("capacity", &f, false, false).cur.map(|c| c.k), Some("longterm".into()));
        assert_eq!(names(&vis("gantt", &f, true, false)), ["ABC 分析", "ロットの流れ"]);
        assert_eq!(name("none"), "表だけ");
        assert_eq!(icon("kpi"), EXTRA[0].icon);
    }

    /// 形の絵の字を全部読めるか（読めない字が混じると、そこから先の絵が欠ける）と、読み方の決まり（相対・M の後の続く組は線・
    /// H と V・S は前の 2 つ目の制御点を折り返す・円弧の印・Z は始まりに戻る）。
    #[test]
    fn 形の絵の字を読む() {
        use crate::widgets::{svg_path_read, Seg};
        for x in EXTRA.iter().chain(&OPS).chain(&DEFS) {
            let (segs, n) = svg_path_read(x.icon);
            assert_eq!(n, x.icon.len(), "{} の絵を読み切れない", x.k);
            assert!(matches!(segs.first(), Some(Seg::Move(..))), "{}", x.k);
        }
        let (segs, _) = svg_path_read("M3 15l4-5 3 3h.1V2zM1 1c1 0 2 1 3 1s2 1 3 0a2 2 0 1 0 0 .1");
        assert_eq!(
            segs,
            [
                Seg::Move(3., 15.),
                Seg::Line(7., 10.),
                Seg::Line(10., 13.),
                Seg::Line(10.1, 13.),
                Seg::Line(10.1, 2.),
                Seg::Close,
                Seg::Move(1., 1.),
                Seg::Cubic((2., 1.), (3., 2.), (4., 2.)),
                Seg::Cubic((5., 2.), (6., 3.), (7., 2.)),
                Seg::Arc { r: (2., 2.), rot: 0., large: true, sweep: false, to: (7., 2.1) },
            ]
        );
        // 壊れた字（数が足りない）は、そこまでの長さ
        assert_eq!(svg_path_read("M3 3L4").1, 4);
    }
}

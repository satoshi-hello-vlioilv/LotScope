//! 組む所（段 G2c-2。今の画面の dashboard-editor.js の DashEditor）: パネルの中身を組む右の面の状態と決まりと、描く物（見せる値）。
//!
//! 開くと、組むパネルの写し（p）を持ち、押すたびに p を直す。直した p はグリッドのパネルに入れ替え（onChange）、組みが変わった
//! パネルだけ引き直す。「当てる」は組む前の形を元に戻すの履歴に残してから p を当て、「やめる」は組む前に戻す（足したばかりなら足したのも取り消す）。
//! 段 G2c-2a で移した物: 枠（題・やめる／当てる・中身のタブ）・カラムの欄（検索・行／列／値の札）・① データ・② 数え方の文（行・列・値の札と
//! まとめ方・集計のしかた・表し方・入れ替え・小計）・期間・並べ方と上位・連動・組んでいるパネルの焦点の枠。
//! ほかの形の組み方は、それぞれの係（link・board・opstab・boardedit・linkedit・fmttab・look）と、値の計算 pcalc・条件 dfilter にある。

use serde::Serialize;
use serde_json::{json, Map, Value};

/// 時の段か（C.isTimeDim: 作業日〈日・年月・年〉と、日付の列の年月日・年月・年・時。図と同じ決まり）
use super::dnd;
use super::panel::is_time_dim;

/// 行・列の段と値の数の上限（MAX_DIMS・MAX_MEASURES）。
pub const MAX_DIMS: usize = 3;
pub const MAX_MEASURES: usize = 6;
/// 一覧の集計表の値の数の上限と、選べる集計のしかたの数（AGGS の初めの 4 つ: 合計・平均・最小・最大）。
pub const LIST_MEASURES: usize = 4;
const LIST_AGGS: usize = 4;

/// まとめ方（DATE_PARTS・NUM_PARTS・WORKDAY_PARTS と PART_NAME・WORKDAY_NAME）。
const DATE_PARTS: [&str; 7] = ["date", "ym", "year", "month", "weekday", "hour", ""];
const NUM_PARTS: [&str; 2] = ["", "bin"];
const WORKDAY_PARTS: [&str; 3] = ["", "ym", "year"];

pub(super) fn part_name(col: &str, k: &str) -> String {
    let n = match (col, k) {
        ("@workday", "") => "日",
        ("@workday", "ym") => "年月",
        ("@workday", "year") => "年",
        ("@egroup", "@panel") => "このパネルのグループ",
        ("@egroup", "") => "（まとめ方なし）",
        ("@egroup", x) => return x.to_string(),
        (_, "") => "値のまま",
        (_, "date") => "年月日",
        (_, "ym") => "年月",
        (_, "year") => "年",
        (_, "month") => "月",
        (_, "weekday") => "曜日",
        (_, "hour") => "時",
        (_, "bin") => "区間",
        (_, x) => return x.to_string(),
    };
    n.to_string()
}

/// 集計のしかた（lotlist-pivot-charts.js の AGGS: 鍵・名前・まとまり〈basic よく使う・stat 統計・kind 種類〉・数でない列にも使えるか）。
pub const AGGS: [(&str, &str, &str, bool); 17] = [
    ("sum", "合計", "basic", false),
    ("avg", "平均", "basic", false),
    ("min", "最小", "basic", false),
    ("max", "最大", "basic", false),
    ("n", "個数", "basic", false),
    ("median", "中央値", "stat", false),
    ("sd", "標準偏差", "stat", false),
    ("var", "分散", "stat", false),
    ("range", "範囲", "stat", false),
    ("cv", "変動係数(%)", "stat", false),
    ("q1", "25%点", "stat", false),
    ("q3", "75%点", "stat", false),
    ("iqr", "四分位範囲", "stat", false),
    ("pct", "p%点", "stat", false),
    ("mode", "最頻値", "stat", false),
    ("cpk", "工程能力 Cpk", "stat", false),
    ("distinct", "種類の数", "kind", true),
];
/// 集計のしかたのまとまりの名前（optgroup）。
pub const AGG_GROUPS: [(&str, &str); 3] = [("basic", "よく使う"), ("stat", "統計"), ("kind", "種類")];

/// 表し方（SHOWS）。
pub const SHOWS: [(&str, &str); 7] = [
    ("", "そのまま"),
    ("pct_total", "総計に対する%"),
    ("pct_row", "行の計に対する%"),
    ("pct_col", "列の計に対する%"),
    ("cum", "累計"),
    ("diff", "前との差"),
    ("rank", "順位（大きい順）"),
];

/// 並べ方（sortHtml）。
pub const SORTS: [(&str, &str); 3] = [("", "決まった順（名前・日付）"), ("desc", "値の大きい順"), ("asc", "値の小さい順")];

/// 期間の種類の選び（PERIODS: 絞らない・決まった種類・日付で決める）。
pub fn periods() -> Vec<(String, String)> {
    let mut v = vec![(String::new(), "期間で絞らない".to_string())];
    v.extend(super::dfilter::PERIOD_KINDS.iter().map(|(k, n)| (k.to_string(), n.to_string())));
    v.push(("range".into(), "日付で決める（から〜まで）".into()));
    v
}

/// 種類を選び直したときの期間（日付で決めるは直近 30 日から始める。periodOf）。
pub(super) fn period_of(old: &Value, kind: &str, column: &str, today: &str) -> Value {
    let mut pr = json!({"column": column, "kind": kind, "n": super::dfilter::period_n_for(old, kind)});
    if kind == "range" {
        for (k, back) in [("from", 29), ("to", 0)] {
            pr[k] = json!(if s(old, k).is_empty() { iso_back(today, back) } else { s(old, k).to_string() });
        }
    }
    pr
}

/// 稼働を見る形（OPS_KINDS）・長期推移の形（数え方を「見るもの」で決める）。
pub(super) const OPS_KINDS: [&str; 3] = ["gantt", "abc", "lotgantt"];

/* ---- 組む所の幅（sizes・fit。覚えた幅を引いて変えるのは後の段。いまは既定の幅を窓に収める） ---- */

pub const W_DEF: f32 = 720.;
pub const W_MIN: f32 = 600.;
pub const FW_DEF: f32 = 210.;
pub const FW_MIN: f32 = 170.;
pub const MAIN_MIN: f32 = 480.;
pub const PAD: f32 = 32.;

/// 組む所の幅の覚え（今の画面の TPA.local の tpa.dash.editor.v1: {w, fw}。この PC に覚える。既定の幅は書かない）。
pub const SIZE_KEY: &str = "tpa.dash.editor.v1";
/// カラム名の字の外側（カラムの欄の枠 1・内の余白 8・並びの右 2・札の枠 1・札の左右 6・行／列／値のボタン 26×3 と間 3×3。左右で計 121）。
/// 名前の字が 1 行で入る幅は fw − FIELD_CHROME
pub const FIELD_CHROME: f32 = 2. + 16. + 2. + 2. + 12. + 78. + 9.;

/// 組む所の幅とカラムの欄の幅（今の画面の dashboard-editor.js の sizes・fit・bindSize・fitColumns。版 3.45.0 の利用者の要望 2:
/// カラム名が切れて読めない → 組む所の左の縁と、カラムの欄と右の境を引いて変える）。
/// 右の組み立てはいつも MAIN_MIN 以上: カラムの欄を広げると、組む所もその分だけ広がる。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    pub w: f32,
    pub fw: f32,
}

impl Size {
    pub const DEF: Size = Size { w: W_DEF, fw: FW_DEF };

    /// 覚えた幅（覚えの {w, fw}。無い・0・数でない所は既定。今の画面の `+s.w || W_DEF`）。
    pub fn saved(memo: &Value) -> Size {
        let n = |k: &str, d: f32| memo[k].as_f64().map(|x| x as f32).filter(|x| *x != 0. && x.is_finite()).unwrap_or(d);
        Size { w: n("w", W_DEF), fw: n("fw", FW_DEF) }
    }

    /// 覚えに書く形（既定の幅は書かない。saveSize）。
    pub fn memo(self) -> Value {
        let mut o = serde_json::Map::new();
        if self.w != W_DEF {
            o.insert("w".into(), json!(self.w));
        }
        if self.fw != FW_DEF {
            o.insert("fw".into(), json!(self.fw));
        }
        Value::Object(o)
    }

    fn w_max(win_w: f32) -> f32 {
        W_MIN.max(win_w - 260.)
    }

    fn fw_max(win_w: f32) -> f32 {
        FW_MIN.max(Self::w_max(win_w) - MAIN_MIN - PAD)
    }

    /// 覚えた幅 → 描く幅（窓に収め、右の組み立てに MAIN_MIN を残す。fit）。
    pub fn fit(self, win_w: f32) -> Size {
        let fw = FW_MIN.max(self.fw.min(Self::fw_max(win_w)));
        Size { fw, w: Self::w_max(win_w).min(W_MIN.max(self.w).max(fw + MAIN_MIN + PAD)) }
    }

    /// 描いている幅（self。引き始めの fit）から dx だけ動かした → 覚える幅（saved に重ねる）。
    /// wide: 左の縁（組む所の幅。左へ引くと広がる）・でなければ境（カラムの欄。組む所も広がる）。
    /// round: 指で引いた（今の画面の pointermove は丸める。← → の 16・64 は丸めない）。
    pub fn pull(self, saved: Size, dx: f32, wide: bool, round: bool, win_w: f32) -> Size {
        let r = |x: f32| if round { x.round() } else { x };
        if wide {
            Size { w: r(W_MIN.max(self.fw + MAIN_MIN + PAD).max(Self::w_max(win_w).min(self.w - dx))), ..saved }
        } else {
            let fw = r(FW_MIN.max(Self::fw_max(win_w).min(self.fw + dx)));
            Size { fw, w: self.w.max(fw + MAIN_MIN + PAD) }
        }
    }

    /// ダブルクリックで元の幅（左の縁は組む所の幅だけ・境はカラムの欄の幅だけ）。
    pub fn reset(saved: Size, wide: bool) -> Size {
        if wide {
            Size { w: W_DEF, ..saved }
        } else {
            Size { fw: FW_DEF, ..saved }
        }
    }

    /// 「⇔ 名前に合わせる」: いちばん長いカラム名が 1 行で入る幅まで、カラムの欄を一度で広げる（self は描いている幅、
    /// over は入りきらない分）。→ (覚える幅, 窓の幅で止めたか〈止めたら「長い名前は 2 行で出します」と知らせる〉)
    pub fn fit_names(self, over: f32, win_w: f32) -> (Size, bool) {
        let want = self.fw + over.max(0.) + 8.;
        let fw = FW_MIN.max(Self::fw_max(win_w).min(want));
        (Size { fw, w: self.w.max(fw + MAIN_MIN + PAD) }, fw < want)
    }
}

/// カラム名が 1 行に入りきらない分のいちばん大きい物（names: 名前の字の幅〈式の印も足した〉、fw: カラムの欄の幅）。
/// 字の幅は整数に丸めて比べる（今の画面の scrollWidth − clientWidth は整数）。
pub fn names_over(names: impl IntoIterator<Item = f32>, fw: f32) -> f32 {
    names.into_iter().map(|n| n.round() - (fw - FIELD_CHROME)).fold(0., f32::max)
}

/// 窓の幅と覚え（ui_state）と引いている間の幅 → (組む所の幅, カラムの欄の幅)。
pub fn width(win_w: f32, ui: Option<&Value>, sizing: Option<Size>) -> (f32, f32) {
    let memo = ui.map(|u| super::tabs::memo(u, SIZE_KEY)).unwrap_or(Value::Null);
    let f = sizing.unwrap_or_else(|| Size::saved(&memo)).fit(win_w);
    (f.w, f.fw)
}

/// 組んでいるパネルを組む所の左の空きに置く（focusFrame）: パネルの升の大きさ r・グリッドの箱 g・組む所の幅 ed・窓の幅 → 置き場と縮め（1 以下）。
/// 空きに入らないときだけ縮める。縮めた形の下には、確定後の何 % かを言う札（TAG の高さ）を置く。
pub fn focus(r: (f32, f32), g: (f32, f32, f32, f32), ed: f32, win_w: f32) -> ((f32, f32, f32, f32), f32) {
    const TAG: f32 = 30.;
    let (gx, gy, _, gh) = g;
    let aw = 240f32.max(win_w - (ed + 24.) - gx - 16.);
    let z = 1f32.min((aw - 24.) / r.0).min((gh - TAG - 24.) / r.1).max(0.1);
    let (w, h) = (r.0 * z, r.1 * z);
    ((gx + ((aw - w) / 2.).round(), gy + ((gh - h - TAG) / 2.).round(), w, h), z)
}

/// 焦点の枠の下の札の字（確定後と同じ大きさ／確定後の n%）。
pub fn focus_tag(r: (f32, f32), z: f32) -> String {
    if z < 1. {
        format!("確定後の {}%（空きに入るよう縮めています。並び・字の置き場は確定後と同じ）", (z * 100.).round())
    } else {
        format!("確定後と同じ大きさ（{}×{}）。並び・字の置き場も同じ", r.0.round(), r.1.round())
    }
}

/* ---- 状態 ---- */

/// 組む所の状態（host・p・fields・q・pane。開いている選ぶ欄 sel は描く側の状態だが、見せる値に要るのでここに持つ）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Compose {
    /// 一覧の集計表・グラフを組んでいるか（パネルではない: 値は空でもよく 4 つまで・集計は 4 つ・割る数と単位は無い。model::pivot）
    pub list: bool,
    /// 組んでいるパネルの id
    pub id: String,
    /// 組む前の形（editBase。やめる・当てるの前に戻す）
    pub base: Value,
    /// 組んでいる形（p）
    pub p: Value,
    /// 足したばかりのパネル（やめると足したのも取り消す）
    pub fresh: bool,
    /// 読んだカラム（/api/dashboard/fields の答え。読んでいる間は None）と、読めなかった理由
    pub fields: Option<Value>,
    pub err: String,
    /// カラムの検索の字
    pub q: String,
    /// 中身のタブ（data・design・fmt）
    pub pane: String,
    /// 開いている選ぶ欄（de-src・de-part=rows:0・de-agg=1 など）
    pub sel: Option<String>,
    /// データを作業実績に替えてから当てる見本（カラムを読み終えたら当てる。use_example）
    pub pending_ex: Option<String>,
    /// 合わせた表から替える形（1 つ目のまとまりのカラムを読み終えてから当てる）。
    pub pending_vis: Option<String>,
    /// カラムを読み終えたら、計算列を新しく作る面を開く（部品の列の初めの形はカラムから決まる）
    pub pending_calc: bool,
    /// 値の計算の段: 読めない式の理由（値の番号 → 理由。直すまで出す）・割る数の面と基準の数を値にする面・基準の数ごとの例と総計
    pub pc_bad: std::collections::BTreeMap<usize, String>,
    pub per_pop: Option<super::pcalc::PerPop>,
    pub nums: super::pcalc::Nums,
    /// ③ 形の「すべての形」を開いているか（formOpen。開き直すと閉じる）
    pub form_open: bool,
    /// 幅を引いている間の幅（覚える前。放すと覚えに書く。今の画面の drag.now を applySize で当てている間）
    pub sizing: Option<Size>,
    /// ① の設備の欄の読んだ物と開いているか（設備の候補・並べる設備。model::esplit）
    pub eq: super::esplit::EqState,
    /// このパネルだけの列を作る面（開いているとき。model::fcalc）
    pub calc: Option<super::fcalc::CalcEdit>,
    /// 合わせるデータのうち組んでいる物（番号と、ふつうのパネルの形にした写し。model::linkedit）と、計算を組む状態
    pub side: Option<(usize, Value)>,
    pub link: super::linkedit::State,
    /// カラムを読んだ（読んでいる）問い合わせ。組む物を替えたとき、同じなら読み直さない
    pub asked: Value,
    /// 設備グループのマスタ（/api/dashboard/sources の egroupSets。開いたときに view が入れる）
    pub eg_sets: Vec<Value>,
    /// ABC の線の読めない字（線の番号・わけ。直すまで出す）
    pub lim_bad: Option<(usize, String)>,
    /// ロットの流れの色分けを「色 ▾」で替えて見ているときの、組みの色（p の色は替えた色）
    pub color_from: Option<String>,
}

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

fn arr(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or(&[])
}

pub(super) fn truthy(v: &Value) -> bool {
    super::slice::truthy(v)
}

impl Compose {
    /// 開く（open）: 組みの既定（行・列・値・条件・題）を足し、前の版の設備の選び（作業実績の equip＝キー）は設備の名前の並びにする。
    pub fn open(panel: &Value, sources: &[Value], fresh: bool) -> Self {
        let mut p = panel.clone();
        if s(&p, "visual") != "board" {
            let mut b = json!({"rows": [], "cols": [], "measures": [{"agg": "lots"}], "grand": false, "labels": true, "chartAt": 0});
            if let (Some(o), Some(have)) = (b.as_object_mut(), p["body"].as_object()) {
                for (k, v) in have {
                    o.insert(k.clone(), v.clone());
                }
            }
            p["body"] = b;
            if !p["filters"].is_array() {
                p["filters"] = json!([]);
            }
        } else {
            let mut o = json!({"by": "value", "group": 0, "dir": "desc", "list": [], "hide": []});
            if let (Some(m), Some(have)) = (o.as_object_mut(), p["order"].as_object()) {
                for (k, v) in have {
                    m.insert(k.clone(), v.clone());
                }
            }
            p["order"] = o;
        }
        if !p["title"].is_string() {
            p["title"] = json!("");
        }
        if s(&p, "source") == "work" && truthy(&p["equip"]) {
            let key = p["equip"].clone();
            let name = sources
                .iter()
                .find(|x| s(x, "key") == "work")
                .and_then(|w| arr(&w["equips"]).iter().find(|e| e["key"] == key))
                .map(|e| e["name"].clone());
            if let Some(n) = name {
                p["equips"] = json!([n]);
                p["equip"] = json!("");
            }
        }
        let mut c = Self { id: s(panel, "id").to_string(), base: panel.clone(), p, fresh, pane: "data".into(), ..Default::default() };
        c.link_open();
        c
    }

    pub fn visual(&self) -> &str {
        s(&self.p, "visual")
    }

    pub fn is_board(&self) -> bool {
        self.visual() == "board"
    }

    pub fn is_link(&self) -> bool {
        !arr(&self.p["link"]["sides"]).is_empty()
    }

    pub fn is_ops(&self) -> bool {
        OPS_KINDS.contains(&self.visual())
    }

    /// グラフのスタイルと色の組を選べる形か（数字・表・合わせた表・稼働の形は、枠だけ。Web の chartish）
    pub fn chartish(&self) -> bool {
        !self.is_ops() && !self.is_board() && !matches!(self.visual(), "kpi" | "none")
    }

    /// ふつうの形か（合わせた表・別のデータと合わせる・稼働の形でない）。
    pub fn plain(&self) -> bool {
        !self.is_board() && !self.is_link() && !self.is_ops()
    }

    pub fn body(&self) -> &Value {
        &self.t()["body"]
    }

    fn list_mut(&mut self, role: &str) -> &mut Vec<Value> {
        if !self.t_mut()["body"][role].is_array() {
            self.t_mut()["body"][role] = json!([]);
        }
        self.t_mut()["body"][role].as_array_mut().expect("並び")
    }

    pub fn special(&self) -> &[Value] {
        self.fields.as_ref().map(|f| arr(&f["special"])).unwrap_or(&[])
    }

    pub(super) fn all_fields(&self) -> &[Value] {
        self.fields.as_ref().map(|f| arr(&f["fields"])).unwrap_or(&[])
    }

    /// 最初の日付の列
    pub(super) fn first_date(&self) -> Option<String> {
        self.all_fields().iter().find(|f| truthy(&f["date"])).map(|f| s(f, "column").to_string())
    }

    pub fn field(&self, c: &str) -> Option<&Value> {
        self.all_fields().iter().find(|f| s(f, "column") == c)
    }

    pub(super) fn is_date(&self, c: &str) -> bool {
        c == "@workday" || self.field(c).is_some_and(|f| truthy(&f["date"]))
    }

    pub(super) fn is_num(&self, c: &str) -> bool {
        self.field(c).is_some_and(|f| truthy(&f["numeric"]))
    }

    /// 設備グループの段のまとめ方（マスタのまとめ方の名前・このパネルのグループ）。
    fn eg_sets(&self) -> Vec<String> {
        let mut v: Vec<String> = self
            .special()
            .iter()
            .find(|x| s(x, "column") == "@egroup")
            .map(|x| arr(&x["sets"]).iter().filter_map(Value::as_str).map(str::to_string).collect())
            .unwrap_or_default();
        if s(&self.p["egroup"], "mode") == "panel" {
            v.push("@panel".into());
        }
        v
    }

    /// その列のまとめ方の選び（partsOf）。
    pub fn parts_of(&self, c: &str) -> Vec<String> {
        let own = |xs: &[&str]| xs.iter().map(|x| x.to_string()).collect();
        if c == "@workday" {
            return own(&WORKDAY_PARTS);
        }
        if c == "@egroup" {
            let sets = self.eg_sets();
            return if sets.is_empty() { vec![String::new()] } else { sets };
        }
        if c.starts_with('@') {
            return vec![String::new()];
        }
        if self.is_date(c) {
            return own(&DATE_PARTS);
        }
        if self.is_num(c) {
            return own(&NUM_PARTS);
        }
        vec![String::new()]
    }

    /// 段に入れたときのまとめ方（defaultPart）。
    pub(super) fn default_part(&self, c: &str) -> String {
        if c == "@egroup" {
            return self.eg_sets().into_iter().next().unwrap_or_default();
        }
        if c.starts_with('@') {
            return String::new();
        }
        if self.is_date(c) {
            return "date".into();
        }
        match self.field(c) {
            Some(f) if truthy(&f["numeric"]) && (truthy(&f["many"]) || f["kinds"].as_f64().unwrap_or(0.) > 30.) => "bin".into(),
            _ => String::new(),
        }
    }

    /// 行・列の段に入れる／外す（addDim）。押した段にもうあれば外す。→ 知らせ（入れられないとき）。
    pub fn add_dim(&mut self, role: &str, col: &str) -> Result<(), String> {
        if self.in_group() && role == "rows" {
            // 行の段は表全体で 1 つ（「表全体」で決める）
            return Ok(());
        }
        if self.in_side() {
            // 合わせるデータの軸は 1 つ（押した物に替える）。列の段は無い
            if role == "rows" {
                let had = arr(&self.body()["rows"]).iter().any(|d| s(d, "column") == col);
                let part = self.default_part(col);
                *self.list_mut("rows") = if had { vec![] } else { vec![json!({"column": col, "part": part})] };
            }
            return Ok(());
        }
        let other = if role == "rows" { "cols" } else { "rows" };
        if arr(&self.body()[role]).iter().any(|d| s(d, "column") == col) {
            self.list_mut(role).retain(|d| s(d, "column") != col);
            return Ok(());
        }
        let max = if self.in_group() { super::boardedit::MAX_COLS } else { MAX_DIMS };
        if arr(&self.body()[role]).len() >= max {
            return Err(format!("{}の段は {max} つまでです", if role == "rows" { "行" } else { "列" }));
        }
        if !self.in_group() {
            self.list_mut(other).retain(|d| s(d, "column") != col);
        }
        let part = self.default_part(col);
        self.list_mut(role).push(json!({"column": col, "part": part}));
        if self.visual() == "kpi" && role == "rows" {
            // 行を入れたら数字はグラフに（日の段なら時の形）
            let r0 = arr(&self.body()["rows"]).first().cloned().unwrap_or_default();
            self.p["visual"] = json!(if is_time_dim(&r0) { "time" } else { "column" });
        }
        Ok(())
    }

    /// 段の札を外す（data-de-x）。
    pub fn remove_dim(&mut self, role: &str, i: usize) {
        let l = self.list_mut(role);
        if i < l.len() {
            l.remove(i);
        }
    }

    /// 段の札のまとめ方を替える（data-de-part）。
    pub fn set_part(&mut self, role: &str, i: usize, part: &str) {
        let list = self.list;
        if let Some(d) = self.list_mut(role).get_mut(i) {
            if list {
                // 前の区間の幅は、替えたまとめ方には使えない
                *d = json!({"column": d["column"], "part": part});
            } else {
                d["part"] = json!(part);
            }
        }
    }

    /// 行と列を入れ替える（data-de-swap）。
    pub fn swap(&mut self) {
        let b = &mut self.t_mut()["body"];
        let r = b["rows"].take();
        b["rows"] = b["cols"].take();
        b["cols"] = r;
    }

    /// 値の札の［値］を押した（列 → 合計か種類の数・@lots ロット数・@count 件数）。もうあれば外す。→ 知らせ。
    /// 一覧の集計表のグラフにする値（値を外す・並べ替える前に控える）。
    fn charted(&self) -> Option<Value> {
        let b = self.body();
        arr(&b["measures"]).get(b["chartAt"].as_u64()? as usize).filter(|_| self.list).cloned()
    }

    /// 控えた値がいまある所へ、グラフにする値の番号を付け直す（その値を外したら 1 つ目）。
    fn follow(&mut self, was: Option<Value>) {
        let Some(w) = was else { return };
        let same = |x: &Value| x["agg"] == w["agg"] && s(x, "column") == s(&w, "column");
        let at = arr(&self.body()["measures"]).iter().position(same).unwrap_or(0);
        self.p["body"]["chartAt"] = json!(at);
    }

    pub fn add_value(&mut self, col: &str) -> Result<(), String> {
        let was = self.charted();
        let done = self.put_value(col);
        self.follow(was);
        done
    }

    fn put_value(&mut self, col: &str) -> Result<(), String> {
        let m = match col {
            "@lots" => json!({"agg": "lots"}),
            "@count" => json!({"agg": "count"}),
            c if self.is_num(c) => json!({"agg": "sum", "column": c}),
            // 一覧の集計表は、数でない列を値にできない
            _ if self.list => return Ok(()),
            c => json!({"agg": "distinct", "column": c}),
        };
        if self.side.is_some() {
            // 合わせるデータ・まとまりの値は 1 つ（押した物に替える）
            *self.list_mut("measures") = vec![m];
            return Ok(());
        }
        let same = |x: &Value| x["agg"] == m["agg"] && s(x, "column") == s(&m, "column");
        if arr(&self.body()["measures"]).iter().any(same) {
            self.list_mut("measures").retain(|x| !same(x));
            self.lots_if_empty();
            return Ok(());
        }
        let max = self.max_values();
        if arr(&self.body()["measures"]).len() >= max {
            return Err(format!("値は {max} つまでです"));
        }
        self.list_mut("measures").push(m);
        Ok(())
    }

    /// 値の札を外す（data-de-mx。0 になったらロット数に戻す）。
    pub fn remove_value(&mut self, i: usize) {
        let was = self.charted();
        let l = self.list_mut("measures");
        if i < l.len() {
            l.remove(i);
            // 式の誤りは値の番号で覚えているので、番号がずれたら捨てる（隣の値の誤りに見えた）
            self.pc_bad.clear();
        }
        self.lots_if_empty();
        self.follow(was);
    }

    /// 値の数の上限。
    fn max_values(&self) -> usize {
        if self.list {
            LIST_MEASURES
        } else {
            MAX_MEASURES
        }
    }

    /// 値が無くなったらロット数を数える（一覧の集計表は空のまま。件数を数える）。
    fn lots_if_empty(&mut self) {
        if !self.list && arr(&self.body()["measures"]).is_empty() {
            self.list_mut("measures").push(json!({"agg": "lots"}));
        }
    }

    /// 札を引いて組み替える 3 つの枠（行・列・値。今の画面の bindDnd の lists）。
    pub fn dnd_lists(&self) -> dnd::Lists {
        let b = self.body();
        dnd::Lists { rows: arr(&b["rows"]).to_vec(), cols: arr(&b["cols"]).to_vec(), vals: arr(&b["measures"]).to_vec() }
    }

    /// 枠ごとに置ける数（合わせるデータは軸 1 つ・値 1 つ。合わせた表のまとまりは列 2 つ・値 1 つ）。
    pub fn dnd_max(&self) -> dnd::Max {
        if self.in_group() {
            return dnd::Max::of(1, super::boardedit::MAX_COLS, 1);
        }
        if self.side.is_some() {
            return dnd::Max::of(1, 0, 1);
        }
        dnd::Max::of(MAX_DIMS, MAX_DIMS, self.max_values())
    }

    /// 置ける枠（数字〈全体の〉は値だけ。文が出ている形だけ引ける: 今の画面の canDrop・canDrag）。
    pub fn dnd_roles(&self) -> Vec<dnd::Role> {
        if self.in_group() {
            vec![dnd::Role::Cols, dnd::Role::Vals]
        } else if self.side.is_some() {
            vec![dnd::Role::Rows, dnd::Role::Vals]
        } else if !self.plain() {
            Vec::new()
        } else if self.visual() == "kpi" {
            vec![dnd::Role::Vals]
        } else {
            dnd::Role::ALL.to_vec()
        }
    }

    /// カラムの札を置いたときに足す物（今の画面の itemOf: 値は ロット数・件数・数の列は合計・ほかは種類の数。段はまとめ方の既定）。
    pub fn dnd_item(&self, col: &str, role: dnd::Role) -> Value {
        match (role, col) {
            (dnd::Role::Vals, "@lots") => json!({"agg": "lots"}),
            (dnd::Role::Vals, "@count") => json!({"agg": "count"}),
            (dnd::Role::Vals, c) if self.is_num(c) => json!({"agg": "sum", "column": c}),
            (dnd::Role::Vals, c) => json!({"agg": "distinct", "column": c}),
            (_, c) => json!({"column": c, "part": self.default_part(c)}),
        }
    }

    /// 組み替えた枠を当てる（今の画面の commit: 値が空ならロット数・行を入れたら数字はグラフに〈押して足すのと同じ〉）。
    pub fn set_lists(&mut self, l: dnd::Lists) {
        let had_rows = !arr(&self.body()["rows"]).is_empty();
        let has_rows = !l.rows.is_empty();
        let was = self.charted();
        *self.list_mut("rows") = l.rows;
        *self.list_mut("cols") = l.cols;
        if *self.list_mut("measures") != l.vals {
            *self.list_mut("measures") = l.vals;
            self.pc_bad.clear();
        }
        self.lots_if_empty();
        self.follow(was);
        if self.side.is_none() && self.visual() == "kpi" && has_rows && !had_rows {
            let r0 = arr(&self.body()["rows"]).first().cloned().unwrap_or_default();
            self.p["visual"] = json!(if is_time_dim(&r0) { "time" } else { "column" });
        }
    }

    /// 札を引いて放した。→ 変わったか・知らせ（動かない理由）。
    pub fn dnd_drop(&mut self, src: &dnd::Src, to: Option<dnd::To>, trash: bool) -> (bool, String) {
        let r = dnd::drop(&self.dnd_lists(), src, to, trash, self.dnd_max(), |c, role| self.dnd_item(c, role));
        match r.lists {
            Some(l) => {
                self.set_lists(l);
                (true, r.msg)
            }
            None => (false, r.msg),
        }
    }

    /// 集計のしかたを替える（data-de-agg）。→ 知らせ（Cpk は規格が要る）。
    pub fn set_agg(&mut self, i: usize, agg: &str) -> Option<String> {
        let list = self.list;
        self.pc_bad.remove(&i);
        let m = self.list_mut("measures").get_mut(i)?;
        if list {
            // 計算と桁は、替える前の集計に合わせて決めた物
            *m = json!({"agg": agg, "column": m["column"]});
            return None;
        }
        m["agg"] = json!(agg);
        if agg == "pct" && !truthy(&m["p"]) {
            m["p"] = json!(90);
        }
        (agg == "cpk" && m["lsl"].is_null() && m["usl"].is_null()).then(|| "Cpk は規格の下限か上限を入れると数えます".to_string())
    }

    /// 表し方を替える（data-de-show。そのままは消す）。
    pub fn set_show(&mut self, i: usize, show: &str) {
        if let Some(m) = self.list_mut("measures").get_mut(i).and_then(Value::as_object_mut) {
            if show.is_empty() {
                m.remove("show");
            } else {
                m.insert("show".into(), json!(show));
            }
        }
    }

    /// データを替える（setSource）: 設備・条件・期間〈作業日のまま作業実績へなら保つ〉・行・列・値を初めに戻し、形は数字に。→ 替えたか。
    pub fn set_source(&mut self, key: &str) -> bool {
        if key == s(self.t(), "source") && s(self.t(), "equip").is_empty() {
            return false;
        }
        let keep = s(&self.t()["period"], "column") == "@workday" && key == "work";
        let group = self.in_group();
        let p = self.t_mut();
        p["source"] = json!(key);
        p["equip"] = json!("");
        p["equips"] = json!([]);
        p["filters"] = json!([]);
        p["search"] = json!("");
        if !keep {
            p["period"] = Value::Null;
        }
        if let Some(o) = p.as_object_mut() {
            o.remove("eorder");
            o.remove("egroup");
        }
        if !group {
            // まとまりの行の段は表全体の物
            p["body"]["rows"] = json!([]);
        }
        p["body"]["cols"] = json!([]);
        p["body"]["measures"] = json!([{"agg": "lots"}]);
        if !matches!(s(p, "visual"), "kpi" | "none") {
            p["visual"] = json!("kpi");
        }
        if self.in_side() {
            // 軸は、読み終えたカラムから、ほかのデータと同じ種類の物を入れる
            self.link.after = Some(super::linkedit::After::Key);
        }
        self.fields = None;
        self.err.clear();
        self.eq.reset();
        true
    }

    /// 作業日の数え方（data-de-basis: 現場歴 work・太陽暦 cal）。
    pub fn set_basis(&mut self, b: &str) {
        self.t_mut()["basis"] = json!(b);
    }

    /// 期間の種類を選ぶ（data-de-pkind。periodOf: 日付の列は今の列か作業日か最初の日付の列・日付で決めるは直近 30 日から）。
    pub fn set_period(&mut self, kind: &str, today: &str) {
        if kind.is_empty() {
            self.t_mut()["period"] = Value::Null;
            return;
        }
        let old = self.t()["period"].clone();
        let column = if s(&old, "column").is_empty() {
            if self.special().iter().any(|x| s(x, "column") == "@workday") {
                "@workday".to_string()
            } else {
                self.all_fields().iter().find(|f| truthy(&f["date"])).map(|f| s(f, "column").to_string()).unwrap_or_default()
            }
        } else {
            s(&old, "column").to_string()
        };
        self.t_mut()["period"] = period_of(&old, kind, &column, today);
    }

    /// 期間で絞る日付の列（data-de-pcol）・数（data-de-pn）・日付で決めるのから／まで（data-de-pfrom・pto）。
    pub fn set_period_col(&mut self, c: &str) {
        if self.t()["period"].is_object() {
            self.t_mut()["period"]["column"] = json!(c);
        }
    }

    pub fn set_period_n(&mut self, n: &str) {
        if self.t()["period"].is_object() {
            let pr = json!({"kind": self.t()["period"]["kind"], "n": n});
            self.t_mut()["period"]["n"] = json!(super::dfilter::period_n(&pr));
        }
    }

    pub fn set_period_day(&mut self, end: &str, day: &str) {
        if self.t()["period"].is_object() {
            self.t_mut()["period"][end] = json!(day);
        }
    }

    /// 並べ方（data-de-sort）・上位（data-de-top: 0〜60。0＝パネルに入るだけ）・連動（data-de-slice）・小計（data-de-sub）・題（#deTitle。60 字まで）。
    pub fn set_sort(&mut self, k: &str) {
        self.p["sort"] = json!(k);
    }

    pub fn set_top(&mut self, n: &str) {
        let v = n.trim().parse::<f64>().ok().filter(|x| x.is_finite()).map(|x| x.trunc().clamp(0., 60.) as i64).unwrap_or(0);
        self.p["top"] = json!(v);
    }

    pub fn set_slice(&mut self, on: bool) {
        if let Some(o) = self.p.as_object_mut() {
            if on {
                o.remove("noslice");
            } else {
                o.insert("noslice".into(), json!(true));
            }
        }
    }

    pub fn set_sub(&mut self, on: bool) {
        self.p["body"]["sub"] = json!(on);
    }

    pub fn set_title(&mut self, t: &str) {
        self.p["title"] = json!(t.chars().take(60).collect::<String>());
    }

    /// 組んだ条件の列を外す（data-de-fdel）。
    pub fn drop_filter(&mut self, col: &str) {
        let keep: Vec<Value> = arr(&self.t()["filters"]).iter().filter(|f| s(f, "column") != col).cloned().collect();
        self.t_mut()["filters"] = json!(keep);
    }

    /// 組む物のデータが替わって、カラムを読み直すか（読み直すなら、前のデータのカラムを外す）。
    fn stale(&mut self) -> bool {
        let stale = self.asked != self.fields_ask();
        if stale {
            self.fields = None;
            self.err.clear();
        }
        stale
    }

    /// カラムを読む問い合わせ（loadFields: データ・設備・このパネルの計算列。時刻の列も読む）。
    pub fn fields_ask(&self) -> Value {
        let t = self.t();
        json!({"source": t["source"], "equip": if t["equip"].is_null() { json!("") } else { t["equip"].clone() },
            "calc": t["calc"], "stamps": true})
    }
}

/* ---- 見本から組む（今の画面の examples・sameEx・useExample。版 3.165.0） ---- */

/// 決まった基準の数（BASE_FIXED: 名前・数え方・単位）。値の札〈agg base〉と割る数（per）が名指す。
pub const BASE_FIXED: [(&str, &str, &str); 5] = [
    ("稼働直", "実績のある直の数（作業日×直）", "直"),
    ("稼働日", "実績のある作業日の数", "日"),
    ("1日の直数", "勤務体系の直の数", "直"),
    ("期間の日数", "期間の日数（期間なしはセルの初日〜末日）", "日"),
    ("期間の直数", "期間の日数×1日の直数", "直"),
];

/// 作った基準の数の既定（OWN_DEFAULT。ダッシュボードの組みに bases が無いときの並び）。
pub fn own_default() -> Value {
    json!([{"name": "換算稼働日", "expr": "[稼働直]÷[1日の直数]", "each": true, "unit": "日"},
        {"name": "稼働率", "expr": "[稼働直]÷[期間の直数]×100", "unit": "%"}])
}

/// このダッシュボードの作った基準の数（ownList: 組みの bases が並びなら、それ）。
pub fn own_list(layout: &Value) -> Value {
    if layout["bases"].is_array() {
        layout["bases"].clone()
    } else {
        own_default()
    }
}

/// 式の中の［名前］（varsOf。全角の括弧も）。
pub(super) fn vars_of(src: &str) -> Vec<String> {
    let t = src.replace('［', "[").replace('］', "]");
    let mut out = Vec::new();
    let mut rest = t.as_str();
    while let Some(a) = rest.find('[') {
        let after = &rest[a + 1..];
        match after.find([']', '[']) {
            Some(b) if after.as_bytes()[b] == b']' => {
                out.push(after[..b].trim().to_string());
                rest = &after[b + 1..];
            }
            Some(b) => rest = &after[b..],
            None => break,
        }
    }
    out
}

/// 値が使う作った数を、パネルの body.bases に写す（syncBases。使っていなければ消す）。
pub fn sync_bases(x: &mut Value, own: &Value) {
    if s(x, "visual") == "board" || x["link"].is_object() || !x["body"].is_object() {
        return;
    }
    let names: Vec<&str> = arr(own).iter().map(|o| s(o, "name")).collect();
    let mut used = std::collections::BTreeSet::new();
    for m in arr(&x["body"]["measures"]) {
        let base = if s(m, "agg") == "base" { s(m, "base").to_string() } else { String::new() };
        for n in [s(m, "per").to_string(), base].into_iter().chain(vars_of(s(m, "expr"))) {
            if !n.is_empty() && names.contains(&n.as_str()) {
                used.insert(n);
            }
        }
    }
    let mut list: Vec<Value> = arr(own).iter().filter(|o| used.contains(s(o, "name"))).cloned().collect();
    // 実力の日量の「換算稼働日」は選びが決める数なので、作った数の並びから消してあっても定義を持つ（無いと数えられない）
    let day = arr(&own_default())[0].clone();
    if s(x, "visual") == "capacity"
        && !names.contains(&s(&day, "name"))
        && arr(&x["body"]["measures"]).iter().any(|m| m["base"] == day["name"])
    {
        list.push(day);
    }
    match x["body"].as_object_mut() {
        Some(b) if !list.is_empty() => {
            b.insert("bases".into(), Value::Array(list));
        }
        Some(b) => {
            b.remove("bases");
        }
        None => {}
    }
}

/// 見本 1 つ（鍵・名前・説明・題・形・並べ方・期間・組み）。
#[derive(Clone, Debug, PartialEq)]
pub struct Example {
    pub k: &'static str,
    pub n: &'static str,
    pub d: &'static str,
    pub title: &'static str,
    pub visual: &'static str,
    pub sort: &'static str,
    pub period: Value,
    pub body: Value,
}

/// 見本の札（見せる値）: 名前・説明・いまの組みと同じか。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ExChip {
    pub k: String,
    pub name: String,
    pub small: String,
    pub on: bool,
}

/// 見本の箱（開いているか・札）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Examples {
    pub open: bool,
    pub chips: Vec<ExChip>,
}

/// 見本を開いているかの覚え（今の画面の localStorage の tpa.dash.capExamples。"1" で開く）。
pub const EX_KEY: &str = "tpa.dash.capExamples";

/// 値の札の、見本と比べない所（単位・桁・式を隠す）を外した形。
fn ex_shape(rows: &Value, cols: &Value, ms: &Value) -> Value {
    let ms: Vec<Value> = arr(ms)
        .iter()
        .map(|m| {
            let mut o = m.as_object().cloned().unwrap_or_default();
            for k in ["utext", "dec", "hideExpr"] {
                o.remove(k);
            }
            Value::Object(o)
        })
        .collect();
    json!([rows, cols, ms])
}

impl Compose {
    /// 見本の重さの列（exWeight: 数の「重量」・名前に 重量・重さ・kg・最初の数の列）。
    fn ex_weight(&self) -> String {
        let fs = self.all_fields();
        let num = |f: &&Value| truthy(&f["numeric"]);
        let heavy = |f: &&Value| {
            let c = s(f, "column").to_lowercase();
            c.contains("重量") || c.contains("重さ") || c.contains("kg")
        };
        fs.iter()
            .find(|f| s(f, "column") == "重量" && num(f))
            .or_else(|| fs.iter().find(|f| num(f) && heavy(f)))
            .or_else(|| fs.iter().find(num))
            .map(|f| s(f, "column").to_string())
            .unwrap_or_default()
    }

    /// 見本（設備の実力・月の稼働日数・日あたり重量の推移・直あたりロット数）。
    pub fn examples(&self) -> Vec<Example> {
        let w = self.ex_weight();
        let per = |pr: &str, base: &str| json!({"agg": "sum", "column": w, "expr": "÷1000", "per": pr, "utext": format!("t/{base}"), "hideExpr": true, "dec": 1});
        let d14 = json!({"column": "@workday", "kind": "days", "n": 14});
        let eq = json!([{"column": "@equip", "part": ""}]);
        vec![
            Example {
                k: "power",
                n: "設備の実力",
                d: "重量÷稼働直・稼働率・稼働直",
                title: "設備の実力（直あたり重量）",
                visual: "none",
                sort: "desc",
                period: d14.clone(),
                body: json!({"rows": eq, "cols": [], "grand": true, "measures": [per("稼働直", "直"), {"agg": "base", "base": "稼働率", "utext": "%", "dec": 0},
                    {"agg": "base", "base": "稼働直", "utext": "直", "dec": 0}]}),
            },
            Example {
                k: "month",
                n: "月の稼働日数",
                d: "設備×作業月の換算稼働日",
                title: "月ごとの稼働日数（換算稼働日）",
                visual: "none",
                sort: "",
                period: Value::Null,
                body: json!({"rows": eq, "cols": [{"column": "@workday", "part": "ym"}], "grand": true, "measures": [{"agg": "base", "base": "換算稼働日", "utext": "日", "dec": 1}]}),
            },
            Example {
                k: "daily",
                n: "日あたり重量の推移",
                d: "作業日ごとの 重量÷換算稼働日",
                title: "日あたり重量の推移",
                visual: "time",
                sort: "",
                period: json!({"column": "@workday", "kind": "days", "n": 30}),
                body: json!({"rows": [{"column": "@workday", "part": ""}], "cols": [], "grand": false, "measures": [per("換算稼働日", "日")]}),
            },
            Example {
                k: "lots",
                n: "直あたりロット数",
                d: "設備ごとの ロット数÷稼働直",
                title: "設備ごとの直あたりロット数",
                visual: "column",
                sort: "desc",
                period: d14,
                body: json!({"rows": eq, "cols": [], "grand": false, "measures": [{"agg": "lots", "per": "稼働直", "utext": "本/直", "hideExpr": true, "dec": 2}]}),
            },
        ]
    }

    /// いまの組みが、その見本と同じ形か（sameEx: 形・行・列・値。値の単位・桁・式を隠すは比べない）。
    fn same_ex(&self, x: &Example) -> bool {
        let b = &self.p["body"];
        self.visual() == x.visual
            && ex_shape(&b["rows"], &b["cols"], &b["measures"]) == ex_shape(&x.body["rows"], &x.body["cols"], &x.body["measures"])
    }

    /// 見本の箱（examplesHtml: 組める形で、スライサーでないとき）。
    pub fn examples_vm(&self, open: bool) -> Option<Examples> {
        if !self.plain() || self.visual() == "slicer" || super::ltkind::kind(&self.p).is_some() {
            return None;
        }
        let chips = if open {
            self.examples().iter().map(|x| ExChip { k: x.k.into(), name: x.n.into(), small: x.d.into(), on: self.same_ex(x) }).collect()
        } else {
            Vec::new()
        };
        Some(Examples { open, chips })
    }

    /// 見本を当てる（useExample）。→ Ok((カラムを読み直すか, 知らせ)) か、組めない訳。
    /// 作業実績でないデータでは、データを作業実績に替えて、カラムを読み終えてから当てる（pending_ex。今の画面は替える前のデータの
    /// カラムから重さの列を選び、作業実績に無い列で数えて壊れていた〈品質のデータの数の列「ｺﾝﾏ5本ｶｰﾄﾞ区分」で「値の列がありません」〉）。
    pub fn use_example(&mut self, k: &str, sources: &[Value]) -> Result<(bool, Option<String>), String> {
        let xs = self.examples();
        let Some(x) = xs.iter().find(|y| y.k == k) else { return Ok((false, None)) };
        if s(&self.p, "source") != "work" {
            // データを替えるのと同じ（行・列・値は前のデータの列なので外す。読み終えるまでパネルは作業実績のロット数）
            self.set_source("work");
            if let Some(o) = self.p.as_object_mut() {
                o.remove("calc");
            }
            self.pending_ex = Some(k.to_string());
            return Ok((true, Some("基準の数（稼働直など）は作業実績から数えるので、データを作業実績にしました".to_string())));
        }
        if self.ex_weight().is_empty() && arr(&x.body["measures"]).iter().any(|m| m["column"] == "") {
            return Err("数の列（重量など）が無いので、この見本は組めません".into());
        }
        self.p["visual"] = json!(x.visual);
        self.p["sort"] = json!(x.sort);
        self.p["top"] = json!(0);
        self.p["period"] = x.period.clone();
        if let (Some(b), Some(add)) = (self.p["body"].as_object_mut(), x.body.as_object()) {
            for (k, v) in add {
                b.insert(k.clone(), v.clone());
            }
            b.insert("sub".into(), json!(false));
        }
        let cur = s(&self.p, "title").to_string();
        if cur.trim().is_empty() || xs.iter().any(|y| y.title == cur) || cur == auto_title(&self.p, sources) {
            self.p["title"] = json!(x.title);
        }
        Ok((false, None))
    }

    /// いまの組み方（fitInfo）。
    pub fn fit_info(&self) -> super::visual::Fit {
        if self.is_link() {
            return self.link_fit();
        }
        let b = self.body();
        let rows = arr(&b["rows"]);
        let lots = [json!({"agg": if self.list { "count" } else { "lots" }})];
        let ms = if arr(&b["measures"]).is_empty() { &lots[..] } else { arr(&b["measures"]) };
        let r0 = rows.first();
        super::visual::Fit {
            rows: rows.len(),
            cols: arr(&b["cols"]).len(),
            meas: ms.len(),
            num_meas: ms.iter().filter(|m| self.is_num(s(m, "column"))).count(),
            add_meas: ms.iter().filter(|m| ADDITIVE.contains(&s(m, "agg"))).count(),
            additive: ADDITIVE.contains(&s(&ms[0], "agg")),
            time: r0.is_some_and(is_time_dim),
            month: r0.is_some_and(is_month_dim),
            work: s(&self.p, "source") == "work",
            bin: r0.is_some_and(|d| s(d, "part") == "bin"),
        }
    }

    /// ③ 形の見せる値（合わせるデータ・まとまりの札では出さない: 形は全体で決める）。
    pub fn vis_vm(&self) -> Option<super::visual::Vis> {
        self.side.is_none().then(|| super::visual::vis(self.visual(), &self.fit_info(), self.is_ops(), self.form_open))
    }

    /// 形を選ぶ（setVisual）→（カラムを読み直すか・知らせ）。行の段が要る形は向く段を 1 つ入れ、数の値が要る形は数のカラムの平均を足す。
    pub fn set_visual(&mut self, k: &str) -> (bool, Option<String>) {
        if k == "board" {
            if self.is_link() {
                self.unlink();
            }
            let msg = self.board_begin();
            return (self.stale(), msg);
        }
        if self.is_board() {
            // 1 つ目のまとまりの組みで、ふつうのパネルに戻してから
            let said = self.board_end();
            if self.stale() {
                // 足りない値・段はカラムから選ぶので、読み終えてから替える
                self.pending_vis = Some(k.to_string());
                return (true, said);
            }
            let (reload, msg) = self.set_visual(k);
            return (reload, msg.or(said));
        }
        // 設備の実力は長期推移の「見るもの」の 1 つ（値・割る数・行の段をそろえる）
        if k == "capacity" {
            return self.set_lt_kind(super::long::CAP[super::long::Opts::of(&self.p["fmt"]).per].0);
        }
        if k == "longterm" && self.visual() == "capacity" {
            return self.set_lt_kind("sum");
        }
        if OPS_KINDS.contains(&k) {
            let was = self.is_link();
            if was {
                self.unlink();
            }
            // 稼働を見る形: 作業実績（作業開始と作業終了）で数える。ガント・ロットの流れは期間が要る（無ければ前日）
            let mut msg = None;
            let reload = was || s(&self.p, "source") != "work";
            let move_src = s(&self.p, "source") != "work";
            let p = &mut self.p;
            p["visual"] = json!(k);
            if !p["ops"].is_object() {
                p["ops"] = json!({});
            }
            if move_src {
                p["source"] = json!("work");
                p["filters"] = json!([]);
                p["search"] = json!("");
                if let Some(o) = p.as_object_mut() {
                    o.remove("equip");
                    o.remove("calc");
                }
                msg = Some("稼働は作業実績から数えるので、データを作業実績にしました".to_string());
            }
            if k != "abc" && !truthy(&p["period"]["kind"]) {
                p["period"] = json!({"column": "@workday", "kind": "yesterday", "n": 7});
            }
            if let Some(o) = p.as_object_mut() {
                o.remove("egroup");
                o.remove("esplit");
            }
            if reload {
                self.fields = None;
                self.err.clear();
            }
            return (reload, msg);
        }
        self.p["visual"] = json!(k);
        if self.is_link() {
            // 行・値は合わせるデータの軸と値
            self.p["body"]["grand"] = json!(k == "none" || k == "kpi");
            return (false, None);
        }
        let mut msg = None;
        if k == "slicer" {
            // スライサーは行の段 1 つ（その列の値の札）
            self.p["body"]["cols"] = json!([]);
            self.list_mut("rows").truncate(1);
        }
        if k != "kpi" && k != "none" && arr(&self.body()["rows"]).is_empty() {
            // 行の段が要る形: 向く段を 1 つ入れる（時の形は作業日か最初の日付の列・ほかは設備か種類の少ない列。スライサーは種類の少ない列を先に）
            let sp: Vec<&str> = self.special().iter().map(|x| s(x, "column")).collect();
            let fs = self.all_fields();
            let mut few: Vec<&Value> = fs
                .iter()
                .filter(|f| !truthy(&f["numeric"]) && !truthy(&f["date"]) && (2..=30).contains(&f["kinds"].as_i64().unwrap_or(0)))
                .collect();
            few.sort_by_key(|f| f["kinds"].as_i64().unwrap_or(0));
            let few = few.first().map(|f| s(f, "column"));
            let equip = sp.contains(&"@equip").then_some("@equip");
            let pick = if k == "slicer" {
                few.or(equip)
            } else if matches!(k, "time" | "longterm" | "line" | "area" | "stackarea" | "control" | "xbar") {
                if sp.contains(&"@workday") {
                    Some("@workday")
                } else {
                    fs.iter().find(|f| truthy(&f["date"])).map(|f| s(f, "column"))
                }
            } else {
                equip.or(few)
            };
            if let Some(c) = pick.map(str::to_string) {
                let d = json!({"column": c, "part": self.default_part(&c)});
                msg = Some(format!("この形には行の段が要るので「{}」を入れました", dim_label(&d)));
                self.p["body"]["rows"] = json!([d]);
            }
        }
        if k == "longterm" {
            // 長期推移: 日付の段は年月に。期間が無ければ直近 3 年（今年を含む）
            let rows = self.list_mut("rows");
            if let Some(r0) = rows.first_mut() {
                if s(r0, "column") != "@workday" && s(r0, "part") == "date" {
                    r0["part"] = json!("ym");
                }
            }
            let r0 = rows.first().cloned();
            if let Some(r0) = r0.filter(is_month_dim) {
                if !truthy(&self.p["period"]["kind"]) {
                    self.p["period"] = json!({"column": s(&r0, "column"), "kind": "years", "n": 3});
                    msg = Some("長期推移の期間を「直近 3 年（今年を含む）」にしました（条件の期間で替えられます）".into());
                }
            }
        }
        // 値の数のカラムが要る形（箱ひげ・バイオリン・X̄-R は 1 つ、散布図・45度線は 2 つ、バブルは 3 つ）: 足りなければ数のカラムの平均を入れる
        let need = match k {
            "box" | "violin" | "xbar" => 1,
            "scatter" | "diag45" => 2,
            "bubble" => 3,
            _ => 0,
        };
        let have: Vec<Value> = arr(&self.body()["measures"]).iter().filter(|m| self.is_num(s(m, "column"))).cloned().collect();
        if have.len() < need {
            let add: Vec<Value> = self
                .all_fields()
                .iter()
                .filter(|f| truthy(&f["numeric"]) && !truthy(&f["error"]))
                .map(|f| s(f, "column"))
                .filter(|c| !have.iter().any(|m| s(m, "column") == *c))
                .take(need - have.len())
                .map(|c| json!({"agg": "avg", "column": c}))
                .collect();
            msg = Some(if add.is_empty() {
                format!("この形には数のカラムの値が {need} つ要ります")
            } else {
                let names: Vec<String> = add.iter().map(meas_head).collect();
                let ms: Vec<Value> = have.into_iter().chain(add).take(MAX_MEASURES).collect();
                self.p["body"]["measures"] = Value::Array(ms);
                format!("この形には数の値が {need} つ要るので「{}」を入れました（値の札で替えられます）", names.join("」「"))
            });
        }
        self.p["body"]["grand"] = json!(k == "none" || k == "kpi");
        (false, msg)
    }
}

/// 足し上げる集計（ADDITIVE: 件数・ロット数・合計・n）
pub(super) const ADDITIVE: [&str; 4] = ["count", "lots", "sum", "n"];

/// 年月の段か（C.isMonthDim: 作業日は年でなければ・日付の列は年月か年月日）。
pub fn is_month_dim(d: &Value) -> bool {
    if s(d, "column") == "@workday" {
        s(d, "part") != "year"
    } else {
        matches!(s(d, "part"), "ym" | "date")
    }
}

/// today（YYYY-MM-DD）から back 日前の日（isoBack）。
pub fn iso_back(today: &str, back: i64) -> String {
    let d: Vec<i64> = today.split('-').filter_map(|x| x.parse().ok()).collect();
    if d.len() != 3 {
        return today.to_string();
    }
    // 1970-01-01 からの日の数で引く（グレゴリオ暦）
    let days = |y: i64, m: i64, dd: i64| {
        let (y, m) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let doy = (153 * m + 2) / 5 + dd - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146097 + doe - 719468
    };
    let z = days(d[0], d[1], d[2]) - back + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let dd = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{dd:02}")
}

/// 段の名前（dimLabel）。
pub fn dim_label(d: &Value) -> String {
    match s(d, "column") {
        "@equip" => "設備".into(),
        "@egroup" => "設備グループ".into(),
        "@workday" => "作業日".into(),
        "@shift" => "直".into(),
        c => c.to_string(),
    }
}

fn agg_name(k: &str) -> &'static str {
    AGGS.iter().find(|a| a.0 == k).map(|a| a.1).unwrap_or(AGGS[0].1)
}

pub fn show_name(k: &str) -> &'static str {
    SHOWS.iter().find(|x| x.0 == k && !x.1.is_empty()).map(|x| x.1).unwrap_or("")
}

/// 値の名前（measLabel: 件数・ロット数・〇〇の平均・〇〇の90%点（累計）・計算は［式］・割る数は ÷名前）。
pub fn meas_label(m: &Value) -> String {
    let show = if truthy(&m["show"]) { format!("（{}）", show_name(s(m, "show"))) } else { String::new() };
    let per = s(m, "per");
    let calc = format!(
        "{}{}",
        if truthy(&m["expr"]) {
            // 計算の見せ方（exprText: ÷1000 → 値÷1000）
            lotscope_core::num_expr::show_text(s(m, "expr"))
        } else if !per.is_empty() {
            "値".into()
        } else {
            String::new()
        },
        if per.is_empty() { String::new() } else { format!("÷{per}") }
    );
    let ex = if calc.is_empty() { String::new() } else { format!("［{calc}］") };
    match s(m, "agg") {
        "base" => format!("{}{show}{ex}", s(m, "base")),
        "count" => format!("件数{show}{ex}"),
        "lots" => format!("ロット数{show}{ex}"),
        "pct" => format!("{}の{}%点{show}{ex}", s(m, "column"), m["p"].as_f64().filter(|x| *x != 0.).unwrap_or(90.)),
        a => format!("{}の{}{show}{ex}", s(m, "column"), agg_name(a)),
    }
}

/// 値の見出し（headName → measHead: 役割のある値は名前・式を隠す値は割った値の見出し）。
pub fn meas_head(m: &Value) -> String {
    if !m["role"].is_null() && truthy(&m["name"]) {
        return s(m, "name").to_string();
    }
    if truthy(&m["hideExpr"]) && truthy(&m["per"]) {
        let mut b = m.clone();
        for k in ["expr", "per", "show"] {
            b.as_object_mut().map(|o| o.remove(k));
        }
        let subj = if s(m, "agg") == "sum" { s(m, "column").to_string() } else { meas_label(&b) };
        let show = if truthy(&m["show"]) { format!("（{}）", show_name(s(m, "show"))) } else { String::new() };
        let ut = match &m["utext"] {
            Value::String(t) if t.contains('/') => t.clone(),
            _ => format!("÷{}", s(m, "per")),
        };
        return format!("{subj}（{ut}）{show}");
    }
    if truthy(&m["hideExpr"]) {
        let mut b = m.clone();
        b.as_object_mut().map(|o| o.remove("expr"));
        return meas_label(&b);
    }
    meas_label(m)
}

/// 期間の言葉（perName: 日付で決めた 10/1〜10/15・直近 n 日 など）。
pub fn per_name(pr: &Value) -> String {
    if s(pr, "kind").is_empty() {
        return String::new();
    }
    if s(pr, "kind") == "range" {
        let md = |t: &str| {
            let d: Vec<&str> = t.get(..10).unwrap_or("").split('-').collect();
            match (d.len(), d.get(1).and_then(|x| x.parse::<u32>().ok()), d.get(2).and_then(|x| x.parse::<u32>().ok())) {
                (3, Some(m), Some(dd)) => format!("{m}/{dd}"),
                _ => String::new(),
            }
        };
        let mut v: Vec<String> = Vec::new();
        for x in [md(s(pr, "from")), md(s(pr, "to"))] {
            if !x.is_empty() && !v.contains(&x) {
                v.push(x);
            }
        }
        return if v.is_empty() { "日付で決める".into() } else { v.join("〜") };
    }
    super::dfilter::period_word(pr)
}

/// 題が空のときの名前（autoTitle。パネルの見出しにも同じ物）。sources はデータの一覧（名前を引く）。
pub fn auto_title(x: &Value, sources: &[Value]) -> String {
    let src_name = |k: &str| sources.iter().find(|y| s(y, "key") == k).map(|y| s(y, "name").to_string()).unwrap_or_default();
    let pr = if truthy(&x["period"]["kind"]) { format!("{}の", per_name(&x["period"])) } else { String::new() };
    let list = |v: &Value| arr(v).iter().filter_map(Value::as_str).filter(|t| !t.is_empty()).map(str::to_string).collect::<Vec<_>>();
    let sides = arr(&x["link"]["sides"]);
    if !sides.is_empty() {
        let role = |r: &str| match r {
            "target" => "目標",
            "actual" => "実績",
            _ => "",
        };
        let head = if sides[0]["key"].is_object() { format!("{}ごとの", dim_label(&sides[0]["key"])) } else { String::new() };
        let calcs = arr(&x["link"]["calcs"]);
        if !calcs.is_empty() {
            return format!("{head}{}", calcs.iter().map(|c| s(c, "name")).collect::<Vec<_>>().join("・"));
        }
        let names: Vec<String> = sides
            .iter()
            .map(|y| {
                if truthy(&y["role"]) {
                    role(s(y, "role")).to_string()
                } else if truthy(&y["title"]) {
                    s(y, "title").to_string()
                } else {
                    let n = src_name(s(y, "source"));
                    if n.is_empty() {
                        "データ".into()
                    } else {
                        n
                    }
                }
            })
            .collect();
        return format!("{head}{}", names.join("と"));
    }
    match s(x, "visual") {
        // 見る範囲（ops.win）を決めたガントは、題に期間の日を言わない
        "gantt" => {
            let win = truthy(&x["ops"]["win"]);
            return format!("{}設備の稼働と稼働率", if win { "" } else { pr.as_str() });
        }
        "abc" => {
            let c = super::opstab::cls(x);
            return format!("{}ABC 分析と換算係数", if c.is_empty() { "品種の".into() } else { format!("{}の", c.join(" × ")) });
        }
        "lotgantt" => {
            let k = list(&x["ops"]["keys"]);
            let key = if k.is_empty() { "ロット".to_string() } else { k.join(" × ") };
            return if s(&x["ops"], "view") == "steps" {
                format!("選んだロットの工程表（{pr}{key}）")
            } else {
                format!("{pr}{key}ごとの流れ")
            };
        }
        "slicer" => {
            return match arr(&x["body"]["rows"]).first() {
                Some(d) => format!("{}で絞る", dim_label(d)),
                None => "列の値で絞る".into(),
            }
        }
        "board" => {
            let gs = arr(&x["groups"]);
            if gs.is_empty() {
                return "合わせた表".into();
            }
            let rows = if x["rows"].is_object() { dim_label(&x["rows"]) } else { "設備".into() };
            let names: Vec<String> = gs.iter().map(|g| super::board::group_title(g, None)).collect();
            return format!("{rows}ごとの{}", names.join("と"));
        }
        _ => {}
    }
    let b = &x["body"];
    let ms: Vec<String> = arr(&b["measures"]).iter().map(meas_head).collect();
    let ms = if ms.is_empty() { "ロット数".to_string() } else { ms.join("・") };
    let rows = arr(&b["rows"]);
    if rows.is_empty() {
        let src = src_name(s(x, "source"));
        return format!("{pr}{}{ms}", if src.is_empty() { String::new() } else { format!("{src}の") });
    }
    let cols = arr(&b["cols"]);
    let by = if cols.is_empty() { String::new() } else { format!("{}別の", cols.iter().map(dim_label).collect::<Vec<_>>().join("・")) };
    format!("{pr}{}ごとの{by}{ms}", rows.iter().map(dim_label).collect::<Vec<_>>().join("・"))
}

/* ---- 見せる値 ---- */

/// 中身のタブ（.de-ptab: 鍵・名前・選んでいるか・既定から変えている印）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Tab {
    pub key: String,
    pub name: String,
    pub on: bool,
    pub dot: bool,
}

/// カラムの欄の 1 行（.pv-f）。btns は 行・列・値 の札（無い所は None。on は押した形）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FRow {
    pub key: String,
    pub name: String,
    pub sub: String,
    pub special: bool,
    pub used: bool,
    pub off: bool,
    pub btns: [Option<bool>; 3],
    /// 計算列の 2 段目（式と種類）
    pub fx: Option<FxLine>,
    /// 稼働の形の札の字（［色］。btns の 3 つ目の印）
    pub word: Option<&'static str>,
}

/// 計算列のまとまりを畳むかの PC の覚え（{dash: 真偽}。一覧の集計表と同じ名前）
pub const FX_KEY: &str = "tpa.calcfold.v1";

/// 計算列のまとまりを畳んでいるか。
pub fn fx_folded(ui_state: &Value, at: &str) -> bool {
    super::tabs::memo(ui_state, FX_KEY)[at] == json!(true)
}

/// 畳む／開くを替えた後の覚え（ほかの画面の分は残す）。
pub fn fx_fold(ui_state: &Value, at: &str) -> Value {
    let mut m = super::tabs::memo(ui_state, FX_KEY);
    if !m.is_object() {
        m = json!({});
    }
    m[at] = json!(m[at] != json!(true));
    m
}

/// 計算列のまとまりの見出し（.fx-head: 使える列の数・読めない列の数・畳んでいるか）。
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct FxHead {
    pub n: usize,
    pub bad: usize,
    pub folded: bool,
}

impl FxHead {
    /// 添え書き（畳んでいるときは、何列を畳んでいるかだけ）。
    pub fn sub(&self, word: &str) -> String {
        if self.folded {
            format!("{} 列を畳んでいます", self.n + self.bad)
        } else {
            word.into()
        }
    }
}

/// 計算列の札の 2 段目（.fx-l）。mine はこのパネルで作った列。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FxLine {
    pub formula: String,
    pub kind: String,
    pub bad: bool,
    pub mine: bool,
}

impl FxLine {
    /// 読めない式を直す口の字（このパネルの列はここで直せる）。
    pub fn fix(&self) -> &'static str {
        if self.mine {
            "ここで直す ›"
        } else {
            "表示列で直す ›"
        }
    }
}

/// カラムの欄（読んでいる・読めない・札の並び〈計算列の見出し・元の列の見出しの所〉・当たる物が無い）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum Fields {
    Wait,
    Err(String),
    Rows { rows: Vec<FRow>, fx: Option<FxHead>, fx_at: usize, raw_at: Option<usize>, hint: String },
}

/// 段の見出し（.de-step: 番号・名前・添え書き）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Step {
    /// どの段か（0 データ・1 数え方・2 形・3 置き方）
    pub at: usize,
    pub no: usize,
    pub name: String,
    pub small: String,
}

/// 文の行・列の札（.pv-chip.r・.c: 名前・まとめ方の字〈選べるときだけ〉）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Chip {
    pub name: String,
    pub part: Option<String>,
}

/// 文の値の札（.pv-chip.v: 名前・集計のしかた〈選べるときだけ〉・表し方の字〈そのままは「表し方」〉）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct VChip {
    /// 値の番号（出さない札〈実力の割る数〉があると、並びの番号と違う）
    pub i: usize,
    pub name: String,
    pub agg: Option<String>,
    pub show: String,
    pub base: bool,
    /// 決める数の欄（p%点は p・Cpk は 下限・上限。字は打つ欄が持つ）
    pub par: Vec<&'static str>,
}

/// ② の文（全体の〈数字〉か、行・列・値の札と入れ替え・小計の切り替え）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Sent {
    /// 合わせるデータの文（［軸］ごとの［値］を合わせる。入れ替え・列の段・値の × は無い）
    pub side: bool,
    /// 合わせた表のまとまりの文（行の段は表全体の物で動かせない。入れ替え・値の × は無い）
    pub group: bool,
    pub kpi: bool,
    pub rows: Vec<Chip>,
    pub cols: Vec<Chip>,
    pub vals: Vec<VChip>,
    pub swap: bool,
    pub add_base: bool,
    pub sub: Option<(String, bool)>,
}

/// 期間の行（種類の字・数と単位・日付で決めるのから／まで・絞る日付の列の選び）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Period {
    pub kind: String,
    pub name: String,
    pub n: Option<(i64, String)>,
    pub range: Option<(String, String)>,
    pub col: Option<(String, Vec<(String, String)>)>,
}

/// 組む所の見せる値。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Vm {
    pub w: f32,
    pub fw: f32,
    pub title: String,
    pub placeholder: String,
    pub tabs: Vec<Tab>,
    pub pane: String,
    pub fields: Option<Fields>,
    pub steps: Vec<Step>,
    /// ① 数える物（1 つのデータか）とデータの選び（鍵・名前・置き場が無い）・いまのデータ・作業日の数え方
    pub link: super::linkedit::Vm,
    /// 合わせた表（表全体の行・並びか、まとまりの見せ方と足。行の並びはいまの答えから `screen` が入れる）
    pub board: super::boardedit::Vm,
    pub sources: Vec<(String, String, bool)>,
    pub source: String,
    pub basis: Option<String>,
    pub sent: Option<Sent>,
    pub period: Option<Period>,
    /// 条件の札（列・要約）
    pub conds: Vec<(String, String)>,
    pub sort: Option<(String, i64)>,
    pub slice: Option<bool>,
    pub sel: Option<String>,
    /// 選ぶ欄ごとの、いちばん長い選びが切れない幅（今の画面の select は選びの最長に合わせて広がる）。`sel_widths` が入れる
    pub sel_w: std::collections::BTreeMap<String, f32>,
    /// 何の推移を見るか（② の頭。長期推移・設備の実力のとき。このとき見本は出さない）
    pub lt: Option<super::ltkind::LtCtl>,
    /// 見本から組む（② の頭。開いているかは PC の覚え: `screen` が入れる）
    pub examples: Option<Examples>,
    /// 値の計算の段と、割る数・基準の数の面（答え・覚え・作った数から `screen` が入れる）
    pub band: Option<super::pcalc::Band>,
    pub per_pop: Option<super::pcalc::PopVm>,
    /// このパネルだけの列を作る・直す面
    pub calc: Option<super::fcalc::CalcVm>,
    /// ③ 形（いまの形・向く形・すべての形。合わせた表・別のデータと合わせる組みは無い）
    pub vis: Option<super::visual::Vis>,
    /// デザインのタブ（テーマ・見せ方・数字の形・スタイル・色の組。開いているときだけ）
    pub design: Option<super::look::Design>,
    /// 書式のタブ（表示形式・配置と字。開いているときだけ。見本の数は答えから `screen` が入れる）
    pub fmt: Option<super::fmttab::FmtTab>,
    /// ④ 置き方（数字のパネルの値の並べ方と期間・元の置き場の見本。知らせは組んでいるパネルを描いた大きさから `screen` が入れる）
    pub klay: Option<super::kpilay::KLay>,
    /// ② の稼働の組み方（いまの答えから読めた例を出すので `screen` が入れる）
    pub ops: Option<super::opstab::Ops>,
    /// ① の設備の欄（設備の選び・並び・出し方。元の設備グループのマスタから `screen` が入れる）
    pub equip: super::esplit::EqVm,
}

fn field_sub(f: &Value) -> String {
    let kinds = f["kinds"].as_i64().unwrap_or(0);
    let kind = if truthy(&f["date"]) {
        "日付".to_string()
    } else if truthy(&f["numeric"]) {
        if truthy(&f["many"]) {
            "数".into()
        } else {
            format!("数 · {kinds} 種類")
        }
    } else if truthy(&f["many"]) {
        "1,000 種類以上".into()
    } else if truthy(&f["blankOnly"]) {
        "空欄だけ".into()
    } else {
        format!("{kinds} 種類")
    };
    kind
}

impl Compose {
    /// カラムの欄（fieldsBody）。
    /// 描いているカラムの名前と、名前の横の印の幅（計算列の ƒx 22 と、自分で作った列の ✎ 20。間 6 ずつ。「⇔ 名前に合わせる」が測る。今の画面の #deFields .pv-f > span > b）。
    pub fn field_names(&self, folded: bool) -> Vec<(String, f32)> {
        match self.fields_vm(folded) {
            Fields::Rows { rows, .. } => rows.into_iter().map(|r| (r.name, r.fx.map_or(0., |x| if x.mine { 54. } else { 28. }))).collect(),
            _ => Vec::new(),
        }
    }

    /// カラムの欄の中身。folded は計算列のまとまりを畳んでいるか（PC の覚え）。
    pub fn fields_vm(&self, folded: bool) -> Fields {
        if !self.err.is_empty() {
            return Fields::Err(self.err.clone());
        }
        let Some(fd) = &self.fields else { return Fields::Wait };
        if self.is_ops() {
            return super::opstab::fields(self);
        }
        let b = self.body();
        // 合わせるデータには列の段が無く、まとまりの行の段は表全体で決める
        let (side, group) = (self.in_side(), self.in_group());
        let used = |c: &str| {
            if arr(&b["rows"]).iter().any(|d| s(d, "column") == c) {
                "rows"
            } else if arr(&b["cols"]).iter().any(|d| s(d, "column") == c) {
                "cols"
            } else {
                ""
            }
        };
        let meas = |agg: &str| arr(&b["measures"]).iter().any(|m| s(m, "agg") == agg && s(m, "column").is_empty());
        let ql = self.q.trim().to_lowercase();
        let hit = |n: &str| ql.is_empty() || n.to_lowercase().contains(&ql);
        let mut rows = Vec::new();
        // 一覧の作業実績は、作業日・直・ロット数・件数を 1 組で探す（今の画面と同じ）
        let work = s(self.t(), "source") == "work";
        let set = |n: &str| if self.list && work { hit("作業日 直 ロット数 件数") } else { hit(n) };
        for x in arr(&fd["special"]).iter().filter(|x| set(s(x, "name"))) {
            let u = used(s(x, "column"));
            rows.push(FRow {
                key: s(x, "column").into(),
                name: s(x, "name").into(),
                // 括弧の中（どこで決めるか）は、今の画面では指を乗せたとき
                sub: s(x, "hint").split('（').next().unwrap_or_default().into(),
                special: true,
                used: !u.is_empty(),
                off: false,
                btns: [(!group).then_some(u == "rows"), (!side).then_some(u == "cols"), None],
                fx: None,
                word: None,
            });
        }
        if set("ロット数 件数") {
            let lots = match (work, self.list) {
                (true, true) => "重複の無い作業開始",
                (true, false) => "作業開始が同じ行は 1 本",
                _ => "重複の無いロット番号",
            };
            for (key, name, sub, agg) in [("@lots", "ロット数", lots, "lots"), ("@count", "件数", "行の数", "count")] {
                rows.push(FRow {
                    key: key.into(),
                    name: name.into(),
                    sub: sub.into(),
                    special: true,
                    used: meas(agg),
                    off: false,
                    btns: [None, None, Some(meas(agg))],
                    fx: None,
                    word: None,
                });
            }
        }
        let label = |f: &Value| if self.list { s(f, "label") } else { s(f, "column") }.to_string();
        let shown: Vec<&Value> = arr(&fd["fields"]).iter().filter(|f| hit(s(f, "column")) || hit(&label(f))).collect();
        let mut calcs: Vec<&Value> = shown.iter().copied().filter(|f| truthy(&f["calc"])).collect();
        calcs.sort_by_key(|f| truthy(&f["error"]));
        let field_row = |f: &Value| {
            let c = s(f, "column");
            let u = used(c);
            let any_val = arr(&b["measures"]).iter().any(|m| s(m, "column") == c);
            let off = truthy(&f["error"]);
            let calc = &self.t()["calc"];
            let mine = arr(&calc["own"]).iter().any(|n| n.as_str() == Some(c));
            let fx = truthy(&f["calc"]).then(|| FxLine {
                formula: s(&calc["formulas"], c).into(),
                kind: format!("{}{}", if mine { "このパネルの式 · " } else { "" }, field_sub(f)),
                bad: off,
                mine,
            });
            FRow {
                key: c.into(),
                name: label(f),
                sub: if off { format!("{}（一覧の「表示列」で直す）", s(f, "error")) } else { field_sub(f) },
                special: false,
                used: !off && (!u.is_empty() || any_val),
                off,
                btns: if off {
                    [None, None, None]
                } else {
                    let val = !self.list || truthy(&f["numeric"]);
                    [(!group).then_some(u == "rows"), (!side).then_some(u == "cols"), val.then_some(any_val)]
                },
                fx,
                word: None,
            }
        };
        let fx_at = rows.len();
        let mut fx = None;
        let mut raw_at = None;
        if ql.is_empty() || !calcs.is_empty() {
            let ok = calcs.iter().filter(|f| !truthy(&f["error"])).count();
            let head = FxHead { n: ok, bad: calcs.len() - ok, folded };
            fx = Some(head);
            // 畳むのは計算列があるときだけ（無い表は、作る口の 1 行）
            if !folded {
                rows.extend(calcs.iter().map(|f| field_row(f)));
            }
            if shown.iter().any(|f| !truthy(&f["calc"])) {
                raw_at = Some(rows.len());
            }
        }
        rows.extend(shown.iter().filter(|f| !truthy(&f["calc"])).map(|f| field_row(f)));
        Fields::Rows { rows, fx, fx_at, raw_at, hint: String::new() }
    }

    /// ② の文（sentenceHtml。小計は表で行の段が 2 つ以上のとき）。
    pub(super) fn sent_vm(&self) -> Sent {
        let b = self.body();
        let dim = |role: &str| -> Vec<Chip> {
            arr(&b[role])
                .iter()
                .map(|d| {
                    let ps = self.parts_of(s(d, "column"));
                    let sel = ps.len() > 1 || s(d, "column") == "@egroup";
                    Chip { name: dim_label(d), part: sel.then(|| part_name(s(d, "column"), s(d, "part"))) }
                })
                .collect()
        };
        // 実力の割る数（基準の数）は「見るもの」が決めるので、文に出さない
        let lt = super::ltkind::kind(&self.p).is_some();
        let vals = arr(&b["measures"])
            .iter()
            .enumerate()
            .filter(|(_, m)| !lt || s(m, "agg") != "base")
            .map(|(i, m)| {
                let agg = s(m, "agg");
                let base = agg == "base";
                VChip {
                    i,
                    name: match agg {
                        "count" => "件数".into(),
                        "lots" => "ロット数".into(),
                        "base" => s(m, "base").into(),
                        _ => s(m, "column").into(),
                    },
                    agg: (!matches!(agg, "count" | "lots" | "base")).then(|| agg_name(agg).to_string()),
                    show: match s(m, "show") {
                        // 一覧の集計表には表し方が無い
                        _ if self.list => String::new(),
                        "" => "表し方".into(),
                        k => show_name(k).to_string(),
                    },
                    base,
                    par: match agg {
                        "pct" => vec!["p"],
                        "cpk" => vec!["下限", "上限"],
                        _ => vec![],
                    },
                }
            })
            .collect();
        let rows = dim("rows");
        let (side, group) = (self.in_side(), self.in_group());
        let sub = (self.visual() == "none" && rows.len() > 1).then(|| (format!("{}ごとの小計を出す", rows[0].name), truthy(&b["sub"])));
        let sub = sub.filter(|_| !self.is_link());
        Sent {
            side,
            group,
            kpi: s(self.t(), "visual") == "kpi",
            rows,
            cols: dim("cols"),
            vals,
            swap: !arr(&b["cols"]).is_empty(),
            add_base: !lt && !side && !group,
            sub,
        }
    }

    /// 期間の行（condHtml の期間）。
    fn period_vm(&self) -> Period {
        let pr = &self.t()["period"];
        let kind = s(pr, "kind").to_string();
        let name = periods().into_iter().find(|x| x.0 == kind).map(|x| x.1).unwrap_or_default();
        let n = super::dfilter::period_unit(&kind).map(|(u, _, _)| (super::dfilter::period_n(pr), u.to_string()));
        let range = (kind == "range").then(|| (s(pr, "from").to_string(), s(pr, "to").to_string()));
        let col = (!kind.is_empty()).then(|| {
            let mut dates: Vec<(String, String)> = Vec::new();
            if self.special().iter().any(|x| s(x, "column") == "@workday") {
                dates.push(("@workday".into(), "作業日（勤務体系で決めた日）".into()));
            }
            dates.extend(self.all_fields().iter().filter(|f| truthy(&f["date"])).map(|f| (s(f, "column").into(), s(f, "column").into())));
            (s(pr, "column").to_string(), dates)
        });
        Period { kind, name, n, range, col }
    }

    /// 見せる値。sources はデータの一覧（/api/dashboard/sources の items）。
    /// size: 描く (組む所の幅, カラムの欄の幅)（`width`）。
    pub fn vm(&self, sources: &[Value], size: (f32, f32)) -> Vm {
        let (w, fw) = size;
        let plain = self.plain();
        // データ・期間・条件・連動は、稼働の形でも同じ欄
        let side = self.side.is_some();
        let whole = self.is_whole();
        let open = plain || side || super::opstab::ported(&self.p);
        let fm = &self.p["fmt"];
        let design_keys = ["style", "palette", "pcolors"];
        let frame = if truthy(&self.p["frame"]) {
            s(&self.p, "frame")
        } else if truthy(&self.p["emph"]) {
            "emph"
        } else {
            "card"
        };
        let fm_keys: Vec<&String> = fm.as_object().map(|o| o.keys().collect()).unwrap_or_default();
        let mut tabs = vec![
            ("data", "データと数え方", false),
            ("design", "デザイン", frame != "card" || design_keys.iter().any(|k| !fm[*k].is_null())),
        ];
        if self.in_side() {
            tabs.truncate(1); // デザインと書式は、合わせた全体で決める
        } else if side {
            // まとまりのデザインは見せ方と色（パネルの枠と書式は、表全体で決める）
            tabs[1].2 = !matches!(s(&self.p["groups"][self.side_at().unwrap_or(0)], "look"), "" | "num");
        } else if !self.is_ops() {
            tabs.push(("fmt", "書式", fm_keys.iter().any(|k| !design_keys.contains(&k.as_str()) && *k != "kpi" && *k != "target")));
        }
        let pane = if tabs.iter().any(|t| t.0 == self.pane) { self.pane.clone() } else { "data".into() };
        let tabs = tabs.into_iter().map(|(k, n, dot)| Tab { key: k.into(), name: n.into(), on: k == pane, dot }).collect();
        let kpi_on = plain && self.visual() == "kpi" && !matches!(s(fm, "kpi"), "bar" | "gauge");
        // 合わせたデータの「全体」は ① を合わせ方（計算する組みは データと計算）にし ② を出さない。データの札は ③ を出さない（形は全体で決める）
        let mut steps = vec![(0, "データ", "何を数えるか"), (1, "数え方", "行・列・値・期間・条件"), (2, "形", "どう描くか")];
        if self.is_board() {
            // 合わせた表は番号の段を出さない（形・行・並びか、データ・列・値・条件だけ）
            steps.clear();
        } else if whole {
            let first = if self.calc_on() {
                (0, "データと計算", "違うデータの数を同じ軸でそろえ、率などを出す")
            } else {
                (0, "合わせ方", "データ・役割・軸・作り方")
            };
            steps = vec![first, steps[2]];
        } else if side {
            steps.pop();
        }
        if kpi_on {
            steps.push((3, "置き方", "数字のパネルの値と期間の置き場（見本を押すとパネルがその形に）"));
        }
        let steps =
            steps.into_iter().enumerate().map(|(i, (at, n, sm))| Step { at, no: i + 1, name: n.into(), small: sm.into() }).collect();
        let src = s(self.t(), "source").to_string();
        let design = (pane == "design" && !side).then(|| super::look::design(&self.p, self.chartish()));
        Vm {
            w,
            fw,
            title: s(&self.p, "title").into(),
            placeholder: auto_title(&self.p, sources),
            tabs,
            pane,
            fields: open.then(|| self.fields_vm(false)),
            steps,
            link: Default::default(),
            board: Default::default(),
            sources: sources
                .iter()
                .map(|x| {
                    let place = truthy(&x["place"]);
                    (s(x, "key").into(), format!("{}{}", s(x, "name"), if place { "" } else { "（場所が未設定）" }), !place)
                })
                .collect(),
            basis: (open && src == "work").then(|| if s(self.t(), "basis") == "cal" { "太陽暦" } else { "現場歴" }.to_string()),
            source: src,
            sent: (plain || side).then(|| self.sent_vm()),
            period: open.then(|| self.period_vm()),
            conds: if open {
                super::vfilter::by_column(&self.t()["filters"])
                    .iter()
                    .map(|(c, fs)| {
                        let t = super::vfilter::col_text(c, fs);
                        (c.clone(), t.chars().skip(c.chars().count() + 1).collect())
                    })
                    .collect()
            } else {
                Vec::new()
            },
            sort: (plain && self.visual() != "kpi").then(|| (s(&self.p, "sort").to_string(), self.p["top"].as_i64().unwrap_or(0))),
            slice: ((open || self.is_board()) && !side).then(|| !truthy(&self.p["noslice"])),
            sel: self.sel.clone(),
            sel_w: Default::default(),
            lt: if plain { self.lt_vm() } else { None },
            examples: None,
            band: None,
            per_pop: None,
            calc: None,
            vis: self.vis_vm(),
            design,
            fmt: None,
            klay: None,
            ops: None,
            equip: Default::default(),
        }
    }
}

/// 選ぶ欄の選び（開いている欄の名前 → 選び〈値・字・押せない・まとまりの見出し〉といまの値）。
/// 組む所の選ぶ欄（select_box: 字 13・左右の内 8・字と ▾ の間 6・▾・枠）。
pub const SELECTS: [&str; 8] = ["de-ltfy", "de-src", "de-basis", "de-pkind", "de-sort", "de-pcol", "de-egset", "de-egrest"];
const SEL_FS: f32 = 13.;
/// 絞る日付の列が 1 つも無いときの期間の列の札
pub const NO_DATE_COL: &str = "（日付の列がありません）";
const SEL_PAD: f32 = 8. * 2. + 6. + 9. + 2.;

/// 選ぶ欄ごとの、いちばん長い選びが切れない幅（字を測る `measure` は描く所の字体）。
pub fn sel_widths(
    c: &Compose,
    sources: &[Value],
    ans: Option<&Value>,
    measure: super::screen::Measure,
) -> std::collections::BTreeMap<String, f32> {
    SELECTS
        .iter()
        .chain(super::fmttab::SELECTS.iter())
        .chain(super::opstab::SELECTS.iter())
        .chain(super::boardedit::SELECTS.iter())
        .map(|n| {
            let list = opts(c, n, sources, ans).0;
            let empty = (list.is_empty() && *n == "de-pcol").then_some(NO_DATE_COL);
            let longest = list.iter().map(|o| o.1.as_str()).chain(empty).map(|t| measure(t, SEL_FS, false)).fold(0., f32::max);
            (n.to_string(), (longest + SEL_PAD).ceil())
        })
        .collect()
}

/// 選ぶ欄の 1 つの選び（鍵・名前・選べないか・見出しの組）。
pub type Opt = (String, String, bool, Option<String>);

pub fn opts(c: &Compose, name: &str, sources: &[Value], ans: Option<&Value>) -> (Vec<Opt>, String) {
    let b = c.body();
    let plain = |xs: Vec<(String, String)>| xs.into_iter().map(|(k, n)| (k, n, false, None)).collect::<Vec<_>>();
    match name {
        "de-src" => (
            sources.iter().map(|x| (s(x, "key").into(), s(x, "name").into(), !truthy(&x["place"]), None)).collect(),
            s(c.t(), "source").into(),
        ),
        "de-basis" => (
            plain(vec![("work".into(), "現場歴".into()), ("cal".into(), "太陽暦".into())]),
            if s(c.t(), "basis") == "cal" { "cal".into() } else { "work".into() },
        ),
        "de-ltfy" => {
            (plain((2..=12).map(|n| (n.to_string(), format!("{n} 月"))).collect()), super::long::Opts::of(&c.p["fmt"]).from.to_string())
        }
        "de-pkind" => (plain(periods()), s(&c.t()["period"], "kind").into()),
        "de-pcol" => (plain(c.period_vm().col.map(|x| x.1).unwrap_or_default()), s(&c.t()["period"], "column").into()),
        "de-sort" => (plain(SORTS.iter().map(|(k, n)| (k.to_string(), n.to_string())).collect()), s(&c.p, "sort").into()),
        // 設備グループのマスタのまとめ方（無ければ「まだありません」の 1 つ）・グループに入らない設備
        "de-egset" => (
            if c.eg_sets.is_empty() {
                plain(vec![(String::new(), "（設備グループがまだありません）".into())])
            } else {
                plain(c.eg_sets.iter().map(|x| (s(x, "name").to_string(), s(x, "name").to_string())).collect())
            },
            s(&c.p["egroup"], "set").into(),
        ),
        "de-egrest" => (
            plain(super::esplit::EG_RESTS.iter().map(|(k, n)| (k.to_string(), n.to_string())).collect()),
            match s(&c.p["egroup"], "rest") {
                "" => "keep".into(),
                r => r.into(),
            },
        ),
        // 条件を足す列（読めない列は外す・計算列は「（式）」）。選ぶと値で絞る面が開く（欄はいつも「＋ 列を選んで条件を足す…」）
        "de-fpick" => (
            plain(
                c.all_fields()
                    .iter()
                    .filter(|f| !truthy(&f["error"]))
                    .map(|f| (s(f, "column").into(), format!("{}{}", s(f, "column"), if truthy(&f["calc"]) { "（式）" } else { "" })))
                    .collect(),
            ),
            String::new(),
        ),
        n if n.starts_with("fb-") => match (super::fcalc::slot(n), &c.calc) {
            (Some(slot), Some(e)) => {
                (plain(super::fcalc::options(&e.spec, &slot, &c.calc_cols())), super::fcalc::get(&e.spec, &slot).into())
            }
            _ => (Vec::new(), String::new()),
        },
        _ => {
            if let Some((list, cur)) = c.link_opts(name, sources) {
                return (plain(list), cur);
            }
            if let Some(x) = super::opstab::opts(c, name, ans).or_else(|| c.board_opts(name)) {
                return x;
            }
            if let Some((list, cur)) = super::fmttab::opts(&c.p, name) {
                return (plain(list), cur);
            }
            if let Some(rest) = name.strip_prefix("de-part=") {
                let (role, i) = rest.split_once(':').unwrap_or(("", ""));
                let Some(d) = i.parse::<usize>().ok().and_then(|i| arr(&b[role]).get(i)) else { return (Vec::new(), String::new()) };
                let col = s(d, "column");
                return (plain(c.parts_of(col).iter().map(|k| (k.clone(), part_name(col, k))).collect()), s(d, "part").into());
            }
            if let Some(i) = name.strip_prefix("de-agg=").and_then(|i| i.parse::<usize>().ok()) {
                let Some(m) = arr(&b["measures"]).get(i) else { return (Vec::new(), String::new()) };
                let num = c.is_num(s(m, "column"));
                let mut v = Vec::new();
                for (g, gn) in AGG_GROUPS {
                    let most = if c.list { LIST_AGGS } else { AGGS.len() };
                    for a in AGGS[..most].iter().filter(|a| a.2 == g && (num || a.3)) {
                        v.push((a.0.to_string(), a.1.to_string(), false, (!c.list).then(|| gn.to_string())));
                    }
                }
                return (v, s(m, "agg").into());
            }
            if let Some(i) = name.strip_prefix("de-show=").and_then(|i| i.parse::<usize>().ok()) {
                let Some(m) = arr(&b["measures"]).get(i) else { return (Vec::new(), String::new()) };
                let v = SHOWS
                    .iter()
                    .filter(|x| !x.1.is_empty())
                    .map(|(k, n)| (k.to_string(), if k.is_empty() { "表し方" } else { n }.to_string()))
                    .collect();
                return (plain(v), s(m, "show").into());
            }
            (Vec::new(), String::new())
        }
    }
}

/// p の写しから、組んだ形の差（題・見せ方だけの差か）を見る: 問い合わせの組みが変わったか。
pub fn changed_ask(a: &Value, b: &Value) -> bool {
    let strip = |v: &Value| {
        let mut o: Map<String, Value> = v.as_object().cloned().unwrap_or_default();
        for k in ["title", "fmt", "frame", "emph", "x", "y", "w", "h"] {
            o.remove(k);
        }
        Value::Object(o)
    };
    strip(a) != strip(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fields() -> Value {
        json!({"special": [{"column": "@equip", "name": "設備", "hint": "h"}, {"column": "@egroup", "name": "設備グループ", "sets": ["ライン別"], "hint": "g"},
            {"column": "@workday", "name": "作業日", "hint": "w", "date": true}],
            "fields": [{"column": "重量", "numeric": true, "kinds": 120, "many": false}, {"column": "材質", "kinds": 3},
                {"column": "作業開始", "date": true, "kinds": 900}, {"column": "式A", "calc": true, "kinds": 2}]})
    }

    fn open() -> Compose {
        let mut c =
            Compose::open(&json!({"id": "p1", "visual": "kpi", "source": "work", "body": {"measures": [{"agg": "lots"}]}}), &[], false);
        c.fields = Some(fields());
        c
    }

    /// 形を選ぶ（setVisual）: 行の段が要る形は向く段を入れ、数の値が要る形は数のカラムの平均を足す（数でない値は外す。今の画面と同じ）。
    /// 稼働の形は期間（前日）を入れ、長期推移は直近 3 年。
    #[test]
    fn 形を選ぶと要る物を足す() {
        let mut c = open();
        let (reload, msg) = c.set_visual("bubble");
        assert!(!reload);
        assert_eq!(c.body()["rows"], json!([{"column": "@equip", "part": ""}]));
        assert_eq!(c.body()["measures"], json!([{"agg": "avg", "column": "重量"}]));
        assert_eq!(c.body()["grand"], json!(false));
        assert!(msg.as_deref().is_some_and(|m| m.starts_with("この形には数の値が 3 つ要るので「重量")), "{msg:?}");
        // もう数の値があれば足さない（足りない分だけ。足せる列が無ければそう言う）
        let (_, msg) = c.set_visual("scatter");
        assert_eq!(msg.as_deref(), Some("この形には数のカラムの値が 2 つ要ります"));
        assert_eq!(c.set_visual("kpi"), (false, None));
        assert_eq!(c.body()["grand"], json!(true));
        // スライサーは種類の少ない列（行の段 1 つ・列は外す）・時の形は作業日
        let mut c = open();
        c.set_visual("slicer");
        assert_eq!(c.body()["rows"][0]["column"], "式A");
        let mut c = open();
        c.set_visual("line");
        assert_eq!(c.body()["rows"][0]["column"], "@workday");
        // 長期推移: 期間が無ければ直近 3 年
        let mut c = open();
        let (_, msg) = c.set_visual("longterm");
        assert_eq!(c.p["period"], json!({"column": "@workday", "kind": "years", "n": 3}));
        assert!(msg.is_some_and(|m| m.starts_with("長期推移の期間")));
        // 稼働の形: 作業実績のままなら読み直さない・期間は前日
        let mut c = open();
        assert_eq!(c.set_visual("gantt"), (false, None));
        assert_eq!(c.p["period"]["kind"], "yesterday");
        let mut c = Compose::open(&json!({"id": "p", "visual": "kpi", "source": "src:wip", "equip": "x"}), &[], false);
        let (reload, msg) = c.set_visual("abc");
        assert!(reload && c.fields.is_none() && c.p["equip"].is_null() && c.p["period"].is_null());
        assert_eq!(msg.as_deref(), Some("稼働は作業実績から数えるので、データを作業実績にしました"));
        // 向く形の組み方（fitInfo）
        let mut c = open();
        c.set_visual("bubble");
        let f = c.fit_info();
        assert_eq!((f.rows, f.meas, f.num_meas, f.additive, f.work), (1, 1, 1, false, true));
        // 作業日の年月は時の段（今の画面の C.isTimeDim。前は作業日の日だけを時としていて、向く形が長期推移・折れ線でなく縦棒になった）
        let mut c = open();
        c.add_dim("rows", "@workday").unwrap();
        c.set_part("rows", 0, "ym");
        let f = c.fit_info();
        assert!(f.time && f.month && f.additive);
    }

    /// 札を引いて置く（今の画面の bindDnd の commit・itemOf）。
    #[test]
    /// 組む所の幅（今の画面の fit・bindSize・fitColumns を手で計算した値）: 窓に収める・左の縁と境を引く・← →・ダブルクリック・名前に合わせる・覚えの形。
    fn 組む所の幅を引く() {
        let sz = |w: f32, fw: f32| Size { w, fw };
        // 既定: 右に 480 を残すので 210＋480＋32＝722（720 より広い）。窓が狭いと 600・170 に留める
        assert_eq!(Size::DEF.fit(1728.), sz(722., 210.));
        assert_eq!(Size::DEF.fit(1280.), sz(722., 210.));
        assert_eq!(Size::DEF.fit(800.), sz(600., 170.));
        assert_eq!(sz(2000., 900.).fit(1280.), sz(1020., 508.));
        let f = Size::DEF.fit(1280.);
        let saved = Size::DEF;
        // 左の縁: 左へ 100 引くと広がる・右へ引いても右の 480 は残る・窓で止まる。カラムの欄の幅は覚えのまま
        assert_eq!(f.pull(saved, -100., true, true, 1280.), sz(822., 210.));
        assert_eq!(f.pull(saved, 300., true, true, 1280.), sz(722., 210.));
        assert_eq!(f.pull(saved, -1000., true, true, 1280.), sz(1020., 210.));
        // 境: 指は丸める・広げると組む所も広がる・狭めると 170 で止まり、組む所はそのまま。← → は丸めない
        assert_eq!(f.pull(saved, 50.4, false, true, 1280.), sz(772., 260.));
        assert_eq!(f.pull(saved, -100., false, true, 1280.), sz(722., 170.));
        assert_eq!(f.pull(saved, 16.25, false, false, 1280.), sz(738.25, 226.25));
        // ダブルクリック: 引いた方の幅だけ元に
        assert_eq!(Size::reset(sz(900., 300.), true), sz(720., 300.));
        assert_eq!(Size::reset(sz(900., 300.), false), sz(900., 210.));
        // 名前に合わせる: 入りきらない分＋8 だけ広げる。窓に入らなければ止めて知らせる
        assert_eq!(f.fit_names(40., 1280.), (sz(770., 258.), false));
        assert_eq!(f.fit_names(400., 1280.), (sz(1020., 508.), true));
        assert_eq!(f.fit_names(0., 1280.), (sz(730., 218.), false));
        assert_eq!(names_over([100., 149.6], 210.), 61.);
        assert_eq!(names_over([50.], 210.), 0.);
        // 覚え: 既定は書かない・読めない値は既定
        assert_eq!(sz(720., 210.).memo(), json!({}));
        assert_eq!(sz(822., 210.).memo(), json!({"w": 822.0}));
        assert_eq!(Size::saved(&json!({"w": 0, "fw": "x"})), Size::DEF);
        assert_eq!(Size::saved(&json!({"fw": 250})), sz(720., 250.));
        let ui = json!({"keys": {SIZE_KEY: "{\"fw\":300}"}});
        assert_eq!(width(1728., Some(&ui), None), (812., 300.));
        assert_eq!(width(1728., Some(&ui), Some(sz(900., 210.))), (900., 210.));
    }

    #[test]
    fn 札を引いて組み替える() {
        use dnd::{Role, Src, To};
        let mut c = open();
        assert_eq!(c.visual(), "kpi");
        assert_eq!(c.dnd_roles(), [Role::Vals], "数字（全体の）は値だけ");
        // カラムの札を行へ: まとめ方の既定・数字はグラフに
        let col = |k: &str, roles: &[Role]| Src::Col { key: k.into(), roles: roles.to_vec() };
        assert_eq!(
            c.dnd_drop(&col("@workday", &[Role::Rows, Role::Cols]), Some(To { role: Role::Rows, index: 0 }), false),
            (true, String::new())
        );
        assert_eq!(c.body()["rows"], json!([{"column": "@workday", "part": ""}]));
        assert_eq!(c.visual(), "time");
        assert_eq!(c.dnd_roles(), Role::ALL);
        // 値: 数の列は合計・ほかは種類の数
        c.dnd_drop(&col("重量", &Role::ALL), Some(To { role: Role::Vals, index: 0 }), false);
        c.dnd_drop(&col("材質", &Role::ALL), Some(To { role: Role::Vals, index: 9 }), false);
        let ms = c.body()["measures"].clone();
        assert_eq!(
            (ms[0].clone(), ms[ms.as_array().unwrap().len() - 1].clone()),
            (json!({"agg": "sum", "column": "重量"}), json!({"agg": "distinct", "column": "材質"}))
        );
        // 値をみな外すとロット数に戻る
        let n = c.dnd_lists().vals.len();
        for _ in 0..n {
            assert!(c.dnd_drop(&Src::Chip { role: Role::Vals, i: 0 }, None, true).0);
        }
        assert_eq!(c.body()["measures"], json!([{"agg": "lots"}]));
        // 置けない所は理由を返し、組みを変えない
        let before = c.p.clone();
        let (changed, msg) = c.dnd_drop(&Src::Chip { role: Role::Rows, i: 0 }, Some(To { role: Role::Vals, index: 0 }), false);
        assert!(!changed && msg == "行の札は値に置けません" && c.p == before);
    }

    #[test]
    fn 開くと既定を足す() {
        let c = Compose::open(&json!({"id": "a", "visual": "column", "source": "src:wip"}), &[], true);
        assert_eq!(c.p["body"]["measures"], json!([{"agg": "lots"}]));
        assert_eq!(c.p["filters"], json!([]));
        assert_eq!(c.p["title"], json!(""));
        assert!(c.fresh && c.base["body"].is_null(), "組む前の形はそのまま残す");
        let w = Compose::open(
            &json!({"id": "a", "visual": "kpi", "source": "work", "equip": "k1"}),
            &[json!({"key": "work", "equips": [{"key": "k1", "name": "CR1"}]})],
            false,
        );
        assert_eq!((w.p["equips"].clone(), w.p["equip"].clone()), (json!(["CR1"]), json!("")), "前の版の設備の選びは名前の並びに");
    }

    #[test]
    fn 段に入れる外す_上限と行で数字はグラフに() {
        let mut c = open();
        c.add_dim("rows", "作業開始").unwrap();
        assert_eq!(c.p["body"]["rows"], json!([{"column": "作業開始", "part": "date"}]));
        assert_eq!(c.p["visual"], json!("time"), "日の段を行に入れた数字は時の形");
        c.add_dim("cols", "重量").unwrap();
        assert_eq!(c.p["body"]["cols"][0]["part"], json!("bin"), "種類の多い数は区間");
        c.add_dim("rows", "重量").unwrap();
        assert_eq!(c.p["body"]["cols"], json!([]), "行に入れたら列から外す");
        c.add_dim("rows", "材質").unwrap();
        assert_eq!(c.add_dim("rows", "@equip"), Err("行の段は 3 つまでです".into()));
        c.add_dim("rows", "材質").unwrap();
        assert_eq!(c.p["body"]["rows"].as_array().unwrap().len(), 2, "もう一度押すと外す");
        c.add_dim("cols", "@egroup").unwrap();
        assert_eq!(c.p["body"]["cols"][0]["part"], json!("ライン別"), "設備グループは最初のまとめ方");
        c.swap();
        assert_eq!(c.p["body"]["rows"][0]["column"], json!("@egroup"));
    }

    #[test]
    fn 値の札_合計と種類の数_外すとロット数() {
        let mut c = open();
        c.add_value("重量").unwrap();
        c.add_value("材質").unwrap();
        assert_eq!(
            c.p["body"]["measures"],
            json!([{"agg": "lots"}, {"agg": "sum", "column": "重量"}, {"agg": "distinct", "column": "材質"}])
        );
        c.add_value("@lots").unwrap();
        c.remove_value(0);
        c.remove_value(0);
        assert_eq!(c.p["body"]["measures"], json!([{"agg": "lots"}]), "0 になったらロット数");
        assert_eq!(c.set_agg(0, "cpk").as_deref(), Some("Cpk は規格の下限か上限を入れると数えます"));
        assert_eq!(c.set_agg(0, "pct"), None);
        assert_eq!(c.p["body"]["measures"][0]["p"], json!(90));
        c.set_show(0, "cum");
        assert_eq!(meas_label(&c.p["body"]["measures"][0]), "の90%点（累計）");
        c.set_show(0, "");
        assert!(c.p["body"]["measures"][0]["show"].is_null());
    }

    #[test]
    fn データを替えると初めに戻す() {
        let mut c = open();
        c.add_dim("rows", "材質").unwrap();
        c.set_period("days", "2026-10-02");
        assert_eq!(c.p["period"], json!({"column": "@workday", "kind": "days", "n": 7}));
        assert!(!c.set_source("work"), "同じデータは替えない");
        c.p["visual"] = json!("column");
        assert!(c.set_source("src:wip"));
        assert_eq!((c.p["body"]["rows"].clone(), c.p["visual"].clone(), c.p["period"].clone()), (json!([]), json!("kpi"), Value::Null));
        assert!(c.fields.is_none(), "読み直す");
    }

    #[test]
    fn 期間_日付で決める_数() {
        let mut c = open();
        c.set_period("range", "2026-03-01");
        assert_eq!((s(&c.p["period"], "from"), s(&c.p["period"], "to")), ("2026-01-31", "2026-03-01"));
        assert_eq!(per_name(&c.p["period"]), "1/31〜3/1");
        c.set_period("months", "2026-03-01");
        c.set_period_n("999");
        assert_eq!(c.p["period"]["n"], json!(120), "上限に収める");
        assert_eq!(iso_back("2024-03-01", 1), "2024-02-29");
        assert_eq!(iso_back("2026-01-01", 1), "2025-12-31");
    }

    #[test]
    fn 自動の題() {
        let mut c = open();
        let srcs = [json!({"key": "work", "name": "実績"})];
        assert_eq!(auto_title(&c.p, &srcs), "実績のロット数");
        c.add_dim("rows", "材質").unwrap();
        c.add_dim("cols", "@equip").unwrap();
        c.add_value("重量").unwrap();
        c.set_period("yesterday", "2026-10-02");
        assert_eq!(auto_title(&c.p, &srcs), "前日の材質ごとの設備別のロット数・重量の合計");
    }

    #[test]
    fn カラムの欄_検索と押した形() {
        let mut c = open();
        c.add_dim("rows", "材質").unwrap();
        let Fields::Rows { rows, fx, fx_at, raw_at, .. } = c.fields_vm(false) else { panic!() };
        assert_eq!(
            rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(),
            ["設備", "設備グループ", "作業日", "ロット数", "件数", "式A", "重量", "材質", "作業開始"]
        );
        assert_eq!((fx, fx_at, raw_at), (Some(FxHead { n: 1, bad: 0, folded: false }), 5, Some(6)));
        let m = rows.iter().find(|r| r.name == "材質").unwrap();
        assert_eq!((m.used, m.btns, m.sub.as_str()), (true, [Some(true), Some(false), Some(false)], "3 種類"));
        assert_eq!(rows[3].btns, [None, None, Some(true)], "ロット数は値だけ");
        c.q = "重".into();
        let Fields::Rows { rows, fx, .. } = c.fields_vm(false) else { panic!() };
        assert_eq!(
            (rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), fx),
            (vec!["重量"], None),
            "計算列が当たらないと見出しも出さない"
        );
    }

    #[test]
    fn 幅と焦点の枠() {
        assert_eq!(width(1728., None, None), (722., 210.), "今の画面と同じ: カラムの欄 210 ＋ 右の 480 ＋ 32");
        assert_eq!(width(800., None, None), (600., 170.), "窓に収め、右に 480 を残す");
        let ((x, _, w, _), z) = focus((704., 494.), (16., 170., 1696., 970.), 720., 1728.);
        assert_eq!((z, w, x), (1., 704., 16. + ((1728f32 - 744. - 16. - 16. - 704.) / 2.).round()));
        assert_eq!(focus_tag((704., 494.), 0.93), "確定後の 93%（空きに入るよう縮めています。並び・字の置き場は確定後と同じ）");
        assert_eq!(focus_tag((704., 494.), 1.), "確定後と同じ大きさ（704×494）。並び・字の置き場も同じ");
        let (_, z) = focus((704., 494.), (16., 170., 1248., 540.), 720., 1280.);
        assert!(z < 1.);
    }

    #[test]
    fn 見せる値_文と期間() {
        let mut c = open();
        let v = c.vm(&[json!({"key": "work", "name": "実績", "place": true})], width(1728., None, None));
        let sent = v.sent.unwrap();
        assert!(sent.kpi && sent.rows.is_empty());
        assert_eq!(sent.vals, vec![VChip { i: 0, name: "ロット数".into(), agg: None, show: "表し方".into(), base: false, par: vec![] }]);
        assert_eq!(v.basis.as_deref(), Some("現場歴"));
        assert_eq!(v.sort, None, "数字は並べ方を出さない");
        assert_eq!(v.steps.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), ["データ", "数え方", "形", "置き方"]);
        c.p["visual"] = json!("none");
        c.add_dim("rows", "材質").unwrap();
        c.add_dim("rows", "@equip").unwrap();
        c.set_period("days", "2026-10-02");
        let v = c.vm(&[], width(1728., None, None));
        assert_eq!(v.sent.unwrap().sub, Some(("材質ごとの小計を出す".into(), false)));
        let pr = v.period.unwrap();
        assert_eq!((pr.n, pr.col.unwrap().1.len()), (Some((7, "日".into())), 2));
        assert_eq!(v.tabs.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["データと数え方", "デザイン", "書式"]);
    }

    #[test]
    fn 選ぶ欄の幅_いちばん長い選びまで() {
        let mut c = open();
        let m = |t: &str, z: f32, _: bool| t.chars().count() as f32 * z;
        let w = sel_widths(&c, &[], None, &m);
        assert_eq!(w.keys().map(String::as_str).collect::<Vec<_>>(), {
            let mut k: Vec<_> =
                [&SELECTS[..], &super::super::fmttab::SELECTS, &super::super::opstab::SELECTS, &super::super::boardedit::SELECTS].concat();
            k.sort();
            k
        });
        let longest = |n: &str| opts(&c, n, &[], None).0.iter().map(|o| o.1.chars().count()).max().unwrap_or(0) as f32;
        assert_eq!(w["de-pkind"], (longest("de-pkind") * SEL_FS + SEL_PAD).ceil(), "期間の種類の最長が切れない");
        c.set_period("days", "2026-10-02");
        let w = sel_widths(&c, &[], None, &m);
        assert!(w["de-pcol"] >= NO_DATE_COL.chars().count() as f32 * SEL_FS, "日付の列が無い札も切れない");
    }

    #[test]
    fn 見本_当てると同じ形の札に印() {
        let mut c = open();
        let xs = c.examples();
        assert_eq!(xs.iter().map(|x| x.k).collect::<Vec<_>>(), ["power", "month", "daily", "lots"]);
        assert_eq!(xs[0].body["measures"][0]["column"], json!("重量"), "重さの列は数の「重量」");
        let ex = c.examples_vm(true).expect("組める形");
        assert!(ex.open && ex.chips.iter().all(|x| !x.on));
        assert_eq!(c.use_example("power", &[]), Ok((false, None)), "作業実績ならデータは替えない");
        assert_eq!((c.visual(), s(&c.p, "sort"), c.p["top"].clone()), ("none", "desc", json!(0)));
        assert_eq!(c.p["period"], json!({"column": "@workday", "kind": "days", "n": 14}));
        assert_eq!(c.p["title"], json!("設備の実力（直あたり重量）"), "空の題は見本の題に");
        assert_eq!(c.p["body"]["sub"], json!(false));
        let on: Vec<bool> = c.examples_vm(true).unwrap().chips.iter().map(|x| x.on).collect();
        assert_eq!(on, [true, false, false, false], "当てた見本だけ印");
        // 単位・桁・式を隠すは比べない
        c.p["body"]["measures"][1]["dec"] = json!(3);
        assert!(c.examples_vm(true).unwrap().chips[0].on);
        // 自分で付けた題は残す（見本の題・自動の題なら替える）
        c.p["title"] = json!("わたしの表");
        c.use_example("lots", &[]).unwrap();
        assert_eq!(c.p["title"], json!("わたしの表"));
        c.p["title"] = json!("設備の実力（直あたり重量）");
        c.use_example("lots", &[]).unwrap();
        assert_eq!(c.p["title"], json!("設備ごとの直あたりロット数"));
        assert!(c.examples_vm(false).unwrap().chips.is_empty(), "畳んでいる間は札を作らない");
    }

    #[test]
    fn 見本_作業実績でなければデータを替える() {
        let mut c = Compose::open(
            &json!({"id": "p1", "visual": "kpi", "source": "src:wip", "equip": "x", "calc": {"formulas": {}}, "search": "a",
                "filters": [{"column": "材質", "op": "eq", "value": "A"}], "body": {"measures": [{"agg": "lots"}]}}),
            &[],
            false,
        );
        c.fields = Some(fields());
        let r = c.use_example("power", &[]).unwrap();
        assert!(r.0 && r.1.as_deref().is_some_and(|m| m.contains("作業実績にしました")), "{r:?}");
        assert_eq!((s(&c.p, "source"), c.p["filters"].clone(), c.p["search"].clone()), ("work", json!([]), json!("")));
        assert!(c.p["equip"] == "" && c.p.get("calc").is_none() && c.fields.is_none(), "カラムは読み直す");
        assert_eq!(c.p["body"]["measures"], json!([{"agg": "lots"}]), "前のデータの列は外す");
        assert_eq!(c.pending_ex.as_deref(), Some("power"), "作業実績のカラムを読んでから当てる");
        assert_eq!(c.visual(), "kpi", "まだ当てない（替える前のデータの数の列で組まない）");
        c.fields = Some(fields());
        let k = c.pending_ex.take().unwrap();
        assert_eq!(c.use_example(&k, &[]), Ok((false, None)));
        assert_eq!(c.p["body"]["measures"][0]["column"], json!("重量"), "作業実績の重さの列");
        c.use_example("month", &[]).unwrap();
        assert!(c.p["period"].is_null(), "月の稼働日数は期間なし");
        // 数の列が無いと重さの見本は組めない（基準の数だけの見本は組める）
        c.fields = Some(json!({"fields": [{"column": "材質"}]}));
        assert!(c.use_example("power", &[]).is_err());
        assert!(c.use_example("month", &[]).is_ok());
        // 組めない形（合わせた表・スライサー）は箱を出さない
        c.p["visual"] = json!("slicer");
        assert!(c.examples_vm(true).is_none());
    }

    #[test]
    fn 作った基準の数をパネルに写す() {
        assert_eq!(vars_of("[稼働直]÷［1日の直数 ］×[ab"), ["稼働直", "1日の直数"]);
        let own = own_default();
        let mut x = json!({"visual": "none", "body": {"measures": [{"agg": "base", "base": "稼働率"}, {"agg": "sum", "per": "稼働直"}]}});
        sync_bases(&mut x, &own);
        assert_eq!(x["body"]["bases"], json!([own[1]]), "使う作った数だけ（決まった数は写さない）");
        x["body"]["measures"] = json!([{"agg": "sum", "expr": "÷[換算稼働日]"}]);
        sync_bases(&mut x, &own);
        assert_eq!(x["body"]["bases"], json!([own[0]]), "式の［名前］も");
        x["body"]["measures"] = json!([{"agg": "lots"}]);
        sync_bases(&mut x, &own);
        assert!(x["body"].get("bases").is_none(), "使わなければ消す");
        assert_eq!(own_list(&json!({"bases": []})), json!([]), "組みの並び（空も）が勝つ");
        assert_eq!(own_list(&json!({})), own);
    }

    #[test]
    fn 条件を足す列の選び() {
        let mut c = open();
        let (list, cur) = opts(&c, "de-fpick", &[], None);
        assert_eq!(list.iter().map(|o| o.1.as_str()).collect::<Vec<_>>(), ["重量", "材質", "作業開始", "式A（式）"]);
        assert!(cur.is_empty(), "欄はいつも案内の字");
        c.fields = Some(json!({"fields": [{"column": "壊れ", "error": "x"}]}));
        assert!(opts(&c, "de-fpick", &[], None).0.is_empty(), "読めない列は出さない");
    }

    #[test]
    fn 組みの差() {
        let a = json!({"id": "p", "title": "a", "body": {"rows": []}});
        assert!(!changed_ask(&a, &json!({"id": "p", "title": "b", "body": {"rows": []}})), "題だけなら引き直さない");
        assert!(changed_ask(&a, &json!({"id": "p", "title": "a", "body": {"rows": [1]}})));
    }
}

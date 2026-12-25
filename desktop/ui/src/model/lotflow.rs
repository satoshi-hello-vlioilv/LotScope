//! ロットの流れの見せる値（段 G2c-4h）。今の画面の dashboard-ops.js の lotgantt と同じ決まり。
//!
//! 縦 ＝ 工程（設備か、設備グループ）のレーン・横 ＝ 時刻か経過時間。ロットは工程ごとの棒を待ちの糸でつないだ数珠。1 回の作業（同じ設備・同じ
//! 作業開始と作業終了）に入ったロットは 1 本の棒にし、棒の数でロットの数を言う。同じ時刻の作業は、段に分けて広げるか、1 本に重ねてまとめる。
//! 段・棒の太さ・レーンの間は、パネルに入る大きい方を探す。入らなければ出す順の前から描くか、図を縦に送る。
//! 描く側（view::lotflow）は、ここで決めた置き場のとおりに描くだけ。

pub mod face;
pub mod foot;
pub mod hit;
pub mod pick;
pub mod steps;

use super::fmt::num;
use super::gantt::{day_text, sec, when, At, CATS, WORK};
use super::numfmt::to_fixed;
use super::panel::{arr, s};
use super::screen::Measure;
use super::slice::truthy;
use super::trend::fit_w;
use super::win::{Badge, Warn};
use chrono::Timelike;
use foot::Foot;
use hit::{Hits, Part};
use pick::Pick;
use serde::Serialize;
use serde_json::{json, Value};
use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use steps::Drawer;

const HOUR: f64 = 3600.;
const DAY: f64 = 86400.;
/// 最初のキー（鋳造など）ごとの色は、隣の値を分けるだけの 2 色の互い違い
pub const ALT2: [u32; 2] = [0x1d5f8f, 0x9a5a0f];
/// LT の長さの色: 短い・ふつう・長い・作業中・不明（dashboard.css の --lg-lt-*）
pub const LT_COLORS: [u32; 5] = [0x2a6f97, 0x65747f, 0xb4540a, 0x6f4fa0, 0xb8c2ca];
/// 段の高さの下限と上限・レーンの上下の間・レーンの最小・設備ごとの帯の最小
const TH: (i32, i32) = (5, 18);
const LP: (i32, i32) = (2, 10);
const LANE: f64 = 12.;
const BAND_MIN: f64 = 13.;
const LP_MAX: i32 = 40;
/// まとめた帯のあるときの段の高さ・レーンの間の上限と、それでも余るときの上限（広げた形・まとめた形）
const TH_FOLD: i32 = 26;
const LP_MAX_FOLD: i32 = 80;
const FILL_OPEN: (i32, i32) = (22, 80);
const FILL_FOLD: (i32, i32) = (34, 160);
/// 下の段の高さ（図との間 6・上の段 24・間 4・記号の凡例 16）
pub const FOOT: f32 = 50.;
pub const FOOT_ROW: f32 = 24.;
/// 滑らかな糸の、曲がりの張り出し
pub const CURVE: f32 = 14.;
/// 数の札を重ねずに読める棒の太さ（引き出しを出しても、これより細くしない）
const BH_N: f64 = 7.;
/// 低いパネルで選んだロットを言う字の、図の幅に占める割合の上限
const LOW_MAX: f32 = 0.6;
/// 答えにロットが無い
const NO_LOTS: &str = "当たるロットがありません（期間・条件・キーの列を確かめてください）";
/// 下の段と記号の凡例の間
pub const KEY_GAP: f32 = 4.;
/// 凡例の色の四角の間
pub const SWATCH_GAP: f32 = 2.;
/// 送る箱の見える高さがこれより低ければ、記号の凡例を出さずに図へ回し、「▼ 送ると続きのレーン」も重ねない
pub const TINY: f32 = 60.;
/// 送る箱の下の端を淡く消す高さと、下の段の無い箱の下に置く「▼ あと n レーン」の段
pub const CUE: f32 = 28.;
pub const REST_ROW: f32 = 20.;
/// 札の段を取った後に、図が 3 つのレーンは見える高さ
const CUT_MIN: f32 = 40.;
/// 短い作業の棒の幅（色が分かる幅）
const BEAD_MIN: f64 = 4.;
/// 隠れた作業の点と隠れた終わりの刻みを出すのに要る、棒の上下の余白の計
const MARK_ROOM: f64 = 10.;
/// 隠れた作業の点は、平均でこの幅に 1 つまで（これより詰まると点と数が重なって読めないので、どれも出さない）
const MARK_GAP: f32 = 40.;
/// 低いパネルで描けるロットがこれより少なければ、同じ時刻の作業をまとめて始める（「すべて広げる」を押すと広がる）
const FEW: usize = 8;
pub const KEY_ROW: f32 = 16.;
/// 数の字を、棒の中に上下の余白つきで書ける棒の太さ
const BH_IN: f64 = 11.;
/// スクロールで全部の段の高さの下限・探す図の高さの上限・送りの棒の幅
const TH_ALL: i32 = 10;
/// 送らずに全部を描く図でよしとする段の高さ
const TH_FIT: i32 = 7;
const SCROLL_MAX: f64 = 200_000.;
/// スクロールで全部の図の下に引き出しを出すのに要る、図の見える高さ
const SCROLL_MIN: f64 = 120.;
const SB: f32 = 12.;
const HEAD_SLIDE: f64 = 14.;
const EXP_W: f32 = 22.;
/// 隠れたとみなす見えている幅・隠れた作業の印をまとめる近さ
const HID: f64 = 2.;
const HID_GAP: f64 = 18.;
/// 凡例に出す区分の数
const LEGEND_MAX: usize = 8;
/// 目盛りの字の並び線
const TY: f32 = 26.;
/// 時刻の目盛りを出さない図（12 時間が 30px に満たない長い期間）で詰める、目盛りの段の高さ
const TICK_ROW: f32 = 14.;

/// いちばん長い待ちの字の色（注意の字と同じ）
const TOP_INK: u32 = crate::theme::pal::WARN_INK;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Role {
    Tick,
    Day,
    Head,
    HeadSub,
    Now,
    /// 最初のキーの値（鋳造番号）
    Key,
    Name,
    NameTight,
    /// 押せる名前の ▸▾・同時 n
    Arrow,
    Conc,
    Avg,
    Wait,
    /// 詰まった段の平均・待ち（上下の行の字が触れないように、名前と同じ大きさ）
    AvgTight,
    WaitTight,
    Band,
    ExpAll,
    /// 数（棒の中・棒の外・棒の上に縁取りで）
    Count,
    CountOut,
    CountChip,
    /// 最初の棒の左の字
    Label,
    Hidden,
    /// 低いパネルで名前の欄の上に出す、描いたロットの数
    Low,
    /// 下の段が入らないときの、色の四角と名
    LowKey,
    /// 下の段が入らないときの、棒の数の意味
    LowNote,
    /// 目盛りをなぞると拡大できる手がかり
    Hint,
}

impl Role {
    /// 字の大きさ・太字か
    pub fn font(self) -> (f32, bool) {
        match self {
            Role::Tick | Role::HeadSub | Role::LowNote => (11., false),
            Role::Day => (11.5, true),
            Role::Name => (12.5, true),
            Role::Avg | Role::ExpAll | Role::Low | Role::LowKey => (12., true),
            Role::Wait => (12., false),
            Role::WaitTight => (11., false),
            _ => (11., true),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Rule {
    /// 経過時間の目盛り・日の境・いま
    Grid,
    Day,
    Now,
    /// 設備ごとの帯の間（横の点線）・帯の高さの細い縦の線
    Band,
    BandKey,
}

/// 図の印 1 つ（描く順に並ぶ。後ろの物が上）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum Item {
    Line {
        p: [f32; 4],
        kind: Rule,
    },
    /// レーンの頭の印（工程ごとの色のときはその色）
    Mark {
        y: f32,
        color: Option<u32>,
    },
    /// 待ちの糸（始めと終わり・滑らかか・ロットの色）
    Thread {
        p: [f32; 4],
        curve: bool,
        color: u32,
    },
    Bead {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        color: u32,
        run: bool,
    },
    /// 細い棒の数の札（棒と同じ色。字だけ重ねると、棒が 2 本に切れて見える）。y … 字の下の線
    Chip {
        x: f32,
        y: f32,
        w: f32,
        color: u32,
    },
    /// 平均の待ちがいちばん長い工程の地（字の後ろの札。図で最初に見る所）
    Top {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
    },
    /// 終了の記録の無い工程（白抜きのひし形）
    Open {
        x: f32,
        y: f32,
        r: f32,
        color: u32,
    },
    /// まとめた帯で隠れた、作業の本当の終わりの刻み
    End {
        x: f32,
        y: f32,
        color: u32,
    },
    /// 一部が隠れた作業の、本当の始め〜終わりの枠（触れた・選んだロットだけ）
    Own {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
    },
    /// 工程の平均より長い待ちの ▲（1 本だけ選んだロット。糸の真ん中）
    Wait {
        x: f32,
        y: f32,
    },
    /// 丸ごと隠れた作業の印（押すとそのレーンを広げる）
    Hidden {
        x: f32,
        y: f32,
        w: f32,
        lane: usize,
    },
    /// 押せる名前の地（レーン・広げているか）
    Exp {
        y: f32,
        w: f32,
        lane: usize,
        open: bool,
    },
    ExpAll {
        y: f32,
        w: f32,
        open: bool,
    },
    /// 拡大中の、上の端の帯（元の範囲と、いま見ている窓〈on〉）
    Over {
        x: f32,
        y: f32,
        w: f32,
        on: bool,
    },
    /// y は字の並び線。色は役で決まらない物だけ
    Text {
        x: f32,
        y: f32,
        at: At,
        role: Role,
        text: String,
        color: Option<u32>,
    },
}

/// レーン 1 つ。head は縦に送るとレーンの中を付いて来る（印・名前・右の平均）
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Lane {
    pub y: f32,
    pub h: f32,
    pub cy: f32,
    pub alt: bool,
    pub head: Vec<Item>,
    pub bands: Vec<Item>,
}

/// ロット 1 本（糸 → 棒 → 数 → 字）
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Lot {
    pub key: String,
    pub items: Vec<Item>,
    /// 選んだロット・指で触れているロット
    pub on: bool,
    #[serde(skip)]
    pub hot: bool,
    /// 選んだロットのうち、表に出している 1 本
    #[serde(skip)]
    pub lead: bool,
}

/// 記号の凡例の印
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub enum Key {
    Bead,
    /// 太字の字（n・+n）
    Word(&'static str),
    /// 棒の横の名の見本
    Name(String),
    /// 平均の待ちがいちばん長い工程の地
    Top,
    End,
    Thread(bool),
    Run,
    Open,
}

/// 下の段の「前から描く」「全部描く」（この画面のあいだだけ）
#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum FitNote {
    /// 全部を描いている（字）。押すと前から描く
    All(String),
    /// 前から描いている。押すと全部描く
    Front,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Flow {
    pub w: f32,
    /// 図の高さ（下の段は含まない）・目盛りの帯の高さ・左と図の幅
    pub h: f32,
    pub ax: f32,
    pub lw: f32,
    pub tw: f32,
    /// 横の範囲（いま見ている範囲・元の範囲）と、拡大しているときの札の字
    #[serde(skip)]
    pub range: Range,
    pub zoom: Option<String>,
    /// 縦に送るときの、レーンの所の見える高さ
    pub view: Option<f32>,
    pub lanes: Vec<Lane>,
    /// 目盛り・日の線・鋳造の字・右の欄の見出し（縦に送るとき、目盛りの帯の分は上に残す）
    pub head: Vec<Item>,
    pub lots: Vec<Lot>,
    pub over: Vec<Item>,
    /// 段が入り切らず、同じ段に重ねている
    pub dense: bool,
    /// 糸の濃さ
    #[serde(skip)]
    pub thread: f32,
    /// 指や押下の下の物を探す表（描いた物と同じ置き場）と、触れている物の説明
    #[serde(skip)]
    pub hits: Rc<Hits>,
    pub tip: Vec<String>,
    /// 下の段（探す欄・選んだロット）と、選んだロットの工程表の引き出し
    pub foot: Box<Foot>,
    pub drawer: Option<Box<Drawer>>,
    /// 色の凡例（見本の色・名）と「ほか n」・記号の凡例
    pub legend: Vec<(Vec<u32>, String)>,
    pub legend_more: usize,
    /// 下の段に入る色の凡例の数（残りは「ほか n」に）
    pub legend_n: usize,
    pub keys: Vec<(Key, String)>,
    /// 描いたロットの数（順の名・描いた数・全部の数。全部を描いたときは無い）
    pub shown: Option<(String, usize, usize)>,
    /// 「色 ▾」の札と、下の段から開いている面
    pub color: face::Button,
    pub face: Option<face::Face>,
    pub note: Option<FitNote>,
    /// 低いパネルで下の段が入らない（0 … 入る・1 … 記号の凡例を出さない・2 … 下の段も出さず、描いた数だけを名前の欄の上に出す）
    pub low: u8,
    /// 低いので、組みが「広げる」でもまとめた形で始めているか（組む所が断る）
    pub auto: bool,
    pub empty: String,
}

/// リードタイムなどの字（分 → 時間。100 時間から整数）
pub fn lt_text(m: Option<f64>) -> String {
    match m {
        None => "–".into(),
        Some(m) if m >= 6000. => format!("{}h", (m / 60. + 0.5).floor()),
        Some(m) => format!("{}h", to_fixed(m / 60., 1)),
    }
}

/// 平均処理日量の字
fn pd_text(x: Option<f64>) -> String {
    match x {
        None => "–".into(),
        Some(x) if x >= 100. => format!("{}", (x + 0.5).floor()),
        Some(x) => to_fixed(x, 1),
    }
}

/// 値の順（数の所は数として・大文字小文字は同じに）
pub fn natural(a: &str, b: &str) -> Ordering {
    fn parts(t: &str) -> Vec<(bool, String)> {
        let mut out: Vec<(bool, String)> = vec![];
        for c in t.chars() {
            let d = c.is_ascii_digit();
            match out.last_mut() {
                Some(l) if l.0 == d => l.1.push(c),
                _ => out.push((d, c.to_string())),
            }
        }
        out
    }
    let (x, y) = (parts(a), parts(b));
    for (p, q) in x.iter().zip(&y) {
        let o = if p.0 && q.0 {
            let (m, n) = (p.1.trim_start_matches('0'), q.1.trim_start_matches('0'));
            m.len().cmp(&n.len()).then_with(|| m.cmp(n))
        } else {
            p.1.to_lowercase().cmp(&q.1.to_lowercase())
        };
        if o != Ordering::Equal {
            return o;
        }
    }
    x.len().cmp(&y.len()).then_with(|| b.cmp(a))
}

/// 工程 1 つ（時刻は秒に読んだ物）。end … 棒の終わり（作業中は「いま」・分からなければ無し）
struct Step {
    from: f64,
    end: Option<f64>,
    eq: usize,
    label: String,
    cat: String,
    run: bool,
    /// 1 回の作業の印（設備・作業開始・作業終了・状態）
    batch: String,
    no_end: bool,
    /// 終わりの分からないわけ（空なら「終了の記録なし」）
    why: String,
}

struct L {
    key: String,
    parts: Vec<String>,
    start: f64,
    state: String,
    lead: Option<f64>,
    /// 工程と待ちの計（分）
    busy: Option<f64>,
    wait: Option<f64>,
    /// 同じキーの別の回がある
    split: bool,
    steps: Vec<Step>,
}

fn read_lots(d: &Value, now: Option<f64>) -> Vec<L> {
    let read = |l: &Value| {
        let steps = arr(&l["steps"]).iter().filter_map(|x| {
            let run = x[5] == "r";
            let to = x[1].as_str().filter(|t| !t.is_empty());
            let eq = x[2].as_u64()? as usize;
            Some(Step {
                from: sec(&x[0])?,
                end: if to.is_some() { sec(&x[1]) } else { now.filter(|_| run) },
                eq,
                label: x[3].as_str().unwrap_or("").into(),
                cat: x[4].as_str().unwrap_or("").into(),
                run,
                batch: format!("{eq}|{}|{}|{}", x[0], to.unwrap_or(""), x[5]),
                no_end: to.is_none() && !run,
                why: x[6].as_str().unwrap_or("").into(),
            })
        });
        let steps: Vec<Step> = steps.collect();
        let key = s(l, "key").to_string();
        let parts: Vec<String> = arr(&l["parts"]).iter().map(|x| x.as_str().unwrap_or("").to_string()).collect();
        Some(L {
            parts: if parts.is_empty() { vec![key.clone()] } else { parts },
            key,
            start: sec(&l["start"]).or(steps.first().map(|s| s.from))?,
            state: s(l, "state").into(),
            lead: l["lead"].as_f64(),
            busy: l["busy"].as_f64(),
            wait: l["wait"].as_f64(),
            split: truthy(&l["split"]),
            steps,
        })
    };
    arr(&d["lots"]).iter().filter_map(read).filter(|l| !l.steps.is_empty()).collect()
}

/// LT の長さの区分: 仕上がったロットの LT を 3 等分した境で 短い・ふつう・長い。作業中と不明は別（名・ロットごとの番号）
fn lt_bins(lots: &[L]) -> ([String; 5], Vec<usize>) {
    let mut xs: Vec<f64> = lots.iter().filter(|l| l.state == "done").filter_map(|l| l.lead).collect();
    xs.sort_by(f64::total_cmp);
    let q = |k: usize| if xs.is_empty() { 0. } else { xs[(k * xs.len() / 3).min(xs.len() - 1)] };
    let (t1, t2) = (q(1), q(2));
    let (a, b) = (lt_text(Some(t1)), lt_text(Some(t2)));
    let names =
        [format!("短い 〜{a}"), format!("ふつう {a}〜{b}"), format!("長い {b}〜"), "途中（まだ流れている）".into(), "LT 不明".into()];
    let of = |l: &L| match (l.state.as_str(), l.lead) {
        ("run", _) => 3,
        ("done", Some(x)) if x < t1 => 0,
        ("done", Some(x)) if x < t2 => 1,
        ("done", Some(_)) => 2,
        _ => 4,
    };
    let at = lots.iter().map(of).collect();
    (names, at)
}

#[derive(Clone, Copy, PartialEq)]
enum Color {
    Group,
    Lot,
    Step,
    Lt,
    Col,
}

/// 帯の印（レーン・工程のレーンの中の設備）
type Band = (usize, Option<usize>);

/// 色・出すロット・横の尺度・レーンなど、描く物の元
struct Scene<'a> {
    w: f32,
    lots: Vec<usize>,
    all: &'a [L],
    eqs: &'a [Value],
    keys: Vec<String>,
    elapsed: bool,
    now: Option<f64>,
    scroll: bool,
    front: bool,
    curve: bool,
    foldable: bool,
    order: Vec<usize>,
    lanes: Vec<usize>,
    grouped: bool,
    mode: Color,
    /// 区分の名（色の順）と、ロットごとの区分・区分の色
    groups: Vec<String>,
    of: Vec<usize>,
    colors: Vec<u32>,
    by_key: bool,
    heads: bool,
    x0: f64,
    x1: f64,
    range: Range,
    /// 拡大中の、上の端の帯の高さ（拡大していなければ 0）
    ov: f32,
    ax: f32,
    /// 時刻の目盛りの字の下の線
    ty: f32,
    lw: f32,
    rw: f32,
    tw: f32,
    label: bool,
    /// 棒の横の名の列の名前
    label_name: String,
    exp: &'a Value,
    merge: bool,
    /// 1 回の作業に入ったロットの数（描いていないロットも数える。描いた数だと、棒の 数 が描く本数で変わる）
    batch: HashMap<&'a str, usize>,
    /// 低いパネルなので、押して決めていないレーンをまとめたか（fit が決める）
    auto: std::cell::Cell<bool>,
    measure: Measure<'a>,
    pick: Pick,
}

impl Scene<'_> {
    fn name(&self, i: usize) -> &str {
        self.eqs.get(i).map_or("", |e| s(e, "name"))
    }
    fn proc(&self, i: usize) -> &str {
        if self.grouped {
            self.eqs.get(i).map_or("", |e| s(e, "proc"))
        } else {
            ""
        }
    }
    /// レーンの印は、流れの順で最初の設備の番号。グループに入らない設備は自分のレーン
    fn lane_of(&self, i: usize) -> usize {
        let g = self.proc(i);
        if g.is_empty() {
            return i;
        }
        self.order.iter().copied().find(|j| self.proc(*j) == g).unwrap_or(i)
    }
    fn members(&self, lane: usize) -> Vec<usize> {
        self.order.iter().copied().filter(|i| self.lane_of(*i) == lane).collect()
    }
    fn lane_name(&self, lane: usize) -> &str {
        Some(self.proc(lane)).filter(|p| !p.is_empty()).unwrap_or(self.name(lane))
    }
    /// 工程のレーン（設備が 2 つ以上）は、中を設備ごとの帯に分ける
    fn band_of(&self, i: usize) -> Band {
        let lane = self.lane_of(i);
        (lane, (self.members(lane).len() > 1).then_some(i))
    }
    fn bands(&self, lane: usize) -> Vec<Band> {
        let mut out: Vec<Band> = vec![];
        for b in self.members(lane).into_iter().map(|i| self.band_of(i)) {
            if !out.contains(&b) {
                out.push(b);
            }
        }
        out
    }
    /// 工程のレーンの平均: 設備ごとの平均をロットの数で重み付けして合わせる（平均の作業・待ち・日量）
    fn stat(&self, lane: usize) -> (Option<f64>, Option<f64>, Option<f64>) {
        let es: Vec<&Value> = self.members(lane).iter().filter_map(|i| self.eqs.get(*i)).collect();
        let lots = |e: &Value| e["lots"].as_f64().unwrap_or(0.);
        let n: f64 = es.iter().map(|e| lots(e)).sum();
        let w = |k: &str| {
            if n > 0. && es.iter().any(|e| e[k].is_number()) {
                Some(es.iter().map(|e| e[k].as_f64().unwrap_or(0.) * lots(e)).sum::<f64>() / n)
            } else if es.len() == 1 {
                es[0][k].as_f64()
            } else {
                None
            }
        };
        let pd: Vec<f64> = es.iter().filter_map(|e| e["perDay"].as_f64()).collect();
        (w("avg"), w("wait"), (!pd.is_empty()).then(|| pd.iter().sum()))
    }
    /// レーンをまとめるか: 押して替えた形（レーンごと → 全部）→ 組みの既定
    fn folds(&self, lane: usize) -> bool {
        self.foldable
            && !self.exp["lanes"][lane.to_string()].as_bool().or(self.exp["all"].as_bool()).unwrap_or(!self.merge && !self.auto.get())
    }
    fn xr(&self) -> f64 {
        (self.lw + self.tw) as f64
    }
    fn x(&self, t: f64) -> f64 {
        self.lw as f64 + (t - self.x0) / (self.x1 - self.x0) * self.tw as f64
    }
    fn lot_color(&self, li: usize) -> u32 {
        self.colors.get(self.of[li]).copied().unwrap_or(WORK)
    }
    fn step_color(&self, lane: usize) -> u32 {
        self.lanes.iter().position(|l| *l == lane).map_or(WORK, |i| CATS[(i + 7) % CATS.len()])
    }
    fn label_of(&self, l: &L) -> String {
        if self.label {
            l.steps[0].label.clone()
        } else {
            l.parts.last().cloned().unwrap_or_default()
        }
    }
}

/// 同じ設備で時刻の重なる別の作業があるか（終了の記録が無ければ 1 分とみなす）
fn concurrent(all: &[L], lots: &[usize]) -> bool {
    let mut by: HashMap<usize, Vec<(f64, f64)>> = HashMap::new();
    let mut seen = std::collections::HashSet::new();
    for st in lots.iter().flat_map(|i| &all[*i].steps) {
        if seen.insert(&st.batch) {
            by.entry(st.eq).or_default().push((st.from, st.end.unwrap_or(st.from + 60.)));
        }
    }
    by.values_mut().any(|q| {
        q.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut end = f64::NEG_INFINITY;
        q.iter().any(|(a, b)| {
            let hit = *a < end;
            end = end.max(*b);
            hit
        })
    })
}

fn scene<'a>(p: &'a Value, d: &'a Value, all: &'a [L], w: f32, measure: Measure<'a>) -> Scene<'a> {
    let (o, eqs, exp) = (&p["ops"], arr(&d["equips"]), &p["_lg"]);
    let mut keys: Vec<String> = arr(&d["keys"]).iter().filter_map(Value::as_str).map(str::to_string).collect();
    if keys.is_empty() {
        keys.push("ロット".into());
    }
    let whole = s(o, "fit") == "all";
    let front = whole && exp["front"] == true;
    let scroll = whole && !front;
    // 描くロットの上限（幅しだい）。選んだロットは上限の外でも描く。スクロールで全部は上限なし
    let cap = if scroll { all.len() } else { ((w / 8.).floor() as usize).clamp(8, 120) };
    let picks = Pick::read(p);
    let extra: Vec<usize> = (cap.min(all.len())..all.len()).filter(|i| picks.is(&all[*i].key)).collect();
    let lots: Vec<usize> = (0..all.len().min(cap.saturating_sub(extra.len()))).chain(extra).collect();
    let elapsed = s(o, "axis") == "elapsed";
    let now = sec(&d["now"]);
    let all_eq = 0..eqs.len();
    // 設備を手で並べたパネルはその順・決まった順は流れの順
    let order: Vec<usize> = if arr(&p["eorder"]).is_empty() {
        let route: Vec<usize> = arr(&d["route"]).iter().filter_map(|x| x.as_u64().map(|x| x as usize)).collect();
        let rest: Vec<usize> = all_eq.filter(|i| !route.contains(i)).collect();
        route.into_iter().chain(rest).collect()
    } else {
        all_eq.collect()
    };
    let color = match s(o, "color") {
        "" => Color::Group,
        "@step" => Color::Step,
        "@lot" => Color::Lot,
        "@lt" => Color::Lt,
        _ => Color::Col,
    };
    let by_key = color == Color::Group && keys.len() > 1;
    let (groups, of, colors) = if color == Color::Lt {
        let (names, at) = lt_bins(all);
        (names.to_vec(), at, LT_COLORS.to_vec())
    } else {
        let name = |l: &L| match color {
            Color::Col => l.steps.iter().map(|s| s.cat.clone()).find(|c| !c.is_empty()).unwrap_or_default(),
            _ if by_key => l.parts[0].clone(),
            _ => l.key.clone(),
        };
        // 色は値の順で決める。並び（始まった順・LT の長い順）で替えると、同じロットがパネルごとに違う色になる
        let names: Vec<String> = all.iter().map(name).collect();
        let mut gs = names.clone();
        gs.sort_by(|a, b| natural(a, b));
        gs.dedup();
        let at: HashMap<&str, usize> = gs.iter().enumerate().map(|(i, g)| (g.as_str(), i)).collect();
        let of = names.iter().map(|n| at[n.as_str()]).collect();
        let pal: &[u32] = if by_key { &ALT2 } else { &CATS };
        let colors = (0..gs.len()).map(|i| pal[i % pal.len()]).collect();
        (gs, of, colors)
    };
    let (mut x0, mut x1) = (f64::INFINITY, f64::NEG_INFINITY);
    for l in lots.iter().map(|i| &all[*i]) {
        let b = if elapsed { l.start } else { 0. };
        for st in &l.steps {
            x0 = x0.min(st.from - b);
            x1 = x1.max(st.end.unwrap_or(st.from) - b);
        }
    }
    if elapsed {
        x0 = 0.;
    }
    let pad = (x1 - x0).max(HOUR) * 0.02;
    x1 += pad;
    if !elapsed {
        x0 -= pad;
    }
    // なぞって決めた範囲（View::put。元の範囲より広くはならない）
    let full = (x0, x1);
    if let (Some(a), Some(b)) = (exp["zoom"][0].as_f64(), exp["zoom"][1].as_f64()) {
        (x0, x1) = (a, b);
    }
    let range = Range { at: (x0, x1), full, x: (0., 0.) };
    // 拡大中の札と元の範囲の帯の段。日付の段と重ねない（日の境の線が何日か分からなかった）
    let ov = if range.zoomed() { 20. } else { 0. };
    let mut batch: HashMap<&str, usize> = HashMap::new();
    for st in all.iter().flat_map(|l| &l.steps).filter(|_| !elapsed) {
        *batch.entry(st.batch.as_str()).or_default() += 1;
    }
    let foldable = !elapsed && concurrent(all, &lots);
    let heads = keys.len() > 1 && !elapsed;
    let label_name = if truthy(&o["label"]) { s(o, "label").to_string() } else { keys.last().cloned().unwrap_or_default() };
    let mut sc = Scene {
        w,
        lots,
        all,
        eqs,
        keys,
        elapsed,
        now,
        scroll,
        front,
        curve: s(o, "thread") == "curve",
        foldable,
        order,
        lanes: vec![],
        grouped: s(o, "lane") == "egroup",
        mode: color,
        groups,
        of,
        colors,
        by_key,
        heads,
        x0,
        x1,
        range,
        ov,
        ty: TY + ov,
        ax: 32.
            + ov
            + if heads {
                26.
            } else if foldable {
                24.
            } else {
                0.
            },
        lw: 0.,
        rw: if w >= 620. { 164. } else { 0. },
        tw: 0.,
        label: truthy(&o["label"]),
        label_name: label_name.clone(),
        exp,
        merge: s(o, "merge") == "eq",
        batch,
        auto: std::cell::Cell::new(false),
        measure,
        pick: picks,
    };
    let used: std::collections::HashSet<usize> = sc.lots.iter().flat_map(|i| &all[*i].steps).map(|st| sc.lane_of(st.eq)).collect();
    for i in sc.order.clone() {
        let lane = sc.lane_of(i);
        if used.contains(&lane) && !sc.lanes.contains(&lane) {
            sc.lanes.push(lane);
        }
    }
    // 左の幅: レーンの名前と、同時の作業のある図は名前の前の ▸ と後ろの「同時 n」・工程のレーンは設備ごとの帯の名も入る幅
    let exp_w = if foldable { EXP_W + measure("同時 00", 11., true) } else { 0. };
    let all_w = if foldable { measure("まとめる", 12., true) + 8. } else { 0. };
    let need = sc.lanes.iter().map(|i| {
        let name = measure(sc.lane_name(*i), 12.5, true) + exp_w;
        let m = sc.members(*i);
        if m.len() < 2 {
            return name;
        }
        name + 10. + m.iter().map(|e| measure(sc.name(*e), 11., true)).fold(0., f32::max)
    });
    sc.lw = (w * 0.16).min(need.fold(all_w, f32::max) + 24.).max(56.);
    sc.tw = (w - sc.lw - sc.rw - 10.).max(80.);
    if !elapsed && sc.tw as f64 / ((x1 - x0) / HOUR) * 12. < 30. {
        sc.ty -= TICK_ROW;
        sc.ax -= TICK_ROW;
    }
    sc
}

/// 棒の単位（1 回の作業。経過時間の軸では 1 ロットの 1 工程）
#[derive(Clone)]
struct Unit {
    lane: usize,
    band: Band,
    a: f64,
    b: f64,
    ta: f64,
    tb: f64,
    n: usize,
    track: usize,
    room: f64,
    next: f64,
    fold: bool,
    vis: Vec<(f64, f64)>,
    /// 拡大した範囲の外（段を増やさない・描かない）
    out: bool,
}

impl Unit {
    fn vis_w(&self) -> f64 {
        self.vis.iter().map(|v| v.1 - v.0).sum()
    }
    /// 作業の終わりが後の作業の下に隠れたか
    fn end_hid(&self) -> bool {
        self.fold && self.vis.last().map_or(self.a, |v| v.1) < self.b - 0.5
    }
}

/// まとめた帯の数の左右の余白（合わせて）と、数の代わりに「・」を出す幅
const NUM_PAD: f64 = 4.;
const DOT: f64 = 5.;

struct Layout {
    lots: Vec<usize>,
    /// 置くのに使った高さ
    avail: f64,
    units: Vec<Unit>,
    unit_of: Vec<Vec<usize>>,
    folded: Vec<Band>,
    tracks: HashMap<Band, usize>,
    dense: bool,
    th: i32,
    bh: f64,
    lane_y: Vec<(f64, f64)>,
    /// 帯ごとの上の端・高さ・段の数
    band_at: HashMap<Band, (f64, f64, usize)>,
    bands: Vec<Vec<Band>>,
    bottom: f64,
    /// 隠れた作業・隠れた終わりの印を出すか（marks が 1 度だけ決める）
    marks: std::cell::OnceCell<bool>,
    /// 日の点線の x（目盛りを決めた後に入れる）
    days: Vec<f64>,
    /// 何本も選んだとき、選んだ作業どうしが重なる作業の見えている所（pick_over）
    over: HashMap<usize, Vec<(f64, f64)>>,
}

impl Layout {
    fn y(&self, u: &Unit) -> f64 {
        let (top, h, n) = self.band_at[&u.band];
        let th = self.th as f64;
        top + (h - n as f64 * th) / 2. + u.track as f64 * th + th / 2.
    }
    /// 棒の上の点と下の刻みを出すか（余白の無い段では隣の段の棒に重なり、点が詰まった段では点と数が重なって読めない）
    fn marks(&self, sc: &Scene) -> bool {
        *self.marks.get_or_init(|| {
            let room = self.lane_y.iter().zip(&self.bands).all(|(y, ks)| y.1 / ks.len().max(1) as f64 - self.bh >= MARK_ROOM);
            room && near(sc, self).iter().all(|q| q.1.len() as f32 * MARK_GAP <= sc.tw)
        })
    }
    fn tight(&self) -> bool {
        self.lane_y.iter().any(|v| v.1 < 16.)
    }
}

/// 決まった置き方のレーン全体を、top_pad の分だけ下げる（本数や高さを探す間は下げずに比べ、最後に 1 回だけ）
fn lower(sc: &Scene, l: Layout) -> Layout {
    let mut pad = top_pad(sc, &l);
    if pad == 0. {
        return l;
    }
    let mut m = layout_at(sc, l.lots.clone(), l.avail - pad, pad);
    // 下げた分だけレーンも縮むので、足りない分をもう一度取る
    for _ in 0..2 {
        let more = if m.dense == l.dense { top_pad(sc, &m) } else { 0. };
        if more == 0. {
            break;
        }
        pad += more;
        m = layout_at(sc, l.lots.clone(), l.avail - pad, pad);
    }
    if m.dense == l.dense {
        m
    } else {
        l
    }
}

/// いちばん上のレーンの「+n」が、まとまりの名の下の段（字の下の端は ax − 2）に触れない分だけ、レーン全体を下げる高さ
fn top_pad(sc: &Scene, l: &Layout) -> f64 {
    let Some(((y, h), first)) = l.lane_y.first().zip(sc.lanes.first()) else { return 0. };
    let marked = || l.marks(sc) && near(sc, l).iter().any(|q| q.1.iter().any(|m| m.2.lane == *first));
    if !sc.heads || l.folded.is_empty() || !marked() {
        return 0.;
    }
    (sc.ax as f64 + 8.5 - (y + (h - l.bh) / 2.)).ceil().max(0.)
}

fn layout(sc: &Scene, lots: Vec<usize>, avail: f64) -> Layout {
    layout_at(sc, lots, avail, 0.)
}

/// 棒の単位・段・高さ。段は時刻で分け（前の作業の作業終了より前に始まる作業だけを次の段へ）、パネルに入る大きい高さを探す。
/// 入らないときは段の多いレーンから段の数を抑え、折り返して重ねる（dense）
fn layout_at(sc: &Scene, lots: Vec<usize>, avail: f64, pad: f64) -> Layout {
    let mut units: Vec<Unit> = vec![];
    let mut by: HashMap<&str, usize> = HashMap::new();
    let mut unit_of: Vec<Vec<usize>> = vec![];
    for li in &lots {
        let l = &sc.all[*li];
        let base = if sc.elapsed { l.start } else { 0. };
        let mut row = vec![];
        for st in &l.steps {
            let a = sc.x(st.from - base);
            let b = st.end.map_or(a + 7., |e| sc.x(e - base));
            let known = if sc.elapsed { None } else { by.get(st.batch.as_str()).copied() };
            let k = known.unwrap_or_else(|| {
                units.push(Unit {
                    lane: sc.lane_of(st.eq),
                    band: sc.band_of(st.eq),
                    a,
                    b: b.max(a + BEAD_MIN),
                    ta: st.from,
                    tb: st.end.unwrap_or(st.from + 60.),
                    n: sc.batch.get(st.batch.as_str()).copied().unwrap_or(1),
                    track: 0,
                    room: f64::INFINITY,
                    next: sc.xr(),
                    fold: false,
                    vis: vec![],
                    out: b < sc.lw as f64 || a > sc.xr(),
                });
                by.insert(&st.batch, units.len() - 1);
                units.len() - 1
            });
            row.push(k);
        }
        unit_of.push(row);
    }
    let mut seq: Vec<usize> = (0..units.len()).filter(|i| !units[*i].out).collect();
    seq.sort_by(|i, j| units[*i].ta.total_cmp(&units[*j].ta).then_with(|| units[*i].a.total_cmp(&units[*j].a)));
    // 段ごとの（終わりの時刻か x・終わりの x・最後の棒）
    let mut tracks: HashMap<Band, Vec<(f64, f64, usize)>> = HashMap::new();
    for i in seq {
        let u = units[i].clone();
        let ts = tracks.entry(u.band).or_default();
        let (at, end, gap) = if sc.elapsed { (u.a, u.b, 3.) } else { (u.ta, u.tb, 0.) };
        match ts.iter().position(|t| at >= t.0 + gap) {
            Some(t) => {
                units[ts[t].2].next = u.a;
                units[i].room = u.a - ts[t].1;
                units[i].track = t;
                ts[t] = (ts[t].0.max(end), ts[t].1.max(u.b), i);
            }
            None => {
                units[i].track = ts.len();
                ts.push((end, u.b, i));
            }
        }
    }
    let conc: HashMap<Band, usize> = tracks.iter().map(|(k, v)| (*k, v.len())).collect();
    let mut rows = conc.clone();
    let folded = fold(sc, &mut units, &mut rows);
    let bands: Vec<Vec<Band>> = sc
        .lanes
        .iter()
        .map(|i| {
            let all = sc.bands(*i);
            let ks: Vec<Band> = all.iter().copied().filter(|k| rows.contains_key(k)).collect();
            if ks.is_empty() {
                vec![sc.band_of(*i)]
            } else {
                ks
            }
        })
        .collect();
    let nb = |k: &Band| rows.get(k).copied().unwrap_or(0).max(1);
    let need: Vec<usize> = bands.iter().map(|ks| ks.iter().map(nb).sum()).collect();
    let total = |ns: &[usize], t: i32, lp: i32| ns.iter().map(|n| LANE.max((*n as i32 * t + lp) as f64)).sum::<f64>();
    let most = need.iter().copied().max().unwrap_or(1);
    let mut cap = most;
    while cap > 1 && total(&need.iter().map(|n| (*n).min(cap)).collect::<Vec<_>>(), TH.0, LP.0) > avail {
        cap -= 1;
    }
    let dense = cap < most;
    let mut cap_of: HashMap<Band, usize> = HashMap::new();
    for (ks, n) in bands.iter().zip(&need) {
        for k in ks {
            cap_of.insert(*k, if *n <= cap { nb(k) } else { (nb(k) * cap / n).max(1) });
        }
    }
    let ns: Vec<usize> = bands.iter().map(|ks| ks.iter().map(|k| cap_of[k]).sum()).collect();
    // 設備ごとの帯は、1 段でも帯の名が点線に詰まらない高さにする。その分を先に除いて段の高さを決める
    let avail0 = avail;
    let avail = avail - bands.iter().filter(|ks| ks.len() > 1).map(|ks| ks.len() as f64 * 6.).sum::<f64>();
    if dense {
        for u in &mut units {
            let c = cap_of.get(&u.band).copied().unwrap_or(1);
            if u.track >= c {
                u.track %= c;
                u.room = 0.;
                u.next = u.b;
            }
        }
    }
    let (th1, lpm, (th_f, lp_f)) = if folded.is_empty() { (TH.1, LP_MAX, FILL_OPEN) } else { (TH_FOLD, LP_MAX_FOLD, FILL_FOLD) };
    let (mut th, mut lp) = (TH.0, LP.0);
    let sum: usize = ns.iter().sum();
    for l in (LP.0..=LP.1).rev().step_by(2) {
        if (th, lp) != (TH.0, LP.0) {
            break;
        }
        let t = th1.min(((avail - (ns.len() as i32 * l) as f64) / sum.max(1) as f64).floor() as i32);
        if t >= (if l > LP.0 { 8 } else { TH.0 }) && total(&ns, t, l) <= avail {
            (th, lp) = (t, l);
        }
    }
    // 余りの分は 段を高く → レーンの間を広く → もう一度ずつ（下に大きな空きを残さない）
    for (t_max, l_max) in [(th1, lpm), (th_f, lp_f)] {
        // 1 段のレーンは下限の高さ（LANE）に空きがあるので、入り切らない図でもレーンが伸びない所まで高くする
        while th < t_max && total(&ns, th + 1, lp) <= avail.max(total(&ns, th, lp)) {
            th += 1;
        }
        while lp < l_max && total(&ns, th, lp + 2) <= avail {
            lp += 2;
        }
    }
    let mut band_at = HashMap::new();
    let mut lane_y = vec![];
    let mut y = sc.ax as f64 + pad;
    for ks in &bands {
        let tall = |k: &Band| {
            let h = (cap_of[k] as i32 * th) as f64;
            if ks.len() > 1 {
                h.max(BAND_MIN)
            } else {
                h
            }
        };
        let inner: f64 = ks.iter().map(tall).sum();
        let h = LANE.max(inner + lp as f64);
        lane_y.push((y, h));
        let mut by = y + (h - inner) / 2.;
        for k in ks {
            band_at.insert(*k, (by, tall(k), cap_of[k]));
            by += tall(k);
        }
        y += h;
    }
    Layout {
        lots,
        avail: avail0,
        units,
        unit_of,
        folded,
        tracks: conc,
        dense,
        th,
        // 低い段ほど、段の間より棒の太さに使う（4px の点は色も始まりも読みにくい）
        bh: (th - 3).max((th - 2).min(6)).max(4) as f64,
        lane_y,
        band_at,
        bands,
        bottom: y,
        marks: Default::default(),
        days: vec![],
        over: Default::default(),
    }
}

/// まとめるレーンの帯を 1 段にする。後に始まった作業を上に重ね、作業ごとに見えている所だけを残す
fn fold(sc: &Scene, units: &mut [Unit], rows: &mut HashMap<Band, usize>) -> Vec<Band> {
    let mut out = vec![];
    for (band, n) in rows.iter_mut() {
        if *n < 2 || !sc.folds(band.0) {
            continue;
        }
        let mut us: Vec<usize> = (0..units.len()).filter(|i| units[*i].band == *band && !units[*i].out).collect();
        us.sort_by(|i, j| units[*i].a.total_cmp(&units[*j].a).then_with(|| units[*i].ta.total_cmp(&units[*j].ta)));
        let spans: Vec<(f64, f64)> = us.iter().map(|i| (units[*i].a, units[*i].b)).collect();
        for (k, i) in us.iter().enumerate() {
            let mut vis = vec![spans[k]];
            for (a, b) in &spans[k + 1..] {
                vis = uncover(vis, (*a, *b));
            }
            let u = &mut units[*i];
            u.fold = true;
            u.track = 0;
            u.next = spans.get(k + 1).map_or(sc.xr(), |n| n.0);
            if k > 0 {
                u.room = u.a - spans[..k].iter().map(|w| w.1).fold(f64::NEG_INFINITY, f64::max);
            }
            u.vis = vis;
        }
        *n = 1;
        out.push(*band);
    }
    out
}

/// パネルに入る形。入らないときは重ねずに、出す順の前から入る数のロットだけ（1 本も入らなければ重ねる）。スクロールで全部は、
/// 段が読める高さになる最も低い図の高さ
fn fit(sc: &Scene, avail: f64) -> Layout {
    lower(sc, fit_at(sc, avail))
}

fn fit_at(sc: &Scene, avail: f64) -> Layout {
    let lay = |h: f64| layout(sc, sc.lots.clone(), h);
    let n = sc.lots.len();
    let l = lay(avail);
    if sc.scroll {
        let ok = |l: &Layout| !l.dense && l.th >= TH_ALL;
        // 送らずに読める高さで全部入るなら、送る図にしない
        if !l.dense && l.th >= TH_FIT {
            return l;
        }
        let (mut lo, mut hi) = (avail, (avail * 2.).max(400.));
        while hi < SCROLL_MAX && !ok(&lay(hi)) {
            lo = hi;
            hi *= 2.;
        }
        while hi - lo > 4. {
            let m = (lo + hi) / 2.;
            if ok(&lay(m)) {
                hi = m;
            } else {
                lo = m;
            }
        }
        return lay(hi.ceil());
    }
    let l = few(sc, avail, l);
    // 描けるのが数本だけか半分に届かないなら、同じ時刻の作業をまとめた形で全体を見せる（広げる・まとめるを押して決めたときは、その形のまま）
    let free = sc.foldable && !sc.merge && sc.exp["all"].is_null();
    if !free || !(l.dense || l.lots.len() < FEW.min(n) || l.lots.len() * 2 < sc.all.len()) {
        return l;
    }
    sc.auto.set(true);
    let f = few(sc, avail, lay(avail));
    if !f.dense && (l.dense || f.lots.len() > l.lots.len()) {
        return f;
    }
    sc.auto.set(false);
    l
}

/// 引き出しの高さを、押す前の図の読める度合いを保つ高さまで下げる（行 1 本ずつ。見出しと 4 行まで。超えた分は表の中で送る）: 押す前に描けて
/// いたロットが全部描け、棒の太さが数の字の入る太さを割らない → 引き出しの高さと、図の置き方
fn room(sc: &Scene, l0: Layout, base: f64, max: f64) -> (f64, Layout) {
    // スクロールで全部は、図を送るので、引き出しの分は見える高さを減らすだけ
    if sc.scroll || max == 0. {
        return (max, l0);
    }
    if l0.dense {
        return (max, fit(sc, base - max));
    }
    let row = steps::ROW as f64;
    let min = max.min(steps::HEAD as f64 + row * 5.);
    let mut h = max;
    loop {
        let l = lower(sc, layout(sc, l0.lots.clone(), base - h));
        if !l.dense && l.bh >= l0.bh.min(BH_N) {
            return (h, l);
        }
        if h <= min {
            return (h, fit(sc, base - h));
        }
        h = min.max(h - row);
    }
}

/// 出す順の前から、重ねずに入る数のロットだけ（1 本も入らなければ全部を重ねた形）。選んだロットは、後ろの分と替えて必ず描く
fn few(sc: &Scene, avail: f64, l: Layout) -> Layout {
    if !l.dense {
        return l;
    }
    let on = |i: &usize| sc.pick.is(&sc.all[*i].key);
    let picks = sc.lots.iter().filter(|i| on(i)).count();
    let lay = |n: usize, h: f64| {
        let mut room = n.saturating_sub(picks);
        let mut take = |i: &&usize| {
            on(i)
                || room > 0 && {
                    room -= 1;
                    true
                }
        };
        layout(sc, sc.lots.iter().filter(&mut take).copied().collect(), h)
    };
    let (mut lo, mut hi) = (0, sc.lots.len() - 1);
    while lo < hi {
        let m = (lo + hi).div_ceil(2);
        if lay(m, avail).dense {
            hi = m - 1;
        } else {
            lo = m;
        }
    }
    if lo > 0 {
        lay(lo, avail)
    } else {
        l
    }
}

fn text(x: f64, y: f64, at: At, role: Role, t: impl Into<String>) -> Item {
    Item::Text { x: x as f32, y: y as f32, at, role, text: t.into(), color: None }
}

/// 押せる名前（同時の作業のあるレーン）が 1 つでもあるか
fn any_conc(sc: &Scene, l: &Layout) -> bool {
    sc.foldable && l.tracks.values().any(|n| *n > 1)
}

/// レーンの同時の作業の最大の数
fn conc(sc: &Scene, l: &Layout, lane: usize) -> usize {
    sc.bands(lane).iter().filter_map(|k| l.tracks.get(k)).copied().max().unwrap_or(1)
}

/// 名前の後ろの「同時 n」を出すか。名前が切れるほど狭い図では、どのレーンにも出さない（設備が分かる方が先）
fn conc_fits(sc: &Scene, l: &Layout) -> bool {
    let fs = if l.tight() { 11. } else { 12.5 };
    let w = |t: &str, z: f32| (sc.measure)(t, z, true);
    let ok = |i: &usize| {
        let n = conc(sc, l, *i);
        n < 2 || w(sc.lane_name(*i), fs) + 6. + w(&format!("同時 {n}"), 11.) <= sc.lw - 32.
    };
    sc.lanes.iter().all(ok)
}

/// レーンの地・工程名（同時の作業があれば押せる「▸ 名前 同時 n」）・右の平均・設備ごとの帯
/// mark … 待ちがいちばん長い工程の名前に地を付けるか（右の欄か凡例で意味が分かるときだけ）
fn lanes(sc: &Scene, l: &Layout, mark: bool) -> Vec<Lane> {
    // 縦に送るときの背の高いレーンは、名前を上の端に寄せる（真ん中だと最初の画面に出ない）
    let mid = |y: f64, h: f64| y + if sc.scroll { (h / 2.).min(16.) } else { h / 2. };
    let (role, fs) = if l.tight() { (Role::NameTight, 11.) } else { (Role::Name, 12.5) };
    let (ravg, rwait) = if l.tight() { (Role::AvgTight, Role::WaitTight) } else { (Role::Avg, Role::Wait) };
    let (pressed, tell) = (any_conc(sc, l), conc_fits(sc, l));
    // 待ちの頭はどの行もそろえる（平均の作業のいちばん長い行の後ろ。そろえると日量に触れるときだけ、行ごとに詰める）
    let m = |t: String, (z, b): (f32, bool)| (sc.measure)(&t, z, b) as f64;
    let widest = |f: &dyn Fn(usize, usize) -> f64| sc.lanes.iter().enumerate().map(|(n, i)| f(n, *i)).fold(0., f64::max);
    let avg_w = widest(&|_, i| m(lt_text(sc.stat(i).0), ravg.font()));
    let pd_w = widest(&|_, i| m(pd_text(sc.stat(i).2), ravg.font()));
    let fits = |a: f64, pre: &str| {
        let wait_w = widest(&|n, i| if n > 0 { m(format!("{pre}{}", lt_text(sc.stat(i).1)), ravg.font()) } else { 0. });
        12. + a + 8. + wait_w + 6. + pd_w + 8. <= sc.rw as f64
    };
    // 見出しの「待ち」の下に入れば、行には時間だけを書く。入らなければ「待ち」を付けて行どうしでそろえる
    let under = avg_w.max(m("平均の作業".into(), (11., true)) - 2.);
    let (avg_w, pre) = if fits(under, "") { (under, "") } else { (avg_w, "待ち ") };
    let even = fits(avg_w, pre);
    let top = longest_waits(sc);
    let mut out = vec![];
    for (n, lane) in sc.lanes.iter().enumerate() {
        let (y, h) = l.lane_y[n];
        let cy = mid(y, h);
        let color = (sc.mode == Color::Step).then(|| sc.step_color(*lane));
        let mut head = vec![Item::Mark { y: cy as f32 - 6., color }];
        let name = sc.lane_name(*lane);
        let ks = sc.bands(*lane);
        let most = conc(sc, l, *lane);
        // 押せる名前のある図は、字の頭をそろえる
        if sc.foldable && most > 1 {
            let open = !ks.iter().any(|k| l.folded.contains(k));
            let word = if tell { format!("同時 {most}") } else { String::new() };
            let ww = if tell { (sc.measure)(&word, 11., true) + 6. } else { 0. };
            let t = fit_w(name, sc.lw - 32. - ww, fs, true, sc.measure);
            head.push(Item::Exp { y: cy as f32 - 10., w: sc.lw - 6., lane: *lane, open });
            let nx = 26. + (sc.measure)(&t, fs, true) + 6.;
            if mark && top.contains(&n) {
                // ▸ ごと包む（間に置くと、▸ に触れて見える）。地なので ▸ より先に描く
                head.push(pill(17., cy, h, nx - 23.));
            }
            head.push(text(15., cy + 4., At::Start, Role::Arrow, if open { "▾" } else { "▸" }));
            head.push(text(26., cy + 4., At::Start, role, t));
            if tell {
                head.push(text(nx as f64, cy + 4., At::Start, Role::Conc, word));
            }
        } else {
            let x = if pressed { 26. } else { 16. };
            let t = fit_w(name, sc.lw - x - 6., fs, true, sc.measure);
            if mark && top.contains(&n) {
                head.push(pill(x, cy, h, (sc.measure)(&t, fs, true)));
            }
            head.push(text(x as f64, cy + 4., At::Start, role, t));
        }
        if sc.rw > 0. {
            let (avg, wait, pd) = sc.stat(*lane);
            let t = lt_text(avg);
            let x = sc.xr() + 12.;
            let wx = x + if even { avg_w } else { m(t.clone(), ravg.font()) } + 8.;
            head.push(text(x, cy + 4., At::Start, ravg, t));
            if n > 0 {
                let t = format!("{pre}{}", lt_text(wait));
                if top.contains(&n) {
                    head.push(pill(wx as f32, cy, h, m(t.clone(), ravg.font()) as f32));
                    head.push(Item::Text { x: wx as f32, y: cy as f32 + 4., at: At::Start, role: ravg, text: t, color: Some(TOP_INK) });
                } else {
                    head.push(text(wx, cy + 4., At::Start, rwait, t));
                }
            }
            head.push(text(sc.xr() + sc.rw as f64 - 8., cy + 4., At::End, ravg, pd_text(pd)));
        }
        let mut bands = vec![];
        for (k, band) in l.bands[n].iter().enumerate() {
            let Some(e) = band.1.filter(|_| l.bands[n].len() > 1) else { continue };
            let (by, bh, _) = l.band_at[band];
            let (by, lw) = (by as f32, sc.lw);
            if k > 0 {
                bands.push(Item::Line { p: [lw - 4., by, sc.xr() as f32, by], kind: Rule::Band });
            }
            bands.push(Item::Line { p: [lw - 3., by + 1.5, lw - 3., by + bh as f32 - 1.5], kind: Rule::BandKey });
            bands.push(text(lw as f64 - 7., mid(by as f64, bh) + 4., At::End, Role::Band, sc.name(e)));
        }
        out.push(Lane { y: y as f32, h: h as f32, cy: cy as f32, alt: n % 2 == 1, head, bands });
    }
    out
}

/// 平均の待ちがいちばん長いレーン（見せる桁で同じなら全部。どれも同じなら無し。最初の工程に待ちは無い）
fn longest_waits(sc: &Scene) -> Vec<usize> {
    let ws: Vec<(usize, f64)> =
        sc.lanes.iter().enumerate().skip(1).filter_map(|(n, i)| Some((n, sc.stat(*i).1.filter(|w| *w > 0.)?))).collect();
    let most = lt_text(Some(ws.iter().map(|x| x.1).fold(0., f64::max)));
    let top: Vec<usize> = ws.iter().filter(|x| lt_text(Some(x.1)) == most).map(|x| x.0).collect();
    if top.len() < ws.len() {
        top
    } else {
        vec![]
    }
}

/// 字（左の端 x・真ん中 cy・幅 w）の後ろの札。段からはみ出さない
fn pill(x: f32, cy: f64, h: f64, w: f32) -> Item {
    let tall = h.min(16.) as f32;
    Item::Top { x: x - 4., y: cy as f32 - tall / 2., w: w + 8., h: tall }
}

/// 右の欄の見出し
fn right_head(sc: &Scene, g: &mut Vec<Item>) {
    if sc.rw == 0. {
        return;
    }
    let m = |t: &str| (sc.measure)(t, 11., true) as f64;
    let sub = |t: &str| (sc.measure)(t, 11., false) as f64;
    let (x, r, y) = (sc.xr() + 12., sc.xr() + sc.rw as f64 - 8., sc.ty as f64);
    g.push(text(x, y, At::Start, Role::Head, "平均の作業"));
    g.push(text(x + m("平均の作業") + 6., y, At::Start, Role::HeadSub, "待ち"));
    g.push(text(r - sub("回/日") - 3., y, At::End, Role::Head, "日量"));
    g.push(text(r, y, At::End, Role::HeadSub, "回/日"));
}

/// 目盛り・日の線・いまの線
fn axis(sc: &Scene, l: &Layout, g: &mut Vec<Item>) {
    let (lw, xr, ty, bottom) = (sc.lw as f64, sc.xr(), sc.ty as f64, l.bottom as f32);
    let w = |t: &str, fs: f32, b: bool| (sc.measure)(t, fs, b) as f64;
    let per_h = sc.tw as f64 / ((sc.x1 - sc.x0) / HOUR);
    // 左の端は、拡大できる手がかり（名前の欄の上。なぞって拡大する段で書く）の字の続きに見えない所から
    let zoomed = sc.range.zoomed();
    let hint = ["↔ なぞって拡大", "↔ 拡大"]
        .into_iter()
        .map(|t| (t, 8. + w(t, 11., true)))
        .find(|(_, e)| !zoomed && *e <= lw - if sc.elapsed { 23. } else { 6. });
    let from = (lw - 8.).max(hint.map_or(f64::NEG_INFINITY, |(_, e)| e + 14.));
    if let Some((t, _)) = hint {
        g.push(text(8., ty, At::Start, Role::Hint, t));
    }
    // 拡大中は、左上の札の右に元の範囲の帯と、いま見ている窓（全体のどこを見ているか）
    let chip =
        if zoomed { lw + 2. + w(&format!("拡大中 {}⟲ 元の範囲", zoom_text(sc)), 12., true) + 30. } else { f64::NEG_INFINITY };
    let day_y = 11. + sc.ov as f64;
    if zoomed {
        let (ox, (f0, f1)) = (lw.max(chip + 6.), sc.range.full);
        let (ow, y) = ((xr - ox).max(0.), sc.ov - 14.);
        let wx = |t: f64| ox + (t - f0) / (f1 - f0) * ow;
        g.push(Item::Over { x: ox as f32, y, w: ow as f32, on: false });
        g.push(Item::Over { x: wx(sc.x0) as f32, y, w: (wx(sc.x1) - wx(sc.x0)).max(4.) as f32, on: true });
    }
    let inside = |x: f64, t: &str| {
        let half = w(t, 12., false) / 2.;
        x - half >= from && x + half <= xr
    };
    let line = |x: f64, y0: f32, kind: Rule| Item::Line { p: [x as f32, y0, x as f32, bottom], kind };
    if sc.elapsed {
        let step = [1, 2, 3, 6, 12, 24, 48, 72, 168].into_iter().find(|h| per_h * *h as f64 >= 44.).unwrap_or(336);
        let mut h = (sc.x0 / HOUR / step as f64).ceil() as i64 * step;
        while h as f64 * HOUR <= sc.x1 {
            let x = sc.x(h as f64 * HOUR);
            let lb = format!("{h}h");
            g.push(line(x, sc.ax, Rule::Grid));
            if inside(x, &lb) {
                g.push(text(x, ty, At::Middle, Role::Tick, lb));
            }
            h += step;
        }
        // 名前の欄が狭くて手がかりが入らないときは、軸の説明に続けて言う
        let word = "ロットごとに最初の作業開始を 0 にそろえた経過時間";
        let more = format!("{word}（目盛りをなぞって拡大）");
        let says = [more.as_str(), word].into_iter().skip((zoomed || hint.is_some()) as usize);
        if let Some(t) = says.into_iter().find(|t| xr - lw >= w(t, 12., true)) {
            g.push(text(lw, day_y, At::Start, Role::Day, t));
        }
        return;
    }
    let step = [1, 2, 3, 4, 6, 12, 24].into_iter().find(|h| per_h * *h as f64 >= 30.).unwrap_or(24);
    let now = sc.now.filter(|n| *n > sc.x0 && *n < sc.x1).map(|n| sc.x(n));
    let now_l = now.map_or(f64::INFINITY, |x| x - 3. - w("いま", 11., true) - 4.);
    // 日の線と日付は、「10/30」が入る間隔（日）に間引く（7 日からは月曜にそろう）
    let wd = w("10/30", 12., true) + 6.;
    let days = [1, 2, 3, 5, 7, 14, 28].into_iter().find(|n| per_h * 24. * *n as f64 >= wd).unwrap_or(56);
    // 「いま」の字に触れる時刻は出さない（赤い字の下に数字が半分のぞいた）
    let hits_now = |x: f64, t: &str| now.is_some_and(|n| x + w(t, 12., false) / 2. > now_l && x - w(t, 12., false) / 2. < n + 2.);
    let day_on = |t: f64| ((t / DAY).floor() as i64 - 4).rem_euclid(days) == 0;
    let mut t = (sc.x0 / HOUR).floor() * HOUR + HOUR;
    // 曜日は、どの日付にも入るときだけ付ける（字の幅の差で、付く日と付かない日が混ざった）
    let mut now_word = "いま".to_string();
    let first_day = (sc.x0 / DAY).floor() * DAY;
    let marks = (0..=((sc.x1 - first_day) / DAY) as i64).map(|n| first_day + n as f64 * DAY).filter(|t| day_on(*t));
    let week = marks.map(|t| w(&day_text(t), 12., true)).fold(0., f64::max) + 6. <= per_h * 24. * days as f64;
    let forms = |t: f64| {
        let full = day_text(t);
        let short = full.split('(').next().unwrap_or("").to_string();
        if week {
            vec![full, short]
        } else {
            vec![short]
        }
    };
    // 最後の日付が「いま」の字に触れて入らないときは、「10/3 いま」と 1 つにする（線だけが残り、何日か分からなかった）
    let mut day_l = now_l;
    let last = now.and_then(|n| {
        let x1 = sc.now.unwrap_or(0.);
        // 添えるのは今日の日付だけ（日付を間引いた長い期間で、何日も前の日付を「いま」に付けない）
        let d = Some((x1 / DAY).floor() * DAY).filter(|t| day_on(*t) && *t > sc.x0)?;
        let short = day_text(d).split('(').next().unwrap_or("").to_string();
        let word = format!("{short} いま");
        let left = n - 3. - w(&word, 11., true) - 4.;
        let before = (d - days as f64 * DAY).max(sc.x0);
        let free = sc.x(before) + 3. + w(forms(before).last().unwrap(), 12., true) <= left;
        (w(&short, 12., true) > now_l - sc.x(d) - 4. && free).then_some((d, word, left))
    });
    let last_day = last.as_ref().map(|l| l.0);
    if let Some((_, word, left)) = last {
        (now_word, day_l) = (word, left);
    }
    while t <= sc.x1 {
        let (h, x) = (when(t).hour(), sc.x(t));
        if h == 0 && day_on(t) {
            g.push(line(x, sc.ax, Rule::Day));
            // 日付の字は、次の日の線と「いま」の字の手前までに入る形で。入らなければ出さない
            let room = sc.x(sc.x1.min(t + days as f64 * DAY)).min(if now.is_some_and(|n| n > x) { day_l } else { f64::INFINITY }) - x - 4.;
            if let Some(lb) = forms(t).into_iter().find(|s| last_day != Some(t) && w(s, 12., true) <= room) {
                g.push(text(x + 3., day_y, At::Start, Role::Day, lb));
            }
        }
        let lb = h.to_string();
        if h % step == 0 && (h > 0 || step < 24) && inside(x, &lb) && !hits_now(x, &lb) {
            g.push(text(x, ty, At::Middle, Role::Tick, lb));
        }
        t += HOUR;
    }
    let next = sc.x((sc.x0 / DAY).floor() * DAY + DAY);
    let first = forms(sc.x0).remove(0);
    if next - lw > w(&first, 12., true) + 10. {
        g.push(text(lw + 2., day_y, At::Start, Role::Day, first));
    }
    if let Some(x) = now {
        g.push(line(x, sc.ty + 4., Rule::Now));
        g.push(text(x - 3., day_y, At::End, Role::Now, now_word));
    }
}

/// 最初のキーの値（鋳造番号）の帯: まとまりの最初の作業開始の所に 1 回。2 段に互い違いに置き、入らなければ後ろの区切りだけにする
fn key_heads(sc: &Scene, l: &Layout, xr: f64, g: &mut Vec<Item>) {
    if !sc.heads {
        return;
    }
    let mut first: Vec<(&str, f64, usize)> = vec![];
    for li in &l.lots {
        let lot = &sc.all[*li];
        let (k, x) = (lot.parts[0].as_str(), sc.x(lot.start));
        match first.iter_mut().find(|f| f.0 == k) {
            Some(f) => f.1 = f.1.min(x),
            None => first.push((k, x, *li)),
        }
    }
    first.sort_by(|a, b| a.1.total_cmp(&b.1));
    // 拡大した範囲の左から続く値は、いちばん後に入った 1 つだけを左の端に
    let lw = sc.lw as f64;
    let before = first.iter().rfind(|f| f.1 < lw).map(|f| f.2);
    first.retain(|f| f.1 <= sc.xr() && (f.1 >= lw || Some(f.2) == before));
    // 名の入らなかった数も出す（黙って抜けると、描いていないように見える）。その字の入る所が残らなければ、下の段の名をその分だけ手前で止める
    // 「いま」の線にも重ねない
    let end = sc.now.map(|t| sc.x(t) - 4.).unwrap_or(xr).min(xr);
    let (row, left) = head_row(sc, &first, [xr; 2], end);
    let more = |n: usize| (sc.measure)(&format!("ほか {n}"), 11., true) as f64 + 10.;
    let row = if left > 0 && !row.iter().any(|t| matches!(t, Item::Text { role: Role::Key, text, .. } if text.starts_with("ほか "))) {
        head_row(sc, &first, [xr, end - more(first.len())], end).0
    } else {
        row
    };
    g.extend(row);
}

/// まとまりの名の 2 段（段ごとの右の端 xrs まで）と、名の入らなかった数
fn head_row(sc: &Scene, first: &[(&str, f64, usize)], xrs: [f64; 2], end: f64) -> (Vec<Item>, usize) {
    // 全部の字で半分も出せないときだけ、どの名も後ろの区切り（-120 など）だけにする（全部の字と混ぜない）
    let (g, left) = head_words(sc, first, xrs, end, false);
    if left * 2 <= first.len() {
        return (g, left);
    }
    let (h, less) = head_words(sc, first, xrs, end, true);
    if less < left {
        (h, less)
    } else {
        (g, left)
    }
}

fn head_words(sc: &Scene, first: &[(&str, f64, usize)], xrs: [f64; 2], end: f64, short: bool) -> (Vec<Item>, usize) {
    let mut g = vec![];
    let mut right = [sc.lw as f64 - 4.; 2];
    let mut left = 0;
    'key: for &(k, x0, li) in first {
        let tail = k.rfind(['-', '_', '/', ' ', '.']).map_or(k, |i| &k[i..]);
        for word in [if short { tail } else { k }] {
            let w = (sc.measure)(word, 11., true) as f64;
            // 前の字に少し重なるだけなら、右へずらして同じ段に置く
            let place = |r: f64, xr: f64| {
                let (x1, edge) = (x0.max(sc.lw as f64).min(xr - w), r + 6.);
                if x0 >= sc.lw as f64 && x1 < x0 - 48. {
                    None
                } else if x1 >= edge {
                    Some(x1)
                } else {
                    (edge - x1 <= HEAD_SLIDE && edge + w <= xr).then_some(edge)
                }
            };
            let Some((row, x)) = right.iter().enumerate().find_map(|(i, r)| Some((i, place(*r, xrs[i])?))) else { continue };
            g.push(Item::Text {
                x: x as f32,
                y: sc.ax - 16. + row as f32 * 12.,
                at: At::Start,
                role: Role::Key,
                text: word.into(),
                color: sc.by_key.then(|| sc.lot_color(li)),
            });
            right[row] = x + w;
            continue 'key;
        }
        left += 1;
    }
    let word = format!("ほか {left}");
    let w = (sc.measure)(&word, 11., true) as f64;
    if let Some(row) = [1, 0].into_iter().find(|r| left > 0 && right[*r] + 10. + w <= end) {
        g.push(text(right[row] + 10., (sc.ax - 16. + row as f32 * 12.) as f64, At::Start, Role::Key, word));
    }
    (g, left)
}

/// すべて広げる／すべてまとめる（名前の欄の上）
fn expand_all(sc: &Scene, l: &Layout, g: &mut Vec<Item>) {
    // 押して決めた後は、描けるロットが減って同時の作業が無くなっても残す（元の形に戻す口が消えていた）
    if !any_conc(sc, l) && (!sc.foldable || sc.exp["all"].is_null()) {
        return;
    }
    let open = l.folded.is_empty();
    let word = if open { "まとめる" } else { "広げる" };
    // 名前の欄が狭いときは、左右の余白を詰めて出す（まとめる口が消えると、レーンごとに押すしかない）
    let text_w = (sc.measure)(word, 12., true);
    let w = (text_w + 22.).min(sc.lw - 10.);
    if w < text_w + 4. {
        return;
    }
    let cy = sc.ax - 14.;
    g.push(Item::ExpAll { y: cy - 10., w, open });
    g.push(text((6. + w / 2.) as f64, cy as f64 + 4., At::Middle, Role::ExpAll, word));
}

/// 棒に入ったロットの数の置き方（役・x・寄せ）
type Put = (Role, f64, At);

/// 置いた数の字の箱（左・右・上・下）と、同じ棒の字を描く所（棒の印・置き方）
struct Placed {
    at: [f64; 4],
    bar: [f64; 3],
    put: Put,
}

/// 1 本のロット（糸 → 棒 → まとめた数 → 字）
fn lot(sc: &Scene, l: &Layout, k: usize, placed: &mut Vec<Placed>, hits: &mut Hits) -> Lot {
    let li = l.lots[k];
    let lot = &sc.all[li];
    let (c, xr, bh) = (sc.lot_color(li), sc.xr(), l.bh);
    let us: Vec<&Unit> = l.unit_of[k].iter().map(|i| &l.units[*i]).collect();
    let on = sc.pick.is(&lot.key);
    // 1 本だけ選んだときは、長い待ちに ▲
    let waits = if on && sc.pick.keys.len() == 1 { steps::waits(lot) } else { vec![] };
    let mut g = vec![];
    let mut marks = vec![];
    let mut prev: Option<usize> = None;
    for (i, st) in lot.steps.iter().enumerate() {
        let (lw, from) = (sc.lw as f64, prev.filter(|j| lot.steps[*j].end.is_some()));
        // 拡大した範囲の外だけを通る糸は描かない
        let seen = |j: &usize| {
            let (a, b) = (us[*j].b, us[*j].b.max(us[i].a));
            !(b <= lw || a >= xr)
        };
        if let Some(j) = from.filter(seen) {
            let (p, q) = (us[j], us[i]);
            let (y0, y1) = (l.y(p) as f32, l.y(q) as f32);
            let curve = sc.curve && (y1 - y0).abs() >= 0.5;
            let line = [p.b as f32, y0, p.b.max(q.a) as f32, y1];
            let color = if sc.mode == Color::Step { CATS[5] } else { c };
            g.push(Item::Thread { p: line, curve, color });
            hits.add(k, i, Part::Thread { p: line, curve, from: j });
            if steps::is_long(waits.get(i).copied().flatten(), steps::avg_wait(sc, st.eq)) {
                let (x, y) = ((line[0] + line[2]) / 2., (y0 + y1) / 2.);
                marks.push(Item::Wait { x, y });
                hits.add(k, i, Part::Wait { x, y, from: j });
            }
        }
        if st.end.is_some() || prev.is_none() {
            prev = Some(i);
        }
    }
    for (i, (st, u)) in lot.steps.iter().zip(&us).enumerate() {
        if u.out {
            continue;
        }
        let cy = l.y(u);
        let color = if sc.mode == Color::Step { sc.step_color(u.lane) } else { c };
        let (a, b) = (u.a.max(sc.lw as f64), u.b.min(xr));
        if st.end.is_none() {
            let r = bh as f32 / 2. + 1.;
            g.push(Item::Open { x: a as f32, y: cy as f32, r, color });
            hits.add(k, i, Part::Bead { r: [a as f32 - r, cy as f32 - r, 2. * r, 2. * r], n: u.n, batch: None });
            continue;
        }
        let bead = |p: f64, q: f64, r: f64| Item::Bead {
            x: p as f32,
            y: (cy - bh / 2.) as f32,
            w: (q - p) as f32,
            h: bh as f32,
            r: r.min(bh / 2.) as f32,
            color,
            run: st.run,
        };
        let batch = (u.n > 1).then(|| st.batch.as_str().into());
        let mut area = |p: f64, q: f64| {
            hits.add(
                k,
                i,
                Part::Bead { r: [p as f32, (cy - bh / 2.) as f32, (q - p) as f32, bh as f32], n: u.n, batch: Option::clone(&batch) },
            );
        };
        let word = u.n.to_string();
        let w = (sc.measure)(&word, 11., true) as f64;
        // 札は棒 [p, q] の中に収める（右の端は 1px 内側。はみ出すと、隣の作業とのすき間が埋まって 1 本の棒に見える）
        let put = |(role, x, at): Put, (p, q): (f64, f64)| {
            let y = (cy + 3.8) as f32;
            let (x0, x1) = ((x - w - 3.).max(p), if x > q { x + 3. } else { (x + 3.).min(q - 1.) });
            let chip = (role == Role::CountChip).then_some(Item::Chip { x: x0 as f32, y, w: (x1 - x0) as f32, color });
            chip.into_iter().chain([Item::Text { x: x as f32, y, at, role, text: word.clone(), color: None }])
        };
        // 字の右の端: 棒の右の端から 4px。狭い棒では真ん中
        let end = |(p, q): (f64, f64)| q - NUM_PAD.min((q - p - w) / 2.);
        if u.fold {
            // 選んだ作業どうしが重なる所は、分けて描く（全体の枠も出さない）
            let over = l.over.get(&l.unit_of[k][i]).filter(|_| on);
            let vs: Vec<(f64, f64)> =
                over.unwrap_or(&u.vis).iter().map(|v| (v.0.max(sc.lw as f64), v.1.min(xr))).filter(|v| v.1 > v.0).collect();
            // 一部が隠れた作業は、選ぶと隠れた所も含めて描き、触れても選んでも本当の始め〜終わりを枠で示す
            let part = over.is_none() && u.vis_w() < u.b - u.a - 0.5;
            let vs = if part && on { vec![(a, b)] } else { vs };
            vs.iter().for_each(|v| area(v.0, v.1));
            g.extend(vs.iter().map(|v| bead(v.0, v.1, 2.)));
            if part {
                let own = Item::Own { x: a as f32 - 1., y: (cy - bh / 2.) as f32 - 1.5, w: (b - a) as f32 + 2., h: bh as f32 + 3. };
                marks.push(own);
            }
            if u.end_hid() && u.b <= xr && l.marks(sc) {
                g.push(Item::End { x: b as f32, y: (cy + bh / 2. + 1.5) as f32, color });
            }
            let chip = bh < BH_IN;
            let role = if chip { Role::CountChip } else { Role::Count };
            if let Some(v) = vs.iter().find(|v| u.n > 1 && v.1 - v.0 > w + NUM_PAD) {
                g.extend(put((role, if chip && st.run { v.0 + w + 3. } else { end(*v) }, At::End), *v));
            } else if let Some(v) = vs.iter().max_by(|p, q| (p.1 - p.0).total_cmp(&(q.1 - q.0))).filter(|v| u.n > 1 && v.1 - v.0 >= DOT) {
                // 数の入らない棒は「・」（何も書かないと、1 ロットの棒と見分けられない）
                g.push(text((v.0 + v.1) / 2., cy + 3.8, At::Middle, Role::Count, "·"));
            }
            continue;
        }
        area(a, b);
        g.push(bead(a, b, 3.));
        if u.n < 2 {
            continue;
        }
        // 同じ棒（同じ所）の字は、先に決めた所に描く
        let bar = [a, b, cy];
        if let Some(q) = placed.iter().find(|q| q.bar == bar) {
            g.extend(put(q.put, (a, b)));
            continue;
        }
        // 棒の中 → 棒の右の外 → 棒の右の端に棒と同じ色の札で（縦に詰んだ棒は、左へずらして互い違いに）
        let step = w + 14.;
        let now = sc.now.map(|n| sc.x(n)).filter(|x| *x > b).unwrap_or(f64::INFINITY);
        let mut tries = vec![];
        if bh >= BH_IN && b - a > w + 8. {
            tries.push((Role::Count, b - 4., At::End));
        }
        // 作業中の棒は縞を隠さないよう左の端に。縞の残る幅が無ければ出さない
        if st.run && bh < BH_IN {
            if b - a > w + 16. {
                tries.push((Role::CountChip, a + w + 3., At::End));
            }
        } else if b - a > w + 4. {
            // 細い棒は、まず棒の右の端の札で置き場をそろえる
            tries.push((Role::CountChip, end((a, b)), At::End));
        }
        // 棒の外の字に日の点線が重なるときは、線の右まで送る
        let day = l.days.iter().find(|x| **x > b + 1. && **x < b + 3. + w + 1.);
        let room = |out: f64, gap: f64| l.th >= 7 && u.next.min(xr).min(now) - out > w + gap;
        let out = day.map_or(b + 3., |x| x + 3.);
        // 送った先が自分の棒より次の棒に近いなら置かない（次の棒の数に見える）
        if room(out, if day.is_some() { (2. * (out - b)).max(7.) } else { 7. }) {
            tries.push((Role::CountOut, out + w, At::End));
        }
        tries.extend(
            [1., 2., 0.5, 1.5, 1.25, 0.75, 1.75]
                .iter()
                .filter(|k| !st.run && b - a > w + 4. + *k * step)
                .map(|k| (Role::CountChip, b - 2. - k * step, At::End)),
        );
        // 隣の段の札にわずかに触れるだけなら、棒の右の端から少しはみ出して置く
        if !st.run && b - a > w + 4. && u.next.min(xr).min(now) > b + 7. {
            tries.push((Role::CountChip, b + 2., At::End));
        }
        if day.is_some() && room(b + 3., 7.) {
            tries.push((Role::CountOut, b + 3. + w, At::End));
        }
        for (role, x, at) in tries {
            let x0 = if at == At::End { x - w } else { x };
            // 札は字の左右に余白がある（隣の段の札と角が触れない分も空ける）
            let pad = if role == Role::CountChip { 3.5 } else { 0. };
            let r = [x0 - pad, x0 + w + pad, cy - 7., cy + 7.];
            if placed.iter().any(|q| q.at[0] < r[1] && r[0] < q.at[1] && q.at[2] < r[3] - 2. && r[2] < q.at[3] - 2.) {
                continue;
            }
            placed.push(Placed { at: r, bar, put: (role, x, at) });
            g.extend(put((role, x, at), (a, b)));
            break;
        }
    }
    // 字: 最初の棒の左（前の棒との間に入るとき）
    let word = sc.label_of(lot);
    let (u, ww) = (us[0], (sc.measure)(&word, 11., true) as f64 + 6.);
    let at = [u.a - ww + 3., u.a - 3., l.y(u) - 7., l.y(u) + 7.];
    // 隣の段の字と縦に触れる所には置かない
    let free = !placed.iter().any(|q| q.at[0] < at[1] && at[0] < q.at[1] && q.at[2] < at[3] - 2. && at[2] < q.at[3] - 2.);
    // 段が細いときは、隣の段の棒と並ぶ所にも置かない（字が上下の棒に挟まれて読めない）
    let clear =
        || l.th >= 9 || !l.units.iter().any(|q| q.band == u.band && q.track.abs_diff(u.track) == 1 && q.a < at[1] + 3. && at[0] - 3. < q.b);
    if !word.is_empty() && u.a - sc.lw as f64 > ww && u.a <= xr && u.room > ww + 4. && free && clear() {
        placed.push(Placed { at, bar: [f64::NAN; 3], put: (Role::Label, 0., At::End) });
        g.push(Item::Text {
            x: u.a as f32 - 3.,
            y: (l.y(u) + 3.8) as f32,
            at: At::End,
            role: Role::Label,
            text: word,
            // 何本も入った棒は最後のロットの色なので、名の色を棒と違えない
            color: (sc.mode != Color::Step && u.n < 2).then_some(c),
        });
    }
    g.append(&mut marks);
    Lot { key: lot.key.clone(), items: g, on, hot: false, lead: on && lot.key == sc.pick.focus }
}

/// 何本も選んだとき、まとめた帯で選んだ作業どうしが重なる所: 後に始まった作業を上に、重ねずに分けて描く（重ならない作業は無し）。
/// どれも全部の長さで描くと、数の札がぶつかって「43」のように読めた
fn pick_over(sc: &Scene, l: &Layout) -> HashMap<usize, Vec<(f64, f64)>> {
    let mut out = HashMap::new();
    if sc.pick.keys.len() < 2 {
        return out;
    }
    let on = l.lots.iter().zip(&l.unit_of).filter(|(i, _)| sc.pick.is(&sc.all[**i].key));
    let mut us: Vec<usize> = on.flat_map(|(_, us)| us.iter().copied()).filter(|i| l.units[*i].fold).collect();
    us.sort_unstable();
    us.dedup();
    us.sort_by(|i, j| l.units[*i].a.total_cmp(&l.units[*j].a).then_with(|| l.units[*i].ta.total_cmp(&l.units[*j].ta)));
    for (k, i) in us.iter().enumerate() {
        let u = &l.units[*i];
        let later = us[k + 1..].iter().map(|j| &l.units[*j]).filter(|v| v.band == u.band);
        let vis = later.fold(vec![(u.a, u.b)], |vis, v| uncover(vis, (v.a, v.b)));
        if vis != [(u.a, u.b)] {
            out.insert(*i, vis);
        }
    }
    out
}

/// 上に重なる作業の下になった所を除く（0.5px 以下の切れ端は捨てる）
fn uncover(vis: Vec<(f64, f64)>, (a, b): (f64, f64)) -> Vec<(f64, f64)> {
    vis.into_iter()
        .flat_map(|(x0, x1)| if b <= x0 || a >= x1 { vec![(x0, x1)] } else { vec![(x0, a), (b, x1)] })
        .filter(|(a, b)| b - a > 0.5)
        .collect()
}

/// 近い印のまとまり（左の端・数・頭の作業）
type Near<'a> = Vec<(f64, usize, &'a Unit)>;

/// 後の作業に丸ごと隠れた作業の印（棒の上の「+n」。近い印は 1 つにまとめる）
fn hidden(sc: &Scene, l: &Layout) -> Vec<Item> {
    if !l.marks(sc) {
        return vec![];
    }
    let mut g = vec![];
    for (x, n, u) in near(sc, l).into_iter().flat_map(|q| q.1) {
        let top = l.y(u) - l.bh / 2.;
        g.push(Item::Hidden { x: x as f32, y: top as f32, w: 20., lane: u.lane });
        g.push(text(x, top - 2., At::Middle, Role::Hidden, format!("+{n}")));
    }
    g
}

/// 隠れた作業を、帯ごとに近い物どうしでまとめる
fn near<'l>(sc: &Scene, l: &'l Layout) -> Vec<(Band, Near<'l>)> {
    let mut by: Vec<(Band, Near)> = vec![];
    for u in l.units.iter().filter(|u| u.fold && !u.out && u.vis_w() < HID) {
        let x = u.a.clamp(sc.lw as f64, sc.xr());
        let i = by.iter().position(|q| q.0 == u.band).unwrap_or_else(|| {
            by.push((u.band, vec![]));
            by.len() - 1
        });
        match by[i].1.iter_mut().find(|m| (m.0 - x).abs() <= HID_GAP) {
            Some(m) => m.1 += 1,
            None => by[i].1.push((x, 1, u)),
        }
    }
    by
}

/// 色の凡例（いまの色分けの値と色。8 つまで）
fn legend(sc: &Scene) -> (Vec<(Vec<u32>, String)>, usize) {
    let one = |c: u32, t: &str| (vec![c], if t.is_empty() { "（空欄）".to_string() } else { t.to_string() });
    let cut = |all: Vec<(Vec<u32>, String)>| {
        let more = all.len().saturating_sub(LEGEND_MAX);
        (all.into_iter().take(LEGEND_MAX).collect(), more)
    };
    match sc.mode {
        Color::Step => cut(sc.lanes.iter().map(|i| one(sc.step_color(*i), sc.lane_name(*i))).collect()),
        Color::Lt => {
            let here = (0..sc.groups.len()).filter(|i| sc.of.contains(i));
            cut(here.map(|i| one(sc.colors[i], &sc.groups[i])).collect())
        }
        Color::Col => cut(sc.groups.iter().zip(&sc.colors).map(|(g, c)| one(*c, g)).collect()),
        _ if sc.by_key => (vec![(ALT2.to_vec(), format!("隣の{}を 2 色で{}", sc.keys[0], foot::ALT))], 0),
        // 色を使い切らない本数なら、色ごとの名を言う（合金をキーにすると 4 色で、どの色がどれか分からなかった）
        _ if sc.groups.len() <= LEGEND_MAX => {
            let name = |k: &String| sc.all.iter().find(|l| l.key == *k).map_or(k.clone(), |l| l.parts.join(" "));
            cut(sc.groups.iter().zip(&sc.colors).map(|(g, c)| one(*c, &name(g))).collect())
        }
        _ => (vec![(CATS[..3].to_vec(), "ロットごとに 8 色を回す".into())], 0),
    }
}

/// 図に棒のロットの数を書いたか・数の入らない棒の「·」があるか
fn told(lots: &[Lot]) -> (bool, bool) {
    let count = |i: &Item| match i {
        Item::Text { role: Role::Count | Role::CountOut | Role::CountChip, text, .. } => Some(text == "·"),
        _ => None,
    };
    let of = |dot: bool| lots.iter().flat_map(|x| &x.items).any(|i| count(i) == Some(dot));
    let word = of(false);
    (word, word && of(true))
}

/// 記号の凡例（入らなければ後ろから外す）
fn keys(sc: &Scene, l: &Layout, lots: &[Lot], thread: bool, w: f32) -> Vec<(Key, String)> {
    let mut out = vec![(Key::Bead, "工程の作業".to_string())];
    let mut add = |on: bool, k: Key, t: &str| {
        if on {
            out.push((k, t.into()));
        }
    };
    let any = |f: &dyn Fn(&Unit) -> bool| l.units.iter().filter(|u| !u.out).any(f);
    let steps = |f: &dyn Fn(&Step) -> bool| l.lots.iter().any(|i| sc.all[*i].steps.iter().any(f));
    let (word, skip) = told(lots);
    let of = if skip { "同じ作業のロット（· は省略）" } else { "同じ作業のロット" };
    add(word, Key::Word("n"), of);
    add(l.marks(sc) && any(&|u| u.fold && u.vis_w() < HID), Key::Word("+n"), "隠れた作業");
    add(l.marks(sc) && any(&|u| u.end_hid() && u.b <= sc.xr()), Key::End, "隠れた終わり");
    add(thread, Key::Thread(sc.curve), "待ち（次の工程まで）");
    add(!longest_waits(sc).is_empty(), Key::Top, "待ちが最長の工程");
    add(l.lots.iter().any(|i| sc.all[*i].state == "run"), Key::Run, "作業中");
    add(steps(&|s| s.no_end), Key::Open, "終了の記録なし");
    // 棒の横の名が何の値か（いちばん左上の名を見本に）
    let name = |i: &Item| if let Item::Text { role: Role::Label, text, .. } = i { Some(text.clone()) } else { None };
    if let Some(t) = lots.iter().flat_map(|l| &l.items).find_map(name).filter(|_| !sc.label_name.is_empty()) {
        out.push((Key::Name(t), sc.label_name.clone()));
    }
    if l.dense {
        out.push((Key::Word(""), "重ねて表示".into()));
    }
    let m = sc.measure;
    let item = |(k, t): &(Key, String)| {
        let mark = match k {
            Key::Word("") => 0.,
            // 太字の後ろの余白 4 と間 4
            Key::Word(x) => m(x, 11., true) + 8.,
            Key::Name(x) => m(x, 11., true) + 8.,
            Key::End => 6.,
            Key::Open => 13.,
            _ => 16.,
        };
        mark + m(t, 11.5, false)
    };
    while out.len() > 1 && out.iter().map(item).sum::<f32>() + 12. * (out.len() - 1) as f32 > w + 1. {
        out.pop();
    }
    out
}

/// 組みと答えから図を決める。p の _lg … この画面のあいだだけの形（all・lanes: 広げるか・front: 前から描く）
/// 送る箱の見える下の端（bottom。図の座標）より下に残るレーンの知らせ（無ければ空）
/// lanes はレーンの上の端と高さ、end はいちばん下まで送ったか。下の端が出ているか、名前が淡く消えた所に入ったレーンを「あと」に数える
pub fn rest(lanes: impl Iterator<Item = (f32, f32)>, bottom: f32, end: bool) -> String {
    match lanes.filter(|(y, h)| y + h > bottom + 4. || y + h / 2. + 5. > bottom - CUE / 2.).count() {
        n if n == 0 || end => String::new(),
        n => format!("▼ あと {n} レーン"),
    }
}

pub fn flow(p: &Value, d: &Value, w: f32, h: f32, measure: Measure) -> Flow {
    let now = sec(&d["now"]);
    let all = read_lots(d, now);
    if all.is_empty() {
        let empty = NO_LOTS.into();
        return Flow { empty, ..Default::default() };
    }
    // 選んだロットの工程表を図の下に出すか（工程表のパネルが同じボードにあるときは出さない）
    let pick = Pick::read(p);
    let mut focus = all.iter().position(|l| l.key == pick.focus).filter(|_| p["_lg"]["pick"]["drawer"] == true);
    let place = |w: f32, drawer: bool| {
        let sc = scene(p, d, &all, w, measure);
        let base = (h - sc.ax - FOOT) as f64;
        let (det, l) = room(&sc, fit(&sc, base), base, if drawer { steps::drawer_h(&all, h) as f64 } else { 0. });
        let view = base - det;
        let over = sc.scroll && l.bottom + 2. > view + sc.ax as f64 + 0.5;
        (sc, l, over, view, det)
    };
    let (mut sc, mut l, mut over, mut view, mut det) = place(w, focus.is_some());
    // 引き出しを出すと図のレーンが入らない（スクロールで全部なら、見える所が 3 レーンほどに満たない）低いパネルでは出さない（下の段の札か、描いた数の所で選んだロットを言う）
    let roomy = if over { view >= SCROLL_MIN } else { l.bottom <= sc.ax as f64 + view + 1. };
    if focus.is_some() && !roomy {
        focus = None;
        (sc, l, over, view, det) = place(w, false);
    }
    // 図の下に、下の段と記号の凡例が実際に入るか（FOOT は余白も入れた高さ）。下の段を出さなくても入らなければ、図だけを送る箱に入れる
    let spills = |l: &Layout, foot: f32| l.bottom as f32 + 2. + foot > h + 1.;
    let mut low = if focus.is_some() { 0 } else { spills(&l, FOOT_ROW + KEY_GAP + KEY_ROW) as u8 + spills(&l, FOOT_ROW) as u8 };
    let clip = focus.is_none() && !over && spills(&l, 0.);
    // 送る箱に入るときは、送りの棒の幅だけ細く描き直す
    if over || clip {
        (sc, l, over, view, det) = place(w - SB, focus.is_some());
    }
    if over {
        low = (view < TINY as f64) as u8;
        view += (low as f32 * (KEY_GAP + KEY_ROW)) as f64;
    } else if clip {
        view = (h - sc.ax) as f64;
        if view >= (CUT_MIN + REST_ROW) as f64 {
            view -= REST_ROW as f64;
        }
    }
    let mut head = vec![];
    right_head(&sc, &mut head);
    axis(&sc, &l, &mut head);
    l.days = head.iter().filter_map(|i| if let Item::Line { p, kind: Rule::Day } = i { Some(p[0] as f64) } else { None }).collect();
    expand_all(&sc, &l, &mut head);
    l.over = pick_over(&sc, &l);
    let mut placed = vec![];
    let mut hits = Hits::default();
    let mut lots: Vec<Lot> = (0..l.lots.len()).map(|k| lot(&sc, &l, k, &mut placed, &mut hits)).collect();
    let count = d["count"].as_u64().map_or(all.len(), |n| n as usize).max(all.len());
    let n = lots.len();
    // 低いパネルでは、描いた数をまとまりの名の段の右の端に出す。「いま」の線に重ねず、名はその手前まで
    let told_pick = (low == 2).then(|| pick.told(&all, (n, count), &|t| measure(t, 12., true) <= sc.tw * LOW_MAX)).flatten();
    let few = told_pick.clone().unwrap_or_else(|| format!("{n}／{count} ロット"));
    // 凡例の出ない低いパネルでの、棒の数の意味
    let (word, skip) = told(&lots);
    let pill = head.iter().any(|i| matches!(i, Item::ExpAll { .. }));
    let mut notes: Vec<String> =
        (word && told_pick.is_none()).then(|| format!("数字＝ロット数{}", if skip { "（· は省略）" } else { "" })).into_iter().collect();
    if told_pick.is_none() && lots.iter().any(|l| l.items.iter().any(|i| matches!(i, Item::Open { .. }))) {
        notes.push("◇＝終了の記録なし".into());
    }
    let few_n = low == 2 && (n < count || told_pick.is_some());
    // 名の段では名を減らさないよう 1 つだけ、名の無い段では入るだけ言う
    let wide = |t: &str| measure(t, 11., false) as f64;
    let shown_to = sc.lw as f64 + if few_n { measure(&few, 12., true) as f64 + 14. } else { 0. };
    while notes.len() > 1 && (sc.heads || shown_to + wide(&notes.join("　")) > sc.xr()) {
        notes.pop();
    }
    let note_n = (low == 2 || low == 1 && pill).then(|| notes.join("　")).filter(|t| !t.is_empty());
    // 数を 1 つも書いていない図では、「·」も出さない（何の省略か分からない）
    if !word {
        lots.iter_mut().for_each(|l| l.items.retain(|i| !matches!(i, Item::Text { role: Role::Count, text, .. } if text == "·")));
    }
    let few_w = if few_n { measure(&few, 12., true) as f64 } else { 0. }.max(note_n.as_deref().map_or(0., &wide));
    // 右の平均の欄には入れない（見出しの続きに読める）
    let edge = if sc.rw > 0. { sc.xr() } else { sc.w as f64 };
    let few_x = sc.now.map(|t| sc.x(t) - 5.).filter(|x| *x > edge - few_w - 5.).unwrap_or(f64::INFINITY).min(edge);
    let aside = sc.heads && pill && (few_n || note_n.is_some());
    key_heads(&sc, &l, if aside { sc.xr().min(few_x - few_w - 8.) } else { sc.xr() }, &mut head);
    let order = match s(&p["ops"], "order") {
        "lead" => "LT の長い順",
        "key" => "キーの順",
        _ => "始まった順",
    };
    let note = if over {
        let of = if n >= count { format!("全 {n}") } else { format!("{n}／{count}") };
        Some(FitNote::All(format!("{of} ロット")))
    } else {
        (sc.front && (n < count || l.th < TH_FIT)).then_some(FitNote::Front)
    };
    let (legend, legend_more) = legend(&sc);
    let shown = (n < count || sc.front).then(|| (order.to_string(), n, count));
    let cue = if over { rest(l.lane_y.iter().map(|(y, h)| (*y as f32, *h as f32)), sc.ax + view as f32, false) } else { String::new() };
    let word = |t: &str| measure(t, 12., true);
    let color = face::button(&sc, p);
    let foot = foot::foot(
        &sc,
        &foot::Row {
            w,
            legend: &legend,
            legend_more,
            brief: match sc.mode {
                Color::Lt => true,
                Color::Step | Color::Col => false,
                _ => sc.by_key,
            },
            shown: shown.as_ref(),
            note: note.as_ref(),
            cue: &cue,
            color: &color,
            det: focus.is_some(),
        },
    );
    let folded: &[String] = if let Some(foot::Picked::Set { more, .. }) = &foot.pick { more } else { &[] };
    let face = face::face(&sc, p, &l.lots, folded);
    let tall = l.bottom as f32 + 2.;
    // 糸が横 1px に 1 本より多い図は、その分だけ淡くする（合金のような値をキーにすると、糸が灰色の帯になって棒も読めなかった）
    let strands: usize = l.lots.iter().map(|i| all[*i].steps.len().saturating_sub(1)).sum();
    // 横 1px に 2 本より多いと、淡くしても帯にしかならないので描かない
    let thread = if strands as f32 > sc.tw * 2. { 0. } else { (0.3 * sc.tw / strands.max(1) as f32).min(0.3) };
    let mut row_x = sc.lw;
    if few_n {
        // 名前の欄の上（「すべて広げる」の所）が空いていればそこ → その右 → まとまりの名の段なら図の右の端
        let (x, at) = match (pill, sc.heads) {
            (false, _) => (6., At::Start),
            (true, false) => (sc.lw, At::Start),
            (true, true) => (few_x as f32, At::End),
        };
        if x == sc.lw {
            row_x += word(&few) + 14.;
        }
        head.push(text(x as f64, sc.ax as f64 - if aside && note_n.is_some() { 17. } else { 10. }, at, Role::Low, few));
    }
    // 記号の凡例が出ないときも、棒の数が何かを言う（まとまりの名の段なら、描いた数の下。その幅は越えない）
    if let Some(t) = note_n.as_deref().filter(|_| aside) {
        head.push(text(few_x, sc.ax as f64 - 4., At::End, Role::LowNote, t));
    }
    if low == 2 && !sc.heads && sc.mode != Color::Step && legend_more == 0 && legend.iter().all(|x| x.0.len() == 1) {
        // 下の段が入らないときは、色の名を目盛りの下に（「すべて広げる」の右）。全部が入るときだけ
        let gap = word("■ ") as f64;
        let mut x = row_x as f64;
        let mut row = vec![];
        for (c, t) in &legend {
            row.push(Item::Text { x: x as f32, y: sc.ax - 10., at: At::Start, role: Role::LowKey, text: "■".into(), color: Some(c[0]) });
            row.push(text(x + gap, sc.ax as f64 - 10., At::Start, Role::LowKey, t.clone()));
            x += gap + word(t) as f64 + 10.;
        }
        if x - 10. <= sc.xr() {
            head.append(&mut row);
            row_x = x as f32;
        }
    }
    if let Some(t) = note_n.as_deref().filter(|t| !sc.heads && row_x as f64 + wide(t) <= sc.xr()) {
        head.push(text(row_x as f64, sc.ax as f64 - 10., At::Start, Role::LowNote, t));
        row_x += wide(t) as f32 + 14.;
    }
    // 何色かを回す色分け（ロットごとに 8 色 など）も、色の意味を言う（棒の数の意味の後ろ。「いま」の線の手前まで。短く「を回す」は省く）
    if let (2, false, [(cs, t)]) = (low, sc.heads, &legend[..]) {
        let (sw, t) = (word("■") + 1., t.trim_end_matches("を回す"));
        let edge = sc.now.map(|n| sc.x(n) - 4.).filter(|x| *x > row_x as f64).unwrap_or(f64::INFINITY).min(sc.xr());
        if cs.len() > 1 && (row_x + sw * cs.len() as f32 + 3. + word(t)) as f64 <= edge {
            for (i, c) in cs.iter().enumerate() {
                let x = row_x + sw * i as f32;
                head.push(Item::Text { x, y: sc.ax - 10., at: At::Start, role: Role::LowKey, text: "■".into(), color: Some(*c) });
            }
            let x = row_x + sw * cs.len() as f32 + 3.;
            head.push(text(x as f64, sc.ax as f64 - 10., At::Start, Role::LowKey, t));
        }
    }
    let keys = if low > 0 { vec![] } else { keys(&sc, &l, &lots, thread > 0., w) };
    let (lanes, over_marks) = (lanes(&sc, &l, low == 0 || sc.rw > 0.), hidden(&sc, &l));
    hits.finish(&sc, &l, (&lanes, &head, &over_marks), &lots, thread > 0.);
    // 指で触れている物: 触れたロットを浮かせ、説明を出す
    let hot = p["_lg"]["pick"]["hot"].as_array().and_then(|q| {
        let n = |i: usize| q.get(i).and_then(Value::as_f64).map(|x| x as f32);
        hits.at((n(0)?, n(1)?), q.get(2) == Some(&Value::Bool(true)))
    });
    let mut tip = vec![];
    if let Some(at) = hot {
        hits.hot(&sc, &l, at).into_iter().for_each(|k| lots[k].hot = true);
        tip = hits.tip(&sc, &l, &lanes, at);
    }
    // 糸を描かない図でも、触れた・選んだロットの糸は出す
    if thread == 0. {
        lots.iter_mut().filter(|l| !l.on && !l.hot).for_each(|l| l.items.retain(|i| !matches!(i, Item::Thread { .. })));
    }
    let drawer = focus.map(|li| steps::drawer(&sc, li, det as f32, w));
    Flow {
        w: sc.w,
        h: tall,
        ax: sc.ax,
        lw: sc.lw,
        tw: sc.tw,
        color,
        face,
        zoom: sc.range.zoomed().then(|| zoom_text(&sc)),
        range: Range { x: (sc.lw, sc.lw + sc.tw), ..sc.range },
        view: (over || clip).then(|| (view as f32).max(LANE as f32 * 2.)),
        lanes,
        head,
        lots,
        over: over_marks,
        dense: l.dense,
        thread,
        legend,
        legend_more,
        legend_n: foot.legend_n,
        hits: Rc::new(hits),
        tip,
        foot: Box::new(foot),
        drawer: drawer.map(Box::new),
        keys,
        shown,
        note,
        low,
        auto: sc.auto.get(),
        empty: String::new(),
    }
}

/// 題の横の札: ロットの数と、仕上がったロットの平均のリードタイム・その中の工程の割合。注意（終了の記録なし・同じキーの別ロット・
/// キーが空）は別の小札
pub fn badge(d: &Value) -> Badge {
    let n = |k: &str| d[k].as_i64().unwrap_or(0);
    let share = d["busyShare"].as_f64().map(|x| format!("・工程 {}%", (x * 100. + 0.5).floor())).unwrap_or_default();
    let tip = format!(
        "この期間のロット {} 本（作業中 {}）。平均のリードタイムと工程の割合は、仕上がった {} ロットで数えています",
        n("count"),
        n("running"),
        n("done")
    );
    let mut warns = vec![];
    // 静かな札は先に隠す。ほかは、題がまだ切れるとき注意の札の 1 件へ移す
    let mut add = |n: i64, full: String, brief: String, plain: bool, tip: String| {
        if n > 0 {
            warns.push(Warn { full, brief, plain, tip, folds: !plain });
        }
    };
    let x = n("noEnd");
    let why = d["why"].as_object().into_iter().flatten().map(|(k, n)| format!("{k} {n}")).collect::<Vec<_>>().join("・");
    let tail = "その工程は棒にできず、リードタイムも出せないことがあります";
    let tip1 = format!("作業終了の記録が無い工程のあるロット {x} 本（{why}）。{tail}");
    add(x, format!("終了の記録なし {x} ロット"), format!("記録なし {x}"), false, tip1);
    let x = n("split");
    let tip2 = format!(
        "同じキーの作業が {} 日より離れていたので、別のロットとして分けています（1 年で一周するロット番号なら、年などの列をキーに足すと確かになります）。該当 {x} ロット",
        n("splitDays")
    );
    add(x, format!("⚠ 同じキーの別ロット {x}"), format!("⚠ 別ロット {x}"), false, tip2);
    let x = n("noKey");
    let keys = arr(&d["keys"]).iter().filter_map(Value::as_str).collect::<Vec<_>>().join("・");
    let t = num(x as f64);
    let tip3 = format!("キーの列（{keys}）のどれかが空の作業 {t} 件は、ロットを見分けられないので数えず、描いていません");
    add(x, format!("キーが空 {t} 作業"), format!("空 {t}"), true, tip3);
    let sum = format!("平均 LT {}{share}", lt_text(d["avgLead"].as_f64()));
    Badge { rate: ["ロット".into(), num(n("count") as f64), sum, tip], no_end: None, warns, short: (false, false) }
}

/// この画面のあいだだけの見え方（レーンを広げる・まとめる・前から描く）。組みの選び・期間・条件を替えたら始めの形に戻る
/// 横の範囲（秒。経過時間の軸では、ロットごとの始まりから）
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Range {
    pub at: (f64, f64),
    pub full: (f64, f64),
    /// 図の左右の端（図の x）
    pub x: (f32, f32),
}

/// 横の範囲はこれより狭くしない（30 分）
const ZOOM_MIN: f64 = 1800.;
/// ホイールの 1 目盛りで見る範囲を縮める割合（戻すと逆数）
const WHEEL: f32 = 0.6;

impl Range {
    pub fn zoomed(&self) -> bool {
        self.at != self.full
    }

    /// 図の x（a〜b）を横の範囲いっぱいにする（なぞった所）。元の範囲より広げない
    pub fn zoom_to(&self, a: f32, b: f32) -> Act {
        let ((x0, x1), (l, r)) = (self.at, self.x);
        let t = |x: f32| x0 + ((x - l) / (r - l).max(1.)) as f64 * (x1 - x0);
        let (mut lo, mut hi) = (t(a.min(b)), t(a.max(b)));
        if hi - lo < ZOOM_MIN {
            let m = (lo + hi) / 2.;
            (lo, hi) = (m - ZOOM_MIN / 2., m + ZOOM_MIN / 2.);
        }
        let (f0, f1) = self.full;
        (lo, hi) = (lo.max(f0), hi.min(f1));
        Act::Zoom((hi - lo < f1 - f0 - 0.001).then_some((lo, hi)))
    }

    /// ホイール: 指の所（x）を中心に、1 目盛りずつ拡大・縮小
    pub fn zoom_by(&self, x: f32, closer: bool) -> Act {
        let k = if closer { WHEEL } else { 1. / WHEEL };
        self.zoom_to(x - (x - self.x.0) * k, x + (self.x.1 - x) * k)
    }
}

/// 拡大した範囲の字（時刻の軸は日時・経過時間の軸は時間）
fn zoom_text(sc: &Scene) -> String {
    use super::gantt::hm;
    if sc.elapsed {
        return format!("{}h〜{}h", (sc.x0 / HOUR).round(), (sc.x1 / HOUR).round());
    }
    let same = (sc.x0 / DAY).floor() == (sc.x1 / DAY).floor();
    let to = if same { String::new() } else { format!("{} ", day_text(sc.x1)) };
    format!("{} {}〜{to}{}", day_text(sc.x0), hm(sc.x0), hm(sc.x1))
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct View {
    sig: Value,
    all: Option<bool>,
    lanes: BTreeMap<usize, bool>,
    front: bool,
    zoom: Option<(f64, f64)>,
}

/// 図の中で押した物（広げるか・前から描くか・横の範囲〈None は元の範囲〉）
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Lane(usize, bool),
    All(bool),
    Front(bool),
    Zoom(Option<(f64, f64)>),
}

impl View {
    /// 見え方の印（これが替わったら始めの形に戻す）
    fn sig(p: &Value) -> Value {
        // 色分けは置き場を替えないので、替えても広げた形・拡大した範囲を残す
        let mut ops = p["ops"].clone();
        if let Some(o) = ops.as_object_mut() {
            o.remove("color");
        }
        json!([ops, p["period"], p["filters"], p["source"]])
    }

    pub fn act(&mut self, p: &Value, a: Act) {
        let sig = Self::sig(p);
        if self.sig != sig {
            *self = Self { sig, ..Self::default() };
        }
        match a {
            Act::Lane(i, open) => {
                self.lanes.insert(i, open);
            }
            Act::All(open) => {
                self.all = Some(open);
                self.lanes.clear();
            }
            Act::Front(on) => self.front = on,
            Act::Zoom(z) => self.zoom = z,
        }
    }

    /// 組みに添える形（flow が読む _lg）
    pub fn put(&self, p: &mut Value) {
        if self.sig == Self::sig(p) {
            let lanes: serde_json::Map<String, Value> = self.lanes.iter().map(|(k, v)| (k.to_string(), json!(v))).collect();
            p["_lg"]["all"] = json!(self.all);
            p["_lg"]["lanes"] = lanes.into();
            p["_lg"]["front"] = self.front.into();
            p["_lg"]["zoom"] = json!(self.zoom);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn est(t: &str, z: f32, _: bool) -> f32 {
        t.chars().map(|c| if c.is_ascii() { 0.6 } else { 1. }).sum::<f32>() * z
    }

    fn at(m: usize) -> String {
        format!("2026-10-{:02} {:02}:{:02}:00", 1 + m / 1440, m / 60 % 24, m % 60)
    }

    /// n 本のロット。HOT を 1 本ずつ（1 時間おき）、ANF は 3 本ずつ同じ炉で 20 時間
    fn answer(n: usize) -> Value {
        let lot = |i: usize| {
            let cast = format!("K{}", 1 + i / 3);
            let key = format!("{cast}\u{1f}L{i}");
            let furnace = 600 + i / 3 * 180;
            json!({"key": key, "parts": [cast, format!("L{i}")], "start": at(i * 60), "state": "done", "lead": 1800,
                "steps": [[at(i * 60), at(i * 60 + 30), 0, "", "", ""], [at(furnace), at(furnace + 1200), 1, "", "", ""]]})
        };
        json!({"kind": "lotgantt", "keys": ["鋳造番号", "ロット番号"], "equips": [{"name": "HOT"}, {"name": "ANF"}], "route": [0, 1],
            "count": n, "lots": (0..n).map(lot).collect::<Vec<_>>()})
    }

    fn panel(ops: Value) -> Value {
        json!({"source": "work", "visual": "lotgantt", "ops": ops})
    }

    fn texts(xs: &[Item], want: Role) -> Vec<String> {
        let pick = |i: &Item| match i {
            Item::Text { role, text, .. } if *role == want => Some(text.clone()),
            _ => None,
        };
        xs.iter().filter_map(pick).collect()
    }

    fn colors(f: &Flow) -> BTreeMap<String, u32> {
        let bead = |l: &Lot| l.items.iter().find_map(|i| if let Item::Bead { color, .. } = i { Some(*color) } else { None });
        f.lots.iter().filter_map(|l| Some((l.key.clone(), bead(l)?))).collect()
    }

    /// 同じ炉の 1 回の作業は、ロットが 3 本でも棒 1 本と「3」（糸は 3 本とも引く）
    #[test]
    fn one_work_of_many_lots_is_one_bead() {
        let f = flow(&panel(json!({})), &answer(6), 900., 400., &est);
        let count = |g: &dyn Fn(&Item) -> bool| f.lots.iter().flat_map(|l| &l.items).filter(|i| g(i)).count();
        // 棒はロットごとに同じ所へ描く（後で選んだロットの色を上に出すため）。場所の数は HOT 6 本と炉 2 回
        let places = |g: &dyn Fn(&Item) -> Option<(f32, f32)>| {
            let at: std::collections::HashSet<_> =
                f.lots.iter().flat_map(|l| &l.items).filter_map(g).map(|(x, y)| (x.to_bits(), y.to_bits())).collect();
            at.len()
        };
        assert_eq!(places(&|i| if let Item::Bead { x, y, .. } = i { Some((*x, *y)) } else { None }), 6 + 2);
        assert_eq!(count(&|i| matches!(i, Item::Thread { .. })), 6);
        assert_eq!(places(&|i| if let Item::Text { x, y, text, .. } = i { (text == "3").then_some((*x, *y)) } else { None }), 2);
        assert!(f.keys.contains(&(Key::Word("n"), "同じ作業のロット".into())));
        assert_eq!((f.shown, f.low), (None, 0));
    }

    /// 低いパネルで下の段が入らないときも、何本のうち何本を描いたかは言う（前は下の段が図に重なり、読めなかった）
    #[test]
    fn low_panel_still_says_how_many_lots_are_drawn() {
        let mut p = panel(json!({}));
        p["_lg"] = json!({"all": true, "lanes": {}, "front": false});
        let f = flow(&p, &answer(60), 900., 90., &est);
        let (_, n, all) = f.shown.clone().unwrap();
        assert!(n < all && all == 60);
        assert_eq!(f.low, 2);
        assert!(f.keys.is_empty());
        assert_eq!(texts(&f.head, Role::Low), [format!("{n}／60 ロット")]);
        let tall = flow(&panel(json!({})), &answer(60), 900., 900., &est);
        assert_eq!((tall.low, texts(&tall.head, Role::Low).len()), (0, 0));
    }

    /// 選んだロットは、描く数の外でも後ろの分と替えて描く（探したロット・ほかのパネルで押したロット）。
    /// 外れるわけは 2 つ: 低いパネルに入る数（few）と、幅で決まる上限（scene の cap）
    #[test]
    fn a_picked_lot_is_always_drawn() {
        for (n, h, all) in [(60, 130., true), (200, 900., false)] {
            let d = answer(n);
            let key = d["lots"][n - 1]["key"].as_str().unwrap().to_string();
            let mut p = panel(json!({}));
            p["_lg"] = json!({"all": all, "lanes": {}, "front": false});
            let at = |p: &Value| flow(p, &d, 900., h, &est);
            let on = |p: &Value| at(p).lots.iter().filter(|l| l.on).count();
            assert!(at(&p).shown.is_some_and(|(_, n, all)| n < all), "{n} 本のうち一部だけ描く");
            assert_eq!(on(&p), 0);
            p["_lg"]["pick"] = json!({"keys": [key], "focus": key, "why": "One", "drawer": false});
            assert_eq!(on(&p), 1, "{n} 本のうちの最後の 1 本を選ぶ");
        }
    }

    /// 何本も選んだとき、まとめた帯で選んだ作業どうしの棒は重ねずに分ける（前は数の札がぶつかって「43」のように読めた）
    #[test]
    fn picked_works_in_a_merged_band_do_not_cover_each_other() {
        let d = answer(60);
        let mut p = panel(json!({}));
        p["_lg"] = json!({"all": false, "lanes": {}, "front": false});
        let keys: Vec<&str> = d["lots"].as_array().unwrap().iter().step_by(3).map(|l| l["key"].as_str().unwrap()).collect();
        p["_lg"]["pick"] = json!({"keys": keys, "focus": keys[0], "why": "Find", "drawer": false});
        let f = flow(&p, &d, 900., 400., &est);
        let bars = |l: &Lot| -> Vec<(i32, f32, f32)> {
            l.items.iter().filter_map(|i| if let Item::Bead { x, y, w, .. } = i { Some((*y as i32, *x, x + w)) } else { None }).collect()
        };
        let mut all: Vec<_> = f.lots.iter().filter(|l| l.on).flat_map(bars).collect();
        all.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        assert!(all.len() > 20, "{}", all.len());
        for q in all.windows(2).filter(|q| q[0].0 == q[1].0) {
            assert!(q[1].1 >= q[0].2 - 0.6, "{q:?}");
        }
    }

    /// いちばん上のレーンの「+n」は、まとまりの名の段に触れない（前は鋳造番号の字に重なった）
    #[test]
    fn hidden_marks_of_the_top_lane_stay_clear_of_the_names() {
        let mut d = answer(12);
        // 2 本で 1 組。先の作業は 1 分後に始まる長い作業の下に全部が隠れる
        for (i, l) in d["lots"].as_array_mut().unwrap().iter_mut().enumerate() {
            let t = i / 2 * 180 + i % 2;
            l["start"] = json!(at(t));
            // 名を 2 段に並ばせる（長い名）
            l["parts"][0] = json!(format!("鋳造番号の長い名-{}", i / 2));
            l["steps"] = json!([[at(t), at(t + 30 + i % 2 * 60), 0, "", "", ""], [at(t + 300), at(t + 330), 1, "", "", ""]]);
        }
        let p = panel(json!({"merge": "eq"}));
        let mut seen = 0;
        for h in 60..300 {
            let f = flow(&p, &d, 900., h as f32, &est);
            let ys = |xs: &[Item], want: Role| -> Vec<f32> {
                xs.iter().filter_map(|i| if let Item::Text { y, role, .. } = i { (*role == want).then_some(*y) } else { None }).collect()
            };
            let low = ys(&f.head, Role::Key).into_iter().fold(0., f32::max);
            let top = ys(&f.over, Role::Hidden).into_iter().fold(f32::INFINITY, f32::min);
            if low == f.ax - 4. && top.is_finite() {
                seen += 1;
                // 数の字の高さは 8px ほど。名との間を 2px は空ける
                assert!(top - 8. >= low + 2., "高さ {h}: +n の並び線 {top}・名の並び線 {low}");
            }
        }
        assert!(seen > 5, "{seen}");
    }

    /// スクロールで全部でも、引き出しを出すと図がほとんど見えない低いパネルでは出さない。札の LT は途中で切らずに後ろの物から畳み、
    /// 引き出しの頭が言うときは繰り返さない
    #[test]
    fn a_scrolling_low_panel_keeps_the_chart_and_whole_words() {
        let d = answer(60);
        let mut p = panel(json!({"fit": "all"}));
        let key = d["lots"][0]["key"].clone();
        p["_lg"] = json!({"all": true, "lanes": {}, "front": false, "pick": {"keys": [key], "focus": key, "why": "One", "drawer": true}});
        let lt = |f: &Flow| match f.foot.pick.clone() {
            Some(foot::Picked::One { lt, .. }) => lt,
            _ => "札なし".into(),
        };
        let low = flow(&p, &d, 900., 220., &est);
        assert!(low.drawer.is_none());
        assert_eq!(lt(&low), "LT 30.0h・工程 –・待ち –");
        let high = flow(&p, &d, 900., 700., &est);
        assert!(high.drawer.is_some());
        assert_eq!(lt(&high), "");
        let said: Vec<String> = (250..900).step_by(5).map(|w| lt(&flow(&p, &d, w as f32, 220., &est))).collect();
        let whole = ["LT 30.0h・工程 –・待ち –", "LT 30.0h", "", "札なし"];
        assert!(said.iter().all(|t| whole.contains(&t.as_str())), "{said:?}");
        assert!(said.iter().any(|t| t == "LT 30.0h"));
    }

    /// 引き出しを出すと図のレーンが入らない低いパネルでは出さず、描いた数の所で選んだロットを言う（前は引き出しがパネルの下に切れた）
    #[test]
    fn a_low_panel_names_the_picked_lot_instead_of_a_cut_drawer() {
        let d = answer(60);
        let mut p = panel(json!({}));
        let key = d["lots"][0]["key"].clone();
        p["_lg"]["pick"] = json!({"keys": [key], "focus": key, "why": "One", "drawer": true});
        let low = flow(&p, &d, 900., 90., &est);
        assert!(low.drawer.is_none());
        let said = texts(&low.head, Role::Low);
        assert!(said.len() == 1 && said[0].contains("LT "), "{said:?}");
        assert!(flow(&p, &d, 900., 700., &est).drawer.is_some());
    }

    /// 低いパネルで選んでも、描いた数を言い続ける。幅が足りなければ「・工程 …」→ 外し方の順に畳む
    #[test]
    fn a_low_panel_keeps_the_drawn_count_while_a_lot_is_picked() {
        let mut d = answer(60);
        d["count"] = json!(83);
        let mut p = panel(json!({}));
        let key = d["lots"][0]["key"].clone();
        p["_lg"]["pick"] = json!({"keys": [key], "focus": key, "why": "One", "drawer": true});
        let said = |w: f32| texts(&flow(&p, &d, w, 90., &est).head, Role::Low)[0].to_string();
        let all: Vec<String> = [1600., 900., 640.].into_iter().map(said).collect();
        assert!(all.iter().all(|t| t.contains("／83 ロット") && t.contains("LT ")), "{all:?}");
        assert!(all[0].contains("・工程") && all[0].contains("外れる"), "{all:?}");
        assert!(!all[2].contains("・工程") && !all[2].contains("外れる"), "{all:?}");
    }

    /// 何本も選んだとき、表に出している 1 本だけを際立たせる
    #[test]
    fn only_the_lot_in_the_table_leads_among_the_picked() {
        let d = answer(9);
        let mut p = panel(json!({}));
        let keys = [d["lots"][0]["key"].clone(), d["lots"][3]["key"].clone()];
        p["_lg"]["pick"] = json!({"keys": keys, "focus": keys[1], "why": "Find", "drawer": false});
        let f = flow(&p, &d, 900., 600., &est);
        assert_eq!(f.lots.iter().filter(|l| l.on).count(), 2);
        let lead: Vec<&str> = f.lots.iter().filter(|l| l.lead).map(|l| l.key.as_str()).collect();
        assert_eq!(lead, [keys[1].as_str().unwrap()]);
    }

    /// 工程表のパネル: 何本も選んで頭の行に入らない LT・長い待ちの計・凡例は、表の下に空きがあれば 2 段目に出す
    #[test]
    fn a_tall_sheet_moves_the_folded_summary_to_a_second_row() {
        let d = answer(30);
        let mut p = panel(json!({"view": "steps"}));
        let keys: Vec<Value> = d["lots"].as_array().unwrap().iter().map(|l| l["key"].clone()).collect();
        p["_lg"]["pick"] = json!({"keys": keys, "focus": keys[0], "why": "Find", "drawer": false});
        let of = |h: f32| steps::sheet(&p, &d, 900., h, &est);
        let (tall, low) = (of(300.), of(80.));
        assert!(tall.sub && tall.lt && tall.show[1] && tall.show[2], "{:?}", tall.show);
        assert!(!low.sub && !low.show[2], "{:?}", low.show);
    }

    /// 期間が長く 1 日の幅に日付が入らないときは、入る間隔に間引く（前は日付が全部消えて点線だけが並んだ）
    #[test]
    fn dates_thin_out_instead_of_disappearing() {
        let mut d = answer(2);
        d["lots"][1]["steps"][1] = json!(["2026-11-28 08:00:00", "2026-11-28 09:00:00", 1, "", "", ""]);
        let f = flow(&panel(json!({})), &d, 700., 300., &est);
        let days = texts(&f.head, Role::Day);
        let lines = f.head.iter().filter(|i| matches!(i, Item::Line { kind: Rule::Day, .. })).count();
        assert!(days.len() >= 3, "{days:?}");
        // 日の境の線は、日付を書いた日にだけ引く（端の 1 本は字が入らないことがある）
        assert!(lines <= days.len() + 1, "{lines} 本に {days:?}");
        let near = flow(&panel(json!({})), &answer(6), 900., 400., &est);
        assert!(texts(&near.head, Role::Day).iter().any(|t| t.contains('(')), "幅があれば曜日つきで毎日");
    }

    /// 同じロットの色は、並びを替えても同じ
    #[test]
    fn colors_do_not_follow_the_order() {
        let d = answer(9);
        let mut back = d.clone();
        back["lots"].as_array_mut().unwrap().reverse();
        let p = panel(json!({"color": "@lot", "axis": "elapsed"}));
        let (a, b) = (flow(&p, &d, 900., 600., &est), flow(&p, &back, 900., 600., &est));
        assert_eq!(a.lots.len(), 9);
        assert_eq!(colors(&a), colors(&b));
    }

    /// スクロールで全部: 低いパネルでも全部のロットを描き、送る箱の高さを決めて、見出しに総数を言う。前から描くに替えると元に戻る
    #[test]
    fn scroll_draws_every_lot() {
        let mut p = panel(json!({"fit": "all"}));
        let f = flow(&p, &answer(60), 900., 90., &est);
        // 見える高さがごく低いので、記号の凡例を出さずに図へ回す（下の段は残す）。高さがあれば凡例も出す
        assert_eq!((f.lots.len(), f.shown.clone(), f.low, f.keys.len()), (60, None, 1, 0));
        assert!(!flow(&p, &answer(60), 900., 200., &est).keys.is_empty());
        assert!(f.view.is_some_and(|v| v < f.h));
        assert_eq!(f.note, Some(FitNote::All("全 60 ロット".into())));
        let mut v = View::default();
        v.act(&p.clone(), Act::Front(true));
        v.act(&p.clone(), Act::All(true));
        v.put(&mut p);
        let f = flow(&p, &answer(60), 900., 90., &est);
        assert_eq!((f.view, f.lots.len() < 60, f.note), (None, true, Some(FitNote::Front)));
    }

    /// 棒の数は 1 回の作業に入ったロットの数で、描いた本数では変わらない（前は 3 本ずつの炉の最後の棒が「×2」や字なしになった）
    #[test]
    fn a_work_counts_lots_that_are_not_drawn() {
        let mut few = 0;
        for (w, h) in [(896., 600.), (904., 600.), (912., 600.), (904., 800.)] {
            let f = flow(&panel(json!({})), &answer(200), w, h, &est);
            few += (f.lots.len() % 3 == 2) as usize;
            let items = || f.lots.iter().flat_map(|l| &l.items);
            for i in items() {
                let Item::Text { role: Role::Count | Role::CountOut | Role::CountChip, text, .. } = i else { continue };
                assert_eq!(text, "3", "{w}");
            }
        }
        assert!(few > 0, "組の途中で切れる大きさが無いと、この試験は何も確かめない");
    }

    /// スクロールで全部でも、読める高さで全部入るなら送らない。前から描くに替えて全部入ったときは、描いた数も「全部描く」も出さない
    #[test]
    fn a_chart_that_fits_does_not_scroll() {
        let mut p = panel(json!({"fit": "all"}));
        let at = |p: &Value, h: f32| flow(p, &answer(12), 900., h, &est);
        let h = (120..400).step_by(2).map(|h| h as f32).find(|h| at(&p, *h).view.is_none()).unwrap();
        let bar = at(&p, h).lots[0].items.iter().find_map(|i| if let Item::Bead { h, .. } = i { Some(*h) } else { None }).unwrap();
        assert!((4. ..6.5).contains(&bar), "{bar}");
        let mut v = View::default();
        v.act(&p.clone(), Act::Front(true));
        v.put(&mut p);
        let f = at(&p, h);
        assert_eq!((f.lots.len(), f.note), (12, None));
    }

    /// まとまりの名が全部は入らないとき、出していない数を言う（黙って抜けると、描いていないように見えた）
    #[test]
    fn names_that_do_not_fit_are_counted() {
        let mut d = answer(48);
        for l in d["lots"].as_array_mut().unwrap() {
            let long = format!("鋳造番号の長い名の {}", l["parts"][0].as_str().unwrap());
            l["parts"][0] = json!(long);
        }
        for w in [700., 900., 1100.] {
            let f = flow(&panel(json!({})), &d, w, 500., &est);
            let all = texts(&f.head, Role::Key);
            let (more, names): (Vec<_>, Vec<_>) = all.iter().partition(|t| t.starts_with("ほか "));
            let casts: std::collections::HashSet<_> = f.lots.iter().map(|l| l.key.split('\u{1f}').next().unwrap()).collect();
            let left = casts.len() - names.len();
            assert_eq!(more, if left > 0 { vec![format!("ほか {left}")] } else { vec![] }.iter().collect::<Vec<_>>(), "{w}");
            // 全部の字と、後ろの区切りだけの名を混ぜない
            let full = names.iter().filter(|t| t.starts_with("鋳造")).count();
            assert!(full == 0 || full == names.len(), "{w} {names:?}");
        }
    }

    /// 細い棒に載せた数の札は、隣の段の札と触れない（字の左右の余白 3px も札のうち）
    #[test]
    fn chips_in_next_rows_do_not_touch() {
        let mut n = 0;
        for (w, h) in (400..1200).step_by(40).flat_map(|w| (100..400).step_by(20).map(move |h| (w as f32, h as f32))) {
            let f = flow(&panel(json!({"fit": "all"})), &answer(48), w, h, &est);
            let mut chips: Vec<(f32, f32, f32)> = vec![];
            for i in f.lots.iter().flat_map(|l| &l.items) {
                if let Item::Chip { x, y, w, .. } = i {
                    let c = (*x, x + w, *y);
                    if !chips.contains(&c) {
                        chips.push(c);
                    }
                }
            }
            n += chips.len();
            for (i, a) in chips.iter().enumerate() {
                assert!(chips[..i].iter().all(|b| (a.2 - b.2).abs() >= 12. || a.0 >= b.1 + 0.9 || b.0 >= a.1 + 0.9), "{w}×{h} {chips:?}");
            }
        }
        assert!(n > 0);
    }

    /// 段が細くても、左の空いた最初の棒には名札を出す。隣の段の棒と上下に並ぶ所には出さない
    #[test]
    fn thin_rows_still_name_lots_where_there_is_room() {
        let mut shown = 0;
        // 半分は隣の作業と重なり（2 段）、半分は左が空いている
        let mut d = answer(16);
        for (i, l) in d["lots"].as_array_mut().unwrap().iter_mut().enumerate() {
            let from = i / 2 * 2000 + i % 2 * 300 * (i / 2 % 2) + i % 2 * 900;
            l["steps"] = json!([[at(from), at(from + 400 + 500 * (i / 4 % 2)), 0, "", "", ""]]);
            l["start"] = json!(at(from));
        }
        for (w, h) in (600..1600).step_by(100).flat_map(|w| (100..400).step_by(20).map(move |h| (w as f32, h as f32))) {
            let f = flow(&panel(json!({"fit": "all"})), &d, w, h, &est);
            let all: Vec<&Item> = f.lots.iter().flat_map(|l| &l.items).collect();
            let bars: Vec<[f32; 4]> = all
                .iter()
                .filter_map(|i| if let Item::Bead { x, y, w, h, .. } = i { Some([*x, x + w, *y, y + h]) } else { None })
                .collect();
            for i in &all {
                let Item::Text { x, y, role: Role::Label, text, .. } = i else { continue };
                let (a, cy) = (x - est(text, 11., true), y - 3.8);
                // 段の間は 9px 未満のときだけ見る（9px からは字が上下の棒に触れない）
                let near = bars.iter().filter(|b| b[0] < *x && a < b[1]).map(|b| ((b[2] + b[3]) / 2. - cy).abs()).fold(f32::MAX, f32::min);
                assert!(near >= 8.9, "{w}×{h} {text}: 隣の段の棒まで {near}");
                shown += 1;
            }
        }
        assert!(shown > 0);
    }

    /// 棒のロットの数は、どの大きさでも数字だけで書く（「×3」と「3」が混ざると、別の数に見える）。凡例もその形で言う
    #[test]
    fn counts_in_a_band_are_written_the_same_way() {
        let mut said = 0;
        for w in (300..1000).step_by(50) {
            for merge in ["", "eq"] {
                let f = flow(&panel(json!({"fit": "all", "merge": merge})), &answer(48), w as f32, 160., &est);
                let mut ns: Vec<String> = vec![];
                for r in [Role::Count, Role::CountOut, Role::CountChip] {
                    ns.extend(f.lots.iter().flat_map(|l| texts(&l.items, r)).filter(|t| t != "·"));
                }
                assert!(ns.iter().all(|t| t == "3"), "{w} {ns:?}");
                assert!(ns.is_empty() || f.keys.len() < 2 || f.keys.iter().any(|k| k.0 == Key::Word("n")), "{w}");
                said += ns.len();
            }
        }
        assert!(said > 0);
    }

    /// 記号の凡例の出ない低いパネルでも、棒の数が何かを言う。まとめて始めたことは組む所へ伝える（組みで決めたまとめは伝えない）
    #[test]
    fn a_low_panel_says_what_the_numbers_mean() {
        let mut said = 0;
        for (w, h) in (400..1000).step_by(50).flat_map(|w| (90..200).step_by(10).map(move |h| (w as f32, h as f32))) {
            let f = flow(&panel(json!({})), &answer(48), w, h, &est);
            let note = texts(&f.head, Role::LowNote).into_iter().next();
            let (word, skip) = told(&f.lots);
            let pill = f.head.iter().any(|i| matches!(i, Item::ExpAll { .. }));
            if f.low > 0 && pill && word {
                let note = note.expect("数の意味が無い");
                assert_eq!((note.starts_with("数字＝"), note.contains("省略")), (true, skip), "{w}×{h} {note}");
                assert_eq!(texts(&f.head, Role::LowNote).len(), 1, "{w}×{h}");
                said += 1;
            } else if f.low == 0 {
                assert_eq!(note, None, "{w}×{h}");
            }
            // まとまりの名の無い形（キーが 1 つ）でも、同じ事を 2 回は言わない
            let mut one = answer(48);
            one["keys"] = json!(["ロット番号"]);
            assert!(texts(&flow(&panel(json!({})), &one, w, h, &est).head, Role::LowNote).len() < 2, "{w}×{h}");
            assert!(!flow(&panel(json!({"merge": "eq"})), &answer(48), w, h, &est).auto);
        }
        assert!(said > 0);
        assert!(
            flow(&panel(json!({})), &answer(48), 700., 130., &est).auto && !flow(&panel(json!({})), &answer(48), 1200., 700., &est).auto
        );
    }

    /// 右の欄の「待ち」の頭は、どの行もそろう
    #[test]
    fn waits_start_at_the_same_place() {
        let mut d = answer(12);
        d["equips"] = json!([{"name": "HOT", "avg": 30., "perDay": 9.}, {"name": "ANF", "avg": 1200., "wait": 300., "perDay": 0.8}, {"name": "CR", "avg": 40., "wait": 60., "perDay": 5.}]);
        d["route"] = json!([0, 1, 2]);
        d["lots"][0]["steps"].as_array_mut().unwrap().push(json!([at(2000), at(2040), 2, "", "", ""]));
        let f = flow(&panel(json!({})), &d, 1200., 400., &est);
        let xs: Vec<f32> = f
            .lanes
            .iter()
            .flat_map(|l| &l.head)
            .filter_map(|i| {
                if let Item::Text { x, role: Role::Wait, .. } | Item::Text { x, color: Some(TOP_INK), .. } = i {
                    Some(*x)
                } else {
                    None
                }
            })
            .collect();
        // 名前と値の 2 か所。見せる桁で同じ待ちなら、どちらにも付ける
        let tops = |f: &Flow| f.lanes.iter().map(|l| l.head.iter().filter(|i| matches!(i, Item::Top { .. })).count()).collect::<Vec<_>>();
        assert_eq!(tops(&f), [0, 2, 0]);
        // 地は、上に載る字（▾・名前・値）より先に描く（後だと字が消える）
        let mut on = vec![];
        for (at, x0, x1, head) in f.lanes.iter().flat_map(|l| {
            l.head.iter().enumerate().filter_map(|(i, t)| if let Item::Top { x, w, .. } = t { Some((i, *x, x + w, &l.head)) } else { None })
        }) {
            for (i, t) in head.iter().enumerate() {
                let Item::Text { x, role, text, .. } = t else { continue };
                if (x0 - 4. ..x1).contains(x) {
                    assert!(i > at, "{text} が地の下に隠れる");
                    on.push(*role);
                }
            }
        }
        assert!(on.contains(&Role::Arrow) && on.contains(&Role::Name), "{on:?}");
        assert!(f.keys.iter().any(|k| k.0 == Key::Top));
        let mut e = d.clone();
        e["equips"][2]["wait"] = json!(301.);
        e["equips"].as_array_mut().unwrap().push(json!({"name": "SL", "avg": 40., "wait": 60., "perDay": 5.}));
        e["route"] = json!([0, 1, 2, 3]);
        e["lots"][0]["steps"].as_array_mut().unwrap().push(json!([at(2100), at(2140), 3, "", "", ""]));
        assert_eq!(tops(&flow(&panel(json!({})), &e, 1200., 400., &est)), [0, 2, 2, 0]);
        assert!(xs.len() == 2 && xs[0] == xs[1], "{xs:?}");
        // 見出しの「待ち」の下
        let head = f.head.iter().find_map(|i| if let Item::Text { x, text, .. } = i { (text == "待ち").then_some(*x) } else { None });
        assert!(head.is_some_and(|x| (x - xs[0]).abs() < 0.6), "{head:?} {xs:?}");
    }

    /// 棒の横に名を書いた図は、それが何の値かを凡例で言う
    #[test]
    fn the_key_says_what_the_names_beside_bars_are() {
        let mut d = answer(16);
        for (i, l) in d["lots"].as_array_mut().unwrap().iter_mut().enumerate() {
            l["steps"] = json!([[at(i * 900), at(i * 900 + 400), 0, "合", "", ""]]);
            l["start"] = json!(at(i * 900));
        }
        for (label, name) in [("", "ロット番号"), ("合金", "合金")] {
            let f = flow(&panel(json!({"label": label})), &d, 1600., 500., &est);
            let first = f.lots.iter().flat_map(|l| texts(&l.items, Role::Label)).next().expect("名が無い");
            assert!(f.keys.contains(&(Key::Name(first), name.into())), "{:?}", f.keys);
        }
    }

    /// 凡例の「同じ作業のロット」は、数を 1 つでも書けば出し、 1 つも書いていない図では出さない
    #[test]
    fn the_count_key_follows_what_is_drawn() {
        let mut seen = std::collections::HashSet::new();
        for (n, merge) in [(6, ""), (48, "eq"), (120, "eq"), (49, "eq"), (40, "eq")] {
            let mut d = answer(n);
            if n == 49 {
                // 最後のロットだけがずっと後（ほかの棒は、数を書けないほど細くなる）
                d["lots"][48]["steps"] = json!([["2027-06-01 00:00:00", "2027-06-01 01:00:00", 0, "", "", ""]]);
                d["lots"][48]["start"] = json!("2027-06-01 00:00:00");
            }
            if n == 40 {
                // どの作業も数の字がぎりぎり入る間隔で重なる
                for i in 0..40 {
                    let from = i / 2 * 300;
                    d["lots"][i]["steps"] = json!([[at(from), at(from + 600), 0, "", "", ""]]);
                    d["lots"][i]["start"] = json!(at(from));
                }
                d["lots"][39]["steps"][0][1] = json!(at(20 * 300));
                d["lots"][38]["steps"][0][1] = json!(at(20 * 300));
            }
            for w in (240..1000).step_by(10) {
                let f = flow(&panel(json!({"fit": "all", "merge": merge})), &d, w as f32, 160., &est);
                let told: Vec<String> = [Role::Count, Role::CountOut, Role::CountChip]
                    .iter()
                    .flat_map(|r| f.lots.iter().flat_map(|l| texts(&l.items, *r)))
                    .collect();
                let (dots, told): (Vec<String>, Vec<String>) = told.into_iter().partition(|t| t == "·");
                assert!(dots.is_empty() || !told.is_empty(), "{n} {w}: 数が無いのに省略の印だけがある");
                let want = !told.is_empty();
                let key = f.keys.iter().any(|k| k.1.starts_with("同じ作業のロット"));
                if f.keys.len() > 1 {
                    assert_eq!(key, want, "{n} {w}");
                    assert!(f.keys.iter().any(|k| k.1.contains("省略")) != dots.is_empty(), "{n} {w}");
                    seen.insert(want);
                }
            }
        }
        assert_eq!(seen.len(), 2, "{seen:?}");
    }

    /// 最後の日付が「いま」の字に触れて入らないときは、「月/日 いま」と 1 つにする（日の線だけが残ると何日か分からない）
    #[test]
    fn the_last_day_is_told_with_now() {
        let mut d = answer(48);
        let (day, mut joined) = (24 * 60, 0);
        for m in (10..220).step_by(20) {
            d["now"] = json!(at(3 * day + m));
            let f = flow(&panel(json!({})), &d, 700., 400., &est);
            let (days, now) = (texts(&f.head, Role::Day), texts(&f.head, Role::Now));
            let lines = f.head.iter().filter(|i| matches!(i, Item::Line { kind: Rule::Day, .. })).count();
            let told = days.len() + now.iter().filter(|t| t.len() > "いま".len()).count();
            joined += told - days.len();
            assert!(told >= lines, "{m}: {days:?} {now:?} {lines}");
        }
        assert!(joined > 0);
        // 日付を間引く長い期間でも、「いま」に付く日付は今日だけ
        for w in (300..900).step_by(20) {
            let mut d = answer(48);
            d["lots"][0]["steps"][0][0] = json!("2026-08-01 00:00:00");
            d["now"] = json!(at(3 * day + 60));
            let f = flow(&panel(json!({})), &d, w as f32, 400., &est);
            assert!(texts(&f.head, Role::Now).iter().all(|t| t == "いま" || t == "10/4 いま"), "{w} {:?}", texts(&f.head, Role::Now));
        }
    }

    /// 作業中の細い棒の 数 は棒の左の端（右の端に置くと、短い棒の縞を隠す）。終わった棒は右の端
    #[test]
    fn a_running_bar_keeps_its_stripes() {
        let mut d = answer(6);
        d["now"] = json!(at(600 + 180 + 1200));
        for l in d["lots"].as_array_mut().unwrap().iter_mut().skip(3) {
            l["steps"][1][5] = json!("r");
        }
        let f = flow(&panel(json!({"fit": "all"})), &d, 900., 160., &est);
        for (lot, run) in [(0, false), (3, true)] {
            let items = &f.lots[lot].items;
            let bar =
                items.iter().rev().find_map(|i| if let Item::Bead { x, w, run, .. } = i { Some((*x, *w, *run)) } else { None }).unwrap();
            let chip = |i: &Item| if let Item::Text { x, role: Role::CountChip, .. } = i { Some(*x) } else { None };
            let x = items.iter().find_map(chip).unwrap();
            assert_eq!((bar.2, x < bar.0 + bar.1 / 2.), (run, run), "{lot}");
        }
    }

    /// まとめた帯の数の札は、隣の作業とのすき間を覆わない（覆うと、2 つの作業が 1 本の棒に見える）
    #[test]
    fn a_chip_stays_inside_its_bar() {
        let mut n = 0;
        for (w, h) in (400..1200).step_by(40).flat_map(|w| (100..300).step_by(20).map(move |h| (w as f32, h as f32))) {
            let f = flow(&panel(json!({"merge": "eq"})), &answer(48), w, h, &est);
            let bars: Vec<[f32; 3]> = f
                .lots
                .iter()
                .flat_map(|l| &l.items)
                .filter_map(|i| if let Item::Bead { x, y, w, h, .. } = i { Some([*x, x + w, y + h / 2.]) } else { None })
                .collect();
            for i in f.lots.iter().flat_map(|l| &l.items) {
                let Item::Chip { x, y, w: cw, .. } = i else { continue };
                n += 1;
                let on = |b: &&[f32; 3]| (b[2] + 3.8 - y).abs() < 0.1 && b[0] <= x + 0.01 && x + cw <= b[1] - 0.99;
                assert!(bars.iter().any(|b| on(&b)), "{w}×{h} {x} {cw}");
            }
        }
        assert!(n > 0);
    }

    /// 名前の欄が狭くても、「まとめる」「広げる」の両方の口を出す
    #[test]
    fn both_words_of_expand_all_fit_a_narrow_column() {
        let mut n = [0, 0];
        for w in (400..1200).step_by(40) {
            for (k, merge) in ["", "eq"].into_iter().enumerate() {
                let f = flow(&panel(json!({"merge": merge, "fit": "all"})), &answer(48), w as f32, 160., &est);
                n[k] += f.head.iter().any(|i| matches!(i, Item::ExpAll { .. })) as usize;
            }
        }
        assert!(n[0] == n[1] && n[0] > 0, "{n:?}");
    }

    /// 色を回す低いパネルも、色の意味を言う（字と棒に色が付くのに、何の色か分からなかった）
    #[test]
    fn a_low_panel_says_what_the_cycled_colors_mean() {
        let mut d = answer(48);
        d["keys"] = json!(["ロット番号"]);
        let mut n = 0;
        for h in (90..200).step_by(10) {
            let f = flow(&panel(json!({})), &d, 1000., h as f32, &est);
            let said = texts(&f.head, Role::LowKey).iter().any(|t| t == "ロットごとに 8 色");
            assert_eq!(said, f.low == 2, "{h} {:?}", texts(&f.head, Role::LowKey));
            n += said as usize;
        }
        assert!(n > 0);
    }

    /// あと何レーン: 下の端が出ているか、名前が淡く消えた所に入ったレーンを数える。いちばん下まで送れば出さない
    #[test]
    fn lanes_whose_names_fade_are_counted_as_left() {
        let lanes = || (0..7).map(|i| (i as f32 * 14., 14.));
        assert_eq!(rest(lanes(), 70., false), "▼ あと 3 レーン");
        assert_eq!(rest(lanes(), 70., true), "");
        assert_eq!(rest([(0., 60.), (60., 60.)].into_iter(), 60., false), "▼ あと 1 レーン");
    }

    /// 下の段を出さなくてもレーンが入らない低さなら、図だけを送る箱に入れる（前は下のレーンが黙って切れた）
    #[test]
    fn lanes_that_do_not_fit_can_be_scrolled_to() {
        let mut d = answer(6);
        d["equips"] = (0..9).map(|i| json!({"name": format!("E{i}")})).collect();
        d["route"] = (0..9).collect();
        for l in d["lots"].as_array_mut().unwrap() {
            l["steps"] = (0..9).map(|i| json!([at(i * 100), at(i * 100 + 60), i, "", "", ""])).collect();
        }
        let f = flow(&panel(json!({})), &d, 900., 130., &est);
        assert_eq!((f.low, f.view.map(|v| v + f.ax)), (2, Some(130. - REST_ROW)));
        assert!(f.view.is_some_and(|v| v < f.h - f.ax));
        assert_eq!(flow(&panel(json!({})), &d, 900., 400., &est).view, None);
    }

    /// 題が切れるときに注意の件数へ移すのは「終了の記録なし」と「別ロット」（静かな札は先に隠す）。縮めた字も、何の数かを言う（前は「7」だけだった）
    #[test]
    fn no_end_badge_says_what_it_counts_and_can_fold() {
        let d = json!({"count": 9, "noEnd": 7, "split": 2, "noKey": 3, "why": {"終了が空": 7}});
        let mut b = badge(&d);
        assert_eq!(b.warns.iter().map(|w| w.brief.as_str()).collect::<Vec<_>>(), ["記録なし 7", "⚠ 別ロット 2", "空 3"]);
        assert!(b.take_end().is_some_and(|t| t.contains("終了が空 7")));
        assert!(b.take_end().is_some_and(|t| t.contains("該当 2 ロット")));
        assert_eq!((b.warns.len(), b.ends(), b.take_end()), (1, 0, None));
    }

    /// 低いパネルで数本しか描けないなら、同じ時刻の作業をまとめて全体を見せる。広げるを押したら、押した形のまま
    #[test]
    fn low_panel_merges_instead_of_drawing_a_few() {
        let mut p = panel(json!({}));
        let f = flow(&p, &answer(60), 900., 90., &est);
        let open = |f: &Flow| f.head.iter().find_map(|i| if let Item::ExpAll { open, .. } = i { Some(*open) } else { None });
        assert_eq!((f.lots.len(), f.dense, open(&f)), (60, false, Some(false)));
        // 段が詰まっているので、隠れた作業の印は出さない（隣の段に重なる）。高さがあれば出す
        let ends = |f: &Flow| f.lots.iter().flat_map(|l| &l.items).filter(|i| matches!(i, Item::End { .. })).count();
        assert_eq!(ends(&f), 0);
        let m = panel(json!({"merge": "eq"}));
        assert!(ends(&flow(&m, &answer(60), 900., 400., &est)) > 0);
        let mut v = View::default();
        v.act(&p.clone(), Act::All(true));
        v.put(&mut p);
        let f = flow(&p, &answer(60), 900., 90., &est);
        assert_eq!((f.lots.len() < FEW, open(&f)), (true, Some(true)));
    }

    /// 隠れた作業の点は、詰まって並ぶ図では出さない（点と数が重なって読めない）。印と凡例は一緒に出す・消す
    #[test]
    fn crowded_hidden_marks_are_left_out() {
        let dots = |n: usize| {
            let mut d = answer(n);
            // 2 本で 1 組。先の作業は 1 分後に始まる長い作業の下に全部が隠れる
            for (i, l) in d["lots"].as_array_mut().unwrap().iter_mut().enumerate() {
                let t = i / 2 * 180 + i % 2;
                l["steps"] = json!([[at(t), at(t + 30 + i % 2 * 60), 0, "", "", ""]]);
            }
            let f = flow(&panel(json!({"merge": "eq"})), &d, 900., 400., &est);
            let n = f.over.iter().filter(|i| matches!(i, Item::Hidden { .. })).count();
            assert_eq!(f.keys.iter().any(|k| k.0 == Key::Word("+n")), n > 0);
            n
        };
        assert_eq!((dots(12), dots(80)), (6, 0));
    }

    /// 名前の列が狭いときは、設備名を切らずに「同時 n」を外す
    #[test]
    fn narrow_names_drop_the_concurrency_first() {
        let names = |w: f32| {
            let f = flow(&panel(json!({})), &answer(6), w, 400., &est);
            let of = |r: Role| f.lanes.iter().flat_map(|l| texts(&l.head, r)).collect::<Vec<_>>();
            (of(Role::Name), of(Role::Conc))
        };
        assert_eq!(names(900.), (vec!["HOT".to_string(), "ANF".into()], vec!["同時 2".into()]));
        assert_eq!(names(380.), (vec!["HOT".to_string(), "ANF".into()], vec![]));
    }

    /// 「いま」の字に重なる日付と時刻は出さない
    #[test]
    fn now_word_does_not_sit_on_a_date() {
        for now in (0..24).map(|h| format!("2026-10-02 {h:02}:30:00")) {
            let mut d = answer(6);
            d["now"] = json!(now);
            let f = flow(&panel(json!({})), &d, 500., 400., &est);
            let at = f.head.iter().find_map(|i| if let Item::Text { role: Role::Now, x, .. } = i { Some(*x) } else { None });
            let Some(right) = at else { continue };
            for i in &f.head {
                if let Item::Text { x, role: Role::Day, text, .. } = i {
                    assert!(x + est(text, 11.5, true) <= right - est("いま", 11., true) || *x >= right, "{now}: {text}");
                }
            }
        }
    }

    /// 曜日は全部の日付に付けるか、どれにも付けない（字の幅の差で混ざらない）
    #[test]
    fn weekdays_are_all_or_none() {
        let (mut all, mut none) = (0, 0);
        for w in (400..1600).step_by(20) {
            let mut d = answer(140);
            for (i, l) in d["lots"].as_array_mut().unwrap().iter_mut().enumerate() {
                let t = 6 * 1440 + i * 60;
                l["steps"] = json!([[at(t), at(t + 30), 0, "", "", ""]]);
            }
            let f = flow(&panel(json!({"fit": "all"})), &d, w as f32, 400., &est);
            let days = texts(&f.head, Role::Day);
            // 右の端の日だけは、残りの幅に入る形でよい
            let days = &days[..days.len().saturating_sub(1)];
            let n = days.iter().filter(|t| t.contains('(')).count();
            assert!(n == 0 || n == days.len(), "{w}: {days:?}");
            all += (n > 0) as i32;
            none += (n == 0 && days.len() > 1) as i32;
        }
        assert!(all > 0 && none > 0, "{all} {none}");
    }

    /// 色を使い切らない本数なら、凡例は色ごとの名。下の段が入らないときも図の上に残す
    #[test]
    fn few_colors_are_named() {
        let p = panel(json!({}));
        let ans = |n: usize| {
            let mut d = answer(n);
            d["keys"] = json!(["ロット番号"]);
            for l in d["lots"].as_array_mut().unwrap() {
                l["parts"] = json!([l["parts"][1]]);
                l["key"] = l["parts"][0].clone();
            }
            d
        };
        let f = flow(&p, &ans(4), 900., 400., &est);
        assert_eq!(f.legend.iter().map(|x| x.1.as_str()).collect::<Vec<_>>(), ["L0", "L1", "L2", "L3"]);
        let low = flow(&p, &ans(4), 900., 80., &est);
        assert_eq!((low.low, texts(&low.head, Role::LowKey)), (2, ["■", "L0", "■", "L1", "■", "L2", "■", "L3"].map(String::from).to_vec()));
        assert_eq!(flow(&p, &ans(12), 900., 400., &est).legend[0].1, "ロットごとに 8 色を回す");
    }

    /// 糸の多い図ほど、糸を淡くする（多すぎる図は描かない）
    #[test]
    fn many_threads_get_lighter() {
        let th = |n: usize, w: f32| flow(&panel(json!({"fit": "all"})), &answer(n), w, 400., &est).thread;
        assert_eq!(th(6, 900.), 0.3);
        assert!(th(900, 700.) < 0.3 && th(900, 700.) > 0.);
        // 帯にしかならない本数なら、糸も凡例も出さない
        let f = flow(&panel(json!({"fit": "all"})), &answer(900), 300., 400., &est);
        assert_eq!((f.thread, f.lots.iter().flat_map(|l| &l.items).any(|i| matches!(i, Item::Thread { .. }))), (0., false));
    }

    /// 図の中で広げた・前から描くにした形は、組みの選びを替えたら始めに戻る
    #[test]
    fn view_resets_when_the_panel_changes() {
        let mut p = panel(json!({"fit": "all"}));
        let mut v = View::default();
        v.act(&p, Act::Lane(1, true));
        v.act(&p, Act::Front(true));
        v.put(&mut p);
        assert_eq!(p["_lg"], json!({"all": null, "lanes": {"1": true}, "front": true, "zoom": null}));
        let mut q = panel(json!({"fit": "all", "axis": "elapsed"}));
        v.put(&mut q);
        assert!(q["_lg"].is_null());
        v.act(&q, Act::All(false));
        v.put(&mut q);
        assert_eq!(q["_lg"], json!({"all": false, "lanes": {}, "front": false, "zoom": null}));
    }

    /// なぞった範囲・ホイールで拡大しても、元の範囲の外へ出ず、30 分より狭くならない。元まで広がれば拡大をやめる
    #[test]
    fn zoom_stays_inside_the_whole_range() {
        let full = (0., 100. * HOUR);
        let r = Range { at: full, full, x: (100., 900.) };
        assert_eq!(r.zoom_to(300., 500.), Act::Zoom(Some((25. * HOUR, 50. * HOUR))));
        assert_eq!(r.zoom_to(500., 300.), r.zoom_to(300., 500.));
        assert_eq!(r.zoom_to(0., 300.), Act::Zoom(Some((0., 25. * HOUR))));
        let Act::Zoom(Some((a, b))) = r.zoom_to(500., 501.) else { panic!("狭いなぞりでも拡大する") };
        assert_eq!(b - a, ZOOM_MIN);
        // 指の所の時刻は動かない
        let Act::Zoom(Some((a, b))) = r.zoom_by(300., true) else { panic!("ホイールで拡大する") };
        assert!(((a + (b - a) * 0.25) / HOUR - 25.).abs() < 0.01, "{a} {b}");
        let near = Range { at: (HOUR, 99. * HOUR), ..r };
        assert_eq!(near.zoom_by(500., false), Act::Zoom(None));
    }

    /// 拡大した図は、範囲の外の棒を描かず、いまの範囲と元の範囲の帯を出す
    #[test]
    fn a_zoomed_chart_draws_only_the_range() {
        let d = answer(24);
        let mut p = panel(json!({}));
        let base = flow(&p, &d, 900., 400., &est);
        let Act::Zoom(Some((a, b))) = base.range.zoom_to(base.range.x.0 + 100., base.range.x.0 + 250.) else { panic!("拡大する") };
        p["_lg"]["zoom"] = json!([a, b]);
        let f = flow(&p, &d, 900., 400., &est);
        let beads = |f: &Flow| -> Vec<(f32, f32)> {
            let one = |i: &Item| if let Item::Bead { x, w, .. } = i { Some((*x, x + w)) } else { None };
            f.lots.iter().flat_map(|l| l.items.iter().filter_map(one)).collect()
        };
        let (l, r) = f.range.x;
        assert!(f.zoom.is_some() && base.zoom.is_none());
        assert!(!beads(&f).is_empty() && beads(&f).len() < beads(&base).len());
        assert!(beads(&f).iter().all(|(x0, x1)| *x0 >= l - 0.5 && *x1 <= r + 0.5), "{:?}", beads(&f));
        assert_eq!(f.head.iter().filter(|i| matches!(i, Item::Over { .. })).count(), 2);
    }

    /// 一覧は、図に描いていないロットの全部・札で畳んだロットの全部を出す（漏れも重なりも無い）
    #[test]
    fn lists_hold_every_lot_that_is_not_shown() {
        use face::{Face, LotRow};
        let d = answer(60);
        let mut p = panel(json!({"axis": "elapsed"}));
        let rows = |f: &Flow| -> Vec<LotRow> {
            if let Some(Face::List(l)) = &f.face {
                l.rows.clone()
            } else {
                vec![]
            }
        };
        p["_lg"]["face"] = "rest".into();
        let f = flow(&p, &d, 900., 240., &est);
        let mut all: Vec<String> = rows(&f).into_iter().map(|r| r.key).collect();
        assert!(!all.is_empty() && !f.lots.is_empty());
        all.extend(f.lots.iter().map(|l| l.key.clone()));
        all.sort();
        all.dedup();
        assert_eq!((all.len(), rows(&f).len() + f.lots.len()), (60, 60));
        let keys: Vec<Value> = d["lots"].as_array().unwrap().iter().take(20).map(|l| l["key"].clone()).collect();
        p["_lg"] = json!({"face": "hid", "pick": {"keys": keys, "focus": keys[0], "why": "Find", "drawer": false}});
        let f = flow(&p, &d, 900., 400., &est);
        let Some(foot::Picked::Set { mems, .. }) = &f.foot.pick else { panic!("何本もの札") };
        let mut all: Vec<String> = rows(&f).into_iter().map(|r| r.key).collect();
        assert!(!all.is_empty() && !mems.is_empty());
        all.extend(mems.iter().map(|m| m.0.clone()));
        all.sort();
        let mut want: Vec<String> = keys.iter().map(|k| k.as_str().unwrap().to_string()).collect();
        want.sort();
        assert_eq!(all, want);
    }

    /// 下の段が入らないほど狭いときは、選んでいなくても色の凡例を畳む（前は「前から描く」の口がパネルの外に切れた。版 3.193.0）
    #[test]
    fn a_narrow_scrolling_panel_folds_the_color_key() {
        let p = panel(json!({"fit": "all"}));
        let n = |w: f32| flow(&p, &answer(60), w, 240., &est).foot.legend_n;
        assert_eq!((n(900.), n(400.)), (1, 0));
    }

    /// 下の段は、何の色分けか・何色が何かを、探す欄の広さ・範囲の字・順の名より先に残す（低いパネルで、図に多い色の意味が「ほか 3」に隠れていた）
    #[test]
    fn a_narrow_foot_keeps_what_the_colors_mean() {
        let p = panel(json!({"color": "@lt"}));
        let mut d = answer(60);
        for (i, l) in d["lots"].as_array_mut().unwrap().iter_mut().enumerate() {
            l["lead"] = (600 + i * 30).into();
        }
        let full = flow(&p, &d, 1400., 240., &est).foot;
        assert!(full.named && !full.brief && full.legend_n > 1, "{full:?}");
        let (mut brief, mut thin) = (0, 0);
        for w in (400..1400).step_by(20) {
            let f = flow(&p, &d, w as f32, 240., &est).foot;
            brief += (f.brief && f.named && f.legend_n == full.legend_n) as u32;
            if f.legend_n > 0 && (f.legend_n < full.legend_n || !f.named) {
                thin += 1;
                assert!(f.brief && !f.order && f.find_w < foot::FIND, "{w}: {f:?}");
            }
        }
        assert!(brief > 0 && thin > 0, "{brief} {thin}");
    }

    /// 選んでいないとき、入る幅があるのに、凡例も色分けの名も両方消すことはない
    #[test]
    fn a_low_panel_always_says_the_coloring() {
        let p = panel(json!({"fit": "all", "color": "@step"}));
        let mut only = 0;
        for w in (300..900).step_by(4) {
            let f = flow(&p, &answer(60), w as f32, 240., &est).foot;
            only += (f.named && f.legend_n == 0) as u32;
            // 名 1 つ分の空きがあるかは、名を出す形が 1 度でも入った幅から上で見る
            assert!(f.named || f.legend_n > 0 || only == 0, "{w}: {f:?}");
        }
        assert!(only > 0);
    }

    /// 拡大中も、初めの日と日の境の日付が、札の下の段に出る（札が日付を隠していた）
    #[test]
    fn a_zoomed_axis_keeps_every_date() {
        let d = answer(24);
        let mut p = panel(json!({}));
        let base = flow(&p, &d, 900., 400., &est);
        let Act::Zoom(Some((a, b))) = base.range.zoom_to(base.range.x.0 + 100., base.range.x.0 + 400.) else { panic!("拡大する") };
        p["_lg"]["zoom"] = json!([a, b]);
        let f = flow(&p, &d, 900., 400., &est);
        let lines = f.head.iter().filter(|i| matches!(i, Item::Line { kind: Rule::Day, .. })).count();
        let day = |i: &Item| if let Item::Text { x, y, role: Role::Day, .. } = i { Some((*x, *y)) } else { None };
        let days: Vec<(f32, f32)> = f.head.iter().filter_map(day).collect();
        assert!(lines > 0 && days.len() >= lines, "{lines} {days:?}");
        // 札は図の左の上の端から始まる。いちばん左の日付も、その下の段にある
        assert!(days.iter().any(|(x, _)| *x < f.range.x.0 + 40.) && days.iter().all(|(_, y)| *y >= 30.), "{days:?}");
    }
}

//! 画面 1 枚の見せる値（見出し帯・ダッシュボードの道具の段・絞りの段・パネル）を、問い合わせの答えと窓の大きさからまとめる。
//! 画面（view）と、撮影の道具の見せる値の書き出し（examples/vm_dump.rs）が同じ関数を通る（Web の DOM の字と突き合わせる物と、
//! 描く物が同じになる）。

use super::{board, boards, dash, facet, grid, menu, panel, pop, slice, tabs, win};
use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;

/// 字の幅を測る係（字・大きさ px・太字 → 幅 px）。画面は体の字体で測り、書き出しは見積もり（estimate）を使う。
pub type Measure<'a> = &'a dyn Fn(&str, f32, bool) -> f32;

/// 字の幅の見積もり（今の画面の textW が字体を測れないときの代わり: ASCII と半角カナは 0.58em・ほかは 1em）。
pub fn estimate(t: &str, size: f32, _bold: bool) -> f32 {
    t.chars().map(|c| if c.is_ascii() || ('\u{ff61}'..='\u{ff9f}').contains(&c) { 0.58 } else { 1. }).sum::<f32>() * size
}

/// 見出し帯の入力（問い合わせの答え。読めていない物は None）。
#[derive(Default)]
pub struct HeadIn {
    pub build: Option<Value>,
    pub config: Option<Value>,
    pub sources: Option<Value>,
    pub me: Option<Value>,
    pub ui_state: Option<Value>,
    /// この PC のアプリとショートカットの様子（窓の GET /__desktop/install。窓の外は None）
    pub install: Option<Value>,
}

/// 見出し帯の動きの札。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Idle,
    /// LotDsp に問い合わせ中
    Ask,
    Busy,
    Done,
    Took,
    Stop,
    Error,
}

impl Status {
    pub fn word(self) -> &'static str {
        match self {
            Status::Idle => "待機中",
            Status::Ask => "LotDsp 取得中",
            Status::Busy => "計算中",
            Status::Done => "解析完了",
            Status::Took => "取込完了",
            Status::Stop => "中止",
            Status::Error => "エラー",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Head {
    pub name: String,
    pub subtitle: String,
    pub version: String,
    pub tabs: Vec<tabs::Tab>,
    /// データ元の札（「LotDsp（直接）」。読む前は「確認中」）と、貼り付けだけか
    pub route: String,
    pub paste: bool,
    /// 自分の札（区分の名前。読む前は「確認中」・読めなければ「権限 ?」）
    pub role_name: String,
    pub role: tabs::Role,
    /// マスタ管理を出すか（権限の答えの canOpenMaster。読む前は出す）
    pub master: bool,
    /// 「アプリ」の点（ショートカットが欠けている。「今後たずねない」にした人には出さない。今の画面の app.js の paintAppDot）
    pub app_dot: bool,
    /// 計算の動きの札
    #[serde(skip)]
    pub status: Status,
    /// いま取り込んでいるロット（計算のタブに添える）
    #[serde(skip)]
    pub lot: String,
}

pub fn head(i: &HeadIn) -> Head {
    let app = i.config.as_ref().map(|c| &c["app"]);
    let text = |v: Option<&Value>, k: &str, def: &str| v.and_then(|v| v[k].as_str()).unwrap_or(def).to_string();
    let items: Vec<Value> = i.sources.as_ref().and_then(|s| s["items"].as_array().cloned()).unwrap_or_default();
    let memo = i.ui_state.as_ref().map(|u| tabs::memo(u, "tpa.tabs.v1")).unwrap_or(Value::Null);
    let me = i.me.as_ref();
    let (route, paste) = if i.config.is_some() { tabs::route(i.config.as_ref(), false) } else { ("確認中".into(), false) };
    let role_name = match me {
        Some(m) => m["role"].as_str().unwrap_or("権限 ?").to_string(),
        None => "確認中".into(),
    };
    Head {
        name: text(app, "name", "LotScope"),
        subtitle: text(app, "subtitle", ""),
        version: text(i.build.as_ref(), "version", ""),
        tabs: if i.sources.is_some() && me.is_some() { tabs::build(&items, me, &memo) } else { Vec::new() },
        route,
        paste,
        role: tabs::role(&role_name),
        role_name,
        master: me.is_none_or(|m| m["canOpenMaster"].as_bool() != Some(false)),
        app_dot: i.install.as_ref().is_some_and(|v| shortcut_missing(v) && v["shortcut"]["declined"].as_bool() != Some(true)),
        status: Status::Idle,
        lot: String::new(),
    }
}

/// ショートカットが欠けているか（アプリが入っていて、作る場所〈places〉のどれかに正しいショートカット〈links〉が無い）。
/// 今の画面の app.js の shortcutMissing・shortcutPlaces と同じ: 斜線をそろえ、大文字小文字を見ず、場所の中にあるかで見る。
pub fn shortcut_missing(install: &Value) -> bool {
    let norm = |v: &Value| v.as_str().unwrap_or("").replace('/', "\\").to_lowercase();
    let list = |k: &str| install["shortcut"][k].as_array().cloned().unwrap_or_default();
    let links: Vec<String> = list("links").iter().map(norm).collect();
    install["installed"].as_bool() == Some(true)
        && list("places").iter().any(|pl| {
            let dir = format!("{}\\", norm(pl).trim_end_matches('\\'));
            !links.iter().any(|l| l.starts_with(&dir))
        })
}

/// ダッシュボードの入力（問い合わせの答え）。
#[derive(Default)]
pub struct DashIn {
    pub list: Option<Value>,
    pub tree: Option<Value>,
    pub sources: Option<Value>,
    pub ui_state: Option<Value>,
    /// パネルの id → 答え（引いている間は無い・失敗は Err）
    pub answers: HashMap<String, Result<Value, String>>,
    /// 値の計算の段が覚えた、計算の無い総計（今の画面の pivot-calc.js の raws。組む間に届いた答えから）
    pub raws: super::pcalc::Raws,
    /// 引き直した時刻（この PC の時計の時・分。まだなら None）
    pub at: Option<(u32, u32)>,
    /// 開いている面と、暦の状態（見ている月・押した始めの日）
    pub pop: Option<pop::Kind>,
    pub cal: pop::Cal,
    /// セット（/api/dashboard-sets の答え）・面の確かめの段（もう一度押すと消える: remove・setdel）・開いている右クリックのメニュー
    pub sets: Option<Value>,
    pub confirm: String,
    pub menu: Option<menu::Menu>,
    /// 「セットとして保存…」の打った物
    pub save: boards::SaveIn,
    /// パネルを絞る面の状態（開いているパネル・絞り込み・段・値で絞る部品）
    pub filter: Option<super::dfilter::DfIn>,
    /// 浮かぶ「値で絞る」の面の状態（組む所の条件を足す・直す）
    pub vfp: Option<super::vfilter::PopIn>,
    /// 稼働のガントの横の範囲を決める面の状態（pop が Win のとき）
    pub win: Option<win::WinIn>,
    /// 稼働のガントの色分けの、色を決めた区分の順（gantt::cats_key ごと。範囲を替えても同じ区分は同じ色）
    pub cats: HashMap<String, Vec<String>>,
    /// ABC 分析で見ている設備（パネルの id → 名前。空は全設備。この画面のあいだだけ）と、設備の選ぶ欄を開いているパネル
    pub abc_eq: HashMap<String, String>,
    pub abc_open: Option<String>,
    /// ロットの流れの見え方（パネルの id → 広げる・前から描く。この画面のあいだだけ）
    pub lots: HashMap<String, super::lotflow::View>,
    /// 選んだロット（どのロットの流れのパネルにも映す）と、指で触れている所
    pub pick: super::lotflow::pick::Pick,
    pub lot_hot: Option<super::lotflow::pick::Hover>,
    /// 図に指を置いて出している説明
    pub tip: Option<super::tip::Tip>,
    /// ロットの流れの下の段から開いている面（パネル・種類。pop が Lots のとき）と、色分けできる列（読む物ごと）
    pub lot_face: Option<(String, super::lotflow::face::Which)>,
    pub lot_cols: HashMap<String, Vec<String>>,
    /// 積み上げを一時的に合計で見ているパネル（保存しない・覚えない。ほかのダッシュボードを開くと戻る）
    pub flat: std::collections::BTreeSet<String>,
    /// 題を変えているパネル（pop が Title のとき）
    pub title: String,
    /// 開いている明細の窓の状態（一時の表示。覚えない）
    pub drill: Option<super::drill::State>,
    /// 編集の状態（段 G2c。編集の間は、この組みを見せて数える）
    pub edit: Option<super::edit::Edit>,
    /// 縦に並べる型のグリッドを送った分（px。今の画面の #dashGrid の scrollTop。見せる値で 0〜送れる分に収める）
    pub scroll: f32,
    /// 縦に並べる型で、引いている間に下の端で足した段の数（今の画面の edgeScroll。放すと 0）
    pub grow: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Dash {
    pub picker: dash::Picker,
    /// セットを使っているとき: セットの札とタブ（このときボードの札〈picker〉は出さない）
    pub set_bar: Option<boards::SetBar>,
    pub menu: Option<menu::Menu>,
    pub when: String,
    pub slicer: Option<dash::Slicer>,
    /// 開いている面の中身
    pub pop: Option<pop::Pop>,
    pub areas: grid::Areas,
    pub panels: Vec<Panel>,
    /// 開いているダッシュボードの id（覚えに書く）
    pub id: String,
    pub loaded: bool,
    /// 帯を出していない（道具の段に「スライサー OFF ▾」を出す）
    pub slicer_off: bool,
    /// ダッシュボードが 1 つも無い（組み込みも外した）: グリッドの真ん中の知らせ（見出し・次にすること）。このとき「編集」は出さない
    pub none: Option<(String, String)>,
    /// 開いている明細の窓の見せる値と、行の表の初めの 20 行の字（突き合わせが読む）
    pub drill: Option<super::drill::View>,
    pub drill_rows: Vec<Vec<String>>,
    /// 編集のとき（段 G2c）: 道具の 2 段目・空いたマス・選んだパネル・引いている所の影
    pub edit: Option<EditVm>,
    /// 縦に並べる型のとき（段 G2c-1）: 送れる分・下に足す帯・下の知らせの帯
    pub flow: Option<Flow>,
    /// 組む所（段 G2c-2。今の画面の #dbEditor）と、組んでいるパネルの下の札（.db-ftag: 置き場と字）
    pub compose: Option<super::compose::Vm>,
    pub focus_tag: Option<(grid::Rect, String)>,
    /// 図に指を置いたときの説明の札（面・右クリックのメニュー・明細の窓を開いている間は出さない）
    pub tip: Option<super::tip::Tip>,
}

/// 縦に並べる型の見せる値（今の画面の paintFlow・paintScrollState）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Flow {
    /// 送った分（0〜max に収めた物）と、送れる分（中身の高さ − 見える高さ）
    pub scroll: f32,
    pub max: f32,
    /// 編集のとき: 最後の段の下に足す帯（置き場と、もう足せないときの字〈足せるときは空で「＋ パネル」を出す〉）
    pub band: Option<(grid::Rect, String)>,
    /// 見ているとき: 下の知らせの帯（下の端まで見たか・上の端か・下にあと何枚・全部の枚数）
    pub bar: Option<FlowBar>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FlowBar {
    pub end: bool,
    pub top: bool,
    pub below: usize,
    pub total: usize,
}

/// 編集の見せる値（段 G2c）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct EditVm {
    pub bar: super::edit::Bar,
    /// 空いたマス（列・段と置き場）
    pub cells: Vec<(i64, i64, grid::Rect)>,
    pub sel: String,
    /// 引いている所の影（置き場・字「w × h」〈置けないときは「（重なるので置けません）」まで〉・置けるか）と、引いているパネル
    pub ghost: Option<(grid::Rect, String, bool)>,
    pub drag: String,
    /// 知らせのそばの言葉（編集中は「編集中」の札）
    pub hint: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Panel {
    pub id: String,
    pub rect: grid::Rect,
    /// 見せるときの縮め（組んでいる焦点の枠が空きに入らないとき 1 より小さい。置き場 x・y は縮めた後の窓の座標・ほかはどれも縮める前の大きさ）
    pub zoom: f32,
    pub title: String,
    /// 題の中で、スライサーの期間に置き換えた所（バイトの範囲。淡い藍の地で見せる）
    pub title_mark: Option<std::ops::Range<usize>>,
    /// スライサーが効いている印の字（題の横の札。効いていなければ空）
    pub badge: String,
    /// 印を絵だけに畳む（題が切れる・狭いパネル。中身は札の説明に）
    pub badge_icon: bool,
    /// 形ごとの題の横の札（稼働のガントの全体の稼働率・区間なし）と、添え書きの行の右の横の範囲の札
    pub own: Option<win::Badge>,
    pub win: Option<win::Bar>,
    /// 題の左の点の色（合わせた表は無い）
    pub dot: Option<u32>,
    /// 題の下の添え書き（数字・合わせた表は出さない）
    pub sub: String,
    pub warn: Option<dash::Warn>,
    pub emph: bool,
    /// 見せ方（枠・系列の色の頭・スタイル）
    pub look: super::look::Look,
    /// 中身の大きさ（W・H）
    pub body_w: f32,
    pub body_h: f32,
    pub body: Body,
    /// 下の知らせ
    pub foot: String,
    /// この PC の絞り込みの札（鍵・字。見出しの下に出し、× で 1 つずつ外す）と、札の段の高さ（.db-pq: 2 段まで・下の余白 4）
    pub quick: Vec<(String, String)>,
    pub quick_h: f32,
    /// 見出しの「絞る」の字（効いていれば「絞り込み n」。編集のときは数だけ）
    pub filt: String,
    /// 見出しの道具（見ているとき・編集・狭いパネルの ⋯）
    pub tools: super::edit::Tools,
    /// 「積み上げ｜合計」の札（合計にしているか・2 つの字）と、合計で見ている間の知らせ（添え書きの右）
    pub flat: Option<(bool, [&'static str; 2])>,
    pub flat_note: String,
    /// 数を見出しに置く（数字のパネルの中身が字の下限より低いとき。数と単位）
    pub head_num: Option<(String, String)>,
    /// 升の置き場（列・段・幅・高さ）
    pub at: [i64; 4],
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum Body {
    Wait,
    Error(String),
    Kpi(panel::Kpi),
    Bars(panel::Bars, panel::BarLayout),
    Trend(super::trend::Trend),
    /// 長期推移・設備の実力（段 G2c-4e）
    Long(super::long::Long),
    /// 稼働のガント（段 G2c-4f）
    Gantt(super::gantt::Gantt),
    /// ABC 分析（段 G2c-4g）
    Abc(super::abc::Abc),
    /// ロットの流れ（段 G2c-4h）
    Lots(super::lotflow::Flow),
    /// 選んだロットの工程表（段 G2c-4h-2）
    Steps(super::lotflow::steps::Sheet),
    /// バブル（段 G2c-3 の前に移した形。利用者の求め 2026-12-17）
    Bubble(super::bubble::Bubble),
    /// 下絵で描く形（積み上げ・ドーナツ・ツリーマップなど。段 G4-2）
    Plot(super::plot::Plot),
    /// 表・詰め方・列に分けた表ごとの列の幅
    Board(board::Board, board::Fit, Vec<board::Widths>),
    /// 表だけの形（visual none）
    Table(super::ptable::Table),
    /// 設備ごとに並べる（esplit の facets）
    Facets(facet::Facets),
    /// パネルのスライサー（値の札）
    Slicer(super::spanel::Spanel),
    /// 段 G1 でまだ移していない形（形の名前）
    Later(String),
}

/// 表の中の知らせの 1 行の高さ（12px の字）。これより低い中身には字が入らない
const LOW_LINE: f32 = 16.;

/// 設備ごとに並べられる形（下絵で描く図〈plot::has〉も。ほかの形は後の段）
const FACET_OK: [&str; 13] =
    ["kpi", "none", "bar", "column", "lollipop", "time", "line", "area", "combo", "stackarea", "bubble", "longterm", "capacity"];

/// 基準線の名前の幅を測って入れる。
fn name_refs(t: &mut super::trend::Trend, measure: Measure) {
    let fs = t.fs;
    t.refs.iter_mut().for_each(|r| r.tw = measure(&r.text, fs, true) + 4.);
}

/// 答え 1 つを図にする（図と下の知らせ。ダッシュボードのパネルと、一覧の集計表の図）。(w, h) … 幅・高さ。meta … 数字の添え書き。
/// 設備ごとに並べる形は、設備ごとの答えで自分を呼ぶ。
pub fn fig(p: &Value, d: &Value, (w, h): (f32, f32), meta: &str, srcs: &[Value], measure: Measure) -> (Body, String) {
    let visual = s(p, "visual");
    let mut foot = String::new();
    if d["facets"].is_array() {
        if !FACET_OK.contains(&visual) && !super::plot::has(visual) {
            return (Body::Later("設備ごとに並べる".into()), foot);
        }
        let f = facet::facets(p, d, w, h, |one, a, cw, ch| {
            if visual == "kpi" {
                // 大きさの見積もりは 幅 −2・高さ −22 で、収めるのは描いた箱（kpi は幅から 8 を引いて見るので足す）で
                let mut k = panel::kpi(one, a, String::new(), (cw - 2.).floor().max(60.), (ch - 22.).floor().max(40.), measure);
                k.fit = super::kpilay::fit(&k, &one["fmt"], cw - facet::PAD_W + 8., ch - facet::PAD_H, measure);
                return (Body::Kpi(k), String::new());
            }
            // 組んでいる間に縮めた分も、図の高さの割合で分ける（小さい図の凡例が、縮めた間だけ消えた）
            fig(one, a, ((cw - facet::PAD_W).max(60.), (ch - facet::PAD_H).max(40.)), "", srcs, measure)
        });
        foot = if super::plot::has(visual) { super::plot::fit_note(f.more.clone(), w, measure) } else { f.more.clone() };
        return (Body::Facets(f), foot);
    }
    let marked = super::ptable::partial_mark(d, if visual == "none" { "\n" } else { " " });
    let d = marked.as_ref().unwrap_or(d);
    let body = match visual {
        "none" => {
            let (t, note) = super::ptable::table(p, d, w.floor().max(60.), h.floor(), measure);
            foot = note;
            Body::Table(t)
        }
        "kpi" => Body::Kpi(panel::kpi(p, d, meta.to_string(), w, h, measure)),
        "bar" => {
            let mut b = panel::bars(p, d, h);
            let longest = b.rows.iter().map(|r| measure(&r.name, b.fs, false)).fold(0., f32::max);
            b.refs.iter_mut().for_each(|r| r.tw = measure(&r.text, b.fs, true) + 4.);
            let fig = (h - if b.legend.is_empty() { 0. } else { super::trend::LEGEND_H }).max(60.);
            let k = b.rows.first().map_or(1, |r| r.cells.len());
            let side = b.rows.iter().flat_map(|r| &r.cells).filter(|c| !c.tag.is_empty()).map(|c| c.side().1).fold(0., f32::max);
            let l = panel::bar_layout(w, fig, b.rows.len(), k, longest, !b.refs.is_empty(), side);
            panel::place_bars(&mut b, &l);
            foot = b.note.clone();
            Body::Bars(b, l)
        }
        // 時系列を選んでも行の 1 段目が時の段でなければ縦棒（今の画面と同じ）
        "column" | "lollipop" | "time" if visual != "time" || !super::trend::is_time(d) => {
            let (mut t, note) = super::column::column(p, d, w, h, measure);
            name_refs(&mut t, measure);
            foot = note;
            Body::Trend(t)
        }
        "time" | "line" | "area" | "combo" | "stackarea" => {
            let q = dash::with_eqs(p, srcs);
            let mut t = super::trend::trend(&q, d, w, h, measure);
            name_refs(&mut t, measure);
            foot = super::trend::below_note(d);
            if super::slice::truthy(&p["list"]) {
                // 1 段に入らない凡例は 2 段に折り、その分だけ図を低くする（「ほか 1」の線が何か、分からなかった）
                let rows = |l: Vec<super::trend::Leg>| super::trend::wrap_legend(l, w, if h >= 150. { 2 } else { 1 }, measure);
                let mut legs = rows(std::mem::take(&mut t.legend));
                if legs.len() > 1 {
                    t = super::trend::trend(&q, d, w, h - super::trend::LEGEND_H * (legs.len() - 1) as f32, measure);
                    name_refs(&mut t, measure);
                    legs = rows(std::mem::take(&mut t.legend));
                }
                // 点が画素より密な線は細く（太い線が面のようにつながり、棒もほかの線も隠した）
                let points = panel::arr(&d["orders"][0]).len();
                for x in t.shapes.iter_mut().filter(|_| points as f32 > w * 0.6) {
                    if let super::trend::Shape::Line { width, halo, .. } = x {
                        (*width, *halo) = (width.min(1.), false);
                    }
                }
                let mut legs = legs.into_iter();
                (t.legend, t.legend_more) = (legs.next().unwrap_or_default(), legs.collect());
            }
            if super::slice::truthy(&d["link"]) {
                let ms = panel::arr(&d["measures"]);
                super::trend::fit_legend(&mut t.legend, w, measure, &super::trend::short_names(p, ms), super::trend::same_tail(ms));
            }
            Body::Trend(t)
        }
        "longterm" | "capacity" => {
            let (mut t, note) = super::long::long(p, d, w.floor().max(60.), h.floor().max(40.), measure);
            t.refs.iter_mut().for_each(|r| r.tw = measure(&r.text, t.fs, true) + 4.);
            super::trend::fit_legend(&mut t.legend, w, measure, &[], false);
            foot = note;
            Body::Long(t)
        }
        "bubble" => Body::Bubble(super::bubble::bubble(p, d, w, h)),
        "gantt" => {
            let (g, note) = super::gantt::gantt(p, d, w.floor().max(60.), h.floor().max(40.), measure);
            foot = note;
            Body::Gantt(g)
        }
        "abc" => Body::Abc(super::abc::abc(p, d, w.floor().max(60.), h.floor().max(40.), measure)),
        "lotgantt" if s(&p["ops"], "view") != "steps" => {
            Body::Lots(super::lotflow::flow(p, d, w.floor().max(60.), h.floor().max(40.), measure))
        }
        "lotgantt" => Body::Steps(super::lotflow::steps::sheet(p, d, w.floor().max(60.), h.floor().max(40.), measure)),
        "board" => {
            let b = board::board(p, d);
            let two = b.heads.iter().any(|h| !h.cols.is_empty());
            let hs: Vec<board::RowH> = b.rows.iter().map(board::Row::h).collect();
            let f = board::fit(w, h - BOARD_HEAD, super::ptable::sizes(&p["fmt"]), &hs, two);
            foot = board::more_text(&b, &f);
            let ws = board::table_widths(&b, &f, w, measure);
            Body::Board(b, f, ws)
        }
        v if super::plot::has(v) => {
            let (t, note) = super::plot::plot(p, d, w, h, measure);
            // 並べた小さな図の知らせは、まとめた後にパネルの幅で見る
            foot = match () {
                _ if p["_many"] == true => note,
                _ if super::slice::truthy(&p["list"]) => super::plot::fit_note_list(note, w, measure),
                _ => super::plot::fit_note(note, w, measure),
            };
            Body::Plot(t)
        }
        v => Body::Later(panel::visual_name(v).to_string()),
    };
    // 横棒・縦棒の知らせは切った数の後ろ・長期推移の知らせは前に付ける（今の画面の note と out.note の順）
    let one = super::link::one_note(visual, d);
    if !one.is_empty() {
        let xs = if matches!(visual, "longterm" | "capacity") { [one, foot] } else { [foot, one] };
        foot = xs.into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join("・");
    }
    (body, foot)
}

/// 合わせた表の上の段の高さ（.db-boardhead の min-height 22）と、表との間 4。
const BOARD_HEAD: f32 = 22. + 4.;
/// 数字のパネルの数の字の下限（panel::kpi と同じ 12px）
const KPI_MIN: f32 = 12.;

/// 開いているダッシュボード（覚え tpa.dash.v1 の id → 既定 → 一覧の最後）と、その覚え。
pub fn current(i: &DashIn) -> (Option<&Value>, Value) {
    let memo = i.ui_state.as_ref().map(|u| tabs::memo(u, "tpa.dash.v1")).unwrap_or(Value::Null);
    let remembered = memo["id"].as_str().map(str::to_string).or_else(|| memo["id"].as_i64().map(|n| n.to_string())).unwrap_or_default();
    // 空から作っている間は、開いている物が無い（今の画面の S.id = null）
    let cur = if i.edit.as_ref().is_some_and(|e| e.blank) { None } else { i.list.as_ref().and_then(|l| dash::current(l, &remembered)) };
    (cur, memo)
}

/// 見せる・数える組み（編集の間は編集の組み・ほかは開いている物の body）。
pub fn body<'a>(i: &'a DashIn, cur: Option<&'a Value>) -> &'a Value {
    static NULL: Value = Value::Null;
    match &i.edit {
        Some(e) => &e.layout,
        None => cur.map(|c| &c["body"]).unwrap_or(&NULL),
    }
}

/// 今日（'YYYY-MM-DD'。答えの now から。控えの時計に合わせる〈この PC の時計でなく〉）。
pub fn today(i: &DashIn) -> String {
    i.answers
        .values()
        .find_map(|a| a.as_ref().ok().and_then(|d| d["now"].as_str().map(|t| t.get(0..10).unwrap_or("").to_string())))
        .unwrap_or_default()
}

pub fn dash(i: &DashIn, win_w: f32, win_h: f32, header_h: f32, measure: Measure) -> Dash {
    let null = Value::Null;
    let list = i.list.as_ref().unwrap_or(&null);
    let (cur, memo) = current(i);
    let id = cur.map(dash::id_of).unwrap_or_default();
    let body = body(i, cur);
    let panels_in: &[Value] = body["panels"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    // 縦に並べる型（layout.flow = "scroll"）は、見ているときも 1 画面（8 段）か下の端までの段を描く（今の画面の gridRows）
    let scroll_flow = body["flow"].as_str() == Some("scroll");
    let bottom = panels_in.iter().map(|p| u(p, "y", 0) + u(p, "h", 1)).max().unwrap_or(0);
    let rows = match &i.edit {
        Some(e) => e.grid_rows().clamp(1, 1200) as u32 + if scroll_flow { i.grow } else { 0 },
        None if scroll_flow => bottom.clamp(grid::SCREEN_ROWS, 1200),
        None => body["rows"].as_u64().unwrap_or(8).clamp(1, 1200) as u32,
    };
    let today = today(i);
    let slice = &memo["slice"][id.as_str()];
    let cfg = pop::bar_cfg(&memo, &id, body, i.edit.is_some());
    let off = pop::bar_off(&cfg);
    let loaded = i.list.is_some();
    let srcs: Vec<Value> = i.sources.as_ref().and_then(|s| s["items"].as_array().cloned()).unwrap_or_default();
    // その元に設備があるか（組む所の設備の欄）
    let can_equip = |src: &str| srcs.iter().any(|x| x["key"].as_str() == Some(src) && slice::truthy(&x["equip"]));
    let tree = i.tree.as_ref().unwrap_or(&null);
    let groups = dash::equip_groups(tree, s(slice, "set"));
    let hit = ask(i, |a| a.hit_count());
    // ダッシュボードが 1 つも無い（組み込みも外した）ときも、空の組み（8 段・パネル 0 枚）で帯を出す（今の画面の open の空の枝）
    // 編集のときは帯を出さない（道具の段の「スライサー … ×」で分かる）
    let slicer =
        (loaded && !off && i.edit.is_none()).then(|| dash::slicer(slice, tree, &today, (hit, panels_in.len()), &pop::bar_parts(&cfg)));
    let sets = i.sets.as_ref().unwrap_or(&null);
    let set = boards::set_id(&memo, sets);
    let pop = i.pop.map(|k| match k {
        pop::Kind::Board => pop::Pop::Board(boards::board_pop(list, sets, set.as_deref(), cur, &i.confirm)),
        pop::Kind::Pick => pop::pick(slice, tree).map(pop::Pop::Pick).unwrap_or(pop::Pop::PickWait),
        pop::Kind::Date => pop::Pop::Date(pop::cal_pop(&i.cal, &slice["period"], &today)),
        pop::Kind::SetSave => pop::Pop::SetSave(boards::set_save(list, sets, set.as_deref(), cur, &i.save)),
        pop::Kind::SaveAs => pop::Pop::SaveAs(boards::save_as(list, &i.save)),
        pop::Kind::Filter => match (&i.filter, i.filter.as_ref().and_then(|f| panels_in.iter().find(|p| s(p, "id") == f.panel))) {
            (Some(f), Some(p)) => pop::Pop::Filter(Box::new(super::dfilter::pop(f, p, i.edit.is_some()))),
            _ => pop::Pop::PickWait,
        },
        pop::Kind::Vf => match &i.vfp {
            Some(v) => pop::Pop::Vf(Box::new(v.view())),
            None => pop::Pop::PickWait,
        },
        pop::Kind::Win => match i.win.as_ref().and_then(|w| Some((w, win_state(i, &w.panel)?))) {
            Some((w, st)) => pop::Pop::Win(Box::new(win::pop(w, &st))),
            None => pop::Pop::PickWait,
        },
        // 中身は図が作る（下で図から移す）
        pop::Kind::Lots => pop::Pop::PickWait,
        pop::Kind::Title => match panels_in.iter().find(|p| s(p, "id") == i.title) {
            Some(p) => pop::Pop::Title(pop::TitlePop {
                head: "題を変える".into(),
                note: "空にすると、組みから自動で付けます".into(),
                auto: super::compose::auto_title(p, &srcs),
            }),
            None => pop::Pop::PickWait,
        },
        pop::Kind::Cfg => {
            pop::Pop::Cfg(pop::cfg_pop(&cfg, i.edit.is_some(), panels_in.iter().filter(|p| s(p, "visual") == "slicer").count()))
        }
    });
    let mut areas = grid::areas(win_w, win_h, header_h, slicer.is_some(), i.edit.is_some());
    let mut scroll = (0., 0.);
    if scroll_flow {
        // 1 段の高さは下の帯を引く前の箱で測る（今の画面の measureRow）。見ているときは見える箱から下の帯の分を引く
        let row_h = grid::scroll_row_h(areas.grid.h);
        if i.edit.is_none() {
            areas.grid.h = (areas.grid.h - grid::FLOWBAR_H).max(0.);
        }
        let full = grid::scroll_layout(&areas.grid, rows, row_h, 0.);
        let max = (full.h - areas.grid.h).max(0.);
        scroll = (i.scroll.clamp(0., max), max);
        areas.layout = grid::scroll_layout(&areas.grid, rows, row_h, scroll.0);
    }
    // 組む所（段 G2c-2）: 組んでいるパネルは、グリッドの大きさのまま組む所の左の空きの真ん中に置く（入らなければ縮める）
    let compose = i.edit.as_ref().and_then(|e| e.compose.as_ref());
    let focus = compose.and_then(|c| {
        let p = panels_in.iter().find(|p| s(p, "id") == c.id)?;
        let r = grid::place(&areas.layout, rows, u(p, "x", 0), u(p, "y", 0), u(p, "w", 1).max(1), u(p, "h", 1).max(1));
        let g = &areas.grid;
        let ed = super::compose::width(win_w, i.ui_state.as_ref(), c.sizing).0;
        let ((x, y, w, h), z) = super::compose::focus((r.w, r.h), (g.x, g.y, g.w, g.h), ed, win_w);
        // 中身は確定後の大きさ（r）で組み、z 倍に縮めて見せる（view の theme::zoomed。今の画面の transform: scale と同じ）
        Some((
            c.id.as_str(),
            grid::Rect { x, y, w: r.w, h: r.h },
            z,
            grid::Rect { x, y: y + h + 8., w, h: 22. },
            super::compose::focus_tag((r.w, r.h), z),
        ))
    });
    let cx = PanelCx {
        grid: &areas.layout,
        rows,
        srcs: &srcs,
        groups: &groups,
        slice,
        today: &today,
        measure,
        edit: i.edit.as_ref(),
        focus: focus.as_ref().map(|f| (f.0, f.1, f.2)),
        flat: &i.flat,
        slicer: (panels_in, &memo["pick"][id.as_str()]),
        win: i.win.as_ref().filter(|_| i.pop == Some(pop::Kind::Win)),
        cats: &i.cats,
        abc: (&i.abc_eq, i.abc_open.as_deref()),
        face: (i.lot_face.as_ref(), &i.lot_cols),
        lots: (&i.lots, &i.pick, i.lot_hot.as_ref()),
        // 工程表のパネルが同じボードにあるときは、図の下に同じ表を出さない
        drawer: !panels_in.iter().any(super::lotflow::steps::is_sheet),
    };
    let mut panels: Vec<Panel> = ask(i, |a| panels_in.iter().map(|p| panel_vm(p, a, i.answers.get(s(p, "id")), &cx)).collect());
    let flow = scroll_flow.then(|| {
        let g = &areas.grid;
        let band = i.edit.as_ref().map(|e| {
            let at = grid::place(&areas.layout, rows, 0, bottom, grid::COLS, 1);
            let n = e.max_panels();
            (at, if e.panels().len() as i64 >= n { format!("パネルは {n} 枚までです") } else { String::new() })
        });
        // 下にまだある枚数は、見える箱の下の端より下に下の端があるパネル（下で切れている物も数える）。今の画面の paintScrollState は
        // 上の端が下にあるパネルだけを数え、下で切れたパネルしか残っていないと、最後まで送っていないのに「↓ 下にあと 0 枚」と出た
        // （作った後の採点の状態が見えない所。GPUI_PLAN の段 G2c-1）。最後まで送っていなければ、ここは 1 枚以上になる
        let bar = i.edit.is_none().then(|| FlowBar {
            end: scroll.0 + g.h >= scroll.1 + g.h - 2.,
            top: scroll.0 < 2.,
            below: panels.iter().filter(|p| p.rect.y + p.rect.h > g.y + g.h + 2.).count(),
            total: panels.len(),
        });
        Flow { scroll: scroll.0, max: scroll.1, band, bar }
    });
    // 下の段から開いた面の中身は、図が作った物（図が替わって中身が無くなれば面も出さない）
    let pop = if i.pop == Some(pop::Kind::Lots) {
        panels
            .iter_mut()
            .find_map(|x| if let Body::Lots(f) = &mut x.body { f.face.take() } else { None })
            .map(|f| pop::Pop::Lots(Box::new(f)))
    } else {
        pop
    };
    // ④ 置き方の知らせ: 組んでいるパネルを描いた大きさで、選んだ置き方がきついか（今の画面の kfit）
    let ktight = compose
        .and_then(|c| panels.iter().find(|x| x.id == c.id))
        .and_then(|x| match &x.body {
            Body::Kpi(k) => Some(k.fit.tight.clone()),
            _ => None,
        })
        .unwrap_or_default();
    // 組んでいるロットの流れが、低いのでまとめた形で始めているか
    let merged = compose.is_some_and(|c| panels.iter().any(|x| x.id == c.id && matches!(&x.body, Body::Lots(f) if f.auto)));
    Dash {
        picker: dash::picker(list, cur),
        set_bar: boards::set_bar(list, sets, set.as_deref(), cur),
        menu: i.menu.clone(),
        tip: i.tip.clone().filter(|_| i.pop.is_none() && i.menu.is_none() && i.drill.is_none()),
        when: i.at.map(|(h, m)| dash::when(h, m)).unwrap_or_default(),
        slicer,
        pop,
        areas,
        panels,
        id,
        loaded,
        slicer_off: loaded && off,
        none: (loaded && cur.is_none() && i.edit.is_none()).then(|| {
            let next = if list["hidden"].as_array().is_some_and(|h| !h.is_empty()) {
                "「外した組み込み」を戻してください"
            } else {
                "ほかのダッシュボードを開いてください"
            };
            ("ダッシュボードがありません".to_string(), format!("左上の ▾ から「＋ 空から作る」か、{next}"))
        }),
        drill: i.drill.as_ref().map(super::drill::view),
        drill_rows: i.drill.as_ref().map(|d| super::drill::first_rows(&d.rv, 20)).unwrap_or_default(),
        edit: i.edit.as_ref().map(|e| edit_vm(e, cur, list, &areas.layout, rows, off, slice, &groups, &today)),
        flow,
        compose: compose.map(|c| {
            let ex_open = i.ui_state.as_ref().is_some_and(|u| u["keys"][super::compose::EX_KEY].as_str() == Some("1"));
            let own = i.edit.as_ref().map(|e| super::compose::own_list(&e.layout)).unwrap_or_else(super::compose::own_default);
            let ans = i.answers.get(&c.id).and_then(|a| a.as_ref().ok());
            let plain = c.plain();
            let side = c.side.is_some();
            let v = c.vm(&srcs, super::compose::width(win_w, i.ui_state.as_ref(), c.sizing));
            let has_fields = v.fields.is_some();
            let folded = i.ui_state.as_ref().is_some_and(|u| super::compose::fx_folded(u, "dash"));
            super::compose::Vm {
                sel_w: super::compose::sel_widths(c, &srcs, ans, measure),
                fields: if folded { v.fields.is_some().then(|| c.fields_vm(true)) } else { v.fields },
                calc: c.calc_vm(),
                examples: c.examples_vm(ex_open),
                band: if plain || side { c.band(ans.filter(|_| !side), &i.raws, &own) } else { None },
                per_pop: if plain { c.pop_vm(&own) } else { None },
                fmt: (c.pane == "fmt" && !c.is_ops()).then(|| super::fmttab::tab(&c.p, ans)),
                klay: v.steps.iter().any(|x| x.at == 3).then(|| super::kpilay::klay(&c.p, &ktight)),
                ops: super::opstab::vm(c, ans, merged),
                link: if c.is_board() { c.board_tabs(&srcs) } else { c.link_vm(ans, &srcs) },
                board: c.board_vm(ans),
                equip: if c.board_whole() {
                    super::esplit::eq_vm(&c.eq_host(), c.p["rows"]["column"] == "@equip", &c.eq, &c.eg_sets)
                } else if has_fields {
                    let eq = super::esplit::eq_vm(c.t(), can_equip(c.t()["source"].as_str().unwrap_or("")), &c.eq, &c.eg_sets);
                    // 合わせるデータは設備を選ぶだけ（並び・出し方は合わせた図に効かない）
                    super::esplit::EqVm { order: eq.order.filter(|_| !side), split: eq.split.filter(|_| !side), ..eq }
                } else {
                    Default::default()
                },
                ..v
            }
        }),
        focus_tag: focus.map(|(.., r, t)| (r, t)),
    }
}

/// 編集の見せる値（道具の 2 段目・空いたマス・引いている所の影）。
#[allow(clippy::too_many_arguments)]
fn edit_vm(
    e: &super::edit::Edit,
    cur: Option<&Value>,
    list: &Value,
    g: &grid::Rect,
    rows: u32,
    off: bool,
    slice: &Value,
    groups: &[(String, Vec<String>)],
    today: &str,
) -> EditVm {
    // 効いているスライサーの字（期間・設備）
    let per = slice["period"]["kind"].as_str().is_some_and(|k| !k.is_empty()).then(|| dash::slice_word(&slice["period"], today));
    let eqs: Vec<String> = slice["equips"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
    let eq = (!eqs.is_empty()).then(|| dash::eq_word(&eqs, groups));
    let word: Vec<String> = [per, eq].into_iter().flatten().filter(|w| !w.is_empty()).collect();
    let place = |r: &super::edit::R| grid::place(g, rows, r.x as u32, r.y as u32, r.w as u32, r.h as u32);
    let ghost = e.drag.as_ref().and_then(|d| {
        let r = d.r?;
        let t = format!("{} × {}{}", r.w, r.h, if d.ok { "" } else { "（重なるので置けません）" });
        Some((place(&r), t, d.ok))
    });
    EditVm {
        bar: super::edit::bar(e, cur, list, off, word.join("・")),
        cells: e.cells().into_iter().map(|(x, y)| (x, y, place(&super::edit::R { x, y, w: 1, h: 1 }))).collect(),
        sel: e.sel.clone(),
        ghost,
        drag: e.drag.as_ref().map(|d| d.id.clone()).unwrap_or_default(),
        hint: super::edit::hint(e),
    }
}

/// 稼働のガントの、いま描いている範囲の様子（横の範囲の札と面が使う）。答えがまだなら None。
pub fn win_state(i: &DashIn, panel: &str) -> Option<win::State> {
    let (cur, memo) = current(i);
    let p = body(i, cur)["panels"].as_array()?.iter().find(|p| s(p, "id") == panel)?;
    let d = i.answers.get(panel)?.as_ref().ok().filter(|d| s(d, "kind") == "gantt")?;
    let id = cur.map(dash::id_of).unwrap_or_default();
    Some(win::state(&win::with_view(p, &memo["gwin"][id.as_str()]), d))
}

/// 数えるときのパネルを作る係（model::slice::Ask）を、開いているダッシュボードと覚えから組んで f に渡す。
pub fn ask<R>(i: &DashIn, f: impl FnOnce(&slice::Ask) -> R) -> R {
    let (cur, memo) = current(i);
    let id = cur.map(dash::id_of).unwrap_or_default();
    let body = body(i, cur);
    let panels: &[Value] = body["panels"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let srcs: &[Value] = i.sources.as_ref().and_then(|s| s["items"].as_array()).map(Vec::as_slice).unwrap_or(&[]);
    let can_equip = |src: &str| srcs.iter().any(|x| x["key"].as_str() == Some(src) && slice::truthy(&x["equip"]));
    f(&slice::Ask {
        panels,
        slice: &memo["slice"][id.as_str()],
        picks: &memo["pick"][id.as_str()],
        quick: &memo["quick"][id.as_str()],
        win: &memo["gwin"][id.as_str()],
        color: &memo["lcolor"][id.as_str()],
        off: pop::bar_off(&pop::bar_cfg(&memo, &id, body, i.edit.is_some())),
        can_equip: &can_equip,
    })
}

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

fn u(v: &Value, k: &str, def: u32) -> u32 {
    v[k].as_u64().map(|n| n as u32).unwrap_or(def)
}

/// ロットの流れの、下の段から開いている面（パネル・種類）と、色分けできる列
type LotFace<'a> = (Option<&'a (String, super::lotflow::face::Which)>, &'a HashMap<String, Vec<String>>);

/// パネルの見せる値に共通の物（升・データ元・設備グループ・スライサーの選び・答えの「いま」・字の幅）。
struct PanelCx<'a> {
    grid: &'a grid::Rect,
    rows: u32,
    srcs: &'a [Value],
    groups: &'a [(String, Vec<String>)],
    slice: &'a Value,
    today: &'a str,
    measure: Measure<'a>,
    edit: Option<&'a super::edit::Edit>,
    /// 組む所を開いているとき: 組んでいるパネルの id と、組む所の左の空きに置く焦点の枠（focusFrame。大きさは確定後）と縮め
    focus: Option<(&'a str, grid::Rect, f32)>,
    flat: &'a std::collections::BTreeSet<String>,
    /// パネルのスライサーの、効く先を数えるパネルの並びと、選んだ値（パネルの id → 値）
    slicer: (&'a [Value], &'a Value),
    /// 開いている横の範囲の面（その札を押した形にする）と、色分けの色を決めた区分の順
    win: Option<&'a win::WinIn>,
    cats: &'a HashMap<String, Vec<String>>,
    abc: (&'a HashMap<String, String>, Option<&'a str>),
    /// ロットの流れの見え方・選んだロット・指で触れている所と、図の下に工程表を出すか
    /// 下の段から開いている面と、色分けできる列
    face: LotFace<'a>,
    lots: (&'a HashMap<String, super::lotflow::View>, &'a super::lotflow::pick::Pick, Option<&'a super::lotflow::pick::Hover>),
    drawer: bool,
}

/// スライサーが効いている印の字（パネルの題の横の札）: 「前日→今日・CR ライン・合金 A1100」。
fn slice_badge(p: &Value, hit: (bool, bool), picks: &[(String, Vec<String>)], cx: &PanelCx) -> String {
    let mut out: Vec<String> = Vec::new();
    if hit.0 {
        let own = slice::own_period(p).map(|o| dash::slice_word(o, cx.today)).filter(|w| !w.is_empty());
        out.push(format!("{}{}", own.map(|w| format!("{w}→")).unwrap_or_default(), dash::slice_word(&cx.slice["period"], cx.today)));
    }
    if hit.1 {
        let eqs: Vec<String> = cx.slice["equips"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
        out.push(dash::eq_word(&eqs, cx.groups));
    }
    for (col, vals) in picks {
        let more = if vals.len() > 2 { format!(" ほか {}", vals.len() - 2) } else { String::new() };
        out.push(format!(
            "{} {}{more}",
            if col == "@equip" { "設備" } else { col },
            vals.iter().take(2).cloned().collect::<Vec<_>>().join("・")
        ));
    }
    out.retain(|x| !x.is_empty());
    out.join("・")
}

/// パネルの見出しの段の中身（幅を見積もる物）。
struct HeadParts<'a> {
    /// パネルの幅（枠を含む）
    w: f32,
    dot: bool,
    title: &'a str,
    /// 題の期間の言葉をスライサーの期間に置き換えた
    marked: bool,
    badge: &'a str,
    own: Option<&'a win::Badge>,
    warn: Option<&'a dash::Warn>,
    /// 「絞る」の字（効いていれば「絞り込み n」）
    filt: &'a str,
    tools: &'a super::edit::Tools,
    num: Option<&'a (String, String)>,
    flat: Option<[&'static str; 2]>,
}

/// 見出しの畳み（paintPanel の folds の順）。
#[derive(Debug, PartialEq)]
struct HeadFit {
    /// 形の札の内訳を隠す（全体の稼働率・区間なし）
    own_short: (bool, bool),
    badge_icon: bool,
    /// 知らせだけの小札（ロットの流れの「キーが空」）を隠す
    no_plain: bool,
    warn_count: bool,
    /// 編集で、畳んでも題が切れる: 操作を「⋯」1 つに畳む（絞るも出さない）。組んでいるパネルは絞るだけを外す
    more: bool,
    /// それでも題が切れる: 「区間なし」の札を注意の札の 1 件に移す
    fold_end: usize,
}

/// 見出しの段の字を太字 12px の小さなボタン（.db-pbtn: 左右の余白 9・枠 1）の幅。
fn pbtn_w(t: &str, icon: bool, measure: Measure) -> f32 {
    measure(t, 12., true) + 18. + 2. + if icon { 13. + 4. } else { 0. }
}

/// 見出しの段（.db-ph: 点・題・スライサーの印・空き・注意の札・絞る・組む。間 8）で、題か注意の字が切れる間、
/// スライサーの印を絵だけに → 注意の札を絵と件数に、の順に畳む（今の画面の paintPanel と同じ順）。中身の幅は枠と左右の余白 12 を除く。
fn head_fit(h: &HeadParts, measure: Measure) -> HeadFit {
    let inner = h.w - 2. * grid::PANEL_BORDER - 24.;
    let mut fit = HeadFit {
        own_short: (false, false),
        badge_icon: !h.badge.is_empty() && inner <= dash::NARROW,
        no_plain: false,
        warn_count: false,
        more: false,
        fold_end: 0,
    };
    // 道具の幅: 見ているとき「絞る」と「組む」・編集のとき絵だけの 4 つ（.db-pbtn.is-ic: 28。数・消す？は字の分広い）・狭いと ⋯（30）
    let ic = |t: &str| if t.is_empty() { 28. } else { 12. + 13. + 4. + measure(t, 12., true) + 2. };
    let mut tools: Vec<f32> = match h.tools {
        super::edit::Tools::View => vec![pbtn_w(h.filt, true, measure), pbtn_w("組む", false, measure)],
        super::edit::Tools::Edit { armed } => vec![ic(h.filt), 28., 28., ic(if *armed { "消す？" } else { "" })],
        super::edit::Tools::More => vec![30.],
        super::edit::Tools::Composing { filt } => {
            let mut v = if *filt { vec![ic(h.filt)] } else { Vec::new() };
            v.push(pbtn_w("組んでいます", false, measure));
            v
        }
    };
    loop {
        let mut items: Vec<f32> = Vec::new();
        if h.dot {
            items.push(9.);
        }
        // 置き換えた期間の言葉（.db-tsw）は左右の余白 3・外の余白 1
        let title = (measure(h.title, 14., true) + if h.marked { 8. } else { 0. }).max(14. * 3.);
        items.push(title);
        if let Some((n, unit)) = h.num {
            // 見出しの数（.db-hnum: 数 15 太字・間 3・単位 12 太字）
            items.push(measure(n, 15., true) + if unit.is_empty() { 0. } else { 3. + measure(unit, 12., true) });
        }
        if !h.badge.is_empty() {
            // .db-sbadge: 左右の余白 7・絵 11・間 3・枠 1（絵だけは余白 5・絵 12）
            items.push(if fit.badge_icon { 5. + 12. + 5. + 2. } else { 7. + 11. + 3. + measure(h.badge, 11.5, true) + 7. + 2. });
        }
        if let Some(o) = h.own {
            let mut o = win::Badge { short: fit.own_short, ..o.clone() };
            (0..fit.fold_end).for_each(|_| drop(o.take_end()));
            o.warns.retain(|w| !(fit.no_plain && w.plain));
            items.extend(o.widths(measure));
        }
        items.push(0.);
        // 注意の札の字（.db-warnb > span）の幅と、上限で切れた分（縮む札だけ。件数の形は縮めない）
        let mut warn_text: Option<(f32, f32)> = None;
        if let Some(w) = h.warn {
            // .db-warnb: 左の余白 7・絵 14・間 5・字・右の余白 9。上限は min(26em, 60%)。件数の形は縮めない
            let more = if w.more.is_empty() { 0. } else { 5. + measure(&w.more, 12., true) };
            let natural = if w.head.is_empty() || fit.warn_count {
                7. + 14. + 5. + measure(&(w.count + fit.fold_end).to_string(), 12., true) + more + 9.
            } else {
                7. + 14. + 5. + measure(&w.head, 12., true) + more + 9.
            };
            let cap = (12_f32 * 26.).min(0.6 * inner);
            let shrinks = !(w.head.is_empty() || fit.warn_count);
            if shrinks {
                warn_text = Some((measure(&w.head, 12., true), (natural - cap).max(0.)));
            }
            items.push(natural.min(if shrinks { cap } else { f32::MAX }));
        }
        if let Some(w) = h.flat {
            // .db-flat: 2 つの札（左右の余白 9・字 12 太字）・間の線 1・外の枠 1
            items.push(w.iter().map(|t| measure(t, 12., true) + 18.).sum::<f32>() + 3.);
        }
        items.extend(tools.iter().copied());
        let total: f32 = items.iter().sum::<f32>() + 8. * (items.len() - 1) as f32;
        // 入らない分は、縮む物（題〈下限 3em〉と注意の札）が幅に比べて分け合う（flex-shrink: 1）。今の画面と同じく、
        // 字の実の幅で見て、少しでも切れるなら畳む（1px 未満でも 1 字が「…」になる。版 3.189.0。前は 1px を超えるときだけ畳み、題の終わりが切れた）
        let warn_box = warn_text.map_or(0., |(t, c)| t - c + 7. + 14. + 5. + 9.);
        let over = (total - inner).max(0.);
        let share = |base: f32| if over > 0. { over * base / (title + warn_box) } else { 0. };
        let clipped = |lost: f32| lost > 0.02;
        let title_cut = clipped(share(title).min(title - 14. * 3.)) || over > title - 14. * 3. + warn_box;
        let warn_cut = warn_text.is_some_and(|(_, c)| clipped(c + share(warn_box)));
        let cut = title_cut || warn_cut;
        if !cut {
            return fit;
        }
        // 畳む順（今の画面の folds）: 形の札の内訳 → 小札の内訳 → スライサーの札を絵に → 知らせだけの小札を隠す → 注意の札を絵と件数に
        if h.own.is_some() && !fit.own_short.0 {
            fit.own_short.0 = true;
        } else if h.own.is_some_and(|o| o.no_end.is_some() || !o.warns.is_empty()) && !fit.own_short.1 {
            fit.own_short.1 = true;
        } else if !h.badge.is_empty() && !fit.badge_icon {
            fit.badge_icon = true;
        } else if h.own.is_some_and(|o| o.warns.iter().any(|w| w.plain)) && !fit.no_plain {
            fit.no_plain = true;
        } else if h.warn.is_some_and(|w| !w.head.is_empty()) && !fit.warn_count {
            fit.warn_count = true;
        } else if title_cut && !fit.more && matches!(h.tools, super::edit::Tools::Edit { .. }) {
            // 操作を畳むと空くので、注意の札は字に戻して入るかを見る（形の札・スライサーの札は詰めたまま。切れるならまた件数に）
            fit = HeadFit { own_short: (true, true), badge_icon: true, no_plain: true, warn_count: false, more: true, fold_end: 0 };
            tools = vec![30.];
        } else if title_cut && !fit.more && matches!(h.tools, super::edit::Tools::Composing { filt: true }) {
            // 組んでいるパネルは畳む操作が無い。代わりに絞るを外す（条件は組む所にある）。注意の札は件数のまま
            fit.more = true;
            tools.remove(0);
        } else if title_cut && h.warn.is_some() && h.own.is_some_and(|o| o.ends() > fit.fold_end) {
            // 「区間なし」「終了の記録なし」「別ロット」は 1 つずつ注意の札の 1 件に移す（件数に入り、押すと全文）
            fit.fold_end += 1;
            fit.warn_count = true;
        } else {
            return fit;
        }
    }
}

fn panel_vm(p: &Value, a: &slice::Ask, ans: Option<&Result<Value, String>>, cx: &PanelCx) -> Panel {
    let (srcs, measure) = (cx.srcs, cx.measure);
    let mut rect = grid::place(cx.grid, cx.rows, u(p, "x", 0), u(p, "y", 0), u(p, "w", 1).max(1), u(p, "h", 1).max(1));
    // 組んでいる焦点の枠: 確定後の大きさで組み、見せるときに縮める（今の画面の transform: scale と同じ。版 3.194.0。前は縮めた枠で図を
    // 組み直し、字だけが元の大きさで残って、1280 で数値の札が線や棒の頭を消した）
    let mut zoom = 1.;
    if let Some((_, r, z)) = cx.focus.filter(|f| f.0 == s(p, "id")) {
        (rect, zoom) = (r, z);
    }
    let raw = p;
    let p = &super::lotflow::face::with_color(&win::with_view(p, a.win), a.color, true);
    let visual = s(p, "visual");
    let d = ans.and_then(|a| a.as_ref().ok());
    let asked = a.asked(raw);
    let meta = dash::meta_text(&asked, d, srcs, cx.groups);
    let hit = a.hit(p);
    let badge = slice_badge(p, hit, &a.picks_on(p), cx);
    let word = hit.0.then(|| dash::slice_word(&cx.slice["period"], cx.today));
    // 題が空のパネルは、組みから作った題（今の画面の titleOf: p.title || autoTitle(p)。足したばかりのパネル）
    let named = match s(p, "title") {
        "" => super::compose::auto_title(p, srcs),
        t => t.to_string(),
    };
    let (title, title_mark) = dash::slice_title(&named, word.as_deref());
    let mut warn = d.and_then(|d| dash::warn(&dash::notes(d), rect.w - 2. * grid::PANEL_BORDER));
    let quick = super::dfilter::chips(&a.quick[s(p, "id")]);
    let mut tools = super::edit::tools(cx.edit, s(p, "id"), rect.w);
    let mut filt = match (&tools, quick.len()) {
        (super::edit::Tools::View, 0) => "絞る".to_string(),
        (super::edit::Tools::View, n) => format!("絞り込み {n}"),
        // 狭いパネルの「⋯」は絞るも畳む（字は出さない）
        (super::edit::Tools::More | super::edit::Tools::Composing { filt: false }, _) | (_, 0) => String::new(),
        (_, n) => n.to_string(),
    };
    let mut sub = if matches!(visual, "kpi" | "board") { String::new() } else { meta.clone() };
    // 枠（見せ方）が変える余白（色の帯・上の線）の分だけ中身を広げる／縮める
    let look = super::look::look(p);
    let (dw, dh) = super::look::body_delta(&look.frame, cx.edit.is_some());
    let flat = d.filter(|d| super::menu::stackable(p, d)).map(|_| cx.flat.contains(s(p, "id")));
    // 添え書きの段があるか（合計で見ている間の知らせも、この段の右に置く）
    let subbed = |sub: &str| !sub.is_empty() || flat == Some(true);
    let body_w = grid::body(&rect, subbed(&sub)).0;
    // 稼働のガントは、添え書きの行の右に横の範囲の札（行は札の高さになる）
    let win = d.filter(|d| visual == "gantt" && s(d, "kind") == "gantt").map(|d| {
        let open = cx.win.filter(|w| w.panel == s(p, "id")).map(|w| w.fix);
        win::bar(&win::state(p, d), open, &sub, body_w - win::LEFT, measure)
    });
    let win = win.map(|(bar, word)| {
        sub = word;
        bar
    });
    let row = if win.is_some() { win::ROW_H - if sub.is_empty() { 0. } else { grid::SUB_H } } else { 0. };
    let own = d.and_then(|d| win::badge(p, d));
    let (body_w, body_h) = (body_w + dw, (grid::body_raw(&rect, subbed(&sub)).1 - row).max(0.).round() + dh);
    let quick_h = quick_rows_h(&quick, body_w, measure);
    let calm = d.filter(|_| flat == Some(true)).map(super::series::flat);
    let flat_note = match (flat == Some(true), visual) {
        (false, _) => "",
        (_, "capacity") => "全体で表示中（一時的）",
        _ => "合計で表示中（一時的）",
    };
    let flat = flat.filter(|_| cx.edit.is_none()).map(|on| (on, flat_words(visual)));
    // 色分けのあるガントは、前に決めた区分の色を渡す
    let mut colored = Value::Null;
    if let Some(c) = cx.cats.get(&super::gantt::cats_key(p)).filter(|_| visual == "gantt") {
        colored = p.clone();
        colored["_cats"] = c.iter().cloned().collect();
    }
    // ABC 分析は、見ている設備を渡す
    if visual == "abc" {
        colored = p.clone();
        colored["_open"] = (cx.abc.1 == Some(s(p, "id"))).into();
        if let Some(e) = cx.abc.0.get(s(p, "id")) {
            colored["_eq"] = e.as_str().into();
        }
    }
    if visual == "lotgantt" {
        colored = p.clone();
        if let Some(v) = cx.lots.0.get(s(p, "id")) {
            v.put(&mut colored);
        }
        if let Some((_, which)) = cx.face.0.filter(|f| f.0 == s(p, "id")) {
            let cols = cx.face.1.get(&super::dfilter::fields_ask(raw).to_string());
            super::lotflow::face::put(&mut colored, *which, cols.map(Vec::as_slice));
        }
        cx.lots.1.put(&mut colored, cx.drawer, cx.lots.2.filter(|h| h.panel == s(p, "id")).map(|h| h.at));
    }
    let shown = if colored.is_null() { p } else { &colored };
    // 中身を高さ h で描く（図と下の知らせ〈.db-pf〉）
    let draw = |h: f32| -> (Body, String) {
        match (ans, d) {
            (Some(Err(e)), _) => (Body::Error(e.clone()), String::new()),
            (Some(_), Some(d)) if visual == "slicer" => {
                let (panels, picks) = cx.slicer;
                let to = super::spanel::reach(raw, panels, srcs);
                (Body::Slicer(super::spanel::spanel(d, &picks[s(p, "id")], &to, body_w.floor(), h.floor())), String::new())
            }
            (Some(_), Some(d)) => fig(shown, calm.as_ref().unwrap_or(d), (body_w, h), &meta, srcs, measure),
            _ => (Body::Wait, String::new()),
        }
    };
    let (mut body, mut foot) = draw((body_h - quick_h).max(0.));
    // 下の知らせの段（.db-pf）の分だけ中身が低くなる: 今の画面と同じく、新しい高さ（clientHeight。整数）でもう一度描く。
    // 描き直した知らせが空なら、前の知らせのまま（今の画面の dashboard.js の again）
    if !foot.is_empty() && ans.is_some_and(|a| a.is_ok()) {
        let raw_h = grid::body_raw(&rect, subbed(&sub)).1 - row + dh;
        let (b2, f2) = draw((raw_h - quick_h - grid::FOOT_H).max(0.).round());
        body = b2;
        if !f2.is_empty() {
            foot = f2;
        }
    }
    // 「高さが足りず…」の 1 行も入らない低いパネルでは、添え書きの行で言う（中身が空に見えた。添え書きはホバーで読める）
    if let Body::Table(t) = &mut body {
        if t.empty == super::ptable::TOO_LOW && body_h - quick_h < LOW_LINE && !sub.is_empty() {
            sub = std::mem::take(&mut t.empty).to_string();
        }
    }
    // 数字のパネルの中身が字の下限（12px）より低い（1280 の段 10 の 1 段のパネル: 中身 4px）と、数が枠の下で切れて読めなかった
    // （今の画面も同じ）。GPUI は数を見出しの題の右に置く（作った後の採点の切れ。GPUI_PLAN の段 G2c-1）
    let head_num = match &body {
        Body::Kpi(k) if body_h - quick_h < KPI_MIN => Some((k.text.clone(), k.unit.clone())),
        _ => None,
    };
    let fit = head_fit(
        &HeadParts {
            w: rect.w,
            dot: visual != "board",
            title: &title,
            marked: title_mark.is_some(),
            badge: &badge,
            own: own.as_ref(),
            warn: warn.as_ref(),
            filt: &filt,
            tools: &tools,
            num: head_num.as_ref(),
            flat: flat.map(|f| f.1),
        },
        measure,
    );
    if fit.warn_count {
        if let Some(w) = warn.as_mut() {
            w.head.clear();
        }
    }
    let mut own = own.map(|o| win::Badge { short: fit.own_short, ..o });
    if let Some(o) = own.as_mut().filter(|_| fit.no_plain) {
        o.warns.retain(|w| !w.plain);
    }
    for _ in 0..fit.fold_end {
        if let Some((w, tip)) = warn.as_mut().zip(own.as_mut().and_then(win::Badge::take_end)) {
            w.count += 1;
            w.all.push(tip);
        }
    }
    if fit.more {
        filt.clear();
        tools = match tools {
            super::edit::Tools::Composing { .. } => super::edit::Tools::Composing { filt: false },
            _ => super::edit::Tools::More,
        };
    }
    Panel {
        id: s(p, "id").to_string(),
        rect,
        zoom,
        title,
        title_mark,
        badge,
        badge_icon: fit.badge_icon,
        own,
        win,
        dot: (visual != "board").then(|| dash::source_color(s(p, "source"))),
        sub,
        warn,
        emph: dash::is_emph(p),
        look,
        body_w,
        body_h,
        body,
        foot,
        quick,
        quick_h,
        filt,
        tools,
        head_num,
        flat,
        flat_note: flat_note.into(),
        at: [u(p, "x", 0) as i64, u(p, "y", 0) as i64, u(p, "w", 1) as i64, u(p, "h", 1) as i64],
    }
}

/// 「積み上げ｜合計」の 2 つの字（設備の実力は「並べる｜全体」）。
fn flat_words(visual: &str) -> [&'static str; 2] {
    if visual == "capacity" {
        ["並べる", "全体"]
    } else {
        ["積み上げ", "合計"]
    }
}

/// 絞り込みの札の段の高さ（.db-pq: 左の余白 17・札は高さ 22・間 4 と 6・2 段〈46〉まで・下の余白 4。札は .db-qchip: 左の余白 9・字 12 太字・
/// × 20・右の余白 2・枠 1・幅 260 まで）。札が無ければ 0。
fn quick_rows_h(chips: &[(String, String)], w: f32, measure: Measure) -> f32 {
    if chips.is_empty() {
        return 0.;
    }
    let room = (w - 17.).max(1.);
    let (mut rows, mut x) = (1, 0.);
    for (_, t) in chips {
        let cw = (9. + measure(t, 12., true) + 2. + 20. + 2. + 2.).min(260.);
        if x > 0. && x + 6. + cw > room {
            rows += 1;
            x = cw;
        } else {
            x += if x > 0. { 6. } else { 0. } + cw;
        }
    }
    (rows as f32 * 22. + (rows - 1) as f32 * 4.).min(46.) + 4.
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn head_before_and_after_loading() {
        let h = head(&HeadIn::default());
        assert_eq!((h.route.as_str(), h.role_name.as_str(), h.tabs.len(), h.master), ("確認中", "確認中", 0, true));
        let i = HeadIn {
            build: Some(json!({"version": "3.156.0"})),
            config: Some(json!({"app": {"name": "LotScope", "subtitle": "副題"}, "lotdsp_direct": true})),
            sources: Some(
                json!({"items": [{"key": "work", "name": "実績", "screen": "work", "group": "", "api": "/api/worklog", "listed": true}]}),
            ),
            me: Some(json!({"hiddenTabs": [], "role": "開発者", "canOpenMaster": false})),
            ui_state: Some(json!({"keys": {}})),
            install: None,
        };
        let h = head(&i);
        assert_eq!((h.version.as_str(), h.subtitle.as_str(), h.route.as_str()), ("3.156.0", "副題", "LotDsp（直接）"));
        assert_eq!((h.role, h.master), (tabs::Role::Dev, false));
        assert_eq!(
            h.tabs.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(),
            ["ダッシュボード", "品質", "転写・ピッチ計算", "実績", "マスタ"]
        );
    }

    #[test]
    fn app_dot_when_a_shortcut_is_missing() {
        // 今の画面の app.js（shortcutPlaces・paintAppDot）と同じ: 斜線と大文字小文字をそろえ、場所の中にあるかで見る
        let desk = "C:\\Users\\u\\Desktop";
        let start = "C:\\Users\\u\\Start Menu\\Programs\\";
        let with = |links: Value, declined: bool, installed: bool| {
            let install = json!({"installed": installed, "shortcut": {"places": [desk, start], "links": links, "declined": declined}});
            head(&HeadIn { install: Some(install), ..Default::default() }).app_dot
        };
        assert!(with(json!(["c:/users/u/start menu/programs/LotScope.lnk"]), false, true), "デスクトップが欠けている");
        assert!(!with(json!(["C:/Users/u/Desktop/LotScope.lnk", "c:\\users\\u\\start menu\\programs\\x.lnk"]), false, true));
        assert!(
            with(json!(["C:\\Users\\u\\DesktopX\\a.lnk", "C:\\Users\\u\\Start Menu\\Programs\\a.lnk"]), false, true),
            "名の前だけ同じ場所は別"
        );
        assert!(!with(json!([]), true, true), "今後たずねない人には出さない");
        assert!(!with(json!([]), false, false), "アプリが入っていなければ出さない");
        assert!(!head(&HeadIn::default()).app_dot, "窓の外（答えが無い）は出さない");
    }

    #[test]
    fn dash_panels_follow_answers() {
        let list = json!({"standardId": "b:s", "items": [{"id": "b:s", "name": "標準", "scope": "default", "builtin": true, "body": {"rows": 8, "panels": [
            {"id": "k", "x": 0, "y": 0, "w": 4, "h": 1, "visual": "kpi", "source": "src:wip", "title": "仕掛", "fmt": {"kmeta": "row"}},
            {"id": "t", "x": 0, "y": 1, "w": 5, "h": 3, "visual": "time", "source": "work", "title": "日"},
            {"id": "x", "x": 5, "y": 1, "w": 7, "h": 3, "visual": "donut", "source": "work", "title": "円"}]}}]});
        let mut answers = HashMap::new();
        answers.insert(
            "k".to_string(),
            Ok(json!({"cells": [{"r": [], "c": [], "v": [5]}], "measures": [{"agg": "lots"}], "now": "2026-10-03 10:00:00"})),
        );
        answers.insert("x".to_string(), Err("読めません".to_string()));
        let i = DashIn { list: Some(list), answers, at: Some((9, 5)), ..Default::default() };
        let d = dash(&i, 1728., 1152., 52., &estimate);
        assert_eq!((d.picker.name.as_str(), d.when.as_str(), d.id.as_str()), ("標準", "09:05 の数", "b:s"));
        assert!(d.slicer.is_some() && d.areas.grid.y == 136.);
        assert!(matches!(&d.panels[0].body, Body::Kpi(k) if k.text == "5" && k.unit == "ロット"));
        assert_eq!(d.panels[1].body, Body::Wait);
        assert_eq!(d.panels[2].body, Body::Error("読めません".into()));
        assert_eq!(d.panels[1].sub, "work・全設備", "データ元の名前が無ければ鍵のまま（metaOf と同じ）");
        assert_eq!(d.panels[0].sub, "", "数字は添え書きを数の横に出す");
    }

    /// 数字のパネルの中身が字の下限より低い（1280 の段 10 の 1 段）なら、数を見出しに置く（中身の下で切れて読めなかった）
    #[test]
    fn tiny_kpi_moves_number_to_head() {
        let list = |rows: u32| {
            json!({"standardId": "b:s", "items": [{"id": "b:s", "name": "標準", "scope": "default", "builtin": true, "body": {"rows": rows, "panels": [
            {"id": "k", "x": 0, "y": 0, "w": 4, "h": 1, "visual": "kpi", "source": "src:wip", "title": "仕掛", "fmt": {"kmeta": "row"}}]}}]})
        };
        let ans = || {
            let mut a = HashMap::new();
            a.insert(
                "k".to_string(),
                Ok(json!({"cells": [{"r": [], "c": [], "v": [1200]}], "measures": [{"agg": "lots"}], "now": "2026-10-03 10:00:00"})),
            );
            a
        };
        let at = |rows: u32, w: f32, h: f32| {
            let i = DashIn { list: Some(list(rows)), answers: ans(), at: Some((9, 5)), ..Default::default() };
            dash(&i, w, h, 52., &estimate).panels[0].head_num.clone()
        };
        assert_eq!(at(10, 1280., 720.), Some(("1,200".to_string(), "ロット".to_string())));
        assert_eq!(at(8, 1728., 1152.), None, "中身に入るなら中身に描く");
    }

    /// 見出しの畳み: 入れば畳まない → 切れるならスライサーの印を絵だけ → まだ切れるなら注意の札を件数に（今の画面の順）。
    #[test]
    fn head_folds_in_order() {
        let w = dash::Warn { head: "読めない設備".into(), more: String::new(), count: 1, all: vec![] };
        let h = |pw: f32, title: &'static str| HeadParts {
            w: pw,
            dot: true,
            title,
            marked: true,
            own: None,
            badge: "前日→9月",
            warn: Some(&w),
            filt: "絞る",
            tools: &crate::model::edit::Tools::View,
            num: None,
            flat: None,
        };
        let fit = |pw, t| head_fit(&h(pw, t), &estimate);
        assert_eq!(
            fit(700., "9月の実績本数"),
            HeadFit { own_short: (false, false), badge_icon: false, no_plain: false, warn_count: false, more: false, fold_end: 0 }
        );
        assert_eq!(
            fit(470., "9月の実績本数"),
            HeadFit { own_short: (false, false), badge_icon: true, no_plain: false, warn_count: false, more: false, fold_end: 0 }
        );
        assert_eq!(
            fit(411., "9月の実績本数"),
            HeadFit { own_short: (false, false), badge_icon: true, no_plain: false, warn_count: true, more: false, fold_end: 0 }
        );
        // 狭いパネル（中身 360 以下）は、はじめから印を絵だけに
        let narrow = HeadParts {
            w: 380.,
            dot: true,
            title: "仕掛",
            marked: false,
            own: None,
            badge: "CR ライン",
            warn: None,
            filt: "絞る",
            tools: &crate::model::edit::Tools::View,
            num: None,
            flat: None,
        };
        assert!(head_fit(&narrow, &estimate).badge_icon);
    }

    /// 字が入る間は畳まず、少しでも切れるなら畳む（今の画面の cut）。1px 未満のはみ出しでも 1 字が「…」になり、組んでいる見出しの題が切れた割れ。
    #[test]
    fn head_folds_only_when_text_is_cut() {
        let w = dash::Warn { head: "読めない設備".into(), more: String::new(), count: 1, all: vec![] };
        let tools = crate::model::edit::Tools::Edit { armed: false };
        let h = |pw: f32| HeadParts {
            w: pw,
            dot: true,
            title: "前日の実績本数",
            marked: false,
            own: None,
            badge: "",
            warn: Some(&w),
            filt: "",
            tools: &tools,
            num: None,
            flat: None,
        };
        let need =
            9. + estimate("前日の実績本数", 14., true) + (7. + 14. + 5. + estimate("読めない設備", 12., true) + 9.) + 4. * 28. + 8. * 7.;
        let fits = need + 2. * grid::PANEL_BORDER + 24.;
        let none = HeadFit { own_short: (false, false), badge_icon: false, no_plain: false, warn_count: false, more: false, fold_end: 0 };
        assert_eq!(head_fit(&h(fits), &estimate), none);
        assert!(head_fit(&h(fits - 0.5), &estimate).warn_count, "0.5px のはみ出しでも 1 字が「…」になる");
    }

    /// 編集で、札を全部詰めても題が切れるなら、操作を「⋯」1 つに畳む（注意の札は字に戻す）。組んでいるパネルは絞るだけを外し、件数のまま。
    #[test]
    fn tools_fold_into_one_when_the_title_is_still_cut() {
        use crate::model::edit::Tools;
        let w = dash::Warn { head: "読めない設備".into(), more: String::new(), count: 1, all: vec![] };
        let own = win::Badge {
            short: (false, false),
            ..win::badge(
                &json!({"visual": "gantt"}),
                &json!({"kind": "gantt", "total": {"rate": 0.24, "busyMin": 600, "shiftMin": 2400, "noEnd": 1}, "equips": [{"name": "ANF", "noEnd": 1, "why": {}}]}),
            )
            .unwrap()
        };
        let fit = |pw: f32, tools: &Tools| {
            let h = HeadParts {
                w: pw,
                dot: true,
                title: "直近 14 日の実績本数",
                marked: false,
                own: Some(&own),
                badge: "",
                warn: Some(&w),
                filt: "",
                tools,
                num: None,
                flat: None,
            };
            head_fit(&h, &estimate)
        };
        let edit = Tools::Edit { armed: false };
        assert_eq!(
            fit(1200., &edit),
            HeadFit { own_short: (false, false), badge_icon: false, no_plain: false, warn_count: false, more: false, fold_end: 0 }
        );
        let more = |warn_count| HeadFit { own_short: (true, true), badge_icon: true, no_plain: true, warn_count, more: true, fold_end: 0 };
        assert!((480..700).any(|w| fit(w as f32, &edit) == more(false)), "操作を畳んで空けば、注意の札は字のまま");
        assert!((480..700).any(|w| fit(w as f32, &edit) == more(true)), "それでも切れるなら件数に（「読め…」と切れた字は読めない）");
        let c = fit(480., &Tools::Composing { filt: true });
        assert!(c.warn_count, "字に戻すと、絵だけに潰れて何の注意か件数も分からない");
        assert!(c.more, "絞るを外す（「組んでいます」の札がパネルの端で切れた）");
        assert!(!fit(480., &Tools::Composing { filt: false }).more, "外す物が無い");
        // さらに狭ければ、「区間なし」の札は注意の札の 1 件に移して題に譲る
        assert_eq!((fit(600., &edit).fold_end, fit(480., &edit).fold_end), (0, 1));
        assert_eq!(fit(480., &Tools::Composing { filt: true }).fold_end, 1);
    }
}

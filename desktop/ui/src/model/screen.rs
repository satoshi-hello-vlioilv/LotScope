//! 画面 1 枚の見せる値（見出し帯・ダッシュボードの道具の段・絞りの段・パネル）を、問い合わせの答えと窓の大きさからまとめる。
//! 画面（view）と、撮影の道具の見せる値の書き出し（examples/vm_dump.rs）が同じ関数を通る（Web の DOM の字と突き合わせる物と、
//! 描く物が同じになる）。

use super::{board, boards, dash, grid, menu, panel, pop, slice, tabs};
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
    /// 開いている明細の窓の状態（一時の表示。覚えない）
    pub drill: Option<super::drill::State>,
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
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Panel {
    pub id: String,
    pub rect: grid::Rect,
    pub title: String,
    /// 題の中で、スライサーの期間に置き換えた所（バイトの範囲。淡い藍の地で見せる）
    pub title_mark: Option<std::ops::Range<usize>>,
    /// スライサーが効いている印の字（題の横の札。効いていなければ空）
    pub badge: String,
    /// 印を絵だけに畳む（題が切れる・狭いパネル。中身は札の説明に）
    pub badge_icon: bool,
    /// 題の左の点の色（合わせた表は無い）
    pub dot: Option<u32>,
    /// 題の下の添え書き（数字・合わせた表は出さない）
    pub sub: String,
    pub warn: Option<dash::Warn>,
    pub emph: bool,
    /// 中身の大きさ（W・H）
    pub body_w: f32,
    pub body_h: f32,
    pub body: Body,
    /// 下の知らせ
    pub foot: String,
    /// この PC の絞り込みの札（鍵・字。見出しの下に出し、× で 1 つずつ外す）と、札の段の高さ（.db-pq: 2 段まで・下の余白 4）
    pub quick: Vec<(String, String)>,
    pub quick_h: f32,
    /// 見出しの「絞る」の字（効いていれば「絞り込み n」）
    pub filt: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum Body {
    Wait,
    Error(String),
    Kpi(panel::Kpi),
    Bars(panel::Bars, panel::BarLayout),
    Trend(panel::Trend),
    /// 表・詰め方・列に分けた表ごとの列の幅
    Board(board::Board, board::Fit, Vec<board::Widths>),
    /// 設備ごとに並べる（esplit の facets。今は数字の形だけ）
    Facets(panel::Facets),
    /// 段 G1 でまだ移していない形（形の名前）
    Later(String),
}

/// 合わせた表の上の段の高さ（.db-boardhead の min-height 22）と、表との間 4。
const BOARD_HEAD: f32 = 22. + 4.;

/// 開いているダッシュボード（覚え tpa.dash.v1 の id → 既定 → 一覧の最後）と、その覚え。
pub fn current(i: &DashIn) -> (Option<&Value>, Value) {
    let memo = i.ui_state.as_ref().map(|u| tabs::memo(u, "tpa.dash.v1")).unwrap_or(Value::Null);
    let remembered = memo["id"].as_str().map(str::to_string).or_else(|| memo["id"].as_i64().map(|n| n.to_string())).unwrap_or_default();
    (i.list.as_ref().and_then(|l| dash::current(l, &remembered)), memo)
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
    let body = cur.map(|c| &c["body"]).unwrap_or(&null);
    let panels_in: &[Value] = body["panels"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let rows = body["rows"].as_u64().unwrap_or(8).clamp(1, 1200) as u32;
    let today = today(i);
    let slice = &memo["slice"][id.as_str()];
    let cfg = pop::bar_cfg(&memo, &id, body, false);
    let off = pop::bar_off(&cfg);
    let loaded = i.list.is_some();
    let srcs: Vec<Value> = i.sources.as_ref().and_then(|s| s["items"].as_array().cloned()).unwrap_or_default();
    let tree = i.tree.as_ref().unwrap_or(&null);
    let groups = dash::equip_groups(tree, s(slice, "set"));
    let hit = ask(i, |a| a.hit_count());
    // ダッシュボードが 1 つも無い（組み込みも外した）ときも、空の組み（8 段・パネル 0 枚）で帯を出す（今の画面の open の空の枝）
    let slicer = (loaded && !off).then(|| dash::slicer(slice, tree, &today, (hit, panels_in.len()), &pop::bar_parts(&cfg)));
    let sets = i.sets.as_ref().unwrap_or(&null);
    let set = boards::set_id(&memo, sets);
    let pop = i.pop.map(|k| match k {
        pop::Kind::Board => pop::Pop::Board(boards::board_pop(list, sets, set.as_deref(), cur, &i.confirm)),
        pop::Kind::Pick => pop::pick(slice, tree).map(pop::Pop::Pick).unwrap_or(pop::Pop::PickWait),
        pop::Kind::Date => pop::Pop::Date(pop::cal_pop(&i.cal, &slice["period"], &today)),
        pop::Kind::SetSave => pop::Pop::SetSave(boards::set_save(list, sets, set.as_deref(), cur, &i.save)),
        pop::Kind::Filter => match (&i.filter, i.filter.as_ref().and_then(|f| panels_in.iter().find(|p| s(p, "id") == f.panel))) {
            (Some(f), Some(p)) => pop::Pop::Filter(Box::new(super::dfilter::pop(f, p))),
            _ => pop::Pop::PickWait,
        },
        pop::Kind::Cfg => pop::Pop::Cfg(pop::cfg_pop(&cfg, false, panels_in.iter().filter(|p| s(p, "visual") == "slicer").count())),
    });
    let areas = grid::areas(win_w, win_h, header_h, slicer.is_some());
    let cx = PanelCx { grid: &areas.grid, rows, srcs: &srcs, groups: &groups, slice, today: &today, measure };
    let panels = ask(i, |a| panels_in.iter().map(|p| panel_vm(p, a, i.answers.get(s(p, "id")), &cx)).collect());
    Dash {
        picker: dash::picker(list, cur),
        set_bar: boards::set_bar(list, sets, set.as_deref(), cur),
        menu: i.menu.clone(),
        when: i.at.map(|(h, m)| dash::when(h, m)).unwrap_or_default(),
        slicer,
        pop,
        areas,
        panels,
        id,
        loaded,
        slicer_off: loaded && off,
        none: (loaded && cur.is_none()).then(|| {
            let next = if list["hidden"].as_array().is_some_and(|h| !h.is_empty()) {
                "「外した組み込み」を戻してください"
            } else {
                "ほかのダッシュボードを開いてください"
            };
            ("ダッシュボードがありません".to_string(), format!("左上の ▾ から「＋ 空から作る」か、{next}"))
        }),
        drill: i.drill.as_ref().map(super::drill::view),
        drill_rows: i.drill.as_ref().map(|d| super::drill::first_rows(&d.rv, 20)).unwrap_or_default(),
    }
}

/// 数えるときのパネルを作る係（model::slice::Ask）を、開いているダッシュボードと覚えから組んで f に渡す。
pub fn ask<R>(i: &DashIn, f: impl FnOnce(&slice::Ask) -> R) -> R {
    let null = Value::Null;
    let (cur, memo) = current(i);
    let id = cur.map(dash::id_of).unwrap_or_default();
    let body = cur.map(|c| &c["body"]).unwrap_or(&null);
    let panels: &[Value] = body["panels"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let srcs: &[Value] = i.sources.as_ref().and_then(|s| s["items"].as_array()).map(Vec::as_slice).unwrap_or(&[]);
    let can_equip = |src: &str| srcs.iter().any(|x| x["key"].as_str() == Some(src) && slice::truthy(&x["equip"]));
    f(&slice::Ask {
        panels,
        slice: &memo["slice"][id.as_str()],
        picks: &memo["pick"][id.as_str()],
        quick: &memo["quick"][id.as_str()],
        off: pop::bar_off(&pop::bar_cfg(&memo, &id, body, false)),
        can_equip: &can_equip,
    })
}

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

fn u(v: &Value, k: &str, def: u32) -> u32 {
    v[k].as_u64().map(|n| n as u32).unwrap_or(def)
}

/// パネルの見せる値に共通の物（升・データ元・設備グループ・スライサーの選び・答えの「いま」・字の幅）。
struct PanelCx<'a> {
    grid: &'a grid::Rect,
    rows: u32,
    srcs: &'a [Value],
    groups: &'a [(String, Vec<String>)],
    slice: &'a Value,
    today: &'a str,
    measure: Measure<'a>,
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
    warn: Option<&'a dash::Warn>,
    /// 「絞る」の字（効いていれば「絞り込み n」）
    filt: &'a str,
}

/// 見出しの畳み（paintPanel の folds の順）。
#[derive(Debug, PartialEq)]
struct HeadFit {
    badge_icon: bool,
    warn_count: bool,
}

/// 見出しの段の字を太字 12px の小さなボタン（.db-pbtn: 左右の余白 9・枠 1）の幅。
fn pbtn_w(t: &str, icon: bool, measure: Measure) -> f32 {
    measure(t, 12., true) + 18. + 2. + if icon { 13. + 4. } else { 0. }
}

/// 見出しの段（.db-ph: 点・題・スライサーの印・空き・注意の札・絞る・組む。間 8）で、題か注意の字が切れる間、
/// スライサーの印を絵だけに → 注意の札を絵と件数に、の順に畳む（今の画面の paintPanel と同じ順）。中身の幅は枠と左右の余白 12 を除く。
fn head_fit(h: &HeadParts, measure: Measure) -> HeadFit {
    let inner = h.w - 2. * grid::PANEL_BORDER - 24.;
    let mut fit = HeadFit { badge_icon: !h.badge.is_empty() && inner <= dash::NARROW, warn_count: false };
    let tools = [pbtn_w(h.filt, true, measure), pbtn_w("組む", false, measure)];
    loop {
        let mut items: Vec<f32> = Vec::new();
        if h.dot {
            items.push(9.);
        }
        // 置き換えた期間の言葉（.db-tsw）は左右の余白 3・外の余白 1
        items.push((measure(h.title, 14., true) + if h.marked { 8. } else { 0. }).max(14. * 3.));
        if !h.badge.is_empty() {
            // .db-sbadge: 左右の余白 7・絵 11・間 3・枠 1（絵だけは余白 5・絵 12）
            items.push(if fit.badge_icon { 5. + 12. + 5. + 2. } else { 7. + 11. + 3. + measure(h.badge, 11.5, true) + 7. + 2. });
        }
        items.push(0.);
        let mut warn_cut = false;
        if let Some(w) = h.warn {
            // .db-warnb: 左の余白 7・絵 14・間 5・字・右の余白 9。上限は min(26em, 60%)。件数の形は縮めない
            let more = if w.more.is_empty() { 0. } else { 5. + measure(&w.more, 12., true) };
            let natural = if w.head.is_empty() || fit.warn_count {
                7. + 14. + 5. + measure(&w.count.to_string(), 12., true) + more + 9.
            } else {
                7. + 14. + 5. + measure(&w.head, 12., true) + more + 9.
            };
            let cap = (12_f32 * 26.).min(0.6 * inner);
            warn_cut = !(w.head.is_empty() || fit.warn_count) && natural > cap;
            items.push(natural.min(if fit.warn_count { f32::MAX } else { cap }));
        }
        items.extend(tools);
        let total: f32 = items.iter().sum::<f32>() + 8. * (items.len() - 1) as f32;
        let cut = total > inner + 0.5 || warn_cut;
        if !cut {
            return fit;
        }
        if !h.badge.is_empty() && !fit.badge_icon {
            fit.badge_icon = true;
        } else if h.warn.is_some_and(|w| !w.head.is_empty()) && !fit.warn_count {
            fit.warn_count = true;
        } else {
            return fit;
        }
    }
}

fn panel_vm(p: &Value, a: &slice::Ask, ans: Option<&Result<Value, String>>, cx: &PanelCx) -> Panel {
    let (srcs, measure) = (cx.srcs, cx.measure);
    let rect = grid::place(cx.grid, cx.rows, u(p, "x", 0), u(p, "y", 0), u(p, "w", 1).max(1), u(p, "h", 1).max(1));
    let visual = s(p, "visual");
    let d = ans.and_then(|a| a.as_ref().ok());
    let asked = a.asked(p);
    let meta = dash::meta_text(&asked, d, srcs, cx.groups);
    let hit = a.hit(p);
    let badge = slice_badge(p, hit, &a.picks_on(p), cx);
    let word = hit.0.then(|| dash::slice_word(&cx.slice["period"], cx.today));
    let (title, title_mark) = dash::slice_title(s(p, "title"), word.as_deref());
    let mut warn = d.and_then(|d| dash::warn(&dash::notes(d), rect.w - 2. * grid::PANEL_BORDER));
    let quick = super::dfilter::chips(&a.quick[s(p, "id")]);
    let filt = if quick.is_empty() { "絞る".to_string() } else { format!("絞り込み {}", quick.len()) };
    let fit = head_fit(
        &HeadParts {
            w: rect.w,
            dot: visual != "board",
            title: &title,
            marked: title_mark.is_some(),
            badge: &badge,
            warn: warn.as_ref(),
            filt: &filt,
        },
        measure,
    );
    if fit.warn_count {
        if let Some(w) = warn.as_mut() {
            w.head.clear();
        }
    }
    let sub = if matches!(visual, "kpi" | "board") { String::new() } else { meta.clone() };
    let (body_w, body_h) = grid::body(&rect, !sub.is_empty());
    let quick_h = quick_rows_h(&quick, body_w, measure);
    let body_h = (body_h - quick_h).max(0.);
    let mut foot = String::new();
    let body = match (ans, d) {
        (None, _) => Body::Wait,
        (Some(Err(e)), _) => Body::Error(e.clone()),
        (_, Some(d)) if d["facets"].is_array() => {
            // 設備ごとに並べる（今の画面の facets）。数字の形だけ移した（グラフ・表は縦軸をそろえる形と一緒に後の段で）
            if visual != "kpi" {
                Body::Later("設備ごとに並べる".into())
            } else {
                let f = panel::facets(p, d, body_w, body_h);
                foot = f.more.clone();
                Body::Facets(f)
            }
        }
        (_, Some(d)) => match visual {
            "kpi" => Body::Kpi(panel::kpi(p, d, meta, body_w, body_h)),
            "bar" => {
                let b = panel::bars(p, d, body_h);
                let longest = b.rows.iter().map(|r| measure(&r.name, 11., false)).fold(0., f32::max);
                let l = panel::bar_layout(body_w, body_h, b.rows.len(), longest);
                foot = b.note.clone();
                Body::Bars(b, l)
            }
            "time" => Body::Trend(panel::trend(p, d, body_w, body_h)),
            "board" => {
                let b = board::board(p, d);
                let tall = b.heads.iter().any(|h| !h.cols.is_empty());
                let f = board::fit(body_w, body_h - BOARD_HEAD, b.rows.len(), tall, tall);
                if f.hidden > 0 {
                    foot = format!("ほか {} {}（パネルを大きくすると出ます）", f.hidden, if b.row_name == "設備" { "設備" } else { "行" });
                }
                let ws = board::table_widths(&b, &f, body_w, measure);
                Body::Board(b, f, ws)
            }
            v => Body::Later(v.to_string()),
        },
        _ => Body::Wait,
    };
    Panel {
        id: s(p, "id").to_string(),
        rect,
        title,
        title_mark,
        badge,
        badge_icon: fit.badge_icon,
        dot: (visual != "board").then(|| dash::source_color(s(p, "source"))),
        sub,
        warn,
        emph: dash::is_emph(p),
        body_w,
        body_h,
        body,
        foot,
        quick,
        quick_h,
        filt,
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

    /// 見出しの畳み: 入れば畳まない → 切れるならスライサーの印を絵だけ → まだ切れるなら注意の札を件数に（今の画面の順）。
    #[test]
    fn head_folds_in_order() {
        let w = dash::Warn { head: "読めない設備".into(), more: String::new(), count: 1, all: vec![] };
        let h = |pw: f32, title: &'static str| HeadParts {
            w: pw,
            dot: true,
            title,
            marked: true,
            badge: "前日→9月",
            warn: Some(&w),
            filt: "絞る",
        };
        let fit = |pw, t| head_fit(&h(pw, t), &estimate);
        assert_eq!(fit(700., "9月の実績本数"), HeadFit { badge_icon: false, warn_count: false });
        assert_eq!(fit(470., "9月の実績本数"), HeadFit { badge_icon: true, warn_count: false });
        assert_eq!(fit(411., "9月の実績本数"), HeadFit { badge_icon: true, warn_count: true });
        // 狭いパネル（中身 360 以下）は、はじめから印を絵だけに
        let narrow = HeadParts { w: 380., dot: true, title: "仕掛", marked: false, badge: "CR ライン", warn: None, filt: "絞る" };
        assert!(head_fit(&narrow, &estimate).badge_icon);
    }
}

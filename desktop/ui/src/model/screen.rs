//! 画面 1 枚の見せる値（見出し帯・ダッシュボードの道具の段・絞りの段・パネル）を、問い合わせの答えと窓の大きさからまとめる。
//! 画面（view）と、撮影の道具の見せる値の書き出し（examples/vm_dump.rs）が同じ関数を通る（Web の DOM の字と突き合わせる物と、
//! 描く物が同じになる）。

use super::{board, dash, grid, panel, tabs};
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
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Dash {
    pub picker: dash::Picker,
    pub when: String,
    pub slicer: Option<dash::Slicer>,
    pub areas: grid::Areas,
    pub panels: Vec<Panel>,
    /// 開いているダッシュボードの id（覚えに書く）
    pub id: String,
    pub loaded: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Panel {
    pub id: String,
    pub rect: grid::Rect,
    pub title: String,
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

pub fn dash(i: &DashIn, win_w: f32, win_h: f32, header_h: f32, measure: Measure) -> Dash {
    let null = Value::Null;
    let list = i.list.as_ref().unwrap_or(&null);
    let (cur, memo) = current(i);
    let id = cur.map(dash::id_of).unwrap_or_default();
    let body = cur.map(|c| &c["body"]).unwrap_or(&null);
    let panels_in: &[Value] = body["panels"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let rows = body["rows"].as_u64().unwrap_or(8).clamp(1, 1200) as u32;
    let today = i
        .answers
        .values()
        .find_map(|a| a.as_ref().ok().and_then(|d| d["now"].as_str().map(|t| t.get(0..10).unwrap_or("").to_string())))
        .unwrap_or_default();
    let slice = &memo["slice"][id.as_str()];
    let bar_mine = &memo["bar"][id.as_str()];
    let off = bar_mine["off"].as_bool().or_else(|| body["slicer"]["off"].as_bool()).unwrap_or(false);
    let loaded = i.list.is_some();
    let slicer =
        (loaded && !off && cur.is_some()).then(|| dash::slicer(slice, i.tree.as_ref().unwrap_or(&null), &today, (0, panels_in.len())));
    let areas = grid::areas(win_w, win_h, header_h, slicer.is_some());
    let srcs: Vec<Value> = i.sources.as_ref().and_then(|s| s["items"].as_array().cloned()).unwrap_or_default();
    let panels = panels_in.iter().map(|p| panel_vm(p, i.answers.get(s(p, "id")), &areas.grid, rows, &srcs, measure)).collect();
    Dash {
        picker: dash::picker(list, cur),
        when: i.at.map(|(h, m)| dash::when(h, m)).unwrap_or_default(),
        slicer,
        areas,
        panels,
        id,
        loaded,
    }
}

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

fn u(v: &Value, k: &str, def: u32) -> u32 {
    v[k].as_u64().map(|n| n as u32).unwrap_or(def)
}

fn panel_vm(p: &Value, ans: Option<&Result<Value, String>>, g: &grid::Rect, rows: u32, srcs: &[Value], measure: Measure) -> Panel {
    let rect = grid::place(g, rows, u(p, "x", 0), u(p, "y", 0), u(p, "w", 1).max(1), u(p, "h", 1).max(1));
    let visual = s(p, "visual");
    let d = ans.and_then(|a| a.as_ref().ok());
    let meta = dash::meta_text(p, d, srcs);
    let sub = if matches!(visual, "kpi" | "board") { String::new() } else { meta.clone() };
    let (body_w, body_h) = grid::body(&rect, !sub.is_empty());
    let warn = d.and_then(|d| dash::warn(&dash::notes(d), rect.w - 2. * grid::PANEL_BORDER));
    let mut foot = String::new();
    let body = match (ans, d) {
        (None, _) => Body::Wait,
        (Some(Err(e)), _) => Body::Error(e.clone()),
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
        title: s(p, "title").to_string(),
        dot: (visual != "board").then(|| dash::source_color(s(p, "source"))),
        sub,
        warn,
        emph: dash::is_emph(p),
        body_w,
        body_h,
        body,
        foot,
    }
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
}

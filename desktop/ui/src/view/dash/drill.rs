//! 明細の分析の動き（今の画面の dashboard-drill.js の open・load・loadRows・onClick・onChange・Esc と、dashboard.js の drillFrom）。
//! 状態と見せる値は model::drill が決める。ここは押した物を状態の変え方へつなぎ、問い合わせ（POST /api/dashboard/drill）を送って答えを返すだけ。
//! 明細は一時の表示（覚えない・保存しない）。覚えるのは「数を押すと明細を見られる」の知らせを出したかだけ（tpa.drill.hint.v1）。

use super::{Dashboard, OpenList};
use crate::api::api;
use crate::model::drill::{self as md, Esc, Load, State};
use crate::save;
use crate::view::dnd::Host as _;
use crate::view::listdrill::Drill;
use crate::view::panel::Dr;
use gpui::{Context, SharedString, Window};
use serde_json::{json, Value};

/// 明細の窓の中で押した物（今の画面の data-dd-*）。
#[derive(Clone, Debug, PartialEq)]
pub enum DdAct {
    Close,
    /// 列を探す欄の字を消す
    FqClear,
    /// パンくずの段へ戻る
    Crumb(usize),
    /// 列で分ける（＋・勧めの札・列のダブルクリック）・段を外す・数え方を行の数に戻す
    Add(String),
    Rm(usize),
    Vx,
    /// 節を開く・閉じる（節の鍵の JSON）・この中で分析・節を選ぶ・すべて開く／閉じる・選んだ節を外す
    Tog(String),
    Go(Vec<Value>),
    Node(Vec<Value>),
    OpenAll,
    CloseAll,
    Unsel,
    /// 行の並べ替え・端の札（-1 左・1 右）
    Sort(String),
    Side(i32),
    /// 一覧で開く・Excel に出力・コピー
    List,
    Xlsx,
    Copy,
    /// 選ぶ欄を開く・閉じる（欄の名前）と、選びを押す（欄の名前・値）
    Sel(String),
    Pick(String, String),
}

impl Dashboard {
    /// 数の印から明細を開く（drillFrom）。同じ数がもう開いていれば何もしない（ダブルクリックの 2 回目）。
    pub(super) fn open_drill(&mut self, panel: &str, dr: &Dr, window: &mut Window, cx: &mut Context<Self>) {
        if self.input.drill.as_ref().is_some_and(|s| s.spec.panel_id == panel && s.spec.dr == dr.key) {
            return;
        }
        let Some(p) = self.panels().into_iter().find(|p| p["id"].as_str() == Some(panel)) else { return };
        let asked = self.asked(&p);
        let title = p["title"].as_str().filter(|t| !t.is_empty()).map(str::to_string).unwrap_or_else(|| self.title_of(panel));
        let srcs: Vec<Value> = self.input.sources.as_ref().and_then(|s| s["items"].as_array().cloned()).unwrap_or_default();
        let none = Value::Null;
        let ms = self.input.answers.get(panel).and_then(|a| a.as_ref().ok()).map_or(&none, |a| &a["measures"]);
        let Some(sp) = md::spec(&p, &asked, &dr.key, &dr.text, &title, &srcs, ms) else { return };
        self.close_pop(cx);
        self.input.menu = None;
        self.dd_pick = None;
        self.dd_click1 = None;
        self.dd_area.set(0.);
        // 窓を開く前の知らせ（「棒を押すと…」）は、窓の頭に持ち込まない
        self.msg = None;
        self.input.drill = Some(State::new(sp));
        let fq = self.fields.fq.clone();
        Self::set_field(&fq, "", window, cx);
        window.focus(&self.dd_focus, cx);
        self.hint_seen(cx);
        self.dd_load(Load::Main, cx);
    }

    /// ダブルクリックか（2 回目の押下で、1 回目も同じ物〈id〉を押していた）。1 回目の押下は覚えるだけ。
    /// 数のダブルクリックの 1 回目で窓が開くと 2 回目は窓の中の物に届くので、押した回数だけでは決めない（今の画面の dblclick も 2 回とも同じ物）。
    pub fn dd_dbl(&mut self, id: &SharedString, e: &gpui::ClickEvent) -> bool {
        if e.click_count() < 2 {
            self.dd_click1 = Some(id.clone());
            return false;
        }
        self.dd_click1.as_ref() == Some(id)
    }

    /// 見せている題（組んだ題が空のパネル）。
    fn title_of(&self, panel: &str) -> String {
        let vm = crate::model::screen::dash(&self.input, 1728., 1152., crate::theme::HEADER_H, &crate::model::screen::estimate);
        vm.panels.iter().find(|p| p.id == panel).map(|p| p.title.clone()).unwrap_or_default()
    }

    /// 初めての知らせを出した印（今の画面の DashDrill.markHint。明細を開いても付ける）。
    pub(super) fn hint_seen(&mut self, cx: &mut Context<Self>) {
        let ui = self.input.ui_state.get_or_insert_with(|| json!({"keys": {}, "rev": 0}));
        if ui["keys"][md::HINT_KEY].is_null() {
            crate::memo::set(cx, ui, md::HINT_KEY, &json!(1));
        }
    }

    /// 初めて数を押せるパネルを見たときに 1 回だけ知らせる（ほかの知らせを出している間は後に回す）。
    pub(super) fn hint_later(&mut self, cx: &mut Context<Self>) {
        let seen = self.input.ui_state.as_ref().is_none_or(|u| !u["keys"][md::HINT_KEY].is_null());
        if seen || self.hint_queued || self.panels().is_empty() {
            return;
        }
        self.hint_queued = true;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(std::time::Duration::from_millis(600)).await;
            let _ = this.update(cx, |me, cx| me.hint_now(cx));
        })
        .detach();
    }

    /// 後に回した知らせを出す（知らせが空いていれば）。
    pub(super) fn hint_now(&mut self, cx: &mut Context<Self>) {
        if !self.hint_queued || self.msg.is_some() {
            return;
        }
        self.hint_queued = false;
        let seen = self.input.ui_state.as_ref().is_none_or(|u| !u["keys"][md::HINT_KEY].is_null());
        if !seen && self.input.drill.is_none() {
            self.say(md::HINT, cx);
            self.hint_seen(cx);
        }
    }

    pub(super) fn close_drill(&mut self, cx: &mut Context<Self>) {
        self.input.drill = None;
        self.dd_pick = None;
        self.dd_drag = false;
        cx.notify();
    }

    /// 読む（いまの段・明細の行）。答えが来たら状態に返し、続けて読む物があれば読む。
    pub(super) fn dd_load(&mut self, l: Load, cx: &mut Context<Self>) {
        let Some(st) = self.input.drill.as_mut() else { return };
        match l {
            Load::None => {}
            Load::Main => {
                let (my, body) = st.begin_main();
                let task = api(cx).send(cx, "POST", "/api/dashboard/drill", String::new(), body);
                cx.spawn(async move |this, cx| {
                    let r = task.await;
                    let _ = this.update(cx, |me, cx| {
                        let Some(st) = me.input.drill.as_mut() else { return };
                        let next = st.got_main(my, r);
                        me.dd_load(next, cx);
                        cx.notify();
                    });
                })
                .detach();
            }
            Load::Rows(offset) => {
                let (my, body) = st.begin_rows(offset);
                let task = api(cx).send(cx, "POST", "/api/dashboard/drill", String::new(), body);
                cx.spawn(async move |this, cx| {
                    let r = task.await;
                    let _ = this.update(cx, |me, cx| {
                        if let Some(st) = me.input.drill.as_mut() {
                            st.got_rows(my, offset, r);
                        }
                        cx.notify();
                    });
                })
                .detach();
            }
        }
        cx.notify();
    }

    /// Esc（開いている選ぶ欄 → 選んだ節を外す → 1 つ前の段へ → 閉じる）。
    pub(super) fn dd_esc(&mut self, cx: &mut Context<Self>) {
        if self.dd_pick.take().is_some() {
            cx.notify();
            return;
        }
        let Some(st) = self.input.drill.as_mut() else { return };
        let l = match st.esc() {
            Esc::Unselect => {
                let sel = st.sel.clone().unwrap_or_default();
                st.select(&sel)
            }
            Esc::Back => {
                let i = st.hist.len() - 1;
                st.crumb_go(i)
            }
            Esc::Close => {
                self.close_drill(cx);
                return;
            }
        };
        self.dd_load(l, cx);
    }

    /// 窓の中で押した物。
    pub fn dd_act(&mut self, a: DdAct, window: &mut Window, cx: &mut Context<Self>) {
        if self.dnd_ate() {
            return;
        }
        self.dnd.key = None;
        if !matches!(a, DdAct::Sel(_)) {
            self.dd_pick = None;
        }
        if a == DdAct::Close {
            self.close_drill(cx);
            return;
        }
        if a == DdAct::FqClear {
            let fq = self.fields.fq.clone();
            Self::set_field(&fq, "", window, cx);
            self.dd_fq(cx);
            return;
        }
        let geo = self.dd_geo.borrow().clone();
        let Some(st) = self.input.drill.as_mut() else { return };
        let l = match a {
            DdAct::Close | DdAct::FqClear => Load::None,
            DdAct::Crumb(i) => st.crumb_go(i),
            DdAct::Add(c) => match st.add_level(&c) {
                Ok(l) => l,
                Err(msg) => {
                    self.say(&msg, cx);
                    return;
                }
            },
            DdAct::Rm(i) => st.remove_level(i),
            DdAct::Vx => st.reset_val(),
            DdAct::Tog(id) => {
                st.toggle(&id);
                Load::None
            }
            DdAct::Go(keys) => st.drill_into(&keys),
            DdAct::Node(keys) => st.select(&keys),
            DdAct::OpenAll => {
                st.open_all();
                Load::None
            }
            DdAct::CloseAll => {
                st.open.clear();
                Load::None
            }
            DdAct::Unsel => {
                let sel = st.sel.clone().unwrap_or_default();
                st.select(&sel)
            }
            DdAct::Sort(c) => st.sort(&c),
            DdAct::Side(dir) => {
                st.rv.sx = md::side_go(&geo.widths, geo.lead, st.rv.sx.min(geo.max_x), geo.w, dir);
                Load::None
            }
            DdAct::Sel(name) => {
                self.dd_pick = if self.dd_pick.as_deref() == Some(name.as_str()) { None } else { Some(name) };
                Load::None
            }
            DdAct::Pick(name, v) => match name.as_str() {
                "dd-agg" => st.set_agg(&v),
                "dd-vcol" => st.set_vcol(&v),
                _ => match name.strip_prefix("dd-part=").and_then(|i| i.parse().ok()) {
                    Some(i) => st.set_part(i, &v),
                    None => Load::None,
                },
            },
            DdAct::List => {
                self.dd_list(cx);
                return;
            }
            DdAct::Copy => {
                self.dd_copy(cx);
                return;
            }
            DdAct::Xlsx => {
                self.dd_excel(cx);
                return;
            }
        };
        let _ = window;
        self.dd_load(l, cx);
    }

    /// 元の行だけを、その元の一覧で開く（1 つの表から来た明細だけ。実績の一覧は、まだ新しい画面に無い）。
    fn dd_list(&mut self, cx: &mut Context<Self>) {
        let Some(st) = self.input.drill.as_ref() else { return };
        let ans = st.rv.ans.clone().unwrap_or_default();
        let from = ans["source"].as_str().unwrap_or("lot");
        let drill = match ans["parts"].as_array().map(Vec::as_slice) {
            Some([p]) if from == "lot" || from.starts_with("src:") => {
                let total = crate::jsnum::num(ans["total"].as_f64().unwrap_or(0.));
                Drill::new(from, p, st.spec.title.clone(), st.scope_name(), total)
            }
            _ => None,
        };
        let Some(d) = drill else {
            return self.say("この明細は一覧で開けません", cx);
        };
        self.input.drill = None;
        cx.emit(OpenList(d));
        cx.notify();
    }

    /// 明細の窓が開いているか。
    pub fn drilling(&self) -> bool {
        self.input.drill.is_some()
    }

    /// 開いている選ぶ欄か。
    pub fn dd_pick_is(&self, name: &str) -> bool {
        self.dd_pick.as_deref() == Some(name)
    }

    /// 打つ欄「列を探す」が変わった。
    pub(super) fn dd_fq(&mut self, cx: &mut Context<Self>) {
        let q = self.fields.fq.read(cx).value().to_string();
        if let Some(st) = self.input.drill.as_mut() {
            st.fq = q;
        }
        cx.notify();
    }

    /// 縦・横に送る（ホイール）。続きの行が要れば読む（今の画面の draw: 見える下の端が読んだ行の 5 行手前に来たら）。
    pub fn dd_scroll(&mut self, dx: f32, dy: f32, cx: &mut Context<Self>) {
        let (n, max_x) = {
            let g = self.dd_geo.borrow();
            (g.n, g.max_x)
        };
        let Some(st) = self.input.drill.as_mut() else { return };
        let max_y = md::max_sy(st.rv.rows.len(), n, max_x > 0.);
        st.rv.sy = (st.rv.sy + dy).clamp(0., max_y);
        st.rv.sx = (st.rv.sx + dx).clamp(0., max_x.max(0.));
        let end = (st.rv.sy / md::ROW_H).floor() as usize + n;
        let more = st.need_more(end);
        cx.notify();
        if let Some(off) = more {
            self.dd_load(Load::Rows(off), cx);
        }
    }

    /// 横の送り棒を押した・引いている（x は窓の座標。つまみの真ん中をそこへ。今の画面の barDrag）。start: 押した（引き始め）。
    pub fn dd_drag_at(&mut self, x: f32, start: bool, cx: &mut Context<Self>) {
        if start {
            self.dd_drag = true;
        }
        if !self.dd_drag {
            return;
        }
        let g = self.dd_geo.borrow().clone();
        if let Some(st) = self.input.drill.as_mut() {
            let frac = (x - g.bar_x - g.thumb / 2.) / (g.bar_w - g.thumb).max(1.);
            st.rv.sx = (frac.clamp(0., 1.) * g.max_x).round();
            cx.notify();
        }
    }

    /// 送り棒を放した。
    pub fn dd_drag_end(&mut self) {
        self.dd_drag = false;
    }

    /// この明細の全部の行を、タブ区切りでクリップボードへ（今の画面の exportRows("copy")）。
    fn dd_copy(&mut self, cx: &mut Context<Self>) {
        let Some(st) = self.input.drill.clone().filter(md::State::has_rows) else { return };
        let (api, total) = (api(cx), st.total());
        cx.spawn(async move |this, cx| {
            let rows = all_rows(&st, total.min(MOST), &api, cx, |_, _| true).await;
            let _ = this.update(cx, |me, cx| {
                let Ok(rows) = rows else {
                    return me.say("行を読めなかったため、コピーしませんでした。もう一度押してください", cx);
                };
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(st.tsv(&rows)));
                let n = crate::jsnum::num(rows.len() as f64);
                me.say(&format!("明細 {n} 行をコピーしました（Excel に貼り付けられます）"), cx);
            });
        })
        .detach();
    }

    /// この明細の全部の行と、どの数の明細かを、Excel に出す（今の画面の exportRows）。
    fn dd_excel(&mut self, cx: &mut Context<Self>) {
        let Some(st) = self.input.drill.clone().filter(md::State::has_rows) else { return };
        let Some(turn) = save::begin(cx, "明細を Excel に出力しています") else { return };
        let (api, hold, total, now) = (api(cx), api(cx).hold(), st.total(), chrono::Local::now());
        cx.spawn(async move |_, cx| {
            let _hold = hold;
            let step = |n: usize, cx: &mut gpui::AsyncApp| {
                let (a, b) = (crate::jsnum::num(n as f64), crate::jsnum::num(total as f64));
                cx.update(|cx| save::step(cx, turn, format!("行を読んでいます {a} / {b} 行"), n as f32 / total.max(1) as f32))
            };
            let rows = match all_rows(&st, total.min(MOST), &api, cx, step).await {
                Ok(r) => r,
                // やめた（知らせは閉じてある）なら、fail は何も出さない
                Err(e) => return cx.update(|cx| save::fail(cx, turn, format!("明細の行を読めませんでした: {e}"))),
            };
            let app = cx.update(|cx| api.get(cx, "/api/config", String::new())).await.unwrap_or_default();
            let name = st.file_name(app["app"]["name"].as_str().unwrap_or("LotScope"), &now.format("%Y%m%d_%H%M").to_string());
            let when = now.format("%Y/%-m/%-d %-H:%M:%S").to_string();
            save::excel(cx, turn, name, move || st.sheets(rows, when)).await;
        })
        .detach();
    }
}

/// 書き出す行の上限
const MOST: usize = 50_000;

/// 明細の行を total 行まで読む（読んである分の続きから、5000 行ずつ）。step が偽を返したらやめる。
async fn all_rows(
    st: &md::State,
    total: usize,
    api: &crate::api::Api,
    cx: &mut gpui::AsyncApp,
    step: impl Fn(usize, &mut gpui::AsyncApp) -> bool,
) -> Result<Vec<Value>, String> {
    let mut rows = st.rv.rows.clone();
    while rows.len() < total {
        if !step(rows.len(), cx) {
            return Err(String::new());
        }
        let body = st.rows_body(rows.len(), 5000);
        let task = cx.update(|cx| api.send(cx, "POST", "/api/dashboard/drill", String::new(), body));
        match task.await?["rows"].take() {
            Value::Array(got) if !got.is_empty() => rows.extend(got),
            _ => return Err("続きの行がありません（元データが替わったかもしれません）".into()),
        }
    }
    Ok(rows)
}

//! 変換表の直す頁: 左の一覧の札と書き出し・取り込み、右の入力・判定の表・条件の欄・試す・当てる列の選び。
//! 決まりは `model::convedit`。見た目の工夫（今の画面との違い）:
//! - 「試す」は判定の表の見出しの下の段に置き、入力ごとの列にそろえる。当たった行は色で分かる
//! - 「どれにも当たらないとき」は判定の表の最後の段に置く（上から順に見て、最後に行き着く所）
//! - 送るのは右の面の 1 つだけ（表の中では送らない）。見出しと「試す」は、送っても上に残る

use super::*;
use crate::model::conv as cn;
use crate::model::menu::{Item, Menu, Row as MRow};
use crate::theme::zoom;
use crate::widgets::{checkbox_in, drop_right, pop_box, text_w};
use gpui_component::input::Textarea;
use gpui_component::Sizable as _;

/// 1 つ目の入力が、送る面の何番目の子か（上の題・当て方・入力の見出しの後）。判定の表の見出しは、入力の次。
const HEAD: usize = 3;
/// 番号の列の幅。
const NO: f32 = 30.;
/// セルの左右の余白。
const PAD: f32 = 4.;
/// 条件の札の字の外側（セルの余白 6・枠 2・面の余白 4・札の余白 10 と、字の幅の端数 1）。
const CHIP: f32 = 23.;
/// 出す値の字の外側（セルの余白 6・枠 2・面と欄の余白 10・欄が右に空ける所 10）。
const OUT: f32 = 28.;
/// 表の最小の幅（条件の欄と、どれにも当たらないときの欄が入る）。
const LEAST: f32 = 620.;
/// 出す値の 1 行の高さ。
const OUT_LINE: f32 = 20.;

/// 変換表だけの物。
#[derive(Default)]
pub(super) struct Extra {
    /// 履歴の並び（同梱から直したかの印も。読めなければ空）
    hist: Value,
    /// データ元ごとの列（まだ読んでいなければ None）
    cols: Option<Vec<Value>>,
    tries: Vec<String>,
    /// 取り込む前に見せている表
    incoming: Option<Vec<Value>>,
    /// 出す値の欄（行の並び）
    pub(super) outs: Vec<Entity<TextareaState>>,
    /// 当てる列を探す字・手で足す名
    find: String,
    own: String,
}

impl Extra {
    pub(super) fn close(&mut self) {
        self.incoming = None;
        self.fresh();
    }

    /// 別の表に替わった。
    pub(super) fn fresh(&mut self) {
        self.outs.clear();
        self.tries.clear();
        self.shut();
    }

    fn shut(&mut self) {
        self.find.clear();
        self.own.clear();
    }

    /// この頁だけの欄なら、打った字を覚える。
    pub(super) fn set(&mut self, key: &str, v: &str) -> bool {
        match split(key) {
            ("try", i, _) => {
                if self.tries.len() <= i {
                    self.tries.resize(i + 1, String::new());
                }
                self.tries[i] = v.trim().into();
            }
            ("cols", ..) => self.find = v.into(),
            ("own", ..) => self.own = v.into(),
            _ => return false,
        }
        true
    }

    pub(super) fn val(&self, key: &str) -> Option<String> {
        match split(key) {
            ("try", i, _) => Some(self.tries.get(i).cloned().unwrap_or_default()),
            ("cols", ..) => Some(self.find.clone()),
            ("own", ..) => Some(self.own.clone()),
            _ => None,
        }
    }

    /// 書けない人にも要る欄（試す・列を探す）。
    pub(super) fn want(&self, d: &ce::Draft, pick: Option<&str>) -> Vec<(String, &'static str)> {
        let one = |(i, x): (usize, &ce::Input)| (format!("try.{i}"), if x.num { "数" } else { "値" });
        let mut v: Vec<_> = d.inputs.iter().enumerate().map(one).collect();
        if pick.is_some_and(|p| p.ends_with(".cols")) {
            v.extend([("cols".to_string(), "列の名前・値で探す"), ("own".to_string(), "データに無い名前を足す（計算列など）")]);
        }
        v
    }

    fn srcs(&self) -> &[Value] {
        self.cols.as_deref().unwrap_or(&[])
    }
}

/// 書ける人に要る欄。
pub(super) fn want(d: &ce::Draft) -> Vec<(String, &'static str)> {
    let mut v = vec![("name".to_string(), "例: 地取区分")];
    if !d.replace {
        v.push(("col".into(), "{列} は元の列の名前"));
    }
    if d.other.typed().is_some() {
        v.push(("other".into(), ""));
    }
    v.extend((0..d.inputs.len()).map(|i| (format!("in.{i}.name"), "入力の名前")));
    let tests = d.cell.and_then(|(r, k)| d.rows.get(r)?.when.get(k)).map_or(&[][..], Vec::as_slice);
    for (i, t) in tests.iter().enumerate() {
        match t.op.as_str() {
            "empty" | "filled" => {}
            "range" => v.extend([(format!("t.{i}.min"), "下の端"), (format!("t.{i}.max"), "上の端")]),
            _ => v.push((format!("t.{i}.v"), "値（いくつかは ・ か , で区切る）")),
        }
    }
    v
}

/// 行の操作。
#[derive(Clone)]
enum Act {
    Move(usize, bool),
    Drop(usize),
}

/// 判定の表を描くのに要る物（列の幅・行の操作をまとめるか・試した答え）。
struct Grid {
    ws: Vec<f32>,
    tight: bool,
    trial: Option<(String, Option<usize>)>,
}

impl Master {
    /// 変換表を書く前の形を履歴に残す人（開発者・メンテナンス者）か。
    pub(super) fn conv_kept(&self) -> bool {
        self.tab == Tab::Conv && !self.down() && self.pair.cv.hist["canBackup"] == true
    }

    /// 一覧と一緒に読む物（履歴の印・データの列）。
    pub(super) fn conv_load(&mut self, cx: &mut Cx) {
        for path in ["/api/masters/conversions/history", "/api/data/columns"] {
            let task = api(cx).get(cx, path, String::new());
            cx.spawn(async move |this, cx| {
                // 読めなければ印を出さないだけ（直すことはできる）
                let got = task.await.unwrap_or_default();
                let _ = this.update(cx, |me, cx| {
                    if path.ends_with("columns") {
                        me.pair.cv.cols = got["sources"].as_array().cloned().or(me.pair.cv.cols.take());
                    } else {
                        me.pair.cv.hist = got;
                    }
                    cx.notify();
                });
            })
            .detach();
        }
    }

    pub(super) fn conv_saved(&self, got: &Value) -> String {
        let Some((Draft::Conv(d), _)) = &self.pair.now else { return String::new() };
        let others = got["items"].as_array().map_or(0, |x| x.len().saturating_sub(1));
        d.saved(others, self.conv_kept(), got["shared"] == true)
    }

    /// 下書きを直して、並びの変わった欄（stale）を作り直す。
    fn conv_edit(&mut self, stale: &[&str], f: impl FnOnce(&mut ce::Draft), cx: &mut Cx) {
        if let Some(d) = self.pair.conv() {
            f(d);
        }
        for s in stale {
            self.pair.stale(s);
        }
        self.pair.pick = None;
        cx.notify();
    }

    fn conv_cell(&mut self, r: usize, k: usize, cx: &mut Cx) {
        self.conv_edit(&["t."], |d| d.tap(r, k), cx);
        let n = self.pair.conv().filter(|d| d.cell.is_some()).map(|d| d.inputs.len());
        if let Some(n) = n {
            self.pair.jump = Some("t.0.v".into());
            self.pair.roll.scroll_to_item(HEAD + n + r + 2);
        }
    }

    fn conv_act(&mut self, a: Act, _: &mut Window, cx: &mut Cx) {
        self.conv_edit(
            &["t.", "out."],
            |d| match a {
                Act::Move(i, down) => d.move_row(i, down),
                Act::Drop(i) => d.drop_row(i),
            },
            cx,
        );
    }

    /// 開いている当てる列の選びの入力。
    pub(super) fn conv_open(&self) -> Option<usize> {
        match split(self.pair.pick.as_deref()?) {
            ("in", i, "cols") => Some(i),
            _ => None,
        }
    }

    fn conv_cols(&mut self, f: impl FnOnce(&mut Vec<String>), cx: &mut Cx) {
        let i = self.conv_open();
        if let Some(x) = i.and_then(|i| self.pair.conv()?.inputs.get_mut(i)) {
            f(&mut x.columns);
        }
        cx.notify();
    }

    /// データに無い名を足す。
    pub(super) fn conv_own(&mut self, cx: &mut Cx) {
        let name = std::mem::take(&mut self.pair.cv.own).trim().to_string();
        self.pair.ins.remove("own");
        self.conv_cols(
            |cs| {
                if !cs.contains(&name) {
                    ce::flip(cs, &name);
                }
            },
            cx,
        );
    }

    /// 選ぶ面を開く・閉じる（同じ押下で閉じた面は開き直さない）。
    fn conv_pick(&mut self, key: &str, cx: &mut Cx) {
        let shut = self.pair.shut.take();
        self.pair.pick = (shut.as_deref() != Some(key) && self.pair.pick.as_deref() != Some(key)).then(|| key.to_string());
        self.pair.cv.shut();
        self.pair.ins.retain(|k, _| k != "cols" && k != "own");
        if let Some(i) = self.conv_open() {
            self.pair.jump = Some("cols".into());
            let roll = &self.pair.roll;
            if let Some(b) = roll.bounds_for_item(HEAD + i) {
                roll.set_offset(gpui::point(gpui::px(0.), roll.bounds().top() - b.top()));
            }
        }
        cx.notify();
    }

    // ---- 書き出す・取り込む ----

    /// 変換表を 1 つのファイルに書き出す（one: 出している表だけ。保存する前の中身）。
    fn conv_export(&mut self, one: bool, cx: &mut Cx) {
        let mine = match &self.pair.now {
            Some((Draft::Conv(d), _)) if one => Some((d.name.clone(), d.body())),
            _ => None,
        };
        let (app, all) = (api(cx).get(cx, "/api/config", String::new()), api(cx).get(cx, "/api/masters/conversions/export", String::new()));
        cx.spawn(async move |this, cx| {
            let app = app.await.unwrap_or_default();
            let app = app["app"]["name"].as_str().unwrap_or("LotScope").to_string();
            let base = format!("{app}_変換表_{}", chrono::Local::now().format("%Y-%m-%d"));
            let (items, name, words) = match mine {
                Some((name, body)) => {
                    let n = body["rows"].as_array().map_or(0, Vec::len);
                    let words = format!("✓ 「{name}」だけを書き出しました（1 表・{n} 行）");
                    (vec![body], format!("{base}_{}.json", crate::save::safe(&name)), Ok(words))
                }
                None => match all.await {
                    Ok(d) => {
                        let items = d["items"].as_array().cloned().unwrap_or_default();
                        let words = format!("✓ {} 表を書き出しました", items.len());
                        (items, format!("{base}.json"), Ok(words))
                    }
                    Err(e) => (Vec::new(), String::new(), Err(format!("✕ 書き出せませんでした: {e}"))),
                },
            };
            let _ = this.update(cx, |me, cx| {
                match words {
                    Ok(t) => {
                        crate::save::settings(cx, ce::KIND, &items, &name);
                        me.pair.say(Mood::Ok, t);
                    }
                    Err(e) => me.pair.say(Mood::Bad, e),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// ファイルを選び、取り込む前の違いを見せる。
    fn conv_import(&mut self, cx: &mut Cx) {
        cx.spawn(async move |this, cx| {
            let Some(got) = crate::save::pick(cx, Some(ce::KIND), "変換表").await else { return };
            let _ = this.update(cx, |me, cx| {
                me.pair.said = None;
                match got {
                    Ok(items) => me.pair.cv.incoming = Some(items),
                    Err(e) => me.pair.say(Mood::Bad, format!("✕ {e}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn conv_take(&mut self, std: bool, cx: &mut Cx) {
        let Some(items) = self.pair.cv.incoming.clone().filter(|_| !self.saving) else { return };
        let to = ("POST", format!("{}/import", path(Tab::Conv)), String::new(), json!({"items": items, "asDefault": std}));
        let then = move |me: &mut Self, got: Value, cx: &mut Cx| {
            if me.pair_bad(&got, cx) {
                return;
            }
            me.pair.cv.incoming = None;
            let (rep, add) = (got["replaced"].as_i64().unwrap_or(0), got["added"].as_i64().unwrap_or(0));
            let std = if std { "。標準にもしました" } else { "" };
            me.pair_done(format!("✓ 取り込みました（置き換え {rep}・足す {add}）{std}。取り込む前の形は履歴に残しました"), cx);
        };
        self.push(to, "取り込み", then, cx);
    }

    /// 取り込む前の確かめ: どの表を置き換え・足し、行がどう変わるか。
    pub(super) fn conv_incoming(&self, d: &Value, cx: &mut Cx) -> Option<Div> {
        let got = self.pair.cv.incoming.as_ref().filter(|_| self.tab == Tab::Conv)?;
        let now = cn::arr(&d["items"]);
        let lines = ce::incoming(now, got);
        let rep = lines.iter().filter(|x| x.0).count();
        let list = lines.into_iter().map(|(swap, name, words)| {
            let (t, bg, ink) = if swap { ("置き換え", pal::AMBER_SOFT, pal::AMBER_INK) } else { ("足す", pal::OK_BG, pal::OK) };
            let tag = div().flex().flex_none().w(u(68.)).child(tag(t, bg, ink));
            let name = div().flex_none().font_weight(FontWeight::BOLD).child(format!("「{name}」"));
            div().flex().items_center().gap(u(6.)).child(tag).child(name).child(line(words))
        });
        let list = div().id("cv-come").flex().flex_col().gap(u(3.)).max_h(u(150.)).overflow_y_scroll().children(list);
        let note = format!("ほかの {} 表は変えません。取り込む前の今の {} 表は、自動で履歴に残します。", now.len() - rep, now.len());
        let go = |t: &'static str, id: &'static str| ghost_btn(t).h(u(30.)).id(id).cursor_pointer();
        let yes = primary_btn("取り込む").id("cvTake").cursor_pointer().on_click(cx.listener(|me, _, _, cx| me.conv_take(false, cx)));
        let std = go("取り込んで標準にもする", "cvTakeStd").on_click(cx.listener(|me, _, _, cx| me.conv_take(true, cx)));
        let std = tip(std, "取り込んだ表を、「標準に戻す」で戻る中身にもします");
        let no = go("やめる", "cvTakeNo").on_click(cx.listener(|me, _, _, cx| {
            me.pair.cv.incoming = None;
            cx.notify();
        }));
        let acts = Row::new(div().flex().gap(u(8.))).child(yes, Some("cvTake".into()));
        let acts = acts.child(std, Some("cvTakeStd".into())).child(no, Some("cvTakeNo".into())).done();
        let b = div().flex().flex_none().flex_col().gap(u(6.)).px(u(12.)).py(u(10.)).rounded(u(9.)).border_1();
        let b = b.border_color(hex(pal::H_INPUT)).bg(hex(pal::INPUT_SOFT)).text_size(u(13.));
        Some(b.child(bold(format!("{} 表を取り込みます", got.len()))).child(list).child(small(&note)).child(acts))
    }

    // ---- 左 ----

    /// 一覧の上: 標準・最後のバックアップと、書き出す・取り込む。
    pub(super) fn conv_io(&self, d: &Value, cx: &mut Cx) -> Option<Div> {
        if self.tab != Tab::Conv {
            return None;
        }
        let row = |k: &'static str, v: String| {
            let v = div().font_weight(FontWeight::BOLD).text_color(hex(pal::INK)).child(v);
            div().flex().gap(u(4.)).child(k).child(v)
        };
        let std = if d["customDefaults"] == true { "自分で決めた表" } else { "同梱のプリセット" };
        let b = div().flex().flex_col().flex_none().gap(u(3.)).mb(u(10.)).pb(u(10.)).border_b_1().border_color(hex(pal::LINE));
        let b = b.text_size(u(fs::SM)).text_color(hex(pal::MUTED)).child(row("標準:", std.into()));
        let b = b.children(self.conv_kept().then(|| row("最後のバックアップ:", ce::last_backup(&self.pair.cv.hist))));
        let go = |t: &'static str, id: &'static str| ghost_btn(t).flex_1().justify_center().h(u(28.)).px(u(4.)).id(id).cursor_pointer();
        let out = go("↓ 書き出す", "cvExport").on_click(cx.listener(|me, _, _, cx| me.conv_export(false, cx)));
        let out = tip(out, "今の変換表をすべて、1 つのファイル（JSON）に書き出します");
        let mut r = Row::new(div().flex().gap(u(6.)).mt(u(5.))).child(out, Some("cvExport".into()));
        if self.pair_can() {
            let b = go("↑ 取り込む…", "cvImport").on_click(cx.listener(|me, _, _, cx| me.conv_import(cx)));
            let b = tip(b, "書き出したファイルを読み、同じ名前の表は置き換え、無い名前は足します（読む前に表ごとの違いを見せます）");
            r = r.child(b, Some("cvImport".into()));
        }
        Some(b.child(r.done()).children(self.hist_btn(cx)))
    }

    pub(super) fn conv_lines(&self, d: &Value, mut r: Row, cx: &mut Cx) -> Row {
        for (i, (title, items)) in ce::groups(cn::arr(&d["items"])).into_iter().enumerate() {
            // 題の括弧の中（列の値を作り替える）は、狭い一覧では折れるので説明へ回す
            let name = title.split('（').next().unwrap_or(title);
            let t = div()
                .id(("cv-group", i))
                .px(u(2.))
                .pt(u(if i > 0 { 8. } else { 2. }))
                .text_size(u(fs::XS))
                .font_weight(FontWeight::EXTRA_BOLD);
            r = r.child(tip(t.text_color(hex(pal::H_META)).child(name), title), None);
            for x in items {
                let (id, name) = (x["id"].as_i64().unwrap_or(0), cn::word(&x["name"]).to_string());
                let mark = ce::chip(&self.pair.cv.hist, &name).map(|(mine, t, why)| {
                    let d = div().id(probe::id("cv-chip", Some(&name))).flex_none().text_size(u(fs::XS)).child(t);
                    let ink = if mine { pal::WARN_INK } else { pal::MUTED };
                    tip(d.when(mine, |d| d.font_weight(FontWeight::BOLD)).text_color(hex(ink)), why)
                });
                r = r.children([self.pair_line((id, name, cn::summary(x), None), mark, cx)]);
            }
        }
        r
    }

    // ---- 右: 上の段 ----

    pub(super) fn conv_name(&self, d: &ce::Draft, window: &Window, cx: &mut Cx) -> Div {
        let t = if d.id.is_some() { "直している表" } else { "新しい表" };
        let b = div().flex().items_center().min_w_0().flex_1().gap(u(8.)).text_size(u(fs::MD)).text_color(hex(pal::MUTED));
        let w = text_w(window, &d.name, 13.5, false).clamp(200., 380.) + 24.;
        let b = b.child(div().flex_none().child(t)).child(self.pair_put("name", &d.name, window, cx).w(u(w)));
        b.children(d.preset.then(|| tag("プリセット", pal::INPUT_SOFT, pal::H_INPUT)))
    }

    /// 題の段の右: この表の履歴と、この表だけの書き出し。
    pub(super) fn conv_tools(&self, now: &Draft, cx: &mut Cx) -> Vec<(Btn, Option<SharedString>)> {
        let Some(name) = self.pair.now.as_ref().filter(|_| self.tab == Tab::Conv && now.id().is_some()).map(|x| x.1.name()) else {
            return Vec::new();
        };
        let b = ghost_btn("↓ この表だけ書き出す").h(u(28.)).id("cvExportOne").cursor_pointer();
        let b = b.on_click(cx.listener(|me, _, _, cx| me.conv_export(true, cx)));
        let out = (tip(b, "いま出しているこの 1 表を、ファイル（JSON）に書き出します"), Some("cvExportOne".into()));
        self.hist_one(name, cx).into_iter().chain([out]).collect()
    }

    /// 当て方・足す列の名前・置き場。
    fn conv_how(&self, d: &ce::Draft, w: f32, window: &Window, cx: &mut Cx) -> Div {
        let opts = |l: &[(&str, &'static str)]| l.iter().map(|(k, t)| (k.to_string(), *t)).collect::<Vec<_>>();
        let part = |t: &'static str, el: Div| {
            let t = div().flex_none().text_size(u(fs::SM)).font_weight(FontWeight::BOLD).text_color(hex(pal::MUTED)).child(t);
            div().flex().flex_none().items_center().gap(u(6.)).child(t).child(el)
        };
        let mode = if d.replace { "replace" } else { "add" };
        let b = div().flex().flex_none().flex_wrap().items_center().w(u(w)).gap_x(u(16.)).gap_y(u(6.)).pt(u(10.));
        let b = b.child(part("当て方", self.pair_choose("mode".into(), opts(&ce::MODES), mode, cx).w(u(168.))));
        if d.replace {
            return b;
        }
        let wide = (text_w(window, &d.column, 13.5, false) + 24.).clamp(150., 260.);
        let b = b.child(part("足す列の名前", self.pair_put("col", &d.column, window, cx).w(u(wide))));
        b.child(part("置き場", self.pair_choose("place".into(), opts(&ce::PLACES), &d.place, cx).w(u(120.))))
    }

    /// 入力の並び: 名前・比べ方・当てる列・×。
    fn conv_ins(&self, d: &ce::Draft, w: f32, window: &Window, cx: &mut Cx) -> Vec<Div> {
        let can = self.pair_can();
        let wide = d.inputs.iter().map(|i| text_w(window, &i.name, 13.5, false)).fold(0., f32::max);
        let wide = (wide + 24.).clamp(110., w * 0.4);
        let t = |w: f32, t: &'static str| div().flex_none().w(u(w)).child(t);
        let cols = div().flex_1().min_w_0().child(line("当てる列（番号の順に、一覧にある列へ当てます）"));
        let b = div().flex().items_center().gap(u(8.)).min_h(u(28.)).text_size(u(fs::XS)).font_weight(FontWeight::BOLD);
        let mut head = Row::new(b.text_color(hex(pal::MUTED))).child(t(wide, "入力の名前"), None);
        head = head.child(t(62., "比べ方"), None).child(cols, None);
        if can && d.inputs.len() < ce::INPUTS {
            let b = dashed("＋ 入力を足す", true).id("cvInput").cursor_pointer();
            head = head.child(b.on_click(cx.listener(|me, _, _, cx| me.conv_edit(&["t."], |d| d.add_input(), cx))), Some("cvInput".into()));
        }
        let mut v = vec![head.done().flex_none().w(u(w)).pt(u(6.))];
        for (i, x) in d.inputs.iter().enumerate() {
            let kind = if x.num { "num" } else { "text" };
            let kinds = vec![("text".to_string(), "字"), ("num".to_string(), "数")];
            let l = Row::new(div().flex().items_center().gap(u(8.)));
            let l = l.child(self.pair_put(&format!("in.{i}.name"), &x.name, window, cx).flex_none().w(u(wide)), None);
            let l = l.child(self.pair_choose(format!("in.{i}.type"), kinds, kind, cx).flex_none().w(u(62.)), None);
            let l = l.child(self.conv_colbtn(i, x, cx).flex_1().min_w_0(), None);
            let id = probe::id("pa", Some(&format!("idel.{i}")));
            let l = if can && d.inputs.len() > 1 {
                let b = mini("×", 15.).id(id.clone()).cursor_pointer();
                let b = b.on_click(cx.listener(move |me, _, _, cx| {
                    me.conv_edit(&["in.", "t.", "try."], |d| d.drop_input(i), cx);
                    if i < me.pair.cv.tries.len() {
                        me.pair.cv.tries.remove(i);
                    }
                }));
                l.child(tip(b, "この入力を外します（行の条件からも外します）"), Some(id))
            } else {
                l
            };
            v.push(l.done().flex_none().w(u(w)).pt(u(4.)));
        }
        v
    }

    /// 当てる列の札（番号・名・その列のあるデータの印）。
    fn conv_alias(&self, n: usize, name: &str) -> Div {
        let no = div().flex_none().text_size(u(fs::XS)).text_color(hex(pal::MUTED)).child(format!("{}", n + 1));
        let d = div().flex().items_center().min_w_0().gap(u(4.)).px(u(6.)).h(u(22.)).rounded(u(5.)).bg(hex(pal::INPUT_SOFT));
        let srcs = self.pair.cv.srcs();
        let at = ce::homes(srcs, name);
        let key = |j: usize| format!("cv-src-{n}-{name}-{j}");
        let marks: Vec<_> = at.iter().map(|j| src_mark(&srcs[*j], key(*j), "にある列")).collect();
        let none = (self.pair.cv.cols.is_some() && at.is_empty()).then(|| {
            let d = div().id(SharedString::from(key(99))).flex().flex_none().items_center().justify_center().size(u(17.)).rounded(u(9.));
            let d = d.border_1().border_color(hex(pal::AMBER_LINE)).bg(hex(pal::SURFACE)).text_size(u(11.)).font_weight(FontWeight::BOLD);
            tip(
                d.text_color(hex(pal::WARN_INK)).child("!"),
                "取り込んでいるデータに、この名前の列はありません（計算列の名前なら、一覧で当たります）",
            )
        });
        d.child(no).child(line(name.to_string()).font_weight(FontWeight::BOLD)).children(marks).children(none)
    }

    fn conv_colbtn(&self, i: usize, x: &ce::Input, cx: &mut Cx) -> Div {
        let key = format!("in.{i}.cols");
        let id = probe::id("pf", Some(&key));
        let (can, open) = (self.pair_can(), self.conv_open() == Some(i));
        let chips = div()
            .flex()
            .flex_1()
            .flex_wrap()
            .min_w_0()
            .gap(u(4.))
            .children(x.columns.iter().enumerate().map(|(n, c)| self.conv_alias(n, c)));
        let chips = if x.columns.is_empty() {
            chips.child(div().text_color(hex(pal::MUTED)).child(format!("{}（名前の同じ列）", x.name)))
        } else {
            chips
        };
        let b = div().id(id.clone()).flex().items_center().gap(u(6.)).min_h(u(FIELD)).px(u(6.)).py(u(3.)).rounded(u(7.)).border_1();
        let b = b.text_size(u(fs::SM)).child(chips);
        if !can {
            return Row::new(div().flex().flex_col()).child(b.border_color(hex(pal::LINE)).bg(hex(pal::PLAIN_SOFT)), Some(id)).done();
        }
        let b = b.border_color(hex(if open { pal::EDIT_FOCUS } else { pal::EDIT_LINE })).bg(hex(pal::EDIT_FIELD)).cursor_pointer();
        let b = b.child(div().flex_none().text_size(u(10.)).text_color(hex(pal::MUTED)).child(if open { "▴" } else { "▾" }));
        let b = b.on_click(cx.listener(move |me, _, _, cx| me.conv_pick(&key, cx)));
        let b = tip(b, "当てる列を、取り込んでいるデータの列から選びます（いくつでも。上から順に、一覧にある列へ当てます）");
        Row::new(div().flex().flex_col()).child(b, Some(id)).done()
    }

    /// 当てる列を選ぶ面: 探す欄・選んだ列・データ元ごとの列。
    fn conv_pop(&self, x: &ce::Input, w: f32, window: &Window, cx: &mut Cx) -> Div {
        let cv = &self.pair.cv;
        let head = div().flex().items_baseline().gap(u(10.)).child(bold(format!("「{}」に当てる列", x.name)).text_size(u(fs::MD)));
        let head =
            head.child(line("同じ意味で名前の違う列は、データごとに選びます").flex_1().text_size(u(fs::SM)).text_color(hex(pal::MUTED)));
        let shut = ghost_btn("閉じる").h(u(26.)).id("cvColsShut").cursor_pointer().on_click(cx.listener(|me, _, _, cx| {
            me.pair.pick = None;
            cx.notify();
        }));
        let head = Row::new(head).child(shut, Some("cvColsShut".into())).done();
        let mut mine = Row::new(
            div()
                .flex()
                .flex_1()
                .flex_wrap()
                .items_center()
                .min_w_0()
                .gap(u(6.))
                .px(u(8.))
                .py(u(4.))
                .rounded(u(7.))
                .bg(hex(pal::SURFACE_2)),
        );
        mine = mine.child(small("選んだ列").font_weight(FontWeight::BOLD), None);
        if x.columns.is_empty() {
            mine = mine.child(small(&format!("まだありません（無ければ「{}」の列に当てます）", x.name)), None);
        }
        for (n, c) in x.columns.iter().enumerate() {
            let mut l = Row::new(div().flex().items_center().max_w_full()).child(self.conv_alias(n, c), None);
            if n > 0 {
                let id = probe::id("cvUp", Some(&n.to_string()));
                let b = glyph("↑").id(id.clone()).cursor_pointer();
                let b = b.on_click(cx.listener(move |me, _, _, cx| me.conv_cols(|cs| cs.swap(n - 1, n), cx)));
                l = l.child(tip(b, "上へ（先に当てる）"), Some(id));
            }
            let id = probe::id("cvOff", Some(&n.to_string()));
            let b = glyph("×").id(id.clone()).cursor_pointer();
            let b = b.on_click(cx.listener(move |me, _, _, cx| me.conv_cols(|cs| drop(cs.remove(n)), cx)));
            mine = mine.child(l.child(tip(b, "外す"), Some(id)).done(), None);
        }
        let mut bar = Row::new(div().flex().items_start().gap(u(8.)));
        if let Some(st) = self.pair.ins.get("cols") {
            let f = find_field(st, (30., 13.), focus(st, cx).is_focused(window), true).flex_none().w(u(220.));
            bar = bar.child(f, Some("pf=cols".into()));
        }
        let srcs = cv.srcs();
        let note = match &cv.cols {
            None => Some("データの列を読んでいます…"),
            Some(x) if x.is_empty() => Some("データ元がありません"),
            _ => None,
        };
        // データ元の札は、面の高さを分け合う（送るのは札の中だけで、どのデータの列かの見出しは残る）
        let most = ((w - 24.) / 210.).floor().max(1.) as usize;
        let per = srcs.len().div_ceil(srcs.len().div_ceil(most).max(1)).max(1);
        let all: Vec<usize> = (0..srcs.len()).collect();
        let shelf = |s: &[usize], cx: &mut Cx| {
            let d = div().flex().flex_1().min_h(u(120.)).gap(u(8.));
            d.children(s.iter().map(|i| self.conv_src(*i, x, cx))).children((s.len()..per).map(|_| div().flex_1()))
        };
        let shelves: Vec<Div> = all.chunks(per).map(|s| shelf(s, cx)).collect();
        let cards =
            div().id("cv-srcs").flex().flex_col().flex_1().min_h_0().gap(u(8.)).overflow_y_scroll().children(shelves).children(note);
        let mut foot = Row::new(div().flex().items_center().gap(u(6.)));
        if let Some(st) = self.pair.ins.get("own") {
            foot = foot.child(edit_field(st, 28., 13., focus(st, cx).is_focused(window), false).flex_1(), Some("pf=own".into()));
            let b = ghost_btn("足す").h(u(28.)).id("cvOwn").cursor_pointer().on_click(cx.listener(|me, _, _, cx| me.conv_own(cx)));
            foot = foot.child(b, Some("cvOwn".into()));
        }
        let b = pop_box(w).h_full().occlude().child(head).child(bar.child(mine.done(), None).done()).child(cards).child(foot.done());
        b.on_mouse_down_out(cx.listener(|me, _, _, cx| {
            me.pair.shut = me.pair.pick.take();
            cx.notify();
        }))
    }

    /// 1 つのデータ元の列の並び。
    fn conv_src(&self, i: usize, x: &ce::Input, cx: &mut Cx) -> Div {
        let srcs = self.pair.cv.srcs();
        let s = &srcs[i];
        let list = ce::cols(srcs, i, &x.columns, &self.pair.cv.find);
        let all = cn::arr(&s["columns"]).len();
        let n = match cn::word(&s["error"]) {
            e if !e.is_empty() && all == 0 => e.to_string(),
            _ if self.pair.cv.find.trim().is_empty() => format!("{all} 列"),
            _ => format!("{} / {all} 列", list.len()),
        };
        let color = crate::model::dash::source_color(cn::word(&s["key"]));
        let head = div().flex().items_center().gap(u(6.)).px(u(8.)).py(u(5.)).border_b_1().border_color(hex(pal::LINE_SOFT));
        let head = head.child(div().flex_none().size(u(9.)).rounded(u(5.)).bg(hex(color)));
        let head = head.child(line(cn::word(&s["name"]).to_string()).flex_1().font_weight(FontWeight::BOLD));
        let head = head.child(line(n).flex_none().max_w(u(120.)).text_size(u(fs::XS)).text_color(hex(pal::MUTED)));
        let mut r = Row::new(div().flex().flex_col().p(u(3.)));
        if list.is_empty() {
            r = r.child(small("当たる列がありません").px(u(6.)), None);
        }
        for c in list {
            let id = probe::id("cvCol", Some(&format!("{}|{}", cn::word(&s["key"]), c.name)));
            let why = if c.samples.is_empty() { c.name.clone() } else { format!("{}（値の例: {}）", c.name, c.samples) };
            let also = c.also.iter().map(|j| src_mark(&srcs[*j], format!("cv-also-{i}-{}-{j}", c.name), "にも同じ名前の列があります"));
            let name =
                div().flex().items_center().gap(u(4.)).min_w_0().child(line(c.name.clone()).font_weight(FontWeight::BOLD)).children(also);
            let eg = if c.samples.is_empty() { "（値なし）".into() } else { c.samples };
            let words = div().flex().flex_col().flex_1().min_w_0().child(name);
            let words = words.child(line(eg).text_size(u(fs::XS)).text_color(hex(pal::MUTED)));
            let d = div().id(id.clone()).flex().items_center().gap(u(7.)).px(u(6.)).py(u(2.)).rounded(u(6.)).cursor_pointer();
            let d = if c.on { d.bg(hex(pal::INPUT_SOFT)) } else { d.hover(|s| s.bg(hex(pal::SURFACE_4))) };
            let d = d.child(checkbox_in(c.on, false, false, pal::H_INPUT, 14.)).child(words);
            let d = d.on_click(cx.listener(move |me, _, _, cx| me.conv_cols(|cs| ce::flip(cs, &c.name), cx)));
            r = r.child(tip(d, why), Some(id));
        }
        let list = div().id(("cv-srclist", i)).flex().flex_col().flex_1().min_h_0().overflow_y_scroll().child(r.done());
        let d = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .rounded(u(8.))
            .border_1()
            .border_color(hex(pal::LINE))
            .text_size(u(fs::SM));
        d.child(div().h(u(3.)).mx(u(6.)).rounded(u(2.)).bg(hex(color))).child(head).child(list)
    }

    // ---- 右: 判定の表 ----

    /// 右の面に並べる子と、送ったときに上に残す見出し。
    pub(super) fn conv_form(
        &self,
        top: Div,
        data: &Value,
        d: &ce::Draft,
        w: f32,
        window: &mut Window,
        cx: &mut Cx,
    ) -> (Vec<Div>, Option<Div>) {
        let (ws, tight) = widths(d, w - 2., window);
        let g = Grid { ws, tight, trial: d.trial(cn::arr(&data["items"]), &self.pair.cv.tries) };
        let roll = &self.pair.roll;
        let head = self.conv_head(d, &g, window, cx);
        // 見出しが上へ送られたら、同じ見出しを面の上に留める（元の所は同じ高さを空けておく）
        let at = roll
            .bounds_for_item(HEAD + d.inputs.len())
            .filter(|b| b.top() + roll.offset().y < roll.bounds().top() && roll.offset().y < gpui::px(0.));
        let mut v = vec![top.flex_none().pr_0().w(u(w)), self.conv_how(d, w, window, cx)];
        v.extend(self.conv_ins(d, w, window, cx));
        if let Some((i, x)) = self.conv_open().and_then(|i| Some((i, d.inputs.get(i)?))) {
            // 列を選ぶ面は、選んでいる入力の真下から面の下まで（行を上へ寄せられるように、下を空けておく）
            let low = |b: gpui::Bounds<gpui::Pixels>| f32::from(b.bottom() + roll.offset().y - roll.bounds().top()) / zoom();
            let top = roll.bounds_for_item(HEAD + i).map_or(0., low).max(0.);
            v.push(div().flex_none().h(u(900.)));
            let pop = div().absolute().top(u(top + 4.)).bottom_0().left_0().w(u(w)).child(self.conv_pop(x, w, window, cx));
            return (v, Some(pop));
        }
        let stuck = match at {
            Some(b) => {
                v.push(div().flex_none().h(b.size.height));
                let shade = vec![drop_shadow(0., 4., 8., alpha(0x0a1e32, 0.12))];
                Some(div().absolute().top_0().left_0().bg(hex(pal::SURFACE)).shadow(shade).child(head))
            }
            None => {
                v.push(div().flex_none().pt(u(10.)).child(head));
                None
            }
        };
        for i in 0..d.rows.len() {
            v.push(self.conv_row(d, i, &g, window, cx));
            if let Some((_, k)) = d.cell.filter(|c| c.0 == i) {
                v.push(self.conv_celled(d, i, k, g.ws.iter().sum(), window, cx));
            }
        }
        v.push(self.conv_last(d, &g, window, cx));
        v.push(self.conv_under(d, &g, cx));
        (v, stuck)
    }

    /// 見出し（入力の名）と、「試す」の段。
    fn conv_head(&self, d: &ce::Draft, g: &Grid, window: &Window, cx: &mut Cx) -> Div {
        let cell = |i: usize| div().flex_none().w(u(g.ws[i])).px(u(PAD)).min_w_0();
        // 入力の名は、ｶﾅと漢字の境で折る（最後の 1 字だけが次の段に落ちない）
        let named = |i: usize, x: &ce::Input| {
            let parts = ce::name_parts(&x.name);
            let ws: Vec<f32> = parts.iter().map(|t| text_w(window, t, fs::SM, true)).collect();
            let room = g.ws[i] - 2. * PAD - 4.;
            div().min_w_0().children(ce::rows_of(&parts, &ws, room).into_iter().map(|t| div().child(t)))
        };
        let names = d.inputs.iter().enumerate().map(|(k, x)| cell(k + 2).pl(u(PAD + 3.)).child(named(k + 2, x)));
        let names = div()
            .flex()
            .items_end()
            .py(u(5.))
            .text_size(u(fs::SM))
            .font_weight(FontWeight::EXTRA_BOLD)
            .text_color(hex(pal::H_META))
            .child(cell(0))
            .child(cell(1).pl(u(PAD + 3.)).child("出す値"))
            .children(names);
        let ans = g.trial.as_ref().map(|t| ce::out_words(&t.0));
        let hit = g.trial.as_ref().is_some_and(|t| t.1.is_some());
        let ans = match ans {
            Some(t) => {
                let b = div().id("cv-ans").min_w_0().px(u(6.)).py(u(3.)).rounded(u(6.)).font_weight(FontWeight::EXTRA_BOLD);
                let b = if hit {
                    b.bg(hex(pal::OK_BG)).text_color(hex(pal::OK))
                } else {
                    b.bg(hex(pal::AMBER_SOFT)).text_color(hex(pal::AMBER_INK))
                };
                cell(1).child(tip(b.child(t.clone()), t))
            }
            None => cell(1).child(div().px(u(6.)).text_color(hex(pal::MUTED)).child("→ 答え")),
        };
        let tries = (0..d.inputs.len()).map(|i| {
            let f = self.pair.ins.get(&format!("try.{i}")).map(|st| {
                let f = crate::widgets::plain_field(st, 26., 12.5, focus(st, cx).is_focused(window));
                Row::new(div().flex().flex_col()).child(f, Some(probe::id("pf", Some(&format!("try.{i}"))))).done()
            });
            cell(i + 2).children(f)
        });
        let name =
            cell(0).pl(u(5.)).pr_0().whitespace_nowrap().font_weight(FontWeight::BOLD).text_color(hex(pal::LL_TEAL_DARK)).child("試す");
        let b = div().flex().items_center().py(u(4.)).text_size(u(fs::SM)).border_t_1().border_color(hex(pal::LINE));
        let try_line = b.bg(hex(pal::LL_PALE)).child(name).child(ans).children(tries);
        let b = div().w(u(total(g))).border_1().border_color(hex(pal::LINE)).rounded_t(u(8.)).bg(hex(pal::SURFACE_4));
        b.child(names).child(try_line)
    }

    /// 判定の行。
    fn conv_row(&self, d: &ce::Draft, i: usize, g: &Grid, window: &Window, cx: &mut Cx) -> Div {
        let (can, line_) = (self.pair_can(), &d.rows[i]);
        let hit = g.trial.as_ref().is_some_and(|t| t.1 == Some(i));
        let open = d.cell.is_some_and(|c| c.0 == i);
        let no = div().flex_none().w(u(g.ws[0])).text_center().text_size(u(fs::SM));
        let no = if hit { no.font_weight(FontWeight::EXTRA_BOLD).text_color(hex(pal::OK)) } else { no.text_color(hex(pal::MUTED)) };
        let mut r = Row::new(grid_line(g).bg(hex(if hit {
            pal::OK_BG
        } else if open {
            pal::SURFACE_2
        } else {
            pal::SURFACE
        })));
        r = r.child(no.child(format!("{}", i + 1)), None).child(self.conv_out(i, &line_.out, g.ws[1], window, cx), None);
        for (k, ts) in line_.when.iter().enumerate() {
            r = r.child(self.conv_cond((i, k), ts, d.cell == Some((i, k)), g.ws[k + 2], window, cx), None);
        }
        if !can {
            return r.done();
        }
        r.child(self.conv_acts(i, d.rows.len(), g, cx), None).done()
    }

    /// 出す値の欄（長い値は欄の中で折り返す）。
    fn conv_out(&self, i: usize, out: &str, w: f32, window: &Window, cx: &mut Cx) -> Div {
        let d =
            div().flex().flex_col().flex_none().w(u(w)).pl(u(PAD)).pr(u(2.)).py(u(3.)).text_size(u(fs::SM)).font_weight(FontWeight::BOLD);
        let Some(st) = self.pair.cv.outs.get(i) else {
            let ink = if out.is_empty() { pal::MUTED } else { pal::RO_INK };
            return d.child(div().px(u(6.)).text_color(hex(ink)).child(ce::out_words(out)));
        };
        let on = st.read(cx).focus_handle(cx).is_focused(window);
        // 高さは欄の部品が折り返した段の数に合わせる（auto_grow）
        let area = Textarea::new(st).xsmall().appearance(false).w_full().px(u(1.)).py(u(3.)).text_size(u(fs::SM)).line_height(u(OUT_LINE));
        let b = div().border_1().rounded(u(6.)).bg(hex(pal::EDIT_FIELD)).child(area);
        let b = b.border_color(hex(if on { pal::EDIT_FOCUS } else { pal::EDIT_LINE }));
        Row::new(d).child(b, Some(probe::id("pf", Some(&format!("out.{i}"))))).done()
    }

    /// 条件のセル（並べた条件は「または」。無ければ不問の –）。
    fn conv_cond(&self, (i, k): (usize, usize), ts: &[ce::Test], open: bool, w: f32, window: &Window, cx: &mut Cx) -> Div {
        let id = probe::id("cvCell", Some(&format!("{i}.{k}")));
        let mut b = div().id(id.clone()).flex().flex_col().items_start().gap(u(1.)).min_h(u(26.)).justify_center().px(u(2.)).py(u(2.));
        b = b.rounded(u(7.)).border_1().text_size(u(fs::SM));
        if ts.is_empty() {
            b = b.child(div().px(u(5.)).text_color(hex(pal::MUTED)).child("–"));
        }
        for (n, t) in ts.iter().enumerate() {
            let or = (n > 0).then(|| div().px(u(5.)).text_size(u(fs::XS)).line_height(u(15.)).text_color(hex(pal::MUTED)).child("または"));
            let parts = t.chunks();
            let ws: Vec<f32> = parts.iter().map(|t| text_w(window, t, fs::SM, false)).collect();
            let rows = ce::rows_of(&parts, &ws, w - CHIP).into_iter().map(|t| div().whitespace_nowrap().child(t));
            let c = div().flex().flex_col().max_w_full().overflow_hidden().px(u(5.)).py(u(1.)).rounded(u(6.)).bg(hex(pal::INPUT_SOFT));
            b = b.children(or).child(c.text_color(hex(0x244569)).children(rows));
        }
        let d = div().flex().flex_col().flex_none().w(u(w)).px(u(PAD - 1.));
        if !self.pair_can() {
            return Row::new(d).child(b.border_color(gpui::transparent_black()), Some(id)).done();
        }
        let b = if open {
            b.border_color(hex(pal::H_INPUT)).bg(hex(pal::SURFACE))
        } else {
            b.border_color(gpui::transparent_black()).hover(|s| s.border_color(hex(pal::H_INPUT)).bg(hex(pal::SURFACE)))
        };
        let b = b.cursor_pointer().on_click(cx.listener(move |me, _, _, cx| me.conv_cell(i, k, cx)));
        Row::new(d).child(tip(b, "押すと、この条件を直します（並べた条件は「または」）"), Some(id)).done()
    }

    /// 行の操作（狭い表では「⋯」の 1 つ）。
    fn conv_acts(&self, i: usize, n: usize, g: &Grid, cx: &mut Cx) -> Div {
        let d = div().flex().flex_none().items_center().justify_end().gap(u(3.)).w(u(g.ws[g.ws.len() - 1])).pr(u(PAD));
        let (up, down) = (i > 0, i + 1 < n);
        if g.tight {
            let key = format!("row.{i}");
            let id = probe::id("pa", Some(&format!("more.{i}")));
            let open = self.pair.pick.as_ref() == Some(&key);
            let b = mini("⋯", 14.).id(id.clone()).cursor_pointer().on_click(cx.listener(move |me, _, _, cx| me.conv_pick(&key, cx)));
            let b = Row::new(div().flex()).child(tip(b, "この行を動かす・消す"), Some(id)).done();
            if !open {
                return d.child(b);
            }
            let rows = vec![
                MRow::Item(Item::new("↑", "上へ", Act::Move(i, false)).off(!up)),
                MRow::Item(Item::new("↓", "下へ", Act::Move(i, true)).off(!down)),
                MRow::Sep,
                MRow::Item(Item { danger: true, ..Item::new("×", "この行を消す", Act::Drop(i)) }),
            ];
            let m = Menu { head: format!("{} 行目", i + 1), panel: String::new(), rows, x: 0., y: 0., more: false };
            let m = crate::view::menu::rows(&m, None, |me: &mut Self, a, w, cx| me.conv_act(a, w, cx), cx).occlude();
            let m = m.on_mouse_down_out(cx.listener(|me, _, _, cx| {
                me.pair.shut = me.pair.pick.take();
                cx.notify();
            }));
            let at = div().absolute().right_0().bottom_0().child(drop_right(22., m, 3));
            return d.child(div().relative().child(b).child(at));
        }
        let list = [
            ("up", "↑", "上へ", up, Act::Move(i, false)),
            ("down", "↓", "下へ", down, Act::Move(i, true)),
            ("del", "×", "この行を消す", true, Act::Drop(i)),
        ];
        let mut r = Row::new(d);
        for (key, t, why, ok, act) in list {
            let id = probe::id("pa", Some(&format!("{key}.{i}")));
            let b = mini(t, if key == "del" { 15. } else { 12. });
            r = if ok {
                let b = b.id(id.clone()).cursor_pointer().on_click(cx.listener(move |me, _, w, cx| me.conv_act(act.clone(), w, cx)));
                r.child(tip(b, why), Some(id))
            } else {
                r.child(b.opacity(0.35), Some(id))
            };
        }
        r.done()
    }

    /// 開いたセルの条件を直す欄。
    fn conv_celled(&self, d: &ce::Draft, r: usize, k: usize, w: f32, window: &Window, cx: &mut Cx) -> Div {
        let (x, ts) = (&d.inputs[k], &d.rows[r].when[k]);
        let how = if x.num { "（数で比べます）" } else { "（字で比べます。前後の空白は見ません）" };
        let name = div().flex().flex_1().min_w_0().gap(u(4.)).child(bold(format!("{} 行目 ・ {}", r + 1, x.name)));
        let name = name.child(line(how).text_size(u(fs::SM)).text_color(hex(pal::MUTED)));
        let btn = |t: &'static str, id: &'static str| ghost_btn(t).h(u(26.)).id(id).cursor_pointer();
        let or = btn("＋ または", "cvOr").on_click(cx.listener(|me, _, _, cx| {
            let n = me.pair.conv().and_then(|d| d.tests()).map_or(0, |ts| {
                ts.push(ce::Test::new("eq"));
                ts.len() - 1
            });
            me.pair.jump = Some(format!("t.{n}.v"));
            cx.notify();
        }));
        let any = btn("不問にする", "cvAny").on_click(cx.listener(|me, _, _, cx| me.conv_edit(&["t."], |d| d.any(), cx)));
        let shut = btn("閉じる", "cvShut").on_click(cx.listener(|me, _, _, cx| me.conv_edit(&["t."], |d| d.shut(), cx)));
        let head = Row::new(div().flex().items_center().gap(u(6.))).child(name, None).child(or, Some("cvOr".into()));
        let head =
            head.child(tip(any, "この入力を見ません（条件を全部外します）"), Some("cvAny".into())).child(shut, Some("cvShut".into()));
        let b = div().flex().flex_col().gap(u(6.)).px(u(10.)).py(u(8.)).rounded(u(8.)).border_1().border_color(hex(pal::H_INPUT));
        let mut b = b.bg(hex(pal::SURFACE)).text_size(u(13.)).child(head.done());
        for (j, t) in ts.iter().enumerate() {
            b = b.child(self.conv_test(j, t, &x.name, window, cx));
        }
        div()
            .flex_none()
            .w(u(w + 2.))
            .px(u(8.))
            .py(u(6.))
            .border_x_1()
            .border_b_1()
            .border_color(hex(pal::LINE))
            .bg(hex(pal::SURFACE_2))
            .child(b)
    }

    /// 条件 1 つ: 値（か範囲）・比べ方・外す。
    fn conv_test(&self, j: usize, t: &ce::Test, name: &str, window: &Window, cx: &mut Cx) -> Div {
        let lead = if j == 0 { format!("{name}が") } else { "または".into() };
        let ink = if j == 0 { pal::INK } else { pal::MUTED };
        let lead = line(lead).flex_none().w(u(100.)).text_color(hex(ink)).when(j == 0, |d| d.font_weight(FontWeight::BOLD));
        let mut r = Row::new(div().flex().items_center().gap(u(6.))).child(lead, None);
        match t.op.as_str() {
            "empty" | "filled" => {}
            "range" => {
                for (part, v, on, word) in [("min", &t.min, t.min_inc, "以上"), ("max", &t.max, t.max_inc, "以下")] {
                    if part == "max" {
                        r = r.child(div().flex_none().text_color(hex(pal::MUTED)).child("〜"), None);
                    }
                    r = r.child(self.pair_put(&format!("t.{j}.{part}"), v, window, cx).flex_none().w(u(80.)), None);
                    let id = probe::id("cvInc", Some(&format!("{j}.{part}")));
                    let b = div().id(id.clone()).flex().flex_none().items_center().gap(u(4.)).cursor_pointer().text_size(u(fs::SM));
                    let b =
                        b.child(checkbox_in(on, false, false, pal::H_INPUT, 14.)).child(word).on_click(cx.listener(move |me, _, _, cx| {
                            if let Some(t) = me.pair.conv().and_then(|d| d.tests()).and_then(|ts| ts.get_mut(j)) {
                                let to = if part == "min" { &mut t.min_inc } else { &mut t.max_inc };
                                *to = !*to;
                            }
                            cx.notify();
                        }));
                    r = r.child(tip(b, "外すと、端の値そのものは含めません"), Some(id));
                }
            }
            _ => r = r.child(self.pair_put(&format!("t.{j}.v"), &t.typed(), window, cx).flex_1().min_w_0().max_w(u(360.)), None),
        }
        let ops = ce::OPS.iter().map(|(k, t)| (k.to_string(), *t)).collect();
        r = r.child(self.pair_choose(format!("t.{j}.op"), ops, &t.op, cx).flex_none().w(u(140.)), None);
        let id = probe::id("pa", Some(&format!("tdel.{j}")));
        let b = mini("×", 15.).id(id.clone()).cursor_pointer().on_click(cx.listener(move |me, _, _, cx| {
            let left = me.pair.conv().and_then(|d| d.tests()).map_or(0, |ts| {
                ts.remove(j);
                ts.len()
            });
            me.conv_edit(
                &["t."],
                |d| {
                    if left == 0 {
                        d.shut()
                    }
                },
                cx,
            );
        }));
        r.child(tip(b, "この条件を外す"), Some(id)).done()
    }

    /// 最後の段: どれにも当たらないときに出す物。
    fn conv_last(&self, d: &ce::Draft, g: &Grid, window: &Window, cx: &mut Cx) -> Div {
        let none = g.trial.as_ref().is_some_and(|t| t.1.is_none());
        let t = div().flex_none().text_size(u(fs::SM)).font_weight(FontWeight::BOLD);
        let t = t.text_color(hex(if none { pal::AMBER_INK } else { pal::MUTED })).child("どれにも当たらないとき →");
        let opts = ce::OTHERS.iter().map(|(k, t)| (k.to_string(), *t)).collect();
        let pick = self.pair_choose("else".into(), opts, d.other.kind(), cx).flex_none().w(u(130.));
        let f = d.other.typed().map(|v| self.pair_put("other", v, window, cx).flex_1().min_w_0().max_w(u(320.)));
        let b = grid_line(g).rounded_b(u(8.)).gap(u(8.)).pl(u(10.)).pr(u(PAD + 4.)).py(u(4.));
        b.bg(hex(if none { pal::AMBER_SOFT } else { pal::SURFACE_2 })).child(t).child(pick).children(f)
    }

    /// 表の下: 行を足す・試した答えの言葉・一覧の式での書き方。
    fn conv_under(&self, d: &ce::Draft, g: &Grid, cx: &mut Cx) -> Div {
        let mut r = Row::new(div().flex().flex_none().flex_wrap().items_center().gap(u(12.)).py(u(8.)).text_size(u(fs::SM)));
        if self.pair_can() {
            let b = dashed("＋ 行を足す", true).h(u(28.)).text_size(u(fs::SM)).id("pkAdd").cursor_pointer();
            r = r.child(
                b.on_click(cx.listener(|me, _, _, cx| {
                    me.conv_edit(&["t.", "out."], |d| d.add_row(), cx);
                    let n = me.pair.conv().map_or(0, |d| d.rows.len());
                    me.pair.jump = Some(format!("out.{}", n.saturating_sub(1)));
                })),
                Some("pkAdd".into()),
            );
        }
        r = r.child(div().text_color(hex(pal::MUTED)).child(tried(g)), None);
        if let Some(t) = d.expr() {
            let t = div().min_w_0().px(u(8.)).py(u(2.)).rounded(u(6.)).bg(hex(pal::SURFACE_4)).text_color(hex(pal::H_META)).child(t);
            let t = div().id("cv-expr").flex().min_w_0().items_center().gap(u(6.)).child(small("一覧の式では").flex_none()).child(t);
            r = r.child(tip(t, "一覧の式ではこう書きます（表示列の「この列の作り方」でも）"), None);
        }
        r.done()
    }

    /// 出す値の欄を作る（窓が要る）。
    pub(super) fn conv_dress(&mut self, can: bool, window: &mut Window, cx: &mut Cx) {
        let Some((Draft::Conv(d), _)) = &self.pair.now else { return };
        let n = if can { d.rows.len() } else { 0 };
        if self.pair.cv.outs.len() != n {
            self.pair.cv.outs.clear();
            for (i, r) in d.rows.iter().enumerate().take(n) {
                let st = cx.new(|cx| TextareaState::new(window, cx).auto_grow(1, 8).placeholder("（空欄）").default_value(r.out.clone()));
                cx.subscribe_in(&st, window, move |me: &mut Self, st, ev: &InputEvent, window, cx| match ev {
                    InputEvent::Change => {
                        let v = st.read(cx).value().to_string();
                        // 出す値は 1 行の字（改行は入れない）
                        let one: String = v.chars().filter(|c| !matches!(c, '\r' | '\n')).collect();
                        if one != v {
                            st.update(cx, |st, cx| st.set_value(one.clone(), window, cx));
                        }
                        me.pair_set(&format!("out.{i}"), one, cx);
                    }
                    InputEvent::PressEnter { secondary: true, .. } => me.pair_save(None, cx),
                    _ => {}
                })
                .detach();
                self.pair.cv.outs.push(st);
            }
        }
        let jump = self.pair.jump.as_deref().map(split);
        if let Some(st) = jump.filter(|k| k.0 == "out").and_then(|k| self.pair.cv.outs.get(k.1)) {
            st.read(cx).focus_handle(cx).focus(window, cx);
        }
    }

    pub(super) fn conv_shown(&self, data: &Value, d: &ce::Draft) -> Value {
        let cv = &self.pair.cv;
        let line = |x: &&Value| {
            let name = cn::word(&x["name"]);
            json!([name, cn::summary(x), ce::chip(&cv.hist, name).map_or(String::new(), |c| c.1), x["id"].as_i64() == self.sel])
        };
        let list: Vec<_> =
            ce::groups(cn::arr(&data["items"])).iter().map(|(t, v)| json!([t, v.iter().map(line).collect::<Vec<_>>()])).collect();
        let srcs = cv.srcs();
        let first = |j: usize| cn::word(&srcs[j]["name"]).chars().take(1).collect::<String>();
        let alias = |c: &String| {
            let at: Vec<_> = ce::homes(srcs, c).into_iter().map(first).collect();
            json!([c, if at.is_empty() { vec!["!".to_string()] } else { at }])
        };
        let inputs =
            d.inputs.iter().map(|i| json!([i.name, if i.num { "数" } else { "字" }, i.columns.iter().map(alias).collect::<Vec<_>>()]));
        let chips = |ts: &Vec<ce::Test>| ts.iter().map(|t| t.chunks().concat()).collect::<Vec<_>>();
        let rows = d.rows.iter().map(|r| json!([r.out, r.when.iter().map(chips).collect::<Vec<_>>()]));
        let cell = d.cell.map(|(r, k)| {
            let ts = d.rows[r].when[k].iter().map(|t| match t.op.as_str() {
                "range" => json!(["range", t.min, t.min_inc, t.max, t.max_inc]),
                "empty" | "filled" => json!([t.op]),
                _ => json!([t.op, t.typed()]),
            });
            json!({"at": [r + 1, d.inputs[k].name], "tests": ts.collect::<Vec<_>>()})
        });
        let tries = d.trial(cn::arr(&data["items"]), &cv.tries).map(|(t, hit)| json!([ce::out_words(&t), hit.map(|i| i + 1)]));
        let pop = self.conv_open().and_then(|i| d.inputs.get(i)).map(|x| {
            let one = |i: usize| {
                let l = ce::cols(srcs, i, &x.columns, &cv.find);
                let l: Vec<_> =
                    l.into_iter().map(|c| json!([c.name, c.samples, c.on, c.also.into_iter().map(first).collect::<String>()])).collect();
                json!([cn::word(&srcs[i]["name"]), l])
            };
            json!({"name": x.name, "mine": x.columns, "srcs": (0..srcs.len()).map(one).collect::<Vec<_>>()})
        });
        let std = if data["customDefaults"] == true { "自分で決めた表" } else { "同梱のプリセット" };
        let add = (!d.replace).then(|| json!([d.column, d.place]));
        let come = cv.incoming.as_ref().map(|got| json!(ce::incoming(cn::arr(&data["items"]), got)));
        json!({"list": list, "std": std, "last": self.conv_kept().then(|| ce::last_backup(&cv.hist)), "preset": d.preset, "replace": d.replace, "add": add,
            "other": [d.other.kind(), d.other.words()], "inputs": inputs.collect::<Vec<_>>(), "rows": rows.collect::<Vec<_>>(), "cell": cell,
            "expr": d.expr(), "try": tries, "pop": pop, "incoming": come})
    }
}

/// 判定の表の列の幅と、行の操作を「⋯」にまとめるか。
fn widths(d: &ce::Draft, avail: f32, window: &Window) -> (Vec<f32>, bool) {
    let size = fs::SM;
    let tw = |t: &str, bold: bool| text_w(window, t, size, bold).ceil();
    let outs = || d.rows.iter().map(|r| if r.out.is_empty() { "（空欄）" } else { r.out.as_str() });
    let extra = OUT + 2.;
    let word = outs().flat_map(words).map(|t| tw(t, true)).fold(40., f32::max);
    let full = outs().map(|t| tw(t, true)).fold(0., f32::max);
    let lo = word.min(280.) + extra;
    let (mut w, max) = (ce::Widths::default(), lo.max(full.min(540.) + extra));
    (w.lo, w.one, w.body, w.hi) = (vec![NO, lo], vec![NO, lo], vec![NO, max], vec![NO, max]);
    for (k, x) in d.inputs.iter().enumerate() {
        let (mut bit, mut one, mut all) = (0f32, 0f32, 0f32);
        for t in d.rows.iter().filter_map(|r| r.when.get(k)).flatten() {
            let ws: Vec<f32> = t.chunks().iter().map(|t| tw(t, false)).collect();
            let sum: f32 = ws.iter().sum();
            // 値をいくつも並べた札だけは、値の切れ目で段を替えてよい
            let most = ws.iter().copied().fold(0., f32::max);
            bit = bit.max(most);
            one = one.max(if t.vals.len() > 1 { most } else { sum });
            all = all.max(sum);
        }
        let name = tw(&x.name, true) + 2. * PAD + 5.;
        let (bit, one, all) = (bit + CHIP, one + CHIP, all + CHIP);
        let lo = bit.max(name.min(68.)).max(64.);
        w.lo.push(lo);
        w.one.push(one.max(name.min(76.)).max(64.));
        w.body.push(all.max(name.min(110.)).max(64.)); // 見出しは、出す値の長い値より先に 1 段に収める
        w.hi.push(name.max(all).max(lo));
    }
    let acts = |tight: bool| if tight { 26. } else { 80. };
    for v in [&mut w.lo, &mut w.one, &mut w.body, &mut w.hi] {
        v.push(acts(false));
    }
    let tight = ce::tight(&w, avail);
    if tight {
        for v in [&mut w.lo, &mut w.one, &mut w.body, &mut w.hi] {
            *v.last_mut().unwrap() = acts(true);
        }
    }
    let mut ws = ce::share(&w, avail);
    // 最小でも入らない: 番号と操作を残して縮める（字は折り返す。横には送らない）
    let (sum, n) = (ws.iter().sum::<f32>(), ws.len());
    if sum > avail {
        let keep = ws[0] + ws[n - 1];
        let k = (avail - keep) / (sum - keep);
        ws[1..n - 1].iter_mut().for_each(|w| *w = (*w * k).floor());
    }
    // 列の少ない表: 条件の欄が入る幅まで、出す値と入力に分けて広げる
    let spare = LEAST.min(avail) - sum;
    if spare > 0. {
        let each = (spare / (n - 1) as f32).floor();
        ws[1..n - 1].iter_mut().for_each(|w| *w += each);
        ws[1] += each;
    }
    (ws, tight)
}

/// 途中で折りたくない語（空白・括弧の前・/ ・ _ , の後で切る）。
fn words(t: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut from = 0;
    for (i, c) in t.char_indices() {
        if c.is_whitespace() || "（(［[".contains(c) {
            out.push(&t[from..i]);
            from = i;
        } else if "/･・_,，、".contains(c) {
            out.push(&t[from..i + c.len_utf8()]);
            from = i + c.len_utf8();
        }
    }
    out.push(&t[from..]);
    out
}

/// 表の幅（両端の線を含む）。
fn total(g: &Grid) -> f32 {
    g.ws.iter().sum::<f32>() + 2.
}

/// 表の 1 段（両端と下に線）。
fn grid_line(g: &Grid) -> Div {
    let d = div().flex().flex_none().items_center().w(u(total(g))).min_h(u(34.));
    d.border_x_1().border_b_1().border_color(hex(pal::LINE))
}

/// 試した答えの言葉。
fn tried(g: &Grid) -> String {
    match &g.trial {
        None => "「試す」の段に値を入れると、保存する前の表で答えと当たる行が分かります".into(),
        Some((_, Some(i))) => format!("試した値は {} 行目に当たりました", i + 1),
        Some(_) => "試した値は、どの行にも当たりませんでした".into(),
    }
}

/// 小さな四角のボタン。
fn mini(t: &'static str, size: f32) -> Div {
    let b = div().flex().flex_none().items_center().justify_center().size(u(22.)).rounded(u(6.)).border_1().border_color(hex(pal::LINE));
    let b = b.bg(hex(pal::SURFACE)).text_color(hex(pal::MUTED)).text_size(u(size)).child(t);
    b.hover(|s| s.border_color(hex(pal::H_INPUT)).text_color(hex(pal::INK)))
}

/// 枠の無い小さな印のボタン。
fn glyph(t: &'static str) -> Div {
    let b = div().flex().flex_none().items_center().justify_center().size(u(20.)).rounded(u(4.)).text_size(u(13.));
    b.text_color(hex(pal::MUTED)).hover(|s| s.bg(hex(pal::INPUT_SOFT)).text_color(hex(pal::INK))).child(t)
}

fn tag(t: &'static str, bg: u32, ink: u32) -> Div {
    let d = div().flex_none().px(u(8.)).py(u(1.)).rounded(u(999.)).bg(hex(bg)).text_color(hex(ink));
    d.text_size(u(fs::XS)).font_weight(FontWeight::BOLD).child(t)
}

/// データ元の印（色の丸に頭の字）。
fn src_mark(s: &Value, id: String, what: &str) -> Btn {
    let name = cn::word(&s["name"]);
    let d = div().id(SharedString::from(id)).flex().flex_none().items_center().justify_center().size(u(17.)).rounded(u(9.));
    let d = d.bg(hex(crate::model::dash::source_color(cn::word(&s["key"])))).text_color(hex(pal::ON_FILL)).text_size(u(11.));
    tip(d.font_weight(FontWeight::BOLD).child(name.chars().take(1).collect::<String>()), format!("{name}{what}"))
}

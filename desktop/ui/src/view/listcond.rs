//! 品質の一覧の絞り込み（段 G3-3）: 見出しの下の ▾ から開く「値で絞る」の面と、検索の段に並べる効いている条件の札。
//!
//! 面の中の変更は OK を押すまで一覧に効かせない（並べ替えだけは、今の画面と同じく押すとすぐ）。決まりは model::listcond・model::vfilter。

use super::dfilter::{self, DfAct, Host, Typed, VfAct};
use super::list::ListView;
use crate::memo;
use crate::model::list::{Col, Sort};
use crate::model::listcond::{self as lc, Chip};
use crate::model::tabs;
use crate::model::vfilter::{Answer, OfList, Owner, PopIn, PopView};
use crate::probe::{self, Row};
use crate::theme::{pal, u};
use crate::widgets::{ghost_btn, hex, line, link_btn, pop_box, text_w};
use gpui::prelude::*;
use gpui::{
    anchored, deferred, div, point, px, AnyElement, Context, Div, Entity, FontWeight, MouseButton, MouseDownEvent, Pixels, Point, Window,
};
use gpui_component::input::{InputEvent, InputState};
use gpui_component::tooltip::Tooltip;
use serde_json::Value;

type Cx<'a> = Context<'a, ListView>;

/// その名の押す物の上を押したか（面を開いたボタンをもう一度押したときに、外を押した扱いで閉じてから開き直さない）。
pub(super) fn pressed(name: &str, e: &MouseDownEvent, cx: &gpui::App) -> bool {
    cx.try_global::<probe::Probes>().and_then(|p| p.0.get(name)).is_some_and(|b| b.contains(&e.position))
}

/// 見出しの下の、列ごとの ▾ の段の高さ。
pub(super) const FROW: f32 = 22.;
/// ▾ の段の地（見出しと中身の間）
const FBG: u32 = 0xe9eff3;
const FBG_ON: u32 = 0xdde7ee;
/// 条件の札 1 枚の幅の上限と、札の間
const CHIP: f32 = 240.;
const GAP: f32 = 6.;

/// 絞り込みでしている事。
pub struct Cond {
    pub fs: Vec<Value>,
    /// 日付と読める列（一覧の答えの dateColumns）
    pub dates: Vec<String>,
    pop: Option<(PopIn, Point<Pixels>)>,
    /// 条件の並びの面を開いているか・外すかを確かめている固定の条件
    menu: bool,
    sure: Option<usize>,
    /// 外を押して閉じた列と、その押した所（▾ をもう一度押したときに、閉じるだけにする）
    shut: Option<(String, Point<Pixels>)>,
    again: bool,
    search: Entity<InputState>,
    cv: [Entity<InputState>; 2],
}

impl Cond {
    pub fn new(window: &mut Window, cx: &mut Cx) -> Self {
        let mut make = |which: Option<usize>, hint: &'static str| {
            let st = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
            cx.subscribe_in(&st, window, move |me: &mut ListView, st, ev: &InputEvent, w, cx| match ev {
                InputEvent::Change => me.cond_typed(which, st.read(cx).value().to_string(), cx),
                InputEvent::PressEnter { .. } if me.cond.pop.as_ref().is_some_and(|p| p.0.view().ok) => me.vf_act(DfAct::PopOk, w, cx),
                _ => {}
            })
            .detach();
            st
        };
        let search = make(None, "値を検索（* ? も）");
        let cv = [make(Some(0), "値"), make(Some(1), "値")];
        Self { fs: Vec::new(), dates: Vec::new(), pop: None, menu: false, sure: None, shut: None, again: false, search, cv }
    }

    pub fn pop_view(&self) -> Option<PopView> {
        self.pop.as_ref().map(|p| p.0.view())
    }
}

impl Host for ListView {
    fn vf_act(&mut self, a: DfAct, window: &mut Window, cx: &mut Cx) {
        let Some((p, _)) = self.cond.pop.as_mut() else { return };
        match a {
            DfAct::PopOk => {
                let r = p.vf.result();
                return self.cond_apply(r, window, cx);
            }
            DfAct::PopClear => return self.cond_apply(Answer { picked: None, conds: Vec::new() }, window, cx),
            DfAct::PopCancel | DfAct::Close => return self.cond_close(window, cx),
            DfAct::Sort(dir) => {
                let column = p.column.clone();
                if let Some(l) = p.list.as_mut() {
                    l.sort = dir;
                }
                let sorts = if dir.is_empty() {
                    self.sorts.iter().filter(|s| s.column != column).cloned().collect()
                } else {
                    vec![Sort { column, desc: dir == "desc" }]
                };
                return self.set_sorts(sorts, cx);
            }
            DfAct::Sel(name) => p.sel = if p.sel.as_deref() == Some(name.as_str()) { None } else { Some(name) },
            DfAct::Pick(name, v) => {
                p.sel = None;
                if let Some(i) = name.strip_prefix("vf-op=").and_then(|i| i.parse::<usize>().ok()) {
                    p.vf.cond_op(i, &v);
                }
            }
            DfAct::Vf(_, a) => {
                let last = p.vf.conds.len();
                dfilter::press_vf(&mut p.vf, a.clone());
                // 条件を足したら、その値の欄へ（今の画面と同じ）
                let at = p.vf.conds.len();
                if matches!(a, VfAct::CTog | VfAct::CAdd) && at > last {
                    self.cond.cv[at - 1].update(cx, |s, cx| s.focus(window, cx));
                }
            }
            _ => {}
        }
        self.cond_sync(window, cx);
        cx.notify();
    }
}

impl ListView {
    /// この表の覚えた条件（いつも適用する条件も入れて）。
    pub(super) fn kept_conds(&self) -> Vec<Value> {
        lc::kept(&tabs::memo(&self.ui_state, lc::ACTIVE), &tabs::memo(&self.ui_state, lc::PRESETS), &self.scope())
    }

    /// 条件を替えて読み直す（表ごとに覚える）。
    pub(super) fn set_conds(&mut self, fs: Vec<Value>, cx: &mut Cx) {
        self.cond.fs = fs;
        self.cond.sure = None;
        let all = lc::keep(&tabs::memo(&self.ui_state, lc::ACTIVE), &self.scope(), &self.cond.fs);
        memo::set(cx, &mut self.ui_state, lc::ACTIVE, &all);
        self.reload(cx);
    }

    /// この列の絞り込みを外す（右クリックの面から）。
    pub(super) fn cond_drop(&mut self, column: &str, cx: &mut Cx) {
        self.head.menu = None;
        let fs = lc::replaced(&self.cond.fs, column, Vec::new());
        self.set_conds(fs, cx);
    }

    /// 条件をすべて外す（固定の物も。開き直すと戻る）。
    pub(super) fn drop_conds(&mut self, cx: &mut Cx) {
        self.work_drop();
        self.slicer_clear(cx);
        self.set_conds(Vec::new(), cx);
    }

    fn cond_sync(&mut self, window: &mut Window, cx: &mut Cx) {
        let (search, cv) = (self.cond.search.clone(), self.cond.cv.clone());
        dfilter::sync_fields(&search, &cv, self.cond.pop.as_ref().map(|p| &p.0.vf), window, cx);
    }

    fn cond_typed(&mut self, which: Option<usize>, text: String, cx: &mut Cx) {
        let Some((p, _)) = self.cond.pop.as_mut() else { return };
        if dfilter::type_vf(&mut p.vf, which, text) {
            cx.notify();
        }
    }

    pub(super) fn cond_close(&mut self, window: &mut Window, cx: &mut Cx) {
        if self.cond.pop.take().is_some() {
            window.focus(&self.focus, cx);
        }
        self.cond.menu = false;
        self.cond.sure = None;
        cx.notify();
    }

    /// 開いている面を閉じる（Esc）。閉じたら true。
    pub(super) fn cond_esc(&mut self, window: &mut Window, cx: &mut Cx) -> bool {
        if self.preset_esc(window, cx) {
            return true;
        }
        let on = self.cond.pop.is_some() || self.cond.menu;
        if on {
            self.cond_close(window, cx);
        }
        on
    }

    fn cond_apply(&mut self, r: Answer, window: &mut Window, cx: &mut Cx) {
        let Some((p, _)) = self.cond.pop.take() else { return };
        window.focus(&self.focus, cx);
        let add = p.answer(&r, &lc::round_key(&self.layout().value()["formats"][&p.column]));
        let fs = lc::replaced(&self.cond.fs, &p.column, add);
        self.set_conds(fs, cx);
    }

    /// 列の値で絞る面を、at の下に開く。値の候補は、ほかの列の条件と検索に当たる行で数える。
    pub(super) fn cond_open(&mut self, column: &str, at: Point<Pixels>, window: &mut Window, cx: &mut Cx) {
        let layout = self.layout();
        let mine = lc::of(&self.cond.fs, column);
        let mut p = PopIn::open(Owner::List, column, self.cond.dates.iter().any(|c| c == column), &Value::Array(mine));
        p.label = layout.label(column).to_string();
        let sort = self.sorts.iter().find(|s| s.column == column).map_or("", |s| if s.desc { "desc" } else { "asc" });
        let fixed = self.cond.fs.iter().filter(|f| f["column"] == column && lc::locked(f)).map(lc::words);
        p.list = Some(OfList { sort, locked: fixed.collect::<Vec<_>>().join("・") });
        // 計算列は、式が使う元の列の値の組で数える（比べ方の条件は、サーバーが式を持たないので出さない）
        let made = layout.made(column, &self.raw);
        let uses = if made { self.made.ask(column) } else { Ok(String::new()) };
        if made {
            p.vf.no_ops = true;
            p.made = Some(Default::default());
            p.vf.err = uses.clone().err().unwrap_or_default();
        }
        self.cond.pop = Some((p, at));
        self.cond.menu = false;
        self.head.menu = None;
        self.cond_sync(window, cx);
        self.cond.search.update(cx, |s, cx| s.focus(window, cx));
        let Ok(uses) = uses else { return cx.notify() };
        let (key, but) = (lc::round_key(&layout.value()["formats"][column]), self.sent_all(column, ""));
        let which = if made { ("columns", uses.as_str()) } else { ("column", column) };
        let key = if made { "" } else { &key };
        let given = [("table", self.table.as_str()), which, ("key", key), ("search", &self.search), ("filters", &but)];
        let q = crate::api::q(&given.into_iter().filter(|x| !x.1.is_empty()).collect::<Vec<_>>());
        let task = self.call(cx, "GET", "/slicer", q);
        let want = column.to_string();
        cx.spawn(async move |this, cx| {
            let got = task.await;
            let _ = this.update(cx, |me, cx| {
                let combos = got.as_ref().ok().filter(|_| made).map(|d| me.made.combos(&me.layout(), &want, d));
                let Some((p, _)) = me.cond.pop.as_mut().filter(|p| p.0.column == want) else { return };
                match got {
                    Ok(d) if d["error"].is_null() => {
                        let (values, more) = combos.as_ref().map_or_else(|| lc::values_of(&d), lc::made_values);
                        p.made = combos;
                        (p.vf.values, p.vf.more) = (Some(values), more);
                        // 数えている間に打った検索は、届いた値から選び直す
                        let typed = p.vf.search.clone();
                        p.vf.set_search(&typed);
                    }
                    Ok(d) => p.vf.err = d["error"].as_str().unwrap_or("値を読めませんでした").to_string(),
                    Err(e) => p.vf.err = e,
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// 見出しの下の、その列の左の端（面を出す所）。
    pub(super) fn cond_at(&self, key: &str) -> Point<Pixels> {
        let b = self.scroll.bounds();
        let i = self.cols.iter().position(|c| c.key == key).unwrap_or(0);
        let before = self.cols[..i].iter().map(|c| c.width).sum::<f32>() * self.big();
        let x = if i < self.still() { before } else { before + self.scroll.offset().x.as_f32() };
        point(b.left() + px(x.clamp(0., (b.size.width.as_f32() - 40.).max(0.))), b.top() + px(2.))
    }

    /// 見出しの下の ▾（絞っている列は、何で絞っているかの短い字も）。
    pub(super) fn cond_cell(&self, c: &Col, window: &Window, cx: &mut Cx) -> gpui::Stateful<Div> {
        let (words, fixed) = (lc::short(&self.cond.fs, &c.key), lc::fixed(&self.cond.fs, &c.key));
        let sliced = self.sliced(&c.key);
        let on = !words.is_empty() || !fixed.is_empty() || sliced.is_some();
        let open = self.cond.pop.as_ref().is_some_and(|p| p.0.column == c.key);
        let (bg, ink) = if on { (pal::LL_PALE, pal::LL_TEAL_DARK) } else { (FBG, pal::H_META) };
        let (key, press) = (c.key.clone(), c.key.clone());
        let by = sliced.as_ref().map(|s| format!("スライサーで絞り込んでいます: {}", s[0]));
        let tip = if words.is_empty() && fixed.is_empty() && on {
            format!("{}\n押すと、さらに条件を足せます", by.unwrap_or_default())
        } else if on {
            let by = by.map(|t| format!("\n{t}")).unwrap_or_default();
            let lock = if fixed.is_empty() { String::new() } else { format!("\n固定（いつも適用）: {fixed}") };
            format!("この列で絞り込んでいます: {words}{lock}{by}\n押すと直せます")
        } else {
            "押すと、値を選んで絞れます（条件・並べ替えも）".to_string()
        };
        // 幅に入り切らない字は、切れた端を見せずに短く言い替える（中身は札と説明で）
        let fits = |t: &str| text_w(window, t, 12., true) <= c.width - 23.;
        // スライサーだけで絞っている列は、スライサーの印と字
        let mine = sliced.filter(|_| words.is_empty() && fixed.is_empty());
        // 印と一緒では入らない狭い列は、印を出さずに字を読めるように出す（何で絞ったかは説明に書く）
        let room = |t: &String| text_w(window, t, 12., true) <= c.width - 37.;
        let icon = mine.as_ref().is_some_and(|m| room(&m[0]) || !fits(&m[0]) && m.iter().any(room));
        let icon = icon.then(|| crate::widgets::path_icon(super::listslicer::ICON, 11., hex(pal::LL_TEAL_DARK)));
        let seen = if let Some(m) = mine {
            if icon.is_some() {
                m.into_iter().find(room).unwrap_or_default()
            } else {
                m.into_iter().find(|t| fits(t)).unwrap_or_else(|| "絞込".to_string())
            }
        } else if words.is_empty() && on {
            "固定".to_string()
        } else if fits(&words) {
            words.clone()
        } else {
            lc::brief(&self.cond.fs, &c.key).into_iter().find(|t| fits(t)).unwrap_or_else(|| "絞込".to_string())
        };
        // 式の列の札（絞り込みの字と一緒に入るときだけ。入らない列は見出しの説明で分かる）
        let fx =
            self.made.over(&c.key).filter(|_| !on || text_w(window, &seen, 12., true) <= c.width - if icon.is_some() { 58. } else { 44. });
        let mark = div().flex_none().text_size(u(10.)).child(if open { "▴" } else { "▾" });
        div()
            .id(gpui::ElementId::Name(format!("lf-{key}").into()))
            .flex()
            .flex_none()
            .items_center()
            .justify_end()
            .gap(u(3.))
            .w(u(c.width))
            .h(u(FROW))
            .pl(u(5.))
            .pr(u(4.))
            .bg(hex(if open { pal::LL_PALE } else { bg }))
            .border_r_1()
            .border_b_1()
            .border_color(hex(if on || open { pal::H_XFER } else { pal::LINE }))
            .text_color(hex(ink))
            .text_size(u(12.))
            .cursor_pointer()
            .hover(move |s| s.bg(hex(if on { pal::LL_PALE } else { FBG_ON })))
            .children(fx.map(crate::widgets::fx_tag))
            .when(!on, |d| d.child(div().flex_1()))
            .children(icon)
            .when(on, |d| d.child(line(seen.clone()).flex_1().font_weight(FontWeight::BOLD)))
            .child(mark)
            .tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |me, e: &MouseDownEvent, _, _| {
                    me.cond.again = me.cond.shut.take().is_some_and(|s| s.0 == press && s.1 == e.position);
                }),
            )
            .on_click(cx.listener(move |me, _, w, cx| {
                if std::mem::take(&mut me.cond.again) {
                    return;
                }
                let at = me.cond_at(&key);
                me.cond_open(&key, at, w, cx);
            }))
    }

    /// 条件の札（列の見出しと条件の字。押すと直す・× で外す）。
    fn chip(&self, i: usize, c: &Chip, wide: bool, cx: &mut Cx) -> Div {
        let sure = self.cond.sure == Some(i);
        let sliced = i >= self.cond.fs.len();
        let (bg, edge) = if c.locked { (pal::AMBER_PALE, pal::AMBER_LINE) } else { (pal::LL_PALE, pal::H_XFER) };
        let (pre, key) = (if wide { "cond" } else { "chip" }, c.column.clone());
        let tip = format!(
            "{} {}{}",
            c.label,
            c.words,
            if c.locked {
                "\nいつも適用（固定）の条件です"
            } else if c.column == super::listwork::PICK {
                "\n右の表で押した日・直だけを出しています"
            } else if sliced {
                "\nスライサーで選んでいます"
            } else {
                "\n押すと直せます"
            }
        );
        let body = div()
            .id((if wide { "ll-cond" } else { "ll-chip" }, i))
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(u(5.))
            .when(c.locked, |d| d.child(div().flex_none().text_color(hex(pal::AMBER_INK)).font_weight(FontWeight::BOLD).child("固定")))
            .child(line(c.label.clone()).flex_none().max_w(u(if wide { 180. } else { 110. })).text_color(hex(pal::MUTED)))
            .child(line(c.words.clone()).flex_1().font_weight(FontWeight::BOLD).text_color(hex(pal::LL_TEAL_DARK)))
            .tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx))
            .when(!c.locked && !sliced, |d| {
                d.cursor_pointer().on_click(cx.listener(move |me, e: &gpui::ClickEvent, w, cx| {
                    let at = point(e.position().x - px(30.), e.position().y + px(18.));
                    me.cond_open(&key, at, w, cx);
                }))
            });
        let word = if sure { "外す" } else { "×" };
        let (locked, col) = (c.locked, c.column.clone());
        let x = div()
            .id((if wide { "ll-condx" } else { "ll-chipx" }, i))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .h(u(22.))
            .min_w(u(22.))
            .px(u(if sure { 6. } else { 0. }))
            .rounded(u(6.))
            .cursor_pointer()
            .text_color(hex(if sure { pal::DANGER } else { pal::MUTED }))
            .when(sure, |d| d.font_weight(FontWeight::BOLD))
            .hover(|s| s.bg(hex(pal::DANGER_BG)).text_color(hex(pal::DANGER)))
            .child(word)
            .on_click(cx.listener(move |me, _, _, cx| {
                // 固定の条件は、もう 1 回押して外す（開き直すと戻る）
                if locked && me.cond.sure != Some(i) {
                    (me.cond.sure, me.cond.menu) = (Some(i), true);
                    return cx.notify();
                }
                if col == super::listwork::PICK {
                    return me.work_unpick(cx);
                }
                if sliced {
                    return me.fix_card(&col, |c, _| crate::model::listslicer::cleared(c), cx);
                }
                let mut fs = me.cond.fs.clone();
                if i < fs.len() {
                    fs.remove(i);
                }
                me.set_conds(fs, cx);
            }));
        let n = i.to_string();
        let mut d = Row::new(div().flex().flex_none().items_center().gap(u(4.)).h(u(28.)).pl(u(10.)).pr(u(3.)).rounded(u(999.)))
            .child(body, Some(probe::id(pre, Some(&n))));
        if wide && !locked && !sliced {
            let (star, name) = self.star(i, cx);
            d = d.child(star, name);
        }
        d.child(x, Some(probe::id(&format!("{pre}x"), Some(&n)))).done().border_1().border_color(hex(edge)).bg(hex(bg)).text_size(u(12.5))
    }

    /// 帯に並べる札: 条件の後ろに、スライサーの選び（番号は条件の数から続く）。
    fn all_chips(&self) -> Vec<Chip> {
        let mut all = self.cond_chips();
        all.extend(self.slicer_words().into_iter().map(|(column, label, words)| Chip { column, label, words, locked: false }));
        all.extend(self.work_chip());
        all
    }

    pub(super) fn cond_chips(&self) -> Vec<Chip> {
        let l = self.layout();
        lc::chips(&self.cond.fs, |c| l.label(c).to_string())
    }

    /// 検索の段の右: 「条件 n ▾」（一覧と、まとめて外す）と、入るだけの札・入らない数。
    pub(super) fn cond_bar(&self, room: f32, window: &mut Window, cx: &mut Cx) -> Div {
        let all = self.all_chips();
        let (preset, taken) = self.preset_bar(window, cx);
        let room = room - taken - GAP;
        let mut d = Row::new(div().relative().flex().flex_1().min_w_0().items_center().gap(u(GAP)).pl(u(12.))).child(preset, None);
        if all.is_empty() {
            // 集計表には見出しの下の ▾ が無いので、絞れる所を言う
            let mut says = if self.pivoting() {
                vec!["条件は、［一覧］の見出しの下の ▾ か、右の［スライサー］で付けます"]
            } else {
                vec!["見出しの下の ▾ から、値や条件で絞れます", "行をダブルクリックするとカード"]
            };
            if !self.pivoting() && !self.lot.is_empty() {
                says.push("ロット番号を押すと計算へ取り込み");
            }
            // 知らせが横に出て狭いときは、後ろの文から外す（途中で「…」に切らない）
            while !says.is_empty() && text_w(window, &says.join(" ・ "), 12.5, false) > room {
                says.pop();
            }
            let say = says.join(" ・ ");
            let tip = line(say).text_size(u(12.5)).text_color(hex(pal::MUTED));
            return d.child(tip, None).done();
        }
        let wide = |c: &Chip, window: &mut Window| {
            let fixed = if c.locked { 31. } else { 0. };
            let label = text_w(window, &c.label, 12.5, false).min(110.);
            (label + text_w(window, &c.words, 12.5, true) + fixed + 48.).ceil().min(CHIP)
        };
        let widths: Vec<f32> = all.iter().map(|c| wide(c, window)).collect();
        let n = lc::fit(&widths, GAP, room - 190.);
        let count = div().flex_none().px(u(7.)).rounded(u(999.)).bg(hex(pal::H_XFER)).text_color(hex(pal::SURFACE)).text_size(u(12.));
        let count = count.child(all.len().to_string());
        let b =
            ghost_btn("条件").gap(u(6.)).child(count).child("▾").id("ll-conds").cursor_pointer().on_click(cx.listener(|me, _, _, cx| {
                me.cond.menu = !me.cond.menu;
                me.cond.sure = None;
                cx.notify();
            }));
        let b = b.tooltip(|w, cx| Tooltip::new("効いている条件の一覧（まとめて外すのもここ）").build(w, cx));
        let hold = Row::new(div().relative().flex_none()).child(b, Some("llCondBtn".into())).done().children(self.cond_menu(&all, cx));
        d = d.child(hold, None);
        for (i, (c, w)) in all.iter().zip(&widths).take(n).enumerate() {
            d = d.child(self.chip(i, c, false, cx).w(u(*w)), None);
        }
        if n < all.len() {
            let more = link_btn(format!("ほか {}", all.len() - n)).id("ll-condmore").cursor_pointer();
            let more = more.on_click(cx.listener(|me, _, _, cx| {
                me.cond.menu = true;
                cx.notify();
            }));
            d = d.child(more, Some("llCondMore".into()));
        }
        d.done()
    }

    /// 効いている条件の並び（ボタンのすぐ下）。
    fn cond_menu(&self, all: &[Chip], cx: &mut Cx) -> Option<AnyElement> {
        if !self.cond.menu {
            return None;
        }
        let mut list = div().flex().flex_col().gap(u(4.));
        for (i, c) in all.iter().enumerate() {
            list = list.child(self.chip(i, c, true, cx));
        }
        let head =
            div().flex().items_baseline().gap(u(8.)).child(line(format!("効いている条件 {} つ", all.len())).font_weight(FontWeight::BOLD));
        let head = head.child(line("すべてに当たる行だけを出しています").text_size(u(12.)).text_color(hex(pal::MUTED)));
        let fixed = all.iter().any(|c| c.locked);
        let mut b = pop_box(460.).child(head).child(div().id("ll-condlist").max_h(u(320.)).overflow_y_scroll().child(list));
        if fixed {
            let t = "「固定」は、この表を開くたびに入る条件です。外しても、開き直すと戻ります";
            b = b.child(div().text_size(u(12.)).text_color(hex(pal::AMBER_INK)).child(t));
        }
        if all.iter().any(|c| !c.locked) {
            let words = if fixed { "固定のほかをすべて外す" } else { "条件をすべて外す" };
            let off = link_btn(words).id("ll-condoff").cursor_pointer().on_click(cx.listener(|me, _, _, cx| {
                let left = me.cond.fs.iter().filter(|f| lc::locked(f)).cloned().collect();
                me.cond.menu = false;
                me.work_drop();
                me.slicer_clear(cx);
                me.set_conds(left, cx);
            }));
            let hint = line("☆ 登録すると「プリセット」で切り替えられます").flex_1().text_size(u(12.)).text_color(hex(pal::MUTED));
            b = b.child(
                Row::new(div().flex().items_center().gap(u(12.))).child(hint, None).child(off, Some("llClearFilters".into())).done(),
            );
        }
        let close = cx.listener(|me, e: &MouseDownEvent, _, cx| {
            if !pressed("llCondBtn", e, cx) {
                (me.cond.menu, me.cond.sure) = (false, None);
                cx.notify();
            }
        });
        let body = b.id("ll-condmenu").occlude().on_mouse_down_out(close);
        let at = anchored().snap_to_window_with_margin(px(8.)).child(body);
        Some(div().absolute().left_0().top(u(34.)).child(deferred(at).with_priority(2)).into_any_element())
    }

    /// 浮かぶ「値で絞る」の面。
    pub(super) fn cond_pop(&self, window: &Window, cx: &mut Cx) -> Option<AnyElement> {
        let (p, at) = self.cond.pop.as_ref()?;
        let focused = |s: &Entity<InputState>| gpui::Focusable::focus_handle(s.read(cx), cx).is_focused(window);
        let now = [&self.cond.search, &self.cond.cv[0], &self.cond.cv[1]].into_iter().find(|s| focused(s)).map(|s| s.entity_id());
        let f = Typed { search: &self.cond.search, cv: &self.cond.cv, focused: now };
        // 下に入り切らなければ、まず値の並びを縮め、それでも足りなければ上へずらす（今の画面と同じ 460 まで）
        let win = window.viewport_size().height.as_f32();
        let high = (win - at.y.as_f32()).max(476.).min(win);
        let close = cx.listener(|me, e: &MouseDownEvent, w, cx| {
            // 比べ方の並びを浮かべている間は、並びだけが閉じる
            if me.cond.pop.as_ref().is_some_and(|p| p.0.sel.is_some()) {
                return;
            }
            me.cond.shut = me.cond.pop.as_ref().map(|p| (p.0.column.clone(), e.position));
            me.cond_close(w, cx)
        });
        let body = dfilter::vf_pop(&p.view(), &f, high, cx).id("ll-vfpop").occlude().on_mouse_down_out(close);
        let at = anchored().position(*at).snap_to_window_with_margin(px(8.)).child(body);
        Some(deferred(at).with_priority(2).into_any_element())
    }
}

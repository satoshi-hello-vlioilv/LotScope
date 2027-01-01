//! スケジュール（段 G5-3）だけの所: 設備の札の中身・表の上の段（主の数・押して絞る札・時刻）・HOT コイル作業順の図と釜番の札・行の区分の色。
//! 決まりは `model::sched`、札を描く所は `view::srcbar`、設備を替える所は `view::equipbar`（実績と同じ）。

use super::list::ListView;
use crate::api::api;
use crate::memo;
use crate::model::sched::{self, Band, Chip, Flow, Hot, Kind, Look, Meta, Pick, Strip};
use crate::model::source::{self, Bar};
use crate::model::tabs;
use crate::probe::{self, Row};
use crate::theme::{fs, pal, u, zoom, GAP};
use crate::widgets::{alpha, hex, line, text_w};
use gpui::prelude::FluentBuilder;
use gpui::prelude::*;
use gpui::{div, px, relative, AnyElement, Context, Div, FontWeight, SharedString, Window};
use gpui_component::tooltip::Tooltip;
use serde_json::Value;
use std::ops::Range;
use std::rc::Rc;

type Cx<'a> = Context<'a, ListView>;

/// 行の区分の色（地・字・左の帯）。設備停止＝赤・点検＝黄・次の工程も自分の設備＝茶の字
const STOP: (u32, u32, u32) = (0xfdecec, 0x8a1c13, 0xb42318);
const INSPECT: (u32, u32, u32) = (0xfff4c2, 0x6b4e00, 0xc99400);
const OWN: u32 = 0x8a5300;
/// 日付の境の線
pub(super) const DAY: u32 = 0x9aa5b1;
const GRID_DAY: u32 = 0x94a3b8;
const NOW: u32 = 0xdc2626;
const BAND_INK: u32 = 0x1f2937;
/// 上の段の余白・行の間・札の高さ
const PAD: f32 = 7.;
const SPACE: f32 = 6.;
const CHIP: f32 = 26.;
const WORDS: f32 = 18.;
/// 図: 設備の名の幅・帯の高さ・設備の間・目盛りの高さ・帯の上の字 1 段の高さ
const NAME: f32 = 64.;
const TRACK: f32 = 22.;
const LANE: f32 = 6.;
const AXIS: f32 = 16.;
const TAG: f32 = 13.;
const ALL: &str = "__all";
/// この高さに届かない窓では、抜き出し方の文を畳む
const LOW: f32 = 800.;

/// スケジュールの状態（ほかの元では使わない）。
#[derive(Default)]
pub(super) struct Sched {
    meta: Option<Meta>,
    /// 設備を読めなかった訳
    err: String,
    pick: Pick,
    /// 一覧の答えの schedule
    d: Value,
    /// HOT コイル作業順の全部の行（札と図は、絞り込む前の全部で）と、その版
    all: Vec<Value>,
    all_of: Option<f64>,
    strip: Option<Rc<Strip>>,
    /// 上の段の高さと、図の帯に入らない字の置き場（設備ごと）
    pub(super) high: f32,
    tags: Vec<Vec<Option<usize>>>,
    /// 窓が低い（抜き出し方の文を畳んで、一覧の行を 1 つでも多く見せる）
    short: bool,
    /// 低い窓で集計表を見ている間は、図を畳む（表とグラフが下へはみ出す）
    fold: bool,
    /// 釜番の札の並び（段ごと）
    lines: Vec<Vec<usize>>,
}

impl Sched {
    pub(super) fn picked(&self) -> bool {
        self.pick != Pick::default()
    }
}

/// 突き合わせに見せる値。
#[derive(serde::Serialize)]
pub struct Vm {
    pub strip: Option<Strip>,
    /// 見えている行の区分の色（行の番号・色・上に日付の境があるか）
    pub kinds: Vec<(usize, Option<Kind>, bool)>,
}

fn small(t: impl Into<SharedString>) -> Div {
    div().flex_none().whitespace_nowrap().text_size(u(fs::SM)).text_color(hex(pal::MUTED)).child(t.into())
}

fn label(t: &'static str) -> Div {
    small(t).text_size(u(fs::XS)).font_weight(FontWeight::EXTRA_BOLD)
}

fn dot(c: u32, size: f32) -> Div {
    div().flex_none().size(u(size)).rounded(u(999.)).bg(hex(c))
}

fn tip<E: StatefulInteractiveElement + FluentBuilder>(d: E, words: &str) -> E {
    let words = words.to_string();
    d.when(!words.is_empty(), |d| d.tooltip(move |w, cx| Tooltip::new(words.clone()).build(w, cx)))
}

/// 折り返して何行になるか。
fn lines_of(t: &str, w: f32, window: &Window) -> f32 {
    (text_w(window, t, fs::SM, false) / (w - 4.)).ceil().max(1.)
}

/// 札の幅。
fn chip_w(c: &Chip, window: &Window) -> f32 {
    let part = |t: &str, size: f32, bold: bool| if t.is_empty() { 0. } else { text_w(window, t, size, bold) + 5. };
    20. + part(&c.text, fs::SM, false) + part(&c.count, fs::MD, true) + part(&c.small, fs::XS, false) + c.dot.map_or(0., |_| 15.)
}

impl ListView {
    pub(super) fn sched_name(&self, key: &str) -> Option<String> {
        self.sched.meta.as_ref()?.get(key).map(|e| e.name.clone())
    }

    /// 設備の札（読むまでは None）。
    pub(super) fn sched_bar(&self) -> Option<Bar> {
        let m = self.sched.meta.as_ref()?;
        let chip = |e: &sched::Equip| source::Chip {
            screen: e.key.clone(),
            name: e.name.clone(),
            tip: e.tip.clone(),
            on: e.key == self.src.equip.0,
            off: false,
            stale: false,
            dot: (e.key != sched::HOT).then(|| sched::eq_color(&e.key, &m.hot)),
        };
        let group = match &self.bar.vm {
            Some(Bar::Group(all)) => all.clone(),
            _ => Vec::new(),
        };
        let url = m.get(&self.src.equip.0).map(|e| e.url.clone()).unwrap_or_default();
        Some(Bar::Sched { chips: m.list.iter().map(chip).collect(), auto: format!("自動更新 {} 秒", m.auto), url, group })
    }

    /// 設備を読み、開く設備を決めて、一覧を引く。
    pub(super) fn sched_load(&mut self, cx: &mut Cx) {
        self.busy = true;
        let task = api(cx).get(cx, "/api/schedule", String::new());
        cx.spawn(async move |this, cx| {
            let got = task.await;
            let _ = this.update(cx, |me, cx| {
                let first = me.sched.meta.is_none();
                me.sched.err = match &got {
                    Ok(d) => d["error"].as_str().unwrap_or("").into(),
                    Err(e) => e.clone(),
                };
                let new = Meta::take(got.as_ref().unwrap_or(&Value::Null));
                if me.src.equip.0.is_empty() {
                    me.src.equip.0 = tabs::memo(&me.ui_state, sched::LAST).as_str().unwrap_or("").into();
                }
                let next = new.next(&me.src.equip.0);
                me.sched.meta = Some(new);
                if first || next != me.src.equip.0 {
                    me.turn_equip(&next, cx);
                }
                me.reload(cx);
            });
        })
        .detach();
        cx.notify();
    }

    /// 設備を替えた: 札の選びと、上の段を忘れる。
    pub(super) fn sched_clear(&mut self) {
        let Sched { meta, err, .. } = std::mem::take(&mut self.sched);
        self.sched = Sched { meta, err, ..Sched::default() };
    }

    /// 表の所の案内の字（設備を選べない）。
    pub(super) fn sched_note(&self) -> Option<String> {
        if !self.no_equip() {
            return None;
        }
        if self.sched.meta.is_none() {
            return Some("設備を読んでいます…".into());
        }
        let why = if self.sched.err.is_empty() { "設備がまだありません。".to_string() } else { self.sched.err.clone() };
        Some(format!("スケジュールの設備を選べません。{why}"))
    }

    /// 設備を読み終えたか。
    pub(super) fn sched_waits(&self) -> bool {
        self.src.sched && self.sched.meta.is_none()
    }

    /// 札で選んだ区分・釜番・設備の条件。
    pub(super) fn sched_conds(&self) -> Vec<Value> {
        if self.src.sched {
            self.sched.pick.conds(self.is_hot(), &self.sched.d)
        } else {
            Vec::new()
        }
    }

    /// 札で選んだ物を外す。
    pub(super) fn sched_unpick(&mut self) {
        self.sched.pick = Pick::default();
        self.sched_make();
    }

    fn is_hot(&self) -> bool {
        self.src.equip.0 == sched::HOT
    }

    fn flow_on(&self) -> bool {
        tabs::memo(&self.ui_state, sched::FLOW) != Value::Bool(false)
    }

    /// 新しい予定を取り込んだら、押さなくても出し直す（いまの所のまま）。
    pub(super) fn sched_fresh(&mut self, cx: &mut Cx) {
        let new = self.source["copiedAt"].as_f64();
        if self.src.sched && !self.busy && new.zip(self.loaded).is_some_and(|(n, l)| n > l + 0.5) {
            self.stay = true;
            self.reload(cx);
        }
    }

    /// 一覧の 1 ページ目が届いた。
    pub(super) fn sched_take(&mut self, d: Value, cx: &mut Cx) {
        if !self.src.sched {
            return;
        }
        self.sched.d = d;
        if !self.is_hot() || self.sched.all_of == self.loaded && self.sched.strip.is_some() {
            return self.sched_make();
        }
        let of = self.loaded;
        let task = self.call(cx, "GET", "", crate::api::q(&[("page_size", "2000")]));
        cx.spawn(async move |this, cx| {
            let got = task.await;
            let _ = this.update(cx, |me, cx| {
                if !me.is_hot() || me.loaded != of {
                    return;
                }
                let mut d = match got {
                    Ok(d) if d["error"].is_null() => d,
                    other => {
                        let words = other.map_or_else(|e| e, |d| d["error"].as_str().unwrap_or("").to_string());
                        me.say = format!("HOT コイル作業順を読めませんでした: {words}");
                        return cx.notify();
                    }
                };
                let mut all = match d["rows"].take() {
                    Value::Array(a) => a,
                    _ => Vec::new(),
                };
                all.sort_by(|a, b| a["HOT順"].as_f64().unwrap_or(0.).total_cmp(&b["HOT順"].as_f64().unwrap_or(0.)));
                (me.sched.all, me.sched.all_of) = (all, of);
                me.sched_make();
                cx.notify();
            });
        })
        .detach();
    }

    /// 上の段を組み直す。
    fn sched_make(&mut self) {
        if !self.src.sched || self.sched.d.is_null() {
            return;
        }
        let s = &self.sched;
        let strip = if self.is_hot() {
            sched::hot(&s.d, &s.all, &s.pick, self.flow_on(), chrono::Local::now().naive_local())
        } else {
            sched::line(&s.d, &s.pick)
        };
        self.sched.strip = Some(Rc::new(strip));
    }

    pub(super) fn sched_vm(&self, seen: &Range<usize>) -> Option<Vm> {
        let shape = &self.group.shape;
        let row = |i: usize| {
            let e = shape.entry(i);
            let r = self.pages.row(e.row).filter(|_| e.head.is_none())?;
            Some((i, sched::kind(r), e.row > 0 && self.sched_turns(e.row, r)))
        };
        self.src.sched.then(|| Vm { strip: self.sched.strip.as_deref().cloned(), kinds: seen.clone().filter_map(row).collect() })
    }

    /// 行の区分の色（字・地・左の帯）。
    pub(super) fn sched_row(&self, r: &Value) -> Option<(u32, Option<u32>, Option<u32>)> {
        let kind = sched::kind(r).filter(|_| self.src.sched)?;
        let all = |c: (u32, u32, u32)| (c.1, Some(c.0), Some(c.2));
        Some(match kind {
            Kind::Stop => all(STOP),
            Kind::Inspect => all(INSPECT),
            Kind::Own => (OWN, None, None),
        })
    }

    /// 上の行と日付が替わるか（時刻の順に並んでいるときだけ）。
    pub(super) fn sched_turns(&self, row: usize, r: &Value) -> bool {
        self.src.sched
            && sched::timed(self.order().first().map(|s| (s.column.as_str(), s.desc)))
            && self.pages.row(row - 1).is_some_and(|p| sched::day_turns(p, r))
    }

    /// 上の段の高さと、図の帯の字の置き場を決める（窓の幅が替わると、折り返しが替わる）。
    pub(super) fn sched_measure(&mut self, win: (f32, f32), window: &Window) {
        (self.sched.high, self.sched.short) = (0., win.1 < LOW);
        self.sched.fold = self.sched.short && self.pivoting();
        let win = win.0;
        let Some(s) = self.sched.strip.clone() else { return };
        let room = win - 2. * GAP - 32.;
        let mut parts = vec![CHIP];
        if let Some(h) = &s.hot {
            // 1 段に入らない幅でも、抜き出し方を畳む（除いた件数の文の途中で折らない）
            self.sched.short |= lines_of(&self.sched_said(h).concat(), room, window) > 1.;
            parts.push(WORDS * lines_of(&self.sched_said(h).concat(), room, window));
            let track = room - 22. - NAME;
            let place = |bands: &[Band]| {
                let one = |b: &Band| {
                    let (w, text) = (b.width as f32 * track - 1., text_w(window, &b.text, fs::XS, false));
                    ((b.place + b.width / 2.) as f32 * track, text, text + 6. <= w)
                };
                sched::tags(&bands.iter().map(one).collect::<Vec<_>>())
            };
            let flow = h.flow.as_ref().filter(|_| !self.sched.fold);
            let lanes = flow.iter().flat_map(|f| &f.lanes);
            self.sched.tags = lanes.map(|l| place(&l.bands)).collect();
            let lanes: f32 = self.sched.tags.iter().map(|t| lane_h(t)).sum();
            let drawn = match flow {
                None => 0.,
                Some(f) if f.lanes.is_empty() => 4. + WORDS,
                Some(_) => 4. + AXIS + lanes,
            };
            parts.push(16. + CHIP + drawn);
            // 釜番の札は、入る分ずつ段に分ける
            let head = text_w(window, "釜番", fs::XS, true) + SPACE;
            let (mut lines, mut x) = (vec![Vec::new()], head);
            for (i, c) in h.kama.iter().enumerate() {
                let w = chip_w(c, window) + SPACE;
                if x + w > room && x > 0. {
                    lines.push(Vec::new());
                    x = 0.;
                }
                x += w;
                lines.last_mut().into_iter().for_each(|l: &mut Vec<usize>| l.push(i));
            }
            if !h.kama.is_empty() {
                parts.extend(lines.iter().map(|_| CHIP));
                self.sched.lines = lines;
            }
        }
        // 段の下の線と、検索の段との間
        self.sched.high = parts.iter().sum::<f32>() + SPACE * (parts.len() - 1) as f32 + 2. * PAD + 1.;
    }

    /// 札・帯を押した。
    fn sched_press(&mut self, turn: impl FnOnce(&mut Pick), cx: &mut Cx) {
        turn(&mut self.sched.pick);
        self.sched_make();
        self.reload(cx);
    }

    fn sched_flip(&mut self, cx: &mut Cx) {
        let on = !self.flow_on();
        memo::set(cx, &mut self.ui_state, sched::FLOW, &Value::Bool(on));
        self.sched_make();
        cx.notify();
    }

    fn sched_chip(&self, c: &Chip, id: SharedString, kama: bool, cx: &mut Cx) -> AnyElement {
        // 選んだ札は、色の付いた札も青い地（指を置いただけの札は枠だけが替わるので、見違えない）
        let (bg, edge, ink) = match c.look {
            Look::Inspect if c.on => (pal::INPUT_SOFT, pal::H_INPUT, INSPECT.1),
            Look::Stop if c.on => (pal::INPUT_SOFT, pal::H_INPUT, STOP.1),
            Look::Inspect => (INSPECT.0, pal::EDIT_LINE, INSPECT.1),
            Look::Stop => (STOP.0, pal::DANGER_LINE, STOP.1),
            Look::Empty => (pal::SURFACE, pal::LINE, pal::MUTED),
            _ if c.on => (pal::INPUT_SOFT, pal::H_INPUT, pal::INK),
            _ => (pal::SURFACE, pal::LINE, pal::INK),
        };
        let edge = if c.on { pal::H_INPUT } else { edge };
        let key = c.key.clone();
        let every = kama && c.text == "すべて";
        let press = cx.listener(move |me, _, _, cx| {
            me.sched_press(
                |p| match kama {
                    true => p.press_kama((!every).then_some(key.as_str())),
                    false => p.press(&key),
                },
                cx,
            )
        });
        let d = div().id(id).flex().flex_none().items_center().gap(u(5.)).h(u(CHIP)).px(u(9.)).rounded(u(999.)).whitespace_nowrap();
        // 色の付いた札を選んだときも、太い枠で分かる
        let thick = c.on && c.look != Look::Plain;
        let d = d
            .map(|d| if thick { d.border_2().px(u(8.)) } else { d.border_1() })
            .when(matches!(c.look, Look::Miss | Look::Empty), |d| d.border_dashed());
        let d = d.bg(hex(bg)).border_color(hex(edge)).text_color(hex(ink)).text_size(u(fs::SM)).cursor_pointer();
        let d = d.hover(|s| s.border_color(hex(pal::H_INPUT))).on_click(press);
        let faint = c.look == Look::Empty;
        let d = d.children(c.dot.map(|k| {
            // 釜番の淡い色は、縁が無いと白い札に溶ける
            let d = dot(k, if kama { 10. } else { 8. }).when(kama, |d| d.border_1().border_color(alpha(pal::INK, 0.35)));
            d.when(faint, |d| d.opacity(0.45))
        }));
        let d = d.child(c.text.clone());
        let d = d.when(!c.count.is_empty(), |d| {
            d.child(div().relative().top(u(-1.)).text_size(u(fs::MD)).font_weight(FontWeight::EXTRA_BOLD).child(c.count.clone()))
        });
        let soft = if c.look == Look::Stop { STOP.1 } else { pal::MUTED };
        let d = d.when(!c.small.is_empty(), |d| d.child(div().text_size(u(fs::XS)).text_color(hex(soft)).child(c.small.clone())));
        tip(d, &c.tip).into_any_element()
    }

    /// 表の上の段。
    pub(super) fn sched_strip(&self, window: &Window, cx: &mut Cx) -> Option<Div> {
        let s = self.sched.strip.clone()?;
        let lead = div().id("sd-lead").flex().flex_none().items_center().gap(u(6.)).h(u(22.)).pr(u(10.)).mr(u(4.)).border_r_1();
        let lead =
            lead.border_color(hex(pal::LINE)).child(div().text_size(u(fs::XL)).font_weight(FontWeight::EXTRA_BOLD).child(s.lead.0.clone()));
        let mut row = Row::new(div().flex().items_center().gap(u(SPACE)).h(u(CHIP)));
        row = row.child(tip(lead.child(small(s.lead.1.clone())), s.lead_tip), None).child(label(s.label), None);
        for c in &s.chips {
            let id = probe::id("sd-pick", Some(&c.key));
            row = row.child(self.sched_chip(c, id.clone(), false, cx), Some(id));
        }
        let mut meta = div().id("sd-meta").flex().flex_none().items_center().gap(u(5.));
        for (i, (k, v)) in s.meta.iter().enumerate() {
            let v = small(v.clone()).text_color(hex(pal::INK)).font_weight(FontWeight::BOLD);
            meta = meta.child(small(*k).when(i > 0, |d| d.ml(u(9.)))).child(v);
        }
        if s.down {
            meta = meta.child(small("届きません").text_color(hex(STOP.2)).font_weight(FontWeight::BOLD));
        }
        row = row.child(div().flex_1(), None).child(tip(meta, &s.meta_tip), Some("sd-meta".into()));
        let mut all = Row::new(div().flex().flex_col().flex_none().gap(u(SPACE)).mx(u(-16.)).mt(u(-12.)).mb(u(12.)).px(u(16.)).py(u(PAD)));
        all = all.child(row.done(), None);
        if let Some(h) = &s.hot {
            let words = div().id("sd-rule").text_size(u(fs::SM)).line_height(u(WORDS)).text_color(hex(pal::MUTED));
            // 除いた行・読めない列の知らせは、同じ文の続きに濃い茶で
            let said = self.sched_said(h);
            let (rule, all_words) = (said[0].len(), said.concat());
            let warn = gpui::HighlightStyle { color: Some(hex(pal::WARN_INK)), ..Default::default() };
            let mark = (rule < all_words.len()).then_some((rule..all_words.len(), warn));
            let words = words.child(gpui::StyledText::new(all_words).with_highlights(mark));
            let words = tip(words, if self.sched.short { &h.rule } else { "" });
            all = all.child(words, Some("sd-rule".into())).child(self.sched_flow(h, window, cx), None);
            for (i, l) in self.sched.lines.iter().enumerate().filter(|_| !h.kama.is_empty()) {
                let mut row = Row::new(div().flex().items_center().gap(u(SPACE)).h(u(CHIP)));
                if i == 0 {
                    row = row.child(label("釜番"), None);
                }
                for c in l.iter().filter_map(|i| h.kama.get(*i)) {
                    let id = probe::id("sd-kama", Some(if c.text == "すべて" { ALL } else { &c.key }));
                    row = row.child(self.sched_chip(c, id.clone(), true, cx), Some(id));
                }
                all = all.child(row.done(), None);
            }
        }
        let d = all.done().h(u(self.sched.high)).bg(hex(pal::SURFACE_2)).rounded_t(u(crate::theme::RADIUS));
        Some(d.border_b_1().border_color(hex(pal::LINE)))
    }

    /// 抜き出し方と、除いた行・読めない列の知らせ（低い窓・1 段に入らない幅では、抜き出し方は指を置くと出す）。
    fn sched_said(&self, h: &Hot) -> [String; 2] {
        let rule = if self.sched.short { "抜き出し方 ⓘ".to_string() } else { format!("抜き出し方: {}", h.rule) };
        [rule, if h.notes.is_empty() { String::new() } else { format!("　{}", h.notes.join("／")) }]
    }

    /// 作業の流れの図。
    fn sched_flow(&self, h: &Hot, window: &Window, cx: &mut Cx) -> Div {
        let on = h.flow.is_some();
        let fold = on && self.sched.fold;
        let text = if fold {
            "集計表・グラフを広く見せるため、いまは畳んでいます（［一覧］に戻ると出ます）。"
        } else {
            "帯の字は釜番、帯の長さは開始予定（前の行の完了予定）～完了予定。帯を押すとその釜番だけを出します。"
        };
        let btn = div().id("sd-flow").flex().flex_none().items_center().h(u(CHIP)).px(u(10.)).rounded(u(6.)).border_1();
        let btn = btn.border_color(hex(pal::LINE)).text_size(u(fs::SM)).text_color(hex(pal::H_INPUT)).cursor_pointer();
        let btn = btn.hover(|s| s.border_color(hex(pal::H_INPUT))).on_click(cx.listener(|me, _, _, cx| me.sched_flip(cx)));
        let head = Row::new(div().flex().items_center().gap(u(12.)).h(u(CHIP)))
            .child(small("作業の流れ").text_color(hex(pal::INK)).font_weight(FontWeight::BOLD), None)
            .child(line(text).flex_1().min_w_0().text_ellipsis().text_size(u(fs::SM)).text_color(hex(pal::MUTED)), None)
            .children((!fold).then(|| (btn.child(if on { "図を隠す" } else { "図を出す" }), Some("sd-flow".into()))));
        let mut d = Row::new(div().flex().flex_col().flex_none().px(u(10.)).pt(u(6.)).pb(u(8.)).rounded(u(8.)).border_1());
        d = d.child(head.done(), None);
        match h.flow.as_ref().filter(|_| !fold) {
            Some(f) if f.lanes.is_empty() => d = d.child(small("図に描ける予定がありません").mt(u(4.)), None),
            Some(f) => {
                d = d.child(axis(f, window), None);
                for (i, _) in f.lanes.iter().enumerate() {
                    d = d.child(self.sched_lane(f, i, window, cx), None);
                }
            }
            None => {}
        }
        d.done().bg(hex(pal::SURFACE)).border_color(hex(pal::LINE))
    }

    fn sched_lane(&self, f: &Flow, i: usize, window: &Window, cx: &mut Cx) -> Div {
        let lane = &f.lanes[i];
        let none = Vec::new();
        let tags = self.sched.tags.get(i).unwrap_or(&none);
        let name =
            div().flex().flex_none().items_center().gap(u(6.)).w(u(NAME)).h(u(TRACK)).text_size(u(fs::SM)).font_weight(FontWeight::BOLD);
        let name = name.child(dot(lane.color, 8.)).child(lane.eq.clone());
        let mut track = Row::new(div().relative().flex_1().h(u(TRACK)).rounded(u(4.)).bg(hex(pal::SURFACE_3)));
        for t in &f.ticks {
            let g = div().absolute().top_0().bottom_0().left(relative(t.place as f32)).w(px(1.));
            track = track.child(g.bg(hex(if t.day { GRID_DAY } else { pal::LINE })), None);
        }
        for (k, b) in lane.bands.iter().enumerate() {
            let tag = tags.get(k).copied().flatten();
            let text = text_w(window, &b.text, fs::XS, false);
            let id: SharedString = format!("sd-blk={}|{k}", lane.eq).into();
            let key = b.kama.clone();
            let d = div().id(id.clone()).absolute().top(u(2.)).bottom(u(2.)).left(relative(b.place as f32)).w(relative(b.width as f32));
            let d = d.min_w(u(3.)).flex().items_center().justify_center().overflow_hidden().rounded(u(3.));
            // 選んでいない釜番は、地だけを淡くする（字は読めるまま）
            let d = d.bg(if b.dim { alpha(b.color, 0.3) } else { hex(b.color) });
            let d = d
                .border_1()
                .border_color(alpha(0x0f172a, 0.18))
                .text_size(u(fs::XS))
                .text_color(hex(if b.dim { pal::H_META } else { BAND_INK }))
                .cursor_pointer();
            let d = d.hover(|s| s.border_color(hex(BAND_INK)));
            let d = d.on_click(cx.listener(move |me, _, _, cx| me.sched_press(|p| p.press_kama(Some(&key)), cx)));
            let fits = tag.is_none() && self.sched_fits(b, text, window);
            track = track.child(tip(d.when(fits, |d| d.child(line(b.text.clone()))), &b.tip), Some(id));
            if let Some(row) = tag {
                // 帯の真ん中の上に字と、帯までの線
                let up = row as f32 * TAG;
                let lead = div().absolute().bottom(u(TRACK - 2.)).left(relative((b.place + b.width / 2.) as f32)).w(px(1.));
                track = track.child(lead.h(u(up + 4.)).bg(hex(GRID_DAY)), None);
                let t = div().absolute().bottom(u(TRACK + 2. + up)).left(relative((b.place + b.width / 2.) as f32)).ml(u(-text / 2.));
                let t = t.text_size(u(fs::XS)).line_height(u(12.)).whitespace_nowrap().when(b.dim, |d| d.text_color(hex(pal::MUTED)));
                track = track.child(t.child(b.text.clone()), None);
            }
        }
        let now = f.now.map(|n| div().absolute().top_0().bottom_0().left(relative(n as f32)).w(px(2.)).bg(hex(NOW)));
        div().flex().items_end().h(u(lane_h(tags))).child(name).child(track.done().children(now))
    }

    fn sched_fits(&self, b: &Band, text: f32, window: &Window) -> bool {
        let track = window.viewport_size().width.as_f32() / zoom() - 2. * GAP - 32. - 22. - NAME;
        text + 6. <= b.width as f32 * track - 1.
    }
}

/// 設備 1 つの段の高さ（帯の上の字の段の分も）。
fn lane_h(tags: &[Option<usize>]) -> f32 {
    TRACK + LANE + tags.iter().flatten().max().map_or(0., |r| 4. + TAG * (*r + 1) as f32)
}

fn axis(f: &Flow, window: &Window) -> Div {
    let mut d = div().relative().flex_none().mt(u(4.)).ml(u(NAME)).h(u(AXIS)).text_size(u(fs::XS));
    for t in &f.ticks {
        let w = text_w(window, &t.text, fs::XS, t.day);
        let one = div().absolute().top_0().left(relative(t.place as f32)).ml(u(-w / 2.)).whitespace_nowrap().child(t.text.clone());
        d = d.child(if t.day { one.font_weight(FontWeight::BOLD).text_color(hex(pal::INK)) } else { one.text_color(hex(pal::MUTED)) });
    }
    d
}

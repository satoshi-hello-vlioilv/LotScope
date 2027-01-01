//! 左で選び右で直すマスタ（勤務体系・設備グループ・変換表）: 一覧・直す欄・保存・削除。決まりは `model::shifts`・`model::egroups`・`model::convedit`
//! （変換表の直す欄を描くのは `conv`、その「履歴と戻す」の窓は `hist`）。

use super::sources::{said_box, Mood, Said};
use super::*;
use crate::model::{convedit as ce, egroups as eg, shifts as sh};
use crate::widgets::{
    dashed, drop_list, edit_field, find_field, ghost_btn, ghost_off, primary_btn, primary_btn_off, select_list, select_opt,
};
use gpui::{relative, FocusHandle, SharedString};
use gpui_component::scroll::Scrollbar;

mod conv;
mod hist;
pub(super) use hist::rolled;

/// 左の一覧の幅。
const SIDE: f32 = 236.;

/// 欄の名の幅。
const NAME: f32 = 110.;
/// 段の高さ・送り棒の幅。
const FIELD: f32 = 30.;
const ROLL: f32 = 10.;
/// 区分の色。
const COLORS: [u32; 6] = [0x8cc3ec, 0xf0bf6a, 0x9a90dc, 0x8fd0a8, 0xeda3b5, 0xb6c2cc];
const DAY_NOTE: &str = "終わりが翌日になる区分で、0 時より後の作業をどの日に数えるかを決めます";

/// 直している物。
#[derive(Clone)]
enum Draft {
    Shift(sh::Draft),
    Group(eg::Draft),
    Conv(Box<ce::Draft>),
}

impl Draft {
    fn of(t: Tab, v: &Value, set: &str) -> Self {
        match t {
            Tab::Shifts => Draft::Shift(sh::Draft::of(v)),
            Tab::Conv => Draft::Conv(Box::new(ce::Draft::of(v))),
            _ => {
                let g = eg::Draft::of(v);
                Draft::Group(if g.id.is_none() { eg::Draft { set: set.into(), ..g } } else { g })
            }
        }
    }

    fn id(&self) -> Option<i64> {
        match self {
            Draft::Shift(d) => d.id,
            Draft::Group(d) => d.id,
            Draft::Conv(d) => d.id,
        }
    }

    fn rev(&self) -> &Value {
        match self {
            Draft::Shift(d) => &d.rev,
            Draft::Group(d) => &d.rev,
            Draft::Conv(d) => &d.rev,
        }
    }

    fn name(&self) -> &str {
        match self {
            Draft::Shift(d) => &d.name,
            Draft::Group(d) => &d.name,
            Draft::Conv(d) => &d.name,
        }
    }

    fn same(&self, o: &Draft) -> bool {
        match (self, o) {
            (Draft::Shift(a), Draft::Shift(b)) => a.same(b),
            (Draft::Group(a), Draft::Group(b)) => a.same(b),
            (Draft::Conv(a), Draft::Conv(b)) => a.same(b),
            _ => false,
        }
    }

    /// 欄の値（欄の鍵は name・set・note・seg.番号.項・rule.番号。変換表の鍵は ce::Draft::val）。
    fn val(&self, key: &str) -> String {
        let (head, i, part) = split(key);
        match self {
            Draft::Shift(d) if head == "seg" => d.segs.get(i).map_or(String::new(), |g| match part {
                "name" => g.name.clone(),
                "start" => g.start.clone(),
                _ => g.end.clone(),
            }),
            Draft::Shift(d) => d.name.clone(),
            Draft::Group(d) => match head {
                "rule" => d.rules.get(i).map_or(String::new(), |r| r.value.clone()),
                "set" => d.set.clone(),
                "note" => d.note.clone(),
                _ => d.name.clone(),
            },
            Draft::Conv(d) => d.val((head, i, part)),
        }
    }

    fn set(&mut self, key: &str, v: String) {
        let (head, i, part) = split(key);
        match self {
            Draft::Shift(d) if head == "seg" => {
                let Some(g) = d.segs.get_mut(i) else { return };
                match part {
                    "name" => g.name = v,
                    "start" => g.start = sh::tidy(&v),
                    "end" => g.end = sh::tidy(&v),
                    _ => g.off = v.parse().ok(),
                }
            }
            Draft::Shift(d) => d.name = v,
            Draft::Group(d) => match head {
                "rule" => {
                    let Some(r) = d.rules.get_mut(i) else { return };
                    *(if part == "op" { &mut r.op } else { &mut r.value }) = v;
                }
                "set" => d.set = v,
                "note" => d.note = v,
                _ => d.name = v,
            },
            Draft::Conv(d) => d.set((head, i, part), v),
        }
    }
}

/// 欄の鍵 → 名・番号・項。
fn split(key: &str) -> (&str, usize, &str) {
    let mut p = key.splitn(3, '.');
    (p.next().unwrap_or(""), p.next().and_then(|i| i.parse().ok()).unwrap_or(0), p.next().unwrap_or(""))
}

/// 一覧の次に出す物。
#[derive(Clone, PartialEq)]
enum Next {
    Row(i64),
    /// 足す（設備グループは、入れるまとめ方）
    New(String),
}

#[derive(Default)]
pub(super) struct Pair {
    data: HashMap<Tab, Value>,
    err: Option<String>,
    /// いまの下書きと、出したときの形
    now: Option<(Draft, Draft)>,
    said: Option<Said>,
    ins: HashMap<String, Entity<InputState>>,
    /// 設備を探す字
    find: String,
    pick: Option<String>,
    shut: Option<String>,
    next: Option<Next>,
    jump: Option<String>,
    roll: ScrollHandle,
    side: ScrollHandle,
    /// 変換表だけの物（履歴・データの列・試す値・取り込む前の並び）
    cv: conv::Extra,
    /// 変換表の「履歴と戻す」の窓
    win: hist::Win,
}

impl Pair {
    pub(super) fn dirty(&self) -> bool {
        self.now.as_ref().is_some_and(|(a, b)| !a.same(b))
    }

    pub(super) fn has(&self, t: Tab) -> bool {
        self.data.contains_key(&t)
    }

    pub(super) fn dirty_name(&self, t: Tab) -> String {
        let (kind, new) = words(t);
        let name = self.now.as_ref().map(|x| x.0.name()).filter(|n| !n.is_empty()).unwrap_or(new);
        format!("{kind}「{name}」")
    }

    /// 閉じる（直した字は捨てる）。
    pub(super) fn close(&mut self) {
        (self.now, self.pick, self.said) = (None, None, None);
        self.find.clear();
        self.ins.clear();
        self.cv.close();
        self.win.close();
    }

    pub(super) fn say(&mut self, mood: Mood, words: impl Into<String>) {
        self.said = Some((mood, words.into()));
    }

    fn show(&mut self, t: Tab, v: &Value, set: &str) {
        let d = Draft::of(t, v, set);
        (self.now, self.pick) = (Some((d.clone(), d)), None);
        self.ins.retain(|k, _| k == "find");
        self.cv.fresh();
    }

    /// 並びの変わった欄を作り直す。
    fn stale(&mut self, head: &str) {
        self.ins.retain(|k, _| !k.starts_with(head));
        if head == "out." {
            self.cv.outs.clear();
        }
        self.pick = None;
    }

    fn shift(&mut self) -> Option<&mut sh::Draft> {
        match self.now.as_mut()? {
            (Draft::Shift(d), _) => Some(d),
            _ => None,
        }
    }

    fn group(&mut self) -> Option<&mut eg::Draft> {
        match self.now.as_mut()? {
            (Draft::Group(d), _) => Some(d),
            _ => None,
        }
    }

    fn conv(&mut self) -> Option<&mut ce::Draft> {
        match self.now.as_mut()? {
            (Draft::Conv(d), _) => Some(d),
            _ => None,
        }
    }
}

/// マスタの名と、まだ名の無い新しい物の名。
fn words(t: Tab) -> (&'static str, &'static str) {
    match t {
        Tab::Shifts => ("勤務体系", "新しい勤務体系"),
        Tab::Conv => ("変換表", "新しい表"),
        _ => ("設備グループ", "新しいグループ"),
    }
}

/// 1 つの物の呼び方（勤務体系・グループ・表）。
fn noun(t: Tab) -> &'static str {
    match t {
        Tab::Shifts => "勤務体系",
        Tab::Conv => "表",
        _ => "グループ",
    }
}

fn path(t: Tab) -> &'static str {
    match t {
        Tab::Shifts => "/api/masters/shifts",
        Tab::Conv => "/api/masters/conversions",
        _ => "/api/masters/equipgroups",
    }
}

type Btn = Stateful<Div>;

impl Master {
    fn pair_can(&self) -> bool {
        self.can_write() && !self.down() && self.pair.data.get(&self.tab).is_some_and(|d| d["canEdit"] == true)
    }

    pub(super) fn pair_load(&mut self, t: Tab, cx: &mut Cx) {
        if t == Tab::Conv {
            self.conv_load(cx);
        }
        let task = api(cx).get(cx, path(t), String::new());
        cx.spawn(async move |this, cx| {
            let got = task.await;
            let _ = this.update(cx, |me, cx| {
                match got {
                    Ok(d) => {
                        me.pair.data.insert(t, d);
                        me.pair.err = None;
                    }
                    Err(e) => me.pair.err = Some(format!("{}を読めませんでした: {e}", t.name())),
                }
                if me.tab == t && !me.dirty() {
                    me.pair_settle();
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// 出している物が残っていればその新しい中身を、無ければ先頭を出す。
    fn pair_settle(&mut self) {
        let t = self.tab;
        let Some(d) = self.pair.data.get(&t) else { return };
        let items = d["items"].as_array().map_or(&[][..], Vec::as_slice);
        if matches!(&self.pair.now, Some((x, _)) if x.id().is_none()) && self.sel.is_none() {
            return;
        }
        let one = items.iter().find(|x| self.sel.is_some() && x["id"].as_i64() == self.sel).or_else(|| {
            // 変換表は、いちばん使う判定表から見せる（今の画面と同じ）
            items.iter().find(|x| t == Tab::Conv && x["name"] == "管理分類")
        });
        let one = one.or(items.first()).cloned();
        let one = one.unwrap_or(Value::Null);
        self.sel = one["id"].as_i64();
        self.pair.show(t, &one, "");
    }

    pub(super) fn pair_what(&self) -> String {
        let to = noun(self.tab);
        match self.pair.next {
            Some(Next::New(_)) => format!("新しい{to}を足す"),
            _ => format!("ほかの{to}へ移る"),
        }
    }

    fn pair_to(&mut self, next: Next, cx: &mut Cx) {
        self.pair.next = Some(next);
        self.leave(Go::Pair, cx);
    }

    pub(super) fn pair_opened(&mut self) {
        let Some(next) = self.pair.next.take() else { return };
        self.pair.said = None;
        self.pair.roll.set_offset(gpui::point(gpui::px(0.), gpui::px(0.)));
        match next {
            Next::Row(id) => {
                self.sel = Some(id);
                self.pair.now = None;
                self.pair_settle();
            }
            Next::New(set) => {
                self.sel = None;
                self.pair.show(self.tab, &Value::Null, &set);
                self.pair.jump = Some(if self.tab == Tab::Groups && set.is_empty() { "set" } else { "name" }.into());
            }
        }
    }

    // ---- 直す ----

    fn pair_set(&mut self, key: &str, v: String, cx: &mut Cx) {
        if key == "find" {
            self.pair.find = v;
        } else if self.pair.cv.set(key, &v) {
        } else if let Some((d, _)) = &mut self.pair.now {
            d.set(key, v);
        }
        if key.ends_with(".type") {
            self.pair.stale("try."); // 比べ方を替えたら、試す欄の薄い字（値・数）も替える
        }
        cx.notify();
    }

    fn pair_tap(&mut self, name: &str, cx: &mut Cx) {
        match &mut self.pair.now {
            Some((Draft::Shift(d), _)) => sh::flip(&mut d.equipment, name),
            Some((Draft::Group(d), _)) => d.tap(name),
            _ => {}
        }
        cx.notify();
    }

    fn names(&self) -> Vec<String> {
        let all = self.pair.data.get(&self.tab).map_or(&Value::Null, |d| &d["equipments"]);
        match &self.pair.now {
            Some((Draft::Shift(d), _)) => sh::names(all, &d.equipment),
            Some((Draft::Group(d), _)) => sh::names(all, &d.equipment),
            _ => Vec::new(),
        }
    }

    // ---- 送る ----

    pub(super) fn pair_save(&mut self, go: Option<Go>, cx: &mut Cx) {
        if self.saving || !self.pair_can() {
            return;
        }
        if let Some(d) = self.pair.conv() {
            d.shut();
            self.pair.stale("t.");
        }
        let (t, names) = (self.tab, self.names());
        let Some((d, _)) = &self.pair.now else { return };
        let (body, done) = match d {
            Draft::Shift(s) => {
                let day = self.pair.data.get(&t).and_then(|d| d["dayOffsetDefault"].as_i64()).unwrap_or(-1);
                (s.body(day), sh::saved(s))
            }
            Draft::Group(g) => (g.body(), g.saved(&names)),
            // ほかの表の数は、答えで分かる
            Draft::Conv(d) => (d.body(), String::new()),
        };
        let send = match d.id() {
            Some(id) => ("PUT", format!("{}/{id}", path(t)), String::new(), body),
            None => ("POST", path(t).to_string(), String::new(), body),
        };
        self.pair.said = None;
        let then = move |me: &mut Self, got: Value, cx: &mut Cx| {
            if me.pair_bad(&got, cx) {
                return me.unsaved(cx);
            }
            me.sel = me.sel.or(got["created"].as_i64());
            let done = if t == Tab::Conv { me.conv_saved(&got) } else { done };
            me.pair_done(done, cx);
            if let Some(go) = go {
                me.go(go, cx);
            }
        };
        self.push(send, "保存", then, cx);
    }

    /// 断られた: 理由を出す（ほかの PC が先に直していたら、読み直す）。
    fn pair_bad(&mut self, got: &Value, cx: &mut Cx) -> bool {
        let Some(e) = got["error"].as_str().filter(|e| !e.is_empty()) else { return false };
        if got["kind"] == "conflict" {
            let what = if self.tab == Tab::Conv { "変換表" } else { noun(self.tab) };
            self.pair.say(Mood::Bad, format!("開いたあとに、ほかの PC がこの{what}を直しました。読み直したので、もう一度直してください。"));
            self.pair.now = None;
            self.reload(cx);
        } else {
            self.pair.say(Mood::Bad, format!("✕ {e}"));
        }
        true
    }

    fn pair_done(&mut self, words: String, cx: &mut Cx) {
        self.pair.now = None;
        self.pair.say(Mood::Ok, words);
        self.reload(cx);
        cx.emit(Ev::Changed);
    }

    fn pair_ask(&mut self, cx: &mut Cx) {
        let Some((d, _)) = &self.pair.now else { return };
        let (title, yes) = match self.tab {
            Tab::Shifts => ("勤務体系を消しますか", "この勤務体系を消す"),
            Tab::Conv => ("変換表を消しますか", "この表を消す"),
            _ => ("設備グループを消しますか", "このグループを消す"),
        };
        let used = if self.tab == Tab::Conv {
            format!("この表を使う列（conv('{}', …)）は空になります。", d.name())
        } else {
            String::new()
        };
        let words = format!("{}「{}」を消します。{used}よろしいですか？", words(self.tab).0, d.name());
        self.sure(title, words, yes, Sure::Pair, cx);
    }

    pub(super) fn pair_drop(&mut self, cx: &mut Cx) {
        let Some((d, was)) = &self.pair.now else { return };
        let (Some(id), name) = (d.id(), was.name().to_string()) else { return };
        let send = ("DELETE", format!("{}/{id}", path(self.tab)), format!("rev={}", d.rev()), json!({}));
        let then = move |me: &mut Self, got: Value, cx: &mut Cx| {
            if !me.pair_bad(&got, cx) {
                me.sel = None;
                let kept = if me.conv_kept() { "（消す前の形は履歴に残しました）" } else { "" };
                me.pair_done(format!("✓ 「{name}」を消しました{kept}"), cx);
            }
        };
        self.push(send, "削除", then, cx);
    }

    pub(super) fn pair_key(&mut self, k: &str) -> bool {
        self.hist_key(k) || (k == "escape" && self.pair.pick.take().is_some())
    }

    // ---- 支度 ----

    /// 打つ欄を作る（窓が要る）。
    fn pair_dress(&mut self, window: &mut Window, cx: &mut Cx) {
        let can = self.pair_can();
        let Some((d, _)) = &self.pair.now else { return };
        let mut want: Vec<(String, &'static str)> = Vec::new();
        match d {
            Draft::Shift(d) => {
                want.push(("name".into(), "例: 交替勤務(1,2,3直)"));
                for i in 0..d.segs.len() {
                    for (part, eg) in [("name", "例: 1直"), ("start", "時:分"), ("end", "時:分")] {
                        want.push((format!("seg.{i}.{part}"), eg));
                    }
                }
            }
            Draft::Group(d) => {
                want.extend([("set", "例: ライン別"), ("name", "例: CR ライン"), ("note", "")].map(|(k, t)| (k.to_string(), t)));
                want.extend((0..d.rules.len()).map(|i| (format!("rule.{i}"), "例: L-")));
            }
            Draft::Conv(d) => want.extend(conv::want(d)),
        }
        let mut want: Vec<_> = want.into_iter().filter(|_| can).collect();
        match d {
            Draft::Group(_) => want.push(("find".into(), "設備を探す")),
            Draft::Conv(d) => want.extend(self.pair.cv.want(d, self.pair.pick.as_deref())),
            _ => {}
        }
        for (key, eg) in want {
            if self.pair.ins.contains_key(&key) {
                continue;
            }
            let v = if key == "find" { self.pair.find.clone() } else { self.pair.cv.val(&key).unwrap_or_else(|| d.val(&key)) };
            let st = cx.new(|cx| InputState::new(window, cx).placeholder(eg).default_value(v));
            let to = key.clone();
            cx.subscribe_in(&st, window, move |me: &mut Self, st, ev: &InputEvent, window, cx| match ev {
                InputEvent::Change => {
                    let v = st.read(cx).value().to_string();
                    me.pair_set(&to, v, cx);
                }
                InputEvent::PressEnter { secondary: true, .. } => me.pair_save(None, cx),
                InputEvent::PressEnter { .. } if to == "own" => me.conv_own(cx),
                // 打ち終えた時刻は、そろえた形で見せる
                InputEvent::Blur | InputEvent::PressEnter { .. } if to.starts_with("seg.") => {
                    let Some(v) = me.pair.now.as_ref().map(|x| x.0.val(&to)) else { return };
                    st.update(cx, |st, cx| {
                        if st.value() != v {
                            st.set_value(v, window, cx);
                        }
                    });
                }
                _ => {}
            })
            .detach();
            self.pair.ins.insert(key, st);
        }
        self.conv_dress(can, window, cx);
        if let Some(st) = self.pair.jump.take().and_then(|k| self.pair.ins.get(&k)) {
            st.read(cx).focus_handle(cx).focus(window, cx);
        }
    }

    // ---- 描く ----

    pub(super) fn pair_page(&mut self, w: f32, window: &mut Window, cx: &mut Cx) -> Div {
        self.pair_dress(window, cx);
        let page = div().flex().flex_col().gap(u(12.)).px(u(18.)).py(u(14.));
        let Some(d) = self.pair.data.get(&self.tab) else {
            let t = self.pair.err.clone().unwrap_or_else(|| format!("{}を読んでいます…", self.tab.name()));
            return page.child(div().p(u(10.)).text_color(hex(pal::MUTED)).child(t));
        };
        let lead = div().flex_none().text_size(u(13.5)).line_height(u(21.)).text_color(hex(pal::RO_INK)).child(lead(self.tab));
        let said = self.pair.said.as_ref().map(|s| div().flex().flex_none().child(said_box(s)));
        let side = self.pair_side(d, cx);
        let card = self.pair_card(d, w - 36. - SIDE - 14., window, cx);
        let card = div().flex().flex_col().flex_1().min_w_0().h_full().child(card);
        let come = self.conv_incoming(d, cx);
        page.child(lead).children(said).children(come).child(div().flex().flex_1().min_h_0().gap(u(14.)).child(side).child(card))
    }

    fn pair_side(&self, d: &Value, cx: &mut Cx) -> Div {
        let can = self.pair_can();
        let (kind, d_io) = (words(self.tab).0, d);
        let mut r = Row::new(div().flex().flex_col().gap(u(6.)));
        let add = |t: String, id: SharedString, set: String, cx: &mut Cx| -> (Btn, Option<SharedString>) {
            let b = dashed(&t, true).h(u(28.)).text_size(u(fs::SM)).id(id.clone()).cursor_pointer();
            (b.on_click(cx.listener(move |me, _, _, cx| me.pair_to(Next::New(set.clone()), cx))), Some(id))
        };
        let none = |t: &'static str| div().py(u(4.)).text_size(u(fs::SM)).line_height(u(19.)).text_color(hex(pal::MUTED)).child(t);
        if self.tab == Tab::Shifts {
            let items = d["items"].as_array().map_or(&[][..], Vec::as_slice);
            for p in items {
                let (id, name, more) = sh::line(p);
                r = r.children([self.pair_line((id, name, more, None), None, cx)]);
            }
            if items.is_empty() {
                r = r.child(none("まだありません。右のテンプレートから作れます。"), None);
            }
            if can {
                r = r.children([add("＋ 勤務体系を足す".into(), "pkNew".into(), String::new(), cx)]);
            }
        } else if self.tab == Tab::Conv {
            r = self.conv_lines(d, r, cx);
            if can {
                r = r.children([add("＋ 変換表を足す".into(), "pkNew".into(), String::new(), cx)]);
            }
        } else {
            let sets = eg::lines(d);
            if sets.is_empty() {
                r = r.child(none("まだありません。右で名前と設備を決めて足します。"), None);
            }
            for (set, groups) in sets {
                let t = div().px(u(2.)).pt(u(2.)).text_size(u(fs::SM)).font_weight(FontWeight::EXTRA_BOLD).text_color(hex(pal::H_META));
                r = r.child(t.child(line(set.clone())), None);
                for g in groups {
                    r = r.children([self.pair_line(g, None, cx)]);
                }
                if can {
                    let b = add(format!("＋ 「{set}」にグループを足す"), probe::id("pkNewIn", Some(&set)), set, cx);
                    r = r.children([b]).child(div().my(u(3.)).h(gpui::px(1.)).bg(hex(pal::LINE)), None);
                }
            }
            if can {
                r = r.children([add("＋ 新しいまとめ方で足す".into(), "pkNew".into(), String::new(), cx)]);
            }
        }
        let head = div().flex_none().mb(u(6.)).text_size(u(fs::SM)).font_weight(FontWeight::BOLD).text_color(hex(pal::MUTED));
        let list = div().id("pk-side").flex().flex_col().min_h_0().overflow_y_scroll().track_scroll(&self.pair.side).child(r.done());
        let d = div().flex().flex_col().min_h_0().p(u(10.)).rounded(u(10.)).border_1().border_color(hex(pal::LINE));
        let d = d.bg(hex(pal::SURFACE_2)).children(self.conv_io(d_io, cx)).child(head.child(format!("登録済みの{kind}")));
        let bar = crate::view::calctable::skin(Scrollbar::vertical(&self.pair.side).id("pk-sidebar"), pal::SURFACE_2);
        let bar = div().absolute().top_0().bottom_0().right_0().w(u(ROLL)).child(bar);
        let d = d.child(div().relative().flex().flex_col().min_h_0().mr(u(-ROLL)).child(list.pr(u(ROLL + 2.))).child(bar));
        div().flex().flex_col().flex_none().w(u(SIDE)).h_full().child(d)
    }

    /// 一覧の 1 つ（mark: 名の右の札）。
    fn pair_line(
        &self,
        (id, name, more, n): (i64, String, String, Option<usize>),
        mark: Option<Btn>,
        cx: &mut Cx,
    ) -> (Btn, Option<SharedString>) {
        let on = self.sel == Some(id);
        let key = probe::id("pk", Some(&id.to_string()));
        let n = n.map(|n| div().flex_none().text_color(hex(pal::H_INPUT)).font_weight(FontWeight::BOLD).child(format!("{n} 設備")));
        let small = div().flex().gap(u(6.)).text_size(u(fs::XS)).text_color(hex(pal::MUTED)).child(line(more.clone())).children(n);
        let b = div().id(key.clone()).flex().flex_col().gap(u(2.)).px(u(10.)).py(u(7.)).rounded(u(8.)).border_1().cursor_pointer();
        let b = if on {
            b.border_color(hex(pal::H_INPUT)).bg(hex(pal::INPUT_SOFT))
        } else {
            b.border_color(hex(pal::LINE)).bg(hex(pal::SURFACE)).hover(|s| s.border_color(hex(pal::H_INPUT)))
        };
        let name =
            div().flex().items_baseline().justify_between().gap(u(6.)).child(line(name).font_weight(FontWeight::BOLD)).children(mark);
        let b = b.child(name).child(small);
        let b = tip(b, more).on_click(cx.listener(move |me, _, _, cx| {
            if me.sel != Some(id) {
                me.pair_to(Next::Row(id), cx);
            }
        }));
        (b, Some(key))
    }

    fn pair_card(&self, d: &Value, w: f32, window: &mut Window, cx: &mut Cx) -> Div {
        let Some((now, _)) = &self.pair.now else { return div() };
        let what = if self.tab == Tab::Shifts { "体系" } else { noun(self.tab) };
        let head = div().flex().items_center().min_w_0().flex_1().gap(u(8.)).text_size(u(fs::MD)).text_color(hex(pal::MUTED));
        let bold = |t: String| line(t).font_weight(FontWeight::BOLD).text_color(hex(pal::INK));
        let head = match now.id() {
            Some(_) => head.child(format!("直している{what}")).child(bold(now.name().into())),
            None => head.child(bold(words(self.tab).1.into())),
        };
        let can = self.pair_can();
        let head = if let Draft::Conv(c) = now { self.conv_name(c, window, cx) } else { head };
        let mut top = Row::new(div().flex().flex_none().items_center().gap(u(4.)).min_h(u(28.))).child(head, None);
        if let (Tab::Shifts, true, Some(list)) = (self.tab, can, d["templates"].as_array()) {
            top = top.child(div().flex_none().mr(u(4.)).text_size(u(fs::SM)).text_color(hex(pal::MUTED)).child("テンプレート:"), None);
            for (i, t) in list.iter().enumerate() {
                top = top.children([self.pair_template(i, t, cx)]);
            }
        }
        top = top.children(self.conv_tools(now, cx));
        let inner = w - 26.;
        let form = div().flex().flex_col().gap(u(12.)).pr(u(ROLL)).child(top.done());
        let (form, stuck) = match now {
            Draft::Shift(s) => (vec![self.shift_form(form, s, inner - ROLL, window, cx)], None),
            Draft::Group(g) => (vec![self.group_form(form, d, g, window, cx)], None),
            Draft::Conv(c) => self.conv_form(form, d, c, inner - ROLL, window, cx),
        };
        let picking = self.conv_open().is_some();
        let form = div().id("pk-form").flex().flex_col().min_h_0().overflow_y_scroll().track_scroll(&self.pair.roll).children(form);
        let bar = crate::view::calctable::skin(Scrollbar::vertical(&self.pair.roll).id("pk-roll"), pal::SURFACE);
        let bar = div().absolute().top_0().bottom_0().right_0().w(u(ROLL)).child(bar);
        let form = div().relative().flex().flex_col().flex_1().min_h_0().child(form).children(stuck).children((!picking).then_some(bar));
        let card = div()
            .relative()
            .flex()
            .flex_col()
            .min_h_0()
            .when(picking, Styled::h_full)
            .pl(u(18.))
            .pr(u(6.))
            .pt(u(12.))
            .rounded(u(10.))
            .border_1();
        let card = card.border_color(hex(pal::LINE)).bg(hex(pal::SURFACE));
        let edge = div().absolute().left(u(-1.)).top(u(10.)).bottom(u(10.)).w(u(4.)).rounded(u(2.)).bg(hex(pal::H_INPUT));
        card.child(edge).child(form).child(self.pair_foot(now, cx))
    }

    fn pair_template(&self, i: usize, t: &Value, cx: &mut Cx) -> (Btn, Option<SharedString>) {
        let id = probe::id("pkTmpl", Some(&i.to_string()));
        let segs = sh::Draft::of(t).segs;
        let say: Vec<_> = segs.iter().map(|g| format!("{} {}〜{}", g.name, g.start, g.end)).collect();
        let t = t.clone();
        let b = ghost_btn(t["label"].as_str().unwrap_or("").to_string()).h(u(28.)).px(u(9.)).text_color(hex(pal::H_INPUT));
        let b = b.id(id.clone()).cursor_pointer().on_click(cx.listener(move |me, _, _, cx| {
            if let Some(d) = me.pair.shift() {
                d.template(&t);
            }
            me.pair.ins.clear();
            me.pair.pick = None;
            cx.notify();
        }));
        (tip(b, format!("{} で区分を入れ替えます", say.join(" ／ "))), Some(id))
    }

    /// 打つ欄（書けないときは、値を読むだけの箱）。
    fn pair_put(&self, key: &str, v: &str, window: &Window, cx: &mut Cx) -> Div {
        let id = probe::id("pf", Some(key));
        let el = match self.pair.ins.get(key) {
            Some(st) => edit_field(st, FIELD, 13.5, focus(st, cx).is_focused(window), false),
            None => {
                let d = div().flex().items_center().h(u(FIELD)).px(u(8.)).rounded(u(7.)).bg(hex(pal::PLAIN_SOFT)).text_size(u(13.5));
                d.text_color(hex(pal::RO_INK)).child(line(v.to_string()))
            }
        };
        Row::new(div().flex().flex_col()).child(el, Some(id)).done()
    }

    /// 選ぶ欄。
    fn pair_choose(&self, key: String, opts: Vec<(String, &'static str)>, cur: &str, cx: &mut Cx) -> Div {
        let name = probe::id("pf", Some(&key));
        let word = opts.iter().find(|o| o.0 == cur).map_or("", |o| o.1);
        let d = div().flex().items_center().gap(u(6.)).h(u(FIELD)).px(u(8.)).rounded(u(7.)).border_1().text_size(u(13.));
        if !self.pair_can() {
            return d.border_color(hex(pal::LINE)).bg(hex(pal::PLAIN_SOFT)).text_color(hex(pal::RO_INK)).child(line(word).flex_1());
        }
        let open = self.pair.pick.as_ref() == Some(&key);
        let d = d.border_color(hex(if open { pal::EDIT_FOCUS } else { pal::EDIT_LINE })).bg(hex(pal::EDIT_FIELD));
        let mark = div().text_size(u(10.)).text_color(hex(pal::MUTED)).child(if open { "▴" } else { "▾" });
        let me_key = key.clone();
        let d = d.child(line(word).flex_1()).child(mark).id(name.clone()).cursor_pointer().on_click(cx.listener(move |me, _, _, cx| {
            me.pair.pick = (me.pair.shut.take().as_ref() != Some(&me_key)).then(|| me_key.clone());
            cx.notify();
        }));
        let d = Row::new(div().flex().flex_col()).child(d, Some(name.clone())).done();
        if !open {
            return d;
        }
        let mut l = Row::new(select_list().occlude().min_w(u(200.)));
        for (v, t) in opts {
            let (id, key) = (SharedString::from(format!("opt:{name}|{v}")), key.clone());
            let o = select_opt(t, v == cur).id(id.clone()).cursor_pointer().on_click(cx.listener(move |me, _, _, cx| {
                me.pair.pick = None;
                me.pair_set(&key, v.clone(), cx);
            }));
            l = l.child(o, Some(id));
        }
        let l = l.done().on_mouse_down_out(cx.listener(|me, _, _, cx| {
            me.pair.shut = me.pair.pick.take();
            cx.notify();
        }));
        div().relative().child(d).child(div().absolute().left_0().bottom_0().child(drop_list(FIELD, l, 2)))
    }

    // ---- 勤務体系 ----

    fn shift_form(&self, form: Div, d: &sh::Draft, w: f32, window: &Window, cx: &mut Cx) -> Div {
        let can = self.pair_can();
        let name = field("勤務体系の名称", true).child(self.pair_put("name", &d.name, window, cx).w(u(360.)));
        let (mine, rest) = (d.equip_words(), if d.equipment.is_empty() { "（どれも選んでいないので既定として使います）" } else { "" });
        let sum = div().flex().w_full().text_size(u(fs::SM)).child(bold(mine.replace(rest, ""))).child(rest);
        let mut chips = Row::new(div().flex().flex_wrap().gap(u(6.)).flex_1().min_w_0()).child(sum, None);
        let names = self.names();
        for n in &names {
            let on = d.equipment.contains(n);
            let c = eg::Chip { name: n.clone(), on, rule: false, out: false, tip: String::new() };
            chips = chips.children([self.pair_chip(c, can, cx)]);
        }
        if names.is_empty() {
            chips = chips.child(small("作業実績の設備がまだありません"), None);
        }
        let mut list = Row::new(div().flex().flex_col().gap(u(6.)));
        if d.segs.is_empty() {
            list = list.child(small("区分がありません。「＋ 区分を足す」かテンプレートから入れてください。"), None);
        } else {
            list = list.child(seg_head(), None);
            for (i, g) in d.segs.iter().enumerate() {
                list = list.child(self.seg_row(i, g, d.segs.len(), window, cx), None);
            }
        }
        if can {
            let b = dashed("＋ 区分を足す", true).h(u(28.)).text_size(u(fs::SM)).id("pkAdd").cursor_pointer();
            let b = b.on_click(cx.listener(|me, _, _, cx| {
                if let Some(d) = me.pair.shift() {
                    d.add();
                }
                cx.notify();
            }));
            list = list.child(Row::new(div().flex().pl(u(22.))).child(b, Some("pkAdd".into())).done(), None);
        }
        form.child(name).child(field("適用設備", false).child(chips.done())).child(day_bar(&d.segs, w)).child(list.done())
    }

    fn seg_row(&self, i: usize, g: &sh::Seg, n: usize, window: &Window, cx: &mut Cx) -> Div {
        let can = self.pair_can();
        let key = |part: &str| format!("seg.{i}.{part}");
        let cross = g.cross();
        let dot = div().flex_none().size(u(12.)).rounded(u(3.)).bg(hex(COLORS[i % COLORS.len()]));
        let time = |part: &str, v: &str, cx: &mut Cx| self.pair_put(&key(part), v, window, cx).flex_none().w(u(TIME)).text_center();
        let next = div().flex_none().w(u(NEXT)).text_size(u(fs::XS)).font_weight(FontWeight::BOLD).text_color(hex(0x4a3fa0));
        let off = div().flex_none().w(u(DAY));
        let off = if cross {
            let day = self.pair.data.get(&self.tab).and_then(|d| d["dayOffsetDefault"].as_i64()).unwrap_or(-1);
            let opts = sh::DAY_OFF.iter().map(|(v, t)| (v.to_string(), *t)).collect();
            off.child(self.pair_choose(key("off"), opts, &g.off.unwrap_or(day).to_string(), cx))
        } else {
            let no = div().id(probe::id("pk-na", Some(&i.to_string()))).px(u(9.)).text_color(hex(pal::MUTED)).child("—");
            off.child(tip(no, "日を跨がない区分なので、日付の数え方はありません"))
        };
        let mut acts = Row::new(div().flex().flex_none().gap(u(3.)).w(u(ACTS)));
        let list = [("up", "▲", "上へ", i > 0), ("down", "▼", "下へ", i + 1 < n), ("del", "×", "この区分を消します", true)];
        for (act, t, why, ok) in list.into_iter().filter(|_| can) {
            let id = probe::id("pa", Some(&format!("{act}.{i}")));
            let b = div().flex().items_center().justify_center().size(u(26.)).rounded(u(6.)).border_1().border_color(hex(pal::LINE));
            let b = b.bg(hex(pal::SURFACE)).text_color(hex(pal::MUTED)).text_size(u(if act == "del" { 15. } else { 10. })).child(t);
            if !ok {
                acts = acts.child(b.opacity(0.35), Some(id));
                continue;
            }
            let b = b.hover(|s| s.border_color(hex(pal::H_INPUT)).text_color(hex(pal::INK))).id(id.clone()).cursor_pointer();
            let b = tip(b, why).on_click(cx.listener(move |me, _, _, cx| {
                if let Some(d) = me.pair.shift() {
                    match act {
                        "del" => drop(d.segs.remove(i)),
                        _ => d.shift(i, act == "down"),
                    }
                }
                me.pair.stale("seg.");
                cx.notify();
            }));
            acts = acts.child(b, Some(id));
        }
        let name = self.pair_put(&key("name"), &g.name, window, cx).flex_1().min_w(u(90.)).max_w(u(SEG));
        let (a, b) = (time("start", &g.start, cx), time("end", &g.end, cx));
        let wave = div().flex_none().w(u(14.)).text_center().text_color(hex(pal::MUTED)).child("〜");
        let d = div().flex().items_center().gap(u(8.)).child(dot).child(name).child(a).child(wave).child(b);
        d.child(next.child(if cross { "翌日" } else { "" })).child(off).child(acts.done())
    }

    // ---- 設備グループ ----

    fn group_form(&self, form: Div, data: &Value, g: &eg::Draft, window: &Window, cx: &mut Cx) -> Div {
        let can = self.pair_can();
        let sets: Vec<String> = eg::lines(data).into_iter().map(|x| x.0).filter(|n| *n != g.set).collect();
        let mut set = Row::new(div().flex().flex_wrap().items_center().gap(u(6.)).flex_1().min_w_0());
        set = set.child(self.pair_put("set", &g.set, window, cx).w(u(260.)), None);
        let shown = can && !sets.is_empty();
        if shown {
            set = set.child(small("いまあるまとめ方:"), None);
            for n in sets {
                let (id, to) = (probe::id("pkSet", Some(&n)), n.clone());
                let b = dashed(&n, false).text_color(hex(pal::H_INPUT)).id(id.clone()).cursor_pointer();
                let b = b.on_click(cx.listener(move |me, _, _, cx| {
                    me.pair.ins.remove("set");
                    me.pair_set("set", to.clone(), cx);
                }));
                set = set.child(b, Some(id));
            }
        }
        let set = if shown { set } else { set.child(small("同じまとめ方のグループが、パネルで一緒に出ます"), None) };
        let set = set.done();
        let name = self.pair_put("name", &g.name, window, cx).w(u(360.));
        let form = form.child(field("まとめ方", true).child(set)).child(field("グループの名称", true).child(name));
        let names = self.names();
        let form = form.child(field("ルール", false).child(self.group_rules(g, &names, window, cx)));
        let form = form.child(field("設備", false).child(self.group_equips(data, g, &names, window, cx)));
        form.child(field("備考", true).child(self.pair_put("note", &g.note, window, cx).flex_1().min_w_0()))
    }

    fn group_rules(&self, g: &eg::Draft, names: &[String], window: &Window, cx: &mut Cx) -> Div {
        let can = self.pair_can();
        let mut r = Row::new(div().flex().flex_col().items_start().gap(u(6.)).flex_1().min_w_0());
        if g.rules.is_empty() {
            let t = "名前の決まりで入れます（例:「L-」で始まる）。あとから増えた設備も、当たれば入ります";
            r = r.child(small(t), None);
        }
        for (i, rule) in g.rules.iter().enumerate() {
            let key = format!("rule.{i}");
            let ops = eg::OPS.iter().map(|(v, t)| (v.to_string(), *t)).collect();
            let d =
                Row::new(div().flex().w_full().items_center().gap(u(6.)).text_size(u(13.))).child(div().flex_none().child("名前が"), None);
            let d = d.child(self.pair_put(&key, &rule.value, window, cx).flex_none().w(u(120.)), None);
            let d = d.child(self.pair_choose(format!("{key}.op"), ops, &rule.op, cx).flex_none().w(u(172.)), None);
            let id = probe::id("pa", Some(&format!("rdel.{i}")));
            let d = if can {
                let b = ghost_btn("×").h(u(28.)).px(u(8.)).text_color(hex(pal::MUTED)).id(id.clone()).cursor_pointer();
                let b = b.on_click(cx.listener(move |me, _, _, cx| {
                    if let Some(g) = me.pair.group() {
                        g.rules.remove(i);
                    }
                    me.pair.stale("rule.");
                    cx.notify();
                }));
                d.child(tip(b, "このルールを外す"), Some(id))
            } else {
                d
            };
            let hit = g.hits(i, names).map(|t| {
                let d = div().id(probe::id("pk-hit", Some(&i.to_string()))).min_w_0().ml(u(4.)).font_weight(FontWeight::SEMIBOLD);
                tip(d.child(line(t.clone())), t)
            });
            r = r.child(
                match hit {
                    Some(h) => d.child(h, None),
                    None => d,
                }
                .done(),
                None,
            );
        }
        if can {
            let b = dashed("＋ ルールを足す", true).h(u(28.)).text_size(u(fs::SM)).id("pkRule").cursor_pointer();
            let b = b.on_click(cx.listener(|me, _, _, cx| {
                if let Some(g) = me.pair.group() {
                    g.rules.push(eg::Rule { op: "prefix".into(), value: String::new() });
                }
                cx.notify();
            }));
            r = r.child(b, Some("pkRule".into()));
        }
        r.done()
    }

    fn group_equips(&self, data: &Value, g: &eg::Draft, names: &[String], window: &Window, cx: &mut Cx) -> Div {
        let can = self.pair_can();
        let (n, rest) = g.total(names);
        let mut top = Row::new(div().flex().w_full().items_center().gap(u(10.)).text_size(u(13.)));
        top = top.child(div().flex().child(bold(n)).child(rest), None);
        if let Some(st) = self.pair.ins.get("find") {
            let f = find_field(st, (28., 13.), focus(st, cx).is_focused(window), true).w(u(190.));
            top = top.child(f, Some("pf=find".into()));
        }
        let mut r = Row::new(div().flex().flex_wrap().gap(u(6.)).flex_1().min_w_0()).child(top.done(), None);
        let chips = eg::chips(data, g, names, &self.pair.find);
        if chips.is_empty() {
            r = r.child(small("当たる設備がありません"), None);
        }
        for c in chips {
            r = r.children([self.pair_chip(c, can, cx)]);
        }
        let t = "≈ ルールで入る設備・どれも、作業実績・設備マスタ・データ元（仕掛など）に出てくる設備です";
        r.child(small(t).w_full(), None).done()
    }

    /// 設備の札（入切）。
    fn pair_chip(&self, c: eg::Chip, can: bool, cx: &mut Cx) -> (Btn, Option<SharedString>) {
        let id = probe::id("pq", Some(&c.name));
        let d = div().id(id.clone()).flex().flex_none().items_center().gap(u(3.)).h(u(26.)).px(u(10.)).rounded(u(13.)).border_1();
        let d = d.text_size(u(fs::SM));
        let d = match (c.on, c.out) {
            (true, _) => {
                d.bg(hex(pal::H_INPUT)).border_color(hex(pal::H_INPUT)).text_color(hex(pal::ON_FILL)).font_weight(FontWeight::BOLD)
            }
            (_, true) => d.bg(hex(pal::SURFACE)).border_dashed().border_color(hex(pal::FAINT)).text_color(hex(pal::QUIET)).line_through(),
            _ => d.bg(hex(pal::SURFACE)).border_color(hex(pal::LINE)).text_color(hex(pal::MUTED)),
        };
        let d = d.when(c.rule, |d| d.child("≈")).child(c.name.clone());
        let d = if c.tip.is_empty() { d } else { tip(d, c.tip) };
        if !can {
            return (d, Some(id));
        }
        let name = c.name;
        let d = d.cursor_pointer().when(!c.on, |d| d.hover(|s| s.border_color(hex(pal::H_INPUT)).text_color(hex(pal::INK))));
        (d.on_click(cx.listener(move |me, _, _, cx| me.pair_tap(&name, cx))), Some(id))
    }

    /// カードの下の段（長い欄を送っても、いつも見える）。
    fn pair_foot(&self, now: &Draft, cx: &mut Cx) -> Div {
        let d = div().flex().flex_none().items_center().gap(u(8.)).mt(u(10.)).mr(u(ROLL)).py(u(10.)).border_t_1();
        let mut r = Row::new(d.border_color(hex(pal::LINE_SOFT)));
        if !self.can_write() {
            return r.child(small(&m::read_only_why(&self.me)), None).done();
        }
        let (down, busy) = (self.down(), self.saving);
        if now.id().is_some() {
            // 面を送って名の欄が隠れても、どれを直しているかが分かるように、名で言う
            let name = self.pair.now.as_ref().map_or(now.name(), |n| n.1.name());
            let t = format!("「{}」を消す", crate::model::xlsx::cut(name, 16));
            let b = if down {
                tip(ghost_off(t.clone()).id("pkDel"), super::rows::DOWN)
            } else {
                let b = ghost_btn(t).text_color(hex(pal::DANGER)).border_color(hex(pal::DANGER_LINE)).id("pkDel").cursor_pointer();
                tip(b.on_click(cx.listener(|me, _, _, cx| me.pair_ask(cx))), "確かめてから消します")
            };
            r = r.child(b, Some("pkDel".into()));
        }
        r = r.child(div().flex_1(), None);
        if self.pair.dirty() {
            let b = ghost_btn("元に戻す").id("pkUndo").cursor_pointer().on_click(cx.listener(|me, _, _, cx| {
                if let Some((now, was)) = &mut me.pair.now {
                    *now = was.clone();
                }
                me.pair.ins.clear();
                me.pair.cv.outs.clear();
                me.pair.said = None;
                cx.notify();
            }));
            r = r.child(tip(b, "直した所を、開いたときの内容に戻します"), Some("pkUndo".into()));
        }
        let t = if now.id().is_some() { "保存" } else { "足す" };
        let b = if down || busy {
            let (t, why) = if busy { ("保存しています…", "保存しています") } else { (t, super::rows::DOWN) };
            tip(primary_btn_off(t).h(u(34.)).id("pkSave"), why)
        } else {
            let b = primary_btn(t).h(u(34.)).px(u(22.)).id("pkSave").cursor_pointer();
            tip(b.on_click(cx.listener(|me, _, _, cx| me.pair_save(None, cx))), "保存します（Ctrl+Enter）")
        };
        r.child(b, Some("pkSave".into())).done()
    }

    pub(super) fn pair_shown(&self) -> Value {
        let (Some(data), Some((now, _))) = (self.pair.data.get(&self.tab), &self.pair.now) else { return Value::Null };
        let said = self.pair.said.as_ref().map(|s| &s.1);
        let base = json!({"new": now.id().is_none(), "name": now.name(), "said": said, "delete": now.id().is_some() && self.pair_can(), "save": self.pair_can()});
        let more = match now {
            Draft::Shift(d) => {
                let list: Vec<_> = data["items"].as_array().into_iter().flatten().map(sh::line).collect();
                let list: Vec<_> = list.into_iter().map(|(id, a, b)| json!([a, b, self.sel == Some(id)])).collect();
                let segs = d.segs.iter().map(|g| {
                    let off = g.cross().then(|| g.off.or(data["dayOffsetDefault"].as_i64()));
                    json!([g.name, g.start, g.end, g.cross(), off])
                });
                let segs: Vec<_> = segs.collect();
                let bars: Vec<_> = d.segs.iter().flat_map(|g| g.pieces()).map(|(x, w)| [pct(x), pct(w)]).collect();
                json!({"list": list, "equips": self.names().iter().map(|n| json!([n, d.equipment.contains(n)])).collect::<Vec<_>>(),
                    "sum": d.equip_words(), "cover": sh::cover_words(&d.segs), "bars": bars, "segs": segs})
            }
            Draft::Group(g) => {
                let names = self.names();
                let sets = eg::lines(data).into_iter().map(|(set, v)| {
                    let v: Vec<_> = v.into_iter().map(|(id, a, b, n)| json!([a, b, n, self.sel == Some(id)])).collect();
                    json!([set, v])
                });
                let sets: Vec<_> = sets.collect();
                let chips: Vec<_> =
                    eg::chips(data, g, &names, &self.pair.find).into_iter().map(|c| json!([c.name, c.on, c.rule, c.out, c.tip])).collect();
                let rules: Vec<_> = g.rules.iter().enumerate().map(|(i, r)| json!([r.value, r.op, g.hits(i, &names)])).collect();
                let (a, b) = g.total(&names);
                json!({"list": sets, "set": g.set, "note": g.note, "rules": rules, "sum": format!("{a}{b}"), "equips": chips})
            }
            Draft::Conv(c) => self.conv_shown(data, c),
        };
        json!({"base": base, "more": more})
    }
}

const TIME: f32 = 72.;
const NEXT: f32 = 30.;
const SEG: f32 = 180.;
const DAY: f32 = 218.;
const ACTS: f32 = 84.;

/// 帯の割合（1 万分の 1 まで）。
fn pct(v: f32) -> f64 {
    (v as f64 * 10000.).round() / 10000.
}

fn focus(st: &Entity<InputState>, cx: &Cx) -> FocusHandle {
    st.read(cx).focus_handle(cx)
}

fn bold(t: String) -> Div {
    div().flex_none().font_weight(FontWeight::BOLD).child(t)
}

fn small(t: &str) -> Div {
    div().text_size(u(fs::SM)).line_height(u(19.)).text_color(hex(pal::MUTED)).child(t.to_string())
}

/// 欄の 1 段（名を左に置く。mid: 名を真ん中にそろえる 1 段の欄か）。
fn field(name: &'static str, mid: bool) -> Div {
    let t = div().flex_none().w(u(NAME)).text_size(u(fs::SM)).font_weight(FontWeight::BOLD).text_color(hex(pal::MUTED));
    let d = div().flex().gap(u(10.)).child(t.child(name));
    if mid {
        d.items_center()
    } else {
        d.items_start()
    }
}

fn seg_head() -> Div {
    let t = |w: f32, t: &'static str| div().flex_none().w(u(w)).child(t);
    let d = div().flex().items_center().gap(u(8.)).text_size(u(fs::XS)).font_weight(FontWeight::BOLD).text_color(hex(pal::MUTED));
    let day = div().id("pk-day").flex_none().w(u(DAY)).child("日付の数え方");
    let d = d.child(div().flex_none().w(u(12.))).child(div().flex_1().min_w(u(90.)).max_w(u(SEG)).child("区分の名称"));
    d.child(t(TIME, "開始")).child(t(14., "")).child(t(TIME, "終了")).child(t(NEXT, "")).child(tip(day, DAY_NOTE)).child(t(ACTS, ""))
}

/// 24 時間の帯（どの時間帯がどの区分か）と、すき間・重なりの言葉。位置は帯の幅の割合（w は名が入るかを見るだけ）。
fn day_bar(segs: &[sh::Seg], w: f32) -> Div {
    let ticks = (1..24).map(|h| {
        let big = h % 6 == 0;
        div().absolute().top_0().bottom_0().left(relative(h as f32 / 24.)).w(gpui::px(1.)).bg(hex(if big { 0xb9c6d1 } else { pal::LINE }))
    });
    let parts = segs.iter().enumerate().flat_map(|(i, g)| {
        g.pieces().into_iter().enumerate().map(move |(n, (x, l))| {
            let d =
                div().id(SharedString::from(format!("pk-bar{i}-{n}"))).absolute().top(u(3.)).bottom(u(3.)).left(relative(x)).w(relative(l));
            let d = d.flex().items_center().justify_center().overflow_hidden().rounded(u(3.)).bg(hex(COLORS[i % COLORS.len()]));
            let d = d.text_size(u(fs::XS)).font_weight(FontWeight::BOLD).text_color(hex(pal::INK));
            // 名が入る幅のある片にだけ、名を書く
            let d = d.when(w * l > 15. * g.name.chars().count() as f32 + 8., |d| d.child(g.name.clone()));
            tip(d, format!("{} {}〜{}", g.name, g.start, g.end))
        })
    });
    let bar = div().relative().w_full().h(u(26.)).rounded(u(5.)).bg(hex(pal::SURFACE_4)).children(ticks).children(parts);
    // 目盛りの字は、その時刻の真下に置く（両端は帯の端にそろえる）
    let hours = [0, 6, 12, 18, 24].into_iter().map(|h| {
        let d = div().absolute().top_0().w(u(40.)).child(format!("{h}時"));
        match h {
            0 => d.left_0(),
            24 => d.right_0().text_right(),
            _ => d.left(relative(h as f32 / 24.)).ml(u(-20.)).text_center(),
        }
    });
    let scale = div().relative().w_full().h(u(16.)).text_size(u(fs::XS)).text_color(hex(pal::MUTED)).children(hours);
    let (warn, t) = sh::cover_words(segs);
    let t = div().flex().gap(u(5.)).text_size(u(fs::SM)).text_color(hex(if warn { pal::WARN_INK } else { pal::OK })).child(if warn {
        format!("⚠ {t}")
    } else {
        format!("{}{t}", if segs.is_empty() { "" } else { "✓ " })
    });
    div().flex().flex_col().gap(u(3.)).child(bar).child(scale).child(t)
}

fn lead(t: Tab) -> &'static str {
    match t {
        Tab::Conv => "上から順に見て、最初に当たった行の値を出します（行の中は「かつ」、セルの中は「または」）。直すと、全員の一覧にすぐ効きます。",
        Tab::Shifts => "直の時間帯を決めると、作業実績を「日＋直ごと」に数えられます（作業開始の時刻が入る直で数えます）。設備を選んだ体系は、その設備では全設備共通の体系より先に使います。",
        _ => "いくつかの設備を 1 つのグループにして、ダッシュボードで合算やグループごとの小計を出します（「出し方」の「グループ合算」、または行・列の「設備グループ」）。直すと、そのまとめ方を使うパネルにすぐ効きます。",
    }
}

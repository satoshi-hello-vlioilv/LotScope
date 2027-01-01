//! 一覧の「保存した見方」の描く所（段 G3-3d）: 「プリセット ▾」の面で、いまの形に名前を付けて残し、呼び出し、整える。決まりは model::listview。

use super::list::ListView;
use super::listpreset::{del_btn, row_btn, Open, Title, MOVED};
use crate::memo;
use crate::model::list::keep_sorts;
use crate::model::listpreset::{self as lp, Entry, Kind, Vm};
use crate::model::listslicer as sl;
use crate::model::listview::{self as lv, Shape};
use crate::model::tabs;
use crate::probe::{self, Row};
use crate::theme::{pal, u};
use crate::widgets::{ghost_btn, hex, line, link_btn, plain_field, primary_btn, primary_btn_off};
use gpui::prelude::*;
use gpui::{div, Context, Div, FontWeight, MouseButton, Window};
use serde_json::Value;

type Cx<'a> = Context<'a, ListView>;

/// 整える並びの列の幅（名・上書き・削除・呼び出す）
const COLS: [f32; 4] = [160., 118., 66., 72.];
const AGAIN: &str = "上書きする";

fn small(t: impl Into<gpui::SharedString>) -> Div {
    div().text_size(u(12.)).text_color(hex(pal::MUTED)).child(t.into())
}

fn now_text() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

impl ListView {
    /// いまの一覧の形。
    pub(super) fn shape(&self) -> Shape {
        Shape {
            conds: self.cond.fs.clone(),
            sorts: self.sorts.clone(),
            arrange: tabs::memo(&self.ui_state, lv::ARRANGE),
            slicer: self.slicer_memo(),
            search: self.search.clone(),
            pivot: self.pivot.p.state(),
            work: if self.src.is_work() { self.work_conf().view() } else { Value::Null },
        }
    }

    fn now_view(&self) -> Value {
        lv::captured(&self.shape(), &self.scope())
    }

    fn keep_views(&mut self, all: &Value, cx: &mut Cx) {
        memo::set(cx, &mut self.ui_state, lv::VIEWS, all);
        self.preset.sure = None;
        cx.notify();
    }

    fn views_memo(&self) -> Value {
        tabs::memo(&self.ui_state, lv::VIEWS)
    }

    /// 残した形から変えている所の名（見方でなければ空）。
    pub(super) fn view_moved(&self, e: &Entry) -> Vec<&'static str> {
        if e.kind != Kind::View {
            return Vec::new();
        }
        lv::differs(&e.view, &self.shape(), &self.scope(), |c| self.known(c))
    }

    /// その見方に済んだ事の知らせ（行の中に出す）。
    pub(super) fn view_done(&self, e: &Entry) -> Option<Div> {
        let (_, t, ok) = self.preset.done.as_ref().filter(|(id, ..)| e.kind == Kind::View && e.view["id"] == id.as_str())?;
        let ink = if *ok { pal::LL_TEAL_DARK } else { pal::AMBER_INK };
        Some(div().text_size(u(12.)).line_height(u(18.)).font_weight(FontWeight::BOLD).text_color(hex(ink)).child(t.clone()))
    }

    /// 見方を呼び出す: 条件・並べ替え・まとめ・スライサー・検索を、残した形にまるごと入れ替える。
    pub(super) fn view_apply(&mut self, v: &Value, window: &mut Window, cx: &mut Cx) {
        let s = lv::applied(v, &self.shape(), &self.scope(), |c| self.known(c));
        self.stop_search();
        self.search = s.search.clone();
        self.field.update(cx, |f, cx| f.set_value(s.search, window, cx));
        self.sorts = s.sorts;
        let sorts = keep_sorts(&tabs::memo(&self.ui_state, crate::model::list::SORTS), &self.scope(), &self.sorts);
        for (k, v) in [(crate::model::list::SORTS, &sorts), (lv::ARRANGE, &s.arrange), (sl::KEY, &s.slicer)] {
            if !v.is_null() {
                memo::set(cx, &mut self.ui_state, k, v);
            }
        }
        if self.src.is_work() {
            self.work_wear(&s.work, cx);
        }
        self.pivot_put(&s.pivot, cx);
        self.slicer_undraft();
        self.set_conds(s.conds, cx);
    }

    /// 打っている名で決める（新しく残す・同じ名なら上書き・付け直す）。
    pub(super) fn view_named(&mut self, cx: &mut Cx) {
        let Some(name) = lv::name(&self.preset.name.read(cx).value()) else {
            // 空のまま付け直しをやめたら、前の名のまま
            if self.preset.title.as_ref().is_some_and(|t| *t != Title::New) {
                self.preset.title = None;
                cx.notify();
            }
            return;
        };
        let all = self.views_memo();
        match self.preset.title.take() {
            // 同じ名が 2 つ並ぶと見分けられないので、付け直さずに知らせる
            Some(Title::Of(id)) => match lv::renamed(&all, &self.scope(), &id, &name) {
                None => {
                    self.preset.done = Some((id, format!("「{name}」はほかの見方の名なので、変えていません"), false));
                    cx.notify();
                }
                Some(all) => {
                    let same = all == self.views_memo();
                    self.preset.done = (!same).then(|| (id, "✓ 名を変えました".into(), true));
                    self.keep_views(&all, cx);
                }
            },
            Some(Title::New) => {
                let was = lv::named(&all, &self.scope(), &name).and_then(|v| v["id"].as_str()).map(str::to_string);
                let id = was.clone().unwrap_or_else(|| format!("v{:x}", chrono::Local::now().timestamp_millis()));
                let now = self.now_view();
                let all = match was {
                    Some(_) => lv::overwritten(&all, &id, &now, &now_text()),
                    None => lv::added(&all, &self.scope(), &id, &name, &now, &now_text()),
                };
                self.keep_views(&all, cx);
                self.preset_select(&format!("v:{id}"), cx);
                self.preset_close(cx);
            }
            None => {}
        }
    }

    /// いまの形で上書きする（1 回目は確かめる）。
    fn view_over(&mut self, id: &str, cx: &mut Cx) {
        let key = format!("o:{id}");
        if self.preset.sure.as_ref() != Some(&key) {
            (self.preset.sure, self.preset.done) = (Some(key), None);
            return cx.notify();
        }
        let all = lv::overwritten(&self.views_memo(), id, &self.now_view(), &now_text());
        self.preset.done = Some((id.into(), "✓ いまの形で上書きしました".into(), true));
        self.keep_views(&all, cx);
    }

    fn view_title(&mut self, t: Title, text: String, window: &mut Window, cx: &mut Cx) {
        self.preset.name.update(cx, |f, cx| {
            f.set_value(text, window, cx);
            f.focus(window, cx);
        });
        (self.preset.title, self.preset.sure, self.preset.done) = (Some(t), None, None);
        cx.notify();
    }

    fn name_field(&self, window: &Window, cx: &mut Cx) -> Div {
        let focused = gpui::Focusable::focus_handle(self.preset.name.read(cx), cx).is_focused(window);
        plain_field(&self.preset.name, 30., 13., focused)
    }

    /// 切り替えの面の下: いまの形に入っている物と、名前を付けて保存するボタン。
    pub(super) fn view_now(&self, now: &[String], vm: &Vm, window: &Window, cx: &mut Cx) -> Div {
        let head = div().flex().items_baseline().gap(u(8.));
        let head = head.child(div().text_size(u(12.)).font_weight(FontWeight::BOLD).text_color(hex(pal::MUTED)).child("いまの形"));
        let head = head.child(small("保存すると入る物（列の並び・幅は入りません）"));
        let mine = self.preset_entries().into_iter().find(|e| e.kind == Kind::View && e.name == vm.name && vm.note == MOVED);
        let moved = mine.as_ref().map(|e| self.view_moved(e)).unwrap_or_default();
        let tags = div().flex().flex_wrap().gap(u(6.)).children(now.iter().map(|t| {
            let none = t.ends_with("なし");
            // 残した形から変えた物は、色と字で分ける
            if moved.iter().any(|k| t.starts_with(k)) {
                let d = div().flex().items_center().h(u(22.)).max_w(u(300.)).px(u(8.)).rounded(u(6.)).text_size(u(12.));
                let d = d.bg(hex(pal::AMBER_SOFT)).text_color(hex(pal::AMBER_INK)).font_weight(FontWeight::BOLD);
                return d.child(line(format!("{t}（変更）")));
            }
            let d = div().flex().items_center().h(u(22.)).max_w(u(260.)).px(u(8.)).rounded(u(6.)).text_size(u(12.)).child(line(t.clone()));
            if none {
                d.bg(hex(pal::SURFACE_4)).text_color(hex(pal::MUTED))
            } else {
                d.bg(hex(pal::LL_PALE)).text_color(hex(pal::LL_TEAL_DARK)).font_weight(FontWeight::BOLD)
            }
        }));
        let mut acts = Row::new(div().flex().items_center().gap(u(8.)));
        let mut note = None;
        if self.preset.title == Some(Title::New) {
            let name = lv::name(&self.preset.name.read(cx).value());
            let twin = name.as_ref().is_some_and(|n| lv::named(&self.views_memo(), &self.scope(), n).is_some());
            let ok = if name.is_some() { primary_btn(if twin { "上書きする" } else { "保存" }) } else { primary_btn_off("保存") };
            // 押した時に決める（放すまで待つと、欄の焦点が先に外れる）
            let ok = ok.flex_none().cursor_pointer().on_mouse_down(MouseButton::Left, cx.listener(|me, _, _, cx| me.view_named(cx)));
            let stop = link_btn("やめる").id("ll-vstop").cursor_pointer().on_click(cx.listener(|me, _, _, cx| {
                me.preset.title = None;
                cx.notify();
            }));
            acts = acts.child(self.name_field(window, cx).flex_1(), Some("pv-name".into())).child(ok, Some("pv-ok".into()));
            acts = acts.child(stop, Some("pv-stop".into()));
            note = twin.then_some("同じ名の見方があります。いまの形で上書きします");
        } else {
            let b = ghost_btn("＋ 名前を付けて保存").id("ll-vsave").cursor_pointer();
            let b = b.on_click(cx.listener(|me, _, w, cx| me.view_title(Title::New, String::new(), w, cx)));
            acts = acts.child(b, Some("llViewSave".into()));
            if let Some(id) = mine.and_then(|e| e.view["id"].as_str().map(str::to_string)) {
                let sure = self.preset.sure == Some(format!("o:{id}"));
                let b = ghost_btn("").child(line(if sure { AGAIN.into() } else { format!("「{}」を上書き", vm.name) }).max_w(u(220.)));
                let b =
                    b.when(sure, |d| d.border_color(hex(pal::AMBER_INK)).text_color(hex(pal::AMBER_INK))).id("ll-vover").cursor_pointer();
                acts = acts.child(b.on_click(cx.listener(move |me, _, _, cx| me.view_over(&id, cx))), Some("pv-over".into()));
            }
        }
        let d = div().flex().flex_col().gap(u(8.)).pt(u(10.)).border_t_1().border_color(hex(pal::LINE_SOFT));
        d.child(head).child(tags).child(acts.done()).children(note.map(|t| small(t).text_color(hex(pal::AMBER_INK))))
    }

    /// 整える面の、保存した見方の並び: 名・入っている物・上書き・削除。
    pub(super) fn view_edits(&self, vm: &Vm, window: &Window, cx: &mut Cx) -> Option<Div> {
        let all: Vec<_> = self.preset_entries().into_iter().filter(|e| e.kind == Kind::View).collect();
        if all.is_empty() {
            return None;
        }
        let head = div().flex().items_center().gap(u(8.)).px(u(8.)).pb(u(4.));
        let head = head.child(small("保存した見方").flex_none().w(u(COLS[0]))).child(small("入っている物"));
        let mut out = div().flex().flex_col().child(head);
        for (i, e) in all.into_iter().enumerate() {
            let name = |k: &str| Some(probe::id(k, Some(&i.to_string())));
            let id = e.view["id"].as_str().unwrap_or("").to_string();
            let d = div().flex().items_center().gap(u(8.)).min_h(u(38.)).px(u(8.)).border_t_1().border_color(hex(pal::LINE_SOFT));
            let mut d = Row::new(d);
            if self.preset.title == Some(Title::Of(id.clone())) {
                d = d.child(self.name_field(window, cx).w(u(COLS[0])), name("vw-name"));
            } else {
                let (mine, was) = (id.clone(), e.name.clone());
                let n = div().id(("ll-vwn", i)).flex().items_center().w(u(COLS[0])).h(u(28.)).px(u(8.)).rounded(u(6.)).border_1();
                let n = n.border_color(hex(pal::LINE)).bg(hex(pal::SURFACE)).cursor_text().hover(|s| s.border_color(hex(pal::H_INPUT)));
                let n = n.font_weight(FontWeight::BOLD).child(line(e.name.clone()));
                let n = n.on_click(cx.listener(move |me, _, w, cx| me.view_title(Title::Of(mine.clone()), was.clone(), w, cx)));
                d = d.child(n, name("vw-name"));
            }
            // 入っていない物は書かない（1 行で読めるように）
            let has: Vec<String> = lv::tags(&e.view).into_iter().filter(|t| !t.ends_with("なし")).collect();
            let has = if has.is_empty() { "絞り込みも並べ替えも無い形".to_string() } else { has.join("・") };
            d = d.child(div().flex_1().min_w_0().child(small(has).line_clamp(2).line_height(u(18.))).children(self.view_done(&e)), None);
            // いまの形と同じ物は、呼び出しても変わらないので印だけ
            if vm.name == e.name && vm.note.is_empty() {
                let t = small("適用中").text_color(hex(pal::LL_TEAL_DARK));
                d = d.child(div().flex().flex_none().justify_center().w(u(COLS[3])).child(t), None);
            } else {
                let to = e.clone();
                let b = row_btn("呼び出す", COLS[3]).id(("ll-vwa", i)).cursor_pointer();
                let b = b.on_click(cx.listener(move |me, _, w, cx| {
                    me.preset_switch(Some(to.clone()), w, cx);
                    // 整えている途中なので、面は開いたまま
                    me.preset_show(Some(Open::Edit), cx);
                }));
                d = d.child(b, name("vw-apply"));
            }
            let sure = |k: &str| self.preset.sure.as_deref() == Some(format!("{k}:{id}").as_str());
            let (over, del) = (sure("o"), sure("v"));
            let mine = id.clone();
            let b = row_btn(if over { AGAIN } else { "いまの形で上書き" }, COLS[1]);
            let b = b.when(over, |d| d.border_color(hex(pal::AMBER_INK)).text_color(hex(pal::AMBER_INK)).font_weight(FontWeight::BOLD));
            let b = b.id(("ll-vwo", i)).cursor_pointer().on_click(cx.listener(move |me, _, _, cx| me.view_over(&mine, cx)));
            d = d.child(b, name("vw-put"));
            let b = del_btn(del, COLS[2]).id(("ll-vwd", i)).cursor_pointer();
            let b = b.on_click(cx.listener(move |me, _, _, cx| {
                let key = format!("v:{id}");
                if me.preset.sure.as_ref() != Some(&key) {
                    (me.preset.sure, me.preset.done) = (Some(key), None);
                    return cx.notify();
                }
                me.keep_views(&lp::removed(&me.views_memo(), &id), cx);
            }));
            out = out.child(d.child(b, name("vw-del")).done());
        }
        Some(out)
    }
}

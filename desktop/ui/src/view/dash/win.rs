//! 稼働のガントの横の範囲の動き（段 G2c-4f。今の画面の dashboard-ops.js の winOpen・winEmit と dashboard.js の gwin）。
//! 添え書きの行の札と面のどちらも、押した札の名前から次の範囲を決めて（model::win::act）この PC の見え方（tpa.dash.v1 の gwin）に覚え、
//! そのパネルだけを引き直す（組みは替えない）。面は変えるとすぐ効き、Esc・外の押下で閉じる。

use super::Dashboard;
use crate::model::pop::{self, Cal, Kind};
use crate::model::win::{self, WinIn};
use crate::model::{screen, slice};
use crate::probe;
use gpui::{Bounds, Context, Pixels, Window};
use serde_json::{Map, Value};

type Cx<'a> = Context<'a, Dashboard>;

impl Dashboard {
    /// 添え書きの行の札を押した（ow-open は面を開く・閉じる）。
    pub(super) fn win_chip(&mut self, panel: &str, key: &str, window: &mut Window, cx: &mut Cx) {
        let Some(k) = key.strip_prefix("ow-open=") else { return self.win_act(panel, key, window, cx) };
        let next = WinIn { panel: panel.to_string(), fix: k == "fix", ..WinIn::default() };
        if self.input.pop == Some(Kind::Win) && self.input.win.as_ref().is_some_and(|w| (&w.panel, w.fix) == (&next.panel, next.fix)) {
            return self.close_pop(cx);
        }
        self.input.pop = Some(Kind::Win);
        self.input.win = Some(next);
        self.input.menu = None;
        self.input.confirm.clear();
        self.pop_at = self.win_anchor(cx);
        self.win_sync(true, window, cx);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    fn win_act(&mut self, panel: &str, key: &str, window: &mut Window, cx: &mut Cx) {
        let next = screen::win_state(&self.input, panel).and_then(|st| win::act(key, &st));
        if let Some(w) = next {
            self.win_put(panel, w, cx);
            self.win_sync(true, window, cx);
        }
    }

    /// 範囲を覚えて引き直す（Null は組んだままに戻す）。
    fn win_put(&mut self, panel: &str, w: Value, cx: &mut Cx) {
        let (did, memo, _, _) = self.here();
        let mut mine: Map<String, Value> = memo["gwin"][did.as_str()].as_object().cloned().unwrap_or_default();
        if w.is_null() {
            mine.remove(panel);
        } else {
            mine.insert(panel.to_string(), w);
        }
        self.remember(slice::put(&memo, "gwin", &did, (!mine.is_empty()).then_some(Value::Object(mine))), cx);
    }

    /// 面の中で押した札・選ぶ欄。
    pub(super) fn win_pop(&mut self, key: &str, window: &mut Window, cx: &mut Cx) {
        let Some(w) = self.input.win.as_mut() else { return };
        if let Some(edge) = key.strip_prefix("ow-hh=") {
            w.sel = if w.sel == edge { String::new() } else { edge.to_string() };
            return cx.notify();
        }
        if let Some((edge, h)) = key.strip_prefix("opt:ow-hh=").and_then(|k| k.split_once('|')) {
            w.sel.clear();
            let hour = h.parse().ok();
            return self.win_typed(if edge == "from" { (hour, None) } else { (None, hour) }, window, cx);
        }
        // 日の欄の暦: 開く・閉じる・月を送る・日を選ぶ
        if let Some(edge) = key.strip_prefix("ow-cal=") {
            let day = if edge == "from" { &self.fields.from } else { &self.fields.to }.read(cx).value().replace('/', "-");
            w.cal = (w.cal.as_ref().map(|c| c.0.as_str()) != Some(edge))
                .then(|| (edge.to_string(), Cal { month: day.get(..7).unwrap_or("").to_string(), from: String::new() }));
            return cx.notify();
        }
        if let Some(n) = key.strip_prefix("ow-calm=").and_then(|n| n.parse().ok()) {
            if let Some(c) = w.cal.as_mut() {
                c.1 = pop::cal_move(&c.1, n);
            }
            return cx.notify();
        }
        if let Some(day) = key.strip_prefix("ow-day=") {
            let Some((edge, _)) = w.cal.take() else { return };
            let field = if edge == "from" { self.fields.from.clone() } else { self.fields.to.clone() };
            Self::set_field(&field, &day.replace('-', "/"), window, cx);
            return self.win_typed((None, None), window, cx);
        }
        let panel = w.panel.clone();
        self.win_act(&panel, key, window, cx);
    }

    /// 日時の欄を読んで効かせる（日の欄に打った・時を選んだ）。読めない間は何もしない。
    pub(super) fn win_typed(&mut self, hour: (Option<u32>, Option<u32>), window: &mut Window, cx: &mut Cx) {
        let Some(i) = self.input.win.clone().filter(|i| i.fix) else { return };
        let Some(st) = screen::win_state(&self.input, &i.panel) else { return };
        let v = win::pop(&i, &st);
        let [a, b] = &v.edges[..] else { return };
        let (from, to) = (self.fields.from.read(cx).value().to_string(), self.fields.to.read(cx).value().to_string());
        let next = win::typed((&from, hour.0.unwrap_or(a.hour)), (&to, hour.1.unwrap_or(b.hour)));
        if let Some(w) = next.filter(|w| *w != st.w) {
            self.win_put(&i.panel, w, cx);
        }
        if hour != (None, None) {
            self.win_sync(true, window, cx);
        }
        cx.notify();
    }

    /// 日の欄を、いまの範囲にそろえる（面を開いた時・札でずらした時・答えが届いた時。force でなければ打っている欄は触らない）。
    pub(super) fn win_sync(&mut self, force: bool, window: &mut Window, cx: &mut Cx) {
        let Some(i) = self.input.win.as_ref().filter(|i| i.fix) else { return };
        let Some(st) = screen::win_state(&self.input, &i.panel) else { return };
        for e in win::pop(i, &st).edges {
            let field = if e.key == "from" { self.fields.from.clone() } else { self.fields.to.clone() };
            let want = e.date.replace('-', "/");
            if (force || self.fields.focused != Some(field.entity_id())) && field.read(cx).value() != want.as_str() {
                Self::set_field(&field, &want, window, cx);
            }
        }
    }

    /// 開いている面の札のいまの置き場（描き直すと添え書きの長さが変わって動く）。
    pub(super) fn win_anchor(&self, cx: &gpui::App) -> Option<Bounds<Pixels>> {
        let w = self.input.win.as_ref()?;
        let id = |k: &str| probe::id("ow-bar", Some(&format!("{}:ow-open={k}", w.panel)));
        cx.try_global::<probe::Probes>()?.0.get(id(if w.fix { "fix" } else { "now" }).as_str()).copied()
    }
}

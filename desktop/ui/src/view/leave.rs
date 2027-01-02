//! 保存していない変更の確かめの窓（今の画面の unsaved.js）: 移る先・何が保存されていないか・[保存して進む][保存せずに進む][戻る] と、
//! 押した後に何が起きるか。マスタ管理の中と、画面の枠（終了・開き直す）で同じ物を使う。最初に選んでいるのは「戻る」（いちばん安全）。

use crate::model::master::polite;
use crate::probe::{self, Row};
use crate::theme::{fs, pal, u};
use crate::widgets::{alpha, drop_shadow, ghost_btn, hex, primary_btn, primary_btn_off, ringed, topped};
use gpui::prelude::*;
use gpui::{div, App, Div, FontWeight, Window};
use serde_json::{json, Value};
use std::rc::Rc;

/// 画面が持っている、保存していない下書き。
pub struct Draft {
    pub name: String,
    /// いま保存できるか
    pub can: bool,
    /// 保存の答えを待っている
    pub busy: bool,
}

/// 押したボタンの名（save・discard・back）を渡す先。
pub type Press = Rc<dyn Fn(&'static str, &mut Window, &mut App)>;

pub struct Card {
    what: String,
    names: Vec<String>,
    can: bool,
    /// キーで選んでいるボタン
    at: usize,
    pub err: String,
    pub busy: bool,
}

impl Card {
    /// what: 「マスタ管理を閉じる」のような、進む先。can: 全部をいま保存できるか
    pub fn new(what: String, names: Vec<String>, can: bool) -> Self {
        Self { what, names, can, at: if can { 2 } else { 1 }, err: String::new(), busy: false }
    }

    /// ボタンの名と、押した後の一言（上から）。
    fn btns(&self) -> Vec<(&'static str, String)> {
        let save = self.can.then(|| ("save", format!("保存してから{}", polite(&self.what))));
        save.into_iter().chain([("discard", "直した所は消えます".into()), ("back", "この画面に残ります".into())]).collect()
    }

    /// キーを受ける → 押したボタン。
    pub fn key(&mut self, key: &str, shift: bool) -> Option<&'static str> {
        let btns = self.btns();
        let n = btns.len();
        match key {
            "escape" => return Some("back"),
            "tab" | "down" | "right" if !shift => self.at = (self.at + 1) % n,
            "tab" | "up" | "left" => self.at = (self.at + n - 1) % n,
            "enter" | "space" => return Some(btns[self.at].0),
            _ => {}
        }
        None
    }

    /// 保存を始める。
    pub fn start(&mut self) {
        (self.busy, self.err) = (true, String::new());
    }

    /// 保存できなかった: 知らせて「戻る」を選ばせる。
    pub fn failed(&mut self, name: &str) {
        self.err = format!("「{name}」を保存できませんでした。画面の知らせを確かめてください。");
        (self.busy, self.at) = (false, self.btns().len() - 1);
    }

    /// 窓（後ろを暗くして、真ん中に）。
    pub fn draw(&self, press: Press) -> Div {
        div().absolute().inset_0().occlude().flex().items_center().justify_center().bg(alpha(0x121e2c, 0.5)).child(self.card(press))
    }

    fn card(&self, press: Press) -> Div {
        let rows = self.btns().into_iter().enumerate().map(|(i, (key, small))| {
            let b = match key {
                "save" if self.busy => primary_btn_off("保存しています…"),
                "save" => primary_btn("保存して進む"),
                "discard" => ghost_btn("保存せずに進む").text_color(hex(0xa33a2c)),
                _ => ghost_btn("戻る"),
            };
            let b = b.h(u(34.)).justify_center().cursor_pointer();
            let b = if self.at == i { ringed(b, pal::H_INPUT) } else { b };
            let (id, press) = (probe::id("us", Some(key)), press.clone());
            let b = b.id(id.clone()).on_click(move |_, w, cx| press(key, w, cx));
            let b = Row::new(div().flex_none().w(u(150.)).flex().flex_col()).child(b, Some(id)).done();
            let small = div().text_size(u(fs::SM)).text_color(hex(0x4b5a68)).child(small);
            div().flex().items_center().gap(u(12.)).child(b).child(small)
        });
        let sign = div().flex().flex_none().items_center().justify_center().size(u(24.)).rounded(u(12.)).bg(hex(pal::AMBER_SOFT));
        let sign = sign.font_weight(FontWeight::EXTRA_BOLD).text_color(hex(pal::WARN_INK)).child("!");
        let head = div().flex().items_center().gap(u(10.)).child(sign);
        let head = head.child(div().text_size(u(16.)).font_weight(FontWeight::BOLD).child(TITLE));
        let names = self.names.iter().map(|n| div().child(format!("・{n}")));
        let list = div().mt(u(6.)).font_weight(FontWeight::BOLD).children(names);
        let bad = (!self.err.is_empty())
            .then(|| div().mt(u(8.)).text_color(hex(pal::DANGER)).font_weight(FontWeight::BOLD).child(self.err.clone()));
        let body = div().pl(u(34.)).mt(u(10.)).text_size(u(13.5));
        let body = body.child(format!("{}前に、次の変更をどうしますか。", self.what)).child(list);
        let body = body.children(bad).child(div().flex().flex_col().gap(u(10.)).mt(u(16.)).children(rows));
        let d = topped(pal::ASK_TOP).w(u(480.)).shadow(vec![drop_shadow(0., 18., 48., alpha(0x0a1420, 0.32))]);
        d.px(u(20.)).pt(u(14.)).pb(u(18.)).child(head).child(body)
    }

    /// 見せる値（突き合わせの道具）。
    pub fn shown(&self) -> Value {
        let notes: Vec<_> = self.btns().into_iter().map(|b| b.1).collect();
        json!({"title": TITLE, "what": self.what, "list": self.names, "notes": notes, "err": self.err})
    }
}

const TITLE: &str = "保存していない変更があります";

#[cfg(test)]
mod tests {
    use super::*;

    /// 開いてすぐ Enter を押しても、何も失わない（選んでいるのは「戻る」）
    #[test]
    fn enter_right_away_loses_nothing() {
        for can in [true, false] {
            let mut c = Card::new("アプリを終了する".into(), vec!["x".into()], can);
            assert_eq!(c.key("enter", false), Some("back"));
        }
    }

    /// 保存できない下書きがあれば、「保存して進む」を出さない
    #[test]
    fn saving_is_offered_only_when_it_can_work() {
        let keys = |can| Card::new("アプリを閉じる".into(), vec![], can).btns().into_iter().map(|b| b.0).collect::<Vec<_>>();
        assert_eq!(keys(true), ["save", "discard", "back"]);
        assert_eq!(keys(false), ["discard", "back"]);
    }

    /// 保存に失敗したら、どの下書きかを言い、選びは「戻る」へ移る
    #[test]
    fn a_failed_save_names_the_draft() {
        let mut c = Card::new("アプリを閉じる".into(), vec![], true);
        c.key("up", false);
        c.start();
        c.failed("設備マスタの右の詳細");
        assert!(c.err.contains("「設備マスタの右の詳細」") && !c.busy);
        assert_eq!(c.key("enter", false), Some("back"));
    }
}

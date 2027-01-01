//! 明細の一時の絞り（版 3.213.0。今の画面の lotlist.js の openDrill・renderDrillBand）: ダッシュボードの数の元の行だけを一覧に出す。
//! 一覧の覚えには書かない。どの数の元かと、戻る・外すを、表の上の帯に出す。

use super::list::{Ev, ListView};
use crate::jsnum::num;
use crate::probe::Row;
use crate::theme::{fs, pal, u};
use crate::widgets::{ghost_btn, hex, line};
use gpui::prelude::*;
use gpui::{div, Context, Div, FontWeight};
use gpui_component::tooltip::Tooltip;
use serde_json::{json, Value};

/// 帯の高さ（下の空きも）
pub(super) const BAND: f32 = 42.;
/// 一度に渡す行（中身が受ける上限）
const MOST: usize = 50_000;

/// どの数の元の行か。
#[derive(Clone, Debug)]
pub struct Drill {
    /// 一覧の元（lot・src:キー）
    pub source: String,
    pub table: String,
    /// 実績の設備の名
    pub equip: String,
    /// 元の行の番号（JSON の字）と、その数
    rowids: String,
    n: usize,
    /// パネルの名・押した所・数
    pub panel: String,
    pub cell: String,
    pub value: String,
    /// この絞りが当たる版（行の番号は元データの版ごとに替わる）
    pub(super) of: Option<f64>,
}

impl Drill {
    /// 明細の答えの 1 つの元（{name, table, rowids}）から。
    pub fn new(source: &str, part: &Value, panel: String, cell: String, value: String) -> Option<Self> {
        let ids = part["rowids"].as_array()?;
        let ids = &ids[..ids.len().min(MOST)];
        let table = part["table"].as_str().unwrap_or("").to_string();
        let equip = if source == "work" { part["name"].as_str().unwrap_or("").to_string() } else { String::new() };
        Some(Self { source: source.into(), table, equip, rowids: json!(ids).to_string(), n: ids.len(), panel, cell, value, of: None })
    }

    pub(super) fn filter(&self) -> Value {
        json!({"column": "", "op": "rowid_in", "value": self.rowids})
    }

    /// 押した所。パネルの名をくり返さない（数 1 つのパネルは「総計」だけ）
    fn cell_of(&self) -> String {
        match self.cell.strip_prefix(&self.panel) {
            Some(rest) if !rest.is_empty() => format!("の{}", rest.trim_start_matches(['（', '・', ' ']).trim_end_matches('）')),
            Some(_) => String::new(),
            None => format!("の {}", self.cell),
        }
    }

    pub fn words(&self) -> String {
        format!("ダッシュボードの「{}」の {}（{}）の元の行 {} 行", self.panel, self.cell, self.value, num(self.n as f64))
    }
}

impl ListView {
    /// 明細の元の行だけを出す（覚えをまだ読んでいなければ、読んだ後の 1 回目から効く）。
    pub fn open_drill(&mut self, d: Drill, cx: &mut Context<Self>) {
        let table = d.table.clone();
        if !d.equip.is_empty() {
            if self.ce_holds("明細を一覧で開いて", cx) {
                return;
            }
            self.equip_named(&d.equip.clone(), cx);
        }
        if self.ui_state.is_null() || self.no_equip() {
            self.table = table;
            self.drill = Some(d);
            return;
        }
        if !table.is_empty() && table != self.table {
            if self.ce_holds("明細を一覧で開いて", cx) {
                return;
            }
            self.turn_table(table);
        }
        self.drill = Some(d);
        self.reload(cx);
    }

    fn drop_drill(&mut self, cx: &mut Context<Self>) {
        self.drill = None;
        self.reload(cx);
    }

    /// 答えの版が替わっていたら、絞りを外す（行の番号が別の行を指す）。→ 外したか
    pub(super) fn drill_stale(&mut self, copied: Option<f64>, cx: &mut Context<Self>) -> bool {
        let Some(d) = &mut self.drill else { return false };
        if *d.of.get_or_insert(copied.unwrap_or(0.)) == copied.unwrap_or(0.) {
            return false;
        }
        self.drop_drill(cx);
        self.tell("元データが新しくなったので、明細の絞りを外しました", cx);
        true
    }

    /// 帯（どの数の元か・戻る・外す）。
    pub(super) fn drill_band(&self, cx: &mut Context<Self>) -> Option<Div> {
        let d = self.drill.as_ref()?;
        let more = if self.narrowed() {
            "のうち、いまの検索・条件・スライサーにも当たる行を出しています"
        } else {
            "だけを出しています"
        };
        let words = format!("{}{more}", d.words());
        let b = |t: String| div().flex_none().font_weight(FontWeight::BOLD).child(t);
        let tip = format!("{words}。外すと元の一覧に戻り、一覧の覚えは変わりません");
        let tag = div().flex_none().px(u(9.)).rounded(u(999.)).bg(hex(pal::AMBER_INK)).text_color(hex(pal::ON_FILL));
        let tag = tag.text_size(u(12.)).font_weight(FontWeight::BOLD).line_height(u(22.)).child("明細（一時の絞り）");
        // 読む順: どのパネルの・どこの・何行か（強い字は名と数だけ）
        let say = div().id("ll-drsay").flex().flex_1().items_baseline().min_w_0().overflow_hidden().whitespace_nowrap();
        let say = say.child("ダッシュボードの「").child(b(d.panel.clone())).child(format!("」{}（{}）の元の行 ", d.cell_of(), d.value));
        let say = say.child(b(format!("{} 行", num(d.n as f64)))).child(line(more).min_w_0().overflow_hidden().text_ellipsis());
        let say = say.tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx));
        let btn = |id: &'static str, t: &'static str| ghost_btn(t).h(u(26.)).px(u(10.)).text_size(u(fs::SM)).id(id).cursor_pointer();
        let back = btn("ll-drback", "‹ ダッシュボードへ戻る").on_click(cx.listener(|_, _, _, cx| cx.emit(Ev::Dash)));
        let off = btn("ll-droff", "明細の絞りを外す").on_click(cx.listener(|me, _, _, cx| me.drop_drill(cx)));
        let row = Row::new(div().flex().items_center().gap(u(10.)).h(u(BAND - 6.)).mb(u(6.)).px(u(10.)).rounded(u(8.)));
        let row = row.child(tag, None).child(say, None).child(back, Some("ll-drback".into())).child(off, Some("ll-droff".into()));
        Some(row.done().border_1().border_color(hex(pal::AMBER_LINE)).bg(hex(pal::AMBER_SOFT)).text_size(u(13.)))
    }

    pub(super) fn drill_takes(&self) -> f32 {
        if self.drill.is_some() {
            BAND
        } else {
            0.
        }
    }
}

//! 一覧の設定のファイル（版 3.213.0。今の画面の lotlist-profile.js・lotlist.js の exportArrange・lotlist-columns.js の書き出し）:
//! 表示の設定（この PC の見せ方の全部）・並びとまとめ・表示列を、JSON に書き出し、読み込む。形と断りの言葉は model::setfile。

use super::list::{Ev, ListView};
use super::listpreset::Open;
use crate::api::api;
use crate::memo;
use crate::model::setfile::{self as sf, Profile};
use crate::model::{arrange, colpanel as cp, list, tabs};
use crate::probe::Row;
use crate::save;
use crate::theme::{fs, pal, u};
use crate::widgets::{ghost_btn, hex, line, link_btn, path_icon};
use gpui::prelude::*;
use gpui::{div, Context, Div, FontWeight, Stateful};
use serde_json::{json, Map, Value};

type Cx<'a> = Context<'a, ListView>;

/// 書き出し・読み込みの行を置く所。
#[derive(Clone, Copy, PartialEq)]
pub(super) enum At {
    /// 並び・まとめ（「まとめる」の面の足元）
    Order,
    /// 表示列（「保存した設定」の面の足元）
    Columns,
}

impl At {
    /// 1 つぶんの呼び名
    fn unit(self) -> &'static str {
        if self == Self::Order {
            "表"
        } else {
            "一覧"
        }
    }

    /// 印（書き出す・読み込む・ここだけ・すべて・やめる）
    fn ids(self) -> [&'static str; 5] {
        match self {
            Self::Order => ["llArrExport", "llArrImport", "llArrOne", "llArrAll", "llArrStop"],
            Self::Columns => ["lcExport", "lcImport", "lcOutOne", "lcOutAll", "lcOutStop"],
        }
    }
}

/// 表示の設定の面の 1 行。
#[derive(Clone, Copy, PartialEq)]
enum Act {
    Export,
    Import,
    Reset,
    Publish,
}

/// 行（働き・印・題・絵〈20 の升の線〉）。2 つずつが 1 組（ファイル・初期設定）。
const ACTS: [(Act, &str, &str, &str); 4] = [
    (Act::Export, "pf-export", "書き出し…", "M10 2.5V12.5M6.3 8.8L10 12.5L13.7 8.8M3.8 15.6H16.2"),
    (Act::Import, "pf-import", "読み込み…", "M10 12.5V2.5M6.3 6.2L10 2.5L13.7 6.2M3.8 15.6H16.2"),
    (Act::Reset, "pf-reset", "初期設定に戻す", "M4.5 8.5H12.5A4 4 0 0 1 12.5 16H7M7.8 5L4.3 8.5L7.8 12"),
    (Act::Publish, "pf-publish", "今の表示を初期設定にする", "M3.5 5.5H16.5V13H3.5ZM7 16.5H13M10 13V16.5"),
];

const GROUPS: [&str; 2] = ["ファイル", "初期設定（新しく入れた PC の最初の見せ方）"];

/// 入れ替える前の表示の設定（「元に戻す」が使う）。
#[derive(Clone)]
pub struct Back {
    p: Profile,
    values: Map<String, Value>,
}

impl Act {
    /// 押せない訳（押せれば None）。own はこの PC で変えた項目の数
    fn stop(self, p: &Profile, own: usize) -> Option<&'static str> {
        match self {
            Self::Export if own == 0 => Some("まだ何も変えていないので、書き出す物がありません"),
            Self::Publish if own == 0 => Some("まだ何も変えていないので、配る見せ方がありません"),
            Self::Reset if p.defaults.is_empty() => Some("初期設定はまだ配られていません"),
            _ => None,
        }
    }

    fn note(self, p: &Profile) -> String {
        match self {
            Self::Export => "品質異常・作業実績の両方の表示列・スライサー・並び・見せ方・登録した条件を 1 つのファイルに".into(),
            Self::Import => "書き出したファイルから、この PC の表示を置き換えます".into(),
            Self::Reset => format!("開発者が配った見せ方（{}）に戻します", p.who),
            Self::Publish => "新しく入れた PC が最初に開いたときの見せ方になります（全員の PC に効きます）".into(),
        }
    }

    /// 押したら確かめる物の、確かめの言葉と、決めるボタンの字
    fn ask(self, p: &Profile) -> Option<(&'static str, &'static str)> {
        match self {
            Self::Reset => Some(("今の見せ方と登録した条件が置き換わります。直後なら「元に戻す」で戻せます", "初期設定に戻す")),
            Self::Publish if p.defaults.is_empty() => {
                Some(("これから新しく入れる PC に効きます。いま使っている PC の表示は変わりません", "初期設定にする"))
            }
            Self::Publish => Some(("前に配った初期設定は置き換わります。いま使っている PC の表示は変わりません", "初期設定にする")),
            _ => None,
        }
    }
}

impl ListView {
    /* ---- 表示の設定 ---- */

    pub(super) fn set_open(&mut self, cx: &mut Cx) {
        self.preset_show(Some(Open::Set), cx);
        let task = api(cx).get(cx, "/api/ui-defaults", String::new());
        cx.spawn(async move |this, cx| {
            let got = task.await;
            let _ = this.update(cx, |me, cx| {
                match got {
                    Ok(d) => me.preset.profile = Some(Profile::of(&d)),
                    Err(e) => me.preset.done = Some(("set".into(), format!("読めませんでした: {e}"), false)),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// 出している行（題・説明・押せるか）。
    pub(super) fn set_vm(&self) -> Option<Vec<(String, String, bool)>> {
        let p = self.preset.profile.as_ref()?;
        let own = p.current(&self.ui_state).len();
        let shown = ACTS.iter().filter(|a| a.0 != Act::Publish || p.can);
        Some(
            shown
                .map(|a| {
                    let stop = a.0.stop(p, own);
                    (a.2.to_string(), stop.map_or_else(|| a.0.note(p), str::to_string), stop.is_none())
                })
                .collect(),
        )
    }

    /// 表示の設定の面の中身: ファイルと初期設定の 2 組を、題と線で分けて 2 つずつ並べる。
    pub(super) fn set_body(&self, cx: &mut Cx) -> Div {
        let small = |t: String| div().text_size(u(12.)).text_color(hex(pal::MUTED)).child(t);
        let mut out = div().flex().flex_col().gap(u(10.));
        for (g, two) in self.set_vm().unwrap_or_default().chunks(2).enumerate() {
            let head = div().text_size(u(12.)).font_weight(FontWeight::BOLD).text_color(hex(pal::MUTED)).child(GROUPS[g]);
            let mut row = Row::new(div().flex().items_stretch().gap(u(8.)));
            for (i, (title, note, on)) in two.iter().enumerate() {
                let act = ACTS[g * 2 + i];
                row = row.child(self.set_card(act, title, small(note.clone()), *on, cx), Some(act.1.into()));
            }
            let part = div().flex().flex_col().gap(u(6.)).child(head).child(row.done());
            let part = if g > 0 { part.pt(u(10.)).border_t_1().border_color(hex(pal::LINE_SOFT)) } else { part };
            let sure = ACTS[g * 2..].iter().take(2).find(|a| self.preset.sure.as_deref() == Some(a.1));
            out = out.child(part.children(sure.and_then(|a| self.set_ask(a.0, cx))));
        }
        let wait = (self.preset.profile.is_none() && self.preset.done.is_none()).then(|| small("読んでいます…".into()));
        let bad = self.preset.done.as_ref().map(|(_, t, _)| div().text_size(u(12.5)).text_color(hex(pal::DANGER)).child(t.clone()));
        out.children(wait).children(bad)
    }

    /// 1 つの働きの札（絵・題・説明）。
    fn set_card(
        &self,
        (act, id, _, art): (Act, &'static str, &str, &'static str),
        title: &str,
        note: Div,
        on: bool,
        cx: &mut Cx,
    ) -> Stateful<Div> {
        let (ink, tone) = if on { (pal::INK, pal::H_INPUT) } else { (pal::DISABLED, pal::DISABLED) };
        let dev = (act == Act::Publish).then(|| {
            let d = div().flex_none().px(u(6.)).rounded(u(4.)).bg(hex(pal::INPUT_SOFT)).text_size(u(11.)).text_color(hex(pal::H_INPUT));
            d.child("開発者だけに出ます")
        });
        let head = line(title.to_string()).text_size(u(13.5)).font_weight(FontWeight::BOLD).text_color(hex(ink));
        let head = div().flex().items_center().gap(u(8.)).child(head).children(dev);
        let words = div().flex().flex_col().flex_1().min_w_0().gap(u(2.)).child(head).child(note);
        let card = div().id(id).flex().flex_1().min_w_0().gap(u(10.)).px(u(12.)).py(u(9.)).rounded(u(8.)).border_1();
        let card = card.child(div().flex_none().pt(u(1.)).child(path_icon(art, 18., hex(tone)))).child(words);
        if !on {
            return card.border_color(hex(pal::LINE_SOFT)).bg(hex(pal::SURFACE_2));
        }
        let card =
            card.border_color(hex(pal::LINE)).cursor_pointer().hover(|s| s.bg(hex(pal::LL_PALE)).border_color(hex(pal::LL_TEAL_DARK)));
        card.on_click(
            cx.listener(
                move |me, _, _, cx| if matches!(act, Act::Reset | Act::Publish) { me.set_sure(id, cx) } else { me.set_go(act, cx) },
            ),
        )
    }

    /// 押した後の確かめ（組の下に、面の幅いっぱい）。
    fn set_ask(&self, act: Act, cx: &mut Cx) -> Option<Div> {
        let (words, go) = act.ask(self.preset.profile.as_ref()?)?;
        let ok = ghost_btn(go).border_color(hex(pal::AMBER_INK)).text_color(hex(pal::AMBER_INK)).id("pf-yes").cursor_pointer();
        let ok = ok.on_click(cx.listener(move |me, _, _, cx| me.set_go(act, cx)));
        let no = link_btn("やめる").id("pf-no").cursor_pointer().on_click(cx.listener(|me, _, _, cx| {
            me.preset.sure = None;
            cx.notify();
        }));
        let acts = Row::new(div().flex().flex_none().items_center().gap(u(10.)));
        let acts = acts.child(ok, Some("pf-yes".into())).child(no, Some("pf-no".into())).done();
        let ask = div().flex().items_center().gap(u(12.)).px(u(12.)).py(u(8.)).rounded(u(8.)).bg(hex(pal::AMBER_SOFT));
        let words = div().flex_1().min_w_0().text_size(u(12.5)).text_color(hex(pal::AMBER_INK)).child(words);
        Some(ask.child(words).child(acts))
    }

    fn set_sure(&mut self, id: &'static str, cx: &mut Cx) {
        self.preset.done = None;
        self.preset.sure = if self.preset.sure.as_deref() == Some(id) { None } else { Some(id.into()) };
        cx.notify();
    }

    fn set_go(&mut self, act: Act, cx: &mut Cx) {
        let Some(p) = self.preset.profile.clone() else { return };
        (self.preset.sure, self.preset.done) = (None, None);
        cx.notify();
        match act {
            Act::Export => {
                let items = p.items(&self.ui_state);
                let task = api(cx).get(cx, "/api/config", String::new());
                cx.spawn(async move |_, cx| {
                    let d = task.await.unwrap_or_default();
                    let app = d["app"]["name"].as_str().unwrap_or("LotScope").to_string();
                    let name = format!("{app}_表示の設定_{}.json", chrono::Local::now().format("%Y-%m-%d"));
                    cx.update(|cx| save::settings(cx, sf::PROFILE, &items, &name));
                })
                .detach();
            }
            Act::Import => {
                self.pick_then(Some(sf::PROFILE), "一覧の表示", cx, move |me, got, cx| match got.and_then(|x| p.chosen(&x)) {
                    Ok(v) => {
                        let words = format!("表示の設定を読み込みました（{} 項目）", v.len());
                        me.set_all(&p, &v, words, cx);
                    }
                    Err(e) => save::unread(cx, e),
                })
            }
            Act::Reset => {
                let v = p.defaults.clone();
                self.set_all(&p, &v, "初期設定に戻しました".into(), cx);
            }
            Act::Publish => {
                let body = json!({"keys": p.current(&self.ui_state)});
                let task = api(cx).send_keep(cx, "PUT", "/api/ui-defaults", String::new(), body);
                cx.spawn(async move |this, cx| {
                    let got = task.await;
                    let _ = this.update(cx, |me, cx| {
                        let wrong = match &got {
                            Ok(d) => d["error"].as_str().map(str::to_string),
                            Err(e) => Some(e.clone()),
                        };
                        if let (None, Ok(d)) = (&wrong, &got) {
                            me.preset.profile = Some(Profile { can: true, ..Profile::of(d) });
                        }
                        let n = got.as_ref().ok().and_then(|d| d["count"].as_u64()).unwrap_or(0);
                        match wrong {
                            None => save::read(cx, true, &format!("今の表示を初期設定にしました（{n} 項目）"), String::new(), None),
                            Some(e) => save::read(cx, false, "初期設定にできませんでした", e, None),
                        }
                    });
                })
                .detach();
            }
        }
    }

    /// この PC の表示の設定を values に入れ替え、送り終えたら一覧を開き直す。
    fn set_all(&mut self, p: &Profile, values: &Map<String, Value>, words: String, cx: &mut Cx) {
        if self.panel.is_some() {
            let words = "開いている「表示列」の窓を閉じてから、もう一度押してください".into();
            return save::read(cx, false, "まだ入れ替えていません", words, None);
        }
        if self.ce_holds("表示の設定を入れ替えて", cx) {
            return self.preset_show(None, cx);
        }
        let back = Back { p: p.clone(), values: p.current(&self.ui_state) };
        self.set_swap(p, values, words, Some(Box::new(back)), cx);
    }

    /// 入れ替える前の表示の設定に戻す。
    pub fn set_back(&mut self, back: &Back, cx: &mut Cx) {
        self.set_swap(&back.p, &back.values, "入れ替える前の表示に戻しました".into(), None, cx);
    }

    fn set_swap(&mut self, p: &Profile, values: &Map<String, Value>, words: String, back: Option<Box<Back>>, cx: &mut Cx) {
        let task = memo::replace(cx, &self.ui_state, &p.keys, values);
        cx.spawn(async move |this, cx| {
            let got = task.await;
            let _ = this.update(cx, |_, cx| match got {
                Ok(_) => cx.emit(Ev::Reopen(words, back)),
                Err(e) => save::read(cx, false, "表示の設定を入れ替えられませんでした", e, None),
            });
        })
        .detach();
    }

    /// 設定のファイルを選んで読み、then に渡す（選ばずに閉じたら何もしない）。
    fn pick_then(
        &mut self,
        kind: Option<&'static str>,
        what: &'static str,
        cx: &mut Cx,
        then: impl FnOnce(&mut Self, Result<Vec<Value>, String>, &mut Cx) + 'static,
    ) {
        cx.spawn(async move |this, cx| {
            if let Some(got) = save::pick(cx, kind, what).await {
                let _ = this.update(cx, |me, cx| then(me, got, cx));
            }
        })
        .detach();
    }

    /* ---- 並び・まとめ と 表示列 ---- */

    /// ほかにも覚えている物があるときの、すべての数（この一つだけなら None＝聞かない）。
    fn io_all(&self, at: At) -> Option<usize> {
        match at {
            At::Order => Some(sf::other_orders(&self.ui_state, &self.table).len()).filter(|n| *n > 0).map(|n| n + 1),
            At::Columns => {
                let (all, here) = (self.saved_columns(), list::target(&self.table));
                let m = all.as_object()?;
                m.keys().any(|k| *k != here).then_some(m.len())
            }
        }
    }

    fn saved_columns(&self) -> Value {
        tabs::memo(&self.ui_state, super::listhead::KEY)
    }

    /// 書き出し・読み込みの行。ほかにも覚えていれば、書き出すときにどこまでかを聞く。
    pub(super) fn io_row(&self, at: At, cx: &mut Cx) -> Div {
        let [out, get, one, all, stop] = at.ids();
        let b = |id: &'static str, t: String| ghost_btn(t).h(u(28.)).px(u(10.)).text_size(u(12.5)).id(id).cursor_pointer();
        let mut row = Row::new(div().flex().items_center().gap(u(6.)));
        match self.io_all(at).filter(|_| self.asking == Some(at)) {
            Some(n) => {
                let to = |all: bool| cx.listener(move |me: &mut Self, _: &gpui::ClickEvent, _, cx| me.io_out(at, all, cx));
                let (here, every) = (to(false), to(true));
                row = row.child(b(one, format!("この{}だけ", at.unit())).on_click(here), Some(one.into()));
                row = row.child(b(all, format!("すべて（{n}）")).on_click(every), Some(all.into()));
                let no = link_btn("やめる").id(stop).cursor_pointer().on_click(cx.listener(|me, _, _, cx| {
                    me.asking = None;
                    cx.notify();
                }));
                row = row.child(no, Some(stop.into()));
            }
            None => {
                let go = cx.listener(move |me: &mut Self, _: &gpui::ClickEvent, _, cx| {
                    if me.io_all(at).is_none() {
                        return me.io_out(at, false, cx);
                    }
                    me.asking = Some(at);
                    cx.notify();
                });
                row = row.child(b(out, "書き出し…".into()).on_click(go), Some(out.into()));
                let get_it = cx.listener(move |me: &mut Self, _: &gpui::ClickEvent, _, cx| me.io_in(at, cx));
                row = row.child(b(get, "読み込み…".into()).on_click(get_it), Some(get.into()));
            }
        }
        row.done()
    }

    fn io_out(&mut self, at: At, all: bool, cx: &mut Cx) {
        self.asking = None;
        self.unread = None;
        let (kind, what, items) = match at {
            At::Order => {
                self.group_shut();
                // この表の分は、いま効いている形（この表に無い列の段は入れない）
                let a = self.arrange();
                let mut own = a.keep(&Value::Null, &self.table, &self.lot)[&self.table].take();
                own["sorts"] = list::sorts_json(&self.sorts);
                let mut items = vec![json!({"target": self.table, "body": own})];
                if all {
                    items.extend(sf::other_orders(&self.ui_state, &self.table).iter().map(|t| sf::order_item(&self.ui_state, t)));
                }
                (sf::ORDER, "並び・まとめ", items)
            }
            At::Columns => {
                let one = |(k, v): (&String, &Value)| json!({"target": k, "body": v});
                let items = if all {
                    self.saved_columns().as_object().into_iter().flatten().map(one).collect()
                } else {
                    self.draft(cx, |_, _| {});
                    let l = self.panel.as_ref().map(|p| p.s.draft.full()).unwrap_or_default();
                    vec![json!({"target": list::target(&self.table), "body": l})]
                };
                (sf::COLUMNS, "表示列", items)
            }
        };
        self.more_shut();
        let place = if all { "すべて".to_string() } else { self.table.clone() };
        let title = super::listexport::title(cx);
        cx.spawn(async move |_, cx| {
            let name = format!("{}_{what}_{place}.json", title.await);
            cx.update(|cx| save::settings(cx, kind, &items, &name));
        })
        .detach();
        cx.notify();
    }

    fn io_in(&mut self, at: At, cx: &mut Cx) {
        self.unread = None;
        match at {
            At::Order => self.pick_then(Some(sf::ORDER), "並び・まとめ", cx, move |me, got, cx| match got {
                Ok(items) => {
                    let o = sf::take_orders(&me.ui_state, &items, &me.table, &me.names);
                    let old = [arrange::ARRANGE, list::SORTS].map(|k| match tabs::memo(&me.ui_state, k) {
                        Value::Null => json!({}),
                        v => v,
                    });
                    me.order_set(&o.arrange, &o.sorts, cx);
                    me.group_shut();
                    let l = cx.weak_entity();
                    let undo = Box::new(move |cx: &mut gpui::App| {
                        let _ = l.update(cx, |me, cx| me.order_set(&old[0], &old[1], cx));
                        save::read(cx, true, "読み込む前の並び・まとめに戻しました", String::new(), None);
                    });
                    save::read(cx, true, "並び・まとめを読み込みました", o.say, Some(undo));
                }
                Err(e) => me.io_bad(at, e, cx),
            }),
            At::Columns => self.pick_then(None, "表示列", cx, move |me, got, cx| {
                let items = match got {
                    Ok(x) => x,
                    Err(e) => return me.io_bad(at, e, cx),
                };
                let old = (me.saved_columns().clone(), me.panel.as_ref().map(|p| p.s.draft.clone()));
                let (own, all) = sf::take_columns(&me.saved_columns(), &items, &list::target(&me.table));
                if let Some(all) = all {
                    memo::set(cx, &mut me.ui_state, super::listhead::KEY, &all);
                }
                let (rest, body) = (items.len() - usize::from(own.is_some()), own.cloned());
                let mut skipped = 0;
                me.draft(cx, |s: &mut cp::State, d| {
                    s.note.clear();
                    if let Some(b) = &body {
                        (s.draft, skipped) = s.draft.applied(b, d.cols);
                    }
                });
                me.more_shut();
                let l = cx.weak_entity();
                let undo = Box::new(move |cx: &mut gpui::App| {
                    let _ = l.update(cx, |me, cx| {
                        memo::set(cx, &mut me.ui_state, super::listhead::KEY, &old.0);
                        me.cols.clear();
                        me.draft(cx, |s: &mut cp::State, _| s.draft = old.1.unwrap_or_else(|| s.draft.clone()));
                    });
                    save::read(cx, true, "読み込む前の表示列に戻しました", String::new(), None);
                });
                save::read(cx, true, "表示列を読み込みました", sf::columns_words(body.is_some(), skipped, rest), Some(undo));
            }),
        }
    }

    /// 読めなかった訳を、押した面の足元に出す（面は開いたまま。すぐ別のファイルを選べる）。
    fn io_bad(&mut self, at: At, words: String, cx: &mut Cx) {
        self.unread = Some((at, words));
        cx.notify();
    }

    /// 並び・まとめの覚えを替え、この表にすぐ当てる。
    fn order_set(&mut self, arrange: &Value, sorts: &Value, cx: &mut Cx) {
        memo::set(cx, &mut self.ui_state, arrange::ARRANGE, arrange);
        memo::set(cx, &mut self.ui_state, list::SORTS, sorts);
        self.sorts = list::sorts_of(&sorts[&self.table]);
        self.reload(cx);
    }

    /// 「表示列」の窓の、保存した設定の面を畳む（結果の知らせを同じ所に出す）。
    fn more_shut(&mut self) {
        if let Some(p) = &mut self.panel {
            p.s.more = false;
        }
    }

    /// 面の足元の、書き出し・読み込みの段（題つき）。
    pub(super) fn io_foot(&self, at: At, title: &'static str, cx: &mut Cx) -> Div {
        let head = match self.io_all(at).filter(|_| self.asking == Some(at)) {
            Some(n) => format!("どの{0}の分を書き出しますか（全 {n} {0}）", at.unit()),
            None => title.to_string(),
        };
        let head = div().text_size(u(fs::SM)).font_weight(FontWeight::BOLD).text_color(hex(pal::MUTED)).child(head);
        let bad = self.unread.as_ref().filter(|(a, _)| *a == at).map(|(_, e)| {
            let t = div().font_weight(FontWeight::BOLD).child("✕ 読み込めませんでした");
            div().text_size(u(fs::SM)).line_height(u(18.)).text_color(hex(pal::DANGER)).child(t).child(e.clone())
        });
        let d = div().flex().flex_col().gap(u(6.)).pt(u(8.)).border_t_1().border_color(hex(pal::LINE_SOFT));
        d.child(head).child(self.io_row(at, cx)).children(bad)
    }
}

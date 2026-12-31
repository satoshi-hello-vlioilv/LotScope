//! 集計表の組み方のプリセット（段 G4-3）: グラフの段の「すぐに見る」の札と「組み方 ▾」の面（当てる・並べる・★・上書き・名前・削除・保存）。
//! 集計表の Excel 出力もここに置く。決まりは `model::pvpreset`・`model::pvexport`。

use super::dnd::Host as _;
use super::list::ListView;
use super::listcond::pressed;
use super::listpivot::words;
use super::listpreset::{del_btn, row_btn};
use crate::api::{api, q};
use crate::model::boards::{id_text, scope_edit, ORDER};
use crate::model::dash::scope_name;
use crate::model::pivot::source_of;
use crate::model::pvexport::Job;
use crate::model::pvpreset::{body_of, Chip, Line, Presets, Vm, MOVED, NAME_MAX};
use crate::model::visual;
use crate::probe::{self, Row};
use crate::save;
use crate::theme::{pal, u, zoom};
use crate::widgets::{
    checkbox, drop_from, drop_right, ghost_btn, hex, icon, line, link_btn, long_list, path_icon, plain_field, pop_box, primary_btn,
    primary_btn_off, radio, text_w, Icon,
};
use gpui::prelude::*;
use gpui::{div, AnyElement, Context, Div, Entity, FontWeight, MouseDownEvent, ScrollHandle, Stateful, Window};
use gpui_component::input::{InputEvent, InputState};
use gpui_component::tooltip::Tooltip;
use serde_json::{json, Value};

type Cx<'a> = Context<'a, ListView>;

const PATH: &str = "/api/pivot-presets";
/// 面の幅と、その右の欄（並びと保存）の幅・行の右のボタンの幅（★・上書き・名前・削除）
const POP: (f32, f32) = (960., 344.);
/// 「いまの組み方を保存」の所の高さ（残りを、すぐに見るの並びが使う）
const FORM: f32 = 172.;
const ACTS: [f32; 4] = [104., 78., 52., 66.];
/// 札の名の幅の上限（長い名は … にして、指すと全部出す）
const NAME: f32 = 220.;

/// 確かめを出している事。
#[derive(Clone, Copy, Debug, PartialEq)]
enum Sure {
    Over,
    Del,
}

/// 組み方のプリセットの画面の状態。
pub(super) struct Kit {
    pub(super) all: Presets,
    /// 読んでいる・書いている（押した事は later に置き、終わってから順にする）
    busy: bool,
    later: Vec<Wait>,
    /// 開いたときの、面の右の端とボタンの下の端（ボタンの幅が変わっても、面は動かさない）
    at: Option<(f32, f32)>,
    /// 保存を書いている（続けて押した分は、同じ物をもう 1 つ作るので受けない）
    saving: bool,
    open: bool,
    naming: Option<String>,
    sure: Option<(String, Sure)>,
    /// 済んだ事・しくじった訳（面の中に出す）
    note: Option<(String, bool)>,
    name: Entity<InputState>,
    fresh: Entity<InputState>,
    /// 保存した: 打ってある名を、次に描くときに消す
    wipe: Option<String>,
    scope: &'static str,
    quick: bool,
    star: bool,
    /// 最初に当てる物を、もう試した表（「すべて外す」のあとに、また当てない）
    tried: Vec<String>,
    scroll: ScrollHandle,
    /// 「すぐに見るの並び」の送り
    order: ScrollHandle,
}

/// 面・札で押した事。
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Do {
    Open,
    /// 一覧を読めなかったときの、読み直し
    Again,
    /// 当てる（すぐに見るの札からは、当たったときの知らせを出さない: 札の印で分かる）
    Apply(String, bool),
    Pin(String),
    Move(String, isize),
    /// 全員の既定の並びに戻す
    Reset,
    Star(String),
    Name(String),
    /// 決めた名前を書く
    Rename(String, String),
    Sure(String, bool),
    /// 確かめた後の上書き（押したときの形で）・削除
    Over(String, Form),
    /// 押したときの形・名・置き場で、新しく保存する
    Post(Box<Fresh>),
    Drop(String),
    Scope(&'static str),
    Quick,
    First,
    Save,
}

/// 書く事（書いた後に、一覧を読み直す）。
struct Send {
    method: &'static str,
    path: String,
    query: String,
    body: Value,
    said: String,
    /// 書いた物を、いまの組み方の印にする（書いたときの表と形。待つ間に別の組み方を当てたら、印は付けない）
    mark: Option<Form>,
    /// 新しく保存した名（済んだら、欄から消す）
    saved: Option<String>,
    /// 書いた物を、すぐに見るの終わりに足す
    quick: bool,
}

/// すぐに見るの札の形: 段の札・狭い窓で絵を省いた札・まだ行が無いときの大きな札。
#[derive(Clone, Copy, PartialEq)]
enum Look {
    Full,
    Tight,
    Big,
}

/// 小さな札（いま当てている物）。
fn tag(t: &'static str) -> Div {
    let d = div().flex_none().px(u(6.)).rounded(u(4.)).border_1().border_color(hex(pal::H_XFER));
    d.text_size(u(11.5)).text_color(hex(pal::LL_TEAL_DARK)).child(t)
}

/// 当てたあとに変えた物の札（点線）。
fn changed(t: &'static str) -> Div {
    tag(t).border_dashed()
}

fn press(d: Div, id: String, a: Do, cx: &mut Cx) -> Stateful<Div> {
    d.id(gpui::SharedString::from(id)).cursor_pointer().on_click(cx.listener(move |me, _, w, cx| me.kit_do(a.clone(), w, cx)))
}

impl Kit {
    pub(super) fn new(window: &mut Window, cx: &mut Cx) -> Self {
        let name = cx.new(|cx| InputState::new(window, cx));
        cx.subscribe_in(&name, window, |me: &mut ListView, st, ev: &InputEvent, w, cx| match ev {
            InputEvent::PressEnter { .. } => {
                let t = st.read(cx).value().to_string();
                me.kit_named(&t, cx);
                w.focus(&me.focus, cx);
            }
            InputEvent::Blur => {
                let t = st.read(cx).value().to_string();
                me.kit_named(&t, cx);
            }
            _ => {}
        })
        .detach();
        let fresh = cx.new(|cx| InputState::new(window, cx).placeholder("名前（例: 月ごとの重量）"));
        cx.subscribe_in(&fresh, window, |me: &mut ListView, _, ev: &InputEvent, w, cx| match ev {
            InputEvent::PressEnter { .. } => me.kit_do(Do::Save, w, cx),
            InputEvent::Change => cx.notify(),
            _ => {}
        })
        .detach();
        Self {
            all: Presets::default(),
            busy: false,
            later: Vec::new(),
            at: None,
            saving: false,
            open: false,
            naming: None,
            sure: None,
            note: None,
            name,
            fresh,
            wipe: None,
            scope: ORDER[0],
            quick: true,
            star: false,
            tried: Vec::new(),
            scroll: ScrollHandle::new(),
            order: ScrollHandle::new(),
        }
    }
}

/// どの表の、どの形か（待つ間に表や形を替えても、押したときの物を書く）。
type Form = (String, Value);

/// 新しく保存する物。
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Fresh {
    name: String,
    scope: &'static str,
    star: bool,
    quick: bool,
    form: Form,
}

/// 待たせている事: した事・相手の組み方の改版（押したときの番号。読み直した番号で書くと、ほかの人の直しを黙って消す）と名。
struct Wait {
    a: Do,
    rev: u64,
    name: String,
}

impl Do {
    /// 相手の組み方（1 つの組み方を直す事だけ）。
    fn target(&self) -> Option<&str> {
        match self {
            Do::Star(id) | Do::Rename(id, _) | Do::Over(id, _) | Do::Drop(id) => Some(id),
            _ => None,
        }
    }

    /// 書く事（読み書きの間は待たせる）。
    fn writes(&self) -> bool {
        matches!(self, Do::Pin(_) | Do::Move(..) | Do::Reset | Do::Star(_) | Do::Rename(..) | Do::Over(..) | Do::Drop(_) | Do::Post(_))
    }
}

impl ListView {
    /// 組み方の一覧を読む（集計表を初めて見たとき・面を開いたとき）。
    pub(super) fn kit_read(&mut self, again: bool, cx: &mut Cx) {
        let source = source_of(&self.scope());
        let have = self.pivot.kit.all.loaded && self.pivot.kit.all.source == source;
        if self.pivot.kit.busy || have && !again {
            return;
        }
        self.pivot.kit.busy = true;
        let task = api(cx).send_keep(cx, "GET", PATH, q(&[("source", source)]), Value::Null);
        cx.spawn(async move |this, cx| {
            let got = task.await;
            let _ = this.update(cx, |me, cx| {
                me.pivot.kit.busy = false;
                if source != source_of(&me.scope()) {
                    // 読んでいる間に、品質と実績を行き来した
                    return me.kit_read(true, cx);
                }
                me.kit_take(got, cx);
            });
        })
        .detach();
    }

    fn kit_take(&mut self, got: crate::api::Res<Value>, cx: &mut Cx) {
        match got {
            Ok(d) if d["error"].is_null() && d["items"].is_array() => {
                let (lot, label) = (self.lot.clone(), self.label_of());
                let k = &mut self.pivot.kit;
                k.all = Presets::new(d, &self.pivot.p.roles(&lot), &label);
                k.all.source = source_of(&self.src.scope(&self.table));
                k.all.look = json!({"basis": self.pivot.p.comp.p["basis"]});
                if k.all.login.is_empty() && k.scope == ORDER[0] && k.all.edit_all {
                    k.scope = ORDER[1];
                }
                self.kit_first(cx);
            }
            other => self.pivot.kit.note = Some((words(other, "組み方を読めませんでした"), false)),
        }
        cx.notify();
    }

    /// カラムが着いた・表示名が替わった: 組み込みの役を、いまの表の列に当てはめ直す。
    pub(super) fn kit_fit(&mut self, cx: &mut Cx) {
        let (lot, label) = (self.lot.clone(), self.label_of());
        let r = self.pivot.p.roles(&lot);
        self.pivot.kit.all.fit(&r, &label);
        self.pivot.kit.all.look = json!({"basis": self.pivot.p.comp.p["basis"]});
        self.kit_first(cx);
    }

    /// 組み方が空のまま集計表を開いたら、★ の組み方を当てる（表ごとに 1 回だけ）。
    fn kit_first(&mut self, cx: &mut Cx) {
        let here = self.scope();
        let k = &mut self.pivot.kit;
        if !k.all.loaded || self.pivot.p.comp.fields.is_none() || k.tried.contains(&here) {
            return;
        }
        k.tried.push(here);
        let std = k.all.standard.clone().filter(|_| !self.pivot.p.has_rows());
        if let Some(p) = std.and_then(|id| k.all.item(&id).cloned()) {
            if self.kit_apply(&p.id, true, cx) {
                self.pivot_say(&format!("最初に当てる組み方「{}」〔{}〕を当てました", p.name, scope_name(&p.scope)), cx);
            }
        }
    }

    /// 当てる。→ 当てたか。
    fn kit_apply(&mut self, id: &str, quiet: bool, cx: &mut Cx) -> bool {
        let label = self.label_of();
        let (cols, work) = (self.pivot.p.columns(), self.pivot.p.is_work());
        let key = self.pivot.kit.all.item(id).map(|p| p.key.clone()).unwrap_or(Value::Null);
        match self.pivot.kit.all.apply(id, &|c| cols.iter().any(|x| x == c) || work && c.starts_with('@'), &label) {
            Ok(a) => {
                self.pivot.p.wear(&a.body, &key);
                self.pivot_changed(cx);
                if a.lost {
                    self.pivot_note(&a.said);
                }
                if a.lost || !quiet {
                    self.pivot_say(&a.said, cx);
                }
                true
            }
            Err(why) => {
                self.pivot_say(&why, cx);
                self.pivot_note(&why);
                false
            }
        }
    }

    fn kit_do(&mut self, a: Do, window: &mut Window, cx: &mut Cx) {
        if self.dnd_ate() {
            return;
        }
        cx.notify();
        // 打っている名前があれば、ほかを押したときに決める（押した先の事は、そのあとで）
        self.kit_settle(cx);
        let k = &mut self.pivot.kit;
        if !matches!(a, Do::Sure(..)) {
            k.sure = None;
        }
        if a.writes() {
            return self.kit_wait(a);
        }
        self.kit_act(a, 0, window, cx);
    }

    /// 書く事を、待ち並びの終わりに置く（する所は kit_sync）。
    fn kit_wait(&mut self, a: Do) {
        let k = &mut self.pivot.kit;
        if !k.busy && k.later.is_empty() {
            k.note = None;
        }
        let p = a.target().and_then(|id| k.all.item(id));
        let (rev, name) = p.map_or((0, String::new()), |p| (p.rev, p.name.clone()));
        k.later.push(Wait { a, rev, name });
    }

    /// する。rev は、相手の組み方の、押したときの改版の番号。
    fn kit_act(&mut self, a: Do, rev: u64, window: &mut Window, cx: &mut Cx) {
        let k = &mut self.pivot.kit;
        match a {
            Do::Again => {
                k.note = None;
                self.kit_read(true, cx);
            }
            Do::Rename(id, name) => {
                let (body, said) = (json!({"name": name, "base_rev": rev}), format!("名前を「{name}」にしました"));
                self.kit_fix(&id, body, said, cx);
            }
            Do::Over(id, form) => {
                let Some(p) = k.all.item(&id) else { return };
                let (body, said) = (json!({"body": form.1.clone(), "base_rev": rev}), format!("「{}」をいまの形で上書きしました", p.name));
                let send = Send { mark: Some(form), ..self.kit_put(&id, body, said) };
                self.kit_send(send, cx);
            }
            Do::Drop(id) => {
                let Some(p) = k.all.item(&id) else { return };
                let (query, said) = (q(&[("rev", &rev.to_string())]), format!("「{}」を消しました", p.name));
                let send = Send { method: "DELETE", query, ..self.kit_put(&id, Value::Null, said) };
                self.kit_send(send, cx);
            }
            Do::Open => {
                k.open = !k.open;
                k.note = None;
                self.pivot.p.pick = false;
                self.pivot.p.comp.sel = None;
                if self.pivot.kit.open {
                    let at = cx.try_global::<probe::Probes>().and_then(|p| p.0.get("pv-qpick").copied());
                    self.pivot.kit.at = at.map(|b| (b.right().as_f32() / zoom(), b.bottom().as_f32() / zoom()));
                    // ほかの PC・ほかの人が足した物も見えるように、開くたびに読む
                    self.kit_read(true, cx);
                }
            }
            Do::Apply(id, quiet) => {
                k.open = false;
                self.kit_apply(&id, quiet, cx);
            }
            Do::Pin(id) => {
                let keys = k.all.pinned(&id);
                self.kit_quick(Some(keys), String::new(), cx);
            }
            Do::Move(id, d) => {
                if let Some(keys) = k.all.moved(&id, d) {
                    self.kit_quick(Some(keys), String::new(), cx);
                }
            }
            Do::Reset => self.kit_quick(None, "すぐに見るを、全員の既定の並びに戻しました".into(), cx),
            Do::Star(id) => {
                let Some(p) = k.all.item(&id) else { return };
                let said = match p.star {
                    true => format!("「{}」の★を外しました", p.name),
                    false => format!("「{}」を〔{}〕で最初に当てる組み方にしました", p.name, scope_name(&p.scope)),
                };
                let body = json!({"standard": !p.star, "base_rev": rev});
                self.kit_fix(&id, body, said, cx);
            }
            Do::Name(id) => {
                let was = k.all.item(&id).map(|p| p.name.clone()).unwrap_or_default();
                k.naming = Some(id);
                k.name.clone().update(cx, |f, cx| {
                    f.set_value(was, window, cx);
                    f.focus(window, cx);
                });
            }
            Do::Sure(id, over) => self.kit_sure(id, if over { Sure::Over } else { Sure::Del }, window, cx),
            Do::Scope(s) => k.scope = s,
            Do::Quick => k.quick = !k.quick,
            Do::First => k.star = !k.star,
            Do::Save => self.kit_save(window, cx),
            Do::Post(f) => self.kit_post(*f, cx),
        }
    }

    /// 上書き・削除: 1 回目は確かめを出し、2 回目でする。
    fn kit_sure(&mut self, id: String, what: Sure, window: &mut Window, cx: &mut Cx) {
        let k = &mut self.pivot.kit;
        let now = Some((id.clone(), what));
        if k.sure != now {
            k.sure = now;
            return;
        }
        k.sure = None;
        let go = match what {
            Sure::Over => Do::Over(id, self.kit_form_now()),
            Sure::Del => Do::Drop(id),
        };
        self.kit_do(go, window, cx);
    }

    fn kit_put(&self, id: &str, body: Value, said: String) -> Send {
        Send { method: "PUT", path: format!("{PATH}/{id}"), query: String::new(), body, said, mark: None, saved: None, quick: false }
    }

    fn kit_fix(&mut self, id: &str, body: Value, said: String, cx: &mut Cx) {
        let send = self.kit_put(id, body, said);
        self.kit_send(send, cx);
    }

    /// 打っている名を、いまの字で決める（面の外・ほかのボタンを押したとき）。
    fn kit_settle(&mut self, cx: &mut Cx) {
        if self.pivot.kit.naming.is_some() {
            let name = self.pivot.kit.name.read(cx).value().to_string();
            self.kit_named(&name, cx);
        }
    }

    /// 名を決める（空・同じ名なら、前の名のまま）。書くのは、描く前の kit_sync で。
    fn kit_named(&mut self, name: &str, cx: &mut Cx) {
        let Some(id) = self.pivot.kit.naming.take() else { return };
        cx.notify();
        let Some(p) = self.pivot.kit.all.item(&id) else {
            return self.kit_say(Some(("名前を打っている間に、その組み方は消されました".into(), false)), cx);
        };
        let name: String = name.trim().chars().take(NAME_MAX).collect();
        if !name.is_empty() && name != p.name {
            self.kit_wait(Do::Rename(id, name));
        }
    }

    fn kit_save(&mut self, window: &mut Window, cx: &mut Cx) {
        let k = &mut self.pivot.kit;
        let name: String = k.fresh.read(cx).value().trim().chars().take(NAME_MAX).collect();
        if name.is_empty() {
            k.note = Some(("名前を入れてください".into(), false));
            return k.fresh.clone().update(cx, |f, cx| f.focus(window, cx));
        }
        if !self.pivot.p.has_rows() {
            k.note = Some(("行の段が 1 つも無い組み方は、保存できません".into(), false));
            return;
        }
        let twice = k.saving || k.later.iter().any(|w| matches!(&w.a, Do::Post(f) if f.name == name));
        let (scope, star, quick) = (k.scope, k.star, k.quick && !k.all.login.is_empty());
        if !twice {
            let form = self.kit_form_now();
            self.kit_wait(Do::Post(Box::new(Fresh { name, scope, star, quick, form })));
        }
    }

    /// いまの表と形。
    fn kit_form_now(&self) -> Form {
        (self.scope(), body_of(&self.pivot.p.state()))
    }

    fn kit_post(&mut self, f: Fresh, cx: &mut Cx) {
        let Fresh { name, scope, star, quick, form } = f;
        let mut said = format!("「{name}」を〔{}〕に保存しました", scope_name(scope));
        said += if star { "（★ 最初に当てる）" } else { "" };
        said += if quick { "。すぐに見るに出しました" } else { "" };
        let body = json!({"name": name, "source": source_of(&self.scope()), "scope": scope, "standard": star, "body": form.1.clone()});
        self.pivot.kit.saving = true;
        let send = Send { method: "POST", path: PATH.into(), mark: Some(form), saved: Some(name), quick, ..self.kit_put("", body, said) };
        self.kit_send(send, cx);
    }

    /// すぐに見るの並びを置く（None は全員の既定に戻す）。
    fn kit_quick(&mut self, keys: Option<Vec<String>>, said: String, cx: &mut Cx) {
        let body = match keys {
            Some(keys) => json!({"source": source_of(&self.scope()), "keys": keys}),
            None => json!({"source": source_of(&self.scope()), "reset": true}),
        };
        let send = Send { path: "/api/pivot-quick".into(), ..self.kit_put("", body, said) };
        self.kit_send(send, cx);
    }

    /// 書いて、一覧を読み直す（続けて押した分は、読み直した後に書く: 前の改版の番号で書くと「ほかで直されています」になる）。
    fn kit_send(&mut self, s: Send, cx: &mut Cx) {
        if std::mem::replace(&mut self.pivot.kit.busy, true) {
            return;
        }
        let api = api(cx);
        let hold = api.hold();
        let rev = s.body["base_rev"].as_u64();
        let task = api.send_keep(cx, s.method, &s.path, s.query, s.body);
        cx.spawn(async move |this, cx| {
            let _hold = hold;
            let got = task.await;
            let mut note = match &got {
                Ok(d) if d["error"].is_null() => Some((s.said, true)).filter(|x| !x.0.is_empty()),
                _ => Some((words(got.clone(), "組み方を保存できませんでした"), false)),
            };
            let id = got.ok().filter(|d| d["error"].is_null()).map(|d| d["id"].clone()).filter(|id| !id.is_null());
            if let Some(id) = &id {
                let more = this.update(cx, |me, cx| {
                    if s.mark.is_some_and(|form| form == me.kit_form_now()) {
                        me.pivot.p.mark(id);
                        me.pivot_keep(cx);
                    }
                    // 自分の書き込みで進んだ番号は、続けて押した事にも（ほかの人の直しの分は進めない）
                    let key = id_text(id);
                    for w in me.pivot.kit.later.iter_mut().filter(|w| w.a.target() == Some(&key) && Some(w.rev) == rev) {
                        w.rev += 1;
                    }
                    let keys = me.pivot.kit.all.quick.iter().cloned().chain([id_text(id)]).collect::<Vec<_>>();
                    let body = json!({"source": source_of(&me.scope()), "keys": keys});
                    s.quick.then(|| api.send_keep(cx, "PUT", "/api/pivot-quick", String::new(), body))
                });
                if let Ok(Some(task)) = more {
                    let got = task.await;
                    if !matches!(&got, Ok(d) if d["error"].is_null()) {
                        let why = words(got, "すぐに見るを覚えられませんでした");
                        note = Some((format!("保存しましたが、すぐに見るには出せませんでした: {why}"), false));
                    }
                }
            }
            let made = s.saved.filter(|_| id.is_some());
            let Ok(task) = this.update(cx, |me, cx| api.send_keep(cx, "GET", PATH, q(&[("source", source_of(&me.scope()))]), Value::Null))
            else {
                return;
            };
            let got = task.await;
            let _ = this.update(cx, |me, cx| {
                (me.pivot.kit.busy, me.pivot.kit.saving) = (false, false);
                me.pivot.kit.wipe = made;
                me.kit_take(got, cx);
                me.kit_say(note, cx);
            });
        })
        .detach();
    }

    /// 済んだ事・しくじった訳を言う。続けて書いた分のしくじりは、後の知らせで消さない。面が閉じていれば、画面の知らせに出す。
    fn kit_say(&mut self, note: Option<(String, bool)>, cx: &mut Cx) {
        let Some((t, ok)) = note else { return };
        let k = &mut self.pivot.kit;
        if !ok && !k.open {
            self.pivot_say(&t, cx);
            return self.pivot_note(&t);
        }
        k.note = Some(match k.note.take() {
            Some((was, false)) if was != t => (format!("{was}／{t}"), false),
            _ => (t, ok),
        });
    }

    /// 描く前にする事（窓が要る）: 保存した名を欄から消す・読み書きの間に押した事を 1 つする。
    pub(super) fn kit_sync(&mut self, window: &mut Window, cx: &mut Cx) {
        if let Some(name) = self.pivot.kit.wipe.take() {
            // 書いている間に次の名を打っていたら、欄も選びもそのまま
            if self.pivot.kit.fresh.read(cx).value().trim() == name {
                // 次の保存は、また自分だけ から（全員の既定が選ばれたまま残ると、気づかずに全員の物を増やす）
                let k = &mut self.pivot.kit;
                (k.star, k.quick, k.scope) = (false, true, if k.all.login.is_empty() && k.all.edit_all { ORDER[1] } else { ORDER[0] });
                k.fresh.clone().update(cx, |f, cx| f.set_value("", window, cx));
            }
        }
        while !self.pivot.kit.busy && !self.pivot.kit.later.is_empty() {
            let w = self.pivot.kit.later.remove(0);
            if w.a.target().is_some_and(|id| self.pivot.kit.all.item(id).is_none()) {
                self.kit_say(Some((format!("「{}」は消されているので、直せませんでした", w.name), false)), cx);
                continue;
            }
            self.kit_act(w.a, w.rev, window, cx);
        }
    }

    /// Esc・ほかを押した: 名前を打つのをやめる → 確かめをやめる → 面を閉じる。→ 受けたか。
    pub(super) fn kit_esc(&mut self) -> bool {
        let k = &mut self.pivot.kit;
        k.naming.take().is_some() || k.sure.take().is_some() || std::mem::take(&mut k.open)
    }

    /// 見せる値（カラムが着くまでは無い: 役を当てはめられず、どの札も「使えません」になる）。
    pub(super) fn kit_vm(&self) -> Option<Vm> {
        let k = &self.pivot.kit;
        (k.all.loaded && self.pivot.p.comp.fields.is_some()).then(|| k.all.vm(&self.pivot.p.state(), k.open, &self.label_of()))
    }

    /// すぐに見るの札。big は、まだ行が無いときに真ん中へ大きく並べる形。
    fn kit_chip(&self, c: &Chip, look: Look, cx: &mut Cx) -> (AnyElement, Option<gpui::SharedString>) {
        let ink = match (c.off, c.mark) {
            (true, _) => pal::DISABLED,
            (_, "on") => pal::LL_TEAL_DARK,
            _ => pal::INK,
        };
        let tip = c.tip.clone();
        let big = look == Look::Big;
        let mut d = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(u(5.))
            .h(u(if big { 36. } else { 28. }))
            .px(u(match look {
                Look::Big => 12.,
                Look::Full => 8.,
                Look::Tight => 6.,
            }))
            .rounded(u(if big { 8. } else { 7. }))
            .border_1()
            .border_color(hex(pal::LINE))
            .bg(hex(pal::SURFACE))
            .text_size(u(if big { 13. } else { 12.5 }))
            .text_color(hex(ink))
            .when(look != Look::Tight, |d| {
                d.child(path_icon(visual::icon(&c.chart), 15., hex(if c.off { pal::DISABLED } else { pal::H_INPUT })))
            })
            .child(line(c.name.clone()).max_w(u(if big { 320. } else { NAME })));
        if c.star {
            d = d.child(div().flex_none().text_size(u(11.)).text_color(hex(pal::WARN_INK)).child("★"));
        }
        d = match (c.off, c.mark) {
            (true, _) => d.bg(hex(pal::PLAIN_SOFT)).border_color(hex(pal::PLAIN_SOFT)),
            (_, "on") => d.bg(hex(pal::LL_PALE)).border_color(hex(pal::H_XFER)).font_weight(FontWeight::BOLD),
            (_, "moved") => d.border_dashed().border_color(hex(pal::H_XFER)),
            _ => d.hover(|s| s.border_color(hex(pal::H_INPUT)).bg(hex(pal::SURFACE_3))),
        };
        let id = probe::id("pv-quick", Some(&c.id));
        let says = move |w: &mut Window, cx: &mut gpui::App| Tooltip::new(tip.clone()).build(w, cx);
        if c.off {
            return (d.id(id).tooltip(says).into_any_element(), None);
        }
        // 空の画面では、同じ組み方の札が段にも出る（同じ印では、どちらも押せなくなった）
        let own = if big { format!("{id}-big") } else { id.to_string() };
        let d = press(d, own, Do::Apply(c.id.clone(), true), cx).tooltip(says);
        (d.into_any_element(), Some(id))
    }

    /// 札の幅（描く前に、段に入る数を決める）。
    fn chip_w(c: &Chip, look: Look, window: &Window) -> f32 {
        let star = if c.star { 5. + text_w(window, "★", 11., false) } else { 0. };
        text_w(window, &c.name, 12.5, true).min(NAME) + if look == Look::Tight { 14. } else { 38. } + star
    }

    /// グラフの段の「すぐに見る」と「組み方 ▾」（room はこの段に残る幅。入らない札は後ろから隠し、数を「組み方 ▾」に添える）。
    pub(super) fn kit_bar(&self, room: f32, slim: bool, window: &Window, cx: &mut Cx) -> Option<Div> {
        let Some(vm) = self.kit_vm() else {
            // 一覧を読めなかった: 入口ごと消さずに、読み直せるようにする
            let (why, _) = self.pivot.kit.note.clone().filter(|_| !self.pivot.kit.all.loaded)?;
            let b = press(link_btn("組み方を読み直す"), "pv-qagain".into(), Do::Again, cx);
            let b = b.tooltip(move |w, cx| Tooltip::new(why.clone()).build(w, cx));
            return Some(Row::new(div().flex().flex_none().items_center()).child(b, Some("pv-qagain".into())).done());
        };
        let head = text_w(window, "すぐに見る", 12.5, true) + 8.;
        let plain = text_w(window, "組み方", 12.5, true) + text_w(window, "▾", 11., false) + 6. + 20. + 2.;
        let more_w = text_w(window, "ほか 99", 12., false) + 6.;
        let widths = |look: Look| -> Vec<f32> { vm.chips.iter().map(|c| Self::chip_w(c, look, window) + 6.).collect() };
        // 狭い窓は、いつも絵と頭の字を省いた形（状態で出たり消えたりすると、札の場所が動く）
        let full = if slim { (Look::Tight, 0.) } else { (Look::Full, head) };
        let (mut look, mut head, mut widths_of) = (full.0, full.1, widths(full.0));
        let tag_w = text_w(window, MOVED, 11.5, false) + 12. + 2. + 6.;
        // 名は切らずに出し、その分だけ札を減らす（段より長い名だけは切り、指すと全部出す）
        let most = (room - plain - tag_w - more_w).clamp(80., 480.);
        let fit = |name: &str, moved: bool, head: f32, widths: &[f32]| {
            let name_w = if name.is_empty() { 0. } else { text_w(window, name, 12.5, true).ceil().min(most) + 6. };
            let mut left = room - head - plain - name_w - if moved { tag_w } else { 0. } - 8.;
            if widths.iter().sum::<f32>() > left {
                left -= more_w;
            }
            widths
                .iter()
                .take_while(|w| {
                    left -= **w;
                    left >= 0.
                })
                .count()
        };
        // いまの組み方の札が入り切らずに隠れるときは、その名をボタンに出す（どれを当てているかが見えなくなる）
        let (mut name, mut moved) = (vm.name.clone(), !vm.name.is_empty() && !vm.on);
        let mut shown = fit(&name, moved, head, &widths_of);
        // 入り切らなければ、絵と余白を詰め、まだ入らなければ頭の字も省く（札が隠れると、当てるのに 2 回押す）
        for (l, h) in [(Look::Tight, full.1), (Look::Tight, 0.)] {
            if shown < vm.chips.len() {
                (look, head, widths_of) = (l, h, widths(l));
                shown = fit(&name, moved, head, &widths_of);
            }
        }
        let mut own = 0;
        if let Some(c) = vm.chips[shown..].iter().find(|c| !c.mark.is_empty()) {
            (name, moved, own) = (c.name.clone(), c.mark == "moved", 1);
            shown = fit(&name, moved, head, &widths_of);
        }
        // 名を出した札は、「ほか」に数えない
        let hid = vm.chips.len() - shown - own;
        let mut d = Row::new(div().flex().flex_none().items_center().gap(u(6.)));
        if shown > 0 && head > 0. {
            let t = div().flex_none().text_size(u(12.5)).font_weight(FontWeight::BOLD).text_color(hex(pal::H_META)).child("すぐに見る");
            d = d.child(t, None);
        }
        for c in &vm.chips[..shown] {
            let (e, id) = self.kit_chip(c, look, cx);
            d = d.child(e, id);
        }
        let open = self.pivot.kit.open;
        let mut b = ghost_btn("組み方").h(u(28.)).px(u(10.)).gap(u(6.)).text_size(u(12.5));
        if !name.is_empty() && !moved || open {
            b = b.bg(hex(pal::LL_PALE)).border_color(hex(pal::H_XFER)).text_color(hex(pal::LL_TEAL_DARK));
        }
        let mut tip = String::from(
            "組み方（行・列・値・グラフの形・小計・総計・月で区切る・数値ラベル）を当てる・保存する・すぐに見るに出す物を選ぶ",
        );
        if !name.is_empty() {
            tip = format!("いまの組み方: {name}{}\n{tip}", if moved { "（当てたあとに変えています）" } else { "" });
            b = b.child(line(name).max_w(u(most)));
        }
        if moved {
            // すぐに見るの札と同じ点線
            b = b.border_dashed().border_color(hex(pal::H_XFER)).child(changed(MOVED));
        }
        if hid > 0 {
            let t = if shown > 0 { format!("ほか {hid}") } else { format!("{hid} つ") };
            b = b.child(div().flex_none().text_size(u(12.)).font_weight(FontWeight::NORMAL).text_color(hex(pal::MUTED)).child(t));
        }
        let b = b.child(line(if open { "▴" } else { "▾" }).flex_none().text_size(u(11.)));
        let b = press(b, "pv-qpick".into(), Do::Open, cx).tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx));
        let hold = Row::new(div().relative().flex_none()).child(b, Some("pv-qpick".into())).done();
        let pop = open.then(|| {
            div().absolute().right_0().bottom(u(-2.)).child(match self.pivot.kit.at {
                Some(at) => drop_from(at, self.kit_pop(&vm, window, cx), 2),
                None => drop_right(28., self.kit_pop(&vm, window, cx), 2),
            })
        });
        Some(d.child(hold.children(pop), None).done())
    }

    /// まだ行が無いときに、真ん中に並べる札。
    pub(super) fn kit_big(&self, cx: &mut Cx) -> Option<Div> {
        let vm = self.kit_vm().filter(|v| !v.chips.is_empty())?;
        let mut d = Row::new(div().flex().flex_wrap().gap(u(8.)));
        for c in &vm.chips {
            let (e, id) = self.kit_chip(c, Look::Big, cx);
            d = d.child(e, id);
        }
        let head = div().text_size(u(13.)).font_weight(FontWeight::BOLD).text_color(hex(pal::H_META)).child("すぐに見るなら");
        Some(div().flex().flex_col().gap(u(8.)).pt(u(6.)).child(head).child(d.done()))
    }

    /// 「組み方」の面。
    fn kit_pop(&self, vm: &Vm, window: &Window, cx: &mut Cx) -> Stateful<Div> {
        let k = &self.pivot.kit;
        let small = |t: String| div().text_size(u(12.)).line_height(u(18.)).text_color(hex(pal::MUTED)).child(t);
        // 済んだ事・しくじった訳は、面の使い方の行に代えて出す（出るたびに、下の並びと保存の欄が動かない）
        let says = match &k.note {
            Some((t, ok)) => {
                let ink = if *ok { pal::LL_TEAL_DARK } else { pal::DANGER };
                small(t.clone()).font_weight(FontWeight::BOLD).text_color(hex(ink))
            }
            None if vm.secs.iter().any(|s| s.lines.iter().any(|l| l.star == "☆")) => small(
                "名前を押すと当てます。★ は最初に当てる物、☆ は先に当たる ★（自分だけ → 全員 → 全員の既定の順）がほかにある物です".into(),
            ),
            None => small("名前を押すと当てます。☑ はすぐに見るに出す物、★ は組み方が空のまま開いたときに当てる物です".into()),
        };
        let title = div().flex_none().text_size(u(14.)).font_weight(FontWeight::BOLD).child("組み方");
        let head = div().flex().items_baseline().gap(u(10.)).child(title).child(says.flex_1().min_w_0());
        let skip = (k.all.skip > 0).then(|| small(format!("読めない組み方が {} 件あり、出していません", k.all.skip)));
        let mut list = div().flex().flex_col().gap(u(5.));
        for sec in &vm.secs {
            let mark = match sec.scope {
                "me" => Icon::Me,
                "all" => Icon::All,
                _ => Icon::Lock,
            };
            let who = if sec.scope == "me" && !k.all.login.is_empty() { format!("（{}）", k.all.login) } else { String::new() };
            let title = div()
                .flex()
                .items_center()
                .gap(u(5.))
                .text_size(u(12.))
                .text_color(hex(pal::H_META))
                .child(icon(mark, 15., hex(pal::H_META)))
                .child(div().font_weight(FontWeight::BOLD).child(format!("{}{who}", scope_name(sec.scope))))
                .child(div().ml(u(6.)).text_color(hex(pal::MUTED)).child(format!("直せる人: {}", scope_edit(sec.scope))))
                .children(sec.lines.is_empty().then(|| div().ml(u(10.)).text_color(hex(pal::MUTED)).child(sec.empty)));
            let mut rows = Row::new(div().flex().flex_col().gap(u(1.))).child(title, None);
            for l in &sec.lines {
                rows = rows.child(self.kit_line(l, window, cx), None);
            }
            list = list.child(rows.done());
        }
        // ボタンの下に収まる高さ（面がボタンと文を覆うと、どれを組んでいるかが見えない）
        let under = k.at.map_or(250., |at| at.1);
        let long = |l: &Line| Self::kit_long(l, window);
        let rows: f32 =
            vm.secs.iter().map(|s| 30. + s.lines.len() as f32 * 49. + s.lines.iter().filter(|l| long(l)).count() as f32 * 50.).sum();
        let high = (window.viewport_size().height.as_f32() / zoom() - under - 74.).max(260.).min(rows.max(320.));
        let list = div().id("pv-plist").child(list);
        let close = cx.listener(|me, e: &MouseDownEvent, _, cx| {
            if !pressed("pv-qpick", e, cx) {
                me.kit_settle(cx);
                (me.pivot.kit.open, me.pivot.kit.sure) = (false, None);
                cx.notify();
            }
        });
        let left = div().flex().flex_col().flex_1().min_w_0().child(long_list(list, &k.scroll, high));
        let right = div().flex().flex_col().flex_none().w(u(POP.1)).gap(u(14.)).pl(u(14.)).border_l_1().border_color(hex(pal::LINE_SOFT));
        let right = right.children(skip).child(self.kit_order(vm, (high - FORM).max(130.), cx)).child(self.kit_form(window, cx));
        pop_box(POP.0)
            .child(head)
            .child(div().flex().gap(u(14.)).pt(u(8.)).border_t_1().border_color(hex(pal::LINE_SOFT)).child(left).child(right))
            .id("pv-ppop")
            .occlude()
            .on_mouse_down_out(close)
    }

    /// すぐに見るの並び（▲ ▼ で動かす）。
    fn kit_order(&self, vm: &Vm, high: f32, cx: &mut Cx) -> Div {
        let small = |t: &'static str| div().text_size(u(12.)).line_height(u(18.)).text_color(hex(pal::MUTED)).child(t);
        let head = div().flex_1().text_size(u(12.5)).font_weight(FontWeight::BOLD).child("すぐに見るの並び");
        let mut top = Row::new(div().flex().items_center().h(u(22.))).child(head, None);
        if vm.custom {
            top = top.child(press(link_btn("全員の既定に戻す"), "pv-qreset".into(), Do::Reset, cx), Some("pv-qreset".into()));
        } else {
            top = top.child(small("全員の既定のまま"), None);
        }
        let mut d = Row::new(div().flex().flex_col());
        if vm.chips.is_empty() {
            d = d.child(small("何も出していません。左の ☑ で選びます"), None);
        }
        let can = !self.pivot.kit.all.login.is_empty();
        for (i, c) in vm.chips.iter().enumerate() {
            let step = |up: bool, on: bool, cx: &mut Cx| {
                let b = div().flex().flex_none().items_center().justify_center().w(u(26.)).h(u(24.)).rounded(u(5.)).text_size(u(9.));
                let (t, by, id) = if up { ("▲", -1, format!("pv-qleft={i}")) } else { ("▼", 1, format!("pv-qright={i}")) };
                if on {
                    let b = b.text_color(hex(pal::H_INPUT)).hover(|s| s.bg(hex(pal::SURFACE_4))).child(t);
                    (press(b, id.clone(), Do::Move(c.id.clone(), by), cx).into_any_element(), Some(gpui::SharedString::from(id)))
                } else {
                    (b.text_color(hex(pal::LINE)).child(t).into_any_element(), None)
                }
            };
            let (up, uid) = step(true, can && i > 0, cx);
            let (down, did) = step(false, can && i + 1 < vm.chips.len(), cx);
            let ink = if c.off { pal::DISABLED } else { pal::INK };
            let b = Row::new(div().flex().items_center().h(u(27.)).border_t_1().border_color(hex(pal::LINE_SOFT)))
                .child(div().flex_none().w(u(20.)).text_size(u(12.)).text_color(hex(pal::MUTED)).child(format!("{}", i + 1)), None)
                .child(line(c.name.clone()).flex_1().min_w_0().text_size(u(12.5)).text_color(hex(ink)), None)
                .child(up, uid)
                .child(down, did);
            d = d.child(b.done(), None);
        }
        // 多くても面を伸ばさない（伸びると面が上へずれ、ボタンと文を覆う）
        let list = long_list(div().id("pv-qorder").child(d.done()), &self.pivot.kit.order, high - 22.);
        div().flex().flex_col().child(top.done()).child(list)
    }

    /// 名が、右のボタンに押されて入らないか（入らなければ、ボタンを次の段へ）。
    fn kit_long(l: &Line, window: &Window) -> bool {
        l.edit && text_w(window, &l.name, 13., true) > 130.
    }

    /// 組み方 1 つの行: ☑・名前と中身（押すと当てる）・★・上書き・名前・削除。
    fn kit_line(&self, l: &Line, window: &Window, cx: &mut Cx) -> Div {
        let k = &self.pivot.kit;
        let id = |a: &str| probe::id(a, Some(&l.id));
        let off = !l.off.is_empty();
        let d = div().flex().items_center().gap(u(8.)).min_h(u(38.)).pl(u(8.)).pr(u(4.)).rounded(u(7.));
        let long = Self::kit_long(l, window);
        let mut d = Row::new(d.when(l.now, |d| d.bg(hex(pal::LL_PALE))).when(long, |d| d.flex_wrap().pb(u(4.))));
        let can = !k.all.login.is_empty();
        let pin = div().flex().flex_none().items_center().justify_center().size(u(26.)).child(checkbox(l.pin, false, !can));
        d = match can {
            true => d.child(press(pin, id("pv-pin").to_string(), Do::Pin(l.id.clone()), cx), Some(id("pv-pin"))),
            false => d.child(pin, None),
        };
        if k.naming.as_deref() == Some(l.id.as_str()) {
            let on = gpui::Focusable::focus_handle(k.name.read(cx), cx).is_focused(window);
            d = d.child(plain_field(&k.name, 28., 13., on).flex_1().min_w_0(), Some("pv-pname".into()));
        } else {
            let top = div()
                .flex()
                .items_center()
                .gap(u(6.))
                .child(path_icon(visual::icon(&l.chart), 15., hex(if off { pal::DISABLED } else { pal::H_INPUT })))
                .child(div().min_w_0().overflow_hidden().text_ellipsis().line_clamp(2).font_weight(FontWeight::BOLD).child(l.name.clone()))
                .children((!l.star.is_empty()).then(|| {
                    let ink = if l.star == "★" { pal::WARN_INK } else { pal::DISABLED };
                    div().flex_none().text_size(u(12.)).text_color(hex(ink)).child(l.star)
                }))
                .children(l.now.then(|| {
                    // いま当てている物と、当てたあとに変えた物（すぐに見るの札の実線・点線と同じ分け方）
                    if l.moved {
                        changed("いま・変えた")
                    } else {
                        tag("いま")
                    }
                }));
            let under = if off { l.off.clone() } else { l.inside.clone() };
            let full = format!("{}\n{under}", l.name);
            let b = div().flex().flex_col().flex_1().min_w(u(if long { 420. } else { 0. })).py(u(3.)).text_color(hex(if off {
                pal::DISABLED
            } else {
                pal::INK
            }));
            let b = b.child(top).child(line(under).text_size(u(12.)).text_color(hex(pal::MUTED)));
            let says = move |w: &mut Window, cx: &mut gpui::App| Tooltip::new(full.clone()).build(w, cx);
            d = if off {
                d.child(b.id(id("pv-papply")).tooltip(says), None)
            } else {
                let b = b.rounded(u(6.)).hover(|s| s.bg(hex(pal::SURFACE_4)));
                d.child(press(b, id("pv-papply").to_string(), Do::Apply(l.id.clone(), false), cx).tooltip(says), Some(id("pv-papply")))
            };
        }
        if l.edit {
            let own = k.all.item(&l.id).is_some_and(|p| p.star);
            let star = press(
                row_btn(if own { "★ 外す" } else { "★ 最初に当てる" }, ACTS[0]).when(long, |d| d.ml_auto()),
                id("pv-pstd").to_string(),
                Do::Star(l.id.clone()),
                cx,
            );
            let sure = |x: Sure| k.sure.as_ref().is_some_and(|s| s.0 == l.id && s.1 == x);
            d = d.child(star, Some(id("pv-pstd")));
            if self.pivot.p.has_rows() {
                let t = if sure(Sure::Over) { "上書きする" } else { "上書き" };
                let b = row_btn(t, ACTS[1]).when(sure(Sure::Over), |d| d.border_color(hex(pal::H_XFER)).font_weight(FontWeight::BOLD));
                d = d.child(press(b, id("pv-pover").to_string(), Do::Sure(l.id.clone(), true), cx), Some(id("pv-pover")));
            }
            let b = press(row_btn("名前", ACTS[2]), id("pv-pren").to_string(), Do::Name(l.id.clone()), cx);
            d = d.child(b, Some(id("pv-pren")));
            let b = press(del_btn(sure(Sure::Del), ACTS[3]), id("pv-pdel").to_string(), Do::Sure(l.id.clone(), false), cx);
            d = d.child(b, Some(id("pv-pdel")));
        }
        d.done()
    }

    /// いまの組み方を保存する所。
    fn kit_form(&self, window: &Window, cx: &mut Cx) -> Div {
        let k = &self.pivot.kit;
        let ring = gpui::Focusable::focus_handle(k.fresh.read(cx), cx).is_focused(window);
        let ok = self.pivot.p.has_rows();
        let go = if ok && !k.fresh.read(cx).value().trim().is_empty() {
            press(primary_btn("保存"), "pv-psave".into(), Do::Save, cx).into_any_element()
        } else {
            primary_btn_off("保存").into_any_element()
        };
        let field = plain_field(&k.fresh, 30., 13., ring).flex_1().min_w_0();
        let first =
            Row::new(div().flex().items_center().gap(u(8.))).child(field, Some("pv-pnew".into())).child(go, Some("pv-psave".into()));
        let mut scopes = Row::new(div().flex().items_center().gap(u(12.)).text_size(u(12.5)));
        for s in ORDER {
            let can = match s {
                "me" => !k.all.login.is_empty(),
                "all" => k.all.edit_all,
                _ => k.all.edit_default,
            };
            if s == "default" && !can {
                continue;
            }
            let ink = if can { pal::INK } else { pal::DISABLED };
            let b = div().flex().flex_none().items_center().gap(u(5.)).h(u(26.)).text_color(hex(ink));
            let b = b.child(radio(k.scope == s, !can)).child(line(scope_name(s)));
            let id = probe::id("pv-pscope", Some(s));
            scopes = match can {
                true => scopes.child(press(b, id.to_string(), Do::Scope(s), cx), Some(id)),
                false => {
                    let tip = if s == "me" {
                        "ログイン ID が分からないので置けません"
                    } else {
                        "マスタを書ける人だけが置けます"
                    };
                    scopes.child(b.id(id).tooltip(move |w, cx| Tooltip::new(tip).build(w, cx)), None)
                }
            };
        }
        let mut last = Row::new(div().flex().items_center().gap(u(12.)).text_size(u(12.5)));
        for (t, name, on, can, a) in [
            ("すぐに見るに出す", "pv-pquick", k.quick, !k.all.login.is_empty(), Do::Quick),
            ("★ 最初に当てる", "pv-pfirst", k.star, true, Do::First),
        ] {
            let b = div().flex().flex_none().items_center().gap(u(5.)).h(u(26.)).child(checkbox(on && can, false, !can)).child(line(t));
            last = match can {
                true => last.child(press(b, name.into(), a, cx), Some(name.into())),
                false => last.child(b.text_color(hex(pal::DISABLED)), None),
            };
        }
        let head = div().text_size(u(12.5)).font_weight(FontWeight::BOLD).child("いまの組み方を保存");
        let d = Row::new(div().flex().flex_col().gap(u(4.)).pt(u(10.)).border_t_1().border_color(hex(pal::LINE_SOFT))).child(head, None);
        let need = "行の段を 1 つ入れると、保存できます";
        let d = d.children((!ok).then(|| (div().text_size(u(12.)).text_color(hex(pal::MUTED)).child(need), None)));
        d.child(first.done(), None).child(scopes.done(), None).child(last.done(), None).done()
    }

    /// 「Excel に出力」（集計表を見ているとき）。
    pub(super) fn pivot_excel_btn(&self, chip: Stateful<Div>, narrow: bool, cx: &mut Cx) -> Stateful<Div> {
        let none = self.pivot.p.shown.is_none() || self.pivot.p.busy;
        let off = none || save::busy(cx);
        let tip = if none {
            "出す集計がありません（行を 1 つ入れると出せます）"
        } else {
            "いまの集計表の全部を、小計・総計つきで Excel に出します（値は数のまま）"
        };
        super::saved::excel_look(chip, if narrow { "Excel" } else { "Excel に出力" }, off)
            .tooltip(move |w, cx| Tooltip::new(tip).build(w, cx))
            .when(!off, |d| d.on_click(cx.listener(|me, _, _, cx| me.pivot_excel(cx))))
    }

    fn pivot_excel(&mut self, cx: &mut Cx) {
        let Some(d) = self.pivot.p.shown.clone().filter(|_| !self.pivot.p.busy) else { return };
        let Some(turn) = save::begin(cx, "集計表を Excel に出力しています") else { return };
        let mut job = Job { p: self.pivot.p.panel(), d, conds: self.export_conds() };
        let (table, title) = (self.src.at(&self.table), self.src.name.clone());
        let now = chrono::Local::now();
        let hold = api(cx).hold();
        cx.spawn(async move |_, cx| {
            let _hold = hold;
            let name = save::safe(&format!("{title}_{table}_集計_{}.xlsx", now.format("%Y%m%d-%H%M")));
            job.conds.insert(0, ["一覧".into(), title]);
            let when = now.format("%Y/%m/%d %H:%M").to_string();
            save::excel(cx, turn, name, move || job.sheets(when)).await;
        })
        .detach();
    }
}

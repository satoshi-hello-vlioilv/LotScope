//! 置き場を変える欄（上のフォルダ＋フォルダの名前 → 確かめる → 変える）。「マスタの置き場」と「配布の置き場」が同じ部品を使う。
//! 場所ごとの違い（確かめる道・言葉・変えた後の形）は `Bed` の枝で決める。

use super::place::note;
use super::sources::{said_box, Mood};
use super::srcform::pick_btn;
use super::*;
use crate::model::conv::word;
use crate::model::pathpick::same;
use crate::model::placeform::{self as pf, Kind};
use crate::model::release as rl;
use crate::model::srcform::Pick;
use crate::theme::mono_font;
use crate::view::pathpick::{self, PathPick};
use crate::widgets::{checkbox, edit_field, ghost_btn, primary_btn, primary_btn_off};
use gpui::{px, SharedString};

/// 打つのが止まってから確かめるまでの間。
const REST: Duration = Duration::from_millis(350);

/// どの置き場か。
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Bed {
    Master,
    Release,
}

const MASTER: Pick = Pick {
    purpose: "master",
    title: "マスタの置き場を置く場所を選ぶ",
    note: "マスタを入れる、上のフォルダを選びます（印つきを選ぶと、そこへ切り替えます）。",
};
const RELEASE: Pick = Pick {
    purpose: "release",
    title: "配布の置き場を置く場所を選ぶ",
    note: "版を入れる、上のフォルダを選びます（印つきを選ぶと、そこへ切り替えます）。",
};

/// 変えられるかの様子。
#[derive(Clone, Default)]
pub(super) enum Check {
    #[default]
    None,
    /// 送らずに分かること・確かめている間の字（押せないボタンの隣に出す）
    Say(String),
    Got(Value),
}

/// 欄（上のフォルダ・名前）。
#[derive(Clone, Copy, PartialEq)]
enum Part {
    Parent,
    Name,
}

#[derive(Default)]
pub(super) struct Plot {
    pub(super) parent: String,
    pub(super) name: String,
    /// いまの物を写すか（配布の置き場だけが聞く）
    pub(super) copy: bool,
    /// 打つ欄（値を外から入れたときは作り直す）
    pub(super) ins: Option<[Entity<InputState>; 2]>,
    /// よく使う場所
    pub(super) places: Vec<Value>,
    pub(super) path: Option<Entity<PathPick>>,
    pub(super) check: Check,
    seq: usize,
}

impl Plot {
    /// 閉じる（走っている確かめの答えは捨てる）。
    pub(super) fn close(&mut self) {
        *self = Plot { seq: self.seq + 1, ..Plot::default() };
    }

    pub(super) fn args(&self) -> Value {
        json!({"parent": self.parent, "name": self.name})
    }
}

impl Bed {
    /// 操作の名（spParent・rlParent など。突き合わせの筋書きが使う）。
    fn id(self, part: &str) -> SharedString {
        format!("{}{part}", if self == Bed::Master { "sp" } else { "rl" }).into()
    }

    fn pick(self) -> Pick {
        if self == Bed::Master {
            MASTER
        } else {
            RELEASE
        }
    }

    /// よく使う場所（いまの置き場と、欄に入っている物は出さない）。
    fn chips(self, places: &[Value], parent: &str) -> Vec<(String, String, bool)> {
        pf::chips(places, parent, self.pick().purpose)
    }

    fn kind(self, pl: &Value) -> Kind {
        if self == Bed::Master {
            pf::kind(pl)
        } else {
            rl::kind(pl)
        }
    }

    pub(super) fn go(self, pl: &Value) -> &'static str {
        if self == Bed::Master {
            pf::go(pl)
        } else {
            rl::go(pl)
        }
    }

    /// 確かめた結果（調子と字）。
    pub(super) fn verdict(self, pl: &Value) -> (Mood, String) {
        let bad = self.kind(pl) == Kind::No;
        if self == Bed::Release {
            return (if bad { Mood::Bad } else { Mood::Ok }, rl::verdict(pl));
        }
        let (care, main, then) = pf::verdict(pl);
        let mood = match bad {
            true => Mood::Bad,
            _ if !care.is_empty() => Mood::Wait,
            _ => Mood::Ok,
        };
        (mood, [care, main, then.to_string()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n"))
    }
}

impl Master {
    pub(super) fn plot(&mut self, b: Bed) -> &mut Plot {
        if b == Bed::Master {
            &mut self.spot.plot
        } else {
            &mut self.rel.plot
        }
    }

    fn plot_ref(&self, b: Bed) -> &Plot {
        if b == Bed::Master {
            &self.spot.plot
        } else {
            &self.rel.plot
        }
    }

    /// いまの置き場。
    fn bd_now(&self, b: Bed) -> String {
        if b == Bed::Master { pf::now(&self.spot.d) } else { rl::here(&self.rel.d) }.into()
    }

    fn bd_can(&self, b: Bed) -> bool {
        if b == Bed::Master {
            self.spot.d["canChange"] == true
        } else {
            self.rel.form && self.rl_can()
        }
    }

    /// 確かめる・変えるときに送る物。
    pub(super) fn bd_body(&self, b: Bed) -> Value {
        let p = self.plot_ref(b);
        let mut v = p.args();
        if b == Bed::Release {
            let d = &self.rel.d;
            (v["from"], v["copy"]) = (json!(if rl::can_copy(d) { word(&d["found"]) } else { "" }), json!(p.copy));
        }
        v
    }

    /// 変えた後のフォルダの形。
    pub(super) fn bd_tree(&self, b: Bed, pl: &Value) -> Vec<pf::Root> {
        let p = self.plot_ref(b);
        let to = (p.parent.as_str(), p.name.as_str());
        if b == Bed::Master {
            pf::tree(pf::now(&self.spot.d), to, pl)
        } else {
            rl::tree(&self.rel.d, to, pl)
        }
    }

    /// 欄へ値を入れる（名前は None なら、いまのまま）。
    pub(super) fn bd_fill(&mut self, b: Bed, parent: String, name: Option<String>, cx: &mut Cx) {
        let p = self.plot(b);
        (p.parent, p.ins) = (parent, None);
        if let Some(n) = name {
            p.name = n;
        }
        self.bd_check(b, false, cx);
    }

    /// 変えられるかを確かめる。rest: 打っている途中なので、止まるまで待つ。
    pub(super) fn bd_check(&mut self, b: Bed, rest: bool, cx: &mut Cx) {
        let (can, cur) = (self.bd_can(b), self.bd_now(b));
        let p = self.plot(b);
        p.seq += 1;
        if !can {
            return;
        }
        // 配布の置き場は、いまの場所のままでも中身の箱が答える（写さずに開き直す形がある）
        if let Some(t) = (b == Bed::Master).then(|| pf::early(&cur, &p.parent, &p.name)).flatten() {
            p.check = Check::Say(t.into());
            return cx.notify();
        }
        // 前の答えは、値が変わった時点で使わない（押せるボタンも止める）
        p.check = Check::Say("確かめています…".into());
        let my = p.seq;
        let path = if b == Bed::Master { "/api/masters/place/check" } else { "/api/release/place/check" };
        let body = self.bd_body(b);
        let hold = api(cx).hold();
        cx.spawn(async move |this, cx| {
            if rest {
                cx.background_executor().timer(REST).await;
            }
            let Ok(Some(task)) =
                this.update(cx, |me, cx| (me.plot_ref(b).seq == my).then(|| api(cx).send_keep(cx, "POST", path, String::new(), body)))
            else {
                return;
            };
            let got = task.await.unwrap_or_else(|e| json!({"ok": false, "error": e}));
            drop(hold);
            let _ = this.update(cx, |me, cx| {
                let p = me.plot(b);
                if p.seq == my {
                    p.check = Check::Got(got);
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    /// 変えられるときの答え。
    pub(super) fn bd_ready(&self, b: Bed) -> Option<&Value> {
        match &self.plot_ref(b).check {
            Check::Got(v) if b.kind(v) != Kind::No && !self.saving => Some(v),
            _ => None,
        }
    }

    fn bd_go(&mut self, b: Bed, cx: &mut Cx) {
        if b == Bed::Master {
            self.sp_go(cx)
        } else {
            self.rl_move(cx)
        }
    }

    fn bd_pick(&mut self, b: Bed, cx: &mut Cx) {
        let p = self.plot_ref(b);
        if p.path.is_some() {
            return;
        }
        let at = p.parent.clone();
        let v = cx.new(|cx| PathPick::new(b.pick(), at, String::new(), cx));
        cx.subscribe(&v, move |me: &mut Self, v, ev: &pathpick::Ev, cx| {
            me.plot(b).path = None;
            if let pathpick::Ev::Picked(p) = ev {
                let was = b.chips(&me.plot_ref(b).places, "");
                let place = v.read(cx).marked() || was.iter().any(|c| c.2 && same(&c.1, p));
                let (parent, name) = pf::picked(p, place);
                me.bd_fill(b, parent, name, cx);
            }
            cx.notify();
        })
        .detach();
        self.plot(b).path = Some(v);
        cx.notify();
    }

    // ---- 描く ----

    pub(super) fn bd_dress(&mut self, b: Bed, window: &mut Window, cx: &mut Cx) {
        if self.plot_ref(b).ins.is_some() || !self.bd_can(b) {
            return;
        }
        let make = |part: Part, v: String, hint: &'static str, window: &mut Window, cx: &mut Cx| {
            let st = cx.new(|cx| InputState::new(window, cx).placeholder(hint).default_value(v));
            cx.subscribe(&st, move |me: &mut Self, st, ev: &InputEvent, cx| match ev {
                InputEvent::Change => {
                    let v = st.read(cx).value().to_string();
                    let p = me.plot(b);
                    let at = if part == Part::Parent { &mut p.parent } else { &mut p.name };
                    if *at != v {
                        *at = v;
                        me.bd_check(b, true, cx);
                    }
                }
                InputEvent::PressEnter { .. } => me.bd_go(b, cx),
                _ => {}
            })
            .detach();
            st
        };
        let p = self.plot_ref(b);
        let (parent, name) = (p.parent.clone(), p.name.clone());
        let parent = make(Part::Parent, parent, "例: \\\\サーバー\\共有\\検査データ", window, cx);
        let name = make(Part::Name, name, "", window, cx);
        self.plot(b).ins = Some([parent, name]);
    }

    /// 欄と、よく使う場所の札。
    fn bd_fields(&self, b: Bed, [parent, name]: &[Entity<InputState>; 2], window: &mut Window, cx: &mut Cx) -> Div {
        let p = self.plot_ref(b);
        let label = |t: &str| div().text_size(u(fs::SM)).font_weight(FontWeight::BOLD).text_color(hex(pal::MUTED)).child(t.to_string());
        let on = |st: &Entity<InputState>, cx: &Cx| st.read(cx).focus_handle(cx).is_focused(window);
        let (at_parent, at_name) = (on(parent, cx), on(name, cx));
        let field = |st: &Entity<InputState>, on: bool| edit_field(st, 32., 13.5, on, false).flex_1().min_w_0().font_family(mono_font());
        let open = p.path.clone();
        let pick = pick_btn(b.id("Pick"), b.pick().purpose, open.is_some());
        let pick = pick.on_click(cx.listener(move |me, _, _, cx| me.bd_pick(b, cx)));
        let up = Row::new(div().flex().items_center().gap(u(6.))).child(field(parent, at_parent), Some(b.id("Parent")));
        let up = up.child(pick, Some(b.id("Pick"))).done();
        // 窓は、欄の左の端にそろえて下に開く
        let up = div().relative().child(up);
        let up = up.children(open.map(|v| div().absolute().left_0().bottom_0().child(crate::widgets::drop_list(32., v, 3))));
        let down = Row::new(div().flex()).child(field(name, at_name), Some(b.id("Name")));
        let col = || div().flex().flex_col().gap(u(4.)).min_w_0();
        let sep = div().flex_none().pb(u(4.)).text_size(u(18.)).font_weight(FontWeight::BOLD).text_color(hex(pal::MUTED));
        let grid = div().flex().items_end().gap(u(8.));
        let grid = grid
            .child(col().flex_grow(3.).flex_basis(px(0.)).child(label("置く場所（上のフォルダ）")).child(up))
            .child(sep.child(pf::sep(&self.bd_now(b)).to_string()))
            .child(col().flex_grow(1.4).flex_basis(px(0.)).child(label("フォルダの名前")).child(down.done()));
        div().flex().flex_col().gap(u(8.)).child(grid).children(self.bd_chips(b, cx))
    }

    /// 欄・変えた後の形・確かめた結果・決めるボタン。
    pub(super) fn bd_form(&self, b: Bed, card: Div, window: &mut Window, cx: &mut Cx) -> Div {
        let p = self.plot_ref(b);
        let Some(ins) = &p.ins else { return card };
        let mut card = card.child(self.bd_fields(b, ins, window, cx));
        if b == Bed::Release {
            card = card.child(self.bd_copy(cx));
        }
        let (mut word, mut wait, mut last) = ("写して、この置き場に変える", None, None);
        match &p.check {
            Check::None => {}
            Check::Say(t) => wait = Some(note(t.clone()).flex_1().min_w_0()),
            Check::Got(pl) => {
                word = b.go(pl);
                let inside = if b == Bed::Release { rl::inside(&self.rel.d, pl) } else { vec![] };
                let (tree, said) = (tree_box(&self.bd_tree(b, pl), &inside), div().flex().child(said_box(&b.verdict(pl))));
                // 配布の木は版の数だけ伸びるので、答えとボタンを先に置く（押す物が画面の外へ出ない）
                if b == Bed::Release {
                    card = card.child(said);
                    last = Some(tree);
                } else {
                    card = card.child(tree).child(said);
                }
            }
        }
        let go = if self.bd_ready(b).is_some() { primary_btn(word).cursor_pointer() } else { primary_btn_off(word) };
        let go = go.h(u(32.)).px(u(16.)).id(b.id("Go")).on_click(cx.listener(move |me, _, _, cx| me.bd_go(b, cx)));
        let mut acts = Row::new(div().flex().items_center().gap(u(12.))).child(go, Some(b.id("Go")));
        if b == Bed::Release {
            let stop = ghost_btn("やめる").h(u(32.)).id(b.id("Stop")).cursor_pointer();
            let stop = stop.on_click(cx.listener(|me, _, _, cx| {
                if !me.saving {
                    me.rl_form(cx)
                }
            }));
            acts = acts.child(stop, Some(b.id("Stop")));
            if let Check::Got(pl) = &p.check {
                let dest = line(crate::model::conv::word(&pl["dest"]).to_string()).font_family(mono_font()).text_size(u(fs::SM));
                acts = acts.child(div().flex().min_w_0().gap(u(8.)).child(note("新しい置き場".into()).flex_none()).child(dest), None);
            }
        }
        card.child(wait.into_iter().fold(acts, |r, t| r.child(t, None)).done()).children(last)
    }

    /// いまの物を写すか。
    fn bd_copy(&self, cx: &mut Cx) -> Div {
        let (can, on) = (rl::can_copy(&self.rel.d), self.rel.plot.copy);
        let why = if can {
            "前の置き場は消さずに残します（あとで要らなければ手で消せます）"
        } else {
            "いまの置き場に届かないので写せません（切り替えるだけになります）"
        };
        let d = div().id("rlCopy").flex().items_center().gap(u(8.)).text_size(u(13.)).child(checkbox(on, false, !can));
        let d = d.child(div().flex_none().child("置いてある版・配る版・配る入口を、そのまま新しい置き場へ写す"));
        let d = d.child(note(why.into()).flex_1().min_w_0());
        let d = match can {
            false => d.text_color(hex(pal::MUTED)),
            true => d.cursor_pointer().on_click(cx.listener(|me, _, _, cx| {
                me.rel.plot.copy = !me.rel.plot.copy;
                me.bd_check(Bed::Release, false, cx);
            })),
        };
        Row::new(div().flex()).child(d, Some("rlCopy".into())).done()
    }

    /// よく使う場所の札。
    fn bd_chips(&self, bed: Bed, cx: &mut Cx) -> Option<Div> {
        let p = self.plot_ref(bed);
        let list = bed.chips(&p.places, &p.parent);
        if list.is_empty() {
            return None;
        }
        let head = div().flex_none().text_size(u(fs::XS)).font_weight(FontWeight::BOLD).text_color(hex(pal::MUTED)).child("よく使う場所");
        let mut r = Row::new(div().flex().flex_wrap().items_center().gap(u(6.))).child(head, None);
        for (i, (label, path, place)) in list.into_iter().enumerate() {
            let id = probe::id(&bed.id("Chip"), Some(&i.to_string()));
            let code =
                line(path.clone()).font_family(mono_font()).text_size(u(12.)).font_weight(FontWeight::BOLD).text_color(hex(pal::H_INPUT));
            let b = div().id(id.clone()).flex().flex_col().min_w_0().max_w(u(420.)).px(u(10.)).py(u(4.)).rounded(u(8.)).border_1();
            let b = b.border_color(hex(pal::LINE)).bg(hex(pal::SURFACE)).cursor_pointer();
            let b = b.hover(|s| s.border_color(hex(pal::H_INPUT)).bg(hex(pal::INPUT_SOFT)));
            let b = b.child(code).child(div().text_size(u(fs::XS)).line_height(u(15.)).text_color(hex(pal::MUTED)).child(label));
            let b = tip(b, path.clone()).on_click(cx.listener(move |me, _, _, cx| {
                let (parent, name) = pf::picked(&path, place);
                me.bd_fill(bed, parent, name, cx);
            }));
            r = r.child(b, Some(id));
        }
        Some(r.done())
    }

    /// 欄の字（Web の頁の字と比べる）。
    pub(super) fn bd_shown(&self, b: Bed) -> Option<Value> {
        let p = self.plot_ref(b);
        p.ins.as_ref()?;
        let (tree, say, inside) = match &p.check {
            Check::Got(pl) => {
                let inside = if b == Bed::Release { rl::inside(&self.rel.d, pl) } else { vec![] };
                (self.bd_tree(b, pl), b.verdict(pl).1.replace('\n', ""), inside)
            }
            Check::Say(t) => (vec![], t.clone(), vec![]),
            Check::None => (vec![], String::new(), vec![]),
        };
        let tree: Vec<_> = tree.iter().map(|r| json!([r.path, r.items.iter().map(|i| json!([i.0, i.2])).collect::<Vec<_>>()])).collect();
        let chips: Vec<_> = b.chips(&p.places, &p.parent).into_iter().map(|c| json!([c.1, c.0])).collect();
        let go = self.bd_ready(b).map(|pl| b.go(pl));
        Some(
            json!({"parent": p.parent, "name": p.name, "copy": p.copy, "tree": tree, "inside": inside, "say": say, "go": go, "chips": chips}),
        )
    }
}

/// 変えたあとのフォルダの形: 残す置き場は灰、写す・切り替える置き場は藍緑、使えないときは赤。inside は新しい置き場の中の版。
fn tree_box(roots: &[pf::Root], inside: &[(String, bool)]) -> Div {
    let d = div().flex().flex_wrap().gap_x(u(28.)).gap_y(u(6.)).px(u(12.)).py(u(8.)).rounded(u(8.)).bg(hex(pal::SURFACE_2));
    let twig = || div().flex().flex_col().ml(u(8.)).border_l_1().border_color(hex(TWIG));
    let arm = || div().flex_none().w(u(10.)).h(px(1.)).bg(hex(TWIG));
    d.font_family(mono_font()).text_size(u(fs::SM)).children(roots.iter().map(|r| {
        let top = if r.path.is_empty() { "（場所）" } else { &r.path };
        let kids = twig().children(r.items.iter().map(|(name, k, why)| {
            let (ink, bg, em_ink, em_bg) = match k {
                Kind::Old => (pal::MUTED, pal::SURFACE_2, pal::PLAIN_INK, pal::PLAIN_SOFT),
                Kind::No => (pal::DANGER, pal::DANGER_BG, pal::DANGER, pal::DANGER_BG),
                _ => (pal::H_INPUT, pal::INPUT_SOFT, pal::H_INPUT, pal::INPUT_SOFT),
            };
            let n = div().px(u(4.)).rounded(u(3.)).bg(hex(bg)).text_color(hex(ink));
            let n = n.when(*k != Kind::Old, |d| d.font_weight(FontWeight::BOLD)).child(name.clone());
            let em =
                div().flex_none().px(u(7.)).rounded(u(999.)).bg(hex(em_bg)).text_color(hex(em_ink)).font_family(crate::theme::ui_font());
            let em = em.text_size(u(fs::XS)).when(*k != Kind::Old, |d| d.font_weight(FontWeight::BOLD)).child(why.clone());
            let row = div().flex().items_center().gap(u(4.)).h(u(24.)).child(arm()).child("📁").child(n).child(em);
            let vers = (*k != Kind::Old && !inside.is_empty()).then(|| {
                let names =
                    inside.iter().map(|(v, on)| (format!("📁 {v}"), *on)).chain([("📄 配る版の覚え・配る入口（exe）".into(), false)]);
                twig().ml(u(28.)).children(names.map(|(t, on)| {
                    let em = on.then(|| {
                        let d = div().flex_none().px(u(7.)).rounded(u(999.)).bg(hex(pal::OK_BG)).text_color(hex(pal::OK));
                        d.font_family(crate::theme::ui_font()).text_size(u(fs::XS)).font_weight(FontWeight::BOLD).child("配る版")
                    });
                    div().flex().items_center().gap(u(4.)).h(u(22.)).child(arm()).child(t).children(em)
                }))
            });
            div().flex().flex_col().child(row).children(vers)
        }));
        div().flex().flex_col().min_w_0().child(div().line_height(u(22.)).child(format!("📁 {top}"))).child(kids)
    }))
}

/// 木の枝の色。
const TWIG: u32 = 0xc3d0db;

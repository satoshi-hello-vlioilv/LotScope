//! 一覧のカードの設計を直す（段 G3-5b。今の画面の card-form.js の attach と lotlist-card.js の直す所）: 方眼の上で動かす・大きさ・足す・外す、
//! 項目の中身と見栄え、カード全体の見栄え、タブ。1 手ごとに控えて、元に戻せる。描くのは view::cardedit。

use super::cardform::{date_like, long, Body, Design, Item, Kind, Style, Tab, Theme};
use super::edit::{sized, R};
use lotscope_core::formula::{check, text_of, Formula, Tables, V};
use serde::Serialize;
use serde_json::{json, Value};

/// 控えの数・タブの数・下の端・項目の高さ（終わりの 3 つは中身の card_forms と同じ）
const HISTORY: usize = 50;
pub const TABS: usize = 12;
const ROWS: usize = 200;
const HIGH: usize = 24;

/// 選べる見栄え（鍵・短い名前。鍵は中身の card_forms と同じ）
pub type Opts = &'static [(&'static str, &'static str)];
pub const FS: Opts = &[("s", "小"), ("m", "中"), ("l", "大"), ("xl", "特大")];
pub const ALIGN: Opts = &[("left", "左"), ("center", "中"), ("right", "右")];
pub const BORDER: Opts = &[("line", "細い線"), ("strong", "太い線"), ("none", "線なし")];
pub const DENSITY: Opts = &[("compact", "詰める"), ("normal", "標準"), ("roomy", "ゆったり")];
pub const COLORS: Opts = &[
    ("", "標準"),
    ("ink", "黒"),
    ("muted", "灰"),
    ("blue", "藍"),
    ("teal", "青緑"),
    ("green", "緑"),
    ("amber", "琥珀"),
    ("red", "赤"),
    ("purple", "紫"),
];
pub const BGS: Opts = &[
    ("", "標準"),
    ("white", "白"),
    ("pale", "淡い灰"),
    ("blue", "淡い藍"),
    ("teal", "淡い青緑"),
    ("green", "淡い緑"),
    ("amber", "淡い琥珀"),
    ("red", "淡い赤"),
    ("gray", "灰"),
];
pub const ACCENTS: Opts = &[("blue", "藍"), ("teal", "青緑"), ("green", "緑"), ("amber", "琥珀"), ("red", "赤"), ("purple", "紫")];
/// 名前と値の置き方（鍵・短い名前・どんな時に向くか）
pub const LAB: [(&str, &str, &str); 8] = [
    ("top", "上", "名前の下に値（既定）"),
    ("bottom", "下", "値の下に名前（数を大きく見せる）"),
    ("left", "左", "名前｜値（名前の幅をそろえる）"),
    ("spread", "両端", "名前を左・値を右の端（明細・帳票）"),
    ("legend", "枠の上", "名前を枠の線に乗せる"),
    ("tag", "札", "名前を色の札にして値の前"),
    ("inline", "続ける", "「名前：値」を 1 行に続ける"),
    ("none", "出さない", "値だけ"),
];

/// 引いている項目。
#[derive(Clone, Debug)]
pub struct Drag {
    pub id: String,
    /// 角（nw・ne・sw・se）。空なら動かす
    pub dir: &'static str,
    from: R,
    pub to: R,
    pub ok: bool,
}

impl Drag {
    pub fn moved(&self) -> bool {
        self.to != self.from
    }
}

/// 直している設計（下書き）。
#[derive(Clone, Debug)]
pub struct Draft {
    /// 元の設計（中身は保存した形）
    pub from: Design,
    pub body: Body,
    pub sel: String,
    hist: Vec<Body>,
    /// 続けて打っている欄（項目と欄が同じ間は 1 手に数える）
    typing: Option<String>,
    pub drag: Option<Drag>,
}

fn at(it: &Item) -> R {
    R { x: it.x as i64, y: it.y as i64, w: it.w.max(1) as i64, h: it.h.max(1) as i64 }
}

fn put(it: &mut Item, r: R) {
    (it.x, it.y, it.w, it.h) = (r.x.max(0) as usize, r.y.max(0) as usize, r.w.max(1) as usize, r.h.max(1) as usize);
}

/// r が置けるか（方眼の中で、同じタブのほかの項目と重ならない）。
fn fits(body: &Body, r: &R, skip: &str, tab: &str) -> bool {
    let inside = r.x >= 0 && r.y >= 0 && r.x + r.w <= body.cols as i64 && r.y + r.h <= ROWS as i64 && r.h <= HIGH as i64;
    inside && !body.in_tab(tab).iter().any(|it| it.id != skip && at(it).overlaps(r))
}

/// 空いた所（上から・左から、w × h が入る最初の所）。
fn free(body: &Body, w: usize, h: usize, tab: &str) -> R {
    let (w, h) = (w.min(body.cols) as i64, h as i64);
    let spots = (0..ROWS as i64).flat_map(|y| (0..=body.cols as i64 - w).map(move |x| R { x, y, w, h }));
    let under = body.in_tab(tab).iter().map(|it| it.y + it.h).max().unwrap_or(0) as i64;
    spots.into_iter().find(|r| fits(body, r, "", tab)).unwrap_or(R { x: 0, y: under, w, h })
}

/// 使っていない名（頭の字＋番号）。
fn fresh<'a>(head: &str, used: impl Iterator<Item = &'a str> + Clone) -> String {
    (1..).map(|n| format!("{head}{n}")).find(|id| !used.clone().any(|u| u == id)).unwrap_or_default()
}

impl Draft {
    pub fn new(from: Design) -> Self {
        Self { body: from.body.clone(), from, sel: String::new(), hist: Vec::new(), typing: None, drag: None }
    }

    pub fn dirty(&self) -> bool {
        self.body != self.from.body
    }

    /// 元の設計に上書きできるか（組み込み・書けない置き場には置けない）。
    pub fn owned(&self) -> bool {
        self.from.edit
    }

    pub fn can_undo(&self) -> bool {
        !self.hist.is_empty()
    }

    pub fn item(&self) -> Option<&Item> {
        self.body.items.iter().find(|it| it.id == self.sel)
    }

    fn keep(&mut self, before: Body) {
        if self.body != before {
            self.hist.push(before);
            let over = self.hist.len().saturating_sub(HISTORY);
            self.hist.drain(..over);
        }
    }

    /// 1 手: 替えて、前の形を控える（替わらなければ控えない）。
    pub fn change(&mut self, f: impl FnOnce(&mut Body)) {
        let before = self.body.clone();
        f(&mut self.body);
        self.typing = None;
        self.keep(before);
        if self.item().is_none() {
            self.sel.clear();
        }
    }

    /// 選んだ項目を替える。
    pub fn edit(&mut self, f: impl FnOnce(&mut Item)) {
        let id = self.sel.clone();
        self.change(|b| {
            if let Some(it) = b.items.iter_mut().find(|it| it.id == id) {
                f(it);
            }
        });
    }

    /// 打つ欄（同じ欄に続けて打つ間は、まとめて 1 手）。
    pub fn type_in(&mut self, field: &str, f: impl FnOnce(&mut Item)) {
        let (id, key) = (self.sel.clone(), format!("{}|{field}", self.sel));
        let before = self.body.clone();
        if let Some(it) = self.body.items.iter_mut().find(|it| it.id == id) {
            f(it);
        }
        if self.body == before {
            return;
        }
        if self.typing.as_ref() != Some(&key) {
            self.keep(before);
        }
        self.typing = Some(key);
    }

    pub fn undo(&mut self) {
        if let Some(b) = self.hist.pop() {
            self.body = b;
        }
        self.typing = None;
        if self.item().is_none() {
            self.sel.clear();
        }
    }

    /// 書けた: 書いた物を元にする（書いている間に替えた所は、そのまま残る）。
    pub fn saved(&mut self, from: Design) {
        self.from = from;
    }

    /// 変更を捨てて、保存した形に戻す（戻した後も「元に戻す」で取り戻せる）。
    pub fn reset(&mut self) {
        let from = self.from.body.clone();
        self.change(|b| *b = from);
    }

    /* ---------- 方眼 ---------- */

    pub fn grab(&mut self, id: &str, dir: &'static str) {
        self.sel = id.to_string();
        self.drag = self.item().map(|it| Drag { id: id.into(), dir, from: at(it), to: at(it), ok: true });
    }

    /// 掴んだ所から dx・dy 升の所へ。
    pub fn drag_to(&mut self, dx: i64, dy: i64, tab: &str) {
        let Some(d) = &self.drag else { return };
        let (cols, rows, r) = (self.body.cols as i64, ROWS as i64, d.from);
        let to = if d.dir.is_empty() {
            R { x: (r.x + dx).clamp(0, (cols - r.w).max(0)), y: (r.y + dy).clamp(0, rows - r.h), ..r }
        } else {
            sized(&r, d.dir, dx, dy, cols, rows)
        };
        let ok = fits(&self.body, &to, &d.id, tab);
        if let Some(d) = &mut self.drag {
            (d.to, d.ok) = (to, ok);
        }
    }

    /// 放す。置けなければ訳。
    pub fn drop(&mut self) -> Option<&'static str> {
        let d = self.drag.take()?;
        if !d.ok {
            return Some("ほかの項目と重なるので置けません");
        }
        if d.moved() {
            self.edit(|it| put(it, d.to));
        }
        None
    }

    /// 矢印: 動かす・corner があればその角（se・nw）を動かす。
    pub fn nudge(&mut self, (dx, dy): (i64, i64), corner: &'static str, tab: &str) -> Result<(), &'static str> {
        let Some(r) = self.item().map(at) else { return Ok(()) };
        let to = match corner {
            "" => R { x: r.x + dx, y: r.y + dy, ..r },
            "se" => R { w: (r.w + dx).max(1), h: (r.h + dy).max(1), ..r },
            _ => sized(&r, if dx != 0 { "w" } else { "n" }, dx, dy, self.body.cols as i64, ROWS as i64),
        };
        if !fits(&self.body, &to, &self.sel, tab) {
            return Err("そこへは動かせません（ほかの項目か、方眼の端です）");
        }
        self.edit(|it| put(it, to));
        Ok(())
    }

    /* ---------- 足す・外す ---------- */

    /// 空いた所に置いて、選ぶ。
    pub fn add(&mut self, new: New, dates: &[String], tab: &str) {
        let mut it = Item::default();
        let (mut w, mut h) = (4, 1);
        match new {
            New::Field(c) => {
                h = if long(&c) { 2 } else { 1 };
                it.col = c;
            }
            New::Combo(c) => (it.kind, it.label, it.expr) = (Kind::Combo, "組み合わせ".into(), format!("[{c}]")),
            New::Line(fold) => (it.kind, it.text, it.fold, w) = (Kind::Section, "見出し".into(), fold, self.body.cols),
            New::Dates => {
                (it.kind, it.label, it.cols, w, h) = (Kind::Dates, "日付".into(), dates.to_vec(), self.body.cols, 2);
            }
            New::Text => (it.kind, it.text) = (Kind::Text, "字".into()),
        }
        it.id = fresh("n", self.body.items.iter().map(|x| x.id.as_str()));
        put(&mut it, free(&self.body, w, h, tab));
        it.tab = self.body.tab_of(tab).to_string();
        let id = it.id.clone();
        self.change(|b| b.items.push(it));
        self.sel = id;
    }

    pub fn remove(&mut self) {
        let id = self.sel.clone();
        self.change(|b| b.items.retain(|it| it.id != id));
    }

    /// 置いていない列（いまの並びの順に）。
    pub fn unplaced(&self, cols: &[String]) -> Vec<String> {
        let on = |c: &&String| !self.body.items.iter().any(|it| it.kind == Kind::Field && it.col == **c);
        cols.iter().filter(on).cloned().collect()
    }

    /* ---------- タブ ---------- */

    /// タブを足す（初めては、いまの項目を 1 つ目のタブにして、空の 2 つ目を足す）→ 足したタブの名。
    pub fn add_tab(&mut self) -> Result<String, &'static str> {
        let n = self.body.tabs().len();
        if n >= TABS {
            return Err("タブは 12 までです");
        }
        let id = if n < 2 { "t2".to_string() } else { fresh("t", self.body.tabs.iter().map(|t| t.id.as_str())) };
        let new = Tab { id: id.clone(), name: format!("タブ {}", n.max(1) + 1) };
        self.change(|b| {
            if n < 2 {
                b.tabs = vec![Tab { id: "t1".into(), name: "基本".into() }];
                b.items.iter_mut().for_each(|it| it.tab = "t1".into());
            }
            b.tabs.push(new);
        });
        Ok(id)
    }

    /// タブを外す（中の項目は先頭のタブの空いた所へ）→ 移した数と、行き先のタブ。
    pub fn drop_tab(&mut self, id: &str) -> Option<(usize, String)> {
        let to = self.body.tabs().iter().find(|t| t.id != id)?.clone();
        let own: Vec<String> = self.body.in_tab(id).iter().map(|it| it.id.clone()).collect();
        self.change(|b| {
            b.items.iter_mut().filter(|it| it.tab.is_empty()).for_each(|it| it.tab = to.id.clone());
            // 並びは替えない（足したタブを外して元の形に戻ったら、変更なしになる）
            for k in (0..b.items.len()).filter(|k| own.contains(&b.items[*k].id)).collect::<Vec<_>>() {
                let r = free(b, b.items[k].w, b.items[k].h, &to.id);
                put(&mut b.items[k], r);
                b.items[k].tab = to.id.clone();
            }
            b.tabs.retain(|t| t.id != id);
            if b.tabs.len() < 2 {
                b.tabs.clear();
                b.items.iter_mut().for_each(|it| it.tab.clear());
            }
        });
        Some((own.len(), to.name))
    }

    pub fn rename_tab(&mut self, id: &str, name: &str) {
        let name: String = name.trim().chars().take(30).collect();
        if !name.is_empty() {
            self.change(|b| b.tabs.iter_mut().filter(|t| t.id == id).for_each(|t| t.name = name.clone()));
        }
    }

    /// 選んだ項目をほかのタブへ（移した先の空いた所へ）。
    pub fn to_tab(&mut self, tab: &str) {
        let Some(it) = self.item() else { return };
        let r = free(&self.body, it.w, it.h, tab);
        self.edit(|it| {
            put(it, r);
            it.tab = tab.to_string();
        });
    }

    /* ---------- 見栄え ---------- */

    pub fn style(&mut self, key: &str, v: &str) {
        self.edit(|it| set_style(&mut it.st, key, v));
    }

    /// カード全体の見栄え（色・詰め具合・角・段の高さ・方眼の列・名前と値の置き方）。
    pub fn look(&mut self, key: &str, v: &str) {
        let n: usize = v.parse().unwrap_or(0);
        self.change(|b| match key {
            "accent" => b.theme.accent = v.into(),
            "density" => b.theme.density = v.into(),
            "radius" => b.theme.radius = n as u32,
            "row" => b.row = n,
            "cols" => recut(b, n),
            _ => b.items.iter_mut().filter(|it| named(it.kind)).for_each(|it| it.st.lab = v.into()),
        });
    }

    /// 名前のある項目の置き方が 1 つにそろっていれば、その鍵（ばらばらなら空）。
    pub fn lab_all(&self) -> &str {
        let mut all = self.body.items.iter().filter(|it| named(it.kind)).map(|it| it.st.lab.as_str());
        let first = all.next().unwrap_or("");
        if all.all(|l| l == first) {
            first
        } else {
            ""
        }
    }

    pub fn theme(&self) -> &Theme {
        &self.body.theme
    }

    /// 保存できない訳（式・列の無い項目があると、中身が断る）。
    pub fn fault(&self) -> Option<String> {
        let bad = |it: &&Item| it.kind == Kind::Combo && it.expr.trim().is_empty();
        let it = self.body.items.iter().find(bad)?;
        Some(format!("組み合わせた項目「{}」の中身（式）がありません", if it.label.is_empty() { "組み合わせ" } else { &it.label }))
    }
}

/// 名前と値のある項目。
fn named(k: Kind) -> bool {
    matches!(k, Kind::Field | Kind::Combo)
}

fn set_style(st: &mut Style, key: &str, v: &str) {
    match key {
        "fs" => st.fs = v.into(),
        "bold" => st.bold = v == "true",
        "color" => st.color = v.into(),
        "bg" => st.bg = v.into(),
        "align" => st.align = v.into(),
        "lab" => st.lab = v.into(),
        _ => st.border = v.into(),
    }
}

/// 方眼の列の数を替える（置き場は比で直し、重なれば下へ）。
fn recut(b: &mut Body, n: usize) {
    let near = |v: usize| (v * n * 2 + b.cols) / (b.cols * 2).max(1);
    let list: Vec<(Item, usize, usize)> = b.items.iter().map(|it| (it.clone(), near(it.x).min(n - 1), near(it.w).max(1))).collect();
    b.cols = n;
    b.items.clear();
    for (mut it, x, w) in list {
        (it.x, it.w) = (x, w.min(n - x));
        let tab = b.tab_of(&it.tab).to_string();
        while it.y < ROWS && !fits(b, &at(&it), &it.id, &tab) {
            it.y += 1;
        }
        b.items.push(it);
    }
}

/// 足す物。
#[derive(Clone, Debug, PartialEq)]
pub enum New {
    Field(String),
    Combo(String),
    /// 見出しの線（畳めるか）
    Line(bool),
    Dates,
    Text,
}

/// カードの頭に掛かる面の左の端。頭の左の字（ロット番号）と右のボタンの間へ収める（どちらも隠さない）。
/// card は（左・幅）、item は項目の（左・右）。項目を覆う・間に入らないなら None。
pub fn between(card: (f32, f32), item: (f32, f32), wide: f32) -> Option<f32> {
    /// 頭の左の字と、右のボタンの幅
    const HEAD: (f32, f32) = (370., 204.);
    let (from, to) = (card.0 + HEAD.0, card.0 + card.1 - HEAD.1 - wide);
    if to < from {
        return None;
    }
    let open = |left: &f32| item.1 <= *left || left + wide <= item.0;
    // 横いっぱいの項目は、どこに置いても左右に掛かる（上か下へよける）
    let whole = item.1 - item.0 > card.1 * 0.6;
    [to, from].into_iter().find(open).or(whole.then_some(to))
}

/// 項目の面の上の端。左右が項目に掛かる幅なら、項目の上か下の空いた所へ（四隅のつまみを隠さない）。入る所が無ければ None。
/// item・side は（左・右）、at は項目の（上・下）、see は面を置ける（上・下）。
pub fn clear_of(item: (f32, f32), side: (f32, f32), at: (f32, f32), high: f32, see: (f32, f32)) -> Option<f32> {
    const APART: f32 = 10.;
    let (above, below) = (at.0 - APART - high, at.1 + APART);
    if item.1 <= side.0 || side.1 <= item.0 {
        None
    } else if above >= see.0 {
        Some(above)
    } else {
        (below + high <= see.1).then_some(below)
    }
}

/// 日付のまとまりに入れられる列（名前か、値の形が日付。もう入れてある列も）。
pub fn date_cols(cols: &[String], known: &[String], held: &[String]) -> Vec<String> {
    cols.iter().filter(|c| date_like(c) || known.contains(c) || held.contains(c)).cloned().collect()
}

/// 列を日付のまとまりに入れる・外す（並びは列の順。1 つは残す）。
pub fn turn_date(held: &mut Vec<String>, c: &str, cols: &[String]) {
    let on = !held.iter().any(|x| x == c);
    let next: Vec<String> = cols.iter().filter(|x| if *x == c { on } else { held.contains(x) }).cloned().collect();
    if !next.is_empty() {
        *held = next;
    }
}

/// 式の答え（1 行ぶん）。読めない式は、その訳。
pub fn calc(expr: &str, value: &dyn Fn(&str) -> Value) -> Result<String, String> {
    check(expr).map_err(|e| e.message())?;
    let f = Formula::compile(expr).map_err(|e| e.message())?;
    let look = |c: &str| match value(c) {
        Value::Null => V::Null,
        Value::Number(n) => n.as_f64().map_or(V::Null, V::Num),
        Value::String(s) => V::text(&s),
        v => V::text(&v.to_string()),
    };
    Ok(String::from_utf16_lossy(&text_of(&f.run(&look, &Tables::default()))))
}

/// 式の後ろに列を足す（前があれば「 + ' ' + 」でつなぐ）。
pub fn with_col(expr: &str, c: &str) -> String {
    let e = expr.trim();
    if e.is_empty() {
        format!("[{c}]")
    } else {
        format!("{e} + ' ' + [{c}]")
    }
}

/// 名前を付けて保存する宛て先（同じ置き場の同じ名前なら、そこへ上書き）→ (道, 方法, 送る中身)。
pub fn save_as(all: &[Design], name: &str, home: &str, std: bool, source: &str, body: &Body) -> (&'static str, String, Value) {
    match all.iter().find(|d| d.home == home && d.name == name && d.edit) {
        Some(d) => {
            let ask = json!({"body": body, "standard": std || d.standard, "base_rev": d.rev});
            ("PUT", format!("/api/card-forms/{}", d.id), ask)
        }
        None => {
            let ask = json!({"name": name, "source": source, "scope": home, "standard": std, "body": body});
            ("POST", "/api/card-forms".into(), ask)
        }
    }
}

/// 直している間の見せる値。
#[derive(Clone, Debug, Serialize)]
pub struct Vm {
    pub name: String,
    pub dirty: bool,
    pub undo: bool,
    /// 選んだ項目（種類と名前）
    pub sel: String,
    /// 項目の置き場（名前・x・y・w・h）
    pub at: Vec<(String, usize, usize, usize, usize)>,
    pub side: Option<Side>,
    /// 保存していない変更をどうするか聞いている
    pub ask: bool,
    pub err: String,
}

/// 項目の面の見せる値。
#[derive(Clone, Debug, Serialize)]
pub struct Side {
    pub head: String,
    pub label: String,
    /// 中身（列・式・日付の列・字）と、その下の一言（式の答え）
    pub what: String,
    pub note: String,
    /// 畳める・はじめは畳む
    pub fold: (bool, bool),
    pub st: Style,
}

/// 項目の種類の名。
pub fn kind_name(it: &Item) -> &'static str {
    match it.kind {
        Kind::Field => "列",
        Kind::Combo => "組み合わせた項目",
        Kind::Text => "字",
        Kind::Section if it.fold => "畳める見出し",
        Kind::Section => "見出しの線",
        Kind::Dates => "日付のまとまり",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(id: &str, x: usize, y: usize, w: usize, h: usize) -> Item {
        Item { id: id.into(), col: id.into(), x, y, w, h, ..Item::default() }
    }

    fn draft(items: Vec<Item>) -> Draft {
        Draft::new(Design { body: Body { items, ..Body::default() }, ..Design::default() })
    }

    fn spot(d: &Draft, id: &str) -> (usize, usize, usize, usize) {
        let it = d.body.items.iter().find(|it| it.id == id).unwrap();
        (it.x, it.y, it.w, it.h)
    }

    #[test]
    fn items_move_and_grow_without_running_into_others() {
        let mut d = draft(vec![one("a", 0, 0, 4, 1), one("b", 4, 0, 4, 1)]);
        d.grab("a", "");
        d.drag_to(2, 0, "");
        assert!(!d.drag.as_ref().unwrap().ok);
        assert!(d.drop().is_some());
        assert_eq!(spot(&d, "a"), (0, 0, 4, 1));
        d.grab("a", "");
        d.drag_to(100, 3, "");
        assert_eq!((d.drop(), spot(&d, "a")), (None, (8, 3, 4, 1)));
        d.grab("a", "nw");
        d.drag_to(-2, -1, "");
        d.drop();
        assert_eq!(spot(&d, "a"), (6, 2, 6, 2));
        assert!(d.nudge((1, 0), "", "").is_err());
        assert_eq!((d.nudge((-1, 0), "se", ""), spot(&d, "a")), (Ok(()), (6, 2, 5, 2)));
        d.undo();
        d.undo();
        d.undo();
        assert!(!d.dirty() && !d.can_undo());
    }

    #[test]
    fn new_items_go_to_the_first_free_place() {
        let mut d = draft(vec![one("a", 0, 0, 5, 1), one("b", 7, 0, 5, 1)]);
        d.add(New::Field("備考".into()), &[], "");
        assert_eq!((spot(&d, "n1"), d.sel.as_str()), ((0, 1, 4, 2), "n1"));
        d.add(New::Line(true), &[], "");
        assert_eq!(spot(&d, "n2"), (0, 3, 12, 1));
        assert_eq!(d.unplaced(&["a".into(), "備考".into(), "板厚".into()]), ["板厚"]);
        d.remove();
        assert_eq!((d.body.items.len(), d.sel.as_str()), (3, ""));
    }

    #[test]
    fn typing_on_in_one_field_is_one_step_back() {
        let mut d = draft(vec![one("a", 0, 0, 4, 1)]);
        d.sel = "a".into();
        ["板", "板厚", "板厚さ"].iter().for_each(|t| d.type_in("label", |it| it.label = t.to_string()));
        d.type_in("text", |it| it.text = "x".into());
        d.undo();
        assert_eq!(d.item().unwrap().label, "板厚さ");
        d.undo();
        assert_eq!(d.item().unwrap().label, "");
        d.style("fs", "m");
        assert!(!d.can_undo(), "替わらない手は控えない");
    }

    #[test]
    fn a_removed_tab_hands_its_items_over() {
        let mut d = draft(vec![one("a", 0, 0, 12, 1)]);
        assert_eq!(d.add_tab(), Ok("t2".into()));
        d.add(New::Text, &[], "t2");
        assert_eq!((spot(&d, "n1"), d.body.in_tab("t2").len()), ((0, 0, 4, 1), 1));
        d.rename_tab("t2", " 検査 ");
        assert_eq!(d.body.tabs[1].name, "検査");
        assert_eq!(d.drop_tab("t2"), Some((1, "基本".into())));
        assert_eq!((spot(&d, "n1"), d.body.tabs().len(), d.body.items[0].tab.as_str()), ((0, 1, 4, 1), 0, ""));
        // 移した項目が元の所に戻れば、並びも元のまま（変更なし）
        let mut d = draft(vec![one("a", 0, 0, 4, 1), one("b", 4, 0, 4, 1)]);
        d.add_tab().unwrap();
        d.change(|b| b.items[0].tab = "t2".into());
        d.drop_tab("t2");
        assert!(!d.dirty() && d.can_undo());
    }

    #[test]
    fn changing_the_grid_keeps_the_shape() {
        let mut d = draft(vec![one("a", 0, 0, 6, 1), one("b", 6, 0, 6, 1), one("c", 0, 1, 1, 1), one("d", 1, 1, 1, 1)]);
        d.look("cols", "24");
        assert_eq!((spot(&d, "a"), spot(&d, "b")), ((0, 0, 12, 1), (12, 0, 12, 1)));
        d.look("cols", "8");
        assert_eq!((spot(&d, "b"), spot(&d, "c"), spot(&d, "d")), ((4, 0, 4, 1), (0, 1, 1, 1), (1, 1, 1, 1)));
        assert_eq!(d.lab_all(), "top");
        d.sel = "a".into();
        d.style("lab", "left");
        assert_eq!(d.lab_all(), "");
        d.look("lab", "tag");
        assert_eq!(d.lab_all(), "tag");
    }

    #[test]
    fn combined_items_are_worked_out_by_the_core() {
        let row = json!({"合金": "A1100", "板厚": 1.5, "数": "2"});
        let see = |c: &str| row[c].clone();
        assert_eq!(calc("[合金] + ' / ' + [板厚]", &see), Ok("A1100 / 1.5".into()));
        assert_eq!(calc("[板厚] * [数]", &see), Ok("3".into()));
        assert_eq!(calc("[無い列]", &see), Ok(String::new()));
        assert!(calc("[合金", &see).is_err() && calc(" ", &see).is_err());
        assert_eq!(with_col(&with_col("", "合金"), "調質"), "[合金] + ' ' + [調質]");
    }

    #[test]
    fn a_same_name_in_the_same_home_is_overwritten() {
        let one = |id: &str, home: &str, edit| Design {
            id: id.into(),
            name: "検査".into(),
            home: home.into(),
            edit,
            rev: 3,
            ..Design::default()
        };
        let all = [one("1", "all", false), one("2", "me", true)];
        let to = |home| save_as(&all, "検査", home, false, "card:t", &Body::default());
        assert_eq!((to("me").0, to("me").1.as_str(), &to("me").2["base_rev"]), ("PUT", "/api/card-forms/2", &json!(3)));
        assert_eq!((to("all").0, &to("all").2["scope"]), ("POST", &json!("all")));
    }

    #[test]
    fn the_side_stays_clear_of_the_corners() {
        let put = |item, at, high| clear_of(item, (700., 1000.), at, high, (50., 700.));
        // 左右に掛からない項目は、いつもの所でよい
        assert_eq!(put((0., 700.), (400., 440.), 300.), None);
        // 横いっぱいの項目は、上が空いていれば上・無ければ下・どちらも無ければいつもの所
        assert_eq!(put((0., 1100.), (400., 440.), 300.), Some(90.));
        assert_eq!(put((0., 1100.), (100., 140.), 300.), Some(150.));
        assert_eq!(put((0., 1100.), (300., 440.), 300.), None);
    }

    #[test]
    fn the_side_fits_between_the_lot_and_the_buttons() {
        let put = |item| between((150., 1110.), item, 344.);
        // 左の項目は右寄り・右の項目は左寄り・横いっぱいは右寄り・真ん中の項目は覆うので None
        assert_eq!(put((160., 520.)), Some(712.));
        assert_eq!(put((880., 1240.)), Some(520.));
        assert_eq!(put((160., 1240.)), Some(712.));
        assert_eq!(put((525., 877.)), None);
        // 狭いカードには間が無い
        assert_eq!(between((850., 412.), (860., 980.), 344.), None);
    }

    #[test]
    fn a_date_group_never_becomes_empty() {
        let cols: Vec<String> = ["発生日", "検査日", "備考"].map(String::from).into();
        assert_eq!(date_cols(&cols, &[], &[]), ["発生日", "検査日"]);
        let mut held = vec!["検査日".to_string()];
        turn_date(&mut held, "発生日", &cols);
        assert_eq!(held, ["発生日", "検査日"]);
        turn_date(&mut held, "発生日", &cols);
        turn_date(&mut held, "検査日", &cols);
        assert_eq!(held, ["検査日"]);
    }
}

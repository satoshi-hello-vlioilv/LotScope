//! 「表示列」の窓（今の画面の lotlist-columns.js の openPanel〜bindPanelSave）の決まり。画面の作りを知らない純粋な関数だけを置く。
//!
//! 直した形は下書き（`State::draft`。表 1 つの見せ方まるごと）に入れ、一覧にはすぐ映す。「保存」で覚えに書き、閉じると捨てる
//! （違いがあれば、捨てる前に聞く）。窓を開いている間の見出しの操作（幅・並び・隠す）も同じ下書きに入る。
//! 列の作り方・変換表・値の整え方・読み替え・書き出しは、後の段（G3-4・G3-6・G3-7）で移す。覚えにあるその項は、読んだまま残す。

use super::colfmt;
use super::fmt::num;
use super::list::{self, Layout};
use super::listcols::hand_width;
use super::menu::{Item, Menu, Row};
use serde_json::{json, Map, Value};
use std::collections::HashSet;

/// 表示名の長さの上限。
const NAME: usize = 40;
/// 書式の打つ欄（日付の形・単位の前と後）の項と、空のときの例
pub const FORMAT_KEYS: [(&str, &str); 3] = [("pattern", "yyyy/MM/dd"), ("prefix", "前（例: ¥）"), ("suffix", "後（例: mm）")];
/// 値の整え方の段で、元の値と出る字を並べて見せる数
const TRIES: usize = 3;

/// 並びの動かし先。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub enum Spot {
    Top,
    Up,
    Down,
    Bottom,
    /// この列の前（true なら後ろ）
    By(String, bool),
}

/// 幅の決め方。
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Wide {
    Auto,
    Manual,
    Locked,
}

impl Wide {
    pub const ALL: [(Self, &str, &str); 3] = [
        (Self::Auto, "自動", "見出しと実データの先頭40行から幅を決め直します。"),
        (Self::Manual, "手で決める", "入れた幅にします。入り切らない文字は「…」で切り、元の値はマウスを乗せると出ます。"),
        (Self::Locked, "固定", "幅を動かしません。見出しの右端の取っ手も掴めなくなります。"),
    ];

    fn note(self) -> &'static str {
        Self::ALL.iter().find(|w| w.0 == self).map_or("", |w| w.2)
    }
}

/// 揃えの選び（覚えの字・言葉）。
pub const DATA_SIDES: [(&str, &str); 4] = [("", "自動"), ("left", "左"), ("center", "中央"), ("right", "右")];
pub const HEAD_SIDES: [(&str, &str); 4] = [("", "中央（既定）"), ("follow", "データに合わせる"), ("left", "左"), ("right", "右")];

fn side_name(k: &str) -> &'static str {
    match k {
        "left" => "左",
        "center" => "中央",
        "right" => "右",
        "follow" => "データに合わせる",
        _ => "",
    }
}

/// 欠けた項・空の揃えの違いを除いて比べる形。
fn plain(l: &Layout) -> Value {
    let mut v = l.with("order", l.value().get("order").filter(|o| o.is_array()).cloned().unwrap_or_else(|| json!([]))).value().clone();
    if let Some(a) = v["aligns"].as_object_mut() {
        a.retain(|_, x| {
            if let Some(x) = x.as_object_mut() {
                x.retain(|_, s| s.as_str().is_some_and(|s| !s.is_empty()));
            }
            x.as_object().is_some_and(|x| !x.is_empty())
        });
    }
    v
}

impl Layout {
    fn map(&self, k: &str) -> Map<String, Value> {
        self.value()[k].as_object().cloned().unwrap_or_default()
    }

    /// この画面で作った列か（元のデータに無い列）。
    pub fn made(&self, c: &str, cols: &[String]) -> bool {
        self.value()["formulas"].get(c).is_some() && !cols.iter().any(|x| x == c)
    }

    /// 列（まとめて）を to へ動かす。並びが変わらなければ None。
    pub fn placed(&self, cols: &[String], lot: &str, moving: &[&str], to: &Spot) -> Option<Self> {
        let old = self.ordered(cols, lot);
        let is = |c: &String| moving.contains(&c.as_str());
        let (go, mut rest): (Vec<String>, Vec<String>) = old.iter().cloned().partition(is);
        let first = old.iter().position(is)?;
        let last = old.iter().rposition(is)?;
        let at = match to {
            Spot::Top => 0,
            Spot::Bottom => rest.len(),
            Spot::Up => first.saturating_sub(1),
            Spot::Down => (last + 2).saturating_sub(go.len()),
            Spot::By(c, after) => rest.iter().position(|x| x == c)? + usize::from(*after),
        };
        let at = at.min(rest.len());
        rest.splice(at..at, go);
        (rest != old).then(|| self.with("order", json!(rest)))
    }

    /// 列（まとめて）を隠す・出す（ロット番号は隠れない）。
    pub fn veiled(&self, which: &[&str], lot: &str, hide: bool) -> Self {
        let mut h: Vec<&str> = self.list("hidden");
        h.retain(|c| hide || !which.contains(c));
        for c in which.iter().filter(|c| hide && **c != lot) {
            if !h.contains(c) {
                h.push(c);
            }
        }
        self.with("hidden", json!(h))
    }

    /// 表示名（空・元の名前と同じなら外す）。
    pub fn renamed(&self, c: &str, name: &str) -> Self {
        let name: String = name.trim().chars().take(NAME).collect();
        let mut m = self.map("names");
        if name.is_empty() || name == c {
            m.remove(c);
        } else {
            m.insert(c.into(), name.into());
        }
        self.with("names", Value::Object(m))
    }

    /// 揃え（part は data・head。"" は自動へ戻す）。
    pub fn aligned(&self, c: &str, part: &str, side: &str) -> Self {
        let mut m = self.map("aligns");
        let mut a = m.get(c).and_then(Value::as_object).cloned().unwrap_or_default();
        if side.is_empty() {
            a.remove(part);
        } else {
            a.insert(part.into(), side.into());
        }
        if a.is_empty() {
            m.remove(c);
        } else {
            m.insert(c.into(), Value::Object(a));
        }
        self.with("aligns", Value::Object(m))
    }

    /// 列の書式の項 k を v に（種類を「そのまま」にすると書式ごと外す）。
    pub fn formatted(&self, c: &str, k: &str, v: Value) -> Self {
        let mut m = self.map("formats");
        match colfmt::changed(self.format(c), k, v) {
            Some(f) => drop(m.insert(c.into(), f)),
            None => drop(m.remove(c)),
        }
        self.with("formats", Value::Object(m))
    }

    pub fn wide(&self, c: &str) -> Wide {
        match (self.locked(c), self.hand(c)) {
            (true, _) => Wide::Locked,
            (_, Some(_)) => Wide::Manual,
            _ => Wide::Auto,
        }
    }

    /// 幅の決め方を替える。now は、手で決めた幅がまだ無いときに入れる、いまの幅。
    pub fn widened(&self, c: &str, w: Wide, now: f32) -> Self {
        let l = match w {
            Wide::Auto => self.sized(c, None),
            _ => self.sized(c, Some(self.hand(c).unwrap_or(now))),
        };
        l.mark("locks", c, w == Wide::Locked)
    }

    /// 並んでいる列の、手で決めた幅を外す（固定した列は残す）。外した列の数と。
    pub fn fitted(&self, which: &[String]) -> (Self, usize) {
        let mut m = self.map("widths");
        let was = m.len();
        m.retain(|c, _| self.locked(c) || !which.contains(c));
        let n = was - m.len();
        (self.with("widths", Value::Object(m)), n)
    }

    /// 1 列の見せ方・整え方を戻す（作り方と並び・表示は残す）。
    pub fn plain_col(&self, c: &str) -> Self {
        let mut l = self.mark("locks", c, false);
        for k in ["names", "formats", "aligns", "widths", "rules"] {
            let mut m = l.map(k);
            m.remove(c);
            l = l.with(k, Value::Object(m));
        }
        l
    }

    /// 既定に戻す（作った列は残す）。
    pub fn cleared(&self) -> Self {
        let mut l = self.clone();
        for k in ["order", "hidden", "locks"] {
            l = l.with(k, json!([]));
        }
        for k in ["widths", "names", "formats", "aligns", "rules"] {
            l = l.with(k, json!({}));
        }
        l
    }

    /// 保存した設定を当てる。いまの表に無い列は飛ばし、その数も返す（作った列は式が元なので、いつも持ち込める）。
    pub fn applied(&self, body: &Value, cols: &[String]) -> (Self, usize) {
        let b = Self::from_value(body.clone()).with("builds", self.value()["builds"].clone());
        let mut have: HashSet<&str> = cols.iter().map(String::as_str).collect();
        have.extend(body["formulas"].as_object().into_iter().flat_map(Map::keys).map(String::as_str));
        let mut named = HashSet::new();
        let mut l = self.clone();
        for (k, v) in b.value().as_object().into_iter().flatten() {
            let kept = match v {
                Value::Array(a) => {
                    let known = |x: &&Value| x.as_str().is_some_and(|c| have.contains(c));
                    named.extend(a.iter().filter_map(Value::as_str));
                    Value::Array(a.iter().filter(known).cloned().collect())
                }
                Value::Object(m) => {
                    named.extend(m.keys().map(String::as_str));
                    Value::Object(m.iter().filter(|(c, _)| have.contains(c.as_str())).map(|(c, x)| (c.clone(), x.clone())).collect())
                }
                _ => continue,
            };
            l = l.with(k, kept);
        }
        (l, named.iter().filter(|c| !have.contains(**c)).count())
    }

    /// 見せ方の、既定から変えたことの言葉（無ければ None）。
    fn look(&self, c: &str) -> Option<String> {
        let a = |k: &str| side_name(self.value()["aligns"][c][k].as_str().unwrap_or(""));
        let mut out = Vec::new();
        let name = self.label(c);
        if name != c {
            out.push(format!("表示名「{name}」"));
        }
        let px = self.hand(c).map(|w| format!("{w:.0}px"));
        match (self.locked(c), px) {
            (true, w) => out.push(format!("幅 固定 {}", w.unwrap_or_else(|| "px".into()))),
            (_, Some(w)) => out.push(format!("幅 {w}")),
            _ => {}
        }
        if !a("data").is_empty() {
            out.push(format!("揃え {}", a("data")));
        }
        if !a("head").is_empty() {
            out.push(format!("見出し {}", a("head")));
        }
        (!out.is_empty()).then(|| out.join("・"))
    }

    /// 既定から変えたこと（一覧の琥珀の点の説明）。
    fn changes(&self, c: &str, made: bool) -> Vec<String> {
        let v = self.value();
        let mut out: Vec<String> = self.look(c).map(|t| format!("見せ方（{t}）")).into_iter().collect();
        if !made && v["formulas"][c].as_str().is_some_and(|f| !f.trim().is_empty()) {
            out.push("作り方（式で作り替え）".into());
        }
        let f = colfmt::summary(self.format(c));
        if !f.is_empty() {
            out.push(format!("値の整え方（{f}）"));
        }
        if let Some(r) = v["rules"][c].as_str().filter(|r| !r.is_empty()) {
            out.push(format!("読み替え（「{r}」）"));
        }
        out
    }
}

/// 状態の札。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Chip {
    #[default]
    All,
    Src,
    Calc,
    Shown,
    Hidden,
}

impl Chip {
    pub fn key(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Src => "src",
            Self::Calc => "calc",
            Self::Shown => "shown",
            Self::Hidden => "hidden",
        }
    }
}

/// 保存していない違いを聞いている、その先にすること。
#[derive(Clone, Debug, PartialEq)]
pub enum Then {
    Close,
    /// この表に替える
    Table(String),
}

/// 右の札の段。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Look,
    Fmt,
}

impl Step {
    pub fn key(self) -> &'static str {
        ["look", "fmt"][self as usize]
    }

    pub fn word(self) -> &'static str {
        ["見せ方", "値の整え方"][self as usize]
    }
}

/// 窓の状態。
#[derive(Clone, Debug)]
pub struct State {
    pub draft: Layout,
    pub q: String,
    pub chip: Chip,
    /// 選んでいる列（右クリック・動かすの相手）と、Shift の始まり
    pub sel: HashSet<String>,
    anchor: Option<String>,
    /// 右の札に出している列
    pub focus: Option<String>,
    /// 開いている段（1 つだけ）
    pub step: Option<Step>,
    /// 「保存した設定」の面・選んだ設定・消す前のもう一度
    pub more: bool,
    pub preset: String,
    pub armed: bool,
    pub note: String,
    pub ask: Option<Then>,
}

/// 並びの材料（元のデータの列・ロット番号の列・読んだ行・全部の件数）。
#[derive(Clone, Copy)]
pub struct Data<'a> {
    pub cols: &'a [String],
    pub lot: &'a str,
    pub rows: &'a [Value],
    pub count: usize,
}

impl State {
    pub fn open(l: Layout, d: Data, focus: Option<&str>) -> Self {
        let focus = focus.filter(|c| l.ordered(d.cols, d.lot).iter().any(|x| x == c)).map(str::to_string);
        Self {
            focus: focus.or_else(|| l.visible(d.cols, d.lot).into_iter().next()),
            draft: l,
            q: String::new(),
            chip: Chip::All,
            sel: HashSet::new(),
            anchor: None,
            step: Some(Step::Look),
            more: false,
            preset: String::new(),
            armed: false,
            note: String::new(),
            ask: None,
        }
    }

    /// 覚えと本当に違うか（同じ値を入れ直しただけなら違わない）。
    pub fn dirty(&self, saved: &Layout) -> bool {
        plain(&self.draft) != plain(saved)
    }

    /// 札と名前で絞った、左の一覧に並ぶ列。
    pub fn listed(&self, d: Data) -> Vec<String> {
        let (l, hidden) = (&self.draft, self.draft.list("hidden"));
        let q = self.q.trim().to_lowercase();
        let on = |c: &String| {
            let (hid, made) = (hidden.contains(&c.as_str()), l.made(c, d.cols));
            let state = match self.chip {
                Chip::All => true,
                Chip::Src => !made,
                Chip::Calc => made,
                Chip::Shown => !hid,
                Chip::Hidden => hid,
            };
            state && (q.is_empty() || c.to_lowercase().contains(&q) || l.label(c).to_lowercase().contains(&q))
        };
        let mut out = l.ordered(d.cols, d.lot);
        out.retain(on);
        out
    }

    /// 行を押した（Ctrl で足す・Shift で範囲。もう選んでいる行は、まとめて引けるように選びを崩さない）。
    pub fn press(&mut self, c: &str, ctrl: bool, shift: bool, d: Data) {
        let cols = self.listed(d);
        let at = |x: &str| cols.iter().position(|k| k == x);
        if let (true, Some(a), Some(b)) = (shift, self.anchor.as_deref().and_then(at), at(c)) {
            self.sel = cols[a.min(b)..=a.max(b)].iter().cloned().collect();
        } else if ctrl {
            if !self.sel.remove(c) {
                self.sel.insert(c.into());
            }
            self.anchor = Some(c.into());
        } else if !self.sel.contains(c) {
            self.only(c);
        }
        self.focus = Some(c.into());
        self.note.clear();
    }

    /// この列だけを選ぶ。
    pub fn only(&mut self, c: &str) {
        self.sel = HashSet::from([c.to_string()]);
        self.anchor = Some(c.into());
        self.focus = Some(c.into());
    }

    /// 操作の相手（見えている選んだ列。無ければ右に出している列）。
    pub fn targets(&self, d: Data) -> Vec<String> {
        let mut t = self.listed(d);
        t.retain(|c| self.sel.contains(c));
        if t.is_empty() {
            t.extend(self.focus.clone());
        }
        t
    }

    /// 並んでいる列を、まとめて出す・隠す。
    pub fn all(&mut self, d: Data) {
        let cols = self.listed(d);
        let which: Vec<&str> = cols.iter().map(String::as_str).collect();
        let (on, _) = self.all_box(&cols, d.lot);
        self.draft = self.draft.veiled(&which, d.lot, on);
        self.note.clear();
    }

    /// 「全部」の印（全部出ている・一部だけ出ている）。
    fn all_box(&self, cols: &[String], lot: &str) -> (bool, bool) {
        let hidden = self.draft.list("hidden");
        let n = cols.iter().filter(|c| *c == lot || !hidden.contains(&c.as_str())).count();
        (n > 0 && n == cols.len(), n > 0 && n < cols.len())
    }

    pub fn fit(&mut self, d: Data) {
        let (l, n) = self.draft.fitted(&self.listed(d));
        self.draft = l;
        self.note = format!("{n}列の幅を内容に合わせました（保存するまでは元に戻せます）");
    }

    /// 保存した設定を読み込む。
    pub fn load(&mut self, p: &Value, d: Data) {
        let name = p["name"].as_str().unwrap_or("");
        let (l, skipped) = self.draft.applied(&p["body"], d.cols);
        self.draft = l;
        self.preset = name.into();
        self.armed = false;
        let more = if skipped > 0 { format!("（{skipped}列ぶんは飛ばしました）") } else { String::new() };
        self.note = format!("「{name}」を読み込みました{more}");
    }
}

/// 保存した設定（この表のぶん）。
pub fn presets<'a>(all: &'a Value, table: &str) -> Vec<&'a Value> {
    let mine = |p: &&Value| p["table"].as_str() == Some(table) && p["name"].is_string();
    all.as_array().into_iter().flatten().filter(mine).collect()
}

/// name の設定を body に替えた物（body が None なら消した物）。
pub fn kept_presets(all: &Value, table: &str, name: &str, body: Option<&Layout>) -> Value {
    let other = |p: &&Value| p["table"].as_str() != Some(table) || p["name"].as_str() != Some(name);
    let mut out: Vec<Value> = all.as_array().into_iter().flatten().filter(other).cloned().collect();
    if let Some(l) = body {
        out.push(json!({"table": table, "name": name, "body": l.value()}));
    }
    Value::Array(out)
}

/// 登録する名前（前後の空白を除き、40 字まで）。
pub fn preset_name(t: &str) -> String {
    t.trim().chars().take(NAME).collect()
}

/// 左の一覧の 1 行。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Line {
    pub key: String,
    /// 付けた表示名（無ければ空）
    pub name: String,
    pub sel: bool,
    pub focus: bool,
    pub shown: bool,
    pub lot: bool,
    pub made: bool,
    pub changes: Vec<String>,
    /// 値のある最初の行の、一覧に出る字（無ければ None）と、書式で替わったときの元の値
    pub sample: Option<String>,
    pub was: Option<String>,
}

/// 右の札。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Detail {
    pub key: String,
    pub label: String,
    pub made: bool,
    pub lot: bool,
    pub have: String,
    pub kind: &'static str,
    /// 見せ方の段の見出しに出す今の値（変えていれば true）
    pub look: (String, bool),
    pub wide: Wide,
    pub wide_note: &'static str,
    pub width: String,
    pub data: String,
    pub head: String,
    /// 値の整え方の段の見出しに出す今の値と、段の中身
    pub fmt: (String, bool),
    pub format: Format,
    /// 新しい画面でまだ直せない設定が付いている
    pub later: Vec<String>,
}

/// 値の整え方の段の中身。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Format {
    pub kind: String,
    /// 小数の桁（"" はそのまま）
    pub decimals: String,
    pub thousands: bool,
    pub pattern: String,
    /// 選べる日付の形と、この列の値をその形にした字
    pub patterns: Vec<(&'static str, String)>,
    pub prefix: String,
    pub suffix: String,
    /// 元の値と、一覧に出る字（違う値を先頭から TRIES 件）
    pub tries: Vec<(String, String)>,
    /// 選んだ種類で読めない値の数の断り（空は、全部読める）
    pub unread: String,
}

/// 窓の見せる値。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Vm {
    pub title: String,
    pub chips: Vec<(Chip, String, bool)>,
    /// 名前で絞っているときの言葉
    pub q: Option<String>,
    pub all: (bool, bool),
    pub lines: Vec<Line>,
    pub count: String,
    pub note: String,
    pub detail: Option<Detail>,
    pub presets: Vec<String>,
    pub preset: String,
    pub ask: bool,
}

pub fn view(s: &State, saved: &Layout, table: &str, presets: Vec<String>, d: Data) -> Vm {
    let l = &s.draft;
    let (all, hidden) = (l.ordered(d.cols, d.lot), l.list("hidden"));
    let out = |c: &String| c == d.lot || !hidden.contains(&c.as_str());
    let shown = all.iter().filter(|c| out(c)).count();
    let made = all.iter().filter(|c| l.made(c, d.cols)).count();
    let cols = s.listed(d);
    let chips = [
        (Chip::All, "すべて", all.len()),
        (Chip::Src, "元データ", all.len() - made),
        (Chip::Calc, "計算・操作", made),
        (Chip::Shown, "表示中", shown),
        (Chip::Hidden, "非表示中", all.len() - shown),
    ];
    // 0 件の札は出さない（選んでいる札は、外せるように残す）
    let chips = chips.into_iter().filter(|(c, _, n)| *c == Chip::All || *n > 0 || *c == s.chip);
    let raw = |c: &str| d.rows.iter().map(|r| list::text(r, c)).find(|t| !t.trim().is_empty());
    let line = |c: &String| Line {
        name: Some(l.label(c)).filter(|n| n != c).unwrap_or("").to_string(),
        sel: s.sel.contains(c),
        focus: s.focus.as_ref() == Some(c),
        shown: out(c),
        lot: c == d.lot,
        made: l.made(c, d.cols),
        changes: l.changes(c, l.made(c, d.cols)),
        was: raw(c).filter(|t| colfmt::apply(l.format(c), t) != *t),
        sample: raw(c).map(|t| colfmt::apply(l.format(c), &t)),
        key: c.clone(),
    };
    let q = s.q.trim();
    let n = s.targets(d).len();
    let picked = if s.sel.len() > 1 && n > 1 {
        format!("／ {}列を選択中（そのままドラッグでまとめて移動）", n)
    } else {
        String::new()
    };
    let note = if s.note.is_empty() && s.dirty(saved) {
        "一覧に反映しています（保存すると次に開いたときも同じ形で出ます）".into()
    } else {
        s.note.clone()
    };
    Vm {
        title: format!("表示列の設定（品質データ：{table}）"),
        chips: chips.map(|(c, w, n)| (c, format!("{w} {n}"), s.chip == c)).collect(),
        q: (!q.is_empty()).then(|| format!("「{q}」で絞り込み中（{}列中{}列）", all.len(), cols.len())),
        all: s.all_box(&cols, d.lot),
        lines: cols.iter().map(line).collect(),
        count: format!("{shown} / {} 列{picked}", all.len()),
        note,
        detail: s.focus.as_ref().filter(|c| all.contains(c)).map(|c| detail(l, c, d)),
        presets,
        preset: s.preset.clone(),
        ask: s.ask.is_some(),
    }
}

fn detail(l: &Layout, c: &str, d: Data) -> Detail {
    let vals: Vec<String> = d.rows.iter().map(|r| list::text(r, c)).filter(|t| !t.trim().is_empty()).collect();
    let made = l.made(c, d.cols);
    let look = l.look(c);
    let wide = l.wide(c);
    let a = |k: &str| l.value()["aligns"][c][k].as_str().unwrap_or("").to_string();
    let part = if d.rows.len() < d.count { "読み込んだ行・" } else { "" };
    let n = |v: usize| num(v as f64);
    let mut later = l.changes(c, made);
    later.retain(|t| !t.starts_with("見せ方") && !t.starts_with("値の整え方"));
    Detail {
        label: l.label(c).to_string(),
        made,
        lot: c == d.lot,
        have: format!("{} / {}（{part}空欄 {}）", n(vals.len()), n(d.rows.len()), n(d.rows.len() - vals.len())),
        kind: kind(&vals),
        look: look.map_or_else(|| ("自動".into(), false), |t| (t, true)),
        wide,
        wide_note: wide.note(),
        width: l.hand(c).map(|w| format!("{w:.0}")).unwrap_or_default(),
        data: a("data"),
        head: a("head"),
        fmt: Some(colfmt::summary(l.format(c))).filter(|t| !t.is_empty()).map_or_else(|| ("そのまま".into(), false), |t| (t, true)),
        format: format_of(l.format(c), vals),
        later,
        key: c.to_string(),
    }
}

fn format_of(f: &Value, vals: Vec<String>) -> Format {
    let word = |k: &str| f[k].as_str().unwrap_or("").to_string();
    let kind = f["kind"].as_str().unwrap_or("");
    let bad = vals.iter().filter(|v| !colfmt::reads(kind, v)).count();
    let what = if kind == "number" { "数" } else { "日付" };
    let unread = match bad {
        0 => String::new(),
        n if n == vals.len() => format!("{what}に読める値が見つからないので、元の値のまま出します"),
        n => format!("読み込んだ {} 件のうち {} 件は{what}に読めないので、元の値のまま出します", num(vals.len() as f64), num(n as f64)),
    };
    let mut tries: Vec<(String, String)> = Vec::new();
    for v in vals {
        if tries.len() < TRIES && tries.iter().all(|t| t.0 != v) {
            let out = colfmt::apply(f, &v);
            tries.push((v, out));
        }
    }
    // 読める日付が無い列は、形の字だけを見せる
    let day = tries.iter().find_map(|t| colfmt::parse(&t.0));
    Format {
        kind: word("kind"),
        decimals: colfmt::decimals(f).map(|n| n.to_string()).unwrap_or_default(),
        thousands: f["thousands"] == true,
        pattern: Some(word("pattern")).filter(|p| !p.is_empty()).unwrap_or_else(|| colfmt::PATTERNS[0].into()),
        patterns: colfmt::PATTERNS.iter().map(|p| (*p, day.map(|t| colfmt::date_text(t, p)).unwrap_or_default())).collect(),
        prefix: word("prefix"),
        suffix: word("suffix"),
        tries,
        unread,
    }
}

/// 値の種類の見立て（8 割を超えて日付・数なら、そう言う）。
fn kind(vals: &[String]) -> &'static str {
    let most = |n: usize| n * 10 >= vals.len() * 8;
    let dates = vals.iter().filter(|v| dated(v)).count();
    let nums = vals.iter().filter(|v| !dated(v) && v.replace(',', "").trim().parse::<f64>().is_ok_and(f64::is_finite)).count();
    match () {
        _ if vals.is_empty() => "値がありません",
        _ if most(dates) => "日付らしい値が多い",
        _ if most(nums) => "数値らしい値が多い",
        _ => "文字が多い",
    }
}

/// 日付・時刻の形か（今の画面の parseDateTime と同じ形: 2026/1/2・26-01-02・20260102・12:34。後ろに時刻が付いてもよい）。
fn dated(v: &str) -> bool {
    let v = v.trim();
    let (day, time) = v.split_once([' ', 'T']).map_or((v, None), |(a, b)| (a, Some(b.trim_start())));
    let clock = |t: &str| {
        let p: Vec<&str> = t.split(':').collect();
        let two = |x: &&str| x.len() == 2 && x.bytes().all(|b| b.is_ascii_digit());
        (2..=3).contains(&p.len()) && matches!(p[0].len(), 1 | 2) && p[0].bytes().all(|b| b.is_ascii_digit()) && p[1..].iter().all(two)
    };
    if time.is_none() && clock(day) {
        return true;
    }
    let digits = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
    let (y, m, dd) = if digits(day) && day.len() == 8 {
        (&day[..4], &day[4..6], &day[6..])
    } else {
        let p: Vec<&str> = day.trim_end_matches('日').split(['/', '-', '.', '年', '月']).collect();
        let [y, m, dd] = p[..] else { return false };
        (y, m, dd)
    };
    let short = |t: &str| digits(t) && t.len() <= 2;
    let ok = matches!(y.len(), 2 | 4) && digits(y) && short(m) && short(dd);
    let (m, dd): (u32, u32) = (m.parse().unwrap_or(0), dd.parse().unwrap_or(0));
    ok && (1..=12).contains(&m) && (1..=31).contains(&dd) && time.is_none_or(clock)
}

/// 左の一覧の右クリックで直すこと。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub enum RowAct {
    Hide(Vec<String>, bool),
    Rename(String),
    Move(Vec<String>, Spot),
    Reset(String),
}

/// 右クリックの面（2 つ以上選んでいて、その中の行なら、まとめての操作）。
pub fn menu(s: &State, c: &str, x: f32, y: f32, d: Data) -> Menu<RowAct> {
    let (l, hidden) = (&s.draft, s.draft.list("hidden"));
    let is_hidden = |c: &str| c != d.lot && hidden.contains(&c);
    let item = |icon: &str, words: String, key: &str, off: bool, why: &str, act: RowAct| {
        Row::Item(Item::new(icon, words, act).key(key).off(off).why(why))
    };
    let group = |t: &str| Row::Group(t.to_string());
    let go = |cs: &[String], to: Spot| RowAct::Move(cs.to_vec(), to);
    let made = |rows, head| Menu { head, panel: String::new(), rows, x, y, more: false };
    if s.sel.contains(c) && s.sel.len() > 1 {
        let cs = s.targets(d);
        let hid = cs.iter().filter(|k| is_hidden(k)).count();
        let shown = cs.iter().filter(|k| *k != d.lot).count() - hid;
        let tail = |n: usize| if n > 0 { format!("（{n}）") } else { String::new() };
        let head = format!("{} 列を選んでいます", cs.len());
        let rows = vec![
            group("表示"),
            item("＋", format!("選んだ列をすべて出す{}", tail(hid)), "", hid == 0, "", RowAct::Hide(cs.clone(), false)),
            item("－", format!("選んだ列をすべて隠す{}", tail(shown)), "", shown == 0, "", RowAct::Hide(cs.clone(), true)),
            group("並び"),
            item("↥", "いちばん上へ".into(), "", false, "", go(&cs, Spot::Top)),
            item("↧", "いちばん下へ".into(), "", false, "", go(&cs, Spot::Bottom)),
        ];
        return made(rows, head);
    }
    let (made_col, lot, hid) = (l.made(c, d.cols), c == d.lot, is_hidden(c));
    let one = [c.to_string()];
    let ord = l.ordered(d.cols, d.lot);
    let i = ord.iter().position(|x| x == c).unwrap_or(0);
    let (top, end) = (i == 0, i + 1 >= ord.len());
    let changed = !l.changes(c, made_col).is_empty();
    let why = if lot { "ロット番号の列は押して検索するので、隠せません" } else { "" };
    let (icon, words) = if hid { ("＋", "一覧に出す") } else { ("－", "一覧から隠す") };
    let rows = vec![
        group("表示"),
        item(icon, words.into(), "", lot, why, RowAct::Hide(one.to_vec(), !hid)),
        item("✎", "表示名を変える".into(), "F2", false, "", RowAct::Rename(c.into())),
        group("並び"),
        item("↥", "いちばん上へ".into(), "", top, "", go(&one, Spot::Top)),
        item("↑", "1 つ上へ".into(), "Alt+↑", top, "", go(&one, Spot::Up)),
        item("↓", "1 つ下へ".into(), "Alt+↓", end, "", go(&one, Spot::Down)),
        item("↧", "いちばん下へ".into(), "", end, "", go(&one, Spot::Bottom)),
        group("整える"),
        item("↺", "見せ方・整え方を戻す".into(), "", !changed, "変えていません", RowAct::Reset(c.into())),
    ];
    made(rows, format!("{}{}", l.label(c), if made_col { "（作った列）" } else { "" }))
}

/// 面の項目を、キーで 1 つ動かした先（n は押せる項目の数。動かすキーでなければ None）。
pub fn step(n: usize, at: Option<usize>, key: &str) -> Option<usize> {
    let last = n.checked_sub(1)?;
    match (key, at) {
        ("home", _) | ("down", None) => Some(0),
        ("end", _) | ("up", None | Some(0)) => Some(last),
        ("down", Some(i)) => Some((i + 1) % n),
        ("up", Some(i)) => Some(i - 1),
        _ => None,
    }
}

/// 窓の置き場（左・上・幅・高さ）。
pub type Rect = (f32, f32, f32, f32);
/// 幅と高さの下限。
pub const LEAST: (f32, f32) = (820., 460.);

/// 出すときの置き場: 覚えた所（無ければ真ん中の上寄り）。見出しの帯（top より上）を覆わず、画面に収める。
pub fn place(kept: &Value, screen: (f32, f32), top: f32) -> Rect {
    let n = |k: &str| kept[k].as_f64().map(|v| v as f32);
    let r = match (n("x"), n("y"), n("w"), n("h")) {
        (Some(x), Some(y), Some(w), Some(h)) if w >= LEAST.0 && h >= LEAST.1 => Some((x, y, w, h)),
        _ => None,
    };
    let floor = top + 8.;
    let w = r.map_or(1240., |r| r.2).min(screen.0 - 24.);
    let room = screen.1 - floor - 12.;
    let h = r.map_or(780., |r| r.3).min(room).max(LEAST.1.min(room));
    let x = r.map_or((screen.0 - w) / 2., |r| r.0).min(screen.0 - w - 12.).max(12.);
    let y = r.map_or(40., |r| r.1).min(screen.1 - h - 12.).max(floor);
    (x, y, w, h)
}

/// 画面が小さくなったときの置き場（つかめる所と、大きさを画面の中に残す）。
pub fn inside((x, y, w, h): Rect, screen: (f32, f32), top: f32) -> Rect {
    let (w, h) = (w.min(screen.0), h.min(screen.1 - top));
    (x.min(screen.0 - w).max(0.), y.min(screen.1 - h), w, h)
}

/// 浮く窓を動かせる範囲: 画面の大きさ・上の端・いちばん小さい大きさ・吸い付く線（画面の端と、ほかの窓の辺）。
pub struct Frame {
    screen: (f32, f32),
    top: f32,
    least: (f32, f32),
    xs: Vec<f32>,
    ys: Vec<f32>,
}

impl Frame {
    pub fn new(screen: (f32, f32), top: f32, least: (f32, f32)) -> Self {
        Self { screen, top, least, xs: vec![0., screen.0], ys: vec![top, screen.1] }
    }

    /// ほかの窓の辺へも吸い付く。
    pub fn beside(mut self, others: impl Iterator<Item = Rect>) -> Self {
        for (x, y, w, h) in others {
            self.xs.extend([x, x + w]);
            self.ys.extend([y, y + h]);
        }
        self
    }
}

/// つかんだ所（窓の頭なら動かす・縁なら大きさ）で、指が (dx, dy) 動いた後の置き場。線へは 8 で吸い付く。
pub fn dragged(r: Rect, edge: &str, (dx, dy): (f32, f32), f: &Frame) -> Rect {
    let (mut x, mut y, mut w, mut h) = r;
    let (screen, top, least, xs, ys) = (f.screen, f.top, f.least, &f.xs, &f.ys);
    let far = |v: f32| move |e: &f32| (e - v).abs();
    let stick = |v: f32, ends: &[f32]| {
        let near = ends.iter().copied().filter(|e| far(v)(e) <= 8.);
        near.min_by(|a, b| far(v)(a).total_cmp(&far(v)(b))).unwrap_or(v)
    };
    if edge == "move" {
        let near = |at: f32, len: f32, ends: &[f32]| match stick(at, ends) {
            v if v != at => v,
            _ => stick(at + len, ends) - len,
        };
        x = near(x + dx, w, xs).clamp(0., screen.0 - 80.);
        y = near(y + dy, h, ys).clamp(top, (screen.1 - 40.).max(top));
        return (x, y, w, h);
    }
    let (right, foot) = (x + w, y + h);
    if edge.contains('e') {
        w = (stick(right + dx, xs) - x).max(least.0);
    }
    if edge.contains('s') {
        h = (stick(foot + dy, ys) - y).max(least.1);
    }
    if edge.contains('w') {
        x = stick(x + dx, xs).min(right - least.0).max(0.);
        w = right - x;
    }
    if edge.contains('n') {
        y = stick(y + dy, ys).min(foot - least.1).max(top);
        h = foot - y;
    }
    (x, y, w, h)
}

/// 縦の送り棒（溝の長さは見える高さ）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Roll {
    see: f32,
    more: f32,
    /// つまみの上の端と長さ
    pub at: f32,
    pub thumb: f32,
}

impl Roll {
    /// see は見える高さ、more は見えていない残り、by は送った量（送る物が無ければ None）。
    pub fn of(see: f32, more: f32, by: f32) -> Option<Self> {
        let thumb = (see * see / (see + more)).max(32.);
        (see > thumb && more > 0.5).then(|| Self { see, more, at: (by / more).clamp(0., 1.) * (see - thumb), thumb })
    }

    /// つまみの上の端を at に置いたときの、送る量。
    pub fn offset(self, at: f32) -> f32 {
        (at / (self.see - self.thumb)).clamp(0., 1.) * self.more
    }
}

/// 引いている行の置き場: 指の下の行（鍵・上の端・高さ）と、その下半分か。
pub fn drop_line<'a>(lines: impl Iterator<Item = (&'a str, f32, f32)>, y: f32) -> Option<(&'a str, bool)> {
    let mut last = None;
    for (k, top, h) in lines {
        if y < top + h {
            return Some((k, y > top + h / 2.));
        }
        last = Some((k, true));
    }
    last
}

/// 打った幅（数でなければ None。範囲に丸める）。
pub fn typed_width(t: &str) -> Option<f32> {
    t.trim().parse::<f32>().ok().filter(|w| w.is_finite() && *w > 0.).map(hand_width)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cols(t: &str) -> Vec<String> {
        t.split(' ').filter(|c| !c.is_empty()).map(str::to_string).collect()
    }
    fn lay(v: Value) -> Layout {
        Layout::from_value(v)
    }
    fn data<'a>(cols: &'a [String], rows: &'a [Value]) -> Data<'a> {
        Data { cols, lot: "lot", rows, count: rows.len() }
    }

    #[test]
    fn several_columns_move_together() {
        let (c, l) = (cols("lot a b c d e"), lay(json!({"hidden": ["c"]})));
        let go = |m: &[&str], to: Spot| l.placed(&c, "lot", m, &to).map(|l| l.ordered(&c, "lot").join(" "));
        let some = |t: &str| Some(t.to_string());
        assert_eq!(go(&["d", "b"], Spot::Top), some("b d lot a c e"));
        assert_eq!(go(&["b", "d"], Spot::Bottom), some("lot a c e b d"));
        // 1 つ上へ・下へは、離れて選んだ列も寄せて動かす（今の画面と同じ）
        assert_eq!(go(&["b", "d"], Spot::Up), some("lot b d a c e"));
        assert_eq!(go(&["b", "c"], Spot::Down), some("lot a d b c e"));
        assert_eq!(go(&["a"], Spot::By("d".into(), true)), some("lot b c d a e"));
        // 端・自分の隣・知らない列では動かない
        assert_eq!(go(&["lot"], Spot::Up), None);
        assert_eq!(go(&["e"], Spot::Down), None);
        assert_eq!(go(&["a"], Spot::By("b".into(), false)), None);
        assert_eq!(go(&["a"], Spot::By("a".into(), true)), None);
        assert_eq!(go(&["無い"], Spot::Top), None);
    }

    #[test]
    fn looks_are_kept_reset_and_compared() {
        let (c, l) = (cols("lot a b"), lay(json!({"formulas": {"z": "1"}, "rules": {"a": "色"}})));
        let long = "あ".repeat(50);
        assert_eq!(l.renamed("a", &long).label("a").chars().count(), 40);
        let named = l.renamed("a", " 板厚 ").widened("a", Wide::Manual, 88.4).aligned("a", "data", "right").aligned("a", "head", "follow");
        assert_eq!((named.label("a"), named.wide("a"), named.hand("a")), ("板厚", Wide::Manual, Some(88.)));
        assert_eq!(named.look("a").as_deref(), Some("表示名「板厚」・幅 88px・揃え 右・見出し データに合わせる"));
        assert_eq!(named.changes("a", false).last().map(String::as_str), Some("読み替え（「色」）"));
        let fixed = named.widened("a", Wide::Locked, 1.);
        assert_eq!((fixed.wide("a"), fixed.hand("a"), fixed.fitted(&c).1), (Wide::Locked, Some(88.), 0));
        assert_eq!(fixed.widened("a", Wide::Auto, 1.).wide("a"), Wide::Auto);
        assert_eq!((named.fitted(&c).1, named.fitted(&c).0.hand("a")), (1, None));
        // 同じ値を入れ直しただけなら、違わない
        let mut s = State::open(l.clone(), data(&c, &[]), None);
        assert!(!s.dirty(&l));
        s.draft = l.renamed("a", "x").renamed("a", "a").aligned("a", "head", "left").aligned("a", "head", "");
        assert!(!s.dirty(&l));
        s.draft = l.renamed("a", "x");
        assert!(s.dirty(&l));
        // 1 列を戻す・既定に戻す: 作った列は残る
        assert_eq!(fixed.plain_col("a").value()["rules"], json!({}));
        assert_eq!(fixed.plain_col("a").wide("a"), Wide::Auto);
        let all = fixed.veiled(&["b", "lot"], "lot", true);
        assert_eq!(all.value()["hidden"], json!(["b"]));
        assert_eq!((all.cleared().value()["hidden"].clone(), all.cleared().value()["formulas"].clone()), (json!([]), json!({"z": "1"})));
    }

    #[test]
    fn the_list_is_narrowed_and_selected() {
        let (c, rows) = (cols("lot a b c"), [json!({"a": " "}), json!({"a": "7", "b": "2026/10/2 8:05"})]);
        let d = data(&c, &rows);
        let l = lay(json!({"hidden": ["b"], "names": {"c": "ABC"}, "formulas": {"z": "1"}}));
        let mut s = State::open(l.clone(), d, Some("無い"));
        assert_eq!(s.focus.as_deref(), Some("lot"));
        let names = |s: &State| view(s, &l, "表", vec![], d).chips.into_iter().map(|c| c.1).collect::<Vec<_>>().join(" ");
        assert_eq!(names(&s), "すべて 5 元データ 4 計算・操作 1 表示中 4 非表示中 1");
        s.chip = Chip::Calc;
        assert_eq!(s.listed(d), cols("z"));
        (s.chip, s.q) = (Chip::All, " abC ".into());
        assert_eq!(s.listed(d), cols("c"));
        assert_eq!(view(&s, &l, "表", vec![], d).q.as_deref(), Some("「abC」で絞り込み中（5列中1列）"));
        s.q.clear();
        s.press("a", false, false, d);
        s.press("c", false, true, d);
        assert_eq!(s.targets(d), cols("a b c"));
        // 選んだ行を押しても選びは崩れない・Ctrl で外す
        s.press("b", false, false, d);
        s.press("b", true, false, d);
        assert_eq!(s.targets(d), cols("a c"));
        let vm = view(&s, &l, "表", vec![], d);
        assert_eq!(vm.count, "4 / 5 列／ 2列を選択中（そのままドラッグでまとめて移動）");
        assert_eq!((vm.lines[1].sample.as_deref(), vm.lines[3].sample.as_deref()), (Some("7"), None));
        assert_eq!((vm.lines[2].shown, vm.lines[4].made, vm.all), (false, true, (false, true)));
        let b = vm.detail.unwrap();
        assert_eq!((b.key.as_str(), b.have.as_str(), b.kind), ("b", "1 / 2（空欄 1）", "日付らしい値が多い"));
        // まとめて出す → もう一度で隠す（ロット番号は残る）
        s.all(d);
        assert_eq!(s.draft.hidden(&c, "lot"), cols(""));
        s.all(d);
        assert_eq!(s.draft.visible(&c, "lot"), cols("lot"));
        // 絞って見えない列は、まとめて動かす相手にしない
        s.q = "abc".into();
        assert_eq!(s.targets(d), cols("c"));
        assert_eq!(view(&s, &l, "表", vec![], d).count, "1 / 5 列");
    }

    #[test]
    fn the_format_step_shows_what_the_list_will_show() {
        let (c, rows) = (cols("lot a b"), [json!({"a": 7.5, "b": "2026/10/2"}), json!({"a": 7.5}), json!({"a": "x"}), json!({"a": 1234})]);
        let d = data(&c, &rows);
        let l = lay(json!({"rules": {"a": "判定"}}));
        let f = l.formatted("a", "kind", "number".into()).formatted("a", "decimals", "0".into()).formatted("a", "thousands", true.into());
        let mut s = State::open(f.clone(), d, Some("a"));
        let vm = view(&s, &l, "表", vec![], d);
        assert_eq!((vm.lines[1].was.as_deref(), vm.lines[1].sample.as_deref()), (Some("7.5"), Some("8")));
        assert_eq!(
            (vm.lines[2].was.as_deref(), vm.lines[2].sample.as_deref()),
            (None, Some("2026/10/2")),
            "替わらない値に元の値は添えない"
        );
        let t = vm.detail.unwrap();
        assert_eq!(t.fmt, ("数値・小数0桁・3桁区切り".into(), true));
        let pairs = |t: &Format| t.tries.iter().map(|(a, b)| format!("{a}>{b}")).collect::<Vec<_>>().join(" ");
        assert_eq!(pairs(&t.format), "7.5>8 x>x 1234>1,234", "違う値だけを並べ、読めない値は元のまま");
        assert_eq!(t.later, ["読み替え（「判定」）"], "ここで直せる物は「まだ変えられない」と言わない");
        assert_eq!(f.shown(&rows[3], "a"), "1,234", "一覧も同じ字");
        assert_eq!(t.format.unread, "読み込んだ 4 件のうち 1 件は数に読めないので、元の値のまま出します");
        let b = f.formatted("b", "kind", "number".into());
        let b = view(&State::open(b.clone(), d, Some("b")), &b, "表", vec![], d).detail.unwrap();
        assert!(b.format.unread.starts_with("数に読める値が見つからない"));
        // 日付の形は、この列の値で見せる
        s.focus = Some("b".into());
        let b = view(&s, &l, "表", vec![], d).detail.unwrap();
        assert_eq!((b.fmt.1, b.format.patterns[5].clone()), (false, ("M月d日", "10月2日".into())));
        // 「そのまま」へ戻すと、書式ごと外れて元の形と同じになる
        s.draft = f.formatted("a", "kind", "".into());
        assert!(!s.dirty(&l));
    }

    #[test]
    fn row_menu_items() {
        let c = cols("lot a b");
        let d = data(&c, &[]);
        let mut s = State::open(lay(json!({"hidden": ["b"]})), d, None);
        let words = |s: &State, k: &str| {
            let one = |r: Row<RowAct>| match r {
                Row::Item(i) => Some(format!("{}{}", i.label, if i.disabled { "×" } else { "" })),
                _ => None,
            };
            menu(s, k, 0., 0., d).rows.into_iter().filter_map(one).collect::<Vec<_>>().join(" ")
        };
        assert_eq!(words(&s, "lot"), "一覧から隠す× 表示名を変える いちばん上へ× 1 つ上へ× 1 つ下へ いちばん下へ 見せ方・整え方を戻す×");
        assert!(words(&s, "b").starts_with("一覧に出す 表示名を変える いちばん上へ 1 つ上へ 1 つ下へ×"));
        s.sel = cols("lot a b").into_iter().collect();
        let go = |at, k| step(3, at, k);
        assert_eq!((go(None, "down"), go(Some(2), "down"), go(Some(0), "up"), go(Some(1), "end")), (Some(0), Some(0), Some(2), Some(2)));
        assert_eq!((go(None, "x"), step(0, None, "down")), (None, None));
        // キーで選ぶ番号は、押せる項目だけを数える
        assert_eq!(menu(&s, "lot", 0., 0., d).acts().len(), 4);
        assert_eq!(words(&s, "a"), "選んだ列をすべて出す（1） 選んだ列をすべて隠す（1） いちばん上へ いちばん下へ");
    }

    #[test]
    fn presets_are_per_table_and_skip_unknown_columns() {
        let c = cols("lot a b");
        let l = lay(json!({"hidden": ["a", "無い"], "widths": {"b": 90, "別": 80}, "formulas": {"z": "[b]"}, "names": {"z": "計"}}));
        let all = kept_presets(&json!([{"table": "他", "name": "x", "body": {}}]), "表", "x", Some(&l));
        let mine = presets(&all, "表");
        assert_eq!((mine.len(), all.as_array().unwrap().len()), (1, 2));
        let mut s = State::open(lay(json!({"names": {"a": "消える"}})), data(&c, &[]), None);
        s.load(mine[0], data(&c, &[]));
        assert_eq!(s.note, "「x」を読み込みました（2列ぶんは飛ばしました）");
        let v = s.draft.value();
        assert_eq!((&v["hidden"], &v["widths"], &v["names"]), (&json!(["a"]), &json!({"b": 90}), &json!({"z": "計"})));
        // 同じ名前は上書き・消すのはこの表のぶんだけ
        assert_eq!(presets(&kept_presets(&all, "表", "x", Some(&l)), "表").len(), 1);
        assert_eq!(kept_presets(&all, "表", "x", None).as_array().unwrap().len(), 1);
        assert_eq!(preset_name("  出荷 "), "出荷");
    }

    #[test]
    fn values_are_told_apart() {
        let k = |t: &str| kind(&cols(t));
        assert_eq!((k(""), k("1 2,000 -3.5 x 5 6"), k("a 1 b")), ("値がありません", "数値らしい値が多い", "文字が多い"));
        for t in ["2026/1/2", "26-01-02", "20260102", "2026年1月2日", "8:05", "2026/10/2 8:05:30", "2026-10-02T08:05"] {
            assert!(dated(t), "{t}");
        }
        for t in ["2026/13/1", "20261301", "1.5", "8:5", "2026/1", "A-1-2", "2026/1/2 朝"] {
            assert!(!dated(t), "{t}");
        }
    }

    #[test]
    fn the_window_stays_on_the_screen() {
        let (big, small) = ((1728., 1152.), (1280., 720.));
        assert_eq!(place(&Value::Null, big, 54.), (244., 62., 1240., 780.));
        // 小さい画面・はみ出す覚えは、収まる所と大きさに
        assert_eq!(place(&Value::Null, small, 54.), (20., 62., 1240., 646.));
        assert_eq!(place(&json!({"x": 900, "y": 900, "w": 1000, "h": 700}), small, 54.), (268., 62., 1000., 646.));
        assert_eq!(inside((700., 500., 1000., 600.), small, 54.), (280., 120., 1000., 600.));
        assert_eq!(inside((0., 60., 1400., 900.), small, 54.), (0., 54., 1280., 666.));
        let r = (100., 100., 900., 500.);
        let f = Frame::new(big, 54., LEAST);
        assert_eq!(dragged(r, "move", (50., 20.), &f), (150., 120., 900., 500.));
        assert_eq!(dragged(r, "move", (-95., -900.), &f), (0., 54., 900., 500.));
        assert_eq!(dragged(r, "se", (40., 30.), &f), (100., 100., 940., 530.));
        // 左・上の縁は、反対の縁を動かさない（下限で止まる）
        assert_eq!(dragged(r, "nw", (500., 500.), &f), (180., 140., 820., 460.));
        // ほかの窓の辺には、近い方へ吸い付く
        let f = f.beside([(1003., 0., 300., 300.), (1009., 0., 50., 50.)].into_iter());
        assert_eq!(dragged(r, "e", (5., 0.), &f), (100., 100., 903., 500.));
    }

    #[test]
    fn the_scroll_bar_follows_and_moves_the_list() {
        assert_eq!((Roll::of(500., 0., 0.), Roll::of(0., 900., 0.)), (None, None));
        let r = Roll::of(500., 500., 250.).unwrap();
        assert_eq!((r.thumb, r.at, r.offset(r.at)), (250., 125., 250.));
        // 長い一覧でもつかめる長さ・端より先へは送らない
        let long = Roll::of(320., 99_680., 99_680.).unwrap();
        assert_eq!((long.thumb, long.at, long.offset(9999.), long.offset(-5.)), (32., 288., 99_680., 0.));
    }

    #[test]
    fn dragged_rows_and_typed_widths() {
        let l = [("a", 0., 34.), ("b", 34., 34.)];
        let at = |y: f32| drop_line(l.into_iter(), y);
        assert_eq!((at(-5.), at(20.), at(40.), at(500.)), (Some(("a", false)), Some(("a", true)), Some(("b", false)), Some(("b", true))));
        assert_eq!((typed_width("9999"), typed_width(" 5 "), typed_width("x"), typed_width("0")), (Some(900.), Some(20.), None, None));
    }
}

//! データ元を直す欄の決まり: 5 つの段（名前とタブ・接続・設備・ロット番号の列・結合）の見出しの要約・欄・送る中身。

use super::sources::{self as so, def_group, regroupable, text};
use super::srcjoin::{self as jn, Join};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

fn arr(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

/// 畳める段。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Sec {
    Name,
    Conn,
    Equip,
    Lot,
    Join,
}

impl Sec {
    pub fn title(self) -> &'static str {
        match self {
            Sec::Name => "名前とタブ",
            Sec::Conn => "接続",
            Sec::Equip => "設備",
            Sec::Lot => "ロット番号の列",
            Sec::Join => "結合",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Sec::Name => "name",
            Sec::Conn => "conn",
            Sec::Equip => "equip",
            Sec::Lot => "lot",
            Sec::Join => "join",
        }
    }
}

/// 要約の字の見せ方。
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub enum Look {
    Plain,
    Bold,
    /// 場所（等幅）
    Path,
    /// 決まっていない
    Bad,
    /// 知らせの札
    Warn,
    Miss,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Bit {
    pub look: Look,
    pub text: String,
    pub tip: String,
}

fn bit(look: Look, text: impl Into<String>, tip: impl Into<String>) -> Bit {
    Bit { look, text: text.into(), tip: tip.into() }
}

/// 段の見出し（中身が無い段は出さない）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Head {
    pub sec: Sec,
    pub sum: Vec<Bit>,
}

/// 場所を選ぶ窓の言葉。
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Pick {
    pub purpose: &'static str,
    pub title: &'static str,
    pub note: &'static str,
}

const PICK_FILE: Pick = Pick {
    purpose: "sqlite",
    title: "データ元のファイル（.sqlite3・.parquet）を選ぶ",
    note: "共有の .sqlite3・.parquet のファイルを選びます。",
};
const PICK_WORK: Pick = Pick {
    purpose: "worklog",
    title: "実績のフォルダを選ぶ",
    note: "設備ごとの .sqlite3 が並ぶフォルダを選びます（印: ファイル名の決まりに合う設備の数）。",
};

/// 直し方。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum Put {
    Line,
    /// 選ぶ（値・見せる字）
    Choose(Vec<(String, String)>),
    /// グループの札（値・見せる字。最後に「＋ 新しいグループ…」）
    Groups(Vec<(String, String)>),
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Field {
    pub id: String,
    pub label: String,
    pub put: Put,
    /// 空の欄に薄く出す字
    pub hint: String,
    pub tip: String,
    pub note: String,
    pub warn: String,
    /// 4 つに割った幅のいくつ分か
    pub span: u8,
    pub pick: Option<Pick>,
    /// 選べない（結合した表の元は、作った後は替えられない）
    pub fixed: bool,
}

impl Field {
    fn new(id: &str, label: impl Into<String>, put: Put, span: u8) -> Self {
        let none = String::new;
        Field {
            id: id.into(),
            label: label.into(),
            put,
            hint: none(),
            tip: none(),
            note: none(),
            warn: none(),
            span,
            pick: None,
            fixed: false,
        }
    }
}

/// 直している欄の全部。
#[derive(Clone, Debug)]
pub struct Form {
    /// 開いたときのデータ元（足すときは Null）
    pub src: Value,
    pub view: bool,
    vals: BTreeMap<String, String>,
    orig: BTreeMap<String, String>,
    pub joins: Vec<Join>,
    joins0: Value,
    pub sec: Sec,
    /// 新しいグループの名前を打っている
    pub naming: bool,
    conn: Vec<Value>,
}

/// 何をする欄か。
pub enum Open<'a> {
    Edit(&'a Value),
    /// 足す（入れるグループ）
    Add(&'a str),
    /// 結合した表を作る（元。空なら最初の 1 ファイルの元）
    View(&'a str),
}

impl Form {
    pub fn new(d: &Value, open: &Open) -> Self {
        let list = so::items(d);
        let (src, view) = match open {
            Open::Edit(x) => ((*x).clone(), x["kind"] == "view"),
            Open::Add(_) => (Value::Null, false),
            Open::View(_) => (Value::Null, true),
        };
        let new = src.is_null();
        // 結合した表は元の接続で読むので、作るときに決めるのはロット番号の列だけ
        let conn = arr(if new { &d["newConn"] } else { &src["conn"] }).iter().filter(|f| !(new && view) || f["id"] == "lot");
        let conn: Vec<Value> = conn.cloned().collect();
        let mut v = BTreeMap::new();
        let mut put = |k: &str, t: String| v.insert(k.to_string(), t);
        put("name", s(&src, "name").into());
        put("role", if new { "その他".into() } else { s(&src, "role").into() });
        put("listed", if new || src["listed"] == true { "1".into() } else { "0".into() });
        put(
            "group",
            match open {
                Open::Add(g) => g.to_string(),
                _ => s(&src, "groupSet").into(),
            },
        );
        let base = match open {
            Open::View(b) if files(list).any(|x| x["key"] == *b) => b.to_string(),
            Open::View(_) => files(list).next().map(|x| s(x, "key").to_string()).unwrap_or_default(),
            _ => s(&src, "base").into(),
        };
        put("base", base);
        put("equip", s(&src, "equipColumn").into());
        put("mode", Some(s(&src, "equipMode")).filter(|t| !t.is_empty()).unwrap_or("そのまま").into());
        for f in &conn {
            put(&format!("c.{}", s(f, "id")), text(&f["value"]));
        }
        let mut joins = jn::read(&src["joins"]);
        if new && view {
            joins.push(Join::default());
        }
        let joins0 = jn::value(&joins);
        let mut me =
            Form { src, view, orig: v.clone(), vals: v, joins, joins0, sec: if view { Sec::Name } else { Sec::Conn }, naming: false, conn };
        let secs = me.secs();
        if !secs.contains(&me.sec) {
            me.sec = secs[0];
        }
        me
    }

    pub fn is_new(&self) -> bool {
        self.src.is_null()
    }

    pub fn key(&self) -> &str {
        s(&self.src, "key")
    }

    pub fn val(&self, id: &str) -> &str {
        self.vals.get(id).map_or("", String::as_str)
    }

    pub fn set(&mut self, id: &str, v: impl Into<String>) {
        self.vals.insert(id.into(), v.into());
    }

    pub fn dirty(&self) -> bool {
        self.vals != self.orig || jn::value(&self.joins) != self.joins0
    }

    /// 決まったタブ（外せない）。
    fn fixed_tab(&self) -> bool {
        !self.is_new() && !so::can_hide(&self.src)
    }

    fn groupable(&self) -> bool {
        !self.view && (self.is_new() || regroupable(&self.src))
    }

    fn folder(&self) -> bool {
        self.src["kind"] == "folder"
    }

    fn c(&self, id: &str) -> Option<&Value> {
        self.conn.iter().find(|f| f["id"] == id)
    }

    /// 結合で「この元」にするデータ元のキー（結合した表は元）。
    pub fn left_key(&self) -> String {
        if self.view {
            self.val("base").into()
        } else {
            self.key().into()
        }
    }

    /// 欄の題。
    pub fn title(&self) -> &str {
        match (self.is_new(), self.view) {
            (true, true) => "結合した表を作る",
            (true, false) => "データ元を足す",
            _ => s(&self.src, "name"),
        }
    }

    pub fn secs(&self) -> Vec<Sec> {
        let has_equip = self.folder() || !(self.view || self.src["kind"] == "cm3");
        let on = |sec: &Sec| match sec {
            Sec::Name | Sec::Join => true,
            Sec::Conn => !self.view,
            Sec::Equip => has_equip,
            Sec::Lot => self.c("lot").is_some(),
        };
        [Sec::Name, Sec::Conn, Sec::Equip, Sec::Lot, Sec::Join].into_iter().filter(on).collect()
    }

    /// 段の見出しの要約（auto: 名前で見つけたロット番号の列。読む前は None。wl: 実績の設備）。
    pub fn heads(&self, d: &Value, wl: Option<&Value>, auto: Option<&str>) -> Vec<Head> {
        let sum = |sec| match sec {
            Sec::Name => self.name_sum(d),
            Sec::Conn => self.conn_sum(),
            Sec::Equip => self.equip_sum(wl),
            Sec::Lot => vec![bit(Look::Plain, self.lot_sum(auto), "")],
            Sec::Join => vec![bit(Look::Plain, self.join_sum(), "")],
        };
        self.secs().into_iter().map(|sec| Head { sec, sum: sum(sec) }).collect()
    }

    fn name_sum(&self, d: &Value) -> Vec<Bit> {
        let typed = self.val("name").trim();
        let name = match (self.is_new(), typed) {
            (true, "") => "（名前を入れる）",
            (true, t) => t,
            _ => s(&self.src, "name"),
        };
        let listed = self.is_new() || self.src["listed"] == true;
        let tab = if self.fixed_tab() {
            "いつも出す"
        } else if listed {
            "タブに出す"
        } else {
            "タブに出さない"
        };
        let mut out = vec![name.to_string(), tab.into()];
        let g = if self.is_new() { self.val("group") } else { s(&self.src, "group") };
        if !g.is_empty() {
            out.push(format!("グループ {g}"));
        }
        if self.view {
            out.push(format!("元 {}", so::by_key(so::items(d), self.val("base")).map_or("", |x| s(x, "name"))));
        }
        out.into_iter().map(|t| bit(Look::Plain, t, "")).collect()
    }

    fn warns(&self) -> impl Iterator<Item = Bit> + '_ {
        let warned = self.conn.iter().filter(|f| !s(f, "warn").is_empty());
        warned.map(|f| bit(Look::Warn, format!("{}が数でない", s(f, "label")), s(f, "warn")))
    }

    fn conn_sum(&self) -> Vec<Bit> {
        let eff = |id: &str| {
            let f = self.c(id)?;
            let v = if f["effective"].is_null() { &f["value"] } else { &f["effective"] };
            Some(text(v)).filter(|t| !t.is_empty())
        };
        let mut out = vec![match ["place", "folder", "url"].iter().find_map(|id| eff(id)) {
            Some(w) => bit(Look::Path, tail(&w), w),
            None => bit(Look::Bad, "場所が決まっていません", ""),
        }];
        let mut add = |t: Option<String>| out.extend(t.map(|t| bit(Look::Plain, t, "")));
        add(eff("pattern"));
        add(eff("table").map(|t| format!("表 {t}")));
        add(eff("equipments").map(|t| format!("設備 {t}")));
        add(eff("refresh").map(|t| format!("{t} 秒ごと")));
        if self.c("stale").is_some() {
            let n = eff("stale").filter(|t| t.parse::<f64>().is_ok_and(|v| v != 0.));
            add(Some(n.map_or("古さの警告なし".into(), |t| format!("{t} 時間で警告"))));
        }
        out.extend(self.warns());
        out
    }

    fn equip_sum(&self, wl: Option<&Value>) -> Vec<Bit> {
        if self.folder() {
            return super::srcwork::summary(&self.src, wl, self.warns().collect());
        }
        if self.is_new() {
            return vec![bit(Look::Plain, "設備の列で見分ける", "")];
        }
        match s(&self.src, "equipColumn") {
            "" => vec![bit(Look::Plain, "設備は見分けない", "")],
            c => vec![bit(Look::Plain, format!("設備の列 {c}（{}）", s(&self.src, "equipMode")), "")],
        }
    }

    fn lot_sum(&self, auto: Option<&str>) -> String {
        match (self.c("lot").map(|f| text(&f["value"])).unwrap_or_default().as_str(), auto) {
            ("-", _) => "なし（ロット番号の列は無い）".into(),
            ("", Some(a)) => auto_word(a),
            ("", None) => "自動（名前で探す）".into(),
            (v, _) => format!("この列: {v}"),
        }
    }

    fn join_sum(&self) -> String {
        match arr(&self.src["joins"]).len() {
            0 if self.is_new() && self.view => "相手を選ぶ".into(),
            0 => "なし".into(),
            n => Some(s(&self.src, "joinText").to_string()).filter(|t| !t.is_empty()).unwrap_or(format!("{n} つ")),
        }
    }

    /// 名前とタブの段の欄（fresh: まだ空のグループ）。
    fn name_fields(&self, d: &Value, fresh: &[String]) -> Vec<Field> {
        let list = so::items(d);
        let (builtin, has) = (self.src["builtin"] == true, !self.is_new());
        let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
        let mut name = Field::new("name", if builtin { "表示名（空なら元の名前）" } else { "表示名" }, Put::Line, 2);
        name.hint = match (self.view, builtin) {
            (true, _) => "例: 品質＋製造条件".into(),
            (_, true) => s(&self.src, "name").into(),
            _ => "例: 製造条件マスタ".into(),
        };
        let mut out = vec![name];
        if self.view {
            let word = |x: &Value| format!("{}{}", s(x, "name"), if x["listed"] == true { "" } else { "（出さない）" });
            let mut f =
                Field::new("base", "元（この表の行）", Put::Choose(files(list).map(|x| (s(x, "key").into(), word(x))).collect()), 2);
            f.fixed = has;
            if has {
                f.tip = "元を替えるときは、結合した表を作り直してください".into();
            }
            out.push(f);
        } else if !builtin {
            let roles = arr(&d["roles"]).iter().filter_map(Value::as_str).map(|r| pair(r, r)).collect();
            out.push(Field::new("role", "役割", Put::Choose(roles), 2));
        }
        if !self.fixed_tab() {
            let opts = vec![pair("1", "出す"), pair("0", "出さない（結合・ダッシュボードだけに使う）")];
            out.push(Field::new("listed", "見出しのタブ", Put::Choose(opts), 2));
        }
        if self.groupable() {
            let none = if def_group(&self.src).is_empty() { "" } else { "-" };
            let named = so::groups(list, fresh).into_iter().filter(|g| !g.is_empty()).map(|g| (g.clone(), g));
            let opts = std::iter::once((none.to_string(), "グループなし".to_string())).chain(named).collect();
            out.push(Field::new("group", "グループ", Put::Groups(opts), 4));
        }
        out
    }

    fn conn_field(f: &Value) -> Field {
        let (id, kind, label) = (s(f, "id"), s(f, "kind"), s(f, "label"));
        let num = kind == "int" || kind == "number";
        let wide = matches!(kind, "sqlite" | "folder" | "url" | "text") && id != "client_ip" && id != "table";
        let mut o = Field::new(&format!("c.{id}"), label, Put::Line, if wide { 4 } else { 1 });
        let range = if num && !f["min"].is_null() { format!("{}〜{}", text(&f["min"]), text(&f["max"])) } else { String::new() };
        let dflt = text(&f["default"]);
        o.hint = if dflt.is_empty() { range.clone() } else { format!("既定: {dflt}") };
        o.tip = s(f, "hint").into();
        o.note = match (id, range.is_empty()) {
            ("stale", _) => "最後の更新からこの時間を過ぎたら知らせる（0 は知らせない）".into(),
            (_, false) => format!("{range}{}・空なら既定", if kind == "int" && label.contains('秒') { " 秒" } else { "" }),
            _ => String::new(),
        };
        if !s(f, "warn").is_empty() {
            o.warn = format!("{} この欄に数を入れて保存すると直ります。", s(f, "warn"));
        }
        o.pick = match kind {
            "sqlite" => Some(PICK_FILE),
            "folder" => Some(PICK_WORK),
            _ => None,
        };
        o
    }

    /// 段の欄（結合・実績の設備は別の部品）。cols: この元の列（読む前は None）。
    pub fn fields(&self, sec: Sec, d: &Value, fresh: &[String], lot: Option<&Cols>) -> Vec<Field> {
        match sec {
            Sec::Name => self.name_fields(d, fresh),
            Sec::Conn => self.conn.iter().filter(|f| f["id"] != "lot").map(Self::conn_field).collect(),
            Sec::Equip if !self.folder() => {
                let modes = arr(&d["equipModes"]).iter().filter_map(Value::as_str).map(|m| (m.to_string(), m.to_string())).collect();
                let col = Field::new("equip", "設備の列（空なら見分けない）", Put::Line, 2);
                vec![col, Field::new("mode", "設備の取り出し方", Put::Choose(modes), 2)]
            }
            Sec::Lot => {
                let cur = self.val("c.lot");
                let auto = lot.map_or("自動".to_string(), |c| auto_word(&c.auto));
                let mut opts = vec![(String::new(), auto), ("-".into(), "なし（ロット番号の列は無い）".into())];
                if let Some(c) = lot {
                    opts.extend(c.list.iter().filter(|c| !c.starts_with('@')).map(|c| (c.clone(), c.clone())));
                }
                if !opts.iter().any(|(v, _)| v == cur) {
                    opts.push((cur.into(), if lot.is_some() { format!("{cur}（表に無い列）") } else { cur.into() }));
                }
                let mut f = Field::new("c.lot", "ロット番号の列", Put::Choose(opts), 2);
                f.note = lot_note(cur, lot);
                vec![f]
            }
            _ => Vec::new(),
        }
    }

    /// 段のいちばん下の説明。
    pub fn note(&self, sec: Sec) -> String {
        let name = s(&self.src, "name");
        match sec {
            Sec::Name if self.src["key"] == "lot" => format!(
                "{name}は消せません。グループ・並び・名前・タブを出す人は、ほかのデータ元と同じに変えられます（グループなしへ移すと、見出しに{name}のタブが戻ります）。"
            ),
            Sec::Name if self.fixed_tab() => format!(
                "見出しのタブ「{name}」はアプリの決まったタブなので、外せません（出す人はアクセス権限の「見出しのタブ」で決めます）。{}",
                if self.groupable() { "グループに入れると、そのグループのタブの中に札で並びます。" } else { "" }
            ),
            Sec::Conn if self.folder() => "フォルダ・ファイル名の決まりを保存すると、設備を探し直して「設備」の段に並べます。".into(),
            Sec::Lot => self.c("lot").map(|f| s(f, "hint").to_string()).unwrap_or_default(),
            Sec::Join if self.is_new() && !self.view => "ほかのデータ元との結合は、足した後でこの行を開くと組めます。".into(),
            _ => String::new(),
        }
    }

    /* ---------- 送る ---------- */

    fn changed(&self, id: &str) -> Option<String> {
        let v = self.val(id).trim();
        (v != self.orig.get(id).map_or("", String::as_str)).then(|| v.to_string())
    }

    /// グループの欄を触った。
    pub fn changed_group(&self) -> bool {
        self.changed("group").is_some()
    }

    /// 送れた設定を、置いた値にする（後の設定で止まっても、送り直さない）。
    pub fn settled(&mut self, sent: &Value, got: &Value) {
        let id = format!("c.{}", s(sent, "field"));
        self.orig.insert(id, s(sent, "value").into());
        let rev = [&got["row"]["rev"], &got["rev"]].into_iter().find(|r| r.is_i64()).cloned();
        if let (Some(f), Some(r)) = (self.conn.iter_mut().find(|f| f["id"] == sent["field"]), rev) {
            f["rev"] = r;
        }
    }

    /// 参照先に置く接続の設定のうち、直した物（欄・値・版）。
    pub fn settings(&self) -> Vec<Value> {
        let bound = self.conn.iter().filter(|f| f["bind"] == "settings" && !self.is_new());
        bound
            .filter_map(|f| Some(json!({"field": f["id"], "value": self.changed(&format!("c.{}", s(f, "id")))?, "base_rev": rev(f)})))
            .collect()
    }

    /// 直した設定に、場所・ファイル名の決まりがある（保存した後で設備を探し直す）。
    pub fn rescans(&self) -> bool {
        self.folder() && self.settings().iter().any(|c| c["field"] == "folder" || c["field"] == "pattern")
    }

    /// 既定に戻すために空にする設定（品質データの場所と表）。
    pub fn resets(&self) -> Vec<Value> {
        let mine = self.conn.iter().filter(|f| (f["id"] == "place" || f["id"] == "table") && !text(&f["value"]).is_empty());
        mine.map(|f| json!({"field": f["id"], "value": "", "base_rev": rev(f)})).collect()
    }

    /// データ元の行に置く中身。
    pub fn body(&self) -> Value {
        let mut b = json!({
            "表示名": self.val("name").trim(),
            "画面": if self.fixed_tab() || self.val("listed") == "1" { "有" } else { "無" },
            "結合": jn::value(&self.joins),
            "設備の列": self.val("equip").trim(),
            "設備の取り出し方": self.val("mode"),
            "base_rev": if self.is_new() { json!(0) } else { rev(&self.src) },
        });
        for f in self.conn.iter().filter(|f| f["bind"] != "settings") {
            if let Some(v) = self.changed(&format!("c.{}", s(f, "id"))) {
                b[s(f, "item")] = json!(v);
            }
        }
        if self.src["builtin"] != true {
            b["役割"] = json!(self.val("role"));
            b["元"] = json!(self.val("base"));
        }
        if !self.src["expand"].is_null() {
            b["展開"] = self.src["expand"].clone();
        }
        if self.groupable() {
            b["グループ"] = json!(so::tidy(self.val("group")));
        }
        b
    }

    /// 確かめる口と中身（結合した表は無い）。
    pub fn check(&self) -> Option<(String, Value)> {
        if self.view {
            return None;
        }
        let now = |id: &str| self.val(&format!("c.{id}")).trim().to_string();
        if self.is_new() || self.src["kind"] == "file" {
            let place = Some(now("place")).filter(|t| !t.is_empty());
            let place = place.unwrap_or_else(|| self.c("place").map(|f| text(&f["default"])).unwrap_or_default());
            let b = json!({"place": place, "table": now("table"), "equipColumn": self.val("equip").trim(), "role": self.val("role")});
            return Some(("/api/sources/check".into(), b));
        }
        let main = ["place", "folder", "url"].into_iter().find(|id| self.c(id).is_some())?;
        let mut b = json!({"field": main, "value": now(main)});
        if main == "folder" && !now("pattern").is_empty() {
            b["pattern"] = json!(now("pattern"));
        }
        Some((format!("/api/sources/{}/conn/check", self.key()), b))
    }

    /// 場所を選ぶ窓を開く所（欄の値。空なら、いま効いている場所）。
    pub fn pick_from(&self, id: &str) -> String {
        let v = self.val(id).trim();
        if !v.is_empty() {
            return v.into();
        }
        let f = self.c(id.trim_start_matches("c."));
        f.map(|f| text(if f["effective"].is_null() { &f["default"] } else { &f["effective"] })).unwrap_or_default()
    }

    pub fn can_reset(&self) -> bool {
        match self.key() {
            "lot" => self.src["placeChanged"] == true,
            "wip" => !self.src["id"].is_null(),
            _ => false,
        }
    }

    /// 保存した後の知らせ。
    pub fn done(&self) -> String {
        let name = Some(self.val("name").trim()).filter(|t| !t.is_empty()).unwrap_or(s(&self.src, "name"));
        if self.rescans() {
            return format!("✓ {name}を保存し、新しいフォルダで設備を探し直しました。");
        }
        if !self.is_new() {
            return format!("✓ {name}を保存しました。全員の PC で次に読むときから効きます。");
        }
        let g = self.val("group");
        let where_ = match (self.val("listed") == "1", g.is_empty()) {
            (false, _) => "見出しのタブには出しません。".to_string(),
            (_, false) => format!("見出しの「{g}」のタブに札が出ます。"),
            _ => "見出しにタブが出ます。".into(),
        };
        format!("✓ {}。{where_}", if self.view { "結合した表を作りました" } else { "データ元を足しました" })
    }

    /// 消す前の確かめ。
    pub fn drop_words(&self) -> String {
        let n = s(&self.src, "name");
        if self.view {
            format!("結合した表「{n}」を消します。元と相手のデータ元は消えません。")
        } else {
            format!("データ元「{n}」を消します。全員の PC で見出しのタブが無くなります。")
        }
    }
}

/// 読んだ列（ロット番号の列の選び肢・結合の鍵の候補）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cols {
    pub list: Vec<String>,
    /// 名前で見つけたロット番号の列
    pub auto: String,
}

impl Cols {
    pub fn read(d: &Value) -> Self {
        Cols { list: arr(&d["columns"]).iter().filter_map(Value::as_str).map(str::to_string).collect(), auto: s(d, "autoLot").into() }
    }
}

fn auto_word(a: &str) -> String {
    format!("自動（{}）", if a.is_empty() { "見つかる列は無い".to_string() } else { format!("見つけた列: {a}") })
}

fn lot_note(cur: &str, lot: Option<&Cols>) -> String {
    let Some(c) = lot else {
        return match cur {
            "-" => "ロット番号として扱う列はありません",
            "" => "名前で見つけた列を使います",
            _ => "この列をロット番号として扱います",
        }
        .into();
    };
    match (cur, c.auto.as_str()) {
        ("-", _) => "ロット番号として扱う列はありません（押して計算へ取り込む・虫眼鏡・ロットでまとめるを出さない）".into(),
        ("", "") => "名前で見つかる列が無いので、ロット番号として扱う列はありません".into(),
        ("", a) => format!("名前で見つけた「{a}」を使います"),
        (v, _) => format!("「{v}」をロット番号として扱います"),
    }
}

fn rev(x: &Value) -> Value {
    if x["rev"].is_null() {
        json!(0)
    } else {
        x["rev"].clone()
    }
}

/// 1 ファイルの元（結合した表の元に選べる）。
fn files(list: &[Value]) -> impl Iterator<Item = &Value> {
    list.iter().filter(|x| x["kind"] == "file")
}

/// 場所の後ろの 2 つ。
fn tail(p: &str) -> String {
    let parts: Vec<&str> = p.split(['\\', '/']).filter(|t| !t.is_empty()).collect();
    if parts.len() > 2 {
        let c = so::sep(p);
        format!("…{c}{}{c}{}", parts[parts.len() - 2], parts[parts.len() - 1])
    } else {
        p.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conn(id: &str, kind: &str, bind: &str, more: Value) -> Value {
        let mut f = json!({"id": id, "kind": kind, "bind": bind, "item": format!("項目{id}"), "label": id, "value": "", "default": "", "effective": "", "rev": 3});
        for (k, v) in more.as_object().unwrap() {
            f[k] = v.clone();
        }
        f
    }

    fn all() -> Value {
        let lot = conn("lot", "lotcol", "row", json!({"item": "ロット番号の列"}));
        json!({"roles": ["品質", "その他"], "equipModes": ["そのまま", "前方一致"],
        "newConn": [conn("place", "sqlite", "row", json!({"item": "場所"})), conn("refresh", "int", "row", json!({"item": "確かめる間隔", "default": 60, "min": 10, "max": 3600, "label": "確かめる間隔（秒）"})), lot],
        "items": [
            {"key": "work", "name": "実績", "kind": "folder", "builtin": true, "listed": true, "role": "実績", "rev": null, "conn": [
                conn("folder", "folder", "settings", json!({"effective": "//sv/共有/工程/実績"})), conn("pattern", "pattern", "settings", json!({"effective": "実績_*.sqlite3"})),
                conn("stale", "number", "settings", json!({"effective": 0})), lot]},
            {"key": "a", "name": "台帳", "kind": "file", "builtin": false, "listed": true, "role": "マスタ", "group": "マスタ", "groupSet": "", "rev": 5, "expand": [1], "conn": [lot]},
            {"key": "v", "name": "表", "kind": "view", "base": "a", "listed": false, "rev": 2, "joins": [{"with": "x", "how": "left", "on": [["p", "q"]], "cols": []}], "conn": [lot]},
        ]})
    }

    fn edit(d: &Value, k: &str) -> Form {
        Form::new(d, &Open::Edit(so::by_key(so::items(d), k).unwrap()))
    }

    /// 段は、その元に意味のある物だけを出す（結合した表に接続・設備は無い）。
    #[test]
    fn sections_follow_the_kind() {
        let d = all();
        assert_eq!(edit(&d, "work").secs(), [Sec::Name, Sec::Conn, Sec::Equip, Sec::Lot, Sec::Join]);
        let v = edit(&d, "v");
        assert_eq!((v.secs(), v.sec), (vec![Sec::Name, Sec::Lot, Sec::Join], Sec::Name));
        assert_eq!(Form::new(&d, &Open::View("")).secs(), [Sec::Name, Sec::Lot, Sec::Join]);
    }

    /// 直した設定だけを、参照先の版と一緒に送る。場所か決まりを変えたら探し直す。
    #[test]
    fn only_changed_settings_are_sent() {
        let d = all();
        let mut f = edit(&d, "work");
        assert!(f.settings().is_empty() && !f.dirty());
        f.set("c.stale", "24 ");
        assert!(!f.rescans());
        f.set("c.folder", "//sv/新");
        assert_eq!(
            f.settings(),
            [json!({"field": "folder", "value": "//sv/新", "base_rev": 3}), json!({"field": "stale", "value": "24", "base_rev": 3})]
        );
        assert!(f.rescans() && f.dirty() && f.done().contains("探し直しました"));
    }

    /// 行に置く中身: 決まった元に役割は書かない。JSON を分けた決まりは持ち越す。外せないタブは「有」のまま。
    #[test]
    fn a_body_keeps_what_the_form_does_not_show() {
        let d = all();
        let b = edit(&d, "work").body();
        assert!(b.get("役割").is_none() && b.get("グループ").is_none() && b["画面"] == "有" && b["base_rev"] == 0);
        let mut f = edit(&d, "a");
        f.set("c.lot", "-");
        f.set("group", "  新しい　組 ");
        let b = f.body();
        assert_eq!((&b["展開"], &b["ロット番号の列"], &b["役割"], &b["base_rev"]), (&json!([1]), &json!("-"), &json!("マスタ"), &json!(5)));
        assert_eq!(b["グループ"], "新しい 組");
    }

    /// 役割がマスタの元の「グループなし」は「-」（既定のグループを消した印）。
    #[test]
    fn leaving_the_default_group_is_a_dash() {
        let d = all();
        let f = edit(&d, "a").fields(Sec::Name, &d, &["空".into()], None);
        let Put::Groups(g) = &f.last().unwrap().put else { panic!() };
        assert_eq!(g[0], ("-".to_string(), "グループなし".to_string()));
        assert!(g.iter().any(|x| x.0 == "空"));
    }

    /// 場所は後ろの 2 つで言う。0 は「古さの警告なし」。
    #[test]
    fn a_summary_says_the_values() {
        let d = all();
        let h = edit(&d, "work").heads(&d, None, Some("ロット№"));
        let words = |i: usize| h[i].sum.iter().map(|b| b.text.as_str()).collect::<Vec<_>>();
        assert_eq!(words(1), ["…/工程/実績", "実績_*.sqlite3", "古さの警告なし"]);
        let mut d24 = d.clone();
        d24["items"][0]["conn"][2]["effective"] = json!(24.0);
        assert_eq!(edit(&d24, "work").conn_sum().pop().unwrap().text, "24 時間で警告");
        assert_eq!(words(3), ["自動（見つけた列: ロット№）"]);
        assert_eq!(words(0), ["実績", "いつも出す"]);
    }

    /// 足すときの確かめは、表・設備の列まで送る。フォルダは、打ち替えた決まりで探す。
    #[test]
    fn a_check_uses_the_typed_values() {
        let d = all();
        let mut f = Form::new(&d, &Open::Add("台帳"));
        f.set("c.place", " /x.sqlite3 ");
        let (p, b) = f.check().unwrap();
        assert_eq!((p.as_str(), &b["place"], &b["role"]), ("/api/sources/check", &json!("/x.sqlite3"), &json!("その他")));
        assert!(f.done().contains("見出しの「台帳」のタブに札が出ます"));
        let mut f = edit(&d, "work");
        f.set("c.pattern", "W_*.parquet");
        let (p, b) = f.check().unwrap();
        assert_eq!((p.as_str(), &b["pattern"]), ("/api/sources/work/conn/check", &json!("W_*.parquet")));
        assert!(edit(&d, "v").check().is_none());
    }
}

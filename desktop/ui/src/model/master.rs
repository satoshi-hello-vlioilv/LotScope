//! マスタ管理の見せる値（今の画面の master.js）。左のナビの並び・行で直すマスタ（設備・ロール・アクセス権限）の列と欄・
//! 値の札・置き場の帯・競合の見比べを決める。画面（view/master.rs）はここで決めた物を描くだけ。

use serde_json::{json, Map, Value};

/// 左のナビの 1 つ。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tab {
    Equipment,
    Rolls,
    Shifts,
    Groups,
    Conv,
    Sources,
    Place,
    Access,
    Presence,
    Release,
}

impl Tab {
    /// ナビに並べる順。
    pub const ALL: [Tab; 10] = [
        Tab::Equipment,
        Tab::Rolls,
        Tab::Shifts,
        Tab::Groups,
        Tab::Conv,
        Tab::Sources,
        Tab::Place,
        Tab::Access,
        Tab::Presence,
        Tab::Release,
    ];

    /// 印（今の画面の data-tab）・名前・区分・マスタのファイルの名前・管理のマスタ（書くのに管理の権限が要る）か。
    fn say(self) -> (&'static str, &'static str, &'static str, &'static str, bool) {
        match self {
            Tab::Equipment => ("equipment", "設備マスタ", "データ", "equipment_master", false),
            Tab::Rolls => ("rolls", "ロールマスタ", "データ", "roll_master", false),
            Tab::Shifts => ("shifts", "勤務体系", "データ", "shift_patterns", false),
            Tab::Groups => ("egroups", "設備グループ", "データ", "equipment_groups", false),
            Tab::Conv => ("conv", "変換表", "データ", "conversions", false),
            Tab::Sources => ("sources", "データ元", "データ", "data_sources", true),
            Tab::Place => ("place", "マスタの置き場", "管理", "master_place", false),
            Tab::Access => ("access", "アクセス権限", "管理", "access_permissions", true),
            Tab::Presence => ("presence", "利用状況", "管理", "presence", false),
            Tab::Release => ("release", "アプリの配布", "管理", "release", false),
        }
    }

    pub fn key(self) -> &'static str {
        self.say().0
    }

    pub fn name(self) -> &'static str {
        self.say().1
    }

    pub fn group(self) -> &'static str {
        self.say().2
    }

    pub fn file(self) -> &'static str {
        self.say().3
    }

    pub fn of(key: &str) -> Option<Tab> {
        Tab::ALL.into_iter().find(|t| t.key() == key)
    }

    /// 左で選び右で直す頁（勤務体系・設備グループ・変換表）か。
    pub fn pair(self) -> bool {
        matches!(self, Tab::Shifts | Tab::Groups | Tab::Conv)
    }

    /// 行の表でなく、専用の頁で直すマスタか。
    pub fn own(self) -> bool {
        self == Tab::Sources || self.pair()
    }

    /// この人に見せるか（利用状況は、見られる区分だけ）。
    pub fn seen(self, me: &Value) -> bool {
        self != Tab::Presence || me["canViewPresence"] == true
    }

    /// この PC・このログインで書けるか（決めるのは中身。ここは答えを読むだけ。まだ読めていなければ書ける扱い）。
    pub fn can_write(self, me: &Value) -> bool {
        me.is_null() || (me["revoked"] != true && me[if self.say().4 { "canEditAdminMaster" } else { "canEditFieldMaster" }] == true)
    }

    /// 行で直すマスタの決まり（ほかの頁は None）。
    pub fn def(self) -> Option<&'static Def> {
        match self {
            Tab::Equipment => Some(&EQUIPMENT),
            Tab::Rolls => Some(&ROLLS),
            Tab::Access => Some(&ACCESS),
            _ => None,
        }
    }
}

/// 書けない訳（「閲覧のみ」の札の説明）。
pub fn read_only_why(me: &Value) -> String {
    let t = |k: &str| me[k].as_str().filter(|s| !s.is_empty()).unwrap_or("-").to_string();
    let why = if me["revoked"] == true {
        "この PC は一時的に切断されています".to_string()
    } else {
        format!("権限「{}」・マスタ編集「{}」", t("role"), t("masterEdit"))
    };
    format!("{why}のため、このマスタは書き換えられません")
}

/// 値の見せ方。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Plain,
    Name,
    Rewind,
    Line,
    Meter,
    Aliases,
    Chip,
    /// 等幅の字（空のときの言葉）
    Ident(&'static str),
    Role,
    Medit,
    Enabled,
}

pub struct Col {
    pub key: &'static str,
    pub label: &'static str,
    pub kind: Kind,
    /// 最小の幅（字 14 の何文字分か）。0 は余りを受ける列
    pub em: f32,
    /// 数の列（右そろえ）の単位
    pub unit: &'static str,
}

/// 欄の入れ方。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Put {
    Text,
    Area,
    Pick(&'static [&'static str]),
    /// 選べる物を答え（/api/access/… の付き物）から読む（鍵・無いときの選び）
    PickOf(&'static str, &'static [&'static str]),
}

pub struct Field {
    pub key: &'static str,
    pub label: &'static str,
    pub put: Put,
    pub need: bool,
    /// 欄の中の薄い例
    pub eg: &'static str,
    pub hint: &'static str,
    /// 1 行を使う欄（説明のある欄も 1 行）
    pub full: bool,
}

/// 行で直すマスタの決まり。
pub struct Def {
    pub tab: Tab,
    pub api: &'static str,
    /// 行の名前の列
    pub id: &'static str,
    pub find: &'static str,
    pub keys: &'static [&'static str],
    pub cols: &'static [Col],
    pub fields: &'static [Field],
}

const fn col(key: &'static str, label: &'static str, kind: Kind, em: f32) -> Col {
    Col { key, label, kind, em, unit: "" }
}

const fn field(key: &'static str, label: &'static str, put: Put, eg: &'static str) -> Field {
    Field { key, label, put, need: false, eg, hint: "", full: false }
}

static EQUIPMENT: Def = Def {
    tab: Tab::Equipment,
    api: "/api/masters/equipment",
    id: "設備名",
    find: "設備名・同一工程の名前で検索",
    keys: &["設備名", "巻取方向", "ライン方向", "同一工程", "検査計"],
    cols: &[
        col("設備名", "設備名", Kind::Name, 9.),
        col("巻取方向", "巻取方向", Kind::Rewind, 8.),
        col("ライン方向", "ライン方向", Kind::Line, 8.5),
        col("検査計", "検査計", Kind::Meter, 6.),
        col("同一工程", "同一工程とみなす名前", Kind::Aliases, 0.),
    ],
    fields: &[
        Field { need: true, full: true, ..field("設備名", "設備名", Put::Text, "例: L-3") },
        field("巻取方向", "巻取方向", Put::Pick(&["", "上", "下", "-"]), ""),
        field("ライン方向", "ライン方向", Put::Pick(&["", "←", "→", "-"]), ""),
        Field {
            hint: "「有」の設備が発見設備の候補です。取り込んだロットの実績の設備のうち、検査計がある最後の設備を発見設備に自動で選びます（手ではどの設備でも選べます）。",
            ..field("検査計", "検査計", Put::Pick(&["", "有"]), "")
        },
        Field {
            hint: "カンマ区切り。* は「どんな文字でも・無くてもよい」（ANI* → ANI・ANI1・ANI12）、? は「どれか1文字」。取込ではこの設備名に読み替えます。番号に意味がある設備（L-1・L-2 など）は登録しないでください。",
            full: true,
            ..field("同一工程", "同一工程とみなす名前（LotDsp で別の名前・番号付きで出てくるとき）", Put::Text, "例: ANI*, ANF*　／　CAI*, CAF*, CAL*")
        },
    ],
};

static ROLLS: Def = Def {
    tab: Tab::Rolls,
    api: "/api/masters/rolls",
    id: "ロール名",
    find: "設備・ロール名・基準番号・材質で検索",
    keys: &["設備", "ロール名", "基準番号", "備考", "ロール使用条件", "材質"],
    cols: &[
        col("設備", "設備", Kind::Name, 9.5),
        col("ロール名", "ロール名", Kind::Plain, 0.),
        col("入出位置", "入出位置", Kind::Chip, 6.5),
        col("接触面", "接触面", Kind::Chip, 6.5),
        Col { unit: "mm", ..col("ロール径MAX", "径 MAX", Kind::Plain, 7.5) },
        Col { unit: "mm", ..col("ロール径MIN", "径 MIN", Kind::Plain, 7.5) },
        col("基準番号", "基準番号", Kind::Plain, 11.),
    ],
    fields: &[
        Field { need: true, ..field("設備", "設備", Put::Text, "例: TLV") },
        field("ロール名", "ロール名", Put::Text, "例: 入側ピンチロール"),
        field("入出位置", "入出位置", Put::Pick(&["ー", "入側", "出側"]), ""),
        field("接触面", "接触面", Put::Pick(&["", "上", "下", "上下"]), ""),
        field("ロール径MAX", "ロール径MAX (mm)", Put::Text, "数値、または ― "),
        field("ロール径MIN", "ロール径MIN (mm)", Put::Text, ""),
        field("ロール面長", "ロール面長 (mm)", Put::Text, ""),
        field("材質", "材質", Put::Text, ""),
        field("硬度", "硬度", Put::Text, ""),
        field("本数", "本数", Put::Text, ""),
        field("駆動方式", "駆動方式", Put::Text, ""),
        field("基準番号", "基準番号", Put::Text, ""),
        Field { full: true, ..field("ロール使用条件", "使用条件", Put::Text, "") },
        Field { full: true, ..field("備考", "備考", Put::Area, "") },
    ],
};

static ACCESS: Def = Def {
    tab: Tab::Access,
    api: "/api/masters/access",
    id: "ログインID",
    find: "ログインID・PC名・権限区分で検索",
    keys: &["ログインID", "PC名", "権限区分", "マスタ編集", "備考"],
    cols: &[
        col("ログインID", "ログインID", Kind::Ident("（だれでも）"), 9.),
        col("PC名", "PC名", Kind::Ident("（どの PC でも）"), 9.),
        col("権限区分", "権限区分", Kind::Role, 8.),
        col("マスタ編集", "マスタ編集", Kind::Medit, 8.),
        col("有効", "有効", Kind::Enabled, 5.),
        col("備考", "備考", Kind::Plain, 0.),
    ],
    fields: &[
        field("ログインID", "ログインID（空＝だれでも）", Put::Text, "例: taro-yamada"),
        field("PC名", "PC名（空＝どの PC でも）", Put::Text, "例: PC-012345"),
        Field {
            hint: "開発者 > メンテナンス者 > 一般ユーザー > 設備作業者。自分の区分は自分では変えられず、自分と同格以上の区分は与えられません。",
            ..field("権限区分", "権限区分", Put::PickOf("roles", &["一般ユーザー"]), "")
        },
        Field {
            hint: "非表示＝マスタ管理を出さない／閲覧のみ／部分的編集可＝設備・ロールだけ書ける／編集可＝参照先・アクセス権限も書ける。区分の上限を超えては与えられません（設備作業者は非表示まで）。",
            ..field("マスタ編集", "マスタ編集", Put::PickOf("masterEditLevels", &["編集可"]), "")
        },
        field("有効", "有効", Put::Pick(&["有", "無"]), ""),
        Field { full: true, ..field("備考", "備考", Put::Text, "") },
    ],
};

/// 札の色（意味ごとに 1 つ）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tone {
    /// 青（上巻き・部分的編集可）
    Info,
    /// 青緑（下巻き・メンテナンス者）
    Teal,
    /// 灰（向き・位置・一般ユーザー・閲覧のみ）
    Plain,
    /// 緑（有・有効・編集可）
    Ok,
    /// 紫（開発者）
    Dev,
    /// アンバー（設備作業者）
    Amber,
    /// 赤（無効・非表示）
    Off,
}

/// セルに描く物。
#[derive(Clone, Debug, PartialEq)]
pub enum Cell {
    Text(String),
    Bold(String),
    Ident(String),
    Chip(String, Tone),
    Codes(Vec<String>),
    /// 値が無い（薄い字）
    None(&'static str),
    /// まだ決めていない（目立たせる）
    Unset,
}

impl Cell {
    /// 字だけ（評価関数と、列の幅に使う）。
    pub fn words(&self) -> String {
        match self {
            Cell::Text(t) | Cell::Bold(t) | Cell::Ident(t) | Cell::Chip(t, _) => t.clone(),
            Cell::Codes(v) => v.join(" "),
            Cell::None(t) => t.to_string(),
            Cell::Unset => "未設定".into(),
        }
    }
}

/// 行の値の字（数で入っていても字にする）。
pub fn text(row: &Value, key: &str) -> String {
    match &row[key] {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        v => v.to_string(),
    }
}

/// 権限区分の札。
pub fn role(t: &str) -> Cell {
    let (t, tone) = match t {
        "開発者" => (t, Tone::Dev),
        "メンテナンス者" => (t, Tone::Teal),
        "設備作業者" => (t, Tone::Amber),
        "" => ("一般ユーザー", Tone::Plain),
        _ => (t, Tone::Plain),
    };
    Cell::Chip(t.to_string(), tone)
}

pub fn cell(c: &Col, row: &Value) -> Cell {
    let v = text(row, c.key).trim().to_string();
    let chip = |t: &str, tone| Cell::Chip(t.to_string(), tone);
    match (c.kind, v.as_str()) {
        (Kind::Name, _) => Cell::Bold(v),
        (Kind::Rewind, "上") => chip("上巻き", Tone::Info),
        (Kind::Rewind, "下") => chip("下巻き", Tone::Teal),
        (Kind::Line, "←") => chip("← 左へ", Tone::Plain),
        (Kind::Line, "→") => chip("右へ →", Tone::Plain),
        (Kind::Rewind | Kind::Line, "-") => Cell::None("なし"),
        (Kind::Rewind | Kind::Line, _) => Cell::Unset,
        (Kind::Meter, "有") => chip("◉ 有", Tone::Ok),
        (Kind::Meter, _) => Cell::None("—"),
        (Kind::Aliases, "") => Cell::None("—"),
        (Kind::Aliases, t) => {
            Cell::Codes(t.split([',', '、', '，']).map(str::trim).filter(|x| !x.is_empty()).map(str::to_string).collect())
        }
        (Kind::Chip, "" | "ー" | "-") => Cell::None("—"),
        (Kind::Chip, t) => chip(t, Tone::Plain),
        (Kind::Ident(any), "") => Cell::None(any),
        (Kind::Ident(_), _) => Cell::Ident(v),
        (Kind::Role, t) => role(t),
        (Kind::Medit, "非表示") => chip("非表示", Tone::Off),
        (Kind::Medit, "閲覧のみ") => chip("閲覧のみ", Tone::Plain),
        (Kind::Medit, "部分的編集可") => chip("部分的編集可", Tone::Info),
        (Kind::Medit, t) => chip(if t.is_empty() { "編集可" } else { t }, Tone::Ok),
        (Kind::Enabled, "無") => chip("無効", Tone::Off),
        (Kind::Enabled, _) => chip("有効", Tone::Ok),
        (Kind::Plain, "") => Cell::None("—"),
        (Kind::Plain, _) => Cell::Text(v),
    }
}

/// 検索の字に当たる行（元の並びの番号）。大文字・小文字は分けない。
pub fn found(def: &Def, rows: &[Value], q: &str) -> Vec<usize> {
    let q = q.trim().to_lowercase();
    let hit = |r: &Value| q.is_empty() || def.keys.iter().any(|k| text(r, k).to_lowercase().contains(&q));
    rows.iter().enumerate().filter(|(_, r)| hit(r)).map(|(i, _)| i).collect()
}

/// 件数の字（絞っているときは「当たった数 / 全部」）。
pub fn count(hit: usize, all: usize) -> String {
    if hit == all {
        format!("{all} 件")
    } else {
        format!("{hit} / {all} 件")
    }
}

/// 余りを受ける列が、字を切らずに見せるのに要る幅。
pub fn grow(def: &Def, rows: &[Value], wide: impl Fn(&str, f32, bool) -> f32) -> f32 {
    let Some(c) = def.cols.iter().find(|c| c.em == 0.) else { return 0. };
    let of = |r: &Value| match cell(c, r) {
        Cell::Codes(v) => v.iter().map(|t| wide(t, 12.5, false) + 18.).sum(),
        t => wide(&t.words(), 14., false),
    };
    rows.iter().map(of).fold(wide(c.label, 12.5, true), f32::max).ceil() + 18.
}

/// 列の幅: 見出しと、絞り込む前の全部の値のうちいちばん長い物。余りを受ける列は 0。
/// wide は字の幅を測る係（字・大きさ・太いか）。me は自分の行に「あなた」の印が付くか。tight は狭い窓の形（最小の幅を外し、余白を詰める）。
pub fn widths(def: &Def, rows: &[Value], me: bool, tight: bool, wide: impl Fn(&str, f32, bool) -> f32) -> Vec<f32> {
    let pad = if tight { 18. } else { 30. };
    let one = |(i, c): (usize, &Col)| {
        if c.em == 0. {
            return 0.;
        }
        let unit = if c.unit.is_empty() { String::new() } else { format!(" {}", c.unit) };
        // 単位との間（6px）と、字の幅の丸めの分
        let head = wide(&format!("{}{unit}", c.label), 12.5, true) + if unit.is_empty() { 0. } else { 8. };
        let body = rows.iter().fold(0f32, |m, r| {
            let cell = cell(c, r);
            let w = match &cell {
                Cell::Chip(t, _) => wide(t, 12.5, true) + 18.,
                Cell::Unset => wide("未設定", 12., true) + 12.,
                Cell::Bold(t) => wide(t, 14., true),
                t => wide(&t.words(), 14., false),
            };
            m.max(w)
        });
        let mark = if i == 0 && me { 52. } else { 0. };
        let least = if tight { 0. } else { c.em * 14. - 28. };
        (head.max(body + mark).max(least) + pad).ceil()
    };
    def.cols.iter().enumerate().map(one).collect()
}

/// 欄の値の並び（欄の順）。
pub type Vals = Vec<String>;

/// 行（無ければ追加の空の欄）から、欄の最初の値。選ぶ欄は、無い値のときは最初の選び。
pub fn start(def: &Def, row: Option<&Value>, extra: &Value) -> Vals {
    let one = |f: &Field| {
        let v = row.map(|r| text(r, f.key)).unwrap_or_default();
        let opts = options(f, extra);
        if opts.is_empty() || opts.contains(&v) {
            v
        } else {
            opts[0].clone()
        }
    };
    def.fields.iter().map(one).collect()
}

/// 選ぶ欄の選び（打つ欄は空）。
pub fn options(f: &Field, extra: &Value) -> Vec<String> {
    let own = |v: &[&str]| v.iter().map(|s| s.to_string()).collect();
    match f.put {
        Put::Text | Put::Area => Vec::new(),
        Put::Pick(v) => own(v),
        Put::PickOf(k, v) => {
            extra[k].as_array().map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_else(|| own(v))
        }
    }
}

/// 送る本文（直すときは、開いたときの版を添える）。
pub fn body(def: &Def, vals: &Vals, rev: Option<&Value>) -> Value {
    let mut m: Map<String, Value> = def.fields.iter().zip(vals).map(|(f, v)| (f.key.to_string(), json!(v))).collect();
    if let Some(r) = rev {
        m.insert("base_rev".into(), r.clone());
    }
    Value::Object(m)
}

/// 空のままの必須の欄の言葉。
pub fn missing(def: &Def, vals: &Vals) -> Option<String> {
    def.fields.iter().zip(vals).find(|(f, v)| f.need && v.trim().is_empty()).map(|(f, _)| format!("{} は必須です。", f.label))
}

/// 競合の見比べの 1 行（項目・相手の値・自分の値）。
pub type Diff = (String, String, String);

pub fn diffs(def: &Def, mine: &Vals, theirs: &Value) -> Vec<Diff> {
    let say = |t: String| if t.is_empty() { "（空欄）".to_string() } else { t };
    let each = def.fields.iter().zip(mine).map(|(f, m)| (f.label.to_string(), text(theirs, f.key), m.clone()));
    each.filter(|(_, a, b)| a != b).map(|(l, a, b)| (l, say(a), say(b))).collect()
}

/// 行の名前（題・確かめの言葉）。名の列が空なら、最初の列の値。
pub fn row_name(def: &Def, row: &Value) -> String {
    Some(text(row, def.id)).filter(|t| !t.is_empty()).unwrap_or_else(|| text(row, def.cols[0].key))
}

/* ---------- 置き場の帯 ---------- */

/// だれが（PC／ログイン。どちらも無ければ「ほかの PC」）。
pub fn who(w: &Value) -> String {
    let v: Vec<&str> = ["pc", "login"].iter().filter_map(|k| w[*k].as_str()).filter(|s| !s.is_empty()).collect();
    if v.is_empty() {
        "ほかの PC".into()
    } else {
        v.join("／")
    }
}

/// 時刻の字から「時:分」。
pub fn hhmm(t: &Value) -> String {
    t.as_str().unwrap_or("").chars().skip(11).take(5).collect()
}

/// 置き場の様子。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    Local,
    Shared,
    /// 共有の答えが遅い（保存はできる）
    Checking,
    /// 届かない（保存できない）
    Down,
}

impl Place {
    pub fn of(p: &Value) -> Place {
        match (p["mode"] == "shared", p["reachable"].as_bool()) {
            (false, _) => Place::Local,
            (true, Some(true)) => Place::Shared,
            (true, Some(false)) => Place::Down,
            (true, None) => Place::Checking,
        }
    }

    /// 帯の札の字。
    pub fn tag(self) -> &'static str {
        match self {
            Place::Local => "手元のみ",
            Place::Shared => "共有",
            Place::Checking => "確かめ中",
            Place::Down => "共有に届きません",
        }
    }

    /// ナビの「マスタの置き場」に添える短い札。
    pub fn nav(self) -> &'static str {
        match self {
            Place::Local => "手元",
            Place::Shared | Place::Checking => "共有",
            Place::Down => "届かない",
        }
    }
}

/// 帯に並べる字（置き場の道・説明）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Strip {
    pub dir: String,
    pub note: String,
    pub caution: bool,
}

pub fn strip(p: &Value, tab: Tab) -> Strip {
    let dir = p["dir"].as_str().unwrap_or("").to_string();
    match Place::of(p) {
        Place::Local => Strip {
            note: "この PC のアプリの data/ に保存します（ほかの PC とは共有しません）".into(), ..Strip::default()
        },
        Place::Checking => {
            let note = "共有の答えが遅く、届くかを確かめています（前に取り込んだ写しを表示中・保存はできます）";
            Strip { dir, note: note.into(), caution: false }
        }
        Place::Down => {
            // 帯は 1 段に収める: 道は末尾だけ（全部は指を置くと出る）
            let tail = dir.split(['\\', '/']).rfind(|x| !x.is_empty()).unwrap_or(&dir);
            Strip { dir: format!("…/{tail}"), note: "写しを表示中・保存できません".into(), caution: false }
        }
        Place::Shared => {
            let m = &p["masters"][tab.file()];
            let by = &m["updated_by"];
            let some = |k: &str| by[k].as_str().is_some_and(|s| !s.is_empty());
            let last =
                if some("pc") || some("login") { format!("・最終更新 {} {}", who(by), hhmm(&m["updated_at"])) } else { String::new() };
            let note = if m["revision"].is_null() { String::new() } else { format!("版 {}{last}", m["revision"]) };
            Strip { dir, note, caution: p["caution"].as_str().is_some_and(|s| !s.is_empty()) }
        }
    }
}

/// 保存中の PC を待っている間の言葉（what は 保存・削除）。
pub fn lock_wait(d: &Value, what: &str) -> String {
    let name = who(&json!({"pc": d["holder_pc"], "login": d["holder_login"]}));
    format!("{name} が保存中です。終わりしだい自動で{what}します（あと約{}秒）…", d["remaining"])
}

/* ---------- 読めない行 ---------- */

/// 読めない行の 1 つ。
#[derive(Clone, Debug, PartialEq)]
pub struct Skip {
    pub row: i64,
    pub why: String,
    pub summary: String,
    /// 消す道（消せない行は空）
    pub del: String,
}

/// 見ているマスタの、読めない行（置き場の答えから）。
pub fn skips(p: &Value, tab: Tab) -> Vec<Skip> {
    let m = &p["masters"][tab.file()];
    let Some(list) = m["skipped"].as_array() else {
        let bare =
            |n: &Value| Skip { row: n.as_i64().unwrap_or(0), why: "表でない行".into(), summary: String::new(), del: String::new() };
        return m["badRows"].as_array().map(|a| a.iter().map(bare).collect()).unwrap_or_default();
    };
    let one = |s: &Value| {
        let t = |k: &str| s[k].as_str().unwrap_or("").to_string();
        // 番号で引ける行はそのマスタの道、引けない行は何行目かで消す道（中身の要約が違えば消さない）
        let del = match tab.def() {
            Some(d) if tab != Tab::Access && s["id"].is_i64() => format!("{}/{}", d.api, s["id"]),
            _ if tab != Tab::Access && s["row"].is_i64() && s["summary"].is_string() && !t("key").is_empty() => {
                let q = crate::api::q(&[("summary", &t("summary")), ("key", &t("key"))]);
                format!("/api/masters/rows/{}/{}?{q}", tab.file(), s["row"])
            }
            _ => String::new(),
        };
        Skip { row: s["row"].as_i64().unwrap_or(0), why: t("why"), summary: t("summary"), del }
    };
    list.iter().map(one).collect()
}

/// 直すファイルの置き場の言葉。
pub fn file_where(p: &Value, tab: Tab) -> String {
    let f = tab.file();
    match Place::of(p) {
        Place::Shared | Place::Checking if p["masters"][f]["source"] != "local" => format!("共有のフォルダの {f}.json"),
        Place::Down if p["masters"][f]["source"] != "local" => format!("共有のフォルダ（いまは届きません）の {f}.json"),
        _ => format!("この PC のアプリの data/ の {f}.json"),
    }
}

/* ---------- 保存していない変更 ---------- */

/// 「設備マスタのタブへ移る」→「移ります」（ボタンの右の一言）。知らない形は「進みます」。
pub fn polite(what: &str) -> &'static str {
    let all = [
        ("移る", "移ります"),
        ("閉じる", "閉じます"),
        ("終了する", "終了します"),
        ("開き直す", "開き直します"),
        ("足す", "足します"),
        ("替える", "替えます"),
        ("開く", "開きます"),
    ];
    all.into_iter().find(|(v, _)| what.ends_with(v)).map_or("進みます", |x| x.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows() -> Vec<Value> {
        vec![
            json!({"id": 1, "設備名": "L-1", "巻取方向": "上", "ライン方向": "→", "検査計": "", "同一工程": "ANI*, ANF*"}),
            json!({"id": 2, "設備名": "LS4", "巻取方向": "", "ライン方向": "-", "検査計": "有"}),
        ]
    }

    /// 値は意味の札で見せ、決めていない値は目立たせ、「なし」は薄く出す
    #[test]
    fn cells_say_what_the_value_means() {
        let c = |i: usize, r: usize| cell(&EQUIPMENT.cols[i], &rows()[r]);
        assert_eq!(c(1, 0), Cell::Chip("上巻き".into(), Tone::Info));
        assert_eq!((c(1, 1), c(2, 1)), (Cell::Unset, Cell::None("なし")));
        assert_eq!(c(3, 1).words(), "◉ 有");
        assert_eq!(c(4, 0), Cell::Codes(vec!["ANI*".into(), "ANF*".into()]));
        let all = cell(&ACCESS.cols[1], &json!({}));
        assert_eq!(all, Cell::None("（どの PC でも）"), "空の PC 名は、だれでもに効く事を言う");
        assert_eq!(cell(&ACCESS.cols[4], &json!({"有効": "無"})), Cell::Chip("無効".into(), Tone::Off));
    }

    /// 検索は大文字・小文字を分けず、決めた列だけを見る
    #[test]
    fn search_looks_at_the_named_columns() {
        assert_eq!(found(&EQUIPMENT, &rows(), " ani "), vec![0]);
        assert_eq!(found(&EQUIPMENT, &rows(), "LS4"), vec![1]);
        assert_eq!(found(&EQUIPMENT, &rows(), ""), vec![0, 1]);
        assert_eq!((count(1, 2), count(2, 2)), ("1 / 2 件".into(), "2 件".into()));
    }

    /// 列の幅は、絞る前の全部の値で決まる（絞っても動かない）。余りを受ける列は 0
    #[test]
    fn columns_fit_the_longest_value() {
        let wide = |t: &str, s: f32, _: bool| t.chars().count() as f32 * s;
        let w = widths(&EQUIPMENT, &rows(), false, false, wide);
        assert_eq!((w[0], w[4]), (128., 0.), "短い名は最小の幅（9 文字分）");
        let long = vec![json!({"設備名": "とても長い設備の名前です"})];
        assert_eq!(widths(&EQUIPMENT, &long, false, false, wide)[0], 12. * 14. + 30.);
        assert_eq!(widths(&EQUIPMENT, &long, true, false, wide)[0], 12. * 14. + 52. + 30., "「あなた」の印の分");
        assert_eq!(grow(&EQUIPMENT, &rows(), wide), 154., "いちばん長いのは、札の 2 つ並んだ行");
        assert_eq!(widths(&EQUIPMENT, &rows(), false, true, wide)[0], 3. * 14. + 18., "狭い窓は、字の幅だけ（最小の幅を外す）");
    }

    /// 送る本文は欄の順で、直すときだけ開いたときの版を添える。必須の欄が空なら止める
    #[test]
    fn a_save_carries_the_revision_it_read() {
        let v = start(&EQUIPMENT, Some(&rows()[0]), &Value::Null);
        assert_eq!(v, ["L-1", "上", "→", "", "ANI*, ANF*"]);
        assert_eq!(body(&EQUIPMENT, &v, Some(&json!(7)))["base_rev"], 7);
        let new = start(&EQUIPMENT, None, &Value::Null);
        assert!(body(&EQUIPMENT, &new, None).get("base_rev").is_none());
        assert_eq!(missing(&EQUIPMENT, &new), Some("設備名 は必須です。".into()));
        assert_eq!(start(&ROLLS, None, &Value::Null)[2], "ー", "空の選びが無い欄は、最初の選びから");
    }

    /// ほかの PC が先に変えたら、違う欄だけを相手・自分の順に並べる
    #[test]
    fn a_conflict_lists_only_what_differs() {
        let mine = start(&EQUIPMENT, Some(&rows()[0]), &Value::Null);
        let theirs = json!({"設備名": "L-1", "巻取方向": "下", "ライン方向": "→", "検査計": "", "同一工程": ""});
        let d = diffs(&EQUIPMENT, &mine, &theirs);
        assert_eq!(
            d,
            [("巻取方向".into(), "下".into(), "上".into()), (EQUIPMENT.fields[4].label.into(), "（空欄）".into(), "ANI*, ANF*".into())]
        );
    }

    /// 帯は置き場の様子を言い分ける。届かないときだけ保存を止め、道は末尾だけにする
    #[test]
    fn the_strip_says_where_it_saves() {
        let m = json!({"equipment_master": {"revision": 12, "updated_by": {"pc": "PC-01"}, "updated_at": "2026-10-15T14:30:00"}});
        let p = |r: Value| json!({"mode": "shared", "reachable": r, "dir": "\\\\sv\\共有\\Masters", "masters": m});
        let s = strip(&p(json!(true)), Tab::Equipment);
        assert_eq!((s.dir.as_str(), s.note.as_str()), ("\\\\sv\\共有\\Masters", "版 12・最終更新 PC-01 14:30"));
        assert_eq!(strip(&p(json!(false)), Tab::Equipment).dir, "…/Masters");
        assert_eq!(Place::of(&p(Value::Null)), Place::Checking);
        assert_eq!(Place::of(&json!({"mode": "local"})), Place::Local);
        assert_eq!(file_where(&p(json!(true)), Tab::Rolls), "共有のフォルダの roll_master.json");
    }

    /// 管理のマスタは管理の権限で、現場のマスタは現場の権限で書ける。切断されていればどちらも書けない
    #[test]
    fn writing_follows_the_answered_rights() {
        let me = json!({"canEditFieldMaster": true, "canEditAdminMaster": false});
        assert!(Tab::Equipment.can_write(&me) && !Tab::Access.can_write(&me));
        assert!(!Tab::Equipment.can_write(&json!({"canEditFieldMaster": true, "revoked": true})));
        assert!(!Tab::Presence.seen(&me) && Tab::Presence.seen(&json!({"canViewPresence": true})));
    }

    /// 読めない行: 番号で引ける行はそのマスタの道、引けない行は何行目かで消す。権限の行は画面から消さない
    #[test]
    fn unreadable_rows_know_how_to_go() {
        let s = json!([{"row": 3, "id": 9, "why": "設備名が空", "summary": "x"}, {"row": 4, "why": "表でない行", "summary": "あ", "key": "k1"}]);
        let p = json!({"masters": {"equipment_master": {"skipped": s}, "access_permissions": {"skipped": s}}});
        let v = skips(&p, Tab::Equipment);
        assert_eq!(v[0].del, "/api/masters/equipment/9");
        assert_eq!(v[1].del, "/api/masters/rows/equipment_master/4?summary=%E3%81%82&key=k1");
        assert!(skips(&p, Tab::Access).iter().all(|x| x.del.is_empty()));
        assert!(skips(&p, Tab::Rolls).is_empty());
    }
}

//! 稼働を見る形の組み方の見せる値（段 G2c-4f ガント・段 G2c-4g ABC 分析。ロットの流れは次の段で同じ所に足す）。
//!
//! 稼働を見る形は行・列・値で組まない。② の文の代わりに、ガントは作業の区間（作業開始・作業終了の列）と棒の色分け・棒の字を、ABC 分析は
//! 品種の列・作業の区間・量・換算の基準・段の線・全設備の時間・出す項目・係数の期間を選ぶ。カラムの欄の札は 1 つ（［色］か［品種］）。決まりは今の画面の dashboard-editor.js の opsHtml・stampRows・fieldsBody の稼働の枝と同じ。

use super::abc::{badge, rank_name, Badge};
use super::compose::{Compose, FRow, Fields, FxHead, FxLine, Opt};
use super::panel::{arr, s};
use super::slice::truthy;
use serde::Serialize;
use serde_json::{json, Value};

/// 行の中の物。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum Ctl {
    /// 選ぶ欄（名前・いまの字）
    Sel(&'static str, String),
    Word(&'static str),
    /// 次の段に置く小さな字
    Hint(String),
    /// まだ選んでいないので促す選ぶ欄（名前・いまの字）
    Need(&'static str, String),
    /// 選びの札（名前・鍵と字と選んでいるか）
    Segs(&'static str, Vec<Seg>),
    /// 品種の列の札（← で前へ・× で外す）
    Chips(Vec<String>),
    /// 段の数の字
    Note(String),
    Lims(Lims),
    /// 出す項目（鍵・字・出すか）
    Checks(Vec<(&'static str, String, bool)>),
    /// 期間の数の後の単位（打つ欄は de-rn）・日付で決めるの から〜まで（de-rfrom・de-rto）
    PeriodN(String),
    PeriodRange,
}

pub type Seg = (&'static str, &'static str, bool);

/// ABC の段の線
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Lims {
    /// 線ごとの段の札と数の字
    pub lines: Vec<(Badge, String)>,
    /// 残りの段
    pub rest: Badge,
    pub add: bool,
    /// 読めない線（番号・わけ）
    pub bad: Option<(usize, String)>,
}

/// ② の稼働の組み方。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Ops {
    pub rows: Vec<(&'static str, Vec<Ctl>)>,
    pub hint: String,
}

/// 選ぶ欄の名前（組みの ops の鍵は「de-o」の後ろ）
pub const SELECTS: [&str; 8] = ["de-ostart", "de-oend", "de-ocolor", "de-olabel", "de-ocls", "de-oqcol", "de-obase", "de-rkind"];
/// 品種の列の数の上限・段の線の数の上限（打つ欄もこの数だけ持つ）
pub const MAX_CLS: usize = 4;
pub const LIMS_MAX: usize = 50;
/// ABC 分析の出す項目（ops.hide の鍵）
const ITEMS: [(&str, &str); 10] = [
    ("avg", "平均作業"),
    ("occ", "占有時間"),
    ("share", "本数比"),
    ("lshare", "負荷比"),
    ("cum", "累積"),
    ("rank", "ABC"),
    ("factor", "換算係数"),
    ("conv", "換算本数"),
    ("chart", "パレート図"),
    ("foot", "下の段"),
];

const HINT: &str = "稼働率 ＝ 作業していた時間 ÷ 勤務時間（マスタ管理の「勤務体系」の直の時間。勤務の外の稼働は分母にも入れず、行の説明に出します）。分割したロット（作業開始が同じ行）は 1 作業です。";
const PICK_HINT: &str = "［色］を押すと、その列の値ごとに棒の色を分けます（計算列も使えます）";

const ABC_PICK: &str = "［品種］を押すと、その列の値ごとに ABC に分けます。2 つ以上押すと、その組み合わせ（合金 × 調質 など）で分けます";

/// この段で組める稼働の形か。
pub fn ported(p: &Value) -> bool {
    matches!(s(p, "visual"), "gantt" | "abc")
}

fn is_abc(p: &Value) -> bool {
    s(p, "visual") == "abc"
}

/// 品種の列の並び（1 つなら字・組み合わせなら並びで持つ）
pub fn cls(p: &Value) -> Vec<String> {
    let v = &p["ops"]["cls"];
    match v.as_str() {
        Some(t) => vec![t.to_string()],
        None => arr(v).iter().filter_map(Value::as_str).map(str::to_string).collect::<Vec<_>>(),
    }
    .into_iter()
    .filter(|x| !x.is_empty())
    .collect()
}

/// 段の線（0 より大きく 100 以下・同じ線は 1 本・小さい順）
fn tidy(xs: impl IntoIterator<Item = f64>) -> Vec<f64> {
    let mut v: Vec<f64> = xs.into_iter().filter(|v| *v > 0. && *v <= 100.).collect();
    v.sort_by(f64::total_cmp);
    v.dedup();
    v
}

/// 段の線の並び（ops を渡す。前に保存した a・b は線の並びとして読む・既定は 70 と 90）
pub fn lims(o: &Value) -> Vec<f64> {
    let own: Vec<f64> = arr(&o["lims"]).iter().filter_map(Value::as_f64).collect();
    let own = if own.is_empty() { vec![o["a"].as_f64().unwrap_or(70.), o["b"].as_f64().unwrap_or(90.)] } else { own };
    tidy(own)
}

/// 値の種類が少ない列（色分けの札に出す）。日付・時刻の列と、値の種類の多い数の列は外す
fn pickable(f: &Value) -> bool {
    let (c, kinds) = (s(f, "column"), f["kinds"].as_i64().unwrap_or(0));
    !truthy(&f["date"])
        && !["年月日", "日時", "時分秒", "時刻"].iter().any(|w| c.contains(w))
        && (!truthy(&f["numeric"]) || (1..=60).contains(&kinds))
}

fn few(f: &Value) -> bool {
    pickable(f) && (1..=60).contains(&f["kinds"].as_i64().unwrap_or(0))
}

/// 形の合う答え（前の形の答えは使わない）
fn mine<'a>(p: &Value, ans: Option<&'a Value>) -> Option<&'a Value> {
    ans.filter(|a| s(a, "kind") == s(p, "visual"))
}

/// 選ぶ欄の選びと、いまの鍵。ans は組んでいるパネルの答え（自動で選んだ列の名前）。
pub fn opts(c: &Compose, name: &str, ans: Option<&Value>) -> Option<(Vec<Opt>, String)> {
    if let Some(x) = abc_opts(c, name, ans) {
        return Some(x);
    }
    let key = SELECTS.iter().find(|x| **x == name)?.strip_prefix("de-o")?;
    let cur = s(&c.p["ops"], key).to_string();
    let fs: Vec<&Value> = c.all_fields().iter().filter(|f| !truthy(&f["error"])).collect();
    let one = |k: &str, n: String, g: Option<&str>| (k.to_string(), n, false, g.map(str::to_string));
    let name_of = |f: &Value| s(f, "column").to_string();
    let list = match key {
        "color" => {
            let mut v = vec![one("", "なし（作業は 1 色）".into(), None)];
            v.extend(fs.iter().filter(|f| few(f)).map(|f| one(s(f, "column"), name_of(f), None)));
            v
        }
        "label" => {
            let mut v = vec![one("", "ロット番号".into(), None)];
            v.extend(fs.iter().filter(|f| !truthy(&f["numeric"])).map(|f| one(s(f, "column"), name_of(f), None)));
            v
        }
        _ => {
            let (word, found, words) = if key == "start" {
                ("作業開始", "startColumn", ["開始", "着手"])
            } else {
                ("作業終了", "endColumn", ["終了", "完了"])
            };
            let marked = fs.iter().any(|f| truthy(&f["stamp"]));
            let xs: Vec<&&Value> = fs
                .iter()
                .filter(
                    |f| if marked { truthy(&f["stamp"]) } else { truthy(&f["date"]) || words.iter().any(|w| s(f, "column").contains(w)) },
                )
                .collect();
            let auto = mine(&c.p, ans).map(|a| s(a, found)).filter(|x| !x.is_empty());
            let auto = auto.map(str::to_string).unwrap_or_else(|| format!("{word}の列を探す"));
            let mut v = vec![one("", format!("自動（{auto}）"), None)];
            // 選んだ列が日時と読めなくなった（式を替えた）ときは、黙って外さずに残す
            if !cur.is_empty() && !xs.iter().any(|f| s(f, "column") == cur) {
                v.push(one(&cur, format!("{cur}（日時と読めません）"), None));
            }
            for (calc, g) in [(false, "元の列（日付と時刻）"), (true, "計算列（日付と時刻）")] {
                v.extend(xs.iter().filter(|f| truthy(&f["calc"]) == calc).map(|f| {
                    let tag = if truthy(&f["numeric"]) { "（数の日時）" } else { "" };
                    one(s(f, "column"), format!("{}{}{tag}", if calc { "ƒx " } else { "" }, s(f, "column")), Some(g))
                }));
            }
            v
        }
    };
    Some((list, cur))
}

/// ABC 分析の選ぶ欄（足す欄〈品種の列・数の列〉は、選んでも字を残さず「足す」の案内を出す）
fn abc_opts(c: &Compose, name: &str, ans: Option<&Value>) -> Option<(Vec<Opt>, String)> {
    let o = &c.p["ops"];
    let one = |k: &str, n: String| (k.to_string(), n, false, None);
    let fs = || c.all_fields().iter().filter(|f| !truthy(&f["error"]));
    Some(match name {
        "de-ocls" => {
            let have = cls(&c.p);
            let mut v = vec![one("", if have.is_empty() { "（品種の列を選ぶ）" } else { "＋ 組み合わせる列" }.into())];
            v.extend(fs().filter(|f| few(f)).map(|f| s(f, "column")).filter(|n| !have.iter().any(|h| h == n)).map(|n| one(n, n.into())));
            (v, String::new())
        }
        "de-oqcol" => {
            let mut v = vec![one("", "数の列の合計…".into())];
            v.extend(fs().filter(|f| truthy(&f["numeric"])).map(|f| one(s(f, "column"), format!("{}の合計", s(f, "column")))));
            let q = s(o, "qty");
            let cur = if v.iter().any(|x| x.0 == q) { q } else { "" };
            (v, cur.into())
        }
        "de-obase" => {
            let base = if s(o, "base").is_empty() { "avg" } else { s(o, "base") };
            let kind = |k: &str| one(k, format!("品種「{k}」＝ 1.00"));
            let mut v = vec![one("avg", "全作業の平均作業時間 ＝ 1.00".into()), one("top", "いちばん本数の多い品種 ＝ 1.00".into())];
            if let Some(a) = mine(&c.p, ans) {
                v.extend(arr(&a["all"]["items"]).iter().map(|x| s(x, "key")).filter(|k| !k.is_empty()).map(kind));
            }
            if !v.iter().any(|x| x.0 == base) {
                v.push(kind(base));
            }
            (v, base.into())
        }
        "de-rkind" => {
            let mut v = super::compose::periods();
            v[0].1 = "パネルの期間と同じ".into();
            (v.into_iter().map(|(k, n)| one(&k, n)).collect(), s(&o["refPeriod"], "kind").into())
        }
        _ => return None,
    })
}

/// 10/02 07:10
fn md(t: &str) -> String {
    match (t.get(5..7), t.get(8..10), t.get(11..16)) {
        (Some(m), Some(d), Some(h)) => format!("{m}/{d} {h}"),
        _ => t.to_string(),
    }
}

/// ② の行。
pub fn vm(c: &Compose, ans: Option<&Value>) -> Option<Ops> {
    if !ported(&c.p) {
        return None;
    }
    let sel = |name: &'static str| {
        let (list, cur) = opts(c, name, ans).unwrap_or_default();
        // 列の札を読んでいる間も、選んだ列の名前を出す
        Ctl::Sel(name, list.into_iter().find(|o| o.0 == cur).map(|o| o.1).unwrap_or(cur))
    };
    let mut end = vec![sel("de-oend")];
    // いまの答えの最初の作業: 選んだ 2 つの列が日時と読めたかを確かめられる
    let first = mine(&c.p, ans).and_then(|a| arr(&a["equips"]).iter().find_map(|e| arr(&e["ops"]).first()));
    if let Some(o) = first {
        let to = o[1].as_str().filter(|t| !t.is_empty()).map(md).unwrap_or_else(|| "（終了なし）".into());
        end.push(Ctl::Hint(format!("読めた例: {} → {to}", md(o[0].as_str().unwrap_or("")))));
    }
    let start = vec![sel("de-ostart")];
    if is_abc(&c.p) {
        return Some(abc_vm(c, ans, start, end, &sel));
    }
    Some(Ops {
        rows: vec![("作業開始", start), ("作業終了", end), ("色分け", vec![sel("de-ocolor"), Ctl::Word("棒の字"), sel("de-olabel")])],
        hint: HINT.into(),
    })
}

/// ABC 分析の行: 何で分けるか（品種）→ 作業の区間 → 量 → 換算 → 段の線 → 全設備の時間 → 出す項目 → 係数の期間
fn abc_vm(c: &Compose, ans: Option<&Value>, start: Vec<Ctl>, end: Vec<Ctl>, sel: &dyn Fn(&'static str) -> Ctl) -> Ops {
    let o = &c.p["ops"];
    let have = cls(&c.p);
    let mut kinds = vec![];
    if !have.is_empty() {
        kinds.push(Ctl::Chips(have.clone()));
    }
    let (list, _) = opts(c, "de-ocls", ans).unwrap_or_default();
    if have.len() < MAX_CLS && list.len() > 1 {
        let t = list[0].1.clone();
        kinds.push(if have.is_empty() { Ctl::Need("de-ocls", t) } else { Ctl::Sel("de-ocls", t) });
    }
    kinds.push(Ctl::Hint(if have.len() > 1 {
        format!("{} つの列の値の組み合わせで分けます", have.len())
    } else {
        "何ごとに分けるか（合金・板厚の区分など。計算列も使えます。2 つ以上選ぶと組み合わせ）".into()
    }));
    let q = if s(o, "qty").is_empty() { "lots" } else { s(o, "qty") };
    let lead = s(o, "span") == "lead";
    let each = s(o, "rankBy") == "each";
    let xs = lims(o);
    let n = xs.len() + 1;
    let items = mine(&c.p, ans).map_or(0, |a| arr(&a["all"]["items"]).len());
    let note = match (each, items) {
        (false, _) => format!("{n} 段（A〜{}）", rank_name(n - 1)),
        (true, 0) => "品種ごとに A, B, C …".into(),
        (true, k) => format!("品種ごとに A, B, C …（いま {k} 段）"),
    };
    let mut ranks = vec![Ctl::Segs("de-rankby", vec![("", "線で分ける", !each), ("each", "品種ごと", each)]), Ctl::Note(note)];
    if !each {
        let line = |(i, v): (usize, &f64)| (badge(&rank_name(i), i, n), super::fmttab::num_text(&json!(v)));
        ranks.push(Ctl::Lims(Lims {
            lines: xs.iter().enumerate().map(line).collect(),
            rest: badge(&rank_name(n - 1), n - 1, n),
            add: xs.last().is_some_and(|v| *v < 100.) && xs.len() < LIMS_MAX,
            bad: c.lim_bad.clone(),
        }));
    }
    let hide: Vec<&str> = arr(&o["hide"]).iter().filter_map(Value::as_str).collect();
    let checks = ITEMS.map(|(k, t)| (k, if k == "avg" && lead { "平均作業・平均 LT" } else { t }.to_string(), !hide.contains(&k)));
    let pr = &o["refPeriod"];
    let mut period = vec![sel("de-rkind")];
    if let Some((u, _, _)) = super::dfilter::period_unit(s(pr, "kind")) {
        period.push(Ctl::PeriodN(u.into()));
    }
    if s(pr, "kind") == "range" {
        period.push(Ctl::PeriodRange);
    }
    let tail = if truthy(pr) {
        "係数期間（地点 A）を決めると、係数は A で出し、本数はパネルの期間（地点 B）で数えます（A に無い品種は 1.00）。"
    } else {
        "係数期間を決めると、過去（地点 A）の係数でいまの本数を換算できます。"
    };
    Ops {
        rows: vec![
            ("品種", kinds),
            ("作業開始", start),
            ("作業終了", end),
            ("量", vec![Ctl::Segs("de-oqty", vec![("lots", "本数", q == "lots"), ("time", "作業時間", q == "time")]), sel("de-oqcol")]),
            ("換算基準", vec![sel("de-obase")]),
            ("ABC", ranks),
            (
                "全設備",
                vec![
                    Ctl::Segs("de-ospan", vec![("", "各設備の積み上げ", !lead), ("lead", "リードタイム", lead)]),
                    Ctl::Hint(
                        if lead {
                            "最初の作業開始〜最後の作業終了（MIN〜MAX）"
                        } else {
                            "設備ごとの作業時間の合計"
                        }
                        .into(),
                    ),
                ],
            ),
            ("出す項目", vec![Ctl::Checks(checks.to_vec())]),
            ("係数期間", period),
        ],
        hint: format!(
            "占有時間 ＝ 本数 × 平均作業。換算係数 ＝ 品種の平均作業 ÷ 基準。換算本数 ＝ 本数 × 換算係数（＝ 占有時間 ÷ 基準）。{tail}"
        ),
    }
}

fn ops_mut(p: &mut Value) -> &mut serde_json::Map<String, Value> {
    if !p["ops"].is_object() {
        p["ops"] = json!({});
    }
    p["ops"].as_object_mut().expect("ops は物")
}

/// 品種の列を決める（1 つなら字で持つ）。品種の鍵が替わるので、品種で決めた換算の基準は外す
pub fn set_cls(p: &mut Value, xs: Vec<String>) {
    let mut keep: Vec<String> = vec![];
    for x in xs {
        if !keep.contains(&x) && keep.len() < MAX_CLS {
            keep.push(x);
        }
    }
    let o = ops_mut(p);
    match keep.as_slice() {
        [] => {
            o.remove("cls");
        }
        [x] => {
            o.insert("cls".into(), json!(x));
        }
        _ => {
            o.insert("cls".into(), json!(keep));
        }
    }
    if o.get("base").and_then(Value::as_str).is_some_and(|b| b != "avg" && b != "top") {
        o.remove("base");
    }
}

/// 品種の列の札: 前へ（left）・外す
pub fn move_cls(p: &mut Value, i: usize, left: bool) {
    let mut xs = cls(p);
    if i >= xs.len() || (left && i == 0) {
        return;
    }
    if left {
        xs.swap(i - 1, i);
    } else {
        xs.remove(i);
    }
    set_cls(p, xs);
}

/// 段の線を入れる（既定の 70・90 なら書かない。前の a・b は捨てる）
fn set_lims(p: &mut Value, xs: Vec<f64>) {
    let mut xs = tidy(xs);
    xs.truncate(LIMS_MAX);
    let o = ops_mut(p);
    o.remove("a");
    o.remove("b");
    if xs.is_empty() || xs == [70., 90.] {
        o.remove("lims");
    } else {
        o.insert("lims".into(), xs.into_iter().map(super::pcalc::jnum).collect());
    }
}

/// 線を足す（最後の線と 100% の中ほど）
pub fn add_lim(p: &mut Value) -> bool {
    let mut xs = lims(&p["ops"]);
    let last = xs.last().copied().unwrap_or(0.);
    let v = ((last + 100.) / 2. * 10. + 0.5).floor() / 10.;
    if v <= last || v > 100. {
        return false;
    }
    xs.push(v);
    set_lims(p, xs);
    true
}

pub fn drop_lim(p: &mut Value, i: usize) {
    let mut xs = lims(&p["ops"]);
    if xs.len() > 1 && i < xs.len() {
        xs.remove(i);
        set_lims(p, xs);
    }
}

/// 線の数を直す。読めない・同じ線があるなら、わけを返して当てない
pub fn set_lim(p: &mut Value, i: usize, t: &str) -> Result<(), String> {
    let mut xs = lims(&p["ops"]);
    let v = t.trim().parse::<f64>().ok().filter(|v| *v > 0. && *v <= 100.);
    let Some(v) = v else { return Err("線は 0 より大きく 100 以下の % で書きます".into()) };
    if xs.iter().enumerate().any(|(j, w)| j != i && *w == v) {
        return Err(format!("{}% の線はもうあります", super::fmttab::num_text(&json!(v))));
    }
    if let Some(x) = xs.get_mut(i) {
        *x = v;
        set_lims(p, xs);
    }
    Ok(())
}

/// 出す項目のチェック（外した項目を hide に、項目の順で持つ）
pub fn toggle_item(p: &mut Value, key: &str) {
    let was: Vec<String> = arr(&p["ops"]["hide"]).iter().filter_map(Value::as_str).map(str::to_string).collect();
    let off = |k: &str| was.iter().any(|x| x == k) != (k == key);
    let hide: Vec<&str> = ITEMS.iter().map(|x| x.0).filter(|k| off(k)).collect();
    let o = ops_mut(p);
    if hide.is_empty() {
        o.remove("hide");
    } else {
        o.insert("hide".into(), json!(hide));
    }
}

/// 選びの札（量・段の分け方・全設備の時間）
pub fn seg(p: &mut Value, name: &str, v: &str) {
    match name {
        "de-rankby" => {
            if v.is_empty() {
                ops_mut(p).remove("rankBy");
            } else {
                ops_mut(p).insert("rankBy".into(), json!(v));
            }
        }
        _ => set(p, name, v),
    }
}

/// 係数の期間（地点 A）: 種類・数・から／まで
pub fn set_ref_kind(p: &mut Value, kind: &str, today: &str) {
    let old = p["ops"]["refPeriod"].clone();
    let o = ops_mut(p);
    if kind.is_empty() {
        o.remove("refPeriod");
    } else {
        o.insert("refPeriod".into(), super::compose::period_of(&old, kind, "@workday", today));
    }
}

pub fn set_ref_n(p: &mut Value, n: &str) {
    let pr = &mut p["ops"]["refPeriod"];
    if pr.is_object() {
        pr["n"] = json!(super::dfilter::period_n(&json!({"kind": pr["kind"], "n": n})));
    }
}

pub fn set_ref_day(p: &mut Value, end: &str, day: &str) {
    let pr = &mut p["ops"]["refPeriod"];
    if pr.is_object() {
        pr[end] = json!(day);
    }
}

/// 選ぶ欄で選んだ（空は消す）。
pub fn set(p: &mut Value, name: &str, v: &str) {
    let v = match name {
        // 足す欄: 選んだ列を品種に足す・量にする（案内の字を選んでも何もしない）
        "de-ocls" | "de-oqcol" if v.is_empty() => return,
        "de-ocls" => {
            let mut xs = cls(p);
            xs.push(v.into());
            return set_cls(p, xs);
        }
        "de-oqcol" => return set(p, "de-oqty", v),
        "de-obase" if v == "avg" => "",
        _ => v,
    };
    let Some(key) = name.strip_prefix("de-o") else { return };
    if !p["ops"].is_object() {
        p["ops"] = json!({});
    }
    if v.is_empty() {
        p["ops"].as_object_mut().map(|o| o.remove(key));
    } else {
        p["ops"][key] = json!(v);
    }
}

/// カラムの欄の札［色］・［品種］を押した（もう一度押すと外す）。→ 知らせ（品種の列が上限のとき）
pub fn pick(p: &mut Value, col: &str) -> Option<String> {
    if is_abc(p) {
        let mut xs = cls(p);
        match xs.iter().position(|x| x == col) {
            Some(i) => {
                xs.remove(i);
            }
            None if xs.len() >= MAX_CLS => return Some(format!("品種の列は {MAX_CLS} つまでです")),
            None => xs.push(col.into()),
        }
        set_cls(p, xs);
        return None;
    }
    let v = if s(&p["ops"], "color") == col { "" } else { col };
    set(p, "de-ocolor", v);
    None
}

/// カラムの欄: 色分け・品種に使える列に［色］・［品種］。このパネルで作った列は、色に使えない物（日付など）も直せるように後ろへ並べる。
pub fn fields(c: &Compose) -> Fields {
    let ql = c.q.trim().to_lowercase();
    let hit = |f: &&Value| !truthy(&f["error"]) && (ql.is_empty() || s(f, "column").to_lowercase().contains(&ql));
    let calc = &c.p["calc"];
    let own = |f: &Value| arr(&calc["own"]).iter().any(|n| *n == f["column"]);
    let row = |f: &Value, sub: String, btn: Option<bool>| FRow {
        key: s(f, "column").into(),
        name: s(f, "column").into(),
        fx: truthy(&f["calc"]).then(|| FxLine {
            formula: s(&calc["formulas"], s(f, "column")).into(),
            kind: sub.clone(),
            bad: false,
            mine: own(f),
        }),
        sub,
        special: false,
        used: btn == Some(true),
        off: false,
        btns: [None, None, btn],
        word: Some(if is_abc(&c.p) { "品種" } else { "色" }),
    };
    let used = if is_abc(&c.p) { cls(&c.p) } else { vec![s(&c.p["ops"], "color").to_string()] };
    let on = |f: &Value| used.iter().any(|u| u == s(f, "column"));
    let kinds = |f: &Value| {
        if truthy(&f["many"]) {
            "1,000 種類以上".to_string()
        } else if truthy(&f["blankOnly"]) {
            "空欄だけ".into()
        } else {
            format!("{}{} 種類", if truthy(&f["numeric"]) { "数 · " } else { "" }, f["kinds"].as_i64().unwrap_or(0))
        }
    };
    let all: Vec<&Value> = c.all_fields().iter().filter(hit).collect();
    let mut rows: Vec<FRow> = all.iter().filter(|f| pickable(f)).map(|f| row(f, kinds(f), Some(on(f)))).collect();
    rows.extend(all.iter().filter(|f| !pickable(f) && truthy(&f["calc"]) && own(f)).map(|f| {
        let sub = format!("{}作業開始・作業終了などに使えます", if truthy(&f["date"]) { "日付 · " } else { "" });
        row(f, sub, None)
    }));
    Fields::Rows {
        rows,
        fx: Some(FxHead { n: 0, bad: 0, folded: false }),
        fx_at: 0,
        raw_at: None,
        hint: if is_abc(&c.p) { ABC_PICK } else { PICK_HINT }.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gantt() -> Compose {
        let f = |c: &str, extra: Value| {
            let mut o = json!({"column": c, "kinds": 3});
            o.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
            o
        };
        Compose {
            p: json!({"visual": "gantt", "source": "work", "ops": {"start": "前の式"}, "calc": {"own": ["始め"], "formulas": {"始め": "[開始]"}}}),
            fields: Some(json!({"fields": [
                f("開始", json!({"many": true, "kinds": 1000, "stamp": true})),
                f("作業開始日時", json!({"stamp": true})),
                f("板厚", json!({"numeric": true, "kinds": 5})),
                f("重量", json!({"numeric": true, "kinds": 900})),
                f("区分", json!({})),
                f("始め", json!({"date": true, "calc": true, "stamp": true})),
                f("壊れ", json!({"error": "読めません"}))]})),
            ..Default::default()
        }
    }

    #[test]
    fn columns_for_color_and_times() {
        let mut c = gantt();
        let names = |v: (Vec<Opt>, String)| v.0.into_iter().map(|o| o.1).collect::<Vec<_>>();
        assert_eq!(
            names(opts(&c, "de-ocolor", None).unwrap()),
            ["なし（作業は 1 色）", "板厚", "区分"],
            "種類の多い列・日時は色に出さない"
        );
        assert_eq!(names(opts(&c, "de-olabel", None).unwrap()), ["ロット番号", "開始", "作業開始日時", "区分", "始め"]);
        let ans = json!({"kind": "gantt", "startColumn": "開始", "equips": [{"ops": []}, {"ops": [["2026-10-02 07:10:00", null]]}]});
        assert_eq!(
            names(opts(&c, "de-ostart", Some(&ans)).unwrap()),
            ["自動（開始）", "前の式（日時と読めません）", "開始", "作業開始日時", "ƒx 始め"],
            "読めなくなった列も黙って外さない"
        );
        let old = json!({"kind": "time", "startColumn": "開始"});
        assert_eq!(names(opts(&c, "de-oend", Some(&old)).unwrap())[0], "自動（作業終了の列を探す）", "前の形の答えは使わない");
        assert_eq!(vm(&c, Some(&ans)).unwrap().rows[1].1[1], Ctl::Hint("読めた例: 10/02 07:10 → （終了なし）".into()));
        let Fields::Rows { rows, .. } = fields(&c) else { panic!() };
        assert_eq!(
            rows.iter().map(|r| (r.key.as_str(), r.btns[2])).collect::<Vec<_>>(),
            [("開始", Some(false)), ("板厚", Some(false)), ("区分", Some(false)), ("始め", None)],
            "自分で作った日付の列は、直せるように後ろへ"
        );
        pick(&mut c.p, "区分");
        assert_eq!(c.p["ops"]["color"], "区分");
        pick(&mut c.p, "区分");
        set(&mut c.p, "de-ostart", "");
        assert_eq!(c.p["ops"], json!({}), "もう一度押す・自動に戻すと消える");
        c.p["visual"] = json!("lotgantt");
        assert!(vm(&c, None).is_none());
    }

    #[test]
    fn abc_columns_and_lines() {
        let mut c = gantt();
        c.p = json!({"visual": "abc", "ops": {"base": "A5052", "a": 60}});
        assert_eq!(lims(&c.p["ops"]), [60., 90.], "前に保存した a・b は線の並びとして読む");
        assert!(pick(&mut c.p, "区分").is_none());
        assert_eq!(c.p["ops"]["cls"], "区分", "1 つなら字で持つ");
        assert!(c.p["ops"]["base"].is_null(), "品種で決めた基準は、品種の列が替わったら外す");
        set(&mut c.p, "de-ocls", "板厚");
        move_cls(&mut c.p, 1, true);
        assert_eq!(c.p["ops"]["cls"], json!(["板厚", "区分"]));
        for x in ["a", "b"] {
            pick(&mut c.p, x);
        }
        assert_eq!(pick(&mut c.p, "e").as_deref(), Some("品種の列は 4 つまでです"));
        assert_eq!(set_lim(&mut c.p, 0, "90").unwrap_err(), "90% の線はもうあります");
        assert_eq!(set_lim(&mut c.p, 0, "0").unwrap_err(), "線は 0 より大きく 100 以下の % で書きます");
        set_lim(&mut c.p, 0, "95.5").unwrap();
        assert_eq!(c.p["ops"]["lims"], json!([90, 95.5]), "小さい順に並べ直す");
        assert!(add_lim(&mut c.p));
        assert_eq!(c.p["ops"]["lims"], json!([90, 95.5, 97.8]), "最後の線と 100% の中ほど");
        drop_lim(&mut c.p, 2);
        drop_lim(&mut c.p, 1);
        set_lim(&mut c.p, 0, "70").unwrap();
        drop_lim(&mut c.p, 0);
        assert_eq!(c.p["ops"]["lims"], json!([70]), "最後の 1 本は外さない");
        toggle_item(&mut c.p, "chart");
        toggle_item(&mut c.p, "avg");
        assert_eq!(c.p["ops"]["hide"], json!(["avg", "chart"]), "項目の順で持つ");
        toggle_item(&mut c.p, "avg");
        toggle_item(&mut c.p, "chart");
        assert!(c.p["ops"]["hide"].is_null());
        set_ref_kind(&mut c.p, "range", "2026-10-31");
        assert_eq!(c.p["ops"]["refPeriod"]["from"], "2026-10-02");
        let o = vm(&c, None).unwrap();
        assert_eq!(o.rows.last().unwrap().1[1], Ctl::PeriodRange);
        set_ref_kind(&mut c.p, "", "");
        set(&mut c.p, "de-obase", "avg");
        assert_eq!(c.p["ops"], json!({"cls": ["板厚", "区分", "a", "b"], "lims": [70]}));
        let bases = opts(&c, "de-obase", Some(&json!({"kind": "abc", "all": {"items": [{"key": "A1"}, {"key": ""}]}}))).unwrap();
        assert_eq!(bases.0.last().unwrap().1, "品種「A1」＝ 1.00");
    }
}

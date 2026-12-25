//! 稼働を見る形の組み方の見せる値（段 G2c-4f ガント・段 G2c-4g ABC 分析・段 G2c-4h ロットの流れ）。
//!
//! 稼働を見る形は行・列・値で組まない。② の文の代わりに、ガントは作業の区間（作業開始・作業終了の列）と棒の色分け・棒の字を、ABC 分析は
//! 品種の列・作業の区間・量・換算の基準・段の線・全設備の時間・出す項目・係数の期間を、ロットの流れはキー・作業の区間・出すロット・並び・軸・
//! 色を選ぶ。カラムの欄の札は 1 つ（［色］・［品種］・［キー］）。決まりは今の画面の dashboard-editor.js の opsHtml・stampRows・fieldsBody の稼働の枝と同じ。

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
    /// 品種・キーの列の札（印の頭・列。← で前へ・× で外す）
    Chips(&'static str, Vec<String>),
    /// 選ばないときに自動で使う列の札
    Auto(String),
    /// 注意の小さな字（次の段に置く）
    Warn(&'static str),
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
    /// 前に線を引く行（まとまりの頭）
    pub parts: Vec<&'static str>,
    /// この行から後ろ（と説明）は、期間・条件・連動の下に出す（何を対象に、を先にひとまとまりで決める）
    pub split: Option<usize>,
    pub hint: String,
}

/// ロットの流れの組み方のまとまりの頭（何を対象に → どう並べる → どう見せる）。前に線を引く
const LOT_PARTS: [&str; 2] = ["出す順", "同じ時刻"];

/// 選ぶ欄の名前（組みの ops の鍵は「de-o」の後ろ）
pub const SELECTS: [&str; 10] =
    ["de-ostart", "de-oend", "de-ocolor", "de-olabel", "de-ocls", "de-oqcol", "de-obase", "de-rkind", "de-okey", "de-olane"];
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

const LOT_PICK: &str = "［キー］を押した列の値で 1 ロットを見分けます。2 つ以上押すと、その組み合わせ（鋳造番号 × ロット番号 など。押した順）で見分けます。押さなければロット番号の列";
const LOT_HINT: &str = "縦は工程（上から流れの順）、横は時刻。棒は作業した時間、線は次の工程までの待ち。期間の前後 62 日まで読み、期間の外の工程も棒にします。リードタイム（LT）＝ 最初の作業開始〜最後の作業終了。待ち ＝ LT − 工程の時間。右の欄で色の付いた待ちは、平均がいちばん長い工程。";
const LOT_STEPS_HINT: &str = "同じ画面のロットの流れのガントで押した（下の段の「キーで探す」で選んだ）ロットの工程を、ガントと同じ工程の順に 1 行ずつ出します。待ち ＝ それまでの工程の最も遅い作業終了〜その工程の作業開始。工程の平均の待ちより長い所に ▲。×n はその作業に入ったロットの数で、押すとガントで全部が浮きます。対象・キー・期間・条件は、ガントのパネルとそろえてください（そろわないと、選んだロットがこの表に入らないことがあります）。";
/// LT の長さで色分けする選びの名前
const LT_NAME: &str = "LT の長さ（短い・ふつう・長い・途中）";

/// この段で組める稼働の形か。
pub fn ported(p: &Value) -> bool {
    matches!(s(p, "visual"), "gantt" | "abc" | "lotgantt")
}

fn is_lot(p: &Value) -> bool {
    s(p, "visual") == "lotgantt"
}

/// ロットの流れのキーの列（並びのまま。空ならロット番号の列）
pub fn keys(p: &Value) -> Vec<String> {
    arr(&p["ops"]["keys"]).iter().filter_map(Value::as_str).filter(|x| !x.is_empty()).map(str::to_string).collect()
}

/// 品種・キーの列の並び: 同じ列は 1 つだけ・上限（MAX_CLS）まで
fn up_to_max(xs: Vec<String>) -> Vec<String> {
    let mut keep: Vec<String> = vec![];
    for x in xs {
        if !keep.contains(&x) && keep.len() < MAX_CLS {
            keep.push(x);
        }
    }
    keep
}

fn set_keys(p: &mut Value, xs: Vec<String>) {
    let keep = up_to_max(xs);
    let o = ops_mut(p);
    if keep.is_empty() {
        o.remove("keys");
    } else {
        o.insert("keys".into(), json!(keep));
    }
}

/// キーに選べる列: 日付・時刻でない列（ロット番号は 1,000 種類以上でもよい）
fn keyable(f: &Value) -> bool {
    !truthy(&f["date"]) && !["年月日", "日時", "時分秒", "時刻"].iter().any(|w| s(f, "column").contains(w))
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

/// 色分けに使える列の名（値の種類が 60 まで。keys の列は除く）
pub fn few_cols(fs: &Value, keys: &Value) -> Vec<String> {
    let keys = arr(keys);
    let ok = |f: &&Value| few(f) && !truthy(&f["error"]) && !keys.contains(&f["column"]);
    arr(fs).iter().filter(ok).map(|f| s(f, "column").to_string()).collect()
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
    if let Some(x) = lot_opts(c, key) {
        return Some(x);
    }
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

/// ロットの流れの選ぶ欄（キーを足す・縦の軸・色分け・見出し）
fn lot_opts(c: &Compose, key: &str) -> Option<(Vec<Opt>, String)> {
    if !is_lot(&c.p) {
        return None;
    }
    let o = &c.p["ops"];
    let have = keys(&c.p);
    let one = |k: &str, n: &str| (k.to_string(), n.to_string(), false, None);
    let fs = || c.all_fields().iter().filter(|f| !truthy(&f["error"])).filter(|f| !have.iter().any(|h| h == s(f, "column")));
    let col = |f: &Value| one(s(f, "column"), s(f, "column"));
    Some(match key {
        "key" => {
            let mut v = vec![one("", if have.is_empty() { "＋ キーの列を選ぶ" } else { "＋ 組み合わせる列" })];
            v.extend(fs().filter(|f| keyable(f)).map(col));
            (v, String::new())
        }
        "lane" => {
            let cur = if s(o, "lane") == "egroup" { s(o, "laneSet") } else { "" };
            let mut sets: Vec<&str> = c.eg_sets.iter().map(|x| s(x, "name")).filter(|n| !n.is_empty()).collect();
            if !cur.is_empty() && !sets.contains(&cur) {
                sets.push(cur);
            }
            let mut v = vec![one("", "設備ごと")];
            v.extend(sets.into_iter().map(|n| one(n, &format!("設備グループ「{n}」ごと"))));
            (v, cur.into())
        }
        "color" => {
            let mut v = match have.as_slice() {
                [k, _, ..] => vec![one("", &format!("{k}ごと（最初のキー）")), one("@lot", "ロットごと")],
                _ => vec![one("", "ロットごと")],
            };
            v.extend([one("@step", "工程ごと"), one("@lt", LT_NAME)]);
            v.extend(fs().filter(|f| few(f)).map(col));
            (v, s(o, "color").into())
        }
        "label" => {
            let own = have.last().map_or("ロット番号".to_string(), |k| format!("{k}（キーの最後の列）"));
            let mut v = vec![one("", &own)];
            v.extend(fs().filter(|f| !truthy(&f["numeric"])).map(col));
            (v, s(o, "label").into())
        }
        _ => return None,
    })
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
pub fn vm(c: &Compose, ans: Option<&Value>, merged: bool) -> Option<Ops> {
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
    let first = mine(&c.p, ans).and_then(|a| match arr(&a["lots"]).first() {
        Some(l) => arr(&l["steps"]).first(),
        None => arr(&a["equips"]).iter().find_map(|e| arr(&e["ops"]).first()),
    });
    if let Some(o) = first {
        let to = o[1].as_str().filter(|t| !t.is_empty()).map(md).unwrap_or_else(|| "（終了なし）".into());
        end.push(Ctl::Hint(format!("読めた例: {} → {to}", md(o[0].as_str().unwrap_or("")))));
    }
    let start = vec![sel("de-ostart")];
    if is_abc(&c.p) {
        return Some(abc_vm(c, ans, start, end, &sel));
    }
    if is_lot(&c.p) {
        return Some(lot_vm(c, ans, start, end, &sel, merged));
    }
    Some(Ops {
        rows: vec![("作業開始", start), ("作業終了", end), ("色分け", vec![sel("de-ocolor"), Ctl::Word("棒の字"), sel("de-olabel")])],
        parts: vec![],
        split: None,
        hint: HINT.into(),
    })
}

/// 選びの札（いまの選び cur に印）
fn segs(name: &'static str, list: &[(&'static str, &'static str)], cur: &str) -> Ctl {
    Ctl::Segs(name, list.iter().map(|(k, t)| (*k, *t, *k == cur)).collect())
}

/// ロットの流れの行: キー（何で 1 ロットを見分けるか）→ 作業の区間 → 出すロット → 並び → 軸 → 色・見出し
fn lot_vm(c: &Compose, ans: Option<&Value>, start: Vec<Ctl>, end: Vec<Ctl>, sel: &dyn Fn(&'static str) -> Ctl, merged: bool) -> Ops {
    let o = &c.p["ops"];
    let have = keys(&c.p);
    let mut key = vec![if have.is_empty() {
        let auto = mine(&c.p, ans).and_then(|a| a["keys"][0].as_str()).filter(|k| !k.is_empty());
        Ctl::Auto(auto.unwrap_or("ロット番号").into())
    } else {
        Ctl::Chips("de-key", have.clone())
    }];
    if have.len() < MAX_CLS && opts(c, "de-okey", ans).is_some_and(|x| x.0.len() > 1) {
        key.push(sel("de-okey"));
    }
    key.push(if have.len() > 1 {
        Ctl::Hint(format!("{} つの列の値の組で 1 ロット（最初の列でまとめて見せます）", have.len()))
    } else {
        Ctl::Warn("1 つの列だけでは、一周したロット番号を取り違えることがあります。鋳造番号などを組み合わせると確かです")
    });
    let seg = |name, k: &str, list: &[(&'static str, &'static str)]| vec![segs(name, list, s(o, k))];
    // 表し方で下の行が変わるので、先に決める
    let mut rows = vec![
        ("表し方", seg("de-oview", "view", &[("", "流れの図"), ("steps", "選んだロットの工程表")])),
        ("キー", key),
        ("作業開始", start),
        ("作業終了", end),
        ("対象", seg("de-olots", "pick", &[("", "期間に動いた"), ("first", "期間に始まった"), ("last", "期間に終わった")])),
    ];
    let split = Some(rows.len());
    let steps = s(o, "view") == "steps";
    // 工程表は 1 本のロットの表なので、図の描き方は出さない
    if !steps {
        let hinted = |mut v: Vec<Ctl>, t: &str| {
            v.push(Ctl::Hint(t.into()));
            v
        };
        let order = seg("de-oorder", "order", &[("", "始まった順"), ("lead", "LT の長い順"), ("key", "キーの順")]);
        rows.push(("出す順", hinted(order, if s(o, "fit") == "all" { "↑↓ で選ぶ順" } else { "多くて出し切れないとき" })));
        rows.push(("多いとき", seg("de-ofit", "fit", &[("", "前から描く"), ("all", "スクロールで全部")])));
        rows.push(("横の軸", seg("de-oaxis", "axis", &[("", "時刻"), ("elapsed", "経過時間")])));
        let none = !c.eg_sets.iter().any(|x| !s(x, "name").is_empty());
        let lane = vec![sel("de-olane")];
        rows.push(("縦の軸", if none { hinted(lane, "設備グループはマスタ管理で作れます") } else { lane }));
        let merge = seg("de-omerge", "merge", &[("", "広げる"), ("eq", "まとめる")]);
        let elapsed = s(o, "axis") == "elapsed";
        let hint = match (elapsed, s(o, "merge")) {
            (true, _) => Some("横の軸が時刻のときに効きます"),
            // 組みが「広げる」でも、低いパネルはまとめた形で始まる（図と設定が食い違って見えないように、いまの形を言う）
            (false, "") if merged => Some("いまは低いのでまとめて表示中"),
            _ => None,
        };
        rows.push(("同じ時刻", if let Some(t) = hint { hinted(merge, t) } else { merge }));
        rows.push(("待ちの線", seg("de-othread", "thread", &[("", "直線"), ("curve", "滑らか")])));
        // パネルの「色 ▾」で替えて見ている間は、組みの色と、当てると残ることを添える
        let from = c.color_from.as_deref().filter(|f| *f != s(o, "color"));
        let color = vec![sel("de-ocolor")];
        rows.push((
            "色分け",
            if let Some(f) = from {
                let had = keys(&c.p);
                let name = match (f, had.as_slice()) {
                    ("", [k, _, ..]) => format!("{k}ごと"),
                    ("", _) => "ロットごと".into(),
                    (f, _) => super::lotflow::face::color_name(f, ""),
                };
                hinted(color, &format!("パネルの「色 ▾」で替えて見ている色です（組みは「{name}」）。当てると組みに残ります"))
            } else {
                color
            },
        ));
        rows.push(("棒の名", vec![sel("de-olabel")]));
    }
    let parts = LOT_PARTS.into_iter().filter(|_| !steps).collect();
    Ops { rows, parts, split, hint: if steps { LOT_STEPS_HINT } else { LOT_HINT }.into() }
}

/// ABC 分析の行: 何で分けるか（品種）→ 作業の区間 → 量 → 換算 → 段の線 → 全設備の時間 → 出す項目 → 係数の期間
fn abc_vm(c: &Compose, ans: Option<&Value>, start: Vec<Ctl>, end: Vec<Ctl>, sel: &dyn Fn(&'static str) -> Ctl) -> Ops {
    let o = &c.p["ops"];
    let have = cls(&c.p);
    let mut kinds = vec![];
    if !have.is_empty() {
        kinds.push(Ctl::Chips("de-cls", have.clone()));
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
        parts: vec![],
        split: None,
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
    let keep = up_to_max(xs);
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

/// 品種・キーの列の札: 前へ（left）・外す
pub fn move_cls(p: &mut Value, i: usize, left: bool) {
    let mut xs = if is_lot(p) { keys(p) } else { cls(p) };
    if i >= xs.len() || (left && i == 0) {
        return;
    }
    if left {
        xs.swap(i - 1, i);
    } else {
        xs.remove(i);
    }
    if is_lot(p) {
        set_keys(p, xs);
    } else {
        set_cls(p, xs);
    }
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
        // 列の札［キー］などの印と分ける名前（組みの鍵は pick）
        "de-olots" => set(p, "de-opick", v),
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
        "de-ocls" | "de-oqcol" | "de-okey" if v.is_empty() => return,
        "de-okey" => {
            let mut xs = keys(p);
            xs.push(v.into());
            return set_keys(p, xs);
        }
        "de-olane" => {
            let o = ops_mut(p);
            if v.is_empty() {
                o.remove("lane");
                o.remove("laneSet");
            } else {
                o.insert("lane".into(), json!("egroup"));
                o.insert("laneSet".into(), json!(v));
            }
            return;
        }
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

/// カラムの欄の札［色］・［品種］・［キー］を押した（もう一度押すと外す）。→ 知らせ（品種・キーの列が上限のとき）
pub fn pick(p: &mut Value, col: &str) -> Option<String> {
    let lot = is_lot(p);
    if lot || is_abc(p) {
        let mut xs = if lot { keys(p) } else { cls(p) };
        match xs.iter().position(|x| x == col) {
            Some(i) => {
                xs.remove(i);
            }
            None if xs.len() >= MAX_CLS => return Some(format!("{}の列は {MAX_CLS} つまでです", if lot { "キー" } else { "品種" })),

            None => xs.push(col.into()),
        }
        if lot {
            set_keys(p, xs);
        } else {
            set_cls(p, xs);
        }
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
    let lot = is_lot(&c.p);
    let (word, used, pick) = if lot {
        ("キー", keys(&c.p), LOT_PICK)
    } else if is_abc(&c.p) {
        ("品種", cls(&c.p), ABC_PICK)
    } else {
        ("色", vec![s(&c.p["ops"], "color").to_string()], PICK_HINT)
    };
    let usable = |f: &Value| if lot { keyable(f) } else { pickable(f) };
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
        word: Some(word),
    };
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
    let mut rows: Vec<FRow> = all.iter().filter(|f| usable(f)).map(|f| row(f, kinds(f), Some(on(f)))).collect();
    rows.extend(all.iter().filter(|f| !usable(f) && truthy(&f["calc"]) && own(f)).map(|f| {
        let sub = format!("{}作業開始・作業終了などに使えます", if truthy(&f["date"]) { "日付 · " } else { "" });
        row(f, sub, None)
    }));
    Fields::Rows { rows, fx: Some(FxHead { n: 0, bad: 0, folded: false }), fx_at: 0, raw_at: None, hint: pick.into() }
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
        assert_eq!(vm(&c, Some(&ans), false).unwrap().rows[1].1[1], Ctl::Hint("読めた例: 10/02 07:10 → （終了なし）".into()));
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
        c.p["visual"] = json!("bar");
        assert!(vm(&c, None, false).is_none());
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
        let o = vm(&c, None, false).unwrap();
        assert_eq!(o.rows.last().unwrap().1[1], Ctl::PeriodRange);
        set_ref_kind(&mut c.p, "", "");
        set(&mut c.p, "de-obase", "avg");
        assert_eq!(c.p["ops"], json!({"cls": ["板厚", "区分", "a", "b"], "lims": [70]}));
        let bases = opts(&c, "de-obase", Some(&json!({"kind": "abc", "all": {"items": [{"key": "A1"}, {"key": ""}]}}))).unwrap();
        assert_eq!(bases.0.last().unwrap().1, "品種「A1」＝ 1.00");
    }

    /// ロットの流れのキー: 押した順に 4 つまで・← で前へ・× で外す・同じ列は 1 つ。色分け・見出しの選びの名前はキーに付いて来る
    #[test]
    fn lot_keys_and_choices() {
        let mut c = gantt();
        c.p = json!({"visual": "lotgantt", "source": "work", "ops": {}});
        let names = |c: &Compose, n: &str| opts(c, n, None).unwrap().0.into_iter().map(|o| o.1).collect::<Vec<_>>();
        assert_eq!(names(&c, "de-okey")[0], "＋ キーの列を選ぶ");
        assert!(!names(&c, "de-okey").contains(&"作業開始日時".to_string()), "日時の列はキーにしない");
        set(&mut c.p, "de-okey", "区分");
        set(&mut c.p, "de-okey", "板厚");
        set(&mut c.p, "de-okey", "板厚");
        assert_eq!(keys(&c.p), ["区分", "板厚"]);
        move_cls(&mut c.p, 1, true);
        assert_eq!(keys(&c.p), ["板厚", "区分"]);
        assert_eq!(names(&c, "de-ocolor")[..2], ["板厚ごと（最初のキー）", "ロットごと"]);
        assert_eq!(names(&c, "de-olabel")[0], "区分（キーの最後の列）");
        assert_eq!(pick(&mut c.p, "a"), None);
        assert_eq!(pick(&mut c.p, "b"), None);
        assert_eq!(pick(&mut c.p, "c").as_deref(), Some("キーの列は 4 つまでです"));
        set(&mut c.p, "de-olane", "ライン別");
        assert_eq!((&c.p["ops"]["lane"], &c.p["ops"]["laneSet"]), (&json!("egroup"), &json!("ライン別")));
        assert_eq!(names(&c, "de-olane").last().unwrap(), "設備グループ「ライン別」ごと", "消えたグループも黙って外さない");
        set(&mut c.p, "de-olane", "");
        for col in ["板厚", "区分", "a", "b"] {
            pick(&mut c.p, col);
        }
        assert_eq!(c.p["ops"], json!({}), "全部外すと組む前の形に戻る");
    }
}

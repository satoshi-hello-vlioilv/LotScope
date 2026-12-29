//! 一覧の絞り込み（段 G3-3）: 列の値と条件で絞る・表ごとの覚え・「いつも適用（固定）」の条件。
//!
//! 条件の形は今の画面と同じ {column, op, value, key?}（計算列の値は tuple_in）。覚えは tpa.lotlist.active.v1 の表ごとの並びで、
//! 固定の条件（tpa.lotlist.presets.v1 の always）は覚えに書かず、表を開くたびに入れる。

use super::vfilter::{self as vf, Val};
use serde_json::{json, Map, Value};

pub const ACTIVE: &str = "tpa.lotlist.active.v1";
pub const PRESETS: &str = "tpa.lotlist.presets.v1";

pub fn locked(f: &Value) -> bool {
    f["locked"] == true
}

pub fn same(a: &Value, b: &Value) -> bool {
    ["column", "op", "value"].iter().all(|k| a[*k] == b[*k])
}

/// 覚える・送る形（固定の印を外す）。
pub fn plain(f: &Value) -> Value {
    let mut f = f.clone();
    if let Some(m) = f.as_object_mut() {
        m.remove("locked");
    }
    f
}

/// この表に効かせる条件: 覚えと、いつも適用する条件（覚えと同じ物は、覚えの所のまま固定にする）。
pub fn kept(active: &Value, presets: &Value, table: &str) -> Vec<Value> {
    let mut out: Vec<Value> = active[table].as_array().into_iter().flatten().map(plain).collect();
    let always = presets.as_array().into_iter().flatten().filter(|p| p["table"] == table && p["always"] == true);
    for f in always.flat_map(|p| p["filters"].as_array().into_iter().flatten()) {
        let i = out.iter().position(|x| same(x, f)).unwrap_or_else(|| {
            out.push(plain(f));
            out.len() - 1
        });
        out[i]["locked"] = json!(true);
    }
    out
}

/// 覚えに書く形（固定の条件は書かない。無ければその表の項を消す）。
pub fn keep(active: &Value, table: &str, fs: &[Value]) -> Value {
    let mut m: Map<String, Value> = active.as_object().cloned().unwrap_or_default();
    let mine: Vec<Value> = fs.iter().filter(|f| !locked(f)).map(plain).collect();
    if mine.is_empty() {
        m.remove(table);
    } else {
        m.insert(table.to_string(), Value::Array(mine));
    }
    Value::Object(m)
}

/// 問い合わせに載せる字（無ければ空）。but … 数えるときに外す列（その列の値の候補は、自分の条件を除いて数える）。
pub fn sent(fs: &[Value], but: &str) -> String {
    let all: Vec<Value> = fs.iter().filter(|f| f["column"] != but).map(plain).collect();
    if all.is_empty() {
        String::new()
    } else {
        Value::Array(all).to_string()
    }
}

/// その列の、自分で決めた条件（固定の物は除く）。
pub fn of(fs: &[Value], column: &str) -> Vec<Value> {
    fs.iter().filter(|f| f["column"] == column && !locked(f)).cloned().collect()
}

/// その列の条件を入れ替える（固定の物は残し、新しい物は後ろへ）。
pub fn replaced(fs: &[Value], column: &str, add: Vec<Value>) -> Vec<Value> {
    fs.iter().filter(|f| f["column"] != column || locked(f)).cloned().chain(add).collect()
}

/// 列の名を除いた条件の字（「= CR1・DL2 ほか 1」「≧ 5000」）。
pub fn words(f: &Value) -> String {
    let all = vf::cond_label(f);
    all.strip_prefix(f["column"].as_str().unwrap_or("")).unwrap_or(&all).trim().to_string()
}

/// 見出しの下の段に出す字（固定の条件は、条件の並びに出る）。
pub fn short(fs: &[Value], column: &str) -> String {
    of(fs, column).iter().map(words).collect::<Vec<_>>().join("・")
}

/// その列に効いている固定の条件の字。
pub fn fixed(fs: &[Value], column: &str) -> String {
    fs.iter().filter(|f| f["column"] == column && locked(f)).map(words).collect::<Vec<_>>().join("・")
}

/// 見出しの下の段に入り切らないときの短い字（長い順の候補: 「3 種類」「3種」。条件は「条件 2」「条件2」・1 つなら「条件」）。
pub fn brief(fs: &[Value], column: &str) -> [String; 2] {
    let mine = of(fs, column);
    let kinds = match mine.as_slice() {
        [f] if f["op"] == "in" => serde_json::from_str::<Vec<Value>>(f["value"].as_str().unwrap_or("[]")).map_or(0, |v| v.len()),
        [f] if f["op"] == "tuple_in" => f["names"].as_array().map_or(0, Vec::len),
        _ => 0,
    };
    match (kinds, mine.len()) {
        (0, 1) => ["条件".into(), "条件".into()],
        (0, n) => [format!("条件 {n}"), format!("条件{n}")],
        (n, _) => [format!("{n} 種類"), format!("{n}種")],
    }
}

/// 値を何でまとめて数えるか（列の書式が値を丸めて見せるときは、同じ丸め方で。時刻まで見せる書式・書式なしは元の値のまま）。
pub fn round_key(format: &Value) -> String {
    match format["kind"].as_str() {
        Some("number") => {
            let d = &format["decimals"];
            let n = d.as_f64().or_else(|| d.as_str().filter(|t| !t.is_empty()).map(|t| t.trim().parse().unwrap_or(0.)));
            n.map_or(String::new(), |n| format!("round:{}", n.clamp(0., 10.)))
        }
        Some("datetime") => {
            // '…' の中は字のまま（書式の印ではない）
            let p = format["pattern"].as_str().filter(|p| !p.is_empty()).unwrap_or("yyyy/MM/dd");
            let t: String = p.split('\'').step_by(2).collect();
            if t.contains(['H', 'h', 'm', 's']) || t.contains("tt") {
                String::new()
            } else {
                [('d', "date"), ('M', "month"), ('y', "year")].iter().find(|x| t.contains(x.0)).map_or("", |x| x.1).to_string()
            }
        }
        _ => String::new(),
    }
}

/// 値の候補の答え（/api/lotlist/slicer）と、多くて途中までか。
pub fn values_of(d: &Value) -> (Vec<Val>, bool) {
    let one = |x: &Value| {
        let v = x["value"].as_str().unwrap_or("").to_string();
        Val { label: v.clone(), value: v, count: x["count"].as_i64() }
    };
    (d["values"].as_array().into_iter().flatten().map(one).collect(), d["truncated"] == true)
}

/// 計算列の値の並び。
pub fn made_values(c: &super::made::Combos) -> (Vec<Val>, bool) {
    (c.vals.iter().map(|v| Val { value: v.value.clone(), label: v.value.clone(), count: Some(v.count) }).collect(), c.cut)
}

/// 条件の並びの 1 つ（列の見出し・条件の字・固定か）。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Chip {
    pub column: String,
    pub label: String,
    pub words: String,
    pub locked: bool,
}

pub fn chips(fs: &[Value], label: impl Fn(&str) -> String) -> Vec<Chip> {
    let one = |f: &Value| {
        let column = f["column"].as_str().unwrap_or("").to_string();
        Chip { label: label(&column), words: words(f), locked: locked(f), column }
    };
    fs.iter().map(one).collect()
}

/// 段に収まる札の数（widths は札の幅。gap は札の間）。
pub fn fit(widths: &[f32], gap: f32, room: f32) -> usize {
    let mut x = -gap;
    widths
        .iter()
        .take_while(|w| {
            x += gap + **w;
            x <= room
        })
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eq(c: &str, v: &str) -> Value {
        json!({"column": c, "op": "eq", "value": v})
    }

    #[test]
    fn always_on_conditions_come_back_and_are_not_kept() {
        let presets = json!([
            {"table": "仕掛", "always": true, "filters": [eq("設備", "CR1"), eq("調質", "O")]},
            {"table": "仕掛", "always": false, "filters": [eq("合金", "A")]},
            {"table": "別", "always": true, "filters": [eq("客先", "B")]}]);
        let fs = kept(&json!({"仕掛": [eq("調質", "O"), eq("重量", "1")]}), &presets, "仕掛");
        let see: Vec<_> = fs.iter().map(|f| (f["column"].as_str().unwrap(), locked(f))).collect();
        assert_eq!(see, [("調質", true), ("重量", false), ("設備", true)]);
        assert_eq!(keep(&json!({"別": [1]}), "仕掛", &fs), json!({"別": [1], "仕掛": [eq("重量", "1")]}));
        assert_eq!(keep(&json!({"仕掛": [eq("重量", "1")]}), "仕掛", &fs[..1]), json!({}), "残す物が無ければ項を消す");
        assert!(!sent(&fs, "").contains("locked") && !sent(&fs, "重量").contains("重量"));
        assert_eq!(sent(&[], ""), "");
    }

    #[test]
    fn changing_one_column_leaves_the_rest() {
        let mut lock = eq("設備", "CR1");
        lock["locked"] = json!(true);
        let fs = [lock.clone(), eq("設備", "DL2"), eq("重量", "1")];
        assert_eq!(of(&fs, "設備"), [eq("設備", "DL2")]);
        assert_eq!((short(&fs, "設備").as_str(), fixed(&fs, "設備").as_str(), fixed(&fs, "重量").as_str()), ("= DL2", "= CR1", ""));
        let many = [json!({"column": "a", "op": "in", "value": "[\"x\",\"y\",\"z\"]"}), eq("b", "1"), eq("b", "2")];
        assert_eq!((brief(&many, "a"), brief(&many, "b")), (["3 種類".into(), "3種".into()], ["条件 2".into(), "条件2".into()]));
        assert_eq!(replaced(&fs, "設備", vec![eq("設備", "LS3")]), [lock, eq("重量", "1"), eq("設備", "LS3")]);
        let c = &chips(&fs, |c| format!("〔{c}〕"))[0];
        assert_eq!((c.label.as_str(), c.words.as_str(), c.locked), ("〔設備〕", "= CR1", true));
    }

    #[test]
    fn values_are_counted_as_they_are_shown() {
        let k = |v: Value| round_key(&v);
        assert_eq!(k(Value::Null), "");
        assert_eq!(
            (k(json!({"kind": "number", "decimals": ""})), k(json!({"kind": "number", "decimals": "2"}))),
            ("".into(), "round:2".into())
        );
        assert_eq!(k(json!({"kind": "number", "decimals": 0})), "round:0");
        let d = |p: &str| k(json!({"kind": "datetime", "pattern": p}));
        assert_eq!((d("yyyy/MM/dd"), d("yyyy/MM"), d("yyyy年"), d("")), ("date".into(), "month".into(), "year".into(), "date".into()));
        assert_eq!(d("yyyy/MM/dd HH"), "", "時だけを見せる書式も、日にまとめない");
        assert_eq!((d("MM/dd HH:mm"), d("yyyy'd'")), ("".into(), "year".into()), "時刻まで見せる書式は元の値・引用の中は印でない");
    }

    #[test]
    fn chips_stop_before_they_spill() {
        assert_eq!(fit(&[100., 100., 100.], 10., 210.), 2);
        assert_eq!(fit(&[100., 100.], 10., 209.), 1);
        assert_eq!((fit(&[], 10., 0.), fit(&[50.], 10., 40.)), (0, 0));
    }
}

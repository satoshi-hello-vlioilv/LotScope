//! パネルのスライサー（今の画面の dashboard-panels.js の slicer）: 行の段 1 つ目の値ごとに、件数と量の棒を持つ札を縦に並べる。
//! 札はパネルの高さに広げ（28〜56）、入らなければ幅がある時だけ 2 列、それでも入らなければ中で送る。

use super::fmt;
use super::slice;
use serde::Serialize;
use serde_json::{json, Map, Value};

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Card {
    pub value: String,
    pub label: String,
    pub num: String,
    /// 量の棒の長さ（いちばん多い値を 100）
    pub pct: f32,
    pub on: bool,
    /// ほかの値を選んでいる
    pub out: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Spanel {
    pub cards: Vec<Card>,
    /// 選んだ数（0 はすべて）
    pub picked: usize,
    pub cols: usize,
    pub h: f32,
    pub foot: String,
}

/// 頭（字 20）と間・下の知らせの分（今の画面の 26 と 22）と、札の間
const HEAD: f32 = 26.;
const FOOT: f32 = 22.;
pub const GAP: f32 = 6.;
const CARD_H: (f32, f32) = (28., 56.);
const TWO_COLS: f32 = 420.;

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

fn arr(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or(&[])
}

/// 選びの効く先（同じデータの、スライサーに従うパネルの数）と、データの名前。
pub fn reach(p: &Value, panels: &[Value], srcs: &[Value]) -> (usize, String) {
    let src = s(p, "source");
    let n = panels
        .iter()
        .filter(|x| x["id"] != p["id"] && !slice::truthy(&x["noslice"]) && slice::parts(x).iter().any(|o| s(o, "source") == src))
        .count();
    let name = srcs.iter().find(|x| s(x, "key") == src).map(|x| s(x, "name")).unwrap_or("");
    (n, name.to_string())
}

/// 答えから札を作る。picked は選んだ値・hits は reach。
pub fn spanel(d: &Value, picked: &Value, (hits, src): &(usize, String), w: f32, h: f32) -> Spanel {
    let lab = &d["labels"][0];
    let count = |k: &str| {
        arr(&d["cells"])
            .iter()
            .find(|c| arr(&c["r"]).len() == 1 && c["r"][0].as_str() == Some(k))
            .and_then(|c| c["v"][0].as_f64())
            .unwrap_or(0.)
    };
    let name = |k: &str| lab[k].as_str().map(str::to_string).unwrap_or_else(|| k.to_string());
    let mut items: Vec<(String, String, f64)> = arr(&d["orders"][0])
        .iter()
        .filter_map(Value::as_str)
        .map(|k| match k {
            "" => (String::new(), "（空欄）".into(), count(k)),
            _ => (k.strip_prefix('$').map(str::to_string).unwrap_or_else(|| name(k)), name(k), count(k)),
        })
        .collect();
    // 多い順（自分の選びでは数が変わらないので、押しても並びが動かない）。空欄は最後
    items.sort_by(|a, b| {
        a.0.is_empty().cmp(&b.0.is_empty()).then_with(|| b.2.total_cmp(&a.2)).then_with(|| super::lotflow::natural(&a.1, &b.1))
    });
    let on: Vec<&str> = arr(picked).iter().filter_map(Value::as_str).collect();
    let max = items.iter().map(|x| x.2).fold(1., f64::max);
    let room = h - HEAD - FOOT;
    let tall = |rows: usize| ((room - GAP * (rows as f32 - 1.)) / rows as f32).floor();
    let n = items.len().max(1);
    let (mut cols, mut ch) = (1, tall(n));
    if ch < CARD_H.0 && w >= TWO_COLS {
        (cols, ch) = (2, tall(n.div_ceil(2)));
    }
    Spanel {
        cards: items
            .into_iter()
            .map(|(value, label, v)| {
                let is = on.contains(&value.as_str());
                let pct = (v / max * 100. + 0.5).floor() as f32;
                Card { num: fmt::num(v), pct, on: is, out: !on.is_empty() && !is, value, label }
            })
            .collect(),
        picked: on.len(),
        cols,
        h: ch.clamp(CARD_H.0, CARD_H.1),
        foot: if *hits > 0 {
            format!("同じデータ（{src}）の {hits} 枚のパネルに効きます")
        } else {
            "同じデータのパネルがありません（効く先がありません）".into()
        },
    }
}

impl Spanel {
    /// 頭の字: （選んだ数・残り）。選んでいなければ数は空。
    pub fn head(&self) -> (String, String) {
        let n = self.cards.len();
        if self.picked > 0 {
            (self.picked.to_string(), format!(" / {n} を選んでいます"))
        } else {
            (String::new(), format!("すべて（{n}）"))
        }
    }
}

/// 値の札を押した後の覚え（v が None は選びを外す。今の画面の data-db-spv・data-db-spclear と setPick）。
pub fn press(memo: &Value, id: &str, panel: &str, v: Option<&str>) -> Value {
    let mut mine: Map<String, Value> = memo["pick"][id].as_object().cloned().unwrap_or_default();
    let mut cur: Vec<Value> = mine.get(panel).map(arr).unwrap_or(&[]).to_vec();
    match v {
        None => cur.clear(),
        Some(v) if cur.iter().any(|x| x == v) => cur.retain(|x| x != v),
        Some(v) => cur.push(json!(v)),
    }
    if cur.is_empty() {
        mine.remove(panel);
    } else {
        mine.insert(panel.to_string(), Value::Array(cur));
    }
    slice::put(memo, "pick", id, (!mine.is_empty()).then_some(Value::Object(mine)))
}

/// 値の札にする列（種類の少ない字の列〈2〜30 種類〉から。無ければ設備。どちらも無ければ空）。f は /api/dashboard/fields の答え。
pub fn first_column(f: &Value) -> String {
    let kinds = |x: &Value| x["kinds"].as_i64().unwrap_or(0);
    let mut few: Vec<&Value> = arr(&f["fields"])
        .iter()
        .filter(|x| !slice::truthy(&x["numeric"]) && !slice::truthy(&x["date"]) && (2..=30).contains(&kinds(x)))
        .collect();
    few.sort_by_key(|x| kinds(x));
    match few.first() {
        Some(x) => s(x, "column").to_string(),
        None if arr(&f["special"]).iter().any(|x| s(x, "column") == "@equip") => "@equip".into(),
        None => String::new(),
    }
}

/// 足した後の知らせ。
pub fn added(col: &str) -> String {
    match col {
        "" => "スライサーのパネルを足しました。行の段（値の札にする列）を選んでください".into(),
        c => {
            let c = if c == "@equip" { "設備" } else { c };
            format!("スライサーのパネルを足しました（「{c}」の値の札）。行の段で列を替えられます")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(n: usize) -> Value {
        let keys: Vec<String> = (0..n).map(|i| format!("$v{i}")).collect();
        let labels: Map<String, Value> = keys.iter().map(|k| (k.clone(), json!(k[1..]))).collect();
        let cells: Vec<Value> = keys.iter().enumerate().map(|(i, k)| json!({"r": [k], "c": [], "v": [(i + 1) * 1000]})).collect();
        json!({"orders": [keys], "labels": [labels], "cells": cells})
    }

    /// 多い順・空欄は最後・選んでいない札は薄い形・頭と下の字
    #[test]
    fn cards_order_and_words() {
        let mut d = answer(3);
        d["orders"][0].as_array_mut().unwrap().insert(0, json!(""));
        d["cells"].as_array_mut().unwrap().push(json!({"r": [""], "c": [], "v": [9000]}));
        let v = spanel(&d, &json!(["v1"]), &(2, "仕掛".into()), 200., 400.);
        let got: Vec<(&str, &str, f32, bool, bool)> =
            v.cards.iter().map(|c| (c.label.as_str(), c.num.as_str(), c.pct, c.on, c.out)).collect();
        assert_eq!(
            got,
            [
                ("v2", "3,000", 33., false, true),
                ("v1", "2,000", 22., true, false),
                ("v0", "1,000", 11., false, true),
                ("（空欄）", "9,000", 100., false, true)
            ]
        );
        assert_eq!(v.head(), ("1".into(), " / 4 を選んでいます".into()));
        assert_eq!(v.foot, "同じデータ（仕掛）の 2 枚のパネルに効きます");
        assert_eq!(spanel(&d, &Value::Null, &(0, String::new()), 200., 400.).head(), (String::new(), "すべて（4）".into()));
    }

    /// 高さに広げる → 28 を切ると幅があれば 2 列 → それでも足りなければ 28 のまま送る
    #[test]
    fn cards_fill_then_split() {
        let at = |n, w, h| {
            let v = spanel(&answer(n), &Value::Null, &(1, String::new()), w, h);
            (v.cols, v.h)
        };
        assert_eq!(at(3, 300., 400.), (1, 56.));
        assert_eq!(at(6, 300., 280.), (1, 33.));
        assert_eq!(at(10, 300., 280.), (1, 28.), "狭ければ 1 列で送る");
        assert_eq!(at(10, 500., 280.), (2, 41.));
        assert_eq!(at(30, 500., 280.), (2, 28.));
    }

    #[test]
    fn press_toggles_and_forgets_empty() {
        let a = press(&json!({"id": 1}), "b:s", "p1", Some("A"));
        let b = press(&a, "b:s", "p1", Some("B"));
        assert_eq!(b["pick"]["b:s"]["p1"], json!(["A", "B"]));
        let c = press(&b, "b:s", "p1", Some("A"));
        assert_eq!(c["pick"]["b:s"]["p1"], json!(["B"]));
        assert_eq!(press(&c, "b:s", "p1", None)["pick"], json!({}));
    }

    #[test]
    fn picks_a_column_with_few_kinds() {
        let f = json!({"special": [{"column": "@equip"}], "fields": [
            {"column": "数", "numeric": true, "kinds": 3}, {"column": "日", "date": true, "kinds": 3}, {"column": "多", "kinds": 31},
            {"column": "品種", "kinds": 9}, {"column": "区分", "kinds": 4}]});
        assert_eq!(first_column(&f), "区分");
        assert_eq!(first_column(&json!({"special": [{"column": "@equip"}], "fields": []})), "@equip");
        assert_eq!(first_column(&Value::Null), "");
        assert!(added("@equip").contains("「設備」") && added("").contains("選んでください"));
    }

    /// 効く先: 同じデータの、スライサーに従うパネル（合わせた表はまとまりのどれか）
    #[test]
    fn reach_counts_the_same_source() {
        let ps = [
            json!({"id": "s", "source": "a"}),
            json!({"id": "x", "source": "a"}),
            json!({"id": "y", "source": "a", "noslice": true}),
            json!({"id": "z", "source": "b"}),
            json!({"id": "b", "visual": "board", "groups": [{"source": "b"}, {"source": "a"}]}),
        ];
        assert_eq!(reach(&ps[0], &ps, &[json!({"key": "a", "name": "実績"})]), (2, "実績".into()));
    }
}

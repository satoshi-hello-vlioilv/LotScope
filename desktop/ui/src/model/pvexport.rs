//! 集計表を Excel に出す（段 G4-3。今の画面の lotlist-pivot.js の exportXlsx）: 「集計」のシートに表の全部（小計・総計つき・値は数のまま）、
//! 「出力の条件」のシートに、何をどう数えたか・どの絞り込みで出したかを残す。

use super::compose::meas_label;
use super::fmt::num;
use super::pivot::month_name;
use super::ptable;
use super::xlsx::{words, Sheet};
use serde_json::{json, Value};

fn arr(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or(&[])
}

/// 出す物（いまの組み方と、表示名に替えた答え）。
pub struct Job {
    pub p: Value,
    pub d: Value,
    /// 一覧の側の条件（表・検索・絞り込み・スライサー）
    pub conds: Vec<[String; 2]>,
}

impl Job {
    /// Excel のシート（when は出力した日時）。
    pub fn sheets(self, when: String) -> Vec<Sheet> {
        let Self { p, d, conds } = self;
        let (head, body) = ptable::values(&p, &d);
        // 桁を決めた値の列は、その桁の表示形式で書く（値は丸めない）
        let ms = arr(&d["measures"]);
        let names = arr(&d["dims"]["rows"]).len().max(1);
        let decs: Vec<Option<u32>> = ms.iter().map(|m| m["dec"].as_u64().map(|n| n as u32)).collect();
        let digits = (0..head.len()).map(|i| i.checked_sub(names).and_then(|i| *decs.get(i % ms.len().max(1))?)).collect();
        let dims = |k: &str| arr(&d["dims"][k]).iter().map(|x| ptable::dim_name(x, &p)).collect::<Vec<_>>().join(" ＞ ");
        let vals = ms.iter().map(meas_label).collect::<Vec<_>>().join("・");
        let cols = Some(dims("cols")).filter(|c| !c.is_empty()).unwrap_or("（列なし）".into());
        let mut out = vec![
            ["集計".into(), format!("{}ごとに、{cols}別の{vals}", dims("rows"))],
            ["数えた行".into(), format!("{} 行", num(d["count"].as_f64().unwrap_or(0.)))],
        ];
        if let Some(m) = d["month"].as_str().filter(|m| !m.is_empty()) {
            out.push(["月".into(), format!("{}だけ", month_name(m))]);
        }
        // 種類が多くて切った表は、Excel を見る人にも分かるようにする
        for (k, n, most) in [("rows", "行", "2,000"), ("cols", "列", "120")] {
            if let Some(all) = d["truncated"][k].as_f64().filter(|x| *x > 0.) {
                out.push([format!("出していない{n}"), format!("{n}は {} 種類のうち先頭 {most} 種類だけ", num(all))]);
            }
        }
        out.extend(conds);
        out.push(["出力した日時".into(), when]);
        let rows = std::iter::once(head.into_iter().map(|t| json!(t)).collect()).chain(body).collect();
        vec![Sheet { name: "集計".into(), rows, head: true, tints: Vec::new(), digits }, words("出力の条件", out)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 表の全部が数のまま入り、小計・総計・桁・切った知らせも残る。
    #[test]
    fn the_whole_table_goes_out_as_numbers() {
        let c = |r: &[&str], v: Value| json!({"r": r, "c": [], "v": [1, v]});
        let d = json!({"dims": {"rows": [{"column": "設備", "part": ""}, {"column": "直", "part": ""}], "cols": []}, "count": 1234, "month": "2026-10",
            "measures": [{"agg": "count"}, {"agg": "avg", "column": "厚さ", "dec": 2}], "orders": [["A"], ["1直", "2直"]], "truncated": {"rows": 2100},
            "cells": [c(&["A", "1直"], json!(1.23456)), c(&["A", "2直"], Value::Null), c(&["A"], json!(1.5)), c(&[], json!(1.5))]});
        let job = Job {
            p: json!({"visual": "none", "list": true, "body": {"sub": true, "grand": true}, "fmt": {}}),
            d,
            conds: vec![["表".into(), "T".into()]],
        };
        let s = job.sheets("2026/10/02 08:00".into());
        assert_eq!(s[0].rows[0], ["設備", "直", "件数", "厚さの平均"].map(|t| json!(t)));
        assert_eq!(s[0].rows[1], [json!("A"), json!("1直"), json!(1), json!(1.23456)]);
        assert_eq!(s[0].rows[2][3], Value::Null);
        assert_eq!(s[0].rows[3][..2], [json!("A"), json!("小計")]);
        assert_eq!(s[0].rows[4][..2], [json!("総計"), json!("")]);
        assert_eq!(s[0].digits, [None, None, None, Some(2)]);
        let has = |t: &str| s[1].rows.iter().any(|r| r.iter().any(|c| c.as_str().is_some_and(|c| c.contains(t))));
        assert!(
            has("設備 ＞ 直ごとに、（列なし）別の件数・厚さの平均") && has("1,234 行") && has("2026年10月だけ") && has("2,100 種類"),
            "{:?}",
            s[1].rows
        );
    }
}

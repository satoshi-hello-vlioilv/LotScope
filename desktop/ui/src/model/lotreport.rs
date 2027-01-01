//! 取込の結果の 1 行（段 G6-1）。今の画面の static/js/lotdsp-url.js の LotDspReport.report と、app.js の paintImportReport・note と同じ字。
//!
//! 出すのは「✓ ロット n工程」と、気にすべきことだけの印と件数（⚠ 取り込まなかった行・◌ 未実績・⇄ 読み替え）。中身は畳み、押すと開く。

use super::fmttab::num_text;
use serde_json::Value;

/// 行の調子（読んでいる最中・読めた・気にすべきことがある）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    Busy,
    #[default]
    Ok,
    Warn,
}

/// 印（字・件数・調子・指を置いたときの言葉）。
#[derive(Clone, Debug, PartialEq)]
pub struct Chip {
    pub icon: &'static str,
    pub n: usize,
    pub kind: Mark,
    pub tip: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Warn,
    Plan,
    Alias,
}

/// 検索欄の下の 1 行。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Note {
    pub tone: Tone,
    pub lot: String,
    pub text: String,
    pub chips: Vec<Chip>,
    /// 開くと出す中身（⚠ の行か・字）
    pub details: Vec<(bool, String)>,
    pub tip: String,
}

fn t(v: &Value) -> String {
    v.as_str().map_or_else(|| num_text(v), str::to_string)
}

fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

/// 「№11 CR1」（設備名が空なら番号だけ）。
fn name(x: &Value) -> String {
    let (no, e) = (t(&x["no"]), t(&x["equipment"]));
    if e.is_empty() {
        format!("№{no}")
    } else {
        format!("№{no} {e}")
    }
}

/// 取込の結果の 1 行。via は読んだ道の言葉、hm は時刻。
pub fn note(rep: &Value, via: &str, hm: &str) -> Note {
    let (skipped, warnings) = (list(&rep["skipped"]), list(&rep["warnings"]));
    let (planned, renamed) = (list(&rep["planned"]), list(&rep["renamed"]));
    let why = |x: &Value| Some(t(&x["reason"])).filter(|r| !r.is_empty()).unwrap_or_else(|| "理由なし".into());
    let mut reasons: Vec<String> = Vec::new();
    for x in skipped {
        if !reasons.contains(&why(x)) {
            reasons.push(why(x));
        }
    }
    let join = |l: Vec<String>| l.join("、");
    let mut details: Vec<(bool, String)> = reasons
        .iter()
        .map(|r| {
            let xs = join(skipped.iter().filter(|x| why(x) == *r).map(name).collect());
            let fix = if r.contains("設備マスタに無い") {
                "。要るならマスタ管理で設備を足して取り込み直す"
            } else {
                ""
            };
            (true, format!("⚠ 取り込まなかった行（{r}）: {xs}{fix}"))
        })
        .collect();
    details.extend(warnings.iter().map(|w| (true, format!("⚠ {}", t(w)))));
    if !planned.is_empty() {
        details.push((false, format!("◌ 未実績（設計の設備名だけ）: {}", join(planned.iter().map(name).collect()))));
    }
    if !renamed.is_empty() {
        let l = renamed.iter().map(|x| format!("№{} {}→{}", t(&x["no"]), t(&x["from"]), t(&x["to"]))).collect();
        details.push((false, format!("⇄ 読み替え: {}", join(l))));
    }
    let warn = skipped.len() + warnings.len();
    let chips = [
        ("⚠", warn, Mark::Warn, "取り込まなかった行・注意（開くと中身）"),
        ("◌", planned.len(), Mark::Plan, "未実績（設計の設備名だけ入れた行）"),
        ("⇄", renamed.len(), Mark::Alias, "同一工程として読み替えた設備（設備マスタの「同一工程」）"),
    ];
    let source = Some(t(&rep["source"])).filter(|s| !s.is_empty()).unwrap_or_else(|| "LotDsp 進度情報".into());
    Note {
        tone: if warn > 0 { Tone::Warn } else { Tone::Ok },
        lot: t(&rep["lot_no"]),
        text: format!("{}工程", list(&rep["imported"]).len()),
        chips: chips.into_iter().filter(|c| c.1 > 0).map(|(icon, n, kind, tip)| Chip { icon, n, kind, tip }).collect(),
        details,
        tip: format!(
            "{source}（{via}・{hm}）・実績 {} 行・巻出し方向は初期値「{}」（違う工程は表で直す）",
            t(&rep["actual_rows"]),
            t(&rep["default_unwind"])
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// 取り込まなかった行は理由ごとに 1 行。設備マスタに無い行にだけ、足し方を添える。
    #[test]
    fn skipped_rows_are_told_by_reason() {
        let rep = json!({"lot_no": "L7", "imported": [1, 2], "actual_rows": 2, "default_unwind": "上",
            "skipped": [{"no": 3, "equipment": "XX", "reason": "設備マスタに無い"}, {"no": 4, "equipment": "", "reason": "設備名が空"}, {"no": 5, "equipment": "YY", "reason": "設備マスタに無い"}],
            "planned": [{"no": 9, "equipment": "KEN"}], "renamed": [{"no": 1, "from": "A", "to": "B"}]});
        let n = note(&rep, "貼り付け", "09:12");
        assert_eq!((n.tone, n.text.as_str(), n.chips.iter().map(|c| c.n).collect::<Vec<_>>()), (Tone::Warn, "2工程", vec![3, 1, 1]));
        assert_eq!(n.details[0].1, "⚠ 取り込まなかった行（設備マスタに無い）: №3 XX、№5 YY。要るならマスタ管理で設備を足して取り込み直す");
        assert_eq!(n.details[1].1, "⚠ 取り込まなかった行（設備名が空）: №4");
        assert_eq!(n.details[3].1, "⇄ 読み替え: №1 A→B");
        assert!(n.tip.starts_with("LotDsp 進度情報（貼り付け・09:12）・実績 2 行"), "{}", n.tip);
        assert_eq!(note(&json!({"imported": []}), "", "").tone, Tone::Ok);
    }
}

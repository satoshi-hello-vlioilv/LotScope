//! ロット番号の横の虫眼鏡: LotDsp（ロット問い合わせ）を、そのロットを指定して開く URL と、開いた後の知らせ。
//! 今の画面の lotdsp-url.js・app.js の openLotDsp と同じ（linkkey ＝ 7 字のロット番号＋空白 3 つ＋ 7 字の鋳造番号）。

use super::tabs::memo;
use crate::api::enc;
use lotscope_core::lotdsp::rules::site_base;
use serde_json::{json, Value};

/// 開くタブ（進度情報）の番号と名前。
const TAB: (&str, &str) = ("1", "進度情報");
/// 鋳造番号の列の名（先に見つかった方）。
const CASTS: [&str; 2] = ["鋳造番号", "CYNO"];
const FEATURES: &str = "tpa.lotlist.features.v1";

/// 指を置いたときの言葉。
pub fn tip(lot: &str) -> String {
    format!("LotDsp（ロット問い合わせ）の「{}」で「{lot}」を開きます（取り込まず、画面も移りません）", TAB.1)
}

/// 虫眼鏡を出すか（覚え。はじめは出す）。
pub fn on(ui_state: &Value) -> bool {
    memo(ui_state, FEATURES)["lens"] != false
}

/// 出す・出さないの覚えに書く名前と値（ほかの機能の覚えは残す）。
pub fn keep(ui_state: &Value, on: bool) -> (&'static str, Value) {
    let mut all = memo(ui_state, FEATURES).as_object().cloned().unwrap_or_default();
    all.insert("lens".into(), json!(on));
    (FEATURES, all.into())
}

/// この行の鋳造番号（列が無ければ空）。
pub fn cast(names: &[String], row: &Value) -> String {
    let name = CASTS.iter().find(|c| names.iter().any(|n| n == *c));
    match name.map(|c| &row[*c]) {
        Some(Value::String(t)) => t.clone(),
        None | Some(Value::Null) => String::new(),
        Some(v) => v.to_string(),
    }
}

/// LotDsp の場所（設定していなければ Err に訳）。
pub fn site(config: &Value) -> Result<String, String> {
    match site_base(config["lotdsp_url"].as_str().unwrap_or("")) {
        s if s.is_empty() => Err("LotDsp の場所が設定されていません（マスタ管理の「データ元」の「そのほかの接続」）".into()),
        s => Ok(s),
    }
}

/// 開く URL と知らせ（開けなければ Err に訳）。
pub fn open(config: &Value, lot: &str, cast: &str) -> Result<(String, String), String> {
    let site = site(config)?;
    let field = |t: &str| format!("{:<7}", t.chars().take(7).collect::<String>());
    let url = format!("{site}/#/lotdsp?linkkey={}&tab={}", enc(&format!("{}   {}", field(lot), field(cast))), TAB.0);
    let casting = if cast.is_empty() { " ".into() } else { format!("（鋳造番号 {cast}）") };
    Ok((url, format!("LotDsp で {lot}{casting}を開き、番号を写しました")))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// URL は今の画面（lotdsp-url.js）と同じ: 7 字にそろえた 2 つの番号・場所の # から後ろと末尾の / は捨てる・場所が無ければ開かない
    #[test]
    fn the_url_is_the_one_the_web_opens() {
        let url = |site: &str, lot: &str, cast: &str| open(&json!({"lotdsp_url": site}), lot, cast);
        let want = "http://h/LotDspWeb/#/lotdsp?linkkey=L7150C0%20%20%20J82G25A&tab=1";
        for site in ["http://h/LotDspWeb/", " http://h/LotDspWeb", "http://h/LotDspWeb/#/lotdsp"] {
            assert_eq!(url(site, "L7150C0X9", "J82G25A77").map(|x| x.0).as_deref(), Ok(want));
        }
        let (short, said) = url("http://h", "L71", "").unwrap();
        assert_eq!(short, "http://h/#/lotdsp?linkkey=L71%20%20%20%20%20%20%20%20%20%20%20%20%20%20&tab=1");
        assert_eq!(said, "LotDsp で L71 を開き、番号を写しました");
        assert!(url("http://h", "L71", "J8").unwrap().1.contains("L71（鋳造番号 J8）"));
        assert!(url(" ", "L71", "").unwrap_err().contains("場所が設定されていません"));
    }

    /// 鋳造番号は列の名で探し、無ければ空。出す・出さないの覚えは、ほかの機能の覚えを消さない
    #[test]
    fn casting_number_and_the_switch() {
        let names = |xs: &[&str]| xs.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let row = json!({"CYNO": "J1", "鋳造番号": "J2"});
        assert_eq!(cast(&names(&["CYNO", "鋳造番号"]), &row), "J2");
        assert_eq!(cast(&names(&["CYNO"]), &row), "J1");
        assert_eq!(cast(&names(&["LOTNO"]), &row), "");
        assert_eq!(cast(&names(&["CYNO"]), &json!({"CYNO": 12})), "12");
        assert!(on(&json!({})));
        let st = json!({"keys": {FEATURES: "{\"card\":false}"}});
        let (k, v) = keep(&st, false);
        assert_eq!(v, json!({"card": false, "lens": false}));
        assert!(!on(&json!({"keys": {k: v.to_string()}})));
    }
}

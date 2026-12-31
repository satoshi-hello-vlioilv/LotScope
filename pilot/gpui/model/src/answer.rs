//! 窓（desktop/src/lotflow.rs）が返すロットの流れの答えの形。画面（dashboard-ops.js の lotgantt）が読む所だけを持つ。

use serde::Deserialize;
use serde_json::Value;

#[derive(Debug, Clone, Deserialize)]
pub struct Equip {
    pub name: String,
    #[serde(default)]
    pub lots: usize,
    pub avg: Option<f64>,
    pub wait: Option<f64>,
}

/// 1 つの工程: [作業開始, 作業終了|null, 設備の番号, 見出しの値, 色分けの値, 作業中なら "r", 終了の記録が無いわけ]
#[derive(Debug, Clone)]
pub struct Step {
    pub start: f64,
    pub end: Option<f64>,
    pub start_text: String,
    pub end_text: String,
    pub eq: usize,
    pub label: String,
    pub color: String,
    pub run: bool,
    pub why: String,
}

#[derive(Debug, Clone)]
pub struct Lot {
    pub key: String,
    pub parts: Vec<String>,
    pub start: f64,
    pub state: String,
    pub lead: Option<f64>,
    pub busy: f64,
    pub wait: Option<f64>,
    pub steps: Vec<Step>,
    pub split: bool,
}

#[derive(Debug, Clone)]
pub struct Answer {
    pub now: f64,
    pub keys: Vec<String>,
    pub route: Vec<usize>,
    pub equips: Vec<Equip>,
    pub lots: Vec<Lot>,
    pub count: usize,
}

/// "YYYY-MM-DD HH:MM:SS" → ミリ秒（壁の時計のまま。画面の Date と同じく、時・日・曜日はこの値から出す）
pub fn ms(s: &str) -> Option<f64> {
    let b = s.as_bytes();
    if b.len() < 10 {
        return None;
    }
    let num = |a: usize, n: usize| -> Option<i64> { s.get(a..a + n)?.parse().ok() };
    let (y, mo, d) = (num(0, 4)?, num(5, 2)?, num(8, 2)?);
    let (h, mi, se) = if b.len() >= 19 {
        (num(11, 2)?, num(14, 2)?, num(17, 2)?)
    } else {
        (0, 0, 0)
    };
    Some(((days_from_civil(y, mo, d) * 86400 + h * 3600 + mi * 60 + se) * 1000) as f64)
}

/// 暦の日 → 1970-01-01 からの日数（Howard Hinnant の式）
pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// ミリ秒 → (年, 月, 日, 時, 分, 曜日 0=日)
pub fn civil(t: f64) -> (i64, i64, i64, i64, i64, usize) {
    let secs = (t / 1000.0).floor() as i64;
    let days = secs.div_euclid(86400);
    let rem = secs.rem_euclid(86400);
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    let wd = (days + 4).rem_euclid(7) as usize;
    (y, m, d, rem / 3600, rem % 3600 / 60, wd)
}

fn s_of(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        x => x.to_string(),
    }
}

impl Answer {
    pub fn from_json(text: &str) -> Result<Answer, String> {
        let v: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let equips: Vec<Equip> =
            serde_json::from_value(v["equips"].clone()).map_err(|e| e.to_string())?;
        let keys = v["keys"]
            .as_array()
            .map(|a| a.iter().map(s_of).collect())
            .unwrap_or_default();
        let route = v["route"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_u64().map(|n| n as usize))
                    .collect()
            })
            .unwrap_or_default();
        let lots: Vec<Lot> = v["lots"]
            .as_array()
            .map(|a| a.iter().map(lot_of).collect())
            .unwrap_or_default();
        let count = v["count"]
            .as_u64()
            .map(|n| n as usize)
            .unwrap_or(lots.len());
        Ok(Answer {
            now: ms(&s_of(&v["now"])).unwrap_or(f64::NAN),
            keys,
            route,
            equips,
            lots,
            count,
        })
    }
}

fn lot_of(l: &Value) -> Lot {
    let steps = l["steps"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|s| {
                    let st = s_of(&s[0]);
                    let et = s_of(&s[1]);
                    Step {
                        start: ms(&st).unwrap_or(f64::NAN),
                        end: if et.is_empty() { None } else { ms(&et) },
                        start_text: st,
                        end_text: et,
                        eq: s[2].as_u64().unwrap_or(0) as usize,
                        label: s_of(&s[3]),
                        color: s_of(&s[4]),
                        run: s[5] == "r",
                        why: s_of(&s[6]),
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    let key = s_of(&l["key"]);
    let parts = l["parts"]
        .as_array()
        .map(|a| a.iter().map(s_of).collect())
        .unwrap_or_else(|| vec![key.clone()]);
    Lot {
        start: ms(&s_of(&l["start"])).unwrap_or(f64::NAN),
        key,
        parts,
        state: s_of(&l["state"]),
        lead: l["lead"].as_f64(),
        busy: l["busy"].as_f64().unwrap_or(0.0),
        wait: l["wait"].as_f64(),
        steps,
        split: l["split"].as_bool().unwrap_or(false),
    }
}

//! ダッシュボードの問い合わせの試験の共通（tests/dash_parity.rs・ops_parity.rs と、Parquet の作業実績で同じ答えを見る tests/parquet_dash.rs）
use serde_json::{json, Value};

/// 窓と焼いた答えで同じになるはずの所だけにする（写しの時刻・かかった時間を外す）
pub fn strip(v: &mut Value) {
    match v {
        Value::Object(o) => {
            o.remove("timing");
            // 写している途中の済んだバイト・速さ・残り秒は、問い合わせた時に写しの糸がどこまで進んでいたかで決まる（版 3.111.0。
            // Windows の CI で、窓だけが写しの途中の bytes を持つ形が出た）。数え方そのものは dashboard::tests の
            // copying_is_counted_within_one_data_source が決まった数で確かめるので、ここでは何台写したか（done・total・name）だけを比べる
            if let Some(Value::Object(c)) = o.get_mut("copy") {
                for k in ["bytes", "rate", "leftSec"] {
                    c.remove(k);
                }
            }
            if let Some(Value::Array(ms)) = o.get_mut("mirrors") {
                for m in ms.iter_mut() {
                    *m = super::mirror_part(m);
                }
            }
            o.values_mut().for_each(strip);
        }
        Value::Array(a) => a.iter_mut().for_each(strip),
        _ => {}
    }
}

/// 窓へ送る本文の字そのもの（焼いた時と同じ字。鍵は送った順。版 3.83.0。読み直した serde の値は鍵を字の順に並べ直すので使わない）
pub fn sent(c: &Value) -> Vec<u8> {
    match c["raw"].as_str() {
        Some(t) => t.as_bytes().to_vec(),
        None => serde_json::to_vec(&json!({"panel": c["panel"]})).unwrap(),
    }
}

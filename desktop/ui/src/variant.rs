//! 案の口（版 3.156.0。段 G1）。今の画面の改良の道具（ui-variants.mjs）は CSS と DOM の組み替えで案を再現するが、GPUI の画面には
//! 効かない。GPUI では、画面が読む値（寸法・色・見せ方の選び）を名前で引く口を作り、案の値の JSON をここに渡して現物を撮る
//! （撮影の道具 examples/shoot.rs の --variant）。値が無ければ今の値（def）を使うので、案を渡さない窓は今のまま。
//!
//! 案の JSON: {"name": "案の名前", "knobs": {"dash.gap": 10, "dash.flags": "top", ...}}。名前は「画面.何」（引く所が増えたら program/docs/GPUI_PLAN.md の表に足す）。

use gpui::{App, Global};
use serde_json::Value;
use std::path::Path;

#[derive(Clone, Debug, Default)]
pub struct Variant {
    pub name: String,
    pub knobs: serde_json::Map<String, Value>,
}

impl Global for Variant {}

impl Variant {
    pub fn read(path: &Path) -> Result<Self, String> {
        let t = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::parse(&t)
    }

    pub fn parse(t: &str) -> Result<Self, String> {
        let v: Value = serde_json::from_str(t).map_err(|e| e.to_string())?;
        let knobs = v["knobs"].as_object().cloned().ok_or("knobs（名前 → 値）がありません")?;
        Ok(Self { name: v["name"].as_str().unwrap_or("").to_string(), knobs })
    }
}

/// 案の値（数）。案が無い・その名前が無ければ def。
pub fn num(cx: &App, name: &str, def: f32) -> f32 {
    cx.try_global::<Variant>().and_then(|v| v.knobs.get(name)).and_then(Value::as_f64).map(|n| n as f32).unwrap_or(def)
}

/// 案の値（字）。
pub fn text<'a>(cx: &'a App, name: &str, def: &'a str) -> &'a str {
    cx.try_global::<Variant>().and_then(|v| v.knobs.get(name)).and_then(Value::as_str).unwrap_or(def)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_knobs_and_rejects_bad_files() {
        let v = Variant::parse(r#"{"name": "A", "knobs": {"dash.gap": 12, "dash.flags": "top"}}"#).unwrap();
        assert_eq!((v.name.as_str(), v.knobs["dash.gap"].as_f64()), ("A", Some(12.)));
        assert!(Variant::parse(r#"{"name": "A"}"#).is_err());
        assert!(Variant::parse("{").is_err());
    }
}

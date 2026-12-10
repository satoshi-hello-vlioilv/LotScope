//! 計算列の式（src/formula.rs）が、画面の式（program/app/static/js/list-formula.js）と同じ答えを出すか（評価関数。版 3.59.0）。
//!
//! 画面の答えは事例表（program/tests/fixtures/formula_cases.json。前の版の道具が node で作った）に焼き付けてあり、
//! 表を読むだけで突き合わせる（版 3.119.0 から表は凍った答え。作り直す道具は消した）。
//! 答え（数・字・空）と、その字（String(値)）と、読めない式の理由が全部合えば通る（壊れた正規表現の理由の後半は仕組みの言葉なので前半だけ）。

use lotscope_core::formula::{check, js_num_text, text_of, Formula, Tables, V};
use serde_json::Value;

const CASES: &str = include_str!("../../program/tests/fixtures/formula_cases.json");
const RE_HEAD: &str = "の正規表現として読めません: ";

/// 事例表の字（{"utf16": [単位]} は片割れのサロゲートを含む字）→ UTF-16 の単位
fn units(v: &Value) -> Option<Vec<u16>> {
    match v {
        Value::String(s) => Some(s.encode_utf16().collect()),
        Value::Object(o) => o.get("utf16")?.as_array().map(|a| a.iter().map(|x| x.as_u64().unwrap_or(0) as u16).collect()),
        _ => None,
    }
}

fn row_value(v: &Value) -> V {
    match v {
        Value::Null => V::Null,
        Value::Number(n) => V::Num(n.as_f64().unwrap_or(f64::NAN)),
        Value::String(s) => V::text(s),
        other => V::text(&other.to_string()),
    }
}

/// Rust の答えが、画面の答え js と同じか（違えば理由）
fn differs(expr: &str, row: &serde_json::Map<String, Value>, js: &Value, tables: &Tables) -> Option<String> {
    let ok = js["ok"].as_bool().unwrap_or(false);
    match check(expr) {
        Err(e) => {
            if ok {
                return Some(format!("Rust は読めない（{}）が画面は読める", e.message()));
            }
            let want = units(&js["error"]).unwrap_or_default();
            let (want, got) = (String::from_utf16_lossy(&want), e.message());
            let same = want == got || (want.contains(RE_HEAD) && want.split(RE_HEAD).next() == got.split(RE_HEAD).next());
            (!same).then(|| format!("理由が違う: 画面「{want}」・Rust「{got}」"))
        }
        Ok(_) if !ok => Some(format!("画面は読めない（{}）が Rust は読める", js["error"])),
        Ok(_) => {
            let v = Formula::compile(expr).ok()?.run(&|c| row.get(c).map(row_value).unwrap_or(V::Null), tables);
            let text = text_of(&v).into_owned();
            let want_text = units(&js["text"]).unwrap_or_default();
            let same = match (&v, &js["value"]) {
                (V::Null, Value::Null) => true,
                (V::Num(f), Value::Number(n)) => *f == n.as_f64().unwrap_or(f64::NAN),
                (V::Num(f), Value::String(s)) if !f.is_finite() => *s == format!("#{}", js_num_text(*f)),
                (V::Str(s), w) => units(w).is_some_and(|w| w == s.to_vec()),
                _ => false,
            } && text == want_text;
            (!same).then(|| format!("答えが違う: 画面 {} ／ Rust {:?}（字「{}」）", js, v, String::from_utf16_lossy(&text)))
        }
    }
}

#[test]
fn rust_gives_the_same_answer_as_the_screen() {
    let d: Value = serde_json::from_str(CASES).expect("事例表を読めません");
    let tables = Tables::from_json(&d["tables"]);
    let cases = d["cases"].as_array().expect("cases");
    let empty = serde_json::Map::new();
    let bad: Vec<String> = cases
        .iter()
        .filter_map(|c| {
            let expr = c["expr"].as_str().unwrap_or("");
            let row = c["row"].as_object().unwrap_or(&empty);
            differs(expr, row, &c["js"], &tables).map(|why| format!("  {expr:?} 行 {}\n    {why}", c["row"]))
        })
        .collect();
    assert!(cases.len() > 3000, "事例が少なすぎる（{} 件）", cases.len());
    assert!(
        bad.is_empty(),
        "{} / {} 件が画面と食い違い。最初の 10 件:\n{}",
        bad.len(),
        cases.len(),
        bad.iter().take(10).cloned().collect::<Vec<_>>().join("\n")
    );
}

// ---- 変換表が自分を引き続ける式（版 3.152.1。セキュリティ確認で見つかった。共有の変換表を書ける人が、開いた窓を落とす・止められた）----

fn tables_of(j: Value) -> Tables {
    Tables::from_json(&j)
}

/// 別のスレッド（試験の既定と同じ 2 MiB の積み）で式を 1 回流し、制限時間までに戻るかを見る
fn run_within(expr: &str, tables: Tables, x: f64, secs: u64) -> Option<V> {
    let src = expr.to_string();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .stack_size(2 << 20)
        .spawn(move || {
            let f = Formula::compile(&src).expect("式が読めません");
            let v = f.run(&|c: &str| if c == "x" { V::Num(x) } else { V::Null }, &tables);
            let _ = tx.send(v);
        })
        .expect("スレッドを作れません");
    rx.recv_timeout(std::time::Duration::from_secs(secs)).ok()
}

#[test]
fn a_table_that_calls_itself_in_a_line_does_not_crash_the_window() {
    // 自分を 1 回ずつ引く（+1 を足しながら深くなる）。以前は 2 MiB の積みを使い切って窓が終わった
    let other = format!("=conv('A',[x]){}", "+1".repeat(300));
    let t = tables_of(serde_json::json!({"A": {"inputs": [{"name": "x", "type": "num"}], "rows": [], "other": other}}));
    assert!(run_within("conv('A',[x])", t, 1.0, 20).is_some(), "戻ってきません");
}

#[test]
fn a_table_that_calls_itself_twice_ends_quickly() {
    // 自分を 2 回ずつ引く。以前は 2 の 200 乗回の呼び出しで終わらなかった
    let t = tables_of(
        serde_json::json!({"A": {"inputs": [{"name": "x", "type": "num"}], "rows": [], "other": "=conv('A',[x])+conv('A',[x])"}}),
    );
    assert!(run_within("conv('A',[x])", t, 1.0, 20).is_some(), "20 秒で戻りません");
}

#[test]
fn two_tables_that_call_each_other_end_quickly() {
    let t = tables_of(serde_json::json!({
        "A": {"inputs": [{"name": "x", "type": "num"}], "rows": [], "other": "=conv('B',[x])+conv('B',[x])"},
        "B": {"inputs": [{"name": "x", "type": "num"}], "rows": [], "other": "=conv('A',[x])+conv('A',[x])"}
    }));
    assert!(run_within("conv('A',[x])", t, 1.0, 20).is_some(), "20 秒で戻りません");
}

#[test]
fn ordinary_nesting_of_tables_keeps_its_answer() {
    // 別の表を順に引く（A→B→C）と、数を 1 ずつ減らして自分を引く（5 回）は、これまでどおりの答え
    let t = tables_of(serde_json::json!({
        "A": {"inputs": [{"name": "x", "type": "num"}], "rows": [], "other": "=conv('B',[x])+1"},
        "B": {"inputs": [{"name": "x", "type": "num"}], "rows": [], "other": "=conv('C',[x])+10"},
        "C": {"inputs": [{"name": "x", "type": "num"}], "rows": [], "other": "=[x]*100"},
        "N": {"inputs": [{"name": "x", "type": "num"}],
              "rows": [{"when": {"x": [{"op": "eq", "v": ["0"]}]}, "out": "=0"}],
              "other": "=conv('N',[x]-1)+1"}
    }));
    assert!(matches!(run_within("conv('A',[x])", t.clone(), 2.0, 20), Some(V::Num(n)) if n == 211.0));
    assert!(matches!(run_within("conv('N',[x])", t, 5.0, 20), Some(V::Num(n)) if n == 5.0));
}

#[test]
fn a_very_long_chain_of_terms_gives_empty_instead_of_crashing() {
    // 式は 2000 字まで書ける。「+1」を 990 回ほどつなぐと 990 段になり、2 MiB の積みでは足りなかった
    let e = format!("[x]{}", "+1".repeat(990));
    assert!(matches!(run_within(&e, Tables::default(), 1.0, 20), Some(V::Null)), "深すぎる式は空になるはず");
    // 400 段までは今までどおり計算できる
    let e = format!("[x]{}", "+1".repeat(150));
    assert!(matches!(run_within(&e, Tables::default(), 1.0, 20), Some(V::Num(n)) if n == 151.0));
}

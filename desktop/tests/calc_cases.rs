//! 転写距離・ピッチ計算の、人が手で確かめた値の事例の表（program/tests/fixtures/calc_cases.json。版 3.116.0）を窓の calc::calculate が
//! 満たすか。焼いた表（tests/baked/calc.json。窓が自分の答えを焼いた物）とは別の、
//! bless が書き換えない第 2 の線。Python を呼ばない。

use lotscope_core::calc::{calculate, Masters};
use serde_json::{json, Map, Value};

fn rows(file: &str) -> Vec<Value> {
    let p = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("program").join("data").join(file);
    let v: Value = serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap();
    v.get("rows").cloned().unwrap_or(v).as_array().unwrap().clone()
}

/// 見本 L6183D0（前の版の試験 test_calculator の lot_l6183d0 と同じ）
fn lot_l6183d0(unwind: &str) -> Value {
    let rows: [(&str, f64, f64, f64, i64, i64, i64); 10] = [
        ("HOT", 7.0, 1200.0, 6214.0, 1, 0, 0),
        ("L-1", 3.6, 1200.0, 6214.0, 1, 0, 0),
        ("L-1", 2.2, 1200.0, 6214.0, 1, 0, 0),
        ("L-1", 1.3, 1200.0, 6214.0, 1, 0, 0),
        ("L-2", 0.8, 1200.0, 6149.7, 1, 0, 0),
        ("L-2", 0.508, 1200.0, 6031.9, 1, 0, 0),
        ("CAL", 0.505, 1200.0, 5854.9, 1, 0, 0),
        ("TLV", 0.505, 1179.8, 5511.5, 1, 85, 121),
        ("LS4", 0.505, 49.87, 5121.3, 69, 60, 68),
        ("KEN", 0.505, 49.9, 4935.0, 69, 0, 0),
    ];
    let ps: Vec<Value> = rows
        .iter()
        .enumerate()
        .map(|(i, (eq, t, w, kg, sp, f, b))| {
            json!({"no": i + 1, "equipment": eq, "unwind": unwind, "thickness": t, "width": w, "weight": kg, "design_split": sp,
                   "horizontal_split": 1, "vertical_split": 1, "off_front_m": f, "off_back_m": b})
        })
        .collect();
    json!({"lot_no": "L6183D0", "density": 2.73, "processes": ps})
}

fn lot_of(spec: &Value) -> Value {
    if let Some(rows) = spec["rows"].as_array() {
        let ps: Vec<Value> = rows
            .iter()
            .enumerate()
            .map(|(i, r)| {
                json!({"no": i + 1, "equipment": r[0], "unwind": "上", "thickness": r[1], "width": r[2], "weight": r[3], "design_split": 1,
                       "horizontal_split": 1, "vertical_split": 1, "off_front_m": 0, "off_back_m": r[4]})
            })
            .collect();
        return json!({"lot_no": "T", "density": 2.73, "processes": ps});
    }
    let mut lot = lot_l6183d0(spec["unwind"].as_str().unwrap_or("上"));
    for s in spec["set"].as_array().into_iter().flatten() {
        let p = lot["processes"][s[0].as_u64().unwrap() as usize].as_object_mut().unwrap();
        p.extend(s[1].as_object().unwrap().clone());
    }
    let o = lot.as_object_mut().unwrap();
    o.extend(spec["top"].as_object().cloned().unwrap_or_default());
    for k in spec["del"].as_array().into_iter().flatten() {
        o.remove(k.as_str().unwrap());
    }
    lot
}

fn inputs_of(case: &Value) -> Value {
    let mut i: Map<String, Value> =
        json!({"found_equipment": "8:TLV", "found_pitch_mm": 610, "soil_a_m": 1610.70, "soil_b_m": 1613.70, "tolerance_percent": 2})
            .as_object()
            .unwrap()
            .clone();
    i.extend(case["inputs"].as_object().cloned().unwrap_or_default());
    for k in case["inputsDel"].as_array().into_iter().flatten() {
        i.remove(k.as_str().unwrap());
    }
    Value::Object(i)
}

/// 道 → 値の並び（欄が無ければ None）と、並びを答える道か（[*]・[has=欄]）
fn walk<'a>(v: &'a Value, path: &str) -> (Vec<Option<&'a Value>>, bool) {
    let (mut cur, mut many) = (vec![Some(v)], false);
    for seg in path.split('.') {
        let (name, sel) = match seg.split_once('[') {
            Some((n, s)) => (n, Some(s.trim_end_matches(']'))),
            None => (seg, None),
        };
        let mut nxt = vec![];
        for c in cur {
            let x = c.and_then(|c| c.as_object()).and_then(|o| o.get(name));
            match (sel, x) {
                (None, _) | (_, None) => nxt.push(x),
                (Some("*"), Some(x)) => nxt.extend(x.as_array().unwrap().iter().map(Some)),
                (Some(s), Some(x)) if s.starts_with("has=") => {
                    nxt.extend(x.as_array().unwrap().iter().filter(|e| e.get(&s[4..]).is_some()).map(Some))
                }
                (Some(s), Some(x)) if s.starts_with("no=") => {
                    let n: i64 = s[3..].parse().unwrap();
                    nxt.extend(x.as_array().unwrap().iter().filter(|e| e["no"].as_i64() == Some(n)).map(Some))
                }
                (Some(s), Some(x)) => nxt.push(x.get(s.parse::<usize>().unwrap())),
            }
        }
        many = many || sel.is_some_and(|s| s == "*" || s.starts_with("has="));
        cur = nxt;
    }
    (cur, many)
}

/// Python の round(a - b, places) == 0
fn close(a: Option<&Value>, b: Option<&Value>, places: i32) -> bool {
    match (a.and_then(Value::as_f64), b.and_then(Value::as_f64)) {
        (Some(a), Some(b)) => a.is_finite() && ((a - b) * 10f64.powi(places)).round() == 0.0,
        _ => false,
    }
}

/// Python の ==（数は値で比べる: 610.0 == 610。真偽と数は分ける）
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(p, q)),
        _ => a == b,
    }
}

#[test]
fn the_window_satisfies_the_human_table() {
    let table: Value = serde_json::from_str(include_str!("../../program/tests/fixtures/calc_cases.json")).unwrap();
    let masters = Masters::new(rows("equipment_master.json"), rows("roll_master.json")).expect("同梱のマスタ");
    // os のある事例はその OS だけ（C の数学の部品の答えを最後の桁まで決める事例。べき乗のままを守る）
    let all = table["cases"].as_array().unwrap();
    assert!(all.iter().any(|c| c["os"] == "linux"), "べき乗のままを守る事例がある");
    let cases: Vec<&Value> = all.iter().filter(|c| c["os"].is_null() || c["os"] == std::env::consts::OS).collect();
    let results: Vec<(String, Value)> = cases
        .iter()
        .map(|c| {
            let name = c["name"].as_str().unwrap().to_string();
            let cfg = c.get("cfg").cloned().unwrap_or(json!({}));
            let r =
                calculate(&cfg, &masters, &lot_of(&c["lot"]), &inputs_of(c)).unwrap_or_else(|e| panic!("{name}: 窓が計算できない {e:?}"));
            // 画面へ返す字（NaN は null・大きな整数は桁のまま）にしてから比べる
            (name, serde_json::from_slice(&lotscope_core::held::reply_bytes(&r)).unwrap())
        })
        .collect();
    let of = |name: &str| &results.iter().find(|(n, _)| n == name).unwrap_or_else(|| panic!("事例 {name} が無い")).1;
    let (mut bad, mut n) = (vec![], 0);
    for c in &cases {
        let name = c["name"].as_str().unwrap();
        let res = of(name);
        for ch in c["checks"].as_array().unwrap() {
            n += 1;
            let (path, op) = (ch[0].as_str().unwrap(), ch[1].as_str().unwrap());
            let (got, many) = walk(res, path);
            let one = got.first().copied().flatten();
            let listed = Value::Array(got.iter().map(|x| x.cloned().unwrap_or(Value::Null)).collect());
            let ok = match op {
                "~" => close(one, Some(&ch[2]), 6),
                "!~" => !close(one, Some(&ch[2]), 3),
                "=" => same(if many { &listed } else { one.unwrap_or(&Value::Null) }, &ch[2]) && (many || one.is_some()),
                "!=" => one.is_some_and(|v| !same(v, &ch[2])),
                ">" => got.iter().all(|x| x.and_then(Value::as_f64).is_some_and(|v| v > ch[2].as_f64().unwrap())),
                "null" => one == Some(&Value::Null),
                "absent" => got.iter().all(Option::is_none),
                "~path" => close(one, walk(res, ch[2].as_str().unwrap()).0.first().copied().flatten(), 6),
                "~case" | "!=case" => {
                    let other = walk(of(ch[2].as_str().unwrap()), ch[3].as_str().unwrap()).0.first().copied().flatten();
                    if op == "~case" {
                        close(one, other, 6)
                    } else {
                        one != other
                    }
                }
                x => panic!("知らない比べ方 {x}"),
            };
            if !ok {
                bad.push(format!("{name}: {path} {op} {}: 窓 {listed}", Value::Array(ch.as_array().unwrap()[2..].to_vec())));
            }
        }
    }
    assert!(cases.len() >= 30 && n >= 90, "事例が少ない: {} 件・確かめ {n}", cases.len());
    assert!(bad.is_empty(), "{} 件の食い違い:\n{}", bad.len(), bad.join("\n"));
}

// ---------------------------------------------------------------- 巻姿と焼鈍（版 3.224.0）

fn masters_with(extra: &[Value]) -> Masters {
    let mut e = rows("equipment_master.json");
    e.extend(extra.iter().cloned());
    Masters::new(e, rows("roll_master.json")).unwrap()
}

/// コイルを立体で追う独立の答え（calc.rs の巻姿の表を使わない）。x: 操作側から見て右・y: 奥（DS）・z: 上。
/// コイルの外端が、上か下のどちらの側から・左右のどちらへ伸びているかと、元の OS の縁がどちらにあるかを持つ
#[derive(Clone, Copy)]
struct Coil {
    top: bool,
    dir: i32,
    os: i32,
}

/// 巻く: 板はラインの向きに入ってくるので、外端は来た側（ラインの逆）へ伸びる
fn wound(top: bool, line: i32, os: i32) -> Coil {
    Coil { top, dir: -line, os }
}

/// かける: 外端が（top の高さから）ラインの向きへ出る姿勢を、コイルの軸まわりの半回転（上下と左右が一緒に替わる）と、
/// 水平の 180° 回し（左右と OS/DS が一緒に替わる）の 4 通りから探す → 元の OS の縁の場所
fn mounted(c: Coil, top: bool, line: i32) -> i32 {
    let mut hit = vec![];
    for turn in [false, true] {
        for roll in [false, true] {
            let sign = |on: bool| if on { -1 } else { 1 };
            if (c.top != roll) == top && c.dir * sign(roll) * sign(turn) == line {
                hit.push(c.os * sign(turn));
            }
        }
    }
    assert_eq!(hit.len(), 1, "かけ方は 1 通りに決まる");
    hit[0]
}

#[test]
fn sides_follow_the_coil_in_space() {
    let ways: Vec<(&str, &str)> = ["上", "下"].iter().flat_map(|r| ["←", "→"].map(|l| (*r, l))).collect();
    let master: Vec<Value> = ways
        .iter()
        .enumerate()
        .map(|(i, (r, l))| json!({"id": 900 + i, "設備名": format!("W{i}"), "巻取方向": r, "ライン方向": l}))
        .collect();
    let m = masters_with(&master);
    let (mut n, mut turned) = (0, 0);
    // 4 通りの設備を 4 つ通る全部の順 × 巻出し上・下 × 途中の焼鈍の有無
    for code in 0..256usize {
        for unwind in ["上", "下"] {
            for an in [None, Some(1), Some(3)] {
                let route: Vec<usize> = (0..4).map(|k| code >> (2 * k) & 3).collect();
                let mut ps: Vec<Value> = vec![];
                let mut want = vec![];
                let mut coil: Option<Coil> = None;
                for (k, &w) in route.iter().enumerate() {
                    let p = |no: usize, eq: String| json!({"no": no, "equipment": eq, "unwind": unwind, "thickness": 0.5, "width": 1200, "weight": 6000});
                    if an == Some(k) {
                        ps.push(p(ps.len() + 1, "ANF".into()));
                        want.push(want.last().cloned().unwrap());
                    }
                    let (r, l) = (ways[w].0 == "上", if ways[w].1 == "→" { 1 } else { -1 });
                    let os = coil.map_or(-1, |c| mounted(c, unwind == "上", l));
                    ps.push(p(ps.len() + 1, format!("W{w}")));
                    want.push(json!((os > 0) as i64));
                    turned += coil.is_some_and(|c| c.os != os) as usize;
                    coil = Some(wound(r, l, os));
                }
                let lot = json!({"lot_no": "T", "density": 2.73, "processes": ps});
                let v = calculate(&json!({}), &m, &lot, &json!({"found_equipment": "1:W0", "found_pitch_mm": 610})).unwrap();
                let got: Vec<Value> = v["processes"].as_array().unwrap().iter().map(|p| p["side_state"].clone()).collect();
                assert_eq!(got, want, "{route:?} 巻出し {unwind} 焼鈍 {an:?}");
                n += 1;
            }
        }
    }
    assert_eq!(n, 1536);
    assert!(turned > 1000, "入れ替わる形も通る: {turned}");
}

#[test]
fn annealing_counts_as_no_machine() {
    // 見本のどこに焼鈍の行（前の工程と同じ寸法・同じ重さ）を 1 つか 2 つ入れても、ほかの工程の答えは同じビットの数のまま
    let m = masters_with(&[]);
    let inputs = json!({"found_equipment": "8:TLV", "found_pitch_mm": 610, "soil_a_m": 1610.7, "soil_b_m": 1613.7, "tolerance_percent": 2});
    for mode in ["adjacent", "found"] {
        let cfg = json!({"end_back_equipment": ["L-"], "trace_ratio": mode});
        let mut lot = lot_l6183d0("上");
        for p in lot["processes"].as_array_mut().unwrap() {
            // 冷延のオフ（自動のエンドバックも）が、焼鈍をまたいでも足されるか
            if p["equipment"].as_str().unwrap().starts_with("L-") {
                p["off_front_m"] = json!(12.5);
                p["off_back_m"] = Value::Null;
            }
        }
        let base = calculate(&cfg, &m, &lot, &inputs).unwrap();
        for at in 1..8usize {
            for many in [1, 2] {
                let mut l = lot.clone();
                let ps = l["processes"].as_array_mut().unwrap();
                let mut an = ps[at - 1].clone();
                // 番号は元の工程のまま（焼鈍は間に入るので、前の工程と同じ番号に見せず、小数は使えないので 0）
                an["no"] = json!(0);
                an["equipment"] = json!("ANF");
                an["off_front_m"] = json!(0);
                an["off_back_m"] = json!(0);
                for _ in 0..many {
                    ps.insert(at, an.clone());
                }
                let v = calculate(&cfg, &m, &l, &inputs).unwrap();
                let rest: Vec<&Value> = v["processes"].as_array().unwrap().iter().filter(|p| p["equipment"] != "ANF").collect();
                for (a, b) in base["processes"].as_array().unwrap().iter().zip(rest) {
                    for (k, x) in a.as_object().unwrap() {
                        // ピッチは下流の隣の行の径を使う別の列・trace は焼鈍をまたいだ印（an_skip）が違う
                        if k == "trace" {
                            for t in ["prev_pos_m", "ratio", "off_m", "off_side"] {
                                assert_eq!(x[t], b[k][t], "{mode} 焼鈍 {many} 行を {at} 番目の後: {} の trace.{t}", a["equipment"]);
                            }
                        } else {
                            assert_eq!(x, &b[k], "{mode} 焼鈍 {many} 行を {at} 番目の後: {} の {k}", a["equipment"]);
                        }
                    }
                }
            }
        }
    }
}

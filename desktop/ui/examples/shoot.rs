//! 画面の撮影（窓を出さずに描いて PNG にする。採点・見比べ・Web の画面との突き合わせに使う）。
//!
//!     cd desktop && cargo build --example ui_serve && cargo run -p lotscope-ui --example shoot -- <出力フォルダ> \
//!         [--sizes 1728x1152,1536x864,1280x720] [--states dash] [--variant 案.json] [--more 筋書きの並び.json]
//!
//! 場面は今の画面の撮影（program/tools/ui-harness.mjs）と同じ物（examples/common/scene.rs）。読み込みが済むまで（問い合わせが全部
//! 答え、写している間の引き直しも済むまで。上限 30 秒）待って撮り、時間切れ・失敗の答えがあれば終了コード 1。
//! 大きさは利用者の PC と同じ（2160×1440・125% → 論理 1728×1152 を 1.25 倍で描く）。撮った画像は `<状態>-<幅>x<高さ>.png`。
//! --variant は案の口（ls_ui::variant。案の値の JSON を画面に渡す。改良の案を GPUI の現物で撮る。program/docs/GPUI_PLAN.md）。
//! 状態 `act<n>`（段 G2）は、押す操作の筋書きの表 program/tests/fixtures/gpui_dash_acts.json の n 番目（1 から）の手順を押してから撮る
//! （本物の押下。examples/common/scene.rs の click）。筋書きに "flow": true がある物は、環境変数 TPA_UI_FLOW=1 で流す
//! （工程を流れるロットの場面）。どの状態も、撮る前に覚え（/api/ui-state）を空にする（前の状態の選びを持ち越さない）。

#[path = "common/scene.rs"]
mod scene;

use gpui::{px, size, HeadlessAppContext};
use std::path::PathBuf;
use std::sync::Arc;

fn parse_size(s: &str) -> Option<(f32, f32)> {
    let (w, h) = s.split_once('x')?;
    Some((w.parse().ok()?, h.parse().ok()?))
}

/// 撮る状態（ダッシュボード〈最初の画面〉と、押す操作の筋書き act<n>）。
const STATES: [&str; 1] = ["dash"];

/// 押す操作の筋書き（gpui_<画面>_acts.json の acts）。
fn acts(screen: &str) -> Vec<serde_json::Value> {
    let f = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../program/tests/fixtures/gpui_{screen}_acts.json"));
    let doc: serde_json::Value =
        serde_json::from_slice(&std::fs::read(f).expect("筋書きの表が読めません")).expect("筋書きの表が JSON ではありません");
    doc["acts"].as_array().cloned().unwrap_or_default()
}

/// 状態の手順（dash は無し・act<n> はダッシュボード、list<n> は一覧の筋書きの手順。知らない状態は None）。
fn steps_of(state: &str, [dash, list]: &[Vec<serde_json::Value>; 2]) -> Option<Vec<String>> {
    if STATES.contains(&state) {
        return Some(Vec::new());
    }
    let (acts, n) = match state.strip_prefix("list") {
        Some(n) => (list, n),
        None => (dash, state.strip_prefix("act")?),
    };
    let n: usize = n.parse().ok()?;
    let a = acts.get(n.checked_sub(1)?)?;
    Some(a["steps"].as_array()?.iter().filter_map(|s| s.as_str().map(str::to_string)).collect())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = PathBuf::from(args.get(1).cloned().unwrap_or_else(|| "shots".into()));
    let arg = |n: &str| args.iter().position(|a| a == n).and_then(|i| args.get(i + 1)).cloned();
    let sizes: Vec<(f32, f32)> =
        arg("--sizes").unwrap_or_else(|| "1728x1152,1536x864,1280x720".into()).split(',').filter_map(parse_size).collect();
    let states: Vec<String> = arg("--states").unwrap_or_else(|| STATES.join(",")).split(',').map(str::to_string).collect();
    let mut acts = [acts("dash"), acts("list")];
    // 表に無い手順も撮る（一覧の筋書きの後ろに足す: 状態 list<表の数＋n>）
    if let Some(f) = arg("--more") {
        let more: Vec<serde_json::Value> =
            serde_json::from_slice(&std::fs::read(f).expect("--more が読めません")).expect("JSON ではありません");
        println!("--more は list{} から", acts[1].len() + 1);
        acts[1].extend(more);
    }
    if let Some(bad) = states.iter().find(|s| steps_of(s, &acts).is_none()) {
        eprintln!("知らない状態です: {bad}（撮れる状態: {}・act1〜act{}・list1〜list{}）", STATES.join("・"), acts[0].len(), acts[1].len());
        std::process::exit(2);
    }
    let variant =
        arg("--variant").map(|p| ls_ui::variant::Variant::read(&PathBuf::from(p)).unwrap_or_else(|e| panic!("案を読めません: {e}")));
    std::fs::create_dir_all(&out).expect("出力フォルダを作れません");
    let sc = scene::Scene::start();
    let font = ls_ui::theme::ui_font();
    let mut failed = 0;
    // 大きさごとに全部の状態を撮る（書き込む筋書きと後片付けの筋書きの組が、場面のデータの上で続くように。vm_dump・Web の確かめと同じ順）
    for &(w, h) in &sizes {
        for state in &states {
            let steps = steps_of(state, &acts).unwrap_or_default();
            scene::reset_ui_state(sc.backend.as_ref());
            let steps = scene::before(&steps).expect("起こす前の手順");
            let ts = Arc::new(gpui_wgpu::CosmicTextSystem::new(&font));
            let mut cx = HeadlessAppContext::with_platform(ts, Arc::new(ls_ui::Assets), gpui_platform::current_headless_renderer);
            let (b, v, saves) = (sc.backend.clone(), variant.clone(), sc.out.clone());
            let win = cx
                .open_window(size(px(w), px(h)), move |window, cx| {
                    ls_ui::install(cx, b);
                    scene::save_to(cx, &saves);
                    if let Some(v) = v {
                        cx.set_global(v);
                    }
                    ls_ui::root_view(window, cx)
                })
                .expect("窓を作れません");
            cx.simulate_window_scale_factor_change(win.into(), 1.25);
            // 本物の窓は前にあって選ばれている（打つ欄の選んだ字・字の印は、選ばれた窓でだけ描く）。撮る窓も選ばれた形にする
            cx.update_window(win.into(), |_, window, _| window.activate_window()).expect("窓を選べません");
            let tag = format!("{state}-{}x{}", w as u32, h as u32);
            let mut errors = scene::settle(&mut cx);
            scene::look(&mut cx);
            for s in steps {
                if errors.is_empty() {
                    if let Err(e) = scene::click(&mut cx, win.into(), s) {
                        errors.push(format!("{s}: {e}"));
                    }
                }
            }
            if !errors.is_empty() {
                eprintln!("{tag}: {}", errors.join(" / "));
                failed += 1;
                continue;
            }
            scene::redraw(&mut cx, win.into());
            match cx.capture_screenshot(win.into()) {
                Ok(img) => {
                    let f = out.join(format!("{tag}.png"));
                    img.save(&f).expect("画像を書けません");
                    println!("{}", f.display());
                    // 画面が写した画像（クリップボード・置いたファイル。段 G3-8）も並べて置く
                    for (kind, png) in scene::pictures(&mut cx, &sc.out) {
                        std::fs::write(out.join(format!("{tag}-{kind}.png")), png).expect("画像を書けません");
                    }
                }
                Err(e) => {
                    eprintln!("{tag}: 撮れません: {e}");
                    failed += 1;
                }
            }
        }
    }
    drop(sc);
    if failed > 0 {
        std::process::exit(1);
    }
}

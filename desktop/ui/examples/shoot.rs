//! 画面の撮影（窓を出さずに描いて PNG にする。採点・見比べ・Web の画面との突き合わせに使う）。
//!
//!     cd desktop && cargo build --example ui_serve && cargo run -p lotscope-ui --example shoot -- <出力フォルダ> [--sizes 1728x1152,1536x864,1280x720]
//!
//! 場面は今の画面の撮影（program/tools/ui-harness.mjs）と同じ物: 場面の台本 program/tests/ui_window_scene.py が作業フォルダに
//! 品質データ 1500 行・作業実績 12 台・仕掛 1200 ロット・マスタを作り、窓の開発用サーバー（examples/ui_serve）に登録を書かせる。
//! この道具は同じ作業フォルダを自分の中身（lotscope_core の Lot）で開き、問い合わせを関数で呼ぶ（製品の GPUI の窓と同じ形。
//! GPUI が入れる serde_json の preserve_order は、中身が別の名の写し〈desktop/vendor/serde_json〉を使うので届かない。
//! 読み込みが済むまで〈問い合わせが全部答えるまで。上限 30 秒〉待って撮り、時間切れ・失敗の答えがあれば終了コード 1）。
//! 大きさは利用者の PC と同じ（2160×1440・125% → 論理 1728×1152 を 1.25 倍で描く）。撮った画像は `<場面>-<幅>x<高さ>.png`。

use gpui::{px, size, HeadlessAppContext};
use lotscope_core::bundle::Env;
use lotscope_core::shell::{self, Ctx, Reply, Req};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// 撮るときの答える係: 中身（Lot）の振り分け（開発用サーバーと同じ dev_route）。窓だけが答える /__desktop/* は 404。
struct ShootBackend {
    lot: Arc<lotscope_core::lot::Lot>,
    program: PathBuf,
    static_dir: PathBuf,
}

impl ls_ui::Backend for ShootBackend {
    fn call(&self, method: &str, path: &str, query: &str, body: &[u8]) -> Reply {
        let log = |_: &str| {};
        let ctx = Ctx { program: &self.program, log: &log };
        shell::dev_route(&self.lot, &Req { method, path, query, body }, &ctx, &self.static_dir)
    }
}

fn parse_size(s: &str) -> Option<(f32, f32)> {
    let (w, h) = s.split_once('x')?;
    Some((w.parse().ok()?, h.parse().ok()?))
}

/// 場面の台本を起こし、作業フォルダができて登録が済む（LISTEN の行）まで待つ。標準入力を握っておき、道具が終わると台本も終わる
/// （台本は作業フォルダを消す）。→ (台本の子, 場面の今〈TPA_DASHBOARD_NOW〉)
fn start_scene(program: &Path, work: &Path, ui_serve: &Path) -> (std::process::Child, String) {
    let now = Command::new("python")
        .current_dir(program)
        .args(["-c", "import sys; sys.path.insert(0, 'tests'); import ui_window_scene as s; print(s.NOW)"])
        .output()
        .expect("python を起こせません");
    let now = String::from_utf8_lossy(&now.stdout).trim().to_string();
    let mut child = Command::new("python")
        .current_dir(program)
        .args(["-u", "tests/ui_window_scene.py", "serve"])
        .arg(work)
        .arg(ui_serve)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("場面の台本を起こせません");
    let out = child.stdout.take().unwrap();
    let ready = BufReader::new(out).lines().map_while(Result::ok).any(|line| line.starts_with("LISTEN "));
    if !ready {
        let _ = child.kill();
        let _ = child.wait();
        panic!("場面の台本が LISTEN を出さずに終わりました");
    }
    (child, now)
}

/// 描き直しと裏の仕事を、cond が満たされるか limit まで回す。
fn pump(cx: &mut HeadlessAppContext, limit: Duration, cond: &dyn Fn(&mut HeadlessAppContext) -> bool) -> bool {
    let end = Instant::now() + limit;
    loop {
        cx.run_until_parked();
        if cond(cx) {
            return true;
        }
        if Instant::now() > end {
            return false;
        }
        cx.advance_clock(Duration::from_millis(50));
        std::thread::sleep(Duration::from_millis(15));
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = PathBuf::from(args.get(1).cloned().unwrap_or_else(|| "shots".into()));
    let arg = |n: &str| args.iter().position(|a| a == n).and_then(|i| args.get(i + 1)).cloned();
    let sizes: Vec<(f32, f32)> =
        arg("--sizes").unwrap_or_else(|| "1728x1152,1536x864,1280x720".into()).split(',').filter_map(parse_size).collect();
    std::fs::create_dir_all(&out).expect("出力フォルダを作れません");
    let desktop = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let program = std::fs::canonicalize(desktop.join("..").join("program")).expect("program が見つかりません");
    let ui_serve = std::env::var_os("LS_UI_SERVE")
        .map(PathBuf::from)
        .unwrap_or_else(|| desktop.join("target").join("debug").join("examples").join("ui_serve"));
    assert!(ui_serve.exists(), "窓の開発用サーバーがありません（cd desktop && cargo build --example ui_serve）: {}", ui_serve.display());
    let work = std::env::temp_dir().join(format!("ls-shoot-{}", std::process::id()));
    let (mut scene, now) = start_scene(&program, &work, &ui_serve);
    let env = Env {
        base: work.join("base"),
        program: program.clone(),
        local: work.join("local"),
        config: work.join("appsettings.json"),
        now: Some(now).filter(|v| !v.is_empty()),
    };
    let (lot, _) = shell::lot_for(env, &program);
    let static_dir = lotscope_core::page::static_dir(&program);
    let backend: Arc<dyn ls_ui::Backend> = Arc::new(ShootBackend { lot, program, static_dir });
    let font = ls_ui::theme::ui_font();
    let mut failed = 0;
    for &(w, h) in &sizes {
        let ts = Arc::new(gpui_wgpu::CosmicTextSystem::new(&font));
        let mut cx = HeadlessAppContext::with_platform(ts, Arc::new(ls_ui::Assets), gpui_platform::current_headless_renderer);
        let b = backend.clone();
        let win = cx
            .open_window(size(px(w), px(h)), move |window, cx| {
                ls_ui::install(cx, b);
                ls_ui::root_view(window, cx)
            })
            .expect("窓を作れません");
        cx.simulate_window_scale_factor_change(win.into(), 1.25);
        // 問い合わせが全部答えるまで待つ（上限 30 秒）。時間切れ・失敗の答えは撮っても見比べにならないので、落とす
        let name = "frame";
        if !pump(&mut cx, Duration::from_secs(30), &|cx| cx.update(|cx| ls_ui::api::api(cx).settled())) {
            eprintln!("{name}-{w}: 30 秒たっても読み込みが済みません");
            failed += 1;
            continue;
        }
        let errors = cx.update(|cx| ls_ui::api::api(cx).errors());
        if !errors.is_empty() {
            eprintln!("{name}-{w}: 問い合わせが失敗しました: {}", errors.join(" / "));
            failed += 1;
        }
        match cx.capture_screenshot(win.into()) {
            Ok(img) => {
                let f = out.join(format!("{name}-{}x{}.png", w as u32, h as u32));
                img.save(&f).expect("画像を書けません");
                println!("{}", f.display());
            }
            Err(e) => {
                eprintln!("{name}-{w}: 撮れません: {e}");
                failed += 1;
            }
        }
    }
    drop(scene.stdin.take());
    let _ = scene.wait();
    if failed > 0 {
        std::process::exit(1);
    }
}

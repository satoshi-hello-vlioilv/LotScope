//! 道具（撮影 shoot・見せる値の書き出し vm_dump・自己診断 diag）が共有する場面（版 3.156.0。段 G1）。
//!
//! 場面は今の画面の撮影（program/tools/ui-harness.mjs）と同じ物: 場面の台本 program/tests/ui_window_scene.py が作業フォルダに
//! 品質データ 1500 行・作業実績 12 台・仕掛 1200 ロット・マスタを作り、窓の開発用サーバー（examples/ui_serve）に登録を書かせる。
//! 道具は同じ作業フォルダを自分の中身（lotscope_core の Lot）で開き、問い合わせを関数で呼ぶ（製品の GPUI の窓と同じ形）。
//! 場面の「今」は台本の NOW（ダッシュボードの「前日」が試験データの日に合う。Web の撮影の TPA_DASHBOARD_NOW と同じ）。

// 道具ごとに使う関数が違う（自己診断は本物の窓で待つので pump・settle を使わない）
#![allow(dead_code)]

use gpui::HeadlessAppContext;
use lotscope_core::bundle::Env;
use lotscope_core::shell::{self, Ctx, Reply, Req};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// 道具の答える係: 中身（Lot）の振り分け（開発用サーバーと同じ dev_route）。窓だけが答える /__desktop/* は、Web の撮影
/// （ui-harness.mjs）と同じ作り物: この PC の様子（/__desktop/install）は共有の表 tests/fixtures/scene_install.json、ほかは 404。
struct SceneBackend {
    lot: Arc<lotscope_core::lot::Lot>,
    program: PathBuf,
    static_dir: PathBuf,
}

/// 筋書きの作り物の答え（道の末尾 → 状態・字）。LotDsp は場面に無いので、読む道の答えをここで決める。
static ANSWERS: Mutex<BTreeMap<String, (u16, String)>> = Mutex::new(BTreeMap::new());

fn answer_of(path: &str) -> Option<(u16, String)> {
    ANSWERS.lock().unwrap().get(path).cloned()
}

/// LotDsp の画面の写し（見本）の字。
fn sample(lot: &str) -> Result<String, String> {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../program/tests/fixtures/lotdsp_progress_{lot}.html"));
    std::fs::read_to_string(&file).map_err(|e| format!("見本が読めません: {e}"))
}

impl SceneBackend {
    /// 作り物の答え。「lot:番号」は、見本を取り込んだ答えに読んだ秒（3.2）を足した物（LotDsp を読めた答えと同じ形）。
    fn canned(&self, (status, text): (u16, String)) -> Reply {
        use ls_ui::Backend;
        let Some(lot) = text.strip_prefix("lot:") else {
            return Reply { status, headers: Vec::new(), body: text.into_bytes() };
        };
        let ask = serde_json::json!({"html": sample(lot).expect("見本"), "lot_no": lot}).to_string();
        let mut r = self.call("POST", "/api/lots/import-lotdsp", "", ask.as_bytes());
        let mut v: serde_json::Value = serde_json::from_slice(&r.body).expect("取り込みの答え");
        v["seconds"] = serde_json::json!(3.2);
        r.body = v.to_string().into_bytes();
        r
    }
}

impl ls_ui::Backend for SceneBackend {
    fn waits(&self, path: &str) -> bool {
        answer_of(path).is_some_and(|a| a.1 == "wait")
    }

    fn call(&self, method: &str, path: &str, query: &str, body: &[u8]) -> Reply {
        if let Some(a) = answer_of(path) {
            return self.canned(a);
        }
        if method == "GET" && path == "/__desktop/install" {
            let body = std::fs::read(self.program.join("tests").join("fixtures").join("scene_install.json"))
                .expect("scene_install.json が読めません");
            return Reply { status: 200, headers: vec![("Content-Type".into(), "application/json".into())], body };
        }
        let log = |_: &str| {};
        let ctx = Ctx { program: &self.program, log: &log };
        shell::dev_route(&self.lot, &Req { method, path, query, body }, &ctx, &self.static_dir)
    }
}

/// 場面で印刷に送った物（見出しの左・右と、絵の大きさ）。
#[derive(Default)]
pub struct Printed {
    to: String,
    sheets: Vec<(String, String, [u32; 2])>,
}

impl Printed {
    /// 送った物（絵の大きさは、拡大する前の px）。
    pub fn shown(&self, scale: f32) -> Vec<(&str, &str, [f32; 2])> {
        self.sheets.iter().map(|(l, r, s)| (l.as_str(), r.as_str(), s.map(|v| v as f32 / scale))).collect()
    }
}

impl gpui::Global for Printed {}

/// 起こした場面。落とすと台本の標準入力が閉じ、台本は窓の開発用サーバーを止めて作業フォルダを消す。
pub struct Scene {
    child: Child,
    pub backend: Arc<dyn ls_ui::Backend>,
    /// 書き出したファイルを置くフォルダ（利用者の「ダウンロード」の代わり）
    pub out: PathBuf,
}

impl Scene {
    /// 場面の台本を起こし、作業フォルダができて登録が済む（LISTEN の行）まで待ち、同じ作業フォルダを中身で開く。
    pub fn start() -> Self {
        let desktop = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
        let program = std::fs::canonicalize(desktop.join("..").join("program")).expect("program が見つかりません");
        let ui_serve = std::env::var_os("LS_UI_SERVE").map(PathBuf::from).unwrap_or_else(|| {
            desktop.join("target").join("debug").join("examples").join(format!("ui_serve{}", std::env::consts::EXE_SUFFIX))
        });
        assert!(
            ui_serve.exists(),
            "窓の開発用サーバーがありません（cd desktop && cargo build --example ui_serve）: {}",
            ui_serve.display()
        );
        // 1 つの道具が場面を起こし直しても、前の場面の写しの係と作業フォルダを分ける
        static NTH: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let nth = NTH.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let work = std::env::temp_dir().join(format!("ls-scene-{}-{nth}", std::process::id()));
        // 途中で止まった前の回が同じ番号のフォルダを残していることがある
        let _ = std::fs::remove_dir_all(&work);
        let now = scene_now(&program);
        let child = spawn(&program, &work, &ui_serve);
        let env = Env {
            base: work.join("base"),
            program: program.clone(),
            local: work.join("local"),
            config: work.join("appsettings.json"),
            now: Some(now).filter(|v| !v.is_empty()),
        };
        let (lot, _) = shell::lot_for(env, &program);
        let static_dir = lotscope_core::page::static_dir(&program);
        Self { child, backend: Arc::new(SceneBackend { lot, program, static_dir }), out: work.join("ダウンロード") }
    }
}

impl Drop for Scene {
    fn drop(&mut self) {
        drop(self.child.stdin.take());
        let _ = self.child.wait();
    }
}

fn scene_now(program: &Path) -> String {
    let out = Command::new("python")
        .current_dir(program)
        .args(["-c", "import sys; sys.path.insert(0, 'tests'); import ui_window_scene as s; print(s.NOW)"])
        .output()
        .expect("python を起こせません");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// 台本を起こし、LISTEN の行まで待つ（出さずに終われば止めて落とす）。標準入力を握っておき、道具が終わると台本も終わる。
fn spawn(program: &Path, work: &Path, ui_serve: &Path) -> Child {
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
    child
}

/// 描き直しと裏の仕事を、cond が満たされるか limit まで回す。
pub fn pump(cx: &mut HeadlessAppContext, limit: Duration, cond: &dyn Fn(&mut HeadlessAppContext) -> bool) -> bool {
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

/// 問い合わせが全部答えるまで待つ（上限 30 秒）。→ 失敗の言葉（時間切れも）。空なら良い
pub fn settle(cx: &mut HeadlessAppContext) -> Vec<String> {
    if !pump(cx, Duration::from_secs(30), &|cx| cx.update(|cx| ls_ui::api::api(cx).settled())) {
        return vec!["30 秒たっても読み込みが済みません".into()];
    }
    cx.update(|cx| ls_ui::api::api(cx).errors())
}

/// 人が画面を見るまでの間（1 秒）、時計を進める。読み込みの後に遅れて出す物（初めての知らせ〈0.6 秒後〉）を撮る絵に出す
/// （今の画面の撮影も、読み込みの後に 0.3 秒と手ごとに 0.15 秒待つので、押す前に知らせが出ている）。
pub fn look(cx: &mut HeadlessAppContext) {
    for _ in 0..20 {
        cx.advance_clock(Duration::from_millis(50));
        cx.run_until_parked();
    }
}

/// 前の筋書きで書き出したファイルを消し、書き出す先を場面のフォルダにする（ls_ui::install の後に呼ぶ）。
pub fn save_to(cx: &mut gpui::App, dir: &Path) {
    let _ = std::fs::remove_dir_all(dir);
    ls_ui::save::install(cx, Some(dir.to_path_buf()));
}

/// 画面が写した画像（クリップボード・置いたファイル）。
pub fn pictures(cx: &mut HeadlessAppContext, dir: &Path) -> Vec<(&'static str, Vec<u8>)> {
    let clip = cx.update(|cx| cx.read_from_clipboard()).into_iter().flat_map(|c| c.into_entries());
    let clip = clip.filter_map(|e| if let gpui::ClipboardEntry::Image(i) = e { Some(("clip", i.bytes)) } else { None });
    let files = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path());
    let files = files.filter(|p| p.extension().is_some_and(|x| x == "png")).filter_map(|p| std::fs::read(p).ok()).map(|b| ("file", b));
    clip.chain(files).collect()
}

/// 画像の大きさ（窓の拡大率で割った、論理の px）。
pub fn logical(png: &[u8], scale: f32) -> [u32; 2] {
    let img = image::load_from_memory(png).expect("画像ではありません");
    [img.width(), img.height()].map(|v| (v as f32 / scale).round() as u32)
}

/// 書き出したファイル（設定は JSON の中身、Excel は中のファイルの字も）。
pub fn saved(dir: &Path, scale: f32) -> serde_json::Value {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect();
    files.sort();
    let one = |p: &PathBuf| {
        let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
        // 設定のファイル（JSON）は、中身をそのまま
        if name.ends_with(".json") {
            let text = std::fs::read(p).expect("書き出したファイルを開けません");
            return serde_json::json!({"name": name, "json": serde_json::from_slice::<serde_json::Value>(&text).expect("JSON ではありません")});
        }
        if name.ends_with(".csv") {
            return serde_json::json!({"name": name, "text": std::fs::read_to_string(p).expect("書き出したファイルを開けません")});
        }
        // 画像は、大きさ
        if name.ends_with(".png") {
            return serde_json::json!({"name": name, "image": logical(&std::fs::read(p).expect("書き出したファイルを開けません"), scale)});
        }
        let mut z = zip::ZipArchive::new(std::fs::File::open(p).expect("書き出したファイルを開けません")).expect("zip ではありません");
        let parts: Vec<(String, String)> = (0..z.len())
            .map(|i| {
                let mut f = z.by_index(i).expect("zip の中を読めません");
                let text = std::io::read_to_string(&mut f).expect("字ではありません");
                (f.name().expect("名前が読めません").to_string(), text)
            })
            .collect();
        serde_json::json!({"name": name, "files": parts})
    };
    files.iter().map(one).collect()
}

/// 覚えの控え（/api/ui-state）を空にする（今の撮影 ui-harness.mjs が頁を開くたびに消すのと同じ。筋書きごとに前の選びを持ち越さない）。
pub fn reset_ui_state(b: &dyn ls_ui::Backend) {
    let r = b.call("GET", "/api/ui-state", "", b"");
    let v: serde_json::Value = serde_json::from_slice(&r.body).unwrap_or_default();
    let removed: Vec<&String> = v["keys"].as_object().map(|m| m.keys().collect()).unwrap_or_default();
    let body = serde_json::to_vec(&serde_json::json!({"changed": {}, "removed": removed})).unwrap();
    let r = b.call("POST", "/api/ui-state", "", &body);
    assert!(r.status < 400, "覚えの控えを消せません: {}", String::from_utf8_lossy(&r.body));
    reset_card_forms(b);
    reset_pivot_presets(b);
    reset_groups(b);
    reset_order(b);
}

/// 前の筋書きの作り物の答えを消し、画面を起こす前の手順（reload まで。答えを決める手順だけ）を済ませ、残りの手順を返す。
pub fn before(steps: &[String]) -> Result<&[String], String> {
    ANSWERS.lock().unwrap().clear();
    let Some(n) = steps.iter().position(|s| s == "reload") else { return Ok(steps) };
    for s in &steps[..n] {
        canned(s.strip_prefix("answer:").ok_or("reload の前は answer: だけ")?)?;
    }
    Ok(&steps[n + 1..])
}

/// この道の答えを決める（道|状態|JSON）。
fn canned(t: &str) -> Result<(), String> {
    let [path, status, text] = t.splitn(3, '|').collect::<Vec<_>>()[..] else { return Err("answer:道|状態|字".into()) };
    let status = status.parse().map_err(|_| "状態は数")?;
    ANSWERS.lock().unwrap().insert(path.into(), (status, text.into()));
    Ok(())
}

/// 前の筋書きで並べ替えた設備を、名前の順に戻す（並びは全員で 1 つなので、次の大きさの筋書きにも残る）。
fn reset_order(b: &dyn ls_ui::Backend) {
    let r = b.call("GET", "/api/worklog/files", "", b"");
    let v: serde_json::Value = serde_json::from_slice(&r.body).unwrap_or_default();
    let mut all: Vec<_> = v["items"].as_array().into_iter().flatten().collect();
    let name = |x: &&serde_json::Value| x["name"].as_str().map(str::to_string);
    if !all.is_sorted_by_key(name) {
        all.sort_by_key(name);
        let keys: Vec<_> = all.iter().map(|x| &x["key"]).collect();
        let r = b.call("PUT", "/api/masters/worklog/order", "", &serde_json::to_vec(&serde_json::json!({"keys": keys})).unwrap());
        assert!(r.status < 400, "設備の並びを戻せません: {}", String::from_utf8_lossy(&r.body));
    }
}

/// 前の筋書きでグループに入れた仕掛を、元のとおりに外す。
fn reset_groups(b: &dyn ls_ui::Backend) {
    let r = b.call("GET", "/api/sources", "", b"");
    let v: serde_json::Value = serde_json::from_slice(&r.body).unwrap_or_default();
    let wip = v["items"].as_array().into_iter().flatten().find(|x| x["key"] == "wip" && x["group"] != "");
    if let Some(x) = wip {
        let body = serde_json::to_vec(&serde_json::json!({"グループ": "", "base_rev": x["rev"]})).unwrap();
        let r = b.call("POST", "/api/sources/wip/quick", "", &body);
        assert!(r.status < 400, "仕掛をグループから外せません: {}", String::from_utf8_lossy(&r.body));
    }
}

/// 前の筋書きで保存した集計表の組み方と、すぐに見るの選びを消す。
fn reset_pivot_presets(b: &dyn ls_ui::Backend) {
    let r = b.call("GET", "/api/pivot-presets", "source=lot", b"");
    let v: serde_json::Value = serde_json::from_slice(&r.body).unwrap_or_default();
    for x in v["items"].as_array().into_iter().flatten().filter(|x| x["id"].is_number()) {
        b.call("DELETE", &format!("/api/pivot-presets/{}", x["id"]), &format!("rev={}", x["rev"]), b"{}");
    }
    if v["quickCustom"] == true {
        b.call("PUT", "/api/pivot-quick", "", br#"{"source":"lot","reset":true}"#);
    }
}

/// 前の筋書きで置いた、一覧のカードの設計を消す（一覧の表は仕掛）。
fn reset_card_forms(b: &dyn ls_ui::Backend) {
    let r = b.call("GET", "/api/card-forms", "source=card%3Alotlist%3A%E4%BB%95%E6%8E%9B", b"");
    let v: serde_json::Value = serde_json::from_slice(&r.body).unwrap_or_default();
    for x in v["items"].as_array().into_iter().flatten() {
        b.call("DELETE", &format!("/api/card-forms/{}", x["id"]), &format!("rev={}", x["rev"]), b"{}");
    }
}

/// 描き直させ、押せる物の置き場の控え（ls_ui::probe::Probes）をいちばん新しい描画の物にする。
fn draw(cx: &mut HeadlessAppContext, win: gpui::AnyWindowHandle) {
    ls_ui::probe::set_deep();
    cx.update(|cx| cx.set_global(ls_ui::probe::Probes::default()));
    cx.update_window(win, |_, window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    })
    .expect("描けません");
}

/// 撮る前に 2 回描く（前の描画で測った高さを使う所〈明細の行の表〉は、本物の窓では次の描画で直る。撮る絵もその後の形にする）。
pub fn redraw(cx: &mut HeadlessAppContext, win: gpui::AnyWindowHandle) {
    draw(cx, win);
    cx.run_until_parked();
    draw(cx, win);
}

/// 押せる物を見せて、真ん中の置き場を返す。送る箱（overflow）の中で切れていれば、箱の真ん中でホイールを回して
/// 押せる物を箱の中へ送る（人と同じ手。上限 40 回）。描かれていない・送っても見えない物は失敗。
fn shown(cx: &mut HeadlessAppContext, win: gpui::AnyWindowHandle, id: &str) -> Result<gpui::Point<gpui::Pixels>, String> {
    use gpui::{px, InputEvent, Modifiers, ScrollDelta, ScrollEvent};
    // 押せる物が送る箱の見える所の外（例: 書式のタブの系列の札が 1280 の組む所の下）にあると、切り抜き（箱と押せる物の枠の重なり）は
    // 高さ 0 に留まり、箱の見える所の端が分からない。そのときは窓の中の、押せる物に近い高さから回し、押せる物が動かなければ
    // 16px ずつ内へずらして回す（動いた所で回し続ける）
    let mut nudge = px(0.);
    let mut last: Option<gpui::Bounds<gpui::Pixels>> = None;
    // 見えない所にある間は 1 回に 14px ほどしか進まないので、回す数は多めに
    for _ in 0..160 {
        let (b, clip, pin) = cx
            .update(|cx| {
                let p = cx.global::<ls_ui::probe::Probes>();
                Some((*p.0.get(id)?, *p.1.get(id)?, p.0.get("de-pinned").copied()))
            })
            .ok_or_else(|| format!("押す所「{id}」が描かれていません"))?;
        let c = b.center();
        // 真ん中が切り抜きの内で、上下の端も 2px より多く入っていれば押せる
        let inside = clip.contains(&c) && b.top() >= clip.top() - px(2.) && b.bottom() <= clip.bottom() + px(2.);
        // 組む所の上に貼る見出しの裏に隠れた物は、人には見えず押せない: 見出しの下まで送る（前は見出しを押して何も起きなかった。版 3.187.0）
        let under = pin.filter(|p| id.starts_with("de-") && p.contains(&c));
        if inside && under.is_none() {
            return Ok(c);
        }
        if last == Some(b) {
            nudge += px(16.);
        }
        last = Some(b);
        let dy = under.map_or(clip.center().y - c.y, |p| p.bottom() - b.top() + px(4.));
        let at = if clip.size.height > px(0.) {
            clip.center()
        } else {
            let wh = cx.update_window(win, |_, window, _| window.viewport_size().height).map_err(|e| format!("窓がありません: {e}"))?;
            let y = if c.y > clip.origin.y { clip.origin.y.min(wh) - px(2.) - nudge } else { clip.origin.y.max(px(0.)) + px(2.) + nudge };
            gpui::point(clip.center().x, y)
        };
        cx.update_window(win, |_, window, cx| {
            let ev = ScrollEvent {
                position: at,
                delta: ScrollDelta::Pixels(gpui::point(px(0.), dy)),
                modifiers: Modifiers::default(),
                ..Default::default()
            };
            window.dispatch_event(ev.to_platform_input(), cx);
        })
        .map_err(|e| format!("送れません: {e}"))?;
        cx.run_until_parked();
        draw(cx, win);
    }
    Err(format!("押す所「{id}」を送っても見えません（枠 {last:?}）"))
}

/// 名前（今の画面の data-* の印と同じ字）の押せる物の真ん中へ、本物の押下（左ボタンの下げ・上げ）を送り、読み込みが済むまで待つ。
/// → 失敗の言葉（描かれていない・読み込みの失敗）。押す前に描くので、いま出ていない物（前の描画の残り）は押さない。
/// 「right:名前」は右ボタン（右クリックのメニュー）、「key:escape」はキーを 1 つ押す（開いている面・メニューを閉じる）、
/// 「type:名前=字」は打つ欄を押して中身を全部選び、消してから 1 字ずつ打つ（今の画面の fill と同じく中身を入れ替える。字が空なら消すだけ。
/// 名前と字は最後の「=」で分ける: type:vf-val=0=ab）、「pick:名前|値」は選ぶ欄を押して開き、選び（opt:名前|値）を押す（今の画面の selectOption）、
/// 「reload」は、画面を起こし直す（前の手順で答えを決めておき、起こすときに読む物を替える。撮る道具は、起こす前に before で済ませる）。
/// 「shift:名前」は Shift を、「ctrl:名前」は Ctrl を押したまま押す、「dbl:名前」は同じ所を 2 回続けて押す（2 回目は押した回数 2。今の画面の dblclick）、「hover:名前」は指を置くだけ（押さない。今の画面の hover）、
/// 「drag:名前|dx,dy」は名前の真ん中を左ボタンで下げ、dx・dy 升（グリッドの升と間の大きさ。db-grid=<段の数> の置き場から出す）だけ引いて放す
/// （段 G2c の編集: 見出しで動かす・四隅で大きさ。今の画面は mouse.down → move〈5 回に分けて〉→ up）
/// 「lotdsp:ロット番号|道の言葉」は、LotDsp の画面の写しの見本（tests/fixtures）を計算の画面へ取り込む（押さない）
/// 「answer:道|状態|JSON」は、この道の問い合わせの答えを決める（JSON の所が wait なら待たせ、lot:番号 なら見本のロットを読めた答え）
/// 「close-window」は窓の × を押す・「rest:ミリ秒」は間を置く、「clip:text|字」はクリップボードに字を写しておく（押さない）
/// 「clip:fail」は、この後クリップボードに画像を入れられない PC の形にする（押さない）
/// 「file:名前|字」は、次に設定のファイルを選ぶ所で、この名前と中身のファイルを選んだことにする（押さない）
pub fn click(cx: &mut HeadlessAppContext, win: gpui::AnyWindowHandle, step: &str) -> Result<(), String> {
    use gpui::{InputEvent, KeyDownEvent, Keystroke, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent};
    // 書き出しの途中・失敗の知らせ（場面ではすぐ終わり、失敗もしないので、知らせだけを出して撮る）
    if let Some(kind) = step.strip_prefix("save:") {
        return cx.update(|cx| {
            let turn = ls_ui::save::begin(cx, "Excel に出力しています").ok_or("書き出している途中です")?;
            if kind == "fail" {
                ls_ui::save::fail(cx, turn, "C:\\Users\\user\\Downloads に書き込めませんでした（ディスクの空きが足りません）。空きと書き込みの権限を確かめて、もう一度出力してください。".into());
            } else {
                ls_ui::save::step(cx, turn, "行を読んでいます 15,000 / 48,210 件".into(), 0.31);
            }
            Ok(())
        });
    }
    // LotDsp の画面の写し（見本）を取り込む: lotdsp:ロット番号|読んだ道の言葉
    if let Some((lot, via)) = step.strip_prefix("lotdsp:").and_then(|t| t.split_once('|')) {
        let html = sample(lot)?;
        let me = cx.update(|cx| cx.global::<ls_ui::root::Front>().0.upgrade()).ok_or("画面がありません")?;
        cx.update(|cx| me.read(cx).calc.clone().update(cx, |k, cx| k.import(&html, lot, via, cx)));
        let errors = settle(cx);
        return if errors.is_empty() { Ok(()) } else { Err(errors.join(" / ")) };
    }
    // この道の答えを決める: answer:道|状態|JSON（wait は答えを返さずに待たせる・lot:番号 は読めた答え）
    if let Some(t) = step.strip_prefix("answer:") {
        return canned(t);
    }
    // 窓の ×
    if step == "close-window" {
        cx.update_window(win, |_, w, cx| {
            let me = cx.global::<ls_ui::root::Front>().0.clone();
            let _ = me.update(cx, |me, cx| me.close_asked(w, cx));
        })
        .map_err(|e| e.to_string())?;
        draw(cx, win);
        return Ok(());
    }
    // 間を置く（ミリ秒。段階の尋ね直し・開いた直後の「中止」を受けない間）
    if let Some(ms) = step.strip_prefix("rest:") {
        // 描くのに時間がかかる画面でも、場面の時計も同じだけ進める
        let (rest, start) = (Duration::from_millis(ms.parse().map_err(|_| "ミリ秒は数")?), cx.background_executor().now());
        pump(cx, rest, &|_| false);
        pump(cx, rest * 20, &|cx| cx.background_executor().now().duration_since(start) >= rest);
        return Ok(());
    }
    // 字を写しておく（このあと key:ctrl+v で貼る）
    if let Some(t) = step.strip_prefix("clip:text|") {
        cx.update(|cx| cx.write_to_clipboard(gpui::ClipboardItem::new_string(t.into())));
        return Ok(());
    }
    // クリップボードに入れられない PC の形（画像のコピーが保存に替わる）
    if step == "clip:fail" {
        cx.update(|cx| cx.global_mut::<ls_ui::shot::Shots>().put = |_, _, _| gpui::Task::ready(Err("使用中です".into())));
        return Ok(());
    }
    // 印刷の窓の代わり: print:送る先（空は「キャンセル」・print:fail は印刷できない PC）。送った 1 枚は Printed に残る
    if let Some(to) = step.strip_prefix("print:") {
        cx.update(|cx| {
            cx.set_global(Printed { to: to.into(), sheets: Vec::new() });
            cx.global_mut::<ls_ui::shot::Shots>().print = |cx, _, sheet| {
                let p = cx.global_mut::<Printed>();
                if p.to == "fail" {
                    return gpui::Task::ready(Err("使えるプリンターがありません".into()));
                }
                p.sheets.push((sheet.left, sheet.right, [sheet.img.width(), sheet.img.height()]));
                gpui::Task::ready(Ok(Some(p.to.clone()).filter(|t| !t.is_empty())))
            };
        });
        return Ok(());
    }
    // 次に選ぶファイル（場面では選ぶ窓が出ない）: file:名前|中身の字
    if let Some((name, text)) = step.strip_prefix("file:").and_then(|t| t.split_once('|')) {
        let path = std::env::temp_dir().join(format!("tpa-pick-{}", std::process::id())).join(name);
        std::fs::create_dir_all(path.parent().expect("名前の上にフォルダがある")).map_err(|e| e.to_string())?;
        // 「@番号」は LotDsp の画面の写しの見本
        let text = text.strip_prefix('@').map_or_else(|| Ok(text.to_string()), sample)?;
        std::fs::write(&path, text).map_err(|e| e.to_string())?;
        cx.update(|cx| ls_ui::save::give(cx, path));
        return Ok(());
    }
    if let Some((id, by)) = step.strip_prefix("drag:").and_then(|t| t.split_once('|')) {
        return drag(cx, win, id, by);
    }
    if let Some((id, n)) = step.strip_prefix("wheel:").and_then(|t| t.split_once('|')) {
        return wheel(cx, win, id, n);
    }
    if let Some(t) = step.strip_prefix("dnd:") {
        return dnd(cx, win, t, false);
    }
    if let Some(t) = step.strip_prefix("hold:") {
        return dnd(cx, win, t, true);
    }
    if let Some((id, value)) = step.strip_prefix("pick:").and_then(|t| t.split_once('|')) {
        click(cx, win, id)?;
        return click(cx, win, &format!("opt:{id}|{value}"));
    }
    if let Some((id, text)) = step.strip_prefix("type:").and_then(|t| t.rsplit_once('=')) {
        click(cx, win, id)?;
        let key = |key: &str, ch: Option<String>, control: bool| Keystroke {
            modifiers: Modifiers { control, ..Modifiers::default() },
            key: key.to_string(),
            key_char: ch,
        };
        let mut keys = vec![key("a", None, true), key("backspace", None, false)];
        keys.extend(text.chars().map(|c| key(&c.to_string(), Some(c.to_string()), false)));
        for ks in keys {
            cx.update_window(win, |_, window, cx| {
                window.dispatch_keystroke(ks, cx);
            })
            .map_err(|e| format!("打てません: {e}"))?;
            draw(cx, win);
        }
        let errors = settle(cx);
        return if errors.is_empty() { Ok(()) } else { Err(errors.join(" / ")) };
    }
    draw(cx, win);
    if let Some(key) = step.strip_prefix("key:") {
        // 「key:alt+right」は Alt を押したまま（札を動かすキー。今の画面の Alt+ArrowRight）・「key:shift+right」は Shift を押したまま（境を大きく動かす）
        let (alt, key) = key.strip_prefix("alt+").map_or((false, key), |k| (true, k));
        let (shift, key) = key.strip_prefix("shift+").map_or((false, key), |k| (true, k));
        let (control, key) = key.strip_prefix("ctrl+").map_or((false, key), |k| (true, k));
        let ks = Keystroke { modifiers: Modifiers { alt, shift, control, ..Modifiers::default() }, key: key.to_string(), key_char: None };
        cx.update_window(win, |_, window, cx| {
            window.dispatch_event(
                KeyDownEvent { keystroke: ks.clone(), is_held: false, prefer_character_input: false }.to_platform_input(),
                cx,
            );
        })
        .map_err(|e| format!("押せません: {e}"))?;
        draw(cx, win);
        // 放すと、焦点のあるボタンが押される（Enter・Space）
        cx.update_window(win, |_, window, cx| {
            window.dispatch_event(gpui::KeyUpEvent { keystroke: ks }.to_platform_input(), cx);
        })
        .map_err(|e| format!("押せません: {e}"))?;
    } else {
        let (button, id, times) = match (step.strip_prefix("right:"), step.strip_prefix("dbl:"), step.strip_prefix("hover:")) {
            (Some(id), _, _) => (MouseButton::Right, id, 1),
            // cdbl は Ctrl を押したままのダブルクリック
            (_, Some(id), _) => (MouseButton::Left, id, 2),
            _ if step.starts_with("cdbl:") => (MouseButton::Left, &step[5..], 2),
            (_, _, Some(id)) => (MouseButton::Left, id, 0),
            _ => (MouseButton::Left, step.strip_prefix("shift:").or(step.strip_prefix("ctrl:")).unwrap_or(step), 1),
        };
        let held = Modifiers {
            shift: step.starts_with("shift:"),
            control: step.starts_with("ctrl:") || step.starts_with("cdbl:"),
            ..Modifiers::default()
        };
        // hover:tips=パネル~字 は、図の中の、説明にその字のある物に指を置く
        let (id, word) = if times == 0 { id.split_once('~').map_or((id, None), |(a, w)| (a, Some(w))) } else { (id, None) };
        let mut at = shown(cx, win, id)?;
        if let Some(w) = word {
            let found = cx.update(|cx| {
                let p = cx.global::<ls_ui::probe::Probes>();
                let z = p.3.get(id)?.iter().find(|z| z.text.contains(w))?;
                Some((p.0.get(id)?.origin, z.area.spot()))
            });
            let (o, (x, y)) = found.ok_or_else(|| format!("説明に「{w}」のある物が「{id}」にありません"))?;
            at = gpui::point(o.x + gpui::px(x), o.y + gpui::px(y));
        }
        // 押す前に指を動かす（人と同じ手。今の画面の Playwright の click も動かしてから押すので、押した所のホバーの形も同じになる）
        cx.update_window(win, |_, window, cx| {
            let mv = gpui::MouseMoveEvent { position: at, pressed_button: None, modifiers: Modifiers::default() };
            window.dispatch_event(mv.to_platform_input(), cx);
        })
        .map_err(|e| format!("動かせません: {e}"))?;
        for click_count in 1..=times {
            cx.update_window(win, |_, window, cx| {
                let down = MouseDownEvent { button, position: at, modifiers: held, click_count, first_mouse: false };
                window.dispatch_event(down.to_platform_input(), cx);
                let up = MouseUpEvent { button, position: at, modifiers: held, click_count };
                window.dispatch_event(up.to_platform_input(), cx);
            })
            .map_err(|e| format!("押せません: {e}"))?;
            cx.run_until_parked();
        }
    }
    let errors = settle(cx);
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join(" / "))
    }
}

/// 札を引いて別の所へ置く（dnd:元>先 か dnd:元>先|所。段 G2c-2b-3）。先の所は 真ん中（既定）・left（左の端から 4px。札なら左 1/4）・
/// right（札の右 1/4）・end（枠の右の端から 6px）・low（行の下 1/4）。先が数（dnd:de-split>+60）なら、下げた所から横へその px だけ。
/// 元の真ん中で下げ、5 回に分けて動かして放す（今の画面の page.mouse と同じ手）。hold は放さない（引いている途中の見た目。手順は「hold:元>先」）。
fn dnd(cx: &mut HeadlessAppContext, win: gpui::AnyWindowHandle, t: &str, hold: bool) -> Result<(), String> {
    use gpui::{px, InputEvent, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent};
    draw(cx, win);
    let (from, rest) = t.split_once('>').ok_or_else(|| format!("引く所が読めません: {t}"))?;
    // 名前の値にも | が入る（スライサーの「列|値」）ので、所の名だけを切り出す
    let (to, at) = rest.rsplit_once('|').filter(|x| ["left", "right", "end", "low"].contains(&x.1)).unwrap_or((rest, ""));
    let a = shown(cx, win, from)?;
    // 札とカラムの行は名前の字（左から 12px）で下げる（真ん中はまとめ方の選ぶ欄や、狭い窓では行・列・値のボタンに当たり、
    // ボタンの上では引き始めない。今の画面の筋書きも同じ所）
    let a = if from.contains("-chip=") || from.contains("-f=") {
        let b = cx
            .update(|cx| cx.global::<ls_ui::probe::Probes>().0.get(from).copied())
            .ok_or_else(|| format!("「{from}」が描かれていません"))?;
        gpui::point(b.origin.x + px(12.), a.y)
    } else {
        a
    };
    // 先が数（+60・-120）なら、下げた所から横へその px だけ（境を引いて幅を変える。段 G2c-2b-3）
    // y+900 は、下げた所から縦へ（送り棒のつまみ。段 G3-1）
    let dst = if let Some(dy) = to.strip_prefix('y').and_then(|t| t.parse::<f32>().ok()) {
        gpui::point(a.x, a.y + px(dy))
    } else if let Ok(dx) = to.parse::<f32>() {
        gpui::point(a.x + px(dx), a.y)
    } else {
        shown(cx, win, to)?;
        let b = cx
            .update(|cx| cx.global::<ls_ui::probe::Probes>().0.get(to).copied())
            .ok_or_else(|| format!("置く所「{to}」が描かれていません"))?;
        let (l, w, cy) = (b.origin.x, b.size.width, b.center().y);
        let chip = to.contains("-chip=");
        let x = match at {
            "left" if chip => l + w * 0.25,
            "left" => l + px(4.),
            "right" => l + w * 0.75,
            "end" => l + w - px(6.),
            _ => b.center().x,
        };
        gpui::point(x, if at == "low" { b.origin.y + b.size.height * 0.75 } else { cy })
    };
    let send = |cx: &mut HeadlessAppContext, e: gpui::PlatformInput| {
        cx.update_window(win, |_, window, cx| {
            window.dispatch_event(e, cx);
        })
        .map_err(|e| format!("引けません: {e}"))
    };
    send(cx, MouseMoveEvent { position: a, pressed_button: None, modifiers: Modifiers::default() }.to_platform_input())?;
    let down =
        MouseDownEvent { button: MouseButton::Left, position: a, modifiers: Modifiers::default(), click_count: 1, first_mouse: false };
    send(cx, down.to_platform_input())?;
    cx.run_until_parked();
    draw(cx, win);
    for i in 1..=5 {
        let f = i as f32 / 5.;
        let p = gpui::point(a.x + (dst.x - a.x) * f, a.y + (dst.y - a.y) * f);
        send(
            cx,
            MouseMoveEvent { position: p, pressed_button: Some(MouseButton::Left), modifiers: Modifiers::default() }.to_platform_input(),
        )?;
        cx.run_until_parked();
        draw(cx, win);
    }
    if hold {
        return Ok(());
    }
    send(
        cx,
        MouseUpEvent { button: MouseButton::Left, position: dst, modifiers: Modifiers::default(), click_count: 1 }.to_platform_input(),
    )?;
    cx.run_until_parked();
    let errors = settle(cx);
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join(" / "))
    }
}

/// 引いて放す（drag:名前|dx,dy）。升の大きさは、描いたグリッドの置き場（db-grid=<段の数>）と 12 列・間 10 から出す。
fn drag(cx: &mut HeadlessAppContext, win: gpui::AnyWindowHandle, id: &str, by: &str) -> Result<(), String> {
    use gpui::{px, InputEvent, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent};
    draw(cx, win);
    let (dx, dy) = by
        .split_once(',')
        .and_then(|(a, b)| Some((a.trim().parse::<f32>().ok()?, b.trim().parse::<f32>().ok()?)))
        .ok_or_else(|| format!("引く量が読めません: {by}"))?;
    let (g, rows) = cx
        .update(|cx| {
            let p = cx.global::<ls_ui::probe::Probes>();
            p.0.iter().find_map(|(k, b)| Some((*b, k.strip_prefix("db-grid=")?.parse::<f32>().ok()?)))
        })
        .ok_or_else(|| "グリッドの置き場（db-grid）が描かれていません".to_string())?;
    let gap = ls_ui::model::grid::GAP;
    let cw = (g.size.width.as_f32() - gap * 11.) / 12. + gap;
    let ch = (g.size.height.as_f32() - gap * (rows - 1.)) / rows + gap;
    let at = shown(cx, win, id)?;
    let to = gpui::point(at.x + px(dx * cw), at.y + px(dy * ch));
    let send = |cx: &mut HeadlessAppContext, e: gpui::PlatformInput| {
        cx.update_window(win, |_, window, cx| {
            window.dispatch_event(e, cx);
        })
        .map_err(|e| format!("引けません: {e}"))
    };
    send(cx, MouseMoveEvent { position: at, pressed_button: None, modifiers: Modifiers::default() }.to_platform_input())?;
    send(
        cx,
        MouseDownEvent { button: MouseButton::Left, position: at, modifiers: Modifiers::default(), click_count: 1, first_mouse: false }
            .to_platform_input(),
    )?;
    cx.run_until_parked();
    for i in 1..=5 {
        let f = i as f32 / 5.;
        let p = gpui::point(at.x + (to.x - at.x) * f, at.y + (to.y - at.y) * f);
        send(
            cx,
            MouseMoveEvent { position: p, pressed_button: Some(MouseButton::Left), modifiers: Modifiers::default() }.to_platform_input(),
        )?;
        cx.run_until_parked();
        draw(cx, win);
    }
    send(
        cx,
        MouseUpEvent { button: MouseButton::Left, position: to, modifiers: Modifiers::default(), click_count: 1 }.to_platform_input(),
    )?;
    cx.run_until_parked();
    let errors = settle(cx);
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join(" / "))
    }
}

/// ホイール（wheel:名前|n。押せる物の真ん中で n 目盛り。−は奥へ〈拡大〉。今の画面の deltaY と同じ向き。wheel:ctrl+名前 は Ctrl を押したまま）
fn wheel(cx: &mut HeadlessAppContext, win: gpui::AnyWindowHandle, id: &str, n: &str) -> Result<(), String> {
    use gpui::{InputEvent, Modifiers, MouseMoveEvent, ScrollDelta, ScrollEvent};
    let n: i32 = n.trim().parse().map_err(|_| format!("回す量が読めません: {n}"))?;
    let (control, id) = id.strip_prefix("ctrl+").map_or((false, id), |id| (true, id));
    let modifiers = Modifiers { control, ..Modifiers::default() };
    for _ in 0..n.abs() {
        draw(cx, win);
        let at = shown(cx, win, id)?;
        let delta = ScrollDelta::Lines(gpui::point(0., -3. * n.signum() as f32));
        let mv = MouseMoveEvent { position: at, pressed_button: None, modifiers: Modifiers::default() }.to_platform_input();
        let turn = ScrollEvent { position: at, delta, modifiers, ..Default::default() }.to_platform_input();
        for e in [mv, turn] {
            cx.update_window(win, |_, window, cx| {
                window.dispatch_event(e, cx);
            })
            .map_err(|e| format!("回せません: {e}"))?;
        }
    }
    let errors = settle(cx);
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join(" / "))
    }
}

//! 見せる値の書き出し（窓を出さずに画面を起こし、読み込みが済んだ見出し帯とダッシュボードの見せる値を JSON に書く）。
//! Web の画面との突き合わせ（program/tools/gpui-vm-check.mjs）が読む。あわせて、画面が中身の答えの字を読み直す時間を測る。
//!
//!     cd desktop && cargo build --example ui_serve && cargo run -p lotscope-ui --example vm_dump -- <出力.json> [--sizes 1728x1152,1536x864,1280x720]
//!         [--acts program/tests/fixtures/gpui_dash_acts.json〈一覧は gpui_list_acts.json。program/tools/gpui-list-check.mjs が読む〉]
//!
//! 場面は撮影（examples/shoot.rs）と同じ物（examples/common/scene.rs）。字の幅は `mono`（gpui-vm-check.mjs が今の画面に
//! 見せる字体〈等幅の Liberation Mono と Noto Sans CJK JP〉の幅の表）で測る（PC の字体によらず同じ値で、幅のきわの物も今の画面と同じ側に落ちる）。
//! 出力: {"sizes": {"<幅>x<高さ>": {"head": …, "dash": …}}, "acts": {"<幅>x<高さ>": {"<筋書き>": {"head": …, "dash": …}}},
//! "layout": {"<幅>x<高さ>": {"<筋書き>": {"narrow": [名前…], "cut": [名前…]}}}（押せる物の形の崩れ。崩れのあった物だけ。layout_faults）,
//! "parse": [{"what", "bytes", "ms"}]}。読み込みの失敗・時間切れ・押す所が描かれていないのは終了コード 1。
//!
//! --acts（段 G2）: 筋書きの表の大きさ・筋書きごとに、覚えを空にして画面を起こし、手順の名前の押せる物の真ん中へ本物の押下を送り
//! （examples/common/scene.rs の click）、読み込みが済んだ見せる値を書く。Web の画面で同じ印を押した字と比べる（gpui-vm-check.mjs）。
//!
//! 読み直しの時間（program/docs/GPUI_PLAN.md の「画面と中身の間は字で渡す」）: 中身の答えの字（バイト）を serde_json::Value に読み直す
//! 時間を、大きな答え（一覧の全部の行・ダッシュボードの問い合わせ）で 20 回測り、中央の値を書く。

#[path = "common/scene.rs"]
mod scene;

use gpui::{px, size, HeadlessAppContext};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

/// Liberation Mono にある記号（U+2000 から先。`fc-query -f '%{charset}'` で取った）。ここに無い字は Noto Sans CJK JP の 1 字の幅で出る。
#[rustfmt::skip]
const MONO_MARKS: &[(u32, u32)] = &[(0x2007, 0x2007), (0x200c, 0x2010), (0x2012, 0x2015), (0x2017, 0x2022), (0x2026, 0x2026), (0x202a, 0x202e), (0x2030, 0x2030), (0x2032, 0x2034), (0x2039, 0x203a), (0x203c, 0x203c), (0x203e, 0x203e), (0x2044, 0x2044), (0x205e, 0x205e), (0x206a, 0x206f), (0x2074, 0x2079), (0x207f, 0x2089), (0x2090, 0x2094), (0x20a0, 0x20b5), (0x20bf, 0x20bf), (0x20f0, 0x20f0), (0x2105, 0x2105), (0x2113, 0x2113), (0x2116, 0x2117), (0x2122, 0x2122), (0x2126, 0x2126), (0x212e, 0x212e), (0x214d, 0x214e), (0x2153, 0x2154), (0x215b, 0x215e), (0x2184, 0x2184), (0x2190, 0x2195), (0x21a8, 0x21a8), (0x21d4, 0x21d4), (0x2202, 0x2202), (0x2206, 0x2206), (0x220f, 0x220f), (0x2211, 0x2212), (0x2215, 0x2215), (0x2219, 0x221a), (0x221e, 0x221f), (0x2229, 0x2229), (0x222b, 0x222b), (0x2248, 0x2248), (0x2260, 0x2262), (0x2264, 0x2265), (0x2302, 0x2302), (0x2310, 0x2310), (0x2320, 0x2321), (0x2500, 0x2500), (0x2502, 0x2502), (0x250c, 0x250c), (0x2510, 0x2510), (0x2514, 0x2514), (0x2518, 0x2518), (0x251c, 0x251c), (0x2524, 0x2524), (0x252c, 0x252c), (0x2534, 0x2534), (0x253c, 0x253c), (0x2550, 0x256c), (0x2580, 0x2580), (0x2584, 0x2584), (0x2588, 0x2588), (0x258c, 0x258c), (0x2590, 0x2593), (0x25a0, 0x25a1), (0x25aa, 0x25ac), (0x25b2, 0x25b2), (0x25ba, 0x25ba), (0x25bc, 0x25bc), (0x25c4, 0x25c4), (0x25ca, 0x25cc), (0x25cf, 0x25d9), (0x25e6, 0x25e6), (0x263a, 0x263c), (0x2640, 0x2640), (0x2642, 0x2642), (0x2660, 0x2660), (0x2663, 0x2663), (0x2665, 0x2666), (0x2669, 0x266c), (0x266f, 0x266f)];

/// どちらの字体にも無い、画面で使う記号（ほかに絵文字 U+1F000〜）。Chromium は等幅の「無い字」の幅で出す（実測でどれも 1229/2048 字。
/// 全角と数えると、「▾」の付く札の並ぶ段が実際より広く見積もられ、幅のきわの物が今の画面と違う側に落ちた。版 3.193.0）。
const NO_GLYPH: &str = "↶↺↻⇥≒⋮⌫⎘▴▸▾◂☑☰✎✕❚⟲⠿⤒⤓⧉⧩";

/// 字の幅（gpui-vm-check.mjs が今の画面に見せる字体と同じ）: 等幅の字体にある字と、どちらの字体にも無い字は 1229/2048 字（太字も同じ）・半角カナは 0.5 字・ほかは 1 字。
fn mono(t: &str, size: f32, _bold: bool) -> f32 {
    let em = |c: char| match c as u32 {
        0..=0x4ff => 1229. / 2048.,
        0xff61..=0xff9f => 0.5,
        0x1f000..=0x1ffff => 1229. / 2048.,
        _ if NO_GLYPH.contains(c) => 1229. / 2048.,
        u if MONO_MARKS.iter().any(|(a, b)| (*a..=*b).contains(&u)) => 1229. / 2048.,
        _ => 1.,
    };
    t.chars().map(em).sum::<f32>() * size
}

fn parse_size(s: &str) -> Option<(f32, f32)> {
    let (w, h) = s.split_once('x')?;
    Some((w.parse().ok()?, h.parse().ok()?))
}

/// 答えの字を Value に読み直す時間（20 回の中央の値。ms）。
fn parse_ms(bytes: &[u8]) -> f64 {
    let mut t: Vec<f64> = (0..20)
        .map(|_| {
            let at = Instant::now();
            let v: Value = serde_json::from_slice(bytes).expect("答えが JSON ではありません");
            std::hint::black_box(v);
            at.elapsed().as_secs_f64() * 1000.
        })
        .collect();
    t.sort_by(f64::total_cmp);
    t[t.len() / 2]
}

/// 大きな答えを中身から取り、読み直しの時間を測る。
fn parse_times(b: &dyn ls_ui::Backend) -> Vec<Value> {
    let mut out = Vec::new();
    let mut take = |what: &str, method: &str, path: &str, query: &str, body: &[u8]| {
        let r = b.call(method, path, query, body);
        assert!(r.status < 400, "{what}: {} {}", r.status, String::from_utf8_lossy(&r.body));
        out.push(json!({"what": what, "bytes": r.body.len(), "ms": (parse_ms(&r.body) * 1000.).round() / 1000.}));
        r.body
    };
    take("品質の一覧（全部の行）", "GET", "/api/lotlist", "page_size=100000", b"");
    let list: Value = serde_json::from_slice(&take("ダッシュボードの一覧", "GET", "/api/dashboards", "", b"")).unwrap_or_default();
    let item = list["items"].as_array().and_then(|a| a.iter().find(|x| x["id"] == list["standardId"]).or(a.first())).cloned();
    for p in item.as_ref().and_then(|x| x["body"]["panels"].as_array()).into_iter().flatten() {
        let body = serde_json::to_vec(&json!({"panel": p})).unwrap();
        take(
            &format!("パネル {}（{}）", p["id"].as_str().unwrap_or(""), p["visual"].as_str().unwrap_or("")),
            "POST",
            "/api/dashboard/query",
            "",
            &body,
        );
    }
    out
}

/// 覚えを空にして画面を起こし、読み込みが済んでから手順の名前を順に押し、見せる値を返す。
fn dump(sc: &scene::Scene, w: f32, h: f32, steps: &[String]) -> Result<(Value, Value), String> {
    scene::reset_ui_state(sc.backend.as_ref());
    let steps = scene::before(steps)?;
    let font = ls_ui::theme::ui_font();
    let ts = Arc::new(gpui_wgpu::CosmicTextSystem::new(&font));
    let mut cx = HeadlessAppContext::with_platform(ts, Arc::new(ls_ui::Assets), gpui_platform::current_headless_renderer);
    let (b, out) = (sc.backend.clone(), sc.out.clone());
    let frame = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot = frame.clone();
    let win = cx
        .open_window(size(px(w), px(h)), move |window, cx| {
            ls_ui::install(cx, b);
            scene::save_to(cx, &out);
            let (f, root) = ls_ui::frame_view(window, cx);
            *slot.borrow_mut() = Some(f);
            root
        })
        .map_err(|e| format!("窓を作れません: {e}"))?;
    let errors = scene::settle(&mut cx);
    if !errors.is_empty() {
        return Err(errors.join(" / "));
    }
    for s in steps {
        scene::click(&mut cx, win.into(), s).map_err(|e| format!("{s}: {e}"))?;
    }
    scene::redraw(&mut cx, win.into());
    let f = frame.borrow().clone().ok_or("画面がありません")?;
    // Tab で進んだ筋書きは、いま焦点のある所の名前も（今の画面の document.activeElement と比べる）
    let tabbed = steps.iter().any(|s| s.starts_with("key:") && s.ends_with("tab"));
    let focus = cx
        .update_window(win.into(), |_, window, cx| {
            let me = f.read(cx);
            Some(me.focus_name(window)).filter(|n| !n.is_empty()).unwrap_or_else(|| me.dash.read(cx).focus_name(window))
        })
        .unwrap_or_default();
    let focus = if tabbed { focus } else { String::new() };
    let scale = cx.update_window(win.into(), |_, window, _| window.scale_factor()).unwrap_or(1.);
    let calc = cx.update_window(win.into(), |_, window, cx| {
        let me = f.read(cx);
        (me.selected == "calc").then(|| me.calc.read(cx).shown(window, cx))
    });
    let calc = calc.unwrap_or_default();
    let files = scene::saved(&sc.out, scale);
    // コピーしたパネルの画像は、いま見えているパネルと同じ画素（切り出す所がずれず、知らせや指の下の色が写り込んでいない）
    if let [.., right, "menu=パネルの画像をコピー"] = steps.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        let id = right.strip_prefix("right:panel=").ok_or("パネルの右クリックではありません")?;
        same_as_screen(&mut cx, win.into(), id, scale)?;
    }
    Ok(cx.update(|cx| {
        let me = f.read(cx);
        let d = me.dash.read(cx);
        let lay = layout_faults(cx.global::<ls_ui::probe::Probes>());
        let clip = cx.read_from_clipboard().map(|c| pasted(&c, scale)).unwrap_or_default();
        let dash = d.view_model(w, h, &mono);
        // 図に指を置いたときの説明（パネルごと。段 G2c-5b）
        let tip = |p: &ls_ui::model::screen::Panel| {
            (p.id.clone(), ls_ui::model::tip::all(&p.body).into_iter().map(|z| z.text).collect::<Vec<_>>())
        };
        let tips: std::collections::BTreeMap<_, _> = dash.panels.iter().map(tip).collect();
        let list = me.list().map(|l| l.read(cx).shown((w, h), cx, &mono));
        (json!({"head": me.head(), "tips": tips, "dash": dash, "list": list, "calc": calc, "master": me.master.read(cx).shown(cx), "strip": me.strip_shown(cx), "appbox": me.appbox_shown(cx), "typed": d.typed(cx), "clip": clip, "focus": focus, "files": files, "printed": cx.try_global::<scene::Printed>().map(|p| p.shown(scale))}), lay)
    }))
}

/// 押せる物の形の崩れ（評価関数。段 G2c-4a の採点で、同じ行の長い添え書きに押されて選ぶ欄が幅 0 に潰れたのを、字の突き合わせが見逃した）。
/// narrow: 幅か高さが 4px 未満に潰れた押せる物（押せる数 dr= の棒とロットの流れの棒 lg-lot= は値の大きさなので除く）。cut: 見えている範囲（送る箱の切り抜き）と縦では重なるのに、横に 4px より外へはみ出た押せる物
/// （縦の送りは人が送れば見えるが、横に切れた物は見えないまま。横に送れる所〈probe の Row::sideways〉の物は除く。4px までは札の内の余白が欠けるだけで字は欠けない〈1280 の編集の表の計のセルが 2px〉）。
/// どちらも名前の並び（cut は、はみ出した幅を添える）。
fn layout_faults(p: &ls_ui::probe::Probes) -> Value {
    let (mut narrow, mut cut) = (Vec::new(), Vec::new());
    for (id, b) in &p.0 {
        // 押せる数（dr=。view::panel::dr_id）は棒の長さ・高さが値なので、小さな値の棒は細くて当たり前（潰れではない）
        let value = id.starts_with("dr=") || id.starts_with("lg-lot=");
        if !value && (b.size.width < px(4.) || b.size.height < px(4.)) {
            narrow.push(id.clone());
            continue;
        }
        let Some(c) = p.1.get(id) else { continue };
        if p.2.contains(id) {
            continue;
        }
        let rows = b.bottom() > c.top() && b.top() < c.bottom();
        let out = f32::from(c.left() - b.left()).max(f32::from(b.right() - c.right()));
        if rows && out > 4. {
            cut.push(format!("{id}（{}px はみ出す）", out.round()));
        }
    }
    narrow.sort();
    cut.sort();
    json!({"narrow": narrow, "cut": cut})
}

/// 崩れのあった物だけを layout[大きさ][筋書き（筋書きの無い起こしたままの画面は ""）] に書く。
fn layout_of(out: &mut serde_json::Map<String, Value>, size: &str, act: &str, lay: Value) {
    if lay["narrow"].as_array().is_some_and(Vec::is_empty) && lay["cut"].as_array().is_some_and(Vec::is_empty) {
        return;
    }
    let m = out.entry(size.to_string()).or_insert_with(|| json!({}));
    m[act] = lay;
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = PathBuf::from(args.get(1).cloned().unwrap_or_else(|| "vm.json".into()));
    let arg = |n: &str| args.iter().position(|a| a == n).and_then(|i| args.get(i + 1)).cloned();
    let sizes: Vec<(f32, f32)> =
        arg("--sizes").unwrap_or_else(|| "1728x1152,1536x864,1280x720".into()).split(',').filter_map(parse_size).collect();
    let mut sc = scene::Scene::start();
    let mut by_size = serde_json::Map::new();
    let mut layout = serde_json::Map::new();
    let mut failed = 0;
    for &(w, h) in &sizes {
        let tag = format!("{}x{}", w as u32, h as u32);
        match dump(&sc, w, h, &[]) {
            Ok((vm, lay)) => {
                layout_of(&mut layout, &tag, "", lay);
                by_size.insert(tag, vm);
            }
            Err(e) => {
                eprintln!("{tag}: {e}");
                failed += 1;
            }
        }
    }
    let mut acts = serde_json::Map::new();
    if let Some(file) = arg("--acts") {
        let doc: Value =
            serde_json::from_slice(&std::fs::read(&file).expect("筋書きの表が読めません")).expect("筋書きの表が JSON ではありません");
        for (i, size) in doc["sizes"].as_array().into_iter().flatten().filter_map(Value::as_str).enumerate() {
            let Some((w, h)) = parse_size(size) else { continue };
            // 大きさごとに場面を起こし直す（Web の側と同じ）。使い回すと、前の大きさの筋書きが手元へ写したマスタが残り、
            // 「まだ写していない」から始まらない
            if i > 0 {
                sc = scene::Scene::start();
            }
            let mut by_act = serde_json::Map::new();
            for a in doc["acts"].as_array().into_iter().flatten() {
                let name = a["name"].as_str().unwrap_or("").to_string();
                let steps: Vec<String> =
                    a["steps"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
                match dump(&sc, w, h, &steps) {
                    Ok((vm, lay)) => {
                        layout_of(&mut layout, size, &name, lay);
                        by_act.insert(name, vm);
                    }
                    Err(e) => {
                        eprintln!("{size}「{name}」: {e}");
                        failed += 1;
                    }
                }
            }
            acts.insert(size.to_string(), Value::Object(by_act));
        }
    }
    let parse = parse_times(sc.backend.as_ref());
    drop(sc);
    let doc = json!({"sizes": by_size, "acts": acts, "layout": layout, "parse": parse});
    std::fs::write(&out, serde_json::to_string_pretty(&doc).unwrap()).expect("書けません");
    println!("{}", out.display());
    for p in &parse {
        println!("読み直し {}: {} バイト・{} ms", p["what"].as_str().unwrap_or(""), p["bytes"], p["ms"]);
    }
    if failed > 0 {
        std::process::exit(1);
    }
}

/// クリップボードの画像が、画面のパネル id の所と同じか（保存に替わったときは比べない）。
fn same_as_screen(cx: &mut HeadlessAppContext, win: gpui::AnyWindowHandle, id: &str, scale: f32) -> Result<(), String> {
    let clip = cx.update(|cx| cx.read_from_clipboard()).into_iter().flat_map(|c| c.into_entries());
    let Some(png) = clip.into_iter().find_map(|e| if let gpui::ClipboardEntry::Image(i) = e { Some(i.bytes) } else { None }) else {
        return Ok(());
    };
    let pic = image::load_from_memory(&png).map_err(|e| e.to_string())?.to_rgba8();
    // 知らせを閉じ、指を窓の外へやった画面と比べる（写す間は、どちらも画像に入れない）
    cx.update(ls_ui::save::close);
    let away = gpui::MouseMoveEvent { position: gpui::point(gpui::px(-1.), gpui::px(-1.)), ..Default::default() };
    cx.update_window(win, |_, window, cx| window.dispatch_event(gpui::PlatformInput::MouseMove(away), cx)).map_err(|e| e.to_string())?;
    cx.run_until_parked();
    let screen = cx.capture_screenshot(win).map_err(|e| e.to_string())?;
    let at =
        cx.update(|cx| cx.global::<ls_ui::probe::Probes>().0.get(ls_ui::shot::area(id).as_ref()).copied()).ok_or("パネルがありません")?;
    let [x, y] = [at.left(), at.top()].map(|v| (v.as_f32() * scale).floor() as u32);
    let bad = pic.enumerate_pixels().filter(|(i, j, p)| p.0[..3] != screen.get_pixel(x + i, y + j).0[..3]).count();
    if bad > 0 {
        return Err(format!("写した画像が、画面のパネルと {bad} 画素違います"));
    }
    Ok(())
}

/// クリップボードの中身（字。画像は「画像 幅×高さ」。論理の px）。
fn pasted(item: &gpui::ClipboardItem, scale: f32) -> String {
    let image = item.entries().iter().find_map(|e| match e {
        gpui::ClipboardEntry::Image(i) => {
            let [w, h] = scene::logical(&i.bytes, scale);
            Some(format!("画像 {w}×{h}"))
        }
        _ => None,
    });
    image.or_else(|| item.text()).unwrap_or_default()
}

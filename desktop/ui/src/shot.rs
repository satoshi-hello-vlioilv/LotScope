//! いま見えている画面を画像に写す（版 3.217.0。今の画面の hardcopy.js の capture・copy・save）。
//!
//! 画面を写せるのは、GPUI の試しの仕組み（`test-support` の `render_to_image`）だけ。使う所をこのファイルに閉じ込める
//! （GPUI の版を上げて使い方が変わっても、直すのは `pixels` だけ。ほかの所から呼ぶと下の試験が落ちる）。
//! 窓の絵を直に読み戻すので、ほかの窓が重なっていても、窓が画面の外にはみ出していても、画面のとおりに写る。

use crate::api::api;
use crate::{print, probe::Probes, save};
use gpui::{point, px, AnyWindowHandle, App, AsyncApp, Global, MouseMoveEvent, PlatformInput, SharedString, Task, Window};
use image::RgbaImage;
use std::time::{Duration, Instant};

/// 写した物をどうするか。
#[derive(Clone, Copy, PartialEq)]
pub enum To {
    Clip,
    File,
    /// 用紙 1 枚に
    Print,
}

/// 写す頼み（ダッシュボードが出し、画面の根が受ける）。
pub struct Ask {
    pub to: To,
    /// 写すパネル（id・題）。None は画面の全部
    pub panel: Option<(String, String)>,
    /// 指の下の見た目も、見えているまま写すか（キーで頼んだ時。引いている途中・図の説明もそのまま）
    pub still: bool,
}

/// クリップボードに入れる口。
pub type Put = fn(&mut App, RgbaImage, Vec<u8>) -> Task<Result<(), String>>;

/// キーの繰り返しの間は、いちばん長くて 1 秒（Windows の始まりの待ち）。これより空けば、離した知らせが来ていなくても押し直し
const HELD: Duration = Duration::from_millis(1100);

pub struct Shots {
    /// いま写す絵を描いているか（知らせを描かない）
    hide: bool,
    /// 写すキーが下がっているなら、最後に来た時
    down: Option<Instant>,
    /// クリップボードに入れる順番（次に配る番号・いまの番）
    line: [u64; 2],
    /// クリップボードに入れる口（道具が、入れられない PC の形に差し替える）
    pub put: Put,
    /// 印刷する口（道具が、印刷の窓の無い形に差し替える）
    pub print: print::Print,
    /// 印刷の窓を開いているか（閉じるまで次は開かない）
    printing: bool,
}

impl Global for Shots {}

pub fn install(cx: &mut App) {
    cx.set_global(Shots { hide: false, down: None, line: [0, 0], put: to_clipboard, print: print::native, printing: false });
}

/// いま写す絵を描いているか。すぐ下がる知らせは、この間は描かない（画像に残さない。写した後はそのまま出ている）。
pub fn hiding(cx: &App) -> bool {
    cx.try_global::<Shots>().is_some_and(|s| s.hide)
}

/// 写すキーが来た。→ 押し直したか（押し続けている間の繰り返しは false）
pub fn pressed(cx: &mut App) -> bool {
    let last = cx.global_mut::<Shots>().down.replace(Instant::now());
    afresh(last.map(|t| t.elapsed()))
}

/// 写すキーを離した。
pub fn released(cx: &mut App) {
    cx.global_mut::<Shots>().down = None;
}

/// 押し直したか（gap は、下がったままのキーが前に来てからの間。離していれば None）。
fn afresh(gap: Option<Duration>) -> bool {
    gap.is_none_or(|g| g > HELD)
}

/// クリップボードへ。Windows では、どのアプリにも貼れるように PNG と DIB の 2 つの形で置く（GPUI の口は PNG だけで、失敗も分からない）。
/// 形を組むのに時間が要り、ほかのアプリがつかんでいることもあるので、裏の糸で 5 回まで試す。
#[cfg(windows)]
fn to_clipboard(cx: &mut App, img: RgbaImage, _: Vec<u8>) -> Task<Result<(), String>> {
    cx.background_executor().spawn(async move {
        let data = arboard::ImageData { width: img.width() as usize, height: img.height() as usize, bytes: img.as_raw().into() };
        let mut left = 5;
        loop {
            left -= 1;
            match arboard::Clipboard::new().and_then(|mut c| c.set_image(data.clone())) {
                Err(_) if left > 0 => std::thread::sleep(Duration::from_millis(100)),
                got => return got.map_err(|e| e.to_string()),
            }
        }
    })
}

#[cfg(not(windows))]
fn to_clipboard(cx: &mut App, _: RgbaImage, png: Vec<u8>) -> Task<Result<(), String>> {
    let img = gpui::Image::from_bytes(gpui::ImageFormat::Png, png);
    cx.write_to_clipboard(gpui::ClipboardItem::new_image(&img));
    Task::ready(Ok(()))
}

/// 写すパネルの置き場の名前。
pub fn area(id: &str) -> SharedString {
    crate::probe::id("db-p", Some(id))
}

/// 指を at に動かした形にする（指の下の色を画像に残さないように、写す間だけ窓の外へ）。
fn move_to(at: gpui::Point<gpui::Pixels>, window: &mut Window, cx: &mut App) {
    let modifiers = window.modifiers();
    window.dispatch_event(PlatformInput::MouseMove(MouseMoveEvent { position: at, pressed_button: None, modifiers }), cx);
}

/// 写す前に描き直して（閉じたメニュー・知らせが残らない。still でなければ指の下の色も）、窓の絵を読み戻す。
/// 描き直した絵は窓にはまだ出ていないので、もう 1 度描くように頼んでおく。
fn pixels(window: &mut Window, cx: &mut App, panel: Option<&str>, still: bool) -> Result<RgbaImage, String> {
    let at = window.mouse_position();
    cx.global_mut::<Shots>().hide = true;
    // 動かすと、引いている途中の所が「放した」と受け取るので、still の間は触らない
    if !still {
        move_to(point(px(-1.), px(-1.)), window, cx);
    }
    window.refresh();
    window.draw(cx).clear(cx);
    let got = window.render_to_image();
    cx.global_mut::<Shots>().hide = false;
    if !still {
        move_to(at, window, cx);
    }
    window.refresh();
    let img = got.map_err(|e| e.to_string())?;
    let (size, scale) = (window.viewport_size(), window.scale_factor());
    let want = [size.width, size.height].map(|v| v.as_f32() * scale);
    if (img.width() as f32 - want[0]).abs() > 1.5 || (img.height() as f32 - want[1]).abs() > 1.5 {
        return Err(format!("絵の大きさが画面と違います（{}×{}）", img.width(), img.height()));
    }
    let cut = match panel {
        None => [0., 0., size.width.as_f32(), size.height.as_f32()],
        Some(id) => {
            let (id, p) = (area(id), cx.global::<Probes>());
            let b = p.0.get(id.as_ref()).zip(p.1.get(id.as_ref())).map(|(b, clip)| b.intersect(clip));
            b.map(|b| [b.left(), b.top(), b.right(), b.bottom()].map(|v| v.as_f32())).ok_or("パネルが見えていません")?
        }
    };
    finish(img, cut, scale)
}

/// 切り出して（cut は左・上・右・下。拡大する前の px）、透けない絵にする。何も描けていない絵は失敗にする。
fn finish(mut img: RgbaImage, cut: [f32; 4], scale: f32) -> Result<RgbaImage, String> {
    let (w, h) = (img.width() as f32, img.height() as f32);
    let [x, y] = [cut[0], cut[1]].map(|v| (v * scale).floor().max(0.));
    let (r, b) = ((cut[2] * scale).ceil().min(w), (cut[3] * scale).ceil().min(h));
    if r <= x || b <= y {
        return Err("パネルが見えていません".into());
    }
    let mut out = image::imageops::crop(&mut img, x as u32, y as u32, (r - x) as u32, (b - y) as u32).to_image();
    out.pixels_mut().for_each(|p| p.0[3] = 255);
    let first = *out.get_pixel(0, 0);
    if out.pixels().all(|p| *p == first) {
        return Err("何も描かれていない絵になりました".into());
    }
    Ok(out)
}

fn png(img: &RgbaImage) -> Result<Vec<u8>, String> {
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).map_err(|e| e.to_string())?;
    Ok(out.into_inner())
}

/// ファイルの名前（今の画面と同じ: アプリ_画面_パネル_日_時刻.png。画面とパネルの名の空白と使えない字は抜く）。
fn name(app: &str, screen: &str, panel: Option<&str>, now: chrono::NaiveDateTime) -> String {
    let what = format!("{screen}{}", panel.map(|p| format!("_{p}")).unwrap_or_default());
    let what: String = what.chars().filter(|c| !c.is_whitespace() && !"\\/:*?\"<>|".contains(*c)).collect();
    save::safe(&format!("{app}_{what}_{}.png", now.format("%Y%m%d_%H%M%S")))
}

/// 写して、クリップボードかファイルへ（済んだこと・失敗は、右下の知らせに出る）。
/// 絵はすぐ写すので、続けて頼んでも頼んだ時の画面になる。待つのはクリップボードに入れる順番だけ。
pub fn take(ask: Ask, app: &str, screen: &str, win: AnyWindowHandle, cx: &mut App) {
    let title = ask.panel.as_ref().map(|p| p.1.as_str());
    let now = chrono::Local::now().naive_local();
    let name = name(app, screen, title, now);
    let words = print::caption(app, screen, now);
    if ask.to == To::Print && std::mem::replace(&mut cx.global_mut::<Shots>().printing, true) {
        return;
    }
    let hold = api(cx).hold();
    cx.spawn(async move |cx| {
        let to = ask.to;
        let done = shoot(ask, name, words, win, cx).await;
        if to == To::Print {
            cx.update(|cx| cx.global_mut::<Shots>().printing = false);
        }
        if let Err(e) = done {
            cx.update(|cx| save::wrong(cx, format!("画面の絵を読み取れませんでした（{e}）。もう一度お試しください。")));
        }
        drop(hold);
    })
    .detach();
}

async fn shoot(ask: Ask, name: String, words: [String; 2], win: AnyWindowHandle, cx: &mut AsyncApp) -> Result<(), String> {
    let panel = ask.panel.as_ref().map(|p| p.0.as_str());
    let once =
        |cx: &mut AsyncApp| win.update(cx, |_, window, cx| pixels(window, cx, panel, ask.still)).unwrap_or_else(|e| Err(e.to_string()));
    let img = match once(cx) {
        Ok(img) => img,
        // 絵を描く装置が入れ替わった直後（スリープから戻った時など）は、描き直せば写る
        Err(_) => {
            cx.background_executor().timer(Duration::from_millis(400)).await;
            once(cx)?
        }
    };
    let (mut head, mut why) = (String::new(), String::new());
    if ask.to == To::Print {
        let [left, right] = words;
        let sheet = print::Sheet { img: img.clone(), left, right };
        let owner = win.update(cx, |_, window, _| print::owner(window)).ok().flatten();
        let sent = cx.update(|cx| (cx.global::<Shots>().print)(cx, owner, sheet));
        match sent.await {
            Ok(to) => {
                if let Some(to) = to {
                    cx.update(|cx| save::done(cx, "印刷に送りました", to.clone(), &format!("印刷に送りました（{to}）")));
                }
                return Ok(());
            }
            Err(e) => (head, why) = ("印刷できないので、画像で保存しました".into(), format!("{e}。")),
        }
    }
    let mine = (ask.to == To::Clip).then(|| {
        cx.update(|cx| {
            let next = &mut cx.global_mut::<Shots>().line[0];
            *next += 1;
            *next - 1
        })
    });
    let what = if ask.panel.is_some() { "パネル" } else { "画面" };
    let made = cx.background_executor().spawn(async move { png(&img).map(|p| (img, p)) }).await;
    if head.is_empty() {
        head = format!("{what}の画像を保存しました");
    }
    if let Some(n) = mine {
        while cx.update(|cx| cx.global::<Shots>().line[1]) != n {
            cx.background_executor().timer(Duration::from_millis(20)).await;
        }
        let got = match &made {
            Ok((img, png)) => cx.update(|cx| (cx.global::<Shots>().put)(cx, img.clone(), png.clone())).await,
            Err(_) => Ok(()),
        };
        cx.update(|cx| cx.global_mut::<Shots>().line[1] += 1);
        match got {
            Ok(()) if made.is_ok() => {
                cx.update(|cx| copied(cx, what, ask.panel.map(|p| p.1)));
                return Ok(());
            }
            Ok(()) => {}
            Err(e) => {
                head = "コピーできないので、ファイルに保存しました".into();
                why = format!("クリップボードに入れられませんでした（{e}）。");
            }
        }
    }
    save::image(cx, head, name, made?.1, why).await;
    Ok(())
}

/// コピーできた知らせ。ほかの知らせに添えるときは、どれをいつ写したかを 1 行に入れる（続けてコピーしても、替わったと分かる）。
fn copied(cx: &mut App, what: &str, title: Option<String>) {
    let which = title.as_ref().map_or("画面の画像".into(), |t| format!("「{t}」の画像"));
    let brief = format!("{which}をコピーしました（{}）", chrono::Local::now().format("%H:%M:%S"));
    let words = format!("{}Excel・メール・チャットに貼り付けられます。", title.map(|t| t + "\n").unwrap_or_default());
    save::done(cx, &format!("{what}の画像をコピーしました"), words, &brief);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 画素の色が置き場（x, y）の絵。
    fn sheet(w: u32, h: u32) -> RgbaImage {
        RgbaImage::from_fn(w, h, |x, y| image::Rgba([x as u8, y as u8, 7, 0]))
    }

    #[test]
    fn cuts_the_panel_at_any_scale() {
        // 左上は切り捨て・右下は切り上げ（枠の線を欠かさない）
        for (scale, at, size) in [(1., [10, 20], (31, 11)), (1.25, [12, 25], (39, 13)), (1.5, [15, 30], (46, 16))] {
            let img = finish(sheet(120, 90), [10.2, 20.2, 40.5, 30.4], scale).unwrap();
            assert_eq!((img.width(), img.height()), size, "{scale}");
            assert_eq!(img.get_pixel(0, 0).0, [at[0], at[1], 7, 255], "{scale}");
        }
        // 一部がはみ出したパネルは見えている所だけ・全部が外なら失敗
        let img = finish(sheet(100, 80), [-5., 60., 30., 200.], 1.).unwrap();
        assert_eq!((img.width(), img.height()), (30, 20));
        assert!(finish(sheet(100, 80), [0., 90., 30., 120.], 1.).is_err());
        assert!(finish(sheet(100, 80), [10., 10., 10., 40.], 1.).is_err());
    }

    #[test]
    fn a_blank_picture_is_a_failure() {
        assert!(finish(RgbaImage::new(20, 20), [0., 0., 20., 20.], 1.).is_err());
    }

    #[test]
    fn names_the_file_like_the_web() {
        let now = chrono::NaiveDate::from_ymd_opt(2026, 12, 29).unwrap().and_hms_opt(9, 5, 7).unwrap();
        assert_eq!(name("LotScope", "ダッシュ ボード", Some("仕掛: a/b"), now), "LotScope_ダッシュボード_仕掛ab_20261229_090507.png");
        assert_eq!(name("LotScope", "品質異常", None, now), "LotScope_品質異常_20261229_090507.png");
    }

    #[test]
    fn a_held_key_takes_one_picture() {
        let ms = |v| Some(Duration::from_millis(v));
        // 押し続け（速い繰り返し・繰り返しの始まり 1 秒まで）
        assert!(!afresh(ms(33)) && !afresh(ms(1000)));
        // 離してから押した・離した知らせが来ないまま（窓を替えた時など）しばらくして押した
        assert!(afresh(None) && afresh(ms(1200)));
    }

    #[test]
    fn writes_a_png() {
        let bytes = png(&sheet(3, 2)).unwrap();
        assert_eq!(image::load_from_memory(&bytes).unwrap().to_rgba8(), sheet(3, 2));
    }

    /// GPUI の試しの仕組みは製品の窓にも入る。写す所のほかから使わない。
    #[test]
    fn test_support_stays_here() {
        fn walk(dir: &std::path::Path, bad: &mut Vec<String>) {
            for e in std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()) {
                if e.is_dir() {
                    walk(&e, bad);
                } else if !e.ends_with("shot.rs") {
                    let text = std::fs::read_to_string(&e).unwrap();
                    let names = ["render_to_image", "simulate_", "TestAppContext", "HeadlessAppContext", "set_scale_factor"];
                    bad.extend(names.iter().filter(|n| text.contains(**n)).map(|n| format!("{}: {n}", e.display())));
                }
            }
        }
        let mut bad = Vec::new();
        walk(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut bad);
        assert_eq!(bad, Vec::<String>::new());
    }
}

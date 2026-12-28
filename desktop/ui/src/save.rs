//! ファイルの書き出し（版 3.212.0）。どの画面から書き出しても、同じ所に置き、同じ知らせを出す。
//!
//! 今の画面は、窓（WebView）がブラウザのダウンロードと同じ形で「ダウンロード」へ置く。GPUI の窓には無いので、ここで置く:
//! 同じ名前があれば上書きせず「名前 (1).xlsx」にする。途中の様子・置いた場所・失敗は、1 つの知らせ（view::saved）に出す。

use crate::model::setfile;
use crate::model::xlsx::{self, Sheet};
use gpui::{App, AsyncApp, Global};
use serde_json::Value;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

/// 知らせの中身。
#[derive(Clone, Debug, PartialEq)]
pub enum Note {
    /// 書き出している途中（題・いまの様子・進み 0〜1）
    Busy {
        title: String,
        now: String,
        part: f32,
    },
    /// 置いた（場所の全文・足元の 1 行）
    Done {
        path: PathBuf,
        msg: String,
    },
    Fail(String),
    /// 設定を入れ替えた結果（題・訳）。undo は「元に戻す」を出すか
    Read {
        ok: bool,
        title: String,
        words: String,
        undo: bool,
    },
}

/// 置く場所と、いまの知らせ（窓に 1 つ）。
pub struct Saving {
    dir: Option<PathBuf>,
    note: Option<Note>,
    /// 書き出しの番号（やめた書き出しの続きを捨てる）
    turn: u64,
    /// 次に選んだことにするファイル（撮影と突き合わせの道具だけ。選ぶ窓は出せない）
    given: Option<PathBuf>,
    /// いまの知らせの「元に戻す」がすること
    undo: Option<Undo>,
}

pub type Undo = Box<dyn FnOnce(&mut App)>;

impl Global for Saving {}

/// 置く場所を決める（ふつうは利用者の「ダウンロード」。撮影の道具は作業フォルダ）。
pub fn install(cx: &mut App, dir: Option<PathBuf>) {
    cx.set_global(Saving { dir, note: None, turn: 0, given: None, undo: None });
}

pub fn downloads() -> Option<PathBuf> {
    dirs::download_dir().or_else(|| dirs::home_dir().map(|h| h.join("Downloads")))
}

pub fn note(cx: &App) -> Option<Note> {
    cx.global::<Saving>().note.clone()
}

/// 書き出している途中か（終わるまで次は始めない）。
pub fn busy(cx: &App) -> bool {
    matches!(cx.global::<Saving>().note, Some(Note::Busy { .. }))
}

fn put(cx: &mut App, note: Option<Note>) {
    let s = cx.global_mut::<Saving>();
    (s.note, s.undo) = (note, None);
    cx.refresh_windows();
}

/// 書き出しを始める。→ この書き出しの番号（ほかの書き出しの途中なら None）
pub fn begin(cx: &mut App, title: &str) -> Option<u64> {
    if busy(cx) {
        return None;
    }
    cx.global_mut::<Saving>().turn += 1;
    put(cx, Some(Note::Busy { title: title.into(), now: "元の行を読んでいます".into(), part: 0. }));
    Some(cx.global::<Saving>().turn)
}

/// いまの様子を替える。→ 続けてよいか（やめたら false）
pub fn step(cx: &mut App, turn: u64, words: String, done: f32) -> bool {
    if cx.global::<Saving>().turn != turn || !busy(cx) {
        return false;
    }
    if let Some(Note::Busy { now, part, .. }) = &mut cx.global_mut::<Saving>().note {
        (*now, *part) = (words, done);
    }
    cx.refresh_windows();
    true
}

/// 知らせを閉じる（途中なら書き出しをやめる）。
pub fn close(cx: &mut App) {
    cx.global_mut::<Saving>().turn += 1;
    put(cx, None);
}

/// 済んだ知らせを下げる（書き出している途中の知らせは残す）。
pub fn settled(cx: &mut App) {
    if !busy(cx) && note(cx).is_some() {
        close(cx);
    }
}

/// 置いた知らせの足元の 1 行を替える。
pub fn tell(cx: &mut App, words: &str) {
    if let Some(Note::Done { msg, .. }) = &mut cx.global_mut::<Saving>().note {
        *msg = words.into();
        cx.refresh_windows();
    }
}

/// 書き出せなかった訳を出す。訳に次の手が無ければ足す。
pub fn fail(cx: &mut App, turn: u64, mut words: String) {
    if cx.global::<Saving>().turn == turn {
        if !words.contains("ください") {
            words += "もう一度出力してください。";
        }
        put(cx, Some(Note::Fail(words)));
    }
}

/// シートを組んで Excel のファイルに置き、知らせを出す（組むのは裏の糸）。
pub async fn excel(cx: &mut AsyncApp, turn: u64, name: String, make: impl FnOnce() -> Vec<Sheet> + Send + 'static) {
    if !cx.update(|cx| step(cx, turn, "Excel のファイルを組んでいます".into(), 1.)) {
        return;
    }
    let build = async move { xlsx::build(&make()).map_err(|e| format!("Excel のファイルを組めませんでした（{e}）。")) };
    let bytes = cx.background_executor().spawn(build).await;
    place(cx, turn, name, bytes).await;
}

/// 組んだ中身を置き、知らせを出す。
async fn place(cx: &mut AsyncApp, turn: u64, name: String, bytes: Result<Vec<u8>, String>) {
    // 組んでいる間にやめたら置かない
    let Some(dir) = cx.update(|cx| (cx.global::<Saving>().turn == turn).then(|| cx.global::<Saving>().dir.clone())) else { return };
    let put_file = async move { file(&dir.ok_or("「ダウンロード」のフォルダが見つかりません。")?, &name, &bytes?) };
    let got = cx.background_executor().spawn(put_file).await;
    cx.update(|cx| match got {
        // 置いている間に閉じても、置いた場所は知らせる
        Ok(path) => put(cx, Some(Note::Done { path, msg: String::new() })),
        Err(e) => fail(cx, turn, e),
    });
}

/// 設定を JSON のファイルに書き出す（すぐ終わるので、途中の知らせは出さない）。
pub fn settings(cx: &mut App, kind: &str, items: &[Value], name: &str) {
    if busy(cx) {
        return;
    }
    cx.global_mut::<Saving>().turn += 1;
    let (turn, name) = (cx.global::<Saving>().turn, safe(name));
    let text = setfile::write(kind, items, &chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true));
    let hold = crate::api::api(cx).hold();
    cx.spawn(async move |cx| {
        place(cx, turn, name, Ok(text.into_bytes())).await;
        drop(hold);
    })
    .detach();
}

/// 設定を入れ替えた結果を出す（書き出している途中なら、その知らせを残す）。
pub fn read(cx: &mut App, ok: bool, title: &str, words: String, undo: Option<Undo>) {
    if !busy(cx) {
        put(cx, Some(Note::Read { ok, title: title.into(), words, undo: undo.is_some() }));
        cx.global_mut::<Saving>().undo = undo;
    }
}

/// 設定のファイルを読めなかった知らせ（どの入口から読んでも同じ形）。
pub fn unread(cx: &mut App, words: String) {
    read(cx, false, "読み込めませんでした", words, None);
}

/// 知らせの「元に戻す」。
pub fn undo(cx: &mut App) {
    let go = cx.global_mut::<Saving>().undo.take();
    close(cx);
    if let Some(go) = go {
        go(cx);
    }
}

/// 次に選んだことにするファイル（道具が使う）。
pub fn give(cx: &mut App, path: PathBuf) {
    cx.global_mut::<Saving>().given = Some(path);
}

/// 設定のファイルを選んで読む。選ばずに閉じたら None。
pub async fn pick(cx: &mut AsyncApp, kind: Option<&str>, what: &str) -> Option<Result<Vec<Value>, String>> {
    let path = match cx.update(|cx| cx.global_mut::<Saving>().given.take()) {
        Some(p) => p,
        None => {
            let ask = gpui::PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("読み込む".into()) };
            match cx.update(|cx| cx.prompt_for_paths(ask)).await {
                Ok(Ok(got)) => got?.into_iter().next()?,
                Ok(Err(e)) => return Some(Err(format!("ファイルを選ぶ窓を開けませんでした（{e}）"))),
                Err(_) => return None,
            }
        }
    };
    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let bytes = cx.background_executor().spawn(async move { std::fs::read(path) }).await;
    Some(match bytes {
        Ok(b) => setfile::read(&String::from_utf8_lossy(&b), &name, kind, what),
        Err(e) => Err(format!("「{name}」を開けませんでした（{e}）")),
    })
}

/// ファイル名に使えない字を _ にする。
pub fn safe(name: &str) -> String {
    name.chars().map(|c| if "\\/:*?\"<>|".contains(c) || c.is_control() { '_' } else { c }).collect()
}

/// フォルダに置く。同じ名前があれば「名前 (1).xlsx」。途中で書けなくなったら、書きかけを残さない。
fn file(dir: &Path, name: &str, bytes: &[u8]) -> Result<PathBuf, String> {
    let no = |e: std::io::Error| {
        format!("{} に書き込めませんでした（{e}）。空きと書き込みの権限を確かめて、もう一度出力してください。", dir.display())
    };
    std::fs::create_dir_all(dir).map_err(no)?;
    let (stem, ext) = name.rsplit_once('.').unwrap_or((name, ""));
    let numbered = |k: usize| if k == 0 { name.to_string() } else { format!("{stem} ({k}).{ext}") };
    for path in (0..1000).map(|k| dir.join(numbered(k))) {
        let mut f = match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(f) => f,
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(no(e)),
        };
        if let Err(e) = f.write_all(bytes).and_then(|_| f.sync_all()) {
            drop(f);
            let _ = std::fs::remove_file(&path);
            return Err(no(e));
        }
        return Ok(path);
    }
    Err(format!("{} に同じ名前のファイルが多すぎます。", dir.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_overwrites_a_file() {
        let dir = std::env::temp_dir().join(format!("tpa-save-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let names: Vec<String> = [b"a", b"b", b"c"]
            .iter()
            .map(|b| file(&dir, "一覧_20261228-0900.xlsx", *b).unwrap().file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["一覧_20261228-0900.xlsx", "一覧_20261228-0900 (1).xlsx", "一覧_20261228-0900 (2).xlsx"]);
        assert_eq!(std::fs::read(dir.join(&names[0])).unwrap(), b"a");
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(safe("仕掛: a/b*?"), "仕掛_ a_b__");
    }
}

//! ファイルの書き出し（版 3.212.0）。どの画面から書き出しても、同じ所に置き、同じ知らせを出す。
//!
//! 今の画面は、窓（WebView）がブラウザのダウンロードと同じ形で「ダウンロード」へ置く。GPUI の窓には無いので、ここで置く:
//! 同じ名前があれば上書きせず「名前 (1).xlsx」にする。途中の様子・置いた場所・失敗は、1 つの知らせ（view::saved）に出す。

use crate::model::xlsx::{self, Sheet};
use gpui::{App, AsyncApp, Global};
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
}

/// 置く場所と、いまの知らせ（窓に 1 つ）。
pub struct Saving {
    dir: Option<PathBuf>,
    note: Option<Note>,
    /// 書き出しの番号（やめた書き出しの続きを捨てる）
    turn: u64,
}

impl Global for Saving {}

/// 置く場所を決める（ふつうは利用者の「ダウンロード」。撮影の道具は作業フォルダ）。
pub fn install(cx: &mut App, dir: Option<PathBuf>) {
    cx.set_global(Saving { dir, note: None, turn: 0 });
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
    cx.global_mut::<Saving>().note = note;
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
    let bytes = cx.background_executor().spawn(async move { xlsx::build(&make()) }).await;
    // 組んでいる間にやめたら置かない
    let Some(dir) = cx.update(|cx| (cx.global::<Saving>().turn == turn).then(|| cx.global::<Saving>().dir.clone())) else { return };
    let put_file = async move {
        let bytes = bytes.map_err(|e| format!("Excel のファイルを組めませんでした（{e}）。"))?;
        file(&dir.ok_or("「ダウンロード」のフォルダが見つかりません。")?, &name, &bytes)
    };
    let got = cx.background_executor().spawn(put_file).await;
    cx.update(|cx| match got {
        // 置いている間に閉じても、置いた場所は知らせる
        Ok(path) => put(cx, Some(Note::Done { path, msg: String::new() })),
        Err(e) => fail(cx, turn, e),
    });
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

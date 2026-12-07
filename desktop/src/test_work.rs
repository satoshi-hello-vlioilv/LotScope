//! 試験の作業場所（/tmp/da-*）の片づけの係（版 3.134.0 の作った後の採点の割れ 1〜3・5）。lib の試験（lot.rs）・exe の試験（main.rs）・
//! 突き合わせの試験（tests/common/mod.rs の work()）が同じこの係を使い、片づけの決まりを 1 つにする:
//! - 手放すと（Drop）、この下に書く背景の糸（写しの係〈mirror〉・心拍〈presence〉）を止めて終わるのを待ち（最大 10 秒）、それから消す。
//!   止めないと、周回の終わりの <キー>.state.json の書き込みが消した置き場を作り直す（版 3.134.0 の根）
//! - 試験が落ちた回（std::thread::panicking）と TPA_KEEP_WORK=1 のときは消さずに残し、場所を言う（落ちた回に中身を見るため）。
//!   知らせは標準エラーへ直に書く（eprintln! と違い cargo test の出力の取り込みを通らないので、通った回の TPA_KEEP_WORK=1 も見える）
//! - Windows は開いたままのファイルを消せないので、消し損ねたら少し待って 1 度だけ消し直し、それでも残れば場所を言う
//! - 道は揃えてから比べる（under）: Windows の temp_dir の 8.3 の短い名前（RUNNER~1）と長い名前・シンボリックリンクの別名
//!
//! 試験と撮る道具の組み（cfg(any(test, feature = "testing"))）だけで、配る窓には入らない。

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// 背景の糸の終わりを待つ期限
pub const WAIT: Duration = Duration::from_secs(10);

/// 試験の作業場所。作るときに前の回の残りを消し、手放すときに片づける（finish）。呼ぶ側は &work・work.join(..) のまま（Deref）
pub struct TestWork(PathBuf);

impl TestWork {
    /// dir を作り直して持つ（前の回の残りは消す）
    pub fn new(dir: impl Into<PathBuf>) -> TestWork {
        let d = dir.into();
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap_or_else(|e| panic!("試験の作業場所を作れません: {}: {e}", d.display()));
        TestWork(d)
    }
}

impl std::ops::Deref for TestWork {
    type Target = PathBuf;
    fn deref(&self) -> &PathBuf {
        &self.0
    }
}

impl AsRef<Path> for TestWork {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

impl Drop for TestWork {
    fn drop(&mut self) {
        finish(&self.0, &|| false);
    }
}

/// 作業場所を片づける（TestWork の Drop と Lot::remove_test_work の共通の道）。busy は呼ぶ側だけが知る糸（待つ間 true）
pub fn finish(dir: &Path, busy: &dyn Fn() -> bool) {
    quiet(dir, busy, WAIT);
    if let Some(why) = keep_reason(std::thread::panicking(), std::env::var("TPA_KEEP_WORK").ok().as_deref()) {
        if dir.exists() {
            say(&format!("試験の作業場所を残しました（{why}）: {}", dir.display()));
        }
        return;
    }
    if std::fs::remove_dir_all(dir).is_err() && dir.exists() {
        std::thread::sleep(Duration::from_millis(100));
        let _ = std::fs::remove_dir_all(dir);
    }
    if dir.exists() {
        say(&format!("試験の作業場所を消せませんでした（開いたままのファイル）: {}", dir.display()));
    }
}

/// 残す理由（落ちた回・TPA_KEEP_WORK=1）。無ければ消す
pub fn keep_reason(panicking: bool, keep_env: Option<&str>) -> Option<&'static str> {
    if panicking {
        Some("試験が落ちた")
    } else if keep_env == Some("1") {
        Some("TPA_KEEP_WORK=1")
    } else {
        None
    }
}

/// dir の下に書く背景の糸を止め、終わるのを最大 timeout 待つ（写しの係は止める印を立てる。心拍の糸は書き終えるのを待つ）
pub fn quiet(dir: &Path, busy: &dyn Fn() -> bool, timeout: Duration) {
    crate::mirror::stop_under(dir, Duration::ZERO);
    let t0 = Instant::now();
    while (busy() || crate::mirror::running_under(dir) || crate::presence::beating_under(dir)) && t0.elapsed() < timeout {
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// child が dir の下か。綴りのままで外れたら、両方の道を揃えて（settle）比べ直す
pub fn under(child: &Path, dir: &Path) -> bool {
    child.starts_with(dir) || settle(child).starts_with(settle(dir))
}

/// 道を揃える: 在る一番近い親を canonicalize し、残りの部品を足す。Windows の canonicalize は 8.3 の短い名前を長い名前にし、
/// 頭を \\?\ にそろえる（比べる両方がこの道を通るので、頭の形も同じになる）。Linux はシンボリックリンクをたどる。
/// どの親も在らなければ（相対の道など）そのまま
pub fn settle(p: &Path) -> PathBuf {
    let mut rest = vec![];
    let mut cur = p;
    loop {
        if let Ok(c) = std::fs::canonicalize(cur) {
            let mut out = c;
            for r in rest.iter().rev() {
                out.push(r);
            }
            return out;
        }
        match (cur.parent(), cur.file_name()) {
            (Some(par), Some(name)) => {
                rest.push(name.to_os_string());
                cur = par;
            }
            _ => return p.to_path_buf(),
        }
    }
}

#[cfg(test)]
thread_local! {
    /// 試験だけ: 知らせを標準エラーでなくここへ集める（落ちた回の知らせを確かめる試験。その糸だけ）
    static NOTES: std::cell::RefCell<Option<Vec<String>>> = const { std::cell::RefCell::new(None) };
}

/// 知らせを標準エラーへ直に書く（cargo test の取り込みを通らない: 通った回も見える）
fn say(line: &str) {
    #[cfg(test)]
    if NOTES.with(|n| n.borrow_mut().as_mut().map(|v| v.push(line.to_string())).is_some()) {
        return;
    }
    use std::io::Write;
    let _ = writeln!(std::io::stderr(), "{line}");
}

#[cfg(test)]
mod tests {
    //! 片づけを見張る試験（目録 guards の test-work）。変異: Drop を外す（M1）・quiet の stop_under を外す（M3）・
    //! keep の判定を外す（落ちた回も消す）・under の settle を外す（別名の道で止まらない）で、それぞれ落ちる
    use super::*;
    use crate::mirror::DbMirror;
    use std::sync::Arc;

    /// TPA_KEEP_WORK=1 で流した回（残すのが決まり）
    fn keeping() -> bool {
        std::env::var("TPA_KEEP_WORK").is_ok_and(|v| v == "1")
    }

    fn tmp(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("da-testwork-{name}-{}", std::process::id()))
    }

    /// 写す元（作業場所の外に置く: 片づけの後も届く元で周回を回す）
    fn source(dir: &Path) -> PathBuf {
        let p = dir.join("src.sqlite3");
        let c = rusqlite::Connection::open(&p).unwrap();
        c.execute_batch("CREATE TABLE t (a TEXT); INSERT INTO t VALUES ('x');").unwrap();
        p
    }

    /// 背景の糸を起こし、最初の周回（cache に <キー>.state.json を書く）を終えた写しの係
    fn started(src: &Path, cache: &Path) -> Arc<DbMirror> {
        let m = DbMirror::new("k", &src.display().to_string(), cache, 60, 36.0);
        assert!(m.start());
        m.wait_first(Duration::from_secs(30));
        assert!(cache.join("k.state.json").exists() && m.running(), "最初の周回で周回の様子を書いた");
        m
    }

    #[test]
    fn dropping_the_work_removes_it() {
        let d = tmp("drop");
        {
            let w = TestWork::new(&d);
            std::fs::create_dir_all(w.join("a").join("b")).unwrap();
            std::fs::write(w.join("a").join("b").join("c.txt"), "x").unwrap();
        }
        let left = d.exists();
        let _ = std::fs::remove_dir_all(&d);
        assert_eq!(left, keeping(), "手放すと消える（TPA_KEEP_WORK=1 なら残す）");
    }

    #[test]
    fn a_failed_test_keeps_the_work_and_says_where() {
        let d = tmp("panic");
        NOTES.with(|n| *n.borrow_mut() = Some(vec![]));
        let r = std::panic::catch_unwind(|| {
            let w = TestWork::new(&d);
            std::fs::write(w.join("x.txt"), "x").unwrap();
            panic!("わざと落とす（片づけの試験）");
        });
        let notes = NOTES.with(|n| n.borrow_mut().take()).unwrap();
        let kept = d.join("x.txt").exists();
        let _ = std::fs::remove_dir_all(&d);
        assert!(r.is_err());
        assert!(kept, "落ちた回は残す");
        assert_eq!(notes, vec![format!("試験の作業場所を残しました（試験が落ちた）: {}", d.display())], "場所を言う");
    }

    #[test]
    fn the_keep_reason_is_one_rule() {
        assert_eq!(keep_reason(true, None), Some("試験が落ちた"));
        assert_eq!(keep_reason(true, Some("1")), Some("試験が落ちた"));
        assert_eq!(keep_reason(false, Some("1")), Some("TPA_KEEP_WORK=1"));
        assert_eq!(keep_reason(false, Some("0")), None);
        assert_eq!(keep_reason(false, None), None);
    }

    /// 写しの係を止めてから消す: 止めないと、次の周回（wake で起こし、周回と同じ refresh をこの糸で通す）の書き込みが
    /// 消した作業場所を作り直す
    #[test]
    fn the_mirrors_under_the_work_are_stopped_before_it_is_removed() {
        let outside = TestWork::new(tmp("src"));
        let src = source(&outside);
        let d = tmp("mirror");
        let m = {
            let w = TestWork::new(&d);
            started(&src, &w.join("local").join("db_cache"))
        };
        let state = d.join("local").join("db_cache").join("k.state.json");
        let _ = std::fs::remove_file(&state); // TPA_KEEP_WORK=1 で残した回も、書き直さないことを見る
        m.wake();
        m.refresh();
        let (back, rewritten) = (d.exists(), state.exists());
        let _ = std::fs::remove_dir_all(&d);
        assert!(!rewritten && back == keeping(), "止めた写しの係が、消した作業場所を作り直した");
        assert!(!m.running(), "止める印で背景の糸が抜ける");
    }

    /// 別名の道（Linux のシンボリックリンク。Windows の 8.3 の短い名前と長い名前の代わり）で覚えた係も、本当の道の片づけで止まる
    #[cfg(unix)]
    #[test]
    fn a_mirror_under_another_name_of_the_work_is_stopped() {
        let outside = TestWork::new(tmp("src2"));
        let src = source(&outside);
        let w = TestWork::new(tmp("alias"));
        let real = w.join("real");
        std::fs::create_dir_all(&real).unwrap();
        let alias = outside.join("alias");
        std::os::unix::fs::symlink(&real, &alias).unwrap();
        let m = started(&src, &alias.join("db_cache"));
        assert!(!alias.join("db_cache").starts_with(&real) && under(&alias.join("db_cache"), &real), "綴りは外れ、揃えると下");
        assert!(under(&alias.join("まだ無い").join("x"), &real), "まだ無い道も在る親で揃える");
        assert_eq!(crate::mirror::stop_under(&real, WAIT), 1, "別名で覚えた係も止める");
        assert!(!m.running());
    }

    /// 片づけの係を使わない試験の作業場所が lib・exe の試験に無い（漏れない形の見張り）: 試験の mod の temp_dir() は TestWork::new の中だけ
    #[test]
    fn the_tests_make_their_work_with_this_keeper() {
        // 試験の mod を中に書く物は mod tests { より下、mod tests; で別のファイルにした物（版 3.143.0 の lot/tests.rs）は全部
        let inline = |name: &'static str, text: &'static str| {
            (name, &text[text.find("mod tests {").unwrap_or_else(|| panic!("{name}: 試験の mod"))..])
        };
        for (name, tests) in [inline("src/main.rs", include_str!("main.rs")), ("src/lot/tests.rs", include_str!("lot/tests.rs"))] {
            let bare: Vec<&str> = tests.lines().filter(|l| l.contains("temp_dir()") && !l.contains("TestWork::new(")).collect();
            assert!(bare.is_empty(), "{name}: 片づけの係（TestWork）を通らない作業場所: {bare:#?}");
        }
    }
}

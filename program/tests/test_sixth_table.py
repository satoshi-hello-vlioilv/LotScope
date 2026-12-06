"""版 3.130.0（不要なファイルの整理の 2 回目）の門: 消した物の幹を名指す所が 0（採点「不要なファイルの整理（2 回目）」（program/docs/SCORING_RECORDS.md の行）の first_fixes 1）。

段 ⑤ の門（test_fifth_table.py）は拡張子つきの名だけを見る。ここは拡張子の無い幹（tests/fixtures/sixth_removed.json の stems。採点の記録の名・
設計書の名・作り物の名・窓の関数の名）を、git が追跡しているファイルの中から探す。「決め方: …/2026-11-○○ の P」のような拡張子の無い形も数える。
幹は前が字・数字・_・-・. でなく、後ろが字・数字・_・- でない所だけで当たる（2026-11-stage5.json は当たり、2026-11-stage4d-probe は当たらない）。
例外は歴史の節だけ（段 ⑤ の門と同じ）:
- 文書（*.md）の印 `<!-- history -->` 〜 `<!-- /history -->` の中（畳んだ採点の記録 docs/SCORING_RECORDS.md の表・棚卸しの記録）
- 更新履歴（program/app/version.py の CHANGELOG・焼いた program/app/changelog.json）
- 採点の記録（program/tools/ui-proposals）・段 ⑤ の名の表（fifth_removed.json。消した名の並び）・試験と道具の目録の removed（test_catalog.json）
- 焼いた表（desktop/tests/baked の books.json 以外）
- この門の試験と名の表そのもの
名を 1 つ戻すと落ちる（test_a_stem_put_back_is_found）。app を import しない（標準の部品だけ）
"""

import json
import re
import subprocess
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
TABLE = ROOT / "program" / "tests" / "fixtures" / "sixth_removed.json"
REMOVED = json.loads(TABLE.read_text(encoding="utf-8"))
STEMS = tuple(REMOVED["stems"])
STEM_RE = re.compile(r"(?<![\w.-])(" + "|".join(map(re.escape, sorted(STEMS, key=len, reverse=True))) + r")(?![\w-])")
SELF = "program/tests/test_sixth_table.py"
HISTORY = re.compile(r"<!-- history -->.*?<!-- /history -->", re.S)
EXEMPT = (SELF, "program/tests/fixtures/sixth_removed.json", "program/tests/fixtures/fifth_removed.json",
          "program/tests/fixtures/test_catalog.json",   # 目録の removed（版 3.131.0。消した物の記録）
          "program/app/version.py", "program/app/changelog.json")
EXEMPT_DIRS = ("program/tools/ui-proposals/",)


def run(cmd):
    return subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True, check=False)


def has_git():
    r = run(["git", "rev-parse", "--is-inside-work-tree"])
    return r.returncode == 0 and r.stdout.strip() == "true"


def found_in(path: str, text: str) -> list[str]:
    """1 つのファイルの中で幹を名指す所（「道:行: 幹」）。歴史の節は伏せる"""
    if path in EXEMPT or path.startswith(EXEMPT_DIRS) or (path.startswith("desktop/tests/baked/") and path != "desktop/tests/baked/books.json"):
        return []
    if path.endswith(".md"):
        text = HISTORY.sub(lambda m: "\n" * m.group(0).count("\n"), text)
    return [f"{path}:{i}: {m.group(1)}" for i, line in enumerate(text.splitlines(), 1) for m in STEM_RE.finditer(line)]


def tracked_hits() -> list[str]:
    """追跡しているファイルのうち、幹を含む物（git grep -l -F）の中の名指す所"""
    args = ["git", "grep", "-l", "-I", "-F"]
    for s in STEMS:
        args += ["-e", s]
    r = run(args)
    assert r.returncode in (0, 1), r.stderr
    out = []
    for path in r.stdout.splitlines():
        try:
            text = (ROOT / path).read_text(encoding="utf-8")
        except (OSError, UnicodeDecodeError):
            continue
        out += found_in(path, text)
    return out


CSV_RE = re.compile(r"(?<![\w.-])(" + "|".join(map(re.escape, REMOVED["csv"])) + r")(?![\w-])")


def csv_in(path: str, text: str) -> list[str]:
    """CSV の見本の名を名指す所（版 3.130.0 の作った後の採点の割れ 1）。許すのは焼いた表（desktop/tests/baked の場面の宣言）・
    歴史の節・記録（採点の記録・名の表・更新履歴）だけ（版 3.132.0 で、読む所の無かった Bake の除く並び bk.exclude と一緒に、
    *_parity.rs のその行を許す形も外した）"""
    if path in EXEMPT or path.startswith(EXEMPT_DIRS) or path.startswith("desktop/tests/baked/"):
        return []
    if path.endswith(".md"):
        text = HISTORY.sub(lambda m: "\n" * m.group(0).count("\n"), text)
    return [f"{path}:{i}: {m.group(1)}" for i, line in enumerate(text.splitlines(), 1) for m in CSV_RE.finditer(line)]


def grep_hits(words, check) -> list[str]:
    """追跡しているファイルのうち words のどれかを含む物を、check（道・字 → 名指す所）で調べる"""
    args = ["git", "grep", "-l", "-I", "-F"]
    for w in words:
        args += ["-e", w]
    r = run(args)
    assert r.returncode in (0, 1), r.stderr
    out = []
    for path in r.stdout.splitlines():
        try:
            out += check(path, (ROOT / path).read_text(encoding="utf-8"))
        except (OSError, UnicodeDecodeError):
            continue
    return out


DESIGN_POINTER = re.compile(r"設計書\s*(?:§|「|『)")


def design_pointers_in(path: str, text: str) -> list[str]:
    """消した設計書を節の番号・題だけで指す所（版 3.147.0）。歴史の節と記録（found_in と同じ例外）は見ない"""
    if path in EXEMPT or path.startswith(EXEMPT_DIRS) or path.startswith("desktop/tests/baked/"):
        return []
    if path.endswith(".md"):
        text = HISTORY.sub(lambda m: "\n" * m.group(0).count("\n"), text)
    return [f"{path}:{i}: {line.strip()[:80]}" for i, line in enumerate(text.splitlines(), 1) if DESIGN_POINTER.search(line)]


# 畳んだ採点の記録の表（版 3.130.0 の作った後の採点の割れ 2・3）
RECORDS = ROOT / "program" / "docs" / "SCORING_RECORDS.md"
RECORDS_NOTE = "program/docs/SCORING_RECORDS.md の行"
LABEL_RE = re.compile(r"採点「(.+?)」[（〈]" + re.escape(RECORDS_NOTE) + r"[）〉]")  # 題の中の「」も読む（入れ子の違いを見落とさない）
SHA_RE = re.compile(r"(?<![0-9a-f])[0-9a-f]{7,40}(?![0-9a-f])")


def record_rows(text: str) -> list[list[str]]:
    """表の行（歴史の節の中の「| 題 | 元の記録 | … | 記録の commit |」。見出しと区切りを除く）の欄の並び"""
    body = HISTORY.search(text).group(0)
    rows = []
    for line in body.splitlines():
        if not line.startswith("| ") or line.startswith("| 比較（題）"):
            continue
        rows.append([c.strip() for c in line.strip().strip("|").split(" | ")])
    return rows


def labels_in(path: str, text: str) -> list[tuple[str, str]]:
    """コメントの「採点「題」（…SCORING_RECORDS.md の行）」の題（道:行 と題）。記録（ui-proposals・更新履歴）は見ない"""
    if path in EXEMPT or path.startswith(EXEMPT_DIRS) or path == "program/docs/SCORING_RECORDS.md":  # 表そのもの（説明の例を含む）
        return []
    out = []
    for i, line in enumerate(text.splitlines(), 1):
        found = [m.group(1) for m in LABEL_RE.finditer(line)]
        # 名指しの言葉があるのに「採点「題」（…）」の形で読めない行も、表に無い題として数える
        out += [(f"{path}:{i}", x) for x in found or (["（題を読めない）"] if RECORDS_NOTE in line else [])]
    return out


def label_problems(labels, titles) -> list[str]:
    """題が表のどの題の頭とも同じでない所"""
    return [f"{at}: 「{label}」" for at, label in labels if not any(t.startswith(label) for t in titles)]


def record_path(orig: str) -> str:
    """元の記録の欄（「2026-11-x.json・.mjs」「ui-diff-allow/…」「docs/…」）の最初のファイルの道"""
    first = orig.split("・")[0]
    if first.startswith("docs/"):
        return "program/" + first
    if first.startswith("ui-diff-allow/"):
        return "program/tools/" + first
    return "program/tools/ui-proposals/" + first


def commit_problems(rows, has_commit, has_file) -> tuple[list[str], int]:
    """記録の commit の欄が sha の形で、その commit に元の記録がある。→（割れ、取り出しに無くて見られなかった sha の数）"""
    bad, missing = [], 0
    for row in rows:
        title, orig, commits = row[0], row[1], row[-1]
        shas = SHA_RE.findall(commits)
        if not shas:
            bad.append(f"{title}: 記録の commit が sha の形でない（{commits}）")
            continue
        for sha in shas:
            if not has_commit(sha):
                missing += 1
            elif not has_file(sha, record_path(orig)):
                bad.append(f"{title}: {sha} に {record_path(orig)} が無い")
    return bad, missing


@unittest.skipUnless(has_git(), "git の作業フォルダでない")
class SixthGate(unittest.TestCase):
    def test_csv_names_only_where_allowed(self):
        """CSV の見本の名は、焼いた表・歴史の節・記録の外に無い（割れ 1）"""
        hits = grep_hits(REMOVED["csv"], csv_in)
        self.assertEqual(hits, [], "消した CSV の見本の名を名指す所があります:\n" + "\n".join(hits[:40]))

    def test_a_csv_name_put_back_is_found(self):
        """変異: CSV の名を desktop/src・試験に 1 行戻すと落ちる。許す形（焼いた表・歴史の節）は落ちない"""
        for n in REMOVED["csv"]:
            with self.subTest(n):
                self.assertEqual(len(csv_in("desktop/src/lot.rs", f"// data/{n} を読む\n")), 1)
                self.assertEqual(len(csv_in("README.md", f"旧 `{n}`\n")), 1)
                self.assertEqual(len(csv_in("desktop/tests/dash_parity.rs", f"    // {n} は消した\n")), 1)
                self.assertEqual(len(csv_in("desktop/tests/dash_parity.rs", f'    bk.exclude.extend(["{n}"]);\n')), 1,
                                 "版 3.132.0 から parity の bk.exclude の行も許さない（除く並びを消した）")
                self.assertEqual(csv_in("desktop/tests/baked/access.json", n), [])
                self.assertEqual(csv_in("program/docs/x.md", f"<!-- history -->\n{n}\n<!-- /history -->\n"), [])
                self.assertEqual(csv_in("desktop/src/x.rs", f"// my_{n}\n"), [], "語の続きには当たらない")

    def test_record_labels_match_the_table(self):
        """コメントの「採点「題」（SCORING_RECORDS.md の行）」の題が、表のどれかの題の頭と同じ字（割れ 3。入れ子の鉤括弧も）"""
        titles = [r[0] for r in record_rows(RECORDS.read_text(encoding="utf-8"))]
        self.assertGreaterEqual(len(titles), 14)
        labels = grep_hits([RECORDS_NOTE], labels_in)
        self.assertGreaterEqual(len(labels), 20, "題で指すコメントが見つからない（探し方が壊れた）")
        self.assertEqual(label_problems(labels, titles), [])
        # 変異: 表に無い題・鉤括弧の違う題は落ちる
        self.assertEqual(len(label_problems([("x.js:1", "無い題")], titles)), 1)
        bad = labels_in("program/app/static/js/x.js", f"/* 採点「「品質」のタブも汎用のグループに」（{RECORDS_NOTE}） */\n")
        self.assertEqual(len(label_problems(bad, titles)), 1)
        good = labels_in("program/app/static/js/x.js", f"/* 採点「『品質』のタブも汎用のグループに」〈{RECORDS_NOTE}〉 */\n")
        self.assertEqual((len(good), label_problems(good, titles)), (1, []))

    def test_record_commits_hold_the_records(self):
        """表の各行の記録の commit が sha の形で、その commit に元の記録がある（割れ 2。取り出しが浅く commit が無ければ形だけ見る）"""
        rows = record_rows(RECORDS.read_text(encoding="utf-8"))
        has_commit = lambda sha: run(["git", "cat-file", "-e", f"{sha}^{{commit}}"]).returncode == 0  # noqa: E731
        has_file = lambda sha, path: run(["git", "cat-file", "-e", f"{sha}:{path}"]).returncode == 0  # noqa: E731
        bad, missing = commit_problems(rows, has_commit, has_file)
        self.assertEqual(bad, [])
        # 変異: sha の無い欄・元の記録の無い commit は落ちる
        self.assertEqual(len(commit_problems([["t", "a.json", "前の版で消した"]], has_commit, has_file)[0]), 1)
        self.assertEqual(len(commit_problems([["t", "a.json", "1234567"]], lambda s: True, lambda s, p: False)[0]), 1)
        if missing:
            self.skipTest(f"取り出しに無い commit が {missing}（浅い取り出し）。形だけ見た")

    def test_nothing_names_what_was_removed(self):
        hits = tracked_hits()
        self.assertEqual(hits, [], "消した物の幹を名指す所があります（歴史の節〈<!-- history -->〉の外）:\n" + "\n".join(hits[:40]))

    def test_removed_files_are_gone(self):
        """表の files は追跡していない。表の形（並び・重なり無し）"""
        files = set(run(["git", "ls-files"]).stdout.splitlines())
        self.assertEqual(sorted(set(REMOVED["files"]) & files), [])
        for key in ("stems", "files"):
            self.assertEqual(REMOVED[key], sorted(set(REMOVED[key])), key)
        self.assertGreaterEqual(len(REMOVED["files"]), 26)

    def test_no_design_section_pointers(self):
        """版 3.147.0: 設計書は消した。名を書かずに節の番号・題だけで指す形（「設計書 §14」「設計書「更新」」）も 0（名の幹では止まらない形）"""
        hits = grep_hits(["設計書"], design_pointers_in)
        self.assertEqual(hits, [], "消した設計書を節で指す所があります:\n" + "\n".join(hits[:40]))
        # 変異: 節の番号・題で指すと落ちる。歴史の節・記録の中と、ほかの語の「設計」は落ちない
        self.assertEqual(len(design_pointers_in("desktop/src/x.rs", "//! 配布（設計書 §14）\n")), 1)
        self.assertEqual(len(design_pointers_in("desktop/bundle/x.py", '"""確かめる（設計書「更新（B+）」）"""\n')), 1)
        self.assertEqual(design_pointers_in("program/docs/x.md", "<!-- history -->\n設計書 §1\n<!-- /history -->\n"), [])
        self.assertEqual(design_pointers_in("program/tools/ui-proposals/x.json", "設計書 §1"), [])
        self.assertEqual(design_pointers_in("desktop/src/x.rs", "// カードの設計（版 3.55.0）\n"), [])

    def test_a_stem_put_back_is_found(self):
        """変異: 幹を 1 つ戻すと落ちる（拡張子の無い形・拡張子つき・歴史の節の中なら落ちない・節を閉じた後なら落ちる）。幹は前後の字で区切る"""
        self.assertEqual(found_in("desktop/src/x.rs", "// 2026-11-stage4d-probe.txt と 2026-11-jsonx\n"), [], "長い名の一部には当たらない")
        self.assertEqual(found_in("desktop/src/x.rs", "// fetch_config・my_wide_int_text\n"), [], "語の続きには当たらない")
        for s in STEMS:
            with self.subTest(s):
                self.assertEqual(len(found_in("desktop/src/x.rs", f"// 決め方: ui-proposals/{s} の P\n")), 1)
                self.assertEqual(len(found_in("program/app/static/js/x.js", f"/* 採点 {s}.json の built */\n")), 1)
                self.assertEqual(found_in("program/docs/x.md", f"<!-- history -->\n{s}\n<!-- /history -->\n"), [])
                self.assertEqual(len(found_in("program/docs/x.md", f"<!-- history -->\na\n<!-- /history -->\n{s}\n")), 1)
                self.assertEqual(found_in("program/tools/ui-proposals/x.json", s), [])
                self.assertEqual(len(found_in("desktop/tests/baked/books.json", s)), 1, "books.json の about も数える")
                self.assertEqual(found_in("desktop/tests/baked/lists.json", s), [], "焼いた答えは数えない")


if __name__ == "__main__":
    unittest.main()

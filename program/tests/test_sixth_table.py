"""版 3.130.0（不要なファイルの整理の 2 回目）の門: 消した物の幹を名指す所が 0（採点 tools/ui-proposals/2026-12-cleanup.json の first_fixes 1）。

段 ⑤ の門（test_fifth_table.py）は拡張子つきの名だけを見る。ここは拡張子の無い幹（tests/fixtures/sixth_removed.json の stems。採点の記録の名・
設計書の名・作り物の名・窓の関数の名）を、git が追跡しているファイルの中から探す。「決め方: …/2026-11-○○ の P」のような拡張子の無い形も数える。
幹は前が字・数字・_・-・. でなく、後ろが字・数字・_・- でない所だけで当たる（2026-11-stage5.json は当たり、2026-11-stage4d-probe は当たらない）。
例外は歴史の節だけ（段 ⑤ の門と同じ）:
- 文書（*.md）の印 `<!-- history -->` 〜 `<!-- /history -->` の中（畳んだ採点の記録 docs/SCORING_RECORDS.md の表・計画書の済んだ版の記録）
- 更新履歴（program/app/version.py の CHANGELOG・焼いた program/app/changelog.json）
- 採点の記録（program/tools/ui-proposals）・段 ⑤ の名の表（fifth_removed.json。消した名の並び）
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


@unittest.skipUnless(has_git(), "git の作業フォルダでない")
class SixthGate(unittest.TestCase):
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

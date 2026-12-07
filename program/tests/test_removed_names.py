"""消した物の名の門（版 3.147.0 で段 ⑤〈版 3.119.0〉と段 ⑥〈版 3.130.0〉の 2 本を 1 本にした。採点「リファクタリング計画の見直し」（program/docs/SCORING_RECORDS.md の行）の段 3・
first_fixes 10）: 消した物を今の案内として名指す所が 0。名の表は tests/fixtures/removed_names.json の 1 つ（節 stage5・later・renamed）。

- stage5 … 段 ⑤ で消したファイルの名（names。拡張子つき）と消した口の字（words。区切りなしの部分一致）。表は消した 2 つの commit の差分と同じ。
  program/app の .py は版の 1 つだけ・印の program/sidecar.py は 1 行・消した 8 つの道が無い、も見る。
- later … 版 3.130.0 から後に消した物の幹（stems。拡張子の無い形「2026-11-stage5 の A」も数える）・道（files。追跡していない）・
  CSV の見本の名（csv。許す所を決めて別に見る）。畳んだ採点の記録の表（docs/SCORING_RECORDS.md）の題と commit・設計書を節で指す形も見る。
- renamed … 前の名前（版 3.147.0。アプリ名・リポジトリ名・作り手の名）。大文字・小文字を分けた部分一致。許すのは allow に理由と一緒に書いた
  ファイルのその字だけ（前の名前から移す働き・前の窓を起こす通し・名前の歴史の説明）。
名・幹は前が字・数字・_・-・. でなく、後ろが字・数字・_・- でない所だけで当たる（fakes_schedule.py は schedule.py に当たらず、
2026-11-stage4d-probe は 2026-11-stage4d に当たらない）。
例外は歴史の節だけ:
- 文書（*.md）の印 `<!-- history -->` 〜 `<!-- /history -->` の中（畳んだ採点の記録の表・済んだ版の記録）
- 更新履歴（program/app/version.py の CHANGELOG・焼いた program/app/changelog.json）
- 採点の記録（program/tools/ui-proposals）
- 焼いた表（desktop/tests/baked の books.json 以外。答えは凍った答えで、字を替えると焼き直しが要る）
- この門の試験と名の表そのもの
- 試験と道具の目録（tests/fixtures/test_catalog.json）は、節の see_catalog が偽の物（later）だけ外す（目録の removed が消した物の記録）
名を 1 つ戻すと落ちる変異つき。app を import しない（標準の部品だけ）
"""

import json
import re
import subprocess
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
TABLE = ROOT / "program" / "tests" / "fixtures" / "removed_names.json"
TABLES = json.loads(TABLE.read_text(encoding="utf-8"))
S5, LATER, FOREIGN, RENAMED = TABLES["stage5"], TABLES["later"], TABLES["foreign"], TABLES["renamed"]
SELF = "program/tests/test_removed_names.py"
CATALOG = "program/tests/fixtures/test_catalog.json"
HISTORY = re.compile(r"<!-- history -->.*?<!-- /history -->", re.S)
EXEMPT = (SELF, "program/tests/fixtures/removed_names.json", "program/app/version.py", "program/app/changelog.json")
EXEMPT_DIRS = ("program/tools/ui-proposals/",)


def bounded(names) -> re.Pattern:
    """名を前後の字で区切って当てる形（長い名を先に）"""
    return re.compile(r"(?<![\w.-])(" + "|".join(map(re.escape, sorted(names, key=len, reverse=True))) + r")(?![\w-])")


NAME_RE = bounded(S5["names"])
STEM_RE = bounded(LATER["stems"])
CSV_RE = bounded(LATER["csv"])


def run(cmd):
    return subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True, check=False)


def has_git():
    r = run(["git", "rev-parse", "--is-inside-work-tree"])
    return r.returncode == 0 and r.stdout.strip() == "true"


def visible(path: str, text: str, section: dict, baked_books_too: bool = True) -> str | None:
    """門が見る字（見ないファイルは None）。歴史の節は行の数を残して伏せる"""
    if path in EXEMPT or path.startswith(EXEMPT_DIRS) or (path == CATALOG and not section["see_catalog"]):
        return None
    if path.startswith("desktop/tests/baked/") and not (baked_books_too and path == "desktop/tests/baked/books.json"):
        return None
    if path.endswith(".md"):
        text = HISTORY.sub(lambda m: "\n" * m.group(0).count("\n"), text)
    # ほかのリポジトリの同じ名のファイル（表の foreign。道つきの字だけ）は伏せる。字の長さは残す
    for word in FOREIGN.get(path, {}):
        text = text.replace(word, " " * len(word))
    return text


def stage5_in(path: str, text: str) -> list[str]:
    """段 ⑤ の名と口の字を名指す所（「道:行: 名」）"""
    text = visible(path, text, S5)
    if text is None:
        return []
    out = []
    for i, line in enumerate(text.splitlines(), 1):
        out += [f"{path}:{i}: {m.group(1)}" for m in NAME_RE.finditer(line)]
        out += [f"{path}:{i}: {n}" for n in S5["words"] if n in line]
    return out


def stems_in(path: str, text: str) -> list[str]:
    """後に消した物の幹を名指す所"""
    text = visible(path, text, LATER)
    if text is None:
        return []
    return [f"{path}:{i}: {m.group(1)}" for i, line in enumerate(text.splitlines(), 1) for m in STEM_RE.finditer(line)]


def csv_in(path: str, text: str) -> list[str]:
    """CSV の見本の名を名指す所（版 3.130.0 の作った後の採点の割れ 1）。許すのは焼いた表（books.json も。場面の宣言）・歴史の節・記録だけ
    （版 3.132.0 で、読む所の無かった Bake の除く並び bk.exclude と一緒に、*_parity.rs のその行を許す形も外した）"""
    text = visible(path, text, LATER, baked_books_too=False)
    if text is None:
        return []
    return [f"{path}:{i}: {m.group(1)}" for i, line in enumerate(text.splitlines(), 1) for m in CSV_RE.finditer(line)]


def renamed_in(path: str, text: str) -> list[str]:
    """前の名前を名指す所（許す所〈allow のファイルのその字〉と歴史の節・記録の外）"""
    text = visible(path, text, RENAMED)
    if text is None:
        return []
    allowed = RENAMED["allow"].get(path, {}).get("words", [])
    return [f"{path}:{i}: {w}" for i, line in enumerate(text.splitlines(), 1) for w in RENAMED["words"] if w in line and w not in allowed]


DESIGN_POINTER = re.compile(r"設計書\s*(?:§|「|『)")


def design_pointers_in(path: str, text: str) -> list[str]:
    """消した設計書を節の番号・題だけで指す所（版 3.147.0。名の幹では止まらない形）"""
    text = visible(path, text, LATER, baked_books_too=False)
    if text is None:
        return []
    return [f"{path}:{i}: {line.strip()[:80]}" for i, line in enumerate(text.splitlines(), 1) if DESIGN_POINTER.search(line)]


def grep_hits(words, check) -> list[str]:
    """追跡しているファイルのうち words のどれかを含む物（git grep -l -F）を、check（道・字 → 名指す所）で調べる"""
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
    """コメントの「採点「題」（…SCORING_RECORDS.md の行）」の題（道:行 と題）。記録（ui-proposals・更新履歴）と表そのものは見ない"""
    if path in EXEMPT or path.startswith(EXEMPT_DIRS) or path == "program/docs/SCORING_RECORDS.md":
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
class Stage5(unittest.TestCase):
    """段 ⑤（版 3.119.0）で消したファイルの名と口の字"""

    def test_nothing_names_what_was_removed(self):
        hits = grep_hits(tuple(S5["names"]) + tuple(S5["words"]), stage5_in)
        self.assertEqual(hits, [], "消した物の名を名指す所があります（歴史の節〈<!-- history -->〉の外）:\n" + "\n".join(hits[:40]))

    def test_the_table_is_every_removed_file_name(self):
        """名の表は、消した 2 つの commit の消したファイルの名から、今も追跡している名と、後の版で消した名（later の files）を
        除いた物（取り出しが浅く commit が無ければ形だけ見る）"""
        names = S5["names"]
        self.assertEqual(names, sorted(set(names)))
        self.assertGreaterEqual(len(names), 540)
        live = {Path(f).name for f in run(["git", "ls-files"]).stdout.splitlines()}
        self.assertEqual(sorted(set(names) & live), [], "今も追跡している名を表に入れない")
        r = run(["git", "diff", "--name-only", "--diff-filter=D", S5["base"], S5["removed"]])
        if r.returncode != 0:
            self.skipTest("消した commit が取り出しに無い（浅い取り出し）")
        # 版 3.119.0 のときは追跡していて、後の版（3.130.0）で消した名（同じ名の写しが前の commit でも消えた物: 画素の比べの許しの表・
        # CSV の 2 つ・作り物の CA の控え）は later の files が持つ。stage5 の names へは足さない（足すと、焼いた答えに残す CSV の名を落とす）。
        # 幹は later の門が、CSV の名は CSV の試験（許す所を決めた形）が見る
        later = {Path(f).name for f in LATER["files"]}
        want = sorted({Path(f).name for f in r.stdout.splitlines()} - live - later)
        self.assertEqual(names, want)

    def test_a_name_put_back_is_found(self):
        """変異: 名を 1 つ戻すと落ちる（歴史の節の中なら落ちない・節を閉じた後なら落ちる）。ファイルの名は前後の字で区切る。目録の中も見る"""
        self.assertEqual(stage5_in("desktop/src/x.rs", "// tests/fakes_schedule.py と schedule_fixture.py\n"), [], "長い名の一部には当たらない")
        self.assertEqual(len(stage5_in("desktop/src/x.rs", "// 前は app/routes/schedule.py が答えた\n")), 1)
        self.assertEqual(len(stage5_in(CATALOG, '  "program/app/web.py": {\n')), 1, "stage5 は目録の中も見る")
        for n in ["web.py", "bundle-tables.py", "test_formula_parity.py", "2026-10-shortcut.mjs", *S5["words"]]:
            with self.subTest(n):
                self.assertEqual(len(stage5_in("desktop/src/x.rs", f"// 前の {n} の代わり\n")), 1)
                self.assertEqual(stage5_in("program/docs/x.md", f"<!-- history -->\n{n}\n<!-- /history -->\n"), [])
                self.assertEqual(len(stage5_in("program/docs/x.md", f"<!-- history -->\na\n<!-- /history -->\n{n}\n")), 1)
                self.assertEqual(stage5_in("program/tools/ui-proposals/x.json", n), [])

    def test_foreign_names_hide_only_the_other_repository(self):
        """表の foreign: ほかのリポジトリの同じ名のファイル（道つきの字）だけを、決めたファイルの中で伏せる（版 3.147.0。共有の写し方の約束は
        3 つのリポジトリに同じ文で、WaveLog の行が今の backend/db_mirror.py を指す）。LotScope の消えた道・ほかのファイル・道の無い名は伏せない"""
        doc = "program/docs/SHARED_READ.md"
        self.assertIn("backend/db_mirror.py", FOREIGN[doc])
        self.assertTrue(all(why.strip() for words in FOREIGN.values() for why in words.values()), "どの字にも理由を書く")
        self.assertEqual(stage5_in(doc, "| WaveLog | — | `backend/db_mirror.py`・x |\n"), [])
        for line in ["`program/app/services/db_mirror.py`", "前の db_mirror.py", "`backend/db_mirror.py` と `app/services/db_mirror.py`"]:
            with self.subTest(line):
                self.assertEqual(len(stage5_in(doc, line + "\n")), 1, "LotScope の消えた道は当たる")
        self.assertEqual(len(stage5_in("program/docs/x.md", "`backend/db_mirror.py`\n")), 1, "決めたファイルの外では伏せない")

    def test_removed_files_are_gone(self):
        """消した物そのものが追跡されていない（印の program/sidecar.py は 1 行で残す）"""
        files = set(run(["git", "ls-files"]).stdout.splitlines())
        gone = ["desktop/src/sidecar.rs", "desktop/src/frame.rs", "program/tools/ui_server.py", "program/tools/delegate-count.py",
                "program/tools/freeze-legacy.py", "program/tests/fixtures/delegates_budget.json", "program/app/web.py", "program/app/app_icon.py"]
        self.assertEqual([f for f in gone if f in files], [])
        self.assertEqual([f for f in files if f.startswith("program/tests/legacy/") or f.endswith("_oracle.py")], [])
        py = sorted(f for f in files if f.startswith("program/app/") and f.endswith(".py"))
        self.assertEqual(py, ["program/app/version.py"], "program/app の .py は版の 1 つだけ")
        self.assertIn("program/sidecar.py", files)
        self.assertEqual(len((ROOT / "program" / "sidecar.py").read_text(encoding="utf-8").splitlines()), 1, "印は 1 行")


@unittest.skipUnless(has_git(), "git の作業フォルダでない")
class Later(unittest.TestCase):
    """版 3.130.0 から後に消した物の幹・道・CSV の名と、畳んだ採点の記録の表"""

    def test_nothing_names_what_was_removed(self):
        hits = grep_hits(LATER["stems"], stems_in)
        self.assertEqual(hits, [], "消した物の幹を名指す所があります（歴史の節〈<!-- history -->〉の外）:\n" + "\n".join(hits[:40]))

    def test_a_stem_put_back_is_found(self):
        """変異: 幹を 1 つ戻すと落ちる（拡張子の無い形・拡張子つき・歴史の節の中なら落ちない・節を閉じた後なら落ちる）。幹は前後の字で区切る"""
        self.assertEqual(stems_in("desktop/src/x.rs", "// 2026-11-stage4d-probe.txt と 2026-11-jsonx\n"), [], "長い名の一部には当たらない")
        self.assertEqual(stems_in("desktop/src/x.rs", "// fetch_config・my_wide_int_text\n"), [], "語の続きには当たらない")
        self.assertEqual(stems_in(CATALOG, '"why": "2026-11-stage5 を畳んだ"'), [], "later は目録の removed の記録を見ない")
        for s in LATER["stems"]:
            with self.subTest(s):
                self.assertEqual(len(stems_in("desktop/src/x.rs", f"// 決め方: ui-proposals/{s} の P\n")), 1)
                self.assertEqual(len(stems_in("program/app/static/js/x.js", f"/* 採点 {s}.json の built */\n")), 1)
                self.assertEqual(stems_in("program/docs/x.md", f"<!-- history -->\n{s}\n<!-- /history -->\n"), [])
                self.assertEqual(len(stems_in("program/docs/x.md", f"<!-- history -->\na\n<!-- /history -->\n{s}\n")), 1)
                self.assertEqual(stems_in("program/tools/ui-proposals/x.json", s), [])
                self.assertEqual(len(stems_in("desktop/tests/baked/books.json", s)), 1, "books.json の about も数える")
                self.assertEqual(stems_in("desktop/tests/baked/lists.json", s), [], "焼いた答えは数えない")

    def test_removed_files_are_gone(self):
        """表の files は追跡していない。表の形（並び・重なり無し）"""
        files = set(run(["git", "ls-files"]).stdout.splitlines())
        self.assertEqual(sorted(set(LATER["files"]) & files), [])
        for key in ("stems", "files"):
            self.assertEqual(LATER[key], sorted(set(LATER[key])), key)
        self.assertGreaterEqual(len(LATER["files"]), 26)

    def test_csv_names_only_where_allowed(self):
        """CSV の見本の名は、焼いた表・歴史の節・記録の外に無い（割れ 1）"""
        hits = grep_hits(LATER["csv"], csv_in)
        self.assertEqual(hits, [], "消した CSV の見本の名を名指す所があります:\n" + "\n".join(hits[:40]))

    def test_a_csv_name_put_back_is_found(self):
        """変異: CSV の名を desktop/src・試験に 1 行戻すと落ちる。許す形（焼いた表・歴史の節）は落ちない"""
        for n in LATER["csv"]:
            with self.subTest(n):
                self.assertEqual(len(csv_in("desktop/src/lot.rs", f"// data/{n} を読む\n")), 1)
                self.assertEqual(len(csv_in("README.md", f"旧 `{n}`\n")), 1)
                self.assertEqual(len(csv_in("desktop/tests/dash_parity.rs", f"    // {n} は消した\n")), 1)
                self.assertEqual(len(csv_in("desktop/tests/dash_parity.rs", f'    bk.exclude.extend(["{n}"]);\n')), 1,
                                 "版 3.132.0 から parity の bk.exclude の行も許さない（除く並びを消した）")
                self.assertEqual(csv_in("desktop/tests/baked/access.json", n), [])
                self.assertEqual(csv_in("program/docs/x.md", f"<!-- history -->\n{n}\n<!-- /history -->\n"), [])
                self.assertEqual(csv_in("desktop/src/x.rs", f"// my_{n}\n"), [], "語の続きには当たらない")

    def test_no_design_section_pointers(self):
        """版 3.147.0: 設計書は消した。名を書かずに節の番号・題だけで指す形（「設計書 §14」「設計書「更新」」）も 0"""
        hits = grep_hits(["設計書"], design_pointers_in)
        self.assertEqual(hits, [], "消した設計書を節で指す所があります:\n" + "\n".join(hits[:40]))
        # 変異: 節の番号・題で指すと落ちる。歴史の節・記録の中と、ほかの語の「設計」は落ちない
        self.assertEqual(len(design_pointers_in("desktop/src/x.rs", "//! 配布（設計書 §14）\n")), 1)
        self.assertEqual(len(design_pointers_in("desktop/bundle/x.py", '"""確かめる（設計書「更新（B+）」）"""\n')), 1)
        self.assertEqual(design_pointers_in("program/docs/x.md", "<!-- history -->\n設計書 §1\n<!-- /history -->\n"), [])
        self.assertEqual(design_pointers_in("program/tools/ui-proposals/x.json", "設計書 §1"), [])
        self.assertEqual(design_pointers_in("desktop/src/x.rs", "// カードの設計（版 3.55.0）\n"), [])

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


@unittest.skipUnless(has_git(), "git の作業フォルダでない")
class Renamed(unittest.TestCase):
    """前の名前（版 3.147.0。利用者の決め 2026-12-07: 文と作り手の名前まで消す。変えない目印の app_id と TPA の名は残す）"""

    def test_nothing_names_the_old_names(self):
        hits = grep_hits(RENAMED["words"], renamed_in)
        self.assertEqual(hits, [], "前の名前を名指す所があります（許す所の外）:\n" + "\n".join(hits[:40]))

    def test_allow_has_reasons_and_is_used(self):
        """許す所はどれも理由があり、表の字だけを許し、今もその字を含む（使われなくなった許しを残さない）"""
        for path, entry in RENAMED["allow"].items():
            with self.subTest(path):
                self.assertTrue(entry["why"].strip())
                self.assertTrue(entry["words"] and set(entry["words"]) <= set(RENAMED["words"]))
                text = (ROOT / path).read_text(encoding="utf-8")
                self.assertEqual([w for w in entry["words"] if w not in text], [], "許した字がもう無い（許しを外す）")

    def test_an_old_name_put_back_is_found(self):
        """変異: 前の名前を 1 つ戻すと落ちる。許したファイルでも許していない字は落ちる。歴史の節・記録・小文字の app_id は落ちない"""
        for w in RENAMED["words"]:
            with self.subTest(w):
                self.assertEqual(len(renamed_in("desktop/src/x.rs", f"// 前の {w} の形\n")), 1)
                self.assertEqual(renamed_in("program/docs/x.md", f"<!-- history -->\n{w}\n<!-- /history -->\n"), [])
                self.assertEqual(renamed_in("program/tools/ui-proposals/x.json", w), [])
        self.assertEqual(len(renamed_in("desktop/src/home.rs", "//! Defect-Analyzer から移す\n")), 1, "許した字の外")
        self.assertEqual(renamed_in("desktop/src/home.rs", "//! TransferPitchAnalyzer から移す\n"), [])
        self.assertEqual(renamed_in("desktop/src/x.rs", 'const ID: &str = "local.transferpitchanalyzer.desktop";\n'), [], "変えない目印")


if __name__ == "__main__":
    unittest.main()

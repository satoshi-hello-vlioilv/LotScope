"""試験と道具の目録（tests/fixtures/test_catalog.json）の門（版 3.131.0。採点「整理の 3 回目と確かめの合理化」の案 E・first_fixes 7）。

門そのものは program/tools/catalog.py の check（目録に全部のファイルがある・どれにも今ある流れる所がある・消した試験に covered_by と変異の記録が
ある・CLAUDE.md の索引が目録と頭のコメントと STATES から作った字と同じ）。ここでは今の形が通ることと、門が割れを見つけること（変異）を見る。
app を import しない（標準の部品だけ）
"""
import copy
import importlib.util
import unittest
from pathlib import Path

PROGRAM = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("catalog", PROGRAM / "tools" / "catalog.py")
catalog = importlib.util.module_from_spec(spec)
spec.loader.exec_module(catalog)


class Catalog(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.cat = catalog.load()
        cls.files = catalog.tracked()
        cls.claude = (catalog.REPO / "CLAUDE.md").read_text(encoding="utf-8")

    def check(self, cat=None, files=None, claude=None):
        return catalog.check(cat or self.cat, self.files if files is None else files, self.claude if claude is None else claude)

    def test_the_catalog_is_current(self):
        self.assertEqual(self.check(), [])

    def test_a_new_file_must_be_listed(self):
        bad = self.check(files=self.files + ["program/tools/ui-eval-新しい.mjs"])
        self.assertTrue(any("目録に無いファイル: program/tools/ui-eval-新しい.mjs" in x for x in bad), bad)

    def test_a_run_that_is_gone_is_found(self):
        """流れる所が名だけになった（check-all の段・CI の段を消した）物は落ちる。名の写しだけの門にしない"""
        cat = copy.deepcopy(self.cat)
        cat["items"]["program/tests/test_version.py"]["runs"] = ["check-all:無い段"]
        cat["items"]["program/tools/ui-eval-xss.mjs"]["runs"] = ["ci:ci.yml:無い段の名前"]
        bad = self.check(cat)
        self.assertTrue(any(x.startswith("program/tests/test_version.py: 今ある流れる所が 1 つも無い") for x in bad), bad)
        self.assertTrue(any(x.startswith("program/tools/ui-eval-xss.mjs: 今ある流れる所が 1 つも無い") for x in bad), bad)
        # 使い手が名指さない（used-by）・ui-harness を import しない本を ui-all に数える も落ちる
        cat = copy.deepcopy(self.cat)
        cat["items"]["program/tests/fakes_serve.py"]["runs"] = ["used-by:program/tests/test_version.py"]
        cat["items"]["program/tools/bless.py"]["runs"] = ["ui-all"]
        bad = self.check(cat)
        self.assertTrue(any(x.startswith("program/tests/fakes_serve.py:") for x in bad), bad)
        self.assertTrue(any(x.startswith("program/tools/bless.py:") for x in bad), bad)

    def test_removed_tests_keep_their_proof(self):
        """消した試験は covered_by（今ある名）と変異の記録を持つ"""
        removed = self.cat["removed"]
        tests = [p for p, r in removed.items() if r.get("test")]
        self.assertGreaterEqual(len(tests), 6, tests)
        cat = copy.deepcopy(self.cat)
        p = tests[0]
        cat["removed"][p]["mutation"] = ""
        cat["removed"][tests[1]]["covered_by"] = ["desktop/src/pyfmt.rs#無い関数"]
        bad = self.check(cat)
        self.assertTrue(any(x.startswith(f"removed の {p}: 試験を消したのに") for x in bad), bad)
        self.assertTrue(any(f"removed の {tests[1]}: covered_by の desktop/src/pyfmt.rs に 無い関数 が無い" in x for x in bad), bad)
        # 消したはずのファイルをまだ追跡している
        bad = self.check(files=self.files + [p])
        self.assertTrue(any(x == f"removed の {p} をまだ追跡している" for x in bad), bad)

    def test_the_claude_index_is_made_from_the_same_source(self):
        """CLAUDE.md の索引の節は目録・頭のコメント・STATES から作った字と同じ。1 字でも手で直すと落ちる"""
        a = self.claude.index(catalog.BEGIN)
        changed = self.claude[: a + len(catalog.BEGIN)] + "\n手で足した行" + self.claude[a + len(catalog.BEGIN):]
        self.assertTrue(any("索引の節が" in x for x in self.check(claude=changed)))
        idx = catalog.index(self.cat)
        self.assertIn("`ui-eval-xss.mjs`", idx)
        self.assertIn("〔CI〕", idx)
        self.assertIn("・master-place・", idx, "撮る状態の名")

    def test_ci_evals_come_from_the_catalog(self):
        names = catalog.ci_evals(self.cat).split(",")
        self.assertGreaterEqual(len(names), 5, names)
        self.assertIn("ui-eval-virtual.mjs", names, "今回直した本も CI で流す")
        for n in names:
            self.assertTrue((PROGRAM / "tools" / n).is_file(), n)


if __name__ == "__main__":
    unittest.main()

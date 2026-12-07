"""試験と道具の目録（tests/fixtures/test_catalog.json）の門（版 3.131.0。採点「整理の 3 回目と確かめの合理化」の案 E・first_fixes 7）。

門そのものは program/tools/catalog.py の check（目録に全部のファイルがある・どれにも今ある流れる所がある・消した試験に covered_by と変異の記録が
ある・索引 program/tools/INDEX.md が目録と頭のコメントと STATES から作った字と同じ・CLAUDE.md は写しを持たない）。ここでは今の形が通ることと、門が割れを見つけること（変異）を見る。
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

    def check(self, cat=None, files=None, claude=None, index=None):
        return catalog.check(cat or self.cat, self.files if files is None else files, self.claude if claude is None else claude, index)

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

    def test_guards_keep_their_function_and_mutation(self):
        """guards（版 3.133.0。ファイルの中の試験で変異を確かめた物）は、関数がファイルにあり why と変異の記録を持つ。
        変異: 関数の名を無い名にする・変異の記録を消すと落ちる"""
        guards = self.cat.get("guards", {})
        self.assertIn("desktop/src/lot/tests.rs#the_first_heartbeat_answer_does_not_depend_on_the_count_it_starts", guards)
        g = next(iter(guards))
        cat = copy.deepcopy(self.cat)
        cat["guards"]["desktop/src/lot/tests.rs#無い試験"] = cat["guards"][g]
        cat["guards"][g] = dict(cat["guards"][g], mutation="")
        bad = self.check(cat)
        self.assertIn("guards の desktop/src/lot/tests.rs#無い試験: 試験の関数がファイルに無い", bad)
        self.assertIn(f"guards の {g}: why と変異の記録（どの割れでどの本が落ちたか）が無い", bad)

    def test_the_index_is_made_from_the_same_source(self):
        """索引 program/tools/INDEX.md は目録・頭のコメント・STATES から作った字と同じ。1 字でも手で直すと落ちる。
        CLAUDE.md は索引の置き場を名指し、写しを持たない（版 3.147.0 に CLAUDE.md の節から移した）"""
        text = (catalog.REPO / catalog.INDEX_REL).read_text(encoding="utf-8")
        a = text.index(catalog.BEGIN)
        changed = text[: a + len(catalog.BEGIN)] + "\n手で足した行" + text[a + len(catalog.BEGIN):]
        self.assertTrue(any("が目録・頭のコメント・STATES から作った字と違う" in x for x in self.check(index=changed)))
        self.assertEqual(self.check(), [])
        self.assertTrue(any("を名指さない" in x for x in self.check(claude=self.claude.replace(catalog.INDEX_REL, "x"))))
        self.assertTrue(any("索引の写し" in x for x in self.check(claude=self.claude + "\n" + catalog.BEGIN + "\n")))
        # 入口から〔CI〕の印の本の名を消すと落ちる（版 3.147.0 の作った後の採点の割れ 3）
        self.assertIn("CLAUDE.md の索引の入口に〔CI〕〔check-all〕の印の本 ui-eval-wildcard の名が無い",
                      self.check(claude=self.claude.replace("ui-eval-wildcard", "ui-eval-x")))
        idx = catalog.index(self.cat)
        self.assertIn("`ui-eval-xss.mjs`", idx)
        self.assertTrue([ln for ln in idx.splitlines() if ln.startswith("- `ui-eval-xss.mjs`") and "〔CI〕" in ln])
        self.assertIn("・master-place・", idx, "撮る状態の名")

    def test_every_ci_and_check_all_run_must_exist(self):
        """CI の段・check-all の段は 1 つずつ全部が今あること（版 3.131.0 の作った後の採点の割れ 2）。変異: ci.yml から ui-eval の仕事を消すと、
        評価関数のほかの流れる所（ui-all）が残っていても落ち、索引の〔CI〕の印も消える"""
        ci = (catalog.REPO / ".github/workflows/ci.yml").read_text(encoding="utf-8")
        a = ci.index("\n  ui-eval:")
        catalog.OVERRIDE[".github/workflows/ci.yml"] = ci[:a] + "\n"
        try:
            bad = catalog.check(self.cat, self.files, self.claude)
            idx = catalog.index(self.cat)
        finally:
            catalog.OVERRIDE.clear()
        self.assertTrue(any(x.startswith("program/tools/ui-eval-xss.mjs: 流れる所 ci:ui-eval が無い") for x in bad), bad)
        self.assertTrue(any(x.startswith("program/tools/ui-harness.mjs: 流れる所 ci:ci.yml:TPA_UI_WALK_FAIL が無い") for x in bad), bad)
        self.assertEqual([ln for ln in idx.splitlines() if ln.startswith("- `") and "〔CI〕" in ln], [], "確かめが通らない流れる所の印は付けない")
        # check-all の段を消しても落ちる
        sh = (catalog.REPO / "program/tools/check-all.sh").read_text(encoding="utf-8")
        catalog.OVERRIDE["program/tools/check-all.sh"] = sh.replace("step ui-dashwait ", "# step ui-dashwait ")
        try:
            bad = catalog.check(self.cat, self.files, self.claude)
        finally:
            catalog.OVERRIDE.clear()
        self.assertTrue(any(x.startswith("program/tools/ui-eval-dashwait.mjs: 流れる所 check-all:ui-dashwait が無い") for x in bad), bad)

    def test_the_index_counts_every_state(self):
        """索引の撮る状態の数＝ui-harness.mjs の STATES.length（.map で作る状態も。版 3.131.0 の作った後の採点の割れ 4: 前は字から拾って 182）"""
        names = catalog.states()
        self.assertEqual(len(names), len(set(names)))
        for n in ("drill", "drill-chart", "drill-kpi", "cp-open", "cp-applied"):
            self.assertIn(n, names, ".map で作る状態")
        self.assertIn(f"STATES の {len(names)} 個", catalog.index(self.cat))
        self.assertGreaterEqual(len(names), 190)

    def test_ci_evals_come_from_the_catalog(self):
        names = catalog.ci_evals(self.cat).split(",")
        self.assertGreaterEqual(len(names), 5, names)
        self.assertIn("ui-eval-virtual.mjs", names, "今回直した本も CI で流す")
        for n in names:
            self.assertTrue((PROGRAM / "tools" / n).is_file(), n)


if __name__ == "__main__":
    unittest.main()

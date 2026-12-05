"""作りの評価関数の門（版 3.143.0。採点「リファクタリングの計画」の案 G・first_fixes 1。数え方は program/tools/code-metrics.py の頭のコメント）。

今の数が基準（tests/fixtures/code_metrics.json）と同じこと（増えたら落ち、減ったら基準を下げて締める）と、
数え方が狙いの物を数えて狙いでない物を数えないこと（変異）を見る。app を import しない（標準の部品だけ）
"""
import importlib.util
import unittest
from pathlib import Path

PROGRAM = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("code_metrics", PROGRAM / "tools" / "code-metrics.py")
cm = importlib.util.module_from_spec(spec)
spec.loader.exec_module(cm)

LOT = "desktop/src/lot.rs"
APP_CSS = "program/app/static/css/app.css"


class CodeMetrics(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.now = cm.measure()
        cls.base = cm.load()

    def tearDown(self):
        cm.OVERRIDE.clear()

    def measure_with(self, rel, text):
        cm.OVERRIDE[rel] = text
        try:
            return cm.measure()
        finally:
            cm.OVERRIDE.pop(rel, None)

    def test_the_counts_are_the_baseline(self):
        self.assertEqual(cm.compare(self.now, self.base), [], "code-metrics.py の出力を見て、増えた所は直し、減った所は --write で締める")

    def test_a_new_per_route_prelude_is_caught(self):
        # 変異: 受け口を 1 つ、共通の手順を使わずに足す（me の読み出しと書く前の読み直しを手で書く）
        lot = (cm.REPO / LOT).read_text(encoding="utf-8")
        extra = "\nfn added_route(&self) {\n    self.gate.forget();\n    let me = match self.me_read(&s.access) {\n    };\n}\n"
        at = lot.index("#[cfg(test)]")
        now = self.measure_with(LOT, lot[:at] + extra + lot[at:])
        bad = cm.compare(now, self.base)
        self.assertTrue(any(x.startswith("増えた: me_prelude " + LOT) for x in bad), bad)
        self.assertTrue(any(x.startswith("増えた: gate_forget " + LOT) for x in bad), bad)

    def test_the_tests_of_a_file_are_not_counted(self):
        lot = (cm.REPO / LOT).read_text(encoding="utf-8")
        now = self.measure_with(LOT, lot + "\nfn more() { self.gate.forget(); } // Python が答える\n")
        self.assertEqual(cm.compare(now, self.base), [], "#[cfg(test)] より後は本体でない")

    def test_a_decrease_must_be_tightened(self):
        css = (cm.REPO / APP_CSS).read_text(encoding="utf-8")
        line = next(x for x in css.split("\n") if "#fff" in x and "--" not in x)   # 札の定義の外の色を 1 つ札に替える
        now = self.measure_with(APP_CSS, css.replace(line, line.replace("#fff", "var(--x)", 1), 1))
        self.assertTrue(any(x.startswith("減った: css_color " + APP_CSS) for x in cm.compare(now, self.base)))

    def test_how_each_kind_is_counted(self):
        # 札の定義と url の中の色は数えず、値に書いた色と色の名は数える
        self.assertEqual(cm.css_colors(":root { --ink: #222; --line: rgba(0,0,0,.1); }\n.a { color: #fff; border: 1px solid white; }"), 2)
        self.assertEqual(cm.css_colors(".a { background: url(\"data:image/svg+xml,%23fff\"); color: var(--ink); } /* #000 */"), 0)
        self.assertEqual(cm.css_colors(".white-box { color: hsl(0 0% 0%); }"), 1, "名の一部（white-box）は色の名でない")
        # 言い切りの形だけが今は誤りの記述（打ち消し・過去は歴史）
        stale = cm.PYTHON_STALE.findall("組めない形は Python が答える。前は Python に尋ねた。今は Python に尋ねない。Python へ回す")
        self.assertEqual(stale, ["Python が答える", "Python へ回す"])
        # 150 行以上の関数（字の中の中括弧は数えない）
        body = "    let s = \"{{{\";\n" * (cm.LONG - 2)
        self.assertEqual(cm.long_functions("fn big() {\n" + body + "}\n", cm.RS_FN), 1)
        self.assertEqual(cm.long_functions("fn small() {\n" + body[: len(body) // 2] + "}\n", cm.RS_FN), 0)
        self.assertEqual(cm.long_functions("fn decl(&self);\nstruct A;\n" + "x\n" * 200, cm.RS_FN), 0, "宣言だけの fn は関数でない")
        self.assertEqual(len(cm.ROUTE_MATCH.findall("match (method, path) {\nmatch (req.path, req.method) {\nmatch (a, b) {")), 2)


if __name__ == "__main__":
    unittest.main()

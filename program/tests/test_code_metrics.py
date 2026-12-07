"""作りの評価関数の門（版 3.143.0。採点「リファクタリングの計画」の案 G・first_fixes 1。数え方は program/tools/code-metrics.py の頭のコメント）。

今の数が基準（tests/fixtures/code_metrics.json）と同じこと（増えたら落ち、減ったら基準を下げて締める）と、
数え方が狙いの物を数えて狙いでない物を数えないこと（変異）を見る。app を import しない（標準の部品だけ）
"""
import importlib.util
import json
import re
import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

PROGRAM = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("code_metrics", PROGRAM / "tools" / "code-metrics.py")
cm = importlib.util.module_from_spec(spec)
spec.loader.exec_module(cm)

LOT = "desktop/src/lot.rs"
APP_CSS = "program/app/static/css/app.css"
JS = "program/app/static/js"
RULES = f"{JS}/lotlist-rules.js"
DASH_EDITOR = f"{JS}/dashboard-editor.js"


@unittest.skipUnless(shutil.which("node"), "long_fn_js は node で数える（js-fn-metrics.mjs）")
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
        # 変異: 受け口を 1 つ、共通の手順（Lot::me_for）を使わずに足す（書く前の読み直し・me の読み出し・門番を手で書く。注に歴史の語りも）。
        # me の読み出しは or_answer! で包んだ形でも数える（版 3.143.0 の作った後の採点の割れ 4: 前は `let me = match` の字だけを数えた）
        lot = (cm.REPO / LOT).read_text(encoding="utf-8")
        extra = ("\nfn added_route(&self) -> Option<(u16, Value)> {\n    self.gate.forget();\n    let me = or_answer!(self.me_read(&s.access));\n"
                 "    if let Some(x) = crate::access::guard(m, p, &me) { return None; }\n    None\n}\n")
        extra += "/// 前は Python が答えた\n"
        at = lot.index("#[cfg(test)]")
        now = self.measure_with(LOT, lot[:at] + extra + lot[at:])
        bad = cm.compare(now, self.base)
        for kind in ("me_direct", "guard_direct", "gate_forget", "python_comment"):
            self.assertTrue(any(x.startswith(f"増えた: {kind} {LOT}") for x in bad), (kind, bad))

    def test_the_tests_of_a_file_are_not_counted(self):
        lot = (cm.REPO / LOT).read_text(encoding="utf-8")
        now = self.measure_with(LOT, lot + "\nfn more() { self.gate.forget(); } // Python が答える\n")
        self.assertEqual(cm.compare(now, self.base), [], "#[cfg(test)] より後は本体でない")

    def test_a_decrease_must_be_tightened(self):
        css = (cm.REPO / APP_CSS).read_text(encoding="utf-8")
        line = next(x for x in css.split("\n") if "#fff" in x and "--" not in x)   # 札の定義の外の色を 1 つ札に替える
        now = self.measure_with(APP_CSS, css.replace(line, line.replace("#fff", "var(--x)", 1), 1))
        self.assertTrue(any(x.startswith("減った: css_color " + APP_CSS) for x in cm.compare(now, self.base)))

    # ---- 画面の JS（版 3.146.0。採点「画面の JS の長い関数」（program/docs/SCORING_RECORDS.md の行）の案 E・first_fixes 6）----

    def test_js_fn_cases(self):
        # 人が書いた事例の表（行をまたぐテンプレートの字・無名の聞き手・包む関数の 3 つの形・.call・入れ子・メソッド・ES モジュール）
        doc = json.loads((cm.REPO / "program/tests/fixtures/js_fn_cases.json").read_text(encoding="utf-8"))
        got = cm.js_long_texts({f"case{i}.js": c["code"] for i, c in enumerate(doc["cases"])}, doc["long"])
        for i, c in enumerate(doc["cases"]):
            self.assertEqual(got[f"case{i}.js"], c["expect"], c["why"])

    def test_a_long_anonymous_listener_is_caught(self):
        # 変異: 関数の中に 150 行の無名の聞き手を足す（前の行の頭の数えは見なかった形）
        code = (cm.REPO / DASH_EDITOR).read_text(encoding="utf-8")
        at = code.index("  function bind(")
        extra = "  function wire(el) {\n    el.addEventListener(\"input\", () => {\n" + "      a();\n" * cm.LONG + "    });\n  }\n"
        bad = cm.compare(self.measure_with(DASH_EDITOR, code[:at] + extra + code[at:]), self.base)
        # wire と中の聞き手の 2 本（入れ子は 1 本ずつ。今の数によらず 2 本ふえる）。聞き手は呼ぶ物と最初の字の引数で名付ける
        grew = [re.fullmatch(rf"増えた: long_fn_js {re.escape(DASH_EDITOR)} (\d+) → (\d+)（重さを戻さない。共通の部品へ寄せる）", x) for x in bad]
        self.assertEqual([int(m[2]) - int(m[1]) for m in grew if m], [2], bad)
        names = [f["name"] for f in cm.js_long_texts({"x.js": extra})["x.js"]]
        self.assertEqual(names, ["wire", 'el.addEventListener("input")'])

    def test_template_braces_do_not_make_a_long_function(self):
        # 変異: 短い関数の行をまたぐテンプレートの字に開きの中括弧だけを書く（前の数えは閉じるまでを関数と見て長いと数えた）
        code = (cm.REPO / DASH_EDITOR).read_text(encoding="utf-8")
        at = code.index("  function bind(")
        extra = "  function tpl() {\n    return `{\n{\n{`;\n  }\n"
        self.assertEqual(cm.compare(self.measure_with(DASH_EDITOR, code[:at] + extra + code[at:]), self.base), [])

    def test_a_stale_exception_is_caught(self):
        # 変異: 例外の makeEditor の名を替える（例外が何も外さなくなり、名の替わった関数が数えに出る）
        code = (cm.REPO / RULES).read_text(encoding="utf-8")
        self.assertIn("function makeEditor(", code)
        bad = cm.compare(self.measure_with(RULES, code.replace("function makeEditor(", "function makeEditor2(", 1)), self.base)
        self.assertTrue(any(x.startswith(f"増えた: long_fn_js_stale {RULES} 0 → 1（例外の表") for x in bad), bad)
        self.assertTrue(any(x.startswith(f"増えた: long_fn_js {RULES}") for x in bad), bad)
        self.assertTrue(all(len(v["why"]) > 40 for v in cm.JS_LONG_EXCEPT.values()), "例外には理由を書く")

    def test_a_grown_exception_is_caught(self):
        # 変異: 例外の makeEditor の中に 1 行足す（上限 432 行を超える。版 3.146.0 の作った後の採点の割れ 5: 前は伸びても何も言わなかった）
        code = (cm.REPO / RULES).read_text(encoding="utf-8")
        at = code.index("    const treeView = () =>")
        bad = cm.compare(self.measure_with(RULES, code[:at] + "    let grown = 0;\n" + code[at:]), self.base)
        self.assertIn(f"増えた: long_fn_js_grown {RULES} 0 → 1（例外の関数が JS_LONG_EXCEPT の上限の行を超えた。伸ばさず部品へ出す（上限は上げない））", bad)
        self.assertEqual([x for x in bad if "long_fn_js " in x or "long_fn_js_stale" in x], [], "伸びても例外のまま（名は同じ）")
        # 上限ちょうどは通る（今の形）。0 の数え方も基準の totals に出す
        self.assertEqual(cm.JS_LONG_EXCEPT[f"{RULES}#makeEditor"]["max"], 432)
        totals = json.loads(cm.BASELINE.read_text(encoding="utf-8"))["totals"]
        self.assertTrue(all(k in totals for k in cm.ALWAYS), totals)

    def test_long_lines_and_globals_are_caught(self):
        code = (cm.REPO / DASH_EDITOR).read_text(encoding="utf-8")
        bad = cm.compare(self.measure_with(DASH_EDITOR, code + "\n// " + "x" * cm.LONG_LINE + "\n"), self.base)
        self.assertTrue(any(x.startswith(f"増えた: long_line_js {DASH_EDITOR}") for x in bad), bad)
        self.assertEqual(cm.compare(self.measure_with(DASH_EDITOR, code + "\n// " + "x" * (cm.LONG_LINE - 3) + "\n"), self.base), [],
                         "ちょうど 200 字は長くない")
        names_rel = cm.rel(cm.JS_NAMES)
        doc = json.loads(cm.JS_NAMES.read_text(encoding="utf-8"))
        doc["table"]["pages"]["index"]["globals"] = {"leaked": ["app.js"]}
        bad = cm.compare(self.measure_with(names_rel, json.dumps(doc, ensure_ascii=False)), self.base)
        self.assertIn(f"増えた: js_globals {names_rel} 0 → 1（重さを戻さない。共通の部品へ寄せる）", bad)

    def test_a_leaked_top_name_is_caught(self):
        # 変異: 頁の 1 つのファイルの頭に var leaked = 1; を足し、名と読み込み順の門の表を作り直す（js-names.mjs）と js_globals が増えて落ちる
        shared = "program/app/static/js/shared.js"
        with tempfile.TemporaryDirectory() as d:
            f = Path(d) / "override.json"
            f.write_text(json.dumps({shared: "var leaked = 1;\n" + (cm.REPO / shared).read_text(encoding="utf-8")}, ensure_ascii=False), encoding="utf-8")
            r = subprocess.run(["node", str(cm.REPO / "program/tools/js-names.mjs")], capture_output=True, text=True, encoding="utf-8", timeout=300,
                               env={**os.environ, "TPA_JS_NAMES_OVERRIDE": str(f)}, check=False)
        lines = r.stdout.split("\n")
        table = json.loads("\n".join(lines[lines.index("{"): lines.index("}") + 1]))
        self.assertEqual(table["pages"]["index"]["globals"], {"shared.js": 1}, r.stdout[-2000:])
        doc = json.loads(cm.JS_NAMES.read_text(encoding="utf-8"))
        doc["table"] = table
        names_rel = cm.rel(cm.JS_NAMES)
        bad = cm.compare(self.measure_with(names_rel, json.dumps(doc, ensure_ascii=False)), self.base)
        pages = sum("shared.js" in x["globals"] for x in table["pages"].values())   # shared.js を読む頁ごとに 1
        self.assertGreaterEqual(pages, 1)
        self.assertIn(f"増えた: js_globals {names_rel} 0 → {pages}（重さを戻さない。共通の部品へ寄せる）", bad)


    def test_how_each_kind_is_counted(self):
        # 札の定義と url の中の色は数えず、値に書いた色と色の名は数える
        self.assertEqual(cm.css_colors(":root { --ink: #222; --line: rgba(0,0,0,.1); }\n.a { color: #fff; border: 1px solid white; }"), 2)
        self.assertEqual(cm.css_colors(".a { background: url(\"data:image/svg+xml,%23fff\"); color: var(--ink); } /* #000 */"), 0)
        self.assertEqual(cm.css_colors(".white-box { color: hsl(0 0% 0%); }"), 1, "名の一部（white-box）は色の名でない")
        # 言い切りの形だけが今は誤りの記述（打ち消し・過去・仮の形は歴史）
        stale = cm.PYTHON_STALE.findall("組めない形は Python が答える。前は Python に尋ねた。今は Python に尋ねない。Python へ回す。"
                                        "置き場は Python に任せ、門番は断る。画面は Python が描く。Python が描けるかもしれない。窓が Python に回す。"
                                        "前は Python に任せた。Python に任せない。Python に回すと、Python がもう一度書く。Python に回して動かさない")
        self.assertEqual(stale, ["Python が答える", "Python へ回す", "Python に任せ、", "Python が描く", "Python が描ける", "Python に回す"])
        # 注の行で Python を名指す所（コードの行・小文字の python・行の後ろの注でない所は数えない）
        text = ("/// 前は Python が答えた\n    //! Python の repr と同じ字\nlet python = 1; // 窓\nfn a() { PythonNow::absent() }\n"
                "// python の小文字\nlet x = 1; // Python の後ろの注\n")
        self.assertEqual(len(cm.PYTHON_COMMENT.findall(text)), 2)
        # 意味の決まった札の使い所（値が同じだけで借りると、その札を替えたときに関係の無い所まで替わる）
        self.assertEqual(cm.css_bound(".db-armed{color:var(--origin)} .a{background:var(--h-input)} .b{color:var(--found-ink)}"), 3)
        self.assertEqual(cm.css_bound(".cfv-c-blue{color:var(--info-ink)} .cfv-b-red{border-color:#f00}"), 1, "利用者の配色はデータ")
        self.assertEqual(cm.css_bound(".pv-vl{stroke:var(--on-fill)} .x{fill:var(--warn-ink)} .y{color:var(--on-fill)}"), 2, "文字の札は color だけ")
        self.assertEqual(cm.css_bound(".a{color:var(--danger);background:var(--surface-1)} /* var(--origin) */"), 0)
        # 150 行以上の関数（字の中の中括弧は数えない）
        body = "    let s = \"{{{\";\n" * (cm.LONG - 2)
        self.assertEqual(cm.long_functions("fn big() {\n" + body + "}\n", cm.RS_FN), 1)
        self.assertEqual(cm.long_functions("fn small() {\n" + body[: len(body) // 2] + "}\n", cm.RS_FN), 0)
        self.assertEqual(cm.long_functions("fn decl(&self);\nstruct A;\n" + "x\n" * 200, cm.RS_FN), 0, "宣言だけの fn は関数でない")
        # 下のフォルダの本体も数え、mod tests; で分けた試験（tests.rs）は数えない
        src = cm.files()[0]
        self.assertTrue((cm.REPO / "desktop/src/lot/tests.rs").exists())
        self.assertNotIn(cm.REPO / "desktop/src/lot/tests.rs", src)
        self.assertTrue(all(p.name != "tests.rs" for p in src))
        self.assertEqual(len(cm.ROUTE_MATCH.findall("match (method, path) {\nmatch (req.path, req.method) {\nmatch (a, b) {")), 2)


if __name__ == "__main__":
    unittest.main()

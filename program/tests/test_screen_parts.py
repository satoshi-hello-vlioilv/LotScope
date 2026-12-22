# -*- coding: utf-8 -*-
"""画面の部品の評価関数を node で流す（node が無い所では飛ばす）:
- 式ビルダー（static/js/formula-builder.js）: 組み立てた物が式の決まり（list-formula.js）で読め、思ったとおりの値になる（formula-builder-check.mjs）
- Excel を組む部品（static/js/xlsx-writer.js）: 書いた .xlsx を標準の zipfile・xml で読み戻し、値・型・見出しの固定などが合う（xlsx-check.mjs）
- LotDsp を開く URL（static/js/lotdsp-url.js）: WaveLog と同じ URL（ロット番号・鋳造番号の linkkey・タブ）を作る（lotdsp-url-check.mjs）
- 変換表を一覧の列に当てる計画（static/js/conversions.js）: 列の見つけ方・足す所・当て直し・当てた式の答え（conv-plan-check.mjs）
- 行・列・値の札を引いて組み替える決まり（static/js/pivot-dnd.js）: 並べ替え・行 ⇔ 列・カラムの札から足す・入れ替え（pivot-dnd-check.mjs）
- 数の表示形式（static/js/num-format.js）: Excel の書式コード（区分・条件・色・桁・桁区切り・%・指数・字）と同じ字（num-format-check.mjs）
- 違うデータどうしの計算の式（static/js/dashboard-linkcalc.js）: 読み方・番号の付け直し・計の添え書き（linkcalc-check.mjs。版 3.183.0）
- 集計の答え → 表の形（lotlist-pivot-charts.js の buildModel）と、ダッシュボードの表の上位 N＋その他（dashboard-panels.js）: 総計を空の値の小計と
  取り違えない・上位＋その他＝総計（pivot-model-check.mjs。版 3.92.0）
- 計算列の式（static/js/list-formula.js）: 事例表 formula_cases.json の js 欄（窓の formula.rs も cargo test --test formula_cases で同じ表と比べる）と
  formula_regex_cases.json の js・jsWhy 欄が、いまの画面の式の答えと同じ（formula-parity.mjs・formula-regex-js.mjs。版 3.119.0 の作った後の直し 1:
  前は app を import する試験が同じ所を見ていた）。片割れの代用字は表の {"utf16": [単位]} の形にそろえて比べる
- ルールで作る列（static/js/lotlist-rules.js の formulaOf。版 3.123.0）: 事例の表 rule_formula_cases.json の式が画面の作る式と同じで、
  その式の答えと一覧のセルの道（ルールの判定）の答えが、人が書いた答えと同じ（rule-formula-check.mjs。窓は cargo test --test rule_formula_cases）
- ルール・この列の作り方の窓の条件の木の字（lotlist-rules.js の LotListRules._tree。版 3.146.0）: かっこの入れ子の上限・または で始まるかっこ・
  届かない行・元の値の無い列・式の条件・字の逃がしを、窓の状態を持たない部品に事例で当てる（rule-tree-check.mjs）
- 長期推移・設備の実力のグラフ（lotlist-pivot-charts.js の longModel・ltOpts・capPick）と積み上げを一時的に合計に（dashboard-panels.js の flatAnswer。版 3.136.0）:
  過去の年は月平均・今年は月ごと・途中の月は今年の月平均に入れない・率は Σ÷Σ・年度の始まり（longterm-check.mjs）
- ui-all.mjs の本ごとの一時の置き場（版 3.135.0）: 作り物の子で、通れば消える・落ちれば残して道を言う・TPA_KEEP_WORK=1 は残す（ui-all-tmp-check.mjs）
- 委譲の表（shared.js の TPA.delegate。版 3.146.0）: dashboard-editor.js の札の受け手の表が、表にする前の if の鎖と札ごと・2 つの札の組ごとに
  同じ受け手を選び、前の行に食われて届かない行が無い（delegate-check.mjs。事例の表 delegate_cases.json）。行の入れ替え・has と val の取り違え・
  同じ条件の行の変異で落ちる
- 画面の JS の通りを測る道具（js-coverage.mjs。版 3.146.0）: 作り物の頁で、頁を読む前に Profiler を始め・読むたびに字を変え・移る前に取り出すと
  if の鎖の通った枝と通らない枝が正しく出て、その 3 つを外す変異と頁の中から読み直す形がそれぞれ思った形で外れる（js-coverage-check.mjs。
  Chromium が要るので、Playwright が無い所では飛ばす。CI は ui-eval の仕事で流す）
- 評価関数の本の静的な見張り（版 3.135.0。node は要らない）: 本（ui-harness.mjs を import する .mjs）は一時の置き場を自分で作らない
  （mkdtempSync・os.tmpdir()・download.saveAs が無い。ダウンロード・取り込みは harness の download・upload でバイト列のまま）・
  マスタ管理のタブを描かれるのを待たずに押さない（querySelector('#masterTabs [data-tab=…]').click() が無い。harness の masterTab を使う）"""
import json
import os
import re
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

TOOLS = Path(__file__).resolve().parents[1] / "tools"
FIXTURES = Path(__file__).resolve().parent / "fixtures"
LIST_FORMULA = TOOLS.parent / "app" / "static" / "js" / "list-formula.js"


def units_if_lone(v):
    """片割れの代用字（U+D800〜U+DFFF の 1 字）を含む字 → 表の形 {"utf16": [単位]}（JSON の UTF-8 に書けないため）。ほかはそのまま"""
    if not (isinstance(v, str) and any("\ud800" <= ch <= "\udfff" for ch in v)):
        return v
    b = v.encode("utf-16-le", "surrogatepass")
    return {"utf16": [int.from_bytes(b[i:i + 2], "little") for i in range(0, len(b), 2)]}


def formula_answers(env=None):
    """formula_cases.json の cases を画面の式で答える → [js 欄の形]"""
    t = json.loads((FIXTURES / "formula_cases.json").read_text(encoding="utf-8"))
    with tempfile.TemporaryDirectory() as d:
        src = Path(d) / "cases.json"
        src.write_text(json.dumps({"cases": [{"expr": c["expr"], "row": c["row"]} for c in t["cases"]], "tables": t["tables"]}, ensure_ascii=False),
                       encoding="utf-8")
        r = subprocess.run(["node", str(TOOLS / "formula-parity.mjs"), str(src)], capture_output=True, text=True, encoding="utf-8",
                           timeout=300, env={**os.environ, **(env or {})}, check=False)
    assert r.returncode == 0, r.stderr
    return t["cases"], [{k: units_if_lone(v) for k, v in a.items()} for a in json.loads(r.stdout)]


def regex_answers(env=None):
    t = json.loads((FIXTURES / "formula_regex_cases.json").read_text(encoding="utf-8"))
    r = subprocess.run(["node", str(TOOLS / "formula-regex-js.mjs")], input=json.dumps([c["pattern"] for c in t["cases"]]), capture_output=True,
                       text=True, encoding="utf-8", timeout=120, env={**os.environ, **(env or {})}, check=False)
    assert r.returncode == 0, r.stderr
    return t["cases"], json.loads(r.stdout)


def mismatches(cases, got):
    return [(c["expr"], c["row"], c["js"], g) for c, g in zip(cases, got) if c["js"] != g]


@unittest.skipUnless(shutil.which("node"), "node がありません")
class ScreenParts(unittest.TestCase):
    def run_tool(self, name):
        r = subprocess.run(["node", str(TOOLS / name)], capture_output=True, text=True, encoding="utf-8", timeout=120)
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertTrue(r.stdout.splitlines()[-1].startswith("OK"), r.stdout)

    def test_every_kind_builds_a_formula_that_reads_and_gives_the_value(self):
        self.run_tool("formula-builder-check.mjs")

    @unittest.skipUnless(shutil.which("python3"), "python3 がありません（評価関数が読み戻しに使う）")
    def test_xlsx_writer_writes_a_workbook_that_reads_back(self):
        self.run_tool("xlsx-check.mjs")

    def test_lotdsp_url_is_the_same_as_wavelog(self):
        self.run_tool("lotdsp-url-check.mjs")

    def test_conversion_plan(self):
        self.run_tool("conv-plan-check.mjs")

    def test_number_format_codes_like_excel(self):
        self.run_tool("num-format-check.mjs")

    def test_linked_data_formulas(self):
        self.run_tool("linkcalc-check.mjs")

    def test_pivot_drag_and_drop_rules(self):
        self.run_tool("pivot-dnd-check.mjs")

    def test_pivot_table_model_and_top_rows(self):
        self.run_tool("pivot-model-check.mjs")

    def test_rule_columns_give_the_same_values(self):
        self.run_tool("rule-formula-check.mjs")

    def test_rule_tree_html(self):
        self.run_tool("rule-tree-check.mjs")

    def test_long_term_and_capacity_charts(self):
        self.run_tool("longterm-check.mjs")

    def test_formula_cases_are_the_answers_of_the_screen(self):
        cases, got = formula_answers()
        self.assertEqual(len(cases), len(got))
        self.assertGreaterEqual(len(cases), 4000)
        self.assertGreaterEqual(sum(1 for c in cases if isinstance(c["js"].get("value"), dict)), 9, "代用字の事例も比べている")
        bad = mismatches(cases, got)
        self.assertEqual(bad[:5], [], f"画面の式の答えが事例表 formula_cases.json の js 欄と違う（{len(bad)} 件）")

    def test_formula_regex_cases_are_the_answers_of_the_screen(self):
        cases, got = regex_answers()
        bad = [(c["pattern"], c["js"], c["jsWhy"], g) for c, g in zip(cases, got) if (c["js"], c["jsWhy"]) != (g["js"], g["why"])]
        self.assertEqual(len(cases), len(got))
        self.assertEqual(bad[:5], [], f"画面の式の正規表現の答えが formula_regex_cases.json の js 欄と違う（{len(bad)} 件）")

    def test_a_changed_screen_formula_is_found(self):
        """変異: list-formula.js の 1 関数（upper・regexRisk）を替えると、2 つの比べが落ちる"""
        src = LIST_FORMULA.read_text(encoding="utf-8")
        with tempfile.TemporaryDirectory() as d:
            p = Path(d) / "list-formula.js"
            a = "upper:a=>textOf(a[0]).toUpperCase(),"
            self.assertIn(a, src)
            p.write_text(src.replace(a, "upper:a=>textOf(a[0]).toLowerCase(),"), encoding="utf-8")
            cases, got = formula_answers({"TPA_LIST_FORMULA": str(p)})
            self.assertTrue(mismatches(cases, got), "upper を替えても落ちない")
            mutated = src.replace("function regexRisk(", "function regexRisk(p){return '';}\nfunction regexRiskOld(", 1)
            self.assertNotEqual(mutated, src, "list-formula.js に regexRisk の関数が無い")
            p.write_text(mutated, encoding="utf-8")
            cases, got = regex_answers({"TPA_LIST_FORMULA": str(p)})
            self.assertTrue(any(c["js"] != g["js"] for c, g in zip(cases, got)), "regexRisk を替えても落ちない")


def books():
    """評価関数の本（ui-all.mjs の tools と同じ決め: ui-harness.mjs を import する program/tools の .mjs。道具そのもの・ui-all・ui-diff を除く）→ {名: 字}"""
    out = {}
    for f in sorted(TOOLS.glob("*.mjs")):
        if f.name in ("ui-harness.mjs", "ui-all.mjs", "ui-diff.mjs"):
            continue
        text = f.read_text(encoding="utf-8")
        if re.search(r"""from\s+["']\./ui-harness\.mjs["']|import\(["']\./ui-harness\.mjs["']\)""", text):
            out[f.name] = text
    return out


# 本が一時の置き場を自分で作る書き方（版 3.135.0。前は xl-・pv-・mk-・tpa-cvb-・tpa-convio- が /tmp に残った。一時の置き場を作るのは ui-harness.mjs の係だけ:
# 持ち主の印つきの作業フォルダ ownedWork・落ちた回だけ書き出す keepFile・引数の無い出力フォルダ outDir）
TEMP_USES = [("mkdtempSync", re.compile(r"\bmkdtempSync\b")), ("os.tmpdir()", re.compile(r"\btmpdir\(")), ("download.saveAs", re.compile(r"\.saveAs\("))]
# マスタ管理のタブを masterTab を通らずに押す書き方（版 3.135.0。ui-eval-unify・qualitygroup が揺れた。harness の masterTab は待ってから押す）。
# 版 3.135.0 の作った後の採点の割れ e: 前は querySelector('#masterTabs [data-tab=…]').click() の形だけを見て、p.click('#masterTabs …')・
# querySelectorAll('#masterTabs .tab').find(…).click()・本の中の押す係（click(p, '#masterTabs …')）を見なかった。今は 1 つの文（; で区切る）の中に
# #masterTabs を含む字と click があれば止める（読むだけ〈$$eval・textContent〉・待つだけ・masterTab(p, 名) は当たらない）。ui-harness.mjs は本でないので見ない
TAB_SEL = re.compile(r"""[`'"][^`'"\n]*#masterTabs[^`'"\n]*[`'"]""")
TAB_CLICK = re.compile(r"\bclick\b")


def temp_offenders(texts):
    return [(name, what) for name, text in texts.items() for what, pat in TEMP_USES if pat.search(text)]


def tab_offenders(texts):
    return [(name, seg.strip()) for name, text in texts.items() for line in text.splitlines() for seg in line.split(";")
            if TAB_SEL.search(seg) and TAB_CLICK.search(seg)]


class BookWatch(unittest.TestCase):
    def test_books_do_not_make_temp_folders(self):
        texts = books()
        self.assertGreaterEqual(len(texts), 70, "本の見つけ方が壊れた")
        self.assertEqual(temp_offenders(texts), [], "本が一時の置き場を自分で作る（harness の download・upload・outDir・ownedWork を使う）")

    def test_a_book_that_makes_a_temp_folder_is_found(self):
        """変異: ui-eval-excel.mjs に前の mkdtemp・saveAs を戻すと落ちる"""
        texts = books()
        self.assertEqual(texts["ui-eval-excel.mjs"].count("download(p, click)"), 1)
        texts["ui-eval-excel.mjs"] = texts["ui-eval-excel.mjs"].replace(
            "const save = (p, click) => download(p, click);",
            'const dir = fs.mkdtempSync(path.join(os.tmpdir(), "xl-"));\n'
            "async function save(p, click) { const [dl] = await Promise.all([p.waitForEvent(\"download\"), click()]); "
            "const f = path.join(dir, dl.suggestedFilename()); await dl.saveAs(f); return f; }")
        self.assertEqual(sorted(w for n, w in temp_offenders(texts) if n == "ui-eval-excel.mjs"), ["download.saveAs", "mkdtempSync", "os.tmpdir()"])

    def test_books_wait_for_the_master_tabs(self):
        self.assertEqual(tab_offenders(books()), [], "マスタ管理のタブを待たずに押す（harness の masterTab を使う）")

    def test_a_book_that_clicks_a_tab_without_waiting_is_found(self):
        """変異: ui-eval-unify.mjs に前の押し方を戻すと落ちる"""
        texts = books()
        a = "await masterTab(p, tab, 900);"
        self.assertIn(a, texts["ui-eval-unify.mjs"])
        texts["ui-eval-unify.mjs"] = texts["ui-eval-unify.mjs"].replace(
            a, 'await p.evaluate((t) => document.querySelector(`#masterTabs [data-tab="${t}"]`).click(), tab); await sleep(900);')
        self.assertEqual([n for n, _ in tab_offenders(texts)], ["ui-eval-unify.mjs"])

    def test_other_ways_to_click_a_tab_without_waiting_are_found(self):
        """変異（版 3.135.0 の作った後の採点の割れ e）: masterTab を通らずに押す書き方は、どれも止まる"""
        bad = [
            'await p.click(\'#masterTabs [data-tab="conv"]\');',
            'await p.evaluate(() => [...document.querySelectorAll("#masterTabs .tab")].find((b) => b.dataset.tab !== "conv")?.click());',
            'await click(p, \'#masterTabs [data-tab="egroups"]\');',
            'await p.locator("#masterTabs .tab", { hasText: "変換表" }).click();',
            'await p.$eval(`#masterTabs [data-tab="${t}"]`, (b) => b.click());',
        ]
        for i, line in enumerate(bad):
            with self.subTest(line=line):
                self.assertEqual(len(tab_offenders({f"b{i}": f"const x = 1;\n  {line}\n"})), 1)

    def test_good_ways_are_not_stopped(self):
        """良い書き方（masterTab・読むだけ・待つだけ・ほかの物を押す）は止めない"""
        good = [
            'await masterTab(p, "conv"); await p.waitForSelector("[data-cv-save]");',
            'await p.waitForSelector(\'#masterTabs [data-tab="conv"]\'); await masterTab(p, "conv");',
            'const other = await p.$$eval("#masterTabs .tab", (bs) => bs.map((b) => b.dataset.tab).find((t) => t && t !== "conv")); if (other) await masterTab(p, other);',
            'const t = await p.evaluate(() => document.querySelector("#masterTabs .tab.active")?.dataset.tab);',
            'const n = await p.$(\'#masterTabs [data-tab="paths"]\'); await p.click("#masterBtn");',
        ]
        self.assertEqual(tab_offenders({"g": "\n".join(good)}), [])


@unittest.skipUnless(shutil.which("node"), "node がありません")
class Delegate(unittest.TestCase):
    JS = TOOLS.parent / "app" / "static" / "js"
    EDITOR = "dashboard-editor.js"

    def check(self, editor=None, shared=None):
        """delegate-check.mjs を流す（editor・shared: dashboard-editor.js・shared.js の字を替えた写しで流す）"""
        with tempfile.TemporaryDirectory() as d:
            env = dict(os.environ)
            if editor is not None or shared is not None:
                (Path(d) / "shared.js").write_text(shared if shared is not None else (self.JS / "shared.js").read_text(encoding="utf-8"), encoding="utf-8")
                (Path(d) / self.EDITOR).write_text(editor if editor is not None else self.source(), encoding="utf-8")
                env["TPA_DELEGATE_JS"] = d
            return subprocess.run(["node", str(TOOLS / "delegate-check.mjs")], capture_output=True, text=True, encoding="utf-8", timeout=300,
                                  env=env, check=False)

    def source(self):
        return (self.JS / self.EDITOR).read_text(encoding="utf-8")

    def test_the_tables_choose_the_same_handlers_as_the_old_chains(self):
        r = self.check()
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("delegate の確かめ: OK", r.stdout)

    def mutated(self, old, new):
        src = self.source()
        self.assertEqual(src.count(old), 1, old)
        r = self.check(src.replace(old, new, 1))
        self.assertNotEqual(r.returncode, 0, r.stdout)
        return r.stdout + r.stderr

    def test_swapped_rows_are_found(self):
        # 変異: 2 つの行の並びを入れ替える（同じ要素に 2 つの札が付くと、前と違う受け手が選ばれる）
        a = '    [D.has("deCancel"), () => host.onCancel()],\n'
        b = '    [D.has("deApply"), () => apply()],\n'
        out = self.mutated(a + b, b + a)
        self.assertIn("ON_CLICK", out)

    def test_has_and_val_mixed_up_are_found(self):
        # 変異: 札がある（has）を札が空でない（val）に取り違える（値の空の札で、前は選ばれた受け手が選ばれない）
        out = self.mutated('[D.has("deTab"), ', '[D.val("deTab"), ')
        self.assertIn("data-de-tab", out)

    def test_an_unreachable_row_is_found(self):
        # 変異: 前の行と同じ条件の行を足す（前の行に食われて届かない）
        out = self.mutated('    [D.has("deCancel"), () => host.onCancel()],\n',
                           '    [D.has("deCancel"), () => host.onCancel()],\n    [D.has("deCancel"), () => host.onApply(TPA.clone(p))],\n')
        self.assertIn("同じ条件", out)

    # 版 3.146.0 の作った後の採点の割れ 1: 前の確かめは表の行の条件だけを比べ、TPA.delegate の選び方と、受け手の体を見なかった

    def shared_mutated(self, old, new):
        src = (self.JS / "shared.js").read_text(encoding="utf-8")
        self.assertEqual(src.count(old), 1, old)
        r = self.check(shared=src.replace(old, new, 1))
        self.assertNotEqual(r.returncode, 0, r.stdout)
        return r.stdout + r.stderr

    def test_the_table_pick_is_the_first_match(self):
        # 変異: TPA.delegate の選び方を最後に当たる行にする（同じ要素に 2 つの札が付くと、前の鎖と違う受け手になる）
        self.shared_mutated("rows.find(([c]) => hit(c, el))", "rows.findLast(([c]) => hit(c, el))")

    def test_the_run_passes_the_event(self):
        # 変異: 受け手に知らせ（e）を渡さない
        out = self.shared_mutated("if (r) r[1](el, ...args);", "if (r) r[1](el);")
        self.assertIn("知らせ", out)

    def test_swapped_handler_bodies_are_found(self):
        # 変異: 2 つの行の受け手だけを入れ替える（条件は前と同じで、体が前の鎖と違う）
        out = self.mutated('[D.has("deFncolorx"), () => setFmt("ncolor", "")],\n    [D.has("deFitcols"), () => fitColumns()],',
                           '[D.has("deFncolorx"), () => fitColumns()],\n    [D.has("deFitcols"), () => setFmt("ncolor", "")],')
        self.assertIn("体が前の鎖の体と違う", out)

    def test_the_all_row_comes_before_the_equip_row(self):
        # 変異: 設備の「全部」の行を設備の札の行の後ろへ回す（両方の札の要素で、前の鎖と違って 1 台の受け手が選ばれる）
        a = '    [D.is("[data-ck-deq-all]"), () => setEquips([])],\n'
        src = self.source()
        self.assertEqual(src.count(a), 1)
        rest = src.replace(a, "", 1)
        j = rest.index('    [D.has("ckDeq"), (x) => {')
        k = rest.index("    }],\n", j) + len("    }],\n")
        r = self.check(rest[:k] + a + rest[k:])
        self.assertNotEqual(r.returncode, 0, r.stdout)
        self.assertIn('"data-ck-deq-all"', r.stdout + r.stderr)

    def test_an_emptied_handler_is_found(self):
        # 変異: 受け手の体を空にする
        out = self.mutated('[D.has("deGadd"), () => addGroup()]', '[D.has("deGadd"), () => {}]')
        self.assertIn("has:deGadd", out)


class Parts(unittest.TestCase):
    """割った部品（集計表のグラフ・3D の移りの場面・結合の欄）が、割る前（6e2f13e）と同じ物を出すか（parts-check.mjs。版 3.146.0 の作った後の採点の割れ 6）"""
    JS = TOOLS.parent / "app" / "static" / "js"

    def check(self, name=None, old=None, new=None, only=None):
        with tempfile.TemporaryDirectory() as d:
            env = dict(os.environ)
            if only:
                env["TPA_PARTS_ONLY"] = only
            if name is not None:
                for f in self.JS.glob("*.js"):
                    shutil.copy(f, Path(d) / f.name)
                src = (self.JS / name).read_text(encoding="utf-8")
                self.assertEqual(src.count(old), 1, old)
                (Path(d) / name).write_text(src.replace(old, new, 1), encoding="utf-8")
                env["TPA_PARTS_JS"] = d
                env["TPA_PARTS_FIRST"] = "1"   # 変異は落ちることだけを見る: 最初に違った組で止める（版 3.147.0）
            return subprocess.run(["node", str(TOOLS / "parts-check.mjs")], capture_output=True, text=True, encoding="utf-8", timeout=600,
                                  env=env, check=False)

    def test_the_split_parts_give_what_they_gave_before(self):
        r = self.check()
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertTrue(r.stdout.splitlines()[-1].startswith("OK"), r.stdout)

    def test_mutants_are_found(self):
        # 変異: 割った部品を呼ぶ順を替える・渡す物を空にする（どれも画面の字・組んだ物が変わる）
        for name, old, new, only, where in [
            ("lotlist-pivot-charts.js", "let g = trendAxes(t) + trendMarks(t);", "let g = trendMarks(t) + trendAxes(t);", "charts", "グラフ"),
            ("explain3d.js", "  stationStrip(f, k, cursor);\n  const pairMid = stationMarks(f);", "  const pairMid = stationMarks(f);\n  stationStrip(f, k, cursor);",
             "scene3d", "3D"),
            ("master-join.js", "n: counts(stats[i]) });", "n: null });", "join", "結合の欄"),
        ]:
            with self.subTest(name):
                r = self.check(name, old, new, only)
                self.assertNotEqual(r.returncode, 0, r.stdout)
                self.assertIn(where, r.stdout + r.stderr)


def has_chromium():
    """ui-harness.mjs が Playwright（npm の全体の置き場）を読めるか"""
    if not shutil.which("node"):
        return False
    r = subprocess.run(["node", "--input-type=module", "-e",
                        f"import {{ chromium }} from {json.dumps((TOOLS / 'ui-harness.mjs').as_uri())}; process.exit(chromium ? 0 : 3)"],
                       capture_output=True, text=True, encoding="utf-8", timeout=120, check=False)
    return r.returncode == 0


@unittest.skipUnless(has_chromium(), "Playwright（Chromium）がありません")
class JsCoverage(unittest.TestCase):
    def test_the_coverage_tool_takes_branches_and_finds_its_own_breakage(self):
        r = subprocess.run(["node", str(TOOLS / "js-coverage-check.mjs")], capture_output=True, text=True, encoding="utf-8", timeout=300, check=False)
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("js-coverage の確かめ: OK", r.stdout)


@unittest.skipUnless(shutil.which("node"), "node がありません")
class UiAllWork(unittest.TestCase):
    def check(self, env=None):
        return subprocess.run(["node", str(TOOLS / "ui-all-tmp-check.mjs")], capture_output=True, text=True, encoding="utf-8", timeout=120,
                              env={**os.environ, **(env or {})}, check=False)

    def test_each_book_gets_a_work_folder_that_is_kept_only_when_it_fails(self):
        r = self.check()
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertTrue(r.stdout.splitlines()[-1].startswith("OK"), r.stdout)

    def test_a_work_folder_that_is_not_removed_is_found(self):
        """変異: ui-all.mjs の settleWork から消す所を外すと、① が落ちる"""
        src = (TOOLS / "ui-all.mjs").read_text(encoding="utf-8")
        a = "  rm();\n  if (fs.existsSync(tmp)) { await sleep(wait); rm(); }\n"
        self.assertEqual(src.count(a), 1)
        with tempfile.TemporaryDirectory() as d:
            m = Path(d) / "ui-all.mjs"
            m.write_text(src.replace(a, ""), encoding="utf-8")
            r = self.check({"TPA_UI_ALL": str(m)})
        self.assertNotEqual(r.returncode, 0, r.stdout)
        self.assertIn("NG  ① 0 で終わる → 置き場は消える", r.stdout)


if __name__ == "__main__":
    unittest.main()

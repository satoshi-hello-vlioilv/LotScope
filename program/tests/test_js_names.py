# -*- coding: utf-8 -*-
"""画面の JS の名と読み込み順の門（program/tools/js-names.mjs。版 3.145.0。採点「画面の JS の作り」（program/docs/SCORING_RECORDS.md の行）の案 G）を
確かめる（node が無い所では飛ばす）:
- 今の画面の JS は門を通り、表（公開名の登録 tests/fixtures/js_names.json）が今の形と同じ
- スコープを解く部品（js-scope.mjs）が、人が書いた事例の表 js_scope_cases.json と同じ答えを出す
- 門の決まり 1〜9 に反する形を、画面の JS・頁・評価関数の字を差し替えて入れると、門が落ち、その決まりの言葉を言う
  （版 3.144.0 まであった app.js の moveTo の無い名 opts も、ここで戻して落ちることを見る）
- 作った後の採点の割れ（C1〜C9: 窓が流し込む自己診断・TPA の中の順・window の別の読み方・頁の注と属性・名で渡す関数・モジュールの中の名・
  読み込み時に走る呼び返し）の形も、入れると落ちる"""
import json
import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
TOOL = REPO / "program" / "tools" / "js-names.mjs"
JS = "program/app/static/js/"
INDEX = "program/app/templates/index.html"


def read(rel):
    return (REPO / rel).read_text(encoding="utf-8")


_served = None


def gate(override=None, mode="--check"):
    """門を流す → (終了コード, 出力)。override は {repo からの道: 字}。--check は起こしたままの node（js-names.mjs --serve。版 3.147.0）に
    1 行ずつ渡す（差し替えていないファイルを読み直さない。前は 1 回ごとに node を起こし、試験の時間の大半が読み直しだった）"""
    global _served
    if mode == "--check":
        if _served is None or _served.poll() is not None:
            _served = subprocess.Popen(["node", str(TOOL), "--serve"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, encoding="utf-8")
        _served.stdin.write(json.dumps(override or {}, ensure_ascii=False) + "\n")
        _served.stdin.flush()
        line = _served.stdout.readline()
        if not line:
            raise AssertionError("js-names.mjs --serve が答えずに止まった")
        r = json.loads(line)
        return r["rc"], r["out"]
    env = dict(os.environ)
    with tempfile.TemporaryDirectory() as d:
        if override:
            f = Path(d) / "override.json"
            f.write_text(json.dumps(override, ensure_ascii=False), encoding="utf-8")
            env["TPA_JS_NAMES_OVERRIDE"] = str(f)
        r = subprocess.run(["node", str(TOOL), mode], capture_output=True, text=True, encoding="utf-8", timeout=300, env=env, check=False)
    return r.returncode, r.stdout + r.stderr


def tearDownModule():
    if _served is not None:
        _served.stdin.close()
        _served.wait(timeout=60)


def swap(rel, old, new, count=1):
    """rel の字の old を new に替えた {rel: 字}（old が思った数だけ無ければ試験の書き違い）"""
    t = read(rel)
    if (count is not None and t.count(old) != count) or not t.count(old):
        raise AssertionError(f"{rel} に {old!r} が {t.count(old)} 個（{count or '1 個以上'}のはず）")
    return {rel: t.replace(old, new)}


@unittest.skipUnless(shutil.which("node"), "node がありません")
class JsNames(unittest.TestCase):
    def test_gate_passes_on_the_current_code(self):
        rc, out = gate()
        self.assertEqual(rc, 0, out)
        self.assertIn("js-names: OK", out)

    def test_the_served_gate_forgets_the_last_swap(self):
        # 起こしたままの門（--serve。版 3.147.0）: 前の差し替えが次の回に残らない（同じ node で落ちる → 通る → 落ちる）
        bad = swap(JS + "app.js", "hiddenScreen(name, { focus });", "hiddenScreen(name, opts);")
        for override, rc in [(bad, 1), (None, 0), (bad, 1)]:
            self.assertEqual(gate(override)[0], rc)

    def test_scope_cases(self):
        rc, out = gate(mode="--scope-cases")
        self.assertEqual(rc, 0, out)
        self.assertIn("js-scope の事例: OK", out)

    def assert_fails(self, override, *words):
        rc, out = gate(override)
        self.assertEqual(rc, 1, out)
        for w in words:
            self.assertIn(w, out)

    def test_rule1_a_name_nobody_places(self):
        # 版 3.144.0 の割れ: moveTo の中で、引数に無い名 opts を使った
        self.assert_fails(swap(JS + "app.js", "hiddenScreen(name, { focus });", "hiddenScreen(name, opts);"), "opts を置く所が頁に無い")

    def test_rule1_typeof_of_a_name_nobody_places_is_a_silent_branch(self):
        self.assert_fails(swap(JS + "json-expand.js", '"use strict";', '"use strict";\nfunction zzProbe() { if (typeof NoSuchThing === "function") NoSuchThing(); }'),
                          "NoSuchThing を置く所が頁に無い（typeof")

    def test_rule1_assigning_an_undeclared_name(self):
        self.assert_fails(swap(JS + "json-expand.js", '"use strict";', '"use strict";\nfunction zzLeak() { leakedName = 1; }'), "宣言の無い名 leakedName に代入")

    def test_rule1_a_misspelt_placed_name(self):
        self.assert_fails(swap(JS + "hardcopy.js", "window.Hardcopy =", "window.HardCopy ="), "Hardcopy を置く所が頁に無い")

    def test_rule2_a_misspelt_window_read(self):
        self.assert_fails(swap(JS + "lotlist.js", "window.openMasterAt", "window.openMastrAt", None), "window.openMastrAt を置く所が頁に無い")

    def test_rule3_a_misspelt_tpa_member(self):
        self.assert_fails(swap(JS + "lotlist-formats.js", "TPA.dismissable(", "TPA.dismisable(", None), "TPA.dismisable は TPA に無い")

    def test_rule3_a_misspelt_key_of_a_tpa_object(self):
        self.assert_fails(swap(JS + "app.js", "TPA.unsaved.leave(", "TPA.unsaved.leav(", None), "TPA.unsaved.leav は TPA.unsaved に無い")

    def test_rule4_load_order(self):
        # shared.js（TPA を置く）を、読み込み時に TPA を使う unsaved.js より後に読む
        t = read(INDEX)
        a = "<script src=\"{{ url_for('static', filename='js/shared.js') }}\"></script>\n"
        b = "<script src=\"{{ url_for('static', filename='js/unsaved.js') }}\"></script>\n"
        self.assertEqual(t.count(a + b), 1)
        self.assert_fails({INDEX: t.replace(a + b, b + a)}, "unsaved.js", "TPA を読み込み時に使うが")

    def test_rule5_two_files_place_one_name(self):
        self.assert_fails(swap(JS + "lotlist-card.js", '"use strict";', '"use strict";\nwindow.LotList = window.LotList;'), "LotList を lotlist-card.js・lotlist.js が置く（決まり 5")

    def test_rule5_a_stale_exception(self):
        t = read(JS + "lotlist-profile.js")
        self.assertIn("window.__tpaQuitting = true;", t)
        self.assert_fails({JS + "lotlist-profile.js": t.replace("window.__tpaQuitting = true;", "void 0;")}, "SHARED の __tpaQuitting は")

    def test_rule6_top_level_names_clash(self):
        self.assert_fails({JS + "virtual-rows.js": read(JS + "virtual-rows.js") + "\nfunction zzClash() {}\n",
                           JS + "xlsx-writer.js": read(JS + "xlsx-writer.js") + "\nfunction zzClash() {}\n"}, "頭の宣言 zzClash が")

    def test_rule7_a_tool_sends_a_name_the_page_does_not_have(self):
        # 包む前の形（app.js の頭の名を裸で使う）に戻すと落ちる
        self.assert_fails(swap("program/tools/ui-eval-recommend.mjs", "TPA.app.pollUpdate()", "pollUpdate()", None),
                          "ui-eval-recommend.mjs", "pollUpdate を使うが、頁に置く所が無い（決まり 7")

    def test_rule8_a_file_no_page_reads(self):
        t = read(INDEX)
        line = "<script src=\"{{ url_for('static', filename='js/pivot-dnd.js') }}\"></script>\n"
        self.assertEqual(t.count(line), 1)
        self.assert_fails({INDEX: t.replace(line, "")}, "pivot-dnd.js はどの頁にも入らない")

    def test_rule3_a_misspelt_app_port_in_a_tool(self):
        self.assert_fails(swap("program/tools/ui-eval-recommend.mjs", "TPA.app.pollUpdate()", "TPA.app.pollUpdat()", None),
                          "ui-eval-recommend.mjs", "TPA.app.pollUpdat は TPA.app に無い")

    def test_rule9_an_unused_app_port(self):
        self.assert_fails(swap(JS + "app.js", "window.TPA.app = { showScreen,", "window.TPA.app = { showScreen, moveTo,"), "TPA.app.moveTo はどこも使わない（決まり 9")

    def test_app_js_puts_no_name_into_the_global(self):
        # 版 3.145.0: app.js を関数に包み、頭の宣言 195 を共有の大域から外した。包みを外すと表の globals に戻り、門が落ちる
        table = json.loads(read("program/tests/fixtures/js_names.json"))["table"]
        self.assertEqual({p: t["globals"] for p, t in table["pages"].items()}, {"index": {}, "lotdsp_link": {}, "splash": {}})
        t = read(JS + "app.js")
        self.assertTrue(t.startswith('(function () {\n"use strict";'))
        unwrapped = t.replace('(function () {\n"use strict";', '"use strict";', 1).rsplit("})();", 1)[0]
        self.assert_fails({JS + "app.js": unwrapped}, "表が")

    def test_dynamic_parent_must_load_the_file(self):
        self.assert_fails(swap(JS + "dashboard.js", "dashboard-drill.js", "dashboard-drill2.js", None), "DYNAMIC の dashboard-drill.js を dashboard.js が読まない")

    def test_module_exports_match_the_consumer(self):
        self.assert_fails(swap(JS + "explain3d.js", "export function pause(", "export function pauseAll("), "pause を使うが export に無い")

    # 作った後の採点（採点「画面の JS の作り」（program/docs/SCORING_RECORDS.md の行）の作った後。割れ C1〜C9）で、門が通してしまった形。どれも今は落ちる
    def test_injected_selftest_uses_only_the_port_and_legacy_names_inside_it(self):
        st = "desktop/src/selftest.js"
        # C1: 包んだ後の app.js の名を裸で読む（自己診断が「起動が終わる」で落ちた形）
        self.assert_fails(swap(st, "const hid = (appApi().state.me || {}).hiddenTabs", "const hid = (state.me || {}).hiddenTabs"), "selftest.js", "state を置く所が頁に無い")
        # 口の書き違い（appApi() の属性は TPA.app の口と突き合わせる）
        self.assert_fails(swap(st, "Object.entries(appApi().FIXED_TAB_KEY)", "Object.entries(appApi().FIXED_TAB_KEYS)"), "TPA.app.FIXED_TAB_KEYS は TPA.app に無い")
        # 古い例外を残さない
        self.assert_fails(swap(st, 'legacy: typeof boot === "function"', "legacy: true"), "INJECTED の legacy の boot を appApi の中で使っていない")
        # 窓が流し込まなくなったのに模型に残す
        self.assert_fails(swap("desktop/src/main.rs", "w.eval(SELFTEST_JS)", "w.eval(SELFTEST_JS_X)"), "INJECTED の desktop/src/selftest.js")

    def test_rule4_inside_tpa(self):
        # C3: TPA.app は app.js（後に読む）が最後に置く。読み込み時に受けると TypeError
        for code in ("const zzGo = TPA.app.showScreen;", "const zzOpen = TPA.pathPick.open;"):
            with self.subTest(code=code):
                self.assert_fails(swap(JS + "lotlist.js", '"use strict";\n', '"use strict";\n' + code + "\n"), "lotlist.js", "を読み込み時に使うが")

    def test_other_ways_to_read_the_window_and_tpa(self):
        # C4: globalThis・self・字の鍵・分割代入・別名・in の書き違いも落ちる
        old = "window.Hardcopy && Hardcopy[f](el, part)"
        for new in ("globalThis.Hardcopz && Hardcopy[f](el, part)", "self.Hardcopz && Hardcopy[f](el, part)",
                    'window["Hardcopz"] && Hardcopy[f](el, part)', '"Hardcopz" in window && Hardcopy[f](el, part)'):
            with self.subTest(new=new):
                self.assert_fails(swap(JS + "dashboard.js", old, new), "Hardcopz を置く所が頁に無い")
        for code, word in (("(() => { const { Hardcopz } = window; return Hardcopz; })();", "Hardcopz を置く所が頁に無い"),
                           ("function zzW() { return w.Hardcopz; } const w = window;", "Hardcopz を置く所が頁に無い"),
                           ("const { escc } = TPA;", "TPA.escc は TPA に無い"), ("const T = TPA; T.escc;", "TPA.escc は TPA に無い")):
            with self.subTest(code=code):
                self.assert_fails({JS + "hardcopy.js": read(JS + "hardcopy.js") + "\n" + code + "\n"}, word)

    def test_the_page_model_reads_comments_conditions_and_attributes(self):
        # C5: 注に入れた script は読まない・{% if %} の中・defer・async・type="module"・読めない src は落とす
        t = read(INDEX)
        dnd = "<script src=\"{{ url_for('static', filename='js/pivot-dnd.js') }}\"></script>"
        shared = "<script src=\"{{ url_for('static', filename='js/shared.js') }}\"></script>"
        self.assertEqual((t.count(dnd), t.count(shared)), (1, 1))
        for new, word in ((f"<!-- {dnd} -->", "pivot-dnd.js はどの頁にも入らない"), (f"{{% if false %}}{dnd}{{% endif %}}", "{% if %}・{% for %} の中の script"),
                          (dnd.replace("<script ", "<script defer "), "defer・async"), (dnd.replace("<script ", "<script async "), "defer・async"),
                          (dnd.replace("<script ", '<script type="module" '), 'type="module"'), ('<script src="/static/js/pivot-dnd.js"></script>', "src を url_for")):
            with self.subTest(new=new):
                self.assert_fails({INDEX: t.replace(dnd, new)}, word)
        # 中身が JS でない script（type="text/template"）は読まない: そこで置く名が無くなる
        ui = '<script nonce="{{ csp_nonce }}">window.TPA_UI_STATE'
        self.assertEqual(t.count(ui), 1)
        self.assert_fails({INDEX: t.replace(ui, '<script type="text/template" nonce="{{ csp_nonce }}">window.TPA_UI_STATE')}, "TPA_UI_STATE を置く所が頁に無い")

    def test_rule7_a_sent_function_passed_by_name(self):
        # C6: 名で渡す関数も、呼ぶ所から見える宣言を引いて見る
        tool = "program/tools/ui-eval-recommend.mjs"
        for code in ("const zzF = () => pollUpdate(); await page.evaluate(zzF);", "function zzG() { pollUpdate(); } await page.evaluate(zzG);"):
            with self.subTest(code=code):
                old = "await page.evaluate(() => TPA.app.pollUpdate()); await sleep(600);"
                self.assertIn(old, read(tool))
                self.assert_fails({tool: read(tool).replace(old, code + " await sleep(600);", 1)}, "ui-eval-recommend.mjs", "pollUpdate を使うが、頁に置く所が無い（決まり 7")

    def test_names_inside_the_es_module_and_its_consumer(self):
        # C7: モジュールの中の名（大域に置く・無い名・TPA の書き違い）と、受け手の分割代入
        mod = JS + "explain3d.js"
        for code, word in (("window.ZzLeak = 1;", "window.ZzLeak を置く（ES モジュールは"), ("export function zzR() { return NoSuchGlobalZZ; }", "NoSuchGlobalZZ を置く所が頁に無い（ES モジュール）"),
                           ("export function zzT() { return TPA.escc; }", "TPA.escc は TPA に無い")):
            with self.subTest(code=code):
                self.assert_fails({mod: read(mod) + "\n" + code + "\n"}, word)
        self.assert_fails(swap(JS + "app.js", "const m = await explainModule();", "const m = await explainModule(); const { shoe } = m; void shoe;"), "shoe を使うが export に無い")

    def test_load_time_callbacks(self):
        # C9: 読み込み時の forEach の呼び返し・static ブロック・static の欄・.call の IIFE の中は読み込み時（Dashboard は後に読む dashboard.js が置く）
        for code in ("[1].forEach(() => Dashboard.focusPanelTitled);", "class ZzK { static { void Dashboard.focusPanelTitled; } }",
                     "class ZzK2 { static f = Dashboard.focusPanelTitled; }", "(function () { void Dashboard.focusPanelTitled; }).call(this);"):
            with self.subTest(code=code):
                self.assert_fails(swap(JS + "lotlist.js", '"use strict";\n', '"use strict";\n' + code + "\n"), "Dashboard を読み込み時に使うが")

    def test_the_table_is_the_registry(self):
        # 新しい公開名を置いたら、表（js_names.json）を --write で書き直すまで落ちる
        self.assert_fails({JS + "virtual-rows.js": read(JS + "virtual-rows.js") + "\nwindow.ZzNewName = 1;\n"}, "表が")


if __name__ == "__main__":
    unittest.main()

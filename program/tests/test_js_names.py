# -*- coding: utf-8 -*-
"""画面の JS の名と読み込み順の門（program/tools/js-names.mjs。版 3.145.0。採点「画面の JS の作り」program/tools/ui-proposals/2026-12-js.json の案 G）を
確かめる（node が無い所では飛ばす）:
- 今の画面の JS は門を通り、表（公開名の登録 tests/fixtures/js_names.json）が今の形と同じ
- スコープを解く部品（js-scope.mjs）が、人が書いた事例の表 js_scope_cases.json と同じ答えを出す
- 門の決まり 1〜8 に反する形を、画面の JS・頁・評価関数の字を差し替えて入れると、門が落ち、その決まりの言葉を言う
  （版 3.144.0 まであった app.js の moveTo の無い名 opts も、ここで戻して落ちることを見る）"""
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


def gate(override=None, mode="--check"):
    """門を流す → (終了コード, 出力)。override は {repo からの道: 字}"""
    env = dict(os.environ)
    with tempfile.TemporaryDirectory() as d:
        if override:
            f = Path(d) / "override.json"
            f.write_text(json.dumps(override, ensure_ascii=False), encoding="utf-8")
            env["TPA_JS_NAMES_OVERRIDE"] = str(f)
        r = subprocess.run(["node", str(TOOL), mode], capture_output=True, text=True, encoding="utf-8", timeout=300, env=env, check=False)
    return r.returncode, r.stdout + r.stderr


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

    def test_the_table_is_the_registry(self):
        # 新しい公開名を置いたら、表（js_names.json）を --write で書き直すまで落ちる
        self.assert_fails({JS + "virtual-rows.js": read(JS + "virtual-rows.js") + "\nwindow.ZzNewName = 1;\n"}, "表が")


if __name__ == "__main__":
    unittest.main()

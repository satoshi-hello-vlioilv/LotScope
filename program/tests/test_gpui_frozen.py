"""GPUI へ移し始めたタブの Web の画面を凍らせる門（版 3.156.0。GPUI 移し 段 G1）。

program/docs/GPUI_PLAN.md の「並べている間の決まり」: 段 Gn で移し始めたタブの JS・CSS は、その段から Web では画面の改良を回さない。
不具合の直しだけは Web と GPUI の両方に入れ、その形を突き合わせの評価関数（program/tools/gpui-vm-check.mjs）の事例に足す。
この門は、凍らせたファイルの指紋（改行を LF にそろえた SHA-256）が表 tests/fixtures/gpui_frozen.json と同じかを見る。
直しを入れたら（GPUI にも入れ、突き合わせの評価関数が通ってから）指紋を書き直す:

    cd program && python -m tests.test_gpui_frozen --write

表の段（"G1" など）は凍らせた段。消すのは G8（Web の画面を消す版）。
"""
import hashlib
import json
import sys
import unittest
from pathlib import Path

PROGRAM = Path(__file__).resolve().parents[1]
TABLE = PROGRAM / "tests" / "fixtures" / "gpui_frozen.json"

# 段ごとに凍らせるファイル（program/ からの道）。段 G1: ダッシュボードのタブ（見る形・組む所・明細・スライサー・色と形の決まり）
FROZEN = {
    "G1": [
        "app/static/css/dashboard.css",
        "app/static/js/dashboard.js",
        "app/static/js/dashboard-drill.js",
        "app/static/js/dashboard-editor.js",
        "app/static/js/dashboard-filter.js",
        "app/static/js/dashboard-ops.js",
        "app/static/js/dashboard-panels.js",
        "app/static/js/dashboard-slicer.js",
        "app/static/js/dashboard-style.js",
    ],
}


def digest(path: Path) -> str:
    """改行を LF にそろえた SHA-256（Windows の取り出しで CRLF になっても同じ指紋）"""
    return hashlib.sha256(path.read_bytes().replace(b"\r\n", b"\n")).hexdigest()


def current(program: Path = PROGRAM) -> dict:
    return {stage: {f: digest(program / f) for f in files} for stage, files in FROZEN.items()}


def check(program: Path = PROGRAM, table: Path = TABLE) -> list:
    """→ 合わない所の言葉（空なら良い）"""
    want = json.loads(table.read_text(encoding="utf-8"))["stages"]
    got = current(program)
    bad = []
    for stage in sorted(set(want) | set(got)):
        w, g = want.get(stage, {}), got.get(stage, {})
        for f in sorted(set(w) | set(g)):
            if f not in g:
                bad.append(f"{stage}: {f} は表にあるが凍らせる物にない（FROZEN を直す）")
            elif f not in w:
                bad.append(f"{stage}: {f} は凍らせる物だが表に指紋が無い（--write）")
            elif w[f] != g[f]:
                bad.append(f"{stage}: {f} が変わりました（凍らせた画面。不具合の直しなら GPUI にも入れて突き合わせの事例を足し、--write）")
    return bad


def write(program: Path = PROGRAM, table: Path = TABLE) -> None:
    doc = {"//": "tests/test_gpui_frozen.py --write が書く（GPUI へ移し始めたタブの Web の画面の指紋）。手で直さない", "stages": current(program)}
    table.write_text(json.dumps(doc, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")


class GpuiFrozen(unittest.TestCase):
    def test_frozen_screens_are_unchanged(self):
        self.assertEqual(check(), [])

    def test_changes_are_caught(self):
        """変異: 凍らせたファイルの 1 字を変える・表から 1 つ消すと落ちる。CRLF にしただけでは落ちない"""
        import shutil
        import tempfile

        with tempfile.TemporaryDirectory() as d:
            prog = Path(d)
            for f in FROZEN["G1"]:
                (prog / f).parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(PROGRAM / f, prog / f)
            table = prog / "frozen.json"
            write(prog, table)
            self.assertEqual(check(prog, table), [])
            target = prog / FROZEN["G1"][1]
            keep = target.read_bytes()
            target.write_bytes(keep.replace(b"\n", b"\r\n"))
            self.assertEqual(check(prog, table), [])
            target.write_bytes(keep + b"// x\n")
            self.assertTrue(any("dashboard.js が変わりました" in b for b in check(prog, table)))
            target.write_bytes(keep)
            doc = json.loads(table.read_text(encoding="utf-8"))
            del doc["stages"]["G1"][FROZEN["G1"][0]]
            table.write_text(json.dumps(doc), encoding="utf-8")
            self.assertTrue(any("表に指紋が無い" in b for b in check(prog, table)))


if __name__ == "__main__":
    if "--write" in sys.argv:
        write()
        print(f"書きました: {TABLE.relative_to(PROGRAM)}")
    else:
        unittest.main()

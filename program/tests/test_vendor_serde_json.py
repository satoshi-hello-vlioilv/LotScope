"""中身が使う serde_json の写し（desktop/vendor/serde_json。版 3.155.0）の門。

写しは画面の GPUI が入れる preserve_order を中身に届かせないための別の名の箱（program/docs/GPUI_PLAN.md）。写しが取った時のまま
（手で直していない）・包みの名が替えてある・版が Cargo.lock の serde_json（GPUI の側）とそろう（本物だけが上がって直しが中身に
届かない、を止める）を見る。取り直しは program/tools/vendor-serde-json.py --take。
"""
import importlib.util
import shutil
import tempfile
import unittest
from pathlib import Path

PROGRAM = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("vendor_serde_json", PROGRAM / "tools" / "vendor-serde-json.py")
vs = importlib.util.module_from_spec(spec)
spec.loader.exec_module(vs)


class VendorSerdeJson(unittest.TestCase):
    def test_the_copy_is_as_taken_and_matches_the_lock(self):
        self.assertEqual(vs.check(), [])

    def test_changes_are_caught(self):
        """変異: 写しの 1 字・Cargo.lock の GPUI の側の版・包みの名を変えると落ちる"""
        with tempfile.TemporaryDirectory() as d:
            desk = Path(d) / "desktop"
            shutil.copytree(vs.DESKTOP / "vendor" / "serde_json", desk / "vendor" / "serde_json")
            for n in ("Cargo.toml", "Cargo.lock"):
                shutil.copy2(vs.DESKTOP / n, desk / n)
            self.assertEqual(vs.check(desk), [])
            v = vs.json.loads((desk / "vendor/serde_json/SOURCE.json").read_text(encoding="utf-8"))["version"]

            src = desk / "vendor/serde_json/src/map.rs"
            keep = src.read_bytes()
            src.write_bytes(keep + b"\n")
            self.assertTrue(any("src/map.rs" in b for b in vs.check(desk)))
            src.write_bytes(keep)

            lock = desk / "Cargo.lock"
            text = lock.read_text(encoding="utf-8")
            real = f'name = "serde_json"\nversion = "{v}"'
            self.assertIn(real, text)
            lock.write_text(text.replace(real, 'name = "serde_json"\nversion = "9.9.9"'), encoding="utf-8")
            self.assertTrue(any("GPUI の側" in b for b in vs.check(desk)))
            lock.write_text(text, encoding="utf-8")

            toml = desk / "vendor/serde_json/Cargo.toml"
            t = toml.read_text(encoding="utf-8")
            toml.write_text(t.replace(f'name = "{vs.NAME}"', 'name = "serde_json"'), encoding="utf-8")
            self.assertTrue(any("preserve_order" in b for b in vs.check(desk)))
            toml.write_text(t, encoding="utf-8")
            self.assertEqual(vs.check(desk), [])


if __name__ == "__main__":
    unittest.main()

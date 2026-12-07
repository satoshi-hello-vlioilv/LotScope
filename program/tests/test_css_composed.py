# -*- coding: utf-8 -*-
"""評価関数: 名を組んで作る class に、CSS の規則がある（版 3.147.0。採点「前の名前の削除と、ほかの整理・最適化のセット」
（program/docs/SCORING_RECORDS.md の行）の作った後の割れ 2）。

画面の JS は、関数の引数で受けた class に字を足して別の class を組む（例: 管理図の線の字 `class="pv-ax ${cls}-t"` を
hline(…, "pv-lim", …) と呼ぶと pv-lim-t）。組んだ名は字のままでは JS に出ないので、「使い手の無い CSS」を探して消すと、
規則だけが黙って消える（色と太字が消えても画面は落ちない）。そこで、組む関数と呼ぶ所の字から組んだ名を集め、どれも CSS に規則があることを見る。
見るのは `const 名 = (引数…) => …${引数}-字…` の 1 行の形と、その関数を字の引数で呼ぶ所。標準の部品だけ（app を import しない）
"""
from __future__ import annotations

import re
import unittest
from pathlib import Path

STATIC = Path(__file__).resolve().parents[1] / "app" / "static"
DEF_RE = re.compile(r"const (\w+) = \(([^)]*)\) =>(.*)$")


def split_args(text):
    """呼ぶ所の ( の後の字 → 引数の字の並び（括弧と引用の中の , では切らない。閉じる ) で止める）"""
    out, depth, cur, quote = [], 0, "", None
    for ch in text:
        if quote:
            cur += ch
            if ch == quote:
                quote = None
            continue
        if ch in "\"'`":
            quote = ch
        elif ch in "([{":
            depth += 1
        elif ch in ")]}":
            if depth == 0:
                out.append(cur.strip())
                return out
            depth -= 1
        elif ch == "," and depth == 0:
            out.append(cur.strip())
            cur = ""
            continue
        cur += ch
    return out


def composed(js):
    """JS の字 → {組んだ class の名: 組んだ所（関数の名）}"""
    names = {}
    for line in js.splitlines():
        m = DEF_RE.search(line)
        if not m:
            continue
        fn, params = m[1], [p.strip() for p in m[2].split(",")]
        for i, p in enumerate(params):
            for suffix in re.findall(r"\$\{" + re.escape(p) + r"\}(-[\w-]+)", m[3]):
                for call in re.finditer(r"\b" + re.escape(fn) + r"\(", js):
                    args = split_args(js[call.end():])
                    if i < len(args) and (lit := re.fullmatch(r"\"([\w-]+)\"", args[i])):
                        names[lit[1] + suffix] = fn
    return names


def css_classes():
    """CSS の全部のファイルの選び（.名）にある class の名"""
    return {c for f in STATIC.glob("css/*.css") for c in re.findall(r"\.(-?[A-Za-z_][\w-]*)", f.read_text(encoding="utf-8"))}


class CssComposed(unittest.TestCase):
    def setUp(self):
        self.names = {}
        for f in sorted(STATIC.glob("js/*.js")):
            for name, fn in composed(f.read_text(encoding="utf-8")).items():
                self.names[name] = f"{f.name} の {fn}"

    def test_the_composed_names_are_found(self):
        """集め方が働いている（管理図・X̄-R・45 度線の線の字の 2 つ）"""
        self.assertTrue({"pv-lim-t", "pv-cl-t"} <= set(self.names), self.names)

    def test_every_composed_name_has_a_css_rule(self):
        have = css_classes()
        missing = {n: at for n, at in self.names.items() if n not in have}
        self.assertEqual(missing, {}, "組んで作る class に CSS の規則が無い（使い手の無い CSS と見て消していないか）")

    def test_a_removed_rule_is_found(self):
        """変異: CSS から .pv-cl-t の規則を消すと、無い名に出る"""
        css = (STATIC / "css" / "lotlist-pivot.css").read_text(encoding="utf-8")
        cut = re.sub(r"\.pv-cl-t\{[^}]*\}", "", css)
        self.assertNotEqual(cut, css)
        have = {c for c in re.findall(r"\.(-?[A-Za-z_][\w-]*)", cut)}
        have |= {c for f in STATIC.glob("css/*.css") if f.name != "lotlist-pivot.css"
                 for c in re.findall(r"\.(-?[A-Za-z_][\w-]*)", f.read_text(encoding="utf-8"))}
        self.assertIn("pv-cl-t", set(self.names) - have)


if __name__ == "__main__":
    unittest.main()

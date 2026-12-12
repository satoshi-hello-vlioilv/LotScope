"""試験と道具の目録（program/tests/fixtures/test_catalog.json）の門と索引（版 3.131.0。採点「整理の 3 回目と確かめの合理化」の案 E・first_fixes 7）。
app を import しない（標準の部品だけ）。

    python program/tools/catalog.py                 索引（program/tools/INDEX.md と同じ字）を出す
    python program/tools/catalog.py --check         門: 食い違いを出す（無ければ「目録は今の形です」。あれば終了コード 1）
    python program/tools/catalog.py --write-index   索引 program/tools/INDEX.md を作り直す
    python program/tools/catalog.py --ci-evals      CI の ui-eval の仕事で流す評価関数（runs に "ci:ui-eval" のある本）を , でつないで出す

目録は、試験・評価関数・道具・作り物・場面の台本（ITEM_GLOBS に当たる追跡しているファイル）ごとに
    kind（守る・重なる・高い・作り物・道具）と runs（流れる所）を持つ。説明は持たない（説明はファイルの頭のコメントが 1 か所。索引はそこから作る）。
消した試験・道具は removed に why と covered_by（守っていた事を今守る試験）と、試験なら mutation（その割れを入れるとどの本が落ちたか）を持つ。

門（check）が見ること:
1. 追跡しているファイルのうち ITEM_GLOBS に当たる物が全部 items にあり、items に無いファイルが無い
2. どの item にも、今ある「流れる所」が 1 つはある（名だけの写しにしない。下の run_ok がファイルの中を見る）
3. removed: ファイルを追跡していない・covered_by の名が今ある（道#関数 なら関数の名がファイルにある）・試験なら mutation に落ちた本の記録がある
3b. guards（版 3.133.0）: ファイルの中の試験（道#関数。lib の単体の試験など、items の単位にならない物）で、前の割れに戻すと必ず落ちることを
    変異で確かめた物。関数の名がファイルにあり、why と mutation（どの割れでどの本が落ちたか）がある
4. 索引 program/tools/INDEX.md が、目録と頭のコメントと ui-harness.mjs の STATES から作った字と同じ（2 つ目の写しにしない）。
   CLAUDE.md は索引の置き場を名指し、索引の写しを持たない（版 3.147.0。前は CLAUDE.md の中の節で、CLAUDE.md の 4 割を占めた）
"""
import fnmatch
import json
import re
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
PROGRAM = REPO / "program"
CATALOG = PROGRAM / "tests" / "fixtures" / "test_catalog.json"
INDEX = PROGRAM / "tools" / "INDEX.md"
INDEX_REL = "program/tools/INDEX.md"
BEGIN = "<!-- catalog-index（python program/tools/catalog.py --write-index が目録・道具の頭のコメント・STATES から作る。手で直さない） -->"
END = "<!-- /catalog-index -->"
ITEM_GLOBS = ("program/tests/*.py", "program/tools/*.py", "program/tools/*.mjs", "program/tools/*.sh", "desktop/tests/*.rs",
              "desktop/tests/common/*.rs", "desktop/bundle/*.py", "desktop/examples/*.rs",
              "desktop/ui/examples/*.rs")   # 画面の GPUI の箱の道具（撮影。版 3.155.0）
KINDS = ("守る", "重なる", "高い", "作り物", "道具")
CHECK_ALL = PROGRAM / "tools" / "check-all.sh"


def tracked():
    r = subprocess.run(["git", "ls-files", "-z"], cwd=REPO, capture_output=True, check=True)
    return sorted(p for p in r.stdout.decode("utf-8").split("\0") if p)


def items_on_disk(files=None):
    files = tracked() if files is None else files
    return [p for p in files if any(fnmatch.fnmatchcase(p, g) and p.count("/") == g.count("/") for g in ITEM_GLOBS)]


def load(path=CATALOG):
    return json.loads(Path(path).read_text(encoding="utf-8"))


# 試験の変異で、ファイルの中身を差し替えて門を流す（{道: 字}。tests/test_catalog.py が使う）
OVERRIDE = {}


def read(rel):
    if rel in OVERRIDE:
        return OVERRIDE[rel]
    try:
        return (REPO / rel).read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError):
        return ""


def run_ok(path, run, cat):
    """流れる所が今あるか → 理由（無ければ空）。ファイルの中を見る（名の写しだけにしない）"""
    name = Path(path).name
    stem = Path(path).stem
    kind, _, arg = run.partition(":")
    if kind == "check-all":
        return "" if re.search(rf"^\s*step {re.escape(arg)} ", read("program/tools/check-all.sh"), re.M) else f"check-all.sh に段 {arg} が無い"
    if kind == "ci" and arg == "ui-eval":
        arg = "ci.yml:ui-eval"
    if kind == "ci":
        wf, _, step = arg.partition(":")
        text = read(f".github/workflows/{wf}")
        if not text:
            return f"CI のファイル {wf} が無い"
        if step == "ui-eval":
            # 仕事の段が目録から本を選んで流す行そのもの（説明のコメントの名指しでは通さない）
            ok = '--only "$(python program/tools/catalog.py --ci-evals)"' in text and "ci:ui-eval" in cat["items"].get(path, {}).get("runs", [])
            return "" if ok else f"{wf} の ui-eval の仕事が目録から本を選んでいない"
        return "" if step in text else f"{wf} に「{step}」が無い"
    if kind == "py-tests":
        # __init__.py は unittest discover（-t .）が tests を包みとして読む印
        return "" if re.fullmatch(r"program/tests/(test_\w+|__init__)\.py", path) else "program/tests/test_*.py でない"
    if kind == "bundle-tests":
        return "" if re.fullmatch(r"desktop/bundle/test_\w+\.py", path) else "desktop/bundle/test_*.py でない"
    if kind == "cargo-test":
        if re.fullmatch(r"desktop/tests/\w+\.rs", path):
            return ""
        if path.startswith("desktop/examples/"):
            return "" if re.search(rf'name = "{re.escape(stem)}"[^\[]*test = true', read("desktop/Cargo.toml"), re.S) else "Cargo.toml で test = true でない"
        return "desktop/tests の本でない"
    if kind == "ui-all":
        text = read(path)
        ok = path.startswith("program/tools/") and name.endswith(".mjs") and name not in ("ui-harness.mjs", "ui-all.mjs", "ui-diff.mjs") \
            and re.search(r"""from\s+["']\./ui-harness\.mjs["']|import\(["']\./ui-harness\.mjs["']\)""", text)
        return "" if ok else "ui-all.mjs が流す本（ui-harness.mjs を import する）でない"
    if kind == "used-by":
        user = read(arg)
        if not user:
            return f"使い手 {arg} が無い"
        return "" if (name in user or re.search(rf"(?<![\w-]){re.escape(stem)}(?![\w-])", user)) else f"{arg} が {name} を名指さない"
    if kind == "manual":
        # 既定の文書は CLAUDE.md と、そこから名指す索引（INDEX.md）
        doc = read(arg) if arg else read("CLAUDE.md") + read(INDEX_REL)
        found = name in doc or re.search(rf"(?<![\w-]){re.escape(stem)}(?![\w-])", doc)
        return "" if found else f"{arg or 'CLAUDE.md'} が {name} の流し方を書いていない"
    return f"知らない流れる所 {run}"


def check(cat=None, files=None, claude_text=None, index_text=None):
    cat = cat or load()
    bad = []
    files = tracked() if files is None else files
    disk = set(items_on_disk(files))
    have = set(cat["items"])
    bad += [f"目録に無いファイル: {p}" for p in sorted(disk - have)]
    bad += [f"目録にあるが無いファイル: {p}（消したなら removed へ）" for p in sorted(have - disk)]
    for p, it in sorted(cat["items"].items()):
        if p not in disk:
            continue
        if it.get("kind") not in KINDS:
            bad.append(f"{p}: kind が {it.get('kind')!r}（{'・'.join(KINDS)}）")
        runs = it.get("runs") or []
        if not runs:
            bad.append(f"{p}: 流れる所が無い")
            continue
        whys = [run_ok(p, r, cat) for r in runs]
        if all(whys):
            bad.append(f"{p}: 今ある流れる所が 1 つも無い（{'・'.join(whys)}）")
        # check-all の段と CI の段は、書いた物が 1 つずつ全部今あること（版 3.131.0 の作った後の採点の割れ 2: 前は 1 つ残っていれば通り、
        # ci.yml の ui-eval の仕事を消しても〈利用者の決め 2026-12-02 の 3〉門が通った）
        for r, why in zip(runs, whys):
            if why and r.startswith(("ci:", "check-all:")):
                bad.append(f"{p}: 流れる所 {r} が無い（{why}）")
    tracked_set = set(files)
    for p, r in sorted(cat.get("removed", {}).items()):
        if p in tracked_set:
            bad.append(f"removed の {p} をまだ追跡している")
        if not r.get("why"):
            bad.append(f"removed の {p}: why が無い")
        for c in r.get("covered_by", []):
            f, _, fn = c.partition("#")
            if not (REPO / f).exists():
                bad.append(f"removed の {p}: covered_by の {f} が無い")
            elif fn and not re.search(rf"\bfn {re.escape(fn)}\b|def {re.escape(fn)}\b", read(f)):
                bad.append(f"removed の {p}: covered_by の {f} に {fn} が無い")
        if r.get("test"):
            m = r.get("mutation", "")
            if not r.get("covered_by") or not re.search(r"FAILED|落ちる|落ちた", m):
                bad.append(f"removed の {p}: 試験を消したのに covered_by と変異の記録（どの割れでどの本が落ちたか）が無い")
    for c, r in sorted(cat.get("guards", {}).items()):
        f, _, fn = c.partition("#")
        if not fn or not (REPO / f).exists() or not re.search(rf"\bfn {re.escape(fn)}\b|def {re.escape(fn)}\b", read(f)):
            bad.append(f"guards の {c}: 試験の関数がファイルに無い")
        if not r.get("why") or not re.search(r"FAILED|落ちる|落ちた", r.get("mutation", "")):
            bad.append(f"guards の {c}: why と変異の記録（どの割れでどの本が落ちたか）が無い")
    claude = read("CLAUDE.md") if claude_text is None else claude_text
    if INDEX_REL not in claude:
        bad.append(f"CLAUDE.md が索引の置き場 {INDEX_REL} を名指さない")
    # 毎回読み込む CLAUDE.md の入口に、〔CI〕〔check-all〕の印の本の名を残す（版 3.147.0 の作った後の採点の割れ 3。INDEX.md を開かずに分かるように）
    for p in sorted(marked(cat)):
        stem = Path(p).stem
        if not re.search(rf"(?<![\w-]){re.escape(stem)}(?![\w-])", claude):
            bad.append(f"CLAUDE.md の索引の入口に〔CI〕〔check-all〕の印の本 {stem} の名が無い")
    if BEGIN in claude or END in claude:
        bad.append("CLAUDE.md に索引の写し（catalog-index の節）がある（索引は INDEX.md の 1 か所）")
    if (read(INDEX_REL) if index_text is None else index_text) != index_doc(cat):
        bad.append(f"索引 {INDEX_REL} が目録・頭のコメント・STATES から作った字と違う（python program/tools/catalog.py --write-index）")
    return bad


VER = re.compile(r"版 (\d+\.\d+\.\d+)")


def head(rel):
    """頭のコメントの 1 行目（説明）と版。説明は「評価関数（開発用…）:」の頭を除き、最初の「。」まで（80 字まで）"""
    lines = read(rel).splitlines()
    first = ""
    for ln in lines[:8]:
        t = ln.strip()
        if t.startswith(("//!", "///", "//", "#")) and not t.startswith(("#!", "# -*-")):
            first = re.sub(r"^(//[!/]?|#)\s*", "", t)
            break
        if t.startswith('"""'):
            first = t.strip('"').strip()
            break
    v = VER.search(first) or VER.search("\n".join(lines[:4]))
    # 括弧の中（版・利用者の要望・決め方）を外し、頭の「評価関数:」を外して、最初の「。」まで（90 字まで）。外すと短すぎるときは「:」の後ろから
    flat, depth = "", 0
    for ch in first:
        depth += ch == "（"
        if depth == 0:
            flat += ch
        depth -= ch == "）" and depth > 0
    desc = re.sub(r"^(評価関数|独立の答え|撮る道具|撮るだけの道具)?\s*[:：]?\s*", "", flat.strip()).strip()
    if len(desc) < 2:
        m = re.search(r"[:：]\s*(.+)$", first)
        desc = m.group(1) if m else first
    cut = desc.find("。")
    desc = desc[: cut + 1] if 0 <= cut < 90 else (desc[:89] + "…" if len(desc) > 90 else desc)
    return desc, (v.group(1) if v else "")


def states():
    """ui-harness.mjs の STATES の名（node で import して読む。版 3.131.0 の作った後の採点の割れ 4: 前は字から拾い、.map で作る 8 状態を落として
    182 と数えた。Playwright の無い PC でも読める〈ui-harness.mjs の chromium は無ければ null〉）"""
    js = ("const m = await import(process.argv[1]); console.log(JSON.stringify(m.STATES.map((s) => s[0])));")
    url = (PROGRAM / "tools" / "ui-harness.mjs").as_uri()
    r = subprocess.run(["node", "--input-type=module", "-e", js, url], capture_output=True, text=True, timeout=120)
    if r.returncode:
        raise RuntimeError("STATES を読めません: " + r.stderr[-500:])
    return json.loads(r.stdout.strip().splitlines()[-1])


MARKS = (("CI", "ci:ui-eval"), ("check-all", "check-all:ui-"))


def marks(p, cat):
    """評価関数 p の印（〔CI〕〔check-all〕）。印は、その流れる所が今あると確かめられた物だけ（版 3.131.0 の作った後の採点の割れ 2）"""
    return [m for m, r in MARKS if any(x.startswith(r) and not run_ok(p, x, cat) for x in cat["items"][p].get("runs", []))]


def marked(cat):
    """印のある評価関数"""
    return [p for p in cat["items"] if re.fullmatch(r"program/tools/ui-eval-[\w-]+\.mjs", p) and marks(p, cat)]


def index(cat=None):
    cat = cat or load()
    items = cat["items"]
    mark = lambda p: "".join(f"〔{m}〕" for m in marks(p, cat))  # noqa: E731
    evals = sorted(p for p in items if re.fullmatch(r"program/tools/ui-eval-[\w-]+\.mjs", p))
    parts = sorted(p for p in items if p.startswith("program/tools/") and p.endswith("-check.mjs") and p != "program/tools/ui-check.mjs" or p in (
        "program/tools/formula-parity.mjs", "program/tools/formula-regex-js.mjs"))
    out = [BEGIN, "",
           f"評価関数（本物の画面で流す ui-eval-* {len(evals)} 本。ui-all.mjs が全部を流す。〔CI〕は CI の ui-eval の仕事・〔check-all〕は check-all.sh --ui でも流れる。"
           "説明は各ファイルの頭のコメントの 1 行目、確かめの全部はファイルの頭のコメント）:", ""]
    for p in evals:
        d, v = head(p)
        out.append(f"- `{Path(p).name}`{f'（版 {v}）' if v else ''}{mark(p)}: {d}")
    out += ["", "画面の部品の評価関数（node で流す。tests/test_screen_parts.py からも流れる）:", ""]
    for p in parts:
        d, v = head(p)
        out.append(f"- `{Path(p).name}`{f'（版 {v}）' if v else ''}: {d}")
    st = states()
    out += ["", f"撮る状態（ui-harness.mjs の STATES の {len(st)} 個。並びはたどる順・説明は STATES の各行のコメント）: " + "・".join(st), "", END]
    return "\n".join(out)


def index_doc(cat=None):
    """索引のファイル（INDEX.md）の全部の字"""
    return ("# 評価関数と撮る状態の索引\n\n"
            "試験と道具の目録（program/tests/fixtures/test_catalog.json）・道具の頭のコメント・ui-harness.mjs の STATES から作る。"
            "決まりと流し方は CLAUDE.md。\n\n" + index(cat) + "\n")


def write_index():
    INDEX.write_bytes(index_doc().encode("utf-8"))


def ci_evals(cat=None):
    cat = cat or load()
    return ",".join(sorted(Path(p).name for p, it in cat["items"].items() if "ci:ui-eval" in it.get("runs", [])
                           and p.startswith("program/tools/ui-eval-")))


def main(argv):
    if "--check" in argv:
        bad = check()
        print("\n".join(bad) if bad else "目録は今の形です")
        return 1 if bad else 0
    if "--write-index" in argv:
        write_index()
        return 0
    if "--ci-evals" in argv:
        print(ci_evals())
        return 0
    print(index())
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

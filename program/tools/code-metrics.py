"""作りの評価関数（版 3.143.0。採点「リファクタリングの計画」（program/docs/SCORING_RECORDS.md の行）の案 G・first_fixes 1）。
標準の部品だけ（app を import しない）。

    python program/tools/code-metrics.py            今の数と基準（tests/fixtures/code_metrics.json）の差を出す
    python program/tools/code-metrics.py --check    門: 基準より増えた・減った数があれば終了コード 1
    python program/tools/code-metrics.py --write    基準を今の数で書き直す（減らしたときに同じ commit で締める）

数えるのは、直すと決めた作りの重さ（ファイルごと・数え方ごと）。増えたら落とす（重さを戻さない）。減ったら、基準を同じ commit で
下げて締める（下がった数を次の版で黙って戻させない）。数え方は下の定数と関数が 1 か所（文書に写さない）:

- me_direct     … Rust の本体（desktop/src と下のフォルダの #[cfg(test)] より前。mod tests; で分けた tests.rs は外す）で、me を手で決める呼び出し
                  `self.me_read(`・`self.me_strict(`・`self.gate.me(` の数（受け口は Lot::me_for を通す。版 3.143.0 の作った後の採点の割れ 4 で
                  `let me = match` の字だけを数える形から広げた）
- guard_direct  … 同じく門番を手で当てる `access::guard(` の数（受け口は Rule::guarded で me_for に任せる）
- gate_forget   … 同じく `self.gate.forget()` の数（書く前の権限の読み直しを受け口ごとに書く重さ）
- route_match   … 同じく (method, path) の組で振り分ける match の数
- python_stale  … 同じく、今は誤りの記述の数（「Python が答える」「Python に尋ねる」「Python へ回す」「Python に回す」「Python に任せる」
                  「Python に任せ、」「Python が描く」「Python が描ける」の言い切りの形。「答えない」「尋ねない」「回した」「任せた」のような打ち消し・
                  過去の形と、「Python に回すと、…」の仮の形は歴史の記述なので数えない。句は版 3.143.0 の作った後の採点の割れ 5 で広げた）
- python_comment … 同じく、注の行（空白を除いた頭が // の行。/// と //! も）のうち `Python` の字（大小を分ける）を含む行の数。
                  窓だけになった後も残る「前は Python が…」の歴史の語りの重さ（版 3.147.0。採点「リファクタリング計画の見直し」（program/docs/SCORING_RECORDS.md の行）の first_fixes 5）。
                  コードの行（外向きの形の名: presence の python 欄・PythonNow など）は数えない。外の書式の名（pyfmt の「Python の repr と同じ字」
                  のように、前の版〈3.117.x〉が読み書きする字の形を言う所）は残してよいので 0 にはしない
- long_fn_rs    … Rust の本体の 150 行以上の関数（中括弧の対応で数える。字と注は外す）
- long_fn_js    … 画面の JS（program/app/static/js。vendor は外す）の 150 行以上の関数。構文で数える（js-fn-metrics.mjs。node が要る）:
                  無名の呼び返し・メソッド・入れ子も 1 本ずつ数え、ファイルを包む関数（すぐ呼ぶ・.call で呼ぶ・window に置く）は外す。
                  版 3.146.0 で行の頭の字と中括弧の数えから替えた（前の数えはテンプレートの字の中の中括弧で数え違え、
                  dashboard-editor.js の 173 行の呼び返しを見なかった。7 → 8 本）。理由つきの例外は JS_LONG_EXCEPT（数えから外し、
                  150 行に届かなくなった・名が替わった例外は long_fn_js_stale で、上限の行を超えて伸びた例外は long_fn_js_grown で落とす）
- long_line_js  … 画面の JS の 200 字を超える行（読む字の幅。版 3.146.0）
- js_globals    … 画面の JS が共有の大域に置く頭の名（名と読み込み順の門の表 tests/fixtures/js_names.json の pages の globals の和。版 3.146.0）。
                  今は 0（頭の宣言で大域に漏れる名が無い）。1 でも出れば増えたで落ちる。0 の数え方も totals に出す（ALWAYS。0 で消えて見えなくならない）
- css_bound     … 画面の CSS で、意味が 1 つに決まった札を使う所の数（列の見出しの系統 --h-*・仮の発生設備 --origin・発見設備 --found-* の var()、
                  利用者が選ぶカードの配色 .cfv-* の規則の中の var()、塗った面の上の文字の札 --on-*・*-ink を fill・stroke に使う所）。
                  値が同じだけで意味の違う札を借りると、その札の色を替えたときに関係の無い所まで替わる（版 3.143.0 の作った後の採点の割れ 1〜3）。
                  増やすときは意味が合うことを確かめてから --write
- css_color     … 画面の CSS で、札（--名前: の行）の外に書いた色（#rgb・#rrggbb・rgb()・rgba()・hsl()・hsla()・色の名）。url(…) の中は外す
- js_color      … 画面の JS の字に書いた色（"#rrggbb" の形）。利用者が選ぶ配色のデータもここに入る（増えないことだけを見る）
- window_global … 画面の JS が window に置く名（`window.X =`）
- test_dup      … 窓の試験（desktop/tests の .rs と common。焼いた表は外す）で、空白を詰めた 8 行が別の所と同じ窓の数
"""
import hashlib
import json
import re
import shutil
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
BASELINE = REPO / "program" / "tests" / "fixtures" / "code_metrics.json"
LONG = 150
DUP_WINDOW = 8

ME_DIRECT = re.compile(r"self\.(?:me_read|me_strict|gate\.me)\(")
GUARD_DIRECT = re.compile(r"access::guard\(")
GATE_FORGET = re.compile(r"self\.gate\.forget\(\)")
ROUTE_MATCH = re.compile(r"match \(\s*(?:\w+\.)*(?:method|path)\s*,\s*(?:\w+\.)*(?:method|path)\s*\)")
PYTHON_STALE = re.compile(r"Python (?:が答える|に尋ねる|へ回す|に回す(?!と)|に任せる|に任せ、|が描く|が描ける)")
PYTHON_COMMENT = re.compile(r"^[ \t]*//.*Python", re.M)
CSS_BOUND_TOKEN = re.compile(r"var\(--(?:h-[\w-]+|origin|found-[\w-]+)\)")
CSS_TEXT_ON_SHAPE = re.compile(r"(?:^|[;{])\s*(?:fill|stroke)\s*:[^;{}]*var\(--(?:on-[\w-]+|[\w-]*ink)\)")
CSS_NAMED = ("white", "black", "red", "green", "blue", "gray", "grey", "silver", "orange", "yellow", "purple", "navy", "teal", "maroon")
CSS_COLOR = re.compile(r"#[0-9a-fA-F]{3,8}\b|\b(?:rgba?|hsla?)\(|(?<![\w-])(?:" + "|".join(CSS_NAMED) + r")(?![\w-])")
JS_COLOR = re.compile(r"[\"'`]#[0-9a-fA-F]{3,8}[\"'`]")
WINDOW_GLOBAL = re.compile(r"\bwindow\.\w+\s*=(?!=)")
RS_FN = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?(?:const\s+)?(?:async\s+)?(?:unsafe\s+)?fn\s+\w+")
JS_FN_TOOL = REPO / "program" / "tools" / "js-fn-metrics.mjs"
JS_NAMES = REPO / "program" / "tests" / "fixtures" / "js_names.json"
LONG_LINE = 200
# 長い関数の理由つきの例外（「道#名」→ {why: 理由, max: 上限の行}）。数えから外す。150 行に届かなくなった・名が替わった例外は
# long_fn_js_stale で、上限の行を超えて伸びた例外は long_fn_js_grown で落とす（版 3.146.0 の作った後の採点の割れ 5: 前は伸びても何も言わなかった。
# 上限は縮めたら同じ commit で下げる。上げない）
JS_LONG_EXCEPT = {
    "program/app/static/js/lotlist-rules.js#makeEditor": {"max": 432, "why": (
        "条件の式の編集の窓の部品の作り手。中は 36 の関数の並びで、17 の状態（let）を共有する。部品に割ると状態を 1 つの物で渡す書き直しになり、"
        "「入力中は組み直さない（カーソルが飛ぶ）」と部分の描き直し（renderTry・paintMode・refreshCounts など）の時機を崩す危うさが大きい。"
        "条件の木を描く所だけは ctx を引数で受ける関数として LotListRules の口へ出す（採点「画面の JS の長い関数」（program/docs/SCORING_RECORDS.md の行）の first_fixes 4）")},
}

# 試験が中身を差し替えて数える（{repo からの道: 字}。tests/test_code_metrics.py の変異が使う）
OVERRIDE = {}


def read(path):
    rel = path.relative_to(REPO).as_posix()
    if rel in OVERRIDE:
        return OVERRIDE[rel]
    return path.read_text(encoding="utf-8")


def rel(path):
    return path.relative_to(REPO).as_posix()


def rs_body(text):
    """#[cfg(test)] より前（本体）"""
    lines = text.split("\n")
    for i, line in enumerate(lines):
        if line.startswith("#[cfg(test)]"):
            return "\n".join(lines[:i])
    return text


def strip_code(line):
    """中括弧を数えるために字と行の注を外す（概数。字の中の中括弧で数え違えないため）"""
    line = re.sub(r'"(?:\\.|[^"\\])*"|\'(?:\\.|[^\'\\])*\'|`(?:\\.|[^`\\])*`', '""', line)
    return re.sub(r"//.*", "", line)


def long_functions(text, head):
    """head に当たる行から、中括弧が閉じるまでの行数が LONG 以上の関数の数"""
    lines = text.split("\n")
    n = 0
    for i, line in enumerate(lines):
        if not head.match(line):
            continue
        depth, started = 0, False
        for j in range(i, len(lines)):
            s = strip_code(lines[j])
            depth += s.count("{") - s.count("}")
            started = started or "{" in s
            if started and depth <= 0:
                n += (j - i + 1) >= LONG
                break
            if not started and j - i > 3:   # 宣言だけの行（trait の fn・型の別名）
                break
    return n


def css_colors(text):
    text = re.sub(r"/\*.*?\*/", "", text, flags=re.S)
    text = re.sub(r"url\([^)]*\)", "url()", text)
    n = 0
    for line in text.split("\n"):
        for decl in line.split(";"):
            if re.match(r"\s*(?:[^{]*\{\s*)?--[\w-]+\s*:", decl):
                continue   # 札の定義（:root の --名前: 値）
            n += len(CSS_COLOR.findall(decl))
    return n


def css_bound(text):
    text = re.sub(r"/\*.*?\*/", "", text, flags=re.S)
    n = len(CSS_BOUND_TOKEN.findall(text)) + len(CSS_TEXT_ON_SHAPE.findall(text))
    return n + sum(body.count("var(") for body in re.findall(r"\.cfv-[^{}]*\{([^{}]*)\}", text))


def dup_windows(paths):
    seen = defaultdict(set)
    for p in paths:
        lines = [re.sub(r"\s+", " ", x).strip() for x in read(p).split("\n")]
        lines = [x for x in lines if len(x) > 3 and not x.startswith("//") and x not in ("}", "});", "};", ")", "],", "});")]
        for k in range(len(lines) - DUP_WINDOW):
            h = hashlib.md5("\n".join(lines[k:k + DUP_WINDOW]).encode()).hexdigest()
            seen[h].add((rel(p), k))
    out = defaultdict(int)
    for places in seen.values():
        if len(places) > 1:
            for f, _ in places:
                out[f] += 1
    return dict(out)


def js_long_functions(paths, long=LONG):
    """構文で数えた長い関数 {道: [{name, line, lines}]}（OVERRIDE の字も渡す）"""
    return js_long_texts({rel(p): read(p) for p in paths}, long)


def js_long_texts(texts, long=LONG):
    """{名: 字} の長い関数 {名: [{name, line, lines}]}（js-fn-metrics.mjs。同じ字は覚えて 1 回だけ呼ぶ）"""
    key = hashlib.sha256(json.dumps([long, texts], sort_keys=True).encode("utf-8")).hexdigest()
    if key not in _JS_LONG_MEMO:
        node = shutil.which("node")
        if not node:
            raise RuntimeError("long_fn_js は node で数えます（js-fn-metrics.mjs）。node を入れてください")
        r = subprocess.run([node, str(JS_FN_TOOL), "--stdin"], input=json.dumps({"long": long, "files": texts}), capture_output=True,
                           text=True, encoding="utf-8", timeout=300, check=False)
        if r.returncode:
            raise RuntimeError(f"js-fn-metrics.mjs が終了コード {r.returncode}: {r.stderr[-2000:]}")
        out = json.loads(r.stdout)
        bad = {p: x["error"] for p, x in out.items() if isinstance(x, dict)}
        if bad:
            raise RuntimeError(f"構文が読めません: {bad}")
        _JS_LONG_MEMO.clear()
        _JS_LONG_MEMO[key] = out
    return _JS_LONG_MEMO[key]


_JS_LONG_MEMO = {}


def files():
    # 下のフォルダも見る（本体を lot/ などへ分けても数から外れない）。mod tests; で分けた試験（tests.rs）は本体でない
    src = sorted(p for p in (REPO / "desktop" / "src").rglob("*.rs") if p.name != "tests.rs")
    js = sorted(p for p in (REPO / "program" / "app" / "static" / "js").glob("*.js"))
    css = sorted((REPO / "program" / "app" / "static" / "css").glob("*.css"))
    tests = sorted((REPO / "desktop" / "tests").glob("*.rs")) + sorted((REPO / "desktop" / "tests" / "common").glob("*.rs"))
    return src, js, css, tests


# 0 でも totals に出す数え方（今 0 で、増えれば落ちる事を見せる。版 3.146.0 の作った後の採点の小さな割れ）
ALWAYS = ("js_globals", "long_fn_js", "long_fn_js_grown", "long_fn_js_stale")


def measure():
    src, js, css, tests = files()
    m = defaultdict(dict)
    for kind in ALWAYS:
        m[kind] = {}

    def put(kind, p, n):
        if n:
            m[kind][rel(p)] = n

    for p in src:
        body = rs_body(read(p))
        put("me_direct", p, len(ME_DIRECT.findall(body)))
        put("guard_direct", p, len(GUARD_DIRECT.findall(body)))
        put("gate_forget", p, len(GATE_FORGET.findall(body)))
        put("route_match", p, len(ROUTE_MATCH.findall(body)))
        put("python_stale", p, len(PYTHON_STALE.findall(body)))
        put("python_comment", p, len(PYTHON_COMMENT.findall(body)))
        put("long_fn_rs", p, long_functions(body, RS_FN))
    for p in js:
        t = read(p)
        put("long_line_js", p, sum(len(x) > LONG_LINE for x in t.split("\n")))
        put("js_color", p, len(JS_COLOR.findall(t)))
        put("window_global", p, len(WINDOW_GLOBAL.findall(t)))
    for path, fns in js_long_functions(js).items():
        p = REPO / path
        put("long_fn_js", p, sum(f"{path}#{f['name']}" not in JS_LONG_EXCEPT for f in fns))
    for key, ex in JS_LONG_EXCEPT.items():
        path, name = key.split("#", 1)
        mine = [f for f in js_long_functions(js).get(path, []) if f["name"] == name]
        if not mine:
            m["long_fn_js_stale"][path] = m["long_fn_js_stale"].get(path, 0) + 1
        grown = sum(f["lines"] > ex["max"] for f in mine)
        if grown:
            m["long_fn_js_grown"][path] = m["long_fn_js_grown"].get(path, 0) + grown
    names = json.loads(read(JS_NAMES))["table"]["pages"]
    put("js_globals", JS_NAMES, sum(len(x["globals"]) for x in names.values()))
    for p in css:
        put("css_color", p, css_colors(read(p)))
        put("css_bound", p, css_bound(read(p)))
    m["test_dup"] = dup_windows(tests)
    return {k: dict(sorted(v.items())) for k, v in sorted(m.items())}


def load(path=BASELINE):
    return json.loads(Path(path).read_text(encoding="utf-8"))["counts"]


def compare(now, base):
    """基準との食い違い（増えた・減った・基準に無い）の言葉の並び。空なら今の形"""
    out = []
    for kind in sorted(set(now) | set(base)):
        a, b = now.get(kind, {}), base.get(kind, {})
        for f in sorted(set(a) | set(b)):
            x, y = a.get(f, 0), b.get(f, 0)
            if x > y:
                out.append(f"増えた: {kind} {f} {y} → {x}（{HINT.get(kind, '重さを戻さない。共通の部品へ寄せる')}）")
            elif x < y:
                out.append(f"減った: {kind} {f} {y} → {x}（code-metrics.py --write で基準を下げて同じ commit に入れる）")
    return out


HINT = {"python_comment": "歴史の語り（前は Python が…）は今の記述へ。前の版〈3.117.x〉と同じ形にする理由は「前の版と同じ」と書く",
        "long_fn_js_stale": "例外の表 JS_LONG_EXCEPT から外す。もう 150 行に届かないか、名が替わった",
        "long_fn_js_grown": "例外の関数が JS_LONG_EXCEPT の上限の行を超えた。伸ばさず部品へ出す（上限は上げない）"}


def totals(m):
    return {k: sum(v.values()) for k, v in m.items()}


def write(now, path=BASELINE):
    doc = {"about": "作りの評価関数 program/tools/code-metrics.py の基準（ファイルごと・数え方ごと）。増えたら落とし、減ったら同じ commit で"
                    " --write で下げる。門は tests/test_code_metrics.py",
           "totals": totals(now), "counts": now}
    Path(path).write_text(json.dumps(doc, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")


def main(argv):
    now = measure()
    if "--write" in argv:
        write(now)
        print("基準を書き直しました:", json.dumps(totals(now), ensure_ascii=False))
        return 0
    base = load()
    tb = {k: sum(v.values()) for k, v in base.items()}
    for k, v in totals(now).items():
        print(f"{k:14} {v:6}（基準 {tb.get(k, 0)}）")
    bad = compare(now, base)
    for x in bad:
        print(x)
    if "--check" in argv:
        print("作りの数は基準どおりです" if not bad else f"基準と {len(bad)} か所ちがいます")
        return 1 if bad else 0
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

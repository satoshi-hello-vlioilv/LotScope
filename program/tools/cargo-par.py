"""窓の試験の本を並べて流す（版 3.131.0。採点「整理の 3 回目と確かめの合理化」の案 E・T9）。app を import しない（標準の部品だけ）。

    python program/tools/cargo-par.py [--jobs N] [--no-baked | --only-baked] [--only 本,…]

`cargo test --locked --no-fail-fast`（表だけの形。TPA_NO_PYTHON=1）と同じ試験の実行ファイル（lib・bin・試験の本・test = true の example）を
`cargo test --no-run` で組み、本を N 本ずつ（既定はコアの数。4 コアなら 4）並べて流す。cargo test は本を 1 本ずつ順に流し、重い本
（dash_parity・route_reach・lotlist_parity など）は #[test] が 1 つで 1 コアしか使わないので、並べると計の時間が縮む（測りは採点のファイルの
self_check_built）。本どうしは別のプロセスで、作業フォルダは本ごとに別（std::process::id や tempdir）なのでぶつからない。

- --no-baked: 焼いた本（desktop/tests/baked/books.json の tests）を外す。check-all.sh の全部の形（既定）が使う: 焼いた本は同じ回の
  nt-shape（Windows の形）と ci-shape の runner・nopy（CI に似せた 2 つの逆の向きの形）が流すので、ここで 4 回目を流さない
  （採点の first_fixes 4）。速い段（--fast）は焼いた本も流す（ここだけが焼いた本を流す所）
- --only-baked: 焼いた本だけ。check-all の全部の形で ci-shape を流せなかった（root でない PC。終了コード 3）とき、焼いた本が 1 度も
  流れないまま通ったことにしないよう、続けて素の形で流す（版 3.131.0 の作った後の採点の割れ 1）
- --only: その本だけ（試す時）
- 記録: 本ごとの出力を順に出し、終わりに本ごとの秒・test result の行と、落ちた本の名前。どれか 1 本でも落ちれば終了コード 1
- doc の試験は 0 本（da_core に doc の例は無い）。cargo test はそれも流すが、ここでは流さない
"""
import argparse
import json
import os
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
DESKTOP = REPO / "desktop"


def baked_tests():
    books = json.loads((DESKTOP / "tests" / "baked" / "books.json").read_text(encoding="utf-8"))["books"]
    return {t for b in books.values() for t in b["tests"]}


def build(env):
    """→ [(名前, 実行ファイル)]。lib は "lib"、bin は "bin:名前"、example は "example:名前"、試験の本はその名前"""
    r = subprocess.run(["cargo", "test", "--locked", "--no-run", "--message-format=json"], cwd=DESKTOP, env=env,
                       capture_output=True, text=True)
    if r.returncode:
        sys.stderr.write(r.stderr[-4000:])
        sys.exit(r.returncode)
    out = []
    for line in r.stdout.splitlines():
        try:
            m = json.loads(line)
        except ValueError:
            continue
        if m.get("reason") != "compiler-artifact" or not m.get("executable") or not m.get("profile", {}).get("test"):
            continue
        kind, name = m["target"]["kind"][0], m["target"]["name"]
        label = {"lib": "lib", "test": name}.get(kind, f"{kind}:{name}")
        out.append((label, m["executable"]))
    return out


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--jobs", type=int, default=os.cpu_count() or 2)
    ap.add_argument("--no-baked", action="store_true")
    ap.add_argument("--only-baked", action="store_true")
    ap.add_argument("--only", default="")
    a = ap.parse_args(argv)
    env = {**os.environ, "TPA_NO_PYTHON": "1"}
    t0 = time.time()
    bins = build(env)
    built = time.time() - t0
    skip = baked_tests() if a.no_baked else set()
    only = {x for x in a.only.split(",") if x}
    bins = [(n, e) for n, e in bins if n not in skip and (not only or n in only) and (not a.only_baked or n in baked_tests())]
    # 重い本を先に（前の測りの順。知らない本は後）: 並べた時の終わりをそろえる
    heavy = ["dash_parity", "route_reach", "lotlist_parity", "calc_parity", "lotdsp_parity", "search_index", "ops_parity",
             "conversions_write_parity", "lib", "schedule_parity", "name_key_cases", "lists_parity", "masters_parity"]
    bins.sort(key=lambda x: heavy.index(x[0]) if x[0] in heavy else len(heavy))

    def run(item):
        name, exe = item
        s = time.time()
        r = subprocess.run([exe], cwd=DESKTOP, env=env, capture_output=True, text=True, errors="replace")
        return name, r.returncode, time.time() - s, r.stdout + r.stderr

    with ThreadPoolExecutor(max_workers=max(1, a.jobs)) as pool:
        results = list(pool.map(run, bins))
    failed = []
    for name, rc, sec, text in results:
        print(f"===== {name}（{sec:.1f} 秒・終了コード {rc}）")
        print(text.rstrip())
        if rc:
            failed.append(name)
    print(f"\n組む {built:.0f} 秒・流す {time.time() - t0 - built:.0f} 秒（{len(results)} 本・{a.jobs} 本ずつ。本の秒の計 {sum(r[2] for r in results):.0f}）"
          + ("・焼いた本を外した" if a.no_baked else "・焼いた本だけ" if a.only_baked else ""))
    for name, rc, sec, text in sorted(results, key=lambda r: -r[2]):
        res = [ln.strip() for ln in text.splitlines() if ln.startswith("test result:")]
        print(f"  {name:28} {sec:6.1f} 秒  {res[-1] if res else '（test result の行が無い）'}")
    if failed:
        print(f"\ntest result: FAILED（落ちた本: {', '.join(failed)}）")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())

"""GPUI の試作（lotflow-gpui）と今の画面（lotflow-ref: 同じ WebView で PR #162 の lotgantt を描く物）を、同じ手順で測って比べる。

  python3 -I tools/compare.py --out results/cloud [--runs 5] [--repaint 60] [--no-shot]

測る物（どちらも同じ決まり。数はアプリの中の時計と、外から見た時刻・メモリ）
  - 起動: 走らせてから最初の 1 枚を描き終えるまで（FIRST_PAINT の行が出るまで。外の時計）
  - 押したとき: ロットを押す・外すを 1 フレームに 1 回ずつ替え、替えてから描く物を出し終えるまでの CPU の時間（work）と、フレームの間（frame）
  - 幅を替えたとき: パネルの幅を 100% と 70% で替え、同じく work と frame
  - メモリ: 子プロセス（WebView の描く係・ネットの係など）も足した、そのアプリだけが持つメモリ（USS）。最初の 1 枚の後・測り終えた時・最も多い時
  - 見た目: 同じデータ・同じ大きさで、選ばない／5 番目のロットを選んだ 2 つの画を撮り、違う点の数（ImageMagick compare の AE。色の差 10% まで同じと見る）と、並べた画・違いの画
Linux（Xvfb）では窓を (0,0) に出して import で撮る。Windows では PIL の ImageGrab で撮る（pip install pillow psutil）。
"""

from __future__ import annotations

import argparse
import json
import os
import platform
import statistics
import subprocess
import sys
import threading
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent.parent
EXE = ".exe" if os.name == "nt" else ""
APPS = {"gpui": HERE / "target" / "release" / f"lotflow-gpui{EXE}", "webview": HERE / "target" / "release" / f"lotflow-ref{EXE}"}
CASES = [("scene", "fixtures/scene.json", "1200x560"), ("max", "fixtures/max.json", "1700x900")]


def tree_uss(pid: int) -> int:
    """pid と子孫のプロセスの USS（そのプロセスだけが持つメモリ）の合計（バイト）"""
    try:
        import psutil  # Windows はこちら

        try:
            p = psutil.Process(pid)
            procs = [p, *p.children(recursive=True)]
        except psutil.Error:
            return 0
        total = 0
        for q in procs:
            try:
                total += q.memory_full_info().uss
            except psutil.Error:
                pass
        return total
    except ImportError:
        pass
    kids: dict[int, list[int]] = {}
    for d in os.listdir("/proc"):
        if d.isdigit():
            try:
                ppid = int(Path(f"/proc/{d}/stat").read_text().rsplit(")", 1)[1].split()[1])
            except (OSError, IndexError, ValueError):
                continue
            kids.setdefault(ppid, []).append(int(d))
    todo, total = [pid], 0
    while todo:
        q = todo.pop()
        todo.extend(kids.get(q, []))
        try:
            for line in Path(f"/proc/{q}/smaps_rollup").read_text().splitlines():
                if line.startswith(("Private_Clean:", "Private_Dirty:")):
                    total += int(line.split()[1]) * 1024
        except OSError:
            pass
    return total


def run_once(app: str, fixture: str, size: str, bench: Path | None, repaint: int, pick: int | None, shot: Path | None) -> dict:
    cmd = [str(APPS[app]), "--fixture", str(HERE / fixture), "--size", size]
    if bench:
        cmd += ["--bench", str(bench), "--repaint", str(repaint)]
    if pick is not None:
        cmd += ["--pick", str(pick)]
    t0 = time.perf_counter()
    proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, cwd=HERE)
    out: dict = {"peak": 0}
    stop = threading.Event()

    def sample() -> None:
        while not stop.is_set():
            out["peak"] = max(out["peak"], tree_uss(proc.pid))
            time.sleep(0.05)

    th = threading.Thread(target=sample, daemon=True)
    th.start()
    try:
        for line in proc.stdout:  # type: ignore[union-attr]
            if line.startswith("FIRST_PAINT"):
                out["first_ms"] = (time.perf_counter() - t0) * 1000
                out["first_in_app_ms"] = float(line.split()[1])
                time.sleep(0.3)
                out["mem_first"] = tree_uss(proc.pid)
                if shot:
                    time.sleep(0.7)
                    grab(shot, size)
                if not bench:
                    break
            elif line.startswith("DONE"):
                out["mem_end"] = tree_uss(proc.pid)
                break
    finally:
        stop.set()
        th.join()
        if proc.poll() is None:
            proc.kill()
        proc.wait()
    if bench and bench.exists():
        out["bench"] = json.loads(bench.read_text())
    return out


def grab(path: Path, size: str) -> None:
    w, h = (int(v) for v in size.split("x"))
    if os.name == "nt":
        import ctypes

        from PIL import ImageGrab

        # 表示の拡大（125% など）では、窓の w×h は画面の点で 1.25 倍。両方を同じ点の数で撮って比べる
        ctypes.windll.shcore.SetProcessDpiAwareness(2)
        k = ctypes.windll.user32.GetDpiForSystem() / 96
        ImageGrab.grab(bbox=(0, 0, round(w * k), round(h * k))).save(path)
    else:
        # 窓そのものを撮る（窓の置き場所が数 px ずれても同じ所を比べる）。大きさが w×h の窓を探す
        tree = subprocess.run(["xwininfo", "-root", "-tree"], capture_output=True, text=True, check=True).stdout
        wid = next((ln.split()[0] for ln in tree.splitlines() if f" {w}x{h}+" in ln), "root")
        crop = [] if wid != "root" else ["-crop", f"{w}x{h}+0+0", "+repage"]
        subprocess.run(["import", "-window", wid, *crop, str(path)], check=True)


def im(tool: str, *args: str) -> list[str]:
    """ImageMagick の呼び方（Windows の 7 系は magick の下に compare などを持つ）"""
    if os.name == "nt":
        return ["magick", *([] if tool == "convert" else [tool]), *args]
    return [tool, *args]


def pct(v: list[float], q: float) -> float:
    s = sorted(v)
    return s[min(len(s) - 1, round(q * (len(s) - 1)))] if s else float("nan")


def diff(a: Path, b: Path, outdir: Path, name: str) -> dict:
    """違う点の数（色の差 10% まで同じと見る）・違いの画・並べた画（ImageMagick）"""
    d = outdir / f"{name}-diff.png"
    r = subprocess.run(im("compare", "-metric", "AE", "-fuzz", "10%", str(a), str(b), str(d)), capture_output=True, text=True, check=False)
    ae = int(float((r.stderr or "0").split()[0]))
    r2 = subprocess.run(im("compare", "-metric", "RMSE", str(a), str(b), "null:"), capture_output=True, text=True, check=False)
    rmse = float(r2.stderr.split("(")[1].split(")")[0]) if "(" in r2.stderr else float("nan")
    # 字の縁・形の縁の 1 px のにじみ（描く道具の違い）を除いた違い: 両方を 1 px ぼかしてから同じく数える
    ba, bb = outdir / f"_{name}-a.png", outdir / f"_{name}-b.png"
    for src, dst in ((a, ba), (b, bb)):
        subprocess.run(im("convert", str(src), "-blur", "0x1", str(dst)), check=True)
    r3 = subprocess.run(im("compare", "-metric", "AE", "-fuzz", "10%", str(ba), str(bb), "null:"), capture_output=True, text=True, check=False)
    soft = int(float((r3.stderr or "0").split()[0]))
    ba.unlink()
    bb.unlink()
    subprocess.run(im("montage", str(b), str(a), "-tile", "1x2", "-geometry", "+0+6", "-background", "#c9d3da", str(outdir / f"{name}-side.png")), check=False)
    w, h = Image_size(a)
    return {"diff_px": ae, "diff_pct": round(ae / (w * h) * 100, 2), "soft_px": soft, "soft_pct": round(soft / (w * h) * 100, 2), "rmse": round(rmse, 4)}


def Image_size(p: Path) -> tuple[int, int]:
    r = subprocess.run(im("identify", "-format", "%w %h", str(p)), capture_output=True, text=True, check=True)
    w, h = r.stdout.split()
    return int(w), int(h)


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default="results/cloud")
    ap.add_argument("--runs", type=int, default=5)
    ap.add_argument("--repaint", type=int, default=60)
    ap.add_argument("--no-shot", action="store_true")
    a = ap.parse_args()
    outdir = HERE / a.out
    outdir.mkdir(parents=True, exist_ok=True)
    res: dict = {"platform": platform.platform(), "runs": a.runs, "repaint": a.repaint, "cases": {}}
    for case, fixture, size in CASES:
        res["cases"][case] = {}
        for app in APPS:
            runs = [run_once(app, fixture, size, outdir / f"_{app}-{case}-{i}.json", a.repaint, None, None) for i in range(a.runs)]
            agg: dict = {"size": size}
            agg["first_ms"] = statistics.median(r["first_ms"] for r in runs)
            agg["first_ms_all"] = [round(r["first_ms"], 1) for r in runs]
            for k in ("mem_first", "mem_end", "peak"):
                agg[k + "_mb"] = round(statistics.median(r.get(k, 0) for r in runs) / 2**20, 1)
            for k in ("pick_work_ms", "pick_frame_ms", "width_work_ms", "width_frame_ms"):
                v = [x for r in runs for x in r["bench"][k]]
                agg[k] = {"median": round(statistics.median(v), 2), "p95": round(pct(v, 0.95), 2), "n": len(v)}
            res["cases"][case][app] = agg
            for i in range(a.runs):
                (outdir / f"_{app}-{case}-{i}.json").unlink(missing_ok=True)
            print(case, app, json.dumps(agg, ensure_ascii=False), flush=True)
        if not a.no_shot:
            for state, pick in (("none", None), ("pick", 5)):
                shots = {}
                for app in APPS:
                    shots[app] = outdir / f"{case}-{state}-{app}.png"
                    run_once(app, fixture, size, None, 0, pick, shots[app])
                res["cases"][case][f"look_{state}"] = diff(shots["gpui"], shots["webview"], outdir, f"{case}-{state}")
                print(case, state, res["cases"][case][f"look_{state}"], flush=True)
    (outdir / "results.json").write_text(json.dumps(res, ensure_ascii=False, indent=2))
    (outdir / "table.md").write_text(table(res))
    print(table(res))
    return 0


def table(res: dict) -> str:
    rows = ["| データ・大きさ | 測る物 | 今の画面（WebView） | GPUI の試作 | 比 |", "|---|---|---:|---:|---:|"]

    def line(case: str, what: str, wv: float, gp: float, unit: str) -> None:
        r = wv / gp if gp else float("nan")
        rows.append(f"| {case} | {what} | {wv:.1f} {unit} | {gp:.1f} {unit} | {r:.1f}× |")

    for case, c in res["cases"].items():
        wv, gp = c["webview"], c["gpui"]
        label = f"{case}（{gp['size']}）"
        line(label, "起動〜最初の 1 枚（中央値）", wv["first_ms"], gp["first_ms"], "ms")
        line(label, "押したときの CPU の時間（中央値）", wv["pick_work_ms"]["median"], gp["pick_work_ms"]["median"], "ms")
        line(label, "押したときの CPU の時間（95%）", wv["pick_work_ms"]["p95"], gp["pick_work_ms"]["p95"], "ms")
        line(label, "押したときのフレームの間（中央値）", wv["pick_frame_ms"]["median"], gp["pick_frame_ms"]["median"], "ms")
        line(label, "幅を替えたときの CPU の時間（中央値）", wv["width_work_ms"]["median"], gp["width_work_ms"]["median"], "ms")
        line(label, "幅を替えたときのフレームの間（中央値）", wv["width_frame_ms"]["median"], gp["width_frame_ms"]["median"], "ms")
        line(label, "メモリ（最初の 1 枚の後）", wv["mem_first_mb"], gp["mem_first_mb"], "MB")
        line(label, "メモリ（いちばん多い時）", wv["peak_mb"], gp["peak_mb"], "MB")
        for st in ("none", "pick"):
            if f"look_{st}" in c:
                lk = c[f"look_{st}"]
                rows.append(f"| {label} | 見た目の違う点（{'選ばない' if st == 'none' else '5 番目を選んだ'}。そのまま／1 px ぼかし後） | | | {lk['diff_pct']}%／{lk['soft_pct']}% |")
    return "\n".join(rows) + "\n"


if __name__ == "__main__":
    sys.exit(main())

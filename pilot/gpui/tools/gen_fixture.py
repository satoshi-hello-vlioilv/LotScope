# ruff: noqa: DTZ001, DTZ007  (答えの時刻は工場の時刻そのもの＝時差を持たない)
"""ロットの流れのパネルの答え（窓の lotflow.rs が返す形）を、決まった種の乱数で作る。

GPUI の試作（pilot/gpui）と今の画面（WebView）に、同じ答えを渡して比べるための物。
流れ方は program/tests/ui_window_scene.py の add_work_flow（撮影の場面）にそろえた:
鋳造ごとに 2〜4 本のロット（鋳造番号 × ロット番号で 1 本）が、工程の順に流れ、焼鈍炉 ANF は同じ鋳造のロットを 1 回の炉で焼く。

使い方: python3 gen_fixture.py 出力.json 鋳造の数 [いまの時刻 "YYYY-MM-DD HH:MM:SS"]
  鋳造 26 で撮影の場面（約 78 ロット）、鋳造 1700 で答えの上限（500 ロット。count はすべての数）
標準の Python だけで動く。
"""
import json
import random
import sys
from datetime import datetime, timedelta

EQUIPS = ["HOT", "CR1", "ANF", "CR2", "TLV", "CAL", "SL1"]
ROUTES = (("HOT", "CR1", "ANF", "CR2", "TLV", "SL1"), ("HOT", "CR1", "CAL", "SL1"), ("HOT", "CR1", "ANF", "CR2", "SL1"))
HOURS = {"HOT": (0.8, 1.4), "CR1": (0.6, 1.2), "ANF": (20, 30), "CR2": (0.5, 1.0), "TLV": (0.3, 0.6), "CAL": (1.0, 1.8), "SL1": (0.4, 0.9)}
WAIT = (1.5, 9.0)
MAX_LOTS = 500          # lotflow.rs の MAX_LOTS
FMT = "%Y-%m-%d %H:%M:%S"


def iso(t):
    return t.strftime(FMT)


def make(casts, now):
    r = random.Random("lot-flow-pilot")
    first = now - timedelta(hours=casts * 4.6 + 30)
    lots = []
    busy_eq = {}            # 設備 → いちばん新しい作業の終わり（1 台は 1 本ずつ）
    for i in range(casts):
        cast, route = f"K26-{101 + i:03d}" if casts < 900 else f"K{26 + i // 900}-{101 + i % 900:03d}", ROUTES[r.choice([0, 0, 1, 2])]
        n, t0 = r.randint(2, 4), first + timedelta(hours=i * 4.6 + r.uniform(0, 1.5))
        at = [t0 + timedelta(hours=k * 1.5) for k in range(n)]
        steps = {k: [] for k in range(n)}
        for eq in route:
            going = [k for k in range(n) if at[k] is not None]
            if not going:
                break
            if eq == "ANF":
                s = max(at[k] for k in going) + timedelta(hours=r.uniform(1, 4))       # 炉は何基もある（1 本ずつにしない）
                e = s + timedelta(hours=r.uniform(*HOURS[eq]))
                spans = {k: (s, e) for k in going}
            else:
                spans, prev = {}, busy_eq.get(eq)
                for k in going:
                    s = at[k] + timedelta(hours=r.uniform(*WAIT) if eq != "HOT" else 0)
                    if prev:
                        s = max(s, prev + timedelta(minutes=10))
                    spans[k] = (s, s + timedelta(hours=r.uniform(*HOURS[eq])))
                    prev = spans[k][1]
                busy_eq[eq] = prev
            for k, (s, e) in spans.items():
                if s > now:
                    at[k] = None
                    continue
                eqi = EQUIPS.index(eq)
                if e > now:                         # いま動いている作業（作業終了がまだ無い）
                    steps[k].append([iso(s), None, eqi, "", "", "r", ""])
                    at[k] = None
                elif eq == "TLV" and r.random() < 0.06:      # 作業終了の記録が無い作業（区間が分からない）
                    steps[k].append([iso(s), None, eqi, "", "", "", "作業終了が空"])
                    at[k] = e
                else:
                    steps[k].append([iso(s), iso(e), eqi, "", "", "", ""])
                    at[k] = e
        for k in range(n):
            if steps[k]:
                lots.append(lot_of(cast, f"R{k + 1}", steps[k], now))
    return lots


def lot_of(cast, no, steps, now):
    p = lambda s: datetime.strptime(s, FMT)
    start = p(steps[0][0])
    last = steps[-1]
    state = "run" if last[5] == "r" else "open" if last[1] is None else "done"
    end = now if state == "run" else p(last[1]) if last[1] else None
    busy = sum(((p(s[1]) if s[1] else now) - p(s[0])).total_seconds() / 60 for s in steps if s[1] or s[5] == "r")
    lead = (end - start).total_seconds() / 60 if end else None
    return {"key": f"{cast}\u001f{no}", "parts": [cast, no], "start": steps[0][0], "end": iso(end) if end and state == "done" else None,
            "state": state, "lead": round(lead, 2) if lead is not None else None, "busy": round(busy, 2),
            "wait": round(max(0.0, lead - busy), 2) if lead is not None else None, "steps": steps, "untimed": 0, "split": False}


def equips_of(lots):
    out = []
    for i, name in enumerate(EQUIPS):
        n = w = wn = g = gn = 0
        for lt in lots:
            prev_end = None
            hit = False
            for s in lt["steps"]:
                a = datetime.strptime(s[0], FMT)
                if s[2] == i:
                    hit = True
                    if s[1] and s[5] != "r":
                        w += (datetime.strptime(s[1], FMT) - a).total_seconds() / 60
                        wn += 1
                    if prev_end:
                        g += max(0.0, (a - prev_end).total_seconds() / 60)
                        gn += 1
                if s[1]:
                    e = datetime.strptime(s[1], FMT)
                    prev_end = max(prev_end, e) if prev_end else e
            n += hit
        out.append({"name": name, "lots": n, "avg": round(w / wn, 2) if wn else None, "wait": round(g / gn, 2) if gn else None})
    return out


def main():
    out, casts = sys.argv[1], int(sys.argv[2])
    now = datetime.strptime(sys.argv[3], FMT) if len(sys.argv) > 3 else datetime(2026, 12, 10, 14, 30, 0)
    lots = make(casts, now)
    # 始まった順（鋳造ごとにまとめる）。lotflow.rs の sort_lots（Order::Start）と同じ並び
    head = {}
    for lt in lots:
        head[lt["parts"][0]] = min(head.get(lt["parts"][0], lt["start"]), lt["start"])
    lots.sort(key=lambda lt: (head[lt["parts"][0]], lt["parts"][0], lt["start"], lt["key"]))
    route = [EQUIPS.index(e) for e in ("HOT", "CR1", "ANF", "CAL", "CR2", "TLV", "SL1")]
    shown = lots[:MAX_LOTS]
    d = {"kind": "lotflow", "now": now.strftime(FMT), "keys": ["鋳造番号", "ロット番号"], "route": route, "equips": equips_of(shown),
         "lots": shown, "count": len(lots), "truncated": len(lots) > MAX_LOTS, "splitDays": 30,
         "running": sum(lt["state"] == "run" for lt in lots), "noKey": 0, "noStart": 0, "noEnd": 0, "why": {}}
    with open(out, "w", encoding="utf-8") as f:
        json.dump(d, f, ensure_ascii=False, separators=(",", ":"))
    print(f"{out}: ロット {len(shown)}／{len(lots)}")


if __name__ == "__main__":
    main()

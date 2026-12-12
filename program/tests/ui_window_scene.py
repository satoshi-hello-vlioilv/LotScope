# -*- coding: utf-8 -*-
"""窓の開発用サーバー（desktop/examples/ui_serve.rs）の場面の台本（版 3.118.2。標準の部品だけ。app を import しない）。

    python -u tests/ui_window_scene.py serve 作業フォルダ 窓の開発用サーバーの実行ファイル

撮る・採点する道具（tools/ui-harness.mjs）が起こす。Python の開発用サーバー（前の Python の開発用サーバー の build。段 ⑤ で消す）と同じ場面を、
同じ場面の台本（tests/ui_scene.py の make・finish）で作業フォルダに作り、窓の開発用サーバーを起こして、登録（作業実績の設備・共有の書式 3・
勤務体系 2・設備グループ 2・マスタのデータ元 2）は窓の書く道へ HTTP で当てる（前の Python の開発用サーバー は app の MasterRepository で書いた）。

1. ui_scene.make（品質 1500 行・作業実績 12 台・仕掛 1200 ロット・共有の形・マスタのデータ元の元）
2. 作り物の CM3（tests/fakes_uicm3.py。fakes_serve.start の入口）
3. 配った設定のファイル 作業フォルダ/appsettings.json（config/appsettings.json を読んで、作業実績のフォルダ・品質・更新の置き場・CM3・
   仕掛・マスタの置き場を差し替える。TPA_UI_WORK_STALE は作業実績の古さの時間・TPA_UI_SHARE=shared/down は共有のマスタの置き場）
4. 権限の表に撮る人（この PC の名乗り getpass.getuser）を「開発者・編集可」で 1 行足す（Python の開発用サーバーは判定を差し替えた: as_role）
5. 窓の開発用サーバーを起こし（TPA_DASHBOARD_NOW は試験データの翌日の 10 時）、登録を書く道で当てる
6. TPA_UI_BAD_ROWS の読めない行（TPA_UI_JSON=1 は 1 の後に品質データと仕掛へ JSON の列 5 つを、TPA_UI_HISTORY=1 は作業実績へ過去の写しを、TPA_UI_FLOW=1 は工程を流れるロットを足す）・TPA_UI_SHARE=down の名前替え・ui_scene.finish（前の Python の開発用サーバー と同じ順と中身）
7. 「LISTEN http://127.0.0.1:ポート」の 1 行を出し、標準入力が閉じるまで起こしておく（閉じたら窓と CM3 を止め、作業フォルダを消す）

起動の初期値（検査計・最初の管理者・釜番日付）は当てない（Python の開発用サーバーと同じ）。キーは窓の乱数のまま（道具は画面と API から読む）。
"""
import getpass
import json
import os
import shutil
import subprocess
import sys
import threading
import urllib.error
import urllib.request
from datetime import datetime, time, timedelta
from pathlib import Path

HERE = Path(__file__).resolve().parent
PROGRAM = HERE.parent
if str(HERE) not in sys.path:
    sys.path.insert(0, str(HERE))
sys.path.insert(0, str(PROGRAM))

from tests import fakes_serve, lotlist_fixture, ui_scene  # noqa: E402  （標準の部品だけ）

# 試験データの「いま」（前の Python の開発用サーバー の DASHBOARD_NOW と同じ: 試験用の作業実績は TODAY〈10/2〉までなので、その翌日の朝）
NOW = datetime.combine(lotlist_fixture.TODAY + timedelta(days=1), time(10)).strftime("%Y-%m-%d %H:%M:%S")

# 共有の書式（作業実績）・勤務体系・設備グループ（前の Python の開発用サーバー の seed_formats・build と同じ中身）
FORMATS = [
    ("標準", "CR1・実績", "全設備の基本の並び", {
        "columns": {"order": ["作業日", "開始", "終了", "ロット番号", "作業区分", "作業者"], "hidden": ["備考", "速度"],
                    "names": {"入側板厚": "入側", "出側板厚": "出側"}, "widths": {}, "locks": [], "formats": {}, "aligns": {}, "formulas": {}, "rules": {}},
        "sorts": [{"column": "作業日", "dir": "desc"}], "arrange": {"levels": [{"column": "作業者", "dir": "asc", "lot": False}], "heads": True, "suppress": False}}),
    ("検査用", "L-1・実績", "", {
        "slicer": {"cards": [{"column": "作業区分"}, {"column": "作業者"}]},
        "presets": [{"name": "再処理だけ", "filters": [{"column": "作業区分", "op": "equals", "value": "再処理"}], "group": "", "always": False}],
        "sorts": [{"column": "重量", "dir": "desc"}]}),
    ("薄板の確認", "CR2・実績", "板厚と減面率", {
        "columns": {"order": ["ロット番号", "入側板厚", "出側板厚", "板幅"], "hidden": ["備考", "合金", "調質"], "names": {}, "widths": {},
                    "locks": [], "formats": {}, "aligns": {}, "formulas": {"減面率": "1-[出側板厚]/[入側板厚]"}, "rules": {}}}),
]
GROUPS = [
    {"name": "CR ライン", "set": "ライン別", "equipment": ["CR1", "CR2"]},
    {"name": "L ライン", "set": "ライン別", "equipment": [], "rules": [{"op": "prefix", "value": "L-"}], "note": "名前が L- で始まる設備"},
]
# ロットの流れの工程の軸（版 3.154.0。TPA_UI_FLOW=1 のときだけ）: 設備グループの組「工程別」で、焼鈍炉 ANF と連続焼鈍 CAL を 1 つの工程「焼鈍」に
# （どちらかを通る流れ: FLOW_ROUTES）。組に入らない設備は、ロットの流れでは自分の名前の工程
FLOW_GROUPS = [{"name": "焼鈍", "set": "工程別", "equipment": ["ANF", "CAL"]}]


# JSON の列（版 3.120.0 の改良「JSON の列の展開」の案を撮るため。TPA_UI_JSON=1 のときだけ足す。ほかの評価関数の場面は変えない）
JSON_EQUIP = ["ANF", "DL2", "HOT", "KEN", "L-1", "L-2", "LS3", "TLV", "CR1"]
JSON_COLUMNS = ["設備別通過回数", "測定値", "工程履歴", "仕様", "設備別実績"]


def json_cells(i):
    """品質データの i 行目（0 から）の JSON の列 5 つ（標準の 5 形）と、壊れた行・空・違う形の行。乱数は行の番号から決める（再現できる）"""
    import random as _random
    r = _random.Random(1000 + i)
    eq = sorted(r.sample(JSON_EQUIP, r.randint(3, 8)))
    # ① 名前→値の辞書（設備ごとの加重平均通過回数）
    d1 = json.dumps({e: round(r.choice([1, 1, 2, r.uniform(0, 2)]), 3) for e in eq}, ensure_ascii=False, separators=(",", ":"))
    if i % 50 == 7:
        d1 = ""                                          # 空（2%）
    elif i % 250 == 11:
        d1 = d1[:-6]                                     # 壊れた JSON（閉じていない）
    elif i % 300 == 13:
        d1 = "[1, 2]"                                    # 違う形（並び）
    # ② 値の並び（測定値）
    d2 = json.dumps([r.randint(1, 9) for _ in range(r.randint(1, 5))])
    if i % 40 == 3:
        d2 = '[3, 5, "欠"]'                              # 数でない値の混ざった並び
    # ③ 表の並び（工程履歴）
    d3 = json.dumps([{"設備": e, "回": r.randint(1, 3), "日": f"2026-10-{r.randint(1, 28):02d}"} for e in eq[:r.randint(1, 3)]],
                    ensure_ascii=False)
    # ④ 入れ子の辞書（仕様）
    d4 = json.dumps({"寸法": {"幅": r.choice([1000, 1200, 1250]), "厚": r.choice([0.3, 0.5, 1.0])}, "検査": {"者": r.choice(["担当1", "担当2"])}},
                    ensure_ascii=False)
    if i % 120 == 5:
        d4 = "{'寸法': 1200}"                             # 壊れた JSON（引用符が ' ）
    # ⑤ 名前→表の辞書（設備別実績）
    d5 = json.dumps({e: {"回": r.randint(1, 3), "分": r.randint(5, 90)} for e in eq[:4]}, ensure_ascii=False, separators=(",", ":"))
    if i % 60 == 9:
        d5 = None                                        # NULL
    return [d1, d2, d3, d4, d5]


def add_json_columns(path):
    """品質データ・仕掛の表「仕掛」に JSON の列 5 つを足す（TPA_UI_JSON=1）"""
    import sqlite3
    db = sqlite3.connect(path)
    for c in JSON_COLUMNS:
        db.execute(f'ALTER TABLE "仕掛" ADD COLUMN [{c}]')
    ids = [r[0] for r in db.execute('SELECT rowid FROM "仕掛" ORDER BY rowid')]
    db.executemany('UPDATE "仕掛" SET ' + ",".join(f"[{c}] = ?" for c in JSON_COLUMNS) + " WHERE rowid = ?",
                   [json_cells(i) + [rid] for i, rid in enumerate(ids)])
    db.commit()
    db.close()


# 過去の作業実績（版 3.137.0。採点「長期推移・設備の実力」の作った後の指摘 ④: 試験の作業実績は 10/2 から前の 120 日だけで、設備の実力の
# 1〜5 月と過去の年が空いた）。TPA_UI_HISTORY=1 のときだけ、各設備の今の行を 120 日ずつ前へずらした写しを 5 回足す（2024 年 10 月ごろから）。
# 写しごとに行の 0〜25% を落とす（月ごとの数が同じ形の繰り返しにならない。乱数は設備と回から決める）。焼鈍炉（ANF）は形が違うので足さない。
# ほかの評価関数の場面は変えない（長期推移の評価関数 ui-eval-longterm.mjs と、その撮る状態を撮るときに付ける）
HISTORY_SHIFTS = 5
HISTORY_DAYS = 120


def add_work_history(folder):
    """作業実績のファイル（実績_<設備>.sqlite3）に、120 日ずつ前へずらした写しを足す（TPA_UI_HISTORY=1）"""
    import random as _random
    import sqlite3
    cols = lotlist_fixture.WORK_COLUMNS
    i_start, i_day, i_end = cols.index("BOX実績_作業開始_日付"), cols.index("作業日"), cols.index("BOX実績_作業終了_日付")

    def back(text, days, has_time):
        if not text:
            return text
        d, _, t = str(text).partition(" ")
        moved = (datetime.strptime(d, "%Y/%m/%d") - timedelta(days=days)).strftime("%Y/%m/%d")
        return f"{moved} {t}" if has_time and t else moved
    for f in sorted(Path(folder).glob("実績_*.sqlite3")):
        if f.stem == "実績_ANF":
            continue
        db = sqlite3.connect(f)
        rows = [list(r) for r in db.execute("SELECT " + ",".join(f"[{c}]" for c in cols) + " FROM 実績 ORDER BY rowid")]
        add = []
        for k in range(1, HISTORY_SHIFTS + 1):
            r = _random.Random(f"history-{f.stem}-{k}")
            keep = 1 - r.uniform(0, 0.25)
            for row in rows:
                if r.random() > keep:
                    continue
                x = list(row)
                x[i_start], x[i_day], x[i_end] = back(x[i_start], HISTORY_DAYS * k, True), back(x[i_day], HISTORY_DAYS * k, False), back(x[i_end], HISTORY_DAYS * k, True)
                add.append(x)
        db.executemany("INSERT INTO 実績 VALUES (" + ",".join("?" * len(cols)) + ")", add)
        db.commit()
        db.close()


# ロットの流れ（版 3.153.0。ダッシュボードの「ロットの流れ（ガント）」を撮る形）。TPA_UI_FLOW=1 のときだけ、どの設備の作業実績にも列「鋳造番号」を足し、
# 鋳造ごとに 2〜4 本のロット（ロット番号 R1〜R4。鋳造が違えば同じロット番号が何度も出る: ロット番号だけでは見分けられず、鋳造番号 × ロット番号で
# 1 本になる）が、工程の順（熱延 HOT → 冷延 CR1 → 焼鈍 ANF〈同じ鋳造のロットを 1 回の炉で〉か連続焼鈍 CAL → …）に流れる行を足す。
# 工程の間は待ち（数時間）。「いま」より後に始まる工程は書かない（まだ来ていない）。いま動いている工程は、その設備でいちばん新しい作業だけ作業終了を空にし
# （作業中）、ほかは書かない。もとの行の鋳造番号は空（鋳造番号 × ロット番号のロットにならない）。時刻の秒は 30（もとの行は 00。作業開始が同じ行は
# 1 作業にまとまるので、もとの作業と混ざらない）。乱数は決まった種（撮るたびに同じ）
FLOW_CASTS = 26
FLOW_ROUTES = (("HOT", "CR1", "ANF", "CR2", "TLV", "SL1"), ("HOT", "CR1", "CAL", "SL1"), ("HOT", "CR1", "ANF", "CR2", "SL1"))
FLOW_HOURS = {"HOT": (0.8, 1.4), "CR1": (0.6, 1.2), "ANF": (20, 30), "CR2": (0.5, 1.0), "TLV": (0.3, 0.6), "CAL": (1.0, 1.8), "SL1": (0.4, 0.9)}
FLOW_WAIT = (1.5, 9.0)


def add_work_flow(folder, now=None):
    """作業実績のファイル（実績_<設備>.sqlite3）に列「鋳造番号」と、工程を流れるロットの行を足す（TPA_UI_FLOW=1）"""
    import random as _random
    import sqlite3
    now = now or datetime.strptime(NOW, "%Y-%m-%d %H:%M:%S")
    r = _random.Random("lot-flow")
    files = {f.stem.removeprefix("実績_"): f for f in Path(folder).glob("実績_*.sqlite3")}
    rows = {eq: [] for eq in files}          # 設備 → [(作業開始, 作業終了 or None, 値)]
    first = now - timedelta(days=5, hours=12)
    for i in range(FLOW_CASTS):
        cast, route = f"K26-{101 + i:03d}", FLOW_ROUTES[r.choice([0, 0, 1, 2])]
        alloy, temper, th = r.choice(["A1100", "A5052", "A3004"]), r.choice(["O", "H14", "H24"]), r.choice([0.3, 0.5, 1.0])
        n, t0 = r.randint(2, 4), first + timedelta(hours=i * 4.6 + r.uniform(0, 1.5))
        at = [t0 + timedelta(hours=k * 1.5) for k in range(n)]           # ロットごとの、次の工程に入れる時刻
        for eq in route:
            going = [k for k in range(n) if at[k] is not None]            # まだ流れているロット（前の工程が終わった）
            if not going:
                break
            spans = {}
            if eq == "ANF":                                                 # 焼鈍炉は同じ鋳造のロットを 1 回の炉で（作業開始・作業終了が同じ）
                s = max(at[k] for k in going) + timedelta(hours=r.uniform(1, 4))
                e = s + timedelta(hours=r.uniform(*FLOW_HOURS[eq]))
                spans = {k: (s, e) for k in going}
            else:
                prev = None
                for k in going:
                    s = at[k] + timedelta(hours=r.uniform(*FLOW_WAIT) if eq != "HOT" else 0)
                    if prev:
                        s = max(s, prev + timedelta(minutes=10))            # 1 台の設備は 1 本ずつ
                    spans[k] = (s, s + timedelta(hours=r.uniform(*FLOW_HOURS[eq])))
                    prev = spans[k][1]
            for k, (s, e) in spans.items():
                if s > now:
                    at[k] = None
                    continue
                rows[eq].append((s, e if e <= now else None, {"鋳造番号": cast, "ロット番号": f"R{k + 1}", "合金": alloy, "調質": temper,
                                                               "入側板厚": th, "重量": round(r.uniform(2000, 9000), 1)}))
                at[k] = e if e <= now else None
    flow_mess(rows, first)
    for eq, f in files.items():
        db = sqlite3.connect(f)
        cols = [c[1] for c in db.execute("PRAGMA table_info(実績)")]
        db.execute("ALTER TABLE 実績 ADD COLUMN [鋳造番号]")
        cols.append("鋳造番号")
        mine = rows.get(eq, [])
        newest = max((s for s, _, _ in mine), default=None)
        add = []
        for s, e, v in mine:
            if e is None and s != newest:
                continue                                                    # いま動いているのは、その設備のいちばん新しい作業だけ
            x = {c: None for c in cols}
            x.update(v)
            x.update({"BOX実績_作業開始_日付": f"{s:%Y/%m/%d} {s.hour}:{s.minute:02d}:30", "作業日": f"{s:%Y/%m/%d}", "開始": f"{s:%H:%M}",
                      "終了": f"{e:%H:%M}" if e else "", "作業区分": "通常", "作業者": "作業者A", "出側板厚": v["入側板厚"], "板幅": 1200, "速度": 300, "備考": ""})
            if "BOX実績_作業開始_年月日時分秒" in cols:                      # 焼鈍炉の形: 作業終了_日付は日付だけ・時刻は 14 桁の列
                x.update({"BOX実績_作業終了_日付": f"{e:%Y/%m/%d}" if e else "", "BOX実績_作業開始_年月日時分秒": f"{s:%Y%m%d%H%M}30",
                          "BOX実績_作業終了_年月日時分秒": f"{e:%Y%m%d%H%M}30" if e else ""})
            else:
                x["BOX実績_作業終了_日付"] = f"{e:%Y/%m/%d} {e.hour}:{e.minute:02d}:30" if e else ""
            add.append([x[c] for c in cols])
        db.executemany("INSERT INTO 実績 VALUES (" + ",".join("?" * len(cols)) + ")", add)
        db.commit()
        db.close()


# 現場のデータの揺れ（版 3.153.0。レビューの指摘: 試験のデータがきれいすぎて、識別の割れが落ちなかった）: 書き分け（全角・小文字）・1 年で一周する
# ロット番号（同じキーの 40 日前の別のロット）。キーの空いた作業は、もとの作業実績の行（鋳造番号が空）がそのまま
FLOW_SPELL = {("CR1", "K26-118", "R2"): ("Ｋ２６－１１８", "ｒ２"), ("HOT", "K26-119", "R1"): ("K26-119", "r1")}
FLOW_LOOP = ("K26-120", "R1", 40)


def flow_mess(rows, first):
    """流れのロットの行に、書き分けの行と、同じキーの前の回（FLOW_LOOP の日数だけ前の HOT・CR1）を足す"""
    for (eq, cast, lot), (c2, l2) in FLOW_SPELL.items():
        for _, _, v in rows.get(eq, []):
            if (v["鋳造番号"], v["ロット番号"]) == (cast, lot):
                v.update({"鋳造番号": c2, "ロット番号": l2})
    cast, lot, days = FLOW_LOOP
    t = first - timedelta(days=days)
    for eq, h in (("HOT", 1.0), ("CR1", 0.8)):
        if eq in rows:
            rows[eq].append((t, t + timedelta(hours=h), {"鋳造番号": cast, "ロット番号": lot, "合金": "A1100", "調質": "O", "入側板厚": 0.5, "重量": 5000.0}))
            t += timedelta(hours=h + 3)


# 登録で書くマスタ（Python の開発用サーバーが共有の置き場へ先に置いた物）
REGISTERED = {"work_log_files", "display_formats", "shift_patterns", "equipment_groups", "data_sources"}


def bad_rows():
    """置き場の読めない行（前の Python の開発用サーバー の TPA_UI_BAD_ROWS と同じ中身）"""
    return {"dashboards": [{"id": 900, "名前": 5, "元": "dash", "範囲": "共通", "中身": "{}", "rev": 1},
                           {"id": 903, "名前": "版の読めないダッシュボード", "元": "dash", "範囲": "共通", "中身": "{}", "rev": "二"},
                           {"id": 901, "名前": "壊れたカード", "元": "card:lot", "範囲": "共通", "中身": "{\"items\": [{\"w\": NaN}]}", "rev": 1},
                           {"id": 902, "名前": "壊れたセット", "元": "dashset", "範囲": "共通", "中身": "{\"items\": [\"1\"]}", "rev": "二"}],
            "pivot_presets": [{"id": 900, "名前": "壊れた組み方", "元": "lot", "範囲": "共通", "中身": "{\"rows\": [{\"column\": \"合金\", \"part\": [1]}]}"}],
            "display_formats": [{"id": 900, "名前": 5, "元": "lot", "中身": "{}"}, {"id": 901, "名前": "版の読めない書式", "元": "lot", "中身": "{}", "rev": "x"},
                                {"id": 902, "名前": "作業実績の壊れた書式", "元": "work", "中身": "{\"sorts\": [NaN]}"}],
            "equipment_master": [{"id": "x", "設備名": "壊れた設備"}, {"id": 902, "設備名": "数でない値の設備", "x": float("nan")}],
            "data_sources": [{"id": 990, "キー": "bad1", "表示名": "壊れたデータ元", "場所": "/無い/壊れた.sqlite3", "確かめる間隔": ["x"], "rev": "二"}],
            "work_log_files": [7, {"id": 991, "キー": "bad-w", "設備名": "版の読めない設備", "ファイル名": "実績_壊れた.sqlite3", "表示": "有", "rev": "二"}]}


def config_path():
    """配った設定（app_env.config_path と同じ順: LOTSCOPE_CONFIG → config/appsettings.json → 見本）"""
    path = Path(os.getenv("LOTSCOPE_CONFIG", PROGRAM / "config" / "appsettings.json"))
    return path if path.exists() else PROGRAM / "config" / "appsettings.example.json"


def settings_for(made, cm3_url, share):
    """作業フォルダの配った設定（前の Python の開発用サーバー の build が create_app に渡した設定と同じ差し替え。マスタの置き場も設定に書く）"""
    s = json.loads(config_path().read_text(encoding="utf-8-sig"))
    s["work_log"] = {**s.get("work_log", {}), "folder": str(made["folder"])}
    if os.environ.get("TPA_UI_WORK_STALE"):
        s["work_log"]["stale_hours"] = os.environ["TPA_UI_WORK_STALE"]
    s["lot_list"] = {**s.get("lot_list", {}), "source": str(made["quality"])}
    s["update"] = {**s.get("update", {}), "source": str(made["update"])}
    s["schedule"] = {**s.get("schedule", {}), "cm3_base_url": cm3_url}
    s["sources"] = {**s.get("sources", {}), "wip": {**s.get("sources", {}).get("wip", {}), "source": str(made["wip"])}}
    s["master_share"] = {**s.get("master_share", {}), "dir": str(share) if share else ""}
    return s


def add_viewer(data):
    """権限の表に撮る人（この PC の名乗り）を「開発者・編集可」で足す（Python の開発用サーバーの as_role の代わり）"""
    f = data / "access_permissions.json"
    rows = json.loads(f.read_text(encoding="utf-8")) if f.exists() else []
    rows = rows["rows"] if isinstance(rows, dict) else rows
    rows.append({"id": max([r.get("id", 0) for r in rows if isinstance(r.get("id"), int)] + [0]) + 1, "ログインID": getpass.getuser(), "PC名": "",
                 "権限区分": "開発者", "マスタ編集": "編集可", "有効": "有", "備考": "開発用サーバーで撮る人", "rev": 1})
    f.write_text(json.dumps(rows, ensure_ascii=False, indent=2), encoding="utf-8")


class Window:
    """窓の開発用サーバー（標準入力が閉じたら終わる形で起こす）"""

    def __init__(self, exe, work):
        env = {**os.environ, "TPA_DASHBOARD_NOW": NOW}
        self.proc = subprocess.Popen([str(exe), str(work), "0", "--stdin"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, env=env)
        line = self.proc.stdout.readline().decode("utf-8", "replace").strip()
        if not line.startswith("LISTEN "):
            self.proc.kill()
            raise SystemExit(f"窓の開発用サーバーが待ち受けません（{line or self.proc.wait()}）")
        self.base = line.split(" ", 1)[1]
        threading.Thread(target=self.proc.stdout.read, daemon=True).start()

    def call(self, method, path, body=None):
        data = None if body is None else json.dumps(body, ensure_ascii=False).encode("utf-8")
        req = urllib.request.Request(self.base + path, data=data, method=method, headers={"Content-Type": "application/json"})
        try:
            with urllib.request.urlopen(req, timeout=120) as r:
                return json.loads(r.read() or b"null")
        except urllib.error.HTTPError as e:
            raise SystemExit(f"{method} {path}: {e.code} {e.read().decode('utf-8', 'replace')}") from None

    def stop(self):
        if self.proc.poll() is None:
            self.proc.stdin.close()
            try:
                self.proc.wait(10)
            except subprocess.TimeoutExpired:
                self.proc.kill()


def register(w, masters):
    """登録（前の Python の開発用サーバー の build と同じ中身を、窓の書く道で）"""
    w.call("POST", "/api/masters/worklog/scan")
    for name, origin, note, body in FORMATS:
        w.call("POST", "/api/masters/formats", {"name": name, "source": "work", "table": "実績", "origin": origin, "body": body, "note": note})
    templates = w.call("GET", "/api/masters/shifts")["templates"]
    w.call("POST", "/api/masters/shifts", {"name": "交替勤務(1,2,3直)", "segments": templates[1]["segments"], "note": "工場の基本"})
    w.call("POST", "/api/masters/shifts", {"name": "CR2 の 4,5直", "equipment": ["CR2"], "segments": templates[2]["segments"]})
    for g in GROUPS + (FLOW_GROUPS if os.environ.get("TPA_UI_FLOW") else []):
        w.call("POST", "/api/masters/equipgroups", g)
    for i, (name, path) in enumerate(masters.items(), 1):
        w.call("POST", "/api/sources", {"表示名": name, "場所": str(path), "役割": "マスタ", "並び": str(i)})


def serve(work, exe):
    work = Path(work)
    # 測りの場面（program/tools/dash-bench.mjs）: 設備 1 台あたりの作業実績の行と、散らす日数を環境変数で替える（既定は撮影の形）
    made = ui_scene.make(work, work_rows=int(os.environ.get("TPA_UI_WORK_ROWS", "400")), work_days=int(os.environ.get("TPA_UI_WORK_DAYS", "120")))
    if os.environ.get("TPA_UI_JSON"):          # JSON の列の展開の案を撮る形（版 3.120.0）
        add_json_columns(made["quality"])
        add_json_columns(made["wip"])          # 仕掛にも（ダッシュボードの組む所の撮る形〈仕掛区分のパネル〉が仕掛のデータを組むため）
    if os.environ.get("TPA_UI_HISTORY"):       # 過去の作業実績（版 3.137.0。長期推移・設備の実力を撮る形）
        add_work_history(made["folder"])
    if os.environ.get("TPA_UI_FLOW"):          # 工程を流れるロット（版 3.153.0。ロットの流れのガントを撮る形）
        add_work_flow(made["folder"])
    cm3 = fakes_serve.start("uicm3", str(made["wip"]))
    share_mode = os.environ.get("TPA_UI_SHARE", "")
    master_share = work / "マスタ共有"
    if share_mode in ("shared", "down"):
        master_share.mkdir()
    (work / "appsettings.json").write_text(
        json.dumps(settings_for(made, cm3["urls"]["cm3"], master_share if share_mode in ("shared", "down") else None), ensure_ascii=False, indent=2),
        encoding="utf-8")
    # 配る版の覚えの写し（ui_scene.make が Python の開発用サーバーの置き場 masters/ に置く）を窓の作業場所 local/ へ
    (work / "local").mkdir(parents=True, exist_ok=True)
    shutil.copyfile(work / "masters" / "want.json", work / "local" / "want.json")
    data = work / "base" / "data"
    add_viewer(data)
    w = Window(exe, work)
    try:
        register(w, made["masters"])
        if os.environ.get("TPA_UI_BAD_ROWS"):
            for name, rows in bad_rows().items():
                f = data / f"{name}.json"
                have = json.loads(f.read_text(encoding="utf-8")) if f.exists() else []
                have = have["rows"] if isinstance(have, dict) else have
                f.write_text(json.dumps(have + rows, ensure_ascii=False, indent=2), encoding="utf-8")
                # 共有の置き場（TPA_UI_SHARE）: Python の開発用サーバーは登録で書いたマスタだけを先に共有へ置き、ほかは読めない行を足した後の
                # 手元の物で最初の版を置いた。窓は登録の間の読みで先に置くので、登録で書かないマスタは共有と写しにも足す（同じ形にする）
                if share_mode in ("shared", "down") and name not in REGISTERED:
                    for g in (master_share / f"{name}.json", work / "local" / "master_cache" / f"{name}.json"):
                        if g.exists():
                            doc = json.loads(g.read_text(encoding="utf-8"))
                            doc["rows"] = doc["rows"] + rows
                            g.write_text(json.dumps(doc, ensure_ascii=False, indent=2), encoding="utf-8")
        if share_mode == "down":
            master_share.rename(master_share.with_name("マスタ共有_届かない"))
        ui_scene.finish(work)
        # 登録の「探す」で窓が覚えたフォルダの中身を読み直す（finish で SL3 を場面の外へ移し・HOT を古くした後の形にする。Python の開発用サーバーは
        # 登録を app で直に書いたので、窓の覚えにあたる物が無かった）
        w.call("GET", "/api/masters/worklog?fresh=1")
        print(f"LISTEN {w.base}", flush=True)
        for _ in sys.stdin:         # 標準入力が閉じるまで起こしておく
            pass
    finally:
        w.stop()
        cm3["close"]()
        # 作業フォルダの持ち主はこの台本（版 3.118.2 の作った後の採点の割れ C10）: 起こした node が SIGKILL で消えても、標準入力が閉じて
        # ここへ来るので、窓と CM3 を止めた後に消す（harness の stop・exit も消すが、node が殺されたときは走らない）
        shutil.rmtree(work, ignore_errors=True)


def main():
    if len(sys.argv) != 4 or sys.argv[1] != "serve":
        raise SystemExit(__doc__)
    fakes_serve.utf8_pipes()
    serve(sys.argv[2], sys.argv[3])


if __name__ == "__main__":
    main()

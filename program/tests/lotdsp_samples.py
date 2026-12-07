# -*- coding: utf-8 -*-
"""LotDsp の作り物の答え（版 3.117.0。標準の部品だけ。app を import しない）。

作り物の LotDsp（tests/fakes_lotdsp.py）が返す、ロット番号ごとの答えを読む係。答えは焼いた表 tests/fixtures/lotdsp_fake_tables.json に持つ
（版 3.119.0 から凍った答え: 焼き直す道具は app と一緒に消した。見本を変えるときは答えも手で直し、窓の試験 cargo test --test lotdsp_parity
で確かめる）。進度情報の画面の見本 tests/fixtures/lotdsp_progress_L7150C0.html は、窓の試験（src/lot/tests.rs）と撮る道具が直に読む。
"""
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def fake_tables():
    """作り物の API の答え（焼いた表）→ {札: {ロット番号: (状態, 本文のバイト, 待つ秒)}}"""
    t = json.loads((ROOT / "tests" / "fixtures" / "lotdsp_fake_tables.json").read_text(encoding="utf-8"))
    return {tag: {lot: (a["status"], a["text"].encode("utf-8"), a["wait"]) for lot, a in lots.items()} for tag, lots in t["tables"].items()}

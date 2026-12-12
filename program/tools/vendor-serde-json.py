"""中身（lotscope_core）が使う serde_json の写し desktop/vendor/serde_json を取る・確かめる（版 3.155.0）。

なぜ写しか: 画面の GPUI（gpui-pre 0.3.16）が serde_json の preserve_order を必ず入れ、cargo は 1 つの組み立ての中で同じ箱の
feature を合わせる。そのままでは中身の表（Map）が鍵を送った順で持つようになり、答えの字・書くファイルが変わる（全部の試験を
preserve_order ありで流すと 14 本が落ちた）。写しは包みの名だけ lotscope-serde-json に替えた別の箱なので、GPUI の feature が届かない
（program/docs/GPUI_PLAN.md）。

    python program/tools/vendor-serde-json.py --check            # 写しが SOURCE.json の指紋どおり・版が Cargo.lock の serde_json とそろう
    python program/tools/vendor-serde-json.py --check --registry # さらに、手元の cargo の控え（~/.cargo/registry）の同じ版と中身が同じ
    python program/tools/vendor-serde-json.py --take 1.0.158     # 控えの 1.0.158 から写し直す（Cargo.toml を作り、SOURCE.json を書く）

上げ方: GPUI の側の serde_json が上がると --check が「Cargo.lock の serde_json と版が違う」で落ちる（tests/test_vendor_serde_json.py）。
`cargo fetch` の後に --take で写し直し、desktop/Cargo.toml の serde_json の `version = "=…"` を同じ版にして、全部の試験を流す。
src・build.rs・LICENSE は写したまま手で直さない（指紋が変わると --check が落ちる）。標準の Python だけで動く。
"""
import argparse
import hashlib
import json
import re
import shutil
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
DESKTOP = ROOT / "desktop"
VENDOR = DESKTOP / "vendor" / "serde_json"
NAME = "lotscope-serde-json"
# 写す物（Cargo.toml は作る。README・試験・控えの lock は写さない）
COPY = ("src", "build.rs", "LICENSE-MIT", "LICENSE-APACHE")
# 指紋を見ない物（作った物・この写しの決め）
OWN = {"Cargo.toml", "rustfmt.toml", "SOURCE.json"}
HEADER = """# serde_json {v} の写し（版 3.155.0 から）。中身（lotscope_core）だけが使う。名前を替えて別の箱にし、画面の GPUI（gpui-pre 0.3.16）が
# 入れる preserve_order（表の鍵を送った順で持つ）が中身に届かないようにする（cargo は同じ箱の feature を 1 つの組み立てで合わせるため）。
# 中身は Python の前の版と字まで同じ答え・ファイルを書く作りで、表の鍵を字の順で持つことに頼っている（src/held.rs・jsontree.rs の注）。
# 中身のコードは今までどおり serde_json:: と書く（desktop/Cargo.toml が serde_json の名でこの箱を取る）。src・build.rs は写したまま手で直さない。
# このファイルと SOURCE.json は program/tools/vendor-serde-json.py --take が作る（手で直さない）。
"""


def files(base: Path) -> dict:
    """写しの中の、指紋を見るファイル（相対の道 → sha256）"""
    out = {}
    for p in sorted(base.rglob("*")):
        rel = p.relative_to(base).as_posix()
        if p.is_file() and rel not in OWN:
            out[rel] = hashlib.sha256(p.read_bytes()).hexdigest()
    return out


def registry(version: str):
    """手元の cargo の控えの serde_json-<版>（無ければ None）"""
    for d in sorted((Path.home() / ".cargo" / "registry" / "src").glob(f"*/serde_json-{version}")):
        if (d / "Cargo.toml").is_file():
            return d
    return None


def make_toml(text: str, version: str) -> str:
    """控えの Cargo.toml から、名前を替え、README・試験・試験だけの依存を外した物"""
    blocks = re.split(r"\n(?=\[)", text)
    keep = [b for b in blocks if not re.match(r"\[\[test\]\]|\[dev-dependencies", b)]
    out = "\n".join(keep)
    out = re.sub(r'^name = "serde_json"$', f'name = "{NAME}"', out, count=1, flags=re.MULTILINE)
    out = re.sub(r'^readme = .*\n', "", out, flags=re.MULTILINE)
    return HEADER.format(v=version) + out.rstrip("\n") + "\n"


def lock_versions(lock_text: str, name: str) -> list:
    return re.findall(r'^\[\[package\]\]\nname = "' + re.escape(name) + r'"\nversion = "([^"]+)"', lock_text, re.MULTILINE)


def check(desktop: Path = DESKTOP, with_registry: bool = False) -> list:
    """割れの一覧（空なら良い）"""
    vendor = desktop / "vendor" / "serde_json"
    bad = []
    src = json.loads((vendor / "SOURCE.json").read_text(encoding="utf-8"))
    v = src["version"]
    toml = (vendor / "Cargo.toml").read_text(encoding="utf-8")
    if not re.search(rf'^name = "{NAME}"$', toml, re.MULTILINE):
        bad.append(f"写しの Cargo.toml の名前が {NAME} でない（GPUI の preserve_order が中身に届く）")
    tv = re.search(r'^version = "([^"]+)"', toml, re.MULTILINE)
    if not tv or tv.group(1) != v:
        bad.append(f"写しの Cargo.toml の版 {tv and tv.group(1)} が SOURCE.json の {v} と違う")
    now = files(vendor)
    for rel in sorted(set(now) | set(src["files"])):
        if now.get(rel) != src["files"].get(rel):
            bad.append(f"写しの {rel} が取った時と違う（手で直さない。--take で写し直す）")
    lock = (desktop / "Cargo.lock").read_text(encoding="utf-8")
    if lock_versions(lock, NAME) != [v]:
        bad.append(f"Cargo.lock の {NAME} の版 {lock_versions(lock, NAME)} が写しの {v} と違う")
    real = lock_versions(lock, "serde_json")
    if any(x != v for x in real):
        bad.append(f"Cargo.lock の serde_json（GPUI の側）の版 {real} が写しの {v} と違う（直しが中身に届かない。--take {real[-1]} で写し直す）")
    dep = re.search(r'^serde_json = \{[^}]*package = "' + NAME + r'"[^}]*version = "=([^"]+)"', (desktop / "Cargo.toml").read_text(encoding="utf-8"), re.MULTILINE)
    if not dep or dep.group(1) != v:
        bad.append(f"desktop/Cargo.toml の serde_json の version が ={v} でない")
    if with_registry:
        reg = registry(v)
        if reg is None:
            bad.append(f"cargo の控えに serde_json-{v} が無い（cd desktop && cargo fetch）")
        else:
            regf = {k: h for k, h in files(reg).items() if k.split("/")[0] in COPY}
            if regf != now:
                bad.append(f"写しの中身が控えの serde_json-{v} と違う: {sorted(set(regf.items()) ^ set(now.items()))[:5]}")
            if make_toml(reg.joinpath("Cargo.toml").read_text(encoding="utf-8"), v) != toml:
                bad.append("写しの Cargo.toml が控えから作った物と違う（--take で作り直す）")
    return bad


def take(version: str) -> None:
    reg = registry(version)
    if reg is None:
        sys.exit(f"cargo の控えに serde_json-{version} がありません（cd desktop && cargo fetch してから）")
    keep = {n: (VENDOR / n).read_bytes() for n in ("rustfmt.toml",) if (VENDOR / n).exists()}
    if VENDOR.exists():
        shutil.rmtree(VENDOR)
    VENDOR.mkdir(parents=True)
    for n in COPY:
        s = reg / n
        (shutil.copytree if s.is_dir() else shutil.copy2)(s, VENDOR / n)
    for n, b in keep.items():
        (VENDOR / n).write_bytes(b)
    (VENDOR / "Cargo.toml").write_text(make_toml((reg / "Cargo.toml").read_text(encoding="utf-8"), version), encoding="utf-8", newline="\n")
    (VENDOR / "SOURCE.json").write_text(
        json.dumps({"from": f"crates.io serde_json {version}", "version": version, "files": files(VENDOR)}, ensure_ascii=False, indent=1) + "\n",
        encoding="utf-8", newline="\n")
    print(f"写しました: serde_json {version} → {VENDOR.relative_to(ROOT)}（desktop/Cargo.toml の version = \"={version}\" も直す）")


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--check", action="store_true")
    ap.add_argument("--registry", action="store_true")
    ap.add_argument("--take", metavar="版")
    a = ap.parse_args()
    if a.take:
        take(a.take)
    if a.check or not a.take:
        bad = check(with_registry=a.registry)
        for b in bad:
            print("NG", b)
        print("OK" if not bad else f"NG {len(bad)} 件")
        return 1 if bad else 0
    return 0


if __name__ == "__main__":
    sys.exit(main())

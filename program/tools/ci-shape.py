"""焼いた本を CI に似せた形で流す（版 3.116.0。採点の first_fixes 8）。app を import しない（標準の部品だけ）。

    python program/tools/ci-shape.py [記録のフォルダ] [--shape 名前,…] [--book 本,…] [--keep]

版 3.115.0 は、手元（root・リポジトリが家の外・ext4 の /tmp・手元の Python の SQLite・名前を引ける）と CI の違いで 4 回落ちた。
ここでは焼いた本の試験の実行ファイル（desktop/tests/baked/books.json の焼いた本の tests と bake_selftest）を、手元と違う形で流す:

    runner … root でない利用者（daemon。名前は runner）・家は新しい一時フォルダ・TMPDIR は別のファイル系（/dev/shm）・
              Python は /usr/bin/python3（SQLite の版が違う）・表だけの形（版 3.119.0 から。前は Python と比べる形）。流している間だけ、取り出しの program/data・program/config を
              「古い取り出し」（更新時刻を 5 日前）・「umask 002 の取り出し」（フォルダ 775・ファイル 664）の形にする（終わったら元へ戻す。
              版 3.116.0 の作った後の直し: 焼いた表が取り出してからの日数と権限に頼ると、ここで落ちる）
    nopy   … root でない利用者・リポジトリが家の下（HOME=リポジトリの 2 つ上）・TZ=Asia/Tokyo・TMPDIR は /dev/shm・TPA_NO_PYTHON=1。
              Python の呼び出しを記録し、呼ばれた台本が program/app を import しない物（独立の答え tools/*-truth.py と場面の台本）だけかを見る。
              PATH の先には偽の python（呼ぶと記録して 127 で落ちる）を置く（TPA_PYTHON を通らない呼び出しを見つける）
    nodns  … 名前を引く先に届かない名前空間（unshare -m で /etc/resolv.conf を差し替える）・TPA_NO_PYTHON=1。名前を引く場面のある本の
              試験（NODNS_TESTS）だけを流す（全部を流すと route_reach だけで 3 分かかる。名前を引かない本は nopy と同じ流しになる）

環境変数の形（版 3.117.0。採点の K4）: どの形も、手元の PC にあって CI に無い（またはその逆の）環境変数を置いて流す。プロキシ
（http_proxy・https_proxy・HTTP_PROXY・HTTPS_PROXY・ALL_PROXY は閉じた口・no_proxy は空）と TLS の信じる根の置き場（SSL_CERT_FILE は空の
ファイル・SSL_CERT_DIR は空のフォルダ）。試験は頭でこれらを外す（desktop/tests/common.rs の clean_env）ので、置いても答えは変わらない。
外し忘れた道（プロキシを見に行く・根を読めない）があれば、ここで落ちる。言葉の設定は runner が LANG=ja_JP.UTF-8、ほかは LANG=C・LC_ALL=C。
nopy は umask 077（場面のファイルを表の宣言から作るとき、権限を umask に頼らせない）で流す。

どの形も、PC の名前（ホスト名）を HOST_NAME に替えた名前空間（unshare -u）で流す（版 3.116.0 の PR #116 の CI の直し: 焼いた表に
焼いた PC の名前「vm」が入り、CI の runner の名前で bundle_parity・page_parity が落ちた。手元の 3 つの形は PC の名前が同じで見つけられなかった）。
どれも試験の実行ファイルを直に流す（--test-threads=1）。落ちた本があれば終了コード 1。root で流す（利用者を替える・名前空間を作るため）。
root でない・runuser や unshare が無い PC では、流せない形を「流せない」と書いて飛ばす。終了コード: 0 は流した形がすべて通った・
1 は落ちた形がある・3 は 1 つの形も流せなかった（「流せませんでした」。通ったことにしない）。
check-all.sh の段 ci-shape から流れる（3 のときは、まとめに「流せませんでした」と出す）。
"""
import json
import os
import re
import shutil
import stat
import subprocess
import sys
import tempfile
import time
from pathlib import Path

PROGRAM = Path(__file__).resolve().parents[1]
REPO = PROGRAM.parent
DESKTOP = REPO / "desktop"
_BOOKS_JSON = json.loads((DESKTOP / "tests" / "baked" / "books.json").read_text(encoding="utf-8"))
BOOKS = _BOOKS_JSON["books"]
PHASES = tuple(_BOOKS_JSON["bakedPhases"])        # 焼いてある版（books.json の 1 か所）
SHAPES = ("runner", "nopy", "nodns")
# 閉じた口（discard。何も聞いていない）。プロキシの環境変数に置く: 試験が頭で外し忘れた道は、ここへつなぎに行って落ちる
CLOSED_PROXY = "http://127.0.0.1:9"
# 名前を引く場面のある本の試験（nodns の形で流す）: 組む所の CM3・スケジュールの元のある設定の場面
NODNS_TESTS = ("builder_parity", "page_parity", "bundle_parity", "equipgroups_write_parity", "schedule_parity", "lotdsp_parity")
# 「古い取り出し」「umask 002 の取り出し」の形にする取り出しのフォルダ（答え合わせ役が場面へ写す元）
CHECKOUT_DIRS = ("data", "config")
OLD_DAYS = 5
# 流している間の PC の名前（ホスト名）。焼いた PC の名前と違う名前にする（CI の runner は runnervm… の名前）
HOST_NAME = "ci-shape-host"
USER = "daemon"
BAD = re.compile(r"test result: FAILED|panicked at|表が古い|焼いた表と違う|食い違い")
IMPORT_APP = re.compile(r"^\s*(?:from\s+app[\s.]|import\s+app\b)", re.M)
LOCAL_IMPORT = re.compile(r"^\s*(?:from\s+(?:tests|tools)\s+import\s+([\w, ]+)|from\s+(?:tests\.|tools\.)?(\w+)\s+import|import\s+(\w+))", re.M)


def tests_of(books):
    out = ["bake_selftest"]
    for b, v in BOOKS.items():
        if v["phase"] in PHASES and (not books or b in books):
            out += [t for t in v["tests"] if t not in out]
    return out


def test_bins(tests):
    """試験の実行ファイル（組んでから場所を聞く）→ {試験の名前: 場所}"""
    cmd = ["cargo", "test", "--locked", "--no-run", "--message-format=json"] + [x for t in tests for x in ("--test", t)]
    r = subprocess.run(cmd, cwd=DESKTOP, capture_output=True, text=True)
    if r.returncode:
        sys.exit("試験を組めません:\n" + r.stderr[-3000:])
    out = {}
    for line in r.stdout.splitlines():
        try:
            m = json.loads(line)
        except ValueError:
            continue
        if m.get("reason") == "compiler-artifact" and m.get("executable") and m["target"]["kind"] == ["test"]:
            out[m["target"]["name"]] = m["executable"]
    return out


def imports_app(path, seen=None):
    """台本と、そこから読む program/tests・program/tools の台本が program/app を import するか（するなら、その台本の名前）"""
    seen = seen if seen is not None else set()
    path = Path(path)
    if path in seen or not path.exists():
        return None
    seen.add(path)
    text = path.read_text(encoding="utf-8")
    if IMPORT_APP.search(text):
        return path.name
    for m in LOCAL_IMPORT.finditer(text):
        for name in re.split(r"[,\s]+", next(g for g in m.groups() if g)):
            for d in (PROGRAM / "tests", PROGRAM / "tools"):
                hit = imports_app(d / f"{name}.py", seen) if name else None
                if hit:
                    return hit
    return None


def script_of(args):
    """python の引数 → 流す台本（-c・-m は None）"""
    it = iter(args)
    for a in it:
        if a in ("-c", "-m"):
            return None
        if a in ("-X", "-W"):
            next(it, None)
        elif not a.startswith("-"):
            return a
    return None


def python_calls_ok(log):
    """Python 無しの形で呼ばれた Python: TPA_PYTHON を通った台本は app を import しない物だけ・PATH の python は呼ばれない → 食い違いの並び"""
    bad = []
    for line in log.read_text(encoding="utf-8").splitlines() if log.exists() else []:
        how, _, rest = line.partition("\t")
        args = rest.split("\t")
        if how == "PATH":
            bad.append(f"PATH の python が呼ばれた（TPA_PYTHON を通らない）: {' '.join(args)[:200]}")
            continue
        s = script_of(args)
        hit = imports_app(s) if s else None
        if s and Path(s).name == "fakes_serve.py" and not hit:
            # 起こしたままの相手の入口: 種類ごとの作り物（tests/fakes_<種類>.py。名前で読む）も見る
            kinds = [a for a in args if re.fullmatch(r"[a-z][a-z0-9_]*", a)]
            hit = next((h for a in kinds for h in [imports_app(Path(s).with_name(f"fakes_{a}.py"))] if h), None)
        if hit:
            bad.append(f"Python 無しの形で program/app を import する台本が呼ばれた: {s}（{hit}）")
    return bad


class OldCheckout:
    """取り出しのフォルダを、流している間だけ「古い取り出し」（更新時刻を OLD_DAYS 日前）・「umask 002 の取り出し」（775/664）の形にする。
    抜けるときに元の更新時刻と権限へ戻す"""

    def __enter__(self):
        self.saved = []
        old = time.time() - OLD_DAYS * 86400
        for d in CHECKOUT_DIRS:
            root = PROGRAM / d
            paths = [root] + [Path(dp) / n for dp, dirs, files in os.walk(root) for n in dirs + files] if root.is_dir() else []
            for p in paths:
                if p.is_symlink():
                    continue
                st = p.stat()
                self.saved.append((p, st.st_mode, st.st_atime_ns, st.st_mtime_ns))
                os.chmod(p, 0o775 if p.is_dir() else 0o664)
                os.utime(p, (old, old))
        return self

    def __exit__(self, *exc):
        for p, mode, at, mt in reversed(self.saved):
            try:
                os.chmod(p, stat.S_IMODE(mode))
                os.utime(p, ns=(at, mt))
            except OSError:
                pass
        return False


def run_shape(shape, bins, out, keep, extra=None, as_root=False):
    """形を 1 つ流す → (流した数, 落ちた試験の名前の並び, 流せなかった理由)。extra は足す環境変数、as_root は利用者を替えずに流す
    （tools/bless.py が 2 回目の焼きを runner の形で流すのに使う。版 3.117.0 の採点の K1: 名前空間の作りはここの 1 つ）"""
    if shape == "runner":
        with OldCheckout():
            return _run_shape(shape, bins, out, keep, extra, as_root)
    if shape == "nodns":
        bins = {k: v for k, v in bins.items() if k in NODNS_TESTS}
    return _run_shape(shape, bins, out, keep, extra, as_root)


def cannot_run():
    """形を流せない理由（流せるなら空）。TPA_CI_SHAPE_CANNOT=1 は流せない PC の形を試す（版 3.131.0。check-all の流せないときの続きを変異で確かめる）"""
    if os.environ.get("TPA_CI_SHAPE_CANNOT"):
        return "TPA_CI_SHAPE_CANNOT（流せない PC の形を試す）"
    if os.geteuid() != 0 or not shutil.which("runuser"):
        return "root でない・runuser が無い"
    if not shutil.which("unshare"):
        return "unshare が無い"
    return ""


def _run_shape(shape, bins, out, keep, extra=None, as_root=False):
    """→ (流した数, 落ちた試験の名前の並び, 流せなかった理由)"""
    if cannot_run():
        return 0, [], cannot_run()
    work = Path(tempfile.mkdtemp(prefix=f"ci-shape-{shape}-", dir="/dev/shm" if Path("/dev/shm").is_dir() else None))
    os.chmod(work, 0o755)
    tmp, home = work / "tmp", work / "home"
    for d in (tmp, home):
        d.mkdir()
        os.chmod(d, 0o1777)
    env = {"PATH": os.environ.get("PATH", ""), "TMPDIR": str(tmp), "USER": "runner", "LOGNAME": "runner", "PYTHONDONTWRITEBYTECODE": "1"}
    # 環境変数の形（K4）: プロキシは閉じた口・TLS の信じる根の置き場は空（試験が頭で外す。外し忘れた道はここで落ちる）
    certs, cert_dir = work / "empty-cert.pem", work / "empty-certs"
    certs.touch()
    cert_dir.mkdir()
    os.chmod(cert_dir, 0o755)
    env.update({k: CLOSED_PROXY for k in ("http_proxy", "https_proxy", "HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY")})
    env.update(no_proxy="", SSL_CERT_FILE=str(certs), SSL_CERT_DIR=str(cert_dir))
    env.update({"LANG": "ja_JP.UTF-8"} if shape == "runner" else {"LANG": "C", "LC_ALL": "C"})
    # PC の名前を替えた名前空間（unshare -u。この流しの中だけ）で流す
    setup, flags, user = f'echo {HOST_NAME} > /proc/sys/kernel/hostname', "-u", USER
    log = work / "python-calls.log"
    if shape == "runner":
        env.update(HOME=str(home), TPA_PYTHON="/usr/bin/python3" if Path("/usr/bin/python3").exists() else sys.executable)
    else:
        # Python の呼び出しを記録する（TPA_PYTHON は記録してから本物へ。PATH の python は記録して 127）
        real = shutil.which("python3") or sys.executable
        fake = work / "bin"
        fake.mkdir()
        rec = work / "pyrec"
        rec.write_text(f'#!/bin/sh\n{{ printf "TPA"; for a in "$@"; do printf "\\t%s" "$a"; done; echo; }} >> "{log}"\nexec "{real}" "$@"\n')
        for name in ("python", "python3"):
            (fake / name).write_text(f'#!/bin/sh\n{{ printf "PATH"; for a in "$@"; do printf "\\t%s" "$a"; done; echo; }} >> "{log}"\nexit 127\n')
        for f in (rec, fake / "python", fake / "python3"):
            f.chmod(f.stat().st_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)
        log.touch()
        log.chmod(0o666)
        env.update(TPA_NO_PYTHON="1", TPA_PYTHON=str(rec), PATH=f"{fake}:{env['PATH']}")
        if shape == "nopy":
            # リポジトリが家の下にある PC（CI の /home/runner/work/…）と、時差のある PC
            env.update(HOME=str(REPO.parent.parent), TZ="Asia/Tokyo")
        else:
            env.update(HOME=str(home))
            dead = work / "resolv.conf"
            dead.write_text("nameserver 192.0.2.1\noptions timeout:1 attempts:1\n")
            setup, flags, user = f'{setup} && mount --bind "{dead}" /etc/resolv.conf', "-um", None
    env.update(extra or {})
    if as_root:
        # 利用者を替えない（bless の 2 回目の焼き: 表の本の答えは root で焼く。root でない利用者の歩は bless.py --user）
        user = None
        env.update(USER="root", LOGNAME="root")
    # nopy は umask 077 で流す（表の宣言から作る場面の権限を、流す PC の umask に頼らせない）
    mask = "umask 077 && " if shape == "nopy" else ""
    pre = ["unshare", flags, "sh", "-c", f'{setup} && exec "$@"', "sh"]
    failed, ran = [], 0
    for name, exe in bins.items():
        cmd = ["env", "-i"] + [f"{k}={v}" for k, v in env.items()] + ["sh", "-c", f'{mask}exec "$@"', "sh", exe, "--test-threads=1"]
        if user:
            cmd = ["runuser", "-u", user, "--"] + cmd
        t0 = time.time()
        r = subprocess.run(pre + cmd, cwd=DESKTOP, capture_output=True, text=True, encoding="utf-8", errors="replace")
        ran += 1
        text = r.stdout + r.stderr
        (out / f"{shape}-{name}.log").write_text(text, encoding="utf-8")
        ok = r.returncode == 0 and "test result: ok" in text and not re.search(r"test result: FAILED|panicked at", text)
        print(f"  [{shape}] {'ok' if ok else 'NG'} {name}（{time.time() - t0:.0f} 秒）", flush=True)
        if not ok:
            failed.append(name)
            for line in [x for x in text.splitlines() if BAD.search(x)][:6]:
                print("      " + line[:260])
    if shape != "runner":
        calls = python_calls_ok(log)
        shutil.copyfile(log, out / f"{shape}-python-calls.log")
        for c in calls:
            print(f"  [{shape}] NG {c}")
        if calls:
            failed.append("python-calls")
    if not keep:
        subprocess.run(["chmod", "-R", "u+rwx", str(work)], capture_output=True)
        shutil.rmtree(work, ignore_errors=True)
    return ran, failed, ""


def main():
    args = sys.argv[1:]

    def opt(name):
        return [x for x in args[args.index(name) + 1].split(",") if x] if name in args else []
    rest = [a for i, a in enumerate(args) if not a.startswith("--") and (i == 0 or args[i - 1] not in ("--shape", "--book"))]
    out = Path(rest[0]) if rest else Path(tempfile.mkdtemp(prefix="ci-shape-log-"))
    out.mkdir(parents=True, exist_ok=True)
    shapes = opt("--shape") or list(SHAPES)
    unknown = [s for s in shapes if s not in SHAPES]
    if unknown:
        sys.exit(f"知らない形: {unknown}（{', '.join(SHAPES)}）")
    bins = test_bins(tests_of(opt("--book")))
    print(f"焼いた本の試験 {len(bins)} 本を CI に似せた形で流します（記録 {out}）", flush=True)
    rc, done, skipped = 0, 0, []
    for s in shapes:
        ran, failed, why = run_shape(s, bins, out, "--keep" in args)
        if why:
            print(f"[{s}] 流せない（{why}）")
            skipped.append(s)
            continue
        done += 1
        print(f"[{s}] 流した {ran} 本・落ちた {len(failed)} 本" + (f": {' '.join(failed)}" if failed else ""), flush=True)
        rc |= bool(failed)
    if not done:
        # 1 つの形も流せなかった: 通ったことにしない（版 3.116.0 の作った後の直し: 前は「すべて通りました」・終了コード 0 だった）
        print("ci-shape: 流せませんでした（root で流してください。CI に似せた形の確かめはしていません）")
        sys.exit(3)
    print("ci-shape: " + ("落ちた形があります" if rc else "流した形はすべて通りました")
          + (f"（流せなかった形: {' '.join(skipped)}）" if skipped else ""))
    sys.exit(rc)


if __name__ == "__main__":
    main()

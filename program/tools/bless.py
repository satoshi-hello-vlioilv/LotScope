"""窓が自分の答えを焼く（bless。版 3.115.0。Rust 化の段 ③ の 4 つ目・案 G の 1 版目）。app を import しない（標準の部品だけ）。

    （版 3.119.0〈段 ⑤〉で答え合わせ役〈Python の道〉を消したので、Python と比べて焼く形・root でない利用者で焼く形・凍らせた写しを相手にする形は外した。
      焼き直すのは --scope だけ。元のコメントだけを直したときは --re-source）
    python tools/bless.py --stats [--base 版] … 本ごとの表の大きさ（UTF-8 のバイト）・歩・葉・そろえた印（@T・@URL・@WORK など）の数を出す
                                            （--base は git の版〈例 origin/main〉。前の表から増えた分も出す。PR の説明に貼る）
    python tools/bless.py --no-python 本 …｜--all … 表だけの形で流す（表の宣言から場面を作り、焼いた答えとだけ比べる。--no-python は前の書き方のまま受ける）
    python tools/bless.py --re-source 本 …｜--all … 答えを替えずに、表の元の指紋（sources）だけを今の元で書き直す（版 3.119.0。書いた後に表だけの形の試験で確かめる）
    python tools/bless.py --check         … cargo を流さずに、焼いた表の形と、焼いた時の元（場面の台本・作り物など）の指紋が今の元と同じかを見る（古さを止める。
                                            tests/test_baked_tables.py からも流れる）。焼いた PC の指紋（名乗りの欄の PC の名前・名前を書く欄の利用者の名前・
                                            一時フォルダ・ポート・ファイルID）も見る。違えば終了コード 1
    python tools/bless.py --measured フォルダ … [--json] … Windows の測るだけの仕事（.github/workflows/desktop.yml の TPA_MEASURE）が残した記録を読み、
                                            本ごとに「焼いた表（posix）と違う歩」の数と、違う葉の鍵・見本を出す（落とさない。終了コード 0）。
                                            フォルダは流した形ごと（記録の form。今の形は表だけの形 table だけ。form の無い前の版の記録は別の行）で出す。
                                            --json は記録そのものを 1 表 1 行（「measure-json| 」で始まる行）でも出す（成果物を取れないときは仕事の記録から読む）。
                                            焼いた表の一覧と比べ、形ごとに「記録の無い表 n（名前）」も出す（--skip-test 試験,… で流さなかった試験だけが焼く表は除く）
    python tools/bless.py --from-log 記録 出力フォルダ … 仕事の記録（--json の行）から測りの記録を <出力フォルダ>/<形>/<表>.json に戻す（読めなかった行の数も言う）
    python tools/bless.py --no-python --all --skip-test 試験,… … Python 無しの形で流すが、名前を挙げた試験は流さない（Windows の測り: route_reach は長い）
    python tools/bless.py --scope 道の型 本 … … 範囲を宣言して焼き直す（TPA_BLESS=道の型）。範囲の外が変わったら書かない（範囲の外の答えは、許す幅の内なら前の答えのまま書く）
    python tools/bless.py --nonbook-args … … 焼いた本の試験でない窓の試験を流す cargo test の引数（--lib --bins --test …。版 3.118.0。Windows の CI）
    python tools/bless.py --no-python --all --windows table|measure … … Windows の表だけの形で、books.json の windows の札が table の本だけ・
                                            measure の本だけを流す（版 3.117.3。desktop.yml は table の本を落とす段・measure の本を測るだけの段に分ける）
    python tools/bless.py --no-python --all --windows table --as-windows … … Linux の上で Windows の形（TPA_BAKE_OS=nt）で札が table の本を流す
                                            （nt の表の読み方・札・作れない物の数え方を Windows の CI の前に通す。版 3.117.3。check-all の段 nt-shape）
    python tools/bless.py --take-nt 記録か測りのフォルダ … … Windows の表だけの形の測りの記録（仕事の記録の「measure-z| 」の行か、成果物の
                                            フォルダ）から、Windows の上書きの表 desktop/tests/baked/nt/<表>.json（posix と違う歩の Windows の答え・上書きした
                                            posix の答えの指紋・Windows では流さない歩・Windows で作れない場面の物）を書く（版 3.117.3）。記録は今の表
                                            （と今の nt の表）で取った物だけを取り込む（指紋で見る）。本の表のどれもが終わりまで流れた記録を取り込めた本は、
                                            books.json の windows の札を table にする（次の Windows の CI から表と比べて落とす）

Windows の焼いた表（nt）の取り直し（版 3.147.0 に、消した移行の設計書から移した）:

焼いた表（desktop/tests/baked/<表>.json）は Linux（posix）の窓の答え。Windows で答えが違う歩だけを desktop/tests/baked/nt/<表>.json に持つ:
answers（posix と違う歩の Windows の答え）・posix（上書きした posix の答えの指紋。今の posix の答えと違えば --check が古いと言う）・
skip（Windows では流さない歩）・unmade（Windows で作れない場面の物）。読む所は desktop/tests/common/bake.rs の table_answer の 1 か所、
書く所は --take-nt の 1 か所。本ごとの札（books.json の windows）: table は Windows の表だけの形でも比べて落とす本・measure は測るだけの本。
取り直しは CI を 2 回に分ける:
  1. その版の PR の Windows の CI（1 回目）: 札が table の本は表と比べて落とす。measure の本は表だけの形で流して測り、記録（TPA_MEASURE の
     <表>.json）に違う歩の Windows の答え got・答えない歩・作れない場面の物 unmade・比べた表と nt の表の指紋 tableSha・ntSha を書く。仕事の終わりの段
     （--emit）が記録を zlib・base64 にして 2,000 字ずつの行「measure-z| 表|形 i/n …」で仕事の記録に出す（成果物の置き場に届かなくても取り込める）。
  2. その仕事（windows-test）の記録を取り、--take-nt 記録（--from-log で記録の行から）を流す: 今の表・今の nt の表で取った・終わりまで流れた・
     場面を作れた記録だけを nt の表に取り込み（posix と同じ答えは上書きしない・流さない歩の上書きは外す）、本の表のどれもが取り込めた本の札を
     table にする。最後に --check を流す。
  3. 取り込んだ物をコミットして push（2 回目）: その本も Windows で比べて落とす。
- 取り込めない記録（終わりまで流れなかった・場面を作れなかった・別の表で取った）は理由を出して札は measure のまま（直して 1 から）。
- nt の表に Windows の runner の字（利用者のフォルダ・8.3 の RUNNER~1・一時フォルダ・作業フォルダ da-）が残れば --check が落とす（WIN_MARKS・pc_marks）。
- posix の表を焼き直して上書きした歩の posix の答えが変わると、--check が指紋で古いと言う（Windows の記録を取り直す）。上書きしていない歩だけが
  変わったときは言わない。その歩の Windows の答えが posix と違えば、札が table の本なら Windows の CI が落として知らせる（札を measure に戻して取り直す）。
- 手元の Linux で Windows の形を先に見るのは check-all.sh の段 nt-shape（TPA_BAKE_OS=nt。札が table の本を nt の表と Windows の読み方で）。

焼いた表は desktop/tests/baked/<本>.json。焼くのは窓の試験（desktop/tests/common/bake.rs）で、この道具はそれを流して確かめるだけ。
独立の答え（tools/*-truth.py）と人が書いた事例の表（tests/fixtures/*_cases.json）は書き換えない（第 2 の線）。
"""
import hashlib
import json
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

PROGRAM = Path(__file__).resolve().parents[1]
DESKTOP = PROGRAM.parent / "desktop"
BAKED = DESKTOP / "tests" / "baked"
_BOOKS_JSON = json.loads((BAKED / "books.json").read_text(encoding="utf-8"))
BOOKS = _BOOKS_JSON["books"]
# 焼いてある本の phase（books.json の bakedPhases。3.115.0 の 21 本・3.116.0 の 7 本・3.117.0 の本）。それより先の版（3.117.1・3.117.2）は、
# まだ焼いていない本。並びは books.json の 1 か所（ci-shape.py・tests/test_baked_tables.py も読む）
PHASES = tuple(_BOOKS_JSON["bakedPhases"])
# 表の大きさの上限（UTF-8 のバイト。版 3.116.0 の採点の first_fixes 3）: 本ごと（books.json の maxMB。無ければ 1.5 MB）と全部の計
MAX_MB = 1.5
MAX_TOTAL_MB = 40.0
# そろえた印（desktop/tests/common/bake.rs の settle が答えに置く字）。本ごとに数えて、そろえすぎを数で見せる（first_fixes 12）
STAMPS = ("@T(", "@URL", "@MS", "@WORK", "@REPO", "@HOME", "@USER", "@HELD:", "@VERSION", "@BUILD", "@HOST", "@DAY", "@ABOVE", "@PID", "@FID(")
STAMP_SHARE = 0.2      # 印のある葉が答えの葉のこの割合を超える本は知らせる（守りが薄い表）
# 場面のファイルの更新時刻「今からのずれ」がこれより大きい物は知らせる（ms。版 3.116.0 の作った後の直し）: 答え合わせ役が作ったファイルは
# 焼いた時の今（ずれは数秒）。大きいずれは、取り出しのファイルの時刻をそのまま写した（＝取り出してからの日数に頼る表）か、場面が
# わざと置いた時刻（books.json の sceneTimesWhy に理由を書いた本は知らせない）
NOW_OFFSET_MS = 10 * 60 * 1000
NOW_RE = re.compile(r"@NOW\((-?\d+)ms\)")


def baked(book):
    return BOOKS[book]["phase"] in PHASES


MARKS = ("@same", "@rep", "@lit")


def unpack(v, parts):
    """詰めた形を開く（desktop/tests/common/bake.rs の unpack と同じ: 参照 @same・繰り返しの字 @rep・印と同じ形の表 @lit）"""
    if isinstance(v, list):
        return [unpack(x, parts) for x in v]
    if isinstance(v, dict):
        if len(v) == 1 and next(iter(v)) in MARKS:
            k, x = next(iter(v.items()))
            if k == "@same":
                if x not in parts:
                    raise KeyError(f"詰めた表の参照 {x} の中身が parts にありません")
                return unpack(parts[x], parts)
            if k == "@rep":
                return "".join(s if isinstance(s, str) else s[0] * s[1] for s in x)
            return {kk: unpack(y, parts) for kk, y in x.items()}
        return {k: unpack(x, parts) for k, x in v.items()}
    return v


def unpack_table(t):
    """表を開いた形に（parts を外す。詰めていない表はそのまま）"""
    if "parts" not in t:
        return t
    parts = t["parts"]
    return {k: (unpack(v, parts) if k in ("oracle", "scene", "answers", "variants") else v) for k, v in t.items() if k != "parts"}


def leaves(v):
    if isinstance(v, dict):
        for x in v.values():
            yield from leaves(x)
    elif isinstance(v, list):
        for x in v:
            yield from leaves(x)
    else:
        yield v


_TABLES = {}


def _unpacked(raw):
    """表の字（UTF-8 のバイト）→ 開いた表。中身の指紋で 1 つの覚えに持つ（同じ表を字からとファイルからの 2 重に持たない）。
    版 3.147.0: 焼いた表の試験は同じ表を何度も開いていた（焼いた PC の印の確かめが名前ごとに 4 回・数の試験が試験ごと）。覚えると
    試験の組が 約 34 秒 → 約 22 秒。2 重に持っていた前の形は試験の最大メモリが 約 0.85 GB、1 つにして 約 0.33 GB。試験の組の終わりに forget() で手放す"""
    key = hashlib.blake2b(raw, digest_size=16).digest()
    if key not in _TABLES:
        _TABLES[key] = unpack_table(json.loads(raw))
    return _TABLES[key]


def forget():
    """覚えた表を手放す（試験の組の終わり〈tearDownClass〉に呼ぶ）"""
    _TABLES.clear()


def unpacked_text(text):
    """表の字 → 開いた表（覚えは _unpacked）。読むだけに使う（書き換えない）"""
    return _unpacked(text.encode("utf-8"))


def opened(path):
    """表のファイル →（バイトの数, 開いた表）（覚えは _unpacked）。読むだけに使う（書き換えない）"""
    raw = Path(path).read_bytes()
    return len(raw), _unpacked(raw)


def stats_of(path):
    """表 1 つの数: 大きさ（UTF-8 のバイト）・歩・答えの葉・印のある葉・印ごとの数"""
    size, t = opened(path)
    n = stamped = 0
    by = {}
    for x in leaves(t.get("answers", {})):
        n += 1
        if isinstance(x, str) and "@" in x:
            hit = [s for s in STAMPS if s in x]
            stamped += bool(hit)
            for s in hit:
                by[s] = by.get(s, 0) + x.count(s)
    return {"bytes": size, "steps": len(t.get("answers", {})), "leaves": n, "stamped": stamped, "stamps": by}


def sources_of(book):
    """焼いた時の元の指紋（desktop/tests/common/bake.rs の sources_of と同じ: \\r を除いた sha256 の頭 16 字）"""
    out = {}
    for rel in BOOKS[book]["sources"]:
        b = (PROGRAM / rel).read_bytes().replace(b"\r", b"") if (PROGRAM / rel).exists() else b""
        out[rel] = hashlib.sha256(b).hexdigest()[:16]
    return out


def tables(baked=None):
    """tests/baked の焼いた表（books.json・settle.json の外の *.json）→ {表のファイルの名前: 本}。本は名前の頭（本.部分）"""
    baked = baked or BAKED
    return {p.stem: p.stem.split(".")[0] for p in sorted(baked.glob("*.json")) if p.name not in ("books.json", "settle.json")}


def files_of(book, baked=None):
    """本の表のファイル（本.json と、部分の 本.部分.json）"""
    return [(baked or BAKED) / f"{name}.json" for name, b in tables(baked).items() if b == book]


DATE = re.compile(r"(?<!\d)(\d{4})-(\d{2})-(\d{2})(?!\d)")


def near_dates(book, days=3):
    """答え合わせ役の元に書いた固定の日付のうち、今日から days 日の内の物（焼くと「今に近い時刻」と読まれ、日がたつと表が古くなる時限の爆弾）"""
    import datetime as dt
    today = dt.date.today()
    out = []
    for rel in BOOKS[book]["sources"]:
        p = PROGRAM / rel
        for m in DATE.finditer(p.read_text(encoding="utf-8")) if p.exists() else []:
            try:
                d = dt.date(int(m[1]), int(m[2]), int(m[3]))
            except ValueError:
                continue
            if abs((d - today).days) <= days:
                out.append(f"{rel}: {m[0]}")
    return out


def local_paths():
    """焼いた PC ごとに違う道（リポジトリの根・家・cargo の作業フォルダ）。焼いた表に字のまま残っていてはいけない（版 3.115.0 の 2 回目の直し:
    手元〈家の外〉で焼いた表の program の道が、リポジトリが家の下にある CI で食い違った）"""
    out = [("リポジトリの根", str(PROGRAM.parent.resolve()))]
    home = os.environ.get("HOME", "")
    if len(home.rstrip("/")) > 1:
        out.append(("家", home.rstrip("/")))
    target = os.environ.get("CARGO_TARGET_DIR") or str(DESKTOP / "target")
    out.append(("cargo の作業フォルダ", str(Path(target).resolve())))
    return out


# PC の名前を引く係（DNS）の様子で変わる言葉。焼いた表の答えに残っていてはいけない（版 3.115.0 の PR #115 の CI の直し: builder の場面が
# 既定の社内の名前のまま CM3 を引きに行き、手元は「Name or service not known」、CI は「Temporary failure in name resolution」で食い違った。
# 場面は本物の名前を引かない形〈この PC の中の閉じた口〉にする。引けない名前の言葉そのものを突き合わせる本は、焼く前に決めを足す）
RESOLVER_WORDS = ("Name or service not known", "Temporary failure in name resolution", "No address associated with hostname",
                  "getaddrinfo failed", "nodename nor servname provided")


# 焼いた PC の指紋（版 3.117.0。採点の K2・first_fixes 8。測りで実際に表に残りかけた 4 種）。焼いた表に字のまま残っていてはいけない:
# - この PC の名前（ホスト名）: 名乗りを決めていない場面の pc は @HOST にそろえる（PR #116 は表に手元の「vm」が入り、CI の runner の名前で落ちた）
# - 一時フォルダの下の作業フォルダ（試験の da-名前-番号・開発用サーバーの tpa-ui-*・tpa-ops-*）: 作業フォルダは @WORK、場面は作業フォルダの下に作る
# - 流すたびに変わるポート（作り物のサーバーの 127.0.0.1:番号）: 名前つきの @URL(名前) にそろえる。場面が決めた閉じた口（:1 など 4 桁に
#   届かない番号）はそのまま
# - ファイルID（装置:inode）: @FID(場面の道) にそろえる
# 名前と一時フォルダは「今の PC」の値なので、焼いた PC で流したとき（焼いた直後の bless と、手元の py-tests）に効く。ポートとファイルID は字の形
PC_PORT = re.compile(r"(?:127\.0\.0\.1|localhost):(\d{4,5})(?!\d)")
PC_FID = re.compile(r"(?<![\d:.T\- /])(\d{2,6}):(\d{3,})(?![\d:.])")
PC_TMP = r"/(?:da|tpa|ci-shape|bless)-[A-Za-z0-9_.-]+"


# 名乗りの欄（版 3.117.0 の作った後の直し・割れ 1）: この PC の名前を探すのは、窓が名乗りに書く所だけ（表の「pc」の欄・名乗りの鍵
# 「端末@利用者」の頭・書いた人の言葉「PC 名前 が」）。前は表の字の全部から探し、localhost・desktop・root・PC-1 など場面の言葉と重なる
# 名前の PC では、どの表にも「指紋が残っている」と言った
PC_FIELDS = (r'"pc"\s*:\s*"{h}"', r'"key"\s*:\s*"{h}@', r'PC {h} ?が')
# 利用者の名前を書く欄（desktop/tests/baked/settle.json の nameKeys。割れ 2）: 焼いた利用者の名前が @USER でなく字のまま残っていてはいけない
NAME_KEYS = tuple(json.loads((BAKED / "settle.json").read_text(encoding="utf-8")).get("nameKeys", ()))


def os_user():
    """この PC の利用者の名前（desktop/tests/common/bake.rs の os_user と同じ順: LOGNAME・USER・LNAME・USERNAME・pwd）"""
    import getpass
    try:
        return getpass.getuser()
    except Exception:
        return ""


def spoken(text, book=None):
    """場面が決めた名前の言葉: 表の問い合わせ（oracle）と場面（scene）の字と、本の元（答え合わせ役など）の字。そこに出る名前は、
    答え合わせ役が場面に決めた名前（焼いた PC の指紋ではない）"""
    try:
        t = unpacked_text(text)
        asked = json.dumps([t.get("oracle"), t.get("scene")], ensure_ascii=False) if isinstance(t, dict) else ""
    except (ValueError, KeyError, TypeError, AttributeError):
        asked = ""
    src = ""
    for rel in BOOKS.get(book, {}).get("sources", []) if book else []:
        f = PROGRAM / rel
        src += f.read_text(encoding="utf-8", errors="replace") + "\n" if f.exists() else ""
    return asked, src


def pc_marks(text, host=None, tmp=None, user=None, book=None):
    """表の字（ファイルの中身）に残った焼いた PC の指紋 → [(種類, 見本)]。host・tmp・user は試験が決める（無ければこの PC の名前・一時フォルダ・利用者）。
    名前（PC の名前・利用者）は名乗りの欄だけを見て、場面が決めた名前（問い合わせと場面の字に出る・本の元に字〈"名前"〉で書いてある）は飛ばす
    （版 3.117.0 の作った後の直し・割れ 1・2）。book は表の本（check が渡す）"""
    import socket
    host = socket.gethostname() if host is None else host
    user = os_user() if user is None else user
    tmps = {"/tmp", "/dev/shm", "/var/tmp", (tempfile.gettempdir() if tmp is None else tmp).rstrip("/")}
    out = []
    said = []

    def hit(why, m):
        out.append((why, text[max(0, m.start() - 40):m.end() + 20].replace("\n", " ")))

    def named(pats, name):
        h = re.escape(json.dumps(name)[1:-1])
        m = next((m for pat in pats for m in [re.search(pat.format(h=h), text)] if m), None)
        if not m:
            return None
        if not said:
            said.extend(spoken(text, book))
        asked, src = said
        if re.search(r"(?<![A-Za-z0-9_.-])" + h + r"(?![A-Za-z0-9_.-])", asked) or re.search(r"([\"'])" + re.escape(name) + r"\1", src):
            return None
        return m
    if len(host) >= 2:
        m = named(PC_FIELDS, host)
        if m:
            hit(f"この PC の名前（{host}。@HOST にそろえるか、場面で identity.pc_name を決める）", m)
    if user and user != "@USER":
        m = named(tuple(r'"' + re.escape(k) + r'"\s*:\s*"{h}"' for k in NAME_KEYS), user)
        if m:
            hit(f"焼いた利用者の名前（{user}。名前を書く欄 nameKeys は @USER にそろえる。root でない利用者で流すと違う）", m)
    m = re.search("(?:" + "|".join(re.escape(json.dumps(t)[1:-1]) for t in sorted(tmps) if t) + ")" + PC_TMP, text)
    if m:
        hit("一時フォルダの下の作業フォルダ（@WORK にそろえるか、場面を作業フォルダの下に作る）", m)
    m = PC_PORT.search(text)
    if m:
        hit("流すたびに変わるポート（作り物のサーバーは名前つきの @URL(名前) にそろえる）", m)
    m = PC_FID.search(text)
    if m:
        hit("ファイルID（装置:inode。@FID(場面の道) にそろえる）", m)
    return out


def check(baked=None, only=None):
    """→ 食い違いの言葉の並び（空なら古くない）。tests/baked の表を全部（部分の表も）確かめる（版 3.115.0 の作った後の直し: 前は 本.json だけを見た）。
    only（本の名前の集まり。版 3.131.0。採点「整理の 3 回目」の first_fixes 8）: その本の表（部分の表も全部）と nt の表だけを確かめる（試験の変異で
    1 本だけを壊したとき、36 MB の全部を読み直さない）。知らない本の表はいつも見る。全部の表の計の大きさは only の無いときだけ見る"""
    bad = []
    size = {}
    tabs = tables(baked)
    for name, book in tabs.items():
        if book not in BOOKS:
            bad.append(f"{name}: 知らない本の表（books.json に無い）")
            continue
        if only is not None and book not in only:
            continue
        if BOOKS[book]["phase"] not in PHASES:
            bad.append(f"{name}: 焼く版でない本（phase {BOOKS[book]['phase']}）に表がある")
            continue
        text = ((baked or BAKED) / f"{name}.json").read_text(encoding="utf-8")
        size[book] = size.get(book, 0) + len(text.encode("utf-8"))
        for why, path in local_paths():
            if re.search(re.escape(json.dumps(path)[1:-1]) + r"(?=[/\\\\\"]|$)", text):
                bad.append(f"{name}: 焼いた PC の{why}（{path}）が字のまま残っている（@REPO・@WORK・@HOME にそろえて焼き直す）")
        for why, sample in pc_marks(text, book=book):
            bad.append(f"{name}: 焼いた PC の指紋が表に残っている: {why} …{sample}…")
        for w in RESOLVER_WORDS:
            if w in text:
                bad.append(f"{name}: PC の名前を引く係の様子で変わる言葉（{w}）が表にある（場面が本物の名前を引いている。引かない形にして焼き直す）")
        try:
            t = unpacked_text(text)
        except KeyError as e:
            bad.append(f"{name}: {e.args[0]}")
            continue
        for k in ("book", "os", "oracle", "scene", "answers", "routes", "sources"):
            if k not in t:
                bad.append(f"{name}: 表に {k} がありません")
        if t.get("book") != book or t.get("file", name) != name:
            bad.append(f"{name}: 表の本の名前が {t.get('book')}・{t.get('file')}")
        now = sources_of(book)
        for rel, h in now.items():
            if t.get("sources", {}).get(rel) != h:
                bad.append(f"{name}: 元 {rel} が焼いた時と違う（表が古い。答えが同じ直しなら python tools/bless.py --re-source {book}、答えが変わるなら --scope 道の型 {book} で焼き直す）")
        for rel in set(t.get("sources", {})) - set(now):
            bad.append(f"{name}: 表に知らない元 {rel}")
        scene = t.get("scene", {})
        for k in ("files", "dirs", "links", "blobs"):
            if not isinstance(scene.get(k), dict):
                bad.append(f"{name}: 場面の宣言に {k} がありません")
        for rel, e in scene.get("files", {}).items():
            if not e.get("fifo") and not e.get("made") and e.get("blob") not in scene.get("blobs", {}):
                bad.append(f"{name}: 場面のファイル {rel} の中身が無い")
        for k, where, n in outside_listings(t.get("answers") or {}):
            bad.append(f"{name}: 歩 {k} の答えが場面の外の本物の道 {where} の中身 {n} 件を持つ（流す PC で決まる。流さない歩にして焼き直す）")
        if not isinstance(t.get("answers"), dict) or set(t.get("answers", {})) != set(t.get("routes", {})):
            bad.append(f"{name}: 答えと道の型の鍵が合わない")
        elif not t["answers"] and not name.endswith(".shared"):
            bad.append(f"{name}: 答えが 1 つもありません")
    for book, b in sorted(BOOKS.items()):
        if only is not None and book not in only:
            continue
        if b["phase"] in PHASES and book not in tabs.values():
            bad.append(f"{book}: 焼いた表がありません（python tools/bless.py --scope all {book} で焼く）")
        if b["phase"] in PHASES and b.get("windows") not in WINDOWS:
            bad.append(f"{book}: books.json の windows の札が {b.get('windows')!r}（table か measure）")
    # Windows の上書きの表（版 3.117.3）: 形・上書きの元の posix の答えの指紋。大きさは本の表に足して上限を見る
    nt_bad, nt_size = check_nt(baked, only)
    bad += nt_bad
    for book, n in nt_size.items():
        size[book] = size.get(book, 0) + n
    # 大きさの上限（UTF-8 のバイト）: 本ごと・全部の計。越えたら、場面と事例を減らすか、books.json の maxMB を理由つきで上げる
    for book, n in sorted(size.items()):
        cap = BOOKS[book].get("maxMB", MAX_MB)
        if n > cap * 1e6:
            bad.append(f"{book}: 表が大きい（{n / 1e6:.2f} MB > 上限 {cap} MB）")
    if only is None and sum(size.values()) > MAX_TOTAL_MB * 1e6:
        bad.append(f"焼いた表の計が大きい（{sum(size.values()) / 1e6:.1f} MB > 上限 {MAX_TOTAL_MB} MB）")
    return bad


def measure_books(books_json=None):
    """札が measure の本（Windows の表だけの形でまだ比べていない本。版 3.117.3 の作った後の直し・割れ 3）。books.json はいつも読み直す
    （--take-nt が札を替えた後も今の札で数える）"""
    data = json.loads(Path(books_json or BAKED / "books.json").read_text(encoding="utf-8"))["books"]
    return sorted(b for b, v in data.items() if v["phase"] in PHASES and v.get("windows") != "table")


def windows_notice(books_json=None):
    """Windows の札の知らせ（落とさない。表ごとの知らせ notices とは別の欄）: 札が measure の本の数と名前（無ければ None）"""
    left = measure_books(books_json)
    if not left:
        return None
    return f"札が measure の本 {len(left)}（Windows の表だけの形でまだ比べていない。段 ④ の入口の条件 2 は 0 になるまで満たしていない）: " + " ".join(left)


def notices(baked=None):
    """知らせ（落とさない）: 表ごとの知らせ（表の名前: …）。印のある葉が答えの葉の STAMP_SHARE を超える本（そろえすぎで守りが薄い表）など"""
    out = []
    for name, book in tables(baked).items():
        t = opened((baked or BAKED) / f"{name}.json")[1]
        far = [rel for rel, e in t.get("scene", {}).get("files", {}).items()
               if (m := NOW_RE.fullmatch(str(e.get("mtime", "")))) and abs(int(m[1])) > NOW_OFFSET_MS]
        if far and not BOOKS.get(book, {}).get("sceneTimesWhy"):
            out.append(f"{name}: 場面のファイル {len(far)} 個の更新時刻が今から 10 分より離れている（例 {far[0]}）。取り出しのファイルの時刻を"
                       "写していないか（tests/scene_files.py を通して写す）。場面がわざと置いた時刻なら books.json の sceneTimesWhy に理由を書く")
    for name in tables(baked):
        s = stats_of((baked or BAKED) / f"{name}.json")
        if s["leaves"] and s["stamped"] > STAMP_SHARE * s["leaves"]:
            out.append(f"{name}: そろえた印のある葉が {s['stamped']}/{s['leaves']}（{STAMP_SHARE:.0%} を超える。守りが薄い）")
    return out


def stats(base=None):
    """本ごとの表の大きさ・歩・葉・印の数（--base の版の表から増えた分も）"""
    rows, total, total0 = [], 0, 0
    for name in tables():
        s = stats_of(BAKED / f"{name}.json")
        old = None
        if base:
            r = subprocess.run(["git", "show", f"{base}:desktop/tests/baked/{name}.json"], cwd=PROGRAM.parent, capture_output=True)
            old = len(r.stdout) if r.returncode == 0 else 0
            total0 += old
        total += s["bytes"]
        marks = " ".join(f"{k}{v}" for k, v in sorted(s["stamps"].items()))
        grew = "" if old is None else f" 前 {old / 1e6:.2f} MB（{(s['bytes'] - old) / 1e6:+.2f}）"
        rows.append(f"{name}: {s['bytes'] / 1e6:.2f} MB{grew}・歩 {s['steps']}・葉 {s['leaves']}・印のある葉 {s['stamped']}（{marks or '無し'}）")
    print("\n".join(rows))
    print(f"計 {total / 1e6:.2f} MB" + (f"（前 {total0 / 1e6:.2f} MB）" if base else "") + f"・{len(rows)} ファイル")


def tests_of(books):
    out = []
    for b in books:
        for t in BOOKS[b]["tests"]:
            if t not in out:
                out.append(t)
    return out


def nonbook_args():
    """焼いた本の試験でない窓の試験を流す cargo test の引数（版 3.118.0。Windows の CI が表だけの形で、札が measure の本を
    落とさずにほかの試験を流すため: --lib --bins と、本の試験でない desktop/tests/*.rs の --test）"""
    books = set(tests_of(BOOKS))
    rest = sorted(p.stem for p in (DESKTOP / "tests").glob("*.rs") if p.stem not in books)
    return ["--lib", "--bins"] + [x for t in rest for x in ("--test", t)]


def cargo(tests, env, filt=None):
    if not tests:
        # --test が 1 つも無い cargo test は全部の試験を流す（呼ぶ側の誤り。黙って全部を流さない）
        raise ValueError("流す試験が 0 です（cargo test を絞り無しで流さない）")
    cmd = ["cargo", "test", "--locked", "--no-fail-fast"] + [x for t in tests for x in ("--test", t)]
    cmd += ["--", "--nocapture"] + ([filt] if filt else [])
    r = subprocess.run(cmd, cwd=DESKTOP, env={**os.environ, **env}, capture_output=True, text=True, encoding="utf-8", errors="replace")
    sys.stderr.write("\n".join(line for line in (r.stdout + r.stderr).splitlines() if line.startswith(("bless|", "test result", "thread"))) + "\n")
    if r.returncode != 0:
        sys.stderr.write(r.stdout[-6000:] + r.stderr[-6000:])
    return r.returncode


def sqlite_logical(data):
    """SQLite のファイルの中身を、作った SQLite の版によらない形（頭の決め・表の定義・行）にする（desktop/tests/common/bake.rs の sqlite_logical と
    同じ考え）。SQLite のファイルの頭には、最後に書いた SQLite の版の番号と、その版が数えた変更の数が入る。2 回目の焼きは SQLite の版が違う Python
    （/usr/bin/python3）で流すので、答え合わせ役が作る場面の SQLite はバイトが違う（版 3.117.0。別の PC の形の 2 回目で初めて見えた）。
    SQLite として開けない物は None（バイトのまま比べる）"""
    import sqlite3
    if not data.startswith(b"SQLite format 3\0") or len(data) < 100:
        return None
    with tempfile.TemporaryDirectory() as d:
        f = Path(d) / "x.sqlite3"
        f.write_bytes(data)
        try:
            c = sqlite3.connect(f"file:{f}?mode=ro", uri=True)
            try:
                schema = c.execute("SELECT type, name, tbl_name, sql FROM sqlite_master ORDER BY rowid").fetchall()
                rows = {name: [[x.hex() if isinstance(x, bytes) else x for x in r] for r in c.execute('SELECT * FROM "' + name.replace('"', '""') + '"')]
                        for kind, name, _t, _s in schema if kind == "table"}
                pragmas = [c.execute(f"PRAGMA {n}").fetchall() for n in ("user_version", "application_id")]
            finally:
                c.close()
        except sqlite3.Error:
            return None
    return {"sqlite": {"schema": schema, "rows": rows, "pragmas": pragmas}, "head": (data[16:24] + data[56:60]).hex()}


def comparable(t):
    """2 回の焼きを比べる形（場面の今からのずれは流すたびに変わる。中身は指紋でなく中身で比べる。SQLite のファイルは作った SQLite の版に
    よらない形で比べる）"""
    import base64
    t = unpack_table(t)
    sc = t["scene"]

    def blob(e):
        b = sc["blobs"].get(e.get("blob"))
        logical = sqlite_logical(base64.b64decode(b["b64"])) if isinstance(b, dict) and "b64" in b else None
        return logical or b
    files = {rel: {**e, "blob": blob(e)} for rel, e in sc["files"].items()}
    s = json.dumps({"oracle": t["oracle"], "answers": t["answers"], "files": files, "dirs": sc["dirs"], "links": sc["links"],
                    "variants": t.get("variants")}, ensure_ascii=False, sort_keys=True)
    # 今からのずれ（場面の @NOW と答えの @T の秒）と、Python が場面を作るときに引く乱数（instance_id の uuid4 の 32 字）は比べない
    s = re.sub(r"@T\(([^|)]*)\|-?\d+\)", r"@T(\1|~)", re.sub(r"@NOW\(-?\d+ms", "@NOW(~", s))
    return json.loads(re.sub(r"\b[0-9a-f]{32}\b", "@HEX32", s))


def first_diff(a, b, p=""):
    if isinstance(a, dict) and isinstance(b, dict):
        for k in sorted(set(a) | set(b)):
            if k not in a or k not in b:
                return f"{p}.{k}: {'無い' if k not in a else '…'} / {'無い' if k not in b else '…'}"
            d = first_diff(a[k], b[k], f"{p}.{k}")
            if d:
                return d
        return None
    if isinstance(a, list) and isinstance(b, list):
        if len(a) != len(b):
            return f"{p}: 長さ {len(a)} / {len(b)}"
        for i, (x, y) in enumerate(zip(a, b)):
            d = first_diff(x, y, f"{p}[{i}]")
            if d:
                return d
        return None
    return None if a == b else f"{p}: {str(a)[:200]} / {str(b)[:200]}"


def ci_shape():
    """tools/ci-shape.py（名前空間の作りはそこの 1 つ。名前に - があるので場所から読む）"""
    import importlib.util
    spec = importlib.util.spec_from_file_location("ci_shape", PROGRAM / "tools" / "ci-shape.py")
    m = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    return m


def re_source(books):
    """答えを替えずに、本の表の元の指紋（sources）だけを今の元で書き直す（版 3.119.0。段 ⑤ で答え合わせ役を元から外したとき・元のコメントだけを
    直したとき）。表の最上段の "sources" の欄の字だけを書き換え、ほかの字は 1 字も替えない（窓の焼く係 bake.rs の lines と同じ形: 1 項目 1 行・
    空なら {}）。書いた後に表だけの形の試験（cargo test --test 本の試験）で答えが同じことを確かめる → 書き直した表の名前"""
    out = []
    for book in books:
        now = sources_of(book)
        body = "{}" if not now else "{\n" + ",\n".join(f"  {json.dumps(k, ensure_ascii=False)}: {json.dumps(v)}" for k, v in sorted(now.items())) + "\n }"
        for p in files_of(book):
            text = p.read_text(encoding="utf-8")
            m = re.search(r'(?ms)^ "sources": (\{\}|\{\n.*?\n \})', text)
            if not m:
                raise SystemExit(f"{p.name}: 最上段の sources の欄が見つかりません")
            new = text[:m.start()] + f' "sources": {body}' + text[m.end():]
            if new != text:
                p.write_text(new, encoding="utf-8", newline="\n")
                out.append(p.stem)
    return out


NT = BAKED / "nt"
# Windows の runner の字（版 3.117.3。1 回目の CI の取り込みで狭めた: 前は「C:\Users\」も止め、Windows の ~名前 の答え「C:\Users\無い名前\x」
# 〈どの Windows でも同じ字〉まで断った）。止めるのは runner の利用者の名前・8.3 の短い名前・一時フォルダだけ
WIN_MARKS = re.compile(r"(?i)RUNNER~1|runneradmin|[a-z]:\\\\a\\\\_temp|\\\\AppData\\\\Local\\\\Temp|[a-z]:\\\\windows\\\\temp\\\\")
JSON_Z = "measure-z| "     # 測りの記録を zlib で詰めて base64 にし、行に割った形（版 3.117.3。仕事の記録の末尾に入る大きさにする）
Z_CHUNK = 2000
WINDOWS = ("table", "measure")


ABS_PATH = re.compile(r"^(?:[A-Za-z]:(?:[\\/]|$)|\\\\|/)")


def outside_listings(answers):
    """→ [(歩, 道, 中の数)]。場面の外の本物の道（@WORK・@HOME・@REPO などの印の付かない絶対の道・ドライブの根）の中身（entries）を持つ答え
    （版 3.117.3 の 3 回目の Windows の CI: 「参照…」の C:\\ の歩が runner の C:\\ の中身 35 件と更新時刻を nt の表に持ち、次の runner で落ちた）。
    流す PC で決まる中身なので、表に持たない（その歩は流さない歩にする）"""
    out = []

    def walk(v, key):
        if isinstance(v, dict):
            where = next((v[k] for k in ("path", "asked", "dir") if isinstance(v.get(k), str)), None)
            if where and ABS_PATH.match(where) and isinstance(v.get("entries"), list) and v["entries"]:
                out.append((key, where, len(v["entries"])))
            for x in v.values():
                walk(x, key)
        elif isinstance(v, list):
            for x in v:
                walk(x, key)
    for k, a in answers.items():
        walk(a, k)
    return out


def nt_print(v):
    """上書きした posix の答えの指紋（sort_keys の JSON の sha256 の頭 12 字。Python だけが書いて確かめる）"""
    return hashlib.sha256(json.dumps(v, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode("utf-8")).hexdigest()[:12]


def file_sha(p):
    """ファイルのバイトの sha256 の頭 16 字（無ければ空）。desktop/tests/common/bake.rs の file_sha と同じ"""
    try:
        return hashlib.sha256(Path(p).read_bytes()).hexdigest()[:16]
    except OSError:
        return ""


def nt_tables(nt=None):
    """Windows の上書きの表（tests/baked/nt/*.json）→ {表のファイルの名前: 本}"""
    nt = nt or NT
    return {p.stem: p.stem.split(".")[0] for p in sorted(nt.glob("*.json"))} if nt.is_dir() else {}


def check_nt(baked=None, only=None):
    """→ (食い違いの言葉の並び, {本: nt の表の UTF-8 のバイト})。nt の表の形と、上書きした posix の答えの指紋が今の posix の答えと同じか（only は check と同じ）"""
    bad, size = [], {}
    base = baked or BAKED
    tabs = tables(baked)
    for name, book in nt_tables(base / "nt").items():
        if only is not None and book not in only:
            continue
        text = (base / "nt" / f"{name}.json").read_text(encoding="utf-8")
        size[book] = size.get(book, 0) + len(text.encode("utf-8"))
        if name not in tabs:
            bad.append(f"nt/{name}: posix の表 {name}.json が無い")
            continue
        # Windows の runner の指紋（利用者のフォルダ・8.3 の短い名前・一時フォルダの下の作業フォルダ）が残っていれば、流すたびに変わる答え
        for why, sample in pc_marks(text, book=book):
            bad.append(f"nt/{name}: 測った PC の指紋が残っている: {why} …{sample}…")
        for mt in WIN_MARKS.finditer(text):
            bad.append(f"nt/{name}: Windows の runner の字が残っている（流すたびに・PC ごとに変わる。場面かそろえる決まりで直して取り直す）: …{text[max(0, mt.start() - 40):mt.end() + 40]}…")
            break
        try:
            n = json.loads(text)
        except ValueError as e:
            bad.append(f"nt/{name}: 読めません（{e}）")
            continue
        # 形の欠け（欄が無い・型が違う）だけで残りの確かめを止める（版 3.117.3 の作った後の直し・割れ 4 (c): 前は直前の知らせが何であれ
        # この表の知らせなら止め、runner の字の知らせの後の確かめを飛ばした）
        shape = [f"nt/{name}: {k} がありません" for k, kind in (("answers", dict), ("posix", dict), ("skip", list), ("unmade", list))
                 if not isinstance(n.get(k), kind)]
        bad += shape
        if shape:
            continue
        if n.get("book") != book or n.get("file") != name:
            bad.append(f"nt/{name}: 本の名前が {n.get('book')}・{n.get('file')}")
        posix = unpack_table(json.loads((base / f"{name}.json").read_text(encoding="utf-8"))).get("answers", {})
        if set(n["answers"]) != set(n["posix"]):
            bad.append(f"nt/{name}: answers と posix の歩が合わない")
        for k, where, cnt in outside_listings(n["answers"]):
            bad.append(f"nt/{name}: 歩 {k} の答えが場面の外の本物の道 {where} の中身 {cnt} 件を持つ（runner で決まる。流さない歩にして取り直す）")
        for k, v in n["answers"].items():
            want = nt_print(posix[k]) if k in posix else None
            if n["posix"].get(k) != want:
                bad.append(f"nt/{name}: 上書きの元の posix の答えが変わった（歩 {k}。表が古い。Windows の CI の記録を取り直して python tools/bless.py --take-nt）")
            if k in posix and nt_print(v) == nt_print(posix[k]):
                bad.append(f"nt/{name}: 上書きが posix の答えと同じ（歩 {k}。要らない上書き）")
        for k in n["skip"]:
            if k not in posix and k not in n["answers"]:
                bad.append(f"nt/{name}: Windows では流さない歩が表に無い（{k}）")
            if k in n["answers"]:
                bad.append(f"nt/{name}: 流さない歩に上書きがある（{k}）")
    return bad, size


def z_lines(m):
    """測りの記録 1 つ → 仕事の記録に出す行（zlib・base64 を Z_CHUNK 字ずつ）"""
    import base64
    import zlib
    data = base64.b64encode(zlib.compress(json.dumps(m, ensure_ascii=False, separators=(",", ":")).encode("utf-8"), 9)).decode("ascii")
    parts = [data[i:i + Z_CHUNK] for i in range(0, len(data), Z_CHUNK)] or [""]
    head = f"{m.get('file', '?')}|{m.get('form', UNTAGGED)}"
    return [f"{JSON_Z}{head} {i + 1}/{len(parts)} {c}" for i, c in enumerate(parts)]


# 記録の形（記録の form）。今の窓が書くのは table だけ（版 3.131.0 で Python と比べる形を消した）。form の無い記録は版 3.117.0 より前の
# 記録（Python と比べる形）なので、表だけの形と見なさずに別の行で出す（--take-nt は取り込まない）
UNTAGGED = "untagged"
FORMS = {"table": "表だけの形（表の宣言から場面を作る。段 ④ の後の形）", UNTAGGED: "形の無い前の版の記録（表だけの形と見なさない）"}
JSON_LINE = "measure-json| "


def expected_tables(skip=()):
    """測りの記録があるはずの表（焼いた表の全部から、試験を全部 skip した本の表を除く）。skip は流さなかった試験（--skip-test）"""
    return sorted(n for n, b in tables().items() if not all(t in skip for t in BOOKS.get(b, {}).get("tests", [])))


def measured(folders, as_json=False, skip=()):
    """測るだけの仕事の記録（desktop/tests/common/bake.rs が TPA_MEASURE のフォルダに書いた <表>.json）のまとめ。落とさない。
    フォルダは流した形ごと（記録の form: table。form の無い前の版の記録は untagged）。形ごとに別の行で出す（版 3.117.0）。
    焼いた表の一覧と比べ、記録の無い表（段が上限で切れた・試験が Bake を開く前に落ちた）を名前で出す（版 3.117.0 の作った後の直し・割れ 3。
    skip は流さなかった試験〈--skip-test〉で、その試験だけが焼く本の表は数えない）"""
    want = expected_tables(skip)
    for folder in folders:
        files = sorted(Path(folder).glob("*.json")) if Path(folder).is_dir() else []
        if not files:
            print(f"測りの記録がありません（{folder}）。焼いた本の試験が TPA_MEASURE つきで流れていません（記録の無い表 {len(want)}）")
            continue
        # 表だけの形で札が table の本（Windows でも表と比べて落とす本。版 3.117.3）は測りの記録を書かない
        tabled = {n for n, b in tables().items() if BOOKS.get(b, {}).get("windows") == "table"}
        form_of = {json.loads(f.read_text(encoding="utf-8")).get("form", UNTAGGED) for f in files[:1]} if files else set()
        absent = [n for n in want if n not in {f.stem for f in files} and not ("table" in form_of and n in tabled)]
        steps = differ = unanswered = 0
        noscene, cut_short, forms = [], [], set()
        rows = []
        for f in files:
            try:
                m = json.loads(f.read_text(encoding="utf-8"))
            except ValueError as e:
                rows.append(f"{f.stem}: 記録が読めません（{e}）")
                continue
            forms.add(m.get("form", UNTAGGED))
            d = m.get("differing", [])
            steps += m.get("steps", 0)
            differ += len(d)
            unanswered += len(m.get("missing", []))
            keys = {}
            for x in d:
                k = re.split(r"[.\[]", x.get("diff", "").split(":")[0])[-1].rstrip("]") or "?"
                keys[k] = keys.get(k, 0) + 1
            top = " ".join(f"{k}×{n}" for k, n in sorted(keys.items(), key=lambda kv: -kv[1])[:8])
            extra = "".join(f"・{name} が違う" for name in ("oracle", "scene") if m.get(name))
            if m.get("sceneError"):
                noscene.append(f.stem)
                extra += "・場面を作れなかった"
            if m.get("finished") is False:
                cut_short.append(f.stem)
                extra += "・終わりまで流れなかった（そこまでの歩の数）"
            rows.append(f"{f.stem}（{m.get('os', '?')}）: 歩 {m.get('steps', 0)}・表と違う歩 {len(d)}・表にあって答えない歩 {len(m.get('missing', []))}{extra}"
                        + (f"・違う葉の鍵 {top}" if top else ""))
            for name in ("sceneError", "scene", "oracle"):
                if m.get(name):
                    rows.append(f"    {name}: {str(m[name])[:300]}")
            for x in d[:3]:
                rows.append(f"    {x.get('key', '')}（{x.get('route', '')}）: {x.get('diff', '')[:300]}")
        form = " / ".join(FORMS.get(x, x) for x in sorted(forms)) or "?"
        print(f"== {form}（{folder}）")
        print("\n".join(rows))
        print(f"計（{form}）: 表 {len(files)} つ・歩 {steps}・焼いた表（posix）と違う歩 {differ}・表にあって答えない歩 {unanswered}"
              f"・場面を作れなかった表 {len(noscene)}" + (f"（{' '.join(noscene)}）" if noscene else "")
              + f"・終わりまで流れなかった表 {len(cut_short)}" + (f"（{' '.join(cut_short)}）" if cut_short else "")
              + f"・記録の無い表 {len(absent)}" + (f"（{' '.join(absent)}）" if absent else "")
              + "（違う歩が 0 の表は Windows でもそのまま表と比べられる。記録の無い表は数に入っていない）")
    if as_json:
        emit(folders)


def emit(folders):
    """記録そのもの（版 3.117.3 から zlib で詰めた「measure-z| 」の行。違う歩の Windows の答え got を持つので、前の 1 表 1 行の字では
    仕事の記録の末尾に入らない）。成果物の置き場に届かない所からでも、仕事の記録（log）から --from-log・--take-nt で戻せる"""
    n = chars = 0
    for folder in folders:
        for f in sorted(Path(folder).glob("*.json")) if Path(folder).is_dir() else []:
            try:
                m = json.loads(f.read_text(encoding="utf-8"))
            except ValueError:
                continue
            for line in z_lines(m):
                print(line)
                n += 1
                chars += len(line)
    print(f"measure-z の行 {n}・{chars} 字（仕事の記録から python program/tools/bless.py --take-nt 記録 で取り込む）")


def from_log(log, out):
    """仕事の記録（--measured … --json の行）から、測りの記録を <out>/<形>/<表>.json に戻す → (戻した数, 読めなかった行の数)
    （版 3.117.0 の作った後の直し・割れ 3: 前は読めない行〈切れた・壊れた〉を数えずに飛ばした）"""
    n = bad = 0
    recs = []
    for m in records_of_log(log):
        if m is None:
            bad += 1
            continue
        recs.append(m)
    for m in recs:
        d = Path(out) / m.get("form", UNTAGGED)
        d.mkdir(parents=True, exist_ok=True)
        (d / f"{m['file']}.json").write_text(json.dumps(m, ensure_ascii=False, indent=1), encoding="utf-8")
        n += 1
    return n, bad


def records_of_log(log):
    """仕事の記録の行 → 測りの記録の並び（読めなかった物は None）。「measure-z| 」（版 3.117.3）と前の「measure-json| 」の両方"""
    import base64
    import zlib
    chunks = {}
    out = []
    for line in Path(log).read_text(encoding="utf-8", errors="replace").splitlines():
        i = line.find(JSON_Z)
        if i >= 0:
            try:
                head, pos, data = (line[i + len(JSON_Z):].split(" ", 2) + ["", ""])[:3]
                k, total = (int(x) for x in pos.split("/"))
                chunks.setdefault(head, {})[k] = (total, data.strip())
            except ValueError:
                out.append(None)
            continue
        i = line.find(JSON_LINE)
        if i < 0:
            continue
        try:
            m = json.loads(line[i + len(JSON_LINE):])
            if not isinstance(m, dict) or not isinstance(m.get("file"), str):
                raise ValueError("file が無い")
        except ValueError:
            out.append(None)
            continue
        out.append(m)
    for head, parts in chunks.items():
        total = max(t for t, _ in parts.values())
        try:
            if sorted(parts) != list(range(1, total + 1)):
                raise ValueError(f"{head}: 行が欠けている")
            m = json.loads(zlib.decompress(base64.b64decode("".join(parts[k][1] for k in range(1, total + 1)))).decode("utf-8"))
            if not isinstance(m, dict) or not isinstance(m.get("file"), str):
                raise ValueError("file が無い")
            out.append(m)
        except (ValueError, zlib.error):
            out.append(None)
    return out


def take_nt(sources, baked=None, books_json=None):
    """Windows の表だけの形の測りの記録（仕事の記録のファイルか、形ごとの測りのフォルダ）→ nt の表を書き、札を table にする本を返す
    （版 3.117.3）。→ (取り込んだ表の名前, 取り込めなかった理由の並び, 札を table にした本)"""
    base = baked or BAKED
    recs = []
    for src in sources:
        p = Path(src)
        if p.is_dir():
            for f in sorted(p.rglob("*.json")):
                try:
                    recs.append(json.loads(f.read_text(encoding="utf-8")))
                except ValueError:
                    recs.append(None)
        else:
            recs += records_of_log(p)
    staged, refused = {}, []
    for m in recs:
        if m is None:
            refused.append("読めない記録（行が欠けた・壊れた）")
            continue
        if m.get("form") != "table":
            continue
        name = m["file"]
        path = base / f"{name}.json"
        why = (("Windows の記録でない" if m.get("os") != "windows" else "")
               or ("表が無い" if not path.exists() else "")
               or ("終わりまで流れなかった" if m.get("finished") is not True else "")
               or (f"場面を作れなかった（{str(m['sceneError'])[:120]}）" if m.get("sceneError") else "")
               or ("記録は別の表で取った（tableSha が今の表と違う。今の版で Windows の CI を流し直す）" if m.get("tableSha") != file_sha(path) else "")
               or ("記録は別の nt の表で取った（ntSha）" if m.get("ntSha", "") != file_sha(base / "nt" / f"{name}.json") else "")
               or ("違う歩に Windows の答え got が無い（3.117.3 より前の記録）" if any("got" not in d for d in m.get("differing", [])) else ""))
        if why:
            refused.append(f"{name}: {why}")
            continue
        posix = unpack_table(json.loads(path.read_text(encoding="utf-8"))).get("answers", {})
        ntp = base / "nt" / f"{name}.json"
        old = json.loads(ntp.read_text(encoding="utf-8")) if ntp.exists() else {}
        answers = dict(old.get("answers", {}))
        for d in m.get("differing", []):
            k = d["key"]
            if k in posix and nt_print(d["got"]) == nt_print(posix[k]):
                answers.pop(k, None)
            else:
                answers[k] = d["got"]
        skip = sorted(set(m.get("missing", [])))
        for k in skip:
            answers.pop(k, None)
        answers = dict(sorted(answers.items()))
        unmade = sorted(m.get("unmade", []))
        text = None
        if answers or skip or unmade:
            n = {"about": f"Windows の上書きの表（版 3.117.3）。本 {name} の posix の表に重ねる Windows の答え。書くのは python program/tools/bless.py --take-nt"
                          "（Windows の CI の表だけの形の測りの記録から）。answers: posix と違う歩の Windows の答え・posix: 上書きした posix の答えの指紋"
                          "（上書きした歩の今の posix の答えと違えば bless.py --check が古いと言う）・skip: Windows では流さない歩・unmade: Windows で作れない場面の物",
                 "book": m["book"], "file": name, "answers": answers,
                 "posix": {k: (nt_print(posix[k]) if k in posix else None) for k in answers},
                 "skip": skip, "unmade": unmade}
            text = json.dumps(n, ensure_ascii=False, indent=1) + "\n"
            # 書く前に確かめる（版 3.117.3 の作った後の直し・割れ 3）: 測った PC の指紋（ポート・ファイルID・作業フォルダ）と Windows の runner の字
            # （利用者のフォルダ・RUNNER~1・一時フォルダ）が残る記録は取り込まない（流すたびに・PC ごとに変わる答え）
            marks = [f"{why} …{sample}…" for why, sample in pc_marks(text, book=m["book"])]
            marks += [f"Windows の runner の字 …{text[max(0, x.start() - 40):x.end() + 40]}…" for x in list(WIN_MARKS.finditer(text))[:1]]
            if marks:
                refused.append(f"{name}: 記録に測った PC の指紋が残る（場面かそろえる決まりで直して取り直す）: " + " / ".join(marks[:3]))
                continue
        staged[name] = text
        print(f"{name}: 上書き {len(answers)} 歩・流さない歩 {len(skip)}・作れない場面の物 {len(unmade)}")
    taken = sorted(staged)
    # 本の表のどれもが取り込めた本は札を table に（次の Windows の CI から表と比べて落とす）
    flipped = []
    bj = Path(books_json) if books_json else BAKED / "books.json"
    data = json.loads(bj.read_text(encoding="utf-8"))
    for book, b in data["books"].items():
        names = [n for n, bk in tables(baked).items() if bk == book]
        if names and all(n in staged for n in names) and b.get("windows") != "table" and b["phase"] in PHASES:
            b["windows"] = "table"
            flipped.append(book)
    if not staged:
        return taken, refused, flipped
    # 書くのは全部を確かめた後に 1 回だけ。書いた後の nt の表の確かめ（check_nt）が落ちたら、前の中身へ戻して何も変えない
    before = {name: ((base / "nt" / f"{name}.json").read_bytes() if (base / "nt" / f"{name}.json").exists() else None) for name in staged}
    books_before = bj.read_bytes()

    def put(p, b):
        if b is None:
            p.unlink(missing_ok=True)
        else:
            p.parent.mkdir(parents=True, exist_ok=True)
            p.write_bytes(b)
    for name, text in staged.items():
        put(base / "nt" / f"{name}.json", text.encode("utf-8") if text is not None else None)
    if flipped:
        bj.write_text(json.dumps(data, ensure_ascii=False, indent=1) + "\n", encoding="utf-8", newline="\n")
    bad = check_nt(baked)[0]
    if bad:
        for name, b in before.items():
            put(base / "nt" / f"{name}.json", b)
        bj.write_bytes(books_before)
        refused += [f"取り込んだ後の nt の表の確かめが落ちたので、何も変えていません: {x}" for x in bad]
        return [], refused, []
    return taken, refused, flipped


def main():
    args = sys.argv[1:]
    if not args:
        sys.exit(__doc__)
    if args[0] == "--check":
        bad = check()
        for line in bad:
            print("  ", line)
        if bad:
            sys.exit(1)
        for line in notices():
            print("  知らせ:", line)
        if windows_notice():
            print("  Windows の札:", windows_notice())
        print(f"焼いた表は古くありません（{sum(1 for b in BOOKS if baked(b))} 本・{len(tables())} ファイル）")
        return
    skip = []
    if "--skip-test" in args:
        i = args.index("--skip-test")
        skip = [x for x in args[i + 1].split(",") if x]
        del args[i:i + 2]
    if args[0] == "--nonbook-args":
        print(" ".join(nonbook_args()))
        return
    if args[0] == "--measured":
        measured([a for a in args[1:] if not a.startswith("--")] or [""], "--json" in args, skip)
        return
    if args[0] == "--take-nt":
        taken, refused, flipped = take_nt(args[1:])
        for r in refused:
            print("  取り込めない:", r)
        print(f"nt の表を {len(taken)} 表取り込みました・取り込めない {len(refused)}・札を table にした本 {len(flipped)}: " + " ".join(flipped))
        left = measure_books()
        print(f"札が measure の本（まだ Windows の表だけの形で比べていない）{len(left)}: " + " ".join(left))
        bad = check()
        for line in bad:
            print("  ", line)
        sys.exit(1 if bad else 0)
    if args[0] == "--emit":
        emit([a for a in args[1:] if not a.startswith("--")])
        return
    if args[0] == "--from-log":
        n, bad = from_log(args[1], args[2])
        print(f"測りの記録 {n} 個を {args[2]} に戻しました" + (f"（読めなかった行 {bad}）" if bad else "・読めなかった行 0"))
        return
    if args[0] == "--stats":
        stats(args[args.index("--base") + 1] if "--base" in args else None)
        return
    windows = None
    if "--windows" in args:
        i = args.index("--windows")
        windows = args[i + 1]
        del args[i:i + 2]
        if windows not in WINDOWS:
            sys.exit(f"--windows は {' か '.join(WINDOWS)}")
    books = [b for b in BOOKS if baked(b)] if "--all" in args else [a for a in args if not a.startswith("--")]
    if windows:
        books = [b for b in books if BOOKS[b].get("windows", "measure") == windows]
    if args[0] == "--scope":
        scope, books = args[1], args[2:]
        sys.exit(cargo(tests_of(books), {"TPA_BLESS": scope}))
    unknown = [b for b in books if b not in BOOKS or not baked(b)]
    if unknown:
        sys.exit(f"焼く本ではありません: {unknown}")
    tests = [t for t in tests_of(books) if t not in skip]
    if not tests:
        # 流す本（か試験）が 0 なら流さない（版 3.117.3 の 3 回目の Windows の CI の直し: 札 measure の本が 0 のとき、絞り無しの cargo test
        # 〈全部の試験〉を流して段の上限 20 分で切られた。cargo の --test が 1 つも無いと全部を流す）
        print(f"流す本がありません（{'札が ' + windows + ' の本 0' if windows else '本 0'}）。cargo は流しません")
        return
    if "--re-source" in args:
        done = re_source(books)
        print(f"元の指紋を書き直した表 {len(done)}: " + " ".join(done) + "（答えは替えていない。表だけの形の試験で確かめる）")
        return
    if True:  # 版 3.119.0（段 ⑤）から流すのは表だけの形（--no-python は前の書き方のまま受ける）
        # 表だけの形＝program/app を使わない形（独立の答え tools/*-truth.py・作り物の標準の Python は残す）
        skipped = Path(os.environ.get("CARGO_TARGET_DIR", DESKTOP / "target")) / "tmp" / "frozen-skipped.txt"
        skipped.unlink(missing_ok=True)
        env = {}
        # --as-windows（版 3.117.3 の作った後の直し・割れ 2）: Linux の上で Windows の形（TPA_BAKE_OS=nt。nt の表の読み方・札・作れない物の数え方は
        # 本番と同じ）。答えは Linux の窓の答えなので、--windows table（札が table の本）と一緒に流す（check-all の段 nt-shape）
        if "--as-windows" in args:
            env["TPA_BAKE_OS"] = "nt"
        rc = cargo([t for t in tests_of(books) if t not in skip], env)
        # 1 行に 1 つ（窓の試験が 1 回の write で書く）。同じ名前は 1 本に数える
        names = list(dict.fromkeys(x.strip() for x in skipped.read_text(encoding="utf-8").splitlines() if x.strip())) if skipped.exists() else []
        if names:
            print(f"流さなかった試験 {len(names)} 本: " + " ".join(names))
        sys.exit(rc)


if __name__ == "__main__":
    main()

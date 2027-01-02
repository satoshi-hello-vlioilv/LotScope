#!/usr/bin/env bash
# push 前の確かめ一式（CLAUDE.md の「push 前の確かめ」と同じ物）を 1 つずつ流し、段ごとの記録と最後のまとめを出す。
#
#   bash program/tools/check-all.sh [記録のフォルダ] [--fast] [--verify] [--ui] [--ui-only] [--keep-free GB] [--only-steps 段,…]
#
# 2 つの形（版 3.131.0。利用者の決め 2026-12-02: push 前の確かめを「毎回の速い段」と「版を出す前の重い段」に分ける。CLAUDE.md の push の決まり 1）:
# - --fast（毎回の push の前）: 型・構文・lint・Python の試験・配る ZIP の試験・窓の試験の全部の本（焼いた本も。program/tools/cargo-par.py が
#   本を並べて流す）。重い段（nt-shape・ci-shape・窓の通し・ui）は流さない。--verify・--ui とは一緒に付けられない
# - 付けない（版を出す前〈PR を出す前〉。--verify --ui も付ける）: 速い段に重い段を足した全部。cargo-test の段は焼いた本を外す（焼いた本は同じ回の
#   nt-shape〈Windows の形〉と ci-shape の runner・nopy〈CI に似せた逆の向きの 2 つの形〉が流す。採点「整理の 3 回目」の first_fixes 4: 前は 1 回の
#   check-all で同じ焼いた本を 4〜5 回流していた）
# - 始める前に cargo の作業フォルダの古い物（2 時間より前の試験の実行ファイル・incremental・examples）を消し、空きを確かめる。
#   空きが --keep-free（既定 8 GB）より少なければ、確かめを始めずに止める（窓の通しは版を何度も写すので、空きが尽きると
#   取り込みの段が「No space left on device」で落ち、コードの割れと見分けにくい）。
# - 段ごとの記録は 記録のフォルダ/NN-名前.log。結果は終了コードと「Ran … / OK / FAILED」「test result」の行で読む（最後の 1 行で読まない）。
# - 段 ci-shape（版 3.116.0）は、焼いた本の試験を CI に似せた形（root でない利用者・Python 無し・名前を引けない）で流す。
# - --verify は窓の通し（desktop/bundle/verify.py の update と local〈Python の無い PC。版 3.111.0〉。起動・更新・配布の流れを変えたとき）も流し、終わったら作業フォルダを消す。
# - --ui（版 3.118.3。任意の段）は撮る・採点する道具を窓の開発用サーバー（examples/ui_serve）を相手に流す: ui_serve を組み
#   （cargo test は test = true の example を組んでも、そのままの examples/ui_serve を作らない。始めに examples も消す）、
#   ui-check の list・dash（--states）・全部の撮る状態をたどる ui-walk（版 3.183.0）・ui-eval-xss・ui-eval-narrow・ui-eval-dashwait・gpui-vm-check（版 3.156.0）・gpui-list-check（版 3.199.0）・gpui-calc-check（版 3.226.0）。段の計の秒をまとめに出す（上限の目安 15 分）。
#   --ui-only はほかの段を流さず --ui の段だけ（道具を直したとき。--verify とは一緒に付けられない）。
# - ci-shape を流せない PC（root でない。終了コード 3）では、全部の形の cargo-test の段が焼いた本を外しているので、続けて段 baked-books
#   （cargo-par.py --only-baked）で焼いた本を素の形で流し、まとめに「CI に似せた形の確かめはしていない」を出す（版 3.131.0 の作った後の採点の割れ 1:
#   前は焼いた本が 1 度も流れないまま「すべて通りました」になりえた）
# - --only-steps 段,…（版 3.131.0）: その段だけを流す（ほかの段は飛ばす。段の決めを試すとき。例: TPA_CI_SHAPE_CANNOT=1 で --only-steps ci-shape,baked-books）
# - どれか 1 つでも落ちれば終了コード 1（push しない）。
set -u
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
OUT=""
VERIFY=0
UI=0
ONLY_UI=0
FAST=0
ONLY_STEPS=""
KEEP=8
while [ $# -gt 0 ]; do
  case "$1" in
    --fast) FAST=1 ;;
    --verify) VERIFY=1 ;;
    --ui) UI=1 ;;
    --ui-only) UI=1; ONLY_UI=1 ;;
    --keep-free) KEEP="$2"; shift ;;
    --only-steps) ONLY_STEPS=",$2,"; shift ;;
    *) OUT="$1" ;;
  esac
  shift
done
OUT="${OUT:-${TMPDIR:-/tmp}/check-all}"
# --ui-only はほかの段を流さないので、--verify と一緒には付けない（黙って窓の通しを飛ばさない。版 3.118.3 の作った後の採点の割れ 10）
if [ $ONLY_UI -eq 1 ] && [ $VERIFY -eq 1 ]; then
  echo "--ui-only と --verify は一緒に付けられません（--ui-only は ui の段だけ流します）。全部の段と ui の段なら --verify --ui を付けてください。" >&2
  exit 2
fi
if [ $FAST -eq 1 ] && { [ $VERIFY -eq 1 ] || [ $UI -eq 1 ]; }; then
  echo "--fast は速い段だけです。--verify・--ui・--ui-only とは一緒に付けられません（版を出す前は --fast を外して --verify --ui）。" >&2
  exit 2
fi
mkdir -p "$OUT"
rm -f "$OUT"/*.log "$OUT/summary.txt"
cd "$ROOT" || exit 2
# CARGO_TARGET_DIR が相対の道なら、最上位を基準の絶対の道にして渡す（cargo は desktop/ を基準に、片付けと道具〈ui-harness.mjs〉は最上位を基準に
# 読むので、相対のままだと別の所を見る。版 3.118.3 の作った後の採点の割れ 10）
if [ -n "${CARGO_TARGET_DIR:-}" ]; then
  case "$CARGO_TARGET_DIR" in
    /*) ;;
    *) CARGO_TARGET_DIR="$ROOT/$CARGO_TARGET_DIR" ;;
  esac
  export CARGO_TARGET_DIR
fi

free_gb() { df -Pk "$ROOT" | awk 'NR==2 {print int($4 / 1024 / 1024)}'; }

# 1) 古い作り物を片付ける（今の試験の実行ファイルは cargo が作り直す。rlib などの依存は消さない＝作り直しは軽い）
# cargo の作業フォルダを替えている（CARGO_TARGET_DIR。worktree で主の作業フォルダを共にする）ときは、そこを片付ける（版 3.116.0。前は
# worktree の中の無いフォルダを見て、何も片付けなかった）
T="${CARGO_TARGET_DIR:-$ROOT/desktop/target}/debug"
# 試験の実行ファイルを消す（引数は find の条件。例: -mmin +120）。置き場は 2 つ: 前の形の deps/ と、Rust 1.100 の cargo の形
# build/<箱>/<印>/out/<名>-<16 桁の印>（版 3.158.0。前は deps/ だけを見ていて、新しい形の古い試験の実行ファイルが 39 GB たまり、
# 確かめの途中で空きが尽きた）。組み立ての台本（build_script_build）・例の実行ファイル（shoot など）・rlib は名の形が違うので残る
sweep_tests() {
  find "$T/deps" -maxdepth 1 -type f -perm -u+x ! -name "*.*" "$@" -delete 2>/dev/null
  find "$T/build" -mindepth 4 -maxdepth 4 -type f -perm -u+x -regextype posix-extended \
    -regex '.*/out/[^/.]+-[0-9a-f]{16}' "$@" -delete 2>/dev/null
}
if [ -d "$T" ]; then
  sweep_tests -mmin +120
  rm -rf "$T/incremental" "$T/examples"
fi
echo "空き: $(free_gb) GB（必要 ${KEEP} GB）" | tee "$OUT/summary.txt"
if [ "$(free_gb)" -lt "$KEEP" ]; then
  echo "空きが足りないので確かめを始めません。desktop/target を消す（cargo clean）か、作業フォルダを片付けてください。" | tee -a "$OUT/summary.txt"
  exit 2
fi

N=0
FAIL=0
NOTE=""
LAST_RC=0
step() {
  N=$((N + 1))
  local name="$1"; shift
  if [ -n "$ONLY_STEPS" ] && [ "${ONLY_STEPS#*,$name,}" = "$ONLY_STEPS" ]; then
    LAST_RC=0
    echo "$name（飛ばした: --only-steps）" >> "$OUT/summary.txt"
    return
  fi
  local log
  log="$OUT/$(printf '%02d' "$N")-$name.log"
  local t0=$SECONDS
  "$@" >"$log" 2>&1
  local rc=$?
  # 試験の数と失敗の行（Python の Ran/OK/FAILED・cargo の test result）。最後の 1 行だけで読まない
  local ran fails
  ran=$(grep -E "^Ran [0-9]+ tests" "$log" | tr '\n' ' ')
  fails=$(grep -E "^FAILED|test result: FAILED|^error(\[|:)" "$log" | head -3 | tr '\n' ' ')
  LAST_RC=$rc
  # ci-shape の終了コード 3 は「1 つの形も流せなかった」（root でない PC）。落ちた段にはしないが、まとめに出す（下の NOTE）
  if [ "$name" = ci-shape ] && [ $rc -eq 3 ]; then
    NOTE="ci-shape は流せませんでした（root でない PC。CI に似せた形の確かめはしていません。焼いた本は段 baked-books で素の形だけ流しました）"
  elif [ $rc -ne 0 ]; then
    FAIL=1
    # 落ちた時の空き（版 3.147.0: ci-shape が記録に 1 字も書かずに 12 秒で落ち、空きの尽きとコードの割れを見分けられなかった）
    fails="$fails 空き $(free_gb) GB"
  fi
  printf '%-14s 終了コード %-3s %4ss %s %s\n' "$name" "$rc" "$((SECONDS - t0))" "$ran" "$fails" | tee -a "$OUT/summary.txt"
}

if [ $ONLY_UI -eq 0 ]; then
# 2) 型・構文
step js-check bash program/tools/js-check.sh
step compileall python -m compileall -q program
step cargo-build bash -c "cd desktop && cargo build --locked"
# 窓に遅くする口（desktop/src/slow.rs。feature testing の下だけ）が入っていない: exe の中に口の印の字が無い・組んだ記録の features に testing が無い
# （版 3.118.3 の作った後の採点の割れ 2。配る release の exe は Windows の CI〈desktop.yml の windows-exe〉が同じ道具で見る）
step no-slow-hook bash -c "(cd desktop && cargo build --locked --bin LotScope --message-format=json > \"$OUT/cargo-build.json\") && python program/tools/slow-hook-check.py --exe \"$T/LotScope\" --build-json \"$OUT/cargo-build.json\""
# 3) lint
# ruff は手元と CI で同じ版（CLAUDE.md: 0.15.20）。PATH に別の版があっても、決めた版を先に使う
RUFF="${RUFF:-$(for r in /usr/local/bin/ruff "$(command -v ruff)"; do [ -x "$r" ] && "$r" --version | grep -q "0.15.20" && echo "$r" && break; done)}"
RUFF="${RUFF:-ruff}"
echo "ruff: $RUFF（$($RUFF --version 2>/dev/null)）" | tee -a "$OUT/summary.txt"
step ruff "$RUFF" check program
step fmt-clippy bash -c "cd desktop && cargo fmt --check && cargo clippy --all-targets -- -D warnings"
# 画面の GPUI の箱（desktop/ui。版 3.155.0。作業区の default-members の外なので別に流す）: 書式・lint・試験（中身の表の鍵が GPUI と同じ組み立てでも字の順・
# 色が今の CSS と同じ）。窓を出さない（撮影の道具 examples/shoot.rs は組むだけ。撮るのは手で: program/docs/GPUI_PLAN.md）
step gpui-ui bash -c "cd desktop && cargo fmt --check -p lotscope-ui && cargo clippy --locked -p lotscope-ui --all-targets -- -D warnings && cargo test --locked -p lotscope-ui"
# 4) 試験
step py-tests bash -c "cd program && python -m unittest discover -s tests -t ."
step bundle-tests python -m unittest discover -s desktop/bundle -t desktop/bundle
# 窓の試験（表だけの形。CLAUDE.md の cargo test --locked --no-fail-fast と同じ本を、cargo-par.py が並べて流す。落ちた本で止めず全部の本を流す）。
# 速い段（--fast）は焼いた本も流す。全部の形は焼いた本を外す（nt-shape・ci-shape が流す。版 3.131.0）
if [ $FAST -eq 1 ]; then
  step cargo-test python program/tools/cargo-par.py
else
  step cargo-test python program/tools/cargo-par.py --no-baked
fi
# 列の写し（desktop/src/colcache.rs。版 3.152.0）を全部の表で使う形（TPA_COLCACHE_MIN=0）で、集計・ダッシュボード・稼働の焼いた本を流す。焼いた答えは写しなしの答えなので、
# 写しの道と SQL の道が同じ答えを返すことの突き合わせになる（普通の形は、作業実績の行が少ない場面では写しを使わない〈既定 5,000 行未満は SQL の道〉）
step colcache-force bash -c "cd desktop && TPA_COLCACHE_MIN=0 cargo test --locked --no-fail-fast --test pivot_parity --test dash_parity --test dashboards_parity --test ops_parity"
if [ $FAST -eq 0 ]; then
# 4a) Linux の上の Windows の形（版 3.117.3。TPA_BAKE_OS=nt）: 札が table の本（books.json の windows）を、Windows の CI と同じ読み方
#     （nt の表・札・Windows で作れない物の数え方）で表だけの形で流す。Windows の CI の 1 回目で初めて落ちる形（作れない物の数え違いなど）を先に見つける。
#     答えは Linux の窓の答えなので、道の区切り・OS の誤りの字のような Windows の答えそのものはここでは守れない（それは Windows の CI）
#     焼く係そのものの試験（bake_selftest）も Windows の形で流す（版 3.117.3 の 1 回目の Windows の CI で、焼く決めを見る 4 本が落ちた形）
step nt-shape bash -c "(cd desktop && TPA_BAKE_OS=nt cargo test --locked --test bake_selftest) && python program/tools/bless.py --no-python --all --windows table --as-windows --skip-test route_reach"
# 4b) CI に似せた形（版 3.116.0。root でない利用者・別の TMPDIR・SQLite の版が違う Python・リポジトリが家の下・時差・Python 無し・
#     名前を引けない）で、焼いた本の試験を全部流す（program/tools/ci-shape.py。手元と CI の違いで初めて CI で落ちる形を先に見つける）
step ci-shape python program/tools/ci-shape.py "$OUT/ci-shape"
# 流せなかった（3）: 焼いた本を素の形で続けて流す（cargo-test の段は焼いた本を外したので、ここで流さないと 1 度も流れない）
if [ $LAST_RC -eq 3 ]; then
  step baked-books python program/tools/cargo-par.py --only-baked
fi
fi  # FAST
# 5) 窓の通し（起動・更新・配布の流れを変えたとき）
if [ $VERIFY -eq 1 ]; then
  # 窓の通しは版を何度も写して 7〜10 GB 使う。cargo の試験が済んだので、試験の実行ファイルと incremental を消して空きを作る
  # （版 3.116.0。前は手で消していた。窓の通しが使う exe〈debug/LotScope〉は試験の実行ファイルの置き場の外なので残る）
  if [ -d "$T" ]; then
    sweep_tests
    rm -rf "$T/incremental"
  fi
  echo "空き（窓の通しの前）: $(free_gb) GB" | tee -a "$OUT/summary.txt"
  if [ "$(free_gb)" -lt "$KEEP" ]; then
    echo "空きが足りないので窓の通しを始めません（必要 ${KEEP} GB）。" | tee -a "$OUT/summary.txt"
    FAIL=1
    VERIFY=0
  fi
fi
if [ $VERIFY -eq 1 ]; then
  W="$OUT/verify-work"
  rm -rf "$W"
  # cargo の作業フォルダを替えている（CARGO_TARGET_DIR。worktree で主の作業フォルダを共にする）ときは、そこに組んだ exe（版 3.98.0）
  EXE="${CARGO_TARGET_DIR:-desktop/target}/debug/LotScope"
  # 通しに使う窓の写し（版 3.147.0。CI の desktop-verify と同じ）: debug の情報を外す（通しは 1 回に 8 回 ZIP を作る）。strip が無ければそのまま
  if command -v strip >/dev/null 2>&1 && mkdir -p "$OUT/verify-exe" && strip --strip-debug -o "$OUT/verify-exe/LotScope" "$EXE"; then
    EXE="$OUT/verify-exe/LotScope"
  fi
  if command -v xvfb-run >/dev/null 2>&1 && [ "$(uname)" != "MINGW64_NT" ]; then
    step verify xvfb-run -a python desktop/bundle/verify.py update --exe "$EXE" --work "$W"
    # Python の無い PC（版 3.111.0。作業場所の窓だけ・窓だけの自己診断の項目）
    step verify-local xvfb-run -a python desktop/bundle/verify.py local --exe "$EXE" --work "$W-local"
    rm -rf "$W-local"
  else
    step verify python desktop/bundle/verify.py update --exe "$EXE" --work "$W"
  fi
  grep -E "^FAIL|^  \[" "$OUT"/*-verify*.log | head -10 | tee -a "$OUT/summary.txt"
  rm -rf "$W" "$OUT/verify-exe"
fi
fi  # ONLY_UI
# 6) 撮る・採点する道具を窓の開発用サーバーで（--ui。版 3.118.3）
if [ $UI -eq 1 ]; then
  UIO="$OUT/ui"
  rm -rf "$UIO"
  mkdir -p "$UIO"
  U0=$SECONDS
  # ui_serve は自分で組む（first_fixes 1）。道具は ui-harness.mjs の UI_EXE（CARGO_TARGET_DIR か desktop/target の debug/examples/ui_serve）を使う
  step ui-build bash -c "cd desktop && cargo build --locked --example ui_serve && cd .. && python program/tools/slow-hook-check.py --exe \"$T/examples/ui_serve\" --expect-mark"
  if [ $LAST_RC -ne 0 ]; then
    echo "ui の段: 窓の開発用サーバー（examples/ui_serve）を組めないので、道具を流しません" | tee -a "$OUT/summary.txt"
  elif ! command -v node >/dev/null 2>&1; then
    echo "ui の段: node がありません" | tee -a "$OUT/summary.txt"
    FAIL=1
  else
    step ui-check env TPA_UI_SERVER=window node program/tools/ui-check.mjs "$UIO/check" light 1728x1152 --states list,dash
    # 全部の撮る状態をたどる確かめ（版 3.183.0。前は CI だけで、足した状態が次の状態を止めても手元で気づけなかった）
    step ui-walk env TPA_UI_SERVER=window node program/tools/ui-check.mjs "$UIO/walk" light --walk-only
    step ui-xss env TPA_UI_SERVER=window node program/tools/ui-eval-xss.mjs
    step ui-narrow env TPA_UI_SERVER=window node program/tools/ui-eval-narrow.mjs
    step ui-dashwait env TPA_UI_SERVER=window node program/tools/ui-eval-dashwait.mjs
    # 画面の GPUI の見せる値と Web の画面の DOM の字の突き合わせ（版 3.156.0。段 G1。見せる値の書き出し examples/vm_dump を組む）
    step gpui-vm bash -c "cd desktop && cargo build --locked -q -p lotscope-ui --example vm_dump && cd .. && node program/tools/gpui-vm-check.mjs"
    # 品質の一覧も同じ形で（版 3.199.0。段 G3。約 2 分半）
    step gpui-list node program/tools/gpui-list-check.mjs
    # 転写・ピッチ計算も（版 3.226.0。段 G6）
    step gpui-calc node program/tools/gpui-calc-check.mjs
    # マスタ管理も（版 3.229.0。段 G7）
    step gpui-master node program/tools/gpui-master-check.mjs
    # 見出しの帯も（版 3.238.0。段 G7-5）
    step gpui-head node program/tools/gpui-head-check.mjs
    grep -hE "^NG" "$OUT"/*-ui-*.log | head -5 | tee -a "$OUT/summary.txt"
  fi
  echo "ui の段の計: $((SECONDS - U0)) 秒（目安 900 秒）" | tee -a "$OUT/summary.txt"
fi

if [ $FAST -eq 1 ]; then
  echo "（速い段だけ: 重い段〈nt-shape・ci-shape・窓の通し・ui〉は版を出す前に --verify --ui で流す）" | tee -a "$OUT/summary.txt"
fi
if [ $FAIL -eq 0 ]; then
  echo "すべて通りました${NOTE:+。ただし $NOTE}" | tee -a "$OUT/summary.txt"
else
  echo "落ちた段があります（push しない）。記録: $OUT" | tee -a "$OUT/summary.txt"
fi
exit $FAIL

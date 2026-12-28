#!/usr/bin/env bash
# CI（Ubuntu の実行環境）で apt の部品を入れる。取り込みが遅いまま進まないとき・取れないときは、配布元を替えてやり直す。
#   bash .github/ci-apt.sh 部品…          窓を作る部品（WINDOW）と、足す部品を入れる
#   bash .github/ci-apt.sh --run 命令…    中で apt を呼ぶ命令（playwright install-deps など）を、同じ決まりで流す
# 決まり: 3 回まで。1・2 回目は時間を区切る（CI_APT_LIMIT 秒。いつもは 1〜2 分で終わる）。過ぎたら azure の配布元を外す。
# 2026-12-28 に、1 台だけ毎秒 26〜83 KB しか出ず、90 MB の取り込みに 33 分かかって仕事の上限（45 分）を超えた。
# 途中まで取った物は apt が残すので、やり直しは続きから取る
set -euo pipefail
WINDOW="libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev libssl-dev"
LIMIT="${CI_APT_LIMIT:-240}"
APT="${CI_APT_DIR:-/etc/apt}"

# runner に元から入っている Microsoft の取得先は使わない（入れる部品はどれも Ubuntu の物。403 を返すと apt-get update 全体が落ちる。2026-12-15）
{ grep -rl packages.microsoft.com "$APT/sources.list.d/" 2>/dev/null || true; } | xargs -r sudo rm -f

if [ "${1:-}" = "--run" ]; then
  shift
  get=("$@")
  put=()
else
  # shellcheck disable=SC2086
  set -- $WINDOW "$@"
  # 時間を区切るのは取り込みだけ（入れている途中では止めない）
  get=(sh -c 'apt-get update && apt-get install -y --download-only "$@"' apt "$@")
  put=(apt-get install -y "$@")
fi

# 遅い配布元を外す。名前の並び（apt-mirrors.txt）があれば azure の行を消し、取得先に直に書いてあれば本家に替える
other_mirror() {
  local list="$APT/apt-mirrors.txt"
  if [ -f "$list" ] && grep -v azure "$list" | grep -q '://'; then sudo sed -i '/azure/d' "$list"; fi
  { grep -rl 'azure\.archive\.ubuntu\.com' "$APT" 2>/dev/null || true; } | xargs -r sudo sed -i 's/azure\.archive\.ubuntu\.com/archive.ubuntu.com/g'
}

for i in 1 2 3; do
  limit="$LIMIT"
  [ "$i" = 3 ] && limit=0   # 最後の 1 回は区切らない（0 = 区切り無し）
  # 命令ごと root で流す（sudo の外の timeout は、root で動く apt を止められない）
  if sudo env PATH="$PATH" timeout -k 10 "$limit" "${get[@]}"; then
    [ "${#put[@]}" = 0 ] || sudo "${put[@]}"
    exit 0
  fi
  echo "ci-apt: ${i} 回目の取り込みが終わりませんでした（区切り ${limit} 秒）" >&2
  sudo dpkg --configure -a || true   # 入れている途中で止めた形を直す
  other_mirror
  sleep "${CI_APT_WAIT:-10}"
done
exit 1

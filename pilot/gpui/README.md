# GPUI の試作: ロットの流れのパネル（純 Rust 化の足がかり）

ダッシュボードの「ロットの流れ」（PR #162 の `dashboard-ops.js` の `lotgantt`）の 1 枚を、WebView（HTML・CSS・JS）を使わず
GPUI（Zed の描く仕組み。Apache-2.0）で描き、今の画面と **同じデータ・同じ大きさ・同じ手順** で速さと見た目を比べるための物。

- アプリ（`desktop/`・`program/`）には何も足していない。ここは別の Cargo の作業場（workspace）で、アプリの確かめの外。
- 比べる相手は PR #162 の先頭 `4341876` の画面そのもの（JS・CSS は `ref-view/build.rs` がその版から読むだけ。写しは置かない）。
- Arke（AGPL-3.0）の考え方は取り入れても、コードは写していない。

## 中身

| 場所 | 役 |
|---|---|
| `model/` | 純 Rust の組み立て（描く道具に依らない）。答えの読み込み（`answer.rs`）と、`lgScene`・`lgLayout`・`lgFit`・`lgLanes`・`lgAxis`・`lgHeads`・`lgLot`・`lgFoot` を写した `flow.rs`。出すのは「描く物の一覧」（四角・線・菱形・字）と下の段と、押す所の当たり。字の幅だけは描く側に測らせる（`Measure`） |
| `gpui-view/` | GPUI で描く窓（`lotflow-gpui`）。触れたロットを浮かせる・押して選ぶ（もう一度で外す）・まとめた棒を押すとその作業の全ロット、は画面と同じ決まり |
| `ref-view/` | 比べる相手（`lotflow-ref`）。窓と同じ WebView（wry 0.57.0・tao 0.37.1。desktop の Cargo.lock と同じ版）で今の画面を描く。押すのは本物の道（`[data-lg-lot]` を押す → setPick → 描き直し） |
| `tools/gen_fixture.py` | 答えを決まった乱数で作る（`fixtures/scene.json` 82 ロット・`fixtures/max.json` 答えの上限 500 ロット／全 5082） |
| `tools/compare.py` | 両方を同じ手順で走らせ、表（`results/*/table.md`）・数（`results.json`）・並べた画（`*-side.png`。上が今の画面・下が GPUI）・違いの画（`*-diff.png`）を出す |
| `tools/fonts.conf` | クラウドで測るときだけ、両方の字体を Noto Sans CJK JP にそろえる（クラウドには Yu Gothic UI が無い） |

## 測る物

| 測る物 | 中身 |
|---|---|
| 起動〜最初の 1 枚 | 走らせてから最初の 1 枚を描き終えるまで（外の時計） |
| 押したときの CPU の時間 | ロットを押す・外すを 1 フレームに 1 回ずつ替え、替えてから描く物を出し終えるまで。WebView は JS で押してから lotgantt が返るまで（字の配置〈layout〉まで含む）、GPUI は状態を替えてから描く物を出し終えるまで（次のフレームを待つ間も含む）。どちらも、絵にする（ラスタライズ）時間は入らない |
| フレームの間 | 毎フレーム替え続けたときの、フレームとフレームの間（絵にする時間・画面の書き換えの間隔が入る） |
| 幅を替えたとき | パネルの幅を 100% と 70% で替える（並べ直しの重さ） |
| メモリ | 子プロセスも足した、そのアプリだけが持つメモリ（USS）。WebView は描く係・ネットの係のプロセスも入る |
| 見た目の違う点 | 選ばない／5 番目のロットを選んだ 2 つの画で、色の差が 10% より大きい点の割合。「1 px ぼかし後」は、字や形の縁の 1 px のにじみ（描く道具の違い）を除いた数 |

## 走らせ方

### クラウド・Linux（数は目安）

```bash
cd pilot/gpui
# 窓のない機械では仮想の画面と、ソフトの GPU（lavapipe）を使う
sudo apt-get install -y xvfb mesa-vulkan-drivers libwebkit2gtk-4.1-dev imagemagick x11-utils fonts-noto-cjk
Xvfb :99 -screen 0 1920x1200x24 &
export DISPLAY=:99 FONTCONFIG_FILE=$PWD/tools/fonts.conf TZ=Asia/Tokyo
cargo build --release -p lotflow-gpui -p lotflow-ref     # rust-toolchain.toml が 1.100.1 を使う
python3 -I tools/gen_fixture.py fixtures/scene.json 26   # 置いてある物を作り直すとき
python3 -I tools/compare.py --out results/cloud --runs 5 --repaint 60
```

クラウドでは GPU が無く、GPUI も WebView も CPU で絵にする（llvmpipe）。フレームの間（約 48 ms）はその遅さで、本物の PC の数ではない。

### Windows 11（本物の数。2160×1440・125% の PC で）

```powershell
cd pilot\gpui
# 1) Rust 1.100.1（rust-toolchain.toml で自動。初回だけ入る）と、組み立て
cargo build --release -p lotflow-gpui -p lotflow-ref
# 2) 測る（メモリを数えるのに psutil、画を撮るのに pillow）
py -m pip install psutil pillow
py -I tools\compare.py --out results\windows --runs 5 --repaint 60 --no-shot
# 3) 見た目を目で比べる（同じ所に重ねて出るので、1 つずつ）
.\target\release\lotflow-ref.exe  --fixture fixtures\scene.json --size 1200x560 --pick 5
.\target\release\lotflow-gpui.exe --fixture fixtures\scene.json --size 1200x560 --pick 5
```

- `--no-shot` を外すと画も撮って違う点を数える（ImageMagick の `magick` が要る）。Windows では GPUI の窓に Windows の題の帯が付くことがあり、
  左上 (0,0) から撮る画がずれるので、まずは目で比べる。
- 字体は両方とも本物の Yu Gothic UI を使う（`FONTCONFIG_FILE` は要らない）。
- GPUI は Windows では DirectX 11 で描く。窓を出すたびに 1 回目だけシェーダーの用意で遅いことがあるので、`--runs 5` の中央値で見る。

### 1 つだけ動かす

```bash
./target/release/lotflow-gpui --fixture fixtures/scene.json --size 1200x560   # 触れる・押すを試す
./target/release/lotflow-gpui --measure ; ./target/release/lotflow-ref --measure   # 字の幅の測り方の違いを見る
```

## 写せていない所（試作の外）

- 探す欄（キーで探す・Enter で選ぶ）: 形だけ。打つ・候補（datalist）・当たらないときの知らせは無い
- 触れたときの説明（SVG の title の吹き出し）・押す所の手の形の指（cursor）
- Esc で外す・選んだ札の × で外す・何本も選んだときの札を押して 1 本に絞る（札の形は出す）
- 工程表（表し方 steps）・経過時間の軸（axis: elapsed）・色分けの替え方（工程ごと・列の値ごと）・ロットの並べ方（LT の長い順・キーの順）
- 下の段がはみ出したときに図を縮めて描き直す 2 回目（lotgantt の fit）
- 薄くしたロット（不透明 18%）は、SVG の「まとまりごとの不透明」ではなく 1 つずつの不透明で描く（重なった所がわずかに濃い）
- 字の縁取り（halo）は、字を 8 方向にずらして重ねて描く（SVG の線の縁取りと同じではない）

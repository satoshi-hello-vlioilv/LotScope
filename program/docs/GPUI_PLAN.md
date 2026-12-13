# 画面を GPUI（Rust）へ移す進め方（段 G0〜G8）

利用者の頼み（2026-12-12）: 「GPUI でフロントエンドも Rust にして Rust 1 本化を進めてください」。
進め方は 6 案を別のエージェントが採点して決めた（`program/tools/ui-proposals/2026-12-gpui-plan.json`。rule 2026-11-06。
1 位 B「並べて育てる」59.3 点に、採点の指摘 first_fixes 1〜14 を入れた形）。GPUI の環境とトラブル事例は `GPUI_PORTING_GUIDE.md`。

## 決め

- **並べて育てる。** 画面の箱 `desktop/ui`（GPUI）を main で段ごとに育てる。製品の exe は、全部のタブがそろうまで今の窓（Tauri・WebView）のまま。
  最後の段（G8）で exe を GPUI に差し替え、Web の画面・Tauri・Web の評価関数を消す。
- **中身は 1 つ。** 画面は今の `/api/…` を HTTP でなく関数で呼ぶ（`ls_ui::api`。`lotscope_core::shell::dev_route` と同じ振り分け）。答えの JSON の形は変えない。
- **答えの字は組み立てによらない（段 G0）。** GPUI（gpui-pre 0.3.16 と gpui-pre-http-client の Cargo.toml）は serde_json の `preserve_order` を必ず入れる。
  cargo は 1 つの組み立ての中で feature を合わせるので、そのままでは lotscope_core の `serde_json::Map` も鍵を送った順で持つようになる。
  評価関数（全部の試験を preserve_order あり・なしで流す: `cargo test --features serde_json/preserve_order`）で、あり の形は 14 本が落ちた
  （presence の書くファイルの鍵の順・焼いた本の詰め方・場面の指紋・place の写す順・view_preset の calcAdd の順。どれも答えの字か書くファイルが変わる）。
  採点の指摘（出す所で並べ直す・回す所を直す）では書くファイルと配列の順まで追い切れないので、**中身は serde_json の写しを別の名で使う**
  （`desktop/vendor/serde_json`。crates.io の 1.0.157 をそのまま写し、包みの名だけ `lotscope-serde-json`。lib の名は `serde_json` のまま）。
  名が違うので GPUI の preserve_order は写しに届かず、中身の Map は今までどおり鍵の字の順。`ls_ui` の試験 `the_core_keeps_sorted_keys_under_gpui`
  が `lotscope_core::shell::json_keys_sorted()` で見張る（中身を crates.io の serde_json に戻すと落ちる変異を確かめた）。
  写しは `program/tools/vendor-serde-json.py --take 版` で取り直す（Cargo.toml を作り、ファイルの指紋を `SOURCE.json` に書く）。門
  `tests/test_vendor_serde_json.py`（`--check`）が、写しが取った時のまま・包みの名が替えてある・版が Cargo.lock の serde_json（GPUI の側）と
  そろう、を見る（GPUI の側だけが上がって脆弱性の直しが中身に届かない、を止める）。`--check --registry` は手元の cargo の控えの同じ版と中身を比べる。
- **作業区。** `desktop/Cargo.toml` を作業区の頭にし（members = 中身と `ui`）、Cargo.lock は 1 つ。default-members は中身だけで、今の `cargo build・test・clippy`
  （製品の Tauri の exe）に GPUI と preserve_order を混ぜない。`ui` は `-p lotscope-ui` で別に流す。
- **Tauri は窓（bin）だけ。** `lotscope-desktop` の feature `window`（既定で入る）が Tauri を入れる。中身だけを使う `ui` は `default-features = false`。
- **Rust 1.100.1。** GPUI 0.3 系は 1.97 で組めない。手元と CI を一緒に上げた（前の版 v3.117.3 の窓を組む段だけは、その版を作った 1.97.0 のまま）。
  上げて変わった所: 名前の比べ方の表（`key_split_table.rs`。1.100 の std の新しい表が足した 5 字）、clippy の新しい決まり 3 件（bundle.rs・
  bake_selftest.rs・sysproxy.rs〈Windows だけ〉）。GPUI が新しい版を求めるので、Cargo.lock の Tauri の側の部品（icu_*・tinystr・yoke・zerovec・
  toml 0.8.2→0.8.23・toml_datetime など。proc-macro-crate は 2.0.2→2.0.0 に下がった）も動いた（中身はどれも使わない。icu は GPUI の
  icu_locale_fallback 2.4 が求め、`--precise` で前の版に留められない）。製品の exe の部品が変わるので、Windows の CI（windows-test・windows-exe・
  nt の表・前の版の窓）が通ってから main に入れる。`desktop/rust-toolchain.toml` が版を留める。
- **画面と中身の間は字で渡す。** 製品の exe には serde_json が 2 つ入る（中身の写しと、画面の側の本物）。2 つの Value は型が違うので、
  画面は中身の答えの字（バイト）を読み直す。G1 で大きな答え（一覧の全部の行・ダッシュボード）の読み直しの時間を測り、重ければ道を考える。
  **測った（版 3.156.0。手元 4 コア・release）:** 品質の一覧の全部の行（場面の 1500 行・1.3 MB）は中央 11 ms（1 行 約 7.5 µs）、
  ダッシュボードの問い合わせ（8 KB 以下）は 0.1 ms 未満。G1 では道を変えない。一覧が数万行になる G3 で測り直す（10 万行なら 約 0.75 秒の見込み。
  重ければ答えを中身の型のまま渡す道を考える）。測りは `examples/vm_dump.rs` が場面の答えで毎回出す（debug の数）。
- **組み立ての時間（手元 4 コア）。** `ui` の箱と撮影の道具の初回の組み立て 約 3 分、撮影（3 つの大きさ）約 14 秒。

## 段

| 段 | 中身 | 様子 |
|---|---|---|
| G0 | 土台（画面なし）: Rust 1.100.1・名前の比べ方の表・preserve_order の割れを閉じる・Tauri を中身から外す・作業区・`ui` の骨組み（問い合わせの口・色と字・撮影の道具）・この文書 | 版 3.155.0 |
| G1 | 枠（見出し帯・タブ・出さないタブ〈/api/sources・/api/access/me〉・覚え〈/api/ui-state〉）・ダッシュボードの表示（場面にあるパネルの種類だけ。組む所・明細なし）・グラフの共通部品・撮影の場面と案の口 | 版 3.156.0 |
| G2 | ダッシュボードの組む所・明細（ドリル）・スライサー | G2a（スライサー・面・選ぶ面・右クリック・絞る）は版 3.157.0。G2b 明細・G2c 組む所はまだ |
| G3 | 品質の一覧・カード（仮想スクロール・列・絞り込み・色付け・Excel に出力） | まだ |
| G4 | 集計表・グラフ（ピボットのドラッグ） | まだ |
| G5 | 実績・仕掛・スケジュール | まだ |
| G6 | 転写・ピッチ計算（3D の計算の考え方） | まだ |
| G7 | マスタとマスタ管理 | まだ |
| G8 | 窓のこと（起動画面・1 つだけ起動・更新・配布・ショートカット・自己診断）と入れ替え。Web の画面・Tauri・Web の評価関数を消す | まだ |

## 段 G1 でしたこと（版 3.156.0）

- **見せる値と描く所を分けた。** `ls_ui::model`（答えの JSON → 見せる値。描かない・窓が要らない・試験と書き出しができる）と `ls_ui::view`（描くだけ）・
  `ls_ui::widgets`（共通の部品: 色・字の幅・影・線の絵・札・ボタン）。見せる値は `model::screen` の `head`（見出し帯）と `dash`（ダッシュボード）。
  数の字（`model::fmt`）は今の画面の `toLocaleString`（最短の桁で四捨五入）と `toFixed`（2 進の正確な値で四捨五入）の違いまで写した。
- **移した物。** 見出し帯（名前・版・タブと印 7 種・詰め方〈そのまま → 詰めた形 → ほか N ▾〉・出さないタブ・状態の札・自分の札・マスタ管理・アプリ・終了）、
  ダッシュボードの道具の段（ボードを選ぶ札・時刻・引き直す・編集）と絞りの段（期間・月・日付・設備の札）、パネルの升（12 列・行の高さ）と枠（強調・注意の札・
  絞る・組む）、中身 4 種（数字・横棒・時の縦棒・合わせた表〈列の幅は今の画面の fitWidth と同じ順: 普段 → 狭い形 → もっと狭い形〉）。写している間の引き直し・1 分ごとの引き直し。
- **後の段に回した物。** 押すと何が起きるか（ボードを選ぶ・編集・絞りの段・絞る・組む・明細）は G2。押すと道具の段に「後の段で移します」と出す（何も起きない形にしない）。
  場面に無いパネルの形は「この形は後の段で移します」と出す。道具の段の明細の案内（数を押すと明細）は、明細と一緒に G2 で出す（押しても明細が出ない段で案内だけ出さない）。
  ボタンの説明（title。「アプリ」の「ショートカットが欠けています」など）も、ホバーの動きと一緒に G2。
- **アプリの点。** 見出し帯の「アプリ」の右上の黄の点（今の画面の `app.js` の `paintAppDot`: この PC のショートカットが欠けている知らせ）は、
  窓の `GET /__desktop/install` の答えから見せる値 `app_dot` を作る（`model::screen::shortcut_missing` は `shortcutPlaces` と同じ決め）。撮影の場面の作り物の答えは、
  Web の撮影（`ui-harness.mjs`）と GPUI の道具（`examples/common/scene.rs`）が同じ表 `program/tests/fixtures/scene_install.json` を読む。
- **数字と表の見出し（採点し直しで見つかった違い）。** 数字の数が入るかは、今の画面と同じく行の高さ（横に並べる形 1・縦 1.05）で見る
  （字体の上下の幅で見ると、Noto Sans CJK JP は 1.45em あり、1280 の 1 段のパネルで数が Web より 4px 小さかった）。合わせた表の見出しは太字
  （今の画面の th はブラウザの既定で太字）。列の幅の見積もりも太字で測る。
- **引き直すの印。** 今の画面は字の「↻」で、字体ごとに形が違う（Noto Sans CJK JP では小さく潰れて「υ」に見えた）。GPUI は線の絵（`widgets::Icon::Refresh`）にした。
- **採点。** 作った後は今の Web と同じ 78.9 点（減点 0。`program/tools/ui-proposals/2026-12-gpui-g1-dash.json`）。80 点に届かない所は今の Web から
  受け継いだ所（1728 の横棒・数字のカードの右の空き、「組む」「組んだまま」の分かりにくさ、「絞る」と「組む」の形の違い）で、利用者がこの形で受け入れた（2026-12-12）。
  **ダッシュボードの改良は G2 の後に回す**（押した後の動きがそろってから、CLAUDE.md の流れ 1〜7 を GPUI の案の口で回す。Web の画面は凍らせたまま）。
- **残る違い（G3 で表をまとめて移すときに直す）。** 合わせた表の狭い形（1280）で、余った幅の配り方が Chromium の表の自動の幅と少し違う
  （GPUI は列の幅に比べて配るので、直の外・計の列が Web より広く、設備の名と棒の列が狭い。崩れ・切れは無い）。表の行が Web より少し高く、
  表の下端がカードの下端に近い（1280 で下の空き 約 13px・Web 約 32px。画像の px）。ほかに小さな違い（減点なし）: 字を「…」で切る位置・「…」の字の形、
  上の帯のタブの幅（1536 で右端が Web より約 23px 左）、引き直すの印の形（円に近い矢印・Web は開いた弧）。
- **字体。** GPUI（cosmic-text）は Chromium と違い太字を合成しない。Linux の撮影は太字の書体がある Noto Sans CJK JP（`fonts-noto-cjk`）を使う
  （IPA フォントは普通の太さしか無く、見出し・数の太字が細く出た）。Windows は今の画面と同じ Yu Gothic UI（太字あり）。
- **突き合わせの評価関数。** `program/tools/gpui-vm-check.mjs`: `examples/vm_dump.rs` が書いた見せる値と、同じ場面の Web の画面の DOM の字を、
  3 つの大きさで比べる（見出し帯・道具の段・絞りの段・パネルの題・添え書き・注意の札・中身の字。時刻と版の数字は伏せる）。合った形は
  `program/tests/fixtures/gpui_vm_dash.json` に焼き（`--bless`）、いつもそれとも比べる（G8 で Web を消しても残る）。変異 6 つ（タブの名・表のセル・単位・
  値の札・注意の札・選んだ札）で落ちることを確かめた。check-all の `--ui` と CI（ci.yml の gpui）が流す。
- **凍らせる門。** `program/tests/test_gpui_frozen.py`: ダッシュボードのタブの JS・CSS 9 つ（dashboard*.js・dashboard.css）の指紋。直したら GPUI にも入れて
  突き合わせの事例を足し、`cd program && python -m tests.test_gpui_frozen --write`。
- **Windows の確かめ。** `desktop.yml` の `gpui-dev`: 自己診断 `examples/diag.rs` を release で組み、本物の窓（DirectX）で、起動の速さ（最初の絵・読み込み完了）・
  字体（入っているか・普通と太字の幅）・拡大率を測って成果物 `gpui-windows` に置く。Linux も CI（ci.yml の gpui）が画面の無い X の本物の窓で流す。
  CI の機械の画面は 100% なので、125% は撮影（窓を出さずに 1.25 倍）で見る。利用者の PC での確かめは G8 の前に 1 回。
- **案の口。** `ls_ui::variant`（`--variant 案.json`。`{"name": "案の名", "knobs": {"つまみ": 値}}`）。撮影の道具が画面に渡し、部品がつまみを読む。
  今あるつまみ: `panel.radius`（パネルの角の丸み。既定 10）。改良の案を GPUI の現物で撮るときに、案ごとにつまみを足す。

## 段 G2a でしたこと（版 3.157.0）

- **移した物。** 帯のスライサー（期間・月送り・日付・設備グループ・すべて・× 外す・出す物・OFF）と、その面（設備…・日付の暦〈打つ欄も〉・スライサー ▾）。
  ダッシュボードを選ぶ面（セット・★・消す・外す・戻す・「セットとして保存…」）とセットのタブ。パネルの右クリックのメニュー。
  パネルを絞る面（`model::dfilter`・`view::dfilter`・`view/dash/filter.rs`: 設備・期間・値と条件の畳める段、絞っている列の札、すべて外す・完了）と、
  その中の「値で絞る」部品（`model::vfilter`: 今の画面の value-filter.js と shared.js の比べ方 18・* ? の読み方の 1 行・件数の帯・検索と
  「いまの選びに足す」・条件 2 つまで）。パネルの「絞る」の字（絞り込み n）と、見出しの下の絞り込みの札（× で 1 つずつ外す）。
  設備を 2 台以上選んだ数字のパネルの「設備ごとに並べる」（`panel::facets`。格子の列の数・入らない設備の知らせ・色は今の画面と同じ決め）。
- **効かせ方。** 面の字はその場で描き直し、パネルの引き直しと覚えの書き込みは、続けて変えた最後から 0.3 秒後に 1 回（打つたびに問い合わせない。
  今の画面は値で絞る部品が 0.12 秒〈打つ字は 0.35 秒〉、面がさらに 0.2 秒待つ）。待つ間は問い合わせの口に「待っている」と控え（`Api::hold`）、
  面を閉じる・別のパネルの面を開く前に待っている変更をすぐ効かせる。
- **共通の部品。** 打つ欄は `widgets::text_field`（書き換える所: 琥珀の枠）と `plain_field`（選ぶ面の中: 線の枠・白）、チェックは `checkbox_in`
  （色と大きさ。値で絞る部品は藍緑の 15）、選ぶ欄は `select_box`・`select_list`・`select_opt`（名前の欄を押すと下に選びが開く）。
- **押す操作の突き合わせ。** `program/tools/gpui-vm-check.mjs` の筋書き（`program/tests/fixtures/gpui_dash_acts.json`）を 61 本・3 つの大きさで、
  Web と GPUI で押して字の形を比べる。手は 押す・`right:`（右クリック）・`key:`（Esc）・`type:名前=字`（欄を押して全部を消し 1 字ずつ打つ。名前と字は
  最後の「=」で分ける）・`pick:名前|値`（選ぶ欄を開いて選ぶ）。押せる物が送る箱の中で隠れていれば、道具が箱をホイールで送って見せてから押す
  （`probe` が置き場と一緒に見えている範囲を控える）。作る間の口: `--only 字`（名前に字を含む筋書きだけ）・`--web-shots フォルダ`（Web の画面を撮る。
  GPUI は `examples/shoot` の `act<n>`）。
- **意図して Web と違う所（今の画面の描き直し忘れを写さない）。** どれも、効いている絞り込みは同じで、GPUI の方が今の状態をすぐ見せる。
  筋書きは、Web も描き直す手を 1 つ足してから比べる。
  1. 暦の「から」を打つと、GPUI はすぐ暦の印に出す（Web は日を押すまで前の印）。
  2. 期間の数を打つと、GPUI は段の見出しの要約（直近 n 日）がすぐ変わる（Web は次に描き直すまで前の数）。
  3. 条件の値を打つと、GPUI はすぐ「この列の絞り込みを外す」を出す（Web は次に描き直すまで出ない）。
  4. 絞る面を開いたままパネルの見出しが描き直ると、Web は面が窓の左上へ飛ぶ（基準の札を見失う）。GPUI は札の下のまま。
  5. 面の中の字（札・段の要約・状態）は、GPUI は押したその場で替わる（Web は 0.12〜0.35 秒後）。
- **後に回した物。** 「設備ごとに並べる」のグラフ・表の形（小さな図の縦軸をそろえる形と一緒に。押すと「この形は後の段で移します」）・
  色の組（書式の palette。組む所と一緒に G2c）・絞る面の「パネルの条件にする」（編集のときだけ出る。G2c）。
- **G2 の後の改良で見る所（どちらの画面も同じ）。** 1280 では、絞り込みの札の段がパネルの中身の高さを取り、1 段の数字のパネルで
  「設備ごとに並べる」の数が見えなくなる。

## 並べている間の決まり

- **移し始めたタブの Web の画面は凍らせる。** 段 Gn で移し始めたタブの JS・CSS は、その段の PR から画面の改良（CLAUDE.md の流れ 1〜7）を Web では回さない。
  不具合の直しだけは Web と GPUI の両方に入れ、その形を突き合わせの評価関数の事例に足す。まだ移していないタブの改良は続けてよい。
- **突き合わせの評価関数。** GPUI の画面を「答えの JSON → 画面に出す値（view model: 字・並び・色の札・状態）を作る関数」と「描く所」に分け、
  view model を窓を出さずに試験で取り出す。Web は ui-harness の同じ状態（同じ場面・TPA_DASHBOARD_NOW）で DOM の字を取り出し、空白・数の書式・並びを
  正規化して比べる（画素では比べない）。比べ終えた view model の答えは焼いた表に残し、G8 で Web を消しても確かめが残るようにする。
- **画面の JS の計算**（num-format.js・pivot-calc.js・list-formula.js・value-filter.js・並べ替え・スライサー）は、そのタブの段で Rust に移すとき、
  `num_expr_cases.json` と同じ形の人の事例の表を JS と Rust の両方で流す。
- **改良の道具。** `ui-variants.mjs` は CSS と DOM の組み替えで案を再現するので GPUI では効かない。G1 で撮影の道具（`desktop/ui/examples/shoot.rs`）に
  場面と案（部品の引数・帯の並びを替える関数）を受ける口を作り、`ui_score.py` と CLAUDE.md の流れ 1〜7 が GPUI の撮影で回るようにする。
- **Windows の確かめ。** G1 から Windows の CI で GPUI の開発用 exe（配らない）を組み、窓を出す自己診断を流して字・125%・起動の速さを測る。
  利用者の PC での確かめ（IME・見た目）は G8 の入れ替えの前に 1 回。

## GPUI に同じ物が無い機能（段ごとに代わりを決めてから移す。決めずに消さない）

| 機能 | 今 | 代わりの候補 | 段 |
|---|---|---|---|
| 3D の計算の考え方 | explain3d.js（1,057 行）・three.js | 2D に投影して描く／wgpu を直接 | G6 |
| 印刷 | hardcopy.js の window.print | Windows の印刷か、PDF・画像の書き出し | G3〜G6 |
| Excel の書き出し | xlsx-writer.js | Rust で書く（中身に移す） | G3 |
| ピボットのドラッグ | pivot-dnd.js | GPUI のドラッグ（on_drag・on_drop） | G4 |
| 仮想スクロール | virtual-rows.js | uniform_list | G3 |
| 日本語の入力 | 入力欄（IME） | gpui-component の入力欄 | G1〜 |
| LotDsp の調べる道具の頁 | lotdsp_link.html（/lotdsp-link） | 既定のブラウザで開く／GPUI の画面 | G7 |

## 画面の覚えの引き継ぎ

今の画面は `tpa.` で始まる覚え（localStorage。`shared.js`・`app.js`・`dashboard-editor.js`・`lotlist*.js` など約 40 の鍵）を、変わるたびに
`/api/ui-state` の控えへ重ねている。GPUI の画面は同じ `/api/ui-state` の控えを読み書きする（WebView2 の作業場所は読まない）。
送り切る前に閉じた覚えだけは控えに無いので、G8 の入れ替えの版で今の窓が最後に送り切る形を確かめ、設定が消えない試験を足す。

## 進み具合の見方

この文書の「段」の表を段ごとに直す。段ごとに版を上げて `RELEASE` を書き直し、作った後の採点（画面は rule 2026-10-17 で前後の画像、
作りは 2026-11-06）を 1 回ずつ。

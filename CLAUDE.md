# CLAUDE.md

このリポジトリで作業するときの決まり（利用者が決めたこと）。

## 返答・報告・解説は、常に日本語で書く

利用者への返答は、どんなに短くても日本語で書く。英語に戻さない。対象は次の全て:

- 返答と解説
- 途中の一言（いま何をしているか）
- 状況報告（CI の結果、PR の状態、定期確認の結果、マージ、exe の配置）
- PR の説明

## push の決まり

1. **push の前に、手元で型・構文（typecheck）・lint・test をすべて通す（green にしてから push する）。**
   CI で初めて失敗に気づく push はしない。下の「push 前の確かめ」を通してから push する。1 つでも落ちていれば push しない。
   文書だけの変更でも同じ。確かめは 2 つの段に分ける（利用者が決めた。2026-12-02）:
   - **毎回の push の前は速い段**（`bash program/tools/check-all.sh 記録のフォルダ --fast`。型・構文・lint・Python の試験・配る ZIP の試験・
     窓の試験の全部の本〈焼いた本も〉）。
   - **版を出す前（PR を出す前・PR に版の最後の push をする前）は重い段も**（`bash program/tools/check-all.sh 記録のフォルダ --verify --ui`。
     速い段に、Windows の形〈nt-shape〉・CI に似せた形〈ci-shape〉・窓の通し〈verify〉・撮る道具と評価関数の 3 本〈ui: ui-check の list・dash と ui-eval-xss・narrow・dashwait〉を足した物）。
   - CI は今までどおり全部を流す（push のたびに）。重い段のうち、Windows の形は Windows の CI が本物で、CI に似せた形は CI の Linux が、窓の通しは
     CI の desktop-verify・windows-exe が流す。評価関数は CI の ui-eval の仕事が〔CI〕の印の本〈ui-eval-dashwait・xss も〉と全部の撮る状態をたどる確かめを流す
     （ui-eval-narrow〈約 9 分〉と ui-check の撮影は重い段〈--ui〉だけ。全部の評価関数は ui-all.mjs で手で流す）。
2. **レビューの指摘は、1 件ずつ直して push しない。まとめて直し、1 回で push する。**
   届いた指摘をすべて直し、「push 前の確かめ」を通してから 1 回だけ push する。

## push 前の確かめ（CI と同じ物を手元で）

リポジトリの最上位で実行する:

```sh
# 1. 型・構文（JavaScript・Python・Rust）
bash program/tools/js-check.sh   # import を使う .js はモジュールとして確かめる（node --check だけでは見逃す）。画面の JS の名と読み込み順の門 js-names.mjs も（版 3.145.0）
python -m compileall -q program
(cd desktop && cargo build --locked)
# 2. lint（Python・Rust）
ruff check program
(cd desktop && cargo fmt --check && cargo clippy --all-targets -- -D warnings)
# 3. テスト（Python の道具と台本・Rust）
(cd program && python -m unittest discover -s tests -t .)   # app を import しない試験（版 3.119.0 で program/app の .py を消した）
python -m unittest discover -s desktop/bundle -t desktop/bundle
(cd desktop && cargo test --locked --no-fail-fast)   # 表だけの形。落ちた本で止めず全部の本を流す（落ちた所を 1 回で全部見る。CI・check-all.sh も同じ）
```

- 上の 8 つは `bash program/tools/check-all.sh 記録のフォルダ --fast` で 1 回に流せる（速い段。版 3.131.0。窓の試験の本は `program/tools/cargo-par.py` が
  本を並べて流す〈cargo test と同じ本・同じ表だけの形。4 コアで流す 480 秒 → 約 130 秒〉）。`--fast` を外すと重い段も流す: 焼いた本を Windows の形
  〈nt-shape〉と CI に似せた逆の向きの 2 つの形〈ci-shape の runner・nopy〉で流し〈この形では cargo-test の段は焼いた本を外す。同じ本を 1 回の確かめで
  4〜5 回流さない〉、`--verify` は窓の通し〈verify.py update・local〉、`--ui` は窓の開発用サーバー〈examples/ui_serve〉を組んで ui-check の list・dash
  〈--states〉・ui-eval-xss・ui-eval-narrow・ui-eval-dashwait を流す。始める前に cargo の作業フォルダの古い試験の実行ファイル・incremental を消し、
  空きが 8 GB 未満なら始めない〈空きが尽きると窓の通しの取り込みの段が落ち、コードの割れと見分けにくい〉。段ごとの記録と、終了コード・
  Ran/OK/FAILED・test result のまとめ〈summary.txt〉を残す。時間（手元 4 コア・版 3.131.0 の測り）: 速い段 約 5 分（依存を組んである形。窓の試験の本 約 3 分）・`--verify --ui` の全部 約 42 分（前の版は 約 57 分）。
  背景で流すときは制限時間を 120 分にする（既定の 10 分で切られると結果が残らない）
- 版 3.119.0（段 ⑤）から、アプリの中身（Python）は無い。Python は作り手の道具だけに残る（ruff・compileall・app を import しない試験・独立の答え
  `tools/*-truth.py`・作り物の相手・焼く道具。cargo test の表だけの形も、独立の答えと作り物に標準の Python を呼ぶ）。利用者の PC には要らない
- 型検査の道具（TypeScript・mypy）は入れていないので、JavaScript・Python は構文の確かめで代えている。入れたら差し替える。Rust はコンパイラが型を確かめる。
- JavaScript の lint の設定は無い（2 は Python と Rust）。JavaScript のテスト（`npm test`）も、このリポジトリにはまだ無い。
- CI（`.github/workflows/ci.yml`）も同じ物を流す。ruff と Rust（clippy）は手元と同じ版に留めてある（ruff 0.15.20・Rust 1.97.0。
  版が上がると決まりが増え、手元で通った物が CI で落ちるため）。上げるときは手元と CI を一緒に上げる。
- `program` の中身を変えたら、版を上げて `cd program && python app_build.py --release` で `RELEASE` を書き直す（`tests/test_version.py` が止める）。
- 窓（`desktop/`。Tauri）を Linux で作るには WebKitGTK などが要る（`libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libxdo-dev libssl-dev`）。
- Windows だけのコード（`#[cfg(windows)]`）は Linux の確かめではコンパイルされない。変えたときは `rustup target add x86_64-pc-windows-msvc` のうえで
  `cargo clippy --target x86_64-pc-windows-msvc --all-targets -- -D warnings` も通す。窓全体が Linux から Windows 向けに組めないときは、その部分だけを
  `windows` クレートに頼る小さな作業用クレートへ写し、`cargo check --target x86_64-pc-windows-msvc` で型を確かめる。
- 起動・更新・配布の流れ（`desktop/src/install.rs`・`update.rs`・`distribute.rs`・`main.rs`）を変えたら、`desktop/bundle/verify.py` の通し
  （local・update・distribute）を本物の窓で確かめる（Windows は CI。手元の Linux では Windows だけの部分を差し替えて流す）。
- Windows の本物の WebView2 での自己診断は CI（`.github/workflows/desktop.yml`）が行う。手順の考え方は `program/docs/DESKTOP_MIGRATION_DESIGN.md`。
- 結果は**終了コードと「Ran … / OK / FAILED」の行で**読む。出力の最後の 1 行だけ（`tail -1` など）で判断しない
  （Python の試験は最後に ResourceWarning が出ることがあり、FAILED の行が隠れる。版 3.5.0 で、これを見落として CI で初めて失敗に気づいた）。
- 失敗が残っているときは push しない。直せない理由があるときは、push せずに利用者へ伝える。

## 改良するときは、別のエージェントが現物を撮って採点し、合格点以上の案に決める

UI/UX に限らず、何かを改良するときは、必ず次の順で設計する。案を文章だけで採点しない。案を作った者が自分の案を採点しない。
利用者に選んでもらうのを待たず、この流れで自律的に 1 案に決めて作る。

1. 今の物を撮り（`ui-check.mjs`）、画像を見て、何が使いにくいか・分かりにくいかを、画像で見えたことを根拠に挙げる
   （画面に出ない改良〈速さ・作り・保存の確かさ など〉は、動かして測った数を根拠にする）
2. 改良案を**最低 5 案**出す。案の方向（何で解くか: 置き場・見せ方・減らし方・流れの変え方 など）を並べ、偏っていないかを確かめる
3. **採点に渡す前に、案を作った者が自分で画像を見て確かめる**（利用者が決めた。2026-10-17）。案ごとに `ui-variants.mjs` で撮った画像
   （1728・1536・1280）を自分で開き、案の狙いどおりに見えるか・再現の崩れ（切れ・重なり・折り返し・空白・届かない操作）が無いかを見て、
   崩れていれば案の定義を直して撮り直す。確かめたこと・直したことは採点のファイルの回の `"self_check"` に書く（無ければ `ui_score.py` が判定しない）。
   作った後（6）も、採点に渡す前に自分で前後の画像を見て確かめる
4. 採点は**別のエージェント**（Agent。案を作っていない者）に頼む。採点する者は、自分で案ごとに画面を撮り（`ui-variants.mjs`）、
   画像の現物を直接見て採点する（画面に出ない改良は、自分で動かして測る）。採点の物差しは下の加点と減点。結果は採点のファイル（JSON）に書き、
   `ui_score.py` で合計と判定を出す
5. 1 位が**合格点以上**なら、1 位に決める（同じ点なら、重い分類の点が高い方）。合格点は**案出しの回によらず一律 80 点**
   （利用者が決めた。2026-10-17。前の「1 回目 95・2 回目 90・3 回目から 80 点」は、採点のファイルに `"rule"` が無い記録だけに使う）。
   採点のファイルには `"rule": "2026-10-17"` を書く
6. 合格点に届かないときは決めない。低い項目と減点を見直し、**案出しからやり直す**（5 案以上。前の回で効いた所は持ち越してよいが、
   新しい案を 3 案以上入れる）。採点はまた別のエージェントが、撮り直した画像で付ける。3 回目でも届かなければ、いちばん高い案に決め、
   足りない点とその理由を利用者に伝える
7. 決めた案を作ったら、作る前と後を `ui-check.mjs` で撮り、別のエージェントが同じ物差しで採点する（採点のファイルの `"built"`）。
   作った後も、合格点以上か、減点が残っていないかを確かめ、届かなければ直して撮り直す。比べた画像は比較のページ（Artifact）で見せる

**画面に関係のない改良（Rust 化・作り・速さ・保存の確かさ など）は、採点を 1 回ずつにする**（利用者が決めた。2026-11-06）:
案は 5 案以上を出し、別のエージェントの採点は **1 回だけ**。合格点に届かなくても案出しをやり直さず、1 位の案に採点の指摘（割れ・落とし穴・足りない所）を
直して入れた形で作る。作った後の採点も **1 回だけ**で、見つかった割れはすべて直し、その形を突き合わせの試験（Python の答えと窓の答えを比べる評価関数）に
足して、試験が通ったら終わりにする（採点し直さない）。採点のファイルには `"rule": "2026-11-06"` を書く。画面の改良（UI/UX）は上の 1〜7 のまま（最大 3 回）

**加点**（100 点満点。4 分類・11 項目を 0〜10 で付け、重みを掛けて足す）

| 分類 | 項目（重み） |
|---|---|
| わかりやすさ（32） | 順序（8: 目と手が使う順に流れる）・チャンク（8: まとまりが一目で分かれる）・階層化（8: 最初に見る物が 1 つ・主と従の差）・視覚化（8: 数・状態を形・色・位置で見せる） |
| 使いやすさ（30） | ステップ数（10: 目的までの手が少ない）・考えさせない（10: 探させない・思い出させない・推測させない）・直感的（10: 見た目どおりに動く・慣れた型） |
| 統一感（20） | 形と色（10: 同じ物は同じ形・同じ色）・言葉と置き場（10: 同じ物は同じ言葉・同じ場所） |
| 美しさ（18） | 整列・余白・釣り合い（9）・色と文字の調子（9: 色数・強弱・読みやすさ） |

**減点**（見つけた所ごとに引く。どの画像のどこで見たかを書く）: 機能が消える・届かない −10、見切れ・はみ出し −5、重なり −5、
想定外の折り返し（1 段のはずが 2 段・ボタンの字が折れる） −3、読みにくい字（11px 未満・コントラスト 4.5 未満の本文） −3、
要らないスクロール −3、状態が見えない −3、前より手が増える −2／手、色だけで区別 −2

```sh
node program/tools/ui-check.mjs 出力フォルダ                                         # 今の画面（作った後の前後比較にも）
node program/tools/ui-variants.mjs 出力フォルダ 案の定義.mjs --states list,grouped,calc   # 案ごとの画面と、全案を並べた一覧
node program/tools/ui-variants.mjs 出力フォルダ 案の定義.mjs --view 1536x864        # フル HD・125% でも
node program/tools/ui-variants.mjs 出力フォルダ 案の定義.mjs --view 1280x720        # 表示の下限（フル HD・150%）でも
python program/tools/ui_score.py 採点.json                                            # 合計（加点−減点）・合格点の判定・次にすること
```

- 道具は Inventor のリポジトリの同じ名前の道具を、このアプリに合わせて移した（開発用のサーバーは窓の答えの係〈`desktop/examples/ui_serve.rs`。版 3.118.2 から。場面は `tests/ui_window_scene.py`〉で、試験用の品質データ 1500 行で起こす。前の Python の開発用サーバーは版 3.119.0 で消した。
  撮る状態は `ui-harness.mjs` の `STATES`（名前と並びは下の索引。何を撮るかは STATES の各行のコメント。前の状態の積み重ねが要る状態は `--from` の状態から撮る）。
  試験用の作業実績は設備 12 台で、1 台はファイルが見つからない・1 台は更新が止まった形。ANF は焼鈍炉の形（1 回の作業が 20〜50 時間・作業終了の時刻は年月日時分秒の列だけ・
  書き忘れ 2 回・いま炉の中）。勤務体系は全設備共通の交替勤務(1,2,3直) と CR2 だけの 4,5直。設備グループは「ライン別」に CR ライン と L ライン。仕掛は 1,200 ロット。
  ダッシュボードの「前日」は、試験データの日に合わせて 10/2。最初の画面はダッシュボードなので、撮る頁は頁の印 `#screen=list` で一覧から始める〈ui-harness.mjs の newPage〉）
- 評価関数と撮る状態の索引（版 3.131.0。前はここに 1 本ずつの説明を書いていた〈約 52 KB〉。今は道具の頭のコメントと `ui-harness.mjs` の STATES と
  試験と道具の目録 `program/tests/fixtures/test_catalog.json` から作る。直すのは道具の頭のコメント・STATES・目録で、索引は
  `python program/tools/catalog.py --write-claude` で作り直す。`tests/test_catalog.py` が、索引が作った字と同じ・目録に全部の試験と道具がある・
  どれにも今ある流れる所〈check-all の段・CI の段・ui-all・使い手〉がある・消した試験に守っていた事の証し〈covered_by〉と変異の記録がある、を見る。
  ファイルの単位にならない試験〈lib・bin の中の試験など〉は、目録の guards の節に `道#関数` の名で、理由〈why〉・変異の記録〈mutation〉と一緒に書き、門〈catalog.py〉が関数の名と記録を見る〈版 3.133.0〉）。
  評価関数は `node program/tools/ui-all.mjs 出力フォルダ --jobs 3` で全部を流す（約 30 分。版 3.131.0 から、撮る状態に進めなければ〈ui-harness.mjs の walk〉
  どの道具も終了コードが 0 でない。版 3.135.0 から、本ごとに一時の置き場〈短い名の tpa-all-* を TMPDIR・TEMP・TMP〉を渡し、通れば消し、落ちた回と
  `TPA_KEEP_WORK=1` の回は残して道を table.md と標準出力に書く。本は一時の置き場を自分で作らない〈ダウンロード・取り込みは ui-harness.mjs の download・upload〉）。〔CI〕の印の本は CI の ui-eval の仕事でも流れる（利用者が決めた。2026-12-02。本は目録の runs の `ci:ui-eval` で選ぶ）。
  値の計算の式の読み方は、画面（num-format.js）と窓（num_expr.rs）で同じ事例の表（`tests/fixtures/num_expr_cases.json`）を突き合わせる（`num-format-check.mjs`・
  Rust の num_expr の試験）。どれも終了コード 0 で OK

<!-- catalog-index（python program/tools/catalog.py --write-claude が目録・道具の頭のコメント・STATES から作る。手で直さない） -->

評価関数（本物の画面で流す ui-eval-* 79 本。ui-all.mjs が全部を流す。〔CI〕は CI の ui-eval の仕事・〔check-all〕は check-all.sh --ui でも流れる。説明は各ファイルの頭のコメントの 1 行目、確かめの全部はファイルの頭のコメント）:

- `ui-eval-abcrank.mjs`（版 3.51.0）: ABC 分析を A・B・C の 3 つに限らず、A からアルファベットを付ける）。
- `ui-eval-allrows.mjs`（版 3.56.0）〔CI〕: 一覧とカードで、絞り込み・並べ替えに当たる全部の行を、ページで止まらずに見られる。
- `ui-eval-calcpivot.mjs`（版 3.121.0）: 計算列を集計表・グラフとダッシュボードで使う。
- `ui-eval-capacity.mjs`（版 3.103.0）: 設備の実力の評価関数。
- `ui-eval-cardform.mjs`（版 3.55.0）: カードの設計。
- `ui-eval-colfilter.mjs`（版 3.45.0）: 一覧の列の値で絞る。
- `ui-eval-colmenu.mjs`（版 3.44.0）: 表示列の窓の、作った列を消す・右クリックのメニュー。
- `ui-eval-colsort.mjs`（版 3.42.0）: 列の幅の取っ手と、計算列の並べ替え。
- `ui-eval-convbackup.mjs`（版 3.125.0）: 変換表の履歴と戻す。
- `ui-eval-convcols.mjs`（版 3.44.0）: 変換表の入力の「当てる列」を、取り込んでいるデータの列から選ぶ。
- `ui-eval-convedit.mjs`（版 3.44.0）: マスタの変換表の入力のしやすさ。
- `ui-eval-convio.mjs`（版 3.43.0）: マスタの変換表の版 3.43.0。
- `ui-eval-convmany.mjs`（版 3.124.0）: 変換表の当てる列が多い・名前が長いときに切れない
- `ui-eval-dash8.mjs`（版 3.48.0）: ダッシュボードの 7 つの改良を本物の画面で確かめる。
- `ui-eval-dashboard-more.mjs`（版 3.39.0）: ダッシュボードの改良を本物の画面で確かめる。
- `ui-eval-dashboard.mjs`（版 3.37.0）〔CI〕: ダッシュボード。
- `ui-eval-dashbuild.mjs`（版 3.69.0）: ダッシュボードのパネルの「組む」ボタンの意味と挙動。
- `ui-eval-dashcalc.mjs`（版 3.45.0）: ダッシュボードの数の計算と単位。
- `ui-eval-dasheq.mjs`（版 3.69.0）: ダッシュボードの組む所の「設備」で、その元のすべての設備を選べるか。
- `ui-eval-dashflow.mjs`（版 3.140.0）: ダッシュボードの縦に並べる型。
- `ui-eval-dashfmt.mjs`（版 3.43.0）: ダッシュボードの版 3.43.0。
- `ui-eval-dashlink.mjs`（版 3.40.0）: ダッシュボードの版 3.40.0を本物の画面で確かめる。
- `ui-eval-dashmenu.mjs`（版 3.44.0）: ダッシュボードの右クリックのメニュー。
- `ui-eval-dashopscol.mjs`（版 3.73.0）: ダッシュボードのガント・ABC で作業開始・作業終了の列を選ぶと、その列で数える。
- `ui-eval-dashperiod.mjs`（版 3.69.0）: ダッシュボードの期間の種類。
- `ui-eval-dashsave.mjs`（版 3.49.0）: ダッシュボードの保存先と ABC 分析の負荷の見積もりを本物の画面で確かめる。
- `ui-eval-dashscroll.mjs`（版 3.74.0）: ダッシュボードの組む所で、設備を選ぶ面を下へ送ってチェックしても、送り位置が戻らない。
- `ui-eval-dashslice.mjs`（版 3.41.0）: ダッシュボードの版 3.41.0。
- `ui-eval-dashstyle.mjs`（版 3.69.0）: ダッシュボードの色の組・スタイル・見せ方。
- `ui-eval-dashunit.mjs`（版 3.92.0）: 本物の画面で、ダッシュボードの次を 3 つの大きさで確かめる。
- `ui-eval-dashwait.mjs`（版 3.97.0）〔CI〕〔check-all〕: 「くるくるとバーの両方出るのがうっとうしい。
- `ui-eval-dashwidth.mjs`（版 3.45.0）: ダッシュボードの組む所の幅。
- `ui-eval-drill.mjs`（版 3.141.0）〔CI〕: 明細の分析。
- `ui-eval-dslicer.mjs`（版 3.52.0）: ダッシュボードのスライサーで日付を変える・帯の ON/OFF と編集・パネルに自由なスライサー）。
- `ui-eval-equiporder.mjs`（版 3.28.0）: 作業実績の設備のタブの並び替え。
- `ui-eval-excel.mjs`（版 3.20.0）: 一覧の「Excel に出力」が、いまの絞り込みに当たる全件を表示列の見え方のまま出すか。
- `ui-eval-formats.mjs`（版 3.28.0）: 共有の書式に、絞り込みの状態と並べ替えを入れて置き、当てると戻るか。
- `ui-eval-formula.mjs`（版 3.22.0）: 表示列の「この列の作り方」の窓。
- `ui-eval-ime.mjs`（版 3.46.0）: 絞り込み・検索の欄で日本語入力ができるか
- `ui-eval-join.mjs`（版 3.53.0）: データ元の結合と、見出しの「マスタ」のタブ。
- `ui-eval-json.mjs`（版 3.120.0）: JSON の列を分ける窓と、分けた表をダッシュボードで合計する道JSONデータ列に対応してほしい」）。
- `ui-eval-kpimeta.mjs`（版 3.96.0）: 数字のパネルの「④ 置き方 → 期間・元の置き場」が、
- `ui-eval-labels.mjs`（版 3.47.0）: グラフの字を、余白があるのに「…」で切っていないか。
- `ui-eval-longterm.mjs`（版 3.136.0）: 長期推移・設備の実力のグラフと、積み上げを一時的に合計にする切り替え。
- `ui-eval-marks.mjs`（版 3.21.0）: 色付けと、ロット番号の横の虫眼鏡。
- `ui-eval-masterpin.mjs`（版 3.34.0）: 全員のマスタの置き場を画面で見せ、直せるか。
- `ui-eval-narrow.mjs`（版 3.32.0）〔check-all〕: 狭い画面・大きい表示倍率でも画面が崩れない。
- `ui-eval-numwarn.mjs`（版 3.106.0）: 配った設定の数の設定が数でないときの知らせ。
- `ui-eval-pathfit.mjs`（版 3.54.1）: 「参照…」の窓が、欄の位置によらず窓に収まる
- `ui-eval-pathpick.mjs`（版 3.29.0）: フォルダ・ファイルの欄の補助。
- `ui-eval-pivot-charts.mjs`（版 3.27.0）: 集計表・グラフの形を 14 に増やした所と、すぐに見る
- `ui-eval-pivot-month.mjs`（版 3.26.0）: 集計表・グラフの 月ごと・月で区切る・月を ◀ ▶ で送る・数値ラベル・組み方のプリセット
- `ui-eval-pivot.mjs`（版 3.23.0）: 集計表・グラフと、作業実績の右の日・直の表の「合計する列」、表示の状態の保存。
- `ui-eval-pivotdnd.mjs`（版 3.50.0）: 行・列・値の札を引いて組み替える。
- `ui-eval-popovers.mjs`（版 3.28.0）: 道具の行から開く浮かぶ面が、画面に収まり横に送らずに読めるか。
- `ui-eval-profile.mjs`（版 3.32.1）: 表示の設定の書き出し。
- `ui-eval-qualitygroup.mjs`（版 3.122.0）: 品質データもほかのデータ元と同じ汎用のデータに。
- `ui-eval-qualitytab.mjs`（版 3.128.0）: 「品質」のタブも汎用のグループに・2 段の見出し。
- `ui-eval-readcol.mjs`（版 3.123.0）: ルールで作る列。
- `ui-eval-recommend.mjs`（版 3.35.0）: 推奨アップデートの札と、使っている人への控えめな知らせ。
- `ui-eval-reopen.mjs`（版 3.33.0）: 開き直したとき、閉じる前の見え方に戻るか。
- `ui-eval-schedule.mjs`（版 3.57.0）: スケジュールのタブ。
- `ui-eval-skiprows.mjs`（版 3.107.0）: 置き場の読めない行の知らせ。
- `ui-eval-slicer-tools.mjs`（版 3.30.0）: スライサーの操作。
- `ui-eval-slicer.mjs`（版 3.20.0）: スライサーで計算列を選べるか・開閉が画面ごとか。
- `ui-eval-sortview.mjs`（版 3.22.0）: 並べ替えの外し方と、条件＋並べ替えをまとめた「保存した見方」の保存と読み出し。
- `ui-eval-sources.mjs`（版 3.36.0）〔CI〕: データ元。
- `ui-eval-srclist.mjs`（版 3.54.0）: データ元の一覧。
- `ui-eval-tabs.mjs`（版 3.45.0）: 見出しのタブの名前と並び。
- `ui-eval-timeline.mjs`（版 3.31.0）: タイムライン・スライサーの値の並び・狭い幅で字が切れない・作業実績の 0 件の日
- `ui-eval-toolbar.mjs`（版 3.25.0）: 件数の行を 1 段のままにする。
- `ui-eval-unify.mjs`（版 3.58.0）: データ元を 1 つの仕組みに。
- `ui-eval-unsaved.mjs`（版 3.43.0）〔CI〕: 保存していない変更の警告
- `ui-eval-viewpreset.mjs`（版 3.129.0）: 見方
- `ui-eval-virtual.mjs`（版 3.24.0）〔CI〕: 一覧の行を、見える分＋先行の分だけ描く作り。
- `ui-eval-waterfall.mjs`（版 3.50.0）: ウォーターフォール図。
- `ui-eval-wildcard.mjs`（版 3.54.0）〔CI〕: 絞り込みの で始まらない・で終わらない と、Excel と同じ * ?。
- `ui-eval-worklog-heal.mjs`（版 3.33.0）: 作業実績が「読めない」ままにならないか。
- `ui-eval-xss.mjs`（版 3.52.1）〔CI〕〔check-all〕: 表示列の設定の揃え・幅・読み替えの色に細工した字を入れると JS が動いた）。

画面の部品の評価関数（node で流す。tests/test_screen_parts.py からも流れる）:

- `conv-plan-check.mjs`: 変換表を一覧の列に当てる計画。
- `delegate-check.mjs`（版 3.146.0）: 委譲の表が、前の if の鎖と同じ受け手を選び、表に届かない行が無いか。
- `formula-builder-check.mjs`: 式ビルダーで組み立てた物が、式の決まりで
- `formula-parity.mjs`（版 3.38.0）: 画面の式の答えを出す。
- `formula-regex-js.mjs`（版 3.113.0）: 式の正規表現を画面の JavaScriptが読めるか。
- `js-coverage-check.mjs`（版 3.146.0）: 画面の JS の通りを測る道具 js-coverage.mjs が、枝の通った・通らないを正しく取り、取り方の崩れを見つけるか。
- `longterm-check.mjs`（版 3.136.0）: 長期推移・設備の実力の数と、積み上げを一時的に合計にする答え。
- `lotdsp-url-check.mjs`: LotDsp を開く URLが、WaveLogと同じ URL を作るか。
- `num-format-check.mjs`（版 3.43.0）: 数の表示形式が、Excel の「セルの書式設定 → 表示形式」と同じ字を出すかを
- `parts-check.mjs`（版 3.146.0）: 割った部品が、割る前と同じ物を出すか。
- `pivot-dnd-check.mjs`（版 3.50.0）: 行・列・値の札を引いて組み替える決まり。
- `pivot-model-check.mjs`（版 3.92.0）: 集計の答え → 表の形。
- `rule-formula-check.mjs`（版 3.123.0）: ルールで作る列の決まりを、事例の表で確かめる。
- `rule-tree-check.mjs`（版 3.146.0）: ルール・この列の作り方の窓の条件の木の字が、かっこ・つなぎ・届かない行を正しく描くか。
- `ui-all-tmp-check.mjs`（版 3.135.0）: ui-all.mjs の本ごとの一時の置き場を、作り物の子で確かめる。
- `xlsx-check.mjs`（版 3.21.0）: Excelを組む部品が、正しい .xlsx を書くか。

撮る状態（ui-harness.mjs の STATES の 198 個。並びはたどる順・説明は STATES の各行のコメント）: list・list-colfilter・list-wildcard・tabs-menu・mst-tab・grouped・headers・crowded・viewmenu・sorted・sorted-preset・card・card-edit・card-look・card-builtin・card-tabs・card-fold・card-dense・calc・worklog・worklog-work・worklog-pick・worklog-pivot・worklog-pivot-dnd・worklog-pivot-calc・worklog-pivot-dec・worklog-hist・pivot-pick・pivot-quickpick・formats・formats-pick・formats-applied・appmenu・changelog・slicer・slicer-time・profile・columns・columns-detail・columns-conv・columns-menu・columns-fx・columns-fxpanel・columns-fxwrite・master・master-paths・master-worklog・master-sources・master-sources-edit・master-sources-join・master-sources-joined・master-sources-many・qg-list・qg-menu・qg-moved・qg-edit・qg-tab・qg-tab-lot・qg-off・qt-add・qt-tabs・qt-card・qt-src・qt-menu・qt-edit・qt-addform・qt-wip・qt-wip-view・qt-out・qt-manual・qt-off・master-sources-many-off・master-shifts・master-egroups・master-egroups-rule・master-conv・master-conv-cell・master-conv-cols・convx-ka・convx・convx-cell・convx-cols・convx-kanri・convx-plan・convx-off・cvb・cvb-saved・cvb-hist・cvb-diff・cvb-th・cvb-import・cvb-std・cvb-bundled・cvb-plan・cvb-off・master-place・master-place-pick・master-access・master-presence・master-release・waiting・calc3d・worklog-many・update-recommended・dash・dash-longterm・dash-longterm-flat・dash-capkind・dash-scroll・dash-scroll-edit・dash-fit-edit・dash-capkind-wday・dash-ops・dash-ops-ranks・dash-ops-ranks-edit・dash-ops-ranks-many・dash-ops-ranks-each・dash-ops-ranks-err・dash-ops-edit・dash-ops-lead・dash-eorder・dash-combo・dash-set・dash-set-pop・dash-set-off・dash-hstack・dash-waterfall・cap・cap-edit・dash-swap-pop・dash-hide-pop・dash-swap-off・dash-save-pop・dash-saveas・dash-save-off・dash-menu・dash-filter・dash-edit・dash-gridmenu・dash-panel・dash-cond・dash-panel-fmt・dash-panel-design・dash-board・dash-board-group・dash-split・dash-facet・dash-link・dash-link-whole・dash-subtotal・dash-slicer・dash-slicer-pick・dash-dslicer-cal・dash-dslicer-cfg・dash-dslicer-panel・dash-dslicer-off・dash-series・dash-tree・dash-corners・dash-kpi-fmt・wip・update-recommended-work・master-release-recommended・master-release-recask・unsaved・sch・sch-hot・json・json-check・json-toast・json-made・json-dash・json-dashwin・json-off・calc-list・calc-cols・pivot-calc・dash-calc・calc-off・readcol-list・readcol-cols・readcol-rule・readcol-new・readcol-off・drill-entry・drill・drill-chart・drill-kpi・drill-tree・drill-more・drill-off・cp-list・cp-open・cp-save・cp-diff・cp-delask・cp-applied・cp-off

<!-- /catalog-index -->

- 窓の突き合わせの試験（Rust 化の段 ①〜④ で作った評価関数。版 3.119.0〈段 ⑤〉で答え合わせ役〈Python の道〉と凍らせた写しを消し、表だけの形にした）:
  `cargo test --test <本>_parity` ほか 35 本は、焼いた表 `desktop/tests/baked/<表>.json`（場面の宣言・問い合わせ・窓の答え・道の型。行き先と元は `books.json`）の
  宣言から場面を作り、窓の答えを焼いた答えと比べる（焼く係は `desktop/tests/common/bake.rs`。そろえる決まりは `settle.json`。Windows の上書きは `baked/nt/`）。
  第 2 の線は、人が仕様から書いた事例の表 `program/tests/fixtures/*_cases.json`（`cargo test --test *_cases` が読む）と、app を import しない独立の答え
  `program/tools/*-truth.py`（place・builder・capacity。標準の Python だけで動く）と、作り物の相手（`program/tests/fakes_serve.py`・`fakes_*.py`・`schedule_fixture.py`・
  `lotdsp_cdp_fake.py`）と場面の台本（`tests/ui_scene.py`・`lists_scene.py`・`lotlist_fixture.py`・`scene_files.py`）。焼いた表は **答え合わせ役が無いので Python と比べて焼き直せない**:
  焼き直すのは範囲を宣言する `python program/tools/bless.py --scope 道の型 本…`（TPA_BLESS=道の型。範囲の外が変わったら書かない。許す幅の内の揺れは前の答えのまま書く）だけ。
  元〈books.json の sources〉のコメントだけを直したときは `python program/tools/bless.py --re-source 本…`（答えは替えず元の指紋だけ書き直す。書いた後に表だけの形の試験で確かめる）。
  表の古さ・焼いた PC の指紋は `python program/tools/bless.py --check`（`tests/test_baked_tables.py` からも）、大きさは `--stats`、CI に似せた形は `python program/tools/ci-shape.py`、
  Windows の測りと取り込みは `--measured`・`--take-nt`・`--from-log`（nt の表の取り直しの手順は `program/docs/DESKTOP_MIGRATION_DESIGN.md` の「Windows の焼いた表（nt）の取り直し」）。
  **画面の型 `program/app/templates/index.html`・`app/brand.json`・場面の台本 `tests/ui_scene.py` を変えたら**、焼いた本（settings・routes・pivot・dashboard・ops）が
  古くなる: 答えが変わらない直しは `--re-source`、答えが変わる直しは `--scope`（settings の画面は `GET /`）で焼き直し、Windows の nt の表を CI 2 回（`--take-nt`）で取り直す
- 窓の試験のうち人の事例の表と組で見る物（どれも `cargo test --test <名前>`）: body_cases・pynum_cases・pyfloat_cases・jsonnum_cases・bigint_cases・row_cases・
  name_key_cases・layout_cases・seeds_cases・boot_cases・appsettings_cases・sysproxy_cases・cm3_net_cases・ospath_cases・place_cases・builder_cases・bundle_cases・
  calc_cases・calc_error_cases・json_expand_cases（版 3.120.0）・rule_formula_cases（版 3.123.0）・conv_backup_cases（版 3.125.0）・view_preset_cases（版 3.129.0）・formula_cases・formula_regex_cases・equip_regex_cases・nest_cases・lotdsp_cases・probe_rows・icon_files（焼いたアイコンの絵。版 3.119.0）。
  Python・Chromium から焼いた事例の表（pyfloat・pynum・jsonnum・cm3_tables・isdigit・printable・lotdsp_html の dom）は版 3.131.0 から凍った答え
  （取り直しの試験と焼く道具を消した。人の決めの錨は窓の試験〈pyfmt・cm3 の lib の試験と pyfloat_cases・pynum_cases・jsonnum_cases の端の行〉が見る）。
  残す焼く道具は `tools/key-split-table.py` だけ（Rust を上げて name_key_cases が落ちたときに表を足す）。app から焼いた表（`desktop/src/*_builtins.json`・`bundle_tables.json`・
  `body_routes.json`・`path_routes.json`・`tests/fixtures/*_cases.json` の多く）は版 3.119.0 から凍った答え（作り直す道具は app と一緒に消した）
- 段 ⑤ の門（版 3.119.0）: `tests/test_fifth_table.py`（消した物の名を名指す所が 0。例外は文書の `<!-- history -->` の節・更新履歴・採点の記録）。
  段 ⑥ の門（版 3.130.0。不要なファイルの整理の 2 回目）: `tests/test_sixth_table.py`（名の表 `tests/fixtures/sixth_removed.json` の拡張子の無い幹〈消した採点の記録・設計書・作り物・窓の関数の名〉を
  名指す所が 0。例外は段 ⑤ の門と同じ。幹を 1 つ戻すと落ちる変異つき）。消した物を足すときは段 ⑤ の表ではなくこの表へ。
  消した試験・道具は目録 `tests/fixtures/test_catalog.json` の removed にも、理由・守っていた事を今守る試験（covered_by）・変異の記録と一緒に書く（`tests/test_catalog.py`）。
  前の版の窓の受け入れ: `desktop/bundle/test_bundle.py` の OldWindowAccepts（3.117.3 の窓の決めを写した確かめ。`program/sidecar.py` は 1 行の印）と
  `verify.py prev` の 1〜3・1c（入れ替えた後に開き直せなかった前の窓。Windows の CI が Releases の v3.117.x で流す）
- 検索の索引とカラムの札を覚える評価関数（版 3.66.0）: `cargo test --test search_index`（語ごとに索引と今の形〈全列に CStr LIKE〉で当たる行を突き合わせる・
  * ? とつなぎの字・ビュー・WITHOUT ROWID は今の形・書き換えた後に作り直す〈時刻を戻した書き換えも〉・壊れた索引は作り直す・1 つの接続で 2 つの表・札は覚える／書き換えで数え直す／計算列は覚えない）
- 採点のファイルの形は `ui_score.py` の冒頭。案ごとに「画像で見えたこと」（`"seen"`）と、だれが撮って採点したか（`"evaluator"`）を必ず書く。
  案の値が 7 つの数の並びのファイルは旧い決まり（7 基準・80 点・7 案）の記録で、判定はしない（2026-10 までの記録は版 3.119.0 で消した）
- 案の定義と採点は `program/tools/ui-proposals/` に比較ごとに置く（例: `2026-11-stage2b.mjs`）。判定と作った後の採点が済んだ比較は、
  `program/docs/SCORING_RECORDS.md` の表に 1 行（題・決まり・判定・決めた案と点・作った後の点・作った版・記録の commit）へ畳んでよい（版 3.130.0。全文は git の履歴）
- 案は、今の画面に案の CSS と DOM の組み替えを当てて再現する（`ui-variants.mjs` の冒頭の説明）
- 全案を並べた一覧（`sheet-状態-テーマ.png`）で全体を見る。細部（隠れる・切れる・折り返す・空く）は 1 枚ずつの画像で見る
- 撮る大きさは利用者の PC（1728×1152。既定）と、フル HD・125%（1536×864）と、表示の下限のフル HD・150%（1280×720）。
  下限では、見切れ・はみ出し・重なり・1 段のはずの段の折り返しが無いことを確かめる（`ui-eval-narrow.mjs`）。このアプリにはダークの見た目がまだ無いので、テーマは light。
  ダークを入れたら、上位の案はダーク（`--themes light,dark`）でも見る

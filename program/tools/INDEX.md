# 評価関数と撮る状態の索引

試験と道具の目録（program/tests/fixtures/test_catalog.json）・道具の頭のコメント・ui-harness.mjs の STATES から作る。決まりと流し方は CLAUDE.md。

<!-- catalog-index（python program/tools/catalog.py --write-index が目録・道具の頭のコメント・STATES から作る。手で直さない） -->

評価関数（本物の画面で流す ui-eval-* 91 本。ui-all.mjs が全部を流す。〔CI〕は CI の ui-eval の仕事・〔check-all〕は check-all.sh --ui でも流れる。説明は各ファイルの頭のコメントの 1 行目、確かめの全部はファイルの頭のコメント）:

- `ui-eval-abcrank.mjs`（版 3.51.0）: ABC 分析を A・B・C の 3 つに限らず、A からアルファベットを付ける。
- `ui-eval-allrows.mjs`（版 3.56.0）〔CI〕: 一覧とカードで、絞り込み・並べ替えに当たる全部の行を、ページで止まらずに見られる。
- `ui-eval-calcpivot.mjs`（版 3.121.0）: 計算列を集計表・グラフとダッシュボードで使う。
- `ui-eval-capacity.mjs`（版 3.103.0）: 設備の実力の評価関数。
- `ui-eval-cardform.mjs`（版 3.55.0）: カードの設計。
- `ui-eval-colfilter.mjs`（版 3.45.0）: 一覧の列の値で絞る。
- `ui-eval-colmenu.mjs`（版 3.44.0）: 表示列の窓の、作った列を消す・右クリックのメニュー。
- `ui-eval-colsort.mjs`（版 3.42.0）: 列の幅の取っ手と、計算列の並べ替え。
- `ui-eval-convbackup.mjs`（版 3.125.0）: 変換表の履歴と戻す。
- `ui-eval-convedit.mjs`（版 3.44.0）: マスタの変換表の入力のしやすさ。
- `ui-eval-convio.mjs`（版 3.43.0）: マスタの変換表の版 3.43.0。
- `ui-eval-convmany.mjs`（版 3.124.0）: 変換表の当てる列が多い・名前が長いときに切れない・当てる列を取り込んでいるデータの列から選ぶ
- `ui-eval-dash8.mjs`（版 3.48.0）: ダッシュボードの 7 つの改良を本物の画面で確かめる。
- `ui-eval-dashboard-more.mjs`（版 3.39.0）: ダッシュボードの改良を本物の画面で確かめる。
- `ui-eval-dashboard.mjs`（版 3.37.0）〔CI〕: ダッシュボード。
- `ui-eval-dashbuild.mjs`（版 3.69.0）: ダッシュボードのパネルの「組む」ボタンの意味と挙動。
- `ui-eval-dashcalc.mjs`（版 3.45.0）: ダッシュボードの数の計算と単位。
- `ui-eval-dashcondcalc.mjs`（版 3.148.0）: ダッシュボードの条件に、計算列を選べる。
- `ui-eval-dashenter.mjs`（版 3.186.0）: ダッシュボードの組む所の数・字の欄で、値を打って Enter を押しても画面の誤りが出ず、打った値が効き、続けて打てる。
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
- `ui-eval-dashstackline.mjs`（版 3.148.0）: ダッシュボードで、積み上げ棒に折れ線を重ねる。
- `ui-eval-dashstyle.mjs`（版 3.69.0）: ダッシュボードの色の組・スタイル・見せ方。
- `ui-eval-dashunit.mjs`（版 3.92.0）: 本物の画面で、ダッシュボードの次を 3 つの大きさで確かめる。
- `ui-eval-dashwait.mjs`（版 3.97.0）〔CI〕〔check-all〕: ダッシュボードの待ちの印を 1 つにし、何をどのくらい待つかを見せる。
- `ui-eval-dashwidth.mjs`（版 3.45.0）: ダッシュボードの組む所の幅。
- `ui-eval-drill.mjs`（版 3.141.0）〔CI〕: 明細の分析。
- `ui-eval-dslicer.mjs`（版 3.52.0）: ダッシュボードのスライサーで日付を変える・帯の ON/OFF と編集・パネルに自由なスライサー。
- `ui-eval-equiporder.mjs`（版 3.28.0）: 作業実績の設備のタブの並び替え。
- `ui-eval-excel.mjs`（版 3.20.0）: 一覧の「Excel に出力」が、いまの絞り込みに当たる全件を表示列の見え方のまま出すか。
- `ui-eval-fleet.mjs`（版 3.195.0）: 使用者の一覧の並べ替え・使用の許可/禁止・強制の版更新。
- `ui-eval-formats.mjs`（版 3.28.0）: 共有の書式に、絞り込みの状態と並べ替えを入れて置き、当てると戻るか。
- `ui-eval-formula.mjs`（版 3.22.0）: 表示列の「この列の作り方」の窓。
- `ui-eval-ganttwin.mjs`（版 3.161.0）: 稼働のガントの横の範囲と、範囲の中のいまの線を、本物の画面で確かめる。
- `ui-eval-ime.mjs`（版 3.46.0）: 絞り込み・検索の欄で日本語入力ができるか
- `ui-eval-join.mjs`（版 3.53.0）: データ元の結合と、見出しの「マスタ」のタブ。
- `ui-eval-json.mjs`（版 3.120.0）: JSON の列を分ける窓と、分けた表をダッシュボードで合計する道。
- `ui-eval-kpimeta.mjs`（版 3.96.0）: 数字のパネルの「④ 置き方 → 期間・元の置き場」が、
- `ui-eval-labels.mjs`（版 3.47.0）: グラフの字を、余白があるのに「…」で切っていないか。
- `ui-eval-linkcalc.mjs`（版 3.183.0）: 違うデータどうしの計算を、本物の画面で組んで確かめる。
- `ui-eval-longterm.mjs`（版 3.136.0）: 長期推移・設備の実力のグラフと、積み上げを一時的に合計にする切り替え。
- `ui-eval-lotcolor.mjs`（版 3.174.0）: ロットの流れの色分けを、パネルの上で替える仕組みを本物の画面で確かめる。
- `ui-eval-lotdetail.mjs`（版 3.160.0）: ロットの流れで、押したロットの実績を時系列に並べた工程表・図の糸の長い待ちの ▲・右の欄の日量を、本物の画面で確かめる。
- `ui-eval-lotflow-ux.mjs`（版 3.154.0）: ダッシュボードの「ロットの流れ」の速さ・横の位置・色・
- `ui-eval-lotflow.mjs`（版 3.153.0）: ダッシュボードの「ロットの流れ」。
- `ui-eval-lotmerge.mjs`（版 3.159.0）: ダッシュボードの「ロットの流れ」の、同じ時刻の作業を設備ごとに 1 本にまとめる・広げる。
- `ui-eval-lotopts.mjs`（版 3.162.0）: ダッシュボードの「ロットの流れ」の 3 つの選び。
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
- `ui-eval-popfit.mjs`（版 3.194.0）: 絞り込みの面が、窓の大きさ・開く所・中身の量によらず見切れないか。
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
- `ui-eval-xss.mjs`（版 3.52.1）〔CI〕〔check-all〕: 表示列の設定の揃え・幅・読み替えの色に細工した字を入れると JS が動いた所を塞いだかを見る。

画面の部品の評価関数（node で流す。tests/test_screen_parts.py からも流れる）:

- `conv-plan-check.mjs`: 変換表を一覧の列に当てる計画。
- `delegate-check.mjs`（版 3.146.0）: 委譲の表が、前の if の鎖と同じ受け手を選び、表に届かない行が無いか。
- `formula-builder-check.mjs`: 式ビルダーで組み立てた物が、式の決まりで
- `formula-parity.mjs`（版 3.38.0）: 画面の式の答えを出す。
- `formula-regex-js.mjs`（版 3.113.0）: 式の正規表現を画面の JavaScriptが読めるか。
- `gpui-calc-check.mjs`（版 3.227.0）: GPUI の転写・ピッチ計算の見せる値を、今の Web の画面の DOM の字と突き合わせる。
- `gpui-head-check.mjs`（版 3.238.0）: GPUI の見出しの帯の見せる値を、今の Web の画面の DOM の字と突き合わせる。
- `gpui-list-check.mjs`（版 3.199.0）: GPUI の一覧の見せる値を、今の Web の画面の DOM の字と突き合わせる。
- `gpui-master-check.mjs`（版 3.229.0）: GPUI のマスタ管理の見せる値を、今の Web の画面の DOM の字と突き合わせる。
- `gpui-vm-check.mjs`（版 3.156.0）: GPUI の画面の見せる値を、今の Web の画面の DOM の字と突き合わせる。
- `js-coverage-check.mjs`（版 3.146.0）: 画面の JS の通りを測る道具 js-coverage.mjs が、枝の通った・通らないを正しく取り、取り方の崩れを見つけるか。
- `linkcalc-check.mjs`（版 3.183.0）: 合わせたデータどうしの計算の式の決まりの評価関数: 画面の dashboard-linkcalc.js を、人の事例の表 tests/fixtures/link_expr_cas…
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

撮る状態（ui-harness.mjs の STATES の 231 個。並びはたどる順・説明は STATES の各行のコメント）: list・list-colfilter・list-wildcard・tabs-menu・mst-tab・grouped・headers・crowded・viewmenu・sorted・sorted-preset・card・card-edit・card-look・card-builtin・card-tabs・card-fold・card-dense・calc・worklog・worklog-work・worklog-pick・worklog-pivot・worklog-pivot-dnd・worklog-pivot-calc・worklog-pivot-dec・worklog-hist・pivot-pick・pivot-quickpick・formats・formats-pick・formats-applied・appmenu・changelog・slicer・slicer-time・profile・columns・columns-detail・columns-conv・columns-menu・columns-fx・columns-fxpanel・columns-fxwrite・master・master-paths・master-worklog・master-sources・master-sources-edit・master-sources-join・master-sources-joined・master-sources-many・qg-list・qg-menu・qg-moved・qg-edit・qg-tab・qg-tab-lot・qg-off・qt-add・qt-tabs・qt-card・qt-src・qt-menu・qt-edit・qt-addform・qt-wip・qt-wip-view・qt-out・qt-manual・qt-off・master-sources-many-off・master-shifts・master-egroups・master-egroups-rule・master-conv・master-conv-cell・master-conv-cols・convx-ka・convx・convx-cell・convx-cols・convx-kanri・convx-plan・convx-off・cvb・cvb-saved・cvb-hist・cvb-diff・cvb-th・cvb-import・cvb-std・cvb-bundled・cvb-plan・cvb-off・master-place・master-place-pick・master-access・master-presence・master-fleet・master-fleet-ban・master-fleet-update・master-release・waiting・calc3d・worklog-many・update-recommended・dash・dash-longterm・dash-longterm-flat・dash-capkind・dash-scroll・dash-scroll-edit・dash-fit-edit・dash-capkind-wday・dash-ops・dash-ops-ranks・dash-ops-ranks-edit・dash-ops-ranks-many・dash-ops-ranks-each・dash-ops-ranks-err・dash-ops-edit・dash-ops-lead・dash-eorder・dash-ops-win・dash-ops-win-open・dash-lotflow・dash-lotflow-pick・dash-lotflow-batch・dash-lotflow-zoom・dash-lotflow-rest・dash-lotflow-rest-find・dash-lotflow-find・dash-lotflow-find-more・dash-lotflow-proc・dash-lotflow-edit・dash-lotflow-solo・dash-lotflow-solo-pick・dash-lotflow-fold・dash-lotflow-fold-batch・dash-lotflow-expand・dash-lotflow-expall・dash-lotflow-many・dash-lotflow-many-scroll・dash-lotflow-many-edit・dash-lotflow-many-cols・dash-lotcolor・dash-lotcolor-open・dash-lotcolor-col・dash-lotcolor-lt・dash-lotcolor-back・dash-lotcolor-edit・dash-combo・dash-set・dash-set-pop・dash-set-off・dash-hstack・dash-waterfall・cap・cap-edit・dash-swap-pop・dash-hide-pop・dash-swap-off・dash-save-pop・dash-saveas・dash-save-off・dash-menu・dash-filter・dash-edit・dash-gridmenu・dash-panel・dash-cond・dash-panel-fmt・dash-panel-design・dash-board・dash-board-group・dash-split・dash-facet・dash-link・dash-link-whole・dash-linkcalc・dash-linkcalc4・dash-subtotal・dash-slicer・dash-slicer-pick・dash-dslicer-cal・dash-dslicer-cfg・dash-dslicer-panel・dash-dslicer-off・dash-series・dash-tree・dash-corners・dash-kpi-fmt・wip・update-recommended-work・master-release-recommended・master-release-recask・unsaved・sch・sch-hot・json・json-check・json-toast・json-made・json-dash・json-dashwin・json-off・calc-list・calc-cols・pivot-calc・dash-calc・calc-off・readcol-list・readcol-cols・readcol-rule・readcol-new・readcol-off・drill-entry・drill・drill-chart・drill-kpi・drill-tree・drill-more・drill-off・cp-list・cp-open・cp-save・cp-diff・cp-delask・cp-applied・cp-off

<!-- /catalog-index -->

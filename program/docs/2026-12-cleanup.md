# Rust 化の後の不要なファイルの整理（2 回目の見直し）— 棚卸しと案

利用者の依頼（2026-12-01）「Rust 化で不要になったファイルの整理を、もう一度見直して進めてください」の、作る前の段（調べと案出し）。
決まりは画面に出ない改良の rule 2026-11-06（案 5 つ以上・別の係の採点 1 回）。採点のファイルは `program/tools/ui-proposals/2026-12-cleanup.json`
（採点〈score・evaluator〉は別の係が付ける。採点の者の無い間は `tests/test_ui_score.py` の `test_old_records_still_read` が落ちるので program/docs に置き、
2026-12-01 に別の係が採点を付けて ui-proposals へ移した）。この段ではファイルを消していない。

版 3.130.0 で採点の 1 位の案 F に採点の指摘 first_fixes 1〜8 を入れた形で作った（D〈配る ZIP の許しの並び〉は次の版）。消した物と畳んだ記録は `program/docs/SCORING_RECORDS.md`、消した名の門は `program/tests/test_sixth_table.py`。下は作る前の棚卸しの記録（歴史の節。門はこの節の中の消した名を数えない）。

<!-- history -->
## 1. 今の数（取り出し f9f6f74・版 3.129.0・git ls-files の物）

| 範囲 | ファイル | 行 | バイト |
|---|---:|---:|---:|
| 追跡している全部 | 547 | 341,534 | 52,576,554 |
| うち 焼いた表 desktop/tests/baked（残す） | 57 | 89,760 | 36,251,602 |
| 配る ZIP に入る program の全部（bundle.py は git ls-files program を全部入れる） | 304 | 157,014 | 11,629,379 |
| 確かな候補を全部消した時の減り（C1・C3・C4・C5b・C11） | 26 | 13,677 | 1,713,937 |
| 広い候補（＋計画書・歴史だけの設計書 4 つ） | 31 | 18,036 | 2,404,361 |

前の段（版 3.119.0）で大きな物（app の .py・答え合わせ役・凍らせた写し・2026-10 の採点の記録 236 など）は消し済み。
今回見つかったのは、それより小さい「役目を終えた記録・名残・重複」。名指し 0 に見えて実は使っている物（下の「候補にしなかった物」）は外した。

## 2. 候補

| 候補 | 何 | 大きさ | 根拠 | 消すと何が壊れうるか |
|---|---|---|---|---|
| C1 | 古い採点の記録 `program/tools/ui-proposals` の 21（2026-11-stage2b.mjs を除く） | 21・11,967 行・1,637,370 B | 12 の JSON はどれも判定済み（選ぶ 9・当てた 1・届かずに選ぶ 2）で、作った後の採点も付いている。道具・試験・CI は名で読まない。利用者の決め 2026-11-21「消してよい」 | 動く物は壊れない。名指しが宙に浮く: CLAUDE.md 3 か所・desktop/src のコメント 4（view_presets・conv_history・bundle・slow）・画面の JS・CSS のコメント 13 ファイル・撮る道具 13・test_fifth_table の説明・books.json の about。CLAUDE.md の手順 7 の証しなので要約は残す |
| C2 | 道具が読む案の定義 `ui-proposals/2026-11-stage2b.mjs` | 1・458 行・44,209 B | ui-all.mjs:25 が ui-variants の見本として読む | 消すと ui-all の本が落ちる → 消さずに道具の置き場へ移すか残す |
| C3 | 画素の比べの許しの表 `program/tools/ui-diff-allow/2026-11-stage4c.json` | 1・1,227 行・41,733 B | 中身は「窓と前の版の開発用サーバーの違いの理由」。比べる相手は版 3.119.0 で消した。読むのは ui-diff.mjs の --allow 引数だけ | 壊れない（ui-diff.mjs は窓どうしの比べに残す。説明の 1 行を直す） |
| C4 | CSV の見本 `program/data/equipment_master.csv`・`roll_master.csv` | 2・396 行・26,709 B | 窓は .csv を読まない（grep 0）。README:140 が「移行前の参考資料」と書く。配る ZIP に入っている | books.json の sources（routes・pivot・dashboard の 3 本）にある → 外して `bless.py --re-source`。焼いた場面の宣言（access・calc）に名がある。表だけの cargo test を消した写しで確かめる（未確かめ） |
| C5a | 計画書 `program/docs/RUST_PORT_PLAN.md` | 1・3,460 行・558,232 B | 30 行目から最後まで歴史の節。Rust 化は済んだ | CLAUDE.md の「Windows の CI の手順は計画書の段 ④」の置き場が消える → 手順を先に移す。boot.rs・master_place.rs のコメント |
| C5b | 名指し 0 の設計書 `program/docs/SOURCES_UNIFY_DESIGN.md` | 1・68 行・6,998 B | 名指し 0・全部歴史の節 | 壊れない |
| C5c | 歴史だけの設計書 4 つ（LOT_LIST・LOTDSP_IMPORT・SCHEDULE・MASTER_SHARE） | 4・899 行・132,192 B | 頭の 3 行の後が全部歴史の節 | README の案内（153・224・250・258 行）が切れる。今も働く機能の考え方の説明を失う → 消すより「今の形」の節を足して畳む |
| C6 | 窓の使い手 0 の関数（bundle.rs `wide_int_text`・schedule.rs `fetch_conf`） | 約 14 行 | src・tests・examples で名が定義の 1 か所だけ（pub なので clippy が言わない）。fetch_conf は「Python の受け身の係が比べる」ための物 | 壊れない（コンパイラで確かめる）。版を上げる |
| C7 | engine=python の口（lot.rs 8・folder_browse.rs 1 の枝、画面 lotlist.js の lotJoined → engine: "python"、shellLists） | 約 40 行 | engine_of は版 3.118.0 からいつも rust → shellLists はいつも true → 画面は engine=python を送らない。送るのは試験だけ | route_reach と焼いた本の問い合わせ → `bless.py --scope` で焼き直し。版を上げる |
| C8 | 起動画面の Python の手がかり（splash の HINTS 3 行と説明の ①〜④）と撮る道具の SPLASH_STATES（Python を探す段・見つからない） | 約 35 行 | 窓の段は program・backend・open の 3 つ。splash.step("python") も「Python が見つかりません」も窓からは来ない | 起動画面は exe に入る（版を上げる）。状態の名を使う本（ui-check・ui-eval-narrow）を直す |
| C9 | 焼く係の「Python と比べる形」（common/bake.rs の Mode::Python・Mode::Bless 13 か所と 13 本の bk.python() の枝 17 か所） | 約 30 か所（行は未測） | bake.rs の説明「いつも表だけの形。Python と比べる形は試験の変異だけが使う」。Bake::with を呼ぶのは bake_selftest.rs だけ | 変異の試験の書き直しが要る。焼き直しの道（TPA_BLESS）を壊さない |
| C10 | 試験の名残（test_schedule_source_words の app.rglob("*.py")・ui_scene.py の PYTHON_ONLY の名） | 数行 | app の .py は版の 1 つだけ | 壊れない |
| C11 | 使い手 0 の作り物の CA `program/tests/fixtures/tls/other-ca.pem` | 1・19 行・1,127 B | 読むのは server・wrongname・untrusted の .pem・.key と ca.pem だけ | 壊れない（untrusted.pem を作り直す時の元。100 年の証明書） |
| C12 | 配る ZIP に入るが窓が読まない program（tests・tools・docs・app_build.py・ruff.toml） | 223・110,979 行・6,911,246 B | 窓が実行の時に program から読むのは app・data・config・sidecar.py だけ。fixtures の include_str! は試験の組み立てだけ | リポジトリは減らない。配る物を許しの並びにする: test_bundle の OldWindowAccepts・verify.py update・distribute・prev（Windows の CI）・自己診断が読む物を外さない |
| C15 | 更新履歴の 2 つの写し（version.py の CHANGELOG と changelog.json） | 300,787 B／552,687 B | 窓が読むのは changelog.json と APP_VERSION の 1 行。前の版の窓も APP_VERSION の行だけ | test_version・app_build・bundle.py・test_fifth_table の例外・CLAUDE.md の版の手順を一緒に直す |

### 残す（理由）

| 物 | 理由 |
|---|---|
| program/sidecar.py（1 行の印） | 3.117.x までの窓が取り込みの確かめで見る（OldWindowAccepts・verify.py prev）。現場の 3.118.0 より前が 0 台まで |
| program/app の画面の物（templates・static・master_defaults・brand.json・changelog.json・version.py・services/lotdsp_direct.js） | 窓が読む。前の版の窓は version.py と brand.json の置き場で中身を見分ける |
| program/data の *.json・program/config | 窓の手元のマスタの元と配った設定・自己診断が読む見本 |
| 焼いた表 desktop/tests/baked・事例の表 program/tests/fixtures | 作り直せない凍った答え |
| 独立の答え tools/*-truth.py・事例の表を焼く道具（標準の Python）・作り物の相手と場面の台本 | CLAUDE.md が「残す」とした作り手の道具。表だけの cargo test・撮る道具・CI が起こす |
| bless.py・ci-shape.py・check-all.sh・js-check.sh・slow-hook-check.py・ui_score.py・app_build.py・ruff.toml | push 前の確かめと焼き直しの道具 |
| 撮る・採点する道具（ui-harness・ui-check・ui-variants・ui-all・ui-diff・shot-*・ui-eval-* 全部）・画面の部品の評価関数 | ui-all が ui-harness を import する本を全部流す。test_screen_parts が node で流す |
| desktop/bundle（bundle.py・verify.py・test_bundle.py・selftest_names.json） | 配る ZIP・更新の通し・前の版の窓の受け入れ・自己診断の名前の 1 か所 |
| SHARED_READ.md | 3 つのリポジトリで同じ文を置く共有の約束 |
| DESKTOP_MIGRATION_DESIGN.md | CLAUDE.md・README・main.rs・bundle.py が名指す入口 |
| 前の版と共有を分け合う口（PythonNow・pythonDown と paintNoPython・retired_settings・CI の python_attempts の見張り） | 3.117.x の PC が同じ共有に書く間は要る。消す条件は sidecar.py と同じ |
| examples の lotbench.rs・ui_serve.rs・vendor の three の LICENSE | README が名指す測り方・撮る相手・許諾の表示 |

### 候補にしなかった物（名指し 0 に見えたが使っている）

- ui-eval-numwarn・ui-eval-skiprows・ui-eval-capacity: ui-all.mjs が ui-harness を import する本として全部流す
- 名指し 0 の test_*.py: unittest discover が拾う
- static の JS・CSS: どれも型・JS・窓のコードが読む（参照 0 は無い）
- CLAUDE.md・README・CI・check-all.sh が名指すファイル名で、無い物は 0（段 ⑤ の門が効いている）

## 3. 案（8 案。方向: 参照 0・記録を畳む・コードの塊・配る物・文書・生成物の重複・門が先・全部）

| 案 | 中身 | 減る量 | 危うさ | 確かめ方 |
|---|---|---|---|---|
| A 名指し 0 だけ（最小） | 2026-11-json の 2・polish127・SOURCES_UNIFY_DESIGN.md・other-ca.pem | 5・1,693 行・220,705 B（0.4%） | いちばん低い。減りが小さく、名指しのある記録が残り続ける | check-all.sh・test_fifth_table・test_ui_score |
| B 記録を 1 つに畳む | C1 の 21 を要約 1 つへ・C3 を消す・stage2b.mjs を道具の見本へ移す・コメントの名指しを要約の行へ | 約 1.65 MB・約 13,000 行（3.1%） | 中。名指しの直しが 30 余りのファイル。案ごとの seen・減点の where は git の履歴だけに残る | 門の名の表に足す・test_ui_score・ui-all --only ui-variants |
| C コードの死んだ枝 | C6〜C10 | ファイル 0・約 250〜350 行 | 中〜高。窓の 503 の道と焼いた表に触る・変異の試験の書き直し | clippy・表だけの cargo test・bless --scope の差・ui-all・Windows の CI の自己診断 |
| D 配る ZIP を許しの並びに | bundle.py を app・data の *.json・config・sidecar.py だけに | リポジトリ 0。配る program 304 → 79 ファイル・11.6 → 4.7 MB | 中。前の版の窓の取り込みと自己診断が読む物を外さない | test_bundle（OldWindowAccepts と許しの並び）・verify.py・Windows の CI の prev |
| E 文書を畳む | 計画書を段 ⑤ の要約と Windows の nt の表の手順だけに（手順は先に移す）・SOURCES_UNIFY を消す・設計書 4 つは「今の形」を足して歴史を畳む | 約 0.56 MB・約 3,500 行（＋任意で約 0.13 MB） | 中。歴史の節が今の動きの「なぜ」の唯一の説明の所がある | test_fifth_table・文書が名指す名の宙浮き 0 |
| F 門を先に、確かな候補を 1 版で | 名指しを直し、段 ⑤ の門を段 ⑥ へ広げてから、C1（要約へ）・C3・C4（--re-source）・C5b・C11・C6・C10 を 1 版で。C2 は移す | 26 消して 1 足す。約 1.69 MB・約 13,400 行（3.2%）＋コード約 20 行 | 低〜中。直し漏れは門が落とす。焼いた表は答えを替えない | 門の試験（変異つき）・bless --check と --re-source 後の表だけの cargo test・test_ui_score・check-all.sh |
| G 更新履歴の写しを 1 つに | version.py を APP_VERSION・RELEASE・version_key だけにし、元を changelog.json へ | 約 0.29 MB・約 1,330 行 | 中。版の手順（CLAUDE.md）が替わる | test_version・app_build --release の往復・OldWindowAccepts・small_reads の試験 |
| H 全部を 1 版で | B〜G の和 | 約 2.6 MB・約 18,500 行（約 5%）＋コード約 300 行・配る ZIP 約 6.9 MB 減 | 高。割れた時にどれのせいか分けにくい | 全部＋check-all.sh --verify --ui・Windows の CI 2 回 |

**案を作った者の勧め: F**（決めるのは別の係の採点）。利用者の 2 つの決め（古い記録は消してよい・1 版を基本）に合い、消す前に門が名指しを数えるので直し漏れが
試験で落ちる。窓の答えと焼いた表の答えに触らず、減る量は H を除けばいちばん大きい。D は利用者の PC に効く別の方向なので、Windows の CI の prev が通るなら同じ版に
足すのを勧める。C7〜C9 と計画書（E）は窓の答え・焼き直し・手順の移しが要るので次の改良に分ける。

## 4. 測り方

数はすべて `git ls-files` の物をコマンドで数えた（行は改行の数・バイトはファイルの大きさ）。名指しは採点の記録・更新履歴を除いた追跡ファイルの全文を探した。
台本は作業用のフォルダ（採点のファイルの `measured.where`）に置いた。cargo は組んでいない（コードを読むだけで足りた）。未確かめの事は採点のファイルの
`measured.not_measured` に書いた。
<!-- /history -->

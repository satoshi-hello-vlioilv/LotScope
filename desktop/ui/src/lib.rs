//! LotScope の画面（GPUI）。今の WebView の画面（program/app/static の HTML・JS・CSS）を、段ごとに Rust へ移す（進め方は
//! program/docs/GPUI_PLAN.md。採点は program/tools/ui-proposals/2026-12-gpui-plan.json）。
//!
//! 作り:
//!   - api: 問い合わせ（中身 lotscope_core の振り分けを、関数で直接呼ぶ）
//!   - theme: 色と文字（今の CSS の変数と同じ値。同じ物は同じ色）
//!   - model: 見せる値（答え → 描く物。画面の作りを知らない純粋な関数。Web の DOM の字と突き合わせる）
//!   - view・widgets: 画面（見せる値を描くだけ）と共通の部品
//!   - stops: Tab キーで進む所と焦点の輪
//!   - root: 画面の根（見出し帯と、選んだ画面。段 G1 はダッシュボード）
//!
//! 撮影の道具（examples/shoot.rs）と、後の段の窓（exe）は、問い合わせの係を渡して（`install`）、`root_view` で画面を作る。

/// 部品の絵の置き場（撮影の道具と窓が、アプリを作るときに渡す。無いと gpui-component の絵〈入力欄の × など〉が描かれない）。
pub use gpui_kit_assets::Assets;

// 数の字は、中身と同じ物（model の colfmt・fmt が使う）
pub use lotscope_core::jsnum;

pub mod api;
pub mod memo;
pub mod model;
pub mod print;
pub mod probe;
pub mod root;
pub mod save;
pub mod shot;
pub mod stops;
pub mod theme;
pub mod variant;
pub mod view;
pub mod widgets;

pub use api::{api, Api, Backend, Res};

use gpui::{App, AppContext, Entity, Window};
use std::sync::Arc;

/// 部品集・色の準備と、問い合わせの係を渡す（窓を開く前に 1 度）。
pub fn install(cx: &mut App, backend: Arc<dyn Backend>) {
    gpui_component::init(cx);
    theme::apply(cx);
    stops::install(cx);
    cx.set_global(Api::new(backend));
    // 押せる物の置き場の控え（面を札の下に出すため。評価関数も同じ控えを読む）
    cx.set_global(probe::Probes::default());
    save::install(cx, save::downloads());
    shot::install(cx);
}

pub use root::Frame;

/// 画面の根を作る（部品集の Root の中に画面）。
pub fn root_view(window: &mut Window, cx: &mut App) -> Entity<gpui_component::Root> {
    frame_view(window, cx).1
}

/// 画面の根と、その中の画面（見せる値の書き出し〈examples/vm_dump〉が、読み込みが済んだ画面の見せる値を取り出す）。
pub fn frame_view(window: &mut Window, cx: &mut App) -> (Entity<Frame>, Entity<gpui_component::Root>) {
    let v = cx.new(|cx| root::Frame::new(window, cx));
    let root = cx.new(|cx| gpui_component::Root::new(v.clone(), window, cx));
    (v, root)
}

//! 見せる値（画面の作り〈GPUI〉を知らない純粋な関数）。問い合わせの答えから、描く物（字・値・色・置き場）を決める。
//! 画面（view）はここで決めた物を描くだけ。撮影の道具の見せる値の書き出し（examples/vm_dump.rs）も同じ関数を通り、
//! 今の画面（Web）の DOM の字と突き合わせる（program/tools/gpui-vm-check.mjs）。

pub mod abc;
pub mod cardedit;
pub mod cardform;
pub mod cards;
// 一覧の字の決まり（セルの字・列の書式）は、中身（lotscope_core）と同じソースを使う。serde_json の型が中身とこの箱で違うので、
// 型ごとに組む（中身は大きな整数のために写しの serde_json を使う）
#[path = "../../../src/cell.rs"]
pub mod cell;
#[path = "../../../src/colfmt.rs"]
pub mod colfmt;

pub mod arrange;
pub mod board;
pub mod boardedit;
pub mod boards;
pub mod bubble;
pub mod colpanel;
pub mod column;
pub mod compose;
pub mod dash;
pub mod dfilter;
pub mod dnd;
pub mod drill;
pub mod edit;
pub mod esplit;
pub mod facet;
pub mod fcalc;
pub mod fmt;
pub mod fmttab;
pub mod gantt;
pub mod grid;
pub mod kpilay;
pub mod link;
pub mod linkedit;
pub mod list;
pub mod listcols;
pub mod listcond;
pub mod listlook;
pub mod listmark;
pub mod listpreset;
pub mod listslicer;
pub mod listview;
pub mod long;
pub mod look;
pub mod lotflow;
pub mod ltkind;
pub mod menu;
pub mod numfmt;
pub mod opstab;
pub mod panel;
pub mod pcalc;
pub mod pop;
pub mod ptable;
pub mod screen;
pub mod series;
pub mod slice;
pub mod spanel;
pub mod tabs;
pub mod tip;
pub mod trend;
pub mod vfilter;
pub mod visual;
pub mod win;

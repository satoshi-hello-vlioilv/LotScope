//! 押せる物の置き場の控え（評価関数のため。program/tools/gpui-vm-check.mjs の押す操作の突き合わせ）。
//!
//! 道具（examples/vm_dump.rs の --acts）は、控え `Probes` を入れてから画面を描かせ、名前（今の画面の data-* の印と同じ字。
//! 例 `ds-period=today`）の置き場の真ん中へ本物の押下（MouseDown・MouseUp）を送る。押した札が正しい操作につながっているかまで確かめる
//! （見せる値の関数を直に呼ぶと、描いた札とつなぎの割れを見逃す）。
//! 製品の窓も控えを持つ（`install` が入れる）: 面（スライサーの面など）を、押した札の下に出すために置き場を読む。
//!
//! 包む要素を足さず（並びが変わらない）、並べた子の置き場を `on_children_prepainted` で受け取る。
//! 置き場と一緒に、その時に見えている範囲（送る箱〈overflow〉の切り抜き）も控える。送る箱の中で見えていない物は、
//! 道具が箱をホイールで送って見せてから押す（人と同じ手。見えない所へ押下を送ると、面の外を押したことになる）。

use gpui::{App, Bounds, Div, Global, Pixels, SharedString};
use std::collections::{HashMap, HashSet};

/// 名前 → 置き場（いちばん新しく描いた所）と、名前 → 描いた時に見えていた範囲（切り抜き）と、横に送れる所（`Row::sideways`）に並べた名前。
/// 終わりは、図の箱の名前 → 説明の出る物の並び（道具が、説明の字で指す物へ指を置く）。
/// 横に送れる所の物は、見えている範囲の横の外にあっても送れば見える（形の崩れの評価関数〈examples/vm_dump.rs の layout_faults〉が横に切れたと数えない）。
#[derive(Default)]
pub struct Probes(
    pub HashMap<String, Bounds<Pixels>>,
    pub HashMap<String, Bounds<Pixels>>,
    pub HashSet<String>,
    pub HashMap<String, std::rc::Rc<Vec<crate::model::tip::Zone>>>,
);

impl Global for Probes {}

/// 並べた子に名前を付ける（ids は子と同じ並び。名前の無い子は None）。
pub fn row(d: Div, ids: Vec<Option<SharedString>>) -> Div {
    row_in(d, ids, false)
}

/// row と同じ。side: 子が横に送れる所（見えている範囲の横の外にも並ぶ）に並ぶ。
fn row_in(d: Div, ids: Vec<Option<SharedString>>, side: bool) -> Div {
    d.on_children_prepainted(move |bounds, window, cx: &mut App| {
        if !cx.has_global::<Probes>() {
            return;
        }
        let clip = window.content_mask().bounds;
        let p = cx.global_mut::<Probes>();
        for (id, b) in ids.iter().zip(bounds) {
            if let Some(id) = id {
                p.0.insert(id.to_string(), b);
                p.1.insert(id.to_string(), clip);
                if side {
                    p.2.insert(id.to_string());
                }
            }
        }
    })
}

/// 名前の字（`名=値`・値が無ければ `名`）。
pub fn id(name: &str, value: Option<&str>) -> SharedString {
    match value {
        Some(v) => format!("{name}={v}").into(),
        None => name.to_string().into(),
    }
}

/// 子を足しながら名前を並べる係（子と名前の並びがずれない）。
pub struct Row {
    d: Div,
    ids: Vec<Option<SharedString>>,
    side: bool,
}

impl Row {
    /// d は子の無い Div（名前は前の子から合わせる。子のある Div を渡すと、名前が前からある子にずれる。名前を付けた後〈done の後〉にも子を足さない）。
    pub fn new(d: Div) -> Self {
        Self { d, ids: Vec::new(), side: false }
    }

    /// 子を足す（名前の無い子は None）。
    pub fn child(mut self, e: impl gpui::IntoElement, id: Option<SharedString>) -> Self {
        use gpui::ParentElement;
        self.d = self.d.child(e);
        self.ids.push(id);
        self
    }

    /// 子を続けて足す。
    pub fn children<E: gpui::IntoElement>(self, es: impl IntoIterator<Item = (E, Option<SharedString>)>) -> Self {
        es.into_iter().fold(self, |r, (e, id)| r.child(e, id))
    }

    /// 子が横に送れる所に並ぶ（例: 明細の行の表の見出し。表は横に sx だけ送る）。
    pub fn sideways(mut self) -> Self {
        self.side = true;
        self
    }

    pub fn done(self) -> Div {
        row_in(self.d, self.ids, self.side)
    }
}

thread_local! {
    static DEEP: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// 要素を持たない物（canvas に描いた棒）の置き場も控えるか。道具だけが入れる（製品の窓は、棒の数だけ描くたびに控えない）
pub fn deep() -> bool {
    DEEP.with(|d| d.get())
}

pub fn set_deep() {
    DEEP.with(|d| d.set(true));
}

/// 要素を持たない物の置き場を控える
pub fn put(id: String, b: Bounds<Pixels>, window: &gpui::Window, cx: &mut App) {
    if cx.has_global::<Probes>() {
        let clip = window.content_mask().bounds;
        let p = cx.global_mut::<Probes>();
        p.1.insert(id.clone(), clip);
        p.0.insert(id, b);
    }
}

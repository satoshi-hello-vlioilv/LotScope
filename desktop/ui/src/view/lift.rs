//! 横に並ぶ札をつかんで並べ替える手（実績の設備の札〈view::equipbar〉と、見出しのタブ〈root::strip〉が同じ物を使う）。
//! 押して 5px 動かすと引き始め、指の下の置く所に差し込む線を出す。

use crate::theme::{pal, u};
use crate::widgets::hex;
use gpui::prelude::*;
use gpui::{div, Div};

/// 引き始める指の動き
const START: f32 = 5.;

/// つかんだ札。
pub struct Lift {
    pub key: String,
    from: f32,
    /// 引き始めたか・置く所（並びの番号の前）
    on: bool,
    to: Option<usize>,
}

impl Lift {
    pub fn new(key: &str, x: f32) -> Self {
        Self { key: key.into(), from: x, on: false, to: None }
    }

    /// 指が動いた。mids: 見えている札の（並びの番号・真ん中）、at: つかんだ札の番号。描き直すなら true。
    /// 置く所は、札の真ん中より左ならその前。つかんだ札の前後（動かない所）なら無し。
    pub fn drag(&mut self, x: f32, mids: &[(usize, f32)], at: Option<usize>) -> bool {
        if !self.on && (x - self.from).abs() < START {
            return false;
        }
        self.on = true;
        let to = mids.iter().find(|c| x < c.1).map(|c| c.0).or(mids.last().map(|c| c.0 + 1));
        self.to = to.filter(|to| at.is_some_and(|f| *to != f && *to != f + 1));
        true
    }

    /// 差し込む線を出す所（並びの番号の前）。
    pub fn to(&self) -> Option<usize> {
        self.to
    }

    /// 引き始めているか（放した後の、その札の押下は、選んだことにしない）。
    pub fn on(&self) -> bool {
        self.on
    }

    /// 引いている札か。
    pub fn lifts(&self, key: &str) -> bool {
        self.on && self.key == key
    }

    /// 放した先の、並びの番号（at: つかんだ札の番号）。
    pub fn land(&self, at: usize) -> Option<usize> {
        self.to.map(|to| if to > at { to - 1 } else { to })
    }
}

/// i 番目の札に添える、差し込む線（札の左。last: 見えている最後の札なら、右の端にも）。
pub fn edge(lift: Option<&Lift>, i: usize, last: bool) -> Option<Div> {
    let to = lift?.to()?;
    let line = div().absolute().top(u(4.)).bottom(u(2.)).w(u(3.)).rounded(u(2.)).bg(hex(pal::ACCENT));
    if to == i {
        Some(line.left(u(-2.5)))
    } else {
        (last && to == i + 1).then(|| line.right(u(-2.5)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 5px 動くまでは引かない。置く所は札の真ん中で決まり、つかんだ札の前後では何も起きない。最後の札の右なら、いちばん後ろへ。
    #[test]
    fn lands_by_the_middle_of_each_chip() {
        let mids = [(0, 50.), (1, 150.), (2, 250.)];
        let mut l = Lift::new("a", 40.);
        assert!(!l.drag(44., &mids, Some(0)) && !l.on());
        let mut at = |x: f32| {
            l.drag(x, &mids, Some(0));
            l.land(0)
        };
        assert_eq!([at(120.), at(160.), at(300.), at(30.)], [None, Some(1), Some(2), None]);
        let mut l = Lift::new("c", 250.);
        l.drag(60., &mids, Some(2));
        assert_eq!((l.to(), l.land(2), l.lifts("c"), l.lifts("a")), (Some(1), Some(1), true, false));
    }
}

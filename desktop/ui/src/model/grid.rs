//! ダッシュボードの置き場の寸法（今の画面の dashboard.css の .db-screen・.db-grid と、dashboard.js の画面 1 枚の型と同じ式）。
//!
//! 画面 1 枚の型: 12 列 × rows 段の升に、パネルを (x, y, w, h) 升で置く。升の間は横も縦も 10px。グリッドは窓の大きさから決まる
//! （窓の幅 − 左右の余白 12×2・窓の高さ − 見出し帯・道具の段・絞りの段・余白）。

/// 列の数・升の間。
pub const COLS: u32 = 12;
pub const GAP: f32 = 10.;
/// 画面の箱の余白（上 10・左右 12・下 12）と、道具の段・絞りの段の高さ、段の間（絞りの段があると 4・無いと 8）。
pub const PAD_TOP: f32 = 10.;
pub const PAD_SIDE: f32 = 12.;
pub const PAD_BOTTOM: f32 = 12.;
pub const TOOLS_H: f32 = 34.;
pub const SLICER_H: f32 = 32.;
/// 編集のときの道具の段（2 段: 1 段目 34・間 6・2 段目 32。dashboard.css の .db-tools.is-2row）。
pub const TOOLS_EDIT_H: f32 = 34. + 6. + 32.;

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// 道具の段・絞りの段の上の端と、グリッドの箱（窓の座標。見出し帯の下から）。
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct Areas {
    pub tools_y: f32,
    pub slicer_y: Option<f32>,
    /// グリッドの見える箱（縦に並べる型で見ているときは、下の帯の分を引いた物）
    pub grid: Rect,
    /// パネルを置く箱（画面 1 枚の型は grid と同じ。縦に並べる型は scroll_layout）
    pub layout: Rect,
}

/// 窓の大きさ → 段の置き場（header_h は見出し帯の高さ。edit: 編集のとき〈道具の段が 2 段・絞りの段は出さない〉）。
pub fn areas(win_w: f32, win_h: f32, header_h: f32, slicer: bool, edit: bool) -> Areas {
    let tools_y = header_h + PAD_TOP;
    let tools_h = if edit { TOOLS_EDIT_H } else { TOOLS_H };
    let (slicer_y, top) = if slicer && !edit {
        let y = tools_y + tools_h + 4.;
        (Some(y), y + SLICER_H + 4.)
    } else {
        (None, tools_y + tools_h + 8.)
    };
    let grid = Rect { x: PAD_SIDE, y: top, w: (win_w - 2. * PAD_SIDE).max(0.), h: (win_h - top - PAD_BOTTOM).max(0.) };
    Areas { tools_y, slicer_y, grid, layout: grid }
}

/// パネルの置き場（grid-column: x+1 / span w・grid-row: y+1 / span h と同じ）。
pub fn place(grid: &Rect, rows: u32, x: u32, y: u32, w: u32, h: u32) -> Rect {
    let rows = rows.max(1);
    let cw = (grid.w - GAP * (COLS - 1) as f32) / COLS as f32;
    let rh = (grid.h - GAP * (rows - 1) as f32) / rows as f32;
    let span = |n: u32, size: f32| n as f32 * size + n.saturating_sub(1) as f32 * GAP;
    Rect { x: grid.x + x as f32 * (cw + GAP), y: grid.y + y as f32 * (rh + GAP), w: span(w, cw), h: span(h, rh) }
}

/// 縦に並べる型（layout.flow = "scroll"。今の画面の .db-grid.is-scroll）の決まり: 1 段の高さは画面 1 枚の 8 段と同じ高さで固定
/// （measureRow: グリッドの箱の高さから 8 段に割り、48px より低くしない）。グリッドは縦に送り、右に送り棒の幅を空ける
/// （scrollbar-gutter: stable。Chromium の送り棒は 15px）。見ているときは、下に「下にあと n 枚」の帯（高さ 30・上の間 8−2）を出す。
pub const SCREEN_ROWS: u32 = 8;
pub const MIN_ROW_H: f32 = 48.;
pub const GUTTER: f32 = 15.;
pub const FLOWBAR_H: f32 = 30. + 8. - 2.;

/// 縦に並べる型の 1 段の高さ（grid_h はグリッドの箱の高さ。見ているときの下の帯を引く前）。
pub fn scroll_row_h(grid_h: f32) -> f32 {
    ((grid_h - GAP * (SCREEN_ROWS - 1) as f32) / SCREEN_ROWS as f32).floor().max(MIN_ROW_H)
}

/// 縦に並べる型の、パネルを置く仮の箱（見える箱 view の左上から送った分 scroll_y だけ上・幅は送り棒の分を引く・高さは rows 段の分）。
/// place・cell_at にこの箱を渡すと、1 段の高さが row_h になる。
pub fn scroll_layout(view: &Rect, rows: u32, row_h: f32, scroll_y: f32) -> Rect {
    let rows = rows.max(1);
    Rect { x: view.x, y: view.y - scroll_y, w: (view.w - GUTTER).max(0.), h: rows as f32 * row_h + (rows - 1) as f32 * GAP }
}

/// 押した所の升（列・段。升の外・間なら近い升。今の画面の cellAt）。
pub fn cell_at(grid: &Rect, rows: u32, x: f32, y: f32) -> Option<(u32, u32)> {
    let rows = rows.max(1);
    if x < grid.x || y < grid.y || x > grid.x + grid.w || y > grid.y + grid.h {
        return None;
    }
    let cw = (grid.w - GAP * (COLS - 1) as f32) / COLS as f32;
    let rh = (grid.h - GAP * (rows - 1) as f32) / rows as f32;
    let c = (((x - grid.x) / (cw + GAP)) as u32).min(COLS - 1);
    let r = (((y - grid.y) / (rh + GAP)) as u32).min(rows - 1);
    Some((c, r))
}

/// パネルの箱の決まり（.db-p）: 枠 1・余白 上下 8・左右 12。題の段の高さ 26、題の下の添え書きの段 16.8（上 −2・下 2 の間を含めて 16.8）。
pub const PANEL_BORDER: f32 = 1.;
pub const PANEL_PAD_Y: f32 = 8.;
pub const PANEL_PAD_X: f32 = 12.;
pub const HEAD_H: f32 = 26.;
pub const SUB_H: f32 = 16.8;

/// パネルの中身の大きさ（.db-pb の clientWidth・clientHeight。グラフの寸法の元）。sub は題の下の添え書きの段を出すか。
/// clientWidth・clientHeight と同じく整数に丸める（升の段の高さは端数を持つ。f32 の 101.99998 を 102 未満と読むと、目盛りの数・表の行の数が今の画面とずれた）。
pub fn body(panel: &Rect, sub: bool) -> (f32, f32) {
    let (w, h) = body_raw(panel, sub);
    (w.max(0.).round(), h.max(0.).round())
}

/// パネルの中身の大きさの丸める前（下の知らせの段を引いてから丸めるときに使う）
pub fn body_raw(panel: &Rect, sub: bool) -> (f32, f32) {
    let w = panel.w - 2. * (PANEL_BORDER + PANEL_PAD_X);
    let h = panel.h - 2. * (PANEL_BORDER + PANEL_PAD_Y) - HEAD_H - if sub { SUB_H } else { 0. };
    (w, h)
}

/// パネルの下の知らせの段（.db-pf: 11.5px の 1 行〈行の高さ 1.4〉と上の余白 2px）
pub const FOOT_H: f32 = 11.5 * 1.4 + 2.;

/// CSS の格子の fr の配り方（minmax(最小, n fr) の列の並び。free は fr の列に配る幅〈決まった幅の列と間を引いた残り〉）。
/// 1 fr の幅は 残り ÷ fr の計。最小が自分の分より大きい列は最小に留め、その列を除いた残りで 1 fr を求め直す（CSS Grid の
/// 「fr の大きさを求める」と同じ。前は列ごとに max(最小, 分) を別々に取り、最小に留めた列の分だけ計が残りを超えて、右の列が切れていた）。
/// 最小の計が残りを超えるときは、どれも最小（はみ出す。今の画面も同じ）。
pub fn fr_tracks(free: f32, tracks: &[(f32, f32)]) -> Vec<f32> {
    let mut fixed = vec![false; tracks.len()];
    loop {
        let rest = free - tracks.iter().zip(&fixed).filter(|(_, f)| **f).map(|(t, _)| t.0).sum::<f32>();
        let frs: f32 = tracks.iter().zip(&fixed).filter(|(_, f)| !**f).map(|(t, _)| t.1).sum();
        let unit = if frs > 0. { (rest / frs).max(0.) } else { 0. };
        let over: Vec<usize> = (0..tracks.len()).filter(|&i| !fixed[i] && tracks[i].0 > unit * tracks[i].1).collect();
        if over.is_empty() {
            return tracks.iter().zip(&fixed).map(|(t, f)| if *f { t.0 } else { unit * t.1 }).collect();
        }
        over.into_iter().for_each(|i| fixed[i] = true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// fr の配り方: 余れば fr の比、最小に留めた列の分は残りの列から引く、最小の計が足りなければどれも最小。
    #[test]
    fn fr_tracks_like_css_grid() {
        let near = |a: Vec<f32>, b: &[f32]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 0.01);
        assert!(near(fr_tracks(170., &[(96., 1.), (28., 0.7)]), &[100., 70.]));
        // 1 fr = 126/1.7 = 74.1 < 96: 名前は 96、棒は残りの 30（前の形は 52 にして計が 22 はみ出した）
        assert!(near(fr_tracks(126., &[(96., 1.), (28., 0.7)]), &[96., 30.]));
        assert!(near(fr_tracks(100., &[(96., 1.), (28., 0.7)]), &[96., 28.]));
        assert!(near(fr_tracks(1424., &[(468., 0.78), (0., 1.45)]), &[498.08, 925.92]));
        assert!(near(fr_tracks(1000., &[(468., 0.78), (0., 1.45)]), &[468., 532.]));
    }

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.11
    }

    /// 今の画面で測った値（Chromium・3 つの大きさ・絞りの段あり）と同じ。
    #[test]
    fn matches_the_measured_web() {
        for (ww, wh, gw, gh, k41, b57, b77) in [
            (1728., 1152., 1704., 1004., (561.3, 116.8), (704.2, 497.0), (989.8, 877.3)),
            (1536., 864., 1512., 716., (497.3, 80.8), (624.2, 353.0), (877.8, 625.3)),
            (1280., 720., 1256., 572., (412.0, 62.8), (517.5, 281.0), (728.5, 499.3)),
        ] {
            let a = areas(ww, wh, 52., true, false);
            assert_eq!((a.tools_y, a.slicer_y), (62., Some(100.)));
            assert_eq!(a.grid, Rect { x: 12., y: 136., w: gw, h: gh });
            for ((w, h), (pw, ph)) in [((4, 1), k41), ((5, 4), b57), ((7, 7), b77)] {
                let r = place(&a.grid, 8, 0, 0, w, h);
                assert!(near(r.w, pw) && near(r.h, ph), "{ww}: {w}x{h} → {r:?}（Web {pw}×{ph}）");
            }
        }
        let a = areas(1728., 1152., 52., false, false);
        assert_eq!(a.grid.y, 104.);
        assert_eq!(a.grid.h, 1152. - 116.);
        // 編集のとき（Web で測った #dashGrid: 1728 は 12,142,1704×998・1280 は 12,142,1256×566。絞りの段は出さない）
        for (ww, wh, gh) in [(1728., 1152., 998.), (1280., 720., 566.)] {
            let e = areas(ww, wh, 52., true, true);
            assert_eq!((e.slicer_y, e.grid), (None, Rect { x: 12., y: 142., w: ww - 24., h: gh }));
        }
    }

    #[test]
    fn scroll_rows_and_columns() {
        // 今の画面で測った縦に並べる型（編集・#dashGrid）: 1728×1152 は 1 段 116px・1 列 131.578px、1280×720 は 62px・94.25px。
        // 9 段（下の端 8 段＋足す帯）の中身の高さ 1124・638。低い窓でも 48px より低くしない
        for (win, view, row_h, col_w, content) in [((1728., 1152.), 998., 116., 131.578, 1124.), ((1280., 720.), 566., 62., 94.25, 638.)] {
            let a = areas(win.0, win.1, 52., false, true);
            assert!(near(a.grid.h, view), "{}", a.grid.h);
            assert_eq!(scroll_row_h(a.grid.h), row_h);
            let l = scroll_layout(&a.grid, 9, row_h, 30.);
            assert!(near(l.h, content) && near(l.y, a.grid.y - 30.), "{l:?}");
            let p = place(&l, 9, 1, 8, 1, 1);
            assert!(near(p.w, col_w) && near(p.h, row_h) && near(p.y, l.y + 8. * (row_h + GAP)), "{p:?}");
        }
        assert_eq!(scroll_row_h(200.), MIN_ROW_H);
    }

    #[test]
    fn panel_positions_and_bodies() {
        let a = areas(1728., 1152., 52., true, false);
        let board = place(&a.grid, 8, 5, 1, 7, 7);
        assert!(near(board.x, 12. + 5. * 142.83) && near(board.y, 136. + 126.75));
        // 中身の大きさ（Web で測った .db-pb: kpi 535×73・横棒 678×436・板 964×833）
        let (w, h) = body(&place(&a.grid, 8, 0, 0, 4, 1), false);
        assert!(w == 535. && h == 73., "{w}×{h}");
        let (w, h) = body(&place(&a.grid, 8, 0, 1, 5, 4), true);
        assert!(w == 678. && h == 436., "{w}×{h}");
        let (w, h) = body(&board, false);
        assert!(w == 964. && h == 833., "{w}×{h}");
    }
}

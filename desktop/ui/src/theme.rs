//! 色と文字の決まり（今の画面の program/app/static/css/app.css の :root の変数と同じ値。同じ物は同じ色）。
//!
//! 画面のどこでも `rgb(pal::INK)` のように名前で使う（色の値を画面のコードに直書きしない）。字の大きさは `fs::MD`（14px）が本文。
//! 11px 未満は使わない（CLAUDE.md の減点）。CSS の変数を足したら、ここにも同じ名前で足す（後の段の突き合わせの評価関数が値を比べる）。

use gpui::{px, App, Hsla, Pixels, SharedString};

/// 色（0xRRGGBB）。名前は CSS の変数（--bg → BG・--line-soft → LINE_SOFT）。
pub mod pal {
    // 地と面
    pub const BG: u32 = 0xeef2f5;
    pub const SURFACE: u32 = 0xffffff;
    pub const SURFACE_1: u32 = 0xfbfcfd;
    pub const SURFACE_2: u32 = 0xf6f9fb;
    pub const SURFACE_3: u32 = 0xf4f7f9;
    pub const SURFACE_4: u32 = 0xf1f5f8;
    pub const LINE: u32 = 0xdbe3e9;
    pub const LINE_SOFT: u32 = 0xedf1f4;
    // 字
    pub const INK: u32 = 0x1b2733;
    pub const MUTED: u32 = 0x5d6b77;
    pub const FAINT: u32 = 0x8995a0;
    /// 目立たせない値の字（白い地で 4.5 以上の明暗の差）
    pub const QUIET: u32 = 0x6b7883;
    pub const ON_FILL: u32 = 0xffffff;
    // データの種類（見出しの色帯・グラフの系列）: 入力・仕掛＝藍、転写・作業実績＝青緑、ピッチ＝緑、基礎＝灰藍
    pub const H_INPUT: u32 = 0x3f6591;
    pub const H_XFER: u32 = 0x2f7d78;
    pub const H_PITCH: u32 = 0x3f7d55;
    pub const H_META: u32 = 0x4a5a68;
    // 強調（アンバー 1 色）と、その面の上の字
    pub const ACCENT: u32 = 0xe6a52e;
    pub const ACCENT_INK: u32 = 0x3a2a00;
    // 良い・悪い・注意
    pub const OK: u32 = 0x1f7a4d;
    pub const OK_BG: u32 = 0xe0f3e8;
    /// 確かめの窓の上の端の線
    pub const ASK_TOP: u32 = 0xc27a12;
    pub const DANGER: u32 = 0xc0392b;
    pub const DANGER_BG: u32 = 0xfdeeec;
    pub const DANGER_LINE: u32 = 0xe6bcb6;
    pub const WARN_INK: u32 = 0x8a5a00;
    pub const AMBER_SOFT: u32 = 0xfff4e0;
    pub const AMBER_LINE: u32 = 0xe8b44c;
    pub const AMBER_INK: u32 = 0x6b4a0f;
    pub const INFO_SOFT: u32 = 0xe6effa;
    pub const INFO_INK: u32 = 0x2b5a8a;
    pub const PLAIN_SOFT: u32 = 0xeef2f6;
    pub const PLAIN_INK: u32 = 0x5a6b7c;
    // 見出し帯（紺の斜めの濃淡。CSS は linear-gradient(110deg, HEAD_FROM, HEAD_TO)）
    pub const HEAD_FROM: u32 = 0x1c3550;
    pub const HEAD_TO: u32 = 0x2b5f79;
    pub const INPUT_SOFT: u32 = 0xe3ecf5;
    pub const AMBER_PALE: u32 = 0xfff3d6;
    /// 浮かぶ面・メニューの枠（--pop-line）
    pub const POP_LINE: u32 = 0xb9ccd4;
    /// 押せない物の字（--disabled-ink）と、メニューの乗せた行の地（--ll-pale）
    pub const DISABLED: u32 = MUTED;
    pub const LL_PALE: u32 = 0xe5f3f1;
    /// Excel に出す（緑の枠・指を置いた地）
    pub const LL_XL_LINE: u32 = 0x9cc9ad;
    pub const LL_XL_BG: u32 = 0xeaf5ee;
    /// 藍緑の濃い字（--ll-teal-dark）と、読み方の字（--ro-ink）
    pub const LL_TEAL_DARK: u32 = 0x1f5f5b;
    pub const RO_INK: u32 = 0x2c3a46;
    /// 打つ欄の枠と地（--edit-line・--edit-field）
    pub const EDIT_LINE: u32 = 0xecd29a;
    pub const EDIT_FIELD: u32 = 0xfffdf8;
    /// 打っている欄の琥珀の枠（--edit-focus。外の輪は 22% の透け〈--focus-ring〉）
    pub const EDIT_FOCUS: u32 = 0xe6a52e;
}

/// 見出し帯の上の色（app.css の header の決まり。紺の帯の上なので白の濃淡で段を付ける）。
pub mod head {
    /// 札の字（データ元・待機中）・版の札の字
    pub const INK: u32 = 0xdfe9f2;
    /// 接続できている印
    pub const CONN_OK: u32 = 0x9ff0c8;
    /// タブの下にある面（選んだタブは頁の地と同じ色で、下の面とつながる）
    pub const TAB_SEL: u32 = super::pal::BG;
    /// 選んだ計算のタブの、ロットの札の地
    pub const LOT_BG: u32 = 0xdfeaf5;
    /// 一覧の画面のタブの上の線・2 段目の字と枠（今の画面の .ll-equipbar）
    pub const JOIN: u32 = 0x7fd3c9;
    pub const BAR_INK: u32 = 0xdbe7ed;
    pub const BAR_NOTE: u32 = 0xd3e0e7;
    pub const BAR_LINE: u32 = 0xc9d9e0;
    /// 自分の札の枠（区分の色）: 開発者・メンテナンス者・設備作業者
    pub const ROLE_DEV: u32 = 0xb9a4ff;
    pub const ROLE_MAINT: u32 = 0x8fd3c9;
    pub const ROLE_OP: u32 = 0xffd58a;
}

/// ダッシュボードの色（dashboard.css・lotlist-pivot.css・dashboard-panels.js の決まり）。
pub mod dash {
    /// データの種類の色（題の点・系列の 1 色目）: 品質データ・作業実績・ほかのデータ元
    pub const SRC_LOT: u32 = 0xb5822a;
    pub const SRC_WORK: u32 = super::pal::H_XFER;
    pub const SRC_OTHER: u32 = super::pal::H_INPUT;
    /// 強調の枠（上の帯）と、その中の数の色
    pub const EMPH_BAR: u32 = 0x33414e;
    pub const EMPH_NUM: u32 = 0x24446a;
    /// 0 本の印（前日 0 本）の地と字・「設備にありません」などの淡い字
    pub const ZERO_BG: u32 = 0xfbe7e3;
    pub const ZERO_INK: u32 = 0x7a2d22;
    pub const NOTE_INK: u32 = 0x5f6e7c;
    /// グラフ: 軸の字・補助線・底の線・値の札の字
    pub const AXIS: u32 = 0x5d6b78;
    pub const GRID_LINE: u32 = 0xe6ebf0;
    pub const BASE_LINE: u32 = 0x9aa7b2;
    /// 月の境目の縦の点線（.pv-msep）と月の名前（.pv-mname）
    pub const MONTH_SEP: u32 = 0x8a98a6;
    pub const MONTH_NAME: u32 = 0x3e4d5a;
    pub const VALUE_INK: u32 = 0x2b3a47;
    /// 軸の名前（lotlist-pivot.css の .pv-axn: 12px・太字）
    pub const AXIS_NAME: u32 = 0x3e4d5a;
    /// 種類の色（名前ごとに決まる色。lotlist-pivot-charts.js の CAT。データの種類の色と警告の赤は使わない）
    pub const CAT: [u32; 6] = [0x7658ae, 0x5c8a2a, 0x8a5f18, 0x5a6f77, 0x7a7a1f, 0x8e4f76];
}

/// 表だけの形の色（lotlist-pivot.css の .pv-table）。
pub mod tbl {
    /// 見出し: 角・値の名前・小計と総計
    pub const CORNER: u32 = 0x3e4d5a;
    pub const MEAS: u32 = 0x56677a;
    pub const TOTAL: u32 = 0x5f6f80;
    /// 地: 小計の列とその他の行・総計の列・小計の行・総計の行。総計の上の線・その他の字
    pub const STC: u32 = 0xf6f8fa;
    pub const GTC: u32 = 0xeef3f7;
    pub const SUB: u32 = 0xf2f6f9;
    pub const GRAND: u32 = 0xe6edf3;
    pub const RULE: u32 = 0xc9d4de;
    pub const OTHER_INK: u32 = 0x4a5866;
}

/// 字の大きさ（px。CSS の --fs-*）。
pub mod fs {
    pub const XS: f32 = 11.5;
    pub const SM: f32 = 12.5;
    pub const MD: f32 = 14.0;
    pub const LG: f32 = 15.0;
    pub const XL: f32 = 18.0;
}

/// 角の丸み（CSS の --radius）・見出し帯の高さ（--header-h）・まとまりの間（--gap）。
pub const RADIUS: f32 = 10.0;
pub const HEADER_H: f32 = 52.0;
pub const GAP: f32 = 12.0;

/// 画面の字体（Windows は今の画面と同じ Yu Gothic UI。ほかの OS は LS_UI_FONT、無ければ Noto Sans CJK JP〈fonts-noto-cjk〉）。
/// 太字の書体がある字体を選ぶ: GPUI（cosmic-text）は Chromium と違い太字を合成しないので、IPA フォント（普通の太さしか無い）では
/// 見出し・数の太字が細く出る（段 G1 の撮影で見つけた）。Windows の Yu Gothic UI には太字がある。
pub fn ui_font() -> SharedString {
    if cfg!(windows) {
        "Yu Gothic UI".into()
    } else {
        std::env::var("LS_UI_FONT").unwrap_or_else(|_| "Noto Sans CJK JP".into()).into()
    }
}

/// 数・時刻の字体（等幅。Windows は今の画面と同じ Consolas）。
pub fn mono_font() -> SharedString {
    if cfg!(windows) {
        "Consolas".into()
    } else {
        "DejaVu Sans Mono".into()
    }
}

/// 部品集（gpui-component）の色と字を、今の画面の決まりに合わせる。
pub fn apply(cx: &mut App) {
    use gpui_component::theme::Theme;
    let t = Theme::global_mut(cx);
    let c = |v: u32| -> Hsla { gpui::rgb(v).into() };
    t.font_family = ui_font();
    t.font_size = px(fs::MD);
    t.mono_font_family = mono_font();
    t.mono_font_size = px(fs::SM);
    t.radius = px(6.);
    t.radius_lg = px(RADIUS);
    t.shadow = false;
    t.colors.background = c(pal::SURFACE);
    t.colors.foreground = c(pal::INK);
    t.colors.border = c(pal::LINE);
    t.colors.input = c(pal::LINE);
    t.colors.primary = c(pal::H_INPUT);
    t.colors.primary_foreground = c(pal::ON_FILL);
    t.colors.ring = c(pal::ACCENT);
    t.colors.muted = c(pal::SURFACE_4);
    t.colors.muted_foreground = c(pal::MUTED);
    t.colors.popover = c(pal::SURFACE);
    t.colors.popover_foreground = c(pal::INK);
}

thread_local! {
    /// いま描いている所の縮め（CSS の transform: scale と同じ。組んでいるパネルだけが 1 より小さくなる）
    static ZOOM: std::cell::Cell<f32> = const { std::cell::Cell::new(1.) };
    static BARS: std::cell::Cell<f32> = const { std::cell::Cell::new(0.) };
}

/// 画面の中身が始まる所（窓の上から）: 見出しと、その下に出ている帯（切断・推奨・更新の指示）。
pub fn head_h() -> f32 {
    HEADER_H + BARS.with(|b| b.get())
}

/// 見出しの下に出ている帯の高さを決める（枠が、中身を描く前に）。
pub fn set_bars(h: f32) {
    BARS.with(|b| b.set(h));
}

/// px の短い書き方（画面のコードで `u(8.)`）。縮めて見せる所（zoomed の中）では、縮めた長さ。
pub fn u(v: f32) -> Pixels {
    px(v * zoom())
}

/// いま描いている所の縮め
pub fn zoom() -> f32 {
    ZOOM.with(|z| z.get())
}

/// f の中の u を z 倍にする（組んでいるパネルを、確定後の大きさで組んだまま縮めて見せる。字・線・間がどれも同じ割合で縮むので、
/// 字の置き場は確定後と替わらない。置いた後に描く canvas の分は widgets::Zoomed が受け持つ）
pub fn zoomed<R>(z: f32, f: impl FnOnce() -> R) -> R {
    let old = ZOOM.with(|c| c.replace(z));
    let out = f();
    ZOOM.with(|c| c.set(old));
    out
}

/// 地 a に字の色 b を t だけ混ぜる（CSS の color-mix(in srgb)）。
pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    [16, 8, 0].iter().fold(0, |acc, sh| {
        let (x, y) = (((a >> sh) & 255) as f32, ((b >> sh) & 255) as f32);
        acc | (((x + (y - x) * t).round() as u32) << sh)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 見出しの下に帯が出ている間は、中身がその分だけ下から始まる（窓の下の端が切れない）。
    #[test]
    fn the_content_starts_below_the_bands() {
        set_bars(46.);
        let with = head_h();
        set_bars(0.);
        assert_eq!((with, head_h()), (HEADER_H + 46., HEADER_H));
    }

    /// 色の値が今の画面の CSS（app.css の :root）と同じ（CSS を直してここを直し忘れると落ちる）。
    #[test]
    fn colors_match_the_web_css() {
        let css = include_str!("../../../program/app/static/css/app.css");
        let var = |name: &str| -> u32 {
            let at = css.find(&format!("--{name}:#")).unwrap_or_else(|| panic!("app.css に --{name} がありません"));
            let hex = &css[at + name.len() + 4..at + name.len() + 10];
            u32::from_str_radix(hex, 16).unwrap()
        };
        let pairs = [
            ("bg", pal::BG),
            ("surface", pal::SURFACE),
            ("surface-1", pal::SURFACE_1),
            ("surface-2", pal::SURFACE_2),
            ("surface-3", pal::SURFACE_3),
            ("surface-4", pal::SURFACE_4),
            ("line", pal::LINE),
            ("line-soft", pal::LINE_SOFT),
            ("ink", pal::INK),
            ("muted", pal::MUTED),
            ("faint", pal::FAINT),
            ("h-input", pal::H_INPUT),
            ("h-xfer", pal::H_XFER),
            ("h-pitch", pal::H_PITCH),
            ("h-meta", pal::H_META),
            ("accent", pal::ACCENT),
            ("accent-ink", pal::ACCENT_INK),
            ("ok", pal::OK),
            ("ok-bg", pal::OK_BG),
            ("danger", pal::DANGER),
            ("danger-bg", pal::DANGER_BG),
            ("danger-line", pal::DANGER_LINE),
            ("warn-ink", pal::WARN_INK),
            ("amber-soft", pal::AMBER_SOFT),
            ("amber-line", pal::AMBER_LINE),
            ("amber-ink", pal::AMBER_INK),
            ("info-soft", pal::INFO_SOFT),
            ("info-ink", pal::INFO_INK),
            ("plain-soft", pal::PLAIN_SOFT),
            ("plain-ink", pal::PLAIN_INK),
            ("input-soft", pal::INPUT_SOFT),
            ("amber-pale", pal::AMBER_PALE),
        ];
        for (name, v) in pairs {
            assert_eq!(var(name), v, "--{name}");
        }
        assert!(css.contains("linear-gradient(110deg,#1c3550,#2b5f79)"), "見出し帯の色");
        for (name, v) in [("fs-xs", fs::XS), ("fs-sm", fs::SM), ("fs-md", fs::MD), ("fs-lg", fs::LG), ("fs-xl", fs::XL)] {
            assert!(css.contains(&format!("--{name}:{v}px")), "--{name}");
        }
    }

    /// 見出し帯・ダッシュボードの色が、今の画面の CSS・JS の字と同じ（変数に無い色は、その字が書いてあるかで見る）。
    #[test]
    fn literal_colors_match_the_web() {
        let app = include_str!("../../../program/app/static/css/app.css");
        let dash_css = include_str!("../../../program/app/static/css/dashboard.css");
        let pivot = include_str!("../../../program/app/static/css/lotlist-pivot.css");
        let charts = include_str!("../../../program/app/static/js/lotlist-pivot-charts.js");
        let panels = include_str!("../../../program/app/static/js/dashboard-panels.js");
        let hex = |v: u32| format!("#{v:06x}");
        for v in [head::INK, head::CONN_OK, head::ROLE_DEV, head::ROLE_MAINT, head::ROLE_OP] {
            assert!(app.contains(&hex(v)), "app.css に {}", hex(v));
        }
        for v in [dash::EMPH_BAR, dash::EMPH_NUM, dash::ZERO_BG, dash::ZERO_INK, dash::NOTE_INK] {
            assert!(dash_css.contains(&hex(v)), "dashboard.css に {}", hex(v));
        }
        for v in [dash::AXIS, dash::GRID_LINE, dash::BASE_LINE, dash::VALUE_INK, dash::MONTH_SEP, dash::MONTH_NAME] {
            assert!(pivot.contains(&hex(v)), "lotlist-pivot.css に {}", hex(v));
        }
        for v in [tbl::CORNER, tbl::MEAS, tbl::TOTAL, tbl::STC, tbl::GTC, tbl::SUB, tbl::GRAND, tbl::RULE, tbl::OTHER_INK] {
            assert!(pivot.contains(&hex(v)), "lotlist-pivot.css に {}", hex(v));
        }
        let cat = dash::CAT.iter().map(|v| format!("\"{}\"", hex(*v))).collect::<Vec<_>>().join(", ");
        assert!(charts.contains(&format!("const CAT = [{cat}]")), "lotlist-pivot-charts.js の CAT");
        assert!(
            panels.contains(&format!(
                "lot: \"{}\", work: \"{}\", src: \"{}\"",
                hex(dash::SRC_LOT),
                hex(dash::SRC_WORK),
                hex(dash::SRC_OTHER)
            )),
            "dashboard-panels.js の SOURCE_COLOR"
        );
    }

    /// 組んでいるパネルの縮め: 中の u だけが縮み、出たら元に戻る。
    #[test]
    fn zoom_scales_only_inside() {
        assert_eq!(zoomed(0.5, || (u(10.), zoomed(0.8, || u(10.)))), (px(5.), px(8.)));
        assert_eq!(u(10.), px(10.));
    }
}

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

/// 画面の字体（Windows は今の画面と同じ Yu Gothic UI。ほかの OS は入っている日本語の字体。撮影は IPA フォント）。
pub fn ui_font() -> SharedString {
    if cfg!(windows) {
        "Yu Gothic UI".into()
    } else {
        std::env::var("LS_UI_FONT").unwrap_or_else(|_| "IPAPGothic".into()).into()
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

/// px の短い書き方（画面のコードで `u(8.)`）。
pub fn u(v: f32) -> Pixels {
    px(v)
}

#[cfg(test)]
mod tests {
    use super::*;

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
        ];
        for (name, v) in pairs {
            assert_eq!(var(name), v, "--{name}");
        }
        assert!(css.contains("linear-gradient(110deg,#1c3550,#2b5f79)"), "見出し帯の色");
        for (name, v) in [("fs-xs", fs::XS), ("fs-sm", fs::SM), ("fs-md", fs::MD), ("fs-lg", fs::LG), ("fs-xl", fs::XL)] {
            assert!(css.contains(&format!("--{name}:{v}px")), "--{name}");
        }
    }
}

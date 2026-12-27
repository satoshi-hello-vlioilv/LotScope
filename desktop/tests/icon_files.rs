//! 焼いたアイコンの絵（program/tools/icon-build.mjs が焼く。組むたびには描かない）が、Windows の読める .ico と 256px の PNG か。
//! .ico は大きさごとの PNG（16〜256px・32bit）を持ち、起動画面のコイル（splash/coil.svg）はアイコンの元の絵（icons/icon.svg）と同じ金属の色。

use std::path::PathBuf;

const SIZES: [u32; 8] = [16, 20, 24, 32, 40, 48, 64, 256];

fn read(rel: &str) -> Vec<u8> {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(rel);
    std::fs::read(&p).unwrap_or_else(|e| panic!("{} が読めません: {e}", p.display()))
}

/// PNG の頭と IHDR の幅・高さ・ビットの深さ・色の形（6 = RGBA）
fn png_head(b: &[u8]) -> (u32, u32, u8, u8) {
    assert!(b.starts_with(b"\x89PNG\r\n\x1a\n") && &b[12..16] == b"IHDR", "PNG の頭でない");
    let u = |i: usize| u32::from_be_bytes(b[i..i + 4].try_into().unwrap());
    (u(16), u(20), b[24], b[25])
}

#[test]
fn the_icon_holds_every_size_as_png() {
    let ico = read("icons/icon.ico");
    let u16_at = |i: usize| u16::from_le_bytes(ico[i..i + 2].try_into().unwrap());
    let u32_at = |i: usize| u32::from_le_bytes(ico[i..i + 4].try_into().unwrap());
    assert_eq!((u16_at(0), u16_at(2), u16_at(4) as usize), (0, 1, SIZES.len()), "ICO の頭（予約 0・種類 1・枚数）");
    for (i, size) in SIZES.iter().enumerate() {
        let e = 6 + 16 * i;
        let (w, h) = (if ico[e] == 0 { 256 } else { ico[e] as u32 }, if ico[e + 1] == 0 { 256 } else { ico[e + 1] as u32 });
        assert_eq!((w, h, u16_at(e + 4), u16_at(e + 6)), (*size, *size, 1, 32), "{size}px の項");
        let (n, off) = (u32_at(e + 8) as usize, u32_at(e + 12) as usize);
        assert_eq!(png_head(&ico[off..off + n]), (*size, *size, 8, 6), "{size}px の中身は RGBA の PNG");
    }
}

/// SVG の中の、コイルの胴の金属の色の並び（linearGradient "side"）
fn metal(svg: &str) -> Vec<&str> {
    let from = svg.find("id=\"side\"").expect("コイルの胴の色が無い");
    let side = &svg[from..from + svg[from..].find("</linearGradient>").unwrap()];
    side.split("stop-color=\"").skip(1).map(|s| s.split('"').next().unwrap()).collect()
}

#[test]
fn the_splash_shows_the_same_coil_as_the_icon() {
    assert_eq!(png_head(&read("icons/icon.png")), (256, 256, 8, 6), "窓の絵");
    let text = |rel: &str| String::from_utf8(read(rel)).unwrap();
    let (page, coil, icon) = (text("splash/index.html"), text("splash/coil.svg"), text("icons/icon.svg"));
    assert!(page.contains("href=\"coil.svg\""), "起動画面がコイルの絵を指していない");
    assert!(metal(&coil).len() > 4, "金属の色の数");
    assert_eq!(metal(&coil), metal(&icon), "起動画面のコイルとアイコンのコイルの色");
}

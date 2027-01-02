//! いま見えている画面を、用紙（横）1 枚に印刷する（今の画面の hardcopy.js の print と app.css の #hcPrint）。
//!
//! 紙の上の置き方（`fit`）は画面の作りも印刷の仕組みも知らない純粋な関数。Windows の印刷の窓（PrintDlg）と描くところ（GDI）は下の `win` だけ。
//! 印刷の窓は開いている間ずっと待つので、画面の糸では開かない（画面の描き直しを止めない。閉じるまで画面を触れなくするのは窓の側がする）。

use gpui::{App, Task, Window};
use image::RgbaImage;

/// 印刷する 1 枚。
pub struct Sheet {
    pub img: RgbaImage,
    /// 見出しの左（アプリと画面の名前）
    pub left: String,
    /// 見出しの右（印刷した時）
    pub right: String,
}

/// 印刷の口。→ 送ったプリンターの名前（窓で「キャンセル」を押したら None）
pub type Print = fn(&mut App, Option<isize>, Sheet) -> Task<Result<Option<String>, String>>;

/// 見出しの字。
pub fn caption(app: &str, screen: &str, now: chrono::NaiveDateTime) -> [String; 2] {
    [format!("{app}　{screen}"), format!("{} に印刷", now.format("%Y/%m/%d %H:%M"))]
}

/// 用紙（どれも、プリンターの点の数）。
#[derive(Clone, Copy, Debug)]
pub struct Paper {
    /// 紙の大きさ
    pub size: [i32; 2],
    /// 左と上の、刷れない縁
    pub edge: [i32; 2],
    /// 刷れる所の大きさ
    pub room: [i32; 2],
    /// 1 インチの点の数
    pub dpi: [i32; 2],
}

/// 紙の上の置き場（左・上・右・下。刷れる所の左上から）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fit {
    pub text: [i32; 4],
    pub img: [i32; 4],
    /// 見出しの字の高さ
    pub high: i32,
}

/// 余白 8mm・見出し 9pt・その下 3pt・残りに絵を（形を変えずに）収める。刷れない縁が 8mm より広い紙は、縁まで。
pub fn fit(p: &Paper, img: [u32; 2]) -> Option<Fit> {
    let side = |i: usize| {
        let gap = (p.dpi[i] as f32 * 8. / 25.4).round() as i32;
        let from = (gap - p.edge[i]).max(0);
        (from, (p.size[i] - gap - p.edge[i]).min(p.room[i]))
    };
    let ((left, right), (top, bottom)) = (side(0), side(1));
    let pt = |v: f32| (p.dpi[1] as f32 * v / 72.).round() as i32;
    let line = pt(9. * 1.3);
    let at = top + line + pt(3.);
    let (w, h) = (right - left, bottom - at);
    if w <= 0 || h <= 0 || img.contains(&0) {
        return None;
    }
    // 縦と横で点の細かさが違うプリンターでも、絵の形は変えない
    let wide = img[0] as f32 / img[1] as f32 * p.dpi[0] as f32 / p.dpi[1] as f32;
    let iw = (w as f32).min(h as f32 * wide);
    let x = left + ((w as f32 - iw) / 2.).round() as i32;
    let end = [x + iw.round() as i32, at + (iw / wide).round() as i32];
    Some(Fit { text: [left, top, right, top + line], img: [x, at, end[0], end[1]], high: pt(9.) })
}

/// 印刷の窓を、どの窓の上に出すか。
#[cfg(windows)]
pub fn owner(window: &Window) -> Option<isize> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get()),
        _ => None,
    }
}

#[cfg(not(windows))]
pub fn owner(_: &Window) -> Option<isize> {
    None
}

/// 印刷の窓を出して、選んだプリンターへ送る。
#[cfg(windows)]
pub fn native(cx: &mut App, owner: Option<isize>, sheet: Sheet) -> Task<Result<Option<String>, String>> {
    let (tell, told) = futures_channel::oneshot::channel();
    std::thread::spawn(move || {
        let _ = tell.send(win::ask(owner, &sheet));
    });
    cx.background_executor().spawn(async move { told.await.unwrap_or_else(|_| Err("印刷の途中で止まりました".into())) })
}

#[cfg(not(windows))]
pub fn native(_: &mut App, _: Option<isize>, _: Sheet) -> Task<Result<Option<String>, String>> {
    Task::ready(Err("印刷の窓は Windows だけにあります".into()))
}

#[cfg(windows)]
pub mod win {
    use super::{fit, Fit, Paper, Sheet};
    use image::RgbaImage;
    use std::ffi::c_void;
    use std::path::Path;
    use windows::core::{w, HSTRING, PCWSTR};
    use windows::Win32::Foundation::{GlobalFree, COLORREF, HGLOBAL, HWND, RECT};
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::Storage::Xps::{AbortDoc, EndDoc, EndPage, StartDocW, StartPage, DOCINFOW};
    use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};
    use windows::Win32::UI::Controls::Dialogs::*;

    /// 持っている間だけ使う、プリンターの描き先。
    struct Dc(HDC);

    impl Drop for Dc {
        fn drop(&mut self) {
            // SAFETY: 作ったか受け取った描き先を、持ち主が 1 度だけ片付ける
            let _ = unsafe { DeleteDC(self.0) };
        }
    }

    /// 印刷の窓が貸す覚え（プリンターの設定と名前）。
    struct Mem(HGLOBAL);

    impl Mem {
        /// 中身を触る。
        fn with<T>(&self, f: impl FnOnce(*mut c_void) -> T) -> Option<T> {
            if self.0.is_invalid() {
                return None;
            }
            // SAFETY: 印刷の窓から受け取った覚え。触っている間だけ留める
            unsafe {
                let p = GlobalLock(self.0);
                let got = (!p.is_null()).then(|| f(p));
                let _ = GlobalUnlock(self.0);
                got
            }
        }
    }

    impl Drop for Mem {
        fn drop(&mut self) {
            if !self.0.is_invalid() {
                // SAFETY: 印刷の窓から受け取った覚えは、呼んだ側が片付ける決まり
                let _ = unsafe { GlobalFree(Some(self.0)) };
            }
        }
    }

    fn blank(flags: PRINTDLGEX_FLAGS) -> PRINTDLGW {
        PRINTDLGW { lStructSize: size_of::<PRINTDLGW>() as u32, Flags: flags, ..Default::default() }
    }

    /// ふだんのプリンターの設定を、用紙を横にして。プリンターが 1 台も無ければ None（窓の側が、そう言う）。
    fn usual() -> Option<(Mem, Mem)> {
        let mut d = blank(PD_RETURNDEFAULT);
        // SAFETY: 大きさを入れた構造体を渡す。窓は出ない
        if !unsafe { PrintDlgW(&mut d) }.as_bool() {
            return None;
        }
        let (mode, names) = (Mem(d.hDevMode), Mem(d.hDevNames));
        mode.with(|p| {
            // SAFETY: この覚えの中身は DEVMODEW
            let m = unsafe { &mut *p.cast::<DEVMODEW>() };
            m.Anonymous1.Anonymous1.dmOrientation = DMORIENT_LANDSCAPE as i16;
            m.dmFields |= DM_ORIENTATION;
        });
        Some((mode, names))
    }

    /// 選んだプリンターの名前。
    fn printer(names: &Mem) -> String {
        let name = names.with(|p| {
            // SAFETY: この覚えの中身は DEVNAMES と、その後ろに並ぶ字（頭から数えた字の数の所に、0 で終わる名前がある）
            unsafe {
                let at = (*p.cast::<DEVNAMES>()).wDeviceOffset as usize;
                PCWSTR(p.cast::<u16>().add(at)).to_string().unwrap_or_default()
            }
        });
        name.unwrap_or_default()
    }

    /// 印刷の窓を出す。
    pub fn ask(owner: Option<isize>, sheet: &Sheet) -> Result<Option<String>, String> {
        let mut d = blank(PD_RETURNDC | PD_NOSELECTION | PD_NOPAGENUMS | PD_USEDEVMODECOPIESANDCOLLATE);
        d.hwndOwner = HWND(owner.unwrap_or_default() as *mut c_void);
        if let Some((mode, names)) = usual() {
            (d.hDevMode, d.hDevNames) = (mode.0, names.0);
            // 窓に渡した覚えは、窓が別の物に替えることがある（片付けるのは、戻ってきた物）
            std::mem::forget((mode, names));
        }
        // SAFETY: 大きさを入れた構造体を渡す。戻るのは窓を閉じた後
        let ok = unsafe { PrintDlgW(&mut d) }.as_bool();
        let (_mode, names) = (Mem(d.hDevMode), Mem(d.hDevNames));
        if !ok {
            // SAFETY: 直前の窓の訳を読むだけ
            let why = unsafe { CommDlgExtendedError() };
            return match why {
                COMMON_DLG_ERRORS(0) => Ok(None),
                PDERR_NODEFAULTPRN | PDERR_NODEVICES => Err("使えるプリンターがありません".into()),
                e => Err(format!("印刷の窓を開けませんでした（{}）", e.0)),
            };
        }
        let dc = Dc(d.hDC);
        if dc.0.is_invalid() {
            return Err("プリンターにつながりませんでした".into());
        }
        send(&dc, sheet, None)?;
        Ok(Some(printer(&names)))
    }

    /// 名前のプリンターで、窓を出さずにファイルへ刷る（自己診断。無いプリンターなら None）。
    pub fn to_file(name: &str, out: &Path, sheet: &Sheet) -> Option<Result<(), String>> {
        // SAFETY: 名前の字は呼び終わるまで生きている
        let dc = Dc(unsafe { CreateDCW(None, &HSTRING::from(name), None, None) });
        (!dc.0.is_invalid()).then(|| send(&dc, sheet, Some(out)))
    }

    fn paper(dc: HDC) -> Paper {
        // SAFETY: 描き先の大きさを読むだけ
        let n = |k| unsafe { GetDeviceCaps(Some(dc), k) };
        Paper {
            size: [n(PHYSICALWIDTH), n(PHYSICALHEIGHT)],
            edge: [n(PHYSICALOFFSETX), n(PHYSICALOFFSETY)],
            room: [n(HORZRES), n(VERTRES)],
            dpi: [n(LOGPIXELSX), n(LOGPIXELSY)],
        }
    }

    /// 1 枚を送る。
    fn send(dc: &Dc, sheet: &Sheet, out: Option<&Path>) -> Result<(), String> {
        let at = fit(&paper(dc.0), [sheet.img.width(), sheet.img.height()]).ok_or("用紙が小さすぎます")?;
        let (name, out) = (HSTRING::from(&sheet.left), out.map(|p| HSTRING::from(p.as_os_str())));
        let info = DOCINFOW {
            cbSize: size_of::<DOCINFOW>() as i32,
            lpszDocName: PCWSTR(name.as_ptr()),
            lpszOutput: out.as_ref().map_or(PCWSTR::null(), |o| PCWSTR(o.as_ptr())),
            ..Default::default()
        };
        let no = || "プリンターへ送れませんでした".to_string();
        // SAFETY: 生きている描き先と、呼び終わるまで生きている字を渡す
        unsafe {
            if StartDocW(dc.0, &info) <= 0 {
                return Err(no());
            }
            if StartPage(dc.0) > 0 && draw(dc.0, &at, sheet).is_ok() && EndPage(dc.0) > 0 && EndDoc(dc.0) > 0 {
                return Ok(());
            }
            AbortDoc(dc.0);
        }
        Err(no())
    }

    /// 見出しと絵を描く。
    fn draw(dc: HDC, at: &Fit, sheet: &Sheet) -> Result<(), String> {
        // 1 画素 3 つの字・下の行から（どのプリンターの係も受ける形）。1 行は 4 の倍数に詰める
        let (w, h) = (sheet.img.width() as usize, sheet.img.height() as usize);
        let row = (w * 3).next_multiple_of(4);
        let mut bits = vec![0u8; row * h];
        for (x, y, p) in sheet.img.enumerate_pixels() {
            let i = (h - 1 - y as usize) * row + x as usize * 3;
            bits[i..i + 3].copy_from_slice(&[p.0[2], p.0[1], p.0[0]]);
        }
        let head = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w as i32,
            biHeight: h as i32,
            biPlanes: 1,
            biBitCount: 24,
            ..Default::default()
        };
        let info = BITMAPINFO { bmiHeader: head, ..Default::default() };
        let [l, t, r, b] = at.img;
        // SAFETY: 絵の字は大きさどおりに並べてあり、呼び終わるまで生きている。選んだ字の形は、元へ戻してから片付ける
        unsafe {
            let font = |weight: FONT_WEIGHT| {
                let (set, out, clip) = (DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS);
                CreateFontW(-at.high, 0, 0, 0, weight.0 as i32, 0, 0, 0, set, out, clip, CLEARTYPE_QUALITY, 0, w!("Yu Gothic UI"))
            };
            SetBkMode(dc, TRANSPARENT);
            SetTextColor(dc, COLORREF(0));
            let line = |words: &str, font: HFONT, right: bool, room: &mut RECT| {
                let old = SelectObject(dc, font.into());
                let mut words: Vec<u16> = words.encode_utf16().collect();
                let side = if right { DT_RIGHT } else { DT_LEFT | DT_END_ELLIPSIS };
                DrawTextW(dc, &mut words, room, side | DT_SINGLELINE | DT_NOPREFIX);
                let mut size = Default::default();
                let _ = GetTextExtentPoint32W(dc, &words, &mut size);
                SelectObject(dc, old);
                let _ = DeleteObject(font.into());
                size.cx
            };
            let [tl, tt, tr, tb] = at.text;
            let used = line(&sheet.right, font(FW_NORMAL), true, &mut RECT { left: tl, top: tt, right: tr, bottom: tb });
            line(&sheet.left, font(FW_BOLD), false, &mut RECT { left: tl, top: tt, right: tr - used - at.high, bottom: tb });
            SetStretchBltMode(dc, HALFTONE);
            let _ = SetBrushOrgEx(dc, 0, 0, None);
            let from = Some(bits.as_ptr().cast());
            let done = StretchDIBits(dc, l, t, r - l, b - t, 0, 0, w as i32, h as i32, from, &info, DIB_RGB_COLORS, SRCCOPY);
            (done > 0).then_some(()).ok_or_else(|| "絵を描けませんでした".into())
        }
    }

    /// 紙の代わりの絵に描く（自己診断。プリンターの無い PC でも、描くところを確かめる）。
    pub fn proof(p: &Paper, sheet: &Sheet) -> Result<RgbaImage, String> {
        let at = fit(p, [sheet.img.width(), sheet.img.height()]).ok_or("用紙が小さすぎます")?;
        let [w, h] = p.room;
        let head = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        };
        let info = BITMAPINFO { bmiHeader: head, ..Default::default() };
        // SAFETY: 描き先に付けた絵の字（w × h × 4）は、絵を片付けるまで生きている
        unsafe {
            let dc = Dc(CreateCompatibleDC(None));
            let mut bits = std::ptr::null_mut();
            let map = CreateDIBSection(Some(dc.0), &info, DIB_RGB_COLORS, &mut bits, None, 0).map_err(|e| e.to_string())?;
            let old = SelectObject(dc.0, map.into());
            let _ = PatBlt(dc.0, 0, 0, w, h, WHITENESS);
            let drawn = draw(dc.0, &at, sheet);
            let _ = GdiFlush();
            let got = std::slice::from_raw_parts(bits.cast::<u8>(), (w * h * 4) as usize).to_vec();
            SelectObject(dc.0, old);
            let _ = DeleteObject(map.into());
            drawn?;
            let px = got.as_chunks::<4>().0.iter().flat_map(|c| [c[2], c[1], c[0], 255]).collect();
            RgbaImage::from_raw(w as u32, h as u32, px).ok_or_else(|| "絵の大きさが違います".into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A4 の横・300 点（刷れない縁 4mm）。
    const A4: Paper = Paper { size: [3508, 2480], edge: [47, 47], room: [3414, 2386], dpi: [300, 300] };

    /// 見出しと絵は余白 8mm の中に収まり、絵の形は変わらない。
    #[test]
    fn fits_one_landscape_sheet() {
        let f = fit(&A4, [2160, 1440]).unwrap();
        // 8mm = 94 点。刷れる所の左上からは 47 点。見出しは 9pt の字が 1 行
        assert_eq!((f.text, f.high), ([47, 47, 3367, 96], 38));
        assert_eq!(f.img, [47, 109, 3367, 2322]);
        // 縦が先に一杯になる画面は、左右の真ん中へ
        assert_eq!(fit(&A4, [1600, 1200]).unwrap().img, [220, 109, 3193, 2339]);
    }

    /// 絵の形は、縦長の紙・細かさの違うプリンターでも変わらない。
    #[test]
    fn keeps_the_shape_on_any_paper() {
        for (paper, img) in [
            (A4, [1920, 1080]),
            (Paper { size: [2480, 3508], room: [2386, 3414], ..A4 }, [2160, 1440]),
            (Paper { size: [7016, 2480], edge: [94, 47], room: [6828, 2386], dpi: [600, 300] }, [2160, 1440]),
            (Paper { edge: [200, 200], room: [3108, 2080], ..A4 }, [1280, 720]),
        ] {
            let [l, t, r, b] = fit(&paper, img).unwrap().img;
            assert!(l >= 0 && t >= 0 && r <= paper.room[0] && b <= paper.room[1], "{paper:?}");
            let shape = ((r - l) as f32 / paper.dpi[0] as f32) / ((b - t) as f32 / paper.dpi[1] as f32);
            assert!((shape / (img[0] as f32 / img[1] as f32) - 1.).abs() < 0.002, "{paper:?}");
        }
    }

    /// 札のような小さな紙・空の絵は刷らない。
    #[test]
    fn refuses_what_cannot_be_printed() {
        let tiny = Paper { size: [200, 150], edge: [0, 0], room: [200, 150], dpi: [300, 300] };
        assert_eq!(fit(&tiny, [100, 100]), None);
        assert_eq!(fit(&A4, [0, 100]), None);
    }

    #[test]
    fn says_what_and_when() {
        let now = chrono::NaiveDate::from_ymd_opt(2027, 1, 2).unwrap().and_hms_opt(13, 5, 59).unwrap();
        assert_eq!(caption("LotScope", "品質異常", now), ["LotScope　品質異常", "2027/01/02 13:05 に印刷"]);
    }
}

//! 長期推移・設備の実力の図（段 G2c-4e。今の画面の longChart）。置き場と字は model::long が決め、ここは描くだけ。

use super::look::{mark, Ink};
use super::panel::{dashed, dr_rect, in_label, night_line, note, ref_label, with_legend, Nums, HALO, THIN};
use crate::model::long::{Long, Role, GROUP_FS, TAG_FS};
use crate::theme::{dash as dc, u, zoom};
use crate::widgets::{alpha, hex, rect, text_at, Align};
use gpui::prelude::*;
use gpui::{div, Div, FontWeight, Window};

/// 平均線の太さ（.lt-avg）と、過去の年と今年の区切りの線の色（.lt-sep: 4 引いて 4 空ける）・「なし」の字の色（.lt-none）
const AVG_W: f32 = 1.8;
const SEP: u32 = 0x9aa7b2;
/// まだ来ない月の目盛り（目盛りの灰より少し淡い。読める濃さ 4.5 以上）
const FUTURE: u32 = 0x62707c;
const NOTHING: u32 = 0x66727e;

/// 図と凡例の段（低い図は、知らせも凡例と同じ段）。
pub fn long(t: &Long, w: f32, window: &Window, ink: Ink, style: &str, nums: &mut Nums) -> Div {
    let chart = chart(t, w, window.scale_factor() * zoom(), ink, style, nums);
    let chart = nums.tips(chart, crate::model::tip::long(t));
    with_legend(chart, &t.legend, t.legend_below, &t.note, w, window, ink)
}

fn chart(t: &Long, w: f32, scale: f32, ink: Ink, style: &str, nums: &mut Nums) -> Div {
    let g = div().flex_none().w_full().h(u(t.h)).relative();
    if !t.empty.is_empty() {
        return g.child(note(&t.empty, ink));
    }
    let mut g = crate::probe::Row::new(g);
    let (x1, base) = (w - t.pr, t.pt + t.ih);
    for (f, label) in &t.ticks {
        let y = t.pt + t.ih * (1. - f);
        if t.grid {
            g = g.child(rect(t.pl, y, x1 - t.pl, 1., alpha(dc::GRID_LINE, ink.rule)), None);
        }
        g = g.child(text_at(label.clone(), t.pl - 6., y + 4., t.fs, t.pl - 8., Align::End).text_color(hex(ink.axis)), None);
    }
    if let Some(x) = t.sep {
        let (mut y, end) = (t.pt - 6., t.h - 4.);
        while y < end {
            g = g.child(rect(x - 0.5, y, 1., 4f32.min(end - y), hex(SEP)), None);
            y += 8.;
        }
    }
    for r in &t.rects {
        let (x, y, bw, h) = super::look::snap((r.x, r.y, r.w, r.h), scale);
        let bar = mark(x, y, bw, h, r.color, r.op, if r.styled { style } else { "" });
        g = match &r.key {
            Some(k) => {
                let (el, id) = nums.wrap(dr_rect(bar), k.clone(), r.title.clone(), String::new());
                g.child(el, Some(id))
            }
            None => g.child(bar, None),
        };
        // 積んだ段の境（今の画面は白い縁 1）。段の上の端に地の色の線
        if r.edge {
            g = g.child(rect(x, y, bw, 1., hex(ink.surface)), None);
        }
    }
    g = g.child(rect(t.pl, base, x1 - t.pl, 1., alpha(dc::BASE_LINE, ink.rule)), None);
    for r in &t.refs {
        for &(a, b) in &r.segs {
            for seg in dashed(a, b, r.at, hex(r.color)) {
                g = g.child(seg, None);
            }
        }
        g = g.child(ref_label(r, x1 - 2., r.at - 4., t.fs, Align::End, ink), None);
    }
    // 夜の枠では平均線を明るく（緑・紫のままでは地に沈む）
    let avg = |c: u32| if ink.night() { night_line(c, ink) } else { c };
    for l in &t.lines {
        let (on, off) = l.dash;
        let mut x = l.x0;
        while x < l.x1 {
            g = g.child(rect(x, l.y - AVG_W / 2., on.min(l.x1 - x), AVG_W, hex(avg(l.color))), None);
            x += on + off;
        }
    }
    for (x, y, tw, th, color) in t.lines.iter().filter_map(|l| l.tag.map(|b| (b.0, b.1, b.2, b.3, avg(l.color)))) {
        let b = div().absolute().left(u(x)).top(u(y)).w(u(tw)).h(u(th)).rounded(u(4.)).border(u(1.2)).border_color(hex(color));
        g = g.child(b.bg(alpha(ink.surface, 0.94)), None);
    }
    for x in &t.texts {
        // 字の箱は、入る幅を model が決めた後なので広めに（切らない）
        let at = |dx: f32, dy: f32, fs: f32, al: Align| text_at(x.text.clone(), x.x + dx, x.y + dy, fs, 480., al);
        let mid = |fs: f32| at(0., 0., fs, Align::Middle);
        // 縁取り（色 c・細さ k）
        let halo = |mut g: crate::probe::Row, c: u32, k: f32| {
            for (dx, dy) in HALO {
                g = g.child(at(dx * k, dy * k, t.fs, Align::Middle).font_weight(FontWeight::BOLD).text_color(hex(c)), None);
            }
            g
        };
        let txt = match x.role {
            Role::Tick => mid(t.fs).text_color(hex(ink.axis)),
            Role::Future => mid(t.fs).text_color(hex(if ink.night() { ink.axis } else { FUTURE })),
            Role::Nothing => mid(11.).text_color(hex(if ink.night() { ink.axis } else { NOTHING })),
            Role::Group => mid(GROUP_FS).font_weight(FontWeight::BOLD).text_color(hex(ink.month)),
            Role::Tag => {
                let c = x.color.unwrap_or(ink.value);
                at(0., 0., TAG_FS, Align::End).font_weight(FontWeight::BOLD).text_color(hex(if ink.night() { ink.value } else { c }))
            }
            Role::Inside => {
                g = halo(g, crate::model::look::mix(x.color.unwrap_or(ink.value), 0, 0.67), THIN);
                in_label(mid(t.fs))
            }
            Role::Value => {
                g = halo(g, ink.surface, 1.);
                mid(t.fs).font_weight(FontWeight::BOLD).text_color(hex(ink.value))
            }
        };
        g = g.child(txt, None);
    }
    g.done()
}

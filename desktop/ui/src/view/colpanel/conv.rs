//! 「表示列」の窓の、変換表の帯（列の一覧の上）: この表に当てられる数と「まとめて当てる」。「選ぶ」で、表ごとに当てるかを決める。

use super::*;
use crate::model::conv;

impl ListView {
    /// 変換表の帯（マスタに変換表が無ければ出さない）。
    pub(super) fn conv_strip(&self, cx: &mut Cx) -> Option<Div> {
        let p = self.panel.as_ref()?;
        let l = &p.s.draft;
        let v = conv::strip(&self.convs, &p.conv_off, &l.ordered(&self.raw, &self.lot), &l.value()["formulas"])?;
        let quiet = v.lines.is_empty();
        let mut bar = Row::new(div().flex().items_center().gap(u(8.)).min_h(u(34.)));
        bar = bar.child(div().flex_none().font_weight(FontWeight::BOLD).text_size(u(12.5)).child("変換表"), None);
        let ink = if quiet { pal::MUTED } else { pal::INK };
        bar = bar.child(line(v.words.clone()).flex_1().min_w_0().text_ellipsis().text_size(u(12.5)).text_color(hex(ink)), None);
        if !v.go.is_empty() {
            let b = ghost_btn(v.go.clone()).h(u(26.));
            let b = if v.picks == 0 {
                b.text_color(hex(pal::MUTED)).opacity(0.6).id("lc-cv-go")
            } else {
                let b = b.text_color(hex(pal::H_INPUT)).border_color(hex(pal::H_INPUT)).id("lc-cv-go").cursor_pointer();
                b.on_click(cx.listener(|me, _, _, cx| {
                    let items = me.convs.clone();
                    let off = me.panel.as_ref().map(|p| p.conv_off.clone()).unwrap_or_default();
                    me.draft(cx, |s, d| s.convert(&items, &off, d));
                    if let Some(p) = &mut me.panel {
                        p.show = true;
                        p.conv_open = false;
                    }
                }))
            };
            let tip = "コードを名前に替えたり、区分の列を足したりします。「保存」するまでは確定しません";
            bar = bar.child(b.tooltip(move |w, cx| Tooltip::new(tip).build(w, cx)), Some("lcConvGo".into()));
        }
        let open = p.conv_open;
        let more =
            ghost_btn(if open { "閉じる ▴" } else { "選ぶ ▾" }).h(u(26.)).w(u(70.)).justify_center().id("lc-cv-more").cursor_pointer();
        let more = more.on_click(cx.listener(|me, _, _, cx| {
            if let Some(p) = &mut me.panel {
                p.conv_open = !p.conv_open;
            }
            cx.notify();
        }));
        bar = bar.child(more, Some("lcConvMore".into()));
        let out = div().flex().flex_col().flex_none().px(u(12.)).border_t_1().border_color(hex(pal::LINE_SOFT)).bg(hex(pal::SURFACE_1));
        let out = out.child(bar.done());
        if !open {
            return Some(out);
        }
        let mut list = div().flex().flex_col().pb(u(8.));
        for x in &v.lines {
            list = list.child(self.conv_line(x, cx));
        }
        if !v.none.is_empty() {
            // 当てられない表は名だけ（名の途中で折らない。足りない列は指を置くと出る）
            let names = v.none.iter().enumerate().map(|(i, (name, why))| {
                let tip = SharedString::from(why.clone());
                let d = div().id(("lc-cv-none", i)).flex_none().whitespace_nowrap().child(name.clone());
                d.tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx))
            });
            let names = div().flex().flex_wrap().flex_1().min_w_0().gap_x(u(12.)).children(names);
            let head = div().flex_none().w(u(126.)).child(format!("元の列が無い {} つ", v.none.len()));
            let d = div().flex().py(u(4.)).border_t_1().border_color(hex(pal::LINE_SOFT)).text_size(u(12.)).line_height(u(20.));
            list = list.child(d.text_color(hex(pal::MUTED)).child(head).child(names));
        }
        let list = div().id("lc-cv-list").max_h(u(252.)).overflow_y_scroll().child(list);
        Some(out.child(list))
    }

    /// 表 1 つ: 当てるか・何が替わるか・中身。
    fn conv_line(&self, x: &conv::Line, cx: &mut Cx) -> Div {
        let id = probe::id("lcCv", Some(&x.name));
        let (name, on) = (x.name.clone(), x.on);
        // 名・何をするか・中身の 3 つの列にそろえる（1 行ずつ。中身が切れたら指を置くと全部）
        let ink = if x.done { pal::OK } else { pal::INK };
        let mark = div().flex().flex_none().w(u(20.)).child(fx_tag(x.replace));
        let how = line(x.how.clone()).flex_none().w(u(126.)).text_ellipsis().text_size(u(12.5)).text_color(hex(ink));
        let words = line(x.note.clone()).flex_1().min_w_0().text_ellipsis().text_size(u(12.)).text_color(hex(pal::MUTED));
        let tip = format!("{}: {}", x.how, x.note);
        let d = div().flex().items_center().gap(u(8.)).h(u(26.)).border_t_1().border_color(hex(pal::LINE_SOFT));
        let d = d.child(checkbox(on, false, x.done));
        let d = d
            .child(line(x.name.clone()).flex_none().w(u(104.)).text_ellipsis().font_weight(FontWeight::BOLD))
            .child(mark)
            .child(how)
            .child(words);
        let d = d.id(id.clone()).tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx)).when(!x.done, |d| {
            d.cursor_pointer().hover(|s| s.bg(hex(HOVER))).on_click(cx.listener(move |me, _, _, cx| {
                if let Some(p) = &mut me.panel {
                    p.conv_off.retain(|n| *n != name);
                    if on {
                        p.conv_off.push(name.clone());
                    }
                }
                cx.notify();
            }))
        });
        Row::new(div()).child(d, Some(id)).done()
    }
}

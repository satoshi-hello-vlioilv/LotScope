//! 「Excel に出力」（一覧の道具の段の右の端。版 3.212.0）。行を 5000 ずつ読み、裏の糸で Excel に組んで「ダウンロード」へ置く。

use super::list::ListView;
use crate::api::api;
use crate::jsnum::num;
use crate::model::listexport::{self as le, Job};
use crate::model::{listmark as lm, listslicer as sl};
use crate::save;
use gpui::prelude::*;
use gpui::{Context, Div, Stateful};
use gpui_component::tooltip::Tooltip;
use serde_json::Value;

impl ListView {
    pub(super) fn excel_btn(&self, chip: Stateful<Div>, narrow: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        // 出す行が無ければ、押す前に分かる形にする
        let none = !self.busy && self.pages.count == 0;
        let off = none || save::busy(cx);
        let tip = if none {
            "出す行がありません（検索・条件・スライサーを確かめてください）"
        } else {
            "いまの検索・条件・スライサー・並びに当たる全件を、表示列の見え方のまま Excel に出します"
        };
        super::saved::excel_look(chip, if narrow { "Excel" } else { "Excel に出力" }, off)
            .tooltip(move |w, cx| Tooltip::new(tip).build(w, cx))
            .when(!off, |d| d.on_click(cx.listener(|me, _, _, cx| me.excel(cx))))
    }

    /// 「出力の条件」のシートの、一覧の側の行（表・検索・条件・スライサー・当たる件数）。
    pub(super) fn export_conds(&self) -> Vec<[String; 2]> {
        self.conds_head().into_iter().chain(self.conds_end()).collect()
    }

    fn conds_head(&self) -> Vec<[String; 2]> {
        let layout = self.layout();
        let or_none = |t: &str| if t.is_empty() { "（なし）".to_string() } else { t.to_string() };
        let at = Some(crate::model::list::hm(self.source["at"].as_f64().unwrap_or(0.))).filter(|t| !t.is_empty());
        let from = Some(self.source["remote"].as_str().unwrap_or("")).filter(|t| !t.is_empty()).unwrap_or("-");
        let from = format!("{from}{}", at.map(|t| format!("（{t} の版）")).unwrap_or_default());
        let mut out: Vec<[String; 2]> = vec![
            [if self.src.by_equip() { "設備・表" } else { "表" }.into(), self.src.at(&self.table)],
            ["元データ".into(), from],
            ["検索".into(), or_none(&self.search)],
        ];
        out.extend(self.drill.as_ref().map(|d| ["明細の絞り".into(), d.words()]));
        let conds: Vec<String> = self.cond.fs.iter().map(crate::model::vfilter::cond_label).collect();
        out.extend(if conds.is_empty() { vec![or_none("")] } else { conds }.into_iter().map(|t| ["条件".into(), t]));
        for c in self.shown_cards().iter().filter(|c| sl::active(c)) {
            let name = layout.label(c["column"].as_str().unwrap_or("")).to_string();
            let vals = || sl::strs(&c["sel"]).iter().map(|v| sl::shown(v).to_string()).collect::<Vec<_>>().join("・");
            out.push(if sl::is_time(c) {
                [format!("スライサー: {name}（期間）"), sl::time_text(c)]
            } else {
                [format!("スライサー: {name}"), vals()]
            });
        }
        out
    }

    /// 出力の条件の終わり（作業でまとめる形・当たる件数）。
    fn conds_end(&self) -> impl Iterator<Item = [String; 2]> {
        let work = self.work_view().filter(|_| self.work_order().is_some()).map(|w| w.view().conds(&self.label_of())).unwrap_or_default();
        let all = ["絞り込みに当たる件数".into(), format!("{} 件", num(self.pages.count as f64))];
        work.into_iter().chain([all])
    }

    /// 一覧の出力には、色付けと並びも書く（当たる件数の前）。
    fn export_words(&self) -> Vec<[String; 2]> {
        let mut out = self.conds_head();
        out.extend(le::mark_words(&self.marks()));
        out.push(le::sort_words(&self.order(), &self.layout()));
        out.extend(self.conds_end());
        out
    }

    /// いまの見え方のまま、当たる全件を Excel に出す。
    fn excel(&mut self, cx: &mut Context<Self>) {
        let total = self.pages.count;
        if self.busy {
            return self.tell("一覧を読み終えてから出力してください", cx);
        }
        let Some(turn) = save::begin(cx, "Excel に出力しています") else { return };
        if total > le::MAX {
            let words =
                format!("{} 件あり、Excel の 1 枚に入る {} 行を超えます。条件で絞ってください。", num(total as f64), num(le::MAX as f64));
            return save::fail(cx, turn, words);
        }
        let rules = self.marks();
        let mut hits = lm::Hits::default();
        hits.begin(&rules);
        let more = Some(hits.param()).filter(|m| !m.is_empty()).map(|m| ("marks", m));
        let asks: Vec<String> = (0..total.div_ceil(le::PAGE))
            .map(|p| self.src.asked(self.page_query(p, le::PAGE, more.clone().into_iter().collect())))
            .collect();
        let layout = self.layout();
        let cols = layout.visible(&self.names, &self.lot);
        let made = self.made.again(&layout, &self.raw);
        let mut job = Job {
            title: self.src.title(),
            cols,
            layout,
            lot: self.lot.clone(),
            rules,
            hits,
            rows: Vec::new(),
            conds: self.export_words(),
            work: None,
        };
        // 作業でまとめているとき: 行ごとの日・直と、作業ごとの行の数（読みながらためる）
        let work = self
            .work_order()
            .is_some()
            .then(|| (self.work_conf(), self.work.d.clone(), self.work_pick().cloned(), self.group.runs.clone()));
        let (mut places, label) = (Vec::new(), self.label_of());
        let (api, hold, loaded, list_api) = (api(cx), api(cx).hold(), self.loaded, self.src.api.clone());
        let now = chrono::Local::now();
        let (name, table) = (self.src.name.clone(), self.src.at(&self.table));
        cx.spawn(async move |_, cx| {
            let _hold = hold;
            for (p, q) in asks.into_iter().enumerate() {
                let words = format!("行を読んでいます {} / {} 件", num(job.rows.len() as f64), num(total as f64));
                let go = cx.update(|cx| save::step(cx, turn, words, job.rows.len() as f32 / total as f32));
                if !go {
                    return;
                }
                let task = cx.update(|cx| api.send_keep(cx, "GET", &list_api, q, Value::Null));
                let wrong = match task.await {
                    Ok(d) if !d["error"].is_null() => d["error"].as_str().unwrap_or("").to_string(),
                    // 途中で新しい版を取り込んだ: 前の版の行と混ぜない
                    Ok(d) if d["source"]["copiedAt"].as_f64() != loaded || d["count"].as_u64() != Some(total as u64) => {
                        "読んでいる間に元データが新しくなりました。一覧を更新してから、もう一度出力してください。".into()
                    }
                    Ok(mut d) => {
                        job.hits.take(&d, p * le::PAGE, false);
                        if let Value::Array(xs) = d["work"]["rows"].take() {
                            places.extend(xs);
                        }
                        if let Value::Array(mut rows) = d["rows"].take() {
                            rows.iter_mut().for_each(|r| made.fill(r));
                            job.rows.extend(rows);
                        }
                        continue;
                    }
                    Err(e) => e,
                };
                return cx.update(|cx| save::fail(cx, turn, format!("一覧を読めませんでした: {wrong}")));
            }
            if let Some((c, d, pick, runs)) = &work {
                let w = crate::model::work::Work { c, d, pick: pick.as_ref() };
                let len = |r: &Value| std::iter::repeat_n(r[0].as_u64().unwrap_or(1) as usize, r[0].as_u64().unwrap_or(1) as usize);
                let lens = runs.as_array().into_iter().flatten().flat_map(len);
                let cells = places.iter().zip(lens).map(|(x, n)| w.sheet_cells(x, n)).collect();
                job.work = Some(le::Works { heads: w.sheet_heads(), cells, sheet: w.sheet(&label) });
            }
            job.conds.insert(0, ["一覧".into(), name.clone()]);
            let name = save::safe(&format!("{name}_{table}_{}.xlsx", now.format("%Y%m%d-%H%M")));
            let when = now.format("%Y/%m/%d %H:%M").to_string();
            save::excel(cx, turn, name, move || job.sheets(when)).await;
        })
        .detach();
    }
}

//! 浮かぶ「値で絞る」の面の動き（今の画面の value-filter.js の open と、dashboard-editor.js の editCond）。
//! 面の中の変更は OK を押すまで持ち主に渡さない（キャンセル・Esc・外の押下で閉じると捨てる）。「絞り込みを外す」はすぐ戻す。
//! 値の候補は、持ち主の組み（その列の条件を除く）に当たる行の値と件数。描く物は model::vfilter::PopIn が決める。
//! 部品の中の押下・打つ欄は、パネルを絞る面と同じ名前（vf-*・Field::Search・Field::Cv）で来る（面は 1 つしか開かない）。

use super::Dashboard;
use crate::api::api;
use crate::model::dfilter as df;
use crate::model::pop::Kind;
use crate::model::vfilter::{Answer, Owner, PopIn};
use crate::view::dfilter::{DfAct, VfAct};
use gpui::{Context, Window};
use serde_json::{json, Value};

type Cx<'a> = Context<'a, Dashboard>;

impl Dashboard {
    /// 持ち主の今の条件の並び（無ければ None: 持ち主が閉じた）。
    fn vfp_filters(&self, owner: Owner) -> Option<Value> {
        match owner {
            Owner::Compose => self.input.edit.as_ref()?.compose.as_ref().map(|c| c.t()["filters"].clone()),
        }
    }

    /// 開く（anchor は札の名前〈probe〉。面はその札の下に出す）。値の候補を読み、検索の欄に入る。
    pub(super) fn vfp_open(&mut self, owner: Owner, col: &str, anchor: &str, window: &mut Window, cx: &mut Cx) {
        let (pop, ask) = match owner {
            Owner::Compose => {
                let Some(c) = self.input.edit.as_ref().and_then(|e| e.compose.as_ref()) else { return };
                let date = c.field(col).is_some_and(|f| crate::model::slice::truthy(&f["date"]));
                let pop = PopIn::open(owner, col, date, &c.t()["filters"]);
                // その列の条件を除いた組みに当たる行の値と件数（今の画面の Q.valuesOf(ask, col, {date})）
                let mut p = c.t().clone();
                p["filters"] =
                    json!(c.t()["filters"].as_array().into_iter().flatten().filter(|f| f["column"] != col).cloned().collect::<Vec<_>>());
                (pop, df::values_ask(&p, col, date, "", &json!({})))
            }
        };
        let date = pop.vf.date;
        self.df_flush_now(cx);
        self.input.vfp = Some(pop);
        self.input.pop = Some(Kind::Vf);
        self.input.menu = None;
        self.input.confirm.clear();
        self.pop_at = cx.try_global::<crate::probe::Probes>().and_then(|p| p.0.get(anchor).copied());
        self.df_sync(window, cx);
        // 今の画面と同じく、開いたら値の検索の欄に入る
        self.fields.search.update(cx, |s, cx| s.focus(window, cx));
        let t = api(cx).send(cx, "POST", "/api/dashboard/query", String::new(), ask);
        let want = col.to_string();
        cx.spawn(async move |this, cx| {
            let r = t.await;
            let _ = this.update(cx, |me, cx| {
                let Some(v) = me.input.vfp.as_mut().filter(|v| v.column == want) else { return };
                match r {
                    Ok(d) if d.get("error").is_none() => v.vf.values = Some(df::values_of(&d, date)),
                    Ok(d) => v.vf.err = d["error"].as_str().unwrap_or("値を読めませんでした").to_string(),
                    Err(e) => v.vf.err = e,
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// 答えを持ち主に渡して閉じる（持ち主が閉じていれば捨てる）。
    fn vfp_apply(&mut self, r: Answer, window: &mut Window, cx: &mut Cx) {
        let Some(v) = self.input.vfp.take() else { return };
        self.input.pop = None;
        self.pop_at = None;
        let Some(fs) = self.vfp_filters(v.owner) else { return cx.notify() };
        let next = v.apply_to(&fs, &r);
        match v.owner {
            Owner::Compose => {
                if let Some(c) = self.input.edit.as_mut().and_then(|e| e.compose.as_mut()) {
                    c.t_mut()["filters"] = next;
                }
                self.de_after_cond(window, cx);
            }
        }
    }

    /// 面の中で押した物（部品の押下・比べ方の選び・下のボタン）。
    pub(super) fn vfp_act(&mut self, a: DfAct, window: &mut Window, cx: &mut Cx) {
        let Some(p) = self.input.vfp.as_mut() else { return };
        match a {
            DfAct::PopOk => {
                let r = p.vf.result();
                return self.vfp_apply(r, window, cx);
            }
            DfAct::PopClear => return self.vfp_apply(Answer { picked: None, conds: Vec::new() }, window, cx),
            DfAct::PopCancel | DfAct::Close => return self.close_pop(cx),
            DfAct::Sel(name) => p.sel = if p.sel.as_deref() == Some(name.as_str()) { None } else { Some(name) },
            DfAct::Pick(name, v) => {
                p.sel = None;
                if let Some(i) = name.strip_prefix("vf-op=").and_then(|i| i.parse::<usize>().ok()) {
                    p.vf.cond_op(i, &v);
                }
                self.df_sync(window, cx);
            }
            DfAct::Vf(_, a) => {
                let x = &mut p.vf;
                match a {
                    VfAct::All(on) => x.toggle_all(on),
                    VfAct::V(v, on) => x.toggle(&v, on),
                    VfAct::AddMode(on) => x.add = on,
                    VfAct::CTog => x.cond_toggle(),
                    VfAct::CAdd => x.cond_add(),
                    VfAct::CDel(i) => x.cond_del(i),
                    VfAct::Clear => x.clear(),
                }
                self.df_sync(window, cx);
            }
            _ => {}
        }
        cx.notify();
    }

    /// 打つ欄（値を検索・条件の値）が変わった。面の中だけ描き直す（OK まで持ち主に渡さない）。
    pub(super) fn vfp_field(&mut self, text: String, cond: Option<usize>, cx: &mut Cx) {
        let Some(v) = self.input.vfp.as_mut().map(|p| &mut p.vf) else { return };
        match cond {
            None if v.search != text => v.set_search(&text),
            Some(i) => match v.conds.get_mut(i) {
                Some(c) if c.value != text => c.value = text,
                _ => return,
            },
            _ => return,
        }
        cx.notify();
    }
}

//! パネルを絞る面の動き（今の画面の dashboard-filter.js の open・openSec・pickCol・onClick・onChange と、dashboard.js の openFilter・setQuick）。
//! 絞り込みは、この PC の見え方（覚えの tpa.dash.v1 の quick）。変えるとすぐ効く（面の字はその場で描き直し、パネルの引き直しは続けて変えた最後から
//! 0.3 秒後に 1 回。今の画面は面の字も値で絞る部品の 0.12 秒〈打つ字は 0.35 秒〉の後に描き直し、パネルはさらに 0.2 秒後）。
//! 値の候補と設備の候補・カラムは、面を開いたとき（列を替えたとき）に読む。描く物は model::dfilter・model::vfilter が決める。

use super::{Dashboard, Field};
use crate::api::api;
use crate::model::dfilter::{self as df, DfIn};
use crate::model::pop::Kind;
use crate::model::slice;
use crate::model::vfilter::{self as vf, Vf};
use crate::view::dfilter::{DfAct, VfAct};
use gpui::{Context, Window};
use serde_json::{json, Value};
use std::time::Duration;

/// 変更を効かせるまで待つ時間（続けて変えたら最後の 1 回だけ。df_emit）。
const EMIT: Duration = Duration::from_millis(300);

impl Dashboard {
    /// 絞っているパネルの組み。
    fn df_panel(&self) -> Option<Value> {
        let id = self.input.filter.as_ref()?.panel.clone();
        self.panels().into_iter().find(|p| p["id"].as_str() == Some(id.as_str()))
    }

    /// パネルの「絞る」（data-db-filter）・右クリックの「このパネルを絞る…」。開いていれば閉じるだけ（今の画面の openFilter）。
    pub(super) fn open_filter(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.input.pop == Some(Kind::Filter) {
            self.close_pop(cx);
            return;
        }
        self.df_flush_now(cx);
        let Some(p) = self.panels().into_iter().find(|p| p["id"].as_str() == Some(id)) else { return };
        let (did, memo, _, _) = self.here();
        let srcs: Vec<Value> = self.input.sources.as_ref().and_then(|s| s["items"].as_array().cloned()).unwrap_or_default();
        let has_equip = df::has_equip(&p, &srcs);
        self.input.filter =
            Some(DfIn { panel: id.to_string(), q: df::start(&memo["quick"][did.as_str()][id]), has_equip, ..Default::default() });
        self.pop_at = cx.try_global::<crate::probe::Probes>().and_then(|x| x.0.get(&format!("db-filter={id}")).copied());
        self.input.pop = Some(Kind::Filter);
        self.input.menu = None;
        self.input.confirm.clear();
        window.focus(&self.focus, cx);
        cx.notify();
        // 設備の候補（合わせた表は表の行の設備・ほかは数える）とカラムを読み、開く段を決める
        let a = api(cx);
        let board_keys = (p["visual"] == "board")
            .then(|| match self.input.answers.get(id) {
                Some(Ok(d)) => Some(
                    crate::model::board::board(&p, d).rows.into_iter().filter(|r| r.group.is_none()).map(|r| r.name).collect::<Vec<_>>(),
                ),
                _ => None,
            })
            .flatten();
        let eq_tasks = (has_equip && board_keys.is_none()).then(|| {
            let (all, d) = df::equip_asks(&p);
            (
                all.map(|b| a.send(cx, "POST", "/api/dashboard/query", String::new(), b)),
                a.send(cx, "POST", "/api/dashboard/query", String::new(), d),
            )
        });
        let fields = a.send(cx, "POST", "/api/dashboard/fields", String::new(), df::fields_ask(&p));
        let want = id.to_string();
        cx.spawn_in(window, async move |this, cx| {
            let mut err = String::new();
            let equips = match (board_keys, eq_tasks) {
                (Some(k), _) => Some(k.into_iter().map(|n| vf::Val { value: n.clone(), label: n, count: None }).collect()),
                (None, Some((all, d))) => {
                    let all = match all {
                        Some(t) => Some(t.await),
                        None => None,
                    };
                    match (all.transpose(), d.await) {
                        (Ok(all), Ok(d)) => Some(df::equips_of(all.as_ref(), &d)),
                        (Err(e), _) | (_, Err(e)) => {
                            err = e;
                            None
                        }
                    }
                }
                _ => None,
            };
            let fields = fields.await;
            let _ = this.update_in(cx, |me, window, cx| {
                let Some(f) = me.input.filter.as_mut().filter(|f| f.panel == want) else { return };
                match fields {
                    Ok(x) => f.fields = Some(x),
                    Err(e) => err = e,
                }
                f.equips = equips;
                f.err = err;
                if !f.err.is_empty() {
                    cx.notify();
                    return;
                }
                // 開く段: 値で絞っていればその列・設備を選んでいれば設備・どちらも無ければ値と条件
                let first = vf::by_column(&f.q["filters"]).first().map(|x| x.0.clone());
                let eqs = f.q["equips"].as_array().is_some_and(|a| !a.is_empty());
                me.df_open_sec(if first.is_some() || !eqs { "val" } else { "eq" }, window, cx);
                if let Some(c) = first {
                    me.df_pick_col(&c, window, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// 段を開く（1 つだけ・同じ段は畳む）。設備の段を初めて開くとき、設備の値で絞る部品を作る。
    fn df_open_sec(&mut self, k: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(f) = self.input.filter.as_mut() else { return };
        f.sec = if f.sec == k { String::new() } else { k.to_string() };
        f.sel = None;
        if f.sec == "eq" && f.vf_eq.is_none() {
            if let Some(items) = &f.equips {
                let eqs: Vec<String> =
                    f.q["equips"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
                let mut v = Vf::new((!eqs.is_empty()).then_some(eqs), Vec::new(), false, true);
                v.values = Some(items.clone());
                f.vf_eq = Some(v);
            }
        }
        self.df_sync(window, cx);
        cx.notify();
    }

    /// 値で絞る列を選ぶ（部品を作り直す。空なら畳む）。値の候補は、ほかの列の絞り込みに当たる行で数える。
    fn df_pick_col(&mut self, col: &str, window: &mut Window, cx: &mut Context<Self>) {
        let p = self.df_panel();
        let Some(f) = self.input.filter.as_mut() else { return };
        f.col = col.to_string();
        f.vf = None;
        if !col.is_empty() {
            let date = f
                .fields
                .as_ref()
                .and_then(|x| x["fields"].as_array()?.iter().find(|y| y["column"] == col).map(|y| slice::truthy(&y["date"])))
                .unwrap_or(false);
            let (picked, conds) = vf::from_filters(col, &f.q["filters"]);
            f.vf = Some(Vf::new(picked, conds, date, false));
            if let Some(p) = p {
                let t = api(cx).send(cx, "POST", "/api/dashboard/query", String::new(), df::values_ask(&p, col, date, col, &f.q));
                let want = col.to_string();
                cx.spawn(async move |this, cx| {
                    let r = t.await;
                    let _ = this.update(cx, |me, cx| {
                        let Some(v) = me.input.filter.as_mut().filter(|f| f.col == want).and_then(|f| f.vf.as_mut()) else { return };
                        match r {
                            Ok(d) => v.values = Some(df::values_of(&d, date)),
                            Err(e) => v.err = e,
                        }
                        cx.notify();
                    });
                })
                .detach();
            }
        }
        self.df_sync(window, cx);
    }

    /// 打つ欄（値を検索・条件の値・期間の数）を、いま見えている部品の値にそろえる（打った知らせは出さない）。
    pub(super) fn df_sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // いま見えている値で絞る部品（浮かぶ面か、パネルを絞る面の開いている段の部品）
        let v = if self.input.pop == Some(Kind::Vf) {
            self.input.vfp.as_ref().map(|p| &p.vf)
        } else {
            self.input.filter.as_ref().and_then(|f| match f.sec.as_str() {
                "eq" => f.vf_eq.as_ref(),
                "val" => f.vf.as_ref(),
                _ => None,
            })
        };
        let search = v.map(|v| v.search.clone()).unwrap_or_default();
        let conds: Vec<(String, String)> = v.map(|v| v.conds.iter().map(|c| (c.value.clone(), c.op.clone())).collect()).unwrap_or_default();
        let n = self.input.filter.as_ref().map(|f| df::period_n(&f.q["period"])).unwrap_or(0);
        let fields = (self.fields.search.clone(), self.fields.cv.clone(), self.fields.pn.clone());
        fields.0.update(cx, |s, cx| {
            if s.value() != search {
                s.set_value(search, window, cx);
            }
        });
        for (i, st) in fields.1.iter().enumerate() {
            let (val, op) = conds.get(i).cloned().unwrap_or_default();
            st.update(cx, |s, cx| {
                if s.value() != val {
                    s.set_value(val, window, cx);
                }
                let hint = if vf::rel_unit(&op).is_some() {
                    "数（例: 7）"
                } else if vf::is_text_op(&op) {
                    "値（* ? が使えます）"
                } else {
                    "値"
                };
                s.set_placeholder(hint, window, cx);
                s.set_disabled(vf::no_value_op(&op), cx);
            });
        }
        let n = if n > 0 { n.to_string() } else { String::new() };
        fields.2.update(cx, |s, cx| {
            if s.value() != n {
                s.set_value(n, window, cx);
            }
        });
    }

    /// 絞り込みを効かせる（今の画面の onChange → setQuick・refresh）。面の字はすぐ描き直し、パネルの引き直しと覚えの書き込みは
    /// 続けて変えた最後から EMIT 待って 1 回だけ（今の画面は値で絞る部品が 120ms〈打つ字は 350ms〉、面が 200ms 待つ。打つたびに
    /// 問い合わせない）。待つ間は問い合わせの口に「待っている」と控える（撮影の道具が、効かせ終わるまで待つ）。
    fn df_emit(&mut self, cx: &mut Context<Self>) {
        let hold = api(cx).hold();
        self.df_wait = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(EMIT).await;
            let _ = this.update(cx, |me, cx| {
                me.df_wait = None;
                me.df_flush(cx);
            });
            drop(hold);
        }));
        cx.notify();
    }

    /// 待っている変更があれば、すぐ効かせる（面を閉じる・別のパネルの面を開く前）。
    pub(super) fn df_flush_now(&mut self, cx: &mut Context<Self>) {
        if self.df_wait.take().is_some() {
            self.df_flush(cx);
        }
    }

    /// 絞り込みを覚えに書き、パネルを引き直す（空なら覚えから消す）。
    fn df_flush(&mut self, cx: &mut Context<Self>) {
        let Some(f) = self.input.filter.as_ref() else { return };
        let (pid, q) = (f.panel.clone(), f.q.clone());
        let (did, memo, _, _) = self.here();
        let mut mine = memo["quick"][did.as_str()].as_object().cloned().unwrap_or_default();
        if df::is_empty(&q) {
            mine.remove(&pid);
        } else {
            mine.insert(pid, q);
        }
        self.remember(slice::put(&memo, "quick", &did, Some(Value::Object(mine))), cx);
    }

    /// 値で絞る部品の答えを絞り込みへ（設備の部品は設備・列の部品はその列の条件を入れ替える）。
    fn df_apply(&mut self, eq: bool, cx: &mut Context<Self>) {
        let Some(f) = self.input.filter.as_mut() else { return };
        if eq {
            let Some(v) = &f.vf_eq else { return };
            f.q["equips"] = json!(v.result().picked.unwrap_or_default());
        } else {
            let Some(v) = &f.vf else { return };
            let key = if v.date { "date" } else { "" };
            let col = f.col.clone();
            let mut fs: Vec<Value> =
                f.q["filters"].as_array().cloned().unwrap_or_default().into_iter().filter(|x| x["column"] != col.as_str()).collect();
            fs.extend(vf::to_filters(&col, &v.result(), key));
            f.q["filters"] = Value::Array(fs);
        }
        self.df_emit(cx);
    }

    /// 打つ欄が変わった（値を検索・条件の値・期間の数）。
    pub(super) fn df_field(&mut self, k: Field, _window: &mut Window, cx: &mut Context<Self>) {
        let text = match k {
            Field::Search => self.fields.search.read(cx).value().to_string(),
            Field::Cv(i) => self.fields.cv[i].read(cx).value().to_string(),
            Field::Pn => self.fields.pn.read(cx).value().to_string(),
            _ => return,
        };
        if self.input.pop == Some(Kind::Vf) {
            let cond = if let Field::Cv(i) = k { Some(i) } else { None };
            return self.vfp_field(text, cond, cx);
        }
        let Some(f) = self.input.filter.as_mut() else { return };
        let eq = f.sec == "eq";
        match k {
            Field::Pn => {
                if !f.q["period"].is_object() || text.is_empty() {
                    return;
                }
                let mut pr = f.q["period"].clone();
                pr["n"] = json!(text);
                f.q["period"]["n"] = json!(df::period_n(&pr));
                self.df_emit(cx);
            }
            _ => {
                let v = if eq { f.vf_eq.as_mut() } else { f.vf.as_mut() };
                let Some(v) = v else { return };
                match k {
                    Field::Search => {
                        if v.search == text {
                            return;
                        }
                        v.set_search(&text);
                    }
                    Field::Cv(i) => match v.conds.get_mut(i) {
                        Some(c) if c.value != text => c.value = text,
                        _ => return,
                    },
                    _ => return,
                }
                self.df_apply(eq, cx);
            }
        }
        cx.notify();
    }

    /// 面の中で押した物。
    pub(super) fn df_act(&mut self, a: DfAct, window: &mut Window, cx: &mut Context<Self>) {
        if self.input.pop == Some(Kind::Vf) {
            return self.vfp_act(a, window, cx);
        }
        let p = self.df_panel();
        let Some(f) = self.input.filter.as_mut() else { return };
        match a {
            DfAct::Sec(k) => self.df_open_sec(&k, window, cx),
            DfAct::Close => self.close_pop(cx),
            DfAct::ToConds => return self.df_to_conds(cx),
            DfAct::Clear => {
                f.q = df::start(&Value::Null);
                f.col.clear();
                f.vf = None;
                f.vf_eq = None;
                let reopen = f.sec == "eq";
                if reopen {
                    f.sec.clear();
                }
                self.df_emit(cx);
                if reopen {
                    self.df_open_sec("eq", window, cx);
                }
                self.df_sync(window, cx);
            }
            DfAct::FCol(c) => self.df_pick_col(&c, window, cx),
            DfAct::FDel(c) => {
                let keep: Vec<Value> =
                    f.q["filters"].as_array().cloned().unwrap_or_default().into_iter().filter(|x| x["column"] != c.as_str()).collect();
                f.q["filters"] = Value::Array(keep);
                let again = f.col == c;
                if again {
                    self.df_pick_col(&c, window, cx);
                }
                self.df_emit(cx);
            }
            DfAct::Sel(name) => {
                f.sel = if f.sel.as_deref() == Some(name.as_str()) { None } else { Some(name) };
            }
            DfAct::Pick(name, v) => {
                f.sel = None;
                match name.as_str() {
                    "df-pkind" => {
                        if let Some(p) = &p {
                            let per = df::set_kind(f, p, &v);
                            f.q["period"] = per;
                        }
                        self.df_emit(cx);
                        self.df_sync(window, cx);
                    }
                    "df-pcol" => {
                        if f.q["period"].is_object() {
                            f.q["period"]["column"] = json!(v);
                        }
                        self.df_emit(cx);
                    }
                    "df-col" => self.df_pick_col(&v, window, cx),
                    op => {
                        let Some(i) = op.strip_prefix("vf-op=").and_then(|i| i.parse::<usize>().ok()) else { return };
                        let eq = f.sec == "eq";
                        if let Some(x) = if eq { f.vf_eq.as_mut() } else { f.vf.as_mut() } {
                            x.cond_op(i, &v);
                        }
                        self.df_sync(window, cx);
                        self.df_apply(eq, cx);
                    }
                }
            }
            DfAct::Vf(eq, a) => {
                let Some(x) = (if eq { f.vf_eq.as_mut() } else { f.vf.as_mut() }) else { return };
                // 開く・足すは描き直すだけ（今の画面は changed を呼ばない）
                let changed = !matches!(a, VfAct::CTog | VfAct::CAdd);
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
                if changed {
                    self.df_apply(eq, cx);
                }
            }
            // 浮かぶ面の下のボタン（パネルを絞る面には無い）
            DfAct::PopOk | DfAct::PopCancel | DfAct::PopClear => {}
        }
        cx.notify();
    }

    /// 「パネルの条件にする」: この PC の絞り込みを外し、同じ条件を組みに入れる（今の画面の onMove）。
    fn df_to_conds(&mut self, cx: &mut Context<Self>) {
        self.close_pop(cx);
        let Some(id) = self.input.filter.as_ref().map(|f| f.panel.clone()) else { return };
        let (did, memo, _, _) = self.here();
        let mut mine = memo["quick"][did.as_str()].as_object().cloned().unwrap_or_default();
        let Some(q) = mine.remove(&id) else { return };
        if let Some(e) = self.input.edit.as_mut() {
            e.alter(&id, |p| *p = slice::merge(p, &q));
        }
        self.remember(slice::put(&memo, "quick", &did, Some(Value::Object(mine))), cx);
        self.edit_after(Some("絞り込みをパネルの条件にしました（保存すると全員に効きます）"), cx);
    }

    /// パネルの絞り込みの札の ×（data-db-qdrop）。
    pub(super) fn qdrop(&mut self, panel: &str, key: &str, cx: &mut Context<Self>) {
        let (did, memo, _, _) = self.here();
        let q = df::drop(&memo["quick"][did.as_str()][panel], key);
        let mut mine = memo["quick"][did.as_str()].as_object().cloned().unwrap_or_default();
        if df::is_empty(&q) {
            mine.remove(panel);
        } else {
            mine.insert(panel.to_string(), q);
        }
        self.remember(slice::put(&memo, "quick", &did, Some(Value::Object(mine))), cx);
    }
}

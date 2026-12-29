//! パネルの右クリックから組みを変える所（今の画面の dashboard.js の panelMenu・gridMenu）: 題を変える・パネルをコピー・貼り付け・
//! 積み上げを一時的に合計・パネルのスライサーの選びと、「＋ 列の値で絞るパネルを足す…」。
//! 組みを変える項目は、見ているときに選んでも編集に入ってから行う（保存するまでは、この PC の画面だけ）。

use super::Dashboard;
use crate::api::api;
use crate::model::pop::Kind;
use crate::model::{compose, grid, spanel};
use crate::probe;
use gpui::{point, px, Bounds, Context, Window};
use serde_json::{json, Value};

type Cx<'a> = Context<'a, Dashboard>;

/// 写したパネル {panel, w, h, name} の覚えの名前（今の画面と同じ。ほかのダッシュボードにも貼り付けられる）
const CLIP: &str = "tpa.dash.clip.v1";
const TITLE_MAX: usize = 60;
/// 見出しの下の添え書きの 1 行ぶん
const SUB_H: f32 = 18.;

impl Dashboard {
    fn srcs(&self) -> Vec<Value> {
        self.input.sources.as_ref().and_then(|s| s["items"].as_array().cloned()).unwrap_or_default()
    }

    /// パネルの題（空なら、組みから付ける題）。
    pub(super) fn name_of(&self, p: &Value) -> String {
        match p["title"].as_str().unwrap_or("") {
            "" => compose::auto_title(p, &self.srcs()),
            t => t.to_string(),
        }
    }

    pub(super) fn panel_of(&self, id: &str) -> Option<Value> {
        self.panels().into_iter().find(|p| p["id"].as_str() == Some(id))
    }

    /// 右クリックした升（グリッドの外なら None）。
    pub(super) fn menu_cell(&self) -> Option<(i64, i64)> {
        let (x, y) = self.menu_x_y;
        self.grid.and_then(|g| grid::cell_at(&g.0, g.1, x, y)).map(|(c, r)| (c as i64, r as i64))
    }

    /// 積み上げ ⇄ 合計（この画面を開いている間だけ。保存しない）。
    pub(super) fn set_flat(&mut self, id: &str, on: bool, cx: &mut Cx) {
        if on {
            self.input.flat.insert(id.to_string());
        } else {
            self.input.flat.remove(id);
        }
        let done = if on {
            "積み上げを一時的に合計にしました（棒を押すと、合計の明細を開きます。保存はされません）"
        } else {
            "積み上げに戻しました"
        };
        self.say(done, cx);
        cx.notify();
    }

    /// 「題を変える…」: 右クリックした所の、見出しの下に、いまの題を全部選んだ欄を出す（そのまま打てば替わる）。
    pub(super) fn title_open(&mut self, id: &str, window: &mut Window, cx: &mut Cx) {
        let Some(p) = self.panel_of(id) else { return };
        let name = self.name_of(&p);
        let (x, y) = self.menu_x_y;
        self.input.title = id.to_string();
        // 面は見出しの下から（変えるパネルの題と添え書きを隠さない）
        let head = cx.try_global::<probe::Probes>().and_then(|p| p.0.get(probe::id("panel", Some(id)).as_ref()).copied());
        let y = head.map_or(px(y), |b| b.bottom() + px(SUB_H));
        self.pop_at = Some(Bounds { origin: point(px(x), y), size: Default::default() });
        self.input.pop = Some(Kind::Title);
        Self::set_field(&self.fields.title.clone(), &name, window, cx);
        self.fields.title.update(cx, |s, cx| {
            s.focus(window, cx);
            s.select_all(window, cx);
        });
        cx.notify();
    }

    /// 題を当てる（空なら、組みから自動で付ける）。
    pub(super) fn title_go(&mut self, cx: &mut Cx) {
        let t: String = self.fields.title.read(cx).value().trim().chars().take(TITLE_MAX).collect();
        let id = std::mem::take(&mut self.input.title);
        self.close_pop(cx);
        self.edit_on(cx);
        let Some(e) = self.input.edit.as_mut() else { return };
        e.alter(&id, |p| p["title"] = json!(t));
        self.edit_after(Some("題を変えました（保存するまでは、この PC の画面だけです）"), cx);
    }

    /// 写したパネル（無ければ Null）。
    pub(super) fn clip(&self) -> Value {
        let ui = self.input.ui_state.as_ref();
        ui.and_then(|u| u["keys"][CLIP].as_str()).and_then(|t| serde_json::from_str(t).ok()).unwrap_or(Value::Null)
    }

    /// パネルをコピー（この PC に覚える。置き場と id は写さない）。
    pub(super) fn copy_panel(&mut self, id: &str, cx: &mut Cx) {
        let Some(p) = self.panel_of(id) else { return };
        let name = self.name_of(&p);
        let mut rest = p.clone();
        if let Some(o) = rest.as_object_mut() {
            ["x", "y", "id"].iter().for_each(|k| drop(o.remove(*k)));
        }
        let v = json!({"panel": rest, "w": p["w"], "h": p["h"], "name": name});
        let ui = self.input.ui_state.get_or_insert_with(|| json!({"keys": {}, "rev": 0}));
        crate::memo::set(cx, ui, CLIP, &v);
        self.say(&format!("「{name}」をコピーしました（空いた所を右クリック →「貼り付け」）"), cx);
    }

    /// 写したパネルを置く（here は右クリックした升から）。
    pub(super) fn paste_panel(&mut self, here: bool, cx: &mut Cx) {
        let clip = self.clip();
        let at = self.menu_cell().filter(|_| here);
        self.edit_on(cx);
        let Some(e) = self.input.edit.as_mut() else { return };
        match e.paste(&clip, at) {
            Ok(id) => {
                let name = self.panel_of(&id).map(|p| self.name_of(&p)).unwrap_or_default();
                self.edit_after(Some(&format!("「{name}」を貼り付けました（元に戻す で戻せます）")), cx);
            }
            Err(m) => self.say(&m, cx),
        }
    }

    /// パネルのスライサーの値の札（None は選びを外す）: この PC の見え方として覚え、同じデータのほかのパネルを絞る。
    pub(super) fn slicer_press(&mut self, id: &str, v: Option<&str>, cx: &mut Cx) {
        let (did, memo, _, _) = self.here();
        self.remember(spanel::press(&memo, &did, id, v), cx);
        if v.is_none() {
            self.say("スライサーの選びを外しました", cx);
        }
    }

    /// 「＋ 列の値で絞るパネルを足す…」: 編集に入り、種類の少ない列を値の札にしたパネルを足して、組む所を開く。
    pub(super) fn add_slicer_panel(&mut self, cx: &mut Cx) {
        self.edit_on(cx);
        let src = spanel::first_source(&self.panels(), &self.srcs());
        let task = api(cx).send(cx, "POST", "/api/dashboard/fields", String::new(), json!({ "source": src }));
        cx.spawn(async move |this, cx| {
            let col = spanel::first_column(&task.await.unwrap_or(Value::Null));
            let _ = this.update(cx, |me, cx| {
                let Some(e) = me.input.edit.as_mut() else { return };
                match e.add_slicer(&src, &col) {
                    Ok(id) => {
                        me.de_open(&id, true, cx);
                        me.say(&spanel::added(&col), cx);
                    }
                    Err(m) => me.say(&m, cx),
                }
            });
        })
        .detach();
    }
}

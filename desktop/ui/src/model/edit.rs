//! ダッシュボードの編集（今の画面の dashboard.js の S.edit の部分）の状態と決まり: 置き場の計算（fits・freeSpot・occupancy）・元に戻す
//! （history 30 まで）・足す・写す・消す（2 回押し）・並べ方（画面 1 枚の型・縦に並べる型）・段の数・見出しで動かす／四隅で大きさ（TPA.grid.sized）。
//!
//! 画面（view::dash）は、ここで決めた組み（layout）を見せる値と問い合わせに使い、押した時はここの関数を呼ぶだけ。
//! 言葉（知らせ）も今の画面と同じ字をここで返す。

use serde::Serialize;
use serde_json::{json, Value};

/// 列の数・元に戻す数・縦に並べる型の 1 画面の段の数（dashboard.js の COLS・HISTORY・SCREEN_ROWS）。
pub const COLS: i64 = 12;
pub const HISTORY: usize = 30;
pub const SCREEN_ROWS: i64 = 8;

/// 升の置き場（x・y・w・h）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct R {
    pub x: i64,
    pub y: i64,
    pub w: i64,
    pub h: i64,
}

impl R {
    pub fn of(p: &Value) -> Self {
        let n = |k: &str, d: i64| p[k].as_i64().unwrap_or(d);
        R { x: n("x", 0), y: n("y", 0), w: n("w", 1).max(1), h: n("h", 1).max(1) }
    }
    pub fn overlaps(&self, o: &R) -> bool {
        self.x < o.x + o.w && o.x < self.x + self.w && self.y < o.y + o.h && o.y < self.y + self.h
    }
    pub fn put(&self, p: &mut Value) {
        p["x"] = json!(self.x);
        p["y"] = json!(self.y);
        p["w"] = json!(self.w);
        p["h"] = json!(self.h);
    }
}

/// 一覧の決まり（/api/dashboards の rowsRange・scrollRows・maxPanels。無ければ今の画面の既定）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    pub rows_min: i64,
    pub rows_max: i64,
    pub scroll_rows: i64,
    pub max_fit: i64,
    pub max_scroll: i64,
}

impl Default for Limits {
    fn default() -> Self {
        Limits { rows_min: 4, rows_max: 16, scroll_rows: 1200, max_fit: 24, max_scroll: 300 }
    }
}

impl Limits {
    pub fn of(list: &Value) -> Self {
        let d = Limits::default();
        let at = |k: &str, i: usize, def: i64| list[k][i].as_i64().unwrap_or(def);
        Limits {
            rows_min: at("rowsRange", 0, d.rows_min),
            rows_max: at("rowsRange", 1, d.rows_max),
            scroll_rows: list["scrollRows"].as_i64().unwrap_or(d.scroll_rows),
            max_fit: at("maxPanels", 0, d.max_fit),
            max_scroll: at("maxPanels", 1, d.max_scroll),
        }
    }
}

/// 引いている所（見出しで動かす・角で大きさ）。dir は角（nw・ne・sw・se）。r は今の置き場の案、ok は置けるか。
#[derive(Clone, Debug, PartialEq)]
pub struct Drag {
    pub id: String,
    pub size: bool,
    pub dir: String,
    pub r0: R,
    pub r: Option<R>,
    pub ok: bool,
}

/// 足す所（dashboard.js の addPanel の at）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Add {
    /// 道具の段の「＋ パネル」（空いた所。縦に並べる型は最後のパネルの右か下）
    Free,
    /// 空いたマスを押した（そこから右下へ空いている分だけ広げる）
    At(i64, i64),
    /// 縦に並べる型の下の帯（最後のパネルの右か下へ w×h）
    Tail(i64, i64),
}

/// 編集の状態（S.layout・S.saved・S.history・S.sel・S.confirm と、引いている所）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Edit {
    pub layout: Value,
    /// 保存した形（変えたかの比べ）。空から作った物は Null（いつも変えた形）
    pub saved: Value,
    pub history: Vec<Value>,
    pub sel: String,
    /// "leave"（やめる・捨てるかの確かめ）・"del:<パネル>"（もう一度押すと消える）
    pub confirm: String,
    pub drag: Option<Drag>,
    pub lim: Limits,
    /// 空から作った（開いている物が無い。保存は「名前を付けて保存」だけ）
    pub blank: bool,
    /// 組んでいるパネルの組む所（S.editing。段 G2c-2）
    pub compose: Option<super::compose::Compose>,
}

/// 組みのパネルを入れ替える（置き場 x・y・w・h は今のパネルのまま）。
fn put_panel(l: &mut Value, id: &str, mut np: Value) {
    let Some(cur) = l["panels"].as_array_mut().and_then(|a| a.iter_mut().find(|p| p["id"].as_str() == Some(id))) else { return };
    for k in ["x", "y", "w", "h"] {
        np[k] = cur[k].clone();
    }
    *cur = np;
}

fn panels(l: &Value) -> &[Value] {
    l["panels"].as_array().map(Vec::as_slice).unwrap_or(&[])
}

impl Edit {
    /// 開いている物の組みで編集に入る（今の画面の S.edit = true。組みは今の物のまま）。
    pub fn begin(layout: &Value, lim: Limits) -> Self {
        let mut layout = layout.clone();
        if !layout["panels"].is_array() {
            layout["panels"] = json!([]);
        }
        Edit { saved: layout.clone(), layout, lim, ..Default::default() }
    }

    /// 空から作る（startBlank: 8 段・パネル 0 枚。保存した形は無い）。
    pub fn blank(lim: Limits) -> Self {
        Edit { layout: json!({"rows": 8, "panels": []}), saved: Value::Null, lim, blank: true, ..Default::default() }
    }

    /// 保存していない変更があるか。組んでいる間の直し（当てる前）は数えない（今の画面は組む所の直しを当てるまで commit しない）。
    pub fn dirty(&self) -> bool {
        match &self.compose {
            Some(c) => {
                let mut l = self.layout.clone();
                put_panel(&mut l, &c.id, c.base.clone());
                l != self.saved
            }
            None => self.layout != self.saved,
        }
    }

    pub fn is_scroll(&self) -> bool {
        self.layout["flow"].as_str() == Some("scroll")
    }

    pub fn rows(&self) -> i64 {
        self.layout["rows"].as_i64().unwrap_or(8)
    }

    pub fn panels(&self) -> &[Value] {
        panels(&self.layout)
    }

    pub fn panel(&self, id: &str) -> Option<&Value> {
        self.panels().iter().find(|p| p["id"].as_str() == Some(id))
    }

    /// 下の端（いちばん下のパネルの下）。
    pub fn bottom(&self) -> i64 {
        self.panels().iter().map(|p| R::of(p).y + R::of(p).h).max().unwrap_or(0).max(0)
    }

    /// 描く段の数（縦に並べる型: 1 画面より短ければ 1 画面。編集の間は下に足す帯の 1 段も）。
    pub fn grid_rows(&self) -> i64 {
        if self.is_scroll() {
            SCREEN_ROWS.max(self.bottom() + 1)
        } else {
            self.rows()
        }
    }

    /// 置ける段の上限（縦に並べる型は下へいくらでも〈サーバーの上限まで〉）。
    pub fn room_rows(&self) -> i64 {
        if self.is_scroll() {
            self.lim.scroll_rows
        } else {
            self.rows()
        }
    }

    pub fn max_panels(&self) -> i64 {
        if self.is_scroll() {
            self.lim.max_scroll
        } else {
            self.lim.max_fit
        }
    }

    /// 選べる段の数の下の端（パネルのいちばん下の段より少なくはできない）。
    pub fn min_rows(&self) -> i64 {
        self.lim.rows_min.max(self.bottom())
    }

    /// r が置けるか（グリッドの中・1 枚の高さの上限・ほかのパネル〈skip 以外〉と重ならない）。
    pub fn fits(&self, r: &R, skip: &str) -> bool {
        if r.x < 0 || r.y < 0 || r.w < 1 || r.h < 1 || r.x + r.w > COLS || r.y + r.h > self.room_rows() || r.h > self.lim.rows_max {
            return false;
        }
        !self.panels().iter().any(|p| p["id"].as_str() != Some(skip) && R::of(p).overlaps(r))
    }

    /// 空いた所（大きい方から: w×h → 小さくしていく）。無ければ None。
    pub fn free_spot(&self, w: i64, h: i64) -> Option<R> {
        for (ww, hh) in [(w, h), (3, 2), (2, 2), (3, 1), (2, 1), (1, 1)] {
            // 縦に並べる型は下の端のすぐ下まで探す（必ず見つかる）
            let last = if self.is_scroll() { self.bottom() } else { self.room_rows() - hh };
            for y in 0..=last {
                for x in 0..=(COLS - ww) {
                    let r = R { x, y, w: ww, h: hh };
                    if self.fits(&r, "") {
                        return Some(r);
                    }
                }
            }
        }
        None
    }

    /// 編集のときの空いたマス（押すとそこに足す）。縦に並べる型は、下に足す帯の段にはマスを出さない。
    pub fn cells(&self) -> Vec<(i64, i64)> {
        let mut out = Vec::new();
        for y in 0..self.grid_rows() {
            if self.is_scroll() && y >= self.bottom() {
                continue;
            }
            for x in 0..COLS {
                let one = R { x, y, w: 1, h: 1 };
                if !self.panels().iter().any(|p| R::of(p).overlaps(&one)) {
                    out.push((x, y));
                }
            }
        }
        out
    }

    /// 縦に並べる型では、保存する段の数＝下の端（画面 1 枚の型へ戻すときの段の数にもなる）。
    fn settle_rows(&mut self) {
        if self.is_scroll() {
            let b = self.bottom();
            self.layout["rows"] = json!(self.lim.rows_min.max(self.lim.scroll_rows.min(b)));
        }
    }

    /// 変える（元に戻すの控えを積んでから。確かめの段は消す）。
    pub fn commit(&mut self, f: impl FnOnce(&mut Value)) {
        self.history.push(self.layout.clone());
        if self.history.len() > HISTORY {
            self.history.remove(0);
        }
        f(&mut self.layout);
        self.settle_rows();
        self.confirm.clear();
    }

    /// 元に戻す。戻せたら true。
    pub fn undo(&mut self) -> bool {
        match self.history.pop() {
            Some(l) => {
                self.layout = l;
                true
            }
            None => false,
        }
    }

    /// 組んでいる形をグリッドのパネルに入れ替える（replacePanel: 置き場は今のパネルのまま。元に戻すの控えは積まない）。
    pub fn compose_put(&mut self) {
        // 値が使う作った基準の数を、パネルに写す（今の画面の changed の syncBases）
        let own = super::compose::own_list(&self.layout);
        let Some(c) = self.compose.as_mut() else { return };
        c.push_side();
        super::compose::sync_bases(&mut c.p, &own);
        let np = c.p.clone();
        put_panel(&mut self.layout, &c.id, np);
    }

    /// 作った基準の数を置く・直す（今の画面の host.setBases: ダッシュボードで共通。名前を変えたら、ほかのパネルの値も付いていく）。
    /// 組んでいるパネル以外のパネルの写し（body.bases）も、新しい並びにそろえる。→ 知らせ。
    pub fn set_bases(&mut self, list: Value, ren: Option<(String, String)>) -> String {
        let before = super::compose::own_list(&self.layout).as_array().map_or(0, Vec::len);
        let added = list.as_array().map_or(0, Vec::len) > before;
        self.layout["bases"] = list.clone();
        let me = self.compose.as_ref().map(|c| c.id.clone()).unwrap_or_default();
        for q in self.layout["panels"].as_array_mut().into_iter().flatten() {
            if q["id"].as_str() == Some(me.as_str()) {
                continue;
            }
            if let Some((a, b)) = &ren {
                super::pcalc::rename_base(q, a, b);
            }
            super::compose::sync_bases(q, &list);
        }
        format!(
            "作った数を{}（このダッシュボードで共通。保存するまでは、この PC の画面だけです）",
            if added { "置きました" } else { "直しました" }
        )
    }

    /// 組む所を開く（openEditor。もう同じパネルを組んでいれば開き直さない）。→ 開いたか。
    /// 組む所を開く。color ＝ この PC の色分け（覚えの lcolor の項。図と同じ色を組む所にも出し、当てると組みに残る）
    pub fn compose_open(&mut self, id: &str, fresh: bool, sources: &[Value], color: &Value) -> bool {
        if self.compose.as_ref().is_some_and(|c| c.id == id) {
            return false;
        }
        let Some(p) = self.panel(id).cloned() else { return false };
        let mut c = super::compose::Compose::open(&p, sources, fresh);
        if let Some((to, base)) = super::lotflow::face::chosen(&p, color) {
            c.p["ops"]["color"] = to.into();
            c.color_from = Some(base.into());
        }
        self.compose = Some(c);
        self.sel = id.to_string();
        true
    }

    /// 当てる（onApply: 組む前の形を元に戻すの控えに残してから当てる）。→ 知らせ。
    pub fn compose_apply(&mut self) -> Option<String> {
        let mut c = self.compose.take()?;
        c.push_side();
        self.panel(&c.id)?;
        put_panel(&mut self.layout, &c.id, c.base.clone());
        let np = c.p.clone();
        self.commit(|l| put_panel(l, &c.id, np));
        // 書きかけの計算を残していれば、そのことを知らせる（黙って前の式や計算の無い形で当てない）
        Some(c.bad_note().unwrap_or_else(|| "当てました（保存するまでは、この PC の画面だけです）".into()))
    }

    /// やめる（onCancel: 組む前に戻す。足したばかりのパネルは足したのも取り消す）。→ 知らせ。
    pub fn compose_cancel(&mut self) -> Option<String> {
        let c = self.compose.take()?;
        if c.fresh {
            self.undo();
            // 取り消したパネルは選ばない（今の画面の S.sel も消えたパネルを指さない）
            if self.panel(&self.sel).is_none() {
                self.sel.clear();
            }
            return Some("足したパネルを取り消しました".into());
        }
        put_panel(&mut self.layout, &c.id, c.base);
        None
    }

    fn new_id(&self) -> String {
        let mut i = self.panels().len() + 1;
        while self.panel(&format!("p{i}")).is_some() {
            i += 1;
        }
        format!("p{i}")
    }

    /// パネルの数の上限に達していれば、その知らせ。
    fn full(&self) -> Option<String> {
        (self.panels().len() as i64 >= self.max_panels()).then(|| {
            let tail = if self.is_scroll() { "" } else { "。もっと並べるときは「縦に並べる」にしてください" };
            format!("パネルは {} 枚までです{tail}", self.max_panels())
        })
    }

    /// 下に足す所（縦に並べる型）: 最後のパネルの段の右 → その下。上の途中の空きには入れない。
    fn tail_spot(&self, w: i64, h: i64) -> R {
        let b = self.bottom();
        let last_top = self.panels().iter().filter(|p| R::of(p).y + R::of(p).h == b).map(|p| R::of(p).y).max().unwrap_or(0).max(0);
        let from = if self.panels().is_empty() { 0 } else { last_top };
        for y in from..=b {
            for x in 0..=(COLS - w) {
                let r = R { x, y, w, h };
                if self.fits(&r, "") {
                    return r;
                }
            }
        }
        R { x: 0, y: b, w, h }
    }

    /// パネルを足す（addPanel）。src は足すパネルのデータ（置き場のあるデータの初め・無ければ work）。→ 足したパネルの id か、知らせ。
    pub fn add(&mut self, at: Add, src: &str) -> Result<String, String> {
        if let Some(m) = self.full() {
            return Err(m);
        }
        let spot = match at {
            Add::Tail(w, h) => Some(self.tail_spot(w, h)),
            Add::At(x, y) => {
                let mut r = R { x, y, w: 1, h: 1 };
                // 押したマスから、右下へ空いている分だけ広げる（4×2 まで）
                for (w, h) in [(4, 2), (3, 2), (2, 2), (4, 1), (3, 1), (2, 1)] {
                    let c = R { x, y, w, h };
                    if self.fits(&c, "") {
                        r = c;
                        break;
                    }
                }
                Some(r)
            }
            Add::Free if self.is_scroll() => Some(self.tail_spot(4, 2)),
            Add::Free => self.free_spot(4, 2),
        };
        let Some(spot) = spot else {
            return Err("空きがありません。パネルを小さくするか、段を増やしてください".into());
        };
        let id = self.new_id();
        let mut p = json!({"id": id, "title": "", "visual": "kpi", "source": src, "equip": "",
            "body": {"rows": [], "cols": [], "measures": [{"agg": "lots"}], "grand": true, "labels": true},
            "filters": [], "search": "", "period": null, "sort": "", "top": 0, "basis": "work"});
        spot.put(&mut p);
        self.commit(|l| l["panels"].as_array_mut().expect("panels").push(p));
        self.sel = id.clone();
        Ok(id)
    }

    /// 写しの置き場（縦に並べる型）: 元の右 → 元の高さずつ下の段の左から。画面 1 枚の型は None（free_spot に任せる）。
    fn next_to(&self, r: &R) -> Option<R> {
        if !self.is_scroll() {
            return None;
        }
        let mut y = r.y;
        while y + r.h <= self.lim.scroll_rows && y <= self.bottom() {
            let x0 = if y == r.y { r.x + r.w } else { 0 };
            for x in x0..=(COLS - r.w) {
                let c = R { x, y, w: r.w, h: r.h };
                if self.fits(&c, "") {
                    return Some(c);
                }
            }
            y += r.h;
        }
        None
    }

    /// 同じパネルを空いた所に足す（duplicate）。→ 写しの id か、知らせ。
    pub fn duplicate(&mut self, id: &str) -> Result<String, String> {
        let Some(p) = self.panel(id).cloned() else { return Err(String::new()) };
        if let Some(m) = self.full() {
            return Err(m);
        }
        let r = R::of(&p);
        let Some(spot) = self.next_to(&r).or_else(|| self.free_spot(r.w, r.h)) else {
            return Err("空きがありません。パネルを小さくするか、段を増やしてください".into());
        };
        let nid = self.new_id();
        let mut q = p;
        q["id"] = json!(nid);
        spot.put(&mut q);
        self.commit(|l| l["panels"].as_array_mut().expect("panels").push(q));
        self.sel = nid.clone();
        Ok(nid)
    }

    /// 写したパネルを置く（at の升から・無ければ空いた所。大きさは写した時のまま、入らなければ小さく。今の画面の paste）。→ 置いたパネルの id か、知らせ。
    pub fn paste(&mut self, clip: &Value, at: Option<(i64, i64)>) -> Result<String, String> {
        if let Some(m) = self.full() {
            return Err(m);
        }
        let n = |k: &str, d: i64| clip[k].as_i64().filter(|v| *v > 0).unwrap_or(d);
        let (w, h) = (n("w", 4), n("h", 2));
        let here = at.and_then(|(x, y)| {
            [(w, h), (w.min(4), h.min(2)), (2, 2), (2, 1), (1, 1)].map(|(w, h)| R { x, y, w, h }).into_iter().find(|r| self.fits(r, ""))
        });
        let Some(spot) = here.or_else(|| self.free_spot(w, h)) else {
            return Err("空きがありません。パネルを小さくするか、段を増やしてください".into());
        };
        let mut p = clip["panel"].clone();
        if !p.is_object() {
            return Err(String::new());
        }
        let id = self.new_id();
        p["id"] = json!(id);
        spot.put(&mut p);
        self.commit(|l| l["panels"].as_array_mut().expect("panels").push(p));
        self.sel = id.clone();
        Ok(id)
    }

    /// 列の値で絞るパネルの置き場（今の画面の addSlicerPanel の前半）。空きが無ければ、下に段を 3 つ足す。→ 置き場か、知らせ。
    fn slicer_spot(&mut self) -> Result<R, String> {
        if let Some(m) = self.full() {
            return Err(m);
        }
        if let Some(r) = self.free_spot(3, 3) {
            return Ok(r);
        }
        let y = self.rows();
        if self.is_scroll() || y + 3 > self.lim.rows_max {
            return Err("空きがありません。パネルを小さくするか、段を減らしたパネルを消してください".into());
        }
        self.commit(|l| l["rows"] = json!(y + 3));
        Ok(R { x: 0, y, w: 3, h: 3 })
    }

    /// 列の値で絞るパネルを足す（col が空なら、列は組む所で選ぶ）。→ 足したパネルの id か、知らせ。
    pub fn add_slicer(&mut self, src: &str, col: &str) -> Result<String, String> {
        let spot = self.slicer_spot()?;
        let id = self.new_id();
        let rows = if col.is_empty() { json!([]) } else { json!([{ "column": col }]) };
        let mut p = json!({"id": id, "title": "", "visual": "slicer", "source": src, "equip": "",
            "body": {"rows": rows, "cols": [], "measures": [{"agg": "lots"}], "grand": false, "labels": true},
            "filters": [], "search": "", "period": null, "sort": "", "top": 0, "basis": "work"});
        spot.put(&mut p);
        self.commit(|l| l["panels"].as_array_mut().expect("panels").push(p));
        self.sel = id.clone();
        Ok(id)
    }

    /// パネル 1 枚を直す（元に戻すで戻せる）。
    pub fn alter(&mut self, id: &str, f: impl FnOnce(&mut Value)) {
        let id = id.to_string();
        self.commit(|l| {
            if let Some(p) = l["panels"].as_array_mut().into_iter().flatten().find(|p| p["id"].as_str() == Some(id.as_str())) {
                f(p);
            }
        });
    }

    /// 消す（1 回目はもう一度押すと消える印・2 回目で消す）。消したら true。
    pub fn remove(&mut self, id: &str) -> bool {
        let key = format!("del:{id}");
        if self.confirm != key {
            self.confirm = key;
            return false;
        }
        let id = id.to_string();
        self.commit(|l| {
            if let Some(a) = l["panels"].as_array_mut() {
                a.retain(|p| p["id"].as_str() != Some(id.as_str()));
            }
        });
        if self.sel == id {
            self.sel.clear();
        }
        true
    }

    /// 並べ方を替える（setFlow）。→ 知らせ（替えられないときも、何を直せばよいか）。替わらない（同じ型）なら None。
    pub fn set_flow(&mut self, scroll: bool) -> Option<String> {
        if scroll == self.is_scroll() {
            return None;
        }
        if scroll {
            self.commit(|l| l["flow"] = json!("scroll"));
            return Some("縦に並べる型にしました。下の「＋」でパネルをいくつでも足せます".into());
        }
        let (b, n, lim) = (self.bottom(), self.panels().len() as i64, self.lim);
        if b > lim.rows_max || n > lim.max_fit {
            let mut why = String::new();
            if b > lim.rows_max {
                why += &format!("パネルが {b} 段目まであります。{} 段までに", lim.rows_max);
            }
            if n > lim.max_fit {
                why += &format!("{}{n} 枚あります。{} 枚までに", if b > lim.rows_max { "・" } else { "" }, lim.max_fit);
            }
            return Some(format!("1 画面に収まりません（{why}してから戻してください）"));
        }
        self.commit(|l| {
            if let Some(o) = l.as_object_mut() {
                o.remove("flow");
            }
            l["rows"] = json!(SCREEN_ROWS.max(b).max(lim.rows_min));
        });
        Some("1 画面に収める型にしました（スクロールしません）".into())
    }

    /// 段の数を替える（縦に並べる型からは、まず 1 画面に戻す）。→ 知らせ（戻せないとき）。
    pub fn set_rows(&mut self, n: i64) -> Option<String> {
        if self.is_scroll() {
            let m = self.set_flow(false);
            if self.is_scroll() {
                return m;
            }
        }
        if n >= self.min_rows() && n != self.rows() {
            self.commit(|l| l["rows"] = json!(n));
        }
        None
    }

    /// 引き始める（見出し: 動かす・角: 大きさ）。
    pub fn drag_start(&mut self, id: &str, dir: Option<&str>) {
        let Some(p) = self.panel(id) else { return };
        let r0 = R::of(p);
        self.sel = id.to_string();
        self.drag = Some(Drag { id: id.into(), size: dir.is_some(), dir: dir.unwrap_or("").into(), r0, r: None, ok: false });
    }

    /// 引いた量（升）での置き場の案（今の画面の onMove）。
    pub fn drag_to(&mut self, dx: i64, dy: i64) {
        let room = self.room_rows();
        let Some(d) = self.drag.as_ref() else { return };
        let r0 = d.r0;
        let r = if d.size {
            sized(&r0, &d.dir, dx, dy, COLS, room)
        } else {
            R { x: (r0.x + dx).clamp(0, (COLS - r0.w).max(0)), y: (r0.y + dy).clamp(0, (room - r0.h).max(0)), ..r0 }
        };
        let ok = self.fits(&r, &d.id.clone());
        if let Some(d) = self.drag.as_mut() {
            d.r = Some(r);
            d.ok = ok;
        }
    }

    /// 放す（今の画面の onUp）。→ 動かした（組みが替わった）か、知らせ。
    pub fn drag_end(&mut self) -> (bool, Option<String>) {
        let Some(d) = self.drag.take() else { return (false, None) };
        match d.r {
            Some(r) if d.ok && r != d.r0 => {
                self.commit(|l| {
                    if let Some(p) = l["panels"].as_array_mut().and_then(|a| a.iter_mut().find(|p| p["id"].as_str() == Some(d.id.as_str())))
                    {
                        r.put(p);
                    }
                });
                (true, None)
            }
            Some(_) if !d.ok => (false, Some("ほかのパネルと重なるので置けません".into())),
            _ => (false, None),
        }
    }
}

/// 角（nw・ne・sw・se）を dx・dy 升引いた大きさ（shared.js の TPA.grid.sized: 向かいの角は動かない。1 升より小さく・グリッドの外へはしない）。
pub fn sized(r0: &R, dir: &str, dx: i64, dy: i64, cols: i64, rows: i64) -> R {
    let mut r = *r0;
    if dir.contains('e') {
        r.w = 1.max((cols - r0.x).min(r0.w + dx));
    }
    if dir.contains('w') {
        let x = 0.max((r0.x + r0.w - 1).min(r0.x + dx));
        r.w = r0.x + r0.w - x;
        r.x = x;
    }
    if dir.contains('s') {
        r.h = 1.max((rows - r0.y).min(r0.h + dy));
    }
    if dir.contains('n') {
        let y = 0.max((r0.y + r0.h - 1).min(r0.y + dy));
        r.h = r0.y + r0.h - y;
        r.y = y;
    }
    r
}

/// 編集の道具の段（2 段目。dashboard.js の paintBar の編集の枝）の見せる値。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Bar {
    /// 1 段目の右: 確かめの段（変えた所を捨てますか［戻る］［捨てる］）か、「やめる」（変えた）／「編集を終える」
    pub armed: bool,
    pub leave: String,
    /// 並べ方（縦に並べる型か）と、画面 1 枚の型の段の数の選び（数・選べないか）／縦に並べる型の枚数の字
    pub scroll: bool,
    pub rows: Vec<(i64, bool)>,
    pub rows_now: i64,
    pub count: String,
    /// スライサーが OFF（「スライサー OFF ▾」）・効いているスライサーの字（「スライサー 前日・CR ライン ×」。無ければ空）
    pub slicer_off: bool,
    pub slice_word: String,
    pub undo: bool,
    pub dirty: bool,
    /// 「保存」を出すか（書けない物は「名前を付けて保存…」が主のボタン）
    pub can_save: bool,
    /// 保存の説明（組み込みは入れ替えの言葉）
    pub save_tip: String,
}

/// 編集の道具の段の見せる値。it は開いている物（無ければ空から作った物）、list は /api/dashboards の答え。
pub fn bar(e: &Edit, it: Option<&Value>, list: &Value, slicer_off: bool, slice_word: String) -> Bar {
    let can_save = can_save(it, list);
    let builtin = it.is_some_and(|x| x["builtin"].as_bool() == Some(true));
    let lim = e.lim;
    Bar {
        armed: e.confirm == "leave",
        // 組む所が開いている間は、組む所の「やめる」（組むのをやめる）と見分けるため「編集をやめる」と言う（今の画面は同じ「やめる」が縦に並ぶ）
        leave: match (e.dirty(), e.compose.is_some()) {
            (false, _) => "編集を終える",
            (true, false) => "やめる",
            (true, true) => "編集をやめる",
        }
        .into(),
        scroll: e.is_scroll(),
        rows: (lim.rows_min..=lim.rows_max).map(|n| (n, n < e.min_rows())).collect(),
        rows_now: if e.is_scroll() { 0 } else { e.rows() },
        count: if e.is_scroll() { format!("{} 枚", e.panels().len()) } else { String::new() },
        slicer_off,
        slice_word,
        undo: !e.history.is_empty(),
        dirty: e.dirty(),
        can_save,
        save_tip: if builtin { swap_word(it.unwrap_or(&Value::Null), list) } else { String::new() },
    }
}

/// 書けるか（canSaveIt: 組み込みは開発者かログインした人・ほかは canEdit）。
pub fn can_save(it: Option<&Value>, list: &Value) -> bool {
    let Some(it) = it else { return false };
    if it["builtin"].as_bool() == Some(true) {
        list["canEditDefault"].as_bool() == Some(true) || list["login"].as_str().is_some_and(|l| !l.is_empty())
    } else {
        it["canEdit"].as_bool() == Some(true)
    }
}

/// 組み込みを直した物と入れ替える言葉（swapWord）。
pub fn swap_word(it: &Value, list: &Value) -> String {
    let all = list["canEditDefault"].as_bool() == Some(true);
    format!(
        "組み込みの「{}」を、直した物と入れ替えます（{}）",
        it["name"].as_str().unwrap_or(""),
        if all { "全員の一覧で。全員の既定" } else { "自分の一覧だけ" }
    )
}

/// 入れ替えの置き場（swapScope: 開発者は全員の既定・ほかは自分）。
pub fn swap_scope(list: &Value) -> &'static str {
    if list["canEditDefault"].as_bool() == Some(true) {
        "default"
    } else {
        "me"
    }
}

/// 編集に入ったときの知らせ（editHint）。
pub fn hint(e: &Edit) -> String {
    format!("見出しで動かす・四隅で大きさ・{}", if e.is_scroll() { "下の「＋ パネル」で足す" } else { "空いたマスで足す" })
}

/// パネルの見出しの道具（編集のとき。headHtml の編集の枝）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum Tools {
    /// 見ているとき（「絞る」の字と、静かな「組む」）
    View,
    /// 編集: 絞る（効いている数）・組む・複製・消す（もう一度押すと消える）
    Edit { armed: bool },
    /// 編集で狭いパネル（360px 未満）: 「⋯」1 つに畳む（絞るも出さない）
    More,
    /// 組む所で組んでいるパネル（「組んでいます」の押せない札。filt: 狭くなければ絞るも出す）
    Composing { filt: bool },
}

/// これより狭いパネルの見出しは、操作を「⋯」1 つに畳む（dashboard.js の NARROW）。
pub const NARROW: f32 = 360.;

pub fn tools(e: Option<&Edit>, id: &str, width: f32) -> Tools {
    match e {
        None => Tools::View,
        Some(e) if e.compose.as_ref().is_some_and(|c| c.id == id) => Tools::Composing { filt: width >= NARROW },
        Some(_) if width < NARROW => Tools::More,
        Some(e) => Tools::Edit { armed: e.confirm == format!("del:{id}") },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lay(ps: &[(&str, i64, i64, i64, i64)], rows: i64) -> Value {
        json!({"rows": rows, "panels": ps.iter().map(|(id, x, y, w, h)| json!({"id": id, "x": x, "y": y, "w": w, "h": h})).collect::<Vec<_>>()})
    }

    #[test]
    fn places_moves_and_undoes_like_the_web() {
        let mut e = Edit::begin(&lay(&[("a", 0, 0, 4, 2), ("b", 4, 0, 8, 4)], 8), Limits::default());
        assert!(!e.dirty());
        assert_eq!(e.free_spot(4, 2), Some(R { x: 0, y: 2, w: 4, h: 2 }));
        // 空いたマス: 1 段目は a と b で埋まる。2 段目の左 4 つは空き
        assert!(!e.cells().contains(&(0, 0)) && e.cells().contains(&(0, 2)));
        // 見出しで右へ 2 升は b と重なる・下へ 4 升は置ける
        e.drag_start("a", None);
        e.drag_to(2, 0);
        assert!(!e.drag.as_ref().unwrap().ok);
        assert_eq!(e.drag_end(), (false, Some("ほかのパネルと重なるので置けません".into())));
        e.drag_start("a", None);
        e.drag_to(0, 4);
        assert_eq!(e.drag_end(), (true, None));
        assert_eq!(R::of(e.panel("a").unwrap()), R { x: 0, y: 4, w: 4, h: 2 });
        assert!(e.dirty() && e.sel == "a");
        // 右下の角で 1 升広げる → 戻す
        e.drag_start("a", Some("se"));
        e.drag_to(1, 1);
        e.drag_end();
        assert_eq!(R::of(e.panel("a").unwrap()), R { x: 0, y: 4, w: 5, h: 3 });
        assert!(e.undo() && e.undo());
        assert!(!e.dirty() && !e.undo());
    }

    #[test]
    fn corner_sizes_keep_the_opposite_corner() {
        let r0 = R { x: 2, y: 2, w: 3, h: 3 };
        assert_eq!(sized(&r0, "nw", -1, -1, 12, 8), R { x: 1, y: 1, w: 4, h: 4 });
        assert_eq!(sized(&r0, "nw", 5, 5, 12, 8), R { x: 4, y: 4, w: 1, h: 1 });
        assert_eq!(sized(&r0, "se", 20, 20, 12, 8), R { x: 2, y: 2, w: 10, h: 6 });
        assert_eq!(sized(&r0, "ne", -9, 0, 12, 8), R { x: 2, y: 2, w: 1, h: 3 });
    }

    #[test]
    fn adds_duplicates_and_removes_with_two_presses() {
        let mut e = Edit::begin(&lay(&[("p1", 0, 0, 4, 2)], 4), Limits::default());
        assert_eq!(e.add(Add::At(4, 0), "wip"), Ok("p2".into()));
        assert_eq!(R::of(e.panel("p2").unwrap()), R { x: 4, y: 0, w: 4, h: 2 });
        assert_eq!(e.panel("p2").unwrap()["source"], "wip");
        assert_eq!(e.duplicate("p1"), Ok("p3".into()));
        assert_eq!(R::of(e.panel("p3").unwrap()), R { x: 8, y: 0, w: 4, h: 2 });
        assert!(!e.remove("p3") && e.confirm == "del:p3");
        assert!(e.remove("p3") && e.panel("p3").is_none() && e.confirm.is_empty());
        // 段 4・パネルで埋めると空きが無い
        let mut f = Edit::begin(&lay(&[("x", 0, 0, 12, 4)], 4), Limits::default());
        assert_eq!(f.add(Add::Free, "work"), Err("空きがありません。パネルを小さくするか、段を増やしてください".into()));
        let lim = Limits { max_fit: 1, ..Limits::default() };
        let mut g = Edit::begin(&lay(&[("x", 0, 0, 1, 1)], 4), lim);
        assert_eq!(g.add(Add::Free, "work"), Err("パネルは 1 枚までです。もっと並べるときは「縦に並べる」にしてください".into()));
    }

    /// 写したパネルは押した升から（入らなければ小さく）・無ければ空いた所へ。元のパネルの id は使わない
    #[test]
    fn pastes_where_pressed_or_free() {
        let mut e = Edit::begin(&lay(&[("p1", 0, 0, 6, 2)], 4), Limits::default());
        let clip = json!({"panel": {"title": "写し", "visual": "kpi"}, "w": 6, "h": 2, "name": "写し"});
        let id = e.paste(&clip, Some((10, 0))).unwrap();
        let p = e.panel(&id).unwrap().clone();
        assert_eq!((R::of(&p), p["title"].as_str()), (R { x: 10, y: 0, w: 2, h: 2 }, Some("写し")));
        let id = e.paste(&clip, None).unwrap();
        assert_eq!(R::of(e.panel(&id).unwrap()), R { x: 0, y: 2, w: 6, h: 2 });
        assert!(e.undo() && e.panel(&id).is_none());
        assert!(e.paste(&Value::Null, None).is_err(), "写した物が無ければ置かない");
    }

    /// 列の値で絞るパネル: 空いた所 → 無ければ段を 3 つ足して左下 → 段の上限なら知らせ
    #[test]
    fn slicer_panel_makes_room() {
        let lim = || Limits { rows_max: 7, ..Default::default() };
        let mut e = Edit::begin(&lay(&[("p1", 0, 0, 12, 4)], 4), lim());
        let id = e.add_slicer("lot", "区分").unwrap();
        let p = e.panel(&id).unwrap().clone();
        assert_eq!((e.rows(), R::of(&p)), (7, R { x: 0, y: 4, w: 3, h: 3 }));
        assert_eq!((p["visual"].as_str(), &p["body"]["rows"]), (Some("slicer"), &json!([{"column": "区分"}])));
        let mut e = Edit::begin(&lay(&[("p1", 0, 0, 12, 5)], 5), lim());
        assert!(e.add_slicer("lot", "").unwrap_err().starts_with("空きがありません"));
        assert_eq!(e.rows(), 5);
    }

    #[test]
    fn flow_and_rows_follow_the_web_rules() {
        let mut e = Edit::begin(&lay(&[("a", 0, 0, 4, 6)], 8), Limits::default());
        assert_eq!(e.set_rows(5), None);
        assert_eq!(e.rows(), 8, "パネルの下の端（6）より少なくはしない…が 5 < 6 なので替えない");
        e.set_rows(6);
        assert_eq!(e.rows(), 6);
        assert!(e.set_flow(true).is_some() && e.is_scroll());
        assert_eq!(e.rows(), 6, "縦に並べる型の rows は下の端");
        assert_eq!(e.grid_rows(), 8);
        e.add(Add::Free, "work").unwrap();
        assert_eq!(R::of(e.panel("p2").unwrap()), R { x: 4, y: 0, w: 4, h: 2 }, "最後の段の右へ");
        // 縦に長くして 1 画面に戻せない
        e.commit(|l| l["panels"][0]["y"] = json!(14));
        assert_eq!(
            e.set_flow(false),
            Some("1 画面に収まりません（パネルが 20 段目まであります。16 段までにしてから戻してください）".into())
        );
        assert!(e.is_scroll());
    }
}

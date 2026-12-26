//! 組む所（段 G2c-2。今の画面の dashboard-editor.js の #dbEditor）: 右に重ねる面（題・やめる／当てる・中身のタブ・カラムの欄・
//! ① データ・② 数え方・③ 形）と、組んでいるパネルの焦点の枠（左の空きに置く・ほかは淡い幕で覆う）。
//! 決まり（組みの直し方・見せる値）は model::compose が持ち、ここは押した物を model の関数につなぎ、描く。
//! 押すたびに組んだ形をグリッドのパネルに入れ替え、組みが変わったパネルだけ引き直す（今の画面の onChange）。

use super::Dashboard;
use crate::api::api;
use crate::model::compose::{self as mc, FRow, Fields as MFields, Vm};
use crate::model::dnd::Role;
use crate::model::fmttab::NumChange;
use crate::model::look;
use crate::model::vfilter::Owner;
use crate::model::{opstab, pop as mpop};
use crate::probe::{self, Row};
use crate::theme::{fs, pal, u, HEADER_H};
use crate::view::pop::{month, MonthKey};
use crate::widgets::{
    alpha, checkbox, drop_list, edit_field, ghost_btn, hex, icon, line, path_icon, primary_btn, select_group, select_list, select_opt, Icon,
};
use gpui::prelude::*;
use gpui::{div, px, AnyElement, Context, Div, Entity, FontWeight, SharedString, Stateful, Window};
use gpui_component::input::InputState;
use serde_json::Value;

pub(super) type Cx<'a> = Context<'a, Dashboard>;

/// 行・列・値の札の色（lotlist-pivot.css の --pv-row・--pv-col・--pv-val）と、使っているカラムの札の地と枠。
/// 組む所のタブの、既定から変えた印の色（.de-pdot）。
const PANE_DOT: u32 = 0xc27a1e;
const PV_ROW: u32 = 0x2f7d78;
const PV_COL: u32 = 0x4a62b0;
pub(super) const PV_VAL: u32 = 0x8f6418;
const USED_BG: u32 = 0xf3faf9;
const USED_LINE: u32 = 0x9fcbc5;
const SLOT_LINE: u32 = 0xb9c7d4;
/// 組む所の上の端（見出し帯の下から: 道具の段の 1 段目の下。.db-editor-pane の top: calc(--header-h + 54px)）
pub const TOP: f32 = 54.;
/// 組む所の言葉の段の字（.de-row の字・.pv-w）
const ROW_FS: f32 = 13.;

/// 後の段で移す所の知らせ（押すとそう言う。何も起きない形にしない）。
/// 数の字の色を決めていないときの選ぶ面の色（今の画面の input type=color の既定 #1f2933）。
const NCOLOR_DEFAULT: u32 = 0x1f2933;
const LATER_3: &str = "書式・置き方の中身は、後の段（G2c-3b）で移します";

/// 組む所で押した物。
#[derive(Clone, Debug, PartialEq)]
pub enum DeAct {
    Cancel,
    /// 「⇔ 名前に合わせる」（カラムの欄の幅）
    FitNames,
    Apply,
    Pane(String),
    /// 行・列・値の札（role は rows・cols・vals、col は列か @lots・@count）
    Add(String, String),
    /// 稼働の形のカラムの札［色］
    OpsPick(String),
    /// ABC 分析: 選びの札（名前・鍵）・品種の列の札の ←（true）と ×・線を外す・線を足す・出す項目のチェック
    OpsSeg(&'static str, &'static str),
    Cls(usize, bool),
    LimX(usize),
    LimAdd,
    OpsItem(&'static str),
    Swap,
    X(String, usize),
    Mx(usize),
    /// 選ぶ欄を開く／閉じる・選びを選ぶ
    Sel(String),
    Pick(String, String),
    /// 日の欄の暦で日を選ぶ（欄の名前・年-月-日）
    Day(String, String),
    Sub(bool),
    Slice(bool),
    /// 見本を開く／畳む（data-de-extoggle）・見本を当てる（data-de-ex）
    ExToggle,
    Ex(String),
    /// 条件の札を押して直す（data-de-fedit）・× で外す（data-de-fdel）
    FEdit(String),
    FDel(String),
    /// カラムの検索の字を消す（今の画面の type=search の ×）
    ClearSearch,
    /// 合わせるデータと計算（view::dash::linkedit）・式の欄に差し込む札
    Link(crate::model::linkedit::Act),
    LinkKey(usize, &'static str),
    /// このパネルだけの列を作る・直す（view::dash::fcalc）
    Calc(super::fcalc::CalcAct),
    /// 値の計算の段・割る数と基準の数の面（view::dash::pcalc）
    Pc(super::pcalc::PcAct),
    /// ③ 形: 形を選ぶ（data-de-vis）・すべての形を開く／閉じる（data-de-formmore）
    Vis(String),
    /// 何の推移を見るか（data-de-ltkind）・区切り（data-de-ltspan）と平均線（data-de-ltavg）: (span か avg, 鍵)
    LtKind(String),
    LtOpt(&'static str, String),
    FormMore,
    /// デザインのタブ（view::dash::design）: 見せ方の枠（data-de-frame）・テーマ（data-de-theme）・スタイル（data-de-sty）・
    /// 色の組（data-de-pal。空はデータの種類）・自分の色を外す（data-de-palx）・足す（data-de-paladd）・直す（data-de-palc: 番号と色）・数字の形（data-de-kpilook）
    Frame(String),
    Theme(usize),
    Sty(String),
    Pal(String),
    PalX(usize),
    PalAdd,
    PalC(usize, u32),
    KpiLook(String),
    /// 書式のタブ（view::dash::fmttab）: 表示形式の選び（data-de-fncat・fndec・nsep・fnneg・npre・nsuf・ncode・nex）・
    /// 書式を 1 つ変える（data-de-falign・fvalign・fnsize・fbold・fncolor・fncolorx〈空で既定に戻す〉）・数字の単位を自動に戻す（data-de-futextx）
    Num(crate::model::fmttab::NumChange),
    Fmt(&'static str, String),
    UtextAuto,
    /// グラフの節: 補助線（data-de-fgrid）・基準線（data-de-refadd・refdel・refc）・系列（data-de-slab・sdash・skind・saxis・serx）・
    /// 系列の色の面の i 番目で選んだ色（data-de-scol）
    Grid(bool),
    Ref(crate::model::fmttab::RefChange),
    Ser(crate::model::fmttab::SerChange),
    SerC(usize, u32),
    /// ① の設備の欄（view::dash::esplit）
    Eq(super::esplit::EqAct),
    /// 合わせた表（行の札・まとまりの見せ方。view::dash::boardedit）
    Board(crate::model::boardedit::Act),
}

/// 組む所の打つ欄（題・カラムの検索・期間の数・上位・日付で決めるのから／まで、続けて値ごとの式・単位・p%点の p・Cpk の下限・上限〈値は 6 つまで〉と、
/// 作った数を作る所の名前・式・単位）。並びの番号は Field::De の番号（`all` の並び）。
pub struct DeFields {
    pub title: Entity<InputState>,
    pub search: Entity<InputState>,
    pub pn: Entity<InputState>,
    pub top: Entity<InputState>,
    pub from: Entity<InputState>,
    pub to: Entity<InputState>,
    pub mexpr: [Entity<InputState>; 6],
    pub munit: [Entity<InputState>; 6],
    pub mp: [Entity<InputState>; 6],
    pub mlsl: [Entity<InputState>; 6],
    pub musl: [Entity<InputState>; 6],
    pub oname: Entity<InputState>,
    pub oexpr: Entity<InputState>,
    pub ounit: Entity<InputState>,
    /// 数字の目標（デザインのタブ。数字の形が棒かメーターのとき）
    pub target: Entity<InputState>,
    /// 書式のタブ: 数の前・後ろの字・書式コード・数字の単位
    pub npre: Entity<InputState>,
    pub nsuf: Entity<InputState>,
    pub ncode: Entity<InputState>,
    pub utext: Entity<InputState>,
    /// 書式のタブのグラフ: 縦軸の最小・最大と、基準線の値・名前（4 本まで）
    pub ymin: Entity<InputState>,
    pub ymax: Entity<InputState>,
    pub refv: [Entity<InputState>; 4],
    pub refl: [Entity<InputState>; 4],
    /// ① の設備の欄: 合算した設備の名前と、このパネルで作るグループの名前（model::esplit::EG_MAX まで）
    pub egname: Entity<InputState>,
    pub egg: [Entity<InputState>; crate::model::esplit::EG_MAX],
    /// ABC の係数の期間の数・から・までと、段の線
    pub rn: Entity<InputState>,
    pub rfrom: Entity<InputState>,
    pub rto: Entity<InputState>,
    pub lim: [Entity<InputState>; opstab::LIMS_MAX],
    /// このパネルだけの列を作る面: 名前・式と、部品の値（項ごと）・区切り・文字数・何文字目から
    pub cname: Entity<InputState>,
    pub cexpr: Entity<InputState>,
    pub fbv: [Entity<InputState>; super::fcalc::TERMS],
    pub fbsep: Entity<InputState>,
    pub fbcount: Entity<InputState>,
    pub fbstart: Entity<InputState>,
    /// 合わせるデータの名前と、計算ごとの名前・式・単位
    pub stitle: Entity<InputState>,
    pub lcname: [Entity<InputState>; crate::model::link::MAX],
    pub lctext: [Entity<InputState>; crate::model::link::MAX],
    pub lcunit: [Entity<InputState>; crate::model::link::MAX],
    /// 合わせた表のまとまり: 見出しと、信号のしきい値（注意・要対応）
    pub gtitle: Entity<InputState>,
    pub lwarn: Entity<InputState>,
    pub lalert: Entity<InputState>,
}

/// Field::De の番号の区切り（値ごとの欄は 6 つずつ）。
pub const DE_EXPR: usize = 6;
pub const DE_UNIT: usize = 12;
pub const DE_P: usize = 18;
pub const DE_LSL: usize = 24;
pub const DE_USL: usize = 30;
pub const DE_OWN: usize = 36;
pub const DE_TARGET: usize = 39;
pub const DE_NPRE: usize = 40;
pub const DE_NSUF: usize = 41;
pub const DE_NCODE: usize = 42;
pub const DE_UTEXT: usize = 43;
pub const DE_YMIN: usize = 44;
pub const DE_YMAX: usize = 45;
pub const DE_REFV: usize = 46;
pub const DE_REFL: usize = 50;
pub const DE_EGNAME: usize = 54;
pub const DE_EGG: usize = 55;
pub const DE_RN: usize = DE_EGG + crate::model::esplit::EG_MAX;
pub const DE_RFROM: usize = DE_RN + 1;
pub const DE_RTO: usize = DE_RN + 2;
pub const DE_LIM: usize = DE_RN + 3;
pub const DE_CNAME: usize = DE_LIM + opstab::LIMS_MAX;
pub const DE_CEXPR: usize = DE_CNAME + 1;
pub const DE_FBV: usize = DE_CNAME + 2;
pub const DE_FBSEP: usize = DE_FBV + super::fcalc::TERMS;
pub const DE_FBCOUNT: usize = DE_FBSEP + 1;
pub const DE_FBSTART: usize = DE_FBSEP + 2;
pub const DE_STITLE: usize = DE_FBSEP + 3;
pub const DE_LCNAME: usize = DE_STITLE + 1;
pub const DE_LCTEXT: usize = DE_LCNAME + crate::model::link::MAX;
pub const DE_LCUNIT: usize = DE_LCTEXT + crate::model::link::MAX;
pub const DE_GTITLE: usize = DE_LCUNIT + crate::model::link::MAX;
pub const DE_LWARN: usize = DE_GTITLE + 1;
pub const DE_LALERT: usize = DE_GTITLE + 2;
pub const DE_N: usize = DE_GTITLE + 3;

impl DeFields {
    pub fn all(&self) -> Vec<&Entity<InputState>> {
        let head = [&self.title, &self.search, &self.pn, &self.top, &self.from, &self.to];
        let per = [&self.mexpr, &self.munit, &self.mp, &self.mlsl, &self.musl];
        let tail =
            [&self.oname, &self.oexpr, &self.ounit, &self.target, &self.npre, &self.nsuf, &self.ncode, &self.utext, &self.ymin, &self.ymax];
        head.into_iter()
            .chain(per.into_iter().flatten())
            .chain(tail)
            .chain(&self.refv)
            .chain(&self.refl)
            .chain([&self.egname])
            .chain(&self.egg)
            .chain([&self.rn, &self.rfrom, &self.rto])
            .chain(&self.lim)
            .chain([&self.cname, &self.cexpr])
            .chain(&self.fbv)
            .chain([&self.fbsep, &self.fbcount, &self.fbstart, &self.stitle])
            .chain(&self.lcname)
            .chain(&self.lctext)
            .chain(&self.lcunit)
            .chain([&self.gtitle, &self.lwarn, &self.lalert])
            .collect()
    }

    /// 番号の並びから作る（dash.rs の fields: 番号ごとに打つ欄を作った物を渡す）。
    pub fn from_vec(v: Vec<Entity<InputState>>) -> Self {
        let mut it = v.into_iter();
        let mut one = || it.next().expect("組む所の打つ欄の数");
        let (title, search, pn, top, from, to) = (one(), one(), one(), one(), one(), one());
        let mut six = || std::array::from_fn(|_| one());
        let (mexpr, munit, mp, mlsl, musl) = (six(), six(), six(), six(), six());
        let (oname, oexpr, ounit, target) = (one(), one(), one(), one());
        let (npre, nsuf, ncode, utext) = (one(), one(), one(), one());
        let (ymin, ymax) = (one(), one());
        let mut four = || std::array::from_fn(|_| one());
        let (refv, refl) = (four(), four());
        let egname = one();
        let egg = std::array::from_fn(|_| one());
        let (rn, rfrom, rto) = (one(), one(), one());
        let lim = std::array::from_fn(|_| one());
        let (cname, cexpr) = (one(), one());
        let fbv = std::array::from_fn(|_| one());
        let (fbsep, fbcount, fbstart, stitle) = (one(), one(), one(), one());
        let mut calcs = || std::array::from_fn(|_| one());
        let (lcname, lctext, lcunit) = (calcs(), calcs(), calcs());
        let (gtitle, lwarn, lalert) = (one(), one(), one());
        Self {
            title,
            search,
            pn,
            top,
            from,
            to,
            mexpr,
            munit,
            mp,
            mlsl,
            musl,
            oname,
            oexpr,
            ounit,
            target,
            npre,
            nsuf,
            ncode,
            utext,
            ymin,
            ymax,
            refv,
            refl,
            egname,
            egg,
            rn,
            rfrom,
            rto,
            lim,
            cname,
            cexpr,
            fbv,
            fbsep,
            fbcount,
            fbstart,
            stitle,
            lcname,
            lctext,
            lcunit,
            gtitle,
            lwarn,
            lalert,
        }
    }
}

/// 打つ欄に入れる字（字はそのまま・数は今の画面の value と同じ字〈90・1.5〉・無ければ空）。
fn mval(v: &Value) -> String {
    match v {
        Value::String(t) => t.clone(),
        Value::Number(n) => match n.as_f64() {
            Some(f) if f.fract() == 0. && f.abs() < 1e15 => format!("{}", f as i64),
            _ => n.to_string(),
        },
        _ => String::new(),
    }
}

pub(super) fn sources(me: &Dashboard) -> Vec<Value> {
    me.input.sources.as_ref().and_then(|s| s["items"].as_array().cloned()).unwrap_or_default()
}

impl Dashboard {
    /// 組む所を開く（openEditor。fresh は足したばかりのパネル）。カラムを読み、打つ欄を組みの字にそろえる。
    /// 打つ欄は次に描くときに組みの字にそろえる（ここには窓が無い。de_resync）。
    pub(super) fn de_open(&mut self, id: &str, fresh: bool, cx: &mut Cx) {
        self.edit_on(cx);
        let srcs = sources(self);
        let (did, memo, _, _) = self.here();
        let colors = memo["lcolor"][did.as_str()].clone();
        let Some(e) = self.input.edit.as_mut() else { return };
        if !e.compose_open(id, fresh, &srcs, &colors) {
            return;
        }
        if let Some(c) = e.compose.as_mut() {
            c.eg_sets = self.input.sources.as_ref().and_then(|s| s["egroupSets"].as_array().cloned()).unwrap_or_default();
        }
        // 前の版の「長期推移＋割る数」は、開いたときに実力の見るものにする
        if let Some(m) = self.input.edit.as_mut().and_then(|e| e.compose.as_mut()).and_then(mc::Compose::lift_lt) {
            self.say(&m, cx);
            self.de_changed(cx);
        }
        if let Some(Ok(d)) = self.input.answers.get(id) {
            crate::model::pcalc::remember(&mut self.input.raws, d);
        }
        self.de_resync = true;
        self.de_scroll.set_offset(gpui::point(gpui::px(0.), gpui::px(0.)));
        self.de_load(cx);
        self.eq_load(cx);
        self.refresh(false, cx);
    }

    /// 打つ欄を組みの字にそろえる（開いたとき・データや期間を替えたとき）。
    pub(super) fn de_sync(&mut self, window: &mut Window, cx: &mut Cx) {
        let Some(c) = self.input.edit.as_ref().and_then(|e| e.compose.as_ref()) else { return };
        let p = &c.p;
        let pr = &c.t()["period"];
        let vals = [
            p["title"].as_str().unwrap_or("").to_string(),
            c.q.clone(),
            crate::model::dfilter::period_n(pr).to_string(),
            p["top"].as_i64().unwrap_or(0).to_string(),
            pr["from"].as_str().unwrap_or("").to_string(),
            pr["to"].as_str().unwrap_or("").to_string(),
        ];
        // 値ごとの欄（式・単位・p・規格の下限・上限。値の無い欄は空）。作った数の欄は開くときに入れる（pc_act）
        let ms = c.body()["measures"].as_array().cloned().unwrap_or_default();
        let per = |k: &str| (0..6).map(|i| ms.get(i).map(|m| mval(&m[k])).unwrap_or_default()).collect::<Vec<_>>();
        let p_of = |m: &Value| if crate::model::slice::truthy(&m["p"]) { mval(&m["p"]) } else { "90".into() };
        let ps: Vec<String> = (0..6).map(|i| ms.get(i).map(p_of).unwrap_or_default()).collect();
        let vals: Vec<String> =
            vals.into_iter().chain(per("expr")).chain(per("utext")).chain(ps).chain(per("lsl")).chain(per("usl")).collect();
        // 目標の欄（打っている途中の字〈1. や -〉は、読める数が同じなら書き換えない）と、自分の色を選ぶ面の色
        let target = mval(&p["fmt"]["target"]);
        let own = crate::model::look::own_colors(&p["fmt"]);
        // 書式のタブの欄（前・後ろの字・書式コード・数字の単位〈と空のときの案内〉）と字の色
        let ft = crate::model::fmttab::tab(p, None);
        let fmt_vals = [
            ft.num.pre.as_ref().map(|x| x.0.clone()).unwrap_or_default(),
            ft.num.suf.clone().unwrap_or_default(),
            p["fmt"]["num"].as_str().unwrap_or("").to_string(),
            ft.num.unit.as_ref().map(|x| x.value.clone()).unwrap_or_default(),
        ];
        let unit_hint = ft.num.unit.as_ref().map(|x| x.placeholder.clone()).unwrap_or_default();
        let pre_hint = ft.num.pre.as_ref().map(|x| x.1.clone()).unwrap_or_default();
        let ncolor = ft.align.as_ref().and_then(|a| a.ncolor).unwrap_or(NCOLOR_DEFAULT);
        let refs = p["fmt"]["refs"].as_array().cloned().unwrap_or_default();
        let at = |i: usize, k: &str| refs.get(i).map(|r| r[k].clone()).unwrap_or(Value::Null);
        let axis_vals: Vec<String> = [p["fmt"]["ymin"].clone(), p["fmt"]["ymax"].clone()]
            .into_iter()
            .chain((0..4).map(|i| at(i, "value")))
            .map(|v| crate::model::fmttab::num_text(&v))
            .collect();
        let ref_labels: Vec<String> = (0..4).map(|i| at(i, "label").as_str().unwrap_or("").to_string()).collect();
        // 設備の欄の名前（合算の名前・このパネルのグループの名前）
        let eg = &p["egroup"];
        let eg_vals: Vec<String> = std::iter::once(eg["name"].as_str().unwrap_or("").to_string())
            .chain((0..crate::model::esplit::EG_MAX).map(|k| eg["groups"][k]["name"].as_str().unwrap_or("").to_string()))
            .collect();
        // ABC の係数の期間と段の線（読めない字を直している線はそのまま）
        let rp = &p["ops"]["refPeriod"];
        let lims = if p["visual"] == "abc" { opstab::lims(&p["ops"]) } else { vec![] };
        let bad = c.lim_bad.as_ref().map(|b| b.0);
        let ref_vals = [crate::model::dfilter::period_n(rp).to_string(), mval(&rp["from"]), mval(&rp["to"])];
        let lim_vals: Vec<String> = lims.iter().map(|v| crate::model::fmttab::num_text(&Value::from(*v))).collect();
        if let Some(c) = self.de() {
            c.pc_bad.clear();
        }
        self.link_sync(window, cx);
        self.board_sync(window, cx);
        let de = &self.fields.de;
        let mut sets: Vec<(Entity<InputState>, String)> = [&de.rn, &de.rfrom, &de.rto].into_iter().cloned().zip(ref_vals).collect();
        sets.extend(de.lim.iter().cloned().zip(lim_vals).enumerate().filter(|(i, _)| Some(*i) != bad).map(|x| x.1));
        for (st, v) in &sets {
            if st.read(cx).value() != v.as_str() {
                Self::set_field(st, v, window, cx);
            }
        }
        let sts: Vec<Entity<InputState>> = self.fields.de.all().into_iter().take(DE_OWN).cloned().collect();
        for (st, v) in sts.iter().zip(vals) {
            if st.read(cx).value() != v.as_str() {
                Self::set_field(st, &v, window, cx);
            }
        }
        let st = self.fields.de.target.clone();
        let now = st.read(cx).value().to_string();
        if now != target && now.trim().parse::<f64>().ok() != target.parse::<f64>().ok() {
            Self::set_field(&st, &target, window, cx);
        }
        let de = &self.fields.de;
        let fsts = [de.npre.clone(), de.nsuf.clone(), de.ncode.clone(), de.utext.clone()];
        for (st, v) in fsts.iter().zip(fmt_vals) {
            // 打っている途中の前後の空白は、当てた字（前後を詰めた字）と同じなら書き換えない
            if st.read(cx).value().trim() != v.as_str() {
                Self::set_field(st, &v, window, cx);
            }
        }
        fsts[3].update(cx, |s, cx| s.set_placeholder(unit_hint, window, cx));
        fsts[0].update(cx, |s, cx| s.set_placeholder(pre_hint, window, cx));
        // グラフの縦軸と基準線の欄（数の欄は、読める数が同じなら書き換えない。名前は前後を詰めた字が同じなら書き換えない）
        let de = &self.fields.de;
        let num_sts = [&de.ymin, &de.ymax].into_iter().chain(&de.refv).cloned().collect::<Vec<_>>();
        for (st, want) in num_sts.iter().zip(&axis_vals) {
            let now = st.read(cx).value().to_string();
            if now != *want && now.trim().parse::<f64>().ok() != want.parse::<f64>().ok() {
                Self::set_field(st, want, window, cx);
            }
        }
        let label_sts = de.refl.clone();
        for (st, want) in label_sts.iter().zip(&ref_labels) {
            if st.read(cx).value().trim() != want.as_str() {
                Self::set_field(st, want, window, cx);
            }
        }
        let de = &self.fields.de;
        let eg_sts: Vec<Entity<InputState>> = std::iter::once(&de.egname).chain(&de.egg).cloned().collect();
        for (st, want) in eg_sts.iter().zip(&eg_vals) {
            if st.read(cx).value().trim() != want.as_str() {
                Self::set_field(st, want, window, cx);
            }
        }
        let want = gpui::Hsla::from(gpui::rgb(ncolor));
        if self.fields.ncolor.read(cx).value().map(|v| v.to_rgb()) != Some(want.to_rgb()) {
            self.fields.ncolor.update(cx, |s, cx| s.set_value(want, window, cx));
        }
        for (st, c) in self.fields.own.clone().iter().zip(own) {
            let want = gpui::Hsla::from(gpui::rgb(c));
            if st.read(cx).value().map(|v| v.to_rgb()) != Some(want.to_rgb()) {
                st.update(cx, |s, cx| s.set_value(want, window, cx));
            }
        }
    }

    /// カラムを読む（loadFields。読んでいる間に組むパネルかデータが替わったら捨てる）。
    fn de_load(&mut self, cx: &mut Cx) {
        let Some(c) = self.de() else { return };
        if c.is_whole() {
            // 全体の札には、カラムの欄が無い
            return;
        }
        let ask = c.fields_ask();
        c.asked = ask.clone();
        let (id, asked) = (c.id.clone(), ask.clone());
        let task = api(cx).send(cx, "POST", "/api/dashboard/fields", String::new(), ask);
        cx.spawn(async move |this, cx| {
            let r = task.await;
            let _ = this.update(cx, |me, cx| {
                let Some(c) = me.input.edit.as_mut().and_then(|e| e.compose.as_mut()) else { return };
                if c.id != id || c.asked != asked {
                    return;
                }
                match r {
                    Ok(d) if d.get("error").is_none() => {
                        c.fields = Some(d);
                        // データを作業実績に替えてから当てる見本（作業実績のカラムで重さの列を選ぶ）
                        if let Some(k) = c.pending_ex.take() {
                            let srcs = sources(me);
                            let Some(c) = me.de() else { return };
                            if let Err(e) = c.use_example(&k, &srcs) {
                                me.say(&e, cx);
                            }
                            me.de_resync = true;
                            me.de_changed(cx);
                        }
                        if let Some((_, msg)) = me.de().and_then(|c| c.pending_vis.take().map(|k| c.set_visual(&k))) {
                            if let Some(m) = msg {
                                me.say(&m, cx);
                            }
                            me.de_resync = true;
                            me.de_changed(cx);
                        }
                    }
                    Ok(d) => c.err = d["error"].as_str().unwrap_or("カラムを読めませんでした").to_string(),
                    Err(e) => c.err = e,
                }
                // 合わせ始めた 2 つ目のデータの軸などは、カラムを読んでから決める（読めなかったときも、決まる分だけ決める）
                let srcs = sources(me);
                let done = me.de().map(|c| c.link_loaded(&srcs)).unwrap_or_default();
                if done.changed {
                    me.de_resync = true;
                    me.de_changed(cx);
                }
                if let Some(m) = done.msg {
                    me.say(&m, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// 組んだ形をグリッドのパネルに入れ替え、組みが変わったパネルだけ引き直す（onChange）。
    pub(super) fn de_changed(&mut self, cx: &mut Cx) {
        if let Some(e) = self.input.edit.as_mut() {
            e.compose_put();
        }
        self.refresh(false, cx);
    }

    pub(super) fn de(&mut self) -> Option<&mut mc::Compose> {
        self.input.edit.as_mut().and_then(|e| e.compose.as_mut())
    }

    /// 打つ欄が変わった（i は DeFields の並び: 題・検索・期間の数・上位・から・まで）。
    pub(super) fn de_field(&mut self, i: usize, window: &mut Window, cx: &mut Cx) {
        let v = self.fields.de.all()[i].read(cx).value().to_string();
        let Some(c) = self.de() else { return };
        match i {
            0 => c.set_title(&v),
            // 書式のタブ（今の画面の input: 打つ間に当てる。数は引き直さない）
            DE_NPRE | DE_NSUF | DE_NCODE => {
                let ch = match i {
                    DE_NPRE => NumChange::Pre(v),
                    DE_NSUF => NumChange::Suf(v),
                    _ => NumChange::Code(v),
                };
                if !crate::model::fmttab::set_num(&mut c.p, ch) {
                    return;
                }
                // 表示形式を変えたら、数字の単位の欄（自動のとき）をいまの自動の字にそろえる（今の画面の syncUnit）
                let unit = crate::model::fmttab::tab(&c.p, None).num.unit;
                if let Some(uf) = unit.filter(|x| !x.set) {
                    let st = self.fields.de.utext.clone();
                    if st.read(cx).value() != uf.value.as_str() {
                        Self::set_field(&st, &uf.value, window, cx);
                    }
                    st.update(cx, |s, cx| s.set_placeholder(uf.placeholder, window, cx));
                }
            }
            DE_UTEXT => {
                if !crate::model::fmttab::set_utext(&mut c.p, &v) {
                    return;
                }
            }
            // グラフの縦軸（空は消す・数でない字は当てない）と基準線の値（読めなければ 0）・名前（20 字まで）
            DE_YMIN | DE_YMAX => {
                if !crate::model::fmttab::set_axis(&mut c.p, if i == DE_YMIN { "ymin" } else { "ymax" }, &v) {
                    return;
                }
            }
            DE_EGNAME => crate::model::esplit::set_egname(&mut c.p, &v),
            DE_RN if !v.trim().is_empty() => opstab::set_ref_n(&mut c.p, &v),
            DE_RFROM | DE_RTO => {
                let Some(d) = whole_day(&v) else { return };
                opstab::set_ref_day(&mut c.p, if i == DE_RFROM { "from" } else { "to" }, &d);
            }
            i if (DE_EGG..DE_RN).contains(&i) => crate::model::esplit::set_eggname(&mut c.p, i - DE_EGG, &v),
            i if (DE_REFV..DE_EGNAME).contains(&i) => {
                use crate::model::fmttab::RefChange;
                let ch = if i < DE_REFL { RefChange::Value(i - DE_REFV, v) } else { RefChange::Label(i - DE_REFL, v) };
                if !crate::model::fmttab::set_ref(&mut c.p, ch, None) {
                    return;
                }
            }
            // 目標（今の画面の +x.value: 空は消す・読めない字は当てない）
            DE_TARGET => match v.trim() {
                "" => crate::model::look::set_fmt(&mut c.p, "target", Value::Null),
                t => match t.parse::<f64>() {
                    Ok(x) if x.is_finite() => crate::model::look::set_fmt(&mut c.p, "target", crate::model::pcalc::jnum(x)),
                    _ => return,
                },
            },
            1 => {
                c.q = v;
                cx.notify();
                return;
            }
            2 if !v.trim().is_empty() => c.set_period_n(&v),
            3 => c.set_top(&v),
            4 | 5 => {
                let Some(d) = whole_day(&v) else { return };
                c.set_period_day(if i == 4 { "from" } else { "to" }, &d);
            }
            _ => return,
        }
        self.de_changed(cx);
    }

    /// ABC の段の線を打ち終えた（Enter・欄を出た）。読めなければ、欄を赤くしてわけを言い、当てない。
    pub(super) fn lim_field(&mut self, i: usize, window: &mut Window, cx: &mut Cx) {
        let v = self.fields.de.lim[i].read(cx).value().to_string();
        let Some(c) = self.de() else { return };
        let was = opstab::lims(&c.p["ops"]);
        if c.p["visual"] != "abc" || i >= was.len() || (c.lim_bad.is_none() && v.trim().parse() == Ok(was[i])) {
            return;
        }
        let r = opstab::set_lim(&mut c.p, i, &v);
        let ok = r.is_ok();
        c.lim_bad = r.err().map(|why| (i, why));
        self.after_de(None, ok, false, window, cx);
    }

    /// 組む所で押した物。
    pub(super) fn de_act(&mut self, a: DeAct, window: &mut Window, cx: &mut Cx) {
        if self.dnd_ate() {
            return;
        }
        self.chip_key = None;
        self.pc_back = None;
        // 待っている計算の字を、押した物より先に当てる
        if !matches!(a, DeAct::LinkKey(..)) {
            self.lc_flush(window, cx);
        }
        let today = crate::model::screen::today(&self.input);
        // 基準線を足すときだけ、いまの答え（足す値を描いた値から決める: fmttab::ref_pick）
        let ref_ans = matches!(a, DeAct::Ref(crate::model::fmttab::RefChange::Add))
            .then(|| self.input.edit.as_ref().and_then(|e| e.compose.as_ref()).map(|c| c.id.clone()))
            .flatten()
            .and_then(|id| self.input.answers.get(&id).and_then(|a| a.as_ref().ok()).cloned());
        // 合わせた表の行の並びを選ぶときだけ、いまの答え（手で並べるは、いまの見え方から始める）
        let row_ans = matches!(&a, DeAct::Pick(n, _) if super::boardedit::owns(n)).then(|| self.de_answer()).flatten();
        let Some(c) = self.de() else { return };
        c.lim_bad = None;
        // 開いている選ぶ欄は、押した物が欄でなければ閉じる
        let open = c.sel.take();
        let mut msg: Option<String> = None;
        let mut reload = false;
        match a {
            DeAct::Cancel => {
                let Some(e) = self.input.edit.as_mut() else { return };
                let m = e.compose_cancel();
                self.edit_after(m.as_deref(), cx);
                return;
            }
            DeAct::Apply => {
                let Some(e) = self.input.edit.as_mut() else { return };
                e.compose_put();
                let m = e.compose_apply();
                self.edit_after(m.as_deref(), cx);
                return;
            }
            DeAct::ClearSearch => {
                c.q.clear();
                self.fields.de.search.update(cx, |st, cx| st.set_value("", window, cx));
                cx.notify();
                return;
            }
            DeAct::Pane(k) => {
                c.pane = k;
                self.after_de(msg, false, false, window, cx);
                return;
            }
            DeAct::Add(role, col) => {
                let r = if role == "vals" { c.add_value(&col) } else { c.add_dim(&role, &col) };
                msg = r.err();
            }
            DeAct::OpsPick(col) => msg = opstab::pick(&mut c.p, &col),
            DeAct::OpsSeg(n, k) => opstab::seg(&mut c.p, n, k),
            DeAct::Cls(i, left) => opstab::move_cls(&mut c.p, i, left),
            DeAct::LimX(i) => opstab::drop_lim(&mut c.p, i),
            DeAct::LimAdd => {
                if !opstab::add_lim(&mut c.p) {
                    return;
                }
                // 足した線の欄に入り、数を選んでおく（すぐ打ち替えられる）
                let k = opstab::lims(&c.p["ops"]).len() - 1;
                self.after_de(None, true, false, window, cx);
                self.fields.de.lim[k].update(cx, |st, cx| {
                    st.focus(window, cx);
                    st.select_all(window, cx);
                });
                return;
            }
            DeAct::OpsItem(k) => opstab::toggle_item(&mut c.p, k),
            DeAct::Swap => c.swap(),
            DeAct::X(role, i) => c.remove_dim(&role, i),
            DeAct::Mx(i) => c.remove_value(i),
            DeAct::Sel(n) => {
                c.sel = (open.as_deref() != Some(n.as_str())).then_some(n);
                cx.notify();
                return;
            }
            DeAct::Day(n, d) => {
                let end = if n.ends_with("from") { "from" } else { "to" };
                if n.starts_with("de-r") {
                    opstab::set_ref_day(&mut c.p, end, &d);
                } else {
                    c.set_period_day(end, &d);
                }
            }
            DeAct::Pick(n, v) if n.starts_with("fb-") => {
                self.calc_pick(&n, &v, window, cx);
                return;
            }
            DeAct::Pick(n, v) => match n.as_str() {
                "de-src" => {
                    let srcs = sources(self);
                    let Some(c) = self.de() else { return };
                    c.retitle(&v, &srcs);
                    reload = c.set_source(&v)
                }
                "de-basis" => c.set_basis(&v),
                "de-pkind" => c.set_period(&v, &today),
                "de-pcol" => c.set_period_col(&v),
                "de-sort" => c.set_sort(&v),
                "de-rkind" => opstab::set_ref_kind(&mut c.p, &v, &today),
                n if n.starts_with("lc-") => {
                    let srcs = sources(self);
                    let Some(c) = self.de() else { return };
                    c.link_pick(n, &v, &srcs);
                }
                n if super::boardedit::owns(n) => msg = c.board_pick(n, &v, row_ans.as_ref()),
                n if opstab::SELECTS.contains(&n) => opstab::set(&mut c.p, n, &v),
                "de-ltfy" => crate::model::ltkind::set_opt(&mut c.p, "fy", &v),
                "de-egset" => crate::model::esplit::set_egset(&mut c.p, &v),
                "de-egrest" => crate::model::esplit::set_egrest(&mut c.p, &v),
                // 書式のタブの選ぶ欄（単位・千・万で割るは同じ fmt.unit。小数の桁は数か消す・分類を決めた小数は選びの dec）
                "de-funit" | "de-fdiv" => look::set_fmt(&mut c.p, "unit", Value::String(v)),
                "de-fdigits" => look::set_fmt(&mut c.p, "digits", v.parse::<u64>().map(Value::from).unwrap_or(Value::Null)),
                "de-fxdate" => look::set_fmt(&mut c.p, "xdate", Value::String(v)),
                "de-fndec" => {
                    crate::model::fmttab::set_num(&mut c.p, crate::model::fmttab::NumChange::Dec(v.parse().unwrap_or(0)));
                }
                // 列を選ぶと、その列の値で絞る面を欄の下に開く（今の画面の editCond）
                "de-fpick" => {
                    self.vfp_open(Owner::Compose, &v, "de-fpick", window, cx);
                    return;
                }
                _ => {
                    if let Some((role, i)) = n.strip_prefix("de-part=").and_then(|r| r.split_once(':')) {
                        c.set_part(role, i.parse().unwrap_or(usize::MAX), &v);
                    } else if let Some(i) = n.strip_prefix("de-agg=").and_then(|i| i.parse().ok()) {
                        msg = c.set_agg(i, &v);
                    } else if let Some(i) = n.strip_prefix("de-show=").and_then(|i| i.parse().ok()) {
                        c.set_show(i, &v);
                    }
                }
            },
            DeAct::Sub(on) => c.set_sub(on),
            DeAct::Slice(on) => c.set_slice(on),
            DeAct::FDel(col) => c.drop_filter(&col),
            DeAct::FitNames => {
                if let Some(m) = self.de_fit_names(window, cx) {
                    self.say(&m, cx);
                }
                return;
            }
            DeAct::ExToggle => {
                let open = self.input.ui_state.as_ref().is_some_and(|u| u["keys"][mc::EX_KEY].as_str() == Some("1"));
                let ui = self.input.ui_state.get_or_insert_with(|| serde_json::json!({"keys": {}, "rev": 0}));
                crate::memo::set(cx, ui, mc::EX_KEY, &serde_json::json!(if open { 0 } else { 1 }));
                cx.notify();
                return;
            }
            DeAct::Ex(k) => {
                let srcs = sources(self);
                let Some(c) = self.de() else { return };
                match c.use_example(&k, &srcs) {
                    Ok((r, m)) => {
                        reload = r;
                        msg = m;
                    }
                    Err(e) => {
                        self.say(&e, cx);
                        cx.notify();
                        return;
                    }
                }
            }
            DeAct::FEdit(col) => {
                let at = probe::id("de-fedit", Some(&col));
                self.vfp_open(Owner::Compose, &col, &at, window, cx);
                return;
            }
            DeAct::Pc(a) => {
                self.pc_act(a, window, cx);
                return;
            }
            DeAct::Calc(a) => {
                self.calc_act(a, window, cx);
                return;
            }
            DeAct::Eq(a) => {
                self.eq_act(a, window, cx);
                return;
            }
            DeAct::Board(a) => {
                self.board_act(a, window, cx);
                return;
            }
            DeAct::FormMore => {
                c.form_open = !c.form_open;
                // 開いたら ③ の節が見えるまで送る（面より高ければ節の頭へ）。送りは次に並べるときに効くので、見出しの貼り付けはもう 1 回描いてそろえる
                if c.form_open {
                    if let Some(ix) = self.de_secs.iter().position(|k| *k == Some(2)) {
                        self.de_scroll.scroll_to_item(ix);
                        cx.on_next_frame(window, |_, _, cx| cx.notify());
                    }
                }
                cx.notify();
                return;
            }
            DeAct::Vis(k) => {
                let was = c.is_board();
                (reload, msg) = c.set_visual(&k);
                // 合わせた表から替えると段の並びが替わる: 押した形の節（③）が見える所へ送る
                if was && !c.is_board() {
                    self.de_to_form = true;
                    // 貼る見出しは前に並べた位置で決まる: もう 1 回描いてそろえる
                    cx.on_next_frame(window, |_, _, cx| cx.notify());
                }
            }
            DeAct::LtKind(k) => (reload, msg) = c.set_lt_kind(&k),
            DeAct::LtOpt(o, k) => crate::model::ltkind::set_opt(&mut c.p, o, &k),
            DeAct::Frame(k) => look::set_frame(&mut c.p, &k),
            DeAct::Theme(i) => look::set_theme(&mut c.p, i),
            DeAct::Sty(k) => look::set_fmt(&mut c.p, "style", Value::String(k)),
            DeAct::Pal(k) => look::set_palette(&mut c.p, &k),
            DeAct::PalX(i) => look::set_own(&mut c.p, |cs| cs.into_iter().enumerate().filter(|(j, _)| *j != i).map(|x| x.1).collect()),
            DeAct::PalAdd => look::own_add(&mut c.p),
            DeAct::PalC(i, col) => look::set_own(&mut c.p, |mut cs| {
                if let Some(x) = cs.get_mut(i) {
                    *x = col;
                }
                cs
            }),
            DeAct::KpiLook(k) => look::set_fmt(&mut c.p, "kpi", Value::String(if k == "num" { String::new() } else { k })),
            DeAct::Num(ch) => {
                if !crate::model::fmttab::set_num(&mut c.p, ch) {
                    cx.notify();
                    return;
                }
            }
            DeAct::Fmt(k, v) => {
                look::set_fmt(&mut c.p, k, Value::String(v));
                // ④ 置き方の札は、押すとパネルが替わり、入りきらなければ ④ の下に知らせが出る。知らせまで見えるように ④ の節を送る
                if matches!(k, "kpair" | "kmeta") {
                    if let Some(ix) = self.de_secs.iter().position(|x| *x == Some(3)) {
                        self.de_scroll.scroll_to_item(ix);
                        cx.on_next_frame(window, |_, _, cx| cx.notify());
                    }
                }
            }
            DeAct::UtextAuto => look::set_fmt(&mut c.p, "utext", Value::Null),
            DeAct::Grid(on) => look::set_fmt(&mut c.p, "grid", if on { Value::Null } else { Value::Bool(false) }),
            DeAct::Ref(ch) => {
                if !crate::model::fmttab::set_ref(&mut c.p, ch, ref_ans.as_ref()) {
                    cx.notify();
                    return;
                }
            }
            DeAct::Ser(ch) => {
                if !self.de_ser(Ok(ch)) {
                    cx.notify();
                    return;
                }
            }
            DeAct::SerC(i, col) => {
                if !self.de_ser(Err((i, col))) {
                    cx.notify();
                    return;
                }
            }
            DeAct::Link(a) => {
                self.link_act(a, window, cx);
                return;
            }
            DeAct::LinkKey(i, k) => {
                self.link_key(i, k, window, cx);
                return;
            }
        }
        self.after_de(msg, true, reload, window, cx);
    }

    /// 条件を直した後（値で絞る面の OK・絞り込みを外す）: パネルを入れ替えて引き直す。
    pub(super) fn de_after_cond(&mut self, window: &mut Window, cx: &mut Cx) {
        self.after_de(None, true, false, window, cx);
    }

    /// 札を引いて置いた・キーで動かした後（押して足すのと同じ後始末）。
    pub(super) fn de_after_dnd(&mut self, msg: Option<String>, changed: bool, window: &mut Window, cx: &mut Cx) {
        self.pc_back = None;
        self.after_de(msg, changed, false, window, cx);
    }

    /// このパネルだけの列を作った・直した・消した後（カラムを読み直し、パネルを引き直す）。
    pub(super) fn de_after_calc(&mut self, msg: String, window: &mut Window, cx: &mut Cx) {
        self.after_de(Some(msg), true, true, window, cx);
    }

    pub(super) fn after_de(&mut self, msg: Option<String>, changed: bool, reload: bool, window: &mut Window, cx: &mut Cx) {
        // 合わせるデータの軸がカラムを読んでから決まる間は、軸の無い組みで引かない（読み終えたときに引く: de_load）
        let wait = self.de().is_some_and(|c| c.link.after.is_some());
        if changed && !wait {
            self.de_changed(cx);
        }
        self.de_sync(window, cx);
        if reload {
            self.de_load(cx);
        }
        self.eq_load(cx);
        if let Some(m) = msg {
            self.say(&m, cx);
        }
        cx.notify();
    }

    /// 系列の書式を変える（Err は系列の色の面の i 番目で選んだ色: いまの答えの i 番目の系列の名に当てる）。変わったら true。
    fn de_ser(&mut self, ch: Result<crate::model::fmttab::SerChange, (usize, u32)>) -> bool {
        let Some(id) = self.input.edit.as_ref().and_then(|e| e.compose.as_ref()).map(|c| c.id.clone()) else { return false };
        let ans = self.input.answers.get(&id).and_then(|a| a.as_ref().ok()).cloned();
        let Some(c) = self.de() else { return false };
        let ms = ans.as_ref().and_then(|d| d["measures"].as_array().cloned()).unwrap_or_default();
        let ch = match ch {
            Ok(ch) => ch,
            Err((i, col)) => {
                let Some(n) = ans.as_ref().and_then(|d| crate::model::series::drawn(&c.p, d).into_iter().nth(i)) else { return false };
                crate::model::fmttab::SerChange::Color(n.name, col)
            }
        };
        crate::model::fmttab::set_ser(&mut c.p, &ms, ch)
    }

    /// 組む所の面（右に重ねる）と、組んでいるパネル以外を覆う淡い幕（.db-scrim）・焦点の枠の下の札（.db-ftag）。
    pub(super) fn de_render(
        &mut self,
        v: &Vm,
        tag: Option<&(crate::model::grid::Rect, String)>,
        win_w: f32,
        cx: &mut Cx,
    ) -> (Div, Option<Div>, Div) {
        self.de_sel_w = v.sel_w.clone();
        // 幕は道具の 2 段目の上端から（組む所の面より 6px 上。面の上から 2 段目のボタンの欠片が覗かない）
        let scrim = div().id("db-scrim").absolute().left_0().right_0().top(u(TOP - 6.)).bottom_0().bg(alpha(0xeef2f5, 0.9)).occlude();
        let over = div().absolute().top_0().left_0().size_full().child(scrim);
        // 焦点の札（.db-ftag）
        let tag = tag.map(|(r, t)| {
            div()
                .absolute()
                .left(u(r.x))
                .top(u(r.y - HEADER_H))
                .px(u(9.))
                .py(u(2.))
                .rounded(u(5.))
                .border_1()
                .border_color(hex(0xe8cf98))
                .bg(hex(0xfff8ea))
                .text_size(u(12.))
                .text_color(hex(0x6a4b10))
                .whitespace_nowrap()
                .child(t.clone())
        });
        let w = v.w.min(win_w - 260.).max(320.);
        let calc = v.calc.as_ref().map(|x| self.de_calcbox(x, cx)).unwrap_or_default();
        let pane = div()
            .id("db-editor")
            .absolute()
            .right(u(12.))
            .top(u(TOP))
            .bottom(u(12.))
            .w(u(w))
            .flex()
            .flex_col()
            .bg(hex(pal::SURFACE))
            .border_1()
            .border_color(hex(pal::POP_LINE))
            .rounded(u(crate::theme::RADIUS))
            .shadow(crate::widgets::shadow_sm())
            .overflow_hidden()
            .occlude()
            .text_size(u(ROW_FS))
            .text_color(hex(pal::INK))
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(|me: &mut Dashboard, _: &gpui::MouseDownEvent, _, cx| {
                    if me.chip_key.take().is_some() {
                        cx.notify();
                    }
                }),
            )
            .child(self.de_head(v, cx))
            .children(self.de_sidetabs(&v.link, cx))
            // 中身が 1 種類（合わせるデータの札）なら、選ぶ物が無いのでタブを出さない（今の画面の #dePtabs の hidden）
            .children((v.tabs.len() > 1).then(|| self.de_tabs(v, cx)))
            .child(self.de_body(v, w - if v.fields.is_some() { v.fw } else { 0. } - 34. - MAIN_PL, cx))
            .children(calc)
            // 左の縁（.de-wgrip: 8px 幅の高さいっぱい）
            .child(probe::row(
                div().absolute().left_0().top_0().bottom_0().w(u(8.)).child(self.de_grip(true, cx).size_full()),
                vec![Some("de-wgrip".into())],
            ));
        (over, tag, div().absolute().top_0().left_0().size_full().child(pane))
    }

    fn de_head(&mut self, v: &Vm, cx: &mut Cx) -> Div {
        let ring = self.fields.ring(&self.fields.de.title);
        let title = edit_field(&self.fields.de.title, 30., 13.5, ring, false).flex_1().min_w_0().font_weight(FontWeight::BOLD);
        let ph = (v.title.is_empty()).then(|| v.placeholder.clone());
        let field = div().relative().flex_1().min_w_0().child(title).when_some(ph, |d, t| {
            // 空のときの案内（placeholder: 自動の題）
            d.child(
                div()
                    .absolute()
                    .left(u(9.))
                    .top(u(6.))
                    .right(u(9.))
                    .text_size(u(13.5))
                    .font_weight(FontWeight::BOLD)
                    .text_color(hex(pal::FAINT))
                    .child(line(t)),
            )
        });
        Row::new(
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(u(8.))
                .px(u(10.))
                .py(u(8.))
                .border_b_1()
                .border_color(hex(pal::LINE_SOFT))
                .bg(hex(pal::SURFACE_1)),
        )
        .child(div().flex_none().text_size(u(14.)).font_weight(FontWeight::BOLD).child("パネルを組む"), None)
        .child(field, Some(probe::id("de-title", None)))
        .child(press(ghost_btn("やめる"), "de-cancel", DeAct::Cancel, cx), Some(probe::id("de-cancel", None)))
        .child(press(primary_btn("当てる"), "de-apply", DeAct::Apply, cx), Some(probe::id("de-apply", None)))
        .done()
    }

    fn de_tabs(&mut self, v: &Vm, cx: &mut Cx) -> Div {
        let mut row =
            Row::new(div().flex().flex_none().gap(u(4.)).px(u(12.)).border_b_1().border_color(hex(pal::LINE_SOFT)).bg(hex(pal::SURFACE_1)));
        for t in &v.tabs {
            let id = probe::id("de-pane", Some(&t.key));
            let mut d = div()
                .relative()
                .flex()
                .items_center()
                .h(u(36.))
                .px(u(16.))
                .border_b(u(3.))
                .border_color(if t.on { hex(pal::H_INPUT) } else { gpui::transparent_black() })
                .text_size(u(13.5))
                .font_weight(FontWeight::EXTRA_BOLD)
                .text_color(hex(if t.on { pal::H_INPUT } else { pal::H_META }))
                .hover(|s| s.text_color(hex(pal::H_INPUT)))
                .child(t.name.clone());
            if t.dot {
                // 既定から変えた印（.de-pdot: 字の後ろに 7px の橙の点・間 6）
                d = d.child(div().flex_none().ml(u(6.)).mb(u(2.)).size(u(7.)).rounded(u(999.)).bg(hex(PANE_DOT)));
            }
            row = row.child(press(d, &id, DeAct::Pane(t.key.clone()), cx), Some(id));
        }
        row.done()
    }

    /// main_w … 右の欄（① ② の文）の中身の幅（見本の札の数を決める）。
    fn de_body(&mut self, v: &Vm, main_w: f32, cx: &mut Cx) -> Div {
        let wide = v.pane != "data" || v.fields.is_none();
        let mut body = div().relative().flex().flex_1().min_h_0().gap(u(10.)).p(u(10.));
        if !wide {
            let f = self.de_fields(v, cx);
            // カラムの欄と右の境（.de-split: 欄の右の間 10px。上下 10 を空ける）
            let split = self.de_grip(false, cx).absolute().top(u(10.)).bottom(u(10.)).left(u(10. + v.fw)).w(u(10.));
            body = probe::row(body.child(f).child(split), vec![Some(crate::view::dnd::trash_name("de").into()), Some("de-split".into())]);
        }
        let mut main = div()
            .id("de-main")
            .flex()
            .flex_col()
            .size_full()
            .gap(u(10.))
            .overflow_y_scroll()
            .track_scroll(&self.de_scroll)
            .pl(u(MAIN_PL))
            .pr(u(2.));
        let secs = match (v.pane.as_str(), &v.design) {
            ("design", _) if v.board.group.is_some() => {
                let g = v.board.group.clone().unwrap_or_default();
                let foot = self.de_sidefoot((g.left, g.right, g.del), true, cx);
                vec![(None, self.de_board_look(&g, cx)), (None, foot)]
            }
            ("data", _) => self.de_main(v, main_w, cx),
            ("design", Some(d)) => self.de_design(d, v.w - 22. - MAIN_PL, cx).into_iter().map(|d| (None, d)).collect(),
            ("fmt", _) if v.fmt.is_some() => self.de_fmt(v, cx).into_iter().map(|d| (None, d)).collect(),
            _ => vec![(None, div().child(hint(LATER_3)))],
        };
        self.de_secs = secs.iter().map(|x| x.0).collect();
        if std::mem::take(&mut self.de_to_form) {
            if let Some(ix) = self.de_secs.iter().position(|k| *k == Some(2)) {
                self.de_scroll.scroll_to_item(ix);
            }
        }
        for (_, d) in secs {
            main = main.child(d);
        }
        // 次の節に押し上げられた見出しは、右の欄の上の端で切る（前はタブの帯まで白く覆った）
        let pinned = self.de_pinned().and_then(|(k, y)| step_of(v, k).map(|s| (s, y))).map(|(s, y)| {
            let step = de_step(s)
                .id("de-pinned")
                .absolute()
                .top(u(y))
                .left_0()
                .right_0()
                .pt(u(8.))
                .bg(hex(pal::SURFACE))
                // 押下は下へ通さず、ホイールは通す（貼った見出しの上でも欄を送れる。今の画面の sticky と同じ）
                .block_mouse_except_scroll()
                // 評価関数に、下の欄を覆っている所を知らせる（裏に隠れた物を押したことにしない）
                .child(
                    Row::new(div().absolute().top_0().left_0().size_full())
                        .child(div().size_full(), Some(probe::id("de-pinned", None)))
                        .done(),
                );
            div().absolute().top_0().left(u(MAIN_PL)).right(u(2.)).h(u(PINNED + y)).overflow_hidden().child(step)
        });
        // 割る数・基準の数の面は、右の欄の上に重ねる引き出し（今の画面の placePop: 題・やめる・当てる・カラムの欄は覆わない）。
        // 高さは中身まで（今の画面は欄の高さいっぱいで、並びの下が大きく空く）。下の欄は淡い幕で退かせ、面だけを前に見せる
        let mut col = div().relative().flex_1().min_w_0().child(main).children(pinned);
        if let Some(pp) = v.per_pop.as_ref().filter(|_| v.pane == "data") {
            col = col
                .child(div().id("cp-veil").absolute().top_0().left_0().size_full().bg(alpha(pal::SURFACE, 0.72)).occlude())
                .child(self.pc_pop(pp, cx).top_0().left_0().w_full().max_h_full());
        }
        body.child(col)
    }

    /// カラムの欄（.pv-fields.de-fields）。
    fn de_fields(&mut self, v: &Vm, cx: &mut Cx) -> Div {
        let ring = self.fields.ring(&self.fields.de.search);
        // 押す所の印は「⇔ 名前に合わせる」のボタンに（前は見出しの段全体に付けていて、段の真ん中を押すとボタンを外した）
        let cap = Row::new(div().flex().flex_wrap().items_center().gap(u(4.)))
            .child(div().text_size(u(13.)).font_weight(FontWeight::BOLD).child("カラム"), None)
            .child(div().flex_1(), None)
            .child(
                press(
                    div()
                        .flex()
                        .items_center()
                        .h(u(22.))
                        .px(u(8.))
                        .rounded(u(999.))
                        .border_1()
                        .border_color(hex(pal::LINE))
                        .bg(hex(pal::SURFACE))
                        .text_size(u(11.5))
                        .text_color(hex(pal::H_INPUT))
                        .hover(|s| s.border_color(hex(pal::H_INPUT)).bg(hex(pal::INPUT_SOFT)))
                        .child("⇔ 名前に合わせる"),
                    "de-fitcols",
                    DeAct::FitNames,
                    cx,
                ),
                Some(probe::id("de-fitcols", None)),
            )
            .child(
                div().w_full().text_size(u(11.5)).text_color(hex(pal::MUTED)).child(if v.ops.is_some() {
                    "札を押して選びます"
                } else {
                    "札を押すか、右の文へ引きます"
                }),
                None,
            )
            .done();
        let search = div().relative().child(edit_field(&self.fields.de.search, 28., 12.5, ring, false).pr(u(26.)));
        let search = if self.fields.de.search.read(cx).value().is_empty() {
            search.child(div().absolute().left(u(9.)).top(u(5.)).text_size(u(12.5)).text_color(hex(pal::FAINT)).child("カラムを検索"))
        } else {
            // 字があるときだけ、右の端に消す ×（藍の太字。札の × と同じ大きさ）
            let x = div()
                .flex()
                .items_center()
                .justify_center()
                .size(u(20.))
                .rounded(u(999.))
                .text_size(u(14.))
                .font_weight(FontWeight::BOLD)
                .text_color(hex(pal::H_INPUT))
                .hover(|s| s.bg(hex(pal::INPUT_SOFT)));
            search.child(div().absolute().right(u(4.)).top(u(4.)).child(press(x.child("×"), "de-searchx", DeAct::ClearSearch, cx)))
        };
        let mut list = Row::new(div().flex().flex_col().gap(u(4.)).pr(u(2.)));
        match v.fields.as_ref() {
            Some(MFields::Wait) | None => list = list.child(none_line("カラムを読んでいます…"), None),
            Some(MFields::Err(e)) => list = list.child(none_line(e), None),
            Some(MFields::Rows { rows, fx, fx_at, raw_at, hint: h }) => {
                // 計算列の見出し（作る口）は、当たる列が無いときも残す。下に札の使い方（稼働の形）
                for (i, r) in rows.iter().map(Some).chain([None]).enumerate() {
                    if i == *fx_at {
                        if let Some(f) = fx {
                            list = list.child(self.fx_head(f, cx), None);
                        }
                        if !h.is_empty() {
                            list = list.child(hint(h).pt(u(2.)).pb(u(4.)).line_height(gpui::relative(1.5)), None);
                        }
                    }
                    let Some(r) = r else { break };
                    if Some(i) == *raw_at {
                        list = list.child(raw_head(), None);
                    }
                    let f = self.field_row(r, cx);
                    list = list.child(f, Some(probe::id("de-f", Some(&r.key))));
                }
                if rows.is_empty() {
                    list = list.child(none_line("当たるカラムがありません"), None);
                }
            }
        }
        let aside = div()
            .flex()
            .flex_col()
            .flex_none()
            .w(u(v.fw))
            .min_h_0()
            .gap(u(6.))
            .p(u(8.))
            .rounded(u(10.))
            .border_1()
            .border_color(hex(pal::LINE))
            .bg(hex(pal::SURFACE_1));
        Row::new(self.dnd_trash(aside, "de"))
            .child(cap, None)
            .child(search, Some(probe::id("de-search", None)))
            .child(div().id("de-fields").flex_1().min_h_0().overflow_y_scroll().child(list.done()), None)
            .done()
    }

    /// 右の組み立て（① データ・② 数え方・③ 形・④ 置き方）。
    /// 見本から組む（.cp-ex: ② の頭。畳んでいるときは枠つきの「見本を開く ▾」だけ。開くと 4 枚〈狭い所は 2 枚〉の札）。
    /// 開く・畳むは同じ枠のボタンで、印だけ替える（今の画面は「畳む ▴」が下線の字で、開け閉めの形がそろっていない〈採点 2026-12-gpui-g2c-cond〉）。
    fn de_examples(&mut self, x: &mc::Examples, main_w: f32, cx: &mut Cx) -> Div {
        let toggle = div()
            .px(u(10.))
            .py(u(3.))
            .rounded(u(6.))
            .border_1()
            .border_color(hex(pal::LINE))
            .bg(hex(pal::SURFACE))
            .text_size(u(12.))
            .font_weight(FontWeight::BOLD)
            .text_color(hex(pal::INK))
            .hover(|s| s.bg(hex(pal::SURFACE_3)))
            .child(if x.open { "畳む ▴" } else { "見本を開く ▾" });
        let mut head = Row::new(div().flex().flex_wrap().items_center().gap_x(u(10.)).gap_y(u(4.)));
        head = head.child(
            div().flex_none().text_size(u(12.5)).font_weight(FontWeight::EXTRA_BOLD).text_color(hex(pal::INK)).child("見本から組む"),
            None,
        );
        head = head.child(
            div().ml_auto().flex_none().child(press(toggle, "de-extoggle", DeAct::ExToggle, cx)),
            Some(probe::id("de-extoggle", None)),
        );
        let mut bx = div()
            .flex()
            .flex_col()
            .gap(u(6.))
            .px(u(10.))
            .pt(u(7.))
            .pb(u(8.))
            .rounded(u(10.))
            .border_1()
            .border_color(hex(0xc9d3dc))
            .bg(hex(0xfbfcfd))
            .child(head.done());
        if x.open {
            // 説明は見出しの段の下に、箱の幅いっぱいで置く（見出しと同じ段では、畳むボタンの分だけ狭く 3 段に折れた〈採点 2026-12-gpui-g2c-cond の built_2〉）
            bx = bx.child(
                div()
                    .text_size(u(12.))
                    .text_color(hex(0x56616b))
                    .child("設備の実力（直あたり・日あたり・稼働率）。押すと行・値・割る数・並べ方が入ります（あとで自由に直せます）"),
            );
            // 4 枚（組む所の文の欄が 560 以下なら 2 枚。今の画面の @container）
            let per_row = if main_w <= 560. { 2 } else { 4 };
            let mut grid = Row::new(div().flex().flex_col().gap(u(6.)));
            for chunk in x.chips.chunks(per_row) {
                let mut line_r = Row::new(div().flex().gap(u(6.)));
                for e in chunk {
                    let id = probe::id("de-ex", Some(&e.k));
                    let b = div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .flex_basis(gpui::relative(0.))
                        .min_w_0()
                        .gap(u(1.))
                        .px(u(8.))
                        .py(u(5.))
                        .rounded(u(8.))
                        .border_1()
                        .border_color(hex(if e.on { pal::H_INPUT } else { pal::LINE }))
                        .bg(hex(if e.on { pal::INPUT_SOFT } else { pal::SURFACE }))
                        .when(e.on, |d| {
                            d.shadow(vec![gpui::BoxShadow {
                                color: hex(pal::H_INPUT),
                                offset: gpui::point(px(0.), px(0.)),
                                blur_radius: px(0.),
                                spread_radius: px(1.),
                                inset: true,
                            }])
                        })
                        .hover(|s| s.border_color(hex(pal::H_INPUT)))
                        .child(
                            line(format!("{}{}", if e.on { "✓ " } else { "" }, e.name))
                                .text_size(u(12.5))
                                .font_weight(FontWeight::EXTRA_BOLD)
                                .text_color(hex(pal::INK)),
                        )
                        .child(div().text_size(u(11.5)).line_height(u(11.5 * 1.35)).text_color(hex(0x56616b)).child(e.small.clone()));
                    line_r = line_r.child(press(b, &id, DeAct::Ex(e.k.clone()), cx), Some(id));
                }
                // 最後の段が欠けても、札の幅はそろえる（今の画面の grid の 1fr）
                for _ in chunk.len()..per_row {
                    line_r = line_r.child(div().flex_1().flex_basis(gpui::relative(0.)), None);
                }
                grid = grid.child(line_r.done(), None);
            }
            bx = bx.child(grid.done());
        }
        bx
    }

    /// 何の推移を見るか（.lt-purpose: ② の頭の面。5 枚の札・選んだ物の一言・破線の下に区切りと平均線）。
    fn de_lt(&mut self, x: &crate::model::ltkind::LtCtl, cx: &mut Cx) -> Div {
        let head = div()
            .flex()
            .flex_wrap()
            .items_baseline()
            .gap(u(10.))
            .child(div().text_size(u(12.5)).font_weight(FontWeight::EXTRA_BOLD).text_color(hex(pal::INK)).child("何の推移を見るか"))
            .child(div().text_size(u(12.)).text_color(hex(0x56616b)).child("選ぶと値・割る数・形がそろいます"));
        // 札の幅は中の字に合わせ、余りを等しく配る（等幅だと「稼働日あたり」「÷ 換算稼働日」が切れる）。狭ければ折り返す
        let mut cards = Row::new(div().flex().flex_wrap().gap(u(5.)));
        for c in &x.cards {
            let id = probe::id("de-ltkind", Some(&c.key));
            let b = div()
                .flex()
                .flex_col()
                .flex_grow_1()
                .flex_shrink_0()
                .gap(u(2.))
                .py(u(5.))
                .px(u(7.))
                .whitespace_nowrap()
                .rounded(u(8.))
                .border_1()
                .border_color(hex(if c.on { pal::H_INPUT } else { pal::LINE }))
                .bg(hex(if c.on { pal::INPUT_SOFT } else { pal::SURFACE }))
                .hover(|s| s.border_color(hex(pal::H_INPUT)))
                .child(div().text_size(u(12.5)).font_weight(FontWeight::EXTRA_BOLD).text_color(hex(pal::INK)).child(c.name.clone()))
                .child(div().child(c.small.clone()).text_size(u(12.)).font_weight(FontWeight::BOLD).text_color(hex(pal::H_META)));
            cards = cards.child(press(b, &id, DeAct::LtKind(c.key.clone()), cx), Some(id));
        }
        let say = div()
            .flex()
            .flex_wrap()
            .text_size(u(12.))
            .line_height(u(18.))
            .text_color(hex(0x4f5b66))
            .child(x.hint.0.clone())
            .child(x.hint.1.clone());
        let segs = |name: &str, opt: &'static str, list: &[crate::model::ltkind::Card], cx: &mut Cx| {
            let mut r = Row::new(segs_box());
            for (i, c) in list.iter().enumerate() {
                let id = probe::id(name, Some(&c.key));
                r = r.child(press(seg(&c.name, c.on, (i, list.len())), &id, DeAct::LtOpt(opt, c.key.clone()), cx), Some(id));
            }
            r.done()
        };
        let mut span = de_row("区切り", div().items_center()).child(segs("de-ltspan", "span", &x.span, cx), None);
        let avg = de_row("平均線", div().items_center()).child(segs("de-ltavg", "avg", &x.avg, cx), None);
        if let Some(n) = x.fy {
            let pick = div().flex().flex_none().items_center().gap(u(6.)).text_size(u(12.5)).text_color(hex(pal::H_META)).child("始まり");
            span = span.child(pick, None).child(self.de_select("de-ltfy", &format!("{n} 月"), 64., cx), Some(probe::id("de-ltfy", None)));
        }
        div()
            .flex()
            .flex_col()
            .gap(u(6.))
            .px(u(10.))
            .pt(u(7.))
            .pb(u(8.))
            .rounded(u(10.))
            .border_1()
            .border_color(hex(0xc9d3dc))
            .bg(hex(0xf8fafb))
            .child(head)
            .child(cards.done())
            .child(say)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(u(6.))
                    .pt(u(6.))
                    .border_t_1()
                    .border_dashed()
                    .border_color(hex(0xd3dbe3))
                    .child(span.done())
                    .child(avg.done()),
            )
    }

    /// から〜まで は 1 つの組で折り返す（「〜」だけが行の端に残らない）。打つ形（年-月-日）を横に言う
    fn de_range(&self, from: (&Entity<InputState>, &'static str), to: (&Entity<InputState>, &'static str), cx: &mut Cx) -> Div {
        Row::new(div().flex().flex_none().items_center().gap(u(8.)))
            .child(self.de_day(from.0, from.1, cx), Some(probe::id(from.1, None)))
            .child(div().child("〜"), None)
            .child(self.de_day(to.0, to.1, cx), Some(probe::id(to.1, None)))
            .child(hint_small("年-月-日"), None)
            .done()
    }

    /// 日の欄: 打っても、右の端の絵を押して暦から選んでもよい（稼働のガントの日の欄と同じ）。
    /// 開いている暦は、選ぶ欄と同じ置き場（compose.sel）に「cal:欄の名前|見ている月」で持つ
    fn de_day(&self, st: &Entity<InputState>, name: &'static str, cx: &mut Cx) -> Div {
        let head = format!("cal:{name}|");
        let c = self.input.edit.as_ref().and_then(|e| e.compose.as_ref());
        let open = c.and_then(|c| c.sel.as_deref()).filter(|k| k.starts_with(&head)).map(str::to_string);
        let day = whole_day(&st.read(cx).value());
        let today = crate::model::screen::today(&self.input);
        let shown = day.as_deref().unwrap_or(&today).get(..7).unwrap_or("").to_string();
        let id = probe::id("de-cal", Some(name));
        let sch = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(u(22.))
            .rounded(u(5.))
            .when(open.is_some(), |d| d.bg(hex(pal::INPUT_SOFT)))
            .hover(|s| s.bg(hex(pal::INPUT_SOFT)))
            .child(icon(Icon::Sch, 15., hex(pal::H_INPUT)));
        // 押すと開く・開いていれば閉じる（Sel は同じ名前で閉じる）
        let act = DeAct::Sel(open.clone().unwrap_or_else(|| format!("{head}{shown}")));
        let sch = super::dnd::keep_down(press(sch, &id, act, cx));
        let field = Row::new(div().relative().flex_none().w(u(126.)))
            .child(edit_field(st, 30., ROW_FS, self.fields.ring(st), false).pr(u(28.)), None)
            .child(div().absolute().right(u(4.)).top(u(4.)).child(sch), Some(id));
        let Some(key) = open else { return field.done() };
        let ops = &c.map(|c| c.p.clone()).unwrap_or_default();
        let per = if name.starts_with("de-r") { &ops["ops"]["refPeriod"] } else { &ops["period"] };
        // 暦は貼った見出しの上にも重なるので、中の名前は組む所の欄（de-）と分ける
        let cal = mpop::Cal { month: key[head.len()..].to_string(), from: String::new() };
        let [top, grid] = month(
            &mpop::cal_pop(&cal, per, &today),
            |d, k, cx: &mut Cx| match k {
                MonthKey::Step(n) => {
                    let id = probe::id("dc-calm", Some(&n.to_string()));
                    let to = format!("{head}{}", mpop::cal_move(&cal, n).month);
                    (press(d, &id, DeAct::Sel(to), cx), id)
                }
                MonthKey::Day(day) => {
                    let id = probe::id("dc-day", Some(day));
                    (press(d, &id, DeAct::Day(name.to_string(), day.to_string()), cx), id)
                }
            },
            cx,
        );
        let at = probe::id("de-cal", Some(name));
        let body = select_list()
            .w(u(300.))
            .p(u(12.))
            .occlude()
            .text_color(hex(pal::INK))
            .font_weight(FontWeight::NORMAL)
            .id("de-calpop")
            .on_mouse_down_out(cx.listener(move |me: &mut Dashboard, e: &gpui::MouseDownEvent, w, cx| {
                // 絵の上の押下は絵の側（閉じる）に任せる
                let on_box = cx.try_global::<probe::Probes>().and_then(|p| p.0.get(&*at).copied()).is_some_and(|b| b.contains(&e.position));
                if !on_box && me.de_sel_is(&key) {
                    me.de_act(DeAct::Sel(key.clone()), w, cx);
                }
            }))
            .child(top)
            .child(grid);
        field.done().child(div().absolute().left_0().top_full().mt(u(2.)).child(drop_list(30., body, 5)))
    }

    /// ABC の段の線: 段の札 ≦ 数 % × ・「＋ 線」・残りの段。読めない線のわけは段の数のすぐ横（線が多くても見える所）
    fn de_lims(&mut self, mut r: DeRow, l: &opstab::Lims, cx: &mut Cx) -> DeRow {
        use crate::view::abc::rank_badge;
        if let Some((_, why)) = &l.bad {
            let t = div().flex_none().text_size(u(12.5)).font_weight(FontWeight::BOLD).text_color(hex(LIM_BAD.0));
            r = r.child(t.child(format!("⚠ {why}")), None);
        }
        let chip = || {
            div().flex().flex_none().items_center().gap(u(3.)).h(u(30.)).pl(u(4.)).pr(u(2.)).rounded(u(8.)).border_1().text_size(u(12.5))
        };
        let mut d = Row::new(div().flex().flex_wrap().items_center().gap(u(6.)));
        for (i, (b, _)) in l.lines.iter().enumerate() {
            let st = &self.fields.de.lim[i];
            let mut f = edit_field(st, 24., 12.5, self.fields.ring(st), false);
            if l.bad.as_ref().is_some_and(|x| x.0 == i) {
                f = f.border_color(hex(LIM_BAD.1)).bg(hex(LIM_BAD.2)).shadow(ring_shadow(LIM_BAD.3));
            }
            let mut c = Row::new(chip().border_color(hex(pal::LINE)).bg(hex(pal::SURFACE)))
                .child(rank_badge(b), None)
                .child(div().text_size(u(11.)).child("≦"), None)
                .child(div().w(u(56.)).child(f), Some(probe::id("de-lim", Some(&i.to_string()))))
                .child("%", None);
            if l.lines.len() > 1 {
                let id = probe::id("de-limx", Some(&i.to_string()));
                let x = div().flex().items_center().justify_center().w(u(16.)).h(u(22.)).rounded(u(5.)).text_size(u(14.));
                let x = x.text_color(hex(0x5b6872)).hover(|s| s.bg(hex(0xe9edf1)).text_color(hex(pal::INK))).child("×");
                c = c.child(press(x, &id, DeAct::LimX(i), cx), Some(id));
            }
            d = d.child(c.done(), None);
        }
        if l.add {
            let b = div().flex().items_center().h(u(26.)).px(u(10.)).rounded(u(8.)).border_1().border_dashed().border_color(hex(0x8aa0b6));
            let b = b.bg(hex(pal::SURFACE)).text_size(u(12.5)).text_color(hex(NOTE)).hover(|s| s.bg(hex(0xeef3f8))).child("＋ 線");
            d = d.child(press(b, "de-limadd", DeAct::LimAdd, cx), Some("de-limadd".into()));
        }
        let rest = chip().border_dashed().border_color(hex(pal::LINE)).pr(u(4.));
        let word = div().text_size(u(12.)).text_color(hex(pal::MUTED)).child("残りが");
        r.child(d.child(rest.child(word).child(rank_badge(&l.rest)), None).done().w_full(), None)
    }

    /// 稼働の組み方（.de-ops: 作業の区間の列・色分け・棒の字と、稼働率の決まり）。tail … 期間・条件・連動の下に出す分
    fn de_ops(&mut self, o: &opstab::Ops, tail: bool, cx: &mut Cx) -> Div {
        use opstab::Ctl;
        let mut col = div().flex().flex_col().gap(u(8.));
        let at = o.split.unwrap_or(o.rows.len());
        for (label, xs) in if tail { &o.rows[at..] } else { &o.rows[..at] } {
            let mut r = de_row(label, div().items_center()).line(LabelLine::First);
            if label.chars().count() > 4 {
                r = r.wide();
            }
            for x in xs {
                r = match x {
                    Ctl::Sel(n, t) => r.child(self.de_select(n, t, 0., cx), Some(probe::id(n, None))),
                    Ctl::Word(t) => r.child(div().flex_none().text_size(u(12.5)).text_color(hex(pal::H_META)).child(*t), None),
                    Ctl::Hint(t) => r.child(hint(t), None),
                    // 選ぶまで図が出ないので、琥珀の枠で促す（.is-need）
                    Ctl::Need(n, t) => r.child(
                        self.de_select(n, t, 0., cx).border_color(hex(NEED.0)).shadow(ring_shadow(NEED.1)),
                        Some(probe::id(n, None)),
                    ),
                    Ctl::Segs(n, list) => r.child(ops_segs(n, list, cx), None),
                    Ctl::Chips(n, xs) => cls_chips(r, n, xs, cx),
                    Ctl::Auto(t) => {
                        let d = pv_chip(PV_ROW).opacity(0.75).gap(u(6.)).child(line(t.clone()));
                        r.child(d.child(div().text_size(u(11.)).font_weight(FontWeight::NORMAL).child("自動")), None)
                    }
                    Ctl::Warn(t) => {
                        let t = hint(t).w_full().text_color(hex(pal::WARN_INK)).font_weight(FontWeight::BOLD);
                        r.child(t, None)
                    }
                    Ctl::Note(t) => {
                        let t = div().flex_none().text_size(u(12.5)).font_weight(FontWeight::BOLD).text_color(hex(NOTE)).child(t.clone());
                        r.child(t, None)
                    }
                    Ctl::Lims(l) => self.de_lims(r, l, cx),
                    Ctl::Checks(xs) => {
                        let mut d = Row::new(div().flex().flex_wrap().gap_x(u(12.)).gap_y(u(4.)).py(u(6.)));
                        for (k, t, on) in xs {
                            let id = probe::id("de-ohide", Some(k));
                            d = d.child(press(check_label(*on, t), &id, DeAct::OpsItem(k), cx), Some(id));
                        }
                        r.child(d.done().w_full(), None)
                    }
                    Ctl::PeriodN(unit) => {
                        let st = &self.fields.de.rn;
                        let f = edit_field(st, 30., ROW_FS, self.fields.ring(st), false);
                        r.child(div().w(u(64.)).child(f), Some(probe::id("de-rn", None)))
                            .child(div().text_color(hex(pal::H_META)).child(unit.clone()), None)
                    }
                    Ctl::PeriodRange => {
                        let fd = &self.fields.de;
                        r.child(self.de_range((&fd.rfrom, "de-rfrom"), (&fd.rto, "de-rto"), cx), None)
                    }
                };
            }
            if o.parts.contains(label) {
                col = col.child(div().h(u(1.)).my(u(2.)).bg(hex(pal::LINE)));
            }
            col = col.child(r.done());
        }
        if !tail && o.split.is_some() {
            return col;
        }
        // 式の途中で折れないよう、文ごとに行を分ける
        let lines = o.hint.split_inclusive('。').fold(vec![String::new()], |mut v, t| {
            let last = v.last_mut().expect("1 つは入れてある");
            last.push_str(t);
            if last.matches('（').count() == last.matches('）').count() {
                v.push(String::new());
            }
            v
        });
        let lines = lines.into_iter().filter(|t| !t.is_empty()).map(|t| hint(&t).line_height(gpui::relative(1.5)));
        col.child(div().flex().flex_col().children(lines))
    }

    /// 右の欄の中身を節ごとの塊（見出しの節の番号と中身）で返す。塊ごとに送りの位置が分かり、いまいる節の見出しを上に貼れる（de_pinned）。
    fn de_main(&mut self, v: &Vm, main_w: f32, cx: &mut Cx) -> Vec<(Option<usize>, Div)> {
        let sec = |k: usize| div().flex().flex_col().gap(u(10.)).children(step_of(v, k).map(de_step));
        let mut out = Vec::new();
        // 合わせた表の「表全体」: 形・行・並び・行の札
        if let Some(w) = &v.board.whole {
            return vec![(None, self.de_board(v, w, main_w, cx))];
        }
        let mut m = sec(0);
        if !v.later.is_empty() {
            // 稼働の形・長期推移は組み方が後の段（G2c-4）でも、③ 形でほかの形へ戻れる
            out.push((Some(0), m.child(hint(&v.later))));
            if let Some(x) = &v.vis {
                out.push((Some(2), sec(2).child(self.de_vis(x, cx))));
            }
            return out;
        }
        // ① データ
        if !v.link.modes.is_empty() {
            m = m.child(self.de_linkpick(&v.link.modes, cx));
        }
        // 合わせたデータの「全体」: ① 合わせ方（計算する組みは データと計算）と ② 形だけ
        if let Some(w) = &v.link.whole {
            out.push((Some(0), m.child(self.de_whole(w, v.w - 22. - MAIN_PL, cx))));
            if let Some(x) = &v.vis {
                out.push((Some(2), sec(2).child(self.de_vis(x, cx))));
            }
            return out;
        }
        if let Some(x) = &v.link.side {
            m = m.child(self.de_side(x, cx));
        }
        let src_name = v.sources.iter().find(|x| x.0 == v.source).map(|x| x.1.clone()).unwrap_or_default();
        let mut data =
            de_row("データ", div().items_center()).child(self.de_select("de-src", &src_name, 128., cx), Some(probe::id("de-src", None)));
        if let Some(b) = &v.basis {
            data = data.child(self.de_select("de-basis", b, 96., cx), Some(probe::id("de-basis", None)));
        }
        m = m.child(data.done());
        // ① の従の段: 設備（選ぶ・並び・出し方）
        if let Some(eq) = self.de_equip(&v.equip, main_w, cx) {
            m = m.child(eq);
        }
        // ② 数え方
        out.push((Some(0), m));
        m = sec(1);
        if let Some(x) = &v.lt {
            m = m.child(self.de_lt(x, cx));
        }
        if let Some(x) = &v.examples {
            m = m.child(self.de_examples(x, main_w, cx));
        }
        if let Some(s) = &v.sent {
            m = m.child(self.de_sent(s, cx));
        }
        if let Some(o) = &v.ops {
            m = m.child(self.de_ops(o, false, cx));
        }
        // 値の計算の段（値があるとき。今の画面と同じく文のすぐ下・期間の上。文の値の並びと同じ）
        if let Some(b) = &v.band {
            let open = v.per_pop.as_ref().map(|p| p.at);
            m = m.child(self.pc_band(b, open, cx));
        }
        if let Some(pr) = &v.period {
            m = m.child(self.de_period(pr, cx));
        }
        m = m.child(self.de_cond(v, cx));
        if let Some((k, _)) = &v.sort {
            let name = mc::SORTS.iter().find(|x| x.0 == k).map(|x| x.1).unwrap_or("");
            let ring = self.fields.ring(&self.fields.de.top);
            let top = div()
                .flex()
                .items_center()
                .gap(u(4.))
                .text_size(u(12.5))
                .text_color(hex(pal::H_META))
                .child("上位")
                .child(div().w(u(64.)).child(edit_field(&self.fields.de.top, 30., ROW_FS, ring, false)));
            m = m.child(
                de_row("並べ方", div().items_center())
                    .child(self.de_select("de-sort", name, 220., cx), Some(probe::id("de-sort", None)))
                    .child(top, Some(probe::id("de-top", None)))
                    .child(hint_small("0＝入るだけ"), None)
                    .done(),
            );
        }
        if let Some(on) = v.slice {
            m = m.child(self.de_slice_row(on, cx));
        }
        if let Some(o) = v.ops.as_ref().filter(|o| o.split.is_some()) {
            m = m.child(self.de_ops(o, true, cx));
        }
        // ③ 形・④ 置き方（数字のパネルのとき。model::kpilay::klay）
        out.push((Some(1), m));
        if let Some(x) = &v.vis {
            out.push((Some(2), sec(2).child(self.de_vis(x, cx))));
        }
        if let Some(x) = &v.link.side {
            out.push((None, self.de_sidefoot((x.left, x.right, x.del), false, cx)));
        }
        if let Some(g) = &v.board.group {
            out.push((None, self.de_sidefoot((g.left, g.right, g.del), true, cx)));
        }
        if let Some(k) = &v.klay {
            out.push((Some(3), sec(3).child(self.de_klay(k, cx))));
        }
        out
    }

    /// 連動の行（スライサーに従うか）。
    pub(super) fn de_slice_row(&self, on: bool, cx: &mut Cx) -> Div {
        de_row("連動", div().items_center())
            .child(
                press(check_label(on, "ダッシュボードのスライサーに従う"), "de-slice", DeAct::Slice(!on), cx),
                Some(probe::id("de-slice", None)),
            )
            .done()
    }

    /// 上に貼る見出し（今の画面の .de-pane .de-step の sticky: 節の頭が面の上より上へ送られ、節の終わりがまだ見えている間。
    /// 次の節が来ると押し上げられる）。返す物は節の番号と、貼る見出しの上端（0 か、押し上げられた負の値）。前に並べた位置で決める
    fn de_pinned(&self) -> Option<(usize, f32)> {
        let top = f32::from(self.de_scroll.bounds().top());
        let dy = f32::from(self.de_scroll.offset().y);
        self.de_secs.iter().enumerate().find_map(|(i, k)| {
            let k = (*k)?;
            let b = self.de_scroll.bounds_for_item(i)?;
            let (t, btm) = (f32::from(b.top()) + dy - top, f32::from(b.bottom()) + dy - top);
            (t < 0. && btm > 0.).then_some((k, (btm - PINNED).min(0.)))
        })
    }

    /// ③ 形（今の画面の visualsHtml: 1 段目にいまの形と「すべての形（N）…」、2 段目に向く形、開くと目的ごとの全部の形）。
    pub(super) fn de_vis(&mut self, x: &crate::model::visual::Vis, cx: &mut Cx) -> Div {
        let chip = |f: &crate::model::visual::Form, name: &str, cx: &mut Cx| {
            let (bg, line_c, ink, ico) = if f.on {
                (pal::H_INPUT, pal::H_INPUT, pal::ON_FILL, pal::ON_FILL)
            } else {
                (pal::SURFACE, pal::LINE, pal::INK, pal::H_INPUT)
            };
            let b = div()
                .flex()
                .flex_none()
                .items_center()
                .gap(u(5.))
                .h(u(32.))
                .px(u(8.))
                .rounded(u(8.))
                .border_1()
                .border_color(hex(line_c))
                .bg(hex(bg))
                .text_size(u(12.5))
                .font_weight(FontWeight::BOLD)
                .text_color(hex(ink))
                .whitespace_nowrap()
                .hover(move |st| st.border_color(hex(pal::H_INPUT)))
                .child(path_icon(crate::model::visual::icon(&f.k), 17., hex(ico)))
                .child(bar_name(&f.n, ink));
            let id = probe::id(name, Some(&f.k));
            (press(b, &id, DeAct::Vis(f.k.clone()), cx), id)
        };
        let mut col = div().flex().flex_col().gap(u(6.));
        let mut top = Row::new(div().flex().flex_wrap().items_center().gap(u(4.)));
        if let Some(c) = &x.cur {
            let (b, id) = chip(c, "de-vis", cx);
            top = top.child(b, Some(id));
        }
        // 合わせた表: 向く形は無く、いまの形の一言を添える
        let word = match (x.open, x.hint) {
            (true, _) => "閉じる".to_string(),
            (_, "") => format!("すべての形（{}）…", x.all),
            _ => "形を変える…".to_string(),
        };
        top = top.child(press(ghost_btn(word).ml(u(8.)), "de-formmore", DeAct::FormMore, cx), Some(probe::id("de-formmore", None)));
        if !x.hint.is_empty() {
            top = top.child(hint(x.hint).ml(u(4.)), None);
        }
        col = col.child(top.done());
        if !x.fit.is_empty() {
            let mut fit = Row::new(div().flex().flex_wrap().items_center().gap(u(4.)));
            fit = fit.child(div().flex_none().mr(u(2.)).text_size(u(12.)).text_color(hex(pal::MUTED)).child("向く形"), None);
            for f in &x.fit {
                let (b, id) = chip(f, "de-vis", cx);
                fit = fit.child(b, Some(id));
            }
            col = col.child(fit.done());
        }
        if x.open {
            let mut grid = div().flex().flex_col().gap(u(5.));
            for (g, fs_) in &x.grid {
                let mut items = Row::new(div().flex().flex_wrap().flex_1().min_w_0().gap(u(4.)));
                for f in fs_ {
                    // 上の段にもある形は名前を分ける（同じ名前の札が 2 つあると、どちらを押しても効かなかった）
                    let twice = x.cur.iter().chain(&x.fit).any(|o| o.k == f.k);
                    let (b, id) = chip(f, if twice { "de-visg" } else { "de-vis" }, cx);
                    items = items.child(b, Some(id));
                }
                grid = grid.child(
                    div()
                        .flex()
                        .items_start()
                        .gap(u(6.))
                        .child(
                            div()
                                .flex_none()
                                .w(u(86.))
                                .pt(u(7.))
                                .text_size(u(12.))
                                .font_weight(FontWeight::EXTRA_BOLD)
                                .text_color(hex(pal::H_META))
                                .whitespace_nowrap()
                                .child(g.clone()),
                        )
                        .child(items.done()),
                );
            }
            col = col.child(grid);
        }
        col
    }

    /// ② の文（.pv-sent.de-sent）。
    fn de_sent(&mut self, s: &mc::Sent, cx: &mut Cx) -> Div {
        let mut row1 = Row::new(div().flex().flex_wrap().items_center().gap(u(6.)));
        let words =
            |t: &str| div().flex_none().font_weight(FontWeight::BOLD).text_color(hex(pal::H_META)).whitespace_nowrap().child(t.to_string());
        if s.kpi {
            row1 = row1.child(words("全体の"), None);
        } else {
            let rs = Some(crate::view::dnd::slot_name("de", Role::Rows).into());
            row1 = row1
                .child(
                    if s.group { fixed_row(s) } else { self.dim_slot("rows", &s.rows, "左の札の［行］", cx) },
                    (!s.group).then_some(rs).flatten(),
                )
                .child(words(if s.side { "ごとの" } else { "ごとに、" }), None);
            let sw = div()
                .flex()
                .items_center()
                .gap(u(3.))
                .h(u(26.))
                .px(u(8.))
                .rounded(u(7.))
                .border_1()
                .border_color(hex(pal::LINE))
                .bg(hex(pal::SURFACE))
                .text_size(u(12.))
                .font_weight(FontWeight::BOLD)
                .child(div().text_size(u(14.)).text_color(hex(PV_COL)).child("⇄"))
                .child("入れ替え");
            row1 = if s.side || s.group {
                row1
            } else if s.swap {
                row1.child(
                    press(sw.hover(|x| x.border_color(hex(PV_COL)).bg(hex(0xeef1fb))), "de-swap", DeAct::Swap, cx),
                    Some(probe::id("de-swap", None)),
                )
            } else {
                row1.child(sw.opacity(0.45), None)
            };
            let cs = Some(crate::view::dnd::slot_name("de", Role::Cols).into());
            if !s.side {
                row1 = row1.child(self.dim_slot("cols", &s.cols, "＋ 列", cx), cs).child(words("別の"), None);
            }
        }
        let mut vals = Row::new(self.dnd_slot(slot(), "de", Role::Vals));
        if s.vals.is_empty() {
            vals = vals.child(ph("ロット数"), None);
        }
        for (i, m) in s.vals.iter().map(|m| (m.i, m)) {
            vals = vals.child(self.val_chip(i, m, !s.side && !s.group, cx), Some(crate::view::dnd::chip_name("de", Role::Vals, i).into()));
        }
        if s.add_base {
            let b = div()
                .flex()
                .items_center()
                .h(u(28.))
                .px(u(10.))
                .rounded(u(7.))
                .border_1()
                .border_color(hex(pal::LINE))
                .bg(hex(pal::SURFACE))
                .text_size(u(12.5))
                .font_weight(FontWeight::BOLD)
                .hover(|x| x.border_color(hex(pal::H_INPUT)).text_color(hex(pal::H_INPUT)))
                .child("＋ 基準の数を値に ▾");
            let b = if self.pc_back == Some(None) { super::pcalc::focus_ring(b) } else { b };
            vals = vals.child(press(b, "de-addbase", DeAct::Pc(super::pcalc::PcAct::AddBase), cx), Some(probe::id("de-addbase", None)));
        }
        let vs = Some(crate::view::dnd::slot_name("de", Role::Vals).into());
        let row2 = Row::new(div().flex().flex_wrap().items_center().gap(u(6.)))
            .child(vals.done(), vs)
            .child(words(if s.side { "を合わせる" } else { "を出す" }), None);
        let mut sent = div()
            .flex()
            .flex_col()
            .gap(u(6.))
            .py(u(6.))
            .px(u(8.))
            .rounded(u(10.))
            .border_1()
            // ② の文は組む所の主（最初に読む所）: 藍の淡い地と枠と小さな影で、カラムの欄・① より一段前に出す
            .border_color(hex(0xb9c9dc))
            .bg(hex(0xf4f7fc))
            .shadow(crate::widgets::shadow_sm())
            .text_size(u(13.5));
        // 数字は 1 段（全体の［値］を出す）。行のある文は「別の」で折り、値の段を 2 段目に（.de-sent:has(rows)::after）
        sent = if s.kpi {
            let mut r = row1;
            r = r.child(row2.done(), None);
            sent.child(r.done())
        } else {
            sent.child(row1.done()).child(row2.done())
        };
        if let Some((t, on)) = &s.sub {
            sent = sent.child(
                Row::new(div().flex().pl(u(12.)).pt(u(2.)))
                    .child(press(pill_check(*on, t), "de-sub", DeAct::Sub(!*on), cx), Some(probe::id("de-sub", None)))
                    .done(),
            );
        }
        sent
    }

    fn dim_slot(&mut self, role: &str, chips: &[mc::Chip], ph_text: &str, cx: &mut Cx) -> Div {
        let r = Role::from_key(role).unwrap_or(Role::Rows);
        let mut d = Row::new(self.dnd_slot(slot(), "de", r));
        if chips.is_empty() {
            d = d.child(ph(ph_text), None);
        }
        let bg = if role == "rows" { PV_ROW } else { PV_COL };
        for (i, c) in chips.iter().enumerate() {
            let mut ch = self.dnd_chip(pv_chip(bg), ("de", r, i), &c.name, bg, cx).child(div().child(line(c.name.clone())), None);
            if let Some(p) = &c.part {
                let name = format!("de-part={role}:{i}");
                ch = ch.child(self.chip_sel(&name, p, cx), Some(name.clone().into()));
            }
            let x = format!("de-x={role}:{i}");
            ch = ch.child(chip_x(&x, DeAct::X(role.into(), i), cx), Some(x.clone().into()));
            d = d.child(ch.done(), Some(crate::view::dnd::chip_name("de", r, i).into()));
        }
        d.done()
    }

    fn val_chip(&mut self, i: usize, m: &mc::VChip, can_x: bool, cx: &mut Cx) -> Div {
        // p%点・Cpk の欄がある札は幅の上限を広げる（280 のままだと欄が札の外へはみ出し、行が折り返さない。今の画面は札が縮んで名前が消える）
        let wide = if m.par.is_empty() { 280. } else { 520. };
        let bg = if m.base { 0x5c6b78 } else { PV_VAL };
        let ch = pv_chip(bg).max_w(u(wide));
        // 合わせるデータの値は 1 つに決まっている: つまむ印も × も出さない（can_x が偽）
        let ch = if can_x { self.dnd_chip(ch, ("de", Role::Vals, i), &m.name, bg, cx) } else { Row::new(ch) };
        let mut ch = ch.child(div().child(line(m.name.clone())), None);
        if let Some(a) = &m.agg {
            let name = format!("de-agg={i}");
            ch = ch.child(self.chip_sel(&name, a, cx), Some(name.clone().into()));
        }
        for (el, id) in super::pcalc::par_fields(self, i, &m.par) {
            ch = ch.child(super::dnd::keep_down(div().child(el)), Some(id));
        }
        let name = format!("de-show={i}");
        ch = ch.child(self.chip_sel(&name, &m.show, cx), Some(name.clone().into()));
        if !can_x {
            return ch.done();
        }
        let x = format!("de-mx={i}");
        ch.child(chip_x(&x, DeAct::Mx(i), cx), Some(x.clone().into())).done()
    }

    /// 期間の行（.de-row: 種類・数・日付で決めるのから〜まで・絞る日付の列）。
    fn de_period(&mut self, pr: &mc::Period, cx: &mut Cx) -> Div {
        let mut r = de_row("期間", div().flex_wrap().items_center())
            .line(LabelLine::First)
            .child(self.de_select("de-pkind", &pr.name, 220., cx), Some(probe::id("de-pkind", None)));
        if let Some((_, unit)) = &pr.n {
            let ring = self.fields.ring(&self.fields.de.pn);
            r = r
                .child(div().w(u(64.)).child(edit_field(&self.fields.de.pn, 30., ROW_FS, ring, false)), Some(probe::id("de-pn", None)))
                .child(div().text_color(hex(pal::H_META)).child(unit.clone()), None);
        }
        if pr.range.is_some() {
            let fd = &self.fields.de;
            r = r.child(self.de_range((&fd.from, "de-pfrom"), (&fd.to, "de-pto"), cx), None);
        }
        if let Some((cur, list)) = &pr.col {
            let name = list.iter().find(|x| &x.0 == cur).map(|x| x.1.clone()).unwrap_or_else(|| mc::NO_DATE_COL.into());
            r = r.child(self.de_select("de-pcol", &name, 180., cx), Some(probe::id("de-pcol", None)));
            if list.is_empty() {
                // 選べない訳を言う（選ぶ欄だけでは、なぜ空なのかを推し量らせる）
                r = r.child(hint_small("このデータには日付の列が無いので、期間では絞れません"), None);
            }
        }
        r.done()
    }

    /// 条件の行（列ごとの札と、列を選んで足す欄。条件の面は次の段）。
    fn de_cond(&mut self, v: &Vm, cx: &mut Cx) -> Div {
        let mut col = Row::new(div().flex().flex_col().flex_1().min_w_0().gap(u(6.)));
        if v.conds.is_empty() {
            col = col.child(hint_small("すべての行を数えます"), None);
        } else {
            let mut chips = Row::new(div().flex().flex_wrap().gap(u(4.)));
            for (c, t) in &v.conds {
                let e = probe::id("de-fedit", Some(c));
                let x = probe::id("de-fdel", Some(c));
                // 札の本体を押すと直す（.df-chipb: 340 まで・はみ出しは …）・× で外す
                let body = div()
                    .flex()
                    .items_center()
                    .gap(u(6.))
                    .min_w_0()
                    .max_w(u(340.))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .child(div().flex_none().font_weight(FontWeight::BOLD).text_color(hex(pal::H_INPUT)).child(c.clone()))
                    .child(line(t.trim_start().to_string()).text_color(hex(pal::INK)))
                    // 押すと直せる印（組む所の選ぶ札と同じ ▾。今の画面は × だけで、本体を押せると分からない〈採点 2026-12-gpui-g2c-cond〉）
                    .child(div().flex_none().text_size(u(10.)).text_color(hex(pal::H_INPUT)).child("▾"));
                let del =
                    div().flex().items_center().justify_center().size(u(20.)).rounded(u(999.)).hover(|s| s.bg(hex(0xd5e2ef))).child("×");
                let ch = Row::new(
                    div()
                        .flex()
                        .items_center()
                        .gap(u(6.))
                        .max_w_full()
                        .pl(u(9.))
                        .pr(u(2.))
                        .py(u(2.))
                        .rounded(u(999.))
                        .border_1()
                        .border_color(hex(0xc7d5e6))
                        .bg(hex(pal::INPUT_SOFT))
                        .text_size(u(12.5)),
                )
                .child(press(body, &e, DeAct::FEdit(c.clone()), cx), Some(e.clone()))
                .child(press(del, &x, DeAct::FDel(c.clone()), cx), Some(x.clone()))
                .done();
                chips = chips.child(ch, None);
            }
            col = col.child(chips.done(), None);
        }
        // 列を選んで条件を足す（.de-fpick: 320 まで。選ぶと値で絞る面が開き、欄はいつも案内の字に戻る）
        let pick = self.de_select("de-fpick", "＋ 列を選んで条件を足す…", 318., cx);
        col = col.child(pick, Some(probe::id("de-fpick", None)));
        de_row("条件", div().items_start()).line(LabelLine::Top).child(col.done(), None).done()
    }

    /// 組む所の選ぶ欄（.de-row select: 高さ 30・琥珀の枠と地・字 13）。開いていれば、すぐ下に選びの並びを浮かべる。
    pub(super) fn de_select(&mut self, name: &str, label: &str, w: f32, cx: &mut Cx) -> Stateful<Div> {
        let open = self.de_sel_is(name);
        // 今の画面の select と同じく、いちばん長い選びまで広がる（w は下限）
        let fit = self.de_sel_w.get(name).copied().unwrap_or(0.);
        // 縮まない（今の画面の select は中身の幅より縮まない。同じ行の長い添え書きに押されて幅 0 に潰れないように。段 G2c-4a）
        let mut d = crate::widgets::select_box(label.to_string(), open)
            .relative()
            .flex_none()
            .w(u(w.max(fit)))
            .border_color(hex(if open { pal::H_XFER } else { pal::EDIT_LINE }))
            .bg(hex(pal::EDIT_FIELD));
        if open {
            if let Some(l) = self.de_pick_list(name, 30., cx) {
                d = d.child(div().absolute().left_0().top_full().mt(u(2.)).child(l));
            }
        }
        super::dnd::keep_down(press(d, name, DeAct::Sel(name.to_string()), cx))
    }

    /// 札の中の白い小さな選ぶ欄（.pv-chip select: 高さ 20・白・角 5・字 11.5 太字）。
    fn chip_sel(&mut self, name: &str, label: &str, cx: &mut Cx) -> Stateful<Div> {
        let open = self.de_sel_is(name);
        let mut d = div()
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .gap(u(3.))
            .h(u(20.))
            .px(u(4.))
            .rounded(u(5.))
            .bg(alpha(0xffffff, 0.92))
            .text_size(u(11.5))
            .font_weight(FontWeight::BOLD)
            .text_color(hex(if name.starts_with("de-show") { pal::H_META } else { pal::INK }))
            .max_w(u(7.5 * 11.5 + 16.))
            .child(line(label.to_string()))
            .child(div().flex_none().text_size(u(9.)).text_color(hex(pal::MUTED)).child(if open { "▴" } else { "▾" }));
        if open {
            if let Some(l) = self.de_pick_list(name, 20., cx) {
                d = d.child(div().absolute().left_0().top_full().mt(u(2.)).child(l));
            }
        }
        super::dnd::keep_down(press(d, name, DeAct::Sel(name.to_string()), cx))
    }

    fn de_sel_is(&self, name: &str) -> bool {
        self.input.edit.as_ref().and_then(|e| e.compose.as_ref()).and_then(|c| c.sel.as_deref()) == Some(name)
    }

    /// 開いている選ぶ欄の選びの並び（押す名前は「opt:欄の名前|値」）。
    fn de_pick_list(&mut self, name: &str, h: f32, cx: &mut Cx) -> Option<AnyElement> {
        let srcs = sources(self);
        let c = self.input.edit.as_ref()?.compose.as_ref()?;
        let ans = self.input.answers.get(&c.id).and_then(|a| a.as_ref().ok());
        let (list, cur) = mc::opts(c, name, &srcs, ans);
        if list.is_empty() {
            return None;
        }
        let mut rows = Row::new(div().flex().flex_col());
        let mut group: Option<String> = None;
        for (k, n, off, g) in &list {
            if g.is_some() && *g != group {
                group = g.clone();
                rows = rows.child(select_group(g.clone().unwrap_or_default()), None);
            }
            let id = format!("opt:{name}|{k}");
            let o = select_opt(n.clone(), *k == cur);
            if *off {
                rows = rows.child(o.opacity(0.45), None);
            } else {
                rows = rows.child(press(o, &id, DeAct::Pick(name.to_string(), k.clone()), cx), Some(id.into()));
            }
        }
        let key = name.to_string();
        let body = select_list()
            .id("de-pick")
            .min_w(u(160.))
            .max_h(u(320.))
            .overflow_y_scroll()
            .occlude()
            .text_color(hex(pal::INK))
            .font_weight(FontWeight::NORMAL)
            .on_mouse_down_out(cx.listener(move |me: &mut Dashboard, e: &gpui::MouseDownEvent, w, cx| {
                // 欄の上の押下は欄の側（開く／閉じる）に任せる
                let on_box = cx.try_global::<probe::Probes>().and_then(|p| p.0.get(&key).copied()).is_some_and(|b| b.contains(&e.position));
                if !on_box && me.de_sel_is(&key) {
                    me.de_act(DeAct::Sel(key.clone()), w, cx);
                }
            }))
            .child(rows.done());
        Some(drop_list(h, body, 5))
    }
}

/// 品種の列がまだ無いときの枠と影・段の数の字・読めない線（字・枠・地・影）
const NEED: (u32, u32) = (0xb5822a, 0xf6e7c8);
const NOTE: u32 = 0x1f3f60;
const LIM_BAD: (u32, u32, u32, u32) = (0xa5372c, 0xc9564a, 0xfdf1ef, 0xf3c9c3);

/// 欄の外の 2px の縁
fn ring_shadow(c: u32) -> Vec<gpui::BoxShadow> {
    let o = gpui::point(gpui::px(0.), gpui::px(0.));
    vec![gpui::BoxShadow { color: hex(c), offset: o, blur_radius: gpui::px(0.), spread_radius: u(2.), inset: false }]
}

/// 日付の字が 年-月-日 まで打ててあれば、- でつないだ形
fn whole_day(v: &str) -> Option<String> {
    let d = v.replace('/', "-");
    (d.len() == 10 && d.split('-').map(str::len).eq([4, 2, 2])).then_some(d)
}

/// 稼働の組み方の選びの札
fn ops_segs(name: &'static str, list: &[opstab::Seg], cx: &mut Cx) -> Div {
    let mut row = Row::new(segs_box());
    for (i, (k, t, on)) in list.iter().enumerate() {
        let id = probe::id(name, Some(k));
        row = row.child(press(seg(t, *on, (i, list.len())).whitespace_nowrap(), &id, DeAct::OpsSeg(name, k), cx), Some(id));
    }
    row.done()
}

/// 品種・キーの列の札（緑の丸い札。2 つ目からは ← で前へ。札の間の × は組み合わせの印）
fn cls_chips(mut r: DeRow, name: &str, xs: &[String], cx: &mut Cx) -> DeRow {
    for (i, c) in xs.iter().enumerate() {
        let mut ch = Row::new(pv_chip(PV_ROW)).child(div().child(line(c.clone())), None);
        if i > 0 {
            let id = probe::id(&format!("{name}l"), Some(&i.to_string()));
            let b = div().flex().flex_none().items_center().justify_center().size(u(20.)).rounded(u(999.)).text_size(u(12.));
            let b = b.hover(|s| s.bg(alpha(0xffffff, 0.25))).child("←");
            ch = ch.child(press(b, &id, DeAct::Cls(i, true), cx), Some(id));
        }
        let id = probe::id(&format!("{name}x"), Some(&i.to_string()));
        ch = ch.child(chip_x(&id, DeAct::Cls(i, false), cx), Some(id));
        r = r.child(ch.done(), None);
        if i + 1 < xs.len() {
            r = r.child(div().text_size(u(12.)).font_weight(FontWeight::BOLD).text_color(hex(pal::MUTED)).child("×"), None);
        }
    }
    r
}

pub(super) fn press(d: Div, id: &str, a: DeAct, cx: &mut Cx) -> Stateful<Div> {
    d.id(SharedString::from(id.to_string()))
        .cursor_pointer()
        .on_click(cx.listener(move |me: &mut Dashboard, _: &gpui::ClickEvent, w: &mut Window, cx| me.de_act(a.clone(), w, cx)))
}

/// 言葉の段（.de-row: 左に名前〈.de-l: 幅 52・12.5 太字〉・中は横に並べる。間 8）。
/// 名前の後に足す子に名前（probe）を付けるので、名前の札も Row の子として足す（Row は子の無い Div から作る）。
/// 組む所の 1 行（.de-row: 左に見出しの列〈幅 52〉・右に値の列）。値の列 d は子の無い Div（並びの揃えは呼ぶ側が付ける）。
/// 値の列が折り返しても、2 段目は見出しの列ではなく値の列の左端から始まる（見出しと値を別の箱にする）。
/// 名前の列と値の列の 1 行（.de-row: flex・gap 8・flex-wrap: wrap。値の列は入らない子を次の段へ送る。添え書きは送った段でも入らなければ
/// その中で折り返す〈hint の min_w_0〉。前は折り返さず、長い添え書きが同じ段の選ぶ欄を幅 0 に潰していた: 段 G2c-4a の採点）。
pub(super) fn de_row(label: &str, d: Div) -> DeRow {
    DeRow { label: label.to_string(), row: Row::new(d.flex().flex_wrap().gap(u(8.))), line: LabelLine::Center, sub: false, wide: false }
}

/// 見出しをどの高さに置くか。
pub(super) enum LabelLine {
    /// 1 段の行の真ん中
    Center,
    /// 1 段目の選ぶ欄（高さ 30）の真ん中（値の列が折り返す行）
    First,
    /// 値の列の上の端（条件: 1 段目が小さな字）
    Top,
}

pub(super) struct DeRow {
    label: String,
    row: Row,
    line: LabelLine,
    /// 従の段（.de-sub .de-l: 600・#4f5d69）
    sub: bool,
    /// 見出しの列（幅 52）に入らない長い見出し（.de-lnw: 字の幅のまま）
    wide: bool,
}

impl DeRow {
    pub(super) fn child(mut self, e: impl IntoElement, id: Option<SharedString>) -> Self {
        self.row = self.row.child(e, id);
        self
    }

    pub(super) fn line(mut self, line: LabelLine) -> Self {
        self.line = line;
        self
    }

    pub(super) fn wide(mut self) -> Self {
        self.wide = true;
        self
    }

    pub(super) fn sub(mut self) -> Self {
        self.sub = true;
        self
    }

    pub(super) fn done(self) -> Div {
        let l = div().flex_none();
        let mut l = if self.wide { l.whitespace_nowrap() } else { l.w(u(52.)) }
            .text_size(u(12.5))
            .font_weight(if self.sub { FontWeight::SEMIBOLD } else { FontWeight::EXTRA_BOLD })
            .text_color(hex(if self.sub { SUB_INK } else { pal::H_META }))
            .child(self.label);
        let mut d = div().flex().gap(u(8.));
        match self.line {
            LabelLine::Center => d = d.items_center(),
            LabelLine::First => {
                l = l.h(u(30.)).flex().items_center();
                d = d.items_start();
            }
            LabelLine::Top => d = d.items_start(),
        }
        d.child(l).child(self.row.done().flex_1().min_w_0())
    }
}

/// 右の欄（① ② の文）の左の余白（#dbEditor .de-main: padding-left 6。設備の欄〈.de-sub〉が左へ 6 はみ出す分。
/// 前は写し漏れて、設備の欄の左の縁が送る箱で切れていた: 段 G2c-4a の自分の見直し）。
const MAIN_PL: f32 = 6.;
/// 上に貼る節の見出しの高さ
const PINNED: f32 = 42.;
/// 従の段の地と字（.de-sub: --de-sub-bg #eaf1f5・--de-sub-ink #4f5d69）。
pub(super) const SUB_BG: u32 = 0xeaf1f5;
pub(super) const SUB_INK: u32 = 0x4f5d69;

/// 添え書き（行の残りの幅で折り返す。min_w_0 が無いと字の 1 行の幅のまま縮まず、隣の欄を押し潰したり箱の外へはみ出たりする）。
pub(super) fn hint(t: &str) -> Div {
    div().min_w_0().text_size(u(12.)).text_color(hex(pal::MUTED)).child(t.to_string())
}

/// 組む所の字だけの小さな押す物（#dbEditor .icon-btn: 枠 --line・地 --surface・字 --h-meta・角 6・押せない時は淡く 0.35・
/// ホバーで枠と字が --h-input）。大きさと字の大きさは押す所ごとに替える（× 22・並びの ↑↓ 24×22〈.de-eoc .icon-btn〉など）。
pub(super) fn icon_btn(glyph: &'static str, w: f32, h: f32, size: f32, on: bool) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .w(u(w))
        .h(u(h))
        .rounded(u(6.))
        .border_1()
        .border_color(hex(pal::LINE))
        .bg(hex(pal::SURFACE))
        .text_size(u(size))
        .text_color(hex(pal::H_META))
        .when(!on, |d| d.opacity(0.35))
        .when(on, |d| d.hover(|s| s.border_color(hex(pal::H_INPUT)).text_color(hex(pal::H_INPUT))))
        .child(glyph)
}

pub(super) fn hint_small(t: &str) -> Div {
    hint(t).flex_none()
}

/// 形の名。「X̄」の上の線は、重ねる字（U+0304）の置き場が字体で外れて見えなくなるので、X の上に引く。
fn bar_name(n: &str, ink: u32) -> Div {
    match n.strip_prefix("X\u{304}") {
        Some(rest) => {
            let bar = div().absolute().top(u(2.5)).left(u(0.5)).right(u(0.5)).h(u(1.2)).bg(hex(ink));
            div().flex().child(div().relative().child("X").child(bar)).child(rest.to_string())
        }
        None => div().child(n.to_string()),
    }
}

fn none_line(t: &str) -> Div {
    div().p(u(8.)).text_color(hex(pal::MUTED)).child(t.to_string())
}

/// 選びの札の並び（.de-segs: 琥珀の枠・角 7）と 1 枚（.de-seg: 高さ 28・選んだ物は淡い藍）。
pub(super) fn segs_box() -> Div {
    div().flex().flex_none().rounded(u(7.)).border_1().border_color(hex(pal::EDIT_LINE)).overflow_hidden()
}

/// at は札の番号と札の数（枠は中の地を角の丸で切らないので、端の札の角を自分で丸める）
pub(super) fn seg(t: &str, on: bool, (i, n): (usize, usize)) -> Div {
    let d = div()
        .when(i == 0, |d| d.rounded_l(u(6.)))
        .when(i + 1 == n, |d| d.rounded_r(u(6.)))
        .flex()
        .items_center()
        .h(u(28.))
        .px(u(10.))
        .text_size(u(12.5))
        .font_weight(FontWeight::BOLD)
        .bg(hex(if on { pal::INPUT_SOFT } else { pal::EDIT_FIELD }))
        .text_color(hex(if on { pal::H_INPUT } else { pal::H_META }))
        .child(t.to_string());
    if i > 0 {
        d.border_l_1().border_color(hex(pal::EDIT_LINE))
    } else {
        d
    }
}

pub(super) fn check_label(on: bool, t: &str) -> Div {
    div()
        .flex()
        .items_center()
        .gap(u(6.))
        .text_size(u(12.5))
        .text_color(hex(pal::H_META))
        .child(checkbox(on, false, false))
        .child(t.to_string())
}

/// 小計の切り替え（.de-subrow .pv-ck: 丸薬・入れると淡い藍）。
fn pill_check(on: bool, t: &str) -> Div {
    div()
        .flex()
        .items_center()
        .gap(u(6.))
        .h(u(28.))
        .px(u(10.))
        .rounded(u(999.))
        .border_1()
        .border_color(hex(if on { pal::H_INPUT } else { pal::EDIT_LINE }))
        .bg(hex(if on { pal::INPUT_SOFT } else { pal::EDIT_FIELD }))
        .text_size(u(12.5))
        .font_weight(FontWeight::BOLD)
        .text_color(hex(if on { pal::H_INPUT } else { pal::H_META }))
        .child(checkbox(on, false, false))
        .child(t.to_string())
}

/// 札を置く枠（.pv-slot: 高さ 32 から・破線の枠・薄い地）。
fn slot() -> Div {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(u(4.))
        .min_h(u(32.))
        .py(u(2.))
        .px(u(6.))
        .rounded(u(8.))
        .border(u(1.5))
        .border_dashed()
        .border_color(hex(SLOT_LINE))
        .bg(hex(pal::SURFACE_1))
}

fn ph(t: &str) -> Div {
    div().text_size(u(12.)).text_color(hex(pal::MUTED)).child(t.to_string())
}

/// 丸い札（.pv-chip: 高さ 26・地の色・白い字・右に ×）。
fn pv_chip(bg: u32) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(u(4.))
        .h(u(26.))
        .pl(u(9.))
        .pr(u(3.))
        .max_w(u(280.))
        .rounded(u(999.))
        .bg(hex(bg))
        .text_size(u(fs::SM))
        .font_weight(FontWeight::EXTRA_BOLD)
        .text_color(hex(pal::ON_FILL))
        .whitespace_nowrap()
}

fn chip_x(id: &str, a: DeAct, cx: &mut Cx) -> Stateful<Div> {
    let d = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(u(20.))
        .rounded(u(999.))
        .text_size(u(13.))
        .hover(|s| s.bg(alpha(0xffffff, 0.25)))
        .child("×");
    super::dnd::keep_down(press(d, id, a, cx))
}

/// ƒx の印（.fx-mark: 22×18・藍の地・白い斜めの字）。
pub(super) fn fx_mark(bad: bool) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .w(u(22.))
        .h(u(18.))
        .rounded(u(5.))
        .bg(hex(if bad { 0x7d8996 } else { pal::H_INPUT }))
        .text_color(hex(pal::ON_FILL))
        .text_size(u(11.))
        .font_weight(FontWeight::EXTRA_BOLD)
        .italic()
        .child("ƒx")
}

/// 元の列の見出し（.fx-head.is-raw）。
fn raw_head() -> Div {
    div()
        .flex()
        .items_baseline()
        .gap(u(6.))
        .pt(u(8.))
        .pb(u(2.))
        .child(div().text_size(u(13.)).font_weight(FontWeight::BOLD).child("元の列"))
        .child(div().text_size(u(11.5)).text_color(hex(pal::MUTED)).child("データの列"))
}

impl Dashboard {
    /// カラムの欄の 1 行（.pv-f: 名前と添え書き・行・列・値の札 26 ずつ）。札は押した形だけ色を付け、ほかは指を置くまで枠を出さない。
    /// 行は引いて右の文の枠へ置ける（置ける役は押せる札〈行・列・値〉と同じ）。
    fn field_row(&mut self, r: &FRow, cx: &mut Cx) -> Div {
        let bad = r.fx.as_ref().is_some_and(|x| x.bad);
        let bg = if r.used {
            USED_BG
        } else if r.special || bad {
            pal::SURFACE_2
        } else {
            pal::SURFACE
        };
        let group = SharedString::from(format!("pv-f-{}", r.key));
        let roles: Vec<Role> =
            Role::ALL.into_iter().zip(&r.btns).filter(|(_, b)| b.is_some() && r.word.is_none()).map(|(x, _)| x).collect();
        let row_box = self.dnd_field(div(), "de", &r.key, roles, &r.name, cx);
        let card = row_box
            .flex()
            .flex_col()
            .py(u(4.))
            .px(u(6.))
            .rounded(u(7.))
            .border_1()
            .border_color(hex(if r.used { USED_LINE } else { pal::LINE_SOFT }))
            .bg(hex(bg))
            .group(group.clone())
            .when(r.off && r.fx.is_none(), |d| d.opacity(0.62));
        let mut row = Row::new(div().flex().items_center().gap(u(3.)));
        let b = div()
            .min_w_0()
            .text_size(u(12.5))
            .font_weight(FontWeight::BOLD)
            .line_height(gpui::relative(1.25))
            .line_clamp(2)
            .text_ellipsis()
            .child(r.name.clone());
        row = match &r.fx {
            // 計算列: ƒx の印・名前・自分で作った列は直す ✎（式は 2 段目）
            Some(x) => {
                let mut n = Row::new(div().flex().flex_1().items_center().gap(u(6.)).min_w_0())
                    .child(fx_mark(bad), None)
                    .child(b.when(bad, |d| d.text_color(hex(pal::MUTED))), None);
                if x.mine {
                    n = n.child(self.fx_edit(&r.key, cx), Some(probe::id("de-calcopen", Some(&r.key))));
                }
                row.child(n.done(), None)
            }
            // 決まった段の札: 説明はボタンの下の、札の幅いっぱい（折り返して全部見せる）
            None if r.special => row.child(div().flex_1().min_w_0().child(b), None),
            None => {
                let sub = line(r.sub.clone()).text_size(u(11.)).text_color(hex(pal::MUTED));
                row.child(div().flex().flex_col().flex_1().min_w_0().child(b).child(sub), None)
            }
        };
        let ops = r.word.is_some();
        for (k, (role, word, color)) in [("rows", "行", PV_ROW), ("cols", "列", PV_COL), ("vals", "値", PV_VAL)].into_iter().enumerate()
        {
            // 稼働の形の札は 1 つ（字は［色］）: 行・列の空きも置かない
            if ops && r.btns[k].is_none() {
                continue;
            }
            // （色は行の札の緑。今の画面の .r-rows）
            let (word, color) = r.word.map_or((word, color), |w| (w, PV_ROW));
            let Some(on) = r.btns[k] else {
                row = row.child(div().flex_none().w(u(26.)), None);
                continue;
            };
            let g = group.clone();
            let b = div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .w(u(26.))
                .h(u(22.))
                .rounded(u(5.))
                .border_1()
                .text_size(u(11.))
                .font_weight(FontWeight::BOLD)
                .child(word);
            // 指が乗った形の決まりは、押してある時（塗り）も持たせる（変えない形で）。gpui は字の色を前に覚えた「乗っている」で描き、
            // 決まりの無い間は覚えを更新しない。行に入れた（押した）後に札を外すと、指が離れていても字だけ濃く残っていた（作った後の採点で見つけた）
            let b = if on {
                b.bg(hex(color)).border_color(hex(color)).text_color(hex(pal::ON_FILL)).hover(|s| s)
            } else {
                b.border_color(gpui::transparent_black())
                    .text_color(hex(pal::MUTED))
                    .group_hover(g, |s| s.bg(hex(pal::SURFACE)).border_color(hex(pal::LINE)))
                    .hover(|s| s.text_color(hex(pal::INK)).border_color(hex(pal::H_INPUT)))
            };
            let (id, a) = if ops {
                (probe::id(if r.word == Some("キー") { "de-okeyp" } else { "de-opick" }, Some(&r.key)), DeAct::OpsPick(r.key.clone()))
            } else {
                (probe::id("de-add", Some(&format!("{role}|{}", r.key))), DeAct::Add(role.into(), r.key.clone()))
            };
            // ボタンの上で押しても引き始めない（今の画面の pivot-dnd.js: button は掴まない）
            row = row.child(super::dnd::keep_down(press(b, &id, a, cx)), Some(id));
        }
        let card = card.child(row.done());
        let sub = |t: &String| div().text_size(u(11.)).line_height(gpui::relative(1.35)).text_color(hex(pal::MUTED)).child(t.clone());
        let card = card.when(r.special && r.fx.is_none(), |d| d.child(sub(&r.sub)));
        match &r.fx {
            Some(x) => card.child(self.fx_line(&r.key, x, cx)),
            None => card,
        }
    }
}

/// 節の見出し（今の画面の .de-step: 丸い番号・太い名前・淡い添え書き・下の 2px の線）。
/// まとまりの文の行の段（表全体の物で、ここでは動かせない: つまむ印・選ぶ欄・× の無い札）。
fn fixed_row(s: &mc::Sent) -> Div {
    slot().children(s.rows.iter().map(|c| pv_chip(PV_ROW).pr(u(9.)).child(line(c.name.clone()))))
}

/// k 番の段（0 データ・1 数え方・2 形・3 置き方）の見出し。番号は見えている段の順。合わせた表は段を出さない（None）。
fn step_of(v: &Vm, k: usize) -> Option<&mc::Step> {
    v.steps.iter().find(|s| s.at == k)
}

fn de_step(s: &mc::Step) -> Div {
    div()
        .flex()
        .items_baseline()
        .gap(u(8.))
        .pt(u(6.))
        .pb(u(4.))
        .px(u(2.))
        .border_b(u(2.))
        .border_color(hex(pal::LINE))
        .child(
            div()
                .flex()
                .flex_none()
                .relative()
                .bottom(u(2.))
                .items_center()
                .justify_center()
                .size(u(20.))
                .rounded(u(999.))
                .bg(hex(pal::H_INPUT))
                .text_color(hex(pal::ON_FILL))
                .text_size(u(12.))
                .font_weight(FontWeight::EXTRA_BOLD)
                .pb(u(1.6))
                .child(s.no.to_string()),
        )
        .child(div().text_size(u(15.)).font_weight(FontWeight::EXTRA_BOLD).child(s.name.clone()))
        // GPUI は箱の下の端でそろえるので、小さい字は題の字の下の線まで上げる
        .child(
            div()
                .relative()
                .bottom(u(1.4))
                .text_size(u(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(hex(pal::MUTED))
                .child(s.small.clone()),
        )
}

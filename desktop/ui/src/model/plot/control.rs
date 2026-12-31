//! 管理図の仲間: 管理図（1 点ずつの値と ±3σ）・X̄-R 管理図（群の平均と範囲）・45 度線管理図（2 通りの値の差）。
//! 今の画面の controlChart・xbarChart・diag45Chart と同じ数。

use super::super::panel::{self, frac_of, num_of, s, REF_ALERT};
use super::super::slice::truthy;
use super::super::tip::{Area, Zone};
use super::super::trend::{self, dash_runs, Key};
use super::super::{fmt, look, series};
use super::rank::{short_name, touches};
use super::relate::along;
use super::{notes, spread, At, Draw, Frame, Mark, Plot, Tone, ALERT};
use serde_json::Value;

/// 注意の点（中心線の同じ側に続く所）
const WARN: u32 = 0xc77f1a;
/// 目安の基準線（管理限界と見分けられる色）
const AIM: u32 = 0x4a5a6a;
/// 中心線・45 度の線
const CENTER: u32 = 0x2f7d78;
/// 中心線の同じ側に、何点続いたら知らせるか
const RUN: usize = 9;
/// 隣どうしの差の平均から σ を出す割る数（2 点の範囲の係数 d2）
const D2: f64 = 1.128;
/// 限界と比べるときの、足し算の揺れの分（中心線の大きさに合わせる）
const EPS: f64 = 1e-9;

fn slack(cl: f64) -> f64 {
    EPS * cl.abs().max(1.)
}

pub(super) const OUT_IS: &str = "◆＝管理限界の外";
pub(super) const RUN_IS: &str = "■＝中心線の同じ側に 9 点以上";
const LIMITS: &str = "管理限界＝平均±3σ（σは隣どうしの差から）";
pub(super) const LIMITS_XR: &str = "管理限界は群の範囲 R の平均から";
/// 0 より小さくならない値の、0 未満の下の限界
const NO_LCL: &str = "下の限界は 0 未満なので描いていません";
/// 上下に並べた図の、LCL の線が無いわけ
pub(super) const NO_LCL_XR: &str = "LCL の線が無い図＝下の限界が 0 以下";
/// 縦軸の最小・最大を決めた X̄-R 管理図
const RANGE_UP: &str = "縦軸の範囲は上の図だけに効きます";
/// 低くて、下の範囲の図を描かないとき
pub(super) const NO_LOW: &str = "R の図は高くすると出ます";
pub(super) const NO_LOW_MORE: &str = "R の図と続きは広げると出ます";
/// 数の書けない点があるとき（いちばん大きい数・小さい数が無いこともあるので、幅が足りなくても落とさない）
pub(super) const UNTOLD: &str = "数の無い点は指すと出ます";
/// 値が 1 つだけの群は、範囲が無いので点にしない（日ごとの群では、半分近くの日が断り無く消えていた）
/// 群の大きさがまちまちなとき（並べた図では、図ごとの大きさは言わない）
pub(super) const ROUGH: &str = "限界は群の大きさの平均で引いた目安";
pub(super) const OLD_COLS: &str = "列は古い方の分だけ";
pub(super) const SOME_COLS: &str = "列は先頭の分だけ";
pub(super) const LONE: &str = "値が 1 つだけの群は除いています";
pub(super) const LONE_BLANK: &str = "（空欄）と、値が 1 つだけの群は除いています";
/// 45 度線管理図の点が少ないとき: 点そのものの散らばりで帯を引くので、いちばん外れた点も σ の (n−1)/√n 倍までしか離れず、10 点までは 3σ を超えられない
const FEW_BAND: usize = 10;
const CANT_TELL: &str = "点が少なく、帯の外は判定できません";
const CANT_TELL_SOME: &str = "点の少ない図では、帯の外は判定できません";
const NO_BAND: &str = "差の散らばりが 0 なので帯は引いていません";
/// 並べた図で言う、線の無いわけ（どの図のことかは、線の無いことで分かる）
pub(super) const NO_BAND_MANY: &str = "帯の無い図＝差の散らばりが 0";
pub(super) const NO_LIMITS_MANY: &str = "限界の線が無い図＝散らばりが 0";
const OUT_BAND: &str = "◆＝帯の外";
const BAND_IS: &str = "帯＝差の平均±3σ";

/// 散らばりが 0 で、限界を引けないとき
const NO_SPREAD: &str = "散らばりが 0 なので管理限界は引いていません";

/// 並びの中の場所の無い点を除いたとき
pub(super) const NO_PLACE: &str = "（空欄）は除いています";

/// 描く行の葉と、除いた断り: 日付やロット番号の無い（空欄）は、並びの中の場所が無いので点にしない（1 点だけ大きく外れ、限界を広げた）。
fn placed_rows(d: &Value) -> (Vec<Vec<String>>, &'static str) {
    let (rows, none): (Vec<_>, Vec<_>) = series::row_leaves(d).into_iter().partition(|r| r.iter().all(|k| !k.is_empty()));
    (rows, if none.is_empty() { "" } else { NO_PLACE })
}

/// 点の判定。色のほかに形でも分ける（◆ と ■）。
#[derive(Clone, Copy, PartialEq, Debug)]
enum Flag {
    Fine,
    Run,
    Out,
}

/// 管理図の点 1 つ。
struct Pt {
    key: Key,
    v: f64,
    flag: Flag,
    tip: String,
}

/// 中心線と、上・下の管理限界。
struct Limits {
    cl: f64,
    ucl: f64,
    lcl: Option<f64>,
}

impl Limits {
    /// 散らばりが 0 のとき（群の値がどれも同じ など）は、限界が中心線に重なって全部の点が外れに見えるので、中心線だけにする。
    fn new_from(spread: f64, all: (f64, f64, f64), vals: &[f64]) -> Self {
        if spread > slack(all.0) {
            Self::new(all, vals)
        } else {
            Self { cl: all.0, ucl: f64::INFINITY, lcl: None }
        }
    }
    fn none(&self) -> bool {
        self.ucl.is_infinite()
    }
    /// 0 より小さい値の無い数（件数・厚さ・範囲など）では、0 未満の下の限界を描かない。
    fn new((cl, ucl, lcl): (f64, f64, f64), vals: &[f64]) -> Self {
        let real = lcl > EPS || vals.iter().any(|v| *v < 0.);
        Self { cl, ucl, lcl: real.then_some(lcl) }
    }
    fn out(&self, v: f64) -> bool {
        let slack = slack(self.cl);
        v > self.ucl + slack || self.lcl.is_some_and(|l| v < l - slack)
    }
    /// 点と限界の線の端。
    fn reach(&self, vals: &[f64]) -> (f64, f64) {
        let low = self.lcl.unwrap_or(f64::INFINITY);
        (vals.iter().copied().fold(low, f64::min), vals.iter().copied().fold(if self.none() { self.cl } else { self.ucl }, f64::max))
    }
    fn top_text(&self, num: &dyn Fn(f64) -> String) -> String {
        if self.none() {
            "—".into()
        } else {
            num(self.ucl)
        }
    }
    fn rows(&self) -> [(&'static str, f64); 3] {
        [("UCL", self.ucl), ("CL", self.cl), ("LCL", self.lcl.unwrap_or(f64::NAN))]
    }
}

fn mean(v: &[f64]) -> f64 {
    v.iter().sum::<f64>() / v.len().max(1) as f64
}

/// 中心線の同じ側に RUN 点以上続く所。
fn runs(vals: &[f64], cl: f64) -> Vec<bool> {
    // 同じ値だけの並びでは、足し算の揺れで平均がわずかにずれる。揺れの分は「中心線の上」とみなす
    let side = |v: f64| ((v - cl).abs() > slack(cl)).then_some(v > cl);
    let mut out = vec![false; vals.len()];
    let mut i = 0;
    while i < vals.len() {
        let end = i + vals[i..].iter().take_while(|v| side(**v) == side(vals[i])).count().max(1);
        if side(vals[i]).is_some() && end - i >= RUN {
            out[i..end].fill(true);
        }
        i = end;
    }
    out
}

/// 管理図（I 管理図）: 行の葉を並びの順に 1 点ずつ。限界は隣どうしの差から出した σ の 3 倍。
pub(super) fn control(mut c: Draw) -> (Plot, String) {
    let d = c.d;
    let one = |r: Vec<String>| c.value(&r, &[], c.j).map(|v| (r, v));
    let (rows, blank) = placed_rows(d);
    let pts: Vec<(Vec<String>, f64)> = rows.into_iter().filter_map(one).collect();
    let n = pts.len();
    if n < 3 {
        return c.none("管理図は、点（行の葉）が 3 つ以上あるときに描けます。行に日付・作業日・ロット番号などの順の段を入れてください。");
    }
    let vals: Vec<f64> = pts.iter().map(|p| p.1).collect();
    let (cl, sigma) = (mean(&vals), mean(&vals.windows(2).map(|w| (w[1] - w[0]).abs()).collect::<Vec<_>>()) / D2);
    let lim = Limits::new_from(sigma, (cl, cl + 3. * sigma, cl - 3. * sigma), &vals);
    let run = runs(&vals, cl);
    let pt = |((r, v), run): ((Vec<String>, f64), bool)| {
        let (flag, why) = match (lim.out(v), run) {
            (true, _) => (Flag::Out, "（管理限界の外）"),
            (_, true) => (Flag::Run, "（中心線の同じ側に 9 点以上）"),
            _ => (Flag::Fine, ""),
        };
        let tip = format!("{}: {}{why}", series::leaf_name(d, &r, 0), fmt::num(v));
        Pt { key: Key { r, c: Vec::new(), m: c.j }, v, flag, tip }
    };
    let pts: Vec<Pt> = pts.into_iter().zip(run).map(pt).collect();
    let count = |f: Flag| pts.iter().filter(|p| p.flag == f).count();
    let (outs, held) = (count(Flag::Out), count(Flag::Run));
    let mut strip = 0.;
    if c.list {
        let num = |v: f64| c.nf.nf(v);
        let rows = [
            ("点の数", fmt::num(n as f64)),
            ("中心線（平均）", num(cl)),
            ("UCL（＋3σ）", lim.top_text(&num)),
            ("LCL（−3σ）", lim.lcl.map_or("—".into(), num)),
            ("σ", num(sigma)),
            ("限界の外", format!("{outs} 点")),
            ("同じ側に 9 点以上", format!("{held} 点")),
        ];
        let title = format!("{} の管理図", c.meas_name());
        strip = c.side(&title, &rows, 5);
    }
    let (lo, hi) = lim.reach(&vals);
    c.out.reach = vec![lo, hi];
    let r = c.span((lo, hi), 0);
    let names: Vec<String> = pts.iter().map(|p| short_name(&c, &p.key.r)).collect();
    let (x0, ca) = c.seq_axis(&names, c.gutter(&r), c.w - c.limit_room(&[&lim]));
    let fr = Frame { x0, x1: c.w - c.limit_room(&[&lim]), y0: 14. + strip, y1: c.h - c.below(&ca) };
    let y = |v: f64| fr.y1 - fr.ih() * frac_of(v, r.0, r.1);
    let gw = fr.iw() / n as f32;
    let at: Vec<(f32, f32)> = pts.iter().enumerate().map(|(i, p)| (fr.x0 + gw * (i as f32 + 0.5), y(p.v))).collect();
    let aims = c.aims(&fr, y, &beside_run(&at));
    let (past, missed) = c.run_chart(&fr, &r, &pts, &lim, "");
    c.out.zones.extend(aims);
    c.cats(&fr, &ca);
    let many = truthy(&c.p["_many"]);
    // 描いた印が無ければ、印の読み方も言わない（範囲の外の点のことは past が言う）
    let say = |f: Flag, n: usize, how: &str| if drew(&pts, f, &r) { with_count(how, n, many || c.told(5)) } else { String::new() };
    let none = if outs == 0 && !many { "管理限界の外の点はありません" } else { "" };
    let low = match (lim.lcl.is_none() && !lim.none(), many) {
        (true, true) => NO_LCL_XR,
        (true, _) => NO_LCL,
        _ => "",
    };
    let none = if lim.none() { "" } else { none };
    let how = if lim.none() { no_limits(many) } else { LIMITS };
    let few = c.few_rows();
    let text = notes(&[&say(Flag::Out, outs, OUT_IS), &past, &say(Flag::Run, held, RUN_IS), none, &few, blank, missed, low, how]);
    (c.out, text)
}

/// 管理限界を引けないわけ。
fn no_limits(many: bool) -> &'static str {
    if many {
        NO_LIMITS_MANY
    } else {
        NO_SPREAD
    }
}

/// 印の読み方に、点の数を添える（並べた図は図ごとに数が違うので、読み方だけ）。
fn with_count(how: &str, n: usize, plain: bool) -> String {
    if plain {
        how.to_string()
    } else {
        format!("{how}（{n} 点）")
    }
}

/// 群の大きさ n（2〜25）ごとの係数 A2・D3・D4
const XR: [(f64, f64, f64); 24] = [
    (1.88, 0., 3.267),
    (1.023, 0., 2.574),
    (0.729, 0., 2.282),
    (0.577, 0., 2.114),
    (0.483, 0., 2.004),
    (0.419, 0.076, 1.924),
    (0.373, 0.136, 1.864),
    (0.337, 0.184, 1.816),
    (0.308, 0.223, 1.777),
    (0.285, 0.256, 1.744),
    (0.266, 0.283, 1.717),
    (0.249, 0.307, 1.693),
    (0.235, 0.328, 1.672),
    (0.223, 0.347, 1.653),
    (0.212, 0.363, 1.637),
    (0.203, 0.378, 1.622),
    (0.194, 0.391, 1.608),
    (0.187, 0.403, 1.597),
    (0.18, 0.415, 1.585),
    (0.173, 0.425, 1.575),
    (0.167, 0.434, 1.566),
    (0.162, 0.443, 1.557),
    (0.157, 0.451, 1.548),
    (0.153, 0.459, 1.541),
];

/// 群の大きさ n の係数 A2・D3・D4。表は 25 までなので、26 からは正規分布の範囲の平均 d2 と散らばり d3 を数えて出す
/// （前は 25 で頭打ちにし、1 か月 46 件の群でも 25 件の広い限界を引いて、外れを見逃した）。
fn factors(n: usize) -> (f64, f64, f64) {
    if let Some(f) = XR.get(n - 2) {
        return *f;
    }
    // いちばん大きい値の分布 Φ(z)^n を刻んで足す。大きい群では最大と最小がほぼ独立なので、範囲は平均が 2 倍・分散も 2 倍
    const STEP: f64 = 0.01;
    let (mut phi, mut was, mut m1, mut m2) = (0f64, 0f64, 0f64, 0f64);
    for i in -800..800 {
        let z = (i as f64 + 0.5) * STEP;
        phi += (-z * z / 2.).exp() / (2. * std::f64::consts::PI).sqrt() * STEP;
        let now = phi.min(1.).powf(n as f64);
        m1 += z * (now - was);
        m2 += z * z * (now - was);
        was = now;
    }
    let (d2, d3) = (2. * m1, (2. * (m2 - m1 * m1)).sqrt());
    (3. / (d2 * (n as f64).sqrt()), (1. - 3. * d3 / d2).max(0.), 1. + 3. * d3 / d2)
}

/// 上（X̄）と下（R）の図の名の段の高さ・下の図の高さの割合・読める図のいちばん低い高さ
const NAME_H: f32 = 19.;
const LOW_PART: f32 = 0.36;
const LOW_MIN: f32 = 26.;

/// X̄-R 管理図: 行の葉を群にして、上に群の平均・下に群の範囲。
pub(super) fn xbar(mut c: Draw) -> (Plot, String) {
    let d = c.d;
    let col = s(d, "box");
    if col.is_empty() {
        return c.none("この管理図は、値に数のカラム（平均など）を入れると、行の段（日・ロットなど）を群にして描けます。");
    }
    let boxes = c.boxes();
    let f = |b: &Value, k: &str| num_of(Some(&b[k])).unwrap_or(0.);
    let (rows, blank) = placed_rows(d);
    let (groups, lone): (Vec<(Vec<String>, &Value)>, Vec<_>) =
        rows.into_iter().filter_map(|r| boxes.get(&r).copied().map(|b| (r, b))).partition(|(_, b)| f(b, "n") >= 2.);
    let n = groups.len();
    if n < 3 {
        return c.none("この管理図は、値が 2 つ以上ある群（行の葉）が 3 つ以上あるときに描けます。");
    }
    let xs: Vec<f64> = groups.iter().map(|g| f(g.1, "mean")).collect();
    let rs: Vec<f64> = groups.iter().map(|g| f(g.1, "max") - f(g.1, "min")).collect();
    let sizes: Vec<f64> = groups.iter().map(|g| f(g.1, "n")).collect();
    let size = ((mean(&sizes) + 0.5).floor() as usize).max(2);
    let (least, most) = (sizes.iter().copied().fold(f64::MAX, f64::min), sizes.iter().copied().fold(0., f64::max));
    let (a2, d3, d4) = factors(size);
    let (xm, rm) = (mean(&xs), mean(&rs));
    let (lx, lr) = (Limits::new_from(rm, (xm, xm + a2 * rm, xm - a2 * rm), &xs), Limits::new_from(rm, (rm, d4 * rm, d3 * rm), &rs));
    let of = |vals: &[f64], lim: &Limits, name: &str| -> Vec<Pt> {
        let one = |((r, b), v): (&(Vec<String>, &Value), &f64)| {
            let (flag, why) = if lim.out(*v) { (Flag::Out, "（管理限界の外）") } else { (Flag::Fine, "") };
            let tip = format!("{}: {name} {}（n={}）{why}", series::leaf_name(d, r, 0), fmt::num(*v), fmt::num(f(b, "n")));
            Pt { key: Key { r: r.clone(), c: Vec::new(), m: c.j }, v: *v, flag, tip }
        };
        groups.iter().zip(vals).map(one).collect()
    };
    let (px, pr) = (of(&xs, &lx, &format!("{col} の群の平均")), of(&rs, &lr, &format!("{col} の群の範囲")));
    let outs = |ps: &[Pt]| ps.iter().filter(|p| p.flag == Flag::Out).count();
    let (ox, or) = (outs(&px), outs(&pr));
    let mut strip = 0.;
    if c.list {
        let num = |v: f64| c.nf.nf(v);
        let low = |l: &Limits| l.lcl.map_or("—".into(), num);
        let rows = [
            ("群の数", fmt::num(n as f64)),
            ("群の大きさ（平均）", fmt::num(size as f64)),
            ("X̄ の平均", num(xm)),
            ("X̄ の UCL", lx.top_text(&num)),
            ("X̄ の LCL", low(&lx)),
            ("R の平均", num(rm)),
            ("R の UCL", lr.top_text(&num)),
            ("限界の外（X̄）", format!("{ox} 点")),
            ("限界の外（R）", format!("{or} 点")),
        ];
        strip = c.side(&format!("{col} の X̄-R 管理図"), &rows, 7);
    }
    let (ex, er) = (lx.reach(&xs), lr.reach(&rs));
    c.out.reach = vec![ex.0, ex.1, er.0, er.1];
    let (rx, rr) = (c.span(ex, 0), c.span(er, 1));
    let names: Vec<String> = groups.iter().map(|g| short_name(&c, &g.0)).collect();
    let right = c.w - c.limit_room(&[&lx, &lr]);
    let (x0, ca) = c.seq_axis(&names, c.gutter(&rx).max(c.gutter(&rr)), right);
    let y1 = c.h - c.below(&ca);
    let ih = y1 - strip - NAME_H * 2. - 8.;
    // 低い枠で 2 つに分けると、どちらも線がつぶれて読めない。平均の図だけを広く描き、範囲の図のことは知らせる
    let both = ih * LOW_PART >= LOW_MIN;
    let low = Frame { x0, x1: right, y0: y1 - ih * LOW_PART, y1 };
    let up = Frame { x0, x1: right, y0: strip + NAME_H, y1: if both { low.y0 - NAME_H - 8. } else { y1 } };
    let long = "R（群の範囲＝最大−最小）";
    // 並べた小さな図では短く（長い名が、上の端の近くの ◆ の数の置き場をふさぐ）
    let small = truthy(&c.p["_many"]);
    let r_name = if !small && c.wide(long, c.fs, true) <= low.iw() { long } else { "R（群の範囲）" };
    // 描かない範囲の図に外れがあれば、この図の名に添える（並べた図では、どの設備の外れかがここで分かる）
    let tail = if both || or == 0 { String::new() } else { format!("・R の外れ {or} 点") };
    // 何の値の平均かを言う（パネルの題は「実績本数」のままなのに、中身は板厚の平均、が読めなかった）
    let names = [format!("{col} の X̄（群の平均）{tail}"), format!("{col} の X̄{tail}"), format!("X̄（群の平均）{tail}"), format!("X̄{tail}")];
    // 図の上の端にある ◆ の数を書く所を空ける（長い名と重なるなら、短い名にする）
    let gw = up.iw() / px.len().max(1) as f32;
    let high = |p: &Pt| p.flag == Flag::Out && up.ih() * (1. - frac_of(p.v, rx.0, rx.1)) < c.fs;
    let first = px.iter().position(high).map_or(f32::MAX, |i| gw * (i as f32 + 0.5) - 20.);
    let fits = |t: &&String, room: f32| c.wide(t, c.fs, true) <= room;
    // 並べた図では、どの設備も同じ短い名（◆ の数で名の長さが変わると、別の数の図に見える）
    let names = if small { &names[3..] } else { &names[..3] };
    let name = names.iter().find(|t| fits(t, up.iw().min(first))).or_else(|| names.iter().find(|t| fits(t, up.iw())));
    let name = name.cloned().unwrap_or_else(|| format!("X̄{tail}"));
    let at = |(i, p): (usize, &Pt)| (up.x0 + gw * (i as f32 + 0.5), up.y1 - up.ih() * frac_of(p.v, rx.0, rx.1));
    let near = beside_run(&px.iter().enumerate().map(at).collect::<Vec<_>>());
    let aims = c.aims(&up, |v| up.y1 - up.ih() * frac_of(v, rx.0, rx.1), &near);
    let (past, m1) = c.run_chart(&up, &rx, &px, &lx, &name);
    let (gone, m2) = if both { c.run_chart(&low, &rr, &pr, &lr, r_name) } else { Default::default() };
    let past = if past.is_empty() { gone } else { past };
    c.out.zones.extend(aims);
    c.cats(if both { &low } else { &up }, &ca);
    let many = truthy(&c.p["_many"]);
    let drew = drew(&px, Flag::Out, &rx) || both && drew(&pr, Flag::Out, &rr);
    let out = if drew { with_count(OUT_IS, ox + or, many || c.told(7)) } else { String::new() };
    let none = if ox + or == 0 && !many { "管理限界の外の点はありません" } else { "" };
    // 群の大きさがまちまちなら、平均の大きさで引いた限界は目安（大きい群では広すぎ、小さい群では狭すぎる）
    let n_is = match (many, least < most, c.told(1)) {
        (true, true, _) => ROUGH.to_string(),
        (true, ..) => String::new(),
        (_, true, _) => format!("群の大きさは {}〜{}（限界は平均の {size} で引いた目安）", fmt::num(least), fmt::num(most)),
        (.., true) => String::new(),
        _ => format!("群の大きさは {size}"),
    };
    // 除いた物は 1 つの断りで言う（2 つに分けると、幅が足りないとき後ろの方が落ちた）
    let out_of = match (lone.len(), blank.is_empty()) {
        (0, _) => blank,
        (_, true) => LONE,
        _ => LONE_BLANK,
    };
    let out_of = match (lone.len(), many) {
        (0, _) | (_, true) => out_of.to_string(),
        (k, _) => out_of.replace("群は", &format!("群（{}）は", fmt::num(k as f64))),
    };
    let none = if lx.none() { "" } else { none };
    let how = if lx.none() { no_limits(many) } else { LIMITS_XR };
    let few = c.few_rows();
    let missed = if m1.is_empty() { m2 } else { m1 };
    let hidden = if both { "" } else { NO_LOW };
    let bare = !lx.none() && (lx.lcl.is_none() || both && lr.lcl.is_none());
    let bare = if bare { NO_LCL_XR } else { "" };
    let range = if ["ymin", "ymax"].iter().any(|k| c.p["fmt"][*k].is_number()) { RANGE_UP } else { "" };
    let text = notes(&[&out, &past, &out_of, spread::raw_note(d, col), none, &few, missed, &n_is, hidden, range, bare, how]);
    (c.out, text)
}

/// 45 度線管理図: 行の葉ごとに、横＝1 つ目の値・縦＝2 つ目の値の点。差（縦−横）の平均 ±3σ の帯の外を知らせる。
pub(super) fn diag45(mut c: Draw) -> (Plot, String) {
    let d = c.d;
    if c.measures().len() < 2 {
        return c.none(
            "45度線管理図は、値を 2 つ入れると描けます（1 つ目＝横・2 つ目＝縦。行の葉ごとに 1 点。同じ物を 2 通りに測った値など）。",
        );
    }
    let one = |r: Vec<String>| Some((c.value(&r, &[], 0)?, c.value(&r, &[], 1)?)).map(|(x, y)| (r, x, y));
    let pts: Vec<(Vec<String>, f64, f64)> = series::row_leaves(d).into_iter().filter_map(one).collect();
    let n = pts.len();
    if n < 3 {
        return c.none("両方の値がある点が 3 つ未満です。");
    }
    let gaps: Vec<f64> = pts.iter().map(|p| p.2 - p.1).collect();
    let md = mean(&gaps);
    let sd = (gaps.iter().map(|v| (v - md).powi(2)).sum::<f64>() / (n - 1) as f64).sqrt();
    let (up, dn) = (md + 3. * sd, md - 3. * sd);
    let (few, flat) = (n <= FEW_BAND, sd <= slack(pts.iter().map(|p| p.1.abs().max(p.2.abs())).fold(0., f64::max)));
    let bad = |g: f64| !flat && (g > up + EPS || g < dn - EPS);
    let outs = gaps.iter().filter(|g| bad(**g)).count();
    let ms = c.measures();
    let (xn, yn) = (series::name(ms, &ms[0]), series::name(ms, &ms[1]));
    let num = |v: f64| c.nf.nf(v);
    let rows = [
        ("点の数", fmt::num(n as f64)),
        ("差の σ", num(sd)),
        ("差の平均（縦−横）", num(md)),
        ("帯の上（＋3σ）", num(up)),
        ("帯の下（−3σ）", num(dn)),
        ("帯の外", if few || flat { "—".into() } else { format!("{outs} 点") }),
    ];
    // 図は正方形なので、横に余る所に差の表を置く（一覧の集計表では、狭ければ図の上の 1 段に）
    let mut strip = 0.;
    let wide = c.side_fits(rows.len(), c.w - c.h);
    if c.list || (wide && !truthy(&c.p["_many"])) {
        strip = c.side_if(wide, "2 つの値の差", &rows, 2);
    } else if !truthy(&c.p["_many"]) && c.side_fits(2, c.w - c.h - 100.) {
        // 低い図は、高さに入る分だけを要る順に（図の右が空いたまま、差の数が読めなかった）
        let fit = ((c.h - 32.) / 19.) as usize;
        let need = [2, 5, 1, 3, 4, 0];
        let rows: Vec<_> = rows.iter().enumerate().filter(|x| need[..fit.min(6)].contains(&x.0)).map(|x| x.1.clone()).collect();
        c.side_if(true, "2 つの値の差", &rows, 2);
    }
    let all = || pts.iter().flat_map(|p| [p.1, p.2]);
    let (lo, hi) = (all().fold(f64::INFINITY, f64::min), all().fold(f64::NEG_INFINITY, f64::max));
    c.out.reach = vec![lo, hi];
    let r = c.span((lo, hi), 0);
    let (left, top) = (c.gutter(&r), strip + 32.);
    // 低い図は、横軸の名前を目盛りの段の右へ上げて、図の高さに回す
    let low = c.h - top < 110.;
    let len = (c.w - left - LINE_NAME).min(c.h - top - if low { 20. } else { 36. }).max(40.);
    // 低い図は左へ寄せる（右に横軸の名前を書く）
    let x0 = if low { left } else { left + ((c.w - left - LINE_NAME - len) / 2.).max(0.) };
    let fr = Frame { x0, x1: x0 + len, y0: top, y1: top + len };
    c.span_axis(&fr, &r);
    let x = |v: f64| fr.x0 + fr.iw() * frac_of(v, r.0, r.1);
    let y = |v: f64| fr.y1 - fr.ih() * frac_of(v, r.0, r.1);
    c.num_axis(&fr, &r);
    let lines = [(0., "45°"), (up, "＋3σ"), (dn, "−3σ")];
    let (extra, gone) = c.slopes(&fr, &r, &lines[..if flat { 1 } else { 3 }]);
    let color = c.main_color();
    let inside = |v: f64| v >= r.0 && v <= r.1;
    let (mut dots, mut past) = (Vec::new(), "");
    for ((r, vx, vy), g) in pts.iter().zip(&gaps) {
        if !inside(*vx) || !inside(*vy) {
            past = super::OUTSIDE;
            continue;
        }
        let name = series::leaf_name(d, r, 0);
        let (n, why) = (fmt::num, if bad(*g) { "（帯の外）" } else { "" });
        let tip = format!("{name}: 横 {}・縦 {}・差 {}{why}", n(*vx), n(*vy), n(*g));
        let at = (x(*vx), y(*vy));
        let flag = if bad(*g) { Flag::Out } else { Flag::Fine };
        let o = c.mark(at, flag, (c.color(&name, color), 0.6), 3.4);
        c.out.zones.push(Zone { key: Some(Key { r: r.clone(), c: Vec::new(), m: 0 }), ..Zone::new(Area::Dot(at.0, at.1, o), tip) });
        dots.push(((at.0, at.1, o), short_name(&c, r), (g - md).abs()));
    }
    // 差が平均から離れた点（帯の端に近い点）から名を付ける
    dots.sort_by(|a, b| b.2.total_cmp(&a.2));
    let dots: Vec<_> = dots.into_iter().map(|x| (x.0, x.1)).collect();
    let near: Vec<[f32; 4]> = dots.iter().map(|x| x.0).chain(extra.iter().copied()).map(around).collect();
    let aims = c.aims(&fr, y, &near);
    c.out.zones.extend(aims);
    let unnamed = c.dot_names(
        &fr,
        dots,
        extra,
        if truthy(&c.p["_many"]) {
            2
        } else if low {
            LED / 2
        } else {
            LED
        },
    );
    let (mid, xn) = ((fr.x0 + fr.x1) / 2., format!("{xn} →"));
    let (at, room, side) = if low {
        ((fr.x1 + 16., fr.y1 + 15.), c.w - fr.x1 - 16., At::Start)
    } else {
        ((mid, fr.y1 + 30.), mid.min(c.w - mid) * 2., At::Middle)
    };
    // 目盛りの段の右に入らない名前は、上へ 2 行に折る
    let xn = if low && c.wide(&xn, c.fs, true) > room { xn.trim_end_matches(" →").to_string() } else { xn };
    let lines = if low { trend::wrap_n(&xn, room / 1.06, 2, c.fs, c.measure) } else { vec![xn] };
    for (i, t) in lines.iter().rev().enumerate() {
        let t = c.fit(t, room, c.fs, true);
        c.word(t, (at.0, at.1 - 13. * i as f32), room, side, Tone::Ink);
    }
    let room = c.w - fr.x0 + 30.;
    let t = c.fit(&format!("↑ {yn}"), room, c.fs, true);
    c.word(t, ((fr.x0 - 38.).max(6.), 12. + strip), room, At::Start, Tone::Ink);
    let many = truthy(&c.p["_many"]);
    let out = if outs == 0 { String::new() } else { with_count(OUT_BAND, outs, many || c.told(5)) };
    let none = match (outs > 0 || flat, few, many) {
        (true, ..) => "",
        (_, true, true) => CANT_TELL_SOME,
        (_, true, _) => CANT_TELL,
        (.., true) => "",
        _ => "帯の外の点はありません",
    };
    let band = match (flat, many) {
        (true, true) => NO_BAND_MANY,
        (true, _) => NO_BAND,
        _ => BAND_IS,
    };
    let gap = if many || c.told(2) { String::new() } else { format!("差（縦−横）の平均 {}", c.nf.nf(md)) };
    let few = c.few_rows();
    let text = notes(&[past, &out, &beyond(&gone), none, &gap, &few, band, unnamed]);
    (c.out, text)
}

/// 軸の範囲の外の線の断りの終わり
pub const OFF_LINE: &str = " の線は範囲の外";

/// 縦軸の範囲の外で描いていない線の断り（線だけが黙って消えると、限界が無い図に見える）。
fn beyond(names: &[&str]) -> String {
    if names.is_empty() {
        String::new()
    } else {
        format!("{}{OFF_LINE}", names.join(" と "))
    }
}

/// 字の帯（左の端から右の端まで）を、点の名がよける丸の並びにする。
fn over_word(x0: f32, x1: f32, y: f32) -> impl Iterator<Item = (f32, f32, f32)> {
    (0..=((x1 - x0) / 6.) as usize).map(move |i| (x0 + 6. * i as f32, y, 6.))
}

/// 丸（中心と半径）の回りの箱。
fn around((x, y, r): (f32, f32, f32)) -> [f32; 4] {
    [x - r, x + r, y - r, y + r]
}

/// 折れ線と点の回りの箱: 目安の線の名は、折れ線の上も避ける（名の白い地が、折れ線を切った）。
fn beside_run(at: &[(f32, f32)]) -> Vec<[f32; 4]> {
    let line = at.windows(2).flat_map(|w| along(w[0], w[1]));
    at.iter().map(|p| (p.0, p.1, 4.)).chain(line).map(around).collect()
}

/// この印を、軸の範囲の中に描いたか。
fn drew(pts: &[Pt], f: Flag, r: &(f64, f64, Vec<f64>)) -> bool {
    pts.iter().any(|p| p.flag == f && p.v >= r.0 - EPS && p.v <= r.1 + EPS)
}

/// 管理限界・値の縦の位置・軸の範囲の内か。
type Scale<'a> = (&'a Limits, &'a dyn Fn(f64) -> f32, &'a dyn Fn(f64) -> bool);

/// 点の数の置き場は、ほかの点までの隔たり（の 2 乗）が、自分の点までの何倍より遠いか
const CLEAR: f32 = 1.7;

/// 引き出し線で離して書く名前の数（差が平均から離れた順）
const LED: usize = 8;
/// 45 度の線の名のために、右に空ける幅
const LINE_NAME: f32 = 38.;

impl Draw<'_> {
    /// 行の種類が多くて切れた答えのとき（管理図は並びの順なので、先頭の分だけになる）。
    pub(super) fn few_rows(&self) -> String {
        // 並びの始めが日付なら、残るのは古い方（「先頭の」だけだと、いまの分に見えた）
        let part = if panel::is_time_dim(&self.d["dims"]["rows"][0]) { "古い方の" } else { "先頭の" };
        self.d["truncated"]["rows"].as_u64().map_or(String::new(), |k| format!("{} 種類のうち{part}分", fmt::num(k as f64)))
    }

    /// 列の種類が多くて切れた答えのとき（答えは並びの先頭の列だけなので、日付なら古い方だけになる）。
    pub(super) fn few_cols(&self) -> String {
        let all = self.d["truncated"]["cols"].as_u64().filter(|n| *n > 0);
        let old = panel::is_time_dim(&self.d["dims"]["cols"][0]);
        match (all, truthy(&self.p["_many"]), old) {
            (None, ..) => String::new(),
            (_, true, true) => OLD_COLS.to_string(),
            (_, true, _) => SOME_COLS.to_string(),
            (Some(all), ..) => {
                let came = series::col_leaves(self.d).len();
                format!("列は{} {} / {} 種類だけ", if old { "古い方の" } else { "先頭の" }, fmt::num(came as f64), fmt::num(all as f64))
            }
        }
    }

    /// 管理限界の字（UCL 93.83 など）のために、右に空ける幅。
    fn limit_room(&self, lims: &[&Limits]) -> f32 {
        let texts = lims.iter().flat_map(|l| l.rows()).filter(|x| x.1.is_finite()).map(|(k, v)| format!("{k} {}", self.nf.nf(v)));
        texts.map(|t| self.wide(&t, self.fs, true)).fold(0., f32::max) + 12.
    }

    /// 点の印: ふつうは白い丸か塗った丸・限界の外は赤い ◆・続く所は橙の ■。戻りは当たりの半径。
    fn mark(&mut self, (x, y): (f32, f32), flag: Flag, (color, op): (u32, f32), o: f32) -> f32 {
        match flag {
            Flag::Fine => {
                let (tone, d) = (Tone::Raw(color), o * 2.);
                let title = String::new();
                self.out.marks.push(Mark::Box { x: x - o, y: y - o, w: d, h: d, r: o, tone, op, key: None, title, styled: false });
                o
            }
            Flag::Run => {
                self.fill((x - 4., y - 4., 8., 8.), Tone::Raw(self.sign(WARN, false)), 1.);
                4.5
            }
            Flag::Out => {
                let k = 6.;
                let pts = vec![(x, y - k), (x + k, y), (x, y + k), (x - k, y)];
                self.out.marks.push(Mark::Area { pts, tone: Tone::Raw(self.sign(ALERT, false)), op: 1. });
                5.5
            }
        }
    }

    /// 軸・中心線と管理限界・点をつなぐ線・点・値の字。戻りは、範囲の外の知らせと、書けない数の知らせ。
    /// title … 図の左の上の名（上下に 2 つ並べる図だけ）。
    fn run_chart(&mut self, fr: &Frame, r: &(f64, f64, Vec<f64>), pts: &[Pt], lim: &Limits, title: &str) -> (String, &'static str) {
        self.word(title, (fr.x0, fr.y0 - 8.), fr.iw(), At::Start, Tone::Ink);
        let named = fr.x0 + if title.is_empty() { 0. } else { self.wide(title, self.fs, true) + 6. };
        self.span_axis(fr, r);
        self.line(vec![(fr.x0, fr.y1), (fr.x1, fr.y1)], Tone::Base, 1.);
        let y = |v: f64| fr.y1 - fr.ih() * frac_of(v, r.0, r.1);
        let inside = |v: f64| v >= r.0 - EPS && v <= r.1 + EPS;
        let gw = fr.iw() / pts.len().max(1) as f32;
        let x = |i: usize| fr.x0 + gw * (i as f32 + 0.5);
        let gone = self.limits(fr, lim, &y, &inside);
        let color = self.main_color();
        let at: Vec<(f32, f32)> = pts.iter().enumerate().map(|(i, p)| (x(i), y(p.v))).collect();
        // 範囲の外の点は描かないので、線もそこで切る
        for run in pts.iter().zip(&at).collect::<Vec<_>>().split(|p| !inside(p.0.v)).filter(|x| x.len() > 1) {
            self.line(run.iter().map(|p| *p.1).collect(), Tone::Raw(color), if gw < 5. { 1.2 } else { 1.8 });
        }
        // 点が込み合う図では、ふつうの点を小さくし、さらに込めば線だけにする（知らせる点は、いつも描く）
        // 並べた図では、点の数によらず同じ小さい点（図ごとに白抜きと塗りが混ざった）
        let small = gw < 9. || truthy(&self.p["_many"]);
        for (p, at) in pts.iter().zip(&at).filter(|x| inside(x.0.v)) {
            let o = match p.flag {
                Flag::Fine if gw < 5. => 2.,
                Flag::Fine if small => {
                    self.dot(*at, 1.8, Tone::Raw(color));
                    2.
                }
                Flag::Fine => {
                    self.dot(*at, 3.4, Tone::Raw(color));
                    self.dot(*at, 1.8, Tone::Surface);
                    3.4
                }
                f => self.mark(*at, f, (color, 1.), 3.4),
            };
            self.out.zones.push(Zone { key: Some(p.key.clone()), ..Zone::new(Area::Dot(at.0, at.1, o), p.tip.clone()) });
        }
        let missed = if self.top || self.inside { self.values(fr, pts, &at, (lim, &y, &inside), named) } else { false };
        // 外れの点が軸の範囲の外なら、その数を言う（図にも字にも残らなかった）
        let lost = pts.iter().filter(|p| p.flag == Flag::Out && !inside(p.v)).count();
        let past = match lost {
            0 if pts.iter().any(|p| !inside(p.v)) => super::OUTSIDE.to_string(),
            k if k > 0 && !truthy(&self.p["_many"]) => format!("軸の範囲の外に ◆ が {k} 点"),
            0 => String::new(),
            _ => super::OUTSIDE.to_string(),
        };
        (notes(&[&past, &beyond(&gone)]), if missed { UNTOLD } else { "" })
    }

    /// 点と線の色: どの図も同じ青（注意の橙・限界の赤と見分けられる。並べた設備の色も使わない）。色の組を選んでいれば、その 1 つ目。
    fn main_color(&self) -> u32 {
        let pal = look::base_colors(self.p);
        let color = if look::palette_of(&self.p["fmt"]).is_some() { pal[0] } else { pal[2.min(pal.len() - 1)] };
        self.sign(color, false)
    }

    /// 目安の基準線: はじめの色（赤）のままなら、管理限界の赤と分けて濃い灰に（同じ赤の破線で、限界と見分けが付かなかった）。
    /// 値の字がよけられるように、点より先に置く。戻りは線の説明（点の説明より後ろに足す）。
    fn aims(&mut self, fr: &Frame, y: impl Fn(f64) -> f32, near: &[[f32; 4]]) -> Vec<Zone> {
        let had = self.out.zones.len();
        self.refs(fr, y, near);
        self.out.refs.iter_mut().filter(|r| r.color == REF_ALERT).for_each(|r| r.color = AIM);
        self.out.zones.split_off(had)
    }

    /// 中心線と管理限界の線、右の端の名（重なる名は上下へ逃がす）。戻りは、軸の範囲の外で描いていない線の名。
    fn limits(&mut self, fr: &Frame, lim: &Limits, y: &dyn Fn(f64) -> f32, inside: &dyn Fn(f64) -> bool) -> Vec<&'static str> {
        let (rows, gone): (Vec<_>, Vec<_>) = lim.rows().into_iter().filter(|x| x.1.is_finite()).partition(|x| inside(x.1));
        let mut low = f32::MIN;
        let room = 13. * (rows.len().max(1) - 1) as f32;
        for (i, (k, v)) in rows.iter().enumerate() {
            let (at, color) = (y(*v), if *k == "CL" { CENTER } else { ALERT });
            let ink = self.sign(color, true);
            let color = self.sign(color, false);
            if *k == "CL" {
                self.line(vec![(fr.x0, at), (fr.x1, at)], Tone::Raw(color), 1.4);
            } else {
                dash_runs(&[(fr.x0, at), (fr.x1, at)], 6., 4.).into_iter().for_each(|l| self.line(l, Tone::Raw(color), 1.4));
            }
            // 下に残る名の分を空けて置く
            let ty = (at + 4.).max(low + 13.).min(fr.y1 + 4. - room + 13. * i as f32);
            low = ty;
            let t = format!("{k} {}", self.nf.nf(*v));
            self.out.zones.push(Zone::new(Area::Line(fr.x0, at, fr.x1, at), format!("{k}: {}", fmt::num(*v))));
            let w = self.w - fr.x1 - 4.;
            self.word(t, (fr.x1 + 6., ty), w, At::Start, Tone::Raw(ink));
        }
        gone.into_iter().map(|x| x.0).collect()
    }

    /// 点の値の字: 知らせる点から先に、線・限界の線・ほかの字に掛からない所へ。書けない数があれば true。named … 図の名の右の端。
    fn values(&mut self, fr: &Frame, pts: &[Pt], at: &[(f32, f32)], (lim, y, inside): Scale, named: f32) -> bool {
        let fs = self.fs;
        let lines: Vec<f32> = lim.rows().iter().filter(|x| x.1.is_finite()).map(|x| y(x.1)).collect();
        // 目安の基準線と、その名（この図の枠に引く物だけ）
        let aims: Vec<[f32; 4]> = self
            .out
            .refs
            .iter()
            .filter(|r| r.at >= fr.y0 - 1. && r.at <= fr.y1 + 1.)
            .flat_map(|r| [[fr.x0, fr.x1, r.at - 1.5, r.at + 1.5], [r.tx - r.tw, r.tx, r.ty - fs, r.ty + 2.]])
            .collect();
        let mut order: Vec<usize> = (0..pts.len()).filter(|i| inside(pts[*i].v)).collect();
        // 知らせる点 → いちばん大きい数・小さい数 → ほか
        // （同じ値がいくつもあれば、初めの 1 点だけ。どの点も同じ値の図で、全部の点に数が載った）
        let end = |high: bool| {
            let far = |a: f64, b: f64| if high { a > b } else { a < b };
            order.iter().copied().reduce(|a, b| if far(pts[b].v, pts[a].v) { b } else { a })
        };
        let ends = [end(true), end(false)];
        let plain = |i: usize| !ends.contains(&Some(i));
        order.sort_by_key(|i| (pts[*i].flag != Flag::Out, pts[*i].flag != Flag::Run, plain(*i)));
        // 点が込み合う図で折れ線の脇へ寄せると、隣の ◆ に重なる
        let packed = at.len() > 1 && at[1].0 - at[0].0 < 9.;
        // 字の白い縁が、ほかの ◆ の角も欠かないように
        let signs: Vec<(usize, [f32; 4])> =
            order.iter().filter(|i| pts[**i].flag == Flag::Out).map(|i| (*i, around((at[*i].0, at[*i].1, 7.5)))).collect();
        let mut placed: Vec<[f32; 4]> = vec![[fr.x0, named, fr.y0 - 18., fr.y0]];
        let mut words: Vec<(String, f32, f32, f32, bool)> = Vec::new();
        for i in &order {
            // 込み合う図と並べた図では、知らせる点と両端の数だけ（すぐ隣の山の数に見えた・図ごとに数の付き方がまちまちだった）
            if (packed || truthy(&self.p["_many"])) && pts[*i].flag == Flag::Fine && plain(*i) {
                continue;
            }
            let (px, py) = at[*i];
            let t = self.lf.tag(pts[*i].v);
            let half = self.wide(&t, fs, true) / 2. + 1.;
            let mid = px.clamp(fr.x0 + half, (fr.x1 - half).max(fr.x0 + half));
            // 字の幅に掛かる折れ線だけを見る（点は横の並びの順）
            let near = |l: f32, r: f32| {
                let from = at.partition_point(|p| p.0 < l).saturating_sub(1);
                &at[from..(at.partition_point(|p| p.0 <= r) + 1).min(at.len())]
            };
            let free = |(cx, ty): &(f32, f32), tight: bool| {
                let (cx, ty) = (*cx, *ty);
                // 離して置く数が、点と、中心線・管理限界の線をまたがない（反対側の値に見える）
                let mid = ty - fs / 2.;
                let across = |l: &f32| (*l > mid.min(py)) && (*l < mid.max(py));
                // 隣の点が、自分の点と同じくらい近い所にも置かない（隣の点の数に見える）。込み合う図の ◆ は、ほかの ◆ とだけ比べる
                let far = |p: &(f32, f32)| (p.0 - cx).powi(2) + (p.1 - mid).powi(2);
                let own = far(&(px, py));
                let taken = match packed && pts[*i].flag == Flag::Out {
                    true => signs.iter().any(|(k, _)| k != i && far(&at[*k]) <= own * CLEAR),
                    false => near(cx - half - 24., cx + half + 24.).iter().any(|p| *p != (px, py) && far(p) <= own * CLEAR),
                };
                let b = [cx - half, cx + half, ty - fs, ty + 2.];
                let over = |o: &[f32; 4]| b[0] < o[1] && o[0] < b[1] && b[2] < o[3] && o[2] < b[3];
                ty - fs >= fr.y0 - 18.
                    && ty <= fr.y1 - 2.
                    && cx - half >= fr.x0
                    && cx + half <= fr.x1 + 1.
                    && !placed.iter().chain(&aims).chain(signs.iter().filter(|x| x.0 != *i).map(|x| &x.1)).any(over)
                    && !lines.iter().any(across)
                    && !taken
                    && !lines.iter().any(|l| *l > b[2] - 1. && *l < b[3] + 1.)
                    && !if tight {
                        touches(near(b[0], b[1]), (cx, ty - 4.), half - 6., fs - 6.)
                    } else {
                        touches(near(b[0] - 9., b[1] + 9.), (cx, ty), half - 2., fs)
                    }
            };
            // 上 → 下 → 右 → 左 → 斜め → 少し離れた上と下。空かなければ、折れ線のすぐ脇にも
            let (beside, y) = (half + 8., py + fs * 0.36);
            let below = py + fs;
            let spots = [
                (mid, py - 8.),
                (mid, py + fs + 7.),
                (px + beside, y),
                (px - beside, y),
                (px + beside - 2., below),
                (px - beside + 2., below),
                (px + beside - 2., py - 4.),
                (px - beside + 2., py - 4.),
                (mid, py - 20.),
                (mid, py + fs + 19.),
            ];
            // それでも空かなければ書かずに、数の無い点があると言う（限界の線を切って載せると、線が消えて見えた）
            let spot = spots.iter().find(|x| free(x, false)).or_else(|| spots.iter().find(|x| !packed && free(x, true)));
            if let Some((cx, ty)) = spot.copied() {
                placed.push([cx - half - 2., cx + half + 2., ty - fs, ty + 2.]);
                words.push((t, cx, ty, half * 2., pts[*i].flag == Flag::Fine && plain(*i)));
            }
        }
        let missed = words.len() < order.len();
        // ふつうの点の数が半分も入らないなら、知らせる点と両端の数だけに（1 つだけ残った数は、選ばれたわけが分からない）
        let all = order.iter().filter(|i| pts[**i].flag == Flag::Fine && plain(**i)).count();
        let few = words.iter().filter(|x| x.4).count() * 2 < all;
        words.retain(|x| !few || !x.4);
        for (t, x, y, w, _) in words {
            self.word(t, (x, y), w + 2., At::Middle, Tone::Value);
        }
        missed
    }

    /// 縦 = 横 + off の線（枠の中だけ）と、端の名。戻りは、点の名がよける所（線の上）と、枠の中を通らないので描いていない線の名。
    fn slopes(&mut self, fr: &Frame, r: &(f64, f64, Vec<f64>), lines: &[(f64, &'static str)]) -> (Vec<(f32, f32, f32)>, Vec<&'static str>) {
        let at = |x: f64, y: f64| (fr.x0 + fr.iw() * frac_of(x, r.0, r.1), fr.y1 - fr.ih() * frac_of(y, r.0, r.1));
        let (mut clear, mut gone) = (Vec::new(), Vec::new());
        let (mut over, mut beside): (Vec<_>, Vec<_>) = Default::default();
        for (off, name) in lines.iter().copied() {
            let (a, b) = (r.0.max(r.0 - off), r.1.min(r.1 - off));
            if a >= b {
                gone.push(name);
                continue;
            }
            let (p, q) = (at(a, a + off), at(b, b + off));
            let main = off == 0. && name == "45°";
            let color = if main { CENTER } else { ALERT };
            let (ink, color) = (self.sign(color, true), self.sign(color, false));
            if main {
                self.line(vec![p, q], Tone::Raw(color), 1.4);
            } else {
                dash_runs(&[p, q], 6., 4.).into_iter().for_each(|l| self.line(l, Tone::Raw(color), 1.4));
            }
            clear.extend(along(p, q));
            if off > 0. { &mut over } else { &mut beside }.push((name, ink, q));
        }
        // 上の辺で終わる線の名は上に・右の辺で終わる線の名は右に。近ければ、左へ・下へ逃がす
        over.sort_by(|a, b| b.2 .0.total_cmp(&a.2 .0));
        // 右の「45°」との間も空ける
        let mut edge = fr.x1 - 4.;
        for (name, color, q) in over {
            let w = self.wide(name, self.fs, true) + 2.;
            let x = (q.0 + w / 2.).min(edge);
            self.word(name, (x, fr.y0 - 4.), w + 2., At::End, Tone::Raw(color));
            clear.extend(over_word(x - w, x, fr.y0 - 8.));
            edge = x - w - 4.;
        }
        beside.sort_by(|a, b| a.2 .1.total_cmp(&b.2 .1));
        let mut low = f32::MIN;
        for (name, color, q) in beside {
            let y = (q.1 + 4.).max(low + 13.);
            self.word(name, (fr.x1 + 4., y), LINE_NAME - 4., At::Start, Tone::Raw(color));
            clear.extend(over_word(fr.x1 + 4., fr.x1 + 4. + self.wide(name, self.fs, true), y - 4.));
            low = y;
        }
        (clear, gone)
    }
}

#[cfg(test)]
mod tests {
    use super::super::{drawn, words};
    use super::*;
    use serde_json::json;

    /// 点の数として書いた字。
    fn value_words(p: &Plot) -> Vec<&super::super::Word> {
        p.marks.iter().filter_map(|m| if let Mark::Word(w) = m { (w.tone == Tone::Value).then_some(w) } else { None }).collect()
    }

    fn series_of(vals: &[f64]) -> Value {
        let days: Vec<String> = (0..vals.len()).map(|i| format!("L{i:03}")).collect();
        let cells: Vec<Value> = days.iter().zip(vals).map(|(k, v)| json!({"r": [k], "c": [], "v": [v]})).collect();
        json!({"dims": {"rows": [{"column": "ロット番号", "part": ""}], "cols": []}, "measures": [{"agg": "avg", "column": "厚さ"}],
            "orders": [days], "cells": cells})
    }

    /// 縦軸の範囲を決めて線だけが外へ出たときも、どの線を描いていないかを言う（断り無く消えて、限界の無い図に見えた）。
    #[test]
    fn lines_beyond_the_axis_are_told() {
        let vals = [10., 12., 11., 10., 13., 11.];
        let show = |f: Value| drawn(&json!({"visual": "control", "fmt": f}), &series_of(&vals), (600., 300.)).1;
        assert!(!show(json!({})).contains("範囲の外"));
        let note = show(json!({"ymin": 9, "ymax": 14}));
        assert!(note.contains("UCL と LCL の線は範囲の外") && !note.contains(super::super::OUTSIDE), "{note}");
    }

    /// 空きのある図では、ふつうの点の数も、上と下のほかに横と斜めへ置く（折れ線の谷の数が、空きがあるのに書かれなかった）。
    #[test]
    fn plain_numbers_find_room_beside_the_line() {
        let vals = [35., 23., 34., 26., 37., 28., 36., 32., 38., 30., 34., 27., 33.];
        let (p, note) = drawn(&json!({"visual": "control", "fmt": {"labels": "top"}}), &series_of(&vals), (760., 260.));
        let ws = words(&p);
        let lost: Vec<f64> = vals.iter().copied().filter(|v| !ws.iter().any(|w| w.0 == fmt::num(*v))).collect();
        assert!(lost.is_empty(), "{lost:?} {note}");
    }

    /// 群が 25 より大きいときの係数は、表の続きになる（n=50 の答えは統計の本の d2=4.498・d3=0.652 から）。
    #[test]
    fn factors_go_on_beyond_the_table() {
        let near = |a: f64, b: f64| (a - b).abs() < 0.012;
        let (a, b) = (factors(25), factors(26));
        assert!(near(a.0, b.0) && near(a.1, b.1) && near(a.2, b.2) && b.0 < a.0, "{a:?} {b:?}");
        let (a2, d3, d4) = factors(50);
        assert!((a2 - 0.0943).abs() < 0.0005 && near(d3, 0.565) && near(d4, 1.435), "{a2} {d3} {d4}");
    }

    /// 同じ値だけの並びは、足し算の揺れで平均がずれても、続く所にも限界の外にもしない。
    #[test]
    fn equal_values_are_on_the_center() {
        for (v, n) in [(0.1, 10), (0.35, 20), (1234567.1, 30)] {
            let vals = vec![v; n];
            let cl = mean(&vals);
            assert!(!runs(&vals, cl).contains(&true), "{v}");
        }
    }

    /// 数が全部は書けない図でも、いちばん大きい数・小さい数は書き、書けない点があることを言う。低い図では R の図を畳んで知らせる。
    #[test]
    fn the_largest_and_smallest_numbers_stay() {
        // 限界の外ではない（散らばりが大きい）大きい数・小さい数。書く順が左からだけだと、隣の数に取られる
        let vals: Vec<f64> = (0..60)
            .map(|i| match i {
                21 => 31.,
                40 => 9.,
                _ => [10., 30.][i % 2],
            })
            .collect();
        let (p, note) = drawn(&json!({"visual": "control", "fmt": {"labels": "top"}}), &series_of(&vals), (420., 220.));
        let t = words(&p);
        assert!(["31", "9"].iter().all(|k| t.iter().any(|w| w.0 == *k)), "{:?}", t.iter().map(|w| w.0).collect::<Vec<_>>());
        assert!(note.contains(UNTOLD), "{note}");
        assert!(super::super::fit_note(note, 480., &|t, fs, _| t.chars().count() as f32 * fs * 0.8).contains("指すと出ます"));
    }

    fn tips(p: &Plot) -> Vec<&str> {
        p.zones.iter().map(|z| z.text.as_str()).collect()
    }

    /// 群の範囲がどれも 0 のときは限界を引かない（前は、平均から少しでも離れた点を全部「限界の外」にしていた）。
    #[test]
    fn no_limits_without_spread() {
        let l = Limits::new_from(0., (0.5, 0.5, 0.5), &[0.3, 0.5, 1.]);
        assert!([0.3, 0.5, 1.].iter().all(|v| !l.out(*v)));
        assert_eq!(l.reach(&[0.3, 0.5, 1.]), (0.3, 1.));
        assert_eq!(l.rows().iter().filter(|x| x.1.is_finite()).map(|x| x.0).collect::<Vec<_>>(), ["CL"]);
        assert!(Limits::new_from(0.1, (0.5, 0.8, 0.2), &[0.3]).out(1.));
    }

    /// 並び順の決まらない（空欄）の点は、線にも限界の計算にも入れず、除いたと言う。
    #[test]
    fn a_blank_place_is_left_out_of_the_line() {
        let v = [10., 11., 10., 11., 10., 11.];
        let mut d = series_of(&[v.as_slice(), &[99.]].concat());
        d["orders"][0][6] = json!("");
        d["cells"][6]["r"] = json!([""]);
        let (p, note) = drawn(&json!({"visual": "control", "fmt": {}}), &d, (600., 300.));
        assert!(note.contains(NO_PLACE), "{note}");
        assert!(tips(&p).contains(&"CL: 10.5"), "{:?}", tips(&p));
        assert!(!tips(&p).iter().any(|t| t.contains("99")), "{:?}", tips(&p));
    }

    /// σ は隣どうしの差の平均 ÷ 1.128・限界の外は ◆ で知らせる。
    #[test]
    fn points_beyond_three_sigma_are_told() {
        let mut v = vec![10., 11., 10., 11., 10., 11., 10., 11., 10., 11.];
        v[5] = 30.;
        let (p, note) = drawn(&json!({"visual": "control", "fmt": {}}), &series_of(&v), (600., 300.));
        let mean = v.iter().sum::<f64>() / 10.;
        let sigma = v.windows(2).map(|w| (w[1] - w[0]).abs()).sum::<f64>() / 9. / 1.128;
        assert!(tips(&p).contains(&format!("UCL: {}", fmt::num(mean + 3. * sigma)).as_str()), "{:?}", tips(&p));
        assert!(v[5] > mean + 3. * sigma);
        assert!(tips(&p).contains(&"L005: 30（管理限界の外）"));
        assert!(note.starts_with("◆＝管理限界の外（1 点）"), "{note}");
        assert!(note.contains(NO_LCL), "0 より小さい値が無い数の、0 未満の下の限界: {note}");
        assert!(!words(&p).iter().any(|w| w.0.starts_with("LCL")));
    }

    /// 中心線の同じ側に 9 点以上続く所だけを ■ で知らせる（8 点では知らせない）。
    #[test]
    fn nine_on_one_side_is_a_run() {
        let v = |n: usize| [vec![1.; n], vec![-1.; n]].concat();
        assert_eq!(runs(&v(9), 0.), vec![true; 18]);
        assert_eq!(runs(&v(8), 0.), vec![false; 16]);
        assert_eq!(runs(&[0.; 12], 0.), vec![false; 12]);
    }

    /// X̄-R の限界は、群の大きさの平均で決まる係数と R の平均から。
    #[test]
    fn xbar_limits_come_from_the_ranges() {
        let mut d = series_of(&[10., 12., 11., 10.]);
        let b = |k: usize, m: f64, r: f64| json!({"r": [format!("L{k:03}")], "n": 5, "mean": m, "min": m - r / 2., "max": m + r / 2.});
        d["box"] = json!("厚さ");
        d["boxes"] = json!([b(0, 10., 2.), b(1, 14., 2.), b(2, 11., 2.), b(3, 10., 2.)]);
        let (p, note) = drawn(&json!({"visual": "xbar", "fmt": {}}), &d, (600., 360.));
        let t = tips(&p);
        assert!(t.contains(&format!("UCL: {}", fmt::num(11.25 + 0.577 * 2.)).as_str()), "{t:?}");
        assert!(t.contains(&format!("UCL: {}", fmt::num(2.114 * 2.)).as_str()), "{t:?}");
        assert!(t.contains(&"L001: 厚さ の群の平均 14（n=5）（管理限界の外）"));
        assert!(note.contains("群の大きさは 5"), "{note}");
        // 上の線は線の印で引く（重ねる字を残さない）
        assert!(words(&p).iter().any(|w| w.0 == "厚さ の X（群の平均）"));
        // 低い枠では平均の図だけにし、範囲の図のことを言う
        let (p, note) = drawn(&json!({"visual": "xbar", "fmt": {}}), &d, (300., 110.));
        assert!(!words(&p).iter().any(|w| w.0.starts_with("R（")) && note.contains(NO_LOW), "{note}");
        // 縦軸の最小が値の全部より上でも、目盛りは違う数で並ぶ
        let (p, note) = drawn(&json!({"visual": "xbar", "fmt": {"ymin": 100}}), &d, (600., 360.));
        assert!(words(&p).iter().filter(|w| w.0 == "100").count() == 1 && note.contains(RANGE_UP), "{note}");
    }

    /// 値が 1 つの群は除いて数を言い、群の大きさがまちまちなら限界が目安だと言う。描かない範囲の図の外れは、図の名に添える。
    #[test]
    fn groups_of_one_and_uneven_groups_are_told() {
        let mut d = series_of(&[10., 12., 11., 10., 9.]);
        let b =
            |k: usize, n: usize, r: f64| json!({"r": [format!("L{k:03}")], "n": n, "mean": 10., "min": 10. - r / 2., "max": 10. + r / 2.});
        d["box"] = json!("厚さ");
        d["boxes"] = json!([b(0, 4, 1.), b(1, 6, 1.), b(2, 1, 0.), b(3, 5, 9.), b(4, 5, 1.)]);
        let (_, note) = drawn(&json!({"visual": "xbar", "fmt": {}}), &d, (600., 360.));
        assert!(note.contains("値が 1 つだけの群（1）は除いています"), "{note}");
        assert!(note.contains("群の大きさは 4〜6（限界は平均の 5 で引いた目安）"), "{note}");
        // 狭い図では短い言い方で残し、並べた図では大きさを言わずに断る
        let brief = |w: f32| {
            let wide = |t: &str, fs: f32, _: bool| t.chars().map(|c| if c.is_ascii() { 0.58 } else { 1. }).sum::<f32>() * fs;
            super::super::fit_note(note.clone(), w, &wide)
        };
        assert!(brief(560.).contains("限界は n=5 の目安"), "{}", brief(560.));
        // もっと狭くても、除いた群の数は残す（半分近くの日が無いことが分からなかった）
        assert!(brief(500.).contains("1 つだけの群 1 は除外"), "{}", brief(500.));
        assert!(drawn(&json!({"visual": "xbar", "_many": true, "fmt": {}}), &d, (600., 360.)).1.contains(ROUGH));
        let (p, _) = drawn(&json!({"visual": "xbar", "fmt": {}}), &d, (300., 110.));
        assert!(words(&p).iter().any(|w| w.0.ends_with("R の外れ 1 点")), "{:?}", words(&p));
    }

    /// 点が 10 以下では、どんなに外れた点も差の平均±3σ を超えないので、「外の点はありません」と言わない。散らばりが 0 なら帯を引かない。
    #[test]
    fn few_points_cannot_be_judged() {
        let of = |ys: &[f64]| {
            let mut d = series_of(&vec![0.; ys.len()]);
            d["measures"] = json!([{"agg": "avg", "column": "A"}, {"agg": "avg", "column": "B"}]);
            for (i, x) in d["cells"].as_array_mut().unwrap().iter_mut().enumerate() {
                x["v"] = json!([i as f64, i as f64 + ys[i]]);
            }
            drawn(&json!({"visual": "diag45", "fmt": {}}), &d, (360., 300.))
        };
        let far = |n: usize| (0..n).map(|i| if i == 0 { 50. } else { 0. }).collect::<Vec<_>>();
        assert!(of(&far(10)).1.contains(CANT_TELL), "{}", of(&far(10)).1);
        assert!(of(&far(11)).1.starts_with("◆＝帯の外（1 点）"), "{}", of(&far(11)).1);
        let (p, note) = of(&[1.; 12]);
        assert!(note.contains(NO_BAND) && !words(&p).iter().any(|w| w.0 == "＋3σ"), "{note}");
    }

    /// 数を書くために、中心線や管理限界の線を切らない（限界の線が消えて見えた）。書けない数があることは言う。
    #[test]
    fn numbers_do_not_cut_the_limits() {
        let vals: Vec<f64> = (0..14).map(|i| 10. + (i % 2) as f64).collect();
        let show = |top: i64, h: f32| {
            let p = json!({"visual": "control", "fmt": {"labels": "top", "ymin": 0, "ymax": top}});
            let (p, note) = drawn(&p, &series_of(&vals), (420., h));
            let lines: Vec<f32> = p.zones.iter().filter_map(|z| if let Area::Line(_, y, ..) = z.area { Some(y) } else { None }).collect();
            for (t, y) in value_words(&p).into_iter().map(|w| (&w.text, w.y)) {
                assert!(lines.iter().all(|l| *l <= y - 12. || *l >= y + 2.), "{top} {h}: {t} が線に載った");
            }
            (p, note)
        };
        for top in [14, 17, 20, 25, 30] {
            (0..12).for_each(|i| drop(show(top, 140. + 15. * i as f32)));
        }
        let (p, note) = show(40, 220.);
        let cut = |m: &&Mark| matches!(m, Mark::Box { tone: Tone::Surface, r, .. } if *r == 0.);
        let n = p.marks.iter().filter(cut).count();
        assert!(n == 0 && note.contains(UNTOLD), "{n} {note}");
    }

    /// 込み合う図の ◆ の数は、ほかの ◆ に掛からず、ほかの ◆ の数にも見えない所へ。並べた図は、知らせる点と両端の数だけ。
    #[test]
    fn numbers_keep_off_the_other_signs() {
        let high = [20, 21, 22, 40, 42, 60, 61, 80, 83, 84];
        let vals: Vec<f64> = (0..100).map(|i| if high.contains(&i) { 9. } else { 1. + (i % 2) as f64 * 0.2 }).collect();
        let value = |p: &Plot| value_words(p).iter().map(|w| (w.x, w.y)).collect::<Vec<(f32, f32)>>();
        for w in (0..30).map(|i| 500. + 10. * i as f32) {
            let p = json!({"visual": "control", "fmt": {"labels": "top"}});
            let (p, _) = drawn(&p, &series_of(&vals), (w, 260.));
            let dots: Vec<(f32, f32)> =
                p.zones.iter().filter_map(|z| if let Area::Dot(x, y, _) = z.area { Some((x, y)) } else { None }).collect();
            let signs: Vec<(f32, f32)> = high.iter().map(|i| dots[*i]).collect();
            let near = value(&p).into_iter().filter(|x| signs.iter().any(|s| (x.1 - 6. - s.1).abs() < 34.)).collect::<Vec<_>>();
            assert!(near.len() >= 4, "{w}: {near:?}");
            for (x, y) in near {
                let mut far: Vec<f32> = signs.iter().map(|s| (s.0 - x).hypot(s.1 - y + 6.)).collect();
                far.sort_by(f32::total_cmp);
                assert!(far[1] > far[0] * 1.28, "{w}: {far:?}");
            }
        }
        let p = json!({"visual": "control", "_many": true, "fmt": {"labels": "top"}});
        assert!(value(&drawn(&p, &series_of(&[3., 5., 4., 6., 5., 4., 5.]), (400., 200.)).0).len() <= 2);
    }

    /// 低い 45 度線管理図でも、右の空きに差の平均と帯の外の数を書く。
    #[test]
    fn a_low_diagonal_tells_the_gap_beside_it() {
        let cells: Vec<Value> =
            (0..12).map(|i| json!({"r": [format!("L{i}")], "c": [], "v": [i, i as f64 * 1.1 + (i % 3) as f64]})).collect();
        let lots: Vec<String> = (0..12).map(|i| format!("L{i}")).collect();
        let d = json!({"dims": {"rows": [{"column": "ロット番号", "part": ""}], "cols": []}, "orders": [lots], "cells": cells,
            "measures": [{"agg": "avg", "column": "A"}, {"agg": "avg", "column": "B"}]});
        let has = |w: f32, h: f32| {
            let p = drawn(&json!({"visual": "diag45", "fmt": {}}), &d, (w, h)).0;
            let t = words(&p);
            ["差の平均（縦−横）", "帯の外", "差の σ", "点の数"].map(|k| t.iter().any(|x| x.0 == k))
        };
        assert_eq!(has(490., 95.), [true, true, true, false]);
        assert_eq!(has(300., 95.), [false; 4]);
        assert_eq!(has(700., 300.), [true; 4]);
    }

    /// 日付の行が切れたら古い方だけと言い、ふつうの数は半分も入らなければ書かず、狭い X̄-R でも限界が目安だと言う。
    #[test]
    fn narrow_charts_still_say_what_matters() {
        let mut d = series_of(&(0..40).map(|i| 10. + ((i * 37) % 23) as f64).collect::<Vec<_>>());
        let show = |d: &Value, w: f32| drawn(&json!({"visual": "control", "fmt": {"labels": "top"}}), d, (w, 160.));
        let few = series_of(&[1.48, 1.08, 1.36, 1.69, 1.34, 1.1, 0.87, 1.51, 0.73, 1.01, 1.49, 1.18, 0.94]);
        let sizes = (0..16).flat_map(|i| (0..16).map(move |k| (360. + 20. * i as f32, 80. + 8. * k as f32)));
        let n: Vec<usize> =
            sizes.map(|s| value_words(&drawn(&json!({"visual": "control", "fmt": {"labels": "top"}}), &few, s).0).len()).collect();
        assert!(n.iter().all(|n| *n <= 2 || *n * 2 >= 11) && n.iter().any(|n| *n > 2), "{n:?}");
        d["truncated"] = json!({"rows": 2100});
        assert!(show(&d, 900.).1.contains("2,100 種類のうち先頭の分"));
        d["dims"]["rows"][0]["part"] = json!("date");
        assert!(show(&d, 900.).1.contains("2,100 種類のうち古い方の分"));
        let long = format!("{OUT_IS}（3 点）・{UNTOLD}・群の大きさは 2〜90（限界は平均の 36 で引いた目安）・{NO_LOW}");
        let wide = |t: &str, fs: f32, _: bool| t.chars().map(|c| if c.is_ascii() { 0.58 } else { 1. }).sum::<f32>() * fs;
        let t = super::super::fit_note(long, 520., &wide);
        assert!(t.contains("限界は目安"), "{t}");
    }

    /// 描いていない ◆ の読み方は出さず、軸の範囲の外だと言う（空の図に ◆ の読み方だけが残った）。
    #[test]
    fn signs_off_the_axis_are_not_explained() {
        let mut vals = vec![1., 1.1, 1., 1.1, 1., 1.1, 1., 1.1, 1.];
        vals.push(5.);
        let p = |many: bool| json!({"visual": "control", "_many": many, "fmt": {"ymin": 10, "ymax": 20}});
        let of = |many: bool| drawn(&p(many), &series_of(&vals), (400., 200.)).1;
        assert!(!of(true).contains(OUT_IS) && of(true).contains(super::super::OUTSIDE), "{}", of(true));
        assert!(!of(false).contains(OUT_IS) && of(false).contains("軸の範囲の外に ◆ が 1 点"), "{}", of(false));
    }

    /// 数は、自分の点がいちばん近い所にだけ置き、限界の内の点の数を限界の外へ出さない。目安の基準線にも載せない。
    #[test]
    fn numbers_stay_with_their_own_points() {
        let vals = [18., 25., 23., 20., 32., 21., 26., 32., 28., 22., 27., 27., 21., 38., 12., 24.];
        for (w, h) in [(430., 150.), (560., 190.), (900., 300.)] {
            let p = json!({"visual": "control", "fmt": {"labels": "top", "refs": [{"value": 24}]}});
            let (p, _) = drawn(&p, &series_of(&vals), (w, h));
            let dots: Vec<(f32, f32)> = p
                .zones
                .iter()
                .filter_map(|z| match z.area {
                    Area::Dot(x, y, _) => Some((x, y)),
                    _ => None,
                })
                .collect();
            assert_eq!(dots.len(), vals.len());
            let goal = p.refs[0].at;
            let mut seen = 0;
            for (t, x, y) in p.marks.iter().filter_map(|m| match m {
                Mark::Word(x) if x.tone == Tone::Value => Some((x.text.as_str(), x.x, x.y - 5.5)),
                _ => None,
            }) {
                let near = (0..dots.len()).min_by(|a, b| {
                    let d = |i: usize| (dots[i].0 - x).powi(2) + (dots[i].1 - y).powi(2);
                    d(*a).total_cmp(&d(*b))
                });
                assert_eq!(t, format!("{}", vals[near.unwrap()]), "{w}: いちばん近い点の数");
                assert!((goal - y).abs() > 6., "{w}: {t} が基準線に載った");
                seen += 1;
            }
            assert!(seen >= 5, "{w}: {seen}");
        }
    }

    /// 並べた図でも、線の無いわけを言う（字に 0 があり、図ごとの数と間違えて落としていた）。
    #[test]
    fn small_charts_say_why_a_line_is_missing() {
        let p = json!({"visual": "control", "_many": true, "fmt": {}});
        let of = |v: &[f64]| drawn(&p, &series_of(v), (300., 200.)).1;
        assert!(of(&[1.; 9]).split('・').any(|x| x == NO_LIMITS_MANY && crate::model::plot::warns(x)));
        assert!(of(&[1., 5., 2., 6., 1., 4.]).split('・').any(|x| x == NO_LCL_XR && crate::model::plot::warns(x)));
    }

    /// 軸の範囲の外に出た ◆ は、図に出ないので数を言う。
    #[test]
    fn hidden_outliers_are_told() {
        let mut v = vec![1., 2., 1., 2., 1., 2., 1., 2.];
        v.push(40.);
        let (_, note) = drawn(&json!({"visual": "control", "fmt": {"ymax": 10}}), &series_of(&v), (600., 300.));
        assert!(note.starts_with("軸の範囲の外に ◆ が 1 点"), "{note}");
    }

    /// 管理限界の内の数は、限界の線の外側に書かない。
    #[test]
    fn numbers_stay_on_their_side_of_the_limits() {
        for (seed, h) in (0..6).flat_map(|s| (0..30).map(move |i| (s, 110. + 8. * i as f32))) {
            let v: Vec<f64> = (0..14).map(|i| 20. + ((i * (7 + seed) + seed) % 13) as f64).collect();
            let p = drawn(&json!({"visual": "control", "fmt": {"labels": "top"}}), &series_of(&v), (560., h)).0;
            let line = |z: &Zone| {
                Some((z.text.rsplit(' ').next()?.parse::<f64>().ok()?, if let Area::Line(_, y, ..) = z.area { y } else { None? }))
            };
            let lines: Vec<(f64, f32)> = p.zones.iter().filter_map(line).collect();
            assert!(lines.len() >= 2, "{lines:?}");
            for w in value_words(&p) {
                let v: f64 = w.text.parse().unwrap();
                let wrong = lines.iter().find(|l| (v - l.0).abs() > 0.05 && (v > l.0) != (w.y - w.fs / 2. < l.1));
                assert!(wrong.is_none(), "{seed} {h}: {v} が線 {wrong:?} の反対側");
            }
        }
    }

    /// 込み合って名の書けない点は、離れた空きへ引き出し線で書く。
    #[test]
    fn crowded_names_are_led_out() {
        let mut d = series_of(&[0.; 8]);
        d["measures"] = json!([{"agg": "avg", "column": "A"}, {"agg": "avg", "column": "B"}]);
        for (i, x) in d["cells"].as_array_mut().unwrap().iter_mut().enumerate() {
            x["v"] = json!([100. + i as f64 * 1.5, 20. + (i * 5 % 8) as f64 * 0.3]);
        }
        let (p, note) = drawn(&json!({"visual": "diag45", "fmt": {"labels": "top"}}), &d, (520., 320.));
        let names = words(&p).iter().filter(|w| w.0.starts_with('L')).count();
        // 重なった点の名（同じ所から出る線になる）だけは、残ることがある
        assert!(names >= 7, "{names} {note}");
    }

    /// 45 度線管理図は縦と横の目盛りが同じ（正方形）で、線の名が重ならない。
    #[test]
    fn both_axes_of_the_diagonal_are_alike() {
        let pair = |i: usize| (i as f64, i as f64 + if i.is_multiple_of(2) { 0.1 } else { -0.1 });
        let mut d = series_of(&[0.; 20]);
        d["measures"] = json!([{"agg": "avg", "column": "A"}, {"agg": "avg", "column": "B"}]);
        for (i, x) in d["cells"].as_array_mut().unwrap().iter_mut().enumerate() {
            x["v"] = json!([pair(i).0, pair(i).1]);
        }
        let (p, note) = drawn(&json!({"visual": "diag45", "fmt": {}}), &d, (360., 300.));
        let at = |t: &str| words(&p).iter().find(|w| w.0 == t).map(|w| (w.1, w.2)).unwrap_or_else(|| panic!("{t}"));
        assert!(at("−3σ").1 - at("45°").1 >= 12.9, "線の名が重なる");
        assert!(note.starts_with("帯の外の点はありません"), "{note}");
        let line = |m: &Mark| if let Mark::Line { pts, .. } = m { Some((pts[0], pts[pts.len() - 1])) } else { None };
        let slope = p.marks.iter().filter_map(line).find(|(a, b)| a.0 != b.0 && a.1 != b.1).unwrap();
        assert!(((slope.1 .0 - slope.0 .0) + (slope.1 .1 - slope.0 .1)).abs() < 0.5, "45 度でない: {slope:?}");
    }
}

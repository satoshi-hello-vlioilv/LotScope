//! 図の、指の下の物と説明（段 G2c-4h-2。今の画面の hitOf・LG_TIPS）。置き場は描いた物と同じ所を、描くときに控える。

use super::pick::Press;
use super::steps::{avg_wait, waits};
use super::{lt_text, pd_text, Item, Lane, Layout, Lot, Role, Scene, L};
use crate::model::fmt::num;
use crate::model::gantt::{day_text, hm};
use crate::model::panel::s;

/// 糸に触れたとみなす近さ
const NEAR: f32 = 3.;

/// ロットの中の物
#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    Bead { r: [f32; 4], n: usize, batch: Option<String> },
    Thread { p: [f32; 4], curve: bool, from: usize },
    Wait { x: f32, y: f32, from: usize },
}

/// ロットのほかの物
#[derive(Clone, Copy, Debug, PartialEq)]
enum Side {
    Lane(usize),
    Avg(usize),
    AvgHead,
    PdHead,
    /// 最初のキーの値の字（その値のロットの番号）
    Head(usize),
    All,
    Hidden(usize),
    /// 目盛りの帯（なぞると拡大）
    Plot,
}

/// 描いた物の置き場。lots … ロットの中の物（描いたロットの番号・工程・形）
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hits {
    lots: Vec<(usize, usize, Part)>,
    sides: Vec<([f32; 4], Side)>,
    keys: Vec<String>,
    /// 目盛りの帯の高さ（縦に送る図では、帯の物はここまで）
    ax: f32,
    /// 上に描いた順（選んだロットが後）
    order: Vec<usize>,
    /// 図の左右の端・選んでいない糸を描いたか
    span: (f32, f32),
    threads: bool,
}

/// 指の下の物（番号。同じ物なら同じ値）
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum At {
    Lot(usize),
    Side(usize),
}

fn inside([x, y, w, h]: [f32; 4], (px, py): (f32, f32)) -> bool {
    px >= x && px <= x + w && py >= y && py <= y + h
}

/// 点と糸の近さ（滑らかな糸は、描くときと同じ曲線を短い線に分けて）
fn thread_near([x0, y0, x1, y1]: [f32; 4], curve: bool, (px, py): (f32, f32)) -> bool {
    if px < x0.min(x1) - super::CURVE || px > x0.max(x1) + super::CURVE || py < y0.min(y1) - NEAR || py > y0.max(y1) + NEAR {
        return false;
    }
    let at = |t: f32| {
        if !curve {
            return (x0 + (x1 - x0) * t, y0 + (y1 - y0) * t);
        }
        let dx = ((x1 - x0) / 2.).max(super::CURVE);
        let (a, b, c, d) = ((1. - t).powi(3), 3. * t * (1. - t).powi(2), 3. * t * t * (1. - t), t.powi(3));
        (a * x0 + b * (x0 + dx) + c * (x1 - dx) + d * x1, (a + b) * y0 + (c + d) * y1)
    };
    let n = if curve { 24 } else { 1 };
    (0..n).any(|i| {
        let ((ax, ay), (bx, by)) = (at(i as f32 / n as f32), at((i + 1) as f32 / n as f32));
        let (dx, dy) = (bx - ax, by - ay);
        let t = (((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0., 1.);
        (px - ax - dx * t).hypot(py - ay - dy * t) <= NEAR
    })
}

impl Hits {
    pub(super) fn add(&mut self, lot: usize, step: usize, part: Part) {
        self.lots.push((lot, step, part));
    }

    /// 指の下の物。棒と ▲ を先に、次に糸（まとめた帯では、隠れた作業の糸が見えている棒の真ん中から出る）。band … 留めた目盛りの帯の上か
    pub fn at(&self, p: (f32, f32), band: bool) -> Option<At> {
        let side = || {
            self.sides
                .iter()
                .rposition(|(r, s)| inside(*r, p) && (!band || !matches!(s, Side::Lane(_) | Side::Avg(_) | Side::Hidden(_))))
                .map(At::Side)
        };
        if band || p.1 < self.ax || p.0 < self.span.0 || p.0 > self.span.1 {
            return side();
        }
        let rank = |lot: usize| self.order.iter().position(|k| *k == lot).unwrap_or(0);
        let find = |hit: &dyn Fn(&Part, usize) -> bool| {
            let mut best: Option<(usize, usize)> = None;
            for (i, (lot, _, part)) in self.lots.iter().enumerate() {
                if hit(part, *lot) && best.is_none_or(|b| (rank(*lot), i) >= b) {
                    best = Some((rank(*lot), i));
                }
            }
            best.map(|b| At::Lot(b.1))
        };
        let solid = |part: &Part, _: usize| match part {
            Part::Bead { r, .. } => inside(*r, p),
            Part::Wait { x, y, .. } => inside([x - 6., y - 6., 12., 12.], p),
            Part::Thread { .. } => false,
        };
        let line = |part: &Part, _: usize| self.threads && matches!(part, Part::Thread { p: q, curve, .. } if thread_near(*q, *curve, p));
        // 隠れた作業の印は棒の上の余白にある
        let cov = self.sides.iter().rposition(|(r, s)| matches!(s, Side::Hidden(_)) && inside(*r, p)).map(At::Side);
        find(&solid).or(cov).or_else(|| find(&line)).or_else(side)
    }

    /// 押したときにすること（ロットの物だけ）
    pub fn press(&self, at: At) -> Option<Press> {
        let At::Lot(i) = at else { return None };
        let (lot, _, part) = self.lots.get(i)?;
        let key = self.keys.get(*lot)?.clone();
        Some(match part {
            Part::Bead { batch: Some(b), .. } => Press::Bead(b.clone(), key),
            _ => Press::Lot(key),
        })
    }

    /// 描いた順の、前（-1）か次（1）のロット。選んでいなければ最初
    pub fn next(&self, focus: &str, by: i32) -> Option<String> {
        let last = self.keys.len().checked_sub(1)?;
        let to = self.keys.iter().position(|k| k == focus).map_or(0, |i| (i as i32 + by).clamp(0, last as i32) as usize);
        self.keys.get(to).cloned()
    }

    /// 触れている間に浮かせるロットの番号（描いた順の番号）
    pub(super) fn hot(&self, sc: &Scene, l: &Layout, at: At) -> Vec<usize> {
        match at {
            At::Lot(i) => self.lots.get(i).map(|x| x.0).into_iter().collect(),
            At::Side(i) => match self.sides.get(i) {
                Some((_, Side::Head(li))) => {
                    let head = &sc.all[*li].parts[0];
                    (0..l.lots.len()).filter(|k| sc.all[l.lots[*k]].parts[0] == *head).collect()
                }
                _ => vec![],
            },
        }
    }

    /// 描いた物を入れ終えた後に、ロットのほかの物の置き場を足す
    pub(super) fn finish(&mut self, sc: &Scene, l: &Layout, (lanes, head, over): (&[Lane], &[Item], &[Item]), lots: &[Lot], threads: bool) {
        let xr = sc.xr() as f32;
        self.ax = sc.ax;
        self.span = (sc.lw, xr);
        self.threads = threads || lots.iter().any(|l| l.on);
        self.keys = lots.iter().map(|l| l.key.clone()).collect();
        let mut order: Vec<usize> = (0..lots.len()).collect();
        order.sort_by_key(|k| lots[*k].on);
        self.order = order;
        self.sides.push(([sc.lw, 0., sc.tw, sc.ax - 2.], Side::Plot));
        for (i, x) in lanes.iter().enumerate() {
            self.sides.push(([0., x.y, sc.lw, x.h], Side::Lane(i)));
            if sc.rw > 0. {
                self.sides.push(([xr, x.y, sc.rw + 10., x.h], Side::Avg(i)));
            }
        }
        for it in head {
            match it {
                Item::ExpAll { y, w, .. } => self.sides.push(([6., *y, *w, 20.], Side::All)),
                Item::Text { x, y, role: Role::Key, text, .. } => {
                    let w = (sc.measure)(text, 11., true);
                    if let Some(li) = l.lots.iter().find(|i| sc.all[**i].parts[0].ends_with(text.as_str())) {
                        self.sides.push(([*x, y - 11., w, 15.], Side::Head(*li)));
                    }
                }
                Item::Text { x, y, role: Role::Head | Role::HeadSub, text, at, .. } => {
                    let w = (sc.measure)(text, 11., true);
                    let x = if *at == crate::model::gantt::At::End { x - w } else { *x };
                    let side = if text.contains('日') { Side::PdHead } else { Side::AvgHead };
                    self.sides.push(([x, y - 11., w, 15.], side));
                }
                _ => {}
            }
        }
        let mut n = 0;
        for it in over {
            match it {
                Item::Hidden { x, y, w, .. } => self.sides.push(([x - w / 2., y - 12., *w, 12.], Side::Hidden(0))),
                Item::Text { role: Role::Hidden, text, .. } => {
                    n = text.trim_start_matches('+').parse().unwrap_or(n);
                    if let Some((_, Side::Hidden(k))) = self.sides.last_mut() {
                        *k = n;
                    }
                }
                _ => {}
            }
        }
    }

    /// 触れている物の説明（1 行目は太字）
    pub(super) fn tip(&self, sc: &Scene, l: &Layout, lanes: &[Lane], at: At) -> Vec<String> {
        match at {
            At::Lot(i) => self.lots.get(i).map(|x| lot_tip(sc, l, x)).unwrap_or_default(),
            At::Side(i) => self.sides.get(i).map(|x| side_tip(sc, l, lanes, x.1)).unwrap_or_default(),
        }
    }
}

/// ロットの名乗り（キーの列 値・…）
fn who(sc: &Scene, l: &L) -> String {
    let part = |(i, k): (usize, &String)| format!("{k} {}", l.parts.get(i).filter(|p| !p.is_empty()).map_or("（空欄）", |p| p));
    sc.keys.iter().enumerate().map(part).collect::<Vec<_>>().join("・")
}

fn lead(l: &L) -> String {
    if l.state == "open" {
        return "リードタイム: 最後の工程の作業終了が分からない".into();
    }
    let run = if l.state == "run" { "（作業中。いままで）" } else { "" };
    format!("リードタイム {}{run}（工程 {}・待ち {}）", lt_text(l.lead), lt_text(l.busy), lt_text(l.wait))
}

fn lot_tip(sc: &Scene, l: &Layout, (k, step, part): &(usize, usize, Part)) -> Vec<String> {
    let lot = &sc.all[l.lots[*k]];
    let st = &lot.steps[*step];
    let eq = |i: usize| sc.name(lot.steps[i].eq);
    let leg = |from: usize| format!("{} → {} の待ち", eq(from), eq(*step));
    match part {
        Part::Bead { n, .. } => {
            let label = if st.label.is_empty() { String::new() } else { format!("（{}）", st.label) };
            let until = match st.end {
                _ if st.run => "いま（作業中）".into(),
                None => format!("（{}）", if st.why.is_empty() { "作業終了の記録なし" } else { &st.why }),
                Some(e) => {
                    let day = if day_text(e) == day_text(st.from) { String::new() } else { format!("{} ", day_text(e)) };
                    format!("{day}{}（{}）", hm(e), lt_text(Some((e - st.from) / 60.)))
                }
            };
            let mut out =
                vec![format!("{}・{}{label}", who(sc, lot), eq(*step)), format!("{} {}〜{until}", day_text(st.from), hm(st.from))];
            if *n > 1 {
                out.push(format!("同じ作業に {n} ロット（押すと全部を選ぶ）"));
            }
            out.push(lead(lot));
            out
        }
        Part::Thread { from, .. } => {
            let wait = lot.steps[*from].end.map(|e| ((st.from - e) / 60.).max(0.));
            vec![who(sc, lot), format!("{} {}", leg(*from), lt_text(wait))]
        }
        Part::Wait { from, .. } => {
            let (w, avg) = (waits(lot)[*step], avg_wait(sc, st.eq));
            let more = w.zip(avg).map(|(w, a)| w - a);
            vec![
                who(sc, lot),
                format!("▲ {} {}", leg(*from), lt_text(w)),
                format!("{} の前の平均の待ち {} より {} 長い", eq(*step), lt_text(avg), lt_text(more)),
            ]
        }
    }
}

/// 平均処理日量の説明（設備ごとに: 作業の回数 ÷ 換算稼働日〈稼働直 ÷ 1 日の直数〉）
fn per_day(sc: &Scene, lane: usize) -> Vec<String> {
    let of = |i: usize| {
        let e = &sc.eqs[i];
        let n = |k: &str| e[k].as_f64().map_or("0".into(), num);
        if e["perDay"].is_number() {
            return format!(
                "{}: 作業 {} 回 ÷ 換算稼働日 {} 日（稼働直 {} ÷ 1 日の直数 {}）＝ {}",
                s(e, "name"),
                n("charges"),
                n("opDays"),
                n("shiftsOn"),
                n("spd"),
                pd_text(e["perDay"].as_f64())
            );
        }
        let why = if crate::model::slice::truthy(&e["spd"]) {
            "この期間に稼働した直がありません"
        } else {
            "勤務体系が無いので出せません"
        };
        format!("{}: {why}（作業 {} 回）", s(e, "name"), n("charges"))
    };
    let head = format!("平均処理日量 {} 回/日（時間の重なる作業は 1 回）", pd_text(sc.stat(lane).2));
    std::iter::once(head).chain(sc.members(lane).into_iter().filter(|i| *i < sc.eqs.len()).map(of)).collect()
}

fn side_tip(sc: &Scene, l: &Layout, lanes: &[Lane], side: Side) -> Vec<String> {
    let lines = |xs: &[&str]| xs.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    match side {
        Side::Lane(i) => {
            let lane = sc.lanes[i];
            let mut out = vec![sc.lane_name(lane).to_string()];
            let open = lanes[i].head.iter().find_map(|x| if let Item::Exp { open, .. } = x { Some(*open) } else { None });
            match open {
                Some(open) => {
                    let c = super::conc(sc, l, lane);
                    out.push(if c > 1 { format!("同時 {c} ＝ 同じ時刻に動いていた作業の最大の数") } else { "時刻の近い作業があります".into() });
                    let how = if open {
                        "広げています: 同じ時刻の作業を段に分けて（押すとまとめる）"
                    } else {
                        "まとめています: 1 本に重ね、後に始まった作業が上（押すと広げる）"
                    };
                    out.push(how.into());
                }
                None => out.push(format!("流れの {} 番目の工程", i + 1)),
            }
            let m = sc.members(lane);
            if m.len() > 1 {
                out.push(format!("設備: {}", m.iter().map(|i| sc.name(*i)).collect::<Vec<_>>().join("・")));
            }
            out
        }
        Side::Avg(i) => {
            let lane = sc.lanes[i];
            let (avg, wait, _) = sc.stat(lane);
            let n: f64 = sc.members(lane).iter().filter_map(|i| sc.eqs.get(*i)).map(|e| e["lots"].as_f64().unwrap_or(0.)).sum();
            let wait = if i > 0 { format!("・その前の平均の待ち {}", lt_text(wait)) } else { String::new() };
            let mut out = vec![sc.lane_name(lane).to_string(), format!("1 工程の平均の作業 {}{wait}（{} ロット）", lt_text(avg), num(n))];
            out.extend(per_day(sc, lane));
            out
        }
        Side::AvgHead => lines(&["工程ごとの平均", "1 工程の作業の時間と、その工程の前の待ち（前の工程の作業終了〜作業開始）"]),
        Side::PdHead => lines(&[
            "平均処理日量",
            "対象期間に 1 日あたり何回作業したか（時間の重なる作業は 1 回〈1 チャージ〉。集計の値「ロット数」は同じ作業開始の行を 1 と数える）",
            "作業の回数 ÷ 換算稼働日（稼働した直の数 ÷ 1 日の直数。稼働した直 ＝ 作業開始のある直）",
        ]),
        Side::Head(li) => vec![
            format!("{} {}", sc.keys[0], sc.all[li].parts[0]),
            "字の位置は、この値の最初のロットの作業開始".into(),
            "触れている間、この値のロットを全部浮かせます".into(),
        ],
        Side::All if !l.folded.is_empty() => {
            lines(&["すべて広げる", "同時の作業のある設備を全部、段に分けて広げます", "設備名を押すと 1 つずつ（この画面のあいだだけ）"])
        }
        Side::All => lines(&["すべてまとめる", "同時の作業のある設備を全部、1 本にまとめます", "設備名を押すと 1 つずつ（この画面のあいだだけ）"]),
        Side::Plot => vec![
            if sc.range.zoomed() { format!("拡大中: {}", super::zoom_text(sc)) } else { "時刻の目盛り".into() },
            "なぞると、その範囲に拡大します".into(),
            "ホイールで拡大・縮小、ダブルクリックで元の範囲".into(),
        ],
        Side::Hidden(n) => vec![
            format!("隠れた作業 {n}"),
            "まとめた帯で、後に始まった作業の下に全部が隠れています".into(),
            "押すと、この設備を広げます".into(),
        ],
    }
}

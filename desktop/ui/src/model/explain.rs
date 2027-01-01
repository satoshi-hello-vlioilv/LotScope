//! 計算の考え方（段 G6-3）: 表の計算を、仮の発生設備から下流へ「たどり直して」見せる。ここは選ぶ物・説明の字・場面の元になる値。
//!
//! 数は窓の中身の計算結果だけを使う（`origins`・`processes`）。場面を組むのは `explainscene`。
//! 左のメニューは計算の起点（仮の発生設備）、上の行は見る工程。見る工程を動かしても計算は変わらない。

use super::calccol::View;
use super::fmt::upto;
use serde_json::Value;

/// 候補ロール 1 本。
#[derive(Clone, Debug)]
pub struct Roll {
    pub name: String,
    pub place: String,
    pub across: f64,
    reference: String,
}

/// 工程 1 つ（計算結果の processes の 1 行）。
#[derive(Clone, Debug)]
pub struct Proc {
    pub no: i64,
    pub name: String,
    pub found: bool,
    /// たどり直しの対象か
    trace: bool,
    /// 作業後の全長（m）・板厚・板幅（mm）・横の条数・内径（mm）
    pub len: f64,
    pub thick: f64,
    pub width: f64,
    pub slit: f64,
    pub bore: f64,
    pub off_front: f64,
    pub off_back: f64,
    pub off_auto: bool,
    /// 設備マスタの巻取方向・ライン方向
    pub rewind: String,
    pub line: String,
    pub pitch_in: f64,
    pub pitch_out: f64,
    pub across_in: f64,
    pub across_out: f64,
    pub rolls: Vec<Roll>,
}

fn n(v: &Value) -> f64 {
    v.as_f64().or_else(|| v.as_str().and_then(|t| t.trim().parse().ok())).unwrap_or(0.)
}

fn t(v: &Value) -> String {
    v.as_str().unwrap_or("").trim().to_string()
}

fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], |l| l)
}

impl Proc {
    fn of(p: &Value) -> Proc {
        let roll = |r: &Value| Roll {
            name: t(&r["name"]),
            place: t(&r["location"]),
            across: n(&r["diameter_max_mm"]),
            reference: t(&r["reference"]),
        };
        Proc {
            no: p["no"].as_i64().unwrap_or(0),
            name: t(&p["equipment"]),
            found: p["equipment_flag"] == 2,
            trace: p["trace"].as_object().is_some_and(|o| !o.is_empty()),
            len: n(&p["after_length_m"]),
            thick: n(&p["thickness"]),
            width: n(&p["width"]),
            slit: n(&p["horizontal_split"]).max(1.),
            bore: n(&p["inner_diameter_mm"]),
            off_front: n(&p["total_off_front_m"]),
            off_back: n(&p["total_off_back_m"]),
            off_auto: p["off_back_source"] == "auto",
            rewind: t(&p["rewind_master"]),
            line: t(&p["line_direction"]),
            pitch_in: n(&p["pitch_in_mm"]),
            pitch_out: n(&p["pitch_out_mm"]),
            across_in: n(&p["diameter_in_mm"]),
            across_out: n(&p["diameter_out_mm"]),
            rolls: list(&p["roll_candidates"]).iter().map(roll).collect(),
        }
    }

    /// 巻き替えない工程（焼鈍）か。
    pub fn annealing(&self) -> bool {
        self.name.starts_with("AN")
    }

    /// ロールの跡の対象か（ピッチ）。
    pub fn rolled(&self) -> bool {
        !self.annealing() && self.pitch_out > 0.
    }

    /// 巻いたコイルの外径（mm。内径・全長・板厚から）。
    pub fn outer(&self) -> f64 {
        let r = self.bore / 2.;
        2. * (r * r + self.len.max(0.) * self.thick * 1000. / std::f64::consts::PI).sqrt()
    }

    /// 板の全部の幅（横に分けた条を合わせた幅。mm）。
    pub fn full_width(&self) -> f64 {
        self.width * self.slit
    }
}

/// 汚れ 1 か所（頭から何 m・肉厚 何 mm）。
#[derive(Clone, Copy, Debug)]
pub struct Mark {
    pub head: f64,
    pub wall: f64,
}

/// 仮の発生設備から下流へたどり直した 1 工程。
#[derive(Clone, Debug)]
pub struct Step {
    pub no: i64,
    name: String,
    pub a_end: String,
    /// 2 か所の間隔（m）と、発生時の何倍か
    pub gap: f64,
    pub ratio: f64,
    pub marks: [Mark; 2],
    pub edge: f64,
    thick: f64,
    off: (f64, f64),
    off_auto: bool,
    first: bool,
    found: bool,
}

/// 仮の発生設備 1 つ。
#[derive(Clone, Debug)]
pub struct Origin {
    pub no: i64,
    name: String,
    soil_a: f64,
    inner: (f64, f64, f64),
    around: f64,
    thick: f64,
    predicted: f64,
    actual: f64,
    pub agree: Option<f64>,
    pub good: bool,
    pub steps: Vec<Step>,
}

impl Origin {
    fn of(o: &Value) -> Origin {
        let mark = |m: &Value| Mark { head: n(&m["from_head_m"]), wall: n(&m["wall_mm"]) };
        let step = |s: &Value| Step {
            no: s["no"].as_i64().unwrap_or(0),
            name: t(&s["equipment"]),
            a_end: t(&s["a_end"]),
            gap: n(&s["spacing_m"]),
            ratio: n(&s["ratio_to_origin"]),
            marks: [mark(&s["marks"][0]), mark(&s["marks"][1])],
            edge: n(&s["edge_trim_mm"]),
            thick: n(&s["thickness"]),
            off: (n(&s["off_front_m"]), n(&s["off_back_m"])),
            off_auto: s["off_back_source"] == "auto",
            first: s["is_origin"] == true,
            found: s["is_found"] == true,
        };
        Origin {
            no: o["no"].as_i64().unwrap_or(0),
            name: t(&o["equipment"]),
            soil_a: n(&o["soil_a_m"]),
            inner: (n(&o["inner_length_m"]), n(&o["inner_thickness_mm"]), n(&o["inner_diameter_mm"])),
            around: n(&o["circumference_m"]),
            thick: n(&o["thickness"]),
            predicted: n(&o["predicted_m"]),
            actual: n(&o["actual_m"]),
            agree: o["agreement_percent"].as_f64(),
            good: o["match"] == true,
            steps: list(&o["steps"]).iter().map(step).collect(),
        }
    }
}

/// 左のメニューの 1 つ。
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub no: i64,
    pub rank: String,
    pub name: String,
    pub sub: String,
    pub value: String,
    pub on: bool,
    /// 一致（誤差内）
    pub good: bool,
    pub found: bool,
}

/// 左のメニュー。
pub struct Menu {
    pub head: &'static str,
    pub sub: &'static str,
    pub items: Vec<Item>,
    pub note: String,
}

/// 説明の表の行の色。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tone {
    Plain,
    Origin,
    Found,
}

/// 説明の 1 段（\u{1} で囲んだ所は太い字）。
pub enum Part {
    Text(String),
    Table(Vec<&'static str>, Vec<(Tone, Vec<String>)>),
    /// 小さな注
    Small(String),
    List(Vec<String>),
}

/// 右の説明。
pub struct Doc {
    pub title: String,
    pub sub: String,
    /// 番号を振る段
    pub steps: Vec<Vec<Part>>,
    /// 結論（誤差内か）
    pub verdict: Option<(String, bool)>,
}

fn bold(t: String) -> String {
    format!("\u{1}{t}\u{1}")
}

/// 見せる中身（計算結果と、選んだ起点・見ている工程）。
pub struct Story {
    pub view: View,
    /// 計算した全部の工程（前の工程・前工程までのオフを引く）
    pub all: Vec<Proc>,
    /// 並べる工程（上流 → 下流）
    pub stations: Vec<Proc>,
    origins: Vec<Origin>,
    /// 仮の発生設備（転写だけ）
    pub origin: Option<Origin>,
    /// 汚れ位置 B もあるか（実測と比べられる）
    judged: bool,
    likely: Option<i64>,
    tolerance: f64,
    found_thick: f64,
    pub pitch: f64,
    /// 見ている工程
    pub now: i64,
}

/// まだ見せる物が無いときの案内と、説明。
pub fn empty(result: Option<&Value>) -> (Vec<&'static str>, Doc) {
    let says = match result {
        None => vec!["ロットを検索すると、ここに計算の考え方を 3D で表示します。"],
        Some(_) => vec![
            "汚れ位置 A を入れると、発見設備から上流へさかのぼって各設備での混入位置を求め、",
            "仮の発生設備から発見設備までの汚れの広がりをここに表示します。",
        ],
    };
    let steps = [
        "使うのは発見設備の汚れ位置 A だけ。上流へさかのぼると、各設備で「内側から何 m・肉厚何 mm」の所に混入していたはずかが分かる。",
        "そこで混入したなら、その巻きの 1 周 ＝ π ×（内径 ＋ 2 × 肉厚）だけ離れた所へ汚れが写る。",
        "下流では巻き替えのたびに頭と尾が入れ替わり、前後のオフ・両エッジが落とされ、2 か所の間隔は板厚に反比例して広がる。",
        "発見設備で予測されるラップ長さが、実測 |B − A| と誤差内で一致する設備が発生設備の候補。",
    ];
    let steps = steps.into_iter().map(|s| vec![Part::Text(s.into())]).collect();
    (says, Doc { title: "考え方".into(), sub: String::new(), steps, verdict: None })
}

impl Story {
    /// 計算結果から。picked は利用者が選んだ仮の発生設備、seen は見ていた工程。見せる物が無ければ None。
    pub fn of(r: &Value, view: View, picked: Option<i64>, seen: Option<i64>, tolerance: f64) -> Option<Story> {
        let all: Vec<Proc> = list(&r["processes"]).iter().map(Proc::of).collect();
        let pick = |f: &dyn Fn(&Proc) -> bool| {
            let mut l: Vec<Proc> = all.iter().filter(|p| f(p)).cloned().collect();
            l.sort_by_key(|p| p.no);
            l
        };
        let mut s = Story {
            view,
            stations: vec![],
            origins: vec![],
            origin: None,
            judged: r["soil_positions_ready"] == true,
            likely: r["likely_origin_no"].as_i64(),
            tolerance,
            found_thick: n(&r["found_thickness_mm"]),
            pitch: n(&r["inputs"]["found_pitch_mm"]),
            now: 0,
            all: vec![],
        };
        if view == View::Pitch {
            s.stations = pick(&|p| !p.name.is_empty());
            let found = s.stations.iter().find(|p| p.found).or(s.stations.first())?.no;
            s.now = seen.filter(|no| s.stations.iter().any(|p| p.no == *no)).unwrap_or(found);
        } else {
            s.origins = r["origins"].as_object()?.values().map(Origin::of).collect();
            if r["soil_a_ready"] != true || s.origins.is_empty() {
                return None;
            }
            s.stations = pick(&|p| p.trace);
            // 利用者が選んだ設備だけを覚える。選んでいなければ最も確からしい設備、B が無ければ発見設備の 1 つ上流から
            let have = |no: &i64| s.origins.iter().any(|o| o.no == *no);
            let no = picked.filter(have).or(s.likely).or(s.origins.iter().map(|o| o.no).max())?;
            s.origin = s.origins.iter().find(|o| o.no == no).cloned();
            s.now = no;
        }
        s.all = all;
        Some(s)
    }

    pub fn proc(&self, no: i64) -> Option<&Proc> {
        self.all.iter().find(|p| p.no == no)
    }

    /// 見る工程を 1 つずつ動かす（端では止まる）。
    pub fn beside(&self, by: i64) -> i64 {
        let at = self.stations.iter().position(|p| p.no == self.now).unwrap_or(0) as i64;
        self.stations[(at + by).clamp(0, self.stations.len() as i64 - 1) as usize].no
    }

    /// 仮の発生設備から発見設備までの工程（順に追う道）。
    pub fn path(&self) -> Vec<i64> {
        self.origin.as_ref().map_or(vec![], |o| o.steps.iter().map(|s| s.no).collect())
    }

    /// 見る工程の選び。
    pub fn views(&self) -> Vec<(i64, String)> {
        let first = self.origin.as_ref().map(|o| o.no);
        let word = |p: &Proc| match () {
            _ if Some(p.no) == first => "（仮の発生）",
            _ if p.found => "（発見）",
            _ => "",
        };
        self.stations.iter().map(|p| (p.no, format!("{} {}{}", p.no, p.name, word(p)))).collect()
    }

    pub fn menu(&self) -> Menu {
        let tol = upto(self.tolerance, 1);
        if self.view == View::Pitch {
            let item = |p: &Proc| Item {
                no: p.no,
                rank: p.no.to_string(),
                name: format!("{}{}", p.name, if p.found { "（発見）" } else { "" }),
                sub: match () {
                    _ if !p.rolled() => "対象外（焼鈍）".into(),
                    _ if p.pitch_in > 0. => format!("入側 {}・出側 {} mm", upto(p.pitch_in, 0), upto(p.pitch_out, 0)),
                    _ => format!("出側 {} mm", upto(p.pitch_out, 0)),
                },
                value: if p.rolled() { format!("{} 本", p.rolls.len()) } else { "―".into() },
                on: p.no == self.now,
                good: false,
                found: p.found,
            };
            return Menu {
                head: "工程",
                sub: "候補ロールの数（押すとその工程を見る）",
                items: self.stations.iter().map(item).collect(),
                note: format!(
                    "出側ピッチ ＝ 発見ピッチ × 発見板厚 ÷ その工程の板厚。径（ピッチ ÷ π）が ±{tol} % に入るロールを候補にします。"
                ),
            };
        }
        // 一致率の高い順（B が無ければ上流から）
        let mut l: Vec<&Origin> = self.origins.iter().collect();
        if self.judged {
            l.sort_by(|a, b| b.agree.unwrap_or(-1.).total_cmp(&a.agree.unwrap_or(-1.)));
        } else {
            l.sort_by_key(|o| o.no);
        }
        let now = self.origin.as_ref().map(|o| o.no);
        let item = |(i, o): (usize, &Origin)| Item {
            no: o.no,
            rank: if self.judged { i as i64 + 1 } else { o.no }.to_string(),
            name: format!("{} {}", o.no, o.name),
            sub: if Some(o.no) == self.likely { "最有力".into() } else { String::new() },
            value: o.agree.map_or(String::new(), |a| format!("{}%{}", upto(a, 1), if o.good { " ✓" } else { "" })),
            on: Some(o.no) == now,
            good: o.good,
            found: false,
        };
        let note = if self.judged {
            "一致率の高い順（✓ は誤差内）。表の行を押しても切り替わります。"
        } else {
            "汚れ位置 B を入れると一致率の高い順に並び、最有力を選びます。"
        };
        Menu {
            head: "仮の発生設備",
            sub: "計算の起点（押すと切り替え）",
            items: l.into_iter().enumerate().map(item).collect(),
            note: note.into(),
        }
    }

    pub fn doc(&self) -> Doc {
        match &self.origin {
            Some(o) => self.origin_doc(o),
            None => self.pitch_doc(),
        }
    }

    fn origin_doc(&self, o: &Origin) -> Doc {
        let b = |v: f64, d: usize, unit: &str| bold(format!("{} {unit}", upto(v, d)));
        let Some(found) = o.steps.last() else { return empty(None).1 };
        let row = |s: &Step| {
            let mut off = vec![];
            if s.off.0 > 0. {
                off.push(format!("前{}", upto(s.off.0, 1)));
            }
            if s.off.1 > 0. {
                off.push(format!("後{}{}", upto(s.off.1, 1), if s.off_auto { "*" } else { "" }));
            }
            let off = if off.is_empty() { "―".into() } else { off.join(" ") };
            let edge = if s.edge > 0. { format!("各 {}", upto(s.edge, 1)) } else { "―".into() };
            let tone = match () {
                _ if s.found => Tone::Found,
                _ if s.first => Tone::Origin,
                _ => Tone::Plain,
            };
            (tone, vec![format!("{} {}", s.no, s.name), s.a_end.clone(), off, edge, upto(s.thick, 3), upto(s.gap, 3)])
        };
        let (around, thick) = (upto(o.around, 3), upto(o.thick, 3));
        let mut spread = vec![
            Part::Text(format!(
                "下流では巻き替えのたびに頭と尾が入れ替わり（A 側の端が頭⇄尾）、前後のオフと両エッジが落とされ、2 か所の間隔は {around} × {thick} ÷ その工程の板厚 に広がる。"
            )),
            Part::Table(vec!["工程", "A側の端", "オフ m", "両エッジ mm", "板厚 mm", "間隔 m"], o.steps.iter().map(row).collect()),
        ];
        if o.steps.iter().any(|s| s.off_auto && s.off.1 > 0.) {
            spread.push(Part::Small("* 後オフはエンドバックの自動値（前工程との重量差から）".into()));
        }
        let at = self.proc(found.no).map_or(found.thick, |p| p.thick);
        let steps = vec![
            vec![Part::Text(format!(
                "発見設備の汚れ位置 A ＝ {}（頭から）。上流へさかのぼると、{} では内側（頭）から {}・肉厚 {} の所に混入していたはず。",
                b(o.soil_a, 2, "m"),
                o.name,
                b(o.inner.0, 1, "m"),
                b(o.inner.1, 1, "mm")
            ))],
            vec![Part::Text(format!(
                "その巻きの 1 周 ＝ π ×（内径 {} ＋ 2 × {}）＝ {}。1 周先の巻きへ写り、汚れは 2 か所になる。",
                upto(o.inner.2, 0),
                upto(o.inner.1, 1),
                b(o.around, 3, "m")
            ))],
            spread,
            vec![Part::Text(format!(
                "発見設備 {} では {around} × {thick} ÷ {} ＝ ラップ長さ {} になるはず（表の転写距離と同じ）。",
                found.name,
                upto(at, 3),
                b(o.predicted, 3, "m")
            ))],
        ];
        let lap = format!("発見設備でのラップ長さ（予測）{} m", upto(o.predicted, 3));
        let verdict = if self.judged {
            let word =
                if o.good { format!("発生設備の候補（誤差 ±{} % 内）", upto(self.tolerance, 1)) } else { "候補外".into() };
            let agree = o.agree.map_or("-".into(), |a| upto(a, 2));
            format!("{lap} ／ 実測 |B − A| {} m ・一致率 {agree} % → {word}", upto(o.actual, 3))
        } else {
            format!("{lap} ・ 汚れ位置 B を入れると実測と比べます")
        };
        Doc {
            title: format!("仮の発生設備: {} {}{}", o.no, o.name, if self.likely == Some(o.no) { "（最有力）" } else { "" }),
            sub: format!("発見設備 {} {} の汚れ位置 A だけから計算（ラップ長さ |B − A| は使いません）", found.no, found.name),
            steps,
            verdict: Some((verdict, self.judged && o.good)),
        }
    }

    fn pitch_doc(&self) -> Doc {
        let Some(f) = self.stations.iter().find(|p| p.found).or(self.stations.first()) else { return empty(None).1 };
        let p = self.proc(self.now).unwrap_or(f);
        let (pitch, tol) = (upto(self.pitch, 0), upto(self.tolerance, 1));
        let row = |x: &Proc| {
            let tone = match () {
                _ if x.found => Tone::Found,
                _ if x.no == p.no => Tone::Origin,
                _ => Tone::Plain,
            };
            let on = |t: String| if x.rolled() { t } else { "―".into() };
            let side = if x.across_in != 0. { upto(x.across_in, 0) } else { "―".into() };
            let out = [upto(x.pitch_out, 0), upto(x.across_out, 0)].map(on);
            let [a, b] = out;
            (tone, vec![format!("{} {}", x.no, x.name), upto(x.thick, 3), a, b, side, on(x.rolls.len().to_string())])
        };
        let mut last = vec![];
        if p.rolled() {
            let side =
                if p.across_in != 0. { format!("・入側径 {}", bold(format!("{} mm", upto(p.across_in, 0)))) } else { String::new() };
            let (a, b) = (bold(format!("{} mm", upto(p.pitch_out, 0))), bold(format!("{} mm", upto(p.across_out, 0))));
            let tail =
                if p.rolls.is_empty() { "ロールマスタに径の合うロールはありません。" } else { "候補ロール" };
            last.push(Part::Text(format!("{} {}: 出側ピッチ {a} → 径 {b}{side}。{tail}", p.no, p.name)));
            let roll = |c: &Roll| {
                let note = if c.reference.is_empty() { String::new() } else { format!("・{}", c.reference) };
                format!("{}（{}・径 {} mm{note}）", c.name, c.place, upto(c.across, 0))
            };
            if !p.rolls.is_empty() {
                last.push(Part::List(p.rolls.iter().map(roll).collect()));
            }
        } else {
            last.push(Part::Text(format!("{} {}: 焼鈍はロールの跡の対象外。", p.no, p.name)));
        }
        let steps = vec![
            vec![Part::Text(format!(
                "各工程の出側ピッチ ＝ {pitch} × 発見板厚 {} ÷ その工程の板厚（薄くなるほど伸びる）。入側ピッチは前の工程の出側ピッチ。",
                upto(self.found_thick, 3)
            ))],
            vec![Part::Text("3D では板を真ん中で分け、左半分を入側・右半分を出側として、それぞれのピッチでロールの跡を描きます（板は左から右へ流れる）。".into())],
            vec![
                Part::Text(format!(
                    "ロールの径 ＝ ピッチ ÷ π。設備が同じで、入出位置が合い（入側は入側径、それ以外は出側径）、径が ±{tol} % に入るロールが候補。"
                )),
                Part::Table(vec!["工程", "板厚 mm", "出側ピッチ", "出側径", "入側径", "候補"], self.stations.iter().map(row).collect()),
            ],
            last,
        ];
        Doc {
            title: format!("ピッチ計算: 発見 {} {}・発見ピッチ {pitch} mm", f.no, f.name),
            sub: "転写（汚れの巻き）とは別の計算。ロールの跡の間隔が、板厚の比で伸び縮みする".into(),
            steps,
            verdict: None,
        }
    }
}

/// 前工程までに落としたオフ 1 つ。
#[derive(Debug, PartialEq)]
pub struct Past {
    pub no: i64,
    pub name: String,
    pub what: &'static str,
    /// 丈: m と、その工程の全長に対する割合。両エッジ: 片側 mm と、その工程の板の幅（mm）
    pub size: f64,
    pub of: f64,
}

/// 工程 p より前のオフが、p の頭側・尾側・両エッジのどれに当たるか（新しい工程ほど先頭＝内側）。
///
/// 頭と尾は巻き替えのたびに入れ替わる（焼鈍は巻き替えない）ので、後から p までの巻き替えの回数が偶数なら同じ側。
#[derive(Debug, Default, PartialEq)]
pub struct Pasts {
    pub head: Vec<Past>,
    pub tail: Vec<Past>,
    pub edge: Vec<Past>,
}

pub fn pasts(p: &Proc, all: &[Proc]) -> Pasts {
    let mut out = Pasts::default();
    let mut before: Vec<&Proc> = all.iter().filter(|k| k.no < p.no).collect();
    before.sort_by_key(|k| -k.no);
    let (mut swaps, mut next) = (0, p);
    for k in before {
        if !next.annealing() {
            swaps += 1;
        }
        let same = swaps % 2 == 0;
        let long = k.len.max(1.);
        let past = |what, size, of| Past { no: k.no, name: k.name.clone(), what, size, of };
        let (near, far) = if same { (&mut out.head, &mut out.tail) } else { (&mut out.tail, &mut out.head) };
        if k.off_front > 0. {
            near.push(past("前オフ", k.off_front, k.off_front / long));
        }
        if k.off_back > 0. {
            far.push(past("後オフ", k.off_back, k.off_back / long));
        }
        let trim = edge_of(k, all);
        if trim > 0. {
            out.edge.push(past("両エッジ", trim, k.full_width()));
        }
        next = k;
    }
    out
}

/// 1 つ前の工程との幅の差から求めた、片側のエッジのオフ（mm）。
pub fn edge_of(p: &Proc, all: &[Proc]) -> f64 {
    all.iter().find(|x| x.no == p.no - 1).map_or(0., |x| ((x.width - p.full_width()) / 2.).max(0.))
}

/// 前工程までのオフの札（4 つまで）。
pub fn past_text(place: &str, l: &[Past]) -> String {
    let one = |g: &Past| match g.what {
        "両エッジ" => format!("{} {} 各 {} mm", g.no, g.name, upto(g.size, 1)),
        w => format!("{} {} {w} {} m", g.no, g.name, upto(g.size, 1)),
    };
    let more = if l.len() > 4 { format!(" ほか {}", l.len() - 4) } else { String::new() };
    format!("前工程までのオフ（{place}）: {}{more}", l.iter().take(4).map(one).collect::<Vec<_>>().join("・"))
}

/// 巻き取りの向き（設備マスタの巻取方向・ライン方向から）。
///
/// 上巻きは板が上から、下巻きは下から入る。テール（巻き終わり）は巻取り後の姿で、板の入る所から巻きが外へ進む向きに 90° 回り込み、
/// 上流の側（板が来た側）の中心の高さに先がある。上巻きは先が下、下巻きは先が上を向く。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wind {
    pub top: bool,
    /// 巻きが外へ進む向き（反時計回りが 1）
    pub dir: f32,
    /// 最後端のある角
    pub end: f32,
    /// 最後端のある側＝上流（右が 1・左が -1）
    pub side: f32,
    /// 先の向き（上が 1・下が -1）
    pub tip: f32,
    /// 下流の横の角（回る向きの矢印を置く）
    pub down: f32,
}

pub fn wind(p: &Proc) -> Option<Wind> {
    use std::f32::consts::{FRAC_PI_2, PI};
    let top = match p.rewind.as_str() {
        "上" => true,
        "下" => false,
        _ => return None,
    };
    let right = match p.line.as_str() {
        "→" => true,
        "←" => false,
        _ => return None,
    };
    let dir = if top == right { 1. } else { -1. };
    let way = |on: bool| if on { 1. } else { -1. };
    let enter = way(top) * FRAC_PI_2;
    Some(Wind { top, dir, end: enter + dir * FRAC_PI_2, side: -way(right), tip: -way(top), down: if right { 0. } else { PI } })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn p(no: i64, name: &str, width: f64, off: (f64, f64)) -> Value {
        json!({"no": no, "equipment": name, "after_length_m": 1000.0, "thickness": 1.0, "width": width, "horizontal_split": 1,
            "total_off_front_m": off.0, "total_off_back_m": off.1, "trace": {"x": 1}, "equipment_flag": if no == 4 { 2 } else { 0 },
            "pitch_out_mm": 1000.0, "roll_candidates": []})
    }

    fn origin(no: i64, agree: Option<f64>) -> Value {
        json!({"no": no, "equipment": format!("E{no}"), "agreement_percent": agree, "match": agree.is_some_and(|a| a > 95.),
            "steps": [{"no": no, "marks": [{}, {}], "is_origin": true}, {"no": 4, "marks": [{}, {}], "is_found": true}]})
    }

    fn result(b: bool) -> Value {
        let o = if b { [origin(1, Some(40.)), origin(2, Some(98.)), origin(3, Some(70.))] } else { [1, 2, 3].map(|n| origin(n, None)) };
        json!({"soil_a_ready": true, "soil_positions_ready": b, "likely_origin_no": if b { json!(2) } else { Value::Null },
            "origins": {"1": o[0], "2": o[1], "3": o[2]}, "inputs": {"found_pitch_mm": 1000},
            "processes": [p(1, "HOT", 1200., (0., 0.)), p(2, "CR1", 1200., (5., 2.)), p(3, "ANF", 1200., (0., 0.)), p(4, "LS", 1100., (0., 3.))]})
    }

    /// 何も選んでいなければ最も確からしい設備から、B が無ければ発見設備の 1 つ上流から。選んだ設備は覚える。
    #[test]
    fn the_start_is_the_most_likely_until_picked() {
        let now = |b: bool, picked| Story::of(&result(b), View::Transfer, picked, None, 5.).unwrap().now;
        assert_eq!((now(true, None), now(false, None)), (2, 3));
        assert_eq!((now(true, Some(1)), now(true, Some(9))), (1, 2));
        let order = |b: bool| {
            let m = Story::of(&result(b), View::Transfer, None, None, 5.).unwrap().menu();
            m.items.iter().map(|i| format!("{} {} {}{}", i.rank, i.name, i.value, i.sub)).collect::<Vec<_>>()
        };
        assert_eq!(order(true), ["1 2 E2 98% ✓最有力", "2 3 E3 70%", "3 1 E1 40%"]);
        assert_eq!(order(false), ["1 1 E1 ", "2 2 E2 ", "3 3 E3 "]);
        let mut r = result(true);
        r["soil_a_ready"] = json!(false);
        assert!(Story::of(&r, View::Transfer, None, None, 5.).is_none());
        // ピッチは汚れの位置が無くても見せ、見ていた工程を保つ
        let pitch = |seen| Story::of(&r, View::Pitch, None, seen, 5.).unwrap().now;
        assert_eq!((pitch(None), pitch(Some(1)), pitch(Some(9))), (4, 1, 4));
    }

    /// 前の工程で落としたオフは、巻き替えの回数で頭側と尾側が入れ替わる（焼鈍では替わらない）。
    #[test]
    fn earlier_offs_change_ends_at_each_rewind() {
        let s = Story::of(&result(true), View::Transfer, None, None, 5.).unwrap();
        let at = |no: i64| {
            let g = pasts(s.proc(no).unwrap(), &s.all);
            let w = |l: &[Past]| l.iter().map(|g| format!("{}{}", g.no, g.what)).collect::<Vec<_>>().join(" ");
            [w(&g.head), w(&g.tail), w(&g.edge)]
        };
        // 3（焼鈍）は巻き替えない: 2 の前オフは頭側のまま
        assert_eq!(at(3), ["2前オフ", "2後オフ", ""]);
        // 4 で 1 回巻き替える: 前オフは尾側へ
        assert_eq!(at(4), ["2後オフ", "2前オフ", ""]);
        assert_eq!(edge_of(s.proc(4).unwrap(), &s.all), 50.);
        let g = pasts(s.proc(4).unwrap(), &s.all);
        assert_eq!(past_text("尾側", &g.tail), "前工程までのオフ（尾側）: 2 CR1 前オフ 5 m");
    }

    /// テールは上流の側へ回り込む。上巻きは先が下、下巻きは先が上。登録が無ければ描かない。
    #[test]
    fn tails_wrap_toward_the_upstream_side() {
        let of = |r: &str, l: &str| wind(&Proc::of(&json!({"rewind_master": r, "line_direction": l})));
        for (r, l, side, tip) in [("上", "→", -1., -1.), ("上", "←", 1., -1.), ("下", "→", -1., 1.), ("下", "←", 1., 1.)] {
            let w = of(r, l).unwrap();
            assert_eq!((w.side, w.tip), (side, tip), "{r}{l}");
            // 最後端は、その側の中心の高さ
            assert!((w.end.cos() - side).abs() < 1e-5 && w.end.sin().abs() < 1e-5, "{r}{l}");
        }
        assert_eq!((of("-", "→"), of("上", "")), (None, None));
    }
}

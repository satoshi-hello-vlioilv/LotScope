//! 右クリックのメニュー（今の画面の shared.js の TPA.menu と、dashboard.js の panelMenu・gridMenu）の見せる値。
//!
//! 項目は「見る・写す・組む」のまとまり（パネル）・「パネル・画面」のまとまり（パネルの外の升）。押せない項目は灰色で、
//! 押せない理由を下に小さく出す（乗せなくても見える）。押したら何をするかは `Act`（view::dash がつなぐ）。

use serde::Serialize;
use serde_json::Value;

/// 押したら何をするか（パネルの id 付き）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum Act {
    /// 右クリックした数の明細を開く（パネルの id）
    Drill(String),
    Flat(String),
    Refresh(String),
    Filter(String),
    QuickClear(String),
    CopyImage(String),
    SaveImage(String),
    CopyTable(String),
    Edit(String),
    Title(String),
    Dup(String),
    /// パネルをコピー（この PC に覚える）
    CopyPanel(String),
    Remove(String),
    AddPanel,
    /// 写したパネルを置く（true は右クリックした升から・false は空いた所）
    Paste(bool),
    Undo,
    RefreshAll,
    ShotScreen,
    EnterEdit,
}

/// 項目 1 つ。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Item<A = Act> {
    pub icon: String,
    pub label: String,
    /// 右に添えるキー（Enter・Delete）
    pub key: String,
    pub disabled: bool,
    /// 押せない理由・説明（押せない項目は下に出す）
    pub why: String,
    pub danger: bool,
    /// もう一度押すと効く形（「⋯」の面の消すの 1 回目の後）
    pub armed: bool,
    pub act: A,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum Row<A = Act> {
    Group(String),
    Sep,
    /// いちばん下の説明（1 つが 1 行。押せない）
    Foot(Vec<String>),
    Item(Item<A>),
}

/// メニュー（いちばん上の太字・項目・押した所〈窓の座標〉）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Menu<A = Act> {
    pub head: String,
    /// どのパネルのメニューか（その枠を色で見せる。パネルの外なら空）
    pub panel: String,
    pub rows: Vec<Row<A>>,
    pub x: f32,
    pub y: f32,
    /// 狭いパネルの「⋯」の面（今の画面の .db-morepop: 見出しと絵の無い短い一覧。消すは 2 回押す）
    pub more: bool,
}

fn item(icon: &str, label: impl Into<String>, act: Act) -> Item {
    Item::new(icon, label, act)
}

impl<A: Clone> Menu<A> {
    /// 押せる項目のすること（上から。キーで選ぶ番号と同じ並び）。
    pub fn acts(&self) -> Vec<A> {
        let on = |r: &Row<A>| match r {
            Row::Item(i) if !i.disabled => Some(i.act.clone()),
            _ => None,
        };
        self.rows.iter().filter_map(on).collect()
    }
}

/// 面の項目を、キーで 1 つ動かした先（n は押せる項目の数。動かすキーでなければ None）。
pub fn step(n: usize, at: Option<usize>, key: &str) -> Option<usize> {
    let last = n.checked_sub(1)?;
    match (key, at) {
        ("home", _) | ("down", None) => Some(0),
        ("end", _) | ("up", None | Some(0)) => Some(last),
        ("down", Some(i)) => Some((i + 1) % n),
        ("up", Some(i)) => Some(i - 1),
        _ => None,
    }
}

impl<A> Item<A> {
    pub fn new(icon: &str, label: impl Into<String>, act: A) -> Self {
        Self {
            icon: icon.into(),
            label: label.into(),
            key: String::new(),
            disabled: false,
            why: String::new(),
            danger: false,
            armed: false,
            act,
        }
    }
    pub fn why(mut self, t: &str) -> Self {
        self.why = t.into();
        self
    }
    pub fn off(mut self, off: bool) -> Self {
        self.disabled = off;
        self
    }
    pub fn key(mut self, k: &str) -> Self {
        self.key = k.into();
        self
    }
}

fn arr(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or(&[])
}

fn n(v: &Value, k: &str) -> i64 {
    v[k].as_i64().unwrap_or(0)
}

/// この PC の絞り込みの札の数（dashboard-filter.js の chips の数: 設備・期間・列ごと）。
pub fn quick_count(q: &Value) -> usize {
    let mut cols: Vec<&str> = Vec::new();
    for f in arr(&q["filters"]) {
        let c = f["column"].as_str().unwrap_or("");
        if !cols.contains(&c) {
            cols.push(c);
        }
    }
    usize::from(!arr(&q["equips"]).is_empty()) + usize::from(q["period"]["kind"].as_str().is_some_and(|k| !k.is_empty())) + cols.len()
}

/// 積み上げを一時的に合計にできるか（dashboard-panels.js の stackable: 積み上げの形で、列に段がある答え）。
pub fn stackable(p: &Value, d: &Value) -> bool {
    const STACKS: [&str; 8] = ["time", "stack", "stack100", "hstack", "hstack100", "stackarea", "longterm", "capacity"];
    !d.is_null() && STACKS.contains(&p["visual"].as_str().unwrap_or("")) && p["link"].is_null() && !arr(&d["dims"]["cols"]).is_empty()
}

/// 升の決まり（dashboard.js の fits・freeSpot）: 12 列・段の数（縦に並べる型は上限 scroll_rows）・1 枚の高さの上限 max_h。
pub struct Room<'a> {
    pub panels: &'a [Value],
    pub rows: i64,
    pub scroll: bool,
    pub scroll_rows: i64,
    pub max_h: i64,
}

const COLS: i64 = 12;

impl Room<'_> {
    fn bottom(&self) -> i64 {
        self.panels.iter().map(|p| n(p, "y") + n(p, "h")).max().unwrap_or(0).max(0)
    }

    fn fits(&self, x: i64, y: i64, w: i64, h: i64) -> bool {
        let room = if self.scroll { self.scroll_rows } else { self.rows };
        if x < 0 || y < 0 || w < 1 || h < 1 || x + w > COLS || y + h > room || h > self.max_h {
            return false;
        }
        !self.panels.iter().any(|p| x < n(p, "x") + n(p, "w") && n(p, "x") < x + w && y < n(p, "y") + n(p, "h") && n(p, "y") < y + h)
    }

    /// 空いた所（大きい方から: w×h → 小さくしていく）。無ければ None。
    pub fn free_spot(&self, w: i64, h: i64) -> Option<(i64, i64, i64, i64)> {
        for (ww, hh) in [(w, h), (3, 2), (2, 2), (3, 1), (2, 1), (1, 1)] {
            let last = if self.scroll { self.bottom() } else { self.rows - hh };
            for y in 0..=last {
                for x in 0..=(COLS - ww) {
                    if self.fits(x, y, ww, hh) {
                        return Some((x, y, ww, hh));
                    }
                }
            }
        }
        None
    }
}

/// 貼り付けの所に要る物: 空いた所があるか（複製・貼り付け）と、写したパネルの名前（無ければ空）。
#[derive(Clone, Copy, Default)]
pub struct Paste<'a> {
    pub room: bool,
    pub clip: &'a str,
}

/// パネルの右クリック（見ているとき）。dr: 数の上で押した（押した数の名前〈model::drill::menu_name〉。空なら名前を添えない）・
/// table: 表の値をコピーできるか（表のパネル）。
/// flat_on は積み上げを合計にしているか（None は編集のとき: 明細と積み上げの項目を出さない。dr も渡さない）。
pub fn panel_menu(
    p: &Value,
    answer: &Value,
    dr: Option<&str>,
    quick: usize,
    flat_on: Option<bool>,
    table: bool,
    Paste { room, clip }: Paste,
) -> Vec<Row> {
    let id = p["id"].as_str().unwrap_or("").to_string();
    let mut rows = vec![Row::Group("見る".into())];
    if let Some(name) = dr {
        let label =
            if name.is_empty() { "この数の明細を見る".to_string() } else { format!("この数の明細を見る（{name}）") };
        rows.push(Row::Item(item("☰", label, Act::Drill(id.clone())).why("この数の元の行を、一時的に見ます（押す・ダブルクリックでも）")));
    }
    if let Some(flat_on) = flat_on.filter(|_| stackable(p, answer)) {
        rows.push(Row::Item(
            item("Σ", if flat_on { "積み上げに戻す" } else { "積み上げを一時的に合計にする" }, Act::Flat(id.clone()))
                .why("棒 1 本の合計で見ます（押すと合計の明細）。保存はされません"),
        ));
    }
    rows.push(Row::Item(item("↻", "このパネルを引き直す", Act::Refresh(id.clone()))));
    rows.push(Row::Item(item(
        "⧩",
        if quick > 0 { format!("絞り込みを直す（{quick}）…") } else { "このパネルを絞る…".into() },
        Act::Filter(id.clone()),
    )));
    if quick > 0 {
        rows.push(Row::Item(item("×", "絞り込みを外す", Act::QuickClear(id.clone()))));
    }
    rows.push(Row::Group("写す".into()));
    rows.push(Row::Item(item("🖼", "パネルの画像をコピー", Act::CopyImage(id.clone())).why("Excel・メール・チャットに貼り付けられます")));
    rows.push(Row::Item(item("⤓", "パネルの画像を保存", Act::SaveImage(id.clone()))));
    rows.push(Row::Item(item("▦", "表の値をコピー", Act::CopyTable(id.clone())).off(!table).why(if table {
        "タブ区切りで、Excel にそのまま貼り付けられます"
    } else {
        "表のパネルだけ（ほかは画像で）"
    })));
    rows.push(Row::Group("組む".into()));
    rows.push(Row::Item(item("✎", "組む…", Act::Edit(id.clone())).key("Enter")));
    rows.push(Row::Item(item("Ａ", "題を変える…", Act::Title(id.clone()))));
    rows.push(Row::Item(item("⧉", "複製", Act::Dup(id.clone())).off(!room).why(if room {
        "同じパネルを、空いた所に足します"
    } else {
        "空きがありません（段を増やす）"
    })));
    rows.push(Row::Item(
        item("⎘", "パネルをコピー", Act::CopyPanel(id.clone())).why("ほかのダッシュボードにも貼り付けられます（右クリック →「貼り付け」）"),
    ));
    if !clip.is_empty() {
        let why = if room { "空いた所に置きます" } else { "空きがありません" };
        rows.push(Row::Item(item("📋", format!("貼り付け「{clip}」"), Act::Paste(false)).off(!room).why(why)));
    }
    rows.push(Row::Sep);
    let mut del = item("🗑", "このパネルを消す", Act::Remove(id)).key("Delete").why("元に戻す（Ctrl+Z）で戻せます");
    del.danger = true;
    rows.push(Row::Item(del));
    rows
}

/// パネルの外の升の右クリック（見ているとき）。free: 押した升が空いている・room: どこかに 1×1 の空きがある。
/// 狭いパネルの「⋯」の項目（今の画面の moreHtml: 組む・複製・消す）。
/// armed は「消す」を 1 回押した後（今の画面の moreHtml: 字が「もう一度押すと消えます」になり、もう一度押すと消える）。
pub fn more_menu(id: &str, armed: bool) -> Vec<Row> {
    let mut del = item("", if armed { "もう一度押すと消えます" } else { "消す" }, Act::Remove(id.to_string())).key("Delete");
    del.danger = true;
    del.armed = armed;
    vec![
        Row::Item(item("", "組む", Act::Edit(id.to_string())).key("Enter")),
        Row::Item(item("", "複製", Act::Dup(id.to_string()))),
        Row::Item(del),
    ]
}

/// edit は編集のとき（元に戻すが押せる〈undo〉・「編集に入る」を出さない）。
/// clip は写したパネルの名前（無ければ空）。
pub fn grid_menu(free: bool, room: bool, edit: bool, undo: bool, clip: &str) -> Vec<Row> {
    let mut rows = vec![
        Row::Group("パネル".into()),
        Row::Item(item("＋", if free { "ここにパネルを足す" } else { "パネルを足す" }, Act::AddPanel).off(!room).why(if room {
            ""
        } else {
            "空きがありません（段を増やす）"
        })),
        Row::Item(
            item("📋", if clip.is_empty() { "貼り付け".into() } else { format!("貼り付け「{clip}」") }, Act::Paste(free))
                .off(clip.is_empty() || !room)
                .why(match (clip.is_empty(), room, free) {
                    (true, ..) => "パネルの右クリックで写せます",
                    (_, false, _) => "空きがありません",
                    (.., true) => "ここに置きます",
                    _ => "空いた所に置きます",
                }),
        ),
        Row::Item(item("↶", "元に戻す", Act::Undo).key("Ctrl+Z").off(!(edit && undo))),
        Row::Group("画面".into()),
        Row::Item(item("↻", "すべて引き直す", Act::RefreshAll)),
        Row::Item(item("🖼", "画面の画像をコピー", Act::ShotScreen)),
    ];
    if !edit {
        rows.push(Row::Item(item("✎", "編集に入る", Act::EnterEdit)));
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// 「⋯」の面（今の画面の moreHtml）: 組む（Enter）・複製・消す（Delete・赤）。1 回押した後は字が替わり、もう一度押すと消える形になる。
    #[test]
    fn more_list_arms_delete() {
        let labels = |rows: &[Row]| -> Vec<(String, String, bool, bool)> {
            rows.iter()
                .filter_map(|r| match r {
                    Row::Item(i) => Some((i.label.clone(), i.key.clone(), i.danger, i.armed)),
                    _ => None,
                })
                .collect()
        };
        let s = |t: &str| t.to_string();
        assert_eq!(
            labels(&more_menu("p1", false)),
            vec![(s("組む"), s("Enter"), false, false), (s("複製"), s(""), false, false), (s("消す"), s("Delete"), true, false)]
        );
        assert_eq!(labels(&more_menu("p1", true))[2], (s("もう一度押すと消えます"), s("Delete"), true, true));
        assert!(more_menu("p1", true).iter().all(|r| matches!(r, Row::Item(i) if i.icon.is_empty())));
    }

    #[test]
    fn room_and_items() {
        let ps = [json!({"x": 0, "y": 0, "w": 12, "h": 2}), json!({"x": 0, "y": 2, "w": 6, "h": 2})];
        let r = Room { panels: &ps, rows: 4, scroll: false, scroll_rows: 1200, max_h: 16 };
        assert_eq!(r.free_spot(6, 2), Some((6, 2, 6, 2)));
        assert_eq!(r.free_spot(12, 2), Some((6, 2, 3, 2)));
        let full = Room { panels: &ps[..1], rows: 2, scroll: false, scroll_rows: 1200, max_h: 16 };
        assert_eq!(full.free_spot(4, 2), None);
        // 縦に並べる型は下の端のすぐ下まで探す（必ず見つかる）
        let sc = Room { panels: &ps[..1], rows: 2, scroll: true, scroll_rows: 1200, max_h: 16 };
        assert_eq!(sc.free_spot(4, 2), Some((0, 2, 4, 2)));

        let m = panel_menu(&json!({"id": "a", "visual": "kpi"}), &json!({}), None, 2, Some(false), false, Paste::default());
        let labels: Vec<String> = m
            .iter()
            .map(|r| match r {
                Row::Group(g) => format!("[{g}]"),
                Row::Foot(t) => t.concat(),
                Row::Sep => "--".into(),
                Row::Item(i) => format!("{}{}", i.label, if i.disabled { "（×）" } else { "" }),
            })
            .collect();
        assert_eq!(labels[..4], ["[見る]", "このパネルを引き直す", "絞り込みを直す（2）…", "絞り込みを外す"]);
        assert!(labels.contains(&"表の値をコピー（×）".to_string()) && labels.contains(&"複製（×）".to_string()));
        assert_eq!(quick_count(&json!({"equips": ["A"], "filters": [{"column": "a"}, {"column": "a"}, {"column": "b"}]})), 3);
        let m = panel_menu(&json!({"id": "a", "visual": "kpi"}), &json!({}), Some("L-1 231"), 0, Some(false), false, Paste::default());
        assert!(matches!(&m[1], Row::Item(i) if i.label == "この数の明細を見る（L-1 231）" && i.act == Act::Drill("a".into())));
        assert!(stackable(&json!({"visual": "stack"}), &json!({"dims": {"cols": ["x"]}})));
    }

    /// 貼り付けは、写した物があるときだけパネルのメニューに出る。空きが無ければ押せない
    #[test]
    fn paste_rows_follow_the_clip_and_the_room() {
        let find = |rows: &[Row]| {
            rows.iter().find_map(|r| match r {
                Row::Item(i) if matches!(i.act, Act::Paste(_)) => Some((i.label.clone(), i.disabled, i.act.clone())),
                _ => None,
            })
        };
        let panel =
            |room, clip| find(&panel_menu(&json!({"id": "a", "visual": "kpi"}), &json!({}), None, 0, None, false, Paste { room, clip }));
        assert_eq!(panel(true, ""), None);
        assert_eq!(panel(true, "本数"), Some(("貼り付け「本数」".into(), false, Act::Paste(false))));
        assert_eq!(panel(false, "本数").map(|x| x.1), Some(true));
        assert_eq!(find(&grid_menu(true, true, true, false, "")), Some(("貼り付け".into(), true, Act::Paste(true))));
        assert_eq!(find(&grid_menu(true, true, true, false, "本数")), Some(("貼り付け「本数」".into(), false, Act::Paste(true))));
        assert_eq!(find(&grid_menu(false, false, true, false, "本数")), Some(("貼り付け「本数」".into(), true, Act::Paste(false))));
    }

    /// 面の項目はキーで輪のように送れる（端まで行ったら反対の端へ）。
    #[test]
    fn keys_go_around() {
        let go = |at, k| step(3, at, k);
        assert_eq!((go(None, "down"), go(Some(2), "down"), go(Some(0), "up"), go(Some(1), "end")), (Some(0), Some(0), Some(2), Some(2)));
        assert_eq!((go(None, "x"), step(0, None, "down")), (None, None));
    }
}

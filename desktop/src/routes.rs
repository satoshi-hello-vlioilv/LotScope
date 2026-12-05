//! 道の表（版 3.144.0。採点「道の表」〈program/tools/ui-proposals/2026-12-routes.json〉の 1 位 G）: 窓が答える道（方法 × 道の型）を
//! 1 行ずつ並べ、道ごとの決め（どの層が答えるか・書く道の権限の種類・本文の門・道の欄の門・百分率符号を戻して当てるか・足した版）を
//! 1 か所で言う。振り分けは今のまま（main.rs の native → shell::answer → Lot::handle_body の係の route_of）で、この表は振り分けに使わない。
//! 表と実の食い違いは試験が止める: 静的な突き合わせ（下の tests: 門番 access::guard・本文の門 body::mode_of・道の門 path_gate::fields_of・
//! 前の版の Flask の道の一覧〈tests/baked/settings.bundle.json〉）と、行動の試験（src/lot/tests.rs の routes_table_*: 表の書く道を、
//! 権限の無い PC で本物の Lot に当てて断ることと、符号で書いた道を係が当てるかを見る）。道を足す・変えるときは、ここに 1 行を書く。

/// どの層が答えるか（振り分けの順: Native → Shell → Lot）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layer {
    /// 窓そのもの（main.rs の native・window_reads。Tauri の窓が要る係: 終了・更新・配布・自己診断）
    Native,
    /// shell::answer の腕（画面・心拍・版・権限の読む 2 本・データ元の並び。開発用サーバーも同じ）
    Shell,
    /// Lot::handle_body（本文の門の後、係の route_of の並び）
    Lot,
}

/// 書く道の権限の種類（読む道は Read）。どの種類でも、書く前にいまの権限の表で決める（Lot::me_for。版 3.143.0）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Perm {
    /// 読むだけ（GET）
    Read,
    /// 門番 access::guard が道の接頭辞（GUARDED）でマスタを決め、マスタ編集の権限で断る。"<name>" は道の中のマスタの名（行のマスタ）
    Guarded(&'static str),
    /// 係の中の門（名は門を持つ係: presence の role_can・release_place::gate・ui_defaults の開発者だけ・folder_browse〈参照先を変えられる
    /// 人だけ。書かない道でも門がある〉・updater）
    Checked(&'static str),
    /// 本人の行（preset_rows::Who::gate: 自分の行・全員〈マスタを書ける人〉・全員の既定〈開発者〉と切断）
    Scoped,
    /// 書かない POST（確かめ・計算・読む問い合わせ。置き場のファイルを変えない）
    NoWrite,
    /// この PC にだけ書く（画面の状態・取り寄せ・取り込み・窓の操作。置き場の共有のファイルを変えない）
    Local,
    /// 利用状況の本人の印（心拍。置き場の利用状況のフォルダの自分の行だけ）
    Presence,
}

/// 本文の門（src/body.rs。表は src/body_routes.json）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Body {
    /// 表が need（表の形の本文が要る）
    Need,
    /// 表が read（あれば読む）
    Read,
    /// 表が skip（本文を見ない道と決めてある）
    Skip,
    /// 表に無い（理由。書く道は理由が要る）
    Off(&'static str),
}

/// 道の宣言の 1 行
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Decl {
    pub method: &'static str,
    /// 道の型（Flask の書き方: <int:item_id>・<key>・<name>・<path:key>・<id>）
    pub rule: &'static str,
    pub layer: Layer,
    pub perm: Perm,
    pub body: Body,
    /// 道の欄の門（src/path_gate.rs。表は src/path_routes.json）を当てる
    pub path_fields: bool,
    /// 係が百分率符号を戻した道でも当てる（門番も戻した道で見る。版 3.143.1）
    pub decode: bool,
    /// 足した版（"py" は前の版の Flask の道の一覧にある道・"native" は窓そのものの道）
    pub since: &'static str,
}

#[allow(clippy::too_many_arguments)]
const fn d(
    method: &'static str,
    rule: &'static str,
    layer: Layer,
    perm: Perm,
    body: Body,
    path_fields: bool,
    decode: bool,
    since: &'static str,
) -> Decl {
    Decl { method, rule, layer, perm, body, path_fields, decode, since }
}

/// 版 3.120.0 から足した道の本文: 凍った本文の門の表（前の版の Python から焼いた）の後に足したので表に無く、係が自分で読む
/// （読めない本文は 400 で断るか、答えない＝製品では 503）
const LATER: &str = "凍った本文の門の表の後に足した道。係が本文を自分で読み、読めない本文は断るか答えない（製品では 503）";
/// 窓そのものの道: 本文の門は Lot の道だけに当たる（係が自分で読む）
const NATIVE: &str = "窓そのものの道（本文の門は Lot の道だけ。係が自分で読む）";

/// 窓が答える全部の道（層の順・道の字の順）。GET /api/lotlist/settings は前の版の道で、窓は答えない（tests/route_reach.rs の ALLOW）
pub const ROUTES: &[Decl] = &[
    d("GET", "/__desktop/downloads", Layer::Native, Perm::Read, Body::Off(NATIVE), false, false, "native"),
    d("GET", "/__desktop/info", Layer::Native, Perm::Read, Body::Off(NATIVE), false, false, "native"),
    d("GET", "/__desktop/install", Layer::Native, Perm::Read, Body::Off(NATIVE), false, false, "native"),
    d("GET", "/__desktop/release", Layer::Native, Perm::Read, Body::Off(NATIVE), false, false, "native"),
    d("POST", "/__desktop/release/distribute", Layer::Native, Perm::Checked("updater"), Body::Off(NATIVE), false, false, "native"),
    d("POST", "/__desktop/release/masters", Layer::Native, Perm::Checked("updater"), Body::Off(NATIVE), false, false, "native"),
    d("POST", "/__desktop/release/place", Layer::Native, Perm::Checked("updater"), Body::Off(NATIVE), false, false, "native"),
    d("GET", "/__desktop/release/progress", Layer::Native, Perm::Read, Body::Off(NATIVE), false, false, "native"),
    d("POST", "/__desktop/release/recommend", Layer::Native, Perm::Checked("updater"), Body::Off(NATIVE), false, false, "native"),
    d("POST", "/__desktop/release/remove", Layer::Native, Perm::Checked("updater"), Body::Off(NATIVE), false, false, "native"),
    d("POST", "/__desktop/restart", Layer::Native, Perm::Local, Body::Off(NATIVE), false, false, "native"),
    d("POST", "/__desktop/reveal", Layer::Native, Perm::Local, Body::Off(NATIVE), false, false, "native"),
    d("POST", "/__desktop/selftest", Layer::Native, Perm::Local, Body::Off(NATIVE), false, false, "native"),
    d("POST", "/__desktop/shortcut", Layer::Native, Perm::Local, Body::Off(NATIVE), false, false, "native"),
    d("POST", "/__desktop/shortcut/decline", Layer::Native, Perm::Local, Body::Off(NATIVE), false, false, "native"),
    d("GET", "/__desktop/update", Layer::Native, Perm::Read, Body::Off(NATIVE), false, false, "native"),
    d("POST", "/__desktop/update/apply", Layer::Native, Perm::Local, Body::Off(NATIVE), false, false, "native"),
    d("POST", "/__desktop/update/check", Layer::Native, Perm::Local, Body::Off(NATIVE), false, false, "native"),
    d("POST", "/__desktop/update/probe", Layer::Native, Perm::NoWrite, Body::Off(NATIVE), false, false, "native"),
    d("POST", "/api/shutdown", Layer::Native, Perm::Local, Body::Off(NATIVE), false, false, "native"),
    d("GET", "/", Layer::Shell, Perm::Read, Body::Off(""), false, false, "py"),
    d("GET", "/api/access/me", Layer::Shell, Perm::Read, Body::Off(""), false, false, "py"),
    d("GET", "/api/build", Layer::Shell, Perm::Read, Body::Off(""), false, false, "py"),
    d("POST", "/api/calculate", Layer::Lot, Perm::NoWrite, Body::Need, false, false, "py"),
    d("GET", "/api/card-forms", Layer::Lot, Perm::Read, Body::Off(""), false, false, "py"),
    d("POST", "/api/card-forms", Layer::Lot, Perm::Scoped, Body::Need, false, false, "py"),
    d("PUT", "/api/card-forms/<int:item_id>", Layer::Lot, Perm::Scoped, Body::Need, false, false, "py"),
    d("DELETE", "/api/card-forms/<int:item_id>", Layer::Lot, Perm::Scoped, Body::Read, false, false, "py"),
    d("GET", "/api/changelog", Layer::Shell, Perm::Read, Body::Off(""), false, false, "py"),
    d("GET", "/api/config", Layer::Lot, Perm::Read, Body::Off(""), false, false, "py"),
    d("GET", "/api/dashboard-sets", Layer::Lot, Perm::Read, Body::Off(""), false, false, "py"),
    d("POST", "/api/dashboard-sets", Layer::Lot, Perm::Scoped, Body::Need, false, false, "py"),
    d("PUT", "/api/dashboard-sets/<int:item_id>", Layer::Lot, Perm::Scoped, Body::Need, false, false, "py"),
    d("DELETE", "/api/dashboard-sets/<int:item_id>", Layer::Lot, Perm::Scoped, Body::Read, false, false, "py"),
    d("POST", "/api/dashboard/drill", Layer::Lot, Perm::NoWrite, Body::Off(LATER), false, false, "3.141.0"),
    d("GET", "/api/dashboard/equip-tree", Layer::Lot, Perm::Read, Body::Off(""), false, false, "py"),
    d("GET", "/api/dashboard/fields", Layer::Lot, Perm::Read, Body::Off(""), false, true, "py"),
    d("POST", "/api/dashboard/fields", Layer::Lot, Perm::NoWrite, Body::Read, false, true, "py"),
    d("GET", "/api/dashboard/progress", Layer::Lot, Perm::Read, Body::Off(""), false, false, "py"),
    d("POST", "/api/dashboard/query", Layer::Lot, Perm::NoWrite, Body::Skip, false, false, "py"),
    d("GET", "/api/dashboard/sources", Layer::Lot, Perm::Read, Body::Off(""), false, false, "py"),
    d("GET", "/api/dashboards", Layer::Lot, Perm::Read, Body::Off(""), false, false, "py"),
    d("POST", "/api/dashboards", Layer::Lot, Perm::Scoped, Body::Need, false, false, "py"),
    d("PUT", "/api/dashboards-hidden", Layer::Lot, Perm::Scoped, Body::Need, false, false, "py"),
    d("PUT", "/api/dashboards/<int:item_id>", Layer::Lot, Perm::Scoped, Body::Need, false, false, "py"),
    d("DELETE", "/api/dashboards/<int:item_id>", Layer::Lot, Perm::Scoped, Body::Read, false, false, "py"),
    d("GET", "/api/data/columns", Layer::Lot, Perm::Read, Body::Off(""), false, true, "py"),
    d("POST", "/api/equipment/inspection", Layer::Lot, Perm::NoWrite, Body::Read, false, false, "py"),
    d("POST", "/api/fs/browse", Layer::Lot, Perm::Checked("folder_browse"), Body::Read, true, false, "py"),
    d("GET", "/api/fs/places", Layer::Lot, Perm::Read, Body::Off(""), false, false, "py"),
    d("GET", "/api/health", Layer::Shell, Perm::Read, Body::Off(""), false, false, "py"),
    d("POST", "/api/heartbeat", Layer::Shell, Perm::Presence, Body::Skip, false, false, "py"),
    d("GET", "/api/lotlist", Layer::Lot, Perm::Read, Body::Off(""), false, false, "py"),
    d("GET", "/api/lotlist/pivot", Layer::Lot, Perm::Read, Body::Off(""), false, false, "py"),
    d("POST", "/api/lotlist/refresh", Layer::Lot, Perm::Local, Body::Skip, false, false, "py"),
    d("GET", "/api/lotlist/settings", Layer::Lot, Perm::Read, Body::Off(""), false, false, "py"),
    d("GET", "/api/lotlist/slicer", Layer::Lot, Perm::Read, Body::Off(""), false, false, "py"),
    d("GET", "/api/lotlist/source", Layer::Lot, Perm::Read, Body::Off(""), false, false, "py"),
    d("POST", "/api/lots/fetch-lotdsp", Layer::Lot, Perm::Local, Body::Skip, false, false, "py"),
    d("POST", "/api/lots/fetch-lotdsp-api", Layer::Lot, Perm::Local, Body::Skip, false, false, "py"),
    d("POST", "/api/lots/fetch-lotdsp/cancel", Layer::Lot, Perm::Local, Body::Skip, false, false, "py"),
    d("GET", "/api/lots/fetch-lotdsp/status", Layer::Lot, Perm::Read, Body::Off(""), false, false, "py"),
    d("POST", "/api/lots/import-lotdsp", Layer::Lot, Perm::Local, Body::Skip, false, false, "py"),
    d("POST", "/api/lots/lotdsp-api/link", Layer::Lot, Perm::Local, Body::Skip, false, false, "py"),
    d("GET", "/api/lots/lotdsp-api/status", Layer::Lot, Perm::Read, Body::Off(""), false, false, "py"),
    d("GET", "/api/lots/lotdsp-api/survey", Layer::Lot, Perm::Read, Body::Off(""), false, false, "py"),
    d("GET", "/api/masters/access", Layer::Shell, Perm::Read, Body::Off(""), false, false, "py"),
    d("POST", "/api/masters/access", Layer::Lot, Perm::Guarded("access_permissions"), Body::Read, false, false, "py"),
    d("PUT", "/api/masters/access/<int:item_id>", Layer::Lot, Perm::Guarded("access_permissions"), Body::Read, false, false, "py"),
    d("DELETE", "/api/masters/access/<int:item_id>", Layer::Lot, Perm::Guarded("access_permissions"), Body::Read, false, false, "py"),
    d("GET", "/api/masters/conversions", Layer::Lot, Perm::Read, Body::Off(""), false, false, "py"),
    d("POST", "/api/masters/conversions", Layer::Lot, Perm::Guarded("conversions"), Body::Need, false, false, "py"),
    d("PUT", "/api/masters/conversions/<int:item_id>", Layer::Lot, Perm::Guarded("conversions"), Body::Need, false, false, "py"),
    d("DELETE", "/api/masters/conversions/<int:item_id>", Layer::Lot, Perm::Guarded("conversions"), Body::Read, false, false, "py"),
    d("POST", "/api/masters/conversions/<int:item_id>/preset", Layer::Lot, Perm::Guarded("conversions"), Body::Read, false, false, "py"),
    d("POST", "/api/masters/conversions/defaults", Layer::Lot, Perm::Guarded("conversions"), Body::Need, false, false, "py"),
    d("GET", "/api/masters/conversions/export", Layer::Lot, Perm::Read, Body::Off(""), false, false, "py"),
    d("GET", "/api/masters/conversions/history", Layer::Lot, Perm::Read, Body::Off(LATER), false, false, "3.125.0"),
    d("POST", "/api/masters/conversions/history", Layer::Lot, Perm::Guarded("conversions"), Body::Off(LATER), false, false, "3.125.0"),
    d("GET", "/api/masters/conversions/history/<id>", Layer::Lot, Perm::Read, Body::Off(""), false, false, "3.125.0"),
    d(
        "POST",
        "/api/masters/conversions/history/<id>/restore",
        Layer::Lot,
        Perm::Guarded("conversions"),
        Body::Off(LATER),
        false,
        false,
        "3.125.0",
    ),
    d("POST", "/api/masters/conversions/import", Layer::Lot, Perm::Guarded("conversions"), Body::Need, false, false, "py"),
    d("GET", "/api/masters/equipgroups", Layer::Lot, Perm::Read, Body::Off(""), false, false, "py"),
    d("POST", "/api/masters/equipgroups", Layer::Lot, Perm::Guarded("equipment_groups"), Body::Need, false, false, "py"),
    d("PUT", "/api/masters/equipgroups/<int:item_id>", Layer::Lot, Perm::Guarded("equipment_groups"), Body::Need, false, false, "py"),
    d("DELETE", "/api/masters/equipgroups/<int:item_id>", Layer::Lot, Perm::Guarded("equipment_groups"), Body::Read, false, false, "py"),
    d("GET", "/api/masters/equipment", Layer::Lot, Perm::Read, Body::Off(""), false, false, "py"),
    d("POST", "/api/masters/equipment", Layer::Lot, Perm::Guarded("equipment_master"), Body::Need, false, false, "py"),
    d("PUT", "/api/masters/equipment/<int:item_id>", Layer::Lot, Perm::Guarded("equipment_master"), Body::Need, false, false, "py"),
    d("DELETE", "/api/masters/equipment/<int:item_id>", Layer::Lot, Perm::Guarded("equipment_master"), Body::Read, false, false, "py"),
    d("GET", "/api/masters/formats", Layer::Lot, Perm::Read, Body::Off(""), false, false, "py"),
    d("POST", "/api/masters/formats", Layer::Lot, Perm::Guarded("display_formats"), Body::Need, false, false, "py"),
    d("PUT", "/api/masters/formats/<int:item_id>", Layer::Lot, Perm::Guarded("display_formats"), Body::Need, false, false, "py"),
    d("DELETE", "/api/masters/formats/<int:item_id>", Layer::Lot, Perm::Guarded("display_formats"), Body::Read, false, false, "py"),
    d("GET", "/api/masters/place", Layer::Lot, Perm::Read, Body::Off(""), false, false, "py"),
    d("POST", "/api/masters/place/check", Layer::Lot, Perm::NoWrite, Body::Read, true, false, "py"),
    d("POST", "/api/masters/place/move", Layer::Lot, Perm::Checked("release_place"), Body::Read, true, false, "py"),
    d("GET", "/api/masters/rolls", Layer::Lot, Perm::Read, Body::Off(""), false, false, "py"),
    d("POST", "/api/masters/rolls", Layer::Lot, Perm::Guarded("roll_master"), Body::Need, false, false, "py"),
    d("PUT", "/api/masters/rolls/<int:item_id>", Layer::Lot, Perm::Guarded("roll_master"), Body::Need, false, false, "py"),
    d("DELETE", "/api/masters/rolls/<int:item_id>", Layer::Lot, Perm::Guarded("roll_master"), Body::Read, false, false, "py"),
    d("DELETE", "/api/masters/rows/<name>/<int:row>", Layer::Lot, Perm::Guarded("<name>"), Body::Skip, false, true, "py"),
    d("GET", "/api/masters/shifts", Layer::Lot, Perm::Read, Body::Off(""), false, false, "py"),
    d("POST", "/api/masters/shifts", Layer::Lot, Perm::Guarded("shift_patterns"), Body::Need, false, false, "py"),
    d("PUT", "/api/masters/shifts/<int:item_id>", Layer::Lot, Perm::Guarded("shift_patterns"), Body::Need, false, false, "py"),
    d("DELETE", "/api/masters/shifts/<int:item_id>", Layer::Lot, Perm::Guarded("shift_patterns"), Body::Read, false, false, "py"),
    d("GET", "/api/masters/status", Layer::Lot, Perm::Read, Body::Off(""), false, false, "py"),
    d("GET", "/api/masters/tabaccess", Layer::Lot, Perm::Read, Body::Off(""), false, false, "py"),
    d("PUT", "/api/masters/tabaccess", Layer::Lot, Perm::Guarded("tab_access"), Body::Read, false, false, "py"),
    d("GET", "/api/masters/worklog", Layer::Lot, Perm::Read, Body::Off(""), false, false, "py"),
    d("PUT", "/api/masters/worklog/<int:item_id>", Layer::Lot, Perm::Guarded("work_log_files"), Body::Need, false, false, "py"),
    d("DELETE", "/api/masters/worklog/<int:item_id>", Layer::Lot, Perm::Guarded("work_log_files"), Body::Read, false, false, "py"),
    d("PUT", "/api/masters/worklog/order", Layer::Lot, Perm::Guarded("work_log_files"), Body::Need, false, false, "py"),
    d("POST", "/api/masters/worklog/scan", Layer::Lot, Perm::Guarded("work_log_files"), Body::Skip, false, false, "py"),
    d("GET", "/api/pivot-presets", Layer::Lot, Perm::Read, Body::Off(""), false, false, "py"),
    d("POST", "/api/pivot-presets", Layer::Lot, Perm::Scoped, Body::Need, false, false, "py"),
    d("PUT", "/api/pivot-presets/<int:item_id>", Layer::Lot, Perm::Scoped, Body::Need, false, false, "py"),
    d("DELETE", "/api/pivot-presets/<int:item_id>", Layer::Lot, Perm::Scoped, Body::Read, false, false, "py"),
    d("PUT", "/api/pivot-quick", Layer::Lot, Perm::Scoped, Body::Need, false, false, "py"),
    d("GET", "/api/presence", Layer::Lot, Perm::Read, Body::Off(""), false, false, "py"),
    d("POST", "/api/presence/allow", Layer::Lot, Perm::Checked("presence"), Body::Read, false, false, "py"),
    d("POST", "/api/presence/disconnect", Layer::Lot, Perm::Checked("presence"), Body::Read, false, false, "py"),
    d("POST", "/api/presence/forget", Layer::Lot, Perm::Checked("presence"), Body::Read, false, false, "py"),
    d("POST", "/api/presence/prune", Layer::Lot, Perm::Checked("presence"), Body::Skip, false, false, "py"),
    d("POST", "/api/presence/retention", Layer::Lot, Perm::Checked("presence"), Body::Read, false, false, "py"),
    d("GET", "/api/presence/sessions", Layer::Lot, Perm::Read, Body::Off(""), false, false, "py"),
    d("POST", "/api/release/place/check", Layer::Lot, Perm::NoWrite, Body::Read, true, false, "py"),
    d("POST", "/api/release/place/move", Layer::Lot, Perm::Checked("release_place"), Body::Read, true, false, "py"),
    d("GET", "/api/release/place/progress", Layer::Lot, Perm::Read, Body::Off(""), false, false, "py"),
    d("GET", "/api/schedule", Layer::Lot, Perm::Read, Body::Off(""), false, false, "py"),
    d("GET", "/api/schedule/card", Layer::Lot, Perm::Read, Body::Off(""), false, false, "py"),
    d("GET", "/api/settings", Layer::Lot, Perm::Read, Body::Off(""), false, false, "py"),
    d("PUT", "/api/settings/<path:key>", Layer::Lot, Perm::Guarded("path_settings"), Body::Read, false, true, "py"),
    d("POST", "/api/settings/check", Layer::Lot, Perm::NoWrite, Body::Read, false, false, "py"),
    d("GET", "/api/sources", Layer::Shell, Perm::Read, Body::Off(""), false, true, "py"),
    d("POST", "/api/sources", Layer::Lot, Perm::Guarded("data_sources"), Body::Read, false, true, "py"),
    d("PUT", "/api/sources/<key>", Layer::Lot, Perm::Guarded("data_sources"), Body::Read, false, true, "py"),
    d("DELETE", "/api/sources/<key>", Layer::Lot, Perm::Guarded("data_sources"), Body::Read, false, true, "py"),
    d("GET", "/api/sources/<key>/columns", Layer::Lot, Perm::Read, Body::Off(""), false, true, "py"),
    d("PUT", "/api/sources/<key>/conn", Layer::Lot, Perm::Guarded("data_sources"), Body::Read, false, true, "py"),
    d("POST", "/api/sources/<key>/conn/check", Layer::Lot, Perm::NoWrite, Body::Read, false, true, "py"),
    d("POST", "/api/sources/<key>/quick", Layer::Lot, Perm::Guarded("data_sources"), Body::Read, false, true, "py"),
    d("POST", "/api/sources/check", Layer::Lot, Perm::NoWrite, Body::Read, false, true, "py"),
    d("POST", "/api/sources/groups", Layer::Lot, Perm::Guarded("data_sources"), Body::Read, false, true, "py"),
    d("POST", "/api/sources/join/preview", Layer::Lot, Perm::Guarded("data_sources"), Body::Read, false, true, "py"),
    d("POST", "/api/sources/json/preview", Layer::Lot, Perm::NoWrite, Body::Off(LATER), false, true, "3.120.0"),
    d("POST", "/api/sources/json/probe", Layer::Lot, Perm::NoWrite, Body::Off(LATER), false, true, "3.120.0"),
    d("POST", "/api/sources/order", Layer::Lot, Perm::Guarded("data_sources"), Body::Read, false, true, "py"),
    d("GET", "/api/src/<key>", Layer::Lot, Perm::Read, Body::Off(""), false, false, "py"),
    d("GET", "/api/src/<key>/pivot", Layer::Lot, Perm::Read, Body::Off(""), false, false, "py"),
    d("POST", "/api/src/<key>/refresh", Layer::Lot, Perm::Local, Body::Skip, false, false, "py"),
    d("GET", "/api/src/<key>/slicer", Layer::Lot, Perm::Read, Body::Off(""), false, false, "py"),
    d("GET", "/api/src/<key>/source", Layer::Lot, Perm::Read, Body::Off(""), false, false, "py"),
    d("GET", "/api/ui-defaults", Layer::Lot, Perm::Read, Body::Off(""), false, false, "py"),
    d("PUT", "/api/ui-defaults", Layer::Lot, Perm::Checked("ui_defaults"), Body::Read, false, false, "py"),
    d("GET", "/api/ui-state", Layer::Lot, Perm::Read, Body::Off(""), false, false, "py"),
    d("POST", "/api/ui-state", Layer::Lot, Perm::Local, Body::Read, false, false, "py"),
    d("GET", "/api/update/settings", Layer::Lot, Perm::Read, Body::Off(""), false, false, "py"),
    d("GET", "/api/views", Layer::Lot, Perm::Read, Body::Off(LATER), false, false, "3.129.0"),
    d("POST", "/api/views", Layer::Lot, Perm::Scoped, Body::Off(LATER), false, false, "3.129.0"),
    d("PUT", "/api/views/<int:item_id>", Layer::Lot, Perm::Scoped, Body::Off(LATER), false, false, "3.129.0"),
    d("DELETE", "/api/views/<int:item_id>", Layer::Lot, Perm::Scoped, Body::Off(LATER), false, false, "3.129.0"),
    d("POST", "/api/views/plan", Layer::Lot, Perm::NoWrite, Body::Off(LATER), false, false, "3.129.0"),
    d("GET", "/api/worklog", Layer::Lot, Perm::Read, Body::Off(""), false, false, "py"),
    d("GET", "/api/worklog/files", Layer::Lot, Perm::Read, Body::Off(""), false, false, "py"),
    d("GET", "/api/worklog/pivot", Layer::Lot, Perm::Read, Body::Off(""), false, false, "py"),
    d("POST", "/api/worklog/refresh", Layer::Lot, Perm::Local, Body::Skip, false, false, "py"),
    d("GET", "/api/worklog/slicer", Layer::Lot, Perm::Read, Body::Off(""), false, false, "py"),
    d("GET", "/api/worklog/source", Layer::Lot, Perm::Read, Body::Off(""), false, false, "py"),
    d("GET", "/favicon.ico", Layer::Shell, Perm::Read, Body::Off(""), false, false, "3.118.1"),
    d("GET", "/lotdsp-link", Layer::Shell, Perm::Read, Body::Off(""), false, false, "py"),
];

/// 道の型に道が当たるか（<…> は / を含まない 1 段。<path:…> は残り全部）
pub fn rule_matches(rule: &str, path: &str) -> bool {
    let (mut r, mut p) = (rule.split('/'), path.split('/'));
    loop {
        match (r.next(), p.next()) {
            (None, None) => return true,
            (Some(a), Some(_)) if a.starts_with("<path:") => return true,
            // <int:…> は数の字だけ（Python の path_int は全角の数字も読む）・ほかの <…> は空でない 1 段
            (Some(a), Some(b)) if a.starts_with("<int:") => {
                if b.is_empty() || !b.chars().all(char::is_numeric) {
                    return false;
                }
            }
            (Some(a), Some(b)) if a.starts_with('<') && a.ends_with('>') => {
                if b.is_empty() {
                    return false;
                }
            }
            (Some(a), Some(b)) if a == b => {}
            _ => return false,
        }
    }
}

/// 道の宣言（方法と道が当たる最初の行）
pub fn find(method: &str, path: &str) -> Option<&'static Decl> {
    ROUTES.iter().find(|d| d.method == method && rule_matches(d.rule, path))
}

/// 道の型 → 当てる見本の道（<int:…> は 1・<path:key> は lot_list.source・<name> は data_sources・<key> は s3・<id> は bundled）
pub fn sample(rule: &str) -> String {
    rule.replace("<int:item_id>", "1")
        .replace("<int:row>", "1")
        .replace("<name>", "data_sources")
        .replace("<path:key>", "lot_list.source")
        .replace("<key>", "s3")
        .replace("<id>", "bundled")
}

/// 見本の道の 1 字を百分率符号で書いた道（/api/sources → /api/%73ources。道の頭の /api/ の次の字）
pub fn encoded(path: &str) -> String {
    let Some(rest) = path.strip_prefix("/api/") else { return path.to_string() };
    let mut cs = rest.chars();
    match cs.next() {
        Some(c) if c.is_ascii_alphanumeric() => format!("/api/%{:02X}{}", c as u32, cs.as_str()),
        _ => path.to_string(),
    }
}

#[cfg(test)]
mod tests;

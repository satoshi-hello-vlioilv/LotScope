//! 比べる相手の画面の字（JS・CSS）を、決めた版（PR #162 の先頭）から取り出す。写しをリポジトリに置かない（読むだけ）。
use std::path::PathBuf;
use std::process::Command;

const SHA: &str = "4341876438d72795a8237eb3f295114a895aedb0";
const FILES: [&str; 5] = [
    "program/app/static/css/app.css",
    "program/app/static/css/dashboard.css",
    "program/app/static/js/shared.js",
    "program/app/static/js/lotlist-pivot-charts.js",
    "program/app/static/js/dashboard-ops.js",
];

fn show(root: &PathBuf, path: &str) -> Option<Vec<u8>> {
    let o = Command::new("git")
        .arg("-C")
        .arg(root)
        .arg("show")
        .arg(format!("{SHA}:{path}"))
        .output()
        .ok()?;
    o.status.success().then_some(o.stdout)
}

fn main() {
    let root = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../..");
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    if show(&root, FILES[0]).is_none() {
        // 手元に無ければ取ってくる（ブランチは触らない。その版の物だけ）
        let _ = Command::new("git")
            .arg("-C")
            .arg(&root)
            .args(["fetch", "--depth=1", "origin", SHA])
            .status();
    }
    for f in FILES {
        let body = show(&root, f).unwrap_or_else(|| {
            panic!("{SHA}:{f} を読めません（git fetch origin {SHA} を試してください）")
        });
        std::fs::write(out.join(f.rsplit('/').next().unwrap()), body).unwrap();
    }
    println!("cargo:rerun-if-changed=build.rs");
}

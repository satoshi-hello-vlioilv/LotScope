//! 標準の Python の名（版 3.132.0）。独立の答え（tools/*-truth.py）・作り物の相手（tests/fakes_serve.py）・場面の台本・Windows の CI が
//! 比べる標準の部品（ntpath・winreg）を起こす。TPA_PYTHON があればそれ、無ければ Windows は python・ほかは python3。
//! 決めはここ 1 か所（前は試験ごとに写しが 7 つあり、2 つは既定が python だけで食い違った）。common/mod.rs を組まない試験の本は
//! `#[path = "common/python.rs"] mod python;` で読む

/// 起こす Python の名
pub fn name() -> String {
    std::env::var("TPA_PYTHON").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| {
        if cfg!(windows) {
            "python".into()
        } else {
            "python3".into()
        }
    })
}

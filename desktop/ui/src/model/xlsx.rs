//! Excel（.xlsx）を組む。今の画面の xlsx-writer.js と同じ中身のファイル（同じ事例 program/tests/fixtures/xlsx_cases.json で突き合わせる）。
//!
//! .xlsx は XML を zip にまとめた物。字はセルに直に書き、数に読める字（先頭の 0 の無い・15 桁まで）は数で書く（Excel で計算できる）。
//! 見出しの行は太字・淡い地・固定・オートフィルター。列の幅は字の長さから。

use lotscope_core::formula::js_num_text;
use serde_json::Value;
use std::collections::HashSet;
use std::fmt::Write as _;
use std::io::{Cursor, Write};

/// 色付けの色（一覧の色付けと同じ）: 名前・地・字
const TONES: [(&str, &str, &str); 6] = [
    ("red", "FDE4E1", "A52A1F"),
    ("amber", "FFF1CF", "7A5200"),
    ("green", "DDF3E4", "1D6B3A"),
    ("blue", "E1ECFB", "1F4F8A"),
    ("violet", "EFE6FB", "5A3592"),
    ("gray", "EEF1F4", "5F6B77"),
];
/// 桁の表示形式の数（0〜6 桁）
const DECS: usize = 7;
/// 桁の書式の番号の始まり（その前は ふつう・見出し・色付けのセル・色付けの行）
const DEC0: usize = 2 + TONES.len() * 2;
const HEAD: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const PKG: &str = "http://schemas.openxmlformats.org/package/2006";
const TYPE: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml";
const FACE: &str = r#"<name val="Yu Gothic"/><family val="3"/><charset val="128"/>"#;

/// セルの塗り: 色の名前と、行全体か（行全体は塗りだけ、セルは塗り＋濃い太字）
pub type Tint = (&'static str, bool);

/// 1 枚のシート。
#[derive(Default)]
pub struct Sheet {
    pub name: String,
    /// 先頭の行が見出し（head のとき）
    pub rows: Vec<Vec<Value>>,
    pub head: bool,
    /// 行ごと・列ごとの塗り（rows と同じ並び。色付けの無いシートは空）
    pub tints: Vec<Vec<Option<Tint>>>,
    /// 列ごとの小数の桁（数の値だけに効く。値は丸めない）
    pub digits: Vec<Option<u32>>,
}

/// 字のシート（見出しなし）。
pub fn words(name: &str, rows: Vec<[String; 2]>) -> Sheet {
    let rows = rows.into_iter().map(|r| r.into_iter().map(Value::String).collect()).collect();
    Sheet { name: name.into(), rows, ..Default::default() }
}

/// XML に書ける字だけにして、記号を直す。
fn xml(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\0'..='\u{8}' | '\u{b}' | '\u{c}' | '\u{e}'..='\u{1f}' | '\u{fffe}' | '\u{ffff}' => {}
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c => out.push(c),
        }
    }
    out
}

/// A1 の列の字（0 → A・26 → AA）
fn col_name(i: usize) -> String {
    let (mut s, mut n) = (Vec::new(), i + 1);
    while n > 0 {
        s.push(b'A' + ((n - 1) % 26) as u8);
        n = (n - 1) / 26;
    }
    s.iter().rev().map(|&b| b as char).collect()
}

/// 先頭から n 字（Excel の数え方。絵文字などは 2 字）
pub fn cut(s: &str, n: usize) -> String {
    let mut left = n;
    s.chars()
        .take_while(|c| {
            let fits = c.len_utf16() <= left;
            left = if fits { left - c.len_utf16() } else { 0 };
            fits
        })
        .collect()
}

/// シートの名前: 31 字まで・使えない字を除く・同じ名前は (2) を付ける
fn sheet_names(sheets: &[Sheet]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut one = |(i, s): (usize, &Sheet)| {
        let bare: String = s.name.chars().filter(|c| !"[]:*?/\\".contains(*c)).collect();
        let cutted = cut(bare.trim(), 31);
        let base = if cutted.is_empty() { format!("Sheet{}", i + 1) } else { cutted };
        let (mut name, mut k) = (base.clone(), 2);
        while !seen.insert(name.to_lowercase()) {
            name = format!("{}({k})", cut(&base, 27));
            k += 1;
        }
        name
    };
    sheets.iter().enumerate().map(&mut one).collect()
}

/// 数で書いてよい字か: -?(0|[1-9]\d{0,14})(\.\d+)?([eE][+-]?\d{1,3})?
fn is_num(t: &str) -> bool {
    let digits = |s: &str| s.bytes().take_while(u8::is_ascii_digit).count();
    let t = t.strip_prefix('-').unwrap_or(t);
    let n = digits(t);
    if n == 0 || n > 15 || (n > 1 && t.starts_with('0')) {
        return false;
    }
    let mut t = &t[n..];
    if let Some(r) = t.strip_prefix('.') {
        match digits(r) {
            0 => return false,
            n => t = &r[n..],
        }
    }
    let Some(r) = t.strip_prefix(['e', 'E']) else { return t.is_empty() };
    let r = r.strip_prefix(['+', '-']).unwrap_or(r);
    (1..=3).contains(&digits(r)) && digits(r) == r.len()
}

/// 値の字（空は None）
fn text_of(v: &Value) -> Option<String> {
    match v {
        Value::Null => None,
        Value::String(s) => (!s.is_empty()).then(|| s.clone()),
        Value::Number(n) => Some(n.as_f64().map_or_else(|| n.to_string(), js_num_text)),
        v => Some(v.to_string()),
    }
}

fn cell(out: &mut String, v: &Value, at: (usize, usize), style: usize, head: bool) {
    let pen = if style > 0 { format!(r#" s="{style}""#) } else { String::new() };
    let r = format!("{}{}", col_name(at.1), at.0 + 1);
    let _ = match text_of(v) {
        None if style > 0 => write!(out, r#"<c r="{r}"{pen}/>"#),
        None => Ok(()),
        Some(t) if v.is_number() || (!head && is_num(&t)) => write!(out, r#"<c r="{r}"{pen}><v>{t}</v></c>"#),
        Some(t) => write!(out, r#"<c r="{r}"{pen} t="inlineStr"><is><t xml:space="preserve">{}</t></is></c>"#, xml(&t)),
    };
}

/// 字の見た目の幅（全角は 2）
fn wide(v: &Value) -> usize {
    let narrow = |c: char| c <= '\u{ff}' || ('\u{ff61}'..='\u{ff9f}').contains(&c);
    text_of(v).map_or(0, |t| t.chars().map(|c| if narrow(c) { 1 } else { 2 }).sum())
}

/// 塗りの書式の番号
fn tone_style(t: Option<Tint>) -> usize {
    let at = t.and_then(|(tone, whole)| Some((TONES.iter().position(|x| x.0 == tone)?, whole)));
    at.map_or(0, |(i, whole)| 2 + i + if whole { TONES.len() } else { 0 })
}

fn sheet_xml(sh: &Sheet) -> String {
    let n = sh.rows.iter().map(Vec::len).max().unwrap_or(0).max(1);
    let head = sh.head && !sh.rows.is_empty();
    let mut out = format!("{HEAD}\n<worksheet xmlns=\"{MAIN}\"><sheetViews>");
    out.push_str(if head {
        r#"<sheetView workbookViewId="0"><pane ySplit="1" topLeftCell="A2" activePane="bottomLeft" state="frozen"/></sheetView>"#
    } else {
        r#"<sheetView workbookViewId="0"/>"#
    });
    out.push_str(r#"</sheetViews><sheetFormatPr defaultRowHeight="15"/><cols>"#);
    for c in 0..n {
        let w = sh.rows.iter().take(300).map(|r| r.get(c).map_or(0, wide) + 2).max().unwrap_or(0).clamp(8, 60);
        let _ = write!(out, r#"<col min="{0}" max="{0}" width="{w}" customWidth="1"/>"#, c + 1);
    }
    out.push_str("</cols><sheetData>");
    for (i, r) in sh.rows.iter().enumerate() {
        let top = head && i == 0;
        let _ = write!(out, r#"<row r="{}">"#, i + 1);
        // 塗るシートは、行の右の空いたセルまで塗る
        let len = if top || sh.tints.is_empty() { r.len() } else { n };
        for c in 0..len {
            let v = r.get(c).unwrap_or(&Value::Null);
            let digits = || match sh.digits.get(c) {
                Some(Some(d)) if v.is_number() => DEC0 + (*d as usize).min(DECS - 1),
                _ => 0,
            };
            let tint = || sh.tints.get(i).and_then(|t| t.get(c).copied()).flatten();
            let style = if top { 1 } else { Some(tone_style(tint())).filter(|&s| s > 0).unwrap_or_else(digits) };
            cell(&mut out, v, (i, c), style, top);
        }
        out.push_str("</row>");
    }
    out.push_str("</sheetData>");
    if head && sh.rows.len() > 1 {
        let _ = write!(out, r#"<autoFilter ref="A1:{}{}"/>"#, col_name(n - 1), sh.rows.len());
    }
    out + "</worksheet>"
}

fn styles() -> String {
    let each = |f: &dyn Fn(usize, &str, &str) -> String| TONES.iter().enumerate().map(|(i, t)| f(i, t.1, t.2)).collect::<String>();
    let fmts: String = (1..DECS).map(|d| format!(r##"<numFmt numFmtId="{}" formatCode="#,##0.{}"/>"##, 164 + d, "0".repeat(d))).collect();
    let solid =
        |c: &str| format!(r#"<fill><patternFill patternType="solid"><fgColor rgb="FF{c}"/><bgColor indexed="64"/></patternFill></fill>"#);
    let decs: String = (0..DECS)
        .map(|d| {
            let id = if d == 0 { 3 } else { 164 + d };
            format!(r#"<xf numFmtId="{id}" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/>"#)
        })
        .collect();
    [
        format!("{HEAD}\n<styleSheet xmlns=\"{MAIN}\"><numFmts count=\"{}\">{fmts}</numFmts>", DECS - 1),
        format!(
            r#"<fonts count="{}"><font><sz val="11"/>{FACE}</font><font><b/><sz val="11"/>{FACE}</font>{}</fonts>"#,
            2 + TONES.len(),
            each(&|_, _, ink| format!(r#"<font><b/><sz val="11"/><color rgb="FF{ink}"/>{FACE}</font>"#))
        ),
        format!(
            r#"<fills count="{}"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill>{}{}</fills>"#,
            3 + TONES.len(),
            solid("DCE6EE"),
            each(&|_, bg, _| solid(bg))
        ),
        r#"<borders count="2"><border><left/><right/><top/><bottom/><diagonal/></border><border><left/><right/><top/>"#.into(),
        r#"<bottom style="thin"><color rgb="FF8EA3B4"/></bottom><diagonal/></border></borders>"#.into(),
        r#"<cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs>"#.into(),
        format!(r#"<cellXfs count="{}"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/>"#, DEC0 + DECS),
        r#"<xf numFmtId="0" fontId="1" fillId="2" borderId="1" xfId="0" applyFont="1" applyFill="1" applyBorder="1"/>"#.into(),
        each(&|i, _, _| {
            format!(r#"<xf numFmtId="0" fontId="{}" fillId="{}" borderId="0" xfId="0" applyFont="1" applyFill="1"/>"#, 2 + i, 3 + i)
        }),
        each(&|i, _, _| format!(r#"<xf numFmtId="0" fontId="0" fillId="{}" borderId="0" xfId="0" applyFill="1"/>"#, 3 + i)),
        decs,
        r#"</cellXfs><cellStyles count="1"><cellStyle name="Normal" xfId="0" builtinId="0"/></cellStyles></styleSheet>"#.into(),
    ]
    .concat()
}

/// zip に入れるファイルの名前と中身。
fn files(sheets: &[Sheet]) -> Vec<(String, String)> {
    let names = sheet_names(sheets);
    let over = |part: &str, kind: &str| format!(r#"<Override PartName="/xl/{part}.xml" ContentType="{TYPE}.{kind}+xml"/>"#);
    let link = |id: usize, kind: &str, to: &str| format!(r#"<Relationship Id="rId{id}" Type="{REL}/{kind}" Target="{to}"/>"#);
    let per = |f: &dyn Fn(usize, &str) -> String| names.iter().enumerate().map(|(i, n)| f(i + 1, n)).collect::<String>();
    let filters: String = sheets
        .iter()
        .enumerate()
        .filter(|(_, s)| s.head && s.rows.len() > 1)
        .map(|(i, s)| {
            let last = col_name(s.rows.iter().map(Vec::len).max().unwrap_or(0).max(1) - 1);
            let (name, n) = (xml(&names[i].replace('\'', "''")), s.rows.len());
            format!(r#"<definedName name="_xlnm._FilterDatabase" localSheetId="{i}" hidden="1">'{name}'!$A$1:${last}${n}</definedName>"#)
        })
        .collect();
    let filters = if filters.is_empty() { filters } else { format!("<definedNames>{filters}</definedNames>") };
    let mut out = vec![
        (
            "[Content_Types].xml".to_string(),
            format!(
                "{HEAD}\n<Types xmlns=\"{PKG}/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/>{}{}{}</Types>",
                over("workbook", "sheet.main"),
                over("styles", "styles"),
                per(&|i, _| over(&format!("worksheets/sheet{i}"), "worksheet"))
            ),
        ),
        (
            "_rels/.rels".into(),
            format!("{HEAD}\n<Relationships xmlns=\"{PKG}/relationships\">{}</Relationships>", link(1, "officeDocument", "xl/workbook.xml")),
        ),
        (
            "xl/workbook.xml".into(),
            format!(
                "{HEAD}\n<workbook xmlns=\"{MAIN}\" xmlns:r=\"{REL}\"><sheets>{}</sheets>{filters}</workbook>",
                per(&|i, n| format!(r#"<sheet name="{}" sheetId="{i}" r:id="rId{i}"/>"#, xml(n)))
            ),
        ),
        (
            "xl/_rels/workbook.xml.rels".into(),
            format!(
                "{HEAD}\n<Relationships xmlns=\"{PKG}/relationships\">{}{}</Relationships>",
                per(&|i, _| link(i, "worksheet", &format!("worksheets/sheet{i}.xml"))),
                link(names.len() + 1, "styles", "styles.xml")
            ),
        ),
        ("xl/styles.xml".into(), styles()),
    ];
    out.extend(sheets.iter().enumerate().map(|(i, s)| (format!("xl/worksheets/sheet{}.xml", i + 1), sheet_xml(s))));
    out
}

/// シートの並び → .xlsx のバイト列。
pub fn build(sheets: &[Sheet]) -> std::io::Result<Vec<u8>> {
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let how = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, text) in files(sheets) {
        z.start_file(name, how)?;
        z.write_all(text.as_bytes())?;
    }
    Ok(z.finish()?.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    fn sheet_of(v: &Value) -> Sheet {
        let rows = |v: &Value| v.as_array().unwrap().iter().map(|r| r.as_array().unwrap().clone()).collect::<Vec<_>>();
        let tint = |v: &Value| {
            let tone = TONES.iter().find(|t| Some(t.0) == v["tone"].as_str())?.0;
            Some((tone, v["whole"] == true))
        };
        Sheet {
            name: v["name"].as_str().unwrap().into(),
            rows: rows(&v["rows"]),
            head: v["header"] != false,
            tints: v["paint"].as_array().map_or(vec![], |_| rows(&v["paint"]).iter().map(|r| r.iter().map(tint).collect()).collect()),
            digits: v["digits"].as_array().map_or(vec![], |d| d.iter().map(|x| x.as_u64().map(|x| x as u32)).collect()),
        }
    }

    /// 今の画面の部品（xlsx-writer.js）と、1 つずつのファイルの字が同じ（答えは xlsx-check.mjs が今の画面の部品で書いた物）。
    #[test]
    fn same_files_as_the_web() {
        let d: Value = serde_json::from_str(include_str!("../../../../program/tests/fixtures/xlsx_cases.json")).unwrap();
        for c in d["cases"].as_array().unwrap() {
            let sheets: Vec<Sheet> = c["sheets"].as_array().unwrap().iter().map(sheet_of).collect();
            let mut z = zip::ZipArchive::new(Cursor::new(build(&sheets).unwrap())).unwrap();
            let want = c["files"].as_array().unwrap();
            assert_eq!(z.len(), want.len(), "{}", c["name"]);
            for (i, w) in want.iter().enumerate() {
                let mut f = z.by_index(i).unwrap();
                assert_eq!(f.name().unwrap(), w[0].as_str().unwrap(), "{}", c["name"]);
                let mut got = String::new();
                f.read_to_string(&mut got).unwrap();
                assert_eq!(got, w[1].as_str().unwrap(), "{}: {}", c["name"], w[0]);
            }
        }
    }

    #[test]
    fn numbers_only_when_they_come_back_the_same() {
        for t in ["0", "-12", "1200.5", "1e-05", "123456789012345", "2E+10"] {
            assert!(is_num(t), "{t}");
        }
        for t in ["", "-", "007", "1234567890123456", "1.", ".5", "1e", "1e1234", "+1", "1,200", "１", "1 "] {
            assert!(!is_num(t), "{t}");
        }
        // 窓の答えの 5.0 は、今の画面と同じ「5」の字に
        assert_eq!(text_of(&serde_json::json!(5.0)).as_deref(), Some("5"));
    }
}

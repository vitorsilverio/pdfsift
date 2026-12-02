//! `--json` (docs/uso.md): the JSON parses, mirrors the Markdown (headings, tables,
//! images) on kitchen-sink and images, carries the warnings, writes the same images and
//! is deterministic. Needs PDFium (skipped with a message otherwise).

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

/// Runs pdfsift; returns its stderr, or None when PDFium is missing.
fn run(pdf: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new(env!("CARGO_BIN_EXE_pdfsift"))
        .arg(pdf)
        .args(args)
        .output()
        .expect("failed to run pdfsift");
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    // Exit 4: no text in the whole selection (decision 0007), the output is written.
    if !out.status.success() && out.status.code() != Some(4) {
        if stderr.contains("PDFium library not found") {
            eprintln!("SKIPPED: PDFium not found (set PDFSIFT_PDFIUM to run this test)");
            return None;
        }
        panic!(
            "pdfsift failed on {} ({}): {stderr}",
            pdf.display(),
            out.status
        );
    }
    Some(stderr)
}

fn pdfs(doc: &str) -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/corpus/generated")
        .join(doc)
        .join("out");
    let mut v: Vec<PathBuf> = std::fs::read_dir(&dir)
        .expect("corpus dir")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "pdf"))
        .collect();
    v.sort();
    assert!(!v.is_empty(), "no PDFs in {}", dir.display());
    v
}

fn scratch(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("json")
        .join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("create test dir");
    d
}

/// Undoes the Markdown escaping of plain text (`\*`, `\[`, `\#`, `\|`…).
fn unescape(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' && chars.peek().is_some_and(char::is_ascii_punctuation) {
            continue;
        }
        out.push(c);
    }
    out
}

fn items<'a>(doc: &'a Value, ty: &str) -> Vec<&'a Value> {
    doc["items"]
        .as_array()
        .expect("items")
        .iter()
        .filter(|i| i["type"] == ty)
        .collect()
}

fn files(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .map(|r| {
            r.filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

fn check(pdf: &Path) -> Option<()> {
    let name = format!(
        "{}-{}",
        pdf.parent()?.parent()?.file_name()?.to_string_lossy(),
        pdf.file_stem()?.to_string_lossy()
    );
    let (dm, dj) = (
        scratch(&format!("{name}-md")),
        scratch(&format!("{name}-json")),
    );
    let (md_path, json_path) = (dm.join("out.md"), dj.join("out.json"));
    let md_err = run(pdf, &["-o", md_path.to_str()?])?;
    let json_err = run(pdf, &["--json", "-o", json_path.to_str()?])?;
    let md = std::fs::read_to_string(&md_path).expect("markdown");
    let text = std::fs::read_to_string(&json_path).expect("json");
    let doc: Value = serde_json::from_str(&text).expect("valid JSON");
    let ctx = pdf.display();

    // Top level, in this key order.
    let keys: Vec<&str> = doc
        .as_object()
        .expect("object")
        .keys()
        .map(String::as_str)
        .collect();
    let mut sorted = keys.clone();
    sorted.sort();
    let mut expected = vec![
        "schema",
        "source",
        "pages",
        "images_dir",
        "warnings",
        "items",
    ];
    expected.sort();
    assert_eq!(sorted, expected, "{ctx}");
    assert!(
        text.find("\"source\"") < text.find("\"items\""),
        "{ctx}: key order"
    );
    // Decision 0010: the format version is the first key.
    assert!(
        text.trim_start().starts_with("{\n  \"schema\": 1,"),
        "{ctx}: schema first"
    );
    assert_eq!(doc["source"], pdf.file_name()?.to_string_lossy().as_ref());

    // Warnings: the same as on stderr, in the same order.
    let stderr: Vec<&str> = json_err
        .lines()
        .filter_map(|l| l.strip_prefix("warning: "))
        .collect();
    let warnings: Vec<&str> = doc["warnings"]
        .as_array()?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert_eq!(warnings, stderr, "{ctx}: warnings");
    assert_eq!(md_err, json_err, "{ctx}: stderr differs with --json");

    // Headings.
    let md_heads: Vec<(u64, String)> = md
        .lines()
        .filter(|l| l.starts_with('#'))
        .map(|l| {
            let level = l.chars().take_while(|&c| c == '#').count() as u64;
            (level, unescape(l[level as usize..].trim_start()))
        })
        .collect();
    let json_heads: Vec<(u64, String)> = items(&doc, "heading")
        .iter()
        .map(|h| {
            (
                h["level"].as_u64().unwrap_or(0),
                h["text"].as_str().unwrap_or("").to_string(),
            )
        })
        .collect();
    assert_eq!(json_heads, md_heads, "{ctx}: headings");

    // Tables: one per delimiter row, same header cells.
    let lines: Vec<&str> = md.lines().collect();
    let md_headers: Vec<Vec<String>> = lines
        .windows(2)
        .filter(|w| w[1].starts_with("|---") || w[1].starts_with("|:---"))
        .map(|w| {
            let row = w[0].trim_start_matches('|').trim_end_matches('|');
            row.replace("\\|", "\u{0}")
                .split('|')
                .map(|c| unescape(&c.trim().replace('\u{0}', "|")))
                .collect()
        })
        .collect();
    let json_headers: Vec<Vec<String>> = items(&doc, "table")
        .iter()
        .map(|t| {
            t["header"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .collect();
    assert_eq!(json_headers, md_headers, "{ctx}: tables");
    for t in items(&doc, "table") {
        let cols = t["align"].as_array()?.len();
        assert_eq!(t["header"].as_array()?.len(), cols, "{ctx}");
        for r in t["rows"].as_array()? {
            assert_eq!(r.as_array()?.len(), cols, "{ctx}: row width");
        }
    }

    // Images: the same destinations in the same order, and the same files written.
    let md_images: Vec<String> = md
        .lines()
        .filter_map(|l| {
            let rest = l.strip_prefix("![")?;
            let (_, dest) = rest.split_once("](")?;
            let dest = dest.strip_suffix(')')?;
            let dest = dest.split_once(" \"").map_or(dest, |(d, _)| d);
            Some(
                dest.trim_start_matches('<')
                    .trim_end_matches('>')
                    .to_string(),
            )
        })
        .collect();
    let json_images: Vec<String> = items(&doc, "image")
        .iter()
        .filter_map(|i| i["path"].as_str().map(str::to_string))
        .collect();
    assert_eq!(json_images, md_images, "{ctx}: images");
    assert_eq!(
        files(&dj.join("out_assets")),
        files(&dm.join("out_assets")),
        "{ctx}: image files"
    );

    // Every item has a page among the selected ones.
    let selected: Vec<u64> = doc["pages"]["selected"]
        .as_array()?
        .iter()
        .filter_map(Value::as_u64)
        .collect();
    for it in doc["items"].as_array()? {
        let p = it["page"].as_u64().expect("page field");
        assert!(selected.contains(&p), "{ctx}: page {p} not selected");
    }

    // Deterministic.
    let again = scratch(&format!("{name}-again")).join("out.json");
    run(pdf, &["--json", "-o", again.to_str()?])?;
    assert_eq!(
        std::fs::read_to_string(&again).ok()?,
        text,
        "{ctx}: determinism"
    );
    Some(())
}

#[test]
fn json_mirrors_markdown_on_kitchen_sink_and_images() {
    for pdf in pdfs("kitchen-sink").iter().chain(&pdfs("images")) {
        if check(pdf).is_none() {
            return;
        }
    }
}

#[test]
fn json_lists_tables_and_scans() {
    let ks = pdfs("kitchen-sink");
    let pdf = ks
        .iter()
        .find(|p| p.ends_with("pandoc-lualatex.pdf"))
        .expect("kitchen-sink LaTeX");
    let d = scratch("lists");
    let path = d.join("out.json");
    if run(
        pdf,
        &["--json", "--no-images", "-o", path.to_str().unwrap()],
    )
    .is_none()
    {
        return;
    }
    let doc: Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).expect("valid JSON");
    assert_eq!(doc["images_dir"], Value::Null);
    let lists = items(&doc, "list");
    let ordered = lists
        .iter()
        .find(|l| l["ordered"] == true)
        .expect("an ordered list");
    let entries = ordered["items"].as_array().unwrap();
    assert_eq!(entries[0]["number"], 1);
    assert_eq!(entries[0]["depth"], 0);
    assert!(
        entries.iter().any(|e| e["depth"] == 1),
        "nested items: {entries:?}"
    );
    assert!(!items(&doc, "code").is_empty());
    // --no-images: images keep their alt text, with a null path.
    for i in items(&doc, "image") {
        assert_eq!(i["path"], Value::Null);
        assert_ne!(i["alt"], "");
    }

    let images = pdfs("images");
    let pdf = images
        .iter()
        .find(|p| p.ends_with("chrome.pdf"))
        .expect("images Chrome");
    let d = scratch("scans");
    let path = d.join("out.json");
    run(
        pdf,
        &["--json", "--pages", "4", "-o", path.to_str().unwrap()],
    );
    let doc: Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).expect("valid JSON");
    assert_eq!(doc["pages"]["selected"], serde_json::json!([4]));
    let all = doc["items"].as_array().unwrap();
    assert_eq!(all[0]["type"], "scanned_page");
    assert_eq!(all[1]["type"], "image");
    assert_eq!(all[1]["kind"], "scan");
    assert!(d.join(all[1]["path"].as_str().unwrap()).is_file());
}

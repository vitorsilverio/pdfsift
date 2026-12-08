//! `docs/schema/pdfsift.schema.json` (decision 0010) against the real output: `--json`
//! (with images written, and with `--no-images`), `info --json` and `toc --json` of
//! every corpus PDF must validate.
//!
//! The published schema is permissive on purpose: consumers must ignore fields and item
//! types they do not know (additive changes keep `schema: 1`). The test validates
//! against a **strict** copy instead (no undeclared field, no undeclared item type), so
//! a field added to the code without being added to the schema fails here.
//!
//! The corpus part needs PDFium (skipped with a message otherwise).

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn published() -> Value {
    let path = root().join("docs/schema/pdfsift.schema.json");
    let text = std::fs::read_to_string(&path).expect("read the schema");
    serde_json::from_str(&text).expect("the schema is JSON")
}

/// Item types the schema declares (the `const` of each `if` in `item.allOf`).
fn item_types(schema: &Value) -> Vec<String> {
    schema["$defs"]["item"]["allOf"]
        .as_array()
        .expect("item.allOf")
        .iter()
        .filter_map(|c| c["if"]["properties"]["type"]["const"].as_str())
        .map(str::to_string)
        .collect()
}

/// The schema with every object closed (`additionalProperties: false` on each
/// `"type": "object"` schema that lists its `properties`; the generic `item`, whose fields come from its
/// `allOf` branches, is closed by restricting `type` to the declared item types).
fn strict(schema: &Value) -> Value {
    fn close(v: &mut Value) {
        match v {
            Value::Object(m) => {
                // Only object schemas: an `if` discriminator (`{"properties": {"type":
                // {"const": …}}}`) must stay open, or no branch would ever apply and
                // every item would pass.
                if m.get("type") == Some(&json!("object"))
                    && m.contains_key("properties")
                    && !m.contains_key("allOf")
                {
                    m.insert("additionalProperties".into(), Value::Bool(false));
                }
                m.values_mut().for_each(close);
            }
            Value::Array(a) => a.iter_mut().for_each(close),
            _ => {}
        }
    }
    let mut s = schema.clone();
    close(&mut s);
    let types = item_types(schema);
    s["$defs"]["item"]["properties"]["type"] = json!({ "enum": types });
    s
}

/// The same schema rooted at `#/$defs/<def>` (`info`, `toc`).
fn rooted(schema: &Value, def: &str) -> Value {
    let mut s = schema.clone();
    s["$ref"] = Value::String(format!("#/$defs/{def}"));
    s
}

fn validator(schema: &Value) -> jsonschema::Validator {
    jsonschema::validator_for(schema).expect("the schema compiles")
}

fn errors(v: &jsonschema::Validator, doc: &Value) -> Vec<String> {
    v.iter_errors(doc)
        .map(|e| format!("{} at {}", e, e.instance_path()))
        .collect()
}

#[test]
fn schema_is_valid_and_strict_copy_closes_objects() {
    let schema = published();
    jsonschema::meta::validate(&schema).expect("valid against its meta-schema");
    assert_eq!(
        item_types(&schema),
        [
            "heading",
            "paragraph",
            "quote",
            "list",
            "code",
            "table",
            "table_layout",
            "image",
            "figure_text",
            "footnote",
            "scanned_page",
            "ocr_page",
            "no_text_layer",
            "blank_page"
        ]
    );
    let doc = |items: Value| {
        json!({
            "schema": 1, "source": "x.pdf", "pages": {"selected": [1], "total": 1},
            "images_dir": null, "warnings": [], "items": items
        })
    };
    let (open, closed) = (validator(&schema), validator(&strict(&schema)));
    let good = doc(json!([{"type": "heading", "page": 1, "level": 2, "text": "A"}]));
    assert!(errors(&closed, &good).is_empty());
    // A known type with a wrong shape fails in both.
    let bad = doc(json!([{"type": "heading", "page": 1, "level": 7, "text": "A"}]));
    assert!(!open.is_valid(&bad) && !closed.is_valid(&bad));
    let bad = doc(json!([{"type": "image", "page": 1, "alt": "", "kind": "image"}]));
    assert!(!open.is_valid(&bad), "image without path");
    assert!(!open.is_valid(&doc(json!([{"type": "paragraph", "text": "A"}]))));
    // Additive changes (decision 0010): accepted by the published schema, caught by
    // the strict copy so the schema cannot fall behind the code.
    for additive in [
        doc(json!([{"type": "paragraph", "page": 1, "text": "A", "lang": "pt"}])),
        doc(json!([{"type": "math", "page": 1, "tex": "x^2"}])),
    ] {
        assert!(open.is_valid(&additive));
        assert!(!closed.is_valid(&additive));
    }
    let mut v1 = good.clone();
    v1["schema"] = json!(2);
    assert!(!open.is_valid(&v1), "schema 2 is another format");
}

/// Runs pdfsift; stdout, or None when PDFium is missing.
fn run(args: &[&str]) -> Option<String> {
    let out = Command::new(env!("CARGO_BIN_EXE_pdfsift"))
        .args(args)
        .output()
        .expect("failed to run pdfsift");
    let stderr = String::from_utf8_lossy(&out.stderr);
    // Exit 4: no text in the whole selection (decision 0007); the output is written.
    if !out.status.success() && out.status.code() != Some(4) {
        if stderr.contains("PDFium library not found") {
            eprintln!("SKIPPED: PDFium not found (set PDFSIFT_PDFIUM to run this test)");
            return None;
        }
        panic!("pdfsift {args:?} failed: {stderr}");
    }
    Some(String::from_utf8(out.stdout).expect("UTF-8"))
}

fn corpus() -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(rd) = std::fs::read_dir(dir) else {
            return;
        };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().is_some_and(|e| e == "pdf") {
                out.push(p);
            }
        }
    }
    let mut v = Vec::new();
    walk(&root().join("tests/corpus/generated"), &mut v);
    v.retain(|p| p.parent().is_some_and(|d| d.ends_with("out")));
    walk(&root().join("tests/corpus/third-party"), &mut v);
    v.sort();
    assert!(v.len() >= 30, "corpus PDFs: {}", v.len());
    v
}

fn parse(text: &str, ctx: &str) -> Value {
    serde_json::from_str(text).unwrap_or_else(|e| panic!("{ctx}: not JSON: {e}"))
}

#[test]
fn whole_corpus_validates_against_the_schema() {
    let schema = strict(&published());
    let convert = validator(&schema);
    let info = validator(&rooted(&schema, "info"));
    let toc = validator(&rooted(&schema, "toc"));
    let find = validator(&rooted(&schema, "find"));
    let tmp = Path::new(env!("CARGO_TARGET_TMPDIR")).join("json-schema");
    let mut failures = Vec::new();
    let mut seen_types = std::collections::BTreeSet::new();
    for (i, pdf) in corpus().iter().enumerate() {
        let p = pdf.to_str().expect("UTF-8 path");
        let dir = tmp.join(i.to_string());
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create test dir");
        let out = dir.join("out.json");
        let Some(_) = run(&[p, "--json", "-o", out.to_str().expect("UTF-8 path")]) else {
            return;
        };
        let with_images = std::fs::read_to_string(&out).expect("--json -o output");
        let Some(no_images) = run(&[p, "--json", "--no-images"]) else {
            return;
        };
        let Some(info_out) = run(&["info", p, "--json"]) else {
            return;
        };
        let Some(toc_out) = run(&["toc", p, "--json"]) else {
            return;
        };
        // "e" is in every text; a scan has no hit and says so.
        let Some(find_out) = run(&["find", p, "e", "--json", "--max", "1000"]) else {
            return;
        };
        for (what, v, text) in [
            ("--json", &convert, &with_images),
            ("--json --no-images", &convert, &no_images),
            ("info --json", &info, &info_out),
            ("toc --json", &toc, &toc_out),
            ("find --json", &find, &find_out),
        ] {
            let ctx = format!("{} {what}", pdf.display());
            let doc = parse(text, &ctx);
            // Decision 0010: the version is the first key.
            assert!(
                text.trim_start()
                    .trim_start_matches('{')
                    .trim_start()
                    .starts_with("\"schema\":"),
                "{ctx}: schema is not the first key"
            );
            for e in errors(v, &doc) {
                failures.push(format!("{ctx}: {e}"));
            }
            if what.starts_with("--json") {
                for it in doc["items"].as_array().into_iter().flatten() {
                    if let Some(t) = it["type"].as_str() {
                        seen_types.insert(t.to_string());
                    }
                }
            }
        }
        // --no-images (decision 0010): no file, no null-path image without text.
        let doc = parse(&no_images, p);
        assert_eq!(doc["images_dir"], Value::Null, "{p}");
        for it in doc["items"].as_array().into_iter().flatten() {
            if it["type"] == "image" {
                assert_eq!(it["path"], Value::Null, "{p}");
                assert_ne!(it["alt"], "", "{p}: image item without text");
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    // The corpus exercises the main item types (a guard against a test that validates
    // nothing because the output became empty).
    for t in [
        "heading",
        "paragraph",
        "list",
        "code",
        "table",
        "table_layout",
        "image",
        "footnote",
        "quote",
        "scanned_page",
    ] {
        assert!(seen_types.contains(t), "no `{t}` item in the corpus");
    }
    eprintln!("item types seen: {seen_types:?}");
}

/// Decision 0010 on the Markdown side, over the whole corpus with `--no-images`: the
/// metadata comment is the first line, one `<!-- page: N -->` per page in order (none
/// with `--no-page-markers`, the rest unchanged), no image link and no empty image mark,
/// and every comment is one of the documented forms.
#[test]
fn markdown_comments_follow_decision_0010() {
    for pdf in corpus() {
        let p = pdf.to_str().expect("UTF-8 path");
        let name = pdf.file_name().and_then(|n| n.to_str()).expect("file name");
        let Some(md) = run(&[p, "--no-images"]) else {
            return;
        };
        let Some(bare) = run(&[p, "--no-images", "--no-page-markers"]) else {
            return;
        };
        let first = md.lines().next().unwrap_or("");
        let head = format!("<!-- pdfsift: source={name} pages=");
        assert!(
            first.starts_with(&head) && first.ends_with(" -->"),
            "{p}: first line {first:?}"
        );
        assert!(!first.contains(" images="), "{p}: --no-images wrote images");
        let total: usize = first
            .trim_end_matches(" -->")
            .rsplit('/')
            .next()
            .and_then(|n| n.parse().ok())
            .unwrap_or_else(|| panic!("{p}: no page total in {first:?}"));
        let markers: Vec<usize> = md
            .lines()
            .filter_map(|l| l.strip_prefix("<!-- page: ")?.strip_suffix(" -->"))
            .map(|n| n.parse().expect("page number"))
            .collect();
        assert_eq!(
            markers,
            (1..=total).collect::<Vec<_>>(),
            "{p}: page markers"
        );
        assert_eq!(bare.lines().next(), Some(first), "{p}");
        let content = |s: &str| -> Vec<String> {
            s.lines()
                .filter(|l| !l.is_empty() && !l.starts_with("<!-- page: "))
                .map(str::to_string)
                .collect()
        };
        assert!(!bare.contains("<!-- page: "), "{p}: --no-page-markers");
        assert_eq!(content(&bare), content(&md), "{p}: --no-page-markers");
        for l in md.lines() {
            assert!(
                !l.starts_with("!["),
                "{p}: image link with --no-images: {l}"
            );
            assert!(!l.starts_with(r"\[image: \]"), "{p}: empty image mark");
            if l.starts_with("<!--") {
                assert!(
                    ["<!-- pdfsift: ", "<!-- page: ", "<!-- figure text: "]
                        .iter()
                        .any(|f| l.starts_with(f)),
                    "{p}: undocumented comment {l}"
                );
            }
        }
    }
}

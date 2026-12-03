//! The message catalogue (0.7.0-c, finding 042): every user-facing message of pdfsift as
//! one text, compared with `tests/messages/catalogue.txt`. A change to any message shows
//! up as a diff of that file in review. The messages are rendered by the functions that
//! emit them (no copy of the text lives here), with sample arguments, so the catalogue
//! needs no PDFium and no fixtures.
//!
//! After an intended change:
//!
//! ```sh
//! PDFSIFT_UPDATE_SNAPSHOTS=1 cargo test --bin pdfsift catalogue
//! git diff tests/messages
//! ```
//!
//! `--help` is pinned the same way by `tests/help.rs` (`tests/messages/help.txt`).

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::engine::{self, PdfError, Security};
use crate::info::{self, Info};
use crate::{assets, convert, markdown, mcp, watchdog};

/// One message: id, where it is emitted, exit code (`-` for warnings and tool results),
/// when it fires, and its text exactly as the user or agent sees it.
struct Entry {
    id: &'static str,
    channel: &'static str,
    exit: &'static str,
    when: &'static str,
    text: String,
}

fn e(
    id: &'static str,
    channel: &'static str,
    exit: &'static str,
    when: &'static str,
    text: impl Into<String>,
) -> Entry {
    Entry {
        id,
        channel,
        exit,
        when,
        text: text.into(),
    }
}

/// A CLI error: `error: <message>` on stderr; the exit code comes from the error itself.
fn cli_error(id: &'static str, when: &'static str, err: &PdfError, out: &mut Vec<Entry>) {
    let exit: &'static str = match err.exit_code() {
        1 => "1",
        2 => "2",
        3 => "3",
        _ => "4",
    };
    out.push(e(id, "stderr", exit, when, format!("error: {err}")));
}

fn pages(spec: &str) -> Vec<pdfium_render::prelude::PdfPageIndex> {
    crate::dump::parse_pages(Some(spec))
        .expect("sample spec parses")
        .expect("some pages")
}

/// Text of a tool result (`content[0].text`) and whether it is an error.
fn tool_text(name: &str, args: &Value) -> String {
    let r = mcp::call_tool(Some(&json!({ "name": name, "arguments": args })))
        .expect("tool call result");
    format!(
        "{}{}",
        if r["isError"] == true {
            "isError: "
        } else {
            ""
        },
        r["content"][0]["text"].as_str().unwrap_or_default()
    )
}

fn rpc_error(line: &str) -> String {
    let r = mcp::handle_line(line.as_bytes()).expect("a reply");
    format!(
        "{} {}",
        r["error"]["code"],
        r["error"]["message"].as_str().unwrap_or_default()
    )
}

fn entries() -> Vec<Entry> {
    let mut v = Vec::new();
    let doc = PathBuf::from("doc.pdf");

    // ------------------------------------------------------------ CLI errors
    cli_error(
        "no-input",
        "no file and no subcommand",
        &PdfError::Usage(crate::NO_INPUT.into()),
        &mut v,
    );
    cli_error(
        "not-found",
        "the file does not exist (any command)",
        &PdfError::NotFound(doc.clone()),
        &mut v,
    );
    cli_error(
        "directory",
        "the path is a directory",
        &PdfError::Directory(PathBuf::from("docs")),
        &mut v,
    );
    cli_error(
        "unreadable",
        "the file exists but cannot be read (permissions, I/O)",
        &PdfError::Unreadable(doc.clone(), "Permission denied (os error 13)".into()),
        &mut v,
    );
    cli_error(
        "not-pdf-empty",
        "a zero-byte file",
        &PdfError::NotPdf {
            path: doc.clone(),
            start: String::new(),
        },
        &mut v,
    );
    cli_error(
        "not-pdf",
        "no %PDF- header in the first 1024 bytes (HTML page, text, ZIP)",
        &PdfError::NotPdf {
            path: doc.clone(),
            start: "<html><head>".into(),
        },
        &mut v,
    );
    cli_error(
        "damaged",
        "PDFium cannot open it even after its repair pass",
        &PdfError::Damaged(doc.clone(), "its structure is corrupted".into()),
        &mut v,
    );
    cli_error(
        "damaged-no-pages",
        "it opens but has no pages",
        &PdfError::Damaged(doc.clone(), "it has no pages".into()),
        &mut v,
    );
    cli_error(
        "encrypted",
        "a user password is needed and none was given",
        &PdfError::Encrypted {
            path: doc.clone(),
            password_given: false,
        },
        &mut v,
    );
    cli_error(
        "wrong-password",
        "the --password given opens neither as user nor as owner password",
        &PdfError::Encrypted {
            path: doc.clone(),
            password_given: true,
        },
        &mut v,
    );
    cli_error(
        "unsupported-security",
        "a security handler PDFium does not implement",
        &PdfError::UnsupportedSecurity(doc.clone()),
        &mut v,
    );
    for (id, spec, when) in [
        ("pages-not-a-number", "abc", "--pages is not a number"),
        ("pages-zero", "0", "--pages starts below 1"),
        ("pages-backwards", "3-1", "--pages range runs backwards"),
        ("pages-empty-part", "1,,3", "--pages has an empty part"),
    ] {
        let err = crate::pages(Some(spec)).expect_err("invalid spec");
        v.push(e(id, "stderr", "2", when, format!("error: {err}")));
    }
    let p99 = pages("99");
    for (id, count, when) in [
        ("pages-beyond", 3, "--pages names a page past the last one"),
        ("pages-beyond-one", 1, "the same, a one-page document"),
    ] {
        let err = convert::check_selection(&doc, count, Some(&p99)).expect_err("beyond");
        cli_error(id, when, &err, &mut v);
    }
    for (id, scanned, one, selected, when) in [
        (
            "no-text-scanned-all",
            true,
            false,
            false,
            "exit 4, no --pages, every page scanned",
        ),
        (
            "no-text-scanned-one",
            true,
            true,
            true,
            "exit 4, one selected page, scanned",
        ),
        (
            "no-text-blank-all",
            false,
            false,
            false,
            "exit 4, every page blank or images only",
        ),
        (
            "no-text-blank-selected",
            false,
            false,
            true,
            "exit 4, several selected pages blank or images only",
        ),
    ] {
        let err = convert::no_text_error(&doc, scanned, one, selected);
        cli_error(id, when, &err, &mut v);
    }
    v.push(e(
        "output-not-writable",
        "stderr",
        "1",
        "-o names a file that cannot be written",
        format!(
            "error: {}",
            anyhow::anyhow!("os error")
                .context(convert::output_not_writable(Path::new("out/doc.md")))
        ),
    ));
    v.push(e(
        "assets-bad-dir",
        "stderr",
        "1",
        "the assets directory cannot be resolved to an absolute path",
        format!("error: {}", assets::msg::bad_dir(Path::new("doc_assets"))),
    ));
    v.push(e(
        "stdout-failed",
        "stderr",
        "1",
        "stdout cannot be written (not a closed pipe)",
        format!("error: {}: <os error>", convert::STDOUT_FAILED),
    ));
    v.push(e(
        "pdfium-not-found",
        "stderr",
        "1",
        "no PDFium library next to the executable, in PDFSIFT_PDFIUM or in the system path",
        // The library name and the platform folder differ per OS: fixed for the snapshot.
        engine::not_found(&[PathBuf::from("<exe dir>/<library>")], "not found")
            .to_string()
            .replace(
                pdfium_render::prelude::Pdfium::pdfium_platform_library_name()
                    .to_string_lossy()
                    .as_ref(),
                "<library>",
            )
            .replace(engine::platform_dir(), "<platform>")
            .replacen("PDFium library", "error: PDFium library", 1),
    ));
    v.push(e(
        "pdfium-load-failed",
        "stderr",
        "1",
        "a PDFium library file was found but does not load",
        format!("error: {}", engine::load_failed(Path::new("<library>"))),
    ));
    v.push(e(
        "watchdog-file",
        "stderr",
        "1",
        "no progress for 60 s (PDFSIFT_STALL_SECS) in a command that reads a PDF; the page is the one being processed",
        format!("error: {}", watchdog::stall_message(Some("doc.pdf"), 60, 7)),
    ));
    v.push(e(
        "watchdog-file-no-page",
        "stderr",
        "1",
        "the same, before the first page is known",
        format!("error: {}", watchdog::stall_message(Some("doc.pdf"), 60, 0)),
    ));
    v.push(e(
        "watchdog-mcp",
        "stderr (server log)",
        "1",
        "the same, in `pdfsift mcp`: the server ends with the request",
        format!("error: {}", watchdog::stall_message(None, 60, 7)),
    ));

    // ------------------------------------------------------------ warnings
    let restricted = Security {
        revision: Some(3),
        permissions: 0xFFFF_FFC0,
        user_permissions: 0xFFFF_FFC0,
    };
    v.push(e(
        "warn-copy-restricted",
        "stderr / JSON warnings",
        "-",
        "the permissions forbid copying text (bit 5 of /P) and no owner password was given",
        format!(
            "warning: {}",
            engine::permission_warning(&doc, &restricted).expect("restricted")
        ),
    ));
    v.push(e(
        "warn-password-not-needed",
        "stderr / JSON warnings",
        "-",
        "--password was given but the file opens without it",
        format!("warning: {}", engine::wrong_password_warning(&doc)),
    ));
    let img = |n: usize| Some(format!("/tmp/pdfsift/doc-1a2b3c4d/p{n:03}-page.png"));
    for (id, no_layer, ocr, when) in [
        (
            "warn-scanned-one",
            vec![(3, img(3))],
            vec![],
            "one page without text layer, image saved",
        ),
        (
            "warn-scanned-one-unsaved",
            vec![(3, None)],
            vec![],
            "one page without text layer, no image (--no-images)",
        ),
        (
            "warn-scanned-many",
            vec![(1, img(1)), (2, img(2)), (3, img(3))],
            vec![],
            "several pages without text layer: one warning with the first and last image",
        ),
        (
            "warn-scanned-many-unsaved",
            vec![(1, None), (2, None)],
            vec![],
            "several pages without text layer, no images",
        ),
        (
            "warn-ocr-one",
            vec![],
            vec![5],
            "one scanned page whose text is an OCR layer",
        ),
        (
            "warn-ocr-many",
            vec![],
            vec![5, 6, 9],
            "several scanned pages with an OCR layer",
        ),
    ] {
        let w = markdown::scan_warnings(&no_layer, &ocr);
        v.push(e(
            id,
            "stderr / JSON warnings",
            "-",
            when,
            format!("warning: {}", w[0]),
        ));
    }
    v.push(e(
        "warn-scan-not-saved",
        "stderr / JSON warnings",
        "-",
        "the image of a scanned page could not be written",
        format!(
            "warning: {}",
            convert::scan_not_saved_warning(4, "doc_assets/p004-page.png: cannot write the file")
        ),
    ));
    let failures = convert::ImageFailures {
        decode: vec![2],
        write: vec![(3, "<reason>".into()), (4, "<reason>".into())],
        figures: vec![(5, "<reason>".into())],
    };
    for (id, w, when) in [
        (
            "warn-images-undecoded-one",
            convert::ImageFailures {
                decode: vec![2],
                ..Default::default()
            }
            .warnings(),
            "one image could not be decoded",
        ),
        (
            "warn-images-undecoded-many",
            convert::ImageFailures {
                decode: vec![2, 2, 7],
                ..Default::default()
            }
            .warnings(),
            "several images could not be decoded",
        ),
        (
            "warn-images-unwritten",
            vec![failures.warnings()[1].clone()],
            "image files could not be written (assets directory not writable)",
        ),
        (
            "warn-figures-unrendered",
            vec![failures.warnings()[2].clone()],
            "figures could not be rendered to an image",
        ),
        (
            "warn-too-many-images",
            vec![convert::too_many_images_warning()],
            "more images than the cap: the rest are not written",
        ),
    ] {
        v.push(e(
            id,
            "stderr / JSON warnings",
            "-",
            when,
            format!("warning: {}", w[0]),
        ));
    }

    // ---------------------------------------------- notes inside the Markdown
    for (id, note, when) in [
        (
            "note-scanned",
            markdown::PageNote::Scanned,
            "a page without text layer that is a scan; an image link follows when saved",
        ),
        (
            "note-ocr",
            markdown::PageNote::OcrLayer,
            "a scan whose text comes from an OCR layer (the text follows)",
        ),
        (
            "note-no-text-layer",
            markdown::PageNote::NoTextLayer,
            "a page with no text and no scan classification",
        ),
        (
            "note-blank",
            markdown::PageNote::Blank,
            "a page with no text that is not a scan",
        ),
    ] {
        v.push(e(
            id,
            "Markdown comment / JSON page note",
            "-",
            when,
            markdown::page_note(note, 5).trim_end(),
        ));
    }

    // ------------------------------------------------------------ info
    let mut sample = Info {
        file: "doc.pdf".into(),
        pages: 3,
        encrypted: true,
        password_required: true,
        copy_restricted: true,
        outline_entries: 4,
        markdown_tokens: 90_000,
        page_tokens: vec![30_000; 3],
        ..Default::default()
    };
    let text = sample.to_text();
    v.push(e(
        "info-encrypted-line",
        "stdout of `info`",
        "0",
        "the file is encrypted, needs a password and forbids copying",
        text.lines()
            .find(|l| l.starts_with("encrypted:"))
            .unwrap_or_default(),
    ));
    sample.suggestions = info::suggestions(&sample);
    v.push(e(
        "info-next-large",
        "stdout of `info` (`next` in JSON)",
        "0",
        "an outline exists and the Markdown is large: toc, then the first pages",
        sample.suggestions.join("\n"),
    ));
    sample.password_required = false;
    sample.outline_entries = 0;
    sample.markdown_tokens = 2_000;
    sample.suggestions = info::suggestions(&sample);
    v.push(e(
        "info-next-small",
        "stdout of `info` (`next` in JSON)",
        "0",
        "no outline and a small document: convert it whole",
        sample.suggestions.join("\n"),
    ));
    sample.scanned_pages = vec![2, 3];
    sample.ocr_pages = vec![3];
    sample.suggestions = info::suggestions(&sample);
    v.push(e(
        "info-next-scanned",
        "stdout of `info` (`next` in JSON)",
        "0",
        "scanned pages without an OCR layer: run OCR, then convert the new file",
        sample.suggestions.last().cloned().unwrap_or_default(),
    ));

    // ------------------------------------------------------------ MCP
    let here = std::env::current_dir()
        .map(|d| d.display().to_string())
        .unwrap_or_default();
    let manifest = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");
    let dir = env!("CARGO_MANIFEST_DIR");
    for (id, tool, args, when) in [
        ("mcp-no-path", "pdf_info", json!({}), "the call has no path"),
        (
            "mcp-empty-path",
            "pdf_toc",
            json!({ "path": " " }),
            "the path is empty",
        ),
        (
            "mcp-not-found",
            "pdf_info",
            json!({ "path": "no/such/file.pdf" }),
            "the file does not exist",
        ),
        (
            "mcp-directory",
            "pdf_info",
            json!({ "path": format!("{dir}/src") }),
            "the path is a directory",
        ),
        (
            "mcp-password-type",
            "pdf_info",
            json!({ "path": manifest, "password": 5 }),
            "password is not a string",
        ),
        (
            "mcp-pages-type",
            "pdf_to_markdown",
            json!({ "path": manifest, "pages": 5 }),
            "pages is not a string",
        ),
        (
            "mcp-images-type",
            "pdf_to_markdown",
            json!({ "path": manifest, "images": "no" }),
            "images is not a boolean",
        ),
        (
            "mcp-pages-invalid",
            "pdf_to_markdown",
            json!({ "path": manifest, "pages": "3-1" }),
            "pages does not parse",
        ),
    ] {
        let t = tool_text(tool, &args)
            .replace(&here, "<cwd>")
            .replace(dir, "<dir>");
        v.push(e(id, "MCP tool result (isError)", "-", when, t));
    }
    v.push(e(
        "mcp-crash",
        "MCP tool result (isError)",
        "-",
        "a panic while handling a tool call",
        format!("isError: {}", mcp::CRASHED),
    ));
    for (id, err, when) in [
        (
            "mcp-encrypted",
            PdfError::Encrypted {
                path: doc.clone(),
                password_given: false,
            }
            .to_string(),
            "CLI errors are rewritten for tools: flags become argument names",
        ),
        (
            "mcp-wrong-password",
            PdfError::Encrypted {
                path: doc.clone(),
                password_given: true,
            }
            .to_string(),
            "the same, wrong password",
        ),
        (
            "mcp-pages-beyond",
            convert::check_selection(&doc, 3, Some(&p99))
                .expect_err("beyond")
                .to_string(),
            "the same, page out of range",
        ),
    ] {
        v.push(e(
            id,
            "MCP tool result (isError)",
            "-",
            when,
            format!("isError: error: {}", mcp::for_tools(&err)),
        ));
    }
    v.push(e(
        "mcp-warnings",
        "second text block of pdf_to_markdown",
        "-",
        "warnings, or the no-text note, of a conversion (same wording as the CLI)",
        mcp::warnings_block(&[
            mcp::for_tools(&engine::wrong_password_warning(&doc)),
            mcp::for_tools(&convert::no_text_error(&doc, true, false, true).to_string()),
        ]),
    ));
    v.push(e(
        "mcp-next-steps",
        "text of pdf_info",
        "-",
        "info's `next:` command lines, as tool calls",
        mcp::next_steps_for_tools(
            "next: pdfsift toc doc.pdf --password <password>\n\
             next: pdfsift doc.pdf --password <password> --pages 1-4\n\
             next: pdfsift doc.pdf\n",
        )
        .trim_end(),
    ));
    let long = format!(
        "<!-- page: 1 -->\n{}<!-- page: 2 -->\n{}",
        "aaaa\n".repeat(20),
        "bbbb\n".repeat(20)
    );
    let cut = mcp::cap(long.clone(), 130);
    v.push(e(
        "mcp-truncated",
        "end of the pdf_to_markdown text",
        "-",
        "the Markdown exceeds MAX_CHARS; the cut falls inside page 1",
        cut.lines().last().unwrap_or_default(),
    ));
    let cut = mcp::cap("x\n".repeat(100), 40);
    v.push(e(
        "mcp-truncated-no-page",
        "end of the pdf_to_markdown text",
        "-",
        "the same, before any page marker",
        cut.lines().last().unwrap_or_default(),
    ));
    v.push(e(
        "mcp-tty-notice",
        "stderr",
        "-",
        "`pdfsift mcp` started in a terminal",
        mcp::TTY_NOTICE,
    ));
    v.push(e(
        "mcp-stdin-failed",
        "stderr",
        "1",
        "the server cannot read its input",
        format!("error: {}: <os error>", mcp::STDIN_FAILED),
    ));
    for (id, line, when) in [
        ("rpc-parse-error", "{oops", "the line is not JSON"),
        ("rpc-empty-batch", "[]", "an empty batch"),
        ("rpc-not-object", "5", "the message is not an object"),
        (
            "rpc-no-method",
            r#"{"jsonrpc":"2.0","id":1}"#,
            "a request without method",
        ),
        (
            "rpc-bad-id",
            r#"{"jsonrpc":"2.0","id":[],"method":"ping"}"#,
            "id is not a string or number",
        ),
        (
            "rpc-bad-version",
            r#"{"jsonrpc":"1.0","id":1,"method":"ping"}"#,
            "jsonrpc is not 2.0",
        ),
        (
            "rpc-unknown-method",
            r#"{"jsonrpc":"2.0","id":1,"method":"resources/list"}"#,
            "a method the server does not implement",
        ),
        (
            "rpc-unknown-tool",
            r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"pdf_x"}}"#,
            "tools/call names an unknown tool",
        ),
        (
            "rpc-no-tool-name",
            r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{}}"#,
            "tools/call without a name",
        ),
    ] {
        v.push(e(
            id,
            "MCP JSON-RPC error (code message)",
            "-",
            when,
            rpc_error(line),
        ));
    }
    v
}

/// The whole catalogue as text.
fn render() -> String {
    let mut out = String::from(
        "# pdfsift message catalogue (src/catalogue.rs). Every user-facing message with where\n\
         # it is emitted, its exit code and when it fires. Regenerate after an intended change:\n\
         # PDFSIFT_UPDATE_SNAPSHOTS=1 cargo test --bin pdfsift catalogue\n",
    );
    for en in entries() {
        let _ = write!(
            out,
            "\n## {}\nwhere: {}\nexit: {}\nwhen: {}\n---\n{}\n",
            en.id, en.channel, en.exit, en.when, en.text
        );
    }
    out
}

#[test]
fn message_catalogue_matches_the_snapshot() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/messages/catalogue.txt");
    // The files are compared with LF endings whatever the checkout did to them.
    let new = render().replace("\r\n", "\n");
    let bless =
        std::env::var_os("PDFSIFT_UPDATE_SNAPSHOTS").is_some_and(|v| v != "0" && !v.is_empty());
    if bless {
        std::fs::create_dir_all(path.parent().expect("parent")).expect("create tests/messages");
        std::fs::write(&path, new).expect("write the catalogue");
        return;
    }
    let old = std::fs::read_to_string(&path)
        .unwrap_or_default()
        .replace("\r\n", "\n");
    if old != new {
        let (a, b): (Vec<_>, Vec<_>) = (old.lines().collect(), new.lines().collect());
        let first = (0..a.len().max(b.len()))
            .find(|&i| a.get(i) != b.get(i))
            .unwrap_or(0);
        panic!(
            "the message catalogue changed (first difference at line {}):\n  snapshot: {:?}\n  now:      {:?}\n\
             If intended: PDFSIFT_UPDATE_SNAPSHOTS=1 cargo test --bin pdfsift catalogue, then review \
             `git diff tests/messages`.",
            first + 1,
            a.get(first),
            b.get(first)
        );
    }
}

//! `pdfsift --help` is the main documentation for an agent (docs/adocao.md, docs/uso.md
//! "--help pensado para LLMs"): it must fit at a glance, start with examples, explain the
//! output comments and list every exit code. Help needs no PDFium.

use std::process::Command;

fn help(args: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_pdfsift"))
        .args(args)
        .output()
        .expect("failed to run pdfsift");
    assert_eq!(out.status.code(), Some(0), "{args:?}");
    String::from_utf8(out.stdout).expect("UTF-8 help")
}

#[test]
fn long_help_is_short_and_complete() {
    let text = help(&["--help"]);
    assert_eq!(text, help(&["-h"]), "-h and --help differ");
    let lines = text.lines().count();
    assert!(lines <= 60, "--help has {lines} lines:\n{text}");

    // Examples come right after the one-line summary, in workflow order.
    let order = [
        "Examples:",
        "pdfsift info doc.pdf",
        "pdfsift toc doc.pdf",
        "pdfsift find doc.pdf",
        "pdfsift doc.pdf --pages 4-7",
        "pdfsift doc.pdf -o doc.md",
        "pdfsift doc.pdf --json",
        "pdfsift mcp",
        "Usage: pdfsift ",
    ];
    let mut from = 0;
    for needle in order {
        let at = text[from..]
            .find(needle)
            .unwrap_or_else(|| panic!("{needle:?} missing or out of order:\n{text}"));
        from += at + needle.len();
    }
    assert!(text.lines().nth(2) == Some("Examples:"), "{text}");

    for needle in [
        "<!-- page: 4 -->",
        "<!-- pdfsift: source=",
        "doc_assets/p004-01.png",
        "(scanned)",
        "--password",
    ] {
        assert!(text.contains(needle), "{needle:?} missing:\n{text}");
    }
    for code in 0..=4 {
        assert!(
            text.contains(&format!("\n  {code}  ")),
            "exit code {code} missing:\n{text}"
        );
    }
    // Debug commands stay visible but marked.
    assert!(text.contains("dump    Debug:") && text.contains("blocks  Debug:"));
}

#[test]
fn subcommand_help_is_compact() {
    for cmd in ["info", "toc", "find", "mcp", "dump", "blocks"] {
        let text = help(&[cmd, "--help"]);
        assert_eq!(text, help(&[cmd, "-h"]), "{cmd}: -h and --help differ");
        assert!(text.contains(&format!("Usage: pdfsift {cmd}")), "{text}");
        assert!(text.lines().count() <= 20, "{cmd} --help too long:\n{text}");
    }
}

/// Every `--help` text, pinned in `tests/messages/help.txt` so that a change to the help
/// shows up in review (0.7.0-c, finding 042). After an intended change:
/// `PDFSIFT_UPDATE_SNAPSHOTS=1 cargo test --test help`, then `git diff tests/messages`.
#[test]
fn help_texts_match_the_snapshot() {
    let mut all = String::new();
    for cmd in [
        &[][..],
        &["info"],
        &["toc"],
        &["find"],
        &["mcp"],
        &["dump"],
        &["blocks"],
    ] {
        let mut args = cmd.to_vec();
        args.push("--help");
        all.push_str(&format!("$ pdfsift {}\n", args.join(" ")));
        all.push_str(&help(&args).replace("\r\n", "\n"));
        all.push('\n');
    }
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/messages/help.txt");
    let bless =
        std::env::var_os("PDFSIFT_UPDATE_SNAPSHOTS").is_some_and(|v| v != "0" && !v.is_empty());
    if bless {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, all).unwrap();
        return;
    }
    let old = std::fs::read_to_string(&path)
        .unwrap_or_default()
        .replace("\r\n", "\n");
    assert!(
        old == all,
        "--help changed; if intended run PDFSIFT_UPDATE_SNAPSHOTS=1 cargo test --test help and \
         review `git diff tests/messages`.\nNow:\n{all}"
    );
}

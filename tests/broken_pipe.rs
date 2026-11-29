//! A reader that stops early (`pdfsift dump x.pdf | head`) closes the pipe while pdfsift
//! is still writing. That must end the process quietly (exit 0), never with a panic.
//!
//! Needs PDFium (see `PDFSIFT_PDFIUM`); skipped with a message when it is not found.

use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};

/// Runs pdfsift, reads a little of its stdout, closes the pipe and returns
/// (exit success, stderr). `None` when PDFium is not available.
fn read_then_close(args: &[&str]) -> Option<(bool, String)> {
    let pdf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/corpus/third-party/arxiv/2502.12447v3.pdf");
    let mut child = Command::new(env!("CARGO_BIN_EXE_pdfsift"))
        .args(args)
        .arg(&pdf)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to run pdfsift");
    let mut stdout = child.stdout.take().expect("piped stdout");
    let mut buf = [0u8; 4096];
    // Wait for the first output (or EOF on early failure), then hang up.
    let _ = stdout.read(&mut buf);
    drop(stdout);
    let mut stderr = String::new();
    child
        .stderr
        .take()
        .expect("piped stderr")
        .read_to_string(&mut stderr)
        .expect("stderr");
    let status = child.wait().expect("wait");
    if stderr.contains("PDFium library not found") {
        eprintln!("skipping: PDFium not found (set PDFSIFT_PDFIUM)");
        return None;
    }
    Some((status.success(), stderr))
}

fn assert_quiet_exit(args: &[&str]) {
    let Some((ok, stderr)) = read_then_close(args) else {
        return;
    };
    assert!(!stderr.contains("panicked"), "{args:?} panicked: {stderr}");
    assert!(ok, "{args:?} failed after the pipe closed: {stderr}");
}

// `--chars` output is megabytes, far beyond any pipe buffer, so the writes after the
// hang-up are guaranteed to hit the closed pipe.
#[test]
fn dump_survives_closed_pipe() {
    assert_quiet_exit(&["dump", "--chars"]);
}

#[test]
fn blocks_survives_closed_pipe() {
    assert_quiet_exit(&["blocks", "--chars"]);
}

#[test]
fn convert_survives_closed_pipe() {
    assert_quiet_exit(&[]);
}

//! Snapshot tests of the output (finding 034): every PDF of the corpus is converted to
//! Markdown and to `--json`, and the result must match the versioned files under
//! `tests/snapshots/`. Any change in the output shows up in `git diff` and has to be
//! approved by regravating the snapshots:
//!
//! ```sh
//! PDFSIFT_UPDATE_SNAPSHOTS=1 cargo test --test snapshots   # rewrites tests/snapshots/
//! git diff --stat tests/snapshots                # then review every changed file
//! ```
//!
//! Layout: `tests/corpus/generated/<doc>/out/<producer>.pdf` →
//! `tests/snapshots/<doc>/<producer>.{md,json}`; `tests/corpus/third-party/<source>/<file>.pdf`
//! → `tests/snapshots/third-party/<source>/<file>.{md,json}`.
//!
//! Images are written (not `--no-images`), so image placement, names and alt text are
//! covered: the output goes to a temporary directory with `-o <producer>.md`, which makes
//! every image link relative (`<producer>_assets/p001-01.png`, ADR 0004) and independent of
//! the machine. The image bytes themselves are not compared.
//!
//! The corpus is converted in parallel (one pdfsift process per job, as many threads as
//! cores). Skipped with a message when PDFium is missing.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Lines shown per differing file: enough to see what changed, short enough to read when
/// a whole stage changes and every snapshot differs.
const DIFF_LINES: usize = 6;

struct Job {
    pdf: PathBuf,
    /// Snapshot path without extension, relative to `tests/snapshots/`, with `/`.
    key: String,
}

enum Outcome {
    Done { md: String, json: String },
    NoPdfium,
}

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn snapshots_dir() -> PathBuf {
    root().join("tests/snapshots")
}

fn sorted_entries(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|r| r.filter_map(|e| e.ok().map(|e| e.path())).collect())
        .unwrap_or_default();
    v.sort();
    v
}

fn is_pdf(p: &Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
}

fn stem(p: &Path) -> String {
    p.file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn name(p: &Path) -> String {
    p.file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Every corpus PDF with its snapshot key, sorted.
fn jobs() -> Vec<Job> {
    let corpus = root().join("tests/corpus");
    let mut jobs = Vec::new();
    for doc in sorted_entries(&corpus.join("generated")) {
        for pdf in sorted_entries(&doc.join("out")) {
            if is_pdf(&pdf) {
                let key = format!("{}/{}", name(&doc), stem(&pdf));
                jobs.push(Job { pdf, key });
            }
        }
    }
    for source in sorted_entries(&corpus.join("third-party")) {
        for pdf in sorted_entries(&source) {
            if is_pdf(&pdf) {
                let key = format!("third-party/{}/{}", name(&source), stem(&pdf));
                jobs.push(Job { pdf, key });
            }
        }
    }
    jobs
}

/// Runs pdfsift writing to `out` (inside `dir`) and returns the written file, normalized.
fn convert(pdf: &Path, dir: &Path, out: &Path, extra: &[&str]) -> Option<String> {
    let res = Command::new(env!("CARGO_BIN_EXE_pdfsift"))
        .arg(pdf)
        .arg("-o")
        .arg(out)
        .args(extra)
        .output()
        .expect("failed to run pdfsift");
    let stderr = String::from_utf8_lossy(&res.stderr);
    // Exit 4: no text in the whole selection (decision 0007); the output is still written.
    if !res.status.success() && res.status.code() != Some(4) {
        if stderr.contains("PDFium library not found") {
            return None;
        }
        panic!(
            "pdfsift failed on {} ({}): {stderr}",
            pdf.display(),
            res.status
        );
    }
    let text = std::fs::read_to_string(out)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", out.display()));
    Some(normalize(&text, dir))
}

/// Removes what may vary between machines: CRLF, and the temporary directory if it ever
/// leaks into the output (absolute or with Windows separators).
fn normalize(text: &str, dir: &Path) -> String {
    let mut s = text.replace("\r\n", "\n");
    let abs = std::path::absolute(dir).unwrap_or_else(|_| dir.to_path_buf());
    let forms = [
        abs.to_string_lossy().replace('\\', "/"),
        abs.to_string_lossy().into_owned(),
        dir.to_string_lossy().replace('\\', "/"),
        dir.to_string_lossy().into_owned(),
    ];
    for f in forms {
        if !f.is_empty() {
            s = s.replace(&f, "<tmp>");
        }
    }
    s
}

fn run(job: &Job) -> Outcome {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("snapshots")
        .join(&job.key);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create test dir");
    let file = stem(&job.pdf);
    let Some(md) = convert(&job.pdf, &dir, &dir.join(format!("{file}.md")), &[]) else {
        return Outcome::NoPdfium;
    };
    let Some(json) = convert(
        &job.pdf,
        &dir,
        &dir.join(format!("{file}.json")),
        &["--json"],
    ) else {
        return Outcome::NoPdfium;
    };
    Outcome::Done { md, json }
}

/// Runs every job on a pool of threads; results come back in job order.
fn run_all(jobs: &[Job]) -> Vec<Outcome> {
    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .min(jobs.len().max(1));
    let next = AtomicUsize::new(0);
    let results: Mutex<Vec<Option<Outcome>>> = Mutex::new((0..jobs.len()).map(|_| None).collect());
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(job) = jobs.get(i) else { break };
                    let out = run(job);
                    // A poisoned lock means another worker panicked; the scope re-raises it.
                    if let Ok(mut r) = results.lock() {
                        r[i] = Some(out);
                    }
                }
            });
        }
    });
    results
        .into_inner()
        .expect("worker panicked")
        .into_iter()
        .map(|o| o.expect("every job ran"))
        .collect()
}

/// A short, readable diff: the first differing line and the next few lines on each side.
fn short_diff(path: &str, expected: &str, actual: &str) -> String {
    let e: Vec<&str> = expected.lines().collect();
    let a: Vec<&str> = actual.lines().collect();
    let first = e
        .iter()
        .zip(&a)
        .position(|(x, y)| x != y)
        .unwrap_or(e.len().min(a.len()));
    // Count the differing lines after aligning the common suffix too, so an inserted line
    // reads as one change rather than "everything below differs".
    let suffix = e[first..]
        .iter()
        .rev()
        .zip(a[first..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let e_end = e.len() - suffix;
    let a_end = a.len() - suffix;
    let mut out = format!(
        "--- {path}: first difference at line {} ({} expected vs {} actual lines in the changed range)\n",
        first + 1,
        e_end - first,
        a_end - first,
    );
    for l in e[first..e_end].iter().take(DIFF_LINES) {
        out.push_str(&format!("  - {l}\n"));
    }
    if e_end - first > DIFF_LINES {
        out.push_str("  - …\n");
    }
    for l in a[first..a_end].iter().take(DIFF_LINES) {
        out.push_str(&format!("  + {l}\n"));
    }
    if a_end - first > DIFF_LINES {
        out.push_str("  + …\n");
    }
    if e.len() == a.len() && e_end == first {
        out.push_str("  (only line endings or the final newline differ)\n");
    }
    out
}

/// Snapshot files on disk, as keys relative to `tests/snapshots/` with extension.
fn existing_snapshots(dir: &Path, prefix: &str, out: &mut Vec<String>) {
    for p in sorted_entries(dir) {
        let n = name(&p);
        let rel = if prefix.is_empty() {
            n.clone()
        } else {
            format!("{prefix}/{n}")
        };
        if p.is_dir() {
            existing_snapshots(&p, &rel, out);
        } else if n.ends_with(".md") || n.ends_with(".json") {
            out.push(rel);
        }
    }
}

/// PDFs whose fonts are not embedded (Arial, Times, Helvetica, Courier by name only):
/// PDFium draws them with a system font, whose glyph metrics differ between Windows
/// and Linux, so the layout differs slightly (a reference split in two on NASA TN
/// D-4349 p. 27, KLM status-bit rows in another order). Snapshots are made on Windows;
/// elsewhere these are only converted, not compared (CI of 1.1.0, Ubuntu 22.04).
const SYSTEM_FONTS: &[&str] = &[
    "third-party/nasa/tn-d-4349",
    "third-party/noaa/klm-users-guide-sec3",
    "third-party/noaa/noaa-n-booklet",
];

#[test]
fn corpus_output_matches_snapshots() {
    let bless =
        std::env::var_os("PDFSIFT_UPDATE_SNAPSHOTS").is_some_and(|v| v != "0" && !v.is_empty());
    let jobs = jobs();
    assert!(!jobs.is_empty(), "no PDFs in tests/corpus");
    let start = std::time::Instant::now();
    let outcomes = run_all(&jobs);
    if outcomes.iter().any(|o| matches!(o, Outcome::NoPdfium)) {
        eprintln!("SKIPPED: PDFium not found (set PDFSIFT_PDFIUM to run this test)");
        return;
    }
    eprintln!(
        "converted {} PDFs (Markdown + JSON) in {:.1}s",
        jobs.len(),
        start.elapsed().as_secs_f64()
    );

    let base = snapshots_dir();
    let mut expected_keys = Vec::new();
    let mut diffs = Vec::new();
    let mut written = 0;
    for (job, outcome) in jobs.iter().zip(outcomes) {
        let Outcome::Done { md, json } = outcome else {
            unreachable!("NoPdfium handled above")
        };
        for (ext, actual) in [("md", md), ("json", json)] {
            let rel = format!("{}.{ext}", job.key);
            let path = base.join(&rel);
            expected_keys.push(rel.clone());
            if !cfg!(windows) && SYSTEM_FONTS.contains(&job.key.as_str()) {
                assert!(!actual.trim().is_empty(), "{rel}: empty output");
                continue;
            }
            let expected = std::fs::read_to_string(&path)
                .ok()
                .map(|s| s.replace("\r\n", "\n"));
            if expected.as_deref() == Some(actual.as_str()) {
                continue;
            }
            if bless {
                if let Some(parent) = path.parent() {
                    std::fs::create_dir_all(parent).expect("create snapshot dir");
                }
                std::fs::write(&path, &actual).expect("write snapshot");
                written += 1;
            } else {
                match expected {
                    Some(e) => diffs.push(short_diff(&rel, &e, &actual)),
                    None => diffs.push(format!("--- {rel}: snapshot missing\n")),
                }
                // The full new output, for `git diff --no-index` against the snapshot.
                let new = Path::new(env!("CARGO_TARGET_TMPDIR"))
                    .join("snapshots-new")
                    .join(&rel);
                if let Some(parent) = new.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let _ = std::fs::write(&new, &actual);
            }
        }
    }

    // Snapshots of PDFs that no longer exist.
    let mut on_disk = Vec::new();
    existing_snapshots(&base, "", &mut on_disk);
    let orphans: Vec<String> = on_disk
        .into_iter()
        .filter(|k| !expected_keys.contains(k))
        .collect();
    for o in &orphans {
        if bless {
            std::fs::remove_file(base.join(o)).expect("remove orphan snapshot");
            written += 1;
        } else {
            diffs.push(format!("--- {o}: snapshot without a corpus PDF\n"));
        }
    }

    if bless {
        eprintln!(
            "PDFSIFT_UPDATE_SNAPSHOTS: {written} snapshot file(s) written or removed; review with `git diff tests/snapshots`"
        );
        return;
    }
    assert!(
        diffs.is_empty(),
        "{} snapshot file(s) differ from the output:\n\n{}\n\
         If the change is intended: PDFSIFT_UPDATE_SNAPSHOTS=1 cargo test --test snapshots, then review \
         `git diff tests/snapshots` and commit the snapshots with the change.\n\
         Full new outputs: {}",
        diffs.len(),
        diffs.join("\n"),
        Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join("snapshots-new")
            .display(),
    );
}

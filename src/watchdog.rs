//! Stall watchdog (achado 035). A PDF can stall PDFium itself: a form XObject that draws
//! itself twice is expanded until PDFium's nesting limit, 2^depth times, inside
//! `FPDF_LoadPage`, and a 1 KB file then never finishes loading its page. No Rust code
//! can interrupt a call into PDFium (and its global lock blocks every other call), so the
//! only way out is to end the process with an actionable error.
//!
//! The limit is on *progress*, not on the total time, so a long document is never cut:
//! the per-page loops call [`tick`], and the process exits when no tick arrives for
//! [`STALL`] (`PDFSIFT_STALL_SECS` overrides it; 0 disables the watchdog).

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// No progress for this long ends the process. The slowest page of the corpus takes well
/// under a second in a debug build; a scanned page rendered for the output a few seconds.
const STALL: Duration = Duration::from_secs(60);

/// Milliseconds since `START` of the last tick; `IDLE` while nothing runs (the MCP
/// server waiting for a request).
static LAST: AtomicU64 = AtomicU64::new(IDLE);
/// 1-based page being worked on when it is known, 0 otherwise.
static PAGE: AtomicUsize = AtomicUsize::new(0);
static START: OnceLock<Instant> = OnceLock::new();
const IDLE: u64 = u64::MAX;

fn now_ms() -> u64 {
    let start = START.get_or_init(Instant::now);
    u64::try_from(start.elapsed().as_millis()).unwrap_or(IDLE - 1)
}

fn limit() -> Option<Duration> {
    match std::env::var("PDFSIFT_STALL_SECS")
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
    {
        Some(0) => None,
        Some(s) => Some(Duration::from_secs(s)),
        None => Some(STALL),
    }
}

/// The error printed when the work stalls (exit 1). `file` is the input as given on the
/// command line, like every other message names it; `None` is the MCP server, which ends
/// with the stalled request, so its message tells the client to restart it. Both say
/// what to do next; the stall is not the caller's mistake, so no flag is blamed.
pub fn stall_message(file: Option<&str>, secs: u64, page: usize) -> String {
    let on_page = if page == 0 {
        String::new()
    } else {
        format!(" on page {page}")
    };
    let at_page = if page == 0 {
        String::new()
    } else {
        format!(" (page {page})")
    };
    match file {
        Some(f) => format!(
            "{f}: no progress for {secs} s{on_page}; the PDF is damaged or built to hang \
             readers (e.g. a form that draws itself repeatedly). Print it to a new PDF from \
             a viewer and convert that, or convert the other pages with --pages"
        ),
        None => format!(
            "no progress for {secs} s on an MCP request{at_page}; the PDF is damaged or built \
             to hang readers, and the pdfsift server has stopped. Restart it, then ask for \
             other pages of that PDF with \"pages\", or use another copy of the PDF"
        ),
    }
}

/// Starts the watchdog thread (once per process; later calls do nothing). `file` is the
/// input path as given (`None`: the MCP server, which has no single file).
pub fn arm(file: Option<&str>) {
    static ARMED: OnceLock<()> = OnceLock::new();
    let Some(limit) = limit() else { return };
    if ARMED.set(()).is_err() {
        return;
    }
    tick(None);
    let file = file.map(str::to_string);
    let limit_ms = u64::try_from(limit.as_millis()).unwrap_or(u64::MAX);
    let check = (limit / 10).clamp(Duration::from_millis(50), Duration::from_secs(1));
    // If the thread cannot be spawned, the work just runs without a watchdog.
    let _ = std::thread::Builder::new()
        .name("pdfsift-watchdog".into())
        .spawn(move || {
            loop {
                std::thread::sleep(check);
                let last = LAST.load(Ordering::SeqCst);
                if last == IDLE || now_ms().saturating_sub(last) < limit_ms {
                    continue;
                }
                let page = PAGE.load(Ordering::SeqCst);
                eprintln!(
                    "error: {}",
                    stall_message(file.as_deref(), limit.as_secs(), page)
                );
                // Exit code 1: a damaged PDF (decision 0007).
                std::process::exit(1);
            }
        });
}

/// Records progress; `page` is the 1-based page about to be processed, when known.
pub fn tick(page: Option<usize>) {
    PAGE.store(page.unwrap_or(0), Ordering::SeqCst);
    LAST.store(now_ms(), Ordering::SeqCst);
}

/// Nothing is running: the watchdog waits without a limit until the next [`tick`].
pub fn idle() {
    PAGE.store(0, Ordering::SeqCst);
    LAST.store(IDLE, Ordering::SeqCst);
}

//! Locates and binds the PDFium library.
//!
//! For now PDFium is loaded dynamically (no static builds exist, see decision 0002).
//! Search order:
//! 1. `PDFSIFT_PDFIUM` (path to the library file or to its directory)
//! 2. next to the executable or in `pdfium/` beside it (the release archive layout),
//!    both as invoked and with symlinks resolved (Homebrew and the install scripts put
//!    a symlink on the PATH); then `../lib` and `../share/pdfsift[/pdfium]` relative to
//!    it (Homebrew installs the extra archive files into `share/<name>`)
//! 3. debug builds only: `.pdfium/<platform>/{bin,lib}` in the current directory (dev
//!    setup, `scripts/fetch-pdfium.sh`)
//! 4. the system library search path, except on Windows
//!
//! Loading a library is running its code, so no lookup depends on the current
//! directory in release builds: running pdfsift inside a directory holding an
//! untrusted `pdfium.dll` must not execute it. Windows' `LoadLibrary` search includes
//! the current directory, hence no system fallback there.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use anyhow::{Context, Result, anyhow};
use pdfium_render::prelude::*;

/// The PDFium build the releases ship and the code is tested against.
pub const PDFIUM_BUILD: &str = "chromium/8179";

fn platform_dir() -> &'static str {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86_64") => "win-x64",
        ("windows", "aarch64") => "win-arm64",
        ("macos", "aarch64") => "mac-arm64",
        ("macos", "x86_64") => "mac-x64",
        ("linux", "aarch64") => "linux-arm64",
        _ => "linux-x64",
    }
}

fn candidates() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(p) = std::env::var_os("PDFSIFT_PDFIUM") {
        let p = PathBuf::from(p);
        if p.is_file() {
            return vec![p];
        }
        dirs.push(p);
    }
    if let Ok(exe) = std::env::current_exe() {
        // Only resolve real symlinks: on Windows canonicalize() also rewrites the path
        // into its verbatim (`\\?\`) form, which would just repeat every candidate.
        let resolved = std::fs::symlink_metadata(&exe)
            .is_ok_and(|m| m.file_type().is_symlink())
            .then(|| std::fs::canonicalize(&exe).ok())
            .flatten();
        for exe in std::iter::once(exe).chain(resolved) {
            if let Some(dir) = exe.parent() {
                dirs.push(dir.to_path_buf());
                dirs.push(dir.join("pdfium"));
                if let Some(prefix) = dir.parent() {
                    let share = prefix.join("share").join("pdfsift");
                    dirs.push(prefix.join("lib"));
                    dirs.push(share.join("pdfium"));
                    dirs.push(share);
                }
            }
        }
    }
    if cfg!(debug_assertions) {
        let dev = Path::new(".pdfium").join(platform_dir());
        dirs.push(dev.join("bin"));
        dirs.push(dev.join("lib"));
    }
    let mut libs: Vec<PathBuf> = dirs
        .into_iter()
        .map(|d| Pdfium::pdfium_platform_library_name_at_path(&d))
        .collect();
    libs.dedup();
    libs
}

/// PDFium binds once per process (pdfium-render keeps the bindings in a global and
/// refuses a second `bind_to_library`), so the instance is kept for the next caller:
/// the MCP server converts many files in one process.
static PDFIUM: OnceLock<Pdfium> = OnceLock::new();

pub fn load() -> Result<&'static Pdfium> {
    if let Some(p) = PDFIUM.get() {
        return Ok(p);
    }
    let pdfium = bind()?;
    Ok(PDFIUM.get_or_init(|| pdfium))
}

fn bind() -> Result<Pdfium> {
    let libs = candidates();
    for lib in &libs {
        if lib.is_file() {
            let bindings = Pdfium::bind_to_library(lib).with_context(|| {
                format!(
                    "failed to load PDFium from {} (pdfsift needs the PDFium {PDFIUM_BUILD} \
                     build for this platform from github.com/bblanchon/pdfium-binaries)",
                    lib.display()
                )
            })?;
            return Ok(Pdfium::new(bindings));
        }
    }
    let system = if cfg!(windows) {
        Err("not searched on Windows".to_string())
    } else {
        Pdfium::bind_to_system_library().map_err(|e| format!("{e:?}"))
    };
    let bindings = system.map_err(|e| not_found(&libs, &e))?;
    Ok(Pdfium::new(bindings))
}

fn not_found(searched: &[PathBuf], system: &str) -> anyhow::Error {
    let mut msg = format!(
        "PDFium library not found. pdfsift loads {name} at runtime; the release archives \
         and the npm/PyPI packages ship it next to the executable, but `cargo install` \
         does not.\n\
         To fix it, download pdfium-{platform}.tgz from \
         https://github.com/bblanchon/pdfium-binaries/releases/tag/{tag} \
         and either copy {name} (in its bin/ or lib/ folder) next to the pdfsift \
         executable, or set PDFSIFT_PDFIUM to its path.\n\
         Searched:",
        name = Pdfium::pdfium_platform_library_name().to_string_lossy(),
        platform = platform_dir(),
        tag = PDFIUM_BUILD.replace('/', "%2F"),
    );
    for p in searched {
        msg.push_str(&format!("\n  {}", p.display()));
    }
    msg.push_str(&format!("\n  system library path: {system}"));
    anyhow!(msg)
}

/// A failure the caller can act on, with its exit code (decision 0007). The message says
/// what happened and what to do; `main` prints it as `error: <message>`. Shared by every
/// command that opens a PDF (convert, info, toc, mcp).
#[derive(Debug)]
pub enum PdfError {
    /// Invalid arguments (exit 2), e.g. `--pages` beyond the last page.
    Usage(String),
    /// The file does not exist (exit 1).
    NotFound(PathBuf),
    /// The file exists but cannot be read: a directory, no permission (exit 1).
    Unreadable(PathBuf, String),
    /// Not a PDF at all; `start` shows its first bytes (exit 1).
    NotPdf { path: PathBuf, start: String },
    /// A PDF that PDFium cannot open even after its repair pass (exit 1).
    Damaged(PathBuf, String),
    /// Needs a password, or the one given is wrong (exit 3).
    Encrypted { path: PathBuf, password_given: bool },
    /// Encrypted with a security handler PDFium does not implement (exit 3).
    UnsupportedSecurity(PathBuf),
    /// No extractable text in the whole selection (exit 4); the output was still written.
    NoText(String),
}

impl PdfError {
    pub fn exit_code(&self) -> u8 {
        match self {
            PdfError::Usage(_) => 2,
            PdfError::Encrypted { .. } | PdfError::UnsupportedSecurity(_) => 3,
            PdfError::NoText(_) => 4,
            PdfError::NotFound(_)
            | PdfError::Unreadable(..)
            | PdfError::NotPdf { .. }
            | PdfError::Damaged(..) => 1,
        }
    }
}

impl std::fmt::Display for PdfError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PdfError::Usage(m) | PdfError::NoText(m) => f.write_str(m),
            PdfError::NotFound(p) => write!(f, "{}: no such file; check the path", p.display()),
            PdfError::Unreadable(p, why) => write!(f, "cannot read {}: {why}", p.display()),
            PdfError::NotPdf { path, start } if start.is_empty() => {
                write!(f, "{} is empty, not a PDF; pass a PDF file", path.display())
            }
            PdfError::NotPdf { path, start } => write!(
                f,
                "{} is not a PDF (it starts with {start:?}); pass a PDF file",
                path.display()
            ),
            PdfError::Damaged(p, why) => write!(
                f,
                "{} is a damaged PDF that cannot be repaired ({why}); try another copy, or \
                 rewrite it with `qpdf in.pdf out.pdf` and convert the result",
                p.display()
            ),
            PdfError::Encrypted {
                path,
                password_given: false,
            } => write!(
                f,
                "{} is encrypted; rerun with --password <password>",
                path.display()
            ),
            PdfError::Encrypted { path, .. } => write!(
                f,
                "wrong password for {}; rerun with the right --password",
                path.display()
            ),
            PdfError::UnsupportedSecurity(p) => write!(
                f,
                "{} uses an unsupported encryption (security handler); decrypt it first, \
                 e.g. `qpdf --decrypt in.pdf out.pdf`, and convert the result",
                p.display()
            ),
        }
    }
}

impl std::error::Error for PdfError {}

/// How many bytes are searched for the `%PDF-` header: readers accept junk before it
/// (Acrobat looks within the first 1024 bytes), so no header there means the file is
/// something else (an HTML error page saved as `.pdf`, a ZIP, a text file).
const HEADER_WINDOW: u64 = 1024;

/// Opens `path` and turns PDFium's load failures into [`PdfError`]s.
pub fn open<'a>(
    pdfium: &'a Pdfium,
    path: &Path,
    password: Option<&str>,
) -> Result<PdfDocument<'a>, PdfError> {
    match std::fs::metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(PdfError::NotFound(path.to_path_buf()));
        }
        Err(e) => return Err(PdfError::Unreadable(path.to_path_buf(), e.to_string())),
        Ok(m) if m.is_dir() => {
            return Err(PdfError::Unreadable(
                path.to_path_buf(),
                "it is a directory; pass a PDF file".into(),
            ));
        }
        Ok(_) => {}
    }
    let err = match pdfium.load_pdf_from_file(path, password) {
        Ok(doc) => return Ok(doc),
        Err(e) => e,
    };
    let path = path.to_path_buf();
    Err(match err {
        PdfiumError::PdfiumLibraryInternalError(PdfiumInternalError::PasswordError) => {
            PdfError::Encrypted {
                path,
                password_given: password.is_some(),
            }
        }
        PdfiumError::PdfiumLibraryInternalError(PdfiumInternalError::SecurityError) => {
            PdfError::UnsupportedSecurity(path)
        }
        PdfiumError::IoError(e) => PdfError::Unreadable(path, e.to_string()),
        PdfiumError::PdfiumLibraryInternalError(PdfiumInternalError::FileError) => {
            let why = std::fs::File::open(&path)
                .err()
                .map_or_else(|| "read error".to_string(), |e| e.to_string());
            PdfError::Unreadable(path, why)
        }
        other => {
            let head = read_head(&path);
            if !head.windows(5).any(|w| w == b"%PDF-") {
                PdfError::NotPdf {
                    start: preview(&head),
                    path,
                }
            } else {
                let why = match other {
                    PdfiumError::PdfiumLibraryInternalError(PdfiumInternalError::FormatError) => {
                        "format error".to_string()
                    }
                    PdfiumError::PdfiumLibraryInternalError(PdfiumInternalError::PageError) => {
                        "page error".to_string()
                    }
                    e => format!("{e:?}"),
                };
                PdfError::Damaged(path, why)
            }
        }
    })
}

fn read_head(path: &Path) -> Vec<u8> {
    use std::io::Read;
    let mut buf = Vec::new();
    if let Ok(f) = std::fs::File::open(path) {
        let _ = f.take(HEADER_WINDOW).read_to_end(&mut buf);
    }
    buf
}

/// The first bytes of a non-PDF, readable on one line: up to 16 characters of its first
/// line, other bytes shown as `.`.
fn preview(head: &[u8]) -> String {
    head.iter()
        .take(16)
        .take_while(|&&b| b != b'\n' && b != b'\r')
        .map(|&b| {
            if b.is_ascii_graphic() || b == b' ' {
                b as char
            } else {
                '.'
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_is_one_printable_line() {
        assert_eq!(preview(b"<html>\n<body>"), "<html>");
        assert_eq!(preview(b"PK\x03\x04\x14\x00"), "PK....");
        assert_eq!(preview(b"0123456789abcdefghij"), "0123456789abcdef");
        assert_eq!(preview(b""), "");
    }

    #[test]
    fn exit_codes() {
        let p = PathBuf::from("x.pdf");
        assert_eq!(PdfError::Usage(String::new()).exit_code(), 2);
        assert_eq!(PdfError::NotFound(p.clone()).exit_code(), 1);
        let enc = PdfError::Encrypted {
            path: p.clone(),
            password_given: false,
        };
        assert_eq!(enc.exit_code(), 3);
        assert_eq!(PdfError::UnsupportedSecurity(p).exit_code(), 3);
        assert_eq!(PdfError::NoText(String::new()).exit_code(), 4);
    }
}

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

pub(crate) fn platform_dir() -> &'static str {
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
    crate::tags::use_builtin_fonts(pdfium.bindings());
    Ok(PDFIUM.get_or_init(|| pdfium))
}

fn bind() -> Result<Pdfium> {
    let libs = candidates();
    for lib in &libs {
        if lib.is_file() {
            let bindings = Pdfium::bind_to_library(lib).with_context(|| load_failed(lib))?;
            return Ok(Pdfium::new(bindings));
        }
    }
    let system = if cfg!(windows) {
        Err("not searched on Windows".to_string())
    } else {
        Pdfium::bind_to_system_library().map_err(|_| "not found".to_string())
    };
    let bindings = system.map_err(|e| not_found(&libs, &e))?;
    Ok(Pdfium::new(bindings))
}

/// The error when a PDFium library file exists but does not load (wrong build or platform).
pub(crate) fn load_failed(lib: &Path) -> String {
    format!(
        "{}: cannot load this PDFium library; pdfsift needs the PDFium {PDFIUM_BUILD} build \
         for this platform from github.com/bblanchon/pdfium-binaries",
        lib.display()
    )
}

pub(crate) fn not_found(searched: &[PathBuf], system: &str) -> anyhow::Error {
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
    /// The path is a directory (exit 1).
    Directory(PathBuf),
    /// The file exists but cannot be read: no permission, I/O error (exit 1).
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
            | PdfError::Directory(_)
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
            PdfError::Directory(p) => {
                write!(f, "{}: is a directory; pass a PDF file", p.display())
            }
            PdfError::Unreadable(p, why) => write!(
                f,
                "{}: cannot read it ({why}); check that you may read the file",
                p.display()
            ),
            PdfError::NotPdf { path, start } if start.is_empty() => {
                write!(
                    f,
                    "{}: empty file, not a PDF; pass a PDF file",
                    path.display()
                )
            }
            PdfError::NotPdf { path, start } => write!(
                f,
                "{}: not a PDF (it starts with \"{start}\"); pass a PDF file",
                path.display()
            ),
            PdfError::Damaged(p, why) => write!(
                f,
                "{}: damaged PDF that cannot be repaired ({why}); try another copy, or \
                 rewrite it with `qpdf in.pdf out.pdf` and convert the result",
                p.display()
            ),
            PdfError::Encrypted {
                path,
                password_given: false,
            } => write!(
                f,
                "{}: encrypted; rerun with --password <password>",
                path.display()
            ),
            PdfError::Encrypted { path, .. } => write!(
                f,
                "{}: wrong password; rerun with the right --password",
                path.display()
            ),
            PdfError::UnsupportedSecurity(p) => write!(
                f,
                "{}: uses an unsupported encryption; decrypt it first, e.g. \
                 `qpdf --decrypt in.pdf out.pdf`, and convert the result",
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

/// Permission bit 5 of `/P` (ISO 32000-1, table 22; value 0x10): "copy or otherwise
/// extract text and graphics". Bit 10 (0x200, extraction for accessibility) is
/// deprecated by ISO 32000-2 and not consulted.
const PERM_EXTRACT: u32 = 1 << 4;

/// What the standard security handler says about an open document (finding 036).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Security {
    /// Security handler revision: 2 (RC4 40-bit), 3 (RC4 up to 128-bit), 4 (RC4 or
    /// AES-128), 5 and 6 (AES-256); `None` when not encrypted.
    pub revision: Option<u8>,
    /// Permission flags in effect: every bit when the owner password opened the file.
    /// Read for `dump`; only bit 5 drives behavior.
    pub permissions: u32,
    /// Permission flags as written in the file (`/P`).
    pub user_permissions: u32,
}

impl Security {
    pub fn encrypted(&self) -> bool {
        self.revision.is_some()
    }

    /// The owner forbids copying text, and the file was not opened with the owner
    /// password (which grants every permission).
    pub fn copy_restricted(&self) -> bool {
        self.encrypted() && self.permissions & PERM_EXTRACT == 0
    }
}

/// The warning for a file whose permissions forbid copying text. pdfsift converts it
/// anyway: whoever runs it has the file and its key (an empty user password is no
/// secret), so refusing would protect nothing and just send the user to a tool that
/// ignores the flag; the warning keeps the restriction visible (decided in finding 036).
pub fn permission_warning(path: &Path, security: &Security) -> Option<String> {
    security.copy_restricted().then(|| {
        format!(
            "{}: its owner forbids copying text; converted anyway, so check that you may use \
             the content",
            path.display()
        )
    })
}

/// The `--password` given was wrong but the file needs none.
pub(crate) fn wrong_password_warning(path: &Path) -> String {
    format!(
        "{}: the --password given is wrong, but the file opens without one; omit --password",
        path.display()
    )
}

/// A document opened by [`open`], with the raw handle the extraction needs.
pub struct Opened<'a> {
    pub doc: PdfDocument<'a>,
    /// Second handle on the same file for what the high-level API lacks (tags.rs);
    /// `None` only if PDFium fails to open the file twice.
    pub raw: Option<crate::tags::RawDoc<'a>>,
    /// Encryption and permissions; unencrypted when `raw` is `None`.
    pub security: Security,
    /// The file does not open without the password given (a user password).
    pub needs_password: bool,
    /// One line per thing the caller should know: a `--password` that was wrong but
    /// not needed, a copy restriction.
    pub warnings: Vec<String>,
}

/// Opens `path` and turns PDFium's load failures into [`PdfError`]s.
///
/// A wrong `password` on a file that opens without one is dropped with a warning
/// instead of failing: PDFium tries a given password as the user and the owner
/// password but never falls back to the empty one (finding 036), and an agent that
/// passes a password just in case should not be stopped by a file that needs none.
pub fn open<'a>(
    pdfium: &'a Pdfium,
    path: &Path,
    password: Option<&str>,
) -> Result<Opened<'a>, PdfError> {
    let (doc, password, mut warnings) = match load_file(pdfium, path, password) {
        Ok(doc) => (doc, password, Vec::new()),
        Err(
            e @ PdfError::Encrypted {
                password_given: true,
                ..
            },
        ) => match load_file(pdfium, path, None) {
            Ok(doc) => (doc, None, vec![wrong_password_warning(path)]),
            Err(_) => return Err(e),
        },
        Err(e) => return Err(e),
    };
    // An owner password also opens a file whose user password is empty: only a
    // failed load without it tells that the password is needed.
    let needs_password =
        password.is_some_and(|p| !p.is_empty()) && load_file(pdfium, path, None).is_err();
    let raw =
        crate::tags::RawDoc::open_with_password(doc.bindings(), &path.to_string_lossy(), password);
    let security = raw.as_ref().map_or(
        Security {
            revision: None,
            permissions: u32::MAX,
            user_permissions: u32::MAX,
        },
        crate::tags::RawDoc::security,
    );
    warnings.extend(permission_warning(path, &security));
    Ok(Opened {
        doc,
        raw,
        security,
        needs_password,
        warnings,
    })
}

fn load_file<'a>(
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
            return Err(PdfError::Directory(path.to_path_buf()));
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
                        "its structure is corrupted".to_string()
                    }
                    PdfiumError::PdfiumLibraryInternalError(PdfiumInternalError::PageError) => {
                        "a page cannot be read".to_string()
                    }
                    _ => "unknown error".to_string(),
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
    fn copy_restriction_reads_bit_5_only() {
        let sec = |revision, permissions| Security {
            revision,
            permissions,
            user_permissions: permissions,
        };
        // Values measured on tests/corpus/encrypted (finding 036).
        assert!(sec(Some(2), 0xFFFF_FFC0).copy_restricted());
        assert!(sec(Some(6), 0xFFFF_F2C0).copy_restricted());
        assert!(!sec(Some(4), 0xFFFF_FFFC).copy_restricted());
        // Bit 10 (accessibility) alone does not lift it, nor matter when bit 5 is set.
        assert!(sec(Some(3), 0xFFFF_FFFC & !0x10).copy_restricted());
        assert!(!sec(Some(3), 0xFFFF_FFFC & !0x200).copy_restricted());
        // Not encrypted: whatever PDFium reports, nothing is restricted.
        assert!(!sec(None, 0).copy_restricted());
        let p = Path::new("x.pdf");
        assert_eq!(permission_warning(p, &sec(None, 0)), None);
        let w = permission_warning(p, &sec(Some(2), 0xFFFF_FFC0)).expect("warning");
        assert!(
            w.starts_with("x.pdf: its owner forbids copying text;"),
            "{w}"
        );
        assert!(!w.contains('\n'));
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

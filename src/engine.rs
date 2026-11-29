//! Locates and binds the PDFium library.
//!
//! For now PDFium is loaded dynamically. Search order:
//! 1. `PDFSIFT_PDFIUM` (path to the library file or to its directory)
//! 2. next to the executable
//! 3. `.pdfium/<platform>/bin` and `.pdfium/<platform>/lib` in the current directory (dev setup)
//! 4. the system library search path

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow};
use pdfium_render::prelude::*;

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
    if let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(Path::to_path_buf))
    {
        dirs.push(dir);
    }
    let dev = Path::new(".pdfium").join(platform_dir());
    dirs.push(dev.join("bin"));
    dirs.push(dev.join("lib"));
    dirs.into_iter()
        .map(|d| Pdfium::pdfium_platform_library_name_at_path(&d))
        .collect()
}

pub fn load() -> Result<Pdfium> {
    for lib in candidates() {
        if lib.is_file() {
            let bindings = Pdfium::bind_to_library(&lib)
                .with_context(|| format!("failed to load PDFium from {}", lib.display()))?;
            return Ok(Pdfium::new(bindings));
        }
    }
    let bindings = Pdfium::bind_to_system_library().map_err(|e| {
        anyhow!(
            "PDFium library not found ({e:?}). Set PDFSIFT_PDFIUM to the library path, \
             or place it next to the pdfsift executable."
        )
    })?;
    Ok(Pdfium::new(bindings))
}

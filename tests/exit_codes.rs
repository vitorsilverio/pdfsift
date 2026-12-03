//! Exit codes and error messages (decision 0007): each failure has its code and a one-line
//! `error:` that says what to do. The fixtures are written at test time under the target
//! directory: a text file named `.pdf`, an empty file, a truncated PDF, an RC4-encrypted
//! PDF (built here: no encryption tool is needed), a scan without text.
//!
//! Needs PDFium (see `PDFSIFT_PDFIUM`); skipped with a message when it is not found.

use std::path::{Path, PathBuf};
use std::process::Command;

struct Run {
    code: i32,
    stdout: String,
    stderr: String,
}

/// Runs `pdfsift [args]`; `None` when PDFium is not available.
fn pdfsift(args: &[&str]) -> Option<Run> {
    let out = Command::new(env!("CARGO_BIN_EXE_pdfsift"))
        .args(args)
        .output()
        .expect("failed to run pdfsift");
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    if stderr.contains("PDFium library not found") {
        eprintln!("SKIPPED: PDFium not found (set PDFSIFT_PDFIUM to run this test)");
        return None;
    }
    assert!(!stderr.contains("panicked"), "{args:?} panicked: {stderr}");
    Some(Run {
        code: out.status.code().expect("exit code"),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr,
    })
}

fn dir() -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("exit_codes");
    std::fs::create_dir_all(&dir).expect("create test dir");
    dir
}

fn write(name: &str, bytes: &[u8]) -> String {
    let path = dir().join(name);
    std::fs::write(&path, bytes).expect("write fixture");
    path.to_string_lossy().into_owned()
}

/// Every line of stderr is one `warning:` or `error:` line.
fn assert_one_line_each(stderr: &str) {
    for l in stderr.lines() {
        assert!(
            l.starts_with("warning: ") || l.starts_with("error: "),
            "stray stderr line: {l:?}"
        );
    }
}

// ---------------------------------------------------------------- PDF writing

/// Minimal PDF from object bodies (exact xref offsets); `trailer` is added to the
/// trailer dictionary.
fn assemble(objs: &[Vec<u8>], trailer: &str) -> Vec<u8> {
    let mut out = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend(o);
        out.extend(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for off in offsets {
        out.extend(format!("{off:010} 00000 n \n").as_bytes());
    }
    out.extend(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R {trailer} >>\nstartxref\n{xref}\n%%EOF\n",
            objs.len() + 1
        )
        .as_bytes(),
    );
    out
}

fn stream(dict: &str, data: &[u8]) -> Vec<u8> {
    let mut o = format!("<< {dict} /Length {} >>\nstream\n", data.len()).into_bytes();
    o.extend(data);
    o.extend(b"\nendstream");
    o
}

/// One A4 page with `content`; object 5 is Helvetica, object 6 (if any) is `extra`.
fn one_page(content: Vec<u8>, resources: &str, extra: Option<Vec<u8>>, trailer: &str) -> Vec<u8> {
    let mut objs = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R \
             /Resources << /Font << /F1 5 0 R >> {resources} >> >>"
        )
        .into_bytes(),
        content,
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
    ];
    objs.extend(extra);
    assemble(&objs, trailer)
}

const TEXT: &[u8] = b"BT /F1 12 Tf 72 760 Td (A secret paragraph of text.) Tj ET";

// ---------------------------------------------------------------- RC4 encryption

/// MD5 (RFC 1321), enough for the PDF standard security handler.
fn md5(data: &[u8]) -> [u8; 16] {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5,
        9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10,
        15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    let k: Vec<u32> = (0..64)
        .map(|i| ((i as f64 + 1.0).sin().abs() * 4_294_967_296.0) as u32)
        .collect();
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend(((data.len() as u64) * 8).to_le_bytes());
    let mut h: [u32; 4] = [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476];
    for chunk in msg.chunks(64) {
        let m: Vec<u32> = chunk
            .chunks(4)
            .map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]]))
            .collect();
        let [mut a, mut b, mut c, mut d] = h;
        for i in 0..64 {
            let (f, g) = match i / 16 {
                0 => ((b & c) | (!b & d), i),
                1 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                2 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let f = f.wrapping_add(a).wrapping_add(k[i]).wrapping_add(m[g]);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(f.rotate_left(S[i]));
        }
        for (x, y) in h.iter_mut().zip([a, b, c, d]) {
            *x = x.wrapping_add(y);
        }
    }
    let mut out = [0u8; 16];
    for (i, w) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&w.to_le_bytes());
    }
    out
}

fn rc4(key: &[u8], data: &[u8]) -> Vec<u8> {
    let mut s: Vec<u8> = (0..=255).collect();
    let mut j = 0u8;
    for i in 0..256 {
        j = j.wrapping_add(s[i]).wrapping_add(key[i % key.len()]);
        s.swap(i, j as usize);
    }
    let (mut i, mut j) = (0u8, 0u8);
    data.iter()
        .map(|&b| {
            i = i.wrapping_add(1);
            j = j.wrapping_add(s[i as usize]);
            s.swap(i as usize, j as usize);
            b ^ s[(s[i as usize].wrapping_add(s[j as usize])) as usize]
        })
        .collect()
}

const PAD: [u8; 32] = [
    0x28, 0xBF, 0x4E, 0x5E, 0x4E, 0x75, 0x8A, 0x41, 0x64, 0x00, 0x4E, 0x56, 0xFF, 0xFA, 0x01, 0x08,
    0x2E, 0x2E, 0x00, 0xB6, 0xD0, 0x68, 0x3E, 0x80, 0x2F, 0x0C, 0xA9, 0xFE, 0x64, 0x53, 0x69, 0x7A,
];

fn padded(pw: &str) -> Vec<u8> {
    pw.bytes().chain(PAD).take(32).collect()
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02X}")).collect()
}

/// A one-page PDF encrypted with the standard security handler, revision 2 (40-bit RC4,
/// PDF 1.7 § 7.6.3, algorithms 2-4), user password `user`.
fn encrypted_pdf() -> Vec<u8> {
    let id = b"pdfsift-test-id!";
    let p: i32 = -4;
    let owner_key = &md5(&padded("owner"))[..5];
    let o = rc4(owner_key, &padded("user"));
    let mut seed = padded("user");
    seed.extend(&o);
    seed.extend(p.to_le_bytes());
    seed.extend(id);
    let key = &md5(&seed)[..5];
    let u = rc4(key, &PAD);
    // Object 4 (the content stream), generation 0.
    let mut obj_key = key.to_vec();
    obj_key.extend([4, 0, 0, 0, 0]);
    let content = rc4(&md5(&obj_key)[..10], TEXT);
    let encrypt = format!(
        "<< /Filter /Standard /V 1 /R 2 /O <{}> /U <{}> /P {p} >>",
        hex(&o),
        hex(&u)
    );
    one_page(
        stream("", &content),
        "",
        Some(encrypt.into_bytes()),
        &format!("/Encrypt 6 0 R /ID [<{0}> <{0}>]", hex(id)),
    )
}

#[test]
fn md5_matches_rfc_1321() {
    assert_eq!(hex(&md5(b"")), "D41D8CD98F00B204E9800998ECF8427E");
    assert_eq!(hex(&md5(b"abc")), "900150983CD24FB0D6963F7D28E17F72");
}

// ---------------------------------------------------------------- the codes

#[test]
fn text_pdf_succeeds_quietly() {
    let pdf = write("text.pdf", &one_page(stream("", TEXT), "", None, ""));
    let Some(r) = pdfsift(&[&pdf]) else { return };
    assert_eq!(r.code, 0, "{}", r.stderr);
    assert!(r.stdout.contains("A secret paragraph"), "{}", r.stdout);
    assert_eq!(r.stderr, "");
}

#[test]
fn missing_file_is_1() {
    let missing = dir().join("does-not-exist.pdf");
    let Some(r) = pdfsift(&[&missing.to_string_lossy()]) else {
        return;
    };
    assert_eq!(r.code, 1);
    assert!(
        r.stderr.contains("no such file; check the path"),
        "{}",
        r.stderr
    );
    assert_one_line_each(&r.stderr);
}

#[test]
fn not_a_pdf_is_1_and_shows_its_start() {
    let html = write(
        "page.pdf",
        b"<html><head><title>404</title></head></html>\n",
    );
    let Some(r) = pdfsift(&[&html]) else { return };
    assert_eq!(r.code, 1);
    assert!(
        r.stderr
            .contains(": not a PDF (it starts with \"<html><head><tit\"); pass a PDF file"),
        "{}",
        r.stderr
    );
    assert_one_line_each(&r.stderr);

    let empty = write("empty.pdf", b"");
    let Some(r) = pdfsift(&[&empty]) else { return };
    assert_eq!(r.code, 1);
    assert!(r.stderr.contains(": empty file, not a PDF"), "{}", r.stderr);
}

#[test]
fn truncated_pdf_is_1() {
    let full = one_page(stream("", TEXT), "", None, "");
    let pdf = write("truncated.pdf", &full[..40]);
    let Some(r) = pdfsift(&[&pdf]) else { return };
    assert_eq!(r.code, 1, "{}", r.stderr);
    assert!(
        r.stderr.contains(": damaged PDF that cannot be repaired"),
        "{}",
        r.stderr
    );
    assert!(r.stderr.contains("qpdf"), "{}", r.stderr);
    assert_one_line_each(&r.stderr);
}

#[test]
fn directory_is_1() {
    let Some(r) = pdfsift(&[&dir().to_string_lossy()]) else {
        return;
    };
    assert_eq!(r.code, 1);
    assert!(
        r.stderr.contains(": is a directory; pass a PDF file"),
        "{}",
        r.stderr
    );
}

#[test]
fn usage_errors_are_2() {
    let pdf = write("usage.pdf", &one_page(stream("", TEXT), "", None, ""));
    let Some(r) = pdfsift(&[&pdf, "--pages", "3"]) else {
        return;
    };
    assert_eq!(r.code, 2);
    assert!(
        r.stderr
            .contains(": --pages asks for page 3, but it has 1 page; choose pages within 1-1"),
        "{}",
        r.stderr
    );
    assert_one_line_each(&r.stderr);
    let r = pdfsift(&[&pdf, "--pages", "abc"]).unwrap();
    assert_eq!(r.code, 2);
    assert!(r.stderr.contains("use 1-based pages like"), "{}", r.stderr);
    let r = pdfsift(&[&pdf, "--pages", "0"]).unwrap();
    assert_eq!(r.code, 2, "{}", r.stderr);
    let r = pdfsift(&[]).unwrap();
    assert_eq!(r.code, 2);
    assert!(r.stderr.contains("no input file"), "{}", r.stderr);
    // clap's own errors are 2 as well.
    let r = pdfsift(&[&pdf, "--no-such-flag"]).unwrap();
    assert_eq!(r.code, 2);
}

#[test]
fn encrypted_is_3_and_password_opens_it() {
    let pdf = write("encrypted.pdf", &encrypted_pdf());
    let Some(r) = pdfsift(&[&pdf]) else { return };
    assert_eq!(r.code, 3, "{}", r.stderr);
    assert!(
        r.stderr
            .contains(": encrypted; rerun with --password <password>"),
        "{}",
        r.stderr
    );
    assert_one_line_each(&r.stderr);

    let r = pdfsift(&[&pdf, "--password", "wrong"]).unwrap();
    assert_eq!(r.code, 3);
    assert!(
        r.stderr
            .contains(": wrong password; rerun with the right --password"),
        "{}",
        r.stderr
    );

    // The user password and the owner password both open it.
    for pw in ["user", "owner"] {
        let r = pdfsift(&[&pdf, "--password", pw]).unwrap();
        assert_eq!(r.code, 0, "{pw}: {}", r.stderr);
        assert!(
            r.stdout.contains("A secret paragraph of text."),
            "{pw}: {}",
            r.stdout
        );
    }
}

#[test]
fn unknown_security_handler_is_3() {
    // Same length, so the xref offsets stay right.
    let mut bytes = encrypted_pdf();
    let i = bytes
        .windows(17)
        .position(|w| w == b"/Filter /Standard")
        .expect("filter");
    bytes[i..i + 17].copy_from_slice(b"/Filter /FooSec  ");
    let path = write("custom-handler.pdf", &bytes);
    let Some(r) = pdfsift(&[&path]) else { return };
    assert_eq!(r.code, 3, "{}", r.stderr);
    assert!(r.stderr.contains("qpdf --decrypt"), "{}", r.stderr);
}

/// A page that is one image and nothing else: a scan without OCR.
fn scan_page() -> Vec<u8> {
    // 4 × 4 grey pixels, stretched over the page.
    let img = stream(
        "/Type /XObject /Subtype /Image /Width 4 /Height 4 /ColorSpace /DeviceGray \
         /BitsPerComponent 8",
        &[0x80; 16],
    );
    one_page(
        stream("", b"q 595 0 0 842 0 0 cm /Im1 Do Q"),
        "/XObject << /Im1 6 0 R >>",
        Some(img),
        "",
    )
}

#[test]
fn no_text_is_4_and_the_markdown_is_still_written() {
    let pdf = write("scan.pdf", &scan_page());
    let md = dir().join("scan.md");
    let _ = std::fs::remove_file(&md);
    let Some(r) = pdfsift(&[&pdf, "-o", &md.to_string_lossy(), "--no-images"]) else {
        return;
    };
    assert_eq!(r.code, 4, "{}", r.stderr);
    assert!(
        r.stderr.contains(": no extractable text, ")
            && r.stderr.contains("its only page is a scanned image")
            && r.stderr.contains("run OCR"),
        "{}",
        r.stderr
    );
    assert_eq!(r.stderr.matches("warning:").count(), 1, "{}", r.stderr);
    assert_one_line_each(&r.stderr);
    let out = std::fs::read_to_string(&md).expect("markdown written");
    assert!(out.contains("page 1 has no text layer (scanned)"), "{out}");

    // -q drops the warning, never the error.
    let r = pdfsift(&[&pdf, "-q", "--no-images"]).unwrap();
    assert_eq!(r.code, 4);
    assert_eq!(r.stderr.lines().count(), 1, "{}", r.stderr);
    assert!(r.stderr.starts_with("error: "), "{}", r.stderr);
}

#[test]
fn blank_page_is_4() {
    let pdf = write("blank.pdf", &one_page(stream("", b""), "", None, ""));
    let Some(r) = pdfsift(&[&pdf]) else { return };
    assert_eq!(r.code, 4, "{}", r.stderr);
    assert!(r.stderr.contains("blank or images only"), "{}", r.stderr);
}

#[test]
fn info_toc_dump_share_the_codes() {
    let pdf = write("encrypted-sub.pdf", &encrypted_pdf());
    for cmd in ["info", "toc"] {
        let Some(r) = pdfsift(&[cmd, &pdf]) else {
            return;
        };
        assert_eq!(r.code, 3, "{cmd}: {}", r.stderr);
        assert!(
            r.stderr.contains("rerun with --password"),
            "{cmd}: {}",
            r.stderr
        );
        let r = pdfsift(&[cmd, &pdf, "--password", "user"]).unwrap();
        assert_eq!(r.code, 0, "{cmd}: {}", r.stderr);
    }
    let html = write("sub-page.pdf", b"<html></html>\n");
    for cmd in ["info", "toc", "dump", "blocks"] {
        let r = pdfsift(&[cmd, &html]).unwrap();
        assert_eq!(r.code, 1, "{cmd}: {}", r.stderr);
        assert!(r.stderr.contains(": not a PDF"), "{cmd}: {}", r.stderr);
    }
}

#[test]
fn json_carries_the_warnings_and_exits_4() {
    let pdf = write("scan-json.pdf", &scan_page());
    let Some(r) = pdfsift(&[&pdf, "--json", "--no-images"]) else {
        return;
    };
    assert_eq!(r.code, 4, "{}", r.stderr);
    let v: serde_json::Value = serde_json::from_str(&r.stdout).expect("JSON on stdout");
    let warnings = v["warnings"].as_array().expect("warnings array");
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(
        warnings[0]
            .as_str()
            .unwrap()
            .starts_with("page 1 has no text layer (scanned?)"),
        "{warnings:?}"
    );
}

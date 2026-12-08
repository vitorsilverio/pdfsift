//! `pdfsift mcp` as an MCP client sees it: spawn the server, talk newline-delimited
//! JSON-RPC over its stdio, close stdin and expect a clean exit.
//!
//! Needs PDFium (see `PDFSIFT_PDFIUM`) for the conversion; skipped with a message
//! when it is not found.

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{Value, json};

struct Server {
    child: Child,
    stdin: Option<ChildStdin>,
    stdout: BufReader<ChildStdout>,
}

impl Server {
    fn start() -> Server {
        let mut child = Command::new(env!("CARGO_BIN_EXE_pdfsift"))
            .arg("mcp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .expect("failed to run pdfsift mcp");
        let stdin = child.stdin.take();
        let stdout = BufReader::new(child.stdout.take().expect("piped stdout"));
        Server {
            child,
            stdin,
            stdout,
        }
    }

    fn send(&mut self, msg: &Value) {
        let stdin = self.stdin.as_mut().expect("stdin open");
        writeln!(stdin, "{msg}").expect("write to the server");
        stdin.flush().expect("flush");
    }

    fn recv(&mut self) -> Value {
        let mut line = String::new();
        self.stdout
            .read_line(&mut line)
            .expect("read from the server");
        assert!(line.ends_with('\n'), "not one message per line: {line:?}");
        serde_json::from_str(&line).unwrap_or_else(|e| panic!("not JSON ({e}): {line:?}"))
    }

    fn request(&mut self, id: u64, method: &str, params: Value) -> Value {
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        let reply = self.recv();
        assert_eq!(reply["jsonrpc"], "2.0");
        assert_eq!(reply["id"], id);
        reply
    }

    fn call(&mut self, id: u64, tool: &str, args: Value) -> (bool, String) {
        let r = self.request(id, "tools/call", json!({ "name": tool, "arguments": args }));
        let result = &r["result"];
        let text = result["content"][0]["text"].as_str().expect("text content");
        (result["isError"] == true, text.to_string())
    }

    /// Closes stdin (the client hangs up) and waits for the exit status.
    fn finish(mut self) -> bool {
        drop(self.stdin.take());
        self.child.wait().expect("wait").success()
    }
}

#[test]
fn mcp_session() {
    let pdf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/corpus/generated/images/out/pandoc-typst.pdf");
    let mut s = Server::start();

    let r = s.request(
        1,
        "initialize",
        json!({
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": { "name": "test", "version": "0" }
        }),
    );
    assert_eq!(r["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(r["result"]["serverInfo"]["name"], "pdfsift");
    assert_eq!(
        r["result"]["serverInfo"]["version"],
        env!("CARGO_PKG_VERSION")
    );
    s.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));

    let r = s.request(2, "ping", json!({}));
    assert_eq!(r["result"], json!({}));

    let r = s.request(3, "tools/list", json!({}));
    let tools = r["result"]["tools"].as_array().expect("tools");
    let names: Vec<&str> = tools.iter().filter_map(|t| t["name"].as_str()).collect();
    assert_eq!(
        names,
        ["pdf_info", "pdf_toc", "pdf_search", "pdf_to_markdown"]
    );

    // pdf_search: the same text as `pdfsift find`, the follow-up as a tool call.
    let (err, text) = s.call(
        30,
        "pdf_search",
        json!({ "path": pdf, "query": ["zzzqqq"] }),
    );
    assert!(!err, "{text}");
    assert!(text.starts_with("no hits for \"zzzqqq\""), "{text}");
    assert!(
        text.contains("pdf_info") && !text.contains("pdfsift info"),
        "{text}"
    );
    let (err, text) = s.call(31, "pdf_search", json!({ "path": pdf }));
    assert!(err && text.contains("missing \"query\""), "{text}");

    let (err, text) = s.call(4, "pdf_to_markdown", json!({ "path": "no/such/file.pdf" }));
    assert!(err, "{text}");
    assert!(text.contains("no/such/file.pdf: no such file"), "{text}");

    let (err, text) = s.call(
        5,
        "pdf_to_markdown",
        json!({ "path": pdf, "pages": "1", "images": false }),
    );
    if err && text.contains("PDFium library not found") {
        eprintln!("skipping the conversion: PDFium not found (set PDFSIFT_PDFIUM)");
        assert!(s.finish());
        return;
    }
    assert!(!err, "{text}");
    assert!(
        text.starts_with("<!-- pdfsift: source=pandoc-typst.pdf pages=1/4 -->\n<!-- page: 1 -->\n"),
        "{text}"
    );
    assert!(text.contains("\n# "), "no heading: {text}");

    // A second conversion in the same process (PDFium is bound once), with images.
    let (err, text) = s.call(6, "pdf_to_markdown", json!({ "path": pdf }));
    assert!(!err, "{text}");
    assert!(text.contains("<!-- page: 4 -->"), "{text}");
    assert!(
        text.contains(" images="),
        "image directory not reported: {text}"
    );

    let (err, text) = s.call(7, "pdf_to_markdown", json!({ "path": pdf, "pages": "99" }));
    assert!(err && text.contains("has 4 pages"), "{text}");
    assert!(
        !text.contains("--pages"),
        "CLI flag in a tool error: {text}"
    );

    // Page 4 is a scan: no text is a note next to the page image, not a failed call.
    let r = s.request(
        10,
        "tools/call",
        json!({ "name": "pdf_to_markdown", "arguments": { "path": pdf, "pages": "4" } }),
    );
    assert_eq!(r["result"]["isError"], false, "{r}");
    let notes = r["result"]["content"][1]["text"]
        .as_str()
        .expect("warnings");
    assert!(notes.contains("no extractable text"), "{notes}");

    let (err, text) = s.call(11, "pdf_info", json!({ "path": pdf }));
    assert!(!err, "{text}");
    assert!(text.contains("pages: 4"), "{text}");
    assert!(text.contains("next: pdf_toc"), "{text}");

    let (err, text) = s.call(12, "pdf_toc", json!({ "path": pdf }));
    assert!(!err, "{text}");
    assert!(!text.is_empty());

    let (err, text) = s.call(8, "pdf_to_markdown", json!({ "path": pdf, "pages": "two" }));
    assert!(err && text.contains("invalid \"pages\""), "{text}");

    let r = s.request(9, "tools/call", json!({ "name": "nope", "arguments": {} }));
    assert_eq!(r["error"]["code"], -32602);

    assert!(s.finish(), "the server did not exit cleanly on EOF");
}

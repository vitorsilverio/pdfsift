//! `pdfsift mcp`: a Model Context Protocol server over stdio (decision 0008).
//!
//! Transport: newline-delimited JSON-RPC 2.0 on stdin/stdout. Stdout carries protocol
//! messages only; everything else (panics, debug) goes to stderr. Requests are handled
//! one at a time, in order: a conversion holds the process anyway, and a sequential
//! server needs no async runtime.
//!
//! Implemented: `initialize` (version negotiation), `notifications/initialized`, `ping`,
//! `tools/list`, `tools/call`. Other notifications are ignored; other requests get
//! "method not found".
//!
//! The tools reuse the CLI commands: [`crate::info`], [`crate::toc`] and
//! [`crate::convert`]. Their errors ([`crate::engine::PdfError`], written for the
//! command line) are reworded for the tool arguments by [`for_tools`].

use std::io::{self, BufRead, IsTerminal, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};

use crate::{convert, dump, find, info, markdown, toc, watchdog};

/// Protocol revisions this server speaks, newest first. The tools-only subset used here
/// (text content, `isError`, `instructions`) is the same in all of them.
const PROTOCOL_VERSIONS: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

/// Cap on the Markdown returned by one `pdf_to_markdown` call, in characters. About
/// 50k tokens: more than that fills a model's context with one tool result. The note
/// that replaces the rest points to `pdf_toc` and `pages`.
pub const MAX_CHARS: usize = 200_000;

// JSON-RPC 2.0 error codes.
const PARSE_ERROR: i64 = -32700;
const INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;

const INSTRUCTIONS: &str = "pdfsift converts local PDF files into structured Markdown \
(headings, paragraphs, lists, tables, image links) with heuristics, offline. For a PDF you \
have not seen, call pdf_info first; for long ones (more than ~20 pages) call pdf_toc and \
then pdf_to_markdown with \"pages\" to read only the sections you need. To look up a specific fact or term, call pdf_search first: it is far cheaper than converting the whole PDF. Paths are local \
file paths, absolute or relative to the server's working directory.";

/// Printed on stderr when the server is started by hand in a terminal.
pub(crate) const TTY_NOTICE: &str = "pdfsift mcp: MCP server on stdio, waiting for JSON-RPC \
messages. Configure it in an MCP client instead of running it by hand; Ctrl+C to quit.";

/// Start of the error when the server cannot read its input.
pub(crate) const STDIN_FAILED: &str = "cannot read stdin";

pub fn run() -> Result<()> {
    if io::stdin().is_terminal() {
        eprintln!("{TTY_NOTICE}");
    }
    let mut input = io::stdin().lock();
    let mut line = Vec::new();
    loop {
        line.clear();
        if input.read_until(b'\n', &mut line).context(STDIN_FAILED)? == 0 {
            return Ok(()); // the client closed the stream: shut down
        }
        // A stalled request ends the server (achado 035): PDFium cannot be interrupted
        // and holds its lock, so every later request would stall too.
        watchdog::tick(None);
        let reply = handle_line(&line);
        watchdog::idle();
        if let Some(reply) = reply {
            send(&reply)?;
        }
    }
}

fn send(msg: &Value) -> Result<()> {
    // Compact serialization escapes newlines inside strings: one message per line.
    let mut text = msg.to_string();
    text.push('\n');
    let mut so = io::stdout().lock();
    match so.write_all(text.as_bytes()).and_then(|()| so.flush()) {
        // The client is gone: nothing left to serve.
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => std::process::exit(0),
        r => r.context(crate::convert::STDOUT_FAILED),
    }
}

/// One line of input to at most one line of output.
pub(crate) fn handle_line(line: &[u8]) -> Option<Value> {
    let text = match std::str::from_utf8(line) {
        Ok(t) => t.trim(),
        Err(_) => return Some(error(Value::Null, PARSE_ERROR, "message is not UTF-8")),
    };
    if text.is_empty() {
        return None;
    }
    let msg: Value = match serde_json::from_str(text) {
        Ok(v) => v,
        Err(e) => {
            return Some(error(
                Value::Null,
                PARSE_ERROR,
                &format!("parse error: {e}"),
            ));
        }
    };
    match msg {
        // Batches were part of the 2025-03-26 revision only; answering them is cheap.
        Value::Array(items) if items.is_empty() => {
            Some(error(Value::Null, INVALID_REQUEST, "empty batch"))
        }
        Value::Array(items) => {
            let replies: Vec<Value> = items.into_iter().filter_map(handle_message).collect();
            (!replies.is_empty()).then_some(Value::Array(replies))
        }
        msg => handle_message(msg),
    }
}

fn handle_message(msg: Value) -> Option<Value> {
    let Value::Object(obj) = msg else {
        return Some(error(
            Value::Null,
            INVALID_REQUEST,
            "expected a JSON object",
        ));
    };
    let id = obj.get("id").cloned();
    let Some(method) = obj.get("method").and_then(Value::as_str) else {
        // A response to a request we never send, or garbage: answer only if it has an id.
        if obj.contains_key("result") || obj.contains_key("error") {
            return None;
        }
        return id.map(|id| error(id, INVALID_REQUEST, "missing \"method\""));
    };
    // No id: a notification, never answered (`notifications/initialized`,
    // `notifications/cancelled`: a request runs to completion before the next is read).
    let id = id?;
    if !matches!(id, Value::String(_) | Value::Number(_)) {
        return Some(error(
            Value::Null,
            INVALID_REQUEST,
            "\"id\" must be a string or a number",
        ));
    }
    if obj.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return Some(error(id, INVALID_REQUEST, "\"jsonrpc\" must be \"2.0\""));
    }
    let params = obj.get("params");
    let result = match method {
        "initialize" => Ok(initialize(params)),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tools() })),
        "tools/call" => call_tool(params),
        _ => Err((METHOD_NOT_FOUND, format!("method not found: {method}"))),
    };
    Some(match result {
        Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
        Err((code, message)) => error(id, code, &message),
    })
}

fn error(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn initialize(params: Option<&Value>) -> Value {
    // Echo the client's revision when we speak it, else offer our newest; the client
    // disconnects if it cannot use that one.
    let asked = params
        .and_then(|p| p.get("protocolVersion"))
        .and_then(Value::as_str);
    let version = asked
        .and_then(|v| PROTOCOL_VERSIONS.iter().find(|&&s| s == v))
        .unwrap_or(&PROTOCOL_VERSIONS[0]);
    json!({
        "protocolVersion": version,
        "capabilities": { "tools": { "listChanged": false } },
        "serverInfo": {
            "name": "pdfsift",
            "title": "pdfsift",
            "version": env!("CARGO_PKG_VERSION"),
        },
        "instructions": INSTRUCTIONS,
    })
}

fn path_schema() -> Value {
    json!({
        "type": "string",
        "description": "Path of the PDF file: absolute, or relative to the server's working directory."
    })
}

fn password_schema() -> Value {
    json!({
        "type": "string",
        "description": "Password of an encrypted PDF. Only when an error asks for it."
    })
}

fn tools() -> Value {
    // Annotations: the tools only read the PDF and talk to no network. pdf_to_markdown
    // writes image files into a temporary directory, so it is not marked read-only.
    json!([
        {
            "name": "pdf_info",
            "title": "PDF info",
            "description": "Metadata and diagnosis of a PDF: page count, title, author, \
    whether pages have a text layer (scanned pages need OCR), whether it is tagged or \
    encrypted, and its size in tokens. Cheap: call it first on a PDF you have not seen, to \
    decide how much to read. To answer a question about a specific fact, call pdf_search \
    instead.",
            "inputSchema": {
                "type": "object",
                "properties": { "path": path_schema(), "password": password_schema() },
                "required": ["path"],
                "additionalProperties": false
            },
            "annotations": { "readOnlyHint": true, "openWorldHint": false }
        },
        {
            "name": "pdf_toc",
            "title": "PDF table of contents",
            "description": "Table of contents of a PDF with the page where each section \
    starts (from the PDF outline, else from detected headings). Use it on long PDFs (more than \
    ~20 pages) to find the pages you need, then call pdf_to_markdown with \"pages\".",
            "inputSchema": {
                "type": "object",
                "properties": { "path": path_schema(), "password": password_schema() },
                "required": ["path"],
                "additionalProperties": false
            },
            "annotations": { "readOnlyHint": true, "openWorldHint": false }
        },
        {
            "name": "pdf_search",
            "title": "Search a PDF",
            "description": "Find where a term appears: returns each hit with its page, section \
    and (for tables) the caption and header row, plus the matched row. Prefer this over \
    converting the whole PDF when you look for a specific fact. Case, accents and spacing are \
    ignored; several terms match any of them, and hits with more of the terms come first. \
    If a hit states the answer, stop there; only when none does, read its page with \
    pdf_to_markdown and \"pages\".",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": path_schema(),
                    "query": {
                        "description": "Word or phrase to look for, or an array of them (any of \
    them matches).",
                        "oneOf": [
                            { "type": "string" },
                            { "type": "array", "items": { "type": "string" }, "minItems": 1 }
                        ]
                    },
                    "pages": {
                        "type": "string",
                        "description": "Pages to search, 1-based: \"3\", \"2-4\", \"1,5-7\". Default: all."
                    },
                    "max": {
                        "type": "integer",
                        "description": "Hits to return (default 10).",
                        "minimum": 1,
                        "maximum": 1000,
                        "default": 10
                    },
                    "password": password_schema()
                },
                "required": ["path", "query"],
                "additionalProperties": false
            },
            "annotations": { "readOnlyHint": true, "openWorldHint": false }
        },
        {
            "name": "pdf_to_markdown",
            "title": "PDF to Markdown",
            "description": "Convert a PDF, or some of its pages, into structured Markdown. To \
    answer a question about a specific fact, call pdf_search first and convert only the \
    pages it points to. Output: headings, paragraphs, lists, tables and image links, with running headers and footers \
    removed and columns in reading order. `<!-- page: N -->` comments mark where each page \
    starts, so you can cite pages. Images are written to a temporary directory and linked by \
    absolute path (open the file to see a figure); images=false skips them. Output longer \
    than 200000 characters is cut: for long PDFs call pdf_toc first and read the relevant \
    pages. Scanned pages have no text (no OCR); they come back as page images.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": path_schema(),
                    "pages": {
                        "type": "string",
                        "description": "Pages to convert, 1-based: \"3\", \"2-4\", \"1,5-7\". Default: all."
                    },
                    "images": {
                        "type": "boolean",
                        "description": "Write the images and link them (default true). false: text only.",
                        "default": true
                    },
                    "line_breaks": {
                        "type": "string",
                        "enum": ["joined", "sentence"],
                        "description": "Lines inside a paragraph: \"joined\" (default, one line per paragraph) or \"sentence\" (one sentence per line, so grep returns a sentence instead of a whole paragraph; same rendered text).",
                        "default": "joined"
                    },
                    "password": password_schema()
                },
                "required": ["path"],
                "additionalProperties": false
            },
            "annotations": {
                "readOnlyHint": false,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            }
        }
    ])
}

type RpcResult = std::result::Result<Value, (i64, String)>;

pub(crate) fn call_tool(params: Option<&Value>) -> RpcResult {
    let Some(name) = params.and_then(|p| p.get("name")).and_then(Value::as_str) else {
        return Err((
            INVALID_PARAMS,
            "missing tool \"name\"; use pdf_info, pdf_toc, pdf_search or pdf_to_markdown".into(),
        ));
    };
    let empty = json!({});
    let args = params
        .and_then(|p| p.get("arguments"))
        .filter(|a| !a.is_null())
        .unwrap_or(&empty);
    let run: fn(&Value) -> Result<Vec<String>> = match name {
        "pdf_info" => |a| {
            let text = info::info(&pdf_path(a)?, password(a)?)?.to_text();
            Ok(vec![next_steps_for_tools(&text)])
        },
        "pdf_toc" => |a| Ok(vec![toc::text(&toc::toc(&pdf_path(a)?, password(a)?)?)]),
        "pdf_search" => search,
        "pdf_to_markdown" => to_markdown,
        _ => {
            return Err((
                INVALID_PARAMS,
                format!(
                    "unknown tool \"{name}\"; use pdf_info, pdf_toc, pdf_search or pdf_to_markdown"
                ),
            ));
        }
    };
    // Bad arguments and failed conversions are tool errors (isError), not protocol
    // errors: the model reads them and can correct the call. A panic on a hostile PDF
    // must not take the server down with it.
    let texts = match catch_unwind(AssertUnwindSafe(|| run(args))) {
        Ok(Ok(texts)) => return Ok(tool_result(texts, false)),
        Ok(Err(e)) => vec![format!("error: {}", for_tools(&format!("{e:#}")))],
        Err(_) => vec![CRASHED.to_string()],
    };
    Ok(tool_result(texts, true))
}

pub(crate) const CRASHED: &str = "error: pdfsift crashed on this file (a bug); try other pages with \
\"pages\", and report it with the PDF at https://github.com/vitorsilverio/pdfsift/issues";

fn tool_result(texts: Vec<String>, is_error: bool) -> Value {
    let content: Vec<Value> = texts
        .into_iter()
        .map(|t| json!({ "type": "text", "text": t }))
        .collect();
    json!({ "content": content, "isError": is_error })
}

/// The `path` argument, checked so that a wrong path gets a message that says how
/// paths are resolved.
pub(crate) fn pdf_path(args: &Value) -> Result<PathBuf> {
    let Some(raw) = args.get("path").and_then(Value::as_str) else {
        bail!("missing \"path\"; pass the path of a PDF file");
    };
    if raw.trim().is_empty() {
        bail!("\"path\" is empty; pass the path of a PDF file");
    }
    let path = PathBuf::from(raw);
    if !path.exists() {
        let cwd = std::env::current_dir()
            .map(|d| d.display().to_string())
            .unwrap_or_else(|_| "unknown".into());
        bail!(
            "{raw}: no such file; relative paths are resolved against the server's working \
             directory ({cwd}), so pass an absolute path"
        );
    }
    if path.is_dir() {
        bail!("{raw}: is a directory; pass the path of a PDF file");
    }
    Ok(path)
}

pub(crate) fn password(args: &Value) -> Result<Option<&str>> {
    match args.get("password") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.as_str())),
        Some(_) => bail!("\"password\" must be a string; pass the password of the PDF"),
    }
}

/// The shared error messages name CLI flags (`rerun with --password <password>`); a
/// model calling a tool needs the argument names instead.
pub(crate) fn for_tools(msg: &str) -> String {
    msg.replace(
        "rerun with --password <password>",
        "call again with the \"password\" argument",
    )
    .replace(
        "rerun with the right --password",
        "call again with the right \"password\"",
    )
    .replace(
        "the --password given is wrong",
        "the \"password\" given is wrong",
    )
    .replace("omit --password", "omit \"password\"")
    .replace("--pages", "\"pages\"")
}

/// `pdfsift info` ends with `next: pdfsift …` command lines; over MCP the next step is
/// a tool call, so they name the tool and its `pages` instead.
pub(crate) fn next_steps_for_tools(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.lines() {
        let Some(cmd) = line.strip_prefix("next: pdfsift ") else {
            out.push_str(line);
            out.push('\n');
            continue;
        };
        // `info` adds a `--password <password>` placeholder when the file needs one.
        let (cmd, password) = match cmd.split_once(" --password <password>") {
            Some((a, b)) => (format!("{a}{b}"), true),
            None => (cmd.to_string(), false),
        };
        let mut args = Vec::new();
        let tool = if cmd.starts_with("toc ") {
            "pdf_toc"
        } else if cmd.starts_with("find ") {
            args.push("\"query\": the terms to look for".to_string());
            "pdf_search"
        } else {
            if let Some((_, range)) = cmd.rsplit_once(" --pages ") {
                args.push(format!("\"pages\": \"{range}\""));
            }
            "pdf_to_markdown"
        };
        if password {
            args.push("the same \"password\"".to_string());
        }
        out.push_str("next: ");
        out.push_str(tool);
        if !args.is_empty() {
            out.push_str(" with ");
            out.push_str(&args.join(" and "));
        }
        out.push('\n');
    }
    out
}

/// `pdf_search`: the `query` is a string or an array of strings.
fn search(args: &Value) -> Result<Vec<String>> {
    let terms: Vec<String> = match args.get("query") {
        Some(Value::String(s)) => vec![s.clone()],
        Some(Value::Array(a)) => a
            .iter()
            .map(|v| v.as_str().map(str::to_owned))
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| anyhow::anyhow!("\"query\" must be a string or an array of strings"))?,
        _ => bail!("missing \"query\"; pass the word or phrase to look for (or an array of them)"),
    };
    if terms.iter().all(|t| t.trim().is_empty()) {
        bail!("\"query\" is empty; pass the word or phrase to look for");
    }
    let spec = match args.get("pages") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) => Some(s.as_str()),
        Some(_) => {
            bail!("\"pages\" must be a string; use 1-based pages like \"3\", \"2-4\" or \"1,5-7\"")
        }
    };
    let max = match args.get("max") {
        None | Some(Value::Null) => find::DEFAULT_MAX,
        Some(v) => match v.as_u64() {
            Some(n) if (1..=1000).contains(&n) => n as usize,
            _ => bail!("\"max\" must be an integer from 1 to 1000"),
        },
    };
    let path = pdf_path(args)?;
    let pages = find::parse_pages(spec).map_err(|e| {
        anyhow::anyhow!(
            "invalid \"pages\": {e}; use 1-based pages like \"3\", \"2-4\" or \"1,5-7\""
        )
    })?;
    let opts = find::Options {
        pages,
        password: password(args)?.map(str::to_owned),
    };
    let report = find::find(&path, &terms, &opts)?;
    // No text at all is not a failed call: the answer ("no hits", and why) is the text.
    let mut texts = vec![find::text(&report, max, "", true)];
    if let Some(e) = &report.no_text {
        texts.push(warnings_block(&[for_tools(&e.to_string())]));
    }
    Ok(texts)
}

fn to_markdown(args: &Value) -> Result<Vec<String>> {
    let spec = match args.get("pages") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) => Some(s.as_str()),
        Some(_) => {
            bail!("\"pages\" must be a string; use 1-based pages like \"3\", \"2-4\" or \"1,5-7\"")
        }
    };
    let images = match args.get("images") {
        None | Some(Value::Null) => true,
        Some(Value::Bool(b)) => *b,
        Some(_) => bail!("\"images\" must be true or false; pass false to skip the image files"),
    };
    let line_breaks = match args.get("line_breaks") {
        None | Some(Value::Null) => convert::LineBreaks::Joined,
        Some(Value::String(s)) if s == "joined" => convert::LineBreaks::Joined,
        Some(Value::String(s)) if s == "sentence" => convert::LineBreaks::Sentence,
        Some(_) => bail!("\"line_breaks\" must be \"joined\" or \"sentence\""),
    };
    let path = pdf_path(args)?;
    let pages = dump::parse_pages(spec).map_err(|e| {
        anyhow::anyhow!(
            "invalid \"pages\": {e}; use 1-based pages like \"3\", \"2-4\" or \"1,5-7\""
        )
    })?;
    let opts = convert::Options {
        pages,
        output: None,
        page_markers: true,
        quiet: true,
        heading_source: markdown::HeadingSource::Auto,
        // Some(None): the default directory for stdout output, `<tmp>/pdfsift/…` with
        // absolute links (decision 0004).
        images: images.then_some(None),
        image_stats: false,
        json: false,
        line_breaks,
        password: password(args)?.map(str::to_owned),
    };
    let out = convert::convert(&path, &opts)?;
    let mut texts = vec![cap(out.text, MAX_CHARS)];
    // No text at all (scanned or blank pages) is not a failed call: the page notes and
    // images are the answer, and the note on top says what to do about it. An isError
    // result would invite the model to discard them.
    let notes: Vec<String> = out
        .no_text
        .map(|e| for_tools(&e.to_string()))
        .into_iter()
        .chain(out.warnings.iter().map(|w| for_tools(w)))
        .collect();
    if !notes.is_empty() {
        texts.push(warnings_block(&notes));
    }
    Ok(texts)
}

/// The second text block of a `pdf_to_markdown` result: the warnings and the exit-4
/// note, one bullet each.
pub(crate) fn warnings_block(notes: &[String]) -> String {
    let mut w = String::from("pdfsift warnings:");
    for line in notes {
        w.push_str("\n- ");
        w.push_str(line);
    }
    w
}

/// Cuts `md` to at most `max` characters, at a line end, and says what is missing and
/// how to get it.
pub(crate) fn cap(md: String, max: usize) -> String {
    let total = md.chars().count();
    if total <= max {
        return md;
    }
    // Byte offset of the `max`-th character, then back to the last full line.
    let end = md.char_indices().nth(max).map_or(md.len(), |(i, _)| i);
    let end = md[..end].rfind('\n').map_or(end, |i| i + 1);
    let kept = &md[..end];
    let last_page = kept
        .rmatch_indices("<!-- page: ")
        .next()
        .and_then(|(i, m)| {
            let rest = &kept[i + m.len()..];
            rest[..rest.find(' ')?].parse::<usize>().ok()
        });
    let shown = kept.chars().count();
    let next = match last_page {
        Some(p) => format!(
            "page {p} is cut short and the pages after it are missing. Call \
             pdf_to_markdown again with \"pages\" (e.g. \"{p}-{}\"), or call pdf_toc to \
             find the sections you need",
            p + 9
        ),
        None => "call pdf_toc to find the sections you need, then pdf_to_markdown with \
                 \"pages\""
            .to_string(),
    };
    format!(
        "{kept}\n<!-- pdfsift: output truncated: showing {shown} of {total} characters; \
         {next}. -->\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reply(line: &str) -> Value {
        handle_line(line.as_bytes()).expect("a reply")
    }

    #[test]
    fn initialize_negotiates_the_version() {
        let r = reply(
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"t","version":"0"}}}"#,
        );
        assert_eq!(r["id"], 1);
        assert_eq!(r["result"]["protocolVersion"], "2025-06-18");
        assert_eq!(r["result"]["serverInfo"]["name"], "pdfsift");
        assert!(r["result"]["capabilities"]["tools"].is_object());
        // An unknown revision gets our newest.
        let r = reply(
            r#"{"jsonrpc":"2.0","id":"a","method":"initialize","params":{"protocolVersion":"1999-01-01"}}"#,
        );
        assert_eq!(r["id"], "a");
        assert_eq!(r["result"]["protocolVersion"], PROTOCOL_VERSIONS[0]);
    }

    #[test]
    fn notifications_get_no_reply() {
        assert!(
            handle_line(br#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#).is_none()
        );
        assert!(handle_line(b"\n").is_none());
    }

    #[test]
    fn protocol_errors() {
        assert_eq!(reply("{oops")["error"]["code"], PARSE_ERROR);
        assert_eq!(reply("[]")["error"]["code"], INVALID_REQUEST);
        let r = reply(r#"{"jsonrpc":"2.0","id":7,"method":"resources/list"}"#);
        assert_eq!(r["error"]["code"], METHOD_NOT_FOUND);
        assert_eq!(r["id"], 7);
        let r = reply(
            r#"{"jsonrpc":"2.0","id":8,"method":"tools/call","params":{"name":"nope","arguments":{}}}"#,
        );
        assert_eq!(r["error"]["code"], INVALID_PARAMS);
    }

    #[test]
    fn batch_and_ping() {
        let r = reply(
            r#"[{"jsonrpc":"2.0","id":1,"method":"ping"},{"jsonrpc":"2.0","method":"notifications/initialized"}]"#,
        );
        let items = r.as_array().expect("a batch reply");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["result"], json!({}));
    }

    #[test]
    fn tools_are_listed_with_schemas() {
        let r = reply(r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#);
        let names: Vec<&str> = r["result"]["tools"]
            .as_array()
            .expect("tools")
            .iter()
            .map(|t| {
                assert_eq!(t["inputSchema"]["type"], "object");
                t["name"].as_str().expect("name")
            })
            .collect();
        assert_eq!(
            names,
            ["pdf_info", "pdf_toc", "pdf_search", "pdf_to_markdown"]
        );
    }

    #[test]
    fn pdf_search_arguments_are_checked() {
        for (args, needle) in [
            (r#"{"path":"x.pdf"}"#, "missing \"query\""),
            (r#"{"path":"x.pdf","query":["  "]}"#, "\"query\" is empty"),
            (
                r#"{"path":"x.pdf","query":[1]}"#,
                "string or an array of strings",
            ),
            (r#"{"path":"x.pdf","query":"a","max":0}"#, "\"max\" must be"),
            (
                r#"{"path":"x.pdf","query":"a","pages":3}"#,
                "\"pages\" must be a string",
            ),
        ] {
            let args: Value = serde_json::from_str(args).expect("json");
            let e = search(&args).expect_err("bad arguments");
            assert!(format!("{e:#}").contains(needle), "{args}: {e:#}");
        }
    }

    #[test]
    fn bad_arguments_are_tool_errors() {
        for args in [
            r#"{}"#,
            r#"{"path":""}"#,
            r#"{"path":"no/such/file.pdf"}"#,
            r#"{"path":"x.pdf","pages":3}"#,
            r#"{"path":"x.pdf","images":"yes"}"#,
        ] {
            let r = reply(&format!(
                r#"{{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{{"name":"pdf_to_markdown","arguments":{args}}}}}"#
            ));
            assert_eq!(r["result"]["isError"], true, "{args}");
            let text = r["result"]["content"][0]["text"].as_str().expect("text");
            assert!(text.starts_with("error: "), "{text}");
        }
    }

    #[test]
    fn info_next_steps_name_tools() {
        let text = "pages: 40\nnext: pdfsift toc 'my doc.pdf'\n\
                    next: pdfsift 'my doc.pdf' --pages 1-2\nnext: pdfsift x.pdf\n";
        assert_eq!(
            next_steps_for_tools(text),
            "pages: 40\nnext: pdf_toc\nnext: pdf_to_markdown with \"pages\": \"1-2\"\n\
             next: pdf_to_markdown\n"
        );
        let text = "next: pdfsift toc x.pdf --password <password>\n\
                    next: pdfsift x.pdf --password <password> --pages 1-2\n\
                    next: pdfsift x.pdf --password <password>\n";
        assert_eq!(
            next_steps_for_tools(text),
            "next: pdf_toc with the same \"password\"\n\
             next: pdf_to_markdown with \"pages\": \"1-2\" and the same \"password\"\n\
             next: pdf_to_markdown with the same \"password\"\n"
        );
    }

    #[test]
    fn errors_name_tool_arguments() {
        assert_eq!(
            for_tools("x.pdf: encrypted; rerun with --password <password>"),
            "x.pdf: encrypted; call again with the \"password\" argument"
        );
        assert_eq!(
            for_tools("--pages asks for page 9"),
            "\"pages\" asks for page 9"
        );
        assert_eq!(
            for_tools(
                "x.pdf: the --password given is wrong, but the file opens without one; omit --password"
            ),
            "x.pdf: the \"password\" given is wrong, but the file opens without one; omit \"password\""
        );
    }

    #[test]
    fn cap_cuts_at_a_line_and_points_to_pages() {
        let md = "<!-- page: 1 -->\nééé\n<!-- page: 2 -->\nabc\ndef\n".to_string();
        assert_eq!(cap(md.clone(), 1000), md);
        let out = cap(md, 40);
        assert!(out.starts_with("<!-- page: 1 -->\nééé\n<!-- page: 2 -->\n\n<!-- pdfsift:"));
        assert!(
            out.contains("truncated: showing 38 of 46 characters"),
            "{out}"
        );
        assert!(out.contains("\"2-11\""), "{out}");
    }
}

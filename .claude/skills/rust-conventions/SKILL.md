---
name: rust-conventions
description: Code conventions and dev environment for the pdfsift Rust crate. Use whenever writing, changing, building, or testing Rust code in this repository.
---

# pdfsift Rust conventions

## Build and environment (Windows dev box, Git Bash)

```sh
cargo build && cargo clippy -- -D warnings && cargo test
```

- PDFium is **not** in the repository (`.pdfium/` is gitignored). Inside a **git worktree**, `.pdfium/` does not exist, so point to the main checkout:
  `export PDFSIFT_PDFIUM="C:/Users/user/projetos/pdfsift/.pdfium/win-x64/bin/pdfium.dll"`
  Alternatively, run `scripts/fetch-pdfium.sh` (needs `gh`).
- Edition 2024, MSRV `rust-version` in Cargo.toml.
- Never pipe binary output into `head` (broken pipe panics, a known issue). Redirect to a file instead.

## Code layout

- `src/main.rs`: CLI only (clap derive). Each subcommand delegates to a module.
- `src/engine.rs`: PDFium binding. `src/tags.rs`: the **only** place for `unsafe` and raw PDFium C calls.
- `src/dump.rs`: the debug dump. `src/blocks.rs`: the `blocks` debug subcommand.
- `src/layout/`: the extraction and grouping pipeline (see the `layout-pipeline` skill).
- New pipeline stages get their own module. Keep extraction (PDFium → our own primitive types) separate from heuristics (pure functions over our types), so heuristics are unit-testable without PDFium.

## Rules

- **Untrusted input never panics.** No `unwrap()`/`expect()` on anything derived from the PDF. Use `Result` or skip with a warning. `unwrap()` is acceptable only on invariants we control, with a comment.
- Errors: `anyhow` in the binary for now, with context (`.with_context(|| …)`). User-facing messages say what to do.
- **Determinism**: no `HashMap` iteration for output order (use `BTreeMap` or sort), no time or randomness.
- **Dependencies**: add a crate only when it saves real work. Note why in the commit message. Licenses must be compatible with MIT OR Apache-2.0.
- Floating-point geometry: use explicit tolerances relative to font size (e.g. `0.3 * size`), never exact equality. Name tolerance constants and comment their origin (which finding or PDF motivated them).
- Tests:
  - unit tests for heuristics on synthetic primitives;
  - integration tests over `tests/corpus/generated/*/out/*.pdf` (they need PDFium; skip with a clear message when it is not found);
  - snapshot tests of the whole corpus in `tests/snapshots.rs` (`tests/snapshots/<doc>/<producer>.{md,json}`); after an intended output change run `PDFSIFT_UPDATE_SNAPSHOTS=1 cargo test --test snapshots` and review `git diff tests/snapshots`.
- `cargo clippy -- -D warnings` and `cargo fmt` must be clean before committing.
- Comments explain **why** (PDF quirks, producer behavior), not what.
- User-facing strings (CLI help, errors, warnings) are in English.

## Commits

Conventional style (`feat:`, `fix:`, `docs:`, `test:`, `refactor:`). End messages with:

```
Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```

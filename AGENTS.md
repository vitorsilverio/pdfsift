# AGENTS.md

Context for coding agents working on this repository.

## Project

`pdfsift`: a Rust CLI that converts PDF into structured Markdown (headings, paragraphs, lists, tables, images) for LLM agents, using heuristics only (no ML, no network). Currently in the **design phase**. Read `docs/` before proposing code.

## Collaboration style

- The goal is to **understand PDFs and reason about problems together**, not a Rust tutorial. Explain PDF internals and the trade-offs behind heuristics; skip basic Rust explanations.
- Decide heuristics from **real data** (dumps of real PDFs), not assumptions.
- Record decisions in `docs/decisoes/` (ADR format) and open points in `docs/questoes-abertas.md`.
- Design docs (findings, decisions, roadmap, open questions) are in Portuguese; user-facing text (README, `docs/usage.md`, `--help`, error messages) is in English.

## Principles (see docs/visao.md)

Zero config · deterministic output · honest, actionable warnings · token economy · offline and safe with untrusted input · no ML · easy to obtain.

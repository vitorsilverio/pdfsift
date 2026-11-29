---
name: project-docs
description: How pdfsift records knowledge — findings from real PDFs (docs/achados), decision records (docs/decisoes), open questions, roadmap. Use after investigating PDFs, when making or changing a design decision, or when a question gets answered or raised.
---

# Recording knowledge in pdfsift

The project is a collaboration to **understand PDFs and reason through problems**. What we learn from real files is as valuable as code, so it must be written down.

Design docs are in **Portuguese**. User-facing text (README, CLI) is in English.

## Findings (`docs/achados/NNN-slug.md`)

Write one after any investigation of real PDFs. Use the next free number unless one was assigned to you. Structure (see `001-kitchen-sink.md`):

1. Header: date, source files, tool and version used.
2. Summary table (per producer when relevant).
3. Numbered findings. Each states **what was observed** (with concrete values from the dump), then the **consequence** for pdfsift's design.
4. Bugs and limitations found in tools.
5. Suggested next steps.

Be precise and honest: separate what was observed from what is inferred, and say what remains unverified.

## Decisions (`docs/decisoes/NNNN-slug.md`)

ADR format: Status (proposta / aceita / substituída por NNNN), Date, Context, Options, Decision, Consequences. Decisions that are the user's to make (license, naming, publishing, scope) are only **proposed**; never mark them accepted yourself.

## Open questions (`docs/questoes-abertas.md`)

Add newly discovered questions. When one is answered, strike it through and link to where it was resolved.

## Roadmap (`docs/roadmap.md`) and README

Keep these in sync with reality, but **when working as a parallel agent in a worktree, do not edit `docs/roadmap.md` or `README.md`**. List the changes you would make in your final report instead, so the coordinator can merge them without conflicts.

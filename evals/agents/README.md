# Experiment with real agents: pdfsift (A) vs pdftotext (B)

Task 1.0-a, steps 2 and 3 of `docs/adocao.md` ("Validação"). This directory is the kit; the design and the
threats to validity are in `docs/achados/048-agentes-reais.md`.

Each task is one PDF plus one question whose answer depends on structure (a table cell, the third item of a
list, a heading's page, a value that crosses columns, a footnote). A test agent answers it under one condition:

- **A (pdfsift):** may run only `pdfsift` (`info`, `toc`, `--pages`, convert).
- **B (pdftotext):** may run only `pdftotext` (Xpdf 4.00; `-layout`, `-f/-l`, `-enc UTF-8` allowed).

Both may filter the output (`grep`, `head`, `tail`, `sed -n`, `wc -c`), have the same budget (8 commands per
question) and the same task text. The baseline is therefore not restricted to "dump everything".

## Files

| File | What |
|---|---|
| `tasks.json` | 57 tasks: `id`, `pdf` (relative to the repo), `question`, `gold`, `score`, `tests` (structure), `long`, `evidence` |
| `prompt_A.md`, `prompt_B.md` | the exact instructions for a test agent; placeholders `{pdf}`, `{question}`, `{n}` inside the `<!-- task -->` block, plus `{tool_invocation}` and `{filter_note}` |
| `make_prompts.py` | fills the prompts for the Claude agents: one file per batch and condition + `manifest.json` |
| `score.py` | reads the runs JSONL, writes the Markdown report |
| `run_openrouter.py`, `opencode_sandbox.py` | moved to the separate repository [pdfsift-eval](https://github.com/vitorsilverio/pdfsift-eval): they call model APIs and run tools for the model, which security scanners of the pdfsift package flag |
| `verify_gold.py` | checks that every gold answer is in the PDF text layer (and on the stated page) |
| `runs-dryrun.jsonl` | the Claude dry run (3 tasks per condition; see finding 048). The OpenRouter dry run produced no usable JSONL (see below) |

## Part 1: Claude Haiku agents

Needs the release binary, the PDFium library (`PDFSIFT_PDFIUM`) and `pdftotext -v` saying 4.00 (MiKTeX
puts a Poppler `pdftotext` first on some PATHs; pass `--pdftotext` with the Xpdf path then).

```
cd <repo>
python -I evals/agents/verify_gold.py            # sanity: all evidence found
python -I evals/agents/make_prompts.py --out evals/agents/batches \
    --pdfsift C:/.../target/release/pdfsift.exe --pdfium C:/.../pdfium.dll
```

This writes `A_b1.md ... A_b6.md`, `B_b1.md ... B_b6.md` (the same batch k has the same tasks in both) and
`manifest.json`. Tasks are shuffled with a fixed seed, so a batch mixes documents and structures.

**How many agents, and how to batch.** 29 tasks, 5 per batch gives 6 batches (the last has 4). Per condition,
launch one fresh Haiku subagent per batch: 12 agents for one repetition. Each agent answers its 5 questions
one by one in a single session (the prompt asks for one `TASK Qn` block per question). Do not put an A batch
and a B batch in the same agent, and do not let an agent see another's report. Give the agent a shell tool
only (Bash) and nothing else (no web, no file reading tool), and paste the batch file as the whole prompt. To
reduce noise, run **3 repetitions** (36 agents): `score.py` averages over all runs. Alternate the launch order
A/B so that neither condition is systematically first.

**Collecting.** For each agent, append one JSON line to `runs.jsonl`:

```
{"batch": "b3", "task_ids": ["...", "..."], "condition": "A", "model": "haiku", "report": "<the agent's final message, verbatim>"}
```

`task_ids` is `manifest.json["b3"]`, in order (the agent's `Q1..Q5` map to it). `model` is optional but
needed for the per-model table; use `haiku` or `haiku-rep2`. If the coordinator can read the real tool outputs
from the agent transcript, put the measured sizes in the report instead of the agent's own estimates: the
agent's `CMD: <chars>` numbers are self-reported and may be off (spot-check a few).

```
python -I evals/agents/score.py evals/agents/runs.jsonl --details --out evals/agents/report.md
```

## Part 2: free OpenRouter models (non-Claude agents)

```
export OPENROUTER_API_KEY=...          # never printed or written by the script
export PDFSIFT_PDFIUM=C:/.../pdfium.dll
# run_openrouter.py lives in https://github.com/vitorsilverio/pdfsift-eval
export PDFSIFT_REPO=../pdfsift
python -I ../pdfsift-eval/run_openrouter.py --out evals/agents/runs-openrouter.jsonl \
    --models google/gemma-4-31b-it:free,nvidia/nemotron-3-ultra-550b-a55b:free
```

Options: `--tasks id1,id2`, `--limit N`, `--conditions A|B|AB`, `--delay 4` (seconds before every request),
`--max-calls 8`, `--pdfsift/--pdfium/--pdftotext`. Runs sequentially; retries 429 with backoff; stops cleanly
on a daily-limit or auth error and keeps what finished. Re-running skips the finished (task, condition, model).
Models supporting `tools` known at the time: `nvidia/nemotron-3-ultra-550b-a55b:free`,
`google/gemma-4-31b-it:free`, `baidu/ernie-5.5-flash-preview:free`, `nvidia/nemotron-3.5-lightning:free`,
`google/gemma-4-26b-a4b-it:free`.

Safety: no shell (`subprocess.run` with a list); the executable is fixed by the condition and the model gives
only arguments, validated against a whitelist (A: `info`, `toc`, convert with `--pages/--json/--no-images/-q`,
and `--no-images` is always added so no image file is written; B: `-layout -raw -nopgbrk -f -l -enc` and the
output must be `-`); arguments with `..` or paths other than the task PDF are rejected; only PDFs under
`tests/corpus/` are used; the tools run without the API key in their environment. Tool outputs over 60 000
characters are cut with a note, in both conditions (`truncated` in the JSONL). Each record has `calls` (args,
characters actually returned, truncated, rejected), `usage` (API prompt/completion tokens, requests, retries),
`stop` and `used_layout`; `score.py` prefers `calls` over the model's own `CMD:` lines.

Differences from Part 1 worth remembering: the function has `grep/context/head` parameters instead of shell
pipes; the model has no shell; free models can be rate-limited or quantised, so accuracy is lower and noisier.
Put the Claude and OpenRouter JSONL files together on the `score.py` command line to get the per-model table.

**Limits seen in practice (free tier).** 50 requests per day per account for `:free` models (a run takes about 9
requests, so about 5 runs per day; 1000 per day after buying 10 credits). Some models are rate-limited upstream
for long stretches (gemma-4-31b did this for 30+ minutes). Reasoning models (nemotron-3-ultra) can answer with an
empty message after using all their tool calls; the runner asks once more and records `empty_reply_nudges`. Treat
failures of this kind as model noise, not as evidence about the tools. Use `--tasks` to run a small subset and
re-run on another day: finished (task, condition, model) triples are skipped.

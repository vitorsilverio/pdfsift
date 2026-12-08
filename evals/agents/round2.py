"""Round 2 of the agent experiment (milestone 1.1): default flow (C) vs pdfsift with its
instructions (S). One agent per task, so the token total the harness reports for each
agent is the cost of one question.

  C  the agent gets the PDF and the question, every tool allowed (Read, pdftotext, Python),
     no mention of pdfsift: what an agent does by default.
  S  the same, plus the AGENTS.md snippet of integrations/ as its project instructions and
     pdfsift installed. Nothing is forbidden: whether the agent takes the route is the test.

The PDFs are copied out of the repository first: the repository holds the converted
output (tests/snapshots), which an agent in C could find and read.

  python -I evals/agents/round2.py prepare --out DIR --pdfsift EXE --pdfium DLL [--tasks a,b]
  python -I evals/agents/round2.py score --out DIR results.jsonl

results.jsonl: one object per run, {"task", "cond", "model", "answer", "tokens", "tools"}.
"""
import argparse, json, re, shutil, sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))
from score import is_correct  # noqa: E402

PROMPT = """Answer a question about a PDF file.

PDF: {pdf}
Question: {question}

{extra}Work it out with the tools you have, then end your reply with exactly two lines:
ANSWER: <the answer only: a value, a few words or one short sentence>
TOOLS: <the programs and tools you used, comma-separated, e.g. Read, pdftotext, python>
"""

S_EXTRA = """Instructions of this project (from its AGENTS.md):

{snippet}

pdfsift is installed; run it as `{wrapper}` (for example `{wrapper} info file.pdf`).

"""


def load_tasks(path=None):
    """The tasks of tasks.json, or of another list in its schema (tasks-round4.json)."""
    f = Path(path) if path else HERE / "tasks.json"
    return json.loads(f.read_text("utf8"))


def snippet():
    text = (ROOT / "integrations/AGENTS-snippet.md").read_text("utf8")
    # Only the leading comment (how to use the snippet); the `<!-- page: N -->` example stays.
    return re.sub(r"\A\s*<!--.*?-->\s*", "", text, count=1, flags=re.S).strip()


def prepare(a):
    out = Path(a.out)
    (out / "pdfs").mkdir(parents=True, exist_ok=True)
    (out / "prompts").mkdir(exist_ok=True)
    tasks = load_tasks(a.tasks_file)
    if a.tasks:
        keep = set(a.tasks.split(","))
        tasks = [t for t in tasks if t["id"] in keep]
    # A wrapper so the agent types `pdfsift`-like commands without the PDFium variable.
    wrapper = out / "bin" / "pdfsift"
    wrapper.parent.mkdir(exist_ok=True)
    wrapper.write_text(
        f'#!/bin/sh\nPDFSIFT_PDFIUM="{Path(a.pdfium).as_posix()}" exec "{Path(a.pdfsift).as_posix()}" "$@"\n',
        "utf8",
    )
    wrapper.chmod(0o755)
    extra_s = S_EXTRA.format(snippet=snippet(), wrapper=wrapper.as_posix())
    manifest = []
    for t in tasks:
        src = ROOT / t["pdf"]
        dst = out / "pdfs" / src.name
        if not dst.exists():
            shutil.copyfile(src, dst)
        for cond, extra in (("C", ""), ("S", extra_s)):
            p = PROMPT.format(pdf=dst.as_posix(), question=t["question"], extra=extra)
            (out / "prompts" / f"{cond}_{t['id']}.md").write_text(p, "utf8")
        manifest.append(t["id"])
    (out / "manifest.json").write_text(json.dumps(manifest, indent=1), "utf8")
    print(f"{len(manifest)} tasks x 2 conditions -> {out / 'prompts'}")


def answer_line(text, key):
    m = re.findall(rf"^\s*{key}:\s*(.+?)\s*$", text, re.M)
    return m[-1] if m else ""


def score(a):
    tasks = {t["id"]: t for t in load_tasks(a.tasks_file)}
    runs = [json.loads(l) for l in Path(a.results).read_text("utf8").splitlines() if l.strip()]
    rows = {}
    for r in runs:
        t = tasks[r["task"]]
        ok = is_correct(t["score"], r["answer"])
        used = r.get("tools", "").lower()
        key = (r.get("model", "?"), r["cond"])
        g = rows.setdefault(key, {"n": 0, "ok": 0, "tokens": [], "sift": 0})
        g["n"] += 1
        g["ok"] += bool(ok)
        g["tokens"].append(r["tokens"])
        g["sift"] += "pdfsift" in used
    print("| Model | Cond | Answers | Correct | Median tokens | Mean tokens | Used pdfsift |")
    print("|---|---|---:|---:|---:|---:|---:|")
    for (model, cond), g in sorted(rows.items()):
        ts = sorted(g["tokens"])
        med = ts[len(ts) // 2] if len(ts) % 2 else (ts[len(ts) // 2 - 1] + ts[len(ts) // 2]) / 2
        print(f"| {model} | {cond} | {g['n']} | {g['ok']} ({100 * g['ok'] / g['n']:.0f}%) | "
              f"{med:,.0f} | {sum(ts) / len(ts):,.0f} | {g['sift']} |")


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("prepare")
    p.add_argument("--out", required=True)
    p.add_argument("--pdfsift", required=True)
    p.add_argument("--pdfium", required=True)
    p.add_argument("--tasks")
    p.add_argument("--tasks-file", help="task list (default tasks.json); e.g. tasks-round4.json")
    s = sub.add_parser("score")
    s.add_argument("--out", required=True)
    s.add_argument("results")
    s.add_argument("--tasks-file")
    a = ap.parse_args()
    prepare(a) if a.cmd == "prepare" else score(a)

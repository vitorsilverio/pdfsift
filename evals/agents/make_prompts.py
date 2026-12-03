"""Render the prompts for the Claude (shell) agents: one file per batch and condition.

Run from the repo root:
  python -I evals/agents/make_prompts.py --out evals/agents/batches \
      --pdfsift C:/.../pdfsift.exe --pdfium C:/.../pdfium.dll [--per-batch 5] [--seed 1]

Writes <out>/<cond>_b<k>.md (the text to give an agent) and <out>/manifest.json
(batch -> ordered task ids). Both conditions use the same batches (same tasks, same order).
"""
import argparse, json, random, re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
HERE = ROOT / "evals/agents"

FILTER_SHELL = ("You may pipe the output through `grep` (`-n`, `-i`, `-C N`), `head`, `tail`, `sed -n` or `wc -c` to read "
                "only part of it. This is allowed in both experimental conditions; `CMD:` should show the whole pipeline "
                "and the characters that reached you after the filter.\n")

def render(cond, items, tool_invocation, filter_note):
    tpl = (HERE / f"prompt_{cond}.md").read_text("utf8")
    m = re.search(r"<!-- task -->\n(.*?)<!-- /task -->\n", tpl, re.S)
    block = m.group(1)
    body = "\n".join(block.format(n=i + 1, pdf=pdf, question=q) for i, (pdf, q) in enumerate(items))
    return (tpl[:m.start()] + body + tpl[m.end():]).replace("{tool_invocation}", tool_invocation).replace("{filter_note}", filter_note)

if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True)
    ap.add_argument("--pdfsift", required=True, help="absolute path of pdfsift binary")
    ap.add_argument("--pdfium", required=True, help="absolute path of the PDFium library")
    ap.add_argument("--pdftotext", default="pdftotext", help="pdftotext 4.00 (absolute path if not first on PATH)")
    ap.add_argument("--per-batch", type=int, default=5)
    ap.add_argument("--seed", type=int, default=1)
    a = ap.parse_args()
    tasks = json.loads((HERE / "tasks.json").read_text("utf8"))
    random.Random(a.seed).shuffle(tasks)
    out = Path(a.out); out.mkdir(parents=True, exist_ok=True)
    inv = {"A": f"`PDFSIFT_PDFIUM={a.pdfium} {a.pdfsift} <arguments>` (the environment variable is required; use this exact form)",
           "B": f"`{a.pdftotext} <arguments>`"}
    manifest = {}
    for k in range(0, len(tasks), a.per_batch):
        chunk = tasks[k:k + a.per_batch]
        name = f"b{k // a.per_batch + 1}"
        manifest[name] = [t["id"] for t in chunk]
        for cond in "AB":
            items = [((ROOT / t["pdf"]).as_posix(), t["question"]) for t in chunk]
            (out / f"{cond}_{name}.md").write_text(render(cond, items, inv[cond], FILTER_SHELL), "utf8")
    (out / "manifest.json").write_text(json.dumps(manifest, indent=1), "utf8")
    print(f"{len(manifest)} batches -> {out}")

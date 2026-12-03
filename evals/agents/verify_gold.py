"""Check that each task's evidence string is really in the PDF text layer (and on the stated page).

Run from the repo root:  python -I evals/agents/verify_gold.py
Uses `pdftotext -enc UTF-8` only to check the kit; this is not a test of either tool.
"""
import json, re, subprocess, sys, unicodedata
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]

def norm(s):
    s = unicodedata.normalize("NFKD", s)
    s = "".join(c for c in s if not unicodedata.combining(c))
    return re.sub(r"\s+", " ", s).lower()

def pages(pdf):
    out = subprocess.run(["pdftotext", "-enc", "UTF-8", str(ROOT / pdf), "-"],
                         capture_output=True, check=True).stdout.decode("utf8", "replace")
    return [norm(p) for p in out.split("\f")]

bad = 0
cache = {}
for t in json.loads((ROOT / "evals/agents/tasks.json").read_text("utf8")):
    pdf = t["pdf"]
    if not (ROOT / pdf).exists():
        print("MISSING PDF", t["id"]); bad += 1; continue
    if pdf not in cache:
        cache[pdf] = pages(pdf)
    pp = cache[pdf]
    if len(pp) - (1 if pp and not pp[-1] else 0) != t["pages"]:
        print("PAGES differ", t["id"], len(pp), t["pages"]); bad += 1
    for ev in t["evidence"]:
        e = norm(ev)
        where = [i + 1 for i, p in enumerate(pp) if e in p]
        ok = bool(where) and ("evidence_page" not in t or t["evidence_page"] in where)
        if not ok:
            bad += 1
        print("ok " if ok else "BAD", t["id"], repr(ev), where, t.get("evidence_page", ""))
print("problems:", bad)
sys.exit(1 if bad else 0)

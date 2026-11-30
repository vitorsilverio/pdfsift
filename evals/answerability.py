#!/usr/bin/env python3
"""Answerability eval: can an agent find the answer, with its structure, in each tool's output?

For every question in questions.json and every PDF it applies to, the PDF is converted with
pdfsift, `pdftotext` and `pdftotext -layout`, and each output is classified:

  intact   the answer is on one line, with its structure: the table row's cells on that
           same line and in order, the list marker (`line_prefix`), the heading on a line of
           its own (`heading`), the `context` anchors before it (in the `within` lines before
           it, when given) and the `then` anchors after.
  split    the answer is in the text, but only when line breaks, line-end hyphens and spaces
           are ignored, or its structure is lost (row cells on other lines, out of order).
  missing  not even that.

No network, no LLM: it measures whether the answer is *there and readable in place*, the
precondition for an agent to answer from the output. Output size is reported in characters
and ~tokens (chars / 4, as `pdfsift info`).

Usage (from the repository root, with PDFium available to pdfsift):
  python evals/answerability.py [--pdfsift PATH] [--pdftotext PATH] [--out FILE]
"""

import argparse
import glob
import json
import os
import re
import shutil
import subprocess
import sys
import unicodedata

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BULLETS = ("-", "*", "+", "•", "◦", "▪", "–", "·")


def run(cmd):
    out = subprocess.run(cmd, capture_output=True, check=False)
    if out.returncode not in (0, 4):
        sys.exit(f"{cmd[0]} failed ({out.returncode}): {out.stderr.decode(errors='replace')}")
    return out.stdout.decode("utf-8", errors="replace").replace("\r\n", "\n")


def tools(pdfsift, pdftotext):
    t = {"pdfsift": lambda pdf: run([pdfsift, "-q", "--no-images", pdf])}
    if pdftotext:
        t["pdftotext"] = lambda pdf: run([pdftotext, "-enc", "UTF-8", pdf, "-"])
        t["pdftotext -layout"] = lambda pdf: run([pdftotext, "-layout", "-enc", "UTF-8", pdf, "-"])
    return t


def line_norm(s):
    s = unicodedata.normalize("NFC", s).replace("­", "")
    s = re.sub(r"\\([\\`*_{}\[\]()#+\-.!|<>~])", r"\1", s)  # Markdown escapes
    return re.sub(r"\s+", " ", s).strip()


def flat(s):
    """Text with line breaks, line-end hyphens and all whitespace removed."""
    s = unicodedata.normalize("NFKC", s).replace("­", "")
    s = re.sub(r"\\([\\`*_{}\[\]()#+\-.!|<>~])", r"\1", s)
    s = re.sub(r"-\s*\n\s*(?=[a-zà-ÿ])", "", s)
    return re.sub(r"\s+", "", s)


def in_order(haystack, needles):
    at = 0
    for n in needles:
        i = haystack.find(n, at)
        if i < 0:
            return False
        at = i + len(n)
    return True


def classify(q, text):
    """Returns (status, reason)."""
    lines = text.split("\n")
    answer = line_norm(q["answer"])
    reasons = []
    for i, raw in enumerate(lines):
        line = line_norm(raw)
        if answer not in line:
            continue
        bad = []
        if "row" in q and not in_order(line, [line_norm(c) for c in q["row"]]):
            bad.append("linha da tabela partida")
        if "line_prefix" in q:
            body = line.lstrip("| ")
            p = q["line_prefix"]
            ok = body.startswith(BULLETS) if p == "-" else body.startswith(p)
            if not ok:
                bad.append("sem marcador de lista")
        if q.get("heading"):
            h = re.sub(r"^#+\s*", "", line)
            h = re.sub(r"^\d+(\.\d+)*\.?\s+", "", h)
            if h != answer:
                bad.append("título não isolado")
        first = max(0, i - q["within"]) if "within" in q else 0
        head = raw[: raw.find(q["answer"])] if q["answer"] in raw else ""
        before = flat("\n".join(lines[first:i]) + "\n" + head)
        after = flat("\n".join(lines[i + 1 :]))
        if "context" in q and not in_order(before, [flat(c) for c in q["context"]]):
            bad.append("contexto antes ausente/fora de ordem")
        if "then" in q and not in_order(after, [flat(c) for c in q["then"]]):
            bad.append("contexto depois ausente/fora de ordem")
        if not bad:
            return "intact", ""
        reasons.append(", ".join(bad))
    if reasons:
        return "split", min(reasons, key=len)
    if flat(q["answer"]) in flat(text):
        return "split", "resposta partida entre linhas"
    return "missing", ""


def main():
    # The report has non-ASCII characters; Windows consoles default to cp1252.
    sys.stdout.reconfigure(encoding="utf-8")
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    exe = "pdfsift.exe" if os.name == "nt" else "pdfsift"
    ap.add_argument("--pdfsift", default=os.path.join(ROOT, "target", "release", exe))
    ap.add_argument("--pdftotext", default=shutil.which("pdftotext"))
    ap.add_argument("--out", help="write the Markdown report here instead of stdout")
    args = ap.parse_args()

    with open(os.path.join(ROOT, "evals", "questions.json"), encoding="utf-8") as f:
        questions = json.load(f)
    ts = tools(args.pdfsift, args.pdftotext)
    names = list(ts)
    cache = {}

    def output(tool, pdf):
        key = (tool, pdf)
        if key not in cache:
            cache[key] = ts[tool](os.path.join(ROOT, pdf))
        return cache[key]

    rows, totals = [], {n: {"intact": 0, "split": 0, "missing": 0} for n in names}
    for q in questions:
        pdfs = sorted(os.path.relpath(p, ROOT).replace(os.sep, "/") for p in glob.glob(os.path.join(ROOT, q["pdfs"])))
        if not pdfs:
            sys.exit(f"{q['id']}: no PDF matches {q['pdfs']}")
        for pdf in pdfs:
            cells = []
            for n in names:
                status, why = classify(q, output(n, pdf))
                totals[n][status] += 1
                cells.append(status + (f" ({why})" if why else ""))
            producer = os.path.splitext(os.path.basename(pdf))[0] if "/generated/" in pdf else "—"
            rows.append(f"| {q['id']} | {producer} | " + " | ".join(cells) + " |")

    out = ["## Respostas por pergunta e PDF", ""]
    out.append("| Pergunta | Produtor | " + " | ".join(names) + " |")
    out.append("|---|---|" + "---|" * len(names))
    out += rows
    n = len(rows)
    out += ["", f"## Resumo ({n} pares pergunta × PDF)", ""]
    out.append("| Ferramenta | intacta | partida | ausente |")
    out.append("|---|---:|---:|---:|")
    for t in names:
        c = totals[t]
        out.append(f"| {t} | {c['intact']} ({100 * c['intact'] // n}%) | {c['split']} | {c['missing']} |")

    pdfs = sorted({pdf for (_, pdf) in cache})
    out += ["", "## Tamanho da saída", "", "| PDF | " + " | ".join(f"{t} (chars)" for t in names) + " |"]
    out.append("|---|" + "---:|" * len(names))
    sums = {t: 0 for t in names}
    for pdf in pdfs:
        sizes = [len(cache[(t, pdf)]) for t in names]
        for t, s in zip(names, sizes):
            sums[t] += s
        out.append(f"| {pdf.removeprefix('tests/corpus/')} | " + " | ".join(str(s) for s in sizes) + " |")
    out.append("| **total** | " + " | ".join(f"**{sums[t]}** (≈{sums[t] // 4} tokens)" for t in names) + " |")
    report = "\n".join(out) + "\n"
    if args.out:
        with open(args.out, "w", encoding="utf-8", newline="\n") as f:
            f.write(report)
    else:
        sys.stdout.write(report)


if __name__ == "__main__":
    main()

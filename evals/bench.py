#!/usr/bin/env python3
"""Speed benchmark: pdfsift vs pdftotext, wall time per document.

For every PDF in the corpus (tests/corpus/generated/*/out/ and tests/corpus/third-party/;
tests/corpus/encrypted/ is always skipped) each tool runs --runs times (default 5), with its
output discarded:

  pdfsift <pdf> --no-images
  pdftotext <pdf> -

The reported time is the median wall time of the whole process (start-up, PDFium load,
extraction, output), which is what an agent waits for. No warm-up run: every run is timed,
the median absorbs an outlier. Pages come from `pdfsift info <pdf> --json`.

Single machine, no load control: read the ratios and the order of magnitude, not the
milliseconds, and do not compare runs made on different machines or under different load.

Usage (from any directory; relative paths are relative to the repository root):
  python -I evals/bench.py [PDF_OR_DIR ...] [--runs N] [--out FILE]
                           [--pdfsift PATH] [--pdftotext PATH]

PDFium must be reachable by pdfsift (PDFSIFT_PDFIUM or a pdfium.dll next to the binary).
"""

import argparse
import datetime
import glob
import json
import os
import platform
import shutil
import statistics
import subprocess
import sys
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CORPUS = os.path.join(ROOT, "tests", "corpus")
ENCRYPTED = os.path.join(CORPUS, "encrypted")
TIMEOUT = 300  # seconds per process; a hang is reported as an error, not waited on


def default_pdfsift():
    exe = "pdfsift.exe" if os.name == "nt" else "pdfsift"
    local = os.path.join(ROOT, "target", "release", exe)
    if os.path.exists(local):
        return local
    return shutil.which("pdfsift") or local


def is_encrypted(path):
    try:
        rel = os.path.relpath(os.path.abspath(path), ENCRYPTED)
    except ValueError:  # different drive
        return False
    return not rel.startswith("..") and not os.path.isabs(rel)


def discover(targets):
    found = []
    if not targets:
        found += glob.glob(os.path.join(CORPUS, "generated", "*", "out", "*.pdf"))
        found += glob.glob(os.path.join(CORPUS, "third-party", "**", "*.pdf"), recursive=True)
    for t in targets:
        p = t if os.path.isabs(t) else os.path.join(ROOT, t)
        if os.path.isdir(p):
            found += glob.glob(os.path.join(p, "**", "*.pdf"), recursive=True)
        elif os.path.isfile(p):
            found.append(p)
        else:
            sys.exit(f"not found: {t}")
    pdfs = sorted({os.path.normpath(os.path.abspath(p)) for p in found if not is_encrypted(p)})
    if not pdfs:
        sys.exit("no PDFs found")
    return pdfs


def first_line(cmd):
    r = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True, timeout=TIMEOUT)
    text = (r.stdout + r.stderr).strip().splitlines()
    return text[0].strip() if text else "unknown"


def cpu_name():
    if os.name == "nt":
        try:
            r = subprocess.run(["wmic", "cpu", "get", "name"], capture_output=True,
                               text=True, timeout=20)
            names = [ln.strip() for ln in r.stdout.splitlines()
                     if ln.strip() and ln.strip().lower() != "name"]
            if names:
                return names[0]
        except (OSError, subprocess.SubprocessError):
            pass
    return platform.processor() or "unknown"


def pages_of(pdfsift, pdf):
    r = subprocess.run([pdfsift, "info", pdf, "--json"], cwd=ROOT, capture_output=True,
                       timeout=TIMEOUT)
    if r.returncode != 0:
        raise RuntimeError(f"pdfsift info exit {r.returncode}: "
                           f"{r.stderr.decode('utf-8', 'replace').strip()[:200]}")
    return json.loads(r.stdout.decode("utf-8"))["pages"]


def timed_median(cmd, runs):
    times = []
    for _ in range(runs):
        t0 = time.perf_counter()
        r = subprocess.run(cmd, cwd=ROOT, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE,
                           timeout=TIMEOUT)
        times.append((time.perf_counter() - t0) * 1000.0)
        if r.returncode != 0:
            raise RuntimeError(f"{os.path.basename(cmd[0])} exit {r.returncode}: "
                               f"{r.stderr.decode('utf-8', 'replace').strip()[:200]}")
    return statistics.median(times)


def fmt_ms(x):
    return "-" if x is None else f"{x:,.0f}"


def fmt_per_page(x):
    return "-" if x is None else f"{x:,.1f}"


def fmt_ratio(x):
    return "-" if x is None else f"{x:.1f}x"


def divide(a, b):
    return a / b if b else None


def build_report(rows, errors, runs, pdfsift, pdftotext):
    lines = [
        "# pdfsift vs pdftotext: wall time per document",
        "",
        f"- Date: {datetime.date.today().isoformat()}",
        f"- Machine: {cpu_name()} ({platform.machine()}, {platform.system()} {platform.release()})",
        f"- Python: {platform.python_version()}",
        f"- pdfsift: {first_line([pdfsift, '--version'])}",
        f"- pdftotext: {first_line([pdftotext, '-v'])}",
        f"- Runs per tool and document: {runs} (median reported); documents: {len(rows)}",
        "- Ratio: pdfsift ms / pdftotext ms (how many times slower). "
        "Total row: sums of the columns; median row: median of each column over documents.",
        "",
        "| document | pages | pdfsift ms | pdftotext ms | pdfsift ms/page | ratio |",
        "|---|--:|--:|--:|--:|--:|",
    ]
    for name, pages, ps, pt in rows:
        lines.append(f"| {name} | {pages} | {fmt_ms(ps)} | {fmt_ms(pt)} | "
                     f"{fmt_per_page(divide(ps, pages))} | {fmt_ratio(divide(ps, pt))} |")
    if rows:
        tot_pages = sum(r[1] for r in rows)
        tot_ps = sum(r[2] for r in rows)
        tot_pt = sum(r[3] for r in rows)
        med_pages = statistics.median(r[1] for r in rows)
        med_ps = statistics.median(r[2] for r in rows)
        med_pt = statistics.median(r[3] for r in rows)
        med_pp = statistics.median(r[2] / r[1] for r in rows if r[1])
        med_ratio = statistics.median(r[2] / r[3] for r in rows if r[3])
        lines.append(f"| **total** ({len(rows)} documents) | {tot_pages} | {fmt_ms(tot_ps)} | "
                     f"{fmt_ms(tot_pt)} | {fmt_per_page(divide(tot_ps, tot_pages))} | "
                     f"{fmt_ratio(divide(tot_ps, tot_pt))} |")
        lines.append(f"| **median** per document | {med_pages:g} | {fmt_ms(med_ps)} | "
                     f"{fmt_ms(med_pt)} | {fmt_per_page(med_pp)} | {fmt_ratio(med_ratio)} |")
    if errors:
        lines += ["", "## Errors (excluded from the table)", ""]
        lines += [f"- {e}" for e in errors]
    return "\n".join(lines) + "\n"


def main():
    parser = argparse.ArgumentParser(description="pdfsift vs pdftotext speed benchmark.")
    parser.add_argument("targets", nargs="*", help="PDFs or folders (relative to the repo root); "
                                                   "default: the whole corpus minus encrypted/")
    parser.add_argument("--runs", type=int, default=5, help="runs per tool and document")
    parser.add_argument("--out", metavar="FILE", help="also write the report to FILE")
    parser.add_argument("--pdfsift", default=default_pdfsift(), help="pdfsift binary")
    parser.add_argument("--pdftotext", default=shutil.which("pdftotext") or "pdftotext",
                        help="pdftotext binary")
    args = parser.parse_args()
    if args.runs < 1:
        parser.error("--runs must be at least 1")
    if not shutil.which(args.pdftotext) and not os.path.exists(args.pdftotext):
        sys.exit("pdftotext not found on PATH (install poppler-utils or pass --pdftotext)")

    pdfs = discover(args.targets)
    rows, errors = [], []
    for i, pdf in enumerate(pdfs, 1):
        name = os.path.relpath(pdf, ROOT).replace(os.sep, "/")
        print(f"[{i}/{len(pdfs)}] {name}", file=sys.stderr)
        try:
            pages = pages_of(args.pdfsift, pdf)
            ps = timed_median([args.pdfsift, pdf, "--no-images"], args.runs)
            pt = timed_median([args.pdftotext, pdf, "-"], args.runs)
            rows.append((name, pages, ps, pt))
        except (RuntimeError, OSError, subprocess.SubprocessError, ValueError, KeyError) as e:
            errors.append(f"{name}: {e}")

    report = build_report(rows, errors, args.runs, args.pdfsift, args.pdftotext)
    sys.stdout.reconfigure(encoding="utf-8") if hasattr(sys.stdout, "reconfigure") else None
    sys.stdout.write(report)
    if args.out:
        with open(args.out, "w", encoding="utf-8", newline="\n") as f:
            f.write(report)
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())

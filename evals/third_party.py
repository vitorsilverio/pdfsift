#!/usr/bin/env python3
"""Third-party corpus eval: pdfsift vs `pdftotext` against a small hand-written ground truth.

For every check file in evals/third_party/*.json the PDF is converted with pdfsift,
`pdftotext` and `pdftotext -layout`, and these objective metrics are computed:

  paragraphs   whole paragraphs. A check gives the `start` and the `end` of a paragraph (a
               few words each). It is *intact* when one block of the output (blank-line
               separated, line breaks joined with a space, Markdown emphasis and list
               markers stripped) starts with `start` and ends with `end`; *partial* when both
               ends are in the text but not as one block (split, merged with a neighbour,
               out of order); *missing* otherwise. Line-end hyphens are NOT repaired.
  headings     heading texts. pdfsift: a Markdown `#` line with that text. pdftotext: a line
               of its own with that text. Also counts
               the *false headings* pdfsift emits (a `#` line of more than 100 characters, or
               a long one ending in a period).
  rows         table rows: the cells appear in order on one line (pdfsift: in one `|` row).
  hyphens      first halves of words the PDF breaks at a line end (`hyphenated`: "thou-" for
               "thou-sands"): how many occurrences are still followed by a space or line break
               in the output, that is, line-end hyphens left.
  compound     real hyphens of compound words broken at a line end in the PDF (`compound`):
               how many are lost (the hyphen was dropped as if it were a typesetter hyphen).
  leaders      dot leaders (`. . . . . .`, or as `| . | . |` cells) left in the output.
  furniture    running header/footer strings (`furniture`): total occurrences left in the
               output (the document has N pages; 0 or 1 is ideal, N means nothing was removed).
  size         characters of the output (about chars / 4 tokens).

No network, no LLM. The ground truth is deliberately small: a handful of items per
document, written by hand from the rendered PDF (see the `note` in each check file).

Usage (repository root, PDFium visible to pdfsift):
  python evals/third_party.py [--pdfsift PATH] [--pdftotext PATH] [--out FILE] [--details]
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
TOOLS = ["pdfsift", "pdftotext", "pdftotext -layout"]


def run(cmd):
    out = subprocess.run(cmd, capture_output=True, check=False)
    if out.returncode not in (0, 4):
        sys.exit(f"{cmd[0]} failed ({out.returncode}): {out.stderr.decode(errors='replace')[:300]}")
    return out.stdout.decode("utf-8", errors="replace").replace("\r\n", "\n")


def convert(args):
    t = {"pdfsift": lambda pdf: run([args.pdfsift, "-q", "--no-images", pdf])}
    if args.pdftotext:
        t["pdftotext"] = lambda pdf: run([args.pdftotext, "-enc", "UTF-8", pdf, "-"])
        t["pdftotext -layout"] = lambda pdf: run([args.pdftotext, "-layout", "-enc", "UTF-8", pdf, "-"])
    return t


def norm(s):
    """NFKC, no soft hyphens, Markdown escapes and emphasis removed, whitespace collapsed."""
    s = unicodedata.normalize("NFKC", s).replace("­", "")
    s = re.sub(r"\\([\\`*_{}\[\]()#+\-.!|<>~$])", r"\1", s)
    s = s.replace("*", "")  # emphasis markers (and literal asterisks: applied on both sides)
    s = s.replace("’", "'").replace("‘", "'").replace("“", '"').replace("”", '"')
    return re.sub(r"\s+", " ", s).strip()


def norm_plain(s):
    """Same without removing underscores/asterisks (for literal strings in the PDF)."""
    s = unicodedata.normalize("NFKC", s).replace("­", "")
    s = s.replace("’", "'").replace("‘", "'").replace("“", '"').replace("”", '"')
    return re.sub(r"\s+", " ", s).strip()


def flat(s):
    return re.sub(r"\s+", "", norm(s)).lower()


BULLET = re.compile(r"^(?:[-*+•◦▪–·●○■]|\d+[.)])\s+")


def blocks(text, markdown):
    out, cur = [], []
    for raw in text.replace("\f", "\n").split("\n"):
        line = raw.strip()
        if markdown and line.startswith("<!--"):
            continue
        if not line:
            if cur:
                out.append(cur)
            cur = []
            continue
        if markdown and cur and BULLET.match(line):
            out.append(cur)
            cur = []
        cur.append(line)
    if cur:
        out.append(cur)
    res = []
    for b in out:
        t = norm(" ".join(b))
        t = re.sub(r"^#+\s+", "", t)
        res.append(BULLET.sub("", t))
    return res


def check_paragraphs(text, items, markdown):
    bl = blocks(text, markdown)
    if not markdown:
        # Xpdf separates paragraphs by a line break only, so a single line also counts as a block.
        bl = bl + [norm(l) for l in text.replace("\f", "\n").split("\n") if l.strip()]
    fl = flat(text)
    got, bad = {"intact": 0, "partial": 0, "missing": 0}, []
    for p in items:
        s, e = norm(p["start"]), norm(p["end"])
        if any(b.startswith(s) and b.endswith(e) for b in bl):
            got["intact"] += 1
            continue
        fs, fe = flat(p["start"]), flat(p["end"])
        i = fl.find(fs)
        if i >= 0 and fl.find(fe, i) >= 0:
            got["partial"] += 1
            bad.append(f"partial: {p['start'][:50]}")
        else:
            got["missing"] += 1
            bad.append(f"missing: {p['start'][:50]}")
    return got, bad


def check_headings(text, items, markdown):
    lines = [l.strip() for l in text.replace("\f", "\n").split("\n")]
    found, bad = 0, []
    for h in items:
        want = norm_plain(h)
        ok = False
        for i, l in enumerate(lines):
            if markdown:
                m = re.match(r"^#{1,6}\s+(.*)$", l)
                if m and norm(m.group(1)) == norm(h):
                    ok = True
                    break
            else:
                if norm_plain(l) == want:
                    ok = True
                    break
        found += ok
        if not ok:
            bad.append(h)
    false = 0
    if markdown:
        for l in lines:
            m = re.match(r"^#{1,6}\s+(.*)$", l)
            if m and (len(m.group(1)) > 100 or (len(m.group(1)) > 60 and m.group(1).endswith("."))):
                false += 1
    return found, false, bad


def check_rows(text, rows):
    lines = [norm(l) for l in text.replace("\f", "\n").split("\n")]
    found, bad = 0, []
    for cells in rows:
        want = [norm(c) for c in cells]
        ok = False
        for l in lines:
            at = 0
            for c in want:
                i = l.find(c, at)
                if i < 0:
                    break
                at = i + len(c)
            else:
                ok = True
                break
        found += ok
        if not ok:
            bad.append(" | ".join(cells)[:70])
    return found, bad


def check_compound(text, words):
    """Real hyphens that must survive (compound words broken at a line end in the PDF)."""
    t = norm(text)
    lost = [w for w in words if norm(w).lower() not in t.lower()]
    return len(lost), lost


LEADER = re.compile(r"(?:\.\s*\|?\s*){6,}")


def check_hyphens(text, fragments):
    """Occurrences of the first half of a word the PDF breaks at a line end (`thou-`) that is
    still followed by a space or a line break in the output: line-end hyphens left."""
    t = unicodedata.normalize("NFKC", text).replace("­", "")
    found = []
    for f in fragments:
        found += [f] * len(re.findall(r"(?<![\w-])" + re.escape(f) + r"(?=\s|$)", t, re.I))
    return len(found), found


def count_furniture(text, strings):
    t = norm_plain(text)
    return sum(t.count(norm_plain(s)) for s in strings)


def evaluate(check, outputs):
    res = {}
    for tool, text in outputs.items():
        md = tool == "pdfsift"
        r = {"chars": len(text)}
        r["par"], r["par_bad"] = check_paragraphs(text, check.get("paragraphs", []), md)
        r["head"], r["false_head"], r["head_bad"] = check_headings(text, check.get("headings", []), md)
        r["rows"], r["rows_bad"] = check_rows(text, check.get("rows", []))
        r["hyph"], r["hyph_bad"] = check_hyphens(text, check.get("hyphenated", []))
        r["comp"], r["comp_bad"] = check_compound(text, check.get("compound", []))
        r["furn"] = count_furniture(text, check.get("furniture", []))
        r["leaders"] = len(LEADER.findall(text))
        res[tool] = r
    return res


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    exe = "pdfsift.exe" if os.name == "nt" else "pdfsift"
    ap.add_argument("--pdfsift", default=os.path.join(ROOT, "target", "release", exe))
    ap.add_argument("--pdftotext", default=shutil.which("pdftotext"))
    ap.add_argument("--out", help="write the Markdown report here instead of stdout")
    ap.add_argument("--details", action="store_true", help="list every failed check of every tool")
    ap.add_argument("--only", help="substring of the check file name")
    args = ap.parse_args()

    files = sorted(glob.glob(os.path.join(ROOT, "evals", "third_party", "*.json")))
    if args.only:
        files = [f for f in files if args.only in f]
    tools = convert(args)
    names = list(tools)
    docs = []
    for f in files:
        with open(f, encoding="utf-8") as fh:
            c = json.load(fh)
        pdf = os.path.join(ROOT, c["pdf"])
        outs = {n: tools[n](pdf) for n in names}
        docs.append((os.path.splitext(os.path.basename(f))[0], c, evaluate(c, outs)))

    def cell(c, key, fmt):
        return " / ".join(fmt(r[key], c) for r in (res[n] for n in names))

    out = ["## Resultados por documento", "", "Cada célula: " + " / ".join(names) + ". Mais é melhor em parágrafos, títulos e linhas; menos é melhor em hífens, títulos falsos, cabeçalhos/rodapés e tamanho.", ""]
    hdr = ["Documento", "Pág.", "Parágrafos inteiros", "Títulos achados", "Linhas de tabela", "Hífens deixados / reais perdidos", "Cabeçalho/rodapé deixado", "Pontilhados", "Caracteres"]
    out.append("| " + " | ".join(hdr) + " |")
    out.append("|" + "---|" * len(hdr))
    tot = {n: {"par": 0, "par_n": 0, "head": 0, "head_n": 0, "rows": 0, "rows_n": 0, "hyph": 0, "hyph_n": 0, "comp": 0, "comp_n": 0, "leaders": 0, "furn": 0, "chars": 0, "false": 0} for n in names}
    for name, c, res in docs:
        npar, nhead, nrows, nhyph, ncomp = (len(c.get(k, [])) for k in ("paragraphs", "headings", "rows", "hyphenated", "compound"))
        row = [f"`{name}`", str(c.get("pages", "")), 
               " / ".join(f"{res[n]['par']['intact']}/{npar}" for n in names) if npar else "—",
               " / ".join(f"{res[n]['head']}/{nhead}" + (f" (+{res[n]['false_head']} falsos)" if n == "pdfsift" and res[n]["false_head"] else "") for n in names) if nhead else "—",
               " / ".join(f"{res[n]['rows']}/{nrows}" for n in names) if nrows else "—",
               (" / ".join(str(res[n]['hyph']) for n in names) if nhyph else "—") + " ; " + (" / ".join(f"{res[n]['comp']}/{ncomp}" for n in names) if ncomp else "—"),
               " / ".join(str(res[n]["furn"]) for n in names) if c.get("furniture") else "—",
               " / ".join(str(res[n]["leaders"]) for n in names),
               " / ".join(str(res[n]["chars"]) for n in names)]
        out.append("| " + " | ".join(row) + " |")
        for n in names:
            t = tot[n]
            t["par"] += res[n]["par"]["intact"]; t["par_n"] += npar
            t["head"] += res[n]["head"]; t["head_n"] += nhead; t["false"] += res[n]["false_head"]
            t["rows"] += res[n]["rows"]; t["rows_n"] += nrows
            t["hyph"] += res[n]["hyph"]; t["hyph_n"] += nhyph
            t["comp"] += res[n]["comp"]; t["comp_n"] += ncomp; t["leaders"] += res[n]["leaders"]
            t["furn"] += res[n]["furn"]; t["chars"] += res[n]["chars"]

    out += ["", "## Total", "", "| Ferramenta | Parágrafos inteiros | Títulos achados | Linhas de tabela | Hífens deixados | Hífens reais perdidos | Cabeçalho/rodapé deixado (ocorrências) | Pontilhados | Caracteres |", "|---|---:|---:|---:|---:|---:|---:|---:|---:|"]
    for n in names:
        t = tot[n]
        h = f"{t['head']}/{t['head_n']}" + (f" (+{t['false']} falsos)" if n == "pdfsift" else "")
        out.append(f"| {n} | {t['par']}/{t['par_n']} | {h} | {t['rows']}/{t['rows_n']} | {t['hyph']} | {t['comp']}/{t['comp_n']} | {t['furn']} | {t['leaders']} | {t['chars']} (≈{t['chars'] // 4} tokens) |")

    if args.details:
        out += ["", "## Falhas por documento", ""]
        for name, c, res in docs:
            out.append(f"### {name}")
            for n in names:
                r = res[n]
                bad = r["par_bad"] + [f"heading: {h}" for h in r["head_bad"]] + [f"row: {x}" for x in r["rows_bad"]] + [f"hyphen: {w}" for w in r["hyph_bad"]] + [f"compound lost: {w}" for w in r["comp_bad"]]
                out.append(f"- **{n}** ({len(bad)}): " + ("; ".join(bad) if bad else "nenhuma"))
            out.append("")
    report = "\n".join(out) + "\n"
    if args.out:
        with open(args.out, "w", encoding="utf-8", newline="\n") as fh:
            fh.write(report)
    else:
        sys.stdout.write(report)


if __name__ == "__main__":
    main()

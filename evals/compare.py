#!/usr/bin/env python3
"""Deterministic pdfsift vs pdftotext comparison on the agent tasks (no LLM).

For every task in evals/agents/tasks.json (read dynamically) the PDF is converted with
  pdfsift -q --no-images, pdftotext -enc UTF-8, pdftotext -layout -enc UTF-8
and each output is measured:

  recall     the needle (the gold text, or the heading text for page-number tasks) is in the
             output, ignoring whitespace, case, Unicode form, Markdown escapes, line-end
             hyphens and thousands separators ("flat" match).
  grep       what an agent sees with `grep -i -n KW` and `grep -i -n -C2 KW` for 1-3 keywords
             derived from the QUESTION (never from the gold): characters returned, and whether
             the needle is inside the returned lines (the structure-in-context test: the
             needle shares a line, or a contiguous returned block, with the keyword).
  size       characters of the whole output, and line-length statistics.

Keywords: the task's optional `grep` field (list of strings) wins; otherwise a fixed rule
(see keywords()). Grep is simulated in Python with GNU grep's output format, so the numbers
are reproducible without a shell.

Usage (repository root, PDFium available to pdfsift):
  python evals/compare.py [--pdfsift P] [--pdftotext P] [--tasks FILE] [--causes FILE] [--out FILE]
"""

import argparse
import json
import os
import re
import shutil
import statistics
import subprocess
import sys
import unicodedata

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TOOLS = ["pdfsift", "pdftotext", "pdftotext -layout"]
RATIO = 1.5  # pdftotext "wins" a grep cost when pdfsift costs more than RATIO x

STOP = set("""
about above according after against also among and are because before being between both
can could did does each from give given has have how into its list listed many more most not
number numbered one only other over page pages paper per printed question said says second
section shall should slide slides statement table than that the their them then there these
they this those three through under used value what when where which while who whose will
with without would year years your which found first third fourth fifth sixth counting
beginning begin begins title titled named reaches obtain obtains dewey describes several
""".split())


def run(cmd):
    out = subprocess.run(cmd, capture_output=True, check=False)
    if out.returncode not in (0, 4):
        sys.exit(f"{cmd[0]} failed ({out.returncode}): {out.stderr.decode(errors='replace')}")
    return out.stdout.decode("utf-8", errors="replace").replace("\r\n", "\n")


def convert(tool, pdf, exes):
    if tool == "pdfsift":
        return run([exes["pdfsift"], "-q", "--no-images", pdf])
    flags = ["-layout"] if tool.endswith("-layout") else []
    return run([exes["pdftotext"], *flags, "-enc", "UTF-8", pdf, "-"])


# ---- normalisation ---------------------------------------------------------------------

def base(s):
    s = unicodedata.normalize("NFKC", s).replace("\u00ad", "").replace("\f", "\n")
    s = re.sub(r"\\([\\`*_{}\[\]()#+\-.!|<>~])", r"\1", s)  # Markdown escapes
    s = "".join(c for c in unicodedata.normalize("NFD", s) if unicodedata.category(c) != "Mn")
    return s.casefold()


THOUSANDS = re.compile(r"(?<=\d)[,.\u202f\u00a0 ](?=\d{3}(?!\d))")


def flat(s):
    s = base(s)
    s = re.sub(r"-\s*\n\s*(?=[a-zà-ÿ])", "", s)  # line-end hyphen
    s = re.sub(r"\s+", "", s)
    return s


def flat_num(s):
    return THOUSANDS.sub("", flat(s))


def contains(hay, needles):
    fh, nh = flat(hay), flat_num(hay)
    return all(flat(n) in fh or flat_num(n) in nh for n in needles)


# ---- keywords --------------------------------------------------------------------------

def needles_of(task):
    """Texts that must ALL be present for the answer to count as there (the same criteria
    as agents/score.py: `contains` -> its `all` list; page-number tasks -> the heading text;
    otherwise the gold string). Matching is accent- and case-insensitive."""
    if task.get("tests") == "heading-page":
        return [task["evidence"][0]]
    if task["score"]["type"] == "contains":
        return list(task["score"]["all"])
    return [str(task["gold"])]


OVERRIDES = {}


def keywords(task, probe):
    """1-3 grep keywords from the question. `probe` is the raw pdftotext output (neutral
    reference) used only to drop words that never occur and to prefer the rarest ones.

    Candidates, in priority classes: quoted phrases; identifiers with a digit (A-4a, 2.2, 1996,
    I); capitalised words; other words of 6+ letters. Within a class: rarest first (count in
    probe >= 1), then order of appearance. Words of the gold are excluded (the agent does not
    know it)."""
    if task.get("grep"):
        return list(task["grep"])
    if task["id"] in OVERRIDES:
        return list(OVERRIDES[task["id"]])
    q = task["question"]
    gold = base(" ".join(needles_of(task)))
    low = unicodedata.normalize("NFC", probe).casefold()  # grep is not accent-insensitive
    cands = []  # (class, text)
    for m in re.finditer(r"'([^']{3,40})'", q):
        cands.append((0, m.group(1)))
    for m in re.finditer(r"\b[A-Za-z]*\d[\w.\-]*\b", q):
        t = m.group(0).rstrip(".")
        if len(t) >= 2 and not t.isdigit() or t.isdigit() and len(t) >= 2:
            cands.append((1, t))
    words = re.findall(r"[A-Za-zÀ-ÿ][A-Za-zÀ-ÿ\-]+", q)
    for i, w in enumerate(words):
        if w.lower() in STOP:
            continue
        if w[0].isupper() and i > 0:
            cands.append((2, w))
        elif len(w) >= 6:
            cands.append((3, w))
    seen, scored = set(), []
    for pos, (cls, t) in enumerate(cands):
        k = unicodedata.normalize("NFC", t).casefold()
        if k in seen or base(t) in gold or gold in base(t):
            continue
        seen.add(k)
        c = low.count(k)
        if c:
            scored.append((cls, c, pos, t))
    scored.sort(key=lambda x: (x[0], x[1], x[2]))
    return [t for *_, t in scored[:3]]


# ---- grep simulation -------------------------------------------------------------------

def grep(lines, kw, ctx):
    """GNU `grep -i -n [-C ctx] kw`. Returns (text, [contiguous blocks of line texts])."""
    pat = re.compile(re.escape(kw), re.I)
    hit = [i for i, l in enumerate(lines) if pat.search(l)]
    keep = set()
    for i in hit:
        keep.update(range(max(0, i - ctx), min(len(lines), i + ctx + 1)))
    out, blocks, last, cur = [], [], None, []
    hs = set(hit)
    for i in sorted(keep):
        if last is not None and i != last + 1:
            if ctx:
                out.append("--\n")
            blocks.append(cur)
            cur = []
        out.append(f"{i + 1}{':' if i in hs else '-'}{lines[i]}\n")
        cur.append(lines[i])
        last = i
    if cur:
        blocks.append(cur)
    return "".join(out), blocks


def in_blocks(blocks, needle):
    return any(contains("\n".join(b), needle) for b in blocks)


def measure_grep(text, kws, needle, ctx):
    lines = text.split("\n")
    per = []
    for kw in kws:
        out, blocks = grep(lines, kw, ctx)
        per.append({"kw": kw, "chars": len(out), "hit": in_blocks(blocks, needle),
                    "lines": sum(len(b) for b in blocks)})
    hits = [p for p in per if p["hit"]]
    best = min(hits, key=lambda p: p["chars"]) if hits else None
    return {"per": per, "best": best["chars"] if best else None,
            "best_kw": best["kw"] if best else None, "total": sum(p["chars"] for p in per)}


def linestats(text):
    ls = [len(l) for l in text.split("\n") if l.strip()]
    if not ls:
        return {"mean": 0, "p95": 0, "max": 0}
    ls.sort()
    return {"mean": round(statistics.mean(ls)), "p95": ls[int(0.95 * (len(ls) - 1))], "max": ls[-1]}


# ---- main ------------------------------------------------------------------------------

def ratio(a, b):
    if a is None or b is None:
        return None
    return a / max(b, 1)


def fmt(n):
    return "-" if n is None else f"{n:,}".replace(",", " ")


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    exe = "pdfsift.exe" if os.name == "nt" else "pdfsift"
    ap.add_argument("--pdfsift", default=os.path.join(ROOT, "target", "release", exe))
    ap.add_argument("--pdftotext", default=shutil.which("pdftotext"))
    ap.add_argument("--tasks", default=os.path.join(ROOT, "evals", "agents", "tasks.json"))
    ap.add_argument("--causes", default=os.path.join(ROOT, "evals", "compare-causes.json"),
                    help="optional {task_id: 'cause'} written after reading the outputs")
    ap.add_argument("--grep", default=os.path.join(ROOT, "evals", "compare-grep.json"),
                    help="optional {task_id: [keywords]} (the task's own `grep` field wins)")
    ap.add_argument("--out", help="write the Markdown report here instead of stdout")
    args = ap.parse_args()
    if not args.pdftotext:
        sys.exit("pdftotext not found on PATH (use --pdftotext)")
    global OVERRIDES
    if os.path.exists(args.grep):
        with open(args.grep, encoding="utf-8") as f:
            OVERRIDES = json.load(f)
    exes = {"pdfsift": args.pdfsift, "pdftotext": args.pdftotext}
    with open(args.tasks, encoding="utf-8") as f:
        tasks = json.load(f)
    causes = {}
    if os.path.exists(args.causes):
        with open(args.causes, encoding="utf-8") as f:
            causes = json.load(f)

    cache = {}
    def output(tool, pdf):
        if (tool, pdf) not in cache:
            cache[(tool, pdf)] = convert(tool, os.path.join(ROOT, pdf), exes)
        return cache[(tool, pdf)]

    res = []
    for t in tasks:
        needle = needles_of(t)
        kws = keywords(t, output("pdftotext", t["pdf"]))
        r = {"task": t, "needle": needle, "kws": kws, "tool": {}}
        for tool in TOOLS:
            text = output(tool, t["pdf"])
            r["tool"][tool] = {
                "size": len(text), "recall": contains(text, needle),
                "g0": measure_grep(text, kws, needle, 0), "g2": measure_grep(text, kws, needle, 2),
                "lines": linestats(text)}
        res.append(r)

    L = []
    L.append("# pdfsift vs pdftotext: comparação determinística por tarefa\n")
    L.append(f"Gerado por `evals/compare.py` ({len(res)} tarefas de `evals/agents/tasks.json`). "
             "Sem LLM. `grep` simulado com o formato do GNU grep (`-i -n`, e `-C2`); custo = "
             "caracteres devolvidos; \"acerto\" = o gabarito (ou o título, nas tarefas de número "
             "de página) está dentro das linhas devolvidas, no mesmo bloco contíguo da palavra-chave. "
             "Custo da tarefa = menor custo entre as palavras-chave que acertam.\n")

    # aggregate
    L.append("## Agregado\n")
    L.append("| Medida | pdfsift | pdftotext | pdftotext -layout |\n|---|---:|---:|---:|")
    def agg(name, f):
        L.append(f"| {name} | " + " | ".join(f(tool) for tool in TOOLS) + " |")
    n = len(res)
    agg("Recall (gabarito no texto)", lambda k: f"{sum(r['tool'][k]['recall'] for r in res)}/{n}")
    agg("Acerto `grep -n` (gabarito nas linhas)", lambda k: f"{sum(r['tool'][k]['g0']['best'] is not None for r in res)}/{n}")
    agg("Acerto `grep -n -C2`", lambda k: f"{sum(r['tool'][k]['g2']['best'] is not None for r in res)}/{n}")
    def med(k, g):
        v = [r['tool'][k][g]['best'] for r in res if r['tool'][k][g]['best'] is not None]
        return f"{int(statistics.median(v))}" if v else "-"
    def mean(k, g):
        v = [r['tool'][k][g]['best'] for r in res if r['tool'][k][g]['best'] is not None]
        return f"{int(statistics.mean(v))}" if v else "-"
    agg("Custo `grep -n`: mediana (só acertos)", lambda k: med(k, "g0"))
    agg("Custo `grep -n`: média (só acertos)", lambda k: mean(k, "g0"))
    agg("Custo `grep -n -C2`: mediana (só acertos)", lambda k: med(k, "g2"))
    agg("Custo `grep -n -C2`: média (só acertos)", lambda k: mean(k, "g2"))
    # paired: tasks where all three hit
    def paired(g):
        ok = [r for r in res if all(r['tool'][k][g]['best'] is not None for k in TOOLS)]
        return ok
    for g, nm in (("g0", "`grep -n`"), ("g2", "`grep -n -C2`")):
        ok = paired(g)
        agg(f"Custo {nm}: soma nas {len(ok)} tarefas em que os três acertam",
            lambda k, ok=ok, g=g: fmt(sum(r['tool'][k][g]['best'] for r in ok)))
    agg("Tamanho total da saída: mediana (caracteres)", lambda k: fmt(int(statistics.median(r['tool'][k]['size'] for r in res))))
    # size per distinct pdf
    pdfs = sorted({r['task']['pdf'] for r in res})
    agg(f"Tamanho total, soma dos {len(pdfs)} PDFs distintos", lambda k: fmt(sum(len(output(k, p)) for p in pdfs)))
    agg("Linha: média (das médias por PDF, caracteres)",
        lambda k: str(int(statistics.mean(linestats(output(k, p))['mean'] for p in pdfs))))
    agg("Linha: maior (máximo entre PDFs)", lambda k: fmt(max(linestats(output(k, p))['max'] for p in pdfs)))
    L.append("")

    # per task
    L.append("## Por tarefa\n")
    L.append("Custos em caracteres; `X` = o gabarito não aparece nas linhas devolvidas (nenhuma palavra-chave acerta). "
             "R = recall (gabarito no texto, sem contar quebras de linha).\n")
    L.append("| Tarefa | Palavras-chave | R (ps/pt/pl) | grep -n ps | pt | pl | -C2 ps | pt | pl | Tam. ps | pt | pl |")
    L.append("|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
    for r in res:
        T = r["tool"]
        rec = "/".join("S" if T[k]["recall"] else "N" for k in TOOLS)
        cells = []
        for g in ("g0", "g2"):
            for k in TOOLS:
                b = T[k][g]["best"]
                cells.append("X" if b is None else fmt(b))
        L.append(f"| {r['task']['id']} | {', '.join(r['kws'])} | {rec} | " + " | ".join(cells) + " | "
                 + " | ".join(fmt(T[k]['size']) for k in TOOLS) + " |")
    L.append("")

    # wins
    L.append("## Onde o pdftotext ganha\n")
    L.append(f"Critérios: (a) recall: só o pdftotext (qualquer variante) tem o gabarito no texto; (b) acerto no grep: só o pdftotext "
             f"devolve o gabarito nas linhas; (c) custo: o pdfsift custa mais de {RATIO}x o menor custo do pdftotext "
             "(`-n` ou `-C2`) com os dois acertando. `Δ` = diferença em caracteres.\n")
    L.append("| Tarefa | Critério | pdfsift | melhor pdftotext | razão | Δ | Causa |")
    L.append("|---|---|---:|---:|---:|---:|---|")
    wins, losses = [], []
    for r in res:
        T = r["tool"]; ps = T["pdfsift"]; tid = r["task"]["id"]
        cause = causes.get(tid, "(a classificar)")
        pts = [T["pdftotext"], T["pdftotext -layout"]]
        found = False
        if not ps["recall"] and any(x["recall"] for x in pts):
            L.append(f"| {tid} | recall | ausente | presente | - | - | {cause} |"); found = True
        for g, nm in (("g0", "grep -n"), ("g2", "grep -n -C2")):
            pb = [x[g]["best"] for x in pts if x[g]["best"] is not None]
            if ps[g]["best"] is None and pb:
                L.append(f"| {tid} | acerto {nm} | X | {fmt(min(pb))} | - | - | {cause} |"); found = True
            elif ps[g]["best"] is not None and pb and ratio(ps[g]["best"], min(pb)) > RATIO:
                m = min(pb)
                L.append(f"| {tid} | custo {nm} | {fmt(ps[g]['best'])} | {fmt(m)} | {ps[g]['best']/max(m,1):.1f}x | {fmt(ps[g]['best']-m)} | {cause} |"); found = True
        (wins if found else losses).append(r)
    L.append("")
    L.append(f"Tarefas em que o pdftotext ganha em algum critério: {len(wins)}/{n}.\n")
    byc = {}
    for r in wins:
        T = r["tool"]; ps = T["pdfsift"]; pts = [T["pdftotext"], T["pdftotext -layout"]]
        c = causes.get(r["task"]["id"], "(a classificar)")
        d = byc.setdefault(c, {"tasks": set(), "delta": 0})
        d["tasks"].add(r["task"]["id"])
        for g in ("g0", "g2"):
            pb = [x[g]["best"] for x in pts if x[g]["best"] is not None]
            if ps[g]["best"] is not None and pb and ratio(ps[g]["best"], min(pb)) > RATIO:
                d["delta"] += ps[g]["best"] - min(pb)
    L.append("### Causas ordenadas pelo excesso de custo (soma de Δ em `-n` e `-C2`; perdas de acerto não entram)\n")
    L.append("| Causa | Tarefas | Δ caracteres |")
    L.append("|---|---:|---:|")
    for c, d in sorted(byc.items(), key=lambda kv: -kv[1]["delta"]):
        L.append(f"| {c} | {len(d['tasks'])} | {fmt(d['delta'])} |")
    L.append("")

    # pdfsift wins
    L.append("## Onde o pdfsift ganha\n")
    L.append("| Tarefa | Critério | pdfsift | melhor pdftotext | razão |")
    L.append("|---|---|---:|---:|---:|")
    cnt = 0
    for r in res:
        T = r["tool"]; ps = T["pdfsift"]; pts = [T["pdftotext"], T["pdftotext -layout"]]; tid = r["task"]["id"]
        if ps["recall"] and not any(x["recall"] for x in pts):
            L.append(f"| {tid} | recall | presente | ausente | - |"); cnt += 1
        for g, nm in (("g0", "grep -n"), ("g2", "grep -n -C2")):
            pb = [x[g]["best"] for x in pts if x[g]["best"] is not None]
            if ps[g]["best"] is not None and not pb:
                L.append(f"| {tid} | acerto {nm} | {fmt(ps[g]['best'])} | X | - |"); cnt += 1
            elif ps[g]["best"] is not None and pb and ratio(min(pb), ps[g]["best"]) > RATIO:
                L.append(f"| {tid} | custo {nm} | {fmt(ps[g]['best'])} | {fmt(min(pb))} | {min(pb)/max(ps[g]['best'],1):.1f}x |"); cnt += 1
    L.append(f"\n{cnt} ocorrências.\n")

    # line length
    L.append("## Comprimento de linha por PDF (caracteres, linhas não vazias)\n")
    L.append("| PDF | pdfsift média / p95 / máx | pdftotext | pdftotext -layout |")
    L.append("|---|---|---|---|")
    for p in pdfs:
        cells = []
        for k in TOOLS:
            s = linestats(output(k, p)); cells.append(f"{s['mean']} / {s['p95']} / {fmt(s['max'])}")
        L.append(f"| {os.path.basename(p)} | " + " | ".join(cells) + " |")
    L.append("")
    # composition
    L.append("## Composição da saída por PDF\n")
    L.append("`vazias` = parcela das linhas que são vazias (cada uma gasta uma das duas linhas de contexto do `-C2`); "
             "`>500` = parcela dos caracteres em linhas com mais de 500 caracteres (uma linha de `grep` devolve a linha inteira). "
             "Só pdfsift: `fig` = caracteres em linhas `<!-- figure text`; `tab` = caracteres em linhas de tabela (`|`); "
             "`md` = caracteres de sintaxe Markdown (`|`, `**`, `#`, barras de escape, `- `).\n")
    L.append("| PDF | vazias ps/pt/pl | >500 ps/pt/pl | fig ps | tab ps | md ps | md/total |")
    L.append("|---|---|---|---:|---:|---:|---:|")
    def comp(txt):
        ls = txt.split("\n")
        blank = sum(1 for l in ls if not l.strip()) / max(len(ls), 1)
        tot = max(sum(len(l) + 1 for l in ls), 1)
        long_ = sum(len(l) + 1 for l in ls if len(l) > 500) / tot
        return blank, long_
    tot_md = tot_all = 0
    for p in pdfs:
        c = {k: comp(output(k, p)) for k in TOOLS}
        ps = output("pdfsift", p)
        ls = ps.split("\n")
        fig = sum(len(l) + 1 for l in ls if l.startswith("<!-- figure text"))
        tab = sum(len(l) + 1 for l in ls if l.startswith("|"))
        md = (ps.count("|") + 2 * ps.count("**") + sum(len(l) - len(l.lstrip("# ")) for l in ls if l.startswith("#"))
              + len(re.findall(r"\\[\\`*_{}\[\]()#+\-.!|<>~]", ps)) + sum(2 for l in ls if l.startswith("- ")))
        tot_md += md; tot_all += len(ps)
        L.append(f"| {os.path.basename(p)} | " + "/".join(f"{c[k][0]*100:.0f}%" for k in TOOLS) + " | "
                 + "/".join(f"{c[k][1]*100:.0f}%" for k in TOOLS) + f" | {fmt(fig)} | {fmt(tab)} | {fmt(md)} | {md/max(len(ps),1)*100:.1f}% |")
    L.append(f"\nSintaxe Markdown no total dos {len(pdfs)} PDFs: {fmt(tot_md)} de {fmt(tot_all)} caracteres ({tot_md/tot_all*100:.1f}%).\n")
    # details
    L.append("## Detalhe: custo por palavra-chave\n")
    for r in res:
        L.append(f"- **{r['task']['id']}** (agulha `{" + ".join(r['needle'])}`):")
        for k in TOOLS:
            for g, nm in (("g0", "-n"), ("g2", "-C2")):
                per = r["tool"][k][g]["per"]
                L.append(f"  - {k} {nm}: " + "; ".join(f"`{p['kw']}` {fmt(p['chars'])}{'*' if p['hit'] else ''}" for p in per))
    text = "\n".join(L) + "\n"
    if args.out:
        with open(args.out, "w", encoding="utf-8", newline="\n") as f:
            f.write(text)
    else:
        print(text)


if __name__ == "__main__":
    main()

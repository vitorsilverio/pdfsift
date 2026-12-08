#!/usr/bin/env python3
"""Line breaks inside paragraphs vs. grep (finding 053).

Question: agents grep the converted text and read the matching lines. pdftotext keeps the physical line
breaks (~80 chars per hit); pdfsift joins a paragraph into ONE line, so the same grep returns the whole
paragraph. Would soft line breaks inside paragraphs (CommonMark: same paragraph) make grep cheaper without
hurting recall?

This script post-processes the CURRENT pdfsift Markdown with each strategy (it does not touch src/):

  current   pdfsift as is
  sent      one sentence per line ("semantic line breaks")
  wrap90    greedy wrap at 90 characters on word boundaries
  hybrid    one sentence per line; a sentence longer than 120 chars is wrapped at 100
  pdftotext, pdftotext -layout   baselines (Xpdf 4.00, -enc UTF-8)

and measures, for every task of evals/agents/tasks.json: characters returned by `grep -i -n KW` and
`grep -i -n -C2 KW`, whether the gold answer is inside the returned lines, how often multi-word phrases
are split across lines (a grep for the phrase would miss them), size, and whether the Markdown still
renders the same paragraphs.

Usage (from the repo root; needs a release build and PDFium):
    export PDFSIFT_PDFIUM=.../pdfium.dll
    python -I evals/linebreaks.py [--pdfsift target/release/pdfsift.exe] [--cache target/lb] [--out report.md]

Python stdlib only. `markdown_it` (render check) and `tiktoken` (token counts) are used only if importable.
A task may carry an optional `"grep": "word"` field; otherwise the keyword is the rarest non-stopword token
of the question in the current pdfsift text (deterministic). Every other question token that occurs 1-30
times is also measured ("all keywords").
"""
import argparse
import json
import os
import re
import subprocess
import sys
import unicodedata
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
RUST_SENT = False  # --rust-sent: measure `pdfsift --line-breaks sentence` instead of the Python prototype

# ---------------------------------------------------------------- sentence / wrap logic

ABBREV = set("""
e.g i.e fig figs eq eqs et al vs cf etc approx no nos vol vols pp p sec secs ch ref refs dr drs mr mrs ms
prof sr sra srs srta dra jr inc ltd co corp st mt dept univ ed eds ca est max min art arts av jan feb mar
apr jun jul aug sep sept oct nov dec u.s u.k ph.d a.m p.m tab tabs cap caps pág págs fl cit op ibid viz
""".split())
CLOSERS = "\"'”’»)]*_"
OPENERS = "\"'“‘«([*_"
BLOCK_START = re.compile(
    r"^(#{1,6}(\s|$)|[-+*](\s|$)|\d{1,9}[.)](\s|$)|>|```|~~~|\||={2,}$|-{2,}$|<|\[\^|!\[|\\\[image)")


def unescaped_count(tok, ch):
    return len(re.findall(r"(?<!\\)" + re.escape(ch), tok))


def tokens_with_safety(text):
    """Split on single spaces; mark where a break is allowed *after* each token (not inside code,
    link text or URL)."""
    toks = text.split(" ")
    safe = []
    in_code = False
    depth = 0
    in_url = False
    for t in toks:
        if t.count("`") % 2:
            in_code = not in_code
        if not in_code:
            depth += unescaped_count(t, "[") - unescaped_count(t, "]")
            depth = max(depth, 0)
            if "](" in t:
                in_url = True
            if in_url and ")" in t[t.index("](") + 2:] if "](" in t else in_url and ")" in t:
                in_url = False
        safe.append(not in_code and depth == 0 and not in_url)
    return toks, safe


def is_sentence_end(tok, nxt):
    t = tok.rstrip(CLOSERS)
    if not t or t[-1] not in ".!?":
        return False
    n = nxt.lstrip(OPENERS)
    if not n or not (n[0].isalpha() and n[0].isupper()):
        return False
    core = t.rstrip(".!?")
    if t[-1] != ".":
        return True
    low = core.lower().lstrip("(\"'“‘«[*_")
    if low in ABBREV or re.fullmatch(r"(\w\.)+\w?", low + ".") and "." in low:
        return False
    if re.fullmatch(r"[A-Za-zÀ-ÿ]", core.lstrip(OPENERS)):  # initial: "J. Smith"
        return False
    if re.fullmatch(r"\d+", core):  # "Section 3. The" is rare; "No. 5" handled above
        return False
    return True


def ok_start(tok_text):
    return not BLOCK_START.match(tok_text)


def split_sentences(text):
    toks, safe = tokens_with_safety(text)
    lines, cur = [], [toks[0]] if toks else []
    for i in range(1, len(toks)):
        if safe[i - 1] and is_sentence_end(toks[i - 1], toks[i]) and ok_start(toks[i]):
            lines.append(" ".join(cur))
            cur = [toks[i]]
        else:
            cur.append(toks[i])
    if cur:
        lines.append(" ".join(cur))
    return lines


def wrap(text, width):
    toks, safe = tokens_with_safety(text)
    lines, cur, n = [], [], 0
    for i, t in enumerate(toks):
        if cur and n + 1 + len(t) > width and safe[i - 1] and ok_start(t):
            lines.append(" ".join(cur))
            cur, n = [t], len(t)
        else:
            n += (1 if cur else 0) + len(t)
            cur.append(t)
    if cur:
        lines.append(" ".join(cur))
    return lines


def hybrid(text):
    out = []
    for s in split_sentences(text):
        out.extend(wrap(s, 100) if len(s) > 120 else [s])
    return out


STRATEGIES = {
    "sent": split_sentences,
    "wrap90": lambda t: wrap(t, 90),
    "hybrid": hybrid,
}

# ---------------------------------------------------------------- Markdown line classification

LIST_RE = re.compile(r"^(\s*)([-+*]|\d{1,9}[.)])(\s+)(\S.*)$")
FOOT_RE = re.compile(r"^(\[\^[^\]]+\]:\s+)(\S.*)$")
QUOTE_RE = re.compile(r"^((?:>\s?)+)(\S.*)$")
INDENT_RE = re.compile(r"^(\s+)(\S.*)$")
SKIP_RE = re.compile(r"^(#{1,6}\s|\||<!--|!\[|\\\[image|-{3,}$|\*{3,}$)")


def prose_unit(line):
    """(first_prefix, cont_prefix, text) for a prose line, None for structural lines."""
    if SKIP_RE.match(line.lstrip()) and not LIST_RE.match(line):
        return None
    m = FOOT_RE.match(line)
    if m:
        return m.group(1), " " * 4, m.group(2)
    m = QUOTE_RE.match(line)
    if m:
        return m.group(1), m.group(1), m.group(2)
    m = LIST_RE.match(line)
    if m:
        pre = m.group(1) + m.group(2) + m.group(3)
        return pre, " " * len(pre), m.group(4)
    m = INDENT_RE.match(line)
    if m:
        return m.group(1), m.group(1), m.group(2)
    return "", "", line


def transform(md, fn):
    out, fence = [], False
    for line in md.split("\n"):
        if line.lstrip().startswith(("```", "~~~")):
            fence = not fence
            out.append(line)
            continue
        if fence or not line.strip():
            out.append(line)
            continue
        u = prose_unit(line)
        if u is None:
            out.append(line)
            continue
        first, cont, text = u
        parts = fn(text)
        out.append(first + parts[0])
        out.extend(cont + p for p in parts[1:])
    return "\n".join(out)


def prose_lines(md):
    """Lines of prose paragraphs (not structure), as plain text without prefixes."""
    res, fence = [], False
    for line in md.split("\n"):
        if line.lstrip().startswith(("```", "~~~")):
            fence = not fence
            continue
        if fence or not line.strip() or SKIP_RE.match(line.lstrip()):
            continue
        res.append(line)
    return res


# ---------------------------------------------------------------- render check


def block_types(md):
    try:
        from markdown_it import MarkdownIt
    except Exception:
        return None
    return [t.type for t in MarkdownIt("commonmark").enable("table").parse(md)]


def blocks_text(md):
    """Paragraph texts as CommonMark renders them (soft break = space), via markdown_it if available;
    else a minimal reflow. Returns None if unavailable."""
    try:
        from markdown_it import MarkdownIt
    except Exception:
        return None
    md_it = MarkdownIt("commonmark").enable("table")
    toks = md_it.parse(md)
    paras = []

    def walk(ts):
        for t in ts:
            if t.type == "inline":
                s = []
                for c in t.children or []:
                    if c.type in ("softbreak", "hardbreak"):
                        s.append(" " if c.type == "softbreak" else "\\\n")
                    else:
                        s.append(c.content if c.type in ("text", "code_inline") else "")
                paras.append("".join(s))
    walk(toks)
    return paras


# ---------------------------------------------------------------- grep model


def norm(s):
    s = unicodedata.normalize("NFKD", s)
    s = "".join(c for c in s if not unicodedata.combining(c))
    s = re.sub(r"[*_`\\]", "", s)
    return re.sub(r"\s+", " ", s).casefold().strip()


def grep(lines, kw, ctx):
    """Emulates `grep -i -n [-C ctx] kw`: returns (output_chars, hit_lines, groups[list of joined text])."""
    k = kw.casefold()
    hits = [i for i, l in enumerate(lines) if k in l.casefold()]
    if not hits:
        return 0, 0, []
    keep = set()
    for i in hits:
        keep.update(range(max(0, i - ctx), min(len(lines), i + ctx + 1)))
    chars, groups, prev, cur = 0, [], None, []
    hs = set(hits)
    for i in sorted(keep):
        if prev is not None and i != prev + 1:
            chars += 3  # "--\n"
            groups.append(" ".join(cur))
            cur = []
        chars += len(f"{i + 1}{':' if i in hs else '-'}{lines[i]}") + 1
        cur.append(lines[i])
        prev = i
    groups.append(" ".join(cur))
    return chars, len(hits), groups


STOP = set("""
what which where when does with from that this their there have been were than then into onto also only
each both give given number printed table tables section sections page pages counting first second third
fourth listed list item items says according about under over between among most many much value values
document paper report deck slide slides file part form form's your answer using used uses
""".split())


def question_tokens(q):
    seen, out = set(), []
    for t in re.findall(r"[^\W_][\w\-]*", q):
        n = norm(t)
        if len(n) >= 4 and n not in STOP and n not in seen:
            seen.add(n)
            out.append(t)
    return out


def count_in(lines, kw):
    k = kw.casefold()
    return sum(1 for l in lines if k in l.casefold())


# ---------------------------------------------------------------- phrase splitting


def ngrams(words, n):
    return [tuple(words[i:i + n]) for i in range(len(words) - n + 1)]


WORD_RE = re.compile(r"[^\W_]+(?:[-'’.,][^\W_]+)*", re.UNICODE)


def line_words(lines):
    return [[norm(w) for w in WORD_RE.findall(l)] for l in lines]


def phrase_survival(source_lines, variant_lines, n):
    """Phrases (n consecutive words) taken inside lines of the source (pdfsift current prose): in how many
    does the variant still hold the phrase on ONE line, and in how many does it hold it only across a line
    break (a `grep` for the phrase would miss those)?  Returns (phrases, on_one_line, across_lines)."""
    src = set()
    for ws in line_words(source_lines):
        src.update(ngrams(ws, n))
    on_line, across = set(), set()
    vw = line_words(variant_lines)
    for ws in vw:
        on_line.update(ngrams(ws, n))
    flat = [w for ws in vw for w in ws]
    allg = set(ngrams(flat, n))
    for g in src:
        if g in on_line:
            continue
        if g in allg:
            across.add(g)
    present = {g for g in src if g in on_line}
    return len(src), len(present), len(across)


# ---------------------------------------------------------------- driver


def run(cmd, outfile, env=None):
    if outfile.exists() and outfile.stat().st_size > 0:
        return outfile.read_text(encoding="utf-8", errors="replace")
    res = subprocess.run(cmd, capture_output=True, env=env)
    text = res.stdout.decode("utf-8", errors="replace").replace("\r\n", "\n")
    outfile.write_text(text, encoding="utf-8")
    return text


def get_texts(pdf, cache, pdfsift):
    stem = str(pdf.relative_to(ROOT)).replace("\\", "/").replace("/", "__")[:-4]
    texts = {}
    texts["current"] = run([pdfsift, str(pdf), "--no-images"], cache / f"{stem}.md")
    texts["pdftotext"] = run(["pdftotext", "-enc", "UTF-8", "-nopgbrk", str(pdf), "-"], cache / f"{stem}.txt")
    texts["layout"] = run(["pdftotext", "-layout", "-enc", "UTF-8", "-nopgbrk", str(pdf), "-"],
                          cache / f"{stem}.layout.txt")
    for name, fn in STRATEGIES.items():
        texts[name] = transform(texts["current"], fn)
    if RUST_SENT:
        # The shipped implementation (--line-breaks sentence) replaces the prototype's `sent`.
        texts["sent_py"] = texts["sent"]
        texts["sent"] = run([pdfsift, str(pdf), "--no-images", "--line-breaks", "sentence"],
                            cache / f"{stem}.sent-rs.md")
    return texts


VARIANTS = ["current", "sent", "wrap90", "hybrid", "pdftotext", "layout"]


def label(p):
    q = Path(p)
    return f"{q.parent.parent.name}/{q.name}" if "generated" in q.parts else q.name


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--pdfsift", default=str(ROOT / "target/release/pdfsift.exe"))
    ap.add_argument("--cache", default=str(ROOT / "target/lb"))
    ap.add_argument("--out", default=None)
    ap.add_argument("--rust-sent", action="store_true", help="use the Rust --line-breaks sentence output as `sent`")
    args = ap.parse_args()
    global RUST_SENT
    RUST_SENT = args.rust_sent
    if not os.path.exists(args.pdfsift):
        alt = ROOT / "target/release/pdfsift"
        args.pdfsift = str(alt)
    cache = Path(args.cache)
    cache.mkdir(parents=True, exist_ok=True)
    tasks = json.loads((ROOT / "evals/agents/tasks.json").read_text(encoding="utf-8"))
    pdfs = sorted({t["pdf"] for t in tasks})
    texts = {p: get_texts(ROOT / p, cache, args.pdfsift) for p in pdfs}
    out = []
    P = out.append

    # ---- 1. size and line shape per document
    P("## 1. Tamanho e forma das linhas (por documento)\n")
    P("| documento | variante | caracteres | linhas | linhas de prosa | mediana (car.) | p90 (car.) | tokens (cl100k) |")
    P("|---|---|---:|---:|---:|---:|---:|---:|")
    enc = None
    try:
        import tiktoken
        enc = tiktoken.get_encoding("cl100k_base")
    except Exception:
        pass
    tot = defaultdict(lambda: [0, 0, 0])
    for p in pdfs:
        for v in VARIANTS:
            t = texts[p][v]
            ls = t.split("\n")
            pl = prose_lines(t) if v not in ("pdftotext", "layout") else [l for l in ls if l.strip()]
            lens = sorted(len(l) for l in pl)
            med = lens[len(lens) // 2] if lens else 0
            p90 = lens[int(len(lens) * 0.9)] if lens else 0
            tk = len(enc.encode(t)) if enc else 0
            tot[v][0] += len(t)
            tot[v][1] += tk
            tot[v][2] += len(pl)
            P(f"| {label(p)} | {v} | {len(t)} | {len(ls)} | {len(pl)} | {med} | {p90} | {tk or '-'} |")
    P("\n**Soma sobre os documentos:**\n")
    P("| variante | caracteres | vs. current | tokens (cl100k) | vs. current | linhas de prosa |")
    P("|---|---:|---:|---:|---:|---:|")
    for v in VARIANTS:
        c0, t0 = tot["current"][0], tot["current"][1]
        P(f"| {v} | {tot[v][0]} | {100 * (tot[v][0] / c0 - 1):+.1f}% | {tot[v][1] or '-'} | "
          f"{(100 * (tot[v][1] / t0 - 1)) if t0 else 0:+.1f}% | {tot[v][2]} |")

    # ---- 2. render check
    P("\n## 2. O Markdown continua renderizando os mesmos parágrafos?\n")
    P("Parágrafos (blocos `inline` do markdown-it, CommonMark + tabelas) da variante, com a quebra suave lida como "
      "espaço, comparados aos de `current`. Também: a sequência de tipos de token do markdown-it (um continuação lida "
      "como lista, título, citação ou tabela mudaria a sequência).\n")
    P("| documento | variante | parágrafos current | parágrafos variante | iguais | mesma sequência de blocos (tipos de token) |")
    P("|---|---|---:|---:|---:|---|")
    base_paras = {}
    for p in pdfs:
        base_paras[p] = blocks_text(texts[p]["current"])
    for p in pdfs:
        for v in ("sent", "wrap90", "hybrid"):
            b = base_paras[p]
            if b is None:
                P(f"| {label(p)} | {v} | markdown_it indisponível | | | |")
                continue
            w = blocks_text(texts[p][v])
            same = sum(1 for x, y in zip(b, w) if x == y) if len(b) == len(w) else 0
            P(f"| {label(p)} | {v} | {len(b)} | {len(w)} | {same if len(b) == len(w) else 'contagem difere'} | "
              f"{'sim' if block_types(texts[p]['current']) == block_types(texts[p][v]) else 'NAO'} |")

    # ---- 3. phrase splitting (document level)
    P("\n## 3. Frases partidas entre linhas (nível de documento)\n")
    P("Fonte: todas as sequências de n palavras dentro de uma linha de prosa do `current` (que é um parágrafo "
      "inteiro, logo uma linha). Para cada variante: quantas dessas sequências existem em UMA linha (um `grep` "
      "da frase acharia), quantas existem só atravessando uma quebra (o `grep` perde) e quantas não existem "
      "(texto diferente: hifenização do pdftotext, ordem de leitura).\n")
    P("| n | variante | frases | numa linha | só atravessando quebra | perdidas por quebra (% das frases) |")
    P("|---:|---|---:|---:|---:|---:|")
    for n in (2, 3, 5):
        agg = defaultdict(lambda: [0, 0, 0])
        for p in pdfs:
            src = prose_lines(texts[p]["current"])
            for v in VARIANTS:
                t = texts[p][v]
                vl = prose_lines(t) if v not in ("pdftotext", "layout") else [l for l in t.split("\n") if l.strip()]
                tot_, on, ac = phrase_survival(src, vl, n)
                agg[v][0] += tot_
                agg[v][1] += on
                agg[v][2] += ac
        for v in VARIANTS:
            a = agg[v]
            P(f"| {n} | {v} | {a[0]} | {a[1]} | {a[2]} | {100 * a[2] / a[0]:.1f}% |")

    # ---- 4. per task
    P("\n## 4. Por tarefa: `grep -i -n KW` e `grep -i -n -C2 KW`\n")
    P("`KW` = campo `grep` da tarefa, se houver; senão o token da pergunta (sem stopwords, >= 4 letras) mais raro no "
      "texto atual do pdfsift (mínimo 1 ocorrência). \"achou\" = o gabarito aparece nas linhas devolvidas "
      "(grupos contíguos de linhas juntados por espaço; tarefas `heading-page` ficam de fora porque o gabarito é "
      "um número de página, não texto).\n")
    rows = []
    per_var_totals = {c: {v: [0, 0, 0] for v in VARIANTS} for c in (0, 2)}  # chars, found, n
    allkw = {c: {v: [0, 0, 0] for v in VARIANTS} for c in (0, 2)}  # chars, found, n  (all keywords)
    colo = {c: {v: [0, 0, 0] for v in VARIANTS} for c in (0, 2)}  # keywords that share a current line with the gold
    hdr = "| tarefa | KW | " + " | ".join(f"{v} n / C2" for v in VARIANTS) + " |"
    P(hdr)
    P("|---|---|" + "---:|" * len(VARIANTS))
    notfound = []
    for t in tasks:
        tx = texts[t["pdf"]]
        cur_lines = tx["current"].split("\n")
        toks = question_tokens(t["question"])
        cands = []
        for k in toks:
            c = count_in(cur_lines, k)
            if c >= 1:
                cands.append((c, -len(k), k.casefold(), k))
        cands.sort()
        kw = t.get("grep") or (cands[0][3] if cands else None)
        gold = norm(t["gold"])
        is_page = t["tests"] == "heading-page"
        if kw is None:
            P(f"| {t['id']} | (nenhum) | " + " | ".join("-" for _ in VARIANTS) + " |")
            continue
        cells = []
        for v in VARIANTS:
            lines = tx[v].split("\n")
            cs = []
            for ctx in (0, 2):
                chars, nh, groups = grep(lines, kw, ctx)
                found = (not is_page) and any(gold in norm(g) for g in groups)
                cs.append((chars, nh, found))
                per_var_totals[ctx][v][0] += chars
                per_var_totals[ctx][v][1] += 1 if found else 0
                per_var_totals[ctx][v][2] += 0 if is_page else 1
            mark = lambda c: f"{c[0]}{'*' if c[2] else ''}"
            cells.append(f"{mark(cs[0])} / {mark(cs[1])}")
        P(f"| {t['id']} | {kw} | " + " | ".join(cells) + " |")
        # all keywords
        for c, _, _, k in cands:
            if not (1 <= c <= 30):
                continue
            together = (not is_page) and any(gold in norm(l) and k.casefold() in l.casefold() for l in cur_lines)
            for v in VARIANTS:
                lines = tx[v].split("\n")
                for ctx in (0, 2):
                    chars, nh, groups = grep(lines, k, ctx)
                    found = (not is_page) and any(gold in norm(g) for g in groups)
                    allkw[ctx][v][0] += chars
                    allkw[ctx][v][1] += 1 if found else 0
                    allkw[ctx][v][2] += 0 if is_page else 1
                    if together:
                        colo[ctx][v][0] += chars
                        colo[ctx][v][1] += 1 if found else 0
                        colo[ctx][v][2] += 1
    P("\n`*` = gabarito dentro das linhas devolvidas. Células: caracteres devolvidos por `-n` / por `-n -C2`.\n")

    P("### Soma sobre as tarefas (palavra-chave única, como acima)\n")
    P("| variante | caracteres `-n` | vs. current | caracteres `-C2` | vs. current | achou (-n) | achou (-C2) | tarefas com gabarito textual |")
    P("|---|---:|---:|---:|---:|---:|---:|---:|")
    for v in VARIANTS:
        a, b = per_var_totals[0][v], per_var_totals[2][v]
        a0, b0 = per_var_totals[0]["current"][0], per_var_totals[2]["current"][0]
        P(f"| {v} | {a[0]} | {100 * (a[0] / a0 - 1):+.0f}% | {b[0]} | {100 * (b[0] / b0 - 1):+.0f}% | {a[1]} | {b[1]} | {a[2]} |")

    P("\n### Todas as palavras-chave da pergunta (1 a 30 linhas com a palavra no texto atual)\n")
    P("Cada par (tarefa, palavra) conta uma busca; mede o custo médio de uma busca e quantas delas já trazem o gabarito.\n")
    P("| variante | caracteres `-n` (soma) | vs. current | caracteres `-C2` (soma) | vs. current | buscas com gabarito (-n) | (-C2) | buscas |")
    P("|---|---:|---:|---:|---:|---:|---:|---:|")
    for v in VARIANTS:
        a, b = allkw[0][v], allkw[2][v]
        a0, b0 = allkw[0]["current"][0], allkw[2]["current"][0]
        P(f"| {v} | {a[0]} | {100 * (a[0] / a0 - 1):+.0f}% | {b[0]} | {100 * (b[0] / b0 - 1):+.0f}% | {a[1]} | {b[1]} | {a[2]} |")

    P("\n### Palavras-chave que dividem uma linha do `current` com o gabarito\n")
    P("Subconjunto do anterior: a palavra e o gabarito estão no mesmo parágrafo (ou linha de tabela) do pdfsift atual. "
      "É o caso em que quebrar o parágrafo pode separar a palavra da resposta.\n")
    P("| variante | caracteres `-n` | vs. current | caracteres `-C2` | vs. current | com gabarito (-n) | (-C2) | buscas |")
    P("|---|---:|---:|---:|---:|---:|---:|---:|")
    for v in VARIANTS:
        a, b = colo[0][v], colo[2][v]
        a0, b0 = colo[0]["current"][0], colo[2]["current"][0]
        P(f"| {v} | {a[0]} | {100 * (a[0] / a0 - 1):+.0f}% | {b[0]} | {100 * (b[0] / b0 - 1):+.0f}% | {a[1]} | {b[1]} | {a[2]} |")

    # ---- 5. gold / question phrase splitting per task
    P("\n## 5. Frases do gabarito e da pergunta partidas (por tarefa)\n")
    P("Para cada tarefa: o gabarito (se tem >= 2 palavras) e todos os trigramas e bigramas consecutivos da pergunta "
      "que existem no texto do `current` (como sequência de palavras, dentro de uma linha). Quantos ainda cabem "
      "numa só linha em cada variante.\n")
    P("| tarefa | frases | " + " | ".join(f"{v}" for v in VARIANTS) + " |")
    P("|---|---:|" + "---:|" * len(VARIANTS))
    tot5 = {v: [0, 0] for v in VARIANTS}
    for t in tasks:
        tx = texts[t["pdf"]]
        cur_lw = line_words(prose_lines(tx["current"]) + [l for l in tx["current"].split("\n") if l.startswith("|")])
        cur_set = {n: set() for n in (2, 3)}
        for ws in cur_lw:
            for n in (2, 3):
                cur_set[n].update(ngrams(ws, n))
        phrases = set()
        gw = [norm(w) for w in WORD_RE.findall(t["gold"])]
        if len(gw) >= 2:
            phrases.add(tuple(gw))
        qw = [norm(w) for w in WORD_RE.findall(t["question"])]
        for n in (2, 3):
            for g in ngrams(qw, n):
                if g in cur_set[n]:
                    phrases.add(g)
        phrases = sorted(phrases)
        cells = []
        for v in VARIANTS:
            t_ = tx[v]
            vl = [l for l in t_.split("\n") if l.strip()]
            vw = line_words(vl)
            line_sets = {}
            ok = 0
            for g in phrases:
                n = len(g)
                if n not in line_sets:
                    s = set()
                    for ws in vw:
                        s.update(ngrams(ws, n))
                    line_sets[n] = s
                if g in line_sets[n]:
                    ok += 1
            tot5[v][0] += ok
            tot5[v][1] += len(phrases)
            cells.append(f"{ok}")
        P(f"| {t['id']} | {len(phrases)} | " + " | ".join(cells) + " |")
    P("\n**Soma:** " + "; ".join(f"{v} {tot5[v][0]}/{tot5[v][1]}" for v in VARIANTS) + "\n")
    text = "\n".join(out)
    if args.out:
        Path(args.out).write_text(text, encoding="utf-8")
    else:
        sys.stdout.reconfigure(encoding="utf-8")
        print(text)


def suspicious(cur, var):
    """Continuation lines of `var` (lines that are not in `cur` and follow a prose line) that look like a block start."""
    cur_set = set(cur.split("\n"))
    n = 0
    prev_prose = False
    fence = False
    for line in var.split("\n"):
        if line.lstrip().startswith(("```", "~~~")):
            fence = not fence
        if fence:
            continue
        if prev_prose and line not in cur_set and line.strip():
            body = line.lstrip()
            body = re.sub(r"^(>\s?)+", "", body)
            if BLOCK_START.match(body):
                n += 1
        prev_prose = bool(line.strip()) and not SKIP_RE.match(line.lstrip())
    return n


if __name__ == "__main__":
    main()

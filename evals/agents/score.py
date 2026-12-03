"""Score the runs of the real-agent experiment (stdlib only).

  python -I evals/agents/score.py runs.jsonl [more.jsonl ...] [--tasks evals/agents/tasks.json]
                                  [--out report.md] [--details]

Input: JSONL, one run per line. Fields:
  condition   "A" (pdfsift) or "B" (pdftotext)
  task_id     id from tasks.json (single-task run), or
  task_ids    list of ids (batch run: the report holds blocks "TASK Q1", "TASK Q2", ...
              and Qn is task_ids[n-1])
  report      raw text the agent returned (ANSWER: and CMD: lines)
  model       optional, for the per-model breakdown
  calls       optional, objective log from run_openrouter.py:
              [{"args": [...], "chars": N, "truncated": bool}]; used instead of CMD: lines when present
  usage       optional, token usage reported by the API (summed in the model table)

Per run it computes: correct (see tasks.json "score"), chars read (sum of CMD chars; tokens = chars / 4),
number of calls, and whether the agent read only part of the document (A: --pages, info, toc;
B: -f / -l). Output is a Markdown report.
"""
import argparse, json, re, statistics, sys, unicodedata
from collections import defaultdict
from pathlib import Path

CMD_RE = re.compile(r"^\s*CMD:\s*([\d,_.]+)\s+(.*\S)\s*$")
ANS_RE = re.compile(r"^\s*(?:\*\*)?ANSWER:(?:\*\*)?\s*(.*?)\s*$")
TASK_RE = re.compile(r"^\s*#*\s*\**TASK\s*Q?(\d+)\**\s*:?\s*$", re.I)

def norm(s):
    s = unicodedata.normalize("NFKD", s)
    s = "".join(c for c in s if not unicodedata.combining(c))
    s = s.replace("*", "").replace("`", "").replace("_", " ")
    return re.sub(r"\s+", " ", s).strip().lower()

def numbers(text):
    """Candidate values under both locales (en: 1,234.5; pt: 1.234,5)."""
    vals = []
    for m in re.findall(r"-?\d[\d.,]*", text):
        m = m.rstrip(".,")
        cands = set()
        cands.add(m.replace(",", ""))                                   # en
        cands.add(m.replace(".", "").replace(",", "."))                 # pt
        cands.add(m.replace(",", "."))                                  # 24,8 -> 24.8
        got = []
        for c in cands:
            try:
                got.append(float(c))
            except ValueError:
                pass
        if got:
            vals.append(got)
    return vals

def is_correct(score, answer):
    if answer is None:
        return False
    t = score["type"]
    a = norm(answer)
    if t == "contains":
        return all(norm(x) in a for x in score["all"])
    if t == "exact":
        return a.rstrip(" .") == norm(score["value"]).rstrip(" .")
    if t == "regex":
        return re.search(score["pattern"], a) is not None
    if t == "number":
        groups = numbers(answer)
        if not groups or len(groups) > 4:
            return False
        return any(abs(v - score["value"]) <= score.get("tol", 0) + 1e-9 for g in groups for v in g)
    raise ValueError("unknown score type " + t)

def parse_blocks(report, n_tasks):
    """-> list (index 0..n-1) of (answer or None, [(chars, cmd)])"""
    blocks = defaultdict(list)
    cur = 1 if n_tasks == 1 else None
    for line in report.splitlines():
        m = TASK_RE.match(line)
        if m:
            cur = int(m.group(1)); continue
        if cur is not None:
            blocks[cur].append(line)
    out = []
    for i in range(1, n_tasks + 1):
        ans, cmds = None, []
        for line in blocks.get(i, []):
            c = CMD_RE.match(line)
            if c:
                cmds.append((int(re.sub(r"[^\d]", "", c.group(1)) or 0), c.group(2)))
                continue
            a = ANS_RE.match(line)
            if a:
                ans = a.group(1).strip().strip("`") or ans
        out.append((ans, cmds))
    return out

def classify(args_list, cond):
    """args_list: list of command strings (or joined args). -> dict of flags"""
    s = [" " + c + " " for c in args_list]
    f = {"info": False, "toc": False, "pages": False, "layout": False}
    for c in s:
        if cond == "A":
            f["info"] |= bool(re.search(r"\sinfo\s", c))
            f["toc"] |= bool(re.search(r"\stoc\s", c))
            f["pages"] |= bool(re.search(r"\s--pages[\s=]", c))
        else:
            f["pages"] |= bool(re.search(r"\s-[fl]\s*\d", c))
            f["layout"] |= bool(re.search(r"\s-layout\s", c))
    f["partial"] = f["pages"]
    return f

def load_runs(paths, tasks):
    runs = []
    for p in paths:
        for ln, line in enumerate(Path(p).read_text("utf8").splitlines(), 1):
            if not line.strip():
                continue
            r = json.loads(line)
            ids = r.get("task_ids") or [r["task_id"]]
            cond = r["condition"].upper()
            parsed = parse_blocks(r.get("report") or "", len(ids))
            for tid, (ans, cmds) in zip(ids, parsed):
                if tid not in tasks:
                    print(f"warning: {p}:{ln}: unknown task {tid}", file=sys.stderr); continue
                calls = r.get("calls") if len(ids) == 1 else None
                if calls is not None:
                    chars = sum(c.get("chars", 0) for c in calls)
                    cmdtxt = [" ".join(c.get("args", [])) for c in calls]
                    ncalls = len(calls)
                    trunc = any(c.get("truncated") for c in calls)
                else:
                    chars = sum(c for c, _ in cmds)
                    cmdtxt = [x for _, x in cmds]
                    ncalls = len(cmds)
                    trunc = False
                fl = classify(cmdtxt, cond)
                runs.append({"task": tid, "cond": cond, "model": r.get("model", "claude"), "answer": ans,
                             "correct": is_correct(tasks[tid]["score"], ans), "chars": chars,
                             "tokens": chars / 4, "calls": ncalls, "trunc": trunc,
                             "usage": r.get("usage") if len(ids) == 1 else None, **fl})
    return runs

def mean(xs):
    return sum(xs) / len(xs) if xs else float("nan")

def pct(xs):
    return f"{100 * mean([1.0 if x else 0.0 for x in xs]):.0f}%" if xs else "-"

def fmt(x, d=0):
    return "-" if x != x else f"{x:,.{d}f}"

def summary_table(runs, title_col="Condition", key=lambda r: r["cond"], names=None):
    keys = sorted({key(r) for r in runs})
    lines = [f"| {title_col} | Runs | Accuracy | Mean tokens read | Median tokens | Mean calls | Used --pages / -f -l | Used info or toc |",
             "|---|---:|---:|---:|---:|---:|---:|---:|"]
    for k in keys:
        rs = [r for r in runs if key(r) == k]
        ok = sum(r["correct"] for r in rs)
        lines.append(f"| {(names or {}).get(k, k)} | {len(rs)} | {ok}/{len(rs)} ({100*ok/len(rs):.0f}%) | "
                     f"{fmt(mean([r['tokens'] for r in rs]))} | {fmt(statistics.median([r['tokens'] for r in rs]))} | "
                     f"{fmt(mean([r['calls'] for r in rs]), 1)} | {pct([r['partial'] for r in rs])} | "
                     f"{pct([r['info'] or r['toc'] for r in rs]) if all(r['cond'] == 'A' for r in rs) else 'n/a'} |")
    return lines

def build(runs, tasks, details):
    names = {"A": "A (pdfsift)", "B": "B (pdftotext)"}
    out = ["# Real-agent experiment: pdfsift (A) vs pdftotext (B)", ""]
    out += [f"{len(runs)} scored task answers. Tokens = characters of tool output read / 4 (self-reported CMD lines, "
            "or the logged calls when the run has them).", ""]
    out += ["## Per condition", ""] + summary_table(runs, names=names) + [""]
    longr = [r for r in runs if tasks[r["task"]]["long"]]
    if longr:
        out += ["## Long documents only (16 pages or more)", ""] + summary_table(longr, names=names) + [""]
    models = sorted({r["model"] for r in runs})
    if len(models) > 1:
        out += ["## Per model and condition", ""]
        out += summary_table(runs, "Model / condition", key=lambda r: f"{r['model']} / {r['cond']}") + [""]
        us = defaultdict(lambda: [0, 0, 0])
        for r in runs:
            u = r.get("usage") or {}
            k = f"{r['model']} / {r['cond']}"
            us[k][0] += u.get("prompt_tokens", 0) or 0
            us[k][1] += u.get("completion_tokens", 0) or 0
            us[k][2] += 1 if u else 0
        if any(v[2] for v in us.values()):
            out += ["API token usage (summed over runs that reported it; prompt tokens grow with every tool result):", "",
                    "| Model / condition | Runs with usage | Prompt tokens | Completion tokens |", "|---|---:|---:|---:|"]
            for k in sorted(us):
                out.append(f"| {k} | {us[k][2]} | {us[k][0]:,} | {us[k][1]:,} |")
            out.append("")
    b = [r for r in runs if r["cond"] == "B"]
    if b:
        out += [f"Condition B used `-layout` in {pct([r['layout'] for r in b])} of the runs.", ""]
    if any(r["trunc"] for r in runs):
        out += [f"Runs with a truncated tool output: {sum(r['trunc'] for r in runs)}.", ""]
    # by structure
    out += ["## By structure tested", "", "| Structure | Tasks | A correct | B correct | A mean tokens | B mean tokens |", "|---|---:|---:|---:|---:|---:|"]
    by = defaultdict(list)
    for r in runs:
        by[tasks[r["task"]]["tests"]].append(r)
    for k in sorted(by):
        a = [r for r in by[k] if r["cond"] == "A"]; bb = [r for r in by[k] if r["cond"] == "B"]
        out.append(f"| {k} | {len({r['task'] for r in by[k]})} | {sum(r['correct'] for r in a)}/{len(a)} | "
                   f"{sum(r['correct'] for r in bb)}/{len(bb)} | {fmt(mean([r['tokens'] for r in a]))} | {fmt(mean([r['tokens'] for r in bb]))} |")
    out.append("")
    # paired
    per = defaultdict(dict)
    for r in runs:
        per[(r["task"], r["model"])].setdefault(r["cond"], []).append(r["correct"])
    both = [(sum(v["A"]) / len(v["A"]), sum(v["B"]) / len(v["B"])) for v in per.values() if "A" in v and "B" in v]
    if both:
        aw = sum(a > b for a, b in both); bw = sum(b > a for a, b in both); tie = len(both) - aw - bw
        out += ["## Paired (same task and model)", "",
                f"{len(both)} pairs: A better in {aw}, B better in {bw}, tied in {tie}.", ""]
    if details:
        out += ["## Runs", "", "| Task | Model | Cond | Correct | Answer | Tokens | Calls | Partial |", "|---|---|---|---|---|---:|---:|---|"]
        for r in sorted(runs, key=lambda r: (r["task"], r["model"], r["cond"])):
            ans = (r["answer"] or "(none)").replace("|", "/")[:70]
            out.append(f"| {r['task']} | {r['model']} | {r['cond']} | {'yes' if r['correct'] else 'no'} | {ans} | {r['tokens']:.0f} | {r['calls']} | {'yes' if r['partial'] else 'no'} |")
        out.append("")
    return "\n".join(out)

if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("runs", nargs="+")
    ap.add_argument("--tasks", default=str(Path(__file__).with_name("tasks.json")))
    ap.add_argument("--out")
    ap.add_argument("--details", action="store_true")
    a = ap.parse_args()
    tasks = {t["id"]: t for t in json.loads(Path(a.tasks).read_text("utf8"))}
    runs = load_runs(a.runs, tasks)
    md = build(runs, tasks, a.details)
    if a.out:
        Path(a.out).write_text(md + "\n", "utf8")
    sys.stdout.reconfigure(encoding="utf8")
    print(md)

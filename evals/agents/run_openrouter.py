"""Minimal tool-calling agent loop against OpenRouter (free models as extra test agents). Stdlib only.

  python -I evals/agents/run_openrouter.py --out evals/agents/runs-openrouter.jsonl \
      [--models a,b] [--conditions AB] [--tasks id1,id2 | --limit N] [--delay 4] [--max-calls 8] \
      [--pdfsift PATH] [--pdfium PATH] [--pdftotext PATH]

The key is read from the environment variable OPENROUTER_API_KEY; it is never printed or written.
Safety: no shell (subprocess with a list), the executable is fixed by the condition, the model supplies
only validated arguments, only PDFs under tests/corpus/ are used. Runs already in --out are skipped,
so an interrupted or rate-limited sweep can be resumed.
"""
import argparse, json, os, re, shutil, subprocess, sys, time, urllib.error, urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
HERE = ROOT / "evals/agents"
URL = "https://openrouter.ai/api/v1/chat/completions"
MAX_OUT = 60000
MAX_RETRIES = 4
DEFAULT_MODELS = ["nvidia/nemotron-3-ultra-550b-a55b:free", "google/gemma-4-31b-it:free"]

class DailyLimit(Exception):
    pass

def scrub(s):
    k = os.environ.get("OPENROUTER_API_KEY")
    s = str(s)
    return s.replace(k, "[redacted]") if k else s

# ---------- prompt ----------
FUNC_INVOCATION = ("the `run` function. Pass the program's arguments as the array `args` (do not include the program name; "
                   "the program is fixed). Use the PDF path exactly as given in the question block. The function also accepts "
                   "the optional filters `grep` (a regular expression: keep only matching lines, case-insensitive), `context` "
                   "(lines of context around each match) and `head` (keep only the first N lines)")
FUNC_FILTER = "The optional `grep`, `context` and `head` filters of `run` are available in both experimental conditions.\n"

def render(cond, pdf, question):
    tpl = (HERE / f"prompt_{cond}.md").read_text("utf8")
    m = re.search(r"<!-- task -->\n(.*?)<!-- /task -->\n", tpl, re.S)
    body = m.group(1).format(n=1, pdf=pdf, question=question)
    return (tpl[:m.start()] + body + tpl[m.end():]).replace("{tool_invocation}", FUNC_INVOCATION).replace("{filter_note}", FUNC_FILTER)

TOOL = {"type": "function", "function": {
    "name": "run",
    "description": "Run the single allowed program with the given arguments and return its output (stdout and stderr).",
    "parameters": {"type": "object", "properties": {
        "args": {"type": "array", "items": {"type": "string"}, "description": "program arguments"},
        "grep": {"type": "string", "description": "optional regex; keep only matching lines (case-insensitive)"},
        "context": {"type": "integer", "description": "lines of context around grep matches"},
        "head": {"type": "integer", "description": "keep only the first N lines"}},
        "required": ["args"]}}}

# ---------- argument validation ----------
def norm_path(a):
    return a.replace("\\", "/")

def validate(cond, args, pdf):
    """Return (None, final_args) or (error message, None)."""
    if not isinstance(args, list) or not args or not all(isinstance(a, str) for a in args) or len(args) > 12:
        return "args must be a non-empty array of at most 12 strings", None
    for a in args:
        if ".." in a:
            return "arguments containing '..' are not allowed", None
        if len(a) > 400 or "\x00" in a or "\n" in a:
            return "invalid argument", None
        if ("/" in a or "\\" in a or re.match(r"^[A-Za-z]:", a)) and norm_path(a) != pdf:
            return "paths other than the task PDF are not allowed (use the PDF path exactly as given)", None
    n_pdf = sum(norm_path(a) == pdf for a in args)
    if n_pdf != 1:
        return "the task PDF path must appear exactly once", None
    pages_re = re.compile(r"^[0-9][0-9,\- ]*$")
    out, i = [], 0
    if cond == "A":
        if args[0] in ("info", "toc"):
            if len(args) != 2 or norm_path(args[1]) != pdf:
                return f"usage: {args[0]} <pdf>", None
            return None, args
        for a in args:
            if a.startswith("-o") or a.startswith("--output") or a.startswith("--assets"):
                return "options that write files are not allowed", None
        while i < len(args):
            a = args[i]
            if norm_path(a) == pdf:
                out.append(pdf)
            elif a == "--pages":
                if i + 1 >= len(args) or not pages_re.match(args[i + 1]):
                    return "--pages needs a value like 3, 2-4 or 1,5-7", None
                out += [a, args[i + 1]]; i += 1
            elif a.startswith("--pages="):
                if not pages_re.match(a[8:]):
                    return "bad --pages value", None
                out.append(a)
            elif a in ("--json", "--no-images", "-q", "--quiet"):
                out.append(a)
            else:
                return ("not allowed: " + a + ". Allowed: info <pdf>, toc <pdf>, or <pdf> [--pages N-M] [--json] "
                        "[--no-images] [-q]"), None
            i += 1
        if "--no-images" not in out:
            out.append("--no-images")       # never write image files to disk
        return None, out
    # condition B
    seen_out = False
    while i < len(args):
        a = args[i]
        if norm_path(a) == pdf:
            out.append(pdf)
        elif a == "-":
            if seen_out:
                return "only one output '-' allowed", None
            seen_out = True; out.append("-")
        elif a in ("-layout", "-raw", "-nopgbrk"):
            out.append(a)
        elif a in ("-f", "-l"):
            if i + 1 >= len(args) or not re.match(r"^\d{1,4}$", args[i + 1]):
                return a + " needs a page number", None
            out += [a, args[i + 1]]; i += 1
        elif a == "-enc":
            if i + 1 >= len(args) or args[i + 1] not in ("UTF-8", "Latin1", "ASCII7"):
                return "-enc must be UTF-8, Latin1 or ASCII7", None
            out += [a, args[i + 1]]; i += 1
        else:
            return "not allowed: " + a + ". Allowed: [-layout] [-raw] [-nopgbrk] [-f N] [-l N] [-enc UTF-8] <pdf> -", None
        i += 1
    if not seen_out or out[-1] != "-" or out[-2] != pdf:
        return "the output must be '-' (stdout), after the PDF", None
    return None, out

def apply_filters(text, grep, context, head):
    lines = text.splitlines()
    if grep:
        try:
            rx = re.compile(str(grep)[:200], re.I)
        except re.error as e:
            return None, f"bad regex: {e}"
        ctx = max(0, min(int(context or 0), 20))
        hit = [i for i, l in enumerate(lines) if rx.search(l)]
        keep, prev = [], -2
        for i in hit:
            for j in range(max(0, i - ctx), min(len(lines), i + ctx + 1)):
                if j > prev:
                    if keep and j > prev + 1 and ctx:
                        keep.append("--")
                    keep.append(lines[j]); prev = j
        lines = keep
    if head:
        lines = lines[:max(0, int(head))]
    return "\n".join(lines), None

def execute(cond, final_args, exe, env, grep, context, head):
    try:
        p = subprocess.run([exe] + final_args, capture_output=True, timeout=180, shell=False,
                           stdin=subprocess.DEVNULL, env=env, cwd=str(ROOT))
    except subprocess.TimeoutExpired:
        return "error: command timed out"
    text = p.stdout.decode("utf-8", "replace")
    err = p.stderr.decode("utf-8", "replace").strip()
    if err:
        text = text + ("\n" if text and not text.endswith("\n") else "") + err[:2000]
    if p.returncode != 0:
        text += f"\n[exit code {p.returncode}]"
    return text

# ---------- API ----------
def api(key, payload, delay, state):
    wait = 10
    for attempt in range(MAX_RETRIES + 1):
        time.sleep(delay)
        req = urllib.request.Request(URL, data=json.dumps(payload).encode(), method="POST", headers={
            "Authorization": "Bearer " + key, "Content-Type": "application/json", "X-Title": "pdfsift-agent-eval"})
        try:
            with urllib.request.urlopen(req, timeout=180) as r:
                body = json.loads(r.read().decode("utf-8", "replace"))
        except urllib.error.HTTPError as e:
            raw = e.read().decode("utf-8", "replace")[:600]
            if e.code == 429 or "rate" in raw.lower():
                if re.search(r"per-day|per day|daily", raw, re.I) or e.headers.get("X-RateLimit-Remaining") == "0" and re.search(r"day", raw, re.I):
                    raise DailyLimit(scrub(raw))
                ra = e.headers.get("Retry-After")
                time.sleep(min(float(ra), 120) if ra and ra.isdigit() else wait); wait = min(wait * 2, 120)
                state["retries"] += 1
                print(f"  rate-limited (HTTP {e.code}), retry {attempt + 1}", file=sys.stderr, flush=True)
                continue
            if e.code in (401, 402, 403):
                raise DailyLimit(f"HTTP {e.code}: {scrub(raw)}")
            if e.code >= 500:
                time.sleep(wait); wait = min(wait * 2, 120); state["retries"] += 1; continue
            raise RuntimeError(f"HTTP {e.code}: {scrub(raw)}")
        except (urllib.error.URLError, TimeoutError, ConnectionError) as e:
            time.sleep(wait); wait = min(wait * 2, 120); state["retries"] += 1; continue
        if "error" in body and "choices" not in body:
            msg = json.dumps(body["error"])[:500]
            code = body["error"].get("code") if isinstance(body["error"], dict) else None
            if code == 429 or "rate" in msg.lower():
                if re.search(r"per-day|per day|daily", msg, re.I):
                    raise DailyLimit(scrub(msg))
                time.sleep(wait); wait = min(wait * 2, 120); state["retries"] += 1; continue
            raise RuntimeError(scrub(msg))
        return body
    raise RuntimeError("gave up after repeated rate limits / server errors")

def run_one(key, model, cond, task, args):
    pdf = (ROOT / task["pdf"]).resolve()
    corpus = (ROOT / "tests/corpus").resolve()
    if corpus not in pdf.parents or not pdf.exists():
        raise RuntimeError("PDF outside tests/corpus or missing: " + task["id"])
    pdf_s = pdf.as_posix()
    exe = args.pdfsift if cond == "A" else args.pdftotext
    env = dict(os.environ)
    env.pop("OPENROUTER_API_KEY", None)           # the tools never see the key
    if cond == "A":
        env["PDFSIFT_PDFIUM"] = args.pdfium
    messages = [{"role": "user", "content": render(cond, pdf_s, task["question"])}]
    calls, usage, state = [], {"prompt_tokens": 0, "completion_tokens": 0}, {"retries": 0}
    stop, final, nreq, nudges, reasoning_note = "budget", "", 0, 0, ""
    while True:
        budget_left = args.max_calls - len(calls)
        payload = {"model": model, "messages": messages, "temperature": 0, "max_tokens": 4000}
        if budget_left > 0:
            payload.update({"tools": [TOOL], "tool_choice": "auto"})
        else:
            messages.append({"role": "user", "content": "Tool budget exhausted. Reply now with the TASK/CMD/ANSWER block."})
        body = api(args.key, payload, args.delay, state); nreq += 1
        u = body.get("usage") or {}
        usage["prompt_tokens"] += u.get("prompt_tokens") or 0
        usage["completion_tokens"] += u.get("completion_tokens") or 0
        msg = (body.get("choices") or [{}])[0].get("message") or {}
        content = msg.get("content") or ""
        last_info = {"finish_reason": (body.get("choices") or [{}])[0].get("finish_reason"),
                     "had_reasoning": bool(msg.get("reasoning") or msg.get("reasoning_content")),
                     "content_empty": not content.strip(), "tool_calls": len(msg.get("tool_calls") or [])}
        tcs = msg.get("tool_calls") or []
        m2 = {"role": "assistant", "content": content}
        if tcs:
            m2["tool_calls"] = tcs
        messages.append(m2)
        if not tcs and not content.strip() and nudges < 1:
            nudges += 1                      # reasoning models sometimes return an empty message: ask once more
            messages.append({"role": "user", "content": "Your last reply was empty. Reply now in plain text with the TASK/CMD/ANSWER block."})
            reasoning_note = str(msg.get("reasoning") or msg.get("reasoning_content") or "")[-600:]
            continue
        if not tcs:
            final = content
            stop = "answered" if re.search(r"ANSWER:", content) else ("budget" if budget_left <= 0 else "no-answer")
            break
        for tc in tcs:
            call = {"args": [], "chars": 0, "truncated": False, "rejected": False}
            try:
                a = json.loads((tc.get("function") or {}).get("arguments") or "{}")
                if (tc.get("function") or {}).get("name") != "run":
                    raise ValueError("unknown function")
                targs = a.get("args")
                call["args"] = [str(x) for x in targs] if isinstance(targs, list) else []
                if len(calls) >= args.max_calls:
                    err, fa = "tool budget exhausted", None
                else:
                    err, fa = validate(cond, targs, pdf_s)
            except (ValueError, AttributeError) as e:
                err, fa, a = "invalid tool call: " + str(e)[:100], None, {}
            if err:
                text, call["rejected"] = "error: " + err, True
            else:
                raw = execute(cond, fa, exe, env, None, None, None)
                text, ferr = apply_filters(raw, a.get("grep"), a.get("context"), a.get("head"))
                if ferr:
                    text, call["rejected"] = "error: " + ferr, True
                elif len(text) > MAX_OUT:
                    text = text[:MAX_OUT] + f"\n[output truncated: {len(text) - MAX_OUT} more characters not shown; use --pages / -f -l or the grep/head filters]"
                    call["truncated"] = True
            call["chars"] = len(text)
            call["cmd"] = ("pdfsift " if cond == "A" else "pdftotext ") + " ".join(call["args"])
            calls.append(call)
            messages.append({"role": "tool", "tool_call_id": tc.get("id") or "x", "content": text})
    rec = {"task_id": task["id"], "condition": cond, "model": model, "report": final, "calls": calls,
           "usage": {**usage, "requests": nreq, "retries": state["retries"]}, "stop": stop, "last_response": last_info, "empty_reply_nudges": nudges, "reasoning_tail": reasoning_note,
           "truncated": any(c["truncated"] for c in calls),
           "used_layout": any("-layout" in c["args"] for c in calls)}
    return rec

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True)
    ap.add_argument("--models", default=",".join(DEFAULT_MODELS))
    ap.add_argument("--conditions", default="AB")
    ap.add_argument("--tasks", help="comma-separated task ids (default: all)")
    ap.add_argument("--limit", type=int, help="only the first N tasks")
    ap.add_argument("--delay", type=float, default=4.0, help="seconds before every API request")
    ap.add_argument("--max-calls", type=int, default=8)
    ap.add_argument("--max-retries", type=int, default=4, help="retries per request on 429/5xx (exponential backoff)")
    ap.add_argument("--pdfsift")
    ap.add_argument("--pdfium")
    ap.add_argument("--pdftotext")
    a = ap.parse_args()
    key = os.environ.get("OPENROUTER_API_KEY")
    if not key:
        sys.exit("error: OPENROUTER_API_KEY is not set")
    a.key = key
    global MAX_RETRIES
    MAX_RETRIES = a.max_retries
    for cand in (ROOT / "target/release/pdfsift.exe", ROOT / "target/release/pdfsift",
                 ROOT.parents[1] / "target/release/pdfsift.exe", ROOT.parents[1] / "target/release/pdfsift"):
        if not a.pdfsift and cand.exists():
            a.pdfsift = str(cand)
    a.pdfium = a.pdfium or os.environ.get("PDFSIFT_PDFIUM")
    a.pdftotext = a.pdftotext or shutil.which("pdftotext")
    if not (a.pdfsift and a.pdfium and a.pdftotext):
        sys.exit("error: need --pdfsift, --pdfium (or PDFSIFT_PDFIUM) and --pdftotext")
    tasks = json.loads((HERE / "tasks.json").read_text("utf8"))
    if a.tasks:
        want = a.tasks.split(",")
        tasks = [t for t in tasks if t["id"] in want]
    if a.limit:
        tasks = tasks[:a.limit]
    out = Path(a.out)
    done = set()
    if out.exists():
        for l in out.read_text("utf8").splitlines():
            if l.strip():
                r = json.loads(l); done.add((r["task_id"], r["condition"], r["model"]))
    fails = 0
    try:
        for model in a.models.split(","):
            for t in tasks:
                for c in a.conditions:
                    if (t["id"], c, model) in done:
                        continue
                    try:
                        rec = run_one(key, model, c, t, a)
                    except DailyLimit as e:
                        print(f"stopped: limit or auth error for {model}: {scrub(e)[:300]}", file=sys.stderr)
                        raise SystemExit(0)
                    except RuntimeError as e:
                        print(f"error {model} {t['id']} {c}: {scrub(e)[:300]}", file=sys.stderr, flush=True)
                        fails += 1
                        if fails >= 3:
                            print("stopped: 3 failures in a row (rate limit?); finished runs are kept", file=sys.stderr)
                            raise SystemExit(0)
                        continue
                    fails = 0
                    with out.open("a", encoding="utf8") as f:
                        f.write(json.dumps(rec, ensure_ascii=False) + "\n")
                    print(f"{model} {c} {t['id']}: {rec['stop']}, {len(rec['calls'])} calls", file=sys.stderr, flush=True)
    except KeyboardInterrupt:
        print("interrupted; finished runs are kept", file=sys.stderr)

if __name__ == "__main__":
    main()
